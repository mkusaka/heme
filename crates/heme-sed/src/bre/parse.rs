//! `apps/bsed/bre/parse.blood`.
use crate::*;

// ---------------------------------------------------------------------------------------------
// GNU one-byte escapes and interval bounds
// ---------------------------------------------------------------------------------------------
/// Error text matching GNU sed 4.9 when `\c\` introduces a disallowed recursive escape.
pub(crate) const RECURSIVE_CTRL_ESCAPE: &str = "recursive escaping after \\c not allowed";

/// Whether `gnu_escape` accepts `\c\<LF>` as `'J'` (`s`/`y` operands and regexes outside `[...]`)
/// or rejects it as a recursive control escape (`a`/`i`/`c` text and `[...]`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum EscapedLf {
Allow,
Reject,
}

/// Decode the escape at `i`, which points just past its backslash. POSIX mode only changes
/// bracket parsing, whose caller handles its literal backslash rule before calling this decoder.
/// `\c\\` decodes to `0x1c`; `\c\<LF>` follows `escaped_lf`; every other `\c\X` fails with
/// `RECURSIVE_CTRL_ESCAPE`. Decimal and octal values wrap modulo 256 as sed's byte buffer does.
pub(crate) fn gnu_escape(raw: &[u8], i: u64, escaped_lf: EscapedLf) -> Result<SedEscape, SedError> {
let mut r: SedEscape = SedEscape { found: false, val: 0, next: 0 };
if i >= raw.len() as u64 {
return Ok(r);
}
let c: u8 = raw[i as usize];
let named: Option<u8> = match c {
b'a' => Some(7),
b'f' => Some(12),
b'n' => Some(b'\n'),
b'r' => Some(b'\r'),
b't' => Some(b'\t'),
b'v' => Some(11),
b'\\' => Some(b'\\'),
_ => None,
};
if let Some(val) = named {
r.found = true;
r.val = val;
r.next = i + 1;
return Ok(r);
}
if c == b'x' {
let mut j: u64 = i + 1;
let mut v: u64 = 0;
let mut n: u64 = 0;
while j < raw.len() as u64 && n < 2 {
let Some(d) = rt::enc::hex_nibble(raw[j as usize]) else {
break;
};
v = (v * 16 + d as u64) % 256;
j += 1;
n += 1;
}
if n > 0 {
r.found = true;
r.val = v as u8;
r.next = j;
}
return Ok(r);
}
if c == b'o' {
let mut j: u64 = i + 1;
let mut v: u64 = 0;
let mut n: u64 = 0;
while j < raw.len() as u64 && n < 3 && raw[j as usize] >= b'0' && raw[j as usize] <= b'7' {
v = (v * 8 + (raw[j as usize] - b'0') as u64) % 256;
j += 1;
n += 1;
}
if n > 0 {
r.found = true;
r.val = v as u8;
r.next = j;
}
return Ok(r);
}
if c == b'd' {
let mut j: u64 = i + 1;
let mut v: u64 = 0;
let mut n: u64 = 0;
while j < raw.len() as u64 && n < 3 && raw[j as usize] >= b'0' && raw[j as usize] <= b'9' {
v = (v * 10 + (raw[j as usize] - b'0') as u64) % 256;
j += 1;
n += 1;
}
if n > 0 {
r.found = true;
r.val = v as u8;
r.next = j;
}
return Ok(r);
}
if c == b'c' && i + 1 < raw.len() as u64 {
let arg: u8 = raw[(i + 1) as usize];
if arg == b'\\' {
if i + 2 >= raw.len() as u64 {
return Ok(r);
}
let esc2: u8 = raw[(i + 2) as usize];
if esc2 == b'\\' || (esc2 == b'\n' && matches!(escaped_lf, EscapedLf::Allow)) {
r.found = true;
r.val = esc2 ^ 64;
r.next = i + 3;
return Ok(r);
}
return Err(make_error(RECURSIVE_CTRL_ESCAPE));
}
r.found = true;
r.val = arg.to_ascii_uppercase() ^ 64;
r.next = i + 2;
}
Ok(r)
}

