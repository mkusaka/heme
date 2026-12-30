//! `apps/bbat/render.blood`.
use crate::*;

// Box drawing and notation glyphs, as UTF-8 byte sequences, so no line of output ever builds a
// temporary `str` for a glyph.
pub const GLYPH_H: [u8; 3] = *b"\xe2\x94\x80";

pub(crate) const GLYPH_V: [u8; 3] = *b"\xe2\x94\x82";

pub(crate) const GLYPH_TOP: [u8; 3] = *b"\xe2\x94\xac";

pub(crate) const GLYPH_CROSS: [u8; 3] = *b"\xe2\x94\xbc";

pub(crate) const GLYPH_BOTTOM: [u8; 3] = *b"\xe2\x94\xb4";

pub(crate) const GLYPH_BRANCH_L: [u8; 3] = *b"\xe2\x94\x9c";

pub(crate) const GLYPH_BRANCH_R: [u8; 3] = *b"\xe2\x94\xa4";

pub(crate) const GLYPH_MIDDOT: [u8; 2] = *b"\xc2\xb7";

pub(crate) const GLYPH_TAB: [u8; 3] = *b"\xe2\x86\xb9";

pub(crate) const GLYPH_CR: [u8; 3] = *b"\xe2\x90\x8d";

pub(crate) const GLYPH_LF: [u8; 3] = *b"\xe2\x90\x8a";

pub(crate) const GLYPH_DEL: [u8; 3] = *b"\xe2\x90\xa1";

pub(crate) const GLYPH_OVERLINE: [u8; 3] = *b"\xe2\x80\xbe";

pub const SCRATCH_CAP: u64 = 65_536;

pub(crate) const SCRATCH_FLUSH: u64 = 49_152;

/// Resolved panel geometry: `width` is the columns before the grid border (`0` when the panel is
/// off), `number_width` counts only the digits, and `content` is what is left of `term_width` for
/// file content. All three readers (`numbers`, `changes`, `grid`) are settled together so no
/// other function re-decides them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelGeom {
pub width: u64,
pub number_width: u64,
pub content: u64,
pub grid: bool,
pub changes: bool,
}

/// `true` when the input needs no decoration, no color, no rewriting and no range selection: the
/// caller can stream raw chunks straight to stdout. This is the multi-GB/s path.
/// An explicit `--wrap=character` only rewrites a row that color, a decoration or a terminal makes
/// the renderer's own (`bat 0.27.0`), so a plain pipe still streams whatever `--wrap` asks for.
pub fn can_passthrough(opts: RenderOpts, ranges: &[LineRange], hl_lines: &[LineRange]) -> bool {
if opts.color_enabled || opts.deco_enabled || opts.show_all {
return false;
}
if opts.tabs != 0 || opts.squeeze_blank {
return false;
}
if !ranges.is_empty() || !hl_lines.is_empty() || opts.diff_only {
return false;
}
if render_wrap_enabled(opts) {
return false;
}
!render_strip_on(opts)
}

/// Append `sz` the way `bat 0.26.1` prints it: whole bytes below 1000, then one decimal place of
/// KB/MB/GB, rounded half up. Only `push_u64` and single bytes are used, so the fixed-size header
/// row costs no allocation.
pub fn format_file_size(sz: u64, out: &mut Bytes) {
if sz < 1000 {
rt::bytes::bytes_::push_u64(out, sz);
rt::push_bytes(out, b" B");
return;
}
if sz <= 1_048_576 {
render_tenths(out, sz, 1000);
rt::push_bytes(out, b" KB");
return;
}
if sz <= 1_073_741_824 {
render_tenths(out, sz, 1_000_000);
rt::push_bytes(out, b" MB");
return;
}
render_tenths(out, sz, 1_000_000_000);
rt::push_bytes(out, b" GB");
}

/// Write `sz / unit` with one rounded decimal digit, without the `sz * 10` overflow.
pub(crate) fn render_tenths(out: &mut Bytes, sz: u64, unit: u64) {
let step: u64 = unit / 10;
let mut tenths = sz / step;
if sz % step >= step / 2 {
tenths += 1;
}
rt::bytes::bytes_::push_u64(out, tenths / 10);
rt::push_byte(out, b'.');
rt::push_byte(out, (tenths % 10) as u8 + b'0');
}

