//! `pkg/csv/csv.blood`.
use crate::*;

/// How a field's bytes sit in `data[start..end]`: raw, between quotes, or with `""` to collapse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quoting {
Plain,
Quoted,
Escaped,
}
rt::shown_piece!(Quoting);
impl std::fmt::Display for Quoting {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Quoting::Plain => f.write_str("Quoting.Plain"),
Quoting::Quoted => f.write_str("Quoting.Quoted"),
Quoting::Escaped => f.write_str("Quoting.Escaped"),
}
}
}

/// One field of a record as byte bounds into `data`; quoted spans exclude their outer quote bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldSpan {
pub start: u64,
pub end: u64,
pub quoting: Quoting,
}
rt::shown_piece!(FieldSpan);
impl std::fmt::Display for FieldSpan {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "FieldSpan {{ start: {}, end: {}, quoting: {} }}", self.start, self.end, self.quoting)
}
}

impl FieldSpan {
/// Borrow the raw slice of `data` bounded by `sp` (`data[sp.start..sp.end]`, safely clamped to
/// empty if out of range, zero traps). For `Quoting.Escaped`, pass the span to [[unescape_into]].
#[inline(always)]
pub fn slice(self, data: &[u8]) -> &[u8] {
if self.start <= self.end && self.end <= data.len() as u64 {
&data[self.start as usize..self.end as usize]
} else {
&data[..0]
}
}
}

/// Record syntax and explicit overflow-proof bounds. `delimiter` must differ from `quote`, `\n`,
/// and `\r`; `strict_quotes` rejects bare quotes inside unquoted fields and text after a closing quote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
pub delimiter: u8,
pub quote: u8,
pub strict_quotes: bool,
pub max_field_bytes: u64,
pub max_fields_per_row: u64,
/// Track exact 1-based line numbers on every [[Row]] and [[ScanStats]] (default `true`).
/// When `false`, whole-buffer/cursor/row-visitor hot loops skip newline counting (`Row.line`
/// and `ScanStats.line` are `0`), while errors still compute exact 1-based lines lazily;
/// [[StreamReader]] always tracks exact stream lines across compacted chunks.
pub track_lines: bool,
}
rt::shown_piece!(Options);
impl std::fmt::Display for Options {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Options {{ delimiter: {}, quote: {}, strict_quotes: {}, max_field_bytes: {}, max_fields_per_row: {}, track_lines: {} }}", self.delimiter, self.quote, self.strict_quotes, self.max_field_bytes, self.max_fields_per_row, self.track_lines)
}
}

impl Options {
/// RFC 4180: comma, `"`, 16 MiB fields, 65,536 fields a row.
pub const fn rfc4180() -> Options {
Options { delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }
}
}

impl Options {
/// Tab-separated: tab, `"`, the same caps.
pub const fn tsv() -> Options {
Options { delimiter: b'\t', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }
}
}

/// A record the parser cannot read, with the 1-based line and byte offset the trouble starts at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
UnclosedQuote { line: u64, offset: u64 },
BareQuote { line: u64, offset: u64 },
TrailingAfterQuote { line: u64, offset: u64 },
FieldTooLarge { line: u64, offset: u64 },
TooManyFields { line: u64, offset: u64 },
}
rt::shown_piece!(Error);
impl std::fmt::Display for Error {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Error::UnclosedQuote { line: v0, offset: v1 } => write!(f, "Error.UnclosedQuote {{ line: {}, offset: {} }}", v0, v1),
Error::BareQuote { line: v0, offset: v1 } => write!(f, "Error.BareQuote {{ line: {}, offset: {} }}", v0, v1),
Error::TrailingAfterQuote { line: v0, offset: v1 } => write!(f, "Error.TrailingAfterQuote {{ line: {}, offset: {} }}", v0, v1),
Error::FieldTooLarge { line: v0, offset: v1 } => write!(f, "Error.FieldTooLarge {{ line: {}, offset: {} }}", v0, v1),
Error::TooManyFields { line: v0, offset: v1 } => write!(f, "Error.TooManyFields {{ line: {}, offset: {} }}", v0, v1),
}
}
}

/// One parsed record: next byte offset, field count, and 1-based line of the next record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
pub next: u64,
pub fields: u64,
pub line: u64,
}
rt::shown_piece!(Row);
impl std::fmt::Display for Row {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Row {{ next: {}, fields: {}, line: {} }}", self.next, self.fields, self.line)
}
}

/// Whole-buffer totals from [[scan_all]]: records, fields, and 1-based line after the last record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScanStats {
pub rows: u64,
pub fields: u64,
pub line: u64,
}
rt::shown_piece!(ScanStats);
impl std::fmt::Display for ScanStats {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "ScanStats {{ rows: {}, fields: {}, line: {} }}", self.rows, self.fields, self.line)
}
}

/// Prefix record count returned by [[count_rows_prefix]] for chunked streaming counters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountResult {
pub consumed: u64,
pub rows: u64,
pub line: u64,
}
rt::shown_piece!(CountResult);
impl std::fmt::Display for CountResult {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "CountResult {{ consumed: {}, rows: {}, line: {} }}", self.consumed, self.rows, self.line)
}
}

/// Zero-allocation field and record consumer monomorphized into [[Cursor.scan_row]] and [[scan_all]].
/// When `unescape` returns `true`, `Quoting.Escaped` fields arrive in `field` already collapsed
/// (`""` -> `"`) from a hoisted scratch slice; span-only sinks return `false` for zero unescape work.
/// `unescape` is sampled once at entry to each scan, [[fold_all]], [[StreamReader.drain_sink]],
/// feed (including [[StreamReader.feed_projected]]), or finish call; toggling it in `on_field`,
/// `on_row`, or [[PlainSink]] / [[QuotedSink]] callbacks takes effect on the next call, not
/// mid-pass.
pub trait FieldSink {
fn unescape(&self) -> bool;
fn on_field(&mut self, field: &[u8], opts: Options, span: FieldSpan);
fn on_row(&mut self, row: Row);
}

/// Zero-allocation record visitor monomorphized into [[scan_rows]] and [[fold_rows]].
/// Receives the source buffer, active options, completed [[Row]], and a borrowed `[FieldSpan]`
/// slice backed by a reusable stack batch buffer (zero heap allocations for normal rows).
pub trait RowSink {
fn on_row(&mut self, data: &[u8], opts: Options, row: Row, fields: &[FieldSpan]);
}

/// Sink discarding field spans while validating syntax and counting records and lines.
#[derive(Clone, Copy, Debug)]
pub struct NoopSink {
}

impl FieldSink for NoopSink {
#[inline]
fn unescape(&self) -> bool {
false
}
#[inline]
fn on_field(&mut self, _field: &[u8], _opts: Options, _span: FieldSpan) {
}
#[inline]
fn on_row(&mut self, _row: Row) {
}
}

impl FieldSink for Vec<FieldSpan> {
#[inline(always)]
fn unescape(&self) -> bool {
false
}
#[inline(always)]
fn on_field(&mut self, _field: &[u8], _opts: Options, span: FieldSpan) {
self.push(span);
}
#[inline(always)]
fn on_row(&mut self, _row: Row) {
}
}

/// One record's field bytes owned in a single reused buffer: `field(i)` is field `i` with `""`
/// collapsed, `raw()` the row run the fields were copied from, and `byte_len()` their total.
///
/// Reused across rows, an owned read allocates only when a wider row or more fields arrive:
/// quoted fields cost one tail copy of the row's byte run plus one bounds pair per field (never a
/// copy per field), and only a field carrying `""` is rewritten, straight from the parse buffer
/// into this record's tail. Bounds pairs are plain stores into a fixed-length table.
#[derive(Clone, Debug)]
pub struct OwnedRecord {
pub(crate) buf: Vec<u8>,
pub(crate) offs: Vec<u64>,
pub(crate) raw_len: u64,
pub(crate) total: u64,
pub(crate) nfields: u64,
pub(crate) clean: bool,
pub(crate) clean_delim: u8,
pub(crate) clean_quote: u8,
pub(crate) spans: std::rc::Rc<Vec<FieldSpan>>,
}

impl OwnedRecord {
/// An empty record; the first [[for_each_record]] or [[Cursor.next_record]] sizes it to the row.
pub fn new() -> OwnedRecord {
OwnedRecord { buf: Vec::new(), offs: Vec::new(), raw_len: 0, total: 0, nfields: 0, clean: false, clean_delim: 0, clean_quote: 0, spans: std::rc::Rc::new(Vec::new()) }
}
}

