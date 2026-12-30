//! `apps/bsed/bre/match.blood`.
use crate::*;

// ---------------------------------------------------------------------------------------------
// Searching
// ---------------------------------------------------------------------------------------------
/// First literal occurrence at or after `from`, ASCII-case-folded, or `hay.len + 1` when absent.
pub(crate) fn find_literal_icase(hay: &[u8], from: u64, needle: &[u8]) -> u64 {
let n: u64 = needle.len() as u64;
if n == 0 {
return from;
}
if from > hay.len() as u64 || n > hay.len() as u64 - from {
return hay.len() as u64 + 1;
}
let limit: u64 = hay.len() as u64 - n + 1;
let lo0: u8 = needle[0].to_ascii_lowercase();
let hi0: u8 = if lo0 >= 97 && lo0 <= 122 {
lo0 - 32
} else {
lo0
};
if n == 1 {
let pos: u64 = if lo0 == hi0 {
rt::bytes::find_byte(hay, from, hay.len() as u64, lo0)
} else {
rt::bytes::find_byte2(hay, from, hay.len() as u64, lo0, hi0)
};
return if pos >= hay.len() as u64 {
hay.len() as u64 + 1
} else {
pos
};
}
let lo_last: u8 = needle[(n - 1) as usize].to_ascii_lowercase();
let hi_last: u8 = if lo_last >= 97 && lo_last <= 122 {
lo_last - 32
} else {
lo_last
};
let mut i: u64 = from;
let mut misses: u64 = 0;
while i < limit {
let pos: u64 = if lo0 == hi0 {
rt::bytes::find_byte(hay, i, limit, lo0)
} else {
rt::bytes::find_byte2(hay, i, limit, lo0, hi0)
};
if pos >= limit {
return hay.len() as u64 + 1;
}
let last: u8 = hay[(pos + n - 1) as usize];
if last == lo_last || last == hi_last {
let same: bool = 'find_2: { for k in 1u64..(n - 1) {
if hay[(pos + k) as usize].to_ascii_lowercase() != needle[k as usize].to_ascii_lowercase() {
break 'find_2 false;
}
}
true
 };
if same {
return pos;
}
if n > 16 {
misses = misses + 1;
if misses >= 8 {
return find_literal_icase_kmp(hay, pos + 1, needle);
}
}
}
i = pos + 1;
}
hay.len() as u64 + 1
}

pub(crate) fn find_literal_icase_kmp(hay: &[u8], from: u64, needle: &[u8]) -> u64 {
let n: u64 = needle.len() as u64;
if from > hay.len() as u64 || n > hay.len() as u64 - from {
return hay.len() as u64 + 1;
}
let mut pat: Vec<u8> = Vec::new();
buf_reserve(&mut pat, n);
for idx in 0u64..n {
pat.push(needle[idx as usize].to_ascii_lowercase());
}
let mut pi: Vec<u64> = vec![0; n as usize];
let mut k: u64 = 0;
for idx in 1u64..n {
let pb: u8 = pat[idx as usize];
while k > 0 && pb != pat[k as usize] {
k = pi[(k - 1) as usize];
}
if pb == pat[k as usize] {
k = k + 1;
}
pi[idx as usize] = k;
}
let mut j: u64 = 0;
for idx in from..hay.len() as u64 {
let hb: u8 = hay[idx as usize].to_ascii_lowercase();
while j > 0 && hb != pat[j as usize] {
j = pi[(j - 1) as usize];
}
if hb == pat[j as usize] {
j = j + 1;
}
if j == n {
return idx + 1 - n;
}
}
hay.len() as u64 + 1
}

pub(crate) fn literal_find_at(needle: &[u8], icase: bool, hay: &[u8], from: u64) -> Option<heme_regex::Span> {
if from > hay.len() as u64 {
return None;
}
let n: u64 = needle.len() as u64;
if icase {
let pos: u64 = find_literal_icase(hay, from, needle);
if pos > hay.len() as u64 {
None
} else {
Some(heme_regex::Span { lo: pos, hi: pos + n })
}
} else if n == 0 {
Some(heme_regex::Span { lo: from, hi: from })
} else {
let pos: u64 = rt::bytes::find(hay, from, hay.len() as u64, needle);
if pos >= hay.len() as u64 {
None
} else {
Some(heme_regex::Span { lo: pos, hi: pos + n })
}
}
}

