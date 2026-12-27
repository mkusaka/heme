//! `pkg/csv/stream_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_csv::*;
#[allow(unused_imports)]
use crate::tests_stream_cr::*;

// ---------------------------------------------------------------------------
// Unified sinks and streaming harness helpers
// ---------------------------------------------------------------------------
/// Recording sink shared with `stream_cr_tests.blood` and `csv_tests.blood`.
/// Captures delivered fields, quoting tags, row lines, rollback counts, and optional `Options` checks.
#[derive(Clone, Debug)]
pub struct RecSink {
pub do_unescape: bool,
pub rows: Vec<Vec<Vec<u8>>>,
pub quotings: Vec<Vec<Quoting>>,
pub row_lines: Vec<u64>,
pub cur_fields: Vec<Vec<u8>>,
pub cur_quotings: Vec<Quoting>,
pub on_field_calls: u64,
pub on_row_calls: u64,
pub quoted_rows: u64,
pub rollbacks: u64,
pub field_count_mismatch: bool,
pub want_opts: Option<Options>,
pub opts_mismatch: u64,
pub seen_track_true: u64,
pub seen_track_false: u64,
}

pub fn rec_sink_new(do_unescape: bool) -> RecSink {
RecSink { do_unescape, rows: Vec::new(), quotings: Vec::new(), row_lines: Vec::new(), cur_fields: Vec::new(), cur_quotings: Vec::new(), on_field_calls: 0, on_row_calls: 0, quoted_rows: 0, rollbacks: 0, field_count_mismatch: false, want_opts: None, opts_mismatch: 0, seen_track_true: 0, seen_track_false: 0 }
}

pub(crate) fn obs_sink(opts: Options) -> RecSink {
let mut s = rec_sink_new(false);
s.want_opts = Some(opts);
s
}

pub(crate) fn rec_push_field(s: &mut RecSink, field: &[u8], span: FieldSpan) {
s.on_field_calls += 1;
s.cur_fields.push(field.to_vec());
s.cur_quotings.push(span.quoting);
}

impl FieldSink for RecSink {
fn unescape(&self) -> bool {
self.do_unescape
}
fn on_field(&mut self, field: &[u8], opts: Options, span: FieldSpan) {
if opts.track_lines {
self.seen_track_true += 1;
} else {
self.seen_track_false += 1;
}
if let Some(w) = self.want_opts && opts != w {
self.opts_mismatch += 1;
}
rec_push_field(self, field, span);
}
fn on_row(&mut self, row: Row) {
self.on_row_calls += 1;
if self.cur_fields.len() as u64 != row.fields {
self.field_count_mismatch = true;
}
let mut rf: Vec<Vec<u8>> = Vec::with_capacity(self.cur_fields.len());
for field in self.cur_fields.iter() {
rf.push(field.to_vec());
}
let mut rq = Vec::with_capacity(self.cur_quotings.len());
for &q in self.cur_quotings.iter() {
rq.push(q);
}
self.rows.push(rf);
self.quotings.push(rq);
self.row_lines.push(row.line);
self.cur_fields.clear();
self.cur_quotings.clear();
}
}

impl PlainSink for RecSink {
fn accepts(&self) -> bool {
false
}
fn next_column(&self) -> Option<u64> {
None
}
fn on_plain_field(&mut self, _field: &[u8]) {
}
fn on_plain_row(&mut self, _raw: &[u8], _row: Row) {
}
}

impl QuotedSink for RecSink {
fn accepts_quoted(&self) -> bool {
!self.do_unescape
}
fn next_quoted_col(&self) -> Option<u64> {
Some(self.cur_fields.len() as u64)
}
fn on_quoted_field(&mut self, field: &[u8], span: FieldSpan, _need_quotes: bool) {
rec_push_field(self, field, span);
}
fn on_quoted_row(&mut self, _raw: &[u8], _has_quote: bool, row: Row) {
self.quoted_rows += 1;
FieldSink::on_row(self, row);
}
fn rollback_row(&mut self) {
self.rollbacks += 1;
self.cur_fields.clear();
self.cur_quotings.clear();
}
}

pub(crate) fn rec_eq(a: &RecSink, b: &RecSink) -> bool {
!a.field_count_mismatch && !b.field_count_mismatch && a.cur_fields.is_empty() && b.cur_fields.is_empty() && a.rows == b.rows && a.quotings == b.quotings && a.row_lines == b.row_lines
}

pub(crate) fn assert_obs_track(s: &RecSink, track: LineTrack, want_fields: u64, want_rows: u64) {
assert_eq!(s.opts_mismatch, 0);
assert_eq!(s.on_field_calls, want_fields);
assert_eq!(s.on_row_calls, want_rows);
if matches!(track, LineTrack::On) {
assert_eq!(s.seen_track_true, want_fields);
assert_eq!(s.seen_track_false, 0);
} else {
assert_eq!(s.seen_track_false, want_fields);
assert_eq!(s.seen_track_true, 0);
}
}