impl OwnedRecord {
/// An empty record with room for one record of roughly `bytes` field bytes.
pub fn with_capacity(bytes: u64) -> OwnedRecord {
let mut r = OwnedRecord::new();
rt::vec_::resize_u8(&mut r.buf, if bytes > 64 {
bytes + 64
} else {
128
}, 0);
r.offs = vec![0; 128];
r
}
}

impl OwnedRecord {
/// How many fields the record holds.
#[inline]
pub fn len(&self) -> u64 {
self.nfields
}
}

impl OwnedRecord {
/// Whether the record holds no field at all (a blank line is one such record).
#[inline]
pub fn is_empty(&self) -> bool {
self.nfields == 0
}
}

impl OwnedRecord {
/// The record's total field bytes, `""` already collapsed.
#[inline]
pub fn byte_len(&self) -> u64 {
self.total
}
}

impl OwnedRecord {
/// The row's contiguous byte run as copied from the parse buffer (delimiters and outer quotes
/// included). A field carrying `""` is rewritten into the buffer's tail, so it is not part of
/// this run; read fields through [[OwnedRecord.field]].
#[inline]
pub fn raw(&self) -> &[u8] {
&self.buf[..self.raw_len as usize]
}
}

impl OwnedRecord {
/// Field `i` as owned bytes, `""` collapsed, or empty past the last field.
#[inline]
pub fn field(&self, i: u64) -> &[u8] {
if i >= self.nfields {
return &self.buf[..0];
}
let offs = &self.offs[..];
&self.buf[offs[i.wrapping_mul(2) as usize] as usize..offs[i.wrapping_mul(2).wrapping_add(1) as usize] as usize]
}
}

impl OwnedRecord {
/// Drop every field, keeping the buffer and its bounds table for the next record.
#[inline]
pub fn clear(&mut self) {
self.nfields = 0;
self.total = 0;
self.raw_len = 0;
self.clean = false;
}
}

#[cold]
pub(crate) fn record_buf_grow(r: &mut OwnedRecord, want: u64) {
let mut next = if r.buf.is_empty() {
256
} else {
r.buf.len() as u64 * 2
};
if next < want {
next = want;
}
rt::vec_::resize_u8(&mut r.buf, next, 0);
}

#[cold]
pub(crate) fn record_reserve_slow(r: &mut OwnedRecord, fields: u64) {
let mut cap = if r.offs.is_empty() {
16
} else {
r.offs.len() as u64 / 2
};
while cap < fields {
cap = cap * 2;
}
r.offs = vec![0; (cap * 2) as usize];
}

#[inline(always)]
pub(crate) fn record_reserve(r: &mut OwnedRecord, fields: u64) {
if (r.offs.len() as u64) < fields * 2 {
record_reserve_slow(r, fields);
}
}

#[cold]
pub(crate) fn record_fill_escaped(buf: &mut Vec<u8>, raw: &[u8], qch: u8, tail: u64) -> (u64, u64, u64) {
let t_want = tail.wrapping_add(raw.len() as u64).wrapping_add(64);
if (buf.len() as u64) < t_want {
let next = if (buf.len() as u64).wrapping_mul(2) > t_want {
(buf.len() as u64).wrapping_mul(2)
} else {
t_want
};
rt::vec_::resize_u8(buf, next, 0);
}
let dst = &mut buf[tail as usize..];
let w = unescape_to_slice(raw, qch, dst);
(tail, w, tail.wrapping_add(w))
}

/// Fill `r` from one record's borrowed `fields`: one copy of the row's byte run (a single
/// 64-byte store for a short row), then one bounds pair per field. A field carrying `""` is
/// unescaped straight from `data` into the buffer tail, so no field is ever copied twice.
#[inline]
pub(crate) fn record_fill(r: &mut OwnedRecord, data: &[u8], fields: &[FieldSpan], qch: u8) {
let n = fields.len() as u64;
r.nfields = 0;
r.total = 0;
r.raw_len = 0;
r.clean = false;
if n == 0 {
return;
}
let first = fields[0];
let last = fields[n.wrapping_sub(1) as usize];
let lo = if matches!(first.quoting, Quoting::Plain) || first.start == 0 {
first.start
} else {
first.start.wrapping_sub(1)
};
let hi = if matches!(last.quoting, Quoting::Plain) || last.end >= data.len() as u64 {
last.end
} else {
last.end.wrapping_add(1)
};
let need = if hi > lo {
hi.wrapping_sub(lo)
} else {
0
};
let want = need.wrapping_add(64);
if (r.buf.len() as u64) < want {
record_buf_grow(r, want);
}
if need <= 64 && lo.wrapping_add(64) <= data.len() as u64 {
let row64 = &mut r.buf[..64];
U8x64::load(data, lo as usize).store(row64, 0);
} else if need <= 128 && lo.wrapping_add(128) <= data.len() as u64 && r.buf.len() >= 128 {
let src128 = &data[lo as usize..lo.wrapping_add(128) as usize];
let dst128 = &mut r.buf[..128];
U8x64::load(src128, 0).store(dst128, 0);
U8x64::load(src128, 64).store(dst128, 64);
} else if need > 0 {
copy_bytes(&mut r.buf, 0, data, lo, need);
}
r.raw_len = need;
record_reserve(r, n);
// Write-only view of the bounds table: every pair is stored, none is read back here.
let _offs = &mut r.offs[..n.wrapping_mul(2) as usize];
let mut tail = want;
let mut total: u64 = 0;
let mut i: u64 = 0;
while i < n {
let sp = fields[i as usize];
let o = i.wrapping_mul(2);
if matches!(sp.quoting, Quoting::Escaped) && sp.start < sp.end {
let (at, w, nt) = record_fill_escaped(&mut r.buf, &data[sp.start as usize..sp.end as usize], qch, tail);
_offs[o as usize] = at;
_offs[o.wrapping_add(1) as usize] = at.wrapping_add(w);
total = total.wrapping_add(w);
tail = nt;
} else {
_offs[o as usize] = sp.start.wrapping_sub(lo);
_offs[o.wrapping_add(1) as usize] = sp.end.wrapping_sub(lo);
total = total.wrapping_add(sp.end.wrapping_sub(sp.start));
}
i = i.wrapping_add(1);
}
r.nfields = n;
r.total = total;
}

/// Cached 64-byte structural masks reused across rows inside one block (`nl = lf | cr`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Block {
pub(crate) base: u64,
pub(crate) delim: u64,
pub(crate) quote: u64,
pub(crate) lf: u64,
pub(crate) cr: u64,
}

/// Reusable cursor caching the current 64-byte structural block and growable unescape scratch
/// across rows of one buffer. Mutating `at`, switching delimiter/quote, or passing a shorter slice
/// invalidates the block cache safely.
#[derive(Clone, Debug)]
pub struct Cursor {
pub at: u64,
pub line: u64,
pub(crate) anchor: LineOrigin,
pub(crate) blk: Block,
pub(crate) mask_at: u64,
pub(crate) delim: u8,
pub(crate) quote: u8,
pub(crate) valid: bool,
pub(crate) ubuf: UnescBuf,
}

impl Cursor {
/// Start a cursor at byte offset `at` (typically `0`) and 1-based `line` (typically `1`).
#[inline]
pub fn new(at: u64, line: u64) -> Cursor {
Cursor { at, line, anchor: LineOrigin { at, line }, blk: Block { base: 0, delim: 0, quote: 0, lf: 0, cr: 0 }, mask_at: 0, delim: 0, quote: 0, valid: false, ubuf: unesc_buf_new() }
}
}

#[inline(always)]
pub(crate) fn save_cursor(c: &mut Cursor, at: u64, line: u64, b: Block, keep: bool, dch: u8, qch: u8) {
c.at = at;
c.line = line;
if keep {
c.blk = b;
c.mask_at = at;
c.delim = dch;
c.quote = qch;
}
c.valid = keep;
}

#[inline(always)]
pub(crate) fn reset_cursor(c: &mut Cursor, at: u64, line: u64) {
c.at = at;
c.line = line;
c.anchor = LineOrigin { at, line };
c.valid = false;
}

#[inline(always)]
pub(crate) fn emit_delim_mask<S: FieldSink>(sink: &mut S, data: &[u8], o: Options, base: u64, mask: u64, fstart: &mut u64) -> u64 {
let mut d = mask;
let cnt = d.count_ones() as u64;
while d != 0 {
let stop = base.wrapping_add((d.trailing_zeros() as u64 & 63));
d = rt::u64_::clear_lowest(d);
emit_clamped(sink, data, o, *fstart, stop, Quoting::Plain);
*fstart = stop.wrapping_add(1);
}
cnt
}

