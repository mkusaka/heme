//! `pkg/regex/match/find.blood`.
use crate::*;

impl Matcher {
/// First leftmost-first match of `m` in `hay` with all capture group spans.
pub fn captures(&self, hay: &str) -> Option<Captures> {
self.captures_at(hay, 0)
}
}

/// Decide once per haystack. Rechecking the entire slice for non-ASCII on every Unicode
/// `\B` match makes an otherwise linear iterator quadratic.
#[inline(always)]
pub(crate) fn needs_unicode_pike(m: &Matcher, d: &[u8]) -> bool {
m.has_uni_nwb && !rt::bytes::is_ascii(d)
}

/// A counted run already knows its captures; no second search at the same position.
pub(crate) fn prelocate_captures(m: &Matcher, d: &[u8]) -> bool {
if matches!(m.wide, Some(_)) {
return true;
}
if matches!(m.prog.run, Some(_)) {
return false;
}
let ready: bool = if m.use_pike {
has_match_dfa(m)
} else {
m.has_flat_dfa() || matches!(m.teddy, Some(_))
};
ready && !needs_unicode_pike(m, d)
}

#[inline]
pub(crate) fn lazy_skip_anc_dfa(m: &Matcher, len: u64) -> bool {
m.anchored && m.prog.accel_kind != 0 && len > 512
}

/// Prelocate a lazy matcher's captures with a first-accept DFA scan (never `str_fwd_longest`,
/// which would scan greedily past a lazy match end).
pub(crate) fn lazy_capture_one(m: &Matcher, hay: &str, start: u64, w: &mut PikeWork) -> Option<Captures> {
if m.anchored {
if start > 0 {
return None;
}
if hay.len() <= 512 {
if let Some(cap) = pike_try_captures_onepass_at(&m.prog, &m.alphabet, hay.as_bytes(), 0) {
return Some(cap);
}
}
if !lazy_skip_anc_dfa(m, hay.len() as u64) && !match_run_anchored(m, hay.as_bytes()) {
return None;
}
return pike_captures_bytes(&m.prog, &m.alphabet, w, hay.as_bytes(), 0);
}
let s0: u64 = if m.prog.byte_mode {
start
} else {
align_utf8_ceil(hay.as_bytes(), start)
};
if hay.len() as u64 - s0 < m.prog.min_bytes {
return None;
}
match str_un_window(m, hay.as_bytes(), s0) {
FwdStep::NoMatch => None,
FwdStep::Overflow => pike_captures_bytes(&m.prog, &m.alphabet, w, hay.as_bytes(), s0),
FwdStep::Match(win_lo) => {
if m.prog.captures < CAP_INLINE_SLOTS / 2 {
if let Some(cap) = pike_try_captures_onepass_at(&m.prog, &m.alphabet, hay.as_bytes(), win_lo) {
return Some(cap);
}
}
pike_captures_bytes(&m.prog, &m.alphabet, w, hay.as_bytes(), win_lo)
},
}
}

#[inline(always)]
pub(crate) fn prelocate_capture_one(m: &Matcher, hay: &str, start: u64, direct_win: bool, w: &mut PikeWork) -> Option<Captures> {
if m.use_pike && has_match_dfa(m) {
return lazy_capture_one(m, hay, start, w);
}
let mut from: u64 = start;
if direct_win && m.prog.captures < CAP_INLINE_SLOTS / 2 {
let s0: u64 = if m.prog.byte_mode {
start
} else {
align_utf8_ceil(hay.as_bytes(), start)
};
if hay.len() as u64 - s0 < m.prog.min_bytes {
return None;
}
match str_un_window(m, hay.as_bytes(), s0) {
FwdStep::NoMatch => return None,
FwdStep::Overflow => {},
FwdStep::Match(win_lo) => {
if let Some(cap) = pike_try_captures_onepass_at(&m.prog, &m.alphabet, hay.as_bytes(), win_lo) {
return Some(cap);
}
from = win_lo;
},
}
}
if !m.anchored && matches!(m.prog.run, None) && let Some(ac) = &m.wide && !matches!(ac.fold_twins, AcFoldTwins::AsciiOnly) {
if from > hay.len() as u64 {
return None;
}
let s0 = if m.prog.byte_mode {
from
} else {
align_utf8_ceil(hay.as_bytes(), from)
};
if hay.len() as u64 - s0 < m.prog.min_bytes {
return None;
}
return match ac_find_pike_scratch(ac, m, hay.as_bytes(), s0, w) {
Some(sp) => pike_captures_exact_at(&m.prog, &m.alphabet, w, hay.as_bytes(), sp.lo),
None => None,
};
}
match search_at(m, hay.as_bytes(), from, false) {
Some(sp) => pike_captures_exact_at(&m.prog, &m.alphabet, w, hay.as_bytes(), sp.lo),
None => None,
}
}

