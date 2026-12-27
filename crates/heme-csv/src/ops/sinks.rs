//! `apps/bcsv/ops/sinks.blood`.
use crate::*;

#[inline]
pub(crate) fn emit_empty_quoted_row(out: &mut Out, qch: u8) {
out.ensure(3);
let d: u64 = out.len;
out.b[d as usize] = qch;
out.b[(d + 1) as usize] = qch;
out.b[(d + 2) as usize] = 10;
out.len = d + 3;
}

/// Streaming `FieldSink` for `to-tsv`: rewrites every field directly into `out` as tab-separated
/// with LF record endings at `csv.StreamReader` SIMD speed.
#[derive(Debug)]
pub(crate) struct TsvSink {
pub out: Out,
pub in_opts: heme_csv_lib::Options,
pub out_opts: heme_csv_lib::Options,
pub chunk_has_tab: bool,
pub row_out_save: u64,
pub col: u64,
pub first_empty: bool,
}

pub fn tsv_sink(in_opts: heme_csv_lib::Options, comment: Option<u8>) -> TsvSink {
TsvSink { out: record_out(comment), in_opts, out_opts: heme_csv_lib::Options::tsv(), col: 0, first_empty: false, chunk_has_tab: false, row_out_save: 0 }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TsvPlainRes {
pub ok: bool,
pub rows: u64,
}

/// Convert a quote-, CR-, and tab-free LF-terminated prefix `data[0..end]` directly into
/// `out` via 64-byte `2x u8x32` `select(delim -> '\t')`, counting rows in the same pass.
/// Returns `ok: false` without advancing `out.len` if any quote, CR, or tab is encountered.
pub(crate) fn emit_tsv_plain_lf(data: &[u8], end: u64, delim: u8, quote: u8, out: &mut Out) -> TsvPlainRes {
if end == 0 {
return TsvPlainRes { ok: true, rows: 0 };
}
let base: u64 = out.len;
out.ensure(end);
let dst = &mut out.b[base as usize..base.wrapping_add(end) as usize];
let mut at: u64 = 0;
let mut rows: u64 = 0;
let vd = U8x32::splat(delim);
let vq = U8x32::splat(quote);
let vcr = U8x32::splat(13);
let vtab = U8x32::splat(9);
let vnl = U8x32::splat(10);
while end.wrapping_sub(at) >= 64 {
let w = &data[at as usize..at.wrapping_add(64) as usize];
let w0_: &[_; 64] = rt::window(w, 0);
let v0 = U8x32::load(w0_, 0);
let v1 = U8x32::load(w0_, 32);
let bad0 = v0.eq(vq) | v0.eq(vcr) | v0.eq(vtab);
let bad1 = v1.eq(vq) | v1.eq(vcr) | v1.eq(vtab);
if (bad0 | bad1).any() {
return TsvPlainRes { ok: false, rows: 0 };
}
let nl = v0.eq(vnl).bitmask() as u64 | ((v1.eq(vnl).bitmask() as u64) << 32u64);
rows = rows.wrapping_add(nl.count_ones() as u64);
let o0 = v0.eq(vd).select(vtab, v0);
let o1 = v1.eq(vd).select(vtab, v1);
o0.store(dst, at as usize);
o1.store(dst, at.wrapping_add(32) as usize);
at = at.wrapping_add(64);
}
while at < end {
let b = data[at as usize];
if b == quote || b == 13 || b == 9 {
return TsvPlainRes { ok: false, rows: 0 };
}
if b == 10 {
rows = rows.wrapping_add(1);
}
dst[at as usize] = if b == delim {
9
} else {
b
};
at = at.wrapping_add(1);
}
out.len = base.wrapping_add(end);
TsvPlainRes { ok: true, rows }
}

impl heme_csv_lib::PlainSink for TsvSink {
fn accepts(&self) -> bool {
self.in_opts.quote == self.out_opts.quote
}
#[inline]
fn next_column(&self) -> Option<u64> {
Some(self.col)
}
#[inline]
fn on_plain_field(&mut self, field: &[u8]) {
if self.col == 0 {
if field.is_empty() {
self.first_empty = true;
self.col = 1;
return;
}
let qn = (self.chunk_has_tab && has_any(field, 9, 9, 9)) || needs_comment_guard(self.out.comment, 0, field);
if qn {
wrap_quoted_raw(&mut self.out, field, 0, field.len() as u64, 34);
} else {
self.out.append(field, 0, field.len() as u64);
}
self.col = 1;
return;
}
if self.chunk_has_tab && has_any(field, 9, 9, 9) {
self.out.push_byte(9);
wrap_quoted_raw(&mut self.out, field, 0, field.len() as u64, 34);
} else {
let flen = field.len() as u64;
let base = self.out.len;
self.out.ensure(flen + 1);
let dst = &mut self.out.b[base as usize..(base + flen + 1) as usize];
dst[0] = 9;
if flen > 0 {
let _ = copy_into(dst, 1, field, 0, flen);
}
self.out.len = base + flen + 1;
}
self.col += 1;
}
#[inline]
fn on_plain_row(&mut self, _raw: &[u8], row: heme_csv_lib::Row) {
heme_csv_lib::FieldSink::on_row(self, row);
}
}

#[cold]
pub(crate) fn tsv_quoted_field_slow(s: &mut TsvSink, field: &[u8], span: heme_csv_lib::FieldSpan, need_quotes: bool) {
let is_first = s.col == 0;
let qn: bool = match span.quoting {
heme_csv_lib::Quoting::Escaped => true,
heme_csv_lib::Quoting::Plain => (s.chunk_has_tab && has_any(field, 9, 9, 9)) || needs_comment_guard(s.out.comment, s.col, field),
heme_csv_lib::Quoting::Quoted => (need_quotes && has_any(field, 10, 10, 10)) || (s.chunk_has_tab && has_any(field, 9, 9, 9)) || needs_comment_guard(s.out.comment, s.col, field),
};
let flen = field.len() as u64;
let extra: u64 = flen.wrapping_add((if is_first {
0
} else {
1
})).wrapping_add((if qn {
2
} else {
0
}));
let base = s.out.len;
s.out.ensure(extra);
let dst = &mut s.out.b[base as usize..base.wrapping_add(extra) as usize];
let mut wp: u64 = 0;
if !is_first {
dst[0] = 9;
wp = 1;
}
if qn {
dst[wp as usize] = 34;
wp = wp.wrapping_add(1);
}
if flen > 0 {
wp = copy_into(dst, wp, field, 0, flen);
}
if qn {
dst[wp as usize] = 34;
wp = wp.wrapping_add(1);
}
s.out.len = base.wrapping_add(wp);
}

impl heme_csv_lib::QuotedSink for TsvSink {
fn accepts_quoted(&self) -> bool {
self.in_opts.quote == self.out_opts.quote
}
#[inline(always)]
fn next_quoted_col(&self) -> Option<u64> {
Some(self.col)
}
#[inline(always)]
fn on_quoted_field(&mut self, field: &[u8], span: heme_csv_lib::FieldSpan, need_quotes: bool) {
let c = self.col;
let flen = field.len() as u64;
if c == 0 {
self.row_out_save = self.out.len;
if flen == 0 {
self.first_empty = true;
self.col = 1;
return;
}
}
let simple = !matches!(span.quoting, heme_csv_lib::Quoting::Escaped) && !(need_quotes && matches!(span.quoting, heme_csv_lib::Quoting::Quoted) && has_any(field, 10, 10, 10)) && !self.chunk_has_tab && !(c == 0 && matches!(self.out.comment, Some(_)));
if simple {
let base = self.out.len;
if c > 0 {
self.out.ensure(flen.wrapping_add(1));
let dst = &mut self.out.b[base as usize..base.wrapping_add(flen).wrapping_add(1) as usize];
dst[0] = 9;
if flen > 0 {
let _ = copy_into(dst, 1, field, 0, flen);
}
self.out.len = base.wrapping_add(flen).wrapping_add(1);
} else {
self.out.ensure(flen);
let dst = &mut self.out.b[base as usize..base.wrapping_add(flen) as usize];
let _ = copy_into(dst, 0, field, 0, flen);
self.out.len = base.wrapping_add(flen);
}
} else {
tsv_quoted_field_slow(self, field, span, need_quotes);
}
self.col = c.wrapping_add(1);
}
#[inline(always)]
fn on_quoted_row(&mut self, _raw: &[u8], _has_quote: bool, row: heme_csv_lib::Row) {
if !(row.fields == 1 && self.first_empty) {
self.out.push_byte(10);
self.col = 0;
self.first_empty = false;
} else {
heme_csv_lib::FieldSink::on_row(self, row);
}
}
fn rollback_row(&mut self) {
if self.col > 0 {
self.out.len = self.row_out_save;
}
self.col = 0;
self.first_empty = false;
}
}

impl heme_csv_lib::FieldSink for TsvSink {
#[inline]
fn unescape(&self) -> bool {
self.in_opts.quote != self.out_opts.quote
}
fn on_field(&mut self, field: &[u8], _opts: heme_csv_lib::Options, span: heme_csv_lib::FieldSpan) {
if self.col == 0 {
if field.is_empty() {
self.first_empty = true;
self.col = 1;
return;
}
{ let col = self.col; let in_opts = self.in_opts; let out_opts = self.out_opts; write_field_for(&mut self.out, col, field, span.quoting, in_opts, out_opts) };
self.col = 1;
return;
}
if matches!(span.quoting, heme_csv_lib::Quoting::Plain) && self.in_opts.delimiter != 9 && self.in_opts.quote == self.out_opts.quote {
if !plain_needs_quotes(field, self.in_opts, self.out_opts) {
self.out.push_byte(9);
self.out.append(field, 0, field.len() as u64);
self.col += 1;
return;
}
}
self.out.push_byte(9);
{ let col = self.col; let in_opts = self.in_opts; let out_opts = self.out_opts; write_field_for(&mut self.out, col, field, span.quoting, in_opts, out_opts) };
self.col += 1;
}
fn on_row(&mut self, row: heme_csv_lib::Row) {
if row.fields == 1 && self.first_empty {
{ let qch = self.out_opts.quote; emit_empty_quoted_row(&mut self.out, qch) };
} else {
self.out.push_byte(10);
}
self.col = 0;
self.first_empty = false;
}
}

/// Streaming `FieldSink` for `slice --start N --len M`: skips rows outside the window with a
/// single branch while `StreamReader` validates full CSV syntax across the entire input.
#[derive(Debug)]
pub(crate) struct SliceSink {
pub out: Out,
pub opts: heme_csv_lib::Options,
pub rows: u64,
pub start: u64,
pub len: Option<u64>,
pub in_win: bool,
pub col: u64,
pub first_empty: bool,
}

pub fn slice_sink(opts: heme_csv_lib::Options, start: u64, len: Option<u64>, out: Out) -> SliceSink {
SliceSink { out, opts, rows: 0, start, len, in_win: in_window(0, start, len), col: 0, first_empty: false }
}

impl heme_csv_lib::FieldSink for SliceSink {
#[inline]
fn unescape(&self) -> bool {
false
}
fn on_field(&mut self, field: &[u8], _opts: heme_csv_lib::Options, span: heme_csv_lib::FieldSpan) {
if !self.in_win {
return;
}
if self.col == 0 {
if field.is_empty() {
self.first_empty = true;
self.col = 1;
return;
}
} else {
{ let x = self.opts.delimiter; self.out.push_byte(x) };
}
{ let col = self.col; let in_opts = self.opts; let out_opts = self.opts; write_field_for(&mut self.out, col, field, span.quoting, in_opts, out_opts) };
self.col += 1;
}
fn on_row(&mut self, row: heme_csv_lib::Row) {
if self.in_win {
if row.fields == 1 && self.first_empty {
{ let qch = self.opts.quote; emit_empty_quoted_row(&mut self.out, qch) };
} else {
self.out.push_byte(10);
}
self.col = 0;
self.first_empty = false;
}
self.rows += 1;
self.in_win = in_window(self.rows, self.start, self.len);
}
}

impl heme_csv_lib::PlainSink for SliceSink {
fn accepts(&self) -> bool {
true
}
#[inline(always)]
fn next_column(&self) -> Option<u64> {
None
}
fn on_plain_field(&mut self, _field: &[u8]) {
}
#[inline(always)]
fn on_plain_row(&mut self, raw: &[u8], _row: heme_csv_lib::Row) {
if self.in_win {
self.out.append(raw, 0, raw.len() as u64);
}
self.rows += 1;
self.in_win = in_window(self.rows, self.start, self.len);
}
}

impl heme_csv_lib::QuotedSink for SliceSink {
fn accepts_quoted(&self) -> bool {
true
}
#[inline(always)]
fn next_quoted_col(&self) -> Option<u64> {
None
}
fn on_quoted_field(&mut self, _field: &[u8], _span: heme_csv_lib::FieldSpan, _need_quotes: bool) {
}
#[inline(always)]
fn on_quoted_row(&mut self, raw: &[u8], has_quote: bool, _row: heme_csv_lib::Row) {
if self.in_win {
if !has_quote && !needs_comment_guard(self.out.comment, 0, raw) {
self.out.append(raw, 0, raw.len() as u64);
} else {
{ let opts = self.opts; emit_normalized_lf_row(&mut self.out, raw, opts) };
}
}
self.rows += 1;
self.in_win = in_window(self.rows, self.start, self.len);
}
fn rollback_row(&mut self) {
self.col = 0;
self.first_empty = false;
}
}

/// Streaming `FieldSink` for `select COLS`: emits strictly-increasing selections zero-copy directly
/// into `out`. Reordered/repeated plans retain one span per unique column. Only
/// the general parser (split rows, CR, comments) needs to own the selected bytes.
#[derive(Debug)]
pub(crate) struct SelectSink {
pub out: Out,
pub opts: heme_csv_lib::Options,
pub cols: Vec<u64>,
pub uniq: Vec<u64>,
pub remap: Vec<u64>,
pub ordered_unique: bool,
pub col: u64,
pub emitted: u64,
pub first_empty: bool,
pub row_out_start: u64,
pub next_ui: u64,
pub row_buf: Bytes,
pub slots: Vec<heme_csv_lib::FieldSpan>,
}

pub fn select_sink(opts: heme_csv_lib::Options, comment: Option<u8>, cols: Vec<u64>) -> SelectSink {
let mut s = SelectSink { out: record_out(comment), opts, cols: Vec::new(), uniq: Vec::new(), remap: Vec::new(), ordered_unique: true, col: 0, emitted: 0, first_empty: false, row_out_start: 0, next_ui: 0, row_buf: Bytes::new(), slots: Vec::new() };
let ordered = 'find_3: { for i in 1..cols.len() as u64 {
if cols[i as usize] <= cols[(i - 1) as usize] {
break 'find_3 false;
}
}
true
 };
