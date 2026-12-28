//! `apps/bfd/pattern.blood`.
use crate::*;

/// Whether `c` is a regex metacharacter, so a pattern with none of them stays a plain substring.
pub(crate) fn is_meta(c: u8) -> bool {
match c {
b'^' | b'$' | b'.' | b'*' | b'+' | b'?' | b'(' | b')' | b'[' | b']' | b'{' | b'}' | b'|' | b'\\' => true,
_ => false,
}
}

pub(crate) fn needs_regex(raw: &[u8]) -> bool {
for i in 0..raw.len() as u64 {
if is_meta(raw[i as usize]) {
return true;
}
}
false
}

/// Whether `raw` holds an uppercase ASCII letter, which turns smart case off.
pub(crate) fn has_upper(raw: &[u8]) -> bool {
for i in 0..raw.len() as u64 {
if rt::text::is_ascii_upper(raw[i as usize]) {
return true;
}
}
false
}

/// Whether `raw` holds any ASCII letter; literals without one need no case folding.
pub(crate) fn has_ascii_alpha(raw: &[u8]) -> bool {
for i in 0..raw.len() as u64 {
if raw[i as usize].is_ascii_alphabetic() {
return true;
}
}
false
}

/// Bitmask `0x20` when `c` is a lowercase ASCII letter, else `0`, so `(b | mask) == c` tests
/// exact or ASCII-folded equality in one bitwise op for all 256 byte values.
#[inline]
pub(crate) fn alpha_mask(c: u8) -> u8 {
if rt::text::is_ascii_lower(c) {
32
} else {
0
}
}

/// Little-endian 4-byte `alpha_mask` word for pre-lowercased `nv[off..off + 4]`.
pub(crate) fn fold_word_mask(nv: &[u8], off: u64) -> u32 {
alpha_mask(nv[off as usize]) as u32 | ((alpha_mask(nv[(off + 1) as usize]) as u32) << 8u32) | ((alpha_mask(nv[(off + 2) as usize]) as u32) << 16u32) | ((alpha_mask(nv[(off + 3) as usize]) as u32) << 24u32)
}

/// Returns an owned copy of `raw` with every ASCII uppercase byte lowered.
pub(crate) fn lower_bytes_of(raw: &[u8]) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(raw.len());
for i in 0..raw.len() as u64 {
rt::push_byte(&mut b, raw[i as usize].to_ascii_lowercase());
}
b
}

/// Whether `buf` equals pre-lowercased `needle_lo` under ASCII case folding (`buf.len == needle_lo.len`).
#[inline]
pub(crate) fn eq_folded_lower(buf: &[u8], needle_lo: &[u8]) -> bool {
for i in 0u64..buf.len() as u64 {
if buf[i as usize].to_ascii_lowercase() != needle_lo[i as usize] {
return false;
}
}
true
}

pub(crate) fn literal_needle_bytes(flavor: PathFlavor, raw: &[u8], case: Case) -> Bytes {
let norm_bs: bool = matches!(flavor, PathFlavor::Windows);
let fold: bool = matches!(case, Case::Folded);
let mut b: Bytes = Bytes::with_capacity(raw.len());
for i in 0..raw.len() as u64 {
let c: u8 = raw[i as usize];
let mapped: u8 = if norm_bs && c == b'\\' {
b'/'
} else if fold {
c.to_ascii_lowercase()
} else {
c
};
rt::push_byte(&mut b, mapped);
}
b
}

pub(crate) fn normalize_glob_str(flavor: PathFlavor, text: &str) -> Str {
if !matches!(flavor, PathFlavor::Windows) || rt::bytes::find_byte(text.as_bytes(), 0, text.len() as u64, b'\\') >= text.len() as u64 {
return rt::owned(&text);
}
let mut b: Bytes = Bytes::with_capacity(text.len());
for i in 0..text.len() as u64 {
let c: u8 = text.as_bytes()[i as usize];
rt::push_byte(&mut b, if c == b'\\' {
b'/'
} else {
c
});
}
match bytes_to_str(&b) { Ok(v) => v, Err(Malformed { .. }) => rt::owned(&text), }
}

/// The byte range a pattern matched inside one name or path; `lo == hi` is a match with nothing
/// to colour (an empty pattern).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
pub(crate) lo: u64,
pub(crate) hi: u64,
}

#[derive(Clone, Debug)]
pub(crate) enum Compiled {
Empty,
Exact { needle: Bytes, k1: u64, k2: u64, c1: u8, c2: u8, w0: u32, w1: u32 },
/// `--exact` case-sensitively: the whole subject must equal the needle.
Whole(Bytes),
/// `--exact` under ASCII case folding: equal length and every byte folds equal.
WholeFolded(Bytes),
/// `--exact` under Unicode simple folding: the first match must span the whole subject.
WholeWide(Bytes),
/// ASCII case folding: the needle lowered byte by byte with precomputed rare-pair offsets and
/// 4-byte `0x20` fold masks, so short subjects avoid per-byte `ascii_lower` branches.
Folded { needle_lo: Bytes, k1: u64, k2: u64, c1: u8, m1: u8, c2: u8, m2: u8, first: u8, upper: u8, alpha: bool, w0: u32, mw0: u32, w1: u32, mw1: u32 },
/// Unicode simple case folding (CaseFolding.txt C and S): the needle keeps its own scalars and
/// both sides fold scalar by scalar, so CAFÉ finds café (and K finds the Kelvin sign).
FoldedWide(Bytes),
/// Leaf-only `*` / `**` glob with no other metacharacters: matches every leaf whole.
GlobAny,
/// Leaf-only `*suffix` glob (e.g. `*.json`); `suffix` is pre-lowercased when `folded`.
GlobSuffix { suffix: Bytes, last: u8, last_mask: u8, folded: bool },
/// Leaf-only `prefix*` glob (e.g. `test_*`); `prefix` is pre-lowercased when `folded`.
GlobPrefix { prefix: Bytes, first: u8, first_mask: u8, folded: bool },
/// Leaf-only `prefix*suffix` glob (e.g. `test_*.blood`); both pre-lowercased when `folded`.
GlobAffix { prefix: Bytes, suffix: Bytes, first: u8, first_mask: u8, last: u8, last_mask: u8, folded: bool },
/// Leaf-only `*mid*` glob without case folding; returns the whole leaf span `0..len`.
GlobContainsExact { needle: Bytes, k1: u64, k2: u64, c1: u8, c2: u8, w0: u32, w1: u32 },
/// Leaf-only `*mid*` glob with ASCII case folding; returns the whole leaf span `0..len`.
GlobContainsFolded { needle_lo: Bytes, k1: u64, k2: u64, c1: u8, m1: u8, c2: u8, m2: u8, first: u8, upper: u8, alpha: bool, w0: u32, mw0: u32, w1: u32, mw1: u32 },
Glob { pat: Str, folded: bool },
Regex { re: heme_regex::Matcher, pre: RegexPre },
}

/// Optional sound required-ASCII-literal prefilter extracted from `regex.PatternInfo`.
#[derive(Clone, Debug)]
pub(crate) enum RegexPre {
None,
Exact { needle: Bytes, k1: u64, k2: u64, c1: u8, c2: u8, w0: u32, w1: u32 },
Folded { needle_lo: Bytes, k1: u64, k2: u64, c1: u8, m1: u8, c2: u8, m2: u8, first: u8, upper: u8, alpha: bool, w0: u32, mw0: u32, w1: u32, mw1: u32 },
}

/// Per-directory hoisted outcome for plain `-p` (`--full-path`) literal patterns on POSIX.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PathDirMode {
Fallback,
All,
None,
Leaf,
LeafPrefix { tail_off: u64, folded: bool },
}

/// A compiled pattern: its matcher variant and whether it runs on the leaf name or full path.
/// The extra `--and` patterns must match the same subject too, so the compiled set answers "all of
/// these", never "any of these".
#[derive(Clone, Debug)]
pub struct Pattern {
pub(crate) compiled: Compiled,
pub reach: Reach,
/// The `--and` matchers: the same reach as the first, so each one reads the same subject.
pub(crate) ands: Vec<Compiled>,
}

