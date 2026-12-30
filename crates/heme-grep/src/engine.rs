//! `apps/bgrep/engine.blood`.
use crate::*;

/// The matcher one query needs: a single literal, multiple fixed literals, or a compiled Unicode
/// regex DFA paired with an optional flat ASCII fast-path DFA.
#[derive(Clone, Debug)]
pub enum Engine {
Literal { needle: Vec<u8>, fold: bool, fold_needle: Option<FoldNeedle>, probe: Option<LitScanProbe>, has_nl: bool },
Literals { plan: AltPlan, fold_needles: Vec<FoldNeedle>, has_empty: bool, probe: Option<LitScanProbe>, has_nl: bool, sk_teddy: Option<heme_regex::Teddy> },
Regex { matcher: heme_regex::Matcher, ascii_matcher: Option<heme_regex::Matcher>, anchor: Option<AnchorWindow>, lit_anchor: Option<LitAnchor>, hints: Vec<Vec<u8>>, hint_plan: Option<AltPlan>, req_lits: Vec<Vec<u8>>, req_fold: bool, hint_fold: bool, slice: LineSlice, fold: bool, has_lazy: bool, whole_buf_ok: bool, non_ascii_req: bool, dot_pair: Option<DotPair>, class_pair: Option<ClassPair>, anchored_matcher: Option<heme_regex::Matcher>, anchored_skip: u64, suffix_check: Option<SuffixCheck>, alt_req_plan: Option<AltPlan>, min_one: bool },
Pcre { matcher: heme_regex::PcreMatcher, fold: bool },
}

/// A Unicode fold needle exists only while Unicode mode is on: under `--no-unicode` the literal
/// keeps its ASCII twin walk (`fold`), never the `ſ`/`K` one.
pub(crate) fn make_literal_engine(needle: Vec<u8>, fold: bool, no_unicode: bool) -> Engine {
let fold_needle: Option<FoldNeedle> = if fold && !no_unicode && needs_uni_fold(&needle) {
build_fold_needle(&needle)
} else {
None
};
let nv = &needle[..];
let probe: Option<LitScanProbe> = Some(make_lit_probe(nv, fold));
let has_nl: bool = rt::bytes::find_byte(nv, 0, nv.len() as u64, NL) < nv.len() as u64;
Engine::Literal { needle, fold, fold_needle, probe, has_nl }
}

pub(crate) fn make_literals_engine(needles: &Vec<Vec<u8>>, fold: bool, has_empty: bool, no_unicode: bool) -> Engine {
let fold_needles: Vec<FoldNeedle> = if fold && !no_unicode && any_needs_uni_fold(needles) {
build_fold_needles(needles)
} else {
Vec::new()
};
let probe: Option<LitScanProbe> = if needles.len() == 1 {
Some(make_lit_probe(&needles[0], fold))
} else {
None
};
let has_nl: bool = if needles.len() == 1 {
let n = &needles[0];
rt::bytes::find_byte(n, 0, n.len() as u64, NL) < n.len() as u64
} else {
false
};
let sk_teddy: Option<heme_regex::Teddy> = if fold && !no_unicode && needles.len() >= 2 && all_needles_ascii(needles) && any_needs_uni_fold(needles) {
build_sk_teddy(needles)
} else {
None
};
Engine::Literals { plan: AltPlan::build(needles, fold), fold_needles, has_empty, probe, has_nl, sk_teddy }
}

/// Compact inline byte-range precheck (up to 6 fixed-offset ASCII ranges, narrowest first) run
/// before the anchored flat DFA in `drive_regex_prefix_anchored`.
#[derive(Clone, Copy, Debug)]
pub struct SuffixCheck {
pub exact: bool,
pub min_len: u8,
pub n: u8,
pub offs: [u8; 6],
pub los: [u8; 6],
pub his: [u8; 6],
}

pub(crate) fn count_sk_bytes(nv: &[u8]) -> u64 {
let mut sk: u64 = 0;
for j in 0u64..nv.len() as u64 {
let b: u8 = nv[j as usize] | 32;
if b == b's' || b == b'k' {
sk += 1;
}
}
sk
}

/// Expands pure-ASCII `-i` alternation needles across `s`/`S`/`ſ` and `k`/`K`/`K` in arm order
/// when the expanded set fits within Teddy's 64-literal budget.
pub(crate) fn build_sk_teddy(needles: &Vec<Vec<u8>>) -> Option<heme_regex::Teddy> {
let mut total: u64 = 0;
for i in 0u64..needles.len() as u64 {
let nv = &needles[i as usize];
if nv.is_empty() {
return None;
}
let sk: u64 = count_sk_bytes(nv);
if sk > 6 || total + (1u64 << sk) > 64 {
return None;
}
total += 1u64 << sk;
}
if total < 2 {
return None;
}
let mut expanded: Vec<Vec<u8>> = Vec::with_capacity(total as usize);
for i in 0u64..needles.len() as u64 {
let nv = &needles[i as usize];
let sk: u64 = count_sk_bytes(nv);
for mask in 0u64..(1u64 << sk) {
let mut out: Vec<u8> = Vec::with_capacity((nv.len() as u64 + sk * 2) as usize);
let mut bit: u64 = 1;
for j in 0u64..nv.len() as u64 {
let b: u8 = nv[j as usize];
let lb: u8 = b | 32;
if lb == b's' {
if (mask & bit) != 0 {
out.push(0xC5);
out.push(0xBF);
} else {
out.push(b's');
}
bit = bit << 1u64;
} else if lb == b'k' {
if (mask & bit) != 0 {
out.push(0xE2);
out.push(0x84);
out.push(0xAA);
} else {
out.push(b'k');
}
bit = bit << 1u64;
} else {
out.push(b);
}
}
expanded.push(out);
}
}
heme_regex::Teddy::from_vecs(&expanded, true)
}

pub(crate) fn is_quant_byte(b: u8) -> bool {
b == b'?' || b == b'*' || b == b'+' || b == b'{'
}

pub(crate) fn is_class_range_special(b: u8) -> bool {
b == b'\\' || b == b'[' || b == b']' || b == b'-' || b == b'&' || b == b'~'
}

/// Returns the index after the `[...]` class at `open`, tracking leading `]`, `[:...:]`, and nested depth.
pub(crate) fn skip_char_class(pat: &str, open: u64) -> Option<u64> {
let mut i: u64 = open + 1;
if i < pat.len() as u64 && pat.as_bytes()[i as usize] == b'^' {
i += 1;
}
let mut depth: u64 = 1;
let mut first: bool = true;
while i < pat.len() as u64 {
let c: u8 = pat.as_bytes()[i as usize];
if c == b'\\' {
i += if i + 1 < pat.len() as u64 {
2
} else {
1
};
first = false;
continue;
}
if c == b']' && !first {
depth -= 1;
i += 1;
if depth == 0 {
return Some(i);
}
first = false;
continue;
}
if c == b'[' {
if i + 1 < pat.len() as u64 && pat.as_bytes()[(i + 1) as usize] == b':' {
let mut j: u64 = i + 2;
if j < pat.len() as u64 && pat.as_bytes()[j as usize] == b'^' {
j += 1;
}
while j < pat.len() as u64 {
let b: u8 = pat.as_bytes()[j as usize];
if b == b':' || b == b']' || b == b'[' || b == b'\n' {
break;
}
j += 1;
}
if j + 1 < pat.len() as u64 && pat.as_bytes()[j as usize] == b':' && pat.as_bytes()[(j + 1) as usize] == b']' {
i = j + 2;
first = false;
continue;
}
}
depth += 1;
first = true;
i += 1;
if i < pat.len() as u64 && pat.as_bytes()[i as usize] == b'^' {
i += 1;
}
continue;
}
first = false;
i += 1;
}
None
}

