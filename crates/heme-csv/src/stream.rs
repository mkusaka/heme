//! Feeds input to a sink in bounded pieces.
use crate::columns::Header;
use crate::fault::{Res, io};
use crate::parse::{
    Dialect, Exact, Index, MAX_FIELDS, Problem, Span, Step, count, count_lines, step,
};
use crate::sinks::{Place, Sink};
use crate::sys::check_open;
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::mem::ManuallyDrop;
use std::os::fd::FromRawFd;
use std::os::unix::fs::FileExt;

pub const CHUNK: usize = 1 << 16;

pub enum Source {
    Stdin(ManuallyDrop<File>),
    File(File, String),
    /// A byte range of a file, read by position.
    Range {
        file: File,
        at: u64,
        end: u64,
    },
}

impl Source {
    pub fn stdin() -> Source {
        // SAFETY: the Rust runtime guarantees that descriptor 0 is open, and
        // `ManuallyDrop` keeps this handle from closing it.
        Source::Stdin(ManuallyDrop::new(unsafe { File::from_raw_fd(0) }))
    }

    fn read(&mut self, buf: &mut [u8]) -> Res<usize> {
        loop {
            let res = match self {
                Source::Stdin(f) => check_open(0)
                    .and_then(|()| f.read(buf))
                    .map_err(io("<stdin>")),
                Source::File(f, name) => f.read(buf).map_err(io(name)),
                Source::Range { file, at, end } => {
                    let max = (*end - *at).min(buf.len() as u64) as usize;
                    let res = file.read_at(&mut buf[..max], *at);
                    *at += *res.as_ref().unwrap_or(&0) as u64;
                    res.map_err(io("<range>"))
                }
            };
            match res {
                Err(crate::fault::Fault::Io { error, .. })
                    if error.kind() == ErrorKind::Interrupted => {}
                other => return other,
            }
        }
    }
}

/// Cuts input into pieces that usually end with a line, so that records rarely
/// have to be carried over.
pub struct Pieces {
    source: Source,
    buf: Vec<u8>,
    len: usize,
    used: usize,
    pub eof: bool,
}

impl Pieces {
    pub fn new(source: Source) -> Pieces {
        Pieces {
            source,
            buf: vec![0; CHUNK],
            len: 0,
            used: 0,
            eof: false,
        }
    }

    /// The next piece; empty only at the end. `early` returns after one read.
    pub fn next(&mut self, early: bool) -> Res<&[u8]> {
        self.buf.copy_within(self.used..self.len, 0);
        self.len -= self.used;
        while self.len < CHUNK && !self.eof {
            let got = self.source.read(&mut self.buf[self.len..])?;
            self.len += got;
            self.eof = got == 0;
            if early {
                break;
            }
        }
        let data = &self.buf[..self.len];
        self.used = if self.eof || early {
            self.len
        } else {
            // This is only a guess: the line break may be inside quotes.
            let half = self.len / 2;
            memchr::memrchr(b'\n', &data[half..]).map_or(self.len, |i| half + i + 1)
        };
        Ok(&data[..self.used])
    }
}

/// Splits pieces of input into records.
pub struct Stream {
    d: Dialect,
    comment: Option<u8>,
    bom: bool,
    /// Flush after every record rather than every piece.
    pub eager: bool,
    /// Absolute offset and line of `carry`, or of the next piece.
    pub offset: u64,
    pub line: u64,
    carry: Vec<u8>,
    /// Do not reparse an unfinished record before it has grown to this size.
    retry: usize,
    in_comment: bool,
    index: Index,
    spans: Vec<Span>,
}

impl Stream {
    pub fn new(d: Dialect, comment: Option<u8>, bom: bool) -> Stream {
        Stream {
            d,
            comment,
            bom,
            eager: comment.is_some(),
            offset: 0,
            line: 1,
            carry: vec![],
            retry: 0,
            in_comment: false,
            index: Index::default(),
            spans: vec![],
        }
    }

    /// Continues at a known record start in the middle of a file.
    pub fn at(d: Dialect, comment: Option<u8>, offset: u64, line: u64) -> Stream {
        Stream {
            offset,
            line,
            ..Stream::new(d, comment, false)
        }
    }

