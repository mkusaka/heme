//! `apps/bbat/lex/script/python.blood`.
use crate::*;

// ---------------------------------------------------------------------------
// Python
// ---------------------------------------------------------------------------
#[inline]
pub(crate) fn py_is_quote(b: u8) -> bool {
b == b'"' || b == b'\''
}

#[inline]
pub(crate) fn py_is_punct_char(b: u8) -> bool {
b == b'(' || b == b')' || b == b'[' || b == b']' || b == b'{' || b == b'}' || b == b',' || b == b';' || b == b':' || b == b'.'
}

/// True for the two-letter prefixes Python accepts before a string quote.
#[inline]
pub(crate) fn py_prefix_pair(c0: u8, c1: u8) -> bool {
if c0 == b'r' {
return c1 == b'b' || c1 == b'f' || c1 == b'u';
}
if c0 == b'b' {
return c1 == b'r';
}
if c0 == b'f' {
return c1 == b'r';
}
if c0 == b'u' {
return c1 == b'r';
}
false
}

/// Length of a Python string prefix (`r`, `b`, `f`, `u`, `rb`, `br`, `rf`, `fr`) ending
/// immediately before a quote at `at`, or 0 when there is no prefix.
#[inline(always)]
pub(crate) fn py_prefix_len(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
if at + 1 >= n {
return 0;
}
let c0: u8 = line[at as usize] | 0x20;
if c0 != b'r' && c0 != b'b' && c0 != b'f' && c0 != b'u' {
return 0;
}
let b1: u8 = line[(at + 1) as usize];
if b1 == b'"' || b1 == b'\'' {
return 1;
}
if at + 2 < n {
let b2: u8 = line[(at + 2) as usize];
if (b2 == b'"' || b2 == b'\'') && py_prefix_pair(c0, b1 | 0x20) {
return 2;
}
}
0
}

/// True when a prefix run contains `r` (a raw string keeps backslashes in its value).
pub(crate) fn py_prefix_raw(line: &[u8], at: u64, len: u64) -> bool {
let mut i: u64 = at;
let stop: u64 = at + len;
while i < stop {
if line[i as usize].to_ascii_lowercase() == b'r' {
return true;
}
i += 1;
}
false
}

/// Scan the body of a triple-quoted Python string starting at `at`, emitting `StringLit`
/// runs and `Escape` spans. Returns the index just past the closing delimiter, or
/// `line.len()` while the string remains open (the triple quote stays open).
pub(crate) fn py_scan_triple(line: &[u8], at: u64, q: u8, raw: bool, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n {
let hit: u64 = rt::bytes::find_byte2(line, i, n, q, b'\\');
if hit >= n {
emit_span(spans, n, TokenKind::StringLit, emit);
return n;
}
let b: u8 = line[hit as usize];
if b == b'\\' {
// A raw backslash still protects the next quote from closing the string.
let esc_end: u64 = if hit + 1 < n {
hit + 2
} else {
n
};
emit_span(spans, hit, TokenKind::StringLit, emit);
emit_span(spans, esc_end, if raw {
TokenKind::StringLit
} else {
TokenKind::Escape
}, emit);
i = esc_end;
continue;
}
if hit + 2 < n && line[(hit + 1) as usize] == q && line[(hit + 2) as usize] == q {
emit_span(spans, hit + 3, TokenKind::StringLit, emit);
*state = lex_state_normal();
return hit + 3;
}
emit_span(spans, hit + 1, TokenKind::StringLit, emit);
i = hit + 1;
}
emit_span(spans, n, TokenKind::StringLit, emit);
n
}

