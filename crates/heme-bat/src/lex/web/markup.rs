//! `apps/bbat/lex/web/markup.blood`.
use crate::*;

/// End of a markup name: identifier bytes plus the hyphen, colon and dot that appear in web
/// component, namespace and JSX-dotted names.
#[inline]
pub(crate) fn webmk_name_end(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n && (is_ident_cont(line[i as usize]) || line[i as usize] == b'-' || line[i as usize] == b':' || line[i as usize] == b'.') {
i += 1;
}
i
}

/// End of a character or numeric reference (past the semicolon), or `at` when none starts there.
pub(crate) fn webmk_entity_end(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at + 1;
if i < n && line[i as usize] == b'#' {
i += 1;
if i < n && (line[i as usize] == b'x' || line[i as usize] == b'X') {
i += 1;
}
let start: u64 = i;
while i < n && is_hex(line[i as usize]) {
i += 1;
}
if i == start {
return at;
}
} else {
let start: u64 = i;
while i < n && (is_alpha(line[i as usize]) || is_digit(line[i as usize])) {
i += 1;
}
if i == start || i - start > 32 {
return at;
}
}
if i < n && line[i as usize] == b';' {
i + 1
} else {
at
}
}

/// Scroll a comment that ends at the three-byte close sequence led by a hyphen (markup comments).
pub(crate) fn webmk_comment(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n {
let hit: u64 = rt::bytes::find_byte(line, i, n, b'-');
if hit >= n {
emit_span(spans, n, TokenKind::Comment, emit);
return n;
}
if hit + 2 < n && line[(hit + 1) as usize] == b'-' && line[(hit + 2) as usize] == b'>' {
emit_span(spans, hit + 3, TokenKind::Comment, emit);
state.mode = LexMode::Normal;
return hit + 3;
}
i = hit + 1;
}
emit_span(spans, n, TokenKind::Comment, emit);
n
}

/// Scroll an HTML bogus comment (such as `<![CDATA[` outside foreign content, which this lexer
/// does not track) through its first `>`.
pub(crate) fn webmk_bogus_comment(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let hit: u64 = rt::bytes::find_byte(line, at, n, b'>');
if hit >= n {
emit_span(spans, n, TokenKind::Comment, emit);
return n;
}
emit_span(spans, hit + 1, TokenKind::Comment, emit);
state.mode = LexMode::Normal;
hit + 1
}

/// Scroll a CDATA section that ends at the three-byte close sequence led by a bracket.
pub(crate) fn webmk_cdata(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n {
let hit: u64 = rt::bytes::find_byte(line, i, n, b']');
if hit >= n {
emit_span(spans, n, TokenKind::Plain, emit);
return n;
}
if hit + 2 < n && line[(hit + 1) as usize] == b']' && line[(hit + 2) as usize] == b'>' {
emit_span(spans, hit, TokenKind::Plain, emit);
emit_span(spans, hit + 3, TokenKind::Punctuation, emit);
state.mode = LexMode::Normal;
return hit + 3;
}
i = hit + 1;
}
emit_span(spans, n, TokenKind::Plain, emit);
n
}

/// Emit the tag name at `at` (which must start with an identifier byte) and switch to tag mode.
pub(crate) fn webmk_tag_name(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
if at >= n {
state.mode = LexMode::MarkupTag;
return n;
}
if !is_ident_start(line[at as usize]) {
let end = utf8_scalar_end(line, at);
emit_span(spans, end, TokenKind::Punctuation, emit);
state.mode = LexMode::Normal;
return end;
}
let end: u64 = webmk_name_end(line, at);
emit_span(spans, end, TokenKind::Tag, emit);
state.mode = LexMode::MarkupTag;
end
}

/// Lex an attribute value body after the opening delimiter. Closing it returns to tag mode;
/// reaching the line end saves the delimiter byte in `delim` and resumes the value on the next line.
pub(crate) fn webmk_attr_value(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let q: u8 = state.delim;
let mut i: u64 = at;
while i < n {
let hit: u64 = rt::bytes::find_byte2(line, i, n, q, b'&');
if hit >= n {
emit_span(spans, n, TokenKind::StringLit, emit);
state.mode = LexMode::AttributeValue;
return n;
}
if line[hit as usize] == q {
emit_span(spans, hit + 1, TokenKind::StringLit, emit);
state.mode = LexMode::MarkupTag;
return hit + 1;
}
let end: u64 = webmk_entity_end(line, hit);
if end > hit {
emit_span(spans, hit, TokenKind::StringLit, emit);
emit_span(spans, end, TokenKind::Escape, emit);
i = end;
} else {
emit_span(spans, hit + 1, TokenKind::StringLit, emit);
i = hit + 1;
}
}
emit_span(spans, n, TokenKind::StringLit, emit);
state.mode = LexMode::AttributeValue;
n
}

/// Resume a quoted attribute value that began on an earlier line, then keep lexing the tag.
pub(crate) fn webmk_attr_tail(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let end: u64 = webmk_attr_value(line, at, state, spans, emit);
if end < n {
return webmk_tag(line, end, state, spans, emit);
}
n
}

