//! `apps/bsed/parser.blood`.
use crate::*;

// ---------------------------------------------------------------------------
// Parser state
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug)]
pub(crate) enum ParJumpKind {
Branch,
TestBranch,
TestFailBranch,
}

#[derive(Debug)]
pub(crate) struct ParLabel {
pub(crate) name: Str,
pub(crate) target: u32,
}

#[derive(Debug)]
pub(crate) struct ParPending {
pub(crate) at: u32,
pub(crate) label: Str,
pub(crate) kind: ParJumpKind,
}

#[derive(Debug)]
pub(crate) struct ParState {
pub(crate) pos: u64,
pub(crate) prog: Program,
pub(crate) labels: Vec<ParLabel>,
pub(crate) pending: Vec<ParPending>,
pub(crate) blocks: Vec<u32>,
pub(crate) posix: bool,
pub(crate) null_data: bool,
pub(crate) breaks: Vec<SourceBreak>,
pub(crate) write_file_ids: Map<OsPath, ()>,
pub(crate) read_line_file_ids: Map<OsPath, ()>,
}

// ---------------------------------------------------------------------------
// Byte helpers
// ---------------------------------------------------------------------------
#[inline]
pub(crate) fn par_is_blank(b: u8) -> bool {
b == b' ' || b == b'\t'
}

#[inline]
pub(crate) fn par_starts_addr(b: u8) -> bool {
b.is_ascii_digit() || b == b'$' || b == b'/' || b == b'\\'
}

/// The POSIX class opener byte after `[` (`:`, `.` or `=`), or zero when `pos` is not one.
#[inline]
pub(crate) fn par_bracket_kind(src: &[u8], pos: u64) -> u8 {
if pos + 1 >= src.len() as u64 {
return 0;
}
let n: u8 = src[(pos + 1) as usize];
if n == b':' || n == b'.' || n == b'=' {
return n;
}
0
}

#[inline]
pub(crate) fn par_byte_str(b: u8) -> Str {
let one: [u8; 1] = [b];
rt::text::from_utf8_lossy(&one)
}

// ---------------------------------------------------------------------------
// Cursor movement
// ---------------------------------------------------------------------------
/// Skips blanks, newlines and `;` between commands, and consumes `#` comments to end of line.
pub(crate) fn par_skip_seps(src: &[u8], st: &mut ParState) {
loop {
if st.pos >= src.len() as u64 {
break;
}
let c: u8 = src[st.pos as usize];
if c == b' ' || c == b'\t' || c == b'\n' || c == b';' {
st.pos += 1;
} else if c == b'#' {
while st.pos < src.len() as u64 && src[st.pos as usize] != b'\n' {
st.pos += 1;
}
} else {
break;
}
}
}

pub(crate) fn par_skip_blanks(src: &[u8], st: &mut ParState) {
while st.pos < src.len() as u64 && par_is_blank(src[st.pos as usize]) {
st.pos += 1;
}
}

/// After a command, only blanks followed by `;`, a newline, `}`, a `#` comment or end of script
/// may remain.
pub(crate) fn par_expect_end(src: &[u8], st: &mut ParState) -> Result<(), SedError> {
par_skip_blanks(src, st);
if st.pos >= src.len() as u64 {
return Ok(());
}
let c: u8 = src[st.pos as usize];
if c == b'\n' || c == b';' || c == b'}' || c == b'#' {
return Ok(());
}
Err(make_error("extra characters after command"))
}

pub(crate) fn par_number(src: &[u8], st: &mut ParState) -> u64 {
let mut n: u64 = 0;
while st.pos < src.len() as u64 && src[st.pos as usize].is_ascii_digit() {
let d: u64 = (src[st.pos as usize] - b'0') as u64;
if n > (u64::MAX - d) / 10 {
n = u64::MAX;
} else {
n = n * 10 + d;
}
st.pos += 1;
}
n
}

impl ParState {
/// A filename runs to the next newline (or end of script); `;` and `}` belong to it.
/// Keeps raw bytes verbatim so non-UTF-8 POSIX names are never rewritten with `U+FFFD`.
pub(crate) fn scan_filename(&mut self, src: &[u8]) -> Result<OsPath, SedError> {
par_skip_blanks(src, self);
let start = self.pos;
while self.pos < src.len() as u64 && src[self.pos as usize] != b'\n' {
self.pos += 1;
}
if start == self.pos {
return Err(make_error("missing filename in r/R/w/W commands"));
}
Ok(rt::OsPath::from_bytes(&src[start as usize..self.pos as usize]))
}
}

/// A label ends at blank, `;`, `}`, `#` or end of script (GNU reads it as one word).
pub(crate) fn par_label(src: &[u8], st: &mut ParState) -> Str {
let start: u64 = st.pos;
while st.pos < src.len() as u64 {
let c: u8 = src[st.pos as usize];
if c == b' ' || c == b'\t' || c == b'\n' || c == b';' || c == b'}' || c == b'#' {
break;
}
st.pos += 1;
}
let mut lo: u64 = start;
let mut hi: u64 = st.pos;
while lo < hi && par_is_blank(src[lo as usize]) {
lo += 1;
}
while hi > lo && par_is_blank(src[(hi - 1) as usize]) {
hi -= 1;
}
if lo >= hi {
return Str::new();
}
rt::text::from_utf8_lossy(&src[lo as usize..hi as usize])
}

