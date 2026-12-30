//! `pkg/md/block.blood`.
use crate::*;

/// Whether a list is tight (item paragraphs written inline) or loose (each in a `<p>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
Tight,
Loose,
}
rt::shown_piece!(Fit);
impl std::fmt::Display for Fit {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Fit::Tight => f.write_str("Fit.Tight"),
Fit::Loose => f.write_str("Fit.Loose"),
}
}
}

/// A pipe table column's alignment, from its delimiter cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
None,
Left,
Right,
Center,
}
rt::shown_piece!(Align);
impl std::fmt::Display for Align {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Align::None => f.write_str("Align.None"),
Align::Left => f.write_str("Align.Left"),
Align::Right => f.write_str("Align.Right"),
Align::Center => f.write_str("Align.Center"),
}
}
}

/// Half-open byte span `[start, end)` into a batch or table text slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
pub start: u64,
pub end: u64,
}
rt::shown_piece!(Span);
impl std::fmt::Display for Span {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Span {{ start: {}, end: {} }}", self.start, self.end)
}
}

impl Span {
/// Byte length of `span` (0 when `span.start >= span.end`).
#[inline(always)]
pub fn len(self) -> u64 {
if self.end >= self.start {
self.end - self.start
} else {
0
}
}
}

impl Span {
/// True when `span` covers zero bytes.
#[inline(always)]
pub fn is_empty(self) -> bool {
self.start >= self.end
}
}

impl Span {
/// Borrow `data[span.start..span.end]`, returning an empty slice if `span` is out of bounds.
#[inline(always)]
pub fn slice(self, data: &[u8]) -> &[u8] {
if self.start <= self.end && self.end <= data.len() as u64 {
&data[self.start as usize..self.end as usize]
} else {
&data[..0]
}
}
}

/// Optional GFM task list checkbox marker on a list item (`[ ]` or `[x]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskState {
None,
Unchecked,
Checked,
}
rt::shown_piece!(TaskState);
impl std::fmt::Display for TaskState {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
TaskState::None => f.write_str("TaskState.None"),
TaskState::Unchecked => f.write_str("TaskState.Unchecked"),
TaskState::Checked => f.write_str("TaskState.Checked"),
}
}
}

/// One source line: `at` and `end` bound its text without the line feed (a CR before one is
/// dropped), and `next` starts the line after it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Line {
pub(crate) at: u64,
pub(crate) end: u64,
pub(crate) next: u64,
}

/// Opening fence metadata without allocating the info string.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FenceSpan {
pub(crate) ch: u8,
pub(crate) run: u64,
pub(crate) info: Span,
}

/// Opening ATX heading metadata without allocating the heading string.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AtxSpan {
pub(crate) level: u64,
pub(crate) st: u64,
pub(crate) en: u64,
}

/// Whether a list marker starts an unordered bullet list or an ordered list with a start number.
/// For subsequent items in an ordered list, `start` carries that item's incremented ordinal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKind {
Bullet,
Ordered(u64),
}
rt::shown_piece!(ListKind);
impl std::fmt::Display for ListKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ListKind::Bullet => f.write_str("ListKind.Bullet"),
ListKind::Ordered(v0) => write!(f, "ListKind.Ordered {{ start: {} }}", v0),
}
}
}

/// The header is parsed once. `cell` indexes the enclosing table's `text` slice; the matching
/// delimiter supplies its alignment. Pass `cell.slice(table_text)` to `Inlines.parse_cell` so
/// escaped `\|` markers are unescaped before inline parsing. A `TableLayout` indexes a batch's
/// `columns` slice, and `body` is the byte offset of the first body row inside that table's `text`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableColumn {
pub cell: Span,
pub align: Align,
}
rt::shown_piece!(TableColumn);
impl std::fmt::Display for TableColumn {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "TableColumn {{ cell: {}, align: {} }}", self.cell, self.align)
}
}

