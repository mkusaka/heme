//! The commands that rewrite records: `to-tsv`, `slice`, `select`, `filter`.
use super::columns::select_plan;
use super::filter::{Op, Predicate, filter_plain};
use super::plain::{Lines, Projection, append_as_tsv, append_plain, lines_range, scan_lines};
use crate::fault::Res;
use crate::host::Host;
use crate::out::{
    self, FLUSH, Out, copy_into, has_any, needs_guard, plain_needs_quotes, write_empty_row,
    write_field,
};
use heme_csv::{FieldSink, FieldSpan, Options, PlainSink, QuotedSink, Quoting, Row};

/// `to-tsv`.
pub struct Tsv {
    pub out: Out,
    input: Options,
    output: Options,
    /// The input may have tabs that are not separators.
    pub tabs: bool,
    /// The output length at the start of the record.
    row: usize,
    col: usize,
    first_empty: bool,
}

impl Tsv {
    pub fn new(input: Options, comment: Option<u8>) -> Tsv {
        Tsv {
            out: Out::new(comment),
            input,
            output: Options::TSV,
            tabs: true,
            row: 0,
            col: 0,
            first_empty: false,
        }
    }

    fn same_quote(&self) -> bool {
        self.input.quote == self.output.quote
    }

    /// Rewrites whole lines without quotes and returns how many there are.
    pub fn plain(&mut self, host: &mut dyn Host, data: &[u8]) -> Res<Option<usize>> {
        if !self.same_quote() {
            return Ok(None);
        }
        let (delim, quote) = (self.input.delimiter, self.input.quote);
        if delim == b'\t' {
            let Some((lines, rows)) = scan_lines(data, quote) else {
                return Ok(None);
            };
            write_lines(&mut self.out, host, data, lines)?;
            return Ok(Some(rows));
        }
        let mut done = append_as_tsv(&mut self.out, data, delim, quote);
        if done.is_none()
            && let Some((Lines::Crlf, rows)) = scan_lines(data, quote)
            && memchr::memchr(b'\t', data).is_none()
        {
            append_plain(&mut self.out, data, true, Some((delim, b'\t')));
            done = Some(rows);
        }
        self.out.check(host)?;
        Ok(done)
    }

    /// Whether a raw field needs quotes, whose breaks and quotes are known.
    #[inline(always)]
    fn needs(&self, field: &[u8], breaks: bool) -> bool {
        breaks && has_any(field, b'\n', b'\n', b'\n')
            || self.tabs && has_any(field, b'\t', b'\t', b'\t')
            || needs_guard(self.out.comment, self.col, field)
    }

    #[inline(always)]
    fn raw_field(&mut self, field: &[u8], quotes: bool) {
        if self.col == 0 && field.is_empty() {
            self.first_empty = true;
        } else if quotes {
            if self.col > 0 {
                self.out.push(b'\t');
            }
            self.out.wrap(field, b'"');
        } else if self.col > 0 {
            self.out.append_after(b'\t', field);
        } else {
            self.out.append(field);
        }
        self.col += 1;
    }

    #[inline(always)]
    fn end_row(&mut self, row: Row) {
        if row.fields == 1 && self.first_empty {
            write_empty_row(&mut self.out, b'"');
        } else {
            self.out.push(b'\n');
        }
        self.col = 0;
        self.first_empty = false;
    }
}

impl FieldSink for Tsv {
    fn unescape(&self) -> bool {
        !self.same_quote()
    }

    fn on_field(&mut self, field: &[u8], _o: &Options, span: FieldSpan) {
        if self.col == 0 && field.is_empty() {
            self.first_empty = true;
            self.col = 1;
            return;
        }
        if self.col > 0
            && span.quoting == Quoting::Plain
            && self.same_quote()
            && !plain_needs_quotes(field, &self.input, &self.output)
        {
            self.out.append_after(b'\t', field);
        } else {
            if self.col > 0 {
                self.out.push(b'\t');
            }
            let (input, output) = (&self.input, &self.output);
            write_field(&mut self.out, self.col, field, span.quoting, input, output);
        }
        self.col += 1;
    }

