//! `pkg/regex/pcre/scan.blood`.
use crate::*;

/// The first literal `\n` (10) and `\r` (13) a PCRE pattern spells outside negated classes and
/// `(?x)` whitespace/comments. `\Q...\E` is quoted text, `[...]` nests with set operators, and a
/// class range (`[\x0b-\x0f]`) names every scalar between its ends. `apps/bgrep` asks this for the
/// PCRE-only syntax `pkg/regex` refuses to parse, instead of re-reading pattern text itself.
#[derive(Clone, Copy, Debug)]
pub struct PcreBreaks {
pub nl: Option<u64>,
pub cr: Option<u64>,
}

/// The first literal `\n` in a PCRE-only `pattern`: the line searcher refuses one.
pub fn pcre_literal_nl_at(pattern: &str) -> Option<u64> {
let breaks: PcreBreaks = pcre_literal_breaks(pattern);
breaks.nl
}

/// The first literal `\r` in a PCRE-only `pattern`: `--crlf` refuses one.
pub fn pcre_literal_cr_at(pattern: &str) -> Option<u64> {
let breaks: PcreBreaks = pcre_literal_breaks(pattern);
breaks.cr
}

/// Up to three octal digits starting at `start`, including the leading zero if present.
pub(crate) fn pcre_octal(pat: &str, start: u64) -> (u64, u64) {
let mut at = start;
let mut v: u64 = 0;
while at < pat.len() as u64 && at - start < 3 {
let b = pat.as_bytes()[at as usize];
if b < b'0' || b > b'7' {
break;
}
v = v * 8 + (b - b'0') as u64;
at += 1;
}
(at, v)
}

/// Decode a PCRE2 `\cX` operand byte: uppercase ASCII letters and invert bit 6 (`0x40`).
/// Returns `.None` outside printable ASCII (`0x20..=0x7E`).
pub(crate) fn pcre_control_byte(b: u8) -> Option<u8> {
if b < 0x20 || b > 0x7E {
return None;
}
let up = if b >= b'a' && b <= b'z' {
b - 32
} else {
b
};
Some(up ^ 0x40)
}

/// Saved group frame while scanning a PCRE pattern for literal line breaks.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PcreScanFrame {
pub(crate) x_mode: bool,
pub(crate) is_branch_reset: bool,
pub(crate) base_caps: u64,
pub(crate) max_caps: u64,
}