pub(crate) fn pfx_class_find(hay: &[u8], from: u64, pv: &[u8], lo: u8, hi: u8) -> Option<heme_regex::Span> {
let mut s: u64 = from;
while (s + pv.len() as u64) < hay.len() as u64 {
let h: u64 = rt::bytes::find(hay, s, hay.len() as u64, pv);
let mut e: u64 = h + pv.len() as u64;
if e >= hay.len() as u64 {
break;
}
if hay[e as usize] >= lo && hay[e as usize] <= hi {
while e < hay.len() as u64 && hay[e as usize] >= lo && hay[e as usize] <= hi {
e += 1;
}
return Some(heme_regex::Span { lo: h, hi: e });
}
s = h + 1;
}
None
}

/// First `[class]+` run at or after `from`, from its membership table.
pub(crate) fn class_plus_find(table: &[u8], hay: &[u8], from: u64) -> Option<heme_regex::Span> {
if from >= hay.len() as u64 {
return None;
}
let mut i: u64 = from;
while i < hay.len() as u64 {
if table[hay[i as usize] as u64 as usize] != 0 {
break;
}
i = i + 1;
}
if i >= hay.len() as u64 {
return None;
}
let lo: u64 = i;
while i < hay.len() as u64 && table[hay[i as usize] as u64 as usize] != 0 {
i = i + 1;
}
Some(heme_regex::Span { lo, hi: i })
}

/// The first `<left>+ <pivot> <right>+` match at or after `from`, as `(left_lo, pivot, right_hi)`.
///
/// The pivot is in neither class, so a match contains exactly one pivot: the left group is the
/// maximal run of `left_table` ending just before it (never before `from`) and the right group is
/// the maximal run of `right_table` starting just after it. A pivot byte search therefore lands on
/// the POSIX leftmost-longest match directly, with no automaton and no allocation.
pub(crate) fn pivot_pair_scan(pivot: u8, left_table: &[u8], right_table: &[u8], hay: &[u8], from: u64) -> Option<(u64, u64, u64)> {
let len: u64 = hay.len() as u64;
if from > len {
return None;
}
let mut scan: u64 = from;
while scan <= len {
let p: u64 = rt::bytes::find_byte(hay, scan, len, pivot);
if p >= len {
return None;
}
// A pivot with no class byte on one side is in no match, so step past it.
if p > from && left_table[hay[(p - 1) as usize] as u64 as usize] != 0 && p + 1 < len && right_table[hay[(p + 1) as usize] as u64 as usize] != 0 {
let mut lo: u64 = p - 1;
while lo > from && left_table[hay[(lo - 1) as usize] as u64 as usize] != 0 {
lo -= 1;
}
let mut hi: u64 = p + 1;
while hi < len && right_table[hay[hi as usize] as u64 as usize] != 0 {
hi += 1;
}
return Some((lo, p, hi));
}
scan = p + 1;
}
None
}

pub(crate) fn pivot_pair_find(pivot: u8, left_table: &[u8], right_table: &[u8], hay: &[u8], from: u64) -> Option<heme_regex::Span> {
match pivot_pair_scan(pivot, left_table, right_table, hay, from) {
Some(t) => Some(heme_regex::Span { lo: t.0, hi: t.2 }),
None => None,
}
}

