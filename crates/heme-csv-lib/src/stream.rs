//! `pkg/csv/stream.blood`.
use crate::*;

/// Result of pulling one record from [[StreamReader.next_row]] or [[StreamReader.scan_row]].
/// `Row` delivers a complete record whose spans index [[StreamReader.buffer]] until the next
/// [[StreamReader.feed]]; `NeedMore` asks for more bytes via [[StreamReader.feed]] or
/// [[StreamReader.finish]]; `Eof` marks clean end of stream after [[StreamReader.finish]].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamStep {
Row(Row),
NeedMore,
Eof,
}
rt::shown_piece!(StreamStep);
impl std::fmt::Display for StreamStep {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
StreamStep::Row(v0) => write!(f, "StreamStep.Row {{ row: {} }}", v0),
StreamStep::NeedMore => f.write_str("StreamStep.NeedMore"),
StreamStep::Eof => f.write_str("StreamStep.Eof"),
}
}
}

/// Bounded-memory streaming CSV/TSV parser over arbitrary chunk boundaries.
/// Reuses the unified 64-byte SIMD structural scanner across chunks, retaining only the
/// incomplete trailing record (plus an amortized consumed prefix below `max(4 KiB, unread)`
/// across [[StreamReader.feed]] calls, or zero consumed prefix across [[StreamReader.feed_sink]]).
#[derive(Clone, Debug)]
pub struct StreamReader {
pub(crate) opts: Options,
pub(crate) buf: std::rc::Rc<Vec<u8>>,
pub(crate) cur: Cursor,
pub(crate) base_offset: u64,
pub(crate) eof: bool,
pub(crate) in_comment: bool,
pub(crate) probe_active: bool,
pub(crate) plain_dirty: bool,
pub(crate) probe_at: u64,
pub(crate) plain_checked: u64,
pub(crate) probe: RecordState,
pub(crate) state: StreamState,
pub(crate) ubuf: UnescBuf,
}

impl StreamReader {
/// Create a new streaming CSV/TSV reader with default buffer sizing.
pub fn new(opts: Options) -> StreamReader {
StreamReader::with_capacity(opts, 4096)
}
}

impl StreamReader {
/// Create a new streaming CSV/TSV reader with pre-reserved internal carry buffer capacity.
pub fn with_capacity(opts: Options, cap: u64) -> StreamReader {
StreamReader { opts, buf: std::rc::Rc::new(Vec::with_capacity(cap as usize)), cur: Cursor::new(0, 1), base_offset: 0, eof: false, in_comment: false, probe_active: false, plain_dirty: false, probe_at: 0, plain_checked: 0, probe: record_start(0), state: stream_state_new(), ubuf: unesc_buf_new() }
}
}

impl StreamReader {
/// Currently buffered bytes; `FieldSpan`s from [[StreamReader.next_row]] index this slice until
/// the next [[StreamReader.feed]] or [[StreamReader.drain_sink]] call.
#[inline]
pub fn buffer(&self) -> &[u8] {
&*self.buf
}
}

impl StreamReader {
/// 1-based line number of the next record to be parsed.
#[inline]
pub fn line(&self) -> u64 {
self.cur.line
}
}

impl StreamReader {
/// Total stream bytes consumed across completed records so far.
#[inline]
pub fn consumed_bytes(&self) -> u64 {
self.base_offset + self.cur.at
}
}

impl StreamReader {
/// Unconsumed bytes currently held in the internal carry buffer.
#[inline]
pub fn buffered_bytes(&self) -> u64 {
let n = self.buf.len() as u64;
if self.cur.at < n {
n - self.cur.at
} else {
0
}
}
}

impl StreamReader {
/// Whether [[StreamReader.finish]] / [[StreamReader.finish_sink]] has been called.
#[inline]
pub fn is_finished(&self) -> bool {
self.eof
}
}

#[cold]
pub(crate) fn compact_reader_slow(r: &mut StreamReader, at: u64) {
rt::own_mut(&mut r.buf).drain(..at as usize);
r.base_offset += at;
if r.probe_active {
r.probe_at = if r.probe_at > at {
r.probe_at - at
} else {
0
};
}
r.plain_checked = if r.plain_checked > at {
r.plain_checked - at
} else {
0
};
if r.plain_checked == 0 {
r.plain_dirty = false;
}
{ let line = r.cur.line; reset_cursor(&mut r.cur, 0, line) }
}

pub(crate) const STREAM_COMPACT_MIN: u64 = 4096;

#[inline(always)]
pub(crate) fn compact_reader(r: &mut StreamReader) {
let at = r.cur.at;
if at != 0 {
compact_reader_slow(r, at);
}
}

#[inline(always)]
pub(crate) fn compact_reader_amortized(r: &mut StreamReader, appending: bool) {
let at = r.cur.at;
if at == 0 {
return;
}
let n = r.buf.len() as u64;
if at >= n || (at >= STREAM_COMPACT_MIN && at >= n - at) {
compact_reader_slow(r, at);
} else if appending {
// Invalidate any cached 64-byte SIMD mask that may have spanned the prior buffer end.
{ let line = r.cur.line; reset_cursor(&mut r.cur, at, line) };
}
}

impl StreamReader {
/// Append `chunk` into the reader's buffer, compacting already-consumed bytes once fully consumed
/// (`at >= n`) or once at least half the buffer (and at least 4 KiB) has been consumed so
/// compaction across interleaved `feed`/`next_row` calls stays amortized `O(n)` while leaving the
/// retained consumed prefix at the start of [[StreamReader.buffer]] below `max(4 KiB, unread)` at
/// each `feed`. Any `Row` spans taken from [[StreamReader.buffer]] before this call are invalidated.
pub fn feed(&mut self, chunk: &[u8]) {
compact_reader_amortized(self, !chunk.is_empty());
if !chunk.is_empty() {
rt::own_mut(&mut self.buf).extend_from_slice(chunk);
}
}
}

impl StreamReader {
/// Mark end-of-stream so any trailing record without a final newline is finalized.
pub fn finish(&mut self) {
self.eof = true;
self.probe_active = false;
self.plain_checked = 0;
self.plain_dirty = false;
}
}

pub(crate) fn seed_probe(r: &mut StreamReader, data: &[u8], from: u64) {
if !can_probe(r.opts) {
r.probe_active = false;
return;
}
r.probe = record_start(0);
r.probe_active = matches!({ let o = r.opts; probe_record(data, from, o, &mut r.probe) }, None);
r.probe_at = data.len() as u64;
}

