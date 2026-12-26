//! What each command does with the records.
use crate::fault::{Fault, Res, bad_utf8};
use crate::number::{Moments, Number};
use crate::out::{Out, Writer, push};
use crate::parse::{Dialect, Exact, Index, Kind, Record, count_lines, unescape};
use memchr::memmem::Finder;
use std::cmp::Ordering;

/// Where a record is, for the few sinks that need to know.
pub struct Place<'a> {
    /// Absolute byte offset.
    pub offset: u64,
    /// Physical line, computed on demand.
    pub line: &'a dyn Fn() -> u64,
}

pub trait Sink {
    fn row(&mut self, r: &impl Record, at: &Place) -> Res<()>;

    fn out(&mut self) -> Option<&mut Out> {
        None
    }

    /// Called with each piece of input before its records.
    fn begin(&mut self, _data: &[u8]) {}

    /// Whether the next `max` records only have to be counted.
    fn counts_only(&self, _max: u64) -> bool {
        false
    }

    fn skip(&mut self, _rows: u64) {}

    /// Takes complete LF-terminated records without quotes or CRs, or declines.
    fn plain(&mut self, _data: &[u8]) -> bool {
        false
    }

    /// Takes all records of an index at once, or declines.
    fn batch(&mut self, _data: &[u8], _index: &Index, _base: u64) -> bool {
        false
    }

    /// The fields before an unclosed quote at the end of the input.
    fn partial(&mut self, _r: &Exact, _at: &Place) -> Res<()> {
        Ok(())
    }
}

#[derive(Default)]
pub struct Count(pub u64);

impl Sink for Count {
    fn row(&mut self, _: &impl Record, _: &Place) -> Res<()> {
        self.0 += 1;
        Ok(())
    }
    fn counts_only(&self, _: u64) -> bool {
        true
    }
    fn skip(&mut self, rows: u64) {
        self.0 += rows;
    }
}

/// Offsets of every `stride`-th record.
pub struct Offsets {
    pub stride: u64,
    pub rows: u64,
    pub offsets: Vec<u64>,
}

impl Sink for Offsets {
    fn row(&mut self, _: &impl Record, at: &Place) -> Res<()> {
        if self.rows.is_multiple_of(self.stride) {
            self.offsets.push(at.offset);
        }
        self.rows += 1;
        Ok(())
    }

    fn batch(&mut self, data: &[u8], index: &Index, base: u64) -> bool {
        let first = self.rows.next_multiple_of(self.stride) - self.rows;
        for i in (first..index.len() as u64).step_by(self.stride as usize) {
            self.offsets
                .push(base + index.start(data, i as usize) as u64);
        }
        self.rows += index.len() as u64;
        true
    }
}

pub struct Stats {
    pub column: usize,
    quote: u8,
    pub values: Moments,
    scratch: Vec<u8>,
}

impl Stats {
    pub fn new(column: usize, quote: u8, values: Moments) -> Stats {
        Stats {
            column,
            quote,
            values,
            scratch: vec![],
        }
    }
}

impl Sink for Stats {
    #[inline]
    fn row(&mut self, r: &impl Record, _: &Place) -> Res<()> {
        if self.column < r.len() {
            let (mut s, kind) = r.field(self.column);
            if kind == Kind::Escaped {
                unescape(s, self.quote, &mut self.scratch);
                s = &self.scratch;
            }
            if let Some(n) = Number::parse(s) {
                self.values.add(n.as_f64());
            }
        }
        Ok(())
    }
}

/// Rewrites every record; serves `to-tsv`.
pub struct Rewrite {
    out: Out,
    w: Writer,
    delim: u8,
    simple: bool,
}

impl Rewrite {
    pub fn tsv(d: Dialect, comment: Option<u8>, out: Out) -> Rewrite {
        Rewrite {
            out,
            w: Writer::tsv(d, comment),
            delim: d.delim,
            simple: d.quote == b'"',
        }
    }
}

impl Sink for Rewrite {
    fn begin(&mut self, data: &[u8]) {
        self.w.begin(data);
    }

    fn row(&mut self, r: &impl Record, _: &Place) -> Res<()> {
        self.w.row(&mut self.out.buf, r);
        Ok(())
    }

    fn out(&mut self) -> Option<&mut Out> {
        Some(&mut self.out)
    }

    fn plain(&mut self, data: &[u8]) -> bool {
        if !self.simple || self.delim != b'\t' && memchr::memchr(b'\t', data).is_some() {
            return false;
        }
        let (from, delim) = (self.out.buf.len(), self.delim);
        self.out.buf.extend_from_slice(data);
        for b in &mut self.out.buf[from..] {
            *b = if *b == delim { b'\t' } else { *b };
        }
        true
    }
}

