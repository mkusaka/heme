//! `pkg/md/render_html.blood`.
use crate::*;

/// Writes the escaped entity for `b` using one little-endian 8-byte store; caller guarantees
/// `bp + 8 <= buf.len`.
#[inline(always)]
pub(crate) fn stage_html_entity(buf: &mut [u8], bp: u64, b: u8) -> u64 {
let (w, len): (u64, u64) = match b {
60 => (0x3b74_6c26, 4),
62 => (0x3b74_6726, 4),
38 => (0x3b_706d_6126, 5),
34 => (0x3b74_6f75_7126, 6),
0 => (0xbd_bfef, 3),
_ => (0x3b_3933_2326, 5),
};
store_u64_le(buf, bp, w);
bp.wrapping_add(len)
}

/// Escapes `bs[first..]` via a 512-byte stack buffer flushed whenever `bp > 312`.
/// A clean prefix `first <= 256` is staged inline (`bp <= 262 <= 312` after the first entity).
/// One 32-byte input block expands to at most `32 * 6 = 192` bytes, so every 8-byte slop store
/// stays within `312 + 31 * 6 + 8 = 506 <= 512` and all source indices stay in `0..=bs.len`.
pub(crate) fn rh_escape_slow(o: &mut Vec<u8>, bs: &[u8], first: u64, xhtml: bool) {
let n: u64 = bs.len() as u64;
let mut buf: [u8; 512] = [0u8; 512];
let mut bp: u64 = 0;
if first > 0 {
if first <= 256 {
stage_copy(&mut buf, 0, &bs[..first as usize]);
bp = first;
} else {
let _ = stage_flush_put(o, &buf, 0, &bs[..first as usize]);
}
}
let extra: u8 = if xhtml {
38
} else {
39
};
let e32 = U8x32::splat(extra);
bp = stage_html_entity(&mut buf, bp, bs[first as usize]);
let mut p: u64 = first.wrapping_add(1);
if n >= 32 {
let lim32: u64 = n.wrapping_sub(32);
while p <= lim32 {
if bp > 312 {
stage_flush(o, &buf, &mut bp);
}
let v = U8x32::load(bs, p as usize);
let mut m: u64 = (xhtml_mask32_v(v) | v.eq(e32)).bitmask() as u64;
if m == 0 {
v.store(&mut buf, bp as usize);
bp = bp.wrapping_add(32);
} else {
let mut seg: u64 = p;
while m != 0 {
let hit: u64 = p.wrapping_add(m.trailing_zeros() as u64);
m = m & m.wrapping_sub(1);
let len: u64 = hit.wrapping_sub(seg);
if len > 0 {
if len <= 8 && seg.wrapping_add(8) <= n {
store_u64_le(&mut buf, bp, load_u64_le(bs, seg));
} else {
stage_copy32(&mut buf, bp, &bs[seg as usize..hit as usize]);
}
bp = bp.wrapping_add(len);
}
bp = stage_html_entity(&mut buf, bp, bs[hit as usize]);
seg = hit.wrapping_add(1);
}
let end32: u64 = p.wrapping_add(32);
let tail: u64 = end32.wrapping_sub(seg);
if tail > 0 {
if tail <= 8 && seg.wrapping_add(8) <= n {
store_u64_le(&mut buf, bp, load_u64_le(bs, seg));
} else {
stage_copy32(&mut buf, bp, &bs[seg as usize..end32 as usize]);
}
bp = bp.wrapping_add(tail);
}
}
p = p.wrapping_add(32);
}
}
if p < n {
if bp > 312 {
stage_flush(o, &buf, &mut bp);
}
let mut seg: u64 = p;
while p < n {
let b: u8 = bs[p as usize];
if b == extra || is_xhtml_escape(b) {
if p > seg {
stage_copy32(&mut buf, bp, &bs[seg as usize..p as usize]);
bp = bp.wrapping_add(p.wrapping_sub(seg));
}
bp = stage_html_entity(&mut buf, bp, b);
seg = p.wrapping_add(1);
}
p = p.wrapping_add(1);
}
if seg < n {
stage_copy32(&mut buf, bp, &bs[seg as usize..n as usize]);
bp = bp.wrapping_add(n.wrapping_sub(seg));
}
}
o.extend_from_slice(&buf[..bp as usize]);
}

pub(crate) fn rh_escape_xhtml(o: &mut Vec<u8>, bs: &[u8]) {
let n: u64 = bs.len() as u64;
if n == 0 {
return;
}
let mut hit: u64 = 0;
if n < 16 {
while hit < n && !is_xhtml_escape(bs[hit as usize]) {
hit = hit.wrapping_add(1);
}
} else {
hit = xhtml_special_at(bs, 0, n);
}
if hit == n {
o.extend_from_slice(bs);
return;
}
rh_escape_slow(o, bs, hit, true);
}

pub(crate) fn rh_escape_html(o: &mut Vec<u8>, bs: &[u8]) {
let n: u64 = bs.len() as u64;
if n == 0 {
return;
}
let mut hit: u64 = 0;
if n < 16 {
while hit < n && !is_html_escape(bs[hit as usize]) {
hit = hit.wrapping_add(1);
}
} else {
hit = html_special_at(bs, 0, n);
}
if hit == n {
o.extend_from_slice(bs);
return;
}
rh_escape_slow(o, bs, hit, false);
}

#[inline(always)]
pub(crate) fn rh_escape(o: &mut Vec<u8>, bs: &[u8], mode: RenderMode) {
if matches!(mode, RenderMode::Xhtml) {
rh_escape_xhtml(o, bs);
} else {
rh_escape_html(o, bs);
}
}

/// Emits raw HTML bytes with NUL (`\x00`) replaced by `U+FFFD` per CommonMark §2.3.
pub(crate) fn rh_raw_no_nul(o: &mut Vec<u8>, bs: &[u8]) {
let n: u64 = bs.len() as u64;
let mut at: u64 = 0;
loop {
let hit: u64 = rt::bytes::find_byte(bs, at, n, 0);
if at < hit {
o.extend_from_slice(&bs[at as usize..hit as usize]);
}
if hit >= n {
break;
}
o.extend_from_slice(b"\xef\xbf\xbd");
at = hit.wrapping_add(1);
}
}

/// Reusable scratch arenas plus per-document heading slug counts shared across `to_html_with`
/// and `HtmlStream`.
#[derive(Clone, Debug)]
pub(crate) struct HtmScratch {
pub(crate) blk: Inlines,
pub(crate) slugs: OrderedMap<Str, u64>,
pub(crate) first_slug: Str,
}

pub(crate) fn htm_scratch_new() -> HtmScratch {
HtmScratch { blk: block_scratch_new(), slugs: OrderedMap::new(), first_slug: Str::new() }
}

#[inline(always)]
pub(crate) fn htm_open_bytes(tag: Tag) -> &'static [u8] {
match tag {
Tag::Em => &b"<em>"[..],
Tag::Strong => &b"<strong>"[..],
Tag::Del => &b"<del>"[..],
}
}

