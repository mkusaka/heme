//! `to-json` and `dump`.
use super::columns::{count_breaks, distinct_names};
use super::plain::{Step, copy_wild, crlf_only, drive};
use super::stream::CHUNK;
use crate::fault::{Fault, Res, bad_utf8};
use crate::host::Host;
use crate::out::{CAP, Out, copy_into, has_any};
use heme_csv::simd::V64;
use heme_csv::{FieldSink, FieldSpan, Options, PlainSink, QuotedSink, Quoting, Row};

/// The keys of the objects, encoded once.
#[derive(Default)]
struct Keys {
    n: usize,
    /// Everything between two values: `{"a":"`, `","b":"`, and so on, followed
    /// by 32 spare bytes for wide copies.
    open: Vec<u8>,
    /// Where each of them starts, and the end of the last.
    at: Vec<usize>,
    /// Numbers N for which there is a column `_extra_N`, as inclusive ranges.
    taken: Vec<(u64, u64)>,
    /// A header that is not UTF-8. Only a record that needs it reports that.
    bad: Option<(usize, usize)>,
}

/// The number in `_extra_N`, if it is spelled the way it would be generated.
fn extra_number(name: &str) -> Option<u64> {
    let digits = name.strip_prefix("_extra_")?;
    digits
        .parse()
        .ok()
        .filter(|n: &u64| n.to_string() == digits)
}

fn merge_ranges(mut numbers: Vec<u64>) -> Vec<(u64, u64)> {
    numbers.sort_unstable();
    let mut ranges: Vec<(u64, u64)> = vec![];
    for n in numbers {
        match ranges.last_mut() {
            Some(last) if n <= last.1.saturating_add(1) => last.1 = n,
            _ => ranges.push((n, n)),
        }
    }
    ranges
}

impl Keys {
    fn new(data: &[u8], spans: &[FieldSpan], o: &Options) -> Keys {
        let mut keys = Keys {
            n: spans.len(),
            ..Keys::default()
        };
        let names = match distinct_names(data, spans, o) {
            Ok(names) => names,
            Err(Fault::Utf8 { line, byte }) => {
                keys.bad = Some((line, byte));
                return keys;
            }
            Err(_) => unreachable!("only UTF-8 errors come from names"),
        };
        let mut open = Out::default();
        for (i, name) in names.iter().enumerate() {
            keys.at.push(open.len);
            open.append(if i == 0 { b"{\"" } else { b"\",\"" });
            write_escaped(&mut open, name.as_bytes());
            open.append(b"\":\"");
        }
        keys.at.push(open.len);
        open.append(&[0; 32]);
        open.buf.truncate(open.len);
        keys.open = open.buf;
        keys.taken = merge_ranges(names.iter().filter_map(|n| extra_number(n)).collect());
        keys
    }

    /// The bytes before value `i`.
    #[inline(always)]
    fn key(&self, i: usize) -> &[u8] {
        &self.open[self.at[i]..self.at[i + 1]]
    }

    /// The length of all keys together.
    fn len(&self) -> usize {
        self.at.last().copied().unwrap_or(0)
    }

    /// The number for the next field without a column.
    fn free(&self, n: u64) -> u64 {
        let i = self.taken.partition_point(|r| r.1 < n);
        match self.taken.get(i) {
            Some(r) if r.0 <= n => r.1 + 1,
            _ => n,
        }
    }
}

/// Writes the inside of a JSON string.
pub fn write_escaped(out: &mut Out, s: &[u8]) {
    let special = |b: &u8| *b < 0x20 || *b == b'"' || *b == b'\\';
    let mut rest = s;
    while let Some(p) = rest.iter().position(special) {
        out.append(&rest[..p]);
        match rest[p] {
            b'"' => out.append(b"\\\""),
            b'\\' => out.append(b"\\\\"),
            b'\n' => out.append(b"\\n"),
            b'\r' => out.append(b"\\r"),
            b'\t' => out.append(b"\\t"),
            0x08 => out.append(b"\\b"),
            0x0C => out.append(b"\\f"),
            b => out.append(format!("\\u{b:04x}").as_bytes()),
        }
        rest = &rest[p + 1..];
    }
    out.append(rest);
}

