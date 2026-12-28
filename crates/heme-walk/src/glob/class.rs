//! `pkg/walk/glob/class.blood`.
use crate::*;

/// C-locale POSIX bracket-class bitmask table for ASCII bytes `0x00..=0x7f`.
/// Bits 0..=13: alnum, alpha, ascii, blank, cntrl, digit, graph, lower, print, punct, space, upper, word, xdigit.
pub(crate) const POSIX_LUT: [u16; 128] = [0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x041c, 0x0414, 0x0414, 0x0414, 0x0414, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x0014, 0x050c, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x3165, 0x3165, 0x3165, 0x3165, 0x3165, 0x3165, 0x3165, 0x3165, 0x3165, 0x3165, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x0344, 0x3947, 0x3947, 0x3947, 0x3947, 0x3947, 0x3947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x1947, 0x0344, 0x0344, 0x0344, 0x0344, 0x1344, 0x0344, 0x31c7, 0x31c7, 0x31c7, 0x31c7, 0x31c7, 0x31c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x11c7, 0x0344, 0x0344, 0x0344, 0x0344, 0x0014];

/// Returns the `POSIX_LUT` bitmask for `name`, or `0` when unknown; under ASCII fold
/// `[:lower:]` and `[:upper:]` widen to both bits (all other classes are ASCII-case-invariant).
#[inline]
pub(crate) fn posix_class_mask(name: &[u8], case_mode: CaseMode) -> u16 {
let n: u64 = name.len() as u64;
if n < 4 || n > 6 {
return 0;
}
let w: u32 = load_u32_le(name, 0);
let m: u16 = if n == 5 {
let c4: u8 = name[4];
if w == 0x756e6c61 && c4 == b'm' {
0x0001
} else if w == 0x68706c61 && c4 == b'a' {
0x0002
} else if w == 0x69637361 && c4 == b'i' {
0x0004
} else if w == 0x6e616c62 && c4 == b'k' {
0x0008
} else if w == 0x72746e63 && c4 == b'l' {
0x0010
} else if w == 0x69676964 && c4 == b't' {
0x0020
} else if w == 0x70617267 && c4 == b'h' {
0x0040
} else if w == 0x65776f6c && c4 == b'r' {
0x0080
} else if w == 0x6e697270 && c4 == b't' {
0x0100
} else if w == 0x636e7570 && c4 == b't' {
0x0200
} else if w == 0x63617073 && c4 == b'e' {
0x0400
} else if w == 0x65707075 && c4 == b'r' {
0x0800
} else {
0
}
} else if n == 4 {
if w == 0x64726f77 {
0x1000
} else {
0
}
} else if w == 0x67696478 && name[4] == b'i' && name[5] == b't' {
0x2000
} else {
0
};
if matches!(case_mode, CaseMode::Insensitive) && (m == 0x0080 || m == 0x0800) {
0x0880
} else {
m
}
}

/// The span of a `[:name:]` token whose name starts at `from`: `(name_lo, name_hi, next)` with
/// `next` just past the closing `:]`, or `None` when no `:]` ends it before `pe`.
pub(crate) fn posix_class_span(pat: &[u8], from: u64, pe: u64) -> Option<(u64, u64, u64)> {
let mut j: u64 = from;
while j.wrapping_add(1) < pe {
if pat[j as usize] == 58 && pat[j.wrapping_add(1) as usize] == 93 {
return Some((from, j, j.wrapping_add(2)));
}
if pat[j as usize] == 93 {
return None;
}
j = j.wrapping_add(1);
}
None
}

