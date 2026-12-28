//! `apps/blood-sd/compile.blood`.
use crate::*;

pub(crate) fn shorthand_bits(b: u8) -> Option<(u64, u64)> {
if b == b'd' {
Some((0x03FF_0000_0000_0000, 0))
} else if b == b'w' {
Some((0x03FF_0000_0000_0000, 0x07FF_FFFE_87FF_FFFE))
} else {
None
}
}

pub(crate) fn parse_group_open(s: &str, i: u64) -> Option<(u64, u64, u64)> {
if i >= s.len() as u64 || s.as_bytes()[i as usize] != 40 {
return None;
}
let j: u64 = i + 1;
if j >= s.len() as u64 {
return None;
}
if s.as_bytes()[j as usize] != 63 {
return Some((j, 0, 0));
}
let k: u64 = if j + 1 < s.len() as u64 && s.as_bytes()[(j + 1) as usize] == b'<' {
j + 2
} else if j + 2 < s.len() as u64 && s.as_bytes()[(j + 1) as usize] == b'P' && s.as_bytes()[(j + 2) as usize] == b'<' {
j + 3
} else {
return None;
};
if k >= s.len() as u64 || !(is_ascii_alpha(s.as_bytes()[k as usize]) || s.as_bytes()[k as usize] == b'_') {
return None;
}
let mut end: u64 = k + 1;
while end < s.len() as u64 && is_ident(s.as_bytes()[end as usize]) {
end = end + 1;
}
if end >= s.len() as u64 || s.as_bytes()[end as usize] != b'>' {
return None;
}
Some((end + 1, k, end))
}

pub(crate) fn parse_ascii_class(s: &str, from: u64) -> Option<(u64, u64, u64)> {
let (e, lo, hi, _) = parse_ascii_class_ex(s, from, false)?;
Some((e, lo, hi))
}

pub(crate) fn parse_ascii_class_ex(s: &str, from: u64, allow_short: bool) -> Option<(u64, u64, u64, bool)> {
if from + 1 >= s.len() as u64 {
return None;
}
if allow_short && s.as_bytes()[from as usize] == b'\\' {
let (lo, hi) = shorthand_bits(s.as_bytes()[(from + 1) as usize])?;
return Some((from + 2, lo, hi, true));
}
if s.as_bytes()[from as usize] != b'[' {
return None;
}
let mut i: u64 = from + 1;
let first: u8 = s.as_bytes()[i as usize];
if first == 94 || first == b']' {
return None;
}
let mut lo: u64 = 0;
let mut hi: u64 = 0;
let mut uni: bool = false;
while i < s.len() as u64 && s.as_bytes()[i as usize] != b']' {
let b: u8 = s.as_bytes()[i as usize];
if b == b'\\' && allow_short && i + 1 < s.len() as u64 {
if i + 2 < s.len() as u64 && s.as_bytes()[(i + 2) as usize] == b'-' && i + 3 < s.len() as u64 && s.as_bytes()[(i + 3) as usize] != b']' {
return None;
}
let (slo, shi) = shorthand_bits(s.as_bytes()[(i + 1) as usize])?;
lo = lo | slo;
hi = hi | shi;
uni = true;
i = i + 2;
continue;
}
if b < 0x20 || b > 0x7e || b == b'\\' || b == b'[' || b == b'&' || b == b'~' {
return None;
}
if i + 2 < s.len() as u64 && s.as_bytes()[(i + 1) as usize] == b'-' && s.as_bytes()[(i + 2) as usize] != b']' {
let e: u8 = s.as_bytes()[(i + 2) as usize];
if b == b'-' || e == b'-' || e < 0x20 || e > 0x7e || e == b'\\' || e == b'[' || e == b'&' || e == b'~' || e < b {
return None;
}
let mut c: u64 = b as u64;
let end_c: u64 = e as u64;
while c <= end_c {
if c < 64 {
lo = lo | (1u64 << c);
} else {
hi = hi | (1u64 << (c - 64));
}
c = c + 1;
}
i = i + 3;
} else {
if b == b'-' && i + 1 < s.len() as u64 && s.as_bytes()[(i + 1) as usize] == b'-' {
return None;
}
let c: u64 = b as u64;
if c < 64 {
lo = lo | (1u64 << c);
} else {
hi = hi | (1u64 << (c - 64));
}
i = i + 1;
}
}
if i >= s.len() as u64 || s.as_bytes()[i as usize] != b']' || (lo == 0 && hi == 0) {
return None;
}
Some((i + 1, lo, hi, uni))
}

pub(crate) fn parse_ascii_class_plus_ex(s: &str, from: u64, allow_short: bool) -> Option<(u64, u64, u64, bool)> {
let (end, lo, hi, uni) = parse_ascii_class_ex(s, from, allow_short)?;
if end >= s.len() as u64 || s.as_bytes()[end as usize] != b'+' {
return None;
}
if end + 1 < s.len() as u64 && s.as_bytes()[(end + 1) as usize] == b'?' {
return None;
}
Some((end + 1, lo, hi, uni))
}

#[derive(Debug)]
pub(crate) struct PivotSpec {
pub(crate) l_lo: u64,
pub(crate) l_hi: u64,
pub(crate) pivot: u8,
pub(crate) r_lo: u64,
pub(crate) r_hi: u64,
pub(crate) n1_lo: u64,
pub(crate) n1_hi: u64,
pub(crate) n2_lo: u64,
pub(crate) n2_hi: u64,
pub(crate) needs_ascii: bool,
}