#[inline(always)]
pub(crate) fn htm_close_bytes(tag: Tag) -> &'static [u8] {
match tag {
Tag::Em => &b"</em>"[..],
Tag::Strong => &b"</strong>"[..],
Tag::Del => &b"</del>"[..],
}
}

#[inline(always)]
pub(crate) fn html_mode(opts: Options) -> RenderMode {
if matches!(opts.flavor, Flavor::Document) {
RenderMode::Html
} else {
RenderMode::Xhtml
}
}

#[inline(always)]
pub(crate) fn trust_urls(opts: Options) -> bool {
opts.unsafe_html && !matches!(opts.flavor, Flavor::Document)
}

/// Bytes copied verbatim inside XHTML/CommonMark/GFM URL attributes (ASCII alnum plus
/// `! # $ % ( ) * + , - . / : ; = ? @ _ ~`).
pub(crate) const URL_SAFE: [u8; 256] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 1, 1, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

pub(crate) const URL_BAD_LOW32: [u8; 32] = [0x10, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x28, 0x2a, 0x28, 0x0a, 0x00, 0x10, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x28, 0x2a, 0x28, 0x0a, 0x00];

pub(crate) const URL_BAD_HIGH32: [u8; 32] = [0x00, 0x00, 0x01, 0x02, 0x00, 0x08, 0x10, 0x20, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x00, 0x08, 0x10, 0x20, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];

#[inline(always)]
pub(crate) fn url_unsafe_at(s: &[u8], from: u64) -> u64 {
let n = s.len() as u64;
let mut i = from;
if n.wrapping_sub(i) >= 32 {
let u_lo = U8x32::from_array(URL_BAD_LOW32);
let u_hi = U8x32::from_array(URL_BAD_HIGH32);
while n.wrapping_sub(i) >= 32 {
let v = U8x32::load(s, i as usize);
let oor = (v - U8x32::splat(33)).gt(U8x32::splat(93u8));
let m = (oor | (!plain_nibble_vec32(v, u_lo, u_hi).eq(U8x32::splat(0u8)))).bitmask() as u64;
if m != 0 {
return i.wrapping_add(m.trailing_zeros() as u64);
}
i = i.wrapping_add(32);
}
}
if n.wrapping_sub(i) >= 16 {
let v = U8x16::load(s, i as usize);
let lo = U8x16::load(&URL_BAD_LOW32, 0).swizzle(v & U8x16::splat(15));
let hi = U8x16::load(&URL_BAD_HIGH32, 0).swizzle(v >> U8x16::splat(4));
let oor = (v - U8x16::splat(33)).gt(U8x16::splat(93u8));
let m = (oor | (!(lo & hi).eq(U8x16::splat(0u8)))).bitmask() as u64;
if m != 0 {
return i.wrapping_add(m.trailing_zeros() as u64);
}
i = i.wrapping_add(16);
}
while i < n && URL_SAFE[s[i as usize] as u64 as usize] != 0 {
i = i.wrapping_add(1);
}
i
}

/// Encode bytes, not Unicode scalars. Preserve already present percent escapes;
/// ampersands and apostrophes are HTML attribute escapes, not URL escapes.
pub(crate) fn html_url(o: &mut Vec<u8>, s: &[u8], mode: RenderMode) {
if matches!(mode, RenderMode::Html) {
rh_escape(o, s, mode);
return;
}
let n = s.len() as u64;
let mut st: u64 = 0;
loop {
let i = url_unsafe_at(s, st);
if i > st {
o.extend_from_slice(&s[st as usize..i as usize]);
}
if i >= n {
break;
}
let b = s[i as usize];
if b == b'&' {
o.extend_from_slice(b"&amp;");
} else if b == b'\'' {
o.extend_from_slice(b"&#x27;");
} else if b == 0 {
o.extend_from_slice(b"%EF%BF%BD");
} else {
let esc: [u8; 3] = [b'%', rt::enc::hex_digit_in(b as u64 >> 4, Case::Upper), rt::enc::hex_digit_in(b as u64, Case::Upper)];
o.extend_from_slice(&esc);
}
st = i.wrapping_add(1);
}
}

/// GFM tagfilter changes only the opening '<' of the disallowed element,
/// including occurrences in an otherwise opaque HTML block.
pub(crate) fn html_raw(o: &mut Vec<u8>, s: &[u8], opts: Options) {
if !opts.unsafe_html {
rh_escape(o, s, html_mode(opts));
return;
}
if !matches!(opts.flavor, Flavor::Gfm) {
rh_raw_no_nul(o, s);
return;
}
let n: u64 = s.len() as u64;
let nul_at: u64 = rt::bytes::find_byte(s, 0, n, 0);
let mut st: u64 = 0;
let mut i: u64 = 0;
while i < n {
let hit = rt::bytes::find_byte(s, i, n, b'<');
if hit == n {
break;
}
if gfm_disallowed_tag(&s[hit as usize..n as usize]) {
if nul_at >= hit {
o.extend_from_slice(&s[st as usize..hit as usize]);
} else {
rh_raw_no_nul(o, &s[st as usize..hit as usize]);
}
o.extend_from_slice(b"&lt;");
st = hit + 1;
}
i = hit + 1;
}
if nul_at >= n {
o.extend_from_slice(&s[st as usize..n as usize]);
} else {
rh_raw_no_nul(o, &s[st as usize..n as usize]);
}
}

#[inline]
pub(crate) fn html_title(o: &mut Vec<u8>, s: &[u8], sc: &InlScratch, target: Target, mode: RenderMode) {
if let Some(t) = target.title {
let bytes = target_bytes(s, sc, target.origin);
o.extend_from_slice(b" title=\"");
rh_escape(o, &bytes[t.start as usize..t.end as usize], mode);
o.push(b'"');
}
}

pub(crate) fn html_auto(o: &mut Vec<u8>, url: &[u8], kind: AutoKind, opts: Options, inside: bool) {
let mode = html_mode(opts);
let prefixed = matches!(kind, AutoKind::Email | AutoKind::Www);
let link = !inside && (prefixed || trust_urls(opts) || safe_url_bytes(url));
if link {
o.extend_from_slice(b"<a href=\"");
match kind {
AutoKind::Email => o.extend_from_slice(b"mailto:"),
AutoKind::Www => o.extend_from_slice(b"http://"),
AutoKind::Uri | AutoKind::Address => {},
}
html_url(o, url, mode);
o.extend_from_slice(b"\">");
}
rh_escape(o, url, mode);
if link {
o.extend_from_slice(b"</a>");
}
}

#[inline]
pub(crate) fn htm_inline_with_probe(o: &mut Vec<u8>, s: &[u8], probe: u64, opts: Options, sc: &mut InlScratch) {
let min_st: u64 = auto_probe_min_start(s, 0, probe);
if min_st > 0 {
let hit: u64 = inl_special_at_b(s, 0, min_st);
if hit < min_st && (s[hit as usize] == b'[' || s[hit as usize] == 96 || (s[hit as usize] == b'!' && hit.wrapping_add(1) < s.len() as u64 && s[hit.wrapping_add(1) as usize] == b'[')) {
inl_parse_rest_probe(s, 0, hit, probe, sc);
htm_emit_parsed(o, s, opts, sc);
return;
}
}
htm_inline_with_bare(o, s, bare_next_from(s, 0, probe), probe, opts, sc);
}