/// Returns the index just past the closing `]` of the class starting at `open`, or `open + 1`
/// when `[` is unclosed inside `s[open..end]`. A `[:name:]` token is stepped over whole, so
/// `[[:alpha:]]` closes at its second `]` rather than at the one ending `[:alpha:]`.
pub(crate) fn skip_class(s: &[u8], open: u64, end: u64) -> u64 {
let mut i: u64 = open.wrapping_add(1);
if i >= end {
return open.wrapping_add(1);
}
if s[i as usize] == b'!' || s[i as usize] == 94 {
i = i.wrapping_add(1);
}
let mut first: bool = true;
while i < end {
if s[i as usize] == b'[' && i.wrapping_add(1) < end && s[i.wrapping_add(1) as usize] == b':' {
if let Some(sp) = posix_class_span(s, i.wrapping_add(2), end) {
i = sp.2;
first = false;
continue;
}
}
let b: u8 = s[i as usize];
if !first && b == b']' {
return i.wrapping_add(1);
}
first = false;
i = if b == b'\\' && i.wrapping_add(1) < end {
i.wrapping_add(2)
} else {
i.wrapping_add(1)
};
// Match `match_class_impl`: a range endpoint `-` + `[` (e.g. `[0-[:alpha:]]`) consumes `[`
// literally rather than starting a POSIX class token.
if i.wrapping_add(1) < end && s[i as usize] == b'-' && s[i.wrapping_add(1) as usize] != b']' {
i = i.wrapping_add(1);
i = if s[i as usize] == b'\\' && i.wrapping_add(1) < end {
i.wrapping_add(2)
} else {
i.wrapping_add(1)
};
}
}
open.wrapping_add(1)
}

/// Whether `pat[ps..pe]` ends with an odd number of consecutive `\` bytes (a trailing unescaped `\`).
#[inline]
pub(crate) fn trailing_bs_odd(pat: &[u8], ps: u64, pe: u64) -> bool {
let mut bs: u64 = 0;
let mut k: u64 = pe;
while k > ps && pat[k.wrapping_sub(1) as usize] == 92 {
bs = bs.wrapping_add(1);
k = k.wrapping_sub(1);
}
(bs & 1) == 1
}

/// The byte where the pattern segment holding `from` ends: a `/` outside any closed `[...]`
/// character class (skipping backslash-escaped non-`/` bytes such as `\[`), or `pat.len`.
pub(crate) fn pat_seg_end(pat: &[u8], from: u64) -> u64 {
let mut i: u64 = from;
let n: u64 = pat.len() as u64;
while i < n {
let b: u8 = pat[i as usize];
if b == b'/' {
return i;
}
if b == b'[' {
i = skip_class(pat, i, n);
continue;
}
if b == b'\\' && i.wrapping_add(1) < n && pat[i.wrapping_add(1) as usize] != 47 {
i = i.wrapping_add(2);
continue;
}
i = i.wrapping_add(1);
}
n
}

/// Byte offset where the final pattern segment starts (ignoring `/` inside closed `[...]`).
pub(crate) fn pat_leaf_start(pat: &str, from: u64) -> u64 {
let mut seg: u64 = from;
let n: u64 = pat.len() as u64;
while seg < n {
let end: u64 = pat_seg_end(pat.as_bytes(), seg);
if end >= n {
return seg;
}
seg = end.wrapping_add(1);
}
seg
}

#[inline]
pub(crate) fn seg_end_bytes(s: &[u8], from: u64) -> u64 {
let n: u64 = s.len() as u64;
if from <= n && n.wrapping_sub(from) >= 32 {
return rt::bytes::find_byte(s, from, n, b'/');
}
let mut i: u64 = from;
while i < n && s[i as usize] != b'/' {
i = i.wrapping_add(1);
}
i
}

#[inline]
pub(crate) fn byte_eq(tb: u8, pb: u8, case_mode: CaseMode) -> bool {
if matches!(case_mode, CaseMode::Insensitive) {
tb.to_ascii_lowercase() == pb.to_ascii_lowercase()
} else {
tb == pb
}
}

#[inline]
pub(crate) fn in_range(tb: u8, lo: u8, hi: u8, case_mode: CaseMode) -> bool {
if tb >= lo && tb <= hi {
return true;
}
if !matches!(case_mode, CaseMode::Insensitive) {
return false;
}
if tb.is_ascii_alphabetic() {
let alt: u8 = tb ^ 32;
return alt >= lo && alt <= hi;
}
false
}

