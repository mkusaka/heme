//! `apps/bbat/lex/web/js.blood`.
use crate::*;

/// Length-switched keyword lookup for the JS/TS core: one bucket per identifier length, then
/// direct compares, so a keyword costs the same as a non-keyword.
pub(crate) fn webjs_keyword_kind(line: &[u8], from: u64, to: u64, dialect: JsDialect, position: &mut JsPosition) -> TokenKind {
if from >= line.len() as u64 {
return TokenKind::Plain;
}
let ts: bool = matches!(dialect, JsDialect::Ts);
let b0: u8 = line[from as usize];
let tag: u8 = match to.wrapping_sub(from) {
2 => if kw_has_b0(0x0000410900000000, b0) {
kw_tag_2(line, from, b"asqdoSifDinEisqofE")
} else {
0
},
3 => if kw_has_b0(0x0028282100043000, b0) {
kw_tag_3(line, from, b"MapTNaNVSetTanytforDletKnewktryCvarK")
} else {
0
},
4 => if kw_has_b0(0x0068203400000000, b0) {
kw_tag_4(line, from, b"caseEelseSenumqfromKnullVthisVtrueVtypeqvoidWwithD")
} else {
0
},
5 => if kw_has_b0(0x014C252700000001, b0) {
kw_tag_n(line, from, 5, b"ArrayTasyncKawaitkbreakCcatchDclassKconstKfalseVinferqkeyofqnevertsuperVthrowEwhileDyieldE")
} else {
0
},
6 => if kw_has_b0(0x000EF11A00020000, b0) {
kw_tag_n(line, from, 6, b"RecordTbiginttdeletekexportKimportKmoduleqnumbertobjecttpublicqreturnEstaticKstringtswitchDsymbolttypeofk")
} else {
0
},
7 => if kw_has_b0(0x0010803A00008000, b0) {
kw_tag_n(line, from, 7, b"PromiseTbooleantdeclareqdefaultKextendsKfinallyCprivatequnknownt")
} else {
0
},
8 => if kw_has_b0(0x0002402500000100, b0) {
kw_tag_n(line, from, 8, b"InfinityVabstractqcontinueCfunctionKoverrideqreadonlyq")
} else {
0
},
9 => kw_tag_n(line, from, 9, b"interfaceqnamespaceqprotectedqsatisfiesqundefinedV"),
10 => kw_tag_n(line, from, 10, b"implementsqinstanceofk"),
_ => 0,
};
match tag {
b'K' => TokenKind::Keyword,
b'k' => {
*position = JsPosition::ExpectValue;
TokenKind::Keyword
},
b'C' => TokenKind::Control,
b'E' => {
*position = JsPosition::ExpectValue;
TokenKind::Control
},
b'D' => {
*position = JsPosition::Condition;
TokenKind::Control
},
b'S' => {
*position = JsPosition::Statement;
TokenKind::Control
},
b'T' => TokenKind::TypeName,
b'V' => TokenKind::Constant,
b'W' => {
*position = JsPosition::ExpectValue;
if ts {
TokenKind::TypeName
} else {
TokenKind::Keyword
}
},
b'q' => if ts {
TokenKind::Keyword
} else {
TokenKind::Plain
},
b't' => if ts {
TokenKind::TypeName
} else {
TokenKind::Plain
},
_ => TokenKind::Plain,
}
}

/// Classify one JS/TS identifier: property after a dot, then keyword, then the shared fallback
/// (call target, SCREAMING constant, leading-uppercase type, else plain).
#[inline(always)]
pub(crate) fn webjs_ident_kind(line: &[u8], from: u64, to: u64, dialect: JsDialect, position: &mut JsPosition) -> TokenKind {
let after_dot = *position == JsPosition::Property;
*position = JsPosition::AfterValue;
if after_dot {
let after: u64 = scan_hspace(line, to);
if after < line.len() as u64 && line[after as usize] == b'(' {
return TokenKind::Function;
}
return TokenKind::Property;
}
let slen: u64 = to.wrapping_sub(from);
if slen >= 2 && slen <= 10 {
let kw: TokenKind = webjs_keyword_kind(line, from, to, dialect, position);
if !matches!(kw, TokenKind::Plain) {
return kw;
}
}
classify_ident_fallback(line, from, to)
}