impl Matcher {
/// First leftmost-first match of `m` in `hay` at or after byte `from`, with capture group spans.
pub fn captures_at(&self, hay: &str, from: u64) -> Option<Captures> {
if from > hay.len() as u64 {
return None;
}
if self.anchored && from > 0 {
return None;
}
let start: u64 = if self.prog.byte_mode {
from
} else {
align_utf8_ceil(hay.as_bytes(), from)
};
if hay.len() as u64 - start < self.prog.min_bytes {
return None;
}
if prelocate_captures(self, hay.as_bytes()) {
let direct_win: bool = !self.anchored && !self.use_pike && matches!(self.teddy, None) && matches!(self.wide, None) && matches!(self.prog.run, None) && !self.un.trans.is_empty() && !self.fwd.trans.is_empty();
let mut w: PikeWork = pike_work_empty();
return prelocate_capture_one(self, hay, start, direct_win, &mut w);
}
let mut w: PikeWork = pike_work_empty();
pike_captures_bytes(&self.prog, &self.alphabet, &mut w, hay.as_bytes(), start)
}
}

impl Matcher {
/// Eagerly collects every non-overlapping leftmost-first match of `m` in `hay` (with capture
/// group spans) into `Vec<Captures>`, suppressing empty matches immediately adjacent to the end
/// of the previous non-empty match.
pub fn captures_all(&self, hay: &str) -> Vec<Captures> {
let mut out: Vec<Captures> = Vec::new();
if (hay.len() as u64) < self.prog.min_bytes {
return out;
}
if prelocate_captures(self, hay.as_bytes()) {
let direct_win: bool = !self.anchored && !self.use_pike && matches!(self.teddy, None) && matches!(self.wide, None) && matches!(self.prog.run, None) && !self.un.trans.is_empty() && !self.fwd.trans.is_empty();
let mut w: PikeWork = pike_work_empty();
let mut at: u64 = 0;
let mut last_end: Option<u64> = None;
while at <= hay.len() as u64 {
match prelocate_capture_one(self, hay, at, direct_win, &mut w) {
Some(cap) => {
let sp: Span = Span { lo: cap_slot(&cap, 0), hi: cap_slot(&cap, 1) };
if sp.lo == sp.hi && last_end == Some(sp.hi) {
at = pike_step_empty_mode(hay.as_bytes(), sp.lo, self.prog.byte_mode);
} else {
out.push(cap);
last_end = Some(sp.hi);
at = pike_advance_mode(hay.as_bytes(), sp, self.prog.byte_mode);
}
},
None => break,
}
if self.anchored && at > 0 {
break;
}
}
return out;
}
let mut w: PikeWork = pike_work_empty();
let mut at: u64 = 0;
let mut last_end: Option<u64> = None;
while at <= hay.len() as u64 {
match pike_captures_bytes(&self.prog, &self.alphabet, &mut w, hay.as_bytes(), at) {
Some(cap) => {
let sp: Span = Span { lo: cap_slot(&cap, 0), hi: cap_slot(&cap, 1) };
if sp.lo == sp.hi && last_end == Some(sp.hi) {
at = pike_step_empty_mode(hay.as_bytes(), sp.lo, self.prog.byte_mode);
} else {
out.push(cap);
last_end = Some(sp.hi);
at = pike_advance_mode(hay.as_bytes(), sp, self.prog.byte_mode);
}
},
None => break,
}
}
out
}
}

