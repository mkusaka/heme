//! `apps/bgrep/file/stream.blood`.
use crate::*;

/// Whether `search_slice` still needs to scan the full slice for a NUL byte.
#[derive(Clone, Copy, Debug)]
pub enum BinaryCheck {
Needed,
Checked,
}

/// Returns the byte offset immediately after `n` records starting at `from` (or `data.len`).
pub(crate) fn skip_n_terms(data: &[u8], from: u64, n: u64, term: u8) -> u64 {
let mut at: u64 = from;
let mut left: u64 = n;
while left > 0 && at < data.len() as u64 {
let end: u64 = rt::bytes::find_byte(data, at, data.len() as u64, term);
at = if end < data.len() as u64 {
end + 1
} else {
data.len() as u64
};
left = left - 1;
}
at
}

/// Returns the byte offset immediately after `n` lines starting at `from` ([[skip_n_terms]] at `\n`).
pub(crate) fn skip_n_lines(data: &[u8], from: u64, n: u64) -> u64 {
skip_n_terms(data, from, n, NL)
}

/// Records in `data` under `term` (an empty slice has 0; a trailing unterminated record counts 1).
#[inline]
pub(crate) fn count_terms(data: &[u8], term: u8) -> u64 {
if data.is_empty() {
return 0;
}
let n: u64 = count_byte_avx2(data, term);
if data[data.len() - 1] == term {
n
} else {
n + 1
}
}

/// Non-matching record count (`total - hits`) capped to the remaining `-m` budget.
#[inline]
pub(crate) fn inverted_count_capped(total: u64, hits: u64, limit: Option<u64>) -> u64 {
let inv: u64 = if total > hits {
total - hits
} else {
0
};
clamp_limit(inv, limit)
}

/// [[needs_spans]] for [[positive_opts]] without copying it: the spans `-o`, `-r`, `--json`,
/// `--vimgrep`, `--stats`, colour and `--count-matches` ask for, read across `-v`.
#[inline]
pub(crate) fn positive_spans(opts: &Options, color: bool) -> bool {
opts.json || opts.only_matching || opts.vimgrep || opts.stats || color || opts.column || matches!(opts.replace, Some(_)) || matches!(opts.mode, Mode::CountMatches)
}

/// Classify each line on its own, but find printable spans at its real file offset.
/// A tail starting at chunk offset zero follows the previous chunk's terminator.
pub(crate) fn scan_after_tail(data: &[u8], lo: u64, hi: u64, opts: &Options, e: &Engine, spans: bool) -> Result<Scan, Errno> {
// Without -U, ordinary ^ and $ are record boundaries; only explicit text
// anchors need the surrounding file. Literals already have exact local spans.
let locate: bool = spans && !opts.invert && (matches!(e, Engine::Regex { .. }) || matches!(e, Engine::Pcre { .. })) && (opts.multiline || opts.multiline_requested || (opts.null_data && has_text_anchor(opts)));
let mut tail: Scan = scan_part(&data[lo as usize..hi as usize], opts, e, None, spans && !locate)?;
if !locate || tail.lines.is_empty() {
return Ok(tail);
}
let mut prefix: Bytes = Bytes::new();
if lo == 0 {
rt::push_byte(&mut prefix, record_term(opts));
rt::push_bytes(&mut prefix, data);
}
let hay = if lo == 0 {
&prefix[..]
} else {
data
};
let base: u64 = if lo == 0 {
1
} else {
lo
};
// The default engine sees the NUL record's end but keeps the file prefix
// for start anchors. PCRE2 and newline searches see the full buffer.
let record_end: bool = opts.null_data && line_extends_after_matches(opts);
for line in tail.lines.iter_mut() {
let te: u64 = base + line.text_end;
let subject = if record_end {
&hay[..te as usize]
} else {
hay
};
line.matches = tail_line_spans(subject, base + line.start, te, hay.len() as u64, e)?;
}
Ok(tail)
}

/// Scans the trailing `after` lines inside `data` after a `-m` budget was reached so subsequent
/// matches inside the after-context window are labelled `:` (match) rather than `-` (context),
/// without extending the after-context window itself.
pub(crate) fn extend_after_matches(data: &[u8], found: &mut Scan, opts: &Options, e: &Engine, spans: bool, after: u64) -> Result<(), Errno> {
let n: u64 = found.lines.len() as u64;
if n == 0 || after == 0 {
return Ok(());
}
let term: u8 = record_term(opts);
let base_line: u64 = found.lines[(n - 1) as usize].number;
let tail_start: u64 = found.lines[(n - 1) as usize].full_end;
if tail_start >= data.len() as u64 {
return Ok(());
}
let tail_end: u64 = skip_n_terms(data, tail_start, after, term);
if tail_end <= tail_start {
return Ok(());
}
let extra: Scan = scan_after_tail(data, tail_start, tail_end, opts, e, spans)?;
for i in 0..extra.lines.len() as u64 {
let em = &extra.lines[i as usize];
let mut subs: Vec<Submatch> = Vec::with_capacity(extra.lines[i as usize].matches.len());
for k in 0..extra.lines[i as usize].matches.len() as u64 {
subs.push(extra.lines[i as usize].matches[k as usize]);
}
found.lines.push(LineMatch { number: base_line + em.number, start: tail_start + em.start, text_end: tail_start + em.text_end, full_end: tail_start + em.full_end, matches: subs });
}
Ok(())
}

/// Searches a whole-file byte slice, giving `--null-data` its NUL-terminated record semantics.
pub fn search_slice(path: &[u8], opts: &Options, e: &Engine, color: bool, data: &[u8], check: BinaryCheck, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
if opts.null_data {
// `--null-data` splits records on NUL, so `-E`/BOM transcoding runs first and the decoded
// UTF-8 is what NUL-splitting sees (rg's ordering): a UTF-16LE file's NULs vanish into its
// own text and the records are the text's.
let (mut tc, skip) = Transcoder::sniff(opts.encoding, data);
let mut decoded: Bytes = Bytes::new();
let body = if tc.needs_decode() {
if data.len() as u64 > skip {
tc.decode_chunk(&data[skip as usize..data.len()], true, &mut decoded);
}
&decoded[..]
} else if matches!(tc.bom, BomKind::Utf8) {
&data[skip as usize..data.len()]
} else {
data
};
return search_slice_null_data(path, opts, e, color, body, sink, ctx, paint, shape);
}
search_slice_direct(path, opts, e, color, data, check, sink, ctx, paint, shape)
}

