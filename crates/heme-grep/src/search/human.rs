//! `apps/bgrep/search/human.blood`.
use crate::*;

/// Summary returned by [[scan_human_block]] alongside the updated line-number cursor.
#[derive(Clone, Copy, Debug)]
pub struct HumanHit {
pub matched_lines: u64,
pub last_full_end: u64,
pub counted_at: u64,
pub number: u64,
pub matches: u64,
}

/// Emits all complete/trailing unmatched lines inside `data[from..to]` into the sink's own buffer,
/// returning `true` when `limit` is reached. It takes the sink whole because a call that takes
/// `mut s.out` while a loan of `s.path`/`s.sep` is live is refused by the BIR lender check.
#[inline]
pub(crate) fn emit_unmatched_gap(s: &mut InvertHumanSink, data: &[u8], from: u64, to: u64) -> bool {
if from >= to {
return false;
}
if !s.trim && !s.show_path && !s.show_line && matches!(s.limit, None) {
let seg = &data[from as usize..to as usize];
let nl_c: u64 = count_byte_avx2(seg, NL);
let trailing: bool = seg[seg.len() - 1] != NL;
s.matched_lines = s.matched_lines + (if trailing {
nl_c + 1
} else {
nl_c
});
rt::push_bytes(&mut s.out, seg);
if trailing {
rt::push_byte(&mut s.out, NL);
}
s.last_full_end = to;
return false;
}
let mut at: u64 = from;
while at < to {
let nl: u64 = rt::bytes::find_byte(data, at, to, NL);
let full_end: u64 = if nl < to {
nl + 1
} else {
to
};
if s.show_path {
let shown = &s.path[..];
rt::push_bytes(&mut s.out, shown);
let sep = &s.sep[..];
rt::push_bytes(&mut s.out, sep);
}
if s.show_line {
{ let x = s.number; push_u64_direct(&mut s.out, x) };
let sep = &s.sep[..];
rt::push_bytes(&mut s.out, sep);
}
let body_end: u64 = if nl < to {
nl
} else {
full_end
};
let mut tstart: u64 = at;
if s.trim {
while tstart < body_end && is_trim_ws(data[tstart as usize]) {
tstart += 1;
}
}
rt::push_bytes(&mut s.out, &data[tstart as usize..full_end as usize]);
if full_end == to && data[(full_end - 1) as usize] != NL {
rt::push_byte(&mut s.out, NL);
}
s.matched_lines = s.matched_lines + 1;
s.last_full_end = full_end;
if nl < to {
s.number = s.number + 1;
}
if reached_limit(s.matched_lines, s.limit) {
return true;
}
at = full_end;
}
false
}