/// Scalar and next byte of a backslash sequence. Outside classes, nonzero digits
/// follow `parse.blood`'s octal-vs-backreference rule against `captures`.
pub(crate) fn pcre_escape_scalar(pat: &str, bs: u64, in_class: bool, captures: u64) -> (u64, Option<u32>) {
if bs + 1 >= pat.len() as u64 {
return (pat.len() as u64, None);
}
let e: u8 = pat.as_bytes()[(bs + 1) as usize];
if e == b'0' || (in_class && e >= b'1' && e <= b'7') {
let (next, v) = pcre_octal(pat, bs + 1);
return (next, Some(v as u32));
}
if e >= b'1' && e <= b'9' {
let mut k: u64 = bs + 1;
let mut n: u64 = 0;
let mut over: bool = false;
while k < pat.len() as u64 && pat.as_bytes()[k as usize] >= b'0' && pat.as_bytes()[k as usize] <= b'9' {
let d: u64 = (pat.as_bytes()[k as usize] - b'0') as u64;
if n > 65535 || n * 10 + d > 65535 {
over = true;
} else {
n = n * 10 + d;
}
k += 1;
}
if n < 10 || e >= b'8' || (!over && n <= captures) {
return (k, None);
}
let (next, v) = pcre_octal(pat, bs + 1);
return (next, Some(v as u32));
}
if e == b'r' {
return (bs + 2, Some(13));
}
if e == b'n' {
return (bs + 2, Some(10));
}
if e == b't' {
return (bs + 2, Some(9));
}
if e == b'f' {
return (bs + 2, Some(12));
}
if e == b'v' {
return (bs + 2, Some(11));
}
if e == b'a' {
return (bs + 2, Some(7));
}
if e == b'e' {
return (bs + 2, Some(27));
}
if in_class && e == b'b' {
return (bs + 2, Some(8));
}
if e == b'c' && bs + 2 < pat.len() as u64 {
if let Some(ctrl) = pcre_control_byte(pat.as_bytes()[(bs + 2) as usize]) {
return (bs + 3, Some(ctrl as u32));
}
return (bs + 2, None);
}
if e == b'x' || e == b'u' || e == b'U' {
if bs + 2 < pat.len() as u64 && pat.as_bytes()[(bs + 2) as usize] == b'{' {
if let Some(pair) = pcre_braced_hex(pat, bs + 2) {
let (nxt, v) = pair;
return (nxt, Some(v));
}
return (bs + 2, None);
}
let n: u64 = if e == b'x' {
2
} else if e == b'u' {
4
} else {
8
};
if let Some(v) = pcre_hex_run(pat, bs + 2, n) {
return (bs + 2 + n, Some(v));
}
return (bs + 2, None);
}
if e == b'p' || e == b'P' {
if bs + 2 < pat.len() as u64 && pat.as_bytes()[(bs + 2) as usize] == b'{' {
let mut k: u64 = bs + 3;
while k < pat.len() as u64 && pat.as_bytes()[k as usize] != b'}' {
k += 1;
}
return (if k < pat.len() as u64 {
k + 1
} else {
pat.len() as u64
}, None);
}
return (if bs + 3 <= pat.len() as u64 {
bs + 3
} else {
pat.len() as u64
}, None);
}
if e >= 128 {
return (bs + 1 + rt::text::scalar_len(e), None);
}
if !e.is_ascii_alphabetic() && !e.is_ascii_digit() && e != 95 {
return (bs + 2, Some(e as u32));
}
(bs + 2, None)
}

/// The scalar of a braced hex escape (`\x{1F600}`, `\u{5c}`) and the byte after its `}`.
pub(crate) fn pcre_braced_hex(pat: &str, brace_at: u64) -> Option<(u64, u32)> {
let mut k: u64 = brace_at + 1;
let mut v: u32 = 0;
let mut saw: bool = false;
while k < pat.len() as u64 && pat.as_bytes()[k as usize] != b'}' {
let Some(hv) = rt::enc::hex_nibble(pat.as_bytes()[k as usize]) else {
return None;
};
saw = true;
if v <= 0x10FFFF {
v = (v << 4u32) | hv as u32;
}
k += 1;
}
if !saw || k >= pat.len() as u64 {
return None;
}
Some((k + 1, v))
}

/// The scalar of a fixed-width hex escape (`\x41`, `\u005c`, `\U0000005c`).
pub(crate) fn pcre_hex_run(pat: &str, start: u64, count: u64) -> Option<u32> {
if start + count > pat.len() as u64 {
return None;
}
let mut v: u32 = 0;
for i in 0..count {
let c: u8 = pat.as_bytes()[(start + i) as usize];
let Some(hv) = rt::enc::hex_nibble(c) else {
return None;
};
v = (v << 4u32) | hv as u32;
}
Some(v)
}

