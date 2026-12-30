//! `apps/bgrep/output/render.blood`.
use crate::*;

/// Appends the JSON `begin` record for a file that has at least one record to print.
pub fn json_begin(out: &mut Bytes, path: &[u8]) {
rt::push_bytes(out, "{\"type\":\"begin\",\"data\":{\"path\":".as_bytes());
json_data(out, path);
rt::push_bytes(out, "}}\n".as_bytes());
}

pub(crate) fn json_line_record_impl(out: &mut Bytes, path: &[u8], show_line: bool, number: u64, offset: u64, text: &[u8], subs: &[Submatch], kind: LineKind, replace: &Option<Str>, e: &Engine, whole_text: bool) {
rt::push_bytes(out, "{\"type\":".as_bytes());
let tag: &str = if matches!(kind, LineKind::Match) {
"\"match\""
} else {
"\"context\""
};
rt::push_bytes(out, tag.as_bytes());
rt::push_bytes(out, ",\"data\":{\"path\":".as_bytes());
json_data(out, path);
rt::push_bytes(out, ",\"lines\":".as_bytes());
json_data(out, text);
rt::push_bytes(out, ",\"line_number\":".as_bytes());
if show_line {
push_num(out, number);
} else {
rt::push_bytes(out, "null".as_bytes());
}
rt::push_bytes(out, ",\"absolute_offset\":".as_bytes());
push_num(out, offset);
rt::push_bytes(out, ",\"submatches\":[".as_bytes());
let body = if whole_text {
text
} else {
&text[..line_body_len(text) as usize]
};
let caps: Vec<heme_regex::Captures> = match replace {
Some(tpl) => if !subs.is_empty() {
line_captures_for(body, tpl, e)
} else {
Vec::new()
},
None => Vec::new(),
};
let mut rep: Bytes = Bytes::new();
let mut pcre_cur: PcreReplayCursor = PcreReplayCursor { pos: 0, has_last_ne: false, last_ne_end: 0 };
for k in 0..subs.len() as u64 {
let sm: Submatch = subs[k as usize];
if k > 0 {
rt::push_byte(out, b',');
}
rt::push_bytes(out, "{\"match\":".as_bytes());
json_data(out, &text[sm.start as usize..sm.end as usize]);
if let Some(tpl) = replace {
rep.clear();
push_expanded_match_cur(&mut rep, body, sm, k, &caps, tpl, e, &mut pcre_cur);
rt::push_bytes(out, ",\"replacement\":".as_bytes());
json_data(out, &rep);
}
rt::push_bytes(out, ",\"start\":".as_bytes());
push_num(out, sm.start);
rt::push_bytes(out, ",\"end\":".as_bytes());
push_num(out, sm.end);
rt::push_byte(out, 125);
}
rt::push_bytes(out, "]}}\n".as_bytes());
}

/// Appends one `match` or `context` JSON record for a buffered line (body without its terminator).
pub fn json_line_record(out: &mut Bytes, path: &[u8], show_line: bool, number: u64, offset: u64, text: &[u8], subs: &[Submatch], kind: LineKind, replace: &Option<Str>, e: &Engine) {
json_line_record_impl(out, path, show_line, number, offset, text, subs, kind, replace, e, false);
}

/// Appends one `match` or `context` JSON record for a multiline `-U` block, expanding `-r`
/// templates against the full block text so matches consuming `\n` keep `$0` in bounds.
pub fn json_line_record_multi(out: &mut Bytes, path: &[u8], show_line: bool, number: u64, offset: u64, text: &[u8], subs: &[Submatch], kind: LineKind, replace: &Option<Str>, e: &Engine) {
json_line_record_impl(out, path, show_line, number, offset, text, subs, kind, replace, e, true);
}

/// Formats a monotonic nanosecond duration in ripgrep's JSON `Duration` shape.
pub fn push_json_duration(out: &mut Bytes, total_ns: u64, human_first: bool) {
let secs: u64 = total_ns / 1_000_000_000;
let nanos: u64 = total_ns % 1_000_000_000;
if human_first {
rt::push_bytes(out, "{\"human\":\"".as_bytes());
push_stats_secs(out, total_ns);
rt::push_bytes(out, "s\",\"nanos\":".as_bytes());
push_num(out, nanos);
rt::push_bytes(out, ",\"secs\":".as_bytes());
push_num(out, secs);
rt::push_byte(out, 125);
} else {
rt::push_bytes(out, "{\"secs\":".as_bytes());
push_num(out, secs);
rt::push_bytes(out, ",\"nanos\":".as_bytes());
push_num(out, nanos);
rt::push_bytes(out, ",\"human\":\"".as_bytes());
push_stats_secs(out, total_ns);
rt::push_bytes(out, "s\"}".as_bytes());
}
}