/// `--null-data`: records end at NUL and may hold newlines. Every record is searched as its own
/// haystack ([scan_records]), so a record's inner newlines are real bytes the pattern may cross
/// (`foo\nbar`, `foo\s+bar`) while `.` still refuses them and `^`/`$` see them; printed bytes are
/// the record's own bytes plus one NUL, and `-0`'s filename NULs are never touched.
pub(crate) fn emit_scanned_slice(path: &[u8], opts: &Options, e: &Engine, color: bool, data: &[u8], found: &mut Scan, limit: Option<u64>, passthru_on: bool, pos: bool, spans: bool, track_stats: bool, start_ns: u64, null_data: bool, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let budget_hit: bool = !found.lines.is_empty() && reached_limit(found.lines.len() as u64, limit);
let win_end: u64 = if matches!(shape, Shape::Context) {
window_end(found, limit, opts.after)
} else {
0
};
let has_after_ctx: bool = matches!(shape, Shape::Context) || (is_count_mode(opts) && !opts.passthru);
let mut context_end: u64 = 0;
if has_after_ctx && budget_hit && opts.after > 0 {
if opts_extends_after_matches(opts) {
extend_after_matches(data, found, opts, e, spans, opts.after).map_err(rt::OneOf2::A)?;
} else if track_stats {
context_end = skip_n_terms(data, found.lines[found.lines.len() - 1].full_end, opts.after, record_term(opts));
}
}
let mut lines: u64 = found.lines.len() as u64;
let mut matches: u64 = if spans {
submatch_total_for(found, suppress_zero_span_floor(opts))
} else {
0
};
if pos {
lines = if matches!(shape, Shape::Quiet) {
inverted_count_capped(count_terms(data, record_term(opts)), found.lines.len() as u64, limit)
} else {
0
};
matches = 0;
}
let searched: u64 = if context_end > 0 {
context_end
} else if !passthru_on && !opts.invert && lines > 0 && budget_hit {
found.lines[(lines - 1) as usize].full_end
} else {
data.len() as u64
};
let mut matched: bool = lines > 0;
let mut bytes_printed: u64 = 0;
let mut elapsed_ns: u64 = 0;
if !matches!(shape, Shape::Quiet) {
if passthru_on {
let stop_at: u64 = if budget_spent(opts.limit) {
0
} else {
data.len() as u64
};
let j_before: u64 = if track_stats {
sink.len() as u64
} else {
0
};
let mut pst: PassthruState = PassthruState { started: false, printed_any: ctx.printed_any, remaining: limit, matched_lines: 0 };
render_passthru_block(sink, path, data, found, 1, 0, opts, e, fmt_for(opts, color), stop_at, &mut pst);
ctx.printed_any = pst.printed_any;
if pos {
lines = pst.matched_lines;
matched = lines > 0;
}
if track_stats {
bytes_printed = stats_visible_len(&sink[j_before as usize..sink.len()], color && !opts.json);
elapsed_ns = elapsed_since(start_ns);
if opts.json && pst.started {
let jpath_5: Bytes = json_path(path, opts);
json_end_stats(sink, &jpath_5, searched, lines, matches, None, bytes_printed, elapsed_ns, true);
}
}
} else if matches!(shape, Shape::Context) {
let j_before: u64 = if track_stats {
sink.len() as u64
} else {
0
};
if lines > 0 {
if null_data {
feed_records(ctx, sink, paint, e, data, found, 1, 0, win_end).map_err(rt::OneOf2::B)?;
} else {
feed_lines(ctx, sink, paint, e, data, found, 1, 0, win_end).map_err(rt::OneOf2::B)?;
}
}
Ctx::finish_with(ctx, sink, paint, e).map_err(rt::OneOf2::B)?;
if track_stats {
bytes_printed = stats_visible_len(&sink[j_before as usize..sink.len()], color && !opts.json);
elapsed_ns = elapsed_since(start_ns);
if opts.json && ctx.started {
let jpath_6: Bytes = json_path(path, opts);
json_end_stats(sink, &jpath_6, searched, ctx.matched_lines, ctx.matches, None, bytes_printed, elapsed_ns, true);
}
}
} else if opts.json {
elapsed_ns = elapsed_since(start_ns);
if lines > 0 {
let j_before: u64 = sink.len() as u64;
let jpath_7: Bytes = json_path(path, opts);
json_begin(sink, &jpath_7);
render_scan_block(sink, path, data, found, 1, 0, opts, e, color);
bytes_printed = sink.len() as u64 - j_before;
elapsed_ns = elapsed_since(start_ns);
let jpath_8: Bytes = json_path(path, opts);
json_end_stats(sink, &jpath_8, searched, lines, matches, None, bytes_printed, elapsed_ns, true);
}
} else if is_count_mode(opts) || matches!(opts.mode, Mode::List) || matches!(opts.mode, Mode::FilesWithoutMatch) {
matched = emit_summary_mode(sink, path, opts, shape, lines, matches, color);
if opts.stats {
elapsed_ns = elapsed_since(start_ns);
}
} else if lines > 0 {
let b_before: u64 = if opts.stats {
sink.len() as u64
} else {
0
};
if use_heading(opts) {
let shown: Bytes = shown_path_bytes(path, opts.path_separator, rt::path::host_flavor());
push_heading(sink, &shown, fmt_for(opts, color), opts.with_filename, heading_gap(ctx.printed_any));
ctx.printed_any = true;
}
render_scan_block(sink, path, data, found, 1, 0, opts, e, color);
if opts.stats {
bytes_printed = stats_visible_len(&sink[b_before as usize..sink.len()], color);
elapsed_ns = elapsed_since(start_ns);
}
} else if opts.stats {
elapsed_ns = elapsed_since(start_ns);
}
} else if matches!(opts.mode, Mode::FilesWithoutMatch) {
matched = lines == 0 && !budget_spent(opts.limit);
if track_stats {
elapsed_ns = elapsed_since(start_ns);
}
} else if track_stats {
elapsed_ns = elapsed_since(start_ns);
}
Ok(FileHit { matched, matched_lines: lines, matches, searched, bytes_printed, elapsed_ns })
}