pub(crate) fn pcre_literal_breaks(pat: &str) -> PcreBreaks {
let mut nl: Option<u64> = None;
let mut cr: Option<u64> = None;
let mut cls_neg: Vec<bool> = Vec::new();
let mut cls_first: Vec<bool> = Vec::new();
let mut cls_prev: Option<u32> = None;
let mut x_mode: bool = false;
let mut x_stack: Vec<PcreScanFrame> = Vec::new();
let mut captures: u64 = 0;
let mut i: u64 = 0;
while i < pat.len() as u64 {
let c: u8 = pat.as_bytes()[i as usize];
let depth: u64 = cls_neg.len() as u64;
if depth > 0 {
let is_neg: bool = cls_neg[(depth - 1) as usize];
let is_first: bool = cls_first[(depth - 1) as usize];
if c == b']' && !is_first {
let _ = cls_neg.pop().ok_or(NotFound {});
let _ = cls_first.pop().ok_or(NotFound {});
cls_prev = None;
i += 1;
continue;
}
cls_first[(depth - 1) as usize] = false;
if c == b'[' && i + 1 < pat.len() as u64 {
let nb: u8 = pat.as_bytes()[(i + 1) as usize];
if nb == b':' || nb == b'.' || nb == b'=' {
if let Some(close) = pat_posix_find_bracket_end(pat, i + 2, nb) {
cls_prev = None;
i = close + 2;
continue;
}
}
// PCRE2 has no nested character classes: an unclaimed `[` inside `[...]` is literal.
cls_prev = Some(91);
i += 1;
continue;
}
if c == b'\\' && i + 1 < pat.len() as u64 && pat.as_bytes()[(i + 1) as usize] == b'Q' {
// Inside `[...]` PCRE quotes metacharacters until `\E`: `[\Q]\E]` is a class
// holding one `]`, and `[\Q\r\E]` holds a backslash and an `r`, never a CR.
// Empty `\Q\E` emits no item, so `cls_first` and `cls_prev` stay unchanged.
let mut emitted: bool = false;
i += 2;
while i < pat.len() as u64 {
if pat.as_bytes()[i as usize] == b'\\' && i + 1 < pat.len() as u64 && pat.as_bytes()[(i + 1) as usize] == b'E' {
i += 2;
break;
}
let qb: u8 = pat.as_bytes()[i as usize];
let qsc: u32 = if qb >= 128 {
rt::text::scalar_at(pat, i)
} else {
qb as u32
};
if !is_neg {
if qb == 10 && matches!(nl, None) {
nl = Some(i);
}
if qb == 13 && matches!(cr, None) {
cr = Some(i);
}
}
cls_prev = Some(qsc);
emitted = true;
i += if qb >= 128 {
rt::text::scalar_len(qb)
} else {
1
};
}
if !emitted {
cls_first[(depth - 1) as usize] = is_first;
}
continue;
}
if c == b'\\' && i + 1 < pat.len() as u64 && pat.as_bytes()[(i + 1) as usize] == b'E' {
// Stray `\E` inside `[...]` is zero-width in `pat_class_gap`.
cls_first[(depth - 1) as usize] = is_first;
i += 2;
continue;
}
if c == b'-' && matches!(cls_prev, Some(_)) && i + 1 < pat.len() as u64 && pat.as_bytes()[(i + 1) as usize] != b']' {
let (nxt, hi_opt) = if pat.as_bytes()[(i + 1) as usize] == b'\\' {
pcre_escape_scalar(pat, i + 1, true, captures)
} else if pat.as_bytes()[(i + 1) as usize] >= 128 {
(i + 1 + rt::text::scalar_len(pat.as_bytes()[(i + 1) as usize]), Some(rt::text::scalar_at(pat, i + 1)))
} else {
(i + 2, Some(pat.as_bytes()[(i + 1) as usize] as u32))
};
if !is_neg {
if let Some(lo) = cls_prev {
if let Some(hi) = hi_opt {
if lo <= 13 && 13 <= hi && matches!(cr, None) {
cr = Some(i);
}
if lo <= 10 && 10 <= hi && matches!(nl, None) {
nl = Some(i);
}
}
}
}
cls_prev = None;
i = nxt;
continue;
}
if c == b'\\' {
let (nxt, sc_opt) = pcre_escape_scalar(pat, i, true, captures);
if !is_neg {
if matches!(sc_opt, Some(10)) && matches!(nl, None) {
nl = Some(i);
}
if matches!(sc_opt, Some(13)) && matches!(cr, None) {
cr = Some(i);
}
}
cls_prev = sc_opt;
i = nxt;
continue;
}
if c == b'\n' {
if !is_neg && matches!(nl, None) {
nl = Some(i);
}
cls_prev = Some(10);
i += 1;
continue;
}
if c == b'\r' {
if !is_neg && matches!(cr, None) {
cr = Some(i);
}
cls_prev = Some(13);
i += 1;
continue;
}
if c >= 128 {
cls_prev = Some(rt::text::scalar_at(pat, i));
i += rt::text::scalar_len(c);
} else {
cls_prev = Some(c as u32);
i += 1;
}
continue;
}
if x_mode {
let next: u64 = needs_pcre_skip_x(pat, i, true);
if next > i {
i = next;
continue;
}
}
if c == b'\\' {
if i + 1 < pat.len() as u64 && pat.as_bytes()[(i + 1) as usize] == b'Q' {
i += 2;
while i < pat.len() as u64 {
if pat.as_bytes()[i as usize] == b'\\' && i + 1 < pat.len() as u64 && pat.as_bytes()[(i + 1) as usize] == b'E' {
i += 2;
break;
}
if pat.as_bytes()[i as usize] == b'\n' && matches!(nl, None) {
nl = Some(i);
}
if pat.as_bytes()[i as usize] == b'\r' && matches!(cr, None) {
cr = Some(i);
}
i += 1;
}
continue;
}
let (nxt, sc_opt) = pcre_escape_scalar(pat, i, false, captures);
if matches!(sc_opt, Some(10)) && matches!(nl, None) {
nl = Some(i);
}
if matches!(sc_opt, Some(13)) && matches!(cr, None) {
cr = Some(i);
}
i = nxt;
continue;
}
if c == b'\n' {
if matches!(nl, None) {
nl = Some(i);
}
i += 1;
continue;
}
if c == b'\r' {
if matches!(cr, None) {
cr = Some(i);
}
i += 1;
continue;
}
if c == b'[' {
let mut nxt: u64 = i + 1;
let mut nneg: bool = false;
if nxt < pat.len() as u64 && pat.as_bytes()[nxt as usize] == b'^' {
nneg = true;
nxt += 1;
}
cls_neg.push(nneg);
cls_first.push(true);
cls_prev = None;
i = nxt;
continue;
}
if c == b'(' {
if i + 2 < pat.len() as u64 && pat.as_bytes()[(i + 1) as usize] == b'?' && pat.as_bytes()[(i + 2) as usize] == b'#' {
i = skip_inline_comment(pat, i + 3);
continue;
}
if i + 1 < pat.len() as u64 && pat.as_bytes()[(i + 1) as usize] == b'?' {
if i + 2 < pat.len() as u64 && pat.as_bytes()[(i + 2) as usize] == b'|' {
x_stack.push(PcreScanFrame { x_mode, is_branch_reset: true, base_caps: captures, max_caps: captures });
i += 3;
continue;
}
if i + 2 < pat.len() as u64 && pat.as_bytes()[(i + 2) as usize] == b'<' {
if i + 3 < pat.len() as u64 {
let after: u8 = pat.as_bytes()[(i + 3) as usize];
if after != b'=' && after != b'!' {
captures += 1;
}
}
x_stack.push(PcreScanFrame { x_mode, is_branch_reset: false, base_caps: 0, max_caps: 0 });
i += 3;
continue;
}
if i + 2 < pat.len() as u64 && pat.as_bytes()[(i + 2) as usize] == b'P' && i + 3 < pat.len() as u64 {
let pk: u8 = pat.as_bytes()[(i + 3) as usize];
if pk == b'<' {
captures += 1;
x_stack.push(PcreScanFrame { x_mode, is_branch_reset: false, base_caps: 0, max_caps: 0 });
i += 4;
continue;
}
if pk == b'=' {
let mut k: u64 = i + 4;
while k < pat.len() as u64 && pat.as_bytes()[k as usize] != b')' {
k += 1;
}
i = if k < pat.len() as u64 {
k + 1
} else {
pat.len() as u64
};
continue;
}
}
let flags: InlineFlagScan = scan_inline_flags(pat, i + 2);
if let Some((x_change, k, delim)) = flags.group {
if delim == b':' {
x_stack.push(PcreScanFrame { x_mode, is_branch_reset: false, base_caps: 0, max_caps: 0 });
}
if let Some(nx) = x_change {
x_mode = nx;
}
i = k + 1;
continue;
}
x_stack.push(PcreScanFrame { x_mode, is_branch_reset: false, base_caps: 0, max_caps: 0 });
i += 1;
continue;
}
captures += 1;
x_stack.push(PcreScanFrame { x_mode, is_branch_reset: false, base_caps: 0, max_caps: 0 });
i += 1;
continue;
}
if c == b'|' {
let slen: u64 = x_stack.len() as u64;
if slen > 0 {
let mut top: PcreScanFrame = x_stack[(slen - 1) as usize];
if top.is_branch_reset {
if captures > top.max_caps {
top.max_caps = captures;
x_stack[(slen - 1) as usize] = top;
}
captures = top.base_caps;
}
}
i += 1;
continue;
}
if c == b')' {
if let Ok(prev) = x_stack.pop().ok_or(NotFound {}) {
x_mode = prev.x_mode;
if prev.is_branch_reset && prev.max_caps > captures {
captures = prev.max_caps;
}
}
i += 1;
continue;
}
i += 1;
}
PcreBreaks { nl, cr }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct InlineFlagScan {
pub(crate) saw_r: bool,
pub(crate) group: Option<(Option<bool>, u64, u8)>,
}

/// Advance past `(?#...)` starting at the first body byte `at`, stopping after `')'` or `pat.len`.
pub(crate) fn skip_inline_comment(pat: &str, at: u64) -> u64 {
let mut k: u64 = at;
while k < pat.len() as u64 {
let cb: u8 = pat.as_bytes()[k as usize];
if cb == b'\\' && k + 1 < pat.len() as u64 {
k += 2;
} else if cb == b')' {
return k + 1;
} else {
k += 1;
}
}
k
}

/// Scan an inline flag list starting at `at` (just after `(?`).
pub(crate) fn scan_inline_flags(pat: &str, at: u64) -> InlineFlagScan {
let mut k: u64 = at;
let mut x_change: Option<bool> = None;
let mut neg: bool = false;
let mut valid: bool = true;
let mut saw: bool = false;
let mut saw_r: bool = false;
while k < pat.len() as u64 {
let fc: u8 = pat.as_bytes()[k as usize];
if fc == b':' || fc == b')' {
break;
}
if fc == b'-' {
neg = true;
saw = true;
} else if fc == b'x' {
x_change = Some(!neg);
saw = true;
} else if fc == b'R' {
saw_r = true;
saw = true;
} else if pat_is_flag(fc) {
saw = true;
} else {
valid = false;
break;
}
k += 1;
}
let group: Option<(Option<bool>, u64, u8)> = if valid && saw && k < pat.len() as u64 {
Some((x_change, k, pat.as_bytes()[k as usize]))
} else {
None
};
InlineFlagScan { saw_r, group }
}

pub(crate) fn needs_pcre_skip_x(pattern: &str, at: u64, x_mode: bool) -> u64 {
if !x_mode {
return at;
}
let n: u64 = pattern.len() as u64;
let mut k: u64 = at;
while k < n {
let c: u8 = pattern.as_bytes()[k as usize];
if c == b'#' {
while k < n && pattern.as_bytes()[k as usize] != b'\n' {
k += 1;
}
if k < n {
k += 1;
}
} else if c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' || c == 11 || c == 12 {
k += 1;
} else {
break;
}
}
k
}

