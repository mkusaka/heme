//! `apps/bsed/bre/compile.blood`.
use crate::*;

// ---------------------------------------------------------------------------------------------
// `[class]+` and pivot-pair fast-path detectors
// ---------------------------------------------------------------------------------------------
pub(crate) fn table_eq(a: &[u8], b: &[u8]) -> bool {
if a.len() != b.len() {
return false;
}
let mut i: u64 = 0;
while i < a.len() as u64 {
if a[i as usize] != b[i as usize] {
return false;
}
i = i + 1;
}
true
}

/// The member bytes a table selects, when they are one non-empty contiguous interval
/// (`[0-9]` is `48..=57`, `[a-zA-Z0-9]` is not). The flag is false, and the bounds zero, for any
/// other shape.
pub(crate) fn detect_contiguous_range(table: [u8; 256]) -> (bool, u8, u8) {
let mut lo: u64 = 0;
while lo < 256 && table[lo as usize] == 0 {
lo = lo + 1;
}
if lo >= 256 {
return (false, 0, 0);
}
let mut hi: u64 = lo;
while hi + 1 < 256 && table[(hi + 1) as usize] != 0 {
hi = hi + 1;
}
let mut k: u64 = hi + 1;
while k < 256 {
if table[k as usize] != 0 {
return (false, 0, 0);
}
k = k + 1;
}
(true, lo as u8, hi as u8)
}

impl RegexFlags {
pub(crate) fn is_class_plus(self, suffix: &[u8], dialect: RegexDialect) -> bool {
match dialect {
RegexDialect::Bre => !self.posix && rt::bytes::eq(suffix, b"\\+"),
RegexDialect::Ere => rt::bytes::eq(suffix, b"+"),
}
}
}

/// Recognise one (optionally parenthesised) bracket expression plus `+` (BRE: `\+`) or `C C*`.
pub(crate) fn detect_class_plus(raw: &[u8], dialect: RegexDialect, flags: RegexFlags) -> BreClassPlus {
let mut found: BreClassPlus = BreClassPlus { has: false, table: [0u8; 256] };
let bre: bool = matches!(dialect, RegexDialect::Bre);
let inner = if bre && raw.len() >= 4 && raw[0] == b'\\' && raw[1] == b'(' && raw[raw.len() - 2] == b'\\' && raw[raw.len() - 1] == b')' {
&raw[2..raw.len() - 2]
} else if !bre && raw.len() >= 2 && raw[0] == b'(' && raw[raw.len() - 1] == b')' {
&raw[1..raw.len() - 1]
} else {
raw
};
if inner.is_empty() || inner[0] != b'[' {
return found;
}
let br: BreBracket = parse_bracket(inner, 0, flags).unwrap_or_else(|_| empty_bracket());
if br.end == 0 {
return found;
}
if flags.is_class_plus(&inner[br.end as usize..], dialect) {
found.has = true;
} else if br.end < inner.len() as u64 && inner[br.end as usize] == b'[' {
let br2: BreBracket = parse_bracket(inner, br.end, flags).unwrap_or_else(|_| empty_bracket());
if br2.end > br.end && br2.end + 1 == inner.len() as u64 && inner[br2.end as usize] == b'*' && table_eq(&br.table, &br2.table) {
found.has = true;
}
}
if found.has {
found.table = br.table;
}
found
}

/// Recognizes `^[class]*`/`+` (1/2) or `[class]*$`/`+$` (3/4) when non-multiline.
pub(crate) fn detect_anchored_class(raw: &[u8], dialect: RegexDialect, flags: RegexFlags) -> (u8, Vec<u8>) {
if raw.len() < 3 {
return (0, Vec::new());
}
let at_end: bool = raw[0] == b'[' && raw[raw.len() - 1] == b'$';
if !at_end && !(raw[0] == b'^' && raw[1] == b'[') {
return (0, Vec::new());
}
let br: BreBracket = parse_bracket(raw, if at_end {
0
} else {
1
}, flags).unwrap_or_else(|_| empty_bracket());
if br.end == 0 {
return (0, Vec::new());
}
let end = if at_end {
raw.len() as u64 - 1
} else {
raw.len() as u64
};
let suffix = &raw[br.end as usize..end as usize];
let qk: u8 = if rt::bytes::eq(suffix, b"*") {
1
} else if flags.is_class_plus(suffix, dialect) {
2
} else {
return (0, Vec::new());
};
(if at_end {
qk + 2
} else {
qk
}, (0u64..256).map(|i| br.table[i as usize]).collect::<Vec<_>>())
}

