//! `pkg/regex/pcre.blood`.
use crate::*;

/// Raised when one start offset of a backtracking `-P` match exceeds its step, instruction or
/// trail budget (`PCRE_STEP_BUDGET`, `PCRE_INSN_BUDGET`, `PCRE_MAX_TRAIL`).
#[derive(Clone, Copy, Debug)]
pub struct MatchLimitExceeded {
}

/// Maximum backtracking choice steps permitted per start-offset attempt (matching PCRE2's 10,000,000 `match_limit`).
pub(crate) const PCRE_STEP_BUDGET: u64 = 10_000_000;

/// Maximum instructions one attempt may execute (three times the work of a legitimate 2.2 MB
/// atomic loop, which runs about 11 million). `PCRE_STEP_BUDGET` counts PCRE2's
/// backtracking steps, so a program of `Byte`, `Save`, `Jump` and `LoopCheck` instructions could
/// otherwise run unbounded while charging no step at all; this bounds that work directly.
pub(crate) const PCRE_INSN_BUDGET: u64 = 33_554_432;

/// Maximum undo records one attempt may trail (16 bytes each, so 32 MiB). A matching loop over
/// a megabyte trails one record per iteration, which a legitimate 2.2 MB atomic loop needs; a
/// pattern of repeated zero-width captures trails a few thousand records per iteration, so this
/// refuses that attempt cleanly instead of growing the trail for every byte of input.
pub(crate) const PCRE_MAX_TRAIL: u64 = 2_097_152;

/// Backtracking steps one whole search may spend across every candidate start offset: four times
/// `PCRE_STEP_BUDGET`, the ratio the instruction ceilings share. The per-attempt
/// `PCRE_STEP_BUDGET` cannot see a pattern like `(?:a+)+b` that fails inside its budget at each of
/// thousands of starts while the sum is astronomically larger, so the search also carries a
/// cumulative ceiling. A legitimate scan costs a few steps per input byte, so the ceiling grows
/// with the haystack (`pcre_clear_budget`), which keeps a multi-megabyte search of a wide
/// alternation legal.
pub(crate) const PCRE_SEARCH_STEP_BUDGET: u64 = PCRE_STEP_BUDGET * 4;

/// Steps the search-wide ceiling grants per input byte. A linear-time scan of a wide alternation
/// costs a handful of steps per byte, so `64` keeps a multi-megabyte `bgrep` search from ever
/// false-refusing; `pcre_search_per_byte` adds two more for every program instruction.
pub(crate) const PCRE_SEARCH_STEP_PER_BYTE: u64 = 64;

/// Instructions one whole search may execute: four times `PCRE_INSN_BUDGET`, the same ratio
/// `PCRE_SEARCH_STEP_BUDGET` holds to `PCRE_STEP_BUDGET`. The ceiling also grows with the
/// haystack, because a straight-line match over a whole buffer costs an instruction per byte.
pub(crate) const PCRE_SEARCH_INSN_BUDGET: u64 = PCRE_INSN_BUDGET * 4;

/// Instructions the search-wide ceiling grants per input byte (a `\X` or backreference scan
/// charges an instruction per scalar it reads, not per byte of the pattern).
pub(crate) const PCRE_SEARCH_INSN_PER_BYTE: u64 = 64;

/// Shift that turns scanned repetition units into steps (`units >> PCRE_UNIT_SHIFT`).
pub(crate) const PCRE_UNIT_SHIFT: u64 = 4;

/// Units one backtracking step pays for inside a repetition scan (`1 << PCRE_UNIT_SHIFT`).
pub(crate) const PCRE_UNIT_STEP: u64 = 1u64 << PCRE_UNIT_SHIFT;

/// Mask of the unit count inside one step, so a scan charges a step every `PCRE_UNIT_STEP` units.
pub(crate) const PCRE_UNIT_MASK: u64 = PCRE_UNIT_STEP - 1;

/// `PcreChoice.back_step` bit naming a lazy `RepSet` (the set id sits in the low bits).
pub(crate) const PCRE_BACK_LAZY: u32 = 0x8000_0000;

/// The bits of `PcreChoice.back_step` below `PCRE_BACK_LAZY` that hold a set id, or the fixed
/// byte step a greedy repetition retreats by (one raw byte for a byte-mode `RepSet`, one unit for
/// `RepBytes`).
pub(crate) const PCRE_BACK_ID: u32 = 0x7fff_ffff;

/// Maximum explicit `{m,n}` quantifier bound in PCRE2 (`65535`).
pub(crate) const PCRE_MAX_REPEAT: u64 = 65_535;

/// Maximum group / lookaround nesting depth (PCRE2's default `parens_nest_limit`: 249 opens, 250 refused).
pub(crate) const PCRE_MAX_DEPTH: u64 = 250;