/// Tests one `[...]` character class starting at `open` against byte `tb`. Supports `[!...]`,
/// `[^...]`, literal leading `]`, ranges `a-z`, POSIX `[:alpha:]` classes, literal
/// leading/trailing `-`, and `\` escapes. Unclosed `[` yields `ClassStep.Literal`; inverted
/// ranges `[z-a]` yield `ClassStep.NoMatch`.
#[inline]
pub(crate) fn match_class(pat: &[u8], open: u64, pe: u64, tb: u8, case_mode: CaseMode) -> ClassStep {
match_class_impl(pat, open, pe, tb, case_mode, false)
}

pub(crate) fn match_class_impl(pat: &[u8], open: u64, pe: u64, tb: u8, case_mode: CaseMode, allow_slash: bool) -> ClassStep {
let mut i: u64 = open.wrapping_add(1);
if i >= pe {
return ClassStep::Literal;
}
let negate: bool = pat[i as usize] == 33 || pat[i as usize] == 94;
if negate {
i = i.wrapping_add(1);
}
if i >= pe {
return ClassStep::Literal;
}
let mut first: bool = true;
let mut found: bool = false;
let mut bad_range: bool = false;
while i < pe {
if !first && pat[i as usize] == 93 {
if bad_range {
return ClassStep::NoMatch;
}
let ok: bool = (allow_slash || tb != 47) && (if negate {
!found
} else {
found
});
return if ok {
ClassStep::Matched(i.wrapping_add(1))
} else {
ClassStep::NoMatch
};
}
first = false;
if pat[i as usize] == 91 && i.wrapping_add(1) < pe && pat[i.wrapping_add(1) as usize] == 58 {
if let Some(sp) = posix_class_span(pat, i.wrapping_add(2), pe) {
if !found && tb < 128 {
let pm: u16 = posix_class_mask(&pat[sp.0 as usize..sp.1 as usize], case_mode);
if (POSIX_LUT[tb as u64 as usize] & pm) != 0 {
found = true;
}
}
i = sp.2;
continue;
}
}
let lo: u8 = if pat[i as usize] == 92 && i.wrapping_add(1) < pe {
let v: u8 = pat[i.wrapping_add(1) as usize];
i = i.wrapping_add(2);
v
} else {
let v: u8 = pat[i as usize];
i = i.wrapping_add(1);
v
};
if i.wrapping_add(1) < pe && pat[i as usize] == 45 && pat[i.wrapping_add(1) as usize] != 93 {
i = i.wrapping_add(1);
let hi: u8 = if pat[i as usize] == 92 && i.wrapping_add(1) < pe {
let v: u8 = pat[i.wrapping_add(1) as usize];
i = i.wrapping_add(2);
v
} else {
let v: u8 = pat[i as usize];
i = i.wrapping_add(1);
v
};
if lo > hi {
bad_range = true;
} else if in_range(tb, lo, hi, case_mode) {
found = true;
}
} else if byte_eq(tb, lo, case_mode) {
found = true;
}
}
ClassStep::Literal
}

/// Whether one path segment `text[ts..te]` matches pattern segment `pat[ps..pe]`: `*` any run
/// inside it, `**` the same as one `*`, `?` one byte, `[...]` character classes, `\` literal
/// escapes. One star is remembered and retried a byte further on a mismatch, so a star-heavy
/// segment costs the pattern times the text.
#[inline]
pub(crate) fn seg_match(pat: &[u8], ps: u64, pe: u64, text: &[u8], ts: u64, te: u64, case_mode: CaseMode) -> bool {
seg_match_impl(pat, ps, pe, text, ts, te, case_mode, false)
}