#[inline]
pub(crate) fn cursor_try_plain_row<S: FieldSink>(c: &mut Cursor, data: &[u8], o: Options, track: bool, sink: &mut S) -> Option<Row> {
let at = c.at;
let line = c.line;
if is_bad_opts(data.len() as u64, o) || at > (data.len() as u64).wrapping_sub(64) || (line == 0 && track) {
return None;
}
let dch = o.delimiter;
let qch = o.quote;
let lim64 = (data.len() as u64).wrapping_sub(64);
let mut pb = c.blk;
if !(c.valid && c.mask_at == at && c.delim == dch && c.quote == qch && at >= pb.base && at.wrapping_sub(pb.base) < 64 && pb.base <= lim64) {
let v = U8x64::load(&data[at as usize..at.wrapping_add(64) as usize], 0);
if (v.eq(U8x64::splat(qch)) | v.eq(U8x64::splat(b'\r'))).any() {
return None;
}
pb = Block { base: at, delim: v.eq(U8x64::splat(dch)).bitmask(), quote: 0, lf: v.eq(U8x64::splat(b'\n')).bitmask(), cr: 0 };
} else if pb.quote != 0 || pb.cr != 0 {
return None;
}
let shift = ALL << (at.wrapping_sub(pb.base) & 63);
let lf0 = pb.lf & shift;
let mut fs = at;
let mut rf: u64 = 0;
let mut stop: u64 = 0;
let mut end_blk = pb;
let mut blk_ok = true;
if lf0 != 0 {
let ebit = lf0.trailing_zeros() as u64 & 63;
rf = emit_delim_mask(sink, data, o, pb.base, pb.delim & shift & 1u64.wrapping_shl(ebit as u32).wrapping_sub(1), &mut fs);
stop = pb.base.wrapping_add(ebit);
} else {
let b1 = pb.base.wrapping_add(64);
let mut sfrom = b1;
let lim = if o.max_field_bytes < o.max_fields_per_row {
o.max_field_bytes
} else {
o.max_fields_per_row.wrapping_sub(1)
};
let cap = if (data.len() as u64).wrapping_sub(at) > lim {
at.wrapping_add(lim)
} else {
data.len() as u64
};
if b1 <= lim64 && lim >= 128 {
let v1 = U8x64::load(&data[b1 as usize..b1.wrapping_add(64) as usize], 0);
if (v1.eq(U8x64::splat(qch)) | v1.eq(U8x64::splat(b'\r'))).any() {
return None;
}
let lf1 = v1.eq(U8x64::splat(b'\n')).bitmask();
if lf1 != 0 {
let d1 = v1.eq(U8x64::splat(dch)).bitmask();
let e1 = lf1.trailing_zeros() as u64 & 63;
rf = emit_delim_mask(sink, data, o, pb.base, pb.delim & shift, &mut fs);
rf = rf.wrapping_add(emit_delim_mask(sink, data, o, b1, d1 & 1u64.wrapping_shl(e1 as u32).wrapping_sub(1), &mut fs));
stop = b1.wrapping_add(e1);
end_blk = Block { base: b1, delim: d1, quote: 0, lf: lf1, cr: 0 };
} else {
sfrom = b1.wrapping_add(64);
}
}
if stop == 0 {
let hit = if sfrom < cap {
rt::bytes::find_byte3(data, sfrom, cap, b'\n', qch, b'\r')
} else {
cap
};
if hit >= cap || data[hit as usize] != b'\n' {
return None;
}
rf = emit_delim_mask(sink, data, o, pb.base, pb.delim & shift, &mut fs);
let mut p = b1;
while p <= lim64 && p.wrapping_add(64) <= hit {
rf = rf.wrapping_add(emit_delim_mask(sink, data, o, p, rt::bytes::mask64(data, p, dch), &mut fs));
p = p.wrapping_add(64);
}
while p < hit {
if data[p as usize] == dch {
emit_clamped(sink, data, o, fs, p, Quoting::Plain);
rf = rf.wrapping_add(1);
fs = p.wrapping_add(1);
}
p = p.wrapping_add(1);
}
blk_ok = false;
stop = hit;
}
}
if rf != 0 || stop != fs {
rf = rf.wrapping_add(1);
emit_clamped(sink, data, o, fs, stop, Quoting::Plain);
}
let next = stop.wrapping_add(1);
let nline: u64 = if track {
line.wrapping_add(1)
} else {
0
};
let row = Row { next, fields: rf, line: nline };
FieldSink::on_row(sink, row);
if line != 0 {
c.anchor = LineOrigin { at, line };
}
save_cursor(c, next, nline, end_blk, blk_ok && next.wrapping_sub(end_blk.base) < 64, dch, qch);
Some(row)
}

impl Cursor {
/// Scan one record from `c.at` into `sink`, reusing `c`'s cached 64-byte structural block and
/// growable unescape scratch buffer with zero per-field heap allocations.
pub fn scan_row<S: FieldSink>(&mut self, data: &[u8], o: Options, sink: &mut S) -> Result<Option<Row>, Error> {
let unesc = unescape_mode(sink);
let at = self.at;
if at >= data.len() as u64 {
return Ok(None);
}
if data[at as usize] != o.quote && let Some(row) = cursor_try_plain_row(self, data, o, o.track_lines, sink) {
return Ok(Some(row));
}
let dch = o.delimiter;
let qch = o.quote;
let mut b_valid = false;
let mut b = Block { base: 0, delim: 0, quote: 0, lf: 0, cr: 0 };
if !is_bad_opts(data.len() as u64, o) && at <= (data.len() as u64).wrapping_sub(64) {
let lim64 = (data.len() as u64).wrapping_sub(64);
if self.valid && self.mask_at == at && self.delim == dch && self.quote == qch && at >= self.blk.base && at.wrapping_sub(self.blk.base) < 64 && self.blk.base <= lim64 {
b = self.blk;
b_valid = true;
}
}
let line = self.line;
let origin = if line != 0 {
LineOrigin { at, line }
} else {
self.anchor
};
let start_line = if line == 0 && o.track_lines {
line_at(data, self.anchor.at, self.anchor.line, at)
} else {
line
};
let mut plan = ScanPlan { start_at: at, start_line, origin, base_offset: 0, blk: b, blk_valid: b_valid };
let res = scan_direct(data, sink, &mut plan, o, unesc, &mut self.ubuf, &OneRow {  })?;
if line != 0 {
self.anchor = origin;
}
save_cursor(self, res.consumed, res.line, plan.blk, plan.blk_valid, dch, qch);
Ok(Some(Row { next: res.consumed, fields: res.fields, line: res.line }))
}
}

/// Fold every record of `data` through an owned `sink` by value: the owned-sink counterpart of
/// [[scan_all]], driven by the same one [[scan_core]] pass. `o.track_lines` picks the compile-time
/// line policy, so the lazy pass carries no line counter at all.
pub fn fold_all<S: FieldSink>(data: &[u8], o: Options, sink_in: S) -> Result<(ScanStats, S), Error> {
let mut sink = sink_in;
let stats = scan_all(data, o, &mut sink)?;
Ok((stats, sink))
}

#[inline]
pub(crate) fn plain_all_kind(data: &[u8], o: Options) -> u8 {
let n = data.len() as u64;
if n == 0 || !can_probe(o) {
return 0;
}
let sn = if n < 256 {
n
} else {
256
};
let hit = rt::bytes::find_byte2(data, 0, sn, o.quote, b'\r');
if hit < sn && (data[hit as usize] != b'\r' || rt::bytes::find_byte(data, hit, sn, o.quote) < sn) {
return 0;
}
let has_cr = hit < sn;
if n <= 256 {
return if n <= o.max_field_bytes && n < o.max_fields_per_row {
if has_cr {
2
} else {
1
}
} else {
0
};
}
let e = bounded_end(data, o, has_cr);
if e == 0 {
return 0;
}
let ok = e <= 256 || (if has_cr {
rt::bytes::find_byte(data, 256, e, o.quote) == e
} else {
rt::bytes::find_byte2(data, 256, e, o.quote, b'\r') == e
});
if !ok {
0
} else if has_cr {
2
} else {
1
}
}

