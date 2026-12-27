//! `pkg/md/inline/emit.blood`.
use crate::*;

#[inline]
pub(crate) fn emit_plain_bytes(o: &mut Out, bs: &[u8], mode: RenderMode) {
match mode {
RenderMode::Html | RenderMode::Xhtml => rh_escape(o, bs, mode),
RenderMode::Ansi => ans_push_clean(o, bs),
}
}

/// Emits a code span `raw` with `\n` folded to space and one leading + trailing space stripped
/// when both ends are space/newline and the span is not all spaces.
pub(crate) fn emit_code_span(o: &mut Out, raw: &[u8], mode: RenderMode) {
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
out_byte(o, 32);
seg = nl.wrapping_add(1);
}
}

/// Both renderers walk exactly the same description tokens, even for nested
/// images. Wrappers disappear but unmatched delimiter bytes remain literal.
#[cold]
pub(crate) fn emit_alt_token(o: &mut Out, sb: &[u8], sc: &InlScratch, t: Tok, mode: RenderMode) {
match t {
Tok::TextSrc { st, en } => if en > st {
emit_plain_bytes(o, &sb[st as usize..en as usize], mode);
},
Tok::TextPool { st, en } => if en > st {
emit_plain_bytes(o, out_view_range(&sc.pool, st, en), mode);
},
Tok::Code { st, en } => emit_code_span(o, &sb[st as usize..en as usize], mode),
Tok::Html { st, en } => if matches!(mode, RenderMode::Xhtml) {
rh_escape(o, &sb[st as usize..en as usize], mode);
},
Tok::Open(..) | Tok::Close(..) => {},
Tok::AutoUri { st, en } | Tok::AutoEmail { st, en } | Tok::AutoAddr { st, en } | Tok::AutoWww { st, en } => emit_plain_bytes(o, &sb[st as usize..en as usize], mode),
Tok::AutoUriPool { st, en } => emit_plain_bytes(o, out_view_range(&sc.pool, st, en), mode),
Tok::Break(..) => out_byte(o, if matches!(mode, RenderMode::Xhtml) {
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
pub(crate) fn htm_emit_close_tag(o: &mut Out, tag: Tag, w: &mut TagWriter) {
if w.compact {
tw_pop(w);
if redundant_strong(w, tag) {
return;
}
}
out_bytes(o, htm_close_bytes(tag));
}

#[inline(always)]
pub(crate) fn htm_emit_open_tag(o: &mut Out, tag: Tag, w: &mut TagWriter) {
if !w.compact || !redundant_strong(w, tag) {
out_bytes(o, htm_open_bytes(tag));
}
if w.compact {
tw_push(w, tag);
}
}

pub(crate) fn htm_emit_delim_tags_slow(o: &mut Out, delims: &[Delim], slot: u64, tags: &[TagNode], w: &mut TagWriter) {
let ch: u64 = delims[slot as usize].closes_head;
if ch >= TAG_INLINE_EM {
if ch != INL_NONE {
htm_emit_close_tag(o, inline_to_tag(ch), w);
}
} else {
let mut i: u64 = ch;
while i != INL_NONE {
let t = tags[i as usize];
htm_emit_close_tag(o, t.tag, w);
i = t.next;
}
}
let lit: u64 = delims[slot as usize].literal;
if lit > 0 {
out_repeat(o, delims[slot as usize].ch, lit);
}
let oh: u64 = delims[slot as usize].opens_head;
if oh >= TAG_INLINE_EM {
if oh != INL_NONE {
htm_emit_open_tag(o, inline_to_tag(oh), w);
}
} else {
let mut i: u64 = oh;
while i != INL_NONE {
let t = tags[i as usize];
htm_emit_open_tag(o, t.tag, w);
i = t.next;
}
}
}

pub(crate) fn emit_delim_tags(o: &mut Out, delims: &[Delim], slot: u64, tags: &[TagNode], attrs: &mut AnsStyle) {
let ch: u64 = delims[slot as usize].closes_head;
if ch >= TAG_INLINE_EM {
if ch != INL_NONE {
ans_close(o, inline_to_tag(ch), attrs);
}
} else {
let mut i: u64 = ch;
while i != INL_NONE {
let t = tags[i as usize];
ans_close(o, t.tag, attrs);
i = t.next;
}
}
let lit: u64 = delims[slot as usize].literal;
if lit > 0 {
out_repeat(o, delims[slot as usize].ch, lit);
}
let oh: u64 = delims[slot as usize].opens_head;
if oh >= TAG_INLINE_EM {
if oh != INL_NONE {
ans_open(o, inline_to_tag(oh), attrs);
}
} else {
let mut i: u64 = oh;
while i != INL_NONE {
let t = tags[i as usize];
ans_open(o, t.tag, attrs);
i = t.next;
}
}
}

pub(crate) fn emit_inline_delim(delims: &[Delim], slot: u64, tags: &[TagNode], scratch: &mut Out, mut emit: impl FnMut(Inline<'_>)) {
let ch: u64 = delims[slot as usize].closes_head;
if ch >= TAG_INLINE_EM {
if ch != INL_NONE {
emit(Inline::Close(inline_to_tag(ch)));
}
} else {
let mut i: u64 = ch;
while i != INL_NONE {
let t = tags[i as usize];
emit(Inline::Close(t.tag));
i = t.next;
}
}
let lit: u64 = delims[slot as usize].literal;
if lit > 0 {
let byte: u8 = delims[slot as usize].ch;
if lit <= 64 {
let buf: [u8; 64] = [byte; 64];
emit(Inline::Text(&buf[..lit as usize]));
} else {
scratch.clear();
out_repeat(scratch, byte, lit);
emit(Inline::Text(scratch.view_of()));
}
}
let oh: u64 = delims[slot as usize].opens_head;
if oh >= TAG_INLINE_EM {
if oh != INL_NONE {
emit(Inline::Open(inline_to_tag(oh)));
}
} else {
let mut i: u64 = oh;
while i != INL_NONE {
let t = tags[i as usize];
emit(Inline::Open(t.tag));
i = t.next;
}
}
}

pub(crate) fn emit_inline_code(raw: &[u8], scratch: &mut Out, mut emit: impl FnMut(Inline<'_>)) {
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
out_bytes(scratch, &body[seg as usize..hit as usize]);
}
if hit >= body.len() as u64 {
break;
}
out_byte(scratch, 32);
seg = hit + 1;
hit = rt::bytes::find_byte(body, seg, body.len() as u64, 10);
}
emit(Inline::Code(scratch.view_of()));
}