pub struct Slice {
    pub out: Out,
    w: Writer,
    pub rows: u64,
    start: u64,
    end: u64,
}

impl Slice {
    pub fn new(d: Dialect, comment: Option<u8>, start: u64, len: Option<u64>, out: Out) -> Slice {
        Slice {
            out,
            w: Writer::same(d, comment),
            rows: 0,
            start,
            end: len.map_or(u64::MAX, |n| start.saturating_add(n)),
        }
    }

    pub fn done(&self) -> bool {
        self.rows >= self.end
    }
}

impl Sink for Slice {
    fn row(&mut self, r: &impl Record, _: &Place) -> Res<()> {
        if (self.start..self.end).contains(&self.rows) {
            self.w.row(&mut self.out.buf, r);
        }
        self.rows += 1;
        Ok(())
    }

    fn out(&mut self) -> Option<&mut Out> {
        Some(&mut self.out)
    }

    fn counts_only(&self, max: u64) -> bool {
        self.done() || self.rows.saturating_add(max) <= self.start
    }

    fn skip(&mut self, rows: u64) {
        self.rows += rows;
    }

    fn batch(&mut self, data: &[u8], index: &Index, _: u64) -> bool {
        if !index.verbatim() {
            return false;
        }
        let n = index.len() as u64;
        let clip = |row: u64| (row.saturating_sub(self.rows)).min(n) as usize;
        let (from, to) = (clip(self.start), clip(self.end));
        if from < to {
            let bytes = &data[index.start(data, from)..index.start(data, to)];
            self.out.buf.extend_from_slice(bytes);
        }
        self.rows += n;
        true
    }
}

pub struct Select {
    out: Out,
    w: Writer,
    columns: Vec<usize>,
    delim: u8,
}

impl Select {
    pub fn new(d: Dialect, comment: Option<u8>, columns: Vec<usize>, out: Out) -> Select {
        Select {
            out,
            w: Writer::same(d, comment),
            columns,
            delim: d.delim,
        }
    }

    pub fn width(&self) -> usize {
        self.columns.len()
    }
}

impl Sink for Select {
    #[inline]
    fn row(&mut self, r: &impl Record, _: &Place) -> Res<()> {
        let (buf, n) = (&mut self.out.buf, r.len());
        if let [c] = self.columns[..]
            && (c >= n || r.field(c).0.is_empty())
        {
            self.w.empty(buf);
            return Ok(());
        }
        for (i, c) in self.columns.iter().enumerate() {
            if i > 0 {
                buf.push(self.delim);
            }
            if *c < n {
                self.w.field(buf, i, r, *c);
            }
        }
        buf.push(b'\n');
        Ok(())
    }

    fn out(&mut self) -> Option<&mut Out> {
        Some(&mut self.out)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Eq,
    Ne,
    Contains,
    Gt,
    Lt,
    Ge,
    Le,
}

impl Op {
    fn holds(self, o: Ordering) -> bool {
        match self {
            Op::Gt => o.is_gt(),
            Op::Ge => o.is_ge(),
            Op::Lt => o.is_lt(),
            Op::Le => o.is_le(),
            Op::Eq | Op::Ne | Op::Contains => unreachable!("not an ordering"),
        }
    }
}

/// `column op value`; orderings are numeric when `value` is a number.
struct Predicate {
    column: usize,
    op: Op,
    value: Vec<u8>,
    number: Option<Number>,
    finder: Finder<'static>,
    quote: u8,
    scratch: Vec<u8>,
}

impl Predicate {
    fn matches(&self, s: &[u8]) -> bool {
        match (self.op, self.number) {
            (Op::Eq, _) => s == self.value,
            (Op::Ne, _) => s != self.value,
            (Op::Contains, _) => self.finder.find(s).is_some(),
            (op, None) => op.holds(s.cmp(&self.value)),
            (op, Some(want)) => Number::parse(s).is_some_and(|n| op.holds(n.cmp(want))),
        }
    }

