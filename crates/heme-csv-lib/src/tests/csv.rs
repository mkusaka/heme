//! `pkg/csv/csv_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_stream_cr::*;
#[allow(unused_imports)]
use crate::tests_stream::*;

// ---------------------------------------------------------------------------
// Constants, unified sinks, and shared helpers
// ---------------------------------------------------------------------------
pub(crate) const FNV_INIT: u64 = 0xcbf29ce484222325;

pub(crate) const FNV_PRIME: u64 = 0x100000001b3;

pub(crate) const STRICT: Options = Options { strict_quotes: true, delimiter: b',', quote: b'"', max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true };

pub(crate) const LAZY: Options = Options { track_lines: false, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536 };

pub(crate) const STRICT_LAZY: Options = Options { strict_quotes: true, track_lines: false, delimiter: b',', quote: b'"', max_field_bytes: 16_777_216, max_fields_per_row: 65_536 };

pub(crate) const SEMI_SQ: Options = Options { delimiter: b';', quote: b'\'', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true };

pub(crate) const SEMI_SQ_STRICT: Options = Options { delimiter: b';', quote: b'\'', strict_quotes: true, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true };

pub(crate) const CAP0: Options = Options { max_field_bytes: 0, max_fields_per_row: 8, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };

pub(crate) const CAP2: Options = Options { max_field_bytes: 2, max_fields_per_row: 8, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };

pub(crate) const CAP3: Options = Options { max_field_bytes: 3, max_fields_per_row: 8, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };

pub(crate) const CAP4: Options = Options { max_field_bytes: 4, max_fields_per_row: 8, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };

pub(crate) const CAP20_LAZY: Options = Options { max_field_bytes: 20, track_lines: false, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536 };

pub(crate) const COLS0: Options = Options { max_field_bytes: 64, max_fields_per_row: 0, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };

pub(crate) const COLS1: Options = Options { max_field_bytes: 64, max_fields_per_row: 1, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };

pub(crate) const COLS2: Options = Options { max_field_bytes: 1024, max_fields_per_row: 2, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };

pub(crate) const COLS3_LAZY: Options = Options { max_fields_per_row: 3, track_lines: false, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216 };

pub(crate) const HUGE_CAPS: Options = Options { max_field_bytes: u64::MAX, max_fields_per_row: u64::MAX, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };

#[inline(always)]
pub(crate) fn fnv_mix(h: u64, v: u64) -> u64 {
(h ^ v).wrapping_mul(FNV_PRIME)
}