/// Fused 32-byte AVX2 dual-mask inverted single-byte scanner (`(v == needle)` + `(v == NL)` in one
/// load per 32 bytes): zero `Vec<LineMatch>` allocs and bulk-copies contiguous unmatched runs.
pub(crate) fn scan_invert_byte_avx2(data: &[u8], b0: u8, b1: u8, path: &&[u8], sep: &&[u8], show_path: bool, show_line: bool, first_line: u64, limit: Option<u64>, out_in: Bytes) -> (HumanHit, Bytes) {
let mut out: Bytes = out_in;
let plain_bulk: bool = !show_path && !show_line;
let has_limit: bool = matches!(limit, Some(_));
let lim_n: u64 = match limit {
None => 0,
Some(n) => n,
};
let fold_two: bool = b0 != b1;
let vnl: U8x32 = U8x32::splat(NL);
let vb0: U8x32 = U8x32::splat(b0);
let vb1: U8x32 = U8x32::splat(b1);
let mut line_start: u64 = 0;
let mut run_start: u64 = 0;
let mut in_run: bool = false;
let mut line_has_hit: bool = false;
let mut line_no: u64 = first_line;
let mut matched_lines: u64 = 0;
let mut last_full_end: u64 = 0;
let mut pos: u64 = 0;
while pos.wrapping_add(32) <= data.len() as u64 {
let v: U8x32 = U8x32::load(data, pos as usize);
let mut nl_m: u32 = v.eq(vnl).bitmask();
let hit_m: u64 = (if fold_two {
(v.eq(vb0) | v.eq(vb1)).bitmask()
} else {
v.eq(vb0).bitmask()
}) as u64;
if nl_m == 0 {
if hit_m != 0 {
line_has_hit = true;
}
pos = pos.wrapping_add(32);
continue;
}
let mut prev_bit: u64 = 0;
while nl_m != 0 {
let tz: u64 = nl_m.trailing_zeros() as u32 as u64;
let span_mask: u64 = 1u64.wrapping_shl(tz as u32).wrapping_sub(1u64.wrapping_shl(prev_bit as u32));
let hit: bool = line_has_hit || ((hit_m & span_mask) != 0);
let full_end: u64 = pos.wrapping_add(tz).wrapping_add(1);
if !hit {
matched_lines = matched_lines.wrapping_add(1);
last_full_end = full_end;
if plain_bulk {
if !in_run {
run_start = line_start;
in_run = true;
}
} else {
if show_path {
rt::push_bytes(&mut out, path);
rt::push_bytes(&mut out, sep);
}
if show_line {
push_u64_direct(&mut out, line_no);
rt::push_bytes(&mut out, sep);
}
rt::push_bytes(&mut out, &data[line_start as usize..full_end as usize]);
}
if has_limit && matched_lines >= lim_n {
if in_run {
rt::push_bytes(&mut out, &data[run_start as usize..full_end as usize]);
}
return (HumanHit { matched_lines, last_full_end, counted_at: full_end, number: line_no.wrapping_add(1), matches: 0 }, out);
}
} else if in_run {
rt::push_bytes(&mut out, &data[run_start as usize..line_start as usize]);
in_run = false;
}
line_start = full_end;
line_has_hit = false;
line_no = line_no.wrapping_add(1);
prev_bit = tz.wrapping_add(1);
nl_m = nl_m & nl_m.wrapping_sub(1);
}
if prev_bit < 32 && hit_m.wrapping_shr(prev_bit as u32) != 0 {
line_has_hit = true;
}
pos = pos.wrapping_add(32);
}
while pos < data.len() as u64 {
let c: u8 = data[pos as usize];
if c == NL {
let full_end: u64 = pos.wrapping_add(1);
if !line_has_hit {
matched_lines = matched_lines.wrapping_add(1);
last_full_end = full_end;
if plain_bulk {
if !in_run {
run_start = line_start;
in_run = true;
}
} else {
if show_path {
rt::push_bytes(&mut out, path);
rt::push_bytes(&mut out, sep);
}
if show_line {
push_u64_direct(&mut out, line_no);
rt::push_bytes(&mut out, sep);
}
rt::push_bytes(&mut out, &data[line_start as usize..full_end as usize]);
}
if has_limit && matched_lines >= lim_n {
if in_run {
rt::push_bytes(&mut out, &data[run_start as usize..full_end as usize]);
}
return (HumanHit { matched_lines, last_full_end, counted_at: full_end, number: line_no.wrapping_add(1), matches: 0 }, out);
}
} else if in_run {
rt::push_bytes(&mut out, &data[run_start as usize..line_start as usize]);
in_run = false;
}
line_start = full_end;
line_has_hit = false;
line_no = line_no.wrapping_add(1);
} else if c == b0 || (fold_two && c == b1) {
line_has_hit = true;
}
pos = pos.wrapping_add(1);
}
if line_start < data.len() as u64 {
if !line_has_hit {
matched_lines = matched_lines.wrapping_add(1);
last_full_end = data.len() as u64;
if plain_bulk {
let rs: u64 = if in_run {
run_start
} else {
line_start
};
rt::push_bytes(&mut out, &data[rs as usize..data.len()]);
rt::push_byte(&mut out, NL);
in_run = false;
} else {
if show_path {
rt::push_bytes(&mut out, path);
rt::push_bytes(&mut out, sep);
}
if show_line {
push_u64_direct(&mut out, line_no);
rt::push_bytes(&mut out, sep);
}
rt::push_bytes(&mut out, &data[line_start as usize..data.len()]);
rt::push_byte(&mut out, NL);
}
} else if in_run {
rt::push_bytes(&mut out, &data[run_start as usize..line_start as usize]);
in_run = false;
}
}
if in_run {
rt::push_bytes(&mut out, &data[run_start as usize..line_start as usize]);
}
(HumanHit { matched_lines, last_full_end, counted_at: data.len() as u64, number: line_no, matches: 0 }, out)
}

