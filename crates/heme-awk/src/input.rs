//! Record input: buffered readers and record separators.

use std::fs::File;
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::process::{Child, ChildStdout};

use memchr::memmem;

use crate::regex::{self, Regex};
use crate::utf;
use crate::vm::Fail;

const CHUNK: usize = 128 * 1024;
/// Limit on input held in memory for a regex `RS`.
const REGEX_LIMIT: usize = 256 << 20;

pub enum Source {
    Closed,
    Stdin,
    File(File),
    Pipe(Child, ChildStdout),
}

pub struct Reader {
    pub src: Source,
    /// `buf[pos..end]` is unread. A consumed byte is kept before `pos` so that `^` in a
    /// regex `RS` matches only at the start of the input.
    buf: Vec<u8>,
    pub pos: usize,
    end: usize,
    eof: bool,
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
            end: 0,
            eof: false,
            seps: None,
        }
    }

    /// Switches to another source, keeping the buffer allocation.
    pub fn reset(&mut self, src: Source) {
        self.src = src;
        (self.pos, self.end, self.eof) = (0, 0, false);
        self.seps = None;
    }

    pub fn is_open(&self) -> bool {
        !matches!(self.src, Source::Closed)
    }

    pub fn data(&self) -> &[u8] {
        &self.buf[..self.end]
    }

    /// Reads once more. Returns false at the end of input. Invalidates earlier ranges.
    fn fill(&mut self) -> Result<bool, Fail> {
        if self.eof {
            return Ok(false);
        }
        self.seps = None;
        let keep = self.pos.min(1);
        if self.pos > keep {
            let from = self.pos - keep;
            self.buf.copy_within(from..self.end, 0);
            self.end -= from;
            self.pos = keep;
        }
        if self.buf.len() - self.end < CHUNK / 2 {
            let size = (self.buf.len() * 2).max(CHUNK);
            self.buf.resize(size, 0);
        }
        let room = &mut self.buf[self.end..];
        let n = loop {
            let r = match &mut self.src {
                Source::Closed => Ok(0),
                Source::Stdin => read_fd(&io::stdin(), room),
                Source::File(f) => f.read(room),
                Source::Pipe(_, out) => out.read(room),
            };
            match r {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                r => break r,
            }
        };
        let n = n.map_err(|e| Fail::new(format!("error reading input: {}", errno_text(&e))))?;
        self.end += n;
        self.eof = n == 0;
        Ok(n > 0)
    }

    /// The next record already buffered, for a single-byte separator.
    pub fn buffered(&mut self, sep: u8) -> Option<(usize, usize)> {
        let lo = self.pos;
        let n = memchr::memchr(sep, &self.buf[lo..self.end])?;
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
        if self.pos >= self.end {
            return None;
        }
        self.take(self.end, self.end)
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
            [sep] => loop {
                if let Some(r) = self.buffered(*sep) {
                    return Ok(Some(r));
                }
                if !self.fill()? {
                    return Ok(self.tail());
                }
            },
            _ if is_literal(rs, utf8) => self.literal(rs),
            _ => self.regex(rs, regexes, utf8),
        }
    }

    fn paragraph(&mut self) -> Result<Option<(usize, usize)>, Fail> {
        loop {
            while self.pos < self.end && self.buf[self.pos] == b'\n' {
                self.pos += 1;
            }
            if self.pos < self.end {
                break;
            }
            if !self.fill()? {
                return Ok(None);
            }
        }
        let mut from = 0;
        loop {
            let text = &self.buf[self.pos..self.end];
            if let Some(n) = memmem::find(&text[from..], b"\n\n") {
                let hi = from + n;
                let blank = text[hi..].iter().take_while(|b| **b == b'\n').count();
                let lo = self.pos;
                return Ok(self.take(lo + hi, lo + hi + blank));
            }
            from = text.len().saturating_sub(1);
            if !self.fill()? {
                let mut hi = self.end;
                while hi > self.pos && self.buf[hi - 1] == b'\n' {
                    hi -= 1;
                }
                return Ok(self.take(hi, self.end));
            }
        }
    }

    fn literal(&mut self, rs: &[u8]) -> Result<Option<(usize, usize)>, Fail> {
        let finder = memmem::Finder::new(rs);
        let mut from = 0;
        loop {
            let text = &self.buf[self.pos..self.end];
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
        while self.end - self.pos <= REGEX_LIMIT && self.fill()? {}
        if self.end - self.pos > REGEX_LIMIT {
            return Err(Fail::new(TOO_BIG));
        }
        if self.pos >= self.end {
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
                    regex::Error::TooDeep => "regex RS nesting exceeds limit",
                    regex::Error::TooBig => "regex cache budget exceeded",
                })
            })?;
            let mut spans = separators(&re, self.data(), self.pos, utf8);
            spans.reverse();
            self.seps = Some(RegexSeps {
                rs: rs.to_vec(),
                pos: self.pos,
                spans,
            });
        }
        let end = self.end;
        let seps = self.seps.as_mut().expect("just computed");
        let (hi, next) = seps.spans.pop().unwrap_or((end, end));
        seps.pos = next;
        Ok(self.take(hi, next))
    }

    /// Consumes every complete record in the buffer and returns how many there were.
    pub fn skip_buffered(&mut self, sep: u8) -> usize {
        let text = &self.buf[self.pos..self.end];
        let Some(last) = memchr::memrchr(sep, text) else {
            return 0;
        };
        let n = memchr::memchr_iter(sep, &text[..=last]).count();
        self.pos += last + 1;
        n
    }

    /// Skips buffered records before the first one containing `needle`, which must not
    /// contain `sep`. Returns how many were skipped, counting only if asked.
    pub fn skip_to(&mut self, needle: &memmem::Finder, sep: u8, count: bool) -> usize {
        let text = &self.buf[self.pos..self.end];
        let limit = needle.find(text).unwrap_or(text.len());
        let Some(last) = memchr::memrchr(sep, &text[..limit]) else {
            return 0;
        };
        let n = if count {
            memchr::memchr_iter(sep, &text[..=last]).count()
        } else {
            0
        };
        self.pos += last + 1;
        n
    }
}

