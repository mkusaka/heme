//! `pkg/csv/mode.blood`.
use crate::*;

/// Prefix scan result returned by [[scan_core]]: consumed byte offset, rows, fields, and next 1-based line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PrefixResult {
pub(crate) consumed: u64,
pub(crate) rows: u64,
pub(crate) fields: u64,
pub(crate) line: u64,
}

/// Reusable pending-field buffer for the single in-progress row in streaming SIMD mode.
/// SoA layout keeps plain-field flush to 16 B/field; rows `> 64` columns spill once into `spill`.
#[derive(Clone, Debug)]
pub(crate) struct StreamState {
pub(crate) starts: [u64; 64],
pub(crate) ends: [u64; 64],
pub(crate) quotings: [Quoting; 64],
pub(crate) len: u64,
pub(crate) all_plain: bool,
pub(crate) spilled: bool,
pub(crate) spill: Vec<FieldSpan>,
}

pub(crate) fn stream_state_new() -> StreamState {
StreamState { starts: [0u64; 64], ends: [0u64; 64], quotings: [Quoting::Plain; 64], len: 0, all_plain: true, spilled: false, spill: Vec::new() }
}

#[inline(always)]
pub(crate) fn stream_state_clear(p: &mut StreamState) {
if p.spilled {
p.spill.clear();
p.spilled = false;
}
p.len = 0;
p.all_plain = true;
}

#[cold]
pub(crate) fn stream_state_spill_push(p: &mut StreamState, span: FieldSpan) {
if !p.spilled {
p.spilled = true;
buf_reserve(&mut p.spill, 128);
let mut i: u64 = 0;
while i < p.len {
p.spill.push(FieldSpan { start: p.starts[i as usize], end: p.ends[i as usize], quoting: p.quotings[i as usize] });
i += 1;
}
p.len = 0;
}
p.spill.push(span);
}

#[inline(always)]
pub(crate) fn stream_state_push(p: &mut StreamState, span: FieldSpan) {
if !matches!(span.quoting, Quoting::Plain) {
p.all_plain = false;
}
let n = p.len;
if !p.spilled && n < 64 {
p.starts[n as usize] = span.start;
p.ends[n as usize] = span.end;
p.quotings[n as usize] = span.quoting;
p.len = n.wrapping_add(1);
} else {
stream_state_spill_push(p, span);
}
}

impl FieldSink for StreamState {
#[inline]
fn unescape(&self) -> bool {
false
}
#[inline]
fn on_field(&mut self, _field: &[u8], _opts: Options, span: FieldSpan) {
stream_state_push(self, span);
}
#[inline]
fn on_row(&mut self, _row: Row) {
}
}

