//! The block scanner behind every way of reading records.
//!
//! Each block of 64 bytes becomes masks of delimiters, quotes and line breaks.
//! The running parity of the quotes tells which of them are quoted. Whatever
//! breaks the regular pattern goes through the exact grammar, one record at a
//! time.
use crate::escape::{Unescape, emit_clamped, emit_escaped_drop64, emit_escaped_straddle};
use crate::grammar::{count_newlines, finish_row, is_bad_opts, line_at, row_is_complete, skip_cr};
use crate::mode::{Block, Pending, Plan, Prefix, StreamState, batch_full, flush};
use crate::simd::{U8x64, below, prefix_xor};
use crate::types::{Error, FieldSink, FieldSpan, NoopSink, Options, Problem, Quoting, Result, Row};

/// What the end of a block says about the next one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Carry {
    Closed,
    /// A quoted field is open.
    Inside,
    /// The last byte was a closing quote, or the first half of a pair.
    AfterClose,
}

#[derive(Clone, Copy)]
pub(crate) struct Masks {
    pub delim: u64,
    pub quote: u64,
    pub lf: u64,
    pub cr: u64,
}

impl Masks {
    #[inline(always)]
    pub fn of(v: U8x64, delim: u8, quote: u8) -> Masks {
        Masks {
            delim: v.eq(delim).bitmask(),
            quote: v.eq(quote).bitmask(),
            lf: v.eq(b'\n').bitmask(),
            cr: v.eq(b'\r').bitmask(),
        }
    }
}

/// A block after its quotes were paired. `delim`, `lf` and `cr` are outside of
/// quotes, and `escaped` marks the second quote of each doubled pair.
#[derive(Clone, Copy)]
pub(crate) struct QuoteBlock {
    pub inside: u64,
    pub open: u64,
    pub delim: u64,
    pub lf: u64,
    pub cr: u64,
    pub sep: u64,
    pub after_close: u64,
    pub escaped: u64,
    pub next: Carry,
}

#[inline(always)]
pub(crate) fn quote_block(m: Masks, carry: Carry) -> QuoteBlock {
    let before = if carry == Carry::Inside { u64::MAX } else { 0 };
    let inside = prefix_xor(m.quote) ^ before;
    let open = m.quote & inside;
    let close = m.quote & !inside;
    let (delim, lf, cr) = (m.delim & !inside, m.lf & !inside, m.cr & !inside);
    let after_close = close << 1 | u64::from(carry == Carry::AfterClose);
    QuoteBlock {
        inside,
        open,
        delim,
        lf,
        cr,
        sep: delim | lf | cr,
        after_close,
        escaped: open & after_close,
        next: if inside >> 63 != 0 {
            Carry::Inside
        } else if close >> 63 != 0 {
            Carry::AfterClose
        } else {
            Carry::Closed
        },
    }
}

/// An opening quote must follow a separator or a closing quote, and a closing
/// one must precede either. The exact grammar judges everything else.
#[inline(always)]
pub(crate) fn quote_faults(open: u64, sep: u64, start_sep: u64, after_close: u64) -> u64 {
    let after_sep = sep << 1 | start_sep;
    open & !(after_sep | after_close) | after_close & !(sep | open)
}

/// Whether the quotes `q` of a block are ordinary bytes: in lenient mode, those
/// inside of unquoted fields are.
#[inline(always)]
pub(crate) fn plain_quotes(q: u64, sep: u64, start_sep: u64, strict: bool) -> bool {
    q == 0 || !strict && q & (sep << 1 | start_sep) == 0
}

/// Record ends: every CR, and every LF that does not belong to one.
#[inline(always)]
pub(crate) fn row_ends(lf: u64, cr: u64, prev_cr: u64) -> u64 {
    cr | lf & !(cr << 1 | prev_cr)
}

/// The start of the record after the break at `stop`, lane `bit` of its block.
#[inline(always)]
pub(crate) fn after_break(data: &[u8], lf: u64, cr: u64, bit: usize, stop: usize) -> usize {
    if cr >> bit & 1 == 0 {
        stop + 1
    } else if bit < 63 {
        stop + 1 + (lf >> (bit + 1) & 1) as usize
    } else {
        skip_cr(data, stop)
    }
}

