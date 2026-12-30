//! `pkg/regex/match.blood`.
use crate::*;

/// A DFA over a pattern's classes. State 0 is dead and 1 the start: `next[state * stride + class]`
/// is the state after one scalar of `class`, and bit `k` of `accepts[state]` says a match can end
/// there when the next symbol is class `k`, or end of input for the bit `one << stride`. Keeping
/// the whole mask, not one bit, is what makes `$` and `(?!X)` mean what they say: end of input and
/// the scalar outside `X` are different questions, and a search asks one of them per position.
/// `alphabet` maps a scalar to its class, as for `reader`.
///
/// `fwd` and `un` restate that table for scanning raw bytes: one `u32` per state and class, with
/// the next state already shifted into its row, so a step is one array load. `fwd` starts where
/// the pattern does and `un` may start a match at any symbol. A positive run can encode these
/// transitions with one counter in `prog.run`. `fast` means one class covers all wide scalars.
#[derive(Clone, Debug)]
pub struct Matcher {
pub(crate) stride: u64,
pub(crate) next: Vec<u16>,
pub(crate) accepts: Vec<u64>,
pub(crate) inv: Vec<u64>,
pub(crate) alphabet: Alphabet,
/// The pattern starts with `^`, so a search may only try the first byte.
pub(crate) anchored: bool,
pub(crate) fwd: Dfa,
pub(crate) un: Dfa,
pub(crate) fast: bool,
/// What a search from every position may jump over while idle in start state(s).
pub(crate) skip: SkipKind,
pub(crate) lead: LeadSkip,
pub(crate) inner: InnerSkip,
/// Aho–Corasick automaton for a `65+`-arm literal alternation: it answers `find` / `is_match` /
/// `find_all` exactly (leftmost-first), so the scan never steps every arm at every byte.
pub(crate) wide: Option<AhoCorasick>,
/// Whole-buffer required-byte prefilter derived from the parsed AST.
pub(crate) prefilter: Prefilter,
/// Class bitmask of `\w` when the pattern uses `\b`/`\B`, or `0` otherwise.
pub(crate) word_mask: u64,
/// Anchored start state when preceded by a word scalar (`2` if distinct from state `1`).
pub(crate) word_start: u64,
/// Compact PikeVM bytecode (shares `alphabet`), enabling `captures` on every `Matcher`.
pub(crate) prog: PikeProg,
/// Route `matches` / `is_match` / `find` / `find_all` through `prog` (lazy, multiline, mixed anchor).
pub(crate) use_pike: bool,
/// Whole-word (`-w`) wrapper active: invalid UTF-8 adjacent to a match disqualifies the boundary.
pub(crate) wrap_word: bool,
/// A match may not start next to a stray ill-formed UTF-8 byte: `-w`'s `(?<!\w)` and a
/// Unicode `\b{start-half}` both need a real scalar before the match, so the scan pins the
/// lane a broken byte resets to at the word lane instead of re-decoding across it.
pub(crate) ill_prev_word: bool,
/// The pattern's `\b`/`\B` reads the Unicode word set: the scalar before a position is
/// re-decoded across up to three stray continuation bytes (`regex-automata`'s `decode_last`),
/// where an ASCII `\b` calls that byte non-word. False without a word boundary.
pub(crate) word_uni: bool,
/// The pattern contains a Unicode `\B` or non-lazy unwrapped Unicode `\b{start-half}` mixed
/// with a prior-scalar boundary. The 2-lane DFA handles ASCII and valid UTF-8 scalar edges,
/// bailing to the PikeVM only after an ill-formed UTF-8 byte or mid-scalar left edge.
pub(crate) has_uni_nwb: bool,
/// Cached single-byte (or ASCII-folded single-letter) lead for `find_all_lead_byte_into`.
pub(crate) single_lead: SingleLead,
/// Return POSIX leftmost-longest whole-match spans across every backend (DFA, PikeVM, Teddy, Aho-Corasick).
pub(crate) longest: bool,
/// Cached EOF-only acceptance summary for unanchored `is_match` scans.
pub(crate) eof_anchor: EofAnchor,
}

/// The bytes that leave an unanchored search's idle start state(s): 1..3 exact ASCII bytes,
/// 2..3 ASCII case-folded letter pairs, or a contiguous ASCII range of at most 32.
#[derive(Clone, Copy, Debug)]
pub(crate) enum SkipKind {
None,
Byte(u8),
Byte2 { a: u8, b: u8 },
Byte3 { a: u8, b: u8, c: u8 },
Fold2 { a: u8, b: u8 },
Fold3 { a: u8, b: u8, c: u8 },
Range { lo: u8, span: u8 },
}

/// Compile-time summary for an unanchored flat DFA whose accepting states match only at EOF.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EofAnchor {
Absent,
Unbounded(u64),
Bounded { max_bytes: u64, last_mask: u64 },
}

/// One row per state of `1 << shift` entries: `trans[state << shift | class]`. The state part of
/// an entry is already scaled, so a scan reads `trans[(state & STATE_MASK) + class]` and its top
/// bits say what the arrival state accepts. Empty for a counted run or an oversized table. When
/// `Matcher.eof_anchor` is not `.Absent`, `un.direct` omits `0x8000`, so every `un.direct` loop
/// checks `un_eof_step(..., true)` at `d.len` (and `find_all_direct_into` is skipped for EOF-only matchers).
#[derive(Clone, Debug)]
pub(crate) struct Dfa {
pub(crate) trans: Vec<u32>,
pub(crate) accepts: Vec<u64>,
pub(crate) inv: Vec<u64>,
pub(crate) shift: u8,
pub(crate) direct: Vec<u16>,
}

/// An entry's arrival state accepts for some next symbol.
pub(crate) const MATCH_BIT: u32 = 1u32 << 31u32;

/// An entry's arrival state accepts whatever comes next, end of input included, so a scan stops
/// without reading another symbol.
pub(crate) const PURE_MATCH_BIT: u32 = 1u32 << 30u32;

/// The state part of a flat transition entry: both tag bits cleared.
pub(crate) const STATE_MASK: u32 = 0x3fff_ffff;

/// Maximum states eligible for a compact 256-entry direct `u16` ASCII transition table
/// (`63 << 8 = 0x3f00 <= DSTATE_MASK`, at most 32 KiB per table, keeping bits 14..15 free for
/// accept tags and `DWIDE_ENTRY = 0xffff` for non-ASCII bytes).
pub(crate) const DIRECT_MAX_STATES: u64 = 64;

pub(crate) const DIRECT_MAX_ENTRIES: u64 = 16384;

pub(crate) const DPURE_MATCH_BIT: u32 = 0x4000;

pub(crate) const DSTATE_MASK: u32 = 0x3fff;

pub(crate) const DDEAD_ENTRY: u16 = 0xfffe;

pub(crate) const DDEAD_U32: u32 = 0xfffe;

pub(crate) const DWIDE_ENTRY: u16 = 0xffff;

/// The most states a matcher may have; a pattern that needs more is refused. A bounded repeat
/// costs one state per copy, so a four-digit bound (`a{1,4096}`) must fit: the cap leaves room for
/// a two-symbol body (`(ab){1,4096}`) at 2 states a copy. `COMPILE_WORK_BUDGET` still bounds the
/// work and memory a compile may spend, so a larger cap cannot become a DoS.
pub(crate) const MATCH_STATES: u64 = 16384;

/// The most entries one flat table may hold: a megabyte of states and classes.
pub(crate) const FLAT_ENTRIES: u64 = 262144;