    fn on_row(&mut self, row: Row) {
        self.end_row(row);
    }
}

impl PlainSink for Tsv {
    fn accepts(&self) -> bool {
        self.same_quote()
    }

    #[inline]
    fn next_column(&self) -> Option<usize> {
        Some(self.col)
    }

    #[inline]
    fn on_plain_field(&mut self, field: &[u8]) {
        let quotes = self.needs(field, false);
        self.raw_field(field, quotes);
    }

    #[inline]
    fn on_plain_row(&mut self, _raw: &[u8], row: Row) {
        self.end_row(row);
    }
}

impl QuotedSink for Tsv {
    fn accepts_quoted(&self) -> bool {
        self.same_quote()
    }

    #[inline(always)]
    fn next_quoted_col(&self) -> Option<usize> {
        Some(self.col)
    }

    #[inline(always)]
    fn on_quoted_field(&mut self, field: &[u8], span: FieldSpan, need_quotes: bool) {
        if self.col == 0 {
            self.row = self.out.len;
        }
        // A comma inside of quotes is harmless in TSV.
        let quotes = span.quoting == Quoting::Escaped || self.needs(field, need_quotes);
        self.raw_field(field, quotes);
    }

    #[inline(always)]
    fn on_quoted_row(&mut self, _raw: &[u8], _has_quote: bool, row: Row) {
        self.end_row(row);
    }

    fn rollback_row(&mut self) {
        if self.col > 0 {
            self.out.len = self.row;
        }
        self.col = 0;
        self.first_empty = false;
    }
}

/// Copies whole lines without quotes, straight from the input if that is worth
/// a write.
fn write_lines(out: &mut Out, host: &mut dyn Host, data: &[u8], lines: Lines) -> Res<()> {
    if lines == Lines::Lf && out.len == 0 && data.len() >= FLUSH {
        return out::write(host, data);
    }
    append_plain(out, data, lines == Lines::Crlf, None);
    out.check(host)
}

/// `slice`.
pub struct Slice {
    pub out: Out,
    opts: Options,
    /// Records seen so far.
    pub rows: usize,
    start: usize,
    len: Option<usize>,
    active: bool,
    col: usize,
    first_empty: bool,
}

/// Whether record `i` is among the `len` ones from `start` on.
pub fn in_window(i: usize, start: usize, len: Option<usize>) -> bool {
    i >= start && len.is_none_or(|n| i - start < n)
}

impl Slice {
    pub fn new(opts: Options, start: usize, len: Option<usize>, out: Out) -> Slice {
        Slice {
            out,
            opts,
            rows: 0,
            start,
            len,
            active: in_window(0, start, len),
            col: 0,
            first_empty: false,
        }
    }

    pub fn is_over(&self) -> bool {
        self.rows >= self.start && self.len.is_some_and(|n| self.rows - self.start >= n)
    }

    /// Records to skip before the window.
    pub fn before(&self) -> usize {
        self.start.saturating_sub(self.rows)
    }

    #[inline(always)]
    pub fn advance(&mut self, rows: usize) {
        self.rows += rows;
        self.active = in_window(self.rows, self.start, self.len);
    }

    /// Takes whole lines without quotes and returns how many there are.
    pub fn plain(&mut self, host: &mut dyn Host, data: &[u8]) -> Res<Option<usize>> {
        let Some((lines, rows)) = scan_lines(data, self.opts.quote) else {
            return Ok(None);
        };
        self.lines(host, data, lines, rows)?;
        Ok(Some(rows))
    }