/// Formats a nanosecond duration as `S.UUUUUU` (6 decimal places, matching `rg --stats`).
pub fn push_stats_secs(out: &mut Bytes, total_ns: u64) {
let secs: u64 = total_ns / 1_000_000_000;
let nanos: u64 = total_ns % 1_000_000_000;
let usec_raw: u64 = (nanos + 500) / 1000;
let h_secs: u64 = if usec_raw >= 1_000_000 {
secs + 1
} else {
secs
};
let h_usec: u64 = if usec_raw >= 1_000_000 {
0
} else {
usec_raw
};
push_num(out, h_secs);
rt::push_byte(out, 46);
let mut d: u64 = 100_000;
while d >= 1 {
rt::push_byte(out, (48 + (h_usec / d) % 10) as u8);
d /= 10;
}
}

/// Appends the human `--stats` footer matching `rg --stats` format.
pub fn push_human_stats(out: &mut Bytes, totals: Totals, total_ns: u64) {
rt::push_byte(out, NL);
push_num(out, totals.matches);
rt::push_bytes(out, " matches\n".as_bytes());
push_num(out, totals.lines);
rt::push_bytes(out, " matched lines\n".as_bytes());
push_num(out, totals.matched_files);
rt::push_bytes(out, " files contained matches\n".as_bytes());
push_num(out, totals.searches);
rt::push_bytes(out, " files searched\n".as_bytes());
push_num(out, totals.bytes_printed);
rt::push_bytes(out, " bytes printed\n".as_bytes());
push_num(out, totals.bytes);
rt::push_bytes(out, " bytes searched\n".as_bytes());
push_stats_secs(out, totals.elapsed_ns);
rt::push_bytes(out, " seconds spent searching\n".as_bytes());
push_stats_secs(out, total_ns);
rt::push_bytes(out, " seconds total\n".as_bytes());
}

/// Computes elapsed monotonic nanoseconds since `start_ns`, returning 0 when `start_ns == 0`.
#[inline]
pub fn elapsed_since(start_ns: u64) -> u64 {
if start_ns == 0 {
return 0;
}
let now: u64 = now_ns();
if now >= start_ns {
now - start_ns
} else {
0
}
}

/// Appends the JSON `end` record with full file statistics, `bytes_printed`, and `elapsed_ns`.
pub fn json_end_stats(out: &mut Bytes, path: &[u8], searched: u64, matched_lines: u64, matches: u64, binary_offset: Option<u64>, bytes_printed: u64, elapsed_ns: u64, with_match: bool) {
rt::push_bytes(out, "{\"type\":\"end\",\"data\":{\"path\":".as_bytes());
json_data(out, path);
rt::push_bytes(out, ",\"binary_offset\":".as_bytes());
match binary_offset {
Some(off) => push_num(out, off),
None => rt::push_bytes(out, "null".as_bytes()),
}
rt::push_bytes(out, ",\"stats\":{\"elapsed\":".as_bytes());
push_json_duration(out, elapsed_ns, false);
rt::push_bytes(out, (if with_match {
",\"searches\":1,\"searches_with_match\":1,\"bytes_searched\":"
} else {
",\"searches\":1,\"searches_with_match\":0,\"bytes_searched\":"
}).as_bytes());
push_num(out, searched);
rt::push_bytes(out, ",\"bytes_printed\":".as_bytes());
push_num(out, bytes_printed);
rt::push_bytes(out, ",\"matched_lines\":".as_bytes());
push_num(out, matched_lines);
rt::push_bytes(out, ",\"matches\":".as_bytes());
push_num(out, matches);
rt::push_bytes(out, "}}}\n".as_bytes());
}