impl Pattern {
/// Compiles a pattern for `flavor`: under `PathFlavor.Windows`, `\\` normalizes to `/` for
/// literal and glob patterns (never regex, preserving escapes such as `\\.` and `\\d`).
pub fn compile_in(flavor: PathFlavor, text: &str, kind: Kind, case: Case, reach: Reach) -> Result<Pattern, heme_regex::Refused> {
if text.is_empty() {
return Ok(Pattern { compiled: Compiled::Empty, reach, ands: Vec::new() });
}
let compiled: Compiled = match kind {
Kind::Literal => if matches!(case, Case::Folded) {
folded_literal(flavor, text.as_bytes())
} else {
make_exact(literal_needle_bytes(flavor, text.as_bytes(), case))
},
Kind::Exact => if matches!(case, Case::Folded) {
if !rt::bytes::is_ascii(text.as_bytes()) {
Compiled::WholeWide(literal_needle_bytes(flavor, text.as_bytes(), Case::Exact))
} else if !has_ascii_alpha(text.as_bytes()) {
Compiled::Whole(literal_needle_bytes(flavor, text.as_bytes(), Case::Exact))
} else {
Compiled::WholeFolded(literal_needle_bytes(flavor, text.as_bytes(), Case::Folded))
}
} else {
Compiled::Whole(literal_needle_bytes(flavor, text.as_bytes(), Case::Exact))
},
Kind::Glob => compile_glob(&normalize_glob_str(flavor, text), matches!(case, Case::Folded), reach),
Kind::Regex => {
// `fd` answers lookaround with a regex parse error, so a pattern this dialect can parse
// must never quietly mean something else: a bare `(?!a)` matched every entry at
// offset 0, which reads as a filter and filters nothing. The parsed tree is the one
// fact that tells an assertion from the `(?!` bytes `[(?!]`/`\(?!a` merely spell.
let body: Str = if matches!(case, Case::Folded) {
rt::text(&[&"(?i)", &text])
} else {
rt::owned(&text)
};
let shift: u64 = if matches!(case, Case::Folded) {
4
} else {
0
};
// fd uses Rust's regex crate, whose classes are Unicode by default: \w, \d, \s and
// their negations must agree with it (café is one \w, １２３ is \d). The pinned
// Unicode parse reads UCD 16.0.0, so an ASCII-only table is never the answer here.
let parsed: heme_regex::Parsed = match heme_regex::parse_unicode(&body) { Ok(v) => v, Err(heme_regex::Refused { from, to, why }) => return Err(heme_regex::Refused { from: if from >= shift {
from - shift
} else {
0
}, to: if to >= shift {
to - shift
} else {
0
}, why }), };
let info: heme_regex::PatternInfo = parsed.info();
if info.has_lookaround {
return Err(heme_regex::Refused { from: 0, to: text.len() as u64, why: Str::lit("lookaround is not supported, as fd refuses it too (use -g or -F for a literal)") });
}
let m: heme_regex::Matcher = match heme_regex::Matcher::from_parsed(&parsed, heme_regex::CompileOptions { unicode: true, ucp: false, word: false, budget: heme_regex::BudgetMode::ConstBounded, longest: false, dialect: heme_regex::Dialect::Default }) { Ok(v) => v, Err(heme_regex::Refused { from, to, why }) => return Err(heme_regex::Refused { from: if from >= shift {
from - shift
} else {
0
}, to: if to >= shift {
to - shift
} else {
0
}, why }), };
Compiled::Regex { re: m, pre: build_regex_pre(&info) }
},
};
Ok(Pattern { compiled, reach, ands: Vec::new() })
}
}

pub(crate) fn pair_parts(nv: &[u8]) -> (u64, u64, u8, u8, u32, u32) {
let m: u64 = nv.len() as u64;
if m == 1 {
return (0, 0, nv[0], nv[0], 0, 0);
}
let (k1_raw, k2_raw): (u64, u64) = rt::bytes::find_pair_offsets(nv);
let k1: u64 = if k1_raw < m {
k1_raw
} else {
0
};
let k2: u64 = if k2_raw < m && k2_raw != k1 {
k2_raw
} else if k1 == 0 {
1
} else {
0
};
let w0: u32 = if m >= 4 {
load_u32_le(nv, 0)
} else {
0
};
let w1: u32 = if m >= 4 {
load_u32_le(nv, m - 4)
} else {
0
};
(k1, k2, nv[k1 as usize], nv[k2 as usize], w0, w1)
}

pub(crate) fn make_exact(needle: Bytes) -> Compiled {
if needle.is_empty() {
return Compiled::Empty;
}
let (k1, k2, c1, c2, w0, w1) = pair_parts(&needle);
Compiled::Exact { needle, k1, k2, c1, c2, w0, w1 }
}

pub(crate) fn make_folded(needle_lo: Bytes) -> Compiled {
let m: u64 = needle_lo.len() as u64;
if m == 0 {
return Compiled::Empty;
}
let nv = &needle_lo[..];
let (k1, k2, c1, c2, w0, w1) = pair_parts(nv);
let m1: u8 = alpha_mask(c1);
let m2: u8 = alpha_mask(c2);
let first: u8 = nv[0];
let alpha: bool = rt::text::is_ascii_lower(first);
let upper: u8 = first ^ 32;
let mw0: u32 = if m >= 4 {
fold_word_mask(nv, 0)
} else {
0
};
let mw1: u32 = if m >= 4 {
fold_word_mask(nv, m - 4)
} else {
0
};
Compiled::Folded { needle_lo, k1, k2, c1, m1, c2, m2, first, upper, alpha, w0, mw0, w1, mw1 }
}

pub(crate) fn build_regex_pre(info: &heme_regex::PatternInfo) -> RegexPre {
if info.required_literals.len() != 1 {
return RegexPre::None;
}
let raw = info.required_literals[0].text.as_bytes();
if raw.len() < 2 || !rt::bytes::is_ascii(raw) {
return RegexPre::None;
}
let c: Compiled = if !info.required_literals[0].fold || !has_ascii_alpha(raw) {
make_exact(bytes_from_slice(raw))
} else {
make_folded(lower_bytes_of(raw))
};
match c {
Compiled::Exact { needle, k1, k2, c1, c2, w0, w1 } => RegexPre::Exact { needle, k1, k2, c1, c2, w0, w1 },
Compiled::Folded { needle_lo, k1, k2, c1, m1, c2, m2, first, upper, alpha, w0, mw0, w1, mw1 } => RegexPre::Folded { needle_lo, k1, k2, c1, m1, c2, m2, first, upper, alpha, w0, mw0, w1, mw1 },
_ => RegexPre::None,
}
}

#[inline(always)]
pub(crate) fn regex_pre_ok(pre: &RegexPre, buf: &[u8]) -> bool {
match pre {
RegexPre::None => true,
RegexPre::Exact { needle, k1, k2, c1, c2, w0, w1 } => find_exact_pair(buf, needle, *k1, *k2, *c1, *c2, *w0, *w1) < buf.len() as u64,
RegexPre::Folded { needle_lo, k1, k2, c1, m1, c2, m2, first, upper, alpha, w0, mw0, w1, mw1 } => find_folded_pair(buf, needle_lo, *k1, *k2, *c1, *m1, *c2, *m2, *first, *upper, *alpha, *w0, *mw0, *w1, *mw1) < buf.len() as u64,
}
}

#[inline(always)]
pub(crate) fn matches_regex(re: &heme_regex::Matcher, pre: &RegexPre, buf: &[u8]) -> bool {
regex_pre_ok(pre, buf) && heme_regex::is_match_bytes(re, buf)
}

