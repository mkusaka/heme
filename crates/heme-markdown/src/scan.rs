//! `pkg/md/scan.blood`.
use crate::*;

/// A list starts with its first item. Its tightness is decided once, on
/// that event, and every direct paragraph remembers the same index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemPosition {
First(Fit),
Next,
}
rt::shown_piece!(ItemPosition);
impl std::fmt::Display for ItemPosition {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ItemPosition::First(v0) => write!(f, "ItemPosition.First {{ fit: {} }}", v0),
ItemPosition::Next => f.write_str("ItemPosition.Next"),
}
}
}

/// One block-level event in a drained `Batch`.
///
/// Every `Span` indexes the batch's normalized `text` slice (LF line endings, BOM and container
/// prefixes stripped, trailing whitespace trimmed from headings and paragraphs), except
/// `TableColumn.cell`, which indexes the table's own `text` slice. Pass any normalized `Span`
/// into `Batch.source_span` to recover its covering half-open byte range in the original input
/// stream, or read `Batch.sources[index]` for the full raw byte range of the block event itself
/// (including delimiters such as `# `, fences, `===`, `---`, `> `, and `- `). `Code.info` is the raw,
/// undecoded, untrimmed fence info string (for example, ``` ``` c\+\+ ``` yields `" c\\+\\+"`).
/// `Quote`/`EndQuote` collapse
/// `count` nested markers, and `EndList` closes the final item together with `count` nested lists
/// of the same kind. For `Para`, `parent` indexes the enclosing list's first `Item` in the same
/// batch; call `is_tight_para(events, index)` to test tightness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
Quote(u64),
EndQuote(u64),
/// Closes the final list item of each closed list without emitting `Block.EndItem`.
EndList { kind: ListKind, count: u64 },
Item { kind: ListKind, position: ItemPosition, task: TaskState },
EndItem,
Heading { level: u64, text: Span },
Para { text: Span, parent: Option<u64> },
Rule,
Code { info: Span, text: Span },
Raw(Span),
Table { text: Span, layout: TableLayout },
}
rt::shown_piece!(Block);
impl std::fmt::Display for Block {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Block::Quote(v0) => write!(f, "Block.Quote {{ count: {} }}", v0),
Block::EndQuote(v0) => write!(f, "Block.EndQuote {{ count: {} }}", v0),
Block::EndList { kind: v0, count: v1 } => write!(f, "Block.EndList {{ kind: {}, count: {} }}", v0, v1),
Block::Item { kind: v0, position: v1, task: v2 } => write!(f, "Block.Item {{ kind: {}, position: {}, task: {} }}", v0, v1, v2),
Block::EndItem => f.write_str("Block.EndItem"),
Block::Heading { level: v0, text: v1 } => write!(f, "Block.Heading {{ level: {}, text: {} }}", v0, v1),
Block::Para { text: v0, parent: v1 } => write!(f, "Block.Para {{ text: {}, parent: {} }}", v0, rt::Shown(v1)),
Block::Rule => f.write_str("Block.Rule"),
Block::Code { info: v0, text: v1 } => write!(f, "Block.Code {{ info: {}, text: {} }}", v0, v1),
Block::Raw(v0) => write!(f, "Block.Raw {{ text: {} }}", v0),
Block::Table { text: v0, layout: v1 } => write!(f, "Block.Table {{ text: {}, layout: {} }}", v0, v1),
}
}
}

/// True when `events[at]` is a `Block.Para` directly inside a tight list.
#[inline(always)]
pub fn is_tight_para(events: &[Block], at: u64) -> bool {
if at < events.len() as u64 && let Block::Para { parent: Some(list), .. } = events[at as usize] {
return list < events.len() as u64 && matches!(events[list as usize], Block::Item { position: ItemPosition::First(Fit::Tight), .. });
}
false
}

/// Whether a list item has already consumed a stripped link reference definition, or holds a
/// deferred blank-line gap waiting to see whether its open paragraph emits a real block.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ItemContent {
Empty,
Defined,
PendingGap,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Frame {
Quote { previous: u64, count: u64 },
// At most three spaces, a ten-byte marker and four spaces of padding.
Item { list: u64, item: u64, pad: u8, delim: u8, content: ItemContent },
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Leaf {
Idle,
Para(u64),
Indented(u64),
Fence { ch: u8, count: u64, indent: u64, info: Span },
Raw(RawBlock),
Table(TableLayout),
}

/// Maps a contiguous half-open slice `[norm_start, norm_end)` of `Batch.text` (where
/// `norm_start` is the previous entry's `norm_end`, or `0`) to its original input byte range
/// `[orig_start, orig_end)`. When the normalized and original byte lengths match, bytes map 1:1;
/// otherwise the entry is an atomic normalization token (`\r\n` -> `\n`, synthetic EOF `\n`, or
/// 2-3 spare spaces from a partially consumed `\t`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct SourceRun {
pub(crate) norm_end: u64,
pub(crate) orig_start: u64,
pub(crate) orig_end: u64,
}

#[inline(always)]
pub(crate) fn col_src_start(p: &Blocks, pos: Column) -> u64 {
p.line_start.wrapping_add((if pos.spare > 0 {
pos.at.wrapping_sub(1)
} else {
pos.at
}))
}

