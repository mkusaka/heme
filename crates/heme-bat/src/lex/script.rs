//! `apps/bbat/lex/script.blood`.
use crate::*;

// Compiled, allocation-free lexers for the scripting, query and build languages:
// Python, shell, SQL and Makefile. Each lexer tracks multi-line state in a
// `LexState` so a caller can stream a file one line at a time.
// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------
/// Length of a run of leading tabs (used to strip tabs from `<<-` heredoc bodies).
pub(crate) fn script_skip_tabs(line: &[u8], from: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = from;
while i < n && line[i as usize] == b'\t' {
i += 1;
}
i
}

/// `true` when `line` ends with an odd run of backslashes (the final one escapes the newline).
#[inline]
pub(crate) fn script_trailing_escape(line: &[u8]) -> bool {
let n: u64 = line.len() as u64;
let mut i: u64 = n;
while i > 0 && line[(i - 1) as usize] == b'\\' {
i -= 1;
}
(n - i) % 2 == 1
}

// ---------------------------------------------------------------------------
// Makefile
// ---------------------------------------------------------------------------
/// End of a make variable reference (`$(...)`, `${...}`, `$@`, `$<`) starting at `$`.
pub(crate) fn mk_var_end(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let i: u64 = at + 1;
if i >= n {
return n;
}
let b: u8 = line[i as usize];
if b == b'(' || b == b'{' {
let close: u8 = if b == b'(' {
b')'
} else {
b'}'
};
let mut depth: u64 = 1;
let mut j: u64 = i + 1;
while j < n && depth > 0 {
let c: u8 = line[j as usize];
if c == b {
depth += 1;
} else if c == close {
depth -= 1;
}
j += 1;
}
return j;
}
utf8_scalar_end(line, i)
}

/// End of a make word (directive, variable name, target or path).
pub(crate) fn mk_word_end(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n {
let b: u8 = line[i as usize];
if is_ident_cont(b) || b == b'.' || b == b'-' || b == b'%' || b == b'/' || b == b'*' {
i += 1;
} else {
break;
}
}
i
}

/// End of a make name, which may itself be a `$(VAR)` reference.
pub(crate) fn mk_name_end(line: &[u8], at: u64) -> u64 {
if at < line.len() as u64 && line[at as usize] == b'$' {
let e: u64 = mk_var_end(line, at);
return mk_word_end(line, e);
}
mk_word_end(line, at)
}

/// Only an odd run of backslashes immediately before the newline escapes it.
pub(crate) fn mk_tail_mode(line: &[u8], continuation: LexMode) -> LexMode {
if script_trailing_escape(line) {
continuation
} else {
LexMode::Normal
}
}

/// Decide the next mode before the highlight pass splits directives, assignments and rules.
pub(crate) fn mk_head_mode(line: &[u8], start: u64, end: u64) -> LexMode {
if slice_eq_str(line, start, end, "define") {
LexMode::MakeDefine
} else {
mk_tail_mode(line, LexMode::MakeContinuation)
}
}

/// Index of the rule colon at or after `from`, or `line.len()` when this is an assignment
/// or a line without a rule separator.
pub(crate) fn mk_find_colon(line: &[u8], from: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = from;
while i < n {
let b: u8 = line[i as usize];
if b == b'$' {
i = mk_var_end(line, i);
continue;
}
if b == b'"' || b == b'\'' {
let close: u64 = rt::bytes::find_byte(line, i + 1, n, b);
if close >= n {
return n;
}
i = close + 1;
continue;
}
if b == b':' {
if i + 1 < n && line[(i + 1) as usize] == b'=' {
return n;
}
return i;
}
if b == b'=' || b == b'#' {
return n;
}
i += 1;
}
n
}

/// End of an assignment operator (`=`, `:=`, `::=`, `?=`, `+=`, `!=`), or 0.
pub(crate) fn mk_assign_op_end(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
if at >= n {
return 0;
}
let b: u8 = line[at as usize];
if b == b'=' {
if at + 1 < n && line[(at + 1) as usize] == b'=' {
return 0;
}
return at + 1;
}
if b == b'?' || b == b'+' || b == b'!' {
if at + 1 < n && line[(at + 1) as usize] == b'=' {
return at + 2;
}
return 0;
}
if b == b':' {
if at + 1 < n && line[(at + 1) as usize] == b'=' {
return at + 2;
}
if at + 2 < n && line[(at + 1) as usize] == b':' && line[(at + 2) as usize] == b'=' {
return at + 3;
}
return 0;
}
0
}

