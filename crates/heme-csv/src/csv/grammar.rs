//! The exact record grammar, one field at a time. It drives the incremental
//! probe of split records and everything the block scanner hands over.
use crate::escape::{Unescape, emit_quoted, emit_raw};
use crate::simd::{U8x16, U8x64, below, prefix_xor};
use crate::types::{Error, FieldSink, Options, Problem, Quoting, Result, Row, find, find3};

/// Line breaks in `data[from..to]`: LF, CRLF or a lone CR.
pub(crate) fn count_newlines(data: &[u8], from: usize, to: usize) -> usize {
    let part = &data[from..to];
    let ends = |(i, b): (usize, &u8)| *b == b'\n' || *b == b'\r' && part.get(i + 1) != Some(&b'\n');
    part.iter().enumerate().filter(|x| ends(*x)).count()
}

/// The line at `at`, given the one at `start`.
pub(crate) fn line_at(data: &[u8], start: usize, line: usize, at: usize) -> usize {
    line + if start == at {
        0
    } else {
        count_newlines(data, start, at)
    }
}

/// Where the record after the CR at `at` starts.
#[inline(always)]
pub(crate) fn skip_cr(data: &[u8], at: usize) -> usize {
    at + 1 + usize::from(data.get(at + 1) == Some(&b'\n'))
}

/// Whether delimiter, quote and line breaks can be told apart.
#[inline(always)]
pub(crate) fn can_probe(o: &Options) -> bool {
    let breaks = |b: u8| b == b'\n' || b == b'\r';
    o.delimiter != o.quote && !breaks(o.delimiter) && !breaks(o.quote) && o.max_fields_per_row > 0
}

/// Whether the block scanner has to leave everything to the grammar.
#[inline(always)]
pub(crate) fn is_bad_opts(len: usize, o: &Options) -> bool {
    !can_probe(o) || o.max_field_bytes < 64 || o.max_fields_per_row < 65 || len < 64
}

/// Whether more input cannot change the record that ends at `next`.
#[inline(always)]
pub(crate) fn row_is_complete(data: &[u8], next: usize, o: &Options, eof: bool) -> bool {
    eof || next < data.len()
        || next == data.len()
            && data.last() == Some(&b'\n')
            && o.delimiter != b'\n'
            && o.quote != b'\n'
}

/// Where an unquoted field that starts at `from` ends, and in strict mode the
/// first quote before that. It may spend `remaining` bytes.
#[inline(always)]
fn plain_run(data: &[u8], from: usize, remaining: usize, o: &Options) -> (usize, usize) {
    let len = data.len();
    let cap = if len > from && len - from > remaining {
        from + remaining + 1
    } else {
        len
    };
    let near = cap.min(from + 16);
    let stops = |b: u8| b == o.delimiter || b == b'\n' || b == b'\r';
    let mut end = from;
    while end < near && !stops(data[end]) {
        end += 1;
    }
    if end == near && end < cap {
        end = find3(data, end, cap, o.delimiter, b'\n', b'\r');
    }
    if !o.strict_quotes {
        return (end, end);
    }
    let last = if end - from > remaining {
        from + remaining
    } else {
        end
    };
    let quote = find(data, from, last, o.quote);
    (end, if quote < last { quote } else { end })
}

/// Line breaks among the lanes of `mask` in the block at `base`.
#[inline(always)]
fn block_breaks(v: U8x64, mask: u64, data: &[u8], base: usize) -> usize {
    let (lf, cr) = (v.eq(b'\n').bitmask(), v.eq(b'\r').bitmask() & mask);
    let next = u64::from(cr >> 63 != 0 && data.get(base + 64) == Some(&b'\n')) << 63;
    ((lf & mask) | (cr & !((lf >> 1) | next))).count_ones() as usize
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Start,
    Plain,
    Quoted,
    AfterQuote,
    Separator,
    AfterCr,
}

/// Where the grammar stands. Only the end of a chunk suspends it, so it holds
/// no spans.
#[derive(Clone, Copy)]
pub(crate) struct RecordState {
    phase: Phase,
    /// Bytes of the current field so far.
    spent: usize,
    fields: usize,
}

impl RecordState {
    #[inline(always)]
    pub fn new(fields: usize) -> RecordState {
        RecordState {
            phase: Phase::Start,
            spent: 0,
            fields,
        }
    }
}

