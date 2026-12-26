//! The record grammar: an exact scalar parser, and a SIMD index over
//! well-formed input that defers to it for everything unusual.
use crate::simd::{load, prefix_xor};

pub const MAX_FIELDS: usize = 65_536;

#[derive(Clone, Copy, Debug)]
pub struct Dialect {
    pub delim: u8,
    pub quote: u8,
    pub strict: bool,
    pub max_field: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Bytes as they stand, including quotes that a lenient parse kept.
    Plain,
    /// Between quotes, without any doubled quote.
    Quoted,
    /// Between quotes, with doubled quotes left to collapse.
    Escaped,
}

/// Field bytes, without outer quotes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Problem {
    UnclosedQuote,
    BareQuote,
    TrailingAfterQuote,
    FieldTooLarge,
    TooManyFields,
}

/// `line` and `offset` are 1-based; `offset` is relative to the parsed slice
/// until `at` moves it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ParseError {
    pub problem: Problem,
    pub line: u64,
    pub offset: u64,
}

impl ParseError {
    pub fn at(self, base: u64) -> Self {
        ParseError {
            offset: self.offset + base,
            ..self
        }
    }
}

/// CRLF, CR and LF each count once.
pub fn count_lines(data: &[u8]) -> u64 {
    memchr::memchr2_iter(b'\n', b'\r', data)
        .filter(|&i| data[i] == b'\n' || data.get(i + 1) != Some(&b'\n'))
        .count() as u64
}

fn after_break(data: &[u8], at: usize) -> usize {
    at + 1 + usize::from(data[at] == b'\r' && data.get(at + 1) == Some(&b'\n'))
}

/// Parses the record at `at`, treating the end of `data` as the end of input.
/// `spans` receives its fields, also those before an error. Returns where the
/// next record starts and its line.
pub fn record(
    data: &[u8],
    at: usize,
    d: &Dialect,
    mut line: u64,
    spans: &mut Vec<Span>,
) -> Result<(usize, u64), ParseError> {
    spans.clear();
    if matches!(data[at], b'\n' | b'\r') {
        return Ok((after_break(data, at), line + 1));
    }
    let max = usize::try_from(d.max_field).unwrap_or(usize::MAX);
    let mut i = at;
    loop {
        let start = i;
        let fail = |problem, line, at: usize| {
            Err(ParseError {
                problem,
                line,
                offset: at as u64 + 1,
            })
        };
        if spans.len() >= MAX_FIELDS {
            return fail(Problem::TooManyFields, line, start);
        }
        let mut left = max;
        let mut breaks = 0;
        let mut quoted = None;
        if data.get(i) == Some(&d.quote) {
            let mut kind = Kind::Quoted;
            let mut from = start + 1;
            let close = loop {
                match memchr::memchr(d.quote, &data[from..]) {
                    None => break data.len(),
                    Some(p) if data.get(from + p + 1) == Some(&d.quote) => {
                        kind = Kind::Escaped;
                        from += p + 2;
                    }
                    Some(p) => break from + p,
                }
            };
            let len = close - start - 1;
            if len > max {
                return fail(Problem::FieldTooLarge, line, start);
            }
            if close == data.len() {
                return fail(Problem::UnclosedQuote, line, start);
            }
            left -= len;
            breaks = count_lines(&data[start + 1..close]);
            i = close + 1;
            match data.get(i) {
                None | Some(b'\n' | b'\r') => quoted = Some((close, kind)),
                Some(b) if *b == d.delim => quoted = Some((close, kind)),
                _ if d.strict => return fail(Problem::TrailingAfterQuote, line + breaks, i),
                // Leniently, the whole field becomes plain text, quotes included.
                _ if left < 2 => return fail(Problem::FieldTooLarge, line, start),
                _ => left -= 2,
            }
        }
        let span = if let Some((close, kind)) = quoted {
            Span {
                start: start + 1,
                end: close,
                kind,
            }
        } else {
            let end =
                memchr::memchr3(d.delim, b'\n', b'\r', &data[i..]).map_or(data.len(), |p| i + p);
            if d.strict
                && let Some(p) = memchr::memchr(d.quote, &data[i..i + (end - i).min(left)])
            {
                return fail(Problem::BareQuote, line, i + p);
            }
            if end - i > left {
                return fail(Problem::FieldTooLarge, line, start);
            }
            i = end;
            Span {
                start,
                end,
                kind: Kind::Plain,
            }
        };
        spans.push(span);
        line += breaks;
        match data.get(i) {
            None => return Ok((i, line)),
            Some(b) if *b == d.delim => i += 1,
            Some(_) => return Ok((after_break(data, i), line + 1)),
        }
    }
}