/// Append `n` copies of `ch` to `b`.
pub(crate) fn push_rep(b: &mut Bytes, ch: u8, n: u64) {
for _ in 0..n {
rt::push_byte(b, ch);
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum LineTrack {
Off,
On,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PrefixEnd {
More,
Eof,
}

pub(crate) fn with_lines(o: Options, lines: LineTrack) -> Options {
Options { track_lines: matches!(lines, LineTrack::On), ..o }
}

/// Reference byte-by-byte unescaper matching RFC 4180 plus lone-quote preservation.
pub(crate) fn ref_unescape(data: &[u8], qch: u8, start: u64, end: u64) -> Bytes {
let mut out = Bytes::new();
let lim = end.min(data.len() as u64);
let mut i = start;
while i < lim {
let b = data[i as usize];
rt::push_byte(&mut out, b);
i += if b == qch && i + 1 < lim && data[(i + 1) as usize] == qch {
2
} else {
1
};
}
out
}

pub(crate) fn span_value(data: &[u8], sp: FieldSpan, opts: Options) -> Bytes {
let mut out = Bytes::with_capacity((if sp.end >= sp.start {
sp.end - sp.start + 16
} else {
16
}) as usize);
if matches!(sp.quoting, Quoting::Escaped) {
unescape_into(data, opts, sp.start, sp.end, &mut out);
} else {
rt::push_bytes(&mut out, sp.slice(data));
}
out
}

pub(crate) fn rewrite_bytes(data: &[u8], opts: Options) -> Result<Bytes, Error> {
let mut spans: Vec<FieldSpan> = Vec::new();
let mut out = Bytes::with_capacity(data.len() + 16);
let mut at: u64 = 0;
let mut line: u64 = 1;
while let Some(row) = parse_row(data, at, opts, line, &mut spans)? {
write_row(&mut out, data, &spans, opts);
at = row.next;
line = row.line;
}
Ok(out)
}

pub(crate) fn first_row(data: &[u8], opts: Options, spans: &mut Vec<FieldSpan>) -> Result<Row, Error> {
match parse_row(data, 0, opts, 1, spans)? {
Some(row) => Ok(row),
None => Ok(Row { next: 0, fields: 0, line: 0 }),
}
}

pub(crate) fn parse_all_fields(data: &[u8], opts: Options) -> Result<(Vec<Vec<Vec<u8>>>, u64), Error> {
let mut rows: Vec<Vec<Vec<u8>>> = Vec::new();
let mut spans: Vec<FieldSpan> = Vec::new();
let mut at: u64 = 0;
let mut line: u64 = 1;
while let Some(row) = parse_row(data, at, opts, line, &mut spans)? {
let mut fields: Vec<Vec<u8>> = Vec::with_capacity(spans.len());
for &sp in (&spans).iter() {
fields.push((&span_value(data, sp, opts)).to_vec());
}
rows.push(fields);
at = row.next;
line = row.line;
}
Ok((rows, line))
}

pub(crate) fn format_rows_bytes(rows: &Vec<Vec<Vec<u8>>>, opts: Options) -> Bytes {
let mut out = Bytes::with_capacity(128);
for r in 0..rows.len() as u64 {
let n = rows[r as usize].len() as u64;
if n == 1 && rows[r as usize][0].is_empty() {
rt::push_byte(&mut out, opts.quote);
rt::push_byte(&mut out, opts.quote);
rt::push_byte(&mut out, b'\n');
continue;
}
for c in 0..n {
if c > 0 {
rt::push_byte(&mut out, opts.delimiter);
}
write_field(&mut out, &rows[r as usize][c as usize], opts);
}
rt::push_byte(&mut out, b'\n');
}
out
}

pub(crate) fn parse_all_error(data: &[u8], opts: Options) -> Option<Error> {
let mut spans: Vec<FieldSpan> = Vec::new();
let mut at: u64 = 0;
let mut line: u64 = 1;
match 'try_8: {
while let Some(row) = match parse_row(data, at, opts, line, &mut spans) { Ok(v) => v, Err(e) => break 'try_8 Err(e) } {
at = row.next;
line = row.line;
}
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

pub(crate) fn cursor_all_error(data: &[u8], opts: Options) -> Option<Error> {
let mut cur = Cursor::new(0, 1);
let mut spans: Vec<FieldSpan> = Vec::new();
match 'try_10: {
while matches!(match cur.next_row(data, opts, &mut spans) { Ok(v) => v, Err(e) => break 'try_10 Err(e) }, Some(_)) {}
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

pub(crate) fn row_error_at(data: &[u8], at: u64, line: u64, o: Options) -> Option<Error> {
let mut spans: Vec<FieldSpan> = Vec::new();
match 'try_12: {
let _ = match parse_row(data, at, o, line, &mut spans) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

pub(crate) fn record_error_at(data: &[u8], at: u64, line: u64, o: Options) -> Option<Error> {
let mut rec = OwnedRecord::new();
match 'try_13: {
let _ = match parse_record(data, at, o, line, &mut rec) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

pub(crate) fn cursor_error(c: &mut Cursor, data: &[u8], o: Options) -> Option<Error> {
let mut spans: Vec<FieldSpan> = Vec::new();
match 'try_14: {
let _ = match c.next_row(data, o, &mut spans) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

pub(crate) fn scan_row_error(c: &mut Cursor, data: &[u8], o: Options) -> Option<Error> {
let mut s = NoopSink {  };
match 'try_15: {
let _ = match c.scan_row(data, o, &mut s) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

pub(crate) fn scan_all_error(data: &[u8], o: Options) -> Option<Error> {
let mut s = NoopSink {  };
match 'try_16: {
let _ = match scan_all(data, o, &mut s) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

pub(crate) fn count_rows_error(data: &[u8], o: Options) -> Option<Error> {
match 'try_17: {
let _ = match count_rows(data, o) { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

pub(crate) fn count_prefix_error(data: &[u8], at: u64, line: u64, o: Options, end: PrefixEnd) -> Option<Error> {
match 'try_18: {
let _ = match count_rows_prefix(data, at, line, o, matches!(end, PrefixEnd::Eof)) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), }
}

/// Unified `FieldSink` hashing every delivered field byte, quoting counts, lengths, and per-row lines.
/// `hash` captures content and row widths only so eager and lazy digests can be compared directly;
/// `line_hash`, `max_line`, `last_line`, and `bad_line` record per-row line behavior.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DigestSink {
pub(crate) decode: FieldDecode,
pub(crate) rows: u64,
pub(crate) fields: u64,
pub(crate) bytes: u64,
pub(crate) plain: u64,
pub(crate) quoted: u64,
pub(crate) escaped: u64,
pub(crate) bad_len: u64,
pub(crate) bad_line: u64,
pub(crate) last_line: u64,
pub(crate) max_line: u64,
pub(crate) hash: u64,
pub(crate) line_hash: u64,
}
rt::shown_piece!(DigestSink);
impl std::fmt::Display for DigestSink {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "DigestSink {{ decode: {}, rows: {}, fields: {}, bytes: {}, plain: {}, quoted: {}, escaped: {}, bad_len: {}, bad_line: {}, last_line: {}, max_line: {}, hash: {}, line_hash: {} }}", self.decode, self.rows, self.fields, self.bytes, self.plain, self.quoted, self.escaped, self.bad_len, self.bad_line, self.last_line, self.max_line, self.hash, self.line_hash)
}
}

impl FieldSink for DigestSink {
#[inline]
fn unescape(&self) -> bool {
matches!(self.decode, FieldDecode::Unescape)
}
#[inline]
fn on_field(&mut self, field: &[u8], _opts: Options, span: FieldSpan) {
self.fields += 1;
self.bytes += field.len() as u64;
match span.quoting {
Quoting::Plain => { self.plain += 1; },
Quoting::Quoted => { self.quoted += 1; },
Quoting::Escaped => { self.escaped += 1; },
}
if matches!(self.decode, FieldDecode::Raw) && field.len() as u64 != span.end - span.start {
self.bad_len += 1;
}
let mut h = fnv_mix(self.hash, field.len() as u64);
for &b in field.iter() {
h = fnv_mix(h, b as u64);
}
self.hash = h;
}
#[inline]
fn on_row(&mut self, row: Row) {
if row.line > self.max_line {
self.max_line = row.line;
}
if self.rows > 0 && row.line < self.last_line {
self.bad_line += 1;
}
self.rows += 1;
self.last_line = row.line;
self.hash = fnv_mix(self.hash, row.fields);
self.line_hash = fnv_mix(self.line_hash, row.line);
}
}

/// `RowSink` delegating into `DigestSink` so row-visitor and field-visitor hashes match directly.
#[derive(Clone, Debug)]
pub(crate) struct RowDigestSink {
pub(crate) inner: DigestSink,
pub(crate) scratch: Bytes,
}

pub(crate) fn row_digest_sink() -> RowDigestSink {
RowDigestSink { inner: DigestSink { decode: FieldDecode::Unescape, rows: 0, fields: 0, bytes: 0, plain: 0, quoted: 0, escaped: 0, bad_len: 0, bad_line: 0, last_line: 0, max_line: 0, hash: FNV_INIT, line_hash: FNV_INIT }, scratch: Bytes::new() }
}

impl RowSink for RowDigestSink {
fn on_row(&mut self, data: &[u8], opts: Options, row: Row, fields: &[FieldSpan]) {
if fields.len() as u64 != row.fields {
self.inner.bad_len += 1;
}
for &sp in fields.iter() {
if matches!(sp.quoting, Quoting::Escaped) {
unescape_into(data, opts, sp.start, sp.end, &mut self.scratch);
self.inner.on_field(&self.scratch, opts, sp);
} else {
self.inner.on_field(sp.slice(data), opts, sp);
}
}
FieldSink::on_row(&mut self.inner, row);
}
}

/// Reference digest built from `Cursor.next_row`, scalar `ref_unescape`, and `count_newlines`.
pub(crate) fn ref_digest(data: &[u8], opts: Options) -> Result<DigestSink, Error> {
let mut sink = DigestSink { decode: FieldDecode::Unescape, rows: 0, fields: 0, bytes: 0, plain: 0, quoted: 0, escaped: 0, bad_len: 0, bad_line: 0, last_line: 0, max_line: 0, hash: FNV_INIT, line_hash: FNV_INIT };
let mut cur = Cursor::new(0, 1);
let mut spans: Vec<FieldSpan> = Vec::new();
let mut prev_next: u64 = 0;
let mut exp_line: u64 = 1;
while let Some(row) = cur.next_row(data, opts, &mut spans)? {
exp_line += count_newlines(data, prev_next, row.next);
prev_next = row.next;
if opts.track_lines {
if row.line != exp_line {
sink.bad_line += 1;
}
} else if row.line != 0 {
sink.bad_line += 1;
}
for &sp in (&spans).iter() {
let u = if matches!(sp.quoting, Quoting::Escaped) {
ref_unescape(data, opts.quote, sp.start, sp.end)
} else {
span_value(data, sp, opts)
};
sink.on_field(&u, opts, sp);
}
FieldSink::on_row(&mut sink, row);
}
Ok(sink)
}

/// Assert reused `Cursor.next_row` matches fresh `parse_row` on every row, span, line, coordinate, and `count_rows`.
pub(crate) fn assert_cursor_eq_parse(data: &[u8], opts: Options) -> Result<(), Error> {
let mut sp_a: Vec<FieldSpan> = Vec::new();
let mut sp_b: Vec<FieldSpan> = Vec::new();
let mut at: u64 = 0;
let mut line: u64 = 1;
let mut cur = Cursor::new(0, 1);
let mut nrows: u64 = 0;
loop {
match (parse_row(data, at, opts, line, &mut sp_a)?, cur.next_row(data, opts, &mut sp_b)?) {
(None, None) => {
assert_eq!(cur.at, at);
assert_eq!(cur.line, line);
break;
},
(Some(a), Some(b)) => {
assert!(a == b);
assert_eq!(cur.at, b.next);
assert_eq!(cur.line, b.line);
assert!(sp_a == sp_b);
if opts.track_lines {
assert!(b.line >= line);
} else {
assert_eq!(b.line, 0);
}
at = a.next;
line = a.line;
nrows += 1;
},
_ => { assert!(false); },
}
}
assert_eq!(count_rows(data, opts)?, nrows);
Ok(())
}

/// Assert owned pulls and visitors match borrowed spans byte-for-byte with zero UTF-8 loss.
pub(crate) fn assert_owned_eq_borrowed(data: &[u8], opts: Options) -> Result<(), Error> {
let mut cs = Cursor::new(0, 1);
let mut co = Cursor::new(0, 1);
let mut spans: Vec<FieldSpan> = Vec::new();
let mut rec = OwnedRecord::new();
let mut rows: u64 = 0;
loop {
match (cs.next_row(data, opts, &mut spans)?, co.next_record(data, opts, &mut rec)?) {
(None, None) => break,
(Some(ra), Some(rb)) => {
rows += 1;
assert!(ra == rb);
assert_eq!(spans.len() as u64, rec.len());
assert!(rec.is_empty() == spans.is_empty());
let mut total: u64 = 0;
for i in 0..spans.len() as u64 {
let want = span_value(data, spans[i as usize], opts);
total += want.len() as u64;
assert!(rec.field(i) == &want);
}
assert_eq!(rec.byte_len(), total);
},
_ => { assert!(false); },
}
}
let mut row_out = Bytes::with_capacity(data.len() + 32);
let mut row_meta: Vec<u64> = Vec::new();
let mut rec_out = Bytes::with_capacity(data.len() + 32);
let mut rec_meta: Vec<u64> = Vec::new();
let mut row_n: u64 = 0;
let mut rec_n: u64 = 0;
for_each_row(data, opts, |row, fields| {
row_n += 1;
row_meta.push(row.next);
row_meta.push(row.fields);
row_meta.push(row.line);
row_meta.push(fields.len() as u64);
for &sp in fields.iter() {
let v = span_value(data, sp, opts);
row_meta.push(v.len() as u64);
rt::push_bytes(&mut row_out, &v);
}
})?;
for_each_record(data, opts, |row, r| {
rec_n += 1;
rec_meta.push(row.next);
rec_meta.push(row.fields);
rec_meta.push(row.line);
rec_meta.push(r.len());
for i in 0..r.len() {
let f = r.field(i);
rec_meta.push(f.len() as u64);
rt::push_bytes(&mut rec_out, f);
}
})?;
assert_eq!(row_n, rows);
assert_eq!(rec_n, rows);
assert!(row_meta == rec_meta);
assert!(&row_out == &rec_out);
Ok(())
}

/// Assert raw `Cursor.scan_row` and `scan_all` deliver identical raw digests and stats.
pub(crate) fn assert_raw_cursor_eq_scan(data: &[u8], opts: Options) -> Result<DigestSink, Error> {
let mut raw_cur = DigestSink { decode: FieldDecode::Raw, rows: 0, fields: 0, bytes: 0, plain: 0, quoted: 0, escaped: 0, bad_len: 0, bad_line: 0, last_line: 0, max_line: 0, hash: FNV_INIT, line_hash: FNV_INIT };
let mut cur = Cursor::new(0, 1);
let mut rcount: u64 = 0;
while matches!(cur.scan_row(data, opts, &mut raw_cur)?, Some(_)) {
rcount += 1;
}
let mut raw_all = DigestSink { decode: FieldDecode::Raw, rows: 0, fields: 0, bytes: 0, plain: 0, quoted: 0, escaped: 0, bad_len: 0, bad_line: 0, last_line: 0, max_line: 0, hash: FNV_INIT, line_hash: FNV_INIT };
let st = scan_all(data, opts, &mut raw_all)?;
assert_eq!(rcount, raw_cur.rows);
assert_eq!(raw_cur.bad_line, 0);
assert_eq!(raw_all.bad_len, 0);
assert!(raw_all == raw_cur);
assert_eq!(st.rows, raw_cur.rows);
assert_eq!(st.fields, raw_cur.fields);
if opts.track_lines {
assert_eq!(st.line, cur.line);
}
Ok(raw_all)
}

/// Assert every whole-buffer entrypoint and `count_rows_prefix` agree with `ref_digest` on valid input,
/// checking per-row line values (monotonic/exact when `track_lines` is on, zero on every row when off),
/// and return the reference digest so eager and lazy content can be compared.
pub(crate) fn check_all_entry_parity(data: &[u8], opts: Options) -> Result<DigestSink, Error> {
assert_cursor_eq_parse(data, opts)?;
let oracle = ref_digest(data, opts)?;
assert_eq!(oracle.bad_len, 0);
assert_eq!(oracle.bad_line, 0);
let mut ds_cur = DigestSink { decode: FieldDecode::Unescape, rows: 0, fields: 0, bytes: 0, plain: 0, quoted: 0, escaped: 0, bad_len: 0, bad_line: 0, last_line: 0, max_line: 0, hash: FNV_INIT, line_hash: FNV_INIT };
let mut cur = Cursor::new(0, 1);
let mut cur_prev_line: u64 = if opts.track_lines {
1
} else {
0
};
let mut cur_rows: u64 = 0;
while let Some(row) = cur.scan_row(data, opts, &mut ds_cur)? {
cur_rows += 1;
assert_eq!(row.line, cur.line);
if opts.track_lines {
assert!(row.line >= cur_prev_line);
cur_prev_line = row.line;
} else {
assert_eq!(row.line, 0);
}
}
assert_eq!(cur_rows, oracle.rows);
let mut ds_scan = DigestSink { decode: FieldDecode::Unescape, rows: 0, fields: 0, bytes: 0, plain: 0, quoted: 0, escaped: 0, bad_len: 0, bad_line: 0, last_line: 0, max_line: 0, hash: FNV_INIT, line_hash: FNV_INIT };
let st_s = scan_all(data, opts, &mut ds_scan)?;
let (st_f, ds_fold) = fold_all(data, opts, DigestSink { decode: FieldDecode::Unescape, rows: 0, fields: 0, bytes: 0, plain: 0, quoted: 0, escaped: 0, bad_len: 0, bad_line: 0, last_line: 0, max_line: 0, hash: FNV_INIT, line_hash: FNV_INIT })?;
let mut rs_s = row_digest_sink();
let st_rs = scan_rows(data, opts, &mut rs_s)?;
let (st_fr, rs_f) = fold_rows(data, opts, row_digest_sink())?;
let mut fe = row_digest_sink();
for_each_row(data, opts, |row, fields| RowSink::on_row(&mut fe, data, opts, row, fields))?;
assert!(ds_cur == oracle);
assert!(ds_scan == oracle);
assert!(ds_fold == oracle);
assert!(rs_s.inner == oracle);
assert!(rs_f.inner == oracle);
assert!(fe.inner == oracle);
assert!(st_s == st_f);
assert!(st_s == st_rs);
assert!(st_s == st_fr);
assert_eq!(st_s.rows, oracle.rows);
assert_eq!(st_s.fields, oracle.fields);
let pre = count_rows_prefix(data, 0, 1, opts, false)?;
let end = count_rows_prefix(data, pre.consumed, pre.line, opts, true)?;
assert_eq!(pre.rows + end.rows, oracle.rows);
assert_eq!(end.consumed, data.len() as u64);
if opts.track_lines {
assert_eq!(st_s.line, cur.line);
assert_eq!(end.line, cur.line);
if oracle.rows > 0 {
assert_eq!(oracle.last_line, cur.line);
}
} else {
assert_eq!(st_s.line, 0);
assert_eq!(oracle.max_line, 0);
assert_eq!(oracle.last_line, 0);
}
Ok(oracle)
}

pub(crate) fn assert_all_entry_parity(data: &[u8], opts: Options) -> Result<(), Error> {
let _ = check_all_entry_parity(data, opts)?;
Ok(())
}

pub(crate) fn assert_eager_lazy_parity(data: &[u8], opts: Options) -> Result<(), Error> {
let eager = check_all_entry_parity(data, with_lines(opts, LineTrack::On))?;
let lazy = check_all_entry_parity(data, with_lines(opts, LineTrack::Off))?;
assert_eq!(lazy.rows, eager.rows);
assert_eq!(lazy.fields, eager.fields);
assert_eq!(lazy.bytes, eager.bytes);
assert_eq!(lazy.plain, eager.plain);
assert_eq!(lazy.quoted, eager.quoted);
assert_eq!(lazy.escaped, eager.escaped);
assert_eq!(lazy.hash, eager.hash);
Ok(())
}

/// Assert every whole-buffer entrypoint agrees on exact `Error` or `(rows, fields, line)`.
pub(crate) fn assert_all_hostile_agree(data: &[u8], opts: Options) {
let want_err = scan_all_error(data, with_lines(opts, LineTrack::On));
let mut cur = Cursor::new(0, 1);
let mut spans: Vec<FieldSpan> = Vec::new();
let mut cr = ScanStats { rows: 0, fields: 0, line: if opts.track_lines {
1
} else {
0
} };
let c_err: Option<Error> = match 'try_30: {
while let Some(r) = match cur.next_row(data, opts, &mut spans) { Ok(v) => v, Err(e) => break 'try_30 Err(e) } {
cr.rows += 1;
cr.fields += r.fields;
cr.line = r.line;
}
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
let z = ScanStats { rows: 0, fields: 0, line: 0 };
let mut s_st = z;
let mut f_st = z;
let mut sr_st = z;
let mut fe_rows: u64 = 0;
let mut cnt_rows: u64 = 0;
let mut pfx = CountResult { consumed: 0, rows: 0, line: 1 };
let s_err: Option<Error> = match 'try_32: {
let mut n = NoopSink {  };
s_st = match scan_all(data, opts, &mut n) { Ok(v) => v, Err(e) => break 'try_32 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
let f_err: Option<Error> = match 'try_33: {
let (st, _) = match fold_all(data, opts, NoopSink {  }) { Ok(v) => v, Err(e) => break 'try_33 Err(e) };
f_st = st;
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
let sr_err: Option<Error> = match 'try_34: {
let mut rs = row_digest_sink();
sr_st = match scan_rows(data, opts, &mut rs) { Ok(v) => v, Err(e) => break 'try_34 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
let fe_err: Option<Error> = match 'try_35: {
match for_each_row(data, opts, |_r, _fs| {
fe_rows += 1;
}) { Ok(v) => v, Err(e) => break 'try_35 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
let cnt_err: Option<Error> = match 'try_36: {
cnt_rows = match count_rows(data, opts) { Ok(v) => v, Err(e) => break 'try_36 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
let pfx_err: Option<Error> = match 'try_37: {
pfx = match count_rows_prefix(data, 0, 1, opts, true) { Ok(v) => v, Err(e) => break 'try_37 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(c_err == want_err, "{}", rt::text(&[&"next_row error mismatch len=", &(data.len() as u64), &" strict=", &opts.strict_quotes]));
assert!(s_err == want_err, "{}", rt::text(&[&"scan_all error mismatch len=", &(data.len() as u64), &" strict=", &opts.strict_quotes]));
assert!(f_err == want_err, "{}", rt::text(&[&"fold_all error mismatch len=", &(data.len() as u64), &" strict=", &opts.strict_quotes]));
assert!(sr_err == want_err, "{}", rt::text(&[&"scan_rows error mismatch len=", &(data.len() as u64), &" strict=", &opts.strict_quotes]));
assert!(fe_err == want_err, "{}", rt::text(&[&"for_each_row error mismatch len=", &(data.len() as u64), &" strict=", &opts.strict_quotes]));
assert!(cnt_err == want_err, "{}", rt::text(&[&"count_rows error mismatch len=", &(data.len() as u64), &" strict=", &opts.strict_quotes]));
assert!(pfx_err == want_err, "{}", rt::text(&[&"count_rows_prefix error mismatch len=", &(data.len() as u64), &" strict=", &opts.strict_quotes]));
if matches!(want_err, None) {
assert!(cr == s_st);
assert!(cr == f_st);
assert!(cr == sr_st);
assert_eq!(cr.rows, fe_rows);
assert_eq!(cr.rows, cnt_rows);
assert_eq!(cr.rows, pfx.rows);
if opts.track_lines {
assert_eq!(cr.line, pfx.line);
}
}
}

pub(crate) fn assert_counters_match_scan(data: &[u8], o: Options) {
let want = scan_all_error(data, with_lines(o, LineTrack::On));
assert!(matches!(want, Some(_)));
assert!(count_rows_error(data, o) == want);
assert!(count_prefix_error(data, 0, 1, o, PrefixEnd::Eof) == want);
}

pub(crate) fn parse_chunked_manual(data: &[u8], chunk_sz: u64, opts: Options) -> Result<(Vec<Vec<Vec<u8>>>, u64), Error> {
let mut rows: Vec<Vec<Vec<u8>>> = Vec::new();
let mut spans: Vec<FieldSpan> = Vec::new();
let mut buf = Bytes::with_capacity(64);
let mut tail = Bytes::with_capacity(64);
let mut pos: u64 = 0;
let mut line: u64 = 1;
loop {
if pos < data.len() as u64 {
let take = (data.len() as u64 - pos).min(chunk_sz);
rt::push_bytes(&mut buf, &data[pos as usize..(pos + take) as usize]);
pos += take;
}
let at_eof = pos >= data.len() as u64;
let mut at: u64 = 0;
{
let v = &buf[..];
while at < v.len() as u64 {
let maybe = match parse_row(v, at, opts, line, &mut spans) { Ok(v) => v, Err(Error::UnclosedQuote { line: el, offset: eo }) => {
if !at_eof {
break;
}
return Err(Error::UnclosedQuote { line: el, offset: eo });
}, Err(err) => return Err(err), };
let Some(row) = maybe else {
break;
};
if !at_eof && row.next == v.len() as u64 {
break;
}
let mut fields: Vec<Vec<u8>> = Vec::with_capacity(spans.len());
for &sp in (&spans).iter() {
fields.push((&span_value(v, sp, opts)).to_vec());
}
rows.push(fields);
at = row.next;
line = row.line;
}
tail.clear();
if at < v.len() as u64 {
rt::push_bytes(&mut tail, &v[at as usize..v.len()]);
}
}
buf.clear();
rt::push_bytes(&mut buf, &tail);
if at_eof {
break;
}
}
Ok((rows, line))
}

pub(crate) fn drop_mask_of(field: &[u8], qch: u8) -> u64 {
let mut mask: u64 = 0;
let mut i: u64 = 0;
while i < field.len() as u64 {
if field[i as usize] == qch && i + 1 < field.len() as u64 && field[(i + 1) as usize] == qch {
mask |= 1u64 << (i + 1);
i += 2;
} else {
i += 1;
}
}
mask
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum UnescField {
EndsAndMidEven,
EndsAndMidOdd,
AllPairsLead,
AllPairsTrail,
EndPair,
Clean,
LoneAt0And2,
EndTriple,
AllQuotes,
}

impl UnescField {
pub(crate) fn is_paired(self, len: u64) -> bool {
match self {
UnescField::EndsAndMidEven | UnescField::AllPairsLead | UnescField::AllPairsTrail | UnescField::EndPair | UnescField::Clean => true,
UnescField::EndsAndMidOdd => len != 3,
UnescField::LoneAt0And2 | UnescField::EndTriple => false,
UnescField::AllQuotes => (len % 2) == 0,
}
}
}

/// Deterministic field of exact length `len` for unescape kernels.
pub(crate) fn make_unesc_field(len: u64, kind: UnescField, qch: u8) -> Bytes {
let mut out = Bytes::with_capacity(len as usize);
let mid = (len / 4) * 2;
for i in 0..len {
rt::push_byte(&mut out, (97 + (i % 20)) as u8);
}
match kind {
UnescField::EndsAndMidEven => if len >= 8 {
out[0] = qch;
out[1] = qch;
out[mid as usize] = qch;
out[(mid + 1) as usize] = qch;
out[(len - 2) as usize] = qch;
out[(len - 1) as usize] = qch;
},
UnescField::EndsAndMidOdd => {
if len >= 2 {
out[0] = qch;
out[1] = qch;
out[(len - 2) as usize] = qch;
out[(len - 1) as usize] = qch;
}
if len >= 10 {
out[(len / 2 - 1) as usize] = qch;
out[(len / 2) as usize] = qch;
}
},
UnescField::AllPairsLead => {
for i in 0..(len / 2) * 2 {
out[i as usize] = qch;
}
if (len % 2) == 1 {
out[(len - 1) as usize] = b'z';
}
},
UnescField::AllPairsTrail => { for i in 0..len {
out[i as usize] = if (len % 2) == 1 && i == 0 {
b'z'
} else {
qch
};
} },
UnescField::EndPair => if len >= 2 {
out[(len - 2) as usize] = qch;
out[(len - 1) as usize] = qch;
},
UnescField::Clean => {},
UnescField::LoneAt0And2 => {
if len >= 1 {
out[0] = qch;
}
if len >= 3 {
out[2] = qch;
}
},
UnescField::EndTriple => if len >= 3 {
out[(len - 3) as usize] = qch;
out[(len - 2) as usize] = qch;
out[(len - 1) as usize] = qch;
} else if len >= 1 {
out[(len - 1) as usize] = qch;
},
UnescField::AllQuotes => { for i in 0..len {
out[i as usize] = qch;
} },
}
out
}

pub(crate) fn pad_unescape(field: &[u8], prefix: u64, tail: u64, tail_q: u8) -> Bytes {
let mut data = Bytes::with_capacity((prefix + field.len() as u64 + tail) as usize);
push_rep(&mut data, 0x5A, prefix);
rt::push_bytes(&mut data, field);
for k in 0..tail {
rt::push_byte(&mut data, if k == 0 && tail_q != 0 {
tail_q
} else {
(0xA0 + (k % 31)) as u8
});
}
data
}

pub(crate) fn check_drop64(field: &[u8], prefix: u64, avail: u64, sc_len: u64) {
let data = pad_unescape(field, prefix, avail - field.len() as u64, 0);
let mut sc = Bytes::new();
push_rep(&mut sc, 0xCD, sc_len);
let sl = &mut sc[..sc_len as usize];
let n = unescape_drop64(&data, b'"', prefix, prefix + field.len() as u64, drop_mask_of(field, b'"'), sl);
assert!(&sl[..n as usize] == &ref_unescape(field, b'"', 0, field.len() as u64));
}

pub(crate) fn check_straddle(field: &[u8], prefix: u64, tail: u64, sc_len: u64) {
let data = pad_unescape(field, prefix, tail, 0);
let mut sc = Bytes::new();
push_rep(&mut sc, 0xCD, sc_len);
let sl = &mut sc[..sc_len as usize];
let n = unescape_straddle(&data, b'"', prefix, prefix + field.len() as u64, sl);
assert!(&sl[..n as usize] == &ref_unescape(field, b'"', 0, field.len() as u64));
}

pub(crate) fn check_parity_rejected(field: &[u8]) {
let data = pad_unescape(field, 11, 128 - field.len() as u64, 0);
let mut sc = Bytes::new();
push_rep(&mut sc, 0xCD, 4112);
let sl = &mut sc[..4112];
assert_eq!(try_unescape_short_paired(&data, b'"', 11, field.len() as u64, sl), u64::MAX);
let n = unescape_straddle(&data, b'"', 11, 11 + field.len() as u64, sl);
assert!(&sl[..n as usize] == &ref_unescape(field, b'"', 0, field.len() as u64));
}

// Re-scanning from byte 0 per row touches ~4.7e9 bytes; the anchored path stays far under 5e8 steps
// with zero heap allocations or buffer copies.
pub(crate) fn count_rows_linear_budget(data: &[u8], opts: Options) -> Result<u64, Error> {
let _steps = rt::steps::StepBudget::new(500_000_000);
let _budget = AllocBudget::new(0);
count_rows(data, opts)
}

pub(crate) fn scan_all_noop_budget(data: &[u8], opts: Options) -> Result<ScanStats, Error> {
let _budget = AllocBudget::new(0);
let mut n = NoopSink {  };
scan_all(data, opts, &mut n)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StopRow {
pub(crate) seen: u64,
}

pub(crate) fn stop_at_three_fields(data: &[u8], opts: Options) -> Result<u64, rt::OneOf2<Error, StopRow>> {
let mut seen: u64 = 0;
{
// The error leaves the call only at its end. `for_each_row` has no `defer` and changes nothing of the caller, and an error of its own comes second.
let mut left_47__: Option<StopRow> = None;
let done__ = for_each_row(data, opts, |row, _fs| if left_47__.is_none() {
left_47__ = (|| -> Result<_, StopRow> {
seen += 1;
if row.fields == 3 {
return Err(StopRow { seen });
};
Ok(())
})().err();
});
if let Some(e) = left_47__ { Err(rt::OneOf2::B(e)) } else { done__.map_err(|e| rt::OneOf2::A(e)) }
}?;
Ok(0)
}

// ---------------------------------------------------------------------------
// Compile-time checks and vector tables
// ---------------------------------------------------------------------------
pub(crate) static CONST_OPTS_OK: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| Options { delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true } == Options::rfc4180() && Options { delimiter: b'\t', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true } == Options::tsv());

pub(crate) static CONST_SHIFT_OK: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| Error::shifted(Error::UnclosedQuote { line: 1, offset: 2 }, 0) == (Error::UnclosedQuote { line: 1, offset: 2 }) && Error::shifted(Error::UnclosedQuote { line: 1, offset: 2 }, 10) == (Error::UnclosedQuote { line: 1, offset: 12 }) && Error::shifted(Error::BareQuote { line: 2, offset: 3 }, 5) == (Error::BareQuote { line: 2, offset: 8 }) && Error::shifted(Error::TrailingAfterQuote { line: 3, offset: 4 }, 6) == (Error::TrailingAfterQuote { line: 3, offset: 10 }) && Error::shifted(Error::FieldTooLarge { line: 4, offset: 5 }, 7) == (Error::FieldTooLarge { line: 4, offset: 12 }) && Error::shifted(Error::TooManyFields { line: 5, offset: 6 }, 8) == (Error::TooManyFields { line: 5, offset: 14 }));

pub(crate) const ERR_SHOW_CASES: [(Error, &str, &str); 5] = [(Error::UnclosedQuote { line: 1, offset: 3 }, "UnclosedQuote", "3"), (Error::BareQuote { line: 2, offset: 8 }, "BareQuote", "8"), (Error::TrailingAfterQuote { line: 3, offset: 11 }, "TrailingAfterQuote", "11"), (Error::FieldTooLarge { line: 4, offset: 15 }, "FieldTooLarge", "15"), (Error::TooManyFields { line: 5, offset: 19 }, "TooManyFields", "19")];

/// (label, input, expected row count, expected rewritten bytes) under RFC 4180.
pub(crate) const FMT_CASES: [(&str, &str, u64, &str); 27] = [("empty", "", 0, ""), ("blank_lf", "\n", 1, "\n"), ("blank_crlf", "\r\n", 1, "\n"), ("plain", "a,b,c\n", 1, "a,b,c\n"), ("trailing_comma", "a,b,\n", 1, "a,b,\n"), ("double_comma", ",,\n", 1, ",,\n"), ("single_comma", ",\n", 1, ",\n"), ("crlf_rows", "a,b\r\nc,d\r\n", 2, "a,b\nc,d\n"), ("bare_cr_rows", "a\rb\r", 2, "a\nb\n"), ("crlf_no_final_nl", "a\r\nb", 2, "a\nb\n"), ("quoted_delim", "\"a,b\",c\n", 1, "\"a,b\",c\n"), ("quoted_lf", "\"a\nb\",c\n", 1, "\"a\nb\",c\n"), ("quoted_crlf", "\"a\r\nb\",c\n", 1, "\"a\r\nb\",c\n"), ("quoted_lf_two", "\"a\nb\",c\nd,e\n", 2, "\"a\nb\",c\nd,e\n"), ("doubled_quote", "\"a\"\"b\",c\n", 1, "\"a\"\"b\",c\n"), ("four_quotes", "\"\"\"\"", 1, "\"\"\"\"\n"), ("single_empty_q_nl", "\"\"\n", 1, "\"\"\n"), ("single_empty_q", "\"\"", 1, "\"\"\n"), ("blank_and_empty_q", "\n\"\"\n\n\"\"\r\n", 4, "\n\"\"\n\n\"\"\n"), ("lenient_bare_q", "a\"b\n", 1, "\"a\"\"b\"\n"), ("punct_escapes", "1,hello,\"a,b\",\"say \"\"hi\"\"\",\"x\ny\"\n2,,,\"\"\"\",\n", 2, "1,hello,\"a,b\",\"say \"\"hi\"\"\",\"x\ny\"\n2,,,\"\"\"\",\n"), ("no_final_nl", "a,b", 1, "a,b\n"), ("no_final_nl_two", "a,b\nc", 2, "a,b\nc\n"), ("keep_empty_cols", "a,b,,d,", 1, "a,b,,d,\n"), ("edge_commas_quoted", "\",head\",mid,\"tail,\"", 1, "\",head\",mid,\"tail,\"\n"), ("edge_esc_comma", "\"a\"\"b,c\"", 1, "\"a\"\"b,c\"\n"), ("three_blanks", "\n\n\n", 3, "\n\n\n")];

/// Inputs accepted under inclusive caps or lenient quoting.
pub(crate) const OK_CAP_CASES: [(&str, &str, Options); 19] = [("cap3_abc", "abc", CAP3), ("cap3_qabc", "\"abc\"", CAP3), ("cols2_ab", "a,b", COLS2), ("cap0_qq", "\"\"", CAP0), ("cap0_commas", ",,", CAP0), ("cap3_esc_fit", "\"a\"\"\"", CAP3), ("huge_caps", "hello,\"world\"", HUGE_CAPS), ("cols0_empty", "", COLS0), ("cols0_nl", "\n", COLS0), ("cols1_a", "a", COLS1), ("cap3_cr_fit", "\"ab\r\"", CAP3), ("cap4_lenient_fit", "\"a\"x", CAP4), ("loose_trail1", "\"a\"x", Options { delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }), ("loose_trail2", "a,\"b\" c\n", Options { delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }), ("loose_trail3", "\"ab\"cd,x\"y\n", Options { delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }), ("loose_bare", "a\"b", Options { delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }), ("loose_cr_trail", "\"a\r\"x", Options { delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }), ("loose_64_nl", "a,\"b,c\"x,d,e,f,g,h,i,j,k,l,m,n,o,p\nq,r,s,t,u,v,w,x,y,z,0,1,2,3,4,5,6,7,8\n", Options { delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }), ("loose_64_nonl", "a,\"b,c\"x,d,e,f,g,h,i,j,k,l,m,n,o,p,q,r,s,t,u,v,w,x,y,z,01234567890123456789,end\n", Options { delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true })];

/// Exact (label, input, options, expected Error) vectors with 1-based line and byte offsets.
pub(crate) const ERR_CASES: [(&str, &str, Options, Error); 54] = [("unclosed_start", "\"abc", Options { delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, Error::UnclosedQuote { line: 1, offset: 1 }), ("unclosed_col2", "a,\"b", LAZY, Error::UnclosedQuote { line: 1, offset: 3 }), ("unclosed_nl", "\"a\nb", Options { delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, Error::UnclosedQuote { line: 1, offset: 1 }), ("unclosed_after_ml", "\"x\ny\",b\nc,\"open", Options { delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, Error::UnclosedQuote { line: 3, offset: 11 }), ("unclosed_line3", "a,b\nc,d\ne,\"open", Options { delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, Error::UnclosedQuote { line: 3, offset: 11 }), ("unclosed_short_10", "h1,h2\nok,\"open\nline3\nline4\n", Options { delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, Error::UnclosedQuote { line: 2, offset: 10 }), ("unclosed_2_7", "a,b\nc,\"d", LAZY, Error::UnclosedQuote { line: 2, offset: 7 }), ("trail_short", "\"a\"x", STRICT, Error::TrailingAfterQuote { line: 1, offset: 4 }), ("trail_space", "a,\"b\" c\n", STRICT, Error::TrailingAfterQuote { line: 1, offset: 6 }), ("trail_cd", "\"ab\"cd", STRICT, Error::TrailingAfterQuote { line: 1, offset: 5 }), ("trail_line4", "a\nb\nc\n\"a\"x", STRICT, Error::TrailingAfterQuote { line: 4, offset: 10 }), ("trail_after_cr", "\"a\r\"x", STRICT, Error::TrailingAfterQuote { line: 2, offset: 5 }), ("trail_line3", "r1\nr2\n\"ab\"cd\n", STRICT, Error::TrailingAfterQuote { line: 3, offset: 11 }), ("trail_64_nl", "a,\"b,c\"x,d,e,f,g,h,i,j,k,l,m,n,o,p\nq,r,s,t,u,v,w,x,y,z,0,1,2,3,4,5,6,7,8\n", STRICT, Error::TrailingAfterQuote { line: 1, offset: 8 }), ("trail_64_nonl", "a,\"b,c\"x,d,e,f,g,h,i,j,k,l,m,n,o,p,q,r,s,t,u,v,w,x,y,z,01234567890123456789,end\n", STRICT, Error::TrailingAfterQuote { line: 1, offset: 8 }), ("bare_xy", "x\"y", STRICT, Error::BareQuote { line: 1, offset: 2 }), ("bare_ab", "a\"b", STRICT, Error::BareQuote { line: 1, offset: 2 }), ("bare_line4", "a\nb\nc\nx\"y", STRICT, Error::BareQuote { line: 4, offset: 8 }), ("bare_line3", "r1\nr2\nx\"y\n", STRICT, Error::BareQuote { line: 3, offset: 8 }), ("bare_64", "a,b,c,d\"e,f,g,h,i,j,k,l,m,n,o,p,q,r,s,t,u,v,w,x,y,z,0,1,2,3,4,5,6,7,8,9\n", STRICT, Error::BareQuote { line: 1, offset: 8 }), ("cap3_plain", "abcd", CAP3, Error::FieldTooLarge { line: 1, offset: 1 }), ("cap3_quoted", "\"abcd\"", CAP3, Error::FieldTooLarge { line: 1, offset: 1 }), ("cap3_esc_over", "\"ab\"\"\"", CAP3, Error::FieldTooLarge { line: 1, offset: 1 }), ("cap3_esc_d", "\"abc\"\"d\"", CAP3, Error::FieldTooLarge { line: 1, offset: 1 }), ("cap3_unclosed_over", "\"abcd", CAP3, Error::FieldTooLarge { line: 1, offset: 1 }), ("cap3_unclosed_eq", "\"abc", CAP3, Error::UnclosedQuote { line: 1, offset: 1 }), ("cap3_esc_unclosed", "\"a\"\"", CAP3, Error::UnclosedQuote { line: 1, offset: 1 }), ("cap3_crlf_over", "\"ab\r\n\"", CAP3, Error::FieldTooLarge { line: 1, offset: 1 }), ("cap3_cr_unclosed", "\"ab\r", CAP3, Error::UnclosedQuote { line: 1, offset: 1 }), ("cap3_cr_line2", "x\r\"ab\r", CAP3, Error::UnclosedQuote { line: 2, offset: 3 }), ("cap2_crlf_over", "\"ab\r\n\"", CAP2, Error::FieldTooLarge { line: 1, offset: 1 }), ("cap0_plain", "a", CAP0, Error::FieldTooLarge { line: 1, offset: 1 }), ("cap0_quoted", "\"a\"", CAP0, Error::FieldTooLarge { line: 1, offset: 1 }), ("cap0_unclosed_a", "\"a", CAP0, Error::FieldTooLarge { line: 1, offset: 1 }), ("cap0_lone_q", "\"", CAP0, Error::UnclosedQuote { line: 1, offset: 1 }), ("cap0_triple_q", "\"\"\"", CAP0, Error::FieldTooLarge { line: 1, offset: 1 }), ("cap4_lenient_trail", "\"ab\"cd", CAP4, Error::FieldTooLarge { line: 1, offset: 1 }), ("cap4_closed_q", "ab,\"12345\"", CAP4, Error::FieldTooLarge { line: 1, offset: 4 }), ("cap4_unclosed_q", "ab,\"12345", CAP4, Error::FieldTooLarge { line: 1, offset: 4 }), ("cap4_unclosed_eq", "ab,\"1234", CAP4, Error::UnclosedQuote { line: 1, offset: 4 }), ("cap4_plain", "ab,12345", CAP4, Error::FieldTooLarge { line: 1, offset: 4 }), ("cols2", "a,b,c", COLS2, Error::TooManyFields { line: 1, offset: 5 }), ("cols0_a", "a", COLS0, Error::TooManyFields { line: 1, offset: 1 }), ("cols1_trail", "a,", COLS1, Error::TooManyFields { line: 1, offset: 3 }), ("short_u1", "a,\"unclosed", LAZY, Error::UnclosedQuote { line: 1, offset: 3 }), ("short_u2", "a,b\nc,\"still_open", LAZY, Error::UnclosedQuote { line: 2, offset: 7 }), ("short_b1", "a,b\"c", STRICT_LAZY, Error::BareQuote { line: 1, offset: 4 }), ("short_b2", "x,y\nz,w\"q", STRICT_LAZY, Error::BareQuote { line: 2, offset: 8 }), ("short_t1", "a,\"b\"c", STRICT_LAZY, Error::TrailingAfterQuote { line: 1, offset: 6 }), ("short_t2", "x,y\nz,\"q\"junk", STRICT_LAZY, Error::TrailingAfterQuote { line: 2, offset: 10 }), ("short_f1", "a,bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", CAP20_LAZY, Error::FieldTooLarge { line: 1, offset: 3 }), ("short_f2", "x,y\nz,cccccccccccccccccccccccccccccc", CAP20_LAZY, Error::FieldTooLarge { line: 2, offset: 7 }), ("short_c1", "a,b,c,d", COLS3_LAZY, Error::TooManyFields { line: 1, offset: 7 }), ("short_c2", "x,y\nz,a,b,c,d", COLS3_LAZY, Error::TooManyFields { line: 2, offset: 11 })];

pub(crate) const CLAMP_SPANS: [FieldSpan; 4] = [FieldSpan { start: 8, end: 3, quoting: Quoting::Plain }, FieldSpan { start: 7, end: 3, quoting: Quoting::Plain }, FieldSpan { start: 0, end: 999, quoting: Quoting::Quoted }, FieldSpan { start: 500, end: 600, quoting: Quoting::Escaped }];

// ---------------------------------------------------------------------------
// Focused contract and table tests
// ---------------------------------------------------------------------------
#[test]
fn options_defaults_match_rfc4180_and_tsv_in_const() {
rt::testing::check(|| {
assert!((*CONST_OPTS_OK));
Ok(())
});
}

#[test]
fn error_shifted_preserves_variants_and_offsets_in_const() {
rt::testing::check(|| {
assert!((*CONST_SHIFT_OK));
Ok(())
});
}

#[test]
fn bom_len_detects_only_complete_utf_8_bom_prefixes() {
rt::testing::check(|| {
assert_eq!(bom_len(b""), 0);
assert_eq!(bom_len(b"a,b\n"), 0);
assert_eq!(bom_len(b"\xef"), 0);
assert_eq!(bom_len(b"\xef\xbb"), 0);
assert_eq!(bom_len(b"\xef\xbb\xbe"), 0);
assert_eq!(bom_len(b"\xef\xbb\xbfa,b\n"), 3);
let only_bom: &[u8] = b"\xef\xbb\xbf";
let mut spans: Vec<FieldSpan> = Vec::new();
assert_eq!(bom_len(only_bom), 3);
assert!(matches!(parse_row(only_bom, 3, Options::rfc4180(), 1, &mut spans)?, None));
let bom_q: &[u8] = b"\xef\xbb\xbf\"a\",b";
let Some(r) = parse_row(bom_q, bom_len(bom_q), Options::rfc4180(), 1, &mut spans)? else {
assert!(false);
return Ok(());
};
assert_eq!(r.fields, 2);
assert!(spans[0].quoting == Quoting::Quoted);
assert!(spans[0].slice(bom_q) == b"a");
Ok(())
});
}

#[test]
fn error_show_formats_variant_names_and_offsets() {
rt::testing::check(|| {
for (err, variant, off) in ERR_SHOW_CASES.iter() {
let s = rt::shown_text(err);
assert!(s.contains(&**variant), "{}", rt::text(&[&"show variant: ", &s]));
assert!(s.contains(&**off), "{}", rt::text(&[&"show offset: ", &s]));
}
Ok(())
});
}

#[test]
fn chunk_cut_trims_trailing_partial_lines_at_newline_boundaries() {
rt::testing::check(|| {
assert_eq!(chunk_cut(b""), 0);
assert_eq!(chunk_cut(b"abcdef"), 6);
assert_eq!(chunk_cut(b"a\nbcdef"), 7);
assert_eq!(chunk_cut(b"abc\ndef"), 4);
assert_eq!(chunk_cut(b"abc\nde\nf"), 7);
let mut wide = Bytes::with_capacity(96);
push_rep(&mut wide, b'a', 70);
rt::push_byte(&mut wide, b'\n');
push_rep(&mut wide, b'b', 10);
assert_eq!(chunk_cut(&wide), 71);
Ok(())
});
}

#[test]
fn format_quoting_rewrite_and_row_count_match_the_rfc_4180_and_tsv_tables() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let tsv = Options::tsv();
for (label, input, want_rows, want_out) in FMT_CASES.iter() {
assert!(count_rows(input.as_bytes(), opts)? == *want_rows, "{}", rt::text(&[&label, &": count_rows"]));
let got = rewrite_bytes(input.as_bytes(), opts)?;
rt::assert_text(&label, &bytes_to_str(&got)?, &want_out);
}
assert_eq!(count_rows(b"a\nb\nc\n", opts)?, 3);
assert_eq!(count_rows(b"a\nb\nc", opts)?, 3);
assert_eq!(count_rows(b"a\r\n\r\nb", opts)?, 3);
assert_eq!(count_rows(b"\"a\r\nb\"\n\n", opts)?, 2);
assert!(&rewrite_bytes(b"a\tb\n", tsv)? == b"a\tb\n");
assert!(&rewrite_bytes(b"\"a\tb\"\tc\n", tsv)? == b"\"a\tb\"\tc\n");
assert_eq!(count_rows(b"a\tb\nc\td\n", tsv)?, 2);
let mut spans: Vec<FieldSpan> = Vec::new();
assert!(matches!(parse_row(b"", 0, opts, 1, &mut spans)?, None));
assert_eq!(spans.len() as u64, 0);
assert_eq!(first_row(b"abc", opts, &mut spans)?.fields, 1);
assert!(spans[0] == (FieldSpan { start: 0, end: 3, quoting: Quoting::Plain }));
let r_blank = first_row(b"\n", opts, &mut spans)?;
assert_eq!(r_blank.fields, 0);
assert_eq!(r_blank.next, 1);
assert_eq!(first_row(b"\"a\"\"b\",c\n", opts, &mut spans)?.fields, 2);
assert!(spans[0].quoting == Quoting::Escaped);
assert!(spans[0].slice(b"\"a\"\"b\",c\n") == b"a\"\"b");
let _ = first_row(b"\"\"\"\"", opts, &mut spans)?;
assert!(spans[0].quoting == Quoting::Escaped);
let mut u = Bytes::new();
unescape_into(b"\"\"\"\"", opts, spans[0].start, spans[0].end, &mut u);
assert!(&u == b"\"");
assert_eq!(first_row(b"\"\"", opts, &mut spans)?.fields, 1);
assert!(spans[0] == (FieldSpan { start: 1, end: 1, quoting: Quoting::Quoted }));
let _ = first_row(b"\"ab\"cd,x\"y\n", opts, &mut spans)?;
assert!(spans[0].quoting == Quoting::Plain);
assert!(spans[0].slice(b"\"ab\"cd,x\"y\n") == b"\"ab\"cd");
assert!(spans[1].slice(b"\"ab\"cd,x\"y\n") == b"x\"y");
let _ = first_row(b"a\"b", opts, &mut spans)?;
assert!(spans[0].slice(b"a\"b") == b"a\"b");
assert_eq!(first_row(b"a,b,,d,", opts, &mut spans)?.fields, 5);
assert_eq!(spans[2].start, spans[2].end);
assert_eq!(spans[4].start, spans[4].end);
let _ = first_row(b"alpha,\"be\"\"ta\",gamma", opts, &mut spans)?;
assert!(spans[0] == (FieldSpan { start: 0, end: 5, quoting: Quoting::Plain }));
assert!(spans[1].slice(b"alpha,\"be\"\"ta\",gamma") == b"be\"\"ta");
assert!(spans[2] == (FieldSpan { start: 15, end: 20, quoting: Quoting::Plain }));
assert_eq!(first_row(b"\"a\nb\nc\"", opts, &mut spans)?.line, 3);
assert_eq!(first_row(b"\"a\nb\",tail", opts, &mut spans)?.line, 2);
assert_eq!(first_row(b"\"a\nb\"\n", opts, &mut spans)?.line, 3);
let (bq, bq_ln) = parse_all_fields(b"\n\"\"\n\n\"\"\r\n", opts)?;
assert_eq!(bq.len() as u64, 4);
assert_eq!(bq_ln, 5);
assert_eq!(bq[0].len() as u64, 0);
assert_eq!(bq[1].len() as u64, 1);
assert_eq!(bq[1][0].len() as u64, 0);
assert_eq!(bq[2].len() as u64, 0);
assert_eq!(bq[3].len() as u64, 1);
assert_eq!(bq[3][0].len() as u64, 0);
let cr_in = "\"a\r\nb\"\r\n\"c\r\"\n\"d\"\"\r\ne\",f\r";
let (cr_r, cr_ln) = parse_all_fields(cr_in.as_bytes(), opts)?;
assert_eq!(cr_r.len() as u64, 3);
assert_eq!(cr_ln, 7);
assert!(&cr_r[0][0] == b"a\r\nb");
assert!(&cr_r[1][0] == b"c\r");
assert!(&cr_r[2][0] == b"d\"\r\ne");
assert!(&rewrite_bytes(cr_in.as_bytes(), opts)? == b"\"a\r\nb\"\n\"c\r\"\n\"d\"\"\r\ne\",f\n");
let (rag, _) = parse_all_fields(b",\n,a\na,\n,,\n\"\"\n\na,b,c,d", opts)?;
let rag_lens: Vec<u64> = vec![2, 2, 2, 3, 1, 0, 4];
assert!(rag.iter().map(|row| row.len() as u64).collect::<Vec<_>>() == rag_lens);
assert_eq!(rag[1][1][0], b'a');
assert_eq!(rag[2][0][0], b'a');
assert_eq!(first_row(b",", opts, &mut spans)?.fields, 2);
assert_eq!(first_row(b"a,", opts, &mut spans)?.fields, 2);
let raw: &[u8] = b"\x00\xff\x80,\"\xc0\xaf\x00\"\"\xed\xa0\x80,\xfe\"\n";
let (bin, bin_ln) = parse_all_fields(raw, opts)?;
assert_eq!(bin.len() as u64, 1);
assert_eq!(bin_ln, 2);
assert!(&bin[0][0] == b"\x00\xff\x80");
assert!(&bin[0][1] == b"\xc0\xaf\x00\"\xed\xa0\x80,\xfe");
let (bin_rt, _) = parse_all_fields(&rewrite_bytes(raw, opts)?, opts)?;
assert!(bin == bin_rt);
Ok(())
});
}

#[test]
fn every_error_variant_reports_exact_1_based_line_and_byte_offset() {
rt::testing::check(|| {
for (label, input, opts) in OK_CAP_CASES.iter() {
assert!(matches!(parse_all_error(input.as_bytes(), *opts), None), "{}", rt::text(&[&label, &": expected ok"]));
assert_cursor_eq_parse(input.as_bytes(), *opts)?;
}
for (label, input, opts, want) in ERR_CASES.iter() {
let w: Option<Error> = Some(*want);
let eo = with_lines(*opts, LineTrack::On);
let lo = with_lines(*opts, LineTrack::Off);
assert!(parse_all_error(input.as_bytes(), eo) == w, "{}", rt::text(&[&label, &": parse_all"]));
assert!(cursor_all_error(input.as_bytes(), lo) == w, "{}", rt::text(&[&label, &": cursor_all"]));
assert!(scan_all_error(input.as_bytes(), eo) == w, "{}", rt::text(&[&label, &": scan_all"]));
assert!(count_rows_error(input.as_bytes(), *opts) == w, "{}", rt::text(&[&label, &": count_rows"]));
assert!(count_prefix_error(input.as_bytes(), 0, 1, *opts, PrefixEnd::Eof) == w, "{}", rt::text(&[&label, &": count_prefix"]));
}
// Long (>= 64 B) UnclosedQuote (200 trailing lines) and FieldTooLarge with >= 64 B remaining tail.
let opts = Options::rfc4180();
let mut long_u = Bytes::with_capacity(2048);
rt::push_bytes(&mut long_u, "col1,col2\nval,\"never_closed\n".as_bytes());
for i in 0..200u64 {
rt::push_bytes(&mut long_u, "more,lines,".as_bytes());
rt::bytes::bytes_::push_u64(&mut long_u, i);
rt::push_byte(&mut long_u, b'\n');
}
let luv = &long_u[..];
let mut cur = Cursor::new(0, 1);
let mut spans: Vec<FieldSpan> = Vec::new();
assert!(scan_all_error(luv, opts) == (Some(Error::UnclosedQuote { line: 2, offset: 15 })));
assert!(matches!(cur.next_row(luv, opts, &mut spans)?, Some(_)));
assert!(cursor_error(&mut cur, luv, opts) == (Some(Error::UnclosedQuote { line: 2, offset: 15 })));
assert_eq!(cur.at, 10);
assert_eq!(cur.line, 2);
let mut big_f = Bytes::new();
rt::push_bytes(&mut big_f, "ok,\"".as_bytes());
for _ in 0u64..120 {
rt::push_bytes(&mut big_f, "abcdefghij\"\"".as_bytes());
}
rt::push_bytes(&mut big_f, "\",trailing_padding_bytes_so_remaining_tail_exceeds_sixty_four_bytes_at_rejection\n".as_bytes());
let o1k = Options { max_field_bytes: 1024, max_fields_per_row: 65536, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };
let wf: Option<Error> = Some(Error::FieldTooLarge { line: 1, offset: 4 });
assert!(scan_all_error(&big_f, o1k) == wf);
assert!(row_error_at(&big_f, 0, 1, o1k) == wf);
assert!(record_error_at(&big_f, 0, 1, o1k) == wf);
assert_all_hostile_agree(&big_f, o1k);
// Long (>= 64 B) counter SIMD paths for all 5 variants plus mid-stream prefix line 10.
let mut d1 = Bytes::new();
rt::push_byte(&mut d1, b'"');
push_rep(&mut d1, b'a', 72);
let mut d2 = Bytes::new();
rt::push_bytes(&mut d2, "h1,h2\nrow_ok,row_ok\nx,\"".as_bytes());
push_rep(&mut d2, b'a', 64);
rt::push_bytes(&mut d2, "\ntail\n".as_bytes());
let mut d3 = Bytes::new();
push_rep(&mut d3, b'a', 70);
rt::push_bytes(&mut d3, "\"tail\n".as_bytes());
let mut d4 = Bytes::new();
rt::push_bytes(&mut d4, "q,ok,\"".as_bytes());
push_rep(&mut d4, b'b', 70);
rt::push_bytes(&mut d4, "\"junk\n".as_bytes());
let mut d5 = Bytes::new();
rt::push_bytes(&mut d5, "a,".as_bytes());
push_rep(&mut d5, b'b', 100);
let mut d6 = Bytes::new();
rt::push_byte(&mut d6, b'a');
for _ in 0u64..70 {
rt::push_bytes(&mut d6, ",a".as_bytes());
}
assert_counters_match_scan(&d1, LAZY);
assert_counters_match_scan(&d2, LAZY);
assert_counters_match_scan(&d3, STRICT_LAZY);
assert_counters_match_scan(&d4, STRICT_LAZY);
assert_counters_match_scan(&d5, Options { max_field_bytes: 64, track_lines: false, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536 });
assert_counters_match_scan(&d6, Options { max_fields_per_row: 65, track_lines: false, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216 });
assert!(count_rows_error(&d1, LAZY) == (Some(Error::UnclosedQuote { line: 1, offset: 1 })));
assert!(count_rows_error(&d2, LAZY) == (Some(Error::UnclosedQuote { line: 3, offset: 23 })));
assert!(count_prefix_error(b"q,r\nc,d\ne,\"open\nx", 4, 10, LAZY, PrefixEnd::Eof) == (Some(Error::UnclosedQuote { line: 11, offset: 11 })));
assert!(matches!(count_prefix_error(b"q,r\nc,d\ne,\"open\nx", 4, 10, LAZY, PrefixEnd::More), None));
let mut bare_p = Bytes::with_capacity(512);
rt::push_bytes(&mut bare_p, "q,r\nc,d\ne,\"x\"junk\n".as_bytes());
for _ in 0u64..40 {
rt::push_bytes(&mut bare_p, "pad,pad\n".as_bytes());
}
assert!(count_prefix_error(&bare_p, 4, 10, STRICT_LAZY, PrefixEnd::More) == (Some(Error::TrailingAfterQuote { line: 11, offset: 14 })));
// All 5 variants after a >64 B multiline CRLF + bare-CR prefix (each field <= 20 B, <= 3 cols)
// report the exact tail error across eager and lazy entrypoints.
let pfx = "h1,h2,h3\r\n\"multi\nline\r\nvalue\",ok,\"bare\rcr\"\r1234567890123456,1234567890123456,c\n";
assert_eq!(pfx.len() as u64, 79);
let tails: [(Str, Options, Error); 5] = [(Str::lit("ok,\"unclosed\nquoted\nfield_exceeding_sixty_four_bytes_012345678901234567890123456789"), LAZY, Error::UnclosedQuote { line: 7, offset: 83 }), (Str::lit("ok,mid\"quote,end\n"), STRICT_LAZY, Error::BareQuote { line: 7, offset: 86 }), (Str::lit("ok,\"quoted\"junk,end\n"), STRICT_LAZY, Error::TrailingAfterQuote { line: 7, offset: 91 }), (Str::lit("ok,this_field_is_definitely_over_twenty_bytes_long,end\n"), CAP20_LAZY, Error::FieldTooLarge { line: 7, offset: 83 }), (Str::lit("a,b,c,d\n"), COLS3_LAZY, Error::TooManyFields { line: 7, offset: 86 })];
for (tail, onl, want) in tails.iter() {
let mut b = Bytes::with_capacity(256);
rt::push_bytes(&mut b, pfx.as_bytes());
rt::push_bytes(&mut b, tail.as_bytes());
assert!(scan_all_error(&b, with_lines(*onl, LineTrack::On)) == Some(*want));
assert_all_hostile_agree(&b, *onl);
}
// Custom start anchors (at = 4, line = 7), short and >64 B long.
let anchors: [(Str, u64, u64, Options, Error); 7] = [(Str::lit("a,b\nc,\"x\"y\n"), 4, 7, STRICT_LAZY, Error::TrailingAfterQuote { line: 7, offset: 10 }), (Str::lit("a,b\nc,\"x\"y\n"), 4, 1, STRICT_LAZY, Error::TrailingAfterQuote { line: 1, offset: 10 }), (Str::lit("a,b\nc,\"open"), 4, 7, STRICT_LAZY, Error::UnclosedQuote { line: 7, offset: 7 }), (Str::lit("p,q\n\"m\nn\"x\n"), 4, 7, STRICT_LAZY, Error::TrailingAfterQuote { line: 8, offset: 10 }), (Str::lit("p,q\nr,s\"t\n"), 4, 7, STRICT_LAZY, Error::BareQuote { line: 7, offset: 8 }), (Str::lit("p,q\nabcd\n"), 4, 7, Options { max_field_bytes: 3, track_lines: false, delimiter: b',', quote: b'"', strict_quotes: false, max_fields_per_row: 65_536 }, Error::FieldTooLarge { line: 7, offset: 5 }), (Str::lit("p,q\nr,s,t\n"), 4, 7, Options { max_fields_per_row: 2, track_lines: false, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216 }, Error::TooManyFields { line: 7, offset: 9 })];
for (src, at, ln, o, want) in anchors.iter() {
assert!(row_error_at(src.as_bytes(), *at, *ln, *o) == Some(*want));
assert!(row_error_at(src.as_bytes(), *at, *ln, with_lines(*o, LineTrack::On)) == Some(*want));
assert!(record_error_at(src.as_bytes(), *at, *ln, *o) == Some(*want));
}
let mut lb = Bytes::with_capacity(256);
rt::push_bytes(&mut lb, "p,q\nq,\"line1\nline2 padded past sixty four bytes 012345678901234567890123456789\"".as_bytes());
let junk_at = lb.len() as u64;
rt::push_bytes(&mut lb, "junk\n".as_bytes());
assert!(junk_at > 64);
assert!(row_error_at(&lb, 4, 7, STRICT_LAZY) == (Some(Error::TrailingAfterQuote { line: 8, offset: junk_at + 1 })));
assert!(row_error_at(&lb, 4, 7, STRICT) == (Some(Error::TrailingAfterQuote { line: 8, offset: junk_at + 1 })));
Ok(())
});
}

#[test]
fn fieldspan_slice_and_write_span_clamp_out_of_bounds_spans_without_trapping() {
rt::testing::check(|| {
let data: &[u8] = b"alpha,beta";
let mut out = Bytes::new();
assert!((FieldSpan { start: 0, end: 5, quoting: Quoting::Plain }).slice(data) == b"alpha");
assert!((FieldSpan { start: 6, end: 10, quoting: Quoting::Plain }).slice(data) == b"beta");
assert_eq!((FieldSpan { start: 10, end: 10, quoting: Quoting::Plain }).slice(data).len() as u64, 0);
for &sp in CLAMP_SPANS.iter() {
assert_eq!(sp.slice(data).len() as u64, 0);
write_span(&mut out, b"hello,world", sp, Options::rfc4180());
}
assert_eq!(out.len() as u64, 0);
Ok(())
});
}

#[test]
fn owned_records_support_reuse_raw_access_out_of_range_lookup_and_clear() {
rt::testing::check(|| {
let data: &[u8] = b"first,\"a\"\"b\",2\nsecond,,4\n";
let mut rec = OwnedRecord::with_capacity(64);
let Some(row) = parse_record(data, 0, Options::rfc4180(), 1, &mut rec)? else {
assert!(false);
return Ok(());
};
assert_eq!(rec.len(), 3);
assert_eq!(rec.byte_len(), 9);
assert!(rec.field(0) == b"first");
assert!(rec.field(1) == b"a\"b");
assert!(rec.field(2) == b"2");
assert!(rec.raw() == b"first,\"a\"\"b\",2");
assert_eq!(rec.field(3).len() as u64, 0);
assert!(matches!(parse_record(data, row.next, Options::rfc4180(), row.line, &mut rec)?, Some(_)));
assert_eq!(rec.len(), 3);
assert_eq!(rec.byte_len(), 7);
assert!(rec.field(0) == b"second");
assert!(rec.field(2) == b"4");
rec.clear();
assert_eq!(rec.len(), 0);
assert!(rec.is_empty());
assert_eq!(rec.byte_len(), 0);
assert_eq!(rec.raw().len() as u64, 0);
Ok(())
});
}

#[test]
fn for_each_row_propagates_uncaught_fail_from_inline_block_on_plain_lf_and_quoted_input() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let lf: &[u8] = b"a,b\n1,2,3\n4,5,6\n";
let q: &[u8] = b"\"a\",b\n1,\"2\",3\n4,5,6\n";
assert_eq!(plain_all_kind(lf, opts), 1);
assert!(plain_all_kind(q, opts) != 1);
let got_lf: u64 = match stop_at_three_fields(lf, opts) { Ok(v) => v, Err(rt::OneOf2::B(StopRow { seen })) => seen, Err(rt::OneOf2::A(e)) => return Err(e.into()), };
let got_q: u64 = match stop_at_three_fields(q, opts) { Ok(v) => v, Err(rt::OneOf2::B(StopRow { seen })) => seen, Err(rt::OneOf2::A(e)) => return Err(e.into()), };
assert_eq!(got_lf, 2);
assert_eq!(got_q, 2);
Ok(())
});
}

// ---------------------------------------------------------------------------
// Cursor invalidation, anchors, sinks, and owned-vs-borrowed parity
// ---------------------------------------------------------------------------
#[test]
fn cursor_invalidates_its_cached_mask_on_seek_dialect_swap_and_shorter_slices() {
rt::testing::check(|| {
let comma = Options::rfc4180();
let mut spans: Vec<FieldSpan> = Vec::new();
let mut buf = Bytes::with_capacity(200);
rt::push_bytes(&mut buf, "r1a,r1b\nr2a,r2b\nr3a,r3b\nr4a,r4b\n".as_bytes());
push_rep(&mut buf, b'p', 120);
rt::push_bytes(&mut buf, "\nr6a,r6b\nr7a,r7b\n".as_bytes());
let v = &buf[..];
let mut cur = Cursor::new(0, 1);
let seeks: [(u64, u64, u64, Str); 5] = [(0, 1, 8, Str::lit("r1a")), (0, 1, 8, Str::lit("r1a")), (16, 3, 24, Str::lit("r3a")), (153, 6, 161, Str::lit("r6a")), (8, 2, 16, Str::lit("r2a"))];
for (at, ln, want_next, want_f0) in seeks.iter() {
cur.at = *at;
cur.line = *ln;
let Some(r) = cur.next_row(v, comma, &mut spans)? else {
assert!(false);
return Ok(());
};
assert_eq!(r.next, *want_next);
assert_eq!(r.fields, 2);
assert!(spans[0].slice(v) == want_f0.as_bytes());
}
let mut md = Bytes::with_capacity(128);
rt::push_bytes(&mut md, "a,b\nc;d,e\nf,g\n".as_bytes());
push_rep(&mut md, b'x', 80);
let mut cd = Cursor::new(0, 1);
assert!(matches!(cd.next_row(&md, comma, &mut spans)?, Some(_)));
assert!(matches!(cd.next_row(&md, Options { delimiter: b';', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, &mut spans)?, Some(Row { fields: 2, .. })));
assert!(spans[0].slice(&md) == b"c");
assert!(spans[1].slice(&md) == b"d,e");
let mut mq = Bytes::with_capacity(128);
rt::push_bytes(&mut mq, "a,b\n'c,d',\"e\"\n".as_bytes());
push_rep(&mut mq, b'y', 80);
let mut cq = Cursor::new(0, 1);
assert!(matches!(cq.next_row(&mq, comma, &mut spans)?, Some(_)));
assert!(matches!(cq.next_row(&mq, Options { quote: b'\'', delimiter: b',', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, &mut spans)?, Some(Row { fields: 2, .. })));
assert!(!matches!(spans[0].quoting, Quoting::Plain));
assert!(spans[0].slice(&mq) == b"c,d");
assert!(spans[1].quoting == Quoting::Plain);
assert!(spans[1].slice(&mq) == b"\"e\"");
let mut lb = Bytes::with_capacity(200);
push_rep(&mut lb, b'a', 70);
rt::push_bytes(&mut lb, "\nb,c\nd,e\n".as_bytes());
push_rep(&mut lb, b'z', 80);
let mut cl = Cursor::new(0, 1);
assert!(matches!(cl.next_row(&lb, comma, &mut spans)?, Some(_)));
assert!(matches!(cl.next_row(&lb, comma, &mut spans)?, Some(Row { next: 75, .. })));
let med = &(&lb)[..79];
assert!(matches!(cl.next_row(med, comma, &mut spans)?, Some(Row { fields: 2, .. })));
assert!(spans[0].slice(med) == b"d");
assert!(spans[1].slice(med) == b"e");
let mut cs = Cursor::new(0, 1);
assert!(matches!(cs.next_row(v, comma, &mut spans)?, Some(_)));
assert!(matches!(cs.next_row(b"12345678x,y\n", comma, &mut spans)?, Some(Row { fields: 2, .. })));
assert!(spans[0].slice(b"12345678x,y\n") == b"x");
for n in 28..36u64 {
for &suffix in ["\",tail\n", "\"\"end\",tail\n", "\r\nend\",tail\n"].iter() {
let mut qb = Bytes::with_capacity(128);
rt::push_byte(&mut qb, b'"');
push_rep(&mut qb, b'k', n);
rt::push_bytes(&mut qb, suffix.as_bytes());
push_rep(&mut qb, b'w', 70);
assert_cursor_eq_parse(&qb, comma)?;
}
}
let mut row64 = Bytes::with_capacity(160);
for i in 0u64..64 {
if i > 0 {
rt::push_byte(&mut row64, b',');
}
rt::push_byte(&mut row64, b'a');
}
rt::push_byte(&mut row64, b'\n');
assert!(parse_all_error(&row64, Options { max_fields_per_row: 63, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true }) == (Some(Error::TooManyFields { line: 1, offset: 127 })));
assert!(matches!(parse_all_error(&row64, Options { max_fields_per_row: 64, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true }), None));
assert!(matches!(parse_all_error(&row64, Options { max_fields_per_row: 65, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true }), None));
let mut ce = Cursor::new(0, 1);
assert!(matches!(ce.next_row(b"ok,1\n\"unclosed", comma, &mut spans)?, Some(Row { next: 5, line: 2, .. })));
assert!(cursor_error(&mut ce, b"ok,1\n\"unclosed", comma) == (Some(Error::UnclosedQuote { line: 2, offset: 6 })));
assert_eq!(ce.at, 5);
assert_eq!(ce.line, 2);
Ok(())
});
}

#[test]
fn lazy_and_eager_cursors_keep_anchors_across_resets_multiline_quotes_and_mixed_scans() {
rt::testing::check(|| {
let short: &[u8] = b"p,q\n\"m\nn\",ok\nok,1\r\na,b\nq,\"x\"y\n";
let want: Option<Error> = Some(Error::TrailingAfterQuote { line: 11, offset: 29 });
let mut cur = Cursor::new(4, 7);
let mut spans: Vec<FieldSpan> = Vec::new();
for &wn in [13u64, 19, 23].iter() {
let Some(r) = cur.next_row(short, STRICT_LAZY, &mut spans)? else {
assert!(false);
return Ok(());
};
assert!(r == (Row { next: wn, fields: 2, line: 0 }));
}
assert_eq!(cur.at, 23);
assert_eq!(cur.line, 0);
assert!(cursor_error(&mut cur, short, STRICT_LAZY) == want);
cur.line = 60;
assert!(cursor_error(&mut cur, short, STRICT_LAZY) == (Some(Error::TrailingAfterQuote { line: 60, offset: 29 })));
assert_eq!(cur.at, 23);
cur.line = 0;
assert!(cursor_error(&mut cur, short, STRICT_LAZY) == want);
assert_eq!(cur.at, 23);
assert_eq!(cur.line, 0);
let mut ecur = Cursor::new(4, 7);
for &(wn, wl) in [(13u64, 9u64), (19, 10), (23, 11)].iter() {
let Some(r) = ecur.next_row(short, STRICT, &mut spans)? else {
assert!(false);
return Ok(());
};
assert!(r == (Row { next: wn, fields: 2, line: wl }));
}
assert!(cursor_error(&mut ecur, short, STRICT) == want);
let mut scur = Cursor::new(4, 7);
let mut sink = NoopSink {  };
for _ in 0u64..3 {
assert!(matches!(scur.scan_row(short, STRICT_LAZY, &mut sink)?, Some(Row { line: 0, .. })));
}
assert!(scan_row_error(&mut scur, short, STRICT_LAZY) == want);
assert_eq!(scur.at, 23);
assert_eq!(scur.line, 0);
reset_cursor(&mut cur, 4, 40);
for _ in 0u64..3 {
let _ = cur.next_row(short, STRICT_LAZY, &mut spans)?;
}
assert!(cursor_error(&mut cur, short, STRICT_LAZY) == (Some(Error::TrailingAfterQuote { line: 44, offset: 29 })));
cur.at = 4;
cur.line = 60;
for _ in 0u64..3 {
let _ = cur.next_row(short, STRICT_LAZY, &mut spans)?;
}
assert!(cursor_error(&mut cur, short, STRICT_LAZY) == (Some(Error::TrailingAfterQuote { line: 64, offset: 29 })));
let mut b = Bytes::with_capacity(160);
rt::push_bytes(&mut b, "p,q\n\"m\nn\",ok\n".as_bytes());
for _ in 0u64..7 {
rt::push_bytes(&mut b, "row,ok\n".as_bytes());
}
rt::push_bytes(&mut b, "crlf,ok\r\n".as_bytes());
assert_eq!(b.len() as u64, 71);
rt::push_bytes(&mut b, "q,\"x\"y\n".as_bytes());
let mut bcur = Cursor::new(4, 7);
for _ in 0u64..9 {
assert!(matches!(bcur.next_row(&b, STRICT_LAZY, &mut spans)?, Some(Row { line: 0, .. })));
}
assert_eq!(bcur.at, 71);
assert!(cursor_error(&mut bcur, &b, STRICT_LAZY) == (Some(Error::TrailingAfterQuote { line: 17, offset: 77 })));
let mut sr = StreamReader::new(STRICT_LAZY);
sr.feed(short);
sr.finish();
for &wl in [2u64, 4, 5, 6].iter() {
let StreamStep::Row(row) = sr.next_row(&mut spans)? else {
assert!(false);
return Ok(());
};
assert_eq!(row.fields, 2);
assert_eq!(row.line, wl);
}
let sr_err: Option<Error> = match 'try_71: {
let _ = match sr.next_row(&mut spans) { Ok(v) => v, Err(e) => break 'try_71 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(sr_err == (Some(Error::TrailingAfterQuote { line: 6, offset: 29 })));
let mut sr2 = StreamReader::new(STRICT_LAZY);
let h1 = sr2.feed_sink(&short[..19], &mut sink)?;
assert_eq!(h1.rows, 3);
assert_eq!(h1.line, 5);
let sr2_err: Option<Error> = match 'try_72: {
let _ = match sr2.feed_sink(&short[19..short.len()], &mut sink) { Ok(v) => v, Err(e) => break 'try_72 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(sr2_err == (Some(Error::TrailingAfterQuote { line: 6, offset: 29 })));
let mut mb = Bytes::with_capacity(96);
rt::push_bytes(&mut mb, "a\nb\n".as_bytes());
push_rep(&mut mb, b'x', 64);
rt::push_bytes(&mut mb, ",\"x\"y\n".as_bytes());
let mut mc = Cursor::new(0, 1);
assert!(matches!(mc.next_row(&mb, STRICT_LAZY, &mut spans)?, Some(Row { next: 2, fields: 1, line: 0 })));
assert_eq!(mc.line, 0);
assert!(matches!(mc.next_row(&mb, STRICT, &mut spans)?, Some(Row { next: 4, fields: 1, line: 3 })));
assert_eq!(mc.line, 3);
assert!(cursor_error(&mut mc, &mb, STRICT_LAZY) == (Some(Error::TrailingAfterQuote { line: 3, offset: 73 })));
assert_eq!(mc.at, 4);
assert_eq!(mc.line, 3);
let multi: &[u8] = b"p,q\n\"m\nn\",ok\nok,1\r\nq,\"x\"y\n";
let mut mc2 = Cursor::new(4, 7);
assert!(matches!(mc2.next_row(multi, STRICT_LAZY, &mut spans)?, Some(Row { next: 13, fields: 2, line: 0 })));
assert_eq!(mc2.line, 0);
assert!(matches!(mc2.next_row(multi, STRICT, &mut spans)?, Some(Row { next: 19, fields: 2, line: 10 })));
assert_eq!(mc2.line, 10);
assert!(cursor_error(&mut mc2, multi, STRICT_LAZY) == (Some(Error::TrailingAfterQuote { line: 10, offset: 25 })));
assert_eq!(mc2.at, 19);
assert_eq!(mc2.line, 10);
let ldata: &[u8] = b"a,b\r\n\"m\r\nn\",c\r\n\r\nd\n\"q\"\"x\ny\",z";
let mut got_e: Vec<u64> = Vec::new();
let mut got_l: Vec<u64> = Vec::new();
let want_e: Vec<u64> = vec![2, 4, 5, 6, 7];
let want_l: Vec<u64> = vec![0, 0, 0, 0, 0];
for_each_row(ldata, Options::rfc4180(), |row, _fs| got_e.push(row.line))?;
for_each_row(ldata, LAZY, |row, _fs| got_l.push(row.line))?;
assert!(got_e == want_e);
assert!(got_l == want_l);
let mut ds_e = DigestSink { decode: FieldDecode::Unescape, rows: 0, fields: 0, bytes: 0, plain: 0, quoted: 0, escaped: 0, bad_len: 0, bad_line: 0, last_line: 0, max_line: 0, hash: FNV_INIT, line_hash: FNV_INIT };
assert!(scan_all(ldata, Options::rfc4180(), &mut ds_e)? == (ScanStats { rows: 5, fields: 7, line: 7 }));
let (st_l, ds_l) = fold_all(ldata, LAZY, DigestSink { decode: FieldDecode::Unescape, last_line: 999, rows: 0, fields: 0, bytes: 0, plain: 0, quoted: 0, escaped: 0, bad_len: 0, bad_line: 0, max_line: 0, hash: FNV_INIT, line_hash: FNV_INIT })?;
assert!(st_l == (ScanStats { rows: 5, fields: 7, line: 0 }));
assert_eq!(ds_l.last_line, 0);
assert_eq!(ds_l.max_line, 0);
assert_eq!(ds_l.hash, ds_e.hash);
Ok(())
});
}

#[test]
fn rowsink_fieldsink_and_for_each_row_agree_across_64_rows_and_256_column_spill() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let mut mix = Bytes::with_capacity(1024);
rt::push_bytes(&mut mix, "plain,\"quoted,1\",\"esc\"\"2\"\r\n\r\n".as_bytes());
for i in 0..64u64 {
if i > 0 {
rt::push_byte(&mut mix, b',');
}
rt::bytes::bytes_::push_u64(&mut mix, i);
}
rt::push_byte(&mut mix, b'\n');
for i in 0..80u64 {
if i > 0 {
rt::push_byte(&mut mix, b',');
}
if (i % 7) == 0 {
rt::push_bytes(&mut mix, "\"q\"\"v\"".as_bytes());
} else {
rt::bytes::bytes_::push_u64(&mut mix, i + 100);
}
}
rt::push_byte(&mut mix, b'\n');
let mut want_rows: Vec<Row> = Vec::new();
let mut want_all: Vec<FieldSpan> = Vec::new();
let mut cur_sp: Vec<FieldSpan> = Vec::new();
let mut cur = Cursor::new(0, 1);
while let Some(r) = cur.next_row(&mix, opts, &mut cur_sp)? {
want_rows.push(r);
for &sp in (&cur_sp).iter() {
want_all.push(sp);
}
}
let raw_s = assert_raw_cursor_eq_scan(&mix, opts)?;
assert_eq!(raw_s.rows, 4);
assert_eq!(raw_s.fields, want_all.len() as u64);
assert_eq!(raw_s.fields, 147);
assert_eq!(raw_s.quoted, 1);
assert_eq!(raw_s.escaped, 13);
assert_eq!(raw_s.plain, 133);
let mut got_rows: Vec<Row> = Vec::new();
let mut got_all: Vec<FieldSpan> = Vec::new();
for_each_row(&mix, opts, |r, fields| {
got_rows.push(r);
for &sp in fields.iter() {
got_all.push(sp);
}
})?;
assert_eq!(got_rows.len() as u64, want_rows.len() as u64);
assert_eq!(got_all.len() as u64, want_all.len() as u64);
for i in 0..want_rows.len() as u64 {
assert!(got_rows[i as usize] == want_rows[i as usize]);
}
for i in 0..want_all.len() as u64 {
assert!(got_all[i as usize] == want_all[i as usize]);
}
assert_all_entry_parity(&mix, opts)?;
let mut buf = Bytes::with_capacity(8192);
for r in 0u64..75 {
if r == 17 {
rt::push_bytes(&mut buf, "\r\n".as_bytes());
} else if (r % 3) == 0 {
rt::push_bytes(&mut buf, "\"a\"\"b\nc\",plain,\"\"\"q\"\"\",1234567890123456789012345678901234567890\r\n".as_bytes());
} else if (r % 3) == 1 {
rt::push_bytes(&mut buf, "x,y,\"z\rw\"\r".as_bytes());
} else {
rt::push_bytes(&mut buf, "u,v,w,\"long_quoted_field_exceeding_sixty_four_bytes_to_exercise_skip_quoted_64_path_0123456789\"\n".as_bytes());
}
}
for c in 0u64..300 {
if c > 0 {
rt::push_byte(&mut buf, b',');
}
rt::push_bytes(&mut buf, (if (c % 11) == 0 {
"\"e\"\"f\""
} else {
"col"
}).as_bytes());
}
rt::push_byte(&mut buf, b'\n');
for _ in 0u64..5 {
rt::push_bytes(&mut buf, "after,spill,\"ok\"\"!\"\n".as_bytes());
}
assert_eq!(count_rows(&buf, opts)?, 81);
assert_eager_lazy_parity(&buf, opts)?;
let mut sticky = Bytes::with_capacity(2048);
for _ in 0u64..4 {
for c in 0..90u64 {
if c > 0 {
rt::push_byte(&mut sticky, b',');
}
rt::bytes::bytes_::push_u64(&mut sticky, c);
}
rt::push_byte(&mut sticky, b'\n');
}
rt::push_bytes(&mut sticky, "a,b,c\n\nx\n".as_bytes());
let mut counts: Vec<u64> = Vec::new();
let want_c: Vec<u64> = vec![90, 90, 90, 90, 3, 0, 1];
for_each_row(&sticky, opts, |row, fs| {
assert_eq!(fs.len() as u64, row.fields);
counts.push(row.fields);
})?;
assert!(counts == want_c);
Ok(())
});
}

#[test]
fn owned_records_match_borrowed_spans_on_edges_non_utf_8_wide_and_plain_row_fast_paths() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let edges: [Str; 15] = [Str::new(), Str::lit("a"), Str::lit("a\n"), Str::lit("a,b,c\n"), Str::lit("\n"), Str::lit("a,,c\n"), Str::lit("a,b,\n"), Str::lit("\"\"\n"), Str::lit("\"a\"\"b\"\n"), Str::lit("\"a,b\",\"c\nd\",e\r\n"), Str::lit("\"\"\"\"\n"), Str::lit("a\r\nb\rc\n"), Str::lit("a,b\n\nc\n"), Str::lit(",\n"), Str::lit("x,\"one two\",\"p\"\"q\",\n\nz\n")];
for src in edges.iter() {
assert_owned_eq_borrowed(src.as_bytes(), opts)?;
}
assert_eq!(plain_all_kind(b"a,b,c\n1,2,3\n", opts), 1);
assert_eq!(plain_all_kind(b"a,b,c\r\n1,2,3\r\n", opts), 2);
assert_owned_eq_borrowed(b"a,b,c\n1,2,3\n", opts)?;
assert_owned_eq_borrowed(b"a,b,c\r\n1,2,3\r\n", opts)?;
let mut wide = Bytes::with_capacity(4096);
push_rep(&mut wide, b'a', 200);
rt::push_bytes(&mut wide, ",\"b\"\"c\",".as_bytes());
push_rep(&mut wide, b'd', 300);
rt::push_bytes(&mut wide, ",\"".as_bytes());
push_rep(&mut wide, b'e', 150);
rt::push_bytes(&mut wide, "\"\"tail\",z\n".as_bytes());
for i in 0..300u64 {
if i > 0 {
rt::push_byte(&mut wide, b',');
}
if (i % 3) == 0 {
rt::push_bytes(&mut wide, "\"q\"\"v\"".as_bytes());
} else {
rt::bytes::bytes_::push_u64(&mut wide, i);
}
}
rt::push_byte(&mut wide, b'\n');
assert_owned_eq_borrowed(&wide, opts)?;
let mut p256 = Bytes::with_capacity(512);
push_rep(&mut p256, b'x', 260);
rt::push_bytes(&mut p256, "pp,pp,,\"a\"\"b\",\"q\r\nr\"\r\nz,\"c\"\"d\"\r\n".as_bytes());
assert_eq!(plain_all_kind(&p256, opts), 0);
assert_owned_eq_borrowed(&p256, opts)?;
let pbad: &[u8] = b"a\xff\xfe,1\x80\x1f2\x1e\n\xff,x\n";
let qbad: &[u8] = b"\"\xff\x1f\"\"\x1e\xfe\",x\x80\n\"a\"\"b\"\r\n";
assert_eq!(plain_all_kind(pbad, opts), 1);
assert!(plain_all_kind(qbad, opts) != 1);
assert_owned_eq_borrowed(pbad, opts)?;
assert_owned_eq_borrowed(qbad, opts)?;
let mut spill = Bytes::with_capacity(1024);
for i in 0u64..300 {
if i > 0 {
rt::push_byte(&mut spill, b',');
}
if i == 123 {
rt::push_bytes(&mut spill, b"\"q\"\"r\xff\x1f\"");
} else {
rt::push_byte(&mut spill, b'a');
}
}
rt::push_bytes(&mut spill, "\r\n\"s\"\"t\",b\r\n".as_bytes());
assert_owned_eq_borrowed(&spill, opts)?;
assert_owned_eq_borrowed(&spill, LAZY)?;
let mut roll = Bytes::with_capacity(2048);
for i in 0u64..80 {
rt::push_bytes(&mut roll, (if (i % 3) == 0 {
"\"a\"\"b\nc\",d,e\r\n"
} else if (i % 3) == 1 {
"\"q\"\"r\",x\n"
} else {
"m,\"n\"\"o\"\r\n"
}).as_bytes());
}
assert_owned_eq_borrowed(&roll, opts)?;
assert_owned_eq_borrowed(&roll, LAZY)?;
// Multi-row plain ASCII CSV (> 256 B) covering empty, single-field, and multi-field rows
// straddling 64-byte boundaries so record_try_plain_row and write_plain_offs execute.
let mut plain = Bytes::new();
rt::push_bytes(&mut plain, "a,b,c\n".as_bytes());
rt::push_bytes(&mut plain, "\n".as_bytes());
rt::push_bytes(&mut plain, "alpha,beta,gamma,delta,epsilon,zeta,eta,theta,iota,kappa,lambda,mu,nu,xi\n".as_bytes());
rt::push_bytes(&mut plain, "solo\n".as_bytes());
rt::push_bytes(&mut plain, "1,22,333,4444,55555,666666,7777777,88888888,999999999,0,aa,bb,cc,dd,ee,ff,gg\n".as_bytes());
rt::push_bytes(&mut plain, "x,y\n".as_bytes());
for _ in 0u64..8 {
rt::push_bytes(&mut plain, "p,q,r,s,t,u,v,w\n".as_bytes());
}
assert_owned_eq_borrowed(&plain, opts)?;
assert_owned_eq_borrowed(&plain, LAZY)?;
assert_owned_eq_borrowed(&plain, STRICT)?;
Ok(())
});
}

#[test]
fn owned_records_match_borrowed_spans_on_seeded_inputs() {
fn run(seed: u64) -> TestResult {
let opts = Options::rfc4180();
let alpha: [u8; 12] = [b',', b'"', b'\r', b'\n', 0, 0xff, 0x80, 0x1f, b'a', b'b', b' ', b'\t'];
let plain_a: [u8; 5] = [0, 0xff, 0x80, b'x', b'y'];
let mut t = Tape::fresh(seed);
for _ in 0u64..48 {
let mut b = Bytes::with_capacity(256);
for _ in 0..t.pick(8) {
for c in 0..t.pick(7) {
if c > 0 {
rt::push_byte(&mut b, b',');
}
if t.bool() {
rt::push_byte(&mut b, b'"');
for _ in 0..t.pick(16) {
let ch = alpha[t.pick(alpha.len() as u64) as usize];
if ch == b'"' {
rt::push_bytes(&mut b, "\"\"".as_bytes());
} else {
rt::push_byte(&mut b, ch);
}
}
rt::push_byte(&mut b, b'"');
} else {
for _ in 0..t.pick(12) {
rt::push_byte(&mut b, plain_a[t.pick(plain_a.len() as u64) as usize]);
}
}
}
rt::push_bytes(&mut b, (if t.bool() {
"\r\n"
} else {
"\n"
}).as_bytes());
}
assert_owned_eq_borrowed(&b, if t.bool() {
opts
} else {
LAZY
})?;
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

// ---------------------------------------------------------------------------
// Seeded hostile entrypoint parity and writer round-trip
// ---------------------------------------------------------------------------
#[test]
fn every_scanner_entrypoint_agrees_on_wide_huge_cap_and_crlf_straddling_inputs() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let mut ub = Bytes::with_capacity(1024);
push_rep(&mut ub, b'p', 170);
rt::push_bytes(&mut ub, ",\"".as_bytes());
push_rep(&mut ub, b'q', 80);
rt::push_bytes(&mut ub, "\"\"\r\n".as_bytes());
push_rep(&mut ub, b'r', 90);
rt::push_bytes(&mut ub, "\"\r\n".as_bytes());
push_rep(&mut ub, b'x', 80);
rt::push_byte(&mut ub, b',');
push_rep(&mut ub, b'y', 150);
rt::push_bytes(&mut ub, ",\"".as_bytes());
push_rep(&mut ub, b'z', 150);
rt::push_bytes(&mut ub, "\"\n".as_bytes());
let uopts = Options { strict_quotes: true, max_field_bytes: u64::MAX, max_fields_per_row: u64::MAX, delimiter: b',', quote: b'"', track_lines: true };
let mut usp: Vec<FieldSpan> = Vec::new();
let mut ucur = Cursor::new(0, 1);
let Some(ur1) = ucur.next_row(&ub, uopts, &mut usp)? else {
assert!(false);
return Ok(());
};
assert_eq!(ur1.fields, 2);
assert_eq!(ur1.line, 3);
assert_eq!(usp[0].end - usp[0].start, 170);
assert!(matches!(usp[1].quoting, Quoting::Escaped));
let Some(ur2) = ucur.next_row(&ub, uopts, &mut usp)? else {
assert!(false);
return Ok(());
};
assert_eq!(ur2.fields, 3);
assert_eq!(ur2.line, 4);
assert_eq!(usp[1].end - usp[1].start, 150);
assert_eq!(usp[2].end - usp[2].start, 150);
assert!(matches!(ucur.next_row(&ub, uopts, &mut usp)?, None));
assert_all_entry_parity(&ub, uopts)?;
assert!(count_rows_prefix(&ub, 0, 1, uopts, true)? == (CountResult { consumed: ub.len() as u64, rows: 2, line: 4 }));
let mut sp: Vec<FieldSpan> = Vec::new();
let r_ml = first_row(b"\"line1\nline2\"after,ok\nrow2,val\n", opts, &mut sp)?;
assert_eq!(r_ml.fields, 2);
assert_eq!(r_ml.line, 3);
assert!(sp[0].slice(b"\"line1\nline2\"after,ok\nrow2,val\n") == b"\"line1\nline2\"after");
let mut wide = Bytes::with_capacity(4096);
for r in 0..40u64 {
for c in 0..50u64 {
if c > 0 {
rt::push_byte(&mut wide, b',');
}
let m = (r + c) % 11;
if m == 0 {} else if m == 1 {
rt::push_bytes(&mut wide, "\"\"".as_bytes());
} else if m == 2 {
rt::push_bytes(&mut wide, "\"a,b\"".as_bytes());
} else if m == 3 {
rt::push_bytes(&mut wide, "\"x,y,z\"".as_bytes());
} else if m == 4 && (r % 5) == 0 {
rt::push_bytes(&mut wide, "\"multi\r\nin_blk\"".as_bytes());
} else if m == 5 && (r % 7) == 0 {
rt::push_bytes(&mut wide, "\"esc\"\"q\"".as_bytes());
} else if m == 6 && (r % 13) == 0 {
rt::push_bytes(&mut wide, "bare\"in_loose".as_bytes());
} else {
rt::bytes::bytes_::push_u64(&mut wide, r * 100 + c);
}
}
rt::push_bytes(&mut wide, (if (r % 2) == 0 {
"\n"
} else {
"\r\n"
}).as_bytes());
}
rt::push_bytes(&mut wide, "\n\r\nlast,\"tail,ok\"".as_bytes());
assert_all_entry_parity(&wide, opts)?;
let _ = assert_raw_cursor_eq_scan(&wide, opts)?;
let mut crlf64 = Bytes::with_capacity(200);
rt::push_bytes(&mut crlf64, "a,b,".as_bytes());
push_rep(&mut crlf64, b'k', 59);
rt::push_bytes(&mut crlf64, "\r\nc,d,e\r\n\"f\"\r\ng,h".as_bytes());
assert_all_entry_parity(&crlf64, opts)?;
Ok(())
});
}

#[test]
fn every_scanner_entrypoint_agrees_on_seeded_hostile_buffers() {
fn run(seed: u64) -> TestResult {
let fixed_lens: [u64; 10] = [0, 1, 63, 64, 65, 127, 128, 129, 255, 256];
let mut t = Tape::fresh(seed);
for trial in 0..96u64 {
let d = trial % 3;
let o = Options { delimiter: if d == 0 {
b','
} else if d == 1 {
b'\t'
} else {
b';'
}, quote: if d == 2 {
b'\''
} else {
b'"'
}, strict_quotes: (trial & 1) == 1 || t.bool(), max_field_bytes: if (trial % 4) == 0 {
64
} else if (trial % 7) == 0 {
5
} else {
256
}, max_fields_per_row: if (trial % 5) == 0 {
65
} else if (trial % 11) == 0 {
3
} else {
1024
}, track_lines: (trial & 2) == 0 };
let alpha: [u8; 10] = [o.delimiter, o.quote, b'\r', b'\n', 0, 0xff, 0x80, b'a', b'z', b' '];
let len = if trial < fixed_lens.len() as u64 {
fixed_lens[trial as usize]
} else {
t.uint_span(1, 220)
};
let mut buf = Bytes::with_capacity(len as usize);
for _ in 0..len {
rt::push_byte(&mut buf, alpha[t.pick(alpha.len() as u64) as usize]);
}
assert_all_hostile_agree(&buf, o);
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn writer_and_quote_detection_match_dialect_tables_and_boundary_lengths() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let tsv = Options::tsv();
let deg = Options { delimiter: b'"', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true };
let mut out = Bytes::new();
write_field(&mut out, b"plain", opts);
rt::push_byte(&mut out, b',');
write_field(&mut out, b"a,b", opts);
rt::push_byte(&mut out, b',');
write_field(&mut out, b"say \"hi\"", opts);
rt::push_byte(&mut out, b',');
write_field(&mut out, b"two\nlines", opts);
assert!(&out == b"plain,\"a,b\",\"say \"\"hi\"\"\",\"two\nlines\"");
assert!(!needs_quotes(b"", opts));
out.clear();
write_field(&mut out, b"", opts);
assert_eq!(out.len() as u64, 0);
let specials: [u8; 4] = [b',', b'"', b'\n', b'\r'];
for &n in [1u64, 7, 15, 16, 17, 31, 32, 33, 48, 63, 64, 65, 96, 127, 129].iter() {
let mut clean = Bytes::with_capacity(n as usize);
push_rep(&mut clean, b'a', n);
assert!(!needs_quotes(&clean, opts));
assert_eq!(find_quote_need(&clean, b',', b'"'), n);
for &sp in specials.iter() {
for &pos in [0u64, n / 2, n - 1].iter() {
let mut b2 = Bytes::with_capacity(n as usize);
push_rep(&mut b2, b'a', n);
b2[pos as usize] = sp;
assert_eq!(find_quote_need(&b2, b',', b'"'), pos);
assert!(needs_quotes(&b2, opts));
out.clear();
write_field(&mut out, &b2, opts);
assert_eq!(out.len() as u64, n + (if sp == b'"' {
3
} else {
2
}));
}
}
let mut bc = Bytes::with_capacity(n as usize);
push_rep(&mut bc, b'a', n);
bc[(n - 1) as usize] = b',';
let mut bt = Bytes::with_capacity(n as usize);
push_rep(&mut bt, b'a', n);
bt[(n - 1) as usize] = b'\t';
assert!(!needs_quotes(&bc, tsv));
assert!(needs_quotes(&bt, tsv));
}
assert_eq!(find_quote_need(b"01234\r6789\"12345,789\n12345678901", b',', b'"'), 5);
out.clear();
write_field(&mut out, b"01234567890123456,89\"12\"45", opts);
assert!(&out == b"\"01234567890123456,89\"\"12\"\"45\"");
out.clear();
write_field(&mut out, b"\"012345678901234567890123456789\"", opts);
assert!(&out == b"\"\"\"012345678901234567890123456789\"\"\"");
for n in 0..=65u64 {
let mut b = Bytes::with_capacity(n as usize);
for k in 0..n {
rt::push_byte(&mut b, (97 + (k % 26)) as u8);
}
out.clear();
write_field(&mut out, &b, opts);
assert!(&out == &b);
if n > 0 {
b[(n - 1) as usize] = b'"';
out.clear();
write_field(&mut out, &b, opts);
assert_eq!(out.len() as u64, n + 3);
}
}
let e0 = FieldSpan { start: 0, end: 0, quoting: Quoting::Plain };
out.clear();
write_row(&mut out, b",", &[], opts);
assert!(&out == b"\n");
out.clear();
write_row(&mut out, b",", &[e0], opts);
assert!(&out == b"\"\"\n");
out.clear();
write_row(&mut out, b",", &[e0, FieldSpan { start: 1, end: 1, quoting: Quoting::Plain }], opts);
assert!(&out == b",\n");
out.clear();
write_row(&mut out, b"a,b,c", &[FieldSpan { start: 0, end: 3, quoting: Quoting::Plain }, FieldSpan { start: 4, end: 5, quoting: Quoting::Plain }], opts);
assert!(&out == b"\"a,b\",c\n");
let raw_p = "alpha,beta;x,gamma'y";
let sp_p: [FieldSpan; 3] = [FieldSpan { start: 0, end: 5, quoting: Quoting::Plain }, FieldSpan { start: 6, end: 12, quoting: Quoting::Plain }, FieldSpan { start: 13, end: 20, quoting: Quoting::Plain }];
out.clear();
write_row(&mut out, raw_p.as_bytes(), &sp_p, opts);
assert!(&out == b"alpha,beta;x,gamma'y\n");
out.clear();
write_row(&mut out, raw_p.as_bytes(), &sp_p, tsv);
assert!(&out == b"alpha\tbeta;x\tgamma'y\n");
out.clear();
write_row(&mut out, raw_p.as_bytes(), &sp_p, SEMI_SQ);
assert!(&out == b"alpha;'beta;x';'gamma''y'\n");
out.clear();
write_row(&mut out, raw_p.as_bytes(), &sp_p, deg);
assert!(&out == b"alpha\"beta;x\"gamma'y\n");
out.clear();
write_row(&mut out, b"a\"b", &[FieldSpan { start: 0, end: 1, quoting: Quoting::Plain }, FieldSpan { start: 2, end: 3, quoting: Quoting::Plain }], deg);
assert!(&out == b"a\"b\n");
out.clear();
write_row(&mut out, raw_p.as_bytes(), &[sp_p[2], FieldSpan { start: 99, end: 50, quoting: Quoting::Escaped }, sp_p[0]], opts);
assert!(&out == b"gamma'y,,alpha\n");
let mut rb = Bytes::new();
rt::push_bytes(&mut rb, "\"\"\nalpha,beta,gamma\n01234567890123456789,abcdefghijklmnopqrstuvwxyz,ABCDEFGHIJKLMNOPQRSTUVWXYZ,98765432109876543210\nhas\ttab,plain\nk,\"he\"\"llo\",v\n".as_bytes());
push_rep(&mut rb, b'c', 140);
rt::push_bytes(&mut rb, ",end\n".as_bytes());
let rv = &rb[..];
let mut c1 = Cursor::new(0, 1);
let mut rec = OwnedRecord::new();
let mut w_csv = Bytes::new();
let mut w_tsv = Bytes::new();
while matches!(c1.next_record(rv, opts, &mut rec)?, Some(_)) {
write_record(&mut w_csv, &rec, opts);
write_record(&mut w_tsv, &rec, tsv);
}
let mut c2 = Cursor::new(0, 1);
let mut sp: Vec<FieldSpan> = Vec::new();
let mut w_rw = Bytes::new();
while matches!(c2.next_row(rv, opts, &mut sp)?, Some(_)) {
write_row(&mut w_rw, rv, &sp, tsv);
}
let mut want_tsv = Bytes::new();
rt::push_bytes(&mut want_tsv, "\"\"\nalpha\tbeta\tgamma\n01234567890123456789\tabcdefghijklmnopqrstuvwxyz\tABCDEFGHIJKLMNOPQRSTUVWXYZ\t98765432109876543210\n\"has\ttab\"\tplain\nk\t\"he\"\"llo\"\tv\n".as_bytes());
push_rep(&mut want_tsv, b'c', 140);
rt::push_bytes(&mut want_tsv, "\tend\n".as_bytes());
assert!(&w_csv == rv);
assert!(&w_tsv == &want_tsv);
assert!(&w_tsv == &w_rw);
let empty: Vec<Vec<Vec<u8>>> = Vec::new();
for &cfg in [opts, STRICT, tsv, SEMI_SQ_STRICT].iter() {
assert!(&rewrite_bytes(&format_rows_bytes(&empty, cfg), cfg)? == b"");
}
Ok(())
});
}

#[test]
fn writer_round_trips_and_stays_idempotent_on_seeded_rows() {
fn run(seed: u64) -> TestResult {
let alpha: [u8; 16] = [b',', b'\t', b';', b'"', b'\'', b'\r', b'\n', 0, 0xef, 0xbb, 0xbf, 0xff, 0x80, b'a', b'b', b' '];
let configs: [Options; 4] = [Options::rfc4180(), STRICT, Options::tsv(), SEMI_SQ_STRICT];
let mut t = Tape::fresh(seed);
for _ in 0u64..80 {
let cfg = configs[t.pick(configs.len() as u64) as usize];
let nrows = t.pick(8);
let mut rows: Vec<Vec<Vec<u8>>> = Vec::with_capacity(nrows as usize);
for _ in 0..nrows {
let shape = t.pick(10);
let ncols = if shape == 0 {
0
} else if shape <= 2 {
1
} else {
t.uint_span(1, 6)
};
let mut row: Vec<Vec<u8>> = Vec::with_capacity(ncols as usize);
for _ in 0..ncols {
let flen = if shape == 1 {
0
} else {
t.pick(16)
};
let mut f: Vec<u8> = Vec::with_capacity(flen as usize);
for _ in 0..flen {
f.push(alpha[t.pick(alpha.len() as u64) as usize]);
}
row.push(f);
}
rows.push(row);
}
let enc = format_rows_bytes(&rows, cfg);
let ev = &enc[..];
let (dec, _) = parse_all_fields(ev, cfg)?;
assert!(dec == rows);
assert_eq!(count_rows(ev, cfg)?, rows.len() as u64);
assert!(ev == &rewrite_bytes(ev, cfg)?);
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

// ---------------------------------------------------------------------------
// Unescape reference, kernels, and large-scratch streaming
// ---------------------------------------------------------------------------
#[test]
fn simd_unescape_into_matches_scalar_reference_across_short_fields_lone_quotes_and_high_bytes() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let mut out = Bytes::new();
let fill: [u8; 5] = [0xFF, 0x00, 0xA2, 0x23, b'm'];
for len in 0..26u64 {
for pos in 0..=len {
for &qrun in [1u64, 2].iter() {
let mut b = Bytes::with_capacity(32);
for i in 0..len {
rt::push_byte(&mut b, if i >= pos && i < pos + qrun {
b'"'
} else {
fill[(i % fill.len() as u64) as usize]
});
}
unescape_into(&b, opts, 0, b.len() as u64, &mut out);
assert!(&out == &ref_unescape(&b, b'"', 0, b.len() as u64));
}
}
}
let mut q256 = Bytes::with_capacity(260);
push_rep(&mut q256, b'"', 256);
for &n in [256u64, 255].iter() {
unescape_into(&q256, opts, 0, n, &mut out);
assert_eq!(out.len() as u64, 128);
assert!(&out == &ref_unescape(&q256, b'"', 0, n));
}
for &qch in [0xFFu8, 0x00].iter() {
let mut hi = Bytes::with_capacity(32);
rt::push_byte(&mut hi, 0);
rt::push_byte(&mut hi, 0x80);
push_rep(&mut hi, qch, 12);
rt::push_byte(&mut hi, 0xFE);
rt::push_byte(&mut hi, qch);
unescape_into(&hi, Options { quote: qch, delimiter: b',', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, 0, hi.len() as u64, &mut out);
assert!(&out == &ref_unescape(&hi, qch, 0, hi.len() as u64));
}
for &len in [15u64, 16, 17, 31, 32, 33, 47, 48, 49, 63, 64, 65, 79, 80, 81, 127, 128, 129, 143, 144].iter() {
for &pos in [0u64, 1, 14, 15, 16, 30, 31, 32, 46, 47, 48, 62, 63, 64, 78, 79, 80, 126, 127, 128].iter() {
if pos >= len {
continue;
}
for &run in [2u64, 1, 5, 4].iter() {
let mut b = Bytes::with_capacity((len + 8) as usize);
for i in 0..len {
rt::push_byte(&mut b, if i >= pos && i < pos + run {
b'"'
} else if (i % 9) == 4 {
0xFF
} else if (i % 9) == 7 {
0
} else {
b'a'
});
}
unescape_into(&b, opts, 0, b.len() as u64, &mut out);
assert!(&out == &ref_unescape(&b, b'"', 0, b.len() as u64));
}
}
}
let mut db = Bytes::new();
for _ in 0u64..15 {
rt::push_bytes(&mut db, "ab\"\"".as_bytes());
}
rt::push_bytes(&mut db, "xyz\"\"end".as_bytes());
unescape_into(&db, opts, 0, db.len() as u64, &mut out);
assert!(&out == &ref_unescape(&db, b'"', 0, db.len() as u64));
let mut dst = Bytes::new();
push_rep(&mut dst, 0, db.len() as u64 + 64);
let dsl = &mut dst[..];
let dn = unescape_to_slice(&db, b'"', dsl);
assert!(&dsl[..dn as usize] == &out);
let mut lone = Bytes::new();
for _ in 0u64..15 {
rt::push_bytes(&mut lone, "ab\"\"".as_bytes());
}
rt::push_bytes(&mut lone, "x\"yz".as_bytes());
unescape_into(&lone, opts, 0, lone.len() as u64, &mut out);
assert!(&out == &ref_unescape(&lone, b'"', 0, lone.len() as u64));
unescape_into(b"\"\"\"\"\"\"", opts, 0, 6, &mut out);
assert!(&out == b"\"\"\"");
unescape_into(b"a\"b\"", opts, 0, 4, &mut out);
assert!(&out == b"a\"b\"");
let mut big = Bytes::with_capacity(320);
push_rep(&mut big, b'p', 150);
rt::push_bytes(&mut big, "\"\"".as_bytes());
push_rep(&mut big, b'q', 140);
unescape_into(&big, opts, 0, big.len() as u64, &mut out);
assert_eq!(out.len() as u64, 291);
assert_eq!(out[149], b'p');
assert_eq!(out[150], b'"');
assert_eq!(out[151], b'q');
for &(s, e) in [(0u64, 5u64), (2, 9), (3, 3), (4, 2)].iter() {
rt::push_bytes(&mut out, "stale".as_bytes());
unescape_into(b"a\"\"b", opts, s, e, &mut out);
assert_eq!(out.len() as u64, 0);
}
unescape_into(b"a\"\"b", opts, 0, 4, &mut out);
assert!(&out == b"a\"b");
Ok(())
});
}

#[test]
fn unescape_kernels_cover_scalar_short_out_drop64_straddle_parity_short_paired_and_scratch_bounds() {
rt::testing::check(|| {
let opts = Options::rfc4180();
for &len in [32u64, 33, 62, 63].iter() {
for &kind in [UnescField::EndsAndMidEven, UnescField::EndsAndMidOdd, UnescField::AllPairsLead, UnescField::AllPairsTrail, UnescField::EndPair].iter() {
let f = make_unesc_field(len, kind, b'"');
for &prefix in [0u64, 17].iter() {
check_drop64(&f, prefix, 127, 128);
check_drop64(&f, prefix, 128, 128);
if matches!(kind, UnescField::EndsAndMidEven | UnescField::AllPairsTrail) {
check_drop64(&f, prefix, 63, 128);
check_drop64(&f, prefix, 64, 128);
check_drop64(&f, prefix, 128, 127);
}
}
}
}
for &kind in [UnescField::EndsAndMidEven, UnescField::AllPairsLead].iter() {
let f64 = make_unesc_field(64, kind, b'"');
check_drop64(&f64, 0, 128, 128);
check_drop64(&f64, 17, 128, 128);
}
let mut sc = Bytes::new();
push_rep(&mut sc, 0xCD, 128);
let sc_sl = &mut sc[..128];
let f63 = make_unesc_field(63, UnescField::AllPairsTrail, b'"');
let d63 = pad_unescape(&f63, 17, 65, 0);
assert_eq!(unescape_short_drops(&d63, 17, 63, drop_mask_of(&f63, b'"') | (1u64 << 63), sc_sl), 32);
assert!(&sc_sl[..32] == &ref_unescape(&f63, b'"', 0, 63));
let f32 = make_unesc_field(32, UnescField::EndsAndMidEven, b'"');
let d32 = pad_unescape(&f32, 17, 96, 0);
assert_eq!(unescape_short_drops(&d32, 17, 32, drop_mask_of(&f32, b'"') | (1u64 << 32) | (1u64 << 63), sc_sl), 29);
assert!(&sc_sl[..29] == &ref_unescape(&f32, b'"', 0, 32));
for &len in [32u64, 33, 62, 63, 64].iter() {
for &kind in [UnescField::EndsAndMidEven, UnescField::EndsAndMidOdd, UnescField::AllPairsLead, UnescField::AllPairsTrail].iter() {
let f = make_unesc_field(len, kind, b'"');
check_straddle(&f, 11, 127 - len, 4112);
check_straddle(&f, 11, 128 - len, 4112);
for &tail in [15u64, 16].iter() {
for &scl in [4111u64, 4112].iter() {
check_straddle(&f, 11, tail, scl);
}
}
}
}
check_straddle(&f63, 11, 65, 127);
check_straddle(&f63, 11, 65, 128);
let mut p1 = Bytes::new();
push_rep(&mut p1, b'a', 10);
rt::push_byte(&mut p1, b'"');
push_rep(&mut p1, b'b', 22);
let mut p2 = Bytes::new();
push_rep(&mut p2, b'a', 30);
rt::push_byte(&mut p2, b'"');
push_rep(&mut p2, b'b', 32);
let mut p3 = Bytes::new();
push_rep(&mut p3, b'a', 62);
rt::push_byte(&mut p3, b'"');
let mut p4 = Bytes::new();
push_rep(&mut p4, b'"', 63);
let mut p5 = Bytes::new();
push_rep(&mut p5, b'a', 10);
push_rep(&mut p5, b'"', 3);
push_rep(&mut p5, b'b', 27);
check_parity_rejected(&p1);
check_parity_rejected(&p2);
check_parity_rejected(&p3);
check_parity_rejected(&p4);
check_parity_rejected(&p5);
// Even-count separated lone quotes (len 34): only try_unescape_short_paired rejects it (unescape_straddle assumes paired quotes).
let mut p6 = Bytes::new();
push_rep(&mut p6, b'a', 10);
rt::push_byte(&mut p6, b'"');
push_rep(&mut p6, b'b', 5);
rt::push_byte(&mut p6, b'"');
push_rep(&mut p6, b'c', 17);
let even_d = pad_unescape(&p6, 0, 128 - 34, 0);
let mut even_sc = Bytes::new();
push_rep(&mut even_sc, 0xCD, 128);
let even_sl = &mut even_sc[..128];
assert_eq!(try_unescape_short_paired(&even_d, b'"', 0, 34, even_sl), u64::MAX);
let pos_d = pad_unescape(&f63, 0, 65, 0);
assert_eq!(try_unescape_short_paired(&pos_d, b'"', 0, 63, sc_sl), 32);
assert!(&sc_sl[..32] == &ref_unescape(&f63, b'"', 0, 63));
for &len in [32u64, 33, 62, 63, 64].iter() {
for &kind in [UnescField::EndsAndMidEven, UnescField::AllPairsTrail].iter() {
let f = make_unesc_field(len, kind, b'"');
for &plain_len in [124 - len, 125 - len, 12, 13].iter() {
let mut csv = Bytes::with_capacity(256);
push_rep(&mut csv, b'p', 50);
rt::push_bytes(&mut csv, ",\"".as_bytes());
rt::push_bytes(&mut csv, &f);
rt::push_bytes(&mut csv, "\",".as_bytes());
push_rep(&mut csv, b't', plain_len);
rt::push_byte(&mut csv, b'\n');
assert_all_entry_parity(&csv, opts)?;
}
}
}
let inb = make_unesc_field(61, UnescField::EndsAndMidEven, b'"');
for &plain_len in [63u64, 64].iter() {
let mut csv = Bytes::with_capacity(256);
rt::push_byte(&mut csv, b'"');
rt::push_bytes(&mut csv, &inb);
rt::push_bytes(&mut csv, "\",".as_bytes());
push_rep(&mut csv, b't', plain_len);
rt::push_byte(&mut csv, b'\n');
assert_all_entry_parity(&csv, opts)?;
}
for &prefix in [0u64, 7, 17].iter() {
for &avail in [127u64, 128].iter() {
for &need in [1u64, 2, 15, 16, 63, 64].iter() {
for &kind in [UnescField::Clean, UnescField::EndsAndMidOdd, UnescField::LoneAt0And2, UnescField::EndTriple, UnescField::AllQuotes].iter() {
let f = make_unesc_field(need, kind, b'"');
let data = pad_unescape(&f, prefix, avail - need, b'"');
let want = ref_unescape(&f, b'"', 0, need);
let short = try_unescape_short_paired(&data, b'"', prefix, need, sc_sl);
let paired = kind.is_paired(need);
if need <= 63 && avail >= 128 && paired {
assert_eq!(short, want.len() as u64);
assert!(&sc_sl[..short as usize] == &want);
} else {
assert_eq!(short, u64::MAX);
}
for &init_len in [0u64, 16, 127, 128, 192].iter() {
let mut out = Bytes::new();
push_rep(&mut out, 0xCD, init_len);
unescape_into(&data, opts, prefix, prefix + need, &mut out);
assert!(&out == &want);
if init_len == 0 && need <= 63 && avail >= 128 {
assert!(out.capacity() >= 128);
}
}
}
}
}
}
for &avail in [127u64, 128].iter() {
for &kind in [UnescField::EndsAndMidOdd, UnescField::LoneAt0And2, UnescField::EndTriple].iter() {
let mut f = make_unesc_field(63, kind, b'\'');
f[5] = b'"';
let data = pad_unescape(&f, 0, avail - 63, b'\'');
let mut out = Bytes::new();
unescape_into(&data, Options { quote: b'\'', delimiter: b',', strict_quotes: false, max_field_bytes: 16_777_216, max_fields_per_row: 65_536, track_lines: true }, 0, 63, &mut out);
assert!(&out == &ref_unescape(&f, b'\'', 0, 63));
assert!(rt::bytes::find_byte(&out, 0, out.len() as u64, b'"') < out.len() as u64);
}
}
let mut b128 = Bytes::with_capacity(128);
push_rep(&mut b128, b'x', 128);
let mut sc127 = Bytes::new();
push_rep(&mut sc127, 0xCD, 127);
let sc127_sl = &mut sc127[..127];
assert_eq!(try_unescape_short_paired(&b128, b'"', 0, 0, sc_sl), u64::MAX);
assert_eq!(try_unescape_short_paired(&b128, b'"', 129, 1, sc_sl), u64::MAX);
assert_eq!(try_unescape_short_paired(&b128, b'"', 0, 1, sc127_sl), u64::MAX);
assert_eq!(try_unescape_short_paired(&b128, b'"', 0, 1, sc_sl), 1);
// Direct check of the internal unescape_scalar short-buffer guard (out.len < src.len).
let mut short_out: [u8; 3] = [0, 0, 0];
assert_eq!(unescape_scalar(b"a\"\"bcdef", b'"', &mut short_out, 0, 0), 3);
assert!(&short_out == b"a\"b");
Ok(())
});
}

#[test]
fn fieldsink_unescape_delivers_collapsed_quotes_from_tiny_to_16_kib_fields() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let mut b1 = Bytes::with_capacity(6000);
rt::push_bytes(&mut b1, "\"a\"\"b\",\"01234567\"\"89abcdef\",\"tail_no_q_after_escape\"\"12345\"\n\"".as_bytes());
for _ in 0u64..900 {
rt::push_bytes(&mut b1, "abc\"\"".as_bytes());
}
rt::push_bytes(&mut b1, "end\"\n".as_bytes());
assert_all_entry_parity(&b1, opts)?;
let mut b2 = Bytes::with_capacity(40000);
rt::push_byte(&mut b2, b'"');
push_rep(&mut b2, b'A', 2500);
rt::push_bytes(&mut b2, "\"\"".as_bytes());
push_rep(&mut b2, b'B', 2500);
rt::push_bytes(&mut b2, "\",plain_long_".as_bytes());
push_rep(&mut b2, b'C', 300);
rt::push_bytes(&mut b2, "\n\"".as_bytes());
for _ in 0u64..4200 {
rt::push_bytes(&mut b2, "xy\"\"".as_bytes());
}
rt::push_bytes(&mut b2, "\",end\n\"a\"\"b\",ok\n".as_bytes());
let mut ds = DigestSink { decode: FieldDecode::Unescape, rows: 0, fields: 0, bytes: 0, plain: 0, quoted: 0, escaped: 0, bad_len: 0, bad_line: 0, last_line: 0, max_line: 0, hash: FNV_INIT, line_hash: FNV_INIT };
assert_eq!(scan_all(&b2, opts, &mut ds)?.rows, 3);
assert_eq!(ds.bytes, 17920);
assert_all_entry_parity(&b2, opts)?;
let mut b3 = Bytes::with_capacity(4096);
rt::push_bytes(&mut b3, "k,\"".as_bytes());
for _ in 0u64..150 {
rt::push_bytes(&mut b3, "0123456789abcdef\"\"xyz".as_bytes());
}
rt::push_bytes(&mut b3, "\",tail\n".as_bytes());
let mut ds3 = DigestSink { decode: FieldDecode::Unescape, rows: 0, fields: 0, bytes: 0, plain: 0, quoted: 0, escaped: 0, bad_len: 0, bad_line: 0, last_line: 0, max_line: 0, hash: FNV_INIT, line_hash: FNV_INIT };
assert!(scan_all(&b3, opts, &mut ds3)? == (ScanStats { rows: 1, fields: 3, line: 2 }));
assert_eq!(ds3.bytes, 3005);
Ok(())
});
}

// ---------------------------------------------------------------------------
// 64-byte and 256-byte SIMD seams, chunked indexing, and budgets
// ---------------------------------------------------------------------------
#[test]
fn quote_runs_closing_quote_seams_and_field_caps_hold_across_64_byte_blocks() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let mut out = Bytes::new();
let mut spans: Vec<FieldSpan> = Vec::new();
let runs: [(u64, u64, u64); 12] = [(63, 2, 10), (63, 2, 0), (61, 3, 0), (61, 4, 8), (60, 4, 5), (60, 5, 0), (62, 2, 0), (62, 3, 0), (0, 64, 0), (0, 128, 0), (0, 256, 0), (1, 256, 3)];
for lead in 0..2u64 {
let lp = if lead == 0 {
"\"\""
} else {
"\n"
};
for &n in [0u64, 1, 61, 62, 63, 64, 65, 126, 127, 128, 129].iter() {
for &tail_len in [0u64, 70].iter() {
let mut b = Bytes::with_capacity(256);
rt::push_byte(&mut b, b'"');
rt::push_bytes(&mut b, lp.as_bytes());
{ let ch = b'x'; push_rep(&mut b, ch, n) };
let want_end = b.len() as u64;
rt::push_byte(&mut b, b'"');
if tail_len > 0 {
rt::push_bytes(&mut b, ",after,".as_bytes());
{ let ch = b'z'; push_rep(&mut b, ch, tail_len) };
}
let r = first_row(&b, opts, &mut spans)?;
assert!(spans[0] == (FieldSpan { start: 1, end: want_end, quoting: if lead == 0 {
Quoting::Escaped
} else {
Quoting::Quoted
} }));
assert_eq!(r.line, 1 + lead);
assert_cursor_eq_parse(&b, opts)?;
}
}
for &(pad, nq, after_y) in runs.iter() {
let mut b = Bytes::with_capacity(400);
rt::push_byte(&mut b, b'"');
rt::push_bytes(&mut b, lp.as_bytes());
{ let ch = b'a'; push_rep(&mut b, ch, pad) };
{ let ch = b'"'; push_rep(&mut b, ch, nq) };
if (nq % 2) == 0 {
{ let ch = b'y'; push_rep(&mut b, ch, after_y) };
rt::push_byte(&mut b, b'"');
}
let want_end = b.len() as u64 - 1;
rt::push_bytes(&mut b, ",ok\n".as_bytes());
{ let ch = b'w'; push_rep(&mut b, ch, 80) };
let bv = &b[..];
let r = first_row(bv, opts, &mut spans)?;
assert_eq!(r.fields, 2);
assert_eq!(r.line, 2 + lead);
assert_eq!(spans.len() as u64, 2);
assert!(spans[0] == (FieldSpan { start: 1, end: want_end, quoting: Quoting::Escaped }));
assert!(&bv[spans[1].start as usize..spans[1].end as usize] == b"ok");
unescape_into(bv, opts, 1, want_end, &mut out);
assert!(&out == &ref_unescape(bv, b'"', 1, want_end));
assert_cursor_eq_parse(bv, opts)?;
}
for mode in 0..5u64 {
let mut b = Bytes::with_capacity(260);
rt::push_byte(&mut b, b'"');
rt::push_bytes(&mut b, lp.as_bytes());
{ let ch = b'a'; push_rep(&mut b, ch, if mode == 4 {
29
} else {
63
}) };
rt::push_bytes(&mut b, (if mode == 0 {
"\r\nbbbbb\""
} else if mode == 1 {
"\rx\""
} else if mode == 2 {
"\r\r\n\""
} else {
"\r\""
}).as_bytes());
rt::push_byte(&mut b, b'\n');
{ let ch = b'p'; push_rep(&mut b, ch, 70) };
let r = first_row(&b, opts, &mut spans)?;
assert_eq!(r.line, 1 + count_newlines(&b, 0, r.next));
assert_cursor_eq_parse(&b, opts)?;
}
}
for &cap in [63u64, 64, 65, 127, 128, 129].iter() {
let o = Options { max_field_bytes: cap, max_fields_per_row: 8, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };
for kind in 0..3u64 {
let mut ok = Bytes::with_capacity((cap + 16) as usize);
rt::push_byte(&mut ok, b'"');
if kind == 0 {
push_rep(&mut ok, b'a', cap);
} else if kind == 1 {
rt::push_bytes(&mut ok, "\"\"".as_bytes());
push_rep(&mut ok, b'a', cap - 2);
} else {
rt::push_bytes(&mut ok, "\"\"".as_bytes());
push_rep(&mut ok, b'a', cap - 4);
rt::push_bytes(&mut ok, "\"\"".as_bytes());
}
rt::push_byte(&mut ok, b'"');
{
assert!(matches!(parse_all_error(&ok, o), None));
assert_eq!(count_rows(&ok, o)?, 1);
}
rt::push_bytes(&mut ok, ",next".as_bytes());
assert_cursor_eq_parse(&ok, o)?;
let mut bad = Bytes::with_capacity((cap + 16) as usize);
rt::push_byte(&mut bad, b'"');
if kind == 0 {
push_rep(&mut bad, b'a', cap + 1);
} else if kind == 1 {
rt::push_bytes(&mut bad, "\"\"".as_bytes());
push_rep(&mut bad, b'a', cap - 1);
} else {
rt::push_bytes(&mut bad, "\"\"".as_bytes());
push_rep(&mut bad, b'a', cap - 3);
rt::push_bytes(&mut bad, "\"\"".as_bytes());
}
rt::push_bytes(&mut bad, "\",tail".as_bytes());
assert!(parse_all_error(&bad, o) == (Some(Error::FieldTooLarge { line: 1, offset: 1 })));
}
let mut unc = Bytes::with_capacity((cap + 8) as usize);
rt::push_bytes(&mut unc, "\"\"\"".as_bytes());
push_rep(&mut unc, b'u', cap - 2);
{
assert!(parse_all_error(&unc, o) == (Some(Error::UnclosedQuote { line: 1, offset: 1 })));
}
rt::push_byte(&mut unc, b'u');
assert!(parse_all_error(&unc, o) == (Some(Error::FieldTooLarge { line: 1, offset: 1 })));
}
let mut wide = Bytes::with_capacity(160);
rt::push_bytes(&mut wide, "x,".as_bytes());
push_rep(&mut wide, b'a', 64);
rt::push_bytes(&mut wide, ",z,w,q,r,s,t,u,v,1,2,3,4,5,6,7,8,9,0,a,b,c,d,e,f,g,h,i,j,k,l\n".as_bytes());
assert!(parse_all_error(&wide, Options { max_field_bytes: 62, max_fields_per_row: 64, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true }) == (Some(Error::FieldTooLarge { line: 1, offset: 3 })));
assert!(parse_all_error(&wide, Options { max_field_bytes: 63, max_fields_per_row: 64, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true }) == (Some(Error::FieldTooLarge { line: 1, offset: 3 })));
assert!(matches!(parse_all_error(&wide, Options { max_field_bytes: 64, max_fields_per_row: 64, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true }), None));
assert!(matches!(parse_all_error(&wide, Options { max_field_bytes: 65, max_fields_per_row: 64, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true }), None));
let edge_in = "\"a\r\r\nb\",\"c\n\rd\",\"e\r\"\n\"f\r\"\r\nlast";
let (er, el) = parse_all_fields(edge_in.as_bytes(), opts)?;
assert_eq!(er.len() as u64, 3);
assert_eq!(el, 9);
assert_eq!(el, 1 + count_newlines(edge_in.as_bytes(), 0, edge_in.len() as u64));
assert_eq!(er[0].len() as u64, 3);
assert_eq!(er[1].len() as u64, 1);
assert_eq!(er[2].len() as u64, 1);
assert!(&er[0][0] == b"a\r\r\nb");
assert!(&er[0][1] == b"c\n\rd");
assert!(&er[0][2] == b"e\r");
assert!(&er[1][0] == b"f\r");
assert!(&er[2][0] == b"last");
let mut row57 = Bytes::with_capacity(256);
rt::push_bytes(&mut row57, "a,\"b,c\nd\",e,f,g,h,i,j,k,l,m,n,o,p,q,r,s,t,u,v,w,x,y,z,\"0123456\",after,".as_bytes());
for _ in 0u64..30 {
rt::push_bytes(&mut row57, "v,".as_bytes());
}
let v57 = &row57[..];
let r57 = first_row(v57, opts, &mut spans)?;
assert_eq!(r57.fields, 57);
assert_eq!(spans.len() as u64, 57);
assert_eq!(r57.line, 2);
assert_eq!(r57.next, v57.len() as u64);
assert!(&v57[spans[0].start as usize..spans[0].end as usize] == b"a");
assert!(!matches!(spans[1].quoting, Quoting::Plain));
assert!(&v57[spans[1].start as usize..spans[1].end as usize] == b"b,c\nd");
assert!(&v57[spans[2].start as usize..spans[2].end as usize] == b"e");
assert!(!matches!(spans[24].quoting, Quoting::Plain));
assert!(&v57[spans[24].start as usize..spans[24].end as usize] == b"0123456");
assert!(&v57[spans[25].start as usize..spans[25].end as usize] == b"after");
assert_eq!(spans[56].start, v57.len() as u64);
assert_eq!(spans[56].end, v57.len() as u64);
let mut c63 = Bytes::with_capacity(132);
rt::push_byte(&mut c63, b'"');
push_rep(&mut c63, b'a', 62);
rt::push_bytes(&mut c63, "\"\r\n".as_bytes());
push_rep(&mut c63, b'x', 64);
rt::push_byte(&mut c63, b'\n');
{
let mut noop = NoopSink {  };
assert!(scan_all(&c63, STRICT, &mut noop)? == (ScanStats { rows: 2, fields: 2, line: 3 }));
assert_eq!(count_rows(&c63, STRICT)?, 2);
assert!(count_rows_prefix(&(&c63)[..66], 0, 1, STRICT, true)? == (CountResult { consumed: 66, rows: 1, line: 2 }));
}
c63.truncate(64);
push_rep(&mut c63, b'x', 64);
for len in 65..129u64 {
let wt: Option<Error> = Some(Error::TrailingAfterQuote { line: 1, offset: 65 });
assert!(scan_all_error(&(&c63)[..len as usize], STRICT) == wt);
assert!(count_rows_error(&(&c63)[..len as usize], STRICT) == wt);
}
for pad in 44..73u64 {
for v in 0..4u64 {
let mut b = Bytes::with_capacity(384);
{ let ch = b'p'; push_rep(&mut b, ch, pad) };
rt::push_byte(&mut b, b',');
if v == 0 {
rt::push_bytes(&mut b, "\"short_unescaped\"".as_bytes());
} else if v == 1 {
rt::push_bytes(&mut b, "\"short_\"\"escaped\"\"_ok\"".as_bytes());
} else if v == 2 {
rt::push_bytes(&mut b, "\"multi\r\nline\nin\rreg\"".as_bytes());
} else {
rt::push_byte(&mut b, b'"');
{ let ch = b'L'; push_rep(&mut b, ch, 75) };
rt::push_bytes(&mut b, "\"\"tail\"".as_bytes());
}
rt::push_bytes(&mut b, ",\"back_to_back_1\",\"back_\"\"2\"\"\nline\",\"".as_bytes());
{ let ch = b'Q'; push_rep(&mut b, ch, 80) };
rt::push_bytes(&mut b, "\",end\r\nnext,row\n".as_bytes());
let sv = &b[..];
assert_cursor_eq_parse(sv, opts)?;
let mut seen_rows: u64 = 0;
for_each_row(sv, opts, |r, fields| {
assert_eq!(r.fields, fields.len() as u64);
seen_rows += 1;
})?;
assert_eq!(seen_rows, 2);
assert_eq!(count_rows(sv, opts)?, 2);
}
}
for pad in 0..80u64 {
let mut b = Bytes::with_capacity(320);
{ let ch = b'p'; push_rep(&mut b, ch, pad) };
rt::push_bytes(&mut b, ",\"back\"\"quote\",\"".as_bytes());
{ let ch = b'x'; push_rep(&mut b, ch, 60) };
rt::push_bytes(&mut b, "\"\"escaped\"\"yyy\",".as_bytes());
{ let ch = b'z'; push_rep(&mut b, ch, 70) };
rt::push_bytes(&mut b, ",\r\nnext,row\n".as_bytes());
assert_cursor_eq_parse(&b, opts)?;
assert_cursor_eq_parse(&b, STRICT)?;
let mut rs = rec_sink_new(true);
assert!(scan_all(&b, opts, &mut rs)? == (ScanStats { rows: 2, fields: 7, line: 3 }));
assert!(!rs.field_count_mismatch);
assert!(matches!(rs.quotings[0][1], Quoting::Escaped));
assert!(&rs.rows[0][1] == b"back\"quote");
}
Ok(())
});
}

#[test]
fn upper_half_lanes_256_byte_fast_paths_and_680_case_boundary_sweep_match_oracle() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let mut spans: Vec<FieldSpan> = Vec::new();
let mut noop = NoopSink {  };
let mut rb = Bytes::with_capacity(128);
for i in 0u64..64 {
rt::push_byte(&mut rb, if i == 0 || i == 15 || i == 16 || i == 31 || i == 32 || i == 47 || i == 48 || i == 62 {
b','
} else if i == 63 {
b'\n'
} else {
b'a'
});
}
push_rep(&mut rb, b'z', 20);
rt::push_byte(&mut rb, b'\n');
let rv = &rb[..];
assert_eq!(count_rows(rv, opts)?, 2);
let r0 = first_row(rv, opts, &mut spans)?;
assert_eq!(r0.fields, 9);
assert_eq!(r0.next, 64);
assert_eq!(spans.len() as u64, 9);
assert_eq!(spans[0].start, 0);
assert_eq!(spans[0].end, 0);
assert_eq!(spans[3].start, 17);
assert_eq!(spans[3].end, 31);
assert_eq!(spans[4].start, 32);
assert_eq!(spans[4].end, 32);
assert_eq!(spans[7].start, 49);
assert_eq!(spans[7].end, 62);
assert_eq!(spans[8].start, 63);
assert_eq!(spans[8].end, 63);
assert_cursor_eq_parse(rv, opts)?;
for &pad in [29u64, 30, 31, 45, 46, 47, 60, 61, 62].iter() {
let mut qb = Bytes::with_capacity(160);
rt::push_byte(&mut qb, b'"');
push_rep(&mut qb, b'x', pad);
rt::push_bytes(&mut qb, "\"\"\r\n".as_bytes());
push_rep(&mut qb, b'y', 40);
rt::push_bytes(&mut qb, "\",tail\n".as_bytes());
let qv = &qb[..];
assert_eq!(count_rows(qv, opts)?, 1);
let qr = first_row(qv, opts, &mut spans)?;
assert_eq!(qr.fields, 2);
assert_eq!(qr.line, 3);
assert!(spans[0].quoting == Quoting::Escaped);
assert!(spans[1].quoting == Quoting::Plain);
assert!(&qv[spans[1].start as usize..spans[1].end as usize] == b"tail");
assert_cursor_eq_parse(qv, opts)?;
if pad <= 48 {
let mut tb = Bytes::with_capacity(64);
rt::push_byte(&mut tb, b'"');
push_rep(&mut tb, b'q', pad);
rt::push_bytes(&mut tb, "\"\"\n\"\n".as_bytes());
let tv = &tb[..];
assert!(tv.len() < 64);
assert_eq!(count_rows(tv, opts)?, 1);
assert_cursor_eq_parse(tv, opts)?;
}
}
let pats: [Str; 10] = [Str::lit(",\"a\"\"b\",tail\n"), Str::lit(",\"a\"\"\"\"b\",tail\r\n"), Str::lit(",\"x\r\ny\",z\r\n"), Str::lit(",\"x\ry\",z\r"), Str::lit(",\"\",,\"\"\"\",end\n"), Str::lit(",ab\"cd,ef\"gh\n"), Str::lit(",\"ab\"cd,ef\n"), Str::lit(",\"line1\"\"\n\"\"line2\",ok\r\nr2a,r2b\r\n"), Str::lit("\r\n\r\nnext,row\n"), Str::lit(",\"a,b\"\"c,d\",e,\"f\"\"g\"\n\"h\",\"i\"\n")];
for pat in pats.iter() {
for pad in 0..68u64 {
let mut b = Bytes::with_capacity(256);
{ let ch = b'p'; push_rep(&mut b, ch, pad) };
rt::push_bytes(&mut b, pat.as_bytes());
assert_all_entry_parity(&b, opts)?;
}
}
let mut hand = Bytes::with_capacity(4096);
let mut pad: u64 = 0;
while pad < 64 {
push_rep(&mut hand, b'p', pad);
rt::push_bytes(&mut hand, ",\"s1\"\"short\",\"single_pair_over_32_bytes_0123456789\"\"abcdef\",\"m\"\"1234567890123\"\"45678901234567\"\"89\",\"0123456789abcde\"\"f0123456789abcde\"\"xyz\"\r\n".as_bytes());
pad += 7;
}
rt::push_bytes(&mut hand, "pre,\"".as_bytes());
for _ in 0u64..75 {
rt::push_bytes(&mut hand, "abcd\"\"\n".as_bytes());
}
rt::push_bytes(&mut hand, "tail\",post\r\n\"eof1\"\"ok\",\"eof\"\"multi\"\"tail\"".as_bytes());
assert_eager_lazy_parity(&hand, opts)?;
let mut align = Bytes::with_capacity(4096);
for p in 0..70u64 {
push_rep(&mut align, b'p', p);
rt::push_bytes(&mut align, ",\"a\"\"b\nc\",\r\n".as_bytes());
if (p % 3) == 0 {
rt::push_bytes(&mut align, "x,\"y\r\nz\"\r\n".as_bytes());
}
if (p % 5) == 0 {
rt::push_bytes(&mut align, "\"esc\"\"q\",tail\n".as_bytes());
}
}
rt::push_bytes(&mut align, "last,\"no_final_nl\"".as_bytes());
assert_eager_lazy_parity(&align, opts)?;
for &q_at in [0u64, 31, 32, 63, 64, 255, 256].iter() {
let mut b = Bytes::with_capacity(600);
while b.len() as u64 + 4 <= q_at {
rt::push_bytes(&mut b, "a,b\n".as_bytes());
}
if (b.len() as u64) < q_at {
while b.len() as u64 + 1 < q_at {
rt::push_byte(&mut b, b'x');
}
rt::push_byte(&mut b, b',');
}
assert_eq!(b.len() as u64, q_at);
rt::push_bytes(&mut b, "\"q\nin\nquote\",ok\n".as_bytes());
for _ in 0u64..40 {
rt::push_bytes(&mut b, "1,2,3,4,5,6,7,8\n".as_bytes());
}
assert_all_entry_parity(&b, opts)?;
}
for &split_at in [63u64, 255].iter() {
let mut b = Bytes::with_capacity(400);
{ let ch = b'a'; push_rep(&mut b, ch, split_at) };
rt::push_bytes(&mut b, "\r\nc,d\n".as_bytes());
for _ in 0u64..10 {
rt::push_bytes(&mut b, "e,f\n".as_bytes());
}
assert_all_entry_parity(&b, opts)?;
}
let mut full = Bytes::with_capacity(400);
while full.len() < 320 {
rt::push_bytes(&mut full, "12,abc,4567,z\n".as_bytes());
}
for n in 250..=300u64 {
assert_all_entry_parity(&(&full)[..n as usize], opts)?;
}
let mut c256 = Bytes::with_capacity(260);
push_rep(&mut c256, b',', 256);
rt::push_byte(&mut c256, b'\n');
assert_eq!(scan_all(&c256, Options { max_field_bytes: 257, max_fields_per_row: 257, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true }, &mut noop)?.fields, 257);
assert!(scan_all_error(&c256, Options { max_field_bytes: 257, max_fields_per_row: 256, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true }) == (Some(Error::TooManyFields { line: 1, offset: 257 })));
let mut pr = Bytes::new();
for &l in [1u64, 63, 64, 65, 127, 128, 129, 200, 300].iter() {
for k in 0..l {
rt::push_byte(&mut pr, if (k % 17) == 5 {
b','
} else {
b'a'
});
}
rt::push_byte(&mut pr, b'\n');
}
rt::push_bytes(&mut pr, "q,\"ok\"\n".as_bytes());
push_rep(&mut pr, b'b', 70);
rt::push_bytes(&mut pr, ",\"b1\"\r\n".as_bytes());
push_rep(&mut pr, b'c', 150);
rt::push_bytes(&mut pr, ",\"b2\"\n".as_bytes());
let mut ds_l = DigestSink { decode: FieldDecode::Raw, rows: 0, fields: 0, bytes: 0, plain: 0, quoted: 0, escaped: 0, bad_len: 0, bad_line: 0, last_line: 0, max_line: 0, hash: FNV_INIT, line_hash: FNV_INIT };
let mut cl = Cursor::new(0, 0);
while matches!(cl.scan_row(&pr, LAZY, &mut ds_l)?, Some(_)) {}
let mut ds_0 = DigestSink { decode: FieldDecode::Raw, rows: 0, fields: 0, bytes: 0, plain: 0, quoted: 0, escaped: 0, bad_len: 0, bad_line: 0, last_line: 0, max_line: 0, hash: FNV_INIT, line_hash: FNV_INIT };
let mut c0 = Cursor::new(0, 0);
while matches!(c0.scan_row(&pr, opts, &mut ds_0)?, Some(_)) {}
let mut ds_1 = DigestSink { decode: FieldDecode::Raw, rows: 0, fields: 0, bytes: 0, plain: 0, quoted: 0, escaped: 0, bad_len: 0, bad_line: 0, last_line: 0, max_line: 0, hash: FNV_INIT, line_hash: FNV_INIT };
let mut c1 = Cursor::new(0, 1);
while matches!(c1.scan_row(&pr, opts, &mut ds_1)?, Some(_)) {}
assert_eq!(ds_l.rows, 12);
assert_eq!(ds_l.max_line, 0);
assert_eq!(ds_l.hash, ds_0.hash);
assert_eq!(ds_0.hash, ds_1.hash);
assert_eq!(c0.line, 12);
assert_eq!(c1.line, 13);
let mut qb = Bytes::new();
for i in 0..80u64 {
rt::push_bytes(&mut qb, "\"a\"\"b\",\"c\nd\",".as_bytes());
rt::bytes::bytes_::push_u64(&mut qb, i);
rt::push_bytes(&mut qb, "\r\n".as_bytes());
}
assert!(scan_all(&qb, opts, &mut noop)? == (ScanStats { rows: 80, fields: 240, line: 161 }));
assert_eq!(count_rows(&qb, opts)?, 80);
let mut offs: Vec<u64> = Vec::new();
assert_eq!(index_rows_prefix(&qb, 0, 1, opts, true, 16, 0, 0, &mut offs)?.rows, 80);
assert_eq!(offs.len() as u64, 5);
assert_eq!(offs[0], 0);
let mut qlf = Bytes::new();
for _ in 0u64..80 {
rt::push_bytes(&mut qlf, "\"a\",\"b\"\n".as_bytes());
}
let mut olf: Vec<u64> = Vec::new();
assert_eq!(index_rows_prefix(&qlf, 0, 1, opts, true, 16, 0, 0, &mut olf)?.rows, 80);
assert!(olf == vec![0, 128, 256, 384, 512]);
rt::push_bytes(&mut qlf, "\"bad\"x,1\n".as_bytes());
assert_eq!(count_rows(&qlf, opts)?, 81);
assert!(count_rows_error(&qlf, STRICT) == (Some(Error::TrailingAfterQuote { line: 81, offset: 646 })));
Ok(())
});
}

#[test]
fn seeded_64_byte_quoted_straddle_and_popcount_line_parity() {
fn run(seed: u64) -> TestResult {
let mut t = Tape::fresh(seed);
let cfg = Options { max_field_bytes: 4096, max_fields_per_row: 128, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };
let mut out = Bytes::with_capacity(256);
for _ in 0u64..48 {
let cap = t.uint_span(63, 129);
let mut b = Bytes::with_capacity(512);
for _ in 0u64..4 {
for col in 0..t.uint_span(1, 5) {
if col > 0 {
rt::push_byte(&mut b, b',');
}
if t.pick(3) == 0 {
{ let ch = b'u'; push_rep(&mut b, ch, t.pick(70)) };
} else {
rt::push_byte(&mut b, b'"');
let target = (cap + t.pick(10)) % 140;
while (b.len() as u64) < target || t.pick(5) != 0 {
let pick = t.pick(8);
if pick == 0 {
rt::push_bytes(&mut b, "\"\"".as_bytes());
} else if pick == 1 {
rt::push_bytes(&mut b, "\r\n".as_bytes());
} else if pick == 2 {
rt::push_byte(&mut b, b'\n');
} else if pick == 3 {
rt::push_byte(&mut b, b'\r');
} else if pick == 4 {
rt::push_byte(&mut b, b',');
} else {
{ let ch = b'x'; push_rep(&mut b, ch, t.uint_span(1, 17)) };
}
if b.len() > 360 {
break;
}
}
rt::push_byte(&mut b, b'"');
}
}
rt::push_bytes(&mut b, (if t.bool() {
"\r\n"
} else {
"\n"
}).as_bytes());
}
let v = &b[..];
assert_cursor_eq_parse(v, cfg)?;
let mut final_line: u64 = 1;
for_each_row(v, cfg, |r, fields| {
final_line = r.line;
for &sp in fields.iter() {
if matches!(sp.quoting, Quoting::Escaped) {
unescape_into(v, cfg, sp.start, sp.end, &mut out);
assert!(&out == &ref_unescape(v, b'"', sp.start, sp.end));
}
}
})?;
assert_eq!(final_line, 1 + count_newlines(v, 0, v.len() as u64));
}
Ok(())
}
rt::testing::check(|| (0..8).try_for_each(run));
}

#[test]
fn index_rows_prefix_checkpoints_and_manual_chunked_parsing_match_whole_buffer_scans() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let sample: &[u8] = b"a,b\r\n\"x\r\ny\",\"q\"\"\"\"r\"\r\n\r\n\"\"\r\n,tail,\r\"end\r\"\"\",\x00\xff\r\nlast";
let (want_rows, want_line) = parse_all_fields(sample, opts)?;
for split in 1..=sample.len() as u64 {
let (gr, gl) = parse_chunked_manual(sample, split, opts)?;
assert!(gr == want_rows);
assert_eq!(gl, want_line);
}
let ce: Option<Error> = match 'try_186: {
let _ = match parse_chunked_manual(b"\"abcdef", 3, CAP4) { Ok(v) => v, Err(e) => break 'try_186 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
assert!(ce == (Some(Error::FieldTooLarge { line: 1, offset: 1 })));
let mut b = Bytes::with_capacity(16384);
for i in 0..40u64 {
rt::bytes::bytes_::push_u64(&mut b, i);
rt::push_bytes(&mut b, ",plain_alpha,plain_beta,plain_gamma_1234567890\n".as_bytes());
}
for i in 40..80u64 {
rt::bytes::bytes_::push_u64(&mut b, i);
rt::push_bytes(&mut b, (if (i % 3) == 0 {
",\"line1\nwith \"\"quote\"\"\nline3\",mid,end\r\n"
} else if (i % 3) == 1 {
",\"simple,comma\",ok,tail\n"
} else {
",unquoted_row,val,ok\n"
}).as_bytes());
}
rt::push_bytes(&mut b, "80,\"last\"\"row\",ok,eof".as_bytes());
let data = &b[..];
let mut truth: Vec<u64> = Vec::new();
let mut cur = Cursor::new(0, 1);
let mut spans: Vec<FieldSpan> = Vec::new();
loop {
let start = cur.at;
if matches!(cur.next_row(data, opts, &mut spans)?, None) {
break;
}
truth.push(start);
}
assert_eq!(truth.len() as u64, 81);
for &stride in [1u64, 2, 7, 16, 256].iter() {
let mut offs: Vec<u64> = Vec::new();
let res = index_rows_prefix(data, 0, 1, opts, true, stride, 0, 100, &mut offs)?;
let expected_n = 80 / stride + 1;
assert_eq!(res.rows, 81);
assert_eq!(res.consumed, data.len() as u64);
assert_eq!(offs.len() as u64, expected_n);
for k in 0..expected_n {
assert_eq!(offs[k as usize], 100 + truth[(k * stride) as usize]);
}
let mut c_offs: Vec<u64> = Vec::new();
let mut carry = Bytes::new();
let mut at: u64 = 0;
let mut done: u64 = 0;
let mut ln: u64 = 1;
while at < data.len() as u64 {
let take = (data.len() as u64 - at).min(73);
let abs = at - carry.len() as u64;
rt::push_bytes(&mut carry, &data[at as usize..(at + take) as usize]);
at += take;
let cr = index_rows_prefix(&carry, 0, ln, opts, at >= data.len() as u64, stride, done, 100 + abs, &mut c_offs)?;
done += cr.rows;
ln = cr.line;
carry.drain(..cr.consumed as usize);
}
assert_eq!(done, 81);
assert!(c_offs == offs);
}
Ok(())
});
}

#[test]
fn count_rows_advances_its_lazy_line_anchor_linearly_with_zero_heap_allocation() {
rt::testing::check(|| {
let opts = Options { max_fields_per_row: 65, delimiter: b',', quote: b'"', strict_quotes: false, max_field_bytes: 16_777_216, track_lines: true };
let mut row_buf = Bytes::with_capacity(65);
push_rep(&mut row_buf, b',', 64);
rt::push_byte(&mut row_buf, b'\n');
let row = &row_buf[..];
let n_rows: u64 = 12_000;
let base_len = n_rows * 65;
let mut b = Bytes::with_capacity((base_len + 160) as usize);
for _ in 0..n_rows {
rt::push_bytes(&mut b, row);
}
{
assert_eq!(count_rows_linear_budget(&b, opts)?, n_rows);
assert_eq!(scan_all_noop_budget(&(&b)[..6500], opts)?.rows, 100);
assert_eq!(scan_all_noop_budget(b"\"a\"\"b\",c\n1,2\r\n", Options::rfc4180())?.rows, 2);
}
rt::push_bytes(&mut b, "a,\"unclosed\n".as_bytes());
{
assert!(count_rows_error(&b, opts) == (Some(Error::UnclosedQuote { line: n_rows + 1, offset: base_len + 3 })));
}
b.truncate(base_len as usize);
rt::push_byte(&mut b, b'"');
{ let ch = b'a'; push_rep(&mut b, ch, 62) };
{
assert!(count_rows_error(&b, opts) == (Some(Error::UnclosedQuote { line: n_rows + 1, offset: base_len + 1 })));
}
b.truncate(base_len as usize);
{ let ch = b','; push_rep(&mut b, ch, 65) };
rt::push_byte(&mut b, b'\n');
{ let ch = b'x'; push_rep(&mut b, ch, 64) };
{
assert!(count_rows_error(&b, opts) == (Some(Error::TooManyFields { line: n_rows + 1, offset: base_len + 66 })));
}
let mut mix = Bytes::with_capacity(512);
rt::push_bytes(&mut mix, row);
rt::push_bytes(&mut mix, "a,b\r\n\"m\nn\r\np\",c\r".as_bytes());
push_rep(&mut mix, b'q', 70);
rt::push_byte(&mut mix, b'\n');
rt::push_bytes(&mut mix, row);
rt::push_bytes(&mut mix, "ok,1\r\n".as_bytes());
let bad_at = mix.len() as u64;
push_rep(&mut mix, b',', 65);
rt::push_byte(&mut mix, b'\n');
assert_counters_match_scan(&mix, opts);
assert!(count_rows_error(&mix, opts) == (Some(Error::TooManyFields { line: 9, offset: bad_at + 66 })));
// One clean 64-byte block arms qfree so the 256-byte burst starts at base=64 (lf2 covers 192..255).
// Row 3 starts at byte 205 (1-based offset 206); 330 bytes fit max_field_bytes=330 while 331 fail.
let cap_opts = Options { max_field_bytes: 330, max_fields_per_row: 1024, delimiter: b',', quote: b'"', strict_quotes: false, track_lines: true };
let mut ok_buf = Bytes::new();
push_rep(&mut ok_buf, b'a', 63);
rt::push_byte(&mut ok_buf, b'\n');
push_rep(&mut ok_buf, b'a', 140);
rt::push_byte(&mut ok_buf, b'\n');
push_rep(&mut ok_buf, b'b', 330);
assert_eq!(count_rows(&ok_buf, cap_opts)?, 3);
rt::push_byte(&mut ok_buf, b'b');
assert!(count_rows_error(&ok_buf, cap_opts) == (Some(Error::FieldTooLarge { line: 3, offset: 206 })));
Ok(())
});
}

#[derive(Clone, Debug)]
pub(crate) struct ToggleSink {
pub(crate) decode: bool,
pub(crate) seen: u64,
pub(crate) second: Bytes,
pub(crate) second_q: Quoting,
}

impl FieldSink for ToggleSink {
fn unescape(&self) -> bool {
self.decode
}
fn on_field(&mut self, field: &[u8], _opts: Options, span: FieldSpan) {
if self.seen == 0 {
self.decode = !self.decode;
} else if self.seen == 1 {
rt::push_bytes(&mut self.second, field);
self.second_q = span.quoting;
}
self.seen += 1;
}
fn on_row(&mut self, _row: Row) {
}
}

#[test]
fn scan_all_keeps_the_entry_unescape_setting_when_a_sink_toggles_mid_scan() {
rt::testing::check(|| {
let mut buf = Bytes::with_capacity(64);
rt::push_bytes(&mut buf, "a,\"b\"\"c\"\n".as_bytes());
push_rep(&mut buf, b'x', 55);
let opts = Options::rfc4180();
let mut raw = ToggleSink { decode: false, second: Bytes::new(), seen: 0, second_q: Quoting::Plain };
let _ = scan_all(&buf, opts, &mut raw)?;
assert!(&raw.second == b"b\"\"c");
assert!(raw.second_q == Quoting::Escaped);
let mut dec = ToggleSink { decode: true, second: Bytes::new(), seen: 0, second_q: Quoting::Plain };
let _ = scan_all(&buf, opts, &mut dec)?;
assert!(&dec.second == b"b\"c");
assert!(dec.second_q == Quoting::Escaped);
Ok(())
});
}

#[test]
fn scan_all_keeps_entry_unescape_on_cold_and_tail_rows() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let mut cold = Bytes::with_capacity(16);
rt::push_bytes(&mut cold, "a,\"b\"\"c\"\n".as_bytes());
let mut raw = ToggleSink { decode: false, second: Bytes::new(), seen: 0, second_q: Quoting::Plain };
let _ = scan_all(&cold, opts, &mut raw)?;
assert!(&raw.second == b"b\"\"c");
let mut dec = ToggleSink { decode: true, second: Bytes::new(), seen: 0, second_q: Quoting::Plain };
let _ = scan_all(&cold, opts, &mut dec)?;
assert!(&dec.second == b"b\"c");
let mut tail = Bytes::with_capacity(128);
push_rep(&mut tail, b'x', 62);
rt::push_bytes(&mut tail, ",\"b\"\"c\"\n".as_bytes());
let mut t_raw = ToggleSink { decode: false, second: Bytes::new(), seen: 0, second_q: Quoting::Plain };
let _ = scan_all(&tail, opts, &mut t_raw)?;
assert!(&t_raw.second == b"b\"\"c");
let mut t_dec = ToggleSink { decode: true, second: Bytes::new(), seen: 0, second_q: Quoting::Plain };
let _ = scan_all(&tail, opts, &mut t_dec)?;
assert!(&t_dec.second == b"b\"c");
Ok(())
});
}