#[inline]
pub(crate) fn pull_row<B: FieldSink>(r: &mut StreamReader, buf: &mut B) -> Result<StreamStep, Error> {
let held_1 = std::rc::Rc::clone(&r.buf);
let data = &held_1[..];
let prev_at = r.cur.at;
let prev_line = r.cur.line;
if prev_at >= data.len() as u64 {
return Ok(if r.eof {
StreamStep::Eof
} else {
StreamStep::NeedMore
});
}
if !r.eof && r.probe_active {
if matches!({ let from = r.probe_at; let o = r.opts; probe_record(data, from, o, &mut r.probe) }, None) {
r.probe_at = data.len() as u64;
return Ok(StreamStep::NeedMore);
}
r.probe_active = false;
}
let row_opts = exact_line_opts(r.opts);
let stepped: Option<Row> = match r.cur.scan_row(data, row_opts, buf) { Ok(v) => v, Err(Error::UnclosedQuote { line, offset }) => {
if !r.eof {
reset_cursor(&mut r.cur, prev_at, prev_line);
seed_probe(r, data, prev_at);
return Ok(StreamStep::NeedMore);
}
return Err(Error::UnclosedQuote { line, offset: offset + r.base_offset });
}, Err(e) => {
reset_cursor(&mut r.cur, prev_at, prev_line);
return Err(Error::shifted(e, r.base_offset));
}, };
match stepped {
None => if r.eof {
Ok(StreamStep::Eof)
} else {
Ok(StreamStep::NeedMore)
},
Some(row) => {
if !row_is_complete(data, row.next, r.opts, r.eof) {
reset_cursor(&mut r.cur, prev_at, prev_line);
seed_probe(r, data, prev_at);
return Ok(StreamStep::NeedMore);
}
Ok(StreamStep::Row(row))
},
}
}

impl StreamReader {
/// Pull the next complete record into `spans` (cleared first), reusing the cached 64-byte SIMD
/// structural block across rows in [[StreamReader.buffer]].
pub fn next_row(&mut self, spans: &mut Vec<FieldSpan>) -> Result<StreamStep, Error> {
spans.clear();
let step = match pull_row(self, spans) { Ok(v) => v, Err(e) => {
spans.clear();
return Err(e);
}, };
if !matches!(step, StreamStep::Row(..)) {
spans.clear();
}
Ok(step)
}
}

impl StreamReader {
/// At a record boundary, skip physical lines starting with marker, treating quotes inside
/// comments as ordinary bytes. Call before each pull. False means feed more or finish:
/// even an unterminated comment retains at most a trailing CR for CRLF lookahead.
pub fn skip_comments(&mut self, marker: u8) -> bool {
let data = &self.buf[..];
while self.cur.at < data.len() as u64 {
let at = self.cur.at;
if !self.in_comment && data[at as usize] != marker {
return true;
}
let stop = rt::bytes::find_byte2(data, at, data.len() as u64, b'\r', b'\n');
if stop == data.len() as u64 || (data[stop as usize] == b'\r' && stop + 1 == data.len() as u64 && !self.eof) {
{ let line = self.cur.line; reset_cursor(&mut self.cur, stop, line) };
self.in_comment = !self.eof;
self.plain_checked = 0;
self.plain_dirty = false;
return self.eof;
}
let next = if data[stop as usize] == b'\r' {
skip_cr(data, stop)
} else {
stop + 1
};
{ let line = self.cur.line + 1; reset_cursor(&mut self.cur, next, line) };
self.in_comment = false;
self.plain_checked = 0;
self.plain_dirty = false;
}
self.eof
}
}

impl StreamReader {
/// Pull the next complete record into `sink` with zero premature `on_field` callbacks on
/// incomplete trailing rows.
pub fn scan_row<S: FieldSink>(&mut self, sink: &mut S) -> Result<StreamStep, Error> {
let unesc = unescape_mode(sink);
if !self.probe_active {
if let Some(row) = { let o = self.opts; cursor_try_plain_row(&mut self.cur, &*self.buf, o, true, sink) } {
return Ok(StreamStep::Row(row));
}
}
let mut pending = stream_state_new();
let step = pull_row(self, &mut pending)?;
match step {
StreamStep::Row(row) => {
if matches!(unesc, Unescape::Decode) && !pending.all_plain && (self.ubuf.scratch.len() as u64) < SCRATCH_INIT {
grow_scratch(&mut self.ubuf.scratch, SCRATCH_INIT);
}
let data = &self.buf[..];
let sc = &mut self.ubuf.scratch[..];
{ let o = self.opts; flush_buf(&mut pending, sink, data, o, unesc, sc, &mut self.ubuf.overflow) };
FieldSink::on_row(sink, row);
Ok(StreamStep::Row(row))
},
other => Ok(other),
}
}
}

impl StreamReader {
/// Drain every complete record currently buffered in `r` into `sink` using the unified linear
/// 64-byte SIMD scanner, compacting consumed bytes.
pub fn drain_sink<S: FieldSink>(&mut self, sink: &mut S) -> Result<ScanStats, Error> {
{ let unesc = unescape_mode(sink); drain_sink_with(self, sink, unesc) }
}
}

pub(crate) fn drain_sink_with<S: FieldSink>(r: &mut StreamReader, sink: &mut S, unesc: Unescape) -> Result<ScanStats, Error> {
compact_reader(r);
if r.buf.is_empty() {
return Ok(ScanStats { rows: 0, fields: 0, line: r.cur.line });
}
let res = { let line = r.cur.line; let base_offset = r.base_offset; let o = r.opts; let eof = r.eof; scan_stream(&*r.buf, sink, line, base_offset, o, unesc, &mut r.ubuf, &mut r.state, eof) }?;
if res.consumed > 0 {
rt::own_mut(&mut r.buf).drain(..res.consumed as usize);
r.base_offset += res.consumed;
reset_cursor(&mut r.cur, 0, res.line);
r.probe_active = false;
r.plain_checked = 0;
r.plain_dirty = false;
}
Ok(ScanStats { rows: res.rows, fields: res.fields, line: r.cur.line })
}

impl StreamReader {
/// Stream `chunk` directly into `sink` via the unified linear 64-byte SIMD scanner with zero-copy
/// on full chunks (carrying only the incomplete trailing record across boundaries).
#[inline]
pub fn feed_sink<S: FieldSink>(&mut self, chunk: &[u8], sink: &mut S) -> Result<ScanStats, Error> {
feed_chunk(self, chunk, sink, Delivery::Fields)
}
}

impl StreamReader {
/// Count complete records, using the block counter on fresh input and the same incremental
/// probe as feed_sink for straddling rows. Finish with finish_count to include the final row.
pub fn feed_count(&mut self, chunk: &[u8]) -> Result<u64, Error> {
let mut skip = NoopSink {  };
Ok(feed_chunk(self, chunk, &mut skip, Delivery::Count)?.rows)
}
}