    fn holds(&mut self, r: &impl Record) -> bool {
        // A missing column compares like an empty one.
        if self.column >= r.len() {
            return self.matches(b"");
        }
        let (s, kind) = r.field(self.column);
        if kind != Kind::Escaped {
            return self.matches(s);
        }
        let mut scratch = std::mem::take(&mut self.scratch);
        unescape(s, self.quote, &mut scratch);
        let hit = self.matches(&scratch);
        self.scratch = scratch;
        hit
    }
}

pub struct Filter {
    out: Out,
    w: Writer,
    test: Predicate,
    delim: u8,
    sparse: bool,
}

impl Filter {
    pub fn new(
        d: Dialect,
        comment: Option<u8>,
        column: usize,
        op: Op,
        value: &str,
        out: Out,
    ) -> Filter {
        Filter {
            out,
            w: Writer::same(d, comment),
            test: Predicate {
                column,
                op,
                value: value.into(),
                number: Number::parse(value.as_bytes()),
                finder: Finder::new(value).into_owned(),
                quote: d.quote,
                scratch: vec![],
            },
            delim: d.delim,
            sparse: matches!(op, Op::Eq | Op::Contains) && value.len() >= 2,
        }
    }

    pub fn keep(&mut self, r: &impl Record) {
        self.w.row(&mut self.out.buf, r);
    }
}

impl Sink for Filter {
    #[inline]
    fn row(&mut self, r: &impl Record, _: &Place) -> Res<()> {
        if self.test.holds(r) {
            self.w.row(&mut self.out.buf, r);
        }
        Ok(())
    }

    fn out(&mut self) -> Option<&mut Out> {
        Some(&mut self.out)
    }

    /// Searches for the value itself and only parses the lines that contain it.
    fn plain(&mut self, data: &[u8]) -> bool {
        if !self.sparse {
            return false;
        }
        let (mut at, mut hits) = (0, 0);
        let from = self.out.buf.len();
        while let Some(p) = self.test.finder.find(&data[at..]) {
            hits += 1;
            // Splitting lines pays off only while hits are rare.
            if hits > 16 && hits * 512 > at + p {
                self.out.buf.truncate(from);
                self.sparse = false;
                return false;
            }
            let hit = at + p;
            let start = memchr::memrchr(b'\n', &data[at..hit]).map_or(at, |i| at + i + 1);
            let Some(end) = memchr::memchr(b'\n', &data[hit..]).map(|i| hit + i) else {
                break;
            };
            let mut fields = data[start..end].split(|b| *b == self.delim);
            if fields
                .nth(self.test.column)
                .is_some_and(|s| self.test.matches(s))
            {
                self.out.buf.extend_from_slice(&data[start..=end]);
            }
            at = end + 1;
        }
        true
    }
}

/// Keys of JSON objects, each with the quotes of the values around it.
struct Keys {
    /// `{"a":"`, `","b":"`, ...
    open: Vec<Vec<u8>>,
    /// Sorted numbers N of columns named `_extra_N`.
    extras: Vec<u64>,
}

enum Shape {
    Array { blank: bool },
    Object(Keys),
}

pub struct Json {
    out: Out,
    shape: Shape,
    /// A bad header name is only reported once a record needs it.
    bad_header: Option<(u64, usize)>,
    quote: u8,
    valid: bool,
    clean: bool,
    scratch: Vec<u8>,
}

fn escaped(out: &mut Vec<u8>, s: &[u8]) {
    let special = |b: &u8| *b < 0x20 || *b == b'"' || *b == b'\\';
    let mut rest = s;
    while let Some(p) = rest.iter().position(special) {
        push(out, &rest[..p]);
        match rest[p] {
            b'"' => out.extend_from_slice(b"\\\""),
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\t' => out.extend_from_slice(b"\\t"),
            0x08 => out.extend_from_slice(b"\\b"),
            0x0C => out.extend_from_slice(b"\\f"),
            b => out.extend_from_slice(format!("\\u{b:04x}").as_bytes()),
        }
        rest = &rest[p + 1..];
    }
    push(out, rest);
}

impl Json {
    fn new(shape: Shape, quote: u8, out: Out) -> Json {
        Json {
            out,
            shape,
            bad_header: None,
            quote,
            valid: false,
            clean: false,
            scratch: vec![],
        }
    }

    pub fn arrays(quote: u8, blank: bool, out: Out) -> Json {
        Json::new(Shape::Array { blank }, quote, out)
    }

    pub fn objects(names: Res<Vec<String>>, quote: u8, out: Out) -> Json {
        let mut keys = Keys {
            open: vec![],
            extras: vec![],
        };
        let mut bad_header = None;
        match names {
            Ok(names) => {
                for (i, name) in names.iter().enumerate() {
                    let mut key = if i == 0 { b"{\"" } else { &b"\",\""[..] }.to_vec();
                    escaped(&mut key, name.as_bytes());
                    key.extend_from_slice(b"\":\"");
                    keys.open.push(key);
                    keys.extras.extend(
                        name.strip_prefix("_extra_")
                            .and_then(|n| n.parse().ok().filter(|v: &u64| v.to_string() == n)),
                    );
                }
                keys.extras.sort_unstable();
            }
            Err(Fault::Utf8 { line, byte }) => bad_header = Some((line, byte)),
            Err(_) => unreachable!("only UTF-8 errors come from names"),
        }
        Json {
            bad_header,
            ..Json::new(Shape::Object(keys), quote, out)
        }
    }