/// Maximum AST-walker recursion depth (4x `PCRE_MAX_DEPTH` so 249 nested parens containing
/// alternations, sequences, and quantifiers compile without hitting an internal AST depth cap).
pub(crate) const PCRE_MAX_AST_DEPTH: u64 = 1024;

/// Maximum AST nodes permitted per compiled pattern.
pub(crate) const PCRE_MAX_NODES: u64 = 16_384;

/// Maximum bytecode instructions permitted per compiled pattern.
pub(crate) const PCRE_MAX_OPS: u64 = 32_768;

/// Maximum scalar width permitted for a lookbehind assertion (`(?<=...)` / `(?<!...)`).
pub(crate) const PCRE_MAX_LOOKBEHIND: u64 = 256;

/// Zero-width anchor kind.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PcreAnchor {
StartText,
StartSearch,
EndText,
/// `$` / `\Z`: the text ends here, optionally before one final newline.
EndTextOptNl(bool),
StartLine,
EndLine,
StartLineCrlf,
EndLineCrlf,
}

/// Fast scalar-set representation: 128-bit ASCII mask plus sorted disjoint wide ranges (`>= 128`).
#[derive(Clone, Debug)]
pub(crate) struct PcreSet {
pub(crate) ascii_lo: u64,
pub(crate) ascii_hi: u64,
pub(crate) wide: Vec<Chars>,
}

/// One top-level alternative branch of a variable-width lookbehind assertion.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PcreLookArm {
pub(crate) entry: u32,
pub(crate) min_width: u16,
pub(crate) max_width: u16,
}

/// Compiled lookaround sub-program entry inside `PcreMatcher.ops`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PcreSub {
pub(crate) kind: PcreLookKind,
pub(crate) entry: u32,
/// Width bounds of the assertion: UTF-8 scalars, or bytes when `byte_units` is set.
pub(crate) min_width: u64,
pub(crate) max_width: u64,
pub(crate) arms_off: u32,
pub(crate) arms_len: u16,
/// The sub-program's atoms include a raw `(?-u)` byte, so `min_width`/`max_width` count bytes
/// and a lookbehind steps its candidate starts back one byte at a time.
pub(crate) byte_units: bool,
}

/// One instruction of the bounded-backtracking PCRE VM.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PcreOp {
Byte(u8),
Bytes { off: u32, len: u16 },
Char(u32),
Set(u32),
RepSet { set_id: u32, min: u32, max: u32, possessive: bool },
RepSetLazy { set_id: u32, min: u32, max: u32 },
RepBytes { off: u32, len: u16, min: u32, max: u32, possessive: bool },
Anchor(PcreAnchor),
WordBound { set_id: u32, negate: bool },
Jump(u32),
Split { first: u32, second: u32 },
Save(u16),
CapOpen(u16),
CapClose(u16),
LoopEnter(u16),
/// End of a repetition body: a non-empty iteration loops again; an iteration that consumed
/// nothing leaves through `exit` (Perl/PCRE2 zero-width repeat semantics) while the body's
/// own alternatives stay available for later backtracking.
LoopCheck { slot: u16, exit: u32 },
AtomSave(u16),
AtomCut(u16),
Backref { group: u16, icase: bool, unicode: bool },
Look(u16),
LookAheadLit { off: u32, len: u16, positive: bool },
LookBehindLit { off: u32, len: u16, positive: bool },
LookAheadSet { set_id: u32, positive: bool },
LookBehindSet { set_id: u32, positive: bool },
/// `\X`: one UAX #29 extended grapheme cluster. `unicode` is false under `(?-u)`, where the
/// cluster is one raw byte except a CR LF pair.
Grapheme(bool),
MatchAtTarget,
Match,
}

/// Named capture alias mapping `name` to its 1-based group index (supporting `(?|(?<a>x)|(?<b>y))`).
#[derive(Clone, Debug)]
pub(crate) struct PcreCapAlias {
pub(crate) name: Str,
pub(crate) idx: u32,
}

