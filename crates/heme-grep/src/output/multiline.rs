//! `apps/bgrep/output/multiline.blood`.
use crate::*;

pub(crate) fn clip_span(sm: Submatch, rel_lo: u64, rel_hi: u64, include_end_empty: bool) -> Option<Submatch> {
if sm.start == sm.end {
if sm.start >= rel_lo && (if include_end_empty {
sm.start <= rel_hi
} else {
sm.start < rel_hi
}) {
Some(Submatch { start: sm.start - rel_lo, end: sm.end - rel_lo })
} else {
None
}
} else if sm.end > rel_lo && sm.start < rel_hi {
let lo: u64 = if sm.start > rel_lo {
sm.start - rel_lo
} else {
0
};
let hi: u64 = if sm.end < rel_hi {
sm.end - rel_lo
} else {
rel_hi - rel_lo
};
if hi > lo {
Some(Submatch { start: lo, end: hi })
} else {
None
}
} else {
None
}
}

/// Clips `block_subs` (relative to block start) to physical line `[rel_lo..rel_hi)`, keeping
/// empty matches sitting at `rel_hi`.
pub(crate) fn clip_subs_to_line(block_subs: &[Submatch], rel_lo: u64, rel_hi: u64) -> Vec<Submatch> {
let mut out: Vec<Submatch> = Vec::new();
for k in 0..block_subs.len() as u64 {
let sm: Submatch = block_subs[k as usize];
if sm.end < rel_lo {
continue;
}
if sm.start > rel_hi {
break;
}
if let Some(c) = clip_span(sm, rel_lo, rel_hi, true) {
out.push(c);
}
}
out
}

/// Whether any block span intersects the physical line `[rel_lo..rel_hi)`.
pub(crate) fn line_has_span(block_subs: &[Submatch], rel_lo: u64, rel_hi: u64) -> bool {
for k in 0..block_subs.len() as u64 {
let sm: Submatch = block_subs[k as usize];
if sm.end < rel_lo {
continue;
}
if sm.start > rel_hi {
break;
}
if matches!(clip_span(sm, rel_lo, rel_hi, false), Some(_)) {
return true;
}
}
false
}

/// The block spans belonging to the physical line range `[rel_lo..rel_hi)` (terminators included),
/// re-based to `rel_lo` and clamped to the range so multi-line matches never underflow `u64`.
pub(crate) fn line_spans(block_subs: &[Submatch], rel_lo: u64, rel_hi: u64) -> Vec<Submatch> {
let mut out: Vec<Submatch> = Vec::new();
for k in 0..block_subs.len() as u64 {
let sm: Submatch = block_subs[k as usize];
if sm.end < rel_lo {
continue;
}
if sm.start > rel_hi {
break;
}
if let Some(c) = clip_span(sm, rel_lo, rel_hi, false) {
out.push(c);
}
}
out
}

pub(crate) fn push_group_sep(out: &mut Bytes, opts: &Options, fmt: Format) {
push_context_sep(out, &opts.context_separator, fmt);
}

#[inline]
pub(crate) fn shown_prefix_path(path: &[u8], opts: &Options, fmt: Format) -> Bytes {
if fmt.show_path {
shown_path_bytes(path, opts.path_separator, rt::path::host_flavor())
} else {
Bytes::new()
}
}

/// Renders one physical line of a matched or context range.
pub(crate) fn emit_multi_physical_line(out: &mut Bytes, shown: &[u8], ln: u64, col: Option<u64>, offset: u64, text: &[u8], subs: &[Submatch], kind: LineKind, opts: &Options, fmt: Format, e: &Engine, block_has_spans: bool) {
push_prefix_at(out, shown, ln, col, offset, kind, field_sep_bytes(opts), field_context_sep_bytes(opts), fmt);
// With submatches on a multiline match block, `rg` writes its own `--crlf` terminator;
// zero-span blocks (such as after-`-m` tail fallbacks and `-v`) keep an existing terminator.
let end: u64 = if fmt.crlf && matches!(kind, LineKind::Match) && block_has_spans && needs_spans(opts, fmt.color) {
line_body_len_opt(text, fmt)
} else {
text.len() as u64
};
push_line_body(out, &text[..end as usize], subs, kind, fmt, &None, e);
}

/// Emits a zero-span multiline match block one physical line at a time without rewriting existing
/// LF terminators under `--crlf`, matching `rg -o` and `rg --vimgrep`.
pub(crate) fn emit_multi_whole_fallback_lines(out: &mut Bytes, shown: &[u8], chunk: &[u8], start_off: u64, first_line: u64, opts: &Options, fmt: Format, e: &Engine) {
let mut pos: u64 = 0;
let mut ln: u64 = first_line;
while pos < chunk.len() as u64 {
let nl: u64 = rt::bytes::find_byte(chunk, pos, chunk.len() as u64, NL);
let full_end: u64 = if nl < chunk.len() as u64 {
nl + 1
} else {
chunk.len() as u64
};
let no_subs: &[Submatch] = &[];
emit_multi_physical_line(out, shown, ln, None, start_off + pos, &chunk[pos as usize..full_end as usize], no_subs, LineKind::Match, opts, fmt, e, false);
if full_end == nl && nl == chunk.len() as u64 {
break;
}
pos = full_end;
ln += 1;
}
}

