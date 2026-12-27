//! `pkg/md/raw.blood`.
use crate::*;

/// How a CommonMark §4.6 HTML block ends once its start line matched. Types 1-5 close on a
/// token inside a later line; types 6 and 7 run to the next blank line, which the block reader
/// owns.
#[derive(Clone, Copy, Debug)]
pub(crate) enum RawBlock {
/// Type 1, `<pre`, `<script`, `<style` or `<textarea`: any of those end tags closes it.
UntilEndTag,
/// Type 2, `<!--`: ends at `-->`.
UntilComment,
/// Type 3, `<?`: ends at `?>`.
UntilPi,
/// Type 4, `<!` and a letter: ends at `>`.
UntilGt,
/// Type 5, `<![CDATA[`: ends at `]]>`.
UntilCdata,
/// Types 6 and 7: ends at the next blank line.
UntilBlank,
}

/// Type 6 block names (§4.6), matched case-insensitively after `<` or `</`.
pub(crate) const RAW_TYPE6: [&str; 62] = ["address", "article", "aside", "base", "basefont", "blockquote", "body", "caption", "center", "col", "colgroup", "dd", "details", "dialog", "dir", "div", "dl", "dt", "fieldset", "figcaption", "figure", "footer", "form", "frame", "frameset", "h1", "h2", "h3", "h4", "h5", "h6", "head", "header", "hr", "html", "iframe", "legend", "li", "link", "main", "menu", "menuitem", "nav", "noframes", "ol", "optgroup", "option", "p", "param", "search", "section", "summary", "table", "tbody", "td", "tfoot", "th", "thead", "title", "tr", "track", "ul"];

/// Cache a failed search per delimiter and paragraph. A thousand `<!--`s
/// without `-->` then require one scan for the missing terminator.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RawScan {
pub(crate) comment: u64,
pub(crate) pi: u64,
pub(crate) cdata: u64,
pub(crate) gt: u64,
pub(crate) dq: u64,
pub(crate) sq: u64,
}

pub(crate) fn raw_until(s: &[u8], from: u64, needle: &[u8], miss: &mut u64) -> Option<u64> {
if from >= *miss {
return None;
}
let hit = rt::bytes::find(s, from, s.len() as u64, needle);
if hit == s.len() as u64 {
*miss = from;
return None;
}
Some(hit + needle.len() as u64)
}

#[inline]
pub(crate) fn raw_at(s: &[u8], at: u64, lit: &[u8]) -> bool {
(at + lit.len() as u64) <= s.len() as u64 && rt::bytes::eq(&s[at as usize..(at + lit.len() as u64) as usize], lit)
}

pub(crate) fn raw_name_end(s: &[u8], start: u64) -> u64 {
let mut i = start;
while i < s.len() as u64 && (rt::text::is_ascii_alnum(s[i as usize]) || s[i as usize] == b'-') {
i += 1;
}
i
}

/// First-letter bucket boundaries into sorted `RAW_TYPE6` (index `(b | 32) - 'a'`).
pub(crate) const RAW_TYPE6_OFF: [u8; 27] = [0, 3, 7, 11, 18, 18, 25, 25, 35, 36, 36, 36, 39, 42, 44, 47, 49, 49, 49, 52, 61, 62, 62, 62, 62, 62, 62];

/// Callers pass a slice from `raw_name_end` (`[A-Za-z0-9-]`), where `b | 32` is exact ASCII lowercase.
#[inline]
pub(crate) fn raw_is_type1(s: &[u8]) -> bool {
let n: u64 = s.len() as u64;
if n < 3 || n > 8 {
return false;
}
let b0: u8 = s[0] | 32;
if n == 3 {
return b0 == b'p' && (s[1] | 32) == b'r' && (s[2] | 32) == b'e';
}
if n == 5 {
return b0 == b's' && (load_u32_le(s, 0) | 0x2020_2020) == 0x6c79_7473 && (s[4] | 32) == b'e';
}
if n == 6 {
return b0 == b's' && (load_u32_le(s, 0) | 0x2020_2020) == 0x6972_6373 && (load_u32_le(s, 2) | 0x2020_2020) == 0x7470_6972;
}
if n == 8 {
return b0 == b't' && (load_u64_le(s, 0) | 0x2020_2020_2020_2020) == 0x6165_7261_7478_6574;
}
false
}