/// Plain text and code spans before the first structural marker need
/// neither a token arena nor backpatching. Stop before any delimiter,
/// label, escape, or possible autolink. The full parser then owns the
/// suffix, including any trailing whitespace before a hard break.
#[inline(always)]
pub(crate) fn htm_inline_b(o: &mut Vec<u8>, s: &[u8], opts: Options, sc: &mut InlScratch) {
if s.is_empty() {
return;
}
if matches!(sc.flavor, Flavor::Gfm) {
let p: u64 = auto_probe(s, 0);
if p < s.len() as u64 {
htm_inline_with_probe(o, s, p, opts, sc);
return;
}
}
htm_inline_with_bare(o, s, AUTO_NONE, s.len() as u64, opts, sc);
}

pub(crate) fn htm_inline_with_bare(o: &mut Vec<u8>, s: &[u8], initial: AutoHit, probe_at: u64, opts: Options, sc: &mut InlScratch) {
let mode = html_mode(opts);
let mut bare = initial;
let mut stop = auto_start(bare, s.len() as u64);
let mut frontier: u64 = 0;
let mut mbase: u64 = 0;
let mut mmask: u64 = 0;
let mut st: u64 = 0;
let mut i: u64 = 0;
while i < s.len() as u64 {
let hit = inl_next_special(s, i, stop, &mut mbase, &mut mmask);
if hit == s.len() as u64 {
if probe_at < s.len() as u64 && has_raw_email(sc.flavor, &s[st as usize..s.len()]) {
inl_parse_rest(s, st, s.len() as u64, bare, sc);
htm_emit_parsed(o, s, opts, sc);
return;
}
if st == 0 {
rh_escape(o, s, mode);
} else {
htm_source(o, s, st, hit, mode, &mut frontier);
}
return;
}
if hit < stop && s[hit as usize] == b'\n' && (hit == st || !ascii_whitespace(s[(hit - 1) as usize])) {
i = hit + 1;
continue;
}
if hit < stop && s[hit as usize] == b'`' && !(probe_at < hit && has_raw_email(sc.flavor, &s[st as usize..hit as usize])) {
let n = run_len_b(s, hit, s.len() as u64, b'`');
if let Some(end) = find_tick_run_b(s, hit + n, n) {
if st < hit {
htm_source(o, s, st, hit, mode, &mut frontier);
}
htm_code_span(o, s, hit + n, end, mode, &mut frontier);
st = end + n;
i = st;
if stop < i {
bare = bare_next(s, i);
stop = auto_start(bare, s.len() as u64);
}
continue;
}
}
if stop == s.len() as u64 && (s[hit as usize] == b'*' || s[hit as usize] == b'_') && !(probe_at < s.len() as u64 && matches!(sc.flavor, Flavor::Gfm) && rt::bytes::find_byte(s, st, s.len() as u64, b'@') < s.len() as u64) {
let start = o.len() as u64;
sc.html_tags.compact = matches!(opts.flavor, Flavor::Gfm);
if htm_emphasis(o, s, st, hit, mode, &mut sc.html_tags) {
return;
}
o.truncate(start as usize);
}
inl_parse_rest(s, st, hit, bare, sc);
htm_emit_parsed(o, s, opts, sc);
return;
}
if st < s.len() as u64 {
if probe_at < s.len() as u64 && has_raw_email(sc.flavor, &s[st as usize..s.len()]) {
inl_parse_rest(s, st, s.len() as u64, bare, sc);
htm_emit_parsed(o, s, opts, sc);
} else {
rh_escape(o, &s[st as usize..s.len()], mode);
}
}
}

/// If the only markup is unambiguous emphasis, the stack needs just a
/// tag per open run. Equal one- and two-byte runs match in nesting order.
/// Reject mixed openers, ambiguous flanks or partial matches; the caller
/// rolls back this one trial and resolves the whole suffix normally.
pub(crate) fn htm_emphasis(o: &mut Vec<u8>, s: &[u8], from: u64, first: u64, mode: RenderMode, w: &mut TagWriter) -> bool {
if s.len() as u64 - from < 32 {
let xh: bool = matches!(mode, RenderMode::Xhtml);
for k in from..s.len() as u64 {
if s[k as usize] == 10 || (if xh {
is_xhtml_escape(s[k as usize])
} else {
is_html_escape(s[k as usize])
}) {
return false;
}
}
} else if escape_frontier(s, from, mode) < s.len() as u64 {
return false;
}
tw_reset(w);
let marker = s[first as usize];
let start = o.len() as u64;
let mut st = from;
let mut i = first;
let mut mbase: u64 = 0;
let mut mmask: u64 = 0;
let mut paired = false;
while i < s.len() as u64 {
let ch = s[i as usize];
if ch != b'*' && ch != b'_' {
return false;
}
let n = run_len_b(s, i, s.len() as u64, ch);
if n > 2 {
return false;
}
let (open, close) = run_flanks(s, i, n, ch);
if open && close {
return false;
}
let tag: Tag = if n == 2 {
Tag::Strong
} else {
Tag::Em
};
if open {
if ch != marker {
return false;
}
if i > st {
o.extend_from_slice(&s[st as usize..i as usize]);
}
if !w.compact || !redundant_strong(w, tag) {
o.extend_from_slice(htm_open_bytes(tag));
}
tw_push(w, tag);
st = i + n;
} else if close && ch == marker && w.depth > 0 {
let parent_strong = tw_top_is_strong(w);
tw_pop(w);
if parent_strong != matches!(tag, Tag::Strong) {
return false;
}
if i > st {
o.extend_from_slice(&s[st as usize..i as usize]);
}
if !w.compact || !redundant_strong(w, tag) {
o.extend_from_slice(htm_close_bytes(tag));
}
paired = true;
st = i + n;
}
i = if s.len() >= 32 {
inl_next_special(s, i + n, s.len() as u64, &mut mbase, &mut mmask)
} else {
inl_special_at_b(s, i + n, s.len() as u64)
};
}
if w.depth > 0 {
if paired {
return false;
}
o.truncate(start as usize);
st = from;
}
if st < s.len() as u64 {
o.extend_from_slice(&s[st as usize..s.len()]);
}
true
}

#[inline(always)]
pub(crate) fn htm_source(o: &mut Vec<u8>, s: &[u8], st: u64, en: u64, mode: RenderMode, frontier: &mut u64) {
if st >= *frontier {
*frontier = escape_frontier(s, st, mode);
}
if en <= *frontier {
o.extend_from_slice(&s[st as usize..en as usize]);
} else {
rh_escape(o, &s[st as usize..en as usize], mode);
}
}