impl Matcher {
/// Capture group names in 1-based open-paren order (`""` if unnamed; slot `i` is group `i + 1`).
pub fn capture_names(&self) -> &[Str] {
&self.prog.names[..self.prog.names.len()]
}
}

impl Matcher {
/// 1-based capture group index for `name`, or `None` if no group has that name.
pub fn capture_index(&self, name: &str) -> Option<u64> {
pike_name_index(&self.prog.names, name)
}
}

impl Matcher {
/// Whether all of `s` spells `m`'s pattern. Delegates to [[matches_bytes]].
pub fn matches(&self, s: &str) -> bool {
matches_bytes(self, s.as_bytes())
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FwdWideRes {
pub(crate) st: u64,
pub(crate) i: u64,
pub(crate) e: u32,
}

pub(crate) fn match_fwd_direct_wide(m: &Matcher, d: &[u8], i: u64, st_idx: u64) -> FwdWideRes {
let ws: WideStep = match_wide_step(m, d, i);
if ws.width == 0 {
return FwdWideRes { st: 0, i, e: 0 };
}
let trans = &m.fwd.trans[..m.fwd.trans.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
if trans.is_empty() || (trans.len() as u64 & tmask) != 0 {
return FwdWideRes { st: 0, i, e: 0 };
}
let shift: u32 = m.fwd.shift as u32 & 31;
let we: u32 = trans[(st_idx.wrapping_shl(shift as u64 as u32).wrapping_add(ws.cls) & tmask) as usize];
if we == 0 {
return FwdWideRes { st: 0, i, e: 0 };
}
let nidx: u64 = (we & STATE_MASK).wrapping_shr(shift) as u64;
FwdWideRes { st: nidx << 8u64, i: i.wrapping_add(ws.width), e: we }
}

#[cold]
pub(crate) fn matches_bytes_pike(m: &Matcher, d: &[u8]) -> bool {
let mut w: PikeWork = pike_work_for(&m.prog);
pike_matches_bytes(&m.prog, &m.alphabet, &mut w, d)
}

/// Whether all of raw byte slice `d` spells `m`'s pattern. Byte-mode matchers match raw bytes;
/// Unicode matchers step one validated UTF-8 scalar at a time and reject ill-formed UTF-8.
pub fn matches_bytes(m: &Matcher, d: &[u8]) -> bool {
if (d.len() as u64) < m.prog.min_bytes {
return false;
}
if let Some(run) = &m.prog.run {
return matches!(run_find(run, &m.alphabet, d, 0, RunQuery::Whole), Some(_));
}
if m.use_pike && (m.fwd.trans.is_empty() || needs_unicode_pike(m, d)) {
return matches_bytes_pike(m, d);
}
if m.teddy_full {
if let Some(td) = &m.teddy {
return td.matches_whole(d);
}
}
match m.lead {
LeadSkip::Exact { full: true, .. } => return rt::bytes::eq(d, m.prog.lead_lit.as_bytes()),
LeadSkip::Fold { full: true, fmask, .. } => {
return d.len() == m.prog.lead_lit.len() && eq_fold_lit(d, 0, m.prog.lead_lit.as_bytes(), fmask);
},
_ => {},
}
let accepts = &m.fwd.accepts[..m.fwd.accepts.len()];
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
let dtrans = &m.fwd.direct[..m.fwd.direct.len()];
let dmask: u64 = (dtrans.len() as u64).wrapping_sub(1);
if dtrans.len() >= 512 && (dtrans.len() as u64) <= DIRECT_MAX_ENTRIES && accepts.len() >= 2 && (dtrans.len() as u64 & dmask) == 0 && (accepts.len() as u64 & amask) == 0 {
// `dmask <= DSTATE_MASK` strips the high `DMATCH_BIT`/`DPURE_MATCH_BIT` tags on each load
// because low 8 bits of `st` are 0 and `d[i] <= 255` cannot carry into bit 8+.
let mut st: u64 = 256;
let mut i: u64 = 0;
while i < d.len() as u64 {
let e: u32 = dtrans[(st.wrapping_add(d[i as usize] as u64) & dmask) as usize] as u32;
if e < DDEAD_U32 {
st = e as u64;
i = i.wrapping_add(1);
continue;
}
if e == DDEAD_U32 {
return false;
}
let wr: FwdWideRes = match_fwd_direct_wide(m, d, i, (st & DSTATE_MASK as u64) >> 8u64);
if wr.e == 0 {
return false;
}
st = wr.st;
i = wr.i;
}
return (accepts[(((st & DSTATE_MASK as u64) >> 8u64) & amask) as usize] & (1u64 << (m.stride & 63))) != 0;
}
let trans = &m.fwd.trans[..m.fwd.trans.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
if !trans.is_empty() && accepts.len() >= 2 && (trans.len() as u64 & tmask) == 0 && (accepts.len() as u64 & amask) == 0 {
let shift: u32 = m.fwd.shift as u32 & 31;
let mut st: u32 = 1u32.wrapping_shl(shift) & STATE_MASK;
let mut i: u64 = 0;
while i < d.len() as u64 {
let b: u8 = d[i as usize];
if b < 128 {
let e: u32 = trans[((st as u64).wrapping_add(m.alphabet.ascii[b as u64 as usize] as u64) & tmask) as usize];
if e == 0 {
return false;
}
st = e & STATE_MASK;
i = i.wrapping_add(1);
} else {
let ws: WideStep = match_wide_step(m, d, i);
if ws.width == 0 {
return false;
}
let e: u32 = trans[((st as u64).wrapping_add(ws.cls) & tmask) as usize];
if e == 0 {
return false;
}
st = e & STATE_MASK;
i = i.wrapping_add(ws.width);
}
}
return (accepts[(st.wrapping_shr(shift) as u64 & amask) as usize] & (1u64 << (m.stride & 63))) != 0;
}
let mut state: u64 = 1;
let mut i: u64 = 0;
while i < d.len() as u64 {
let b: u8 = d[i as usize];
if b < 128 {
state = m.next[state.wrapping_mul(m.stride).wrapping_add(m.alphabet.ascii[b as u64 as usize] as u64) as usize] as u64;
if state == 0 {
return false;
}
i = i.wrapping_add(1);
} else {
let ws: WideStep = match_wide_step(m, d, i);
if ws.width == 0 {
return false;
}
state = m.next[state.wrapping_mul(m.stride).wrapping_add(ws.cls) as usize] as u64;
if state == 0 {
return false;
}
i = i.wrapping_add(ws.width);
}
}
(m.accepts[state as usize] & (1u64 << (m.stride & 63))) != 0
}

/// A half-open byte span: the text from `lo` up to `hi`.
#[derive(Clone, Copy, Debug)]
pub struct Span {
pub lo: u64,
pub hi: u64,
}

/// Reusable search scratch for `Matcher` paths that invoke the PikeVM (lazy, multiline,
/// mixed-anchor, runtime-fallback matchers, Unicode `\B` on non-ASCII bytes, and twin-bearing
/// `(?i)` wide matchers when U+017F or U+212A is present). Flat-DFA, counted-run, Teddy, and
/// twin-free Aho-Corasick searches allocate nothing internally and can call
/// [[Matcher.find_all_bytes_into]] directly.
#[derive(Clone, Debug)]
pub struct Scratch {
pub(crate) pike: PikeWork,
}

pub(crate) fn regex_scratch_of(pike: PikeWork) -> Scratch {
Scratch { pike }
}

pub(crate) fn regex_scratch_is_match(m: &Matcher, hay: &[u8], from: u64, sc: &mut Scratch) -> bool {
if from > hay.len() as u64 || (m.anchored && from > 0) || hay.len() as u64 - from < m.prog.min_bytes {
return false;
}
pike_is_match_bytes(&m.prog, &m.alphabet, &mut sc.pike, hay, from)
}

pub(crate) fn regex_scratch_find(m: &Matcher, hay: &[u8], from: u64, sc: &mut Scratch) -> Option<Span> {
pike_search_with(m, hay, from, &mut sc.pike)
}

pub(crate) fn find_all_pike_into(m: &Matcher, d: &[u8], byte_step: bool, w: &mut PikeWork, out: &mut Vec<Span>) {
if !m.use_pike || !has_match_dfa(m) || needs_unicode_pike(m, d) {
pike_find_all_first_into(&m.prog, &m.alphabet, w, d, byte_step, out);
return;
}
let bs: bool = byte_step || m.prog.byte_mode;
let mut at: u64 = 0;
let mut last_end: Option<u64> = None;
while at <= d.len() as u64 {
if m.anchored && at > 0 {
break;
}
match lazy_pike_find(m, d, at, bs, w) {
Some(sp) => {
if sp.lo == sp.hi && last_end == Some(sp.hi) {
at = pike_step_empty_mode(d, sp.lo, bs);
} else {
out.push(sp);
last_end = Some(sp.hi);
at = pike_advance_mode(d, sp, bs);
}
},
None => break,
}
}
}

pub(crate) fn regex_scratch_find_all(m: &Matcher, hay: &[u8], sc: &mut Scratch, out: &mut Vec<Span>) {
find_all_pike_into(m, hay, false, &mut sc.pike, out);
}

impl Scratch {
/// Empty reusable search scratch (zero heap allocations; grows lazily on the first PikeVM search).
pub fn new() -> Scratch {
regex_scratch_of(pike_work_empty())
}
}

impl Matcher {
/// Reusable search scratch sized for `m` (empty when `m` does not route through the PikeVM).
pub fn scratch(&self) -> Scratch {
regex_scratch_of(if self.use_pike || self.has_uni_nwb {
pike_work_for(&self.prog)
} else {
pike_work_empty()
})
}
}

/// Whether `m`'s pattern matches anywhere in `s`.
pub fn is_match(m: &Matcher, s: &str) -> bool {
m.is_match_bytes_at(s.as_bytes(), 0)
}

/// First match of `m` inside `s` using the same tie break as `find_all`. A whole-input
/// `^` pins the start to byte 0.
pub fn find(m: &Matcher, s: &str) -> Option<Span> {
m.find_bytes_at(s.as_bytes(), 0)
}

/// The leftmost match of `m` inside `s` starting at or after byte `from`.
pub fn find_at(m: &Matcher, s: &str, from: u64) -> Option<Span> {
m.find_bytes_at(s.as_bytes(), from)
}

/// Every non-overlapping leftmost-longest match of `m` in `s`, in order (leftmost-first when
/// lazy, multiline, or routed through PikeVM or a wide literal alternation). An empty match
/// immediately adjacent to the end of the previous non-empty match is suppressed (matching
/// `ripgrep` / Rust `regex`), and an empty match advances one scalar so the scan always ends.
pub fn find_all(m: &Matcher, s: &str) -> Vec<Span> {
find_all_bytes(m, s.as_bytes())
}

impl Matcher {
/// Whether `m`'s pattern matches any valid UTF-8 span inside the raw bytes `hay` starting at or
/// after byte `from`, preserving full anchor and word-boundary context before `from` (`^` stays
/// pinned to byte 0, `$` to `hay.len`, and `\b`/`\B` inspect bytes preceding `from`). Returns
/// `false` when `from > hay.len`.
pub fn is_match_bytes_at(&self, hay: &[u8], from: u64) -> bool {
if from > hay.len() as u64 {
return false;
}
if self.anchored && from > 0 {
return false;
}
if let Some(run) = &self.prog.run {
return matches!(run_find(run, &self.alphabet, hay, from, RunQuery::Any), Some(_));
}
if needs_unicode_pike(self, hay) {
return matches!(pike_search(self, hay, from), Some(_));
}
let start: u64 = if self.prog.byte_mode {
from
} else {
align_utf8_ceil(hay, from)
};
if hay.len() as u64 - start < self.prog.min_bytes {
return false;
}
if let Some(td) = &self.teddy {
if self.teddy_full {
return if start == 0 {
td.is_match(hay)
} else {
matches!(td.find_at(hay, start), Some(_))
};
}
if !self.anchored && (!self.use_pike || has_match_dfa(self)) {
if !self.un.trans.is_empty() {
return matches!(match_un_teddy(self, td, hay, start, true), FwdStep::Match(_));
}
if !self.fwd.trans.is_empty() {
return matches!(search_teddy_fwd(self, td, hay, start), Some(_));
}
}
}
match self.lead {
LeadSkip::Exact { full: true, o1, c1, o2, c2 } => {
let lit = self.prog.lead_lit.as_bytes();
if lit.len() >= 2 && hay.len() as u64 - start >= 128 && o1 < lit.len() as u64 && o2 < lit.len() as u64 {
return find_exact_rare_simd(hay, start, lit, o1, c1, o2, c2) < hay.len() as u64;
}
return rt::bytes::find(hay, start, hay.len() as u64, lit) < hay.len() as u64;
},
LeadSkip::Fold { full: true, o1, c1, m1, o2, c2, m2, fmask } => {
return lead_fold_next(hay, start, self.prog.lead_lit.as_bytes(), o1, c1, m1, o2, c2, m2, fmask) < hay.len() as u64;
},
_ => {},
}
if self.anchored && !self.fwd.trans.is_empty() && !(self.use_pike && lazy_skip_anc_dfa(self, hay.len() as u64)) {
return match_run_anchored(self, hay);
}
if !self.anchored && !self.un.trans.is_empty() {
return match_run_unanchored(self, hay, start);
}
if self.use_pike && (self.anchored || matches!(self.wide, None)) {
let mut w: PikeWork = pike_work_empty();
return pike_is_match_bytes(&self.prog, &self.alphabet, &mut w, hay, start);
}
matches!(search_at(self, hay, start, false), Some(_))
}
}

impl Matcher {
/// Like [[Matcher.is_match_bytes_at]], reusing `scratch` and stopping at the first match
/// without recording capture groups (including on leftmost-longest PikeVM matchers). Twin-bearing
/// wide matchers still record the two whole-match slots inside each bounded fold-twin window.
pub fn is_match_bytes_at_scratch(&self, hay: &[u8], from: u64, scratch: &mut Scratch) -> bool {
if needs_unicode_pike(self, hay) || (self.use_pike && (!has_match_dfa(self) || lazy_skip_anc_dfa(self, hay.len() as u64)) && matches!(self.prog.run, None) && (self.anchored || matches!(self.wide, None))) {
return regex_scratch_is_match(self, hay, from, scratch);
}
if !self.anchored && matches!(self.prog.run, None) && let Some(ac) = &self.wide && !matches!(ac.fold_twins, AcFoldTwins::AsciiOnly) {
if from > hay.len() as u64 {
return false;
}
let start = if self.prog.byte_mode {
from
} else {
align_utf8_ceil(hay, from)
};
if hay.len() as u64 - start < self.prog.min_bytes {
return false;
}
return match ac_find_pike_scratch(ac, self, hay, start, &mut scratch.pike) {
Some(_) => true,
None => false,
};
}
self.is_match_bytes_at(hay, from)
}
}

/// Whether `m`'s pattern matches any valid UTF-8 span inside the raw bytes `d`. Ill-formed UTF-8
/// bytes never match any scalar class (`.`, `\w`, `\s`, `\S`, `[^a]`) and break in-flight matches
/// (resetting an unanchored scan to start state / non-word context, or stopping an anchored scan),
/// while valid UTF-8 spans elsewhere in `d` still match (like `ripgrep`).
pub fn is_match_bytes(m: &Matcher, d: &[u8]) -> bool {
m.is_match_bytes_at(d, 0)
}

impl Matcher {
/// Leftmost-longest valid UTF-8 match of `m` inside raw bytes `hay` starting at or after byte
/// `from`, preserving full anchor and word-boundary context before `from` (`^` stays pinned to
/// byte 0, `$` to `hay.len`, and `\b`/`\B` inspect bytes preceding `from`). Returns `None` when
/// `from > hay.len`; `from == hay.len` still matches empty anchors such as `$` or `\b`. In Unicode
/// mode, a `from` inside a valid multi-byte UTF-8 scalar advances to the next scalar boundary.
pub fn find_bytes_at(&self, hay: &[u8], from: u64) -> Option<Span> {
search(self, hay, from)
}
}

impl Matcher {
/// Like [[Matcher.find_bytes_at]], reusing `scratch` when `m` executes via the PikeVM.
pub fn find_bytes_at_scratch(&self, hay: &[u8], from: u64, scratch: &mut Scratch) -> Option<Span> {
if needs_unicode_pike(self, hay) {
return regex_scratch_find(self, hay, from, scratch);
}
if self.use_pike && matches!(self.prog.run, None) && (self.anchored || matches!(self.wide, None)) {
return regex_scratch_find(self, hay, from, scratch);
}
if !self.anchored && matches!(self.prog.run, None) && let Some(ac) = &self.wide && !matches!(ac.fold_twins, AcFoldTwins::AsciiOnly) {
if from > hay.len() as u64 {
return None;
}
let start = if self.prog.byte_mode {
from
} else {
align_utf8_ceil(hay, from)
};
if hay.len() as u64 - start < self.prog.min_bytes {
return None;
}
return ac_find_pike_scratch(ac, self, hay, start, &mut scratch.pike);
}
search_at(self, hay, from, false)
}
}

/// Leftmost-longest valid UTF-8 match of `m` inside raw bytes `d`, skipping ill-formed UTF-8
/// bytes without rejecting unrelated valid spans elsewhere in `d`. `^` stays pinned to byte 0 and
/// `$` stays pinned to `d.len`.
pub fn find_bytes(m: &Matcher, d: &[u8]) -> Option<Span> {
m.find_bytes_at(d, 0)
}

/// Whether `m` matches the empty string anchored strictly at byte `at` in `d`, in O(1) without
/// scanning forward. Returns `false` immediately whenever `m` cannot match zero bytes.
pub fn matches_empty_at(m: &Matcher, d: &[u8], at: u64) -> bool {
if at > d.len() as u64 || m.prog.min_bytes > 0 {
return false;
}
if m.anchored && at > 0 {
return false;
}
if (!m.use_pike || !m.fwd.trans.is_empty()) && !m.has_uni_nwb && m.fwd.accepts.len() > 1 {
let init: u64 = if m.word_start != 1 && match_prev_word_bytes(m, d, at) {
m.word_start
} else {
1
};
let acc: u64 = m.fwd.accepts[init as usize];
return acc != 0 && match_accept(m, acc, init, false, d, at);
}
pike_matches_empty_at(&m.prog, &m.alphabet, d, at)
}

impl Matcher {
/// Appends every non-overlapping match of `m` inside raw bytes `hay` to `out`, in the same order
/// and with the same empty-match rules as [[find_all_bytes]]. Call `out.clear()` beforehand to
/// reuse `out`'s backing buffer across lines or chunks; flat-DFA, counted-run, Teddy, and
/// Aho-Corasick matchers allocate nothing once `out` has capacity, except twin-bearing `(?i)`
/// wide matchers, which allocate `PikeWork` when U+017F or U+212A is present in `hay`.
pub fn find_all_bytes_into(&self, hay: &[u8], out: &mut Vec<Span>) {
find_all_mode_into(self, hay, false, out);
}
}

impl Matcher {
/// Like [[Matcher.find_all_bytes_into]], reusing `scratch` when `m` executes via the PikeVM
/// (lazy, multiline, mixed-anchor, runtime fallback, or Unicode `\B` on non-ASCII bytes).
pub fn find_all_bytes_into_scratch(&self, hay: &[u8], scratch: &mut Scratch, out: &mut Vec<Span>) {
if !self.anchored && let Some(ac) = &self.wide {
if ac_first_fold_twin(ac, hay, 0, hay.len() as u64) == hay.len() as u64 {
find_all_wide_into(self, ac, hay, false, out);
} else {
find_all_wide_twins_into(self, ac, hay, false, &mut scratch.pike, out);
}
return;
}
if self.use_pike || needs_unicode_pike(self, hay) {
if hay.len() as u64 >= self.prog.min_bytes {
regex_scratch_find_all(self, hay, scratch, out);
}
return;
}
find_all_dfa_into(self, hay, false, out);
}
}

/// Every non-overlapping match of `m` inside raw bytes `d`, in the same order as `find_all`,
/// suppressing empty matches immediately
/// adjacent to the end of the previous non-empty match and stepping past UTF-8 scalars (or single
/// bytes under `--no-unicode` / `byte_mode`), preserving UTF-8 boundaries for replacement callers.
pub fn find_all_bytes(m: &Matcher, d: &[u8]) -> Vec<Span> {
let mut out: Vec<Span> = Vec::new();
m.find_all_bytes_into(d, &mut out);
out
}

/// Raw-byte twin of `find_all_bytes` for `rg`-compatible searchers: an empty match always steps
/// one byte and never snaps to a scalar boundary, matching `rg`'s bytes-mode span offsets.
pub fn find_all_bytes_raw(m: &Matcher, d: &[u8]) -> Vec<Span> {
let mut out: Vec<Span> = Vec::new();
find_all_mode_into(m, d, true, &mut out);
out
}

pub(crate) fn find_all_wide_into(m: &Matcher, ac: &AhoCorasick, d: &[u8], byte_step: bool, out: &mut Vec<Span>) {
let mut at: u64 = 0;
while at < d.len() as u64 {
match ac.find_at_mode(m, d, at, m.longest) {
Some(sp) => {
out.push(sp);
at = if sp.hi > at {
sp.hi
} else if byte_step {
at + 1
} else {
align_utf8_ceil(d, at + 1)
};
},
None => break,
}
}
}

/// Twin-bearing wide `find_all`: scan bounded twin windows with PikeVM, AC between them.
pub(crate) fn find_all_wide_twins_into(m: &Matcher, ac: &AhoCorasick, d: &[u8], byte_step: bool, w: &mut PikeWork, out: &mut Vec<Span>) {
let mut at: u64 = 0;
while at < d.len() as u64 {
match ac_find_pike_scratch(ac, m, d, at, w) {
Some(sp) => {
out.push(sp);
at = if sp.hi > at {
sp.hi
} else if byte_step {
at + 1
} else {
align_utf8_ceil(d, at + 1)
};
},
None => break,
}
}
}

/// `find_all` into `out` for both haystack kinds: `byte_step` true addresses `d` in bytes, false in scalars.
pub(crate) fn find_all_mode_into(m: &Matcher, d: &[u8], byte_step: bool, out: &mut Vec<Span>) {
if !m.anchored && let Some(ac) = &m.wide {
if ac_first_fold_twin(ac, d, 0, d.len() as u64) == d.len() as u64 {
find_all_wide_into(m, ac, d, byte_step, out);
} else {
let mut w: PikeWork = pike_work_empty();
find_all_wide_twins_into(m, ac, d, byte_step, &mut w, out);
}
return;
}
if m.use_pike || needs_unicode_pike(m, d) {
if d.len() as u64 >= m.prog.min_bytes {
let mut w: PikeWork = pike_work_empty();
find_all_pike_into(m, d, byte_step, &mut w, out);
}
return;
}
find_all_dfa_into(m, d, byte_step, out);
}