/// The CRs of the block at `base` that an LF follows.
#[inline(always)]
pub(crate) fn crlf_mask(data: &[u8], base: usize, lf: u64, cr: u64) -> u64 {
    if cr == 0 {
        return 0;
    }
    let next = cr >> 63 != 0 && data.get(base + 64) == Some(&b'\n');
    cr & (lf >> 1) | u64::from(next) << 63
}

/// Skips blocks inside of an unquoted field.
#[inline]
fn skip_plain(data: &[u8], mut base: usize, last: usize, o: &Options) -> usize {
    while base <= last && base + 64 <= data.len() {
        let v = U8x64::load(data, base);
        let mut hits = v.eq(o.delimiter) | v.eq(b'\n') | v.eq(b'\r');
        if o.strict_quotes {
            hits |= v.eq(o.quote);
        }
        if hits.any() {
            break;
        }
        base += 64;
    }
    base
}

/// Skips blocks inside of a quoted field. Returns the new base, the line breaks
/// passed, and whether the last byte was a CR.
#[inline]
pub(crate) fn skip_quoted<const LINES: bool>(
    data: &[u8],
    mut base: usize,
    last: usize,
    quote: u8,
    mut prev_cr: u64,
) -> (usize, usize, u64) {
    let mut lines = 0;
    while base <= last && base + 64 <= data.len() {
        let v = U8x64::load(data, base);
        if v.eq(quote).any() {
            break;
        }
        if LINES {
            let (lf, cr) = (v.eq(b'\n'), v.eq(b'\r'));
            if (lf | cr).any() {
                let cr = cr.bitmask();
                lines += row_ends(lf.bitmask(), cr, prev_cr).count_ones() as usize;
                prev_cr = cr >> 63;
            } else {
                prev_cr = 0;
            }
        }
        base += 64;
    }
    (base, lines, prev_cr)
}

/// The last block base at which a field that starts at `from` stays in bounds.
#[inline(always)]
pub(crate) fn last_base(from: usize, last: usize, limit: usize) -> usize {
    if last > from && last - from > limit {
        from + limit
    } else {
        last
    }
}

/// Everything the previous block says about the current one.
#[derive(Clone, Copy)]
pub(crate) struct Flags {
    /// It ended with a separator.
    pub sep: u64,
    /// It ended with a CR outside of quotes.
    pub cr: u64,
    /// It ended with a CR.
    pub any_cr: u64,
    /// The open field starts with a quote.
    pub quoted: bool,
    /// The open field contains a doubled quote.
    pub escaped: bool,
}

impl Flags {
    pub const START: Flags = Flags {
        sep: 1,
        cr: 0,
        any_cr: 0,
        quoted: false,
        escaped: false,
    };
    pub const NONE: Flags = Flags {
        sep: 0,
        ..Flags::START
    };
}

/// Progress through the records.
#[derive(Clone, Copy)]
struct Walk {
    row: usize,
    field: usize,
    /// Fields before `field` in the current record.
    fields: usize,
    /// The line of the current record, and line breaks inside of it so far.
    line: usize,
    inner: usize,
    rows: usize,
    total: usize,
}

impl Walk {
    fn prefix(&self) -> Prefix {
        Prefix {
            consumed: self.row,
            rows: self.rows,
            fields: self.total,
            line: self.line,
        }
    }
}

/// Separators of one block, and what its quotes mean.
#[derive(Clone, Copy)]
struct Seps {
    delim: u64,
    ends: u64,
    crlf: u64,
    open: u64,
    escaped: u64,
    /// Line breaks inside of quotes.
    breaks: u64,
}

struct Scan<'a, S, P> {
    data: &'a [u8],
    o: &'a Options,
    sink: &'a mut S,
    un: &'a mut Unescape,
    pending: &'a mut P,
    unescape: bool,
}

