//! `apps/bbat/lex/data/markup.blood`.
use crate::*;

// ---------------------------------------------------------------------------
// Markdown
// ---------------------------------------------------------------------------
pub(crate) fn lx_fence_run(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let b: u8 = line[at as usize];
let mut i: u64 = at;
while i < n && line[i as usize] == b {
i += 1;
}
i - at
}

pub(crate) fn lx_heading_run(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n && line[i as usize] == b'#' {
i += 1;
}
i - at
}

/// A fence may follow at most three spaces. A tab already reaches the fourth column.
pub(crate) fn markdown_fence_start(line: &[u8]) -> u64 {
let mut i: u64 = 0;
while i < 3 && i < line.len() as u64 && line[i as usize] == b' ' {
i += 1;
}
i
}

pub(crate) fn lx_is_fence_close(line: &[u8], fence: Fence) -> bool {
let n: u64 = line.len() as u64;
let ind = markdown_fence_start(line);
let f: u8 = fence.delim;
if f != b'`' && f != b'~' {
return false;
}
let mut i: u64 = ind;
let mut count: u64 = 0;
while i < n && line[i as usize] == f {
count += 1;
i += 1;
}
if count < fence.width as u64 {
return false;
}
while i < n && is_space(line[i as usize]) {
i += 1;
}
i >= n
}

pub(crate) fn lx_is_hr(line: &[u8]) -> bool {
let n: u64 = line.len() as u64;
let mut i: u64 = scan_hspace(line, 0);
if i >= n {
return false;
}
let c: u8 = line[i as usize];
if c != b'-' && c != b'*' && c != b'_' {
return false;
}
let mut count: u64 = 0;
while i < n {
if line[i as usize] == c {
count += 1;
} else if !is_space(line[i as usize]) {
return false;
}
i += 1;
}
count >= 3
}

/// Start of the next run of exactly `want` backticks at or after `from`, or `to`.
/// `lx_fence_run` answers a run length, never an index, so the run's end is `hit + run`.
pub(crate) fn lx_find_tick_run(line: &[u8], from: u64, to: u64, want: u64) -> u64 {
let mut i: u64 = from;
while i < to {
let hit: u64 = rt::bytes::find_byte(line, i, to, b'`');
if hit >= to {
return to;
}
let run: u64 = lx_fence_run(line, hit);
if run == want {
return hit;
}
i = hit + run;
}
to
}

/// A fence wraps the embedded lexer's state. Temporarily take it off while delegating:
/// comment depth, quote delimiters, template stacks and heredoc hashes all survive intact.
/// The range-skip path makes exactly the same transitions without producing spans.
pub(crate) fn markdown_fence(line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) -> bool {
if let Some(fence) = state.fence {
if lx_is_fence_close(line, fence) {
emit_span(spans, line.len() as u64, TokenKind::Comment, emit);
*state = lex_state_normal();
} else if fence.lang == Lang::Plaintext {
emit_span(spans, line.len() as u64, TokenKind::StringLit, emit);
} else {
state.fence = None;
if emit {
lex_dispatch(fence.lang, line, state, spans, LexPass::Highlight);
} else {
scan_state_only(fence.lang, line, state);
}
state.fence = Some(fence);
}
return true;
}
let ind = markdown_fence_start(line);
if ind >= line.len() as u64 || (line[ind as usize] != b'`' && line[ind as usize] != b'~') {
return false;
}
let run: u64 = lx_fence_run(line, ind);
if run < 3 {
return false;
}
if line[ind as usize] == b'`' && rt::bytes::find_byte(line, ind + run, line.len() as u64, b'`') < line.len() as u64 {
return false;
}
state.fence = Some(Fence { lang: detect_fence_lang(line, ind + run), delim: line[ind as usize], width: lex_width(run) });
emit_span(spans, line.len() as u64, TokenKind::Comment, emit);
true
}

