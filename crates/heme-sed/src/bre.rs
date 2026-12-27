//! `apps/bsed/bre.blood`.
use crate::*;

// bre: the GNU sed pattern compiler, matcher dispatch and `s///` substitution kernel.
//
// A sed script hands this module a raw BRE or ERE pattern; `compile_sed_regex` rewrites it into
// the equivalent `pkg/regex` pattern under `(?s-u)` (dot matches a line feed, ASCII byte classes
// and ASCII case folding, matching `LC_ALL=C gsed 4.9`), picks the cheapest engine that answers
// it exactly, and returns a `CompiledRegex`. Five engines bypass the general DFA:
//
// - `Literal`: the whole pattern is literal bytes, so a byte search is the answer.
// - `AnchorStart` / `AnchorEnd`: the pattern is a bare `^` or `$`, which can only match at one
//   offset of a line, so no scan happens at all.
// - `ByteClassPlus`: the pattern is one ASCII class plus `+` (`[class]+`, `[class]\+` or
//   `[class][class]*`), so a 256-byte membership table is the answer (`s/[0-9]+/NUM/g`).
// - `PivotPair`: the pattern is `<class>+ <pivot> <class>+` with a pivot byte in neither class, so
//   one SIMD byte search per match finds it and both sides are the pivot's neighbour runs
//   (`s/\([a-z]\+\)=\([0-9]\+\)/\2:\1/g`).
// - `Dfa`: everything else, with a reusable `Pike` for capture queries.
//
// Backreferences (the one thing `pkg/regex`'s default dialect refuses) compile through the
// bounded-backtracking `PcreMatcher` instead, with GNU's `\<`/`\>` spelled as lookarounds.
//
// `RegexScratch` pre-allocates one work buffer per regex in a `Program`, so matching a line
// allocates nothing; `apply_subst_on_slice` then replays GNU sed's exact `s///` rules, including
// its empty-match suppression (`s/a*/X/g` on `baaac` is `XbXcX`) and `\U`/`\L`/`\u`/`\l` case
// conversion.
/// The most capture slots GNU sed can address in a replacement (`\0`..`\9`).
pub(crate) const CAP_SLOTS: u64 = 10;

/// Upper bound on capture groups we count; `pkg/regex` reads at most 64.
pub(crate) const MAX_GROUPS: u8 = 63;

/// Capture spans of one match: group 0 is the whole match, 1..=9 are `\(...\)` groups.
#[derive(Clone, Copy, Debug)]
pub struct MatchCaps {
pub matched: bool,
pub starts: [u64; 10],
pub ends: [u64; 10],
pub present: [bool; 10],
}

/// Reusable per-regex engine scratch for one `Program`.
///
/// `pike_map[i]` is the `pike_work` slot of regex `i`, or `None` when it needs none;
/// `pcre_map[i]` is the `pcre_scratch` slot of regex `i`. Building this once makes every later
/// match and capture query allocation-free.
#[derive(Debug)]
pub struct RegexScratch {
pub pike_work: Vec<heme_regex::PikeWork>,
pub pike_map: Vec<Option<u32>>,
pub pike_end_work: Vec<heme_regex::PikeWork>,
pub pike_end_map: Vec<Option<u32>>,
pub matcher_scratch: heme_regex::Scratch,
pub pcre_scratch: Vec<heme_regex::PcreScratch>,
pub pcre_map: Vec<Option<u32>>,
}

/// One parsed bracket expression: the ERE text to splice into the pattern, its 256-byte
/// membership table (already complemented for `^`), and the index just past the closing `]`.
#[derive(Debug)]
pub(crate) struct BreBracket {
pub(crate) text: Bytes,
pub(crate) table: [u8; 256],
pub(crate) end: u64,
}

/// A translated pattern plus the facts the compiler needs after rewriting.
#[derive(Debug)]
pub(crate) struct BreTranslated {
pub(crate) ere: Bytes,
pub(crate) groups: u8,
pub(crate) has_backref: bool,
pub(crate) anchored_end: bool,
}

/// One `\{m,n\}`-style bound, parsed but not yet rendered.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BreInterval {
pub(crate) valid: bool,
pub(crate) closed: bool,
pub(crate) has_min: bool,
pub(crate) has_max: bool,
pub(crate) has_comma: bool,
pub(crate) min: u64,
pub(crate) max: u64,
pub(crate) next: u64,
}