/// Grow once for the tags and the unescaped body, then copy straight into the buffer.
pub(crate) fn htm_code_span(o: &mut Vec<u8>, s: &[u8], st: u64, en: u64, mode: RenderMode, frontier: &mut u64) {
let text = &s[st as usize..en as usize];
let clean: bool = if en <= *frontier {
true
} else if st >= *frontier {
if text.len() < 16 && is_plain_code_short(text, matches!(mode, RenderMode::Xhtml)) {
true
} else {
*frontier = escape_frontier(s, st, mode);
en <= *frontier
}
} else {
false
};
if clean {
let (a, b) = code_span_bounds(text);
let body_len = b - a;
{ let spare__ = 13 + body_len; buf_reserve(o, spare__) };
o.extend_from_slice(b"<code>");
if body_len > 0 {
o.extend_from_slice(&text[a as usize..b as usize]);
}
o.extend_from_slice(b"</code>");
} else {
o.extend_from_slice(b"<code>");
emit_code_span(o, text, mode);
o.extend_from_slice(b"</code>");
}
}

/// A text run or code span usually ends long before the next escape.
/// Tokens visit the paragraph in order, so keep that frontier across tags.
/// Line feeds can be copied in prose but must become spaces inside code.
/// XHTML leaves `'` unescaped, so its `extra` lane repeats the line feed.
pub(crate) fn escape_frontier(s: &[u8], start: u64, mode: RenderMode) -> u64 {
esc_special_at(s, start, s.len() as u64, 10, if matches!(mode, RenderMode::Xhtml) {
10
} else {
39
})
}

/// Paired open/close tokens make both the outer link and an image's plain
/// description iterative. No label is reparsed, even inside an image.
#[cold]
pub(crate) fn htm_emit_image(o: &mut Vec<u8>, s: &[u8], sc: &InlScratch, slot: u64, allowed: bool, mode: RenderMode, from: u64, tlen: u64) -> u64 {
let link = sc.links[slot as usize];
if allowed {
o.extend_from_slice(b"<img src=\"");
html_url(o, link_dest(s, sc, link.target), mode);
o.extend_from_slice(b"\" alt=\"");
}
let mut ti = from + 1;
while ti < tlen {
let t = sc.toks[ti as usize];
if let Tok::Close(cid) = t && cid == slot {
if allowed {
o.push(b'"');
html_title(o, s, sc, link.target, mode);
if matches!(mode, RenderMode::Xhtml) {
o.extend_from_slice(b" />");
} else {
o.push(b'>');
}
}
return ti;
} else {
emit_alt_token(o, s, sc, t, mode);
}
ti += 1;
}
ti
}

pub(crate) fn htm_emit_parsed(o: &mut Vec<u8>, s: &[u8], opts: Options, sc: &mut InlScratch) {
let mode = html_mode(opts);
let xhtml: bool = matches!(mode, RenderMode::Xhtml);
let compact: bool = matches!(opts.flavor, Flavor::Gfm);
let mut anchor = false;
let mut frontier: u64 = 0;
tw_reset(&mut sc.html_tags);
sc.html_tags.mode = mode;
sc.html_tags.compact = compact;
let toks = &sc.toks[..];
let delims = &sc.delims[..];
let tags = &sc.tags[..];
let links = &sc.links[..];
let tlen = toks.len() as u64;
let mut buf: [u8; 256] = [0u8; 256];
let mut bp: u64 = 0;
let mut ti: u64 = 0;
while ti < tlen {
match toks[ti as usize] {
Tok::TextSrc { st, en } => {
if st >= frontier {
frontier = escape_frontier(s, st, mode);
}
if en <= frontier {
stage_put(o, &mut buf, &mut bp, &s[st as usize..en as usize]);
} else {
stage_flush(o, &buf, &mut bp);
rh_escape(o, &s[st as usize..en as usize], mode);
}
},
Tok::TextPool { st, en } => {
let tp = &sc.pool[st as usize..en as usize];
if tp.len() <= 16 && is_plain_code_short(tp, xhtml) {
stage_put(o, &mut buf, &mut bp, tp);
} else {
stage_flush(o, &buf, &mut bp);
rh_escape(o, tp, mode);
}
},
Tok::Code { st, en } => {
let text = &s[st as usize..en as usize];
let clean: bool = if en <= frontier {
true
} else if st >= frontier {
if text.len() < 16 && is_plain_code_short(text, xhtml) {
true
} else {
frontier = escape_frontier(s, st, mode);
en <= frontier
}
} else {
false
};
if clean {
let (a, b) = code_span_bounds(text);
let blen: u64 = b.wrapping_sub(a);
if blen <= 128 {
if bp.wrapping_add(blen).wrapping_add(13) > 256 {
stage_flush(o, &buf, &mut bp);
}
stage_copy32(&mut buf, bp, b"<code>");
stage_copy(&mut buf, bp.wrapping_add(6), &text[a as usize..b as usize]);
stage_copy32(&mut buf, bp.wrapping_add(6).wrapping_add(blen), b"</code>");
bp = bp.wrapping_add(13u64.wrapping_add(blen));
} else {
stage_flush(o, &buf, &mut bp);
o.extend_from_slice(b"<code>");
o.extend_from_slice(&text[a as usize..b as usize]);
o.extend_from_slice(b"</code>");
}
} else {
stage_flush(o, &buf, &mut bp);
htm_code_span(o, s, st, en, mode, &mut frontier);
}
},
Tok::Html { st, en } => {
stage_flush(o, &buf, &mut bp);
html_raw(o, &s[st as usize..en as usize], opts);
},
Tok::AutoUri { st, en } => {
stage_flush(o, &buf, &mut bp);
html_auto(o, &s[st as usize..en as usize], AutoKind::Uri, opts, anchor);
},
Tok::AutoUriPool { st, en } => {
stage_flush(o, &buf, &mut bp);
html_auto(o, &sc.pool[st as usize..en as usize], AutoKind::Uri, opts, anchor);
},
Tok::AutoEmail { st, en } => {
stage_flush(o, &buf, &mut bp);
html_auto(o, &s[st as usize..en as usize], AutoKind::Email, opts, anchor);
},
Tok::AutoEmailPool { st, en } => {
stage_flush(o, &buf, &mut bp);
html_auto(o, &sc.pool[st as usize..en as usize], AutoKind::Email, opts, anchor);
},
Tok::AutoAddr { st, en } => {
stage_flush(o, &buf, &mut bp);
html_auto(o, &s[st as usize..en as usize], AutoKind::Address, opts, anchor);
},
Tok::AutoAddrPool { st, en } => {
stage_flush(o, &buf, &mut bp);
html_auto(o, &sc.pool[st as usize..en as usize], AutoKind::Address, opts, anchor);
},
Tok::AutoWww { st, en } => {
stage_flush(o, &buf, &mut bp);
html_auto(o, &s[st as usize..en as usize], AutoKind::Www, opts, anchor);
},
Tok::Open(slot) => {
let link = links[slot as usize];
let allowed = trust_urls(opts) || link.target.safe;
if matches!(link.kind, BracketKind::Image) {
stage_flush(o, &buf, &mut bp);
ti = htm_emit_image(o, s, sc, slot, allowed, mode, ti, tlen);
} else {
sc.html_tags.floor = sc.html_tags.depth;
anchor = allowed;
if anchor {
let dest = link_dest(s, sc, link.target);
if matches!(link.target.title, None) && dest.len() <= 192 && (link.target.url_safe || (if xhtml {
url_unsafe_at(dest, 0)
} else {
html_special_at(dest, 0, dest.len() as u64)
}) == dest.len() as u64) {
if bp.wrapping_add(dest.len() as u64).wrapping_add(11) > 256 {
stage_flush(o, &buf, &mut bp);
}
stage_copy32(&mut buf, bp, b"<a href=\"");
bp = bp.wrapping_add(9);
stage_copy(&mut buf, bp, dest);
bp = bp.wrapping_add(dest.len() as u64);
buf[bp as usize] = b'"';
buf[bp.wrapping_add(1) as usize] = b'>';
bp = bp.wrapping_add(2);
} else {
stage_flush(o, &buf, &mut bp);
o.extend_from_slice(b"<a href=\"");
html_url(o, dest, mode);
o.push(b'"');
html_title(o, s, sc, link.target, mode);
o.push(b'>');
}
}
}
},
Tok::Close(..) => {
sc.html_tags.floor = 0;
if anchor {
stage_put(o, &mut buf, &mut bp, b"</a>");
anchor = false;
}
},
Tok::Break(kind) => {
if matches!(kind, BreakKind::Hard) {
if xhtml {
stage_put(o, &mut buf, &mut bp, b"<br />\n");
} else {
stage_put(o, &mut buf, &mut bp, b"<br>\n");
}
} else {
if bp < 256 {
buf[bp as usize] = 10;
bp = bp.wrapping_add(1);
} else {
stage_flush(o, &buf, &mut bp);
o.push(10);
}
}
},
Tok::Delim(slot) => {
let d = delims[slot as usize];
if d.literal == 0 && d.closes_head >= TAG_INLINE_EM && d.opens_head >= TAG_INLINE_EM {
if d.closes_head != INL_NONE {
let tag = inline_to_tag(d.closes_head);
if compact {
tw_pop(&mut sc.html_tags);
}
if !compact || !redundant_strong(&sc.html_tags, tag) {
stage_put(o, &mut buf, &mut bp, htm_close_bytes(tag));
}
}
if d.opens_head != INL_NONE {
let tag = inline_to_tag(d.opens_head);
if !compact || !redundant_strong(&sc.html_tags, tag) {
stage_put(o, &mut buf, &mut bp, htm_open_bytes(tag));
}
if compact {
tw_push(&mut sc.html_tags, tag);
}
}
} else {
stage_flush(o, &buf, &mut bp);
htm_emit_delim_tags_slow(o, delims, slot, tags, &mut sc.html_tags);
}
},
}
ti = ti.wrapping_add(1);
}
stage_flush(o, &buf, &mut bp);
}