/// Compiled bounded-backtracking PCRE matcher supporting lookarounds and backreferences.
#[derive(Clone, Debug)]
pub struct PcreMatcher {
pub(crate) ops: Vec<PcreOp>,
pub(crate) lit_pool: Vec<u8>,
pub(crate) sets: Vec<PcreSet>,
pub(crate) subs: Vec<PcreSub>,
pub(crate) look_arms: Vec<PcreLookArm>,
pub(crate) folds: Vec<Fold>,
pub(crate) capture_names: Vec<Str>,
pub(crate) cap_aliases: Vec<PcreCapAlias>,
pub(crate) captures: u64,
pub(crate) active_captures: u64,
pub(crate) loop_slots: u64,
pub(crate) atom_slots: u64,
pub(crate) lit_skip_pc: u32,
pub(crate) lit_skip_bytes: u64,
pub(crate) anchored: bool,
pub(crate) anchored_search: bool,
pub(crate) has_start_search: bool,
pub(crate) has_reset_start: bool,
pub(crate) is_linear: bool,
/// Candidate starts step one UTF-8 scalar; `false` once any atom names a raw `(?-u)` byte, so
/// `pcre_first_pos`/`pcre_step` test every byte offset instead.
pub(crate) unicode: bool,
pub(crate) lit_covers_masks: bool,
pub(crate) plan: PcrePlan,
}

/// Reusable VM scratch buffers for zero-allocation repeated `PcreMatcher` searches.
#[derive(Clone, Debug)]
pub struct PcreScratch {
pub(crate) caps: Vec<Option<u64>>,
pub(crate) open_caps: Vec<Option<u64>>,
pub(crate) loops: Vec<Option<u64>>,
pub(crate) trail: Vec<PcreTrail>,
pub(crate) choices: Vec<PcreChoice>,
pub(crate) atoms: Vec<u32>,
pub(crate) look_starts: Vec<u64>,
pub(crate) alt_first: u64,
pub(crate) search_start: u64,
/// Backtracking choice steps this start offset has taken, against `PCRE_STEP_BUDGET`.
pub(crate) steps: u64,
/// Instructions this start offset has executed, against `PCRE_INSN_BUDGET`.
pub(crate) insns: u64,
/// Steps every finished start offset of this search has spent, against `step_ceiling`.
pub(crate) total_steps: u64,
/// Instructions every finished start offset of this search has executed, against `insn_ceiling`.
pub(crate) total_insns: u64,
/// Cumulative step ceiling of this search: `PCRE_SEARCH_STEP_BUDGET` plus the per-byte
/// grant of `pcre_search_per_byte` for every input byte.
pub(crate) step_ceiling: u64,
/// Cumulative instruction ceiling of this search: `PCRE_SEARCH_INSN_BUDGET` plus the
/// per-byte grant of `pcre_search_per_byte` for every input byte.
pub(crate) insn_ceiling: u64,
pub(crate) budget_hit: bool,
}

impl PcreScratch {
/// Whether the most recent search using `sc` hit a work budget (`MatchLimitExceeded`): one start
/// offset's step, instruction or trail budget, or the search-wide ceiling across all of them.
pub fn budget_exceeded(&self) -> bool {
self.budget_hit
}
}

impl Parsed {
/// Whether `parsed` contains no anchors (`^`/`$`/`\A`/`\z`), word boundaries (`\b`/`\B`),
/// or single-symbol negative lookahead (`Part.Not`, `(?!X)`), so scanning across raw newlines
/// in a whole buffer yields the exact same matching lines as line-by-line matching.
pub fn allows_whole_buf(&self) -> bool {
for i in 0..self.parts.len() as u64 {
match self.parts[i as usize] {
Part::AtEnd | Part::AtStart | Part::LineStart(_) | Part::LineEnd(_) | Part::Not { .. } | Part::WordBound { .. } => return false,
_ => {},
}
}
true
}
}

impl Parsed {
/// Whether `parsed` contains no line/text anchors (`^`/`$`/`\A`/`\z`), negative lookahead
/// (`Part.Not`), or `\n` (and `\r` when `crlf` is set), so `-U` matches line-by-line search.
pub fn allows_line_mode(&self, crlf: bool) -> bool {
for i in 0..self.parts.len() as u64 {
match &self.parts[i as usize] {
Part::AtEnd | Part::AtStart | Part::LineStart(_) | Part::LineEnd(_) | Part::Not { .. } => return false,
Part::Sym(set) => {
let s = &self.sets[*set as usize];
if pat_holds(s, 10) || (crlf && pat_holds(s, 13)) {
return false;
}
},
_ => {},
}
}
true
}
}

/// Compile-time flags for `compile_pcre_with`.
#[derive(Clone, Copy, Debug)]
pub struct PcreOptions {
pub case_insensitive: bool,
pub multi_line: bool,
pub dot_all: bool,
pub crlf: bool,
pub need_captures: bool,
/// Read bare script properties (such as `\p{Greek}`) as `Script_Extensions` (PCRE2) when
/// `true`, or `Script` (Oniguruma/jq) when `false`. Explicit `sc=` and `scx=` prefixes are
/// unaffected.
pub script_extensions: bool,
}

