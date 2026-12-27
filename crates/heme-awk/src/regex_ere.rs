//! `apps/bawk2/regex_ere.blood`.
use crate::*;

pub const REGEX_CACHE_MAX_ENTRIES: u64 = 256;

pub const REGEX_CACHE_MAX_BYTES: u64 = 8_388_608;

pub(crate) const ERE_DUP_MAX: u32 = 255;

pub(crate) const ERE_PAT_DEPTH_LIMIT: u32 = 32;

pub(crate) const ERE_GSUB_PREALLOC_CAP: u64 = 2_097_152;

pub(crate) const PREFILTER_MAX_ANYOF: u64 = 16;

pub(crate) const TEDDY_MAX_ARMS: u64 = 64;

pub(crate) const NO_MATCH_CP: u32 = 0x11ffff;

pub(crate) const CACHE_SIP_K0: u64 = 0x0706050403020100;

pub(crate) const CACHE_SIP_K1: u64 = 0x0f0e0d0c0b0a0908;

pub(crate) const POSIX_NAMES: [&str; 12] = ["alnum", "alpha", "blank", "cntrl", "digit", "graph", "lower", "print", "punct", "space", "upper", "xdigit"];

pub(crate) const POSIX_UNI: [&str; 12] = ["\\p{Alphabetic}\\p{Nd}", "[\\p{Alphabetic}\\p{Nd}--0-9]", "\\x09 \\u{1680}\\u{2000}-\\u{200a}\\u{202f}\\u{205f}\\u{3000}", "\\x00-\\x1f\\x7f-\\u{9f}", "0-9", "[\\p{Assigned}--\\x00-\\x20\\x7f-\\u{9f}\\u{1680}\\u{2000}-\\u{200a}\\u{2028}\\u{2029}\\u{202f}\\u{205f}\\u{3000}]", "\\p{Lowercase}", "[\\p{Assigned}--\\x00-\\x1f\\x7f-\\u{9f}]", "\\p{P}\\p{S}", "\\x09-\\x0d \\u{1680}\\u{2000}-\\u{200a}\\u{2028}\\u{2029}\\u{202f}\\u{205f}\\u{3000}", "\\p{Uppercase}", "0-9A-Fa-f"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchSpan {
pub lo: u64,
pub hi: u64,
}
rt::shown_piece!(MatchSpan);
impl std::fmt::Display for MatchSpan {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "MatchSpan {{ lo: {}, hi: {} }}", self.lo, self.hi)
}
}

#[derive(Debug)]
pub(crate) enum FastEngine {
General,
Empty,
Literal { needle: Bytes, p0: u64, p1: u64, b0: u8, b1: u8 },
Prefix(Bytes),
PrefixSet { needle: Bytes, set: ByteSet },
Suffix(Bytes),
Exact(Bytes),
ByteSet { set: ByteSet, plus: bool },
ByteSetSeq { head: ByteSet, tail: ByteSet },
TeddyAlt(heme_regex::Teddy),
ReqLit { needle: Bytes, p0: u64, p1: u64, b0: u8, b1: u8 },
}

#[derive(Debug)]
pub struct AwkRegex {
pub raw_pat: Bytes,
pub enc: Encoding,
pub posix_mode: bool,
pub paragraph_wrapped: bool,
pub approx_bytes: u64,
pub matcher: Option<heme_regex::Matcher>,
pub(crate) ascii_matcher: Option<heme_regex::Matcher>,
pub(crate) key_hash: u64,
pub(crate) engine: FastEngine,
}

#[derive(Debug)]
pub struct RegexCacheEntry {
pub active: bool,
pub gen_: u32,
pub pins: u32,
pub stamp: u64,
pub re: std::rc::Rc<Option<AwkRegex>>,
}

#[derive(Debug)]
pub struct RegexCache {
pub const_count: u64,
pub entries: Vec<RegexCacheEntry>,
pub total_bytes: u64,
pub clock: u64,
pub scratch: heme_regex::Scratch,
pub(crate) raw_spans: Vec<heme_regex::Span>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct GroupFrame {
pub start_pos: u64,
pub atom_count: u64,
pub has_alt: bool,
pub max_depth: u32,
pub last_is_anchor: bool,
pub last_has_quant: bool,
pub last_was_dollar: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum IntervalScan {
NotInterval,
Ok { min_v: u32, has_max: bool, max_v: u32, next_pos: u64 },
TooLarge,
Reversed,
}

#[derive(Debug)]
pub(crate) struct EreState {
pub pos: u64,
pub enc: Encoding,
pub posix_mode: bool,
pub max_depth: u32,
pub buf: Bytes,
pub open_starts: Vec<u64>,
}

pub(crate) fn clone_slice(s: &[u8]) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len());
if !s.is_empty() {
rt::push_bytes(&mut b, s);
}
b
}

#[inline]
pub(crate) fn empty_frame(start_pos: u64) -> GroupFrame {
GroupFrame { start_pos, atom_count: 0, has_alt: false, max_depth: 0, last_is_anchor: false, last_has_quant: false, last_was_dollar: false }
}

#[inline]
pub(crate) fn make_awk_re(raw_pat: Bytes, enc: Encoding, posix_mode: bool, paragraph_wrapped: bool, approx_bytes: u64, matcher: Option<heme_regex::Matcher>, engine: FastEngine) -> AwkRegex {
let kh: u64 = cache_key_hash(&raw_pat, enc, posix_mode, paragraph_wrapped);
AwkRegex { raw_pat, enc, posix_mode, paragraph_wrapped, approx_bytes, matcher, key_hash: kh, engine, ascii_matcher: None }
}

#[inline]
pub(crate) fn ere_prefix(enc: Encoding, paragraph_wrap: bool) -> Str {
if matches!(enc, Encoding::Single) {
if paragraph_wrap {
Str::lit("(?s-u)(?:\\n|")
} else {
Str::lit("(?s-u)")
}
} else if paragraph_wrap {
Str::lit("(?s)(?:\\n|")
} else {
Str::lit("(?s)")
}
}

#[inline]
pub(crate) fn is_safe_ascii(b: u8) -> bool {
(b >= b'a' && b <= b'z') || (b >= b'A' && b <= b'Z') || (b >= b'0' && b <= b'9') || b == b' ' || b == b':' || b == b'=' || b == b',' || b == b'/' || b == b'_' || b == b';' || b == b'!' || b == b'@' || b == b'#' || b == b'%' || b == b'<' || b == b'>'
}

#[inline]
pub(crate) fn hex_lo(v: u32) -> u8 {
let d: u8 = (v & 0xf) as u8;
if d < 10 {
b'0' + d
} else {
b'a' + (d - 10)
}
}

pub(crate) fn push_hex_byte(out: &mut Bytes, b: u8) {
rt::push_bytes(out, "\\x".as_bytes());
rt::push_byte(out, hex_lo((b >> 4) as u32));
rt::push_byte(out, hex_lo(b as u32));
}

pub(crate) fn push_escaped_cp(out: &mut Bytes, cp: u32, enc: Encoding) {
if cp < 128 {
let b: u8 = cp as u8;
if is_safe_ascii(b) {
rt::push_byte(out, b);
} else {
push_hex_byte(out, b);
}
return;
}
if matches!(enc, Encoding::Single) {
push_hex_byte(out, cp as u8);
return;
}
rt::push_bytes(out, "\\u{".as_bytes());
let mut started: bool = false;
let mut shift: u32 = 20;
loop {
let nib: u32 = (cp >> shift) & 0xf;
if nib != 0 || started || shift == 0 {
rt::push_byte(out, hex_lo(nib));
started = true;
}
if shift == 0 {
break;
}
shift -= 4;
}
rt::push_byte(out, b'}');
}

pub(crate) fn posix_class_flag(name: &[u8]) -> Option<u16> {
for i in 0u64..12 {
if rt::bytes::eq(name, POSIX_NAMES[i as usize].as_bytes()) {
return Some(1u16 << i as u16);
}
}
None
}

pub(crate) fn push_posix_classes(out: &mut Bytes, mask: u16, enc: Encoding) {
for i in 0u64..12 {
if (mask & (1u16 << i as u16)) == 0 {
continue;
}
if matches!(enc, Encoding::Single) {
rt::push_bytes(out, "[:".as_bytes());
rt::push_bytes(out, POSIX_NAMES[i as usize].as_bytes());
rt::push_bytes(out, ":]".as_bytes());
} else {
rt::push_bytes(out, POSIX_UNI[i as usize].as_bytes());
}
}
}

#[inline]
pub(crate) fn raw_byte_cp(byte_v: u8, enc: Encoding) -> u32 {
if matches!(enc, Encoding::Utf8) && byte_v >= 0x80 {
0xdc00 + byte_v as u32
} else {
byte_v as u32
}
}

pub(crate) fn read_escaped_cp_at(sb: &[u8], pos_in: u64, enc: Encoding) -> Result<(u32, u64), RegexError> {
if pos_in >= sb.len() as u64 {
return Err(RegexError::Invalid(Str::lit("trailing backslash in regular expression")));
}
let mut pos: u64 = pos_in + 1;
let c: u8 = sb[pos_in as usize];
if c == b'a' {
return Ok((7, pos));
}
if c == b'b' {
return Ok((8, pos));
}
if c == b'f' {
return Ok((12, pos));
}
if c == b'n' {
return Ok((10, pos));
}
if c == b'r' {
return Ok((13, pos));
}
if c == b't' {
return Ok((9, pos));
}
if c == b'v' {
return Ok((11, pos));
}
if c >= b'0' && c <= b'7' {
let mut oct: u32 = (c - b'0') as u32;
let mut d: u64 = 1;
while d < 3 && pos < sb.len() as u64 && sb[pos as usize] >= b'0' && sb[pos as usize] <= b'7' {
oct = (oct << 3) | (sb[pos as usize] - b'0') as u32;
pos += 1;
d += 1;
}
return Ok((raw_byte_cp((oct & 0xff) as u8, enc), pos));
}
if c == b'x' {
if pos < sb.len() as u64 && hex_val(sb[pos as usize]) < 16 {
let mut hx: u32 = hex_val(sb[pos as usize]);
pos += 1;
if pos < sb.len() as u64 && hex_val(sb[pos as usize]) < 16 {
hx = (hx << 4) | hex_val(sb[pos as usize]);
pos += 1;
}
return Ok((raw_byte_cp((hx & 0xff) as u8, enc), pos));
}
return Ok((120, pos));
}
if c == b'u' {
if pos < sb.len() as u64 && hex_val(sb[pos as usize]) < 16 {
let mut ux: u32 = 0;
let mut d: u64 = 0;
while d < 8 && pos < sb.len() as u64 && hex_val(sb[pos as usize]) < 16 {
ux = (ux << 4) | hex_val(sb[pos as usize]);
pos += 1;
d += 1;
}
return Ok((if (ux >= 0xd800 && ux <= 0xdfff) || ux > 0x10ffff {
NO_MATCH_CP
} else {
ux
}, pos));
}
return Ok((117, pos));
}
if c >= 0x80 {
let u: CharUnit = decode_unit(sb, pos_in, enc);
return Ok((u.cp, pos_in + u.byte_len));
}
Ok((c as u32, pos))
}

pub(crate) fn read_unit_cp(sb: &[u8], st: &mut EreState) -> Result<u32, RegexError> {
if sb[st.pos as usize] == b'\\' {
let (cp, next_pos) = read_escaped_cp_at(sb, st.pos + 1, st.enc)?;
st.pos = next_pos;
return Ok(cp);
}
let u: CharUnit = decode_unit(sb, st.pos, st.enc);
st.pos += u.byte_len;
Ok(u.cp)
}

pub(crate) fn find_bracket_close(sb: &[u8], start: u64, kind: u8) -> Option<u64> {
let mut i: u64 = start;
while i + 1 < sb.len() as u64 {
if sb[i as usize] == kind && sb[(i + 1) as usize] == b']' {
return Some(i);
}
i += 1;
}
None
}

pub(crate) fn decode_single_coll(sb: &[u8], lo: u64, hi: u64, enc: Encoding) -> Result<u32, RegexError> {
if hi == lo {
return Err(RegexError::Invalid(Str::lit("empty collating or equivalence element")));
}
let u: CharUnit = decode_unit(sb, lo, enc);
if lo + u.byte_len != hi {
return Err(RegexError::Invalid(Str::lit("unsupported multi-character collating element")));
}
Ok(u.cp)
}

