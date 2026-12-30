//! `apps/bcsv/ops/stream.blood`.
use crate::*;

/// Column-dependent sinks are built only once the reader has decided the
/// first record. In particular, `count` never allocates spans or a row buffer.
#[derive(Debug)]
pub(crate) enum ActiveSink {
AwaitHeader(Cmd),
Count { rows: u64, cols: u64 },
Stats { stats: StatsSink, cols: u64 },
Select(SelectSink),
Filter(FilterSink),
Slice(SliceSink),
ToTsv(TsvSink),
ToJson(JsonSink),
Dump(DumpSink),
Finished,
}

#[derive(Debug)]
pub(crate) struct StreamState {
pub o: Opts,
pub opts: heme_csv_lib::Options,
pub reader: heme_csv_lib::StreamReader,
pub bom_done: bool,
pub bom_skipped: u64,
pub bom_buf: [u8; 3],
pub bom_len: u64,
pub fast_rows: u64,
pub fast_bytes: u64,
pub jkind: u8,
pub sink: ActiveSink,
}

pub(crate) fn slice_sink_for(o: &Opts, opts: heme_csv_lib::Options) -> SliceSink {
slice_sink(opts, o.start.unwrap_or(0), o.len, record_out(o.comment))
}

pub(crate) fn stream_new(o: Opts) -> Result<StreamState, Fault> {
let Action::Run(cmd) = o.action else {
return Err(Fault::Usage(Str::lit("missing command (try 'hcsv --help')")));
};
let opts = opts_of(&o);
let sink: ActiveSink = match cmd {
Cmd::Dump => ActiveSink::Dump(dump_sink()),
Cmd::ToTsv => ActiveSink::ToTsv(tsv_sink(opts, o.comment)),
Cmd::Slice if !o.headers => ActiveSink::Slice(slice_sink_for(&o, opts)),
Cmd::ToJson if !o.headers => ActiveSink::ToJson(json_sink()),
Cmd::Index => return Err(Fault::Usage(Str::lit("'index' requires a regular input file (cannot index stdin)"))),
Cmd::Count | Cmd::Headers | Cmd::Stats | Cmd::Select | Cmd::Filter | Cmd::Slice | Cmd::ToJson => ActiveSink::AwaitHeader(cmd),
};
Ok(StreamState { o, opts, reader: heme_csv_lib::StreamReader::with_capacity(opts, 4096), bom_done: false, bom_skipped: 0, bom_buf: [0u8; 3], bom_len: 0, fast_rows: 0, fast_bytes: 0, sink, jkind: 0 })
}

pub(crate) fn header_stats(o: &Opts, opts: heme_csv_lib::Options, data: &[u8], spans: &Vec<heme_csv_lib::FieldSpan>, width: u64) -> Result<StatsSink, Fault> {
let target = resolve_col(&o.args[0], data, spans, Some(width), o.headers, opts)?;
let mut stats = StatsSink { target, quote: opts.quote, values: Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 }, col: 0, has_pending: false, pending: 0.0 };
if !o.headers && target < spans.len() as u64 {
let sp = spans[target as usize];
if matches!(sp.quoting, heme_csv_lib::Quoting::Escaped) {
let mut scratch = Bytes::new();
heme_csv_lib::unescape_into(data, opts, sp.start, sp.end, &mut scratch);
stats.values.add(&scratch);
} else {
stats.values.add(sp.slice(data));
}
}
Ok(stats)
}

pub(crate) fn header_filter(o: &Opts, opts: heme_csv_lib::Options, data: &[u8], spans: &Vec<heme_csv_lib::FieldSpan>, width: u64, has_row: bool) -> Result<FilterSink, rt::OneOf2<Fault, IoError>> {
let op: FilterOp = match o.filter_op { Some(v) => v, None => return Err(rt::OneOf2::A(Fault::Usage(Str::lit("'filter' requires COL OP VAL (e.g. hcsv filter col '==' val [FILE])")))) };
let col = resolve_col(&o.args[0], data, spans, Some(width), o.headers, opts).map_err(rt::OneOf2::A)?;
let mut s = filter_sink(opts, o.comment, col, op, &o.args[2]);
if has_row && (o.headers || { let hint = s.flt_hint; let want_num = s.flt_num; row_matches_hint(data, spans, col, opts, op, &s.flt_val, hint, want_num, &mut s.scratch) }) {
write_row_for(&mut s.out, data, spans, opts, opts);
s.out.check().map_err(rt::OneOf2::B)?;
}
Ok(s)
}

pub(crate) fn emit_headers(data: &[u8], spans: &Vec<heme_csv_lib::FieldSpan>, opts: heme_csv_lib::Options) -> Result<(), IoError> {
let mut out = Out::new();
let mut scratch = Bytes::new();
for i in 0..spans.len() as u64 {
out.push_u64(i + 1);
out.push_byte(b'\t');
write_header_span(&mut out, data, spans[i as usize], opts, &mut scratch);
out.push_byte(b'\n');
out.check()?;
}
out.flush()
}

pub(crate) fn stream_setup_header(st: &mut StreamState) -> Result<bool, rt::OneOf3<heme_csv_lib::Error, Fault, IoError>> {
let ActiveSink::AwaitHeader(cmd) = st.sink else {
return Ok(true);
};
if let Some(marker) = st.o.comment {
if !st.reader.skip_comments(marker) {
return Ok(false);
}
}
let header_line = st.reader.line();
let mut spans: Vec<heme_csv_lib::FieldSpan> = Vec::new();
let step = 'try_2: {
Ok(if matches!(cmd, Cmd::Count) {
let mut noop = heme_csv_lib::NoopSink {  };
match st.reader.scan_row(&mut noop) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }
} else {
match st.reader.next_row(&mut spans) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }
})
}.map_err(|e| rt::OneOf3::A(e.shifted(st.bom_skipped)))?;
let width: u64 = match step {
heme_csv_lib::StreamStep::NeedMore => return Ok(false),
heme_csv_lib::StreamStep::Eof => 0,
heme_csv_lib::StreamStep::Row(row) => row.fields,
};
let has_row = matches!(step, heme_csv_lib::StreamStep::Row(..));
let data = st.reader.buffer();
let opts = st.opts;
st.sink = match cmd {
Cmd::Count => ActiveSink::Count { rows: if has_row && !st.o.headers {
1
} else {
0
}, cols: width },
Cmd::Stats => ActiveSink::Stats { stats: header_stats(&st.o, opts, data, &spans, width).map_err(rt::OneOf3::B)?, cols: spans.len() as u64 },
Cmd::Headers => {
emit_headers(data, &spans, opts).map_err(rt::OneOf3::C)?;
ActiveSink::Finished
},
Cmd::Select => {
let cols = resolve_cols(&st.o.args[0], data, &spans, Some(width), st.o.headers, opts).map_err(rt::OneOf3::B)?;
let mut s = select_sink(opts, st.o.comment, cols);
if has_row {
let bom: LeadingBom = if !st.o.bom && header_line == 1 {
LeadingBom::KeepRaw
} else {
LeadingBom::Quote
};
write_selected(&mut s.out, data, &spans, &s.cols, opts, bom).map_err(rt::OneOf3::C)?;
}
ActiveSink::Select(s)
},
Cmd::Filter => ActiveSink::Filter(header_filter(&st.o, opts, data, &spans, width, has_row).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf3::B(e), rt::OneOf2::B(e) => rt::OneOf3::C(e) })?),
Cmd::Slice => {
let mut s = slice_sink_for(&st.o, opts);
if has_row {
write_row_for(&mut s.out, data, &spans, opts, opts);
s.out.check().map_err(rt::OneOf3::C)?;
}
ActiveSink::Slice(s)
},
Cmd::ToJson => {
let mut s = json_sink();
if has_row {
s.jhdr = json_header_build(data, &spans, opts);
s.jhdr.err_line = s.jhdr.err_line + header_line - 1;
}
s.cur_line = st.reader.line();
ActiveSink::ToJson(s)
},
Cmd::Index | Cmd::Dump | Cmd::ToTsv => ActiveSink::Finished,
};
Ok(true)
}