/// A table that was not built.
pub(crate) fn match_no_dfa() -> Dfa {
Dfa { trans: Vec::new(), accepts: Vec::new(), inv: Vec::new(), shift: 0, direct: Vec::new() }
}

impl Matcher {
/// Whether `m` routes matching through the general Pike engine instead of a deterministic scan.
pub fn uses_pike(&self) -> bool {
self.use_pike
}
}

impl Matcher {
/// Whether a search may only match at the beginning of the input.
#[inline]
pub fn is_anchored(&self) -> bool {
self.anchored
}
}

impl Matcher {
/// Whether all wide scalars share one DFA class, enabling the byte-scan fast path.
#[inline]
pub fn has_fast_wide_class(&self) -> bool {
self.fast
}
}

impl Matcher {
/// The sound required-byte filter available to a caller driving its own scan.
#[inline]
pub fn prefilter(&self) -> Prefilter {
self.prefilter
}
}

/// Pattern syntax grammar accepted by `Matcher.compile` and `Matcher.compile_with_unicode`.
///
/// `PosixBre` and `PosixEre` parse the linear-time subset of POSIX.1-2017 BRE (§9.3) and
/// ERE (§9.4), without GNU BRE extensions (`\+`, `\?`, `\|`) or Perl escapes (`\d`, `\w`,
/// `\s`). Backreferences (`\1`–`\9`), collating symbols (`[[.ch.]]`), equivalence classes
/// (`[[=a=]]`), and negated `[:^...:]` classes fail with `Refused`. In `PosixEre`, an unmatched
/// `)` and a bare `}` outside a bound match literally per POSIX.1-2017 §9.4.3. Set
/// `CompileOptions.longest = true` to request POSIX leftmost-longest spans on PikeVM paths;
/// `.` excludes newline and `^`/`$` match start/end of input, matching `Matcher`'s defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
/// Default `pkg/regex` syntax.
Default,
/// POSIX.1-2017 Extended Regular Expressions (ERE, §9.4).
PosixEre,
/// POSIX.1-2017 Basic Regular Expressions (BRE, §9.3).
PosixBre,
}
rt::shown_piece!(Dialect);
impl std::fmt::Display for Dialect {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Dialect::Default => f.write_str("Dialect.Default"),
Dialect::PosixEre => f.write_str("Dialect.PosixEre"),
Dialect::PosixBre => f.write_str("Dialect.PosixBre"),
}
}
}

/// Options controlling how `Matcher.compile`, `Matcher.compile_with_unicode`, and
/// `Matcher.from_parsed` parse and compile a pattern.
#[derive(Clone, Copy, Debug)]
pub struct CompileOptions {
/// Start parsing in Unicode mode (`true`) or byte mode (`false`, `rg --no-unicode`) until an
/// inline `(?u)` or `(?-u)` switches it. Ignored by `Matcher.from_parsed`.
pub unicode: bool,
/// Read POSIX bracket classes (such as `[[:alpha:]]`) as Unicode properties instead of ASCII
/// subsets (the Oniguruma/jq reading). Ignored by `Matcher.from_parsed`.
pub ucp: bool,
/// Wrap the pattern in whole-word boundaries `(?<!\w)(?:...)(?!\w)` (`rg -w`).
pub word: bool,
/// Parse and DFA compilation budget (`ConstBounded` vs `Runtime` PikeVM fallback).
pub budget: BudgetMode,
/// Return POSIX leftmost-longest whole-match spans across every backend (DFA, PikeVM, Teddy,
/// and Aho-Corasick). Intended for patterns without submatch captures; `captures` keeps
/// ordered-alternative semantics when `prog.captures >= 1` (with zero groups it stays
/// leftmost-longest).
pub longest: bool,
/// Pattern syntax grammar (`Default`, `PosixEre`, or `PosixBre`). Ignored by
/// `Matcher.from_parsed`.
pub dialect: Dialect,
}

impl Matcher {
/// Parse `pattern` against the builtin pinned UCD 16.0.0 tables and compile it to a `Matcher`.
/// Supports inline `(?-u)` / `(?u)` / `(?s)` flags under `Dialect.Default`, or POSIX.1-2017
/// BRE/ERE under `Dialect.PosixBre` / `Dialect.PosixEre`; refuses unsupported syntax, unknown
/// properties, or patterns exceeding the selected `options.budget`.
pub fn compile(pattern: &str, options: CompileOptions) -> Result<Matcher, Refused> {
let parsed: Parsed = parse_with_dialect(pattern, &empty_unicode(), true, options.budget, Flags { icase: false, unicode: options.unicode, dotall: false, multiline: false, crlf: false, extended: false, swap_greed: false }, options.ucp, false, options.dialect)?;
let m: Matcher = if options.word {
let ws: Set = if parsed.word_unicode {
Set { ranges: word_ranges() }
} else {
pat_ascii_word()
};
word_matcher(parsed, ws, options.budget)?
} else {
matcher_from_parsed(&parsed, WB_NONE, false, options.budget)?
};
Ok(apply_longest(m, options.longest))
}
}

impl Matcher {
/// Parse `pattern` against caller-pinned `tables` (such as `regex.ascii()`) and compile it to a
/// `Matcher`.
pub fn compile_with_unicode(pattern: &str, tables: &Unicode, options: CompileOptions) -> Result<Matcher, Refused> {
let parsed: Parsed = parse_with_dialect(pattern, tables, false, options.budget, Flags { icase: false, unicode: options.unicode, dotall: false, multiline: false, crlf: false, extended: false, swap_greed: false }, options.ucp, false, options.dialect)?;
let m: Matcher = if options.word {
let ws: Set = if parsed.word_unicode {
let mut p: Parser = pat_parser("", false);
pat_word(&mut p, tables)?
} else {
pat_ascii_word()
};
word_matcher(parsed, ws, options.budget)?
} else {
matcher_from_parsed(&parsed, WB_NONE, false, options.budget)?
};
Ok(apply_longest(m, options.longest))
}
}

impl Matcher {
/// Compile an already-parsed `Parsed` tree to a `Matcher` without re-parsing.
/// Applies `options.word`, `options.budget`, and `options.longest`; `options.unicode`,
/// `options.ucp`, and `options.dialect` are parse-time options and do not alter `parsed`. Whole-word compilation
/// (`word: true`) of a tree parsed against custom pinned `Unicode` tables in Unicode mode requires
/// `Matcher.compile_with_unicode`.
pub fn from_parsed(parsed: &Parsed, options: CompileOptions) -> Result<Matcher, Refused> {
let m: Matcher = if options.word {
if !parsed.builtin && parsed.word_unicode {
return Err(Refused { from: 0, to: parsed.text_len, why: Str::lit("whole-word compilation of custom Unicode tables requires Matcher.compile_with_unicode") });
}
let ws: Set = if parsed.word_unicode {
Set { ranges: word_ranges() }
} else {
pat_ascii_word()
};
if ws.ranges.is_empty() {
return Err(Refused { from: 0, to: parsed.text_len, why: Str::lit("the pinned Unicode rows name no scalar for this class") });
}
let wid: u64 = find_word_set(&parsed.sets, &ws);
if wid < parsed.sets.len() as u64 {
matcher_from_parsed(parsed, wid, true, options.budget)?
} else {
let max_atoms: u64 = pat_max_atoms(options.budget);
if parsed.sets.len() as u64 >= max_atoms {
return Err(Refused { from: 0, to: parsed.text_len, why: rt::text(&[&"a pattern may name at most ", &max_atoms, &" distinct atoms"]) });
}
word_matcher(parsed.clone(), ws, options.budget)?
}
} else {
matcher_from_parsed(parsed, WB_NONE, false, options.budget)?
};
Ok(apply_longest(m, options.longest))
}
}

