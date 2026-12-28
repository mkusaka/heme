//! `apps/bgrep/pattern.blood`.
use crate::*;

/// Whether scalar `sc` is Unicode uppercase (`Lu`): its simple uppercase form is itself and
/// its simple lowercase form differs. Titlecase (`Lt`, e.g. `ǅ`) has a distinct uppercase form,
/// so only `Lu` turns smart case off, as ripgrep's `char::is_uppercase` does.
#[inline]
pub(crate) fn scalar_is_upper_val(sc: u32) -> bool {
if sc >= 0x110000 || (sc >= 0xD800 && sc <= 0xDFFF) {
return false;
}
let c: u32 = rt::text::Char(sc);
rt::text::upper_char(c) == c && rt::text::lower_char(c) != c
}

#[inline]
pub(crate) fn scalar_is_upper(pat: &str, at: u64) -> (bool, u64) {
let c: u8 = pat.as_bytes()[at as usize];
if c < 128 {
(c >= b'A' && c <= b'Z', 1)
} else {
(scalar_is_upper_val(rt::text::scalar_at(pat, at)), rt::text::scalar_len(c))
}
}

/// Matches `rg -S -P` (`grep-pcre2::literal_has_uppercase`): skips `\` plus one scalar and
/// disables case folding if any remaining scalar in `pat` is uppercase.
pub(crate) fn has_upper_pcre_literal(pat: &str) -> bool {
let mut i: u64 = 0;
while i < pat.len() as u64 {
let c: u8 = pat.as_bytes()[i as usize];
if c == b'\\' {
if i + 1 >= pat.len() as u64 {
break;
}
let nb: u8 = pat.as_bytes()[(i + 1) as usize];
i += 1 + (if nb >= 128 {
rt::text::scalar_len(nb)
} else {
1
});
continue;
}
let (up, step) = scalar_is_upper(pat, i);
if up {
return true;
}
i += step;
}
false
}

/// One open group's `(?x)` whitespace/comment scope for [[regex_has_upper_literal]].
#[derive(Clone, Copy, Debug)]
pub(crate) struct CaseScope {
pub(crate) x_mode: bool,
}

/// Up to `max_digits` hex digits at `start`: `(value, end, count)`.
pub(crate) fn case_hex_scalar(pat: &str, start: u64, max_digits: u64) -> (u32, u64, u64) {
let mut i: u64 = start;
let mut v: u32 = 0;
let mut count: u64 = 0;
while i < pat.len() as u64 && count < max_digits {
let Some(d) = rt::enc::hex_nibble(pat.as_bytes()[i as usize]) else {
break;
};
v = (v << 4u32) | d as u32;
count += 1;
i += 1;
}
(v, i, count)
}

/// Escapes that name a class, an assertion or a control character: never a literal scalar.
#[inline]
pub(crate) fn case_names_no_literal(b: u8) -> bool {
(b == b'd' || b == b'D' || b == b'w' || b == b'W' || b == b's' || b == b'S') || (b == b'b' || b == b'B' || b == b'A' || b == b'z' || b == b'Z' || b == b'G' || b == b'K') || (b == b'R' || b == b'X' || b == b'h' || b == b'H' || b == b'v' || b == b'V') || (b == b'n' || b == b'r' || b == b't' || b == b'f' || b == b'a' || b == b'e') || (b == b'N' || b == b'C' || (b >= b'0' && b <= b'9'))
}

/// One `\` escape at `at`: `(has_upper_literal, next_byte)`. Property names and class
/// escapes name no literal; `\x`/`\u`/`\U` escapes and `\Q...\E` text are literals.
pub(crate) fn case_escape_upper(pat: &str, at: u64) -> (bool, u64) {
let n: u64 = pat.len() as u64;
if at + 1 >= n {
return (false, n);
}
let b: u8 = pat.as_bytes()[(at + 1) as usize];
if b == b'Q' {
let mut i: u64 = at + 2;
while i < n {
if pat.as_bytes()[i as usize] == b'\\' && i + 1 < n && pat.as_bytes()[(i + 1) as usize] == b'E' {
return (false, i + 2);
}
let (up, step) = scalar_is_upper(pat, i);
if up {
return (true, i + step);
}
i += step;
}
return (false, n);
}
if b == b'p' || b == b'P' {
if at + 2 < n && pat.as_bytes()[(at + 2) as usize] == b'{' {
let mut i: u64 = at + 3;
while i < n && pat.as_bytes()[i as usize] != b'}' {
i += 1;
}
return (false, if i < n {
i + 1
} else {
n
});
}
return (false, if at + 3 < n {
at + 3
} else {
n
});
}
if b == b'x' || b == b'u' || b == b'U' {
let fixed: u64 = if b == b'x' {
2
} else if b == b'u' {
4
} else {
8
};
if at + 2 < n && pat.as_bytes()[(at + 2) as usize] == b'{' {
let (v, end, count) = case_hex_scalar(pat, at + 3, 8);
if count > 0 && end < n && pat.as_bytes()[end as usize] == b'}' {
return (scalar_is_upper_val(v), end + 1);
}
return (false, if end < n {
end
} else {
n
});
}
let (v, end, count) = case_hex_scalar(pat, at + 2, fixed);
return (count == fixed && scalar_is_upper_val(v), end);
}
if case_names_no_literal(b) {
return (false, at + 2);
}
let (up, step) = scalar_is_upper(pat, at + 1);
(up, at + 1 + step)
}

