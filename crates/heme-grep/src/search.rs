//! `apps/bgrep/search.blood`.
use crate::*;

#[derive(Clone, Copy, Debug)]
pub struct Submatch {
pub start: u64,
pub end: u64,
}

#[derive(Debug)]
pub struct LineMatch {
pub number: u64,
pub start: u64,
pub text_end: u64,
pub full_end: u64,
pub matches: Vec<Submatch>,
}

#[derive(Debug)]
pub struct Scan {
pub lines: Vec<LineMatch>,
pub binary: bool,
}

/// How a scan filters hits: `-i` folding, `-w` boundaries, span collection, and `-r` leftmost-first spans.
#[derive(Clone, Copy, Debug)]
pub struct MatchFlags {
pub fold: bool,
pub word: bool,
pub spans: bool,
pub pike_spans: bool,
pub crlf: bool,
pub ascii_fold: bool,
pub anchor_hit: u64,
}

/// Line body end before `\n`, also stripping a preceding `\r` when `--crlf` is enabled.
#[inline]
pub(crate) fn crlf_text_end(data: &[u8], start: u64, line_end: u64, crlf: bool) -> u64 {
if crlf && line_end > start && data[(line_end - 1) as usize] == 13 {
line_end - 1
} else {
line_end
}
}

/// How leading-literal regex hits are sliced before DFA verification (makes anchored + tail invalid).
#[derive(Clone, Copy, Debug)]
pub enum LineSlice {
Anchored,
FullLine,
Tail,
}

/// `\n`, the byte that ends a line.
pub const NL: u8 = 10;

/// Sentinel for an unpopulated per-branch cursor in cached multi-needle scans.
pub(crate) const NO_POS: u64 = u64::MAX;

/// First NUL byte offset in `data`, or `data.len` when none is present (AVX2 SIMD).
#[inline]
pub fn find_nul(data: &[u8]) -> u64 {
find_nul_range(data, 0, data.len() as u64)
}

/// Whether `data` contains a NUL byte anywhere in the buffer.
#[inline]
pub fn is_binary(data: &[u8]) -> bool {
find_nul(data) < data.len() as u64
}

/// The start of the line holding byte `at`: byte after the previous newline, or 0.
#[inline]
pub fn line_begin(data: &[u8], at: u64) -> u64 {
let mut i: u64 = at;
while i >= 32 {
let base: u64 = i.wrapping_sub(32);
let pm: u32 = U8x32::load(data, base as usize).eq(U8x32::splat(NL)).bitmask();
if pm != 0 {
return base.wrapping_add(32).wrapping_sub(pm.leading_zeros() as u32 as u64);
}
i = base;
}
while i > 0 {
i = i.wrapping_sub(1);
if data[i as usize] == NL {
return i.wrapping_add(1);
}
}
0
}

/// Whether `c` is an ASCII word byte: `[A-Za-z0-9_]`.
#[inline]
pub fn is_word(c: u8) -> bool {
(c >= b'0' && c <= b'9') || (c >= b'A' && c <= b'Z') || (c >= b'a' && c <= b'z') || c == b'_'
}

/// Whether the scalar immediately before byte `start` is BOF or a valid UTF-8 non-word scalar.
#[inline]
pub fn word_left_ok(data: &[u8], start: u64) -> bool {
if start == 0 {
return true;
}
let b: u8 = data[(start - 1) as usize];
if b < 128 {
return !is_word(b);
}
let dec: DecodedScalar = decode_utf8_before(data, start);
dec.width > 0 && !heme_regex::is_word_scalar(dec.scalar)
}

/// Whether the scalar starting at byte `end` is EOF or a valid UTF-8 non-word scalar.
#[inline]
pub fn word_right_ok(data: &[u8], end: u64) -> bool {
if end >= data.len() as u64 {
return true;
}
let b: u8 = data[end as usize];
if b < 128 {
return !is_word(b);
}
let dec: DecodedScalar = decode_utf8_at(data, end);
dec.width > 0 && !heme_regex::is_word_scalar(dec.scalar)
}