pub(crate) fn path_dir_verdict(abs_dir: &[u8], nv: &[u8], folded: bool, dir_hit: bool) -> PathDirMode {
if dir_hit {
return PathDirMode::All;
}
let mut i: u64 = nv.len() as u64;
while i > 0 {
i -= 1;
if nv[i as usize] == b'/' {
break;
}
}
if nv[i as usize] != b'/' {
return PathDirMode::Leaf;
}
let pre_len: u64 = i + 1;
let dl: u64 = abs_dir.len() as u64;
let eq: bool = dl >= pre_len && (if folded {
eq_folded_lower(&abs_dir[(dl - pre_len) as usize..dl as usize], &nv[..pre_len as usize])
} else {
rt::bytes::eq(&abs_dir[(dl - pre_len) as usize..dl as usize], &nv[..pre_len as usize])
});
if eq {
PathDirMode::LeafPrefix { tail_off: pre_len, folded }
} else {
PathDirMode::None
}
}

/// Evaluates a `-p` literal across `abs_dir` (ending with `/`): since leaves contain no `/`, any
/// crossing match must align the literal's last `/` with the trailing `/` of `abs_dir`.
pub(crate) fn pattern_path_dir_mode(p: &Pattern, abs_dir: &[u8]) -> PathDirMode {
let dl: u64 = abs_dir.len() as u64;
if !matches!(p.reach, Reach::Path) || !p.ands.is_empty() || matches!(rt::path::host_flavor(), PathFlavor::Windows) || dl == 0 || abs_dir[(dl - 1) as usize] != b'/' {
return PathDirMode::Fallback;
}
match &p.compiled {
Compiled::Empty => PathDirMode::All,
Compiled::Exact { needle, k1, k2, c1, c2, w0, w1 } => path_dir_verdict(abs_dir, needle, false, find_exact_pair(abs_dir, needle, *k1, *k2, *c1, *c2, *w0, *w1) < dl),
Compiled::Folded { needle_lo, k1, k2, c1, m1, c2, m2, first, upper, alpha, w0, mw0, w1, mw1 } => path_dir_verdict(abs_dir, needle_lo, true, find_folded_pair(abs_dir, needle_lo, *k1, *k2, *c1, *m1, *c2, *m2, *first, *upper, *alpha, *w0, *mw0, *w1, *mw1) < dl),
_ => PathDirMode::Fallback,
}
}

#[inline(always)]
pub(crate) fn matches_path_leaf_prefix(p: &Pattern, leaf: &[u8], tail_off: u64, folded: bool) -> bool {
let nv = match &p.compiled {
Compiled::Exact { needle, .. } => needle,
Compiled::Folded { needle_lo, .. } => needle_lo,
_ => return false,
};
let tlen: u64 = nv.len() as u64 - tail_off;
leaf.len() as u64 >= tlen && (if folded {
eq_folded_lower(&leaf[..tlen as usize], &nv[tail_off as usize..nv.len()])
} else {
rt::bytes::eq(&leaf[..tlen as usize], &nv[tail_off as usize..nv.len()])
})
}

/// Extra POSIX `-p` directory hint when [[pattern_path_dir_mode]] returns `Fallback`:
/// returns `(mode, folded, off)` where 3=full-path, 4=regex-pre-on-leaf, 5=glob-leaf-only,
/// 6=glob-leaf-suffix-pre, 7=impossible (skip dir's emits), 8=regex-pre-leaf-prefix,
/// 9=glob-dir-matched-leaf-suffix.
pub(crate) fn pattern_path_fallback_hint(p: &Pattern, abs_dir: &[u8]) -> (u8, bool, u64) {
let dl: u64 = abs_dir.len() as u64;
if !p.ands.is_empty() || dl < 2 || abs_dir[(dl - 1) as usize] != b'/' {
return (3, false, 0);
}
match &p.compiled {
Compiled::Regex { pre, .. } => match pre {
RegexPre::Exact { needle, k1, k2, c1, c2, w0, w1 } => {
let nv = needle;
match path_dir_verdict(abs_dir, nv, false, find_exact_pair(abs_dir, nv, *k1, *k2, *c1, *c2, *w0, *w1) < dl) {
PathDirMode::None => (7, false, 0),
PathDirMode::Leaf => (4, false, 0),
PathDirMode::LeafPrefix { tail_off, .. } => (8, false, tail_off),
_ => (3, false, 0),
}
},
RegexPre::Folded { needle_lo, k1, k2, c1, m1, c2, m2, first, upper, alpha, w0, mw0, w1, mw1 } => {
let nv = needle_lo;
match path_dir_verdict(abs_dir, nv, true, find_folded_pair(abs_dir, nv, *k1, *k2, *c1, *m1, *c2, *m2, *first, *upper, *alpha, *w0, *mw0, *w1, *mw1) < dl) {
PathDirMode::None => (7, false, 0),
PathDirMode::Leaf => (4, true, 0),
PathDirMode::LeafPrefix { tail_off, .. } => (8, true, tail_off),
_ => (3, false, 0),
}
},
RegexPre::None => (3, false, 0),
},
Compiled::Glob { pat, folded } => {
let n: u64 = pat.len() as u64;
let mut i: u64 = 0;
let mut last_sl: u64 = n;
let mut tail_dstar: bool = false;
while i < n {
let c: u8 = pat.as_bytes()[i as usize];
if c == b'\\' {
if i + 1 < n && pat.as_bytes()[(i + 1) as usize] == b'/' {
return (3, false, 0);
}
i += if i + 1 < n {
2
} else {
1
};
continue;
}
if c == b'[' {
match glob_class_end(pat, i) {
(end, None) => {
if rt::bytes::find_byte(pat.as_bytes(), i, end, b'/') < end || rt::bytes::find_byte(pat.as_bytes(), i, end, b':') < end {
return (3, false, 0);
}
i = end;
},
(_, Some(_)) => return (3, false, 0),
}
continue;
}
if c == b'{' {
return (3, false, 0);
}
if c == b'/' {
last_sl = i;
tail_dstar = false;
i += 1;
continue;
}
if last_sl < n && c == b'*' && i + 1 < n && pat.as_bytes()[(i + 1) as usize] == b'*' {
tail_dstar = true;
}
i += 1;
}
if last_sl == 0 || last_sl + 1 >= n || tail_dstar {
return (3, false, 0);
}
let cm: heme_walk::CaseMode = if *folded {
heme_walk::CaseMode::Insensitive
} else {
heme_walk::CaseMode::Sensitive
};
let t0: u64 = last_sl + 1;
let mut plain_suf: bool = pat.as_bytes()[t0 as usize] == b'*' && t0 + 1 < n;
if plain_suf {
for k in t0 + 1..n {
let c: u8 = pat.as_bytes()[k as usize];
if c == b'*' || c == b'?' || c == b'[' || c == b']' || c == b'{' || c == b'}' || c == b'\\' {
plain_suf = false;
break;
}
}
}
let dir_ends_dstar: bool = last_sl >= 2 && pat.as_bytes()[(last_sl - 1) as usize] == b'*' && pat.as_bytes()[(last_sl - 2) as usize] == b'*';
if !dir_ends_dstar {
if !heme_walk::glob_at_bytes(&pat[..last_sl as usize], &abs_dir[..(dl - 1) as usize], cm) {
return (7, false, 0);
}
if plain_suf {
return (9, *folded, t0 + 1);
}
return (5, *folded, t0);
}
if plain_suf {
(6, *folded, t0 + 1)
} else {
(3, false, 0)
}
},
_ => (3, false, 0),
}
}

#[inline(always)]
pub(crate) fn matches_regex_pre_prefix(pre: &RegexPre, leaf: &[u8], tail_off: u64, folded: bool) -> bool {
let nv = match pre {
RegexPre::Exact { needle, .. } => needle,
RegexPre::Folded { needle_lo, .. } => needle_lo,
RegexPre::None => return true,
};
let tlen: u64 = nv.len() as u64 - tail_off;
leaf.len() as u64 >= tlen && (if folded {
eq_folded_lower(&leaf[..tlen as usize], &nv[tail_off as usize..nv.len()])
} else {
rt::bytes::eq(&leaf[..tlen as usize], &nv[tail_off as usize..nv.len()])
})
}