impl<S: FieldSink, P: Pending> Scan<'_, S, P> {
    /// The field in `w.field..base + bit`, which starts in this block.
    #[inline(always)]
    fn span<const QUOTED: bool, const ESCAPED: bool>(
        w: &Walk,
        base: usize,
        bit: usize,
        m: &Seps,
    ) -> (FieldSpan, u64) {
        if !QUOTED {
            return (FieldSpan::plain(w.field, base + bit), 0);
        }
        let from = (w.field - base) & 63;
        let quoted = (m.open >> from & 1) as usize;
        let drop = if ESCAPED {
            m.escaped & (below(bit) ^ below(from))
        } else {
            0
        };
        let quoting = match (quoted, drop) {
            (0, _) => Quoting::Plain,
            (_, 0) => Quoting::Quoted,
            _ => Quoting::Escaped,
        };
        let span = FieldSpan {
            start: w.field + quoted,
            end: base + bit - quoted,
            quoting,
        };
        (span, drop >> ((from + 1) & 63))
    }

    #[inline(always)]
    fn emit<const ESCAPED: bool>(&mut self, (span, drop): (FieldSpan, u64)) {
        if ESCAPED && span.quoting == Quoting::Escaped && self.unescape {
            emit_escaped_drop64(self.sink, self.data, self.o, span, drop, self.un);
        } else {
            emit_clamped(self.sink, self.data, self.o, span);
        }
    }

    #[inline(always)]
    fn end_row<const LINES: bool>(&mut self, w: &mut Walk, next: usize) {
        let line = if LINES { w.line + 1 + w.inner } else { 0 };
        let fields = w.fields;
        self.sink.on_row(Row { next, fields, line });
        *w = Walk {
            row: next,
            field: next,
            fields: 0,
            line,
            inner: 0,
            rows: w.rows + 1,
            total: w.total + fields,
        };
    }

    /// Emits everything that ends in the block at `base`. True when the batch
    /// is full, which leaves the rest of the block for the next pass.
    #[inline(always)]
    fn block<const LINES: bool, const LIMIT: usize, const QUOTED: bool, const ESCAPED: bool>(
        &mut self,
        w: &mut Walk,
        base: usize,
        mut m: Seps,
        flags: Flags,
    ) -> bool {
        // A stream may only emit fields of records that are complete.
        let direct = !P::BUFFERED || m.ends != 0;
        if P::BUFFERED && direct && self.pending.len() != 0 {
            flush(self.pending, self.sink, self.data, self.o, self.un);
        }
        if QUOTED && w.field < base {
            // The open field may have started with a quote in an earlier block.
            let bit = (m.delim | m.ends).trailing_zeros() as usize;
            let before = below(bit);
            let quoted = usize::from(flags.quoted);
            let escaped = ESCAPED && (flags.escaped || m.escaped & before != 0);
            let span = FieldSpan {
                start: w.field + quoted,
                end: base + bit - quoted,
                quoting: match (flags.quoted, escaped) {
                    (false, _) => Quoting::Plain,
                    (true, false) => Quoting::Quoted,
                    (true, true) => Quoting::Escaped,
                },
            };
            if !direct {
                self.pending.push(span);
            } else if ESCAPED && span.quoting == Quoting::Escaped && self.unescape {
                emit_escaped_straddle(self.sink, self.data, self.o, span, self.un);
            } else {
                emit_clamped(self.sink, self.data, self.o, span);
            }
            w.fields += 1;
            m.escaped &= !before;
            if m.ends >> bit & 1 != 0 {
                m.ends &= m.ends - 1;
                if LINES {
                    w.inner += (m.breaks & before).count_ones() as usize;
                    m.breaks &= !before;
                }
                let next = base + bit + 1 + (m.crlf >> bit & 1) as usize;
                self.end_row::<LINES>(w, next);
                if batch_full(LIMIT, w.rows, w.total) {
                    return true;
                }
            } else {
                m.delim &= m.delim - 1;
                w.field = base + bit + 1;
            }
        }
        while m.ends != 0 {
            let bit = m.ends.trailing_zeros() as usize;
            m.ends &= m.ends - 1;
            let before = (1 << bit) - 1;
            let mut d = m.delim & before;
            m.delim &= !before;
            w.fields += d.count_ones() as usize;
            while d != 0 {
                let stop = d.trailing_zeros() as usize;
                d &= d - 1;
                self.emit::<ESCAPED>(Self::span::<QUOTED, ESCAPED>(w, base, stop, &m));
                w.field = base + stop + 1;
            }
            // A blank line has no fields.
            if w.fields != 0 || base + bit != w.field {
                w.fields += 1;
                self.emit::<ESCAPED>(Self::span::<QUOTED, ESCAPED>(w, base, bit, &m));
            }
            if QUOTED && LINES && m.breaks != 0 {
                w.inner += (m.breaks & before).count_ones() as usize;
                m.breaks &= !before;
            }
            let next = base + bit + 1 + (m.crlf >> bit & 1) as usize;
            self.end_row::<LINES>(w, next);
            if batch_full(LIMIT, w.rows, w.total) {
                return true;
            }
        }
        w.fields += m.delim.count_ones() as usize;
        while m.delim != 0 {
            let stop = m.delim.trailing_zeros() as usize;
            m.delim &= m.delim - 1;
            let field = Self::span::<QUOTED, ESCAPED>(w, base, stop, &m);
            if P::BUFFERED {
                self.pending.push(field.0);
            } else {
                self.emit::<ESCAPED>(field);
            }
            w.field = base + stop + 1;
        }
        if QUOTED && LINES {
            w.inner += m.breaks.count_ones() as usize;
        }
        false
    }

    /// Hands the rest of the current record to the exact grammar. False when a
    /// stream needs more input for it.
    #[cold]
    fn finish<const LINES: bool>(&mut self, w: &mut Walk, plan: &Plan) -> Result<bool> {
        let (data, o, eof) = (self.data, self.o, !P::BUFFERED);
        let line = w.line + count_newlines(data, w.row, w.field);
        let res = if eof {
            finish_row(data, w.field, w.fields, line, o, self.sink, self.un)
        } else {
            finish_row(data, w.field, w.fields, line, o, self.pending, self.un)
        };
        let row = match res {
            Ok(row) if row_is_complete(data, row.next, o, eof) => row,
            Err(e) if eof || e.problem != Problem::UnclosedQuote => {
                self.pending.clear();
                // Lazy passes count lines only now.
                let before = if LINES {
                    0
                } else {
                    line_at(data, plan.origin.at, plan.origin.line, w.row)
                };
                return Err(e.shifted(plan.base_offset).shifted_lines(before));
            }
            _ => {
                self.pending.clear();
                return Ok(false);
            }
        };
        if P::BUFFERED {
            flush(self.pending, self.sink, data, o, self.un);
        }
        let line = if LINES { row.line } else { 0 };
        self.sink.on_row(Row { line, ..row });
        *w = Walk {
            row: row.next,
            field: row.next,
            fields: 0,
            line,
            inner: 0,
            rows: w.rows + 1,
            total: w.total + row.fields,
        };
        Ok(true)
    }
}