/// End of the JS/TS operator starting at `at` (always at least one byte).
pub(crate) fn webjs_operator_end(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let c: u8 = line[at as usize];
if at + 1 >= n {
return at + 1;
}
let d: u8 = line[(at + 1) as usize];
if c == b'=' && d == b'>' {
return at + 2;
}
let arith: bool = c == b'=' || c == b'+' || c == b'-' || c == b'*' || c == b'/' || c == b'%';
let bits: bool = c == b'!' || c == b'<' || c == b'>' || c == b'&' || c == b'|' || c == b'^';
if (arith || bits) && d == b'=' {
if at + 2 < n && line[(at + 2) as usize] == b'=' {
return at + 3;
}
return at + 2;
}
if (c == b'&' && d == b'&') || (c == b'|' && d == b'|') || (c == b'?' && d == b'?') {
return at + 2;
}
if c == b'?' && d == b'.' {
return at + 2;
}
if c == b'*' && d == b'*' {
return at + 2;
}
if (c == b'<' && d == b'<') || (c == b'>' && d == b'>') {
if at + 2 < n && line[(at + 2) as usize] == b'=' {
return at + 3;
}
return at + 2;
}
at + 1
}

/// Closing tags can follow text. Openers need a value position, and a TS
/// generic parameter list must leave the following code in the JS scanner.
pub(crate) fn webjs_jsx_at(line: &[u8], i: u64, position: JsPosition, dialect: JsDialect) -> bool {
let n = line.len() as u64;
if i + 1 >= n {
return false;
}
let a = line[(i + 1) as usize];
if a == b'/' {
return i + 2 < n && (line[(i + 2) as usize] == b'>' || is_ident_start(line[(i + 2) as usize]));
}
let line_start = scan_hspace(line, 0) == i;
if !line_start && !matches!(position, JsPosition::ExpectValue | JsPosition::Statement | JsPosition::AfterTag) {
return false;
}
if a == b'>' {
return true;
}
if !is_ident_start(a) {
return false;
}
if matches!(dialect, JsDialect::Js) {
return true;
}
let end = scan_ident(line, i + 1);
let next = scan_hspace(line, end);
if next >= n {
return true;
}
if line[next as usize] == b',' || slice_eq_b(line, next, scan_ident(line, next), b"extends") {
return false;
}
if line[next as usize] == b'>' && a >= b'A' && a <= b'Z' {
let after = scan_hspace(line, next + 1);
if after < n && line[after as usize] == b'(' {
return false;
}
}
true
}

/// Lex a braced expression island inside a JSX tag without touching the multi-line state: a
/// template literal written in the island, and a `${...}` island written in that template, nest
/// alternately, so a brace inside a template never closes the attribute (`<div x={`a}b`}>` stays
/// one island) and a literal that runs past the line ends the island at `line.len()`.
///
/// The nesting lives on an explicit heap stack, never on the OS stack: each open template saves
/// the brace depth of the expression island it suspended, and the closing backtick restores it.
/// Only that backtick pops a frame, so a `}` closing an island inside a template hands the scanner
/// back to the template (`<div style={{ a: `${w}px`, b: `${t}px` }} />` restores depth two, then
/// one) instead of spending a frame of its own. One flat loop over those frames keeps the cost
/// linear in the line's bytes at any depth, so 200,000 nested `${` islands lex in one pass on any
/// stack size.
pub(crate) fn webjs_jsx_expr(line: &[u8], at: u64, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at + 1;
let mut level: u64 = 1;
let mut in_template: bool = false;
// One entry per template literal open around `i`: the brace depth of the expression island
// that literal suspended. The last entry is the innermost one.
let mut saved: Vec<u64> = Vec::new();
while i < n {
if in_template {
let hit: u64 = rt::bytes::find_byte3(line, i, n, WEB_TICK, WEB_BSLASH, WEB_DOLLAR);
if hit >= n {
emit_span(spans, n, TokenKind::StringLit, emit);
return n;
}
let b: u8 = line[hit as usize];
if b == WEB_TICK {
emit_span(spans, hit + 1, TokenKind::StringLit, emit);
i = hit + 1;
in_template = false;
level = match saved.pop().ok_or(NotFound {}) { Ok(v) => v, Err(_) => return i };
continue;
}
if b == WEB_BSLASH {
emit_span(spans, hit, TokenKind::StringLit, emit);
let esc_end: u64 = if hit + 1 < n {
hit + 2
} else {
n
};
emit_span(spans, esc_end, TokenKind::Escape, emit);
i = esc_end;
continue;
}
if hit + 1 < n && line[(hit + 1) as usize] == b'{' {
emit_span(spans, hit, TokenKind::StringLit, emit);
emit_span(spans, hit + 2, TokenKind::Punctuation, emit);
i = hit + 2;
level = 1;
in_template = false;
continue;
}
emit_span(spans, hit + 1, TokenKind::StringLit, emit);
i = hit + 1;
continue;
}
// Not in a template: lex the expression island itself.
let c: u8 = line[i as usize];
if c == b' ' || c == b'\t' || c == b'\r' {
let ws: u64 = web_space_end(line, i);
emit_span(spans, ws, TokenKind::Plain, emit);
i = ws;
continue;
}
if c == b'{' {
level += 1;
emit_span(spans, i + 1, TokenKind::Punctuation, emit);
i += 1;
continue;
}
if c == b'}' {
level -= 1;
emit_span(spans, i + 1, TokenKind::Punctuation, emit);
i += 1;
// An island that closes inside a template hands the scanner back to that template: only
// the template's own closing backtick pops the frame it saved.
if level == 0 {
if saved.is_empty() {
return i;
}
in_template = true;
}
continue;
}
if c == b'"' || c == b'\'' {
emit_span(spans, i + 1, TokenKind::StringLit, emit);
i = lex_quoted_string(line, i, c, spans, emit);
continue;
}
if c == WEB_TICK {
emit_span(spans, i + 1, TokenKind::StringLit, emit);
saved.push(level);
i += 1;
in_template = true;
continue;
}
if is_ident_start(c) {
let end: u64 = scan_ident(line, i);
emit_span(spans, end, TokenKind::Property, emit);
i = end;
continue;
}
if is_digit(c) {
let end: u64 = scan_number(line, i);
emit_span(spans, end, TokenKind::Number, emit);
i = end;
continue;
}
emit_span(spans, i + 1, TokenKind::Punctuation, emit);
i += 1;
}
n
}