/// Whether `start..end` is bounded on both sides by valid non-word Unicode scalars (or buffer edges).
/// Inline single-byte check when adjacent bytes are ASCII; decodes UTF-8 only on bytes `>= 0x80`.
#[inline]
pub fn word_ok(data: &[u8], start: u64, end: u64) -> bool {
word_left_ok(data, start) && word_right_ok(data, end)
}

#[inline]
pub fn reached_limit(count: u64, limit: Option<u64>) -> bool {
match limit {
None => false,
Some(n) => count >= n,
}
}

#[inline]
pub fn budget_spent(limit: Option<u64>) -> bool {
match limit {
None => false,
Some(n) => n == 0,
}
}

pub fn any_has_nl(needles: &Vec<Vec<u8>>) -> bool {
for i in 0..needles.len() as u64 {
let h = &needles[i as usize];
if rt::bytes::find_byte(h, 0, h.len() as u64, NL) < h.len() as u64 {
return true;
}
}
false
}

pub fn submatch_total(scan: &Scan) -> u64 {
let mut n: u64 = 0;
for i in 0..scan.lines.len() as u64 {
n = n + scan.lines[i as usize].matches.len() as u64;
}
n
}

/// Whether `submatch_total_for` should drop the zero-span 1-match floor: JSON and non-count
/// `--stats` report `0 matches` on a line whose only match was a trimmed EOF empty span, while
/// both count modes (even with `--stats`) still count it as `1` (matching `rg 16.0.0`).
#[inline]
pub fn suppress_zero_span_floor(opts: &Options) -> bool {
opts.json || (opts.stats && !is_count_mode(opts))
}

/// Counts matches for `--count-matches` / `-c -o` (non-JSON): a matched line whose sole
/// zero-width trailing `$` was trimmed on a no-trailing-NL EOF still counts as 1 (matching `rg`).
pub fn submatch_total_for(scan: &Scan, suppress_floor: bool) -> u64 {
if suppress_floor {
return submatch_total(scan);
}
let mut n: u64 = 0;
for i in 0..scan.lines.len() as u64 {
let m: u64 = scan.lines[i as usize].matches.len() as u64;
n = n + (if m == 0 {
1
} else {
m
});
}
n
}

pub fn is_regex_meta(c: u8) -> bool {
c == 94 || c == 36 || c == b'.' || c == 42 || c == b'+' || c == 63 || c == 40 || c == 41 || c == b'[' || c == b']' || c == b'{' || c == b'}' || c == 124 || c == b'\\'
}

pub fn needs_regex(query: &str) -> bool {
for i in 0..query.len() as u64 {
if is_regex_meta(query.as_bytes()[i as usize]) {
return true;
}
}
false
}

/// Returns `(lo, hi)` bounds of `query` after stripping balanced outer `(...)` / `(?:...)`.
pub fn strip_outer_parens_range(query: &str) -> (u64, u64) {
let mut lo: u64 = 0;
let mut hi: u64 = query.len() as u64;
loop {
if hi - lo < 2 || query.as_bytes()[lo as usize] != b'(' || query.as_bytes()[(hi - 1) as usize] != b')' {
return (lo, hi);
}
let inner_start: u64 = if query.as_bytes()[(lo + 1) as usize] == b'?' {
if hi - lo >= 4 && query.as_bytes()[(lo + 2) as usize] == b':' {
lo + 3
} else {
return (lo, hi);
}
} else {
lo + 1
};
let mut depth: u64 = 1;
let mut in_class: bool = false;
let mut class_start: u64 = 0;
let mut balanced_outer: bool = false;
let mut i: u64 = inner_start;
while i < hi {
let c: u8 = query.as_bytes()[i as usize];
if c == b'\\' {
i += if i + 1 < hi {
2
} else {
1
};
continue;
}
if in_class {
if c == b'[' && i + 1 < hi && query.as_bytes()[(i + 1) as usize] == b':' {
i += 2;
while i + 1 < hi && !(query.as_bytes()[i as usize] == b':' && query.as_bytes()[(i + 1) as usize] == b']') {
i += 1;
}
i += if i + 1 < hi {
2
} else {
1
};
continue;
}
if c == b']' && i > class_start {
in_class = false;
}
i += 1;
continue;
}
if c == b'[' {
in_class = true;
class_start = if i + 1 < hi && query.as_bytes()[(i + 1) as usize] == b'^' {
i + 2
} else {
i + 1
};
i += 1;
continue;
}
if c == b'(' {
depth += 1;
} else if c == b')' {
depth -= 1;
if depth == 0 {
balanced_outer = i + 1 == hi;
break;
}
}
i += 1;
}
if !balanced_outer {
return (lo, hi);
}
lo = inner_start;
hi = hi - 1;
}
}