/// A decoded GNU byte escape, including the index just past its source text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SedEscape {
pub(crate) found: bool,
pub(crate) val: u8,
pub(crate) next: u64,
}

/// One item inside a bracket expression: a single byte or a `[:class:]` name.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BreClassAtom {
pub(crate) ok: bool,
pub(crate) is_byte: bool,
pub(crate) is_posix: bool,
pub(crate) val: u8,
pub(crate) name_start: u64,
pub(crate) name_end: u64,
pub(crate) next: u64,
}

/// The `[class]+` fast-path table, when `detect_class_plus` recognised one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BreClassPlus {
pub(crate) has: bool,
pub(crate) table: [u8; 256],
}

/// The `<class>+<pivot><class>+` fast-path tables, when `detect_pivot_pair` recognised one.
///
/// `left_group` / `right_group` are the capture slot each side fills (0 when that side is not
/// parenthesised), so the pair is two optional groups in reading order.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BrePivotPair {
pub(crate) has: bool,
pub(crate) pivot: u8,
pub(crate) left_table: [u8; 256],
pub(crate) right_table: [u8; 256],
pub(crate) left_group: u8,
pub(crate) right_group: u8,
}

// ---------------------------------------------------------------------------------------------
// Scratch
// ---------------------------------------------------------------------------------------------
/// One `PikeWork` for every `Dfa` / `ByteClassPlus` / `PivotPair` regex and one `PcreScratch`
/// for every `Pcre` regex, indexed by regex id so `regex_find_at` never scans or allocates.
/// An unallocated scratch placeholder populated lazily once a chunk invokes a regex engine.
pub(crate) fn regex_scratch_empty() -> RegexScratch {
RegexScratch { pike_work: Vec::new(), pike_map: Vec::new(), pike_end_work: Vec::new(), pike_end_map: Vec::new(), matcher_scratch: heme_regex::Scratch::new(), pcre_scratch: Vec::new(), pcre_map: Vec::new() }
}

impl RegexScratch {
pub fn for_program(prog: &Program) -> RegexScratch {
let n: u64 = prog.regexes.len() as u64;
let mut pike_map: Vec<Option<u32>> = vec![None; n as usize];
let mut pike_end_map: Vec<Option<u32>> = vec![None; n as usize];
let mut pcre_map: Vec<Option<u32>> = vec![None; n as usize];
let mut pike_work: Vec<heme_regex::PikeWork> = Vec::new();
let mut pike_end_work: Vec<heme_regex::PikeWork> = Vec::new();
let mut pcre_scratch: Vec<heme_regex::PcreScratch> = Vec::new();
for i in 0..n {
match &prog.regexes[i as usize].engine {
RegexEngine::Dfa { pike, pike_end, .. } => {
pike_map[i as usize] = Some(pike_work.len() as u64 as u32);
pike_work.push(pike.work());
if let Some(pe) = pike_end {
pike_end_map[i as usize] = Some(pike_end_work.len() as u64 as u32);
pike_end_work.push(pe.work());
}
},
RegexEngine::ByteClassPlus { pike, .. } => {
pike_map[i as usize] = Some(pike_work.len() as u64 as u32);
pike_work.push(pike.work());
},
RegexEngine::PivotPair { pike, .. } => {
pike_map[i as usize] = Some(pike_work.len() as u64 as u32);
pike_work.push(pike.work());
},
RegexEngine::Pcre { matcher, .. } => {
pcre_map[i as usize] = Some(pcre_scratch.len() as u64 as u32);
pcre_scratch.push(matcher.scratch());
},
RegexEngine::Literal { .. } => {},
RegexEngine::AnchorStart => {},
RegexEngine::AnchorEnd => {},
}
}
RegexScratch { pike_work, pike_map, pike_end_work, pike_end_map, matcher_scratch: heme_regex::Scratch::new(), pcre_scratch, pcre_map }
}
}

// ---------------------------------------------------------------------------------------------
// Text emitters
// ---------------------------------------------------------------------------------------------
/// `\xNN`, so a raw byte never reaches `pkg/regex` as a UTF-8 scalar.
pub(crate) fn push_hex_byte(out: &mut Bytes, b: u8) {
rt::push_byte(out, b'\\');
rt::push_byte(out, b'x');
rt::push_byte(out, rt::enc::hex_digit_lower((b >> 4u8) as u64));
rt::push_byte(out, rt::enc::hex_digit_lower((b & 15) as u64));
}