/// Whether a possessive quantifier (`*+`, `++`, `?+`, or `{m,n}+`) immediately follows at `at`.
pub(crate) fn needs_pcre_possessive_after(pattern: &str, at: u64, x_mode: bool) -> bool {
let n: u64 = pattern.len() as u64;
let k0: u64 = needs_pcre_skip_x(pattern, at, x_mode);
if k0 >= n {
return false;
}
let q: u8 = pattern.as_bytes()[k0 as usize];
if q == b'*' || q == b'+' || q == b'?' {
let k1: u64 = needs_pcre_skip_x(pattern, k0 + 1, x_mode);
return k1 < n && pattern.as_bytes()[k1 as usize] == b'+';
}
if q == b'{' {
let mut k: u64 = k0 + 1;
let d0: u64 = k;
while k < n && pattern.as_bytes()[k as usize] >= b'0' && pattern.as_bytes()[k as usize] <= b'9' {
k += 1;
}
if k == d0 {
return false;
}
if k < n && pattern.as_bytes()[k as usize] == b',' {
k += 1;
while k < n && pattern.as_bytes()[k as usize] >= b'0' && pattern.as_bytes()[k as usize] <= b'9' {
k += 1;
}
}
if k < n && pattern.as_bytes()[k as usize] == b'}' {
let k1: u64 = needs_pcre_skip_x(pattern, k + 1, x_mode);
return k1 < n && pattern.as_bytes()[k1 as usize] == b'+';
}
}
false
}