/// Unified `FieldSink` + `PlainSink` + `QuotedSink` covering column projection, `has_quote` checks, and mode routing.
#[derive(Clone, Debug)]
pub(crate) struct ProjSink {
pub(crate) route: ProjRoute,
pub(crate) log: FieldLog,
pub(crate) cols: Option<Vec<u64>>,
pub(crate) quote_flags: Vec<bool>,
pub(crate) rows: Vec<Row>,
pub(crate) field_rows: Vec<u64>,
pub(crate) field_cols: Vec<u64>,
pub(crate) fields: Vec<Vec<u8>>,
pub(crate) chunk_raw: Bytes,
pub(crate) sel_idx: u64,
pub(crate) col: u64,
pub(crate) quote_byte: u8,
pub(crate) quote_flag_mismatch: bool,
pub(crate) plain_rows: u64,
pub(crate) quoted_rows: u64,
pub(crate) fallback_rows: u64,
pub(crate) bad: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FieldLog {
Discard,
Record,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FieldDecode {
Raw,
Unescape,
}
rt::shown_piece!(FieldDecode);
impl std::fmt::Display for FieldDecode {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
FieldDecode::Raw => f.write_str("FieldDecode.Raw"),
FieldDecode::Unescape => f.write_str("FieldDecode.Unescape"),
}
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RowPull {
ScanOnly,
AlsoNextRow,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ProjRoute {
Fallback,
Plain,
Quoted,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Cols<'a> {
All,
Pick(&'a [u64]),
}

pub(crate) fn proj_sink(route: ProjRoute, cols: Cols<'_>, log: FieldLog) -> ProjSink {
let picked: Option<Vec<u64>> = match cols {
Cols::All => None,
Cols::Pick(xs) => Some(xs.to_vec()),
};
ProjSink { route, log, cols: picked, quote_flags: Vec::new(), rows: Vec::new(), field_rows: Vec::new(), field_cols: Vec::new(), fields: Vec::new(), chunk_raw: Bytes::new(), sel_idx: 0, col: 0, quote_byte: b'"', quote_flag_mismatch: false, plain_rows: 0, quoted_rows: 0, fallback_rows: 0, bad: false }
}

pub(crate) fn proj_want(s: &ProjSink) -> Option<u64> {
match &s.cols {
None => Some(s.col),
Some(xs) => if s.sel_idx < xs.len() as u64 {
Some(xs[s.sel_idx as usize])
} else {
None
},
}
}

impl FieldSink for ProjSink {
fn unescape(&self) -> bool {
false
}
fn on_field(&mut self, field: &[u8], _opts: Options, _span: FieldSpan) {
let c = self.col;
let want = proj_want(self);
self.col = c + 1;
if let Some(k) = want && k == c {
if matches!(self.cols, Some(_)) {
self.sel_idx += 1;
}
if matches!(self.log, FieldLog::Record) {
self.field_rows.push(self.rows.len() as u64);
self.field_cols.push(c);
self.fields.push(field.to_vec());
}
}
}
fn on_row(&mut self, row: Row) {
if self.col != row.fields {
self.bad = true;
}
self.rows.push(row);
self.col = 0;
self.sel_idx = 0;
self.fallback_rows += 1;
}
}

impl PlainSink for ProjSink {
fn accepts(&self) -> bool {
matches!(self.route, ProjRoute::Plain)
}
fn next_column(&self) -> Option<u64> {
proj_want(self)
}
fn on_plain_field(&mut self, field: &[u8]) {
let Some(c) = proj_want(self) else {
self.bad = true;
return;
};
if matches!(self.cols, Some(_)) {
self.sel_idx += 1;
}
self.col = c + 1;
if matches!(self.log, FieldLog::Record) {
self.field_rows.push(self.rows.len() as u64);
self.field_cols.push(c);
self.fields.push(field.to_vec());
}
}
fn on_plain_row(&mut self, raw: &[u8], row: Row) {
if raw.is_empty() || raw[raw.len() - 1] != b'\n' || (raw.len() == 1) != (row.fields == 0) {
self.bad = true;
}
if matches!(self.cols, None) && self.col != row.fields {
self.bad = true;
}
if matches!(self.log, FieldLog::Record) {
rt::push_bytes(&mut self.chunk_raw, raw);
}
self.rows.push(row);
self.col = 0;
self.sel_idx = 0;
self.plain_rows += 1;
}
}

impl QuotedSink for ProjSink {
fn accepts_quoted(&self) -> bool {
matches!(self.route, ProjRoute::Quoted)
}
fn next_quoted_col(&self) -> Option<u64> {
proj_want(self)
}
fn on_quoted_field(&mut self, _field: &[u8], _span: FieldSpan, _need_quotes: bool) {
}
fn on_quoted_row(&mut self, raw: &[u8], has_quote: bool, row: Row) {
if has_quote != (rt::bytes::find_byte(raw, 0, raw.len() as u64, self.quote_byte) < raw.len() as u64) {
self.quote_flag_mismatch = true;
}
self.quote_flags.push(has_quote);
self.quoted_rows += 1;
self.rows.push(row);
self.col = 0;
self.sel_idx = 0;
}
fn rollback_row(&mut self) {
self.col = 0;
self.sel_idx = 0;
}
}

pub(crate) fn oracle_scan(data: &[u8], opts: Options, decode: FieldDecode) -> Result<(ScanStats, RecSink), Error> {
let mut sink = rec_sink_new(matches!(decode, FieldDecode::Unescape));
let st = scan_all(data, opts, &mut sink)?;
Ok((st, sink))
}

pub(crate) fn drain_next_rows(r: &mut StreamReader, spans: &mut Vec<FieldSpan>, sink: &mut RecSink, sc: &mut Bytes, opts: Options, decode: FieldDecode) -> Result<(u64, u64, bool), Error> {
let do_unescape = matches!(decode, FieldDecode::Unescape);
let mut rows: u64 = 0;
let mut fields: u64 = 0;
loop {
match r.next_row(spans)? {
StreamStep::Row(row) => {
let view = r.buffer();
for &sp in spans.iter() {
if do_unescape && matches!(sp.quoting, Quoting::Escaped) {
unescape_into(view, opts, sp.start, sp.end, sc);
sink.on_field(sc, opts, sp);
} else {
sink.on_field(&view[sp.start as usize..sp.end as usize], opts, sp);
}
}
FieldSink::on_row(sink, row);
rows += 1;
fields += row.fields;
},
StreamStep::NeedMore => return Ok((rows, fields, false)),
StreamStep::Eof => return Ok((rows, fields, true)),
}
}
}

pub(crate) fn stream_pull_next_row(data: &[u8], chunk_sz: u64, opts: Options, decode: FieldDecode) -> Result<(ScanStats, RecSink), Error> {
let mut r = StreamReader::new(opts);
let mut spans: Vec<FieldSpan> = Vec::new();
let mut sink = rec_sink_new(matches!(decode, FieldDecode::Unescape));
let mut sc = Bytes::new();
let mut pos: u64 = 0;
let mut rows: u64 = 0;
let mut fields: u64 = 0;
loop {
if pos < data.len() as u64 {
let take = (data.len() as u64 - pos).min(chunk_sz);
r.feed(&data[pos as usize..(pos + take) as usize]);
pos += take;
} else {
r.finish();
}
let (dr, df, eof) = drain_next_rows(&mut r, &mut spans, &mut sink, &mut sc, opts, decode)?;
rows += dr;
fields += df;
if eof {
assert_eq!(r.consumed_bytes(), data.len() as u64);
assert_eq!(r.buffered_bytes(), 0);
return Ok((ScanStats { rows, fields, line: r.line() }, sink));
}
}
}

pub(crate) fn stream_pull_scan_row(data: &[u8], chunk_sz: u64, opts: Options, decode: FieldDecode) -> Result<(ScanStats, RecSink), Error> {
let mut r = StreamReader::new(opts);
let mut sink = rec_sink_new(matches!(decode, FieldDecode::Unescape));
let mut pos: u64 = 0;
let mut rows: u64 = 0;
let mut fields: u64 = 0;
loop {
if pos < data.len() as u64 {
let take = (data.len() as u64 - pos).min(chunk_sz);
r.feed(&data[pos as usize..(pos + take) as usize]);
pos += take;
} else {
r.finish();
}
loop {
match r.scan_row(&mut sink)? {
StreamStep::Row(row) => {
rows += 1;
fields += row.fields;
},
StreamStep::NeedMore => break,
StreamStep::Eof => {
assert_eq!(r.consumed_bytes(), data.len() as u64);
assert_eq!(r.buffered_bytes(), 0);
return Ok((ScanStats { rows, fields, line: r.line() }, sink));
},
}
}
}
}

pub(crate) fn stream_push_feed_sink(data: &[u8], chunk_sz: u64, opts: Options, decode: FieldDecode) -> Result<(ScanStats, RecSink), Error> {
let mut r = StreamReader::new(opts);
let mut sink = rec_sink_new(matches!(decode, FieldDecode::Unescape));
let mut pos: u64 = 0;
let mut rows: u64 = 0;
let mut fields: u64 = 0;
while pos < data.len() as u64 {
let take = (data.len() as u64 - pos).min(chunk_sz);
let st = r.feed_sink(&data[pos as usize..(pos + take) as usize], &mut sink)?;
rows += st.rows;
fields += st.fields;
pos += take;
}
let fin = r.finish_sink(&mut sink)?;
rows += fin.rows;
fields += fin.fields;
assert!(r.is_finished());
assert_eq!(r.consumed_bytes(), data.len() as u64);
assert_eq!(r.buffered_bytes(), 0);
Ok((ScanStats { rows, fields, line: fin.line }, sink))
}

pub(crate) fn stream_count_chunks(data: &[u8], chunk_sz: u64, opts: Options) -> Result<(u64, u64), Error> {
let mut r = StreamReader::new(opts);
let mut at: u64 = 0;
let mut n: u64 = 0;
while at < data.len() as u64 {
let end = (data.len() as u64).min(at + chunk_sz);
n += r.feed_count(&data[at as usize..end as usize])?;
at = end;
}
n += r.finish_count()?;
assert_eq!(r.consumed_bytes(), data.len() as u64);
Ok((n, r.line()))
}

pub(crate) fn assert_stream_parity_sizes(data: &[u8], opts: Options, sizes: &[u64]) -> Result<(), Error> {
let (want_u, rec_u) = oracle_scan(data, opts, FieldDecode::Unescape)?;
let (want_r, rec_r) = oracle_scan(data, opts, FieldDecode::Raw)?;
for &sz in sizes.iter() {
let (s1, r1) = stream_pull_next_row(data, sz, opts, FieldDecode::Unescape)?;
assert!(s1 == want_u);
assert!(rec_eq(&r1, &rec_u));
let (s2, r2) = stream_pull_scan_row(data, sz, opts, FieldDecode::Unescape)?;
assert!(s2 == want_u);
assert!(rec_eq(&r2, &rec_u));
let (s3, r3) = stream_push_feed_sink(data, sz, opts, FieldDecode::Unescape)?;
assert!(s3 == want_u);
assert!(rec_eq(&r3, &rec_u));
let (s4, r4) = stream_push_feed_sink(data, sz, opts, FieldDecode::Raw)?;
assert!(s4 == want_r);
assert!(rec_eq(&r4, &rec_r));
}
Ok(())
}

pub(crate) fn assert_all_stream_parity(data: &[u8], opts: Options) -> Result<(), Error> {
assert_stream_parity_sizes(data, opts, &[1, 2, 3, 7, 16, 31, 64, 1024])
}

pub(crate) fn assert_two_chunk_parity(data: &[u8], opts: Options, pull: RowPull) -> Result<(ScanStats, u64), Error> {
let also_next_row = matches!(pull, RowPull::AlsoNextRow);
let (want, want_rec) = oracle_scan(data, opts, FieldDecode::Unescape)?;
let mut spans: Vec<FieldSpan> = Vec::new();
let mut sc = Bytes::new();
let mut checked: u64 = 0;
for cut in 0..=data.len() as u64 {
let mut r = StreamReader::new(opts);
let mut s = rec_sink_new(true);
let p1 = r.feed_sink(&data[..cut as usize], &mut s)?;
assert_eq!(s.cur_fields.len() as u64, 0);
let p2 = r.feed_sink(&data[cut as usize..data.len()], &mut s)?;
let p3 = r.finish_sink(&mut s)?;
assert_eq!(p1.rows + p2.rows + p3.rows, want.rows);
assert_eq!(p1.fields + p2.fields + p3.fields, want.fields);
assert_eq!(p3.line, want.line);
assert_eq!(r.consumed_bytes(), data.len() as u64);
assert_eq!(r.buffered_bytes(), 0);
assert!(rec_eq(&s, &want_rec));
if also_next_row {
let mut rn = StreamReader::new(opts);
let mut sn = rec_sink_new(true);
rn.feed(&data[..cut as usize]);
let (_, _, e1) = drain_next_rows(&mut rn, &mut spans, &mut sn, &mut sc, opts, FieldDecode::Unescape)?;
assert!(!e1);
rn.feed(&data[cut as usize..data.len()]);
rn.finish();
let (_, _, e2) = drain_next_rows(&mut rn, &mut spans, &mut sn, &mut sc, opts, FieldDecode::Unescape)?;
assert!(e2);
assert_eq!(rn.line(), want.line);
assert!(rec_eq(&sn, &want_rec));
}
checked += 1;
}
Ok((want, checked))
}

pub(crate) fn capture_pull_err(data: &[u8], sz: u64, opts: Options) -> Option<Error> {
match 'try_12: {
let _ = match stream_pull_next_row(data, sz, opts, FieldDecode::Raw) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

pub(crate) fn capture_push_err(data: &[u8], sz: u64, opts: Options) -> Option<Error> {
match 'try_13: {
let _ = match stream_push_feed_sink(data, sz, opts, FieldDecode::Raw) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

pub(crate) fn capture_feed_err(r: &mut StreamReader, chunk: &[u8], s: &mut RecSink) -> Option<Error> {
match 'try_14: {
let _ = match r.feed_sink(chunk, s) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

pub(crate) fn capture_count_err(r: &mut StreamReader, chunk: &[u8]) -> Option<Error> {
match 'try_15: {
let _ = match r.feed_count(chunk) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

pub(crate) fn capture_scan_err(r: &mut StreamReader, s: &mut RecSink) -> Option<Error> {
match 'try_16: {
let _ = match r.scan_row(s) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

pub(crate) fn capture_finish_err(r: &mut StreamReader, s: &mut RecSink) -> Option<Error> {
match 'try_17: {
let _ = match r.finish_sink(s) { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

pub(crate) fn step_plain_parity(rp: &mut StreamReader, sp: &mut ProjSink, rf: &mut StreamReader, sf: &mut ProjSink, data: &[u8], pos: u64, take: u64) -> Result<(), Error> {
let chunk = &data[pos as usize..(pos + take) as usize];
sp.chunk_raw.clear();
let prev = sp.plain_rows;
assert!(rp.feed_projected(chunk, sp)? == rf.feed_sink(chunk, sf)?);
assert_eq!(rp.consumed_bytes(), rf.consumed_bytes());
assert_eq!(rp.buffered_bytes(), rf.buffered_bytes());
assert_eq!(rp.line(), rf.line());
if sp.plain_rows > prev {
let end = rp.consumed_bytes();
let rl = sp.chunk_raw.len() as u64;
assert!(rl > 0);
assert!(rl <= end);
assert!(&sp.chunk_raw == &data[(end - rl) as usize..end as usize]);
Ok(())
} else {
assert_eq!(sp.chunk_raw.len() as u64, 0);
Ok(())
}
}

pub(crate) fn finish_plain_parity(rp: &mut StreamReader, sp: &mut ProjSink, rf: &mut StreamReader, sf: &mut ProjSink, total_len: u64) -> Result<(), Error> {
assert!(rp.feed_projected(b"", sp)? == rf.feed_sink(b"", sf)?);
assert!(rp.finish_sink(sp)? == rf.finish_sink(sf)?);
assert!(rp.finish_sink(sp)? == rf.finish_sink(sf)?);
assert!(rp.is_finished());
assert!(rf.is_finished());
assert_eq!(rp.consumed_bytes(), total_len);
assert_eq!(rf.consumed_bytes(), total_len);
assert_eq!(rp.buffered_bytes(), 0);
assert_eq!(rf.buffered_bytes(), 0);
assert!(!sp.bad);
assert!(!sf.bad);
assert!(sp.rows == sf.rows);
assert!(sp.field_rows == sf.field_rows);
assert!(sp.field_cols == sf.field_cols);
assert!(sp.fields == sf.fields);
assert_eq!(sp.plain_rows + sp.fallback_rows, sp.rows.len() as u64);
assert_eq!(sf.plain_rows, 0);
Ok(())
}

pub(crate) fn check_plain_chunks(data: &[u8], sz: u64, opts: Options, cols: Cols<'_>, route: ProjRoute) -> Result<(u64, u64, u64), Error> {
let mut rp = StreamReader::new(opts);
let mut rf = StreamReader::new(opts);
let mut sp = proj_sink(route, cols, FieldLog::Record);
let mut sf = proj_sink(route, cols, FieldLog::Record);
let mut pos: u64 = 0;
while pos < data.len() as u64 {
let take = (data.len() as u64 - pos).min(sz);
step_plain_parity(&mut rp, &mut sp, &mut rf, &mut sf, data, pos, take)?;
pos += take;
}
finish_plain_parity(&mut rp, &mut sp, &mut rf, &mut sf, data.len() as u64)?;
Ok((sp.plain_rows, sp.fallback_rows, sp.rows.len() as u64))
}

pub(crate) fn capture_plain_and_sink_err(data: &[u8], opts: Options) -> (Option<Error>, Option<Error>) {
let mut rp = StreamReader::new(opts);
let mut sp = proj_sink(ProjRoute::Plain, Cols::All, FieldLog::Record);
let ep: Option<Error> = match 'try_19: {
let _ = match rp.feed_projected(data, &mut sp) { Ok(v) => v, Err(e) => break 'try_19 Err(e) };
let _ = match rp.finish_sink(&mut sp) { Ok(v) => v, Err(e) => break 'try_19 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
let mut rf = StreamReader::new(opts);
let mut sf = proj_sink(ProjRoute::Plain, Cols::All, FieldLog::Record);
let ef: Option<Error> = match 'try_20: {
let _ = match rf.feed_sink(data, &mut sf) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
let _ = match rf.finish_sink(&mut sf) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
(ep, ef)
}

/// Shared boundary corpus: 58..=70 B plain fields paired with quoted-multiline fields, a 300 B plain field with a 302 B inner (301 B decoded) quoted-multiline field, and two 90-col rows.
pub(crate) fn build_boundary_stream() -> Bytes {
let mut data = Bytes::with_capacity(8192);
for pad in 58..=70u64 {
push_rep(&mut data, b'p', pad);
rt::push_bytes(&mut data, ",\"".as_bytes());
for j in 0..pad {
if j == pad / 2 {
rt::push_bytes(&mut data, "\"\"\r\n".as_bytes());
} else {
rt::push_byte(&mut data, b'q');
}
}
rt::push_bytes(&mut data, "\",end\r\n".as_bytes());
}
push_rep(&mut data, b'A', 300);
rt::push_bytes(&mut data, ",\"".as_bytes());
for m in 0u64..300 {
if m == 63 {
rt::push_bytes(&mut data, "\r\n".as_bytes());
} else if m == 127 {
rt::push_bytes(&mut data, "\"\"".as_bytes());
} else if m == 191 {
rt::push_byte(&mut data, b'\r');
} else {
rt::push_byte(&mut data, b'B');
}
}
rt::push_bytes(&mut data, "\",z\n".as_bytes());
for c in 0..90u64 {
if c > 0 {
rt::push_byte(&mut data, b',');
}
if (c % 5) == 0 {
rt::push_bytes(&mut data, "\"v\"\"".as_bytes());
rt::bytes::bytes_::push_u64(&mut data, c);
rt::push_byte(&mut data, b'"');
} else {
rt::bytes::bytes_::push_u64(&mut data, c);
}
}
rt::push_bytes(&mut data, "\n\n\"narrow\",\"esc\"\"1\"\r\n".as_bytes());
for c in 0..90u64 {
if c > 0 {
rt::push_byte(&mut data, b',');
}
rt::push_byte(&mut data, b'w');
rt::bytes::bytes_::push_u64(&mut data, c);
}
rt::push_byte(&mut data, b'\n');
data
}

/// Exercise `StreamState` inline -> spill (65 fields) -> clear -> inline -> spill transitions.
pub(crate) fn stream_state_spill_ok() -> bool {
let mut st = stream_state_new();
for i in 0..65u64 {
stream_state_push(&mut st, FieldSpan { start: i, end: i + 1, quoting: if i == 64 {
Quoting::Quoted
} else {
Quoting::Plain
} });
}
if !st.spilled || st.spill.len() != 65 || st.all_plain {
return false;
}
stream_state_clear(&mut st);
if st.spilled || st.len != 0 || !st.spill.is_empty() || !st.all_plain {
return false;
}
stream_state_push(&mut st, FieldSpan { start: 10, end: 12, quoting: Quoting::Plain });
stream_state_push(&mut st, FieldSpan { start: 13, end: 15, quoting: Quoting::Plain });
if st.spilled || st.len != 2 || !st.spill.is_empty() {
return false;
}
for i in 2..65u64 {
stream_state_push(&mut st, FieldSpan { start: i * 10, end: i * 10 + 1, quoting: Quoting::Plain });
}
st.spilled && st.spill.len() == 65 && st.span(0) == (FieldSpan { start: 10, end: 12, quoting: Quoting::Plain }) && st.span(64) == (FieldSpan { start: 640, end: 641, quoting: Quoting::Plain })
}

pub(crate) static STREAM_STATE_CONST_OK: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| stream_state_spill_ok());

pub(crate) fn stream_1byte_budget(data: &[u8], opts: Options) -> Result<(ScanStats, RecSink, ScanStats, RecSink), Error> {
let _steps = rt::steps::StepBudget::new(250_000_000);
let (sp, rp) = stream_pull_next_row(data, 1, opts, FieldDecode::Unescape)?;
let (sf, rf) = stream_push_feed_sink(data, 1, opts, FieldDecode::Unescape)?;
Ok((sp, rp, sf, rf))
}

pub(crate) fn feed_count_1byte_budget(r: &mut StreamReader, data: &[u8]) -> Result<u64, Error> {
let _steps = rt::steps::StepBudget::new(1_000_000_000);
let _budget = AllocBudget::new(32);
let mut n: u64 = 0;
for i in 0..data.len() as u64 {
n += r.feed_count(&data[i as usize..(i + 1) as usize])?;
}
Ok(n)
}

pub(crate) fn feed_sink_steady_budget(r: &mut StreamReader, chunk: &[u8], reps: u64) -> Result<(u64, u64), Error> {
let _steps = rt::steps::StepBudget::new(200_000_000);
let _budget = AllocBudget::new(0);
let mut ns = NoopSink {  };
let mut rows: u64 = 0;
let mut max_carry: u64 = 0;
for _ in 0..reps {
rows += r.feed_sink(chunk, &mut ns)?.rows;
max_carry = max_carry.max(r.buffered_bytes());
}
Ok((rows, max_carry))
}

pub(crate) fn feed_amortized_budget(raw: &[u8], row_ends: &[u64], opts: Options) -> Result<(bool, bool, u64), Error> {
let _steps = rt::steps::StepBudget::new(300_000_000);
let mut r = StreamReader::new(opts);
let mut spans: Vec<FieldSpan> = Vec::new();
let mut fed: u64 = 8192;
r.feed(&raw[..fed as usize]);
let mut seen: u64 = 0;
let mut saw_deferred = false;
let mut saw_nonempty = false;
while fed < raw.len() as u64 {
for _ in 0u64..4 {
match r.next_row(&mut spans)? {
StreamStep::Row(row) => {
assert_eq!(row.fields, 3);
assert_eq!(row.line, seen + 2);
assert_eq!(r.consumed_bytes(), row_ends[seen as usize]);
let buf = r.buffer();
let e0 = rt::text(&[&seen]);
let e1 = if (seen & 1) == 0 {
rt::text(&[&"v\"\",", &(seen % 17)])
} else {
rt::text(&[&"val,", &(seen % 17)])
};
assert!(&buf[spans[0].start as usize..spans[0].end as usize] == e0.as_bytes());
assert!(&buf[spans[1].start as usize..spans[1].end as usize] == e1.as_bytes());
assert!(&buf[spans[2].start as usize..spans[2].end as usize] == b"ok");
seen += 1;
},
StreamStep::NeedMore => break,
StreamStep::Eof => { assert!(false); },
}
}
let step = (raw.len() as u64 - fed).min(47);
let bl = r.buffer().len() as u64;
let bu = r.buffered_bytes();
r.feed(&raw[fed as usize..(fed + step) as usize]);
fed += step;
assert_eq!(r.buffered_bytes(), bu + step);
if r.buffer().len() as u64 > r.buffered_bytes() {
saw_deferred = true;
}
if (r.buffer().len() as u64) < bl + step && bu > 0 {
saw_nonempty = true;
}
}
while let StreamStep::Row(row) = r.next_row(&mut spans)? {
assert_eq!(row.fields, 3);
assert_eq!(row.line, seen + 2);
assert_eq!(r.consumed_bytes(), row_ends[seen as usize]);
seen += 1;
}
assert_eq!(r.consumed_bytes(), raw.len() as u64);
assert_eq!(r.buffered_bytes(), 0);
assert!(!r.buffer().is_empty());
r.feed(b"");
assert_eq!(r.buffer().len() as u64, 0);
assert_eq!(r.consumed_bytes(), raw.len() as u64);
r.finish();
assert!(matches!(r.next_row(&mut spans)?, StreamStep::Eof));
Ok((saw_deferred, saw_nonempty, seen))
}

pub(crate) const STREAM_ERR_CASES: [(&str, &str, Options, Error); 7] = [("unclosed_ml", "a,b\nc,\"unclosed\nline3", Options { delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, Error::UnclosedQuote { line: 2, offset: 7 }), ("bare_crlf", "row1,ok\r\nrow2,ba\"re,x\n", STRICT, Error::BareQuote { line: 2, offset: 17 }), ("trail_row2", "r1,r2\n\"q1\"trail,x\n", STRICT, Error::TrailingAfterQuote { line: 2, offset: 11 }), ("field_plain", "ok,12345\nnext,123456\n", Options { max_field_bytes: 5, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true }, Error::FieldTooLarge { line: 2, offset: 15 }), ("field_unclosed", "ok\n\"123456\n", Options { max_field_bytes: 5, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true }, Error::FieldTooLarge { line: 2, offset: 4 }), ("field_lenient_trail", "ok\n\"1234\"x\n", Options { max_field_bytes: 5, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true }, Error::FieldTooLarge { line: 2, offset: 4 }), ("too_many_cols", "a,b\nc,d,e\n", Options { max_fields_per_row: 2, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true }, Error::TooManyFields { line: 2, offset: 9 })];

// ---------------------------------------------------------------------------
// Parity, atomicity, errors, owned pulls, and comments
// ---------------------------------------------------------------------------
#[test]
fn streamreader_matches_scan_all_across_chunk_sizes_dialects_escapes_and_raw_bytes() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let mut tricky = Bytes::new();
rt::push_bytes(&mut tricky, "id,name,note,tags\r\n1,\"Smith, Alice\",\"line1\r\nline2\nline3\rline4\",\"a\"\"b\"\"\"\"c\"\r\n\n\r\n\r2,\"\",,\"\"\"\"\n".as_bytes());
rt::push_bytes(&mut tricky, "3,café,日本語,\"🚀,🔥\n\"\"quoted\"\"\"\r\n4,bare_cr_row,val\r5,after_bare_cr,\"\"\"\"\"\"\r\n6,trailing,empty,\n7,no_final_newline,\"end\"\"quote\"".as_bytes());
assert_all_stream_parity(&tricky, opts)?;
assert_all_stream_parity(&tricky, STRICT)?;
assert_all_stream_parity(b"a\tb\tc\r\n1\t\"x\ty\r\nz\"\t\"p\"\"q\"\n\r\n2\t\tlast", Options::tsv())?;
assert_all_stream_parity(b"h1;h2;h3\r\n'a;b';'c''d\ne';plain\r\n'';;", SEMI_SQ)?;
assert_all_stream_parity(b"a\"b,c\"d\"e\r\n\"f\"g,h\n\"i\"\"j\"k,l", opts)?;
assert_all_stream_parity(b"a,\x00\xff\xfe,\"\x00\"\"\x80\"\r\n\xc3\x28", opts)?;
let mut e1 = StreamReader::new(opts);
let mut sp: Vec<FieldSpan> = Vec::new();
let mut ns = NoopSink {  };
assert!(matches!(e1.next_row(&mut sp)?, StreamStep::NeedMore));
e1.feed(b"");
assert!(matches!(e1.next_row(&mut sp)?, StreamStep::NeedMore));
e1.finish();
assert!(matches!(e1.next_row(&mut sp)?, StreamStep::Eof));
assert!(matches!(e1.next_row(&mut sp)?, StreamStep::Eof));
assert_eq!(e1.line(), 1);
assert_eq!(e1.consumed_bytes(), 0);
let mut e2 = StreamReader::new(opts);
assert!(e2.finish_sink(&mut ns)? == (ScanStats { rows: 0, fields: 0, line: 1 }));
assert!(e2.finish_sink(&mut ns)? == (ScanStats { rows: 0, fields: 0, line: 1 }));
assert_all_stream_parity(b"\"\"\n\"\",,\"\"\r\n", Options { max_field_bytes: 0, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true })?;
assert_all_stream_parity(b"a,\"b\"\"c\",d\r\n1,2,3\n", Options { max_field_bytes: u64::MAX, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true })?;
assert_all_stream_parity(b"\n\r\n\r", Options { max_fields_per_row: 0, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true })?;
let mut big = Bytes::with_capacity(12000);
for col in 0..80u64 {
if col > 0 {
rt::push_byte(&mut big, b',');
}
rt::push_byte(&mut big, b'c');
rt::bytes::bytes_::push_u64(&mut big, col);
}
rt::push_bytes(&mut big, "\r\n\"head\"\"".as_bytes());
for k in 0u64..5000 {
rt::push_bytes(&mut big, (if (k % 137) == 0 {
"\"\""
} else {
"x"
}).as_bytes());
}
rt::push_bytes(&mut big, "\",tail\nshort,row".as_bytes());
assert_all_stream_parity(&big, opts)?;
let (cw, _) = assert_two_chunk_parity(b"a;'';b\r'c;d';'e''f'\r\n'g\r\nh\n#i';;\n\r\n'j'''", SEMI_SQ_STRICT, RowPull::ScanOnly)?;
assert!(cw == (ScanStats { rows: 5, fields: 9, line: 7 }));
let (_, n1) = assert_two_chunk_parity(b"a\r\nb", Options { delimiter: b'\n', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, RowPull::ScanOnly)?;
let (_, n2) = assert_two_chunk_parity(b"a\r\nb", Options { quote: b'\n', delimiter: b',', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, RowPull::ScanOnly)?;
assert_eq!(n1 + n2, 10);
Ok(())
});
}

#[test]
fn streamreader_matches_scan_all_on_seeded_multi_block_buffers_and_random_splits() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let configs: [Options; 4] = [Options::rfc4180(), STRICT, Options::tsv(), SEMI_SQ_STRICT];
for _ in 0u64..20 {
let opts = configs[t.pick(configs.len() as u64) as usize];
let mut b = Bytes::with_capacity(1536);
for ri in 0..t.uint_span(1, 28) {
for c in 0..t.pick(7) {
if c > 0 {
rt::push_byte(&mut b, opts.delimiter);
}
let k = t.pick(5);
if k == 0 {
for j in 0..t.pick(18) {
rt::push_byte(&mut b, (b'a' + ((j + ri) % 26) as u8));
}
} else if k == 1 {
rt::push_byte(&mut b, opts.quote);
rt::push_byte(&mut b, b'q');
rt::push_byte(&mut b, opts.delimiter);
if t.bool() {
rt::push_byte(&mut b, opts.quote);
rt::push_byte(&mut b, opts.quote);
}
if t.bool() {
rt::push_bytes(&mut b, "\r\n".as_bytes());
}
rt::push_bytes(&mut b, "end".as_bytes());
rt::push_byte(&mut b, opts.quote);
} else if k == 2 {
rt::push_byte(&mut b, opts.quote);
rt::push_byte(&mut b, opts.quote);
} else if k == 3 {
rt::push_bytes(&mut b, b"\x00\xff\x80x");
} else {
rt::push_bytes(&mut b, "v_".as_bytes());
rt::bytes::bytes_::push_u64(&mut b, ri);
}
}
let nl = t.pick(3);
rt::push_bytes(&mut b, (if nl == 0 {
"\n"
} else if nl == 1 {
"\r\n"
} else {
"\r"
}).as_bytes());
}
if t.bool() {
rt::push_bytes(&mut b, "last".as_bytes());
}
let v = &b[..];
let (want, _) = oracle_scan(v, opts, FieldDecode::Unescape)?;
assert_stream_parity_sizes(v, opts, &[1, t.uint_span(2, 19), 64, (v.len() as u64).max(1)])?;
let mut rc = StreamReader::new(opts);
let mut at: u64 = 0;
let mut cnt: u64 = 0;
while at < v.len() as u64 {
let step = (v.len() as u64 - at).min(t.uint_span(1, 37));
cnt += rc.feed_count(&v[at as usize..(at + step) as usize])?;
at += step;
}
assert_eq!(cnt + rc.finish_count()?, want.rows);
assert_eq!(rc.consumed_bytes(), v.len() as u64);
assert_eq!(rc.line(), want.line);
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn streamreader_emits_zero_premature_callbacks_and_handles_surgical_splits_and_interleaving() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let mut r1 = StreamReader::new(opts);
let mut s1 = rec_sink_new(true);
assert!(r1.feed_sink(b"alpha,beta,\"gamma", &mut s1)? == (ScanStats { rows: 0, fields: 0, line: 1 }));
assert_eq!(s1.on_field_calls, 0);
assert_eq!(s1.on_row_calls, 0);
assert_eq!(r1.buffered_bytes(), 17);
assert!(r1.feed_sink(b"\"\"delta\"\n", &mut s1)? == (ScanStats { rows: 1, fields: 3, line: 2 }));
assert_eq!(s1.on_field_calls, 3);
assert_eq!(s1.on_row_calls, 1);
assert_eq!(r1.buffered_bytes(), 0);
let mut r2 = StreamReader::new(opts);
let mut s2 = rec_sink_new(true);
r2.feed(b"alpha,beta,\"gamma");
assert!(matches!(r2.scan_row(&mut s2)?, StreamStep::NeedMore));
assert_eq!(s2.on_field_calls, 0);
assert_eq!(s2.on_row_calls, 0);
r2.feed(b"\"\"delta\"\n");
assert!(matches!(r2.scan_row(&mut s2)?, StreamStep::Row(_)));
assert_eq!(s2.on_field_calls, 3);
assert_eq!(s2.on_row_calls, 1);
assert!(matches!(r2.scan_row(&mut s2)?, StreamStep::NeedMore));
r2.finish();
assert!(matches!(r2.scan_row(&mut s2)?, StreamStep::Eof));
let _ = assert_two_chunk_parity(b"a,b\r\n\"c\"\"d\",e\r\r\n\"f\r\ng\"\r\"h\"\"i\"", opts, RowPull::AlsoNextRow)?;
let mut ri = StreamReader::new(opts);
let mut si = rec_sink_new(true);
let mut spans: Vec<FieldSpan> = Vec::new();
ri.feed(b"a,b\n1,2\r\n\"hel");
ri.feed(b"lo\nwor");
let d1 = ri.drain_sink(&mut si)?;
assert_eq!(d1.rows, 2);
assert_eq!(d1.fields, 4);
assert_eq!(ri.line(), 3);
assert_eq!(si.rows.len() as u64, 2);
assert_eq!(ri.buffered_bytes(), 10);
ri.feed(b"ld\",3\r\n4,5");
let StreamStep::Row(row) = ri.next_row(&mut spans)? else {
assert!(false);
return Ok(());
};
assert_eq!(row.fields, 2);
assert_eq!(row.line, 5);
assert_eq!(spans.len() as u64, 2);
assert!(matches!(spans[0].quoting, Quoting::Quoted));
assert!(matches!(ri.next_row(&mut spans)?, StreamStep::NeedMore));
let d2 = ri.feed_sink(b",6\n7,8", &mut si)?;
let d3 = ri.finish_sink(&mut si)?;
assert!(d2 == (ScanStats { rows: 1, fields: 3, line: 6 }));
assert!(d3 == (ScanStats { rows: 1, fields: 2, line: 6 }));
assert_eq!(si.rows.len() as u64, 4);
let mut rm = StreamReader::new(opts);
let mut body = rec_sink_new(true);
rm.feed(b"h1,h2,h3\r\n1,\"a,b\",");
assert!(matches!(rm.next_row(&mut spans)?, StreamStep::Row(_)));
assert_eq!(spans.len() as u64, 3);
assert_eq!(rm.line(), 2);
let m1 = rm.drain_sink(&mut body)?;
let m2 = rm.feed_sink(b"\"c\"\"d\"\n2,e,f\r\n3,g,h", &mut body)?;
let m3 = rm.finish_sink(&mut body)?;
assert_eq!(m1.rows + m2.rows + m3.rows, 3);
assert_eq!(m1.fields + m2.fields + m3.fields, 9);
assert_eq!(m3.line, 4);
assert_eq!(body.row_lines[0], 3);
assert_eq!(body.row_lines[2], 4);
let mut cur = Cursor::new(0, 1);
let cerr: Option<Error> = match 'try_40: {
let _ = match cur.next_row(b"first,\"open", opts, &mut spans) { Ok(v) => v, Err(e) => break 'try_40 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(cerr == (Some(Error::UnclosedQuote { line: 1, offset: 7 })));
assert_eq!(spans.len() as u64, 0);
assert_eq!(cur.at, 0);
Ok(())
});
}

#[test]
fn streamreader_preserves_exact_error_variants_and_global_coordinates_across_chunk_sizes_and_splits() {
rt::testing::check(|| {
for (label, data, opts, want) in STREAM_ERR_CASES.iter() {
let w: Option<Error> = Some(*want);
assert!(scan_all_error(data.as_bytes(), *opts) == w, "{}", rt::text(&[&label, &": whole"]));
for &sz in [1u64, 2, 3, 7, 64].iter() {
assert!(capture_pull_err(data.as_bytes(), sz, *opts) == w, "{}", rt::text(&[&label, &": pull sz=", &sz]));
assert!(capture_push_err(data.as_bytes(), sz, *opts) == w, "{}", rt::text(&[&label, &": push sz=", &sz]));
}
}
let mut noop = NoopSink {  };
let mut s = rec_sink_new(false);
let mut r = StreamReader::new(Options { max_field_bytes: 5, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true });
let _ = r.feed_sink(b"ok\n\"12345", &mut noop)?;
assert!(capture_feed_err(&mut r, b"6", &mut s) == (Some(Error::FieldTooLarge { line: 2, offset: 4 })));
let dq_opts = Options { delimiter: b';', quote: b'\'', max_field_bytes: 4, strict_quotes: false, max_fields_per_row: 65_536, track_lines: true };
let dq: &[u8] = b"ok\r\n'abcd''";
for cut in 5..dq.len() as u64 {
let mut rd = StreamReader::new(dq_opts);
let _ = rd.feed_sink(&dq[..cut as usize], &mut noop)?;
assert!(capture_feed_err(&mut rd, &dq[cut as usize..dq.len()], &mut s) == (Some(Error::FieldTooLarge { line: 2, offset: 5 })));
}
let inp: &[u8] = b"a,b\n\"multi\nline\",c\nok,\"quoted\"bad\n";
let mut rn = StreamReader::new(STRICT_LAZY);
let mut spans: Vec<FieldSpan> = Vec::new();
rn.feed(&inp[..19]);
assert!(matches!(rn.next_row(&mut spans)?, StreamStep::Row(Row { fields: 2, line: 2, .. })));
assert!(matches!(rn.next_row(&mut spans)?, StreamStep::Row(Row { fields: 2, line: 4, .. })));
rn.feed(&inp[19..inp.len()]);
rn.finish();
let ne: Option<Error> = match 'try_44: {
let _ = match rn.next_row(&mut spans) { Ok(v) => v, Err(e) => break 'try_44 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(ne == scan_all_error(inp, STRICT));
assert!(ne == (Some(Error::TrailingAfterQuote { line: 4, offset: 31 })));
let corpora: [Str; 7] = [Str::lit("a,b\r\n\"c\"\"d\",e\r\n\r\nf\r"), Str::lit("\"q\r\nz\",y\r\np,q,r\r\n"), Str::lit("x,l\"m,n\r\n\"a\"\"b\",end"), Str::lit("a\rb\r\r\nc,\"d\"e\r\n"), Str::lit("\"a\nb\",\"\",\"c\r\nd\"\r\n"), Str::lit("ab\"defgh\r\n"), Str::lit("abcd\"fgh\r\n")];
let cap_opts: [Options; 4] = [Options { max_field_bytes: 6, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true }, Options { max_fields_per_row: 3, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true }, Options { max_field_bytes: 5, max_fields_per_row: 2, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true }, Options { strict_quotes: true, max_field_bytes: 4, delimiter: b',', quote: b'"', max_fields_per_row: 65_536, track_lines: true }];
for &o in cap_opts.iter() {
for c in corpora.iter() {
let bad = scan_all_error(c.as_bytes(), o);
if matches!(bad, None) {
assert_all_stream_parity(c.as_bytes(), o)?;
} else {
for sz in 1..c.len() as u64 {
assert!(capture_pull_err(c.as_bytes(), sz, o) == bad);
assert!(capture_push_err(c.as_bytes(), sz, o) == bad);
}
}
}
}
let cdata: &[u8] = b"key,value\r\n1,\"first\r\nsecond\"\r2,\"x\"\"y\"\n\n3,tail,";
for sz in 1..cdata.len() as u64 {
let (n, ln) = stream_count_chunks(cdata, sz, STRICT)?;
assert_eq!(n, 5);
assert_eq!(ln, 6);
}
let mut rb = StreamReader::new(STRICT);
assert_eq!(rb.feed_count(b"a,b\r\n\"one\r")?, 1);
assert!(capture_count_err(&mut rb, b"\ntwo\",b\nx\"y\n") == (Some(Error::BareQuote { line: 4, offset: 20 })));
// feed_carry clears probe_active before finish_cold_step error so next_row reports the same error.
let mut rp = StreamReader::new(STRICT);
let _ = rp.feed_sink(b"\"a", &mut noop)?;
let e1 = capture_feed_err(&mut rp, b"\"x", &mut s);
let e2: Option<Error> = match 'try_49: {
let _ = match rp.next_row(&mut spans) { Ok(v) => v, Err(e) => break 'try_49 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(e1 == (Some(Error::TrailingAfterQuote { line: 1, offset: 4 })));
assert!(e2 == e1);
Ok(())
});
}

#[test]
fn owned_pulls_preserve_earlier_records_across_needmore_real_compaction_and_finish() {
rt::testing::check(|| {
let mut r = StreamReader::new(SEMI_SQ);
let mut rec = OwnedRecord::new();
let mut out = Bytes::new();
r.feed(b"'a,b';'x''y'\r\n'left");
assert!(matches!(r.next_record(&mut rec)?, StreamStep::Row(Row { fields: 2, .. })));
assert!(rec.field(1) == b"x'y");
write_record(&mut out, &rec, Options::rfc4180());
assert!(matches!(r.next_record(&mut rec)?, StreamStep::NeedMore));
r.feed(b"\nright';'\t'\n\n''");
assert!(rec.field(0) == b"a,b");
r.finish();
while matches!(r.next_record(&mut rec)?, StreamStep::Row(_)) {
write_record(&mut out, &rec, Options::rfc4180());
}
assert!(&out == b"\"a,b\",x'y\n\"left\nright\",\t\n\n\"\"\n");
assert!(matches!(r.next_record(&mut rec)?, StreamStep::Eof));
// Trigger real amortized compaction (consumed >= 4096 B and >= half of buffer) while holding `rec`.
let mut rc = StreamReader::new(SEMI_SQ);
let mut big = Bytes::with_capacity(4300);
rt::push_bytes(&mut big, "'a,b';'".as_bytes());
push_rep(&mut big, b'x', 4200);
rt::push_bytes(&mut big, "'\r\n'tail".as_bytes());
rc.feed(&big);
assert!(matches!(rc.next_record(&mut rec)?, StreamStep::Row(Row { fields: 2, .. })));
assert!(matches!(rc.next_record(&mut rec)?, StreamStep::NeedMore));
let before_len = rc.buffer().len() as u64;
assert!(before_len > 4096);
assert!(rc.buffered_bytes() < before_len);
rc.feed(b"';'done'\n");
assert_eq!(rc.buffer().len() as u64, rc.buffered_bytes());
assert!((rc.buffer().len() as u64) < before_len);
assert!(rec.field(0) == b"a,b");
assert_eq!(rec.field(1).len() as u64, 4200);
assert_eq!(rec.field(1)[0], b'x');
assert_eq!(rec.field(1)[4199], b'x');
assert!(matches!(rc.next_record(&mut rec)?, StreamStep::Row(Row { fields: 2, .. })));
assert!(rec.field(0) == b"tail");
assert!(rec.field(1) == b"done");
rc.finish();
assert!(matches!(rc.next_record(&mut rec)?, StreamStep::Eof));
Ok(())
});
}

#[test]
fn owned_pulls_round_trip_and_re_encode_across_dialects_on_seeded_streams() {
fn run(seed: u64) -> TestResult {
let mut rec = OwnedRecord::new();
let mut t = Tape::fresh(seed);
let dialects: [Options; 3] = [Options::rfc4180(), Options::tsv(), SEMI_SQ_STRICT];
let alpha: [u8; 10] = [b',', b'\t', b';', b'"', b'\'', b'\r', b'\n', 0, 0xff, b'a'];
for _ in 0u64..24 {
let d1 = dialects[t.pick(dialects.len() as u64) as usize];
let d2 = dialects[t.pick(dialects.len() as u64) as usize];
let nrows = t.pick(8);
let mut rows: Vec<Vec<Vec<u8>>> = Vec::with_capacity(nrows as usize);
for _ in 0..nrows {
let ncols = t.pick(6);
let mut row: Vec<Vec<u8>> = Vec::with_capacity(ncols as usize);
for _ in 0..ncols {
let mut f: Vec<u8> = Vec::with_capacity(12);
for _ in 0..t.pick(12) {
f.push(alpha[t.pick(alpha.len() as u64) as usize]);
}
row.push(f);
}
rows.push(row);
}
let enc = format_rows_bytes(&rows, d1);
let ev = &enc[..];
let mut sr = StreamReader::new(d1);
let mut re = Bytes::new();
let mut at: u64 = 0;
while at < ev.len() as u64 {
let step = (ev.len() as u64 - at).min(t.uint_span(1, 13));
sr.feed(&ev[at as usize..(at + step) as usize]);
at += step;
while matches!(sr.next_record(&mut rec)?, StreamStep::Row(_)) {
write_record(&mut re, &rec, d2);
}
}
sr.finish();
while matches!(sr.next_record(&mut rec)?, StreamStep::Row(_)) {
write_record(&mut re, &rec, d2);
}
let (dec, _) = parse_all_fields(&re, d2)?;
assert!(dec == rows);
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn skip_comments_discards_huge_fragments_splits_crlf_and_keeps_markers_inside_quotes() {
rt::testing::check(|| {
let mut r = StreamReader::new(STRICT);
r.feed(b"#\"");
for _ in 0u64..128 {
assert!(!r.skip_comments(b'#'));
assert_eq!(r.buffered_bytes(), 0);
r.feed(b"not csv \"ignored\"");
}
r.feed(b"\r");
assert!(!r.skip_comments(b'#'));
assert_eq!(r.buffered_bytes(), 1);
r.feed(b"\n#second\r\"a\n#b\"\n#last");
assert!(r.skip_comments(b'#'));
assert_eq!(r.line(), 3);
let mut rec = OwnedRecord::new();
assert!(matches!(r.next_record(&mut rec)?, StreamStep::Row(_)));
assert!(rec.field(0) == b"a\n#b");
assert_eq!(r.line(), 5);
assert!(!r.skip_comments(b'#'));
r.finish();
assert!(r.skip_comments(b'#'));
assert!(matches!(r.next_record(&mut rec)?, StreamStep::Eof));
let data: &[u8] = b"#'ignored\r\n'a\r\n#b';'c''d'\r#tail'\nlast;#value\n";
let (_, reference) = oracle_scan(b"\r\n'a\r\n#b';'c''d'\r\n\nlast;#value\n", SEMI_SQ_STRICT, FieldDecode::Unescape)?;
for cut in 0..=data.len() as u64 {
let mut rr = StreamReader::new(SEMI_SQ_STRICT);
let mut s = rec_sink_new(true);
rr.feed(&data[..cut as usize]);
while rr.skip_comments(b'#') && matches!(rr.scan_row(&mut s)?, StreamStep::Row(_)) {}
rr.feed(&data[cut as usize..data.len()]);
rr.finish();
while rr.skip_comments(b'#') && matches!(rr.scan_row(&mut s)?, StreamStep::Row(_)) {}
assert_eq!(rr.consumed_bytes(), data.len() as u64);
assert_eq!(s.rows.len() as u64, 2);
assert!(s.rows[0] == reference.rows[1]);
assert!(s.rows[1] == reference.rows[3]);
assert_eq!(s.row_lines[0], reference.row_lines[1]);
assert_eq!(s.row_lines[1], reference.row_lines[3]);
}
let com: &[u8] = b"#\"ignored comment\r\n#second\na,b\n";
let mut rc = StreamReader::new(Options::rfc4180());
let mut nc: u64 = 0;
for i in 0..com.len() as u64 {
rc.feed(&com[i as usize..(i + 1) as usize]);
if rc.skip_comments(b'#') {
nc += rc.feed_count(b"")?;
}
}
rc.finish();
let _ = rc.skip_comments(b'#');
assert_eq!(nc + rc.finish_count()?, 1);
assert_eq!(rc.line(), 4);
assert_eq!(rc.consumed_bytes(), com.len() as u64);
let mut rc2 = StreamReader::new(Options::rfc4180());
rc2.feed(b"#first\r");
assert!(!rc2.skip_comments(b'#'));
rc2.feed(b"\n#second\na");
assert!(rc2.skip_comments(b'#'));
assert_eq!(rc2.feed_count(b",b")?, 0);
assert_eq!(rc2.feed_count(b",c\n")?, 1);
assert_eq!(rc2.finish_count()?, 0);
assert_eq!(rc2.line(), 4);
Ok(())
});
}

// ---------------------------------------------------------------------------
// Prefix/block counts, projection fast paths, track_lines, and budgets
// ---------------------------------------------------------------------------
#[test]
fn prefix_and_block_counts_enforce_tight_limits_caps_and_crlf_256_byte_seams() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let tight = Options { max_field_bytes: 3, max_fields_per_row: 2, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };
assert!(count_rows_prefix(b"h\r\n1,2\n\"x", 0, 1, tight, false)? == (CountResult { consumed: 7, rows: 2, line: 3 }));
let s = count_rows_prefix(b"a\rb\r", 0, 1, tight, false)?;
assert_eq!(s.consumed, 2);
assert_eq!(s.rows, 1);
let mut buf = Bytes::new();
for _ in 0u64..128 {
rt::push_bytes(&mut buf, "a,b\n".as_bytes());
}
rt::push_bytes(&mut buf, "last".as_bytes());
let mut r = StreamReader::new(STRICT);
assert_eq!(r.feed_count(&buf)?, 128);
assert_eq!(r.buffered_bytes(), 4);
assert!(capture_count_err(&mut r, b"a\nb\"c\n") == (Some(Error::BareQuote { line: 130, offset: 520 })));
let mut narrow = StreamReader::new(Options { max_fields_per_row: 128, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true });
buf.clear();
push_rep(&mut buf, b',', 128);
rt::push_byte(&mut buf, b'\n');
assert!(capture_count_err(&mut narrow, &buf) == (Some(Error::TooManyFields { line: 1, offset: 129 })));
let mut base = Bytes::with_capacity(400);
while base.len() < 340 {
rt::push_bytes(&mut base, "123,abc,99\r\n".as_bytes());
}
{
assert_eq!(count_rows(&base, opts)?, base.len() as u64 / 12);
}
rt::push_bytes(&mut base, "x,y".as_bytes());
assert_eq!(count_rows(&base, opts)?, base.len() as u64 / 12 + 1);
let mut b256 = Bytes::with_capacity(300);
while b256.len() < 244 {
rt::push_bytes(&mut b256, "ab,cd,efgh\r\n".as_bytes());
}
while b256.len() < 255 {
rt::push_byte(&mut b256, b'x');
}
rt::push_bytes(&mut b256, "\r\"q1\r\nq2\",z\r\n".as_bytes());
let (c1, a1, o1) = plain_count_crlf_prefix(&b256, b'"');
assert!(!o1);
assert_eq!(c1, 252);
assert_eq!(a1, 21);
assert_eq!(count_rows(&b256, opts)?, 23);
let mut b257 = Bytes::with_capacity(360);
while b257.len() < 240 {
rt::push_bytes(&mut b257, "ab,cd,efgh\r\n".as_bytes());
}
while b257.len() < 255 {
rt::push_byte(&mut b257, b'y');
}
rt::push_bytes(&mut b257, "\r\n\"q\",w\r\n".as_bytes());
{
let (c2, a2, o2) = plain_count_crlf_prefix(&b257, b'"');
assert!(!o2);
assert_eq!(c2, 257);
assert_eq!(a2, 21);
assert_eq!(count_rows(&b257, opts)?, 22);
}
let mut extra: u64 = 0;
while b257.len() < 340 {
rt::push_bytes(&mut b257, "1,2,3\r\n".as_bytes());
extra += 1;
}
let (c3, a3, o3) = plain_count_crlf_prefix(&b257, b'"');
assert!(!o3);
assert_eq!(c3, 240);
assert_eq!(a3, 20);
assert_eq!(count_rows(&b257, opts)?, 22 + extra);
Ok(())
});
}

#[test]
fn feed_projected_plain_path_matches_feed_sink_across_seams_column_picks_and_fallbacks() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let mut b = Bytes::with_capacity(640);
rt::push_bytes(&mut b, "\nc0,c1,c2,c3,c4,c5,c6,c7\n\n,\n,,\ntrail0,trail1,\nonly\npre,".as_bytes());
{ let ch = b'w'; push_rep(&mut b, ch, 72) };
rt::push_bytes(&mut b, ",mid,".as_bytes());
{ let ch = b'm'; push_rep(&mut b, ch, 66) };
rt::push_bytes(&mut b, ",post,z\n".as_bytes());
for c in 0..72u64 {
if c > 0 {
rt::push_byte(&mut b, b',');
}
rt::push_byte(&mut b, b'k');
rt::bytes::bytes_::push_u64(&mut b, c);
}
rt::push_bytes(&mut b, "\n\nr0,r1,r2\ntail0,tail1,tail2,tail3".as_bytes());
let data = &b[..];
let sel_0: Vec<u64> = vec![0];
let sel_1: Vec<u64> = vec![1];
let sel_2: Vec<u64> = vec![2];
let sel_70: Vec<u64> = vec![70];
let sel_sp: Vec<u64> = vec![0, 3, 5];
let sel_wd: Vec<u64> = vec![0, 1, 64, 70];
let sel_jump: Vec<u64> = vec![0, 2, 5, 11];
let sel_02: Vec<u64> = vec![0, 2];
for &sz in [1u64, 7, 16, 17, 31, 32, 63, 64, 65, 127, 128, 129, 191, 192, 193, 256, 1024].iter() {
let (pa, fa, ta) = check_plain_chunks(data, sz, opts, Cols::All, ProjRoute::Plain)?;
let (pn, _, _) = check_plain_chunks(data, sz, opts, Cols::Pick(&[]), ProjRoute::Plain)?;
let (p0, _, _) = check_plain_chunks(data, sz, opts, Cols::Pick(&sel_0), ProjRoute::Plain)?;
let (p2, _, _) = check_plain_chunks(data, sz, opts, Cols::Pick(&sel_2), ProjRoute::Plain)?;
let (p70, _, _) = check_plain_chunks(data, sz, opts, Cols::Pick(&sel_70), ProjRoute::Plain)?;
let (psp, _, _) = check_plain_chunks(data, sz, opts, Cols::Pick(&sel_sp), ProjRoute::Plain)?;
let (pwd, _, _) = check_plain_chunks(data, sz, opts, Cols::Pick(&sel_wd), ProjRoute::Plain)?;
if sz >= 128 {
assert!(pa > 0);
assert!(pn > 0);
assert!(p0 > 0);
assert!(p2 > 0);
assert!(p70 > 0);
assert!(psp > 0);
assert!(pwd > 0);
}
if sz == 1024 {
assert_eq!(ta, 12);
assert_eq!(pa, 11);
assert_eq!(fa, 1);
}
}
let mut term = Bytes::with_capacity(data.len() + 2);
rt::push_bytes(&mut term, data);
rt::push_bytes(&mut term, "\n\n".as_bytes());
assert!(check_plain_chunks(&term, 1024, opts, Cols::Pick(&sel_sp), ProjRoute::Plain)? == (13, 0, 13));
assert!(check_plain_chunks(data, 1024, LAZY, Cols::All, ProjRoute::Plain)? == (11, 1, 12));
let mut semi = Bytes::new();
for i in 0..16u64 {
rt::push_bytes(&mut semi, "a;".as_bytes());
rt::bytes::bytes_::push_u64(&mut semi, i);
rt::push_bytes(&mut semi, ";b;c;d\n".as_bytes());
}
rt::push_bytes(&mut semi, "last;row".as_bytes());
assert!(check_plain_chunks(&semi, 512, SEMI_SQ, Cols::Pick(&sel_sp), ProjRoute::Plain)? == (16, 1, 17));
let mut tsv = Bytes::new();
for i in 0..16u64 {
rt::push_bytes(&mut tsv, "x\t".as_bytes());
rt::bytes::bytes_::push_u64(&mut tsv, i);
rt::push_bytes(&mut tsv, "\ty\tz\n".as_bytes());
}
assert!(check_plain_chunks(&tsv, 512, Options::tsv(), Cols::Pick(&sel_2), ProjRoute::Plain)? == (16, 0, 16));
for pad in 0..80u64 {
let mut pb = Bytes::with_capacity(384);
push_rep(&mut pb, b'p', pad);
rt::push_bytes(&mut pb, ",c1,c2\n\n,a,,b,\nv0,v1,v2,v3,v4,v5,v6,v7,v8,v9,v10,v11\n".as_bytes());
push_rep(&mut pb, b'q', 70);
rt::push_bytes(&mut pb, ",after\n\nend0,end1,end2".as_bytes());
assert!(check_plain_chunks(&pb, 1024, opts, Cols::All, ProjRoute::Plain)? == (6, 1, 7));
assert_eq!(check_plain_chunks(&pb, 1024, opts, Cols::Pick(&[]), ProjRoute::Plain)?.0, 6);
assert_eq!(check_plain_chunks(&pb, 1024, opts, Cols::Pick(&sel_1), ProjRoute::Plain)?.0, 6);
assert_eq!(check_plain_chunks(&pb, 1024, opts, Cols::Pick(&sel_jump), ProjRoute::Plain)?.0, 6);
}
let mut lane = Bytes::new();
push_rep(&mut lane, b'a', 63);
rt::push_bytes(&mut lane, ",\n".as_bytes());
push_rep(&mut lane, b'b', 62);
rt::push_bytes(&mut lane, "\n\n".as_bytes());
push_rep(&mut lane, b'c', 62);
rt::push_bytes(&mut lane, ",x\n".as_bytes());
assert!(check_plain_chunks(&lane, 512, opts, Cols::All, ProjRoute::Plain)? == (4, 0, 4));
assert_eq!(check_plain_chunks(&lane, 512, opts, Cols::Pick(&sel_1), ProjRoute::Plain)?.0, 4);
let mut two = Bytes::new();
for i in 0..24u64 {
rt::push_bytes(&mut two, "row".as_bytes());
rt::bytes::bytes_::push_u64(&mut two, i);
rt::push_bytes(&mut two, ",alpha,beta,gamma\n".as_bytes());
}
rt::push_bytes(&mut two, "final_a,final_b,final_c".as_bytes());
let tv = &two[..];
for &cut in [63u64, 64, 65, 128, 129, 134, 140, 192, tv.len() as u64 - 10, tv.len() as u64 - 3].iter() {
let mut rp = StreamReader::new(opts);
let mut rf = StreamReader::new(opts);
let mut sp = proj_sink(ProjRoute::Plain, Cols::Pick(&sel_jump), FieldLog::Record);
let mut sf = proj_sink(ProjRoute::Plain, Cols::Pick(&sel_jump), FieldLog::Record);
step_plain_parity(&mut rp, &mut sp, &mut rf, &mut sf, tv, 0, cut)?;
step_plain_parity(&mut rp, &mut sp, &mut rf, &mut sf, tv, cut, tv.len() as u64 - cut)?;
finish_plain_parity(&mut rp, &mut sp, &mut rf, &mut sf, tv.len() as u64)?;
assert!(sp.plain_rows > 0);
}
let mut spfx = Bytes::new();
rt::push_bytes(&mut spfx, "a,b\n\nc,d,\n".as_bytes());
push_rep(&mut spfx, b'x', 140);
assert_eq!(spfx.len() as u64, 150);
rt::push_bytes(&mut spfx, ",done\n".as_bytes());
for i in 0..12u64 {
rt::push_bytes(&mut spfx, "next".as_bytes());
rt::bytes::bytes_::push_u64(&mut spfx, i);
rt::push_bytes(&mut spfx, ",1,2,3\n".as_bytes());
}
let mut rps = StreamReader::new(opts);
let mut rfs = StreamReader::new(opts);
let mut sps = proj_sink(ProjRoute::Plain, Cols::Pick(&sel_1), FieldLog::Record);
let mut sfs = proj_sink(ProjRoute::Plain, Cols::Pick(&sel_1), FieldLog::Record);
step_plain_parity(&mut rps, &mut sps, &mut rfs, &mut sfs, &spfx, 0, 150)?;
assert_eq!(sps.plain_rows, 3);
assert_eq!(rps.buffered_bytes(), 140);
step_plain_parity(&mut rps, &mut sps, &mut rfs, &mut sfs, &spfx, 150, spfx.len() as u64 - 150)?;
assert_eq!(sps.plain_rows, 15);
assert_eq!(sps.fallback_rows, 1);
finish_plain_parity(&mut rps, &mut sps, &mut rfs, &mut sfs, spfx.len() as u64)?;
let mut plain = Bytes::new();
for i in 0..20u64 {
rt::push_byte(&mut plain, b'k');
rt::bytes::bytes_::push_u64(&mut plain, i);
rt::push_bytes(&mut plain, ",v,w\n".as_bytes());
}
let pv = &plain[..];
assert!(check_plain_chunks(pv, 512, opts, Cols::Pick(&sel_02), ProjRoute::Fallback)? == (0, 20, 20));
let mut rt1 = StreamReader::new(opts);
let mut rt2 = StreamReader::new(opts);
let mut st1 = proj_sink(ProjRoute::Plain, Cols::Pick(&sel_02), FieldLog::Record);
let mut st2 = proj_sink(ProjRoute::Plain, Cols::Pick(&sel_02), FieldLog::Record);
for &(route, wp, wf) in [(ProjRoute::Plain, 20u64, 0u64), (ProjRoute::Fallback, 20, 20), (ProjRoute::Plain, 40, 20)].iter() {
st1.route = route;
assert!(rt1.feed_projected(pv, &mut st1)? == rt2.feed_sink(pv, &mut st2)?);
assert_eq!(st1.plain_rows, wp);
assert_eq!(st1.fallback_rows, wf);
}
finish_plain_parity(&mut rt1, &mut st1, &mut rt2, &mut st2, pv.len() as u64 * 3)?;
let mut q_pfx = Bytes::new();
rt::push_bytes(&mut q_pfx, &pv[..128]);
rt::push_bytes(&mut q_pfx, "bad\"quote,x\nok,y\n".as_bytes());
let mut q_tail = Bytes::new();
rt::push_bytes(&mut q_tail, pv);
rt::push_bytes(&mut q_tail, "pending\"tail".as_bytes());
let mut cr_b = Bytes::new();
rt::push_bytes(&mut cr_b, pv);
rt::push_bytes(&mut cr_b, "crlf,row\r\nbare\rtail".as_bytes());
let mut cr_t = Bytes::new();
rt::push_bytes(&mut cr_t, pv);
rt::push_bytes(&mut cr_t, "pending\rtail".as_bytes());
let mut no_lf = Bytes::new();
push_rep(&mut no_lf, b'n', 140);
assert_eq!(check_plain_chunks(&q_pfx, 512, opts, Cols::All, ProjRoute::Plain)?.0, 0);
assert_eq!(check_plain_chunks(&q_tail, 512, opts, Cols::All, ProjRoute::Plain)?.0, 0);
assert_eq!(check_plain_chunks(&cr_b, 512, opts, Cols::All, ProjRoute::Plain)?.0, 0);
assert_eq!(check_plain_chunks(&cr_t, 512, opts, Cols::All, ProjRoute::Plain)?.0, 0);
assert!(check_plain_chunks(&no_lf, 256, opts, Cols::All, ProjRoute::Plain)? == (0, 1, 1));
let (ep1, ef1) = capture_plain_and_sink_err(&q_pfx, STRICT);
assert!(matches!(ep1, Some(Error::BareQuote { .. })));
assert!(ep1 == ef1);
let mut rsp = StreamReader::new(STRICT);
let mut rsf = StreamReader::new(STRICT);
let mut ssp = proj_sink(ProjRoute::Plain, Cols::All, FieldLog::Record);
let mut ssf = proj_sink(ProjRoute::Plain, Cols::All, FieldLog::Record);
let ip: Option<Error> = match 'try_80: {
let _ = match rsp.feed_projected(&q_tail, &mut ssp) { Ok(v) => v, Err(e) => break 'try_80 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
let ife: Option<Error> = match 'try_81: {
let _ = match rsf.feed_sink(&q_tail, &mut ssf) { Ok(v) => v, Err(e) => break 'try_81 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(matches!(ip, Some(Error::BareQuote { .. })));
assert!(ip == ife);
let cap128 = Options { max_field_bytes: 128, max_fields_per_row: 128, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };
assert!(check_plain_chunks(pv, 512, cap128, Cols::Pick(&sel_02), ProjRoute::Plain)? == (20, 0, 20));
assert!(check_plain_chunks(pv, 512, Options { max_field_bytes: 64, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536, track_lines: true }, Cols::All, ProjRoute::Plain)? == (0, 20, 20));
let mut ofb = Bytes::new();
push_rep(&mut ofb, b'a', 129);
rt::push_byte(&mut ofb, b'\n');
let mut ocb = Bytes::new();
push_rep(&mut ocb, b',', 128);
rt::push_byte(&mut ocb, b'\n');
let (ofp, off) = capture_plain_and_sink_err(&ofb, cap128);
assert!(matches!(ofp, Some(Error::FieldTooLarge { .. })));
assert!(ofp == off);
let (ocp, ocf) = capture_plain_and_sink_err(&ocb, cap128);
assert!(matches!(ocp, Some(Error::TooManyFields { .. })));
assert!(ocp == ocf);
let mut mb = Bytes::with_capacity(256);
for _ in 0u64..16 {
rt::push_bytes(&mut mb, "alpha,beta,12\n".as_bytes());
}
let routes: [(ProjRoute, u64, u64, u64); 3] = [(ProjRoute::Fallback, 0, 0, 16), (ProjRoute::Plain, 16, 0, 0), (ProjRoute::Quoted, 0, 13, 3)];
for &(route, wp, wq, wf) in routes.iter() {
let mut rm = StreamReader::new(opts);
let mut sm = proj_sink(route, Cols::Pick(&[]), FieldLog::Discard);
assert_eq!(rm.feed_projected(&mb, &mut sm)?.rows, 16);
assert_eq!(sm.plain_rows, wp);
assert_eq!(sm.quoted_rows, wq);
assert_eq!(sm.fallback_rows, wf);
}
Ok(())
});
}

#[test]
fn feed_projected_quoted_path_matches_scan_all_and_reports_exact_has_quote_flags() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let sel_1: Vec<u64> = vec![1];
for pad in 0..80u64 {
let mut b = Bytes::with_capacity(360);
{ let ch = b'p'; push_rep(&mut b, ch, pad) };
rt::push_bytes(&mut b, ",\"".as_bytes());
{ let ch = b'x'; push_rep(&mut b, ch, 60) };
rt::push_bytes(&mut b, "\"\"escaped\"\"yyy\",".as_bytes());
{ let ch = b'z'; push_rep(&mut b, ch, 70) };
rt::push_bytes(&mut b, ",\"back\"\"quote\"\nnext,row\npartial,".as_bytes());
{ let ch = b'q'; push_rep(&mut b, ch, 90) };
rt::push_byte(&mut b, b'\n');
let (want, reference) = oracle_scan(&b, opts, FieldDecode::Raw)?;
let mut r = StreamReader::new(opts);
let mut probe = rec_sink_new(false);
let st = r.feed_projected(&b, &mut probe)?;
let tail = r.finish_sink(&mut probe)?;
assert_eq!(st.rows + tail.rows, 3);
assert_eq!(st.fields + tail.fields, want.fields);
assert!(probe.quoted_rows > 0);
assert!(probe.rollbacks >= 1);
assert!(rec_eq(&probe, &reference));
}
let want_flags: [bool; 10] = [false, true, false, true, false, true, false, true, false, false];
for pad in 0..80u64 {
for &cols in [Cols::Pick(&[]), Cols::Pick(&sel_1)].iter() {
let mut b = Bytes::with_capacity(512);
{ let ch = b'p'; push_rep(&mut b, ch, pad) };
rt::push_bytes(&mut b, ",a\n\"q1\",b\nplain,c\n\"q2\",\"q3\"\n\n\"m1\nm2\",d\ne,f\n\"lead\",".as_bytes());
{ let ch = b't'; push_rep(&mut b, ch, 90) };
rt::push_bytes(&mut b, "\nclean1,x\nclean2,".as_bytes());
{ let ch = b'u'; push_rep(&mut b, ch, 70) };
rt::push_bytes(&mut b, "\ntail,\"end\"\n".as_bytes());
{ let ch = b'z'; push_rep(&mut b, ch, 70) };
rt::push_byte(&mut b, b'\n');
let mut r = StreamReader::new(opts);
let mut s = proj_sink(ProjRoute::Quoted, cols, FieldLog::Discard);
let _ = r.feed_projected(&b, &mut s)?;
let _ = r.finish_sink(&mut s)?;
assert!(!s.quote_flag_mismatch);
assert_eq!(s.rows.len() as u64, 12);
assert!(s.quoted_rows >= want_flags.len() as u64);
for i in 0..want_flags.len() as u64 {
assert!(s.quote_flags[i as usize] == want_flags[i as usize]);
}
}
}
let mut l63 = Bytes::with_capacity(192);
rt::push_byte(&mut l63, b'"');
push_rep(&mut l63, b'a', 62);
rt::push_bytes(&mut l63, "\"\nplain,row\n".as_bytes());
push_rep(&mut l63, b'z', 70);
rt::push_byte(&mut l63, b'\n');
let mut rl = StreamReader::new(opts);
let mut sl = proj_sink(ProjRoute::Quoted, Cols::Pick(&[]), FieldLog::Discard);
let _ = rl.feed_projected(&l63, &mut sl)?;
let _ = rl.finish_sink(&mut sl)?;
assert!(!sl.quote_flag_mismatch);
assert!(sl.quoted_rows >= 2);
assert!(sl.quote_flags[0]);
assert!(!sl.quote_flags[1]);
Ok(())
});
}

#[test]
fn feed_carry_feed_direct_and_scan_row_agree_on_mixed_fast_paths_and_64_byte_boundaries() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let bnd = build_boundary_stream();
assert_stream_parity_sizes(&bnd, opts, &[1, 3, 7, 16, 31, 64, 65, 127, 128, 1024])?;
let mut corpus = Bytes::with_capacity(1400);
for i in 0u64..18 {
rt::push_bytes(&mut corpus, "r,alpha,beta,123456\n".as_bytes());
if (i % 5) == 2 {
rt::push_bytes(&mut corpus, "c1,c2,c3\r\nd1,d2\re1,e2\r\n".as_bytes());
}
if (i % 7) == 3 {
rt::push_bytes(&mut corpus, "\"q\"\"a\",\"m\nn\",plain\n".as_bytes());
}
}
push_rep(&mut corpus, b'p', 140);
rt::push_bytes(&mut corpus, ",end\n".as_bytes());
let cv = &corpus[..];
let (rst, _) = oracle_scan(cv, STRICT, FieldDecode::Unescape)?;
assert_eq!(rst.rows, count_rows(cv, STRICT)?);
let csizes: [u64; 14] = [1, 2, 3, 7, 63, 64, 65, 128, 255, 256, 257, 511, 512, 513];
assert_stream_parity_sizes(cv, STRICT, &csizes)?;
for &csz in csizes.iter() {
let (cnt, _) = stream_count_chunks(cv, csz, STRICT)?;
assert_eq!(cnt, rst.rows);
}
let mut bad = Bytes::with_capacity(600);
while bad.len() < 520 {
rt::push_bytes(&mut bad, "a,b,c,d\n".as_bytes());
}
rt::push_bytes(&mut bad, "x,bad\"q,z".as_bytes());
let mut rb = StreamReader::new(STRICT);
let mut sb = rec_sink_new(true);
assert!(matches!(capture_feed_err(&mut rb, &bad, &mut sb), Some(Error::BareQuote { .. })));
Ok(())
});
}

#[test]
fn fieldsink_receives_caller_options_track_lines_with_exact_stream_lines() {
rt::testing::check(|| {
let mut big = Bytes::with_capacity(512);
for _ in 0u64..20 {
rt::push_bytes(&mut big, "row,alpha,beta,123456\n".as_bytes());
}
let bv = &big[..];
let mut sb = Bytes::with_capacity(512);
rt::push_bytes(&mut sb, "p1,p2,p3\n".as_bytes());
push_rep(&mut sb, b'x', 140);
rt::push_bytes(&mut sb, ",tail\n\"q1\nq2\",after\nmid1,mid2,mid3,mid4,mid5,mid6,mid7,mid8,mid9,mid10,mid11,mid12,mid13\nok,\"q\"bad\n".as_bytes());
let mut bs = Bytes::with_capacity(512);
rt::push_bytes(&mut bs, bv);
rt::push_bytes(&mut bs, "bad,\"unclosed".as_bytes());
let want_sr = scan_all_error(&sb, STRICT);
let want_u = scan_all_error(&bs, STRICT);
let want_b = scan_all_error(b"a,b\nok,x\"y\n", STRICT);
assert!(matches!(want_sr, Some(Error::TrailingAfterQuote { .. })));
assert!(matches!(want_u, Some(Error::UnclosedQuote { .. })));
assert!(matches!(want_b, Some(Error::BareQuote { .. })));
for &mode in [LineTrack::Off, LineTrack::On].iter() {
let track = matches!(mode, LineTrack::On);
let opts = Options { strict_quotes: true, track_lines: track, delimiter: b',', quote: b'"', max_field_bytes: 16_777_216, max_fields_per_row: 65_536 };
let mut r1 = StreamReader::new(opts);
let mut s1 = obs_sink(opts);
assert!(r1.feed_sink(b"a,b\n", &mut s1)? == (ScanStats { rows: 1, fields: 2, line: 2 }));
assert_eq!(r1.line(), 2);
assert_eq!(s1.row_lines[0], 2);
assert_obs_track(&s1, mode, 2, 1);
let mut r2 = StreamReader::new(opts);
let mut s2 = obs_sink(opts);
assert!(r2.feed_sink(b"a,b", &mut s2)? == (ScanStats { rows: 0, fields: 0, line: 1 }));
assert!(r2.feed_sink(b",c\n", &mut s2)? == (ScanStats { rows: 1, fields: 3, line: 2 }));
assert_eq!(s2.row_lines[0], 2);
assert_obs_track(&s2, mode, 3, 1);
let mut r2e = StreamReader::new(opts);
let mut s2e = obs_sink(opts);
let _ = r2e.feed_sink(b"a,b\n", &mut s2e)?;
assert!(capture_feed_err(&mut r2e, b"ok,x\"y\n", &mut s2e) == want_b);
assert_obs_track(&s2e, mode, 2, 1);
let mut r3 = StreamReader::new(opts);
let mut s3 = obs_sink(opts);
r3.feed(&sb);
r3.finish();
for &(wf, wl) in [(3u64, 2u64), (2, 3), (2, 5), (13, 6)].iter() {
let StreamStep::Row(rw) = r3.scan_row(&mut s3)? else {
assert!(false);
return Ok(());
};
assert_eq!(rw.fields, wf);
assert_eq!(rw.line, wl);
}
assert_eq!(r3.line(), 6);
assert!(capture_scan_err(&mut r3, &mut s3) == want_sr);
assert_obs_track(&s3, mode, 20, 4);
let mut r4 = StreamReader::new(opts);
let mut s4 = obs_sink(opts);
assert!(r4.feed_sink(bv, &mut s4)? == (ScanStats { rows: 20, fields: 80, line: 21 }));
assert_eq!(r4.line(), 21);
for i in 0..20u64 {
assert_eq!(s4.row_lines[i as usize], i + 2);
}
let _ = r4.feed_sink(b"bad,\"unclosed", &mut s4)?;
assert_obs_track(&s4, mode, 80, 20);
// On EOF, the direct cold step emits the preceding field "bad" before raising UnclosedQuote.
assert!(capture_finish_err(&mut r4, &mut s4) == want_u);
assert_obs_track(&s4, mode, 81, 20);
let mut s5 = obs_sink(opts);
assert!(scan_all(bv, opts, &mut s5)? == (ScanStats { rows: 20, fields: 80, line: if track {
21
} else {
0
} }));
assert_eq!(s5.row_lines[0], (if track {
2
} else {
0
}));
assert_obs_track(&s5, mode, 80, 20);
let mut cur = Cursor::new(0, 1);
let mut s6 = obs_sink(opts);
let Some(r6) = cur.scan_row(bv, opts, &mut s6)? else {
assert!(false);
return Ok(());
};
assert_eq!(r6.fields, 4);
assert_eq!(r6.line, (if track {
2
} else {
0
}));
assert_obs_track(&s6, mode, 4, 1);
}
Ok(())
});
}

#[test]
fn streamstate_spill_and_clear_behave_identically_at_compile_time_and_run_time() {
rt::testing::check(|| {
assert!((*STREAM_STATE_CONST_OK));
assert!(stream_state_spill_ok());
Ok(())
});
}

#[test]
fn streaming_stays_linear_on_1_byte_chunks_steady_carry_and_amortized_compaction() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let mut lr = Bytes::with_capacity(9000);
rt::push_byte(&mut lr, b'"');
for i in 0u64..4096 {
rt::push_byte(&mut lr, if (i % 97) == 0 {
b'\n'
} else {
b'a'
});
}
rt::push_bytes(&mut lr, "\"\n".as_bytes());
push_rep(&mut lr, b'b', 4096);
rt::push_byte(&mut lr, b'\n');
let (want_l, rec_l) = oracle_scan(&lr, opts, FieldDecode::Unescape)?;
let (sp, rp, sf, rf) = stream_1byte_budget(&lr, opts)?;
assert!(sp == want_l);
assert!(rec_eq(&rp, &rec_l));
assert!(sf == want_l);
assert!(rec_eq(&rf, &rec_l));
let bnd = build_boundary_stream();
let want_rows = count_rows(&bnd, opts)?;
let mut rs = StreamReader::with_capacity(opts, 4096);
let mut ns = NoopSink {  };
let warm = rs.feed_sink(&bnd, &mut ns)?.rows;
assert_eq!(rs.buffered_bytes(), 0);
let (steady, max_carry) = feed_sink_steady_budget(&mut rs, &bnd, 63)?;
assert_eq!(warm + steady + rs.finish_sink(&mut ns)?.rows, want_rows * 64);
assert_eq!(max_carry, 0);
let mut lp = Bytes::with_capacity(131_080);
push_rep(&mut lp, b'a', 131_072);
rt::push_bytes(&mut lp, "\ntail".as_bytes());
let mut rw = StreamReader::new(Options { max_field_bytes: 512_000, max_fields_per_row: 512_000, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true });
assert_eq!(feed_count_1byte_budget(&mut rw, &lp)?, 1);
assert_eq!(rw.finish_count()?, 1);
assert_eq!(rw.line(), 2);
assert_eq!(rw.consumed_bytes(), lp.len() as u64);
let mut dp = Bytes::with_capacity(70_010);
push_rep(&mut dp, b'b', 70_000);
rt::push_byte(&mut dp, b'\n');
let mut rd = StreamReader::new(opts);
assert_eq!(feed_count_1byte_budget(&mut rd, &dp)?, 1);
assert_eq!(rd.finish_count()?, 0);
assert_eq!(rd.line(), 2);
assert_eq!(rd.consumed_bytes(), dp.len() as u64);
let mut qb = Bytes::new();
push_rep(&mut qb, b'c', 2048);
rt::push_bytes(&mut qb, "\"\n".as_bytes());
let mut rl = StreamReader::new(opts);
assert_eq!(feed_count_1byte_budget(&mut rl, &qb)?, 1);
assert_eq!(rl.finish_count()?, 0);
let mut rsq = StreamReader::new(STRICT);
for i in 0u64..2048 {
assert_eq!(rsq.feed_count(&(&qb)[i as usize..(i + 1) as usize])?, 0);
}
assert!(capture_count_err(&mut rsq, &(&qb)[2048..2049]) == (Some(Error::BareQuote { line: 1, offset: 2049 })));
let mut crb = Bytes::new();
push_rep(&mut crb, b'd', 2048);
rt::push_bytes(&mut crb, "\r\n".as_bytes());
let mut rcr = StreamReader::new(opts);
assert_eq!(feed_count_1byte_budget(&mut rcr, &crb)?, 1);
assert_eq!(rcr.finish_count()?, 0);
assert_eq!(rcr.line(), 2);
let mut bcr = Bytes::new();
push_rep(&mut bcr, b'e', 2048);
rt::push_bytes(&mut bcr, "\rx\n".as_bytes());
let mut rbcr = StreamReader::new(opts);
assert_eq!(feed_count_1byte_budget(&mut rbcr, &bcr)?, 2);
assert_eq!(rbcr.finish_count()?, 0);
assert_eq!(rbcr.line(), 3);
let mut rt = StreamReader::new(Options { max_field_bytes: 5, max_fields_per_row: 4, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true });
assert_eq!(feed_count_1byte_budget(&mut rt, b"aa,bb,cc,dd\n")?, 1);
assert_eq!(rt.finish_count()?, 0);
let mut rm = StreamReader::new(opts);
rm.feed(b"a,b\nc,");
assert_eq!(rm.feed_count(b"d\n")?, 2);
assert_eq!(rm.finish_count()?, 0);
let mut alt = Bytes::new();
push_rep(&mut alt, b'f', 4096);
rt::push_byte(&mut alt, b'\n');
let mut ra = StreamReader::new(opts);
let mut na: u64 = 0;
for i in 0..alt.len() as u64 {
na += if (i & 1) == 0 {
ra.feed_sink(&(&alt)[i as usize..(i + 1) as usize], &mut ns)?.rows
} else {
ra.feed_count(&(&alt)[i as usize..(i + 1) as usize])?
};
}
assert_eq!(na, 1);
assert_eq!(ra.finish_count()?, 0);
let mut all = Bytes::with_capacity(65536);
let mut row_ends: Vec<u64> = Vec::new();
for i in 0..1600u64 {
rt::bytes::bytes_::push_u64(&mut all, i);
rt::push_bytes(&mut all, (if (i & 1) == 0 {
",\"v\"\","
} else {
",\"val,"
}).as_bytes());
rt::bytes::bytes_::push_u64(&mut all, i % 17);
rt::push_bytes(&mut all, (if (i & 1) == 0 {
"\",ok\r\n"
} else {
"\",ok\n"
}).as_bytes());
row_ends.push(all.len() as u64);
}
let (saw_def, saw_ne, seen) = feed_amortized_budget(&all, &row_ends, opts)?;
assert!(saw_def);
assert!(saw_ne);
assert_eq!(seen, 1600);
let mut r2 = StreamReader::new(opts);
let mut sp: Vec<FieldSpan> = Vec::new();
r2.feed(&(&all)[..8192]);
assert!(matches!(r2.next_row(&mut sp)?, StreamStep::Row(_)));
r2.feed(&(&all)[8192..8200]);
assert!(r2.buffer().len() as u64 > r2.buffered_bytes());
r2.feed(&(&all)[8200..all.len()]);
let mut sk = rec_sink_new(false);
let dr = r2.drain_sink(&mut sk)?.rows;
let fr = r2.finish_sink(&mut sk)?.rows;
assert_eq!(1 + dr + fr, 1600);
assert_eq!(r2.consumed_bytes(), all.len() as u64);
Ok(())
});
}