/// Emit one literal per cell without constructing a `str`. Headers and body share
/// the same alignment rules, but the two table dialects use different attribute syntax.
#[inline(always)]
pub(crate) fn td_open_bytes(align: Align, gfm: bool) -> &'static [u8] {
match align {
Align::None => &b"<td>"[..],
Align::Left => if gfm {
&b"<td align=\"left\">"[..]
} else {
&b"<td style=\"text-align: left\">"[..]
},
Align::Right => if gfm {
&b"<td align=\"right\">"[..]
} else {
&b"<td style=\"text-align: right\">"[..]
},
Align::Center => if gfm {
&b"<td align=\"center\">"[..]
} else {
&b"<td style=\"text-align: center\">"[..]
},
}
}

#[inline(always)]
pub(crate) fn out_cell_open(o: &mut Vec<u8>, head: bool, align: Align, gfm: bool) {
if head {
match align {
Align::None => o.extend_from_slice(b"<th>"),
Align::Left => if gfm {
o.extend_from_slice(b"<th align=\"left\">");
} else {
o.extend_from_slice(b"<th style=\"text-align: left\">");
},
Align::Right => if gfm {
o.extend_from_slice(b"<th align=\"right\">");
} else {
o.extend_from_slice(b"<th style=\"text-align: right\">");
},
Align::Center => if gfm {
o.extend_from_slice(b"<th align=\"center\">");
} else {
o.extend_from_slice(b"<th style=\"text-align: center\">");
},
}
} else {
match align {
Align::None => o.extend_from_slice(b"<td>"),
Align::Left => if gfm {
o.extend_from_slice(b"<td align=\"left\">");
} else {
o.extend_from_slice(b"<td style=\"text-align: left\">");
},
Align::Right => if gfm {
o.extend_from_slice(b"<td align=\"right\">");
} else {
o.extend_from_slice(b"<td style=\"text-align: right\">");
},
Align::Center => if gfm {
o.extend_from_slice(b"<td align=\"center\">");
} else {
o.extend_from_slice(b"<td style=\"text-align: center\">");
},
}
}
}

/// Only a cell containing a backslash can require a copy to remove a pipe escape, and
/// among plain-ASCII cells without `&`, only one containing `:/`, `@`, or `ww` can contain
/// a bare GFM autolink. Carry both frontiers across cells and rows.
#[cold]
pub(crate) fn htm_emit_cell_escaped(o: &mut Vec<u8>, sb: &[u8], sp: Span, opts: Options, blk: &mut Inlines) {
blk.cell_buf.clear();
unescape_pipes_into(&mut blk.cell_buf, sb, sp.start, sp.end);
htm_inline_b(o, &blk.cell_buf, opts, &mut blk.inl);
}

#[inline(always)]
pub(crate) fn htm_emit_cell(o: &mut Vec<u8>, sb: &[u8], sp: Span, opts: Options, blk: &mut Inlines, escape: &mut u64, auto_hit: &mut u64) {
if *escape < sp.start {
*escape = rt::bytes::find_byte(sb, sp.start, sb.len() as u64, b'\\');
}
if *escape < sp.end {
htm_emit_cell_escaped(o, sb, sp, opts, blk);
return;
}
if sp.start == sp.end {
return;
}
if *auto_hit < sp.start {
*auto_hit = auto_probe(sb, sp.start);
}
while *auto_hit < sp.end && ((sb[*auto_hit as usize] == b'w' && ((*auto_hit).wrapping_add(1) >= sp.end || sb[(*auto_hit).wrapping_add(1) as usize] != b'w')) || (sb[*auto_hit as usize] == b':' && ((*auto_hit).wrapping_add(2) >= sp.end || sb[(*auto_hit).wrapping_add(1) as usize] != b'/' || sb[(*auto_hit).wrapping_add(2) as usize] != b'/'))) {
*auto_hit = auto_probe(sb, (*auto_hit).wrapping_add(1));
}
let cell = &sb[sp.start as usize..sp.end as usize];
if *auto_hit >= sp.end {
let xhtml: bool = !matches!(opts.flavor, Flavor::Document);
if cell.len() < 32 {
if is_plain_cell_short(cell, xhtml) {
o.extend_from_slice(cell);
return;
}
if cell.len() >= 3 && cell[0] == 96 && cell[(cell.len() as u64).wrapping_sub(1) as usize] == 96 && cell[1] != 96 {
let inner = &cell[1..(cell.len() as u64).wrapping_sub(1) as usize];
if is_plain_code_short(inner, xhtml) {
let (a, b) = code_span_bounds(inner);
let body_len = b.wrapping_sub(a);
let mut cbuf: [u8; 48] = [0u8; 48];
stage_copy32(&mut cbuf, 0, b"<code>");
stage_copy32(&mut cbuf, 6, &inner[a as usize..b as usize]);
stage_copy32(&mut cbuf, 6u64.wrapping_add(body_len), b"</code>");
o.extend_from_slice(&cbuf[..13u64.wrapping_add(body_len) as usize]);
return;
}
}
if cell.len() >= 5 && cell[0] == b'*' && cell[1] == b'*' && cell[(cell.len() as u64).wrapping_sub(2) as usize] == b'*' && cell[(cell.len() as u64).wrapping_sub(1) as usize] == b'*' {
let inner = &cell[2..(cell.len() as u64).wrapping_sub(2) as usize];
if inner[0] > 32 && inner[0] < 127 && inner[(inner.len() as u64).wrapping_sub(1) as usize] > 32 && inner[(inner.len() as u64).wrapping_sub(1) as usize] < 127 && is_plain_cell_short(inner, xhtml) {
let mut sbuf: [u8; 48] = [0u8; 48];
stage_copy32(&mut sbuf, 0, b"<strong>");
stage_copy32(&mut sbuf, 8, inner);
stage_copy32(&mut sbuf, 8u64.wrapping_add(inner.len() as u64), b"</strong>");
o.extend_from_slice(&sbuf[..17u64.wrapping_add(inner.len() as u64) as usize]);
return;
}
}
}
htm_inline_with_bare(o, cell, AUTO_NONE, cell.len() as u64, opts, &mut blk.inl);
} else {
htm_inline_with_probe(o, cell, (*auto_hit).wrapping_sub(sp.start), opts, &mut blk.inl);
}
}