/// Fused 32-byte AVX2 dual-mask inverted single-byte line counter (`-c -v`).
pub(crate) fn count_invert_byte_avx2(data: &[u8], b0: u8, b1: u8) -> u64 {
let fold_two: bool = b0 != b1;
let vnl: U8x32 = U8x32::splat(NL);
let vb0: U8x32 = U8x32::splat(b0);
let vb1: U8x32 = U8x32::splat(b1);
let mut line_start: u64 = 0;
let mut line_has_hit: bool = false;
let mut non_match: u64 = 0;
let mut pos: u64 = 0;
while pos.wrapping_add(32) <= data.len() as u64 {
let v: U8x32 = U8x32::load(data, pos as usize);
let mut nl_m: u32 = v.eq(vnl).bitmask();
let hit_m: u64 = (if fold_two {
(v.eq(vb0) | v.eq(vb1)).bitmask()
} else {
v.eq(vb0).bitmask()
}) as u64;
if nl_m == 0 {
if hit_m != 0 {
line_has_hit = true;
}
pos = pos.wrapping_add(32);
continue;
}
let mut prev_bit: u64 = 0;
while nl_m != 0 {
let tz: u64 = nl_m.trailing_zeros() as u32 as u64;
let span_mask: u64 = 1u64.wrapping_shl(tz as u32).wrapping_sub(1u64.wrapping_shl(prev_bit as u32));
if !line_has_hit && (hit_m & span_mask) == 0 {
non_match = non_match.wrapping_add(1);
}
line_start = pos.wrapping_add(tz).wrapping_add(1);
line_has_hit = false;
prev_bit = tz.wrapping_add(1);
nl_m = nl_m & nl_m.wrapping_sub(1);
}
if prev_bit < 32 && hit_m.wrapping_shr(prev_bit as u32) != 0 {
line_has_hit = true;
}
pos = pos.wrapping_add(32);
}
while pos < data.len() as u64 {
let c: u8 = data[pos as usize];
if c == NL {
if !line_has_hit {
non_match = non_match.wrapping_add(1);
}
line_start = pos.wrapping_add(1);
line_has_hit = false;
} else if c == b0 || (fold_two && c == b1) {
line_has_hit = true;
}
pos = pos.wrapping_add(1);
}
if line_start < data.len() as u64 && !line_has_hit {
non_match = non_match.wrapping_add(1);
}
non_match
}

pub(crate) fn single_byte_invert_pair(e: &Engine, word: bool) -> Option<(u8, u8)> {
if word {
return None;
}
match e {
Engine::Literal { needle, fold, .. } => {
if needle.len() != 1 {
return None;
}
let b: u8 = needle[0];
if b == NL {
return None;
}
if !*fold {
return Some((b, b));
}
if b >= 128 {
return None;
}
let lo: u8 = b.to_ascii_lowercase();
if lo == b's' || lo == b'k' {
return None;
}
let hi: u8 = if lo >= b'a' && lo <= b'z' {
lo - 32
} else {
lo
};
Some((lo, hi))
},
_ => None,
}
}

/// Zero-allocation streaming sink for inverted plain output (`-v`): emits unmatched gaps directly.
#[derive(Debug)]
pub struct InvertHumanSink {
pub out: Bytes,
/// Owned for the same reason as [[HumanSink]]; empty unless the path is printed.
pub path: Bytes,
/// Owned for the same reason as [[HumanSink]].
pub sep: Bytes,
pub show_path: bool,
pub show_line: bool,
pub trim: bool,
pub cursor: u64,
pub number: u64,
pub matched_lines: u64,
pub last_full_end: u64,
pub stopped: bool,
pub limit: Option<u64>,
}

#[inline]
pub(crate) fn invert_skip_line(s: &mut InvertHumanSink, data: &[u8], start: u64, line_end: u64) -> bool {
if s.stopped {
return true;
}
if start > s.cursor {
if { let from = s.cursor; emit_unmatched_gap(s, data, from, start) } {
s.cursor = s.last_full_end;
s.stopped = true;
return true;
}
}
let full_end: u64 = if line_end < data.len() as u64 {
line_end + 1
} else {
data.len() as u64
};
if full_end > s.cursor {
if s.show_line && line_end < data.len() as u64 {
s.number += 1;
}
s.cursor = full_end;
}
false
}

