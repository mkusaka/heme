//! Runs the query over a stream of documents: output, error reports, and the reader that tries
//! the scans of `fast`, then the folds of `fold`, and then the evaluator.
use crate::ast::Reading;
use crate::eval::{Exc, R, Run};
use crate::fast::plan::{Direct, DocPlan, EditPlan, Emit};
use crate::fast::scan::{Dup, Span, Track, skip_deep, skip_scalar, skip_ws};
use crate::fast::stream::{Scratch, by_key};
use crate::fast::{Step, doc, identity};
use crate::fold::{Fold, Plan};
use crate::input::{self, Asker, Bom, Buffer, Feed, Lines, Pause, Source, Stop};
use crate::json::{self, Decline, Keys, Mode, Reader};
use crate::value::Value;
use crate::{os, write};
use std::fs::File;
use std::io::Write;

pub fn say(s: &str) {
    // A diagnostic that cannot be written is dropped.
    let _ = std::io::stderr().write_all(s.as_bytes());
}

/// Standard output with its own buffer, and what the results so far mean for the exit code.
pub struct Output {
    pub file: Result<File, std::io::Error>,
    pub buf: Vec<u8>,
    pub fmt: write::Format,
    pub unbuffered: bool,
    pub produced: bool,
    pub truthy: bool,
}

fn write_all(file: &mut Result<File, std::io::Error>, d: &[u8]) -> R {
    let r = match file {
        Ok(f) => f.write_all(d),
        Err(e) => Err(std::io::Error::from_raw_os_error(
            e.raw_os_error().unwrap_or(0),
        )),
    };
    r.map_err(|e| {
        os::die_of_sigpipe(&e);
        Exc::Output(os::error_text(&e))
    })
}

impl Output {
    pub fn flush(&mut self) -> R {
        if self.buf.is_empty() {
            return Ok(());
        }
        let r = write_all(&mut self.file, &self.buf);
        self.buf.clear();
        r
    }

    fn emit(&mut self, v: &Value) -> R {
        write::result(&mut self.buf, v, &self.fmt)?;
        self.wrote(v.truthy())
    }

    fn wrote(&mut self, truthy: bool) -> R {
        self.produced = true;
        self.truthy = truthy;
        if self.unbuffered || self.buf.len() >= write::FLUSH {
            self.flush()?;
        }
        Ok(())
    }
}

/// Where the reader is inside a top-level array that is folded row by row.
#[derive(Clone, Copy, PartialEq)]
enum Rows {
    Outside,
    First,
    /// After a comma.
    Next,
    Scalar,
    Nested,
    /// After an element.
    Separator,
}

/// The state of one file.
pub struct Cursor {
    pub b: Buffer,
    bom: Bom,
    /// Reads what the strict parser declines, and knows the position of `b.at` after `advance`.
    reader: Reader,
    rows: Rows,
    /// Do not parse an unfinished document again until this much is buffered.
    want: usize,
    first: bool,
}

impl Cursor {
    pub fn new() -> Cursor {
        Cursor {
            b: Buffer::default(),
            bom: Bom::Seen(0),
            reader: Reader::new(Mode::Values, false),
            rows: Rows::Outside,
            want: 0,
            first: true,
        }
    }

    /// Steps over a byte-order mark; false while more input could complete it.
    pub fn bom_ready(&mut self, eof: bool) -> Result<bool, Stop> {
        Ok(self.bom.step(&mut self.b, eof)?)
    }
}

impl Default for Cursor {
    fn default() -> Self {
        Self::new()
    }
}

/// A file up to this size is read whole for a direct plan.
const WHOLE_HINT: usize = 16 << 20;
/// The same when its first document does not fit in the buffer.
const WHOLE_MAX: usize = 128 << 20;

pub struct Session {
    pub run: Run,
    pub out: Output,
    pub failed: bool,
    pub slurp: bool,
    pub fold: Fold,
    pub reading: Reading,
    pub direct: Direct,
    pub slots: Vec<Span>,
    pub dup: Dup,
    pub keys: Keys,
    /// How many objects `select` saw and kept, to choose when to check for clean text.
    seen: usize,
    kept: usize,
}

impl Session {
    pub fn new(run: Run, out: Output, slurp: bool) -> Session {
        let p = run.prog;
        let direct = Direct::new(p, &out.fmt, slurp, out.unbuffered);
        let slots = match &direct {
            Direct::Fields(p) | Direct::ByKey { plan: p, .. } => p.slots,
            Direct::Array(p) => p.elem.as_ref().map_or(0, |e| e.slots),
            _ => 0,
        };
        Session {
            fold: Fold::new(p),
            reading: p.reading(),
            direct,
            run,
            out,
            failed: false,
            slurp,
            slots: vec![Span::default(); slots],
            dup: Dup::default(),
            keys: Keys::new(),
            seen: 0,
            kept: 0,
        }
    }