/// Classify a make directive, conditional or special target.
pub(crate) fn mk_directive_kind(line: &[u8], from: u64, to: u64) -> TokenKind {
if from >= to {
return TokenKind::Plain;
}
let tag: u8 = match to.wrapping_sub(from) {
4 => kw_tag_4(line, from, b"elseCifeqC"),
5 => kw_tag_n(line, from, 5, b"endefKendifCifdefCifneqCvpathK"),
6 => kw_tag_n(line, from, 6, b".PHONYK.POSIXKdefineKexportKifndefC"),
7 => kw_tag_n(line, from, 7, b".IGNOREK.SILENTKincludeK"),
8 => kw_tag_n(line, from, 8, b"-includeK.DEFAULTKoverrideKsincludeKundefineKunexportK"),
9 => kw_tag_n(line, from, 9, b".ONESHELLK.PRECIOUSK.SUFFIXESK"),
10 => if slice_eq_b(line, from, to, b".SECONDARY") {
b'K'
} else {
0
},
12 => if slice_eq_b(line, from, to, b".NOTPARALLEL") {
b'K'
} else {
0
},
13 => if slice_eq_b(line, from, to, b".INTERMEDIATE") {
b'K'
} else {
0
},
16 => kw_tag_n(line, from, 16, b".DELETE_ON_ERRORK.SECONDEXPANSIONK"),
21 => if slice_eq_b(line, from, to, b".EXPORT_ALL_VARIABLES") {
b'K'
} else {
0
},
_ => 0,
};
kw_tag_kind(tag)
}

/// Shared Makefile scanner (`mode`: 0 = tail, 1 = targets, 2 = recipe).
pub(crate) fn mk_scan_range(line: &[u8], from: u64, to: u64, mode: u8, spans: &mut Vec<TokenSpan>) {
let mut i: u64 = from;
let mut cmd: bool = mode != 0;
while i < to {
let b: u8 = line[i as usize];
if b == b' ' || b == b'\t' {
let e: u64 = scan_hspace(line, i);
push_span(spans, e, TokenKind::Plain);
i = e;
continue;
}
if mode != 1 && b == b'#' {
push_span(spans, to, TokenKind::Comment);
return;
}
if b == b'$' {
let e: u64 = mk_var_end(line, i);
push_span(spans, e, TokenKind::Variable);
i = e;
if mode == 2 {
cmd = false;
}
continue;
}
if mode != 1 && (b == b'"' || b == b'\'') {
i = lex_quoted_string(line, i, b, spans, true);
if mode == 2 {
cmd = false;
}
continue;
}
if mode == 2 && cmd && (b == b'@' || b == b'-' || b == b'+') {
push_span(spans, i + 1, TokenKind::Operator);
i += 1;
continue;
}
if mode == 0 && is_digit(b) {
let e: u64 = scan_number(line, i);
push_span(spans, e, TokenKind::Number);
i = e;
continue;
}
if mode == 0 && is_ident_cont(b) {
let e: u64 = scan_ident(line, i);
push_span(spans, e, TokenKind::Plain);
i = e;
continue;
}
if mode != 0 && (is_ident_cont(b) || b == b'.' || b == b'-' || b == b'/' || (mode == 1 && (b == b'%' || b == b'*')) || (mode == 2 && (b == b'=' || b == b':'))) {
let e: u64 = mk_word_end(line, i);
if e == i {
push_span(spans, i + 1, TokenKind::Plain);
i += 1;
continue;
}
push_span(spans, e, if cmd {
TokenKind::Function
} else {
TokenKind::Plain
});
i = e;
if mode == 2 {
cmd = false;
}
continue;
}
if mode != 1 && (b == b'(' || b == b')' || b == b',' || b == b';' || b == b'|' || b == b'&' || b == b'<' || b == b'>' || (mode == 0 && (b == b'=' || b == b':' || b == b'\\' || b == b'%'))) {
push_span(spans, i + 1, TokenKind::Operator);
i += 1;
continue;
}
push_span(spans, i + 1, TokenKind::Plain);
i += 1;
}
}

/// Lex the value half of a make assignment, prerequisite list or directive argument.
pub(crate) fn mk_scan_tail(line: &[u8], from: u64, spans: &mut Vec<TokenSpan>) -> u64 {
let n: u64 = line.len() as u64;
mk_scan_range(line, from, n, 0, spans);
n
}

/// Lex the names of a make rule target list.
pub(crate) fn mk_targets(line: &[u8], from: u64, to: u64, spans: &mut Vec<TokenSpan>) {
mk_scan_range(line, from, to, 1, spans);
}

/// Lex one recipe line (starting after the leading tab), highlighting `$(VAR)` and the command.
pub(crate) fn mk_recipe(line: &[u8], from: u64, spans: &mut Vec<TokenSpan>) {
mk_scan_range(line, from, line.len() as u64, 2, spans);
}