impl StreamReader {
pub fn finish_count(&mut self) -> Result<u64, Error> {
let mut skip = NoopSink {  };
Ok(self.finish_sink(&mut skip)?.rows)
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Delivery {
Fields,
Count,
}

#[inline(always)]
pub(crate) fn feed_chunk<S: FieldSink>(r: &mut StreamReader, chunk: &[u8], sink: &mut S, delivery: Delivery) -> Result<ScanStats, Error> {
let unesc = unescape_mode(sink);
let mut from: u64 = 0;
let head = feed_carry(r, chunk, sink, delivery, unesc, &mut from)?;
if from == chunk.len() as u64 {
return Ok(head);
}
feed_direct(r, &chunk[from as usize..chunk.len()], sink, delivery, unesc, head)
}

/// Finish only the pending row. On return `direct` points to the first
/// record we can borrow from this chunk, or its end when all bytes were used.
#[inline]
pub(crate) fn feed_carry<S: FieldSink>(r: &mut StreamReader, chunk: &[u8], sink: &mut S, delivery: Delivery, unesc: Unescape, direct: &mut u64) -> Result<ScanStats, Error> {
*direct = chunk.len() as u64;
if chunk.is_empty() {
return drain_sink_with(r, sink, unesc);
}
compact_reader(r);
let mut total_rows: u64 = 0;
let mut total_fields: u64 = 0;
let mut chunk_off: u64 = 0;
// Pathological options (delimiter/quote is newline): fall back to buffered drain.
if !can_probe(r.opts) {
rt::own_mut(&mut r.buf).extend_from_slice(chunk);
return drain_sink_with(r, sink, unesc);
}
// If a previous chunk left an incomplete row in `r.buf`, complete ONLY that straddling row
// by copying just its finishing bytes from `chunk`, then scan the rest of `chunk` zero-copy.
if !r.buf.is_empty() {
if !r.in_comment && !r.eof && !r.plain_dirty && !r.probe_active {
let blen = r.buf.len() as u64;
if blen <= r.opts.max_field_bytes && blen < r.opts.max_fields_per_row {
let qch = r.opts.quote;
if r.plain_checked < blen {
let bv = &r.buf[..];
let checked = rt::bytes::find_byte3(bv, r.plain_checked, blen, b'\n', qch, b'\r');
r.plain_checked = checked;
if checked < blen {
r.plain_dirty = true;
}
}
if !r.plain_dirty {
let stop = rt::bytes::find_byte3(chunk, 0, chunk.len() as u64, b'\n', qch, b'\r');
if stop == chunk.len() as u64 {
let next_len = blen + chunk.len() as u64;
if next_len <= r.opts.max_field_bytes && next_len < r.opts.max_fields_per_row {
rt::own_mut(&mut r.buf).extend_from_slice(chunk);
r.plain_checked = next_len;
return Ok(ScanStats { rows: 0, fields: 0, line: r.cur.line });
}
r.plain_dirty = true;
} else if chunk[stop as usize] == b'\n' {
let row_len = blen + stop;
if row_len <= r.opts.max_field_bytes && row_len < r.opts.max_fields_per_row {
let adv = stop + 1;
let fields = if matches!(delivery, Delivery::Fields) {
rt::own_mut(&mut r.buf).extend_from_slice(&chunk[..adv as usize]);
scan_plain(&*r.buf, r.opts, r.cur.line, sink, &EagerLinePolicy {  }, &NoCr {  }).fields
} else {
0
};
r.base_offset += blen + adv;
{ let line = r.cur.line + 1; reset_cursor(&mut r.cur, 0, line) };
r.plain_checked = 0;
rt::own_mut(&mut r.buf).clear();
*direct = adv;
return Ok(ScanStats { rows: 1, fields, line: r.cur.line });
}
r.plain_dirty = true;
} else {
r.plain_dirty = true;
}
}
}
}
// A pull may have left several complete rows, or appended bytes
// since the probe last ran. Drain those before probing fresh input.
if !r.probe_active || r.probe_at != r.buf.len() as u64 {
{ let held_1 = std::rc::Rc::clone(&r.buf); seed_probe(r, &*held_1, 0) };
if !r.probe_active {
let d = drain_sink_with(r, sink, unesc)?;
total_rows += d.rows;
total_fields += d.fields;
if !r.buf.is_empty() {
{ let held_2 = std::rc::Rc::clone(&r.buf); seed_probe(r, &*held_2, 0) };
}
}
}
if !r.buf.is_empty() {
let Some(take_end) = ({ let o = r.opts; probe_record(chunk, 0, o, &mut r.probe) }) else {
rt::own_mut(&mut r.buf).extend_from_slice(chunk);
r.probe_at = r.buf.len() as u64;
return Ok(ScanStats { rows: total_rows, fields: total_fields, line: r.cur.line });
};
r.probe_active = false;
let carry_len = r.buf.len() as u64;
rt::own_mut(&mut r.buf).extend_from_slice(&chunk[..take_end as usize]);
stream_state_clear(&mut r.state);
if matches!(unesc, Unescape::Decode) && (r.ubuf.scratch.len() as u64) < SCRATCH_INIT {
grow_scratch(&mut r.ubuf.scratch, SCRATCH_INIT);
}
let mut got: Option<Row> = None;
{
let data = &r.buf[..];
let sc = &mut r.ubuf.scratch[..];
got = { let line = r.cur.line; let plan = &scan_plan(r.cur.line, r.base_offset); let o = r.opts; finish_cold_step(data, 0, 0, 0, line, true, plan, o, unesc, &mut r.state, sink, sc, &mut r.ubuf.overflow) }?;
}
match got {
Some(row) => {
total_rows += 1;
total_fields += row.fields;
r.base_offset += row.next;
reset_cursor(&mut r.cur, 0, row.line);
r.plain_checked = 0;
r.plain_dirty = false;
chunk_off = row.next - carry_len;
rt::own_mut(&mut r.buf).clear();
},
None => {
// The exact grammar still wants more bytes after the probe's boundary, so
// the rest of `chunk` belongs after this carry: buffer it and drain rather
// than dropping `chunk[take_end..]`, and leave nothing for the direct pass.
rt::own_mut(&mut r.buf).extend_from_slice(&chunk[take_end as usize..chunk.len()]);
r.plain_dirty = true;
let d = drain_sink_with(r, sink, unesc)?;
total_rows += d.rows;
total_fields += d.fields;
chunk_off = chunk.len() as u64;
},
}
}
}
if r.buf.is_empty() {
*direct = chunk_off;
}
Ok(ScanStats { rows: total_rows, fields: total_fields, line: r.cur.line })
}

/// True when `data[end..]` is known free of CR (already checked by `bounded_end` when `!has_cr`),
/// so the fast path cannot leave a complete bare-CR record buffered after the last LF.
#[inline(always)]
pub(crate) fn tail_has_no_cr(data: &[u8], end: u64, has_cr: bool) -> bool {
!has_cr || end == data.len() as u64 || rt::bytes::find_byte(data, end, data.len() as u64, b'\r') == data.len() as u64
}

pub(crate) fn feed_direct<S: FieldSink>(r: &mut StreamReader, rem: &[u8], sink: &mut S, delivery: Delivery, unesc: Unescape, head: ScanStats) -> Result<ScanStats, Error> {
let qch = r.opts.quote;
let sn = if rem.len() < 256 {
rem.len() as u64
} else {
256
};
let res = if matches!(delivery, Delivery::Count) {
let mut cut: u64 = 0;
let mut rows: u64 = 0;
if rem.len() >= 128 && can_probe(r.opts) {
let hit = rt::bytes::find_byte2(rem, 0, sn, qch, b'\r');
if hit == sn || (rem[hit as usize] == b'\r' && rt::bytes::find_byte(rem, hit, sn, qch) == sn) {
let has_cr = hit < sn;
let end = bounded_end(rem, r.opts, has_cr);
if end > 0 {
let (c, k, ok) = if has_cr {
plain_count_crlf_prefix(&rem[..end as usize], qch)
} else {
plain_count_prefix(&rem[..end as usize], qch)
};
if ok && tail_has_no_cr(rem, end, has_cr) {
let stats = { let res = PrefixResult { consumed: end, rows: k, fields: 0, line: r.cur.line + k }; finish_direct(r, rem, head, res) };
r.plain_checked = rem.len() as u64 - end;
return Ok(stats);
}
cut = c;
rows = k;
}
}
}
let prefix = count_rows_prefix(rem, cut, r.cur.line + rows, r.opts, false).map_err(|e| e.shifted(r.base_offset))?;
PrefixResult { consumed: prefix.consumed, rows: rows + prefix.rows, fields: 0, line: prefix.line }
} else {
if !rem.is_empty() && can_probe(r.opts) {
let hit = rt::bytes::find_byte2(rem, 0, sn, qch, b'\r');
if hit == sn || (rem[hit as usize] == b'\r' && rt::bytes::find_byte(rem, hit, sn, qch) == sn) {
let has_cr = hit < sn;
let end = bounded_end(rem, r.opts, has_cr);
if end > 0 && tail_has_no_cr(rem, end, has_cr) && (end <= sn || (if has_cr {
rt::bytes::find_byte(rem, sn, end, qch) == end
} else {
rt::bytes::find_byte2(rem, sn, end, qch, b'\r') == end
})) {
let st = if has_cr {
scan_plain(&rem[..end as usize], r.opts, r.cur.line, sink, &EagerLinePolicy {  }, &AnyCr {  })
} else {
scan_plain(&rem[..end as usize], r.opts, r.cur.line, sink, &EagerLinePolicy {  }, &NoCr {  })
};
let stats = finish_direct(r, rem, head, PrefixResult { consumed: end, rows: st.rows, fields: st.fields, line: st.line });
if !has_cr {
r.plain_checked = rem.len() as u64 - end;
}
return Ok(stats);
}
}
}
if rem.len() >= 256 && can_probe(r.opts) {
let safe = match 'try_2: {
Ok((match count_only(rem, 0, r.cur.line, r.opts, false, &LazyLinePolicy {  }) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }).consumed)
} { Ok(v) => v, Err(Error::UnclosedQuote { .. } | Error::BareQuote { .. } | Error::TrailingAfterQuote { .. } | Error::FieldTooLarge { .. } | Error::TooManyFields { .. }) => 0, };
if safe > 0 {
let pr = { let data = &rem[..safe as usize]; let line = r.cur.line; let base_offset = r.base_offset; let o = r.opts; scan_stream(data, sink, line, base_offset, o, unesc, &mut r.ubuf, &mut r.state, true) }?;
return Ok(finish_direct(r, rem, head, pr));
}
}
{ let line = r.cur.line; let base_offset = r.base_offset; let o = r.opts; scan_stream(rem, sink, line, base_offset, o, unesc, &mut r.ubuf, &mut r.state, false) }?
};
Ok(finish_direct(r, rem, head, res))
}