/// Writes one matching line under `-o`/`--only-matching`: each non-overlapping match span on
/// its own line (with optional `-r` replacement, per-span `--column`, and per-span `-b`).
pub(crate) fn push_only_matching(out: &mut Bytes, path: &[u8], number: u64, offset: u64, text: &[u8], subs: &[Submatch], kind: LineKind, field_sep: &[u8], fmt: Format, replace: &Option<Str>, e: &Engine) {
if subs.is_empty() {
push_prefix_at(out, path, number, None, offset, kind, field_sep, field_sep, fmt);
push_line_body(out, text, subs, kind, fmt, &None, e);
return;
}
let body = &text[..line_body_len_opt(text, fmt) as usize];
let caps: Vec<heme_regex::Captures> = match replace {
Some(tpl) => line_captures_for(body, tpl, e),
None => Vec::new(),
};
let mut tmp: Bytes = Bytes::new();
// Under `-r` every span's printed column and offset follow the *replaced* text (`rg` lays the
// rewritten line out left to right), so track that layout instead of the original `sm.start`.
let mut rep_pos: u64 = 0;
let mut prev_end: u64 = 0;
let mut pcre_cur: PcreReplayCursor = PcreReplayCursor { pos: 0, has_last_ne: false, last_ne_end: 0 };
for k in 0..subs.len() as u64 {
let sm: Submatch = subs[k as usize];
let mcol: bool = fmt.has_match_color();
match replace {
Some(tpl) => {
if sm.start > prev_end {
rep_pos += sm.start - prev_end;
}
let start_pos: u64 = rep_pos;
tmp.clear();
push_expanded_match_cur(&mut tmp, body, sm, k, &caps, tpl, e, &mut pcre_cur);
rep_pos += tmp.len() as u64;
prev_end = sm.end;
push_prefix_at(out, path, number, Some(start_pos + 1), offset + start_pos, kind, field_sep, field_sep, fmt);
let tout = if fmt.trim {
ltrim_ascii_ws(&tmp)
} else {
&tmp[..]
};
if let Some(max_col) = fmt.max_columns {
if tout.len() as u64 > max_col {
if fmt.max_columns_preview {
let tv = tout;
let cut: u64 = preview_cut_pos(tv, max_col);
if mcol && cut > 0 {
push_color_open(out, fmt.colors.matched);
}
rt::push_bytes(out, &tv[..cut as usize]);
if mcol && cut > 0 {
rt::push_bytes(out, ANSI_RESET.as_bytes());
}
rt::push_bytes(out, " [... 0 more matches]".as_bytes());
} else {
rt::push_bytes(out, "[Omitted long matching line]".as_bytes());
}
} else if !tout.is_empty() {
if mcol {
push_color_open(out, fmt.colors.matched);
}
rt::push_bytes(out, tout);
if mcol {
rt::push_bytes(out, ANSI_RESET.as_bytes());
}
}
} else if !tout.is_empty() {
if mcol {
push_color_open(out, fmt.colors.matched);
}
rt::push_bytes(out, tout);
if mcol {
rt::push_bytes(out, ANSI_RESET.as_bytes());
}
}
},
None => {
push_prefix_at(out, path, number, Some(sm.start + 1), offset + sm.start, kind, field_sep, field_sep, fmt);
let span = if fmt.trim {
ltrim_ascii_ws(&text[sm.start as usize..sm.end as usize])
} else {
&text[sm.start as usize..sm.end as usize]
};
if let Some(max_col) = fmt.max_columns {
if span.len() as u64 > max_col {
if fmt.max_columns_preview {
let cut: u64 = preview_cut_pos(span, max_col);
if mcol && cut > 0 {
push_color_open(out, fmt.colors.matched);
}
rt::push_bytes(out, &span[..cut as usize]);
if mcol && cut > 0 {
rt::push_bytes(out, ANSI_RESET.as_bytes());
}
rt::push_bytes(out, " [... 0 more matches]".as_bytes());
} else {
rt::push_bytes(out, "[Omitted long matching line]".as_bytes());
}
} else if !span.is_empty() {
if mcol {
push_color_open(out, fmt.colors.matched);
}
rt::push_bytes(out, span);
if mcol {
rt::push_bytes(out, ANSI_RESET.as_bytes());
}
}
} else if !span.is_empty() {
if mcol {
push_color_open(out, fmt.colors.matched);
}
rt::push_bytes(out, span);
if mcol {
rt::push_bytes(out, ANSI_RESET.as_bytes());
}
}
},
}
push_line_term(out, fmt);
}
}

pub(crate) fn first_col(subs: &[Submatch]) -> Option<u64> {
if !subs.is_empty() {
Some(subs[0].start + 1)
} else {
None
}
}

#[derive(Debug)]
pub(crate) struct VimgrepReplaced {
pub rendered: Bytes,
pub rep_subs: Vec<Submatch>,
pub adj_subs: Vec<Submatch>,
pub cut: u64,
pub omitted: bool,
}

#[derive(Debug)]
pub(crate) struct VimgrepPlain {
pub cut: u64,
pub omitted: bool,
pub vshift: Vec<Submatch>,
}

