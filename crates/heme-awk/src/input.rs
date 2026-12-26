//! Record input: buffered readers and record separators.

use std::fs::File;
use std::io::{self, Seek};
use std::os::fd::AsRawFd;
use std::process::{Child, ChildStdout};

use memchr::memmem;

use crate::regex::{self, Regex};
use crate::sys;
use crate::utf;
use crate::vm::Fail;

const CHUNK: usize = 128 * 1024;
/// A buffer above this size makes room for the rest of the file.
const LONG: usize = 1 << 20;
/// Limit on input held in memory for a regex `RS`.
const REGEX_LIMIT: usize = 256 << 20;

pub enum Source {
    Closed,
    Stdin,
    File(File),
    Pipe(Child, ChildStdout),
    /// Only what `Reader::preload` put in the buffer.
    #[cfg(test)]
    Mem,
}

pub struct Reader {
    pub src: Source,
    /// `buf[pos..]` is unread. A consumed byte is kept before `pos` so that `^` in a
    /// regex `RS` matches only at the start of the input.
    pub buf: Vec<u8>,
    pub pos: usize,
    pub eof: bool,
    /// How much of the input a regex `RS` may hold in memory.
    pub limit: usize,
    /// Separators found by a regex `RS`, latest first.
    seps: Option<RegexSeps>,
}

struct RegexSeps {
    rs: Vec<u8>,
    /// Position the list was computed from, or the end of the last separator taken.
    pos: usize,
    spans: Vec<(usize, usize)>,
}

impl Reader {
    pub fn new(src: Source) -> Reader {
        Reader {
            src,
            buf: vec![],
            pos: 0,
            eof: false,
            limit: REGEX_LIMIT,
            seps: None,
        }
    }

    /// Switches to another source, keeping the buffer allocation.
    pub fn reset(&mut self, src: Source) {
        self.src = src;
        self.buf.clear();
        (self.pos, self.eof) = (0, false);
        self.seps = None;
    }

    #[cfg(test)]
    pub fn preload(&mut self, data: &[u8]) {
        self.reset(Source::Mem);
        self.buf = data.to_vec();
    }

    pub fn is_open(&self) -> bool {
        !matches!(self.src, Source::Closed)
    }

    pub fn data(&self) -> &[u8] {
        &self.buf
    }

    /// Drops what was consumed, but for one byte.
    pub fn compact(&mut self) {
        let keep = self.pos.min(1);
        if self.pos > keep {
            self.buf.drain(..self.pos - keep);
            self.pos = keep;
        }
    }

    /// Makes room for another read, by doubling as Blood does. A record that fills more than
    /// `LONG` bytes may take the rest of its file, so there is room for that at once and the
    /// buffer is never copied again. Room that stays unused takes no memory.
    fn make_room(&mut self) {
        let (len, cap) = (self.buf.len(), self.buf.capacity());
        if cap - len >= CHUNK / 2 {
            return;
        }
        let mut size = (cap * 2).max(CHUNK);
        if size > LONG
            && let Source::File(f) = &mut self.src
            && let (Ok(m), Ok(at)) = (f.metadata(), f.stream_position())
            && m.is_file()
        {
            let rest = m.len().saturating_sub(at).min(REGEX_LIMIT as u64) as usize;
            size = size.max(len + rest + CHUNK / 2);
        }
        self.buf.reserve_exact(size - len);
    }

