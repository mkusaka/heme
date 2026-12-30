//! `apps/bbat/lut.blood`.
use crate::*;

pub const CC_ALPHA: u8 = 1;

pub const CC_DIGIT: u8 = 2;

pub const CC_HEX: u8 = 4;

pub const CC_IDENT_START: u8 = 8;

pub const CC_IDENT_CONT: u8 = 16;

pub const CC_SPACE: u8 = 32;

pub const CC_UPPER: u8 = 64;

pub const CC_NON_ASCII: u8 = 128;

// 256-byte branchless character classification lookup table stored directly in .rodata.
// Bit masks:
//   1 = alpha, 2 = digit, 4 = hex, 8 = ident_start ([A-Za-z_]),
//   16 = ident_cont ([A-Za-z0-9_]), 32 = horiz/vert space, 64 = upper.
pub(crate) const CHAR_CLASS: [u8; 256] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 32, 32, 32, 32, 32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 0, 0, 0, 0, 0, 0, 0, 93, 93, 93, 93, 93, 93, 89, 89, 89, 89, 89, 89, 89, 89, 89, 89, 89, 89, 89, 89, 89, 89, 89, 89, 89, 89, 0, 0, 0, 0, 24, 0, 29, 29, 29, 29, 29, 29, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 0, 0, 0, 0, 0, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128, 128];

#[inline(always)]
pub fn char_class(b: u8) -> u8 {
CHAR_CLASS[b as u64 as usize]
}

#[inline(always)]
pub fn is_alpha(b: u8) -> bool {
(CHAR_CLASS[b as u64 as usize] & CC_ALPHA) != 0
}

#[inline(always)]
pub fn is_digit(b: u8) -> bool {
(CHAR_CLASS[b as u64 as usize] & CC_DIGIT) != 0
}

#[inline(always)]
pub fn is_hex(b: u8) -> bool {
(CHAR_CLASS[b as u64 as usize] & CC_HEX) != 0
}

#[inline(always)]
pub fn is_ident_start(b: u8) -> bool {
(CHAR_CLASS[b as u64 as usize] & CC_IDENT_START) != 0
}

#[inline(always)]
pub fn is_ident_cont(b: u8) -> bool {
(CHAR_CLASS[b as u64 as usize] & CC_IDENT_CONT) != 0
}

#[inline(always)]
pub fn is_word_cont(b: u8) -> bool {
(CHAR_CLASS[b as u64 as usize] & (CC_IDENT_CONT | CC_NON_ASCII)) != 0
}

#[inline(always)]
pub fn is_space(b: u8) -> bool {
(CHAR_CLASS[b as u64 as usize] & CC_SPACE) != 0
}

#[inline(always)]
pub(crate) fn is_upper(b: u8) -> bool {
(CHAR_CLASS[b as u64 as usize] & CC_UPPER) != 0
}

/// Compare `line[from..to]` against a literal `str` without allocating.
#[inline(always)]
pub fn slice_eq_str(line: &[u8], from: u64, to: u64, lit: &str) -> bool {
let lb = lit.as_bytes();
let n: u64 = lb.len() as u64;
to.wrapping_sub(from) == n && (n == 0 || (line[from as usize] == lb[0] && (n == 1 || rt::bytes::eq(&line[from as usize..to as usize], lb))))
}

/// Case-insensitive ASCII comparison of `line[from..to]` against `lit`.
#[inline(always)]
pub fn slice_eq_ci(line: &[u8], from: u64, to: u64, lit: &str) -> bool {
let lb = lit.as_bytes();
let n: u64 = lb.len() as u64;
if to.wrapping_sub(from) != n {
return false;
}
if n == 0 {
return true;
}
let a: u8 = line[from as usize];
let b: u8 = lb[0];
if a != b {
let la: u8 = a | 0x20;
if la != (b | 0x20) || la < b'a' || la > b'z' {
return false;
}
}
rt::bytes::eq_ignore_ascii_case(line, from, to, lit)
}

