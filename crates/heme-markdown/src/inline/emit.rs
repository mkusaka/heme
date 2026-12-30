//! `pkg/md/inline/emit.blood`.
use crate::*;

#[inline]
pub(crate) fn emit_plain_bytes(o: &mut Vec<u8>, bs: &[u8], mode: RenderMode) {
match mode {
RenderMode::Html | RenderMode::Xhtml => rh_escape(o, bs, mode),
RenderMode::Ansi => ans_push_clean(o, bs),
}
}

/// Emits a code span `raw` with `\n` folded to space and one leading + trailing space stripped
/// when both ends are space/newline and the span is not all spaces.
pub(crate) fn emit_code_span(o: &mut Vec<u8>, raw: &[u8], mode: RenderMode) {
if raw.is_empty() {
return;
}
let (st, en): (u64, u64) = code_span_bounds(raw);
let mut seg: u64 = st;
while seg < en {
let nl: u64 = rt::bytes::find_byte(raw, seg, en, 10);
if nl > seg {
emit_plain_bytes(o, &raw[seg as usize..nl as usize], mode);
}
if nl >= en {
break;
}
o.push(32);
seg = nl.wrapping_add(1);
}
}

/// Both renderers walk exactly the same description tokens, even for nested
/// images. Wrappers disappear but unmatched delimiter bytes remain literal.
#[cold]
pub(crate) fn emit_alt_token(o: &mut Vec<u8>, sb: &[u8], sc: &InlScratch, t: Tok, mode: RenderMode) {
match t {
Tok::TextSrc { st, en } => if en > st {
emit_plain_bytes(o, &sb[st as usize..en as usize], mode);
},
Tok::TextPool { st, en } => if en > st {
emit_plain_bytes(o, &sc.pool[st as usize..en as usize], mode);
},
Tok::Code { st, en } => emit_code_span(o, &sb[st as usize..en as usize], mode),
Tok::Html { st, en } => if matches!(mode, RenderMode::Xhtml) {
rh_escape(o, &sb[st as usize..en as usize], mode);
},
Tok::Open(..) | Tok::Close(..) => {},
Tok::AutoUri { st, en } | Tok::AutoEmail { st, en } | Tok::AutoAddr { st, en } | Tok::AutoWww { st, en } => emit_plain_bytes(o, &sb[st as usize..en as usize], mode),
Tok::AutoUriPool { st, en } | Tok::AutoEmailPool { st, en } | Tok::AutoAddrPool { st, en } => {
emit_plain_bytes(o, &sc.pool[st as usize..en as usize], mode);
},
Tok::Break(..) => o.push(if matches!(mode, RenderMode::Xhtml) {
b' '
} else {
b'\n'
}),
Tok::Delim(slot) => out_repeat(o, sc.delims[slot as usize].ch, sc.delims[slot as usize].literal),
}
}

/// GitHub elides a <strong> whose immediate parent is already <strong>.
/// Up to 64 nested emphasis tags live in `bits` (bit `k` is 1 iff level `k` is `Strong`) so common
/// paragraphs never allocate `parents`. A link starts a new parent scope.
#[derive(Clone, Debug)]
pub(crate) struct TagWriter {
pub(crate) mode: RenderMode,
pub(crate) compact: bool,
pub(crate) bits: u64,
pub(crate) depth: u64,
pub(crate) parents: Vec<Tag>,
pub(crate) floor: u64,
}

#[inline(always)]
pub(crate) fn tw_reset(w: &mut TagWriter) {
w.bits = 0;
w.depth = 0;
w.floor = 0;
if !w.parents.is_empty() {
w.parents.clear();
}
}

#[cold]
pub(crate) fn tw_push_spill(w: &mut TagWriter, tag: Tag) {
w.parents.push(tag);
}

#[cold]
pub(crate) fn tw_pop_spill(w: &mut TagWriter, keep: u64) {
w.parents.truncate(keep as usize);
}

#[inline(always)]
pub(crate) fn tw_top_is_strong(w: &TagWriter) -> bool {
let top: u64 = w.depth.wrapping_sub(1);
if top < 64 {
(w.bits.wrapping_shr(top as u32) & 1) != 0
} else {
matches!(w.parents[top.wrapping_sub(64) as usize], Tag::Strong)
}
}

#[inline(always)]
pub(crate) fn redundant_strong(w: &TagWriter, tag: Tag) -> bool {
matches!(tag, Tag::Strong) && w.depth > w.floor && tw_top_is_strong(w)
}