    pub fn evaluate(&mut self, v: Value) -> R {
        let (root, out) = (self.run.prog.root, &mut self.out);
        if self.run.prog.multi(root) {
            return self.run.many(root, &None, v, &mut |x| out.emit(&x));
        }
        match self.run.one(root, &None, v)? {
            Some(x) => out.emit(&x),
            None => Ok(()),
        }
    }

    /// Runs one input. An error is reported and the next input still runs.
    pub fn deliver(&mut self, v: Value) -> R {
        let r = self.evaluate(v);
        self.settle(r)
    }

    fn settle(&mut self, r: R) -> R {
        self.failed = false;
        match r {
            Err(Exc::Err(e)) => self.report(&e),
            r => r,
        }
    }

    fn set_line(&self, line: usize) {
        self.run.feed.borrow_mut().site.line = line;
    }

    fn report(&mut self, e: &Value) -> R {
        self.out.flush()?;
        let feed = self.run.feed.borrow();
        let site = &feed.site;
        let at = if site.name.is_empty() {
            "<unknown>".into()
        } else {
            format!("{}:{}", site.name, site.line)
        };
        let (note, text) = match e {
            Value::Str(s) => ("", s.to_string()),
            v => (" (not a string)", v.to_json()),
        };
        let text = json::before_nul(&text);
        say(&format!("jq: error (at {at}){note}: {text}\n"));
        self.out.produced = false;
        self.out.truthy = false;
        self.failed = true;
        Ok(())
    }

    /// Ends the fold and runs the rest of the query on its result.
    pub fn finish_fold(&mut self) -> R {
        let r = self.fold_result();
        self.settle(r)
    }

    pub fn fold_result(&mut self) -> R {
        let v = self.fold.finish(&self.run)?;
        if self.fold.is_whole() {
            return self.evaluate(v);
        }
        let out = &mut self.out;
        self.run.pipe(&self.fold.tail, v, &mut |v| out.emit(&v))
    }

    pub fn pulling(&mut self, null_input: bool) -> Result<(), Stop> {
        if null_input {
            return Ok(self.deliver(Value::Null)?);
        }
        loop {
            let mut got = self.run.feed.borrow_mut().pull(Asker::Loop);
            if matches!(got, Err(Pause::Wait)) {
                self.out.flush()?;
                got = self.run.feed.borrow_mut().pull(Asker::LoopAgain);
            }
            let v = match got {
                Ok(Some(v)) => v,
                Err(Pause::Parse(m)) => return Err(Stop::Parse(m)),
                Ok(None) | Err(Pause::Wait) => return Ok(()),
            };
            self.deliver(v)?;
            if self.run.feed.borrow().site.had_io {
                return Ok(());
            }
        }
    }

    fn source(&mut self, s: &Source, raw: bool, rest: &mut Vec<u8>) -> Result<(), Stop> {
        {
            let site = &mut self.run.feed.borrow_mut().site;
            site.name = s.name();
            site.line = 0;
        }
        let r = s
            .open()
            .map_err(Stop::Io)
            .and_then(|mut f| match (raw, self.slurp) {
                (false, _) => self.read_json(&mut f),
                (true, false) => self.read_raw(&mut f, rest),
                (true, true) => {
                    let from = rest.len();
                    let r = std::io::Read::read_to_end(&mut f, rest);
                    self.set_line(input::count_lines(&rest[from..]));
                    r?;
                    Ok(())
                }
            });
        let Err(Stop::Io(e)) = r else {
            return r;
        };
        if !self.slurp {
            self.out.flush()?;
        }
        say(&s.error(&e));
        self.run.feed.borrow_mut().site.had_io = true;
        Ok(())
    }

    pub fn files(&mut self, sources: &[Source], raw: bool) -> Result<(), Stop> {
        let mut rest = vec![];
        for (i, s) in sources.iter().enumerate() {
            if self.run.feed.borrow().site.had_io && !self.slurp {
                // jq finishes one more iteration after a file it could not open.
                let mut feed = Feed::new(sources[i..].to_vec(), raw, false, Mode::Values, false);
                std::mem::swap(&mut feed.site, &mut self.run.feed.borrow_mut().site);
                self.run.feed.replace(feed);
                self.pulling(false)?;
                break;
            }
            self.source(s, raw, &mut rest)?;
        }
        if raw && (self.slurp || !rest.is_empty()) {
            self.deliver(input::take_line(&mut rest, b""))?;
        } else if self.slurp && !raw {
            self.finish_fold()?;
        }
        Ok(())
    }