/// The folded literal for `raw`: ASCII-lowered and byte-wide for a plain ASCII needle (promoting
/// letter-free ASCII directly to exact), or Unicode simple folding for non-ASCII needles.
pub(crate) fn folded_literal(flavor: PathFlavor, raw: &[u8]) -> Compiled {
if rt::bytes::is_ascii(raw) {
let b: Bytes = literal_needle_bytes(flavor, raw, Case::Folded);
if !has_ascii_alpha(&b) {
return make_exact(b);
}
return make_folded(b);
}
Compiled::FoldedWide(literal_needle_bytes(flavor, raw, Case::Exact))
}

/// Specializes simple `*`-only globs (exact, `*`, `*suffix`, `prefix*`, `prefix*suffix`, `*mid*`)
/// into direct byte matchers so leaf matching skips `walk.glob_at_bytes` segment parsing.
/// Matches `walk.glob_at_bytes` semantics (ASCII case folding only; `*` never crosses `/`, so
/// wildcard forms specialize only for `Reach.Leaf` where subjects hold no separator).
pub(crate) fn compile_glob(pat: &str, folded: bool, reach: Reach) -> Compiled {
let n: u64 = pat.len() as u64;
if n == 0 {
return Compiled::Empty;
}
let mut has_star: bool = false;
for i in 0u64..n {
let c: u8 = pat.as_bytes()[i as usize];
if c == b'*' {
has_star = true;
} else if c == b'?' || c == b'[' || c == b']' || c == b'{' || c == b'}' || c == b'\\' || c == b'/' {
return Compiled::Glob { pat: rt::owned(&pat), folded };
}
}
if !has_star {
if folded && has_ascii_alpha(pat.as_bytes()) {
return Compiled::WholeFolded(lower_bytes_of(pat.as_bytes()));
}
return Compiled::Whole(bytes_from_slice(pat.as_bytes()));
}
if !matches!(reach, Reach::Leaf) {
return Compiled::Glob { pat: rt::owned(&pat), folded };
}
let lead_star: bool = pat.as_bytes()[0] == b'*';
let trail_star: bool = pat.as_bytes()[(n - 1) as usize] == b'*';
let mut lits: u64 = 0;
let mut s0: u64 = 0;
let mut e0: u64 = 0;
let mut s1: u64 = 0;
let mut e1: u64 = 0;
let mut i: u64 = 0;
while i < n {
while i < n && pat.as_bytes()[i as usize] == b'*' {
i += 1;
}
if i >= n {
break;
}
let st: u64 = i;
while i < n && pat.as_bytes()[i as usize] != b'*' {
i += 1;
}
if lits == 0 {
s0 = st;
e0 = i;
} else if lits == 1 {
s1 = st;
e1 = i;
} else {
return Compiled::Glob { pat: rt::owned(&pat), folded };
}
lits += 1;
}
if lits == 0 {
return Compiled::GlobAny;
}
let p_bytes = pat.as_bytes();
if lits == 1 {
let lit = &p_bytes[s0 as usize..e0 as usize];
let eff_fold: bool = folded && has_ascii_alpha(lit);
let lb: Bytes = if eff_fold {
lower_bytes_of(lit)
} else {
bytes_from_slice(lit)
};
let lv = &lb[..];
if lead_star && !trail_star {
let last: u8 = lv[lv.len() - 1];
let last_mask: u8 = if eff_fold {
alpha_mask(last)
} else {
0
};
return Compiled::GlobSuffix { suffix: lb, last, last_mask, folded: eff_fold };
}
if !lead_star && trail_star {
let first: u8 = lv[0];
let first_mask: u8 = if eff_fold {
alpha_mask(first)
} else {
0
};
return Compiled::GlobPrefix { prefix: lb, first, first_mask, folded: eff_fold };
}
if !eff_fold {
let (k1, k2, c1, c2, w0, w1) = pair_parts(lv);
return Compiled::GlobContainsExact { needle: lb, k1, k2, c1, c2, w0, w1 };
}
match make_folded(lb) {
Compiled::Folded { needle_lo, k1, k2, c1, m1, c2, m2, first, upper, alpha, w0, mw0, w1, mw1 } => return Compiled::GlobContainsFolded { needle_lo, k1, k2, c1, m1, c2, m2, first, upper, alpha, w0, mw0, w1, mw1 },
other => return other,
}
}
if !lead_star && !trail_star {
let pre = &p_bytes[s0 as usize..e0 as usize];
let suf = &p_bytes[s1 as usize..e1 as usize];
let eff_fold: bool = folded && (has_ascii_alpha(pre) || has_ascii_alpha(suf));
let pb: Bytes = if eff_fold {
lower_bytes_of(pre)
} else {
bytes_from_slice(pre)
};
let sb: Bytes = if eff_fold {
lower_bytes_of(suf)
} else {
bytes_from_slice(suf)
};
let first: u8 = (&pb)[0];
let first_mask: u8 = if eff_fold {
alpha_mask(first)
} else {
0
};
let last: u8 = (&sb)[sb.len() - 1];
let last_mask: u8 = if eff_fold {
alpha_mask(last)
} else {
0
};
return Compiled::GlobAffix { prefix: pb, suffix: sb, first, first_mask, last, last_mask, folded: eff_fold };
}
Compiled::Glob { pat: rt::owned(&pat), folded }
}

impl Pattern {
pub fn compile(text: &str, kind: Kind, case: Case, reach: Reach) -> Result<Pattern, heme_regex::Refused> {
Pattern::compile_in(rt::path::host_flavor(), text, kind, case, reach)
}
}

impl Pattern {
/// Compiles a literal pattern holding arbitrary raw OS bytes (possibly non-UTF-8) for `flavor`.
pub fn compile_raw_literal_in(flavor: PathFlavor, raw: &[u8], case: Case, reach: Reach) -> Pattern {
let compiled: Compiled = if raw.is_empty() {
Compiled::Empty
} else if matches!(case, Case::Folded) {
folded_literal(flavor, raw)
} else {
make_exact(literal_needle_bytes(flavor, raw, case))
};
Pattern { compiled, reach, ands: Vec::new() }
}
}

impl Pattern {
/// Compiles a literal pattern holding arbitrary raw OS bytes (possibly non-UTF-8).
pub fn compile_raw_literal(raw: &[u8], case: Case, reach: Reach) -> Pattern {
Pattern::compile_raw_literal_in(rt::path::host_flavor(), raw, case, reach)
}
}

impl Pattern {
/// Compiles `--exact` over arbitrary raw OS bytes: the whole subject must equal the needle.
pub fn compile_raw_exact(raw: &[u8], case: Case, reach: Reach) -> Pattern {
let flavor: PathFlavor = rt::path::host_flavor();
let compiled: Compiled = if raw.is_empty() {
Compiled::Empty
} else if matches!(case, Case::Folded) {
if !rt::bytes::is_ascii(raw) {
Compiled::WholeWide(literal_needle_bytes(flavor, raw, Case::Exact))
} else if !has_ascii_alpha(raw) {
Compiled::Whole(literal_needle_bytes(flavor, raw, Case::Exact))
} else {
Compiled::WholeFolded(literal_needle_bytes(flavor, raw, Case::Folded))
}
} else {
Compiled::Whole(literal_needle_bytes(flavor, raw, Case::Exact))
};
Pattern { compiled, reach, ands: Vec::new() }
}
}

impl Pattern {
/// Whether this pattern selects every entry on its own: its primary matcher is empty and no
/// `--and` pattern narrows it, so `bfd -p --and PAT ''` still runs the `--and` pattern.
#[inline]
pub fn is_empty(&self) -> bool {
matches!(self.compiled, Compiled::Empty) && self.ands.is_empty()
}
}

pub(crate) fn find_exact_long(buf: &[u8], needle: &[u8]) -> u64 {
rt::bytes::find(buf, 0, buf.len() as u64, needle)
}