pub(crate) fn apply_longest(mut m: Matcher, longest: bool) -> Matcher {
if longest {
m.longest = true;
m.prog.longest = true;
}
m
}

#[inline]
pub(crate) fn matcher_kind(m: &Matcher) -> MatchKind {
if m.longest {
MatchKind::LeftmostLongest
} else {
MatchKind::LeftmostFirst
}
}

pub(crate) fn find_word_set(sets: &Vec<Set>, ws: &Set) -> u64 {
for i in 0..sets.len() as u64 {
if pat_set_eq(&sets[i as usize], ws) {
return i;
}
}
sets.len() as u64
}

pub(crate) fn word_matcher(mut parsed: Parsed, ws: Set, budget: BudgetMode) -> Result<Matcher, Refused> {
if ws.ranges.is_empty() {
return Err(Refused { from: 0, to: parsed.text_len, why: Str::lit("the pinned Unicode rows name no scalar for this class") });
}
let wid: u64 = find_word_set(&parsed.sets, &ws);
if wid == parsed.sets.len() as u64 {
parsed.sets.push(ws);
}
let max_atoms: u64 = pat_max_atoms(budget);
if parsed.sets.len() as u64 > max_atoms {
return Err(Refused { from: 0, to: parsed.text_len, why: rt::text(&[&"a pattern may name at most ", &max_atoms, &" distinct atoms"]) });
}
matcher_from_parsed(&parsed, wid, true, budget)
}

/// Whether `c` is a Unicode 16.0.0 Perl word scalar (`\w` in default Unicode mode).
pub fn is_word_scalar(c: u32) -> bool {
is_word(c)
}

/// Whether `parts` contains any `WordBoundKind.NotBoundary` (`\B`) node.
pub(crate) fn pat_has_not_boundary(parts: &Vec<Part>) -> bool {
for i in 0..parts.len() as u64 {
if matches!(parts[i as usize], Part::WordBound { kind: WordBoundKind::NotBoundary, .. }) {
return true;
}
}
false
}

/// Whether `parts` contains a word boundary other than `\b{start-half}` that reads the prior scalar.
pub(crate) fn pat_has_prev_wb(parts: &Vec<Part>) -> bool {
for i in 0..parts.len() as u64 {
if matches!(parts[i as usize], Part::WordBound { kind: WordBoundKind::Boundary | WordBoundKind::Start | WordBoundKind::End | WordBoundKind::NotBoundary, .. }) {
return true;
}
}
false
}