pub(crate) fn scan_plain<S: FieldSink, L: LinePolicy, C: CrMode>(data: &[u8], o: Options, start_line: u64, sink: &mut S, lp: &L, crm: &C) -> ScanStats {
let track = LinePolicy::enabled(lp);
let allow_cr = crm.allow();
let dch = o.delimiter;
let n = data.len() as u64;
let mut rows: u64 = 0;
let mut total: u64 = 0;
let mut fs: u64 = 0;
let mut rf: u64 = 0;
let mut base: u64 = 0;
let mut prev_cr: u64 = 0;
if n >= 64 {
let lim64 = n.wrapping_sub(64);
while base <= lim64 {
let v = U8x64::load(data, base as usize);
let mut d_all = v.eq(U8x64::splat(dch)).bitmask();
let lf = v.eq(U8x64::splat(b'\n')).bitmask();
let cr: u64 = if allow_cr {
v.eq(U8x64::splat(b'\r')).bitmask()
} else {
0
};
let mut nl = if allow_cr {
cr | (lf & !((cr << 1) | prev_cr))
} else {
lf
};
let crlf: u64 = if allow_cr {
crlf_mask(data, base, lf, cr)
} else {
0
};
while nl != 0 {
let ebit = nl.trailing_zeros() as u64 & 63;
nl = rt::u64_::clear_lowest(nl);
let before = 1u64.wrapping_shl(ebit as u32).wrapping_sub(1);
let dm = d_all & before;
if dm != 0 {
rf = rf.wrapping_add(emit_delim_mask(sink, data, o, base, dm, &mut fs));
d_all = d_all & !before;
}
let stop = base.wrapping_add(ebit);
if rf != 0 || stop != fs {
rf = rf.wrapping_add(1);
emit_clamped(sink, data, o, fs, stop, Quoting::Plain);
}
let next = if allow_cr {
stop.wrapping_add(1).wrapping_add((crlf.wrapping_shr(ebit as u32) & 1))
} else {
stop.wrapping_add(1)
};
rows = rows.wrapping_add(1);
total = total.wrapping_add(rf);
FieldSink::on_row(sink, Row { next, fields: rf, line: if track {
start_line.wrapping_add(rows)
} else {
0
} });
fs = next;
rf = 0;
}
if d_all != 0 {
rf = rf.wrapping_add(emit_delim_mask(sink, data, o, base, d_all, &mut fs));
}
if allow_cr {
prev_cr = cr >> 63;
}
base = base.wrapping_add(64);
}
}
if allow_cr && prev_cr != 0 && base < n && data[base as usize] == b'\n' {
base = base.wrapping_add(1);
}
while base < n {
let b = data[base as usize];
if b == dch {
emit_clamped(sink, data, o, fs, base, Quoting::Plain);
rf = rf.wrapping_add(1);
fs = base.wrapping_add(1);
base = base.wrapping_add(1);
} else if b == b'\n' || (allow_cr && b == b'\r') {
if rf != 0 || base != fs {
emit_clamped(sink, data, o, fs, base, Quoting::Plain);
rf = rf.wrapping_add(1);
}
let next = if allow_cr && b == b'\r' {
skip_cr(data, base)
} else {
base.wrapping_add(1)
};
rows = rows.wrapping_add(1);
total = total.wrapping_add(rf);
FieldSink::on_row(sink, Row { next, fields: rf, line: if track {
start_line.wrapping_add(rows)
} else {
0
} });
fs = next;
rf = 0;
base = next;
} else {
base = base.wrapping_add(1);
}
}
let line = if track {
start_line.wrapping_add(rows)
} else {
0
};
if rf != 0 || n != fs {
emit_clamped(sink, data, o, fs, n, Quoting::Plain);
rf = rf.wrapping_add(1);
FieldSink::on_row(sink, Row { next: n, fields: rf, line });
rows = rows.wrapping_add(1);
total = total.wrapping_add(rf);
}
ScanStats { rows, fields: total, line }
}

/// Scan every record of `data` into `sink` using linear 64-byte block streaming and reusable
/// growable unescape scratch.
pub fn scan_all<S: FieldSink>(data: &[u8], o: Options, sink: &mut S) -> Result<ScanStats, Error> {
let unesc = unescape_mode(sink);
if data.is_empty() {
return Ok(ScanStats { rows: 0, fields: 0, line: if o.track_lines {
1
} else {
0
} });
}
let pk = plain_all_kind(data, o);
if pk == 1 {
return Ok(if o.track_lines {
scan_plain(data, o, 1, sink, &EagerLinePolicy {  }, &NoCr {  })
} else {
scan_plain(data, o, 1, sink, &LazyLinePolicy {  }, &NoCr {  })
});
}
if pk == 2 {
return Ok(if o.track_lines {
scan_plain(data, o, 1, sink, &EagerLinePolicy {  }, &AnyCr {  })
} else {
scan_plain(data, o, 1, sink, &LazyLinePolicy {  }, &AnyCr {  })
});
}
let mut plan = scan_plan(1, 0);
let mut ubuf = unesc_buf_new();
let res = scan_direct(data, sink, &mut plan, o, unesc, &mut ubuf, &AllRows {  })?;
Ok(ScanStats { rows: res.rows, fields: res.fields, line: res.line })
}

impl Cursor {
/// Parse the next record from `c.at` into `spans` (cleared first), reusing `c`'s cached 64-byte
/// structural block across rows. `.None` at EOF; on error `c` is left untouched.
pub fn next_row(&mut self, data: &[u8], opts: Options, spans: &mut Vec<FieldSpan>) -> Result<Option<Row>, Error> {
spans.clear();
Ok(match self.scan_row(data, opts, spans) { Ok(v) => v, Err(e) => {
spans.clear();
return Err(e);
}, })
}
}

/// Parse one record starting at byte `at` into `spans` (cleared first); `.None` at EOF.
pub fn parse_row(data: &[u8], at: u64, opts: Options, line: u64, spans: &mut Vec<FieldSpan>) -> Result<Option<Row>, Error> {
let mut cur = Cursor::new(at, line);
cur.next_row(data, opts, spans)
}

impl Cursor {
/// Parse the next record from `c.at` into an owned [[OwnedRecord]], reusing the cursor's cached
/// 64-byte structural block. `.None` at EOF; on error `c` is left untouched.
pub fn next_record(&mut self, data: &[u8], opts: Options, rec: &mut OwnedRecord) -> Result<Option<Row>, Error> {
record_step(self, data, opts, rec)
}
}

#[inline(always)]
pub(crate) fn write_plain_offs(_offs: &mut [u64], at: u64, base: u64, mask: u64, fs: &mut u64, i: &mut u64) {
let mut d = mask;
while d != 0 {
let s = base.wrapping_add((d.trailing_zeros() as u64 & 63));
d = rt::u64_::clear_lowest(d);
_offs[*i as usize] = (*fs).wrapping_sub(at);
_offs[(*i).wrapping_add(1) as usize] = s.wrapping_sub(at);
*i = (*i).wrapping_add(2);
*fs = s.wrapping_add(1);
}
}