/// Emits `-o` output for a multiline block: each submatch (or replaced text) split on `\n` with
/// per-line prefix, column, byte offset, and color (repeating match start col/offset on continuation lines).
pub(crate) fn emit_multi_only_block(out: &mut Bytes, path: &[u8], data: &[u8], blk: &MultiBlock, opts: &Options, fmt: Format, e: &Engine, allow_whole_fallback: bool) {
let chunk = &data[blk.start as usize..blk.full_end as usize];
let shown: Bytes = shown_prefix_path(path, opts, fmt);
if blk.subs.is_empty() {
if !allow_whole_fallback {
return;
}
// A file whose only match has no submatch (e.g. terminal `\Z` on an unterminated last
// line) prints its whole matched line, matching `rg -o`; blocks trailing an earlier real
// match stay silent so `printf 'x\n!' | bgrep -U -o '\w*\s*$'` prints only `x`.
emit_multi_whole_fallback_lines(out, &shown, chunk, blk.start, blk.first_line, opts, fmt, e);
return;
}
let caps: Vec<heme_regex::Captures> = match &opts.replace {
Some(tpl) => line_captures_for(chunk, tpl, e),
None => Vec::new(),
};
let mut tmp: Bytes = Bytes::new();
let mut prev_off: u64 = 0;
let mut cur_ln: u64 = blk.first_line;
let mut pcre_cur: PcreReplayCursor = PcreReplayCursor { pos: 0, has_last_ne: false, last_ne_end: 0 };
for k in 0..blk.subs.len() as u64 {
let sm: Submatch = blk.subs[k as usize];
if sm.start >= prev_off {
cur_ln += count_byte_avx2(&chunk[prev_off as usize..sm.start as usize], NL);
} else {
cur_ln = blk.first_line + count_byte_avx2(&chunk[..sm.start as usize], NL);
}
prev_off = sm.start;
let base_ln: u64 = cur_ln;
// Intentional byte-exact ripgrep 16.0.0 parity (9e734ec6e9): only --vimgrep uses line_begin.
let first_col_val: u64 = sm.start + 1;
let match_off: u64 = blk.start + sm.start;
let span_bytes = match &opts.replace {
Some(tpl) => {
tmp.clear();
push_expanded_match_cur(&mut tmp, chunk, sm, k, &caps, tpl, e, &mut pcre_cur);
&tmp[..]
},
None => &chunk[sm.start as usize..sm.end as usize],
};
let mcol: bool = fmt.has_match_color();
let mut at: u64 = 0;
let mut seg_idx: u64 = 0;
loop {
let nl: u64 = rt::bytes::find_byte(span_bytes, at, span_bytes.len() as u64, NL);
let mut seg_end: u64 = nl;
if opts.crlf && seg_end > at && span_bytes[(seg_end - 1) as usize] == 13 {
seg_end -= 1;
}
let seg = if fmt.trim {
ltrim_ascii_ws(&span_bytes[at as usize..seg_end as usize])
} else {
&span_bytes[at as usize..seg_end as usize]
};
if seg_end == at {
if nl >= span_bytes.len() as u64 {
break;
}
at = nl + 1;
seg_idx += 1;
continue;
}
push_match_prefix(out, &shown, base_ln + seg_idx, Some(first_col_val), match_off, field_sep_bytes(opts), fmt);
if let Some(max_col) = fmt.max_columns {
if seg.len() as u64 > max_col {
if fmt.max_columns_preview {
let cut: u64 = preview_cut_pos(seg, max_col);
if mcol && cut > 0 {
push_color_open(out, fmt.colors.matched);
}
rt::push_bytes(out, &seg[..cut as usize]);
if mcol && cut > 0 {
rt::push_bytes(out, ANSI_RESET.as_bytes());
}
rt::push_bytes(out, " [... 0 more matches]".as_bytes());
} else {
rt::push_bytes(out, "[Omitted long matching line]".as_bytes());
}
} else if !seg.is_empty() {
if mcol {
push_color_open(out, fmt.colors.matched);
}
rt::push_bytes(out, seg);
if mcol {
rt::push_bytes(out, ANSI_RESET.as_bytes());
}
}
} else if !seg.is_empty() {
if mcol {
push_color_open(out, fmt.colors.matched);
}
rt::push_bytes(out, seg);
if mcol {
rt::push_bytes(out, ANSI_RESET.as_bytes());
}
}
push_line_term(out, fmt);
if nl >= span_bytes.len() as u64 {
break;
}
if nl + 1 == span_bytes.len() as u64 {
break;
}
at = nl + 1;
seg_idx += 1;
}
}
}

/// Emits `--vimgrep` output for a multiline block: one `path:line:col:first_line_text` row per submatch.
pub(crate) fn emit_multi_vimgrep_block(out: &mut Bytes, path: &[u8], data: &[u8], blk: &MultiBlock, opts: &Options, fmt: Format, e: &Engine, allow_whole_fallback: bool) {
let chunk = &data[blk.start as usize..blk.full_end as usize];
let shown: Bytes = shown_prefix_path(path, opts, fmt);
if blk.subs.is_empty() {
if allow_whole_fallback {
emit_multi_whole_fallback_lines(out, &shown, chunk, blk.start, blk.first_line, opts, fmt, e);
}
return;
}
let no_caps = Vec::new();
let mut tmp = Bytes::new();
let mut pcre_cur = PcreReplayCursor { pos: 0, has_last_ne: false, last_ne_end: 0 };
let mut prev_off: u64 = 0;
let mut cur_ln: u64 = blk.first_line;
for k in 0..blk.subs.len() as u64 {
let sm: Submatch = blk.subs[k as usize];
if sm.start >= prev_off {
cur_ln += count_byte_avx2(&chunk[prev_off as usize..sm.start as usize], NL);
} else {
cur_ln = blk.first_line + count_byte_avx2(&chunk[..sm.start as usize], NL);
}
prev_off = sm.start;
let ln: u64 = cur_ln;
let ls: u64 = line_begin(chunk, sm.start);
if sm.end <= ls {
let Some(tpl) = &opts.replace else {
continue;
};
tmp.clear();
push_expanded_match_cur(&mut tmp, chunk, sm, 0, &no_caps, tpl, e, &mut pcre_cur);
if tmp.is_empty() {
continue;
}
}
let nl: u64 = rt::bytes::find_byte(chunk, ls, chunk.len() as u64, NL);
let full_le: u64 = if nl < chunk.len() as u64 {
nl + 1
} else {
chunk.len() as u64
};
let line_slice = &chunk[ls as usize..full_le as usize];
let te: u64 = crlf_text_end(chunk, ls, nl, fmt.crlf);
let rel_lo: u64 = sm.start - ls;
let raw_hi: u64 = if sm.end < te {
sm.end - ls
} else {
te - ls
};
let rel_hi: u64 = if raw_hi > rel_lo {
raw_hi
} else {
rel_lo
};
let row_sub: Vec<Submatch> = vec![Submatch { start: rel_lo, end: rel_hi }];
emit_multi_physical_line(out, &shown, ln, Some(rel_lo + 1), blk.start + ls, line_slice, &row_sub, LineKind::Match, opts, fmt, e, true);
}
}

/// Emits one physical line of a `-r` block, optionally without its prefix (when it continues a
/// line an earlier replacement left open) and without its terminator (when a replacement consumed
/// the block's final newline; the caller flushes it before the next line). Under `--crlf`,
/// terminated lines only rewrite their terminator when `block_has_spans` is true (matching
/// `emit_multi_physical_line`).
pub(crate) fn emit_multi_replace_line(out: &mut Bytes, shown: &[u8], ln: u64, col: Option<u64>, offset: u64, text: &[u8], subs: &[Submatch], opts: &Options, fmt: Format, e: &Engine, prefix: bool, term: bool, block_has_spans: bool) {
let mark: u64 = out.len() as u64;
if prefix {
push_prefix_at(out, shown, ln, col, offset, LineKind::Match, field_sep_bytes(opts), field_context_sep_bytes(opts), fmt);
}
let end: u64 = if fmt.crlf && term && block_has_spans {
line_body_len_opt(text, fmt)
} else {
text.len() as u64
};
push_line_body(out, &text[..end as usize], subs, LineKind::Match, fmt, &None, e);
if !term && out.len() as u64 > mark {
let mut n: u64 = out.len() as u64;
if out[(n - 1) as usize] == fmt.term {
n -= 1;
}
if fmt.crlf && n > mark && out[(n - 1) as usize] == 13 {
n -= 1;
}
out.truncate(n as usize);
}
}

