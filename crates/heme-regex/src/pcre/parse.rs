//! `pkg/regex/pcre/parse.blood`.
use crate::*;

/// Whether `text[at..]` has PCRE2 `{m}`, `{m,}`, `{m,n}`, or `{,n}` quantifier syntax.
pub(crate) fn pcre_is_brace_quant_syntax(text: &str, at: u64) -> bool {
let mut k: u64 = at + 1;
let d0: u64 = k;
while k < text.len() as u64 && text.as_bytes()[k as usize] >= b'0' && text.as_bytes()[k as usize] <= b'9' {
k += 1;
}
let has_min: bool = k > d0;
let mut has_comma: bool = false;
let mut has_max: bool = false;
if k < text.len() as u64 && text.as_bytes()[k as usize] == b',' {
has_comma = true;
k += 1;
let m0: u64 = k;
while k < text.len() as u64 && text.as_bytes()[k as usize] >= b'0' && text.as_bytes()[k as usize] <= b'9' {
k += 1;
}
has_max = k > m0;
}
k < text.len() as u64 && text.as_bytes()[k as usize] == b'}' && (has_min || (has_comma && has_max))
}

/// Parse a PCRE2 `{m}`, `{m,}`, `{m,n}`, or `{,n}` quantifier already checked by `pcre_is_brace_quant_syntax`.
pub(crate) fn pcre_parse_bounds(p: &mut Parser, min: &mut u64, max: &mut u64) -> Result<(), Refused> {
let from: u64 = p.at;
p.at += 1;
let low: u64 = p.at;
let m: u64 = pat_decimal(p)?;
let has_min: bool = p.at > low;
if has_min && m > PCRE_MAX_REPEAT {
return Err(Refused { from, to: p.at + 1, why: Str::lit("number too big in {} quantifier") });
}
if pat_peek(p) == b'}' {
*min = m;
*max = m;
p.at += 1;
Ok(())
} else {
p.at += 1;
*min = if has_min {
m
} else {
0
};
*max = u64::MAX;
if pat_peek(p) != b'}' {
*max = pat_decimal(p)?;
if *max > PCRE_MAX_REPEAT {
return Err(Refused { from, to: p.at + 1, why: Str::lit("number too big in {} quantifier") });
}
}
p.at += 1;
if *max < *min {
return Err(Refused { from, to: p.at, why: Str::lit("a repetition bound ends before it starts") });
};
Ok(())
}
}

/// Skip `(?x)` whitespace/comments and empty `\Q\E` / stray `\E` markers before a quantifier.
pub(crate) fn pcre_skip_ws_and_empty_quotes(p: &mut Parser) {
loop {
pat_skip_ws(p);
if p.at + 1 < p.text.len() as u64 && p.text.as_bytes()[p.at as usize] == b'\\' {
let nb: u8 = p.text.as_bytes()[(p.at + 1) as usize];
if nb == b'E' {
p.at += 2;
continue;
}
if nb == b'Q' && p.at + 3 < p.text.len() as u64 && p.text.as_bytes()[(p.at + 2) as usize] == b'\\' && p.text.as_bytes()[(p.at + 3) as usize] == b'E' {
p.at += 4;
continue;
}
if nb == b'Q' && p.at + 2 == p.text.len() as u64 {
p.at += 2;
continue;
}
}
break;
}
}