/// Check whether `line[from..]` starts with `lit`.
#[inline]
pub fn slice_starts_with(line: &[u8], from: u64, lit: &str) -> bool {
let lb = lit.as_bytes();
from <= line.len() as u64 && (&line[from as usize..line.len()]).starts_with(lb)
}

/// Bitmask of the six ASCII punctuation bytes below 64: `( ) , . : ;`.
pub(crate) const PUNCT10_LO: u64 = 0x0C00530000000000;

/// Branchless membership test for the ten single-byte punctuation chars `( ) , . : ; [ ] { }`.
#[inline(always)]
pub(crate) fn is_ascii_punct10(b: u8) -> bool {
if b < 64 {
(PUNCT10_LO.wrapping_shr(b as u64 as u32) & 1) != 0
} else {
let lo: u8 = b | 0x20;
lo == b'{' || lo == b'}'
}
}

/// Compare `line[from..to]` against a constant byte slice without materializing a `str`.
/// Caller ensures `from <= to <= line.len()`.
#[inline(always)]
pub(crate) fn slice_eq_b(line: &[u8], from: u64, to: u64, lb: &[u8]) -> bool {
let n: u64 = lb.len() as u64;
if to.wrapping_sub(from) != n {
return false;
}
if n == 0 {
return true;
}
if n == 1 {
return line[from as usize] == lb[0];
}
if n == 2 {
return load_u16_le(line, from) == load_u16_le(lb, 0);
}
if n == 3 {
return load_u16_le(line, from) == load_u16_le(lb, 0) && line[from.wrapping_add(2) as usize] == lb[2];
}
if n == 4 {
return load_u32_le(line, from) == load_u32_le(lb, 0);
}
if n <= 8 {
let off: u64 = n.wrapping_sub(4);
return load_u32_le(line, from) == load_u32_le(lb, 0) && load_u32_le(line, from.wrapping_add(off)) == load_u32_le(lb, off);
}
if n <= 16 {
let off: u64 = n.wrapping_sub(8);
return load_u64_le(line, from) == load_u64_le(lb, 0) && load_u64_le(line, from.wrapping_add(off)) == load_u64_le(lb, off);
}
rt::bytes::eq(&line[from as usize..to as usize], lb)
}

/// Check whether `line[from..]` starts with `lb` without materializing a `str`.
#[inline(always)]
pub(crate) fn slice_starts_b(line: &[u8], from: u64, lb: &[u8]) -> bool {
let n: u64 = lb.len() as u64;
from <= line.len() as u64 && n <= (line.len() as u64).wrapping_sub(from) && slice_eq_b(line, from, from.wrapping_add(n), lb)
}

/// Decode a standard single-byte keyword table tag into a `TokenKind`.
#[inline(always)]
pub(crate) fn kw_tag_kind(tag: u8) -> TokenKind {
match tag {
b'K' => TokenKind::Keyword,
b'C' => TokenKind::Control,
b'T' => TokenKind::TypeName,
b'V' => TokenKind::Constant,
b'S' => TokenKind::Variable,
b'O' => TokenKind::Operator,
b'F' => TokenKind::Function,
_ => TokenKind::Plain,
}
}

/// Match 2 bytes at `line[from..from + 2]` against a first-byte-sorted 3-byte-stride table.
#[inline(always)]
pub(crate) fn kw_tag_2(line: &[u8], from: u64, tbl: &[u8]) -> u8 {
let tlen: u64 = tbl.len() as u64;
if from > line.len() as u64 || 2 > (line.len() as u64).wrapping_sub(from) || tlen < 3 {
return 0;
}
let b0: u8 = line[from as usize];
if b0 < tbl[0] || b0 > tbl[tlen.wrapping_sub(3) as usize] {
return 0;
}
let key: u16 = load_u16_le(line, from);
let mut i: u64 = 0;
while i.wrapping_add(3) <= tlen {
let tb: u8 = tbl[i as usize];
if tb >= b0 {
if tb > b0 {
return 0;
}
if load_u16_le(tbl, i) == key {
return tbl[i.wrapping_add(2) as usize];
}
}
i = i.wrapping_add(3);
}
0
}