/// The end of the inline link whose bracket opens at `at` — `[text](url)` or `![alt](url)` — or
/// `at` when the `]` or its `(` partner does not close on the line. `next_close` carries the
/// first `]` at or after the bracket last scanned (`n` once the rest of the line holds no `]` or
/// an unclosed `](` leaves no `)` to close any later link), so a line of 40,000 unclosed `[`
/// reads to end of line once instead of once per bracket.
pub(crate) fn lx_inline_link(line: &[u8], at: u64, next_close: &mut u64) -> u64 {
let n: u64 = line.len() as u64;
if *next_close <= at {
*next_close = rt::bytes::find_byte(line, at + 1, n, b']');
}
let close: u64 = *next_close;
if close >= n || close + 1 >= n || line[(close + 1) as usize] != b'(' {
return at;
}
let rp: u64 = rt::bytes::find_byte(line, close + 2, n, b')');
if rp < n {
rp + 1
} else {
*next_close = n;
at
}
}

pub(crate) fn lex_markdown_line(line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>) {
if markdown_fence(line, state, spans, true) {
return;
}
let n: u64 = line.len() as u64;
let ind: u64 = scan_hspace(line, 0);
if ind >= n {
return;
}
let b0: u8 = line[ind as usize];
if b0 == b'#' {
let h: u64 = lx_heading_run(line, ind);
if h <= 6 && (ind.wrapping_add(h) >= n || is_space(line[ind.wrapping_add(h) as usize])) {
push_span(spans, n, TokenKind::Heading);
return;
}
}
if lx_is_hr(line) {
push_span(spans, n, TokenKind::Punctuation);
return;
}
if b0 == b'>' {
lx_gap(spans, ind);
push_span(spans, n, TokenKind::Comment);
return;
}
let mut i: u64 = ind;
if (b0 == b'-' || b0 == b'*' || b0 == b'+') && (ind.wrapping_add(1) >= n || is_space(line[ind.wrapping_add(1) as usize])) {
lx_gap(spans, ind);
push_span(spans, ind.wrapping_add(1), TokenKind::Operator);
i = ind.wrapping_add(1);
} else if is_digit(b0) {
let de: u64 = lx_scan_digits(line, ind);
if de < n && (line[de as usize] == b'.' || line[de as usize] == b')') && de.wrapping_add(1) < n && is_space(line[de.wrapping_add(1) as usize]) && de.wrapping_sub(ind) <= 9 {
lx_gap(spans, ind);
push_span(spans, de.wrapping_add(1), TokenKind::Operator);
i = de.wrapping_add(1);
}
}
// The bracket-close cache `lx_inline_link` carries between brackets, `n` once the rest of the
// line holds no `]` (or no `)` after an unclosed `](`), and a value at or behind the bracket
// being scanned once it is passed.
let mut next_close: u64 = 0;
while i < n {
while i.wrapping_add(32) <= n {
let v = U8x32::load(line, i as usize);
let m: u32 = (v.eq(U8x32::splat(b'`')) | v.eq(U8x32::splat(b'*')) | v.eq(U8x32::splat(b'_')) | v.eq(U8x32::splat(b'[')) | v.eq(U8x32::splat(b'!')) | v.eq(U8x32::splat(b'\\'))).bitmask();
if m != 0 {
i = i.wrapping_add(m.trailing_zeros() as u32 as u64);
break;
}
i = i.wrapping_add(32);
}
if i >= n {
break;
}
let b: u8 = line[i as usize];
if b == b'`' {
let run: u64 = lx_fence_run(line, i);
let hit: u64 = lx_find_tick_run(line, i.wrapping_add(run), n, run);
lx_gap(spans, i);
if hit < n {
push_span(spans, hit.wrapping_add(run), TokenKind::Link);
i = hit.wrapping_add(run);
} else {
push_span(spans, n, TokenKind::Link);
i = n;
}
} else if b == b'*' {
if i.wrapping_add(1) < n && line[i.wrapping_add(1) as usize] == b'*' {
let hit: u64 = lx_find_pair(line, i.wrapping_add(2), b'*', b'*');
lx_gap(spans, i);
if hit < n {
push_span(spans, hit.wrapping_add(2), TokenKind::Keyword);
i = hit.wrapping_add(2);
} else {
push_span(spans, i.wrapping_add(2), TokenKind::Keyword);
i = i.wrapping_add(2);
}
} else {
let hit: u64 = rt::bytes::find_byte(line, i.wrapping_add(1), n, b'*');
lx_gap(spans, i);
if hit < n {
push_span(spans, hit.wrapping_add(1), TokenKind::Attribute);
i = hit.wrapping_add(1);
} else {
push_span(spans, i.wrapping_add(1), TokenKind::Attribute);
i = i.wrapping_add(1);
}
}
} else if b == b'_' {
let prev_ok: bool = i == 0 || is_space(line[i.wrapping_sub(1) as usize]);
if !prev_ok {
i = i.wrapping_add(1);
} else if i.wrapping_add(1) < n && line[i.wrapping_add(1) as usize] == b'_' {
let hit: u64 = lx_find_pair(line, i.wrapping_add(2), b'_', b'_');
if hit < n {
lx_gap(spans, i);
push_span(spans, hit.wrapping_add(2), TokenKind::Keyword);
i = hit.wrapping_add(2);
} else {
i = i.wrapping_add(2);
}
} else {
let hit: u64 = rt::bytes::find_byte(line, i.wrapping_add(1), n, b'_');
if hit < n && (hit.wrapping_add(1) >= n || !is_ident_cont(line[hit.wrapping_add(1) as usize])) {
lx_gap(spans, i);
push_span(spans, hit.wrapping_add(1), TokenKind::Attribute);
i = hit.wrapping_add(1);
} else {
i = i.wrapping_add(1);
}
}
} else if b == b'[' || (b == b'!' && i.wrapping_add(1) < n && line[i.wrapping_add(1) as usize] == b'[') {
let end: u64 = lx_inline_link(line, i, &mut next_close);
if end > i {
lx_gap(spans, i);
push_span(spans, end, TokenKind::Link);
i = end;
} else {
i = i.wrapping_add(1);
}
} else if b == b'\\' && i.wrapping_add(1) < n {
lx_gap(spans, i);
push_span(spans, i.wrapping_add(2), TokenKind::Escape);
i = i.wrapping_add(2);
} else {
i = i.wrapping_add(1);
}
}
push_span(spans, n, TokenKind::Plain);
}

