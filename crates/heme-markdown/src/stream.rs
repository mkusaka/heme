//! `pkg/md/stream.blood`.
use crate::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Output {
Html(Options),
Ansi(u64),
Events,
}

/// One drained batch of completed top-level block events delivered by `EventStream`.
///
/// `Span` values on `events` index `text`; `TableColumn.cell` spans index the enclosing table's
/// `text` slice (`table.text.slice(batch.text)`). `sources` is parallel to `events`
/// (`sources.len == events.len`) and gives each event's half-open byte range in the original input
/// stream (including opening/closing block markers, without a trailing line terminator; closing
/// events carry a zero-length span at the closing boundary, and a coalesced `Quote` spans through
/// its outermost close). Call `Batch.source_span` to map any normalized `Span` inside `text` back
/// to the original input stream. `Batch` is not `@derive(Copy)` (80 bytes, above the 64-byte
/// `large_copy_struct` limit) and holds a private backing field, so callers borrow it inside the
/// callback and cannot copy or construct it directly. All slices are valid only during the callback.
#[derive(Clone, Debug)]
pub struct Batch<'a> {
pub events: &'a [Block],
pub text: &'a [u8],
pub columns: &'a [TableColumn],
pub sources: &'a [Span],
pub(crate) runs: &'a [SourceRun],
}

impl Batch<'_> {
/// Map a normalized half-open `Span` indexing `batch.text` back to its covering half-open byte
/// range in the original input stream (accounting for prior drained batches, stripped UTF-8 BOM,
/// container prefixes, indentation, partial tab expansions, and normalized line endings).
///
/// When `span` includes a line's trailing `\n` in `batch.text`, the returned span covers that
/// line's original terminator (`\n`, `\r\n`, or `\r`, or zero bytes at an unterminated EOF).
/// Endpoints past `batch.text.len` are clamped, and inverted spans (`start > end`) collapse to an
/// empty span at the clamped `start`, so the result is always monotonic and within the input.
/// An empty `Span` (such as a text-less heading `#` or empty fence info) maps to a zero-length
/// span at the adjacent run boundary (or `batch.sources[0].start`, falling back to `0..0`, when
/// `batch.text` is empty), so callers should inspect `Batch.sources[i]` for text-less events.
pub fn source_span(&self, span: Span) -> Span {
let fallback: u64 = if !self.sources.is_empty() {
self.sources[0].start
} else {
0
};
runs_map_span(self.runs, span, fallback)
}
}

/// A pipe cannot rewind. Once a block can depend on a later definition,
/// its events and following events must wait for EOF. A seekable source
/// can instead index, rewind and emit one top-level block at a time.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Pass {
Streaming,
Deferred,
Index,
Indexed,
}

#[derive(Clone, Debug)]
pub(crate) struct Document {
pub(crate) output: Output,
pub(crate) pass: Pass,
pub(crate) blocks: Blocks,
pub(crate) scratch: HtmScratch,
pub(crate) first: bool,
pub(crate) pending: heme_ansi::Pending,
}

#[derive(Clone, Debug)]
pub struct Renderer {
pub(crate) doc: Document,
pub(crate) partial: Bytes,
pub(crate) after_cr: bool,
pub(crate) pending_cr: bool,
pub(crate) src_pos: u64,
pub(crate) partial_start: u64,
}

pub(crate) fn renderer(output: Output, flavor: Flavor) -> Renderer {
let mut scratch = htm_scratch_new();
scratch.blk.inl.flavor = flavor;
let doc = Document { output, pass: Pass::Streaming, blocks: blocks_new(flavor, matches!(output, Output::Events)), scratch, first: true, pending: heme_ansi::Pending::None };
Renderer { doc, partial: Bytes::new(), after_cr: false, pending_cr: false, src_pos: 0, partial_start: 0 }
}

impl Renderer {
pub fn html(opts: Options) -> Renderer {
renderer(Output::Html(opts), opts.flavor)
}
}

impl Renderer {
pub fn ansi(width: u64, flavor: Flavor) -> Renderer {
renderer(Output::Ansi(if width == 0 {
80
} else {
width
}), flavor)
}
}

/// A simple inline link wins over a later definition. Prove that the
/// label has no competing syntax and use the parser's own inline target
/// rule (destination and optional title). If the opener was itself literal
/// (e.g. escaped), a bracket inside the target could still start a
/// reference: don't skip over it.
pub(crate) fn may_need_definition(s: &[u8]) -> bool {
let mut i: u64 = 0;
while i < s.len() as u64 {
let open = rt::bytes::find_byte(s, i, s.len() as u64, b'[');
if open == s.len() as u64 {
break;
}
let close = inl_special_at_b(s, open + 1, s.len() as u64);
if close == s.len() as u64 {
break;
}
if s[close as usize] != b']' || close + 1 == s.len() as u64 || s[(close + 1) as usize] != b'(' {
return rt::bytes::find_byte(s, close, s.len() as u64, b']') < s.len() as u64;
}
let Some(found) = inline_target_spans(s, close + 1) else {
return true;
};
let (_, _, end) = found;
if rt::bytes::find_byte(s, close + 2, end, b'[') < end {
return true;
}
i = end + 1;
}
false
}

pub(crate) fn maybe_reference(events: &[Block], s: &[u8]) -> bool {
if rt::bytes::find_byte(s, 0, s.len() as u64, b'[') == s.len() as u64 {
return false;
}
for &event in events.iter() {
match event {
Block::Para { text, .. } | Block::Heading { text, .. } => {
if may_need_definition(&s[text.start as usize..text.end as usize]) {
return true;
}
},
Block::Table { text, .. } => {
// A cell can end before the closing parenthesis.
let open = rt::bytes::find_byte(s, text.start, text.end, b'[');
if open < text.end && rt::bytes::find_byte(s, open + 1, text.end, b']') < text.end {
return true;
}
},
_ => {},
}
}
false
}

#[inline(always)]
pub(crate) fn clear_blocks(b: &mut Blocks) {
b.events.clear();
b.columns.clear();
b.text.clear();
if b.track_offsets {
b.sources.clear();
b.runs.clear();
b.open_events.clear();
b.last_content_end = 0;
}
}