/// Bit 0: unescaped top-level `|` at depth 0; bit 1: any `(?...)` other than `(?:...)` (`3u8` on malformed nesting).
pub(crate) fn q_scan_flags(q: &str) -> u8 {
let mut i: u64 = 0;
let mut depth: u64 = 0;
let mut flags: u8 = 0;
while i < q.len() as u64 {
let c: u8 = q.as_bytes()[i as usize];
if c == b'\\' {
i += if i + 1 < q.len() as u64 {
2
} else {
1
};
continue;
}
if c == b'[' {
let Some(nx) = skip_char_class(q, i) else {
return 3;
};
i = nx;
continue;
}
if c == b'(' {
if i + 1 < q.len() as u64 && q.as_bytes()[(i + 1) as usize] == b'?' && (i + 2 >= q.len() as u64 || q.as_bytes()[(i + 2) as usize] != b':') {
flags = flags | 2;
}
depth += 1;
} else if c == b')' {
if depth == 0 {
return 3;
}
depth -= 1;
} else if c == b'|' && depth == 0 {
flags = flags | 1;
}
i += 1;
}
if depth != 0 {
3
} else {
flags
}
}

/// Extracts up to 6 leading fixed-offset ASCII byte ranges (narrowest first) from `body`.
pub(crate) fn try_build_suffix_check(body: &str, ascii_digits: bool) -> Option<SuffixCheck> {
let mut sc: SuffixCheck = SuffixCheck { exact: false, min_len: 0, n: 0, offs: [0u8; 6], los: [0u8; 6], his: [0u8; 6] };
let mut i: u64 = 0;
let mut pos: u64 = 0;
while i < body.len() as u64 && pos < 32 {
let c: u8 = body.as_bytes()[i as usize];
let mut lo: u8 = 0;
let mut hi: u8 = 0;
if c == b'\\' && i + 1 < body.len() as u64 {
let ec: u8 = body.as_bytes()[(i + 1) as usize];
if ec == b'd' && ascii_digits {
lo = b'0';
hi = b'9';
i += 2;
} else if is_regex_meta(ec) {
lo = ec;
hi = ec;
i += 2;
} else {
break;
}
} else if c == b'[' && i + 2 < body.len() as u64 && body.as_bytes()[(i + 1) as usize] != b'^' {
let a: u8 = body.as_bytes()[(i + 1) as usize];
if a < 32 || a >= 127 || a == b'\\' || a == b'[' || a == b']' {
break;
}
if body.as_bytes()[(i + 2) as usize] == b']' {
lo = a;
hi = a;
i += 3;
} else if i + 4 < body.len() as u64 && body.as_bytes()[(i + 2) as usize] == b'-' && body.as_bytes()[(i + 4) as usize] == b']' {
let b: u8 = body.as_bytes()[(i + 3) as usize];
if b >= a && b < 127 && !is_class_range_special(a) && !is_class_range_special(b) {
lo = a;
hi = b;
i += 5;
} else {
break;
}
} else {
break;
}
} else if c >= 32 && c < 127 && !is_regex_meta(c) {
lo = c;
hi = c;
i += 1;
} else {
break;
}
let mut min_rep: u64 = 1;
let mut is_var: bool = false;
if i < body.len() as u64 {
let qc: u8 = body.as_bytes()[i as usize];
if qc == b'?' || qc == b'*' {
break;
}
if qc == b'+' {
is_var = true;
i += 1;
if i < body.len() as u64 && body.as_bytes()[i as usize] == b'?' {
i += 1;
}
if i < body.len() as u64 && is_quant_byte(body.as_bytes()[i as usize]) {
return None;
}
} else if qc == b'{' {
let mut k: u64 = i + 1;
let mut mv: u64 = 0;
let mut saw: bool = false;
while k < body.len() as u64 && body.as_bytes()[k as usize] >= b'0' && body.as_bytes()[k as usize] <= b'9' {
saw = true;
if mv <= 32 {
mv = mv * 10 + (body.as_bytes()[k as usize] - b'0') as u64;
}
k += 1;
}
if !saw || mv == 0 || mv > 32 {
break;
}
if k < body.len() as u64 && body.as_bytes()[k as usize] == b',' {
is_var = true;
k += 1;
while k < body.len() as u64 && body.as_bytes()[k as usize] >= b'0' && body.as_bytes()[k as usize] <= b'9' {
k += 1;
}
}
if k >= body.len() as u64 || body.as_bytes()[k as usize] != b'}' {
break;
}
min_rep = mv;
i = k + 1;
if i < body.len() as u64 && body.as_bytes()[i as usize] == b'?' {
i += 1;
}
if i < body.len() as u64 && is_quant_byte(body.as_bytes()[i as usize]) {
return None;
}
}
}
let span: u8 = hi - lo;
for _r in 0u64..min_rep {
if pos >= 32 {
break;
}
let cnt: u64 = sc.n as u64;
let mut ins: u64 = cnt;
while ins > 0 && (sc.his[(ins - 1) as usize] - sc.los[(ins - 1) as usize]) > span {
ins -= 1;
}
if ins < 6 {
let mut j: u64 = if cnt < 6 {
cnt
} else {
5
};
while j > ins {
sc.offs[j as usize] = sc.offs[(j - 1) as usize];
sc.los[j as usize] = sc.los[(j - 1) as usize];
sc.his[j as usize] = sc.his[(j - 1) as usize];
j -= 1;
}
sc.offs[ins as usize] = pos as u8;
sc.los[ins as usize] = lo;
sc.his[ins as usize] = hi;
if cnt < 6 {
sc.n = (cnt + 1) as u8;
}
}
pos += 1;
}
if is_var {
break;
}
}
if sc.n == 0 {
None
} else {
sc.min_len = pos as u8;
sc.exact = i == body.len() as u64 && sc.n as u64 == pos;
Some(sc)
}
}

pub(crate) fn non_ascii_skip_sound(required: bool, matcher: &heme_regex::Matcher) -> bool {
if !required {
return false;
}
let mut asc: Bytes = Bytes::with_capacity(128);
for b in 0u64..128 {
rt::push_byte(&mut asc, b as u8);
}
!heme_regex::is_match_bytes(matcher, &asc)
}

/// Parses a pattern for the engine: the pinned Unicode tables by default, and the runtime byte
/// mode under `--no-unicode`, where `.` and negated classes step single bytes, `\xFF` names the
/// raw byte, and `\w`, `\d`, `\s`, `\b` and `(?i)` cover ASCII only (an inline `(?u)` re-enables
/// Unicode).
pub(crate) fn parse_engine(text: &str, no_unicode: bool) -> Result<heme_regex::Parsed, heme_regex::Refused> {
if no_unicode {
heme_regex::parse_runtime_bytes(text)
} else {
heme_regex::parse_runtime(text)
}
}

/// Returns `(min_freq, second_min_freq)` for `lit` under `regex.BYTE_FREQ` (lower is rarer).
pub(crate) fn lit_min_freqs(lit: &[u8], fold: bool) -> (u64, u64) {
let mut m1: u64 = u64::MAX;
let mut m2: u64 = u64::MAX;
for i in 0..lit.len() as u64 {
let b: u8 = lit[i as usize];
let f: u64 = if fold {
freq_fold(b)
} else {
heme_regex::BYTE_FREQ[b as u64 as usize] as u64
};
if f < m1 {
m2 = m1;
m1 = f;
} else if f < m2 {
m2 = f;
}
}
(m1, m2)
}

/// Whether `cand` is strictly rarer than `cur` by rarest byte, second-rarest byte, then length.
pub(crate) fn lit_is_rarer(cand: &[u8], cand_fold: bool, cur: &[u8], cur_fold: bool) -> bool {
let (c1, c2) = lit_min_freqs(cand, cand_fold);
let (r1, r2) = lit_min_freqs(cur, cur_fold);
if c1 != r1 {
return c1 < r1;
}
if c2 != r2 {
return c2 < r2;
}
cand.len() > cur.len()
}