/// Whether `pattern` uses PCRE-only syntax: lookahead (`(?=...)`, `(?!...)`), lookbehind
/// (`(?<=...)`, `(?<!...)`), atomic groups (`(?>...)`), backreferences (`\1`..`\99`, `\g<10>`,
/// `\g{-1}`, `\g{name}`, `\k<name>`, `\k'name'`, `\k{name}`, `(?P=name)`), `\K`, `\N`, `\Z`, `\e`,
/// `\cX`, `[\b]`, or group possessive quantifiers (`(?:ab)++`), ignoring escapes, nested `[...]`
/// character classes, `(?#...)` comments, and `(?x)` `#` comments.
pub fn needs_pcre(pattern: &str) -> bool {
needs_pcre_scan(pattern, false)
}

/// Whether `pattern` requires `PcreMatcher` when `-P` is explicitly active (either because Rust
/// `regex-syntax` refuses it or because PCRE2 assigns different semantics, e.g. UCP `[[:...:]]`,
/// `\v`/`\V`, `\<`/`\>`, `\p{...}`, `[...]` set operators, or nullable unbounded repeats).
pub fn pcre_only_semantics(pattern: &str) -> bool {
needs_pcre_scan(pattern, true) || pcre_has_nullable_repeat(pattern)
}

/// Whether `pattern` parses with an unbounded repeat whose body can match empty, where PCRE2
/// backtracking differs from Pike's RE2/Rust repeat semantics. Brace quantifiers are already
/// routed by `needs_pcre_scan(pattern, true)`; parse errors return `false` for the caller.
pub(crate) fn pcre_has_nullable_repeat(pattern: &str) -> bool {
if rt::bytes::find_byte2(pattern.as_bytes(), 0, pattern.len() as u64, b'*', b'+') >= pattern.len() as u64 {
return false;
}
let Ok(parsed) = parse_runtime(pattern) else {
return false;
};
for i in 0..parsed.parts.len() as u64 {
if let Part::Repeat { body, max, .. } = &parsed.parts[i as usize] {
if *max == u64::MAX && pat_least(&parsed.parts, *body) == 0 {
return true;
}
}
}
false
}