/// One literal byte in ERE text: metacharacters escaped, controls and high bytes as `\xNN`.
pub(crate) fn push_ere_byte(out: &mut Bytes, b: u8) {
if b == b'.' || b == b'\\' || b == b'^' || b == b'$' || b == b'*' || b == b'+' || b == b'?' || b == b'(' || b == b')' || b == b'[' || b == b']' || b == b'{' || b == b'}' || b == b'|' {
rt::push_byte(out, b'\\');
rt::push_byte(out, b);
} else if b == 10 {
rt::push_byte(out, b'\\');
rt::push_byte(out, b'n');
} else if b == 9 {
rt::push_byte(out, b'\\');
rt::push_byte(out, b't');
} else if b == 13 {
rt::push_byte(out, b'\\');
rt::push_byte(out, b'r');
} else if b < 32 || b == 127 || b >= 128 {
push_hex_byte(out, b);
} else {
rt::push_byte(out, b);
}
}

/// One literal byte inside a bracket expression. `&`, `~` and `[` are escaped too because
/// `pkg/regex` reads `&&`, `~~` and `[` as class operators or a nested class.
pub(crate) fn push_class_byte(out: &mut Bytes, b: u8) {
if b == 10 {
rt::push_byte(out, b'\\');
rt::push_byte(out, b'n');
} else if b == 9 {
rt::push_byte(out, b'\\');
rt::push_byte(out, b't');
} else if b == 13 {
rt::push_byte(out, b'\\');
rt::push_byte(out, b'r');
} else if b == 92 {
rt::push_byte(out, b'\\');
rt::push_byte(out, b'\\');
} else if b < 32 || b == 127 || b >= 128 {
push_hex_byte(out, b);
} else if b == b']' || b == b'^' || b == b'-' || b == b'[' || b == b'&' || b == b'~' {
rt::push_byte(out, b'\\');
rt::push_byte(out, b);
} else {
rt::push_byte(out, b);
}
}

pub(crate) fn push_dec(out: &mut Bytes, v: u64) {
let mut digits: [u8; 20] = [0u8; 20];
let mut n: u64 = 0;
let mut x: u64 = v;
if x == 0 {
rt::push_byte(out, b'0');
return;
}
while x > 0 {
digits[n as usize] = (48 + (x % 10)) as u8;
x = x / 10;
n = n + 1;
}
let mut k: u64 = n;
while k > 0 {
k = k - 1;
rt::push_byte(out, digits[k as usize]);
}
}

/// Wrap everything from `at` in `(?:...)`, so a quantifier that follows a quantifier applies to
/// the whole previous expression (`a*\+` in BRE is `(?:a*)+`, not the lazy `a*+`).
pub(crate) fn wrap_tail(out: &mut Bytes, at: u64) {
if at >= out.len() as u64 {
return;
}
let mut fresh: Bytes = Bytes::new();
rt::push_bytes(&mut fresh, &out[..at as usize]);
rt::push_byte(&mut fresh, b'(');
rt::push_byte(&mut fresh, b'?');
rt::push_byte(&mut fresh, b':');
rt::push_bytes(&mut fresh, &out[at as usize..]);
rt::push_byte(&mut fresh, b')');
*out = fresh;
}

pub(crate) fn push_group_open(out: &mut Bytes, groups: &mut u8, group_starts: &mut Vec<u64>, atom_start: &mut u64) {
let start: u64 = out.len() as u64;
group_starts.push(start);
*atom_start = start;
rt::push_byte(out, b'(');
if *groups < MAX_GROUPS {
*groups = *groups + 1;
}
}

pub(crate) fn push_group_close(out: &mut Bytes, group_starts: &mut Vec<u64>, atom_start: &mut u64) -> Result<(), SedError> {
let n: u64 = group_starts.len() as u64;
if n == 0 {
return Err(make_error("Unmatched ) or \\)"));
}
*atom_start = group_starts[(n - 1) as usize];
group_starts.truncate((n - 1) as usize);
rt::push_byte(out, b')');
Ok(())
}

pub(crate) fn push_alternation(out: &mut Bytes, depth: u64, top_alt: &mut bool) {
rt::push_byte(out, b'|');
if depth == 0 {
*top_alt = true;
}
}
