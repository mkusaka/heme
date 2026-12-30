//! `apps/bbat/lex/cfamily.blood`.
use crate::*;

pub const CFAM_DQ: u8 = b'"';

pub const CFAM_SQ: u8 = b'\'';

pub const CFAM_BT: u8 = b'`';

pub const CFAM_BS: u8 = b'\\';

/// Which C-family dialect the shared scanner speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CFamKind {
Rust,
Blood,
C,
Cpp,
Go,
Zig,
Java,
}

/// Lex one line into `spans`, resuming any multi-line construct carried in `state`.
/// Every span is an exclusive end offset, so the spans always cover `0..line.len()`.
pub fn lex_cfamily_line(kind: CFamKind, line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) {
let n: u64 = line.len() as u64;
if n == 0 {
return;
}
let at: u64 = cfam_resume(kind, line, state, spans, emit);
if at < n && matches!(state.mode, LexMode::Normal) {
cfam_scan_normal(kind, line, at, state, spans, emit);
}
emit_span(spans, n, TokenKind::Plain, emit);
}

/// Continue the multi-line construct named by `state.mode` at the start of a line.
pub(crate) fn cfam_resume(kind: CFamKind, line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
if matches!(state.mode, LexMode::Normal) {
return 0;
}
if matches!(state.mode, LexMode::BlockComment) {
if matches!(kind, CFamKind::Rust) {
return cfam_scan_block_nested(line, 0, state, spans, emit);
}
return cfam_scan_block_plain(line, 0, state, spans, emit);
}
if matches!(state.mode, LexMode::RustRaw) {
let d: u64 = state.depth as u64;
return cfam_scan_rust_raw(line, 0, d, state, spans, emit);
}
if matches!(state.mode, LexMode::GoRaw) {
return cfam_scan_backtick(line, 0, state, spans, emit);
}
if matches!(state.mode, LexMode::JavaText) {
return cfam_scan_java_text(line, 0, state, spans, emit);
}
if matches!(state.mode, LexMode::CString) {
return cfam_scan_c_string(line, 0, state, spans, emit);
}
0
}