s.cols = cols;
s.ordered_unique = ordered;
if !ordered {
let (uniq, remap) = build_select_plan(&s.cols);
s.uniq = uniq;
s.remap = remap;
let nuniq: u64 = s.uniq.len() as u64;
s.slots = Vec::with_capacity(nuniq as usize);
for _i in 0..nuniq {
s.slots.push(heme_csv_lib::FieldSpan { start: 0, end: 0, quoting: heme_csv_lib::Quoting::Plain });
}
}
s
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SelectionSource {
Buffered,
RawRow,
}

/// Slots are filled in increasing input order, so a ragged record is missing
/// exactly the slots after `captured`. Never consult those stale offsets.
#[inline]
pub(crate) fn emit_remapped(out: &mut Out, data: &[u8], opts: heme_csv_lib::Options, remap: &Vec<u64>, slots: &Vec<heme_csv_lib::FieldSpan>, captured: u64, source: SelectionSource) {
for i in 0..remap.len() as u64 {
if i > 0 {
out.push_byte(opts.delimiter);
}
let slot = remap[i as usize];
if slot >= captured {
continue;
}
let sp = slots[slot as usize];
match source {
SelectionSource::Buffered => write_span_for(out, i, data, sp, opts, opts),
SelectionSource::RawRow => write_verbatim_field(out, i, data, sp.start, sp.end, !matches!(sp.quoting, heme_csv_lib::Quoting::Plain), opts.quote),
}
}
out.push_byte(b'\n');
}