/// Match 3 bytes at `line[from..from + 3]` against a first-byte-sorted 4-byte-stride table.
#[inline(always)]
pub(crate) fn kw_tag_3(line: &[u8], from: u64, tbl: &[u8]) -> u8 {
let tlen: u64 = tbl.len() as u64;
if from > line.len() as u64 || 3 > (line.len() as u64).wrapping_sub(from) || tlen < 4 {
return 0;
}
let b0: u8 = line[from as usize];
if b0 < tbl[0] || b0 > tbl[tlen.wrapping_sub(4) as usize] {
return 0;
}
let key: u32 = load_u16_le(line, from) as u32 | ((line[from.wrapping_add(2) as usize] as u32) << 16);
let mut i: u64 = 0;
while i.wrapping_add(4) <= tlen {
let w: u32 = load_u32_le(tbl, i);
if (w & 0x00FF_FFFF) == key {
return (w >> 24) as u8;
}
if (w & 0xFF) > b0 as u32 {
return 0;
}
i = i.wrapping_add(4);
}
0
}

/// Match 4 bytes at `line[from..from + 4]` against a first-byte-sorted 5-byte-stride table.
#[inline(always)]
pub(crate) fn kw_tag_4(line: &[u8], from: u64, tbl: &[u8]) -> u8 {
let tlen: u64 = tbl.len() as u64;
if from > line.len() as u64 || 4 > (line.len() as u64).wrapping_sub(from) || tlen < 5 {
return 0;
}
let b0: u8 = line[from as usize];
if b0 < tbl[0] || b0 > tbl[tlen.wrapping_sub(5) as usize] {
return 0;
}
let key: u32 = load_u32_le(line, from);
let mut i: u64 = 0;
while i.wrapping_add(5) <= tlen {
let tb: u8 = tbl[i as usize];
if tb >= b0 {
if tb > b0 {
return 0;
}
if load_u32_le(tbl, i) == key {
return tbl[i.wrapping_add(4) as usize];
}
}
i = i.wrapping_add(5);
}
0
}

/// Match `slen >= 5` bytes at `line[from..from + slen]` against a first-byte-sorted packed table
/// of `slen` keyword bytes plus 1 tag byte. Uses overlapping word loads when `slen <= 16`.
#[inline(always)]
pub(crate) fn kw_tag_n(line: &[u8], from: u64, slen: u64, tbl: &[u8]) -> u8 {
let stride: u64 = slen.wrapping_add(1);
let tlen: u64 = tbl.len() as u64;
if slen < 5 || from > line.len() as u64 || slen > (line.len() as u64).wrapping_sub(from) || tlen < stride {
return 0;
}
let b0: u8 = line[from as usize];
if b0 < tbl[0] || b0 > tbl[tlen.wrapping_sub(stride) as usize] {
return 0;
}
let mut i: u64 = 0;
if slen <= 8 {
let off: u64 = slen.wrapping_sub(4);
let k0: u32 = load_u32_le(line, from);
let k1: u32 = load_u32_le(line, from.wrapping_add(off));
while i.wrapping_add(stride) <= tlen {
let tb: u8 = tbl[i as usize];
if tb >= b0 {
if tb > b0 {
return 0;
}
if load_u32_le(tbl, i) == k0 && load_u32_le(tbl, i.wrapping_add(off)) == k1 {
return tbl[i.wrapping_add(slen) as usize];
}
}
i = i.wrapping_add(stride);
}
return 0;
}
let bl: u8 = line[from.wrapping_add(slen).wrapping_sub(1) as usize];
while i.wrapping_add(stride) <= tlen {
let tb: u8 = tbl[i as usize];
if tb >= b0 {
if tb > b0 {
return 0;
}
if tbl[i.wrapping_add(slen).wrapping_sub(1) as usize] == bl && slice_eq_b(line, from, from.wrapping_add(slen), &tbl[i as usize..i.wrapping_add(slen) as usize]) {
return tbl[i.wrapping_add(slen) as usize];
}
}
i = i.wrapping_add(stride);
}
0
}