/// Capture spans of one pivot-pair match: group 0 is the whole match, each grouped side gets
/// `(left_lo, pivot)` or `(pivot + 1, right_hi)`.
pub(crate) fn pivot_pair_find_caps(pivot: u8, left_table: &[u8], right_table: &[u8], left_group: u8, right_group: u8, hay: &[u8], from: u64) -> MatchCaps {
let mut caps: MatchCaps = MatchCaps { matched: false, starts: [0u64; 10], ends: [0u64; 10], present: [false; 10] };
if let Some(t) = pivot_pair_scan(pivot, left_table, right_table, hay, from) {
caps.matched = true;
caps.starts[0] = t.0;
caps.ends[0] = t.2;
caps.present[0] = true;
if left_group > 0 {
caps.starts[left_group as u64 as usize] = t.0;
caps.ends[left_group as u64 as usize] = t.1;
caps.present[left_group as u64 as usize] = true;
}
if right_group > 0 {
caps.starts[right_group as u64 as usize] = t.1 + 1;
caps.ends[right_group as u64 as usize] = t.2;
caps.present[right_group as u64 as usize] = true;
}
}
caps
}

pub(crate) fn regex_is_match_segment(re: &CompiledRegex, re_idx: u64, hay: &[u8], sc: &mut RegexScratch) -> Result<bool, SedError> {
match &re.engine {
RegexEngine::Dfa { matcher, .. } => Ok(heme_regex::is_match_bytes(matcher, hay)),
RegexEngine::AnchorStart => Ok(true),
RegexEngine::AnchorEnd => Ok(true),
RegexEngine::PivotPair { pivot, left_table, right_table, .. } => {
Ok(matches!(pivot_pair_find(*pivot, left_table, right_table, hay, 0), Some(_)))
},
RegexEngine::Literal { .. } | RegexEngine::ByteClassPlus { .. } | RegexEngine::Pcre { .. } => {
Ok(matches!(regex_find_at(re, re_idx, hay, 0, sc)?, Some(_)))
},
}
}

pub(crate) fn regex_is_match(re: &CompiledRegex, re_idx: u64, hay: &[u8], sc: &mut RegexScratch) -> Result<bool, SedError> {
if !re.nul_multiline {
return regex_is_match_segment(re, re_idx, hay, sc);
}
let mut seg_start: u64 = 0;
let len: u64 = hay.len() as u64;
while seg_start <= len {
let seg_end: u64 = rt::bytes::find_byte(hay, seg_start, len, 0);
if regex_is_match_segment(re, re_idx, &hay[seg_start as usize..seg_end as usize], sc)? {
return Ok(true);
}
if seg_end >= len {
return Ok(false);
}
seg_start = seg_end + 1;
}
Ok(false)
}

/// First match at or after `from` inside `hay` (already sliced to one NUL-delimited segment when
/// `re.nul_multiline` is set).
///
/// `AnchorStart` / `AnchorEnd` answer their one legal offset and nothing else, so a bare `^` or
/// `$` never touches the engine; the two are the same law as the whole-text `^` shortcut below,
/// which answers a search past offset 0 without matching. `.Dfa` delegates straight to
/// `Matcher.find_bytes_at` (reusing `sc.matcher_scratch` on Pike-routed matchers) so anchors and
/// `\b`/`\B` always inspect the full buffer without slice rebasing or re-validating UTF-8.
pub(crate) fn regex_find_at(re: &CompiledRegex, re_idx: u64, hay: &[u8], from: u64, sc: &mut RegexScratch) -> Result<Option<heme_regex::Span>, SedError> {
if from > hay.len() as u64 {
return Ok(None);
}
if (!re.multiline || re.nul_multiline) && re.anchored_start && from > 0 {
return Ok(None);
}
match &re.engine {
RegexEngine::Literal { needle, icase } => Ok(literal_find_at(needle, *icase, hay, from)),
RegexEngine::AnchorStart => {
if from == 0 {
Ok(Some(heme_regex::Span { lo: 0, hi: 0 }))
} else {
Ok(None)
}
},
RegexEngine::AnchorEnd => Ok(Some(heme_regex::Span { lo: hay.len() as u64, hi: hay.len() as u64 })),
RegexEngine::ByteClassPlus { table, .. } => Ok(class_plus_find(table, hay, from)),
RegexEngine::PivotPair { pivot, left_table, right_table, .. } => {
Ok(pivot_pair_find(*pivot, left_table, right_table, hay, from))
},
RegexEngine::Dfa { matcher, .. } => {
if re.pfx_class_lo <= re.pfx_class_hi {
return Ok(pfx_class_find(hay, from, &re.prefilter_lit, re.pfx_class_lo, re.pfx_class_hi));
}
if matcher.uses_pike() {
Ok(matcher.find_bytes_at_scratch(hay, from, &mut sc.matcher_scratch))
} else {
Ok(matcher.find_bytes_at(hay, from))
}
},
RegexEngine::Pcre { matcher, .. } => {
if re_idx >= sc.pcre_map.len() as u64 {
return Ok(None);
}
match sc.pcre_map[re_idx as usize] {
Some(slot) => Ok(match matcher.try_find_at_scratch(hay, from, &mut sc.pcre_scratch[slot as u64 as usize]) { Ok(v) => v, Err(heme_regex::MatchLimitExceeded {  }) => return Err(make_error("regex match step limit exceeded")), }),
None => Ok(None),
}
},
}
}

