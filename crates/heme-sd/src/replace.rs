//! `apps/blood-sd/replace.blood`.
use crate::*;

pub(crate) const NO_END: u64 = u64::MAX;

#[derive(Clone, Copy, Debug)]
pub struct Flags {
pub ignore_case: bool,
pub whole_word: bool,
pub multiline: bool,
pub dot_all: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum WorkMode {
Apply,
Preview,
}

#[derive(Clone, Debug)]
pub enum ReplPart {
Literal(Str),
FullMatch,
}

#[derive(Debug)]
pub enum CapPart {
Literal(Str),
Group(u64),
}

#[derive(Clone, Copy, Debug)]
pub struct StreamMeta {
pub line_safe: bool,
pub strip_nl: bool,
pub can_match_empty: bool,
pub span_local: bool,
}

#[derive(Clone, Debug)]
pub enum SdError {
Help,
Version,
Usage(Str),
BadFlag(Str),
BadRegex { from: u64, to: u64, why: Str },
BadTemplate(Str),
Completion(Str),
}

#[derive(Debug)]
pub enum Engine {
Fixed { needle: Str, repl: Str, whole_word: bool, k1: u64, k2: u64, c1: u8, c2: u8 },
FixedCi { needle_lo: Str, repl: Str, whole_word: bool, has_ks: bool, k1: u64, k2: u64, c1: u8, m1: u8, c2: u8, m2: u8, fallback: Option<heme_regex::Matcher> },
LineLit { needle: Str, repl: Str, start: bool, end: bool, k1: u64, k2: u64, c1: u8, c2: u8 },
ClassRange { lo: u8, hi: u8, repl: Str },
ClassAscii { lo: u64, hi: u64, repl: Str },
PivotPair { l_lo: u64, l_hi: u64, r_lo: u64, r_hi: u64, pivot: u8, swap_byte: Option<u8>, parts: Vec<CapPart> },
PivotAscii { l_lo: u64, l_hi: u64, r_lo: u64, r_hi: u64, pivot: u8, swap_byte: Option<u8>, parts: Vec<CapPart>, matcher: heme_regex::Matcher, pike: heme_regex::Pike, tpl_len: u64, meta: StreamMeta },
LitChain { lead: Str, k1: u64, k2: u64, c1: u8, c2: u8, seg_cnt: u64, c_lo: [u64; 4], c_hi: [u64; 4], seg_cap: [u64; 4], seps: Vec<Str>, parts: Vec<CapPart>, min_len: u64 },
Regex { matcher: heme_regex::Matcher, choice_pike: Option<heme_regex::Pike>, template: Vec<ReplPart>, meta: StreamMeta },
RegexCap { matcher: heme_regex::Matcher, pike: heme_regex::Pike, parts: Vec<CapPart>, tpl_len: u64, lead: Str, meta: StreamMeta, cap1_wrap: Option<(u64, u64)> },
}

#[derive(Debug)]
pub struct ReplaceOut {
pub bytes: Bytes,
pub spans: Vec<heme_regex::Span>,
pub caps: Vec<heme_regex::Captures>,
pub count: u64,
}

/// Reusable scratch buffers for repeated regex replacements across streaming chunks, lines, or files.
#[derive(Debug)]
pub struct ReplaceScratch {
pub spans: Vec<heme_regex::Span>,
pub raw: Vec<heme_regex::Span>,
pub regex: heme_regex::Scratch,
}

impl ReplaceScratch {
pub fn for_engine(engine: &Engine) -> ReplaceScratch {
let re_sc: heme_regex::Scratch = match engine {
Engine::FixedCi { fallback: Some(matcher), .. } => matcher.scratch(),
Engine::PivotAscii { matcher, .. } => matcher.scratch(),
Engine::Regex { matcher, .. } => matcher.scratch(),
Engine::RegexCap { matcher, .. } => matcher.scratch(),
_ => heme_regex::Scratch::new(),
};
ReplaceScratch { spans: Vec::new(), raw: Vec::new(), regex: re_sc }
}
}

#[derive(Clone, Copy, Debug)]
pub struct ChunkStep {
pub count: u64,
pub emitted_to: u64,
}

#[derive(Clone, Copy, Debug)]
pub enum WordEdge {
Any,
Boundary(bool),
}

#[inline(always)]
pub(crate) fn is_ident(b: u8) -> bool {
(b >= b'A' && b <= b'Z') || (b >= b'a' && b <= b'z') || b == b'_' || (b >= b'0' && b <= b'9')
}

#[inline(always)]
pub(crate) fn ascii_bits_has(lo: u64, hi: u64, b: u8) -> bool {
if b < 64 {
(lo.wrapping_shr(b as u64 as u32) & 1) != 0
} else if b < 128 {
(hi.wrapping_shr(b.wrapping_sub(64) as u64 as u32) & 1) != 0
} else {
false
}
}

#[inline]
pub(crate) fn is_digit(b: u8) -> bool {
b >= b'0' && b <= b'9'
}

pub(crate) fn is_meta(b: u8) -> bool {
b == b'\\' || b == b'.' || b == 94 || b == 36 || b == 42 || b == b'+' || b == 63 || b == 40 || b == 41 || b == b'[' || b == b']' || b == b'{' || b == b'}' || b == 124
}

pub(crate) fn empty_out() -> ReplaceOut {
ReplaceOut { bytes: Bytes::new(), spans: Vec::new(), caps: Vec::new(), count: 0 }
}

#[inline]
pub(crate) fn preview_out(spans: Vec<heme_regex::Span>) -> ReplaceOut {
let n: u64 = spans.len() as u64;
if n == 0 {
return empty_out();
}
ReplaceOut { bytes: Bytes::new(), spans, caps: Vec::new(), count: n }
}

#[inline]
pub(crate) fn apply_out(bytes: Bytes, count: u64) -> ReplaceOut {
if count == 0 {
return empty_out();
}
ReplaceOut { bytes, spans: Vec::new(), caps: Vec::new(), count }
}

pub(crate) fn ensure_out_buf(out: &mut Bytes, need: u64) {
let total: u64 = need + 96;
if (out.len() as u64) < total {
out.resize(total as usize, 0);
}
}

#[inline]
pub(crate) fn copy_slice_exact(dst: &mut [u8], wp: u64, src: &[u8], from: u64, len: u64) {
if len == 0 || wp > dst.len() as u64 || len > (dst.len() as u64).wrapping_sub(wp) || from > src.len() as u64 || len > (src.len() as u64).wrapping_sub(from) {
return;
}
if len > 128 {
let _ = rt::slice::copy_from(&mut dst[wp as usize..wp.wrapping_add(len) as usize], &src[from as usize..from.wrapping_add(len) as usize]);
} else if len > 64 {
let t: u64 = len.wrapping_sub(64);
U8x32::load(src, from as usize).store(dst, wp as usize);
U8x32::load(src, from.wrapping_add(32) as usize).store(dst, wp.wrapping_add(32) as usize);
U8x32::load(src, from.wrapping_add(t) as usize).store(dst, wp.wrapping_add(t) as usize);
U8x32::load(src, from.wrapping_add(t).wrapping_add(32) as usize).store(dst, wp.wrapping_add(t).wrapping_add(32) as usize);
} else if len >= 32 {
let t: u64 = len.wrapping_sub(32);
U8x32::load(src, from as usize).store(dst, wp as usize);
U8x32::load(src, from.wrapping_add(t) as usize).store(dst, wp.wrapping_add(t) as usize);
} else if len >= 16 {
let t: u64 = len.wrapping_sub(16);
U8x16::load(src, from as usize).store(dst, wp as usize);
U8x16::load(src, from.wrapping_add(t) as usize).store(dst, wp.wrapping_add(t) as usize);
} else if len >= 8 {
let t: u64 = len.wrapping_sub(8);
store_u64_le(dst, wp, load_u64_le(src, from));
store_u64_le(dst, wp.wrapping_add(t), load_u64_le(src, from.wrapping_add(t)));
} else if len >= 4 {
let t: u64 = len.wrapping_sub(4);
store_u32_le(dst, wp, load_u32_le(src, from));
store_u32_le(dst, wp.wrapping_add(t), load_u32_le(src, from.wrapping_add(t)));
} else {
let mut i: u64 = 0;
while i < len {
dst[wp.wrapping_add(i) as usize] = src[from.wrapping_add(i) as usize];
i = i.wrapping_add(1);
}
}
}

#[inline]
pub(crate) fn write_gap_and_repl_slow(dst: &mut [u8], wp: u64, src: &[u8], pos: u64, gap: u64, rv: U8x32, rlen: u64) -> u64 {
copy_slice_exact(dst, wp, src, pos, gap);
let wp2: u64 = wp.wrapping_add(gap);
if rlen > 0 && wp2 <= dst.len() as u64 && (dst.len() as u64).wrapping_sub(wp2) >= 32 {
rv.store(dst, wp2 as usize);
}
wp2.wrapping_add(rlen)
}

#[inline(always)]
pub(crate) fn write_gap_and_repl32(dst: &mut [u8], wp: u64, src: &[u8], pos: u64, gap: u64, rv: U8x32, rlen: u64) -> u64 {
if gap <= 32 && pos <= src.len() as u64 && (src.len() as u64).wrapping_sub(pos) >= 32 && wp <= dst.len() as u64 && (dst.len() as u64).wrapping_sub(wp) >= 64 {
let (from, to) = (&src[pos as usize..][..32], &mut dst[wp as usize..][..64]);
U8x32::load(from, 0).store(to, 0);
if rlen > 0 {
rv.store(to, gap as usize);
}
wp.wrapping_add(gap).wrapping_add(rlen)
} else if gap <= 64 && pos <= src.len() as u64 && (src.len() as u64).wrapping_sub(pos) >= 64 && wp <= dst.len() as u64 && (dst.len() as u64).wrapping_sub(wp) >= 96 {
let (from, to) = (&src[pos as usize..][..64], &mut dst[wp as usize..][..96]);
U8x32::load(from, 0).store(to, 0);
U8x32::load(from, 32).store(to, 32);
if rlen > 0 {
rv.store(to, gap as usize);
}
wp.wrapping_add(gap).wrapping_add(rlen)
} else {
write_gap_and_repl_slow(dst, wp, src, pos, gap, rv, rlen)
}
}

#[inline(always)]
pub(crate) fn write_slice32(dst: &mut [u8], wp: u64, src: &[u8], from: u64, len: u64) -> u64 {
if len <= 32 && from <= src.len() as u64 && (src.len() as u64).wrapping_sub(from) >= 32 && wp <= dst.len() as u64 && (dst.len() as u64).wrapping_sub(wp) >= 32 {
U8x32::load(src, from as usize).store(dst, wp as usize);
} else {
copy_slice_exact(dst, wp, src, from, len);
}
wp.wrapping_add(len)
}

pub fn push_engine_repl(out: &mut Bytes, engine: &Engine, orig: &[u8], sp: heme_regex::Span, caps: &Vec<heme_regex::Captures>, idx: u64) {
match engine {
Engine::Fixed { repl, .. } => rt::push_bytes(out, repl.as_bytes()),
Engine::FixedCi { repl, .. } => rt::push_bytes(out, repl.as_bytes()),
Engine::LineLit { repl, .. } => rt::push_bytes(out, repl.as_bytes()),
Engine::ClassRange { repl, .. } => rt::push_bytes(out, repl.as_bytes()),
Engine::ClassAscii { repl, .. } => rt::push_bytes(out, repl.as_bytes()),
Engine::PivotPair { pivot, parts, .. } => push_pivot_parts(out, parts, orig, sp.lo, rt::bytes::find_byte(orig, sp.lo, sp.hi, *pivot), sp.hi),
Engine::PivotAscii { pivot, parts, .. } => if idx < caps.len() as u64 {
push_cap_parts(out, parts, orig, &caps[idx as usize]);
} else {
push_pivot_parts(out, parts, orig, sp.lo, rt::bytes::find_byte(orig, sp.lo, sp.hi, *pivot), sp.hi);
},
Engine::LitChain { lead, seg_cnt, c_lo, c_hi, seg_cap, seps, parts, .. } => push_litchain_parts(out, orig, sp.lo, sp.hi, lead.len() as u64, *seg_cnt, *c_lo, *c_hi, *seg_cap, seps, parts),
Engine::Regex { template, .. } => { for p in template.iter() {
match p {
ReplPart::Literal(text) => rt::push_bytes(out, text.as_bytes()),
ReplPart::FullMatch => rt::push_bytes(out, &orig[sp.lo as usize..sp.hi as usize]),
}
} },
Engine::RegexCap { parts, .. } => push_cap_parts(out, parts, orig, &caps[idx as usize]),
}
}

pub(crate) fn can_stream_engine(engine: &Engine) -> bool {
match engine {
Engine::Fixed { needle, .. } => !needle.is_empty(),
Engine::FixedCi { needle_lo, .. } => !needle_lo.is_empty(),
Engine::Regex { meta, .. } => meta.line_safe,
Engine::RegexCap { meta, .. } => meta.line_safe,
_ => true,
}
}

pub(crate) fn engine_can_match_empty(engine: &Engine) -> bool {
match engine {
Engine::Fixed { needle, .. } => needle.is_empty(),
Engine::Regex { meta, .. } => meta.can_match_empty,
Engine::RegexCap { meta, .. } => meta.can_match_empty,
_ => false,
}
}

pub(crate) fn rfind_nl_end(d: &[u8], min_pos: u64) -> u64 {
if min_pos >= d.len() as u64 {
return 0;
}
match rt::bytes::rfind_byte(&d[min_pos as usize..d.len()], NL) {
Some(off) => min_pos + off + 1,
None => 0,
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StreamRes {
pub count: u64,
pub consumed: u64,
pub out_len: u64,
pub used_out: bool,
pub set_pending_eof: bool,
}

pub(crate) fn empty_stream_res() -> StreamRes {
StreamRes { count: 0, consumed: 0, out_len: 0, used_out: false, set_pending_eof: false }
}

pub(crate) fn line_chunk_end(d: &[u8], eof: bool, no_nl_to: u64) -> Option<u64> {
let slice_end: u64 = if eof {
d.len() as u64
} else {
rfind_nl_end(d, no_nl_to)
};
if !eof && slice_end == 0 {
None
} else {
Some(slice_end)
}
}

#[inline]
pub(crate) fn line_buf_step(cnt: u64, slice_end: u64, written: u64) -> StreamRes {
StreamRes { count: cnt, consumed: slice_end, out_len: written, used_out: cnt > 0, set_pending_eof: false }
}

#[inline]
pub(crate) fn finish_line_regex_step(cnt: u64, slice_end: u64, strip: bool, can_match_empty: bool, out_buf: &mut Bytes) -> StreamRes {
if cnt > 0 && strip {
rt::push_byte(out_buf, NL);
}
StreamRes { count: cnt, consumed: slice_end, out_len: if cnt > 0 {
out_buf.len() as u64
} else {
0
}, used_out: cnt > 0, set_pending_eof: strip && can_match_empty }
}

/// Patches `input` in place when `engine` supports equal-length direct mutation (non-empty `Fixed`,
/// non-empty `FixedCi` when no `U+017F`/`U+212A` fallback applies, `LineLit`, `PivotPair` with a
/// single-byte swap, or `PivotAscii` with a single-byte swap on ASCII); returns `.None` otherwise.
pub(crate) fn try_patch_in_place(engine: &Engine, input: &mut Bytes, max_repl: u64) -> Option<u64> {
match engine {
Engine::Fixed { needle, repl, whole_word, k1, k2, c1, c2 } if !needle.is_empty() && repl.len() == needle.len() => Some(patch_fixed_in_place(input, needle, *k1, *k2, *c1, *c2, repl, *whole_word, max_repl)),
Engine::FixedCi { needle_lo, repl, whole_word, has_ks, k1, k2, c1, m1, c2, m2, .. } if !needle_lo.is_empty() && repl.len() == needle_lo.len() && (!*has_ks || !has_ks_utf8(input)) => Some({ let starts = if input.len() >= needle_lo.len() {
input.len() as u64 - needle_lo.len() as u64 + 1
} else {
0
}; let flush_min = input.len() as u64; patch_fixed_ci_chunk(input, starts, flush_min, needle_lo, *k1, *k2, *c1, *m1, *c2, *m2, repl, if *whole_word {
WordEdge::Boundary(false)
} else {
WordEdge::Any
}, max_repl) }.0.count),
Engine::LineLit { needle, repl, start, end, k1, k2, c1, c2 } if repl.len() == needle.len() => Some({ let n = input.len() as u64; patch_line_lit_in_place(input, n, needle, *start, *end, *k1, *k2, *c1, *c2, repl, max_repl) }),
Engine::PivotPair { l_lo, l_hi, r_lo, r_hi, pivot, swap_byte: Some(rb), .. } => Some({ let limit = input.len() as u64; patch_pivot_byte_in_place(input, limit, *l_lo, *l_hi, *pivot, *r_lo, *r_hi, *rb, max_repl) }),
Engine::PivotAscii { l_lo, l_hi, r_lo, r_hi, pivot, swap_byte: Some(rb), .. } if rt::bytes::is_ascii(input) => Some({ let limit = input.len() as u64; patch_pivot_byte_in_place(input, limit, *l_lo, *l_hi, *pivot, *r_lo, *r_hi, *rb, max_repl) }),
_ => None,
}
}

pub(crate) fn step_stream_chunk(engine: &Engine, in_buf: &mut Bytes, eof: bool, no_nl_to: u64, rem: u64, prev_word: &mut bool, hits_buf: &mut Vec<u64>, pike_work: &mut Option<heme_regex::PikeWork>, re_scratch: &mut ReplaceScratch, out_buf: &mut Bytes) -> StreamRes {
if let Engine::Fixed { needle, repl, whole_word, k1, k2, c1, c2 } = engine {
return step_fixed_chunk(in_buf, eof, rem, prev_word, needle, repl, *whole_word, *k1, *k2, *c1, *c2, hits_buf, out_buf);
}
if let Engine::FixedCi { needle_lo, repl, whole_word, has_ks: false, k1, k2, c1, m1, c2, m2, .. } = engine {
return step_fixed_ci_chunk(in_buf, eof, rem, prev_word, needle_lo, repl, *whole_word, *k1, *k2, *c1, *m1, *c2, *m2, hits_buf, out_buf);
}
let Some(slice_end) = line_chunk_end(in_buf, eof, no_nl_to) else {
return empty_stream_res();
};
match engine {
Engine::Fixed { .. } => empty_stream_res(),
Engine::FixedCi { needle_lo, repl, whole_word, k1, k2, c1, m1, c2, m2, fallback, .. } => {
if slice_end == 0 {
return empty_stream_res();
}
if !has_ks_utf8(&in_buf[..slice_end as usize]) {
let starts: u64 = if slice_end >= needle_lo.len() as u64 {
slice_end - needle_lo.len() as u64 + 1
} else {
0
};
let edge: WordEdge = if *whole_word {
WordEdge::Boundary(false)
} else {
WordEdge::Any
};
if repl.len() == needle_lo.len() {
let (step, _) = patch_fixed_ci_chunk(in_buf, starts, slice_end, needle_lo, *k1, *k2, *c1, *m1, *c2, *m2, repl, edge, rem);
return StreamRes { count: step.count, consumed: slice_end, out_len: 0, used_out: false, set_pending_eof: false };
}
let d = &*in_buf;
let (step, written) = replace_fixed_ci_chunk_buf(&d[..slice_end as usize], starts, slice_end, needle_lo, *k1, *k2, *c1, *m1, *c2, *m2, repl, edge, rem, hits_buf, out_buf);
return line_buf_step(step.count, slice_end, written);
}
if let Some(matcher) = fallback {
let tpl: Vec<ReplPart> = if !repl.is_empty() {
vec![ReplPart::Literal(rt::owned(&repl))]
} else {
Vec::new()
};
let cnt: u64 = replace_regex_into(matcher, &None, !*whole_word, &tpl, &in_buf[..slice_end as usize], rem, re_scratch, out_buf);
line_buf_step(cnt, slice_end, if cnt > 0 {
out_buf.len() as u64
} else {
0
})
} else {
empty_stream_res()
}
},
Engine::LineLit { needle, repl, start, end, k1, k2, c1, c2 } => {
if slice_end == 0 {
return empty_stream_res();
}
if repl.len() == needle.len() {
let cnt: u64 = patch_line_lit_in_place(in_buf, slice_end, needle, *start, *end, *k1, *k2, *c1, *c2, repl, rem);
return StreamRes { count: cnt, consumed: slice_end, out_len: 0, used_out: false, set_pending_eof: false };
}
let cnt: u64 = replace_line_lit_into(&in_buf[..slice_end as usize], needle, *start, *end, *k1, *k2, *c1, *c2, repl, rem, hits_buf, out_buf);
line_buf_step(cnt, slice_end, if cnt > 0 {
out_buf.len() as u64
} else {
0
})
},
Engine::LitChain { lead, k1, k2, c1, c2, seg_cnt, c_lo, c_hi, seg_cap, seps, parts, min_len } => {
if slice_end == 0 {
return empty_stream_res();
}
let cnt: u64 = replace_litchain_into(&in_buf[..slice_end as usize], lead, *k1, *k2, *c1, *c2, *seg_cnt, *c_lo, *c_hi, *seg_cap, seps, parts, *min_len, rem, out_buf);
line_buf_step(cnt, slice_end, if cnt > 0 {
out_buf.len() as u64
} else {
0
})
},
Engine::ClassRange { lo, hi, repl } => {
if slice_end == 0 {
return empty_stream_res();
}
let d = &*in_buf;
let (cnt, written) = replace_class_range_buf(&d[..slice_end as usize], *lo, *hi, repl, rem, out_buf);
line_buf_step(cnt, slice_end, written)
},
Engine::ClassAscii { lo, hi, repl } => {
if slice_end == 0 {
return empty_stream_res();
}
let d = &*in_buf;
let (cnt, written) = replace_class_ascii_buf(&d[..slice_end as usize], *lo, *hi, repl, rem, out_buf);
line_buf_step(cnt, slice_end, written)
},
Engine::PivotPair { l_lo, l_hi, r_lo, r_hi, pivot, swap_byte, parts } => step_pivot_chunk(in_buf, slice_end, *l_lo, *l_hi, *pivot, *r_lo, *r_hi, *swap_byte, parts, rem, out_buf),
Engine::PivotAscii { l_lo, l_hi, r_lo, r_hi, pivot, swap_byte, parts, matcher, pike, tpl_len, meta } => {
if slice_end == 0 {
return empty_stream_res();
}
if rt::bytes::is_ascii(&in_buf[..slice_end as usize]) {
return step_pivot_chunk(in_buf, slice_end, *l_lo, *l_hi, *pivot, *r_lo, *r_hi, *swap_byte, parts, rem, out_buf);
}
let cnt: u64 = step_cap_with_work(matcher, pike, parts, *tpl_len, "", meta.span_local, None, &in_buf[..slice_end as usize], rem, pike_work, re_scratch, out_buf);
line_buf_step(cnt, slice_end, if cnt > 0 {
out_buf.len() as u64
} else {
0
})
},
Engine::Regex { matcher, choice_pike, template, meta } => {
let strip: bool = !eof && meta.strip_nl && slice_end > 0;
let seg_end: u64 = if strip {
slice_end - 1
} else {
slice_end
};
let d = &*in_buf;
let cnt: u64 = replace_regex_into(matcher, choice_pike, meta.span_local, template, &d[..seg_end as usize], rem, re_scratch, out_buf);
finish_line_regex_step(cnt, slice_end, strip, meta.can_match_empty, out_buf)
},
Engine::RegexCap { matcher, pike, parts, tpl_len, lead, meta, cap1_wrap } => {
let strip: bool = !eof && meta.strip_nl && slice_end > 0;
let seg_end: u64 = if strip {
slice_end - 1
} else {
slice_end
};
let d = &*in_buf;
let cnt: u64 = step_cap_with_work(matcher, pike, parts, *tpl_len, lead, meta.span_local, *cap1_wrap, &d[..seg_end as usize], rem, pike_work, re_scratch, out_buf);
finish_line_regex_step(cnt, slice_end, strip, meta.can_match_empty, out_buf)
},
}
}

pub(crate) fn step_pivot_chunk(in_buf: &mut Bytes, slice_end: u64, l_lo: u64, l_hi: u64, pivot: u8, r_lo: u64, r_hi: u64, swap_byte: Option<u8>, parts: &Vec<CapPart>, rem: u64, out_buf: &mut Bytes) -> StreamRes {
if slice_end == 0 {
return empty_stream_res();
}
if let Some(rb) = swap_byte {
let cnt: u64 = patch_pivot_byte_in_place(in_buf, slice_end, l_lo, l_hi, pivot, r_lo, r_hi, rb, rem);
return StreamRes { count: cnt, consumed: slice_end, out_len: 0, used_out: false, set_pending_eof: false };
}
let d = &*in_buf;
let (cnt, written) = replace_pivot_buf(&d[..slice_end as usize], l_lo, l_hi, pivot, r_lo, r_hi, parts, rem, out_buf);
line_buf_step(cnt, slice_end, written)
}

pub(crate) fn step_cap_with_work(matcher: &heme_regex::Matcher, pike: &heme_regex::Pike, parts: &Vec<CapPart>, tpl_len: u64, lead: &str, span_local: bool, cap1_wrap: Option<(u64, u64)>, input: &[u8], rem: u64, pike_work: &mut Option<heme_regex::PikeWork>, re_scratch: &mut ReplaceScratch, out_buf: &mut Bytes) -> u64 {
match pike_work.take() {
Some(value) => {
let mut w: heme_regex::PikeWork = value;
let c: u64 = replace_captures_into(matcher, pike, parts, tpl_len, lead, span_local, cap1_wrap, input, rem, &mut w, re_scratch, out_buf);
*pike_work = Some(w);
c
},
None => {
*pike_work = None;
0
},
}
}

pub(crate) fn preview_engine(engine: &Engine, input: &[u8], max_repl: u64, sc: &mut ReplaceScratch) -> ReplaceOut {
match engine {
Engine::Fixed { needle, repl, whole_word, k1, k2, c1, c2 } => {
if needle.is_empty() {
return replace_empty_needle(input, repl, max_repl, false);
}
preview_out(collect_fixed_spans(input, needle, *k1, *k2, *c1, *c2, *whole_word, max_repl))
},
Engine::FixedCi { needle_lo, whole_word, has_ks, k1, k2, c1, m1, c2, m2, fallback, .. } => {
if *has_ks && has_ks_utf8(input) && let Some(matcher) = fallback {
let mut spans: Vec<heme_regex::Span> = Vec::new();
collect_regex_spans_into(matcher, &None, !*whole_word, input, max_repl, &mut sc.raw, &mut sc.regex, &mut spans);
return preview_out(spans);
}
preview_out(collect_fixed_ci_spans(input, needle_lo, *k1, *k2, *c1, *m1, *c2, *m2, *whole_word, max_repl))
},
Engine::LineLit { needle, start, end, k1, k2, c1, c2, .. } => preview_out(collect_line_lit_spans(input, needle, *start, *end, *k1, *k2, *c1, *c2, max_repl)),
Engine::LitChain { lead, k1, k2, c1, c2, seg_cnt, c_lo, c_hi, seg_cap, seps, .. } => preview_out(collect_litchain_spans(input, lead, *k1, *k2, *c1, *c2, *seg_cnt, *c_lo, *c_hi, *seg_cap, seps, max_repl)),
Engine::ClassRange { lo, hi, .. } => preview_out(collect_class_spans(input, max_repl, |b| b >= *lo && b <= *hi)),
Engine::ClassAscii { lo, hi, .. } => preview_out(collect_class_spans(input, max_repl, |b| ascii_bits_has(*lo, *hi, b))),
Engine::PivotPair { l_lo, l_hi, r_lo, r_hi, pivot, .. } => preview_out(collect_pivot_spans(input, *l_lo, *l_hi, *pivot, *r_lo, *r_hi, max_repl)),
Engine::PivotAscii { l_lo, l_hi, r_lo, r_hi, pivot, matcher, pike, meta, .. } => if rt::bytes::is_ascii(input) {
preview_out(collect_pivot_spans(input, *l_lo, *l_hi, *pivot, *r_lo, *r_hi, max_repl))
} else {
preview_captures(matcher, pike, "", meta.span_local, input, max_repl, sc)
},
Engine::Regex { matcher, choice_pike, meta, .. } => {
let mut spans: Vec<heme_regex::Span> = Vec::new();
collect_regex_spans_into(matcher, choice_pike, meta.span_local, input, max_repl, &mut sc.raw, &mut sc.regex, &mut spans);
preview_out(spans)
},
Engine::RegexCap { matcher, pike, lead, meta, .. } => preview_captures(matcher, pike, lead, meta.span_local, input, max_repl, sc),
}
}

pub(crate) fn apply_engine_into(engine: &Engine, input: &[u8], max_repl: u64, sc: &mut ReplaceScratch, out: &mut Bytes) -> u64 {
match engine {
Engine::Fixed { needle, repl, whole_word, k1, k2, c1, c2 } => replace_fixed_into(input, needle, *k1, *k2, *c1, *c2, repl, *whole_word, max_repl, out),
Engine::FixedCi { needle_lo, repl, whole_word, has_ks, k1, k2, c1, m1, c2, m2, fallback } => {
if *has_ks && has_ks_utf8(input) && let Some(matcher) = fallback {
let tpl: Vec<ReplPart> = if !repl.is_empty() {
vec![ReplPart::Literal(rt::owned(&repl))]
} else {
Vec::new()
};
return replace_regex_into(matcher, &None, !*whole_word, &tpl, input, max_repl, sc, out);
}
if needle_lo.is_empty() || input.len() < needle_lo.len() {
return 0;
}
let mut hits: Vec<u64> = Vec::new();
let (step, written) = replace_fixed_ci_chunk_buf(input, input.len() as u64 - needle_lo.len() as u64 + 1, input.len() as u64, needle_lo, *k1, *k2, *c1, *m1, *c2, *m2, repl, if *whole_word {
WordEdge::Boundary(false)
} else {
WordEdge::Any
}, max_repl, &mut hits, out);
if step.count > 0 {
out.truncate(written as usize);
}
step.count
},
Engine::LineLit { needle, repl, start, end, k1, k2, c1, c2 } => {
let mut hits: Vec<u64> = Vec::new();
replace_line_lit_into(input, needle, *start, *end, *k1, *k2, *c1, *c2, repl, max_repl, &mut hits, out)
},
Engine::LitChain { lead, k1, k2, c1, c2, seg_cnt, c_lo, c_hi, seg_cap, seps, parts, min_len } => replace_litchain_into(input, lead, *k1, *k2, *c1, *c2, *seg_cnt, *c_lo, *c_hi, *seg_cap, seps, parts, *min_len, max_repl, out),
Engine::ClassRange { lo, hi, repl } => replace_class_range_into(input, *lo, *hi, repl, max_repl, out),
Engine::ClassAscii { lo, hi, repl } => replace_class_ascii_into(input, *lo, *hi, repl, max_repl, out),
Engine::PivotPair { l_lo, l_hi, r_lo, r_hi, pivot, parts, .. } => replace_pivot_into(input, *l_lo, *l_hi, *pivot, *r_lo, *r_hi, parts, max_repl, out),
Engine::PivotAscii { l_lo, l_hi, r_lo, r_hi, pivot, parts, matcher, pike, tpl_len, meta, .. } => if rt::bytes::is_ascii(input) {
replace_pivot_into(input, *l_lo, *l_hi, *pivot, *r_lo, *r_hi, parts, max_repl, out)
} else {
let mut w: heme_regex::PikeWork = pike.work();
replace_captures_into(matcher, pike, parts, *tpl_len, "", meta.span_local, None, input, max_repl, &mut w, sc, out)
},
Engine::Regex { matcher, choice_pike, template, meta } => replace_regex_into(matcher, choice_pike, meta.span_local, template, input, max_repl, sc, out),
Engine::RegexCap { matcher, pike, parts, tpl_len, lead, meta, cap1_wrap } => {
let mut w: heme_regex::PikeWork = pike.work();
replace_captures_into(matcher, pike, parts, *tpl_len, lead, meta.span_local, *cap1_wrap, input, max_repl, &mut w, sc, out)
},
}
}

/// Non-overlapping left-to-right replace; allocates no output buffer when `count == 0` or `Preview`.
pub(crate) fn replace_bytes(engine: &Engine, input: &[u8], max_repl: u64, mode: WorkMode) -> ReplaceOut {
let mut sc: ReplaceScratch = ReplaceScratch::for_engine(engine);
replace_bytes_scratch(engine, input, max_repl, mode, &mut sc)
}

/// Like [[replace_bytes]], reusing `sc`'s span and regex scratch buffers across calls.
pub fn replace_bytes_scratch(engine: &Engine, input: &[u8], max_repl: u64, mode: WorkMode, sc: &mut ReplaceScratch) -> ReplaceOut {
if let Engine::Fixed { needle, repl, .. } = engine && needle.is_empty() {
return replace_empty_needle(input, repl, max_repl, matches!(mode, WorkMode::Apply));
}
if matches!(mode, WorkMode::Preview) {
return preview_engine(engine, input, max_repl, sc);
}
let mut out: Bytes = Bytes::new();
let count: u64 = apply_engine_into(engine, input, max_repl, sc, &mut out);
apply_out(out, count)
}