    pub fn lines(
        &mut self,
        host: &mut dyn Host,
        data: &[u8],
        lines: Lines,
        rows: usize,
    ) -> Res<()> {
        if !self.is_over() && rows > self.before() {
            let skip = self.before();
            let seen = self.rows.saturating_sub(self.start);
            let take = self.len.map(|n| n - seen);
            let (from, to) = if skip == 0 && take.is_none_or(|n| rows <= n) {
                (0, data.len())
            } else {
                lines_range(data, skip, take)
            };
            if from < to {
                write_lines(&mut self.out, host, &data[from..to], lines)?;
            }
        }
        self.advance(rows);
        Ok(())
    }
}

impl FieldSink for Slice {
    fn unescape(&self) -> bool {
        false
    }

    fn on_field(&mut self, field: &[u8], _o: &Options, span: FieldSpan) {
        if !self.active {
            return;
        }
        if self.col > 0 {
            self.out.push(self.opts.delimiter);
        } else if field.is_empty() {
            self.first_empty = true;
            self.col = 1;
            return;
        }
        let o = &self.opts;
        write_field(&mut self.out, self.col, field, span.quoting, o, o);
        self.col += 1;
    }

    fn on_row(&mut self, row: Row) {
        if self.active {
            if row.fields == 1 && self.first_empty {
                write_empty_row(&mut self.out, self.opts.quote);
            } else {
                self.out.push(b'\n');
            }
            self.col = 0;
            self.first_empty = false;
        }
        self.advance(1);
    }
}

impl PlainSink for Slice {
    fn accepts(&self) -> bool {
        true
    }

    #[inline(always)]
    fn next_column(&self) -> Option<usize> {
        None
    }

    fn on_plain_field(&mut self, _field: &[u8]) {}

    #[inline(always)]
    fn on_plain_row(&mut self, raw: &[u8], _row: Row) {
        if self.active {
            self.out.append(raw);
        }
        self.advance(1);
    }
}

impl QuotedSink for Slice {
    fn accepts_quoted(&self) -> bool {
        true
    }

    #[inline(always)]
    fn next_quoted_col(&self) -> Option<usize> {
        None
    }

    fn on_quoted_field(&mut self, _field: &[u8], _span: FieldSpan, _need_quotes: bool) {}

    #[inline(always)]
    fn on_quoted_row(&mut self, raw: &[u8], has_quote: bool, _row: Row) {
        if self.active {
            write_record(&mut self.out, raw, has_quote, &self.opts);
        }
        self.advance(1);
    }

    fn rollback_row(&mut self) {
        self.col = 0;
        self.first_empty = false;
    }
}

#[inline(always)]
fn write_record(out: &mut Out, raw: &[u8], has_quote: bool, o: &Options) {
    if has_quote || needs_guard(out.comment, 0, raw) {
        write_normalized(out, raw, o);
    } else {
        out.append(raw);
    }
}

/// Copies a regular record that ends with an LF, dropping quotes that are not
/// needed.
pub fn write_normalized(out: &mut Out, raw: &[u8], o: &Options) {
    let n = raw.len();
    let (d, q) = (o.delimiter, o.quote);
    out.ensure(n + 2);
    let to = &mut out.buf[out.len..];
    let find = |from: usize| memchr::memchr(q, &raw[from..]).map_or(n, |p| from + p);
    let (mut len, mut at) = (0, 0);
    if needs_guard(out.comment, 0, raw) {
        at = memchr::memchr2(d, b'\n', raw).unwrap_or(n);
        to[0] = q;
        len = copy_into(to, 1, &raw[..at]);
        to[len] = q;
        len += 1;
    }
    while at < n {
        let open = find(at);
        len = copy_into(to, len, &raw[at..open]);
        if open == n {
            break;
        }
        let mut close = find(open + 1);
        let mut escaped = false;
        while close + 1 < n && raw[close + 1] == q {
            escaped = true;
            close = find(close + 2);
        }
        let inner = &raw[open + 1..close];
        at = (close + 1).min(n);
        // At the start of a record, quotes can keep it from being a comment or
        // a blank line.
        let special = open == 0
            && (inner.is_empty() && raw.get(at) == Some(&b'\n')
                || needs_guard(out.comment, 0, inner));
        len = if escaped || special || has_any(inner, d, b'\n', b'\n') {
            copy_into(to, len, &raw[open..at])
        } else {
            copy_into(to, len, inner)
        };
    }
    out.len += len;
}

