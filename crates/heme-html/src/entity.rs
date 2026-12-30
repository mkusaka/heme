//! `pkg/html/entity.blood`.
use crate::*;

/// Length in bytes of the longest WHATWG named character reference
/// (`CounterClockwiseContourIntegral`), excluding `&` and `;`.
pub const MAX_ENTITY_NAME_LEN: u64 = 31;

/// Maximum UTF-8 byte length produced by any single WHATWG named character reference
/// (for dual-codepoint entries such as `NotSubset` and `nGt`).
pub const MAX_ENTITY_UTF8_LEN: u64 = 6;

/// Context in which HTML character references are decoded (WHATWG HTML §13.2.5.73).
/// In `Attribute`, a semicolon-less named reference immediately followed by `=` or an
/// ASCII alphanumeric character is left literal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeContext {
Data,
Attribute,
}
rt::shown_piece!(DecodeContext);
impl std::fmt::Display for DecodeContext {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
DecodeContext::Data => f.write_str("DecodeContext.Data"),
DecodeContext::Attribute => f.write_str("DecodeContext.Attribute"),
}
}
}

/// Compile-time-packed open-addressing table of WHATWG named character references.
/// Implementations are zero-sized and index their own `priv const` arrays directly so
/// codegen reads from `.rodata` without copying tables onto the stack, and callers that
/// only touch `SyntaxEntityTable` never link `FullEntityTable`.
pub trait EntityTable {
fn len(&self) -> u64;
fn bytes_len(&self) -> u64;
fn byte(&self, i: u64) -> u8;
fn offset(&self, i: u64) -> u64;
fn hash_shift(&self) -> u32;
fn hash_mask(&self) -> u64;
fn hash_entry(&self, slot: u64) -> u64;
fn no_semi_words_len(&self) -> u64;
fn no_semi_word(&self, word: u64) -> u64;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NamedEntityMatch {
Matched(u64),
/// Complete `&[A-Za-z][A-Za-z0-9]{0,30};` absent from the table and with no
/// `NO_SEMI_NAMES` prefix. Under `SyntaxEntityTable`, this is either an omitted
/// non-ASCII WHATWG entity or a literal `&name;`; under `FullEntityTable`, it is
/// always literal.
UnknownTerminated,
/// Guaranteed literal `&` under full WHATWG decoding.
Literal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnknownEntity {
/// Leave `UnknownTerminated` spans verbatim.
Literal,
/// Replace `UnknownTerminated` spans with `U+FFFD` for conservative CSS/JS sub-lexing.
ReplacementCharacter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnknownEntityMode {
/// Leave `UnknownTerminated` spans verbatim without tracking ampersand provenance.
Literal,
/// Leave `UnknownTerminated` spans verbatim and lazily record which `&` bytes in the
/// decoded output came from `UnknownTerminated` spans.
TrackVerbatim,
/// Replace `UnknownTerminated` spans with `U+FFFD` for conservative CSS/JS sub-lexing.
ReplacementCharacter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AmpersandKind {
Escaped,
Preserved,
}

#[inline(always)]
pub(crate) fn entity_span<T: EntityTable>(table: &T, i: u64) -> (u64, u64) {
(table.offset(i), table.offset(i.wrapping_add(1)))
}

#[inline(always)]
pub(crate) fn is_no_semi_entity<T: EntityTable>(table: &T, idx: u64) -> bool {
let word = idx >> 6;
word < table.no_semi_words_len() && ((table.no_semi_word(word) >> (idx & 63)) & 1) != 0
}

/// Looks up `bs[from..to]` with precomputed FNV-1a hash `h` in `table`.
pub(crate) fn find_entity<T: EntityTable>(table: &T, bs: &[u8], from: u64, to: u64, h: u32) -> Option<u64> {
if from >= to || to > bs.len() as u64 {
return None;
}
let n = to - from;
let mask = table.hash_mask();
let mut slot = entity_hash_slot(h, table.hash_shift(), mask);
let pool_len = table.bytes_len();
let table_len = table.len();
loop {
let entry = table.hash_entry(slot);
if entry == 0 {
return None;
}
let idx = entry - 1;
if idx < table_len {
let (ns, ne) = entity_span(table, idx * 2);
if ne - ns == n && ne <= pool_len {
let mut j: u64 = 0;
while j < n && bs[(from + j) as usize] == table.byte(ns + j) {
j += 1;
}
if j == n {
return Some(idx);
}
}
}
slot = entity_hash_next(slot, mask);
}
}

/// Copies the UTF-8 value of entity `idx` into `out` and returns its byte length,
/// or `0` if `out` is too small (leaving `out` untouched).
#[inline]
pub(crate) fn copy_entity_value_into<T: EntityTable>(table: &T, idx: u64, out: &mut [u8]) -> u64 {
let (vs, ve) = entity_span(table, idx * 2 + 1);
let len = ve - vs;
if len > out.len() as u64 || ve > table.bytes_len() {
return 0;
}
for i in 0..len {
out[i as usize] = table.byte(vs + i);
}
len
}

/// Appends the UTF-8 value of entity `idx` to `out` via a stack buffer matching
/// `MAX_ENTITY_UTF8_LEN` (Blood requires a literal array length) so named values
/// never slice the packed byte pool directly.
#[inline]
pub(crate) fn push_entity_value<T: EntityTable>(out: &mut Bytes, table: &T, idx: u64) {
let mut tmp: [u8; 6] = [0u8; 6];
assert_eq!(tmp.len() as u64, MAX_ENTITY_UTF8_LEN);
let len = copy_entity_value_into(table, idx, &mut tmp);
assert!(len > 0);
rt::push_bytes(out, &tmp[..len as usize]);
}

/// Looks up an exact semicolon-terminated WHATWG name (without `&` or `;`), writes `1..=6`
/// UTF-8 bytes into `out`, and returns the count written, or returns `0` (leaving `out`
/// untouched) when unknown or when `out` is shorter than the decoded value.
/// Performs zero heap allocations.
pub fn named_entity_into(name: &[u8], out: &mut [u8]) -> u64 {
let n = name.len() as u64;
if n == 0 || n > MAX_ENTITY_NAME_LEN {
return 0;
}
let mut h = rt::hash::FNV32_BASIS;
for i in 0..n {
let b = name[i as usize];
if !rt::text::is_ascii_alnum(b) {
return 0;
}
h = entity_hash_step(h, b);
}
let table = FullEntityTable {  };
match find_entity(&table, name, 0, n, h) {
Some(idx) => copy_entity_value_into(&table, idx, out),
None => 0,
}
}

/// Decodes a numeric character reference starting at `src[amp] == '&'`, `src[amp + 1] == '#'`.
/// Returns `(next_scan, scalar)`. On `.None`, `next_scan` resumes immediately after `&#`
/// (or `&#x`/`&#X`) without consuming the next byte (which may itself be `&`).
pub(crate) fn decode_numeric_at(src: &[u8], amp: u64, n: u64) -> (u64, Option<u32>) {
if n - amp <= 2 {
return (n, None);
}
let mut k = amp + 2;
let is_hex = src[k as usize] == b'x' || src[k as usize] == b'X';
if is_hex {
k += 1;
}
let digits_start = k;
let radix: u64 = if is_hex {
16
} else {
10
};
let mut val: u64 = 0;
while k < n {
let d = rt::enc::HEX_VALUES[src[k as usize] as u64 as usize] as u64;
if d >= radix {
break;
}
if val < 0x11_0000 {
val = val * radix + d;
if val > 0x11_0000 {
val = 0x11_0000;
}
}
k += 1;
}
if k == digits_start {
return (k, None);
}
if k < n && src[k as usize] == b';' {
k += 1;
}
let cp: u32 = if val == 0 || val > 0x10_FFFF || (val >= 0xD800 && val <= 0xDFFF) {
0xFFFD
} else if val >= 0x80 && val <= 0x9F {
rt::text::windows_1252_char(val as u8)
} else {
val as u32
};
(k, Some(cp))
}

/// Decodes a named character reference starting at `src[amp] == '&'` where `src[amp + 1]`
/// is ASCII alphanumeric. Returns `(next_scan, match)`.
pub(crate) fn decode_named_at<T: EntityTable>(table: &T, src: &[u8], amp: u64, n: u64, context: DecodeContext) -> (u64, NamedEntityMatch) {
let from = amp + 1;
let lim = if n - from < MAX_ENTITY_NAME_LEN {
n
} else {
from + MAX_ENTITY_NAME_LEN
};
let mut k = from;
let mut h = rt::hash::FNV32_BASIS;
let mut no_semi: Option<(u64, u64)> = None;
while k < lim {
let cb = src[k as usize];
if !rt::text::is_ascii_alnum(cb) {
break;
}
h = entity_hash_step(h, cb);
k += 1;
// Check a trailing `;` before the semicolon-less probe so 2..=6-byte terminated
// names are looked up once; every semicolon-less name is also in the exact table,
// so a miss here falls through to any shorter remembered prefix.
if k < n && src[k as usize] == b';' {
if let Some(index) = find_entity(table, src, from, k, h) {
return (k + 1, NamedEntityMatch::Matched(index));
}
break;
}
let len = k - from;
if len >= 2 && len <= NO_SEMI_MAX_LEN {
if let Some(index) = find_entity(table, src, from, k, h) && is_no_semi_entity(table, index) {
no_semi = Some((k, index));
}
}
}
if let Some((end, index)) = no_semi {
// Every WHATWG entity starting with a `NO_SEMI_NAMES` prefix is also in
// `SyntaxEntityTable`, so a miss above proves `src[from..k]` is not an omitted entity.
if matches!(context, DecodeContext::Attribute) && end < n {
let next_b = src[end as usize];
if next_b == b'=' || rt::text::is_ascii_alnum(next_b) {
return (k, NamedEntityMatch::Literal);
}
}
return (end, NamedEntityMatch::Matched(index));
}
if k < n && src[k as usize] == b';' && src[from as usize].is_ascii_alphabetic() {
return (k + 1, NamedEntityMatch::UnknownTerminated);
}
(k, NamedEntityMatch::Literal)
}

/// Lazily records one flag byte (`0` = escaped, `1` = preserved) per `&` emitted into the
/// decoded output, allocating only once a `.Preserved` ampersand is seen.
pub(crate) fn record_ampersand(kind: AmpersandKind, amp_count: &mut u64, amp_flags: &mut Option<Bytes>) {
match std::mem::take(amp_flags) {
Some(mut flags) => {
let flag: u8 = match kind {
AmpersandKind::Escaped => 0,
AmpersandKind::Preserved => 1,
};
rt::push_byte(&mut flags, flag);
*amp_flags = Some(flags);
},
None => {
if kind == AmpersandKind::Preserved {
let mut flags = Bytes::with_capacity((*amp_count + 1) as usize);
flags.resize(*amp_count as usize, 0);
rt::push_byte(&mut flags, 1);
*amp_flags = Some(flags);
}
},
}
*amp_count += 1;
}

pub(crate) fn decode_entities_from<T: EntityTable>(table: &T, src: &[u8], first: u64, context: DecodeContext, unknown: UnknownEntityMode, out: &mut Bytes) -> Option<Bytes> {
let n = src.len() as u64;
let track = unknown == UnknownEntityMode::TrackVerbatim;
let mut amp_count: u64 = 0;
let mut amp_flags: Option<Bytes> = None;
let mut plain_start: u64 = 0;
let mut scan = first;
loop {
if scan >= n {
break;
}
let amp = if src[scan as usize] == b'&' {
scan
} else {
rt::bytes::find_byte(src, scan, n, b'&')
};
if amp >= n {
break;
}
if amp + 1 >= n {
if track {
record_ampersand(AmpersandKind::Escaped, &mut amp_count, &mut amp_flags);
}
break;
}
let b1 = src[(amp + 1) as usize];
if b1 == b'#' {
let (next_at, scalar) = decode_numeric_at(src, amp, n);
if let Some(cp) = scalar {
if plain_start < amp {
rt::push_bytes(out, &src[plain_start as usize..amp as usize]);
}
let _ = rt::bytes::bytes_::push_scalar(out, cp);
plain_start = next_at;
if track && cp == 0x26 {
record_ampersand(AmpersandKind::Escaped, &mut amp_count, &mut amp_flags);
}
} else if track {
record_ampersand(AmpersandKind::Escaped, &mut amp_count, &mut amp_flags);
}
scan = next_at;
} else if rt::text::is_ascii_alnum(b1) {
let (next_at, matched) = decode_named_at(table, src, amp, n, context);
match matched {
NamedEntityMatch::Matched(index) => {
if plain_start < amp {
rt::push_bytes(out, &src[plain_start as usize..amp as usize]);
}
let value_start = out.len() as u64;
push_entity_value(out, table, index);
if track {
let written = &*out;
for j in value_start..written.len() as u64 {
if written[j as usize] == b'&' {
record_ampersand(AmpersandKind::Escaped, &mut amp_count, &mut amp_flags);
}
}
}
plain_start = next_at;
},
NamedEntityMatch::UnknownTerminated => {
match unknown {
UnknownEntityMode::Literal => {},
UnknownEntityMode::TrackVerbatim => {
record_ampersand(AmpersandKind::Preserved, &mut amp_count, &mut amp_flags);
},
UnknownEntityMode::ReplacementCharacter => {
if plain_start < amp {
rt::push_bytes(out, &src[plain_start as usize..amp as usize]);
}
rt::push_bytes(out, "\u{FFFD}".as_bytes());
plain_start = next_at;
},
}
},
NamedEntityMatch::Literal => {
if track {
record_ampersand(AmpersandKind::Escaped, &mut amp_count, &mut amp_flags);
}
},
}
scan = next_at;
} else {
if track {
record_ampersand(AmpersandKind::Escaped, &mut amp_count, &mut amp_flags);
}
scan = amp + 1;
}
}
if plain_start < n {
rt::push_bytes(out, &src[plain_start as usize..n as usize]);
}
amp_flags
}

pub(crate) fn decode_entities_with_into<T: EntityTable>(table: &T, src: &[u8], context: DecodeContext, unknown: UnknownEntityMode, out: &mut Bytes) -> Option<Bytes> {
let n = src.len() as u64;
if n == 0 {
return None;
}
let first = rt::bytes::find_byte(src, 0, n, b'&');
if first == n {
rt::push_bytes(out, src);
return None;
}
bytes_reserve(out, n);
decode_entities_from(table, src, first, context, unknown, out)
}

/// Appends `src` to `out` with WHATWG HTML character references decoded under `context`.
/// Surrounding raw bytes (including ill-formed UTF-8) are preserved verbatim.
pub fn decode_entities_into(src: &[u8], context: DecodeContext, out: &mut Bytes) {
let _ = decode_entities_with_into(&FullEntityTable {  }, src, context, UnknownEntityMode::Literal, out);
}

/// Decodes WHATWG HTML character references in `s` under `context`.
pub fn decode_entities_in(s: &str, context: DecodeContext) -> Str {
let sb = s.as_bytes();
let n = sb.len() as u64;
if n == 0 {
return Str::new();
}
let first = rt::bytes::find_byte(sb, 0, n, b'&');
if first == n {
return rt::owned(&s);
}
let mut out = Bytes::with_capacity(n as usize);
let _ = decode_entities_from(&FullEntityTable {  }, sb, first, context, UnknownEntityMode::Literal, &mut out);
rt::bytes::bytes_::into_str_lossy(out)
}

/// Decodes WHATWG HTML character references in `s` in `DecodeContext.Data`.
pub fn decode_entities(s: &str) -> Str {
decode_entities_in(s, DecodeContext::Data)
}
