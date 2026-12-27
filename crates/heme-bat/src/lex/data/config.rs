//! `apps/bbat/lex/data/config.blood`.
use crate::*;

// ---------------------------------------------------------------------------
// JSON
// ---------------------------------------------------------------------------
pub(crate) fn lx_scan_json_number(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
if i < n && line[i as usize] == b'-' {
i += 1;
}
while i < n && is_digit(line[i as usize]) {
i += 1;
}
if i < n && line[i as usize] == b'.' {
i += 1;
while i < n && is_digit(line[i as usize]) {
i += 1;
}
}
if i < n && (line[i as usize] == b'e' || line[i as usize] == b'E') {
let mut j: u64 = i + 1;
if j < n && (line[j as usize] == b'+' || line[j as usize] == b'-') {
j += 1;
}
if j < n && is_digit(line[j as usize]) {
i = j + 1;
while i < n && is_digit(line[i as usize]) {
i += 1;
}
}
}
i
}

#[inline(always)]
pub(crate) fn lx_json_const(line: &[u8], from: u64, to: u64) -> bool {
slice_eq_b(line, from, to, b"true") || slice_eq_b(line, from, to, b"false") || slice_eq_b(line, from, to, b"null")
}

pub(crate) fn lex_json_line(line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>) {
let n: u64 = line.len() as u64;
let mut i: u64 = 0;
let mut gap: bool = false;
while i < n {
let b: u8 = line[i as usize];
if b == b'"' {
if gap {
push_span(spans, i, TokenKind::Plain);
gap = false;
}
let mut j: u64 = i.wrapping_add(1);
let mut send: u64 = n;
let mut esc: bool = false;
let lim: u64 = if n.wrapping_sub(j) < 24 {
n
} else {
j.wrapping_add(24)
};
while j < lim {
let c: u8 = line[j as usize];
if c == b'"' {
send = j.wrapping_add(1);
break;
}
if c == b'\\' {
esc = true;
break;
}
j = j.wrapping_add(1);
}
if send == n && !esc && j < n {
let hit: u64 = rt::bytes::find_byte2(line, j, n, b'"', b'\\');
if hit < n {
if line[hit as usize] == b'"' {
send = hit.wrapping_add(1);
} else {
esc = true;
}
}
}
if esc {
let (se, _): (u64, bool) = scan_quoted(line, i, b'"', spans, false, QuoteStyle::Escaped);
send = se;
}
let is_key: bool = if send < n {
let nb: u8 = line[send as usize];
if nb == b':' {
true
} else if nb == b',' || nb == b'}' || nb == b']' {
false
} else {
let after: u64 = scan_hspace(line, send);
after < n && line[after as usize] == b':'
}
} else {
false
};
if is_key {
push_span(spans, send, TokenKind::Property);
i = send;
} else if esc {
i = lex_quoted_string(line, i, b'"', spans, true);
} else {
push_span(spans, send, TokenKind::StringLit);
i = send;
}
} else if b == b':' || b == b',' || b == b'{' || b == b'}' || b == b'[' || b == b']' {
if gap {
push_span(spans, i, TokenKind::Plain);
gap = false;
}
push_span(spans, i.wrapping_add(1), TokenKind::Punctuation);
i = i.wrapping_add(1);
} else if b == b' ' || b == b'\t' {
i = scan_hspace(line, i.wrapping_add(1));
gap = true;
} else if b == b'-' || is_digit(b) {
if gap {
push_span(spans, i, TokenKind::Plain);
gap = false;
}
i = lx_scan_json_number(line, i);
push_span(spans, i, TokenKind::Number);
} else if is_ident_start(b) {
let e: u64 = scan_ident(line, i.wrapping_add(1));
if gap {
push_span(spans, i, TokenKind::Plain);
gap = false;
}
if lx_json_const(line, i, e) {
push_span(spans, e, TokenKind::Constant);
} else {
push_span(spans, e, TokenKind::Plain);
}
i = e;
} else {
i = i.wrapping_add(1);
gap = true;
}
}
if gap {
push_span(spans, n, TokenKind::Plain);
}
}

// ---------------------------------------------------------------------------
// YAML
// ---------------------------------------------------------------------------
/// A block header has at most one chomping sign and one nonzero indent, in either order.
pub(crate) fn lx_yaml_ind_end(line: &[u8], from: u64) -> u64 {
let n = line.len() as u64;
let mut j = from;
let sign = j < n && (line[j as usize] == b'+' || line[j as usize] == b'-');
if sign {
j += 1;
}
if j < n && line[j as usize] >= b'1' && line[j as usize] <= b'9' {
j += 1;
}
if !sign && j < n && (line[j as usize] == b'+' || line[j as usize] == b'-') {
j += 1;
}
j
}

pub(crate) const YAML_PLAIN_STOP_LO: u64 = 0x440014E700003E00;