/// `true` when this file's lines have their ANSI sequences removed. Decided once per file, so a
/// row never re-asks the mode. `--show-all` disables stripping so controls stay visible.
pub(crate) fn render_strip_on(opts: RenderOpts) -> bool {
if opts.show_all {
return false;
}
if matches!(opts.strip_ansi, StripAnsiMode::Always) {
return true;
}
if matches!(opts.strip_ansi, StripAnsiMode::Auto) {
return !matches!(opts.lang, Lang::Plaintext);
}
false
}

/// `true` when `line_no` falls inside any range. `empty_all` decides what an empty list means:
/// `-r` with no range prints the whole file, `-H` with no range highlights no line.
pub(crate) fn render_in_ranges(line_no: u64, ranges: &[LineRange], empty_all: bool) -> bool {
let n: u64 = ranges.len() as u64;
if n == 0 {
return empty_all;
}
let mut i: u64 = 0;
while i < n {
let r: LineRange = ranges[i as usize];
let after: bool = r.start == 0 || line_no >= r.start;
let before: bool = r.end == 0 || line_no <= r.end;
if after && before {
return true;
}
i += 1;
}
false
}

/// Normalizes 1-based inclusive line ranges (`start == 0` -> 1, `end == 0` -> `std.u64.MAX`), drops
/// empty inverted ranges (`start > end`), and returns disjoint ascending intervals for O(1) cursor
/// queries inside `render_bytes`.
pub(crate) fn render_merge_ranges(ranges: &[LineRange]) -> Vec<LineRange> {
if ranges.is_empty() {
return Vec::new();
}
let mut tmp: Vec<LineRange> = Vec::with_capacity(ranges.len());
for i in 0..ranges.len() as u64 {
let r: LineRange = ranges[i as usize];
let s: u64 = if r.start == 0 {
1
} else {
r.start
};
let e: u64 = if r.end == 0 {
u64::MAX
} else {
r.end
};
if s <= e {
tmp.push(LineRange { start: s, end: e });
}
}
if tmp.len() <= 1 {
return tmp;
}
rt::sure(rt::vec_::sort_by(&mut tmp, |&a, &b| -> Result<_, std::convert::Infallible> { Ok(a.start.cmp(&b.start).then(a.end.cmp(&b.end))) }));
let mut merged: Vec<LineRange> = Vec::with_capacity(tmp.len());
let mut cur: LineRange = tmp[0];
for i in 1..tmp.len() as u64 {
let r: LineRange = tmp[i as usize];
if cur.end == u64::MAX || r.start <= cur.end + 1 {
if r.end > cur.end {
cur.end = r.end;
}
} else {
merged.push(cur);
cur = r;
}
}
merged.push(cur);
merged
}

/// Advances monotone cursor `idx` over disjoint ascending 1-based ranges (where `end == 0` or
/// `std.u64.MAX` means through EOF) and reports whether `line_no` is covered.
#[inline]
pub(crate) fn render_cursor_hit(line_no: u64, ranges: &[LineRange], idx: &mut u64) -> bool {
let n: u64 = ranges.len() as u64;
while *idx < n && ranges[*idx as usize].end != 0 && line_no > ranges[*idx as usize].end {
*idx += 1;
}
*idx < n && line_no >= ranges[*idx as usize].start
}

/// The lowest start (1 when a range is open-ended) and the highest closed end (0 when any range is
/// open-ended, i.e. unbounded) across `ranges`.
pub(crate) fn render_range_bounds(ranges: &[LineRange]) -> (u64, u64) {
let n: u64 = ranges.len() as u64;
if n == 0 {
return (1, 0);
}
let mut lo: u64 = 0;
let mut hi: u64 = 0;
let mut bounded: bool = true;
let mut i: u64 = 0;
while i < n {
let r: LineRange = ranges[i as usize];
let s: u64 = if r.start == 0 {
1
} else {
r.start
};
if lo == 0 || s < lo {
lo = s;
}
if r.end == 0 {
bounded = false;
} else if r.end > hi {
hi = r.end;
}
i += 1;
}
if !bounded {
hi = 0;
}
(lo, hi)
}

/// The git gutter kind for `line_no`; the table is 1-based (index 0 is a filler), exactly like
/// `detect.compute_git_changes` builds it.
pub(crate) fn render_change_at(line_no: u64, changes: &[ChangeKind]) -> ChangeKind {
if line_no >= changes.len() as u64 {
return ChangeKind::None;
}
changes[line_no as usize]
}