/// Parse `\{m,n\}` (BRE, `i` at the backslash) or `{m,n}` (ERE, `i` at the brace).
pub(crate) fn parse_interval(raw: &[u8], i: u64, bre: bool) -> BreInterval {
let mut iv: BreInterval = BreInterval { valid: false, closed: false, has_min: false, has_max: false, has_comma: false, min: 0, max: 0, next: 0 };
let mut j: u64 = i + 1;
if bre {
if i + 1 >= raw.len() as u64 || raw[(i + 1) as usize] != b'{' {
return iv;
}
j = i + 2;
}
let mut m: u64 = 0;
let mut dm: u64 = 0;
while j < raw.len() as u64 && raw[j as usize] >= b'0' && raw[j as usize] <= b'9' {
if m < 100000000 {
m = m * 10 + (raw[j as usize] as u64 - 48);
}
dm = dm + 1;
j = j + 1;
}
if dm > 0 {
iv.has_min = true;
iv.min = m;
}
if j < raw.len() as u64 && raw[j as usize] == b',' {
iv.has_comma = true;
j = j + 1;
let mut x: u64 = 0;
let mut dx: u64 = 0;
while j < raw.len() as u64 && raw[j as usize] >= b'0' && raw[j as usize] <= b'9' {
if x < 100000000 {
x = x * 10 + (raw[j as usize] as u64 - 48);
}
dx = dx + 1;
j = j + 1;
}
if dx > 0 {
iv.has_max = true;
iv.max = x;
}
}
if bre {
if j + 1 < raw.len() as u64 && raw[j as usize] == b'\\' && raw[(j + 1) as usize] == b'}' {
iv.closed = true;
iv.next = j + 2;
}
} else if j < raw.len() as u64 && raw[j as usize] == b'}' {
iv.closed = true;
iv.next = j + 1;
}
if !iv.closed {
return iv;
}
if !(iv.has_min || iv.has_max || iv.has_comma) {
return iv;
}
if iv.has_min && iv.has_max && iv.min > iv.max {
return iv;
}
iv.valid = true;
iv
}

/// Render a validated interval as ERE bounds (`,n` becomes `{0,n}`).
pub(crate) fn emit_interval(out: &mut Bytes, iv: BreInterval) {
rt::push_byte(out, b'{');
if iv.has_min {
push_dec(out, iv.min);
} else {
rt::push_byte(out, b'0');
}
if iv.has_comma {
rt::push_byte(out, b',');
if iv.has_max {
push_dec(out, iv.max);
}
}
rt::push_byte(out, b'}');
}

// ---------------------------------------------------------------------------------------------
// Bracket expressions
// ---------------------------------------------------------------------------------------------
pub(crate) fn empty_bracket() -> BreBracket {
BreBracket { text: Bytes::new(), table: [0u8; 256], end: 0 }
}

pub(crate) fn name_is(a: &[u8], lit: &[u8]) -> bool {
if a.len() != lit.len() {
return false;
}
let mut i: u64 = 0;
while i < a.len() as u64 {
if a[i as usize] != lit[i as usize] {
return false;
}
i = i + 1;
}
true
}

pub(crate) fn fill_range(t: &mut [u8], lo: u8, hi: u8) {
let mut i: u64 = lo as u64;
let top: u64 = hi as u64;
while i <= top {
t[i as usize] = 1;
i = i + 1;
}
}

/// Fill `table` with the bytes of the C-locale POSIX class `name`; false when the name is unknown.
pub(crate) fn posix_fill(name: &[u8], table: &mut [u8]) -> bool {
if name_is(name, b"alnum") {
fill_range(table, b'0', b'9');
fill_range(table, b'A', b'Z');
fill_range(table, b'a', b'z');
} else if name_is(name, b"alpha") {
fill_range(table, b'A', b'Z');
fill_range(table, b'a', b'z');
} else if name_is(name, b"blank") {
table[9] = 1;
table[32] = 1;
} else if name_is(name, b"cntrl") {
fill_range(table, 0, 31);
table[127] = 1;
} else if name_is(name, b"digit") {
fill_range(table, b'0', b'9');
} else if name_is(name, b"graph") {
fill_range(table, 33, 126);
} else if name_is(name, b"lower") {
fill_range(table, b'a', b'z');
} else if name_is(name, b"print") {
fill_range(table, 32, 126);
} else if name_is(name, b"punct") {
fill_range(table, 33, 47);
fill_range(table, 58, 64);
fill_range(table, 91, 96);
fill_range(table, 123, 126);
} else if name_is(name, b"space") {
fill_range(table, 9, 13);
table[32] = 1;
} else if name_is(name, b"upper") {
fill_range(table, b'A', b'Z');
} else if name_is(name, b"xdigit") {
fill_range(table, b'0', b'9');
fill_range(table, b'A', b'F');
fill_range(table, b'a', b'f');
} else {
return false;
}
true
}