pub fn search_slice_null_data(path: &[u8], opts: &Options, e: &Engine, color: bool, data: &[u8], sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
// A record's NUL is a terminator, never a binary marker; `\r` and `-U` mean nothing across records.
let mut o: Options = copy_options(opts);
o.crlf = false;
o.text = true;
let limit: Option<u64> = file_limit(&o);
if is_count_only(&o) {
let found: Scan = scan_records(data, &o, e, limit, false).map_err(rt::OneOf2::A)?;
let lines: u64 = found.lines.len() as u64;
let matched: bool = emit_summary_mode(sink, path, &o, shape, lines, 0, color);
return Ok(FileHit { matched, matched_lines: lines, matches: 0, searched: data.len() as u64, bytes_printed: 0, elapsed_ns: 0 });
}
let track_stats: bool = o.json || o.stats;
let start_ns: u64 = if track_stats {
now_ns()
} else {
0
};
let passthru_on: bool = o.passthru && (matches!(o.mode, Mode::Lines) || o.json);
// `--passthru -v` scans for the pattern's own records so each one keeps its `-o`/`-r` spans.
let pos: bool = passthru_on && o.invert;
let spans: bool = if pos {
positive_spans(&o, color)
} else {
needs_spans(&o, color)
};
let mut found: Scan = if pos {
scan_records_positive(data, &o, e, None, spans).map_err(rt::OneOf2::A)?
} else {
scan_records(data, &o, e, limit, spans).map_err(rt::OneOf2::A)?
};
emit_scanned_slice(path, &o, e, color, data, &mut found, limit, passthru_on, pos, spans, track_stats, start_ns, true, sink, ctx, paint, shape)
}

/// Searches a whole-file byte slice (`BinaryCheck.Checked` skips the redundant NUL scan).
pub fn search_slice_direct(path: &[u8], opts: &Options, e: &Engine, color: bool, data: &[u8], check: BinaryCheck, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
if opts.multiline {
return search_multiline_slice(path, opts, e, color, data, check, sink, ctx, paint, shape);
}
let limit: Option<u64> = file_limit(opts);
if is_count_only(opts) {
if !opts.text && matches!(check, BinaryCheck::Needed) && is_binary(data) {
return Ok(skipped_binary_hit(opts));
}
let lines: u64 = count_block(data, opts, e, limit).map_err(rt::OneOf2::A)?;
let matched: bool = emit_summary_mode(sink, path, opts, shape, lines, 0, color);
return Ok(FileHit { matched, matched_lines: lines, matches: 0, searched: data.len() as u64, bytes_printed: 0, elapsed_ns: 0 });
}
if is_direct_human(opts, color, shape) || is_direct_only_match(opts, color, shape, e) {
if !opts.text && matches!(check, BinaryCheck::Needed) && is_binary(data) {
return Ok(no_hit());
}
let mut path_buf: Bytes = display_path(path, opts.with_filename);
let hh: HumanHit = scan_human_block_reuse(data, &mut path_buf, 1, opts, e, limit, sink).map_err(rt::OneOf2::A)?;
let searched: u64 = if hh.matched_lines > 0 && reached_limit(hh.matched_lines, limit) {
hh.last_full_end
} else {
data.len() as u64
};
return Ok(FileHit { matched: hh.matched_lines > 0, matched_lines: hh.matched_lines, matches: hh.matches, searched, bytes_printed: 0, elapsed_ns: 0 });
}
let track_stats: bool = opts.json || opts.stats;
let start_ns: u64 = if track_stats {
now_ns()
} else {
0
};
let passthru_on: bool = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
// `--passthru -v` scans for the pattern's own matches so each line keeps its `-o`/`-r` spans;
// the renderer prints the scanned lines as context and other lines as matches while budget lasts.
let pos: bool = passthru_on && opts.invert;
let spans: bool = if pos {
positive_spans(opts, color)
} else {
needs_spans(opts, color)
};
let mut found: Scan = if pos {
if !matches!(check, BinaryCheck::Checked) && !opts.text && is_binary(data) {
Scan { lines: Vec::new(), binary: true }
} else {
scan_block_positive(data, opts, e, None, spans).map_err(rt::OneOf2::A)?
}
} else if matches!(check, BinaryCheck::Checked) {
scan_block(data, opts, e, limit, spans).map_err(rt::OneOf2::A)?
} else {
scan_whole(data, opts, e, limit, spans).map_err(rt::OneOf2::A)?
};
if found.binary {
return Ok(skipped_binary_hit(opts));
}
emit_scanned_slice(path, opts, e, color, data, &mut found, limit, passthru_on, pos, spans, track_stats, start_ns, false, sink, ctx, paint, shape)
}