#[inline(always)]
pub(crate) fn verify_exact_at(buf: &[u8], needle: &[u8], m: u64, i: u64, w0: u32, w1: u32) -> bool {
if m == 2 {
return true;
}
if m == 3 {
return buf[i as usize] == needle[0] && buf[i.wrapping_add(1) as usize] == needle[1] && buf[i.wrapping_add(2) as usize] == needle[2];
}
if m <= 8 {
return load_u32_le(buf, i) == w0 && load_u32_le(buf, i.wrapping_add(m).wrapping_sub(4)) == w1;
}
load_u32_le(buf, i) == w0 && load_u32_le(buf, i.wrapping_add(m).wrapping_sub(4)) == w1 && rt::bytes::eq(&buf[i.wrapping_add(4) as usize..i.wrapping_add(m).wrapping_sub(4) as usize], &needle[4..m.wrapping_sub(4) as usize])
}

pub(crate) fn find_exact_pair(buf: &[u8], needle: &[u8], k1: u64, k2: u64, c1: u8, c2: u8, w0: u32, w1: u32) -> u64 {
let m: u64 = needle.len() as u64;
let n: u64 = buf.len() as u64;
if m == 0 {
return 0;
}
if n < m {
return n;
}
if n >= 64 {
return find_exact_long(buf, needle);
}
if m == 1 {
if n >= 16 {
let vc1: U8x16 = U8x16::splat(c1);
let mut at: u64 = 0;
while at.wrapping_add(16) <= n {
let mask: u32 = U8x16::load(buf, at as usize).eq(vc1).bitmask();
if mask != 0 {
return at.wrapping_add(mask.trailing_zeros() as u32 as u64);
}
at = at.wrapping_add(16);
}
if at < n {
let tail: u64 = n.wrapping_sub(16);
let mask: u32 = U8x16::load(buf, tail as usize).eq(vc1).bitmask();
if mask != 0 {
return tail.wrapping_add(mask.trailing_zeros() as u32 as u64);
}
}
return n;
}
for i in 0u64..n {
if buf[i as usize] == c1 {
return i;
}
}
return n;
}
if k1 >= m || k2 >= m {
return n;
}
let z: U8x16 = U8x16::splat(0);
find_pair_short(buf, needle, k1, k2, c1, 0, c2, 0, w0, 0, w1, 0, U8x16::splat(c1), z, U8x16::splat(c2), z, true)
}

pub(crate) fn span_exact_pair(buf: &[u8], needle: &[u8], k1: u64, k2: u64, c1: u8, c2: u8, w0: u32, w1: u32) -> Option<Span> {
let at: u64 = find_exact_pair(buf, needle, k1, k2, c1, c2, w0, w1);
if at < buf.len() as u64 || needle.is_empty() {
Some(Span { lo: at, hi: at + needle.len() as u64 })
} else {
None
}
}

/// The whole subject, or nothing: `--exact` never accepts a substring.
pub(crate) fn span_whole(buf: &[u8], needle: &[u8]) -> Option<Span> {
if buf.len() == needle.len() && rt::bytes::eq(buf, needle) {
Some(Span { lo: 0, hi: buf.len() as u64 })
} else {
None
}
}

/// [[span_whole]] under ASCII case folding: equal length and every byte folds equal.
pub(crate) fn span_whole_folded(buf: &[u8], needle_lo: &[u8]) -> Option<Span> {
if buf.len() == needle_lo.len() && eq_folded_lower(buf, needle_lo) {
Some(Span { lo: 0, hi: buf.len() as u64 })
} else {
None
}
}

#[inline(always)]
pub(crate) fn match_glob_suffix(buf: &[u8], suffix: &[u8], last: u8, last_mask: u8, folded: bool) -> bool {
let slen: u64 = suffix.len() as u64;
if (buf.len() as u64) < slen {
return false;
}
if (buf[(buf.len() as u64).wrapping_sub(1) as usize] | last_mask) != last {
return false;
}
if slen == 1 {
return true;
}
let off: u64 = (buf.len() as u64).wrapping_sub(slen);
if folded {
eq_folded_lower(&buf[off as usize..(buf.len() as u64).wrapping_sub(1) as usize], &suffix[..slen.wrapping_sub(1) as usize])
} else {
rt::bytes::eq(&buf[off as usize..(buf.len() as u64).wrapping_sub(1) as usize], &suffix[..slen.wrapping_sub(1) as usize])
}
}

#[inline(always)]
pub(crate) fn match_glob_prefix(buf: &[u8], prefix: &[u8], first: u8, first_mask: u8, folded: bool) -> bool {
let plen: u64 = prefix.len() as u64;
if (buf.len() as u64) < plen {
return false;
}
if (buf[0] | first_mask) != first {
return false;
}
if plen == 1 {
return true;
}
if folded {
eq_folded_lower(&buf[1..plen as usize], &prefix[1..plen as usize])
} else {
rt::bytes::eq(&buf[1..plen as usize], &prefix[1..plen as usize])
}
}

#[inline]
pub(crate) fn match_glob_affix(buf: &[u8], prefix: &[u8], suffix: &[u8], first: u8, first_mask: u8, last: u8, last_mask: u8, folded: bool) -> bool {
let plen: u64 = prefix.len() as u64;
let slen: u64 = suffix.len() as u64;
if (buf.len() as u64) < plen.wrapping_add(slen) {
return false;
}
if (buf[(buf.len() as u64).wrapping_sub(1) as usize] | last_mask) != last || (buf[0] | first_mask) != first {
return false;
}
let off: u64 = (buf.len() as u64).wrapping_sub(slen);
if folded {
eq_folded_lower(&buf[off as usize..(buf.len() as u64).wrapping_sub(1) as usize], &suffix[..slen.wrapping_sub(1) as usize]) && eq_folded_lower(&buf[1..plen as usize], &prefix[1..plen as usize])
} else {
rt::bytes::eq(&buf[off as usize..(buf.len() as u64).wrapping_sub(1) as usize], &suffix[..slen.wrapping_sub(1) as usize]) && rt::bytes::eq(&buf[1..plen as usize], &prefix[1..plen as usize])
}
}

/// [[span_whole]] under Unicode simple folding: the earliest match must span the subject, which
/// it does exactly when it starts at 0 and ends at the end.
pub(crate) fn span_whole_wide(buf: &[u8], needle: &[u8]) -> Option<Span> {
match span_uni_fold(buf, needle) {
Some(sp) => if sp.lo == 0 && sp.hi == buf.len() as u64 {
Some(Span { lo: 0, hi: buf.len() as u64 })
} else {
None
},
None => None,
}
}

/// The scalar at `d[at..]` and how many bytes spell it, or `(0, 0)` when those bytes are not a
/// well-formed UTF-8 scalar (a lone continuation byte, a truncated run, an overlong encoding or a
/// surrogate). A raw OS name reaches this with bytes that are not UTF-8 at all, so it answers the
/// fact instead of trapping.
pub(crate) fn scalar_at_bytes(d: &[u8], at: u64) -> (u32, u64) {
if at >= d.len() as u64 {
return (0, 0);
}
let b0: u8 = d[at as usize];
if b0 < 128 {
return (b0 as u32, 1);
}
let width: u64 = rt::text::scalar_len(b0);
if at + width > d.len() as u64 {
return (0, 0);
}
for i in 1..width {
if (d[(at + i) as usize] & 192) != 128 {
return (0, 0);
}
}
let z: u32 = d[(at + 1) as usize] as u32 & 63;
let c: u32 = if width == 2 {
(b0 as u32 & 31) << 6u32 | z
} else if width == 3 {
(b0 as u32 & 15) << 12u32 | z << 6u32 | (d[(at + 2) as usize] as u32 & 63)
} else {
(b0 as u32 & 7) << 18u32 | z << 12u32 | (d[(at + 2) as usize] as u32 & 63) << 6u32 | (d[(at + 3) as usize] as u32 & 63)
};
let least: u32 = if width == 2 {
128
} else if width == 3 {
2048
} else {
65536
};
if c < least || c > 1114111 || (c >= 55296 && c <= 57343) {
return (0, 0);
}
(c, width)
}