/// Strips redundant balanced outer `(...)` and non-capturing `(?:...)` wrappers from `query`.
pub fn strip_outer_parens(query: &str) -> Str {
let (lo, hi) = strip_outer_parens_range(query);
Str::from(&query[lo as usize..hi as usize])
}

/// Whether `query` (after stripping balanced outer `(...)` / `(?:...)`) is strictly a
/// `|`-separated list of non-empty plain UTF-8 literals.
pub fn alternatives_literal(query: &str) -> bool {
let q: Str = strip_outer_parens(query);
let mut seg: u64 = 0;
for i in 0..q.len() as u64 {
let c: u8 = q.as_bytes()[i as usize];
if c == 124 {
if seg == 0 {
return false;
}
seg = 0;
} else if is_regex_meta(c) {
return false;
} else {
seg = seg + 1;
}
}
seg > 0
}

/// Line-anchored single plain literal (`^lit`, `lit$`, or `^lit$`) verified directly by SIMD
/// newline-augmented search without calling `regex.is_match_bytes` per candidate.
#[derive(Clone, Copy, Debug)]
pub enum LitAnchorKind {
Start,
End,
Whole,
}

#[derive(Clone, Debug)]
pub struct LitAnchor {
pub kind: LitAnchorKind,
pub lit: Vec<u8>,
pub aug: Vec<u8>,
pub probe: LitScanProbe,
pub fold: bool,
pub has_sk: bool,
}

pub fn try_build_lit_anchor(raw_q: &str, fold: bool) -> Option<LitAnchor> {
let (rlo, rhi) = strip_outer_parens_range(raw_q);
let mut lo: u64 = rlo;
let mut hi: u64 = rhi;
if hi - lo > 4 && raw_q[lo as usize..hi as usize].starts_with("(?m)") {
let (mlo, mhi) = strip_outer_parens_range(&raw_q[(lo + 4) as usize..hi as usize]);
let base_m: u64 = lo + 4;
lo = base_m + mlo;
hi = base_m + mhi;
}
let mut has_start: bool = false;
if hi - lo >= 2 && raw_q.as_bytes()[lo as usize] == b'^' {
has_start = true;
lo += 1;
} else if hi - lo >= 3 && raw_q.as_bytes()[lo as usize] == b'\\' && raw_q.as_bytes()[(lo + 1) as usize] == b'A' {
has_start = true;
lo += 2;
}
let mut has_end: bool = false;
if hi - lo >= 2 && raw_q.as_bytes()[(hi - 1) as usize] == b'$' {
has_end = true;
hi -= 1;
} else if hi - lo >= 3 && raw_q.as_bytes()[(hi - 2) as usize] == b'\\' && raw_q.as_bytes()[(hi - 1) as usize] == b'z' {
has_end = true;
hi -= 2;
}
let q = &raw_q[lo as usize..hi as usize];
if (!has_start && !has_end) || q.is_empty() || needs_regex(q) {
return None;
}
let lit: Vec<u8> = q.as_bytes().to_vec();
let lv = &lit[..];
if rt::bytes::find_byte(lv, 0, lv.len() as u64, NL) < lv.len() as u64 {
return None;
}
if fold && !rt::bytes::is_ascii(lv) {
return None;
}
let kind: LitAnchorKind = if has_start && has_end {
LitAnchorKind::Whole
} else if has_end {
LitAnchorKind::End
} else {
LitAnchorKind::Start
};
let mut aug: Vec<u8> = Vec::with_capacity(lv.len() + 1);
if matches!(kind, LitAnchorKind::Start) {
aug.push(NL);
for i in 0..lv.len() as u64 {
aug.push(lv[i as usize]);
}
} else {
for i in 0..lv.len() as u64 {
aug.push(lv[i as usize]);
}
aug.push(NL);
}
let probe: LitScanProbe = make_lit_probe(&aug, fold);
let (ws, wk) = needle_sk_flags(lv);
Some(LitAnchor { kind, lit, aug, probe, fold, has_sk: ws || wk })
}