    pub fn idle(&self) -> bool {
        self.carry.is_empty()
    }

    /// Drops a leading byte order mark. False while that is undecided.
    fn skip_bom(&mut self, eof: bool) -> bool {
        const BOM: &[u8] = b"\xEF\xBB\xBF";
        if self.bom {
            if self.carry.len() < 3 && !eof && BOM.starts_with(&self.carry) {
                return false;
            }
            if self.carry.starts_with(BOM) {
                self.carry.drain(..3);
                self.offset += 3;
            }
            self.bom = false;
        }
        true
    }

    /// Skips comment lines at `at`, which must be a record boundary. `None`
    /// means that everything up to the end of `data` was consumed.
    fn skip_comments(&mut self, data: &[u8], at: &mut usize, eof: bool) -> bool {
        while *at < data.len() && (self.in_comment || Some(data[*at]) == self.comment) {
            let stop = memchr::memchr2(b'\r', b'\n', &data[*at..]).map(|p| *at + p);
            match stop {
                Some(p) if eof || data[p] == b'\n' || p + 1 < data.len() => {
                    let crlf = data[p] == b'\r' && data.get(p + 1) == Some(&b'\n');
                    *at = p + 1 + usize::from(crlf);
                    self.line += 1;
                    self.in_comment = false;
                }
                _ => {
                    *at = stop.unwrap_or(data.len());
                    self.in_comment = !eof;
                    return false;
                }
            }
        }
        *at < data.len()
    }

    fn advance(&mut self, used: usize) {
        self.carry.drain(..used);
        self.offset += used as u64;
        self.retry = if used == 0 { self.carry.len() * 2 } else { 0 };
    }

    /// Adds `piece` and tries to take the first record. `None` asks for more
    /// input; a header without fields may also mean that there is no record.
    pub fn header(&mut self, piece: &[u8], eof: bool) -> Res<Option<(Header, bool)>> {
        self.carry.extend_from_slice(piece);
        if !self.skip_bom(eof) || !eof && self.carry.len() < self.retry {
            return Ok(None);
        }
        let data = std::mem::take(&mut self.carry);
        let mut at = 0;
        let found = self.skip_comments(&data, &mut at, eof);
        let mut header = Header {
            line: self.line,
            ..Header::default()
        };
        let step = if found {
            step(&data, at, &self.d, self.line, eof, &mut header.spans)
                .map_err(|e| e.at(self.offset))?
        } else {
            Step::NeedMore
        };
        let (used, done) = match step {
            Step::Record { next, line } => {
                self.line = line;
                header.data = data[at..next].to_vec();
                for s in &mut header.spans {
                    s.start -= at;
                    s.end -= at;
                }
                (next, Some((header, true)))
            }
            Step::NeedMore => {
                header.spans.clear();
                (at, eof.then_some((header, false)))
            }
        };
        self.carry = data;
        self.advance(used);
        Ok(done)
    }

    /// Skips comments that follow the header. False asks for more input.
    pub fn settle(&mut self, piece: &[u8], eof: bool) -> bool {
        self.carry.extend_from_slice(piece);
        let data = std::mem::take(&mut self.carry);
        let mut at = 0;
        let found = self.skip_comments(&data, &mut at, eof);
        self.carry = data;
        self.advance(at);
        found || eof
    }

    /// Passes every record completed by `piece` to `sink`.
    pub fn feed(&mut self, piece: &[u8], eof: bool, sink: &mut impl Sink) -> Res<()> {
        if self.carry.is_empty() && !self.bom {
            let used = self.process(piece, eof, sink)?;
            self.offset += used as u64;
            self.carry.extend_from_slice(&piece[used..]);
            self.retry = if used == 0 { piece.len() * 2 } else { 0 };
        } else {
            self.carry.extend_from_slice(piece);
            if !self.skip_bom(eof) || !eof && self.carry.len() < self.retry {
                return Ok(());
            }
            let data = std::mem::take(&mut self.carry);
            let used = self.process(&data, eof, sink)?;
            self.carry = data;
            self.advance(used);
        }
        match sink.out() {
            Some(out) => out.check(),
            None => Ok(()),
        }
    }

