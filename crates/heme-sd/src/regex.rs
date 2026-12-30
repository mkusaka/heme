//! `apps/blood-sd/regex.blood`.
use crate::*;

#[inline]
pub(crate) fn push_cap_parts(out: &mut Bytes, parts: &Vec<CapPart>, hay: &[u8], cap: &heme_regex::Captures) {
for p in parts.iter() {
match p {
CapPart::Literal(text) => rt::push_bytes(out, text.as_bytes()),
CapPart::Group(idx) => if let Some(gs) = cap.get(*idx) {
if gs.hi <= hay.len() as u64 {
rt::push_bytes(out, &hay[gs.lo as usize..gs.hi as usize]);
}
},
}
}
}

#[inline]
pub(crate) fn push_cap1_wrap(out: &mut Bytes, parts: &Vec<CapPart>, hay: &[u8], sp: heme_regex::Span, pre: u64, suf: u64) {
for p in parts.iter() {
match p {
CapPart::Literal(text) => rt::push_bytes(out, text.as_bytes()),
CapPart::Group(idx) => if *idx == 0 {
rt::push_bytes(out, &hay[sp.lo as usize..sp.hi as usize]);
} else if *idx == 1 {
rt::push_bytes(out, &hay[(sp.lo + pre) as usize..(sp.hi - suf) as usize]);
},
}
}
}

pub(crate) fn cap1_non_expanding(parts: &Vec<CapPart>, wrap: u64) -> bool {
if wrap == 0 {
return false;
}
let mut body_cnt: u64 = 0;
let mut lit_len: u64 = 0;
for p in parts.iter() {
match p {
CapPart::Literal(text) => {
if text.len() as u64 > wrap - lit_len {
return false;
}
lit_len = lit_len + text.len() as u64;
},
CapPart::Group(idx) => {
if *idx == 1 {
body_cnt = body_cnt + 1;
} else {
return false;
}
},
}
}
body_cnt <= 1 && lit_len <= wrap
}

#[inline(always)]
pub(crate) fn push_cap1_wrap_spare(w: &mut SpareWriter, parts: &Vec<CapPart>, hay: &[u8], sp: heme_regex::Span, pre: u64, suf: u64) {
for p in parts.iter() {
match p {
CapPart::Literal(text) => if !text.is_empty() {
w.push_bytes(text.as_bytes());
},
CapPart::Group(idx) => if *idx == 1 {
w.push_bytes(&hay[(sp.lo + pre) as usize..(sp.hi - suf) as usize]);
},
}
}
}

pub(crate) fn exact_regex_len(input_len: u64, spans: &Vec<heme_regex::Span>, n: u64, template: &Vec<ReplPart>) -> u64 {
let mut lit_len: u64 = 0;
let mut full_refs: u64 = 0;
for p in template.iter() {
match p {
ReplPart::Literal(text) => {
lit_len = lit_len + text.len() as u64;
},
ReplPart::FullMatch => {
full_refs = full_refs + 1;
},
}
}
let mut matched_len: u64 = 0;
for i in 0..n {
let sp: heme_regex::Span = spans[i as usize];
matched_len = matched_len + (sp.hi - sp.lo);
}
input_len - matched_len + n * lit_len + full_refs * matched_len
}

#[inline]
pub(crate) fn step_empty(input: &[u8], pos: u64) -> u64 {
if pos >= input.len() as u64 {
return input.len() as u64 + 1;
}
let step: u64 = match rt::bytes::utf8_step(input, pos) { Ok(v) => v, Err(Malformed { .. }) => 1, };
pos + (if step == 0 {
1
} else {
step
})
}

#[inline]
pub(crate) fn step_after_span(input: &[u8], sp: heme_regex::Span) -> u64 {
if sp.hi > sp.lo {
sp.hi
} else {
step_empty(input, sp.lo)
}
}