#[inline]
pub(crate) fn drive_lit_anchor<S: MatchSink>(data: &[u8], la: &LitAnchor, flags: MatchFlags, limit: Option<u64>, sink: &mut S) {
if budget_spent(limit) || data.is_empty() {
return;
}
let lit = &la.lit[..];
let aug = &la.aug[..];
let n: u64 = lit.len() as u64;
if (data.len() as u64) < n {
return;
}
match la.kind {
LitAnchorKind::Start => {
let mut from: u64 = 0;
if alt_holds(data, 0, lit, la.fold) && (!flags.word || word_right_ok(data, n)) {
from = sink.on_span(data, 0, n, flags.spans, limit);
if from >= data.len() as u64 {
return;
}
if flags.spans {
let le: u64 = rt::bytes::find_byte(data, n, data.len() as u64, NL);
if le >= data.len() as u64 {
return;
}
from = le;
} else if from > 0 && data[(from - 1) as usize] == NL {
from = from - 1;
}
}
while (from + aug.len() as u64) <= data.len() as u64 {
let p: u64 = find_lit_probe(data, from, data.len() as u64, aug, la.fold, la.probe);
if p >= data.len() as u64 {
break;
}
let st: u64 = p + 1;
let en: u64 = st + n;
if flags.word && !word_right_ok(data, en) {
from = en;
continue;
}
let nxt: u64 = sink.on_span(data, st, en, flags.spans, limit);
if nxt >= data.len() as u64 {
break;
}
if flags.spans {
let le: u64 = rt::bytes::find_byte(data, en, data.len() as u64, NL);
if le >= data.len() as u64 {
break;
}
from = le;
} else {
from = if nxt > 0 && data[(nxt - 1) as usize] == NL {
nxt - 1
} else {
nxt
};
}
}
},
LitAnchorKind::End | LitAnchorKind::Whole => {
let whole: bool = matches!(la.kind, LitAnchorKind::Whole);
let mut from: u64 = 0;
while (from + aug.len() as u64) <= data.len() as u64 {
let p: u64 = find_lit_probe(data, from, data.len() as u64, aug, la.fold, la.probe);
if p >= data.len() as u64 {
break;
}
let en: u64 = p + n;
let left_ok: bool = if whole {
p == 0 || data[(p - 1) as usize] == NL
} else {
!flags.word || word_left_ok(data, p)
};
if !left_ok {
from = en + 1;
continue;
}
let nxt: u64 = sink.on_span(data, p, en, flags.spans, limit);
if nxt >= data.len() as u64 {
return;
}
from = if nxt > en {
nxt
} else {
en + 1
};
}
if data[data.len() - 1] != NL {
let eof_p: u64 = data.len() as u64 - n;
if eof_p >= from && alt_holds(data, eof_p, lit, la.fold) {
let left_ok: bool = if whole {
eof_p == 0 || data[(eof_p - 1) as usize] == NL
} else {
!flags.word || word_left_ok(data, eof_p)
};
if left_ok {
let _ = sink.on_span(data, eof_p, data.len() as u64, flags.spans, limit);
}
}
}
},
}
}