pub(crate) fn vimgrep_trim_cut(text: &[u8], fmt: Format) -> u64 {
let body_end: u64 = line_body_len_opt(text, fmt);
let mut cut: u64 = 0;
if fmt.trim {
while cut < body_end && is_trim_ws(text[cut as usize]) {
cut += 1;
}
}
cut
}

pub(crate) fn shift_submatches(subs: &[Submatch], cut: u64) -> Vec<Submatch> {
let mut shifted: Vec<Submatch> = Vec::with_capacity(subs.len());
for k in 0..subs.len() as u64 {
let s: u64 = if subs[k as usize].start > cut {
subs[k as usize].start - cut
} else {
0
};
let e2: u64 = if subs[k as usize].end > cut {
subs[k as usize].end - cut
} else {
0
};
shifted.push(Submatch { start: s, end: e2 });
}
shifted
}

pub(crate) fn prep_vimgrep_replaced(body: &[u8], suffix: &[u8], subs: &[Submatch], fmt: Format, tpl: &str, e: &Engine) -> VimgrepReplaced {
let caps: Vec<heme_regex::Captures> = line_captures_for(body, tpl, e);
let (mut rendered, rep_subs) = replace_line_with_spans(body, subs, &caps, tpl, e);
if !suffix.is_empty() {
rt::push_bytes(&mut rendered, suffix);
}
let rv_all = &rendered[..];
let cut: u64 = vimgrep_trim_cut(rv_all, fmt);
let adj_subs: Vec<Submatch> = shift_submatches(&rep_subs, cut);
let omitted: bool = exceeds_max_cols(&rv_all[cut as usize..rv_all.len()], fmt.max_columns);
VimgrepReplaced { rendered, rep_subs, adj_subs, cut, omitted }
}

pub(crate) fn prep_vimgrep_plain(text: &[u8], subs: &[Submatch], fmt: Format) -> VimgrepPlain {
// `--trim` shortens the body before `--max-columns` decides omission, like `rg`.
let cut: u64 = vimgrep_trim_cut(text, fmt);
let omitted: bool = exceeds_max_cols(&text[cut as usize..text.len()], fmt.max_columns);
// Only the preview path reads shifted spans; plain rows reuse `text` and `subs`.
let vshift: Vec<Submatch> = if omitted && fmt.max_columns_preview {
shift_submatches(subs, cut)
} else {
Vec::new()
};
VimgrepPlain { cut, omitted, vshift }
}

pub(crate) fn push_vimgrep_omitted(out: &mut Bytes, vtext: &[u8], vsubs: &[Submatch], match_count: u64, kind: LineKind, fmt: Format) {
if fmt.max_columns_preview {
if let Some(max_col) = fmt.max_columns {
let body = &vtext[..line_body_len_opt(vtext, fmt) as usize];
push_preview_body(out, body, vsubs, kind, fmt, max_col);
}
} else {
push_omitted_line(out, kind, match_count, fmt);
}
}

pub(crate) fn push_vimgrep_replaced_body(out: &mut Bytes, rv: &[u8], suffix: &[u8], asm: Submatch, adj_subs: &[Submatch], omitted: bool, kind: LineKind, fmt: Format) {
if omitted {
push_vimgrep_omitted(out, rv, adj_subs, adj_subs.len() as u64, kind, fmt);
} else if fmt.has_match_color() && asm.end > asm.start {
if asm.start > 0 {
rt::push_bytes(out, &rv[..asm.start as usize]);
}
push_color_open(out, fmt.colors.matched);
rt::push_bytes(out, &rv[asm.start as usize..asm.end as usize]);
rt::push_bytes(out, ANSI_RESET.as_bytes());
if asm.end < rv.len() as u64 {
rt::push_bytes(out, &rv[asm.end as usize..rv.len()]);
}
finish_line_nl(out, suffix, fmt);
} else {
rt::push_bytes(out, rv);
finish_line_nl(out, suffix, fmt);
}
}

pub(crate) fn push_vimgrep_plain_body(out: &mut Bytes, text: &[u8], vtext: &[u8], subs: &[Submatch], k: u64, vsubs: &[Submatch], omitted: bool, kind: LineKind, fmt: Format, e: &Engine) {
if omitted {
push_vimgrep_omitted(out, vtext, vsubs, subs.len() as u64, kind, fmt);
} else {
push_line_body(out, text, &subs[k as usize..(k + 1) as usize], kind, fmt, &None, e);
}
}