pub(crate) fn matcher_from_parsed(parsed: &Parsed, extra_wb: u64, wrap_word: bool, budget: BudgetMode) -> Result<Matcher, Refused> {
let tlen: u64 = parsed.text_len;
let mut wb: u64 = pat_wb_set(&parsed.parts);
let mut mixed_wb: bool = false;
if wb == WB_MIXED || (wrap_word && wb != WB_NONE && wb != extra_wb) {
if matches!(budget, BudgetMode::Runtime) {
mixed_wb = true;
} else {
return Err(Refused { from: 0, to: tlen, why: Str::lit("mixing Unicode and ASCII word boundaries in one pattern is refused") });
}
}
if wrap_word {
wb = extra_wb;
}
let word_uni: bool = if wb == WB_NONE || wb == WB_MIXED {
false
} else {
wb_unicode(&parsed.sets[wb as usize])
};
// A byte-mode (`--no-unicode`) boundary is ASCII-only, so a stray ill-formed byte before the
// match is simply a non-word byte and never disqualifies the start.
let ill_prev_word: bool = word_uni && (wrap_word || pat_start_half_unicode(&parsed.parts, &parsed.sets));
// A `65+`-arm literal alternation is one automaton, not 65 Teddy buckets: it finds the same
// leftmost-first span `find` reports but in one pass over the bytes.
let aho_policy: AcBoundPolicy = if wrap_word {
AcBoundPolicy::Forbid
} else {
AcBoundPolicy::Allow
};
// Lossy mode maps stray bytes to U+DC80..U+DCFF, diverging from AC's Unicode edge checks.
let skip_aho = parsed.raw_bytes || mixed_wb || (parsed.raw_ill && word_uni);
let aho_ext: Option<AhoExtract> = if skip_aho {
None
} else {
extract_aho(parsed, aho_policy)
};
let (wide, wide_wb) = match aho_ext {
Some(ext) => (Some(ext.ac), ext.wb_set),
None => (None, WB_NONE),
};
let wide_any = matches!(wide, Some(_));
// The PikeVM stays the fallback for `captures` and whole-string `matches`, and a wide
// alternation alone can outgrow the compile-time op budget, so it gets the runtime one.
let pike_cap: u64 = if wide_any || matches!(budget, BudgetMode::Runtime) {
PIKE_RUNTIME_MAX_OPS
} else {
PIKE_MAX_OPS
};
let plan: PrefilterPlan = extract_prefilter_plan(parsed);
let prefilter: Prefilter = plan.pf;
if parsed.raw_bytes {
return byte_matcher(parsed, extra_wb, wide_wb, prefilter, plan.inner, pike_cap, wide);
}
let has_uni_nwb: bool = word_uni && pat_has_not_boundary(&parsed.parts);
// Keep lazy Unicode \B and lazy unwrapped Unicode \b{start-half} mixed with
// \b/\B/\b{start}/\b{end} off the 2-lane DFA. Non-lazy patterns keep the flat DFA (and
// longest = true with prog.longest unchanged for consistent leftmost-longest spans) and bail
// to PikeVM only at ill-formed or mid-scalar left edges (plus matches_empty_at).
let sh_conflict: bool = !wrap_word && ill_prev_word && pat_has_prev_wb(&parsed.parts);
let over_nfa: bool = matches!(budget, BudgetMode::Runtime) && pat_node_cost(&parsed.parts, parsed.root) > MAX_NODES;
let pike_only: bool = wide_any || parsed.mixed_anchor || parsed.has_multiline || mixed_wb || over_nfa || (parsed.has_lazy && (has_uni_nwb || sh_conflict));
let words: u64 = pat_sig_words(parsed.sets.len() as u64);
let mut sig: Vec<u64> = vec![0; words as usize];
let split: Vec<Piece> = pat_partition_mode(&parsed.sets, &mut sig, words, parsed.raw_ill);
let pieces: Vec<Piece> = pat_compact(&(if parsed.raw_ill {
split
} else {
pat_coalesce_surrogates(split)
}), &mut sig, words);
let count: u64 = sig.len() as u64 / words;
if count + 1 > PAT_CLASSES {
// No scalar class ID can represent this alphabet in one mask. The byte VM
// already lowers arbitrary Unicode sets to UTF-8 sequences.
let edge_wb = if wrap_word {
extra_wb
} else {
wide_wb
};
let wide_raw_ok = wide_any && (edge_wb == WB_NONE || parsed.builtin || pat_set_eq(&parsed.sets[edge_wb as usize], &pat_ascii_word()));
if wide_raw_ok || (matches!(budget, BudgetMode::Runtime) && parsed.builtin) {
return byte_matcher(parsed, extra_wb, wide_wb, prefilter, plan.inner, pike_cap, wide);
}
return Err(Refused { from: 0, to: tlen, why: Str::lit("the pattern names more classes than one mask holds") });
}
let masks: Vec<u64> = pat_masks(&sig, words, parsed.sets.len() as u64);
let word_mask: u64 = if wb == WB_NONE || wb == WB_MIXED {
0
} else {
masks[wb as usize]
};
let counted: Option<PikeProg> = if wrap_word {
None
} else {
counted_program(parsed, &masks)
};
let lazy_dfa: bool = parsed.has_lazy && !pike_only;
let alphabet: Alphabet = pat_alphabet_mode(&pieces, parsed.raw_ill);
if pike_only || matches!(counted, Some(_)) {
let prog = match counted {
Some(run) => run,
None => pike_compile_prog_with_cap(parsed, &masks, count, word_mask, wrap_word, word_uni, plan.inner, &alphabet.ascii[..128], pike_cap)?,
};
return Ok(pike_only_matcher(count, alphabet, parsed.anchored, prefilter, wide, word_mask, prog, wrap_word, ill_prev_word, word_uni));
}
let mut prog: PikeProg = pike_compile_prog_with_cap(parsed, &masks, count, word_mask, wrap_word, word_uni, plan.inner, &alphabet.ascii[..128], pike_cap)?;
let all: u64 = if count + 1 >= 64 {
u64::MAX
} else {
(1u64 << (count + 1)) - 1
};
let mut n: Nfa = nfa();
let end: u64 = accept(&mut n);
let strict_not: bool = pat_strict_not(parsed);
let lanes: LanePair = if word_mask == 0 {
let s: u64 = pat_lower(&mut n, &parsed.parts, parsed.root, &masks, 1u64 << count, all, strict_not, end);
LanePair { nw: s, w: s }
} else if wrap_word {
// An ASCII word set takes `ahead_inv`: a raw byte above 127 is a non-word byte, while the
// Unicode set keeps plain `Ahead` and lets `ill_prev_word` refuse the ill-formed start.
let end_nw: u64 = if word_uni {
ahead(&mut n, all ^ word_mask, end)
} else {
ahead_inv(&mut n, all ^ word_mask, end)
};
let inner: LanePair = pat_lower_wb(&mut n, &parsed.parts, parsed.root, &masks, word_mask, word_uni, 1u64 << count, all, strict_not, LanePair { nw: end_nw, w: end_nw });
LanePair { nw: inner.nw, w: ahead(&mut n, 0, end) }
} else {
pat_lower_wb(&mut n, &parsed.parts, parsed.root, &masks, word_mask, word_uni, 1u64 << count, all, strict_not, LanePair { nw: end, w: end })
};
let why: Str = node_over(&n);
if !why.is_empty() {
if lazy_dfa || matches!(budget, BudgetMode::Runtime) {
return Ok(pike_only_matcher(count, alphabet, parsed.anchored, prefilter, None, word_mask, prog, wrap_word, ill_prev_word, word_uni));
}
return Err(Refused { from: 0, to: tlen, why: why.clone() });
}
let mut full: bool = false;
let mut settled: bool = false;
let mut blow: bool = false;
let m: Matcher = match_dfa(&n, lanes.nw, lanes.w, count + 1, MATCH_STATES, &mut full, &mut settled, &mut blow);
if !settled {
if lazy_dfa {
return Ok(pike_only_matcher(count, alphabet, parsed.anchored, prefilter, None, word_mask, prog, wrap_word, ill_prev_word, word_uni));
}
return Err(Refused { from: 0, to: tlen, why: Str::lit("the pattern's assertions do not settle") });
}
if (blow || full) && !lazy_dfa && prog.teddy_full && matches!(prog.teddy, Some(_)) {
return Ok(Matcher { stride: count, next: Vec::new(), accepts: Vec::new(), inv: Vec::new(), alphabet, anchored: false, fwd: match_no_dfa(), un: match_no_dfa(), fast: false, skip: SkipKind::None, lead: LeadSkip::None, inner: InnerSkip::None, prefilter, wide: None, word_mask, word_start: 1, prog, use_pike: false, wrap_word, ill_prev_word, word_uni, has_uni_nwb: false, single_lead: SingleLead::None, longest: false, eof_anchor: EofAnchor::Absent });
}
if (blow || full) && (lazy_dfa || matches!(budget, BudgetMode::Runtime)) {
return Ok(pike_only_matcher(count, alphabet, parsed.anchored, prefilter, None, word_mask, prog, wrap_word, ill_prev_word, word_uni));
}
if blow {
let mut why: Str = Str::lit("the pattern asks for more compile work than the ConstBounded budget allows");
why.push_str("; pass CompileOptions { budget: .Runtime } for PikeVM fallback");
return Err(Refused { from: 0, to: tlen, why });
}
if full {
let mut why: Str = Str::lit("the pattern needs more than ");
regex_decimal(&mut why, MATCH_STATES);
why.push_str(" DFA states");
return Err(Refused { from: 0, to: tlen, why });
}
let word_start: u64 = if lanes.w != lanes.nw {
2
} else {
1
};
// A flat scan answers every byte at or above 128 from the one wide cell, so `fast` is true
// only for a single wide class; Unicode page-map patterns still build flat `fwd`/`un` tables.
let classes: u64 = count + 1;
let mut has_flat: bool = true;
let fwd_states: u64 = m.accepts.len() as u64;
let mut fwd: Dfa = match_flat(&m, classes, &mut has_flat);
let mut un_states: u64 = 0;
let mut un: Dfa = if has_flat && !parsed.anchored {
match_unanchored(&mut n, lanes.nw, lanes.w, word_mask, all, classes, &mut has_flat, &mut un_states)
} else {
match_no_dfa()
};
if lazy_dfa && !has_flat {
return Ok(pike_only_matcher(count, alphabet, parsed.anchored, prefilter, None, word_mask, prog, wrap_word, ill_prev_word, word_uni));
}
let teddy_full: bool = prog.teddy_full;
let fast: bool = has_flat && alphabet.pages.is_empty() && alphabet.cells.len() == 1;
let can_skip: bool = has_flat && !parsed.anchored && un.accepts.len() > 1 && un.accepts[1] == 0 && (word_mask == 0 || un.accepts.len() <= 2 || un.accepts[2] == 0);
let skip: SkipKind = if can_skip {
match_skip(&un, &alphabet, &pieces, word_mask != 0)
} else {
SkipKind::None
};
let lead = if can_skip {
prog.lead
} else {
LeadSkip::None
};
let inner = if can_skip {
prog.inner
} else {
InnerSkip::None
};
let lead_full: bool = match prog.lead {
LeadSkip::Exact { full, .. } => full,
LeadSkip::Fold { full, .. } => full,
_ => false,
};
let eof_anchor: EofAnchor = if has_flat && !parsed.anchored && !prog.byte_empty_wb {
match_eof_anchor(&un, un_states, count, prog.min_bytes, word_mask, parsed)
} else {
EofAnchor::Absent
};
if !teddy_full && !lead_full {
if !fwd.trans.is_empty() && fwd_states >= 2 && fwd_states <= DIRECT_MAX_STATES {
fwd.direct = match_build_direct(&fwd, fwd_states, count, &alphabet, 0xc000);
}
let un_hot: bool = has_flat && !parsed.anchored && matches!(prog.teddy, None) && (!matches!(inner, InnerSkip::None) || (matches!(lead, LeadSkip::None) && (matches!(skip, SkipKind::None) || matches!(skip, SkipKind::Range { .. }))));
if un_hot && un_states >= 2 && un_states <= DIRECT_MAX_STATES {
let un_tags: u32 = if matches!(eof_anchor, EofAnchor::Absent) {
0xc000
} else {
DPURE_MATCH_BIT
};
un.direct = match_build_direct(&un, un_states, count, &alphabet, un_tags);
}
}
let non_ascii_pike: bool = has_uni_nwb || sh_conflict;
let single_lead: SingleLead = if !lazy_dfa && !parsed.anchored && !teddy_full && matches!(prog.teddy, None) && matches!(prog.run, None) && matches!(lead, LeadSkip::None) && prog.min_bytes >= 1 && fwd.direct.len() >= 512 {
match_single_lead(&alphabet, &fwd, &m.accepts, &m.inv, &m.next, m.stride, word_start, non_ascii_pike)
} else {
SingleLead::None
};
if lazy_dfa && matches!(prog.run, None) {
pike_init_accel(&mut prog, &alphabet);
}
Ok(Matcher { stride: m.stride, next: m.next, accepts: m.accepts, inv: m.inv, alphabet, anchored: parsed.anchored, fwd, un, fast, skip, lead, inner, prefilter, wide: None, word_mask, word_start, prog, use_pike: lazy_dfa, wrap_word, ill_prev_word, word_uni, has_uni_nwb: non_ascii_pike, single_lead, longest: non_ascii_pike, eof_anchor })
}