pub(crate) fn toggle_sink_reset(s: &mut ToggleSink) {
s.seen = 0;
s.second.clear();
}

#[test]
fn streaming_sink_keeps_entry_unescape_on_split_carry_and_finish_rows() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let mut split = StreamReader::new(opts);
let mut r1 = ToggleSink { decode: false, second: Bytes::new(), seen: 0, second_q: Quoting::Plain };
let _ = split.feed_sink(b"a,\"b\"\"c\"", &mut r1)?;
let _ = split.feed_sink(b"\n", &mut r1)?;
assert!(&r1.second == b"b\"\"c");
let mut split2 = StreamReader::new(opts);
let mut d1 = ToggleSink { decode: true, second: Bytes::new(), seen: 0, second_q: Quoting::Plain };
let _ = split2.feed_sink(b"a,\"b\"\"c\"", &mut d1)?;
let _ = split2.feed_sink(b"\n", &mut d1)?;
assert!(&d1.second == b"b\"c");
let mut carry = StreamReader::new(opts);
let mut c1 = ToggleSink { decode: false, second: Bytes::new(), seen: 0, second_q: Quoting::Plain };
let _ = carry.feed_sink(b"x", &mut c1)?;
let _ = carry.feed_sink(b"\n\"e\"\"f\"\n", &mut c1)?;
assert!(&c1.second == b"e\"\"f");
let mut carry2 = StreamReader::new(opts);
let mut c2 = ToggleSink { decode: true, second: Bytes::new(), seen: 0, second_q: Quoting::Plain };
let _ = carry2.feed_sink(b"x", &mut c2)?;
let _ = carry2.feed_sink(b"\n\"e\"\"f\"\n", &mut c2)?;
assert!(&c2.second == b"e\"f");
let mut fin = StreamReader::new(opts);
let mut f1 = ToggleSink { decode: false, second: Bytes::new(), seen: 0, second_q: Quoting::Plain };
let _ = fin.feed_sink(b"x,\"b\"\"c\"", &mut f1)?;
let _ = fin.finish_sink(&mut f1)?;
assert!(&f1.second == b"b\"\"c");
let mut fin2 = StreamReader::new(opts);
let mut f2 = ToggleSink { decode: true, second: Bytes::new(), seen: 0, second_q: Quoting::Plain };
let _ = fin2.feed_sink(b"x,\"b\"\"c\"", &mut f2)?;
let _ = fin2.finish_sink(&mut f2)?;
assert!(&f2.second == b"b\"c");
Ok(())
});
}

#[test]
fn streaming_sink_resamples_unescape_at_each_feed_entry() {
rt::testing::check(|| {
let opts = Options::rfc4180();
let mut sr = StreamReader::new(opts);
let mut s = ToggleSink { decode: false, second: Bytes::new(), seen: 0, second_q: Quoting::Plain };
let _ = sr.feed_sink(b"x,\"b\"\"c\"\n", &mut s)?;
assert!(s.decode && &s.second == b"b\"\"c");
toggle_sink_reset(&mut s);
let _ = sr.feed_sink(b"y,\"e\"\"f\"\n", &mut s)?;
assert!(!s.decode && &s.second == b"e\"f");
Ok(())
});
}