/// One scalar comparison under simple case folding: false when either side is an ill-formed run
/// (those bytes only ever match themselves, which `fold_match_at` handles before this).
pub(crate) fn fold_eq_scalar(h: u32, n: u32) -> bool {
rt::text::fold_char(rt::text::Char(h)) == rt::text::fold_char(rt::text::Char(n))
}

/// The byte end when `needle` matches the raw bytes of `d` starting exactly at `at` under simple
/// case folding, or none. Ill-formed bytes compare one for one, so a raw needle still matches a
/// raw name losslessly.
pub(crate) fn fold_match_at(d: &[u8], at: u64, needle: &[u8]) -> Option<u64> {
let mut hi: u64 = at;
let mut ni: u64 = 0;
while ni < needle.len() as u64 {
if hi >= d.len() as u64 {
return None;
}
let (nc, nw): (u32, u64) = scalar_at_bytes(needle, ni);
let (hc, hw): (u32, u64) = scalar_at_bytes(d, hi);
if nw == 0 || hw == 0 {
// A byte no decoder carries matches one byte, and only the same one: a raw name keeps
// every byte it has instead of collapsing into a stand-in scalar.
if d[hi as usize] != needle[ni as usize] {
return None;
}
hi += 1;
ni += 1;
continue;
}
if !fold_eq_scalar(hc, nc) {
return None;
}
hi += hw;
ni += nw;
}
Some(hi)
}

/// Whether the lowercase ASCII letter `c` is the simple fold of a non-ASCII scalar, so a prefilter
/// over its two case bytes alone would miss that scalar's own encoding: Kelvin K (U+212A) folds
/// to `k`, and the long s (U+017F) folds to `s`.
#[inline]
pub(crate) fn folds_from_wide(c: u8) -> bool {
c == b'k' || c == b's'
}

/// First occurrence of `needle` in `d` under Unicode simple case folding, over raw bytes. A
/// needle that starts in ASCII uses its two case bytes as the prefilter (one SWAR pass finds the
/// candidates), so the scalar walk runs only where a match could start.
pub(crate) fn span_uni_fold(d: &[u8], needle: &[u8]) -> Option<Span> {
let n: u64 = needle.len() as u64;
if n == 0 {
return Some(Span { lo: 0, hi: 0 });
}
if d.is_empty() {
return None;
}
let lo: u8 = needle[0].to_ascii_lowercase();
let up: u8 = if lo != needle[0] {
needle[0]
} else {
lo ^ 32
};
// A needle that starts in ASCII prefilters on its two case bytes, but only when no non-ASCII
// scalar folds to that letter: simple folding takes the Kelvin sign (U+212A) to `k` and the
// long s (U+017F) to `s`, so those two letters scan every scalar start instead.
let ascii_prefilter: bool = needle[0] < 128 && !folds_from_wide(lo);
let mut at: u64 = 0;
while at < d.len() as u64 {
let hit: u64 = if ascii_prefilter {
rt::bytes::find_byte2(d, at, d.len() as u64, lo, up)
} else {
at
};
if hit >= d.len() as u64 {
return None;
}
if let Some(hi) = fold_match_at(d, hit, needle) {
return Some(Span { lo: hit, hi });
}
at = hit + 1;
}
None
}

/// First occurrence of pre-lowercased `needle_lo` in `buf` (`buf.len` >= 64) under ASCII folding.
pub(crate) fn find_folded_long(buf: &[u8], needle_lo: &[u8], first: u8, upper: u8, alpha: bool, w0: u32, mw0: u32, w1: u32, mw1: u32) -> u64 {
let m: u64 = needle_lo.len() as u64;
let n: u64 = buf.len() as u64;
let lim: u64 = n.wrapping_sub(m).wrapping_add(1);
let mut at: u64 = 0;
while at < lim {
let hit: u64 = if alpha {
rt::bytes::find_byte2(buf, at, lim, first, upper)
} else {
rt::bytes::find_byte(buf, at, lim, first)
};
if hit >= lim {
return n;
}
if m == 1 {
return hit;
}
if m == 2 {
if buf[hit.wrapping_add(1) as usize].to_ascii_lowercase() == needle_lo[1] {
return hit;
}
} else if m == 3 {
if buf[hit.wrapping_add(1) as usize].to_ascii_lowercase() == needle_lo[1] && buf[hit.wrapping_add(2) as usize].to_ascii_lowercase() == needle_lo[2] {
return hit;
}
} else if m <= 8 {
if (load_u32_le(buf, hit) | mw0) == w0 && (load_u32_le(buf, hit.wrapping_add(m).wrapping_sub(4)) | mw1) == w1 {
return hit;
}
} else if (load_u32_le(buf, hit) | mw0) == w0 && (load_u32_le(buf, hit.wrapping_add(m).wrapping_sub(4)) | mw1) == w1 && eq_folded_lower(&buf[hit.wrapping_add(4) as usize..hit.wrapping_add(m).wrapping_sub(4) as usize], &needle_lo[4..m.wrapping_sub(4) as usize]) {
return hit;
}
at = hit.wrapping_add(1);
}
n
}

#[inline(always)]
pub(crate) fn verify_folded_at(buf: &[u8], needle_lo: &[u8], m: u64, i: u64, w0: u32, mw0: u32, w1: u32, mw1: u32) -> bool {
if m == 2 {
return true;
}
if m == 3 {
return buf[i as usize].to_ascii_lowercase() == needle_lo[0] && buf[i.wrapping_add(1) as usize].to_ascii_lowercase() == needle_lo[1] && buf[i.wrapping_add(2) as usize].to_ascii_lowercase() == needle_lo[2];
}
if m <= 8 {
return (load_u32_le(buf, i) | mw0) == w0 && (load_u32_le(buf, i.wrapping_add(m).wrapping_sub(4)) | mw1) == w1;
}
(load_u32_le(buf, i) | mw0) == w0 && (load_u32_le(buf, i.wrapping_add(m).wrapping_sub(4)) | mw1) == w1 && eq_folded_lower(&buf[i.wrapping_add(4) as usize..i.wrapping_add(m).wrapping_sub(4) as usize], &needle_lo[4..m.wrapping_sub(4) as usize])
}

/// First occurrence of pre-lowercased `needle_lo` in `buf` under ASCII case folding, or `buf.len`.
pub(crate) fn find_folded_pair(buf: &[u8], needle_lo: &[u8], k1: u64, k2: u64, c1: u8, m1: u8, c2: u8, m2: u8, first: u8, upper: u8, alpha: bool, w0: u32, mw0: u32, w1: u32, mw1: u32) -> u64 {
let m: u64 = needle_lo.len() as u64;
let n: u64 = buf.len() as u64;
if m == 0 {
return 0;
}
if n < m {
return n;
}
if n >= 64 {
return find_folded_long(buf, needle_lo, first, upper, alpha, w0, mw0, w1, mw1);
}
if m == 1 {
if n >= 16 {
let vc1: U8x16 = U8x16::splat(c1);
let vm1: U8x16 = U8x16::splat(m1);
let mut at: u64 = 0;
while at.wrapping_add(16) <= n {
let mask: u32 = (U8x16::load(buf, at as usize) | vm1).eq(vc1).bitmask();
if mask != 0 {
return at.wrapping_add(mask.trailing_zeros() as u32 as u64);
}
at = at.wrapping_add(16);
}
if at < n {
let tail: u64 = n.wrapping_sub(16);
let mask: u32 = (U8x16::load(buf, tail as usize) | vm1).eq(vc1).bitmask();
if mask != 0 {
return tail.wrapping_add(mask.trailing_zeros() as u32 as u64);
}
}
return n;
}
for i in 0u64..n {
if (buf[i as usize] | m1) == c1 {
return i;
}
}
return n;
}
if k1 >= m || k2 >= m {
return n;
}
find_pair_short(buf, needle_lo, k1, k2, c1, m1, c2, m2, w0, mw0, w1, mw1, U8x16::splat(c1), U8x16::splat(m1), U8x16::splat(c2), U8x16::splat(m2), false)
}