pub(crate) fn translate_bracket(sb: &[u8], st: &mut EreState) -> Result<(), RegexError> {
let negated: bool = st.pos < sb.len() as u64 && sb[st.pos as usize] == b'^';
if negated {
st.pos += 1;
}
let mut ranges: Vec<(u32, u32)> = Vec::new();
let mut pmask: u16 = 0;
let mut first: bool = true;
let mut has_prev: bool = false;
let mut prev_cp: u32 = 0;
loop {
if st.pos >= sb.len() as u64 {
return Err(RegexError::Invalid(Str::lit("unterminated bracket expression")));
}
let b: u8 = sb[st.pos as usize];
if b == b']' && !first {
st.pos += 1;
break;
}
first = false;
if b == b'[' && st.pos + 2 < sb.len() as u64 {
let kind: u8 = sb[(st.pos + 1) as usize];
if kind == b':' || kind == b'.' || kind == b'=' {
if let Some(close) = find_bracket_close(sb, st.pos + 2, kind) {
let lo: u64 = st.pos + 2;
st.pos = close + 2;
if kind == b':' {
let Some(fl) = posix_class_flag(&sb[lo as usize..close as usize]) else {
return Err(RegexError::Invalid(Str::lit("unknown POSIX character class")));
};
pmask = pmask | fl;
has_prev = false;
continue;
}
let cp: u32 = decode_single_coll(sb, lo, close, st.enc)?;
ranges.push((cp, cp));
prev_cp = cp;
has_prev = kind == b'.';
continue;
}
}
}
if b == b'-' && has_prev && st.pos + 1 < sb.len() as u64 && sb[(st.pos + 1) as usize] != b']' {
st.pos += 1;
let end_cp: u32 = if st.pos + 2 < sb.len() as u64 && sb[st.pos as usize] == b'[' && (sb[(st.pos + 1) as usize] == b':' || sb[(st.pos + 1) as usize] == b'.' || sb[(st.pos + 1) as usize] == b'=') {
let kind: u8 = sb[(st.pos + 1) as usize];
match find_bracket_close(sb, st.pos + 2, kind) {
Some(close) => {
let lo: u64 = st.pos + 2;
st.pos = close + 2;
if kind != b'.' {
return Err(RegexError::Invalid(Str::lit("invalid range endpoint in bracket expression")));
}
decode_single_coll(sb, lo, close, st.enc)?
},
None => read_unit_cp(sb, st)?,
}
} else {
read_unit_cp(sb, st)?
};
if prev_cp > end_cp {
return Err(RegexError::Invalid(Str::lit("inverted range in bracket expression")));
}
let _ = ranges.pop().ok_or(NotFound {}).unwrap_or_else(|_| (0, 0));
ranges.push((prev_cp, end_cp));
has_prev = false;
continue;
}
let cp: u32 = read_unit_cp(sb, st)?;
ranges.push((cp, cp));
prev_cp = cp;
has_prev = true;
}
let max_cp: u32 = if matches!(st.enc, Encoding::Single) {
0xff
} else {
0x10ffff
};
let body_start: u64 = st.buf.len() as u64;
rt::push_byte(&mut st.buf, b'[');
if negated {
rt::push_byte(&mut st.buf, b'^');
}
let mut emitted: u64 = 0;
for i in 0..ranges.len() as u64 {
let (lo, hi) = ranges[i as usize];
if lo > max_cp {
continue;
}
let chi: u32 = if hi > max_cp {
max_cp
} else {
hi
};
{ let enc = st.enc; push_escaped_cp(&mut st.buf, lo, enc) };
if chi > lo {
rt::push_byte(&mut st.buf, b'-');
{ let enc = st.enc; push_escaped_cp(&mut st.buf, chi, enc) };
}
emitted += 1;
}
if pmask != 0 {
{ let enc = st.enc; push_posix_classes(&mut st.buf, pmask, enc) };
emitted += 1;
}
if emitted == 0 {
st.buf.truncate(body_start as usize);
rt::push_bytes(&mut st.buf, (if negated {
"."
} else {
"[a--a]"
}).as_bytes());
return Ok(());
}
rt::push_byte(&mut st.buf, b']');
Ok(())
}

pub(crate) fn scan_dup_u32(sb: &[u8], pos_in: u64) -> (u32, u64) {
let mut i: u64 = pos_in;
let mut v: u32 = 0;
while i < sb.len() as u64 && sb[i as usize] >= b'0' && sb[i as usize] <= b'9' {
if v <= ERE_DUP_MAX {
v = v * 10 + (sb[i as usize] - b'0') as u32;
if v > ERE_DUP_MAX {
v = ERE_DUP_MAX + 1;
}
}
i += 1;
}
(v, i)
}

pub(crate) fn parse_interval_at(sb: &[u8], pos: u64) -> IntervalScan {
let n: u64 = sb.len() as u64;
if pos + 2 >= n || sb[pos as usize] != b'{' || sb[(pos + 1) as usize] < b'0' || sb[(pos + 1) as usize] > b'9' {
return IntervalScan::NotInterval;
}
let (min_v, i) = scan_dup_u32(sb, pos + 1);
if i >= n {
return IntervalScan::NotInterval;
}
if sb[i as usize] == b'}' {
return if min_v > ERE_DUP_MAX {
IntervalScan::TooLarge
} else {
IntervalScan::Ok { min_v, has_max: true, max_v: min_v, next_pos: i + 1 }
};
}
if sb[i as usize] != b',' || i + 1 >= n {
return IntervalScan::NotInterval;
}
let j: u64 = i + 1;
if sb[j as usize] == b'}' {
return if min_v > ERE_DUP_MAX {
IntervalScan::TooLarge
} else {
IntervalScan::Ok { min_v, has_max: false, max_v: 0, next_pos: j + 1 }
};
}
if sb[j as usize] < b'0' || sb[j as usize] > b'9' {
return IntervalScan::NotInterval;
}
let (max_v, k) = scan_dup_u32(sb, j);
if k >= n || sb[k as usize] != b'}' {
return IntervalScan::NotInterval;
}
if min_v > ERE_DUP_MAX || max_v > ERE_DUP_MAX {
return IntervalScan::TooLarge;
}
if max_v < min_v {
return IntervalScan::Reversed;
}
IntervalScan::Ok { min_v, has_max: true, max_v, next_pos: k + 1 }
}

pub(crate) fn fail_interval_err(iv: IntervalScan) -> Result<(), RegexError> {
match iv {
IntervalScan::TooLarge => Err(RegexError::Invalid(Str::lit("repetition bound exceeds 255"))),
IntervalScan::Reversed => Err(RegexError::Invalid(Str::lit("repetition bound min exceeds max"))),
_ => Ok(()),
}
}

pub(crate) fn consume_quantifiers(sb: &[u8], st: &mut EreState, atom_start: u64, anc_in: bool, q_in: bool, d_in: u32) -> Result<(bool, bool, u32), RegexError> {
let mut anc: bool = anc_in;
let mut has_q: bool = q_in;
let mut depth: u32 = d_in;
while st.pos < sb.len() as u64 {
let b: u8 = sb[st.pos as usize];
if b == b'*' || b == b'+' || b == b'?' {
if has_q || anc {
depth += 1;
if depth >= st.max_depth {
return Err(RegexError::TooDeep);
}
st.open_starts.push(atom_start);
rt::push_byte(&mut st.buf, b')');
anc = false;
}
rt::push_byte(&mut st.buf, b);
st.pos += 1;
has_q = true;
} else if b == b'{' {
let iv: IntervalScan = parse_interval_at(sb, st.pos);
match iv {
IntervalScan::NotInterval => break,
IntervalScan::TooLarge | IntervalScan::Reversed => fail_interval_err(iv)?,
IntervalScan::Ok { min_v, has_max, max_v, next_pos } => {
if has_q || anc {
depth += 1;
if depth >= st.max_depth {
return Err(RegexError::TooDeep);
}
st.open_starts.push(atom_start);
rt::push_byte(&mut st.buf, b')');
anc = false;
}
rt::push_byte(&mut st.buf, b'{');
rt::bytes::bytes_::push_u64(&mut st.buf, min_v as u64);
rt::push_byte(&mut st.buf, b',');
if has_max {
rt::bytes::bytes_::push_u64(&mut st.buf, max_v as u64);
}
rt::push_byte(&mut st.buf, b'}');
st.pos = next_pos;
has_q = true;
},
}
} else {
break;
}
}
Ok((anc, has_q, depth))
}

pub(crate) fn finalize_translated(buf: &Bytes, open_starts: &Vec<u64>, enc: Encoding, paragraph_wrap: bool) -> Result<Bytes, RegexError> {
let prefix: Str = ere_prefix(enc, paragraph_wrap);
let body = buf;
let total: u64 = prefix.len() as u64 + body.len() as u64 + open_starts.len() as u64 * 3 + (if paragraph_wrap {
1
} else {
0
});
if total > REGEX_CACHE_MAX_BYTES {
return Err(RegexError::BudgetExceeded);
}
let mut out: Bytes = Bytes::with_capacity(total as usize);
rt::push_bytes(&mut out, prefix.as_bytes());
if open_starts.is_empty() {
rt::push_bytes(&mut out, body);
} else {
let mut counts: Vec<u32> = vec![0; body.len() + 1];
for i in 0..open_starts.len() as u64 {
counts[open_starts[i as usize] as usize] += 1;
}
let mut run: u64 = 0;
for i in 0..body.len() as u64 {
let c: u32 = counts[i as usize];
if c > 0 {
if i > run {
rt::push_bytes(&mut out, &body[run as usize..i as usize]);
}
for _k in 0..c as u64 {
rt::push_bytes(&mut out, "(?:".as_bytes());
}
run = i;
}
}
if run < body.len() as u64 {
rt::push_bytes(&mut out, &body[run as usize..body.len()]);
}
for _k in 0..counts[body.len()] as u64 {
rt::push_bytes(&mut out, "(?:".as_bytes());
}
}
if paragraph_wrap {
rt::push_byte(&mut out, b')');
}
Ok(out)
}

/// Iteratively translates an AWK POSIX ERE pattern into `pkg/regex` syntax, collapsing
/// redundant grouping parentheses (e.g. `(((a)))` -> `a`) so deep nesting stays under
/// `pkg/regex`'s `PAT_DEPTH = 32` limit. Returns `RegexError.TooDeep` if non-redundant
/// nesting still exceeds the limit.
pub fn translate_ere(pat: &[u8], enc: Encoding, posix_mode: bool, paragraph_wrap: bool) -> Result<Bytes, RegexError> {
let mut all_safe: bool = true;
for i in 0..pat.len() as u64 {
if !is_safe_ascii(pat[i as usize]) {
all_safe = false;
break;
}
}
if all_safe {
let prefix: Str = ere_prefix(enc, paragraph_wrap);
let mut out: Bytes = Bytes::with_capacity(prefix.len() + pat.len() + 1);
rt::push_bytes(&mut out, prefix.as_bytes());
rt::push_bytes(&mut out, pat);
if paragraph_wrap {
rt::push_byte(&mut out, b')');
}
return Ok(out);
}
let mut st: EreState = EreState { pos: 0, enc, posix_mode, max_depth: if paragraph_wrap {
ERE_PAT_DEPTH_LIMIT - 1
} else {
ERE_PAT_DEPTH_LIMIT
}, buf: Bytes::with_capacity(pat.len()), open_starts: Vec::new() };
let mut stack: Vec<GroupFrame> = vec![empty_frame(0)];
while st.pos < pat.len() as u64 {
let b: u8 = pat[st.pos as usize];
if b == b'(' {
if stack.len() as u64 >= MAX_PARSE_DEPTH {
return Err(RegexError::TooDeep);
}
st.pos += 1;
if st.pos >= pat.len() as u64 {
return Err(RegexError::Invalid(Str::lit("unmatched '(' in regular expression")));
}
stack.push(empty_frame(st.buf.len() as u64));
continue;
}
// POSIX ERE makes ')' special only when it closes a preceding '('; a lone ')' falls
// through below as an ordinary literal atom (escaped as '\x29' and still quantifiable).
if b == b')' && stack.len() > 1 {
st.pos += 1;
let child: GroupFrame = stack.pop().ok_or(NotFound {}).unwrap_or_else(|_| stack[0]);
let next_q: bool = if st.pos < pat.len() as u64 {
let nb: u8 = pat[st.pos as usize];
if nb == b'*' || nb == b'+' || nb == b'?' {
true
} else if nb == b'{' {
let iv: IntervalScan = parse_interval_at(pat, st.pos);
fail_interval_err(iv)?;
matches!(iv, IntervalScan::Ok { .. })
} else {
false
}
} else {
false
};
let need_wrap: bool = (!child.has_alt && child.atom_count == 0) || child.has_alt || (next_q && (child.atom_count != 1 || child.last_is_anchor || child.last_has_quant));
let mut ad: u32 = child.max_depth;
let mut aa: bool = !need_wrap && child.atom_count == 1 && child.last_is_anchor;
let mut aq: bool = !need_wrap && child.atom_count == 1 && child.last_has_quant;
let mut adol: bool = !need_wrap && child.atom_count >= 1 && child.last_was_dollar;
let mut added: u64 = if need_wrap {
1
} else {
child.atom_count
};
if need_wrap {
ad += 1;
if ad >= st.max_depth {
return Err(RegexError::TooDeep);
}
st.open_starts.push(child.start_pos);
rt::push_byte(&mut st.buf, b')');
}
if next_q {
let (qa, qq, qd) = consume_quantifiers(pat, &mut st, child.start_pos, aa, aq, ad)?;
aa = qa;
aq = qq;
ad = qd;
adol = false;
added = 1;
}
let top: u64 = stack.len() as u64 - 1;
if ad > stack[top as usize].max_depth {
stack[top as usize].max_depth = ad;
}
stack[top as usize].atom_count += added;
stack[top as usize].last_is_anchor = aa;
stack[top as usize].last_has_quant = aq;
stack[top as usize].last_was_dollar = adol;
continue;
}
if b == b'|' {
st.pos += 1;
rt::push_byte(&mut st.buf, b'|');
let top: u64 = stack.len() as u64 - 1;
stack[top as usize].has_alt = true;
stack[top as usize].atom_count = 0;
stack[top as usize].last_is_anchor = false;
stack[top as usize].last_has_quant = false;
stack[top as usize].last_was_dollar = false;
continue;
}
if b == b'*' || b == b'+' || b == b'?' {
return Err(RegexError::Invalid(Str::lit("quantifier without preceding atom")));
}
let atom_start: u64 = st.buf.len() as u64;
let top: u64 = stack.len() as u64 - 1;
let mut is_anc: bool = false;
let mut is_dol: bool = false;
if b == b'[' {
st.pos += 1;
translate_bracket(pat, &mut st)?;
} else if b == b'.' {
st.pos += 1;
rt::push_byte(&mut st.buf, b'.');
} else if b == b'^' {
if stack[top as usize].last_was_dollar {
return Err(RegexError::Invalid(Str::lit("invalid anchor sequence '$^'")));
}
st.pos += 1;
rt::push_byte(&mut st.buf, b'^');
is_anc = true;
} else if b == b'$' {
st.pos += 1;
rt::push_byte(&mut st.buf, b'$');
is_anc = true;
is_dol = true;
} else if b == b'{' {
let iv: IntervalScan = parse_interval_at(pat, st.pos);
fail_interval_err(iv)?;
if st.posix_mode && matches!(iv, IntervalScan::Ok { .. }) {
return Err(RegexError::Invalid(Str::lit("quantifier without preceding atom")));
}
st.pos += 1;
push_hex_byte(&mut st.buf, b'{');
} else {
let cp: u32 = read_unit_cp(pat, &mut st)?;
let max_cp: u32 = if matches!(st.enc, Encoding::Single) {
0xff
} else {
0x10ffff
};
if cp > max_cp {
rt::push_bytes(&mut st.buf, "[a--a]".as_bytes());
} else {
{ let item_17__ = st.enc; push_escaped_cp(&mut st.buf, cp, item_17__) };
}
}
let (qa, qq, qd) = consume_quantifiers(pat, &mut st, atom_start, is_anc, false, 0)?;
if qd > stack[top as usize].max_depth {
stack[top as usize].max_depth = qd;
}
stack[top as usize].atom_count += 1;
stack[top as usize].last_is_anchor = qa;
stack[top as usize].last_has_quant = qq;
stack[top as usize].last_was_dollar = is_dol && !qq;
}
if stack.len() != 1 {
return Err(RegexError::Invalid(Str::lit("unmatched '(' in regular expression")));
}
finalize_translated(&st.buf, &st.open_starts, enc, paragraph_wrap)
}