pub(crate) fn parse_pivot_pair(find: &str) -> Option<PivotSpec> {
let (b1, n1_lo, n1_hi) = parse_group_open(find, 0)?;
let (e1, l_lo, l_hi, u1) = parse_ascii_class_plus_ex(find, b1, true)?;
if e1 + 3 >= find.len() as u64 || find.as_bytes()[e1 as usize] != 41 {
return None;
}
let pivot: u8 = find.as_bytes()[(e1 + 1) as usize];
if pivot < 0x20 || pivot > 0x7e || is_meta(pivot) || ascii_bits_has(l_lo, l_hi, pivot) {
return None;
}
let (b2, n2_lo, n2_hi) = parse_group_open(find, e1 + 2)?;
if n1_hi > n1_lo && n2_hi > n2_lo && &find[n1_lo as usize..n1_hi as usize] == &find[n2_lo as usize..n2_hi as usize] {
return None;
}
let (e2, r_lo, r_hi, u2) = parse_ascii_class_plus_ex(find, b2, true)?;
if e2 + 1 != find.len() as u64 || find.as_bytes()[e2 as usize] != 41 || ascii_bits_has(r_lo, r_hi, pivot) {
return None;
}
Some(PivotSpec { l_lo, l_hi, pivot, r_lo, r_hi, n1_lo, n1_hi, n2_lo, n2_hi, needs_ascii: u1 || u2 })
}

pub(crate) fn parse_pivot_template(raw: &str) -> Option<Vec<CapPart>> {
parse_pivot_template_named(raw, "", "")
}

pub(crate) fn parse_pivot_template_named(raw: &str, n1: &str, n2: &str) -> Option<Vec<CapPart>> {
parse_template_parts(raw, false, |s: &str, lo, hi| {
let key = &s[lo as usize..hi as usize];
if key == "0" {
Ok(0)
} else if key == "1" || (!n1.is_empty() && key == n1) {
Ok(1)
} else if key == "2" || (!n2.is_empty() && key == n2) {
Ok(2)
} else {
Err(Str::lit("unsupported pivot capture group"))
}
}).ok()
}

pub(crate) fn detect_pivot_swap_byte(parts: &Vec<CapPart>) -> Option<u8> {
if parts.len() == 3 && matches!(parts[0], CapPart::Group(1)) && matches!(parts[2], CapPart::Group(2)) {
if let CapPart::Literal(text) = &parts[1] && text.len() == 1 {
return Some(text.as_bytes()[0]);
}
}
None
}

pub(crate) fn is_plain_literal(s: &str) -> bool {
'find_4: { for i in 0..s.len() as u64 {
if is_meta(s.as_bytes()[i as usize]) {
break 'find_4 false;
}
}
true
 }
}

pub(crate) fn is_plain_ascii_lit(b: u8) -> bool {
b >= 1 && b <= b'~' && !is_meta(b)
}

/// Recognizes `FixedLit(BODY)FixedLit` with one unquantified capturing group and no nested groups,
/// inline flags, unescaped alternation, or lazy quantifiers inside `BODY`.
pub(crate) fn detect_fixed_single_cap(pat: &str) -> Option<(u64, u64)> {
let mut i: u64 = 0;
while i < pat.len() as u64 && pat.as_bytes()[i as usize] != 40 {
if !is_plain_ascii_lit(pat.as_bytes()[i as usize]) {
return None;
}
i = i + 1;
}
if i >= pat.len() as u64 {
return None;
}
let pre: u64 = i;
i = i + 1;
if i >= pat.len() as u64 || pat.as_bytes()[i as usize] == 63 {
return None;
}
let mut in_class: bool = false;
let mut class_first: bool = false;
let mut found_close: bool = false;
while i < pat.len() as u64 {
let b: u8 = pat.as_bytes()[i as usize];
if b == b'\\' {
if i + 1 >= pat.len() as u64 {
return None;
}
i = i + 2;
if in_class {
class_first = false;
}
continue;
}
if in_class {
if b == b'[' {
return None;
}
if b == b']' && !class_first {
in_class = false;
i = i + 1;
continue;
}
class_first = false;
i = i + 1;
continue;
}
if b == b'[' {
in_class = true;
i = i + 1;
if i < pat.len() as u64 && pat.as_bytes()[i as usize] == 94 {
i = i + 1;
}
class_first = true;
continue;
}
if b == 40 || b == 124 {
return None;
}
if (b == 42 || b == b'+' || b == 63 || b == b'}') && i + 1 < pat.len() as u64 && pat.as_bytes()[(i + 1) as usize] == 63 {
return None;
}
if b == 41 {
found_close = true;
i = i + 1;
break;
}
i = i + 1;
}
if !found_close || in_class {
return None;
}
let suf_start: u64 = i;
while i < pat.len() as u64 {
if !is_plain_ascii_lit(pat.as_bytes()[i as usize]) {
return None;
}
i = i + 1;
}
Some((pre, pat.len() as u64 - suf_start))
}

pub(crate) fn ascii_word_edges(s: &str) -> bool {
!s.is_empty() && is_ident(s.as_bytes()[0]) && is_ident(s.as_bytes()[s.len() - 1])
}