/// Compile `pattern` with default flags (`case_insensitive = false`, `multi_line = false`, `dot_all = false`).
/// Runs the separate byte-oriented PCRE engine (e.g. `a(?!b)` accepts an ill-formed byte like
/// `b"a\xff"`, intentionally differing from strict Unicode-mode `Matcher` and `Pike`).
pub fn compile_pcre(pattern: &str) -> Result<PcreMatcher, Refused> {
compile_pcre_with(pattern, PcreOptions { case_insensitive: false, multi_line: false, dot_all: false, crlf: false, need_captures: true, script_extensions: true })
}

/// Compile `pattern` with explicit case-insensitivity, multiline `^`/`$`, dot-matches-newline, and CRLF flags.
pub fn compile_pcre_with(pattern: &str, opts: PcreOptions) -> Result<PcreMatcher, Refused> {
pat_check_bytes(pattern, BudgetMode::Runtime)?;
let mut p: Parser = pat_parser(pattern, true);
p.budget = BudgetMode::Runtime;
p.pcre_mode = true;
p.script_extensions = opts.script_extensions;
p.flags.icase = opts.case_insensitive;
p.flags.multiline = opts.multi_line;
p.flags.dotall = opts.dot_all;
let u: Unicode = empty_unicode();
p.flags.crlf = opts.crlf;
let mut ast = pcre_ast_new();
let root = pat_tree(&mut p, &u, &mut ast)?;
ast.nodes = p.parts;
p.parts = Vec::new();
pcre_validate_refs(&p, &mut ast)?;
if pcre_node_cost(&ast, root, 0) > PCRE_MAX_OPS {
return Err(Refused { from: 0, to: p.text.len() as u64, why: Str::lit("pattern exceeds the 32768 instruction budget") });
}
pcre_compile_ast(&mut p, &u, ast, root, opts.need_captures)
}

impl PcreMatcher {
/// Whether `m` contains a `\K` (`ResetStart`) match-start reset operator.
pub fn has_reset_start(&self) -> bool {
self.has_reset_start
}
}

impl PcreMatcher {
/// Whether `m` uses no line/text anchors, lookarounds, or backreferences and cannot match `\n`
/// (nor `\r` when `crlf` is set), so `-U` matches standard line-by-line search.
pub fn allows_line_mode(&self, crlf: bool) -> bool {
let lits = &self.lit_pool[..];
for i in 0..self.ops.len() as u64 {
match self.ops[i as usize] {
PcreOp::Byte(b) => if b == b'\n' || (crlf && b == b'\r') {
return false;
},
PcreOp::Bytes { off, len } | PcreOp::RepBytes { off, len, .. } => {
let o: u64 = off as u64;
let hi: u64 = o + len as u64;
for k in o..hi {
let b: u8 = lits[k as usize];
if b == b'\n' || (crlf && b == b'\r') {
return false;
}
}
},
PcreOp::Char(ch) => if ch == 10 || (crlf && ch == 13) {
return false;
},
PcreOp::Set(id) => {
let s = &self.sets[id as u64 as usize];
if pcre_set_holds_ascii(s, 10) || (crlf && pcre_set_holds_ascii(s, 13)) {
return false;
}
},
PcreOp::RepSet { set_id, .. } | PcreOp::RepSetLazy { set_id, .. } => {
let s = &self.sets[set_id as u64 as usize];
if pcre_set_holds_ascii(s, 10) || (crlf && pcre_set_holds_ascii(s, 13)) {
return false;
}
},
PcreOp::Anchor(..) | PcreOp::Look(..) | PcreOp::LookAheadLit { .. } | PcreOp::LookBehindLit { .. } | PcreOp::LookAheadSet { .. } | PcreOp::LookBehindSet { .. } | PcreOp::Backref { .. } | PcreOp::Grapheme(..) => return false,
_ => {},
}
}
true
}
}

/// Grow only the indexed slots; the trail, choice and look stacks grow by pushing.
pub(crate) fn pcre_ensure_slots(m: &PcreMatcher, sc: &mut PcreScratch) {
let groups = m.active_captures + 1;
if (sc.caps.len() as u64) < groups * 2 {
sc.caps = vec![None; (groups * 2) as usize];
}
if m.active_captures > 0 && (sc.open_caps.len() as u64) < groups {
sc.open_caps = vec![None; groups as usize];
}
if (sc.loops.len() as u64) < m.loop_slots {
sc.loops = vec![None; m.loop_slots as usize];
}
if (sc.atoms.len() as u64) < m.atom_slots {
sc.atoms = vec![0; m.atom_slots as usize];
}
}