/// Total lines in `data` (empty slice has 0 lines; a trailing line without `\n` counts as 1).
pub fn count_lines(data: &[u8]) -> u64 {
if data.is_empty() {
return 0;
}
let nl: u64 = count_byte_avx2(data, NL);
if data[data.len() - 1] == NL {
nl
} else {
nl + 1
}
}

pub(crate) fn clamp_limit(n: u64, limit: Option<u64>) -> u64 {
match limit {
None => n,
Some(lim) => if n < lim {
n
} else {
lim
},
}
}

/// Dispatches `e` over `data` into `sink`. Returns `true` when the caller must still merge
/// empty-pattern line coverage (`-F -e foo -e ""` with submatch spans enabled).
pub(crate) fn drive_engine<S: MatchSink>(data: &[u8], e: &Engine, flags: MatchFlags, inner: Option<u64>, sink: &mut S) -> Result<bool, Errno> {
match e {
Engine::Regex { matcher, ascii_matcher, anchor, lit_anchor, hints, hint_plan, req_lits: _, req_fold: _, hint_fold, slice, fold, has_lazy: _, whole_buf_ok, non_ascii_req, dot_pair, class_pair, anchored_matcher, anchored_skip, suffix_check, alt_req_plan, min_one: _ } => {
if *non_ascii_req && rt::bytes::is_ascii(data) {
return Ok(false);
}
if let Some(la) = lit_anchor {
if (!flags.crlf || matches!(la.kind, LitAnchorKind::Start)) && (!la.fold || !la.has_sk || !data_has_ascii_fold_twin(data)) {
drive_lit_anchor(data, la, MatchFlags { fold: *fold, ..flags }, inner, sink);
return Ok(false);
}
}
if let Some(dp) = *dot_pair {
drive_regex_dot_pair(data, matcher, ascii_matcher, anchor, dp, MatchFlags { fold: *hint_fold, ..flags }, inner, sink);
return Ok(false);
}
if let Some(cp) = *class_pair {
drive_regex_class_pair(data, matcher, ascii_matcher, anchor, cp, MatchFlags { fold: *hint_fold, ..flags }, inner, sink);
return Ok(false);
}
if !flags.spans && !flags.word && !flags.crlf && !*hint_fold && matches!(*slice, LineSlice::Tail) && hints.len() == 1 {
if let Some(am) = anchored_matcher {
drive_regex_prefix_anchored(data, matcher, ascii_matcher, anchor, am, &hints[0], *anchored_skip, *suffix_check, alt_req_plan, MatchFlags { fold: *hint_fold, ..flags }, inner, sink);
return Ok(false);
}
}
drive_regex_block(data, matcher, ascii_matcher, anchor, hints, hint_plan, alt_req_plan, *slice, MatchFlags { fold: *hint_fold, ..flags }, inner, *whole_buf_ok, sink);
Ok(false)
},
Engine::Pcre { matcher, fold } => {
drive_pcre_block(data, matcher, MatchFlags { fold: *fold, ..flags }, inner, sink)?;
Ok(false)
},
Engine::Literal { needle, fold, fold_needle, probe, has_nl } => {
let nflags: MatchFlags = MatchFlags { fold: *fold, ..flags };
match *probe {
Some(cached_probe) => drive_literal_cached_with(data, needle, fold_needle, Some(cached_probe), *has_nl, nflags, inner, sink),
None => drive_literal_with(data, needle, fold_needle, nflags, inner, sink),
}
Ok(false)
},
Engine::Literals { plan, fold_needles, has_empty, probe, has_nl, sk_teddy } => {
let lflags: MatchFlags = MatchFlags { fold: plan.fold, ..flags };
if *has_empty && !lflags.word && (!lflags.spans || plan.needles.is_empty()) {
sink.on_empty(data, lflags.spans, lflags.ascii_fold, inner);
Ok(false)
} else if plan.needles.is_empty() {
Ok(false)
} else {
if plan.needles.len() == 1 {
let one = &plan.needles[0];
if lflags.fold && !lflags.ascii_fold && fold_needles.len() == 1 && !rt::bytes::is_ascii(one) {
drive_literal_uni_fold(data, &fold_needles[0], lflags, inner, sink);
} else {
drive_literal_cached_with(data, one, &None, *probe, *has_nl, lflags, inner, sink);
}
} else if plan.fold && !lflags.ascii_fold && any_needs_uni_fold(&plan.needles) {
let ascii_fast: bool = all_needles_ascii(&plan.needles) && (matches!(sk_teddy, None) || plan.needles.len() > 4) && !data_has_ascii_fold_twin(data);
if ascii_fast {
drive_alternation_plan(data, plan, lflags, inner, sink);
} else if let Some(td) = sk_teddy {
drive_sk_teddy(data, td, fold_needles, lflags, inner, sink);
} else {
drive_literals_uni_fold(data, &plan.needles, fold_needles, lflags, inner, sink);
}
} else {
drive_alternation_plan(data, plan, lflags, inner, sink);
}
Ok(*has_empty && !lflags.word)
}
},
}
}

