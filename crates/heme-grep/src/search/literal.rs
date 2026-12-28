//! `apps/bgrep/search/literal.blood`.
use crate::*;

/// Monomorphized match consumer shared by every literal, alternation, and regex scanner.
/// [[CountSink]] counts matched lines in a register with zero heap allocation, skipping
/// `line_begin` and newline counting; [[CollectSink]] lazily counts lines and records [[LineMatch]].
pub trait MatchSink {
fn on_span(&mut self, data: &[u8], at: u64, end: u64, spans: bool, limit: Option<u64>) -> u64;
fn on_empty(&mut self, data: &[u8], spans: bool, byte_mode: bool, limit: Option<u64>);
fn on_regex_line(&mut self, data: &[u8], start: u64, line_end: u64, m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, anchor: &Option<AnchorWindow>, flags: MatchFlags, limit: Option<u64>) -> bool;
fn on_regex_tail(&mut self, data: &[u8], from: u64, p: u64, line_end: u64, m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, flags: MatchFlags, limit: Option<u64>) -> bool;
}

/// Inline newline finder: slices `data[from..to]` upfront to drop per-chunk bounds checks,
/// scans 32-byte AVX2 chunks, and finishes short tails with one overlapping 32-byte load.
#[inline(always)]
pub(crate) fn find_nl_in(data: &[u8], from: u64, to: u64) -> u64 {
if from >= to || to > data.len() as u64 {
return to;
}
let s = &data[from as usize..to as usize];
let len: u64 = s.len() as u64;
let mut at: u64 = 0;
let vnl: U8x32 = U8x32::splat(NL);
while len.wrapping_sub(at) >= 32 {
let m: u32 = U8x32::load(s, at as usize).eq(vnl).bitmask();
if m != 0 {
return from.wrapping_add(at).wrapping_add((m as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
if at < len {
if len >= 32 {
let base: u64 = len.wrapping_sub(32);
let m: u64 = U8x32::load(s, base as usize).eq(vnl).bitmask() as u64;
let bits: u64 = m.wrapping_shr(at.wrapping_sub(base) as u32);
if bits != 0 {
return from.wrapping_add(at).wrapping_add(bits.trailing_zeros() as u64);
}
return to;
} else if to >= 32 {
let base: u64 = to.wrapping_sub(32);
let m: u64 = U8x32::load(data, base as usize).eq(vnl).bitmask() as u64;
let bits: u64 = m.wrapping_shr(from.wrapping_add(at).wrapping_sub(base) as u32);
if bits != 0 {
return from.wrapping_add(at).wrapping_add(bits.trailing_zeros() as u64);
}
return to;
}
while at < len {
if s[at as usize] == NL {
return from.wrapping_add(at);
}
at = at.wrapping_add(1);
}
}
to
}

/// Inline newline counter between two byte offsets: slices `data[from..to]` upfront to drop the
/// SCEV bounds-check prologue, packs paired 32-byte AVX2 masks into one 64-bit `popcnt`, and
/// finishes short tails with one masked overlapping 32-byte load.
#[inline(always)]
pub(crate) fn count_nl_between(data: &[u8], from: u64, to: u64) -> u64 {
if from >= to || to > data.len() as u64 {
return 0;
}
let s = &data[from as usize..to as usize];
let len: u64 = s.len() as u64;
if len >= 8192 {
return count_byte_avx2(s, NL);
}
let mut at: u64 = 0;
let mut n: u64 = 0;
let vnl: U8x32 = U8x32::splat(NL);
if len >= 64 {
let limit64: u64 = len.wrapping_sub(64);
while at <= limit64 {
let w0_: &[_; 64] = rt::window(s, at);
let m0: u32 = U8x32::load(w0_, 0).eq(vnl).bitmask();
let m1: u32 = U8x32::load(w0_, 32).eq(vnl).bitmask();
n = n.wrapping_add((m0 as u64 | ((m1 as u64) << 32u64)).count_ones() as u64);
at = at.wrapping_add(64);
}
}
while len.wrapping_sub(at) >= 32 {
let m: u32 = U8x32::load(s, at as usize).eq(vnl).bitmask();
n = n.wrapping_add(m.count_ones() as u32 as u64);
at = at.wrapping_add(32);
}
if at < len {
if len >= 32 {
let base: u64 = len.wrapping_sub(32);
let m: u64 = U8x32::load(s, base as usize).eq(vnl).bitmask() as u64;
n = n.wrapping_add(m.wrapping_shr(at.wrapping_sub(base) as u32).count_ones() as u64);
} else if to >= 32 {
let base: u64 = to.wrapping_sub(32);
let m: u64 = U8x32::load(data, base as usize).eq(vnl).bitmask() as u64;
n = n.wrapping_add(m.wrapping_shr(from.wrapping_add(at).wrapping_sub(base) as u32).count_ones() as u64);
} else {
while at < len {
if s[at as usize] == NL {
n = n.wrapping_add(1);
}
at = at.wrapping_add(1);
}
}
}
n
}

/// Zero-allocation line counter for `-c` (without `-o`), `-l`, and `-q`.
#[derive(Clone, Copy, Debug)]
pub struct CountSink {
pub count: u64,
}

impl MatchSink for CountSink {
#[inline]
fn on_span(&mut self, data: &[u8], _at: u64, end: u64, _spans: bool, limit: Option<u64>) -> u64 {
self.count = self.count + 1;
if reached_limit(self.count, limit) {
return data.len() as u64;
}
let line_end: u64 = find_nl_in(data, end, data.len() as u64);
if line_end >= data.len() as u64 {
data.len() as u64
} else {
line_end + 1
}
}
fn on_empty(&mut self, data: &[u8], _spans: bool, _byte_mode: bool, limit: Option<u64>) {
self.count = self.count + clamp_limit(count_lines(data), limit);
}
#[inline]
fn on_regex_line(&mut self, data: &[u8], start: u64, line_end: u64, m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, anchor: &Option<AnchorWindow>, flags: MatchFlags, limit: Option<u64>) -> bool {
let te: u64 = crlf_text_end(data, start, line_end, flags.crlf);
if !regex_line_is_match_anchored(&data[start as usize..te as usize], m, ascii_m, anchor, flags.anchor_hit) {
return false;
}
self.count = self.count + 1;
reached_limit(self.count, limit)
}
#[inline]
fn on_regex_tail(&mut self, data: &[u8], _from: u64, p: u64, line_end: u64, m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, flags: MatchFlags, limit: Option<u64>) -> bool {
let te: u64 = crlf_text_end(data, p, line_end, flags.crlf);
if !regex_line_is_match(&data[p as usize..te as usize], m, ascii_m) {
return false;
}
self.count = self.count + 1;
reached_limit(self.count, limit)
}
}

/// Direct zero-allocation human line renderer (`path:line:text\n`) for plain mode without
/// color, `-o`, `-v`, `--json`, or context: writes matching lines while hot in L1 cache and
/// skips `count_byte(NL)` completely when `show_line` is false.
#[derive(Debug)]
pub struct HumanSink {
pub out: Bytes,
/// Owned, not `view [u8]`: a struct holding a view cannot be mutated through a `mut` parameter
/// (the BIR lender check kills the held loan), and it stays empty when `show_path` is false so
/// the plain single-file renderer allocates nothing.
pub path: Bytes,
/// Single-byte fast separator (avoids heap alloc on the common `":"` separator).
pub sep_byte: u8,
/// Multi-byte separator fallback (empty when `sep_byte != 0`).
pub sep: Bytes,
/// Whether the separator was appended to `path` (reused as the whole `path:sep` prefix).
pub path_sep_added: bool,
pub show_path: bool,
pub show_line: bool,
pub trim: bool,
pub counted_at: u64,
pub number: u64,
pub matched_lines: u64,
pub last_full_end: u64,
}

/// Formats unsigned decimal `x` (plus optional single-byte `sep` when `with_sep` is true)
/// without a stack-slice `memmove`: packs up to 8 output bytes into one little-endian `u64`
/// store (`push_u64_le` + `truncate`), falling back to `Bytes.push_u64` for larger values.
#[inline(always)]
pub(crate) fn push_u64_sep_direct(out: &mut Bytes, x: u64, sep: u8, with_sep: bool) {
let fast_cap: u64 = if with_sep {
10_000_000
} else {
100_000_000
};
if x < fast_cap {
let mut w: u64 = if with_sep {
sep as u64
} else {
0
};
let mut n: u64 = if with_sep {
1
} else {
0
};
let mut v: u64 = x;
loop {
let q: u64 = v / 10;
w = (w << 8u64) | 48u64.wrapping_add(v.wrapping_sub(q.wrapping_mul(10)));
n = n.wrapping_add(1);
if q == 0 {
break;
}
v = q;
}
let base: u64 = out.len() as u64;
rt::push_bytes(out, &w.to_le_bytes());
out.truncate(base.wrapping_add(n) as usize);
return;
}
rt::bytes::bytes_::push_u64(out, x);
if with_sep {
rt::push_byte(out, sep);
}
}

/// Formats unsigned decimal `x` straight into `out` without a stack-slice `memmove`.
#[inline]
pub(crate) fn push_u64_direct(out: &mut Bytes, x: u64) {
push_u64_sep_direct(out, x, 0, false);
}

#[inline]
pub(crate) fn push_sep(out: &mut Bytes, sep: &[u8]) {
if sep.len() == 1 {
rt::push_byte(out, sep[0]);
} else {
rt::push_bytes(out, sep);
}
}

/// The body of one printed line: `line` with `-o`'s leading whitespace trimmed by `trim`, and a
/// newline appended when the record had none. Shared by [[emit_human_line]] and the sinks that
/// write straight into their own buffer.
#[inline]
pub(crate) fn push_human_line_body(out: &mut Bytes, line: &[u8], trim: bool) {
if trim {
let body_end: u64 = if !line.is_empty() && line[line.len() - 1] == NL {
line.len() as u64 - 1
} else {
line.len() as u64
};
let mut start: u64 = 0;
while start < body_end && is_trim_ws(line[start as usize]) {
start += 1;
}
rt::push_bytes(out, &line[start as usize..line.len()]);
if line.is_empty() || line[line.len() - 1] != NL {
rt::push_byte(out, NL);
}
return;
}
rt::push_bytes(out, line);
if line.is_empty() || line[line.len() - 1] != NL {
rt::push_byte(out, NL);
}
}

#[inline]
pub(crate) fn emit_human_line(out: &mut Bytes, path: &[u8], sep: &[u8], show_path: bool, show_line: bool, number: u64, line: &[u8], trim: bool) {
if show_path {
rt::push_bytes(out, path);
push_sep(out, sep);
}
if show_line {
push_u64_direct(out, number);
push_sep(out, sep);
}
push_human_line_body(out, line, trim);
}

#[inline]
pub(crate) fn human_record(s: &mut HumanSink, data: &[u8], start: u64, line_end: u64, limit: Option<u64>) -> bool {
let mut line_no: u64 = s.number;
if s.show_line && start > s.counted_at {
line_no = line_no + count_nl_between(data, s.counted_at, start);
}
let full_end: u64 = if line_end < data.len() as u64 {
line_end + 1
} else {
line_end
};
if s.show_line {
s.counted_at = full_end;
s.number = if full_end > line_end {
line_no + 1
} else {
line_no
};
}
// Append the separator to the owned path once per file so every emitted line copies the
// whole `path:sep` prefix without re-branching on the separator.
if s.show_path && !s.path_sep_added {
s.path_sep_added = true;
if s.sep_byte != 0 {
rt::push_byte(&mut s.path, s.sep_byte);
} else {
let sep = &s.sep[..];
rt::push_bytes(&mut s.path, sep);
}
}
let line = &data[start as usize..full_end as usize];
if s.show_path {
rt::push_bytes(&mut s.out, &s.path);
}
if s.show_line {
if s.sep_byte != 0 {
{ let sep = s.sep_byte; push_u64_sep_direct(&mut s.out, line_no, sep, true) };
} else {
push_u64_direct(&mut s.out, line_no);
rt::push_bytes(&mut s.out, &s.sep);
}
}
if s.trim {
push_human_line_body(&mut s.out, line, true);
} else {
rt::push_bytes(&mut s.out, line);
if line_end >= data.len() as u64 {
rt::push_byte(&mut s.out, NL);
}
}
s.matched_lines = s.matched_lines + 1;
s.last_full_end = full_end;
reached_limit(s.matched_lines, limit)
}

impl MatchSink for HumanSink {
#[inline(always)]
fn on_span(&mut self, data: &[u8], at: u64, end: u64, _spans: bool, limit: Option<u64>) -> u64 {
let start: u64 = if at == self.last_full_end {
at
} else {
line_begin(data, at)
};
let line_end: u64 = find_nl_in(data, end, data.len() as u64);
if !self.show_line && !self.show_path && !self.trim {
let full_end: u64 = if line_end < data.len() as u64 {
line_end + 1
} else {
line_end
};
rt::push_bytes(&mut self.out, &data[start as usize..full_end as usize]);
if line_end >= data.len() as u64 {
rt::push_byte(&mut self.out, NL);
}
self.matched_lines += 1;
self.last_full_end = full_end;
return if reached_limit(self.matched_lines, limit) || line_end >= data.len() as u64 {
data.len() as u64
} else {
full_end
};
}
if human_record(self, data, start, line_end, limit) || line_end >= data.len() as u64 {
data.len() as u64
} else {
line_end + 1
}
}
fn on_empty(&mut self, data: &[u8], _spans: bool, _byte_mode: bool, limit: Option<u64>) {
if budget_spent(limit) {
return;
}
let mut at: u64 = 0;
while at < data.len() as u64 {
let end: u64 = find_nl_in(data, at, data.len() as u64);
let full_end: u64 = if end < data.len() as u64 {
end + 1
} else {
end
};
if self.show_path {
let shown = &self.path[..];
rt::push_bytes(&mut self.out, shown);
if self.sep_byte != 0 {
rt::push_byte(&mut self.out, self.sep_byte);
} else {
let sep = &self.sep[..];
rt::push_bytes(&mut self.out, sep);
}
}
if self.show_line {
{ let x = self.number; push_u64_direct(&mut self.out, x) };
if self.sep_byte != 0 {
rt::push_byte(&mut self.out, self.sep_byte);
} else {
let sep = &self.sep[..];
rt::push_bytes(&mut self.out, sep);
}
}
let line = &data[at as usize..full_end as usize];
{ let trim = self.trim; push_human_line_body(&mut self.out, line, trim) };
self.matched_lines = self.matched_lines + 1;
self.last_full_end = full_end;
if self.show_line {
self.counted_at = full_end;
if full_end > end {
self.number = self.number + 1;
}
}
if reached_limit(self.matched_lines, limit) || (full_end == end && end == data.len() as u64) {
break;
}
at = full_end;
}
}
#[inline]
fn on_regex_line(&mut self, data: &[u8], start: u64, line_end: u64, m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, anchor: &Option<AnchorWindow>, flags: MatchFlags, limit: Option<u64>) -> bool {
let te: u64 = crlf_text_end(data, start, line_end, flags.crlf);
if !regex_line_is_match_anchored(&data[start as usize..te as usize], m, ascii_m, anchor, flags.anchor_hit) {
return false;
}
human_record(self, data, start, line_end, limit)
}
#[inline]
fn on_regex_tail(&mut self, data: &[u8], from: u64, p: u64, line_end: u64, m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, flags: MatchFlags, limit: Option<u64>) -> bool {
let te: u64 = crlf_text_end(data, p, line_end, flags.crlf);
if !regex_line_is_match(&data[p as usize..te as usize], m, ascii_m) {
return false;
}
let start: u64 = if p == from || data[(p - 1) as usize] == NL {
p
} else {
line_begin(data, p)
};
human_record(self, data, start, line_end, limit)
}
}

/// Direct zero-allocation renderer for plain `-o` (non-empty patterns): writes `path:line:match\n`
/// straight into `out`, reusing `spans_buf` across regex lines without allocating `LineMatch`.
#[derive(Debug)]
pub struct OnlyMatchSink {
pub out: Bytes,
pub path: Bytes,
pub sep_byte: u8,
pub sep: Bytes,
pub path_sep_added: bool,
pub show_path: bool,
pub show_line: bool,
pub counted_at: u64,
pub number: u64,
pub matched_lines: u64,
pub matches: u64,
pub last_line_end: u64,
pub last_full_end: u64,
pub has_open: bool,
pub full: bool,
pub spans_buf: Vec<heme_regex::Span>,
}

#[inline]
pub(crate) fn om_push_prefix(s: &mut OnlyMatchSink) {
if s.show_path {
if !s.path_sep_added {
s.path_sep_added = true;
if s.sep_byte != 0 {
rt::push_byte(&mut s.path, s.sep_byte);
} else {
rt::push_bytes(&mut s.path, &s.sep);
}
}
rt::push_bytes(&mut s.out, &s.path);
}
if s.show_line {
if s.sep_byte != 0 {
{ let x = s.number; let sep = s.sep_byte; push_u64_sep_direct(&mut s.out, x, sep, true) };
} else {
{ let x = s.number; push_u64_direct(&mut s.out, x) };
rt::push_bytes(&mut s.out, &s.sep);
}
}
}

#[inline]
pub(crate) fn om_regex_slice(s: &mut OnlyMatchSink, data: &[u8], start: u64, line_end: u64, slice: &[u8], m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, anchor: &Option<AnchorWindow>, flags: MatchFlags, limit: Option<u64>) -> bool {
s.spans_buf.clear();
let mut used_anchor: bool = false;
if slice.len() as u64 >= ANCHOR_MIN_LINE {
if let Some(aw) = anchor && anchor_usable(slice, aw) {
used_anchor = true;
let subs: Vec<Submatch> = anchor_line_spans_from(slice, aw, flags.anchor_hit, m, ascii_m, flags.pike_spans);
for k in 0u64..subs.len() as u64 {
s.spans_buf.push(heme_regex::Span { lo: subs[k as usize].start, hi: subs[k as usize].end });
}
}
}
if !used_anchor {
if flags.pike_spans {
if !regex_line_is_match(slice, m, ascii_m) {
return false;
}
let psp: Vec<heme_regex::Span> = heme_regex::pike_find_all_bytes_raw(m, slice);
for k in 0u64..psp.len() as u64 {
s.spans_buf.push(psp[k as usize]);
}
} else if !m.has_flat_dfa() && let Some(am) = ascii_m && rt::bytes::is_ascii(slice) {
am.find_all_bytes_into(slice, &mut s.spans_buf);
} else {
m.find_all_bytes_into(slice, &mut s.spans_buf);
}
}
let n: u64 = s.spans_buf.len() as u64;
if n == 0 {
return false;
}
if s.show_line && start > s.counted_at {
s.number += count_nl_between(data, s.counted_at, start);
s.counted_at = start;
}
for k in 0u64..n {
let sp: heme_regex::Span = s.spans_buf[k as usize];
if s.show_path || s.show_line {
om_push_prefix(s);
}
rt::push_bytes(&mut s.out, &slice[sp.lo as usize..sp.hi as usize]);
rt::push_byte(&mut s.out, NL);
}
s.matched_lines += 1;
s.matches += n;
s.last_line_end = line_end;
s.last_full_end = if line_end < data.len() as u64 {
line_end + 1
} else {
line_end
};
s.has_open = true;
reached_limit(s.matched_lines, limit)
}

impl MatchSink for OnlyMatchSink {
#[inline]
fn on_span(&mut self, data: &[u8], at: u64, end: u64, _spans: bool, limit: Option<u64>) -> u64 {
if !self.show_path && !self.show_line && matches!(limit, None) {
// Non-zero hit sentinel skips per-hit newline scans (is_direct_only_match excludes --stats/--json/-c/-l/-L/-q).
self.matched_lines = 1;
self.matches += 1;
rt::push_bytes(&mut self.out, &data[at as usize..end as usize]);
rt::push_byte(&mut self.out, NL);
return end;
}
if !self.has_open || at > self.last_line_end {
if self.full {
return data.len() as u64;
}
let start: u64 = if self.has_open && at == self.last_full_end {
at
} else {
line_begin(data, at)
};
if self.show_line && start > self.counted_at {
self.number += count_nl_between(data, self.counted_at, start);
self.counted_at = start;
}
self.last_line_end = find_nl_in(data, end, data.len() as u64);
self.last_full_end = if self.last_line_end < data.len() as u64 {
self.last_line_end + 1
} else {
self.last_line_end
};
self.has_open = true;
self.matched_lines += 1;
if reached_limit(self.matched_lines, limit) {
self.full = true;
}
}
if self.show_path || self.show_line {
om_push_prefix(self);
}
self.matches += 1;
rt::push_bytes(&mut self.out, &data[at as usize..end as usize]);
rt::push_byte(&mut self.out, NL);
end
}
fn on_empty(&mut self, _data: &[u8], _spans: bool, _byte_mode: bool, _limit: Option<u64>) {

}
#[inline]
fn on_regex_line(&mut self, data: &[u8], start: u64, line_end: u64, m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, anchor: &Option<AnchorWindow>, flags: MatchFlags, limit: Option<u64>) -> bool {
om_regex_slice(self, data, start, line_end, &data[start as usize..line_end as usize], m, ascii_m, anchor, flags, limit)
}
#[inline]
fn on_regex_tail(&mut self, data: &[u8], from: u64, p: u64, line_end: u64, m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, flags: MatchFlags, limit: Option<u64>) -> bool {
let start: u64 = if flags.pike_spans || self.show_line {
if p == from || data[(p - 1) as usize] == NL {
p
} else {
line_begin(data, p)
}
} else {
p
};
om_regex_slice(self, data, start, line_end, if flags.pike_spans {
&data[start as usize..line_end as usize]
} else {
&data[p as usize..line_end as usize]
}, m, ascii_m, &None, flags, limit)
}
}

/// Collecting sink recording [[LineMatch]] entries and lazy 1-based line numbers.
/// Counts newlines in `data[from..to]`, stopping early at `cap` when `cap > 0` and the gap is wide
/// (`>= 8192` bytes) so context mode without `-n` skips O(file_bytes) newline counting between rare hits.
#[inline]
pub(crate) fn advance_line_no(data: &[u8], from: u64, to: u64, line_cap: u64) -> u64 {
if line_cap == u64::MAX {
return 0;
}
if line_cap > 0 && to > from && to - from >= 8192 {
let mut at: u64 = from;
let mut n: u64 = 0;
while n < line_cap && at < to {
let nl: u64 = rt::bytes::find_byte(data, at, to, NL);
if nl >= to {
break;
}
n += 1;
at = nl + 1;
}
return n;
}
count_byte_avx2(&data[from as usize..to as usize], NL)
}

#[derive(Debug)]
pub struct CollectSink {
pub lines: Vec<LineMatch>,
pub counted_at: u64,
pub line: u64,
pub line_end: u64,
pub number: u64,
pub line_cap: u64,
pub crlf: bool,
pub open: bool,
pub full: bool,
}

impl CollectSink {
pub fn new() -> CollectSink {
CollectSink { lines: Vec::new(), counted_at: 0, line: 0, line_end: 0, number: 1, line_cap: 0, crlf: false, open: false, full: false }
}
}

impl MatchSink for CollectSink {
#[inline]
fn on_span(&mut self, data: &[u8], at: u64, end: u64, spans: bool, limit: Option<u64>) -> u64 {
if !self.open || at > self.line_end {
if self.full {
return data.len() as u64;
}
let start: u64 = line_begin(data, at);
self.number = self.number + advance_line_no(data, self.counted_at, start, self.line_cap);
self.counted_at = start;
self.line = start;
self.line_end = rt::bytes::find_byte(data, end, data.len() as u64, NL);
let full_end: u64 = if self.line_end < data.len() as u64 {
self.line_end + 1
} else {
self.line_end
};
self.lines.push(LineMatch { number: self.number, start, text_end: self.line_end, full_end, matches: Vec::new() });
self.open = true;
if reached_limit(self.lines.len() as u64, limit) {
self.full = true;
}
}
if spans {
let last = self.lines.len() - 1;
self.lines[last].matches.push(Submatch { start: at - self.line, end: end - self.line });
end
} else {
if self.full || self.line_end >= data.len() as u64 {
data.len() as u64
} else {
self.line_end + 1
}
}
}
fn on_empty(&mut self, data: &[u8], spans: bool, _byte_mode: bool, limit: Option<u64>) {
if budget_spent(limit) {
return;
}
let mut at: u64 = 0;
let mut number: u64 = 1;
while at < data.len() as u64 {
let end: u64 = rt::bytes::find_byte(data, at, data.len() as u64, NL);
let te: u64 = crlf_text_end(data, at, end, self.crlf);
let full_end: u64 = if end < data.len() as u64 {
end + 1
} else {
end
};
let matches: Vec<Submatch> = if spans {
empty_line_spans(&data[at as usize..te as usize], full_end > end)
} else {
Vec::new()
};
self.lines.push(LineMatch { number, start: at, text_end: te, full_end, matches });
if reached_limit(self.lines.len() as u64, limit) || (full_end == end && end == data.len() as u64) {
break;
}
at = full_end;
number = number + 1;
}
}
#[inline]
fn on_regex_line(&mut self, data: &[u8], start: u64, line_end: u64, m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, anchor: &Option<AnchorWindow>, flags: MatchFlags, limit: Option<u64>) -> bool {
{ let line_cap = self.line_cap; record_regex_line(data, start, line_end, m, ascii_m, anchor, flags, limit, line_cap, &mut self.counted_at, &mut self.number, &mut self.lines) }
}
#[inline]
fn on_regex_tail(&mut self, data: &[u8], from: u64, p: u64, line_end: u64, m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, flags: MatchFlags, limit: Option<u64>) -> bool {
{ let line_cap = self.line_cap; record_regex_tail(data, from, p, line_end, m, ascii_m, flags, limit, line_cap, &mut self.counted_at, &mut self.number, &mut self.lines) }
}
}

/// Zero-width byte boundary spans for an empty pattern `""`, matching `rg 16.0.0`: one empty
/// match per byte (not per UTF-8 scalar), plus the trailing `line.len..line.len` span only when the
/// line ends with `\n` (`has_nl`).
pub(crate) fn empty_line_spans(line: &[u8], has_nl: bool) -> Vec<Submatch> {
let mut out: Vec<Submatch> = Vec::with_capacity(line.len() + 1);
let mut pos: u64 = 0;
while pos < line.len() as u64 {
out.push(Submatch { start: pos, end: pos });
pos += 1;
}
if has_nl {
out.push(Submatch { start: line.len() as u64, end: line.len() as u64 });
}
out
}

/// Drops a trailing zero-width match right at EOF when a line has no trailing `\n`,
/// matching `rg 15.2.0` for `""`, `a*`, `$`, etc.
pub(crate) fn trim_eof_empty_span(subs: &mut Vec<Submatch>, body_len: u64, has_nl: bool) {
if has_nl || subs.is_empty() {
return;
}
let last_idx: u64 = subs.len() as u64 - 1;
let last: Submatch = subs[last_idx as usize];
if last.start == body_len && last.end == body_len {
subs.truncate(last_idx as usize);
}
}

/// Whole-buffer literal scan using simple Unicode case folding (`ſ`/`K`/non-ASCII under `-i`).
pub(crate) fn drive_literal_uni_fold<S: MatchSink>(data: &[u8], fn_: &FoldNeedle, flags: MatchFlags, limit: Option<u64>, sink: &mut S) {
let mut search: u64 = 0;
while search < data.len() as u64 {
match find_uni_fold(data, search, data.len() as u64, fn_) {
None => break,
Some(sm) => {
if flags.word && !word_ok(data, sm.start, sm.end) {
let dec: DecodedScalar = decode_utf8_at(data, sm.start);
search = sm.start + (if dec.width > 0 {
dec.width
} else {
1
});
continue;
}
search = sink.on_span(data, sm.start, sm.end, flags.spans, limit);
},
}
}
}

pub(crate) fn init_uni_fold_cache(n: u64) -> Vec<Submatch> {
let mut cached: Vec<Submatch> = Vec::with_capacity(n as usize);
for _i in 0..n {
cached.push(Submatch { start: NO_POS, end: NO_POS });
}
cached
}

/// Cached per-branch multi-literal search under simple Unicode case folding (fallback when `-i`
/// crosses `ſ`/`K` or non-ASCII on non-ASCII data). Caches each branch's next word-valid hit
/// `(start, end)` (or `(data.len, data.len)` at EOF) and advances a branch only when its cached
/// `start` is `NO_POS` or falls before the monotonically advancing `cursor` — O(needles * data.len).
pub(crate) fn next_uni_fold_any_view(data: &[u8], cursor: u64, fns: &[FoldNeedle], cached: &mut Vec<Submatch>, word: bool) -> Option<Submatch> {
let mut best_start: u64 = data.len() as u64;
let mut best_end: u64 = 0;
for i in 0..fns.len() as u64 {
let mut st: u64 = cached[i as usize].start;
let mut en: u64 = cached[i as usize].end;
if st == NO_POS || st < cursor {
let mut from: u64 = cursor;
st = data.len() as u64;
en = data.len() as u64;
while from < data.len() as u64 {
match find_uni_fold(data, from, data.len() as u64, &fns[i as usize]) {
None => break,
Some(sm) => {
if !word || word_ok(data, sm.start, sm.end) {
st = sm.start;
en = sm.end;
break;
}
let dec: DecodedScalar = decode_utf8_at(data, sm.start);
from = sm.start + (if dec.width > 0 {
dec.width
} else {
1
});
},
}
}
cached[i as usize] = Submatch { start: st, end: en };
}
if st < data.len() as u64 && st < best_start {
best_start = st;
best_end = en;
}
}
if best_start >= data.len() as u64 {
None
} else {
Some(Submatch { start: best_start, end: best_end })
}
}

pub(crate) fn build_fold_needles(needles: &Vec<Vec<u8>>) -> Vec<FoldNeedle> {
let mut out: Vec<FoldNeedle> = Vec::with_capacity(needles.len());
for i in 0..needles.len() as u64 {
if let Some(fn_) = build_fold_needle(&needles[i as usize]) {
out.push(fn_);
}
}
out
}

pub(crate) fn all_have_fold_anchor(fns: &[FoldNeedle]) -> bool {
for i in 0..fns.len() as u64 {
if !fns[i as usize].has_anchor {
return false;
}
}
true
}

pub(crate) fn drive_literals_uni_fold_view<S: MatchSink>(data: &[u8], fview: &[FoldNeedle], flags: MatchFlags, limit: Option<u64>, sink: &mut S) {
if fview.is_empty() {
return;
}
if fview.len() >= 2 && fview.len() <= 4 && all_have_fold_anchor(fview) {
let mut search: u64 = 0;
while search < data.len() as u64 {
match find_uni_fold_small(data, search, data.len() as u64, fview, flags.word) {
None => break,
Some(sm) => {
search = sink.on_span(data, sm.start, sm.end, flags.spans, limit);
},
}
}
return;
}
let mut cached: Vec<Submatch> = init_uni_fold_cache(fview.len() as u64);
let mut search: u64 = 0;
while search < data.len() as u64 {
match next_uni_fold_any_view(data, search, fview, &mut cached, flags.word) {
None => break,
Some(sm) => {
search = sink.on_span(data, sm.start, sm.end, flags.spans, limit);
},
}
}
}

pub(crate) fn drive_literals_uni_fold<S: MatchSink>(data: &[u8], needles: &Vec<Vec<u8>>, pre: &Vec<FoldNeedle>, flags: MatchFlags, limit: Option<u64>, sink: &mut S) {
if budget_spent(limit) {
return;
}
if !pre.is_empty() {
drive_literals_uni_fold_view(data, pre, flags, limit, sink);
return;
}
let built: Vec<FoldNeedle> = build_fold_needles(needles);
drive_literals_uni_fold_view(data, &built, flags, limit, sink);
}

/// Drives a pre-expanded `s`/`S`/`ſ` and `k`/`K`/`K` folded `regex.Teddy` automaton in one SIMD pass.
pub(crate) fn drive_sk_teddy<S: MatchSink>(data: &[u8], td: &heme_regex::Teddy, fns: &Vec<FoldNeedle>, flags: MatchFlags, limit: Option<u64>, sink: &mut S) {
if budget_spent(limit) {
return;
}
let mut p: u64 = 0;
while p < data.len() as u64 {
match td.find_at(data, p) {
None => break,
Some(mm) => {
let mut hi: u64 = mm.hi;
if flags.word && !word_ok(data, mm.lo, hi) {
let mut found: u64 = NO_POS;
if word_left_ok(data, mm.lo) {
for i in 0u64..fns.len() as u64 {
let e: u64 = uni_fold_end_at(data, mm.lo, data.len() as u64, &fns[i as usize].scalars);
if e != NO_POS && word_right_ok(data, e) {
found = e;
break;
}
}
}
if found == NO_POS {
let dec: DecodedScalar = decode_utf8_at(data, mm.lo);
p = mm.lo + (if dec.width > 0 {
dec.width
} else {
1
});
continue;
}
hi = found;
}
p = sink.on_span(data, mm.lo, hi, flags.spans, limit);
},
}
}
}

/// Single-pass ASCII `-i` scan for needles containing `s`/`k`: caches each `ſ`/`K` twin offset
/// so every byte of `data` is checked for twins at most once (eliminating O(hits * len) rescans).
pub(crate) fn drive_literal_ascii_sk<S: MatchSink>(data: &[u8], needle: &[u8], fn_: &FoldNeedle, pr: LitScanProbe, want_s: bool, want_k: bool, flags: MatchFlags, limit: Option<u64>, sink: &mut S) {
let scalars = &fn_.scalars[..];
let mut search: u64 = 0;
let mut twin: u64 = next_ascii_fold_twin_for(data, 1, data.len() as u64, want_s, want_k);
while search < data.len() as u64 {
let span_end: u64 = if twin >= data.len() as u64 {
data.len() as u64
} else {
line_begin(data, twin)
};
while search < span_end {
let at: u64 = find_fold_with_probe(data, search, span_end, needle, pr);
if at >= span_end {
search = span_end;
break;
}
let end: u64 = at + needle.len() as u64;
if flags.word && !word_ok(data, at, end) {
search = at + 1;
continue;
}
search = sink.on_span(data, at, end, flags.spans, limit);
}
if search >= data.len() as u64 || twin >= data.len() as u64 {
break;
}
let le: u64 = rt::bytes::find_byte(data, twin, data.len() as u64, NL);
if search <= le {
let mut p: u64 = search;
while p < le {
let end: u64 = uni_fold_end_at(data, p, le, scalars);
if end != NO_POS {
if flags.word && !word_ok(data, p, end) {
let dec: DecodedScalar = decode_utf8_at(data, p);
p = p + (if dec.width > 0 {
dec.width
} else {
1
});
continue;
}
p = sink.on_span(data, p, end, flags.spans, limit);
if p >= data.len() as u64 {
return;
}
} else {
let dec: DecodedScalar = decode_utf8_at(data, p);
p = p + (if dec.width > 0 {
dec.width
} else {
1
});
}
}
search = if p > le {
p
} else if le < data.len() as u64 {
le + 1
} else {
data.len() as u64
};
}
if search < data.len() as u64 && twin < search {
twin = next_ascii_fold_twin_for(data, search, data.len() as u64, want_s, want_k);
}
}
}

/// Whole-buffer literal scan into `sink` (recomputes the probe when no cached one is given).
pub fn drive_literal_with<S: MatchSink>(data: &[u8], needle: &[u8], pre: &Option<FoldNeedle>, flags: MatchFlags, limit: Option<u64>, sink: &mut S) {
drive_literal_cached_with(data, needle, pre, None, false, flags, limit, sink);
}

/// Whole-buffer literal scan using a compile-time cached `LitScanProbe` and newline flag when
/// available, falling back to per-call computation for direct/test callers. Dispatches ASCII
/// `s`/`k` `-i` needles through `drive_literal_ascii_sk` (single twin pass).
pub fn drive_literal_cached_with<S: MatchSink>(data: &[u8], needle: &[u8], pre: &Option<FoldNeedle>, probe: Option<LitScanProbe>, has_nl_known: bool, flags: MatchFlags, limit: Option<u64>, sink: &mut S) {
if needle.is_empty() {
if !flags.word && !budget_spent(limit) {
sink.on_empty(data, flags.spans, flags.ascii_fold, limit);
}
return;
}
if budget_spent(limit) {
return;
}
let pr: LitScanProbe = match probe {
Some(p) => {
if has_nl_known {
return;
}
p
},
None => {
if rt::bytes::find_byte(needle, 0, needle.len() as u64, NL) < needle.len() as u64 {
return;
}
make_lit_probe(needle, flags.fold)
},
};
if !flags.fold && pr.has_pair {
drive_exact_pair_plan(data, needle, pr, flags, limit, sink);
return;
}
if flags.fold && !flags.ascii_fold && needs_uni_fold(needle) {
if rt::bytes::is_ascii(needle) {
let (want_s, want_k) = needle_sk_flags(needle);
match pre {
Some(fn_) => {
drive_literal_ascii_sk(data, needle, fn_, pr, want_s, want_k, flags, limit, sink);
return;
},
None => if let Some(fn_) = build_fold_needle(needle) {
drive_literal_ascii_sk(data, needle, &fn_, pr, want_s, want_k, flags, limit, sink);
return;
},
}
} else {
match pre {
Some(fn_) => {
drive_literal_uni_fold(data, fn_, flags, limit, sink);
return;
},
None => if let Some(fn_) = build_fold_needle(needle) {
drive_literal_uni_fold(data, &fn_, flags, limit, sink);
return;
},
}
}
}
let mut search: u64 = 0;
while search < data.len() as u64 {
let at: u64 = find_lit_probe(data, search, data.len() as u64, needle, flags.fold, pr);
if at >= data.len() as u64 {
break;
}
let end: u64 = at + needle.len() as u64;
if flags.word && !word_ok(data, at, end) {
search = at + 1;
continue;
}
search = sink.on_span(data, at, end, flags.spans, limit);
}
}