pub(crate) fn htm_emit_head_cell(o: &mut Vec<u8>, sb: &[u8], sp: Span, opts: Options, blk: &mut Inlines, escape: &mut u64, auto_hit: &mut u64) {
htm_emit_cell(o, sb, sp, opts, blk, escape, auto_hit);
}

#[inline(always)]
pub(crate) fn stage_push_cell(o: &mut Vec<u8>, buf: &mut [u8], bpos: &mut u64, row: &[u8], seg: u64, end: u64, align: Align, gfm: bool) {
let mut cs: u64 = seg;
let mut ce: u64 = end;
if cs < ce && row[cs as usize] == b' ' {
cs = cs.wrapping_add(1);
}
if cs < ce && row[cs as usize] <= 32 {
while cs < ce && md_is_ascii_space(row[cs as usize]) {
cs = cs.wrapping_add(1);
}
}
if ce > cs && row[ce.wrapping_sub(1) as usize] == b' ' {
ce = ce.wrapping_sub(1);
}
if ce > cs && row[ce.wrapping_sub(1) as usize] <= 32 {
while ce > cs && md_is_ascii_space(row[ce.wrapping_sub(1) as usize]) {
ce = ce.wrapping_sub(1);
}
}
let open = td_open_bytes(align, gfm);
let clen: u64 = ce.wrapping_sub(cs);
if clen <= 32 && (*bpos).wrapping_add(open.len() as u64).wrapping_add(clen).wrapping_add(6) <= buf.len() as u64 {
stage_copy32(buf, *bpos, open);
*bpos = (*bpos).wrapping_add(open.len() as u64);
stage_copy32(buf, *bpos, &row[cs as usize..ce as usize]);
*bpos = (*bpos).wrapping_add(clen);
stage_copy32(buf, *bpos, b"</td>\n");
*bpos = (*bpos).wrapping_add(6);
return;
}
*bpos = stage_flush_put(o, buf, *bpos, open);
if clen > 0 {
o.extend_from_slice(&row[cs as usize..ce as usize]);
}
o.extend_from_slice(b"</td>\n");
}

/// Emits consecutive plain body rows starting at `start` into one 512B stack staging buffer,
/// returning the first unconsumed offset. Single-pass SIMD checks both `|` and inline specials.
pub(crate) fn htm_emit_plain_rows(o: &mut Vec<u8>, sb: &[u8], start: u64, heads: &[TableColumn], gfm: bool, xhtml: bool, escape: &mut u64, auto_hit: &mut u64, padded: &mut u64) -> u64 {
let ncols: u64 = heads.len() as u64;
let body_end: u64 = sb.len() as u64;
let mut buf: [u8; 512] = [0u8; 512];
let mut bpos: u64 = 0;
let pipe_v = U8x32::splat(124);
let lo = U8x32::from_array(if xhtml {
PLAIN_XHTML_LOW32
} else {
PLAIN_HTML_LOW32
});
let hi = U8x32::from_array(PLAIN_XHTML_HIGH32);
let mut next: u64 = start;
while next < body_end {
let l3: Line = line_at_b(sb, next);
if *escape < l3.at {
*escape = rt::bytes::find_byte(sb, l3.at, body_end, 92);
}
if *escape < l3.end {
break;
}
if *auto_hit < l3.at {
*auto_hit = auto_probe(sb, l3.at);
}
while *auto_hit < l3.end && ((sb[*auto_hit as usize] == b'w' && ((*auto_hit).wrapping_add(1) >= l3.end || sb[(*auto_hit).wrapping_add(1) as usize] != b'w')) || (sb[*auto_hit as usize] == b':' && ((*auto_hit).wrapping_add(2) >= l3.end || sb[(*auto_hit).wrapping_add(1) as usize] != b'/' || sb[(*auto_hit).wrapping_add(2) as usize] != b'/'))) {
*auto_hit = auto_probe(sb, (*auto_hit).wrapping_add(1));
}
if *auto_hit < l3.end {
break;
}
let row = &sb[l3.at as usize..l3.end as usize];
let row_mark_out: u64 = o.len() as u64;
let row_mark_buf: u64 = bpos;
let mut st: u64 = 0;
let mut en: u64 = row.len() as u64;
while st < en && is_space(row[st as usize]) {
st = st.wrapping_add(1);
}
while en > st && is_space(row[en.wrapping_sub(1) as usize]) {
en = en.wrapping_sub(1);
}
if st < en && row[st as usize] == 124 {
st = st.wrapping_add(1);
}
if en > st && row[en.wrapping_sub(1) as usize] == 124 {
en = en.wrapping_sub(1);
}
stage_put(o, &mut buf, &mut bpos, b"<tr>\n");
let mut col: u64 = 0;
let mut seg: u64 = st;
let mut p: u64 = st;
let mut ok: bool = true;
if en >= 32 {
let lim32: u64 = en.wrapping_sub(32);
while p <= lim32 && col < ncols {
let v = U8x32::load(row, p as usize);
if (!plain_nibble_vec32(v, lo, hi).eq(U8x32::splat(0u8))).any() {
ok = false;
break;
}
let mut m: u64 = v.eq(pipe_v).bitmask() as u64;
while m != 0 && col < ncols {
let hit: u64 = p.wrapping_add(m.trailing_zeros() as u64);
m = m & m.wrapping_sub(1);
stage_push_cell(o, &mut buf, &mut bpos, row, seg, hit, heads[col as usize].align, gfm);
col = col.wrapping_add(1);
seg = hit.wrapping_add(1);
}
p = p.wrapping_add(32);
}
}
while ok && p < en && col < ncols {
let b: u8 = row[p as usize];
if (if xhtml {
PLAIN_XHTML_LUT[b as u64 as usize]
} else {
PLAIN_HTML_LUT[b as u64 as usize]
}) != 0 {
ok = false;
break;
}
if b == 124 {
stage_push_cell(o, &mut buf, &mut bpos, row, seg, p, heads[col as usize].align, gfm);
col = col.wrapping_add(1);
seg = p.wrapping_add(1);
}
p = p.wrapping_add(1);
}
if !ok {
if o.len() as u64 == row_mark_out {
bpos = row_mark_buf;
} else {
o.truncate(row_mark_out.wrapping_add(row_mark_buf) as usize);
bpos = 0;
}
break;
}
if col < ncols {
stage_push_cell(o, &mut buf, &mut bpos, row, seg, en, heads[col as usize].align, gfm);
col = col.wrapping_add(1);
if col < ncols {
let emit_cols: u64 = row_width(ncols, col, l3.next, padded);
for k in col..emit_cols {
stage_put(o, &mut buf, &mut bpos, td_open_bytes(heads[k as usize].align, gfm));
stage_put(o, &mut buf, &mut bpos, b"</td>\n");
}
}
}
stage_put(o, &mut buf, &mut bpos, b"</tr>\n");
next = l3.next;
}
stage_flush(o, &buf, &mut bpos);
next
}