impl MatchSink for InvertHumanSink {
#[inline]
fn on_span(&mut self, data: &[u8], at: u64, end: u64, _spans: bool, _limit: Option<u64>) -> u64 {
let start: u64 = if at <= self.cursor {
self.cursor
} else if rt::bytes::find_byte(data, self.cursor, at, NL) >= at {
self.cursor
} else {
line_begin(data, at)
};
let line_end: u64 = rt::bytes::find_byte(data, end, data.len() as u64, NL);
if invert_skip_line(self, data, start, line_end) {
return data.len() as u64;
}
self.cursor
}
fn on_empty(&mut self, data: &[u8], _spans: bool, _byte_mode: bool, _limit: Option<u64>) {
if self.show_line {
self.number += count_byte_avx2(&data[self.cursor as usize..data.len()], NL);
}
self.cursor = data.len() as u64;
}
#[inline]
fn on_regex_line(&mut self, data: &[u8], start: u64, line_end: u64, m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, anchor: &Option<AnchorWindow>, flags: MatchFlags, _limit: Option<u64>) -> bool {
let te: u64 = crlf_text_end(data, start, line_end, flags.crlf);
if !regex_line_is_match_anchored(&data[start as usize..te as usize], m, ascii_m, anchor, flags.anchor_hit) {
return false;
}
invert_skip_line(self, data, start, line_end)
}
#[inline]
fn on_regex_tail(&mut self, data: &[u8], from: u64, p: u64, line_end: u64, m: &heme_regex::Matcher, ascii_m: &Option<heme_regex::Matcher>, flags: MatchFlags, _limit: Option<u64>) -> bool {
let te: u64 = crlf_text_end(data, p, line_end, flags.crlf);
if !regex_line_is_match(&data[p as usize..te as usize], m, ascii_m) {
return false;
}
let start: u64 = if p == from || data[(p - 1) as usize] == NL {
p
} else {
line_begin(data, p)
};
invert_skip_line(self, data, start, line_end)
}
}

/// The bytes a human sink echoes before `:line:`: copied once when the path is printed, and left
/// empty otherwise so the renderer stays allocation-free for a single explicit file.
pub(crate) fn display_path(path: &[u8], show: bool) -> Bytes {
if !show {
return Bytes::new();
}
let mut out: Bytes = Bytes::with_capacity(path.len());
rt::push_bytes(&mut out, path);
out
}

/// The separator a human sink writes after the path and the line number, owned for the same reason
/// as the path and left empty when neither is printed, so the streaming renderer allocates nothing.
pub(crate) fn display_sep(sep: &[u8], show: bool) -> Bytes {
if !show || sep.is_empty() {
return Bytes::new();
}
path_bytes(sep)
}

pub(crate) fn scan_invert_human_block(data: &[u8], path: &[u8], first_line: u64, opts: &Options, e: &Engine, limit: Option<u64>, out: &mut Bytes) -> Result<HumanHit, Errno> {
if !opts.trim && let Some(pair) = single_byte_invert_pair(e, opts.word) {
let taken: Bytes = std::mem::take(out);
*out = Bytes::new();
let (hit, ret_out) = scan_invert_byte_avx2(data, pair.0, pair.1, &path, &field_sep_bytes(opts), opts.with_filename, opts.line_number, first_line, limit, taken);
*out = ret_out;
return Ok(hit);
}
let flags: MatchFlags = MatchFlags { fold: opts.ignore_case, word: opts.word, spans: false, crlf: opts.crlf, ascii_fold: query_no_unicode(opts), pike_spans: false, anchor_hit: u64::MAX };
let taken: Bytes = std::mem::take(out);
*out = Bytes::new();
let mut isink: InvertHumanSink = InvertHumanSink { out: taken, path: display_path(path, opts.with_filename), sep: display_sep(field_sep_bytes(opts), opts.with_filename || opts.line_number), show_path: opts.with_filename, show_line: opts.line_number, trim: opts.trim, cursor: 0, number: first_line, matched_lines: 0, last_full_end: 0, stopped: false, limit };
let err_code: i32 = match 'try_9: {
let _ = match drive_engine(data, e, flags, None, &mut isink) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Ok(0)
} { Ok(v) => v, Err(Errno { code }) => code, };
if err_code != 0 {
let ret_out: Bytes = isink.out;
*out = ret_out;
return Err(Errno { code: err_code });
}
if !isink.stopped && isink.cursor < data.len() as u64 {
let hit_lim: bool = { let from = isink.cursor; emit_unmatched_gap(&mut isink, data, from, data.len() as u64) };
isink.cursor = if hit_lim {
isink.last_full_end
} else {
data.len() as u64
};
}
let counted_at: u64 = if opts.line_number {
isink.cursor
} else {
0
};
let hit: HumanHit = HumanHit { matched_lines: isink.matched_lines, last_full_end: isink.last_full_end, counted_at, number: isink.number, matches: 0 };
let ret_out: Bytes = isink.out;
*out = ret_out;
Ok(hit)
}