/// [[search_slice]] for the file paths that flush `sink` as it grows: `--json` and `--vimgrep`
/// stream one row at a time, so a line with 32k matches costs O(chunk) RAM instead of
/// O(line * matches). Every other shape keeps the whole-slice renderer unchanged.
pub fn search_slice_live(path: &[u8], opts: &Options, e: &Engine, color: bool, data: &[u8], check: BinaryCheck, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let live: bool = !matches!(sink_mode, SinkMode::Buffer) && (opts.json || opts.vimgrep) && !opts.multiline && !opts.passthru && !matches!(shape, Shape::Context) && !matches!(shape, Shape::Quiet) && !is_count_mode(opts) && !matches!(opts.mode, Mode::List) && !matches!(opts.mode, Mode::FilesWithoutMatch);
if !live {
let hit: FileHit = search_slice(path, opts, e, color, data, check, sink, ctx, paint, shape)?;
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
return Ok(hit);
}
let mut decoded: Bytes = Bytes::new();
let slice_data = if opts.null_data {
let (mut tc, skip) = Transcoder::sniff(opts.encoding, data);
if tc.needs_decode() {
if data.len() as u64 > skip {
tc.decode_chunk(&data[skip as usize..data.len()], true, &mut decoded);
}
&decoded[..]
} else if matches!(tc.bom, BomKind::Utf8) {
&data[skip as usize..data.len()]
} else {
data
}
} else {
data
};
let o_own__;
let o: &Options = if opts.null_data {
let mut n_o: Options = copy_options(opts);
n_o.crlf = false;
n_o.text = true;
o_own__ = n_o;
&o_own__
} else {
opts
};
let limit: Option<u64> = file_limit(o);
let start_ns: u64 = now_ns();
let spans: bool = needs_spans(o, color);
let found: Scan = if o.null_data {
scan_records(slice_data, o, e, limit, spans).map_err(rt::OneOf2::A)?
} else if matches!(check, BinaryCheck::Checked) {
scan_block(slice_data, o, e, limit, spans).map_err(rt::OneOf2::A)?
} else {
scan_whole(slice_data, o, e, limit, spans).map_err(rt::OneOf2::A)?
};
if found.binary {
return Ok(skipped_binary_hit(o));
}
let budget_hit: bool = !found.lines.is_empty() && reached_limit(found.lines.len() as u64, limit);
let lines: u64 = found.lines.len() as u64;
let matches: u64 = if spans {
submatch_total_for(&found, suppress_zero_span_floor(o))
} else {
0
};
let searched: u64 = if !o.invert && lines > 0 && budget_hit {
found.lines[(lines - 1) as usize].full_end
} else {
slice_data.len() as u64
};
let mut bytes_printed: u64 = 0;
let mut elapsed_ns: u64 = 0;
if o.json {
if lines > 0 {
let jb: u64 = sink.len() as u64;
let jpath_9: Bytes = json_path(path, o);
json_begin(sink, &jpath_9);
let head: u64 = sink.len() as u64 - jb;
let body: u64 = render_scan_block_live(sink, path, slice_data, &found, 1, 0, o, e, color, sink_mode).map_err(rt::OneOf2::A)?;
bytes_printed = head + body;
elapsed_ns = elapsed_since(start_ns);
let jpath_10: Bytes = json_path(path, o);
json_end_stats(sink, &jpath_10, searched, lines, matches, None, bytes_printed, elapsed_ns, true);
} else {
elapsed_ns = elapsed_since(start_ns);
}
} else if lines > 0 {
let emitted: u64 = render_scan_block_live(sink, path, slice_data, &found, 1, 0, o, e, color, sink_mode).map_err(rt::OneOf2::A)?;
if o.stats {
bytes_printed = emitted;
elapsed_ns = elapsed_since(start_ns);
}
} else if o.stats {
elapsed_ns = elapsed_since(start_ns);
}
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
Ok(FileHit { matched: lines > 0, matched_lines: lines, matches, searched, bytes_printed, elapsed_ns })
}

/// The streaming cursor: where the carry sits in the file, which line starts it, and the budget
/// and counters that outlive one block.
#[derive(Clone, Copy, Debug)]
pub struct StreamState {
pub base: u64,
pub line_no: u64,
pub remaining: Option<u64>,
pub matched_lines: u64,
pub matches: u64,
pub started: bool,
pub stopped: Option<u64>,
/// The last line a spent budget still owes as `-A` context, or 0 when it owes none.
pub stop_line: u64,
pub done: bool,
/// First NUL byte offset seen during streaming when `!opts.text`, or `None`.
pub binary_offset: Option<u64>,
/// Cumulative JSON bytes emitted for `begin`/`match`/`context` records of this file.
pub bytes_printed: u64,
/// Monotonic start timestamp in nanoseconds when `opts.json` is enabled (else 0).
pub start_ns: u64,
/// File offset right after the last matching line seen by [[stream_part]] (for mapped
/// context-NUL `bytes_searched` in [[mapped_quit_searched]]; 0 when none matched yet).
pub(crate) last_match_end: u64,
/// Latched [[summary_keeps_after_context]] from the original `opts` before [[step_mapped_chunk]]
/// passes its `text.text = true` copy into [[stream_part]].
pub(crate) keep_summary_after: bool,
}

/// Decrements `st.remaining` by `n`, recording `stopped` offset and `stop_line`/`done` when the
/// `-m` budget is exhausted.
pub(crate) fn spend_budget(st: &mut StreamState, n: u64, record_stop: bool, stop_off: u64, stop_line: u64) {
if n == 0 {
return;
}
if let Some(left) = st.remaining {
let now: u64 = if left > n {
left - n
} else {
0
};
st.remaining = Some(now);
if now == 0 {
if record_stop {
st.stopped = Some(stop_off);
}
if stop_line > 0 {
st.stop_line = stop_line;
} else {
st.done = true;
}
}
}
}