/// Order-independent equality of two literal arm sets.
pub(crate) fn alts_equal(a: &[Vec<u8>], b: &[Vec<u8>]) -> bool {
if a.len() != b.len() {
return false;
}
for i in 0..a.len() as u64 {
let av = &a[i as usize];
let found: bool = 'find_18: { for j in 0..b.len() as u64 {
let bv = &b[j as usize];
if rt::bytes::eq(av, bv) {
break 'find_18 true;
}
}
false
 };
if !found {
return false;
}
}
for i in 0..b.len() as u64 {
let bv = &b[i as usize];
let found: bool = 'find_21: { for j in 0..a.len() as u64 {
let av = &a[j as usize];
if rt::bytes::eq(av, bv) {
break 'find_21 true;
}
}
false
 };
if !found {
return false;
}
}
true
}

/// Whether every candidate arm starts with at least one non-empty hint.
pub(crate) fn alts_share_hint_prefix(cands: &[Vec<u8>], hints: &[Vec<u8>]) -> bool {
for i in 0..cands.len() as u64 {
let cv = &cands[i as usize];
let ok: bool = 'find_24: { for j in 0..hints.len() as u64 {
let hv = &hints[j as usize];
if !hv.is_empty() && cv.len() >= hv.len() && rt::bytes::eq(&cv[..hv.len()], hv) {
break 'find_24 true;
}
}
false
 };
if !ok {
return false;
}
}
true
}

/// Picks the best required-literal alternation set (`2..=8` arms) for a regex hint plan:
/// disjoint from the hint prefix first, then fewer arms, then the rarer worst arm.
pub(crate) fn pick_alt_req_plan(sets: &Vec<Vec<Str>>, hints: &Vec<Vec<u8>>) -> Option<AltPlan> {
let mut best_plan: Option<AltPlan> = None;
let mut best_disjoint: bool = false;
let mut best_n: u64 = 0;
let mut best_f: u64 = 0;
let mut have: bool = false;
for i in 0..sets.len() as u64 {
let set: Vec<Str> = rt::clone_vec(&sets[i as usize]);
let n: u64 = set.len() as u64;
if n < 2 || n > 8 {
continue;
}
let mut bs: Vec<Vec<u8>> = Vec::with_capacity(n as usize);
for a in set.iter() {
bs.push(a.as_bytes().to_vec());
}
let mut worst_f: u64 = 0;
for k in 0..bs.len() as u64 {
let bv = &bs[k as usize];
let (f1, _f2) = lit_min_freqs(bv, false);
if f1 > worst_f {
worst_f = f1;
}
}
if any_has_nl(&bs) || alts_equal(&bs, hints) {
continue;
}
let disjoint: bool = !alts_share_hint_prefix(&bs, hints);
let beats: bool = if !have {
true
} else if disjoint != best_disjoint {
disjoint
} else if n != best_n {
n < best_n
} else if worst_f != best_f {
worst_f < best_f
} else {
false
};
if beats {
let ap: AltPlan = AltPlan::build(&bs, false);
if !ap.each {
best_plan = Some(ap);
best_disjoint = disjoint;
best_n = n;
best_f = worst_f;
have = true;
}
}
}
best_plan
}