pub(crate) fn pcre_is_rust_brace_quant(text: &str, at: u64, x_mode: bool) -> bool {
let mut k: u64 = needs_pcre_skip_x(text, at + 1, x_mode);
let d0: u64 = k;
while k < text.len() as u64 && text.as_bytes()[k as usize] >= b'0' && text.as_bytes()[k as usize] <= b'9' {
k += 1;
}
if k == d0 {
return false;
}
k = needs_pcre_skip_x(text, k, x_mode);
if k < text.len() as u64 && text.as_bytes()[k as usize] == b',' {
k = needs_pcre_skip_x(text, k + 1, x_mode);
while k < text.len() as u64 && text.as_bytes()[k as usize] >= b'0' && text.as_bytes()[k as usize] <= b'9' {
k += 1;
}
k = needs_pcre_skip_x(text, k, x_mode);
}
k < text.len() as u64 && text.as_bytes()[k as usize] == b'}'
}

pub(crate) fn needs_pcre_scan(pattern: &str, explicit_pcre: bool) -> bool {
let (found, nested) = needs_pcre_scan_mode(pattern, explicit_pcre, false);
if found {
return true;
}
// `[` nested inside `[...]` is Rust's class syntax, but PCRE2 reads it literally. When the
// Rust reading leaves a class open the text is not a Rust regex at all, so re-read it flat and
// still see a trailing `\1` such as the one in `([a[])\1`.
if !explicit_pcre && nested {
let (flat_found, _) = needs_pcre_scan_mode(pattern, explicit_pcre, true);
return flat_found;
}
false
}