/// Scans and prints one block of a streamed file: `part` is whole lines (whole records under
/// `--null-data`), `st.base` their first byte and `st.line_no` their first line number.
pub fn stream_part(path: &[u8], opts: &Options, e: &Engine, st: &mut StreamState, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, part: &[u8]) -> Result<(), rt::OneOf2<Errno, NotFound>> {
let term: u8 = record_term(opts);
let keep_summary_after: bool = st.keep_summary_after || summary_keeps_after_context(opts, shape);
if is_count_only(opts) && !keep_summary_after {
let n: u64 = count_part(part, opts, e, st.remaining).map_err(rt::OneOf2::A)?;
st.matched_lines = st.matched_lines + n;
spend_budget(st, n, false, 0, 0);
st.base = st.base + part.len() as u64;
return Ok(());
}
if is_direct_human(opts, paint.fmt.color, shape) || is_direct_only_match(opts, paint.fmt.color, shape, e) {
let mut path_buf: Bytes = display_path(path, opts.with_filename);
let hh: HumanHit = scan_human_block_reuse(part, &mut path_buf, st.line_no, opts, e, st.remaining, sink).map_err(rt::OneOf2::A)?;
let n: u64 = hh.matched_lines;
st.matched_lines = st.matched_lines + n;
st.matches += hh.matches;
{ let stop_off = st.base + hh.last_full_end; spend_budget(st, n, true, stop_off, 0) };
st.base = st.base + part.len() as u64;
if opts.line_number && !st.done {
st.line_no = hh.number + count_byte_avx2(&part[hh.counted_at as usize..part.len()], NL);
}
return Ok(());
}
let passthru_on: bool = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
// `--passthru -v` scans for the pattern's own matches so each line keeps its `-o`/`-r` spans.
let pos: bool = passthru_on && opts.invert;
let spans: bool = if pos {
positive_spans(opts, paint.fmt.color)
} else {
needs_spans(opts, paint.fmt.color)
};
let track_stats: bool = opts.json || opts.stats;
let extend_after: bool = opts.after > 0 && !opts.passthru && matches!(opts.limit, Some(_)) && opts_extends_after_matches(opts);
// Even context-only rows contribute to bytes searched under `--stats`.
let has_after_ctx: bool = matches!(shape, Shape::Context) || ((extend_after || track_stats) && is_count_mode(opts) && !opts.passthru) || keep_summary_after;
let in_after_tail: bool = has_after_ctx && st.stop_line > 0;
if in_after_tail {
if st.line_no <= st.stop_line {
let tail_end: u64 = if st.stop_line == u64::MAX {
part.len() as u64
} else {
skip_n_terms(part, 0, st.stop_line - st.line_no + 1, term)
};
let sub = &part[..tail_end as usize];
let found: Scan = if extend_after {
scan_after_tail(part, 0, tail_end, opts, e, spans).map_err(rt::OneOf2::A)?
} else {
Scan { lines: Vec::new(), binary: false }
};
let n: u64 = found.lines.len() as u64;
let matches: u64 = if spans {
submatch_total_for(&found, suppress_zero_span_floor(opts))
} else {
0
};
if matches!(shape, Shape::Context) {
let jb: u64 = if opts.json || opts.stats {
sink.len() as u64
} else {
0
};
if opts.null_data {
feed_records(ctx, sink, paint, e, sub, &found, st.line_no, st.base, st.stop_line).map_err(rt::OneOf2::B)?;
} else {
feed_lines(ctx, sink, paint, e, sub, &found, st.line_no, st.base, st.stop_line).map_err(rt::OneOf2::B)?;
}
if opts.json || opts.stats {
st.bytes_printed += stats_visible_len(&sink[jb as usize..sink.len()], paint.fmt.color && !opts.json);
}
}
st.matched_lines = st.matched_lines + n;
st.matches = st.matches + matches;
if n > 0 {
st.last_match_end = st.base + found.lines[(n - 1) as usize].full_end;
}
if !extend_after {
st.stopped = Some(st.base + tail_end);
} else if n > 0 {
st.stopped = Some(st.base + found.lines[(n - 1) as usize].full_end);
}
}
st.base = st.base + part.len() as u64;
st.line_no = st.line_no + count_byte_avx2(part, term);
if st.line_no > st.stop_line {
st.done = true;
}
return Ok(());
}
let mut found: Scan = if pos {
scan_part_positive(part, opts, e, None, spans).map_err(rt::OneOf2::A)?
} else {
scan_part(part, opts, e, st.remaining, spans).map_err(rt::OneOf2::A)?
};
let raw_n: u64 = found.lines.len() as u64;
let mut stop: u64 = st.stop_line;
let mut hit_now: bool = false;
let keep_passthru: bool = keep_summary_after && opts.passthru;
if has_after_ctx && (opts.after > 0 || keep_passthru) {
if let Some(left) = st.remaining {
if left > 0 && left <= raw_n {
stop = if keep_passthru {
u64::MAX
} else {
sat_add(st.line_no - 1, window_end(&found, Some(left), opts.after))
};
hit_now = true;
}
}
}
if hit_now && extend_after {
extend_after_matches(part, &mut found, opts, e, spans, opts.after).map_err(rt::OneOf2::A)?;
}
let mut n: u64 = found.lines.len() as u64;
let mut matches: u64 = if spans {
submatch_total_for(&found, suppress_zero_span_floor(opts))
} else {
0
};
let need_line_no: bool = opts.line_number || opts.json || passthru_on || matches!(shape, Shape::Context) || (has_after_ctx && opts.after > 0);
let term_bytes: u64 = if need_line_no || (pos && matches!(shape, Shape::Quiet)) {
count_byte_avx2(part, term)
} else {
0
};
if pos {
n = if matches!(shape, Shape::Quiet) {
let total: u64 = if part.is_empty() {
0
} else if part[part.len() - 1] == term {
term_bytes
} else {
term_bytes + 1
};
inverted_count_capped(total, raw_n, st.remaining)
} else {
0
};
matches = 0;
}
let mut line_no_done: bool = false;
if !matches!(shape, Shape::Quiet) {
if passthru_on {
let stop_at: u64 = if budget_spent(opts.limit) {
0
} else {
part.len() as u64
};
let jb: u64 = if track_stats {
sink.len() as u64
} else {
0
};
let mut pst: PassthruState = PassthruState { started: st.started, printed_any: ctx.printed_any, remaining: st.remaining, matched_lines: 0 };
render_passthru_block(sink, path, part, &found, st.line_no, st.base, opts, e, paint.fmt, stop_at, &mut pst);
st.started = pst.started;
ctx.printed_any = pst.printed_any;
if pos {
st.remaining = pst.remaining;
n = pst.matched_lines;
}
if track_stats {
st.bytes_printed += stats_visible_len(&sink[jb as usize..sink.len()], paint.fmt.color && !opts.json);
}
} else if matches!(shape, Shape::Context) {
if n == 0 && stop == 0 && matches!(opts.limit, None) && !opts.null_data {
let exact_ln: bool = opts.line_number || opts.json;
let mut next_ln: u64 = st.line_no;
if skip_zero_hit_context(ctx, part, &mut next_ln, st.base, exact_ln) {
st.line_no = next_ln;
line_no_done = true;
}
}
if !line_no_done {
let jb: u64 = if track_stats {
sink.len() as u64
} else {
0
};
// A record's own newlines stay inside one printed unit.
if opts.null_data {
feed_records(ctx, sink, paint, e, part, &found, st.line_no, st.base, stop).map_err(rt::OneOf2::B)?;
} else {
feed_lines(ctx, sink, paint, e, part, &found, st.line_no, st.base, stop).map_err(rt::OneOf2::B)?;
}
if track_stats {
st.bytes_printed += stats_visible_len(&sink[jb as usize..sink.len()], paint.fmt.color && !opts.json);
}
}
} else if opts.json {
if n > 0 {
let jb: u64 = sink.len() as u64;
if !st.started {
let jpath_11: Bytes = json_path(path, opts);
json_begin(sink, &jpath_11);
st.started = true;
}
render_scan_block(sink, path, part, &found, st.line_no, st.base, opts, e, paint.fmt.color);
st.bytes_printed += sink.len() as u64 - jb;
}
} else if is_count_mode(opts) || matches!(opts.mode, Mode::List) || matches!(opts.mode, Mode::FilesWithoutMatch) {} else if n > 0 {
let jb: u64 = if opts.stats {
sink.len() as u64
} else {
0
};
if use_heading(opts) && !st.started {
let shown: Bytes = shown_path_bytes(path, opts.path_separator, rt::path::host_flavor());
push_heading(sink, &shown, paint.fmt, paint.with_filename, heading_gap(ctx.printed_any));
st.started = true;
ctx.printed_any = true;
}
render_scan_block(sink, path, part, &found, st.line_no, st.base, opts, e, paint.fmt.color);
if opts.stats {
st.bytes_printed += stats_visible_len(&sink[jb as usize..sink.len()], paint.fmt.color);
}
}
}
st.matched_lines = st.matched_lines + n;
st.matches = st.matches + matches;
if n > 0 {
if passthru_on {
// Rendered `--passthru -v` blocks already debited `st.remaining` inside `render_passthru_block`.
if !pos || matches!(shape, Shape::Quiet) {
let spent: u64 = if pos {
n
} else {
raw_n
};
if let Some(left) = st.remaining {
st.remaining = Some(if left > spent {
left - spent
} else {
0
});
}
}
} else {
let mut end: u64 = found.lines[(n - 1) as usize].full_end;
st.last_match_end = st.base + end;
if hit_now && !extend_after && track_stats {
end = if keep_passthru {
part.len() as u64
} else {
skip_n_terms(part, end, opts.after, term)
};
}
{ let stop_off = st.base + end; spend_budget(st, raw_n, true, stop_off, stop) };
}
}
st.base = st.base + part.len() as u64;
if !line_no_done && need_line_no {
st.line_no = st.line_no + term_bytes;
}
if st.stop_line > 0 && st.line_no > st.stop_line {
st.done = true;
};
Ok(())
}