/// Speculatively scan a regex literal starting at the opening `/` at `at`. A regex cannot cross
/// a line, and only an unescaped slash outside a class ends it. Only failed probes deduct scanned
/// bytes from `fail_budget`, and each probe stops when `fail_budget` reaches zero.
pub(crate) fn webjs_regex_end_budgeted(line: &[u8], at: u64, fail_budget: &mut u64) -> Option<u64> {
let n = line.len() as u64;
if *fail_budget == 0 || at >= n || n - at <= 1 {
return None;
}
let from = at + 1;
let limit = if *fail_budget < n - from {
from + *fail_budget
} else {
n
};
let mut i = from;
let mut in_class = false;
while i < limit {
let b = line[i as usize];
i += 1;
if b == WEB_BSLASH {
if i >= limit {
break;
}
i += 1;
} else if b == b'[' {
in_class = true;
} else if b == b']' {
in_class = false;
} else if b == b'/' && !in_class {
while i < n && is_alpha(line[i as usize]) {
i += 1;
}
return Some(i);
}
}
let spent = i - from;
*fail_budget = if spent >= *fail_budget {
0
} else {
*fail_budget - spent
};
None
}

/// Lex one line of ordinary JS/TS code, and of a template interpolation. Returns the
/// offset at which the active mode changed, so the driver can switch scanners.
pub(crate) fn webjs_code(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, dialect: JsDialect, position: &mut JsPosition, regex_budget: &mut u64, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n {
let c: u8 = line[i as usize];
if c == b' ' || c == b'\t' || c == b'\r' {
let ws: u64 = web_space_end(line, i);
emit_span(spans, ws, TokenKind::Plain, emit);
i = ws;
continue;
}
if c == b'/' && i + 1 < n {
let d: u8 = line[(i + 1) as usize];
if d == b'/' {
emit_span(spans, n, TokenKind::Comment, emit);
return n;
}
if d == b'*' {
emit_span(spans, i, TokenKind::Plain, emit);
state.resume = state.mode;
state.mode = LexMode::BlockComment;
return web_comment_star(line, i + 2, state, spans, emit);
}
if (*position == JsPosition::ExpectValue || *position == JsPosition::Statement) && (i == 0 || line[(i - 1) as usize] != b'<') {
if let Some(end) = webjs_regex_end_budgeted(line, i, regex_budget) {
emit_span(spans, end, TokenKind::StringLit, emit);
*position = JsPosition::AfterValue;
i = end;
continue;
}
}
}
if c == WEB_TICK {
if state.mode == LexMode::Interpolation {
if state.template_nesting < WEB_NEST_MAX {
state.extra = web_nest_pack(state.extra, state.template_nesting, state.depth);
state.template_nesting += 1;
} else {
// Past `WEB_NEST_MAX`, scan the nested template literal flat on this line
// instead of dropping the enclosing interpolation's brace depth.
emit_span(spans, i + 1, TokenKind::StringLit, emit);
i = lex_quoted_string(line, i, WEB_TICK, spans, emit);
*position = JsPosition::AfterValue;
continue;
}
}
emit_span(spans, i + 1, TokenKind::StringLit, emit);
state.mode = LexMode::Template;
return i + 1;
}
if c == b'"' || c == b'\'' {
emit_span(spans, i + 1, TokenKind::StringLit, emit);
i = lex_quoted_string(line, i, c, spans, emit);
*position = JsPosition::AfterValue;
continue;
}
if c == b'}' {
emit_span(spans, i + 1, TokenKind::Punctuation, emit);
if state.mode == LexMode::Interpolation {
if state.depth > 0 && state.depth < WEB_BRACE_OVERFLOW {
state.depth = state.depth - 1;
}
if state.depth == 0 {
state.mode = LexMode::Template;
return i + 1;
}
}
*position = if (state.js_blocks & 1) != 0 {
JsPosition::Statement
} else {
JsPosition::AfterValue
};
state.js_blocks >>= 1;
i += 1;
continue;
}
if c == b'{' {
emit_span(spans, i + 1, TokenKind::Punctuation, emit);
if state.mode == LexMode::Interpolation && state.depth < WEB_BRACE_OVERFLOW {
state.depth = state.depth + 1;
}
let block = !matches!(*position, JsPosition::ExpectValue | JsPosition::AfterTag);
state.js_blocks <<= 1;
if block {
state.js_blocks |= 1;
}
*position = if block {
JsPosition::Statement
} else {
JsPosition::ExpectValue
};
i += 1;
continue;
}
if c == b'<' && webjs_jsx_at(line, i, *position, dialect) {
let open = if line[(i + 1) as usize] == b'/' {
i + 2
} else {
i + 1
};
emit_span(spans, open, TokenKind::Punctuation, emit);
let name_end: u64 = if open < n && is_ident_start(line[open as usize]) {
scan_ident(line, open)
} else {
open
};
if name_end > open {
emit_span(spans, name_end, TokenKind::Tag, emit);
}
state.resume = state.mode;
state.mode = LexMode::JsxTag;
return name_end;
}
if c == b'@' && i + 1 < n && is_ident_start(line[(i + 1) as usize]) {
let end: u64 = scan_ident(line, i + 1);
emit_span(spans, end, TokenKind::Attribute, emit);
i = end;
*position = JsPosition::AfterValue;
continue;
}
if c == b'#' && i + 1 < n && is_ident_start(line[(i + 1) as usize]) {
let end: u64 = scan_ident(line, i + 1);
emit_span(spans, end, TokenKind::Property, emit);
i = end;
*position = JsPosition::AfterValue;
continue;
}
if is_ident_start(c) {
let end: u64 = scan_ident(line, i);
let kind = webjs_ident_kind(line, i, end, dialect, position);
emit_span(spans, end, kind, emit);
i = end;
continue;
}
if is_digit(c) || (c == b'.' && i + 1 < n && is_digit(line[(i + 1) as usize])) {
let end: u64 = scan_number(line, i);
emit_span(spans, end, TokenKind::Number, emit);
i = end;
*position = JsPosition::AfterValue;
continue;
}
if c == b';' || c == b',' || c == b'(' || c == b')' || c == b'[' || c == b']' || c == b'.' || c == b':' {
emit_span(spans, i + 1, TokenKind::Punctuation, emit);
if c == b'(' {
state.js_conditions <<= 1;
if *position == JsPosition::Condition {
state.js_conditions |= 1;
}
*position = JsPosition::ExpectValue;
} else if c == b')' {
*position = if (state.js_conditions & 1) != 0 {
JsPosition::Statement
} else {
JsPosition::AfterValue
};
state.js_conditions >>= 1;
} else if c == b';' {
*position = JsPosition::Statement;
} else {
*position = if c == b'.' {
JsPosition::Property
} else if c == b']' {
JsPosition::AfterValue
} else {
JsPosition::ExpectValue
};
}
i += 1;
continue;
}
if (c == b'+' || c == b'-') && i + 1 < n && line[(i + 1) as usize] == c {
// Prefix and postfix updates both preserve the current slash context.
i += 2;
} else {
let op_end = webjs_operator_end(line, i);
*position = if c == b'?' && line[(op_end - 1) as usize] == b'.' {
JsPosition::Property
} else if c == WEB_DOLLAR || c >= 0x80 || (c == b'!' && op_end == i + 1 && matches!(dialect, JsDialect::Ts) && matches!(*position, JsPosition::AfterValue | JsPosition::AfterTag)) {
JsPosition::AfterValue
} else {
JsPosition::ExpectValue
};
i = op_end;
}
emit_span(spans, i, TokenKind::Operator, emit);
}
n
}