impl heme_csv_lib::FieldSink for SelectSink {
#[inline]
fn unescape(&self) -> bool {
false
}
fn on_field(&mut self, field: &[u8], _opts: heme_csv_lib::Options, span: heme_csv_lib::FieldSpan) {
if self.ordered_unique {
let ncols: u64 = self.cols.len() as u64;
if self.emitted < ncols && self.col == self.cols[self.emitted as usize] {
if ncols == 1 {
if field.is_empty() {
self.first_empty = true;
} else {
{ let col = self.emitted; let in_opts = self.opts; let out_opts = self.opts; write_field_for(&mut self.out, col, field, span.quoting, in_opts, out_opts) };
}
self.emitted = 1;
} else {
if self.emitted > 0 {
{ let x = self.opts.delimiter; self.out.push_byte(x) };
}
{ let col = self.emitted; let in_opts = self.opts; let out_opts = self.opts; write_field_for(&mut self.out, col, field, span.quoting, in_opts, out_opts) };
self.emitted += 1;
}
}
} else {
let nuniq: u64 = self.uniq.len() as u64;
if self.next_ui < nuniq && self.col == self.uniq[self.next_ui as usize] {
let st_off: u64 = self.row_buf.len() as u64;
rt::push_bytes(&mut self.row_buf, field);
self.slots[self.next_ui as usize] = heme_csv_lib::FieldSpan { start: st_off, end: self.row_buf.len() as u64, quoting: span.quoting };
self.next_ui += 1;
}
}
self.col += 1;
}
fn on_row(&mut self, _row: heme_csv_lib::Row) {
if self.ordered_unique {
let ncols: u64 = self.cols.len() as u64;
if ncols == 1 {
if self.emitted == 0 || self.first_empty {
{ let qch = self.opts.quote; emit_empty_quoted_row(&mut self.out, qch) };
} else {
self.out.push_byte(10);
}
} else {
let mut e: u64 = if self.emitted == 0 {
1
} else {
self.emitted
};
while e < ncols {
{ let x = self.opts.delimiter; self.out.push_byte(x) };
e += 1;
}
self.out.push_byte(10);
}
self.col = 0;
self.emitted = 0;
self.first_empty = false;
return;
}
{ let opts = self.opts; let captured = self.next_ui; emit_remapped(&mut self.out, &self.row_buf, opts, &self.remap, &self.slots, captured, SelectionSource::Buffered) };
self.row_buf.clear();
self.col = 0;
self.next_ui = 0;
}
}