/// Lex the body of a `define` block, highlighting nested `$(VAR)` references.
pub(crate) fn mk_define_body(line: &[u8], from: u64, spans: &mut Vec<TokenSpan>) {
let n: u64 = line.len() as u64;
let mut i: u64 = from;
let mut run: u64 = from;
while i < n {
if line[i as usize] == b'$' {
let e: u64 = mk_var_end(line, i);
if i > run {
push_span(spans, i, TokenKind::StringLit);
}
push_span(spans, e, TokenKind::Variable);
i = e;
run = e;
continue;
}
i += 1;
}
push_span(spans, n, TokenKind::StringLit);
}

/// Try to lex `NAME op` at `from`, returning the index after the operator (or 0).
pub(crate) fn mk_assignment_at(line: &[u8], from: u64, spans: &mut Vec<TokenSpan>) -> u64 {
let p: u64 = scan_hspace(line, from);
let ne: u64 = mk_name_end(line, p);
if ne == p {
return 0;
}
let q: u64 = scan_hspace(line, ne);
let op_end: u64 = mk_assign_op_end(line, q);
if op_end == 0 {
return 0;
}
if p > from {
push_span(spans, p, TokenKind::Plain);
}
push_span(spans, ne, TokenKind::Variable);
push_span(spans, op_end, TokenKind::Operator);
op_end
}

/// Lex one Makefile line, carrying `define` block and continuation state.
pub fn lex_makefile_line(line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) {
let n: u64 = line.len() as u64;
if n == 0 {
if matches!(state.mode, LexMode::MakeContinuation | LexMode::MakeRecipeContinuation) {
*state = lex_state_normal();
}
return;
}
if state.mode == LexMode::MakeDefine {
let s: u64 = scan_hspace(line, 0);
let e: u64 = scan_ident(line, s);
let closing = slice_eq_str(line, s, e, "endef");
if closing {
*state = lex_state_normal();
}
if !emit {
return;
}
if closing {
push_span(spans, s, TokenKind::Plain);
push_span(spans, e, TokenKind::Control);
push_span(spans, n, TokenKind::Plain);
} else {
mk_define_body(line, 0, spans);
}
return;
}
if state.mode == LexMode::MakeContinuation {
state.mode = mk_tail_mode(line, LexMode::MakeContinuation);
if !emit {
return;
}
mk_scan_tail(line, 0, spans);
push_span(spans, n, TokenKind::Plain);
return;
}
if line[0] == b'\t' || state.mode == LexMode::MakeRecipeContinuation {
state.mode = mk_tail_mode(line, LexMode::MakeRecipeContinuation);
if !emit {
return;
}
let start: u64 = if line[0] == b'\t' {
1
} else {
0
};
push_span(spans, start, TokenKind::Plain);
mk_recipe(line, start, spans);
push_span(spans, n, TokenKind::Plain);
return;
}
let s: u64 = scan_hspace(line, 0);
if s >= n || line[s as usize] == b'#' {
if !emit {
return;
}
push_span(spans, s, TokenKind::Plain);
push_span(spans, n, TokenKind::Comment);
return;
}
let wend: u64 = mk_name_end(line, s);
state.mode = mk_head_mode(line, s, wend);
if !emit {
return;
}
push_span(spans, s, TokenKind::Plain);
let kind: TokenKind = mk_directive_kind(line, s, wend);
if kind != TokenKind::Plain {
push_span(spans, wend, kind);
if state.mode == LexMode::MakeDefine || slice_eq_str(line, s, wend, "undefine") {
let p: u64 = scan_hspace(line, wend);
let ne: u64 = mk_word_end(line, p);
if ne > p {
push_span(spans, ne, TokenKind::Variable);
}
mk_scan_tail(line, ne, spans);
push_span(spans, n, TokenKind::Plain);
return;
}
let aend: u64 = mk_assignment_at(line, wend, spans);
if aend > 0 {
mk_scan_tail(line, aend, spans);
} else {
mk_scan_tail(line, wend, spans);
}
push_span(spans, n, TokenKind::Plain);
return;
}
let aend: u64 = mk_assignment_at(line, s, spans);
if aend > 0 {
mk_scan_tail(line, aend, spans);
push_span(spans, n, TokenKind::Plain);
return;
}
let cp: u64 = mk_find_colon(line, s);
if cp < n {
mk_targets(line, s, cp, spans);
let op_end: u64 = if cp + 1 < n && line[(cp + 1) as usize] == b':' {
cp + 2
} else {
cp + 1
};
push_span(spans, op_end, TokenKind::Operator);
mk_scan_tail(line, op_end, spans);
push_span(spans, n, TokenKind::Plain);
return;
}
mk_scan_tail(line, s, spans);
push_span(spans, n, TokenKind::Plain);
}