pub(crate) fn set_whole_caps(caps: &mut MatchCaps, sp: heme_regex::Span) {
caps.matched = true;
caps.starts[0] = sp.lo;
caps.ends[0] = sp.hi;
caps.present[0] = true;
}

pub(crate) fn fill_pike_caps(caps: &mut MatchCaps, cap: &heme_regex::Captures) {
let total: u64 = cap.len();
let mut idx: u64 = 0;
while idx < total && idx < CAP_SLOTS {
if let Some(sp) = cap.get(idx) {
caps.starts[idx as usize] = sp.lo;
caps.ends[idx as usize] = sp.hi;
caps.present[idx as usize] = true;
caps.matched = true;
}
idx = idx + 1;
}
}

pub(crate) fn fill_pcre_caps(caps: &mut MatchCaps, groups: &Vec<Option<heme_regex::Span>>) {
let total: u64 = groups.len() as u64;
let mut idx: u64 = 0;
while idx < total && idx < CAP_SLOTS {
if let Some(sp) = groups[idx as usize] {
caps.starts[idx as usize] = sp.lo;
caps.ends[idx as usize] = sp.hi;
caps.present[idx as usize] = true;
caps.matched = true;
}
idx = idx + 1;
}
}

/// Capture spans of the first match at or after `from`. Group 0 is always the full match.
pub(crate) fn regex_captures_at(re: &CompiledRegex, re_idx: u64, hay: &[u8], from: u64, sc: &mut RegexScratch) -> Result<MatchCaps, SedError> {
let mut caps: MatchCaps = MatchCaps { matched: false, starts: [0u64; 10], ends: [0u64; 10], present: [false; 10] };
match &re.engine {
RegexEngine::Literal { needle, icase } => {
if let Some(sp) = literal_find_at(needle, *icase, hay, from) {
set_whole_caps(&mut caps, sp);
}
},
RegexEngine::AnchorStart => {
if from == 0 {
set_whole_caps(&mut caps, heme_regex::Span { lo: 0, hi: 0 });
}
},
RegexEngine::AnchorEnd => set_whole_caps(&mut caps, heme_regex::Span { lo: hay.len() as u64, hi: hay.len() as u64 }),
RegexEngine::ByteClassPlus { table, .. } => {
if let Some(sp) = class_plus_find(table, hay, from) {
set_whole_caps(&mut caps, sp);
if re.num_groups == 1 {
caps.starts[1] = sp.lo;
caps.ends[1] = sp.hi;
caps.present[1] = true;
}
}
},
RegexEngine::PivotPair { pivot, left_table, right_table, left_group, right_group, .. } => {
caps = pivot_pair_find_caps(*pivot, left_table, right_table, *left_group, *right_group, hay, from);
},
RegexEngine::Dfa { pike, .. } => {
if re_idx < sc.pike_map.len() as u64 {
if let Some(slot) = sc.pike_map[re_idx as usize] {
if let Some(cap) = heme_regex::captures_bytes(pike, &mut sc.pike_work[slot as u64 as usize], hay, from) {
fill_pike_caps(&mut caps, &cap);
}
}
}
},
RegexEngine::Pcre { matcher, .. } => {
if re_idx < sc.pcre_map.len() as u64 {
if let Some(slot) = sc.pcre_map[re_idx as usize] {
let hit = match matcher.try_captures_at_scratch(hay, from, &mut sc.pcre_scratch[slot as u64 as usize]) { Ok(v) => v, Err(heme_regex::MatchLimitExceeded {  }) => return Err(make_error("regex match step limit exceeded")), };
if let Some(groups) = &hit {
fill_pcre_caps(&mut caps, groups);
}
}
}
},
}
Ok(caps)
}

