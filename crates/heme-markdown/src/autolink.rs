//! `pkg/md/autolink.blood`.
use crate::*;

/// Email and Www need a scheme added; Address keeps the explicit
/// mailto: or xmpp: prefix and has no generic URL path to extend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoKind {
Uri,
Email,
Address,
Www,
}
rt::shown_piece!(AutoKind);
impl std::fmt::Display for AutoKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
AutoKind::Uri => f.write_str("AutoKind.Uri"),
AutoKind::Email => f.write_str("AutoKind.Email"),
AutoKind::Address => f.write_str("AutoKind.Address"),
AutoKind::Www => f.write_str("AutoKind.Www"),
}
}
}

/// Packed `Option<AutoSpan>` in 16 bytes (`rax:rdx`, no SRET). `st == AUTO_NONE_ST` means absent;
/// otherwise `en_kind == (en << 2) | kind_tag`.
pub(crate) const AUTO_NONE_ST: u64 = 0xffff_ffff_ffff_ffff;

#[derive(Clone, Copy, Debug)]
pub(crate) struct AutoHit {
pub(crate) st: u64,
pub(crate) en_kind: u64,
}

pub(crate) const AUTO_NONE: AutoHit = AutoHit { st: AUTO_NONE_ST, en_kind: 0 };

#[inline(always)]
pub(crate) fn auto_pack(kind: AutoKind, st: u64, en: u64) -> AutoHit {
let k: u64 = match kind {
AutoKind::Uri => 0,
AutoKind::Email => 1,
AutoKind::Address => 2,
AutoKind::Www => 3,
};
AutoHit { st, en_kind: (en << 2u64) | k }
}

#[inline(always)]
pub(crate) fn auto_is_some(a: AutoHit) -> bool {
a.st != AUTO_NONE_ST
}

#[inline(always)]
pub(crate) fn auto_end(a: AutoHit) -> u64 {
a.en_kind >> 2u64
}

#[inline(always)]
pub(crate) fn auto_kind(a: AutoHit) -> AutoKind {
match a.en_kind & 3 {
0 => AutoKind::Uri,
1 => AutoKind::Email,
2 => AutoKind::Address,
_ => AutoKind::Www,
}
}

#[inline(always)]
pub(crate) fn auto_start(a: AutoHit, end: u64) -> u64 {
if a.st < end {
a.st
} else {
end
}
}

/// One scheme byte: ASCII letter, digit, `+`, `.` or `-` (CommonMark §6.5).
#[inline]
pub(crate) fn auto_scheme_byte(b: u8) -> bool {
rt::text::is_ascii_alnum(b) || b == b'+' || b == b'.' || b == b'-'
}

/// CommonMark §6.5 URI autolink body: a 2--32 byte scheme, `:`, then bytes that are not ASCII
/// whitespace, control, or `<`. Uppercase schemes are legal and kept verbatim.
pub(crate) fn angle_uri_b(inner: &[u8]) -> bool {
let n: u64 = inner.len() as u64;
if n < 3 {
return false;
}
if !inner[0].is_ascii_alphabetic() {
return false;
}
let mut k: u64 = 1;
while k < n && auto_scheme_byte(inner[k as usize]) {
k = k.wrapping_add(1);
}
if k < 2 || k > 32 || k >= n || inner[k as usize] != b':' {
return false;
}
let rest: u64 = k.wrapping_add(1);
for i in rest..n {
let b: u8 = inner[i as usize];
if (b > 0 && b <= 32) || b == 127 || b == b'<' {
return false;
}
}
true
}

/// One HTML5 email local-part byte (§6.5 non-normative regex from the HTML spec).
#[inline]
pub(crate) fn angle_local_byte(b: u8) -> bool {
rt::text::is_ascii_alnum(b) || b == b'.' || b == b'!' || b == b'#' || b == b'$' || b == b'%' || b == b'&' || b == b'\'' || b == b'*' || b == b'+' || b == b'/' || b == b'=' || b == b'?' || b == b'^' || b == b'_' || b == b'`' || b == b'{' || b == b'|' || b == b'}' || b == b'~' || b == b'-'
}