pub(crate) fn par_emit(st: &mut ParState, addr: AddrRange, op: Op) -> u32 {
let idx: u32 = st.prog.instrs.len() as u64 as u32;
st.prog.instrs.push(Instr { addr, op });
idx
}

/// Interns `name` by exact raw bytes in insertion order, returning its stable table index.
pub(crate) fn intern_filename(ids: &mut Map<OsPath, ()>, name: OsPath) -> u32 {
ids.ensure(name, ()) as u32
}

/// Moves interned filenames out of `ids` in their original insertion order without cloning.
pub(crate) fn into_interned_paths(ids: Map<OsPath, ()>) -> Vec<OsPath> {
let entries = ids.into_entries();
let mut out: Vec<OsPath> = Vec::with_capacity(entries.len());
for (path, _) in entries {
out.push(path);
}
out
}

pub(crate) fn par_branch_op(kind: ParJumpKind) -> Op {
match kind {
ParJumpKind::Branch => Op::Branch(0),
ParJumpKind::TestBranch => Op::TestBranch(0),
ParJumpKind::TestFailBranch => Op::TestFailBranch(0),
}
}

// ---------------------------------------------------------------------------
// Regex text scanning
// ---------------------------------------------------------------------------
/// Decode a GNU escape at `pos` without letting `\c` consume a bare newline or `\<LF>`.
pub(crate) fn gnu_escape_in_line(src: &[u8], pos: u64) -> Result<SedEscape, SedError> {
if pos < src.len() as u64 && src[pos as usize] == b'c' && pos + 1 < src.len() as u64 && src[(pos + 1) as usize] == b'\n' {
return Ok(SedEscape { found: false, val: 0, next: 0 });
}
gnu_escape(src, pos, EscapedLf::Reject)
}

/// Bytes consumed by a backslash inside `[...]` via `gnu_escape_in_line`, or `0` at EOF or a raw
/// newline. Returns `1` on zero-digit `\x`/`\d`/`\o` (whereas `normalize_regex_escapes` later drops
/// their backslash). A control escape may not consume the raw newline that ends the command.
pub(crate) fn par_bracket_escape_len(src: &[u8], pos: u64) -> u64 {
if pos + 1 >= src.len() as u64 {
return 0;
}
if src[(pos + 1) as usize] == b'\n' {
return 0;
}
let esc = match gnu_escape_in_line(src, pos + 1) { Ok(v) => v, // `normalize_regex_escapes` rejects the recursive escape before compilation. Skip all of
// `\c\` so the second `\c` in `[\c\c]` cannot consume `]`; a following `\n` still stops
// the caller on the next iteration as unterminated.
Err(SedError { .. }) => return 3, };
if esc.found {
return esc.next - pos;
}
1
}

/// Whether a newline ending a non-final `-e`/`-f` source was present in the file or inserted.
#[derive(Clone, Copy, Debug)]
pub(crate) enum BreakKind {
Physical,
Synthetic,
}

/// Byte offset and kind of one newline terminating a non-final `-e`/`-f` source.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SourceBreak {
pub(crate) pos: u64,
pub(crate) kind: BreakKind,
}

/// Returns the boundary kind if byte offset `pos` terminates a non-final `-e`/`-f` source.
pub(crate) fn par_break_at(breaks: &[SourceBreak], pos: u64) -> Option<BreakKind> {
match 'try_10: {
let idx = match rt::slice::binary_search_by(breaks, |&b| -> Result<_, std::convert::Infallible> { Ok(b.pos.cmp(&pos)) }) { Ok(v) => v, Err(e) => break 'try_10 Err(match e { rt::OneOf2::A(e) => match e {}, rt::OneOf2::B(e) => e }) };
Ok(Some(breaks[idx as usize].kind))
} { Ok(v) => v, Err(NotFound {  }) => None, }
}