/// Highest addressable line, including a final unterminated row.
pub fn line_count(data: &[u8]) -> u64 {
if data.is_empty() {
return 0;
}
let count = rt::bytes::count_byte(data, b'\n');
if data[data.len() - 1] == b'\n' {
count
} else {
count + 1
}
}

/// Settle the panel once per file: decorations only when enabled, nothing when the terminal is
/// too narrow for numbers or a grid, changes only when the diff table actually has entries.
pub(crate) fn render_panel(opts: RenderOpts, changes: &[ChangeKind], data: &[u8], max_end: u64) -> PanelGeom {
let narrow: bool = opts.term_width < 12 && (opts.style.numbers || opts.style.grid);
if !opts.deco_enabled || narrow {
return PanelGeom { width: 0, number_width: 0, content: opts.term_width, grid: false, changes: false };
}
let mut number_width: u64 = 0;
if opts.style.numbers {
number_width = 4;
// A byte per row is the lower bound. A short range need not scan the rest of a large file.
if data.len() >= 10_000 && (max_end == 0 || max_end >= 10_000) {
let lines = if opts.diff_only && max_end > 0 {
max_end
} else {
line_count(data)
};
let last = if max_end > 0 && max_end < lines {
max_end
} else {
lines
};
if last >= 10_000 {
number_width = rt::text::decimal_len(last);
}
}
}
let changes_on: bool = opts.style.changes && !changes.is_empty();
let grid: bool = opts.style.grid;
let mut width: u64 = 0;
if number_width > 0 {
width += number_width + 1;
}
if changes_on {
width += 2;
}
let cols: u64 = if grid && width > 0 {
width + 2
} else {
width
};
let content: u64 = if opts.term_width > cols {
opts.term_width - cols
} else {
0
};
PanelGeom { width, number_width, content, grid, changes: changes_on }
}

pub(crate) fn render_blank(line: &[u8]) -> bool {
if line.is_empty() {
return true;
}
line.len() == 1 && line[0] == b'\r'
}

/// User ranges and changed regions are independent filters. Empty user ranges
/// mean the whole file; empty diff ranges under --diff mean no lines.
pub fn render_shown(line_no: u64, ranges: &[LineRange], diff: &[LineRange], diff_only: bool) -> bool {
render_in_ranges(line_no, ranges, true) && (!diff_only || render_in_ranges(line_no, diff, false))
}

pub(crate) fn render_has_size(opts: RenderOpts) -> bool {
matches!(opts.file_size, Some(_))
}

pub(crate) fn render_size(opts: RenderOpts) -> u64 {
match opts.file_size {
Some(sz) => sz,
None => 0,
}
}

/// Emit everything above the file content: the file separator, the top grid rule, the `File:` and
/// `Size:` rows and the `┼` divider. Returns `true` when the file has no content to print (binary
/// or empty), in which case the caller is done after this.
pub(crate) fn render_head(data: &[u8], display_name: &str, opts: RenderOpts, geom: PanelGeom, out: &mut Bytes) -> bool {
if opts.file_index > 0 {
if opts.style.rule && !opts.style.grid {
render_term_rule(out, opts);
} else if style_has_header(opts.style) && !opts.style.grid {
rt::push_byte(out, b'\n');
}
}
let binary: bool = !opts.show_all && (opts.deco_enabled || opts.color_enabled) && is_binary_chunk(data);
let empty: bool = data.is_empty();
if binary || empty {
if opts.deco_enabled && style_has_header(opts.style) {
if opts.style.grid {
render_rule(out, opts, geom, &GLYPH_TOP);
}
let tag: &str = if binary {
&(if is_utf16_bom(data) {
"   <UTF-16>"
} else {
"   <BINARY>"
})
} else {
"   <EMPTY>"
};
if opts.style.header_filename {
render_header_filename(out, opts, geom, display_name, tag);
}
if opts.style.header_filesize {
if render_has_size(opts) {
render_header_size(out, opts, geom, render_size(opts));
}
}
if opts.style.grid {
render_rule(out, opts, geom, &GLYPH_BOTTOM);
}
} else if binary {
render_binary_warning(out, display_name, opts.color_enabled);
}
return true;
}
if opts.deco_enabled {
if opts.style.grid {
render_rule(out, opts, geom, &GLYPH_TOP);
}
if style_has_header(opts.style) {
if opts.style.header_filename {
render_header_filename(out, opts, geom, display_name, "");
}
if opts.style.header_filesize {
if render_has_size(opts) {
render_header_size(out, opts, geom, render_size(opts));
}
}
if opts.style.grid {
render_rule(out, opts, geom, &GLYPH_CROSS);
}
}
}
false
}