/// What happened to the record at the start of some data that may continue.
pub enum Step {
    Record { next: usize, line: u64 },
    NeedMore,
}

/// Like `record`, but without `eof` an unfinished record is not an error.
pub fn step(
    data: &[u8],
    at: usize,
    d: &Dialect,
    line: u64,
    eof: bool,
    spans: &mut Vec<Span>,
) -> Result<Step, ParseError> {
    if at >= data.len() {
        return Ok(Step::NeedMore);
    }
    match record(data, at, d, line, spans) {
        Err(e) if e.problem == Problem::UnclosedQuote && !eof => Ok(Step::NeedMore),
        Err(e) => Err(e),
        // A final CR may still be followed by its LF.
        Ok((next, _)) if !eof && next == data.len() && data[next - 1] != b'\n' => {
            Ok(Step::NeedMore)
        }
        Ok((next, line)) => Ok(Step::Record { next, line }),
    }
}

/// Fields of one record, whichever parser found them.
pub trait Record {
    fn len(&self) -> usize;
    fn field(&self, i: usize) -> (&[u8], Kind);
    /// The record without its terminator.
    fn raw(&self) -> &[u8];
    /// False promises that no quoted field contains a delimiter or line break.
    fn special(&self) -> bool;
    /// False promises that `raw` contains no quote byte.
    fn quotes(&self) -> bool;
    /// False promises that plain fields contain no quotes or line breaks, which
    /// only a lenient parse lets through.
    fn irregular(&self) -> bool;
}

pub struct Exact<'a> {
    pub data: &'a [u8],
    pub raw: &'a [u8],
    pub spans: &'a [Span],
}

impl Record for Exact<'_> {
    fn len(&self) -> usize {
        self.spans.len()
    }
    fn field(&self, i: usize) -> (&[u8], Kind) {
        let s = self.spans[i];
        (&self.data[s.start..s.end], s.kind)
    }
    fn raw(&self) -> &[u8] {
        self.raw
    }
    fn special(&self) -> bool {
        true
    }
    fn quotes(&self) -> bool {
        true
    }
    fn irregular(&self) -> bool {
        true
    }
}

/// Positions of the separators of consecutive well-formed records.
#[derive(Default)]
pub struct Index {
    /// Every unquoted delimiter and record end, in order.
    seps: Vec<u32>,
    /// For each record, how many separators end at or before its end.
    rows: Vec<u32>,
    from: usize,
    /// Where the first record that was not indexed starts.
    pub next: usize,
    /// Physical lines covered by the indexed records.
    pub lines: u64,
    quote: u8,
    quotes: bool,
    escapes: bool,
    special: bool,
    nested: bool,
    crs: bool,
}

/// What a block scan found so far.
struct Scan {
    in_quote: u64,
    after_sep: u64,
    after_close: u64,
    after_cr: u64,
    quotes: u64,
    escapes: u64,
    special: u64,
    nested: u64,
    crs: u64,
}

impl Scan {
    fn new() -> Scan {
        Scan {
            in_quote: 0,
            after_sep: 1,
            after_close: 0,
            after_cr: 0,
            quotes: 0,
            escapes: 0,
            special: 0,
            nested: 0,
            crs: 0,
        }
    }

    /// Unquoted delimiters, record ends, and the bits before the first quote
    /// that needs the exact parser (all bits when there is none).
    #[inline(always)]
    fn block(&mut self, block: &[u8; 64], d: &Dialect) -> (u64, u64, u64) {
        let lanes = load(block);
        let (quote, breaks) = (lanes.eq(d.quote), [lanes.eq(b'\n'), lanes.eq(b'\r')]);
        let delims = lanes.eq(d.delim);
        let inside = prefix_xor(quote) ^ self.in_quote;
        let (open, close) = (quote & inside, quote & !inside);
        let (delim, [lf, cr]) = (delims & !inside, breaks.map(|m| m & !inside));
        let sep = delim | lf | cr;
        // An opening quote must follow a separator or a closing quote (then the
        // pair is an escape), and only those may follow a closing quote.
        let after_close = close << 1 | self.after_close;
        let after_sep = sep << 1 | self.after_sep;
        let fault = open & !(after_sep | after_close) | after_close & !(sep | open);
        let ok = if fault == 0 {
            u64::MAX
        } else {
            (1 << fault.trailing_zeros()) - 1
        };
        let end = cr | lf & !(cr << 1 | self.after_cr);
        self.quotes |= quote;
        self.escapes |= open & after_close;
        self.special |= inside & (delims | breaks[0] | breaks[1]);
        // Line breaks inside quotes, which make records span lines.
        self.nested |= inside & (breaks[0] | breaks[1]);
        self.crs |= breaks[1];
        self.in_quote = ((inside as i64) >> 63) as u64;
        self.after_sep = sep >> 63;
        self.after_close = close >> 63;
        self.after_cr = cr >> 63;
        (delim, end, ok)
    }
}