/// [[stream_part]] for the file paths that flush `sink` as it grows: `--json` and `--vimgrep`
/// stream one row at a time, so a huge line with 32k matches costs O(chunk) RAM instead of
/// O(line * matches). Every other shape streams through [[stream_part]] unchanged.
pub fn stream_part_live(path: &[u8], opts: &Options, e: &Engine, st: &mut StreamState, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, part: &[u8], sink_mode: SinkMode) -> Result<(), rt::OneOf2<Errno, NotFound>> {
let live: bool = !matches!(sink_mode, SinkMode::Buffer) && (opts.json || opts.vimgrep) && !opts.multiline && !opts.passthru && !matches!(shape, Shape::Context) && !matches!(shape, Shape::Quiet) && !is_count_mode(opts) && !matches!(opts.mode, Mode::List) && !matches!(opts.mode, Mode::FilesWithoutMatch);
if !live {
stream_part(path, opts, e, st, sink, ctx, paint, shape, part)?;
return Ok(());
}
let spans: bool = needs_spans(opts, paint.fmt.color);
let found: Scan = scan_part(part, opts, e, st.remaining, spans).map_err(rt::OneOf2::A)?;
let n: u64 = found.lines.len() as u64;
let matches: u64 = if spans {
submatch_total_for(&found, suppress_zero_span_floor(opts))
} else {
0
};
if opts.json {
if n > 0 {
let mut head: u64 = 0;
if !st.started {
let jb: u64 = sink.len() as u64;
let jpath_12: Bytes = json_path(path, opts);
json_begin(sink, &jpath_12);
head = sink.len() as u64 - jb;
st.started = true;
}
let body: u64 = render_scan_block_live(sink, path, part, &found, st.line_no, st.base, opts, e, paint.fmt.color, sink_mode).map_err(rt::OneOf2::A)?;
st.bytes_printed += head + body;
}
} else if n > 0 {
let emitted: u64 = render_scan_block_live(sink, path, part, &found, st.line_no, st.base, opts, e, paint.fmt.color, sink_mode).map_err(rt::OneOf2::A)?;
if opts.stats {
st.bytes_printed += emitted;
}
}
st.matched_lines = st.matched_lines + n;
st.matches = st.matches + matches;
let stop: u64 = st.stop_line;
if n > 0 {
{ let stop_off = st.base + found.lines[(n - 1) as usize].full_end; spend_budget(st, n, true, stop_off, stop) };
}
st.base = st.base + part.len() as u64;
if opts.line_number || opts.json {
st.line_no = st.line_no + count_byte_avx2(part, record_term(opts));
}
if st.stop_line > 0 && st.line_no > st.stop_line {
st.done = true;
};
Ok(())
}

/// Finalizes a non-binary streamed search (context drain, JSON `end`, or summary mode output).
pub fn finish_stream_ok(path: &[u8], opts: &Options, e: &Engine, st: StreamState, size: u64, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let searched: u64 = hit_search(st, size);
let mut matched: bool = st.matched_lines > 0;
let mut bp: u64 = st.bytes_printed;
let mut elapsed_ns: u64 = 0;
let track_stats: bool = opts.json || opts.stats;
if !matches!(shape, Shape::Quiet) {
if matches!(shape, Shape::Context) {
let jb: u64 = if track_stats {
sink.len() as u64
} else {
0
};
Ctx::finish_with(ctx, sink, paint, e).map_err(rt::OneOf2::B)?;
if track_stats {
bp += stats_visible_len(&sink[jb as usize..sink.len()], paint.fmt.color && !opts.json);
elapsed_ns = elapsed_since(st.start_ns);
if opts.json && ctx.started {
let jpath_13: Bytes = json_path(path, opts);
json_end_stats(sink, &jpath_13, searched, ctx.matched_lines, ctx.matches, st.binary_offset, bp, elapsed_ns, true);
}
}
} else if opts.json {
elapsed_ns = elapsed_since(st.start_ns);
if st.started {
let jpath_14: Bytes = json_path(path, opts);
json_end_stats(sink, &jpath_14, searched, st.matched_lines, st.matches, st.binary_offset, bp, elapsed_ns, true);
}
} else if is_count_mode(opts) || matches!(opts.mode, Mode::List) || matches!(opts.mode, Mode::FilesWithoutMatch) {
matched = emit_summary_mode(sink, path, opts, shape, st.matched_lines, st.matches, paint.fmt.color);
if opts.stats {
elapsed_ns = elapsed_since(st.start_ns);
}
} else if opts.stats {
elapsed_ns = elapsed_since(st.start_ns);
}
} else if matches!(opts.mode, Mode::FilesWithoutMatch) {
matched = st.matched_lines == 0 && !budget_spent(opts.limit);
if track_stats {
elapsed_ns = elapsed_since(st.start_ns);
}
} else if track_stats {
elapsed_ns = elapsed_since(st.start_ns);
}
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
Ok(FileHit { matched, matched_lines: st.matched_lines, matches: st.matches, searched, bytes_printed: bp, elapsed_ns })
}