// ---------------------------------------------------------------------------
// Dockerfile
// ---------------------------------------------------------------------------
pub(crate) fn lx_docker_instr(line: &[u8], from: u64, to: u64) -> bool {
let slen: u64 = to.wrapping_sub(from);
if slen < 2 || slen > 11 || from > line.len() as u64 || slen > (line.len() as u64).wrapping_sub(from) {
return false;
}
let mut buf: [u8; 16] = [0u8; 16];
kw_to_upper16(line, from, slen, &mut buf);
match slen {
2 => slice_eq_b(&buf, 0, 2, b"AS"),
3 => kw_tag_3(&buf, 0, b"ADDKARGKCMDKENVKRUNK") != 0,
4 => kw_tag_4(&buf, 0, b"COPYKFROMKUSERK") != 0,
5 => kw_tag_n(&buf, 0, 5, b"LABELKSHELLK") != 0,
6 => kw_tag_n(&buf, 0, 6, b"EXPOSEKVOLUMEK") != 0,
7 => kw_tag_n(&buf, 0, 7, b"ONBUILDKWORKDIRK") != 0,
10 => kw_tag_n(&buf, 0, 10, b"ENTRYPOINTKMAINTAINERKSTOPSIGNALK") != 0,
11 => slice_eq_b(&buf, 0, 11, b"HEALTHCHECK"),
_ => false,
}
}