pub(crate) fn has_seq(s: &str, sub: &str) -> bool {
rt::bytes::find(s.as_bytes(), 0, s.len() as u64, sub.as_bytes()) < s.len() as u64
}

pub(crate) fn has_unescaped_dollar(pat: &str) -> bool {
let mut i: u64 = 0;
while i < pat.len() as u64 {
let b: u8 = pat.as_bytes()[i as usize];
if b == b'\\' {
i = i + 2;
continue;
}
if b == 36 {
return true;
}
i = i + 1;
}
false
}

pub(crate) fn has_inline_neg_m(pat: &str) -> bool {
let mut i: u64 = 0;
while i + 3 < pat.len() as u64 {
if pat.as_bytes()[i as usize] == b'\\' {
i += 2;
continue;
}
if pat.as_bytes()[i as usize] == b'(' && pat.as_bytes()[(i + 1) as usize] == b'?' {
let mut j: u64 = i + 2;
let mut neg: bool = false;
while j < pat.len() as u64 && pat.as_bytes()[j as usize] != b')' && pat.as_bytes()[j as usize] != b':' {
let c: u8 = pat.as_bytes()[j as usize];
if c == b'-' {
neg = true;
} else if c == b'm' && neg {
return true;
} else if c != b'i' && c != b'm' && c != b's' && c != b'u' && c != b'U' && c != b'x' && c != b'R' {
break;
}
j += 1;
}
}
i += 1;
}
false
}

/// True when `pat` enables global multiline `(?m)` in its leading inline flag group(s) and never
/// disables it (`(?-m)`), so every unescaped `$` matches before `\n` as well as EOF.
pub(crate) fn is_global_multiline(pat: &str) -> bool {
if has_inline_neg_m(pat) {
return false;
}
let mut i: u64 = 0;
let mut saw_m: bool = false;
while i + 2 < pat.len() as u64 && pat.as_bytes()[i as usize] == 40 && pat.as_bytes()[(i + 1) as usize] == 63 {
let mut j: u64 = i + 2;
let mut neg: bool = false;
let mut group_m: bool = false;
let mut ok_flag: bool = true;
while j < pat.len() as u64 && pat.as_bytes()[j as usize] != 41 {
let c: u8 = pat.as_bytes()[j as usize];
if c == b'-' {
neg = true;
} else if c == 109 {
if !neg {
group_m = true;
} else {
return false;
}
} else if c == 105 || c == 115 || c == 117 || c == 85 || c == 120 || c == 82 {} else {
ok_flag = false;
break;
}
j = j + 1;
}
if !ok_flag || j >= pat.len() as u64 || pat.as_bytes()[j as usize] != 41 {
break;
}
if group_m {
saw_m = true;
}
i = j + 1;
}
saw_m
}

/// Escapes regex metacharacters while copying non-meta UTF-8 runs whole.
pub(crate) fn escape_regex(s: &str) -> Str {
let mut out: Str = Str::with_capacity(s.len() + 8);
let mut i: u64 = 0;
while i < s.len() as u64 {
let start: u64 = i;
while i < s.len() as u64 && !is_meta(s.as_bytes()[i as usize]) {
i = i + 1;
}
if i > start {
out.push_str(&s[start as usize..i as usize]);
}
if i < s.len() as u64 {
out.push_str("\\");
out.push_str(&s[i as usize..(i + 1) as usize]);
i = i + 1;
}
}
out
}

/// Parses `-f`/`--flags` tokens (`c` case-sensitive, `e` disable multi-line, `i` ignore-case,
/// `m` multi-line [default], `s` dot matches newline, `w` whole-word).
pub fn parse_flags(groups: &Vec<Str>) -> Result<Flags, SdError> {
let mut f = Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false };
for g in groups.iter() {
let mut i: u64 = 0;
while i < g.len() as u64 {
let b: u8 = g.as_bytes()[i as usize];
if b == b'i' {
f.ignore_case = true;
i += 1;
} else if b == b'c' {
f.ignore_case = false;
i += 1;
} else if b == b'm' {
f.multiline = true;
i += 1;
} else if b == b'e' {
f.multiline = false;
i += 1;
} else if b == b's' {
f.dot_all = true;
i += 1;
} else if b == b'w' {
f.whole_word = true;
i += 1;
} else {
let w: u64 = rt::text::decode_char(g, i).len;
let end: u64 = if w > 0 && i + w <= g.len() as u64 {
i + w
} else {
i + 1
};
return Err(SdError::BadFlag(Str::from(&g[i as usize..end as usize])));
}
}
}
Ok(f)
}