pub(crate) const YAML_PLAIN_STOP_HI: u64 = 0x3800000128000001;

#[inline(always)]
pub(crate) fn lx_scan_plain(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n {
let b: u8 = line[i as usize];
if b < 64 {
if (YAML_PLAIN_STOP_LO.wrapping_shr(b as u64 as u32) & 1) != 0 {
return i;
}
} else if b < 128 {
if (YAML_PLAIN_STOP_HI.wrapping_shr(b.wrapping_sub(64) as u64 as u32) & 1) != 0 {
return i;
}
}
i = i.wrapping_add(1);
}
i
}

pub(crate) fn lx_scan_tag(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n && !is_space(line[i as usize]) && line[i as usize] != b',' && line[i as usize] != b'[' && line[i as usize] != b']' && line[i as usize] != b'{' && line[i as usize] != b'}' {
i += 1;
}
i
}

#[inline(always)]
pub(crate) fn lx_yaml_const(line: &[u8], from: u64, to: u64) -> bool {
let slen: u64 = to.wrapping_sub(from);
if slen < 2 || slen > 5 || from > line.len() as u64 || slen > (line.len() as u64).wrapping_sub(from) {
return false;
}
let mut buf: [u8; 16] = [0u8; 16];
kw_to_upper16(line, from, slen, &mut buf);
match slen {
2 => kw_tag_2(&buf, 0, b"NOKONK") != 0,
3 => kw_tag_3(&buf, 0, b"NILKOFFKYESK") != 0,
4 => kw_tag_4(&buf, 0, b"NULLKTRUEK") != 0,
5 => slice_eq_b(&buf, 0, 5, b"FALSE"),
_ => false,
}
}

pub(crate) fn lx_yaml_numberish(line: &[u8], from: u64, to: u64) -> bool {
let mut has_digit: bool = false;
let mut i: u64 = from;
while i < to {
let b: u8 = line[i as usize];
if is_digit(b) {
has_digit = true;
} else if b == b'_' || b == b'.' || b == b':' || b == b'-' || b == b'+' || b == b'e' || b == b'E' || b == b'T' || b == b'Z' || b == b't' || b == b'z' || b == b'x' || b == b'X' || b == b'o' || b == b'O' || b == b'b' || b == b'B' || (b >= b'a' && b <= b'f') || (b >= b'A' && b <= b'F') {} else {
return false;
}
i += 1;
}
has_digit
}

pub(crate) fn lx_yaml_plain_kind(line: &[u8], from: u64, to: u64) -> TokenKind {
if to <= from {
return TokenKind::Plain;
}
if lx_yaml_const(line, from, to) {
return TokenKind::Constant;
}
let b: u8 = line[from as usize];
let numeric_start: bool = is_digit(b) || ((b == b'-' || b == b'+' || b == b'.') && from + 1 < to && is_digit(line[(from + 1) as usize]));
if numeric_start && lx_yaml_numberish(line, from, to) {
return TokenKind::Number;
}
TokenKind::Plain
}