/// Strips balanced outer `(...)` wrapping the entire slice in one O(N) pass.
pub(crate) fn strip_outer_parens(pat: &[u8]) -> &[u8] {
let n: u64 = pat.len() as u64;
let mut lead: u64 = 0;
while lead < n && pat[lead as usize] == b'(' {
lead += 1;
}
let mut trail: u64 = 0;
while trail < n && pat[(n - 1 - trail) as usize] == b')' {
trail += 1;
}
let cand: u64 = if lead < trail {
lead
} else {
trail
};
if cand == 0 {
return pat;
}
let mut depth: i64 = 0;
let mut min_mid: u64 = cand;
let mut i: u64 = 0;
let mid_end: u64 = if n > cand {
n - cand
} else {
0
};
while i < n {
let c: u8 = pat[i as usize];
if c == b'\\' {
if i + 1 >= n {
return pat;
}
i += 2;
continue;
}
if c == b'[' {
i += 1;
if i < n && pat[i as usize] == b'^' {
i += 1;
}
let mut first: bool = true;
let mut closed: bool = false;
while i < n {
let bc: u8 = pat[i as usize];
if bc == b']' && !first {
i += 1;
closed = true;
break;
}
first = false;
if bc == b'\\' {
if i + 1 >= n {
return pat;
}
i += 2;
} else if bc == b'[' && i + 2 < n && (pat[(i + 1) as usize] == b':' || pat[(i + 1) as usize] == b'.' || pat[(i + 1) as usize] == b'=') {
i = match find_bracket_close(pat, i + 2, pat[(i + 1) as usize]) {
Some(cl) => cl + 2,
None => i + 1,
};
} else {
i += 1;
}
}
if !closed {
return pat;
}
continue;
}
if c == b'(' {
depth += 1;
} else if c == b')' {
depth -= 1;
if depth < 0 {
return pat;
}
}
i += 1;
if i >= cand && i <= mid_end && (depth as u64) < min_mid {
min_mid = depth as u64;
}
}
if depth != 0 || min_mid == 0 {
pat
} else {
&pat[min_mid as usize..(n - min_mid) as usize]
}
}

pub(crate) fn parse_lit_alts(pat: &[u8], enc: Encoding, max_arms: u64) -> Option<Vec<Bytes>> {
let inner = strip_outer_parens(pat);
if inner.is_empty() {
return None;
}
let mut arms: Vec<Bytes> = Vec::new();
let mut cur: Bytes = Bytes::new();
let mut i: u64 = 0;
while i < inner.len() as u64 {
let c: u8 = inner[i as usize];
if c == b'|' {
if cur.is_empty() || arms.len() as u64 + 1 >= max_arms {
return None;
}
arms.push(cur);
cur = Bytes::new();
i += 1;
continue;
}
if c == b'^' || c == b'$' || c == b'.' || c == b'*' || c == b'+' || c == b'?' || c == b'(' || c == b')' || c == b'[' || c == b']' || c == b'{' || c == b'}' {
return None;
}
if c == b'\\' {
let (cp, np) = match read_escaped_cp_at(inner, i + 1, enc) { Ok(v) => v, Err(RegexError::Invalid(..) | RegexError::TooDeep | RegexError::BudgetExceeded) => return None, };
i = np;
if cp < 128 {
rt::push_byte(&mut cur, cp as u8);
} else if matches!(enc, Encoding::Single) {
if cp > 0xff {
return None;
}
rt::push_byte(&mut cur, cp as u8);
} else if (cp >= 0xd800 && cp <= 0xdfff) || cp > 0x10ffff {
return None;
} else {
let _ = rt::bytes::bytes_::push_scalar(&mut cur, cp);
}
continue;
}
if matches!(enc, Encoding::Utf8) && c >= 0x80 {
let u: CharUnit = decode_unit(inner, i, enc);
if !u.valid {
return None;
}
rt::push_bytes(&mut cur, &inner[i as usize..(i + u.byte_len) as usize]);
i += u.byte_len;
continue;
}
rt::push_byte(&mut cur, c);
i += 1;
}
if cur.is_empty() {
return None;
}
arms.push(cur);
Some(arms)
}

pub(crate) fn single_lit(pat: &[u8], enc: Encoding) -> Option<Bytes> {
if let Some(arms) = parse_lit_alts(pat, enc, 2) && arms.len() == 1 {
return Some(clone_slice(&arms[0]));
}
None
}

pub(crate) fn map_refused(why: &str) -> RegexError {
if matches!(find_bytes(why.as_bytes(), b"too deep"), Some(_)) {
return RegexError::TooDeep;
}
if matches!(find_bytes(why.as_bytes(), b"budget"), Some(_)) || matches!(find_bytes(why.as_bytes(), b"at most"), Some(_)) || matches!(find_bytes(why.as_bytes(), b"too big"), Some(_)) || matches!(find_bytes(why.as_bytes(), b"too many"), Some(_)) || matches!(find_bytes(why.as_bytes(), b"states"), Some(_)) {
return RegexError::BudgetExceeded;
}
RegexError::Invalid(rt::owned(&why))
}

/// `PatternInfo.required_literals` is an exhaustive disjunction, so a single required
/// literal is sound only when `len() == 1`.
pub(crate) fn single_req_literal(parsed: &heme_regex::Parsed, min_len: u64) -> Option<Bytes> {
let info: heme_regex::PatternInfo = parsed.info();
if info.required_literals.len() == 1 {
let rl = &info.required_literals[0];
if !rl.fold && rl.text.len() as u64 >= min_len {
return Some(clone_slice(rl.text.as_bytes()));
}
}
None
}

