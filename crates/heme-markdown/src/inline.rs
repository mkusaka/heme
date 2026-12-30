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
/// decoded without backslash unescaping; bare GFM `Uri` and `Www` autolinks are kept verbatim,
/// while bare GFM `Email` and `Address` autolinks are matched on decoded text.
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
AutoEmailPool { st: u64, en: u64 },
AutoAddr { st: u64, en: u64 },
AutoAddrPool { st: u64, en: u64 },
AutoWww { st: u64, en: u64 },
Open(u64),
Close(u64),
Break(BreakKind),
Delim(u64),
}

#[inline(always)]
pub(crate) fn tok_autolink(span: AutoHit) -> Tok {
let en = auto_end(span);
if matches!(auto_kind(span), AutoKind::Uri) {
Tok::AutoUri { st: span.st, en }
} else {
Tok::AutoWww { st: span.st, en }
}
}

/// Decodes CommonMark §2.5 character references (without backslash unescaping) in `raw` into
/// `pool`, starting at `first`. Returns `.None` when no valid reference occurs so callers keep
/// the source span.
#[cold]
pub(crate) fn decode_angle_uri(raw: &[u8], first: u64, pool: &mut Vec<u8>) -> Option<Span> {
let n = raw.len() as u64;
let mut start: Option<u64> = None;
let mut seg: u64 = 0;
let mut amp = first;
while amp < n {
let (next, packed) = entity_lookup(raw, amp);
if next != 0 {
if matches!(start, None) {
start = Some(pool.len() as u64);
}
if amp > seg {
pool.extend_from_slice(&raw[seg as usize..amp as usize]);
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
pool.extend_from_slice(&raw[seg as usize..n as usize]);
}
Some(Span { start: s0, end: pool.len() as u64 })
}

/// Builds a token for a `<...>` autolink. Only `Uri` autolinks can contain `;` (so only they
/// can hold character references); spans without a valid reference stay zero-copy.
#[inline(always)]
pub(crate) fn angle_autolink_token(sb: &[u8], span: AutoHit, pool: &mut Vec<u8>) -> Tok {
let en = auto_end(span);
if matches!(auto_kind(span), AutoKind::Uri) {
let amp = rt::bytes::find_byte(sb, span.st, en, b'&');
if amp < en && let Some(sp) = decode_angle_uri(&sb[span.st as usize..en as usize], amp - span.st, pool) {
return Tok::AutoUriPool { st: sp.start, en: sp.end };
}
return Tok::AutoUri { st: span.st, en };
}
Tok::AutoEmail { st: span.st, en }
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
Origin::Paragraph => &sc.pool[..],
Origin::Document => &sc.refs.bytes[..],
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
pub(crate) pool: Vec<u8>,
}

pub(crate) fn inl_scratch_new() -> InlScratch {
InlScratch { flavor: Flavor::Document, refs: ref_book_new(), brackets: Vec::new(), links: Vec::new(), toks: Vec::new(), delims: Vec::new(), tags: Vec::new(), dstack: dstack_new(), html_tags: TagWriter { mode: RenderMode::Html, parents: Vec::new(), compact: false, bits: 0, depth: 0, floor: 0 }, pool: Vec::with_capacity(0) }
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
#[inline(always)]
pub(crate) fn has_raw_email(flavor: Flavor, bytes: &[u8]) -> bool {
matches!(flavor, Flavor::Gfm) && auto_is_some(find_email_from(bytes, 0))
}

pub(crate) fn inl_parse_into(sb: &[u8], sc: &mut InlScratch) -> bool {
let bare: AutoHit = if matches!(sc.flavor, Flavor::Gfm) {
bare_next(sb, 0)
} else {
AUTO_NONE
};
let first_hit = inl_special_at_b(sb, 0, auto_start(bare, sb.len() as u64));
if first_hit == sb.len() as u64 && !has_raw_email(sc.flavor, sb) {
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
tr = TextRun::Pool { st: pst, en: sc.pool.len() as u64 };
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
if matches!(sc.flavor, Flavor::Gfm) {
let plen = sc.pool.len() as u64;
if rt::bytes::find_byte(sb, from, slen, b'@') < slen || (plen > 0 && rt::bytes::find_byte(&sc.pool, 0, plen, b'@') < plen) {
inl_autolink_emails(sb, sc);
}
}
}

pub(crate) fn find_email_from(bytes: &[u8], from: u64) -> AutoHit {
let n = bytes.len() as u64;
let mut floor = from;
let mut search = from;
while search < n {
let at = rt::bytes::find_byte(bytes, search, n, b'@');
if at >= n {
return AUTO_NONE;
}
let hit = auto_email_at(bytes, at, floor);
if auto_is_some(hit) {
return hit;
}
search = at.wrapping_add(1);
floor = at.wrapping_add(1);
}
AUTO_NONE
}

pub(crate) fn push_email_text(out: &mut Vec<Tok>, st: u64, en: u64, in_pool: bool) {
if en <= st {
return;
}
out.push(if in_pool {
Tok::TextPool { st, en }
} else {
Tok::TextSrc { st, en }
});
}

pub(crate) fn emit_email_splits(bytes: &[u8], base: u64, in_pool: bool, first: AutoHit, out: &mut Vec<Tok>) {
let mut cur: u64 = 0;
let mut hit = first;
while auto_is_some(hit) {
let st = hit.st;
let en = auto_end(hit);
push_email_text(out, base.wrapping_add(cur), base.wrapping_add(st), in_pool);
let is_addr = matches!(auto_kind(hit), AutoKind::Address);
let tok: Tok = if in_pool {
if is_addr {
Tok::AutoAddrPool { st: base.wrapping_add(st), en: base.wrapping_add(en) }
} else {
Tok::AutoEmailPool { st: base.wrapping_add(st), en: base.wrapping_add(en) }
}
} else if is_addr {
Tok::AutoAddr { st: base.wrapping_add(st), en: base.wrapping_add(en) }
} else {
Tok::AutoEmail { st: base.wrapping_add(st), en: base.wrapping_add(en) }
};
out.push(tok);
cur = en;
hit = find_email_from(bytes, cur);
}
push_email_text(out, base.wrapping_add(cur), base.wrapping_add(bytes.len() as u64), in_pool);
}

pub(crate) fn flush_email_run(sb: &[u8], run_st: u64, run_en: u64, has_at: bool, sc: &mut InlScratch, tmp: &mut Vec<u8>, out: &mut Vec<Tok>) {
if run_st >= run_en {
return;
}
if !has_at {
for k in run_st..run_en {
out.push(sc.toks[k as usize]);
}
return;
}
if run_en.wrapping_sub(run_st) == 1 {
let t = sc.toks[run_st as usize];
match t {
Tok::TextSrc { st, en } => {
let bytes = &sb[st as usize..en as usize];
let hit = find_email_from(bytes, 0);
if auto_is_some(hit) {
emit_email_splits(bytes, st, false, hit, out);
} else {
out.push(t);
}
},
Tok::TextPool { st, en } => {
let bytes = &sc.pool[st as usize..en as usize];
let hit = find_email_from(bytes, 0);
if auto_is_some(hit) {
emit_email_splits(bytes, st, true, hit, out);
} else {
out.push(t);
}
},
_ => out.push(t),
}
return;
}
tmp.clear();
for k in run_st..run_en {
match sc.toks[k as usize] {
Tok::TextSrc { st, en } => if en > st {
tmp.extend_from_slice(&sb[st as usize..en as usize]);
},
Tok::TextPool { st, en } => {
if en > st {
tmp.extend_from_slice(&sc.pool[st as usize..en as usize]);
}
},
Tok::Delim(slot) => out_repeat(tmp, b'_', sc.delims[slot as usize].literal),
_ => {},
}
}
let bytes = &*tmp;
let hit = find_email_from(bytes, 0);
if !auto_is_some(hit) {
for k in run_st..run_en {
out.push(sc.toks[k as usize]);
}
return;
}
let p0 = sc.pool.len() as u64;
sc.pool.extend_from_slice(bytes);
if let Tok::Delim(slot) = sc.toks[run_st as usize] && sc.delims[slot as usize].closes_head != INL_NONE {
sc.delims[slot as usize].literal = 0;
out.push(Tok::Delim(slot));
}
emit_email_splits(bytes, p0, true, hit, out);
if let Tok::Delim(slot) = sc.toks[run_en.wrapping_sub(1) as usize] && sc.delims[slot as usize].opens_head != INL_NONE {
sc.delims[slot as usize].literal = 0;
out.push(Tok::Delim(slot));
}
}

/// Matches GFM email and `mailto:`/`xmpp:` autolinks over decoded, consolidated text runs after
/// delimiter resolution, skipping link subtrees to match cmark-gfm's postprocess pass.
#[cold]
pub(crate) fn inl_autolink_emails(sb: &[u8], sc: &mut InlScratch) {
let n = sc.toks.len() as u64;
let mut out: Vec<Tok> = Vec::new();
buf_reserve(&mut out, n);
let mut tmp: Vec<u8> = Vec::with_capacity(0);
let mut link_depth: u64 = 0;
let mut run_st: u64 = 0;
let mut run_en: u64 = 0;
let mut has_at = false;
for i in 0u64..n {
let t = sc.toks[i as usize];
if link_depth > 0 {
match t {
Tok::Open(slot) => if matches!(sc.links[slot as usize].kind, BracketKind::Link) {
link_depth = link_depth.wrapping_add(1);
},
Tok::Close(slot) => if matches!(sc.links[slot as usize].kind, BracketKind::Link) {
link_depth = link_depth.wrapping_sub(1);
},
_ => {},
}
out.push(t);
continue;
}
match t {
Tok::TextSrc { st, en } => {
if run_st == run_en {
run_st = i;
}
run_en = i.wrapping_add(1);
if !has_at && rt::bytes::find_byte(sb, st, en, b'@') < en {
has_at = true;
}
},
Tok::TextPool { st, en } => {
if run_st == run_en {
run_st = i;
}
run_en = i.wrapping_add(1);
if !has_at && rt::bytes::find_byte(&sc.pool, st, en, b'@') < en {
has_at = true;
}
},
Tok::Delim(slot) => {
let d = sc.delims[slot as usize];
let has_close = d.closes_head != INL_NONE;
let has_open = d.opens_head != INL_NONE;
if d.ch == b'_' && d.literal > 0 && !(has_close && has_open) {
if has_close {
flush_email_run(sb, run_st, run_en, has_at, sc, &mut tmp, &mut out);
run_st = i;
run_en = i.wrapping_add(1);
has_at = false;
} else {
if run_st == run_en {
run_st = i;
}
run_en = i.wrapping_add(1);
if has_open {
flush_email_run(sb, run_st, run_en, has_at, sc, &mut tmp, &mut out);
run_st = 0;
run_en = 0;
has_at = false;
}
}
} else {
flush_email_run(sb, run_st, run_en, has_at, sc, &mut tmp, &mut out);
run_st = 0;
run_en = 0;
has_at = false;
out.push(t);
}
},
Tok::Open(slot) => {
flush_email_run(sb, run_st, run_en, has_at, sc, &mut tmp, &mut out);
run_st = 0;
run_en = 0;
has_at = false;
if matches!(sc.links[slot as usize].kind, BracketKind::Link) {
link_depth = link_depth.wrapping_add(1);
}
out.push(t);
},
_ => {
flush_email_run(sb, run_st, run_en, has_at, sc, &mut tmp, &mut out);
run_st = 0;
run_en = 0;
has_at = false;
out.push(t);
},
}
}
flush_email_run(sb, run_st, run_en, has_at, sc, &mut tmp, &mut out);
sc.toks = out;
}

pub(crate) fn parse_inlines_with(inl: &mut InlScratch, scratch: &mut Vec<u8>, text: &[u8], mut emit: impl FnMut(Inline<'_>)) {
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
emit(Inline::Text(&inl.pool[st as usize..en as usize]));
},
Tok::Code { st, en } => emit_inline_code(&text[st as usize..en as usize], scratch, &mut emit),
Tok::Html { st, en } => emit(Inline::Html(&text[st as usize..en as usize])),
Tok::AutoUri { st, en } => {
let url = &text[st as usize..en as usize];
emit(Inline::Autolink { kind: AutoKind::Uri, text: url, safe: safe_url_bytes(url) });
},
Tok::AutoUriPool { st, en } => {
let url = &inl.pool[st as usize..en as usize];
emit(Inline::Autolink { kind: AutoKind::Uri, text: url, safe: safe_url_bytes(url) });
},
Tok::AutoEmail { st, en } => emit(Inline::Autolink { kind: AutoKind::Email, text: &text[st as usize..en as usize], safe: true }),
Tok::AutoEmailPool { st, en } => {
emit(Inline::Autolink { kind: AutoKind::Email, text: &inl.pool[st as usize..en as usize], safe: true });
},
Tok::AutoAddr { st, en } => {
let url = &text[st as usize..en as usize];
emit(Inline::Autolink { kind: AutoKind::Address, text: url, safe: safe_url_bytes(url) });
},
Tok::AutoAddrPool { st, en } => {
let url = &inl.pool[st as usize..en as usize];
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
parse_inlines_with(&mut self.inl, &mut self.cell_buf, &self.cell_unesc, &mut emit);
}
}