/// Streaming `FieldSink` for `filter COL OP VAL`: buffers only prefix columns `0..flt_col`,
/// evaluates the predicate immediately at `flt_col`, skips all trailing columns on mismatch, and
/// emits directly to `out` on match.
#[derive(Debug)]
pub(crate) struct FilterSink {
pub out: Out,
pub opts: heme_csv_lib::Options,
pub flt_col: u64,
pub flt_op: FilterOp,
pub flt_val: Str,
pub flt_hint: QuoteHint,
pub flt_num: Option<NumVal>,
pub empty_matches: bool,
pub scratch: Bytes,
pub col: u64,
pub decided: bool,
pub matched: bool,
pub first_empty: bool,
pub row_buf: Out,
}

pub fn filter_sink(opts: heme_csv_lib::Options, comment: Option<u8>, col: u64, op: FilterOp, val: &str) -> FilterSink {
let hint = quote_hint_of(val, opts.quote);
let num = num_of_str(val);
let mut scratch = Bytes::new();
let empty_matches = field_matches_op(b"", 0, 0, false, opts, op, val, hint, num, &mut scratch);
let mut row_buf = Out::empty();
row_buf.comment = comment;
FilterSink { out: record_out(comment), opts, flt_col: col, flt_op: op, flt_val: rt::owned(&val), flt_hint: hint, flt_num: num, empty_matches, scratch, col: 0, decided: false, matched: false, first_empty: false, row_buf }
}