/// Writes the inside of a JSON string for text in which only quotes and LFs
/// need escaping. A quote is one input byte, or two if it is doubled, and then
/// takes the same room. Returns the number of LFs.
fn write_clean(out: &mut Out, s: &[u8], doubled: bool) -> usize {
    out.ensure(2 * s.len());
    let to = &mut out.buf[out.len..];
    let (mut at, mut len, mut breaks) = (0, 0, 0);
    while let Some(p) = memchr::memchr2(b'"', b'\n', &s[at..]) {
        let stop = at + p;
        len = copy_into(to, len, &s[at..stop]);
        let lf = s[stop] == b'\n';
        to[len..len + 2].copy_from_slice(if lf { b"\\n" } else { b"\\\"" });
        len += 2;
        breaks += usize::from(lf);
        at = stop + 1 + usize::from(doubled && !lf);
    }
    len = copy_into(to, len, &s[at..]);
    out.len += len;
    breaks
}

/// What a chunk needs to become JSON.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Text {
    /// Backslashes, control characters, lone CRs, or both quotes and CRs.
    Other,
    /// Only quotes and LFs need escaping.
    Quoted { ascii: bool },
    /// No quotes, and either LFs or CRLFs.
    Plain { crlf: bool, ascii: bool },
}

pub fn classify(data: &[u8], quote: u8) -> Text {
    let (mut quotes, mut crlf, mut high) = (false, false, false);
    let mut at = 0;
    while at + 64 <= data.len() {
        let v = V64::load(data, at);
        let (lf, cr) = (v.eq(b'\n'), v.eq(b'\r'));
        let control = v.below(0x20);
        // LF and CR are the only control characters that are fine.
        if v.eq(b'\\').any() || control.count() != (lf | cr).count() {
            return Text::Other;
        }
        high |= v.below(0x80).count() != 64;
        quotes |= v.eq(quote).any();
        if cr.any() {
            crlf = true;
            if !crlf_only(data, at + 64, cr.bits(), lf.bits()) {
                return Text::Other;
            }
        }
        at += 64;
    }
    for (i, b) in data.iter().enumerate().skip(at) {
        match b {
            b'\\' => return Text::Other,
            b'\r' if data.get(i + 1) != Some(&b'\n') => return Text::Other,
            b'\r' => crlf = true,
            b'\n' => {}
            0..0x20 => return Text::Other,
            _ => high |= *b >= 0x80,
        }
        quotes |= *b == quote;
    }
    match (quotes, crlf) {
        (true, true) => Text::Other,
        (true, false) => Text::Quoted { ascii: !high },
        (false, crlf) => Text::Plain { crlf, ascii: !high },
    }
}

/// Whether only quotes and LFs need escaping, and everything is ASCII.
pub fn is_clean(data: &[u8]) -> bool {
    let clean = [
        Text::Quoted { ascii: true },
        Text::Plain {
            crlf: false,
            ascii: true,
        },
    ];
    clean.contains(&classify(data, b'"'))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Array,
    Object,
}

/// Which fields the sink gets, and what it has to check.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Decoded fields. `valid` says that the chunk was UTF-8.
    General { valid: bool },
    /// Raw fields of a chunk in which only quotes and LFs need escaping.
    Clean,
}

pub struct Json {
    pub out: Out,
    shape: Shape,
    keys: Keys,
    /// Whether a blank line becomes `[]`.
    blank: bool,
    mode: Mode,
    col: usize,
    extra: u64,
    /// The line of the current field.
    pub line: usize,
    /// The output length and line at the start of the record.
    row: (usize, usize),
    /// The first field that is not UTF-8. Nothing is written after it.
    pub bad: Option<(usize, usize)>,
}

impl Json {
    /// Arrays; with `blank`, also for blank lines.
    pub fn arrays(blank: bool) -> Json {
        Json {
            out: Out::default(),
            shape: Shape::Array,
            keys: Keys::default(),
            blank,
            mode: Mode::General { valid: false },
            col: 0,
            extra: 1,
            line: 1,
            row: (0, 1),
            bad: None,
        }
    }