/// Raw bytes and large alphabets use byte instructions. Only a wide Aho-Corasick
/// alternation with word wrapping still needs a scalar table, for its edge checks.
pub(crate) fn byte_matcher(parsed: &Parsed, extra_wb: u64, wide_wb: u64, prefilter: Prefilter, inner: InnerSkip, cap: u64, wide: Option<AhoCorasick>) -> Result<Matcher, Refused> {
let mut atoms: Vec<Set> = Vec::new();
let wrap_word = extra_wb != WB_NONE;
let edge_wb = if wrap_word {
extra_wb
} else {
wide_wb
};
let word_edges = edge_wb != WB_NONE && matches!(wide, Some(_));
// hand: clone until a partition can read a borrowed set
if word_edges {
atoms.push(Set { ranges: rt::clone_vec(&parsed.sets[edge_wb as usize].ranges) });
}
let words: u64 = pat_sig_words(atoms.len() as u64);
let mut sig: Vec<u64> = vec![0; words as usize];
let pieces: Vec<Piece> = pat_compact(&pat_partition(&atoms, &mut sig, words), &mut sig, words);
let count: u64 = sig.len() as u64 / words;
let masks: Vec<u64> = pat_masks(&sig, words, atoms.len() as u64);
let word_mask: u64 = if word_edges {
masks[0]
} else {
0
};
let word_uni = edge_wb != WB_NONE && wb_unicode(&parsed.sets[edge_wb as usize]);
let wrap_uni = wrap_word && word_uni;
let prog = pike_compile_raw_prog(parsed, wrap_word, wrap_uni, inner, cap)?;
let direct = matches!(prog.run, Some(_));
Ok(Matcher { stride: count, next: Vec::new(), accepts: Vec::new(), inv: Vec::new(), alphabet: pat_alphabet_mode(&pieces, parsed.raw_ill), anchored: parsed.anchored, fwd: match_no_dfa(), un: match_no_dfa(), fast: direct, skip: SkipKind::None, lead: LeadSkip::None, inner: InnerSkip::None, prefilter, wide, word_mask, word_start: 1, prog, use_pike: !direct, wrap_word, ill_prev_word: wrap_uni, word_uni, has_uni_nwb: false, single_lead: SingleLead::None, longest: false, eof_anchor: EofAnchor::Absent })
}

/// The pattern's own table flattened for a scan; `fast` stays false when it would be too big.
pub(crate) fn match_flat(m: &Matcher, classes: u64, fast: &mut bool) -> Dfa {
let eof: u64 = classes - 1;
let all: u64 = if eof + 1 >= 64 {
u64::MAX
} else {
(1u64 << (eof + 1)) - 1
};
let states: u64 = m.accepts.len() as u64;
let mut shift: u8 = 0;
let mut row: u64 = 1;
while row < eof {
row = row * 2;
shift = shift + 1;
}
if states == 0 || states > MATCH_STATES || states * row > FLAT_ENTRIES {
*fast = false;
return match_no_dfa();
}
let mut cap: u64 = 1;
while cap < states * row {
cap = cap * 2;
}
let mut trans: Vec<u32> = vec![0; cap as usize];
for s in 0..states {
for k in 0..eof {
let to: u64 = m.next[(s * m.stride + k) as usize] as u64;
if to != 0 {
let acc: u64 = m.accepts[to as usize];
let mut e: u32 = (to << shift as u64) as u32;
if acc != 0 {
e = e | MATCH_BIT;
if (acc & all) == all && inv_allows(&m.inv, to) {
e = e | PURE_MATCH_BIT;
}
}
trans[(s * row + k) as usize] = e;
}
}
}
let mut acap: u64 = 2;
while acap < states {
acap = acap * 2;
}
let mut accepts: Vec<u64> = vec![0; acap as usize];
for s in 0..states {
accepts[s as usize] = m.accepts[s as usize];
}
*fast = true;
Dfa { trans, accepts, inv: rt::clone_vec(&m.inv), shift, direct: Vec::new() }
}

/// Expand a compact flat `Dfa` (`states <= DIRECT_MAX_STATES`) into a power-of-two 256-entry
/// `u16` table indexed by `(state << 8) + byte`, removing the `alphabet.ascii` load and
/// `b < 128` branch on the hot ASCII scan path. Non-ASCII entries (`128..256`) hold `DWIDE_ENTRY`.
/// `tag_mask` selects which high accept bits (`0xc000` or `DPURE_MATCH_BIT`) are copied onto ASCII
/// entries; EOF-only `un.direct` omits `0x8000` and relies on loop-exit EOF checks at `d.len`.
pub(crate) fn match_build_direct(dfa: &Dfa, states: u64, eof: u64, alphabet: &Alphabet, tag_mask: u32) -> Vec<u16> {
let trans = &dfa.trans[..dfa.trans.len()];
if states < 2 || states > DIRECT_MAX_STATES || eof == 0 || eof > 64 || trans.is_empty() {
return Vec::new();
}
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
if (trans.len() as u64 & tmask) != 0 {
return Vec::new();
}
let shift: u32 = dfa.shift as u32 & 31;
let row: u64 = 1u64.wrapping_shl(shift as u64 as u32);
let mut cap: u64 = 512;
while cap < states.wrapping_mul(256) {
cap = cap.wrapping_mul(2);
}
let mut direct: Vec<u16> = vec![DWIDE_ENTRY; cap as usize];
let mut rmap: [u16; 64] = [0u16; 64];
let mut s: u64 = 1;
while s < states {
let srow: u64 = s.wrapping_mul(row);
let mut k: u64 = 0;
while k < eof {
let e: u32 = trans[(srow.wrapping_add(k) & tmask) as usize];
rmap[k as usize] = if e == 0 {
DDEAD_ENTRY
} else {
let to: u32 = (e & STATE_MASK).wrapping_shr(shift);
((to << 8u32) | ((e >> 16u32) & tag_mask)) as u16
};
k = k.wrapping_add(1);
}
let base: u64 = s.wrapping_mul(256);
let mut b: u64 = 0;
while b < 128 {
direct[base.wrapping_add(b) as usize] = rmap[(alphabet.ascii[b as usize] as u64 & 63) as usize];
b = b.wrapping_add(1);
}
s = s.wrapping_add(1);
}
direct
}