pub(crate) fn htm_render_table(o: &mut Vec<u8>, sb: &[u8], body_at: u64, heads: &[TableColumn], opts: Options, blk: &mut Inlines) {
let ncols = heads.len() as u64;
let gfm: bool = matches!(opts.flavor, Flavor::Gfm);
let mut escape = rt::bytes::find_byte(sb, 0, sb.len() as u64, b'\\');
let mut auto_hit = if gfm {
auto_probe(sb, 0)
} else {
sb.len() as u64
};
o.extend_from_slice(b"<table>\n<thead>\n<tr>\n");
for i in 0..ncols {
out_cell_open(o, true, heads[i as usize].align, gfm);
let sp = heads[i as usize].cell;
htm_emit_head_cell(o, sb, sp, opts, blk, &mut escape, &mut auto_hit);
o.extend_from_slice(b"</th>\n");
}
o.extend_from_slice(b"</tr>\n</thead>\n");
let xhtml: bool = !matches!(opts.flavor, Flavor::Document);
let mut padded: u64 = 0;
let body_end: u64 = sb.len() as u64;
let mut next: u64 = body_at;
let mut in_body: bool = false;
let mut skip_plain: u64 = 0;
while next < body_end {
if !in_body {
o.extend_from_slice(b"<tbody>\n");
in_body = true;
}
if skip_plain == 0 && ncols <= 64 {
let l0: Line = line_at_b(sb, next);
let mut p0: u64 = l0.at;
if p0 < l0.end && sb[p0 as usize] == 124 {
p0 += 1;
}
if p0 < l0.end && sb[p0 as usize] == b' ' {
p0 += 1;
}
if p0 < l0.end && (if xhtml {
PLAIN_XHTML_LUT[sb[p0 as usize] as u64 as usize]
} else {
PLAIN_HTML_LUT[sb[p0 as usize] as u64 as usize]
}) == 0 {
let after: u64 = htm_emit_plain_rows(o, sb, next, heads, gfm, xhtml, &mut escape, &mut auto_hit, &mut padded);
if after > next {
next = after;
continue;
}
}
skip_plain = 256;
} else if skip_plain > 0 {
skip_plain -= 1;
}
let l3: Line = line_at_b(sb, next);
split_row_spans_ex(sb, l3.at, l3.end, escape < l3.end, &mut blk.rspans);
let rlen: u64 = blk.rspans.len() as u64;
let emit_cols = row_width(ncols, rlen, l3.next, &mut padded);
o.extend_from_slice(b"<tr>\n");
for k in 0..emit_cols {
out_cell_open(o, false, heads[k as usize].align, gfm);
if k < rlen {
let sp: Span = blk.rspans[k as usize];
htm_emit_cell(o, sb, sp, opts, blk, &mut escape, &mut auto_hit);
}
o.extend_from_slice(b"</td>\n");
}
o.extend_from_slice(b"</tr>\n");
next = l3.next;
}
if in_body {
o.extend_from_slice(b"</tbody>\n");
}
o.extend_from_slice(b"</table>\n");
}

/// A record for `name` covers `name` and every positive suffix below
/// `next`. A source heading like "name 2" can itself claim `name-2`, so
/// test both literal names and the generated range of the parent.
pub(crate) fn generated_slug_bytes(seen: &OrderedMap<Str, u64>, slug: &[u8]) -> bool {
let mut i: u64 = slug.len() as u64;
while i > 0 && slug[(i - 1) as usize] != b'-' {
i -= 1;
}
if i == 0 {
return false;
}
let start: u64 = i;
if start == slug.len() as u64 || slug[start as usize] < b'1' || slug[start as usize] > b'9' {
return false;
}
let mut at: u64 = start;
let n: u64 = match rt::bytes::parse_u64(slug, 10, &mut at) { Ok(v) => v, Err(rt::OneOf2::A(Malformed { .. })) => return false, Err(rt::OneOf2::B(Overflow {  })) => return false, };
if at != slug.len() as u64 {
return false;
}
let parent = rt::text::from_utf8_lossy(&slug[..(start - 1) as usize]);
if let Some(next) = seen.get_cloned(&parent) {
return n < next;
}
false
}

/// Keep one counter per distinct source slug, not one map entry for every
/// heading. A candidate beyond the counter can collide only with a literal.
/// The first heading is kept inline in `first_slug` so single-heading documents
/// skip allocating the map.
pub(crate) fn write_unique_slug_attr(o: &mut Vec<u8>, text: &[u8], sc: &mut HtmScratch) {
let mark = o.len() as u64;
write_slug_attr(o, text);
let after = o.len() as u64;
if after == mark {
return;
}
let start = mark + 5;
let end = after - 1;
if sc.slugs.len() == 0 {
if sc.first_slug.is_empty() {
sc.first_slug = rt::text::from_utf8_lossy(&o[start as usize..end as usize]);
return;
}
let prev = sc.first_slug.clone();
sc.slugs.insert(prev, 1);
}
let slug_bs = &o[start as usize..end as usize];
let base = rt::text::from_utf8_lossy(slug_bs);
let mut n: u64 = 1;
if let Some(next) = sc.slugs.get_cloned(&base) {
n = next;
} else if !generated_slug_bytes(&sc.slugs, slug_bs) {
sc.slugs.insert(base, 1);
return;
}
loop {
o.truncate(end as usize);
o.extend_from_slice(b"-");
rt::vec_::push_u64(o, n);
let cand = rt::text::from_utf8_lossy(&o[start as usize..]);
if !sc.slugs.contains(&cand) {
break;
}
n += 1;
}
sc.slugs.insert(base, n + 1);
o.extend_from_slice(b"\"");
}