    /// Objects with the names in the header record, which starts at `line`.
    pub fn objects(data: &[u8], spans: &[FieldSpan], o: &Options, line: usize) -> Json {
        let mut keys = Keys::new(data, spans, o);
        if let Some(bad) = &mut keys.bad {
            bad.0 += line - 1;
        }
        Json {
            shape: Shape::Object,
            keys,
            ..Json::arrays(false)
        }
    }

    /// Long keys can make the output much longer than the input.
    pub fn is_wide(&self) -> bool {
        self.keys.len() > 1024
    }

    /// Prepares for `chunk`, which follows `carry`. `known` says that the chunk
    /// was already found to be clean.
    pub fn begin(&mut self, carry: &[u8], chunk: &[u8], known: bool, o: &Options, line: usize) {
        self.line = line;
        let ascii = |b: u8| b < 0x80;
        let clean = known && carry.is_empty()
            || o.quote == b'"' && carry.len() <= CHUNK && is_clean(carry) && is_clean(chunk);
        self.mode = if clean {
            Mode::Clean
        } else {
            // Splitting valid text at ASCII bytes gives valid fields.
            let valid = carry.is_empty()
                && ascii(o.delimiter)
                && ascii(o.quote)
                && std::str::from_utf8(chunk).is_ok();
            Mode::General { valid }
        };
    }

    /// Prepares for single records.
    pub fn begin_record(&mut self, line: usize) {
        self.line = line;
        self.mode = Mode::General { valid: false };
    }

    /// Writes everything up to the opening quote of the next value.
    #[inline]
    fn open(&mut self) {
        if self.col < self.keys.n {
            self.out.append(self.keys.key(self.col));
        } else if self.shape == Shape::Array {
            self.out
                .append(if self.col == 0 { b"[\"" } else { b"\",\"" });
        } else {
            let n = self.keys.free(self.extra);
            self.extra = n.wrapping_add(1);
            let before = if self.col == 0 { "{" } else { "\"," };
            self.out
                .append(format!("{before}\"_extra_{n}\":\"").as_bytes());
        }
    }

    /// Writes everything after the last value.
    #[inline(always)]
    fn close(&mut self) {
        if self.shape == Shape::Array {
            return self.out.append(b"\"]\n");
        }
        if self.col < self.keys.n {
            let keys = &self.keys;
            self.out.append(&keys.open[keys.at[self.col]..keys.len()]);
        }
        self.out.append(b"\"}\n");
    }

    #[inline(always)]
    fn end_row(&mut self, row: Row) {
        if row.fields > 0 {
            self.close();
        } else if self.blank {
            self.out.append(b"[]\n");
        }
        (self.col, self.extra, self.line) = (0, 1, row.line);
    }

    /// Writes whole plain lines and returns how much of `data` that was. It
    /// stops at a record with more fields than names. `clean` tells that the
    /// rest is `Mode::Clean`.
    pub fn plain(
        &mut self,
        host: &mut dyn Host,
        data: &[u8],
        o: &Options,
        rows: &mut usize,
        clean: &mut bool,
    ) -> Res<usize> {
        if self.bad.is_some() || self.keys.bad.is_some() || o.quote != b'"' {
            return Ok(0);
        }
        let text = classify(data, b'"');
        let valid = |ascii| ascii || o.delimiter < 0x80 && std::str::from_utf8(data).is_ok();
        let crlf = match text {
            Text::Plain { crlf, ascii } if valid(ascii) => crlf,
            Text::Quoted { ascii } => {
                *clean = valid(ascii);
                return Ok(0);
            }
            _ => return Ok(0),
        };
        let object = self.shape == Shape::Object;
        if object && self.keys.n == 0 {
            return Ok(0);
        }
        let p = PlainLines {
            data,
            delim: o.delimiter,
            crlf,
            keys: &self.keys,
            blank: self.blank,
        };
        let fixed = self.keys.len() + 640;
        let room =
            |line: usize| CAP.min(fixed) + if object { line + fixed } else { 3 * line + 128 };
        let wide = object && self.is_wide();
        drive(host, &mut self.out, data, wide, room, rows, |at, out| {
            if object {
                p.run::<true>(at, out)
            } else {
                p.run::<false>(at, out)
            }
        })
    }
}

/// Lines without quotes in which nothing needs escaping.
struct PlainLines<'a> {
    data: &'a [u8],
    delim: u8,
    crlf: bool,
    keys: &'a Keys,
    blank: bool,
}