/// Whether `b` stands for itself unescaped in a compiled pattern, so it can serve as a pivot.
pub(crate) fn pivot_byte_ok(b: u8) -> bool {
if b < b' ' || b == 127 || b >= 128 {
return false;
}
!pivot_escape_ok(b)
}

/// Whether a backslash before `b` makes it literal, so an escaped `b` in the pattern is the byte
/// `b`. These are exactly the metacharacters `pkg/regex` must escape to emit a literal byte.
pub(crate) fn pivot_escape_ok(b: u8) -> bool {
b == b'.' || b == b'\\' || b == b'^' || b == b'$' || b == b'*' || b == b'+' || b == b'?' || b == b'(' || b == b')' || b == b'[' || b == b']' || b == b'{' || b == b'}' || b == b'|'
}

/// The pivot byte spelled at `i` and the index just past it, when it is one plain literal byte.
/// In BRE the escaped forms of `( ) | { + ?` are operators, so they pivot nothing.
pub(crate) fn pivot_at(raw: &[u8], i: u64, bre: bool) -> (bool, u8, u64) {
if i >= raw.len() as u64 {
return (false, 0, i);
}
if raw[i as usize] != b'\\' {
if !pivot_byte_ok(raw[i as usize]) {
return (false, 0, i);
}
return (true, raw[i as usize], i + 1);
}
if i + 1 >= raw.len() as u64 {
return (false, 0, i);
}
let c: u8 = raw[(i + 1) as usize];
if bre && (c == b'(' || c == b')' || c == b'|' || c == b'{' || c == b'+' || c == b'?') {
return (false, 0, i);
}
if !pivot_escape_ok(c) {
return (false, 0, i);
}
(true, c, i + 2)
}

/// Recognise `[(]<class>+[)] <pivot> [(]<class>+[)]` in either dialect, with the capture
/// parentheses on each side optional.
///
/// The pivot must be one literal byte that neither class contains. Then every match holds exactly
/// one pivot, each side is the maximal run of its class beside it, and POSIX leftmost-longest is
/// decided by a single byte scan per match.
pub(crate) fn detect_pivot_pair(raw: &[u8], dialect: RegexDialect, flags: RegexFlags) -> BrePivotPair {
let mut found: BrePivotPair = BrePivotPair { has: false, pivot: 0, left_table: [0u8; 256], right_table: [0u8; 256], left_group: 0, right_group: 0 };
let bre: bool = match dialect {
RegexDialect::Bre => true,
RegexDialect::Ere => false,
};
let mut i: u64 = 0;
let mut left_group: u8 = 0;
if i < raw.len() as u64 {
if bre && i + 1 < raw.len() as u64 && raw[i as usize] == b'\\' && raw[(i + 1) as usize] == b'(' {
left_group = 1;
i = i + 2;
} else if !bre && raw[i as usize] == b'(' {
left_group = 1;
i = i + 1;
}
}
if i >= raw.len() as u64 || raw[i as usize] != b'[' {
return found;
}
let left: BreBracket = parse_bracket(raw, i, flags).unwrap_or_else(|_| empty_bracket());
if left.end == 0 {
return found;
}
i = left.end;
let width: u64 = if bre {
2
} else {
1
};
if i + width > raw.len() as u64 || !flags.is_class_plus(&raw[i as usize..(i + width) as usize], dialect) {
return found;
}
i += width;
if left_group > 0 {
if bre {
if i + 1 >= raw.len() as u64 || raw[i as usize] != b'\\' || raw[(i + 1) as usize] != b')' {
return found;
}
i = i + 2;
} else {
if i >= raw.len() as u64 || raw[i as usize] != b')' {
return found;
}
i = i + 1;
}
}
let (has_pivot, pivot, after_pivot) = pivot_at(raw, i, bre);
if !has_pivot {
return found;
}
i = after_pivot;
let mut right_group: u8 = 0;
if i < raw.len() as u64 {
if bre && i + 1 < raw.len() as u64 && raw[i as usize] == b'\\' && raw[(i + 1) as usize] == b'(' {
right_group = 1;
i = i + 2;
} else if !bre && raw[i as usize] == b'(' {
right_group = 1;
i = i + 1;
}
}
if i >= raw.len() as u64 || raw[i as usize] != b'[' {
return found;
}
let right: BreBracket = parse_bracket(raw, i, flags).unwrap_or_else(|_| empty_bracket());
if right.end == 0 {
return found;
}
i = right.end;
if i + width > raw.len() as u64 || !flags.is_class_plus(&raw[i as usize..(i + width) as usize], dialect) {
return found;
}
i += width;
if right_group > 0 {
if bre {
if i + 1 >= raw.len() as u64 || raw[i as usize] != b'\\' || raw[(i + 1) as usize] != b')' {
return found;
}
i = i + 2;
} else {
if i >= raw.len() as u64 || raw[i as usize] != b')' {
return found;
}
i = i + 1;
}
}
if i != raw.len() as u64 {
return found;
}
// Soundness: the pivot belongs to neither class, so a match holds exactly one of it.
if left.table[pivot as u64 as usize] != 0 || right.table[pivot as u64 as usize] != 0 {
return found;
}
found.has = true;
found.pivot = pivot;
found.left_table = left.table;
found.right_table = right.table;
// Groups are numbered in reading order: a grouped right side is 1 or, after a grouped left
// side, 2.
let mut right_slot: u8 = right_group;
if left_group > 0 && right_group > 0 {
right_slot = 2;
}
found.left_group = left_group;
found.right_group = right_slot;
found
}