/// CommonMark §6.5 email autolink body: one HTML5 local part, `@`, then dot-separated labels of
/// 1--63 alphanumerics/hyphens that start and end alphanumeric.
pub(crate) fn angle_email_b(inner: &[u8]) -> bool {
let n: u64 = inner.len() as u64;
let at: u64 = rt::bytes::find_byte(inner, 0, n, b'@');
if at >= n {
return false;
}
if rt::bytes::find_byte(inner, at.wrapping_add(1), n, b'@') < n {
return false;
}
if at == 0 || at.wrapping_add(1) >= n || inner[n.wrapping_sub(1) as usize] == b'.' {
return false;
}
for i in 0..at {
if !angle_local_byte(inner[i as usize]) {
return false;
}
}
let mut st: u64 = at.wrapping_add(1);
while st < n {
let en: u64 = rt::bytes::find_byte(inner, st, n, b'.');
let len: u64 = en.wrapping_sub(st);
if len == 0 || len > 63 {
return false;
}
if !rt::text::is_ascii_alnum(inner[st as usize]) {
return false;
}
if !rt::text::is_ascii_alnum(inner[en.wrapping_sub(1) as usize]) {
return false;
}
if len > 2 {
for i in st.wrapping_add(1)..en.wrapping_sub(1) {
let b: u8 = inner[i as usize];
if !rt::text::is_ascii_alnum(b) && b != b'-' {
return false;
}
}
}
st = en.wrapping_add(1);
}
true
}

/// CommonMark §6.5 autolink body between `<` and `>`: an absolute URI or an email address.
#[inline]
pub(crate) fn angle_link(inner: &[u8]) -> Option<AutoKind> {
if angle_uri_b(inner) {
return Some(AutoKind::Uri);
}
if angle_email_b(inner) {
return Some(AutoKind::Email);
}
None
}

/// True when `inner` (the bytes between `<` and `>`) is a valid CommonMark §6.5 URI or email
/// autolink body. Matches `EventStream` and `parse_events` under `CommonMark` and `Gfm`
/// (`Document` flavor additionally rejects empty-target `http://`, `https://`, and `mailto:`).
#[inline]
pub fn is_angle_autolink(inner: &[u8]) -> bool {
if rt::bytes::find_byte(inner, 0, inner.len() as u64, b'>') < inner.len() as u64 {
return false;
}
matches!(angle_link(inner), Some(_))
}

/// The first GFM email local-part byte accepted by cmark-gfm: alphanumeric or `. + - _`.
#[inline(always)]
pub(crate) fn auto_local_byte(b: u8) -> bool {
rt::text::is_ascii_alnum(b) || b == b'.' || b == b'+' || b == b'-' || b == b'_'
}

/// Return the first byte that cannot be in a host and whether the two
/// rightmost segments are free of underscores. Invalid hosts can contain
/// another `_www.`; all such suffixes share the same failed final segments.
pub(crate) fn auto_domain(s: &[u8], from: u64, kind: AutoKind) -> (u64, bool) {
let mut i = from;
let mut dots: u64 = 0;
let mut underscore = s.len() as u64;
let mut previous = false;
let mut segment = from;
while i < s.len() as u64 {
let b = s[i as usize];
if b == b'.' {
if i == segment || i.wrapping_add(1) >= s.len() as u64 || !host_byte(s[i.wrapping_add(1) as usize]) {
break;
}
previous = underscore < i;
underscore = s.len() as u64;
dots = dots.wrapping_add(1);
segment = i.wrapping_add(1);
} else if !host_byte(b) {
break;
} else if b == b'_' && underscore == s.len() as u64 {
underscore = i;
}
i = i.wrapping_add(1);
}
// A trailing emphasis marker isn't part of the domain. A URL with
// an explicit scheme may name an intranet host without a dot.
while i > segment && s[i.wrapping_sub(1) as usize] == b'_' {
i = i.wrapping_sub(1);
}
(i, i > segment && (dots != 0 || matches!(kind, AutoKind::Uri)) && !previous && underscore >= i)
}

#[inline(always)]
pub(crate) fn host_byte(b: u8) -> bool {
rt::text::is_ascii_alnum(b) || b >= 128 || b == b'-' || b == b'_'
}

#[inline(always)]
pub(crate) fn auto_boundary(b: u8) -> bool {
ascii_whitespace(b) || b == b'*' || b == b'_' || b == b'~' || b == b'('
}

#[inline]
pub(crate) fn url_start(s: &[u8], from: u64, colon: u64) -> Option<u64> {
if colon + 3 >= s.len() as u64 || s[(colon + 1) as usize] != b'/' || s[(colon + 2) as usize] != b'/' {
return None;
}
let n = colon - from;
let st = if n >= 5 && inl_ci_prefix_b(&s[(colon - 5) as usize..colon as usize], b"https") {
colon - 5
} else if n >= 4 && inl_ci_prefix_b(&s[(colon - 4) as usize..colon as usize], b"http") {
colon - 4
} else if n >= 3 && inl_ci_prefix_b(&s[(colon - 3) as usize..colon as usize], b"ftp") {
colon - 3
} else {
return None;
};
if st > 0 && !auto_boundary(s[(st - 1) as usize]) && s[(st - 1) as usize] != b'"' && s[(st - 1) as usize] != b'\'' {
return None;
}
Some(st)
}