/// The hot loop: one branch ladder per byte class, no allocation, no backtracking.
pub(crate) fn cfam_scan_normal(kind: CFamKind, line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
let is_rb: bool = matches!(kind, CFamKind::Rust) || matches!(kind, CFamKind::Blood);
let is_c_cpp: bool = matches!(kind, CFamKind::C) || matches!(kind, CFamKind::Cpp);
while i < n {
let b: u8 = line[i as usize];
if b == b' ' || b == b'\t' {
let w: u64 = scan_hspace(line, i + 1);
emit_span(spans, w, TokenKind::Plain, emit);
i = w;
continue;
}
let cls: u8 = char_class(b);
if (cls & CC_IDENT_START) != 0 {
let maybe_pref: bool = if i + 1 < n {
let nxt: u8 = line[(i + 1) as usize];
nxt == CFAM_DQ || nxt == b'#' || (nxt == b'r' && (b == b'b' || b == b'c')) || (nxt == b'8' && b == b'u') || (nxt == b'R' && matches!(kind, CFamKind::Cpp))
} else {
false
};
if !maybe_pref {
let we: u64 = cfam_scan_word(line, i + 1);
if emit {
push_span(spans, we, cfam_classify_ident(kind, line, i, we));
}
i = we;
continue;
}
}
if is_ascii_punct10(b) {
let mut j: u64 = i + 1;
while j < n && is_ascii_punct10(line[j as usize]) {
j += 1;
}
emit_span(spans, j, TokenKind::Punctuation, emit);
i = j;
continue;
}
if (cls & CC_SPACE) != 0 {
emit_span(spans, i + 1, TokenKind::Plain, emit);
i += 1;
continue;
}
if b == b'/' && i + 1 < n {
if line[(i + 1) as usize] == b'/' {
emit_span(spans, n, TokenKind::Comment, emit);
return;
}
if line[(i + 1) as usize] == b'*' && !matches!(kind, CFamKind::Zig) && !matches!(kind, CFamKind::Blood) {
if matches!(kind, CFamKind::Rust) {
state.depth = 1;
state.mode = LexMode::BlockComment;
i = cfam_scan_block_nested(line, i + 2, state, spans, emit);
} else {
state.depth = 0;
state.mode = LexMode::BlockComment;
i = cfam_scan_block_plain(line, i + 2, state, spans, emit);
}
if !matches!(state.mode, LexMode::Normal) {
return;
}
continue;
}
}
if b == CFAM_DQ {
if matches!(kind, CFamKind::Java) && i + 2 < n && line[(i + 1) as usize] == CFAM_DQ && line[(i + 2) as usize] == CFAM_DQ {
state.mode = LexMode::JavaText;
i = cfam_scan_java_text(line, i + 3, state, spans, emit);
if !matches!(state.mode, LexMode::Normal) {
return;
}
continue;
}
if is_c_cpp {
i = cfam_scan_c_string(line, i + 1, state, spans, emit);
if !matches!(state.mode, LexMode::Normal) {
return;
}
continue;
}
i = lex_quoted_string(line, i, CFAM_DQ, spans, emit);
continue;
}
if (b == b'r' || b == b'b' || b == b'c') && is_rb && i + 1 < n {
let nxt: u8 = line[(i + 1) as usize];
if b == b'r' && nxt == b'#' && i + 2 < n && (is_ident_start(line[(i + 2) as usize]) || line[(i + 2) as usize] >= 0x80) {
let end = cfam_scan_word(line, i + 2);
if emit {
push_span(spans, end, classify_ident_fallback(line, i + 2, end));
}
i = end;
continue;
}
if (b == b'r' && (nxt == b'#' || nxt == CFAM_DQ)) || (b != b'r' && nxt == b'r') {
let rh: Option<u64> = cfam_rust_raw_hashes(line, i);
if let Some(hs) = rh {
let q: u64 = cfam_rust_raw_open_at(line, i, hs);
i = cfam_scan_rust_raw(line, q + 1, hs, state, spans, emit);
if !matches!(state.mode, LexMode::Normal) {
return;
}
continue;
}
}
}
if b == CFAM_BT && matches!(kind, CFamKind::Go) {
state.mode = LexMode::GoRaw;
i = cfam_scan_backtick(line, i + 1, state, spans, emit);
if !matches!(state.mode, LexMode::Normal) {
return;
}
continue;
}
if b == CFAM_BS && matches!(kind, CFamKind::Zig) && i + 1 < n && line[(i + 1) as usize] == CFAM_BS {
emit_span(spans, n, TokenKind::StringLit, emit);
return;
}
if b == CFAM_SQ {
if is_rb {
let clen: u64 = cfam_rust_char_len(line, i);
if clen > 0 {
i = lex_quoted_string(line, i, CFAM_SQ, spans, emit);
continue;
}
let we: u64 = cfam_scan_word(line, i + 1);
if we > i + 1 {
emit_span(spans, we, TokenKind::Variable, emit);
i = we;
continue;
}
emit_span(spans, i + 1, TokenKind::Operator, emit);
i += 1;
continue;
}
let ce: u64 = cfam_skip_char(line, i);
if ce > i + 1 {
i = lex_quoted_string(line, i, CFAM_SQ, spans, emit);
continue;
}
emit_span(spans, i + 1, TokenKind::Operator, emit);
i += 1;
continue;
}
if b == b'#' {
if matches!(kind, CFamKind::Rust) {
i = cfam_scan_attr(line, i, spans, emit);
continue;
}
if is_c_cpp && cfam_at_line_start(line, i) {
i = cfam_scan_preproc(line, i, spans, emit);
continue;
}
}
if b == b'@' && (matches!(kind, CFamKind::Blood) || matches!(kind, CFamKind::Zig) || matches!(kind, CFamKind::Java)) {
let de: u64 = scan_ident(line, i + 1);
if de > i + 1 {
emit_span(spans, de, TokenKind::Attribute, emit);
i = de;
continue;
}
}
if is_digit(b) {
let ne: u64 = scan_number(line, i);
emit_span(spans, ne, TokenKind::Number, emit);
i = ne;
continue;
}
if is_alpha(b) && i + 1 < n {
if matches!(kind, CFamKind::Cpp) && (b == b'R' || b == b'L' || b == b'U' || b == b'u') {
let opener: Option<CppRawOpen> = cfam_cpp_raw_open(line, i);
if let Some(open) = opener {
emit_span(spans, open.paren + 1, TokenKind::StringLit, emit);
i = cfam_scan_cpp_raw(line, open.paren + 1, open.quote + 1, open.paren, spans, emit);
continue;
}
}
let nxt: u8 = line[(i + 1) as usize];
let may_prefix: bool = (nxt == CFAM_DQ && (b == b'b' || b == b'c' || b == b'L' || b == b'U' || b == b'u')) || (b == b'u' && nxt == b'8');
if may_prefix {
let plen: u64 = cfam_string_prefix_len(kind, line, i);
if plen > 0 {
if is_c_cpp {
i = cfam_scan_c_string(line, i + plen + 1, state, spans, emit);
if !matches!(state.mode, LexMode::Normal) {
return;
}
} else {
i = lex_quoted_string(line, i + plen, CFAM_DQ, spans, emit);
}
continue;
}
}
}
if is_ident_start(b) || b >= 0x80 {
let we: u64 = cfam_scan_word(line, i);
if emit {
push_span(spans, we, cfam_classify_ident(kind, line, i, we));
}
i = we;
continue;
}
// All 10 single-byte punctuation chars were already consumed above.
emit_span(spans, i + 1, TokenKind::Operator, emit);
i += 1;
}
}

