//! Input sources, and the pull cursor behind `input`, `--seq`, and `--stream`.
use crate::ast::Reading;
use crate::eval::{Exc, R, fail};
use crate::json::{self, Keys, Mode, Reader, State, is_ws};
use crate::jstr::JStr;
use crate::os;
use crate::value::Value;
use std::fs::File;
use std::io::{self, Read};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

const CHUNK: usize = 256 << 10;
/// A file up to this size is read whole when its first document outgrows the buffer.
const WHOLE_MAX: usize = 256 << 20;

#[derive(Clone)]
pub enum Source {
    Stdin,
    File(PathBuf),
}

/// A path for messages: bytes that are not UTF-8 appear as `\xNN`.
pub fn shown(p: &Path) -> String {
    let mut out = String::new();
    for c in p.as_os_str().as_bytes().utf8_chunks() {
        out.push_str(c.valid());
        for b in c.invalid() {
            out.push_str(&format!("\\x{b:02x}"));
        }
    }
    out
}

impl Source {
    pub fn name(&self) -> String {
        match self {
            Source::Stdin => "<stdin>".into(),
            Source::File(p) => shown(p),
        }
    }
    pub fn open(&self) -> io::Result<File> {
        match self {
            Source::Stdin => os::standard(0),
            Source::File(p) => File::open(p),
        }
    }
    pub fn error(&self, e: &io::Error) -> String {
        let why = os::error_text(e);
        format!("jq: error: Could not open file {}: {why}\n", self.name())
    }
}

/// Bytes read but not yet consumed: `data[at..end]`.
#[derive(Default)]
pub struct Buffer {
    data: Vec<u8>,
    pub at: usize,
    end: usize,
}

impl Buffer {
    /// Everything since the last `fill`, consumed or not.
    pub fn all(&self) -> &[u8] {
        &self.data[..self.end]
    }
    pub fn rest(&self) -> &[u8] {
        &self.data[self.at..self.end]
    }
    pub fn clear(&mut self) {
        self.at = 0;
        self.end = 0;
    }
    /// Makes room for `n` more bytes in one step.
    fn expect(&mut self, n: usize) {
        let room = self.end - self.at + n;
        if room > self.data.len() {
            let mut data = Vec::with_capacity(room);
            data.extend_from_slice(self.rest());
            (self.end, self.at) = (data.len(), 0);
            data.resize(room, 0);
            self.data = data;
        }
    }
    /// Drops what was consumed and reads once; false at the end of the file.
    pub fn fill(&mut self, f: &mut File) -> io::Result<bool> {
        self.data.copy_within(self.at..self.end, 0);
        self.end -= self.at;
        self.at = 0;
        if self.end == self.data.len() {
            self.data.resize(self.end + CHUNK.max(self.end), 0);
        }
        loop {
            match f.read(&mut self.data[self.end..]) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                r => {
                    let n = r?;
                    self.end += n;
                    return Ok(n > 0);
                }
            }
        }
    }
}

/// jq skips one byte-order mark at the start of each file. A partial one is an error unless the
/// file ends there.
#[derive(Clone, Copy, PartialEq)]
pub enum Bom {
    Seen(usize),
    Done,
    Bad,
}

pub const BAD_BOM: &str = "Malformed BOM";

impl Bom {
    /// Consumes what it can; false while more input could complete the mark.
    pub fn step(&mut self, b: &mut Buffer, eof: bool) -> Result<bool, String> {
        while let Bom::Seen(n) = *self {
            if n == 3 {
                *self = Bom::Done;
                break;
            }
            match b.rest().first() {
                Some(c) if *c == b"\xef\xbb\xbf"[n] => {
                    b.at += 1;
                    *self = Bom::Seen(n + 1);
                }
                Some(_) => *self = if n == 0 { Bom::Done } else { Bom::Bad },
                None if eof => *self = Bom::Done,
                None => return Ok(false),
            }
        }
        if *self == Bom::Bad {
            return Err(BAD_BOM.into());
        }
        Ok(true)
    }
}

/// Where the last value came from, for `input_filename` and error messages.
#[derive(Default)]
pub struct Site {
    pub name: String,
    pub line: usize,
    pub had_io: bool,
}

pub enum Pause {
    Parse(String),
    /// The next read would wait. The pull can be repeated.
    Wait,
}

impl From<String> for Pause {
    fn from(s: String) -> Pause {
        Pause::Parse(s)
    }
}

/// Who asks for a value.
#[derive(Clone, Copy, PartialEq)]
pub enum Asker {
    /// The program's loop, which wants to write its output before a read that waits.
    Loop,
    LoopAgain,
    Filter,
}