#[inline]
pub(crate) fn record_try_plain_row(c: &mut Cursor, data: &[u8], o: Options, r: &mut OwnedRecord) -> Option<Row> {
let at = c.at;
let line = c.line;
let track = o.track_lines;
if is_bad_opts(data.len() as u64, o) || at > (data.len() as u64).wrapping_sub(64) || (line == 0 && track) {
return None;
}
let dch = o.delimiter;
let qch = o.quote;
let lim64 = (data.len() as u64).wrapping_sub(64);
let mut pb = c.blk;
if !(c.valid && c.mask_at == at && c.delim == dch && c.quote == qch && at >= pb.base && at.wrapping_sub(pb.base) < 64 && pb.base <= lim64) {
let v = U8x64::load(data, at as usize);
if (v.eq(U8x64::splat(qch)) | v.eq(U8x64::splat(b'\r'))).any() {
return None;
}
pb = Block { base: at, delim: v.eq(U8x64::splat(dch)).bitmask(), quote: 0, lf: v.eq(U8x64::splat(b'\n')).bitmask(), cr: 0 };
} else if pb.quote != 0 || pb.cr != 0 {
return None;
}
let shift = ALL << (at.wrapping_sub(pb.base) & 63);
let lf0 = pb.lf & shift;
let mut d0: u64 = 0;
let mut d1: u64 = 0;
let b1 = pb.base.wrapping_add(64);
let mut stop: u64 = 0;
let mut end_blk = pb;
if lf0 != 0 {
let ebit = lf0.trailing_zeros() as u64 & 63;
d0 = pb.delim & shift & 1u64.wrapping_shl(ebit as u32).wrapping_sub(1);
stop = pb.base.wrapping_add(ebit);
} else {
if b1 > lim64 || o.max_field_bytes < 128 || o.max_fields_per_row < 129 {
return None;
}
let v1 = U8x64::load(data, b1 as usize);
if (v1.eq(U8x64::splat(qch)) | v1.eq(U8x64::splat(b'\r'))).any() {
return None;
}
let lf1 = v1.eq(U8x64::splat(b'\n')).bitmask();
if lf1 == 0 {
return None;
}
let d1_all = v1.eq(U8x64::splat(dch)).bitmask();
let e1 = lf1.trailing_zeros() as u64 & 63;
d0 = pb.delim & shift;
d1 = d1_all & 1u64.wrapping_shl(e1 as u32).wrapping_sub(1);
stop = b1.wrapping_add(e1);
end_blk = Block { base: b1, delim: d1_all, quote: 0, lf: lf1, cr: 0 };
}
let need = stop.wrapping_sub(at);
let dc = (d0.count_ones() as u64).wrapping_add(d1.count_ones() as u64);
let nf: u64 = if dc != 0 || need != 0 {
dc.wrapping_add(1)
} else {
0
};
if r.buf.len() < 128 {
record_buf_grow(r, 256);
}
if need <= 64 {
let dst = &mut r.buf[..64];
U8x64::load(data, at as usize).store(dst, 0);
} else if at.wrapping_add(128) <= data.len() as u64 {
let dst = &mut r.buf[..128];
U8x64::load(data, at as usize).store(dst, 0);
U8x64::load(data, at.wrapping_add(64) as usize).store(dst, 64);
} else {
copy_bytes(&mut r.buf, 0, data, at, need);
}
r.raw_len = need;
record_reserve(r, nf);
if nf > 0 {
let _offs = &mut r.offs[..nf.wrapping_mul(2) as usize];
let mut fs = at;
let mut i: u64 = 0;
if d0 != 0 {
write_plain_offs(_offs, at, pb.base, d0, &mut fs, &mut i);
}
if d1 != 0 {
write_plain_offs(_offs, at, b1, d1, &mut fs, &mut i);
}
_offs[i as usize] = fs.wrapping_sub(at);
_offs[i.wrapping_add(1) as usize] = need;
}
r.nfields = nf;
r.total = need.wrapping_sub(dc);
r.clean = true;
r.clean_delim = dch;
r.clean_quote = qch;
let next = stop.wrapping_add(1);
let nline: u64 = if track {
line.wrapping_add(1)
} else {
0
};
if line != 0 {
c.anchor = LineOrigin { at, line };
}
save_cursor(c, next, nline, end_blk, next.wrapping_sub(end_blk.base) < 64, dch, qch);
Some(Row { next, fields: nf, line: nline })
}

/// One pull step of [[Cursor.next_record]], kept a free function so it is at home for the record's
/// private field bounds: parse into the record's reused span scratch, then fill the record.
pub(crate) fn record_step(c: &mut Cursor, data: &[u8], opts: Options, rec: &mut OwnedRecord) -> Result<Option<Row>, Error> {
if c.at >= data.len() as u64 {
return Ok(None);
}
if data[c.at as usize] != opts.quote && let Some(row) = record_try_plain_row(c, data, opts, rec) {
return Ok(Some(row));
}
let step = c.next_row(data, opts, rt::own_mut(&mut rec.spans))?;
match step {
None => Ok(None),
Some(r) => {
let held_1 = std::rc::Rc::clone(&rec.spans);
let fields = &held_1[..];
record_fill(rec, data, fields, opts.quote);
Ok(Some(r))
},
}
}

impl StreamReader {
/// Pull one decoded record. Only a Row step replaces the previous record; its bytes
/// remain valid across feed calls, including a NeedMore followed by buffer compaction.
pub fn next_record(&mut self, rec: &mut OwnedRecord) -> Result<StreamStep, Error> {
stream_record_step(self, rec)
}
}

pub(crate) fn stream_record_step(r: &mut StreamReader, rec: &mut OwnedRecord) -> Result<StreamStep, Error> {
let step = r.next_row(rt::own_mut(&mut rec.spans))?;
if matches!(step, StreamStep::Row(..)) {
let held_1 = std::rc::Rc::clone(&rec.spans);
let fields = &held_1[..];
record_fill(rec, r.buffer(), fields, r.opts.quote);
}
Ok(step)
}

/// Parse one record starting at byte `at` into an owned [[OwnedRecord]]; `.None` at EOF.
pub fn parse_record(data: &[u8], at: u64, opts: Options, line: u64, rec: &mut OwnedRecord) -> Result<Option<Row>, Error> {
let mut cur = Cursor::new(at, line);
cur.next_record(data, opts, rec)
}

#[derive(Clone, Debug)]
pub(crate) struct BatchSink {
pub(crate) rows: [Row; 64],
pub(crate) row_ends: [u64; 64],
pub(crate) spans: [FieldSpan; 256],
pub(crate) n_rows: u64,
pub(crate) n_spans: u64,
pub(crate) spilled: bool,
pub(crate) spill: Vec<FieldSpan>,
}

#[cold]
pub(crate) fn batch_sink_spill_push(s: &mut BatchSink, span: FieldSpan) {
if !s.spilled {
s.spilled = true;
buf_reserve(&mut s.spill, 512);
for i in 0..s.n_spans {
s.spill.push(s.spans[i as usize]);
}
}
s.spill.push(span);
s.n_spans = s.spill.len() as u64;
}

impl FieldSink for BatchSink {
#[inline]
fn unescape(&self) -> bool {
false
}
#[inline(always)]
fn on_field(&mut self, _field: &[u8], _opts: Options, span: FieldSpan) {
let n = self.n_spans;
if !self.spilled && n < 256 {
self.spans[n as usize].start = span.start;
self.spans[n as usize].end = span.end;
self.spans[n as usize].quoting = span.quoting;
self.n_spans = n.wrapping_add(1);
} else {
batch_sink_spill_push(self, span);
}
}
#[inline(always)]
fn on_row(&mut self, row: Row) {
let r = self.n_rows;
if r < 64 {
self.rows[r as usize].next = row.next;
self.rows[r as usize].fields = row.fields;
self.rows[r as usize].line = row.line;
self.row_ends[r as usize] = if self.spilled {
self.spill.len() as u64
} else {
self.n_spans
};
self.n_rows = r.wrapping_add(1);
}
}
}

pub(crate) fn batch_sink_new() -> BatchSink {
let blank_row = Row { next: 0, fields: 0, line: 0 };
let blank_span = FieldSpan { start: 0, end: 0, quoting: Quoting::Plain };
BatchSink { rows: [blank_row; 64], row_ends: [0u64; 64], spans: [blank_span; 256], n_rows: 0, n_spans: 0, spilled: false, spill: Vec::new() }
}

#[inline(always)]
pub(crate) fn batch_sink_reset(b: &mut BatchSink) {
b.n_rows = 0;
b.n_spans = 0;
if b.spilled {
b.spill.clear();
b.spilled = false;
}
}

#[inline(always)]
pub(crate) fn batch_push_plain_mask(b: &mut BatchSink, base: u64, mask: u64, fs: &mut u64) -> u64 {
let mut d = mask;
let cnt = d.count_ones() as u64;
let mut n = b.n_spans;
if !b.spilled && n.wrapping_add(cnt) <= 256 {
while d != 0 {
let stop = base.wrapping_add((d.trailing_zeros() as u64 & 63));
d = rt::u64_::clear_lowest(d);
b.spans[n as usize].start = *fs;
b.spans[n as usize].end = stop;
b.spans[n as usize].quoting = Quoting::Plain;
n = n.wrapping_add(1);
*fs = stop.wrapping_add(1);
}
b.n_spans = n;
} else {
while d != 0 {
let stop = base.wrapping_add((d.trailing_zeros() as u64 & 63));
d = rt::u64_::clear_lowest(d);
batch_sink_spill_push(b, FieldSpan { start: *fs, end: stop, quoting: Quoting::Plain });
*fs = stop.wrapping_add(1);
}
}
cnt
}