/// Column slice bounds and body offset for a `Block.Table` event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableLayout {
pub start: u64,
pub end: u64,
pub body: u64,
}
rt::shown_piece!(TableLayout);
impl std::fmt::Display for TableLayout {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "TableLayout {{ start: {}, end: {}, body: {} }}", self.start, self.end, self.body)
}
}

/// Reusable inline and table scratch buffers plus accumulated link reference definitions.
/// Passed to `EventStream` batch callbacks so callers can parse inline content via `Inlines.parse`
/// (or `Inlines.parse_cell` for table cells) without re-allocating scratch arenas or losing
/// document-scoped reference links.
#[derive(Clone, Debug)]
pub struct Inlines {
pub(crate) inl: InlScratch,
pub(crate) cell_buf: Vec<u8>,
pub(crate) cell_unesc: Vec<u8>,
pub(crate) dspans: Vec<Span>,
pub(crate) rspans: Vec<Span>,
}

pub(crate) fn block_scratch_new() -> Inlines {
Inlines { inl: inl_scratch_new(), cell_buf: Vec::with_capacity(0), cell_unesc: Vec::with_capacity(0), dspans: Vec::new(), rspans: Vec::new() }
}

#[inline]
pub(crate) fn line_at_b(s: &[u8], at: u64) -> Line {
let n: u64 = s.len() as u64;
let nl: u64 = rt::bytes::find_byte(s, at, n, 10);
let end: u64 = if nl > at && s[nl.wrapping_sub(1) as usize] == b'\r' {
nl.wrapping_sub(1)
} else {
nl
};
Line { at, end, next: if nl < n {
nl.wrapping_add(1)
} else {
n
} }
}

#[inline(always)]
pub(crate) fn is_space(b: u8) -> bool {
b == b' ' || b == b'\t'
}

#[inline]
pub(crate) fn after_spaces(s: &[u8], from: u64) -> u64 {
let mut i = from;
while i < s.len() as u64 && is_space(s[i as usize]) {
i += 1;
}
i
}

#[inline(always)]
pub(crate) fn blank_between_b(s: &[u8], from: u64, to: u64) -> bool {
let mut i: u64 = from;
while i < to {
if !is_space(s[i as usize]) {
return false;
}
i = i.wrapping_add(1);
}
true
}

#[inline(always)]
pub(crate) fn run_len_b(s: &[u8], from: u64, to: u64, ch: u8) -> u64 {
let mut i: u64 = from;
while i < to && s[i as usize] == ch {
i = i.wrapping_add(1);
}
i.wrapping_sub(from)
}

/// Both renderers pad ragged rows to the header width, up to a cumulative
/// allowance for synthetic cells. A wide header followed by many one-cell
/// rows must not expand to the product of rows and columns.
#[inline]
pub(crate) fn row_width(cols: u64, present: u64, through: u64, padded: &mut u64) -> u64 {
if present >= cols {
return cols;
}
let missing = cols - present;
if *padded + missing > 1024 + (through >> 3) {
return present;
}
*padded += missing;
cols
}

/// Openers receive the first non-space offset. Only the container scanner
/// interprets indentation (in columns, not bytes).
#[inline]
pub(crate) fn fence_open_b(s: &[u8], at: u64) -> Option<FenceSpan> {
let ch = s[at as usize];
let run = run_len_b(s, at, s.len() as u64, ch);
if run < 3 {
return None;
}
let st = at + run;
if ch == b'`' && rt::bytes::find_byte(s, st, s.len() as u64, b'`') < s.len() as u64 {
return None;
}
Some(FenceSpan { ch, run, info: Span { start: st, end: s.len() as u64 } })
}