/// Reads records from `plan.start` on: all, or as many as `LIMIT` says.
pub(crate) fn scan<S: FieldSink, P: Pending, const LINES: bool, const LIMIT: usize>(
    data: &[u8],
    sink: &mut S,
    plan: &mut Plan,
    o: &Options,
    un: &mut Unescape,
    pending: &mut P,
) -> Result<Prefix> {
    let start = plan.start;
    let cached = plan.block.take();
    pending.clear();
    let mut w = Walk {
        row: start,
        field: start,
        fields: 0,
        line: if LINES { plan.line } else { 0 },
        inner: 0,
        rows: 0,
        total: 0,
    };
    if start >= data.len() {
        return Ok(w.prefix());
    }
    let unescape = sink.unescape();
    if unescape {
        un.reserve();
    }
    let mut s = Scan {
        data,
        o,
        sink,
        un,
        pending,
        unescape,
    };
    // A stream looks one byte past each block to recognize a CRLF.
    let ahead = 64 + usize::from(P::BUFFERED);
    let blocks = !is_bad_opts(data.len(), o)
        && data.len() >= ahead
        && (LIMIT == crate::mode::ALL || start + 64 <= data.len());
    if blocks {
        let last = data.len() - ahead;
        if scan_blocks::<S, P, LINES, LIMIT>(&mut s, &mut w, plan, cached, last)? {
            return Ok(w.prefix());
        }
    }
    while w.field < data.len() || w.fields > 0 {
        if !s.finish::<LINES>(&mut w, plan)? || batch_full(LIMIT, w.rows, w.total) {
            break;
        }
    }
    Ok(w.prefix())
}