pub(crate) fn next_batch_plain(data: &[u8], opts: Options, plan: &mut ScanPlan, batch: &mut BatchSink, ubuf: &mut UnescBuf) -> Result<PrefixResult, Error> {
batch_sink_reset(batch);
let n = data.len() as u64;
let dch = opts.delimiter;
let track = opts.track_lines;
let at = plan.start_at;
let mut line = plan.start_line;
if at > n || n.wrapping_sub(at) < 64 {
return next_batch(data, opts, plan, batch, ubuf);
}
let lim64 = n.wrapping_sub(64);
let mut cached = plan.blk_valid && at >= plan.blk.base && at.wrapping_sub(plan.blk.base) < 64;
let mut base = if cached {
plan.blk.base
} else {
at
};
let shift = ALL << (at.wrapping_sub(base) & 63);
let mut d_all = if cached {
plan.blk.delim & shift
} else {
0
};
let mut nl = if cached {
plan.blk.lf & shift
} else {
0
};
let mut fs = at;
let mut rf: u64 = 0;
let mut rows: u64 = 0;
let mut total: u64 = 0;
let mut blk = plan.blk;
while base <= lim64 {
if !cached {
let v = U8x64::load(data, base as usize);
d_all = v.eq(U8x64::splat(dch)).bitmask();
nl = v.eq(U8x64::splat(b'\n')).bitmask();
blk = Block { base, delim: d_all, quote: 0, lf: nl, cr: 0 };
}
cached = false;
while nl != 0 {
let ebit = nl.trailing_zeros() as u64 & 63;
nl = rt::u64_::clear_lowest(nl);
let before = 1u64.wrapping_shl(ebit as u32).wrapping_sub(1);
let dm = d_all & before;
if dm != 0 {
rf = rf.wrapping_add(batch_push_plain_mask(batch, base, dm, &mut fs));
d_all = d_all & !before;
}
let stop = base.wrapping_add(ebit);
if rf != 0 || stop != fs {
rf = rf.wrapping_add(1);
batch.on_field(&data[..0], opts, FieldSpan { start: fs, end: stop, quoting: Quoting::Plain });
}
let next = stop.wrapping_add(1);
if track {
line = line.wrapping_add(1);
}
let rline: u64 = if track {
line
} else {
0
};
FieldSink::on_row(batch, Row { next, fields: rf, line: rline });
rows = rows.wrapping_add(1);
total = total.wrapping_add(rf);
fs = next;
rf = 0;
if batch_full(64, rows, total) {
plan.start_at = next;
plan.start_line = rline;
cache_block(plan, blk, next);
return Ok(PrefixResult { consumed: next, rows, fields: total, line: rline });
}
}
if d_all != 0 {
rf = rf.wrapping_add(batch_push_plain_mask(batch, base, d_all, &mut fs));
}
base = base.wrapping_add(64);
}
while base < n {
let b = data[base as usize];
if b == dch {
batch.on_field(&data[..0], opts, FieldSpan { start: fs, end: base, quoting: Quoting::Plain });
rf = rf.wrapping_add(1);
fs = base.wrapping_add(1);
} else if b == b'\n' {
if rf != 0 || base != fs {
batch.on_field(&data[..0], opts, FieldSpan { start: fs, end: base, quoting: Quoting::Plain });
rf = rf.wrapping_add(1);
}
let next = base.wrapping_add(1);
if track {
line = line.wrapping_add(1);
}
let rline: u64 = if track {
line
} else {
0
};
FieldSink::on_row(batch, Row { next, fields: rf, line: rline });
rows = rows.wrapping_add(1);
total = total.wrapping_add(rf);
fs = next;
rf = 0;
if batch_full(64, rows, total) {
plan.start_at = next;
plan.start_line = rline;
plan.blk_valid = false;
return Ok(PrefixResult { consumed: next, rows, fields: total, line: rline });
}
}
base = base.wrapping_add(1);
}
let end_line: u64 = if track {
line
} else {
0
};
if rf != 0 || n != fs {
batch.on_field(&data[..0], opts, FieldSpan { start: fs, end: n, quoting: Quoting::Plain });
FieldSink::on_row(batch, Row { next: n, fields: rf.wrapping_add(1), line: end_line });
rows = rows.wrapping_add(1);
total = total.wrapping_add(rf.wrapping_add(1));
}
plan.start_at = n;
plan.start_line = end_line;
plan.blk_valid = false;
Ok(PrefixResult { consumed: n, rows, fields: total, line: end_line })
}

pub(crate) fn next_batch(data: &[u8], opts: Options, plan: &mut ScanPlan, batch: &mut BatchSink, ubuf: &mut UnescBuf) -> Result<PrefixResult, Error> {
batch_sink_reset(batch);
let res = { let unesc = unescape_mode(batch); scan_direct(data, batch, plan, opts, unesc, ubuf, &RowBatch {  }) }?;
plan.start_at = res.consumed;
plan.start_line = res.line;
Ok(res)
}

/// Scan every record of `data` into `sink`, delivering each complete [[Row]] and its `[FieldSpan]`
/// slice from a reused stack batch buffer (zero heap allocations for normal rows).
pub fn scan_rows<R: RowSink>(data: &[u8], o: Options, sink: &mut R) -> Result<ScanStats, Error> {
if data.is_empty() {
return Ok(ScanStats { rows: 0, fields: 0, line: if o.track_lines {
1
} else {
0
} });
}
let mut batch = batch_sink_new();
let mut ubuf = unesc_buf_new();
let mut plan = scan_plan(1, 0);
let mut tot_rows: u64 = 0;
let mut tot_fields: u64 = 0;
let plain = plain_all_kind(data, o) == 1;
while plan.start_at < data.len() as u64 {
let res = if plain {
next_batch_plain(data, o, &mut plan, &mut batch, &mut ubuf)?
} else {
next_batch(data, o, &mut plan, &mut batch, &mut ubuf)?
};
tot_rows = tot_rows.wrapping_add(res.rows);
tot_fields = tot_fields.wrapping_add(res.fields);
let sv = batch_spans(&batch);
let nr = batch.n_rows;
let mut si: u64 = 0;
for r in 0..nr {
let ei = batch.row_ends[r as usize];
RowSink::on_row(sink, data, o, batch.rows[r as usize], &sv[si as usize..ei as usize]);
si = ei;
}
}
Ok(ScanStats { rows: tot_rows, fields: tot_fields, line: if o.track_lines {
plan.start_line
} else {
0
} })
}

/// Fold every record of `data` through an owned [[RowSink]] in a zero-allocation batched SIMD pass.
pub fn fold_rows<R: RowSink>(data: &[u8], o: Options, sink_in: R) -> Result<(ScanStats, R), Error> {
let mut sink = sink_in;
let stats = scan_rows(data, o, &mut sink)?;
Ok((stats, sink))
}

#[inline]
pub(crate) fn batch_spans(batch: &BatchSink) -> &[FieldSpan] {
let sv_arr: &[FieldSpan] = &batch.spans;
if !batch.spilled {
sv_arr
} else {
&batch.spill[..]
}
}

/// Visit every record of `data` without heap allocation on normal rows (`> 256` batched fields spill once).
#[inline]
pub fn for_each_row(data: &[u8], opts: Options, mut visit: impl FnMut(Row, &[FieldSpan])) -> Result<(), Error> {
if data.is_empty() {
return Ok(());
}
let mut batch = batch_sink_new();
let mut ubuf = unesc_buf_new();
let mut plan = scan_plan(1, 0);
let plain = plain_all_kind(data, opts) == 1;
// Invoke `visit` directly, not via a nested block literal: expand_cfg splices nested blocks
// via x_splice_block_closure, which rejects caller return/fail/? and disables slot adapters.
while plan.start_at < data.len() as u64 {
let _ = if plain {
next_batch_plain(data, opts, &mut plan, &mut batch, &mut ubuf)?
} else {
next_batch(data, opts, &mut plan, &mut batch, &mut ubuf)?
};
let sv = batch_spans(&batch);
let nr = batch.n_rows;
let mut si: u64 = 0;
for r in 0..nr {
let ei = batch.row_ends[r as usize];
visit(batch.rows[r as usize], &sv[si as usize..ei as usize]);
si = ei;
}
}
Ok(())
}