/// Streams plain matching (or `-v` inverted) lines of `data` directly into `out` with zero `Vec<LineMatch>` alloc.
pub fn scan_human_block(data: &[u8], path: &[u8], first_line: u64, opts: &Options, e: &Engine, limit: Option<u64>, out: Bytes) -> Result<(HumanHit, Bytes), Errno> {
if budget_spent(limit) || data.is_empty() {
return Ok((HumanHit { matched_lines: 0, last_full_end: 0, counted_at: 0, number: first_line, matches: 0 }, out));
}
if opts.invert {
let mut inv_out: Bytes = out;
let hit: HumanHit = scan_invert_human_block(data, path, first_line, opts, e, limit, &mut inv_out)?;
return Ok((hit, inv_out));
}
let flags: MatchFlags = MatchFlags { fold: opts.ignore_case, word: opts.word, spans: false, crlf: opts.crlf, ascii_fold: query_no_unicode(opts), pike_spans: false, anchor_hit: u64::MAX };
let need_sep: bool = opts.with_filename || opts.line_number;
let fsep = field_sep_bytes(opts);
let sep_byte: u8 = if need_sep && fsep.len() == 1 {
fsep[0]
} else {
0
};
let sep_buf: Bytes = if need_sep && sep_byte == 0 {
display_sep(fsep, true)
} else {
Bytes::new()
};
let mut hs: HumanSink = HumanSink { out, path: display_path(path, opts.with_filename), sep_byte, sep: sep_buf, show_path: opts.with_filename, show_line: opts.line_number, trim: opts.trim, counted_at: 0, number: first_line, matched_lines: 0, last_full_end: 0, path_sep_added: false };
let _ = drive_engine(data, e, flags, limit, &mut hs)?;
let hit: HumanHit = HumanHit { matched_lines: hs.matched_lines, last_full_end: hs.last_full_end, counted_at: hs.counted_at, number: hs.number, matches: 0 };
Ok((hit, hs.out))
}

/// Direct zero-allocation `-o` twin of [[scan_human_block_reuse]].
pub(crate) fn scan_only_match_block_reuse(data: &[u8], path_buf: &mut Bytes, first_line: u64, opts: &Options, e: &Engine, limit: Option<u64>, out: &mut Bytes) -> Result<HumanHit, Errno> {
let orig_len: u64 = path_buf.len() as u64;
let flags: MatchFlags = MatchFlags { fold: opts.ignore_case, word: opts.word, spans: true, pike_spans: opts_needs_pike_spans(opts, e), crlf: opts.crlf, ascii_fold: query_no_unicode(opts), anchor_hit: u64::MAX };
let need_sep: bool = opts.with_filename || opts.line_number;
let fsep = field_sep_bytes(opts);
let sep_byte: u8 = if need_sep && fsep.len() == 1 {
fsep[0]
} else {
0
};
let sep: Bytes = if need_sep && sep_byte == 0 {
display_sep(fsep, true)
} else {
Bytes::new()
};
let taken_out: Bytes = std::mem::take(out);
*out = Bytes::new();
let taken_path: Bytes = std::mem::take(path_buf);
*path_buf = Bytes::new();
let mut oms: OnlyMatchSink = OnlyMatchSink { out: taken_out, path: taken_path, sep_byte, sep, show_path: opts.with_filename, show_line: opts.line_number, counted_at: 0, number: first_line, matched_lines: 0, last_line_end: 0, last_full_end: 0, has_open: false, full: false, spans_buf: Vec::new(), path_sep_added: false, matches: 0 };
let res: Result<(), i32> = match 'try_10: {
let _ = match drive_engine(data, e, flags, limit, &mut oms) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok(Ok(()))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let hit: HumanHit = HumanHit { matched_lines: oms.matched_lines, last_full_end: oms.last_full_end, counted_at: oms.counted_at, number: oms.number, matches: oms.matches };
let ro: Bytes = oms.out;
let mut rp: Bytes = oms.path;
rp.truncate(orig_len as usize);
*out = ro;
*path_buf = rp;
match res {
Ok(_) => Ok(hit),
Err(code) => Err(Errno { code }),
}
}