    /// Total length of the keys: long ones multiply the output of one read.
    pub fn key_bytes(&self) -> usize {
        match &self.shape {
            Shape::Object(k) => k.open.iter().map(|o| o.len()).sum(),
            Shape::Array { .. } => 0,
        }
    }

    /// `prior` fields of the record were written before field `i`.
    fn bad_field(&mut self, r: &impl Record, i: usize, at: usize, place: &Place) -> Fault {
        let mut line = (place.line)();
        let mut decoded = |i: usize| {
            let (s, kind) = r.field(i);
            if kind == Kind::Escaped {
                unescape(s, self.quote, &mut self.scratch);
            } else {
                self.scratch.clear();
                self.scratch.extend_from_slice(s);
            }
            (self.scratch.clone(), kind)
        };
        for prior in 0..i {
            let (s, kind) = decoded(prior);
            // Upstream does not count breaks inside leniently kept quotes.
            if kind != Kind::Plain {
                line += count_lines(&s);
            }
        }
        let (s, _) = decoded(i);
        Fault::Utf8 {
            line: line + count_lines(&s[..at]),
            byte: at + 1,
        }
    }
}

impl Sink for Json {
    fn begin(&mut self, data: &[u8]) {
        self.valid = std::str::from_utf8(data).is_ok();
        let quote = self.quote;
        let dirty = |b: &u8| {
            (*b < 0x20) & (*b != b'\n') & (*b != b'\r')
                | (*b == b'\\')
                | (*b == b'"') & (quote != b'"')
        };
        self.clean = data
            .chunks(256)
            .all(|c| !c.iter().fold(false, |any, b| any | dirty(b)));
    }

    #[inline]
    fn row(&mut self, r: &impl Record, at: &Place) -> Res<()> {
        let n = r.len();
        if n == 0 {
            if let Shape::Array { blank: true } = self.shape {
                self.out.buf.extend_from_slice(b"[]\n");
            }
            return Ok(());
        }
        if let Some((line, byte)) = self.bad_header {
            return Err(Fault::Utf8 { line, byte });
        }
        let mut extra = 1u64;
        for i in 0..n {
            let (s, kind) = r.field(i);
            if !self.valid {
                let checked = if kind == Kind::Escaped {
                    unescape(s, self.quote, &mut self.scratch);
                    &self.scratch
                } else {
                    s
                };
                if let Some(bad) = bad_utf8(checked) {
                    return Err(self.bad_field(r, i, bad, at));
                }
            }
            let buf = &mut self.out.buf;
            match &self.shape {
                Shape::Array { .. } if i == 0 => buf.extend_from_slice(b"[\""),
                Shape::Array { .. } => push(buf, b"\",\""),
                Shape::Object(keys) => match keys.open.get(i) {
                    Some(key) => push(buf, key),
                    None => {
                        while keys.extras.binary_search(&extra).is_ok() {
                            extra += 1;
                        }
                        let sep = if i == 0 { "{" } else { "\"," };
                        buf.extend_from_slice(format!("{sep}\"_extra_{extra}\":\"").as_bytes());
                        extra += 1;
                    }
                },
            }
            match kind {
                Kind::Plain if self.clean && !r.irregular() => push(buf, s),
                Kind::Quoted if self.clean && !r.special() => push(buf, s),
                Kind::Escaped => {
                    unescape(s, self.quote, &mut self.scratch);
                    escaped(buf, &self.scratch);
                }
                _ => escaped(buf, s),
            }
        }
        let buf = &mut self.out.buf;
        match &self.shape {
            Shape::Array { .. } => buf.extend_from_slice(b"\"]\n"),
            Shape::Object(keys) => {
                for key in keys.open.iter().skip(n) {
                    push(buf, key);
                }
                buf.extend_from_slice(b"\"}\n");
            }
        }
        Ok(())
    }

    fn out(&mut self) -> Option<&mut Out> {
        Some(&mut self.out)
    }

    fn partial(&mut self, r: &Exact, at: &Place) -> Res<()> {
        // A bad field is reported before the unclosed quote that follows it.
        self.row(r, at)
    }
}