/// Emits `-r` replacement output for a multiline block (expanding matches across `\n` boundaries).
/// Returns whether the output line is left unterminated (a replacement swallowed the block's final
/// newline) for the next block or context range to continue.
pub(crate) fn emit_multi_replace_block(out: &mut Bytes, path: &[u8], data: &[u8], blk: &MultiBlock, tpl: &str, opts: &Options, fmt: Format, e: &Engine, open_line: bool) -> bool {
let chunk = &data[blk.start as usize..blk.full_end as usize];
let caps: Vec<heme_regex::Captures> = line_captures_for(chunk, tpl, e);
let mut rendered: Bytes = Bytes::with_capacity(chunk.len() + tpl.len());
let mut rep_subs: Vec<Submatch> = Vec::with_capacity(blk.subs.len());
let mut at: u64 = 0;
let mut pcre_cur: PcreReplayCursor = PcreReplayCursor { pos: 0, has_last_ne: false, last_ne_end: 0 };
for k in 0..blk.subs.len() as u64 {
let sm: Submatch = blk.subs[k as usize];
if sm.start > at {
rt::push_bytes(&mut rendered, &chunk[at as usize..sm.start as usize]);
}
let rs: u64 = rendered.len() as u64;
push_expanded_match_cur(&mut rendered, chunk, sm, k, &caps, tpl, e, &mut pcre_cur);
rep_subs.push(Submatch { start: rs, end: rendered.len() as u64 });
at = sm.end;
}
if at < chunk.len() as u64 {
rt::push_bytes(&mut rendered, &chunk[at as usize..chunk.len()]);
}
let rv = &rendered[..];
if rv.is_empty() {
return open_line;
}
let first_nl: u64 = rt::bytes::find_byte(rv, 0, rv.len() as u64, NL);
// Intentional byte-exact ripgrep 16.0.0 parity (9e734ec6e9): only --vimgrep uses line_begin.
let rep_col: Option<u64> = if !rep_subs.is_empty() {
Some(rep_subs[0].start + 1)
} else {
None
};
let shown: Bytes = if !open_line || first_nl + 1 < rv.len() as u64 {
shown_prefix_path(path, opts, fmt)
} else {
Bytes::new()
};
let mut pos: u64 = 0;
let mut ln: u64 = blk.first_line;
let mut first: bool = true;
while pos < rv.len() as u64 {
let nl: u64 = if first {
first_nl
} else {
rt::bytes::find_byte(rv, pos, rv.len() as u64, NL)
};
let full_end: u64 = if nl < rv.len() as u64 {
nl + 1
} else {
rv.len() as u64
};
let te: u64 = crlf_text_end(rv, pos, nl, fmt.crlf);
let lsubs: Vec<Submatch> = clip_subs_to_line(&rep_subs, pos, te);
let tail_open: bool = full_end == rv.len() as u64 && rv[rv.len() - 1] != fmt.term;
emit_multi_replace_line(out, &shown, ln, rep_col, blk.start + pos, &rv[pos as usize..full_end as usize], &lsubs, opts, fmt, e, !(first && open_line), !tail_open, !blk.subs.is_empty());
first = false;
if full_end == nl && nl == rv.len() as u64 {
break;
}
pos = full_end;
ln += 1;
}
rv[rv.len() - 1] != fmt.term
}

/// Emits the `--json` records of one multiline block: a run of adjacent lines holding spans is one
/// record, while a line kept matched by an empty match right after `\n` (no span of its own) gets
/// its own record with `submatches: []`, matching `rg -U --json`.
pub(crate) fn emit_multi_json_block(out: &mut Bytes, path: &[u8], data: &[u8], blk: &MultiBlock, opts: &Options, e: &Engine) {
let chunk = &data[blk.start as usize..blk.full_end as usize];
let jpath: Bytes = json_path(path, opts);
let all = &blk.subs[..];
let no_subs: &[Submatch] = &[];
let mut pos: u64 = 0;
let mut ln: u64 = blk.first_line;
while pos < chunk.len() as u64 {
let nl: u64 = rt::bytes::find_byte(chunk, pos, chunk.len() as u64, NL);
let full_end: u64 = if nl < chunk.len() as u64 {
nl + 1
} else {
chunk.len() as u64
};
if !line_has_span(all, pos, full_end) {
json_line_record(out, &jpath, opts.line_number, ln, blk.start + pos, &chunk[pos as usize..full_end as usize], no_subs, LineKind::Match, &opts.replace, e);
ln += 1;
pos = full_end;
} else {
let mut g_end: u64 = full_end;
let mut scan: u64 = full_end;
while scan < chunk.len() as u64 {
let n2: u64 = rt::bytes::find_byte(chunk, scan, chunk.len() as u64, NL);
let f2: u64 = if n2 < chunk.len() as u64 {
n2 + 1
} else {
chunk.len() as u64
};
if !line_has_span(all, scan, f2) {
break;
}
g_end = f2;
scan = f2;
}
let gsubs: Vec<Submatch> = line_spans(all, pos, g_end);
json_line_record_multi(out, &jpath, opts.line_number, ln, blk.start + pos, &chunk[pos as usize..g_end as usize], &gsubs, LineKind::Match, &opts.replace, e);
ln += count_lines(&chunk[pos as usize..g_end as usize]);
pos = g_end;
}
if full_end == nl && nl == chunk.len() as u64 {
break;
}
}
}

/// Emits one [[MultiBlock]]'s matched lines in human/color/`-o`/`--vimgrep`/`-r` format.
/// Returns whether the block left its final output line unterminated (`-r` only).
pub(crate) fn emit_multi_block_human(out: &mut Bytes, path: &[u8], data: &[u8], blk: &MultiBlock, opts: &Options, fmt: Format, e: &Engine, allow_whole_fallback: bool, open_line: bool) -> bool {
if opts.only_matching {
if open_line {
push_line_term(out, fmt);
}
emit_multi_only_block(out, path, data, blk, opts, fmt, e, allow_whole_fallback);
return false;
}
if opts.vimgrep {
if open_line {
push_line_term(out, fmt);
}
emit_multi_vimgrep_block(out, path, data, blk, opts, fmt, e, allow_whole_fallback);
return false;
}
if let Some(tpl) = &opts.replace {
return emit_multi_replace_block(out, path, data, blk, tpl, opts, fmt, e, open_line);
}
if open_line {
push_line_term(out, fmt);
}
let chunk = &data[blk.start as usize..blk.full_end as usize];
let blk_col: Option<u64> = if !blk.subs.is_empty() {
Some(blk.subs[0].start + 1)
} else {
None
};
let shown: Bytes = shown_prefix_path(path, opts, fmt);
let mut pos: u64 = 0;
let mut ln: u64 = blk.first_line;
while pos < chunk.len() as u64 {
let nl: u64 = rt::bytes::find_byte(chunk, pos, chunk.len() as u64, NL);
let full_end: u64 = if nl < chunk.len() as u64 {
nl + 1
} else {
chunk.len() as u64
};
let te: u64 = crlf_text_end(chunk, pos, nl, fmt.crlf);
let lsubs: Vec<Submatch> = if fmt.color {
clip_subs_to_line(&blk.subs, pos, te)
} else {
Vec::new()
};
emit_multi_physical_line(out, &shown, ln, blk_col, blk.start + pos, &chunk[pos as usize..full_end as usize], &lsubs, LineKind::Match, opts, fmt, e, !blk.subs.is_empty());
if full_end == nl && nl == chunk.len() as u64 {
break;
}
pos = full_end;
ln += 1;
}
false
}

