//! `pkg/regex/parse/escapes.blood`.
use crate::*;

/// A property name in extended mode may include comments between its letters.
pub(crate) fn pat_property_name(p: &mut Parser, from: u64) -> Result<Str, Refused> {
pat_token_gap(p);
let b = pat_peek(p);
if b < 128 && b.is_ascii_alphabetic() {
p.at += 1;
return Ok(Str::from(&p.text[(p.at - 1) as usize..p.at as usize]));
}
if b != b'{' {
return Err(Refused { from, to: p.at, why: Str::lit("a property is a single letter or `{name}`") });
}
p.at += 1;
let mut start = p.at;
let mut name = Str::new();
while p.at < p.text.len() as u64 {
let before = p.at;
pat_token_gap(p);
if p.at > before {
name.push_str(&p.text[start as usize..before as usize]);
start = p.at;
continue;
}
if p.text.as_bytes()[p.at as usize] == b'}' {
p.at += 1;
if name.is_empty() {
return Ok(Str::from(&p.text[start as usize..(p.at - 1) as usize]));
}
name.push_str(&p.text[start as usize..(p.at - 1) as usize]);
return Ok(name);
}
p.at += rt::text::scalar_len(p.text.as_bytes()[p.at as usize]);
}
Err(Refused { from, to: p.at, why: Str::lit("a property needs `}`") })
}