#[inline(always)]
pub(crate) fn tw_push(w: &mut TagWriter, tag: Tag) {
let d: u64 = w.depth;
if d < 64 {
if matches!(tag, Tag::Strong) {
w.bits = w.bits | 1u64.wrapping_shl(d as u32);
} else {
w.bits = w.bits & !1u64.wrapping_shl(d as u32);
}
} else {
tw_push_spill(w, tag);
}
w.depth = d.wrapping_add(1);
}

#[inline(always)]
pub(crate) fn tw_pop(w: &mut TagWriter) {
let d: u64 = w.depth.wrapping_sub(1);
w.depth = d;
if d >= 64 {
tw_pop_spill(w, d.wrapping_sub(64));
}
}

#[inline(always)]
pub(crate) fn htm_emit_close_tag(o: &mut Vec<u8>, tag: Tag, w: &mut TagWriter) {
if w.compact {
tw_pop(w);
if redundant_strong(w, tag) {
return;
}
}
o.extend_from_slice(htm_close_bytes(tag));
}

#[inline(always)]
pub(crate) fn htm_emit_open_tag(o: &mut Vec<u8>, tag: Tag, w: &mut TagWriter) {
if !w.compact || !redundant_strong(w, tag) {
o.extend_from_slice(htm_open_bytes(tag));
}
if w.compact {
tw_push(w, tag);
}
}

#[inline]
pub(crate) fn for_each_delim_tag(head: u64, tags: &[TagNode], mut each: impl FnMut(Tag)) {
let is_inline = head >= TAG_INLINE_EM;
let mut i = head;
while i != INL_NONE {
let (tag, next) = if is_inline {
(inline_to_tag(i), INL_NONE)
} else {
let t = tags[i as usize];
(t.tag, t.next)
};
each(tag);
i = next;
}
}

pub(crate) fn htm_emit_delim_tags_slow(o: &mut Vec<u8>, delims: &[Delim], slot: u64, tags: &[TagNode], w: &mut TagWriter) {
let d = delims[slot as usize];
for_each_delim_tag(d.closes_head, tags, |tag| htm_emit_close_tag(o, tag, w));
if d.literal > 0 {
out_repeat(o, d.ch, d.literal);
}
for_each_delim_tag(d.opens_head, tags, |tag| htm_emit_open_tag(o, tag, w));
}

pub(crate) fn emit_delim_tags(o: &mut Vec<u8>, delims: &[Delim], slot: u64, tags: &[TagNode], attrs: &mut AnsStyle) {
let d = delims[slot as usize];
for_each_delim_tag(d.closes_head, tags, |tag| ans_close(o, tag, attrs));
if d.literal > 0 {
out_repeat(o, d.ch, d.literal);
}
for_each_delim_tag(d.opens_head, tags, |tag| ans_open(o, tag, attrs));
}

pub(crate) fn emit_inline_delim(delims: &[Delim], slot: u64, tags: &[TagNode], scratch: &mut Vec<u8>, mut emit: impl FnMut(Inline<'_>)) {
let d = delims[slot as usize];
for_each_delim_tag(d.closes_head, tags, |tag| emit(Inline::Close(tag)));
if d.literal > 0 {
let byte: u8 = d.ch;
if d.literal <= 64 {
let buf: [u8; 64] = [byte; 64];
emit(Inline::Text(&buf[..d.literal as usize]));
} else {
scratch.clear();
out_repeat(scratch, byte, d.literal);
emit(Inline::Text(scratch));
}
}
for_each_delim_tag(d.opens_head, tags, |tag| emit(Inline::Open(tag)));
}

pub(crate) fn emit_inline_code(raw: &[u8], scratch: &mut Vec<u8>, mut emit: impl FnMut(Inline<'_>)) {
let (a, b): (u64, u64) = code_span_bounds(raw);
let body = &raw[a as usize..b as usize];
let nl = rt::bytes::find_byte(body, 0, body.len() as u64, 10);
if nl == body.len() as u64 {
emit(Inline::Code(body));
return;
}
scratch.clear();
let mut seg: u64 = 0;
let mut hit: u64 = nl;
loop {
if hit > seg {
scratch.extend_from_slice(&body[seg as usize..hit as usize]);
}
if hit >= body.len() as u64 {
break;
}
scratch.push(32);
seg = hit + 1;
hit = rt::bytes::find_byte(body, seg, body.len() as u64, 10);
}
emit(Inline::Code(scratch));
}