/// Capture spans pinned to the full match `sp` that `regex_find_at` returned.
///
/// The flat DFA finds POSIX leftmost-longest spans (`ab` for `(a|ab)`), while `Pike` runs
/// leftmost-first (`a`). `.Dfa` captures use `captures_bytes_span` on the existing `Pike` over
/// the full `hay` pinned to `sp`, so group 0 and every capture group share the exact
/// leftmost-longest span while right-context assertions still see the bytes after `sp.hi`.
pub(crate) fn regex_captures_for_span(re: &CompiledRegex, re_idx: u64, hay: &[u8], sp: heme_regex::Span, sc: &mut RegexScratch) -> Result<MatchCaps, SedError> {
if let Some((pre, suf)) = re.cap1_wrap {
if sp.hi >= sp.lo && sp.hi - sp.lo >= pre + suf {
let mut caps: MatchCaps = MatchCaps { matched: false, starts: [0u64; 10], ends: [0u64; 10], present: [false; 10] };
set_whole_caps(&mut caps, sp);
caps.starts[1] = sp.lo + pre;
caps.ends[1] = sp.hi - suf;
caps.present[1] = true;
return Ok(caps);
}
}
if let RegexEngine::Dfa { pike, .. } = &re.engine {
if re_idx < sc.pike_map.len() as u64 {
if let Some(slot) = sc.pike_map[re_idx as usize] {
if let Some(cap) = heme_regex::captures_bytes_span(pike, &mut sc.pike_work[slot as u64 as usize], hay, sp) {
let mut caps: MatchCaps = MatchCaps { matched: false, starts: [0u64; 10], ends: [0u64; 10], present: [false; 10] };
fill_pike_caps(&mut caps, &cap);
return Ok(caps);
}
}
}
}
regex_captures_at(re, re_idx, hay, sp.lo, sc)
}

// ---------------------------------------------------------------------------------------------
// Replacement expansion
// ---------------------------------------------------------------------------------------------
/// Emit one byte under GNU sed's case-conversion state: a pending `\u`/`\l` applies to exactly one
/// byte and clears; a permanent `\U`/`\L` applies to every byte until `\E` or the next mode.
pub(crate) fn emit_case_byte(out: &mut Bytes, b: u8, perm: &mut u8, next: &mut u8) {
if *next == 1 {
rt::push_byte(out, b.to_ascii_uppercase());
*next = 0;
} else if *next == 2 {
rt::push_byte(out, b.to_ascii_lowercase());
*next = 0;
} else if *perm == 1 {
rt::push_byte(out, b.to_ascii_uppercase());
} else if *perm == 2 {
rt::push_byte(out, b.to_ascii_lowercase());
} else {
rt::push_byte(out, b);
}
}

pub(crate) fn emit_case_run(out: &mut Bytes, bytes: &[u8], perm: &mut u8, next: &mut u8) {
if *perm == 0 && *next == 0 {
rt::push_bytes(out, bytes);
return;
}
let mut j: u64 = 0;
while j < bytes.len() as u64 {
emit_case_byte(out, bytes[j as usize], perm, next);
j = j + 1;
}
}

pub(crate) fn emit_caps_run(out: &mut Bytes, hay: &[u8], caps: MatchCaps, g: u64, perm: &mut u8, next: &mut u8) {
if g >= CAP_SLOTS {
return;
}
if !caps.present[g as usize] {
return;
}
let lo: u64 = caps.starts[g as usize];
let hi: u64 = caps.ends[g as usize];
if lo > hi || hi > hay.len() as u64 {
return;
}
if *perm == 0 && *next == 0 {
rt::push_bytes(out, &hay[lo as usize..hi as usize]);
return;
}
let mut i: u64 = lo;
while i < hi {
emit_case_byte(out, hay[i as usize], perm, next);
i = i + 1;
}
}