/// Visit every record of `data` as an owned [[OwnedRecord]] that one reused buffer backs: the
/// owned counterpart of [[for_each_row]], with the same zero-allocation, validation-only scan.
///
/// `visit` may keep what it reads but not the record: the next record refills the same buffer.
pub fn for_each_record(data: &[u8], opts: Options, mut visit: impl FnMut(Row, &OwnedRecord)) -> Result<(), Error> {
if data.is_empty() {
return Ok(());
}
let mut rec = OwnedRecord::new();
if plain_all_kind(data, opts) == 1 {
let mut cur = Cursor::new(0, 1);
while let Some(row) = record_step(&mut cur, data, opts, &mut rec)? {
visit(row, &rec);
}
return Ok(());
}
let mut batch = batch_sink_new();
let mut ubuf = unesc_buf_new();
let mut plan = scan_plan(1, 0);
// Invoke `visit` directly, not via a nested block literal: expand_cfg splices nested blocks
// via x_splice_block_closure, which rejects caller return/fail/? and disables slot adapters.
while plan.start_at < data.len() as u64 {
let _ = next_batch(data, opts, &mut plan, &mut batch, &mut ubuf)?;
let sv = batch_spans(&batch);
let nr = batch.n_rows;
let mut si: u64 = 0;
for r in 0..nr {
let ei = batch.row_ends[r as usize];
record_fill(&mut rec, data, &sv[si as usize..ei as usize], opts.quote);
visit(batch.rows[r as usize], &rec);
si = ei;
}
}
Ok(())
}

#[inline(always)]
pub(crate) fn swar4(w: u64, bd: u64, bq: u64) -> u64 {
let o = 0x0101_0101_0101_0101u64;
let h = 0x8080_8080_8080_8080u64;
let a = w ^ bd;
let b = w ^ bq;
let c = w ^ 0x0a0a_0a0a_0a0a_0a0a;
let d = w ^ 0x0d0d_0d0d_0d0d_0d0d;
((a.wrapping_sub(o) & !a) | (b.wrapping_sub(o) & !b) | (c.wrapping_sub(o) & !c) | (d.wrapping_sub(o) & !d)) & h
}

/// Offset of the first byte in `field` matching `delim`, `quote`, `'\n'`, or `'\r'`, or
/// `field.len` when none occurs (single-pass SIMD replacing separate `find_byte3` + `find_byte`).
#[inline(always)]
pub(crate) fn find_quote_need(field: &[u8], delim: u8, quote: u8) -> u64 {
let n: u64 = field.len() as u64;
if n >= 8 {
return find_quote_need_wide(field, delim, quote);
}
let hi0 = if delim > quote {
delim
} else {
quote
};
let hi = if hi0 > 13 {
hi0
} else {
13
};
let mut i: u64 = 0;
while i < n {
let b: u8 = field[i as usize];
if b <= hi && (b == delim || b == quote || b == 10 || b == 13) {
return i;
}
i = i.wrapping_add(1);
}
n
}

pub(crate) fn find_quote_need_wide(field: &[u8], delim: u8, quote: u8) -> u64 {
let n: u64 = field.len() as u64;
let mut i: u64 = 0;
if n >= 32 {
let vd: U8x32 = U8x32::splat(delim);
let vq: U8x32 = U8x32::splat(quote);
let vlf: U8x32 = U8x32::splat(10);
let vcr: U8x32 = U8x32::splat(13);
let lim: u64 = n.wrapping_sub(32);
while i <= lim {
let v: U8x32 = U8x32::load(field, i as usize);
let m: u32 = (v.eq(vd) | v.eq(vq) | v.eq(vlf) | v.eq(vcr)).bitmask();
if m != 0 {
return i.wrapping_add((m as u64).trailing_zeros() as u64);
}
i = i.wrapping_add(32);
}
let v: U8x32 = U8x32::load(field, lim as usize);
let m: u32 = (v.eq(vd) | v.eq(vq) | v.eq(vlf) | v.eq(vcr)).bitmask();
return if m != 0 {
lim.wrapping_add((m as u64).trailing_zeros() as u64)
} else {
n
};
}
if n >= 16 {
let vd: U8x16 = U8x16::splat(delim);
let vq: U8x16 = U8x16::splat(quote);
let vlf: U8x16 = U8x16::splat(10);
let vcr: U8x16 = U8x16::splat(13);
let v0: U8x16 = U8x16::load(field, 0);
let m0: u32 = (v0.eq(vd) | v0.eq(vq) | v0.eq(vlf) | v0.eq(vcr)).bitmask();
if m0 != 0 {
return (m0 as u64).trailing_zeros() as u64;
}
let lim: u64 = n.wrapping_sub(16);
let v1: U8x16 = U8x16::load(field, lim as usize);
let m1: u32 = (v1.eq(vd) | v1.eq(vq) | v1.eq(vlf) | v1.eq(vcr)).bitmask();
return if m1 != 0 {
lim.wrapping_add((m1 as u64).trailing_zeros() as u64)
} else {
n
};
}
if n >= 8 {
let rep = 0x0101_0101_0101_0101u64;
let bd = (delim as u64).wrapping_mul(rep);
let bq = (quote as u64).wrapping_mul(rep);
let w0 = load_u64_le(field, 0);
let m0 = swar4(w0, bd, bq);
if m0 != 0 {
return m0.trailing_zeros() as u64 >> 3u64;
}
let lim = n.wrapping_sub(8);
let m1 = swar4(load_u64_le(field, lim), bd, bq);
return if m1 != 0 {
lim.wrapping_add((m1.trailing_zeros() as u64 >> 3u64))
} else {
n
};
}
n
}

#[inline]
pub(crate) fn write_quoted_spare(w: &mut SpareWriter, field: &[u8], first: u64, q: u8) {
let n = field.len() as u64;
let mut at: u64 = 0;
let mut sf: u64 = first;
w.push(q);
while at < n {
let mut stop: u64 = n;
if field[sf as usize] == q {
stop = sf;
} else {
let mut p = sf.wrapping_add(1);
if n.wrapping_sub(p) >= 16 {
let lim16 = n.wrapping_sub(16);
while p <= lim16 {
let m = U8x16::load(field, p as usize).eq(U8x16::splat(q)).bitmask();
if m != 0 {
stop = p.wrapping_add((m as u64).trailing_zeros() as u64);
break;
}
p = p.wrapping_add(16);
}
}
if stop == n {
while p < n {
if field[p as usize] == q {
stop = p;
break;
}
p = p.wrapping_add(1);
}
}
}
w.push_bytes(&field[at as usize..stop as usize]);
if stop == n {
break;
}
w.push(q);
w.push(q);
at = stop.wrapping_add(1);
sf = at;
}
w.push(q);
}

#[inline(always)]
pub(crate) fn write_field_spare(w: &mut SpareWriter, field: &[u8], delim: u8, q: u8) {
let first = find_quote_need(field, delim, q);
if first == field.len() as u64 {
w.push_bytes(field);
} else {
write_quoted_spare(w, field, first, q);
}
}

#[inline(always)]
pub(crate) fn is_clean_plain_row(row: &[u8], delim: u8, q: u8, need_delims: u64) -> bool {
let n = row.len() as u64;
let mut i: u64 = 0;
let mut dcnt: u64 = 0;
if n >= 32 {
let lim = n.wrapping_sub(32);
while i <= lim {
let v = U8x32::load(row, i as usize);
if (v.eq(U8x32::splat(q)) | v.eq(U8x32::splat(10u8)) | v.eq(U8x32::splat(13u8))).any() {
return false;
}
dcnt = dcnt.wrapping_add(v.eq(U8x32::splat(delim)).bitmask().count_ones() as u32 as u64);
i = i.wrapping_add(32);
}
}
if n >= 16 && i <= n.wrapping_sub(16) {
let v = U8x16::load(row, i as usize);
if (v.eq(U8x16::splat(q)) | v.eq(U8x16::splat(10u8)) | v.eq(U8x16::splat(13u8))).any() {
return false;
}
dcnt = dcnt.wrapping_add(v.eq(U8x16::splat(delim)).bitmask().count_ones() as u32 as u64);
i = i.wrapping_add(16);
}
while i < n {
let b = row[i as usize];
if b == q || b == 10 || b == 13 {
return false;
}
if b == delim {
dcnt = dcnt.wrapping_add(1);
}
i = i.wrapping_add(1);
}
dcnt == need_delims
}

#[inline(always)]
pub(crate) fn write_line_bytes(out: &mut Bytes, row: &[u8]) {
bytes_reserve(out, row.len() as u64 + 1);
rt::push_bytes(out, row);
rt::push_byte(out, b'\n');
}