/// Finalizes streaming output when a NUL byte stopped the scan at `nul_abs`.
pub fn finish_stream_binary(path: &[u8], opts: &Options, e: &Engine, origin: PathOrigin, nul_abs: u64, tc: &mut Transcoder, st: &mut StreamState, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, fd: Fd, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let explicit: bool = treat_as_binary(opts, origin);
if !explicit && (matches!(opts.mode, Mode::FilesWithoutMatch) || (matches!(opts.mode, Mode::List) && opts.invert)) {
carry.clear();
return Ok(walked_binary_quit_hit(opts, *st, st.base));
}
// Earlier clean 64 KiB blocks were already drained by the streaming loop (or [[finish_huge_nul]]),
// so `carry` holds the buffer that received the NUL. Only complete lines inside an unstripped
// `BOM_PEEK` read precede that buffer and still print as text, for both walked files and
// buffered explicit streams (stdin, pipes/FIFOs, and `--no-mmap` files). Mapped regular files
// (`MmapMode.Always`) stay excluded, while a non-regular `fd` cannot be mapped and still peeks.
let drain_prefix: bool = nul_abs > st.base && !st.done && allows_binary_peek_prefix(opts, nul_abs, tc.peek_len) && (!matches!(opts.mmap, MmapMode::Always) || !fd_stat_reg(fd).0);
if drain_prefix {
let nul_rel: u64 = nul_abs - st.base;
let stop: u64 = nul_rel.min(tc.peek_len.saturating_sub(st.base));
let lim: u64 = if stop <= carry.len() as u64 {
stop
} else {
carry.len() as u64
};
let pre_cut: u64 = last_line_end(&carry[..lim as usize], 0);
if pre_cut > 0 {
{
let part = &*carry;
stream_part(path, opts, e, st, sink, ctx, paint, shape, &part[..pre_cut as usize])?;
}
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
carry.drain(..pre_cut as usize);
}
if let Some(left) = st.remaining {
let passthru_on: bool = opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json);
if left == 0 && st.stop_line == 0 && (!passthru_on || budget_spent(opts.limit)) {
st.done = true;
}
}
if st.done {
carry.clear();
st.binary_offset = None;
return finish_stream_ok(path, opts, e, *st, st.base, sink, ctx, paint, shape, sink_mode);
}
}
if st.matched_lines > 0 {
if matches!(opts.mode, Mode::FilesWithoutMatch) {
carry.clear();
return Ok(FileHit { matched: false, matched_lines: st.matched_lines, matches: st.matches, searched: st.base, bytes_printed: 0, elapsed_ns: 0 });
}
// On a walked binary quit, count modes (and `-l`/`-q` when `--stats` disables early exit)
// suppress summary output and clear `matched` while retaining collected `--stats` counts.
if !explicit && walked_summary_quits(opts, shape) {
carry.clear();
return Ok(walked_binary_quit_hit(opts, *st, st.base));
}
carry.clear();
let mut bp: u64 = st.bytes_printed;
let mut elapsed_ns: u64 = 0;
if !matches!(shape, Shape::Quiet) {
if matches!(shape, Shape::Context) {
let jb: u64 = if opts.json {
sink.len() as u64
} else {
0
};
Ctx::finish_with(ctx, sink, paint, e).map_err(rt::OneOf2::B)?;
if opts.json {
bp += sink.len() as u64 - jb;
elapsed_ns = elapsed_since(st.start_ns);
if ctx.started {
let jpath_15: Bytes = json_path(path, opts);
json_end_stats(sink, &jpath_15, st.base, ctx.matched_lines, ctx.matches, st.binary_offset, bp, elapsed_ns, true);
}
}
} else if opts.json {
elapsed_ns = elapsed_since(st.start_ns);
if st.started {
let jpath_16: Bytes = json_path(path, opts);
json_end_stats(sink, &jpath_16, st.base, st.matched_lines, st.matches, st.binary_offset, bp, elapsed_ns, true);
}
} else if is_count_mode(opts) {
push_count(sink, path, count_value_for(opts, st.matched_lines, st.matches), opts, paint.fmt.color);
} else if matches!(opts.mode, Mode::List) {
push_path(sink, path, opts, paint.fmt.color);
}
if !opts.json && matches!(opts.mode, Mode::Lines) {
let nb0: u64 = if opts.stats {
sink.len() as u64
} else {
0
};
let mut fmt: Format = fmt_for(opts, paint.fmt.color);
fmt.show_path = opts.with_filename;
let notice: BinaryNotice = if explicit {
BinaryNotice::Matches
} else {
BinaryNotice::StoppedAfterMatch
};
let shown: Bytes = shown_path_bytes(path, opts.path_separator, rt::path::host_flavor());
push_binary_notice(sink, &shown, fmt, notice, nul_abs);
if opts.stats {
bp += stats_visible_len(&sink[nb0 as usize..sink.len()], paint.fmt.color);
elapsed_ns = elapsed_since(st.start_ns);
}
} else if opts.stats && !opts.json {
elapsed_ns = elapsed_since(st.start_ns);
}
} else if opts.json || opts.stats {
elapsed_ns = elapsed_since(st.start_ns);
}
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
return Ok(FileHit { matched: true, matched_lines: st.matched_lines, matches: st.matches, searched: st.base, bytes_printed: bp, elapsed_ns });
}
if !explicit || budget_spent(opts.limit) {
carry.clear();
let elapsed_ns: u64 = if opts.json || opts.stats {
elapsed_since(st.start_ns)
} else {
0
};
// Ripgrep counts the pre-NUL prefix it did search, even for a walked file it abandons here.
return Ok(FileHit { matched: false, matched_lines: 0, matches: 0, searched: st.base, bytes_printed: 0, elapsed_ns });
}
if !opts.quiet && matches!(opts.mode, Mode::Lines) && (opts.before > 0 || opts.passthru) {
let lim: u64 = if nul_abs <= st.base {
0
} else if nul_abs - st.base < carry.len() as u64 {
nul_abs - st.base
} else {
carry.len() as u64
};
let hit: bool = binary_first_line_matches(carry, st.base, BinaryFirstLine::Buffered(lim), opts, e).map_err(rt::OneOf2::A)?;
let searched: u64 = st.base + lim;
carry.clear();
let out_hit: FileHit = if hit {
emit_explicit_binary_hit(path, opts, paint.fmt.color, shape, nul_abs, searched, sink)
} else {
emit_explicit_binary_miss(path, opts, paint.fmt.color, shape, searched, sink)
};
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
return Ok(out_hit);
}
let res: (bool, u64) = fd_has_match_tc(opts, e, fd, tc, carry).map_err(rt::OneOf2::A)?;
let hit: FileHit = if res.0 {
emit_explicit_binary_hit(path, opts, paint.fmt.color, shape, nul_abs, nul_abs, sink)
} else {
emit_explicit_binary_miss(path, opts, paint.fmt.color, shape, nul_abs, sink)
};
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
Ok(hit)
}