pub(crate) fn seg_match_impl(pat: &[u8], ps: u64, pe: u64, text: &[u8], ts: u64, te: u64, case_mode: CaseMode, allow_slash: bool) -> bool {
let fold: bool = matches!(case_mode, CaseMode::Insensitive);
let mut p: u64 = ps;
let mut t: u64 = ts;
let mut star_next: u64 = pe.wrapping_add(1);
let mut at: u64 = ts;
loop {
if p < pe && pat[p as usize] == 42 {
p = p.wrapping_add(1);
while p < pe && pat[p as usize] == 42 {
p = p.wrapping_add(1);
}
if p >= pe {
return true;
}
star_next = p;
at = t;
let next_c: u8 = pat[p as usize];
if next_c != 63 && next_c != 91 && next_c != 92 {
t = find_byte_ci(text, t, te, next_c, fold);
if t >= te {
return false;
}
at = t;
p = p.wrapping_add(1);
t = t.wrapping_add(1);
}
continue;
}
if p < pe && t < te {
let c: u8 = pat[p as usize];
let tb: u8 = text[t as usize];
if c == 63 {
p = p.wrapping_add(1);
t = t.wrapping_add(1);
continue;
}
if c == b'\\' {
if p.wrapping_add(1) >= pe {
return false;
}
if byte_eq(tb, pat[p.wrapping_add(1) as usize], case_mode) {
p = p.wrapping_add(2);
t = t.wrapping_add(1);
continue;
}
} else if c == b'[' {
match match_class_impl(pat, p, pe, tb, case_mode, allow_slash) {
ClassStep::Matched(next) => {
p = next;
t = t.wrapping_add(1);
continue;
},
ClassStep::Literal => {
if tb == 91 {
p = p.wrapping_add(1);
t = t.wrapping_add(1);
continue;
}
},
ClassStep::NoMatch => {},
}
} else if byte_eq(tb, c, case_mode) {
p = p.wrapping_add(1);
t = t.wrapping_add(1);
continue;
}
}
if p >= pe && t >= te {
return true;
}
if star_next > pe || at >= te {
return false;
}
at = at.wrapping_add(1);
p = star_next;
let sc: u8 = pat[p as usize];
if sc != 63 && sc != 91 && sc != 92 {
at = find_byte_ci(text, at, te, sc, fold);
if at >= te {
return false;
}
t = at.wrapping_add(1);
p = p.wrapping_add(1);
} else {
t = at;
}
}
}

/// Finds `c` in `s[from..to]` (case-folding ASCII when `fold` is true), returning `to` on miss.
#[inline]
pub(crate) fn find_byte_ci(s: &[u8], from: u64, to: u64, c: u8, fold: bool) -> u64 {
if from >= to || to > s.len() as u64 {
return to;
}
if !fold {
if to.wrapping_sub(from) >= 32 {
return rt::bytes::find_byte(s, from, to, c);
}
let mut i: u64 = from;
while i < to && s[i as usize] != c {
i = i.wrapping_add(1);
}
return i;
}
let lo: u8 = c | 32;
let alpha: bool = lo >= 97 && lo <= 122;
if to.wrapping_sub(from) > 16 {
return if alpha {
rt::bytes::find_byte2(s, from, to, lo, lo ^ 32)
} else {
rt::bytes::find_byte(s, from, to, c)
};
}
let mut i: u64 = from;
if alpha {
while i < to && (s[i as usize] | 32) != lo {
i = i.wrapping_add(1);
}
} else {
while i < to && s[i as usize] != c {
i = i.wrapping_add(1);
}
}
i
}

/// The byte where `rel`'s leaf name starts, searching no earlier than `sub`.
#[inline]
pub(crate) fn leaf_start(rel: &str, sub: u64) -> u64 {
let mut k: u64 = rel.len() as u64;
while k > sub {
if rel.as_bytes()[k.wrapping_sub(1) as usize] == b'/' {
break;
}
k = k.wrapping_sub(1);
}
k
}

#[inline]
pub(crate) fn leaf_start_bytes(rel: &[u8], sub: u64) -> u64 {
let mut k: u64 = rel.len() as u64;
while k > sub {
if rel[k.wrapping_sub(1) as usize] == 47 {
break;
}
k = k.wrapping_sub(1);
}
k
}