/// Whether a pass counts exact 1-based lines. [[scan_core]] takes the answer as a type, so
/// `Options.track_lines == false` monomorphizes every line counter and its branch away.
pub trait LinePolicy {
fn enabled(&self) -> bool;
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct EagerLinePolicy {
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LazyLinePolicy {
}

impl LinePolicy for EagerLinePolicy {
#[inline]
fn enabled(&self) -> bool {
true
}
}

impl LinePolicy for LazyLinePolicy {
#[inline]
fn enabled(&self) -> bool {
false
}
}

/// Whether a fast-path pass permits CR bytes (monomorphized away for LF-only loops).
pub trait CrMode {
fn allow(&self) -> bool;
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct NoCr {
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AnyCr {
}

impl CrMode for NoCr {
#[inline]
fn allow(&self) -> bool {
false
}
}

impl CrMode for AnyCr {
#[inline]
fn allow(&self) -> bool {
true
}
}

/// How many completed rows one [[scan_core]] pass hands back before returning, as a type: the
/// whole buffer, exactly one row for [[Cursor.scan_row]], or a 64-row/192-field batch.
pub trait BatchSpan {
fn rows(&self) -> u64;
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AllRows {
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct OneRow {
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RowBatch {
}

impl BatchSpan for AllRows {
#[inline]
fn rows(&self) -> u64 {
0
}
}

impl BatchSpan for OneRow {
#[inline]
fn rows(&self) -> u64 {
1
}
}

impl BatchSpan for RowBatch {
#[inline]
fn rows(&self) -> u64 {
64
}
}

/// Fixed byte and line origin for lazy error lines; counted only on failure.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LineOrigin {
pub(crate) at: u64,
pub(crate) line: u64,
}

/// A pass starts at a byte and line in this buffer. Only stepped scans use the
/// cached block; stream errors are relative to the absolute base offset. Eager scans
/// advance `start_line`; lazy errors translate their relative lines from `origin`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ScanPlan {
pub(crate) start_at: u64,
pub(crate) start_line: u64,
pub(crate) origin: LineOrigin,
pub(crate) base_offset: u64,
pub(crate) blk: Block,
pub(crate) blk_valid: bool,
}

#[inline(always)]
pub(crate) fn scan_plan(line: u64, base_offset: u64) -> ScanPlan {
ScanPlan { start_at: 0, start_line: line, origin: LineOrigin { at: 0, line }, base_offset, blk: Block { base: 0, delim: 0, quote: 0, lf: 0, cr: 0 }, blk_valid: false }
}

/// The direct path holds no pending fields. A streaming pass defers just
/// the suffix after the last complete record. Keep the SoA layout private
/// to StreamState, including the fast path for a block of plain fields.
pub trait Pending {
fn buffered(&self) -> bool;
fn clear(&mut self);
fn push(&mut self, span: FieldSpan);
fn plain_block(&mut self, base: u64, mask: u64, start: u64) -> u64;
fn len(&self) -> u64;
fn all_plain(&self) -> bool;
fn span(&self, i: u64) -> FieldSpan;
}

impl Pending for NoopSink {
#[inline]
fn buffered(&self) -> bool {
false
}
#[inline]
fn clear(&mut self) {
}
#[inline]
fn push(&mut self, _span: FieldSpan) {
}
#[inline]
fn plain_block(&mut self, _base: u64, _mask: u64, start: u64) -> u64 {
start
}
#[inline]
fn len(&self) -> u64 {
0
}
#[inline]
fn all_plain(&self) -> bool {
true
}
#[inline]
fn span(&self, _i: u64) -> FieldSpan {
FieldSpan { start: 0, end: 0, quoting: Quoting::Plain }
}
}

impl Pending for StreamState {
#[inline]
fn buffered(&self) -> bool {
true
}
#[inline]
fn clear(&mut self) {
stream_state_clear(self);
}
#[inline]
fn push(&mut self, span: FieldSpan) {
stream_state_push(self, span);
}
#[inline]
fn len(&self) -> u64 {
if self.spilled {
self.spill.len() as u64
} else {
self.len
}
}
#[inline]
fn all_plain(&self) -> bool {
self.all_plain
}
#[inline]
fn span(&self, i: u64) -> FieldSpan {
if self.spilled {
self.spill[i as usize]
} else {
FieldSpan { start: self.starts[i as usize], end: self.ends[i as usize], quoting: self.quotings[i as usize] }
}
}
#[inline(always)]
fn plain_block(&mut self, base: u64, mask: u64, start: u64) -> u64 {
let mut rest = mask;
let mut at = start;
let mut n = self.len;
if !self.spilled && n.wrapping_add(mask.count_ones() as u64) <= 64 {
while rest != 0 {
let stop = base.wrapping_add((rest.trailing_zeros() as u64 & 63));
self.starts[n as usize] = at;
self.ends[n as usize] = stop;
self.quotings[n as usize] = Quoting::Plain;
n = n.wrapping_add(1);
at = stop.wrapping_add(1);
rest = rt::u64_::clear_lowest(rest);
}
self.len = n;
} else {
while rest != 0 {
let stop = base.wrapping_add((rest.trailing_zeros() as u64 & 63));
stream_state_push(self, FieldSpan { start: at, end: stop, quoting: Quoting::Plain });
at = stop.wrapping_add(1);
rest = rt::u64_::clear_lowest(rest);
}
}
at
}
}

#[inline]
pub(crate) fn flush_buf<P: Pending, S: FieldSink>(p: &mut P, sink: &mut S, data: &[u8], o: Options, unesc: Unescape, scratch: &mut [u8], overflow: &mut Bytes) {
let n = Pending::len(p);
if n == 0 {
return;
}
if p.all_plain() {
for i in 0..n {
let sp = p.span(i);
emit_raw(sink, data, o, sp.start, sp.end, Quoting::Plain);
}
} else {
for i in 0..n {
let sp = p.span(i);
emit_quoted(sink, data, o, sp.start, sp.end, sp.quoting, unesc, scratch, overflow);
}
}
Pending::clear(p);
}

/// Pick line tracking once per pass. Direct scans never allocate a pending row.
#[inline]
pub(crate) fn scan_direct<S: FieldSink, B: BatchSpan>(data: &[u8], sink: &mut S, plan: &mut ScanPlan, o: Options, unesc: Unescape, ubuf: &mut UnescBuf, batch: &B) -> Result<PrefixResult, Error> {
let mut pending = NoopSink {  };
if o.track_lines {
scan_core(data, sink, plan, o, unesc, ubuf, &EagerLinePolicy {  }, batch, &mut pending)
} else {
scan_core(data, sink, plan, o, unesc, ubuf, &LazyLinePolicy {  }, batch, &mut pending)
}
}

/// A borrowed prefix can end in the middle of any field. Stream positions
/// are always absolute, including when the caller opts out of row lines.
pub(crate) fn scan_stream<S: FieldSink>(data: &[u8], sink: &mut S, line: u64, base_offset: u64, o: Options, unesc: Unescape, ubuf: &mut UnescBuf, pending: &mut StreamState, eof: bool) -> Result<PrefixResult, Error> {
let mut plan = scan_plan(line, base_offset);
if eof {
let mut direct = NoopSink {  };
scan_core(data, sink, &mut plan, o, unesc, ubuf, &EagerLinePolicy {  }, &AllRows {  }, &mut direct)
} else {
scan_core(data, sink, &mut plan, o, unesc, ubuf, &EagerLinePolicy {  }, &AllRows {  }, pending)
}
}

#[inline(always)]
pub(crate) fn batch_full(limit: u64, rows: u64, fields: u64) -> bool {
limit != 0 && (rows >= limit || fields >= 192)
}

#[inline(always)]
pub(crate) fn cache_block(plan: &mut ScanPlan, blk: Block, next: u64) {
plan.blk = blk;
plan.blk_valid = next >= blk.base && next - blk.base < 64;
}