/// `select`.
pub struct Select {
    pub out: Out,
    opts: Options,
    /// The output columns if they are in input order, and distinct ones in input
    /// order otherwise.
    cols: Vec<usize>,
    /// The place of each output column among `cols`, unless they are equal.
    remap: Option<Vec<usize>>,
    col: usize,
    /// How many of `cols` were found in this record.
    found: usize,
    first_empty: bool,
    /// The output length at the start of the record.
    row: usize,
    /// Fields that have to wait for the end of the record: spans of it, or of
    /// `copy` when it is not in one piece.
    slots: Vec<FieldSpan>,
    copy: Vec<u8>,
}

impl Select {
    pub fn new(opts: Options, comment: Option<u8>, cols: Vec<usize>) -> Select {
        let ordered = cols.is_sorted_by(|a, b| a < b);
        let (cols, remap) = if ordered {
            (cols, None)
        } else {
            let (cols, remap) = select_plan(&cols);
            (cols, Some(remap))
        };
        let slots = remap.as_ref().map_or(0, |_| cols.len());
        Select {
            out: Out::new(comment),
            opts,
            cols,
            remap,
            col: 0,
            found: 0,
            first_empty: false,
            row: 0,
            slots: vec![FieldSpan::EMPTY; slots],
            copy: vec![],
        }
    }

    /// How many columns the output has.
    pub fn width(&self) -> usize {
        self.remap.as_ref().map_or(self.cols.len(), Vec::len)
    }

    /// Passes a record that was read on its own.
    pub fn record(&mut self, data: &[u8], spans: &[FieldSpan]) {
        let opts = self.opts;
        for span in spans {
            self.on_field(span.slice(data), &opts, *span);
        }
        self.on_row(Row {
            fields: spans.len(),
            ..Row::default()
        });
    }

    /// Projects whole lines without quotes and returns how many there are.
    pub fn plain(&mut self, host: &mut dyn Host, data: &[u8]) -> Res<Option<usize>> {
        let Some((lines, _)) = scan_lines(data, self.opts.quote) else {
            return Ok(None);
        };
        let p = Projection {
            data,
            delim: self.opts.delimiter,
            quote: self.opts.quote,
            crlf: lines == Lines::Crlf,
            cols: &self.cols,
            remap: self.remap.as_deref(),
        };
        p.write(host, &mut self.slots, &mut self.out).map(Some)
    }

    #[inline(always)]
    fn wanted(&self) -> Option<usize> {
        self.cols.get(self.found).copied()
    }

    /// Writes the output columns from their slots. Those that this record does
    /// not have are empty.
    #[inline]
    fn write_slots(&mut self, data: &[u8], raw: bool) {
        let Some(remap) = &self.remap else { return };
        let o = &self.opts;
        for (i, slot) in remap.iter().enumerate() {
            if i > 0 {
                self.out.push(o.delimiter);
            }
            if *slot >= self.found {
                continue;
            }
            let span = self.slots[*slot];
            let field = span.slice(data);
            if !raw {
                write_field(&mut self.out, i, field, span.quoting, o, o);
            } else if span.quoting != Quoting::Plain || needs_guard(self.out.comment, i, field) {
                self.out.wrap(field, o.quote);
            } else {
                self.out.append(field);
            }
        }
        self.out.push(b'\n');
        self.found = 0;
    }