/// Shared `$`-template scanner (`$$`, `$key`, `${key}`, and optionally bare/trailing `$`).
/// Fails with `regex.Refused` on disallowed bare/trailing `$`, unclosed `${` (including bytes
/// outside `pkg/regex`'s braced-key alphabet), empty `${}`, or a key rejected by `resolve_key`.
pub(crate) fn parse_template_parts(raw: &str, allow_bare_dollar: bool, mut resolve_key: impl FnMut(&str, u64, u64) -> Result<u64, Str>) -> Result<Vec<CapPart>, heme_regex::Refused> {
let mut parts: Vec<CapPart> = Vec::new();
let mut lit: Str = Str::with_capacity(raw.len());
let mut i: u64 = 0;
while i < raw.len() as u64 {
let next: u64 = rt::bytes::find_byte(raw.as_bytes(), i, raw.len() as u64, 36);
if next > i {
lit.push_str(&raw[i as usize..next as usize]);
i = next;
continue;
}
if i + 1 >= raw.len() as u64 {
if !allow_bare_dollar {
return Err(heme_regex::Refused { from: i, to: raw.len() as u64, why: Str::lit("bare trailing `$` in replacement template") });
}
lit.push_str("$");
break;
}
let c: u8 = raw.as_bytes()[(i + 1) as usize];
if c == 36 {
lit.push_str("$");
i = i + 2;
continue;
}
let mut key_lo: u64 = 0;
let mut key_hi: u64 = 0;
let mut next_i: u64 = 0;
if c == b'{' {
let mut close: u64 = i + 2;
while close < raw.len() as u64 {
let kb: u8 = raw.as_bytes()[close as usize];
if kb < 128 && !is_ident(kb) && kb != b'.' && kb != b'[' && kb != b']' {
break;
}
close = close + 1;
}
if close >= raw.len() as u64 || raw.as_bytes()[close as usize] != b'}' {
return Err(heme_regex::Refused { from: i, to: raw.len() as u64, why: Str::lit("unclosed `${` capture reference in replacement template") });
}
if close == i + 2 {
return Err(heme_regex::Refused { from: i, to: close + 1, why: Str::lit("empty `${}` capture reference in replacement template") });
}
key_lo = i + 2;
key_hi = close;
next_i = close + 1;
} else if is_ident(c) {
let mut end: u64 = i + 2;
while end < raw.len() as u64 && is_ident(raw.as_bytes()[end as usize]) {
end = end + 1;
}
key_lo = i + 1;
key_hi = end;
next_i = end;
} else {
if !allow_bare_dollar {
return Err(heme_regex::Refused { from: i, to: i + 1, why: Str::lit("bare `$` in replacement template") });
}
lit.push_str("$");
i = i + 1;
continue;
}
let idx: u64 = match resolve_key(raw, key_lo, key_hi) {
Ok(v) => v,
Err(why) => return Err(heme_regex::Refused { from: i, to: next_i, why: why.clone() }),
};
if !lit.is_empty() {
parts.push(CapPart::Literal(lit));
lit = Str::new();
}
parts.push(CapPart::Group(idx));
i = next_i;
}
if !lit.is_empty() {
parts.push(CapPart::Literal(lit));
}
Ok(parts)
}

/// Parses a non-capture replacement template (`$$`, `$0`, `${0}`, bare `$`) for the fast DFA /
/// SIMD paths; returns `None` when numbered/named captures or template errors need `compile_cap_template`.
pub(crate) fn parse_simple_template(raw: &str) -> Option<Vec<ReplPart>> {
let cap_parts: Vec<CapPart> = match parse_template_parts(raw, true, |s: &str, lo, hi| if &s[lo as usize..hi as usize] == "0" {
Ok(0)
} else {
Err(Str::lit("capture group requires full template"))
}) { Ok(v) => v, Err(heme_regex::Refused { .. }) => return None, };
let mut parts: Vec<ReplPart> = Vec::with_capacity(cap_parts.len());
for p in cap_parts.iter() {
match p {
CapPart::Literal(text) => parts.push(ReplPart::Literal(rt::owned(&text))),
CapPart::Group(..) => parts.push(ReplPart::FullMatch),
}
}
Some(parts)
}

pub(crate) fn parse_decimal_key(s: &str) -> Option<u64> {
if s.is_empty() {
return None;
}
let mut v: u64 = 0;
for i in 0..s.len() as u64 {
let b: u8 = s.as_bytes()[i as usize];
if !is_digit(b) {
return None;
}
let d: u64 = (b - 48) as u64;
if v > (u64::MAX - d) / 10 {
return None;
}
v = v * 10 + d;
}
Some(v)
}

/// Validates and compiles a replacement capture template once against `matcher`'s capture groups,
/// reusing the parsed parts and propagating malformed syntax, out-of-range indices, and unknown
/// names explicitly as `SdError.BadTemplate`.
pub(crate) fn compile_cap_template(raw: &str, matcher: &heme_regex::Matcher) -> Result<Vec<CapPart>, SdError> {
let captures: u64 = matcher.capture_names().len() as u64;
Ok(match parse_template_parts(raw, true, |s: &str, lo, hi| {
let key = &s[lo as usize..hi as usize];
match parse_decimal_key(key) {
Some(idx) => {
if idx > captures {
Err(Str::lit("capture group index out of range in replacement template"))
} else {
Ok(idx)
}
},
None => match matcher.capture_index(key) {
Some(idx) => Ok(idx),
None => Err(Str::lit("unknown capture group name in replacement template")),
},
}
}) { Ok(v) => v, Err(heme_regex::Refused { from, to, why }) => return Err(SdError::BadTemplate(rt::text(&[&why, &" (bytes ", &from, &"..", &to, &")"]))), })
}