/// Copy `slen <= 16` bytes from `line[from..]` into `buf`, folding ASCII `a..=z` to `A..=Z`.
#[inline(always)]
pub(crate) fn kw_to_upper16(line: &[u8], from: u64, slen: u64, buf: &mut [u8; 16]) {
let mut i: u64 = 0;
while i < slen {
let b: u8 = line[from.wrapping_add(i) as usize];
buf[i as usize] = if b.wrapping_sub(b'a') < 26 {
b.wrapping_sub(32)
} else {
b
};
i = i.wrapping_add(1);
}
}

/// Test whether ASCII identifier-start byte `b0` has its bit set in a mask anchored at `'A'`.
#[inline(always)]
pub(crate) fn kw_has_b0(mask: u64, b0: u8) -> bool {
let d: u8 = b0.wrapping_sub(b'A');
d < 64 && (mask.wrapping_shr(d as u64 as u32) & 1) != 0
}

/// Find `needle` in `data[pos..n]` using inline 32/16-byte SIMD without out-of-line call overhead.
#[inline(always)]
pub(crate) fn find_byte_fast(data: &[u8], pos: u64, n: u64, needle: u8) -> u64 {
let mut p: u64 = pos;
let v32 = U8x32::splat(needle);
while p.wrapping_add(32) <= n {
let m: u32 = U8x32::load(data, p as usize).eq(v32).bitmask();
if m != 0 {
return p.wrapping_add(m.trailing_zeros() as u32 as u64);
}
p = p.wrapping_add(32);
}
if p.wrapping_add(16) <= n {
let m: u32 = U8x16::load(data, p as usize).eq(U8x16::splat(needle)).bitmask();
if m != 0 {
return p.wrapping_add(m.trailing_zeros() as u32 as u64);
}
p = p.wrapping_add(16);
}
while p < n {
if data[p as usize] == needle {
return p;
}
p = p.wrapping_add(1);
}
n
}

/// Find the next `'\n'` in `data[pos..n]`.
#[inline(always)]
pub(crate) fn find_nl_fast(data: &[u8], pos: u64, n: u64) -> u64 {
find_byte_fast(data, pos, n, b'\n')
}

/// Fast inline decimal integer scan; delegates floats, underscores, radixes, and suffixes to `scan_number`.
#[inline(always)]
pub(crate) fn scan_dec_fast(src: &[u8], at: u64, n: u64) -> u64 {
let mut j: u64 = at.wrapping_add(1);
while j < n && is_digit(src[j as usize]) {
j = j.wrapping_add(1);
}
if j < n {
let c: u8 = src[j as usize];
if c == b'.' || c == b'_' || is_ident_cont(c) {
return scan_number(&src[..n as usize], at);
}
}
j
}

/// Scan an escape-free quoted literal starting at `i` (where `src[i] == q`) inside `src[0..n]`.
/// Returns the index just past the closing `q`, or `0` if an escape is seen or it does not close.
#[inline(always)]
pub(crate) fn scan_str_simple(src: &[u8], i: u64, n: u64, q: u8) -> u64 {
let mut j: u64 = i.wrapping_add(1);
while j < n {
let c: u8 = src[j as usize];
if c == q {
return j.wrapping_add(1);
}
if c == b'\\' {
return 0;
}
j = j.wrapping_add(1);
}
0
}

/// `true` when every byte in `src[0..n]` is printable ASCII (`0x20..=0x7E`).
#[inline(always)]
pub(crate) fn is_ascii_printable(src: &[u8], n: u64) -> bool {
let mut i: u64 = 0;
if n >= 32 {
let lo = U8x32::splat(0x20);
let span = U8x32::splat(0x5F);
while i.wrapping_add(32) <= n {
if (U8x32::load(src, i as usize) - lo).ge(span).any() {
return false;
}
i = i.wrapping_add(32);
}
if i < n && (U8x32::load(src, n.wrapping_sub(32) as usize) - lo).ge(span).any() {
return false;
}
return true;
}
while i < n {
if src[i as usize].wrapping_sub(0x20) >= 0x5F {
return false;
}
i = i.wrapping_add(1);
}
true
}