// ---------------------------------------------------------------------------------------------
// Compilation
// ---------------------------------------------------------------------------------------------
pub(crate) fn is_plain_ascii_lit(b: u8) -> bool {
b >= 1 && b <= b'~' && b != b'\\' && b != b'.' && b != b'^' && b != b'$' && b != b'*' && b != b'+' && b != b'?' && b != b'(' && b != b')' && b != b'[' && b != b']' && b != b'{' && b != b'}' && b != b'|'
}

/// Index past the closing `]` of the bracket expression at `open`, or `0` if invalid/rejected.
pub(crate) fn skip_ere_class(pat: &[u8], open: u64, allow_posix: bool) -> u64 {
let mut i: u64 = open + 1;
if i < pat.len() as u64 && pat[i as usize] == b'^' {
i = i + 1;
}
let mut first: bool = true;
while i < pat.len() as u64 {
let b: u8 = pat[i as usize];
if b == b'\\' {
if i + 1 >= pat.len() as u64 {
return 0;
}
i = i + 2;
first = false;
continue;
}
if b == b'[' {
if !allow_posix || i + 1 >= pat.len() as u64 || pat[(i + 1) as usize] != b':' {
return 0;
}
let mut j: u64 = i + 2;
while j + 1 < pat.len() as u64 && !(pat[j as usize] == b':' && pat[(j + 1) as usize] == b']') {
j = j + 1;
}
if j + 1 >= pat.len() as u64 {
return 0;
}
i = j + 2;
first = false;
continue;
}
if b == b']' && !first {
return i + 1;
}
i = i + 1;
first = false;
}
0
}

/// Recognizes `FixedLit(BODY)FixedLit` with one unquantified capturing group and no nested groups,
/// returning `(pre, suf)` so group 1 is `[lo + pre, hi - suf]`.
pub(crate) fn detect_fixed_single_cap(pat: &[u8]) -> Option<(u64, u64)> {
let mut i: u64 = 0;
while i < pat.len() as u64 && pat[i as usize] != b'(' {
if !is_plain_ascii_lit(pat[i as usize]) {
return None;
}
i = i + 1;
}
if i >= pat.len() as u64 {
return None;
}
let pre: u64 = i;
i = i + 1;
if i >= pat.len() as u64 || pat[i as usize] == b'?' {
return None;
}
let mut found_close: bool = false;
while i < pat.len() as u64 {
let b: u8 = pat[i as usize];
if b == b'\\' {
if i + 1 >= pat.len() as u64 {
return None;
}
i = i + 2;
continue;
}
if b == b'[' {
let next: u64 = skip_ere_class(pat, i, false);
if next == 0 {
return None;
}
i = next;
continue;
}
if b == b'(' {
return None;
}
if b == b')' {
found_close = true;
i = i + 1;
break;
}
i = i + 1;
}
if !found_close {
return None;
}
let suf_start: u64 = i;
while i < pat.len() as u64 {
if !is_plain_ascii_lit(pat[i as usize]) {
return None;
}
i = i + 1;
}
Some((pre, pat.len() as u64 - suf_start))
}