/// Fast path for unbounded non-word single-literal line counting (exact, ASCII-folded, and `-v`).
#[inline]
pub(crate) fn try_count_exact_literal(data: &[u8], opts: &Options, e: &Engine, limit: Option<u64>) -> Option<u64> {
if opts.word || !matches!(limit, None) || data.len() < 64 {
return None;
}
let Engine::Literal { needle, fold, probe, has_nl, .. } = e else {
return None;
};
if needle.is_empty() {
return None;
}
let nv = needle;
let matched: u64 = if *fold {
if !rt::bytes::is_ascii(nv) {
return None;
}
if !query_no_unicode(opts) && needs_uni_fold(nv) {
let (want_s, want_k) = needle_sk_flags(nv);
if next_ascii_fold_twin_for(data, 1, data.len() as u64, want_s, want_k) < data.len() as u64 {
return None;
}
}
let pr: LitScanProbe = match *probe {
Some(p) => if *has_nl {
return None;
} else {
p
},
None => if rt::bytes::find_byte(nv, 0, nv.len() as u64, NL) < nv.len() as u64 {
return None;
} else {
make_lit_probe(nv, true)
},
};
count_lit_fold_lines_simd(data, nv, pr)
} else {
let pr: LitScanProbe = match *probe {
Some(p) => if *has_nl {
return None;
} else {
p
},
None => if rt::bytes::find_byte(nv, 0, nv.len() as u64, NL) < nv.len() as u64 {
return None;
} else {
make_lit_probe(nv, false)
},
};
count_literal_lines_simd(data, nv, pr)
};
if opts.invert {
let total: u64 = count_lines(data);
Some(if total > matched {
total - matched
} else {
0
})
} else {
Some(matched)
}
}

/// Counts matching lines in `data` with zero `Vec<LineMatch>` allocation and zero eager line-number
/// tracking, applying `-v` and `limit` (`Some(1)` for `-l`/`-q`).
pub fn count_block(data: &[u8], opts: &Options, e: &Engine, limit: Option<u64>) -> Result<u64, Errno> {
if budget_spent(limit) || data.is_empty() {
return Ok(0);
}
if let Some(n) = try_count_exact_literal(data, opts, e, limit) {
return Ok(n);
}
if opts.invert {
if let Some(pair) = single_byte_invert_pair(e, opts.word) {
return Ok(clamp_limit(count_invert_byte_avx2(data, pair.0, pair.1), limit));
}
}
let inner: Option<u64> = if opts.invert {
None
} else {
limit
};
let flags: MatchFlags = MatchFlags { fold: opts.ignore_case, word: opts.word, spans: false, crlf: opts.crlf, ascii_fold: query_no_unicode(opts), pike_spans: false, anchor_hit: u64::MAX };
let mut sink: CountSink = CountSink { count: 0 };
let _ = drive_engine(data, e, flags, inner, &mut sink)?;
if opts.invert {
let total: u64 = count_lines(data);
let non: u64 = if total > sink.count {
total - sink.count
} else {
0
};
Ok(clamp_limit(non, limit))
} else {
Ok(sink.count)
}
}