/// Drains complete 64 KiB (`READ_BLOCK`) blocks strictly preceding the 64 KiB block holding
/// `nul_abs` before stopping on binary NUL, matching `rg 15.2.0`'s 64 KiB streaming cutoff.
pub fn finish_huge_nul(path: &[u8], opts: &Options, e: &Engine, origin: PathOrigin, nul_abs: u64, from_in: u64, st: &mut StreamState, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, fd: Fd, size: u64, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let mut from: u64 = from_in;
let clean_abs: u64 = (nul_abs / READ_BLOCK) * READ_BLOCK;
let mut blk_abs: u64 = ((st.base / READ_BLOCK) + 1) * READ_BLOCK;
while !st.done && blk_abs <= clean_abs {
let blk_end: u64 = blk_abs - st.base;
let bcut: u64 = last_line_end(&carry[..blk_end as usize], from);
if bcut > 0 {
{
let part = &*carry;
stream_part(path, opts, e, st, sink, ctx, paint, shape, &part[..bcut as usize])?;
}
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
carry.drain(..bcut as usize);
}
from = blk_abs - st.base;
blk_abs += READ_BLOCK;
}
if let Some(left) = st.remaining {
if left == 0 && st.stop_line == 0 {
st.done = true;
}
}
if st.done {
return finish_stream_ok(path, opts, e, *st, size, sink, ctx, paint, shape, sink_mode);
}
st.binary_offset = Some(nul_abs);
let mut tc: Transcoder = Transcoder::passthrough();
finish_stream_binary(path, opts, e, origin, nul_abs, &mut tc, st, carry, sink, ctx, paint, shape, fd, sink_mode)
}

/// Searches a file over `HUGE`, reading `CHUNK` at a time or fanning out across parallel `pread`
/// workers when `-j > 1`. Always closes `fd` on return or failure.
pub fn search_huge(path: &[u8], opts: &Options, e: &Engine, fd: Fd, size: u64, origin: PathOrigin, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let raw_fd: i32 = rt::os::into_raw(fd);
let owned_fd: Fd = rt::os::from_raw(raw_fd);
let _owned_fd_guard = Scoped::new(owned_fd, rt::os::close_quiet);
let step: u64 = if size == 0 {
READ_BLOCK
} else {
CHUNK
};
huge_search_step(path, opts, e, carry, sink, ctx, paint, shape, owned_fd, raw_fd, size, origin, step, sink_mode)
}

/// Maximum regular-file size (64 MiB) eligible for the zero-copy `read_map` single-huge-line path.
pub(crate) const MMAP_LONGLINE_MAX: u64 = 67108864;

/// Direct zero-copy human line streaming for a mapped buffer containing huge (`>= OUT_CHUNK`)
/// lines: emits prefixes through `sink` and writes long lines straight from `data` to fd 1.
pub(crate) fn stream_human_mapped(path: &[u8], opts: &Options, e: &Engine, data: &[u8], limit: Option<u64>, sink: &mut Bytes) -> Result<FileHit, Errno> {
let found: Scan = scan_block(data, opts, e, limit, false)?;
let n: u64 = found.lines.len() as u64;
let fmt: Format = fmt_for(opts, false);
for i in 0..n {
let lm = &found.lines[i as usize];
let mut line = &data[lm.start as usize..lm.full_end as usize];
if fmt.trim {
let body_end: u64 = if !line.is_empty() && line[line.len() - 1] == NL {
line.len() as u64 - 1
} else {
line.len() as u64
};
let mut start: u64 = 0;
while start < body_end && is_trim_ws(line[start as usize]) {
start += 1;
}
line = &line[start as usize..line.len()];
}
let fsep = field_sep_bytes(opts);
if line.len() as u64 >= OUT_CHUNK {
if fmt.show_path {
rt::push_bytes(sink, path);
rt::push_bytes(sink, fsep);
}
if fmt.show_line {
rt::bytes::bytes_::push_u64(sink, lm.number);
rt::push_bytes(sink, fsep);
}
flush(sink)?;
rt::os::write_raw_all(1, line)?;
if line[line.len() - 1] != NL {
rt::push_byte(sink, NL);
}
} else {
emit_human_line(sink, path, fsep, fmt.show_path, fmt.show_line, lm.number, line, fmt.trim);
if sink.len() as u64 >= OUT_CHUNK {
flush(sink)?;
}
}
}
let budget_hit: bool = n > 0 && reached_limit(n, limit);
let searched: u64 = if budget_hit {
found.lines[(n - 1) as usize].full_end
} else {
data.len() as u64
};
Ok(FileHit { matched: n > 0, matched_lines: n, matches: 0, searched, bytes_printed: 0, elapsed_ns: 0 })
}

/// Whether `e` is a literal/alternation whose needles contain no NUL byte (so NULs in an explicit
/// file cannot create or destroy boolean match existence under `-l`/`-q`/`--files-without-match`).
pub(crate) fn engine_literal_no_nul(e: &Engine) -> bool {
match e {
Engine::Literal { needle, .. } => !needle.is_empty() && find_nul_range(needle, 0, needle.len() as u64) == needle.len() as u64,
Engine::Literals { plan, has_empty, .. } => !*has_empty && 'find_8: { for i in 0..plan.needles.len() as u64 {
let n = &plan.needles[i as usize];
if n.is_empty() || find_nul_range(n, 0, n.len() as u64) < n.len() as u64 {
break 'find_8 false;
}
}
true
 },
Engine::Regex { .. } | Engine::Pcre { .. } => false,
}
}

/// Opens a read-only `std.ReadMap` for `path`.
pub(crate) fn open_read_map(path: &[u8]) -> Result<ReadMap, Errno> {
let fd: Fd = open_read_bytes(path)?;
let end_10__ = {
rt::os::mmap_ro_fd(fd, rt::os::regular_file_size(fd))
};
rt::os::close_quiet(fd);
end_10__
}
