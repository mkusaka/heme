//! `pkg/md/inline.blood`.
use crate::*;

/// What a matched delimiter pair wraps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
Em,
Strong,
Del,
}
rt::shown_piece!(Tag);
impl std::fmt::Display for Tag {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Tag::Em => f.write_str("Tag.Em"),
Tag::Strong => f.write_str("Tag.Strong"),
Tag::Del => f.write_str("Tag.Del"),
}
}
}

/// Output mode shared by plain-text and inline-token helpers across HTML and ANSI renderers.
#[derive(Clone, Copy, Debug)]
pub(crate) enum RenderMode {
Html,
Xhtml,
Ansi,
}

/// No link/entry inside compact dense `u64` arrays and intrusive tag lists.
pub(crate) const INL_NONE: u64 = 0xffff_ffff_ffff_ffff;

/// Whether an inline line break is soft (`\n`) or hard (`<br>\n`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakKind {
Soft,
Hard,
}
rt::shown_piece!(BreakKind);
impl std::fmt::Display for BreakKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
BreakKind::Soft => f.write_str("BreakKind.Soft"),
BreakKind::Hard => f.write_str("BreakKind.Hard"),
}
}
}

/// One parsed inline event emitted by `Inlines.parse`.
///
/// Borrowed byte slices are valid only for the duration of the callback. `Text` is already
/// entity- and escape-decoded, and `Code` has line feeds folded to spaces with a matching pair
/// of outer spaces stripped per CommonMark; raw NUL bytes are left to the caller's renderer.
/// `Open`/`Close`, `Link`/`EndLink`, and `Image`/`EndImage` are always emitted in balanced pairs.
/// On `Autolink`, `safe` matches the HTML renderer's URL policy: always `true` for `Email` and
/// `Www` (where callers prepend `mailto:` or `http://`), and checked via the safe-scheme
/// allowlist for `Uri` and `Address`. Angle-bracket `Uri` autolinks have character references
/// decoded without backslash unescaping; bare GFM autolinks are kept verbatim.
#[derive(Clone, Copy, Debug)]
pub enum Inline<'a> {
Text(&'a [u8]),
Code(&'a [u8]),
Html(&'a [u8]),
Autolink { kind: AutoKind, text: &'a [u8], safe: bool },
Open(Tag),
Close(Tag),
Link { dest: &'a [u8], title: Option<&'a [u8]>, safe: bool },
EndLink,
Image { dest: &'a [u8], title: Option<&'a [u8]>, safe: bool },
EndImage,
Break(BreakKind),
}

/// Zero-allocation inline token shared by HTML and ANSI renderers.
/// Keeping the source/autolink kind in the enum tag fits every variant in 24 bytes (instead of 32).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Tok {
TextSrc { st: u64, en: u64 },
TextPool { st: u64, en: u64 },
Code { st: u64, en: u64 },
Html { st: u64, en: u64 },
AutoUri { st: u64, en: u64 },
AutoUriPool { st: u64, en: u64 },
AutoEmail { st: u64, en: u64 },
AutoAddr { st: u64, en: u64 },
AutoWww { st: u64, en: u64 },
Open(u64),
Close(u64),
Break(BreakKind),
Delim(u64),
}

#[inline(always)]
pub(crate) fn tok_autolink(span: AutoHit) -> Tok {
let en = auto_end(span);
match span.en_kind & 3 {
0 => Tok::AutoUri { st: span.st, en },
1 => Tok::AutoEmail { st: span.st, en },
2 => Tok::AutoAddr { st: span.st, en },
_ => Tok::AutoWww { st: span.st, en },
}
}

/// Decodes CommonMark §2.5 character references (without backslash unescaping) in `raw` into
/// `pool`, starting at `first`. Returns `.None` when no valid reference occurs so callers keep
/// the source span.
#[cold]
pub(crate) fn decode_angle_uri(raw: &[u8], first: u64, pool: &mut Out) -> Option<Span> {
let n = raw.len() as u64;
let mut start: Option<u64> = None;
let mut seg: u64 = 0;
let mut amp = first;
while amp < n {
let (next, packed) = entity_lookup(raw, amp);
if next != 0 {
if matches!(start, None) {
start = Some(out_len(pool));
}
if amp > seg {
out_bytes(pool, &raw[seg as usize..amp as usize]);
}
entity_push(pool, packed);
seg = next;
amp = rt::bytes::find_byte(raw, next, n, b'&');
} else {
amp = rt::bytes::find_byte(raw, amp + 1, n, b'&');
}
}
let Some(s0) = start else {
return None;
};
if seg < n {
out_bytes(pool, &raw[seg as usize..n as usize]);
}
Some(Span { start: s0, end: out_len(pool) })
}

/// Builds a token for a `<...>` autolink. Only `Uri` autolinks can contain `;` (so only they
/// can hold character references); spans without a valid reference stay zero-copy.
#[inline(always)]
pub(crate) fn angle_autolink_token(sb: &[u8], span: AutoHit, pool: &mut Out) -> Tok {
let en = auto_end(span);
if matches!(auto_kind(span), AutoKind::Uri) {
let amp = rt::bytes::find_byte(sb, span.st, en, b'&');
if amp < en && let Some(sp) = decode_angle_uri(&sb[span.st as usize..en as usize], amp - span.st, pool) {
return Tok::AutoUriPool { st: sp.start, en: sp.end };
}
return Tok::AutoUri { st: span.st, en };
}
tok_autolink(span)
}

/// Intrusive linked-list node for opening/closing tags collected on a delimiter run.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TagNode {
pub(crate) tag: Tag,
pub(crate) next: u64,
}

/// Flat `copy` delimiter entry stored in `InlScratch.delims` with zero per-delimiter `Vec`s.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Delim {
pub(crate) ch: u8,
pub(crate) can_open: bool,
pub(crate) can_close: bool,
pub(crate) orig_len: u64,
pub(crate) literal: u64,
pub(crate) opens_head: u64,
pub(crate) closes_head: u64,
pub(crate) closes_tail: u64,
}