pub(crate) fn opts_needs_pike_spans(opts: &Options, e: &Engine) -> bool {
match e {
Engine::Regex { has_lazy, .. } => {
if *has_lazy {
return true;
}
if matches!(opts.replace, Some(_)) || opts.patterns.len() > 1 {
return true;
}
if opts.fixed {
return false;
}
let q: &str = if opts.patterns.len() == 1 {
&opts.patterns[0]
} else {
&opts.query
};
pattern_needs_pike_spans_fold(q, opts.ignore_case)
},
_ => false,
}
}

pub(crate) fn scan_block_impl(data: &[u8], opts: &Options, e: &Engine, limit: Option<u64>, spans: bool, line_cap: u64, do_invert: bool) -> Result<Scan, Errno> {
let inner: Option<u64> = if do_invert {
None
} else {
limit
};
let pike_spans: bool = spans && opts_needs_pike_spans(opts, e);
let flags: MatchFlags = MatchFlags { fold: opts.ignore_case, word: opts.word, spans, pike_spans, crlf: opts.crlf, ascii_fold: query_no_unicode(opts), anchor_hit: u64::MAX };
let mut sink: CollectSink = CollectSink::new();
sink.line_cap = line_cap;
sink.crlf = opts.crlf;
let merge: bool = drive_engine(data, e, flags, inner, &mut sink)?;
let raw: Scan = Scan { lines: sink.lines, binary: false };
let base: Scan = if merge {
merge_empty_lines(data, &raw, inner, opts.crlf)
} else {
raw
};
if do_invert {
Ok(invert(data, &base, limit))
} else {
Ok(base)
}
}

/// Scans one block with `e`, applying `-v` afterwards so `-m` counts printed lines.
pub fn scan_block(data: &[u8], opts: &Options, e: &Engine, limit: Option<u64>, spans: bool) -> Result<Scan, Errno> {
scan_block_impl(data, opts, e, limit, spans, 0, opts.invert)
}

/// Positive-only [[scan_block]] (ignores `opts.invert` without cloning `Options`): used by
/// `--passthru -v` to keep real submatches on pattern-matching lines.
pub fn scan_block_positive(data: &[u8], opts: &Options, e: &Engine, limit: Option<u64>, spans: bool) -> Result<Scan, Errno> {
scan_block_impl(data, opts, e, limit, spans, 0, false)
}

/// Scans one block with the record scanner under `--null-data` and the line scanner otherwise, so
/// streamed callers stay framing-agnostic while the newline hot path keeps one predictable branch.
#[inline]
pub fn scan_part(data: &[u8], opts: &Options, e: &Engine, limit: Option<u64>, spans: bool) -> Result<Scan, Errno> {
if opts.null_data {
return scan_records(data, opts, e, limit, spans);
}
scan_block(data, opts, e, limit, spans)
}

/// Positive-only [[scan_part]] (ignores `opts.invert` without cloning `Options`).
#[inline]
pub fn scan_part_positive(data: &[u8], opts: &Options, e: &Engine, limit: Option<u64>, spans: bool) -> Result<Scan, Errno> {
if opts.null_data {
return scan_records_positive(data, opts, e, limit, spans);
}
scan_block_positive(data, opts, e, limit, spans)
}

/// Counts matching records under `--null-data` and matching lines otherwise ([[count_block]]).
#[inline]
pub fn count_part(data: &[u8], opts: &Options, e: &Engine, limit: Option<u64>) -> Result<u64, Errno> {
if opts.null_data {
let found: Scan = scan_records(data, opts, e, limit, false)?;
return Ok(found.lines.len() as u64);
}
count_block(data, opts, e, limit)
}