impl heme_csv_lib::FieldSink for FilterSink {
#[inline]
fn unescape(&self) -> bool {
false
}
fn on_field(&mut self, field: &[u8], _opts: heme_csv_lib::Options, span: heme_csv_lib::FieldSpan) {
if self.decided {
if !self.matched {
return;
}
{ let x = self.opts.delimiter; self.out.push_byte(x) };
{ let col = self.col; let in_opts = self.opts; let out_opts = self.opts; write_field_for(&mut self.out, col, field, span.quoting, in_opts, out_opts) };
self.col += 1;
return;
}
if self.col < self.flt_col {
if self.col == 0 {
if field.is_empty() {
self.first_empty = true;
} else {
{ let col = self.col; let in_opts = self.opts; let out_opts = self.opts; write_field_for(&mut self.row_buf, col, field, span.quoting, in_opts, out_opts) };
}
} else {
{ let x = self.opts.delimiter; self.row_buf.push_byte(x) };
{ let col = self.col; let in_opts = self.opts; let out_opts = self.opts; write_field_for(&mut self.row_buf, col, field, span.quoting, in_opts, out_opts) };
}
self.col += 1;
return;
}
self.decided = true;
self.matched = { let escaped = matches!(span.quoting, heme_csv_lib::Quoting::Escaped); let in_opts = self.opts; let op = self.flt_op; let hint = self.flt_hint; let want_num = self.flt_num; field_matches_op(field, 0, field.len() as u64, escaped, in_opts, op, &self.flt_val, hint, want_num, &mut self.scratch) };
if !self.matched {
self.row_buf.len = 0;
self.col += 1;
return;
}
if self.col == 0 {
if field.is_empty() {
self.first_empty = true;
} else {
{ let col = self.col; let in_opts = self.opts; let out_opts = self.opts; write_field_for(&mut self.out, col, field, span.quoting, in_opts, out_opts) };
}
} else {
{ let src = self.row_buf.view(); let len = self.row_buf.len; self.out.append(src, 0, len) };
self.row_buf.len = 0;
{ let x = self.opts.delimiter; self.out.push_byte(x) };
{ let col = self.col; let in_opts = self.opts; let out_opts = self.opts; write_field_for(&mut self.out, col, field, span.quoting, in_opts, out_opts) };
}
self.col += 1;
}
fn on_row(&mut self, row: heme_csv_lib::Row) {
if !self.decided {
if self.empty_matches {
if row.fields == 0 {
self.out.push_byte(10);
} else if row.fields == 1 && self.first_empty {
{ let qch = self.opts.quote; emit_empty_quoted_row(&mut self.out, qch) };
} else {
{ let src = self.row_buf.view(); let len = self.row_buf.len; self.out.append(src, 0, len) };
self.out.push_byte(10);
}
}
} else if self.matched {
if row.fields == 1 && self.first_empty {
{ let qch = self.opts.quote; emit_empty_quoted_row(&mut self.out, qch) };
} else {
self.out.push_byte(10);
}
}
self.col = 0;
self.decided = false;
self.matched = false;
self.first_empty = false;
self.row_buf.len = 0;
}
}

