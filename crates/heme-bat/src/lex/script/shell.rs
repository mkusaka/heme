//! `apps/bbat/lex/script/shell.blood`.
use crate::*;

// ---------------------------------------------------------------------------
// Shell / Bash
// ---------------------------------------------------------------------------
#[inline]
pub(crate) fn sh_word_break(b: u8) -> bool {
is_space(b) || b == b';' || b == b'&' || b == b'|' || b == b'<' || b == b'>' || b == b'(' || b == b')' || b == b'`'
}

#[inline]
pub(crate) fn script_delimiter_len(n: u64) -> u8 {
if n > u8::MAX as u64 {
u8::MAX
} else {
n as u8
}
}

/// Parse a heredoc opener starting at the first `<` of `<<`, recording the delimiter hash,
/// its length and the tab-strip flag in `state`. Returns the index after the word.
pub(crate) fn sh_heredoc_open(line: &[u8], at: u64, state: &mut LexState) -> u64 {
let n: u64 = line.len() as u64;
let p = at + 2;
let strip = p < n && line[p as usize] == b'-';
let start = scan_hspace(line, if strip {
p + 1
} else {
p
});
if start == n || sh_word_break(line[start as usize]) || line[start as usize] == b'#' {
return start;
}
// Hash the quote-removed word as we go. Quoted and unquoted parts concatenate;
// inside double quotes only shell-special bytes lose their backslash.
let mut i = start;
let mut q: u8 = 0;
let mut len: u64 = 0;
let mut hash = FNV_OFFSET_32;
while i < n {
let mut b = line[i as usize];
if q == 0 && sh_word_break(b) {
break;
}
i += 1;
if q == 0 && (b == b'\'' || b == b'"') {
q = b;
continue;
}
if q != 0 && b == q {
q = 0;
continue;
}
if b == b'\\' && q != b'\'' {
if i == n {
return n;
}
let next = line[i as usize];
if q == 0 || next == b'$' || next == b'"' || next == b'\\' || next == b'`' {
b = next;
i += 1;
}
}
hash = fnv1a_byte(hash, b);
len += 1;
}
if q != 0 {
return i;
}
state.depth = 1;
state.delim = if strip {
1
} else {
0
};
state.heredoc_len = script_delimiter_len(len);
state.extra = hash;
i
}

/// True when `line[start..]` is the active heredoc delimiter.
pub(crate) fn sh_heredoc_matches(line: &[u8], start: u64, st: LexState) -> bool {
let n: u64 = line.len() as u64;
if script_delimiter_len(n - start) != st.heredoc_len {
return false;
}
fnv1a_32(line, start, n) == st.extra
}

/// A literal `$` ends before the next byte so the caller still sees quotes and escapes.
pub(crate) fn sh_var_end(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let i: u64 = at + 1;
if i >= n {
return n;
}
let b: u8 = line[i as usize];
if b == b'{' {
let close: u64 = rt::bytes::find_byte(line, i + 1, n, b'}');
if close >= n {
return n;
}
return close + 1;
}
if is_ident_start(b) {
return scan_ident(line, i);
}
if is_digit(b) || b == b'?' || b == b'$' || b == b'!' || b == b'#' || b == b'*' || b == b'@' || b == b'-' {
return i + 1;
}
i
}

/// Ordinary single quotes are literal. ANSI-C quotes allow escapes but no expansions;
/// locale quotes have the same rules as ordinary double quotes.
pub(crate) fn sh_quote_scan(line: &[u8], from: u64, state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let n = line.len() as u64;
let double = state.mode == LexMode::ShellDouble;
let single = state.mode == LexMode::ShellSingle;
let delim: u8 = if double {
b'"'
} else {
b'\''
};
let mut i = from;
while i < n {
let hit: u64 = if single {
rt::bytes::find_byte(line, i, n, delim)
} else if double {
rt::bytes::find_byte3(line, i, n, delim, b'\\', b'$')
} else {
rt::bytes::find_byte2(line, i, n, delim, b'\\')
};
if hit >= n {
break;
}
let b = line[hit as usize];
if b == delim {
emit_span(spans, hit.wrapping_add(1), TokenKind::StringLit, emit);
state.mode = LexMode::Normal;
return hit.wrapping_add(1);
}
if b == b'\\' {
emit_span(spans, hit, TokenKind::StringLit, emit);
i = if hit.wrapping_add(1) < n {
hit.wrapping_add(2)
} else {
n
};
emit_span(spans, i, TokenKind::Escape, emit);
} else {
if hit.wrapping_add(1) < n && line[hit.wrapping_add(1) as usize] == b'(' {
emit_span(spans, hit, TokenKind::StringLit, emit);
return hit;
}
let end = sh_var_end(line, hit);
if end > hit.wrapping_add(1) {
emit_span(spans, hit, TokenKind::StringLit, emit);
emit_span(spans, end, TokenKind::Variable, emit);
}
i = end;
}
}
emit_span(spans, n, TokenKind::StringLit, emit);
n
}