pub(crate) fn push_regex_flags(out: &mut Str, flags: RegexFlags, lf_multiline: bool, nul_multiline: bool) {
out.push_str("(?");
if lf_multiline {
out.push_str("m");
} else if !flags.multiline {
out.push_str("s");
}
if flags.icase {
out.push_str("i");
}
if nul_multiline {
out.push_str("-msu)");
} else {
out.push_str("-u)");
}
}

/// Compile a raw sed pattern into the cheapest exact engine.
///
/// Non-multiline patterns carry `(?s-u)` (dot matches LF); LF-multiline carries `(?m-u)`;
/// NUL-multiline (`-z` with `m`/`M`) carries `(?-msu)` because callers split on NUL so `^`/`$`
/// anchor to NUL boundaries while `.` and `[^...]` still exclude LF (matching `LC_ALL=C gsed 4.9`).
/// Backreferences force the PCRE engine; otherwise the pattern builds a `Matcher` (flat DFA) plus a `Pike` for captures.
pub(crate) fn compile_sed_regex(raw_pat: &[u8], dialect: RegexDialect, flags: RegexFlags) -> Result<CompiledRegex, SedError> {
let nul_multiline: bool = flags.multiline && flags.null_data;
let lf_multiline: bool = flags.multiline && !flags.null_data;
// A bare `^` or `$` outside multiline mode matches at exactly one offset of a line.
if !flags.multiline && raw_pat.len() == 1 && raw_pat[0] == b'^' {
return Ok(CompiledRegex { engine: RegexEngine::AnchorStart, num_groups: 0, has_captures: false, icase: flags.icase, multiline: flags.multiline, anchored_start: true, anchored_end: false, prefilter_lit: Bytes::new(), nul_multiline: false, cap1_wrap: None, exact_prefix_lit: false, trim_mode: 0, trim_table: Vec::new(), pfx_class_lo: 1, pfx_class_hi: 0 });
}
if !flags.multiline && raw_pat.len() == 1 && raw_pat[0] == b'$' {
return Ok(CompiledRegex { engine: RegexEngine::AnchorEnd, num_groups: 0, has_captures: false, icase: flags.icase, multiline: flags.multiline, anchored_start: false, anchored_end: true, prefilter_lit: Bytes::new(), nul_multiline: false, cap1_wrap: None, exact_prefix_lit: false, trim_mode: 0, trim_table: Vec::new(), pfx_class_lo: 1, pfx_class_hi: 0 });
}
if let Some(needle) = probe_literal(raw_pat, dialect) {
// Under `-z` multiline, matching splits on NUL so a raw-NUL literal never matches;
// skipping `.Literal` keeps literal fast paths (`PairJoin`, `LinearPipeline`) sound.
if !nul_multiline || rt::bytes::find_byte(&needle, 0, needle.len() as u64, 0) == needle.len() as u64 {
let mut prefilter: Bytes = Bytes::new();
// hand: clone until `prefilter_lit` can borrow the engine's needle.
if !flags.icase {
prefilter = rt::clone_vec(&needle);
}
return Ok(CompiledRegex { engine: RegexEngine::Literal { needle, icase: flags.icase }, num_groups: 0, has_captures: false, icase: flags.icase, multiline: flags.multiline, nul_multiline, anchored_start: false, anchored_end: false, prefilter_lit: prefilter, cap1_wrap: None, exact_prefix_lit: false, trim_mode: 0, trim_table: Vec::new(), pfx_class_lo: 1, pfx_class_hi: 0 });
}
}
let first: BreTranslated = translate_sed_regex(raw_pat, dialect, false, flags)?;
let tr_own__;
let tr: &BreTranslated = if first.has_backref {
tr_own__ = translate_sed_regex(raw_pat, dialect, true, flags)?;
&tr_own__
} else {
&first
};
if tr.has_backref {
let mut pat: Str = Str::lit("(?-u)");
let body: Str = match rt::bytes::bytes_::to_str_ascii(&tr.ere) { Ok(v) => v, Err(Malformed { .. }) => return Err(make_error("Invalid regular expression")), };
pat.push_str(&body);
let opts: heme_regex::PcreOptions = heme_regex::PcreOptions { case_insensitive: flags.icase, multi_line: lf_multiline, dot_all: !flags.multiline, crlf: false, need_captures: true };
let matcher: heme_regex::PcreMatcher = match heme_regex::compile_pcre_with(&pat, opts) { Ok(v) => v, Err(heme_regex::Refused { .. }) => return Err(make_error("Invalid regular expression")), };
return Ok(CompiledRegex { engine: RegexEngine::Pcre { matcher, icase: flags.icase, multiline: flags.multiline }, num_groups: tr.groups, has_captures: tr.groups > 0, icase: flags.icase, multiline: flags.multiline, nul_multiline, anchored_start: false, anchored_end: tr.anchored_end, prefilter_lit: Bytes::new(), cap1_wrap: None, exact_prefix_lit: false, trim_mode: 0, trim_table: Vec::new(), pfx_class_lo: 1, pfx_class_hi: 0 });
}
let mut pat: Str = Str::new();
push_regex_flags(&mut pat, flags, lf_multiline, nul_multiline);
let body: Str = match rt::bytes::bytes_::to_str_ascii(&tr.ere) { Ok(v) => v, Err(Malformed { .. }) => return Err(make_error("Invalid regular expression")), };
pat.push_str(&body);
let parsed: heme_regex::Parsed = match heme_regex::parse_runtime(&pat) { Ok(v) => v, Err(heme_regex::Refused { .. }) => return Err(make_error("Invalid regular expression")), };
let info: heme_regex::PatternInfo = parsed.info();
let matcher: heme_regex::Matcher = match heme_regex::Matcher::from_parsed(&parsed, heme_regex::CompileOptions { budget: heme_regex::BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: heme_regex::Dialect::Default }) { Ok(v) => v, Err(heme_regex::Refused { .. }) => return Err(make_error("Invalid regular expression")), };
let pike: heme_regex::Pike = match heme_regex::pike_from_parsed(&parsed) { Ok(v) => v, Err(heme_regex::Refused { .. }) => return Err(make_error("Invalid regular expression")), };
let mut prefilter: Bytes = Bytes::new();
if !flags.icase {
if info.lead_literals.len() == 1 {
let lead: Str = info.lead_literals.get(0).cloned().ok_or(NotFound {}).unwrap_or_default();
if !lead.is_empty() {
rt::push_bytes(&mut prefilter, lead.as_bytes());
}
}
if prefilter.is_empty() {
match matcher.prefilter() {
heme_regex::Prefilter::Byte { anchor, has_after, .. } => {
if !has_after && !anchor.fold {
rt::push_byte(&mut prefilter, anchor.b);
}
},
heme_regex::Prefilter::Pair { first: head, .. } => {
if !head.fold {
rt::push_byte(&mut prefilter, head.b);
}
},
heme_regex::Prefilter::None => {},
}
}
}
let plus: BreClassPlus = detect_class_plus(raw_pat, dialect, flags);
if plus.has && !flags.icase && tr.groups <= 1 {
let (is_range, range_lo, range_hi) = detect_contiguous_range(plus.table);
return Ok(CompiledRegex { engine: RegexEngine::ByteClassPlus { table: plus.table, is_range, range_lo, range_hi, matcher, pike }, num_groups: tr.groups, has_captures: tr.groups > 0, icase: flags.icase, multiline: flags.multiline, nul_multiline, anchored_start: false, anchored_end: tr.anchored_end, prefilter_lit: prefilter, cap1_wrap: None, exact_prefix_lit: false, trim_mode: 0, trim_table: Vec::new(), pfx_class_lo: 1, pfx_class_hi: 0 });
}
let pair: BrePivotPair = detect_pivot_pair(raw_pat, dialect, flags);
let mut pair_groups: u8 = 0;
if pair.left_group > 0 {
pair_groups = pair_groups + 1;
}
if pair.right_group > 0 {
pair_groups = pair_groups + 1;
}
if pair.has && !flags.icase && !flags.multiline && tr.groups == pair_groups {
let mut pivot_prefilter: Bytes = Bytes::new();
rt::push_byte(&mut pivot_prefilter, pair.pivot);
return Ok(CompiledRegex { engine: RegexEngine::PivotPair { pivot: pair.pivot, left_table: pair.left_table, right_table: pair.right_table, left_group: pair.left_group, right_group: pair.right_group, matcher, pike }, num_groups: pair_groups, has_captures: pair_groups > 0, icase: flags.icase, multiline: flags.multiline, anchored_start: false, anchored_end: tr.anchored_end, prefilter_lit: pivot_prefilter, nul_multiline: false, cap1_wrap: None, exact_prefix_lit: false, trim_mode: 0, trim_table: Vec::new(), pfx_class_lo: 1, pfx_class_hi: 0 });
}
// When the regex has capture groups, also compile an end-anchored Pike twin `(?:...)z` so
// POSIX leftmost-longest DFA matches whose alternation arm differs from leftmost-first Pike
// (e.g. `(a|ab)` on `ab`) still resolve every capture group against the exact DFA span.
let pike_end: Option<heme_regex::Pike> = if tr.groups > 0 {
let mut end_pat: Str = Str::new();
push_regex_flags(&mut end_pat, flags, lf_multiline, nul_multiline);
end_pat.push_str("(?:");
end_pat.push_str(&body);
end_pat.push_str(")\\z");
match 'try_10: {
let end_parsed: heme_regex::Parsed = match heme_regex::parse_runtime(&end_pat) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok(Some(match heme_regex::pike_from_parsed(&end_parsed) { Ok(v) => v, Err(e) => break 'try_10 Err(e) }))
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => None, }
} else {
None
};
let anchored_start: bool = info.anchored_start;
let ere_view = &tr.ere[..];
let mut exact_prefix_lit: bool = false;
if !flags.multiline && !flags.icase && raw_pat.len() >= 2 && raw_pat[0] == b'^' {
if let Some(plit) = probe_literal(&raw_pat[1..raw_pat.len()], dialect) {
if !plit.is_empty() {
prefilter = plit;
exact_prefix_lit = true;
}
}
}
let cap1_wrap: Option<(u64, u64)> = if !flags.icase && tr.groups == 1 {
detect_fixed_single_cap(ere_view)
} else {
None
};
let (trim_mode, trim_table): (u8, Vec<u8>) = if !flags.icase && !flags.multiline {
detect_anchored_class(raw_pat, dialect, flags)
} else {
(0, Vec::new())
};
let mut pfx_class_lo: u8 = 1;
let mut pfx_class_hi: u8 = 0;
let plen: u64 = prefilter.len() as u64;
if !flags.icase && !flags.multiline && !anchored_start && !tr.anchored_end && tr.groups <= 1 && plen > 0 && raw_pat.len() as u64 > plen && rt::bytes::eq(&raw_pat[..plen as usize], &prefilter) {
let mut plain_ok: bool = true;
let mut pi: u64 = 0;
while pi < plen {
if !is_plain_ascii_lit(raw_pat[pi as usize]) {
plain_ok = false;
break;
}
pi += 1;
}
if plain_ok {
let tp: BreClassPlus = detect_class_plus(&raw_pat[plen as usize..raw_pat.len()], dialect, flags);
if tp.has {
let (ir, rlo, rhi) = detect_contiguous_range(tp.table);
if ir {
pfx_class_lo = rlo;
pfx_class_hi = rhi;
}
}
}
}
Ok(CompiledRegex { engine: RegexEngine::Dfa { matcher, pike, pike_end, anchored_start, icase: flags.icase, multiline: flags.multiline }, num_groups: tr.groups, has_captures: tr.groups > 0, icase: flags.icase, multiline: flags.multiline, nul_multiline, anchored_start, anchored_end: tr.anchored_end, prefilter_lit: prefilter, cap1_wrap, exact_prefix_lit, trim_mode, trim_table, pfx_class_lo, pfx_class_hi })
}