#[derive(Clone, Debug)]
pub(crate) struct Blocks {
pub(crate) path: Vec<Frame>,
pub(crate) events: Vec<Block>,
pub(crate) columns: Vec<TableColumn>,
pub(crate) sources: Vec<Span>,
pub(crate) runs: Vec<SourceRun>,
pub(crate) open_events: Vec<u64>,
pub(crate) text: Vec<u8>,
pub(crate) leaf: Leaf,
pub(crate) start: u64,
pub(crate) quote_depth: u64,
pub(crate) separated: bool,
pub(crate) first_line: bool,
pub(crate) track_offsets: bool,
pub(crate) line_start: u64,
pub(crate) line_end: u64,
pub(crate) line_next: u64,
pub(crate) leaf_src_start: u64,
pub(crate) leaf_src_end: u64,
pub(crate) last_content_end: u64,
pub(crate) flavor: Flavor,
}

pub(crate) fn blocks_new(flavor: Flavor, track_offsets: bool) -> Blocks {
Blocks { path: Vec::new(), events: Vec::new(), columns: Vec::new(), sources: Vec::new(), runs: Vec::new(), open_events: Vec::new(), text: Vec::with_capacity(0), leaf: Leaf::Idle, start: 0, quote_depth: 0, separated: false, track_offsets, flavor, first_line: true, line_start: 0, line_end: 0, line_next: 0, leaf_src_start: 0, leaf_src_end: 0, last_content_end: 0 }
}

#[inline(always)]
pub(crate) fn set_line_span(b: &mut Blocks, start: u64, end: u64, next: u64) {
b.line_start = start;
b.line_end = end;
b.line_next = next;
}

#[inline(always)]
pub(crate) fn push_event_src(p: &mut Blocks, ev: Block, start: u64, end: u64) {
p.events.push(ev);
if p.track_offsets {
p.sources.push(Span { start, end });
}
}

#[inline]
pub(crate) fn record_run(p: &mut Blocks, norm_start: u64, norm_end: u64, orig_start: u64, orig_end: u64) {
if norm_end <= norm_start {
return;
}
let nlen: u64 = norm_end - norm_start;
let olen: u64 = orig_end - orig_start;
let count: u64 = p.runs.len() as u64;
if count > 0 && nlen == olen {
let last: SourceRun = p.runs[(count - 1) as usize];
let prev_ns: u64 = if count == 1 {
0
} else {
p.runs[(count - 2) as usize].norm_end
};
if last.norm_end - prev_ns == last.orig_end - last.orig_start && last.norm_end == norm_start && last.orig_end == orig_start {
p.runs[(count - 1) as usize] = SourceRun { norm_end, orig_start: last.orig_start, orig_end };
return;
}
}
p.runs.push(SourceRun { norm_end, orig_start, orig_end });
}

#[inline]
pub(crate) fn runs_find_byte(runs: &[SourceRun], at: u64) -> u64 {
if runs.len() == 1 {
return 0;
}
let mut lo: u64 = 0;
let mut hi: u64 = runs.len() as u64 - 1;
while lo < hi {
let mid: u64 = lo + ((hi - lo) >> 1u64);
if runs[mid as usize].norm_end > at {
hi = mid;
} else {
lo = mid + 1;
}
}
lo
}

#[inline]
pub(crate) fn runs_byte_start(runs: &[SourceRun], at: u64) -> u64 {
let i: u64 = runs_find_byte(runs, at);
let ns: u64 = if i == 0 {
0
} else {
runs[(i - 1) as usize].norm_end
};
let r: SourceRun = runs[i as usize];
if r.norm_end - ns == r.orig_end - r.orig_start {
r.orig_start + (at - ns)
} else {
r.orig_start
}
}

#[inline]
pub(crate) fn runs_byte_end(runs: &[SourceRun], at: u64) -> u64 {
let i: u64 = runs_find_byte(runs, at);
let ns: u64 = if i == 0 {
0
} else {
runs[(i - 1) as usize].norm_end
};
let r: SourceRun = runs[i as usize];
if r.norm_end - ns == r.orig_end - r.orig_start {
r.orig_start + (at - ns) + 1
} else {
r.orig_end
}
}

pub(crate) fn runs_map_span(runs: &[SourceRun], span: Span, fallback: u64) -> Span {
if runs.is_empty() {
return Span { start: fallback, end: fallback };
}
let text_len: u64 = runs[runs.len() - 1].norm_end;
let s: u64 = span.start.min(text_len);
let e: u64 = if span.end < span.start {
s
} else {
span.end.min(text_len)
};
if s == e {
let pos: u64 = if s == text_len {
runs[runs.len() - 1].orig_end
} else {
runs_byte_start(runs, s)
};
return Span { start: pos, end: pos };
}
Span { start: runs_byte_start(runs, s), end: runs_byte_end(runs, e - 1) }
}

/// A tab may straddle the edge of a marker. Only the consumed part advances
/// the column; `spare` spaces belong to the next container or the literal.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Column {
pub(crate) at: u64,
pub(crate) col: u64,
pub(crate) spare: u64,
}

#[inline(always)]
pub(crate) fn indent(s: &[u8], pos: Column, limit: u64) -> Column {
if pos.spare == 0 && (pos.at >= s.len() as u64 || (s[pos.at as usize] != b' ' && s[pos.at as usize] != b'\t')) {
return pos;
}
let mut c = pos;
let take = c.spare.min(limit);
c.spare = c.spare.wrapping_sub(take);
c.col = c.col.wrapping_add(take);
while c.col.wrapping_sub(pos.col) < limit && c.at < s.len() as u64 {
let b = s[c.at as usize];
if b == b' ' {
c.at = c.at.wrapping_add(1);
c.col = c.col.wrapping_add(1);
c.spare = 0;
} else if b == b'\t' {
let width: u64 = 4u64.wrapping_sub((c.col & 3));
let n = width.min(limit.wrapping_sub(c.col.wrapping_sub(pos.col)));
c.at = c.at.wrapping_add(1);
c.col = c.col.wrapping_add(n);
c.spare = width.wrapping_sub(n);
} else {
break;
}
}
c
}

