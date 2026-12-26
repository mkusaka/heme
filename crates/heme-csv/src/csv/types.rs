//! Options, spans, errors and the traits that receive fields.

/// How the bytes of a field sit in the input.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Quoting {
    Plain,
    /// Between quotes that the span excludes.
    Quoted,
    /// Between quotes, with doubled quotes inside.
    Escaped,
}

/// One field as byte bounds into the input.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FieldSpan {
    pub start: usize,
    pub end: usize,
    pub quoting: Quoting,
}

impl FieldSpan {
    pub const EMPTY: FieldSpan = FieldSpan::plain(0, 0);

    #[inline(always)]
    pub const fn plain(start: usize, end: usize) -> FieldSpan {
        FieldSpan {
            start,
            end,
            quoting: Quoting::Plain,
        }
    }

    /// The raw bytes, or nothing when the span does not fit `data`.
    #[inline(always)]
    pub fn slice(self, data: &[u8]) -> &[u8] {
        data.get(self.start..self.end).unwrap_or(&[])
    }
}

/// Syntax and limits. `delimiter` must differ from `quote`, LF and CR.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Options {
    pub delimiter: u8,
    pub quote: u8,
    /// Rejects quotes inside unquoted fields and text after a closing quote.
    pub strict_quotes: bool,
    pub max_field_bytes: usize,
    pub max_fields_per_row: usize,
    /// Report 1-based lines with every row. Without it they are 0, except in
    /// errors and from [`crate::StreamReader`], which always know the line.
    pub track_lines: bool,
}

impl Options {
    pub const RFC4180: Options = Options {
        delimiter: b',',
        quote: b'"',
        strict_quotes: false,
        max_field_bytes: 1 << 24,
        max_fields_per_row: 1 << 16,
        track_lines: true,
    };

    pub const TSV: Options = Options {
        delimiter: b'\t',
        ..Options::RFC4180
    };

    /// These options with line tracking on, for exact errors.
    #[inline(always)]
    pub(crate) fn exact_lines(self) -> Options {
        Options {
            track_lines: true,
            ..self
        }
    }
}

impl Default for Options {
    fn default() -> Options {
        Options::RFC4180
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Problem {
    UnclosedQuote,
    BareQuote,
    TrailingAfterQuote,
    FieldTooLarge,
    TooManyFields,
}

/// A record that cannot be read, with the 1-based line and byte of the trouble.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Error {
    pub problem: Problem,
    pub line: usize,
    pub offset: usize,
}

impl Error {
    /// The same error in an input that starts `delta` bytes earlier.
    #[must_use]
    pub const fn shifted(self, delta: usize) -> Error {
        Error {
            offset: self.offset + delta,
            ..self
        }
    }

    #[must_use]
    pub const fn shifted_lines(self, delta: usize) -> Error {
        Error {
            line: self.line + delta,
            ..self
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// One record: where the next one starts, its fields, and the next one's line.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Row {
    pub next: usize,
    pub fields: usize,
    pub line: usize,
}

/// Totals, and the line after the last record.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ScanStats {
    pub rows: usize,
    pub fields: usize,
    pub line: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct CountResult {
    pub consumed: usize,
    pub rows: usize,
    pub line: usize,
}

/// Receives fields and records as they are found.
pub trait FieldSink {
    /// Whether doubled quotes should be collapsed before `on_field`.
    fn unescape(&self) -> bool;
    fn on_field(&mut self, field: &[u8], opts: &Options, span: FieldSpan);
    fn on_row(&mut self, row: Row);
}

/// Receives complete records with all their fields.
pub trait RowSink {
    fn on_row(&mut self, data: &[u8], opts: &Options, row: Row, fields: &[FieldSpan]);
}

/// Only validates.
#[derive(Clone, Copy, Default)]
pub struct NoopSink;

impl FieldSink for NoopSink {
    #[inline]
    fn unescape(&self) -> bool {
        false
    }

    #[inline]
    fn on_field(&mut self, _field: &[u8], _opts: &Options, _span: FieldSpan) {}

    #[inline]
    fn on_row(&mut self, _row: Row) {}
}

impl FieldSink for Vec<FieldSpan> {
    #[inline(always)]
    fn unescape(&self) -> bool {
        false
    }

    #[inline(always)]
    fn on_field(&mut self, _field: &[u8], _opts: &Options, span: FieldSpan) {
        self.push(span);
    }

    #[inline(always)]
    fn on_row(&mut self, _row: Row) {}
}

/// The length of a leading UTF-8 byte order mark.
pub fn bom_len(data: &[u8]) -> usize {
    if data.starts_with(b"\xEF\xBB\xBF") {
        3
    } else {
        0
    }
}

/// The first `a` in `data[lo..hi]`, or `hi`.
#[inline(always)]
pub(crate) fn find(data: &[u8], lo: usize, hi: usize, a: u8) -> usize {
    memchr::memchr(a, &data[lo..hi]).map_or(hi, |p| lo + p)
}

/// The first `a` or `b` in `data[lo..hi]`, or `hi`.
#[inline(always)]
pub(crate) fn find2(data: &[u8], lo: usize, hi: usize, a: u8, b: u8) -> usize {
    memchr::memchr2(a, b, &data[lo..hi]).map_or(hi, |p| lo + p)
}

/// The first `a`, `b` or `c` in `data[lo..hi]`, or `hi`.
#[inline(always)]
pub(crate) fn find3(data: &[u8], lo: usize, hi: usize, a: u8, b: u8, c: u8) -> usize {
    memchr::memchr3(a, b, c, &data[lo..hi]).map_or(hi, |p| lo + p)
}