/// Reads a delimiter-terminated regex, honouring `[...]` classes (where the delimiter does not
/// close it), POSIX `[:class:]` forms, and backslash escapes. Outside `[...]`, `\<delim>` becomes
/// the delimiter itself and every other escape (including backslash-newline within one source,
/// stopping as unterminated on a newline ending a non-final `-e`/`-f` source) keeps its
/// backslash; inside `[...]`, backslashes follow `par_bracket_escape_len` (decoded later by
/// `normalize_regex_escapes`) so literal `[\]` and `[\/]`
/// stay raw.
pub(crate) fn par_scan_regex_bytes(src: &[u8], st: &mut ParState, delim: u8, subst: bool) -> Result<Vec<u8>, SedError> {
let mut out: Vec<u8> = Vec::new();
let mut in_br: bool = false;
let mut br_chars: u64 = 0;
let mut closed: bool = false;
while st.pos < src.len() as u64 {
let c: u8 = src[st.pos as usize];
if c == b'\n' {
break;
}
if !in_br {
if c == delim {
st.pos += 1;
closed = true;
break;
}
if c == b'\\' {
st.pos += 1;
if st.pos >= src.len() as u64 {
break;
}
let e: u8 = src[st.pos as usize];
if e == b'\n' && matches!(par_break_at(&st.breaks, st.pos), Some(_)) {
break;
}
if e == delim {
out.push(delim);
} else {
out.push(b'\\');
out.push(e);
}
st.pos += 1;
} else if c == b'[' {
out.push(c);
st.pos += 1;
if st.pos < src.len() as u64 && src[st.pos as usize] == b'^' {
out.push(b'^');
st.pos += 1;
}
in_br = true;
br_chars = 0;
} else {
out.push(c);
st.pos += 1;
}
} else {
if c == b'\\' {
let take: u64 = if st.posix {
if st.pos + 1 >= src.len() as u64 || src[(st.pos + 1) as usize] == b'\n' {
0
} else {
1
}
} else {
par_bracket_escape_len(src, st.pos)
};
if take == 0 {
break;
}
out.extend_from_slice(&src[st.pos as usize..(st.pos + take) as usize]);
st.pos += take;
br_chars += 1;
} else if c == b']' {
out.push(c);
st.pos += 1;
if br_chars > 0 {
in_br = false;
br_chars = 0;
} else {
br_chars = 1;
}
} else if c == b'[' && par_bracket_kind(src, st.pos) != 0 {
let kind: u8 = par_bracket_kind(src, st.pos);
out.push(b'[');
out.push(kind);
st.pos += 2;
br_chars += 2;
while st.pos < src.len() as u64 {
let d: u8 = src[st.pos as usize];
if d == b'\n' {
break;
}
if d == kind && st.pos + 1 < src.len() as u64 && src[(st.pos + 1) as usize] == b']' {
out.push(kind);
out.push(b']');
st.pos += 2;
br_chars += 2;
break;
}
out.push(d);
st.pos += 1;
br_chars += 1;
}
} else {
out.push(c);
st.pos += 1;
br_chars += 1;
}
}
}
if !closed {
if subst {
return Err(make_error("unterminated `s' command"));
}
return Err(make_error("unterminated address regex"));
}
Ok(out)
}

/// Address regex flags are capital `I` (case fold) and `M` (multiline) only: lowercase `i` and
/// `m` are the `i` command and an unknown command, exactly as GNU sed reads them.
pub(crate) fn par_regex_tail(src: &[u8], st: &mut ParState) -> RegexFlags {
let mut icase: bool = false;
let mut multiline: bool = false;
if !st.posix {
while st.pos < src.len() as u64 {
let c: u8 = src[st.pos as usize];
if c == b'I' {
icase = true;
st.pos += 1;
} else if c == b'M' {
multiline = true;
st.pos += 1;
} else {
break;
}
}
}
RegexFlags { icase, multiline, null_data: st.null_data, posix: st.posix }
}

pub(crate) fn par_make_regex(st: &mut ParState, pat: &Vec<u8>, dialect: RegexDialect, flags: RegexFlags) -> Result<Option<RegexId>, SedError> {
if pat.is_empty() {
return Ok(None);
}
let cre: CompiledRegex = compile_sed_regex(pat, dialect, flags)?;
let id: RegexId = RegexId { raw: st.prog.regexes.len() as u64 as u32 };
st.prog.regexes.push(cre);
Ok(Some(id))
}

pub(crate) fn par_regex_addr(src: &[u8], st: &mut ParState, delim: u8, dialect: RegexDialect) -> Result<Option<RegexId>, SedError> {
let pat: Vec<u8> = par_scan_regex_bytes(src, st, delim, false)?;
let flags: RegexFlags = par_regex_tail(src, st);
if pat.is_empty() && (flags.icase || flags.multiline) {
return Err(make_error("cannot specify modifiers on empty regexp"));
}
par_make_regex(st, &pat, dialect, flags)
}

// ---------------------------------------------------------------------------
// Addresses
// ---------------------------------------------------------------------------
pub(crate) fn par_one_addr(src: &[u8], st: &mut ParState, dialect: RegexDialect) -> Result<AddrKind, SedError> {
let c: u8 = src[st.pos as usize];
if c.is_ascii_digit() {
let first = par_number(src, st);
par_skip_blanks(src, st);
if st.pos < src.len() as u64 && src[st.pos as usize] == b'~' {
st.pos += 1;
par_skip_blanks(src, st);
if st.pos >= src.len() as u64 || !src[st.pos as usize].is_ascii_digit() {
return Err(make_error("unexpected `,'"));
}
if st.posix {
return Err(make_error("invalid usage of ~ in --posix mode"));
}
let step = par_number(src, st);
if step > 0 {
return Ok(AddrKind::Step { first, step });
}
}
return Ok(AddrKind::Line(first));
}
if c == b'$' {
st.pos += 1;
return Ok(AddrKind::Last);
}
if c == b'/' {
st.pos += 1;
return Ok(AddrKind::Regex(par_regex_addr(src, st, b'/', dialect)?));
}
if c == b'\\' {
st.pos += 1;
if st.pos >= src.len() as u64 || src[st.pos as usize] == b'\n' {
return Err(make_error("unterminated address regex"));
}
let delim: u8 = src[st.pos as usize];
st.pos += 1;
return Ok(AddrKind::Regex(par_regex_addr(src, st, delim, dialect)?));
}
Err(make_error("unexpected `,'"))
}