/// The program's loop and `input` share this cursor, so either one advances the other.
pub struct Feed {
    pub site: Site,
    sources: Vec<Source>,
    index: usize,
    file: Option<File>,
    raw: bool,
    slurp: bool,
    b: Buffer,
    /// The unfinished raw line.
    rest: Vec<u8>,
    bom: Bom,
    lines: usize,
    eof: bool,
    started: bool,
    done: bool,
    reader: Reader,
    keys: Keys,
}

fn diagnostic(s: &str) {
    use std::io::Write;
    // A diagnostic that cannot be written is dropped.
    let _ = io::stderr().write_all(s.as_bytes());
}

fn count_lines(d: &[u8]) -> usize {
    memchr::memchr_iter(b'\n', d).count()
}

impl Feed {
    pub fn new(sources: Vec<Source>, raw: bool, slurp: bool, mode: Mode, seq: bool) -> Feed {
        Feed {
            site: Site::default(),
            sources,
            index: 0,
            file: None,
            raw,
            slurp,
            b: Buffer::default(),
            rest: vec![],
            bom: Bom::Seen(0),
            lines: 0,
            eof: false,
            started: false,
            done: false,
            reader: Reader::new(mode, seq),
            keys: Keys::new(),
        }
    }

    pub fn filename(&self) -> Value {
        if self.site.name.is_empty() {
            return Value::Null;
        }
        Value::from(self.site.name.as_str())
    }
    pub fn line_number(&self) -> Value {
        Value::Num(self.site.line as f64)
    }

    /// jq counts the newline-terminated lines read so far, so a last line without a newline
    /// keeps the previous count.
    fn line_at(&self, before: usize) -> usize {
        before + usize::from(memchr::memchr(b'\n', self.b.rest()).is_some())
    }

    fn read_part(&mut self, who: Asker) -> Result<(), Pause> {
        if who == Asker::Loop && self.file.as_ref().is_some_and(os::would_block) {
            return Err(Pause::Wait);
        }
        self.b.clear();
        let source = &self.sources[self.index];
        if !self.started {
            self.site.name = source.name();
            self.site.line = 0;
            self.lines = 0;
            self.bom = Bom::Seen(0);
        }
        let more = match &mut self.file {
            Some(f) => self.b.fill(f),
            None => source.open().and_then(|f| self.b.fill(self.file.insert(f))),
        };
        self.eof = !more.unwrap_or_else(|e| {
            diagnostic(&source.error(&e));
            self.site.had_io = true;
            false
        });
        if self.eof {
            self.file = None;
        } else if self.site.name.is_empty() {
            self.site.name = source.name();
        }
        self.started = true;
        if !self.raw {
            let r = self.bom.step(&mut self.b, self.eof);
            if self.reader.seq {
                if r.is_err() {
                    self.bom = Bom::Done;
                }
                self.reader.abandoned |= self.b.at > 0;
            } else if r.is_err() {
                self.site.line = self.line_at(0);
                return r.map(|_| ()).map_err(Pause::Parse);
            }
        }
        Ok(())
    }

    fn pull_raw(&mut self) -> Option<Value> {
        let rest = self.b.rest();
        let Some(n) = memchr::memchr(b'\n', rest) else {
            self.rest.extend_from_slice(rest);
            self.b.at += rest.len();
            return None;
        };
        self.lines += 1;
        self.site.line = self.lines;
        let v = take_line(&mut self.rest, &rest[..n]);
        self.b.at += n + 1;
        Some(v)
    }

    /// The common case: a strict document that lies within the buffer.
    fn pull_strict(&mut self) -> Option<Value> {
        let plain = self.reader.mode == Mode::Values && !self.reader.seq;
        if !plain || !self.reader.is_idle() {
            return None;
        }
        let rest = self.b.rest();
        let ws = rest.iter().take_while(|c| is_ws(**c)).count();
        let (v, n) = json::parse_doc(&rest[ws..], self.eof, &mut self.keys).ok()?;
        self.reader.advance(&rest[..ws + n]);
        self.b.at += ws + n;
        Some(v)
    }

