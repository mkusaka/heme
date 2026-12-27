//! `apps/bbat/lex/web.blood`.
use crate::*;

/// Which keyword table the shared JS core uses: `Ts` adds the TypeScript-only declarations,
/// modifiers and primitive type names on top of the JavaScript set.
#[derive(Clone, Copy, Debug)]
pub enum JsDialect {
Ts,
Js,
}

/// HTML and XML differ in only a few places here (CDATA is a bogus comment in HTML).
#[derive(Clone, Copy, Debug)]
pub enum MarkupDialect {
Html,
Xml,
}

/// The template-literal delimiter.
pub const WEB_TICK: u8 = b'`';

/// The escape lead byte inside JS/TS strings and template literals.
pub const WEB_BSLASH: u8 = b'\\';

/// The interpolation lead byte inside template literals.
pub const WEB_DOLLAR: u8 = b'$';

/// Deepest template interpolation whose brace depth is saved across a line boundary.
pub const WEB_NEST_MAX: u64 = 4;

/// Maximum failed regex-probe lookahead bytes shared across a JS/TS line.
pub(crate) const WEB_REGEX_PROBE_CAP: u64 = 1024;

/// Sticky overflow sentinel for active template interpolation brace depth (`std.u16.MAX`).
/// Once saturated, closing braces do not decrement the counter so an interpolation cannot
/// unwind early.
pub(crate) const WEB_BRACE_OVERFLOW: u16 = 0xFFFF;

/// Sticky byte marker in `LexState.extra` for packed brace depths `>= 255`; unpacking it
/// restores `WEB_BRACE_OVERFLOW`.
pub(crate) const WEB_NEST_OVERFLOW: u32 = 255;

/// End of the run of horizontal whitespace and carriage returns starting at `at`.
#[inline]
pub(crate) fn web_space_end(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n && (line[i as usize] == b' ' || line[i as usize] == b'\t' || line[i as usize] == b'\r') {
i += 1;
}
i
}

/// Scan the tail of a comment that ends at the two-byte close sequence led by an asterisk
/// (JS, TS and CSS block comments). Resume the enclosing interpolation or declaration block.
pub(crate) fn web_comment_star(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n {
let hit: u64 = rt::bytes::find_byte(line, i, n, b'*');
if hit >= n {
emit_span(spans, n, TokenKind::Comment, emit);
return n;
}
if hit + 1 < n && line[(hit + 1) as usize] == b'/' {
emit_span(spans, hit + 2, TokenKind::Comment, emit);
state.mode = state.resume;
state.resume = LexMode::Normal;
return hit + 2;
}
i = hit + 1;
}
emit_span(spans, n, TokenKind::Comment, emit);
n
}

/// Save `depth` in the four-slot byte stack carried by `extra` (one byte per template level).
/// Depths of `WEB_NEST_OVERFLOW` (255) or more pack as `WEB_NEST_OVERFLOW` so unpacking restores
/// the sticky `WEB_BRACE_OVERFLOW` sentinel instead of clamping to 255.
#[inline]
pub(crate) fn web_nest_pack(extra: u32, slot: u64, depth: u16) -> u32 {
let sh: u32 = slot as u32 * 8;
let d32: u32 = depth as u32;
let d: u32 = if d32 >= WEB_NEST_OVERFLOW {
WEB_NEST_OVERFLOW
} else {
d32
};
(extra & !(255u32 << sh)) | (d << sh)
}

/// Read back the brace depth saved for template level `slot`, restoring `WEB_BRACE_OVERFLOW`
/// when that slot saturated.
#[inline]
pub(crate) fn web_nest_unpack(extra: u32, slot: u64) -> u16 {
let sh: u32 = slot as u32 * 8;
let raw: u32 = (extra >> sh) & 255;
if raw == WEB_NEST_OVERFLOW {
WEB_BRACE_OVERFLOW
} else {
raw as u16
}
}

/// End of a CSS identifier: identifier bytes plus the hyphen of vendor prefixes and custom properties.
#[inline(always)]
pub(crate) fn webcss_ident_end(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n && (is_ident_cont(line[i as usize]) || line[i as usize] == b'-') {
i = i.wrapping_add(1);
}
i
}

/// Whether a hex run of this length spells a CSS color (3, 4, 6 or 8 digits).
#[inline]
pub(crate) fn webcss_color_len(d: u64) -> bool {
d == 3 || d == 4 || d == 6 || d == 8
}

/// End of a CSS number: the shared numeric scan plus a trailing percent sign. Units are already
/// swallowed by the identifier-continuation tail of `scan_number`.
#[inline]
pub(crate) fn webcss_number_end(line: &[u8], at: u64) -> u64 {
let end: u64 = scan_number(line, at);
if end < line.len() as u64 && line[end as usize] == b'%' {
end + 1
} else {
end
}
}

/// Lex a hash run: a color constant inside a declaration block, otherwise an id selector.
pub(crate) fn webcss_hash(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at + 1;
while i < n && is_hex(line[i as usize]) {
i += 1;
}
let bounded: bool = i >= n || (!is_ident_cont(line[i as usize]) && line[i as usize] != b'-');
if state.mode == LexMode::CssBlock && bounded && webcss_color_len(i - at - 1) {
emit_span(spans, i, TokenKind::Constant, emit);
return i;
}
let end: u64 = webcss_ident_end(line, at + 1);
emit_span(spans, end, TokenKind::Tag, emit);
end
}