/// Scan the body of a Python single- or double-quoted string from `at`, emitting `StringLit` runs
/// and (when not `raw`) `Escape` spans. A backslash protects the byte after it, so `"a\"b"` and
/// `r"a\""` stay one string; a trailing backslash carries the literal (and `raw` in `state.extra`)
/// into the next line through `LexMode.PyString`.
pub(crate) fn py_scan_single(line: &[u8], at: u64, q: u8, raw: bool, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n {
let hit: u64 = rt::bytes::find_byte2(line, i, n, q, b'\\');
if hit >= n {
break;
}
if line[hit as usize] == b'\\' {
// A raw backslash still protects the next byte from closing the string.
let esc_end: u64 = if hit + 1 < n {
hit + 2
} else {
n
};
emit_span(spans, hit, TokenKind::StringLit, emit);
emit_span(spans, esc_end, if raw {
TokenKind::StringLit
} else {
TokenKind::Escape
}, emit);
i = esc_end;
continue;
}
emit_span(spans, hit + 1, TokenKind::StringLit, emit);
*state = lex_state_normal();
return hit + 1;
}
emit_span(spans, n, TokenKind::StringLit, emit);
if script_trailing_escape(line) {
state.mode = LexMode::PyString;
state.delim = q;
state.extra = if raw {
1
} else {
0
};
} else {
*state = lex_state_normal();
}
n
}

/// Lex a Python string literal starting at `at`, whose opening quote sits at `at + pref`.
pub(crate) fn py_string(line: &[u8], at: u64, pref: u64, raw: bool, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let q: u8 = line[(at + pref) as usize];
if at + pref + 2 < n && line[(at + pref + 1) as usize] == q && line[(at + pref + 2) as usize] == q {
emit_span(spans, at + pref + 3, TokenKind::StringLit, emit);
state.mode = LexMode::TripleString;
state.delim = q;
state.extra = if raw {
1
} else {
0
};
return py_scan_triple(line, at + pref + 3, q, raw, state, spans, emit);
}
emit_span(spans, at + pref + 1, TokenKind::StringLit, emit);
py_scan_single(line, at + pref + 1, q, raw, state, spans, emit)
}

/// Lex a decorator (`@app.route`) starting at the `@` byte.
pub(crate) fn py_decorator(line: &[u8], at: u64, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let start: u64 = at + 1;
let fin: u64 = scan_ident(line, start);
let mut i: u64 = fin;
while i + 1 < n && line[i as usize] == b'.' && is_ident_start(line[(i + 1) as usize]) {
i = scan_ident(line, i + 1);
}
if i > start {
emit_span(spans, i, TokenKind::Attribute, emit);
return i;
}
emit_span(spans, at + 1, TokenKind::Punctuation, emit);
at + 1
}

/// Classify a Python identifier by length bucket, case-sensitively.
pub(crate) fn py_ident_kind(line: &[u8], from: u64, to: u64) -> TokenKind {
if from >= line.len() as u64 {
return TokenKind::Plain;
}
let b0: u8 = line[from as usize];
let tag: u8 = match to.wrapping_sub(from) {
2 => if kw_has_b0(0x0000410100000000, b0) {
kw_tag_2(line, from, b"asKifCinKisKorK")
} else {
0
},
3 => if kw_has_b0(0x020C392D00000000, b0) {
kw_tag_3(line, from, b"andKclsVdefKdelKforCintTlenFmapFnotKsetTstrTtryCzipF")
} else {
0
},
4 => if kw_has_b0(0x004C883E00082000, b0) {
kw_tag_4(line, from, b"NoneVTrueVboolTcaseCdictTelifCelseCfromKlistTpassKselfVtypeTwithK")
} else {
0
},
5 => if kw_has_b0(0x014E902700000020, b0) {
kw_tag_n(line, from, 5, b"FalseVasyncKawaitCbreakCbytesTclassKfloatTmatchCprintFraiseCrangeFsuperFtupleTwhileCyieldC")
} else {
0
},
6 => if kw_has_b0(0x0002497100000000, b0) {
kw_tag_n(line, from, 6, b"assertCexceptCfilterFglobalKimportKlambdaKobjectTreturnC")
} else {
0
},
7 => if slice_eq_b(line, from, to, b"finally") {
b'C'
} else {
0
},
8 => kw_tag_n(line, from, 8, b"EllipsisVnonlocalK"),
9 => kw_tag_n(line, from, 9, b"ExceptionTenumerateF"),
10 => if slice_eq_b(line, from, to, b"isinstance") {
b'F'
} else {
0
},
_ => 0,
};
kw_tag_kind(tag)
}