/// Lex the remainder of a markup tag: attribute names, the equals sign, quoted values,
/// the self-closing slash and the closing angle bracket.
pub(crate) fn webmk_tag(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
let mut after_eq: bool = false;
while i < n {
let c: u8 = line[i as usize];
if c == b' ' || c == b'\t' || c == b'\r' {
let ws: u64 = web_space_end(line, i);
emit_span(spans, ws, TokenKind::Plain, emit);
i = ws;
continue;
}
if c == b'>' {
emit_span(spans, i + 1, TokenKind::Punctuation, emit);
state.mode = LexMode::Normal;
return i + 1;
}
if c == b'/' {
if i + 1 < n && line[(i + 1) as usize] == b'>' {
emit_span(spans, i + 2, TokenKind::Punctuation, emit);
state.mode = LexMode::Normal;
return i + 2;
}
emit_span(spans, i + 1, TokenKind::Punctuation, emit);
i += 1;
continue;
}
if c == b'=' {
emit_span(spans, i + 1, TokenKind::Operator, emit);
after_eq = true;
i += 1;
continue;
}
if c == b'"' || c == b'\'' {
emit_span(spans, i + 1, TokenKind::StringLit, emit);
state.delim = c;
i = webmk_attr_value(line, i + 1, state, spans, emit);
after_eq = false;
continue;
}
if after_eq && is_ident_start(c) {
let end: u64 = webmk_name_end(line, i);
emit_span(spans, end, TokenKind::StringLit, emit);
i = end;
after_eq = false;
continue;
}
if is_ident_start(c) {
let end: u64 = webmk_name_end(line, i);
emit_span(spans, end, TokenKind::Property, emit);
i = end;
after_eq = false;
continue;
}
emit_span(spans, i + 1, TokenKind::Punctuation, emit);
i += 1;
after_eq = false;
}
n
}

/// Lex the remainder of a doctype or processing instruction up to its closing bracket.
pub(crate) fn webmk_decl(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n {
let c: u8 = line[i as usize];
if c == b'>' {
emit_span(spans, i + 1, TokenKind::Attribute, emit);
state.mode = LexMode::Normal;
return i + 1;
}
if c == b'"' || c == b'\'' {
emit_span(spans, i + 1, TokenKind::StringLit, emit);
let (end, _) = scan_quoted(line, i, c, spans, emit, QuoteStyle::Literal);
i = end;
continue;
}
let mut j: u64 = i;
while j < n && line[j as usize] != b'>' && line[j as usize] != b'"' && line[j as usize] != b'\'' {
j += 1;
}
emit_span(spans, j, TokenKind::Attribute, emit);
i = j;
}
n
}

/// Lex markup text: entities, comments, CDATA, doctypes, processing instructions and tags.
pub(crate) fn webmk_text(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, dialect: MarkupDialect, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n {
let hit: u64 = rt::bytes::find_byte2(line, i, n, b'<', b'&');
if hit >= n {
emit_span(spans, n, TokenKind::Plain, emit);
return n;
}
if line[hit as usize] == b'&' {
emit_span(spans, hit, TokenKind::Plain, emit);
let end: u64 = webmk_entity_end(line, hit);
if end > hit {
emit_span(spans, end, TokenKind::Escape, emit);
i = end;
} else {
emit_span(spans, hit + 1, TokenKind::Plain, emit);
i = hit + 1;
}
continue;
}
emit_span(spans, hit, TokenKind::Plain, emit);
let rest: u64 = n - hit;
if rest >= 4 && slice_eq_str(line, hit, hit + 4, "<!--") {
emit_span(spans, hit + 4, TokenKind::Comment, emit);
state.mode = LexMode::MarkupComment;
return hit + 4;
}
if rest >= 9 && slice_eq_str(line, hit, hit + 9, "<![CDATA[") {
if matches!(dialect, MarkupDialect::Xml) {
emit_span(spans, hit + 9, TokenKind::Punctuation, emit);
state.mode = LexMode::Cdata;
} else {
emit_span(spans, hit + 9, TokenKind::Comment, emit);
state.mode = LexMode::BogusComment;
}
return hit + 9;
}
if rest >= 2 && line[(hit + 1) as usize] == b'!' {
emit_span(spans, hit + 2, TokenKind::Attribute, emit);
state.mode = LexMode::Declaration;
return hit + 2;
}
if rest >= 2 && line[(hit + 1) as usize] == b'?' {
emit_span(spans, hit + 2, TokenKind::Attribute, emit);
state.mode = LexMode::Declaration;
return hit + 2;
}
if rest >= 2 && line[(hit + 1) as usize] == b'/' {
emit_span(spans, hit + 2, TokenKind::Punctuation, emit);
return webmk_tag_name(line, hit + 2, state, spans, emit);
}
if rest >= 2 && is_ident_start(line[(hit + 1) as usize]) {
emit_span(spans, hit + 1, TokenKind::Punctuation, emit);
return webmk_tag_name(line, hit + 1, state, spans, emit);
}
emit_span(spans, hit + 1, TokenKind::Plain, emit);
i = hit + 1;
}
n
}

/// Driver for HTML and XML lines.
pub fn webmk_core(line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>, dialect: MarkupDialect, emit: bool) {
let n: u64 = line.len() as u64;
let mut i: u64 = 0;
while i < n {
let mode: LexMode = state.mode;
if mode == LexMode::MarkupComment {
i = webmk_comment(line, i, state, spans, emit);
} else if mode == LexMode::BogusComment {
i = webmk_bogus_comment(line, i, state, spans, emit);
} else if mode == LexMode::Cdata {
i = webmk_cdata(line, i, state, spans, emit);
} else if mode == LexMode::MarkupTag {
i = webmk_tag(line, i, state, spans, emit);
} else if mode == LexMode::Declaration {
i = webmk_decl(line, i, state, spans, emit);
} else if mode == LexMode::AttributeValue {
i = webmk_attr_tail(line, i, state, spans, emit);
} else {
i = webmk_text(line, i, state, spans, dialect, emit);
}
}
emit_span(spans, n, TokenKind::Plain, emit);
}