pub(crate) fn lex_yaml_line(line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) {
let n: u64 = line.len() as u64;
let first_indent: u64 = scan_hspace(line, 0);
if state.mode == LexMode::YamlScalar {
if first_indent >= n || first_indent > state.depth as u64 {
emit_span(spans, n, TokenKind::StringLit, emit);
return;
}
*state = lex_state_normal();
}
let mut i: u64 = 0;
let mut bol: bool = true;
let mut value_start = true;
while i < n {
let b: u8 = line[i as usize];
if is_space(b) {
i = i.wrapping_add(1);
continue;
}
emit_span(spans, i, TokenKind::Plain, emit);
let can_open = value_start;
value_start = false;
if b == b'#' && (i == 0 || is_space(line[i.wrapping_sub(1) as usize])) {
emit_span(spans, n, TokenKind::Comment, emit);
return;
} else if bol && i.wrapping_add(3) <= n && (b == b'-' || b == b'.') && line[i.wrapping_add(1) as usize] == b && line[i.wrapping_add(2) as usize] == b && (i.wrapping_add(3) >= n || is_space(line[i.wrapping_add(3) as usize])) {
emit_span(spans, i.wrapping_add(3), TokenKind::Tag, emit);
value_start = b == b'-';
i = i.wrapping_add(3);
bol = false;
} else if can_open && (b == b'-' || b == b'?') && (i.wrapping_add(1) >= n || is_space(line[i.wrapping_add(1) as usize])) {
emit_span(spans, i.wrapping_add(1), TokenKind::Punctuation, emit);
value_start = true;
i = i.wrapping_add(1);
bol = false;
} else if can_open && (b == b'|' || b == b'>') {
let j: u64 = lx_yaml_ind_end(line, i.wrapping_add(1));
let k: u64 = scan_hspace(line, j);
if k >= n || (k > j && line[k as usize] == b'#') {
emit_span(spans, j, TokenKind::Punctuation, emit);
*state = lex_state_normal();
state.mode = LexMode::YamlScalar;
state.delim = b;
state.depth = lex_width(first_indent);
i = j;
bol = false;
} else {
i = i.wrapping_add(1);
}
} else if b == b'&' || b == b'*' {
value_start = can_open && b == b'&';
let e = lx_scan_tag(line, i.wrapping_add(1));
emit_span(spans, e, TokenKind::Variable, emit);
i = e;
bol = false;
} else if b == b'!' {
value_start = can_open;
let e: u64 = lx_scan_tag(line, i.wrapping_add(1));
emit_span(spans, e, TokenKind::Attribute, emit);
i = e;
bol = false;
} else if bol && b == b'%' {
emit_span(spans, n, TokenKind::Tag, emit);
i = n;
} else if b == b',' || b == b'[' || b == b']' || b == b'{' || b == b'}' {
emit_span(spans, i.wrapping_add(1), TokenKind::Punctuation, emit);
i = i.wrapping_add(1);
} else if b == b':' {
value_start = i.wrapping_add(1) < n && is_space(line[i.wrapping_add(1) as usize]);
emit_span(spans, i.wrapping_add(1), TokenKind::Punctuation, emit);
i = i.wrapping_add(1);
bol = false;
} else if b == b'~' && (i.wrapping_add(1) >= n || is_space(line[i.wrapping_add(1) as usize])) {
emit_span(spans, i.wrapping_add(1), TokenKind::Constant, emit);
i = i.wrapping_add(1);
bol = false;
} else {
let (end, escaped) = if b == b'"' {
scan_quoted(line, i, b, spans, false, QuoteStyle::Escaped)
} else if b == b'\'' {
(lx_find_quote_end(line, i, b), false)
} else {
(lx_scan_plain(line, i), false)
};
let e = if end > i {
end
} else {
i.wrapping_add(1)
};
let after = scan_hspace(line, e);
if after < n && line[after as usize] == b':' && (after.wrapping_add(1) >= n || is_space(line[after.wrapping_add(1) as usize])) {
emit_span(spans, e, TokenKind::Property, emit);
emit_span(spans, after, TokenKind::Plain, emit);
emit_span(spans, after.wrapping_add(1), TokenKind::Punctuation, emit);
value_start = true;
i = after.wrapping_add(1);
} else if emit && escaped {
i = lex_quoted_string(line, i, b, spans, true);
} else {
if emit {
let kind: TokenKind = if b == b'"' || b == b'\'' {
TokenKind::StringLit
} else {
lx_yaml_plain_kind(line, i, e)
};
push_span(spans, e, kind);
}
i = e;
}
bol = false;
}
}
emit_span(spans, n, TokenKind::Plain, emit);
}

// ---------------------------------------------------------------------------
// TOML
// ---------------------------------------------------------------------------
/// A TOML literal ends at the first apostrophe, even beside another apostrophe or a backslash.
pub(crate) fn toml_literal_end(line: &[u8], at: u64) -> u64 {
let hit = rt::bytes::find_byte(line, at + 1, line.len() as u64, b'\'');
if hit < line.len() as u64 {
hit + 1
} else {
hit
}
}

pub(crate) fn lx_toml_find_eq(line: &[u8], from: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = from;
while i < n {
let b: u8 = line[i as usize];
if b == b'\'' {
i = toml_literal_end(line, i);
} else if b == b'"' {
i = lx_find_quote_end(line, i, b);
} else if b == b'=' {
return i;
} else if b == b'#' {
return n;
} else {
i += 1;
}
}
n
}

pub(crate) fn lx_toml_header_end(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let dbl: bool = at + 1 < n && line[(at + 1) as usize] == b'[';
let off: u64 = if dbl {
2
} else {
1
};
let i: u64 = at + off;
if dbl {
let hit: u64 = lx_find_pair(line, i, b']', b']');
if hit < n {
return hit + 2;
}
return n;
}
let hit: u64 = rt::bytes::find_byte(line, i, n, b']');
if hit < n {
return hit + 1;
}
n
}

#[inline(always)]
pub(crate) fn lx_toml_bool(line: &[u8], from: u64, to: u64) -> bool {
slice_eq_b(line, from, to, b"true") || slice_eq_b(line, from, to, b"false")
}

#[inline(always)]
pub(crate) fn lx_toml_word_num(line: &[u8], from: u64, to: u64) -> bool {
slice_eq_b(line, from, to, b"inf") || slice_eq_b(line, from, to, b"nan")
}