/// The bottom grid rule closing a text file.
pub(crate) fn render_footer(opts: RenderOpts, geom: PanelGeom, out: &mut Bytes) {
if opts.deco_enabled && opts.style.grid {
render_rule(out, opts, geom, &GLYPH_BOTTOM);
}
}

/// `true` when the whole file is colored but undecorated, unwrapped, tab-free and
/// highlight-free: every row can take the color-only path and skip the panel, wrap and highlight
/// machinery entirely. Color gives `--wrap=character` a row of its own, so that takes the full
/// path. Decided once per file.
pub(crate) fn render_can_fast_plain(opts: RenderOpts, hl_lines: &[LineRange]) -> bool {
opts.color_enabled && !opts.deco_enabled && !opts.show_all && opts.tabs == 0 && hl_lines.is_empty() && !render_wrap_enabled(opts)
}

/// Stream the rendered rows using a caller-owned `ThemeSgr` and `scratch` buffer, flushing
/// scratch at `SCRATCH_FLUSH` and `out` at `IO_BUF_CAP`.
/// Return whether this input wrote anything, for separators between visible files.
pub fn render_bytes(data: &[u8], display_name: &str, opts: RenderOpts, sgr: &ThemeSgr, ranges: &[LineRange], hl_lines: &[LineRange], changes: &[ChangeKind], out: &mut Bytes, scratch: &mut Bytes, spans: &mut Vec<TokenSpan>, sink: &mut OutSink) -> Result<bool, SinkErr> {
if opts.diff_only && (changes.is_empty() || data.is_empty()) {
return Ok(false);
}
if can_passthrough(opts, ranges, hl_lines) {
let mut at: u64 = 0;
while at < data.len() as u64 {
let take: u64 = if data.len() as u64 - at > IO_BUF_CAP {
IO_BUF_CAP
} else {
data.len() as u64 - at
};
rt::push_bytes(out, &data[at as usize..(at + take) as usize]);
at += take;
sink_flush_buf(sink, out)?;
}
return Ok(!data.is_empty());
}
let diff: Vec<LineRange> = if opts.diff_only {
diff_ranges(changes, opts.diff_context, line_count(data))
} else {
Vec::new()
};
let (mut min_start, mut max_end) = render_range_bounds(ranges);
if opts.diff_only {
if diff.is_empty() {
return Ok(false);
}
let (first, last) = render_range_bounds(&diff);
if first > min_start {
min_start = first;
}
if max_end == 0 || last < max_end {
max_end = last;
}
if min_start > max_end {
return Ok(false);
}
}
let geom = render_panel(opts, changes, data, max_end);
if !opts.diff_only && render_head(data, display_name, opts, geom, out) {
let wrote = !out.is_empty();
sink_flush_buf(sink, out)?;
return Ok(wrote);
}
let strip_on: bool = render_strip_on(opts);
let fast_plain: bool = render_can_fast_plain(opts, hl_lines);
let all_shown: bool = ranges.is_empty() && !opts.diff_only && !opts.squeeze_blank;
if fast_plain && matches!(opts.lang, Lang::Plaintext) && all_shown && !strip_on {
let wrote_head: bool = !out.is_empty();
if wrote_head {
sink_flush_buf(sink, out)?;
}
stream_mapped(data, sink)?;
return Ok(!data.is_empty() || wrote_head);
}
let scan_limit: u64 = if max_end > 0 && max_end <= 512 {
let mut lp: u64 = 0;
let mut lk: u64 = 0;
while lk < max_end && lp < data.len() as u64 {
let nl_k: u64 = find_nl_fast(data, lp, data.len() as u64);
lp = if nl_k < data.len() as u64 {
nl_k + 1
} else {
data.len() as u64
};
lk += 1;
}
lp
} else {
data.len() as u64
};
let has_esc: bool = if !opts.color_enabled && !strip_on {
false
} else {
heme_ansi::find_control(data, 0, scan_limit) < scan_limit
};
let strip: bool = strip_on && has_esc;
let may_have_esc: bool = has_esc && !strip;
let fast_deco: bool = opts.deco_enabled && !opts.show_all && opts.tabs == 0 && !geom.changes && hl_lines.is_empty() && (!opts.color_enabled || !may_have_esc) && geom.number_width <= 20 && geom.width <= 20 && scratch.len() >= 128 && (!opts.color_enabled || ((sgr.ln_len as u64) <= 32 && (sgr.gut_len as u64) <= 28));
let use_scratch: bool = fast_plain || fast_deco;
let can_wrap: bool = render_wrap_enabled(opts) && geom.content >= 4;
let file_has_tab: bool = if can_wrap || opts.tabs > 0 {
rt::bytes::find_byte(data, 0, data.len() as u64, b'\t') < data.len() as u64
} else {
false
};
let mut panel: PanelCache = if fast_deco {
panel_cache_build(opts, geom, sgr, can_wrap, file_has_tab)
} else {
PanelCache { open: [0u8; 32], open_len: 0, mid: [0u8; 64], mid_len: 0, cont: [0u8; 64], cont_len: 0, num: [0u8; 32], num_width: 0, num_cur: 0, content: 0, tabw: 8, row_start: 0, lang: Lang::Plaintext, can_wrap: false, file_has_tab: false, force_nl: false, end_reset: false, is_plain: false }
};
let dst = &mut scratch[..];
let mut sat: u64 = 0;
let mut flushed_head: bool = false;
if use_scratch && !out.is_empty() {
flushed_head = true;
sink_flush_buf(sink, out)?;
}
let trim_cr = opts.deco_enabled && !opts.show_all && render_style_decorates(opts.style);
if use_scratch && all_shown && !strip && (!opts.color_enabled || !may_have_esc) {
let printed_fast: bool = render_fast_loop(data, opts, sgr, fast_deco, trim_cr, &mut panel, out, dst, spans, sink)?;
if !opts.diff_only || printed_fast {
render_footer(opts, geom, out);
}
let wrote: bool = printed_fast || flushed_head || !out.is_empty();
sink_flush_buf(sink, out)?;
return Ok(wrote);
}
let mut clean: Bytes = Bytes::new();
let mut pending: heme_ansi::Pending = heme_ansi::Pending::None;
let mut lex: LexState = lex_state_normal();
let norm_ranges: Vec<LineRange> = if !all_shown && ranges.len() > 1 {
render_merge_ranges(ranges)
} else {
Vec::new()
};
let norm_hl: Vec<LineRange> = if hl_lines.len() > 1 {
render_merge_ranges(hl_lines)
} else {
Vec::new()
};
let mut range_cur: u64 = 0;
let mut diff_cur: u64 = 0;
let mut hl_cur: u64 = 0;
let mut pos: u64 = 0;
let mut line_no: u64 = 1;
let mut printed_any = false;
let mut skipped = false;
let mut blank_run: u64 = 0;
while pos < data.len() as u64 {
if max_end > 0 && line_no > max_end {
break;
}
if !all_shown && line_no + 32 < min_start && !strip && matches!(lex.mode, LexMode::Normal) && lex.fence.is_none() {
let stateless: bool = !opts.color_enabled || matches!(opts.lang, Lang::Plaintext | Lang::Json | Lang::Dockerfile | Lang::Diff | Lang::Ini | Lang::Zig);
if stateless || matches!(opts.lang, Lang::Blood) {
let need_q: bool = !stateless;
let dlen_s: u64 = data.len() as u64;
let mut ok_pos: u64 = pos;
let mut ok_line: u64 = line_no;
let mut cp: u64 = pos;
while cp + 32 <= dlen_s && ok_line + 32 < min_start {
let v = U8x32::load(data, cp as usize);
if need_q && v.eq(U8x32::splat(b'"')).any() {
break;
}
let m_nl: u32 = v.eq(U8x32::splat(b'\n')).bitmask();
if m_nl != 0 {
ok_line += m_nl.count_ones() as u32 as u64;
ok_pos = cp + 32 - m_nl.leading_zeros() as u32 as u64;
}
cp += 32;
}
if ok_pos > pos {
pos = ok_pos;
line_no = ok_line;
skipped = true;
if pos >= dlen_s {
break;
}
}
}
}
let line_start: u64 = pos;
let nl: u64 = find_nl_fast(data, pos, data.len() as u64);
let had_nl: bool = nl < data.len() as u64;
let line_end: u64 = if had_nl {
nl
} else {
data.len() as u64
};
let line = &data[line_start as usize..line_end as usize];
pos = if had_nl {
nl + 1
} else {
data.len() as u64
};
let mut shown: bool = if all_shown {
true
} else if line_no < min_start {
false
} else if ranges.len() <= 1 && (!opts.diff_only || diff.len() <= 1) {
render_shown(line_no, ranges, &diff, opts.diff_only)
} else {
let in_user: bool = if ranges.len() <= 1 {
render_in_ranges(line_no, ranges, true)
} else {
render_cursor_hit(line_no, &norm_ranges, &mut range_cur)
};
in_user && (!opts.diff_only || render_cursor_hit(line_no, &diff, &mut diff_cur))
};
if !all_shown {
if !shown {
skipped = true;
} else if opts.squeeze_blank && render_blank(line) {
blank_run += 1;
shown = blank_run <= opts.squeeze_limit;
} else {
blank_run = 0;
}
}
// Normalize once, before deciding which lexer pass consumes this row.
let mut src = line;
if strip {
clean.clear();
heme_ansi::strip_into(line, &mut pending, heme_ansi::Strip::All, &mut clean);
src = &clean;
}
if !shown && !opts.color_enabled {
line_no += 1;
continue;
}
// CRLF is one line ending, so the lexer never sees the `\r`: a heredoc terminator, a
// trailing `\` continuation or a block-scalar indent matches exactly as it does with LF.
// The row still prints that byte unless a decorated style owns its line ending.
let lex_src = if !src.is_empty() && src[src.len() - 1] == b'\r' {
&src[..src.len() - 1]
} else {
src
};
if trim_cr {
src = lex_src;
}
if !shown {
scan_state_only(opts.lang, lex_src, &mut lex);
line_no += 1;
continue;
}
// A diff may select no physical rows, even with a nonempty change table.
if opts.diff_only && !printed_any && render_head(data, display_name, opts, geom, out) {
let wrote = !out.is_empty();
sink_flush_buf(sink, out)?;
return Ok(wrote);
}
if skipped && printed_any && opts.deco_enabled && opts.style.snip {
if use_scratch {
if !out.is_empty() {
sink_flush_buf(sink, out)?;
}
if sat > 0 {
sink_write(sink, &dst[..sat as usize])?;
sat = 0;
}
}
render_snip(out, opts, geom);
}
if use_scratch && !out.is_empty() {
flushed_head = true;
sink_flush_buf(sink, out)?;
}
skipped = false;
if use_scratch {
let src_win = if strip {
src
} else {
&data[line_start as usize..data.len()]
};
if fast_plain {
render_line_fast_plain(src, src_win, lex_src, had_nl, opts, sgr, may_have_esc, out, dst, &mut sat, spans, &mut lex);
} else {
render_line_fast_deco(src, src_win, lex_src, line_no, had_nl, sgr, &mut panel, out, dst, &mut sat, spans, &mut lex);
}
if !out.is_empty() {
printed_any = true;
if sat > 0 || out.len() as u64 >= IO_BUF_CAP {
sink_flush_buf(sink, out)?;
}
}
if sat > 0 {
printed_any = true;
if sat >= SCRATCH_FLUSH {
sink_write(sink, &dst[..sat as usize])?;
sat = 0;
}
}
} else {
let is_hl: bool = if hl_lines.len() <= 1 {
!hl_lines.is_empty() && render_in_ranges(line_no, hl_lines, false)
} else {
render_cursor_hit(line_no, &norm_hl, &mut hl_cur)
};
render_line(src, lex_src, line_no, had_nl, opts, sgr, geom, changes, is_hl, may_have_esc, out, dst, spans, &mut lex);
if !out.is_empty() {
printed_any = true;
}
if out.len() as u64 >= IO_BUF_CAP {
sink_flush_buf(sink, out)?;
}
}
line_no += 1;
}
if sat > 0 {
printed_any = true;
sink_write(sink, &dst[..sat as usize])?;
}
if !opts.diff_only || printed_any {
render_footer(opts, geom, out);
}
let wrote = printed_any || flushed_head || !out.is_empty();
sink_flush_buf(sink, out)?;
Ok(wrote)
}