/// Nested block comments for Rust: `state.depth` counts openers.
pub(crate) fn cfam_scan_block_nested(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut depth: u16 = if state.depth > 0 {
state.depth
} else {
1
};
let mut i: u64 = at;
while i < n {
let hit: u64 = rt::bytes::find_byte2(line, i, n, b'*', b'/');
if hit >= n {
break;
}
if line[hit as usize] == b'*' {
if hit + 1 < n && line[(hit + 1) as usize] == b'/' {
if depth == 1 {
state.depth = 0;
state.mode = LexMode::Normal;
emit_span(spans, hit + 2, TokenKind::Comment, emit);
return hit + 2;
}
depth -= 1;
i = hit + 2;
} else {
i = hit + 1;
}
} else if hit + 1 < n && line[(hit + 1) as usize] == b'*' {
if depth < 60000 {
depth += 1;
}
i = hit + 2;
} else {
i = hit + 1;
}
}
state.depth = depth;
state.mode = LexMode::BlockComment;
emit_span(spans, n, TokenKind::Comment, emit);
n
}

/// Flat block comments for C, C++, Go and Java: the first closer ends the comment.
pub(crate) fn cfam_scan_block_plain(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n {
let hit: u64 = rt::bytes::find_byte(line, i, n, b'*');
if hit >= n {
break;
}
if hit + 1 < n && line[(hit + 1) as usize] == b'/' {
state.depth = 0;
state.mode = LexMode::Normal;
emit_span(spans, hit + 2, TokenKind::Comment, emit);
return hit + 2;
}
i = hit + 1;
}
state.mode = LexMode::BlockComment;
emit_span(spans, n, TokenKind::Comment, emit);
n
}

/// Rust and Blood raw strings `r#"..."#` / `br#"..."#`; `hashes` is the `#` count.
pub(crate) fn cfam_scan_rust_raw(line: &[u8], at: u64, hashes: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n {
let hit: u64 = rt::bytes::find_byte(line, i, n, CFAM_DQ);
if hit >= n {
break;
}
let j: u64 = hit + 1;
let mut k: u64 = 0;
while k < hashes && j + k < n && line[(j + k) as usize] == b'#' {
k += 1;
}
if k == hashes {
state.depth = 0;
state.mode = LexMode::Normal;
emit_span(spans, j + hashes, TokenKind::StringLit, emit);
return j + hashes;
}
i = hit + 1;
}
state.mode = LexMode::RustRaw;
state.depth = lex_width(hashes);
emit_span(spans, n, TokenKind::StringLit, emit);
n
}