/// Zero-allocation variant of [[scan_human_block]] that borrows a caller-owned reusable `path_buf`
/// (moving it into `HumanSink` and returning it untouched) so non-matching files allocate nothing.
pub fn scan_human_block_reuse(data: &[u8], path_buf: &mut Bytes, first_line: u64, opts: &Options, e: &Engine, limit: Option<u64>, out: &mut Bytes) -> Result<HumanHit, Errno> {
if budget_spent(limit) || data.is_empty() {
return Ok(HumanHit { matched_lines: 0, last_full_end: 0, counted_at: 0, number: first_line, matches: 0 });
}
if opts.only_matching {
return scan_only_match_block_reuse(data, path_buf, first_line, opts, e, limit, out);
}
if opts.invert {
return scan_invert_human_block(data, path_buf, first_line, opts, e, limit, out);
}
let orig_path_len: u64 = path_buf.len() as u64;
let flags: MatchFlags = MatchFlags { fold: opts.ignore_case, word: opts.word, spans: false, crlf: opts.crlf, ascii_fold: query_no_unicode(opts), pike_spans: false, anchor_hit: u64::MAX };
let need_sep: bool = opts.with_filename || opts.line_number;
let fsep = field_sep_bytes(opts);
let sep_byte: u8 = if need_sep && fsep.len() == 1 {
fsep[0]
} else {
0
};
let sep_buf: Bytes = if need_sep && sep_byte == 0 {
display_sep(fsep, true)
} else {
Bytes::new()
};
let taken_out: Bytes = std::mem::take(out);
*out = Bytes::new();
let taken_path: Bytes = std::mem::take(path_buf);
*path_buf = Bytes::new();
let mut hs: HumanSink = HumanSink { out: taken_out, path: taken_path, sep_byte, sep: sep_buf, show_path: opts.with_filename, show_line: opts.line_number, trim: opts.trim, counted_at: 0, number: first_line, matched_lines: 0, last_full_end: 0, path_sep_added: false };
let drive_res: Result<(), i32> = match 'try_11: {
let _ = match drive_engine(data, e, flags, limit, &mut hs) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(Ok(()))
} { Ok(v) => v, Err(Errno { code }) => Err(code), };
let hit: HumanHit = HumanHit { matched_lines: hs.matched_lines, last_full_end: hs.last_full_end, counted_at: hs.counted_at, number: hs.number, matches: 0 };
let ret_out: Bytes = hs.out;
let mut ret_path: Bytes = hs.path;
ret_path.truncate(orig_path_len as usize);
*out = ret_out;
*path_buf = ret_path;
match drive_res {
Ok(_) => Ok(hit),
Err(code) => Err(Errno { code }),
}
}

/// Non-matching lines for `-v`, reported whole with no submatches up to `limit`.
pub fn invert(data: &[u8], found: &Scan, limit: Option<u64>) -> Scan {
let mut out: Vec<LineMatch> = Vec::new();
if budget_spent(limit) {
return Scan { lines: out, binary: false };
}
let mut at: u64 = 0;
let mut number: u64 = 1;
let mut k: u64 = 0;
while at < data.len() as u64 {
let end: u64 = rt::bytes::find_byte(data, at, data.len() as u64, NL);
let full_end: u64 = if end < data.len() as u64 {
end + 1
} else {
end
};
if k < found.lines.len() as u64 && found.lines[k as usize].number == number {
k = k + 1;
} else {
out.push(LineMatch { number, start: at, text_end: end, full_end, matches: Vec::new() });
if reached_limit(out.len() as u64, limit) {
break;
}
}
if full_end == end && end == data.len() as u64 {
break;
}
at = full_end;
number = number + 1;
}
Scan { lines: out, binary: false }
}