impl PlainLines<'_> {
    /// Writes what precedes value `col` and the value. `None` if it might not
    /// fit.
    #[inline(always)]
    fn value<const OBJECT: bool>(
        &self,
        to: &mut [u8],
        len: usize,
        col: usize,
        start: usize,
        end: usize,
    ) -> Option<usize> {
        let (n, data) = (end - start, self.data);
        // Short pieces are copied as 32 bytes, whatever their length.
        let mut wild = None;
        if n <= 32
            && let Some(room) = to.get_mut(len..).and_then(<[u8]>::first_chunk_mut::<64>)
            && let Some(value) = data.get(start..).and_then(<[u8]>::first_chunk::<32>)
        {
            wild = Some((room, value));
        }
        if !OBJECT {
            // The fourth byte is overwritten by the value.
            let (open, k) = if col == 0 {
                (*b"[\"  ", 2)
            } else {
                (*b"\",\" ", 3)
            };
            if let Some((room, value)) = wild {
                room[..4].copy_from_slice(&open);
                room[k..k + 32].copy_from_slice(value);
                return Some(len + k + n);
            }
            if to.len() - len < k + n {
                return None;
            }
            let len = copy_into(to, len, &open[..k]);
            return Some(copy_into(to, len, &data[start..end]));
        }
        let bounds = self.keys.at.get(col..col + 2)?;
        let k = bounds[1] - bounds[0];
        if k <= 32
            && let Some((room, value)) = wild
            && let Some(key) = self
                .keys
                .open
                .get(bounds[0]..)
                .and_then(<[u8]>::first_chunk::<32>)
        {
            room[..32].copy_from_slice(key);
            room[k..k + 32].copy_from_slice(value);
            return Some(len + k + n);
        }
        if to.len() - len < k + n {
            return None;
        }
        let len = copy_into(to, len, self.keys.key(col));
        Some(copy_into(to, len, &data[start..end]))
    }

    /// Writes the end of a record with `n` fields.
    #[inline(always)]
    fn end<const OBJECT: bool>(&self, to: &mut [u8], len: usize, n: usize) -> Option<usize> {
        let mut len = len;
        if OBJECT && n < self.keys.n {
            // The missing values are empty.
            let rest = &self.keys.open[self.keys.at[n]..self.keys.len()];
            if to.len() - len < rest.len() {
                return None;
            }
            len = copy_into(to, len, rest);
        }
        let close = if OBJECT { b"\"}\n" } else { b"\"]\n" };
        to.get_mut(len..len + 3)?.copy_from_slice(close);
        Some(len + 3)
    }

    /// Writes records from `from` on until the buffer is full.
    fn run<const OBJECT: bool>(&self, from: usize, out: &mut Out) -> Step {
        let data = self.data;
        let mut step = Step {
            next: from,
            len: out.len,
            ..Step::default()
        };
        let to = &mut out.buf[..];
        let (mut len, mut start, mut col, mut base) = (out.len, from, 0, from);
        macro_rules! value {
            ($stop:expr) => {{
                if OBJECT && col >= self.keys.n {
                    return Step {
                        extra: true,
                        ..step
                    };
                }
                let Some(end) = self.value::<OBJECT>(to, len, col, start, $stop) else {
                    return step;
                };
                len = end;
                col += 1;
            }};
        }
        macro_rules! end_row {
            ($lf:expr) => {{
                let (lf, first) = ($lf, step.next);
                let stop = lf - usize::from(self.crlf && lf > first && data[lf - 1] == b'\r');
                if first < stop {
                    value!(stop);
                    let Some(end) = self.end::<OBJECT>(to, len, col) else {
                        return step;
                    };
                    len = end;
                } else if !OBJECT && self.blank {
                    let Some(room) = to.get_mut(len..len + 3) else {
                        return step;
                    };
                    room.copy_from_slice(b"[]\n");
                    len += 3;
                }
                step = Step {
                    next: lf + 1,
                    rows: step.rows + 1,
                    len,
                    extra: false,
                };
                start = lf + 1;
                col = 0;
            }};
        }
        while base + 64 <= data.len() {
            let v = V64::load(data, base);
            let ends = v.eq(b'\n').bits();
            let mut seps = ends | v.eq(self.delim).bits();
            while seps != 0 {
                let bit = seps.trailing_zeros() as usize;
                seps &= seps - 1;
                if ends >> bit & 1 == 0 {
                    value!(base + bit);
                    start = base + bit + 1;
                } else {
                    end_row!(base + bit);
                }
            }
            base += 64;
        }
        while base < data.len() {
            if data[base] == self.delim {
                value!(base);
                start = base + 1;
            } else if data[base] == b'\n' {
                end_row!(base);
            }
            base += 1;
        }
        step
    }
}