    /// Raw text: one string per line. The last line of a file continues into the next file.
    fn read_raw(&mut self, f: &mut File, rest: &mut Vec<u8>) -> Result<(), Stop> {
        let mut b = Buffer::default();
        let mut lines = 0;
        loop {
            if os::would_block(f) {
                self.out.flush()?;
            }
            if !b.fill(f)? {
                return Ok(());
            }
            while let Some(n) = memchr::memchr(b'\n', b.rest()) {
                lines += 1;
                let v = input::take_line(rest, &b.rest()[..n]);
                b.at += n + 1;
                self.set_line(lines);
                self.deliver(v)?;
            }
            rest.extend_from_slice(b.rest());
            b.clear();
        }
    }

    /// Streams a file's documents. Memory holds one buffer, plus the document that outgrew it,
    /// or a whole file of moderate size when a scan can answer the query.
    pub fn read_json(&mut self, f: &mut File) -> Result<(), Stop> {
        let mut c = Cursor::new();
        let left = os::bytes_left(f);
        let direct = !matches!(self.direct, Direct::General) && !self.out.unbuffered;
        let mut whole = direct && (1..=WHOLE_HINT).contains(&left);
        // A larger file is read whole only when one document fills more than the buffer, and
        // when no fold could take its elements one by one instead.
        let mut probe = direct
            && !whole
            && (1..=WHOLE_MAX).contains(&left)
            && !matches!(self.direct, Direct::Fields(_) | Direct::ByKey { .. })
            && matches!(
                self.fold.plan,
                Plan::Hold | Plan::Map(_) | Plan::MapCount(_)
            );
        if whole {
            // One more byte lets the last read find the end.
            c.b.expect(left + 1);
        }
        loop {
            if !whole && os::would_block(f) {
                self.out.flush()?;
                // The writer paused, so its document may be complete.
                c.want = 0;
            }
            match c.b.fill(f) {
                Ok(true) if whole && c.b.rest().len() <= WHOLE_MAX => continue,
                Ok(true) => {
                    if !c.bom_ready(false)? {
                        continue;
                    }
                    if std::mem::take(&mut probe) {
                        let at = skip_ws(c.b.all(), c.b.at);
                        let open = matches!(c.b.all().get(at), Some(b'{' | b'['));
                        if open && skip_deep(c.b.all(), at, 0).is_none() {
                            c.b.expect(left + 1);
                            whole = true;
                            continue;
                        }
                    }
                    let left = if c.first { os::bytes_left(f) } else { 0 };
                    self.pump(&mut c, left, false)?;
                }
                Ok(false) => break,
                Err(e) => {
                    if whole && c.bom_ready(false)? {
                        let left = if c.first { os::bytes_left(f) } else { 0 };
                        self.pump(&mut c, left, false)?;
                    }
                    return Err(e.into());
                }
            }
        }
        c.bom_ready(true)?;
        self.pump(&mut c, 0, true)?;
        if self.slurp {
            self.set_line(c.reader.line - 1);
        }
        Ok(())
    }