    /// Reads once more. Returns false at the end of input. Invalidates earlier ranges.
    fn fill(&mut self) -> Result<bool, Fail> {
        if self.eof {
            return Ok(false);
        }
        self.seps = None;
        self.compact();
        self.make_room();
        // No more than is there already: the room can be far larger than what is needed.
        let max = self.buf.len().max(CHUNK);
        let fd = match &self.src {
            Source::Closed => None,
            #[cfg(test)]
            Source::Mem => None,
            Source::Stdin => Some(0),
            Source::File(f) => Some(f.as_raw_fd()),
            Source::Pipe(_, out) => Some(out.as_raw_fd()),
        };
        let n = loop {
            match fd.map_or(Ok(0), |fd| sys::read(fd, &mut self.buf, max)) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                r => break r,
            }
        };
        let n = n.map_err(|e| Fail::new(format!("error reading input: {}", errno_text(&e))))?;
        self.eof = n == 0;
        Ok(n > 0)
    }

    /// The next record already buffered, for a single-byte separator.
    pub fn buffered(&mut self, sep: u8) -> Option<(usize, usize)> {
        let lo = self.pos;
        let n = memchr::memchr(sep, &self.buf[lo..])?;
        self.pos = lo + n + 1;
        Some((lo, lo + n))
    }

    fn take(&mut self, hi: usize, next: usize) -> Option<(usize, usize)> {
        let lo = self.pos;
        self.pos = next;
        Some((lo, hi))
    }

    /// What is left after the last separator, if anything.
    fn tail(&mut self) -> Option<(usize, usize)> {
        if self.pos >= self.buf.len() {
            return None;
        }
        self.take(self.buf.len(), self.buf.len())
    }

    /// Reads the next record as a range of `data()`.
    pub fn next(
        &mut self,
        rs: &[u8],
        regexes: &mut regex::Cache,
        utf8: bool,
    ) -> Result<Option<(usize, usize)>, Fail> {
        match rs {
            [] => self.paragraph(),
            [sep] => {
                let mut from = 0;
                loop {
                    let text = &self.buf[self.pos..];
                    if let Some(n) = memchr::memchr(*sep, &text[from..]) {
                        let hi = self.pos + from + n;
                        return Ok(self.take(hi, hi + 1));
                    }
                    from = text.len();
                    if !self.fill()? {
                        return Ok(self.tail());
                    }
                }
            }
            _ if is_literal(rs, utf8) => self.literal(rs),
            _ => self.regex(rs, regexes, utf8),
        }
    }

    fn paragraph(&mut self) -> Result<Option<(usize, usize)>, Fail> {
        loop {
            while self.pos < self.buf.len() && self.buf[self.pos] == b'\n' {
                self.pos += 1;
            }
            if self.pos < self.buf.len() {
                break;
            }
            if !self.fill()? {
                return Ok(None);
            }
        }
        let mut from = 0;
        loop {
            let text = &self.buf[self.pos..];
            if let Some(n) = memmem::find(&text[from..], b"\n\n") {
                let hi = from + n;
                let blank = text[hi..].iter().take_while(|b| **b == b'\n').count();
                let lo = self.pos;
                return Ok(self.take(lo + hi, lo + hi + blank));
            }
            from = text.len().saturating_sub(1);
            if !self.fill()? {
                let mut hi = self.buf.len();
                while hi > self.pos && self.buf[hi - 1] == b'\n' {
                    hi -= 1;
                }
                return Ok(self.take(hi, self.buf.len()));
            }
        }
    }

    fn literal(&mut self, rs: &[u8]) -> Result<Option<(usize, usize)>, Fail> {
        let finder = memmem::Finder::new(rs);
        let mut from = 0;
        loop {
            let text = &self.buf[self.pos..];
            if let Some(n) = finder.find(&text[from..]) {
                let hi = self.pos + from + n;
                return Ok(self.take(hi, hi + rs.len()));
            }
            from = text.len().saturating_sub(rs.len() - 1);
            if !self.fill()? {
                return Ok(self.tail());
            }
        }
    }

    /// A longer match may need any amount of further input, so everything is read first.
    /// All separators are then found in one pass.
    fn regex(
        &mut self,
        rs: &[u8],
        regexes: &mut regex::Cache,
        utf8: bool,
    ) -> Result<Option<(usize, usize)>, Fail> {
        const TOO_BIG: &str = "regex RS input exceeds maximum buffered size";
        while self.buf.len() - self.pos <= self.limit && self.fill()? {}
        if self.buf.len() - self.pos > self.limit {
            return Err(Fail::new(TOO_BIG));
        }
        if self.pos >= self.buf.len() {
            return Ok(None);
        }
        let known = self
            .seps
            .as_ref()
            .is_some_and(|s| s.pos == self.pos && s.rs == rs);
        if !known {
            let re = regexes.get(rs, false).map_err(|e| {
                Fail::new(match e {
                    regex::Error::Invalid(m) => m,
                    regex::Error::TooDeep => "regex RS nesting exceeds limit".into(),
                    regex::Error::TooBig => "regex cache budget exceeded".into(),
                })
            })?;
            let mut spans = vec![];
            separators(&re, self.data(), self.pos, utf8, |lo, hi| {
                spans.push((lo, hi));
            });
            spans.reverse();
            self.seps = Some(RegexSeps {
                rs: rs.to_vec(),
                pos: self.pos,
                spans,
            });
        }
        let end = self.buf.len();
        let seps = self.seps.as_mut().expect("just computed");
        let (hi, next) = seps.spans.pop().unwrap_or((end, end));
        seps.pos = next;
        Ok(self.take(hi, next))
    }

    /// The unread part of the buffer up to its last separator, if it is at most `max`
    /// bytes in all and has a separator.
    pub fn complete(&self, sep: u8, max: usize) -> Option<(usize, usize)> {
        let text = &self.buf[self.pos..];
        if text.len() > max {
            return None;
        }
        let last = memchr::memrchr(sep, text)?;
        Some((self.pos, self.pos + last + 1))
    }
}

/// Calls `f` for the non-empty matches of `re` in `text` from `from` on.
pub fn separators(
    re: &Regex,
    text: &[u8],
    from: usize,
    utf8: bool,
    mut f: impl FnMut(usize, usize),
) {
    if from == 0 && re.each_match(text, &mut f) {
        return;
    }
    let mut at = from;
    while at <= text.len() {
        let Some(m) = re.find_at(text, at) else { break };
        if m.is_empty() {
            if m.start >= text.len() {
                break;
            }
            at = m.start + utf::step(text, m.start, utf8);
        } else {
            f(m.start, m.end);
            at = m.end;
        }
    }
}

/// Whether a multi-character `RS` or `FS` has no regex operators.
pub fn is_literal(s: &[u8], utf8: bool) -> bool {
    !s.iter().any(|b| b"^$.*+?()[]{}|\\".contains(b)) && (!utf8 || std::str::from_utf8(s).is_ok())
}

/// The system's text for an error, without the code Rust appends.
fn errno_text(e: &io::Error) -> String {
    let s = e.to_string();
    s.split(" (os error").next().unwrap_or(&s).to_string()
}