/// Inline rare-pair core for `2 <= nv.len <= buf.len < 64` with caller-supplied SIMD splats.
#[inline(always)]
pub(crate) fn find_pair_short(buf: &[u8], nv: &[u8], k1: u64, k2: u64, c1: u8, m1: u8, c2: u8, m2: u8, w0: u32, mw0: u32, w1: u32, mw1: u32, vc1: U8x16, vm1: U8x16, vc2: U8x16, vm2: U8x16, exact: bool) -> u64 {
let m: u64 = nv.len() as u64;
let n: u64 = buf.len() as u64;
let lim: u64 = n.wrapping_sub(m).wrapping_add(1);
if lim >= 16 {
let mut at: u64 = 0;
while at.wrapping_add(16) <= lim {
let mut mask: u32 = if exact {
U8x16::load(buf, k1.wrapping_add(at) as usize).eq(vc1).bitmask() & U8x16::load(buf, k2.wrapping_add(at) as usize).eq(vc2).bitmask()
} else {
(U8x16::load(buf, k1.wrapping_add(at) as usize) | vm1).eq(vc1).bitmask() & (U8x16::load(buf, k2.wrapping_add(at) as usize) | vm2).eq(vc2).bitmask()
};
while mask != 0 {
let i: u64 = at.wrapping_add(mask.trailing_zeros() as u32 as u64);
if (if exact {
verify_exact_at(buf, nv, m, i, w0, w1)
} else {
verify_folded_at(buf, nv, m, i, w0, mw0, w1, mw1)
}) {
return i;
}
mask = mask & mask.wrapping_sub(1);
}
at = at.wrapping_add(16);
}
if at < lim {
let tail: u64 = lim.wrapping_sub(16);
let mut mask: u32 = if exact {
U8x16::load(buf, k1.wrapping_add(tail) as usize).eq(vc1).bitmask() & U8x16::load(buf, k2.wrapping_add(tail) as usize).eq(vc2).bitmask()
} else {
(U8x16::load(buf, k1.wrapping_add(tail) as usize) | vm1).eq(vc1).bitmask() & (U8x16::load(buf, k2.wrapping_add(tail) as usize) | vm2).eq(vc2).bitmask()
};
while mask != 0 {
let i: u64 = tail.wrapping_add(mask.trailing_zeros() as u32 as u64);
if (if exact {
verify_exact_at(buf, nv, m, i, w0, w1)
} else {
verify_folded_at(buf, nv, m, i, w0, mw0, w1, mw1)
}) {
return i;
}
mask = mask & mask.wrapping_sub(1);
}
}
return n;
}
let a = &buf[k1 as usize..k1.wrapping_add(lim) as usize];
let b = &buf[k2 as usize..k2.wrapping_add(lim) as usize];
for i in 0u64..lim {
if (a[i as usize] | m1) == c1 && (b[i as usize] | m2) == c2 && (if exact {
verify_exact_at(buf, nv, m, i, w0, w1)
} else {
verify_folded_at(buf, nv, m, i, w0, mw0, w1, mw1)
}) {
return i;
}
}
n
}

/// Hoisted rare-pair search delegating 1-byte needles and `>= 64`-byte subjects to the full helpers.
#[inline(always)]
pub(crate) fn find_pair_hoisted(buf: &[u8], nv: &[u8], k1: u64, k2: u64, c1: u8, m1: u8, c2: u8, m2: u8, w0: u32, mw0: u32, w1: u32, mw1: u32, vc1: U8x16, vm1: U8x16, vc2: U8x16, vm2: U8x16, exact: bool, first: u8, upper: u8, alpha: bool) -> u64 {
let m: u64 = nv.len() as u64;
let n: u64 = buf.len() as u64;
if n < m {
return n;
}
if m == 1 || n >= 64 || k1 >= m || k2 >= m {
return if exact {
find_exact_pair(buf, nv, k1, k2, c1, c2, w0, w1)
} else {
find_folded_pair(buf, nv, k1, k2, c1, m1, c2, m2, first, upper, alpha, w0, mw0, w1, mw1)
};
}
find_pair_short(buf, nv, k1, k2, c1, m1, c2, m2, w0, mw0, w1, mw1, vc1, vm1, vc2, vm2, exact)
}

/// Whether compiled matcher `c` matches `buf` without computing a highlight span.
#[inline(always)]
pub(crate) fn matches_compiled(c: &Compiled, buf: &[u8]) -> bool {
match c {
Compiled::Empty => true,
Compiled::Exact { needle, k1, k2, c1, c2, w0, w1 } => find_exact_pair(buf, needle, *k1, *k2, *c1, *c2, *w0, *w1) < buf.len() as u64,
Compiled::Whole(needle) => buf.len() == needle.len() && rt::bytes::eq(buf, needle),
Compiled::WholeFolded(needle_lo) => buf.len() == needle_lo.len() && eq_folded_lower(buf, needle_lo),
Compiled::WholeWide(needle) => matches!(span_whole_wide(buf, needle), Some(_)),
Compiled::Folded { needle_lo, k1, k2, c1, m1, c2, m2, first, upper, alpha, w0, mw0, w1, mw1 } => find_folded_pair(buf, needle_lo, *k1, *k2, *c1, *m1, *c2, *m2, *first, *upper, *alpha, *w0, *mw0, *w1, *mw1) < buf.len() as u64,
Compiled::FoldedWide(needle) => matches!(span_uni_fold(buf, needle), Some(_)),
Compiled::GlobAny => true,
Compiled::GlobSuffix { suffix, last, last_mask, folded } => match_glob_suffix(buf, suffix, *last, *last_mask, *folded),
Compiled::GlobPrefix { prefix, first, first_mask, folded } => match_glob_prefix(buf, prefix, *first, *first_mask, *folded),
Compiled::GlobAffix { prefix, suffix, first, first_mask, last, last_mask, folded } => match_glob_affix(buf, prefix, suffix, *first, *first_mask, *last, *last_mask, *folded),
Compiled::GlobContainsExact { needle, k1, k2, c1, c2, w0, w1 } => find_exact_pair(buf, needle, *k1, *k2, *c1, *c2, *w0, *w1) < buf.len() as u64,
Compiled::GlobContainsFolded { needle_lo, k1, k2, c1, m1, c2, m2, first, upper, alpha, w0, mw0, w1, mw1 } => find_folded_pair(buf, needle_lo, *k1, *k2, *c1, *m1, *c2, *m2, *first, *upper, *alpha, *w0, *mw0, *w1, *mw1) < buf.len() as u64,
Compiled::Glob { pat, folded } => heme_walk::glob_at_bytes(pat, buf, if *folded {
heme_walk::CaseMode::Insensitive
} else {
heme_walk::CaseMode::Sensitive
}),
Compiled::Regex { re, pre } => matches_regex(re, pre, buf),
}
}

impl Pattern {
/// Matches `p` against arbitrary raw OS bytes without trapping on invalid UTF-8, and without
/// dropping the entry either: every engine reads the bytes themselves, so a name a decoder cannot
/// carry is searched like any other (fd prints it too).
#[inline]
pub fn span_one_bytes(&self, buf: &[u8]) -> Option<Span> {
span_of_compiled(&self.compiled, buf)
}
}

impl Pattern {
/// Whether `p` matches `leaf` (both primary and `--and` matchers) when no highlight span is needed.
#[inline(always)]
pub fn matches_leaf(&self, leaf: &[u8]) -> bool {
if !matches_compiled(&self.compiled, leaf) {
return false;
}
self.ands.is_empty() || self.extra_match(leaf)
}
}