/// Read the recorded span for capture `group`, or `.None` when either endpoint is unset.
#[inline]
pub(crate) fn pcre_cap_span(sc: &PcreScratch, group: u64) -> Option<Span> {
let Some(lo) = sc.caps[(group * 2) as usize] else {
return None;
};
let Some(hi) = sc.caps[(group * 2 + 1) as usize] else {
return None;
};
Some(Span { lo, hi })
}

pub(crate) fn pcre_scratch_new() -> PcreScratch {
PcreScratch { caps: Vec::new(), open_caps: Vec::new(), loops: Vec::new(), trail: Vec::new(), choices: Vec::new(), atoms: Vec::new(), look_starts: Vec::new(), alt_first: 0, search_start: 0, steps: 0, insns: 0, total_steps: 0, total_insns: 0, step_ceiling: PCRE_SEARCH_STEP_BUDGET, insn_ceiling: PCRE_SEARCH_INSN_BUDGET, budget_hit: false }
}

impl PcreMatcher {
/// Allocate reusable VM scratch buffers sized for `m`. A later matcher can grow them.
pub fn scratch(&self) -> PcreScratch {
let mut sc = pcre_scratch_new();
if !self.is_linear {
pcre_ensure_slots(self, &mut sc);
}
sc
}
}

/// Fold the attempt that just finished into the search-wide totals and zero its per-attempt
/// counters, so the next start offset starts with a whole fresh budget.
#[inline]
pub(crate) fn pcre_fold_attempt(sc: &mut PcreScratch) {
sc.total_steps += sc.steps;
sc.total_insns += sc.insns;
sc.steps = 0;
sc.insns = 0;
}

/// Work the search-wide ceiling grants per input byte for a program of `ops_len` instructions:
/// `base` plus two per instruction. A wide alternation pays for entering the VM at every byte of
/// the haystack (`(?:a00|a01|...|a63)z` spends about 130 instructions per start), so a fixed grant
/// refuse a legitimate multi-megabyte search, while a small DoS program keeps the plain `base`.
#[inline]
pub(crate) fn pcre_search_per_byte(base: u64, ops_len: u64) -> u64 {
pat_saturating_add(base, pat_saturating_mul(ops_len, 2))
}

/// The search-wide instruction ceiling for a haystack of `hay_len` bytes and a program of
/// `ops_len` instructions: `PCRE_SEARCH_INSN_BUDGET` plus the per-byte grant per byte. Every
/// product saturates, so a huge buffer can never wrap the ceiling down into a false refusal; the
/// scratch-free straight-line search measures its own executed work against the same number in
/// registers.
#[inline]
pub(crate) fn pcre_search_insn_ceiling(hay_len: u64, ops_len: u64) -> u64 {
pat_saturating_add(PCRE_SEARCH_INSN_BUDGET, pat_saturating_mul(hay_len, pcre_search_per_byte(PCRE_SEARCH_INSN_PER_BYTE, ops_len)))
}

/// Report that this search spent its ceiling. `budget_hit` is a `priv` field and the decisions
/// that raise `MatchLimitExceeded` are free functions here, so this is the single writer that lets
/// the scratch-free linear search leave the flag on the caller's scratch.
#[inline]
pub(crate) fn pcre_mark_budget_hit(sc: &mut PcreScratch) {
sc.budget_hit = true;
}

/// Start a fresh search over a haystack of `hay_len` bytes and a program of `ops_len`
/// instructions: clear the budget flag, both per-attempt work counters and the search-wide totals,
/// then set the cumulative ceilings from the haystack length and the program width (a scan costs a
/// few steps and instructions per input byte, and a wider program spends more of both at every
/// candidate start).
#[inline]
pub(crate) fn pcre_clear_budget(sc: &mut PcreScratch, hay_len: u64, ops_len: u64) {
sc.budget_hit = false;
sc.steps = 0;
sc.insns = 0;
sc.total_steps = 0;
sc.total_insns = 0;
sc.step_ceiling = pat_saturating_add(PCRE_SEARCH_STEP_BUDGET, pat_saturating_mul(hay_len, pcre_search_per_byte(PCRE_SEARCH_STEP_PER_BYTE, ops_len)));
sc.insn_ceiling = pcre_search_insn_ceiling(hay_len, ops_len);
}

/// Fold the attempt that just finished and report whether the search may go on. When the
/// cumulative ceiling is spent the whole search refuses with `MatchLimitExceeded`, because the
/// remaining start offsets would only repeat the same super-linear work.
#[inline]
pub(crate) fn pcre_next_attempt(sc: &mut PcreScratch) -> bool {
pcre_fold_attempt(sc);
if sc.total_steps >= sc.step_ceiling || sc.total_insns >= sc.insn_ceiling {
sc.budget_hit = true;
return false;
}
true
}

