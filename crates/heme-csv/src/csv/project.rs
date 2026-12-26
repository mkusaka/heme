//! Passes that only look at the columns a sink asks for.
use crate::grammar::is_bad_opts;
use crate::mode::Prefix;
use crate::scan::{Carry, Flags, Masks, quote_block, quote_faults};
use crate::simd::{U8x64, below};
use crate::types::{FieldSpan, Options, Quoting, Row};

/// Takes LF records without quotes and CRs. `next_column` names the next
/// column needed in this record; `None` skips the rest of it.
pub trait PlainSink {
    fn accepts(&self) -> bool;
    fn next_column(&self) -> Option<usize>;
    fn on_plain_field(&mut self, field: &[u8]);
    /// `raw` includes the LF.
    fn on_plain_row(&mut self, raw: &[u8], row: Row);
}

/// Takes LF records that may have quotes. Spans are relative to the record.
/// Anything irregular rolls the current record back.
pub trait QuotedSink {
    fn accepts_quoted(&self) -> bool;
    fn next_quoted_col(&self) -> Option<usize>;
    /// `need_quotes` tells whether the field may not be written without them.
    fn on_quoted_field(&mut self, field: &[u8], span: FieldSpan, need_quotes: bool);
    fn on_quoted_row(&mut self, raw: &[u8], has_quote: bool, row: Row);
    fn rollback_row(&mut self);
}

/// Whether no wanted column ends at the next `n` delimiters.
#[inline(always)]
fn skips(want: Option<usize>, col: usize, n: usize) -> bool {
    want.is_none_or(|k| k < col || k >= col + n)
}

#[inline(always)]
fn after_top(base: usize, m: u64) -> usize {
    base + 64 - m.leading_zeros() as usize
}

/// Walks delimiters `d` of one block; masks without a wanted column are skipped
/// as a whole.
#[inline(always)]
fn plain_delims<S: PlainSink>(
    data: &[u8],
    base: usize,
    mut d: u64,
    col: &mut usize,
    start: &mut usize,
    want: &mut Option<usize>,
    sink: &mut S,
) {
    while d != 0 {
        let n = d.count_ones() as usize;
        let skip = match *want {
            Some(k) if k >= *col && k < *col + n => k - *col,
            _ => {
                *col += n;
                *start = after_top(base, d);
                return;
            }
        };
        for _ in 0..skip {
            *start = base + d.trailing_zeros() as usize + 1;
            d &= d - 1;
        }
        let stop = base + d.trailing_zeros() as usize;
        d &= d - 1;
        sink.on_plain_field(&data[*start..stop]);
        *want = sink.next_column();
        *col += skip + 1;
        *start = stop + 1;
    }
}

/// Reads whole lines without quotes and CRs.
pub(crate) fn visit_plain<S: PlainSink>(
    data: &[u8],
    delim: u8,
    line: usize,
    sink: &mut S,
) -> Prefix {
    let n = data.len();
    let mut res = Prefix {
        consumed: n,
        line,
        ..Prefix::default()
    };
    let (mut first, mut start, mut col, mut base) = (0, 0, 0, 0);
    let mut want = sink.next_column();
    macro_rules! end_row {
        ($stop:expr) => {{
            let stop = $stop;
            if first < stop {
                if want == Some(col) {
                    sink.on_plain_field(&data[start..stop]);
                }
                col += 1;
            }
            start = stop + 1;
            res.rows += 1;
            res.fields += col;
            res.line += 1;
            let row = Row {
                next: start,
                fields: col,
                line: res.line,
            };
            sink.on_plain_row(&data[first..start], row);
            want = sink.next_column();
            first = start;
            col = 0;
        }};
    }
    while base + 64 <= n {
        let v = U8x64::load(data, base);
        let (mut delims, mut ends) = (v.eq(delim).bitmask(), v.eq(b'\n').bitmask());
        while ends != 0 {
            let bit = ends.trailing_zeros() as usize;
            ends &= ends - 1;
            let d = delims & below(bit);
            delims &= !below(bit);
            plain_delims(data, base, d, &mut col, &mut start, &mut want, sink);
            end_row!(base + bit);
        }
        plain_delims(data, base, delims, &mut col, &mut start, &mut want, sink);
        base += 64;
    }
    while base < n {
        let b = data[base];
        if b == delim {
            plain_delims(data, base, 1, &mut col, &mut start, &mut want, sink);
        } else if b == b'\n' {
            end_row!(base);
        }
        base += 1;
    }
    res
}