/// Walks backwards `n` physical lines from byte offset `before_off` in `data`, returning `(start_off, count)`.
pub(crate) fn walk_back_lines(data: &[u8], before_off: u64, n: u64) -> (u64, u64) {
if n == 0 || before_off == 0 {
return (before_off, 0);
}
let mut pos: u64 = before_off;
let mut moved: u64 = 0;
while moved < n && pos > 0 {
let prev_end: u64 = if data[(pos - 1) as usize] == NL {
pos - 1
} else {
pos
};
pos = line_begin(data, prev_end);
moved += 1;
}
(pos, moved)
}

/// Emits plain context lines covering byte range `data[lo..hi]` starting at 1-based `first_ln`.
pub(crate) fn emit_multi_context_range(out: &mut Bytes, path: &[u8], data: &[u8], lo: u64, hi: u64, first_ln: u64, opts: &Options, fmt: Format, e: &Engine) {
if lo >= hi {
return;
}
let empty_subs: &[Submatch] = &[];
let jpath: Bytes = if opts.json {
json_path(path, opts)
} else {
Bytes::new()
};
let shown: Bytes = if opts.json {
Bytes::new()
} else {
shown_prefix_path(path, opts, fmt)
};
let mut pos: u64 = lo;
let mut ln: u64 = first_ln;
while pos < hi {
let nl: u64 = rt::bytes::find_byte(data, pos, hi, NL);
let full_end: u64 = if nl < hi {
nl + 1
} else {
hi
};
if opts.json {
json_line_record(out, &jpath, opts.line_number, ln, pos, &data[pos as usize..full_end as usize], empty_subs, LineKind::Context, &None, e);
} else {
emit_multi_physical_line(out, &shown, ln, None, pos, &data[pos as usize..full_end as usize], empty_subs, LineKind::Context, opts, fmt, e, false);
}
if full_end == nl && nl == hi {
break;
}
pos = full_end;
ln += 1;
}
}

/// Count and render paths both re-test the fixed tail one line at a time. If
/// none match, the multiline search reports searching through EOF.
pub(crate) fn scan_multi_after_tail(data: &[u8], lo: u64, hi: u64, opts: &Options, e: &Engine, matched_lines: &mut u64, matches: &mut u64, searched: &mut u64) -> Result<Scan, Errno> {
let tail: Scan = scan_after_tail(data, lo, hi, opts, e, true)?;
let n: u64 = tail.lines.len() as u64;
*matched_lines += n;
*matches += submatch_total_for(&tail, suppress_zero_span_floor(opts));
*searched = if n > 0 {
lo + tail.lines[(n - 1) as usize].full_end
} else {
data.len() as u64
};
Ok(tail)
}

/// After the last budgeted block, each line is a separate haystack. A match here
/// changes its label and counts, but cannot start another context window.
pub(crate) fn emit_multi_after_tail(out: &mut Bytes, path: &[u8], data: &[u8], lo: u64, hi: u64, first_ln: u64, opts: &Options, fmt: Format, e: &Engine, tail: &mut Scan) {
let mut pos: u64 = lo;
let mut ln: u64 = first_ln;
for line in tail.lines.iter_mut() {
let start: u64 = lo + line.start;
let first_line: u64 = first_ln + line.number - 1;
emit_multi_context_range(out, path, data, pos, start, ln, opts, fmt, e);
pos = lo + line.full_end;
ln = first_line + 1;
let blk: MultiBlock = MultiBlock { start, full_end: pos, first_line, line_count: 1, subs: std::mem::take(&mut line.matches) };
if opts.json {
emit_multi_json_block(out, path, data, &blk, opts, e);
} else if emit_multi_block_human(out, path, data, &blk, opts, fmt, e, true, false) {
push_line_term(out, fmt);
}
}
emit_multi_context_range(out, path, data, pos, hi, ln, opts, fmt, e);
}

/// Expands `ms.blocks` into one physical [[LineMatch]] per covered line (with empty submatches)
/// so `-U -v --passthru` marks matched multiline spans as `Context` and uncovered lines as `Match`.
pub(crate) fn build_positive_multiline_lines(data: &[u8], ms: &MultiScan, crlf: bool) -> Scan {
let mut lines: Vec<LineMatch> = Vec::new();
for bi in 0..ms.blocks.len() as u64 {
let blk = &ms.blocks[bi as usize];
let mut pos: u64 = blk.start;
let mut ln: u64 = blk.first_line;
while pos < blk.full_end {
let nl: u64 = rt::bytes::find_byte(data, pos, blk.full_end, NL);
let full_end: u64 = if nl < blk.full_end {
nl + 1
} else {
blk.full_end
};
let te: u64 = crlf_text_end(data, pos, nl, crlf);
lines.push(LineMatch { number: ln, start: pos, text_end: te, full_end, matches: Vec::new() });
if full_end == nl && nl == blk.full_end {
break;
}
pos = full_end;
ln += 1;
}
}
Scan { lines, binary: false }
}

pub(crate) fn build_inverted_multiline_scan(data: &[u8], ms: &MultiScan, limit: Option<u64>, crlf: bool) -> Scan {
let mut lines: Vec<LineMatch> = Vec::new();
if budget_spent(limit) || data.is_empty() {
return Scan { lines, binary: false };
}
let mut bi: u64 = 0;
let mut at: u64 = 0;
let mut ln: u64 = 1;
while at < data.len() as u64 {
while bi < ms.blocks.len() as u64 && ms.blocks[bi as usize].full_end <= at {
bi += 1;
}
if bi < ms.blocks.len() as u64 && at >= ms.blocks[bi as usize].start && at < ms.blocks[bi as usize].full_end {
ln += ms.blocks[bi as usize].line_count;
at = ms.blocks[bi as usize].full_end;
bi += 1;
continue;
}
let nl: u64 = rt::bytes::find_byte(data, at, data.len() as u64, NL);
let full_end: u64 = if nl < data.len() as u64 {
nl + 1
} else {
data.len() as u64
};
let te: u64 = crlf_text_end(data, at, nl, crlf);
lines.push(LineMatch { number: ln, start: at, text_end: te, full_end, matches: Vec::new() });
if reached_limit(lines.len() as u64, limit) || (full_end == nl && nl == data.len() as u64) {
break;
}
at = full_end;
ln += 1;
}
Scan { lines, binary: false }
}