/// Lex one line of a CSS rule outside a comment. Normal is selector context, CssBlock a declaration
/// block (brace depth in `depth`, value context in `css_value`).
pub(crate) fn webcss_line(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
let mut paren: u32 = 0;
while i < n {
let c: u8 = line[i as usize];
if c == b'/' && i.wrapping_add(1) < n && line[i.wrapping_add(1) as usize] == b'*' {
emit_span(spans, i, TokenKind::Plain, emit);
state.resume = state.mode;
state.mode = LexMode::BlockComment;
return web_comment_star(line, i.wrapping_add(2), state, spans, emit);
}
if c == b' ' || c == b'\t' || c == b'\r' {
let ws: u64 = web_space_end(line, i);
emit_span(spans, ws, TokenKind::Plain, emit);
i = ws;
continue;
}
if c == b'{' {
emit_span(spans, i.wrapping_add(1), TokenKind::Punctuation, emit);
if state.depth < u16::MAX {
state.depth = state.depth.wrapping_add(1);
}
state.mode = LexMode::CssBlock;
state.css_value = false;
i = i.wrapping_add(1);
continue;
}
if c == b'}' {
emit_span(spans, i.wrapping_add(1), TokenKind::Punctuation, emit);
if state.depth > 0 {
state.depth = state.depth.wrapping_sub(1);
}
if state.depth == 0 {
state.mode = LexMode::Normal;
}
state.css_value = false;
i = i.wrapping_add(1);
continue;
}
if c == b';' {
emit_span(spans, i.wrapping_add(1), TokenKind::Punctuation, emit);
state.css_value = false;
i = i.wrapping_add(1);
continue;
}
if c == b'"' || c == b'\'' {
emit_span(spans, i.wrapping_add(1), TokenKind::StringLit, emit);
i = lex_quoted_string(line, i, c, spans, emit);
continue;
}
if c == b'!' {
if slice_starts_b(line, i, b"!important") {
emit_span(spans, i.wrapping_add(10), TokenKind::Keyword, emit);
i = i.wrapping_add(10);
} else {
emit_span(spans, i.wrapping_add(1), TokenKind::Operator, emit);
i = i.wrapping_add(1);
}
continue;
}
if c == b'@' && i.wrapping_add(1) < n && is_ident_start(line[i.wrapping_add(1) as usize]) {
let end: u64 = webcss_ident_end(line, i.wrapping_add(1));
emit_span(spans, end, TokenKind::Attribute, emit);
i = end;
continue;
}
if c == b'-' && i.wrapping_add(1) < n && line[i.wrapping_add(1) as usize] == b'-' {
let end: u64 = webcss_ident_end(line, i);
emit_span(spans, end, TokenKind::Variable, emit);
i = end;
continue;
}
if c == b'#' {
i = webcss_hash(line, i, state, spans, emit);
continue;
}
if c == b'.' && i.wrapping_add(1) < n && is_digit(line[i.wrapping_add(1) as usize]) {
let end: u64 = webcss_number_end(line, i);
emit_span(spans, end, TokenKind::Number, emit);
i = end;
continue;
}
if c == b'.' && i.wrapping_add(1) < n && is_ident_start(line[i.wrapping_add(1) as usize]) && paren == 0 {
let end: u64 = webcss_ident_end(line, i.wrapping_add(1));
emit_span(spans, end, TokenKind::Function, emit);
i = end;
continue;
}
if c == b':' {
if state.mode == LexMode::Normal {
let mut colon_end: u64 = i.wrapping_add(1);
if colon_end < n && line[colon_end as usize] == b':' {
colon_end = colon_end.wrapping_add(1);
}
let name_end: u64 = if colon_end < n && is_ident_start(line[colon_end as usize]) {
webcss_ident_end(line, colon_end)
} else {
colon_end
};
let kind: TokenKind = if slice_eq_b(line, colon_end, name_end, b"root") {
TokenKind::Variable
} else {
TokenKind::Attribute
};
emit_span(spans, name_end, kind, emit);
i = name_end;
} else {
emit_span(spans, i.wrapping_add(1), TokenKind::Punctuation, emit);
state.css_value = true;
i = i.wrapping_add(1);
}
continue;
}
if is_digit(c) {
let end: u64 = webcss_number_end(line, i);
emit_span(spans, end, TokenKind::Number, emit);
i = end;
continue;
}
if is_ident_start(c) {
let end: u64 = webcss_ident_end(line, i);
let after: u64 = scan_hspace(line, end);
let kind: TokenKind = if after < n && line[after as usize] == b'(' {
TokenKind::Function
} else if paren > 0 || state.mode == LexMode::CssBlock {
if after < n && line[after as usize] == b':' {
TokenKind::Property
} else if state.css_value {
TokenKind::Constant
} else {
TokenKind::Tag
}
} else {
TokenKind::Tag
};
emit_span(spans, end, kind, emit);
i = end;
continue;
}
if c == b'(' {
paren = paren.wrapping_add(1);
emit_span(spans, i.wrapping_add(1), TokenKind::Punctuation, emit);
i = i.wrapping_add(1);
continue;
}
if c == b')' {
if paren > 0 {
paren = paren.wrapping_sub(1);
}
emit_span(spans, i.wrapping_add(1), TokenKind::Punctuation, emit);
i = i.wrapping_add(1);
continue;
}
emit_span(spans, i.wrapping_add(1), TokenKind::Punctuation, emit);
i = i.wrapping_add(1);
}
n
}

/// Driver for CSS lines.
pub fn webcss_core(line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) {
let n: u64 = line.len() as u64;
let mut i: u64 = 0;
while i < n {
if state.mode == LexMode::BlockComment {
i = web_comment_star(line, i, state, spans, emit);
} else {
i = webcss_line(line, i, state, spans, emit);
}
}
emit_span(spans, n, TokenKind::Plain, emit);
}