/// Writes one matching line under `--vimgrep`: emits one full `path:line:col:text` line per
/// submatch on the line (matching `rg --vimgrep`, highlighting only that row's submatch).
pub(crate) fn push_vimgrep_line(out: &mut Bytes, path: &[u8], number: u64, offset: u64, text: &[u8], subs: &[Submatch], kind: LineKind, field_sep: &[u8], fmt: Format, replace: &Option<Str>, e: &Engine) {
if subs.is_empty() {
push_prefix_at(out, path, number, None, offset, kind, field_sep, field_sep, fmt);
push_line_body(out, text, subs, kind, fmt, replace, e);
return;
}
match replace {
Some(tpl) => {
let body = &text[..line_body_len_opt(text, fmt) as usize];
let suffix = &text[body.len()..text.len()];
let prep: VimgrepReplaced = prep_vimgrep_replaced(body, suffix, subs, fmt, tpl, e);
let rv_all = &prep.rendered[..];
let rv = &rv_all[prep.cut as usize..rv_all.len()];
let adj_subs = &prep.adj_subs[..];
for k in 0..subs.len() as u64 {
let rsm: Submatch = prep.rep_subs[k as usize];
push_prefix_at(out, path, number, Some(rsm.start + 1), offset + rsm.start, kind, field_sep, field_sep, fmt);
push_vimgrep_replaced_body(out, rv, suffix, adj_subs[k as usize], adj_subs, prep.omitted, kind, fmt);
}
},
None => {
let prep: VimgrepPlain = prep_vimgrep_plain(text, subs, fmt);
let vtext = &text[prep.cut as usize..text.len()];
let vsubs = &prep.vshift[..];
for k in 0..subs.len() as u64 {
let sm: Submatch = subs[k as usize];
push_prefix_at(out, path, number, Some(sm.start + 1), offset + sm.start, kind, field_sep, field_sep, fmt);
push_vimgrep_plain_body(out, text, vtext, subs, k, vsubs, prep.omitted, kind, fmt, e);
}
},
}
}

/// Visible bytes of one freshly pushed segment: SGR escapes vanish under `--stats`, everything
/// else counts exactly as written.
#[inline]
pub(crate) fn seg_visible(seg: &[u8], vis: bool) -> u64 {
if vis {
stats_visible_len(seg, true)
} else {
seg.len() as u64
}
}

/// [[push_vimgrep_line]] for a sink that streams to fd 1: the same bytes, but every row flushes
/// once the buffer fills, so a line with 32k matches never holds 32k rendered rows of RAM.
/// Returns exact bytes emitted (visible bytes under `--stats` with colour, else raw bytes).
pub(crate) fn push_vimgrep_line_live(sink: &mut Bytes, path: &[u8], number: u64, offset: u64, text: &[u8], subs: &[Submatch], kind: LineKind, field_sep: &[u8], fmt: Format, replace: &Option<Str>, e: &Engine, track_visible: bool) -> Result<u64, Errno> {
let vis: bool = track_visible && fmt.color;
let mut emitted: u64 = 0;
if subs.is_empty() {
let bp: u64 = sink.len() as u64;
push_prefix_at(sink, path, number, None, offset, kind, field_sep, field_sep, fmt);
emitted += seg_visible(&sink[bp as usize..sink.len()], vis);
let bb: u64 = sink.len() as u64;
push_line_body(sink, text, subs, kind, fmt, replace, e);
emitted += seg_visible(&sink[bb as usize..sink.len()], vis);
if sink.len() as u64 >= OUT_CHUNK {
flush(sink)?;
}
return Ok(emitted);
}
match replace {
Some(tpl) => {
let body = &text[..line_body_len_opt(text, fmt) as usize];
let suffix = &text[body.len()..text.len()];
let prep: VimgrepReplaced = prep_vimgrep_replaced(body, suffix, subs, fmt, tpl, e);
let rv_all = &prep.rendered[..];
let rv = &rv_all[prep.cut as usize..rv_all.len()];
let adj_subs = &prep.adj_subs[..];
for k in 0..subs.len() as u64 {
let rsm: Submatch = prep.rep_subs[k as usize];
let bp: u64 = sink.len() as u64;
push_prefix_at(sink, path, number, Some(rsm.start + 1), offset + rsm.start, kind, field_sep, field_sep, fmt);
emitted += seg_visible(&sink[bp as usize..sink.len()], vis);
let bb: u64 = sink.len() as u64;
push_vimgrep_replaced_body(sink, rv, suffix, adj_subs[k as usize], adj_subs, prep.omitted, kind, fmt);
emitted += seg_visible(&sink[bb as usize..sink.len()], vis);
if sink.len() as u64 >= OUT_CHUNK {
flush(sink)?;
}
}
},
None => {
// Plain rows (no colour, no trim, no `-M`) are the 32k-match hot path: copy `text`
// straight into the sink, one row per match, flushing at every chunk boundary.
if matches!(fmt.max_columns, None) && !fmt.color && !fmt.trim && !fmt.crlf && fmt.term == NL {
let needs_nl: bool = text.is_empty() || text[text.len() - 1] != NL;
for k in 0..subs.len() as u64 {
let sm: Submatch = subs[k as usize];
let bp: u64 = sink.len() as u64;
push_prefix_at(sink, path, number, Some(sm.start + 1), offset + sm.start, kind, field_sep, field_sep, fmt);
emitted += sink.len() as u64 - bp;
if text.len() as u64 >= OUT_CHUNK {
write_bytes(sink, text)?;
} else {
rt::push_bytes(sink, text);
}
emitted += text.len() as u64;
if needs_nl {
rt::push_byte(sink, NL);
emitted += 1;
}
if sink.len() as u64 >= OUT_CHUNK {
flush(sink)?;
}
}
return Ok(emitted);
}
let prep: VimgrepPlain = prep_vimgrep_plain(text, subs, fmt);
let vtext = &text[prep.cut as usize..text.len()];
let vsubs = &prep.vshift[..];
for k in 0..subs.len() as u64 {
let sm: Submatch = subs[k as usize];
let bp: u64 = sink.len() as u64;
push_prefix_at(sink, path, number, Some(sm.start + 1), offset + sm.start, kind, field_sep, field_sep, fmt);
emitted += seg_visible(&sink[bp as usize..sink.len()], vis);
let bb: u64 = sink.len() as u64;
push_vimgrep_plain_body(sink, text, vtext, subs, k, vsubs, prep.omitted, kind, fmt, e);
emitted += seg_visible(&sink[bb as usize..sink.len()], vis);
if sink.len() as u64 >= OUT_CHUNK {
flush(sink)?;
}
}
},
}
Ok(emitted)
}