/// Lex the body of a multi-line template literal. SIMD scans for the closing tick, an
/// escape or a dollar sign; a dollar sign opening an interpolation switches back to code.
pub(crate) fn webjs_template(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, position: &mut JsPosition, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n {
let hit: u64 = rt::bytes::find_byte3(line, i, n, WEB_TICK, WEB_BSLASH, WEB_DOLLAR);
if hit >= n {
emit_span(spans, n, TokenKind::StringLit, emit);
return n;
}
let b: u8 = line[hit as usize];
if b == WEB_TICK {
*position = JsPosition::AfterValue;
emit_span(spans, hit + 1, TokenKind::StringLit, emit);
if state.template_nesting > 0 {
state.template_nesting -= 1;
if state.template_nesting < WEB_NEST_MAX {
state.depth = web_nest_unpack(state.extra, state.template_nesting);
} else {
// An unsaved parent depth cannot be restored safely; keep the sticky sentinel.
state.depth = WEB_BRACE_OVERFLOW;
}
state.mode = LexMode::Interpolation;
} else {
state.mode = LexMode::Normal;
state.depth = 0;
state.extra = 0;
}
return hit + 1;
}
if b == WEB_BSLASH {
emit_span(spans, hit, TokenKind::StringLit, emit);
let esc_end: u64 = if hit + 1 < n {
hit + 2
} else {
n
};
emit_span(spans, esc_end, TokenKind::Escape, emit);
i = esc_end;
continue;
}
if hit + 1 < n && line[(hit + 1) as usize] == b'{' {
emit_span(spans, hit, TokenKind::StringLit, emit);
emit_span(spans, hit + 2, TokenKind::Punctuation, emit);
state.mode = LexMode::Interpolation;
*position = JsPosition::ExpectValue;
state.depth = 1;
return hit + 2;
}
emit_span(spans, hit + 1, TokenKind::StringLit, emit);
i = hit + 1;
}
emit_span(spans, n, TokenKind::StringLit, emit);
n
}