/// With comments, pull one record at a time so only the parser decides where a
/// record starts. Otherwise feed the whole slice, or drain the reader on an empty slice.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ReadMode {
Pull,
Chunk,
}

pub(crate) fn consume<S: heme_csv_lib::FieldSink>(reader: &mut heme_csv_lib::StreamReader, slice: &[u8], mode: ReadMode, sink: &mut S) -> Result<u64, heme_csv_lib::Error> {
if matches!(mode, ReadMode::Pull) {
return Ok(match reader.scan_row(sink)? {
heme_csv_lib::StreamStep::Row(..) => 1,
heme_csv_lib::StreamStep::NeedMore | heme_csv_lib::StreamStep::Eof => 0,
});
}
Ok(reader.feed_sink(slice, sink)?.rows)
}

pub(crate) fn project_quoted<S: heme_csv_lib::QuotedSink + heme_csv_lib::PlainSink + heme_csv_lib::FieldSink>(reader: &mut heme_csv_lib::StreamReader, slice: &[u8], mode: ReadMode, sink: &mut S) -> Result<u64, heme_csv_lib::Error> {
if matches!(mode, ReadMode::Pull) {
return consume(reader, slice, mode, sink);
}
Ok(reader.feed_projected(slice, sink)?.rows)
}

#[inline]
pub(crate) fn shift_csv_err(e: heme_csv_lib::Error, line_off: u64, byte_off: u64) -> heme_csv_lib::Error {
if line_off == 0 && byte_off == 0 {
return e;
}
match e {
heme_csv_lib::Error::UnclosedQuote { line, offset } => heme_csv_lib::Error::UnclosedQuote { line: line + line_off, offset: offset + byte_off },
heme_csv_lib::Error::BareQuote { line, offset } => heme_csv_lib::Error::BareQuote { line: line + line_off, offset: offset + byte_off },
heme_csv_lib::Error::TrailingAfterQuote { line, offset } => heme_csv_lib::Error::TrailingAfterQuote { line: line + line_off, offset: offset + byte_off },
heme_csv_lib::Error::FieldTooLarge { line, offset } => heme_csv_lib::Error::FieldTooLarge { line: line + line_off, offset: offset + byte_off },
heme_csv_lib::Error::TooManyFields { line, offset } => heme_csv_lib::Error::TooManyFields { line: line + line_off, offset: offset + byte_off },
}
}