#[inline]
pub(crate) fn atx_open_b(s: &[u8], at: u64) -> Option<AtxSpan> {
let level = run_len_b(s, at, s.len() as u64, b'#');
if level > 6 {
return None;
}
let after = at + level;
if after < s.len() as u64 && !is_space(s[after as usize]) {
return None;
}
let st = after_spaces(s, after);
let mut en = s.len() as u64;
while en > st && is_space(s[(en - 1) as usize]) {
en -= 1;
}
let mut k = en;
while k > st && s[(k - 1) as usize] == b'#' {
k -= 1;
}
if k == st || is_space(s[(k - 1) as usize]) {
en = k;
while en > st && is_space(s[(en - 1) as usize]) {
en -= 1;
}
}
Some(AtxSpan { level, st, en })
}

/// Only called for a prospective `=` or `-` underline.
#[inline]
pub(crate) fn setext_level_b(s: &[u8], at: u64) -> u64 {
let end = at + run_len_b(s, at, s.len() as u64, s[at as usize]);
if !blank_between_b(s, end, s.len() as u64) {
return 0;
}
if s[at as usize] == b'=' {
1
} else {
2
}
}

#[inline]
pub(crate) fn digit_run_b(s: &[u8], from: u64, to: u64) -> u64 {
let mut i: u64 = from;
while i < to && s[i as usize].is_ascii_digit() {
i = i.wrapping_add(1);
}
i.wrapping_sub(from)
}

#[inline]
pub(crate) fn parse_small_u64_b(s: &[u8], from: u64, to: u64) -> u64 {
let mut v: u64 = 0;
for i in from..to {
v = v.wrapping_mul(10).wrapping_add(s[i as usize].wrapping_sub(48) as u64);
}
v
}

#[inline]
pub(crate) fn strip_task_b(s: &[u8], st: u64, en: u64) -> (TaskState, u64) {
if en - st >= 4 && s[st as usize] == b'[' && (s[(st + 1) as usize] == b' ' || s[(st + 1) as usize] == 120 || s[(st + 1) as usize] == 88) && s[(st + 2) as usize] == b']' && is_space(s[(st + 3) as usize]) {
let state: TaskState = if s[(st + 1) as usize] != b' ' {
TaskState::Checked
} else {
TaskState::Unchecked
};
(state, st + 4)
} else {
(TaskState::None, st)
}
}

/// Whether the backslash run before `i` makes it escaped.
#[inline(always)]
pub(crate) fn escaped_at_b(s: &[u8], i: u64) -> bool {
let mut n: u64 = 0;
let mut k: u64 = i;
while k > 0 && s[k.wrapping_sub(1) as usize] == b'\\' {
n = n.wrapping_add(1);
k = k.wrapping_sub(1);
}
(n & 1) == 1
}

/// Next unescaped `|` in `s[from..en]` outside matched backtick code spans (anchored at `base`),
/// or `en` when none exists. Uses the SIMD single-byte scan when `has_ticks` is false and falls
/// back lazily to an O(N) backtick table otherwise.
#[inline]
pub(crate) fn next_row_pipe(s: &[u8], base: u64, from: u64, en: u64, has_ticks: bool, may_escape: bool, ticks: &mut LazyVec) -> u64 {
let mut i: u64 = from;
while i < en {
let hit: u64 = if has_ticks {
rt::bytes::find_byte2(s, i, en, 124, 96)
} else {
rt::bytes::find_byte(s, i, en, 124)
};
if hit >= en {
return en;
}
if has_ticks && s[hit as usize] == 96 {
if may_escape && escaped_at_b(s, hit) {
i = hit.wrapping_add(1);
} else {
let nticks: u64 = run_len_b(s, hit, en, 96);
i = match lazy_find_tick_in(ticks, &s[base as usize..en as usize], hit.wrapping_sub(base), nticks) {
Some(rel) => base.wrapping_add(rel).wrapping_add(nticks),
None => hit.wrapping_add(nticks),
};
}
} else if !may_escape || !escaped_at_b(s, hit) {
return hit;
} else {
i = hit.wrapping_add(1);
}
}
en
}