#[inline(always)]
pub(crate) fn finish_direct(r: &mut StreamReader, rem: &[u8], head: ScanStats, res: PrefixResult) -> ScanStats {
r.base_offset += res.consumed;
r.cur.line = res.line;
r.plain_checked = 0;
r.plain_dirty = false;
if res.consumed < rem.len() as u64 {
rt::own_mut(&mut r.buf).extend_from_slice(&rem[res.consumed as usize..rem.len()]);
r.probe_active = false;
}
ScanStats { rows: head.rows + res.rows, fields: head.fields + res.fields, line: res.line }
}

impl StreamReader {
/// Mark EOF and flush any remaining trailing record into `sink`.
pub fn finish_sink<S: FieldSink>(&mut self, sink: &mut S) -> Result<ScanStats, Error> {
let unesc = unescape_mode(sink);
self.eof = true;
self.probe_active = false;
self.plain_checked = 0;
self.plain_dirty = false;
drain_sink_with(self, sink, unesc)
}
}

/// A sink may specialize complete LF records containing neither quotes nor
/// CR. The input remains borrowed for the callback. `next_column` is the
/// earliest zero-based column still needed in this row; None skips the rest.
/// `on_plain_row` receives the original record including its LF.
pub trait PlainSink {
fn accepts(&self) -> bool;
fn next_column(&self) -> Option<u64>;
fn on_plain_field(&mut self, field: &[u8]);
fn on_plain_row(&mut self, raw: &[u8], row: Row);
}

/// An LF-terminated record of N bytes has at most N columns, each shorter
/// than N. This proof lets a short chunk bypass both per-field cap checks.
/// Longer input, unusual dialects and ambiguous bytes use the full parser.
#[inline]
pub(crate) fn bounded_end(data: &[u8], opts: Options, allow_cr: bool) -> u64 {
if data.is_empty() || !can_probe(opts) {
return 0;
}
let limit = if opts.max_fields_per_row < opts.max_field_bytes {
opts.max_fields_per_row
} else {
opts.max_field_bytes
};
if data.len() as u64 > limit {
// One LF per half-limit suffices: even a record spanning adjacent
// tiles is no longer than two tiles. A miss only costs a fallback.
let step = limit / 2;
if step < 64 {
return 0;
}
let mut at: u64 = 0;
while (data.len() as u64).wrapping_sub(at) >= step {
let stop = at.wrapping_add(step);
if rt::bytes::find_byte(data, at, stop, b'\n') == stop {
return 0;
}
at = stop;
}
}
if data[(data.len() as u64).wrapping_sub(1) as usize] == b'\n' {
return data.len() as u64;
}
// Don't defer strict-quote diagnostics or split CRLF in the pending suffix.
let end = last_lf(data, 0);
if end == 0 {
return 0;
}
let bad = if allow_cr {
rt::bytes::find_byte(data, end, data.len() as u64, opts.quote)
} else {
rt::bytes::find_byte2(data, end, data.len() as u64, opts.quote, b'\r')
};
if bad < data.len() as u64 {
0
} else {
end
}
}

pub(crate) fn last_lf(data: &[u8], floor: u64) -> u64 {
let mut end = data.len() as u64;
while end >= 64 && end.wrapping_sub(64) >= floor {
let mask = rt::bytes::mask64(data, end.wrapping_sub(64), b'\n');
if mask != 0 {
return end.wrapping_sub(mask.leading_zeros() as u64);
}
end = end.wrapping_sub(64);
}
while end > floor && data[end.wrapping_sub(1) as usize] != b'\n' {
end = end.wrapping_sub(1);
}
if end > floor {
end
} else {
0
}
}