/// Reserve or reuse a 1-based capture slot in PCRE mode (handling `(?|...)` branch resets).
pub(crate) fn pcre_alloc_capture(p: &mut Parser, ast: &mut PcreAst, open: u64, name: Str) -> Result<u32, Refused> {
if p.captures >= pat_max_captures(p.budget) {
return Err(Refused { from: open, to: open + 1, why: Str::lit("too many capture groups") });
}
let slot0: u64 = p.captures;
p.captures += 1;
let idx: u32 = p.captures as u32;
if !name.is_empty() {
match ast.cap_alias_map.get_cloned(&name) {
Some(prev_idx) => {
if prev_idx != idx {
return Err(Refused { from: open, to: p.at, why: Str::lit("duplicate capture group name") });
}
},
None => {
ast.cap_alias_map.insert(name.clone(), idx);
ast.cap_aliases.push(PcreCapAlias { name: name.clone(), idx });
},
}
}
if slot0 < p.capture_names.len() as u64 {
if !name.is_empty() && p.capture_names[slot0 as usize].is_empty() {
p.capture_names[slot0 as usize] = name;
}
} else {
p.capture_names.push(name);
}
if slot0 >= ast.group_bodies.len() as u64 {
ast.group_bodies.push(None);
}
Ok(idx)
}

/// Deferred backreference check resolved after all capture groups are parsed.
#[derive(Clone, Debug)]
pub(crate) struct PcreRefCheck {
pub(crate) node: u64,
pub(crate) idx: u32,
pub(crate) name: Str,
pub(crate) from: u64,
pub(crate) to: u64,
}

/// The shared Part arena plus PCRE-only reference, capture and lookbehind metadata.
/// The parser transfers its arena here before resolving references and lowering.
#[derive(Clone, Debug)]
pub(crate) struct PcreAst {
pub(crate) nodes: Vec<Part>,
pub(crate) refs: Vec<PcreRefCheck>,
pub(crate) cap_aliases: Vec<PcreCapAlias>,
pub(crate) cap_alias_map: Map<Str, u32>,
pub(crate) group_bodies: Vec<Option<u64>>,
pub(crate) look_top_alts: Vec<u64>,
pub(crate) look_top_alt_set: rt::Set<u64>,
/// `\X` nodes parsed inside a `(?-u)` scope, which read raw bytes rather than UTF-8
/// clusters; a later `(?u)` in the same pattern must not turn them back.
pub(crate) raw_graphemes: Vec<u64>,
pub(crate) raw_grapheme_set: rt::Set<u64>,
pub(crate) has_icase_u_backref: bool,
pub(crate) has_reset_start: bool,
pub(crate) has_start_search: bool,
}

pub(crate) fn pcre_ast_new() -> PcreAst {
PcreAst { nodes: Vec::new(), refs: Vec::new(), cap_aliases: Vec::new(), cap_alias_map: rt::Map::new(), group_bodies: Vec::new(), look_top_alts: Vec::new(), look_top_alt_set: rt::Set::new(), raw_graphemes: Vec::new(), raw_grapheme_set: rt::Set::new(), has_icase_u_backref: false, has_reset_start: false, has_start_search: false }
}

pub(crate) fn pcre_is_look_top_alt(ast: &PcreAst, node_id: u64) -> bool {
if ast.look_top_alt_set.len() > 0 {
return ast.look_top_alt_set.contains(&node_id);
}
for i in 0..ast.look_top_alts.len() as u64 {
if ast.look_top_alts[i as usize] == node_id {
return true;
}
}
false
}

/// Whether the `\X` at `node_id` was parsed inside a `(?-u)` scope, so it steps one raw byte
/// (except a CR LF pair) instead of one UAX #29 cluster.
pub(crate) fn pcre_is_raw_grapheme(ast: &PcreAst, node_id: u64) -> bool {
if ast.raw_grapheme_set.len() > 0 {
return ast.raw_grapheme_set.contains(&node_id);
}
for i in 0..ast.raw_graphemes.len() as u64 {
if ast.raw_graphemes[i as usize] == node_id {
return true;
}
}
false
}

/// Branch resets can assign more than one body to a slot. Width analysis must see every arm.
pub(crate) fn pcre_record_body(p: &mut Parser, ast: &mut PcreAst, slot: u64, body: u64) -> Result<(), Refused> {
if let Some(prev) = ast.group_bodies[slot as usize] {
let mut kids: Vec<u64> = vec![prev];
kids.push(body);
ast.group_bodies[slot as usize] = Some({ let node = Part::Choice(kids); let at = p.at; pat_checked_part(p, node, at) }?);
Ok(())
} else {
ast.group_bodies[slot as usize] = Some(body);
Ok(())
}
}