pub(crate) fn compile_regex_engine(q: &str, fold: bool, word: bool, opts: &Options) -> Result<Engine, heme_regex::Refused> {
let no_unicode: bool = query_no_unicode(opts);
// `--null-data` searches one NUL record as a single haystack, so `^`/`$` are record anchors:
// the line-shaped `^lit`/`lit$`/`-x` shortcuts (which accept a record-inner newline as a
// boundary) must stay off or `^bbb` would match inside `aaa\nbbb`.
let line_anchors: bool = !opts.null_data;
let parsed: heme_regex::Parsed = parse_engine(q, no_unicode)?;
let info: heme_regex::PatternInfo = parsed.info();
let has_lazy: bool = info.has_lazy;
let mixed_or_multi: bool = info.mixed_anchor || info.has_multiline;
let wq: Str = if word {
rt::text(&[&"(?:", &q, &")"])
} else {
rt::owned(&q)
};
let text_own__;
let text: &str = if fold {
text_own__ = rt::text(&[&"(?i)", &wq]);
&*text_own__
} else {
&wq
};
// For boolean presence, lazy quantifiers recognize the same language as greedy; clearing
// `has_lazy` lets `pkg/regex` build the flat DFA while keeping lazy ops in `prog` for PikeVM.
let matcher: heme_regex::Matcher = if word {
heme_regex::Matcher::compile(text, heme_regex::CompileOptions { unicode: !no_unicode, word: true, budget: heme_regex::BudgetMode::Runtime, ucp: false, longest: false, dialect: heme_regex::Dialect::Default })?
} else if !mixed_or_multi && has_lazy {
let mut p: heme_regex::Parsed = if !fold {
parsed.clone()
} else {
parse_engine(text, no_unicode)?
};
p.clear_lazy();
match heme_regex::Matcher::from_parsed(&p, heme_regex::CompileOptions { budget: heme_regex::BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: heme_regex::Dialect::Default }) { Ok(v) => v, Err(heme_regex::Refused { .. }) => heme_regex::Matcher::from_parsed(&parse_engine(text, no_unicode)?, heme_regex::CompileOptions { budget: heme_regex::BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: heme_regex::Dialect::Default })?, }
} else if !fold {
heme_regex::Matcher::from_parsed(&parsed, heme_regex::CompileOptions { budget: heme_regex::BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: heme_regex::Dialect::Default })?
} else {
heme_regex::Matcher::from_parsed(&parse_engine(text, no_unicode)?, heme_regex::CompileOptions { budget: heme_regex::BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: heme_regex::Dialect::Default })?
};
let mut ascii_matcher: Option<heme_regex::Matcher> = if !no_unicode && !mixed_or_multi && !matcher.has_fast_wide_class() && !matcher.uses_pike() && info.allows_ascii_fast {
match 'try_29: {
let am: heme_regex::Matcher = match compile_ascii_matcher(text, word, has_lazy) { Ok(v) => v, Err(e) => break 'try_29 Err(e) };
Ok(if am.uses_pike() {
None
} else {
Some(am)
})
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => None, }
} else {
None
};
// Derive lead/required literals and non-ASCII facts from the folded tree when `fold` is
// active: an unfolded class (such as `[ab&&Ab]`, `[ab--[^Ab]]`, or `[^[^ab][^Ab]]`) can
// shrink to a single scalar before `(?i)` widens its operands, dropping matches.
let eff_info_own__;
let eff_info: &heme_regex::PatternInfo = if fold {
eff_info_own__ = parse_engine(text, no_unicode)?.info();
&eff_info_own__
} else {
&info
};
let mut req_lits: Vec<Vec<u8>> = Vec::with_capacity(eff_info.required_literals.len());
let mut req_fold: bool = false;
for rl in eff_info.required_literals.iter() {
req_lits.push(rl.text.as_bytes().to_vec());
if rl.fold {
req_fold = true;
}
}
let mut hints: Vec<Vec<u8>> = Vec::with_capacity(eff_info.lead_literals.len());
for h in eff_info.lead_literals.iter() {
hints.push(h.as_bytes().to_vec());
}
let mut hint_fold: bool = fold;
let mut used_req_as_hints: bool = false;
if hints.is_empty() && !req_lits.is_empty() && !any_has_nl(&req_lits) {
// Use sound inner/folded required literals (e.g. `_SUSPEND`, `(?i)\bTODO(`) as a
// full-line SIMD prefilter whenever no leading literal was available.
let mut min_req: u64 = req_lits[0].len() as u64;
for rl in req_lits.iter() {
if (rl.len() as u64) < min_req {
min_req = rl.len() as u64;
}
}
if min_req >= 2 {
for rl in req_lits.iter() {
hints.push(rt::clone_vec(rl));
}
hint_fold = req_fold;
used_req_as_hints = true;
}
} else if hints.len() == 1 && req_lits.len() == 1 && !any_has_nl(&req_lits) && req_lits[0].len() >= 2 && (!req_fold || hint_fold) {
if lit_is_rarer(&req_lits[0], req_fold, &hints[0], hint_fold) {
hints.clear();
hints.push(rt::clone_vec(&req_lits[0]));
hint_fold = req_fold;
used_req_as_hints = true;
}
}
let hint_plan: Option<AltPlan> = if hints.len() >= 2 && hints.len() <= 256 && !any_has_nl(&hints) {
Some(AltPlan::build(&hints, hint_fold))
} else {
None
};
let slice: LineSlice = if used_req_as_hints {
LineSlice::FullLine
} else if info.anchored_start {
LineSlice::Anchored
} else if mixed_or_multi || word || q.contains("\\b") || q.contains("\\B") || q.contains("\\<") || q.contains("\\>") {
LineSlice::FullLine
} else {
LineSlice::Tail
};
let short_hint: bool = hints.is_empty() || (hints.len() == 1 && hints[0].len() == 1);
let whole_ok: bool = !word && !opts.word && !opts.line_regexp && !opts.crlf && !info.anchored_start && !matcher.is_anchored();
let dot_pair: Option<DotPair> = if !no_unicode && !opts.multiline && !opts.null_data && !info.can_match_newline && !mixed_or_multi && !info.has_lookaround && !matches!(matcher.prefilter(), heme_regex::Prefilter::Pair { .. }) && short_hint {
match try_build_dot_pair(q, fold) {
Some(dp) => Some(DotPair { whole: dp.whole && whole_ok, ..dp }),
None => None,
}
} else {
None
};
let class_pair: Option<ClassPair> = if (!no_unicode || !fold) && !opts.multiline && !opts.null_data && !info.can_match_newline && !mixed_or_multi && !info.has_lookaround && matches!(dot_pair, None) && !matches!(matcher.prefilter(), heme_regex::Prefilter::Pair { .. }) && short_hint {
match try_build_class_pair(q, fold) {
Some(cp) => Some(ClassPair { whole: cp.whole && whole_ok, ..cp }),
None => None,
}
} else {
None
};
if matches!(ascii_matcher, None) && matcher.has_fast_wide_class() && matches!(dot_pair, None) && matches!(class_pair, None) && !no_unicode && !mixed_or_multi && !matcher.uses_pike() && info.allows_ascii_fast && !matches!(matcher.prefilter(), heme_regex::Prefilter::Pair { .. }) && short_hint {
let pair_am: Option<heme_regex::Matcher> = match 'try_34: {
let am: heme_regex::Matcher = match compile_ascii_matcher(text, word, has_lazy) { Ok(v) => v, Err(e) => break 'try_34 Err(e) };
Ok(if !am.uses_pike() && matches!(am.prefilter(), heme_regex::Prefilter::Pair { .. }) {
Some(am)
} else {
None
})
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => None, };
ascii_matcher = pair_am;
}
let anchor: Option<AnchorWindow> = if !line_anchors || info.anchored_start || mixed_or_multi || word {
None
} else {
try_build_anchor_window(q, fold)
};
let lit_anchor: Option<LitAnchor> = if !line_anchors || info.mixed_anchor {
None
} else {
try_build_lit_anchor(q, fold)
};
let non_empty: bool = !heme_regex::is_match_bytes(&matcher, b"");
let min_one: bool = non_empty && !q.contains("\\b") && !q.contains("\\B") && !q.contains("\\<") && !q.contains("\\>");
let whole_buf_ok: bool = !info.can_match_newline && !info.anchored_start && !mixed_or_multi && !word && (matcher.has_flat_dfa() || matcher.teddy_is_full()) && parsed.allows_whole_buf() && non_empty;
// `(?i)` folds `ſ` to `s`/`S` and `K` to `k`/`K`, so the fact must be read from
// the folded tree the matcher runs; the unfolded one would skip the ASCII file that matches.
let required_non_ascii: bool = if no_unicode {
false
} else {
eff_info.required_non_ascii_atom
};
let non_ascii_req: bool = whole_buf_ok && non_ascii_skip_sound(required_non_ascii, &matcher);
let anchored_ok: bool = hints.len() == 1 && matches!(slice, LineSlice::Tail) && !matcher.is_anchored() && !info.anchored_start && !info.can_match_newline && !mixed_or_multi && !word && !opts.line_regexp && !has_lazy && !opts.crlf && !fold && !hint_fold && hints[0].len() >= 2 && rt::bytes::is_ascii(&hints[0]) && !q.contains("^") && !q.contains("$") && !q.contains("\\z") && !q.contains("\\Z") && !q.contains("\\A") && !q.contains("\\G") && !q.contains("\\b") && !q.contains("\\B") && (q_scan_flags(q) & 2) == 0;
let mut anchored_skip: u64 = 0;
let mut suffix_check: Option<SuffixCheck> = None;
let alt_req_plan: Option<AltPlan> = if hints.len() >= 1 && !mixed_or_multi && !fold && !hint_fold && !opts.fixed && opts.patterns.len() <= 1 && !opts.multiline && !opts.null_data && !opts.line_regexp && !opts.crlf {
pick_alt_req_plan(&parsed.required_literal_sets(), &hints)
} else {
None
};
let anchored_matcher: Option<heme_regex::Matcher> = if anchored_ok {
let hv = &hints[0];
let hlen: u64 = hv.len() as u64;
let no_top_alt: bool = (q_scan_flags(q) & 1) == 0;
let mut plain_pref: bool = q.len() as u64 > hlen && no_top_alt;
if plain_pref {
let mut k: u64 = 0;
while k < hlen {
let qb: u8 = q.as_bytes()[k as usize];
if qb != hv[k as usize] || !is_plain_ascii_regex_byte(qb) {
plain_pref = false;
break;
}
k += 1;
}
if plain_pref {
let nx: u8 = q.as_bytes()[hlen as usize];
if nx == b'?' || nx == b'*' || nx == b'+' || nx == b'{' || nx == b'|' {
plain_pref = false;
}
}
}
let body_a: &str = if plain_pref {
&q[hlen as usize..q.len()]
} else {
q
};
let aq: Str = rt::text(&[&"^(?:", &body_a, &")"]);
let compiled: Option<heme_regex::Matcher> = match 'try_36: {
Ok(Some(match heme_regex::Matcher::from_parsed(&(match parse_engine(&aq, no_unicode) { Ok(v) => v, Err(e) => break 'try_36 Err(e) }), heme_regex::CompileOptions { budget: heme_regex::BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: heme_regex::Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_36 Err(e) }))
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => None, };
match &compiled {
Some(am) => if am.is_anchored() && am.has_flat_dfa() {
if plain_pref {
anchored_skip = hlen;
suffix_check = try_build_suffix_check(body_a, no_unicode);
}
Some(am.clone())
} else {
None
},
None => None,
}
} else {
None
};
Ok(Engine::Regex { matcher, ascii_matcher, anchor, lit_anchor, hints, hint_plan, req_lits, req_fold, hint_fold, slice, fold, has_lazy, whole_buf_ok, non_ascii_req, dot_pair, class_pair, anchored_matcher, anchored_skip, suffix_check, alt_req_plan, min_one })
}

pub(crate) fn pattern_routes_to_pcre(pat: &str, engine: RegexEngine) -> bool {
match engine {
RegexEngine::Default => false,
RegexEngine::Auto => heme_regex::needs_pcre(pat),
RegexEngine::Pcre2 => heme_regex::pcre_only_semantics(pat),
}
}

pub(crate) fn any_routes_to_pcre(patterns: &[Str], engine: RegexEngine) -> bool {
for p in patterns.iter() {
if pattern_routes_to_pcre(p, engine) {
return true;
}
}
false
}

/// The first literal `\n` and `\r` (0x0D) `pat` spells, which line mode and `--crlf` refuse the way
/// `rg` does. A fixed string is scanned as bytes; a parsed pattern asks its own tree, and the
/// PCRE-only syntax `pkg/regex` refuses to parse falls back to its PCRE text scanner.
pub(crate) fn pcre_breaks_line(pat: &str, fixed: bool, engine: RegexEngine) -> Result<(Option<u64>, Option<u64>), heme_regex::Refused> {
let plain: bool = fixed || !needs_regex(pat);
if plain {
let nl: u64 = rt::bytes::find_byte(pat.as_bytes(), 0, pat.len() as u64, NL);
let cr: u64 = rt::bytes::find_byte(pat.as_bytes(), 0, pat.len() as u64, 13);
return Ok((if nl < pat.len() as u64 {
Some(nl)
} else {
None
}, if cr < pat.len() as u64 {
Some(cr)
} else {
None
}));
}
if pattern_routes_to_pcre(pat, engine) {
return Ok((heme_regex::pcre_literal_nl_at(pat), heme_regex::pcre_literal_cr_at(pat)));
}
if matches!(engine, RegexEngine::Default) {
let info: heme_regex::PatternInfo = heme_regex::analyze_runtime(pat)?;
return Ok((info.literal_newline_at, info.literal_cr_at));
}
let info: heme_regex::PatternInfo = match heme_regex::analyze_runtime(pat) { Ok(v) => v, Err(heme_regex::Refused { .. }) => return Ok((heme_regex::pcre_literal_nl_at(pat), heme_regex::pcre_literal_cr_at(pat))), };
Ok((info.literal_newline_at, info.literal_cr_at))
}

pub(crate) fn reject_pattern_newline(pat: &str, fixed: bool, crlf: bool, engine: RegexEngine) -> Result<(), heme_regex::Refused> {
let (nl_at, cr_at) = pcre_breaks_line(pat, fixed, engine)?;
if let Some(at) = nl_at {
return Err(heme_regex::Refused { from: at, to: at + 1, why: Str::lit("the literal \"\\n\" is not allowed in a pattern") });
}
if crlf {
if let Some(at) = cr_at {
return Err(heme_regex::Refused { from: at, to: at + 1, why: Str::lit("the literal \"\\r\" is not allowed in a pattern") });
}
};
Ok(())
}

/// The first byte `pat` spells as a literal NUL: raw bytes for a fixed string, else the span the
/// parser remembered (a class of NUL alone is a literal, `[a\x00]` and `[\x00-\x01]` are not).
pub(crate) fn pattern_nul_at(pat: &str, options: &Options) -> Result<Option<u64>, heme_regex::Refused> {
if options.fixed || !needs_regex(pat) {
let at = rt::bytes::find_byte(pat.as_bytes(), 0, pat.len() as u64, 0);
return Ok(if at < pat.len() as u64 {
Some(at)
} else {
None
});
}
if query_no_unicode(options) {
if !options.ignore_case {
return Ok(parse_engine(pat, true)?.info().literal_nul_at);
}
return Ok(match parse_engine(&rt::text(&[&"(?i)", &pat]), true)?.info().literal_nul_at {
Some(at) => Some(if at >= 4 {
at - 4
} else {
0
}),
None => None,
});
}
Ok(heme_regex::analyze_options(pat, options.ignore_case)?.literal_nul_at)
}

/// Refuses a pattern that names a NUL while NUL terminates every record (`--null-data`), the way
/// `rg` refuses "the literal \"\\0\" is not allowed in a regex". A pattern `pkg/regex` refuses for
/// another reason is left to the compiler's own fallback.
pub(crate) fn reject_pattern_nul(patterns: &[Str], opts: &Options) -> Result<(), heme_regex::Refused> {
for p in patterns.iter() {
let at_opt: Option<u64> = match pattern_nul_at(p, opts) { Ok(v) => v, Err(heme_regex::Refused { .. }) => None, };
if let Some(at) = at_opt {
return Err(heme_regex::Refused { from: at, to: at + 1, why: Str::lit("the literal \"\\0\" is not allowed in a regex") });
}
}
Ok(())
}

pub(crate) fn pcre_enabled(opts: &Options) -> bool {
matches!(opts.engine, RegexEngine::Pcre2) || matches!(opts.engine, RegexEngine::Auto)
}

/// Whether the query turns Unicode mode off (`--no-unicode` and its `--no-pcre2-unicode` alias
/// both write `opts.no_unicode`). Literal fold needles, the default regex engine and PCRE2 all
/// read this one fact, so a query can never be ASCII in one path and Unicode-folded in another.
pub fn query_no_unicode(opts: &Options) -> bool {
opts.no_unicode
}

pub(crate) fn any_needs_pcre(patterns: &[Str]) -> bool {
for p in patterns.iter() {
if heme_regex::needs_pcre(p) {
return true;
}
}
false
}

/// With implicit line anchors, only whole-haystack assertions remain AtStart/AtEnd.
pub(crate) fn pattern_has_text_anchor(pat: &str, opts: &Options) -> bool {
if !(pat.contains(r"\A") || pat.contains(r"\z") || pat.contains("(?")) {
return false;
}
let Some(parsed) = parse_engine(&rt::text(&[&"(?m)", &pat]), query_no_unicode(opts)).ok() else {
return false;
};
parsed.has_text_anchor()
}

pub(crate) fn has_text_anchor(opts: &Options) -> bool {
if opts.fixed {
return false;
}
if opts.patterns.is_empty() {
return pattern_has_text_anchor(&opts.query, opts);
}
for pat in opts.patterns.iter() {
if pattern_has_text_anchor(pat, opts) {
return true;
}
}
false
}

pub(crate) fn auto_uses_pcre(pat: &str, opts: &Options) -> bool {
(!opts.fixed && heme_regex::needs_pcre(pat)) || (opts.null_data && matches!(pattern_nul_at(pat, opts).unwrap_or(None), Some(_)))
}

/// ripgrep's slow line search emits only context after `-m`. Use the selected dialect:
/// even a literal compiled from a PCRE2 query follows that rule.
pub fn opts_extends_after_matches(opts: &Options) -> bool {
opts.multiline || opts.multiline_requested || line_extends_after_matches(opts)
}

pub(crate) fn line_extends_after_matches(opts: &Options) -> bool {
if matches!(opts.engine, RegexEngine::Pcre2) {
return false;
}
if matches!(opts.engine, RegexEngine::Auto) {
if opts.patterns.is_empty() && auto_uses_pcre(&opts.query, opts) {
return false;
}
for pat in opts.patterns.iter() {
if auto_uses_pcre(pat, opts) {
return false;
}
}
}
opts.null_data || !has_text_anchor(opts)
}

/// Whether `pat` contains an unescaped `^`, `$`, or `.` outside `[...]` character classes
/// (which requires CRLF-aware line anchors / dot semantics under `-U --crlf`).
pub(crate) fn pattern_has_crlf_meta(pat: &str) -> bool {
let mut cls_depth: u64 = 0;
let mut cls_first: bool = false;
let mut i: u64 = 0;
while i < pat.len() as u64 {
let c: u8 = pat.as_bytes()[i as usize];
if cls_depth > 0 {
if c == b'\\' && i + 1 < pat.len() as u64 {
i += 2;
cls_first = false;
continue;
}
if c == b']' && !cls_first {
cls_depth -= 1;
cls_first = false;
i += 1;
continue;
}
if c == b'[' && i + 1 < pat.len() as u64 {
let nb: u8 = pat.as_bytes()[(i + 1) as usize];
if nb == b':' || nb == b'.' || nb == b'=' {
let mut j: u64 = i + 2;
while j + 1 < pat.len() as u64 && !(pat.as_bytes()[j as usize] == nb && pat.as_bytes()[(j + 1) as usize] == b']') {
j += 1;
}
if j + 1 < pat.len() as u64 {
i = j + 2;
cls_first = false;
continue;
}
}
cls_depth += 1;
cls_first = true;
i += 1;
if i < pat.len() as u64 && pat.as_bytes()[i as usize] == b'^' {
i += 1;
}
continue;
}
cls_first = false;
i += 1;
continue;
}
if c == b'\\' {
i += if i + 1 < pat.len() as u64 {
2
} else {
1
};
continue;
}
if c == b'[' {
cls_depth = 1;
cls_first = true;
i += 1;
if i < pat.len() as u64 && pat.as_bytes()[i as usize] == b'^' {
i += 1;
}
continue;
}
if c == b'^' || c == b'$' || c == b'.' {
return true;
}
i += 1;
}
false
}

pub(crate) fn any_has_crlf_meta(patterns: &[Str]) -> bool {
for p in patterns.iter() {
if pattern_has_crlf_meta(p) {
return true;
}
}
false
}

/// Whether `-U` (`opts.multiline`) with `patterns` cannot match `\n` (nor `\r` under `--crlf`)
/// and uses no line/text boundary anchors, so `rg` runs its standard streaming line searcher.
pub fn patterns_allow_line_mode(patterns: &[Str], opts: &Options) -> bool {
if matches!(opts.engine, RegexEngine::Pcre2) || opts.line_regexp {
return false;
}
if opts.fixed {
for p in patterns.iter() {
if rt::bytes::find_byte(p.as_bytes(), 0, p.len() as u64, NL) < p.len() as u64 {
return false;
}
if opts.crlf && (p.is_empty() || rt::bytes::find_byte(p.as_bytes(), 0, p.len() as u64, 13) < p.len() as u64) {
return false;
}
}
return true;
}
if any_needs_pcre(patterns) {
return false;
}
let prefix: &str = if opts.multiline_dotall {
"(?ms)"
} else {
"(?m)"
};
let body: Str = if patterns.len() == 1 {
patterns[0].clone()
} else {
combine_regex(patterns)
};
let full: Str = if opts.ignore_case {
rt::text(&[&"(?i)", &prefix, &body])
} else {
rt::text(&[&prefix, &body])
};
match heme_regex::parse_runtime(&full).ok() {
Some(parsed) => {
if !opts.crlf || !any_has_crlf_meta(patterns) {
return parsed.allows_line_mode(opts.crlf);
}
let popts: heme_regex::PcreOptions = heme_regex::PcreOptions { case_insensitive: opts.ignore_case, multi_line: true, dot_all: opts.multiline_dotall, crlf: true, need_captures: false, script_extensions: true };
match heme_regex::compile_pcre_with(&body, popts).ok() {
Some(pm) => pm.allows_line_mode(true),
None => false,
}
},
None => false,
}
}

pub fn multiline_can_use_line_mode(opts: &Options) -> bool {
if !opts.multiline {
return false;
}
if matches!(opts.mode, Mode::Files) {
return true;
}
if opts.patterns.is_empty() && !opts.pattern_files.is_empty() {
return true;
}
if !opts.patterns.is_empty() {
patterns_allow_line_mode(&opts.patterns, opts)
} else {
let one: Vec<Str> = vec![opts.query.clone()];
patterns_allow_line_mode(&one, opts)
}
}

/// One answer for `-U`: when the pattern cannot cross a line, `rg` runs its standard streaming line
/// searcher, so `multiline` is cleared once at the entry point and no later stage re-asks it.
pub fn normalize_multiline(opts: &mut Options) {
// Records span newlines, but `-U` still determines how the `-m` tail is searched.
if opts.null_data {
if opts.multiline {
opts.multiline_requested = true;
// PCRE2 multiline counts individual matches even within a single record.
if matches!(opts.mode, Mode::Count) && !line_extends_after_matches(opts) {
opts.mode = Mode::CountMatches;
}
}
opts.multiline = false;
opts.multiline_dotall = false;
return;
}
if opts.multiline && multiline_can_use_line_mode(opts) {
opts.multiline = false;
opts.multiline_dotall = false;
}
}

/// A full copy of `opts`: [[Options]] owns vectors and option strings, so copies are explicit.
pub fn copy_options(opts: &Options) -> Options {
let mut o: Options = Options::new();
o.mode = opts.mode;
o.json = opts.json;
o.hidden = opts.hidden;
o.no_ignore = opts.no_ignore;
o.no_ignore_vcs = opts.no_ignore_vcs;
o.no_ignore_parent = opts.no_ignore_parent;
o.no_require_git = opts.no_require_git;
o.follow = opts.follow;
o.vimgrep = opts.vimgrep;
o.stats = opts.stats;
o.passthru = opts.passthru;
o.crlf = opts.crlf;
o.ignore_case = opts.ignore_case;
o.fixed = opts.fixed;
o.no_messages = opts.no_messages;
o.quiet = opts.quiet;
o.invert = opts.invert;
o.word = opts.word;
o.line_regexp = opts.line_regexp;
o.only_matching = opts.only_matching;
o.text = opts.text;
o.binary = opts.binary;
o.search_zip = opts.search_zip;
o.encoding = opts.encoding;
o.cache = opts.cache;
o.mmap = opts.mmap;
o.walk_mmap = opts.walk_mmap;
o.multiline = opts.multiline;
o.multiline_requested = opts.multiline_requested;
o.multiline_dotall = opts.multiline_dotall;
o.engine = opts.engine;
o.include_zero = opts.include_zero;
o.max_columns_preview = opts.max_columns_preview;
o.trim = opts.trim;
o.with_filename = opts.with_filename;
o.line_number = opts.line_number;
o.heading = opts.heading;
o.null_sep = opts.null_sep;
o.column = opts.column;
o.byte_offset = opts.byte_offset;
o.explicit_filename = opts.explicit_filename;
o.explicit_line_number = opts.explicit_line_number;
o.explicit_heading = opts.explicit_heading;
o.explicit_column = opts.explicit_column;
o.implicit_root = opts.implicit_root;
o.pattern_from_positional = opts.pattern_from_positional;
o.sort_mode = opts.sort_mode;
o.buffer = opts.buffer;
o.color = opts.color;
o.before = opts.before;
o.after = opts.after;
o.threads = opts.threads;
o.limit = opts.limit;
o.max_depth = opts.max_depth;
o.max_filesize = opts.max_filesize;
o.max_columns = opts.max_columns;
o.case_mode = opts.case_mode;
o.field_sep = clone_field_sep(&opts.field_sep);
o.path_separator = opts.path_separator;
o.context_separator = match &opts.context_separator {
Some(s) => Some(rt::owned(&s)),
None => None,
};
o.glob_case_insensitive = opts.glob_case_insensitive;
o.no_glob_case_insensitive = opts.no_glob_case_insensitive;
o.no_unicode = opts.no_unicode;
o.no_ignore_dot = opts.no_ignore_dot;
o.no_ignore_global = opts.no_ignore_global;
o.no_ignore_exclude = opts.no_ignore_exclude;
o.no_ignore_files = opts.no_ignore_files;
o.ignore_file_case_insensitive = opts.ignore_file_case_insensitive;
o.one_file_system = opts.one_file_system;
o.null_data = opts.null_data;
o.hyperlink = opts.hyperlink;
o.field_context_sep = clone_field_sep(&opts.field_context_sep);
o.query = opts.query.clone();
o.replace = match &opts.replace {
Some(t) => Some(rt::owned(&t)),
None => None,
};
let mut pats: Vec<Str> = Vec::with_capacity(opts.patterns.len());
for p in opts.patterns.iter() {
pats.push(rt::owned(&p));
}
o.patterns = pats;
let mut pfs: Vec<Str> = Vec::with_capacity(opts.pattern_files.len());
for pf in opts.pattern_files.iter() {
pfs.push(rt::owned(&pf));
}
o.pattern_files = pfs;
o.raw_pattern_files = rt::clone_vec(&opts.raw_pattern_files);
// The walk filters travel with the copy: a time sort collects through `--files` mode, so
// positive `-g`, `-t`, `--ignore-file`, `--colors` and the roots must all survive it.
o.globs = clone_globs(&opts.globs);
o.types = clone_type_filter(&opts.types);
o.ignore_files = rt::clone_vec(&opts.ignore_files);
o.raw_ignore_files = rt::clone_vec(&opts.raw_ignore_files);
o.colors = opts.colors;
o.roots = rt::clone_vec(&opts.roots);
o
}

pub(crate) fn compile_pcre_engine_with_fold(raw: &str, fold: bool, opts: &Options) -> Result<Engine, heme_regex::Refused> {
let mut shaped: Str = if opts.word {
rt::text(&[&"(?<!\\w)(?:", &raw, &")(?!\\w)"])
} else {
rt::owned(&raw)
};
// `--no-unicode` (and its `--no-pcre2-unicode` alias) scopes the whole PCRE2 pattern,
// word boundaries included, to ASCII.
if opts.no_unicode {
shaped = rt::text(&[&"(?-u)", &shaped]);
}
let popts: heme_regex::PcreOptions = heme_regex::PcreOptions { case_insensitive: fold, multi_line: opts.multiline || opts.crlf, dot_all: opts.multiline && opts.multiline_dotall, crlf: opts.crlf, need_captures: matches!(opts.replace, Some(_)), script_extensions: true };
let matcher: heme_regex::PcreMatcher = heme_regex::compile_pcre_with(&shaped, popts)?;
Ok(Engine::Pcre { matcher, fold })
}

pub(crate) fn compile_pcre_engine(raw: &str, opts: &Options) -> Result<Engine, heme_regex::Refused> {
compile_pcre_engine_with_fold(raw, opts.ignore_case, opts)
}

/// Compiles `q` through `Engine.Regex`, falling back to `PcreMatcher` whenever `q` is valid in
/// the active dialect (`allow_pcre`, `opts.fixed`, or `regex.parse_runtime(q)` passes) and only
/// exceeded `PAT_CLASSES = 64` or `Pike`'s 16,384-op table budget.
pub(crate) fn compile_regex_or_fallback(q: &str, pcre_pat: &str, fold: bool, opts: &Options) -> Result<Engine, heme_regex::Refused> {
Ok(match compile_regex_engine(q, fold, opts.word, opts) { Ok(v) => v, Err(heme_regex::Refused { from, to, why }) => {
if !opts.fixed && !pcre_enabled(opts) {
let _ = match parse_engine(q, query_no_unicode(opts)) { Ok(v) => v, Err(heme_regex::Refused { from: sf, to: st, why: sw }) => return Err(heme_regex::Refused { from: sf, to: st, why: sw }), };
}
let _ = (from, to, why);
compile_pcre_engine_with_fold(pcre_pat, fold, opts)?
}, })
}

pub(crate) fn compile_multiline_patterns(patterns: &[Str], opts: &Options) -> Result<Engine, heme_regex::Refused> {
// `--null-data` searches each NUL-terminated record as its own haystack, so `(?m)` anchors must
// apply to the record's inner newlines even when a pattern cannot itself cross one.
if !opts.null_data && patterns_allow_line_mode(patterns, opts) {
return compile_line_patterns(patterns, &opts_without_multiline(opts), false);
}
let allow_pcre: bool = pcre_enabled(opts);
if (!opts.fixed && any_routes_to_pcre(patterns, opts.engine)) || (matches!(opts.engine, RegexEngine::Pcre2) && opts.word) {
let pat: Str = assemble_patterns(patterns, opts.line_regexp, opts.fixed);
return compile_pcre_engine(&pat, opts);
}
// `--null-data` makes NUL the record terminator, so a pattern naming it can never match a
// record: only rg's default engine refuses it. PCRE2 keeps its own byte patterns, and
// `--auto-hybrid-regex` hands the pattern to PCRE2 instead of refusing it.
if opts.null_data && matches!(opts.engine, RegexEngine::Default) {
reject_pattern_nul(patterns, opts)?;
}
if opts.fixed && patterns.len() == 1 && !patterns[0].is_empty() && !opts.word && !opts.line_regexp && matches!(opts.replace, None) {
return Ok(make_literal_engine(patterns[0].as_bytes().to_vec(), opts.ignore_case, query_no_unicode(opts)));
}
let body: Str = assemble_patterns(patterns, opts.line_regexp, opts.fixed);
if opts.crlf && (opts.line_regexp || (!opts.fixed && pattern_has_crlf_meta(&body))) {
if !opts.fixed && !allow_pcre {
let _ = parse_engine(&body, query_no_unicode(opts))?;
}
return compile_pcre_engine(&body, opts);
}
let prefix: &str = if opts.multiline_dotall {
"(?ms)"
} else {
"(?m)"
};
let q: Str = rt::text(&[&prefix, &body]);
compile_regex_or_fallback(&q, &body, opts.ignore_case, opts)
}

pub(crate) fn compile_ascii_matcher(text: &str, word: bool, has_lazy: bool) -> Result<heme_regex::Matcher, heme_regex::Refused> {
if word {
heme_regex::Matcher::compile_with_unicode(text, &heme_regex::ascii(), heme_regex::CompileOptions { word: true, budget: heme_regex::BudgetMode::Runtime, unicode: true, ucp: false, longest: false, dialect: heme_regex::Dialect::Default })
} else if has_lazy {
let mut ap: heme_regex::Parsed = heme_regex::parse_runtime_with_unicode(text, &heme_regex::ascii())?;
ap.clear_lazy();
heme_regex::Matcher::from_parsed(&ap, heme_regex::CompileOptions { budget: heme_regex::BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: heme_regex::Dialect::Default })
} else {
heme_regex::Matcher::compile_with_unicode(text, &heme_regex::ascii(), heme_regex::CompileOptions { budget: heme_regex::BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: heme_regex::Dialect::Default })
}
}

pub(crate) fn assemble_patterns(patterns: &[Str], line_regexp: bool, fixed: bool) -> Str {
if line_regexp {
wrap_line_regexp(patterns, fixed)
} else if fixed {
let mut esc: Vec<Str> = Vec::with_capacity(patterns.len());
for p in patterns.iter() {
esc.push(escape_regex(p));
}
if esc.len() == 1 {
esc[0].clone()
} else {
combine_regex(&esc)
}
} else if patterns.len() == 1 {
patterns[0].clone()
} else {
combine_regex(patterns)
}
}

pub(crate) fn compile_patterns(patterns: &[Str], opts: &Options) -> Result<Engine, heme_regex::Refused> {
if opts.multiline {
return compile_multiline_patterns(patterns, opts);
}
compile_line_patterns(patterns, opts, true)
}

pub(crate) fn compile_line_patterns(patterns: &[Str], opts: &Options, check_nl: bool) -> Result<Engine, heme_regex::Refused> {
let allow_pcre: bool = pcre_enabled(opts);
if check_nl && !opts.null_data {
for p in patterns.iter() {
reject_pattern_newline(p, opts.fixed, opts.crlf, opts.engine)?;
}
}
if (!opts.fixed && any_routes_to_pcre(patterns, opts.engine)) || (matches!(opts.engine, RegexEngine::Pcre2) && opts.word) {
let pat: Str = assemble_patterns(patterns, opts.line_regexp, opts.fixed);
return compile_pcre_engine(&pat, opts);
}
// The line-shaped searcher reaches `--null-data` records too, so the literal-NUL refusal
// runs here as well (PCRE2 and `--auto-hybrid-regex` keep their own byte patterns).
if opts.null_data && matches!(opts.engine, RegexEngine::Default) {
reject_pattern_nul(patterns, opts)?;
}
if opts.crlf && (opts.line_regexp || (!opts.fixed && any_has_crlf_meta(patterns))) {
if !opts.fixed && !allow_pcre {
for p in patterns.iter() {
let _ = parse_engine(p, query_no_unicode(opts))?;
}
}
let pat: Str = assemble_patterns(patterns, opts.line_regexp, opts.fixed);
return compile_pcre_engine(&pat, opts);
}
if opts.line_regexp {
let pat: Str = wrap_line_regexp(patterns, opts.fixed);
return compile_regex_or_fallback(&pat, &pat, opts.ignore_case, opts);
}
if patterns.len() == 1 {
let raw_q = &patterns[0];
if raw_q.is_empty() && opts.word {
return compile_regex_engine("", opts.ignore_case, true, opts);
}
let byte_word: bool = opts.word && query_no_unicode(opts);
if (opts.fixed || !needs_regex(raw_q)) && !byte_word {
return Ok(make_literal_engine(raw_q.as_bytes().to_vec(), opts.ignore_case, query_no_unicode(opts)));
}
if opts.fixed {
// `-F` under byte-mode `-w` still reaches here, so skip inline `(?i)` hoisting and
// literal-alternation rewriting: escape the literal before the regex engine sees it
// so `a.b` stays three bytes, `a[0` compiles instead of exiting 2, and `(?i)ABC`
// stays case-sensitive unless `-i` is set.
let esc_q: Str = escape_regex(raw_q);
return compile_regex_or_fallback(&esc_q, &esc_q, opts.ignore_case, opts);
}
let hoist: bool = raw_q.len() > 4 && raw_q.starts_with("(?i)");
let q: &str = if hoist {
&raw_q[4..raw_q.len()]
} else {
raw_q
};
let fold: bool = opts.ignore_case || hoist;
if matches!(opts.replace, None) {
let (ilo, ihi) = strip_outer_parens_range(q);
let inner = &q[ilo as usize..ihi as usize];
let hoist_in: bool = inner.len() > 4 && inner.starts_with("(?i)");
let cand_q: &str = if hoist_in {
&q[(ilo + 4) as usize..ihi as usize]
} else {
&q[ilo as usize..ihi as usize]
};
let cand_fold: bool = fold || hoist_in;
if alternatives_literal(cand_q) && !byte_word {
// The tree splits `a|b|c` into its arms; a plain list always parses, and a refusal
// only falls back to the regex engine below.
let alts: Vec<Str> = match 'try_51: {
Ok((match heme_regex::analyze_runtime(cand_q) { Ok(v) => v, Err(e) => break 'try_51 Err(e) }).literal_alts)
} { Ok(v) => v, Err(heme_regex::Refused { .. }) => Vec::new(), };
let mut needles: Vec<Vec<u8>> = Vec::with_capacity(alts.len());
for a in alts.iter() {
needles.push(a.as_bytes().to_vec());
}
if needles.len() == 1 && !any_has_nl(&needles) {
return Ok(make_literal_engine(rt::clone_vec(&needles[0]), cand_fold, query_no_unicode(opts)));
}
if needles.len() >= 2 && needles.len() <= 512 && !any_has_nl(&needles) {
return Ok(make_literals_engine(&needles, cand_fold, false, query_no_unicode(opts)));
}
}
}
let pat: Str = rt::owned(&q);
return compile_regex_or_fallback(&pat, &pat, fold, opts);
}
let all_literal: bool = opts.fixed || 'find_53: { for p in patterns.iter() {
if needs_regex(p) {
break 'find_53 false;
}
}
true
 };
let any_empty: bool = 'find_55: { for p in patterns.iter() {
if p.is_empty() {
break 'find_55 true;
}
}
false
 };
// Under `--null-data` a literal newline is a legal record byte, but the multi-literal scanner
// searches a record line by line; such patterns keep the escaped-regex path that walks the
// whole record.
let record_newline: bool = opts.null_data && 'find_57: { for p in patterns.iter() {
if p.contains("\n") {
break 'find_57 true;
}
}
false
 };
let byte_word: bool = opts.word && query_no_unicode(opts);
if all_literal && !record_newline && !(opts.word && any_empty) && !byte_word {
if matches!(opts.replace, Some(_)) {
let mut esc: Vec<Str> = Vec::with_capacity(patterns.len());
for p in patterns.iter() {
esc.push(if opts.fixed {
escape_regex(p)
} else {
rt::owned(&p)
});
}
let comb_esc: Str = combine_regex(&esc);
let reg_opt: Option<Engine> = compile_regex_or_fallback(&comb_esc, &comb_esc, opts.ignore_case, opts).ok();
if let Some(reg) = &reg_opt {
return Ok(reg.clone());
}
}
let mut needles: Vec<Vec<u8>> = Vec::new();
let has_empty: bool = 'find_60: { for p in patterns.iter() {
if p.is_empty() {
break 'find_60 true;
} else {
let b: Vec<u8> = p.as_bytes().to_vec();
if rt::bytes::find_byte(&b, 0, b.len() as u64, NL) == b.len() as u64 {
needles.push(b);
}
}
}
false
 };