/// Parses `[addr1][,addr2]`; blanks and `!` are left to the caller.
pub(crate) fn par_addr_range(src: &[u8], st: &mut ParState, dialect: RegexDialect) -> Result<AddrRange, SedError> {
par_skip_blanks(src, st);
if st.pos >= src.len() as u64 || !par_starts_addr(src[st.pos as usize]) {
return Ok(AddrRange { spec: AddrSpec::Any, negated: false });
}
let a1: AddrKind = par_one_addr(src, st, dialect)?;
par_skip_blanks(src, st);
if st.pos < src.len() as u64 && src[st.pos as usize] == b',' {
st.pos += 1;
par_skip_blanks(src, st);
if st.pos >= src.len() as u64 {
return Err(make_error("unexpected `,'"));
}
let c2: u8 = src[st.pos as usize];
let a2: AddrKind = if c2 == b'+' {
if st.posix {
return Err(make_error("invalid usage of +N in --posix mode"));
}
st.pos += 1;
par_skip_blanks(src, st);
if st.pos >= src.len() as u64 || !src[st.pos as usize].is_ascii_digit() {
return Err(make_error("unexpected `,'"));
}
AddrKind::RelPlus(par_number(src, st))
} else if c2 == b'~' {
if st.posix {
return Err(make_error("invalid usage of ~N in --posix mode"));
}
st.pos += 1;
par_skip_blanks(src, st);
if st.pos >= src.len() as u64 || !src[st.pos as usize].is_ascii_digit() {
return Err(make_error("unexpected `,'"));
}
AddrKind::RelMult(par_number(src, st))
} else {
if !par_starts_addr(c2) {
return Err(make_error("unexpected `,'"));
}
par_one_addr(src, st, dialect)?
};
if matches!(a1, AddrKind::Line(0)) && (st.posix || !matches!(a2, AddrKind::Regex(..))) {
return Err(make_error("invalid usage of line address 0"));
}
let slot: u32 = st.prog.num_range_slots;
st.prog.num_range_slots += 1;
par_skip_blanks(src, st);
return Ok(AddrRange { spec: AddrSpec::Range { a1, a2, slot }, negated: false });
}
if matches!(a1, AddrKind::Line(0)) {
return Err(make_error("invalid usage of line address 0"));
}
Ok(AddrRange { spec: AddrSpec::One(a1), negated: false })
}

// ---------------------------------------------------------------------------
// Command text scanning
// ---------------------------------------------------------------------------
/// How `a`/`i`/`c` text began: after `\<LF>` (or without `\`), or inline right after `\`.
/// For `.InlineLead`, only the end-of-text scan skips pairing a leading `\` against the next
/// byte; the `\` stays in the slice so the decoder still pairs it (for example `1a\\x` -> `x`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum TextStart {
Standard,
InlineLead,
}

/// Scans `a`/`i`/`c` text to the first bare newline, physical non-final source end, or EOF in one
/// pass, stripping any continuation `\` right before a synthetic `-e`/`-f` source break (failing
/// `incomplete command` under `--posix` on an unpaired trailing `\` at a synthetic break or EOF).
/// Returns the collected text raw on an unpaired trailing `\` at EOF, or decodes it via
/// `par_decode_gnu_bytes` with `.Reject`.
pub(crate) fn par_scan_text(src: &[u8], st: &mut ParState, text_start: TextStart) -> Result<Bytes, SedError> {
let start: u64 = st.pos;
let mut end: u64 = if matches!(text_start, TextStart::InlineLead) && start < src.len() as u64 && src[start as usize] == b'\\' {
start + 1
} else {
start
};
let mut chunk_start: u64 = start;
let mut stripped: Bytes = Bytes::new();
let text_end: u64 = loop {
if end >= src.len() as u64 || src[end as usize] == b'\n' {
st.pos = end;
break end;
}
if src[end as usize] == b'\\' {
let next: u64 = end + 1;
if next >= src.len() as u64 {
st.pos = src.len() as u64;
if st.posix {
return Err(make_error("incomplete command"));
}
if chunk_start == start {
return Ok(bytes_own(&src[start as usize..end as usize]));
}
rt::push_bytes(&mut stripped, &src[chunk_start as usize..end as usize]);
return Ok(stripped);
}
if src[next as usize] == b'\n' {
match par_break_at(&st.breaks, next) {
Some(BreakKind::Synthetic) => {
if st.posix {
return Err(make_error("incomplete command"));
}
rt::push_bytes(&mut stripped, &src[chunk_start as usize..end as usize]);
chunk_start = next;
},
Some(BreakKind::Physical) => {
// Keep physical `\<LF>` in this source's text while leaving `st.pos` on
// `'\n'` so `par_expect_end` accepts the next source's command.
st.pos = next;
break next + 1;
},
None => {},
}
}
end += 2;
} else {
end += 1;
}
};
let slice = if chunk_start == start {
&src[start as usize..text_end as usize]
} else {
rt::push_bytes(&mut stripped, &src[chunk_start as usize..text_end as usize]);
&stripped[..]
};
Ok(par_decode_gnu_bytes(slice, EscapedLf::Reject)?)
}