pub(crate) fn drain_blocks(d: &mut Document, o: &mut Vec<u8>, on_batch: impl FnOnce(&Batch<'_>, &mut Inlines)) {
if matches!(d.pass, Pass::Deferred) {
return;
}
let s = &d.blocks.text[..];
let events = &d.blocks.events[..];
if matches!(d.pass, Pass::Streaming) && maybe_reference(events, s) {
d.pass = Pass::Deferred;
return;
}
if !matches!(d.pass, Pass::Index) && !events.is_empty() {
let columns = &d.blocks.columns[..];
match d.output {
Output::Html(opts) => htm_blocks(o, events, s, columns, opts, &mut d.scratch),
Output::Ansi(width) => ans_blocks(o, events, s, columns, width, &mut d.first, &mut d.scratch.blk),
Output::Events => on_batch(&Batch { events, text: s, columns, sources: &d.blocks.sources, runs: &d.blocks.runs }, &mut d.scratch.blk),
}
}
clear_blocks(&mut d.blocks);
}

/// Bytes that cannot start an indent, container, block opener, setext underline, or table delimiter.
pub(crate) const PLAIN_LINE_START: [u8; 256] = [1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 1, 0, 1, 1, 1, 1, 1, 1, 0, 0, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1];

pub(crate) fn feed_ansi_line(d: &mut Document, s: &[u8], o: &mut Vec<u8>) {
// Strip before Markdown can split a control string at markup, a link
// delimiter or a table boundary. HTML and event streams see the original source.
if !matches!(d.pending, heme_ansi::Pending::None) || heme_ansi::find_control(s, 0, s.len() as u64) < s.len() as u64 {
let mut clean = Bytes::with_capacity(s.len());
heme_ansi::strip_into(s, &mut d.pending, heme_ansi::Strip::KeepPairs, &mut clean);
parse_line(d, &clean, o, |_, _| {});
} else {
parse_line(d, s, o, |_, _| {});
}
}

#[inline(always)]
pub(crate) fn feed_line(d: &mut Document, s: &[u8], o: &mut Vec<u8>, mut on_batch: impl FnMut(&Batch<'_>, &mut Inlines)) {
if matches!(d.output, Output::Ansi(..)) {
feed_ansi_line(d, s, o);
} else {
parse_line(d, s, o, &mut on_batch);
}
}

pub(crate) fn parse_line_slow(d: &mut Document, s: &[u8], o: &mut Vec<u8>, mut on_batch: impl FnMut(&Batch<'_>, &mut Inlines)) {
if let Some(root) = scan_line(&mut d.blocks, s, &mut d.scratch.blk) {
drain_blocks(d, o, &mut on_batch);
let mut frontier = root.ruled_out;
begin_blocks(&mut d.blocks, s, Column { at: 0, col: 0, spare: 0 }, root.first, root.open, false, &mut frontier);
}
if d.blocks.path.is_empty() && matches!(d.blocks.leaf, Leaf::Idle) {
drain_blocks(d, o, &mut on_batch);
}
}

pub(crate) fn parse_line(d: &mut Document, s: &[u8], o: &mut Vec<u8>, mut on_batch: impl FnMut(&Batch<'_>, &mut Inlines)) {
if d.blocks.path.is_empty() {
match d.blocks.leaf {
Leaf::Idle => {
if !d.blocks.first_line && (d.blocks.events.is_empty() || matches!(d.pass, Pass::Deferred)) {
if s.is_empty() {
d.blocks.separated = false;
return;
}
let b0: u8 = s[0];
if PLAIN_LINE_START[b0 as u64 as usize] != 0 {
let st = d.blocks.text.len() as u64;
d.blocks.start = st;
append_full_line(&mut d.blocks, s);
if d.blocks.track_offsets {
d.blocks.last_content_end = d.blocks.line_end;
}
d.blocks.leaf = Leaf::Para(st);
d.blocks.separated = false;
return;
}
if !d.blocks.track_offsets && (b0 == 96 || b0 == b'~') && let Some(f) = fence_open_b(s, 0) {
let info = store_text_at(&mut d.blocks, &s[f.info.start as usize..f.info.end as usize], f.info.start);
d.blocks.start = d.blocks.text.len() as u64;
d.blocks.leaf = Leaf::Fence { ch: f.ch, count: f.run, indent: 0, info };
d.blocks.separated = false;
return;
}
if matches!(d.pass, Pass::Deferred) && !d.blocks.track_offsets && b0 == b'#' && let Some(h) = atx_open_b(s, 0) {
let text = store_text_at(&mut d.blocks, &s[h.st as usize..h.en as usize], h.st);
d.blocks.events.push(Block::Heading { level: h.level, text });
d.blocks.separated = false;
return;
}
}
},
Leaf::Para(..) => {
if !s.is_empty() && PLAIN_LINE_START[s[0] as u64 as usize] != 0 {
let last = d.blocks.text.len() as u64;
append_full_line(&mut d.blocks, s);
if d.blocks.track_offsets {
d.blocks.last_content_end = d.blocks.line_end;
}
d.blocks.leaf = Leaf::Para(last);
return;
}
if s.is_empty() && !d.blocks.track_offsets && matches!(d.pass, Pass::Deferred) {
let _ = { let end = d.blocks.text.len() as u64; finish_para(&mut d.blocks, end, 0, &mut d.scratch.blk.inl.refs) };
d.blocks.separated = false;
return;
}
},
// A top-level fence with no leading margin passes non-closing lines through
// (skipped on the definition pass) and closes inline when offsets are untracked.
Leaf::Fence { ch, count, indent: 0, info } => {
let mut k: u64 = 0;
while k < 3 && k < s.len() as u64 && s[k as usize] == b' ' {
k += 1;
}
if k >= s.len() as u64 || s[k as usize] != ch {
if !matches!(d.pass, Pass::Index) {
append_full_line(&mut d.blocks, s);
if d.blocks.track_offsets {
d.blocks.leaf_src_end = d.blocks.line_end;
d.blocks.last_content_end = d.blocks.line_end;
}
}
return;
}
if !d.blocks.track_offsets {
let n = run_len_b(s, k, s.len() as u64, ch);
if n >= count && blank_between_b(s, k + n, s.len() as u64) {
d.blocks.events.push(Block::Code { info, text: Span { start: d.blocks.start, end: d.blocks.text.len() as u64 } });
d.blocks.leaf = Leaf::Idle;
if !matches!(d.pass, Pass::Deferred) {
drain_blocks(d, o, &mut on_batch);
}
return;
}
}
},
// A leading pipe continues a top-level table in either table dialect.
// No body cell can define a reference, so the index doesn't need it.
Leaf::Table(..) => {
if !s.is_empty() && s[0] == b'|' {
if !matches!(d.pass, Pass::Index) {
append_full_line(&mut d.blocks, s);
if d.blocks.track_offsets {
d.blocks.leaf_src_end = d.blocks.line_end;
d.blocks.last_content_end = d.blocks.line_end;
}
}
return;
}
},
_ => {},
}
}
parse_line_slow(d, s, o, &mut on_batch);
}

pub(crate) const LF_CR_SEEN: u64 = 0xffff_ffff_ffff_ffff;

/// Refill the 64-bit LF bitmask starting at `start_ahead`, returning `(base, mask, new_ahead)`.
/// Returns `new_ahead == LF_CR_SEEN` if any `\r` appears in the scanned block so the caller can
/// switch cleanly to `feed_crlf` without a separate full-buffer `\r` pre-scan.
#[inline(always)]
pub(crate) fn lf_refill(s: &[u8], start_ahead: u64) -> (u64, u64, u64) {
let n: u64 = s.len() as u64;
let mut ahead: u64 = start_ahead;
let nl = U8x32::splat(10);
let cr = U8x32::splat(13);
if n >= 64 {
let lim64: u64 = n.wrapping_sub(64);
while ahead <= lim64 {
let w0_: &[_; 64] = rt::window(s, ahead);
let v0 = U8x32::load(w0_, 0);
let v1 = U8x32::load(w0_, 32);
if (v0.eq(cr) | v1.eq(cr)).any() {
return (ahead, 0, LF_CR_SEEN);
}
let m0: u64 = v0.eq(nl).bitmask() as u64;
let m1: u64 = v1.eq(nl).bitmask() as u64;
let m: u64 = m0 | (m1 << 32u64);
if m != 0 {
return (ahead, m, ahead.wrapping_add(64));
}
ahead = ahead.wrapping_add(64);
}
}
let mut m: u64 = 0;
let mut j: u64 = ahead;
while j < n {
let b: u8 = s[j as usize];
if b == 13 {
return (ahead, 0, LF_CR_SEEN);
}
if b == 10 {
m = m | 1u64.wrapping_shl(j.wrapping_sub(ahead) as u32);
}
j = j.wrapping_add(1);
}
(ahead, m, n)
}

pub(crate) fn flush_para_to_blocks(b: &mut Blocks, chunk: &[u8], para_st: u64, last_line_st: u64, last_hit: u64) {
let st0: u64 = b.text.len() as u64;
b.start = st0;
b.text.extend_from_slice(&chunk[para_st as usize..last_hit.wrapping_add(1) as usize]);
b.leaf = Leaf::Para(st0.wrapping_add(last_line_st.wrapping_sub(para_st)));
b.separated = false;
}

pub(crate) fn emit_top_para_markup(d: &mut Document, chunk: &[u8], para_st: u64, last_line_st: u64, last_hit: u64, para: &[u8], opts: Options, at_eof: bool, out: &mut Vec<u8>) {
if at_eof || !matches!(d.pass, Pass::Streaming) || !may_need_definition(para) {
buf_reserve(out, para.len() as u64 + 8);
out.extend_from_slice(b"<p>");
htm_inline_b(out, para, opts, &mut d.scratch.blk.inl);
out.extend_from_slice(b"</p>\n");
d.blocks.separated = false;
return;
}
flush_para_to_blocks(&mut d.blocks, chunk, para_st, last_line_st, last_hit);
parse_line_slow(d, &chunk[..0], out, |_, _| {});
}

/// Emit a complete top-level LF-terminated paragraph `chunk[para_st..last_hit]` directly into `out`
/// when possible, or bulk-append it into `d.blocks.text` when deferred reference checking applies.
pub(crate) fn emit_top_para_direct(d: &mut Document, chunk: &[u8], para_st: u64, last_line_st: u64, last_hit: u64, has_trailing_ws: bool, opts: Options, at_eof: bool, out: &mut Vec<u8>) {
let mut en: u64 = last_hit;
while en > para_st && md_is_ascii_space(chunk[en.wrapping_sub(1) as usize]) {
en = en.wrapping_sub(1);
}
if en == para_st {
d.blocks.separated = false;
return;
}
let para = &chunk[para_st as usize..en as usize];
let is_gfm: bool = matches!(opts.flavor, Flavor::Gfm);
let xhtml: bool = !matches!(opts.flavor, Flavor::Document);
if !has_trailing_ws && (if is_gfm {
is_plain_para_gfm(para)
} else {
is_plain_para_noauto(para, xhtml)
}) {
out_wrap_para(out, para);
d.blocks.separated = false;
return;
}
emit_top_para_markup(d, chunk, para_st, last_line_st, last_hit, para, opts, at_eof, out);
}

pub(crate) fn reserve_deferred_tail(b: &mut Blocks, remaining: u64) {
if remaining == 0 {
return;
}
buf_reserve(&mut b.text, remaining);
if remaining >= 256 {
buf_reserve(&mut b.events, remaining >> 7u64);
}
}

#[cold]
pub(crate) fn replay_ansi_lines(d: &mut Document, chunk: &[u8], from: u64, end_incl: u64, out: &mut Vec<u8>) {
let mut at: u64 = from;
while at < end_incl {
let nl: u64 = rt::bytes::find_byte(chunk, at, end_incl, 10);
feed_ansi_line(d, &chunk[at as usize..nl as usize], out);
at = if nl < end_incl {
nl.wrapping_add(1)
} else {
end_incl
};
}
}

#[inline(always)]
pub(crate) fn flush_top_para(d: &mut Document, chunk: &[u8], ps: u64, ls: u64, lh: u64, is_ansi: bool, out: &mut Vec<u8>) {
if !is_ansi || (lh < chunk.len() as u64 && heme_ansi::find_control(chunk, ps, lh) == lh) {
flush_para_to_blocks(&mut d.blocks, chunk, ps, ls, lh);
} else {
replay_ansi_lines(d, chunk, ps, if lh < chunk.len() as u64 {
lh.wrapping_add(1)
} else {
lh
}, out);
}
}

pub(crate) fn emit_top_para_ansi(d: &mut Document, chunk: &[u8], ps: u64, ls: u64, lh: u64, has_tws: bool, width: u64, at_eof: bool, has_blank: bool, out: &mut Vec<u8>) {
let mut en: u64 = lh;
while en > ps && md_is_ascii_space(chunk[en.wrapping_sub(1) as usize]) {
en = en.wrapping_sub(1);
}
let plain: bool = en > ps && !has_tws && ans_is_plain_ascii_ex(&chunk[ps as usize..en as usize], matches!(d.scratch.blk.inl.flavor, Flavor::Gfm), true, false);
if plain || heme_ansi::find_control(chunk, ps, lh) == lh {
if en == ps || matches!(d.pass, Pass::Index) {
d.blocks.separated = false;
return;
}
let para = &chunk[ps as usize..en as usize];
if plain || at_eof || !matches!(d.pass, Pass::Streaming) || !may_need_definition(para) {
if !d.first {
out.push(10);
}
d.first = false;
let v = if plain {
para
} else {
d.scratch.blk.cell_buf.clear();
ans_inline_b(&mut d.scratch.blk.cell_buf, para, &mut d.scratch.blk.inl, AnsStyle { bold: 0, italic: 0, underline: 0, strike: 0 });
&d.scratch.blk.cell_buf[..]
};
if width == 0 || (v.len() as u64) <= width {
out_line(out, v);
} else {
if !ans_wrap_ascii_into(out, v, width) {
ans_wrap_bytes_into(out, v, width);
}
out.push(10);
}
d.blocks.separated = false;
return;
}
}
flush_top_para(d, chunk, ps, ls, lh, true, out);
if has_blank {
feed_ansi_line(d, &chunk[..0], out);
}
}

pub(crate) fn feed_fence_bulk(r: &mut Renderer, chunk: &[u8], start: u64, first_hit: u64, ch: u8, lim: u64, lb: &mut u64, lm: &mut u64, la: &mut u64) -> u64 {
let mut k0: u64 = start;
let klim0: u64 = if first_hit.wrapping_sub(start) > 3 {
start.wrapping_add(3)
} else {
first_hit
};
while k0 < klim0 && chunk[k0 as usize] == b' ' {
k0 = k0.wrapping_add(1);
}
if k0 < first_hit && chunk[k0 as usize] == ch {
return 0;
}
let scan = &chunk[..lim as usize];
let mut end: u64 = first_hit.wrapping_add(1);
let mut flag: u64 = 0;
if lim < chunk.len() as u64 {
*lb = end;
*lm = 0;
*la = end;
}
while end < lim {
if *lm == 0 {
let (nb, nm, na) = lf_refill(scan, *la);
if na == LF_CR_SEEN {
flag = 0x8000_0000_0000_0000;
break;
}
*lb = nb;
*lm = nm;
*la = na;
if *lm == 0 {
break;
}
}
let nhit: u64 = (*lb).wrapping_add((*lm).trailing_zeros() as u64);
let mut kk: u64 = end;
let kkl: u64 = if nhit.wrapping_sub(end) > 3 {
end.wrapping_add(3)
} else {
nhit
};
while kk < kkl && scan[kk as usize] == b' ' {
kk = kk.wrapping_add(1);
}
if kk < nhit && scan[kk as usize] == ch {
break;
}
*lm = *lm & (*lm).wrapping_sub(1);
end = nhit.wrapping_add(1);
}
if !matches!(r.doc.pass, Pass::Index) {
r.doc.blocks.text.extend_from_slice(&chunk[start as usize..end as usize]);
}
if lim < chunk.len() as u64 {
*lm = 0;
*la = end;
}
end | flag
}

pub(crate) fn feed_crlf(r: &mut Renderer, chunk: &[u8], start: u64, base: u64, out: &mut Vec<u8>, mut on_batch: impl FnMut(&Batch<'_>, &mut Inlines)) {
let mut i: u64 = start;
let mut deferred_reserved: bool = !matches!(r.doc.pass, Pass::Streaming);
let track: bool = r.doc.blocks.track_offsets;
while i < chunk.len() as u64 {
if !deferred_reserved && matches!(r.doc.pass, Pass::Deferred) {
deferred_reserved = true;
reserve_deferred_tail(&mut r.doc.blocks, chunk.len() as u64 - i);
}
let hit: u64 = rt::bytes::find_byte2(chunk, i, chunk.len() as u64, b'\n', b'\r');
if hit == chunk.len() as u64 {
if track && r.partial.is_empty() {
r.partial_start = base + i;
}
rt::push_bytes(&mut r.partial, &chunk[i as usize..hit as usize]);
break;
}
let mut next: u64 = hit + 1;
if chunk[hit as usize] == b'\r' {
if next == chunk.len() as u64 {
if track {
// Defer dispatching a trailing CR until the next byte (or finish) confirms
// whether it is bare CR or the first byte of CRLF, keeping spans chunk-invariant.
if r.partial.is_empty() {
r.partial_start = base + i;
}
rt::push_bytes(&mut r.partial, &chunk[i as usize..hit as usize]);
r.pending_cr = true;
break;
}
r.after_cr = true;
} else if chunk[next as usize] == b'\n' {
next += 1;
}
}
if r.partial.is_empty() {
if track {
set_line_span(&mut r.doc.blocks, base + i, base + hit, base + next);
}
feed_line(&mut r.doc, &chunk[i as usize..hit as usize], out, &mut on_batch);
} else {
if track {
{ let item_13__ = r.partial_start; set_line_span(&mut r.doc.blocks, item_13__, base + hit, base + next) };
}
rt::push_bytes(&mut r.partial, &chunk[i as usize..hit as usize]);
feed_line(&mut r.doc, &r.partial, out, &mut on_batch);
r.partial.clear();
}
i = next;
}
}

pub(crate) fn feed_lf_only(r: &mut Renderer, chunk: &[u8], start: u64, base: u64, eof: bool, out: &mut Vec<u8>, mut on_batch: impl FnMut(&Batch<'_>, &mut Inlines)) {
let n: u64 = chunk.len() as u64;
let mut i: u64 = start;
let mut lbase: u64 = i;
let mut lmask: u64 = 0;
let mut lahead: u64 = i;
let is_html: bool = matches!(r.doc.output, Output::Html(..));
let is_ansi: bool = matches!(r.doc.output, Output::Ansi(..));
let mut ansi_ctrl: u64 = if is_ansi {
heme_ansi::find_control(chunk, i, n)
} else {
n
};
let mut deferred_reserved: bool = !matches!(r.doc.pass, Pass::Streaming);
while i < n {
if !deferred_reserved && matches!(r.doc.pass, Pass::Deferred) {
deferred_reserved = true;
reserve_deferred_tail(&mut r.doc.blocks, n.wrapping_sub(i));
}
if lmask == 0 {
let (nb, nm, na) = lf_refill(chunk, lahead);
if na == LF_CR_SEEN {
feed_crlf(r, chunk, i, base, out, &mut on_batch);
return;
}
lbase = nb;
lmask = nm;
lahead = na;
if lmask == 0 {
if !eof || !r.partial.is_empty() {
if r.doc.blocks.track_offsets && r.partial.is_empty() {
r.partial_start = base.wrapping_add(i);
}
rt::push_bytes(&mut r.partial, &chunk[i as usize..n as usize]);
break;
}
// Whole-document EOF on a final unterminated line: treat as LF-terminated.
lmask = 1;
lbase = n;
}
}
let tz: u64 = lmask.trailing_zeros() as u64;
lmask = lmask & lmask.wrapping_sub(1);
let hit: u64 = lbase.wrapping_add(tz);
if r.partial.is_empty() {
if (is_html || (is_ansi && matches!(r.doc.pending, heme_ansi::Pending::None) && !r.doc.blocks.first_line)) && r.doc.blocks.path.is_empty() && r.doc.blocks.events.is_empty() && matches!(r.doc.blocks.leaf, Leaf::Idle) && !matches!(r.doc.pass, Pass::Deferred) {
let mut line_st: u64 = i;
if r.doc.blocks.first_line {
r.doc.blocks.first_line = false;
if hit.wrapping_sub(i) >= 3 && chunk[i as usize] == 0xef && chunk[i.wrapping_add(1) as usize] == 0xbb && chunk[i.wrapping_add(2) as usize] == 0xbf {
line_st = i.wrapping_add(3);
}
}
if hit == line_st {
r.doc.blocks.separated = false;
i = if hit < n {
hit.wrapping_add(1)
} else {
n
};
continue;
}
let b0: u8 = chunk[line_st as usize];
if PLAIN_LINE_START[b0 as u64 as usize] != 0 && b0 != b'[' {
let para_st: u64 = line_st;
let mut last_line_st: u64 = line_st;
let mut last_hit: u64 = hit;
let mut has_tws: bool = ascii_whitespace(chunk[hit.wrapping_sub(1) as usize]);
let mut next_st: u64 = if hit < n {
hit.wrapping_add(1)
} else {
n
};
loop {
if next_st >= n {
if eof {
if matches!(r.doc.pass, Pass::Index) && !is_ansi {
r.doc.blocks.separated = false;
} else if let Output::Html(opts) = r.doc.output {
emit_top_para_direct(&mut r.doc, chunk, para_st, last_line_st, last_hit, has_tws, opts, true, out);
} else if let Output::Ansi(width) = r.doc.output {
emit_top_para_ansi(&mut r.doc, chunk, para_st, last_line_st, last_hit, has_tws, width, true, false, out);
}
} else {
flush_top_para(&mut r.doc, chunk, para_st, last_line_st, last_hit, is_ansi, out);
}
i = n;
break;
}
if lmask == 0 {
let (nb, nm, na) = lf_refill(chunk, lahead);
if na == LF_CR_SEEN {
flush_top_para(&mut r.doc, chunk, para_st, last_line_st, last_hit, is_ansi, out);
feed_crlf(r, chunk, next_st, base, out, |_, _| {});
return;
}
lbase = nb;
lmask = nm;
lahead = na;
if lmask == 0 {
if eof && PLAIN_LINE_START[chunk[next_st as usize] as u64 as usize] != 0 {
last_line_st = next_st;
last_hit = n;
if !has_tws && ascii_whitespace(chunk[n.wrapping_sub(1) as usize]) {
has_tws = true;
}
if matches!(r.doc.pass, Pass::Index) && !is_ansi {
r.doc.blocks.separated = false;
} else if let Output::Html(opts) = r.doc.output {
emit_top_para_direct(&mut r.doc, chunk, para_st, last_line_st, last_hit, has_tws, opts, true, out);
} else if let Output::Ansi(width) = r.doc.output {
emit_top_para_ansi(&mut r.doc, chunk, para_st, last_line_st, last_hit, has_tws, width, true, false, out);
}
i = n;
break;
}
flush_top_para(&mut r.doc, chunk, para_st, last_line_st, last_hit, is_ansi, out);
rt::push_bytes(&mut r.partial, &chunk[next_st as usize..n as usize]);
i = n;
break;
}
}
let ntz: u64 = lmask.trailing_zeros() as u64;
lmask = lmask & lmask.wrapping_sub(1);
let next_hit: u64 = lbase.wrapping_add(ntz);
if next_hit == next_st {
if matches!(r.doc.pass, Pass::Index) && !is_ansi {
r.doc.blocks.separated = false;
} else if let Output::Html(opts) = r.doc.output {
emit_top_para_direct(&mut r.doc, chunk, para_st, last_line_st, last_hit, has_tws, opts, eof && next_hit.wrapping_add(1) >= n, out);
} else if let Output::Ansi(width) = r.doc.output {
emit_top_para_ansi(&mut r.doc, chunk, para_st, last_line_st, last_hit, has_tws, width, eof && next_hit.wrapping_add(1) >= n, true, out);
}
i = next_hit.wrapping_add(1);
break;
}
if PLAIN_LINE_START[chunk[next_st as usize] as u64 as usize] != 0 {
last_line_st = next_st;
last_hit = next_hit;
if !has_tws && ascii_whitespace(chunk[next_hit.wrapping_sub(1) as usize]) {
has_tws = true;
}
next_st = next_hit.wrapping_add(1);
continue;
}
flush_top_para(&mut r.doc, chunk, para_st, last_line_st, last_hit, is_ansi, out);
if is_ansi {
feed_ansi_line(&mut r.doc, &chunk[next_st as usize..next_hit as usize], out);
} else {
parse_line(&mut r.doc, &chunk[next_st as usize..next_hit as usize], out, |_, _| {});
}
i = next_hit.wrapping_add(1);
break;
}
continue;
}
if is_html && b0 == b'#' && let Some(h) = atx_open_b(&chunk[line_st as usize..hit as usize], 0) {
let htext = &chunk[line_st.wrapping_add(h.st) as usize..line_st.wrapping_add(h.en) as usize];
if !matches!(r.doc.pass, Pass::Streaming) || !may_need_definition(htext) {
if !matches!(r.doc.pass, Pass::Index) && let Output::Html(opts) = r.doc.output {
htm_emit_heading(out, h.level, htext, opts, &mut r.doc.scratch);
}
r.doc.blocks.separated = false;
i = if hit < n {
hit.wrapping_add(1)
} else {
n
};
continue;
}
}
if is_ansi {
if matches!(r.doc.pending, heme_ansi::Pending::None) && ansi_ctrl >= hit {
parse_line(&mut r.doc, &chunk[line_st as usize..hit as usize], out, |_, _| {});
} else {
feed_ansi_line(&mut r.doc, &chunk[line_st as usize..hit as usize], out);
if ansi_ctrl <= hit {
ansi_ctrl = heme_ansi::find_control(chunk, if hit < n {
hit.wrapping_add(1)
} else {
n
}, n);
}
}
} else {
parse_line(&mut r.doc, &chunk[line_st as usize..hit as usize], out, |_, _| {});
}
i = if hit < n {
hit.wrapping_add(1)
} else {
n
};
continue;
}
if is_html || (is_ansi && matches!(r.doc.pending, heme_ansi::Pending::None)) {
if hit < n && r.doc.blocks.path.is_empty() {
if i == hit && matches!(r.doc.blocks.leaf, Leaf::Idle) && !r.doc.blocks.first_line && matches!(r.doc.pass, Pass::Deferred) {
r.doc.blocks.separated = false;
i = hit.wrapping_add(1);
continue;
}
if let Leaf::Fence { ch, indent: 0, .. } = r.doc.blocks.leaf {
let clim: u64 = if is_ansi {
ansi_ctrl
} else {
n
};
if clim > hit {
let mut fb: u64 = lbase;
let mut fm: u64 = lmask;
let mut fa: u64 = lahead;
let res: u64 = feed_fence_bulk(r, chunk, i, hit, ch, clim, &mut fb, &mut fm, &mut fa);
if res != 0 {
lbase = fb;
lmask = fm;
lahead = fa;
let run_end: u64 = res & 0x7fff_ffff_ffff_ffff;
if (res & 0x8000_0000_0000_0000) != 0 {
feed_crlf(r, chunk, run_end, base, out, |_, _| {});
return;
}
i = run_end;
continue;
}
}
}
}
if is_ansi {
if ansi_ctrl >= hit {
parse_line(&mut r.doc, &chunk[i as usize..hit as usize], out, |_, _| {});
} else {
feed_ansi_line(&mut r.doc, &chunk[i as usize..hit as usize], out);
ansi_ctrl = heme_ansi::find_control(chunk, if hit < n {
hit.wrapping_add(1)
} else {
n
}, n);
}
} else {
parse_line(&mut r.doc, &chunk[i as usize..hit as usize], out, |_, _| {});
}
} else if is_ansi {
feed_ansi_line(&mut r.doc, &chunk[i as usize..hit as usize], out);
if ansi_ctrl <= hit {
ansi_ctrl = heme_ansi::find_control(chunk, if hit < n {
hit.wrapping_add(1)
} else {
n
}, n);
}
} else {
let nx: u64 = if hit < n {
base.wrapping_add(hit).wrapping_add(1)
} else {
base.wrapping_add(hit)
};
set_line_span(&mut r.doc.blocks, base.wrapping_add(i), base.wrapping_add(hit), nx);
parse_line(&mut r.doc, &chunk[i as usize..hit as usize], out, &mut on_batch);
}
} else {
if r.doc.blocks.track_offsets {
let nx: u64 = if hit < n {
base.wrapping_add(hit).wrapping_add(1)
} else {
base.wrapping_add(hit)
};
{ let item_16__ = r.partial_start; set_line_span(&mut r.doc.blocks, item_16__, base.wrapping_add(hit), nx) };
}
rt::push_bytes(&mut r.partial, &chunk[i as usize..hit as usize]);
feed_line(&mut r.doc, &r.partial, out, &mut on_batch);
r.partial.clear();
}
i = if hit < n {
hit.wrapping_add(1)
} else {
n
};
}
}

impl Renderer {
/// Append a UTF-8 byte chunk. A split line (even a split scalar) is joined
/// before it reaches the parser. CR closes the line now; absorb a following LF
/// even if it is the first byte of the next chunk.
pub fn feed(&mut self, chunk: &[u8], out: &mut Vec<u8>) {
if chunk.is_empty() {
return;
}
let i: u64 = if self.after_cr && chunk[0] == b'\n' {
1
} else {
0
};
self.after_cr = false;
feed_lf_only(self, chunk, i, 0, false, out, |_, _| {});
}
}

pub(crate) fn finish_scan(r: &mut Renderer, out: &mut Vec<u8>, mut on_batch: impl FnMut(&Batch<'_>, &mut Inlines)) {
if r.pending_cr || !r.partial.is_empty() {
let was_cr: bool = r.pending_cr;
r.pending_cr = false;
if r.doc.blocks.track_offsets {
let st: u64 = r.partial_start;
let en: u64 = st + r.partial.len() as u64;
set_line_span(&mut r.doc.blocks, st, en, if was_cr {
en + 1
} else {
en
});
}
feed_line(&mut r.doc, &r.partial, out, &mut on_batch);
r.partial.clear();
}
r.after_cr = false;
close_leaf(&mut r.doc.blocks, &mut r.doc.scratch.blk.inl.refs);
close_path(&mut r.doc.blocks, 0, 0);
}

/// The parser state at the beginning of a replayable byte range. The index
/// pass and replay share the reference book but not unfinished line state.
#[derive(Clone, Debug)]
pub struct Bookmark {
pub(crate) blocks: Blocks,
pub(crate) pending: heme_ansi::Pending,
pub(crate) partial: Bytes,
pub(crate) after_cr: bool,
pub(crate) pending_cr: bool,
pub(crate) src_pos: u64,
pub(crate) partial_start: u64,
}

/// Begin indexing definitions without emitting bytes. The bookmark is empty
/// at document start; a stream can also switch to indexing at a chunk boundary.
pub fn begin_index(r: &mut Renderer) -> Bookmark {
r.doc.pass = Pass::Index;
Bookmark { blocks: r.doc.blocks.clone(), pending: r.doc.pending, partial: rt::clone_vec(&r.partial), after_cr: r.after_cr, pending_cr: r.pending_cr, src_pos: r.src_pos, partial_start: r.partial_start }
}

/// Finish indexing. The next bytes fed should replay the bookmarked suffix.
pub fn rewind(r: &mut Renderer, point: Bookmark) {
let mut sink: Vec<u8> = Vec::with_capacity(0);
finish_scan(r, &mut sink, |_, _| {});
let Bookmark { blocks, pending, partial, after_cr, pending_cr, src_pos, partial_start } = point;
r.doc.blocks = blocks;
r.doc.pending = pending;
r.partial = partial;
r.after_cr = after_cr;
r.pending_cr = pending_cr;
r.src_pos = src_pos;
r.partial_start = partial_start;
r.doc.pass = Pass::Indexed;
}

impl Renderer {
/// Live content waiting on a later definition (excluding spare capacity).
/// Count metadata too: a document consisting of rules after a link has
/// many events but almost no text. A pipe can spool once this gets large.
pub fn deferred_bytes(&self) -> u64 {
if !matches!(self.doc.pass, Pass::Deferred) {
return 0;
}
let extra: u64 = if self.doc.blocks.track_offsets {
self.doc.blocks.sources.len() as u64 * std::mem::size_of::<Span>() as u64 + self.doc.blocks.runs.len() as u64 * std::mem::size_of::<SourceRun>() as u64 + self.doc.blocks.open_events.len() as u64 * std::mem::size_of::<u64>() as u64 + (if self.pending_cr {
1
} else {
0
})
} else {
0
};
self.doc.blocks.text.len() as u64 + self.partial.len() as u64 + ref_book_bytes(&self.doc.scratch.blk.inl.refs) + self.doc.blocks.events.len() as u64 * std::mem::size_of::<Block>() as u64 + self.doc.blocks.columns.len() as u64 * std::mem::size_of::<TableColumn>() as u64 + self.doc.blocks.path.len() as u64 * std::mem::size_of::<Frame>() as u64 + extra
}
}

pub(crate) fn blocks_reset(b: &mut Blocks) {
b.path.clear();
b.events.clear();
b.columns.clear();
b.sources.clear();
b.runs.clear();
b.open_events.clear();
b.text.clear();
b.leaf = Leaf::Idle;
b.start = 0;
b.quote_depth = 0;
b.separated = false;
b.first_line = true;
b.line_start = 0;
b.line_end = 0;
b.line_next = 0;
b.leaf_src_start = 0;
b.leaf_src_end = 0;
b.last_content_end = 0;
}

pub(crate) fn htm_scratch_reset(sc: &mut HtmScratch) {
sc.blk.inl.refs.bytes.clear();
// Neither map removes entries before reset, so len() tracks peak growth since the last reset.
if sc.blk.inl.refs.map.len() > 256 {
sc.blk.inl.refs.map = OrderedMap::new();
} else {
sc.blk.inl.refs.map.clear();
}
sc.blk.inl.refs.key_bytes = 0;
sc.blk.inl.brackets.clear();
sc.blk.inl.links.clear();
sc.blk.inl.toks.clear();
sc.blk.inl.delims.clear();
sc.blk.inl.tags.clear();
dstack_clear(&mut sc.blk.inl.dstack);
tw_reset(&mut sc.blk.inl.html_tags);
sc.blk.inl.html_tags.mode = RenderMode::Html;
sc.blk.inl.html_tags.compact = false;
sc.blk.inl.pool.clear();
sc.blk.cell_buf.clear();
sc.blk.cell_unesc.clear();
sc.blk.dspans.clear();
sc.blk.rspans.clear();
if sc.slugs.len() > 256 {
sc.slugs = OrderedMap::new();
} else {
sc.slugs.clear();
}
if !sc.first_slug.is_empty() {
sc.first_slug = Str::new();
}
}

impl Renderer {
/// Reset the renderer to its initial state for a new document with the same output settings and
/// flavor, clearing buffered blocks, partial lines, reference definitions, heading slugs, ANSI
/// pending state, and source-offset tracking while keeping allocated scratch capacity for reuse.
pub fn reset(&mut self) {
self.doc.pass = Pass::Streaming;
blocks_reset(&mut self.doc.blocks);
self.doc.blocks.flavor = self.doc.scratch.blk.inl.flavor;
htm_scratch_reset(&mut self.doc.scratch);
self.doc.first = true;
self.doc.pending = heme_ansi::Pending::None;
self.partial.clear();
self.after_cr = false;
self.pending_cr = false;
self.src_pos = 0;
self.partial_start = 0;
}
}

impl Renderer {
/// Flush the final unterminated line and all open containers.
pub fn finish_into(&mut self, out: &mut Vec<u8>) {
// The last partial line can itself define an earlier link.
finish_scan(self, out, |_, _| {});
self.doc.pass = Pass::Indexed;
drain_blocks(&mut self.doc, out, |_, _| {});
}
}

/// Streaming Markdown parser that delivers completed block batches directly to a caller
/// callback, reusing the same block scanner, deferral rules, and reference book as HTML and ANSI.
#[derive(Clone, Debug)]
pub struct EventStream {
pub(crate) inner: Renderer,
}

impl EventStream {
/// Start a streaming event parser for the given Markdown `flavor`.
pub fn new(flavor: Flavor) -> EventStream {
EventStream { inner: renderer(Output::Events, flavor) }
}
}

impl EventStream {
/// Reset the stream to its initial state for a new document with the same flavor, clearing
/// buffered blocks, partial lines, deferred batches, reference definitions, and byte offsets while
/// keeping allocated scratch capacity for reuse.
pub fn reset(&mut self) {
self.inner.reset();
}
}

impl EventStream {
/// Append a validated UTF-8 byte chunk (arbitrary splits, including inside a UTF-8 scalar or
/// between CR and LF). Invokes `on_batch` for each complete top-level block batch ready to emit.
/// A trailing `\r` at the end of a chunk waits for the next byte (or `finish`) so `\r` vs `\r\n`
/// source byte spans stay identical across arbitrary chunk boundaries.
pub fn feed(&mut self, chunk: &[u8], mut on_batch: impl FnMut(&Batch<'_>, &mut Inlines)) {
if chunk.is_empty() {
return;
}
let base: u64 = self.inner.src_pos;
self.inner.src_pos = base + chunk.len() as u64;
let mut sink: Vec<u8> = Vec::with_capacity(0);
let mut i: u64 = 0;
if self.inner.pending_cr {
self.inner.pending_cr = false;
let st: u64 = self.inner.partial_start;
let en: u64 = st + self.inner.partial.len() as u64;
let nx: u64 = if chunk[0] == b'\n' {
i = 1;
base + 1
} else {
base
};
set_line_span(&mut self.inner.doc.blocks, st, en, nx);
parse_line(&mut self.inner.doc, &self.inner.partial, &mut sink, &mut on_batch);
self.inner.partial.clear();
}
if i < chunk.len() as u64 {
feed_lf_only(&mut self.inner, chunk, i, base, false, &mut sink, &mut on_batch);
}
}
}

impl EventStream {
/// Flush any final unterminated line, open containers, and deferred batches at EOF.
/// Subsequent calls after the stream is drained emit nothing.
pub fn finish(&mut self, mut on_batch: impl FnMut(&Batch<'_>, &mut Inlines)) {
let mut sink: Vec<u8> = Vec::with_capacity(0);
finish_scan(&mut self.inner, &mut sink, &mut on_batch);
self.inner.doc.pass = Pass::Indexed;
drain_blocks(&mut self.inner.doc, &mut sink, &mut on_batch);
}
}

impl EventStream {
/// Live content waiting on a possible later link reference definition (excluding spare capacity).
pub fn deferred_bytes(&self) -> u64 {
self.inner.deferred_bytes()
}
}

/// Saved parser state from `EventStream.begin_index`, passed back to `EventStream.rewind`.
#[derive(Clone, Debug)]
pub struct EventStreamBookmark {
pub(crate) inner: Bookmark,
}

impl EventStream {
/// Begin indexing link definitions without invoking `on_batch`; pair with `EventStream.rewind`.
pub fn begin_index(&mut self) -> EventStreamBookmark {
EventStreamBookmark { inner: begin_index(&mut self.inner) }
}
}

impl EventStream {
/// Finish indexing and restore `point` so the caller can replay the bookmarked suffix.
pub fn rewind(&mut self, point: EventStreamBookmark) {
let EventStreamBookmark { inner } = point;
rewind(&mut self.inner, inner);
}
}

/// Parse a complete UTF-8 Markdown document and deliver every drained block batch in order.
pub fn parse_events(src: &str, flavor: Flavor, mut on_batch: impl FnMut(&Batch<'_>, &mut Inlines)) {
let mut stream = EventStream::new(flavor);
stream.feed(src.as_bytes(), &mut on_batch);
stream.finish(&mut on_batch);
}

/// Convenience string interface. Slugs and references are document scoped.
#[derive(Clone, Debug)]
pub struct HtmlStream {
pub(crate) inner: Renderer,
}

impl HtmlStream {
pub fn new(opts: Options) -> HtmlStream {
HtmlStream { inner: Renderer::html(opts) }
}
}

impl HtmlStream {
pub fn render(&mut self, src: &str) -> Str {
let mut out: Vec<u8> = Vec::with_capacity(src.len() + 64);
self.inner.feed(src.as_bytes(), &mut out);
rt::vec_::into_str_lossy(out)
}
}

impl HtmlStream {
pub fn finish(&mut self) -> Str {
let mut out: Vec<u8> = Vec::with_capacity(256);
self.inner.finish_into(&mut out);
rt::vec_::into_str_lossy(out)
}
}

/// Chunk size used by `render_text` while streaming so a possible forward
/// reference can switch to an index/replay pass (or resolve directly when no
/// `]:` definition marker appears in the remaining bytes) instead of buffering
/// megabytes of deferred block text and events.
pub(crate) const TEXT_CHUNK: u64 = 65_536;

/// True when `s[from..]` holds the literal `]:` marker required to close a link
/// reference definition label. Callers must restrict this to raw HTML output:
/// ANSI mode strips control sequences before parsing, which can join `]` and `:`.
pub(crate) fn has_ref_def_marker(s: &[u8], from: u64) -> bool {
let n = s.len() as u64;
if n < 2 || from >= n - 1 {
return false;
}
let lim = n - 1;
let mut i = from;
while i < lim {
let hit = rt::bytes::find_byte(s, i, lim, b']');
if hit == lim {
return false;
}
if s[(hit + 1) as usize] == b':' {
return true;
}
i = hit + 1;
}
false
}

pub(crate) fn feed_tail_eof(r: &mut Renderer, bs: &[u8], from: u64, out: &mut Vec<u8>) {
if from >= bs.len() as u64 {
return;
}
let tail = &bs[from as usize..bs.len()];
let i: u64 = if r.after_cr && tail[0] == b'\n' {
1
} else {
0
};
r.after_cr = false;
feed_lf_only(r, tail, i, 0, true, out, |_, _| {});
}

pub(crate) fn render_text(src: &str, mut r: Renderer) -> Str {
let mut out: Vec<u8> = Vec::with_capacity((src.len() as u64 + (src.len() as u64 >> 1) + 64) as usize);
let bs = src.as_bytes();
if !bs.is_empty() {
if (bs.len() as u64) <= TEXT_CHUNK {
feed_lf_only(&mut r, bs, 0, 0, true, &mut out, |_, _| {});
} else {
let mut at: u64 = 0;
let is_html = matches!(r.doc.output, Output::Html(..));
while at < bs.len() as u64 {
if bs.len() as u64 - at <= TEXT_CHUNK || matches!(r.doc.pass, Pass::Indexed) {
feed_tail_eof(&mut r, bs, at, &mut out);
break;
}
let mut end = at + TEXT_CHUNK;
let scan_end = if bs.len() as u64 - end > 4096 {
end + 4096
} else {
bs.len() as u64
};
let nl = rt::bytes::find_byte(bs, end, scan_end, b'\n');
if nl < scan_end {
end = nl + 1;
}
if end == bs.len() as u64 {
feed_tail_eof(&mut r, bs, at, &mut out);
break;
}
r.feed(&bs[at as usize..end as usize], &mut out);
at = end;
if matches!(r.doc.pass, Pass::Deferred) {
// When `partial` is empty, every line in `bs[0..at]` has already
// entered `r.doc.blocks`; any `]:` in an open block runs `ref_prefix`
// when that block closes, before `drain_blocks` can flush.
if is_html && r.partial.is_empty() && !has_ref_def_marker(bs, at) {
r.doc.pass = Pass::Indexed;
} else if bs.len() as u64 - at > TEXT_CHUNK {
let point = begin_index(&mut r);
let mut sink: Vec<u8> = Vec::with_capacity(0);
feed_tail_eof(&mut r, bs, at, &mut sink);
rewind(&mut r, point);
feed_tail_eof(&mut r, bs, at, &mut out);
break;
} else {
feed_tail_eof(&mut r, bs, at, &mut out);
break;
}
}
}
}
}
if !r.partial.is_empty() || !r.doc.blocks.path.is_empty() || !r.doc.blocks.events.is_empty() || !matches!(r.doc.blocks.leaf, Leaf::Idle) {
r.finish_into(&mut out);
}
rt::vec_::into_str_lossy(out)
}

/// A safe HTML5 fragment with deduplicated heading ids.
pub fn to_html(src: &str) -> Str {
to_html_with(src, Options::plain())
}

pub fn to_html_with(src: &str, opts: Options) -> Str {
render_text(src, Renderer::html(opts))
}

/// ANSI text for a terminal `width` columns wide (0 means 80).
pub fn to_ansi(src: &str, width: u64) -> Str {
render_text(src, Renderer::ansi(width, Flavor::Document))
}