pub(crate) fn build_pattern(find: &str, fixed: bool, flags: Flags) -> Str {
let core: Str = if fixed {
escape_regex(find)
} else {
rt::owned(&find)
};
let wrapped: Str = if flags.whole_word {
rt::text(&[&"\\b(?:", &core, &")\\b"])
} else {
core
};
if fixed {
return if flags.ignore_case {
rt::text(&[&"(?i)", &wrapped])
} else {
wrapped
};
}
if !flags.ignore_case && !flags.multiline && !flags.dot_all {
return wrapped;
}
if flags.ignore_case && !flags.multiline && !flags.dot_all && !flags.whole_word && !wrapped.is_empty() && wrapped.as_bytes()[0] == b'^' {
let rest = &wrapped[1..wrapped.len()];
return rt::text(&[&"^(?i)", &rest]);
}
let mut pfx: Str = Str::with_capacity(6);
pfx.push_str("(?");
if flags.ignore_case {
pfx.push_str("i");
}
if flags.multiline {
pfx.push_str("m");
}
if flags.dot_all {
pfx.push_str("s");
}
pfx.push_str(")");
rt::text(&[&pfx, &wrapped])
}

pub(crate) fn flatten_template(template: &Vec<ReplPart>, matched: &str) -> Str {
let mut flat: Str = Str::with_capacity(matched.len() + 16);
for p in template.iter() {
match p {
ReplPart::Literal(text) => flat.push_str(text),
ReplPart::FullMatch => flat.push_str(matched),
}
}
flat
}

pub(crate) fn single_literal_repl(template: &Vec<ReplPart>) -> Option<Str> {
if template.is_empty() {
return Some(Str::new());
}
if template.len() == 1 && let ReplPart::Literal(text) = &template[0] {
return Some(rt::owned(&text));
}
None
}

pub(crate) fn ascii_lower_byte(b: u8) -> u8 {
if b >= b'A' && b <= b'Z' {
b + 32
} else {
b
}
}

pub(crate) fn is_ascii_alpha(b: u8) -> bool {
(b >= b'a' && b <= b'z') || (b >= b'A' && b <= b'Z')
}

pub(crate) fn is_prefix_free_lit_alt(find: &str, ignore_case: bool) -> bool {
let mut starts: Vec<u64> = Vec::new();
let mut ends: Vec<u64> = Vec::new();
let mut cur: u64 = 0;
let mut i: u64 = 0;
while i <= find.len() as u64 {
if i == find.len() as u64 || find.as_bytes()[i as usize] == 124 {
if i == cur || starts.len() >= 32 {
return false;
}
starts.push(cur);
ends.push(i);
cur = i + 1;
} else {
let b: u8 = find.as_bytes()[i as usize];
if is_meta(b) {
return false;
}
if ignore_case {
let lb: u8 = ascii_lower_byte(b);
if b >= 128 || lb == b'k' || lb == b's' {
return false;
}
}
}
i = i + 1;
}
if starts.len() < 2 {
return false;
}
for a in 0..starts.len() as u64 {
let a_lo: u64 = starts[a as usize];
let a_len: u64 = ends[a as usize] - a_lo;
for b in (a + 1)..starts.len() as u64 {
let b_lo: u64 = starts[b as usize];
if a_len > ends[b as usize] - b_lo {
continue;
}
let mut same: bool = true;
for k in 0..a_len {
let ca: u8 = find.as_bytes()[(a_lo + k) as usize];
let cb: u8 = find.as_bytes()[(b_lo + k) as usize];
if (if ignore_case {
ascii_lower_byte(ca)
} else {
ca
}) != (if ignore_case {
ascii_lower_byte(cb)
} else {
cb
}) {
same = false;
break;
}
}
if same {
return false;
}
}
}
true
}