/// Pending `\u`/`\l` state: carried across one empty or unmatched reference, dropped on a second.
#[derive(Clone, Copy, Debug)]
pub(crate) enum NextCase {
Plain,
Upper,
UpperCarried,
Lower,
LowerCarried,
}

impl NextCase {
pub(crate) fn code(self) -> u8 {
match self {
NextCase::Plain => 0,
NextCase::Upper | NextCase::UpperCarried => 1,
NextCase::Lower | NextCase::LowerCarried => 2,
}
}
}

impl NextCase {
pub(crate) fn after_empty_ref(self) -> NextCase {
match self {
NextCase::Upper => NextCase::UpperCarried,
NextCase::Lower => NextCase::LowerCarried,
NextCase::Plain | NextCase::UpperCarried | NextCase::LowerCarried => NextCase::Plain,
}
}
}

/// Expand `sub.repl` for one match, replaying `\U`, `\L`, `\u`, `\l`, `\E` exactly as GNU sed.
/// `\u\LFOO` is `foo` (a permanent mode clears a pending one); `\1`..`\9` are the capture groups.
pub(crate) fn expand_replacement(sub: &SubstCmd, hay: &[u8], caps: MatchCaps, out: &mut Bytes) {
let mut perm: u8 = 0;
let mut next = NextCase::Plain;
let mut p: u64 = 0;
let total: u64 = sub.repl.len() as u64;
while p < total {
match &sub.repl[p as usize] {
ReplPart::Literal(bytes) => {
let mut nc = next.code();
emit_case_run(out, bytes, &mut perm, &mut nc);
if !bytes.is_empty() {
next = NextCase::Plain;
}
},
ReplPart::WholeMatch | ReplPart::Group(_) => {
let g: u64 = match &sub.repl[p as usize] {
ReplPart::Group(idx) => *idx as u64,
_ => 0,
};
let before = out.len() as u64;
let mut nc = next.code();
emit_caps_run(out, hay, caps, g, &mut perm, &mut nc);
next = if out.len() as u64 > before {
NextCase::Plain
} else {
next.after_empty_ref()
};
},
ReplPart::Case(kind) => {
match *kind {
CaseMod::UpperNext => {
next = NextCase::Upper;
},
CaseMod::LowerNext => {
next = NextCase::Lower;
},
CaseMod::UpperAll => {
perm = 1;
next = NextCase::Plain;
},
CaseMod::LowerAll => {
perm = 2;
next = NextCase::Plain;
},
CaseMod::EndCase => {
perm = 0;
next = NextCase::Plain;
},
}
},
}
p = p + 1;
}
}