/// Calls `f(base, delims, ends)` for each block of `data` from `from` on, up to
/// the first irregular quote.
#[inline(always)]
fn scan(data: &[u8], from: usize, d: &Dialect, mut f: impl FnMut(usize, u64, u64)) -> Scan {
    let mut s = Scan::new();
    let (blocks, tail) = data[from..].as_chunks::<64>();
    for (i, block) in blocks.iter().enumerate() {
        let (delim, end, ok) = s.block(block, d);
        f(from + i * 64, delim & ok, end & ok);
        if ok != u64::MAX {
            return s;
        }
    }
    if !tail.is_empty() {
        let mut block = [0; 64];
        block[..tail.len()].copy_from_slice(tail);
        // The padding is not data, so an apparent fault there does not matter:
        // no record ends after it.
        let (delim, end, ok) = s.block(&block, d);
        f(from + blocks.len() * 64, delim & ok, end & ok);
    }
    s
}

/// Appends the separators `sep` of the block at `base`, and for each record end
/// in `end` the number of separators up to it.
#[inline(always)]
fn store(seps: &mut Vec<u32>, rows: &mut Vec<u32>, base: usize, mut sep: u64, mut end: u64) {
    let before = seps.len();
    while end != 0 {
        let upto = end ^ (end - 1);
        rows.push(before as u32 + (sep & upto).count_ones());
        end &= end - 1;
    }
    let n = sep.count_ones() as usize;
    seps.reserve(64);
    let mut out = seps.spare_capacity_mut().iter_mut();
    // Whole groups are written without a branch per bit; the excess is ignored.
    for _ in 0..n.div_ceil(4) {
        for _ in 0..4 {
            if let Some(slot) = out.next() {
                slot.write((base as u32).wrapping_add(sep.trailing_zeros()));
            }
            sep &= sep.wrapping_sub(1);
        }
    }
    // SAFETY: `n` is at most 64, which was reserved, and the loop initialized at
    // least the first `n` spare slots.
    unsafe { seps.set_len(before + n) };
}

/// A CR at the very end may be half of a CRLF.
fn undecided(data: &[u8], end: usize, eof: bool) -> bool {
    !eof && end + 1 == data.len() && data[end] == b'\r'
}

impl Index {
    /// Indexes complete records of `data` from `from` on, stopping before the
    /// first one that is irregular or unterminated.
    pub fn build(&mut self, data: &[u8], from: usize, d: &Dialect, eof: bool) {
        assert!(data.len() < u32::MAX as usize);
        self.clear();
        let (seps, rows) = (&mut self.seps, &mut self.rows);
        let s = scan(data, from, d, |base, delim, end| {
            store(seps, rows, base, delim | end, end);
        });
        if let Some(&n) = rows.last()
            && undecided(data, seps[n as usize - 1] as usize, eof)
        {
            rows.pop();
        }
        self.from = from;
        self.quote = d.quote;
        self.quotes = s.quotes != 0;
        self.escapes = s.escapes != 0;
        self.special = s.special != 0;
        self.nested = s.nested != 0;
        self.crs = s.crs != 0;
        self.cut(data, self.rows.len());
        // Fields cannot exceed a limit that the whole input stays below.
        if data.len() as u64 > d.max_field || data.len() > MAX_FIELDS {
            let max = usize::try_from(d.max_field).unwrap_or(usize::MAX);
            let ok = |i: usize| {
                let r = self.get(data, i);
                r.len() <= MAX_FIELDS && (0..r.len()).all(|f| r.field(f).0.len() <= max)
            };
            if let Some(bad) = (0..self.rows.len()).find(|i| !ok(*i)) {
                self.cut(data, bad);
            }
        }
    }