/// An explicit mailto: or xmpp: prefix belongs to the displayed address.
/// Never claim the end of a longer word such as "notmailto:".
#[inline(always)]
pub(crate) fn address_prefix(s: &[u8], from: u64, at: u64, prefix: &[u8]) -> bool {
if at.wrapping_sub(from) < prefix.len() as u64 {
return false;
}
let start = at.wrapping_sub(prefix.len() as u64);
if start > from && rt::text::is_ascii_alnum(s[start.wrapping_sub(1) as usize]) {
return false;
}
for i in 0..prefix.len() as u64 {
if s[start.wrapping_add(i) as usize] != prefix[i as usize] {
return false;
}
}
true
}

pub(crate) fn auto_email_at(s: &[u8], mail: u64, from: u64) -> AutoHit {
let mut st = mail;
while st > from && auto_local_byte(s[st.wrapping_sub(1) as usize]) {
st = st.wrapping_sub(1);
}
if st == mail {
return AUTO_NONE;
}
let mut i = mail.wrapping_add(1);
let mut segment = i;
let mut dot = false;
while i < s.len() as u64 {
let b = s[i as usize];
if b == b'.' {
if i == segment || i.wrapping_add(1) >= s.len() as u64 || !email_domain_byte(s[i.wrapping_add(1) as usize]) {
break;
}
dot = true;
segment = i.wrapping_add(1);
} else if !email_domain_byte(b) {
break;
}
i = i.wrapping_add(1);
}
if !dot || i == segment || !rt::text::is_ascii_alnum(s[i.wrapping_sub(1) as usize]) {
return AUTO_NONE;
}
if address_prefix(s, from, st, b"mailto:") {
return auto_pack(AutoKind::Address, st.wrapping_sub(7), i);
}
if address_prefix(s, from, st, b"xmpp:") {
if i < s.len() as u64 && s[i as usize] == b'/' {
i = i.wrapping_add(1);
// GFM §6.9: a single resource segment, which can itself look like an address.
// A dot needs a following alphanumeric byte, so trailing punctuation stays out.
while i < s.len() as u64 {
let b = s[i as usize];
if rt::text::is_ascii_alnum(b) || b == b'@' {
i = i.wrapping_add(1);
} else if b == b'.' && i.wrapping_add(1) < s.len() as u64 && rt::text::is_ascii_alnum(s[i.wrapping_add(1) as usize]) {
i = i.wrapping_add(1);
} else {
break;
}
}
}
return auto_pack(AutoKind::Address, st.wrapping_sub(5), i);
}
auto_pack(AutoKind::Email, st, i)
}

#[inline(always)]
pub(crate) fn email_domain_byte(b: u8) -> bool {
rt::text::is_ascii_alnum(b) || b == b'-' || b == b'_'
}

/// A lone 'w' or a ':' not followed by '/' never starts a bare URL (`mailto:`/`xmpp:` trigger
/// on '@'). Keep lane 31 as a candidate because the second byte may sit in the next vector.
#[inline(always)]
pub(crate) fn auto_mask32(s: &[u8], i: u64) -> u64 {
let v = U8x32::load(s, i as usize);
let w = v.eq(U8x32::splat(119u8)).bitmask() as u64;
let c = v.eq(U8x32::splat(58u8)).bitmask() as u64;
let sl = v.eq(U8x32::splat(47u8)).bitmask() as u64;
v.eq(U8x32::splat(64u8)).bitmask() as u64 | (w & ((w >> 1) | (1u64 << 31))) | (c & ((sl >> 1) | (1u64 << 31)))
}

pub(crate) fn auto_probe(s: &[u8], from: u64) -> u64 {
let n: u64 = s.len() as u64;
let mut i: u64 = from;
if n >= 64 {
let lim64: u64 = n.wrapping_sub(64);
while i <= lim64 {
let h0 = auto_mask32(s, i);
if h0 != 0 {
return i.wrapping_add(h0.trailing_zeros() as u64);
}
let h1 = auto_mask32(s, i.wrapping_add(32));
if h1 != 0 {
return i.wrapping_add(32).wrapping_add(h1.trailing_zeros() as u64);
}
i = i.wrapping_add(64);
}
}
if n >= 32 && i <= n.wrapping_sub(32) {
let h = auto_mask32(s, i);
if h != 0 {
return i.wrapping_add(h.trailing_zeros() as u64);
}
i = i.wrapping_add(32);
}
if n >= 16 && i <= n.wrapping_sub(16) {
let v = U8x16::load(s, i as usize);
let w = v.eq(U8x16::splat(119u8)).bitmask() as u64;
let c = v.eq(U8x16::splat(58u8)).bitmask() as u64;
let sl = v.eq(U8x16::splat(47u8)).bitmask() as u64;
let hits = v.eq(U8x16::splat(64u8)).bitmask() as u64 | (w & ((w >> 1) | (1u64 << 15))) | (c & ((sl >> 1) | (1u64 << 15)));
if hits != 0 {
return i.wrapping_add(hits.trailing_zeros() as u64);
}
i = i.wrapping_add(16);
}
while i < n {
let b = s[i as usize];
if b == b'@' || (b == b'w' && i.wrapping_add(1) < n && s[i.wrapping_add(1) as usize] == b'w') || (b == b':' && i.wrapping_add(2) < n && s[i.wrapping_add(1) as usize] == b'/' && s[i.wrapping_add(2) as usize] == b'/') {
break;
}
i = i.wrapping_add(1);
}
i
}