/// Return the longest LF-terminated prefix `end <= data.len` of `data` when every complete line
/// is guaranteed within `opts.max_field_bytes` and `opts.max_fields_per_row`, or `0` otherwise.
pub(crate) fn plain_chunk_end(data: &[u8], opts: heme_csv_lib::Options) -> u64 {
let n = data.len() as u64;
if n == 0 {
return 0;
}
let d = opts.delimiter;
let q = opts.quote;
if d == q || d == 10 || d == 13 || q == 10 || q == 13 {
return 0;
}
let limit = if opts.max_fields_per_row < opts.max_field_bytes {
opts.max_fields_per_row
} else {
opts.max_field_bytes
};
if n > limit {
return 0;
}
if data[n.wrapping_sub(1) as usize] == 10 {
return n;
}
let mut end = n;
while end >= 64 {
let mask = rt::bytes::mask64(data, end.wrapping_sub(64), 10);
if mask != 0 {
return end.wrapping_sub(mask.leading_zeros() as u64);
}
end = end.wrapping_sub(64);
}
while end > 0 && data[end.wrapping_sub(1) as usize] != 10 {
end = end.wrapping_sub(1);
}
end
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PlainScanRes {
pub kind: u8,
pub rows: u64,
}

/// Classify a complete LF-terminated prefix `data[0..end]` in one `2x u8x32` pass:
/// `0` = contains quote or bare CR, `1` = pure LF-only, `2` = CRLF-only (every CR precedes LF).
/// Also returns the exact LF (row) count when `kind != 0`.
pub(crate) fn scan_plain_kind(data: &[u8], end: u64, quote: u8) -> PlainScanRes {
let mut at: u64 = 0;
let mut rows: u64 = 0;
let mut has_cr: bool = false;
let vq = U8x32::splat(quote);
let vcr = U8x32::splat(13);
let vnl = U8x32::splat(10);
while end.wrapping_sub(at) >= 64 {
let w = &data[at as usize..at.wrapping_add(64) as usize];
let w0_: &[_; 64] = rt::window(w, 0);
let v0 = U8x32::load(w0_, 0);
let v1 = U8x32::load(w0_, 32);
if (v0.eq(vq) | v1.eq(vq)).any() {
return PlainScanRes { kind: 0, rows: 0 };
}
let lf_m = v0.eq(vnl).bitmask() as u64 | ((v1.eq(vnl).bitmask() as u64) << 32u64);
rows = rows.wrapping_add(lf_m.count_ones() as u64);
let cr0 = v0.eq(vcr).bitmask();
let cr1 = v1.eq(vcr).bitmask();
if (cr0 | cr1) != 0 {
has_cr = true;
if !crlf_mask_ok(data, end, at.wrapping_add(64), cr0, cr1, lf_m) {
return PlainScanRes { kind: 0, rows: 0 };
}
}
at = at.wrapping_add(64);
}
while at < end {
let b = data[at as usize];
if b == quote {
return PlainScanRes { kind: 0, rows: 0 };
}
if b == 10 {
rows = rows.wrapping_add(1);
} else if b == 13 {
has_cr = true;
if at.wrapping_add(1) >= end || data[at.wrapping_add(1) as usize] != 10 {
return PlainScanRes { kind: 0, rows: 0 };
}
}
at = at.wrapping_add(1);
}
PlainScanRes { kind: if has_cr {
2
} else {
1
}, rows }
}

/// Ensure `out` holds at least `min_free` spare bytes (growing to at least `OUT_CAP` when empty
/// or growing so streaming writes flush in ~64 KiB batches).
#[inline]
pub(crate) fn out_ensure_batch(out: &mut Out, min_free: u64) {
let cap = out.b.len() as u64;
let cur = out.len;
if cap >= cur && cap - cur >= min_free {
return;
}
let want = if min_free < OUT_CAP && cur == 0 {
OUT_CAP
} else {
min_free
};
out.ensure(want);
}

/// Dispatch one chunk batch of plain JSON object or array emission into `s.out`.
#[inline(always)]
pub(crate) fn emit_json_step(is_obj: bool, emit_empty: bool, slice: &[u8], at: u64, end: u64, delim: u8, strip_cr: bool, s: &mut JsonSink) -> JsonPlainStep {
if is_obj {
{ let k = s.jhdr.ncols; emit_json_plain_obj_into(slice, at, end, delim, strip_cr, &s.jhdr.qbuf, &s.jhdr.qoffs, k, &mut s.out) }
} else {
emit_json_plain_arr_into(slice, at, end, delim, strip_cr, emit_empty, &mut s.out)
}
}

/// Emit a plain (LF or CRLF-only) ASCII or pre-validated UTF-8 prefix `slice[0..end]` for `JsonSink`.
/// When `wide` (header > 1 KiB), flushes `s.out` mid-chunk to stay strictly bounded; otherwise
/// grows `s.out` and flushes once at the end of the chunk (matching exact `Out.check()` boundaries
/// even if a later chunk fails). Returns bytes consumed.
pub(crate) fn drive_json_plain(s: &mut JsonSink, slice: &[u8], end: u64, delim: u8, strip_cr: bool, fast_rows: &mut u64) -> Result<u64, IoError> {
let mut at: u64 = 0;
let is_obj: bool = matches!(s.jhdr.shape, JsonShape::Object) && s.jhdr.ncols > 0;
if matches!(s.jhdr.shape, JsonShape::Object) && s.jhdr.ncols == 0 {
return Ok(0);
}
let emit_empty: bool = matches!(s.blank, BlankRow::Emit);
let wide: bool = is_obj && s.jhdr.buf.len() > 1024;
let min_batch: u64 = if is_obj {
let ov = s.jhdr.row_overhead + 512;
if ov > OUT_CAP {
ov
} else {
OUT_CAP
}
} else {
OUT_CAP
};
while at < end {
if wide && s.out.len >= OUT_FLUSH {
s.out.flush()?;
}
{ let min_free = if s.out.len == 0 {
min_batch
} else {
OUT_CAP
}; out_ensure_batch(&mut s.out, min_free) };
let step = emit_json_step(is_obj, emit_empty, slice, at, end, delim, strip_cr, s);
s.out.len = step.pos;
*fast_rows += step.rows;
if step.hit_extra {
if wide {
s.out.check()?;
}
return Ok(step.next);
}
if step.next == at {
if wide {
s.out.flush()?;
}
let nl = rt::bytes::find_byte(slice, at, end, 10);
let rlen = nl - at;
let exact = if is_obj {
rlen + s.jhdr.row_overhead + 128
} else {
rlen * 3 + 128
};
let rem_est = (end - at) * 2 + OUT_CAP;
let grow_by = if !wide && rem_est > exact {
rem_est
} else {
exact
};
s.out.ensure(grow_by);
let step2 = emit_json_step(is_obj, emit_empty, slice, at, end, delim, strip_cr, s);
s.out.len = step2.pos;
*fast_rows += step2.rows;
if step2.hit_extra || step2.next == at {
if wide {
s.out.check()?;
}
return Ok(step2.next);
}
at = step2.next;
} else {
at = step.next;
}
if at < end && !wide {
s.out.ensure((end - at) * 3 + 128);
} else if wide && s.out.len >= OUT_FLUSH {
s.out.flush()?;
}
}
s.out.check()?;
Ok(at)
}

pub(crate) fn emit_plain_slice(out: &mut Out, slice: &[u8], cf: u64, ct: u64, kind: u8) -> Result<(), IoError> {
if ct <= cf {
return Ok(());
}
if kind == 1 {
if out.len == 0 && ct - cf >= OUT_FLUSH {
rt::sys::stdio::write_out(&slice[cf as usize..ct as usize])?;
return Ok(());
}
out.append(slice, cf, ct - cf);
} else {
append_plain_crlf_mapped(out, slice, cf, ct, 0, 0);
}
out.check()
}

pub(crate) fn feed_slice_plain(s: &mut SliceSink, slice: &[u8], end: u64, kind: u8, rows: u64) -> Result<(), IoError> {
let past_end = match s.len {
Some(n) => s.rows >= s.start && s.rows - s.start >= n,
None => false,
};
if !past_end && (s.rows >= s.start || rows > s.start - s.rows) {
let skip: u64 = if s.rows < s.start {
s.start - s.rows
} else {
0
};
let take: Option<u64> = match s.len {
None => None,
Some(n) => {
let a = if s.rows > s.start {
s.rows - s.start
} else {
0
};
Some(if a < n {
n - a
} else {
0
})
},
};
let whole = skip == 0 && (match take {
None => true,
Some(n) => rows <= n,
});
let (cf, ct) = if whole {
(0u64, end)
} else {
let sp = scan_slice_plain_lf(slice, end, skip, take);
(sp.copy_from, sp.copy_to)
};
emit_plain_slice(&mut s.out, slice, cf, ct, kind)?;
}
s.rows += rows;
s.in_win = in_window(s.rows, s.start, s.len);
Ok(())
}

pub(crate) fn try_json_fast_plain(s: &mut JsonSink, slice: &[u8], end: u64, opts: heme_csv_lib::Options, fast_rows: &mut u64, jkind: &mut u8) -> Result<u64, IoError> {
if s.has_err || s.jhdr.has_err || opts.quote != 34 {
return Ok(0);
}
let kind = scan_json_chunk(slice, end, 34);
if kind == 2 || kind == 3 {
return drive_json_plain(s, slice, end, opts.delimiter, kind == 3, fast_rows);
}
if (kind == 4 || kind == 5) && opts.delimiter < 128 && rt::bytes::is_valid_utf8(&slice[..end as usize]) {
return drive_json_plain(s, slice, end, opts.delimiter, kind == 5, fast_rows);
}
if end == slice.len() as u64 {
if kind == 1 {
*jkind = 1;
} else if kind == 6 && opts.delimiter < 128 && rt::bytes::is_valid_utf8(slice) {
*jkind = 1;
}
}
Ok(0)
}

pub(crate) fn drive_select_plain(s: &mut SelectSink, slice: &[u8], end: u64, strip_cr: bool, fast_rows: &mut u64) -> Result<u64, IoError> {
let mut at: u64 = 0;
let delim = s.opts.delimiter;
let q = s.opts.quote;
let ordered = s.ordered_unique;
let wide: bool = s.cols.len() > 64;
while at < end {
if wide && s.out.len >= OUT_FLUSH {
s.out.flush()?;
}
out_ensure_batch(&mut s.out, OUT_CAP);
let step: SelectPlainStep = if ordered {
emit_select_plain_ordered_into(slice, at, end, delim, q, strip_cr, &s.cols, &mut s.out)
} else {
emit_select_plain_reordered_into(slice, at, end, delim, strip_cr, &s.uniq, &s.remap, &mut s.slots, &mut s.out)
};
s.out.len = step.pos;
*fast_rows += step.rows;
if step.next == at {
if wide {
s.out.flush()?;
}
if ordered {
let nl = rt::bytes::find_byte(slice, at, end, 10);
let exact = (nl - at) + s.cols.len() as u64 + 64;
s.out.ensure(if !wide && end - at + OUT_CAP > exact {
end - at + OUT_CAP
} else {
exact
});
let step2 = emit_select_plain_ordered_into(slice, at, end, delim, q, strip_cr, &s.cols, &mut s.out);
s.out.len = step2.pos;
*fast_rows += step2.rows;
if step2.next == at {
return Ok(at);
}
at = step2.next;
} else {
return Ok(at);
}
} else {
at = step.next;
}
if at < end && !wide {
s.out.ensure((end - at) * 2 + 128);
} else if wide && s.out.len >= OUT_FLUSH {
s.out.flush()?;
}
}
s.out.check()?;
Ok(at)
}

/// Fast-path a quote-free LF-terminated prefix when there is no buffered carry and no `--comment`.
/// Returns the number of bytes consumed from `slice` (and advances `st.fast_bytes` / `st.fast_rows`).
pub(crate) fn stream_try_fast_plain(st: &mut StreamState, slice: &[u8]) -> Result<u64, IoError> {
let end = plain_chunk_end(slice, st.opts);
if end == 0 {
return Ok(0);
}
let active = std::mem::replace(&mut st.sink, ActiveSink::Finished);
st.sink = ActiveSink::Finished;
let mut consumed: u64 = 0;
let mut added_rows: u64 = 0;
match active {
ActiveSink::Count { rows, cols } => {
st.sink = ActiveSink::Count { rows, cols };
},
ActiveSink::Stats { stats, cols } => {
let mut loc = stats;
let sr = { let target = loc.target; stats_plain_lf_chunk(slice, end, st.opts.delimiter, st.opts.quote, target, &mut loc.values) };
if sr.ok {
consumed = end;
added_rows = sr.rows;
st.sink = ActiveSink::Stats { stats: loc, cols };
} else {
st.sink = ActiveSink::Stats { stats, cols };
}
},
ActiveSink::Select(mut s) => {
let ps = scan_plain_kind(slice, end, st.opts.quote);
if ps.kind != 0 {
consumed = drive_select_plain(&mut s, slice, end, ps.kind == 2, &mut added_rows)?;
}
st.sink = ActiveSink::Select(s);
},
ActiveSink::Slice(mut s) => {
let ps = scan_plain_kind(slice, end, st.opts.quote);
if ps.kind != 0 {
feed_slice_plain(&mut s, slice, end, ps.kind, ps.rows)?;
consumed = end;
added_rows = ps.rows;
}
st.sink = ActiveSink::Slice(s);
},
ActiveSink::ToTsv(mut s) => {
if st.opts.quote == s.out_opts.quote {
if st.opts.delimiter != 9 {
if let Some(rows) = emit_tsv_plain_lf(slice, end, st.opts.delimiter, st.opts.quote, &mut s.out) {
s.out.check()?;
consumed = end;
added_rows = rows;
} else {
let ps = scan_plain_kind(slice, end, st.opts.quote);
if ps.kind == 2 && rt::bytes::find_byte(slice, 0, end, 9) == end {
append_plain_crlf_mapped(&mut s.out, slice, 0, end, st.opts.delimiter, 9);
s.out.check()?;
consumed = end;
added_rows = ps.rows;
}
}
} else {
let ps = scan_plain_kind(slice, end, st.opts.quote);
if ps.kind != 0 {
emit_plain_slice(&mut s.out, slice, 0, end, ps.kind)?;
consumed = end;
added_rows = ps.rows;
}
}
}
st.sink = ActiveSink::ToTsv(s);
},
ActiveSink::ToJson(mut s) => {
consumed = { let opts = st.opts; try_json_fast_plain(&mut s, slice, end, opts, &mut added_rows, &mut st.jkind) }?;
st.sink = ActiveSink::ToJson(s);
},
ActiveSink::Dump(mut s) => {
consumed = { let opts = st.opts; try_json_fast_plain(&mut s.inner, slice, end, opts, &mut added_rows, &mut st.jkind) }?;
st.sink = ActiveSink::Dump(s);
},
ActiveSink::Filter(mut s) => {
let ps = scan_plain_kind(slice, end, st.opts.quote);
if ps.kind != 0 {
{ let strip_cr = ps.kind == 2; let flt_col = s.flt_col; let op = s.flt_op; let want_num = s.flt_num; let empty_matches = s.empty_matches; filter_plain_chunk(slice, end, st.opts, strip_cr, flt_col, op, &s.flt_val, want_num, empty_matches, &mut s.out) };
s.out.check()?;
consumed = end;
added_rows = ps.rows;
}
st.sink = ActiveSink::Filter(s);
},
ActiveSink::AwaitHeader(c) => {
st.sink = ActiveSink::AwaitHeader(c);
},
ActiveSink::Finished => {},
}
st.fast_bytes += consumed;
st.fast_rows += added_rows;
Ok(consumed)
}

pub(crate) fn slice_step(reader: &mut heme_csv_lib::StreamReader, opts: heme_csv_lib::Options, slice: &[u8], mode: ReadMode, s: &mut SliceSink, fast_bytes: &mut u64, fast_rows: &mut u64, bom_skipped: u64) -> Result<u64, heme_csv_lib::Error> {
let loff = *fast_rows;
let boff = *fast_bytes + bom_skipped;
if matches!(mode, ReadMode::Chunk) && !slice.is_empty() {
// Validate complete chunks outside the window with the SIMD counter.
let past_end = match s.len {
Some(n) => s.rows >= s.start && s.rows - s.start >= n,
None => false,
};
let before = s.rows < s.start && (reader.buffered_bytes() + slice.len() as u64) <= s.start - s.rows;
if past_end || before {
let n = reader.feed_count(slice).map_err(|e| shift_csv_err(e, loff, boff))?;
s.rows = s.rows + n;
s.in_win = in_window(s.rows, s.start, s.len);
return Ok(n);
}
// Quoted chunks before the window whose exact row count fits before `s.start`.
if s.rows < s.start && reader.buffered_bytes() == 0 {
let base_off = reader.consumed_bytes() + boff;
let cnt = heme_csv_lib::count_rows_prefix(slice, 0, reader.line(), opts, false).map_err(|e| shift_csv_err(e, loff, base_off))?;
if cnt.consumed > 0 && cnt.rows <= s.start - s.rows {
s.rows += cnt.rows;
s.in_win = in_window(s.rows, s.start, s.len);
*fast_bytes += cnt.consumed;
*fast_rows += cnt.rows;
if cnt.consumed == slice.len() as u64 {
return Ok(cnt.rows);
}
let tail = consume(reader, &slice[cnt.consumed as usize..slice.len()], mode, s).map_err(|e| shift_csv_err(e, *fast_rows, *fast_bytes + bom_skipped))?;
return Ok(cnt.rows + tail);
}
}
}
Ok(project_quoted(reader, slice, mode, s).map_err(|e| shift_csv_err(e, loff, boff))?)
}

#[inline]
pub(crate) fn parsed_rows(result: Result<u64, heme_csv_lib::Error>, line_off: u64, byte_off: u64) -> Result<u64, heme_csv_lib::Error> {
match result {
Ok(n) => Ok(n),
Err(e) => Err(shift_csv_err(e, line_off, byte_off)),
}
}

/// Move the payload through the step: a pattern binding on a borrowed enum
/// would mutate a detached copy. A failed step terminates the stream.
pub(crate) fn prep_json_sink(reader: &heme_csv_lib::StreamReader, o: &Opts, opts: heme_csv_lib::Options, slice: &[u8], mode: ReadMode, jkind: u8, s: &mut JsonSink) {
if matches!(o.comment, Some(_)) {
s.cur_line = reader.line();
}
let buffered = reader.buffered_bytes();
if jkind == 1 && matches!(mode, ReadMode::Chunk) && buffered == 0 {
s.text = JsonText::Ascii;
s.chunk_utf8_ok = false;
return;
}
let clean = buffered == 0 || (matches!(mode, ReadMode::Chunk) && buffered <= IN_CHUNK && json_ascii(reader.buffer()));
s.text = if matches!(mode, ReadMode::Chunk) && opts.quote == 34 && clean && json_ascii(slice) {
JsonText::Ascii
} else {
JsonText::General
};
s.chunk_utf8_ok = if matches!(s.text, JsonText::General) && matches!(mode, ReadMode::Chunk) && buffered == 0 && opts.delimiter < 128 && opts.quote < 128 {
rt::bytes::is_valid_utf8(slice)
} else {
false
};
}

pub(crate) fn finish_json_step(result: Result<u64, heme_csv_lib::Error>, loff: u64, boff: u64, s: &mut JsonSink) -> Result<u64, rt::OneOf3<BadUtf8, heme_csv_lib::Error, IoError>> {
s.chunk_utf8_ok = false;
if s.has_err {
return Err(rt::OneOf3::A(BadUtf8::Invalid { line: s.err_line + loff, at: s.err_at }));
}
let n = parsed_rows(result, loff, boff).map_err(rt::OneOf3::B)?;
s.out.check().map_err(rt::OneOf3::C)?;
Ok(n)
}

pub(crate) fn stream_step(st: &mut StreamState, slice: &[u8], mode: ReadMode) -> Result<u64, rt::OneOf3<BadUtf8, heme_csv_lib::Error, IoError>> {
let active = std::mem::replace(&mut st.sink, ActiveSink::Finished);
st.sink = ActiveSink::Finished;
let mut n: u64 = 0;
let loff: u64 = st.fast_rows;
let boff: u64 = st.fast_bytes + st.bom_skipped;
match active {
ActiveSink::Count { rows, cols } => {
if matches!(mode, ReadMode::Chunk) {
if slice.len() >= 128 && slice[slice.len() - 2] == 13 && slice[slice.len() - 1] == 10 && st.reader.buffered_bytes() == 0 {
let end = plain_chunk_end(slice, st.opts);
if end == slice.len() as u64 {
let ps = scan_plain_kind(slice, end, st.opts.quote);
if ps.kind != 0 {
st.fast_bytes += end;
st.fast_rows += ps.rows;
n = ps.rows;
st.sink = ActiveSink::Count { rows: rows + n, cols };
return Ok(n);
}
}
}
n = parsed_rows(st.reader.feed_count(slice), loff, boff).map_err(rt::OneOf3::B)?;
} else {
let mut noop = heme_csv_lib::NoopSink {  };
n = parsed_rows(consume(&mut st.reader, slice, mode, &mut noop), loff, boff).map_err(rt::OneOf3::B)?;
}
st.sink = ActiveSink::Count { rows: rows + n, cols };
},
ActiveSink::Stats { mut stats, cols } => {
n = parsed_rows(project_quoted(&mut st.reader, slice, mode, &mut stats), loff, boff).map_err(rt::OneOf3::B)?;
st.sink = ActiveSink::Stats { stats, cols };
},
ActiveSink::Select(mut s) => {
n = parsed_rows(project_quoted(&mut st.reader, slice, mode, &mut s), loff, boff).map_err(rt::OneOf3::B)?;
s.out.check().map_err(rt::OneOf3::C)?;
st.sink = ActiveSink::Select(s);
},
ActiveSink::Filter(mut s) => {
n = parsed_rows(project_quoted(&mut st.reader, slice, mode, &mut s), loff, boff).map_err(rt::OneOf3::B)?;
s.out.check().map_err(rt::OneOf3::C)?;
st.sink = ActiveSink::Filter(s);
},
ActiveSink::Slice(mut s) => {
n = { let opts = st.opts; let bom_skipped = st.bom_skipped; slice_step(&mut st.reader, opts, slice, mode, &mut s, &mut st.fast_bytes, &mut st.fast_rows, bom_skipped) }.map_err(rt::OneOf3::B)?;
s.out.check().map_err(rt::OneOf3::C)?;
st.sink = ActiveSink::Slice(s);
},
ActiveSink::ToTsv(mut s) => {
s.chunk_has_tab = if matches!(mode, ReadMode::Chunk) {
rt::bytes::find_byte(slice, 0, slice.len() as u64, 9) < slice.len() as u64 || (st.reader.buffered_bytes() > 0 && rt::bytes::find_byte(st.reader.buffer(), 0, st.reader.buffer().len() as u64, 9) < st.reader.buffer().len() as u64)
} else {
true
};
n = parsed_rows(project_quoted(&mut st.reader, slice, mode, &mut s), loff, boff).map_err(rt::OneOf3::B)?;
s.chunk_has_tab = true;
s.out.check().map_err(rt::OneOf3::C)?;
st.sink = ActiveSink::ToTsv(s);
},
// A completed field's UTF-8 error precedes a later CSV error in the same chunk.
ActiveSink::ToJson(mut s) => {
prep_json_sink(&st.reader, &st.o, st.opts, slice, mode, st.jkind, &mut s);
n = { let result = project_quoted(&mut st.reader, slice, mode, &mut s); finish_json_step(result, loff, boff, &mut s) }?;
st.sink = ActiveSink::ToJson(s);
},
ActiveSink::Dump(mut s) => {
prep_json_sink(&st.reader, &st.o, st.opts, slice, mode, st.jkind, &mut s.inner);
n = { let result = project_quoted(&mut st.reader, slice, mode, &mut s); finish_json_step(result, loff, boff, &mut s.inner) }?;
st.sink = ActiveSink::Dump(s);
},
ActiveSink::AwaitHeader(_) | ActiveSink::Finished => {},
}
Ok(n)
}

pub(crate) fn stream_feed_body(st: &mut StreamState, slice: &[u8]) -> Result<(), rt::OneOf3<BadUtf8, heme_csv_lib::Error, IoError>> {
let mut rem = slice;
let try_fast: bool = slice.len() >= 128 && matches!(st.o.comment, None) && st.reader.buffered_bytes() == 0 && !(matches!(st.sink, ActiveSink::Count { .. }) || matches!(st.sink, ActiveSink::AwaitHeader(_)) || matches!(st.sink, ActiveSink::Finished));
if try_fast {
st.jkind = 0;
let done = stream_try_fast_plain(st, slice).map_err(rt::OneOf3::C)?;
if done == slice.len() as u64 {
return Ok(());
}
if done > 0 {
rem = &slice[done as usize..slice.len()];
st.jkind = 0;
}
} else if st.jkind != 0 {
st.jkind = 0;
}
// Wide keys or repeated columns can expand one chunk to gigabytes.
// Check output between records in that case.
let wide = match &st.sink {
ActiveSink::ToJson(s) => s.jhdr.buf.len() > 1024,
ActiveSink::Select(s) => s.cols.len() > 64,
_ => false,
};
let mut mode = ReadMode::Chunk;
if matches!(st.o.comment, Some(_)) || wide {
if !rem.is_empty() {
st.reader.feed(rem);
}
mode = ReadMode::Pull;
}
loop {
if let Some(marker) = st.o.comment {
if !st.reader.skip_comments(marker) {
break;
}
}
let n = stream_step(st, rem, mode)?;
if matches!(mode, ReadMode::Chunk) || n == 0 {
break;
}
};
Ok(())
}

pub(crate) fn stream_feed_post_bom(st: &mut StreamState, slice: &[u8]) -> Result<bool, rt::OneOf5<BadUtf8, heme_csv_lib::Error, Fault, IoError, Malformed>> {
if slice.is_empty() {
return Ok(false);
}
if matches!(st.sink, ActiveSink::AwaitHeader(_)) {
// The first physical LF usually ends the header. If it falls in
// quotes, append the remainder and let the same reader decide again.
let stop = rt::bytes::find_byte(slice, 0, slice.len() as u64, b'\n');
let mut end = if stop == slice.len() as u64 {
stop
} else {
stop + 1
};
st.reader.feed(&slice[..end as usize]);
if !stream_setup_header(st).map_err(|e| match e { rt::OneOf3::A(e) => rt::OneOf5::B(e), rt::OneOf3::B(e) => rt::OneOf5::C(e), rt::OneOf3::C(e) => rt::OneOf5::D(e) })? {
if end == slice.len() as u64 {
return Ok(false);
}
st.reader.feed(&slice[end as usize..slice.len()]);
end = slice.len() as u64;
if !stream_setup_header(st).map_err(|e| match e { rt::OneOf3::A(e) => rt::OneOf5::B(e), rt::OneOf3::B(e) => rt::OneOf5::C(e), rt::OneOf3::C(e) => rt::OneOf5::D(e) })? {
return Ok(false);
}
}
if matches!(st.sink, ActiveSink::Finished) {
return Ok(true);
}
stream_feed_body(st, &slice[end as usize..slice.len()]).map_err(|e| match e { rt::OneOf3::A(e) => rt::OneOf5::A(e), rt::OneOf3::B(e) => rt::OneOf5::B(e), rt::OneOf3::C(e) => rt::OneOf5::D(e) })?;
return Ok(false);
}
stream_feed_body(st, slice).map_err(|e| match e { rt::OneOf3::A(e) => rt::OneOf5::A(e), rt::OneOf3::B(e) => rt::OneOf5::B(e), rt::OneOf3::C(e) => rt::OneOf5::D(e) })?;
Ok(false)
}

/// Feed one input chunk (arbitrary size, 64 KiB in production) into `st`. Returns `true` when the
/// command finished early (e.g. `headers` after row 1).
pub(crate) fn stream_feed(st: &mut StreamState, chunk: &[u8]) -> Result<bool, rt::OneOf5<BadUtf8, heme_csv_lib::Error, Fault, IoError, Malformed>> {
if matches!(st.sink, ActiveSink::Finished) {
return Ok(true);
}
if chunk.is_empty() {
return Ok(false);
}
if !st.bom_done {
if !st.o.bom || (st.bom_len == 0 && chunk[0] != 0xef) {
st.bom_done = true;
} else if st.bom_len == 0 && chunk.len() >= 3 {
let skip: u64 = bom_start(&st.o, chunk);
st.bom_skipped = skip;
st.bom_done = true;
if skip >= chunk.len() as u64 {
return Ok(false);
}
return stream_feed_post_bom(st, &chunk[skip as usize..chunk.len()]);
} else {
let need: u64 = 3 - st.bom_len;
let take: u64 = if (chunk.len() as u64) < need {
chunk.len() as u64
} else {
need
};
for i in 0..take {
st.bom_buf[(st.bom_len + i) as usize] = chunk[i as usize];
}
st.bom_len += take;
if st.bom_len < 3 {
return Ok(false);
}
let saved: [u8; 3] = st.bom_buf;
st.bom_len = 0;
let skip: u64 = bom_start(&st.o, &saved[..3]);
st.bom_skipped = skip;
st.bom_done = true;
if skip == 0 {
if stream_feed_post_bom(st, &saved[..3])? {
return Ok(true);
}
}
if take < chunk.len() as u64 {
return stream_feed_post_bom(st, &chunk[take as usize..chunk.len()]);
}
return Ok(false);
}
}
stream_feed_post_bom(st, chunk)
}

/// Mark EOF on `st`, flushing any pending `< 3`-byte BOM probe and trailing non-newline record.
pub(crate) fn stream_eof(st: &mut StreamState) -> Result<(), rt::OneOf5<BadUtf8, heme_csv_lib::Error, Fault, IoError, Malformed>> {
if matches!(st.sink, ActiveSink::Finished) {
return Ok(());
}
if !st.bom_done {
st.bom_done = true;
if st.bom_len > 0 {
let saved: [u8; 3] = st.bom_buf;
let n: u64 = st.bom_len;
st.bom_len = 0;
let skip: u64 = bom_start(&st.o, &saved[..n as usize]);
st.bom_skipped = skip;
if skip < n {
if matches!(st.sink, ActiveSink::AwaitHeader(_)) {
st.reader.feed(&saved[skip as usize..n as usize]);
} else {
stream_feed_body(st, &saved[skip as usize..n as usize]).map_err(|e| match e { rt::OneOf3::A(e) => rt::OneOf5::A(e), rt::OneOf3::B(e) => rt::OneOf5::B(e), rt::OneOf3::C(e) => rt::OneOf5::D(e) })?;
}
}
}
}
st.reader.finish();
if matches!(st.sink, ActiveSink::AwaitHeader(_)) {
let _ = stream_setup_header(st).map_err(|e| match e { rt::OneOf3::A(e) => rt::OneOf5::B(e), rt::OneOf3::B(e) => rt::OneOf5::C(e), rt::OneOf3::C(e) => rt::OneOf5::D(e) })?;
if matches!(st.sink, ActiveSink::Finished) {
return Ok(());
}
}
stream_feed_body(st, b"").map_err(|e| match e { rt::OneOf3::A(e) => rt::OneOf5::A(e), rt::OneOf3::B(e) => rt::OneOf5::B(e), rt::OneOf3::C(e) => rt::OneOf5::D(e) })?;
Ok(())
}

pub(crate) fn stream_finish(st: &mut StreamState) -> Result<(), IoError> {
let active = std::mem::replace(&mut st.sink, ActiveSink::Finished);
st.sink = ActiveSink::Finished;
match active {
ActiveSink::Count { rows, cols } => {
let mut out = Out::empty();
out.push_u64(rows);
out.push_byte(b'\t');
out.push_u64(cols);
out.push_byte(b'\n');
out.flush()
},
ActiveSink::Stats { stats, .. } => rt::sys::stdio::write_out(stats.values.render().as_bytes()),
ActiveSink::Select(s) => {
let mut out = s.out;
out.flush()
},
ActiveSink::Filter(s) => {
let mut out = s.out;
out.flush()
},
ActiveSink::Slice(s) => {
let mut out = s.out;
out.flush()
},
ActiveSink::ToTsv(s) => {
let mut out = s.out;
out.flush()
},
ActiveSink::ToJson(s) => {
let mut out = s.out;
out.flush()
},
ActiveSink::Dump(s) => {
let mut out = s.inner.out;
out.flush()
},
ActiveSink::AwaitHeader(_) | ActiveSink::Finished => Ok(()),
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Summary {
pub(crate) rows: u64,
pub(crate) values: Moments,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Stripe {
pub(crate) start: u64,
pub(crate) end: u64,
}

/// A worker reads only its byte range on the existing descriptor. Its last
/// byte must complete a record without EOF, except at the actual file end.
pub(crate) const MIN_PARALLEL_STRIPE: u64 = 65536;

pub(crate) fn reduce_stripe(fd: Fd, stripe: Stripe, len: u64, opts: heme_csv_lib::Options, cmd: Cmd, target: u64) -> Option<Summary> {
let mut reader = heme_csv_lib::StreamReader::with_capacity(opts, 0);
let mut stats = StatsSink { target, quote: opts.quote, values: Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 }, col: 0, has_pending: false, pending: 0.0 };
let mut buf = Bytes::with_capacity(IN_CHUNK as usize);
let mut rows: u64 = 0;
let mut at = stripe.start;
while at < stripe.end {
let left = stripe.end - at;
let room = IN_CHUNK - buf.len() as u64;
let n = if left < room {
left
} else {
room
};
let got = match rt::sys::fs::read_at(fd, at, n, &mut buf) { Ok(v) => v, Err(_) => return None };
if got != n {
return None;
}
at += n;
let end = if at == stripe.end {
buf.len() as u64
} else {
heme_csv_lib::chunk_cut(&buf)
};
let data = &buf[..end as usize];
if matches!(cmd, Cmd::Count) {
rows += match reader.feed_count(data) { Ok(v) => v, Err(_) => return None };
} else {
let _ = match reader.feed_projected(data, &mut stats) { Ok(v) => v, Err(_) => return None };
}
buf.drain(..end as usize);
}
if reader.buffered_bytes() != 0 {
if stripe.end != len {
return None;
}
if matches!(cmd, Cmd::Count) {
rows += match reader.finish_count() { Ok(v) => v, Err(_) => return None };
} else {
let _ = match reader.finish_sink(&mut stats) { Ok(v) => v, Err(_) => return None };
}
}
Some(Summary { rows, values: stats.values })
}

/// Reduce every stripe in parallel, then merge in stripe order so the
/// floating-point merge order stays identical to the file. Reads go through
/// the shareable `std.sys.Fs` service borrowing the caller's `Fd`.
pub(crate) fn reduce_stripes(fd: Fd, stripes: &[Stripe], len: u64, opts: heme_csv_lib::Options, cmd: Cmd, target: u64, total: &mut Summary) -> bool {
let parts = rt::tasks::par_map(stripes, |&s| reduce_stripe(fd, s, len, opts, cmd, target));
for &part in parts.iter() {
let Some(value) = part else {
return false;
};
total.rows += value.rows;
total.values.merge(value.values);
}
true
}

/// Prefer a physical LF followed by a complete row of the expected width.
/// This is only a scheduling hint. The previous worker must still prove the
/// cut, including on permissive input, ragged records and multiline fields.
pub(crate) fn likely_cut(data: &[u8], opts: heme_csv_lib::Options, width: u64) -> Option<u64> {
let mut first: Option<u64> = None;
let mut at: u64 = 0;
let mut noop = heme_csv_lib::NoopSink {  };
let mut strict = opts;
strict.strict_quotes = true;
for _i in 0u64..16 {
let nl = rt::bytes::find_byte(data, at, data.len() as u64, b'\n');
if nl == data.len() as u64 {
break;
}
at = nl + 1;
if matches!(first, None) {
if rt::bytes::find_byte(data, 0, data.len() as u64, opts.quote) == data.len() as u64 {
return Some(at);
}
first = Some(at);
}
let mut reader = heme_csv_lib::StreamReader::with_capacity(strict, 0);
reader.feed(&data[at as usize..data.len()]);
let row = match reader.scan_row(&mut noop) { Ok(v) => v, Err(_) => continue };
if let heme_csv_lib::StreamStep::Row(r) = row && r.fields == width {
return Some(at);
}
}
first
}

/// Sample `jobs` tentative stripe boundaries across `start..len` using `likely_cut`.
pub(crate) fn sample_stripes(fd: Fd, start: u64, len: u64, jobs: u64, opts: heme_csv_lib::Options, width: u64) -> Option<Vec<Stripe>> {
// SAFETY: `Stripe` has only numbers and `bool`s, and all of them are zero.
let mut slots = unsafe { rt::zeroed(Stripe { start: 0, end: 0 }, jobs as usize) };
let step = (len - start) / jobs;
let lookahead = MIN_PARALLEL_STRIPE / 4;
let mut sample = Bytes::with_capacity(lookahead as usize);
let mut next = start;
for i in 0..jobs {
let mut end = len;
if i + 1 < jobs {
let pos = start + (i + 1) * step;
sample.clear();
let _ = match rt::sys::fs::read_at(fd, pos, lookahead, &mut sample) { Ok(v) => v, Err(_) => return None };
let cut = match likely_cut(&sample, opts, width) { Some(v) => v, None => return None };
end = pos + cut;
}
slots[i as usize] = Stripe { start: next, end };
next = end;
}
Some(slots)
}

/// Only a system filesystem supplies a host descriptor to worker threads.
/// Simulated inputs, small files and non-seekable streams use normal reads.
pub trait FileJobs: Send + Sync {
fn reduce(&self, fd: Fd, st: &mut StreamState) -> bool {
rt::service::undefined("FileJobs.reduce")
}
fn index_parallel(&self, fd: Fd, opts: heme_csv_lib::Options, data_start: u64, cols_count: u64, jobs: u64, stride: u64, offsets: &mut Vec<u64>) -> ParallelIndex {
rt::service::undefined("FileJobs.index_parallel")
}
fn stamp(&self, fd: Fd) -> Option<SourceStamp> {
rt::service::undefined("FileJobs.stamp")
}
}
pub static FILE_JOBS: rt::service::Service<dyn FileJobs> = rt::service::Service::new();
pub mod file_jobs {
use super::*;
pub fn reduce(fd: Fd, st: &mut StreamState) -> bool {
match FILE_JOBS.active() {
Some(layer) => layer.reduce(fd, st),
None => FILE_JOBS.required("FileJobs").reduce(fd, st),
}
}
pub fn index_parallel(fd: Fd, opts: heme_csv_lib::Options, data_start: u64, cols_count: u64, jobs: u64, stride: u64, offsets: &mut Vec<u64>) -> ParallelIndex {
match FILE_JOBS.active() {
Some(layer) => layer.index_parallel(fd, opts, data_start, cols_count, jobs, stride, offsets),
None => FILE_JOBS.required("FileJobs").index_parallel(fd, opts, data_start, cols_count, jobs, stride, offsets),
}
}
pub fn stamp(fd: Fd) -> Option<SourceStamp> {
match FILE_JOBS.active() {
Some(layer) => layer.stamp(fd),
None => FILE_JOBS.required("FileJobs").stamp(fd),
}
}
}

pub struct SystemJobs;
impl SystemJobs {
pub fn provide() -> rt::service::Provided {
FILE_JOBS.provide_fixed(&(&Self as &dyn FileJobs))
}
}
impl FileJobs for SystemJobs {
fn reduce(&self, fd: Fd, st: &mut StreamState) -> bool {
reduce_file(fd, st)
}
fn index_parallel(&self, fd: Fd, opts: heme_csv_lib::Options, data_start: u64, cols_count: u64, jobs: u64, stride: u64, offsets: &mut Vec<u64>) -> ParallelIndex {
build_index_parallel(fd, opts, data_start, cols_count, jobs, stride, offsets)
}
fn stamp(&self, fd: Fd) -> Option<SourceStamp> {
source_stamp(fd)
}
}

pub(crate) fn reduce_file(fd: Fd, st: &mut StreamState) -> bool {
let meta = match rt::sys::fs::stat_fd(fd) { Ok(v) => v, Err(_) => return false };
let jobs = st.o.jobs;
let start = st.reader.consumed_bytes() + st.fast_bytes + st.bom_skipped;
if !matches!(meta.kind, FileKind::File) || meta.len <= start || meta.len - start < jobs * MIN_PARALLEL_STRIPE {
return false;
}
let (width, cmd, target, mut total) = match &st.sink {
ActiveSink::Count { rows, cols } => (*cols, Cmd::Count, 0u64, Summary { rows: *rows, values: Moments { n: 0, anchor: 0.0, sum: 0.0, sum_comp: 0.0, min: 0.0, max: 0.0, mean_off: 0.0, m2: 0.0, m2_scale: 0, sum_scale: 0 } }),
ActiveSink::Stats { stats, cols } => (*cols, Cmd::Stats, stats.target, Summary { rows: 0, values: stats.values }),
_ => return false,
};
let slots = match try_indexed_stripes(fd, &st.o, start, meta.len, jobs) {
Some(idx_slots) => idx_slots,
None => match sample_stripes(fd, start, meta.len, jobs, st.opts, width) { Some(v) => v, None => return false },
};
if !reduce_stripes(fd, &slots, meta.len, st.opts, cmd, target, &mut total) {
return false;
}
let after = match rt::sys::fs::stat_fd(fd) { Ok(v) => v, Err(_) => return false };
if after != meta {
return false;
}
// Commit only after every stripe and the final file stamp agree. On
// failure the serial reader still owns exactly its pre-split state.
st.sink = if matches!(cmd, Cmd::Count) {
ActiveSink::Count { rows: total.rows, cols: width }
} else {
ActiveSink::Stats { stats: StatsSink { target, quote: st.opts.quote, values: total.values, col: 0, has_pending: false, pending: 0.0 }, cols: width }
};
true
}