pub(crate) fn lx_docker_var_end(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
if at + 1 >= n {
return at + 1;
}
if line[(at + 1) as usize] == b'{' {
let hit: u64 = rt::bytes::find_byte(line, at + 2, n, b'}');
if hit < n {
return hit + 1;
}
return n;
}
let e: u64 = scan_ident(line, at + 1);
if e > at + 1 {
return e;
}
at + 1
}

pub(crate) fn lx_scan_flag(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n && !is_space(line[i as usize]) {
i += 1;
}
i
}

pub(crate) fn lex_dockerfile_line(line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>) {
let n: u64 = line.len() as u64;
let ind: u64 = scan_hspace(line, 0);
if ind < n && line[ind as usize] == b'#' {
lx_gap(spans, ind);
push_span(spans, n, TokenKind::Comment);
return;
}
let mut i: u64 = 0;
let mut bol: bool = true;
while i < n {
let b: u8 = line[i as usize];
if is_space(b) {
i += 1;
} else if bol && is_alpha(b) {
let e: u64 = scan_ident(line, i);
lx_gap(spans, i);
if lx_docker_instr(line, i, e) {
push_span(spans, e, TokenKind::Keyword);
} else {
push_span(spans, e, TokenKind::Plain);
}
i = e;
bol = false;
} else if b == b'$' {
lx_gap(spans, i);
let e: u64 = lx_docker_var_end(line, i);
push_span(spans, e, TokenKind::Variable);
i = e;
} else if b == b'-' && i + 1 < n && line[(i + 1) as usize] == b'-' && (i == 0 || is_space(line[(i - 1) as usize])) {
lx_gap(spans, i);
let e: u64 = lx_scan_flag(line, i);
push_span(spans, e, TokenKind::Property);
i = e;
} else if b == b'"' || b == b'\'' {
lx_gap(spans, i);
i = lex_quoted_string(line, i, b, spans, true);
} else if b == b'#' {
lx_gap(spans, i);
if i == 0 || is_space(line[(i - 1) as usize]) {
push_span(spans, n, TokenKind::Comment);
} else {
push_span(spans, n, TokenKind::Plain);
}
i = n;
} else if b == b'&' || b == b'|' || b == b';' {
lx_gap(spans, i);
let e: u64 = if i + 1 < n && line[(i + 1) as usize] == b {
i + 2
} else {
i + 1
};
push_span(spans, e, TokenKind::Operator);
i = e;
} else if b == b'=' || b == b'\\' {
lx_gap(spans, i);
push_span(spans, i + 1, TokenKind::Operator);
i += 1;
} else if is_digit(b) {
lx_gap(spans, i);
i = lx_scan_digits(line, i);
push_span(spans, i, TokenKind::Number);
} else if is_ident_start(b) {
let e: u64 = scan_ident(line, i);
lx_gap(spans, i);
push_span(spans, e, TokenKind::Plain);
i = e;
} else {
i += 1;
}
}
push_span(spans, n, TokenKind::Plain);
}

// ---------------------------------------------------------------------------
// Diff
// ---------------------------------------------------------------------------
pub(crate) fn lex_diff_line(line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>) {
let n: u64 = line.len() as u64;
if n == 0 {
return;
}
if slice_starts_with(line, 0, "+++ ") || slice_starts_with(line, 0, "--- ") {
push_span(spans, n, TokenKind::Tag);
} else if slice_starts_with(line, 0, "@@") {
push_span(spans, n, TokenKind::DiffHunk);
} else if slice_starts_with(line, 0, "diff ") || slice_starts_with(line, 0, "index ") {
push_span(spans, n, TokenKind::Tag);
} else if slice_starts_with(line, 0, "new file mode ") || slice_starts_with(line, 0, "deleted file mode ") {
push_span(spans, n, TokenKind::Tag);
} else if slice_starts_with(line, 0, "old mode ") || slice_starts_with(line, 0, "new mode ") {
push_span(spans, n, TokenKind::Tag);
} else if slice_starts_with(line, 0, "similarity index ") || slice_starts_with(line, 0, "dissimilarity index ") {
push_span(spans, n, TokenKind::Tag);
} else if slice_starts_with(line, 0, "rename from ") || slice_starts_with(line, 0, "rename to ") {
push_span(spans, n, TokenKind::Tag);
} else if slice_starts_with(line, 0, "copy from ") || slice_starts_with(line, 0, "copy to ") {
push_span(spans, n, TokenKind::Tag);
} else if slice_starts_with(line, 0, "Binary files ") {
push_span(spans, n, TokenKind::Tag);
} else if line[0] == b'+' {
push_span(spans, n, TokenKind::DiffAdd);
} else if line[0] == b'-' {
push_span(spans, n, TokenKind::DiffDel);
} else {
push_span(spans, n, TokenKind::Plain);
}
}