    /// Handles every complete document in the buffer; `left` bytes of a regular file follow it.
    pub fn pump(&mut self, c: &mut Cursor, left: usize, eof: bool) -> Result<(), Stop> {
        let from = c.b.at;
        // Bytes of the buffer that the reader's position already covers; a mark has no column.
        let mut counted = c.b.at;
        let mut lines = Lines::new(c.b.at, c.reader.line - 1);
        // A DEL inside a string is written as an escape, which the scans do not look for.
        let scan = memchr::memchr(127, c.b.rest()).is_none();
        while c.b.rest().len() >= c.want || eof {
            if c.reader.is_idle() {
                c.b.at = skip_ws(c.b.all(), c.b.at);
                let d = c.b.all();
                let at = c.b.at;
                if at >= d.len() {
                    break;
                }
                let start = at == skip_ws(d, from);
                // One document that fills the file: a scan may need to see where it ends.
                if eof
                    && start
                    && scan
                    && c.rows == Rows::Outside
                    && d[at] == b'['
                    && !self.slurp
                    && !matches!(self.direct, Direct::Fields(_) | Direct::Identity { .. })
                    && let Some(end) = self.direct_at(d, at, true)?
                {
                    c.b.at = end;
                    continue;
                }
                let folding = !self.slurp && !matches!(self.fold.plan, Plan::Hold);
                if folding && c.rows == Rows::Outside && d[at] == b'[' {
                    c.rows = Rows::First;
                    c.b.at += 1;
                    continue;
                }
                if c.rows != Rows::Outside {
                    let ch = d[at];
                    let bad = match ch {
                        b']' if c.rows == Rows::Next => "Expected another array element",
                        b',' if c.rows != Rows::Separator => "Expected value before ','",
                        _ => "",
                    };
                    if !bad.is_empty() {
                        c.reader.advance(&d[counted..=at]);
                        return Err(Stop::Parse(c.reader.at(bad)));
                    }
                    if ch == b']' {
                        c.b.at += 1;
                        c.rows = Rows::Outside;
                        self.set_line(lines.at(&c.b));
                        self.finish_fold()?;
                        continue;
                    }
                    if c.rows == Rows::Separator {
                        if ch == b',' {
                            c.rows = Rows::Next;
                            c.b.at += 1;
                        } else {
                            // The token reader finds out what is wrong with the rest.
                            c.reader.advance(&d[counted..at]);
                            c.reader.after_element();
                        }
                        continue;
                    }
                    c.rows = if matches!(ch, b'{' | b'[' | b'"') {
                        Rows::Nested
                    } else {
                        Rows::Scalar
                    };
                }
                let in_rows = c.rows != Rows::Outside;
                if scan && let Some(end) = self.scan_at(d, at, in_rows, eof && start)? {
                    if in_rows {
                        c.rows = Rows::Separator;
                    }
                    self.failed = false;
                    c.want = 0;
                    c.first = false;
                    c.b.at = end;
                    continue;
                }
                let doc = match &self.reading {
                    _ if in_rows => json::parse_element(c.b.rest(), eof, &mut self.keys),
                    Reading::Parts(w) if !self.slurp => {
                        json::parse_part(c.b.rest(), eof, &mut self.keys, w)
                    }
                    _ => json::parse_doc(c.b.rest(), eof, &mut self.keys),
                };
                match doc {
                    Ok((v, n)) => {
                        c.b.at += n;
                        c.want = 0;
                        c.first = false;
                        if in_rows {
                            c.rows = Rows::Separator;
                        }
                        if in_rows || self.slurp {
                            self.fold.feed(&self.run, v);
                            continue;
                        }
                        let r = self.evaluate(v);
                        if matches!(r, Err(Exc::Err(_))) {
                            self.set_line(lines.at(&c.b));
                        }
                        self.settle(r)?;
                        continue;
                    }
                    Err(Decline::More) if !eof => {
                        c.want = c.b.rest().len() * 4;
                        if c.first && (1..=WHOLE_MAX).contains(&left) {
                            c.b.expect(left + 1);
                            c.want = usize::MAX;
                        }
                        c.first = false;
                        break;
                    }
                    Err(_) => {
                        c.reader.advance(&c.b.all()[counted..at]);
                    }
                }
            }
            // A comma or bracket of the surrounding array ends a bare word.
            let d = c.b.all();
            let (d, ended) = match c.rows {
                Rows::Scalar => {
                    let rest = c.b.rest();
                    let end = memchr::memchr2(b',', b']', rest).unwrap_or(rest.len());
                    let end = match rest[..end].get(1..) {
                        Some(r) => memchr::memchr2(b':', b'}', r).map_or(end, |n| n + 1),
                        None => end,
                    };
                    (&d[..c.b.at + end], end < rest.len())
                }
                _ => (d, false),
            };
            let mut at = c.b.at;
            c.reader.around = usize::from(c.rows != Rows::Outside);
            let got = c.reader.record(d, &mut at, eof, ended);
            c.b.at = at;
            counted = at;
            let Some(v) = got? else {
                break;
            };
            c.want = 0;
            if self.slurp || c.rows != Rows::Outside {
                if c.rows != Rows::Outside {
                    c.rows = Rows::Separator;
                }
                self.fold.feed(&self.run, v);
            } else {
                self.set_line(lines.at(&c.b));
                self.deliver(v)?;
            }
            if c.reader.ended {
                break;
            }
        }
        c.reader
            .advance(&c.b.all()[counted..if eof { c.b.all().len() } else { c.b.at }]);
        if eof && c.rows != Rows::Outside {
            return Err(Stop::Parse(c.reader.at("Unfinished JSON term at EOF")));
        }
        Ok(())
    }