/// Returns true when the pass is over, false when the tail remains.
#[inline(always)]
fn scan_blocks<S: FieldSink, P: Pending, const LINES: bool, const LIMIT: usize>(
    s: &mut Scan<'_, S, P>,
    w: &mut Walk,
    plan: &mut Plan,
    cached: Option<Block>,
    last: usize,
) -> Result<bool> {
    let (data, o) = (s.data, s.o);
    let field_limit = o.max_field_bytes - 64;
    let fields_limit = o.max_fields_per_row - 65;
    let mut cached = cached.filter(|_| LIMIT != crate::mode::ALL);
    let mut base = cached.map_or(w.field, |b| b.base);
    let mut flags = Flags::START;
    let mut carry = Carry::Closed;
    while base <= last {
        let mut cold = base > w.field && base - w.field > field_limit || w.fields > fields_limit;
        if !cold && w.field + 64 <= base && carry != Carry::AfterClose {
            // The middle of a long field.
            let to = last_base(w.field, last, field_limit);
            let from = base;
            if carry == Carry::Inside {
                let (next, lines, cr) = skip_quoted::<LINES>(data, base, to, o.quote, flags.any_cr);
                if next != from {
                    w.inner += lines;
                    (flags.sep, flags.cr, flags.any_cr) = (0, 0, cr);
                    base = next;
                }
            } else {
                base = skip_plain(data, base, to, o);
                if base != from {
                    flags = Flags::NONE;
                }
            }
            if base != from && (base > last || base - w.field > field_limit) {
                continue;
            }
        }
        if !cold {
            let mut start_sep = flags.sep;
            let masks = if let Some(b) = cached.take() {
                let rel = w.field - base;
                let live = u64::MAX << rel;
                start_sep = 1 << rel;
                plan.block = Some(b);
                Masks {
                    delim: b.delim & live,
                    quote: b.quote & live,
                    lf: b.lf & live,
                    cr: b.cr & live,
                }
            } else {
                let v = U8x64::load(data, base);
                let (q, cr) = (v.eq(o.quote), v.eq(b'\r'));
                let (delim, lf) = (v.eq(o.delimiter).bitmask(), v.eq(b'\n').bitmask());
                if carry == Carry::Closed && flags.cr == 0 && !(q | cr).any() {
                    // Neither quotes nor CRs.
                    let m = Seps {
                        delim,
                        ends: lf,
                        crlf: 0,
                        open: 0,
                        escaped: 0,
                        breaks: 0,
                    };
                    if s.block::<LINES, LIMIT, false, false>(w, base, m, flags) {
                        let block = Block {
                            base,
                            delim,
                            quote: 0,
                            lf,
                            cr: 0,
                        };
                        plan.cache(block, w.row);
                        return Ok(true);
                    }
                    flags = Flags {
                        sep: (delim | lf) >> 63,
                        ..Flags::NONE
                    };
                    base += 64;
                    continue;
                }
                let m = Masks {
                    delim,
                    quote: q.bitmask(),
                    lf,
                    cr: cr.bitmask(),
                };
                if LIMIT != crate::mode::ALL {
                    let Masks {
                        delim,
                        quote,
                        lf,
                        cr,
                    } = m;
                    plan.block = Some(Block {
                        base,
                        delim,
                        quote,
                        lf,
                        cr,
                    });
                }
                m
            };
            let Masks {
                delim,
                quote,
                lf,
                cr,
            } = masks;
            let sep = delim | lf | cr;
            if carry == Carry::Closed && plain_quotes(quote, sep, start_sep, o.strict_quotes) {
                let m = Seps {
                    delim,
                    ends: row_ends(lf, cr, flags.cr),
                    crlf: crlf_mask(data, base, lf, cr),
                    open: 0,
                    escaped: 0,
                    breaks: 0,
                };
                if s.block::<LINES, LIMIT, false, false>(w, base, m, flags) {
                    keep_block(plan, w.row);
                    return Ok(true);
                }
                flags = Flags {
                    sep: sep >> 63,
                    cr: cr >> 63,
                    any_cr: cr >> 63,
                    ..Flags::NONE
                };
                base += 64;
                continue;
            }
            let b = quote_block(masks, carry);
            cold = quote_faults(b.open, b.sep, start_sep, b.after_close) != 0;
            if !cold {
                let breaks = if LINES && (lf | cr) & b.inside != 0 {
                    row_ends(lf, cr, flags.any_cr) & b.inside
                } else {
                    0
                };
                let ends = row_ends(b.lf, b.cr, flags.cr);
                let tail = Flags {
                    sep: b.sep >> 63,
                    cr: b.cr >> 63,
                    any_cr: cr >> 63,
                    ..Flags::NONE
                };
                if w.field < base && b.delim | ends == 0 {
                    // The open field covers the whole block.
                    w.inner += breaks.count_ones() as usize;
                    flags = Flags {
                        quoted: flags.quoted,
                        escaped: flags.escaped || b.escaped != 0,
                        ..tail
                    };
                } else {
                    let m = Seps {
                        delim: b.delim,
                        ends,
                        crlf: crlf_mask(data, base, b.lf, b.cr),
                        open: b.open,
                        escaped: b.escaped,
                        breaks,
                    };
                    let full = if b.escaped == 0 && !flags.escaped {
                        s.block::<LINES, LIMIT, true, false>(w, base, m, flags)
                    } else {
                        s.block::<LINES, LIMIT, true, true>(w, base, m, flags)
                    };
                    if full {
                        keep_block(plan, w.row);
                        return Ok(true);
                    }
                    flags = tail;
                    if w.field < base + 64 {
                        let rel = w.field - base;
                        flags.quoted = b.open >> rel & 1 != 0;
                        flags.escaped = b.escaped & (u64::MAX << rel) != 0;
                    }
                }
                carry = b.next;
                base += 64;
                continue;
            }
        }
        plan.block = None;
        if !s.finish::<LINES>(w, plan)? || batch_full(LIMIT, w.rows, w.total) {
            return Ok(true);
        }
        base = w.row;
        (flags, carry) = (Flags::START, Carry::Closed);
    }
    plan.block = None;
    Ok(false)
}