#[inline(always)]
pub(crate) fn stream_clamp(data: &[u8], start: u64, end: u64) -> &[u8] {
let e = if end <= data.len() as u64 {
end
} else {
data.len() as u64
};
let s = if start <= e {
start
} else {
e
};
&data[s as usize..e as usize]
}

#[inline(always)]
pub(crate) fn visit_plain_delims<S: PlainSink>(data: &[u8], base: u64, d_in: u64, col: &mut u64, start: &mut u64, want: &mut Option<u64>, sink: &mut S) {
if d_in == 0 {
return;
}
let d_cnt = d_in.count_ones() as u64;
let end_col = (*col).wrapping_add(d_cnt);
let skip_all = match *want {
None => true,
Some(k) => k < *col || k >= end_col,
};
if skip_all {
*col = end_col;
*start = base.wrapping_add(64).wrapping_sub(d_in.leading_zeros() as u64);
return;
}
let mut wk: u64 = match *want {
Some(k) => k,
None => 0,
};
let mut d = d_in;
while d != 0 {
let stop = base.wrapping_add((d.trailing_zeros() as u64 & 63));
d = rt::u64_::clear_lowest(d);
if *col == wk {
sink.on_plain_field(stream_clamp(data, *start, stop));
*want = sink.next_column();
*col = (*col).wrapping_add(1);
*start = stop.wrapping_add(1);
match *want {
Some(nk) => {
if nk < *col || nk >= end_col {
*col = end_col;
if d != 0 {
*start = base.wrapping_add(64).wrapping_sub(d.leading_zeros() as u64);
}
return;
}
wk = nk;
},
None => {
*col = end_col;
if d != 0 {
*start = base.wrapping_add(64).wrapping_sub(d.leading_zeros() as u64);
}
return;
},
}
} else {
*col = (*col).wrapping_add(1);
*start = stop.wrapping_add(1);
}
}
}

/// Walk only selected fields. A mask with no newline can be skipped as a
/// unit if the next requested field starts after its last separator.
pub(crate) fn visit_plain<S: PlainSink>(data: &[u8], delim: u8, line: u64, sink: &mut S) -> ScanStats {
let mut rows: u64 = 0;
let mut fields: u64 = 0;
let mut start: u64 = 0;
let mut first: u64 = 0;
let mut col: u64 = 0;
let mut base: u64 = 0;
let n = data.len() as u64;
let mut want = sink.next_column();
if n >= 64 {
let lim64 = n.wrapping_sub(64);
while base <= lim64 {
let w = &data[base as usize..base.wrapping_add(64) as usize];
let w0_: &[_; 64] = rt::window(w, 0);
let v0 = U8x32::load(w0_, 0);
let v1 = U8x32::load(w0_, 32);
let mut nl = v0.eq(U8x32::splat(b'\n')).bitmask() as u64 | ((v1.eq(U8x32::splat(b'\n')).bitmask() as u64) << 32);
let mut d_all = v0.eq(U8x32::splat(delim)).bitmask() as u64 | ((v1.eq(U8x32::splat(delim)).bitmask() as u64) << 32);
while nl != 0 {
let ebit = nl.trailing_zeros() as u64 & 63;
nl = rt::u64_::clear_lowest(nl);
let before = 1u64.wrapping_shl(ebit as u32).wrapping_sub(1);
let d = d_all & before;
d_all = d_all & !before;
visit_plain_delims(data, base, d, &mut col, &mut start, &mut want, sink);
let stop = base.wrapping_add(ebit);
if first < stop {
if let Some(k) = want && k == col {
sink.on_plain_field(stream_clamp(data, start, stop));
}
col = col.wrapping_add(1);
}
start = stop.wrapping_add(1);
rows = rows.wrapping_add(1);
fields = fields.wrapping_add(col);
sink.on_plain_row(stream_clamp(data, first, start), Row { next: start, fields: col, line: line.wrapping_add(rows) });
want = sink.next_column();
first = start;
col = 0;
}
visit_plain_delims(data, base, d_all, &mut col, &mut start, &mut want, sink);
base = base.wrapping_add(64);
}
}
while base < n {
let b = data[base as usize];
if b == delim {
if let Some(k) = want && k == col {
sink.on_plain_field(stream_clamp(data, start, base));
want = sink.next_column();
}
col = col.wrapping_add(1);
start = base.wrapping_add(1);
} else if b == b'\n' {
if first < base {
if let Some(k) = want && k == col {
sink.on_plain_field(stream_clamp(data, start, base));
}
col = col.wrapping_add(1);
}
start = base.wrapping_add(1);
rows = rows.wrapping_add(1);
fields = fields.wrapping_add(col);
sink.on_plain_row(stream_clamp(data, first, start), Row { next: start, fields: col, line: line.wrapping_add(rows) });
want = sink.next_column();
first = start;
col = 0;
}
base = base.wrapping_add(1);
}
ScanStats { rows, fields, line: line.wrapping_add(rows) }
}

/// Projection sink for LF-only chunks that may contain RFC 4180 quotes and doubled-quote escapes.
/// Field spans are relative to the raw record passed to `on_quoted_row`. A projection can
/// remember offsets (never a borrowed slice) to emit fields in a different order.
/// Any CR, malformed quote, or trailing partial row rolls back the current row cleanly via
/// `rollback_row` and delegates to the full parser from `row_start`.
pub trait QuotedSink {
fn accepts_quoted(&self) -> bool;
fn next_quoted_col(&self) -> Option<u64>;
fn on_quoted_field(&mut self, field: &[u8], span: FieldSpan, need_quotes: bool);
fn on_quoted_row(&mut self, raw: &[u8], has_quote: bool, row: Row);
fn rollback_row(&mut self);
}

#[inline(always)]
pub(crate) fn project_field<S: QuotedSink>(sink: &mut S, data: &[u8], row_start: u64, start: u64, end: u64, quoting: Quoting, need_quotes: bool) {
let span = FieldSpan { start: start.wrapping_sub(row_start), end: end.wrapping_sub(row_start), quoting };
sink.on_quoted_field(&data[start as usize..end as usize], span, need_quotes);
}

#[inline(always)]
pub(crate) fn want_skips(want: Option<u64>, col: u64, cnt: u64) -> bool {
match want {
None => true,
Some(k) => k < col || k >= col.wrapping_add(cnt),
}
}

