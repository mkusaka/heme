//! `apps/bbat/lex/data.blood`.
use crate::*;

// Compiled lexers for data, markup and config languages, plus the dispatch
// that routes each line to the right highlighter. Every lexer emits spans
// tiling `0..line.len()` exactly once, so the renderer never meets a gap.
// ---------------------------------------------------------------------------
// shared scanners
// ---------------------------------------------------------------------------
#[inline(always)]
pub(crate) fn lx_gap(spans: &mut Vec<TokenSpan>, at: u64) {
push_span(spans, at, TokenKind::Plain);
}

#[inline]
pub(crate) fn lx_trim_end(line: &[u8], from: u64, to: u64) -> u64 {
let mut e: u64 = to;
while e > from && is_space(line[(e - 1) as usize]) {
e -= 1;
}
e
}

#[inline]
pub(crate) fn lx_scan_digits(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n && is_digit(line[i as usize]) {
i += 1;
}
i
}

/// End of a quoted run starting at `at` (index just past the closing delimiter), or `line.len()`.
pub(crate) fn lx_find_quote_end(line: &[u8], at: u64, q: u8) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at + 1;
while i < n {
let hit: u64 = rt::bytes::find_byte(line, i, n, q);
if hit >= n {
return n;
}
if q == b'\'' {
if hit + 1 < n && line[(hit + 1) as usize] == b'\'' {
i = hit + 2;
} else {
return hit + 1;
}
} else {
let mut bs: u64 = 0;
let mut j: u64 = hit;
while j > at && line[(j - 1) as usize] == b'\\' {
bs += 1;
j -= 1;
}
if (bs & 1) == 0 {
return hit + 1;
}
i = hit + 1;
}
}
n
}

/// Index of `a` followed by `b`, or `line.len()`.
pub(crate) fn lx_find_pair(line: &[u8], from: u64, a: u8, b: u8) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = from;
while i + 1 < n {
let hit: u64 = rt::bytes::find_byte(line, i, n, a);
if hit + 1 >= n {
return n;
}
if line[(hit + 1) as usize] == b {
return hit;
}
i = hit + 1;
}
n
}

/// Start of the closing triple. TOML permits one or two literal quotes immediately
/// before it. Only a basic string consumes backslash escapes.
pub(crate) fn lx_find_triple(line: &[u8], from: u64, q: u8) -> u64 {
let n = line.len() as u64;
let mut i = from;
while i + 2 < n {
let hit = if q == b'"' {
rt::bytes::find_byte2(line, i, n, q, b'\\')
} else {
rt::bytes::find_byte(line, i, n, q)
};
if hit + 2 >= n {
return n;
}
if line[hit as usize] == b'\\' {
i = hit + 2;
} else if line[(hit + 1) as usize] == q && line[(hit + 2) as usize] == q {
let mut end = hit + 3;
while end < n && end < hit + 5 && line[end as usize] == q {
end += 1;
}
return end - 3;
} else {
i = hit + 1;
}
}
n
}

// ---------------------------------------------------------------------------
// plain text
// ---------------------------------------------------------------------------
pub(crate) fn lex_plaintext_line(line: &[u8], spans: &mut Vec<TokenSpan>) {
if !line.is_empty() {
push_span(spans, line.len() as u64, TokenKind::Plain);
}
}

// ---------------------------------------------------------------------------
// fenced-code language detection
// ---------------------------------------------------------------------------
pub(crate) fn detect_fence_lang(line: &[u8], from: u64) -> Lang {
let n: u64 = line.len() as u64;
let mut i: u64 = from;
while i < n && is_space(line[i as usize]) {
i += 1;
}
if i < n && line[i as usize] == b'{' {
i += 1;
}
if i < n && line[i as usize] == b'.' {
i += 1;
}
let start: u64 = i;
while i < n && (is_ident_cont(line[i as usize]) || line[i as usize] == b'+' || line[i as usize] == b'#') {
i += 1;
}
lookup_lang(&line[start as usize..i as usize], LangLookup::Fence).unwrap_or(Lang::Plaintext)
}

// ---------------------------------------------------------------------------
// dispatch
// ---------------------------------------------------------------------------
/// Both passes must choose the same dialect. A skipped line updates exactly the state
/// that highlighting would carry to the next line, without writing any spans.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LexPass {
Highlight,
StateOnly,
}

#[inline(always)]
pub(crate) fn lex_dispatch(lang: Lang, line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>, pass: LexPass) {
let emit = matches!(pass, LexPass::Highlight);
match lang {
Lang::Plaintext => if emit {
lex_plaintext_line(line, spans);
},
Lang::Rust => lex_cfamily_line(CFamKind::Rust, line, state, spans, emit),
Lang::Blood => lex_cfamily_line(CFamKind::Blood, line, state, spans, emit),
Lang::Go => lex_cfamily_line(CFamKind::Go, line, state, spans, emit),
Lang::C => lex_cfamily_line(CFamKind::C, line, state, spans, emit),
Lang::Cpp => lex_cfamily_line(CFamKind::Cpp, line, state, spans, emit),
Lang::Zig => lex_cfamily_line(CFamKind::Zig, line, state, spans, emit),
Lang::Java => lex_cfamily_line(CFamKind::Java, line, state, spans, emit),
Lang::TypeScript => webjs_core(line, state, spans, JsDialect::Ts, emit),
Lang::JavaScript => webjs_core(line, state, spans, JsDialect::Js, emit),
Lang::Html => webmk_core(line, state, spans, MarkupDialect::Html, emit),
Lang::Xml => webmk_core(line, state, spans, MarkupDialect::Xml, emit),
Lang::Css => webcss_core(line, state, spans, emit),
Lang::Json => if emit {
lex_json_line(line, state, spans);
},
Lang::Dockerfile => if emit {
lex_dockerfile_line(line, state, spans);
},
Lang::Diff => if emit {
lex_diff_line(line, state, spans);
},
Lang::Ini => if emit {
lex_ini_line(line, state, spans);
},
Lang::Markdown => if emit {
lex_markdown_line(line, state, spans);
} else {
let _ = markdown_fence(line, state, spans, false);
},
Lang::Python => lex_python_line(line, state, spans, emit),
Lang::Shell => lex_shell_line(line, state, spans, emit),
Lang::Sql => lex_sql_line(line, state, spans, emit),
Lang::Makefile => lex_makefile_line(line, state, spans, emit),
Lang::Yaml => lex_yaml_line(line, state, spans, emit),
Lang::Toml => lex_toml_line(line, state, spans, emit),
}
}

