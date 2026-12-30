//! `pkg/csv/grammar.blood`.
use crate::*;

#[cold]
pub(crate) fn count_newlines(data: &[u8], from: u64, to: u64) -> u64 {
let mut n: u64 = 0;
let mut i = from;
while i < to {
let ch = data[i as usize];
if ch == b'\n' || (ch == b'\r' && (i.wrapping_add(1) >= to || data[i.wrapping_add(1) as usize] != b'\n')) {
n = n.wrapping_add(1);
}
i = i.wrapping_add(1);
}
n
}

pub(crate) fn line_of(data: &[u8], from: u64, to: u64, base: u64) -> u64 {
base + count_newlines(data, from, to)
}

/// `o` with line tracking forced on. Exact-error scans then report absolute 1-based lines and
/// byte offsets straight from `scan_row`, so no caller shifts (and double-shifts) them again.
#[inline(always)]
pub(crate) fn exact_line_opts(o: Options) -> Options {
Options { delimiter: o.delimiter, quote: o.quote, strict_quotes: o.strict_quotes, max_field_bytes: o.max_field_bytes, max_fields_per_row: o.max_fields_per_row, track_lines: true }
}

/// Absolute 1-based line at byte `at`, whether or not the caller asked for line tracking.
pub(crate) fn line_at(data: &[u8], start_at: u64, start_line: u64, at: u64) -> u64 {
if start_at == at {
start_line
} else {
line_of(data, start_at, at, start_line)
}
}

pub(crate) fn shift_err_line(e: Error, delta: u64) -> Error {
if delta == 0 {
return e;
}
match e {
Error::UnclosedQuote { line, offset } => Error::UnclosedQuote { line: line + delta, offset },
Error::BareQuote { line, offset } => Error::BareQuote { line: line + delta, offset },
Error::TrailingAfterQuote { line, offset } => Error::TrailingAfterQuote { line: line + delta, offset },
Error::FieldTooLarge { line, offset } => Error::FieldTooLarge { line: line + delta, offset },
Error::TooManyFields { line, offset } => Error::TooManyFields { line: line + delta, offset },
}
}

impl Error {
/// Translate a relative parse error to the input's 1-based byte coordinates.
pub fn shifted(self, delta: u64) -> Error {
if delta == 0 {
return self;
}
match self {
Error::UnclosedQuote { line, offset } => Error::UnclosedQuote { line, offset: offset + delta },
Error::BareQuote { line, offset } => Error::BareQuote { line, offset: offset + delta },
Error::TrailingAfterQuote { line, offset } => Error::TrailingAfterQuote { line, offset: offset + delta },
Error::FieldTooLarge { line, offset } => Error::FieldTooLarge { line, offset: offset + delta },
Error::TooManyFields { line, offset } => Error::TooManyFields { line, offset: offset + delta },
}
}
}

#[inline(always)]
pub(crate) fn skip_cr(data: &[u8], at: u64) -> u64 {
if at.wrapping_add(1) < data.len() as u64 && data[at.wrapping_add(1) as usize] == b'\n' {
at.wrapping_add(2)
} else {
at.wrapping_add(1)
}
}

#[inline(always)]
pub(crate) fn can_probe(o: Options) -> bool {
let d = o.delimiter;
let q = o.quote;
d != q && d != b'\n' && d != b'\r' && q != b'\n' && q != b'\r' && o.max_fields_per_row > 0
}

#[inline(always)]
pub(crate) fn is_bad_opts(data_len: u64, o: Options) -> bool {
!can_probe(o) || o.max_field_bytes < 64 || o.max_fields_per_row < 65 || data_len < 64
}

#[inline(always)]
pub(crate) fn row_is_complete(data: &[u8], next: u64, o: Options, eof: bool) -> bool {
if eof {
return true;
}
if next < data.len() as u64 {
return true;
}
next == data.len() as u64 && !data.is_empty() && data[data.len() - 1] == b'\n' && o.delimiter != b'\n' && o.quote != b'\n'
}