// ---------------------------------------------------------------------------------------------
// Substitution
// ---------------------------------------------------------------------------------------------
/// Apply `sub` across one segment `hay[seg_start..seg_end]`, carrying `copy_from`, `seen`, and
/// `replaced` across NUL-delimited segments when `re.nul_multiline` is set. Returns true once a
/// non-global substitution has written its single replacement.
pub(crate) fn apply_subst_segment(sub: &SubstCmd, re: &CompiledRegex, re_idx: u64, hay: &[u8], seg_start: u64, seg_end: u64, sc: &mut RegexScratch, out: &mut Bytes, copy_from: &mut u64, seen: &mut u64, replaced: &mut bool) -> Result<bool, SedError> {
let seg = &hay[seg_start as usize..seg_end as usize];
let seg_len: u64 = seg.len() as u64;
let nth: u64 = sub.nth;
let global: bool = sub.global;
let mut search: u64 = 0;
let mut last_nonempty: u64 = seg_len + 1;
while search <= seg_len {
let found: Option<heme_regex::Span> = regex_find_at(re, re_idx, seg, search, sc)?;
let mut sp: heme_regex::Span = match found {
Some(v) => v,
None => break,
};
// An engine may never hand back an out-of-order span; refuse rather than trap a slice.
if sp.hi < sp.lo || sp.hi > seg_len {
break;
}
let abs_lo: u64 = seg_start + sp.lo;
if abs_lo < *copy_from {
break;
}
if sp.lo == sp.hi && sp.hi == last_nonempty {
if sp.lo >= seg_len {
break;
}
search = sp.lo + 1;
last_nonempty = seg_len + 1;
continue;
}
*seen = *seen + 1;
let target: bool = if nth == 0 {
true
} else {
*seen >= nth
};
if !target {
if sp.lo == sp.hi {
if sp.hi >= seg_len {
break;
}
search = sp.hi + 1;
last_nonempty = seg_len + 1;
} else {
search = sp.hi;
last_nonempty = sp.hi;
}
continue;
}
rt::push_bytes(out, &hay[*copy_from as usize..abs_lo as usize]);
let mut caps: MatchCaps = MatchCaps { matched: false, starts: [0u64; 10], ends: [0u64; 10], present: [false; 10] };
if sub.max_group > 0 {
caps = regex_captures_for_span(re, re_idx, seg, sp, sc)?;
if caps.matched && caps.present[0] && caps.starts[0] == sp.lo && caps.ends[0] >= sp.lo && caps.ends[0] <= seg_len {
// Keep group 0, capture groups, and copy_from locked to one consistent match.
sp = heme_regex::Span { lo: caps.starts[0], hi: caps.ends[0] };
} else {
set_whole_caps(&mut caps, sp);
}
} else {
set_whole_caps(&mut caps, sp);
}
expand_replacement(sub, seg, caps, out);
*replaced = true;
*copy_from = seg_start + sp.hi;
if !global {
return Ok(true);
}
if sp.lo == sp.hi {
if sp.hi >= seg_len {
break;
}
search = sp.hi + 1;
last_nonempty = seg_len + 1;
} else {
search = sp.hi;
last_nonempty = sp.hi;
}
}
Ok(false)
}

/// Apply one `s///` to `hay`, appending the rewritten text to `out`. Returns false (and leaves
/// `out` untouched) when nothing matched.
///
/// `nth == 0` means the first match; otherwise only the `nth` match. With `global`, replacement
/// continues after the first chosen match. An empty match immediately after a non-empty match is
/// suppressed and one byte is stepped over, which is exactly GNU sed's `s/a*/X/g` behaviour.
///
/// A bare `^` or `$` matches once, so a literal replacement is emitted around `hay` with no scan.
/// Every other engine is asked for captures at most once per match: a replacement that names no
/// group uses the search's own span, and one that does skips the separate search.
pub(crate) fn apply_subst_on_slice(sub: &SubstCmd, re: &CompiledRegex, re_idx: u64, hay: &[u8], sc: &mut RegexScratch, out: &mut Bytes) -> Result<bool, SedError> {
let len: u64 = hay.len() as u64;
if sub.is_plain_literal && sub.nth <= 1 && matches!(re.engine, RegexEngine::AnchorStart) {
rt::push_bytes(out, &sub.plain_repl);
rt::push_bytes(out, hay);
return Ok(true);
}
if sub.is_plain_literal && sub.nth <= 1 && matches!(re.engine, RegexEngine::AnchorEnd) {
rt::push_bytes(out, hay);
rt::push_bytes(out, &sub.plain_repl);
return Ok(true);
}
let mut copy_from: u64 = 0;
let mut seen: u64 = 0;
let mut replaced: bool = false;
if re.nul_multiline {
let mut seg_start: u64 = 0;
while seg_start <= len {
let seg_end: u64 = rt::bytes::find_byte(hay, seg_start, len, 0);
if apply_subst_segment(sub, re, re_idx, hay, seg_start, seg_end, sc, out, &mut copy_from, &mut seen, &mut replaced)? {
break;
}
if seg_end >= len {
break;
}
seg_start = seg_end + 1;
}
} else {
let _ = apply_subst_segment(sub, re, re_idx, hay, 0, len, sc, out, &mut copy_from, &mut seen, &mut replaced)?;
}
if !replaced {
return Ok(false);
}
rt::push_bytes(out, &hay[copy_from as usize..len as usize]);
Ok(true)
}