/// A complete ordered projection only needs its LF. Delegate ragged rows
/// and the single empty cell to the same padding rules as the full parser.
#[inline]
pub(crate) fn finish_projection(s: &mut SelectSink, row: heme_csv_lib::Row) {
if s.emitted == s.cols.len() as u64 && !s.first_empty {
s.out.push_byte(b'\n');
s.emitted = 0;
} else {
heme_csv_lib::FieldSink::on_row(s, row);
}
}

impl heme_csv_lib::PlainSink for SelectSink {
fn accepts(&self) -> bool {
self.ordered_unique
}
#[inline]
fn next_column(&self) -> Option<u64> {
if self.emitted < self.cols.len() as u64 {
Some(self.cols[self.emitted as usize])
} else {
None
}
}
#[inline]
fn on_plain_field(&mut self, field: &[u8]) {
if self.emitted > 0 {
{ let x = self.opts.delimiter; self.out.push_byte(x) };
}
if self.cols.len() == 1 && field.is_empty() {
self.first_empty = true;
}
self.out.append(field, 0, field.len() as u64);
self.emitted += 1;
}
#[inline]
fn on_plain_row(&mut self, _raw: &[u8], row: heme_csv_lib::Row) {
finish_projection(self, row);
}
}

pub(crate) fn filter_plain_other(op: FilterOp, field: &[u8], val: &str, want_num: Option<NumVal>, opts: heme_csv_lib::Options, hint: QuoteHint, scratch: &mut Bytes) -> bool {
if matches!(op, FilterOp::Contains) {
let m = val.len() as u64;
if m == 0 {
return true;
}
if (field.len() as u64) < m {
return false;
}
let b0 = val.as_bytes()[0];
if m == 1 {
return has_any(field, b0, b0, b0);
}
if !has_any(field, b0, b0, b0) {
return false;
}
return rt::bytes::find(field, 0, field.len() as u64, val.as_bytes()) < field.len() as u64;
}
if let Some(want) = want_num {
let Some(x) = parse_num_range(field, 0, field.len() as u64) else {
return false;
};
let ord = cmp_num(x, want);
return match op {
FilterOp::Gt => ord > 0,
FilterOp::Ge => ord >= 0,
FilterOp::Lt => ord < 0,
_ => ord <= 0,
};
}
field_matches_op(field, 0, field.len() as u64, false, opts, op, val, hint, want_num, scratch)
}