/// Only the last quoted scalar can take a trailing quantifier.
pub(crate) fn pcre_quote(p: &mut Parser, u: &Unicode, frame: &mut Frame) -> Result<(), Refused> {
let qb = p.text.as_bytes()[(p.at + 1) as usize];
p.at = p.at + 2;
if qb == b'E' {
return Ok(());
}
let mut last: Option<u64> = None;
while p.at < p.text.len() as u64 {
if p.text.as_bytes()[p.at as usize] == b'\\' && p.at + 1 < p.text.len() as u64 && p.text.as_bytes()[(p.at + 1) as usize] == b'E' {
p.at = p.at + 2;
break;
}
if let Some(prev) = last {
pat_push_item(frame, prev);
}
let from = p.at;
let c = rt::text::scalar_at(&p.text, from) as u64;
p.at = p.at + rt::text::scalar_len(p.text.as_bytes()[from as usize]);
let s = pat_folded(p, &pat_one(c), u)?;
last = Some(pat_symbol(p, s, from)?);
}
if let Some(id) = last {
let part = pat_quantified(p, id, 0, &mut frame.repeat_depth)?;
pat_push_item(frame, part);
};
Ok(())
}

pub(crate) fn pcre_in_lookaround(stack: &Vec<Frame>, cur_kind: FrameKind) -> bool {
if matches!(cur_kind, FrameKind::Look(..)) {
return true;
}
for i in 0..stack.len() as u64 {
if matches!(stack[i as usize].kind, FrameKind::Look(..)) {
return true;
}
}
false
}

/// Refuse one more group open when it would nest past `PCRE_MAX_DEPTH` (249 opens succeed, 250 refused).
pub(crate) fn pcre_check_nest(stack_len: u64, open: u64) -> Result<(), Refused> {
if stack_len + 1 >= PCRE_MAX_DEPTH {
return Err(Refused { from: open, to: open + 1, why: Str::lit("parentheses are too deeply nested") });
};
Ok(())
}

/// Emit a `Backref` node for group `idx` (a named group when `name` is non-empty) and register the
/// reference check that resolves the name and rejects a number past the pattern's capture count.
pub(crate) fn pcre_push_ref(p: &mut Parser, ast: &mut PcreAst, idx: u32, name: Str, from: u64) -> Result<u64, Refused> {
let fl = p.flags;
let to = p.at;
if fl.icase && fl.unicode {
ast.has_icase_u_backref = true;
}
let nid: u64 = pat_checked_part(p, Part::Backref { idx, icase: fl.icase, unicode: fl.unicode }, from)?;
ast.refs.push(PcreRefCheck { node: nid, idx, name, from, to });
Ok(nid)
}

/// The one-symbol part an octal escape names: the raw byte `0x80..=0xFF` in `(?-u)` byte mode
/// (its `PAT_RAW_BASE` virtual code), else the scalar it spells. A value past `0xFF` under
/// `(?-u)` is refused exactly as `\1`..`\9` refuse one, so `\400` cannot become U+0100 there.
pub(crate) fn pcre_octal_part(p: &mut Parser, u: &Unicode, v: u64, from: u64) -> Result<u64, Refused> {
if !p.flags.unicode && v > 0xFF {
return Err(Refused { from, to: p.at, why: Str::lit("octal escape value is greater than 0xFF") });
}
let c: u64 = if pat_runtime_bytes(p) && v >= 128 {
PAT_RAW_BASE + (v - 128)
} else {
v
};
let s: Set = pat_folded(p, &pat_one(c), u)?;
let sid: u64 = pat_set(p, s)?;
pat_checked_part(p, Part::Sym(sid), from)
}