/// Read one `s` replacement or `y` operand up to its unescaped delimiter. Only `\<delim>` when
/// `delim != '&'` is unescaped here; every other escape, including `\&` and backslash-newline,
/// stays raw for the decoder (matching GNU sed 4.9, so `s&a&\c\&&` stays recursive).
/// Returns `.None` on a bare newline, an escaped newline ending a non-final `-e`/`-f` source, or
/// end of input before the closing delimiter.
pub(crate) fn par_scan_operand_bytes(src: &[u8], st: &mut ParState, delim: u8) -> Option<Vec<u8>> {
let mut out: Vec<u8> = Vec::new();
while st.pos < src.len() as u64 {
let c: u8 = src[st.pos as usize];
if c == b'\n' {
return None;
}
if c == delim {
st.pos += 1;
return Some(out);
}
if c == b'\\' {
st.pos += 1;
if st.pos >= src.len() as u64 {
return None;
}
let e: u8 = src[st.pos as usize];
if e == b'\n' && matches!(par_break_at(&st.breaks, st.pos), Some(_)) {
return None;
}
if e == delim && delim != b'&' {
out.push(delim);
} else {
out.push(b'\\');
out.push(e);
}
st.pos += 1;
} else {
out.push(c);
st.pos += 1;
}
}
None
}

/// Decode one already sliced operand or text block so escapes cannot cross its delimiter or end.
pub(crate) fn par_decode_gnu_bytes(raw: &[u8], escaped_lf: EscapedLf) -> Result<Vec<u8>, SedError> {
let mut out: Vec<u8> = Vec::new();
let mut i: u64 = 0;
while i < raw.len() as u64 {
let c: u8 = raw[i as usize];
if c != b'\\' {
out.push(c);
i += 1;
continue;
}
i += 1;
if i >= raw.len() as u64 {
break;
}
let esc: SedEscape = gnu_escape(raw, i, escaped_lf)?;
if esc.found {
out.push(esc.val);
i = esc.next;
} else {
out.push(raw[i as usize]);
i += 1;
}
}
Ok(out)
}

pub(crate) fn par_scan_y(src: &[u8], st: &mut ParState, delim: u8) -> Result<Vec<u8>, SedError> {
let Some(raw) = par_scan_operand_bytes(src, st, delim) else {
return Err(make_error("unterminated `y' command"));
};
par_decode_gnu_bytes(&raw, EscapedLf::Allow)
}

// ---------------------------------------------------------------------------
// s/// and y///
// ---------------------------------------------------------------------------
pub(crate) fn par_subst(src: &[u8], st: &mut ParState, dialect: RegexDialect) -> Result<Op, SedError> {
if st.pos >= src.len() as u64 || src[st.pos as usize] == b'\n' {
return Err(make_error("unterminated `s' command"));
}
let delim: u8 = src[st.pos as usize];
st.pos += 1;
let pat: Vec<u8> = par_scan_regex_bytes(src, st, delim, true)?;
let Some(raw) = par_scan_operand_bytes(src, st, delim) else {
return Err(make_error("unterminated `s' command"));
};
let mut parts: Vec<ReplPart> = Vec::new();
let mut lit: Vec<u8> = Vec::new();
let mut only_lit: bool = true;
let mut max_group: u8 = 0;
let mut pos: u64 = 0;
while pos < raw.len() as u64 {
let c: u8 = raw[pos as usize];
let mut part: Option<ReplPart> = None;
// When `delim == '&'`, `par_scan_operand_bytes` keeps `\&` escaped; no bare `&` occurs.
if c == b'&' {
part = Some(ReplPart::WholeMatch);
pos += 1;
} else if c == b'\\' {
pos += 1;
if pos >= raw.len() as u64 {
break;
}
let e: u8 = raw[pos as usize];
pos += 1;
if e == b'\n' {
lit.push(b'\n');
} else if e == b'0' {
part = Some(ReplPart::WholeMatch);
} else if e >= b'1' && e <= b'9' {
let idx: u8 = e - b'0';
if idx > max_group {
max_group = idx;
}
part = Some(ReplPart::Group(idx));
} else if e == b'u' && !st.posix {
part = Some(ReplPart::Case(CaseMod::UpperNext));
} else if e == b'l' && !st.posix {
part = Some(ReplPart::Case(CaseMod::LowerNext));
} else if e == b'U' && !st.posix {
part = Some(ReplPart::Case(CaseMod::UpperAll));
} else if e == b'L' && !st.posix {
part = Some(ReplPart::Case(CaseMod::LowerAll));
} else if e == b'E' && !st.posix {
part = Some(ReplPart::Case(CaseMod::EndCase));
} else {
let esc = gnu_escape(&raw, pos - 1, EscapedLf::Allow)?;
if esc.found {
lit.push(esc.val);
pos = esc.next;
} else {
lit.push(e);
}
}
} else {
lit.push(c);
pos += 1;
}
match part {
Some(p) => {
if !lit.is_empty() {
parts.push(ReplPart::Literal(lit));
lit = Vec::new();
}
only_lit = false;
parts.push(p);
},
None => {},
}
}
let plain: Bytes = if only_lit {
let tmp = rt::clone_vec(&lit);
tmp
} else {
Bytes::new()
};
if !lit.is_empty() {
parts.push(ReplPart::Literal(lit));
}
let mut global: bool = false;
let mut print: bool = false;
let mut icase: bool = false;
let mut multiline: bool = false;
let mut nth: u64 = 0;
let mut write_file: Option<WriteFileId> = None;
loop {
par_skip_blanks(src, st);
if st.pos >= src.len() as u64 {
break;
}
let f: u8 = src[st.pos as usize];
if f == b'g' {
if global {
return Err(make_error("multiple `g' options to `s' command"));
}
global = true;
st.pos += 1;
} else if f == b'p' {
if print {
return Err(make_error("multiple `p' options to `s' command"));
}
print = true;
st.pos += 1;
} else if f == b'i' || f == b'I' {
if st.posix {
return Err(make_error("unknown option to `s'"));
}
icase = true;
st.pos += 1;
} else if f == b'm' || f == b'M' {
if st.posix {
return Err(make_error("unknown option to `s'"));
}
multiline = true;
st.pos += 1;
} else if f.is_ascii_digit() {
if nth > 0 {
return Err(make_error("multiple number options to `s' command"));
}
let n: u64 = par_number(src, st);
if n == 0 {
return Err(make_error("number option to `s' command may not be zero"));
}
nth = n;
} else if f == b'w' {
st.pos += 1;
let name = st.scan_filename(src)?;
write_file = Some(WriteFileId { raw: intern_filename(&mut st.write_file_ids, name) });
break;
} else if f == b'\r' && st.pos + 1 < src.len() as u64 && src[(st.pos + 1) as usize] == b'\n' && !matches!(par_break_at(&st.breaks, st.pos + 1), Some(BreakKind::Synthetic)) {
// Leave the real '\n' for par_expect_end and par_skip_seps.
st.pos += 1;
break;
} else if f == b'\n' || f == b';' || f == b'}' || f == b'#' {
break;
} else {
return Err(make_error("unknown option to `s'"));
}
}
if pat.is_empty() && (icase || multiline) {
return Err(make_error("cannot specify modifiers on empty regexp"));
}
let re: Option<RegexId> = if !pat.is_empty() {
let flags: RegexFlags = RegexFlags { icase, multiline, null_data: st.null_data, posix: st.posix };
let cre: CompiledRegex = compile_sed_regex(&pat, dialect, flags)?;
if cre.num_groups < max_group {
return Err(make_error("invalid reference on `s' command's RHS"));
}
let id: RegexId = RegexId { raw: st.prog.regexes.len() as u64 as u32 };
st.prog.regexes.push(cre);
Some(id)
} else {
None
};
let sid: SubstId = SubstId { raw: st.prog.substs.len() as u64 as u32 };
st.prog.substs.push(SubstCmd { re, repl: parts, global, nth, print, write_file, icase, multiline, max_group, is_plain_literal: only_lit, plain_repl: plain });
Ok(Op::Subst(sid))
}