/// Unbounded indent skip (equivalent to `indent(s, pos, std.u64.MAX)` without limit clamping).
#[inline(always)]
pub(crate) fn skip_indent(s: &[u8], pos: Column) -> Column {
let mut c = pos;
c.col = c.col.wrapping_add(c.spare);
c.spare = 0;
while c.at < s.len() as u64 {
let b = s[c.at as usize];
if b == b' ' {
c.at = c.at.wrapping_add(1);
c.col = c.col.wrapping_add(1);
} else if b == b'\t' {
c.at = c.at.wrapping_add(1);
c.col = c.col.wrapping_add(4u64.wrapping_sub((c.col & 3)));
} else {
break;
}
}
c
}

#[inline(always)]
pub(crate) fn past_marker(s: &[u8], mark: Column, size: u64) -> Column {
indent(s, Column { at: mark.at.wrapping_add(size), col: mark.col.wrapping_add(size), spare: 0 }, 1)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Marker {
pub(crate) kind: ListKind,
pub(crate) delim: u8,
pub(crate) width: u64,
}

#[inline]
pub(crate) fn marker_at(s: &[u8], at: u64) -> Option<Marker> {
let b = s[at as usize];
if b == b'-' || b == b'*' || b == b'+' {
if at + 1 < s.len() as u64 && !is_space(s[(at + 1) as usize]) {
return None;
}
return Some(Marker { kind: ListKind::Bullet, delim: b, width: 1 });
}
if !b.is_ascii_digit() {
return None;
}
let n = digit_run_b(s, at, s.len() as u64);
let d = at + n;
if n > 9 || d == s.len() as u64 || (s[d as usize] != b'.' && s[d as usize] != b')') {
return None;
}
if d + 1 < s.len() as u64 && !is_space(s[(d + 1) as usize]) {
return None;
}
Some(Marker { kind: ListKind::Ordered(parse_small_u64_b(s, at, d)), delim: s[d as usize], width: n + 1 })
}

/// A failed thematic break also rules out every suffix starting on the
/// same run. Without this frontier, `- - ... - text` tests its tail at every depth.
#[inline]
pub(crate) fn thematic(s: &[u8], at: u64, ruled_out: &mut u64) -> bool {
if at < *ruled_out {
return false;
}
let ch = s[at as usize];
let mut count: u64 = 0;
for i in at..s.len() as u64 {
if s[i as usize] == ch {
count += 1;
} else if !is_space(s[i as usize]) {
*ruled_out = i;
return false;
}
}
count >= 3
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Opening {
Text,
Indented,
Quote,
List(Marker),
Fence(FenceSpan),
Heading(AtxSpan),
Raw(RawBlock),
Rule,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Position {
Block,
Continuation,
Lazy,
}

/// Classify once, after matching container prefixes. A paragraph ignores
/// indented code, empty list markers, non-1 ordered markers and type 7 HTML.
#[inline]
pub(crate) fn opening(s: &[u8], pos: Column, first: Column, context: Position, ruled_out: &mut u64) -> Opening {
if first.col.wrapping_sub(pos.col) >= 4 {
return if matches!(context, Position::Block) {
Opening::Indented
} else {
Opening::Text
};
}
let at = first.at;
let b = s[at as usize];
if b == b'>' {
return Opening::Quote;
}
if b == b'#' || b == b'`' || b == b'~' {
if b == b'#' {
if let Some(h) = atx_open_b(s, at) {
return Opening::Heading(h);
}
} else if let Some(f) = fence_open_b(s, at) {
return Opening::Fence(f);
}
} else if b == b'<' {
if let Some(kind) = raw_block_start(&s[at as usize..s.len()], !matches!(context, Position::Block)) {
return Opening::Raw(kind);
}
} else if b == b'*' || b == b'-' || b == b'_' || b == b'+' || b.is_ascii_digit() {
if (b == b'*' || b == b'-' || b == b'_') && thematic(s, at, ruled_out) {
return Opening::Rule;
}
if let Some(m) = marker_at(s, at) {
if matches!(context, Position::Continuation) {
if let ListKind::Ordered(start) = m.kind && start != 1 {
return Opening::Text;
}
if blank_between_b(s, at.wrapping_add(m.width), s.len() as u64) {
return Opening::Text;
}
}
return Opening::List(m);
}
}
Opening::Text
}

/// Match only as many columns as each item consumes. A blank line can cross
/// all the remaining list frames in O(1), but cannot omit a quote marker.
/// Return whole frames matched and markers kept in the next quote run.
pub(crate) fn match_path_deep(p: &Blocks, s: &[u8], pos: &mut Column) -> (u64, u64) {
let depth = p.path.len() as u64;
for i in 0..depth {
match p.path[i as usize] {
Frame::Quote { count, .. } => {
for k in 0..count {
let q = indent(s, *pos, 3);
if q.spare > 0 || q.at >= s.len() as u64 || s[q.at as usize] != b'>' {
return (i, k);
}
*pos = past_marker(s, q, 1);
}
},
Frame::Item { pad: width, item, content, .. } => {
let pad = width as u64;
// An empty item cannot absorb content after a blank line, but further blank
// lines keep its list frame open until the next non-blank line (CommonMark §5.2-5.3).
// A stripped link reference definition leaves the item non-empty without an event.
if p.separated && matches!(content, ItemContent::Empty) && item.wrapping_add(1) == p.events.len() as u64 && matches!(p.leaf, Leaf::Idle) && !blank_between_b(s, pos.at, s.len() as u64) {
return (i, 0);
}
let c = indent(s, *pos, pad);
if c.at >= s.len() as u64 && i >= p.quote_depth {
// Retain any indentation beyond the marker for literal code lines.
if i.wrapping_add(1) == depth || c.col.wrapping_sub(pos.col) < pad {
*pos = c;
return (depth, 0);
}
}
if c.col.wrapping_sub(pos.col) < pad && c.at < s.len() as u64 {
return (i, 0);
}
*pos = c;
},
}
}
(depth, 0)
}

#[inline(always)]
pub(crate) fn match_path(p: &Blocks, s: &[u8], pos: &mut Column) -> (u64, u64) {
if p.path.is_empty() {
return (0, 0);
}
match_path_deep(p, s, pos)
}

#[inline(always)]
pub(crate) fn parent_list(p: &Blocks) -> Option<u64> {
if !p.path.is_empty() && let Frame::Item { list, .. } = p.path[p.path.len() - 1] {
return Some(list);
}
None
}

pub(crate) fn loosen(p: &mut Blocks, list: u64) {
if let Block::Item { kind, task, .. } = p.events[list as usize] {
p.events[list as usize] = Block::Item { kind, task, position: ItemPosition::First(Fit::Loose) };
}
}

pub(crate) fn close_path(p: &mut Blocks, depth: u64, keep: u64) {
let mut at = p.path.len() as u64;
if at == depth {
return;
}
while at > depth {
at = at.wrapping_sub(1);
match p.path[at as usize] {
Frame::Quote { previous, count } => {
// Blanks inside a closed quote cannot loosen an enclosing list (CommonMark §5.3);
// a blank line outside it recomputes `separated` after `close_path`.
p.separated = false;
if at == depth && keep > 0 {
p.events.push(Block::EndQuote(count.wrapping_sub(keep)));
if p.track_offsets {
let q_idx: u64 = p.open_events[at as usize];
let close_end: u64 = p.sources[q_idx as usize].end.max(p.last_content_end);
p.sources.push(Span { start: close_end, end: close_end });
}
p.path[at as usize] = Frame::Quote { previous, count: keep };
at = at.wrapping_add(1);
break;
}
p.events.push(Block::EndQuote(count));
if p.track_offsets {
let q_idx: u64 = p.open_events[at as usize];
let open_sp: Span = p.sources[q_idx as usize];
let close_end: u64 = open_sp.end.max(p.last_content_end);
p.sources[q_idx as usize] = Span { start: open_sp.start, end: close_end };
p.sources.push(Span { start: close_end, end: close_end });
}
p.quote_depth = previous;
},
Frame::Item { list, .. } => {
// The last item and its list always end together. Multiple
// nested lists of the same kind close as a single run.
let mut close_end: u64 = 0;
if p.track_offsets {
let item_idx: u64 = p.open_events[at as usize];
let open_sp: Span = p.sources[item_idx as usize];
close_end = open_sp.end.max(p.last_content_end);
p.sources[item_idx as usize] = Span { start: open_sp.start, end: close_end };
}
if let Block::Item { kind, .. } = p.events[list as usize] {
let last = (p.events.len() as u64).wrapping_sub(1);
if let Block::EndList { kind: prev, count } = p.events[last as usize] && matches!(prev, ListKind::Bullet) == matches!(kind, ListKind::Bullet) {
p.events[last as usize] = Block::EndList { kind, count: count.wrapping_add(1) };
} else {
push_event_src(p, Block::EndList { kind, count: 1 }, close_end, close_end);
}
}
},
}
}
p.path.truncate(at as usize);
if p.track_offsets {
p.open_events.truncate(at as usize);
}
}

#[cold]
pub(crate) fn append_line_tracked(p: &mut Blocks, s: &[u8], pos: Column, off: u64) {
if pos.spare > 0 {
let ns: u64 = p.text.len() as u64;
out_repeat(&mut p.text, b' ', pos.spare);
let tab: u64 = p.line_start + off + pos.at - 1;
record_run(p, ns, ns + pos.spare, tab, tab + 1);
}
let ns: u64 = p.text.len() as u64;
if pos.at < s.len() as u64 {
let n: u64 = s.len() as u64 - pos.at;
let src_st: u64 = p.line_start + off + pos.at;
out_line(&mut p.text, if pos.at == 0 {
s
} else {
&s[pos.at as usize..s.len()]
});
if src_st + n == p.line_end && p.line_next == p.line_end + 1 {
{ let norm_end = ns + n + 1; let orig_end = p.line_next; record_run(p, ns, norm_end, src_st, orig_end) }
} else {
record_run(p, ns, ns + n, src_st, src_st + n);
{ let norm_start = ns + n; let norm_end = ns + n + 1; let orig_start = p.line_end; let orig_end = p.line_next; record_run(p, norm_start, norm_end, orig_start, orig_end) }
}
} else {
p.text.push(b'\n');
{ let norm_end = ns + 1; let orig_start = p.line_end; let orig_end = p.line_next; record_run(p, ns, norm_end, orig_start, orig_end) }
}
}

#[inline(always)]
pub(crate) fn append_line_at(p: &mut Blocks, s: &[u8], pos: Column, off: u64) {
if p.track_offsets {
append_line_tracked(p, s, pos, off);
return;
}
if pos.spare > 0 {
out_repeat(&mut p.text, b' ', pos.spare);
}
if pos.at == 0 {
out_line(&mut p.text, s);
} else if pos.at < s.len() as u64 {
out_line(&mut p.text, &s[pos.at as usize..s.len()]);
} else {
p.text.push(b'\n');
}
}

#[inline(always)]
pub(crate) fn append_line(p: &mut Blocks, s: &[u8], pos: Column) {
append_line_at(p, s, pos, 0);
}

#[inline(always)]
pub(crate) fn append_full_line(b: &mut Blocks, s: &[u8]) {
if b.track_offsets {
append_line_tracked(b, s, Column { at: 0, col: 0, spare: 0 }, 0);
return;
}
out_line(&mut b.text, s);
}

#[inline(always)]
pub(crate) fn store_text_at(p: &mut Blocks, s: &[u8], off: u64) -> Span {
let start = p.text.len() as u64;
p.text.extend_from_slice(s);
let end = p.text.len() as u64;
if p.track_offsets && end > start {
{ let orig_start = p.line_start + off; let orig_end = p.line_start + off + s.len() as u64; record_run(p, start, end, orig_start, orig_end) };
}
Span { start, end }
}

/// Consume a deferred intra-item blank-line gap on the innermost list item, returning its list.
pub(crate) fn take_pending_gap(p: &mut Blocks) -> Option<u64> {
if !p.path.is_empty() {
let top = p.path.len() as u64 - 1;
if let Frame::Item { list, item, pad, delim, content: ItemContent::PendingGap } = p.path[top as usize] {
p.path[top as usize] = Frame::Item { list, item, pad, delim, content: ItemContent::Defined };
return Some(list);
}
}
None
}

/// Reference definitions are legal only at the front of a paragraph, including
/// paragraphs inside a quote/list. Strip them before deciding setext precedence.
pub(crate) fn finish_para(p: &mut Blocks, end: u64, level: u64, refs: &mut RefBook) -> bool {
let mut st = p.start;
if st.wrapping_add(2) < end && p.text[st as usize] == b'[' {
let tv = &p.text[st as usize..end as usize];
let cb: u64 = rt::bytes::find_byte(tv, 1, tv.len() as u64, b']');
if cb.wrapping_add(1) < tv.len() as u64 && (tv[cb.wrapping_add(1) as usize] == b':' || tv[cb.wrapping_sub(1) as usize] == b'\\') {
st = st.wrapping_add(ref_prefix(tv, refs));
}
}
let mut en = end;
while en > st && md_is_ascii_space(p.text[en.wrapping_sub(1) as usize]) {
en = en.wrapping_sub(1);
}
let pending = take_pending_gap(p);
p.leaf = Leaf::Idle;
if en == st {
if matches!(pending, Some(_)) {
// Keep the blank line live for a following block or peer item (CommonMark ex. 317).
p.separated = true;
} else if st > p.start && !p.path.is_empty() {
let top = (p.path.len() as u64).wrapping_sub(1);
if let Frame::Item { list, item, pad, delim, .. } = p.path[top as usize] {
p.path[top as usize] = Frame::Item { list, item, pad, delim, content: ItemContent::Defined };
}
}
return false;
}
if let Some(list) = pending {
loosen(p, list);
}
if level != 0 {
p.events.push(Block::Heading { level, text: Span { start: st, end: en } });
if p.track_offsets {
let src_st: u64 = runs_map_span(&p.runs, Span { start: st, end: st }, p.line_start).start;
p.sources.push(Span { start: src_st, end: src_st.max(p.line_end) });
}
return true;
}
let parent = parent_list(p);
if matches!(parent, Some(..)) && !matches!(p.flavor, Flavor::CommonMark) && p.text[st as usize] == b'[' && !p.events.is_empty() {
let last = (p.events.len() as u64).wrapping_sub(1);
if let Block::Item { kind, position, .. } = p.events[last as usize] {
let (task, start) = strip_task_b(&p.text, st, en);
p.events[last as usize] = Block::Item { kind, position, task };
st = start;
}
}
let span = Span { start: st, end: en };
p.events.push(Block::Para { text: span, parent });
if p.track_offsets {
p.sources.push(runs_map_span(&p.runs, span, p.line_start));
}
true
}

pub(crate) fn close_leaf(p: &mut Blocks, refs: &mut RefBook) {
let text = Span { start: p.start, end: p.text.len() as u64 };
match p.leaf {
Leaf::Idle => {},
Leaf::Para(..) => {
let _ = finish_para(p, text.end, 0, refs);
},
Leaf::Indented(end) => { let ev = Block::Code { info: Span { start: 0, end: 0 }, text: Span { start: p.start, end } }; let start = p.leaf_src_start; let item_9__ = p.leaf_src_end; push_event_src(p, ev, start, item_9__) },
Leaf::Fence { info, .. } => { let ev = Block::Code { text, info }; let start = p.leaf_src_start; let end = p.leaf_src_end; push_event_src(p, ev, start, end) },
Leaf::Raw(..) => { let ev = Block::Raw(text); let start = p.leaf_src_start; let end = p.leaf_src_end; push_event_src(p, ev, start, end) },
Leaf::Table(layout) => { let ev = Block::Table { text, layout }; let start = p.leaf_src_start; let end = p.leaf_src_end; push_event_src(p, ev, start, end) },
}
p.leaf = Leaf::Idle;
}

#[inline]
pub(crate) fn code_line(p: &mut Blocks, s: &[u8], pos: Column) {
append_line(p, s, indent(s, pos, 4));
p.leaf = Leaf::Indented(p.text.len() as u64);
if p.track_offsets {
p.leaf_src_end = p.line_end;
}
}

pub(crate) fn begin_item(p: &mut Blocks, s: &[u8], pos: Column, first: Column, m: Marker, peer: bool) -> Column {
let after = Column { at: first.at.wrapping_add(m.width), col: first.col.wrapping_add(m.width), spare: 0 };
let mut body = indent(s, after, 5);
let mut pad = body.col.wrapping_sub(after.col);
if pad == 0 || pad > 4 || body.at == s.len() as u64 {
pad = 1;
body = indent(s, after, 1);
}
let mut item = p.events.len() as u64;
let mut list = item;
let mut kind = m.kind;
if peer {
let last = (p.path.len() as u64).wrapping_sub(1);
if let Frame::Item { list: prior, item: prev, .. } = p.path[last as usize] {
list = prior;
if let Block::Item { kind: ListKind::Ordered(start), .. } = p.events[prev as usize] {
kind = ListKind::Ordered(start.wrapping_add(1));
}
}
p.path.truncate(last as usize);
let mut close_end: u64 = 0;
if p.track_offsets {
let prev_idx: u64 = p.open_events[last as usize];
let open_sp: Span = p.sources[prev_idx as usize];
close_end = open_sp.end.max(p.last_content_end);
p.sources[prev_idx as usize] = Span { start: open_sp.start, end: close_end };
p.open_events.truncate(last as usize);
}
push_event_src(p, Block::EndItem, close_end, close_end);
if p.separated {
loosen(p, list);
}
item = p.events.len() as u64;
}
let position: ItemPosition = if peer {
ItemPosition::Next
} else {
ItemPosition::First(Fit::Tight)
};
{ let ev = Block::Item { kind, position, task: TaskState::None }; let start = p.line_start.wrapping_add(first.at); let end = p.line_end; push_event_src(p, ev, start, end) };
if p.track_offsets {
p.open_events.push(item);
}
p.path.push(Frame::Item { list, item, pad: after.col.wrapping_sub(pos.col).wrapping_add(pad) as u8, delim: m.delim, content: ItemContent::Empty });
body
}

pub(crate) fn begin_blocks(p: &mut Blocks, s: &[u8], start: Column, mark: Column, initial: Opening, peer: bool, ruled_out: &mut u64) {
let mut pos = start;
let mut first = mark;
let mut which = initial;
let mut sibling = peer;
// Avoid repeatedly copying the whole container stack as a chain of
// bullets opens. This is only a capacity hint; parse each marker below.
if let Opening::List(marker) = initial && matches!(marker.kind, ListKind::Bullet) {
let mut i = mark.at;
while i.wrapping_add(1) < s.len() as u64 && s[i as usize] == marker.delim && s[i.wrapping_add(1) as usize] == b' ' {
i = i.wrapping_add(2);
}
let count = i.wrapping_sub(mark.at) / 2;
if count > 1 {
buf_reserve(&mut p.path, count);
buf_reserve(&mut p.events, count.wrapping_add(2));
}
}
loop {
p.start = p.text.len() as u64;
match which {
Opening::Text => {
append_line(p, s, first);
p.leaf = Leaf::Para(p.start);
break;
},
Opening::Indented => {
if p.track_offsets {
p.leaf_src_start = col_src_start(p, pos);
}
code_line(p, s, pos);
break;
},
Opening::Rule => {
{ let item_12__ = p.line_start.wrapping_add(first.at); let end = p.line_end; push_event_src(p, Block::Rule, item_12__, end) };
break;
},
Opening::Heading(heading) => {
let text = store_text_at(p, &s[heading.st as usize..heading.en as usize], heading.st);
{ let ev = Block::Heading { level: heading.level, text }; let item_13__ = p.line_start.wrapping_add(first.at); let end = p.line_end; push_event_src(p, ev, item_13__, end) };
break;
},
Opening::Fence(fence) => {
let info = store_text_at(p, &s[fence.info.start as usize..fence.info.end as usize], fence.info.start);
if p.track_offsets {
p.leaf_src_start = p.line_start.wrapping_add(first.at);
p.leaf_src_end = p.line_end;
}
p.start = p.text.len() as u64;
p.leaf = Leaf::Fence { ch: fence.ch, count: fence.run, indent: first.col.wrapping_sub(pos.col), info };
break;
},
Opening::Raw(kind) => {
let raw_st: u64 = if p.track_offsets {
col_src_start(p, pos)
} else {
0
};
append_line(p, s, pos);
if raw_block_closes(kind, &s[first.at as usize..s.len()]) {
{ let ev = Block::Raw(Span { start: p.start, end: p.text.len() as u64 }); let end = p.line_end; push_event_src(p, ev, raw_st, end) };
} else {
if p.track_offsets {
p.leaf_src_start = raw_st;
p.leaf_src_end = p.line_end;
}
p.leaf = Leaf::Raw(kind);
}
break;
},
Opening::Quote => {
// One frame for a run of quotes. Each marker still consumes
// its own indentation and optional (possibly partial) tab.
let q_st: u64 = p.line_start.wrapping_add(first.at);
let mut count: u64 = 1;
pos = past_marker(s, first, 1);
loop {
let q = indent(s, pos, 3);
if q.spare > 0 || q.at == s.len() as u64 || s[q.at as usize] != b'>' {
break;
}
pos = past_marker(s, q, 1);
count = count.wrapping_add(1);
}
let q_idx: u64 = p.events.len() as u64;
{ let ev = Block::Quote(count); let end = p.line_end; push_event_src(p, ev, q_st, end) };
if p.track_offsets {
p.open_events.push(q_idx);
}
p.path.push(Frame::Quote { previous: p.quote_depth, count });
p.quote_depth = p.path.len() as u64;
},
Opening::List(marker) => {
pos = begin_item(p, s, pos, first, marker, sibling);
},
}
p.separated = false;
sibling = false;
first = skip_indent(s, pos);
if first.at == s.len() as u64 {
break;
}
which = if first.col.wrapping_sub(pos.col) < 4 && PLAIN_LINE_START[s[first.at as usize] as u64 as usize] != 0 {
Opening::Text
} else {
opening(s, pos, first, Position::Block, ruled_out)
};
}
p.separated = false;
if p.track_offsets {
p.last_content_end = p.line_end;
}
}

/// Return true when the open literal consumes the line, including a closing
/// fence. Trailing blanks in indented code only count if code resumes.
pub(crate) fn literal_line(p: &mut Blocks, s: &[u8], pos: Column, first: Column, refs: &mut RefBook) -> bool {
let blank = first.at == s.len() as u64;
match p.leaf {
Leaf::Fence { ch, count, indent: margin, .. } => {
if !blank && first.col - pos.col <= 3 && s[first.at as usize] == ch {
let n = run_len_b(s, first.at, s.len() as u64, ch);
if n >= count && blank_between_b(s, first.at + n, s.len() as u64) {
if p.track_offsets {
p.leaf_src_end = p.line_end;
p.last_content_end = p.line_end;
}
close_leaf(p, refs);
return true;
}
}
append_line(p, s, indent(s, pos, margin));
if p.track_offsets {
p.leaf_src_end = p.line_end;
p.last_content_end = p.line_end;
}
true
},
Leaf::Raw(kind) => {
if blank && matches!(kind, RawBlock::UntilBlank) {
return false;
}
append_line(p, s, pos);
if p.track_offsets {
p.leaf_src_end = p.line_end;
p.last_content_end = p.line_end;
}
if raw_block_closes(kind, &s[pos.at as usize..s.len()]) {
close_leaf(p, refs);
}
p.separated = blank;
true
},
Leaf::Indented(..) => {
if blank {
append_line(p, s, indent(s, pos, 4));
p.separated = true;
return true;
}
if first.col - pos.col < 4 {
return false;
}
code_line(p, s, pos);
if p.track_offsets {
p.last_content_end = p.line_end;
}
p.separated = false;
true
},
Leaf::Idle | Leaf::Para(..) | Leaf::Table(..) => false,
}
}

/// A delimiter row can promote the previous line to a table header, even
/// immediately after prose. Commit the split only once every column matches.
pub(crate) fn may_table(p: &mut Blocks, last: u64, line: &[u8], line_off: u64, sc: &mut Inlines) -> bool {
if matches!(p.flavor, Flavor::CommonMark) || (last != p.start && !matches!(p.flavor, Flavor::Gfm)) {
return false;
}
if line[0] != b'|' && line[0] != b'-' && line[0] != b':' {
return false;
}
let header = &p.text[last as usize..p.text.len() - 1];
if rt::bytes::find_byte(header, 0, header.len() as u64, b'|') == header.len() as u64 {
return false;
}
split_row_spans(header, 0, header.len() as u64, &mut sc.rspans);
if sc.rspans.len() == 1 && !has_unescaped_pipe_b(header, 0, header.len() as u64) {
return false;
}
split_row_spans(line, 0, line.len() as u64, &mut sc.dspans);
if sc.rspans.len() != sc.dspans.len() {
return false;
}
let start = p.columns.len() as u64;
for i in 0..sc.dspans.len() as u64 {
let span = sc.dspans[i as usize];
let Some(align) = align_of_b(line, span.start, span.end) else {
p.columns.truncate(start as usize);
return false;
};
p.columns.push(TableColumn { cell: sc.rspans[i as usize], align });
}
if let Some(list) = take_pending_gap(p) {
loosen(p, list);
}
if last != p.start {
let _ = finish_para(p, last, 0, &mut sc.inl.refs);
p.start = last;
}
append_line_at(p, line, Column { at: 0, col: 0, spare: 0 }, line_off);
if p.track_offsets {
p.leaf_src_start = runs_map_span(&p.runs, Span { start: last, end: last }, p.line_start).start;
p.leaf_src_end = p.line_end;
p.last_content_end = p.line_end;
}
let layout = TableLayout { start, end: p.columns.len() as u64, body: p.text.len() as u64 - last };
p.leaf = Leaf::Table(layout);
true
}

/// Missing markers may continue only an open paragraph. At a root boundary
/// return the pending opener, so the old block can be emitted before starting
/// the new one, even without a blank line between them.
#[derive(Clone, Debug)]
pub(crate) struct Root {
pub(crate) first: Column,
pub(crate) open: Opening,
pub(crate) ruled_out: u64,
}

pub(crate) fn scan_line(p: &mut Blocks, s: &[u8], sc: &mut Inlines) -> Option<Root> {
let mut pos = Column { at: 0, col: 0, spare: 0 };
if p.first_line {
p.first_line = false;
if s.len() >= 3 && s[0] == 0xef && s[1] == 0xbb && s[2] == 0xbf {
pos.at = 3;
}
}
let (matched, keep) = match_path(p, s, &mut pos);
let full = matched == p.path.len() as u64;
let first = skip_indent(s, pos);
if full && matches!(p.leaf, Leaf::Fence { .. } | Leaf::Raw(..) | Leaf::Indented(..)) && literal_line(p, s, pos, first, &mut sc.inl.refs) {
return None;
}
if first.at == s.len() as u64 {
if !matches!(p.leaf, Leaf::Idle) {
close_leaf(p, &mut sc.inl.refs);
}
if p.path.len() as u64 > matched {
close_path(p, matched, keep);
}
if p.track_offsets {
for i in 0u64..p.quote_depth {
let idx: u64 = p.open_events[i as usize];
let sp: Span = p.sources[idx as usize];
p.sources[idx as usize] = Span { start: sp.start, end: sp.end.max(p.line_end) };
}
}
p.separated = matches!(parent_list(p), Some(..));
return None;
}
let at = first.at;
if full && let Leaf::Para(last) = p.leaf && first.col.wrapping_sub(pos.col) <= 3 {
let ch = s[at as usize];
if (ch == b'|' || ch == b'-' || ch == b':') && may_table(p, last, &s[at as usize..s.len()], at, sc) {
return None;
}
if ch == b'=' || ch == b'-' {
let level = setext_level_b(s, at);
if level > 0 {
let end = p.text.len() as u64;
if !finish_para(p, end, level, &mut sc.inl.refs) {
if p.separated && let Some(list) = parent_list(p) {
loosen(p, list);
p.separated = false;
}
p.start = p.text.len() as u64;
if level == 2 && run_len_b(s, at, s.len() as u64, b'-') >= 3 {
{ let start = p.line_start.wrapping_add(at); let item_17__ = p.line_end; push_event_src(p, Block::Rule, start, item_17__) };
} else {
// Definitions alone leave a non-rule underline as paragraph text.
append_line(p, s, first);
p.leaf = Leaf::Para(p.start);
}
}
if p.track_offsets {
p.last_content_end = p.line_end;
}
return None;
}
}
}
let mut ruled_out: u64 = 0;
let para = matches!(p.leaf, Leaf::Para(..));
let open: Opening = if first.col.wrapping_sub(pos.col) < 4 && PLAIN_LINE_START[s[at as usize] as u64 as usize] != 0 {
Opening::Text
} else if first.col.wrapping_sub(pos.col) < 4 && (s[at as usize] == b'-' || s[at as usize] == b'*' || s[at as usize] == b'+') && at.wrapping_add(2) < s.len() as u64 && s[at.wrapping_add(1) as usize] == b' ' && s[at.wrapping_add(2) as usize] != s[at as usize] && !is_space(s[at.wrapping_add(2) as usize]) {
Opening::List(Marker { kind: ListKind::Bullet, delim: s[at as usize], width: 1 })
} else {
let context: Position = if !para {
Position::Block
} else if full {
Position::Continuation
} else {
Position::Lazy
};
opening(s, pos, first, context, &mut ruled_out)
};
if para && matches!(open, Opening::Text) {
let last = p.text.len() as u64;
append_line(p, s, first);
if p.track_offsets {
p.last_content_end = p.line_end;
}
p.leaf = Leaf::Para(last);
return None;
}
if full && matches!(p.leaf, Leaf::Table(..)) && matches!(open, Opening::Text) {
if matches!(p.flavor, Flavor::Gfm) || has_unescaped_pipe_b(s, at, s.len() as u64) {
append_line(p, s, first);
if p.track_offsets {
p.leaf_src_end = p.line_end;
p.last_content_end = p.line_end;
}
return None;
}
}
if !matches!(p.leaf, Leaf::Idle) {
close_leaf(p, &mut sc.inl.refs);
}
let mut peer = false;
if !full && let Opening::List(marker) = open && let Frame::Item { delim, .. } = p.path[matched as usize] {
peer = marker.delim == delim;
}
let target = if peer {
matched.wrapping_add(1)
} else {
matched
};
if p.path.len() as u64 > target {
close_path(p, target, keep);
}
if p.path.is_empty() && !p.events.is_empty() {
return Some(Root { first, open, ruled_out });
}
if !peer && p.separated && !p.path.is_empty() {
let top = (p.path.len() as u64).wrapping_sub(1);
if let Frame::Item { list, item, pad, delim, .. } = p.path[top as usize] && item.wrapping_add(1) < p.events.len() as u64 {
if matches!(open, Opening::Text) && s[at as usize] == b'[' {
// Defer loosening until the paragraph finishes so a pure refdef stays tight.
p.path[top as usize] = Frame::Item { list, item, pad, delim, content: ItemContent::PendingGap };
} else {
loosen(p, list);
}
}
}
begin_blocks(p, s, pos, first, open, peer, &mut ruled_out);
None
}