enum Event {
    More,
    Invalid {
        error: Error,
        at: usize,
    },
    Field {
        start: usize,
        end: usize,
        quoting: Quoting,
        lines: usize,
    },
    End {
        next: usize,
        lines: usize,
    },
}

struct Run {
    end: usize,
    quoting: Quoting,
    lines: usize,
    closed: bool,
}

/// Skips quoted text in blocks, up to the first unmatched quote.
fn quoted_blocks(data: &[u8], from: usize, remaining: usize, quote: u8) -> Run {
    let last = data.len() - 64;
    let mut run = Run {
        end: from,
        quoting: Quoting::Quoted,
        lines: 0,
        closed: false,
    };
    while run.end <= last && run.end - from <= remaining {
        let v = U8x64::load(data, run.end);
        if !(v.eq(quote) | v.eq(b'\n') | v.eq(b'\r')).any() {
            run.end += 64;
            continue;
        }
        let q = v.eq(quote).bitmask();
        let parity = prefix_xor(q);
        let past = parity & !q;
        // An odd quote in the last lane waits for the byte after it.
        let n = if past != 0 {
            past.trailing_zeros() as usize - 1
        } else {
            64 - (parity >> 63) as usize
        };
        let inside = below(n);
        if q & inside != 0 {
            run.quoting = Quoting::Escaped;
        }
        run.lines += block_breaks(v, inside, data, run.end);
        run.end += n;
        if past != 0 {
            run.closed = true;
            break;
        }
    }
    run
}

/// Finds the first unmatched quote. It spends no byte of the allowance.
#[inline(always)]
fn quoted_run(data: &[u8], from: usize, remaining: usize, quote: u8) -> Run {
    let len = data.len();
    let mut run = Run {
        end: from,
        quoting: Quoting::Quoted,
        lines: 0,
        closed: false,
    };
    if from >= len {
        return run;
    }
    if len - from >= 64 {
        run = quoted_blocks(data, from, remaining, quote);
        if run.closed || run.end - from > remaining || run.end >= len {
            return run;
        }
    }
    let mut at = run.end;
    while at + 16 <= len {
        let v = U8x16::load(data, at);
        if (v.eq(quote) | v.eq(b'\n') | v.eq(b'\r')).any() {
            break;
        }
        at += 16;
    }
    while at < len {
        let b = data[at];
        if b == quote {
            if data.get(at + 1) != Some(&quote) {
                break;
            }
            run.quoting = Quoting::Escaped;
            at += 2;
        } else {
            let ends = b == b'\n' || b == b'\r' && data.get(at + 1) != Some(&b'\n');
            run.lines += usize::from(ends);
            at += 1;
        }
    }
    run.end = at;
    run
}