pub(crate) fn par_translit(src: &[u8], st: &mut ParState) -> Result<Op, SedError> {
if st.pos >= src.len() as u64 || src[st.pos as usize] == b'\n' {
return Err(make_error("unterminated `y' command"));
}
let delim: u8 = src[st.pos as usize];
st.pos += 1;
let from: Vec<u8> = par_scan_y(src, st, delim)?;
let to: Vec<u8> = par_scan_y(src, st, delim)?;
if from.len() != to.len() {
return Err(make_error("strings for `y' command are different lengths"));
}
let mut lut: [u8; 256] = [0u8; 256];
for i in 0..256u64 {
lut[i as usize] = i as u8;
}
for i in 0..from.len() as u64 {
lut[from[i as usize] as u64 as usize] = to[i as usize];
}
let lid: LutId = LutId { raw: st.prog.luts.len() as u64 as u32 };
st.prog.luts.push(lut);
Ok(Op::Translit(lid))
}

// ---------------------------------------------------------------------------
// Command dispatch
// ---------------------------------------------------------------------------
/// Whether `cmd` is a GNU-only command rejected under `--posix` / `POSIXLY_CORRECT`.
#[inline]
pub(crate) fn par_is_gnu_only_cmd(cmd: u8) -> bool {
cmd == b'Q' || cmd == b'T' || cmd == b'R' || cmd == b'W' || cmd == b'F' || cmd == b'z'
}

