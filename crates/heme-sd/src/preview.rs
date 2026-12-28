//! `apps/blood-sd/preview.blood`.
use crate::*;

pub const PREVIEW_CTX: u64 = 2;

pub const NL: u8 = 10;

pub(crate) fn line_start_min(d: &[u8], pos: u64, min_pos: u64) -> u64 {
let mut i: u64 = pos;
while i > min_pos && d[i.wrapping_sub(1) as usize] != NL {
i = i.wrapping_sub(1);
}
i
}

pub(crate) fn line_end_after(d: &[u8], pos: u64) -> u64 {
if pos >= d.len() as u64 {
return d.len() as u64;
}
let nl: u64 = rt::bytes::find_byte(d, pos, d.len() as u64, NL);
if nl < d.len() as u64 {
nl + 1
} else {
d.len() as u64
}
}

pub(crate) fn span_line_end(d: &[u8], sp: heme_regex::Span) -> u64 {
if sp.hi > sp.lo && d[(sp.hi - 1) as usize] == NL {
sp.hi
} else {
line_end_after(d, sp.hi)
}
}

pub(crate) fn step_back_min(d: &[u8], pos: u64, min_pos: u64) -> u64 {
let mut lo: u64 = pos;
for _ in 0..PREVIEW_CTX {
if lo <= min_pos {
break;
}
lo = line_start_min(d, lo.wrapping_sub(1), min_pos);
}
lo
}

pub(crate) fn step_fwd(d: &[u8], pos: u64) -> u64 {
let mut hi: u64 = pos;
for _ in 0..PREVIEW_CTX {
if hi >= d.len() as u64 {
break;
}
hi = line_end_after(d, hi);
}
hi
}

#[inline]
pub(crate) fn starts_after_nl_at(d: &[u8], sp: heme_regex::Span, bound: u64) -> bool {
sp.lo == bound && sp.hi == bound && bound < d.len() as u64 && bound > 0 && d[(bound - 1) as usize] == NL
}

pub(crate) fn emit_lines(out: &mut Bytes, chunk: &[u8], prefix: u8) -> u64 {
let mut at: u64 = 0;
let mut lines: u64 = 0;
while at < chunk.len() as u64 {
let nl: u64 = rt::bytes::find_byte(chunk, at, chunk.len() as u64, NL);
let end: u64 = if nl < chunk.len() as u64 {
nl + 1
} else {
chunk.len() as u64
};
rt::push_byte(out, prefix);
rt::push_bytes(out, &chunk[at as usize..end as usize]);
if nl >= chunk.len() as u64 {
rt::push_bytes(out, "\n\\ No newline at end of file\n".as_bytes());
}
lines = lines + 1;
at = end;
}
lines
}

pub(crate) fn hunk_line_num(base: i64, count: u64) -> u64 {
if count == 0 {
if base > 0 {
(base - 1) as u64
} else {
0
}
} else if base > 0 {
base as u64
} else {
1
}
}