/// Go raw string literals delimited by backticks.
pub(crate) fn cfam_scan_backtick(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let hit: u64 = rt::bytes::find_byte(line, at, n, CFAM_BT);
if hit >= n {
state.mode = LexMode::GoRaw;
emit_span(spans, n, TokenKind::StringLit, emit);
return n;
}
state.mode = LexMode::Normal;
emit_span(spans, hit + 1, TokenKind::StringLit, emit);
hit + 1
}

/// Java text blocks opened by three double quotes.
pub(crate) fn cfam_scan_java_text(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n {
let hit: u64 = rt::bytes::find_byte(line, i, n, CFAM_DQ);
if hit >= n {
break;
}
let mut start = hit;
while start > at && line[(start - 1) as usize] == CFAM_BS {
start -= 1;
}
if (hit - start) % 2 != 0 {
i = hit + 1;
continue;
}
if hit + 2 < n && line[(hit + 1) as usize] == CFAM_DQ && line[(hit + 2) as usize] == CFAM_DQ {
state.mode = LexMode::Normal;
emit_span(spans, hit + 3, TokenKind::StringLit, emit);
return hit + 3;
}
i = hit + 1;
}
state.mode = LexMode::JavaText;
emit_span(spans, n, TokenKind::StringLit, emit);
n
}

/// Scan a C or C++ string body, continuing it only after an unpaired trailing backslash.
pub(crate) fn cfam_scan_c_string(line: &[u8], at: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n {
let hit: u64 = rt::bytes::find_byte2(line, i, n, CFAM_DQ, CFAM_BS);
if hit >= n {
break;
}
if line[hit as usize] == CFAM_DQ {
state.mode = LexMode::Normal;
emit_span(spans, hit + 1, TokenKind::StringLit, emit);
return hit + 1;
}
emit_span(spans, hit, TokenKind::StringLit, emit);
if hit + 1 >= n {
state.mode = LexMode::CString;
emit_span(spans, n, TokenKind::Escape, emit);
return n;
}
i = utf8_scalar_end(line, hit + 1);
emit_span(spans, i, TokenKind::Escape, emit);
}
state.mode = LexMode::Normal;
emit_span(spans, n, TokenKind::StringLit, emit);
n
}

/// A C++ raw-string opener's two offsets: its opening quote and the `(` that ends its delimiter.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CppRawOpen {
pub(crate) quote: u64,
pub(crate) paren: u64,
}

/// A byte a C++ raw-string delimiter may hold: anything but space, tab, `(`, `)` or backslash.
#[inline]
pub(crate) fn cfam_raw_delim_byte(b: u8) -> bool {
b != b' ' && b != b'\t' && b != b'(' && b != b')' && b != b'\\'
}

/// A C++ raw-string opener at `at`: `R"delim(`, optionally behind `L`, `u`, `U` or `u8`. The
/// delimiter is at most 16 bytes of [[cfam_raw_delim_byte]], exactly what C++ allows.
pub(crate) fn cfam_cpp_raw_open(line: &[u8], at: u64) -> Option<CppRawOpen> {
let n: u64 = line.len() as u64;
let mut r: u64 = at;
let b: u8 = line[at as usize];
if b == b'L' || b == b'U' {
r = at + 1;
} else if b == b'u' {
r = if at + 1 < n && line[(at + 1) as usize] == b'8' {
at + 2
} else {
at + 1
};
} else if b != b'R' {
return None;
}
if r + 1 >= n || line[r as usize] != b'R' || line[(r + 1) as usize] != CFAM_DQ {
return None;
}
let quote: u64 = r + 1;
let from: u64 = quote + 1;
let mut k: u64 = from;
while k < n && k - from < 16 && cfam_raw_delim_byte(line[k as usize]) {
k += 1;
}
if k >= n || line[k as usize] != b'(' {
return None;
}
Some(CppRawOpen { quote, paren: k })
}

