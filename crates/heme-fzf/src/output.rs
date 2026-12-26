//! Writing the kept lines, in pieces of a fixed size.
use crate::fuzzy::{Hit, Matcher};
use crate::options::Options;
use crate::print;
use crate::query::Query;
use crate::units::unit;
use heme_simd::U8x32;

/// The size of the buffer.
const STAGE: usize = 256 * 1024;

pub struct Output<'a> {
    o: &'a Options,
    text: &'a [u8],
    separator: u8,
    end: u8,
    query: &'a Query,
    matcher: Matcher,
    found: Vec<usize>,
    stage: Stage,
}

/// Lines wait here until the buffer is full.
struct Stage {
    bytes: Vec<u8>,
    len: usize,
}

impl Stage {
    fn flush(&mut self) -> Result<(), String> {
        let len = std::mem::take(&mut self.len);
        print(&self.bytes[..len])
    }

    /// Makes room for `n` bytes and one vector. False when they never fit.
    #[inline(always)]
    fn reserve(&mut self, n: usize) -> Result<bool, String> {
        if self.bytes.is_empty() {
            self.bytes = vec![0; STAGE];
        }
        if self.len + n + 64 > STAGE {
            self.flush()?;
        }
        Ok(n + 64 <= STAGE)
    }

    /// Adds `text[from..to]` and `end`.
    #[inline(always)]
    fn line(&mut self, text: &[u8], from: usize, to: usize, end: u8) -> Result<(), String> {
        let n = to - from;
        if !self.reserve(n + 1)? {
            print(&text[from..to])?;
            return print(&[end]);
        }
        if n <= 64 && from + 64 <= text.len() {
            // Whole vectors: what is too much gets overwritten.
            U8x32::load(text, from).store(&mut self.bytes, self.len);
            if n > 32 {
                U8x32::load(text, from + 32).store(&mut self.bytes, self.len + 32);
            }
        } else {
            self.bytes[self.len..self.len + n].copy_from_slice(&text[from..to]);
        }
        self.bytes[self.len + n] = end;
        self.len += n + 1;
        Ok(())
    }
}

impl<'a> Output<'a> {
    pub fn new(o: &'a Options, text: &'a [u8], separator: u8, query: &'a Query) -> Output<'a> {
        Output {
            o,
            text,
            separator,
            end: if o.print0 { 0 } else { b'\n' },
            query,
            matcher: Matcher::new(),
            found: Vec::new(),
            stage: Stage {
                bytes: Vec::new(),
                len: 0,
            },
        }
    }

    pub fn flush(&mut self) -> Result<(), String> {
        self.stage.flush()
    }

    pub fn lines(&mut self, hits: &[Hit]) -> Result<(), String> {
        if self.o.color {
            hits.iter().try_for_each(|h| self.painted(h))?;
            return self.flush();
        }
        // Neighbors mostly have the same score.
        let mut score = (None, U8x32::splat(0), 0);
        for h in hits {
            if self.o.score {
                if score.0 != Some(h.score) {
                    let text = format!("{}\t", h.score);
                    let mut wide = [0; 32];
                    wide[..text.len()].copy_from_slice(text.as_bytes());
                    score = (Some(h.score), U8x32::from_array(wide), text.len());
                }
                if self.stage.reserve(score.2 + h.raw_len() + 1)? {
                    score.1.store(&mut self.stage.bytes, self.stage.len);
                    self.stage.len += score.2;
                } else {
                    print(format!("{}\t", h.score).as_bytes())?;
                }
            }
            let end = h.start + h.raw_len();
            self.stage.line(self.text, h.start, end, self.end)?;
        }
        self.flush()
    }

    fn painted(&mut self, h: &Hit) -> Result<(), String> {
        let mut out = Vec::new();
        if self.o.score {
            out.extend(format!("{}\t", h.score).bytes());
        }
        // The carriage return that did not take part in matching is printed all the same.
        let (matched, line) = (h.end(), h.start + h.raw_len());
        let line = &self.text[h.start..line];
        let matched = &self.text[h.start..matched];
        self.query
            .highlight(&mut self.matcher, matched, &mut self.found);
        paint(&mut out, line, &self.found);
        self.stage.line(&out, 0, out.len(), self.end)
    }

    /// Prints the first `limit` lines of the input.
    pub fn everything(&mut self, limit: Option<usize>) -> Result<(), String> {
        let text = self.text;
        let mut cut = text.len();
        if let Some(n) = limit {
            if n == 0 || text.is_empty() {
                return Ok(());
            }
            cut = cut.min(line_end(text, self.separator, n) + 1);
        }
        let text = &text[..cut];
        if !self.o.score && self.separator == self.end {
            print(text)?;
            let open = text.last().is_some_and(|b| *b != self.separator);
            return if open { print(&[self.end]) } else { Ok(()) };
        }
        let mut from = 0;
        while from < text.len() {
            let to = memchr::memchr(self.separator, &text[from..]);
            let to = to.map_or(text.len(), |n| from + n);
            if self.o.score {
                if self.stage.reserve(to - from + 3)? {
                    let at = self.stage.len;
                    self.stage.bytes[at..at + 2].copy_from_slice(b"0\t");
                    self.stage.len += 2;
                } else {
                    print(b"0\t")?;
                }
            }
            self.stage.line(text, from, to, self.end)?;
            from = to + 1;
        }
        self.flush()
    }
}

/// Where the `n`-th line ends, or the text.
pub fn line_end(text: &[u8], separator: u8, n: usize) -> usize {
    let mut ends = memchr::memchr_iter(separator, text);
    ends.nth(n - 1).unwrap_or(text.len())
}

/// Paints every scalar that holds one of the bytes at `found` green.
pub fn paint(out: &mut Vec<u8>, line: &[u8], found: &[usize]) {
    let mut found = found.iter().peekable();
    let mut on = false;
    let mut at = 0;
    while at < line.len() {
        let end = at + unit(line, at).1;
        let mut hit = false;
        while found.next_if(|p| **p < end).is_some() {
            hit = true;
        }
        if hit != on {
            out.extend_from_slice(if hit { b"\x1b[1;32m" } else { b"\x1b[0m" });
            on = hit;
        }
        out.extend_from_slice(&line[at..end]);
        at = end;
    }
    if on {
        out.extend_from_slice(b"\x1b[0m");
    }
}
