//! `apps/bsed/bre/translate.blood`.
use crate::*;

// ---------------------------------------------------------------------------------------------
// Literal fast-path probe
// ---------------------------------------------------------------------------------------------
/// The literal bytes of `raw`, or `.None` when it needs the regex engine at all. This is a pure
/// pre-pass: it never validates the pattern, only recognises the plainly literal case.
pub(crate) fn probe_literal(raw: &[u8], dialect: RegexDialect) -> Option<Bytes> {
let bre: bool = match dialect {
RegexDialect::Bre => true,
RegexDialect::Ere => false,
};
let mut out: Bytes = Bytes::new();
let mut i: u64 = 0;
let mut at_start: bool = true;
while i < raw.len() as u64 {
let b: u8 = raw[i as usize];
if b == b'[' || b == b'.' {
return None;
}
if b == b'\\' {
if i + 1 >= raw.len() as u64 {
return None;
}
let c: u8 = raw[(i + 1) as usize];
if bre {
if c == b'(' || c == b')' || c == b'|' || c == b'{' || c == b'+' || c == b'?' {
return None;
}
}
if c >= b'1' && c <= b'9' {
return None;
}
if c == 96 || c == 39 || c == b'w' || c == b'W' || c == b's' || c == b'S' || c == b'b' || c == b'B' || c == b'<' || c == b'>' {
return None;
}
let esc: SedEscape = match gnu_escape(raw, i + 1, EscapedLf::Allow) { Ok(v) => v, Err(SedError { .. }) => return None, };
if esc.found {
if c == b'x' || c == b'o' || c == b'd' {
return None;
}
rt::push_byte(&mut out, esc.val);
i = esc.next;
} else {
rt::push_byte(&mut out, c);
i += 2;
}
at_start = false;
continue;
}
if b == b'^' {
if at_start || !bre {
return None;
}
rt::push_byte(&mut out, b'^');
i = i + 1;
at_start = false;
continue;
}
if b == b'$' {
if !bre || at_end_pos(raw, i, bre) {
return None;
}
rt::push_byte(&mut out, b'$');
i = i + 1;
at_start = false;
continue;
}
if b == b'*' {
if at_start && bre {
rt::push_byte(&mut out, b'*');
i = i + 1;
at_start = false;
continue;
}
return None;
}
if (b == b'+' || b == b'?' || b == b'|' || b == b'(' || b == b')' || b == b'{') && !bre {
return None;
}
rt::push_byte(&mut out, b);
i = i + 1;
at_start = false;
}
Some(out)
}

/// Whether a `$` at `i` sits where GNU sed reads it as an end-of-line anchor.
pub(crate) fn at_end_pos(raw: &[u8], i: u64, bre: bool) -> bool {
let j: u64 = i + 1;
if j >= raw.len() as u64 {
return true;
}
if bre {
if raw[j as usize] == b'\\' && j + 1 < raw.len() as u64 {
let c: u8 = raw[(j + 1) as usize];
if c == b')' || c == b'|' {
return true;
}
}
return false;
}
raw[j as usize] == b')' || raw[j as usize] == b'|'
}

// ---------------------------------------------------------------------------------------------
// BRE / ERE translation
// ---------------------------------------------------------------------------------------------
#[derive(Clone, Copy, Debug)]
pub(crate) struct BreScanFlags {
pub(crate) branch_start: bool,
pub(crate) after_anchor: bool,
pub(crate) prev_quant: bool,
pub(crate) last_end_anchor: bool,
}

pub(crate) fn apply_interval(raw: &[u8], i: u64, bre: bool, st: BreScanFlags, atom_start: u64, out: &mut Bytes) -> Result<u64, SedError> {
if st.branch_start || st.after_anchor || (bre && st.prev_quant) {
return Err(make_error("Invalid preceding regular expression"));
}
if !bre && st.prev_quant {
wrap_tail(out, atom_start);
}
let iv: BreInterval = parse_interval(raw, i, bre);
if !iv.closed {
return Err(make_error("Unmatched \\{"));
}
if !iv.valid {
return Err(make_error("Invalid content of \\{\\}"));
}
emit_interval(out, iv);
Ok(iv.next)
}