/// One `[...]` class at `at`: `(has_upper_literal, next_byte)`, where `next_byte` is past
/// the closing `]` so a suppressed class still resumes outside it. Literal members count, while
/// property names, POSIX classes and nested set classes name no literal.
pub(crate) fn case_class_upper(pat: &str, at: u64) -> (bool, u64) {
let n: u64 = pat.len() as u64;
let mut i: u64 = at + 1;
let mut depth: u64 = 1;
let mut found: bool = false;
if i < n && pat.as_bytes()[i as usize] == b'^' {
i += 1;
}
if i < n && pat.as_bytes()[i as usize] == b']' {
i += 1;
}
while i < n {
let c: u8 = pat.as_bytes()[i as usize];
if c == b'\\' {
let (up, next) = case_escape_upper(pat, i);
if up {
found = true;
}
i = next;
} else if c == b'[' {
let inner: u8 = if i + 1 < n {
pat.as_bytes()[(i + 1) as usize]
} else {
0
};
if inner == b':' || inner == b'.' || inner == b'=' {
let mut j: u64 = i + 2;
while j + 1 < n && !(pat.as_bytes()[j as usize] == inner && pat.as_bytes()[(j + 1) as usize] == b']') {
j += 1;
}
i = if j + 1 < n {
j + 2
} else {
n
};
} else {
depth += 1;
i += 1;
}
} else if c == b']' {
depth -= 1;
i += 1;
if depth == 0 {
return (found, i);
}
} else {
let (up, step) = scalar_is_upper(pat, i);
if up {
found = true;
}
i += step;
}
}
(found, n)
}

/// Whether `b` is an inline flag letter or the `-` that separates them.
#[inline]
pub(crate) fn case_flag_char(b: u8) -> bool {
b == b'i' || b == b'm' || b == b's' || b == b'u' || b == b'x' || b == b'U' || b == b'R' || b == b'-'
}

/// Whether `pat` holds an uppercase literal that ripgrep 16.0.0's smart case sees: literals,
/// `\x`/`\u`/`\U` escapes, `\Q...\E` text and class members count regardless of inline `(?i)` or
/// `(?i:...)`, while group names, `(?#...)` comments, `(?x)` `#...\n` comments, flag letters,
/// and property names do not.
pub(crate) fn regex_has_upper_literal(pat: &str) -> bool {
let n: u64 = pat.len() as u64;
let mut stack: Vec<CaseScope> = Vec::new();
let mut x_mode: bool = false;
let mut i: u64 = 0;
while i < n {
let c: u8 = pat.as_bytes()[i as usize];
if x_mode && c == b'#' {
let mut j: u64 = i + 1;
while j < n && pat.as_bytes()[j as usize] != NL {
j += 1;
}
i = if j < n {
j + 1
} else {
n
};
} else if c == b'\\' {
let (up, next) = case_escape_upper(pat, i);
if up {
return true;
}
i = next;
} else if c == b'[' {
let (up, next) = case_class_upper(pat, i);
if up {
return true;
}
i = next;
} else if c == b')' {
if !stack.is_empty() {
let f: CaseScope = stack.pop().expect("pop of an empty buffer");
x_mode = f.x_mode;
}
i += 1;
} else if c == b'(' && i + 1 < n && pat.as_bytes()[(i + 1) as usize] == b'?' {
let kind: u8 = if i + 2 < n {
pat.as_bytes()[(i + 2) as usize]
} else {
0
};
if kind == b'#' {
let mut j: u64 = i + 3;
while j < n && pat.as_bytes()[j as usize] != b')' {
j += 1;
}
i = if j < n {
j + 1
} else {
n
};
} else if kind == b'P' && i + 3 < n && pat.as_bytes()[(i + 3) as usize] == b'<' {
stack.push(CaseScope { x_mode });
let mut j: u64 = i + 4;
while j < n && pat.as_bytes()[j as usize] != b'>' {
j += 1;
}
i = if j < n {
j + 1
} else {
n
};
} else if kind == b'<' && i + 3 < n && pat.as_bytes()[(i + 3) as usize] != b'=' && pat.as_bytes()[(i + 3) as usize] != b'!' {
stack.push(CaseScope { x_mode });
let mut j: u64 = i + 3;
while j < n && pat.as_bytes()[j as usize] != b'>' {
j += 1;
}
i = if j < n {
j + 1
} else {
n
};
} else if kind == b'<' {
stack.push(CaseScope { x_mode });
i = if i + 4 < n {
i + 4
} else {
n
};
} else if case_flag_char(kind) {
let mut j: u64 = i + 2;
let mut negate: bool = false;
let mut next_x: bool = x_mode;
while j < n {
let f: u8 = pat.as_bytes()[j as usize];
if f == b'-' {
negate = true;
j += 1;
} else if f == b'x' {
next_x = !negate;
j += 1;
} else if case_flag_char(f) {
j += 1;
} else {
break;
}
}
if j < n && pat.as_bytes()[j as usize] == b':' {
stack.push(CaseScope { x_mode });
x_mode = next_x;
i = j + 1;
} else {
x_mode = next_x;
i = if j < n {
j + 1
} else {
n
};
}
} else {
stack.push(CaseScope { x_mode });
i = if i + 3 < n {
i + 3
} else {
n
};
}
} else if c == b'(' {
stack.push(CaseScope { x_mode });
i += 1;
} else {
let (up, step) = scalar_is_upper(pat, i);
if up {
return true;
}
i += step;
}
}
false
}