/// Keeps the current block for the next pass if that starts inside of it.
#[inline(always)]
fn keep_block(plan: &mut Plan, next: usize) {
    if let Some(b) = plan.block.take() {
        plan.cache(b, next);
    }
}

/// Reads complete input without deferring anything.
#[inline]
pub(crate) fn scan_direct<S: FieldSink, const LIMIT: usize>(
    data: &[u8],
    sink: &mut S,
    plan: &mut Plan,
    o: &Options,
    un: &mut Unescape,
) -> Result<Prefix> {
    if o.track_lines {
        scan::<S, NoopSink, true, LIMIT>(data, sink, plan, o, un, &mut NoopSink)
    } else {
        scan::<S, NoopSink, false, LIMIT>(data, sink, plan, o, un, &mut NoopSink)
    }
}

/// Reads part of a stream, which always knows its lines. Without `eof`, the
/// last record may be incomplete and stays unread.
pub(crate) fn scan_stream<S: FieldSink>(
    data: &[u8],
    sink: &mut S,
    mut plan: Plan,
    o: &Options,
    un: &mut Unescape,
    pending: &mut StreamState,
    eof: bool,
) -> std::result::Result<Prefix, Error> {
    if eof {
        scan::<S, NoopSink, true, 0>(data, sink, &mut plan, o, un, &mut NoopSink)
    } else {
        scan::<S, StreamState, true, 0>(data, sink, &mut plan, o, un, pending)
    }
}