/// Reads LF records with regular quotes, in blocks. It stops at the last record
/// end before a CR, an irregular quote, a possible limit or the last 65 bytes.
pub(crate) fn visit_quoted<S: QuotedSink>(
    data: &[u8],
    o: &Options,
    line: usize,
    sink: &mut S,
) -> Prefix {
    let mut res = Prefix {
        line,
        ..Prefix::default()
    };
    if is_bad_opts(data.len(), o)
        || data.len() < 65
        || o.max_field_bytes <= 64
        || o.max_fields_per_row <= 65
    {
        return res;
    }
    let last = data.len() - 65;
    let (field_limit, fields_limit) = (o.max_field_bytes - 64, o.max_fields_per_row - 65);
    let (mut base, mut field, mut col) = (0, 0, 0);
    let mut lines = line;
    let (mut carry, mut flags) = (Carry::Closed, Flags::START);
    // The open field contains separators; the current record contains quotes.
    let (mut special, mut has_quote) = (false, false);
    let mut want = sink.next_quoted_col();
    while base <= last {
        if base > field && base - field > field_limit || col > fields_limit {
            break;
        }
        let v = U8x64::load(data, base);
        if v.eq(b'\r').any() {
            break;
        }
        let (quotes, lf) = (v.eq(o.quote), v.eq(b'\n').bitmask());
        let delim = v.eq(o.delimiter).bitmask();
        if carry == Carry::Closed && !quotes.any() {
            let (mut delims, mut ends) = (delim, lf);
            macro_rules! delims {
                ($d:expr) => {{
                    let mut d: u64 = $d;
                    if d != 0 {
                        let n = d.count_ones() as usize;
                        if skips(want, col, n) {
                            col += n;
                            field = after_top(base, d);
                        } else {
                            while d != 0 {
                                let stop = base + d.trailing_zeros() as usize;
                                d &= d - 1;
                                if want == Some(col) {
                                    let from = res.consumed;
                                    let span = FieldSpan::plain(field - from, stop - from);
                                    sink.on_quoted_field(&data[field..stop], span, false);
                                    want = sink.next_quoted_col();
                                }
                                col += 1;
                                field = stop + 1;
                            }
                        }
                    }
                }};
            }
            while ends != 0 {
                let bit = ends.trailing_zeros() as usize;
                ends &= ends - 1;
                delims!(delims & below(bit));
                delims &= !below(bit);
                let (row, stop) = (res.consumed, base + bit);
                if col != 0 || stop != row {
                    if want == Some(col) {
                        let span = FieldSpan::plain(field - row, stop - row);
                        sink.on_quoted_field(&data[field..stop], span, false);
                    }
                    col += 1;
                }
                field = stop + 1;
                lines += 1;
                res.rows += 1;
                res.fields += col;
                let found = Row {
                    next: field,
                    fields: col,
                    line: lines,
                };
                sink.on_quoted_row(&data[row..field], has_quote, found);
                (res.consumed, res.line) = (field, lines);
                (has_quote, col) = (false, 0);
                want = sink.next_quoted_col();
            }
            delims!(delims);
            flags = Flags {
                sep: (delim | lf) >> 63,
                ..Flags::NONE
            };
            base += 64;
            continue;
        }
        let quote = quotes.bitmask();
        let b = quote_block(
            Masks {
                delim,
                quote,
                lf,
                cr: 0,
            },
            carry,
        );
        if quote_faults(b.open, b.sep, flags.sep, b.after_close) != 0 {
            break;
        }
        carry = b.next;
        let before = lines;
        lines += lf.count_ones() as usize;
        let seps = delim | lf;
        // Without a record end, the quotes belong to the current record.
        has_quote |= b.lf == 0;
        if b.sep == 0 {
            // The open field covers the block, or starts exactly here.
            flags.quoted |= field == base && b.open & 1 != 0;
            flags.escaped |= b.escaped != 0;
            flags.sep = 0;
            special |= seps != 0;
            base += 64;
            continue;
        }
        let n = b.delim.count_ones() as usize;
        if b.lf == 0 && skips(want, col, n) {
            col += n;
            field = after_top(base, b.delim);
        } else {
            let mut left = b.sep;
            let mut row_bit = 0;
            while left != 0 {
                let bit = left.trailing_zeros() as usize;
                left &= left - 1;
                let (row, stop) = (res.consumed, base + bit);
                let ends = b.lf >> bit & 1 != 0;
                if !ends || col != 0 || stop != row {
                    if want == Some(col) {
                        let (quoted, inside, old) = if field < base {
                            (flags.quoted, below(bit), flags.escaped)
                        } else {
                            let from = field - base;
                            let inside = below(bit) ^ below(from);
                            (b.open >> from & 1 != 0, inside, false)
                        };
                        let escaped = quoted && (old || b.escaped & inside != 0);
                        let needs =
                            quoted && (escaped || field < base && special || seps & inside != 0);
                        let quoting = match (quoted, escaped) {
                            (false, _) => Quoting::Plain,
                            (_, false) => Quoting::Quoted,
                            _ => Quoting::Escaped,
                        };
                        let (lo, hi) = (field + usize::from(quoted), stop - usize::from(quoted));
                        let span = FieldSpan {
                            start: lo - row,
                            end: hi - row,
                            quoting,
                        };
                        sink.on_quoted_field(&data[lo..hi], span, needs);
                        want = sink.next_quoted_col();
                    }
                    col += 1;
                }
                field = stop + 1;
                (flags.quoted, flags.escaped, special) = (false, false, false);
                if ends {
                    let line = before + (lf & below(bit + 1)).count_ones() as usize;
                    has_quote |= quote & (below(bit) ^ below(row_bit)) != 0;
                    res.rows += 1;
                    res.fields += col;
                    let found = Row {
                        next: field,
                        fields: col,
                        line,
                    };
                    sink.on_quoted_row(&data[row..field], has_quote, found);
                    (res.consumed, res.line) = (field, line);
                    row_bit = bit + 1;
                    (has_quote, col) = (false, 0);
                    want = sink.next_quoted_col();
                }
            }
            has_quote |= quote & !below(row_bit) != 0;
        }
        flags = Flags {
            sep: b.sep >> 63,
            ..Flags::NONE
        };
        special = false;
        if field < base + 64 {
            let from = field - base;
            let rest = u64::MAX << from;
            if b.open >> from & 1 != 0 {
                flags.quoted = true;
                flags.escaped = b.escaped & rest != 0;
                special = seps & rest != 0;
            }
        }
        base += 64;
    }
    if res.consumed < base || base <= last {
        sink.rollback_row();
    }
    res
}