#[inline]
pub(crate) fn raw_is_gfm_filtered(s: &[u8]) -> bool {
let n: u64 = s.len() as u64;
if n < 3 || n > 9 {
return false;
}
let b0: u8 = s[0] | 32;
match b0 {
b'i' => n == 6 && (load_u32_le(s, 0) | 0x2020_2020) == 0x6172_6669 && (load_u32_le(s, 2) | 0x2020_2020) == 0x656d_6172,
b'n' => (n == 7 && (load_u32_le(s, 0) | 0x2020_2020) == 0x6d65_6f6e && (load_u32_le(s, 3) | 0x2020_2020) == 0x6465_626d) || (n == 8 && (load_u64_le(s, 0) | 0x2020_2020_2020_2020) == 0x7365_6d61_7266_6f6e),
b'p' => n == 9 && (load_u64_le(s, 0) | 0x2020_2020_2020_2020) == 0x7865_746e_6961_6c70 && (s[8] | 32) == b't',
b's' => (n == 5 && (load_u32_le(s, 0) | 0x2020_2020) == 0x6c79_7473 && (s[4] | 32) == b'e') || (n == 6 && (load_u32_le(s, 0) | 0x2020_2020) == 0x6972_6373 && (load_u32_le(s, 2) | 0x2020_2020) == 0x7470_6972),
b't' => (n == 5 && (load_u32_le(s, 0) | 0x2020_2020) == 0x6c74_6974 && (s[4] | 32) == b'e') || (n == 8 && (load_u64_le(s, 0) | 0x2020_2020_2020_2020) == 0x6165_7261_7478_6574),
b'x' => n == 3 && (s[1] | 32) == b'm' && (s[2] | 32) == b'p',
_ => false,
}
}

pub(crate) fn raw_is_type6(s: &[u8]) -> bool {
let n: u64 = s.len() as u64;
if n == 0 || n > 10 {
return false;
}
let idx: u8 = (s[0] | 32).wrapping_sub(97);
if idx >= 26 {
return false;
}
let lo: u64 = RAW_TYPE6_OFF[idx as u64 as usize] as u64;
let hi: u64 = RAW_TYPE6_OFF[(idx as u64).wrapping_add(1) as usize] as u64;
let mut i: u64 = lo;
while i < hi {
let lit: Str = Str::from(RAW_TYPE6[i as usize]);
if n == lit.len() as u64 {
let mut j: u64 = 0;
while j < n && (s[j as usize] | 32) == lit.as_bytes()[j as usize] {
j = j.wrapping_add(1);
}
if j == n {
return true;
}
}
i = i.wrapping_add(1);
}
false
}

#[inline]
pub(crate) fn raw_delimiter(b: u8) -> bool {
is_space(b) || b == b'>' || b == b'\r' || b == b'\n'
}

/// Spaces and tabs, at most one line ending, then spaces and tabs (§6.6).
pub(crate) fn raw_skip_ws(s: &[u8], at: u64) -> u64 {
let mut i = after_spaces(s, at);
if i == s.len() as u64 || (s[i as usize] != b'\r' && s[i as usize] != b'\n') {
return i;
}
if s[i as usize] == b'\r' && i + 1 < s.len() as u64 && s[(i + 1) as usize] == b'\n' {
i += 1;
}
after_spaces(s, i + 1)
}

pub(crate) fn raw_attr_end(s: &[u8], at: u64, sc: &mut RawScan) -> Option<u64> {
let first = s[at as usize];
if !first.is_ascii_alphabetic() && first != b'_' && first != b':' {
return None;
}
let mut i = at + 1;
while i < s.len() as u64 {
let b = s[i as usize];
if !rt::text::is_ascii_alnum(b) && b != b'_' && b != b'.' && b != b':' && b != b'-' {
break;
}
i += 1;
}
let eq = raw_skip_ws(s, i);
if eq == s.len() as u64 || s[eq as usize] != b'=' {
return Some(i);
}
let value = raw_skip_ws(s, eq + 1);
if value == s.len() as u64 {
return None;
}
if s[value as usize] == b'"' {
return raw_until(s, value + 1, b"\"", &mut sc.dq);
}
if s[value as usize] == b'\'' {
return raw_until(s, value + 1, b"'", &mut sc.sq);
}
i = value;
while i < s.len() as u64 {
let b = s[i as usize];
if raw_delimiter(b) || b == b'"' || b == b'\'' || b == b'=' || b == b'<' || b == b'`' {
break;
}
i += 1;
}
if i == value {
return None;
}
Some(i)
}

/// A tag can contain `>` inside a quoted attribute. Walk the grammar from
/// the end of its name instead of guessing where it closes.
pub(crate) fn raw_tag_end(s: &[u8], after_name: u64, closing: bool, sc: &mut RawScan) -> Option<u64> {
let mut i = after_name;
loop {
let at = raw_skip_ws(s, i);
if at == s.len() as u64 {
return None;
}
if s[at as usize] == b'>' {
return Some(at + 1);
}
if closing {
return None;
}
if raw_at(s, at, b"/>") {
return Some(at + 2);
}
if at == i {
return None;
}
i = match raw_attr_end(s, at, sc) { Some(v) => v, None => {
return None;
} };
}
}