#[inline]
pub(crate) fn htm_emit_heading(o: &mut Vec<u8>, level: u64, text: &[u8], opts: Options, sc: &mut HtmScratch) {
let digit: u8 = (48 + level) as u8;
let open: [u8; 3] = [b'<', b'h', digit];
o.extend_from_slice(&open);
if opts.heading_ids {
write_unique_slug_attr(o, text, sc);
}
o.extend_from_slice(b">");
htm_inline_b(o, text, opts, &mut sc.blk.inl);
let close: [u8; 6] = [b'<', b'/', b'h', digit, b'>', b'\n'];
o.extend_from_slice(&close);
}

/// Pick the first word of the *decoded* info string. Character references
/// can introduce spaces even before the first word.
pub(crate) fn code_language(o: &mut Vec<u8>, info: &[u8], mode: RenderMode) {
let mut st: u64 = 0;
while st < info.len() as u64 && md_is_ascii_space(info[st as usize]) {
st += 1;
}
if st == info.len() as u64 {
return;
}
let mut en = st;
while en < info.len() as u64 && !md_is_ascii_space(info[en as usize]) {
en += 1;
}
o.extend_from_slice(b" class=\"language-");
rh_escape(o, &info[st as usize..en as usize], mode);
o.push(b'"');
}

pub(crate) fn html_code(o: &mut Vec<u8>, info: &[u8], text: &[u8], opts: Options, blk: &mut Inlines) {
let mode = html_mode(opts);
if info.is_empty() {
o.extend_from_slice(b"<pre><code>");
} else if info.len() <= 32 && is_plain_cell_short(info, matches!(mode, RenderMode::Xhtml)) {
let mut st: u64 = 0;
while st < info.len() as u64 && md_is_ascii_space(info[st as usize]) {
st += 1;
}
let mut en: u64 = st;
while en < info.len() as u64 && !md_is_ascii_space(info[en as usize]) {
en += 1;
}
let l: u64 = en - st;
if l == 0 {
o.extend_from_slice(b"<pre><code>");
} else {
let mut hbuf: [u8; 64] = [0u8; 64];
stage_copy32(&mut hbuf, 0, b"<pre><code class=\"language-");
stage_copy32(&mut hbuf, 27, &info[st as usize..en as usize]);
hbuf[(27 + l) as usize] = b'"';
hbuf[(28 + l) as usize] = b'>';
o.extend_from_slice(&hbuf[..(29 + l) as usize]);
}
} else {
o.extend_from_slice(b"<pre><code");
if rt::bytes::find_byte2(info, 0, info.len() as u64, b'\\', b'&') == info.len() as u64 {
code_language(o, info, mode);
} else {
blk.cell_buf.clear();
inl_unescape_into(&mut blk.cell_buf, info, 0, info.len() as u64);
code_language(o, &blk.cell_buf, mode);
}
o.push(b'>');
}
let end = if matches!(mode, RenderMode::Html) && !text.is_empty() {
text.len() as u64 - 1
} else {
text.len() as u64
};
rh_escape(o, &text[..end as usize], mode);
o.extend_from_slice(b"</code></pre>\n");
}

pub(crate) fn html_item(o: &mut Vec<u8>, task: TaskState, events: &[Block], next: u64, opts: Options) {
if !matches!(opts.flavor, Flavor::Document) && next < events.len() as u64 && !matches!(events[next as usize], Block::EndItem | Block::EndList { .. }) && !is_tight_para(events, next) {
o.extend_from_slice(b"<li>\n");
} else {
o.extend_from_slice(b"<li>");
}
if matches!(task, TaskState::None) {
return;
}
if matches!(opts.flavor, Flavor::Gfm) {
if matches!(task, TaskState::Checked) {
o.extend_from_slice(b"<input checked=\"\" disabled=\"\" type=\"checkbox\"> ");
} else {
o.extend_from_slice(b"<input disabled=\"\" type=\"checkbox\"> ");
}
} else {
if matches!(task, TaskState::Checked) {
o.extend_from_slice(b"<input type=\"checkbox\" disabled checked> ");
} else {
o.extend_from_slice(b"<input type=\"checkbox\" disabled> ");
}
}
}

pub(crate) fn html_list(o: &mut Vec<u8>, kind: ListKind) {
match kind {
ListKind::Bullet => o.extend_from_slice(b"<ul>\n"),
ListKind::Ordered(start) => {
if start != 1 {
o.extend_from_slice(b"<ol start=\"");
rt::vec_::push_u64(o, start);
o.extend_from_slice(b"\">\n");
} else {
o.extend_from_slice(b"<ol>\n");
}
},
}
}

/// Repeat a run of nested markers without one grow/copy call per level.
pub(crate) fn repeat_tags(o: &mut Vec<u8>, tag: &[u8], count: u64) {
out_repeat_bytes(o, tag, count);
}

pub(crate) fn htm_blocks(o: &mut Vec<u8>, events: &[Block], s: &[u8], columns: &[TableColumn], opts: Options, sc: &mut HtmScratch) {
for i in 0..events.len() as u64 {
match events[i as usize] {
Block::Quote(count) => repeat_tags(o, b"<blockquote>\n", count),
Block::EndQuote(count) => repeat_tags(o, b"</blockquote>\n", count),
Block::Item { kind, position, task } => {
if matches!(position, ItemPosition::First(..)) {
html_list(o, kind);
}
html_item(o, task, events, i + 1, opts);
},
Block::EndList { kind, count } => repeat_tags(o, if matches!(kind, ListKind::Bullet) {
&b"</li>\n</ul>\n"[..]
} else {
&b"</li>\n</ol>\n"[..]
}, count),
Block::EndItem => o.extend_from_slice(b"</li>\n"),
Block::Heading { level, text } => htm_emit_heading(o, level, &s[text.start as usize..text.end as usize], opts, sc),
Block::Rule => if matches!(opts.flavor, Flavor::Document) {
o.extend_from_slice(b"<hr>\n");
} else {
o.extend_from_slice(b"<hr />\n");
},
Block::Code { info, text } => html_code(o, &s[info.start as usize..info.end as usize], &s[text.start as usize..text.end as usize], opts, &mut sc.blk),
Block::Raw(text) => {
if !opts.unsafe_html {
o.extend_from_slice(b"<p>");
html_raw(o, &s[text.start as usize..(text.end - 1) as usize], opts);
o.extend_from_slice(b"</p>\n");
} else {
html_raw(o, &s[text.start as usize..text.end as usize], opts);
}
},
Block::Table { text, layout } => {
htm_render_table(o, &s[text.start as usize..text.end as usize], layout.body, &columns[layout.start as usize..layout.end as usize], opts, &mut sc.blk);
},
Block::Para { text, .. } => {
let tight = is_tight_para(events, i);
if !tight {
o.extend_from_slice(b"<p>");
}
htm_inline_b(o, &s[text.start as usize..text.end as usize], opts, &mut sc.blk.inl);
if !tight {
o.extend_from_slice(b"</p>\n");
} else if i + 1 < events.len() as u64 && !matches!(events[(i + 1) as usize], Block::EndItem | Block::EndList { .. }) {
o.push(b'\n');
}
},
}
}
}