/// Lex the remainder of a JSX open or close tag.
pub(crate) fn webjs_tag(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, position: &mut JsPosition, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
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
*position = JsPosition::AfterTag;
state.mode = state.resume;
state.resume = LexMode::Normal;
return i + 1;
}
if c == b'/' && i + 1 < n && line[(i + 1) as usize] == b'>' {
emit_span(spans, i + 2, TokenKind::Punctuation, emit);
*position = JsPosition::AfterTag;
state.mode = state.resume;
state.resume = LexMode::Normal;
return i + 2;
}
if c == b'=' {
emit_span(spans, i + 1, TokenKind::Operator, emit);
i += 1;
continue;
}
if c == b'"' || c == b'\'' {
emit_span(spans, i + 1, TokenKind::StringLit, emit);
i = lex_quoted_string(line, i, c, spans, emit);
continue;
}
if c == b'{' {
emit_span(spans, i + 1, TokenKind::Punctuation, emit);
i = webjs_jsx_expr(line, i, spans, emit);
continue;
}
if is_ident_start(c) {
let end: u64 = scan_ident(line, i);
emit_span(spans, end, TokenKind::Property, emit);
i = end;
continue;
}
if is_digit(c) {
let end: u64 = scan_number(line, i);
emit_span(spans, end, TokenKind::Number, emit);
i = end;
continue;
}
emit_span(spans, i + 1, TokenKind::Punctuation, emit);
i += 1;
}
n
}

/// Driver for TypeScript, TSX, JavaScript and JSX lines.
pub fn webjs_core(line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>, dialect: JsDialect, emit: bool) {
let n: u64 = line.len() as u64;
let mut i: u64 = 0;
let mut position = state.js_position;
let mut regex_budget: u64 = WEB_REGEX_PROBE_CAP;
while i < n {
let mode: LexMode = state.mode;
if mode == LexMode::BlockComment {
i = web_comment_star(line, i, state, spans, emit);
} else if mode == LexMode::Template {
i = webjs_template(line, i, state, spans, &mut position, emit);
} else if mode == LexMode::JsxTag {
i = webjs_tag(line, i, state, spans, &mut position, emit);
} else {
i = webjs_code(line, i, state, spans, dialect, &mut position, &mut regex_budget, emit);
}
}
state.js_position = position;
emit_span(spans, n, TokenKind::Plain, emit);
}