/// Appends matching lines of a block in `--vimgrep` format (one output line per submatch).
pub(crate) fn render_vimgrep(out: &mut Bytes, path: &[u8], data: &[u8], scan: &Scan, first_line: u64, base: u64, field_sep: &[u8], fmt: Format, replace: &Option<Str>, e: &Engine) {
for i in 0..scan.lines.len() as u64 {
let lm = &scan.lines[i as usize];
let subs = &scan.lines[i as usize].matches[..scan.lines[i as usize].matches.len()];
push_vimgrep_line(out, path, first_line - 1 + lm.number, base + lm.start, &data[lm.start as usize..lm.full_end as usize], subs, LineKind::Match, field_sep, fmt, replace, e);
}
}

/// Appends matching lines of a block using `fmt` prefix/colour settings and optional replacement.
pub fn render_human(out: &mut Bytes, path: &[u8], data: &[u8], scan: &Scan, first_line: u64, base: u64, field_sep: &[u8], fmt: Format, replace: &Option<Str>, e: &Engine) {
if !fmt.color && !fmt.null_sep && !fmt.show_col && !fmt.show_offset && !fmt.crlf && (fmt.term == NL) && !fmt.trim && matches!(fmt.max_columns, None) && matches!(replace, None) {
let base_ln: u64 = first_line - 1;
for i in 0..scan.lines.len() as u64 {
let lm = &scan.lines[i as usize];
emit_human_line(out, path, field_sep, fmt.show_path, fmt.show_line, base_ln + lm.number, &data[lm.start as usize..lm.full_end as usize], fmt.trim);
}
return;
}
for i in 0..scan.lines.len() as u64 {
let lm = &scan.lines[i as usize];
let subs = &scan.lines[i as usize].matches[..scan.lines[i as usize].matches.len()];
push_match_prefix(out, path, first_line - 1 + lm.number, first_col(subs), base + lm.start, field_sep, fmt);
push_line_body(out, &data[lm.start as usize..lm.full_end as usize], subs, LineKind::Match, fmt, replace, e);
}
}

/// Appends match spans in a block (`-o`/`--only-matching`) using `fmt`.
pub(crate) fn render_only_at(out: &mut Bytes, path: &[u8], data: &[u8], scan: &Scan, first_line: u64, base: u64, field_sep: &[u8], fmt: Format, replace: &Option<Str>, e: &Engine) {
for i in 0..scan.lines.len() as u64 {
let lm = &scan.lines[i as usize];
let subs = &scan.lines[i as usize].matches[..scan.lines[i as usize].matches.len()];
push_only_matching(out, path, first_line - 1 + lm.number, base + lm.start, &data[lm.start as usize..lm.full_end as usize], subs, LineKind::Match, field_sep, fmt, replace, e);
}
}