    /// The command loop skips a malformed `--seq` record; `input` hands the error to the filter.
    fn pull_json(&mut self, explicit: bool) -> Result<Option<Value>, String> {
        loop {
            let got = match self.pull_strict() {
                Some(v) => Ok(Some(v)),
                None => {
                    let b = &mut self.b;
                    self.reader.next(&b.data[..b.end], &mut b.at, self.eof)
                }
            };
            let last = self.b.all()[..self.b.at].last().copied();
            let nl = last == Some(b'\n');
            let before = self.reader.line - 1;
            self.site.line = if nl { before } else { self.line_at(before) };
            let mut msg = match got {
                Ok(v) => return Ok(v),
                Err(m) => m,
            };
            let rs = last == Some(30);
            let state = match (self.reader.seq, rs, nl) {
                (true, true, _) | (false, _, true) => State::Normal,
                (true, false, _) => State::Resync,
                _ => State::SkipLine,
            };
            if self.reader.seq && !rs && !self.reader.ended {
                msg += " (need RS to resync)";
            }
            let path = self.reader.path();
            self.reader.reset(state);
            if self.reader.mode == Mode::Errors {
                return Ok(Some(json::pair(Value::from(msg), path)));
            }
            if !self.reader.seq || explicit {
                return Err(msg);
            }
            diagnostic(&format!("jq: ignoring parse error: {msg}\n"));
        }
    }

    fn next_document(&mut self, who: Asker) -> Result<Option<Value>, Pause> {
        while self.index < self.sources.len() {
            if !self.raw && self.bom == Bom::Bad {
                return Err(Pause::Parse(BAD_BOM.into()));
            }
            if self.b.rest().is_empty() && !self.eof && self.reader.ready.is_empty() {
                self.read_part(who)?;
                if !self.raw && matches!(self.bom, Bom::Seen(_)) && !self.eof {
                    continue;
                }
            }
            let ended = self.reader.ended;
            let got = if self.raw {
                self.pull_raw()
            } else {
                self.pull_json(who == Asker::Filter)?
            };
            if got.is_some() {
                return Ok(got);
            }
            if self.eof {
                // Without a final newline jq has already closed the source here.
                if !self.slurp && !self.raw && (ended || self.reader.col != 0) {
                    self.site.name.clear();
                    self.site.line = 0;
                }
                self.index += 1;
                self.started = false;
                self.bom = Bom::Seen(0);
                self.eof = false;
                self.reader = Reader::new(self.reader.mode, self.reader.seq);
            }
        }
        if self.raw && !self.rest.is_empty() {
            return Ok(Some(take_line(&mut self.rest, b"")));
        }
        Ok(None)
    }

    pub fn pull(&mut self, who: Asker) -> Result<Option<Value>, Pause> {
        if self.done || self.index == self.sources.len() {
            if !self.site.had_io || self.site.line != 0 {
                self.site.name.clear();
                self.site.line = 0;
            }
            return Ok(None);
        }
        if !self.slurp {
            return self.next_document(who);
        }
        self.done = true;
        // Nothing is written before the last read.
        let who = if who == Asker::Loop {
            Asker::LoopAgain
        } else {
            who
        };
        if self.raw {
            let mut all = vec![];
            while self.index < self.sources.len() {
                self.read_part(who)?;
                all.extend_from_slice(self.b.all());
                self.lines += count_lines(self.b.all());
                self.site.line = self.lines;
                if self.eof {
                    self.started = false;
                    self.index += 1;
                }
            }
            return Ok(Some(Value::Str(json::lossy(&all))));
        }
        let mut items = vec![];
        while let Some(v) = self.next_document(who)? {
            items.push(v);
        }
        Ok(Some(Value::arr(items)))
    }

    /// `input`: a parse error here can be caught by the filter.
    pub fn read(&mut self) -> R<Option<Value>> {
        match self.pull(Asker::Filter) {
            Ok(v) => Ok(v),
            Err(Pause::Parse(m)) => fail(m),
            Err(Pause::Wait) => Ok(None),
        }
    }
}

pub fn take_line(rest: &mut Vec<u8>, tail: &[u8]) -> Value {
    if rest.is_empty() {
        return Value::Str(json::lossy(tail));
    }
    rest.extend_from_slice(tail);
    let s: JStr = json::lossy(rest);
    rest.clear();
    Value::Str(s)
}

/// Why reading a source stopped early.
pub enum Stop {
    Parse(String),
    Io(io::Error),
    Exc(Exc),
}

impl From<io::Error> for Stop {
    fn from(e: io::Error) -> Stop {
        Stop::Io(e)
    }
}
impl From<Exc> for Stop {
    fn from(e: Exc) -> Stop {
        Stop::Exc(e)
    }
}
impl From<String> for Stop {
    fn from(e: String) -> Stop {
        Stop::Parse(e)
    }
}