/// The command letter is at `st.pos`; addresses and `!` have already been consumed.
pub(crate) fn par_command(src: &[u8], st: &mut ParState, cmd: u8, dialect: RegexDialect, line_wrap: u64, addr: AddrRange) -> Result<Option<Op>, SedError> {
if st.posix && par_is_gnu_only_cmd(cmd) {
let cs: Str = par_byte_str(cmd);
return Err(make_error(&rt::text(&[&"unknown command: `", &cs, &"'"])));
}
if st.posix && matches!(addr.spec, AddrSpec::Range { .. }) && (cmd == b'a' || cmd == b'i' || cmd == b'r' || cmd == b'=') {
return Err(make_error("command only uses one address"));
}
st.pos += 1;
if cmd == b's' {
return Ok(Some(par_subst(src, st, dialect)?));
}
if cmd == b'y' {
return Ok(Some(par_translit(src, st)?));
}
if cmd == b'a' || cmd == b'i' || cmd == b'c' {
par_skip_blanks(src, st);
if st.pos >= src.len() as u64 || src[st.pos as usize] == b'\n' {
return Err(make_error("expected \\ after `a', `c' or `i'"));
}
let mut empty_bs: bool = false;
let mut text_start: TextStart = TextStart::Standard;
if src[st.pos as usize] == b'\\' {
st.pos += 1;
if st.pos >= src.len() as u64 {
empty_bs = true;
} else if src[st.pos as usize] == b'\n' {
if st.posix && matches!(par_break_at(&st.breaks, st.pos), Some(BreakKind::Synthetic)) {
return Err(make_error("incomplete command"));
}
st.pos += 1;
} else {
text_start = TextStart::InlineLead;
}
} else if st.posix {
return Err(make_error("expected \\ after `a', `c' or `i'"));
}
let text: Option<TextId> = if empty_bs {
None
} else {
let body: Bytes = par_scan_text(src, st, text_start)?;
let tid: TextId = TextId { raw: st.prog.texts.len() as u64 as u32 };
st.prog.texts.push(body);
Some(tid)
};
if cmd == b'a' {
return Ok(Some(Op::Append(text)));
}
if cmd == b'i' {
return Ok(Some(Op::Insert(text)));
}
return Ok(Some(Op::Change(text)));
}
if cmd == b'r' || cmd == b'R' || cmd == b'w' || cmd == b'W' {
let name = st.scan_filename(src)?;
if cmd == b'r' {
let path_id: ReadFileId = ReadFileId { raw: st.prog.read_files.len() as u64 as u32 };
st.prog.read_files.push(name);
return Ok(Some(Op::ReadFile(path_id)));
}
if cmd == b'R' {
let id = ReadLineFileId { raw: intern_filename(&mut st.read_line_file_ids, name) };
return Ok(Some(Op::ReadLine(id)));
}
let id = WriteFileId { raw: intern_filename(&mut st.write_file_ids, name) };
if cmd == b'w' {
return Ok(Some(Op::WriteFile(id)));
}
return Ok(Some(Op::WriteFirstLine(id)));
}
if cmd == b'b' || cmd == b't' || cmd == b'T' {
par_skip_blanks(src, st);
let lbl: Str = par_label(src, st);
let kind: ParJumpKind = if cmd == b'b' {
ParJumpKind::Branch
} else if cmd == b't' {
ParJumpKind::TestBranch
} else {
ParJumpKind::TestFailBranch
};
let at: u32 = par_emit(st, addr, par_branch_op(kind));
st.pending.push(ParPending { at, label: lbl, kind });
return Ok(None);
}
if cmd == b':' {
if !matches!(addr.spec, AddrSpec::Any) || addr.negated {
return Err(make_error(": doesn't want any addresses"));
}
par_skip_blanks(src, st);
let lbl: Str = par_label(src, st);
if lbl.is_empty() {
return Err(make_error("\":\" lacks a label"));
}
let target: u32 = st.prog.instrs.len() as u64 as u32;
st.labels.push(ParLabel { name: lbl, target });
return Ok(None);
}
if cmd == b'l' {
par_skip_blanks(src, st);
let mut width: u64 = line_wrap;
if st.pos < src.len() as u64 && src[st.pos as usize].is_ascii_digit() {
if st.posix {
return Err(make_error("extra characters after command"));
}
width = par_number(src, st);
}
return Ok(Some(Op::List(width)));
}
if cmd == b'q' || cmd == b'Q' {
if matches!(addr.spec, AddrSpec::Range { .. }) {
return Err(make_error("command only uses one address"));
}
par_skip_blanks(src, st);
let mut code: u8 = 0;
if st.pos < src.len() as u64 && src[st.pos as usize].is_ascii_digit() {
if st.posix {
return Err(make_error("extra characters after command"));
}
let n: u64 = par_number(src, st);
code = n as u8;
}
if cmd == b'q' {
return Ok(Some(Op::Quit(code)));
}
return Ok(Some(Op::QuitSilent(code)));
}
if cmd == b'd' {
return Ok(Some(Op::Delete));
}
if cmd == b'D' {
return Ok(Some(Op::DeleteFirstLine));
}
if cmd == b'p' {
return Ok(Some(Op::Print));
}
if cmd == b'P' {
return Ok(Some(Op::PrintFirstLine));
}
if cmd == b'n' {
return Ok(Some(Op::Next));
}
if cmd == b'N' {
return Ok(Some(Op::NextAppend));
}
if cmd == b'h' {
return Ok(Some(Op::HoldCopy));
}
if cmd == b'H' {
return Ok(Some(Op::HoldAppend));
}
if cmd == b'g' {
return Ok(Some(Op::GetCopy));
}
if cmd == b'G' {
return Ok(Some(Op::GetAppend));
}
if cmd == b'x' {
return Ok(Some(Op::Exchange));
}
if cmd == b'=' {
return Ok(Some(Op::LineNum));
}
if cmd == b'F' {
return Ok(Some(Op::FileName));
}
if cmd == b'z' {
return Ok(Some(Op::ClearPS));
}
let cs: Str = par_byte_str(cmd);
Err(make_error(&rt::text(&[&"unknown command: `", &cs, &"'"])))
}