impl Pattern {
/// Highlight span of `p` inside `leaf` (both primary and `--and` matchers) when `p.reach is .Leaf`.
#[inline]
pub fn span_leaf(&self, leaf: &[u8]) -> Option<Span> {
if !self.ands.is_empty() && !self.extra_match(leaf) {
return None;
}
span_of_compiled(&self.compiled, leaf)
}
}

/// [[Pattern.span_one_bytes]] for one matcher, so the `--and` test reads a pattern's matcher
/// without building a whole `Pattern` for it.
pub fn span_of_compiled(c: &Compiled, buf: &[u8]) -> Option<Span> {
match c {
Compiled::Empty => Some(Span { lo: 0, hi: 0 }),
Compiled::Exact { needle, k1, k2, c1, c2, w0, w1 } => span_exact_pair(buf, needle, *k1, *k2, *c1, *c2, *w0, *w1),
Compiled::Whole(needle) => span_whole(buf, needle),
Compiled::WholeFolded(needle_lo) => span_whole_folded(buf, needle_lo),
Compiled::WholeWide(needle) => span_whole_wide(buf, needle),
Compiled::Folded { needle_lo, k1, k2, c1, m1, c2, m2, first, upper, alpha, w0, mw0, w1, mw1 } => {
let nv = needle_lo;
let at: u64 = find_folded_pair(buf, nv, *k1, *k2, *c1, *m1, *c2, *m2, *first, *upper, *alpha, *w0, *mw0, *w1, *mw1);
if at < buf.len() as u64 {
Some(Span { lo: at, hi: at + nv.len() as u64 })
} else {
None
}
},
Compiled::FoldedWide(needle) => span_uni_fold(buf, needle),
Compiled::GlobAny => Some(Span { lo: 0, hi: buf.len() as u64 }),
Compiled::GlobSuffix { suffix, last, last_mask, folded } => if match_glob_suffix(buf, suffix, *last, *last_mask, *folded) {
Some(Span { lo: 0, hi: buf.len() as u64 })
} else {
None
},
Compiled::GlobPrefix { prefix, first, first_mask, folded } => if match_glob_prefix(buf, prefix, *first, *first_mask, *folded) {
Some(Span { lo: 0, hi: buf.len() as u64 })
} else {
None
},
Compiled::GlobAffix { prefix, suffix, first, first_mask, last, last_mask, folded } => if match_glob_affix(buf, prefix, suffix, *first, *first_mask, *last, *last_mask, *folded) {
Some(Span { lo: 0, hi: buf.len() as u64 })
} else {
None
},
Compiled::GlobContainsExact { needle, k1, k2, c1, c2, w0, w1 } => if find_exact_pair(buf, needle, *k1, *k2, *c1, *c2, *w0, *w1) < buf.len() as u64 {
Some(Span { lo: 0, hi: buf.len() as u64 })
} else {
None
},
Compiled::GlobContainsFolded { needle_lo, k1, k2, c1, m1, c2, m2, first, upper, alpha, w0, mw0, w1, mw1 } => if find_folded_pair(buf, needle_lo, *k1, *k2, *c1, *m1, *c2, *m2, *first, *upper, *alpha, *w0, *mw0, *w1, *mw1) < buf.len() as u64 {
Some(Span { lo: 0, hi: buf.len() as u64 })
} else {
None
},
Compiled::Glob { pat, folded } => if heme_walk::glob_at_bytes(pat, buf, if *folded {
heme_walk::CaseMode::Insensitive
} else {
heme_walk::CaseMode::Sensitive
}) {
Some(Span { lo: 0, hi: buf.len() as u64 })
} else {
None
},
Compiled::Regex { re, pre } => if !regex_pre_ok(pre, buf) {
None
} else {
match heme_regex::find_bytes(re, buf) {
Some(sp) => Some(Span { lo: sp.lo, hi: sp.hi }),
None => None,
}
},
}
}

impl Pattern {
/// Adds one `--and` pattern: every extra pattern must match the same subject as the first.
pub fn and_text(&mut self, text: &str, kind: Kind, case: Case) -> Result<(), heme_regex::Refused> {
let extra: Pattern = Pattern::compile_in(rt::path::host_flavor(), text, kind, case, self.reach)?;
self.ands.push(extra.compiled);
Ok(())
}
}

impl Pattern {
/// Whether every `--and` matcher matches `subject` (the leaf or the whole path the caller chose).
#[inline]
pub fn extra_match(&self, subject: &[u8]) -> bool {
if self.ands.is_empty() {
return true;
}
for i in 0..self.ands.len() as u64 {
if !matches_compiled(&self.ands[i as usize], subject) {
return false;
}
}
true
}
}

/// The index just past the `]` that closes the class opened at `open`, or the syntax error that
/// stops it. Mirrors the matcher's class grammar (a leading `!`/`^`, a literal first `]`,
/// `\`-escapes, `[:name:]` tokens) and rejects the malformed classes `globset`/fd reject.
pub(crate) fn glob_class_end(text: &str, open: u64) -> (u64, Option<Str>) {
let n: u64 = text.len() as u64;
let mut j: u64 = open + 1;
if j < n && (text.as_bytes()[j as usize] == b'!' || text.as_bytes()[j as usize] == b'^') {
j += 1;
}
let mut first: bool = true;
while j < n {
let c: u8 = text.as_bytes()[j as usize];
if !first && c == b']' {
return (j + 1, None);
}
if c == b'[' && j + 1 < n && text.as_bytes()[(j + 1) as usize] == b':' {
let mut k: u64 = j + 2;
let mut found: bool = false;
let mut close: u64 = 0;
while k + 1 < n {
if text.as_bytes()[k as usize] == b':' && text.as_bytes()[(k + 1) as usize] == b']' {
close = k + 2;
found = true;
break;
}
k += 1;
}
if found {
if close < n {
j = close;
first = false;
continue;
}
// `[[:alpha:]`: fd/globset read the token's own `]` as the class close.
return (n, None);
}
}
let mut v: u64 = c as u64;
if c == b'\\' && j + 1 < n {
v = text.as_bytes()[(j + 1) as usize] as u64;
j += 2;
} else {
j += 1;
}
first = false;
if j < n && text.as_bytes()[j as usize] == b'-' && j + 1 < n && text.as_bytes()[(j + 1) as usize] != b']' {
j += 1;
let mut w: u64 = 0;
let mut took: bool = false;
if j < n {
if text.as_bytes()[j as usize] == b'\\' && j + 1 < n {
w = text.as_bytes()[(j + 1) as usize] as u64;
took = true;
j += 2;
} else {
w = text.as_bytes()[j as usize] as u64;
took = true;
j += 1;
}
}
if took && w < v {
let lo: Str = rt::text::from_utf8_lossy(&[v as u8]);
let hi: Str = rt::text::from_utf8_lossy(&[w as u8]);
return (j, Some(rt::text(&[&"invalid range; '", &lo, &"' > '", &hi, &"'"])));
}
}
}
(n, Some(Str::lit("unclosed character class; missing ']'")))
}

/// The first syntax error fd would refuse in a `-g` glob, or `None` when the matcher reads it.
/// Classes are validated by [[glob_class_end]]; a brace group must be opened and closed.
pub fn glob_syntax_error(text: &str) -> Option<Str> {
let n: u64 = text.len() as u64;
let mut braces: u64 = 0;
let mut i: u64 = 0;
while i < n {
let c: u8 = text.as_bytes()[i as usize];
if c == b'\\' {
if i + 1 < n {
i += 2;
} else {
i += 1;
}
continue;
}
if c == b'{' {
braces += 1;
i += 1;
continue;
}
if c == b'}' {
if braces == 0 {
return Some(Str::lit("unopened alternate group; missing '{' (escape it with '[}]')"));
}
braces -= 1;
i += 1;
continue;
}
if c == b'[' {
match glob_class_end(text, i) {
(end, Some(why)) => return Some(why),
(end, None) => { i = end; },
}
continue;
}
i += 1;
}
if braces > 0 {
return Some(Str::lit("unclosed alternate group; missing '}' (escape it with '[{]')"));
}
None
}