impl heme_csv_lib::PlainSink for FilterSink {
fn accepts(&self) -> bool {
true
}
#[inline]
fn next_column(&self) -> Option<u64> {
Some(self.flt_col)
}
#[inline]
fn on_plain_field(&mut self, field: &[u8]) {
self.matched = match self.flt_op {
FilterOp::Eq => field.len() == self.flt_val.len() && rt::bytes::eq(field, self.flt_val.as_bytes()),
FilterOp::Ne => field.len() != self.flt_val.len() || !rt::bytes::eq(field, self.flt_val.as_bytes()),
_ => { let op = self.flt_op; let want_num = self.flt_num; let opts = self.opts; let hint = self.flt_hint; filter_plain_other(op, field, &self.flt_val, want_num, opts, hint, &mut self.scratch) },
};
}
#[inline]
fn on_plain_row(&mut self, raw: &[u8], row: heme_csv_lib::Row) {
let keep = if row.fields > self.flt_col {
self.matched
} else {
self.empty_matches
};
if keep {
self.out.append(raw, 0, raw.len() as u64);
}
}
}

impl heme_csv_lib::QuotedSink for SelectSink {
// Comment-aware reads use the record parser: only the first occurrence
// of a repeated value can need protection against the comment marker.
fn accepts_quoted(&self) -> bool {
matches!(self.out.comment, None)
}
#[inline]
fn next_quoted_col(&self) -> Option<u64> {
if !self.ordered_unique {
return if self.next_ui < self.uniq.len() as u64 {
Some(self.uniq[self.next_ui as usize])
} else {
None
};
}
if self.emitted < self.cols.len() as u64 {
Some(self.cols[self.emitted as usize])
} else {
None
}
}
#[inline(always)]
fn on_quoted_field(&mut self, field: &[u8], span: heme_csv_lib::FieldSpan, need_quotes: bool) {
if !self.ordered_unique {
self.slots[self.next_ui as usize] = if need_quotes {
span
} else {
heme_csv_lib::FieldSpan { start: span.start, end: span.end, quoting: heme_csv_lib::Quoting::Plain }
};
self.next_ui = self.next_ui.wrapping_add(1);
return;
}
let em = self.emitted;
let flen = field.len() as u64;
if em == 0 {
self.row_out_start = self.out.len;
if flen == 0 && self.cols.len() == 1 {
self.first_empty = true;
self.emitted = 1;
return;
}
}
let extra = flen.wrapping_add((if em > 0 {
1
} else {
0
})).wrapping_add((if need_quotes {
2
} else {
0
}));
let base = self.out.len;
self.out.ensure(extra);
let dst = &mut self.out.b[base as usize..base.wrapping_add(extra) as usize];
let mut wp: u64 = 0;
if em > 0 {
dst[0] = self.opts.delimiter;
wp = 1;
}
if need_quotes {
dst[wp as usize] = self.opts.quote;
wp = wp.wrapping_add(1);
}
if flen > 0 {
wp = copy_into(dst, wp, field, 0, flen);
}
if need_quotes {
dst[wp as usize] = self.opts.quote;
wp = wp.wrapping_add(1);
}
self.out.len = base.wrapping_add(wp);
self.emitted = em.wrapping_add(1);
}
#[inline]
fn on_quoted_row(&mut self, raw: &[u8], _has_quote: bool, row: heme_csv_lib::Row) {
if self.ordered_unique {
finish_projection(self, row);
} else {
{ let opts = self.opts; let captured = self.next_ui; emit_remapped(&mut self.out, raw, opts, &self.remap, &self.slots, captured, SelectionSource::RawRow) };
self.next_ui = 0;
}
}
fn rollback_row(&mut self) {
self.next_ui = 0;
if self.emitted > 0 {
self.out.len = self.row_out_start;
}
self.col = 0;
self.emitted = 0;
self.first_empty = false;
}
}