/// Suppresses an empty match immediately following `last_end` (advancing one UTF-8 scalar or past
/// EOF via `step_empty`), otherwise records `last_end` and advances `at` past `sp`.
#[inline]
pub(crate) fn accept_match(input: &[u8], sp: heme_regex::Span, last_end: &mut u64, at: &mut u64) -> bool {
if sp.lo == sp.hi && sp.hi == *last_end {
*at = step_empty(input, sp.lo);
false
} else {
*last_end = sp.hi;
*at = step_after_span(input, sp);
true
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DfaResync {
pub(crate) idx: u64,
pub(crate) at: u64,
pub(crate) last_end: u64,
pub(crate) resync: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum DfaStep {
Done,
Direct(u64),
Candidate(heme_regex::Span),
}

/// Advances a DFA-prefiltered scan cursor across `spans[0..sn]`. When `resync` is active,
/// `span_local` flat-DFA matchers re-query `matcher.find_bytes_at` and rejoin `spans` once aligned;
/// non-`span_local` or non-flat-DFA matchers return `Direct` so the caller scans with Pike from `at`.
#[inline]
pub(crate) fn dfa_resync_next(st: &mut DfaResync, matcher: &heme_regex::Matcher, spans: &Vec<heme_regex::Span>, sn: u64, span_local: bool, input: &[u8]) -> DfaStep {
if st.at > input.len() as u64 {
return DfaStep::Done;
}
while st.idx < sn && spans[st.idx as usize].lo < st.at {
st.idx = st.idx + 1;
}
if st.resync {
if !span_local || !matcher.has_flat_dfa() {
return DfaStep::Direct(st.at);
}
match matcher.find_bytes_at(input, st.at) {
Some(s) => {
while st.idx < sn && spans[st.idx as usize].lo < s.lo {
st.idx = st.idx + 1;
}
if st.idx < sn && spans[st.idx as usize].lo == s.lo && spans[st.idx as usize].hi == s.hi {
st.idx = st.idx + 1;
st.resync = false;
}
DfaStep::Candidate(s)
},
None => DfaStep::Done,
}
} else {
if st.idx >= sn {
return DfaStep::Done;
}
let s: heme_regex::Span = spans[st.idx as usize];
st.idx = st.idx + 1;
DfaStep::Candidate(s)
}
}

/// Applies `accept_match` to `st` and triggers `resync` whenever a DFA `Candidate` span (`cand_hi`)
/// produced a suppressed empty match or a shorter leftmost-first win (`sp.hi < hi`).
#[inline]
pub(crate) fn dfa_resync_accept(st: &mut DfaResync, input: &[u8], sp: heme_regex::Span, cand_hi: Option<u64>) -> bool {
let mut last_end: u64 = st.last_end;
let mut at: u64 = st.at;
let ok: bool = accept_match(input, sp, &mut last_end, &mut at);
st.last_end = last_end;
st.at = at;
if let Some(hi) = cand_hi && (!ok || sp.hi < hi) {
st.resync = true;
}
ok
}

/// Returns the next accepted capture along a flat-DFA-prefiltered `DfaResync` cursor.
#[inline]
pub(crate) fn dfa_resync_next_capture(st: &mut DfaResync, matcher: &heme_regex::Matcher, spans: &Vec<heme_regex::Span>, sn: u64, span_local: bool, pike: &heme_regex::Pike, w: &mut heme_regex::PikeWork, input: &[u8]) -> Option<(heme_regex::Span, heme_regex::Captures)> {
loop {
let (from, cand_hi) = match dfa_resync_next(st, matcher, spans, sn, span_local, input) {
DfaStep::Done => return None,
DfaStep::Direct(at) => (at, None),
DfaStep::Candidate(cur) => (cur.lo, Some(cur.hi)),
};
let cap: heme_regex::Captures = heme_regex::captures_bytes(pike, w, input, from)?;
let sp: heme_regex::Span = cap.get(0).unwrap_or_else(|| heme_regex::Span { lo: from, hi: from });
if dfa_resync_accept(st, input, sp, cand_hi) {
return Some((sp, cap));
}
}
}

pub(crate) fn find_dfa_spans_into(matcher: &heme_regex::Matcher, input: &[u8], max_repl: u64, re_sc: &mut heme_regex::Scratch, out: &mut Vec<heme_regex::Span>) {
out.clear();
if max_repl == 1 {
if let Some(value) = matcher.find_bytes_at_scratch(input, 0, re_sc) {
out.push(value);
}
} else {
matcher.find_all_bytes_into_scratch(input, re_sc, out);
}
}

/// Resolves leftmost-first non-overlapping spans for `has_choice` regexes. Flat-DFA matchers keep
/// SIMD prefiltering and resync via the DFA (`span_local`) or Pike when a shorter alternative wins
/// (`sp.hi < dfa_sp.hi`); non-flat matchers scan directly with Pike (matching `collect_captures_fast`)
/// to avoid a redundant leftmost-longest pass and per-resync slow-DFA scans or allocations.
pub(crate) fn collect_choice_spans_into(matcher: &heme_regex::Matcher, pike: &heme_regex::Pike, span_local: bool, input: &[u8], max_repl: u64, spans: &mut Vec<heme_regex::Span>, re_sc: &mut heme_regex::Scratch, out: &mut Vec<heme_regex::Span>) {
out.clear();
let flat: bool = matcher.has_flat_dfa();
let sn: u64 = if flat {
find_dfa_spans_into(matcher, input, max_repl, re_sc, spans);
let n: u64 = spans.len() as u64;
if n == 0 {
return;
}
n
} else {
0
};
let mut w: heme_regex::PikeWork = pike.work();
let mut st: DfaResync = DfaResync { resync: !flat, idx: 0, at: 0, last_end: NO_END };
while max_repl == 0 || (out.len() as u64) < max_repl {
let (sp_opt, cand_hi) = match dfa_resync_next(&mut st, matcher, spans, sn, span_local, input) {
DfaStep::Done => break,
DfaStep::Direct(at) => (heme_regex::find_first_bytes(pike, &mut w, input, at), None),
DfaStep::Candidate(cur) => {
let r: Option<heme_regex::Span> = if span_local {
match heme_regex::find_first_bytes(pike, &mut w, &input[cur.lo as usize..cur.hi as usize], 0) {
Some(sub) => Some(heme_regex::Span { lo: cur.lo + sub.lo, hi: cur.lo + sub.hi }),
None => None,
}
} else {
heme_regex::find_first_bytes(pike, &mut w, input, cur.lo)
};
(r, Some(cur.hi))
},
};
let sp: heme_regex::Span = match sp_opt {
Some(v) => v,
None => break,
};
if dfa_resync_accept(&mut st, input, sp, cand_hi) {
out.push(sp);
}
}
}

pub(crate) fn collect_regex_spans_into(matcher: &heme_regex::Matcher, choice_pike: &Option<heme_regex::Pike>, span_local: bool, input: &[u8], max_repl: u64, raw_spans: &mut Vec<heme_regex::Span>, re_sc: &mut heme_regex::Scratch, out: &mut Vec<heme_regex::Span>) {
if let Some(pike) = choice_pike {
collect_choice_spans_into(matcher, pike, span_local, input, max_repl, raw_spans, re_sc, out);
return;
}
find_dfa_spans_into(matcher, input, max_repl, re_sc, out);
if max_repl > 0 && out.len() as u64 > max_repl {
out.truncate(max_repl as usize);
}
}

pub(crate) fn collect_captures_fast(matcher: &heme_regex::Matcher, pike: &heme_regex::Pike, lead: &str, span_local: bool, input: &[u8], max_repl: u64, sc: &mut ReplaceScratch) -> Vec<heme_regex::Captures> {
let mut out: Vec<heme_regex::Captures> = Vec::new();
let mut w: heme_regex::PikeWork = pike.work();
if matcher.has_flat_dfa() {
find_dfa_spans_into(matcher, input, max_repl, &mut sc.regex, &mut sc.spans);
let sn: u64 = sc.spans.len() as u64;
if sn == 0 {
return out;
}
let mut st: DfaResync = DfaResync { idx: 0, at: 0, last_end: NO_END, resync: false };
while max_repl == 0 || (out.len() as u64) < max_repl {
let (_sp, cap) = match dfa_resync_next_capture(&mut st, matcher, &sc.spans, sn, span_local, pike, &mut w, input) {
Some(value) => value,
None => break,
};
out.push(cap);
}
return out;
}
let mut last_end: u64 = NO_END;
let mut at: u64 = 0;
while at <= input.len() as u64 && (max_repl == 0 || (out.len() as u64) < max_repl) {
let from: u64 = if !lead.is_empty() {
let h: u64 = rt::bytes::find(input, at, input.len() as u64, lead.as_bytes());
if h >= input.len() as u64 {
break;
}
h
} else {
at
};
match heme_regex::captures_bytes(pike, &mut w, input, from) {
Some(cap) => {
let sp: heme_regex::Span = cap.get(0).unwrap_or_else(|| heme_regex::Span { lo: from, hi: from });
if accept_match(input, sp, &mut last_end, &mut at) {
out.push(cap);
}
},
None => break,
}
}
out
}

/// Streams regex capture replacements directly into `out` (zero `Vec<Captures>` allocation).
/// When `matcher.has_flat_dfa()`, locates every match with the SIMD flat DFA and runs one reused
/// `PikeWork` only on the bounded match slice `input[cur.lo..cur.hi]` whenever `span_local` holds,
/// avoiding full-buffer prefilter setup and megabyte tail scans on shorter alternation wins.
pub fn replace_captures_into(matcher: &heme_regex::Matcher, pike: &heme_regex::Pike, parts: &Vec<CapPart>, tpl_len: u64, lead: &str, span_local: bool, cap1_wrap: Option<(u64, u64)>, input: &[u8], max_repl: u64, w: &mut heme_regex::PikeWork, sc: &mut ReplaceScratch, out: &mut Bytes) -> u64 {
let mut count: u64 = 0;
let mut emit_at: u64 = 0;
let mut last_end: u64 = NO_END;
if matcher.has_flat_dfa() && span_local {
if let Some((pre, suf)) = cap1_wrap && max_repl == 0 && cap1_non_expanding(parts, pre + suf) && (input.len() as u64) <= heme_regex::FAST_SPARE_LIMIT {
let wrap: u64 = pre + suf;
let first: heme_regex::Span = match matcher.find_bytes_at(input, 0) {
Some(s) => s,
None => return 0,
};
if first.hi >= first.lo && first.hi - first.lo >= wrap {
out.clear();
let _ = write_spare(out, input.len() as u64, |sw: &mut SpareWriter| {
if first.lo > 0 {
sw.push_bytes(&input[..first.lo as usize]);
}
push_cap1_wrap_spare(sw, parts, input, first, pre, suf);
emit_at = first.hi;
count = 1;
let mut at: u64 = first.hi;
while at <= input.len() as u64 {
let cur: heme_regex::Span = match matcher.find_bytes_at(input, at) {
Some(s) => s,
None => break,
};
if cur.lo > emit_at {
sw.push_bytes(&input[emit_at as usize..cur.lo as usize]);
}
push_cap1_wrap_spare(sw, parts, input, cur, pre, suf);
emit_at = cur.hi;
count = count + 1;
at = cur.hi;
}
if input.len() as u64 > emit_at {
sw.push_bytes(&input[emit_at as usize..input.len()]);
}
});
return count;
}
}
let mut at: u64 = 0;
while at <= input.len() as u64 && (max_repl == 0 || count < max_repl) {
let cur: heme_regex::Span = match matcher.find_bytes_at(input, at) {
Some(s) => s,
None => break,
};
let mut used_wrap: bool = false;
if let Some((pre, suf)) = cap1_wrap {
let wrap: u64 = pre + suf;
if cur.hi >= cur.lo && cur.hi - cur.lo >= wrap {
used_wrap = true;
if accept_match(input, cur, &mut last_end, &mut at) {
if count == 0 {
out.clear();
bytes_reserve(out, input.len() as u64 + tpl_len * 4);
}
rt::push_bytes(out, &input[emit_at as usize..cur.lo as usize]);
push_cap1_wrap(out, parts, input, cur, pre, suf);
emit_at = cur.hi;
count = count + 1;
}
}
}
if !used_wrap {
let sub = &input[cur.lo as usize..cur.hi as usize];
match heme_regex::captures_bytes(pike, w, sub, 0) {
Some(cap) => {
let rs: heme_regex::Span = cap.get(0).unwrap_or_else(|| heme_regex::Span { lo: 0, hi: 0 });
let sp: heme_regex::Span = heme_regex::Span { lo: cur.lo + rs.lo, hi: cur.lo + rs.hi };
if accept_match(input, sp, &mut last_end, &mut at) {
if count == 0 {
out.clear();
bytes_reserve(out, input.len() as u64 + tpl_len * 4);
}
rt::push_bytes(out, &input[emit_at as usize..sp.lo as usize]);
push_cap_parts(out, parts, sub, &cap);
emit_at = sp.hi;
count = count + 1;
}
},
None => break,
}
}
}
if count > 0 {
rt::push_bytes(out, &input[emit_at as usize..input.len()]);
}
return count;
}
if matcher.has_flat_dfa() {
find_dfa_spans_into(matcher, input, max_repl, &mut sc.regex, &mut sc.spans);
let sn: u64 = sc.spans.len() as u64;
if sn == 0 {
return 0;
}
out.clear();
bytes_reserve(out, input.len() as u64 + sn * tpl_len);
let mut st: DfaResync = DfaResync { idx: 0, at: 0, last_end: NO_END, resync: false };
while max_repl == 0 || count < max_repl {
let (sp, cap) = match dfa_resync_next_capture(&mut st, matcher, &sc.spans, sn, false, pike, w, input) {
Some(value) => value,
None => break,
};
rt::push_bytes(out, &input[emit_at as usize..sp.lo as usize]);
push_cap_parts(out, parts, input, &cap);
emit_at = sp.hi;
count = count + 1;
}
if count > 0 {
rt::push_bytes(out, &input[emit_at as usize..input.len()]);
}
return count;
}
let mut at: u64 = 0;
while at <= input.len() as u64 && (max_repl == 0 || count < max_repl) {
let from: u64 = if !lead.is_empty() {
let h: u64 = rt::bytes::find(input, at, input.len() as u64, lead.as_bytes());
if h >= input.len() as u64 {
break;
}
h
} else {
at
};
match heme_regex::captures_bytes(pike, w, input, from) {
Some(cap) => {
let sp: heme_regex::Span = cap.get(0).unwrap_or_else(|| heme_regex::Span { lo: from, hi: from });
if accept_match(input, sp, &mut last_end, &mut at) {
if count == 0 {
out.clear();
bytes_reserve(out, input.len() as u64 + tpl_len * 4);
}
rt::push_bytes(out, &input[emit_at as usize..sp.lo as usize]);
push_cap_parts(out, parts, input, &cap);
emit_at = sp.hi;
count = count + 1;
}
},
None => break,
}
}
if count > 0 {
rt::push_bytes(out, &input[emit_at as usize..input.len()]);
}
count
}

/// Replaces non-capture regex matches into `out` (untouched when `count == 0`), reusing `sc`.
pub fn replace_regex_into(matcher: &heme_regex::Matcher, choice_pike: &Option<heme_regex::Pike>, span_local: bool, template: &Vec<ReplPart>, input: &[u8], max_repl: u64, sc: &mut ReplaceScratch, out: &mut Bytes) -> u64 {
if matches!(choice_pike, None) && span_local && matcher.has_flat_dfa() && !matcher.teddy_is_full() {
let mut count: u64 = 0;
let mut emit_at: u64 = 0;
let mut last_end: u64 = NO_END;
let mut at: u64 = 0;
let tlen: u64 = template.len() as u64;
while at <= input.len() as u64 && (max_repl == 0 || count < max_repl) {
let sp: heme_regex::Span = match matcher.find_bytes_at(input, at) {
Some(s) => s,
None => break,
};
if !accept_match(input, sp, &mut last_end, &mut at) {
continue;
}
if count == 0 {
out.clear();
bytes_reserve(out, input.len() as u64);
}
rt::push_bytes(out, &input[emit_at as usize..sp.lo as usize]);
if tlen == 1 && let ReplPart::Literal(lit) = &template[0] {
rt::push_bytes(out, lit.as_bytes());
} else if tlen > 0 {
for p in template.iter() {
match p {
ReplPart::Literal(text) => rt::push_bytes(out, text.as_bytes()),
ReplPart::FullMatch => rt::push_bytes(out, &input[sp.lo as usize..sp.hi as usize]),
}
}
}
emit_at = sp.hi;
count = count + 1;
}
if count > 0 {
rt::push_bytes(out, &input[emit_at as usize..input.len()]);
}
return count;
}
collect_regex_spans_into(matcher, choice_pike, span_local, input, max_repl, &mut sc.raw, &mut sc.regex, &mut sc.spans);
let n: u64 = sc.spans.len() as u64;
if n == 0 {
return 0;
}
let exact: u64 = exact_regex_len(input.len() as u64, &sc.spans, n, template);
if exact <= heme_regex::FAST_SPARE_LIMIT && (template.is_empty() || (template.len() == 1 && matches!(&template[0], ReplPart::Literal(text) if text.len() <= 32))) {
let rlen: u64 = if template.len() == 1 && let ReplPart::Literal(text) = &template[0] {
text.len() as u64
} else {
0
};
let rv: U8x32 = if template.len() == 1 && let ReplPart::Literal(text) = &template[0] {
U8x32::load_tail(text.as_bytes(), 0, 0)
} else {
U8x32::splat(0)
};
ensure_out_buf(out, exact);
let dst = &mut out[..];
let mut at: u64 = 0;
let mut wp: u64 = 0;
for i in 0..n {
let sp: heme_regex::Span = sc.spans[i as usize];
wp = write_gap_and_repl32(dst, wp, input, at, sp.lo - at, rv, rlen);
at = sp.hi;
}
let _ = write_slice32(dst, wp, input, at, input.len() as u64 - at);
out.truncate(exact as usize);
return n;
}
out.clear();
let _ = write_spare(out, exact, |w: &mut SpareWriter| {
let mut at: u64 = 0;
if template.is_empty() {
for i in 0..n {
let sp: heme_regex::Span = sc.spans[i as usize];
if sp.lo > at {
w.push_bytes(&input[at as usize..sp.lo as usize]);
}
at = sp.hi;
}
} else if template.len() == 1 && let ReplPart::Literal(lit) = &template[0] {
let rlen: u64 = lit.len() as u64;
for i in 0..n {
let sp: heme_regex::Span = sc.spans[i as usize];
if sp.lo > at {
w.push_bytes(&input[at as usize..sp.lo as usize]);
}
if rlen > 0 {
w.push_bytes(lit.as_bytes());
}
at = sp.hi;
}
} else {
for i in 0..n {
let sp: heme_regex::Span = sc.spans[i as usize];
if sp.lo > at {
w.push_bytes(&input[at as usize..sp.lo as usize]);
}
for p in template.iter() {
match p {
ReplPart::Literal(text) => w.push_bytes(text.as_bytes()),
ReplPart::FullMatch => w.push_bytes(&input[sp.lo as usize..sp.hi as usize]),
}
}
at = sp.hi;
}
}
if input.len() as u64 > at {
w.push_bytes(&input[at as usize..input.len()]);
}
});
n
}

pub(crate) fn preview_captures(matcher: &heme_regex::Matcher, pike: &heme_regex::Pike, lead: &str, span_local: bool, input: &[u8], max_repl: u64, sc: &mut ReplaceScratch) -> ReplaceOut {
let caps: Vec<heme_regex::Captures> = collect_captures_fast(matcher, pike, lead, span_local, input, max_repl, sc);
let n: u64 = caps.len() as u64;
if n == 0 {
return empty_out();
}
let mut spans: Vec<heme_regex::Span> = Vec::new();
for i in 0..n {
spans.push(caps[i as usize].get(0).unwrap_or_else(|| heme_regex::Span { lo: 0, hi: 0 }));
}
ReplaceOut { bytes: Bytes::new(), spans, caps, count: n }
}