/// Direct 64-byte SIMD quoted projection scanner over LF-only blocks: zero span buffering, skips
/// unselected columns in bitmask arithmetic, fast-passes quote-free 64-byte blocks without
/// prefix-XOR, and rolls back cleanly to `row_start` on any CR, syntax error, or incomplete tail.
pub(crate) fn visit_quoted<S: QuotedSink>(data: &[u8], o: Options, start_line: u64, sink: &mut S) -> PrefixResult {
let dch = o.delimiter;
let qch = o.quote;
let max_field = o.max_field_bytes;
let max_fields = o.max_fields_per_row;
if is_bad_opts(data.len() as u64, o) || data.len() < 65 || max_field <= 64 || max_fields <= 65 {
return PrefixResult { consumed: 0, rows: 0, fields: 0, line: start_line };
}
let stop_lim = (data.len() as u64).wrapping_sub(65);
let field_lim = max_field.wrapping_sub(64);
let cols_lim = max_fields.wrapping_sub(65);
let mut base: u64 = 0;
let mut row_start: u64 = 0;
let mut field_start: u64 = 0;
let mut col: u64 = 0;
let mut rows: u64 = 0;
let mut total_fields: u64 = 0;
let mut row_line = start_line;
let mut lines_total = start_line;
let mut carry: QuoteCarry = QuoteCarry::Closed;
let mut flags: u64 = F_SEP;
let mut field_special = false;
let mut row_has_quote = false;
let mut want = sink.next_quoted_col();
while base <= stop_lim {
if (base > field_start && base.wrapping_sub(field_start) > field_lim) || col > cols_lim {
sink.rollback_row();
return PrefixResult { consumed: row_start, rows, fields: total_fields, line: row_line };
}
let v = U8x64::load(data, base as usize);
let masks = block_masks_of(v, dch, qch);
if masks.cr != 0 {
sink.rollback_row();
return PrefixResult { consumed: row_start, rows, fields: total_fields, line: row_line };
}
let q = masks.quote;
let lf = masks.lf;
let delim = masks.delim;
// Quote-free 64B block fast path (zero prefix-XOR).
if matches!(carry, QuoteCarry::Closed) && q == 0 {
let sep = delim | lf;
let mut d_all = delim;
let mut nl = lf;
while nl != 0 {
let ebit = nl.trailing_zeros() as u64 & 63;
nl = rt::u64_::clear_lowest(nl);
let before = 1u64.wrapping_shl(ebit as u32).wrapping_sub(1);
let mut d = d_all & before;
d_all = d_all & !before;
if d != 0 {
let dc = d.count_ones() as u64;
if want_skips(want, col, dc) {
col = col.wrapping_add(dc);
field_start = base.wrapping_add(64).wrapping_sub(d.leading_zeros() as u64);
} else {
while d != 0 {
let stop = base.wrapping_add((d.trailing_zeros() as u64 & 63));
d = rt::u64_::clear_lowest(d);
if let Some(k) = want && k == col {
project_field(sink, data, row_start, field_start, stop, Quoting::Plain, false);
want = sink.next_quoted_col();
}
col = col.wrapping_add(1);
field_start = stop.wrapping_add(1);
}
}
}
let stop = base.wrapping_add(ebit);
if col != 0 || stop != row_start {
if let Some(k) = want && k == col {
project_field(sink, data, row_start, field_start, stop, Quoting::Plain, false);
}
col = col.wrapping_add(1);
}
field_start = stop.wrapping_add(1);
lines_total = lines_total.wrapping_add(1);
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(col);
sink.on_quoted_row(&data[row_start as usize..field_start as usize], row_has_quote, Row { next: field_start, fields: col, line: lines_total });
row_start = field_start;
row_line = lines_total;
row_has_quote = false;
col = 0;
want = sink.next_quoted_col();
}
if d_all != 0 {
let dc = d_all.count_ones() as u64;
if want_skips(want, col, dc) {
col = col.wrapping_add(dc);
field_start = base.wrapping_add(64).wrapping_sub(d_all.leading_zeros() as u64);
} else {
while d_all != 0 {
let stop = base.wrapping_add((d_all.trailing_zeros() as u64 & 63));
d_all = rt::u64_::clear_lowest(d_all);
if let Some(k) = want && k == col {
project_field(sink, data, row_start, field_start, stop, Quoting::Plain, false);
want = sink.next_quoted_col();
}
col = col.wrapping_add(1);
field_start = stop.wrapping_add(1);
}
}
}
flags = (sep >> 63) << 1;
base = base.wrapping_add(64);
continue;
}
// Quoted 64B block path via the shared quote-parity step.
let step = quote_block_step(masks, carry);
let q_open = step.q_open;
let real_d = step.real_delim;
let real_lf = step.real_lf;
let real_sep = step.real_sep;
let prev_sep = (flags >> 1) & 1;
if quote_faults(q_open, real_sep, prev_sep, step.after_q_close) != 0 {
sink.rollback_row();
return PrefixResult { consumed: row_start, rows, fields: total_fields, line: row_line };
}
let esc_mask = step.esc_mask;
let prev_lines = lines_total;
if lf != 0 {
lines_total = prev_lines.wrapping_add(lf.count_ones() as u64);
}
// No row ends in this block, so its quote or carry belongs to the current row.
if real_lf == 0 {
row_has_quote = true;
}
// Straddling field with no separators in this block.
if real_sep == 0 {
// A quoted field may start exactly at this block boundary.
if field_start == base && (q_open & 1) != 0 {
flags |= F_CQUOTED;
}
if esc_mask != 0 {
flags = flags | F_CESC;
}
if (delim | lf) != 0 {
field_special = true;
}
carry = step.next;
flags = flags & (F_CQUOTED | F_CESC);
base = base.wrapping_add(64);
continue;
}
// Fast skip across unselected columns when no newline in this block.
if real_lf == 0 {
let d_cnt = real_d.count_ones() as u64;
if matches!(want, None) || matches!(want, Some(k) if (k < col || k >= col.wrapping_add(d_cnt))) {
col = col.wrapping_add(d_cnt);
let top = 63u64.wrapping_sub(real_d.leading_zeros() as u64);
field_start = base.wrapping_add(top).wrapping_add(1);
let mut nf = (real_sep >> 63) << 1;
field_special = false;
if field_start < base.wrapping_add(64) {
let srel = field_start.wrapping_sub(base) & 63;
let tmask = ALL.wrapping_shl(srel as u32);
if (q_open.wrapping_shr(srel as u32) & 1) != 0 {
nf = nf | F_CQUOTED;
if (esc_mask & tmask) != 0 {
nf = nf | F_CESC;
}
field_special = ((delim | lf) & tmask) != 0;
}
}
carry = step.next;
flags = nf;
base = base.wrapping_add(64);
continue;
}
}
let mut s = real_sep;
let sep_spec = delim | lf;
let mut row_rel: u64 = 0;
while s != 0 {
let bit = s.trailing_zeros() as u64 & 63;
s = rt::u64_::clear_lowest(s);
let stop = base.wrapping_add(bit);
let is_nl = rt::u64_::bit(real_lf, bit);
if !is_nl || col != 0 || stop != row_start {
if let Some(k) = want && k == col {
if field_start < base {
if (flags & F_CQUOTED) != 0 {
let fmask = rt::u64_::mask_below(bit);
let is_esc = (flags & F_CESC) != 0 || (esc_mask & fmask) != 0;
let need_q = is_esc || field_special || (sep_spec & fmask) != 0;
let qk = if is_esc {
Quoting::Escaped
} else {
Quoting::Quoted
};
project_field(sink, data, row_start, field_start.wrapping_add(1), stop.wrapping_sub(1), qk, need_q);
} else {
project_field(sink, data, row_start, field_start, stop, Quoting::Plain, false);
}
} else {
let frel = field_start.wrapping_sub(base) & 63;
if (q_open.wrapping_shr(frel as u32) & 1) != 0 {
let fmask = rt::u64_::mask_below(bit) ^ rt::u64_::mask_below(frel);
let is_esc = (esc_mask & fmask) != 0;
let need_q = is_esc || (sep_spec & fmask) != 0;
let qk = if is_esc {
Quoting::Escaped
} else {
Quoting::Quoted
};
project_field(sink, data, row_start, field_start.wrapping_add(1), stop.wrapping_sub(1), qk, need_q);
} else {
project_field(sink, data, row_start, field_start, stop, Quoting::Plain, false);
}
}
want = sink.next_quoted_col();
}
col = col.wrapping_add(1);
}
field_start = stop.wrapping_add(1);
flags = flags & !(F_CQUOTED | F_CESC);
field_special = false;
if is_nl {
let nl_line = if lf == real_lf {
prev_lines.wrapping_add((real_lf & rt::u64_::mask_below(bit.wrapping_add(1))).count_ones() as u64)
} else {
prev_lines.wrapping_add((lf & rt::u64_::mask_below(bit.wrapping_add(1))).count_ones() as u64)
};
let has_q = row_has_quote || (q & (rt::u64_::mask_below(bit) ^ rt::u64_::mask_below(row_rel))) != 0;
rows = rows.wrapping_add(1);
total_fields = total_fields.wrapping_add(col);
sink.on_quoted_row(&data[row_start as usize..field_start as usize], has_q, Row { next: field_start, fields: col, line: nl_line });
row_start = field_start;
row_rel = bit.wrapping_add(1);
row_line = nl_line;
row_has_quote = false;
col = 0;
want = sink.next_quoted_col();
}
}
row_has_quote = row_has_quote || (q & !rt::u64_::mask_below(row_rel)) != 0;
let mut nf = (real_sep >> 63) << 1;
if field_start < base.wrapping_add(64) {
let srel = field_start.wrapping_sub(base) & 63;
let tmask = ALL.wrapping_shl(srel as u32);
if (q_open.wrapping_shr(srel as u32) & 1) != 0 {
nf = nf | F_CQUOTED;
if (esc_mask & tmask) != 0 {
nf = nf | F_CESC;
}
field_special = (sep_spec & tmask) != 0;
}
}
carry = step.next;
flags = nf;
base = base.wrapping_add(64);
}
if row_start < base {
sink.rollback_row();
}
PrefixResult { consumed: row_start, rows, fields: total_fields, line: row_line }
}