/// What a stream of documents is delivered to.
pub trait Sink {
    fn value(&mut self, v: Value, line: &mut dyn FnMut() -> usize) -> R;
    /// The text of one document, when `Reading::Copy` is in effect.
    fn copy(&mut self, text: &[u8]) -> R;
    /// The reader is about to wait for more input.
    fn idle(&mut self) -> R;
}

/// The line in an error message: newlines read so far, including the one that ends the line.
struct Lines {
    through: usize,
    total: usize,
}

impl Lines {
    fn at(&mut self, b: &Buffer) -> usize {
        if b.at > self.through {
            self.total += count_lines(&b.all()[self.through..b.at]);
            self.through = match memchr::memchr(b'\n', b.rest()) {
                Some(n) => {
                    self.total += 1;
                    b.at + n + 1
                }
                None => b.all().len(),
            };
        }
        self.total
    }
}

/// Streams a file's documents. Memory holds one buffer, plus the document that outgrew it.
/// Returns the number of newlines read.
pub fn stream(f: &mut File, how: &Reading, sink: &mut dyn Sink) -> Result<usize, Stop> {
    let keys = &mut Keys::new();
    let mut b = Buffer::default();
    let mut bom = Bom::Seen(0);
    let mut reader = Reader::new(Mode::Values, false);
    let mut eof = false;
    // Do not parse an unfinished document again until this much is buffered.
    let mut want = 0;
    let mut first = true;
    loop {
        let ready = bom.step(&mut b, eof)?;
        // Bytes of the buffer that the reader's position already covers; a mark has no column.
        let mut counted = b.at;
        let mut lines = Lines {
            through: b.at,
            total: reader.line - 1,
        };
        if ready {
            while b.rest().len() >= want || eof {
                if reader.is_idle() {
                    b.at += b.rest().iter().take_while(|c| is_ws(**c)).count();
                    if b.rest().is_empty() {
                        break;
                    }
                    let doc = match how {
                        Reading::Parts(w) => json::parse_part(b.rest(), eof, keys, w),
                        Reading::Copy if b.rest()[0] != b'"' => {
                            match json::check_doc(b.rest(), eof, keys) {
                                Ok(n) => {
                                    b.at += n;
                                    (want, first) = (0, false);
                                    sink.copy(&b.all()[b.at - n..b.at])?;
                                    continue;
                                }
                                Err(json::Decline::More) => Err(json::Decline::More),
                                _ => json::parse_doc(b.rest(), eof, keys),
                            }
                        }
                        _ => json::parse_doc(b.rest(), eof, keys),
                    };
                    match doc {
                        Ok((v, n)) => {
                            b.at += n;
                            (want, first) = (0, false);
                            sink.value(v, &mut || lines.at(&b))?;
                            continue;
                        }
                        Err(json::Decline::More) if !eof => {
                            want = b.rest().len() * 4;
                            let left = if first { os::bytes_left(f) } else { 0 };
                            if (1..=WHOLE_MAX).contains(&left) {
                                // One more byte lets the last read find the end.
                                b.expect(left + 1);
                                want = usize::MAX;
                            }
                            first = false;
                            break;
                        }
                        Err(_) => {
                            reader.advance(&b.data[counted..b.at]);
                        }
                    }
                }
                let got = reader.record(&b.data[..b.end], &mut b.at, eof)?;
                counted = b.at;
                let Some(v) = got else {
                    break;
                };
                want = 0;
                let line = lines.at(&b);
                sink.value(v, &mut || line)?;
                if reader.ended {
                    break;
                }
            }
        }
        reader.advance(&b.data[counted..b.at]);
        if eof {
            return Ok(reader.line - 1);
        }
        if os::would_block(f) {
            sink.idle()?;
            // The writer paused, so its document may be complete.
            want = 0;
        }
        eof = !b.fill(f)?;
    }
}

/// Raw text: one string per line. The last line of a file continues into the next file.
pub fn stream_raw(f: &mut File, rest: &mut Vec<u8>, sink: &mut dyn Sink) -> Result<(), Stop> {
    let mut b = Buffer::default();
    let mut lines = 0;
    loop {
        if os::would_block(f) {
            sink.idle()?;
        }
        if !b.fill(f)? {
            return Ok(());
        }
        while let Some(n) = memchr::memchr(b'\n', b.rest()) {
            lines += 1;
            let v = take_line(rest, &b.rest()[..n]);
            b.at += n + 1;
            sink.value(v, &mut || lines)?;
        }
        rest.extend_from_slice(b.rest());
        b.clear();
    }
}