/// Core whole-buffer multiline searcher (`-U` / `--multiline` + `--multiline-dotall`).
pub fn search_multiline_slice(path: &[u8], opts: &Options, e: &Engine, color: bool, data: &[u8], check: BinaryCheck, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
search_multiline_slice_with(path, opts, e, color, data, check, None, sink, ctx, paint, shape)
}

pub(crate) fn search_multiline_slice_with(path: &[u8], opts: &Options, e: &Engine, color: bool, data: &[u8], check: BinaryCheck, bin_off: Option<u64>, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
if !opts.text && matches!(check, BinaryCheck::Needed) {
let head_lim: u64 = if (data.len() as u64) < READ_BLOCK {
data.len() as u64
} else {
READ_BLOCK
};
if find_nul_range(data, 0, head_lim) < head_lim {
return Ok(skipped_binary_hit(opts));
}
}
let track_stats: bool = opts.json || opts.stats;
let start_ns: u64 = if track_stats {
now_ns()
} else {
0
};
let limit: Option<u64> = file_limit(opts);
if !opts.invert && !opts.json && (matches!(shape, Shape::Quiet) || is_count_mode(opts) || matches!(opts.mode, Mode::List) || matches!(opts.mode, Mode::FilesWithoutMatch)) {
let sum: MultiSummary = scan_multiline_summary(data, opts, e, shape, limit, track_stats).map_err(rt::OneOf2::A)?;
let mut matched_lines: u64 = sum.total_lines;
let mut matches: u64 = sum.total_matches;
let mut searched: u64 = if sum.budget_hit && sum.blocks > 0 {
sum.last_full_end
} else {
data.len() as u64
};
if is_count_mode(opts) && !opts.passthru && opts.after > 0 && sum.blocks > 0 && reached_limit(sum.hits, limit) && sum.last_full_end < data.len() as u64 {
let end: u64 = skip_n_lines(data, sum.last_full_end, opts.after);
let _ = scan_multi_after_tail(data, sum.last_full_end, end, opts, e, &mut matched_lines, &mut matches, &mut searched).map_err(rt::OneOf2::A)?;
}
let elapsed_ns: u64 = if track_stats {
elapsed_since(start_ns)
} else {
0
};
if matches!(shape, Shape::Quiet) {
let m_q: bool = if matches!(opts.mode, Mode::FilesWithoutMatch) {
sum.blocks == 0 && !budget_spent(opts.limit)
} else {
sum.blocks > 0
};
return Ok(FileHit { matched: m_q, matched_lines, matches, searched, bytes_printed: 0, elapsed_ns });
}
let count_lines_for_c: u64 = if matches!(opts.mode, Mode::Count) {
matches
} else {
matched_lines
};
let matched: bool = emit_summary_mode(sink, path, opts, shape, count_lines_for_c, matches, color);
return Ok(FileHit { matched, matched_lines, matches, searched, bytes_printed: 0, elapsed_ns });
}
let fmt: Format = fmt_for(opts, color);
if is_plain_multiline_human(opts, fmt, shape) {
return Ok(scan_multiline_plain_human(data, opts, e, limit, sink).map_err(rt::OneOf2::A)?);
}
let raw_spans: Vec<MSpan> = collect_multiline_spans(data, opts, e).map_err(rt::OneOf2::A)?;
let ms: MultiScan = build_multi_scan(data, &raw_spans, limit, !opts.invert);
if opts.invert {
let inv: Scan = build_inverted_multiline_scan(data, &ms, limit, opts.crlf);
let mut lines: u64 = inv.lines.len() as u64;
let mut matched: bool = lines > 0;
let searched: u64 = match bin_off {
Some(at) => if opts.json && at < data.len() as u64 {
at
} else {
data.len() as u64
},
None => data.len() as u64,
};
let mut bp: u64 = 0;
let mut elapsed_ns: u64 = 0;
if !matches!(shape, Shape::Quiet) {
if is_count_mode(opts) || matches!(opts.mode, Mode::List) || matches!(opts.mode, Mode::FilesWithoutMatch) {
let m_res: bool = emit_summary_mode(sink, path, opts, shape, lines, lines, color);
if track_stats {
elapsed_ns = elapsed_since(start_ns);
}
return Ok(FileHit { matched: m_res, matched_lines: lines, matches: lines, searched, bytes_printed: 0, elapsed_ns });
}
let b0: u64 = if track_stats {
sink.len() as u64
} else {
0
};
if opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json) {
// `-U -v --passthru`: `render_passthru_block` takes the pattern's own positive
// lines (empty submatches, matching `rg -U -v --passthru`), renders them as
// `Context` (`-`), and renders every uncovered line as `Match` (`:`).
// True multiline search in `rg` keeps rendering every uncovered line as `Match`
// under `-m > 0` (only suppressing output when `-m 0` via `stop_at == 0`).
let pos_lines: Scan = build_positive_multiline_lines(data, &ms, opts.crlf);
let stop_at: u64 = if budget_spent(opts.limit) {
0
} else {
data.len() as u64
};
let mut pst: PassthruState = PassthruState { started: false, printed_any: ctx.printed_any, remaining: None, matched_lines: 0 };
render_passthru_block(sink, path, data, &pos_lines, 1, 0, opts, e, fmt, stop_at, &mut pst);
ctx.printed_any = pst.printed_any;
lines = pst.matched_lines;
matched = lines > 0;
if track_stats {
bp = stats_visible_len(&sink[b0 as usize..sink.len()], color && !opts.json);
elapsed_ns = elapsed_since(start_ns);
if opts.json && pst.started {
let jpath_2: Bytes = json_path(path, opts);
json_end_stats(sink, &jpath_2, searched, lines, 0, bin_off, bp, elapsed_ns, true);
}
}
} else if matches!(shape, Shape::Context) {
let win_end: u64 = window_end(&inv, limit, opts.after);
if lines > 0 {
feed_lines(ctx, sink, paint, e, data, &inv, 1, 0, win_end).map_err(rt::OneOf2::B)?;
}
Ctx::finish_with(ctx, sink, paint, e).map_err(rt::OneOf2::B)?;
if track_stats {
bp = stats_visible_len(&sink[b0 as usize..sink.len()], color && !opts.json);
elapsed_ns = elapsed_since(start_ns);
if opts.json && ctx.started {
let jpath_3: Bytes = json_path(path, opts);
json_end_stats(sink, &jpath_3, searched, ctx.matched_lines, ctx.matches, bin_off, bp, elapsed_ns, true);
}
}
} else if opts.json {
if lines > 0 {
let jpath_4: Bytes = json_path(path, opts);
json_begin(sink, &jpath_4);
let jpath_5: Bytes = json_path(path, opts);
render_json_matches(sink, &jpath_5, opts.line_number, data, &inv, 1, 0, &None, e);
bp = sink.len() as u64 - b0;
elapsed_ns = elapsed_since(start_ns);
let jpath_6: Bytes = json_path(path, opts);
json_end_stats(sink, &jpath_6, searched, lines, 0, bin_off, bp, elapsed_ns, true);
} else {
elapsed_ns = elapsed_since(start_ns);
}
} else if lines > 0 {
if use_heading(opts) {
push_heading_display(sink, path, opts.path_separator, fmt, opts.with_filename, heading_gap(ctx.printed_any));
ctx.printed_any = true;
}
render_scan_block(sink, path, data, &inv, 1, 0, opts, e, color);
if track_stats {
bp = stats_visible_len(&sink[b0 as usize..sink.len()], color);
elapsed_ns = elapsed_since(start_ns);
}
}
} else if matches!(opts.mode, Mode::FilesWithoutMatch) {
if track_stats {
elapsed_ns = elapsed_since(start_ns);
}
return Ok(FileHit { matched: lines == 0 && !budget_spent(opts.limit), matched_lines: lines, matches: 0, searched, bytes_printed: 0, elapsed_ns });
} else if track_stats {
elapsed_ns = elapsed_since(start_ns);
}
return Ok(FileHit { matched, matched_lines: lines, matches: 0, searched, bytes_printed: bp, elapsed_ns });
}
let mut matched_lines: u64 = ms.total_lines;
let mut matches: u64 = ms.total_matches;
let raw_searched: u64 = if ms.budget_hit && !ms.blocks.is_empty() {
ms.blocks[ms.blocks.len() - 1].full_end
} else {
data.len() as u64
};
let mut searched: u64 = match bin_off {
Some(at) => if opts.json && at < raw_searched {
at
} else {
raw_searched
},
None => raw_searched,
};
if matches!(shape, Shape::Quiet) {
let m_q: bool = if matches!(opts.mode, Mode::FilesWithoutMatch) {
ms.blocks.is_empty() && !budget_spent(opts.limit)
} else {
!ms.blocks.is_empty()
};
let elapsed_ns: u64 = if track_stats {
elapsed_since(start_ns)
} else {
0
};
return Ok(FileHit { matched: m_q, matched_lines, matches, searched, bytes_printed: 0, elapsed_ns });
}
if !opts.json && (is_count_mode(opts) || matches!(opts.mode, Mode::List) || matches!(opts.mode, Mode::FilesWithoutMatch)) {
let count_lines_for_c: u64 = if matches!(opts.mode, Mode::Count) {
matches
} else {
matched_lines
};
let matched: bool = emit_summary_mode(sink, path, opts, shape, count_lines_for_c, matches, color);
let elapsed_ns: u64 = if track_stats {
elapsed_since(start_ns)
} else {
0
};
return Ok(FileHit { matched, matched_lines, matches, searched, bytes_printed: 0, elapsed_ns });
}
let b0: u64 = if track_stats {
sink.len() as u64
} else {
0
};
if opts.passthru && (matches!(opts.mode, Mode::Lines) || opts.json) {
let mut started: bool = false;
let mut pos: u64 = 0;
let mut ln: u64 = 1;
let mut open_line: bool = false;
for bi in 0..ms.blocks.len() as u64 {
let blk = &ms.blocks[bi as usize];
if pos < blk.start {
if !started {
if opts.json {
let jpath_7: Bytes = json_path(path, opts);
json_begin(sink, &jpath_7);
} else if use_heading(opts) {
push_heading_display(sink, path, opts.path_separator, fmt, opts.with_filename, heading_gap(ctx.printed_any));
ctx.printed_any = true;
}
started = true;
}
if open_line {
push_line_term(sink, fmt);
open_line = false;
}
emit_multi_context_range(sink, path, data, pos, blk.start, ln, opts, fmt, e);
}
if !started {
if opts.json {
let jpath_8: Bytes = json_path(path, opts);
json_begin(sink, &jpath_8);
} else if use_heading(opts) {
push_heading_display(sink, path, opts.path_separator, fmt, opts.with_filename, heading_gap(ctx.printed_any));
ctx.printed_any = true;
}
started = true;
}
if opts.json {
emit_multi_json_block(sink, path, data, blk, opts, e);
} else {
open_line = emit_multi_block_human(sink, path, data, blk, opts, fmt, e, ms.total_matches == 0, open_line);
}
pos = blk.full_end;
ln = blk.first_line + blk.line_count;
}
if pos < data.len() as u64 {
if !started {
if opts.json {
let jpath_9: Bytes = json_path(path, opts);
json_begin(sink, &jpath_9);
} else if use_heading(opts) {
push_heading_display(sink, path, opts.path_separator, fmt, opts.with_filename, heading_gap(ctx.printed_any));
ctx.printed_any = true;
}
started = true;
}
if open_line {
push_line_term(sink, fmt);
open_line = false;
}
emit_multi_context_range(sink, path, data, pos, data.len() as u64, ln, opts, fmt, e);
}
if open_line {
push_line_term(sink, fmt);
}
let bp: u64 = if track_stats {
stats_visible_len(&sink[b0 as usize..sink.len()], color && !opts.json)
} else {
0
};
let elapsed_ns: u64 = if track_stats {
elapsed_since(start_ns)
} else {
0
};
if opts.json && started {
let jpath_10: Bytes = json_path(path, opts);
json_end_stats(sink, &jpath_10, searched, matched_lines, matches, bin_off, bp, elapsed_ns, true);
}
return Ok(FileHit { matched: !ms.blocks.is_empty(), matched_lines, matches, searched, bytes_printed: bp, elapsed_ns });
}
if ms.blocks.is_empty() {
let elapsed_ns: u64 = if track_stats {
elapsed_since(start_ns)
} else {
0
};
return Ok(FileHit { matched: false, matched_lines: 0, matches: 0, searched, bytes_printed: 0, elapsed_ns });
}
let has_ctx: bool = matches!(shape, Shape::Context) && (opts.before > 0 || opts.after > 0);
if opts.json {
let jpath_11: Bytes = json_path(path, opts);
json_begin(sink, &jpath_11);
} else if use_heading(opts) {
push_heading_display(sink, path, opts.path_separator, fmt, opts.with_filename, heading_gap(ctx.printed_any));
ctx.printed_any = true;
} else if has_ctx && ctx.printed_any {
push_group_sep(sink, opts, fmt);
}
let mut emitted_end: u64 = 0;
let mut emitted_ln: u64 = 1;
let mut emitted_any_in_file: bool = false;
let mut open_line: bool = false;
for bi in 0..ms.blocks.len() as u64 {
let blk = &ms.blocks[bi as usize];
if has_ctx && opts.before > 0 && blk.start > emitted_end {
let (b_start, b_cnt) = walk_back_lines(data, blk.start, opts.before);
let actual_start: u64 = if b_start < emitted_end {
emitted_end
} else {
b_start
};
let actual_ln: u64 = if b_start < emitted_end {
emitted_ln
} else {
blk.first_line - b_cnt
};
if !opts.json && emitted_any_in_file && actual_start > emitted_end {
if open_line {
push_line_term(sink, fmt);
open_line = false;
}
push_group_sep(sink, opts, fmt);
}
if actual_start < blk.start {
if open_line {
push_line_term(sink, fmt);
open_line = false;
}
emit_multi_context_range(sink, path, data, actual_start, blk.start, actual_ln, opts, fmt, e);
emitted_end = blk.start;
emitted_ln = blk.first_line;
emitted_any_in_file = true;
}
} else if !opts.json && has_ctx && emitted_any_in_file && blk.start > emitted_end {
if open_line {
push_line_term(sink, fmt);
open_line = false;
}
push_group_sep(sink, opts, fmt);
}
if opts.json {
emit_multi_json_block(sink, path, data, blk, opts, e);
} else {
if open_line && blk.start > emitted_end {
push_line_term(sink, fmt);
open_line = false;
}
open_line = emit_multi_block_human(sink, path, data, blk, opts, fmt, e, ms.total_matches == 0, open_line);
}
emitted_end = blk.full_end;
emitted_ln = blk.first_line + blk.line_count;
emitted_any_in_file = true;
if has_ctx && opts.after > 0 && emitted_end < data.len() as u64 {
let next_blk_start: u64 = if bi + 1 < ms.blocks.len() as u64 {
ms.blocks[(bi + 1) as usize].start
} else {
data.len() as u64
};
let after_stop: u64 = skip_n_lines(data, emitted_end, opts.after);
let lim_end: u64 = if after_stop < next_blk_start {
after_stop
} else {
next_blk_start
};
if lim_end > emitted_end {
if open_line {
push_line_term(sink, fmt);
open_line = false;
}
if bi + 1 == ms.blocks.len() as u64 && (ms.budget_hit || reached_limit(ms.total_matches, limit)) {
let mut tail: Scan = scan_multi_after_tail(data, emitted_end, lim_end, opts, e, &mut matched_lines, &mut matches, &mut searched).map_err(rt::OneOf2::A)?;
if let Some(at) = bin_off && opts.json && at < searched {
searched = at;
}
emit_multi_after_tail(sink, path, data, emitted_end, lim_end, emitted_ln, opts, fmt, e, &mut tail);
} else {
emit_multi_context_range(sink, path, data, emitted_end, lim_end, emitted_ln, opts, fmt, e);
}
emitted_ln += count_lines(&data[emitted_end as usize..lim_end as usize]);
emitted_end = lim_end;
}
}
}
if open_line {
push_line_term(sink, fmt);
}
if !opts.json && has_ctx && emitted_any_in_file {
ctx.printed_any = true;
}
let bp: u64 = if track_stats {
stats_visible_len(&sink[b0 as usize..sink.len()], color && !opts.json)
} else {
0
};
let elapsed_ns: u64 = if track_stats {
elapsed_since(start_ns)
} else {
0
};
if opts.json {
let jpath_12: Bytes = json_path(path, opts);
json_end_stats(sink, &jpath_12, searched, matched_lines, matches, bin_off, bp, elapsed_ns, true);
}
Ok(FileHit { matched: true, matched_lines, matches, searched, bytes_printed: bp, elapsed_ns })
}