/// `true` when `line[at..at + dlen]` holds the raw-string delimiter that starts at `from`.
pub(crate) fn cfam_raw_delim_eq(line: &[u8], at: u64, from: u64, dlen: u64) -> bool {
let mut k: u64 = 0;
while k < dlen {
if line[(at + k) as usize] != line[(from + k) as usize] {
return false;
}
k += 1;
}
true
}

/// End of a same-line C++ raw string whose body starts at `at` and closes at `)`, the bytes
/// `delim_from..delim_to` and `"`. A literal that does not close on this line is colored to the
/// end of it, so the next line starts from a clean state.
pub(crate) fn cfam_scan_cpp_raw(line: &[u8], at: u64, delim_from: u64, delim_to: u64, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let dlen: u64 = delim_to - delim_from;
let mut i: u64 = at;
while i < n {
let hit: u64 = rt::bytes::find_byte(line, i, n, b')');
if hit >= n {
break;
}
if hit + 1 + dlen < n && line[(hit + 1 + dlen) as usize] == CFAM_DQ && cfam_raw_delim_eq(line, hit + 1, delim_from, dlen) {
let end: u64 = hit + 2 + dlen;
emit_span(spans, end, TokenKind::StringLit, emit);
return end;
}
i = hit + 1;
}
emit_span(spans, n, TokenKind::StringLit, emit);
n
}

/// Number of `#` signs in a Rust raw-string opener at `at`, or `Option.None`.
pub(crate) fn cfam_rust_raw_hashes(line: &[u8], at: u64) -> Option<u64> {
let n: u64 = line.len() as u64;
let p: u64 = if line[at as usize] == b'r' {
at + 1
} else if (line[at as usize] == b'b' || line[at as usize] == b'c') && at + 1 < n && line[(at + 1) as usize] == b'r' {
at + 2
} else {
return None;
};
let mut h: u64 = 0;
while p + h < n && line[(p + h) as usize] == b'#' {
h += 1;
}
if p + h < n && line[(p + h) as usize] == CFAM_DQ {
Some(h)
} else {
None
}
}

#[inline]
pub(crate) fn cfam_rust_raw_open_at(line: &[u8], at: u64, hashes: u64) -> u64 {
let p: u64 = if line[at as usize] == b'r' {
at + 1
} else {
at + 2
};
p + hashes
}

/// Prefix length (0, 1 or 2) of a byte or wide string literal whose opening delimiter follows.
pub(crate) fn cfam_string_prefix_len(kind: CFamKind, line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let b: u8 = line[at as usize];
if kind == CFamKind::Rust || kind == CFamKind::Blood {
if (b == b'b' || b == b'c') && at + 1 < n && line[(at + 1) as usize] == CFAM_DQ {
return 1;
}
return 0;
}
if kind == CFamKind::C || kind == CFamKind::Cpp {
if b == b'L' || b == b'U' {
if at + 1 < n && line[(at + 1) as usize] == CFAM_DQ {
return 1;
}
return 0;
}
if b == b'u' {
if at + 1 < n && line[(at + 1) as usize] == CFAM_DQ {
return 1;
}
if at + 2 < n && line[(at + 1) as usize] == b'8' && line[(at + 2) as usize] == CFAM_DQ {
return 2;
}
return 0;
}
return 0;
}
0
}

/// Length of a Rust character literal at `at`, or 0 when it is really a lifetime.
pub(crate) fn cfam_rust_char_len(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let j: u64 = at + 1;
if j >= n {
return 0;
}
if line[j as usize] == CFAM_BS {
let mut k: u64 = j + 2;
while k < n && k < at + 12 {
if line[k as usize] == CFAM_SQ {
return k + 1 - at;
}
k += 1;
}
return 0;
}
if j + 1 < n && line[(j + 1) as usize] == CFAM_SQ {
return 3;
}
if line[j as usize] >= 0x80 {
let mut k: u64 = j + 1;
while k < n && k < j + 4 && line[k as usize] >= 0x80 {
k += 1;
}
if k < n && line[k as usize] == CFAM_SQ {
return k + 1 - at;
}
}
0
}