/// An escape at the cursor, as the scalars it matches. Every general category comes from the
/// pinned `DerivedGeneralCategory.txt`, so an unknown one is refused instead of guessed.
/// `\p{...}`/`\P{...}` fold before negation under `(?i)` (matching standalone and `[...]`),
/// except in PCRE mode where `(?i)` widens only `Lu`/`Ll`/`Lt` to `LC` and leaves others exact.
/// Single-scalar escapes such as `\x6A` fold when `fold_scalar` is true (or per-item/range
/// inside `pat_class`), while `\d`, `\w`, and `\s` stay exact. Inside a class under `-P`
/// (`fold_scalar` false), `\b` is backspace (U+0008), `\0`..`\7` read up to three octal
/// digits, and `\8`/`\9` are digits.
pub(crate) fn pat_escape(p: &mut Parser, u: &Unicode, fold_scalar: bool) -> Result<ClassItem, Refused> {
let from: u64 = p.at;
p.at = p.at + 1;
let b: u8 = pat_peek(p);
if b == PAT_END {
return Err(Refused { from, to: p.text.len() as u64, why: Str::lit("an unknown escape") });
}
p.at = p.at + 1;
if b == 112 || b == 80 {
let pcre_mode: bool = p.pcre_mode;
// `\p{L}` and the unbraced single-letter form rg shares with PCRE2 (`\pL`, `\PN`).
let raw_name = pat_property_name(p, from)?;
let inner_neg: bool = !raw_name.is_empty() && raw_name.as_bytes()[0] == 94;
let trimmed: &str = if inner_neg {
&raw_name[1..raw_name.len()]
} else {
&raw_name
};
let mut neq_at: u64 = trimmed.len() as u64;
if trimmed.len() >= 2 {
for i in 0..trimmed.len() as u64 - 1 {
if trimmed.as_bytes()[i as usize] == b'!' && trimmed.as_bytes()[(i + 1) as usize] == b'=' {
neq_at = i;
break;
}
}
}
let name_own__;
let name: &str = if neq_at < trimmed.len() as u64 {
let mut fixed: Str = Str::from(&trimmed[..neq_at as usize]);
rt::text::push_byte(&mut fixed, 61);
fixed.push_str(&trimmed[(neq_at + 2) as usize..trimmed.len()]);
name_own__ = fixed;
&*name_own__
} else {
trimmed
};
// `\p{IsGreek}`, `\p{IsLatin}`, `\p{IsAlphabetic}`: rg drops a leading loose `Is`
// (UAX #44 property-name prefix) while `\p{Is}` alone stays unknown. PCRE2 has no `Is`
// prefix, so `-P` refuses `\p{Is_Lu}` and `\p{IsGreek}`.
let is_at: u64 = if pcre_mode {
0
} else {
is_prefix_len(name)
};
let prop: Str = if is_at > 0 {
Str::from(&name[is_at as usize..name.len()])
} else {
rt::owned(&name)
};
let neg: bool = ((b == 80) != inner_neg) != (neq_at < trimmed.len() as u64);
if !p.flags.unicode {
return Err(Refused { from, to: p.at, why: Str::lit("Unicode property escape is not allowed under `(?-u)`") });
}
// `Cs` names only UTF-16 surrogates, which no UTF-8 text can spell: Rust `regex-syntax`
// refuses the name in either polarity (`\p{Cs}`, `\P{Cs}`, `\p{^Cs}`), while PCRE2
// accepts the code.
let gc = pat_gc_mask(p, &prop);
if !p.pcre_mode && gc == GC_CS {
return Err(Refused { from, to: p.at, why: Str::lit("no Unicode property or script is called that") });
}
// PCRE2 10.45+ maps `Lu`, `Ll`, and `Lt` to `LC` under `(?i)` instead of case-folding
// properties, so non-cased categories (e.g. `Mn`) and scripts never pick up fold twins.
let pcre_cased = p.pcre_mode && p.flags.icase && (gc == GC_LU || gc == gc_mask("Ll") || gc == GC_LT);
let mut s: Set = pat_general(p, if pcre_cased {
"LC"
} else {
&prop
}, u)?;
let mut from_script: bool = false;
if s.ranges.is_empty() {
if p.builtin {
let (found, scripted) = pat_builtin_prop(&prop, p.pcre_mode, p.script_extensions);
s = found;
from_script = scripted;
} else {
s = pat_property(p, &prop, u)?;
// A pinned `Unicode` carries general categories, `PropList` rows and folding only,
// so scripts, binary properties and `\p{Age=}`/`\p{scx=}` always come from the
// builtin UCD 16.0.0 tables: `\p{Greek}` works under `ascii()` too instead of
// reading as an unknown property.
if s.ranges.is_empty() {
let (found, scripted) = pat_builtin_prop(&prop, p.pcre_mode, p.script_extensions);
s = found;
from_script = scripted;
}
}
}
if s.ranges.is_empty() {
return Err(Refused { from, to: p.at, why: Str::lit("no Unicode property or script is called that") });
}
p.ascii_fast = false;
if !p.flags.icase {
// Smart case follows the resolved category, so `\p{Uppercase_Letter}`, `\p{lu}`,
// `\p{gc=Lu}` and `\p{Is_Lu}` all count exactly as `\p{Lu}` does.
if gc == GC_LU || gc == GC_LT {
p.has_upper = true;
} else if from_script {
let norm: Str = normalize_prop_name(&prop);
if norm == "uppercase" || norm == "upper" {
p.has_upper = true;
}
}
}
let folded: Set = if p.pcre_mode {
s
} else {
pat_folded(p, &s, u)?
};
Ok(ClassItem { set: if neg {
pat_complement(&folded)
} else {
folded
}, is_scalar: false })
} else if p.pcre_mode && (b == 104 || b == 72 || b == 118 || b == 86) {
if p.flags.unicode {
p.ascii_fast = false;
}
let s: Set = if b == 104 || b == 72 {
pat_pcre_hspace(p.flags.unicode)
} else {
pat_pcre_vspace(p.flags.unicode)
};
let out: Set = if b == 72 || b == 86 {
// A byte-mode `\H`/`\V` is every byte the class does not name, exactly as `\W`/`\D`
// read it; a scalar complement would name bytes no single `(?-u)` atom can match.
if pat_runtime_bytes(p) {
pat_byte_complement(&s)
} else {
pat_complement(&s)
}
} else {
s
};
Ok(ClassItem { set: out, is_scalar: false })
} else if b == 115 || b == 83 || b == 100 || b == 68 {
let s: Set = if b == 115 || b == 83 {
pat_space(p, u)?
} else {
pat_digit(p, u)?
};
if s.ranges.is_empty() {
return Err(Refused { from, to: p.at, why: Str::lit("the pinned Unicode rows name no scalar for this class") });
}
let out_s: Set = if b == 83 || b == 68 {
if pat_runtime_bytes(p) {
pat_byte_complement(&s)
} else {
pat_complement(&s)
}
} else {
s
};
Ok(ClassItem { set: out_s, is_scalar: false })
} else if b == 119 || b == 87 {
let s: Set = pat_word(p, u)?;
if s.ranges.is_empty() {
return Err(Refused { from, to: p.at, why: Str::lit("the pinned Unicode rows name no scalar for this class") });
}
let out_w: Set = if b == 87 {
if pat_runtime_bytes(p) {
pat_byte_complement(&s)
} else {
pat_complement(&s)
}
} else {
s
};
Ok(ClassItem { set: out_w, is_scalar: false })
} else if p.pcre_mode && !fold_scalar && b == b'b' {
pat_note_scalar(p, 8);
Ok(ClassItem { set: pat_one(8), is_scalar: true })
} else if b == 98 || b == 66 || b == 65 || b == 122 || b == 90 || b == 121 || b == 89 || (!p.pcre_mode && (b == 60 || b == 62)) {
Err(Refused { from, to: p.at, why: Str::lit("this escape is refused; only classes, `$` and `(?!X)` are read") })
} else if p.pcre_mode && !fold_scalar && b >= 48 && b <= 57 {
// PCRE2 inside `[...]` (`fold_scalar` is false on the class path alone): `\0`..`\7` take up
// to two more octal digits, and `\8`/`\9` are the literal digits `8`/`9`.
let mut v = b as u64;
if b <= b'7' {
let (next, octal) = pcre_octal(&p.text, from + 1);
p.at = next;
v = octal;
}
if !p.flags.unicode && v > 255 {
return Err(Refused { from, to: p.at, why: Str::lit("octal escape value is greater than 0xFF") });
}
// A byte-mode octal escape names the raw byte, exactly as `\xff` does.
let c: u64 = if pat_runtime_bytes(p) {
pat_byte_to_raw_code(v)
} else {
v
};
pat_note_scalar(p, c);
if !p.in_neg_class {
pat_note_nl(p, from, v);
pat_note_cr(p, from, v);
pat_note_nul(p, from, v);
}
Ok(ClassItem { set: pat_one(c), is_scalar: true })
} else {
let c: u64 = pat_escape_scalar(p, b)?;
pat_note_scalar(p, c);
if !p.in_neg_class {
pat_note_nl(p, from, c);
pat_note_cr(p, from, c);
pat_note_nul(p, from, c);
}
Ok(ClassItem { set: if fold_scalar {
pat_folded(p, &pat_one(c), u)?
} else {
pat_one(c)
}, is_scalar: true })
}
}