    /// Like `build`, for complete lines that contain neither quotes nor CRs and
    /// stay below the field limits.
    pub fn build_plain(&mut self, data: &[u8], from: usize, to: usize, d: &Dialect) {
        assert!(data.len() < u32::MAX as usize);
        self.clear();
        let (seps, rows) = (&mut self.seps, &mut self.rows);
        let (blocks, tail) = data[from..to].as_chunks::<64>();
        let mut block = |i: usize, block: &[u8; 64]| {
            let lanes = load(block);
            let end = lanes.eq(b'\n');
            store(seps, rows, from + i * 64, lanes.eq(d.delim) | end, end);
        };
        for (i, b) in blocks.iter().enumerate() {
            block(i, b);
        }
        let mut last = [0; 64];
        last[..tail.len()].copy_from_slice(tail);
        block(blocks.len(), &last);
        self.from = from;
        self.quote = d.quote;
        (self.quotes, self.escapes, self.crs) = (false, false, false);
        (self.special, self.nested) = (false, false);
        self.cut(data, self.rows.len());
    }

    fn clear(&mut self) {
        self.seps.clear();
        self.rows.clear();
    }

    fn cut(&mut self, data: &[u8], rows: usize) {
        self.rows.truncate(rows);
        self.next = self.start(data, rows);
        self.lines = if self.nested {
            count_lines(&data[self.from..self.next])
        } else {
            rows as u64
        };
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// The indexed bytes are free of quotes and CRs, so they can be copied.
    pub fn verbatim(&self) -> bool {
        !self.quotes && !self.crs
    }

    /// Where record `i` starts; `i == len()` gives the end of the last one.
    pub fn start(&self, data: &[u8], i: usize) -> usize {
        match i {
            0 => self.from,
            _ => {
                let end = self.seps[self.rows[i - 1] as usize - 1] as usize;
                if self.crs {
                    after_break(data, end)
                } else {
                    end + 1
                }
            }
        }
    }

    #[inline(always)]
    pub fn get<'a>(&'a self, data: &'a [u8], i: usize) -> Indexed<'a> {
        let first = if i == 0 { 0 } else { self.rows[i - 1] as usize };
        Indexed {
            index: self,
            data,
            start: self.start(data, i),
            seps: &self.seps[first..self.rows[i] as usize],
        }
    }
}

pub struct Indexed<'a> {
    index: &'a Index,
    data: &'a [u8],
    start: usize,
    seps: &'a [u32],
}

impl Record for Indexed<'_> {
    #[inline(always)]
    fn len(&self) -> usize {
        // A blank line has no fields; an empty field needs quotes to stand alone.
        if self.seps.len() == 1 && self.seps[0] as usize == self.start {
            0
        } else {
            self.seps.len()
        }
    }

    #[inline(always)]
    fn field(&self, i: usize) -> (&[u8], Kind) {
        let start = if i == 0 {
            self.start
        } else {
            self.seps[i - 1] as usize + 1
        };
        let field = &self.data[start..self.seps[i] as usize];
        if !self.index.quotes || field.is_empty() || field[0] != self.index.quote {
            return (field, Kind::Plain);
        }
        let inner = &field[1..field.len() - 1];
        let kind = if self.index.escapes && memchr::memchr(field[0], inner).is_some() {
            Kind::Escaped
        } else {
            Kind::Quoted
        };
        (inner, kind)
    }

    fn raw(&self) -> &[u8] {
        &self.data[self.start..self.seps[self.seps.len() - 1] as usize]
    }

    fn special(&self) -> bool {
        self.index.special
    }

    fn quotes(&self) -> bool {
        self.index.quotes
    }

    fn irregular(&self) -> bool {
        false
    }
}

/// Records found by `count`: how many, the lines they cover, and where the next
/// record starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Counted {
    pub rows: u64,
    pub lines: u64,
    pub next: usize,
}

/// Counts what `Index::build` would index, without storing positions. Only for
/// data within the field limits.
pub fn count(data: &[u8], from: usize, d: &Dialect, eof: bool) -> Counted {
    let (mut rows, mut last) = (0, None);
    let s = scan(data, from, d, |base, _, end| {
        rows += u64::from(end.count_ones());
        if end != 0 {
            last = Some(base + 63 - end.leading_zeros() as usize);
        }
    });
    let next = match last {
        None => from,
        // Rare: find the previous record end again, below the final CR.
        Some(end) if undecided(data, end, eof) => return count(&data[..end], from, d, true),
        Some(end) => after_break(data, end),
    };
    let lines = if s.nested == 0 {
        rows
    } else {
        count_lines(&data[from..next])
    };
    Counted { rows, lines, next }
}