/// Pending accumulated plain text before flushing to `Tok.Text`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum TextRun {
Empty,
Src { st: u64, en: u64 },
Pool { st: u64, en: u64 },
}

/// Three-phase lazy acceleration table for adversarial inputs: direct linear scan until the
/// first miss trips the guard, then one O(N) table build reused thereafter.
#[derive(Clone, Debug)]
pub(crate) enum LazyVec {
Direct,
Tripped,
Built(Vec<u64>),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum BracketKind {
Link,
Image,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Bracket {
pub(crate) at: u64,
pub(crate) token: u64,
pub(crate) first: u64,
pub(crate) kind: BracketKind,
pub(crate) prior_link: u64,
}

/// Source bytes for a plain inline link, decoded bytes in this paragraph,
/// or the shared document book for a reference. Destination and optional
/// title always live together. An explicit empty title is not an absent one.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Origin {
Source,
Paragraph,
Document,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Target {
pub(crate) origin: Origin,
pub(crate) dest: Span,
pub(crate) title: Option<Span>,
pub(crate) safe: bool,
pub(crate) url_safe: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Link {
pub(crate) kind: BracketKind,
pub(crate) target: Target,
}

#[inline]
pub(crate) fn target_bytes<'a>(s: &'a [u8], sc: &'a InlScratch, origin: Origin) -> &'a [u8] {
match origin {
Origin::Source => s,
Origin::Paragraph => sc.pool.view_of(),
Origin::Document => sc.refs.bytes.view_of(),
}
}

#[inline]
pub(crate) fn link_dest<'a>(s: &'a [u8], sc: &'a InlScratch, t: Target) -> &'a [u8] {
let bytes = target_bytes(s, sc, t.origin);
&bytes[t.dest.start as usize..t.dest.end as usize]
}

/// Reusable inline scratch arenas shared across an entire document render.
#[derive(Clone, Debug)]
pub(crate) struct InlScratch {
pub(crate) flavor: Flavor,
pub(crate) refs: RefBook,
pub(crate) brackets: Vec<Bracket>,
pub(crate) links: Vec<Link>,
pub(crate) toks: Vec<Tok>,
pub(crate) delims: Vec<Delim>,
pub(crate) tags: Vec<TagNode>,
pub(crate) dstack: DStack,
pub(crate) html_tags: TagWriter,
pub(crate) pool: Out,
}

pub(crate) fn inl_scratch_new() -> InlScratch {
InlScratch { flavor: Flavor::Document, refs: ref_book_new(), brackets: Vec::new(), links: Vec::new(), toks: Vec::new(), delims: Vec::new(), tags: Vec::new(), dstack: dstack_new(), html_tags: TagWriter { mode: RenderMode::Html, parents: Vec::new(), compact: false, bits: 0, depth: 0, floor: 0 }, pool: Out::new(0) }
}

/// The angle scanner stops at another '<', so a run of unmatched openers
/// cannot repeatedly search the entire paragraph for a closing '>'.
#[inline]
pub(crate) fn angle_at(s: &[u8], at: u64, flavor: Flavor) -> AutoHit {
let st = at + 1;
let en = rt::bytes::find_byte2(s, st, s.len() as u64, b'<', b'>');
if en == s.len() as u64 || s[en as usize] != b'>' {
return AUTO_NONE;
}
let u = &s[st as usize..en as usize];
let Some(kind) = angle_link(u) else {
return AUTO_NONE;
};
if matches!(flavor, Flavor::Document) && matches!(kind, AutoKind::Uri) {
if (u.len() == 8 && inl_ci_prefix_b(u, b"https://")) || (u.len() == 7 && (inl_ci_prefix_b(u, b"http://") || inl_ci_prefix_b(u, b"mailto:"))) {
return AUTO_NONE;
}
}
auto_pack(kind, st, en)
}

/// One lexical pass. Code, HTML and angle autolinks consume their whole spans
/// before brackets get a chance to close. A second pass over tokens, not
/// source bytes, resolves emphasis in each successful link's scope.
pub(crate) fn inl_parse_into(sb: &[u8], sc: &mut InlScratch) -> bool {
let bare: AutoHit = if matches!(sc.flavor, Flavor::Gfm) {
bare_next(sb, 0)
} else {
AUTO_NONE
};
let first_hit = inl_special_at_b(sb, 0, auto_start(bare, sb.len() as u64));
if first_hit == sb.len() as u64 {
return false;
}
inl_parse_rest(sb, 0, first_hit, bare, sc);
true
}

/// Keep the complete source: delimiter flanking at the start of the
/// remaining text still depends on the byte before it.
#[inline(always)]
pub(crate) fn inl_parse_rest_probe(sb: &[u8], from: u64, first_hit: u64, probe: u64, sc: &mut InlScratch) {
inl_parse_rest_ex(sb, from, first_hit, AUTO_NONE, probe, sc);
}

#[inline(always)]
pub(crate) fn inl_parse_rest(sb: &[u8], from: u64, first_hit: u64, initial: AutoHit, sc: &mut InlScratch) {
inl_parse_rest_ex(sb, from, first_hit, initial, INL_NONE, sc);
}

pub(crate) fn inl_parse_rest_ex(sb: &[u8], from: u64, first_hit: u64, initial: AutoHit, init_probe: u64, sc: &mut InlScratch) {
let slen = sb.len() as u64;
let mut bare = initial;
let mut probe: u64 = init_probe;
let mut probe_from: u64 = from;
let mut stop: u64 = if probe < slen {
auto_probe_min_start(sb, from, probe)
} else {
auto_start(bare, slen)
};
sc.toks.clear();
sc.delims.clear();
sc.tags.clear();
sc.pool.clear();
sc.brackets.clear();
sc.links.clear();
if slen >= 64 {
buf_reserve(&mut sc.toks, (slen >> 3u64).min(64));
}
let mut ticks = LazyVec::Direct;
let mut raw = RawScan { comment: INL_NONE, pi: INL_NONE, cdata: INL_NONE, gt: INL_NONE, dq: INL_NONE, sq: INL_NONE };
let mut last_link: u64 = 0;
let mut paren: u64 = 0;
let mut mbase: u64 = 0;
let mut mmask: u64 = 0;
let mut tr = TextRun::Empty;
if first_hit > from {
tr_push_src(&mut tr, &mut sc.pool, sb, from, first_hit);
}
let mut i = first_hit;
while i < slen {
if stop < i {
if probe < slen && probe >= i {
probe_from = i;
stop = auto_probe_min_start(sb, i, probe);
} else {
probe = INL_NONE;
bare = bare_next(sb, i);
stop = auto_start(bare, slen);
}
}
let hit = if i == first_hit {
i
} else {
inl_next_special(sb, i, stop, &mut mbase, &mut mmask)
};
if hit > i {
tr_push_src(&mut tr, &mut sc.pool, sb, i, hit);
i = hit;
}
if i >= slen {
break;
}
if i == stop && probe < slen {
bare = bare_next_from(sb, probe_from, probe);
probe = INL_NONE;
stop = auto_start(bare, slen);
if i != stop {
continue;
}
}
if i == stop && auto_is_some(bare) {
// A bare URL inside a label cannot swallow the closing ']' or
// its destination. Continue normal inline parsing of that label.
if !sc.brackets.is_empty() {
bare = bare_next(sb, auto_end(bare));
stop = auto_start(bare, slen);
continue;
}
let span = bare_finish(sb, bare);
tr_flush(&mut tr, &mut sc.toks);
sc.toks.push(tok_autolink(span));
i = auto_end(span);
continue;
}
let b: u8 = sb[i as usize];
if b == b'\\' {
if i.wrapping_add(1) >= slen {
tr_push_src(&mut tr, &mut sc.pool, sb, i, i.wrapping_add(1));
i = i.wrapping_add(1);
} else {
let nb: u8 = sb[i.wrapping_add(1) as usize];
if nb == 10 {
tr_flush(&mut tr, &mut sc.toks);
sc.toks.push(Tok::Break(BreakKind::Hard));
i = i.wrapping_add(2);
} else if inl_punct(nb) {
tr_push_byte(&mut tr, &mut sc.pool, sb, nb);
i = i.wrapping_add(2);
} else {
tr_push_src(&mut tr, &mut sc.pool, sb, i, i.wrapping_add(1));
i = i.wrapping_add(1);
}
}
} else if b == 96 {
let n: u64 = run_len_b(sb, i, slen, 96);
match lazy_find_tick_in(&mut ticks, sb, i, n) {
Some(end) => {
tr_flush(&mut tr, &mut sc.toks);
sc.toks.push(Tok::Code { st: i.wrapping_add(n), en: end });
i = end.wrapping_add(n);
},
None => {
tr_push_src(&mut tr, &mut sc.pool, sb, i, i.wrapping_add(n));
i = i.wrapping_add(n);
},
}
} else if b == b'*' || b == b'_' || b == b'~' {
let n = run_len_b(sb, i, slen, b);
// GitHub accepts matching runs of one or two, while the document
// renderer consumes pairs from longer runs. CommonMark has no strike.
if b == b'~' && (matches!(sc.flavor, Flavor::CommonMark) || (matches!(sc.flavor, Flavor::Gfm) && n > 2) || (matches!(sc.flavor, Flavor::Document) && n < 2)) {
tr_push_src(&mut tr, &mut sc.pool, sb, i, i.wrapping_add(n));
i = i.wrapping_add(n);
continue;
}
let (can_open, can_close) = run_flanks(sb, i, n, b);
if !can_open && !can_close {
tr_push_src(&mut tr, &mut sc.pool, sb, i, i.wrapping_add(n));
} else {
tr_flush(&mut tr, &mut sc.toks);
let slot: u64 = sc.delims.len() as u64;
sc.delims.push(Delim { ch: b, orig_len: n, literal: n, can_open, can_close, opens_head: INL_NONE, closes_head: INL_NONE, closes_tail: INL_NONE });
sc.toks.push(Tok::Delim(slot));
}
i = i.wrapping_add(n);
} else if b == b'[' || (b == b'!' && i.wrapping_add(1) < slen && sb[i.wrapping_add(1) as usize] == b'[') {
// Without definitions or bare links to suppress, no opener
// after the last ')' can matter. Search each byte at most once.
if i >= paren && probe >= slen && !auto_is_some(bare) && sc.refs.map.len() == 0 {
paren = rt::bytes::find_byte(sb, i, slen, b')');
}
if paren == slen {
let step: u64 = if b == b'[' {
run_len_b(sb, i, slen, b'[')
} else {
1
};
tr_push_src(&mut tr, &mut sc.pool, sb, i, i.wrapping_add(step));
i = i.wrapping_add(step);
continue;
}
tr_flush(&mut tr, &mut sc.toks);
i = push_brackets(sc, sb, i, last_link);
} else if b == b']' && !sc.brackets.is_empty() {
if let Some(after) = close_bracket(sb, i, &mut last_link, &mut tr, sc) {
i = after;
} else {
tr_push_src(&mut tr, &mut sc.pool, sb, i, i.wrapping_add(1));
i = i.wrapping_add(1);
}
} else if b == b']' {
let step: u64 = run_len_b(sb, i, slen, b']');
tr_push_src(&mut tr, &mut sc.pool, sb, i, i.wrapping_add(step));
i = i.wrapping_add(step);
} else if b == b'!' {
tr_push_src(&mut tr, &mut sc.pool, sb, i, i.wrapping_add(1));
i = i.wrapping_add(1);
} else if b == 38 {
let (next, e) = entity_lookup(sb, i);
if next != 0 {
let pst: u64 = tr_open_pool(&mut tr, &mut sc.pool, sb);
entity_push(&mut sc.pool, e);
tr = TextRun::Pool { st: pst, en: out_len(&sc.pool) };
i = next;
} else {
// Not a reference: the `&` and the plain run after it stay one text run.
let nx: u64 = inl_next_special(sb, i.wrapping_add(1), stop, &mut mbase, &mut mmask);
tr_push_src(&mut tr, &mut sc.pool, sb, i, nx);
i = nx;
}
} else if b == b'<' {
let aspan = angle_at(sb, i, sc.flavor);
if auto_is_some(aspan) {
tr_flush(&mut tr, &mut sc.toks);
sc.toks.push(angle_autolink_token(sb, aspan, &mut sc.pool));
i = auto_end(aspan).wrapping_add(1);
} else if let Some(end) = raw_inline_end(sb, i, &mut raw) {
tr_flush(&mut tr, &mut sc.toks);
sc.toks.push(Tok::Html { st: i, en: end });
i = end;
} else {
tr_push_src(&mut tr, &mut sc.pool, sb, i, i.wrapping_add(1));
i = i.wrapping_add(1);
}
} else {
let kind = line_break(&mut tr, sb, i);
tr_flush(&mut tr, &mut sc.toks);
sc.toks.push(Tok::Break(kind));
i = i.wrapping_add(1);
}
}
tr_flush(&mut tr, &mut sc.toks);
if sc.delims.len() > 1 {
if sc.links.is_empty() {
inl_resolve_delims_flat(&mut sc.delims, &mut sc.tags, &mut sc.dstack);
} else {
inl_resolve_delims(&sc.toks, &mut sc.delims, &mut sc.tags, &mut sc.dstack);
}
}
}

pub(crate) fn parse_inlines_with(inl: &mut InlScratch, scratch: &mut Out, text: &[u8], mut emit: impl FnMut(Inline<'_>)) {
if text.is_empty() {
return;
}
if !inl_parse_into(text, inl) {
emit(Inline::Text(text));
return;
}
let toks = &inl.toks[..];
let delims = &inl.delims[..];
let tags = &inl.tags[..];
let links = &inl.links[..];
for &t in toks.iter() {
match t {
Tok::TextSrc { st, en } => if en > st {
emit(Inline::Text(&text[st as usize..en as usize]));
},
Tok::TextPool { st, en } => if en > st {
emit(Inline::Text(out_view_range(&inl.pool, st, en)));
},
Tok::Code { st, en } => emit_inline_code(&text[st as usize..en as usize], scratch, &mut emit),
Tok::Html { st, en } => emit(Inline::Html(&text[st as usize..en as usize])),
Tok::AutoUri { st, en } => {
let url = &text[st as usize..en as usize];
emit(Inline::Autolink { kind: AutoKind::Uri, text: url, safe: safe_url_bytes(url) });
},
Tok::AutoUriPool { st, en } => {
let url = out_view_range(&inl.pool, st, en);
emit(Inline::Autolink { kind: AutoKind::Uri, text: url, safe: safe_url_bytes(url) });
},
Tok::AutoEmail { st, en } => emit(Inline::Autolink { kind: AutoKind::Email, text: &text[st as usize..en as usize], safe: true }),
Tok::AutoAddr { st, en } => {
let url = &text[st as usize..en as usize];
emit(Inline::Autolink { kind: AutoKind::Address, text: url, safe: safe_url_bytes(url) });
},
Tok::AutoWww { st, en } => emit(Inline::Autolink { kind: AutoKind::Www, text: &text[st as usize..en as usize], safe: true }),
Tok::Open(slot) => {
let link = links[slot as usize];
let dest = link_dest(text, inl, link.target);
let title: Option<&[u8]> = match link.target.title {
Some(sp) => Some(&target_bytes(text, inl, link.target.origin)[sp.start as usize..sp.end as usize]),
None => None,
};
match link.kind {
BracketKind::Link => emit(Inline::Link { dest, title, safe: link.target.safe }),
BracketKind::Image => emit(Inline::Image { dest, title, safe: link.target.safe }),
}
},
Tok::Close(slot) => {
match links[slot as usize].kind {
BracketKind::Link => emit(Inline::EndLink),
BracketKind::Image => emit(Inline::EndImage),
}
},
Tok::Break(kind) => emit(Inline::Break(kind)),
Tok::Delim(slot) => emit_inline_delim(delims, slot, tags, scratch, &mut emit),
}
}
}

impl Inlines {
/// Parse inline Markdown inside `text` using the document's `Flavor` and accumulated link
/// reference definitions, invoking `emit` for each inline event in order.
/// Matching the built-in renderers, an image whose entire label is another image
/// (`![![a](u)](v)`) collapses onto the outer image's target while preserving the inner alt text.
pub fn parse(&mut self, text: &[u8], mut emit: impl FnMut(Inline<'_>)) {
parse_inlines_with(&mut self.inl, &mut self.cell_buf, text, &mut emit);
}
}

impl Inlines {
/// Parse inline Markdown inside a pipe-table header or body `cell`, unescaping `\|` sequences
/// first (including inside backtick code spans) to match GFM table rules and the built-in HTML
/// and ANSI renderers.
pub fn parse_cell(&mut self, cell: &[u8], mut emit: impl FnMut(Inline<'_>)) {
if rt::bytes::find_byte(cell, 0, cell.len() as u64, 92) == cell.len() as u64 {
parse_inlines_with(&mut self.inl, &mut self.cell_buf, cell, &mut emit);
return;
}
self.cell_unesc.clear();
unescape_pipes_into(&mut self.cell_unesc, cell, 0, cell.len() as u64);
parse_inlines_with(&mut self.inl, &mut self.cell_buf, self.cell_unesc.view_of(), &mut emit);
}
}