/// Compare whole comma-delimited entries without allocating a vector of names.
pub fn list_has_ci(list: &str, key: &[u8]) -> bool {
let mut at: u64 = 0;
while at < list.len() as u64 {
let end: u64 = rt::text::find_byte_in(list, at, list.len() as u64, b',');
if slice_eq_ci(key, 0, key.len() as u64, &list[at as usize..end as usize]) {
return true;
}
at = end + 1;
}
false
}

/// Scan an ASCII identifier starting at `at`, returning end index.
#[inline(always)]
pub fn scan_ident(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n && is_ident_cont(line[i as usize]) {
i = i.wrapping_add(1);
}
i
}

/// Scan horizontal whitespace (`' '` or `'\t'`) starting at `at`.
#[inline(always)]
pub fn scan_hspace(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
while i < n && (line[i as usize] == b' ' || line[i as usize] == b'\t') {
i = i.wrapping_add(1);
}
i
}

/// Check if an identifier `line[from..to]` is all SCREAMING_CASE (at least 2 chars, has upper, no lower).
#[inline(always)]
pub(crate) fn is_screaming_ident(line: &[u8], from: u64, to: u64) -> bool {
if to.wrapping_sub(from) < 2 {
return false;
}
let mut has_upper: bool = false;
let mut i: u64 = from;
while i < to {
let b: u8 = line[i as usize];
if b.wrapping_sub(b'a') < 26 {
return false;
}
if b.wrapping_sub(b'A') < 26 {
has_upper = true;
}
i = i.wrapping_add(1);
}
has_upper
}

/// Scan a numeric literal (optional +/- sign before a digit, decimal, hex 0x, bin 0b, oct 0o,
/// float with exponent, underscore sep, suffix).
pub fn scan_number(line: &[u8], at: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = at;
if i.wrapping_add(1) < n && (line[i as usize] == b'+' || line[i as usize] == b'-') && is_digit(line[i.wrapping_add(1) as usize]) {
i = i.wrapping_add(1);
}
if i.wrapping_add(1) < n && line[i as usize] == b'0' {
let p: u8 = line[i.wrapping_add(1) as usize];
if p == b'x' || p == b'X' {
i = i.wrapping_add(2);
while i < n && (is_hex(line[i as usize]) || line[i as usize] == b'_') {
i = i.wrapping_add(1);
}
while i < n && is_ident_cont(line[i as usize]) {
i = i.wrapping_add(1);
}
return i;
}
if p == b'b' || p == b'B' || p == b'o' || p == b'O' {
i = i.wrapping_add(2);
while i < n && (is_digit(line[i as usize]) || line[i as usize] == b'_') {
i = i.wrapping_add(1);
}
while i < n && is_ident_cont(line[i as usize]) {
i = i.wrapping_add(1);
}
return i;
}
}
while i < n && (is_digit(line[i as usize]) || line[i as usize] == b'_') {
i = i.wrapping_add(1);
}
if i.wrapping_add(1) < n && line[i as usize] == b'.' && is_digit(line[i.wrapping_add(1) as usize]) {
i = i.wrapping_add(1);
while i < n && (is_digit(line[i as usize]) || line[i as usize] == b'_') {
i = i.wrapping_add(1);
}
}
if i < n && (line[i as usize] == b'e' || line[i as usize] == b'E') {
let mut j: u64 = i.wrapping_add(1);
if j < n && (line[j as usize] == b'+' || line[j as usize] == b'-') {
j = j.wrapping_add(1);
}
if j < n && is_digit(line[j as usize]) {
i = j.wrapping_add(1);
while i < n && (is_digit(line[i as usize]) || line[i as usize] == b'_') {
i = i.wrapping_add(1);
}
}
}
while i < n && is_ident_cont(line[i as usize]) {
i = i.wrapping_add(1);
}
i
}