impl StreamReader {
/// Like [[StreamReader.feed_sink]], but routes quote-free LF batches through [[PlainSink]] and
/// quoted LF batches through [[QuotedSink]] (zero span buffering, skipping unselected columns),
/// falling back to the regular parser on declined fast paths, CR, split rows, or errors.
pub fn feed_projected<S: QuotedSink + PlainSink + FieldSink>(&mut self, chunk: &[u8], sink: &mut S) -> Result<ScanStats, Error> {
let unesc = unescape_mode(sink);
let mut from: u64 = 0;
let head = feed_carry(self, chunk, sink, Delivery::Fields, unesc, &mut from)?;
if from == chunk.len() as u64 {
return Ok(head);
}
let data = &chunk[from as usize..chunk.len()];
let end = if data.len() >= 128 && sink.accepts() {
bounded_end(data, self.opts, false)
} else {
0
};
if end > 0 {
let sniff_end = if end < 256 {
end
} else {
256
};
if rt::bytes::find_byte2(data, 0, sniff_end, self.opts.quote, b'\r') == sniff_end && rt::bytes::find_byte2(data, sniff_end, end, self.opts.quote, b'\r') == end {
let res = visit_plain(&data[..end as usize], self.opts.delimiter, self.cur.line, sink);
return Ok(finish_direct(self, data, head, PrefixResult { consumed: end, rows: res.rows, fields: res.fields, line: res.line }));
}
}
if sink.accepts_quoted() && can_probe(self.opts) && data.len() >= 65 {
let res = visit_quoted(data, self.opts, self.cur.line, sink);
if res.consumed > 0 {
let acc = ScanStats { rows: head.rows + res.rows, fields: head.fields + res.fields, line: res.line };
self.base_offset += res.consumed;
self.cur.line = res.line;
let rem = &data[res.consumed as usize..data.len()];
if rem.is_empty() {
return Ok(acc);
}
// Drain any remaining complete rows (or CR/error tail) via scan_core so
// chunks ending on a row boundary leave zero unconsumed rows in r.buf.
return feed_direct(self, rem, sink, Delivery::Fields, unesc, acc);
}
}
feed_direct(self, data, sink, Delivery::Fields, unesc, head)
}
}

/// Prefer an LF near the end of a read, leaving at most half for the next
/// read. This is a hint, not a record boundary: the LF may be inside quotes.
pub fn chunk_cut(data: &[u8]) -> u64 {
let end = last_lf(data, data.len() as u64 / 2);
if end == 0 {
data.len() as u64
} else {
end
}
}