/// Classify a shell word by length bucket.
/// Classify a shell word into `'K'` (Keyword), `'C'` (Control), `'O'` (Control that opens a
/// command position for the next word), or `0` (Plain).
pub(crate) fn sh_ident_tag(line: &[u8], from: u64, to: u64) -> u8 {
match to.wrapping_sub(from) {
2 => kw_tag_2(line, from, b"doOfiCifOinC"),
3 => kw_tag_3(line, from, b"forCsetK"),
4 => kw_tag_4(line, from, b"caseCdoneCechoKelifOelseOesacCevalKexecKexitCtestKthenOtimeOtrapKtrueK"),
5 => kw_tag_n(line, from, 5, b"breakCfalseKlocalKshiftCunsetKuntilOwhileO"),
6 => kw_tag_n(line, from, 6, b"coprocOexportKprintfKreturnCselectCsourceK"),
7 => kw_tag_n(line, from, 7, b"declareKtypesetK"),
8 => kw_tag_n(line, from, 8, b"continueCfunctionCreadonlyK"),
_ => 0,
}
}

/// Byte length of a shell operator starting at `at`, or 0 for a single byte.
pub(crate) fn sh_operator_len(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
if at + 2 <= n {
let a: u8 = line[at as usize];
let b: u8 = line[(at + 1) as usize];
if a == b'&' && (b == b'&' || b == b'>') {
return 2;
}
if a == b'|' && (b == b'|' || b == b'&') {
return 2;
}
if a == b'>' && (b == b'>' || b == b'&' || b == b'|') {
return 2;
}
if a == b'<' && (b == b'<' || b == b'&') {
return 2;
}
if a == b';' && (b == b';' || b == b'&') {
return 2;
}
if (a == b'=' || a == b'!') && b == b'=' {
return 2;
}
if (a == b'[' && b == b'[') || (a == b']' && b == b']') {
return 2;
}
}
0
}

/// A bare '((' can also start two subshells. Adjacent command words or a
/// quoted heredoc are evidence of shell syntax before the first ')' arrives.
pub(crate) fn sh_arithmetic_pair(line: &[u8], from: u64) -> bool {
let first = scan_hspace(line, from);
if first >= line.len() as u64 || !is_ident_start(line[first as usize]) {
return true;
}
let end = scan_ident(line, first);
let next = scan_hspace(line, end);
if next >= line.len() as u64 {
return true;
}
if next > end && is_ident_cont(line[next as usize]) {
return false;
}
if slice_starts_with(line, next, "<<") {
let start = if slice_starts_with(line, next, "<<-") {
next + 3
} else {
next + 2
};
let word = scan_hspace(line, start);
if word < line.len() as u64 && (line[word as usize] == b'\'' || line[word as usize] == b'"' || line[word as usize] == b'\\') {
return false;
}
}
true
}