/// Parse `\A`, `\z`, `\Z`, `\N`, `\b`, `\B`, backreferences (`\1..\9`, `\10`..`\99`, `\g<..>`,
/// `\g{..}`, `\g'..'`, `\k<name>`), octal escapes (`\0dd`, `\ddd`), or delegate to `pat_escape`.
pub(crate) fn pcre_parse_backslash(p: &mut Parser, u: &Unicode, ast: &mut PcreAst, from: u64, in_look: bool) -> Result<u64, Refused> {
if p.at + 1 < p.text.len() as u64 {
let nb: u8 = p.text.as_bytes()[(p.at + 1) as usize];
if nb == b'A' {
p.at += 2;
return pat_checked_part(p, Part::AtStart, from);
}
if nb == b'z' {
p.at += 2;
return pat_checked_part(p, Part::AtEnd, from);
}
if nb == b'Z' {
p.at += 2;
return { let node = Part::EndTextOptNl(p.flags.crlf); pat_checked_part(p, node, from) };
}
if nb == b'G' {
p.at += 2;
ast.has_start_search = true;
return pat_checked_part(p, Part::StartSearch, from);
}
if nb == b'X' {
p.at += 2;
// `\X` reads raw bytes exactly where its own `(?-u)` scope holds, so record that
// mode on the node: the flags at lowering time belong to the end of the pattern.
let nid: u64 = pat_checked_part(p, Part::Grapheme, from)?;
if !p.flags.unicode {
ast.raw_graphemes.push(nid);
if ast.raw_grapheme_set.len() > 0 {
let _ = ast.raw_grapheme_set.insert(nid);
} else if ast.raw_graphemes.len() > 16 {
for g in 0..ast.raw_graphemes.len() as u64 {
let _ = { let x = ast.raw_graphemes[g as usize]; ast.raw_grapheme_set.insert(x) };
}
}
}
return Ok(nid);
}
if nb == b'R' {
p.at += 2;
let cr_id: u64 = pat_set(p, pat_one(13))?;
let lf_id: u64 = pat_set(p, pat_one(10))?;
let vs_id: u64 = { let s = pat_pcre_vspace(p.flags.unicode); pat_set(p, s) }?;
let cr_n: u64 = pat_checked_part(p, Part::Sym(cr_id), from)?;
let lf_n: u64 = pat_checked_part(p, Part::Sym(lf_id), from)?;
let mut seq_k: Vec<u64> = Vec::new();
seq_k.push(cr_n);
seq_k.push(lf_n);
let crlf_n: u64 = pat_checked_part(p, Part::Series(seq_k), from)?;
let vs_n: u64 = pat_checked_part(p, Part::Sym(vs_id), from)?;
let mut alt_k: Vec<u64> = Vec::new();
alt_k.push(crlf_n);
alt_k.push(vs_n);
let alt_n: u64 = pat_checked_part(p, Part::Choice(alt_k), from)?;
return pat_checked_part(p, Part::Atomic(alt_n), from);
}
if nb == b'N' {
if p.at + 2 < p.text.len() as u64 && p.text.as_bytes()[(p.at + 2) as usize] == b'{' && !pcre_is_brace_quant_syntax(&p.text, p.at + 2) {
return Err(Refused { from, to: p.at + 3, why: Str::lit("`\\N{...}` character escapes are not supported") });
}
p.at += 2;
// `\N` always excludes line breaks, ignoring `(?s)` and `dot_all`.
let breaks = if p.flags.crlf {
pat_union(&pat_one(b'\n' as u64), &pat_one(b'\r' as u64))
} else {
pat_one(b'\n' as u64)
};
let s = if pat_runtime_bytes(p) {
pat_byte_complement(&breaks)
} else {
pat_complement(&breaks)
};
return pat_symbol(p, s, from);
}
if nb == b'K' {
if in_look {
return Err(Refused { from, to: p.at + 2, why: Str::lit("\\K is not allowed in lookarounds") });
}
p.at += 2;
ast.has_reset_start = true;
return pat_checked_part(p, Part::ResetStart, from);
}
if nb == b'b' || nb == b'B' {
p.at += 2;
let ws: Set = pat_word(p, u)?;
let sid: u64 = pat_set(p, ws)?;
let kind: WordBoundKind = if nb == b'B' {
WordBoundKind::NotBoundary
} else {
WordBoundKind::Boundary
};
return pat_checked_part(p, Part::WordBound { set: sid, kind }, from);
}
if nb == b'0' {
// `\0`, `\0d`, `\0dd`: a NUL followed by at most two octal digits (`\0123` is `\012` + `3`).
let (next, v) = pcre_octal(&p.text, p.at + 1);
p.at = next;
return pcre_octal_part(p, u, v, from);
}
if nb >= b'1' && nb <= b'9' {
// PCRE2 reads every following digit as one decimal number. It is a backreference when it is
// `\1`..`\9`, when its first digit is `8`/`9`, or when that many groups are already open;
// otherwise the escape is octal and takes at most three digits (`\123456789` is `\123` + `456789`).
let mut k: u64 = p.at + 1;
let mut n: u64 = 0;
let mut over: bool = false;
while k < p.text.len() as u64 && p.text.as_bytes()[k as usize] >= b'0' && p.text.as_bytes()[k as usize] <= b'9' {
let d: u64 = (p.text.as_bytes()[k as usize] - b'0') as u64;
if n > 65535 || n * 10 + d > 65535 {
over = true;
} else {
n = n * 10 + d;
}
k += 1;
}
if n < 10 || nb >= b'8' || (!over && n <= p.captures) {
if over {
return Err(Refused { from, to: k, why: Str::lit("subpattern number is too big") });
}
p.at = k;
return pcre_push_ref(p, ast, n as u32, Str::new(), from);
}
let (next, v) = pcre_octal(&p.text, p.at + 1);
p.at = next;
return pcre_octal_part(p, u, v, from);
}
if nb == b'g' && p.at + 2 < p.text.len() as u64 {
// `\g` backreferences: `\g10`, `\g{10}`, `\g-1`, `\g{-1}`, `\g+1`, `\g{+1}`,
// `\g{name}`. `\g<...>` and `\g'...'` are PCRE2 subroutine calls, not backreferences,
// so refuse them explicitly rather than miscompiling them as backreferences.
let g0: u8 = p.text.as_bytes()[(p.at + 2) as usize];
if g0 == b'<' || g0 == b'\'' {
return Err(Refused { from, to: p.at + 3, why: Str::lit("subroutine calls (`\\g<...>` / `\\g'...'`) are not supported") });
}
if (g0 >= b'0' && g0 <= b'9') || g0 == b'+' || g0 == b'-' || g0 == b'{' {
p.at += 2;
let gb: u8 = p.text.as_bytes()[p.at as usize];
let mut delim: u8 = 0;
if gb == b'{' {
delim = gb;
p.at += 1;
}
let close: u8 = if delim == b'{' {
b'}'
} else {
0
};
let mut signed: bool = false;
let mut neg: bool = false;
let mut digits: bool = false;
if p.at < p.text.len() as u64 {
let sb: u8 = p.text.as_bytes()[p.at as usize];
if sb == b'+' || sb == b'-' {
signed = true;
neg = sb == b'-';
p.at += 1;
} else if sb >= b'0' && sb <= b'9' {
digits = true;
}
}
if digits || signed {
let num_at: u64 = p.at;
let mut num: u64 = 0;
let mut over: bool = false;
while p.at < p.text.len() as u64 && p.text.as_bytes()[p.at as usize] >= b'0' && p.text.as_bytes()[p.at as usize] <= b'9' {
let d: u64 = (p.text.as_bytes()[p.at as usize] - b'0') as u64;
if num > 65535 || num * 10 + d > 65535 {
over = true;
} else {
num = num * 10 + d;
}
p.at += 1;
}
if p.at == num_at {
return Err(Refused { from, to: p.at, why: Str::lit("a `\\g` backreference needs a group number or name") });
}
if over {
return Err(Refused { from, to: p.at, why: Str::lit("subpattern number is too big") });
}
if delim != 0 {
if pat_peek(p) != close {
return Err(Refused { from, to: p.at, why: Str::lit("a `\\g` backreference needs a closing delimiter") });
}
p.at += 1;
}
if num == 0 {
return Err(Refused { from, to: p.at, why: Str::lit("a `\\g` backreference needs a nonzero group number") });
}
let mut idx: u64 = num;
if signed {
if neg {
if num > p.captures {
return Err(Refused { from, to: p.at, why: Str::lit("backreference to non-existent capture group") });
}
idx = p.captures + 1 - num;
} else {
idx = p.captures + num;
}
}
if idx == 0 || idx > 65535 {
return Err(Refused { from, to: p.at, why: Str::lit("a `\\g` backreference needs a nonzero group number") });
}
return pcre_push_ref(p, ast, idx as u32, Str::new(), from);
}
if delim == 0 {
return Err(Refused { from, to: p.at, why: Str::lit("a `\\g` backreference needs a group number or name") });
}
let nstart: u64 = p.at;
while pat_peek(p) != close && pat_peek(p) != PAT_END {
p.at += 1;
}
if pat_peek(p) != close || p.at == nstart {
return Err(Refused { from, to: p.at, why: Str::lit("a `\\g` backreference needs a group number or name") });
}
let name: Str = Str::from(&p.text[nstart as usize..p.at as usize]);
p.at += 1;
return pcre_push_ref(p, ast, 0, name, from);
}
}
if nb == b'k' && p.at + 2 < p.text.len() as u64 {
let delim: u8 = p.text.as_bytes()[(p.at + 2) as usize];
if delim == b'<' || delim == b'\'' || delim == b'{' {
let close: u8 = if delim == b'<' {
b'>'
} else if delim == b'{' {
b'}'
} else {
b'\''
};
p.at += 3;
let nstart: u64 = p.at;
while pat_peek(p) != close && pat_peek(p) != PAT_END {
p.at += 1;
}
if pat_peek(p) != close || p.at == nstart {
return Err(Refused { from, to: p.at, why: Str::lit("named backreference needs `\\k<name>` or `\\k'name'`") });
}
let name: Str = Str::from(&p.text[nstart as usize..p.at as usize]);
p.at += 1;
return pcre_push_ref(p, ast, 0, name, from);
}
}
}
let item: ClassItem = pat_escape(p, u, true)?;
pat_symbol(p, item.set, from)
}

/// Resolve named backreferences and reject references to non-existent capture groups.
pub(crate) fn pcre_validate_refs(p: &Parser, ast: &mut PcreAst) -> Result<(), Refused> {
for i in 0..ast.refs.len() as u64 {
let from: u64 = ast.refs[i as usize].from;
let to: u64 = ast.refs[i as usize].to;
let node_id: u64 = ast.refs[i as usize].node;
let mut idx: u64 = ast.refs[i as usize].idx as u64;
if idx == 0 {
let found: u64 = match ast.cap_alias_map.get_cloned(&ast.refs[i as usize].name) {
Some(v) => v as u64,
None => 0,
};
if found == 0 {
return Err(Refused { from, to, why: Str::lit("backreference to unknown capture group name") });
}
idx = found;
match &ast.nodes[node_id as usize] {
Part::Backref { icase, unicode, .. } => {
ast.nodes[node_id as usize] = Part::Backref { idx: idx as u32, icase: *icase, unicode: *unicode };
},
_ => {},
}
} else if idx > p.captures {
return Err(Refused { from, to, why: Str::lit("backreference to non-existent capture group") });
}
}
Ok(())
}