/// Appends one `match` JSON record per matching line of a block; `base` is the block's byte offset.
pub fn render_json_matches(out: &mut Bytes, path: &[u8], show_line: bool, data: &[u8], scan: &Scan, first_line: u64, base: u64, replace: &Option<Str>, e: &Engine) {
for i in 0..scan.lines.len() as u64 {
let lm = &scan.lines[i as usize];
json_line_record(out, path, show_line, first_line - 1 + lm.number, base + lm.start, &data[lm.start as usize..lm.full_end as usize], &scan.lines[i as usize].matches[..scan.lines[i as usize].matches.len()], LineKind::Match, replace, e);
}
}

/// Single shared render dispatch for JSON, `-o`, `--vimgrep`, and human lines across whole-file,
/// streaming, and parallel workers.
pub fn render_scan_block(out: &mut Bytes, path: &[u8], data: &[u8], scan: &Scan, first_line: u64, base: u64, opts: &Options, e: &Engine, color: bool) {
let shown: Bytes = shown_path_bytes(path, opts.path_separator, rt::path::host_flavor());
if opts.json {
// `--json` names the real path; `--path-separator` rewrites displayed paths only.
render_json_matches(out, path, opts.line_number, data, scan, first_line, base, &opts.replace, e);
} else if opts.only_matching {
render_only_at(out, &shown, data, scan, first_line, base, field_sep_bytes(opts), fmt_for(opts, color), &opts.replace, e);
} else if opts.vimgrep {
render_vimgrep(out, &shown, data, scan, first_line, base, field_sep_bytes(opts), fmt_for(opts, color), &opts.replace, e);
} else {
render_human(out, &shown, data, scan, first_line, base, field_sep_bytes(opts), fmt_for(opts, color), &opts.replace, e);
}
}

/// [[render_scan_block]] for the streaming file path, which hands it a sink that is flushed to
/// fd 1 as it grows: `--json` and `--vimgrep` stream one row at a time (so a line with 32k
/// matches costs O(chunk) RAM instead of O(line x matches)), everything else renders the block as
/// usual. Returns exact bytes emitted (visible bytes under `--stats` with colour, else raw).
pub fn render_scan_block_live(sink: &mut Bytes, path: &[u8], data: &[u8], scan: &Scan, first_line: u64, base: u64, opts: &Options, e: &Engine, color: bool, sink_mode: SinkMode) -> Result<u64, Errno> {
if matches!(sink_mode, SinkMode::Buffer) {
let b0: u64 = sink.len() as u64;
render_scan_block(sink, path, data, scan, first_line, base, opts, e, color);
return Ok(if opts.stats && !opts.json {
stats_visible_len(&sink[b0 as usize..sink.len()], color)
} else {
sink.len() as u64 - b0
});
}
if opts.json {
let mut emitted: u64 = 0;
for i in 0..scan.lines.len() as u64 {
let lm = &scan.lines[i as usize];
let subs = &scan.lines[i as usize].matches[..scan.lines[i as usize].matches.len()];
emitted += stream_json_line_record(sink, path, opts.line_number, first_line - 1 + lm.number, base + lm.start, &data[lm.start as usize..lm.full_end as usize], subs, &opts.replace, e)?;
if matches!(sink_mode, SinkMode::LineFlush) && !sink.is_empty() {
flush(sink)?;
}
}
return Ok(emitted);
}
if !opts.only_matching && opts.vimgrep {
let shown: Bytes = shown_path_bytes(path, opts.path_separator, rt::path::host_flavor());
let fmt: Format = fmt_for(opts, color);
let mut emitted: u64 = 0;
for i in 0..scan.lines.len() as u64 {
let lm = &scan.lines[i as usize];
let subs = &scan.lines[i as usize].matches[..scan.lines[i as usize].matches.len()];
emitted += push_vimgrep_line_live(sink, &shown, first_line - 1 + lm.number, base + lm.start, &data[lm.start as usize..lm.full_end as usize], subs, LineKind::Match, field_sep_bytes(opts), fmt, &opts.replace, e, opts.stats)?;
if matches!(sink_mode, SinkMode::LineFlush) && !sink.is_empty() {
flush(sink)?;
}
}
return Ok(emitted);
}
let b0: u64 = sink.len() as u64;
render_scan_block(sink, path, data, scan, first_line, base, opts, e, color);
let emitted: u64 = if opts.stats {
stats_visible_len(&sink[b0 as usize..sink.len()], color)
} else {
sink.len() as u64 - b0
};
if should_flush(sink_mode, sink.len() as u64) {
flush(sink)?;
}
Ok(emitted)
}