pub(crate) fn parse_litchain_engine(find: &str, repl: &str) -> Option<Engine> {
let mut i: u64 = 0;
while i < find.len() as u64 && is_plain_ascii_lit(find.as_bytes()[i as usize]) && find.as_bytes()[i as usize] != NL {
i = i + 1;
}
if i == 0 || i >= find.len() as u64 {
return None;
}
let lead: Str = Str::from(&find[..i as usize]);
let mut c_lo: [u64; 4] = [0u64; 4];
let mut c_hi: [u64; 4] = [0u64; 4];
let mut seg_cap: [u64; 4] = [0u64; 4];
let mut seps: Vec<Str> = Vec::new();
let mut seg_cnt: u64 = 0;
let mut cap_cnt: u64 = 0;
let mut min_len: u64 = lead.len() as u64;
let mut cn_lo: [u64; 4] = [0u64; 4];
let mut cn_hi: [u64; 4] = [0u64; 4];
while i < find.len() as u64 {
if seg_cnt >= 4 {
return None;
}
let grouped: bool = find.as_bytes()[i as usize] == 40;
let mut nlo: u64 = 0;
let mut nhi: u64 = 0;
if grouped {
let (bi, a, b) = parse_group_open(find, i)?;
i = bi;
nlo = a;
nhi = b;
}
let (ce, lo, hi, _) = parse_ascii_class_plus_ex(find, i, false)?;
let mut lead_escapes: bool = false;
for li in 0..lead.len() as u64 {
if !ascii_bits_has(lo, hi, lead.as_bytes()[li as usize]) {
lead_escapes = true;
break;
}
}
if !lead_escapes {
return None;
}
i = ce;
if grouped {
if i >= find.len() as u64 || find.as_bytes()[i as usize] != 41 {
return None;
}
if nhi > nlo {
for p in 0..cap_cnt {
if cn_hi[p as usize] > cn_lo[p as usize] && &find[cn_lo[p as usize] as usize..cn_hi[p as usize] as usize] == &find[nlo as usize..nhi as usize] {
return None;
}
}
}
cn_lo[cap_cnt as usize] = nlo;
cn_hi[cap_cnt as usize] = nhi;
i = i + 1;
cap_cnt = cap_cnt + 1;
seg_cap[seg_cnt as usize] = cap_cnt;
}
c_lo[seg_cnt as usize] = lo;
c_hi[seg_cnt as usize] = hi;
min_len = min_len + 1;
let sep_s: u64 = i;
while i < find.len() as u64 && is_plain_ascii_lit(find.as_bytes()[i as usize]) && find.as_bytes()[i as usize] != NL {
i = i + 1;
}
if (i < find.len() as u64 && i == sep_s) || (i > sep_s && ascii_bits_has(lo, hi, find.as_bytes()[sep_s as usize])) {
return None;
}
seps.push(Str::from(&find[sep_s as usize..i as usize]));
min_len = min_len + (i - sep_s);
seg_cnt = seg_cnt + 1;
}
if seg_cnt == 0 {
return None;
}
let parts: Vec<CapPart> = match parse_template_parts(repl, false, |s: &str, lo, hi| {
let key = &s[lo as usize..hi as usize];
if key == "0" {
return Ok(0);
}
if key.len() == 1 && key.as_bytes()[0] >= b'1' && key.as_bytes()[0] <= b'4' && ((key.as_bytes()[0] - b'0') as u64) <= cap_cnt {
return Ok((key.as_bytes()[0] - b'0') as u64);
}
for p in 0..cap_cnt {
if cn_hi[p as usize] > cn_lo[p as usize] && key == &find[cn_lo[p as usize] as usize..cn_hi[p as usize] as usize] {
return Ok(p + 1);
}
}
Err(Str::lit("unsupported litchain capture"))
}) { Ok(v) => v, Err(heme_regex::Refused { .. }) => return None, };
let (k1, k2) = if lead.len() >= 2 {
rt::bytes::find_pair_offsets(lead.as_bytes())
} else {
(0, 0)
};
let c1: u8 = lead.as_bytes()[k1 as usize];
let c2: u8 = lead.as_bytes()[k2 as usize];
Some(Engine::LitChain { lead, k1, k2, c1, c2, seg_cnt, c_lo, c_hi, seg_cap, seps, parts, min_len })
}

pub(crate) fn make_fixed_ci(find: &str, repl: &str, flags: Flags) -> Result<Option<Engine>, SdError> {
if find.is_empty() || !rt::bytes::is_ascii(find.as_bytes()) || (flags.whole_word && !ascii_word_edges(find)) {
return Ok(None);
}
let mut needle_lo: Str = Str::with_capacity(find.len());
let mut has_ks: bool = false;
let mut has_nl: bool = false;
for i in 0..find.len() as u64 {
let lb: u8 = ascii_lower_byte(find.as_bytes()[i as usize]);
if lb == b'k' || lb == b's' {
has_ks = true;
}
if lb == NL {
has_nl = true;
}
if lb < 128 {
rt::text::push_byte(&mut needle_lo, lb);
}
}
if has_ks && has_nl {
return Ok(None);
}
let (k1, k2) = if needle_lo.len() >= 2 {
rt::bytes::find_pair_offsets(needle_lo.as_bytes())
} else {
(0, 0)
};
let c1: u8 = needle_lo.as_bytes()[k1 as usize];
let c2: u8 = needle_lo.as_bytes()[k2 as usize];
let fallback: Option<heme_regex::Matcher> = if has_ks {
let pf: heme_regex::Parsed = match heme_regex::parse_unicode(&build_pattern(find, true, flags)) { Ok(v) => v, Err(heme_regex::Refused { from, to, why }) => return Err(SdError::BadRegex { from, to, why }), };
let mf: heme_regex::Matcher = match heme_regex::Matcher::from_parsed(&pf, heme_regex::CompileOptions { unicode: true, ucp: false, word: false, budget: heme_regex::BudgetMode::ConstBounded, longest: false, dialect: heme_regex::Dialect::Default }) { Ok(v) => v, Err(heme_regex::Refused { from, to, why }) => return Err(SdError::BadRegex { from, to, why }), };
Some(mf)
} else {
None
};
Ok(Some(Engine::FixedCi { needle_lo, repl: rt::owned(&repl), whole_word: flags.whole_word, has_ks, k1, k2, c1, m1: if is_ascii_alpha(c1) {
32
} else {
0
}, c2, m2: if is_ascii_alpha(c2) {
32
} else {
0
}, fallback }))
}