/// Lex one shell source line, carrying multi-line quotes and heredoc state.
pub fn lex_shell_line(line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) {
let n: u64 = line.len() as u64;
if state.mode == LexMode::Normal && state.depth == 1 {
state.depth = 0;
state.mode = LexMode::Heredoc;
}
if state.mode == LexMode::Heredoc {
let start: u64 = if (state.delim & 1) != 0 {
script_skip_tabs(line, 0)
} else {
0
};
if sh_heredoc_matches(line, start, *state) {
if start > 0 {
emit_span(spans, start, TokenKind::Plain, emit);
}
emit_span(spans, n, TokenKind::Tag, emit);
state.mode = LexMode::Normal;
state.delim = 0;
state.heredoc_len = 0;
state.extra = 0;
} else {
emit_span(spans, n, TokenKind::StringLit, emit);
}
return;
}
let mut i: u64 = 0;
let mut cmd: bool = true;
if matches!(state.mode, LexMode::ShellDouble | LexMode::ShellSingle | LexMode::ShellAnsi) {
i = sh_quote_scan(line, 0, state, spans, emit);
cmd = false;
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
if i == 0 || is_space(line[(i - 1) as usize]) || line[(i - 1) as usize] == b';' || line[(i - 1) as usize] == b'&' || line[(i - 1) as usize] == b'|' || line[(i - 1) as usize] == b'(' {
let shebang = i == 0 && n > 1 && line[1] == b'!';
emit_span(spans, n, if shebang {
TokenKind::Attribute
} else {
TokenKind::Comment
}, emit);
return;
}
emit_span(spans, i + 1, TokenKind::Plain, emit);
i += 1;
continue;
}
let prefixed = b == b'$' && i + 1 < n && (line[(i + 1) as usize] == b'"' || line[(i + 1) as usize] == b'\'');
if b == b'"' || b == b'\'' || prefixed {
if prefixed {
i += 1;
}
state.mode = if line[i as usize] == b'"' {
LexMode::ShellDouble
} else if prefixed {
LexMode::ShellAnsi
} else {
LexMode::ShellSingle
};
i = sh_quote_scan(line, i + 1, state, spans, emit);
cmd = false;
continue;
}
if b == b'`' {
i = lex_quoted_string(line, i, b'`', spans, emit);
cmd = false;
continue;
}
if b == b'\\' {
i = if i + 1 < n {
i + 2
} else {
n
};
emit_span(spans, i, TokenKind::Escape, emit);
continue;
}
// Lex substitutions as shell code, not an opaque variable. Each '(' gets
// a frame: the inner one of a bare '((' may be arithmetic, but its single
// ')' also ends that interpretation in '((cmd) || cat <<EOF ...)'.
let substitution = b == b'$' && i + 1 < n && line[(i + 1) as usize] == b'(';
if substitution || b == b'(' {
let paren = if substitution {
i + 1
} else {
i
};
let pair = paren + 1 < n && line[(paren + 1) as usize] == b'(';
let outer_math = !substitution && (state.shell_math & 1) != 0;
state.shell_math <<= 1;
state.shell_quoted <<= 1;
if outer_math {
state.shell_math |= 1;
}
if state.mode == LexMode::ShellDouble {
state.shell_quoted |= 1;
state.mode = LexMode::Normal;
}
i = paren + 1;
if pair {
state.shell_math <<= 1;
state.shell_quoted <<= 1;
i += 1;
if substitution || outer_math || sh_arithmetic_pair(line, i) {
state.shell_math |= 1;
}
}
emit_span(spans, i, TokenKind::Punctuation, emit);
cmd = (state.shell_math & 1) == 0;
continue;
}
if b == b')' {
let resume_double = (state.shell_quoted & 1) != 0;
state.shell_math >>= 1;
state.shell_quoted >>= 1;
i += 1;
emit_span(spans, i, TokenKind::Punctuation, emit);
if resume_double {
state.mode = LexMode::ShellDouble;
i = sh_quote_scan(line, i, state, spans, emit);
}
cmd = false;
continue;
}
if b == b'$' {
let e: u64 = sh_var_end(line, i);
emit_span(spans, e, if e > i + 1 {
TokenKind::Variable
} else {
TokenKind::Plain
}, emit);
i = e;
cmd = false;
continue;
}
if (state.shell_math & 1) == 0 && b == b'<' && i + 1 < n && line[(i + 1) as usize] == b'<' && (i + 2 >= n || line[(i + 2) as usize] != b'<') {
let e: u64 = sh_heredoc_open(line, i, state);
emit_span(spans, e, TokenKind::Operator, emit);
i = e;
cmd = false;
continue;
}
if is_ident_start(b) {
let e: u64 = scan_ident(line, i);
let tag: u8 = sh_ident_tag(line, i, e);
if tag != 0 {
emit_span(spans, e, if tag == b'K' {
TokenKind::Keyword
} else {
TokenKind::Control
}, emit);
cmd = tag == b'O';
i = e;
continue;
}
if e < n && line[e as usize] == b'=' && (e + 1 >= n || (line[(e + 1) as usize] != b'=' && line[(e + 1) as usize] != b'~')) {
emit_span(spans, e, TokenKind::Variable, emit);
emit_span(spans, e + 1, TokenKind::Operator, emit);
i = e + 1;
cmd = false;
continue;
}
emit_span(spans, e, if cmd {
TokenKind::Function
} else {
TokenKind::Plain
}, emit);
i = e;
cmd = false;
continue;
}
if is_digit(b) {
let e: u64 = scan_number(line, i);
emit_span(spans, e, TokenKind::Number, emit);
i = e;
cmd = false;
continue;
}
if b >= 0x80 {
emit_span(spans, i + 1, TokenKind::Plain, emit);
i += 1;
continue;
}
let oplen: u64 = sh_operator_len(line, i);
if oplen > 1 {
emit_span(spans, i + oplen, TokenKind::Operator, emit);
if b == b';' || b == b'|' || b == b'&' {
cmd = true;
}
i += oplen;
continue;
}
if b == b'{' || b == b'}' {
emit_span(spans, i + 1, TokenKind::Punctuation, emit);
if b == b'{' {
cmd = true;
}
i += 1;
continue;
}
if b == b';' || b == b'|' || b == b'&' {
emit_span(spans, i + 1, TokenKind::Operator, emit);
cmd = true;
i += 1;
continue;
}
emit_span(spans, i + 1, TokenKind::Operator, emit);
i += 1;
}
emit_span(spans, n, TokenKind::Plain, emit);
}