impl PcreMatcher {
/// Capture group names in 1-based open-paren order (`""` if unnamed; index `i` is group `i + 1`).
pub fn capture_names(&self) -> &[Str] {
&self.capture_names[..self.capture_names.len()]
}
}

impl PcreMatcher {
/// 1-based capture group index for `name`, or `None` if no capture group has that name.
pub fn capture_index(&self, name: &str) -> Option<u32> {
if name.is_empty() {
return None;
}
for i in 0..self.cap_aliases.len() as u64 {
if self.cap_aliases[i as usize].name == *name {
return Some(self.cap_aliases[i as usize].idx);
}
}
None
}
}

impl PcreMatcher {
/// Whether `hay` contains a match of `m`.
pub fn is_match(&self, hay: &[u8]) -> bool {
if self.is_linear {
// An infallible probe stops on the work ceiling like a miss instead of hanging.
return matches!(pcre_search_linear(self, hay, 0), LinearSearch::Hit(..));
}
matches!(self.find_at(hay, 0), Some(_))
}
}

impl PcreMatcher {
/// Leftmost-first match of `m` in `hay`.
pub fn find(&self, hay: &[u8]) -> Option<Span> {
self.find_at(hay, 0)
}
}

impl PcreMatcher {
/// Leftmost-first match of `m` in `hay` starting at or after byte `at`, reusing `sc`.
pub fn find_at_scratch(&self, hay: &[u8], at: u64, sc: &mut PcreScratch) -> Option<Span> {
// Fast returns and the linear VM also replace the previous search result.
pcre_clear_budget(sc, hay.len() as u64, self.ops.len() as u64);
if at > hay.len() as u64 {
return None;
}
if self.anchored && at > 0 {
return None;
}
if self.is_linear {
let out: LinearSearch = pcre_search_linear(self, hay, at);
// Keep `try_*` honest: the ceiling stopped a linear search, so `sc` reports it.
if matches!(out, LinearSearch::OverBudget) {
pcre_mark_budget_hit(sc);
return None;
}
if let LinearSearch::Hit(span) = out {
return Some(span);
}
return None;
}
if pcre_search_into_scratch(self, hay, at, sc) {
pcre_cap_span(sc, 0)
} else {
None
}
}
}

impl PcreMatcher {
/// Leftmost-first match at or after byte `at`. An empty match can land at the
/// requested byte even inside a scalar. \G always tests the original `at`.
pub fn find_at(&self, hay: &[u8], at: u64) -> Option<Span> {
if at > hay.len() as u64 {
return None;
}
if self.anchored && at > 0 {
return None;
}
if (hay.len() as u64) < self.plan.min_line_bytes {
return None;
}
if self.is_linear {
if let LinearSearch::Hit(span) = pcre_search_linear(self, hay, at) {
return Some(span);
}
return None;
}
let mut sc: PcreScratch = self.scratch();
if pcre_search_into_scratch(self, hay, at, &mut sc) {
pcre_cap_span(&sc, 0)
} else {
None
}
}
}

impl PcreMatcher {
/// Whether `hay` contains at least one valid multiline match of `m` (ignoring a zero-width match
/// at `hay.len` when `drop_eof_after_nl` is set).
pub fn has_multiline_match(&self, hay: &[u8], drop_eof_after_nl: bool) -> bool {
if (hay.len() as u64) < self.plan.min_line_bytes {
return false;
}
if self.is_linear {
if let LinearSearch::Hit(span) = pcre_search_linear(self, hay, 0) {
let end_hi: u64 = if span.hi < span.lo {
span.lo
} else {
span.hi
};
return !(span.lo == end_hi && span.lo == hay.len() as u64 && drop_eof_after_nl);
}
return false;
}
let mut sc: PcreScratch = self.scratch();
if !pcre_search_into_scratch(self, hay, 0, &mut sc) {
return false;
}
let Some(span) = pcre_cap_span(&sc, 0) else {
return false;
};
let hi: u64 = if span.hi < span.lo {
span.lo
} else {
span.hi
};
!(span.lo == hi && span.lo == hay.len() as u64 && drop_eof_after_nl)
}
}

impl PcreMatcher {
/// Count non-overlapping matches. An empty match touching the last nonempty match
/// is suppressed; empty matches step by one byte to match `rg -P --count-matches`.
pub fn count_all(&self, hay: &[u8], drop_eof_after_nl: bool) -> u64 {
if (hay.len() as u64) < self.plan.min_line_bytes {
return 0;
}
let mut sc = self.scratch();
pcre_count(self, hay, drop_eof_after_nl, &mut sc)
}
}