/// sd 1.0 keeps the entire original template if any backslash escape is invalid.
/// If `raw` has no backslash, return `.None` so callers can reuse it unchanged without allocating.
pub(crate) fn unescape_replacement(raw: &str) -> Option<Str> {
let mut slash = rt::bytes::find_byte_opt(raw.as_bytes(), b'\\')?;
let bytes = raw.as_bytes();
let mut out = Str::with_capacity(raw.len());
let mut start: u64 = 0;
while slash < raw.len() as u64 {
if slash + 1 == raw.len() as u64 {
return None;
}
out.push_str(&raw[start as usize..slash as usize]);
let c = raw.as_bytes()[(slash + 1) as usize];
start = slash + 2;
match c {
b'n' => rt::text::push_byte(&mut out, b'\n'),
b'r' => rt::text::push_byte(&mut out, b'\r'),
b't' => rt::text::push_byte(&mut out, b'\t'),
b'b' => rt::text::push_byte(&mut out, 8),
b'f' => rt::text::push_byte(&mut out, 12),
b'\\' | b'"' | b'\'' => out.push_str(&raw[(slash + 1) as usize..start as usize]),
b'x' | b'u' => {
let end = start + (if c == b'x' {
2
} else {
4
});
if end > raw.len() as u64 {
return None;
}
let cp = match rt::bytes::parse_u64(&bytes[..end as usize], 16, &mut start) { Ok(v) => v, Err(_) => return None };
if start != end || (cp >= 0xD800 && cp <= 0xDFFF) {
return None;
}
rt::text::push_scalar(&mut out, cp as u32);
},
b if b >= b'0' && b <= b'7' => {
let digits = slash + 1;
let end = (raw.len() as u64).min(digits + (if b <= b'3' {
3
} else {
2
}));
start = digits;
let cp = match rt::bytes::parse_u64(&bytes[..end as usize], 8, &mut start) { Ok(v) => v, Err(_) => return None };
if start < digits + 2 {
return None;
}
rt::text::push_scalar(&mut out, cp as u32);
},
_ => return None,
}
slash = rt::bytes::find_byte(raw.as_bytes(), start, raw.len() as u64, b'\\');
}
out.push_str(&raw[start as usize..]);
Some(out)
}