pub(crate) fn open_read_map_fd(fd: Fd, len: u64) -> Result<ReadMap, Errno> {
rt::os::mmap_ro_fd(fd, len)
}

pub(crate) fn try_map_multiline_fd(fd: Fd, len: u64) -> Option<ReadMap> {
open_read_map_fd(fd, len).ok()
}

/// Reads the remainder of `fd` into `carry` (or maps regular BOM/NUL-free files zero-copy),
/// applies binary detection matching `rg`, and runs [[search_multiline_slice]].
pub fn search_multiline_fd(path: &[u8], opts: &Options, e: &Engine, init_tc: Transcoder, fd: Fd, origin: PathOrigin, carry: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
let known: u64 = rt::os::regular_file_size(fd);
if matches!(init_tc.bom, BomKind::None) && !init_tc.needs_decode() && carry.len() as u64 >= READ_BLOCK && known > carry.len() as u64 {
let head_ok: bool = opts.text || find_nul_range(carry, 0, READ_BLOCK) == READ_BLOCK;
if head_ok {
let map_opt: Option<ReadMap> = try_map_multiline_fd(fd, known);
match map_opt {
Some(map) => {
let end_22__: rt::Flow<_, _, std::convert::Infallible, std::convert::Infallible> = 'defer_22: {
rt::Flow::Value({
let mapped = rt::ReadMap::view_of(&map);
if mapped.len() as u64 == known {
carry.clear();
let stop: Option<(u64, u64)> = match multiline_nul_stop(mapped, opts, e, origin, shape) { Ok(v) => v, Err(e) => break 'defer_22 rt::Flow::Return(Err(rt::OneOf2::A(e))) };
let hit: FileHit = match search_multiline_until(path, opts, e, paint.fmt.color, mapped, stop, sink, ctx, paint, shape) { Ok(v) => v, Err(e) => break 'defer_22 rt::Flow::Return(Err(e)) };
if should_flush(sink_mode, sink.len() as u64) {
match flush(sink) { Ok(v) => v, Err(e) => break 'defer_22 rt::Flow::Return(Err(rt::OneOf2::A(e))) };
}
break 'defer_22 rt::Flow::Return(Ok(hit));
}
})
};
{
let _ = rt::ReadMap::close(map);

}
match end_22__ {
rt::Flow::Value(()) => {},
rt::Flow::Return(v) => return v,
}
},
None => {},
}
}
}
let mut tc: Transcoder = init_tc;
let mut raw: Bytes = if tc.needs_decode() {
Bytes::with_capacity(READ_BLOCK as usize)
} else {
Bytes::new()
};
if matches!(tc.bom, BomKind::None) && carry.is_empty() {
if (raw.capacity() as u64) < READ_BLOCK {
bytes_reserve(&mut raw, READ_BLOCK);
}
let first: u64 = read_append(fd, &mut raw, READ_BLOCK, READ_BLOCK).map_err(rt::OneOf2::A)?;
if first > 0 {
let (sniffed, bskip) = Transcoder::sniff(opts.encoding, &raw);
tc = sniffed;
let rv = &raw[..];
if !tc.needs_decode() && bskip == 0 && known > rv.len() as u64 {
let more = known - rv.len() as u64;
bytes_reserve(&mut raw, more);
*carry = raw;
raw = Bytes::new();
} else if rv.len() as u64 > bskip {
if !tc.needs_decode() && known > bskip {
bytes_reserve(carry, known - bskip);
}
tc.decode_chunk(&rv[bskip as usize..rv.len()], false, carry);
}
}
} else if !tc.needs_decode() && known > carry.len() as u64 {
{ let spare__ = known - carry.len() as u64; bytes_reserve(carry, spare__) };
}
let read_step: u64 = if !tc.needs_decode() {
CHUNK
} else {
READ_BLOCK
};
while !tc.read_decoded(fd, read_step, &mut raw, carry).map_err(rt::OneOf2::A)? {}
if !opts.text {
let head_lim: u64 = if (carry.len() as u64) < READ_BLOCK {
carry.len() as u64
} else {
READ_BLOCK
};
let nul: u64 = find_nul_range(carry, 0, head_lim);
if nul < head_lim {
if !treat_as_binary(opts, origin) {
carry.clear();
return Ok(skipped_binary_hit(opts));
}
let hit: FileHit = run_multiline_binary_buf(path, opts, e, paint.fmt.color, shape, nul, carry, sink, ctx)?;
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
return Ok(hit);
}
}
let stop: Option<(u64, u64)> = multiline_nul_stop(carry, opts, e, origin, shape).map_err(rt::OneOf2::A)?;
let hit: FileHit = search_multiline_until(path, opts, e, paint.fmt.color, carry, stop, sink, ctx, paint, shape)?;
if should_flush(sink_mode, sink.len() as u64) {
flush(sink).map_err(rt::OneOf2::A)?;
}
Ok(hit)
}

/// Where ripgrep ends a named file's multiline output when a NUL lies past its first 64 KiB: the
/// first matched block (whole lines) that holds one is never printed, and the notice ends the
/// output instead. Mapped or read, ripgrep's multiline search NUL-checks each block it prints.
/// Returns that block's first byte and its NUL, or `.None` when no printed block holds one or
/// the search is one bgrep keeps on its plain path (context, `--json`, `--passthru`, `-v`, `-m`).
pub(crate) fn multiline_nul_stop(data: &[u8], opts: &Options, e: &Engine, origin: PathOrigin, shape: Shape) -> Result<Option<(u64, u64)>, Errno> {
if opts.text || !matches!(origin, PathOrigin::Explicit) || !matches!(opts.mode, Mode::Lines) || opts.quiet || opts.json || opts.passthru || opts.invert || !matches!(shape, Shape::Plain) || matches!(opts.limit, Some(_)) || (data.len() as u64) <= READ_BLOCK || find_nul_range(data, READ_BLOCK, data.len() as u64) == data.len() as u64 {
return Ok(None);
}
let spans: Vec<MSpan> = collect_multiline_spans(data, opts, e)?;
for k in 0..spans.len() as u64 {
let lo: u64 = line_begin(data, spans[k as usize].start);
let at: u64 = find_nul_range(data, lo, spans[k as usize].block_end);
if at < spans[k as usize].block_end {
return Ok(Some((lo, at)));
}
}
Ok(None)
}

/// [[search_multiline_slice]] over `data`, ended by the notice at `stop` ([[multiline_nul_stop]]):
/// the stopping block counts as one matched line, searched up to its NUL.
pub(crate) fn search_multiline_until(path: &[u8], opts: &Options, e: &Engine, color: bool, data: &[u8], stop: Option<(u64, u64)>, sink: &mut Bytes, ctx: &mut Ctx, paint: &Paint, shape: Shape) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
match stop {
None => search_multiline_slice(path, opts, e, color, data, BinaryCheck::Checked, sink, ctx, paint, shape),
Some(cut_at) => {
let (cut, at): (u64, u64) = cut_at;
let pre: FileHit = search_multiline_slice(path, opts, e, color, &data[..cut as usize], BinaryCheck::Checked, sink, ctx, paint, shape)?;
let note: FileHit = emit_explicit_binary_hit(path, opts, color, shape, at, at, sink);
Ok(FileHit { matched: true, matched_lines: pre.matched_lines + 1, matches: pre.matches + 1, searched: at, bytes_printed: pre.bytes_printed + note.bytes_printed, elapsed_ns: pre.elapsed_ns })
},
}
}

/// Runs multiline search on an already-buffered explicit/`--binary` file whose first NUL is at `at`.
pub(crate) fn run_multiline_binary_buf(path: &[u8], opts: &Options, e: &Engine, color: bool, shape: Shape, at: u64, buf: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
if binary_scans_full(opts) {
let paint: Paint = make_paint(path, opts, color, shape);
return search_multiline_slice_with(path, opts, e, color, buf, BinaryCheck::Checked, Some(at), sink, ctx, &paint, shape);
}
let matched: bool = if opts.invert {
let spans: Vec<MSpan> = collect_multiline_spans(buf, opts, e).map_err(rt::OneOf2::A)?;
let ms: MultiScan = build_multi_scan(buf, &spans, None, false);
!build_inverted_multiline_scan(buf, &ms, Some(1), opts.crlf).lines.is_empty()
} else {
scan_multiline_summary(buf, opts, e, Shape::Quiet, Some(1), false).map_err(rt::OneOf2::A)?.blocks > 0
};
let searched: u64 = buf.len() as u64;
buf.clear();
if matched {
Ok(emit_explicit_binary_hit(path, opts, color, shape, at, searched, sink))
} else {
Ok(emit_explicit_binary_miss(path, opts, color, shape, searched, sink))
}
}

/// Multiline handler for `search_binary_fd` (explicit or `--binary` files with an early NUL).
pub fn search_multiline_binary_fd(path: &[u8], opts: &Options, e: &Engine, color: bool, shape: Shape, at: u64, fd: Fd, scratch: &mut Bytes, sink: &mut Bytes, ctx: &mut Ctx, sink_mode: SinkMode) -> Result<FileHit, rt::OneOf2<Errno, NotFound>> {
scratch.clear();
match fd.lseek(0, rt::os::SEEK_SET) {
Ok(_) => {},
Err(err) => if err.code != libc::ESPIPE {
return Err(rt::OneOf2::A(err));
},
}
let paint: Paint = make_paint(path, opts, color, shape);
search_multiline_fd(path, opts, e, Transcoder::passthrough(), fd, PathOrigin::Explicit, scratch, sink, ctx, &paint, shape, sink_mode)
}