/// The table that may begin a match at any symbol: one node stays ready for it while another
/// tries it here, so no scan needs to restart from every position. Empty when it does not fit.
///
/// Invariant (relied on by `str_un_window`): `match_dfa` interns raw, unclosed NFA target sets
/// (no epsilon-closure interning and no DFA minimization), and `root0`/`root1` are allocated
/// strictly after every pattern node. Thus state `1` (`[root0]`) and state `2` (`[root1]` when
/// `word_mask != 0`) are entered *iff* no pattern `Node.Take` fired on the consumed scalar, so
/// optional and Kleene-star prefixes (`P*Q`, `P?Q`) are never absorbed into the idle state.
pub(crate) fn match_unanchored(n: &mut Nfa, start0: u64, start1: u64, word_mask: u64, all: u64, classes: u64, fast: &mut bool, out_states: &mut u64) -> Dfa {
*out_states = 0;
if !*fast {
return match_no_dfa();
}
let need: u64 = if word_mask == 0 {
2
} else {
5
};
if n.nodes.len() as u64 + need > MAX_NODES {
*fast = false;
return match_no_dfa();
}
let mut root0: u64 = 0;
let mut root1: u64 = 0;
if word_mask == 0 {
let loop_id: u64 = add(n, Node::Take { mask: all, to: 0 });
root0 = add(n, Node::Fork { first: start0, second: loop_id });
root1 = root0;
if !n.over {
n.nodes[loop_id as usize] = Node::Take { mask: all, to: root0 };
}
} else {
let loop_w: u64 = add(n, Node::Take { mask: word_mask, to: 0 });
let loop_nw: u64 = add(n, Node::Take { mask: all ^ word_mask, to: 0 });
let loop_both: u64 = add(n, Node::Fork { first: loop_w, second: loop_nw });
root0 = add(n, Node::Fork { first: start0, second: loop_both });
root1 = add(n, Node::Fork { first: start1, second: loop_both });
if !n.over {
n.nodes[loop_w as usize] = Node::Take { mask: word_mask, to: root1 };
n.nodes[loop_nw as usize] = Node::Take { mask: all ^ word_mask, to: root0 };
}
}
let mut full: bool = false;
let mut settled: bool = false;
let mut blown: bool = false;
let m: Matcher = match_dfa(n, root0, root1, classes, MATCH_STATES, &mut full, &mut settled, &mut blown);
if full || !settled || blown {
*fast = false;
return match_no_dfa();
}
let mut ok: bool = false;
let dfa: Dfa = match_flat(&m, classes, &mut ok);
if ok {
*out_states = m.accepts.len() as u64;
dfa
} else {
*fast = false;
match_no_dfa()
}
}

/// Build a `Matcher` backed solely by `prog` (or its counted run), initializing PikeVM
/// acceleration tables whenever `prog` is not a direct counted run.
pub(crate) fn pike_only_matcher(count: u64, alphabet: Alphabet, anchored: bool, prefilter: Prefilter, wide: Option<AhoCorasick>, word_mask: u64, mut prog: PikeProg, wrap_word: bool, ill_prev_word: bool, word_uni: bool) -> Matcher {
let direct: bool = matches!(prog.run, Some(_));
if !direct {
pike_init_accel(&mut prog, &alphabet);
}
let fast: bool = direct && alphabet.pages.is_empty() && alphabet.cells.len() == 1;
Matcher { stride: count, next: Vec::new(), accepts: Vec::new(), inv: Vec::new(), alphabet, anchored, fwd: match_no_dfa(), un: match_no_dfa(), fast, skip: SkipKind::None, lead: LeadSkip::None, inner: InnerSkip::None, prefilter, wide, word_mask, word_start: 1, prog, use_pike: !direct, wrap_word, ill_prev_word, word_uni, has_uni_nwb: false, single_lead: SingleLead::None, longest: false, eof_anchor: EofAnchor::Absent }
}

/// Whether `m` carries flat DFA tables that decide membership and a sound match-start floor,
/// including for lazy patterns whose span and capture extraction stays on the PikeVM.
#[inline]
pub(crate) fn has_match_dfa(m: &Matcher) -> bool {
!m.fwd.trans.is_empty() && (m.anchored || !m.un.trans.is_empty())
}

impl Matcher {
/// Whether `is_match`/`find` can search a whole buffer with flat transitions or a counted edge.
#[inline]
pub fn has_flat_dfa(&self) -> bool {
matches!(self.prog.run, Some(_)) || (!self.use_pike && has_match_dfa(self))
}
}

impl Matcher {
/// Whether `m` compiled a portable SIMD `Teddy` multi-literal prefilter (`2..=64` literals).
pub fn has_teddy(&self) -> bool {
matches!(self.prog.teddy, Some(_))
}
}

impl Matcher {
/// Whether `m` is a pure multi-literal alternation served directly by `Teddy`.
pub fn teddy_is_full(&self) -> bool {
self.prog.teddy_full
}
}

/// Classify an unanchored flat DFA that accepts exclusively at end of input (never before a valid
/// scalar or an ill-formed byte), recording the class bitmask of possible final scalars and, when
/// finite, the maximum UTF-8 match length in bytes. Callers already return early on `pike_only`
/// (including `has_multiline`), and `un.inv` subsumes `fwd.inv` because `un` starts from both lanes.
pub(crate) fn match_eof_anchor(un: &Dfa, un_states: u64, count: u64, min_bytes: u64, word_mask: u64, parsed: &Parsed) -> EofAnchor {
if count == 0 || count >= 64 || un_states < 2 || un.trans.is_empty() || (un.accepts.len() as u64) < un_states {
return EofAnchor::Absent;
}
let eof_bit: u64 = 1u64 << count;
let mut any_acc: bool = false;
for s in 0u64..un.accepts.len() as u64 {
let acc: u64 = un.accepts[s as usize];
if acc != 0 {
if acc != eof_bit {
return EofAnchor::Absent;
}
any_acc = true;
}
}
if !any_acc {
return EofAnchor::Absent;
}
for i in 0u64..un.inv.len() as u64 {
if un.inv[i as usize] != 0 {
return EofAnchor::Absent;
}
}
let empty_ok: bool = min_bytes == 0 || un.accepts[1] != 0 || (word_mask != 0 && un.accepts.len() > 2 && un.accepts[2] != 0);
let last_mask: u64 = if empty_ok {
u64::MAX
} else {
let shift: u64 = un.shift as u64 & 31;
let row: u64 = 1u64 << shift;
let tlen: u64 = un.trans.len() as u64;
if count > row || (tlen & (tlen - 1)) != 0 || row > tlen / un_states {
return EofAnchor::Absent;
}
let mut mask: u64 = 0;
for s in 1u64..un_states {
let base: u64 = s * row;
for k in 0u64..count {
if un.trans[(base + k) as usize] >= MATCH_BIT {
mask = mask | (1u64 << k);
}
}
}
mask
};
let b: ByteBounds = pf_bounds_mode(&parsed.parts, &parsed.sets, parsed.root, 0, parsed.raw_ill);
if b.dead {
return EofAnchor::Absent;
}
if b.max < u64::MAX {
EofAnchor::Bounded { max_bytes: b.max, last_mask }
} else {
EofAnchor::Unbounded(last_mask)
}
}