pub(crate) fn pcre_find_continue(m: &PcreMatcher, hay: &[u8], at: u64, sc: &mut PcreScratch, ist: &mut PcreInnerState) -> Option<Span> {
if at > hay.len() as u64 {
return None;
}
if m.anchored && at > 0 {
return None;
}
if m.is_linear {
let out: LinearSearch = pcre_search_linear_state(m, hay, at, ist);
if matches!(out, LinearSearch::OverBudget) {
pcre_mark_budget_hit(sc);
return None;
}
if let LinearSearch::Hit(span) = out {
return Some(span);
}
return None;
}
if !pcre_next_attempt(sc) {
return None;
}
if pcre_search_with_budget_state(m, hay, at, sc, ist) {
pcre_cap_span(sc, 0)
} else {
None
}
}

pub(crate) fn pcre_count(m: &PcreMatcher, hay: &[u8], drop_eof_after_nl: bool, sc: &mut PcreScratch) -> u64 {
pcre_clear_budget(sc, hay.len() as u64, m.ops.len() as u64);
let mut ist: PcreInnerState = pcre_inner_state_new();
let mut count: u64 = 0;
let mut pos: u64 = 0;
let mut last_end: Option<u64> = None;
while let Some(sp) = pcre_find_continue(m, hay, pos, sc, &mut ist) {
if sp.lo < sp.hi {
count += 1;
last_end = Some(sp.hi);
pos = sp.hi;
} else {
if sp.lo == hay.len() as u64 && drop_eof_after_nl {
break;
}
if last_end != Some(sp.lo) {
count += 1;
}
if sp.lo == hay.len() as u64 {
break;
}
pos = sp.lo + 1;
}
}
count
}

/// Build the capture vector for a linear match where only group `0` is recorded.
pub(crate) fn pcre_linear_caps(groups: u64, span: Span) -> Vec<Option<Span>> {
let mut out: Vec<Option<Span>> = Vec::with_capacity(groups as usize);
out.push(Some(span));
for _g in 1..groups {
out.push(None);
}
out
}

impl PcreMatcher {
/// Leftmost-first match of `m` in `hay` at or after byte `at`, reusing `sc` and returning
/// capture group spans (`0` = full match, `1..=captures` = explicit groups).
pub fn captures_at_scratch(&self, hay: &[u8], at: u64, sc: &mut PcreScratch) -> Option<Vec<Option<Span>>> {
pcre_clear_budget(sc, hay.len() as u64, self.ops.len() as u64);
if at > hay.len() as u64 {
return None;
}
if self.anchored && at > 0 {
return None;
}
if (hay.len() as u64) < self.plan.min_line_bytes {
return None;
}
let groups: u64 = self.captures + 1;
if self.is_linear {
let out: LinearSearch = pcre_search_linear(self, hay, at);
if matches!(out, LinearSearch::OverBudget) {
pcre_mark_budget_hit(sc);
return None;
}
if let LinearSearch::Hit(span) = out {
return Some(pcre_linear_caps(groups, span));
}
return None;
}
if !pcre_search_into_scratch(self, hay, at, sc) {
return None;
}
let mut out: Vec<Option<Span>> = Vec::with_capacity(groups as usize);
for g in 0..groups {
if g <= self.active_captures {
out.push(pcre_cap_span(sc, g));
} else {
out.push(None);
}
}
Some(out)
}
}

impl PcreMatcher {
/// Leftmost-first match of `m` in `hay` at or after byte `at`, reusing `sc` and failing on
/// `MatchLimitExceeded`.
pub fn try_captures_at_scratch(&self, hay: &[u8], at: u64, sc: &mut PcreScratch) -> Result<Option<Vec<Option<Span>>>, MatchLimitExceeded> {
let hit = self.captures_at_scratch(hay, at, sc);
if sc.budget_exceeded() {
return Err(MatchLimitExceeded {  });
}
Ok(hit)
}
}

impl PcreMatcher {
/// Leftmost-first match of `m` in `hay` at or after byte `at`, failing on `MatchLimitExceeded`.
pub fn try_captures_at(&self, hay: &[u8], at: u64) -> Result<Option<Vec<Option<Span>>>, MatchLimitExceeded> {
if at > hay.len() as u64 {
return Ok(None);
}
if self.anchored && at > 0 {
return Ok(None);
}
if (hay.len() as u64) < self.plan.min_line_bytes {
return Ok(None);
}
if self.is_linear {
let out: LinearSearch = pcre_search_linear(self, hay, at);
if matches!(out, LinearSearch::OverBudget) {
return Err(MatchLimitExceeded {  });
}
if let LinearSearch::Hit(span) = out {
return Ok(Some(pcre_linear_caps(self.captures + 1, span)));
}
return Ok(None);
}
let mut sc: PcreScratch = self.scratch();
self.try_captures_at_scratch(hay, at, &mut sc)
}
}