/// Classify one deindented line. Only the complete-tag case (type 7)
/// cannot interrupt a paragraph. The four type 1 names are excluded as
/// *open* tags here; their closing tags can start a type 7 block.
pub(crate) fn raw_block_start(line: &[u8], interrupt: bool) -> Option<RawBlock> {
let n = line.len() as u64;
if n < 2 || line[0] != b'<' {
return None;
}
if line[1] == b'!' {
if raw_at(line, 2, b"--") {
return Some(RawBlock::UntilComment);
}
if raw_at(line, 2, b"[CDATA[") {
return Some(RawBlock::UntilCdata);
}
if n >= 3 && line[2].is_ascii_alphabetic() {
return Some(RawBlock::UntilGt);
}
return None;
}
if line[1] == b'?' {
return Some(RawBlock::UntilPi);
}
let closing = line[1] == b'/';
let st: u64 = if closing {
2
} else {
1
};
if st == n || !line[st as usize].is_ascii_alphabetic() {
return None;
}
let end = raw_name_end(line, st);
let name = &line[st as usize..end as usize];
let delim = end == n || raw_delimiter(line[end as usize]);
if !closing && raw_is_type1(name) {
if delim {
return Some(RawBlock::UntilEndTag);
}
return None;
}
if (delim || raw_at(line, end, b"/>")) && raw_is_type6(name) {
return Some(RawBlock::UntilBlank);
}
if interrupt {
return None;
}
// Type 7 requires the complete open or closing tag on the starting line (§4.6).
let eol = rt::bytes::find_byte2(line, end, n, b'\n', b'\r');
let first_line = &line[..eol as usize];
let mut sc = RawScan { comment: INL_NONE, pi: INL_NONE, cdata: INL_NONE, gt: INL_NONE, dq: INL_NONE, sq: INL_NONE };
let Some(after) = raw_tag_end(first_line, end, closing, &mut sc) else {
return None;
};
if after_spaces(first_line, after) == eol {
return Some(RawBlock::UntilBlank);
}
None
}

/// Whether `line` meets the end condition of a block that opened as `kind` (§4.6 types 1-5),
/// checked on the opening line too. Only the first line of the slice counts, so one that runs
/// past its line feed is cut there. `UntilBlank` ends at the next blank line, which the block
/// reader owns, so it never closes here.
pub(crate) fn raw_block_closes(kind: RawBlock, line: &[u8]) -> bool {
let lf: u64 = rt::bytes::find_byte(line, 0, line.len() as u64, b'\n');
let n: u64 = lf;
match kind {
RawBlock::UntilEndTag => raw_has_end_tag(&line[..n as usize]),
RawBlock::UntilComment => rt::bytes::find(line, 0, n, b"-->") < n,
RawBlock::UntilPi => rt::bytes::find(line, 0, n, b"?>") < n,
RawBlock::UntilGt => rt::bytes::find_byte(line, 0, n, b'>') < n,
RawBlock::UntilCdata => rt::bytes::find(line, 0, n, b"]]>") < n,
RawBlock::UntilBlank => false,
}
}

/// Any type 1 end tag closes any type 1 block.
pub(crate) fn raw_has_end_tag(line: &[u8]) -> bool {
let mut i: u64 = 0;
while i < line.len() as u64 {
let hit = rt::bytes::find_byte(line, i, line.len() as u64, b'<');
if hit + 2 >= line.len() as u64 {
break;
}
i = hit + 1;
if line[i as usize] == b'/' {
let end = raw_name_end(line, i + 1);
if end < line.len() as u64 && line[end as usize] == b'>' && raw_is_type1(&line[(i + 1) as usize..end as usize]) {
return true;
}
}
}
false
}

/// Exclusive end of the inline HTML that begins with `<` at `at`.
/// Angle autolinks are recognized before this scanner runs.
pub(crate) fn raw_inline_end(s: &[u8], at: u64, cache: &mut RawScan) -> Option<u64> {
if at + 1 >= s.len() as u64 || s[at as usize] != b'<' {
return None;
}
let b = s[(at + 1) as usize];
if b == b'!' {
if raw_at(s, at + 2, b"--") {
if raw_at(s, at + 4, b">") {
return Some(at + 5);
}
if raw_at(s, at + 4, b"->") {
return Some(at + 6);
}
return raw_until(s, at + 4, b"-->", &mut cache.comment);
}
if raw_at(s, at + 2, b"[CDATA[") {
return raw_until(s, at + 9, b"]]>", &mut cache.cdata);
}
if at + 2 < s.len() as u64 && s[(at + 2) as usize].is_ascii_alphabetic() {
return raw_until(s, at + 3, b">", &mut cache.gt);
}
return None;
}
if b == b'?' {
return raw_until(s, at + 2, b"?>", &mut cache.pi);
}
let closing = b == b'/';
let st = if closing {
at + 2
} else {
at + 1
};
if st >= s.len() as u64 || !s[st as usize].is_ascii_alphabetic() {
return None;
}
raw_tag_end(s, raw_name_end(s, st), closing, cache)
}

/// The nine elements whose opening and closing tags GFM filters, even in
/// trusted HTML. Match a whole name, never the prefix of a longer one.
pub(crate) fn gfm_disallowed_tag(s: &[u8]) -> bool {
if s.len() < 2 || s[0] != b'<' {
return false;
}
let st: u64 = if s[1] == b'/' {
2
} else {
1
};
let end = raw_name_end(s, st);
(end == s.len() as u64 || raw_delimiter(s[end as usize]) || s[end as usize] == 0x0C || s[end as usize] == b'/') && raw_is_gfm_filtered(&s[st as usize..end as usize])
}
