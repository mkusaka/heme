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
let radix: Option<(u64, u64)> = match c {
b'x' => Some((16, 2)),
b'o' => Some((8, 3)),
b'd' => Some((10, 3)),
_ => None,
};
if let Some((base, limit)) = radix {
let mut j: u64 = i + 1;
let mut v: u64 = 0;
let mut n: u64 = 0;
while j < raw.len() as u64 && n < limit {
let Some(d) = rt::enc::hex_nibble(raw[j as usize]) else {
break;
};
let dv = d as u64;
if dv >= base {
break;
}
v = (v * base + dv) % 256;
j += 1;
n += 1;
}
if n > 0 {
return Ok(SedEscape { found: true, val: v as u8, next: j });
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

#[derive(Clone, Copy, Debug)]
pub(crate) enum RegexNormState {
Outside,
BracketStart,
BracketBody,
BracketElem(u8),
}

pub(crate) fn push_norm_escape(out: &mut Vec<u8>, raw: &[u8], i: u64, state: RegexNormState) -> Result<u64, SedError> {
let in_bracket = !matches!(state, RegexNormState::Outside);
if i + 1 < raw.len() as u64 {
let c = raw[(i + 1) as usize];
if c == b'\\' {
out.extend_from_slice(b"\\\\");
return Ok(i + 2);
}
if !in_bracket && c == b'\n' {
out.push(b'\n');
return Ok(i + 2);
}
let esc = gnu_escape(raw, i + 1, if in_bracket {
EscapedLf::Reject
} else {
EscapedLf::Allow
})?;
if esc.found {
out.push(esc.val);
return Ok(esc.next);
}
if c == b'x' || c == b'd' || c == b'o' {
out.push(c);
return Ok(i + 2);
}
if c == b'c' && i + 2 == raw.len() as u64 {
out.push(b'\\');
return Ok(i + 2);
}
if !in_bracket {
out.extend_from_slice(&raw[i as usize..(i + 2) as usize]);
return Ok(i + 2);
}
}
out.push(b'\\');
Ok(i + 1)
}

/// Expand GNU one-byte escapes once before regex compilation so bytes like `\x2e` and `\x5c` act
/// as regex syntax without a second escape pass. `\\` stays paired, zero-digit `\x`/`\d`/`\o` drop
/// their backslash, a trailing `\c` becomes a lone `\`, and outside `[...]` `\<LF>` becomes LF;
/// `flags.posix` keeps `[...]` raw.
pub(crate) fn normalize_regex_escapes(raw: &[u8], flags: RegexFlags) -> Result<Vec<u8>, SedError> {
let mut out: Vec<u8> = Vec::with_capacity(raw.len());
let mut state = RegexNormState::Outside;
let mut i: u64 = 0;
while i < raw.len() as u64 {
let b = raw[i as usize];
match state {
RegexNormState::Outside => {
if b == b'\\' {
i = push_norm_escape(&mut out, raw, i, state)?;
continue;
}
out.push(b);
i += 1;
if b == b'[' {
if i < raw.len() as u64 && raw[i as usize] == b'^' {
out.push(b'^');
i += 1;
}
state = RegexNormState::BracketStart;
}
},
RegexNormState::BracketStart | RegexNormState::BracketBody => {
let kind = if b == b'[' {
par_bracket_kind(raw, i)
} else {
0
};
if kind != 0 {
out.extend_from_slice(&raw[i as usize..(i + 2) as usize]);
i += 2;
state = RegexNormState::BracketElem(kind);
} else if b == b'\\' && !flags.posix {
i = push_norm_escape(&mut out, raw, i, state)?;
state = RegexNormState::BracketBody;
} else {
out.push(b);
i += 1;
state = if b == b']' && matches!(state, RegexNormState::BracketBody) {
RegexNormState::Outside
} else {
RegexNormState::BracketBody
};
}
},
RegexNormState::BracketElem(kind) => {
if b == kind && i + 1 < raw.len() as u64 && raw[(i + 1) as usize] == b']' {
out.extend_from_slice(&raw[i as usize..(i + 2) as usize]);
i += 2;
state = RegexNormState::BracketBody;
} else if b == b'\\' && !flags.posix {
i = push_norm_escape(&mut out, raw, i, state)?;
} else {
out.push(b);
i += 1;
}
},
}
}
Ok(out)
}

pub(crate) fn scan_interval_bound(raw: &[u8], at: &mut u64) -> Option<u64> {
let start = *at;
let mut val: u64 = 0;
while *at < raw.len() as u64 && raw[*at as usize].is_ascii_digit() {
if val < 100_000_000 {
val = val * 10 + (raw[*at as usize] - b'0') as u64;
}
*at += 1;
}
if *at > start {
Some(val)
} else {
None
}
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
if let Some(m) = scan_interval_bound(raw, &mut j) {
iv.has_min = true;
iv.min = m;
}
if j < raw.len() as u64 && raw[j as usize] == b',' {
iv.has_comma = true;
j = j + 1;
if let Some(x) = scan_interval_bound(raw, &mut j) {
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
rt::bytes::bytes_::push_u64(out, iv.min);
} else {
rt::push_byte(out, b'0');
}
if iv.has_comma {
rt::push_byte(out, b',');
if iv.has_max {
rt::bytes::bytes_::push_u64(out, iv.max);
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
if rt::bytes::eq(name, b"alnum") {
fill_range(table, b'0', b'9');
fill_range(table, b'A', b'Z');
fill_range(table, b'a', b'z');
} else if rt::bytes::eq(name, b"alpha") {
fill_range(table, b'A', b'Z');
fill_range(table, b'a', b'z');
} else if rt::bytes::eq(name, b"blank") {
table[9] = 1;
table[32] = 1;
} else if rt::bytes::eq(name, b"cntrl") {
fill_range(table, 0, 31);
table[127] = 1;
} else if rt::bytes::eq(name, b"digit") {
fill_range(table, b'0', b'9');
} else if rt::bytes::eq(name, b"graph") {
fill_range(table, 33, 126);
} else if rt::bytes::eq(name, b"lower") {
fill_range(table, b'a', b'z');
} else if rt::bytes::eq(name, b"print") {
fill_range(table, 32, 126);
} else if rt::bytes::eq(name, b"punct") {
fill_range(table, 33, 47);
fill_range(table, 58, 64);
fill_range(table, 91, 96);
fill_range(table, 123, 126);
} else if rt::bytes::eq(name, b"space") {
fill_range(table, 9, 13);
table[32] = 1;
} else if rt::bytes::eq(name, b"upper") {
fill_range(table, b'A', b'Z');
} else if rt::bytes::eq(name, b"xdigit") {
fill_range(table, b'0', b'9');
fill_range(table, b'A', b'F');
fill_range(table, b'a', b'f');
} else {
return false;
}
true
}

/// Read one bracket item at `i` from a pattern already passed through `normalize_regex_escapes`:
/// a single literal byte (including `\`), a collating element, or a POSIX class name.
pub(crate) fn read_class_atom(raw: &[u8], i: u64) -> Result<BreClassAtom, SedError> {
if i >= raw.len() as u64 {
return Err(make_error("Unmatched [, [^, [:, [., or [="));
}
let b: u8 = raw[i as usize];
if b == b'[' && i + 1 < raw.len() as u64 {
let kind: u8 = raw[(i + 1) as usize];
if kind == b':' || kind == b'.' || kind == b'=' {
let mut j: u64 = i + 2;
while j + 1 < raw.len() as u64 {
if raw[j as usize] == kind && raw[(j + 1) as usize] == b']' {
break;
}
j += 1;
}
if j + 1 >= raw.len() as u64 {
return Err(make_error("Unmatched [, [^, [:, [., or [="));
}
if kind == b':' {
return Ok(BreClassAtom { ok: true, is_posix: true, name_start: i + 2, name_end: j, next: j + 2, is_byte: false, val: 0 });
}
if j != i + 3 {
return Err(make_error("Invalid collation character"));
}
return Ok(BreClassAtom { ok: true, is_byte: true, val: raw[(i + 2) as usize], next: j + 2, is_posix: false, name_start: 0, name_end: 0 });
}
}
Ok(BreClassAtom { ok: true, is_byte: true, val: b, next: i + 1, is_posix: false, name_start: 0, name_end: 0 })
}

/// Tracks whether a bracket expression mimics an un-doubled POSIX class like `[:space:]`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ColonBracketState {
Start,
OnlyColons,
OpenOther,
OpenEndsColon,
Plain,
}

/// Advances `state` for one plain (non-range, non-bracket-element) byte member `b`.
pub(crate) fn colon_bracket_step_byte(state: ColonBracketState, b: u8) -> ColonBracketState {
if b == b':' {
match state {
ColonBracketState::Start | ColonBracketState::OnlyColons => ColonBracketState::OnlyColons,
ColonBracketState::OpenOther | ColonBracketState::OpenEndsColon => ColonBracketState::OpenEndsColon,
ColonBracketState::Plain => ColonBracketState::Plain,
}
} else {
match state {
ColonBracketState::Start | ColonBracketState::Plain => ColonBracketState::Plain,
ColonBracketState::OnlyColons | ColonBracketState::OpenOther | ColonBracketState::OpenEndsColon => ColonBracketState::OpenOther,
}
}
}

/// Translate one `[...]` at `start` into an ERE class plus its byte table. A `]` in first
/// position is a member, `-` is literal at either end, a class may not end a range, `[[:name:]]`
/// passes through for C-locale POSIX classes, `flags.icase` folds ASCII range endpoints to
/// uppercase before checking order (splitting ranges across `a`..`z` so lowercase bytes do not
/// pull in `A`..`Z`), `flags.multiline` excludes `\n` from negated classes, and backslashes are
/// already literal after `normalize_regex_escapes`. Note that `table` is not case-mirrored under
/// `flags.icase` (it reflects the emitted text before `(?i)`), so it is valid for direct byte
/// matching only when `!flags.icase`.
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
let mut colon = ColonBracketState::Start;
while i < raw.len() as u64 {
if raw[i as usize] == b']' && !first {
closed = true;
i = i + 1;
break;
}
let item: BreClassAtom = read_class_atom(raw, i)?;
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
colon = ColonBracketState::Plain;
i = item.next;
first = false;
continue;
}
let is_bracket_elem = raw[i as usize] == b'[' && item.next > i + 1;
let mut lo: u8 = item.val;
let mut next: u64 = item.next;
let mut ranged: bool = false;
if next < raw.len() as u64 && raw[next as usize] == b'-' && next + 1 < raw.len() as u64 && raw[(next + 1) as usize] != b']' {
let hi_item: BreClassAtom = read_class_atom(raw, next + 1)?;
if !hi_item.is_byte {
return Err(make_error("Invalid range end"));
}
let mut hi: u8 = hi_item.val;
if flags.icase {
lo = lo.to_ascii_uppercase();
hi = hi.to_ascii_uppercase();
}
if lo > hi {
return Err(make_error("Invalid range end"));
}
if flags.icase && lo < b'a' && hi > b'z' {
fill_range(&mut table, lo, b'`');
push_class_byte(&mut text, lo);
rt::push_byte(&mut text, b'-');
push_class_byte(&mut text, b'`');
lo = b'{';
}
fill_range(&mut table, lo, hi);
push_class_byte(&mut text, lo);
rt::push_byte(&mut text, b'-');
push_class_byte(&mut text, hi);
next = hi_item.next;
ranged = true;
colon = ColonBracketState::Plain;
}
if !ranged {
table[lo as u64 as usize] = 1;
push_class_byte(&mut text, lo);
colon = if is_bracket_elem {
ColonBracketState::Plain
} else {
colon_bracket_step_byte(colon, lo)
};
}
i = next;
first = false;
}
if !closed {
return Err(make_error("Unmatched [, [^, [:, [., or [="));
}
if !flags.posix && matches!(colon, ColonBracketState::OpenEndsColon) {
return Err(make_error("character class syntax is [[:space:]], not [:space:]"));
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