if !has_empty && needles.len() == 1 {
return Ok(make_literal_engine(rt::clone_vec(&needles[0]), opts.ignore_case, query_no_unicode(opts)));
}
return Ok(make_literals_engine(&needles, opts.ignore_case, has_empty, query_no_unicode(opts)));
}
if opts.fixed {
let mut esc: Vec<Str> = Vec::with_capacity(patterns.len());
for p in patterns.iter() {
esc.push(escape_regex(p));
}
let comb_fix: Str = combine_regex(&esc);
return compile_regex_or_fallback(&comb_fix, &comb_fix, opts.ignore_case, opts);
}
let comb: Str = combine_regex(patterns);
compile_regex_or_fallback(&comb, &comb, opts.ignore_case, opts)
}

pub fn opts_without_multiline(opts: &Options) -> Options {
let mut o: Options = copy_options(opts);
o.multiline = false;
o.multiline_dotall = false;
o
}

/// The patterns the engine compiles. Under `--null-data` every record is searched as its own
/// haystack, so `^`/`$`/`-x` anchor at the record's edges through single-line mode (the default),
/// and an explicit pattern `\n` still matches inside it. An explicit `-U`/`--multiline-dotall`
/// is left alone, so it compiles the multi-line engine it asks for.
pub fn engine_opts(opts: &Options) -> Options {
if !opts.null_data {
return copy_options(opts);
}
let mut o: Options = copy_options(opts);
// The record is the haystack: `multiline` stays whatever the user asked for, so `-U` still
// crosses the record's newlines (`^` after one, `.` over one with `--multiline-dotall`). The
// record-at-a-time searcher itself does not depend on it: [[normalize_multiline]] settles that
// after the engine is built.
o.multiline = opts.multiline || opts.multiline_requested;
o.crlf = false;
o
}

impl Engine {
pub fn new(opts: &Options) -> Result<Engine, heme_regex::Refused> {
if matches!(opts.mode, Mode::Files) {
return Ok(Engine::Literal { needle: Vec::new(), fold: false, fold_needle: None, probe: None, has_nl: false });
}
let o: Options = engine_opts(opts);
// `--no-unicode -w` stays on the default engine: `Matcher.compile(..., unicode: false, word: true, budget: .Runtime)` wraps the
// pattern in ASCII boundaries and keeps `\xff` a raw byte, where PCRE2 would judge the input
// as UTF-8 (rg searches bytes here).
if o.patterns.is_empty() && !o.pattern_files.is_empty() {
return Ok(make_literals_engine(&Vec::new(), o.ignore_case, false, query_no_unicode(&o)));
}
if !o.patterns.is_empty() {
compile_patterns(&o.patterns, &o)
} else {
let one: Vec<Str> = vec![o.query.clone()];
compile_patterns(&one, &o)
}
}
}