    fn process(&mut self, data: &[u8], eof: bool, sink: &mut impl Sink) -> Res<usize> {
        if data.is_empty() {
            return Ok(0);
        }
        sink.begin(data);
        let mut at = 0;
        // A comment marker anywhere might start a comment, so go line by line.
        let marked = self
            .comment
            .is_some_and(|c| memchr::memchr(c, data).is_some());
        let indexable = !marked && !self.in_comment && data.len() < u32::MAX as usize;
        // Below these sizes no record can break a limit.
        let small = data.len() as u64 <= self.d.max_field && data.len() <= MAX_FIELDS;
        let lines_end = memchr::memrchr(b'\n', data).map_or(0, |i| i + 1);
        let mut plain = None;
        while at < data.len() {
            if self.comment.is_some() && !self.skip_comments(data, &mut at, eof) {
                break;
            }
            if indexable && small && sink.counts_only((data.len() - at) as u64) {
                let c = count(data, at, &self.d, eof);
                sink.skip(c.rows);
                self.line += c.lines;
                at = c.next;
            } else if indexable {
                if small && at < lines_end && plain != Some(false) {
                    let lines = &data[at..lines_end];
                    let ok = plain
                        .unwrap_or_else(|| memchr::memchr2(self.d.quote, b'\r', lines).is_none());
                    plain = Some(false);
                    if ok && sink.plain(lines) {
                        self.line += memchr::memchr_iter(b'\n', lines).count() as u64;
                        at = lines_end;
                        continue;
                    }
                    if ok {
                        self.index.build_plain(data, at, lines_end, &self.d);
                    } else {
                        self.index.build(data, at, &self.d, eof);
                    }
                } else {
                    self.index.build(data, at, &self.d, eof);
                }
                self.rows(data, sink)?;
                self.line += self.index.lines;
                at = self.index.next;
            }
            if at == data.len() {
                break;
            }
            let mut spans = std::mem::take(&mut self.spans);
            let line = self.line;
            let step = step(data, at, &self.d, line, eof, &mut spans);
            let place = Place {
                offset: self.offset + at as u64,
                line: &|| line,
            };
            let mut exact = Exact {
                data,
                raw: &[],
                spans: &spans,
            };
            match step {
                Ok(Step::NeedMore) => break,
                Ok(Step::Record { next, line }) => {
                    let body = &data[at..next];
                    let cut = body.iter().rev().take(2);
                    let breaks = match body {
                        [.., b'\r', b'\n'] => 2,
                        _ => cut.take(1).filter(|b| matches!(b, b'\n' | b'\r')).count(),
                    };
                    exact.raw = &body[..body.len() - breaks];
                    sink.row(&exact, &place)?;
                    self.line = line;
                    at = next;
                }
                Err(e) => {
                    if e.problem == Problem::UnclosedQuote && !self.eager && !spans.is_empty() {
                        sink.partial(&exact, &place)?;
                    }
                    return Err(e.at(self.offset).into());
                }
            }
            self.spans = spans;
            if self.eager
                && let Some(out) = sink.out()
            {
                out.check()?;
            }
        }
        Ok(at)
    }

    /// Passes the indexed records on.
    fn rows(&mut self, data: &[u8], sink: &mut impl Sink) -> Res<()> {
        if sink.batch(data, &self.index, self.offset) {
            return Ok(());
        }
        let first = self.index.start(data, 0);
        for i in 0..self.index.len() {
            let start = self.index.start(data, i);
            let place = Place {
                offset: self.offset + start as u64,
                line: &|| self.line + count_lines(&data[first..start]),
            };
            sink.row(&self.index.get(data, i), &place)?;
            if self.eager
                && let Some(out) = sink.out()
            {
                out.check()?;
            }
        }
        Ok(())
    }

    /// Feeds the rest of `pieces`.
    pub fn drain(&mut self, pieces: &mut Pieces, sink: &mut impl Sink) -> Res<()> {
        while !pieces.eof {
            self.feed(pieces.next(false)?, false, sink)?;
        }
        self.feed(&[], true, sink)
    }
}