/// One plain (unquoted) field's run from `from`, which may still spend `remaining` bytes of
/// `max_field_bytes`: the byte that ends the field, and, under `strict_quotes`, the first bare
/// quote before it (`end` itself when there is none). The plain-field rule, its cap and its
/// strict check live here once for the cold row walker and the streaming probe.
#[inline(always)]
pub(crate) fn plain_run(data: &[u8], from: u64, remaining: u64, o: Options) -> (u64, u64) {
let lim = data.len() as u64;
let cap_end = if lim > from && lim.wrapping_sub(from) > remaining {
from.wrapping_add(remaining).wrapping_add(1)
} else {
lim
};
let d = o.delimiter;
let mut end = from;
let fast_lim = if cap_end > from && cap_end.wrapping_sub(from) > 16 {
from.wrapping_add(16)
} else {
cap_end
};
while end < fast_lim {
let b = data[end as usize];
if b == d || b == b'\n' || b == b'\r' {
break;
}
end = end.wrapping_add(1);
}
if end == fast_lim && end < cap_end {
end = rt::bytes::find_byte3(data, end, cap_end, d, b'\n', b'\r');
}
let quote = if o.strict_quotes {
let quote_end = if end.wrapping_sub(from) > remaining {
from.wrapping_add(remaining)
} else {
end
};
let found = rt::bytes::find_byte(data, from, quote_end, o.quote);
if found < quote_end {
found
} else {
end
}
} else {
end
};
(end, quote)
}

/// Exact LF / bare-CR / CRLF line count inside `mask` of a 64-byte window (2x `u8x32`) via popcount.
#[inline(always)]
pub(crate) fn block_breaks_32(v0: U8x32, v1: U8x32, mask: u64, data: &[u8], base: u64) -> u64 {
let lf = v0.eq(U8x32::splat(b'\n')).bitmask() as u64 | ((v1.eq(U8x32::splat(b'\n')).bitmask() as u64) << 32);
let cr = v0.eq(U8x32::splat(b'\r')).bitmask() as u64 | ((v1.eq(U8x32::splat(b'\r')).bitmask() as u64) << 32);
let crm = cr & mask;
let lf_next = if (crm >> 63) != 0 && base < data.len() as u64 && (data.len() as u64).wrapping_sub(base) > 64 && data[base.wrapping_add(64) as usize] == b'\n' {
1u64 << 63
} else {
0
};
((lf & mask) | (crm & !((lf >> 1) | lf_next))).count_ones() as u64
}