pub(crate) fn bare_next_from(s: &[u8], from: u64, first_t: u64) -> AutoHit {
let mut i = first_t;
let mut skip_www = from;
let mut first = true;
while i < s.len() as u64 {
let t = if first {
first = false;
i
} else {
auto_probe(s, i)
};
if t == s.len() as u64 {
break;
}
i = t.wrapping_add(1);
let mut st = t;
let mut host = t;
let mut kind = AutoKind::Www;
if s[t as usize] == b'@' {
let hit = auto_email_at(s, t, from);
if auto_is_some(hit) {
return hit;
}
continue;
}
if s[t as usize] == b':' {
let Some(start) = url_start(s, from, t) else {
continue;
};
st = start;
host = t.wrapping_add(3);
kind = AutoKind::Uri;
} else {
if t < skip_www || (t > 0 && !auto_boundary(s[t.wrapping_sub(1) as usize])) {
continue;
}
if t.wrapping_add(4) > s.len() as u64 || s[t.wrapping_add(1) as usize] != b'w' || s[t.wrapping_add(2) as usize] != b'w' || s[t.wrapping_add(3) as usize] != b'.' {
continue;
}
host = t.wrapping_add(4);
}
let (end, valid) = auto_domain(s, host, kind);
if valid {
return auto_pack(kind, st, end);
}
skip_www = end;
}
AUTO_NONE
}

#[inline(always)]
pub(crate) fn auto_probe_min_start(s: &[u8], from: u64, probe: u64) -> u64 {
if probe >= s.len() as u64 {
return s.len() as u64;
}
let b: u8 = s[probe as usize];
if b == b'w' {
let mut st: u64 = probe;
while st > from && auto_local_byte(s[st.wrapping_sub(1) as usize]) {
st = st.wrapping_sub(1);
}
if st > from && s[st.wrapping_sub(1) as usize] == b':' {
st = if st.wrapping_sub(from) >= 7 {
st.wrapping_sub(7)
} else {
from
};
}
st
} else if b == b':' {
if probe >= from.wrapping_add(6) {
probe.wrapping_sub(6)
} else {
from
}
} else {
from
}
}

/// Locate just the host. A candidate can be hidden in a code span or link
/// destination; extending through a whole unbroken path *before* that decision
/// would rescan the suffix of every `[x](https://x.y)` in a chain.
#[inline(always)]
pub(crate) fn bare_next(s: &[u8], from: u64) -> AutoHit {
let t = auto_probe(s, from);
if t == s.len() as u64 {
return AUTO_NONE;
}
bare_next_from(s, from, t)
}

/// Only a committed bare URL consumes its path. Trim punctuation, unmatched
/// right parentheses and a trailing entity-like suffix (§6.9 of the GFM spec).
pub(crate) fn bare_finish(s: &[u8], head: AutoHit) -> AutoHit {
let kind = auto_kind(head);
if matches!(kind, AutoKind::Email | AutoKind::Address) {
return head;
}
let head_en = auto_end(head);
let mut open: u64 = 0;
let mut close: u64 = 0;
let mut end = head_en;
while end < s.len() as u64 && !ascii_whitespace(s[end as usize]) && s[end as usize] != b'<' {
if s[end as usize] == b'(' {
open = open.wrapping_add(1);
}
if s[end as usize] == b')' {
close = close.wrapping_add(1);
}
end = end.wrapping_add(1);
}
while end > head_en {
match s[end.wrapping_sub(1) as usize] {
b'?' | b'!' | b'.' | b',' | b':' | b'*' | b'_' | b'~' | b'"' | b'\'' => {
end = end.wrapping_sub(1);
},
b')' => {
if close <= open {
break;
}
close = close.wrapping_sub(1);
end = end.wrapping_sub(1);
},
b';' => {
let mut k = end.wrapping_sub(1);
while k > head_en && rt::text::is_ascii_alnum(s[k.wrapping_sub(1) as usize]) {
k = k.wrapping_sub(1);
}
if k == head_en || k == end.wrapping_sub(1) || s[k.wrapping_sub(1) as usize] != b'&' {
break;
}
end = k.wrapping_sub(1);
},
_ => break,
}
}
auto_pack(kind, head.st, end)
}