/// Single-pass normalized emitter for a complete LF-terminated row already validated by
/// `visit_quoted`, writing directly into a single `mut [u8]` slice without per-field `Out.ensure`
/// or `buf<u8>` CoW checks: strips unnecessary outer quotes while preserving escaped/delim/newline/
/// comment-protected/single-empty quotes.
pub(crate) fn emit_normalized_lf_row(out: &mut Out, raw: &[u8], opts: heme_csv_lib::Options) {
let n = raw.len() as u64;
if n == 0 {
return;
}
let d = opts.delimiter;
let q = opts.quote;
let base: u64 = out.len;
out.ensure(n.wrapping_add(2));
let dst = &mut out.b[base as usize..base.wrapping_add(n).wrapping_add(2) as usize];
let mut wp: u64 = 0;
let mut pos: u64 = 0;
if let Some(m) = out.comment && raw[0] == m {
let stop = rt::bytes::find_byte2(raw, 0, n, d, 10);
dst[0] = q;
wp = copy_into(dst, 1, raw, 0, stop);
dst[wp as usize] = q;
wp = wp.wrapping_add(1);
pos = stop;
}
while pos < n {
let qpos = rt::bytes::find_byte(raw, pos, n, q);
let run = qpos.wrapping_sub(pos);
if run > 0 {
wp = copy_into(dst, wp, raw, pos, run);
}
if qpos == n {
break;
}
let inner_start = qpos.wrapping_add(1);
let mut scan = inner_start;
let mut has_esc = false;
while scan < n {
let hit = rt::bytes::find_byte(raw, scan, n, q);
if hit.wrapping_add(1) < n && raw[hit.wrapping_add(1) as usize] == q {
has_esc = true;
scan = hit.wrapping_add(2);
} else {
scan = hit;
break;
}
}
let inner_end = scan;
let after = if scan < n {
scan.wrapping_add(1)
} else {
n
};
let flen = inner_end.wrapping_sub(inner_start);
let keep_q = has_esc || has_any(&raw[inner_start as usize..inner_end as usize], d, 10, 10) || (qpos == 0 && ((flen == 0 && after < n && raw[after as usize] == 10) || matches!(out.comment, Some(m) if flen > 0 && raw[inner_start as usize] == m)));
if keep_q {
wp = copy_into(dst, wp, raw, qpos, after.wrapping_sub(qpos));
} else if flen > 0 {
wp = copy_into(dst, wp, raw, inner_start, flen);
}
pos = after;
}
out.len = base.wrapping_add(wp);
}

impl heme_csv_lib::QuotedSink for FilterSink {
fn accepts_quoted(&self) -> bool {
true
}
#[inline]
fn next_quoted_col(&self) -> Option<u64> {
if !self.decided {
Some(self.flt_col)
} else {
None
}
}
#[inline(always)]
fn on_quoted_field(&mut self, field: &[u8], span: heme_csv_lib::FieldSpan, _need_quotes: bool) {
self.decided = true;
let escaped = matches!(span.quoting, heme_csv_lib::Quoting::Escaped);
if !escaped {
self.matched = match self.flt_op {
FilterOp::Eq => field.len() == self.flt_val.len() && rt::bytes::eq(field, self.flt_val.as_bytes()),
FilterOp::Ne => field.len() != self.flt_val.len() || !rt::bytes::eq(field, self.flt_val.as_bytes()),
FilterOp::Contains => self.flt_val.is_empty() || rt::bytes::find(field, 0, field.len() as u64, self.flt_val.as_bytes()) < field.len() as u64,
_ => { let in_opts = self.opts; let op = self.flt_op; let hint = self.flt_hint; let want_num = self.flt_num; field_matches_op(field, 0, field.len() as u64, false, in_opts, op, &self.flt_val, hint, want_num, &mut self.scratch) },
};
return;
}
self.matched = { let in_opts = self.opts; let op = self.flt_op; let hint = self.flt_hint; let want_num = self.flt_num; field_matches_op(field, 0, field.len() as u64, true, in_opts, op, &self.flt_val, hint, want_num, &mut self.scratch) };
}
#[inline(always)]
fn on_quoted_row(&mut self, raw: &[u8], has_quote: bool, _row: heme_csv_lib::Row) {
let keep = if self.decided {
self.matched
} else {
self.empty_matches
};
self.decided = false;
self.matched = false;
if !keep {
return;
}
let protect = needs_comment_guard(self.out.comment, 0, raw);
if !has_quote && !protect {
self.out.append(raw, 0, raw.len() as u64);
return;
}
{ let opts = self.opts; emit_normalized_lf_row(&mut self.out, raw, opts) }
}
fn rollback_row(&mut self) {
self.col = 0;
self.decided = false;
self.matched = false;
self.first_empty = false;
self.row_buf.len = 0;
}
}