/// The scan itself: `flat` reads `[` inside `[...]` as an ordinary member (PCRE2's rule) instead
/// of opening Rust's nested class, and the second return says whether a nested class was opened
/// and left unclosed.
pub(crate) fn needs_pcre_scan_mode(pattern: &str, explicit_pcre: bool, flat: bool) -> (bool, bool) {
let n: u64 = pattern.len() as u64;
let mut i: u64 = 0;
let mut cls_first: Vec<bool> = Vec::new();
let mut x_mode: bool = false;
let mut x_stack: Vec<bool> = Vec::new();
let mut saw_nested: bool = false;
let max_depth: u64 = if explicit_pcre {
PAT_DEPTH
} else {
PCRE_MAX_DEPTH
};
while i < n {
let b: u8 = pattern.as_bytes()[i as usize];
let depth: u64 = cls_first.len() as u64;
if depth > 0 {
let first: bool = cls_first[(depth - 1) as usize];
if b == b'\\' && i + 1 < n {
let esc: u8 = pattern.as_bytes()[(i + 1) as usize];
if esc == b'Q' || esc == b'E' || esc == b'h' || esc == b'H' || esc == b'e' || esc == b'c' || esc == b'b' {
return (true, saw_nested);
}
if explicit_pcre && (esc == b'v' || esc == b'V' || esc == b'<' || esc == b'>' || esc == b'p' || esc == b'P' || esc == b'w' || esc == b'W' || esc == b's' || esc == b'S' || (esc >= b'0' && esc <= b'9')) {
return (true, saw_nested);
}
i += 2;
cls_first[(depth - 1) as usize] = false;
continue;
}
if b == b'[' && i + 1 < n {
if explicit_pcre {
return (true, saw_nested);
}
let nb: u8 = pattern.as_bytes()[(i + 1) as usize];
if nb == b':' || nb == b'.' || nb == b'=' {
if let Some(close) = pat_posix_find_bracket_end(pattern, i + 2, nb) {
i = close + 2;
cls_first[(depth - 1) as usize] = false;
continue;
}
}
cls_first[(depth - 1) as usize] = false;
i += 1;
if flat {
continue;
}
saw_nested = true;
if i < n && pattern.as_bytes()[i as usize] == b'^' {
i += 1;
}
cls_first.push(true);
continue;
}
if explicit_pcre && (b == b'&' || b == b'-' || b == b'~') && i + 1 < n && pattern.as_bytes()[(i + 1) as usize] == b {
return (true, saw_nested);
}
if b == b']' && !first {
let _ = cls_first.pop().ok_or(NotFound {});
i += 1;
continue;
}
cls_first[(depth - 1) as usize] = false;
i += 1;
continue;
}
if x_mode {
let next: u64 = needs_pcre_skip_x(pattern, i, true);
if next > i {
i = next;
continue;
}
}
if explicit_pcre && b == b'$' {
// PCRE2's `$` matches before one final newline, unlike Rust's end-of-text anchor.
return (true, saw_nested);
}
if b == b'\\' {
if i + 1 < n {
let nb: u8 = pattern.as_bytes()[(i + 1) as usize];
if (nb >= b'1' && nb <= b'9') || nb == b'K' || nb == b'Z' || nb == b'Q' || nb == b'E' || nb == b'h' || nb == b'H' || nb == b'R' || nb == b'X' || nb == b'G' || nb == b'N' || nb == b'e' || nb == b'c' {
return (true, saw_nested);
}
if explicit_pcre && (nb == b'v' || nb == b'V' || nb == b'<' || nb == b'>' || nb == b'p' || nb == b'P' || nb == b'w' || nb == b'W' || nb == b's' || nb == b'S' || nb == b'b' || nb == b'B') {
return (true, saw_nested);
}
if nb == b'k' && i + 2 < n {
let d: u8 = pattern.as_bytes()[(i + 2) as usize];
if d == b'<' || d == b'\'' || d == b'{' {
return (true, saw_nested);
}
}
if nb == b'g' && i + 2 < n {
let d: u8 = pattern.as_bytes()[(i + 2) as usize];
if (d >= b'0' && d <= b'9') || d == b'+' || d == b'-' || d == b'{' || d == b'<' || d == b'\'' {
return (true, saw_nested);
}
}
if explicit_pcre && nb == b'0' && i + 2 < n {
let d: u8 = pattern.as_bytes()[(i + 2) as usize];
if d >= b'0' && d <= b'7' {
return (true, saw_nested);
}
}
if !flat && nb == b'b' && i + 2 < n && pattern.as_bytes()[(i + 2) as usize] == b'{' {
if let Some((_, next)) = pat_named_word_bound(pattern, i + 2) {
i = next;
continue;
}
}
i += 2;
} else {
i += 1;
}
continue;
}
if b == b'{' {
if explicit_pcre || !pcre_is_rust_brace_quant(pattern, i, x_mode) {
return (true, saw_nested);
}
}
if explicit_pcre && (b == b'*' || b == b'+' || b == b'?') {
let k1: u64 = needs_pcre_skip_x(pattern, i + 1, x_mode);
if k1 < n && pattern.as_bytes()[k1 as usize] == b'+' {
return (true, saw_nested);
}
}
if b == b'[' {
i += 1;
if i < n && pattern.as_bytes()[i as usize] == b'^' {
i += 1;
}
cls_first.push(true);
continue;
}
if b == b'(' {
if i + 2 < n && pattern.as_bytes()[(i + 1) as usize] == b'?' {
let c2: u8 = pattern.as_bytes()[(i + 2) as usize];
if c2 == b'=' || c2 == b'!' || c2 == b'>' || c2 == b'|' {
return (true, saw_nested);
}
if c2 == b'<' && i + 3 < n {
let c3: u8 = pattern.as_bytes()[(i + 3) as usize];
if c3 == b'=' || c3 == b'!' {
return (true, saw_nested);
}
}
if c2 == b'P' && i + 3 < n && pattern.as_bytes()[(i + 3) as usize] == b'=' {
return (true, saw_nested);
}
if c2 == b'#' {
i = skip_inline_comment(pattern, i + 3);
continue;
}
let flags: InlineFlagScan = scan_inline_flags(pattern, i + 2);
// `R` is the regular dialect's CRLF flag; under `-P` it is `(?R)` recursion,
// which the PCRE compiler must see itself so it can refuse it.
if explicit_pcre && flags.saw_r {
return (true, saw_nested);
}
if let Some((x_change, k, delim)) = flags.group {
if delim == b':' {
if x_stack.len() as u64 + 1 >= max_depth {
return (true, saw_nested);
}
x_stack.push(x_mode);
}
if let Some(nx) = x_change {
x_mode = nx;
}
i = k + 1;
continue;
}
}
if x_stack.len() as u64 + 1 >= max_depth {
return (true, saw_nested);
}
x_stack.push(x_mode);
i += 1;
continue;
}
if b == b')' {
if let Ok(prev_x) = x_stack.pop().ok_or(NotFound {}) {
x_mode = prev_x;
}
if needs_pcre_possessive_after(pattern, i + 1, x_mode) {
return (true, saw_nested);
}
i += 1;
continue;
}
i += 1;
}
(false, saw_nested && !cls_first.is_empty())
}