/// ASCII bytes that leave idle start state(s) (`1`, and `2` when `has_wb`) when no non-ASCII
/// scalar (`>= 128`) can leave them and idle states never accept.
pub(crate) fn match_skip(t: &Dfa, alphabet: &Alphabet, pieces: &Vec<Piece>, has_wb: bool) -> SkipKind {
if t.accepts[1] != 0 {
return SkipKind::None;
}
let two: bool = has_wb && t.accepts.len() > 2;
if two && t.accepts[2] != 0 {
return SkipKind::None;
}
let r1: u32 = 1u32 << t.shift as u32;
let r2: u32 = if two {
2u32 << t.shift as u32
} else {
r1
};
for i in 0..pieces.len() as u64 {
let pc: Piece = pieces[i as usize];
if pc.hi > 128 {
let e1: u32 = t.trans[(r1 as u64 + pc.class) as usize];
if e1 != r1 && (!two || e1 != r2) {
return SkipKind::None;
}
if two {
let e2: u32 = t.trans[(r2 as u64 + pc.class) as usize];
if e2 != r1 && e2 != r2 {
return SkipKind::None;
}
}
}
}
let mut lo_mask: u64 = 0;
let mut hi_mask: u64 = 0;
for b in 0u64..128 {
let cls: u64 = alphabet.ascii[b as usize] as u64;
let e1: u32 = t.trans[(r1 as u64 + cls) as usize];
let mut leaves: bool = e1 != r1 && (!two || e1 != r2);
if !leaves && two {
let e2: u32 = t.trans[(r2 as u64 + cls) as usize];
leaves = e2 != r1 && e2 != r2;
}
if leaves {
if b < 64 {
lo_mask = lo_mask | (1u64 << b);
} else {
hi_mask = hi_mask | (1u64 << (b - 64));
}
}
}
skip_from_ascii_mask(lo_mask, hi_mask)
}

/// The subset construction over `classes` classes, the last of them end of input. A state is the
/// sorted set of NFA nodes waiting for the next scalar. Stops, setting `full`, once past
/// `max_states` states; `settled` reports whether the assertion closure converged.
///
/// One state's epsilon graph is read once, not once per class: `match_closure` collects the
/// `Take` nodes once and `match_gates` answers which classes reach each of them, so
/// `^(alpha.*|.*beta.*|...)` walks its shared `Fork` DAG once per state.
pub(crate) fn match_dfa(n: &Nfa, root: u64, root1: u64, classes: u64, max_states: u64, full: &mut bool, settled: &mut bool, blow: &mut bool) -> Matcher {
assert!(max_states <= MATCH_STATES);
let eof: u64 = classes - 1;
let allk: u64 = if classes >= 64 {
u64::MAX
} else {
(1u64 << classes) - 1
};
let mut states: Vec<Vec<u64>> = Vec::new();
buf_reserve(&mut states, 16);
states.push(Vec::new());
states.push(vec![root]);
if root1 != root {
states.push(vec![root1]);
}
let nlen: u64 = n.nodes.len() as u64;
let mut seen: Vec<u32> = vec![0; nlen as usize];
let mut queued: Vec<u32> = vec![0; nlen as usize];
let mut next: Vec<u16> = Vec::new();
buf_reserve(&mut next, eof * 16);
// Start at 64 slots so small patterns stay compact; `intern_cloned` doubles `index`
// before each insertion once `states.len() * 2 >= index.len()`.
let mut index: Vec<u64> = vec![0; 64];
index_seed(&states, &mut index);
let mut spent: u64 = 0;
let mut stack: Vec<u64> = Vec::new();
let mut work: Vec<u64> = Vec::new();
let mut take_pc: Vec<u64> = Vec::new();
let mut take_mask: Vec<u64> = Vec::new();
let mut take_to: Vec<u64> = Vec::new();
let mut out: Vec<u64> = Vec::new();
let mut gate: Vec<u64> = Vec::new();
let mut queue: Vec<u64> = Vec::new();
for _k in 0..eof {
next.push(0);
}
let mut gen_: u32 = 0;
let mut sgen: u32 = 0;
let mut s: u64 = 1;
*blow = false;
while s < states.len() as u64 && (states.len() as u64) <= max_states && !*blow {
let mut has_ahead: bool = false;
let mut any_mask: u64 = 0;
{
let start = &states[s as usize];
sgen = sgen + 1;
work.clear();
take_pc.clear();
take_mask.clear();
take_to.clear();
spent = spent + match_closure(n, start, &mut stack, &mut work, &mut take_pc, &mut take_mask, &mut take_to, &mut seen, sgen, allk, &mut any_mask, &mut has_ahead);
if has_ahead {
if gate.is_empty() {
gate = vec![0; nlen as usize];
}
queue.clear();
spent = spent + match_gates(n, start, &work, &mut gate, &mut queue, allk);
}
}
if spent > COMPILE_WORK_BUDGET {
*blow = true;
break;
}
let take_n: u64 = take_mask.len() as u64;
if has_ahead {
any_mask = 0;
for i in 0..take_n {
let eff: u64 = take_mask[i as usize] & gate[take_pc[i as usize] as usize];
take_mask[i as usize] = eff;
any_mask = any_mask | eff;
}
}
if take_n == 0 {
for _k in 0..eof {
next.push(0);
}
} else if take_n == 1 {
let mut single_id: u16 = 0;
let mut have_single: bool = false;
for k in 0..eof {
spent = spent + 1;
if spent > COMPILE_WORK_BUDGET {
*blow = true;
break;
}
if (any_mask & (1u64 << k)) == 0 {
next.push(0);
} else {
if !have_single {
out.clear();
out.push(take_to[0]);
single_id = intern_cloned(&mut states, &mut index, &out) as u16;
have_single = true;
}
next.push(single_id);
}
}
} else {
let tm = &take_mask[..take_n as usize];
let tt = &take_to[..take_n as usize];
for k in 0..eof {
spent = spent + take_n;
if spent > COMPILE_WORK_BUDGET {
*blow = true;
break;
}
let bit: u64 = 1u64 << k;
if (any_mask & bit) == 0 {
next.push(0);
continue;
}
out.clear();
gen_ = gen_ + 1;
for i in 0..take_n {
if (tm[i as usize] & bit) != 0 {
let to: u64 = tt[i as usize];
if queued[to as usize] != gen_ {
queued[to as usize] = gen_;
out.push(to);
}
}
}
if out.len() > 1 {
match_sort_in_place(&mut out);
}
next.push(intern_cloned(&mut states, &mut index, &out) as u16);
}
}
s = s + 1;
}
*full = s < states.len() as u64;
let mut reach_inv: Vec<u8> = Vec::new();
let reach: Vec<u64> = node_accepts(n, &mut reach_inv, settled);
let mut accepts: Vec<u64> = Vec::new();
buf_reserve(&mut accepts, states.len() as u64);
let nwords: u64 = (states.len() as u64 + 63) >> 6;
let mut inv: Vec<u64> = vec![0; nwords as usize];
for st in 0..states.len() as u64 {
let mut bits: u64 = 0;
let mut ok_inv: bool = false;
let set = &states[st as usize];
for i in 0..set.len() as u64 {
let nid: u64 = set[i as usize];
bits = bits | reach[nid as usize];
if reach_inv[nid as usize] != 0 {
ok_inv = true;
}
}
accepts.push(bits);
if ok_inv {
let w: u64 = st >> 6;
inv[w as usize] = inv[w as usize] | (1u64 << (st & 63));
}
}
Matcher { stride: eof, next, accepts, inv, alphabet: Alphabet { ascii: [0u8; 128], pages: Vec::new(), cells: Vec::new(), raw_ill: false }, anchored: false, fwd: match_no_dfa(), un: match_no_dfa(), fast: false, skip: SkipKind::None, lead: LeadSkip::None, inner: InnerSkip::None, prefilter: Prefilter::None, wide: None, word_mask: 0, word_start: 1, prog: empty_pike_prog(), use_pike: false, wrap_word: false, ill_prev_word: false, word_uni: false, has_uni_nwb: false, single_lead: SingleLead::None, longest: false, eof_anchor: EofAnchor::Absent }
}