/// Whether `s[from..to]` contains an unescaped `|` outside matched backtick code spans.
#[inline]
pub(crate) fn has_unescaped_pipe_b(s: &[u8], from: u64, to: u64) -> bool {
let has_ticks: bool = rt::bytes::find_byte(s, from, to, 96) < to;
let mut ticks: LazyVec = LazyVec::Direct;
next_row_pipe(s, from, from, to, has_ticks, true, &mut ticks) < to
}

/// Replaces unescaped `\|` with `|` inside `s[from..to]` into `dst`.
pub(crate) fn unescape_pipes_into(dst: &mut Vec<u8>, s: &[u8], from: u64, to: u64) {
let mut seg: u64 = from;
let mut i: u64 = from;
while i < to {
let hit: u64 = rt::bytes::find_byte(s, i, to, 124);
if hit >= to {
break;
}
if escaped_at_b(s, hit) && hit > from {
dst.extend_from_slice(&s[seg as usize..hit.wrapping_sub(1) as usize]);
dst.push(124);
seg = hit.wrapping_add(1);
}
i = hit.wrapping_add(1);
}
if seg < to {
dst.extend_from_slice(&s[seg as usize..to as usize]);
}
}

#[inline(always)]
pub(crate) fn push_trimmed_span(s: &[u8], seg: u64, end: u64, out: &mut Vec<Span>) {
let mut cs: u64 = seg;
let mut ce: u64 = end;
if cs < ce && s[cs as usize] == b' ' {
cs = cs.wrapping_add(1);
}
if cs < ce && s[cs as usize] <= 32 {
while cs < ce && md_is_ascii_space(s[cs as usize]) {
cs = cs.wrapping_add(1);
}
}
if ce > cs && s[ce.wrapping_sub(1) as usize] == b' ' {
ce = ce.wrapping_sub(1);
}
if ce > cs && s[ce.wrapping_sub(1) as usize] <= 32 {
while ce > cs && md_is_ascii_space(s[ce.wrapping_sub(1) as usize]) {
ce = ce.wrapping_sub(1);
}
}
out.push(Span { start: cs, end: ce });
}