// ---------------------------------------------------------------------------
// Finalization
// ---------------------------------------------------------------------------
pub(crate) fn par_resolve_jumps(st: &mut ParState) -> Result<(), SedError> {
let end_target: u32 = st.prog.instrs.len() as u64 as u32;
// GNU sed 4.9 prepends both labels and pending jumps (in both default and `--posix` modes),
// so duplicate labels resolve to the last definition and multiple undefined jumps report the
// last missing label (e.g. `b foo bar` reports `ar`).
let use_map: bool = st.labels.len() > 8 && st.pending.len() > 8;
let mut label_map: Map<Str, u32> = rt::Map::new();
if use_map {
// Insert in forward order so the last duplicate label wins, matching the backward scan.
for j in 0..st.labels.len() as u64 {
label_map.insert(st.labels[j as usize].name.clone(), st.labels[j as usize].target);
}
}
let mut i: u64 = st.pending.len() as u64;
while i > 0 {
i -= 1;
let at: u64 = st.pending[i as usize].at as u64;
let kind: ParJumpKind = st.pending[i as usize].kind;
let numbered: bool = !st.pending[i as usize].label.is_empty();
let mut target: u32 = end_target;
if numbered {
let mut found: bool = false;
if use_map {
if let Some(t) = label_map.get_cloned(&st.pending[i as usize].label) {
target = t;
found = true;
}
} else {
let mut j: u64 = st.labels.len() as u64;
while j > 0 {
j -= 1;
if st.labels[j as usize].name == st.pending[i as usize].label {
target = st.labels[j as usize].target;
found = true;
break;
}
}
}
if !found {
return Err(make_error_code(&rt::text(&[&"can't find label for jump to `", &st.pending[i as usize].label, &"'"]), 4));
}
}
match kind {
ParJumpKind::Branch => {
st.prog.instrs[at as usize].op = Op::Branch(target);
},
ParJumpKind::TestBranch => {
st.prog.instrs[at as usize].op = Op::TestBranch(target);
},
ParJumpKind::TestFailBranch => {
st.prog.instrs[at as usize].op = Op::TestFailBranch(target);
},
}
}
Ok(())
}

pub(crate) fn par_parse_script(src: &[u8], st: &mut ParState, dialect: RegexDialect, line_wrap: u64) -> Result<(), SedError> {
loop {
par_skip_seps(src, st);
if st.pos >= src.len() as u64 {
break;
}
let mut addr: AddrRange = par_addr_range(src, st, dialect)?;
par_skip_blanks(src, st);
if st.pos < src.len() as u64 && src[st.pos as usize] == b'!' {
addr.negated = true;
st.pos += 1;
par_skip_blanks(src, st);
if st.pos < src.len() as u64 && src[st.pos as usize] == b'!' {
return Err(make_error("multiple `!'s"));
}
}
if st.pos >= src.len() as u64 {
return Err(make_error("missing command"));
}
let cmd: u8 = src[st.pos as usize];
if cmd == b'#' {
return Err(make_error("comments don't accept any addresses"));
}
if cmd == b'{' {
st.pos += 1;
let at: u32 = par_emit(st, addr, Op::JumpIfNo(0));
st.blocks.push(at);
} else if cmd == b'}' {
st.pos += 1;
if !matches!(addr.spec, AddrSpec::Any) || addr.negated {
return Err(make_error("unexpected `}'"));
}
if st.blocks.is_empty() {
return Err(make_error("unexpected `}'"));
}
let last: u64 = st.blocks.len() as u64 - 1;
let at: u32 = st.blocks[last as usize];
st.blocks.truncate(last as usize);
let target: u32 = st.prog.instrs.len() as u64 as u32;
st.prog.instrs[at as u64 as usize].op = Op::JumpIfNo(target);
par_expect_end(src, st)?;
} else {
let op: Option<Op> = par_command(src, st, cmd, dialect, line_wrap, addr)?;
match op {
Some(instr) => {
let _ = par_emit(st, addr, instr);
par_expect_end(src, st)?;
},
// `b`, `t`, `T`, and `:` intentionally skip `par_expect_end`: in GNU sed 4.9 (both
// default and `--posix`), a label ends at whitespace, `;`, `\n`, `}`, or `#`, and
// the next non-blank token starts a new command (e.g. `:lbl p`, `:a s/x//;ta`, and
// `:foo;q;b foo bar` reads `bar` as `b ar`). `{:lbl}p` still fails on `}` above.
None => {},
}
}
}
if !st.blocks.is_empty() {
return Err(make_error("unmatched `{'"));
};
Ok(())
}

pub(crate) fn parse_program(script_bytes: &[u8], breaks: Vec<SourceBreak>, cfg: &CliConfig) -> Result<Program, SedError> {
let mut initial: Program = empty_program(cfg.quiet);
if script_bytes.len() >= 2 && script_bytes[0] == b'#' && script_bytes[1] == b'n' {
initial.quiet = true;
}
let mut st0: ParState = ParState { pos: 0, prog: initial, labels: Vec::new(), pending: Vec::new(), blocks: Vec::new(), posix: cfg.posix, null_data: matches!(cfg.sep, LineSep::Nul), breaks, write_file_ids: rt::Map::new(), read_line_file_ids: rt::Map::new() };
par_parse_script(script_bytes, &mut st0, cfg.dialect, cfg.line_wrap)?;
par_resolve_jumps(&mut st0)?;
let ParState { mut prog, write_file_ids, read_line_file_ids, .. } = st0;
prog.write_files = into_interned_paths(write_file_ids);
prog.read_line_files = into_interned_paths(read_line_file_ids);
let plan: FastPlan = analyze_fast_plan(&prog, cfg);
prog.fast_plan = plan;
Ok(prog)
}