/// Span ends tile a nonempty line through line.len(). For lines too large for compact
/// offsets, advance state and let the renderer paint the whole line as plain text.
pub fn lex_line(lang: Lang, line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>) {
spans.clear();
if line.len() as u64 > u32::MAX as u64 {
scan_state_only(lang, line, state);
return;
}
lex_dispatch(lang, line, state, spans, LexPass::Highlight);
push_span(spans, line.len() as u64, TokenKind::Plain);
}

/// Whether `line` provably leaves the carried `LexState` untouched while it is normal (no
/// multi-line construct open). Each arm names the only bytes that can open one in that language,
/// so a hit skips the scan but never a construct: the state after such a line is byte-identical
/// to the one before it, which is exactly what a full scan would leave behind too.
pub(crate) fn lx_state_stays_normal(lang: Lang, line: &[u8]) -> bool {
let n: u64 = line.len() as u64;
match lang {
// Even a bare identifier changes the interpretation of a slash on the next line.
Lang::TypeScript | Lang::JavaScript => false,
// Comments and CDATA start at `<`; an entity reference (`&`) only ever changes spans.
Lang::Html | Lang::Xml => {
rt::bytes::find_byte(line, 0, n, b'<') >= n
},
// Block comment (`/`) or the brace that enters a declaration block.
Lang::Css => {
rt::bytes::find_byte2(line, 0, n, b'/', b'{') >= n
},
// A triple-quoted string is the only multi-line form Python and TOML know.
Lang::Python | Lang::Toml => {
rt::bytes::find_byte2(line, 0, n, b'"', b'\'') >= n
},
// A fence needs backticks or tildes as the line's first non-space bytes.
Lang::Markdown => {
let ind = markdown_fence_start(line);
if ind >= n {
true
} else {
line[ind as usize] != b'`' && line[ind as usize] != b'~'
}
},
// Blood has no block comments; only raw strings (`r#*"`) can cross lines.
Lang::Blood => {
let mut i: u64 = 0;
while i < n {
let hit: u64 = find_byte_fast(line, i, n, b'"');
if hit >= n {
break;
}
let mut k: u64 = hit;
while k > 0 && line[(k - 1) as usize] == b'#' {
k -= 1;
}
if k > 0 && line[(k - 1) as usize] == b'r' {
return false;
}
i = hit + 1;
}
true
},
// C-family block comments, multiline strings and Go raw strings; a `//` before any
// opener (and not after `'`, or `#`/`<` in C/C++) comments out the rest of the line.
Lang::Go => {
let hit: u64 = rt::bytes::find_byte3(line, 0, n, b'/', b'"', b'`');
hit >= n || (line[hit as usize] == b'/' && hit + 1 < n && line[(hit + 1) as usize] == b'/' && rt::bytes::find_byte(line, 0, hit, b'\'') >= hit)
},
Lang::Rust | Lang::Java => {
let hit: u64 = rt::bytes::find_byte2(line, 0, n, b'/', b'"');
hit >= n || (line[hit as usize] == b'/' && hit + 1 < n && line[(hit + 1) as usize] == b'/' && rt::bytes::find_byte(line, 0, hit, b'\'') >= hit)
},
Lang::C | Lang::Cpp => {
let hit: u64 = rt::bytes::find_byte2(line, 0, n, b'/', b'"');
hit >= n || (line[hit as usize] == b'/' && hit + 1 < n && line[(hit + 1) as usize] == b'/' && rt::bytes::find_byte3(line, 0, hit, b'\'', b'#', b'<') >= hit)
},
Lang::Plaintext | Lang::Json | Lang::Dockerfile | Lang::Diff | Lang::Ini | Lang::Zig => true,
Lang::Shell | Lang::Sql | Lang::Yaml | Lang::Makefile => false,
}
}

/// Advance `state` across one line without emitting spans. Every language routes to its own
/// scanner — never a shared guess — so a line skipped by `-r` resumes exactly where a highlighted
/// run would have left the state. With nothing open, a line holding none of its language's
/// multi-line openers is skipped outright (`lx_state_stays_normal`).
pub fn scan_state_only(lang: Lang, line: &[u8], state: &mut LexState) {
if matches!(state.mode, LexMode::Normal) && state.fence.is_none() && lx_state_stays_normal(lang, line) {
return;
}
let mut sink: Vec<TokenSpan> = Vec::new();
lex_dispatch(lang, line, state, &mut sink, LexPass::StateOnly);
}