/// How many sweeps the assertion closure gets: a path of `Ahead`/`Fork` edges settles in one pass
/// per nesting of a repeat, and repeats only nest through groups, which `PAT_DEPTH` bounds.
pub(crate) const PAT_SETTLE: u64 = 4 * PAT_DEPTH;

/// For each NFA node, the classes under which a match ends here without consuming another symbol:
/// `Match` allows any, a `Fork` either side, a `Take` none, and an `Ahead` exactly the classes its
/// mask names. So `$` names end of input alone and `(?!X)` the scalars outside `X`, and a search
/// still decides at the real next symbol. A cycle can only narrow a path, so sweeping to the least
/// fixpoint gives the exact mask; `settled` says whether it converged within `PAT_SETTLE` sweeps.
pub(crate) fn node_accepts(n: &Nfa, inv_out: &mut Vec<u8>, settled: &mut bool) -> Vec<u64> {
let nodes: u64 = n.nodes.len() as u64;
let mut mask: Vec<u64> = numbers(nodes, 0);
*inv_out = vec![0; nodes as usize];
*settled = false;
for _round in 0..PAT_SETTLE {
let mut changed: bool = false;
for pc in 0..nodes {
let mut v: u64 = 0;
let mut iv: u8 = 0;
match n.nodes[pc as usize] {
Node::Match => {
v = u64::MAX;
iv = 1;
},
Node::Fork { first, second } => {
v = mask[first as usize] | mask[second as usize];
iv = inv_out[first as usize] | inv_out[second as usize];
},
Node::Ahead { mask: bits, to, inv } => {
v = bits & mask[to as usize];
iv = if inv {
inv_out[to as usize]
} else {
0
};
},
Node::Take { mask: _, to: _ } => {},
}
if v != mask[pc as usize] {
mask[pc as usize] = v;
changed = true;
}
if iv != inv_out[pc as usize] {
inv_out[pc as usize] = iv;
changed = true;
}
}
if !changed {
*settled = true;
break;
}
}
mask
}

/// The epsilon closure of `threads` over `Fork` and `Ahead` edges: every node reachable before a
/// `Take`, once each, plus every `Take` in DFS order. `seen` is generation-tagged by the caller.
/// The return is the nodes popped, so one state's shared structure is walked once instead of once
/// per class.
pub(crate) fn match_closure(n: &Nfa, threads: &Vec<u64>, stack: &mut Vec<u64>, work: &mut Vec<u64>, take_pc: &mut Vec<u64>, take_mask: &mut Vec<u64>, take_to: &mut Vec<u64>, seen: &mut Vec<u32>, gen_: u32, allk: u64, any_mask: &mut u64, has_ahead: &mut bool) -> u64 {
stack.clear();
for i in 0..threads.len() as u64 {
stack.push(threads[i as usize]);
}
let mut visits: u64 = 0;
while !stack.is_empty() {
let pc: u64 = stack.pop().expect("pop of an empty buffer");
if seen[pc as usize] != gen_ {
seen[pc as usize] = gen_;
visits = visits + 1;
work.push(pc);
match n.nodes[pc as usize] {
Node::Match => {},
Node::Fork { first, second } => {
stack.push(second);
stack.push(first);
},
Node::Ahead { mask: _, to, inv: _ } => {
*has_ahead = true;
stack.push(to);
},
Node::Take { mask, to } => {
let eff: u64 = mask & allk;
take_pc.push(pc);
take_mask.push(eff);
take_to.push(to);
*any_mask = *any_mask | eff;
},
}
}
}
visits
}

/// Which classes can reach each node of one state's closure: `gate[pc]` holds bit `k` when some
/// path from a thread to `pc` passes only `Ahead` nodes that admit `k`. A thread is reachable at
/// every class, a `Fork` passes its gate to both sides, and an `Ahead` masks it with its own. The
/// return is the relaxations charged to the compile budget.
#[cold]
pub(crate) fn match_gates(n: &Nfa, threads: &Vec<u64>, work: &Vec<u64>, gate: &mut Vec<u64>, queue: &mut Vec<u64>, all: u64) -> u64 {
let mut spent: u64 = 0;
for i in 0..work.len() as u64 {
gate[work[i as usize] as usize] = 0;
}
for i in 0..threads.len() as u64 {
let pc: u64 = threads[i as usize];
gate[pc as usize] = all;
queue.push(pc);
}
while !queue.is_empty() {
let pc: u64 = queue.pop().expect("pop of an empty buffer");
let g: u64 = gate[pc as usize];
match n.nodes[pc as usize] {
Node::Fork { first, second } => {
if (gate[first as usize] | g) != gate[first as usize] {
gate[first as usize] = gate[first as usize] | g;
queue.push(first);
spent = spent + 1;
}
if (gate[second as usize] | g) != gate[second as usize] {
gate[second as usize] = gate[second as usize] | g;
queue.push(second);
spent = spent + 1;
}
},
Node::Ahead { mask, to, inv: _ } => {
let t: u64 = g & mask;
if (gate[to as usize] | t) != gate[to as usize] {
gate[to as usize] = gate[to as usize] | t;
queue.push(to);
spent = spent + 1;
}
},
Node::Match | Node::Take { .. } => {},
}
}
spent
}

/// Sort `out` in ascending order in place, so two orders of one set intern as one state.
pub(crate) fn match_sort_in_place(out: &mut Vec<u64>) {
let n: u64 = out.len() as u64;
if n < 2 {
return;
}
if n > 16 {
let mut tmp: Vec<u64> = Vec::with_capacity(n as usize);
for i in 0..n {
tmp.push(out[i as usize]);
}
rt::vec_::sort_u64(&mut tmp);
for i in 0..n {
out[i as usize] = tmp[i as usize];
}
return;
}
for i in 1..n {
let x: u64 = out[i as usize];
let mut j: u64 = i;
while j > 0 && out[(j - 1) as usize] > x {
out[j as usize] = out[(j - 1) as usize];
j = j - 1;
}
out[j as usize] = x;
}
}

/// Pinned rows for ASCII alone: `A-Z` is `Lu`, `a-z` is `Ll`, `0-9` is `Nd`, tab to carriage
/// return and space are `White_Space`, and `A-Z` fold to `a-z`. So `\s`, `\d`, `\p{L}` and `(?i:)`
/// work over ASCII and match no other scalar; pin the UCD files for the rest.
pub fn ascii() -> Unicode {
let mut folding: Str = Str::new();
for c in 65u64..91 {
folding.push_str("00");
folding.push_str(&match_hex(c));
folding.push_str("; C; 00");
folding.push_str(&match_hex(c + 32));
folding.push_str(";\n");
}
Unicode { general: match_bytes("0030..0039 ; Nd\n0041..005A ; Lu\n0061..007A ; Ll\n"), properties: match_bytes("0009..000D ; White_Space\n0020 ; White_Space\n"), folding: match_bytes(&folding) }
}

/// The two uppercase hex digits of a byte.
pub(crate) fn match_hex(b: u64) -> Str {
let mut out: Str = Str::new();
out.push_str(&rt::text::from_scalar(rt::enc::hex_digit_upper(b >> 4) as u32));
out.push_str(&rt::text::from_scalar(rt::enc::hex_digit_upper(b) as u32));
out
}

/// The bytes of `s`.
pub(crate) fn match_bytes(s: &str) -> Vec<u8> {
let mut b: Vec<u8> = vec![0; s.len()];
rt::bytes::buf_copy(&mut b, 0, s.as_bytes(), 0, s.len() as u64);
b
}