/// Read one bracket item at `i`: a single byte (literal, escape, collating element) or a POSIX
/// class name. Under `flags.posix` every backslash is literal; otherwise it stays literal unless
/// `gnu_escape` recognizes it.
pub(crate) fn read_class_atom(raw: &[u8], i: u64, flags: RegexFlags) -> Result<BreClassAtom, SedError> {
if i >= raw.len() as u64 {
return Err(make_error("Unmatched [, [^, [:, [., or [="));
}
let b: u8 = raw[i as usize];
if b == b'[' && i + 1 < raw.len() as u64 {
let kind: u8 = raw[(i + 1) as usize];
if kind == b':' {
let mut j: u64 = i + 2;
while j + 1 < raw.len() as u64 {
if raw[j as usize] == b':' && raw[(j + 1) as usize] == b']' {
break;
}
j = j + 1;
}
if j + 1 >= raw.len() as u64 {
return Err(make_error("Unmatched [, [^, [:, [., or [="));
}
return Ok(BreClassAtom { ok: true, is_posix: true, name_start: i + 2, name_end: j, next: j + 2, is_byte: false, val: 0 });
}
if kind == b'.' || kind == b'=' {
let mut j: u64 = i + 2;
while j + 1 < raw.len() as u64 {
if raw[j as usize] == kind && raw[(j + 1) as usize] == b']' {
break;
}
j = j + 1;
}
if j + 1 >= raw.len() as u64 {
return Err(make_error("Unmatched [, [^, [:, [., or [="));
}
if j != i + 3 {
return Err(make_error("Invalid collation character"));
}
return Ok(BreClassAtom { ok: true, is_byte: true, val: raw[(i + 2) as usize], next: j + 2, is_posix: false, name_start: 0, name_end: 0 });
}
}
if b == b'\\' {
if i + 1 >= raw.len() as u64 {
return Err(make_error("Unmatched [, [^, [:, [., or [="));
}
if flags.posix {
return Ok(BreClassAtom { ok: true, is_byte: true, val: b'\\', next: i + 1, is_posix: false, name_start: 0, name_end: 0 });
}
let esc: SedEscape = gnu_escape(raw, i + 1, EscapedLf::Reject)?;
if esc.found {
return Ok(BreClassAtom { ok: true, is_byte: true, val: esc.val, next: esc.next, is_posix: false, name_start: 0, name_end: 0 });
}
return Ok(BreClassAtom { ok: true, is_byte: true, val: b'\\', next: i + 1, is_posix: false, name_start: 0, name_end: 0 });
}
Ok(BreClassAtom { ok: true, is_byte: true, val: b, next: i + 1, is_posix: false, name_start: 0, name_end: 0 })
}

/// Translate one `[...]` at `start` into an ERE class plus its byte table. A `]` in first
/// position is a member, `-` is literal at either end, a class may not end a range, `[[:name:]]`
/// passes through for C-locale POSIX classes, `flags.multiline` excludes `\n` from negated
/// classes, and `flags.posix` keeps backslashes literal.
pub(crate) fn parse_bracket(raw: &[u8], start: u64, flags: RegexFlags) -> Result<BreBracket, SedError> {
let mut i: u64 = start + 1;
let mut neg: bool = false;
if i < raw.len() as u64 && raw[i as usize] == b'^' {
neg = true;
i = i + 1;
}
let mut text: Bytes = Bytes::new();
rt::push_byte(&mut text, b'[');
if neg {
rt::push_byte(&mut text, b'^');
if flags.multiline {
rt::push_byte(&mut text, b'\\');
rt::push_byte(&mut text, b'n');
}
}
let mut table: [u8; 256] = [0u8; 256];
let mut first: bool = true;
let mut closed: bool = false;
while i < raw.len() as u64 {
if raw[i as usize] == b']' && !first {
closed = true;
i = i + 1;
break;
}
let item: BreClassAtom = read_class_atom(raw, i, flags)?;
if item.is_posix {
let name = &raw[item.name_start as usize..item.name_end as usize];
if !posix_fill(name, &mut table) {
return Err(make_error("Invalid character class name"));
}
rt::push_byte(&mut text, b'[');
rt::push_byte(&mut text, b':');
rt::push_bytes(&mut text, name);
rt::push_byte(&mut text, b':');
rt::push_byte(&mut text, b']');
if item.next < raw.len() as u64 && raw[item.next as usize] == b'-' && item.next + 1 < raw.len() as u64 && raw[(item.next + 1) as usize] != b']' {
return Err(make_error("Invalid range end"));
}
i = item.next;
first = false;
continue;
}
let lo: u8 = item.val;
let mut next: u64 = item.next;
let mut ranged: bool = false;
if next < raw.len() as u64 && raw[next as usize] == b'-' && next + 1 < raw.len() as u64 && raw[(next + 1) as usize] != b']' {
let hi_item: BreClassAtom = read_class_atom(raw, next + 1, flags)?;
if !hi_item.is_byte {
return Err(make_error("Invalid range end"));
}
let hi: u8 = hi_item.val;
if lo > hi {
return Err(make_error("Invalid range end"));
}
fill_range(&mut table, lo, hi);
push_class_byte(&mut text, lo);
rt::push_byte(&mut text, b'-');
push_class_byte(&mut text, hi);
next = hi_item.next;
ranged = true;
}
if !ranged {
table[lo as u64 as usize] = 1;
push_class_byte(&mut text, lo);
}
i = next;
first = false;
}
if !closed {
return Err(make_error("Unmatched [, [^, [:, [., or [="));
}
if neg {
let mut k: u64 = 0;
while k < 256 {
if table[k as usize] == 0 {
table[k as usize] = 1;
} else {
table[k as usize] = 0;
}
k = k + 1;
}
if flags.multiline {
let nl: u8 = b'\n';
table[nl as u64 as usize] = 0;
}
}
rt::push_byte(&mut text, b']');
Ok(BreBracket { text, table, end: i })
}