pub(crate) fn has_upper_literal(pat: &str, fixed: bool, engine: RegexEngine) -> bool {
if !fixed {
if matches!(engine, RegexEngine::Pcre2) {
return has_upper_pcre_literal(pat);
}
if needs_regex(pat) {
if matches!(engine, RegexEngine::Auto) {
return match 'try_13: {
Ok((match heme_regex::analyze_runtime(pat) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }).has_upper_literal || regex_has_upper_literal(pat))
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => if heme_regex::needs_pcre(pat) {
has_upper_pcre_literal(pat)
} else {
true
}, };
}
return match 'try_14: {
Ok((match heme_regex::analyze_runtime(pat) { Ok(v) => v, Err(e) => break 'try_14 Err(e) }).has_upper_literal || regex_has_upper_literal(pat))
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => true, };
}
}
let mut i: u64 = 0;
while i < pat.len() as u64 {
let (up, step) = scalar_is_upper(pat, i);
if up {
return true;
}
i += step;
}
false
}

/// Resolves the effective case-folding flag once every flag and pattern has been collected.
pub fn resolve_case(mode: CaseMode, patterns: &[Str], fixed: bool, engine: RegexEngine) -> bool {
match mode {
CaseMode::Sensitive => false,
CaseMode::Insensitive => true,
CaseMode::Smart => {
for p in patterns.iter() {
if has_upper_literal(p, fixed, engine) {
return false;
}
}
true
},
}
}

/// Joins multiple regex patterns as `(?:p1)|(?:p2)` so precedence and inline flags stay scoped.
pub fn combine_regex(patterns: &[Str]) -> Str {
let mut cap: u64 = 0;
for p in patterns.iter() {
cap += p.len() as u64 + 5;
}
let mut out: Str = Str::with_capacity(cap as usize);
for i in 0..patterns.len() as u64 {
if i > 0 {
rt::text::push_byte(&mut out, b'|');
}
out.push_str("(?:");
out.push_str(&patterns[i as usize]);
rt::text::push_byte(&mut out, b')');
}
out
}

/// Escapes ASCII regex metacharacters while copying non-ASCII UTF-8 bytes in valid slice runs.
pub(crate) fn escape_regex(s: &str) -> Str {
let mut out: Str = Str::with_capacity(s.len() + 4);
let mut run_start: u64 = 0;
for i in 0..s.len() as u64 {
let c: u8 = s.as_bytes()[i as usize];
if c < 128 && is_regex_meta(c) {
if i > run_start {
out.push_str(&s[run_start as usize..i as usize]);
}
rt::text::push_byte(&mut out, b'\\');
rt::text::push_byte(&mut out, c);
run_start = i + 1;
}
}
if run_start < s.len() as u64 {
out.push_str(&s[run_start as usize..s.len()]);
}
out
}

/// Anchors one or more patterns to match the whole line (`-x`/`--line-regexp`).
pub(crate) fn wrap_line_regexp(patterns: &[Str], fixed: bool) -> Str {
let mut out: Str = Str::with_capacity(32);
out.push_str("^(?:");
for i in 0..patterns.len() as u64 {
if i > 0 {
rt::text::push_byte(&mut out, b'|');
}
let p: Str = if fixed {
escape_regex(&patterns[i as usize])
} else {
patterns[i as usize].clone()
};
if patterns.len() > 1 {
out.push_str("(?:");
out.push_str(&p);
rt::text::push_byte(&mut out, b')');
} else {
out.push_str(&p);
}
}
out.push_str(")$");
out
}