/// Validate a decoded hexadecimal code point is a Unicode scalar value (not surrogate or > U+10FFFF).
pub(crate) fn pat_check_scalar(from: u64, to: u64, value: u64) -> Result<u64, Refused> {
if value > 1114111 {
return Err(Refused { from, to, why: Str::lit("hex escape names a scalar past U+10FFFF") });
}
if value >= 55296 && value <= 57343 {
return Err(Refused { from, to, why: Str::lit("hex escape names a UTF-16 surrogate") });
}
Ok(value)
}

/// One or more braced digits, or exactly `width` unbraced digits. Braces denote a scalar, except
/// that a PCRE `(?-u)` byte-mode `\x{FF}` names the raw byte too; the two unbraced `\xHH` digits
/// name a raw byte in byte mode.
pub(crate) fn pat_hex(p: &mut Parser, kind: u8) -> Result<u64, Refused> {
pat_token_gap(p);
let braced = pat_peek(p) == b'{' && (kind != b'U' || !p.pcre_mode);
let width: u64 = if kind == b'x' {
2
} else if kind == b'u' {
4
} else {
8
};
if braced {
p.at += 1;
}
let start = p.at;
let mut n: u64 = 0;
let mut value: u64 = 0;
while braced || n < width {
pat_token_gap(p);
let digit = pat_peek(p);
let Some(hv) = rt::enc::hex_nibble(digit) else {
break;
};
if value > 0x10ffff / 16 {
return Err(Refused { from: start, to: p.at + 1, why: Str::lit("hex escape names a scalar past U+10FFFF") });
}
value = value * 16 + hv as u64;
n += 1;
p.at += 1;
}
if braced {
if n == 0 || pat_peek(p) != b'}' {
return Err(Refused { from: start, to: p.at + 1, why: Str::lit("braced hex escape needs one or more hexadecimal digits") });
}
p.at += 1;
} else if n != width {
return Err(Refused { from: start, to: p.at + 1, why: rt::text(&[&"hex escape needs ", &width, &" hexadecimal digits"]) });
}
if kind == b'x' && pat_runtime_bytes(p) && (p.pcre_mode || !braced) {
// Unbraced `\xHH` names a raw byte in byte mode. Braces name a scalar, except in PCRE,
// whose 8-bit non-UTF mode reads a braced `\x{FF}` as the byte 0xFF too.
if value >= 256 {
return Err(Refused { from: start, to: p.at, why: Str::lit("a byte-mode `\\x` escape names a value past 0xFF") });
}
return Ok(pat_byte_to_raw_code(value));
}
if p.raw_ill && value >= 0xdc80 && value <= 0xdcff {
return Ok(value);
}
pat_check_scalar(start, p.at, value)
}

/// The scalar an escape names: `\a \n \r \t \f \v \0`, `\xHH`, `\x{H..H}`, `\uHHHH`,
/// `\u{H..H}`, `\UHHHHHHHH`, `\U{H..H}`, PCRE-only `\e` and `\cX`, or ASCII
/// punctuation/whitespace itself.
pub(crate) fn pat_escape_scalar(p: &mut Parser, b: u8) -> Result<u64, Refused> {
if b == 97 {
Ok(7)
} else if b == 110 {
Ok(10)
} else if b == 114 {
Ok(13)
} else if b == 116 {
Ok(9)
} else if b == 102 {
Ok(12)
} else if b == 118 {
Ok(11)
} else if b == 48 {
Ok(0)
} else if p.pcre_mode && b == b'e' {
Ok(27)
} else if p.pcre_mode && b == b'c' {
if p.at >= p.text.len() as u64 {
return Err(Refused { from: p.at - 2, to: p.at, why: Str::lit("`\\c` must be followed by a printable ASCII character") });
}
let next = p.text.as_bytes()[p.at as usize];
let Some(ctrl) = pcre_control_byte(next) else {
let step = if next >= 128 {
rt::text::scalar_len(next)
} else {
1
};
return Err(Refused { from: p.at - 2, to: p.at + step, why: Str::lit("`\\c` must be followed by a printable ASCII character") });
};
p.at += 1;
Ok(ctrl as u64)
} else if b == b'x' || b == b'u' || b == b'U' {
pat_hex(p, b)
} else if b < 128 && !b.is_ascii_alphabetic() && !b.is_ascii_digit() {
Ok(b as u64)
} else {
Err(Refused { from: p.at - 2, to: p.at, why: Str::lit("an unknown escape") })
}
}