/// Advances by one field or record end. In a probe (`!eof`), the reported
/// position is the shortest prefix that proves an end or an error.
fn record_event(
    data: &[u8],
    from: usize,
    line: usize,
    o: &Options,
    eof: bool,
    st: &mut RecordState,
) -> Event {
    let (mut i, len, limit) = (from, data.len(), o.max_field_bytes);
    if st.phase == Phase::AfterCr {
        if i == len {
            return Event::More;
        }
        return Event::End {
            next: i + 1,
            lines: 1,
        };
    }
    if st.phase == Phase::Separator {
        if i == len {
            return Event::End { next: i, lines: 0 };
        }
        if data[i] == o.delimiter {
            i += 1;
            (st.phase, st.spent) = (Phase::Start, 0);
        }
    }
    if st.phase == Phase::Start && i < len && st.fields == 0 {
        let b = data[i];
        if (b == b'\n' || b == b'\r') && b != o.delimiter && b != o.quote {
            st.phase = Phase::Separator;
        }
    }
    if st.phase == Phase::Separator {
        if data[i] != b'\r' {
            return Event::End {
                next: i + 1,
                lines: 1,
            };
        }
        if eof {
            return Event::End {
                next: skip_cr(data, i),
                lines: 1,
            };
        }
        if i + 1 == len {
            st.phase = Phase::AfterCr;
            return Event::More;
        }
        // One byte of lookahead; the replay leaves it to the next record.
        return Event::End {
            next: i + 2,
            lines: 1,
        };
    }
    let start = i;
    let error = |problem, line, offset| Error {
        problem,
        line,
        offset,
    };
    if st.fields >= o.max_fields_per_row {
        let error = error(Problem::TooManyFields, line, i + 1);
        return Event::Invalid { error, at: i };
    }
    if st.phase == Phase::Start {
        if i == len && !eof {
            return Event::More;
        }
        st.phase = Phase::Plain;
        if i < len && data[i] == o.quote {
            st.phase = Phase::Quoted;
            i += 1;
        }
    }
    let large = |at| Event::Invalid {
        error: error(Problem::FieldTooLarge, line, start + 1),
        at,
    };
    if st.phase == Phase::AfterQuote {
        if i == len {
            return Event::More;
        }
        if data[i] == o.quote {
            if limit - st.spent < 2 {
                return large(i + 1);
            }
            st.spent += 2;
            st.phase = Phase::Quoted;
            i += 1;
        }
    }
    let (mut quoting, mut lines) = (Quoting::Plain, 0);
    if st.phase == Phase::Quoted {
        let remaining = limit - st.spent;
        let run = quoted_run(data, i, remaining, o.quote);
        if run.end - i > remaining {
            // A quote at the limit is legal until its mate proves it is payload.
            let over = i + remaining;
            let mate = data[over] == o.quote && over + 1 < len;
            return large(over + 1 + usize::from(mate));
        }
        st.spent += run.end - i;
        if run.end == len {
            if !eof {
                return Event::More;
            }
            let error = error(Problem::UnclosedQuote, line, start + 1);
            return Event::Invalid { error, at: len };
        }
        (quoting, lines) = (run.quoting, run.lines);
        i = run.end + 1;
        st.phase = Phase::AfterQuote;
        if i == len && !eof {
            return Event::More;
        }
    }
    if st.phase == Phase::AfterQuote && i < len {
        let b = data[i];
        if b != o.delimiter && b != b'\n' && b != b'\r' {
            if o.strict_quotes {
                let error = error(Problem::TrailingAfterQuote, line + lines, i + 1);
                return Event::Invalid { error, at: i + 1 };
            }
            // Lenient trailing text makes the whole field plain, quotes included.
            if limit - st.spent < 2 {
                return large(i + 1);
            }
            st.spent += 2;
            st.phase = Phase::Plain;
            quoting = Quoting::Plain;
        }
    }
    if st.phase == Phase::Plain {
        let remaining = limit - st.spent;
        let (stop, bare) = plain_run(data, i, remaining, o);
        if bare < stop {
            let error = error(Problem::BareQuote, line, bare + 1);
            return Event::Invalid {
                error,
                at: bare + 1,
            };
        }
        if stop - i > remaining {
            return large(i + remaining + 1);
        }
        st.spent += stop - i;
        i = stop;
        if i == len && !eof {
            return Event::More;
        }
    }
    st.fields += 1;
    st.phase = Phase::Separator;
    Event::Field {
        start,
        end: i,
        quoting,
        lines,
    }
}

/// Continues a record that was split between chunks. Returns the end of the
/// shortest prefix that completes it, or `None` to ask for more. It calls no
/// sink and never rescans an earlier chunk.
pub(crate) fn probe_record(
    data: &[u8],
    from: usize,
    o: &Options,
    st: &mut RecordState,
) -> Option<usize> {
    let mut at = from;
    loop {
        match record_event(data, at, 0, o, false, st) {
            Event::More => return None,
            Event::Invalid { at, .. } => return Some(at),
            Event::Field { end, .. } => at = end,
            Event::End { next, .. } => return Some(next),
        }
    }
}

/// Parses the rest of one record from `at`, where `fields` precede it.
#[cold]
pub(crate) fn finish_row<S: FieldSink>(
    data: &[u8],
    mut at: usize,
    fields: usize,
    mut line: usize,
    o: &Options,
    sink: &mut S,
    un: &mut Unescape,
) -> Result<Row> {
    let mut st = RecordState::new(fields);
    loop {
        match record_event(data, at, line, o, true, &mut st) {
            Event::More => {
                return Err(Error {
                    problem: Problem::UnclosedQuote,
                    line,
                    offset: at + 1,
                });
            }
            Event::Invalid { error, .. } => return Err(error),
            Event::Field {
                start,
                end,
                quoting,
                lines,
            } => {
                if quoting == Quoting::Plain {
                    emit_raw(sink, data, o, start, end, quoting);
                } else {
                    emit_quoted(sink, data, o, start + 1, end - 1, quoting, un);
                }
                line += lines;
                at = end;
            }
            Event::End { next, lines } => {
                return Ok(Row {
                    next,
                    fields: st.fields,
                    line: line + lines,
                });
            }
        }
    }
}