/// Byte length of a Python operator starting at `at`, or 0 for a single byte.
#[inline(always)]
pub(crate) fn py_operator_len(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
if at + 3 <= n {
let a: u8 = line[at as usize];
let b: u8 = line[(at + 1) as usize];
if line[(at + 2) as usize] == b'=' && ((a == b'*' && b == b'*') || (a == b'/' && b == b'/') || (a == b'>' && b == b'>') || (a == b'<' && b == b'<')) {
return 3;
}
}
if at + 2 <= n {
let a: u8 = line[at as usize];
let b: u8 = line[(at + 1) as usize];
if b == b'=' {
if a == b'=' || a == b'!' || a == b'<' || a == b'>' || a == b'+' || a == b'-' || a == b'*' || a == b'/' || a == b'%' || a == b'&' || a == b'|' || a == b'^' || a == b'@' || a == b':' {
return 2;
}
}
if (a == b'*' && b == b'*') || (a == b'/' && b == b'/') || (a == b'<' && b == b'<') || (a == b'>' && b == b'>') || (a == b'-' && b == b'>') {
return 2;
}
}
0
}

/// Lex one Python source line, carrying triple-quoted string state across lines.
pub fn lex_python_line(line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) {
let n: u64 = line.len() as u64;
if n == 0 {
if state.mode == LexMode::PyString {
*state = lex_state_normal();
}
return;
}
let mut i: u64 = 0;
let mut at_start: bool = true;
if state.mode == LexMode::TripleString {
let q: u8 = state.delim;
let raw: bool = state.extra == 1;
let after: u64 = py_scan_triple(line, 0, q, raw, state, spans, emit);
if state.mode == LexMode::TripleString {
return;
}
i = after;
at_start = false;
} else if state.mode == LexMode::PyString {
let q: u8 = state.delim;
let raw: bool = state.extra == 1;
let after: u64 = py_scan_single(line, 0, q, raw, state, spans, emit);
if state.mode == LexMode::PyString {
return;
}
i = after;
at_start = false;
}
while i < n {
let b: u8 = line[i as usize];
if b == b' ' || b == b'\t' {
let e: u64 = scan_hspace(line, i);
emit_span(spans, e, TokenKind::Plain, emit);
i = e;
continue;
}
if b == b'#' {
emit_span(spans, n, TokenKind::Comment, emit);
return;
}
if b == b'@' && at_start {
i = py_decorator(line, i, spans, emit);
at_start = false;
continue;
}
if py_is_quote(b) {
let e: u64 = py_string(line, i, 0, false, state, spans, emit);
if state.mode == LexMode::TripleString {
return;
}
i = e;
at_start = false;
continue;
}
if is_ident_start(b) {
let pref: u64 = py_prefix_len(line, i);
if pref > 0 {
let raw: bool = py_prefix_raw(line, i, pref);
let e: u64 = py_string(line, i, pref, raw, state, spans, emit);
if state.mode == LexMode::TripleString {
return;
}
i = e;
at_start = false;
continue;
}
let e: u64 = scan_ident(line, i);
if emit {
let k = py_ident_kind(line, i, e);
let kind = if k == TokenKind::Plain {
classify_ident_fallback(line, i, e)
} else {
k
};
push_span(spans, e, kind);
}
i = e;
at_start = false;
continue;
}
if is_digit(b) || (b == b'.' && i + 1 < n && is_digit(line[(i + 1) as usize])) {
let e: u64 = scan_number(line, i);
emit_span(spans, e, TokenKind::Number, emit);
i = e;
at_start = false;
continue;
}
if b >= 0x80 {
emit_span(spans, i + 1, TokenKind::Plain, emit);
i += 1;
at_start = false;
continue;
}
let oplen: u64 = py_operator_len(line, i);
if oplen > 1 {
emit_span(spans, i + oplen, TokenKind::Operator, emit);
i += oplen;
} else if py_is_punct_char(b) {
emit_span(spans, i + 1, TokenKind::Punctuation, emit);
i += 1;
} else {
emit_span(spans, i + 1, TokenKind::Operator, emit);
i += 1;
}
at_start = false;
}
emit_span(spans, n, TokenKind::Plain, emit);
}