pub(crate) fn lx_scan_toml_number(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
if i < n && (line[i as usize] == b'+' || line[i as usize] == b'-') {
i += 1;
}
if i + 1 < n && line[i as usize] == b'0' && (line[(i + 1) as usize] == b'x' || line[(i + 1) as usize] == b'o' || line[(i + 1) as usize] == b'b') {
i += 2;
while i < n && (is_hex(line[i as usize]) || line[i as usize] == b'_') {
i += 1;
}
return i;
}
while i < n {
let c: u8 = line[i as usize];
if is_digit(c) || c == b'_' || c == b'.' || c == b':' || c == b'-' || c == b'+' {
i += 1;
} else if c == b'T' || c == b'Z' || c == b't' || c == b'z' || c == b'e' || c == b'E' {
i += 1;
} else {
break;
}
}
i
}

pub(crate) fn lex_toml_line(line: &[u8], state: &mut LexState, spans: &mut Vec<TokenSpan>, emit: bool) {
let n: u64 = line.len() as u64;
let ind: u64 = scan_hspace(line, 0);
let mut i: u64 = 0;
let mut bol: bool = true;
if state.mode == LexMode::TripleString {
let q: u8 = state.delim;
let hit: u64 = lx_find_triple(line, 0, q);
if hit >= n {
emit_span(spans, n, TokenKind::StringLit, emit);
return;
}
emit_span(spans, hit + 3, TokenKind::StringLit, emit);
*state = lex_state_normal();
i = hit + 3;
bol = false;
}
if bol {
if ind < n && line[ind as usize] == b'[' {
let e: u64 = lx_toml_header_end(line, ind);
emit_span(spans, ind, TokenKind::Plain, emit);
emit_span(spans, e, TokenKind::Tag, emit);
i = e;
} else if ind < n && line[ind as usize] == b'#' {
emit_span(spans, ind, TokenKind::Plain, emit);
emit_span(spans, n, TokenKind::Comment, emit);
return;
} else if ind < n {
let eq: u64 = lx_toml_find_eq(line, ind);
if eq < n {
let ke: u64 = lx_trim_end(line, ind, eq);
emit_span(spans, ind, TokenKind::Plain, emit);
emit_span(spans, ke, TokenKind::Property, emit);
i = eq;
}
}
}
while i < n {
let b: u8 = line[i as usize];
if is_space(b) {
i += 1;
} else if b == b'#' {
emit_span(spans, i, TokenKind::Plain, emit);
if i == 0 || is_space(line[(i - 1) as usize]) {
emit_span(spans, n, TokenKind::Comment, emit);
} else {
emit_span(spans, n, TokenKind::Plain, emit);
}
i = n;
} else if b == b'"' || b == b'\'' {
let triple: bool = i + 2 < n && line[(i + 1) as usize] == b && line[(i + 2) as usize] == b;
if triple {
emit_span(spans, i, TokenKind::Plain, emit);
let hit: u64 = lx_find_triple(line, i + 3, b);
if hit >= n {
emit_span(spans, n, TokenKind::StringLit, emit);
*state = lex_state_normal();
state.mode = LexMode::TripleString;
state.delim = b;
return;
}
emit_span(spans, hit + 3, TokenKind::StringLit, emit);
i = hit + 3;
} else if b == b'\'' {
emit_span(spans, i, TokenKind::Plain, emit);
let e = toml_literal_end(line, i);
emit_span(spans, e, TokenKind::StringLit, emit);
i = e;
} else {
emit_span(spans, i, TokenKind::Plain, emit);
i = lex_quoted_string(line, i, b, spans, emit);
}
} else if b == b'[' || b == b']' || b == b'{' || b == b'}' || b == b',' || b == b'.' {
emit_span(spans, i, TokenKind::Plain, emit);
emit_span(spans, i + 1, TokenKind::Punctuation, emit);
i += 1;
} else if b == b'=' {
emit_span(spans, i, TokenKind::Plain, emit);
emit_span(spans, i + 1, TokenKind::Operator, emit);
i += 1;
} else if is_ident_start(b) {
let e: u64 = scan_ident(line, i);
let after: u64 = scan_hspace(line, e);
emit_span(spans, i, TokenKind::Plain, emit);
if after < n && line[after as usize] == b'=' {
emit_span(spans, e, TokenKind::Property, emit);
} else if lx_toml_bool(line, i, e) {
emit_span(spans, e, TokenKind::Constant, emit);
} else if lx_toml_word_num(line, i, e) {
emit_span(spans, e, TokenKind::Number, emit);
} else {
emit_span(spans, e, TokenKind::Plain, emit);
}
i = e;
} else if b == b'+' || b == b'-' || is_digit(b) {
emit_span(spans, i, TokenKind::Plain, emit);
i = lx_scan_toml_number(line, i);
emit_span(spans, i, TokenKind::Number, emit);
} else {
i += 1;
}
}
emit_span(spans, n, TokenKind::Plain, emit);
}