/// End of a plausible `'x'` literal at `at`, or `at + 1` when the apostrophe is a digit separator.
pub(crate) fn cfam_skip_char(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let j: u64 = at + 1;
if j >= n {
return n;
}
if line[j as usize] == CFAM_BS {
let mut k: u64 = j + 2;
while k < n && k < at + 12 {
if line[k as usize] == CFAM_SQ {
return k + 1;
}
k += 1;
}
return n;
}
if line[j as usize] >= 0x80 {
let (_, seq): (u32, u64) = render_decode_utf8(line, j);
if seq > 1 && n - j > seq && line[(j + seq) as usize] == CFAM_SQ {
return j + seq + 1;
}
return at + 1;
}
if j + 1 < n && line[(j + 1) as usize] == CFAM_SQ {
return j + 2;
}
at + 1
}

#[inline(always)]
pub(crate) fn cfam_scan_word(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n && is_word_cont(line[i as usize]) {
i = i.wrapping_add(1);
}
i
}

#[inline]
pub(crate) fn cfam_at_line_start(line: &[u8], at: u64) -> bool {
let mut i: u64 = at;
while i > 0 {
i -= 1;
let b: u8 = line[i as usize];
if b != b' ' && b != b'\t' {
return false;
}
}
true
}

/// Rust `#[...]` / `#![...]` attributes, balanced on one line.
pub(crate) fn cfam_scan_attr(line: &[u8], at: u64, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let j: u64 = at + 1;
let b: u64 = if j < n && line[j as usize] == b'!' {
j + 1
} else {
j
};
if b >= n || line[b as usize] != b'[' {
emit_span(spans, at + 1, TokenKind::Punctuation, emit);
return at + 1;
}
let mut depth: u64 = 0;
let mut k: u64 = b;
while k < n {
// Let the normal scanner handle strings and comments that can outlive the attribute line.
if line[k as usize] == CFAM_DQ || line[k as usize] == CFAM_SQ || line[k as usize] == b'/' || line[k as usize] == b'#' {
emit_span(spans, b + 1, TokenKind::Attribute, emit);
return b + 1;
}
if line[k as usize] == b'[' {
depth += 1;
} else if line[k as usize] == b']' {
depth -= 1;
if depth == 0 {
emit_span(spans, k + 1, TokenKind::Attribute, emit);
return k + 1;
}
}
k += 1;
}
emit_span(spans, n, TokenKind::Attribute, emit);
n
}

/// A C or C++ preprocessor directive line: the directive is `Attribute`, an include path is `StringLit`.
pub(crate) fn cfam_scan_preproc(line: &[u8], at: u64, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n: u64 = line.len() as u64;
let hs: u64 = scan_hspace(line, at + 1);
let de: u64 = scan_ident(line, hs);
if de <= hs {
emit_span(spans, at + 1, TokenKind::Punctuation, emit);
return at + 1;
}
emit_span(spans, de, TokenKind::Attribute, emit);
let inc: bool = slice_eq_str(line, hs, de, "include") || slice_eq_str(line, hs, de, "include_next") || slice_eq_str(line, hs, de, "import");
if !inc {
return de;
}
let p = scan_hspace(line, de);
if p >= n || (line[p as usize] != b'<' && line[p as usize] != CFAM_DQ) {
return de;
}
emit_span(spans, p, TokenKind::Plain, emit);
if line[p as usize] == b'<' {
let q: u64 = rt::bytes::find_byte(line, p + 1, n, b'>');
if q >= n {
emit_span(spans, n, TokenKind::StringLit, emit);
return n;
}
emit_span(spans, q + 1, TokenKind::StringLit, emit);
return q + 1;
}
let q: u64 = rt::bytes::find_byte(line, p + 1, n, CFAM_DQ);
if q >= n {
emit_span(spans, n, TokenKind::StringLit, emit);
return n;
}
emit_span(spans, q + 1, TokenKind::StringLit, emit);
q + 1
}