/// Non-empty matches of `re` in `text` from `from` on.
pub fn separators(re: &Regex, text: &[u8], from: usize, utf8: bool) -> Vec<(usize, usize)> {
    let hay = re.hay(text);
    let mut out = vec![];
    let mut at = from;
    while at <= text.len() {
        let Some(m) = re.find_at(&hay, at) else { break };
        if m.is_empty() {
            if m.start >= text.len() {
                break;
            }
            at = m.start + utf::step(text, m.start, utf8);
        } else {
            out.push((m.start, m.end));
            at = m.end;
        }
    }
    out
}

/// Whether a multi-character `RS` or `FS` has no regex operators.
fn is_literal(s: &[u8], utf8: bool) -> bool {
    !s.iter().any(|b| b"^$.*+?()[]{}|\\".contains(b)) && (!utf8 || std::str::from_utf8(s).is_ok())
}

/// Reads a descriptor directly. The interpreter buffers by itself and must not read more
/// than one chunk ahead of a child process sharing the descriptor.
pub fn read_fd(fd: &impl AsRawFd, buf: &mut [u8]) -> io::Result<usize> {
    // SAFETY: `buf` is valid for writes of `buf.len()` bytes and the descriptor outlives
    // the call.
    let n = unsafe { libc::read(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
    usize::try_from(n).map_err(|_| io::Error::last_os_error())
}

/// The system's text for an error, without the code Rust appends.
fn errno_text(e: &io::Error) -> String {
    let s = e.to_string();
    s.split(" (os error").next().unwrap_or(&s).to_string()
}