    /// Answers the document or element at `at` from its text, if possible.
    fn scan_at(&mut self, d: &[u8], at: usize, in_rows: bool, file: bool) -> R<Option<usize>> {
        if in_rows || self.slurp {
            if self.fold.only_checks() || self.fold.keeps_text() {
                let scalar = !matches!(d[at], b'{' | b'[' | b'"');
                if scalar && !in_rows {
                    return Ok(None);
                }
                let end = match scalar {
                    true => skip_scalar(d, at, Track::Ignore, false, &mut true),
                    false => skip_deep(d, at, 1),
                };
                if let Some(end) = end {
                    if self.fold.keeps_text() {
                        self.fold.keep_text(&d[at..end]);
                    } else {
                        self.fold.skip();
                    }
                }
                return Ok(end);
            }
            return Ok(self.fold.scan(&mut self.dup, d, at));
        }
        if !matches!(d[at], b'{' | b'[' | b'"') {
            return Ok(None);
        }
        // These need to know where the document ends.
        let framed = matches!(
            self.direct,
            Direct::ByKey { .. }
                | Direct::Document(DocPlan::MapNumber { .. })
                | Direct::Edit(EditPlan { each: true, .. })
        );
        if framed && !file {
            let Some(end) = skip_deep(d, at, 0) else {
                return Ok(None);
            };
            return self.direct_at(&d[..end], at, true);
        }
        self.direct_at(d, at, file)
    }

    /// `whole` says that the document has to end the text.
    pub fn direct_at(&mut self, d: &[u8], at: usize, whole: bool) -> R<Option<usize>> {
        let out = &mut self.out;
        let saved = out.buf.len();
        let f = out.fmt;
        let dup = &mut self.dup;
        let mut long = None;
        let hit = match &self.direct {
            Direct::General => return Ok(None),
            Direct::Identity { objects_only: true } if d[at] != b'{' => return Ok(None),
            Direct::Identity { .. } if f.sorted => doc::sorted(&mut out.buf, dup, d, at, whole, &f),
            Direct::Identity { .. } if f.compact => {
                identity::compact_or_whole(&mut out.buf, dup, d, at, whole, f.style, &mut long)
            }
            Direct::Identity { .. } => {
                let hit = identity::pretty(&mut out.buf, dup, d, at, whole, f.style);
                if hit.is_none() && whole {
                    out.buf.truncate(saved);
                    let file = &mut out.file;
                    let done = identity::pretty_file(&mut out.buf, dup, &d[at..], f.style, |b| {
                        let r = write_all(file, b);
                        b.clear();
                        r
                    })?;
                    if !done {
                        return Ok(None);
                    }
                    out.wrote(true)?;
                    return Ok(Some(d.len()));
                }
                hit
            }
            Direct::Fields(p) => {
                if d[at] != b'{' {
                    return Ok(None);
                }
                let lazy = self.seen >= 32 && self.kept * 4 < self.seen;
                let hit = p.run(&mut out.buf, &mut self.slots, dup, d, at, &f, lazy);
                if p.pred.is_some() && matches!(p.emit, Emit::Whole) {
                    self.seen += usize::from(hit.is_some());
                    self.kept += usize::from(matches!(hit, Some(Step::Emitted { .. })));
                }
                hit
            }
            Direct::Array(p) => {
                let mut s = Scratch {
                    slots: &mut self.slots,
                    dup,
                };
                p.run(&mut out.buf, &mut s, d, at, &f)
            }
            Direct::Document(p) => p.run(&mut out.buf, dup, d, at, whole, &f),
            Direct::Edit(p) => p.run(&mut out.buf, dup, d, at, whole, f.style),
            Direct::ByKey { plan, group } => {
                let mut s = Scratch {
                    slots: &mut self.slots,
                    dup,
                };
                by_key(&mut out.buf, &mut s, d, at, plan, *group, f.style)
            }
        };
        let fits = |end: usize| !whole || skip_ws(d, end) == d.len();
        match hit {
            Some(Step::Emitted { end, truthy }) if fits(end) => {
                if let Some(all) = long {
                    out.flush()?;
                    write_all(&mut out.file, all.of(d))?;
                    if f.style != write::Style::Join {
                        out.buf.push(b'\n');
                    }
                }
                out.wrote(truthy)?;
                Ok(Some(end))
            }
            Some(Step::Skipped { end }) if fits(end) => Ok(Some(end)),
            _ => {
                out.buf.truncate(saved);
                Ok(None)
            }
        }
    }
}