/// Tracks file-begin, heading-separator, and inverted-match budget state across streamed
/// `--passthru` blocks.
#[derive(Clone, Copy, Debug)]
pub struct PassthruState {
pub started: bool,
pub printed_any: bool,
pub remaining: Option<u64>,
pub matched_lines: u64,
}

/// Claims one slot from `pst.remaining` for a non-matching `--passthru -v` record, returning
/// `Match` (and counting it in `pst.matched_lines`) while budget remains or `Context` once spent.
#[inline]
pub(crate) fn take_invert_kind(pst: &mut PassthruState) -> LineKind {
if let Some(left) = pst.remaining {
if left == 0 {
return LineKind::Context;
}
pst.remaining = Some(left - 1);
}
pst.matched_lines += 1;
LineKind::Match
}

/// Renders all lines in `data[0..stop_at]` under `--passthru` (with no `--` separators).
/// Under `-v` `scan` holds the *pattern* matches, so the lines it lists are printed as
/// `LineKind.Context` (with `-` separators); each other line claims one slot from
/// `pst.remaining`, counting into `pst.matched_lines` as `LineKind.Match` until spent and
/// rendering as `LineKind.Context` thereafter.
pub fn render_passthru_block(out: &mut Bytes, path: &[u8], data: &[u8], scan: &Scan, first_line: u64, base: u64, opts: &Options, e: &Engine, fmt: Format, stop_at: u64, pst: &mut PassthruState) {
let shown: Bytes = shown_path_bytes(path, opts.path_separator, rt::path::host_flavor());
let lim: u64 = if stop_at < data.len() as u64 {
stop_at
} else {
data.len() as u64
};
if lim == 0 {
return;
}
let mut k: u64 = 0;
let mut at: u64 = 0;
let mut number: u64 = first_line;
let empty_subs: &[Submatch] = &[];
while at < lim {
let end: u64 = rt::bytes::find_byte(data, at, lim, fmt.term);
let full_end: u64 = if end < lim {
end + 1
} else {
end
};
let local: u64 = number - first_line + 1;
let text = &data[at as usize..full_end as usize];
let has_pat: bool = k < scan.lines.len() as u64 && scan.lines[k as usize].number == local;
let kind: LineKind = if opts.invert {
if has_pat {
LineKind::Context
} else {
take_invert_kind(pst)
}
} else {
if has_pat {
LineKind::Match
} else {
LineKind::Context
}
};
let msep = field_sep_bytes(opts);
let csep = field_context_sep_bytes(opts);
let sep = if matches!(kind, LineKind::Match) {
msep
} else {
csep
};
if opts.json {
// `--json` names the real path; `--path-separator` rewrites displayed paths only.
if !pst.started {
json_begin(out, path);
pst.started = true;
}
if has_pat {
let subs = &scan.lines[k as usize].matches[..scan.lines[k as usize].matches.len()];
json_line_record(out, path, opts.line_number, number, base + at, text, subs, kind, &opts.replace, e);
k += 1;
} else {
json_line_record(out, path, opts.line_number, number, base + at, text, empty_subs, kind, &None, e);
}
} else {
if use_heading(opts) && !pst.started {
push_heading(out, &shown, fmt, opts.with_filename, heading_gap(pst.printed_any));
pst.started = true;
pst.printed_any = true;
}
if has_pat {
let subs = &scan.lines[k as usize].matches[..scan.lines[k as usize].matches.len()];
if opts.only_matching {
push_only_matching(out, &shown, number, base + at, text, subs, kind, sep, fmt, &opts.replace, e);
} else if opts.vimgrep {
push_vimgrep_line(out, &shown, number, base + at, text, subs, kind, sep, fmt, &opts.replace, e);
} else {
push_prefix_at(out, &shown, number, first_col(subs), base + at, kind, msep, csep, fmt);
push_line_body(out, text, subs, kind, fmt, &opts.replace, e);
}
k += 1;
} else {
push_prefix_at(out, &shown, number, None, base + at, kind, msep, csep, fmt);
push_line_body(out, text, empty_subs, kind, fmt, &None, e);
}
}
if full_end == end && end == lim {
break;
}
at = full_end;
number += 1;
}
}