    /// Ends a record whose fields were written as they came.
    #[inline(always)]
    fn end_row(&mut self) {
        let n = self.cols.len();
        if n == 1 && (self.found == 0 || self.first_empty) {
            write_empty_row(&mut self.out, self.opts.quote);
        } else {
            for _ in self.found.max(1)..n {
                self.out.push(self.opts.delimiter);
            }
            self.out.push(b'\n');
        }
        (self.col, self.found, self.first_empty) = (0, 0, false);
    }
}

impl FieldSink for Select {
    fn unescape(&self) -> bool {
        false
    }

    fn on_field(&mut self, field: &[u8], _o: &Options, span: FieldSpan) {
        if self.wanted() == Some(self.col) {
            if self.remap.is_some() {
                let start = self.copy.len();
                self.copy.extend_from_slice(field);
                self.slots[self.found] = FieldSpan {
                    start,
                    end: self.copy.len(),
                    quoting: span.quoting,
                };
            } else if self.cols.len() == 1 && field.is_empty() {
                self.first_empty = true;
            } else {
                let o = &self.opts;
                if self.found > 0 {
                    self.out.push(o.delimiter);
                }
                write_field(&mut self.out, self.found, field, span.quoting, o, o);
            }
            self.found += 1;
        }
        self.col += 1;
    }

    fn on_row(&mut self, _row: Row) {
        if self.remap.is_none() {
            return self.end_row();
        }
        let mut copy = std::mem::take(&mut self.copy);
        self.write_slots(&copy, false);
        copy.clear();
        self.copy = copy;
        self.col = 0;
    }
}

impl PlainSink for Select {
    fn accepts(&self) -> bool {
        self.remap.is_none()
    }

    #[inline]
    fn next_column(&self) -> Option<usize> {
        self.wanted()
    }

    #[inline]
    fn on_plain_field(&mut self, field: &[u8]) {
        self.first_empty |= self.cols.len() == 1 && field.is_empty();
        if self.found > 0 {
            self.out.append_after(self.opts.delimiter, field);
        } else {
            self.out.append(field);
        }
        self.found += 1;
    }

    #[inline]
    fn on_plain_row(&mut self, _raw: &[u8], _row: Row) {
        self.end_row();
    }
}

impl QuotedSink for Select {
    /// With comments, only the first copy of a field may need protection, which
    /// the general path knows.
    fn accepts_quoted(&self) -> bool {
        self.out.comment.is_none()
    }

    #[inline(always)]
    fn next_quoted_col(&self) -> Option<usize> {
        self.wanted()
    }

    #[inline(always)]
    fn on_quoted_field(&mut self, field: &[u8], span: FieldSpan, need_quotes: bool) {
        if self.remap.is_some() {
            let quoting = if need_quotes {
                span.quoting
            } else {
                Quoting::Plain
            };
            self.slots[self.found] = FieldSpan { quoting, ..span };
        } else {
            if self.found == 0 {
                self.row = self.out.len;
                self.first_empty = self.cols.len() == 1 && field.is_empty();
            } else {
                self.out.push(self.opts.delimiter);
            }
            if need_quotes {
                self.out.wrap(field, self.opts.quote);
            } else {
                self.out.append(field);
            }
        }
        self.found += 1;
    }

    #[inline(always)]
    fn on_quoted_row(&mut self, raw: &[u8], _has_quote: bool, _row: Row) {
        if self.remap.is_none() {
            self.end_row();
        } else {
            self.write_slots(raw, true);
        }
    }

    fn rollback_row(&mut self) {
        if self.remap.is_none() && self.found > 0 {
            self.out.len = self.row;
        }
        (self.col, self.found, self.first_empty) = (0, 0, false);
    }
}

/// `filter`. The general path only keeps the fields before the tested one.
pub struct Filter {
    pub out: Out,
    opts: Options,
    target: usize,
    predicate: Predicate,
    col: usize,
    /// Whether the record matches, once that is known.
    matched: Option<bool>,
    first_empty: bool,
    before: Out,
}