pub(crate) fn try_write_transcoded_row(out: &mut Bytes, row: &[u8], in_d: u8, d: u8, q: u8, need_delims: u64) -> bool {
let n = row.len() as u64;
if n > 64 || in_d == q || in_d == 10 || in_d == 13 || in_d == d {
return false;
}
let mut tmp: [u8; 65] = [0u8; 65];
let mut i: u64 = 0;
let mut dcnt: u64 = 0;
if n >= 32 {
let vd = U8x32::splat(d);
let lim = n.wrapping_sub(32);
while i <= lim {
let v = U8x32::load(row, i as usize);
if (v.eq(U8x32::splat(q)) | v.eq(U8x32::splat(10u8)) | v.eq(U8x32::splat(13u8)) | v.eq(U8x32::splat(d))).any() {
return false;
}
let dm = v.eq(U8x32::splat(in_d));
dcnt = dcnt.wrapping_add(dm.bitmask().count_ones() as u32 as u64);
dm.select(vd, v).store(&mut tmp, i as usize);
i = i.wrapping_add(32);
}
}
while i < n {
let b = row[i as usize];
if b == q || b == 10 || b == 13 || b == d {
return false;
}
if b == in_d {
dcnt = dcnt.wrapping_add(1);
tmp[i as usize] = d;
} else {
tmp[i as usize] = b;
}
i = i.wrapping_add(1);
}
if dcnt != need_delims {
return false;
}
tmp[n as usize] = b'\n';
let tv: &[u8] = &tmp;
rt::push_bytes(out, &tv[..n.wrapping_add(1) as usize]);
true
}

/// Whether a field contains a delimiter, quote, or line break.
#[inline]
pub fn needs_quotes(field: &[u8], opts: Options) -> bool {
find_quote_need(field, opts.delimiter, opts.quote) < field.len() as u64
}

#[cold]
pub(crate) fn write_field_huge(out: &mut Bytes, field: &[u8], first: u64, q: u8) {
let n = field.len() as u64;
bytes_reserve(out, n + 2);
rt::push_byte(out, q);
let mut at: u64 = 0;
let mut sf: u64 = first;
while at < n {
let stop: u64 = rt::bytes::find_byte(field, sf, n, q);
rt::push_bytes(out, &field[at as usize..stop as usize]);
if stop == n {
break;
}
rt::push_byte(out, q);
rt::push_byte(out, q);
at = stop + 1;
sf = at;
}
rt::push_byte(out, q);
}

#[inline]
pub(crate) fn write_quoted_field(out: &mut Bytes, field: &[u8], first: u64, q: u8) {
if field.len() <= 65536 {
let _ = write_spare(out, field.len() as u64 * 2 + 2, |w| write_quoted_spare(w, field, first, q));
} else {
write_field_huge(out, field, first, q);
}
}

/// Append one decoded field. Copy runs between quotes in bulk.
#[inline]
pub fn write_field(out: &mut Bytes, field: &[u8], opts: Options) {
let first: u64 = find_quote_need(field, opts.delimiter, opts.quote);
if first == field.len() as u64 {
rt::push_bytes(out, field);
return;
}
write_quoted_field(out, field, first, opts.quote);
}

/// Append a parsed span with the same quote byte. Escaped spans are already doubled.
pub fn write_span(out: &mut Bytes, data: &[u8], span: FieldSpan, opts: Options) {
let field = span.slice(data);
if matches!(span.quoting, Quoting::Escaped) && !field.is_empty() {
rt::push_byte(out, opts.quote);
rt::push_bytes(out, field);
rt::push_byte(out, opts.quote);
} else {
write_field(out, field, opts);
}
}

pub(crate) fn finish_row(out: &mut Bytes, start: u64, fields: u64, q: u8) {
if fields == 1 && out.len() as u64 == start {
rt::push_byte(out, q);
rt::push_byte(out, q);
}
rt::push_byte(out, b'\n');
}

/// Append a borrowed row and LF. A single empty field emits two quotes, distinct from blank.
pub fn write_row(out: &mut Bytes, data: &[u8], spans: &[FieldSpan], opts: Options) {
let n = spans.len() as u64;
let d = opts.delimiter;
let q = opts.quote;
if n == 0 || (n == 1 && spans[0].slice(data).is_empty()) {
{ let start = out.len() as u64; finish_row(out, start, n, q) };
return;
}
let in_d: u8 = if n > 1 && spans[0].end < data.len() as u64 {
data[spans[0].end as usize]
} else {
d
};
let mut tot: u64 = 0;
let mut contig = true;
let mut prev_end: u64 = 0;
for i in 0..n {
let sp = spans[i as usize];
if sp.start <= sp.end && sp.end <= data.len() as u64 {
let fl = sp.end - sp.start;
if fl > 65536 || tot > 65536 - fl {
contig = false;
tot = 65537;
break;
}
tot += fl;
if !matches!(sp.quoting, Quoting::Plain) || (i > 0 && (sp.start != prev_end + 1 || data[prev_end as usize] != in_d)) {
contig = false;
}
prev_end = sp.end;
} else {
contig = false;
}
}
if contig {
let row = &data[spans[0].start as usize..prev_end as usize];
if in_d == d && is_clean_plain_row(row, d, q, n - 1) {
write_line_bytes(out, row);
return;
}
if in_d != d && try_write_transcoded_row(out, row, in_d, d, q, n - 1) {
return;
}
}
if tot <= 65536 && n <= 4096 {
let _ = write_spare(out, tot * 2 + n * 3 + 1, |w| {
for k in 0..n {
if k > 0 {
w.push(d);
}
let sp = spans[k as usize];
let f = sp.slice(data);
if matches!(sp.quoting, Quoting::Escaped) && !f.is_empty() {
w.push(q);
w.push_bytes(f);
w.push(q);
} else {
write_field_spare(w, f, d, q);
}
}
w.push(b'\n');
});
return;
}
let start = out.len() as u64;
for k in 0..n {
if k > 0 {
rt::push_byte(out, d);
}
write_span(out, data, spans[k as usize], opts);
}
finish_row(out, start, n, q);
}

/// Append a decoded record and LF. The output dialect may differ from the input.
pub fn write_record(out: &mut Bytes, rec: &OwnedRecord, opts: Options) {
let n = rec.nfields;
let d = opts.delimiter;
let q = opts.quote;
if n == 0 || (n == 1 && rec.total == 0) {
{ let start = out.len() as u64; finish_row(out, start, n, q) };
return;
}
let bv = &rec.buf[..];
if rec.clean && rec.clean_quote == q && rec.raw_len <= bv.len() as u64 {
let row = &bv[..rec.raw_len as usize];
if rec.clean_delim == d {
write_line_bytes(out, row);
return;
}
if n > 1 && try_write_transcoded_row(out, row, rec.clean_delim, d, q, n - 1) {
return;
}
}
let offs = &(&rec.offs)[..(n * 2) as usize];
let lo = offs[0];
let mut prev_end = offs[1];
let mut contig = lo <= prev_end && prev_end <= bv.len() as u64;
let in_d: u8 = if contig && n > 1 && prev_end < bv.len() as u64 {
bv[prev_end as usize]
} else {
d
};
let mut i: u64 = 1;
while contig && i < n {
let s = offs[(i * 2) as usize];
let e = offs[(i * 2 + 1) as usize];
if s != prev_end + 1 || e < s || e > bv.len() as u64 || bv[prev_end as usize] != in_d {
contig = false;
}
prev_end = e;
i += 1;
}
if contig {
let row = &bv[lo as usize..prev_end as usize];
if in_d == d && is_clean_plain_row(row, d, q, n - 1) {
write_line_bytes(out, row);
return;
}
if in_d != d && try_write_transcoded_row(out, row, in_d, d, q, n - 1) {
return;
}
}
if rec.total <= 65536 && n <= 4096 {
let _ = write_spare(out, rec.total * 2 + n * 3 + 1, |w| {
for k in 0..n {
if k > 0 {
w.push(d);
}
let s = offs[(k * 2) as usize];
let e = offs[(k * 2 + 1) as usize];
write_field_spare(w, if s <= e && e <= bv.len() as u64 {
&bv[s as usize..e as usize]
} else {
&bv[..0]
}, d, q);
}
w.push(b'\n');
});
return;
}
let start = out.len() as u64;
for k in 0..n {
if k > 0 {
rt::push_byte(out, d);
}
write_field(out, rec.field(k), opts);
}
finish_row(out, start, n, q);
}

/// Leading UTF-8 BOM length: `3` for `EF BB BF`, else `0`.
pub fn bom_len(data: &[u8]) -> u64 {
if data.len() >= 3 && data[0] == 0xEF && data[1] == 0xBB && data[2] == 0xBF {
3
} else {
0
}
}