impl FieldSink for Json {
    #[inline]
    fn unescape(&self) -> bool {
        self.mode != Mode::Clean
    }

    fn on_field(&mut self, field: &[u8], _o: &Options, span: FieldSpan) {
        if self.bad.is_some() {
            return;
        }
        if self.col == 0 {
            self.row = (self.out.len, self.line);
            self.bad = self.keys.bad;
            if self.bad.is_some() {
                return;
            }
        }
        if let Mode::General { valid } = self.mode {
            if !valid && let Some(at) = bad_utf8(field) {
                self.out.len = self.row.0;
                self.bad = Some((self.line + count_breaks(&field[..at]), at + 1));
                return;
            }
            self.open();
            write_escaped(&mut self.out, field);
            // Upstream does not count breaks inside of leniently kept quotes.
            if span.quoting != Quoting::Plain && has_any(field, b'\n', b'\r', b'\r') {
                self.line += count_breaks(field);
            }
        } else {
            self.open();
            if span.quoting == Quoting::Plain && !has_any(field, b'"', b'"', b'"') {
                self.out.append(field);
            } else {
                let doubled = span.quoting == Quoting::Escaped;
                self.line += write_clean(&mut self.out, field, doubled);
            }
        }
        self.col += 1;
    }

    fn on_row(&mut self, row: Row) {
        if self.bad.is_none() {
            self.end_row(row);
        }
    }
}

impl PlainSink for Json {
    fn accepts(&self) -> bool {
        self.bad.is_none() && self.keys.bad.is_none() && self.mode == Mode::Clean
    }

    #[inline]
    fn next_column(&self) -> Option<usize> {
        Some(self.col)
    }

    #[inline]
    fn on_plain_field(&mut self, field: &[u8]) {
        self.open();
        self.out.append(field);
        self.col += 1;
    }

    #[inline]
    fn on_plain_row(&mut self, _raw: &[u8], row: Row) {
        self.end_row(row);
    }
}

impl QuotedSink for Json {
    fn accepts_quoted(&self) -> bool {
        self.accepts() && (self.shape == Shape::Array || self.keys.n > 0)
    }

    #[inline(always)]
    fn next_quoted_col(&self) -> Option<usize> {
        Some(self.col)
    }

    #[inline(always)]
    fn on_quoted_field(&mut self, field: &[u8], span: FieldSpan, need_quotes: bool) {
        let col = self.col;
        if col == 0 {
            self.row = (self.out.len, self.line);
        }
        let escaped = span.quoting == Quoting::Escaped;
        let clean = !escaped && !(need_quotes && has_any(field, b'\n', b'\n', b'\n'));
        if clean && col < self.keys.n && self.keys.at[col + 1] - self.keys.at[col] <= 32 {
            let from = self.keys.at[col];
            let k = self.keys.at[col + 1] - from;
            self.out.ensure(k + field.len() + 32);
            let to = &mut self.out.buf[self.out.len..];
            copy_wild(to, 0, &self.keys.open, from);
            copy_into(to, k, field);
            self.out.len += k + field.len();
        } else {
            self.open();
            if clean {
                self.out.append(field);
            } else {
                self.line += write_clean(&mut self.out, field, escaped);
            }
        }
        self.col = col + 1;
    }

    #[inline(always)]
    fn on_quoted_row(&mut self, _raw: &[u8], _has_quote: bool, row: Row) {
        self.end_row(row);
    }

    fn rollback_row(&mut self) {
        if self.col > 0 {
            (self.out.len, self.line) = self.row;
        }
        (self.col, self.extra) = (0, 1);
    }
}