impl Filter {
    pub fn new(opts: Options, comment: Option<u8>, target: usize, op: Op, value: &str) -> Filter {
        Filter {
            out: Out::new(comment),
            opts,
            target,
            predicate: Predicate::new(op, value, opts.quote),
            col: 0,
            matched: None,
            first_empty: false,
            before: Out::new(comment),
        }
    }

    #[inline(always)]
    fn test(&mut self, field: &[u8], quoting: Quoting) -> bool {
        if quoting == Quoting::Escaped {
            self.predicate.matches_escaped(field, &self.opts)
        } else {
            self.predicate.matches(field)
        }
    }

    pub fn matches(&mut self, data: &[u8], spans: &[FieldSpan]) -> bool {
        match spans.get(self.target) {
            Some(s) => self.test(s.slice(data), s.quoting),
            None => self.predicate.matches_empty,
        }
    }

    /// Filters whole lines without quotes and returns how many there are.
    pub fn plain(&mut self, host: &mut dyn Host, data: &[u8]) -> Res<Option<usize>> {
        let Some((lines, rows)) = scan_lines(data, self.opts.quote) else {
            return Ok(None);
        };
        let (crlf, out) = (lines == Lines::Crlf, &mut self.out);
        filter_plain(data, &self.opts, crlf, self.target, &self.predicate, out);
        out.check(host)?;
        Ok(Some(rows))
    }
}

impl FieldSink for Filter {
    fn unescape(&self) -> bool {
        false
    }

    fn on_field(&mut self, field: &[u8], _o: &Options, span: FieldSpan) {
        if self.matched == Some(false) {
            return;
        }
        if self.matched.is_none() && self.col == self.target {
            let hit = self.test(field, span.quoting);
            self.matched = Some(hit);
            if hit {
                self.out.append(self.before.view());
            }
            self.before.len = 0;
            if !hit {
                return;
            }
        }
        let out = if self.matched.is_some() {
            &mut self.out
        } else {
            &mut self.before
        };
        if self.col > 0 {
            out.push(self.opts.delimiter);
        } else if field.is_empty() {
            self.first_empty = true;
        }
        write_field(out, self.col, field, span.quoting, &self.opts, &self.opts);
        self.col += 1;
    }

    fn on_row(&mut self, row: Row) {
        let hit = self.matched.unwrap_or(self.predicate.matches_empty);
        if hit {
            self.out.append(self.before.view());
            if row.fields == 1 && self.first_empty {
                write_empty_row(&mut self.out, self.opts.quote);
            } else {
                self.out.push(b'\n');
            }
        }
        self.rollback_row();
    }
}

impl PlainSink for Filter {
    fn accepts(&self) -> bool {
        true
    }

    #[inline]
    fn next_column(&self) -> Option<usize> {
        Some(self.target)
    }

    #[inline]
    fn on_plain_field(&mut self, field: &[u8]) {
        self.matched = Some(self.predicate.matches(field));
    }

    #[inline]
    fn on_plain_row(&mut self, raw: &[u8], _row: Row) {
        if self.matched.take().unwrap_or(self.predicate.matches_empty) {
            self.out.append(raw);
        }
    }
}

impl QuotedSink for Filter {
    fn accepts_quoted(&self) -> bool {
        true
    }

    #[inline(always)]
    fn next_quoted_col(&self) -> Option<usize> {
        self.matched.is_none().then_some(self.target)
    }

    #[inline(always)]
    fn on_quoted_field(&mut self, field: &[u8], span: FieldSpan, _need_quotes: bool) {
        self.matched = Some(self.test(field, span.quoting));
    }

    #[inline(always)]
    fn on_quoted_row(&mut self, raw: &[u8], has_quote: bool, _row: Row) {
        if self.matched.take().unwrap_or(self.predicate.matches_empty) {
            write_record(&mut self.out, raw, has_quote, &self.opts);
        }
    }

    fn rollback_row(&mut self) {
        (self.col, self.matched, self.first_empty) = (0, None, false);
        self.before.len = 0;
    }
}