pub(crate) fn parse_translated(translated: &Bytes, enc: Encoding) -> Result<heme_regex::Parsed, RegexError> {
let text: Str = match rt::bytes::bytes_::to_str_ascii(translated) { Ok(v) => v, Err(Malformed { .. }) => return Err(RegexError::Invalid(Str::lit("non-ASCII translated regex"))), };
Ok(match 'try_23: {
Ok(if matches!(enc, Encoding::Single) {
match heme_regex::parse_runtime_bytes(&text) { Ok(v) => v, Err(e) => break 'try_23 Err(e) }
} else {
match heme_regex::parse_runtime_lossy(&text) { Ok(v) => v, Err(e) => break 'try_23 Err(e) }
})
} { Ok(v) => v, Err(heme_regex::Refused { why, .. }) => return Err(map_refused(&why)), })
}

#[inline]
pub(crate) fn mk_lit_pair(ns: &[u8]) -> (u64, u64, u8, u8) {
if ns.len() >= 2 {
let (p0, p1) = rt::bytes::find_pair_offsets(ns);
(p0, p1, ns[p0 as usize], ns[p1 as usize])
} else if ns.len() == 1 {
(0, 0, ns[0], ns[0])
} else {
(0, 0, 0, 0)
}
}

#[inline]
pub(crate) fn mk_lit_engine(needle: Bytes) -> FastEngine {
let (p0, p1, b0, b1) = mk_lit_pair(&needle);
FastEngine::Literal { needle, p0, p1, b0, b1 }
}

#[inline]
pub(crate) fn mk_req_lit_engine(needle: Bytes) -> FastEngine {
let (p0, p1, b0, b1) = mk_lit_pair(&needle);
FastEngine::ReqLit { needle, p0, p1, b0, b1 }
}

#[inline]
pub(crate) fn bm_set_byte(bm: &mut [u64; 4], b: u8) {
let w: u64 = (b >> 6u8) as u64;
bm[w as usize] = bm[w as usize] | (1u64 << (b & 63) as u64);
}

pub(crate) fn try_single_byte_alts_set(arms: &[Bytes], enc: Encoding) -> Option<ByteSet> {
if arms.len() < 2 {
return None;
}
let limit: u8 = if matches!(enc, Encoding::Utf8) {
128
} else {
255
};
let is_utf8: bool = matches!(enc, Encoding::Utf8);
let mut bm: [u64; 4] = [0u64; 4];
for i in 0..arms.len() as u64 {
let s = &arms[i as usize];
if s.len() != 1 {
return None;
}
let b: u8 = s[0];
if is_utf8 && b >= limit {
return None;
}
bm_set_byte(&mut bm, b);
}
Some(rt::ByteSet::from_bitmap(bm))
}

pub(crate) fn parse_one_bracket_at(inner: &[u8], start: u64, enc: Encoding) -> Option<([u64; 4], u64)> {
if start + 2 >= inner.len() as u64 || inner[start as usize] != b'[' {
return None;
}
let mut pos: u64 = start + 1;
let negated: bool = inner[pos as usize] == b'^';
if negated {
if matches!(enc, Encoding::Utf8) {
return None;
}
pos += 1;
}
let limit: u32 = if matches!(enc, Encoding::Utf8) {
128
} else {
256
};
let mut bm: [u64; 4] = [0u64; 4];
let mut first: bool = true;
let mut has_prev: bool = false;
let mut prev_cp: u32 = 0;
let mut closed: bool = false;
while pos < inner.len() as u64 {
let b: u8 = inner[pos as usize];
if b == b']' && !first {
pos += 1;
closed = true;
break;
}
first = false;
if b == b'[' && pos + 2 < inner.len() as u64 {
let kind: u8 = inner[(pos + 1) as usize];
if (kind == b':' || kind == b'.' || kind == b'=') && matches!(find_bracket_close(inner, pos + 2, kind), Some(_)) {
return None;
}
}
if b == b'-' && has_prev && pos + 1 < inner.len() as u64 && inner[(pos + 1) as usize] != b']' {
pos += 1;
if pos + 2 < inner.len() as u64 && inner[pos as usize] == b'[' {
let kind: u8 = inner[(pos + 1) as usize];
if (kind == b':' || kind == b'.' || kind == b'=') && matches!(find_bracket_close(inner, pos + 2, kind), Some(_)) {
return None;
}
}
let end_cp: u32 = if inner[pos as usize] == b'\\' {
let (cp, np) = match read_escaped_cp_at(inner, pos + 1, enc) { Ok(v) => v, Err(RegexError::Invalid(..) | RegexError::TooDeep | RegexError::BudgetExceeded) => return None, };
pos = np;
cp
} else {
let u: CharUnit = decode_unit(inner, pos, enc);
if matches!(enc, Encoding::Utf8) && !u.valid {
return None;
}
pos += u.byte_len;
u.cp
};
if end_cp >= limit || prev_cp > end_cp {
return None;
}
let mut c: u32 = prev_cp;
while c <= end_cp {
bm_set_byte(&mut bm, c as u8);
c += 1;
}
has_prev = false;
continue;
}
let cp: u32 = if b == b'\\' {
let (cv, np) = match read_escaped_cp_at(inner, pos + 1, enc) { Ok(v) => v, Err(RegexError::Invalid(..) | RegexError::TooDeep | RegexError::BudgetExceeded) => return None, };
pos = np;
cv
} else {
let u: CharUnit = decode_unit(inner, pos, enc);
if matches!(enc, Encoding::Utf8) && !u.valid {
return None;
}
pos += u.byte_len;
u.cp
};
if cp >= limit {
return None;
}
bm_set_byte(&mut bm, cp as u8);
prev_cp = cp;
has_prev = true;
}
if !closed {
return None;
}
if negated {
for w in 0u64..4 {
bm[w as usize] = bm[w as usize] ^ 0xffff_ffff_ffff_ffff;
}
}
if (bm[0] | bm[1] | bm[2] | bm[3]) == 0 {
return None;
}
Some((bm, pos))
}

pub(crate) fn parse_byteset_ere(pat: &[u8], enc: Encoding, paragraph_wrap: bool) -> Option<(ByteSet, bool)> {
let inner = strip_outer_parens(pat);
let (mut bm, pos) = parse_one_bracket_at(inner, 0, enc)?;
let plus: bool = if pos == inner.len() as u64 {
false
} else if pos + 1 == inner.len() as u64 && inner[pos as usize] == b'+' {
true
} else {
return None;
};
if paragraph_wrap && plus {
return None;
}
if paragraph_wrap {
bm_set_byte(&mut bm, b'\n');
}
Some((rt::ByteSet::from_bitmap(bm), plus))
}

pub(crate) fn parse_byteset_seq_ere(pat: &[u8], enc: Encoding) -> Option<(ByteSet, ByteSet)> {
let inner = strip_outer_parens(pat);
let (hbm, p1) = if inner.len() >= 5 && inner[0] == b'[' {
parse_one_bracket_at(inner, 0, enc)?
} else if inner.len() >= 5 && is_safe_ascii(inner[0]) {
let mut bm: [u64; 4] = [0u64; 4];
bm_set_byte(&mut bm, inner[0]);
(bm, 1)
} else {
return None;
};
let (tbm, p2) = parse_one_bracket_at(inner, p1, enc)?;
if p2 + 1 != inner.len() as u64 || inner[p2 as usize] != b'*' {
return None;
}
Some((rt::ByteSet::from_bitmap(hbm), rt::ByteSet::from_bitmap(tbm)))
}

pub(crate) fn try_compile_ascii_matcher(t: &[u8]) -> Option<heme_regex::Matcher> {
if t.len() < 6 || !rt::bytes::eq(&t[..6], b"(?s-u)") {
return None;
}
let mut i: u64 = 6;
while i < t.len() as u64 {
let b: u8 = t[i as usize];
if b >= 0x80 || (b == b'[' && i + 1 < t.len() as u64 && t[(i + 1) as usize] == b':') {
return None;
}
if b == b'\\' {
if i + 1 >= t.len() as u64 {
return None;
}
let nb: u8 = t[(i + 1) as usize];
if nb == b'x' && i + 3 < t.len() as u64 && hex_val(t[(i + 2) as usize]) < 8 && hex_val(t[(i + 3) as usize]) < 16 {
i += 4;
continue;
}
if nb == b'n' {
i += 2;
continue;
}
return None;
}
i += 1;
}
let mut ab: Bytes = Bytes::with_capacity(t.len() - 2);
rt::push_bytes(&mut ab, "(?s)".as_bytes());
rt::push_bytes(&mut ab, &t[6..t.len()]);
match 'try_29: {
let am: heme_regex::Matcher = match heme_regex::Matcher::from_parsed(&(match heme_regex::parse_runtime_lossy(&(match rt::bytes::bytes_::to_str_ascii(&ab) { Ok(v) => v, Err(e) => break 'try_29 Err(rt::OneOf2::A(e)) })) { Ok(v) => v, Err(e) => break 'try_29 Err(rt::OneOf2::B(e)) }), heme_regex::CompileOptions { budget: heme_regex::BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: heme_regex::Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_29 Err(rt::OneOf2::B(e)) };
Ok(if am.uses_pike() {
None
} else {
Some(am)
})
} { Ok(v) => v, Err(rt::OneOf2::A(Malformed { .. }) | rt::OneOf2::B(heme_regex::Refused { .. })) => None, }
}

/// Compiles a standalone `AwkRegex`, selecting exact SIMD/Teddy fast paths when sound
/// and otherwise wiring `pkg/regex`'s `Matcher.from_parsed(..., budget: .Runtime, longest: true)`.
pub fn compile_ere(pat: &[u8], enc: Encoding, posix_mode: bool, paragraph_wrap: bool) -> Result<AwkRegex, RegexError> {
let translated: Bytes = translate_ere(pat, enc, posix_mode, paragraph_wrap)?;
let raw: Bytes = clone_slice(pat);
let base: u64 = raw.len() as u64 + translated.len() as u64 + 128;
if !paragraph_wrap {
if pat.is_empty() {
return Ok(make_awk_re(raw, enc, posix_mode, false, base, None, FastEngine::Empty));
}
if let Some(arms) = parse_lit_alts(pat, enc, TEDDY_MAX_ARMS) {
if arms.len() == 1 {
let n: Bytes = clone_slice(&arms[0]);
let ab: u64 = base + n.len() as u64;
return Ok(make_awk_re(raw, enc, posix_mode, false, ab, None, mk_lit_engine(n)));
}
if let Some(set) = try_single_byte_alts_set(&arms, enc) {
return Ok(make_awk_re(raw, enc, posix_mode, false, base + 64, None, FastEngine::ByteSet { set, plus: false }));
}
if let Some(teddy) = heme_regex::Teddy::from_bytes(&arms, false) {
let mut sum: u64 = 0;
for i in 0..arms.len() as u64 {
sum += arms[i as usize].len() as u64;
}
return Ok(make_awk_re(raw, enc, posix_mode, false, base + sum + 512, None, FastEngine::TeddyAlt(teddy)));
}
}
if let Some((set, plus)) = parse_byteset_ere(pat, enc, false) {
return Ok(make_awk_re(raw, enc, posix_mode, false, base + 64, None, FastEngine::ByteSet { set, plus }));
}
if let Some((head, tail)) = parse_byteset_seq_ere(pat, enc) {
return Ok(make_awk_re(raw, enc, posix_mode, false, base + 128, None, FastEngine::ByteSetSeq { head, tail }));
}
if pat[0] == b'^' && pat.len() > 1 {
if pat[pat.len() - 1] == b'$' && pat.len() > 2 {
if let Some(n) = single_lit(&pat[1..pat.len() - 1], enc) {
let ab: u64 = base + n.len() as u64;
return Ok(make_awk_re(raw, enc, posix_mode, false, ab, None, FastEngine::Exact(n)));
}
}
if let Some(n) = single_lit(&pat[1..pat.len()], enc) {
return Ok(make_awk_re(raw, enc, posix_mode, false, base + n.len() as u64, None, FastEngine::Prefix(n)));
}
let bp: u64 = rt::bytes::find_byte(pat, 1, pat.len() as u64, b'[');
if bp > 1 && bp + 2 < pat.len() as u64 && let Some(n) = single_lit(&pat[1..bp as usize], enc) && let Some((bm, ep)) = parse_one_bracket_at(pat, bp, enc) && ep == pat.len() as u64 {
return Ok(make_awk_re(raw, enc, posix_mode, false, base + n.len() as u64 + 64, None, FastEngine::PrefixSet { needle: n, set: rt::ByteSet::from_bitmap(bm) }));
}
}
if pat[pat.len() - 1] == b'$' && pat.len() > 1 {
if let Some(n) = single_lit(&pat[..pat.len() - 1], enc) {
let ab: u64 = base + n.len() as u64;
return Ok(make_awk_re(raw, enc, posix_mode, false, ab, None, FastEngine::Suffix(n)));
}
}
} else if let Some(arms) = parse_lit_alts(pat, enc, TEDDY_MAX_ARMS - 1) {
let mut with_nl: Vec<Bytes> = vec![clone_slice(b"\n")];
let mut sum: u64 = 1;
for i in 0..arms.len() as u64 {
let s = &arms[i as usize];
if !rt::bytes::eq(s, b"\n") {
sum += s.len() as u64;
with_nl.push(clone_slice(s));
}
}
if with_nl.len() == 1 {
return Ok(make_awk_re(raw, enc, posix_mode, true, base + 1, None, mk_lit_engine(clone_slice(b"\n"))));
}
if let Some(set) = try_single_byte_alts_set(&with_nl, enc) {
return Ok(make_awk_re(raw, enc, posix_mode, true, base + 64, None, FastEngine::ByteSet { set, plus: false }));
}
if let Some(teddy) = heme_regex::Teddy::from_bytes(&with_nl, false) {
return Ok(make_awk_re(raw, enc, posix_mode, true, base + sum + 512, None, FastEngine::TeddyAlt(teddy)));
}
} else if let Some((set, plus)) = parse_byteset_ere(pat, enc, true) {
return Ok(make_awk_re(raw, enc, posix_mode, true, base + 64, None, FastEngine::ByteSet { set, plus }));
}
let parsed: heme_regex::Parsed = parse_translated(&translated, enc)?;
let engine: FastEngine = match single_req_literal(&parsed, 2) {
Some(needle) => mk_req_lit_engine(needle),
None => FastEngine::General,
};
let matcher: heme_regex::Matcher = match heme_regex::Matcher::from_parsed(&parsed, heme_regex::CompileOptions { budget: heme_regex::BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: heme_regex::Dialect::Default }) { Ok(v) => v, Err(heme_regex::Refused { why, .. }) => return Err(map_refused(&why)), };
let ascii_m: Option<heme_regex::Matcher> = if matches!(enc, Encoding::Single) && matcher.uses_pike() {
try_compile_ascii_matcher(&translated)
} else {
None
};
let extra_est: u64 = match &ascii_m {
Some(am) => if am.has_flat_dfa() {
4096 + translated.len() as u64 * 16
} else {
1024
},
None => 0,
};
let est: u64 = extra_est + (if matcher.has_flat_dfa() {
4096 + translated.len() as u64 * 16
} else {
1024 + translated.len() as u64 * 8
});
let mut out_re: AwkRegex = make_awk_re(raw, enc, posix_mode, paragraph_wrap, base + est, Some(matcher), engine);
out_re.ascii_matcher = ascii_m;
Ok(out_re)
}

impl RegexCache {
pub fn new() -> RegexCache {
RegexCache { const_count: 0, entries: Vec::new(), total_bytes: 0, clock: 0, scratch: heme_regex::Scratch::new(), raw_spans: Vec::new() }
}
}

#[inline]
pub(crate) fn cache_key_hash(pat: &[u8], enc: Encoding, posix_mode: bool, paragraph_wrap: bool) -> u64 {
let flags: u64 = (if matches!(enc, Encoding::Utf8) {
1
} else {
0
}) | (if posix_mode {
2
} else {
0
}) | (if paragraph_wrap {
4
} else {
0
});
let h: u64 = rt::crypto::siphash13(CACHE_SIP_K0 ^ flags, CACHE_SIP_K1, pat);
if h == 0 {
1
} else {
h
}
}

impl RegexCache {
/// Inserts or fetches a cached compiled regex keyed by `(enc, posix_mode, paragraph_wrap, pat)`.
/// Entries below `const_count` and entries with `pins > 0` are never evicted.
pub fn get_or_compile(&mut self, pat: &[u8], enc: Encoding, posix_mode: bool, paragraph_wrap: bool) -> Result<RegexHandle, RegexError> {
self.clock += 1;
let stamp: u64 = self.clock;
let h: u64 = cache_key_hash(pat, enc, posix_mode, paragraph_wrap);
for i in 0..self.entries.len() as u64 {
if !self.entries[i as usize].active {
continue;
}
if let Some(ref re) = *self.entries[i as usize].re && (re.key_hash == 0 || re.key_hash == h) && re.enc == enc && re.posix_mode == posix_mode && re.paragraph_wrapped == paragraph_wrap && rt::bytes::eq(&re.raw_pat, pat) {
self.entries[i as usize].stamp = stamp;
return Ok(RegexHandle { id: i as u32, gen_: self.entries[i as usize].gen_ });
}
}
let re: AwkRegex = compile_ere(pat, enc, posix_mode, paragraph_wrap)?;
let approx: u64 = re.approx_bytes;
if approx > REGEX_CACHE_MAX_BYTES {
return Err(RegexError::BudgetExceeded);
}
let base: u64 = if self.const_count <= self.entries.len() as u64 {
self.const_count
} else {
self.entries.len() as u64
};
let mut dyn_active: u64 = 0;
let mut evict_count: u64 = 0;
let mut evict_bytes: u64 = 0;
for i in base..self.entries.len() as u64 {
if self.entries[i as usize].active {
dyn_active += 1;
if self.entries[i as usize].pins == 0 {
evict_count += 1;
if let Some(er) = &*self.entries[i as usize].re {
evict_bytes += er.approx_bytes;
}
}
}
}
let locked_bytes: u64 = if self.total_bytes > evict_bytes {
self.total_bytes - evict_bytes
} else {
0
};
if (dyn_active >= REGEX_CACHE_MAX_ENTRIES && evict_count == 0) || locked_bytes > REGEX_CACHE_MAX_BYTES - approx {
return Err(RegexError::BudgetExceeded);
}
while dyn_active >= REGEX_CACHE_MAX_ENTRIES || self.total_bytes > REGEX_CACHE_MAX_BYTES - approx {
let mut found: bool = false;
let mut victim: u64 = 0;
let mut best: u64 = 0;
for i in base..self.entries.len() as u64 {
if self.entries[i as usize].active && self.entries[i as usize].pins == 0 {
let st: u64 = self.entries[i as usize].stamp;
if !found || st < best {
found = true;
victim = i;
best = st;
}
}
}
if !found {
return Err(RegexError::BudgetExceeded);
}
let ob: u64 = match &*self.entries[victim as usize].re {
Some(er) => er.approx_bytes,
None => 0,
};
self.total_bytes = if self.total_bytes > ob {
self.total_bytes - ob
} else {
0
};
let g: u32 = self.entries[victim as usize].gen_;
self.entries[victim as usize].active = false;
self.entries[victim as usize].re = std::rc::Rc::new(None);
self.entries[victim as usize].gen_ = if g == 0xffff_ffff {
1
} else {
g + 1
};
dyn_active -= 1;
}
for i in base..self.entries.len() as u64 {
if !self.entries[i as usize].active {
let gen_: u32 = if self.entries[i as usize].gen_ == 0 {
1
} else {
self.entries[i as usize].gen_
};
self.entries[i as usize] = RegexCacheEntry { active: true, gen_, pins: 0, stamp, re: std::rc::Rc::new(Some(re)) };
self.total_bytes += approx;
return Ok(RegexHandle { id: i as u32, gen_ });
}
}
let id: u32 = self.entries.len() as u64 as u32;
self.total_bytes += approx;
self.entries.push(RegexCacheEntry { active: true, gen_: 1, pins: 0, stamp, re: std::rc::Rc::new(Some(re)) });
Ok(RegexHandle { id, gen_: 1 })
}
}

impl RegexCache {
/// Returns `true` iff `handle` still refers to the live generation in `cache`.
#[inline]
pub fn is_live(&self, handle: RegexHandle) -> bool {
let idx: u64 = handle.id as u64;
idx < self.entries.len() as u64 && self.entries[idx as usize].active && self.entries[idx as usize].gen_ == handle.gen_
}
}

impl RegexCache {
pub fn pin(&mut self, handle: RegexHandle) {
let idx: u64 = handle.id as u64;
if self.is_live(handle) && self.entries[idx as usize].pins < 0xffff_ffff {
self.entries[idx as usize].pins += 1;
}
}
}

impl RegexCache {
pub fn unpin(&mut self, handle: RegexHandle) {
let idx: u64 = handle.id as u64;
if self.is_live(handle) && self.entries[idx as usize].pins > 0 {
self.entries[idx as usize].pins -= 1;
}
}
}

pub(crate) fn matcher_find_from(opt_m: &Option<heme_regex::Matcher>, hay: &[u8], from: u64, anchor_zero: u64, scratch: &mut heme_regex::Scratch) -> Option<MatchSpan> {
let Some(m) = opt_m else {
return None;
};
let slice = if anchor_zero == 0 {
hay
} else {
&hay[anchor_zero as usize..hay.len()]
};
match m.find_bytes_at_scratch(slice, from - anchor_zero, scratch) {
Some(sp) => Some(MatchSpan { lo: sp.lo + anchor_zero, hi: sp.hi + anchor_zero }),
None => None,
}
}

pub(crate) fn awk_re_find(re: &AwkRegex, hay: &[u8], from: u64, az: u64, scratch: &mut heme_regex::Scratch) -> Option<MatchSpan> {
if from > hay.len() as u64 || az > from {
return None;
}
match &re.engine {
FastEngine::Empty => Some(MatchSpan { lo: from, hi: from }),
FastEngine::Literal { needle, p0, p1, b0, b1 } => {
let ns = needle;
match find_bytes_from_pair(hay, from, ns, *p0, *p1, *b0, *b1) {
Some(p) => Some(MatchSpan { lo: p, hi: p + ns.len() as u64 }),
None => None,
}
},
FastEngine::Prefix(needle) => {
let ns = needle;
if from == az && hay.len() as u64 - az >= ns.len() as u64 && rt::bytes::eq(&hay[az as usize..(az + ns.len() as u64) as usize], ns) {
Some(MatchSpan { lo: az, hi: az + ns.len() as u64 })
} else {
None
}
},
FastEngine::PrefixSet { needle, set } => {
let ns = needle;
if from == az && hay.len() as u64 - az > ns.len() as u64 && set.contains(hay[(az + ns.len() as u64) as usize]) && rt::bytes::eq(&hay[az as usize..(az + ns.len() as u64) as usize], ns) {
Some(MatchSpan { lo: az, hi: az + ns.len() as u64 + 1 })
} else {
None
}
},
FastEngine::Suffix(needle) => {
let ns = needle;
if hay.len() >= ns.len() && hay.len() as u64 - ns.len() as u64 >= from && rt::bytes::eq(&hay[hay.len() - ns.len()..hay.len()], ns) {
Some(MatchSpan { lo: hay.len() as u64 - ns.len() as u64, hi: hay.len() as u64 })
} else {
None
}
},
FastEngine::Exact(needle) => {
let ns = needle;
if from == az && hay.len() as u64 - az == ns.len() as u64 && rt::bytes::eq(&hay[az as usize..hay.len()], ns) {
Some(MatchSpan { lo: az, hi: hay.len() as u64 })
} else {
None
}
},
FastEngine::ByteSet { set, plus } => match set.find_first(hay, from) {
None => None,
Some(lo) => {
let hi: u64 = if *plus {
match set.find_first_not(hay, lo + 1) {
Some(e) => e,
None => hay.len() as u64,
}
} else {
lo + 1
};
Some(MatchSpan { lo, hi })
},
},
FastEngine::ByteSetSeq { head, tail } => match head.find_first(hay, from) {
None => None,
Some(lo) => {
let hi: u64 = match tail.find_first_not(hay, lo + 1) {
Some(e) => e,
None => hay.len() as u64,
};
Some(MatchSpan { lo, hi })
},
},
FastEngine::TeddyAlt(teddy) => match teddy.find_longest_at(hay, from) {
Some(mm) => Some(MatchSpan { lo: mm.lo, hi: mm.hi }),
None => None,
},
FastEngine::ReqLit { needle, p0, p1, b0, b1 } => {
if matches!(find_bytes_from_pair(hay, from, needle, *p0, *p1, *b0, *b1), None) {
return None;
}
if matches!(re.ascii_matcher, Some(_)) && rt::bytes::is_ascii(hay) {
return matcher_find_from(&re.ascii_matcher, hay, from, az, scratch);
}
matcher_find_from(&re.matcher, hay, from, az, scratch)
},
FastEngine::General => {
if matches!(re.ascii_matcher, Some(_)) && rt::bytes::is_ascii(hay) {
return matcher_find_from(&re.ascii_matcher, hay, from, az, scratch);
}
matcher_find_from(&re.matcher, hay, from, az, scratch)
},
}
}

impl RegexCache {
/// Validates `handle` once and returns its entry index for hoisted loops.
#[inline]
pub fn resolve_live_idx(&self, handle: RegexHandle) -> Option<u64> {
let idx: u64 = handle.id as u64;
if idx < self.entries.len() as u64 && self.entries[idx as usize].active && self.entries[idx as usize].gen_ == handle.gen_ {
Some(idx)
} else {
None
}
}
}

impl RegexCache {
/// Returns `(set, plus)` when entry `idx` uses `FastEngine.ByteSet`.
#[inline]
pub fn byteset_at_idx(&self, idx: u64) -> Option<(ByteSet, bool)> {
match &*self.entries[idx as usize].re {
Some(re) => match &re.engine {
FastEngine::ByteSet { set, plus } => Some((*set, *plus)),
_ => None,
},
None => None,
}
}
}

impl RegexCache {
#[inline]
pub fn byteset_seq_at_idx(&self, idx: u64) -> Option<(ByteSet, ByteSet)> {
if let Some(re) = &*self.entries[idx as usize].re && let FastEngine::ByteSetSeq { head, tail } = &re.engine {
Some((*head, *tail))
} else {
None
}
}
}

impl RegexCache {
/// Runs `awk_re_find` on a previously validated live entry index `idx`.
#[inline]
pub fn find_from_idx(&mut self, idx: u64, hay: &[u8], from: u64, anchor_zero: u64) -> Option<MatchSpan> {
match &*self.entries[idx as usize].re {
Some(re) => awk_re_find(re, hay, from, anchor_zero, &mut self.scratch),
None => None,
}
}
}

impl RegexCache {
/// Populates `cache.raw_spans` in one `find_all_bytes_into_scratch` call when entry `idx` holds a
/// non-PikeVM `regex.Matcher`. Returns `false` if the caller must fall back to `find_from_idx`.
pub fn fill_all_spans_idx(&mut self, idx: u64, hay: &[u8]) -> bool {
let Some(re) = &*self.entries[idx as usize].re else {
return false;
};
let use_ascii: bool = matches!(re.ascii_matcher, Some(_)) && rt::bytes::is_ascii(hay);
if !use_ascii {
let Some(bm) = &re.matcher else {
return false;
};
if bm.uses_pike() {
return false;
}
}
self.raw_spans.clear();
if let FastEngine::ReqLit { needle, p0, p1, b0, b1 } = &re.engine {
if matches!(find_bytes_from_pair(hay, 0, needle, *p0, *p1, *b0, *b1), None) {
return true;
}
}
if use_ascii {
if let Some(am) = &re.ascii_matcher {
am.find_all_bytes_into_scratch(hay, &mut self.scratch, &mut self.raw_spans);
}
} else if let Some(bm) = &re.matcher {
bm.find_all_bytes_into_scratch(hay, &mut self.scratch, &mut self.raw_spans);
}
true
}
}

impl RegexCache {
#[inline]
pub fn raw_span_len(&self) -> u64 {
self.raw_spans.len() as u64
}
}

impl RegexCache {
#[inline]
pub fn raw_span_at(&self, i: u64) -> MatchSpan {
let sp: heme_regex::Span = self.raw_spans[i as usize];
MatchSpan { lo: sp.lo, hi: sp.hi }
}
}

impl RegexCache {
/// Leftmost-longest search starting at `from` with anchor origin `anchor_zero`.
/// Returns `.None` if `handle` is stale or evicted, or if `from > hay.len` / `anchor_zero > from`.
pub fn find_from(&mut self, handle: RegexHandle, hay: &[u8], from: u64, anchor_zero: u64) -> Option<MatchSpan> {
if !self.is_live(handle) {
return None;
}
match &*self.entries[handle.id as u64 as usize].re {
Some(re) => awk_re_find(re, hay, from, anchor_zero, &mut self.scratch),
None => None,
}
}
}

#[inline]
pub(crate) fn sub_check_cap(cur_len: u64, add: u64, max_bytes: u64) -> Result<(), RuntimeError> {
if cur_len > max_bytes || add > max_bytes - cur_len {
return Err(RuntimeError { msg: Str::lit("string length limit exceeded"), safe: false });
};
Ok(())
}

#[inline]
pub(crate) fn sub_push_bytes(out: &mut Bytes, xs: &[u8], max_bytes: u64) -> Result<(), RuntimeError> {
if xs.is_empty() {
return Ok(());
}
sub_check_cap(out.len() as u64, xs.len() as u64, max_bytes)?;
rt::push_bytes(out, xs);
Ok(())
}

#[inline]
pub(crate) fn sub_push_byte(out: &mut Bytes, b: u8, max_bytes: u64) -> Result<(), RuntimeError> {
sub_check_cap(out.len() as u64, 1, max_bytes)?;
rt::push_byte(out, b);
Ok(())
}

#[inline]
pub(crate) fn sub_push_str(out: &mut Bytes, s: &str, max_bytes: u64) -> Result<(), RuntimeError> {
if s.is_empty() {
return Ok(());
}
sub_check_cap(out.len() as u64, s.len() as u64, max_bytes)?;
rt::push_bytes(out, s.as_bytes());
Ok(())
}

#[inline]
pub(crate) fn sub_reserve_capped(out: &mut Bytes, src_len: u64, repl_len: u64, max_bytes: u64) {
let want: u64 = if src_len >= max_bytes {
max_bytes
} else if repl_len >= max_bytes - src_len {
max_bytes
} else {
src_len + repl_len
};
if want > 0 {
bytes_reserve(out, want);
}
}

pub(crate) fn awk_re_is_match(re: &AwkRegex, hay: &[u8], scratch: &mut heme_regex::Scratch) -> bool {
match &re.engine {
FastEngine::Empty => true,
FastEngine::Literal { needle, p0, p1, b0, b1 } => matches!(find_bytes_from_pair(hay, 0, needle, *p0, *p1, *b0, *b1), Some(_)),
FastEngine::Prefix(needle) => {
let ns = needle;
hay.len() >= ns.len() && rt::bytes::eq(&hay[..ns.len()], ns)
},
FastEngine::PrefixSet { needle, set } => {
let ns = needle;
hay.len() > ns.len() && set.contains(hay[ns.len()]) && rt::bytes::eq(&hay[..ns.len()], ns)
},
FastEngine::Suffix(needle) => {
let ns = needle;
hay.len() >= ns.len() && rt::bytes::eq(&hay[hay.len() - ns.len()..hay.len()], ns)
},
FastEngine::Exact(needle) => rt::bytes::eq(hay, needle),
FastEngine::ByteSet { set, .. } => matches!(set.find_first(hay, 0), Some(_)),
FastEngine::ByteSetSeq { head, .. } => matches!(head.find_first(hay, 0), Some(_)),
FastEngine::TeddyAlt(teddy) => teddy.is_match(hay),
FastEngine::ReqLit { needle, p0, p1, b0, b1 } => {
if matches!(find_bytes_from_pair(hay, 0, needle, *p0, *p1, *b0, *b1), None) {
return false;
}
if let Some(am) = &re.ascii_matcher && rt::bytes::is_ascii(hay) {
return am.is_match_bytes_at_scratch(hay, 0, scratch);
}
matches!(&re.matcher, Some(m) if m.is_match_bytes_at_scratch(hay, 0, scratch))
},
FastEngine::General => {
if let Some(am) = &re.ascii_matcher && rt::bytes::is_ascii(hay) {
return am.is_match_bytes_at_scratch(hay, 0, scratch);
}
matches!(&re.matcher, Some(m) if m.is_match_bytes_at_scratch(hay, 0, scratch))
},
}
}

impl RegexCache {
/// Boolean match check starting at offset 0 (avoids leftmost-longest end-boundary work).
pub fn is_match(&mut self, handle: RegexHandle, hay: &[u8]) -> bool {
if !self.is_live(handle) {
return false;
}
matches!(&*self.entries[handle.id as u64 as usize].re, Some(re) if awk_re_is_match(re, hay, &mut self.scratch))
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PfLitPair {
pub p0: u64,
pub p1: u64,
pub b0: u8,
pub b1: u8,
}

pub(crate) fn pf_make_pair(s: &[u8]) -> PfLitPair {
if s.is_empty() {
PfLitPair { p0: 0, p1: 0, b0: 0, b1: 0 }
} else if s.len() == 1 {
PfLitPair { p0: 0, p1: 0, b0: s[0], b1: s[0] }
} else {
let (p0, p1) = rt::bytes::find_pair_offsets(s);
PfLitPair { p0, p1, b0: s[p0 as usize], b1: s[p1 as usize] }
}
}

#[derive(Debug)]
pub enum PrefilterPlan {
Any,
Never,
ReqLit { needle: Bytes, pair: PfLitPair },
All { needles: Vec<Bytes>, first_pair: PfLitPair },
Teddy(heme_regex::Teddy),
AnyOf { needles: Vec<Bytes>, pairs: Vec<PfLitPair> },
}

pub fn build_prefilter_plan(pf: &Prefilter) -> PrefilterPlan {
match pf {
Prefilter::Any => PrefilterPlan::Any,
Prefilter::Never => PrefilterPlan::Never,
Prefilter::ReqLit { needle, .. } => {
let ns: Bytes = clone_slice(needle);
let pair: PfLitPair = pf_make_pair(&ns);
PrefilterPlan::ReqLit { needle: ns, pair }
},
Prefilter::All(needles) => {
if needles.is_empty() {
return PrefilterPlan::Any;
}
let mut out: Vec<Bytes> = Vec::new();
for i in 0..needles.len() as u64 {
out.push(clone_slice(&needles[i as usize]));
}
let fp: PfLitPair = pf_make_pair(&out[0]);
if out.len() == 1 {
let n0: Bytes = clone_slice(&out[0]);
PrefilterPlan::ReqLit { needle: n0, pair: fp }
} else {
PrefilterPlan::All { needles: out, first_pair: fp }
}
},
Prefilter::AnyOf { needles, .. } => {
if needles.is_empty() || needles.len() as u64 > PREFILTER_MAX_ANYOF {
return PrefilterPlan::Any;
}
if needles.len() == 1 {
let n0: Bytes = clone_slice(&needles[0]);
let pair: PfLitPair = pf_make_pair(&n0);
return PrefilterPlan::ReqLit { needle: n0, pair };
}
if let Some(teddy) = heme_regex::Teddy::from_bytes(needles, false) {
return PrefilterPlan::Teddy(teddy);
}
let mut out: Vec<Bytes> = Vec::new();
let mut pairs: Vec<PfLitPair> = Vec::new();
for i in 0..needles.len() as u64 {
let ns: Bytes = clone_slice(&needles[i as usize]);
pairs.push(pf_make_pair(&ns));
out.push(ns);
}
PrefilterPlan::AnyOf { needles: out, pairs }
},
}
}

impl PrefilterPlan {
#[inline]
pub fn hit_proves_match(&self) -> bool {
match self {
PrefilterPlan::ReqLit { .. } | PrefilterPlan::Teddy(..) | PrefilterPlan::AnyOf { .. } => true,
_ => false,
}
}
}

impl PrefilterPlan {
pub fn first_hit(&self, buf: &[u8], from: u64) -> Option<u64> {
match self {
PrefilterPlan::Any => Some(from),
PrefilterPlan::Never => None,
PrefilterPlan::ReqLit { needle, pair } => find_bytes_from_pair(buf, from, needle, pair.p0, pair.p1, pair.b0, pair.b1),
PrefilterPlan::All { needles, first_pair } => find_bytes_from_pair(buf, from, &needles[0], first_pair.p0, first_pair.p1, first_pair.b0, first_pair.b1),
PrefilterPlan::Teddy(teddy) => match teddy.find_at(buf, from) {
Some(mm) => Some(mm.lo),
None => None,
},
PrefilterPlan::AnyOf { needles, pairs } => {
let mut best: Option<u64> = None;
for i in 0..needles.len() as u64 {
let ns = &needles[i as usize];
let pr: PfLitPair = pairs[i as usize];
let hay = match best {
Some(cur) => {
let lim: u64 = if (cur + ns.len() as u64) < buf.len() as u64 {
cur + ns.len() as u64
} else {
buf.len() as u64
};
&buf[..lim as usize]
},
None => buf,
};
if let Some(pos) = find_bytes_from_pair(hay, from, ns, pr.p0, pr.p1, pr.b0, pr.b1) {
best = match best {
None => Some(pos),
Some(cur) => if pos < cur {
Some(pos)
} else {
Some(cur)
},
};
}
}
best
},
}
}
}

impl PrefilterPlan {
pub fn matches_rec_rest(&self, rec: &[u8]) -> bool {
if let PrefilterPlan::All { needles, .. } = self {
for i in 1..needles.len() as u64 {
if matches!(find_bytes(rec, &needles[i as usize]), None) {
return false;
}
}
return true;
}
self.matches_rec(rec)
}
}

impl PrefilterPlan {
pub fn matches_rec(&self, rec: &[u8]) -> bool {
match self {
PrefilterPlan::Any => true,
PrefilterPlan::Never => false,
PrefilterPlan::ReqLit { needle, pair } => matches!(find_bytes_from_pair(rec, 0, needle, pair.p0, pair.p1, pair.b0, pair.b1), Some(_)),
PrefilterPlan::All { needles, first_pair } => {
if matches!(find_bytes_from_pair(rec, 0, &needles[0], first_pair.p0, first_pair.p1, first_pair.b0, first_pair.b1), None) {
return false;
}
for i in 1..needles.len() as u64 {
if matches!(find_bytes(rec, &needles[i as usize]), None) {
return false;
}
}
true
},
PrefilterPlan::Teddy(teddy) => teddy.is_match(rec),
PrefilterPlan::AnyOf { needles, pairs } => {
for i in 0..needles.len() as u64 {
let pr: PfLitPair = pairs[i as usize];
if matches!(find_bytes_from_pair(rec, 0, &needles[i as usize], pr.p0, pr.p1, pr.b0, pr.b1), Some(_)) {
return true;
}
}
false
},
}
}
}

/// Appends replacement bytes matching `gawk` 5.2.1 in both default and `--posix` modes.
pub(crate) fn append_sub_repl(out: &mut Bytes, repl: &[u8], matched: &[u8], posix_mode: bool, max_bytes: u64) -> Result<(), RuntimeError> {
let mut i: u64 = 0;
while i < repl.len() as u64 {
let b: u8 = repl[i as usize];
if b == b'&' {
sub_push_bytes(out, matched, max_bytes)?;
i += 1;
} else if b == b'\\' {
if i + 1 < repl.len() as u64 && repl[(i + 1) as usize] == b'&' {
sub_push_byte(out, b'&', max_bytes)?;
i += 2;
} else if i + 1 < repl.len() as u64 && repl[(i + 1) as usize] == b'\\' {
if posix_mode {
sub_push_byte(out, b'\\', max_bytes)?;
i += 2;
} else if i + 3 < repl.len() as u64 && repl[(i + 2) as usize] == b'\\' && repl[(i + 3) as usize] == b'&' {
sub_push_str(out, "\\&", max_bytes)?;
i += 4;
} else if i + 3 < repl.len() as u64 && repl[(i + 2) as usize] == b'\\' && repl[(i + 3) as usize] == b'\\' {
sub_push_str(out, "\\\\", max_bytes)?;
i += 4;
} else if i + 2 < repl.len() as u64 && repl[(i + 2) as usize] == b'&' {
sub_push_byte(out, b'\\', max_bytes)?;
i += 2;
} else {
sub_push_str(out, "\\\\", max_bytes)?;
i += 2;
}
} else {
sub_push_byte(out, b'\\', max_bytes)?;
i += 1;
}
} else {
sub_push_byte(out, b, max_bytes)?;
i += 1;
}
}
Ok(())
}

/// Performs POSIX `sub` or `gsub` replacement into `out`, returning the substitution count.
/// Leaves `out` untouched on miss (`count == 0`) or stale handle; clears `out` before writing
/// the full substituted result on `count >= 1`. Enforces `max_bytes` before reserving or
/// appending so expansions cannot exceed `MAX_STR_BYTES` or overflow `u64`. Suppresses an empty
/// match right after a non-empty match so `gsub(//, "x")` and `gsub(/a*/, "X")` match `gawk`.
#[cold]
pub(crate) fn ere_subst_regex_slow(cache: &mut RegexCache, re: &AwkRegex, mode: SubMode, repl: &[u8], src: &[u8], out: &mut Bytes, max_bytes: u64, plain_in: bool, plain_checked_in: bool) -> Result<u64, RuntimeError> {
let mut plain_checked: bool = plain_checked_in;
let mut plain: bool = plain_in;
let mut count: u64 = 0;
let mut emitted: u64 = 0;
let mut search_at: u64 = 0;
let mut has_prev_ne: bool = false;
let mut prev_ne_end: u64 = 0;
loop {
if search_at > src.len() as u64 {
break;
}
let Some(sp) = awk_re_find(re, src, search_at, 0, &mut cache.scratch) else {
break;
};
if sp.lo == sp.hi && has_prev_ne && sp.lo == prev_ne_end {
if sp.lo >= src.len() as u64 {
break;
}
search_at = sp.lo + decode_unit(src, sp.lo, re.enc).byte_len;
continue;
}
if count == 0 {
if !plain_checked {
plain = replacement_is_plain(repl);
plain_checked = true;
}
out.clear();
sub_reserve_capped(out, src.len() as u64, 0, max_bytes);
}
if sp.lo > emitted {
sub_push_bytes(out, &src[emitted as usize..sp.lo as usize], max_bytes)?;
}
if plain {
if !repl.is_empty() {
sub_push_bytes(out, repl, max_bytes)?;
}
} else {
append_sub_repl(out, repl, &src[sp.lo as usize..sp.hi as usize], re.posix_mode, max_bytes)?;
}
count += 1;
emitted = sp.hi;
if matches!(mode, SubMode::Sub) {
break;
}
if sp.hi > sp.lo {
has_prev_ne = true;
prev_ne_end = sp.hi;
search_at = sp.hi;
} else {
if sp.lo >= src.len() as u64 {
break;
}
let step: u64 = decode_unit(src, sp.lo, re.enc).byte_len;
sub_push_bytes(out, &src[sp.lo as usize..(sp.lo + step) as usize], max_bytes)?;
emitted = sp.lo + step;
search_at = sp.lo + step;
}
}
if count > 0 && emitted < src.len() as u64 {
sub_push_bytes(out, &src[emitted as usize..src.len()], max_bytes)?;
}
Ok(count)
}

impl RegexCache {
/// Returns `true` iff `handle` is a live non-empty literal regex containing no `'\n'` byte.
pub fn is_nl_free_literal(&self, handle: RegexHandle) -> bool {
if !self.is_live(handle) {
return false;
}
let Some(re) = &*self.entries[handle.id as u64 as usize].re else {
return false;
};
if let FastEngine::Literal { needle, .. } = &re.engine {
let ns = needle;
return !ns.is_empty() && rt::bytes::find_byte(ns, 0, ns.len() as u64, b'\n') >= ns.len() as u64;
}
false
}
}

/// Returns the compiled literal needle length for a live `FastEngine.Literal` handle.
#[inline]
pub(crate) fn ere_literal_len(cache: &RegexCache, handle: RegexHandle) -> Option<u64> {
if !cache.is_live(handle) {
return None;
}
let Some(re) = &*cache.entries[handle.id as u64 as usize].re else {
return None;
};
match &re.engine {
FastEngine::Literal { needle, .. } => Some(needle.len() as u64),
_ => None,
}
}

#[cold]
pub(crate) fn ere_copy_range(dst: &mut [u8], wp: u64, src: &[u8], from: u64, len: u64) {
let mut i: u64 = 0;
while len.wrapping_sub(i) >= 128 {
U8x32::load(src, from.wrapping_add(i) as usize).store(dst, wp.wrapping_add(i) as usize);
U8x32::load(src, from.wrapping_add(i).wrapping_add(32) as usize).store(dst, wp.wrapping_add(i).wrapping_add(32) as usize);
U8x32::load(src, from.wrapping_add(i).wrapping_add(64) as usize).store(dst, wp.wrapping_add(i).wrapping_add(64) as usize);
U8x32::load(src, from.wrapping_add(i).wrapping_add(96) as usize).store(dst, wp.wrapping_add(i).wrapping_add(96) as usize);
i = i.wrapping_add(128);
}
while len.wrapping_sub(i) >= 64 {
U8x32::load(src, from.wrapping_add(i) as usize).store(dst, wp.wrapping_add(i) as usize);
U8x32::load(src, from.wrapping_add(i).wrapping_add(32) as usize).store(dst, wp.wrapping_add(i).wrapping_add(32) as usize);
i = i.wrapping_add(64);
}
while len.wrapping_sub(i) >= 16 {
U8x16::load(src, from.wrapping_add(i) as usize).store(dst, wp.wrapping_add(i) as usize);
i = i.wrapping_add(16);
}
while i < len {
dst[wp.wrapping_add(i) as usize] = src[from.wrapping_add(i) as usize];
i = i.wrapping_add(1);
}
}

#[inline(always)]
pub(crate) fn ere_patch_eq_repl(dst: &mut [u8], at: u64, repl: &[u8], m: u64) {
if m == 1 {
dst[at as usize] = repl[0];
} else if m == 2 {
store_u16_le(dst, at, load_u16_le(repl, 0));
} else if m == 3 {
store_u16_le(dst, at, load_u16_le(repl, 0));
dst[at.wrapping_add(2) as usize] = repl[2];
} else if m <= 8 {
let t: u64 = m.wrapping_sub(4);
store_u32_le(dst, at, load_u32_le(repl, 0));
store_u32_le(dst, at.wrapping_add(t), load_u32_le(repl, t));
} else if m <= 16 {
let t: u64 = m.wrapping_sub(8);
store_u64_le(dst, at, load_u64_le(repl, 0));
store_u64_le(dst, at.wrapping_add(t), load_u64_le(repl, t));
} else {
ere_copy_range(dst, at, repl, 0, m);
}
}

/// Upper bound on eager worst-case preallocation for an expanding chunk `gsub`.
#[inline]
pub(crate) fn ere_gsub_prealloc_cap(n: u64) -> u64 {
if n >= (ERE_GSUB_PREALLOC_CAP - 65_536) / 4 {
ERE_GSUB_PREALLOC_CAP
} else {
n * 4 + 65_536
}
}

/// Returns exact worst-case output length `n + ((n - first) / m) * (rlen - m)` for an expanding
/// non-overlapping substitution when it fits within `cap` (leaving 64 bytes of SIMD wild-copy
/// slack below `std.u64.MAX`), or `.None` on overflow or when it exceeds `cap`.
pub(crate) fn ere_gsub_checked_max_out(n: u64, first: u64, m: u64, rlen: u64, cap: u64) -> Option<u64> {
if m == 0 || first >= n || rlen <= m {
return None;
}
let limit: u64 = if cap > u64::MAX - 64 {
u64::MAX - 64
} else {
cap
};
if n > limit {
return None;
}
let matches: u64 = (n - first) / m;
let grow: u64 = rlen - m;
if matches > (limit - n) / grow {
return None;
}
Some(n + matches * grow)
}

/// Clears `out` and reserves `n + min(grow * 4, 262_144)` bytes without wrapping `u64`.
#[inline]
pub(crate) fn ere_gsub_stream_reserve(out: &mut Bytes, n: u64, grow: u64) {
out.clear();
let extra: u64 = if grow >= 65_536 {
262_144
} else {
grow * 4
};
let want: u64 = if extra <= u64::MAX - n {
n + extra
} else {
n
};
if want > 0 {
bytes_reserve(out, want);
}
}

#[cold]
pub(crate) fn ere_gsub_byteset_stream(set: ByteSet, plus: bool, first: u64, repl: &[u8], src: &[u8], out: &mut Bytes) -> u64 {
let n: u64 = src.len() as u64;
ere_gsub_stream_reserve(out, n, repl.len() as u64 - 1);
let mut cur: u64 = 0;
let mut hit: u64 = first;
loop {
if hit > cur {
rt::push_bytes(out, &src[cur as usize..hit as usize]);
}
rt::push_bytes(out, repl);
let mut e: u64 = hit + 1;
if plus {
while e < n && set.contains(src[e as usize]) {
e += 1;
}
}
cur = e;
if cur >= n {
break;
}
let Some(nxt) = set.find_first(src, cur) else {
break;
};
hit = nxt;
}
if cur < n {
rt::push_bytes(out, &src[cur as usize..n as usize]);
}
out.len() as u64
}

#[cold]
pub(crate) fn ere_gsub_lit_stream(src: &[u8], first: u64, ns: &[u8], p0: u64, p1: u64, b0: u8, b1: u8, repl: &[u8], out: &mut Bytes) -> u64 {
let n: u64 = src.len() as u64;
let m: u64 = ns.len() as u64;
ere_gsub_stream_reserve(out, n, repl.len() as u64 - m);
if first > 0 {
rt::push_bytes(out, &src[..first as usize]);
}
rt::push_bytes(out, repl);
let mut cur: u64 = first + m;
while n - cur >= m {
let Some(hit) = find_bytes_from_pair(src, cur, ns, p0, p1, b0, b1) else {
break;
};
if hit > cur {
rt::push_bytes(out, &src[cur as usize..hit as usize]);
}
rt::push_bytes(out, repl);
cur = hit + m;
}
if cur < n {
rt::push_bytes(out, &src[cur as usize..n as usize]);
}
out.len() as u64
}

pub(crate) fn ere_gsub_byteset_chunk(set: ByteSet, plus: bool, repl: &[u8], src: &[u8], out: &mut Bytes) -> Option<u64> {
let Some(first) = set.find_first(src, 0) else {
return None;
};
let n: u64 = src.len() as u64;
let rlen: u64 = repl.len() as u64;
let mut max_out: u64 = n;
if rlen > 1 {
let Some(mo) = ere_gsub_checked_max_out(n, first, 1, rlen, ere_gsub_prealloc_cap(n)) else {
return Some(ere_gsub_byteset_stream(set, plus, first, repl, src, out));
};
max_out = mo;
}
if (out.len() as u64) < max_out.wrapping_add(64) {
out.resize(max_out.wrapping_add(64) as usize, 0);
}
let dst = &mut out[..];
let bm: [u64; 4] = set.bitmap();
let mut lo: u64 = 256;
let mut hi: u64 = 0;
let mut cnt: u64 = 0;
for w in 0u64..4 {
let v: u64 = bm[w as usize];
if v != 0 {
if lo == 256 {
lo = (w << 6).wrapping_add(v.trailing_zeros() as u64);
}
hi = (w << 6).wrapping_add(63).wrapping_sub(v.leading_zeros() as u64);
cnt = cnt.wrapping_add(v.count_ones() as u64);
}
}
let is_rng: bool = cnt > 0 && hi.wrapping_sub(lo).wrapping_add(1) == cnt;
let rlo: u8 = lo as u8;
let span: u8 = hi.wrapping_sub(lo) as u8;
let vlo: U8x32 = U8x32::splat(rlo);
let mut cur: u64 = 0;
let mut wp: u64 = 0;
let mut hit: u64 = first;
loop {
let gap: u64 = hit.wrapping_sub(cur);
if gap > 0 {
if gap <= 32 && n.wrapping_sub(cur) >= 32 {
U8x32::load(src, cur as usize).store(dst, wp as usize);
} else {
ere_copy_range(dst, wp, src, cur, gap);
}
wp = wp.wrapping_add(gap);
}
if rlen > 0 {
ere_patch_eq_repl(dst, wp, repl, rlen);
wp = wp.wrapping_add(rlen);
}
let mut e: u64 = hit.wrapping_add(1);
if is_rng {
if plus {
while e < n && src[e as usize].wrapping_sub(rlo) <= span {
e = e.wrapping_add(1);
}
}
cur = e;
let mut s: u64 = cur;
while s.wrapping_add(32) <= n {
let mm: u32 = (U8x32::load(src, s as usize) - vlo).le(U8x32::splat(span)).bitmask();
if mm != 0 {
s = s.wrapping_add((mm as u64).trailing_zeros() as u64);
break;
}
s = s.wrapping_add(32);
}
while s < n && src[s as usize].wrapping_sub(rlo) > span {
s = s.wrapping_add(1);
}
if s >= n {
break;
}
hit = s;
} else {
if plus {
while e < n && set.contains(src[e as usize]) {
e = e.wrapping_add(1);
}
}
cur = e;
let Some(nxt) = set.find_first(src, cur) else {
break;
};
hit = nxt;
}
}
if cur < n {
ere_copy_range(dst, wp, src, cur, n.wrapping_sub(cur));
wp = wp.wrapping_add(n.wrapping_sub(cur));
}
Some(wp)
}

/// Whole-chunk global substitution for a live `'\n'`-free literal or `ByteSet` regex and plain
/// (`'&'`/`'\\'`-free) replacement. Returns `.None` when no match occurs in `src[0..n]` (leaving
/// `out` untouched for zero-copy passthrough), or `.Some(written_len)` written to `out[0..written_len]`.
/// Caller ensures `src.len <= 1_048_576`, `repl.len <= 4_096` (and `repl.len <= 16`, `src.len <= 131_072` for `ByteSet`),
/// and bounds worst-case expanded output (e.g. via `vm_chunk_max_bytes`) when enforcing `MAX_STR_BYTES`.
/// Expanding replacements whose worst-case output overflows `u64` or exceeds
/// `min(ERE_GSUB_PREALLOC_CAP, n * 4 + 65_536)` stream via `push_bytes` instead of eager resize.
pub fn ere_gsub_chunk_into(cache: &RegexCache, handle: RegexHandle, repl: &[u8], src: &[u8], out: &mut Bytes) -> Option<u64> {
if !cache.is_live(handle) || src.is_empty() {
return None;
}
let Some(re) = &*cache.entries[handle.id as u64 as usize].re else {
return None;
};
let n: u64 = src.len() as u64;
let rlen: u64 = repl.len() as u64;
if let FastEngine::ByteSet { set, plus } = &re.engine {
return ere_gsub_byteset_chunk(*set, *plus, repl, src, out);
}
let FastEngine::Literal { needle, p0, p1, b0, b1 } = &re.engine else {
return None;
};
let ns = needle;
let m: u64 = ns.len() as u64;
if m == 0 || (m == 1 && rlen == 1 && *b0 == repl[0]) {
return None;
}
let Some(first) = find_bytes_from_pair(src, 0, ns, *p0, *p1, *b0, *b1) else {
return None;
};
if m == 1 && rlen == 1 {
let r0: u8 = repl[0];
let xr: u8 = *b0 ^ r0;
let vb: U8x32 = U8x32::splat(*b0);
if (out.len() as u64) < n.wrapping_add(64) {
out.resize(n.wrapping_add(64) as usize, 0);
}
let dst = &mut out[..];
let mut at: u64 = 0;
while at.wrapping_add(32) <= n {
let v: U8x32 = U8x32::load(src, at as usize);
(v ^ v.eq(vb).select_u8(xr, 0)).store(dst, at as usize);
at = at.wrapping_add(32);
}
while at < n {
let c: u8 = src[at as usize];
dst[at as usize] = if c == *b0 {
r0
} else {
c
};
at = at.wrapping_add(1);
}
return Some(n);
}
if rlen == m {
let simd_ok: bool = m >= 2 && m <= 16 && *p0 < m && *p1 < m && *p0 != *p1;
let need: u64 = if simd_ok {
n.wrapping_add(64)
} else {
n
};
if (out.len() as u64) < need {
out.resize(n.wrapping_add(64) as usize, 0);
}
let dst = &mut out[..];
ere_copy_range(dst, 0, src, 0, n);
ere_patch_eq_repl(dst, first, repl, m);
let mut cur: u64 = first.wrapping_add(m);
let scan_end: u64 = n.wrapping_sub(m).wrapping_add(1);
if simd_ok && cur < scan_end && scan_end >= 64 && scan_end.wrapping_sub(cur) >= 64 {
let vb0: U8x32 = U8x32::splat(*b0);
let vb1: U8x32 = U8x32::splat(*b1);
let p2: u64 = if m == 3 {
3u64.wrapping_sub(*p0).wrapping_sub(*p1)
} else {
0
};
let b2: u8 = if m == 3 {
ns[p2 as usize]
} else {
0
};
let nw4: u32 = if m == 4 {
load_u32_le(ns, 0)
} else {
0
};
let lim64: u64 = scan_end.wrapping_sub(64);
let mut blk: u64 = cur;
let (from0__, from1__) = rt::starts(src, *p0, *p1);
while blk <= lim64 {
let round0__: &[u8; 64] = rt::round(from0__, blk, src, *p0);
let round1__: &[u8; 64] = rt::round(from1__, blk, src, *p1);
let m0: u32 = (U8x32::load(round0__, 0).eq(vb0) & U8x32::load(round1__, 0).eq(vb1)).bitmask();
let m1: u32 = (U8x32::load(round0__, 32).eq(vb0) & U8x32::load(round1__, 32).eq(vb1)).bitmask();
let mut mask: u64 = m0 as u64 | ((m1 as u64) << 32);
while mask != 0 {
let cand: u64 = blk.wrapping_add(mask.trailing_zeros() as u64);
mask = mask & mask.wrapping_sub(1);
if cand < cur {
continue;
}
let ok: bool = if m == 2 {
true
} else if m == 3 {
src[cand.wrapping_add(p2) as usize] == b2
} else if m == 4 {
load_u32_le(src, cand) == nw4
} else {
rt::bytes::eq(&src[cand as usize..cand.wrapping_add(m) as usize], ns)
};
if ok {
ere_patch_eq_repl(dst, cand, repl, m);
cur = cand.wrapping_add(m);
}
}
blk = blk.wrapping_add(64);
if cur < blk {
cur = blk;
}
}
}
while cur < scan_end {
let Some(hit) = find_bytes_from_pair(src, cur, ns, *p0, *p1, *b0, *b1) else {
break;
};
ere_patch_eq_repl(dst, hit, repl, m);
cur = hit.wrapping_add(m);
}
return Some(n);
}
let mut max_out: u64 = n;
if rlen > m {
let Some(mo) = ere_gsub_checked_max_out(n, first, m, rlen, ere_gsub_prealloc_cap(n)) else {
return Some(ere_gsub_lit_stream(src, first, ns, *p0, *p1, *b0, *b1, repl, out));
};
max_out = mo;
}
if (out.len() as u64) < max_out.wrapping_add(64) {
out.resize(max_out.wrapping_add(64) as usize, 0);
}
let dst = &mut out[..];
let mut wp: u64 = 0;
if first > 0 {
ere_copy_range(dst, 0, src, 0, first);
wp = first;
}
if rlen > 0 {
ere_patch_eq_repl(dst, wp, repl, rlen);
wp = wp.wrapping_add(rlen);
}
let mut cur: u64 = first.wrapping_add(m);
while cur.wrapping_add(m) <= n {
let Some(hit) = find_bytes_from_pair(src, cur, ns, *p0, *p1, *b0, *b1) else {
break;
};
let gap: u64 = hit.wrapping_sub(cur);
if gap > 0 {
if gap <= 32 && n.wrapping_sub(cur) >= 32 {
U8x32::load(src, cur as usize).store(dst, wp as usize);
} else {
ere_copy_range(dst, wp, src, cur, gap);
}
wp = wp.wrapping_add(gap);
}
if rlen > 0 {
ere_patch_eq_repl(dst, wp, repl, rlen);
wp = wp.wrapping_add(rlen);
}
cur = hit.wrapping_add(m);
}
if cur < n {
ere_copy_range(dst, wp, src, cur, n.wrapping_sub(cur));
wp = wp.wrapping_add(n.wrapping_sub(cur));
}
Some(wp)
}

#[inline]
pub(crate) fn replacement_is_plain(repl: &[u8]) -> bool {
let n: u64 = repl.len() as u64;
if n <= 8 {
let mut i: u64 = 0;
while i < n {
let c: u8 = repl[i as usize];
if c == b'&' || c == b'\\' {
return false;
}
i = i.wrapping_add(1);
}
return true;
}
rt::bytes::find_byte2(repl, 0, n, b'&', b'\\') >= n
}

pub(crate) fn ere_subst_lit_nonexpand(src: &[u8], first: u64, ns: &[u8], p0: u64, p1: u64, b0: u8, b1: u8, repl: &[u8], is_sub: bool, out: &mut Bytes) -> u64 {
out.clear();
if repl.len() == ns.len() {
let n: u64 = src.len() as u64;
let m: u64 = ns.len() as u64;
rt::push_bytes(out, src);
let dst = &mut out[..n as usize];
ere_patch_eq_repl(dst, first, repl, m);
if is_sub {
return 1;
}
let mut hits: u64 = 1;
let mut cur: u64 = first.wrapping_add(m);
while cur <= n.wrapping_sub(m) {
let Some(nxt) = find_bytes_from_pair(src, cur, ns, p0, p1, b0, b1) else {
break;
};
ere_patch_eq_repl(dst, nxt, repl, m);
hits = hits.wrapping_add(1);
cur = nxt.wrapping_add(m);
}
return hits;
}
let mut count: u64 = 0;
if is_sub {
let _ = write_spare(out, src.len() as u64, |sw: &mut SpareWriter| {
if first > 0 {
sw.push_bytes(&src[..first as usize]);
}
if !repl.is_empty() {
sw.push_bytes(repl);
}
let tail: u64 = first.wrapping_add(ns.len() as u64);
if tail < src.len() as u64 {
sw.push_bytes(&src[tail as usize..src.len()]);
}
});
return 1;
}
let _ = write_spare(out, src.len() as u64, |sw: &mut SpareWriter| {
let mut cur: u64 = 0;
let mut hit: u64 = first;
loop {
if hit > cur {
sw.push_bytes(&src[cur as usize..hit as usize]);
}
if !repl.is_empty() {
sw.push_bytes(repl);
}
count = count.wrapping_add(1);
cur = hit.wrapping_add(ns.len() as u64);
if cur > src.len() as u64 {
break;
}
let Some(nxt) = find_bytes_from_pair(src, cur, ns, p0, p1, b0, b1) else {
break;
};
hit = nxt;
}
if cur < src.len() as u64 {
sw.push_bytes(&src[cur as usize..src.len()]);
}
});
count
}

pub fn ere_subst_into(cache: &mut RegexCache, handle: RegexHandle, mode: SubMode, repl: &[u8], src: &[u8], out: &mut Bytes, max_bytes: u64) -> Result<u64, RuntimeError> {
if !cache.is_live(handle) {
return Ok(0);
}
let held_1 = std::rc::Rc::clone(&cache.entries[handle.id as u64 as usize].re);
let Some(re) = &*held_1 else {
return Ok(0);
};
let mut plain_checked: bool = false;
let mut plain: bool = false;
if let FastEngine::Literal { needle, p0, p1, b0, b1 } = &re.engine {
let ns = needle;
if !ns.is_empty() {
let Some(first) = find_bytes_from_pair(src, 0, ns, *p0, *p1, *b0, *b1) else {
return Ok(0);
};
plain = replacement_is_plain(repl);
plain_checked = true;
if plain {
if repl.len() <= ns.len() && (src.len() as u64) <= max_bytes {
return Ok(ere_subst_lit_nonexpand(src, first, ns, *p0, *p1, *b0, *b1, repl, matches!(mode, SubMode::Sub), out));
}
out.clear();
sub_reserve_capped(out, src.len() as u64, repl.len() as u64, max_bytes);
if matches!(mode, SubMode::Sub) {
if first > 0 {
sub_push_bytes(out, &src[..first as usize], max_bytes)?;
}
if !repl.is_empty() {
sub_push_bytes(out, repl, max_bytes)?;
}
let tail: u64 = first + ns.len() as u64;
if tail < src.len() as u64 {
sub_push_bytes(out, &src[tail as usize..src.len()], max_bytes)?;
}
return Ok(1);
}
let mut count: u64 = 0;
let mut cur: u64 = 0;
let mut hit: u64 = first;
loop {
if hit > cur {
sub_push_bytes(out, &src[cur as usize..hit as usize], max_bytes)?;
}
if !repl.is_empty() {
sub_push_bytes(out, repl, max_bytes)?;
}
count += 1;
cur = hit + ns.len() as u64;
if cur > src.len() as u64 {
break;
}
let Some(nxt) = find_bytes_from_pair(src, cur, ns, *p0, *p1, *b0, *b1) else {
break;
};
hit = nxt;
}
if cur < src.len() as u64 {
sub_push_bytes(out, &src[cur as usize..src.len()], max_bytes)?;
}
return Ok(count);
}
}
}
ere_subst_regex_slow(cache, re, mode, repl, src, out, max_bytes, plain, plain_checked)
}

/// Extracts a sound literal prefilter for a regex pattern (`Prefilter.Any` when none applies).
/// Returns `exact: true` only for exact unanchored non-empty literals (`ReqLit`) or
/// alternations of at most 16 non-empty literals (`AnyOf`).
pub(crate) fn push_req_run(runs: &mut Vec<Bytes>, cur: &mut Bytes) {
if cur.len() < 2 || runs.len() >= 8 {
cur.clear();
return;
}
let cs = &*cur;
for i in 0..runs.len() as u64 {
if rt::bytes::eq(&runs[i as usize], cs) {
cur.clear();
return;
}
}
runs.push(clone_slice(cs));
let mut k: u64 = runs.len() as u64 - 1;
while k > 0 && runs[k as usize].len() > runs[(k - 1) as usize].len() {
let t: Bytes = std::mem::replace(&mut runs[k as usize], Bytes::new());
let p: Bytes = std::mem::replace(&mut runs[(k - 1) as usize], t);
let _ = std::mem::replace(&mut runs[k as usize], p);
k -= 1;
}
cur.clear();
}

pub(crate) fn extract_top_req_lits(pat: &[u8], enc: Encoding) -> Vec<Bytes> {
let mut runs: Vec<Bytes> = Vec::new();
let mut cur: Bytes = Bytes::new();
let limit: u32 = if matches!(enc, Encoding::Utf8) {
128
} else {
256
};
let mut pos: u64 = 0;
let mut depth: u64 = 0;
while pos < pat.len() as u64 {
let b: u8 = pat[pos as usize];
if b == b'[' {
if depth == 0 {
push_req_run(&mut runs, &mut cur);
}
pos += 1;
if pos < pat.len() as u64 && pat[pos as usize] == b'^' {
pos += 1;
}
let mut first: bool = true;
while pos < pat.len() as u64 {
let c: u8 = pat[pos as usize];
if c == b']' && !first {
pos += 1;
break;
}
first = false;
if c == b'[' && pos + 2 < pat.len() as u64 && (pat[(pos + 1) as usize] == b':' || pat[(pos + 1) as usize] == b'.' || pat[(pos + 1) as usize] == b'=') {
if let Some(cl) = find_bracket_close(pat, pos + 2, pat[(pos + 1) as usize]) {
pos = cl + 2;
continue;
}
}
pos += if c == b'\\' && pos + 1 < pat.len() as u64 {
2
} else {
1
};
}
continue;
}
if b == b'(' {
if depth == 0 {
push_req_run(&mut runs, &mut cur);
}
depth += 1;
pos += 1;
continue;
}
if b == b')' {
if depth == 0 {
return Vec::new();
}
depth -= 1;
pos += 1;
continue;
}
if b == b'|' {
if depth == 0 {
return Vec::new();
}
pos += 1;
continue;
}
if depth > 0 {
pos += if b == b'\\' && pos + 1 < pat.len() as u64 {
2
} else {
1
};
continue;
}
if b == b'.' || b == b'^' || b == b'$' || b == b'*' || b == b'+' || b == b'?' || b == b'}' {
push_req_run(&mut runs, &mut cur);
pos += 1;
continue;
}
if b == b'{' {
push_req_run(&mut runs, &mut cur);
match parse_interval_at(pat, pos) {
IntervalScan::Ok { next_pos, .. } => {
pos = next_pos;
continue;
},
IntervalScan::NotInterval | IntervalScan::TooLarge | IntervalScan::Reversed => return Vec::new(),
}
}
let cp: u32 = if b == b'\\' {
let (cv, np) = match read_escaped_cp_at(pat, pos + 1, enc) { Ok(v) => v, Err(RegexError::Invalid(..) | RegexError::TooDeep | RegexError::BudgetExceeded) => return Vec::new(), };
pos = np;
cv
} else {
pos += 1;
b as u32
};
let mut opt_z: bool = false;
let mut end_r: bool = false;
while pos < pat.len() as u64 {
let nb: u8 = pat[pos as usize];
if nb == b'*' || nb == b'?' {
opt_z = true;
pos += 1;
} else if nb == b'+' {
end_r = true;
pos += 1;
} else if nb == b'{' {
match parse_interval_at(pat, pos) {
IntervalScan::Ok { min_v, max_v, has_max, next_pos } => {
if min_v == 0 {
opt_z = true;
} else if min_v != 1 || !has_max || max_v != 1 {
end_r = true;
}
pos = next_pos;
},
IntervalScan::NotInterval | IntervalScan::TooLarge | IntervalScan::Reversed => return Vec::new(),
}
} else {
break;
}
}
if opt_z || cp >= limit || cp == 10 {
push_req_run(&mut runs, &mut cur);
} else {
rt::push_byte(&mut cur, cp as u8);
if end_r {
push_req_run(&mut runs, &mut cur);
}
}
}
if depth != 0 {
return Vec::new();
}
push_req_run(&mut runs, &mut cur);
runs
}

pub fn extract_regex_prefilter(pat: &[u8], enc: Encoding, posix_mode: bool) -> Prefilter {
if pat.is_empty() {
return Prefilter::Any;
}
if let Some(raw_arms) = parse_lit_alts(pat, enc, PREFILTER_MAX_ANYOF + 1) {
let mut arms: Vec<Bytes> = Vec::new();
for i in 0..raw_arms.len() as u64 {
let s = &raw_arms[i as usize];
let dup: bool = 'find_74: { for j in 0..arms.len() as u64 {
if rt::bytes::eq(&arms[j as usize], s) {
break 'find_74 true;
}
}
false
 };
if !dup {
arms.push(clone_slice(s));
}
}
if arms.len() == 1 {
return Prefilter::ReqLit { needle: clone_slice(&arms[0]), exact: true };
}
if arms.len() >= 2 && (arms.len() as u64) <= PREFILTER_MAX_ANYOF {
return Prefilter::AnyOf { needles: arms, exact: true };
}
return Prefilter::Any;
}
let inner = strip_outer_parens(pat);
if inner.len() >= 2 {
let lo: u64 = if inner[0] == b'^' {
1
} else {
0
};
let hi: u64 = if inner[inner.len() - 1] == b'$' {
inner.len() as u64 - 1
} else {
inner.len() as u64
};
if (lo > 0 || hi < inner.len() as u64) && hi > lo {
if let Some(needle) = single_lit(&inner[lo as usize..hi as usize], enc) {
return Prefilter::ReqLit { needle, exact: false };
}
}
}
if inner.len() >= 4 && inner.len() <= 4096 {
let all_lits: Vec<Bytes> = extract_top_req_lits(inner, enc);
if all_lits.len() >= 2 {
return Prefilter::All(all_lits);
}
}
if pat.len() <= 4096 {
return match 'try_76: {
let tr: Bytes = match translate_ere(pat, enc, posix_mode, false) { Ok(v) => v, Err(e) => break 'try_76 Err(e) };
let parsed: heme_regex::Parsed = match parse_translated(&tr, enc) { Ok(v) => v, Err(e) => break 'try_76 Err(e) };
let info: heme_regex::PatternInfo = parsed.info();
let n: u64 = info.required_literals.len() as u64;
Ok(if n == 1 {
let rl = &info.required_literals[0];
if !rl.fold && !rl.text.is_empty() {
Prefilter::ReqLit { needle: clone_slice(rl.text.as_bytes()), exact: false }
} else {
Prefilter::Any
}
} else if n >= 2 && n <= PREFILTER_MAX_ANYOF {
let mut out: Vec<Bytes> = Vec::new();
let ok: bool = 'find_77: { for i in 0..n {
let rl = &info.required_literals[i as usize];
if rl.fold || rl.text.is_empty() {
break 'find_77 false;
}
out.push(clone_slice(rl.text.as_bytes()));
}
true
 };
if ok {
Prefilter::AnyOf { needles: out, exact: false }
} else {
Prefilter::Any
}
} else {
Prefilter::Any
})
} { Ok(v) => v, Err(RegexError::Invalid(..) | RegexError::TooDeep | RegexError::BudgetExceeded) => Prefilter::Any, };
}
Prefilter::Any
}