/// Splits row `s[from..to]` into trimmed byte spans inside `s` without allocating strings,
/// keeping `|` inside matched backtick code spans together with its cell.
/// Scans 32 bytes at a time for `|` and `` ` ``; handles matched single-backtick spans inline
/// and only falls back to `next_row_pipe` / `LazyVec` on multi-backtick or unmatched runs.
pub(crate) fn split_row_spans_ex(s: &[u8], from: u64, to: u64, may_escape: bool, out: &mut Vec<Span>) {
out.clear();
let mut st: u64 = from;
let mut en: u64 = to;
while st < en && is_space(s[st as usize]) {
st = st.wrapping_add(1);
}
while en > st && is_space(s[en.wrapping_sub(1) as usize]) {
en = en.wrapping_sub(1);
}
if st < en && s[st as usize] == 124 {
st = st.wrapping_add(1);
}
if en > st && s[en.wrapping_sub(1) as usize] == 124 && (!may_escape || !escaped_at_b(s, en.wrapping_sub(1))) {
en = en.wrapping_sub(1);
}
let sub = &s[..en as usize];
let mut fallback: bool = false;
let pipe_v = U8x32::splat(124);
let tick_v = U8x32::splat(96);
let mut seg: u64 = st;
let mut p: u64 = st;
let mut skip_to: u64 = st;
if en >= 32 {
let lim32: u64 = en.wrapping_sub(32);
while p <= lim32 {
let v = U8x32::load(sub, p as usize);
let mut m: u64 = (v.eq(pipe_v) | v.eq(tick_v)).bitmask() as u64;
while m != 0 {
let hit: u64 = p.wrapping_add(m.trailing_zeros() as u64);
m = m & m.wrapping_sub(1);
if hit < skip_to {
continue;
}
if sub[hit as usize] == 124 {
if !may_escape || hit == 0 || sub[hit.wrapping_sub(1) as usize] != b'\\' || !escaped_at_b(sub, hit) {
push_trimmed_span(sub, seg, hit, out);
seg = hit.wrapping_add(1);
}
} else {
if may_escape && hit > 0 && sub[hit.wrapping_sub(1) as usize] == b'\\' && escaped_at_b(sub, hit) {
continue;
}
if hit.wrapping_add(1) >= en || sub[hit.wrapping_add(1) as usize] == 96 {
fallback = true;
break;
}
let mut j: u64 = hit.wrapping_add(1);
while j < en && sub[j as usize] != 96 {
j = j.wrapping_add(1);
}
if j >= en || (j.wrapping_add(1) < en && sub[j.wrapping_add(1) as usize] == 96) {
fallback = true;
break;
}
skip_to = j.wrapping_add(1);
}
}
if fallback {
break;
}
p = p.wrapping_add(32);
if skip_to > p {
p = skip_to;
}
}
}
if !fallback {
while p < en {
let b: u8 = sub[p as usize];
if b == 124 {
if !may_escape || p == 0 || sub[p.wrapping_sub(1) as usize] != b'\\' || !escaped_at_b(sub, p) {
push_trimmed_span(sub, seg, p, out);
seg = p.wrapping_add(1);
}
p = p.wrapping_add(1);
} else if b == 96 {
if may_escape && p > 0 && sub[p.wrapping_sub(1) as usize] == b'\\' && escaped_at_b(sub, p) {
p = p.wrapping_add(1);
} else if p.wrapping_add(1) >= en || sub[p.wrapping_add(1) as usize] == 96 {
fallback = true;
break;
} else {
let mut j: u64 = p.wrapping_add(1);
while j < en && sub[j as usize] != 96 {
j = j.wrapping_add(1);
}
if j >= en || (j.wrapping_add(1) < en && sub[j.wrapping_add(1) as usize] == 96) {
fallback = true;
break;
}
p = j.wrapping_add(1);
}
} else {
p = p.wrapping_add(1);
}
}
}
if fallback {
let mut ticks: LazyVec = LazyVec::Direct;
let mut scan_from: u64 = seg;
while scan_from < en {
let hit: u64 = next_row_pipe(s, st, scan_from, en, true, may_escape, &mut ticks);
if hit >= en {
break;
}
push_trimmed_span(s, scan_from, hit, out);
scan_from = hit.wrapping_add(1);
}
push_trimmed_span(s, scan_from, en, out);
return;
}
push_trimmed_span(s, seg, en, out);
}

pub(crate) fn split_row_spans(s: &[u8], from: u64, to: u64, out: &mut Vec<Span>) {
split_row_spans_ex(s, from, to, true, out);
}

/// Split one pipe-table row line into trimmed cell spans indexing `row`, clearing `out` first.
/// Pipes inside matched backtick code spans and escaped `\|` sequences stay within their cell;
/// pass each sliced header or body cell to `Inlines.parse_cell` to unescape `\|` before parsing
/// its inline content (including inside code spans).
pub fn split_table_row(row: &[u8], out: &mut Vec<Span>) {
split_row_spans(row, 0, row.len() as u64, out);
}

#[inline]
pub(crate) fn align_of_b(s: &[u8], from: u64, to: u64) -> Option<Align> {
let mut st: u64 = from;
let mut en: u64 = to;
while st < en && md_is_ascii_space(s[st as usize]) {
st = st.wrapping_add(1);
}
while en > st && md_is_ascii_space(s[en.wrapping_sub(1) as usize]) {
en = en.wrapping_sub(1);
}
if st >= en {
return None;
}
let left: bool = s[st as usize] == b':';
if left {
st = st.wrapping_add(1);
}
let right: bool = en > st && s[en.wrapping_sub(1) as usize] == b':';
if right {
en = en.wrapping_sub(1);
}
if en <= st {
return None;
}
for i in st..en {
if s[i as usize] != b'-' {
return None;
}
}
Some(if left && right {
Align::Center
} else if right {
Align::Right
} else if left {
Align::Left
} else {
Align::None
})
}