/// The record grammar consumes one field at a time. Only a chunk boundary
/// suspends it: no span or borrowed slice survives a feed or compaction.
#[derive(Clone, Copy, Debug)]
pub(crate) enum RecordPhase {
Start,
Plain,
Quoted,
AfterQuote,
Separator,
AfterCr,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RecordState {
pub(crate) phase: RecordPhase,
pub(crate) spent: u64,
pub(crate) fields: u64,
}

#[inline(always)]
pub(crate) fn record_start(fields: u64) -> RecordState {
RecordState { phase: RecordPhase::Start, spent: 0, fields }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RecordEvent {
More,
Invalid { error: Error, at: u64 },
Field { start: u64, end: u64, quoting: Quoting, lines: u64 },
End { next: u64, lines: u64 },
}

pub(crate) fn quoted_run_64(data: &[u8], from: u64, remaining: u64, quote: u8) -> (u64, Quoting, u64, bool) {
let lim64 = (data.len() as u64).wrapping_sub(64);
let mut at = from;
let mut lines: u64 = 0;
let mut kind = Quoting::Quoted;
while at <= lim64 && at.wrapping_sub(from) <= remaining {
let w = &data[at as usize..at.wrapping_add(64) as usize];
let w0_: &[_; 64] = rt::window(w, 0);
let v0 = U8x32::load(w0_, 0);
let v1 = U8x32::load(w0_, 32);
let m0 = (v0.eq(U8x32::splat(quote)) | v0.eq(U8x32::splat(b'\n')) | v0.eq(U8x32::splat(b'\r'))).bitmask();
let m1 = (v1.eq(U8x32::splat(quote)) | v1.eq(U8x32::splat(b'\n')) | v1.eq(U8x32::splat(b'\r'))).bitmask();
if (m0 | m1) == 0 {
at = at.wrapping_add(64);
continue;
}
let q = v0.eq(U8x32::splat(quote)).bitmask() as u64 | ((v1.eq(U8x32::splat(quote)).bitmask() as u64) << 32);
let parity = prefix_xor_carry(q, 0);
let past = parity & !q;
let n = if past != 0 {
(past.trailing_zeros() as u64).wrapping_sub(1)
} else {
64u64.wrapping_sub((parity >> 63))
};
let inside = rt::u64_::mask_below(n);
if (q & inside) != 0 {
kind = Quoting::Escaped;
}
lines = lines.wrapping_add(block_breaks_32(v0, v1, inside, data, at));
at = at.wrapping_add(n);
if past != 0 {
return (at, kind, lines, true);
}
}
(at, kind, lines, false)
}

/// Find the first unmatched quote. An odd quote at lane 63 belongs to
/// the next run until its following byte decides whether it is doubled.
/// The closing quote itself never spends a byte of the field allowance.
#[inline(always)]
pub(crate) fn quoted_run(data: &[u8], from: u64, remaining: u64, quote: u8) -> (u64, Quoting, u64) {
let len = data.len() as u64;
if from >= len {
return (from, Quoting::Quoted, 0);
}
let mut at = from;
let mut lines: u64 = 0;
let mut kind = Quoting::Quoted;
if len.wrapping_sub(at) >= 64 {
let (na, nk, nl, closed) = quoted_run_64(data, at, remaining, quote);
if closed || na.wrapping_sub(from) > remaining || na >= len {
return (na, nk, nl);
}
at = na;
kind = nk;
lines = nl;
}
if len.wrapping_sub(at) >= 16 {
let lim16 = len.wrapping_sub(16);
while at <= lim16 {
let v16 = U8x16::load(data, at as usize);
if (v16.eq(U8x16::splat(quote)) | v16.eq(U8x16::splat(b'\n')) | v16.eq(U8x16::splat(b'\r'))).any() {
break;
}
at = at.wrapping_add(16);
}
}
while at < len {
let ch = data[at as usize];
if ch == quote {
if at.wrapping_add(1) < len && data[at.wrapping_add(1) as usize] == quote {
kind = Quoting::Escaped;
at = at.wrapping_add(2);
} else {
return (at, kind, lines);
}
} else {
if ch == b'\n' || (ch == b'\r' && (at.wrapping_add(1) >= len || data[at.wrapping_add(1) as usize] != b'\n')) {
lines = lines.wrapping_add(1);
}
at = at.wrapping_add(1);
}
}
(at, kind, lines)
}

/// In a probe, "at" is the shortest prefix that proves a boundary or
/// error. The contiguous replay supplies exact spans and error locations.
pub(crate) fn record_event(data: &[u8], from: u64, line: u64, o: Options, eof: bool, st: &mut RecordState) -> RecordEvent {
let mut i = from;
let limit = o.max_field_bytes;
let mut kind = Quoting::Plain;
let mut lines: u64 = 0;
if matches!(st.phase, RecordPhase::AfterCr) {
if i == data.len() as u64 {
return RecordEvent::More;
}
return RecordEvent::End { next: i.wrapping_add(1), lines: 1 };
}
if matches!(st.phase, RecordPhase::Separator) {
if i == data.len() as u64 {
return RecordEvent::End { next: i, lines: 0 };
}
if data[i as usize] == o.delimiter {
i = i.wrapping_add(1);
st.phase = RecordPhase::Start;
st.spent = 0;
}
}
if matches!(st.phase, RecordPhase::Start) && i < data.len() as u64 && st.fields == 0 {
let b = data[i as usize];
if (b == b'\n' || b == b'\r') && b != o.delimiter && b != o.quote {
st.phase = RecordPhase::Separator;
}
}
if matches!(st.phase, RecordPhase::Separator) {
if data[i as usize] == b'\r' {
if !eof {
if i.wrapping_add(1) == data.len() as u64 {
st.phase = RecordPhase::AfterCr;
return RecordEvent::More;
}
// Include one lookahead byte. Replay leaves it for the next record on bare CR.
return RecordEvent::End { next: i.wrapping_add(2), lines: 1 };
}
return RecordEvent::End { next: skip_cr(data, i), lines: 1 };
}
return RecordEvent::End { next: i.wrapping_add(1), lines: 1 };
}
let start = i;
if st.fields >= o.max_fields_per_row {
return RecordEvent::Invalid { error: Error::TooManyFields { line, offset: i.wrapping_add(1) }, at: i };
}
if matches!(st.phase, RecordPhase::Start) {
if i == data.len() as u64 && !eof {
return RecordEvent::More;
}
if i < data.len() as u64 && data[i as usize] == o.quote {
st.phase = RecordPhase::Quoted;
i = i.wrapping_add(1);
} else {
st.phase = RecordPhase::Plain;
}
}
let large = Error::FieldTooLarge { line, offset: start.wrapping_add(1) };
if matches!(st.phase, RecordPhase::AfterQuote) {
if i == data.len() as u64 {
return RecordEvent::More;
}
if data[i as usize] == o.quote {
if limit.wrapping_sub(st.spent) < 2 {
return RecordEvent::Invalid { error: large, at: i.wrapping_add(1) };
}
st.spent = st.spent.wrapping_add(2);
st.phase = RecordPhase::Quoted;
i = i.wrapping_add(1);
}
}
if matches!(st.phase, RecordPhase::Quoted) {
let remaining = limit.wrapping_sub(st.spent);
let (close, quoting, extra) = quoted_run(data, i, remaining, o.quote);
if close.wrapping_sub(i) > remaining {
// A quote at the limit is legal until its mate proves it is payload.
let over = i.wrapping_add(remaining);
let cut = if data[over as usize] == o.quote && over.wrapping_add(1) < data.len() as u64 {
over.wrapping_add(2)
} else {
over.wrapping_add(1)
};
return RecordEvent::Invalid { error: large, at: cut };
}
st.spent = st.spent.wrapping_add(close.wrapping_sub(i));
if close == data.len() as u64 {
if !eof {
return RecordEvent::More;
}
return RecordEvent::Invalid { error: Error::UnclosedQuote { line, offset: start.wrapping_add(1) }, at: close };
}
kind = quoting;
lines = extra;
i = close.wrapping_add(1);
st.phase = RecordPhase::AfterQuote;
if i == data.len() as u64 && !eof {
return RecordEvent::More;
}
}
if matches!(st.phase, RecordPhase::AfterQuote) && i < data.len() as u64 {
let b = data[i as usize];
if b != o.delimiter && b != b'\n' && b != b'\r' {
if o.strict_quotes {
return RecordEvent::Invalid { error: Error::TrailingAfterQuote { line: line.wrapping_add(lines), offset: i.wrapping_add(1) }, at: i.wrapping_add(1) };
}
// Lenient trailing text turns the entire field, outer quotes included, into plain bytes.
if limit.wrapping_sub(st.spent) < 2 {
return RecordEvent::Invalid { error: large, at: i.wrapping_add(1) };
}
st.spent = st.spent.wrapping_add(2);
st.phase = RecordPhase::Plain;
kind = Quoting::Plain;
}
}
if matches!(st.phase, RecordPhase::Plain) {
let remaining = limit.wrapping_sub(st.spent);
let (stop, bare) = plain_run(data, i, remaining, o);
if bare < stop {
return RecordEvent::Invalid { error: Error::BareQuote { line, offset: bare.wrapping_add(1) }, at: bare.wrapping_add(1) };
}
if stop.wrapping_sub(i) > remaining {
return RecordEvent::Invalid { error: large, at: i.wrapping_add(remaining).wrapping_add(1) };
}
st.spent = st.spent.wrapping_add(stop.wrapping_sub(i));
i = stop;
if i == data.len() as u64 && !eof {
return RecordEvent::More;
}
}
st.fields = st.fields.wrapping_add(1);
st.phase = RecordPhase::Separator;
RecordEvent::Field { start, end: i, quoting: kind, lines }
}

/// The same events drive the incremental probe and the exact tail of the
/// SIMD scan. The probe never invokes a sink or rescans a previous chunk.
pub(crate) fn probe_record(data: &[u8], from: u64, o: Options, st: &mut RecordState) -> Option<u64> {
let mut at = from;
loop {
match record_event(data, at, 0, o, false, st) {
RecordEvent::More => return None,
RecordEvent::Invalid { at: cut, .. } => return Some(cut),
RecordEvent::Field { end, .. } => { at = end; },
RecordEvent::End { next, .. } => return Some(next),
}
}
}

#[cold]
pub(crate) fn finish_one_cold_row<S: FieldSink>(data: &[u8], p: u64, fields: u64, line: u64, o: Options, sink: &mut S, unesc: Unescape, scratch: &mut [u8], overflow: &mut Vec<u8>) -> Result<Row, Error> {
let mut st = record_start(fields);
let mut at = p;
let mut current = line;
loop {
match record_event(data, at, current, o, true, &mut st) {
RecordEvent::More => return Err(Error::UnclosedQuote { line: current, offset: at + 1 }),
RecordEvent::Invalid { error, .. } => return Err(error),
RecordEvent::Field { start, end, quoting, lines } => {
if matches!(quoting, Quoting::Plain) {
emit_raw(sink, data, o, start, end, Quoting::Plain);
} else {
emit_quoted(sink, data, o, start + 1, end - 1, quoting, unesc, scratch, overflow);
}
current += lines;
at = end;
},
RecordEvent::End { next, lines } => return Ok(Row { next, fields: st.fields, line: current + lines }),
}
}
}