/// Appends unified diff hunks for `label` covering sorted, non-overlapping `spans` in O(N) time
/// even when thousands of matches share a single very long line.
pub fn append_preview(out: &mut Bytes, label: &str, orig: &[u8], spans: &Vec<heme_regex::Span>, caps: &Vec<heme_regex::Captures>, engine: &Engine) {
let n: u64 = spans.len() as u64;
if n == 0 {
return;
}
let orig_len: u64 = orig.len() as u64;
rt::push_bytes(out, "--- ".as_bytes());
rt::push_bytes(out, label.as_bytes());
rt::push_bytes(out, "\n+++ ".as_bytes());
rt::push_bytes(out, label.as_bytes());
rt::push_byte(out, NL);
let mut body: Bytes = Bytes::with_capacity(256);
let mut new_blk: Bytes = Bytes::with_capacity(128);
let mut counted_to: u64 = 0;
let mut line_at: u64 = 1;
let mut delta: i64 = 0;
let mut idx: u64 = 0;
let mut prev_h_hi: u64 = 0;
while idx < n {
let sp0: heme_regex::Span = spans[idx as usize];
let first_lo: u64 = line_start_min(orig, sp0.lo, prev_h_hi);
let h_lo: u64 = step_back_min(orig, first_lo, prev_h_hi);
line_at = line_at + rt::bytes::count_byte(&orig[counted_to as usize..h_lo as usize], NL);
counted_to = h_lo;
body.clear();
let mut old_cnt: u64 = 0;
let mut new_cnt: u64 = 0;
let mut cursor: u64 = h_lo;
let mut j: u64 = idx;
let mut h_hi: u64 = h_lo;
while j < n {
let spj: heme_regex::Span = spans[j as usize];
let mut b_lo: u64 = first_lo;
if j > idx {
if spj.lo > h_hi {
let ls: u64 = line_start_min(orig, spj.lo, h_hi);
if step_back_min(orig, ls, h_hi) > h_hi {
break;
}
b_lo = ls;
} else {
b_lo = line_start_min(orig, spj.lo, cursor);
}
}
if b_lo > cursor {
let c: u64 = emit_lines(&mut body, &orig[cursor as usize..b_lo as usize], 32);
old_cnt = old_cnt + c;
new_cnt = new_cnt + c;
}
let mut b_hi: u64 = span_line_end(orig, spj);
new_blk.clear();
let mut pos: u64 = b_lo;
let mut k: u64 = j;
loop {
while k < n {
let sk: heme_regex::Span = spans[k as usize];
if sk.lo > b_hi && line_start_min(orig, sk.lo, b_hi) > b_hi {
break;
}
if sk.hi > b_hi || starts_after_nl_at(orig, sk, b_hi) {
let sk_hi: u64 = span_line_end(orig, sk);
if sk_hi > b_hi {
b_hi = sk_hi;
}
}
rt::push_bytes(&mut new_blk, &orig[pos as usize..sk.lo as usize]);
push_engine_repl(&mut new_blk, engine, orig, sk, caps, k);
pos = sk.hi;
k = k + 1;
}
rt::push_bytes(&mut new_blk, &orig[pos as usize..b_hi as usize]);
pos = b_hi;
// Extend through the next line when a non-empty replacement drops or replaces
// a matched newline without ending in one, so joined lines stay in one block.
let nb_len: u64 = new_blk.len() as u64;
if b_hi < orig_len && nb_len > 0 && new_blk[(nb_len - 1) as usize] != NL {
b_hi = line_end_after(orig, b_hi);
} else {
break;
}
}
old_cnt = old_cnt + emit_lines(&mut body, &orig[b_lo as usize..b_hi as usize], 45);
new_cnt = new_cnt + emit_lines(&mut body, &new_blk, 43);
cursor = b_hi;
h_hi = step_fwd(orig, cursor);
j = k;
}
if h_hi > cursor {
let c: u64 = emit_lines(&mut body, &orig[cursor as usize..h_hi as usize], 32);
old_cnt = old_cnt + c;
new_cnt = new_cnt + c;
}
rt::push_bytes(out, "@@ -".as_bytes());
rt::bytes::bytes_::push_u64(out, hunk_line_num(line_at as i64, old_cnt));
rt::push_byte(out, 44);
rt::bytes::bytes_::push_u64(out, old_cnt);
rt::push_bytes(out, " +".as_bytes());
rt::bytes::bytes_::push_u64(out, hunk_line_num(line_at as i64 + delta, new_cnt));
rt::push_byte(out, 44);
rt::bytes::bytes_::push_u64(out, new_cnt);
rt::push_bytes(out, " @@\n".as_bytes());
rt::push_bytes(out, &body);
delta = delta + new_cnt as i64 - old_cnt as i64;
prev_h_hi = h_hi;
idx = j;
}
}

pub(crate) fn push_json_bytes(out: &mut Bytes, src: &[u8]) {
rt::push_byte(out, 34);
let mut i: u64 = 0;
while i < src.len() as u64 {
let b: u8 = src[i as usize];
if b == b'"' {
rt::push_bytes(out, "\\\"".as_bytes());
i = i + 1;
} else if b == b'\\' {
rt::push_bytes(out, "\\\\".as_bytes());
i = i + 1;
} else if b == b'\n' {
rt::push_bytes(out, "\\n".as_bytes());
i = i + 1;
} else if b == b'\r' {
rt::push_bytes(out, "\\r".as_bytes());
i = i + 1;
} else if b == b'\t' {
rt::push_bytes(out, "\\t".as_bytes());
i = i + 1;
} else if b == 8 {
rt::push_bytes(out, "\\b".as_bytes());
i = i + 1;
} else if b == 12 {
rt::push_bytes(out, "\\f".as_bytes());
i = i + 1;
} else if b < b' ' {
rt::push_bytes(out, "\\u00".as_bytes());
rt::bytes::bytes_::push_hex(out, b as u64, 2, Case::Lower);
i = i + 1;
} else if b < 128 {
rt::push_byte(out, b);
i = i + 1;
} else {
let step: u64 = match rt::bytes::utf8_step(src, i) { Ok(v) => v, Err(Malformed { .. }) => 0, };
if step > 0 && i + step <= src.len() as u64 {
rt::push_bytes(out, &src[i as usize..(i + step) as usize]);
i = i + step;
} else {
rt::push_bytes(out, "\\ufffd".as_bytes());
i = i + 1;
}
}
}
rt::push_byte(out, 34);
}

pub fn format_json(scanned: u64, changed: u64, replacements: u64, with_preview: bool, preview: &[u8]) -> Bytes {
let mut out: Bytes = Bytes::with_capacity((if with_preview {
preview.len() as u64 + 96
} else {
80
}) as usize);
rt::push_bytes(&mut out, "{\"files_scanned\":".as_bytes());
rt::bytes::bytes_::push_u64(&mut out, scanned);
rt::push_bytes(&mut out, ",\"files_changed\":".as_bytes());
rt::bytes::bytes_::push_u64(&mut out, changed);
rt::push_bytes(&mut out, ",\"replacements\":".as_bytes());
rt::bytes::bytes_::push_u64(&mut out, replacements);
if with_preview {
rt::push_bytes(&mut out, ",\"preview\":".as_bytes());
push_json_bytes(&mut out, preview);
}
rt::push_bytes(&mut out, "}\n".as_bytes());
out
}