#[derive(Clone, Copy, Debug)]
pub enum QuoteStyle {
Escaped,
Literal,
}

/// Byte offset immediately after the UTF-8 scalar starting at `at` (or `at + 1` for an invalid
/// byte, clamped to `line.len()`), so single-character lexer steps do not split a scalar.
#[inline]
pub(crate) fn utf8_scalar_end(line: &[u8], at: u64) -> u64 {
let n = line.len() as u64;
if at >= n {
return n;
}
if line[at as usize] < 0x80 {
return at + 1;
}
at + render_decode_utf8(line, at).1
}

/// Return the end and whether we saw an escape. JSON and YAML can then color a key or
/// an escape-free value in one span. Markup declarations treat backslashes literally.
pub fn scan_quoted(line: &[u8], at: u64, q: u8, spans: &mut Vec<TokenSpan>, emit: bool, style: QuoteStyle) -> (u64, bool) {
let n = line.len() as u64;
let mut i = if at < n {
at.wrapping_add(1)
} else {
n
};
let mut escaped = false;
let esc_on: bool = matches!(style, QuoteStyle::Escaped);
while i < n {
let lim: u64 = if n.wrapping_sub(i) < 24 {
n
} else {
i.wrapping_add(24)
};
let mut hit: u64 = n;
let mut j: u64 = i;
while j < lim {
let c: u8 = line[j as usize];
if c == q || (esc_on && c == b'\\') {
hit = j;
break;
}
j = j.wrapping_add(1);
}
if hit >= n && j < n {
hit = if esc_on {
rt::bytes::find_byte2(line, j, n, q, b'\\')
} else {
rt::bytes::find_byte(line, j, n, q)
};
}
if hit >= n {
break;
}
if line[hit as usize] == q {
emit_span(spans, hit.wrapping_add(1), TokenKind::StringLit, emit);
return (hit.wrapping_add(1), escaped);
}
escaped = true;
emit_span(spans, hit, TokenKind::StringLit, emit);
i = utf8_scalar_end(line, hit.wrapping_add(1));
emit_span(spans, i, TokenKind::Escape, emit);
}
emit_span(spans, n, TokenKind::StringLit, emit);
(n, escaped)
}

#[inline]
pub fn lex_quoted_string(line: &[u8], at: u64, q: u8, spans: &mut Vec<TokenSpan>, emit: bool) -> u64 {
let (end, _) = scan_quoted(line, at, q, spans, emit, QuoteStyle::Escaped);
end
}

pub const FNV_OFFSET_32: u32 = rt::hash::FNV32_BASIS;

#[inline]
pub fn fnv1a_byte(h: u32, b: u8) -> u32 {
(h ^ b as u32).wrapping_mul(rt::hash::FNV32_PRIME)
}

/// FNV-1a 32-bit hash of a byte slice (used for heredoc delimiter matching in LexState.extra).
pub fn fnv1a_32(line: &[u8], from: u64, to: u64) -> u32 {
if from >= to {
return rt::hash::FNV32_BASIS;
}
rt::hash::fnv1a32(&line[from as usize..to as usize])
}

/// Classify an identifier followed by optional spaces + '(' as Function, TypeName, Constant, or Plain.
#[inline(always)]
pub fn classify_ident_fallback(line: &[u8], from: u64, to: u64) -> TokenKind {
let after: u64 = scan_hspace(line, to);
if after < line.len() as u64 && line[after as usize] == b'(' {
return TokenKind::Function;
}
let b0: u8 = line[from as usize];
if (b0 < b'a' || b0 > b'z') && is_screaming_ident(line, from, to) {
return TokenKind::Constant;
}
if is_upper(b0) {
return TokenKind::TypeName;
}
TokenKind::Plain
}