/// Count and guard a plain LF-only prefix in one pass using 256-byte (`8x u8x32`) blocks.
/// Returns `(cut, rows, hit_end)`: when `hit_end` is true, `cut == data.len` and no quote or CR
/// occurred; otherwise `cut` is right after the last LF strictly before the offending block/byte.
pub(crate) fn plain_count_prefix(data: &[u8], quote: u8) -> (u64, u64, bool) {
let n = data.len() as u64;
let mut at: u64 = 0;
let mut rows: u64 = 0;
if n >= 256 {
let lim256 = n.wrapping_sub(256);
while at <= lim256 {
let blk = &data[at as usize..at.wrapping_add(256) as usize];
let w1_: &[_; 256] = rt::window(blk, 0);
let a0 = U8x32::load(w1_, 0);
let a1 = U8x32::load(w1_, 32);
let b0 = U8x32::load(w1_, 64);
let b1 = U8x32::load(w1_, 96);
let c0 = U8x32::load(w1_, 128);
let c1 = U8x32::load(w1_, 160);
let d0 = U8x32::load(w1_, 192);
let d1 = U8x32::load(w1_, 224);
let q = (a0.eq(U8x32::splat(quote)) | a1.eq(U8x32::splat(quote))) | (b0.eq(U8x32::splat(quote)) | b1.eq(U8x32::splat(quote))) | (c0.eq(U8x32::splat(quote)) | c1.eq(U8x32::splat(quote))) | (d0.eq(U8x32::splat(quote)) | d1.eq(U8x32::splat(quote)));
let cr = (a0.eq(U8x32::splat(b'\r')) | a1.eq(U8x32::splat(b'\r'))) | (b0.eq(U8x32::splat(b'\r')) | b1.eq(U8x32::splat(b'\r'))) | (c0.eq(U8x32::splat(b'\r')) | c1.eq(U8x32::splat(b'\r'))) | (d0.eq(U8x32::splat(b'\r')) | d1.eq(U8x32::splat(b'\r')));
if (q | cr).any() {
return (last_lf(&data[..at as usize], 0), rows, false);
}
let r0 = (a0.eq(U8x32::splat(b'\n')).bitmask().count_ones() as u32).wrapping_add(a1.eq(U8x32::splat(b'\n')).bitmask().count_ones() as u32);
let r1 = (b0.eq(U8x32::splat(b'\n')).bitmask().count_ones() as u32).wrapping_add(b1.eq(U8x32::splat(b'\n')).bitmask().count_ones() as u32);
let r2 = (c0.eq(U8x32::splat(b'\n')).bitmask().count_ones() as u32).wrapping_add(c1.eq(U8x32::splat(b'\n')).bitmask().count_ones() as u32);
let r3 = (d0.eq(U8x32::splat(b'\n')).bitmask().count_ones() as u32).wrapping_add(d1.eq(U8x32::splat(b'\n')).bitmask().count_ones() as u32);
rows = rows.wrapping_add(r0.wrapping_add(r1).wrapping_add(r2).wrapping_add(r3) as u64);
at = at.wrapping_add(256);
}
}
if n >= 64 {
let lim64 = n.wrapping_sub(64);
while at <= lim64 {
let w = &data[at as usize..at.wrapping_add(64) as usize];
let w2_: &[_; 64] = rt::window(w, 0);
let v0 = U8x32::load(w2_, 0);
let v1 = U8x32::load(w2_, 32);
if (v0.eq(U8x32::splat(quote)) | v1.eq(U8x32::splat(quote)) | v0.eq(U8x32::splat(b'\r')) | v1.eq(U8x32::splat(b'\r'))).any() {
return (last_lf(&data[..at as usize], 0), rows, false);
}
rows = rows.wrapping_add((v0.eq(U8x32::splat(b'\n')).bitmask().count_ones() as u32).wrapping_add(v1.eq(U8x32::splat(b'\n')).bitmask().count_ones() as u32) as u64);
at = at.wrapping_add(64);
}
}
if n >= 32 && at <= n.wrapping_sub(32) {
let v = U8x32::load(data, at as usize);
if (v.eq(U8x32::splat(quote)) | v.eq(U8x32::splat(b'\r'))).any() {
return (last_lf(&data[..at as usize], 0), rows, false);
}
rows = rows.wrapping_add(v.eq(U8x32::splat(b'\n')).bitmask().count_ones() as u32 as u64);
at = at.wrapping_add(32);
}
if n >= 16 && at <= n.wrapping_sub(16) {
let v = U8x16::load(data, at as usize);
if (v.eq(U8x16::splat(quote)) | v.eq(U8x16::splat(b'\r'))).any() {
return (last_lf(&data[..at as usize], 0), rows, false);
}
rows = rows.wrapping_add(v.eq(U8x16::splat(b'\n')).bitmask().count_ones() as u32 as u64);
at = at.wrapping_add(16);
}
while at < n {
let b = data[at as usize];
if b == quote || b == b'\r' {
return (last_lf(&data[..at as usize], 0), rows, false);
}
if b == b'\n' {
rows = rows.wrapping_add(1);
}
at = at.wrapping_add(1);
}
(n, rows, true)
}

#[inline(always)]
pub(crate) fn count_crlf_64(v0: U8x32, v1: U8x32, prev_cr: &mut u64) -> u64 {
let cr = v0.eq(U8x32::splat(b'\r')).bitmask() as u64 | ((v1.eq(U8x32::splat(b'\r')).bitmask() as u64) << 32);
let lf = v0.eq(U8x32::splat(b'\n')).bitmask() as u64 | ((v1.eq(U8x32::splat(b'\n')).bitmask() as u64) << 32);
let add = (cr | (lf & !((cr << 1) | *prev_cr))).count_ones() as u64;
*prev_cr = cr >> 63;
add
}

#[cold]
pub(crate) fn crlf_bail(data: &[u8], at: u64, rows: u64) -> (u64, u64, bool) {
let cut = last_lf(&data[..at as usize], 0);
(cut, rows.wrapping_sub(count_newlines(data, cut, at)), false)
}

/// Count and guard a quote-free prefix containing LF, CR, or CRLF in one pass (256B `8x u8x32`).
pub(crate) fn plain_count_crlf_prefix(data: &[u8], quote: u8) -> (u64, u64, bool) {
let n = data.len() as u64;
let mut at: u64 = 0;
let mut rows: u64 = 0;
let mut prev_cr: u64 = 0;
if n >= 256 {
let lim256 = n.wrapping_sub(256);
while at <= lim256 {
let blk = &data[at as usize..at.wrapping_add(256) as usize];
let w3_: &[_; 256] = rt::window(blk, 0);
let a0 = U8x32::load(w3_, 0);
let a1 = U8x32::load(w3_, 32);
let b0 = U8x32::load(w3_, 64);
let b1 = U8x32::load(w3_, 96);
let c0 = U8x32::load(w3_, 128);
let c1 = U8x32::load(w3_, 160);
let d0 = U8x32::load(w3_, 192);
let d1 = U8x32::load(w3_, 224);
let q = (a0.eq(U8x32::splat(quote)) | a1.eq(U8x32::splat(quote))) | (b0.eq(U8x32::splat(quote)) | b1.eq(U8x32::splat(quote))) | (c0.eq(U8x32::splat(quote)) | c1.eq(U8x32::splat(quote))) | (d0.eq(U8x32::splat(quote)) | d1.eq(U8x32::splat(quote)));
if q.any() {
return crlf_bail(data, at, rows);
}
let r0 = count_crlf_64(a0, a1, &mut prev_cr);
let r1 = count_crlf_64(b0, b1, &mut prev_cr);
let r2 = count_crlf_64(c0, c1, &mut prev_cr);
let r3 = count_crlf_64(d0, d1, &mut prev_cr);
rows = rows.wrapping_add(r0.wrapping_add(r1).wrapping_add(r2).wrapping_add(r3));
at = at.wrapping_add(256);
}
}
while n >= 64 && at <= n.wrapping_sub(64) {
let w = &data[at as usize..at.wrapping_add(64) as usize];
let w4_: &[_; 64] = rt::window(w, 0);
let v0 = U8x32::load(w4_, 0);
let v1 = U8x32::load(w4_, 32);
if (v0.eq(U8x32::splat(quote)) | v1.eq(U8x32::splat(quote))).any() {
return crlf_bail(data, at, rows);
}
rows = rows.wrapping_add(count_crlf_64(v0, v1, &mut prev_cr));
at = at.wrapping_add(64);
}
while at < n {
let b = data[at as usize];
if b == quote {
return crlf_bail(data, at, rows);
}
if b == b'\r' {
rows = rows.wrapping_add(1);
prev_cr = 1;
} else {
if b == b'\n' && prev_cr == 0 {
rows = rows.wrapping_add(1);
}
prev_cr = 0;
}
at = at.wrapping_add(1);
}
(n, rows, true)
}