pub fn compile_engine(find: &str, raw_repl: &str, fixed: bool, flags: Flags) -> Result<Engine, SdError> {
let decoded: Option<Str> = if fixed {
None
} else {
unescape_replacement(raw_repl)
};
let repl: &str = if let Some(text) = &decoded {
text
} else {
raw_repl
};
if fixed && !flags.ignore_case && (!flags.whole_word || ascii_word_edges(find)) {
return Ok(make_fixed(rt::owned(&find), rt::owned(&repl), flags.whole_word));
}
if fixed && flags.ignore_case {
if let Some(ci) = make_fixed_ci(find, repl, flags)? {
return Ok(ci);
}
}
let simple: Option<Vec<ReplPart>> = if fixed {
let mut t: Vec<ReplPart> = Vec::new();
if !repl.is_empty() {
t.push(ReplPart::Literal(rt::owned(&repl)));
}
Some(t)
} else {
parse_simple_template(repl)
};
let mut ascii_pivot: Option<PivotSpec> = None;
if !fixed && !flags.ignore_case {
if let Some(template) = &simple {
let wb_lit: bool = find.len() >= 5 && find.starts_with("\\b") && find.ends_with("\\b");
let inner: &str = if wb_lit {
&find[2..find.len() - 2]
} else {
find
};
let ww: bool = flags.whole_word || wb_lit;
if is_plain_literal(inner) && (!ww || ascii_word_edges(inner)) {
return Ok(make_fixed(rt::owned(&inner), flatten_template(template, inner), ww));
}
if !flags.whole_word && flags.multiline && find.len() >= 2 {
let st: bool = find.as_bytes()[0] == 94;
let en: bool = find.as_bytes()[find.len() - 1] == 36;
let lo_i: u64 = if st {
1
} else {
0
};
let hi_i: u64 = if en {
find.len() as u64 - 1
} else {
find.len() as u64
};
if (st || en) && hi_i > lo_i {
let core = &find[lo_i as usize..hi_i as usize];
if is_plain_literal(core) && rt::bytes::find_byte(core.as_bytes(), 0, core.len() as u64, NL) >= core.len() as u64 {
let (k1, k2) = if core.len() >= 2 {
rt::bytes::find_pair_offsets(core.as_bytes())
} else {
(0, 0)
};
return Ok(Engine::LineLit { needle: rt::owned(&core), repl: flatten_template(template, core), start: st, end: en, k1, k2, c1: core.as_bytes()[k1 as usize], c2: core.as_bytes()[k2 as usize] });
}
}
}
if !flags.whole_word && find.len() == 6 && find.as_bytes()[0] == b'[' && find.as_bytes()[2] == b'-' && find.as_bytes()[4] == b']' && find.as_bytes()[5] == b'+' {
let lo: u8 = find.as_bytes()[1];
let hi: u8 = find.as_bytes()[3];
let lo_ok: bool = lo >= 0x20 && lo != 91 && lo != 92 && lo != 93 && lo != 94 && lo != 45;
let hi_ok: bool = hi <= 0x7e && hi != 91 && hi != 92 && hi != 93 && hi != 94 && hi != 45;
if lo_ok && hi_ok && lo <= hi && let Some(lit) = single_literal_repl(template) {
return Ok(Engine::ClassRange { lo, hi, repl: lit });
}
}
if !flags.whole_word && let Some((end, lo, hi, _)) = parse_ascii_class_plus_ex(find, 0, false) && end == find.len() as u64 {
if let Some(lit) = single_literal_repl(template) {
return Ok(Engine::ClassAscii { lo, hi, repl: lit });
}
}
} else if !flags.whole_word {
if let Some(ps) = parse_pivot_pair(find) {
let n1: Str = Str::from(&find[ps.n1_lo as usize..ps.n1_hi as usize]);
let n2: Str = Str::from(&find[ps.n2_lo as usize..ps.n2_hi as usize]);
if let Some(parts) = parse_pivot_template_named(repl, &n1, &n2) {
if !ps.needs_ascii {
let swap_byte: Option<u8> = detect_pivot_swap_byte(&parts);
return Ok(Engine::PivotPair { l_lo: ps.l_lo, l_hi: ps.l_hi, r_lo: ps.r_lo, r_hi: ps.r_hi, pivot: ps.pivot, swap_byte, parts });
}
ascii_pivot = Some(ps);
}
}
}
if !flags.whole_word && let Some(lc) = parse_litchain_engine(find, repl) {
return Ok(lc);
}
} else if !fixed && flags.ignore_case {
if let Some(template) = &simple && let Some(lit) = single_literal_repl(template) {
let wb_lit: bool = find.len() >= 5 && find.starts_with("\\b") && find.ends_with("\\b");
let inner: &str = if wb_lit {
&find[2..find.len() - 2]
} else {
find
};
let ww: bool = flags.whole_word || wb_lit;
if is_plain_literal(inner) && (!ww || ascii_word_edges(inner)) {
let eff = Flags { ignore_case: true, whole_word: ww, multiline: flags.multiline, dot_all: flags.dot_all };
if let Some(ci) = make_fixed_ci(inner, &lit, eff)? {
return Ok(ci);
}
}
}
}
let pat: Str = build_pattern(find, fixed, flags);
let parsed: heme_regex::Parsed = match heme_regex::parse_unicode(&pat) { Ok(v) => v, Err(heme_regex::Refused { from, to, why }) => return Err(SdError::BadRegex { from, to, why }), };
let info: heme_regex::PatternInfo = heme_regex::Parsed::info(&parsed);
let matcher: heme_regex::Matcher = match heme_regex::Matcher::from_parsed(&parsed, heme_regex::CompileOptions { unicode: true, ucp: false, word: false, budget: heme_regex::BudgetMode::ConstBounded, longest: false, dialect: heme_regex::Dialect::Default }) { Ok(v) => v, Err(heme_regex::Refused { from, to, why }) => return Err(SdError::BadRegex { from, to, why }), };
let can_match_empty: bool = heme_regex::is_match_bytes(&matcher, b"");
let has_start_anchor: bool = info.anchored_start || info.mixed_anchor || has_seq(&pat, "\\A");
let has_end_anchor: bool = has_seq(&pat, "\\z") || (has_unescaped_dollar(&pat) && !is_global_multiline(&pat));
let has_neg_la: bool = has_seq(&pat, "(?!");
let strip_nl: bool = info.has_multiline || can_match_empty;
let line_safe: bool = !info.can_match_newline && !has_start_anchor && !has_end_anchor && (!strip_nl || !has_neg_la);
let span_local: bool = !has_start_anchor && !has_end_anchor && !info.has_multiline && !has_neg_la && !flags.whole_word && !has_seq(&pat, "\\b") && !has_seq(&pat, "\\B") && !has_seq(&pat, "\\<") && !has_seq(&pat, "\\>");
let meta = StreamMeta { line_safe, strip_nl, can_match_empty, span_local };
match &simple {
Some(template) => {
let choice_pike: Option<heme_regex::Pike> = if info.has_choice && matcher.has_flat_dfa() && !is_prefix_free_lit_alt(find, flags.ignore_case) {
let p: heme_regex::Pike = match heme_regex::pike_from_parsed(&parsed) { Ok(v) => v, Err(heme_regex::Refused { from, to, why }) => return Err(SdError::BadRegex { from, to, why }), };
Some(p)
} else {
None
};
Ok(Engine::Regex { matcher, choice_pike, template: rt::clone_vec(template), meta })
},
None => {
let parts: Vec<CapPart> = compile_cap_template(repl, &matcher)?;
let pike: heme_regex::Pike = match heme_regex::pike_from_parsed(&parsed) { Ok(v) => v, Err(heme_regex::Refused { from, to, why }) => return Err(SdError::BadRegex { from, to, why }), };
let lead: Str = if !matcher.has_flat_dfa() && !flags.ignore_case && !info.anchored_start && info.lead_literals.len() == 1 && !info.lead_literals[0].is_empty() {
info.lead_literals[0].clone()
} else {
Str::new()
};
let mut parts_cap1: bool = true;
for p in parts.iter() {
if let CapPart::Group(idx) = p && *idx > 1 {
parts_cap1 = false;
break;
}
}
let cap1_wrap: Option<(u64, u64)> = if !fixed && !flags.ignore_case && !flags.whole_word && matcher.has_flat_dfa() && meta.span_local && !info.has_choice && !info.has_lazy && info.captures == 1 && parts_cap1 {
detect_fixed_single_cap(find)
} else {
None
};
if let Some(ps) = &ascii_pivot && meta.line_safe {
let swap_byte: Option<u8> = detect_pivot_swap_byte(&parts);
return Ok(Engine::PivotAscii { l_lo: ps.l_lo, l_hi: ps.l_hi, r_lo: ps.r_lo, r_hi: ps.r_hi, pivot: ps.pivot, swap_byte, parts, matcher, pike, tpl_len: repl.len() as u64, meta });
}
Ok(Engine::RegexCap { matcher, pike, parts, tpl_len: repl.len() as u64, lead, meta, cap1_wrap })
},
}
}