/// Rewrite `raw` into `pkg/regex` ERE text, under GNU sed's rules for the chosen dialect.
///
/// BRE: `\(` `\)` `\{` and, outside POSIX mode, `\|` `\+` `\?` are operators; `^` anchors
/// only at the start of a branch; `$` only at the end of one; `*` never starts a branch.
/// ERE: `( ) | + ? * {` are operators and their escaped forms are literals.
///
/// `pcre_mode` rewrites `\<` / `\>` (which `PcreMatcher` reads as literal `<` / `>`) and emits `\z`
/// for `$` when `newline_anchor` is false so PCRE2's `$` does not match before a trailing LF.
pub(crate) fn translate_sed_regex(raw: &[u8], dialect: RegexDialect, pcre_mode: bool, flags: RegexFlags) -> Result<BreTranslated, SedError> {
let bre: bool = match dialect {
RegexDialect::Bre => true,
RegexDialect::Ere => false,
};
let newline_anchor: bool = flags.multiline && !flags.null_data;
let mut out: Bytes = Bytes::new();
let mut groups: u8 = 0;
let mut has_backref: bool = false;
let mut group_starts: Vec<u64> = Vec::new();
let mut st = BreScanFlags { branch_start: true, after_anchor: false, prev_quant: false, last_end_anchor: false };
let mut atom_start: u64 = 0;
let mut top_alt: bool = false;
let mut i: u64 = 0;
while i < raw.len() as u64 {
let b: u8 = raw[i as usize];
if b == b'[' {
atom_start = out.len() as u64;
let br: BreBracket = parse_bracket(raw, i, flags)?;
rt::push_bytes(&mut out, &br.text);
i = br.end;
st = BreScanFlags { branch_start: false, after_anchor: false, prev_quant: false, last_end_anchor: false };
continue;
}
if b == b'.' {
atom_start = out.len() as u64;
rt::push_byte(&mut out, b'.');
i += 1;
st = BreScanFlags { branch_start: false, after_anchor: false, prev_quant: false, last_end_anchor: false };
continue;
}
if b == b'\\' {
if i + 1 >= raw.len() as u64 {
return Err(make_error("Trailing backslash"));
}
let c: u8 = raw[(i + 1) as usize];
if bre {
if c == b'(' {
push_group_open(&mut out, &mut groups, &mut group_starts, &mut atom_start);
i += 2;
st = BreScanFlags { branch_start: true, after_anchor: false, prev_quant: false, last_end_anchor: false };
continue;
}
if c == b')' {
push_group_close(&mut out, &mut group_starts, &mut atom_start)?;
i += 2;
st = BreScanFlags { branch_start: false, after_anchor: false, prev_quant: false, last_end_anchor: false };
continue;
}
if !flags.posix && c == b'|' {
push_alternation(&mut out, group_starts.len() as u64, &mut top_alt);
i += 2;
st = BreScanFlags { branch_start: true, after_anchor: false, prev_quant: false, last_end_anchor: false };
continue;
}
if c == b'{' {
i = apply_interval(raw, i, true, st, atom_start, &mut out)?;
st = BreScanFlags { prev_quant: true, branch_start: false, after_anchor: false, last_end_anchor: false };
continue;
}
if !flags.posix && (c == b'+' || c == b'?') {
if st.branch_start || st.after_anchor {
atom_start = out.len() as u64;
push_ere_byte(&mut out, c);
st = BreScanFlags { branch_start: false, after_anchor: false, prev_quant: false, last_end_anchor: false };
} else {
if st.prev_quant {
wrap_tail(&mut out, atom_start);
}
rt::push_byte(&mut out, c);
st = BreScanFlags { prev_quant: true, branch_start: false, after_anchor: false, last_end_anchor: false };
}
i += 2;
continue;
}
}
if c >= b'1' && c <= b'9' {
if groups < c - b'0' {
return Err(make_error("Invalid back reference"));
}
has_backref = true;
atom_start = out.len() as u64;
// Delimit sed's single digit before PCRE can consume another as octal or a larger group.
rt::push_bytes(&mut out, r"\g{".as_bytes());
rt::push_byte(&mut out, c);
rt::push_byte(&mut out, b'}');
i += 2;
st = BreScanFlags { branch_start: false, after_anchor: false, prev_quant: false, last_end_anchor: false };
continue;
}
atom_start = out.len() as u64;
let esc: SedEscape = gnu_escape(raw, i + 1, EscapedLf::Allow)?;
if esc.found {
push_ere_byte(&mut out, esc.val);
i = esc.next;
} else {
if c == b'w' || c == b'W' || c == b's' || c == b'S' || c == b'b' || c == b'B' {
rt::push_byte(&mut out, b'\\');
rt::push_byte(&mut out, c);
} else if c == 96 {
rt::push_byte(&mut out, b'\\');
rt::push_byte(&mut out, b'A');
} else if c == 39 {
rt::push_byte(&mut out, b'\\');
rt::push_byte(&mut out, b'z');
} else if c == b'<' || c == b'>' {
if pcre_mode {
rt::push_bytes(&mut out, (if c == b'<' {
"(?<!\\w)(?=\\w)"
} else {
"(?<=\\w)(?!\\w)"
}).as_bytes());
} else {
rt::push_byte(&mut out, b'\\');
rt::push_byte(&mut out, c);
}
} else {
push_ere_byte(&mut out, c);
}
i += 2;
}
st = BreScanFlags { branch_start: false, after_anchor: false, prev_quant: false, last_end_anchor: false };
continue;
}
if !bre && b == b'(' {
push_group_open(&mut out, &mut groups, &mut group_starts, &mut atom_start);
i += 1;
st = BreScanFlags { branch_start: true, after_anchor: false, prev_quant: false, last_end_anchor: false };
continue;
}
if !bre && b == b')' {
push_group_close(&mut out, &mut group_starts, &mut atom_start)?;
i += 1;
st = BreScanFlags { branch_start: false, after_anchor: false, prev_quant: false, last_end_anchor: false };
continue;
}
if !bre && b == b'|' {
push_alternation(&mut out, group_starts.len() as u64, &mut top_alt);
i += 1;
st = BreScanFlags { branch_start: true, after_anchor: false, prev_quant: false, last_end_anchor: false };
continue;
}
if b == b'^' && (st.branch_start || !bre) {
rt::push_byte(&mut out, b'^');
i += 1;
st = BreScanFlags { after_anchor: true, branch_start: false, prev_quant: false, last_end_anchor: false };
continue;
}
if b == b'$' {
if !bre || at_end_pos(raw, i, bre) {
if pcre_mode && !newline_anchor {
rt::push_byte(&mut out, b'\\');
rt::push_byte(&mut out, b'z');
} else {
rt::push_byte(&mut out, b'$');
}
st = BreScanFlags { last_end_anchor: true, branch_start: false, after_anchor: false, prev_quant: false };
} else {
atom_start = out.len() as u64;
push_ere_byte(&mut out, b);
st = BreScanFlags { branch_start: false, after_anchor: false, prev_quant: false, last_end_anchor: false };
}
i += 1;
continue;
}
if b == b'*' && (!bre || (!st.branch_start && !st.after_anchor)) {
if st.branch_start || st.after_anchor || (bre && st.prev_quant) {
return Err(make_error("Invalid preceding regular expression"));
}
if !bre && st.prev_quant {
wrap_tail(&mut out, atom_start);
}
rt::push_byte(&mut out, b'*');
i += 1;
st = BreScanFlags { prev_quant: true, branch_start: false, after_anchor: false, last_end_anchor: false };
continue;
}
if !bre && (b == b'+' || b == b'?') {
if st.branch_start || st.after_anchor {
return Err(make_error("Invalid preceding regular expression"));
}
if st.prev_quant {
wrap_tail(&mut out, atom_start);
}
rt::push_byte(&mut out, b);
i += 1;
st = BreScanFlags { prev_quant: true, branch_start: false, after_anchor: false, last_end_anchor: false };
continue;
}
if !bre && b == b'{' {
i = apply_interval(raw, i, false, st, atom_start, &mut out)?;
st = BreScanFlags { prev_quant: true, branch_start: false, after_anchor: false, last_end_anchor: false };
continue;
}
atom_start = out.len() as u64;
push_ere_byte(&mut out, b);
i += 1;
st = BreScanFlags { branch_start: false, after_anchor: false, prev_quant: false, last_end_anchor: false };
}
if !group_starts.is_empty() {
return Err(make_error("Unmatched ( or \\("));
}
Ok(BreTranslated { ere: out, groups, has_backref, anchored_end: st.last_end_anchor && !top_alt })
}