/// Collapses doubled quotes into `out`; a lone quote stays.
pub fn unescape(field: &[u8], quote: u8, out: &mut Vec<u8>) {
    out.clear();
    let mut rest = field;
    while let Some(p) = memchr::memchr(quote, rest) {
        out.extend_from_slice(&rest[..=p]);
        rest = &rest[p + 1..];
        rest = rest.strip_prefix(&[quote]).unwrap_or(rest);
    }
    out.extend_from_slice(rest);
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn dialect(strict: bool, max_field: u64) -> Dialect {
        Dialect {
            delim: b',',
            quote: b'"',
            strict,
            max_field,
        }
    }

    type Rows = Vec<Vec<(Vec<u8>, Kind)>>;

    fn exact(data: &[u8], d: &Dialect) -> (Rows, Option<ParseError>, usize, u64) {
        let (mut rows, mut spans, mut at, mut line) = (vec![], vec![], 0, 1);
        while at < data.len() {
            match record(data, at, d, line, &mut spans) {
                Ok((next, l)) => (at, line) = (next, l),
                Err(e) => return (rows, Some(e), at, line),
            }
            rows.push(
                spans
                    .iter()
                    .map(|s| (data[s.start..s.end].to_vec(), s.kind))
                    .collect(),
            );
        }
        (rows, None, at, line)
    }

    fn csv() -> impl Strategy<Value = Vec<u8>> {
        let piece = prop::sample::select(vec![
            &b"a"[..],
            b"bc",
            b",",
            b",",
            b"\n",
            b"\n",
            b"\r\n",
            b"\r",
            b"\"",
            b"\"\"",
            b"\"x\"",
            b",\"q,\n\"\"r\",",
            b"long unquoted text that spans a block boundary",
            b" ",
        ]);
        prop::collection::vec(piece, 0..60).prop_map(|v| v.concat())
    }

    #[test]
    fn dense_blocks_are_indexed_completely() {
        let data = [
            ",".repeat(200),
            "a,b".into(),
            String::new(),
            ",x".repeat(90),
        ]
        .join("\n")
            + "\n";
        let mut index = Index::default();
        index.build(data.as_bytes(), 0, &dialect(true, 1 << 20), true);
        let widths: Vec<_> = (0..index.len())
            .map(|i| index.get(data.as_bytes(), i).len())
            .collect();
        assert_eq!(widths, [201, 2, 0, 91]);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(20_000))]

        #[test]
        fn index_agrees_with_the_exact_parser(data in csv(), strict: bool, max in 0..200u64) {
            let d = dialect(strict, if max < 100 { max } else { 1000 });
            let (want, _, _, _) = exact(&data, &d);
            let mut index = Index::default();
            index.build(&data, 0, &d, true);
            prop_assert!(index.len() <= want.len());
            if !data.iter().any(|b| matches!(b, b'"' | b'\r')) && data.len() as u64 <= d.max_field {
                let to = data.iter().rposition(|b| *b == b'\n').map_or(0, |p| p + 1);
                let mut plain = Index::default();
                plain.build_plain(&data, 0, to, &d);
                prop_assert_eq!((&plain.seps, &plain.rows, plain.next, plain.lines),
                    (&index.seps[..plain.seps.len()].to_vec(), &index.rows, index.next, index.lines));
            }
            for (i, row) in want.iter().enumerate().take(index.len()) {
                let r = index.get(&data, i);
                let got: Vec<_> = (0..r.len()).map(|f| r.field(f)).map(|(b, k)| (b.to_vec(), k)).collect();
                prop_assert_eq!(&got, row);
            }
            let (_, _, _, line) = exact(&data[..index.next], &d);
            if index.next > 0 {
                prop_assert_eq!(index.lines + 1, line);
            }
            if data.len() as u64 <= d.max_field {
                for eof in [true, false] {
                    index.build(&data, 0, &d, eof);
                    let want = Counted {
                        rows: index.len() as u64,
                        lines: index.lines,
                        next: index.next,
                    };
                    prop_assert_eq!(count(&data, 0, &d, eof), want);
                }
            }
        }

    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(500))]

        #[test]
        fn a_regular_record_is_always_indexed(fields in prop::collection::vec("[ -~]{0,20}", 2..20)) {
            let line: Vec<String> =
                fields.iter().map(|f| format!("\"{}\"", f.replace('"', "\"\""))).collect();
            let data = line.join(",") + "\r\n";
            let mut index = Index::default();
            index.build(data.as_bytes(), 0, &dialect(true, 1 << 20), false);
            prop_assert_eq!(index.len(), 1);
            let r = index.get(data.as_bytes(), 0);
            let mut out = vec![];
            for (i, want) in fields.iter().enumerate() {
                unescape(r.field(i).0, b'"', &mut out);
                prop_assert_eq!(&out, want.as_bytes());
            }
        }
    }
}