/// Interleaves non-empty literal spans appearing strictly before `""` with zero-width empty
/// matches using ripgrep's exact leftmost-first stepping rule (one empty match per byte, skipping a
/// zero-width match immediately after a non-empty match and omitting the trailing EOF zero-width
/// match when `!has_nl`).
pub(crate) fn merge_empty_line_spans(line: &[u8], has_nl: bool, subs: &[Submatch]) -> Vec<Submatch> {
let mut out: Vec<Submatch> = Vec::with_capacity(line.len() + 1);
let mut pos: u64 = 0;
let mut si: u64 = 0;
let mut has_last_ne: bool = false;
let mut last_ne_end: u64 = 0;
loop {
while si < subs.len() as u64 && subs[si as usize].start < pos {
si += 1;
}
if si < subs.len() as u64 && subs[si as usize].start == pos {
let sm: Submatch = subs[si as usize];
out.push(sm);
pos = sm.end;
has_last_ne = true;
last_ne_end = pos;
si += 1;
continue;
}
if pos == line.len() as u64 && !has_nl {
break;
}
if !has_last_ne || pos != last_ne_end {
out.push(Submatch { start: pos, end: pos });
}
if pos >= line.len() as u64 {
break;
}
pos += 1;
}
out
}

/// Merges non-empty literal spans with empty-pattern matches (`-F -e foo -e ""`) across every
/// line in `data`, preserving exact leftmost-first branch priority and empty stepping.
pub(crate) fn merge_empty_lines(data: &[u8], non_empty: &Scan, limit: Option<u64>, crlf: bool) -> Scan {
let mut out: Vec<LineMatch> = Vec::new();
if budget_spent(limit) {
return Scan { lines: out, binary: false };
}
let mut at: u64 = 0;
let mut number: u64 = 1;
let mut k: u64 = 0;
while at < data.len() as u64 {
let end: u64 = rt::bytes::find_byte(data, at, data.len() as u64, NL);
let full_end: u64 = if end < data.len() as u64 {
end + 1
} else {
end
};
let has_nl: bool = full_end > end;
let te: u64 = crlf_text_end(data, at, end, crlf);
let line = &data[at as usize..te as usize];
if k < non_empty.lines.len() as u64 && non_empty.lines[k as usize].number == number {
let subs: Vec<Submatch> = merge_empty_line_spans(line, has_nl, &non_empty.lines[k as usize].matches);
out.push(LineMatch { number, start: at, text_end: te, full_end, matches: subs });
k = k + 1;
} else {
out.push(LineMatch { number, start: at, text_end: te, full_end, matches: empty_line_spans(line, has_nl) });
}
if reached_limit(out.len() as u64, limit) || (full_end == end && end == data.len() as u64) {
break;
}
at = full_end;
number = number + 1;
}
Scan { lines: out, binary: false }
}

/// Whether a pattern matches one `--null-data` record that holds no bytes: an empty record is
/// still a line, so `''`, `^$`, `a*` and `-x ''` match it while `a` and `\n` do not.
pub fn empty_record_matches(opts: &Options, e: &Engine) -> Result<bool, Errno> {
match e {
Engine::Literal { needle, .. } => Ok(needle.is_empty() && !opts.word),
Engine::Literals { has_empty, .. } => Ok(*has_empty && !opts.word),
Engine::Regex { matcher, .. } => Ok(heme_regex::is_match_bytes(matcher, &[])),
Engine::Pcre { matcher, .. } => {
let mut sc: heme_regex::PcreScratch = matcher.scratch();
Ok(matches!(pcre_try_find_multi(matcher, &[], 0, &mut sc)?, Some(..)))
},
}
}

/// Scans a whole file, rejecting inputs containing any NUL byte unless `-a`/`--text` is set.
pub fn scan_whole(data: &[u8], opts: &Options, e: &Engine, limit: Option<u64>, spans: bool) -> Result<Scan, Errno> {
if !opts.text && is_binary(data) {
Ok(Scan { lines: Vec::new(), binary: true })
} else {
scan_block(data, opts, e, limit, spans)
}
}