impl PcreMatcher {
/// Leftmost-first match of `m` in `hay` at or after byte `at`, returning capture group spans
/// (`0` = full match, `1..=captures` = explicit groups).
pub fn captures_at(&self, hay: &[u8], at: u64) -> Option<Vec<Option<Span>>> {
match self.try_captures_at(hay, at) { Ok(v) => v, Err(MatchLimitExceeded {  }) => None, }
}
}

impl PcreMatcher {
/// Whether `hay` contains a match of `m`, failing explicitly on `MatchLimitExceeded`.
pub fn try_is_match(&self, hay: &[u8]) -> Result<bool, MatchLimitExceeded> {
if self.is_linear {
let out: LinearSearch = pcre_search_linear(self, hay, 0);
if matches!(out, LinearSearch::OverBudget) {
return Err(MatchLimitExceeded {  });
}
return Ok(matches!(out, LinearSearch::Hit(..)));
}
Ok(matches!(self.try_find_at(hay, 0)?, Some(_)))
}
}

impl PcreMatcher {
/// Leftmost-first match of `m` in `hay`, failing explicitly on `MatchLimitExceeded`.
pub fn try_find(&self, hay: &[u8]) -> Result<Option<Span>, MatchLimitExceeded> {
self.try_find_at(hay, 0)
}
}

impl PcreMatcher {
/// Leftmost-first match of `m` in `hay` starting at or after byte `at`, reusing `sc` and failing on `MatchLimitExceeded`.
pub fn try_find_at_scratch(&self, hay: &[u8], at: u64, sc: &mut PcreScratch) -> Result<Option<Span>, MatchLimitExceeded> {
let hit = self.find_at_scratch(hay, at, sc);
if sc.budget_exceeded() {
return Err(MatchLimitExceeded {  });
}
Ok(hit)
}
}

impl PcreMatcher {
/// Leftmost-first match of `m` in `hay` starting at or after byte `at`, failing on `MatchLimitExceeded`.
pub fn try_find_at(&self, hay: &[u8], at: u64) -> Result<Option<Span>, MatchLimitExceeded> {
if at > hay.len() as u64 {
return Ok(None);
}
if self.anchored && at > 0 {
return Ok(None);
}
if (hay.len() as u64) < self.plan.min_line_bytes {
return Ok(None);
}
if self.is_linear {
let out: LinearSearch = pcre_search_linear(self, hay, at);
if matches!(out, LinearSearch::OverBudget) {
return Err(MatchLimitExceeded {  });
}
if let LinearSearch::Hit(span) = out {
return Ok(Some(span));
}
return Ok(None);
}
let mut sc: PcreScratch = self.scratch();
self.try_find_at_scratch(hay, at, &mut sc)
}
}

impl PcreMatcher {
/// Fallible `has_multiline_match` propagating `MatchLimitExceeded`.
pub fn try_has_multiline_match(&self, hay: &[u8], drop_eof_after_nl: bool) -> Result<bool, MatchLimitExceeded> {
if (hay.len() as u64) < self.plan.min_line_bytes {
return Ok(false);
}
if self.is_linear {
let out: LinearSearch = pcre_search_linear(self, hay, 0);
if matches!(out, LinearSearch::OverBudget) {
return Err(MatchLimitExceeded {  });
}
if let LinearSearch::Hit(span) = out {
let end_hi: u64 = if span.hi < span.lo {
span.lo
} else {
span.hi
};
return Ok(!(span.lo == end_hi && span.lo == hay.len() as u64 && drop_eof_after_nl));
}
return Ok(false);
}
let mut sc: PcreScratch = self.scratch();
if !pcre_search_into_scratch(self, hay, 0, &mut sc) {
if sc.budget_exceeded() {
return Err(MatchLimitExceeded {  });
}
return Ok(false);
}
let Some(span) = pcre_cap_span(&sc, 0) else {
return Ok(false);
};
let hi: u64 = if span.hi < span.lo {
span.lo
} else {
span.hi
};
Ok(!(span.lo == hi && span.lo == hay.len() as u64 && drop_eof_after_nl))
}
}

impl PcreMatcher {
/// Fallible `count_all` propagating `MatchLimitExceeded`.
pub fn try_count_all(&self, hay: &[u8], drop_eof_after_nl: bool) -> Result<u64, MatchLimitExceeded> {
if (hay.len() as u64) < self.plan.min_line_bytes {
return Ok(0);
}
let mut sc = self.scratch();
let count = pcre_count(self, hay, drop_eof_after_nl, &mut sc);
if sc.budget_exceeded() {
return Err(MatchLimitExceeded {  });
}
Ok(count)
}
}