// ---------------------------------------------------------------------------
// INI
// ---------------------------------------------------------------------------
pub(crate) fn lx_ini_find_eq(line: &[u8], from: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = from;
while i < n {
let b: u8 = line[i as usize];
if b == b'#' || b == b';' {
return n;
} else if b == b'"' || b == b'\'' {
i = lx_find_quote_end(line, i, b);
} else if b == b'=' {
return i;
} else {
i += 1;
}
}
n
}

pub(crate) fn lx_ini_const(line: &[u8], from: u64, to: u64) -> bool {
if slice_eq_ci(line, from, to, "true") {
return true;
}
if slice_eq_ci(line, from, to, "false") {
return true;
}
if slice_eq_ci(line, from, to, "yes") {
return true;
}
if slice_eq_ci(line, from, to, "no") {
return true;
}
if slice_eq_ci(line, from, to, "on") {
return true;
}
if slice_eq_ci(line, from, to, "off") {
return true;
}
false
}

pub(crate) fn lex_ini_line(line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>) {
let n: u64 = line.len() as u64;
let ind: u64 = scan_hspace(line, 0);
if ind < n && (line[ind as usize] == b'#' || line[ind as usize] == b';') {
lx_gap(spans, ind);
push_span(spans, n, TokenKind::Comment);
return;
}
let mut i: u64 = 0;
if ind < n && line[ind as usize] == b'[' {
let hit: u64 = rt::bytes::find_byte(line, ind + 1, n, b']');
let e: u64 = if hit < n {
hit + 1
} else {
n
};
lx_gap(spans, ind);
push_span(spans, e, TokenKind::Tag);
i = e;
} else if ind < n {
let eq: u64 = lx_ini_find_eq(line, ind);
if eq < n {
let ke: u64 = lx_trim_end(line, ind, eq);
lx_gap(spans, ind);
push_span(spans, ke, TokenKind::Property);
i = eq;
}
}
while i < n {
let b: u8 = line[i as usize];
if is_space(b) {
i += 1;
} else if b == b'#' || b == b';' {
lx_gap(spans, i);
if i == 0 || is_space(line[(i - 1) as usize]) {
push_span(spans, n, TokenKind::Comment);
} else {
push_span(spans, n, TokenKind::Plain);
}
i = n;
} else if b == b'=' || b == b':' {
lx_gap(spans, i);
push_span(spans, i + 1, TokenKind::Operator);
i += 1;
} else if b == b'"' || b == b'\'' {
lx_gap(spans, i);
i = lex_quoted_string(line, i, b, spans, true);
} else if is_digit(b) || ((b == b'-' || b == b'+') && i + 1 < n && is_digit(line[(i + 1) as usize])) {
lx_gap(spans, i);
i = scan_number(line, i);
push_span(spans, i, TokenKind::Number);
} else if is_ident_start(b) {
let e: u64 = scan_ident(line, i);
lx_gap(spans, i);
if lx_ini_const(line, i, e) {
push_span(spans, e, TokenKind::Constant);
} else {
push_span(spans, e, TokenKind::Plain);
}
i = e;
} else {
i += 1;
}
}
push_span(spans, n, TokenKind::Plain);
}
