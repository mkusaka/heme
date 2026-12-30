//! `pkg/regex/parse/sets.blood`.
use crate::*;

/// Every scalar, and the code point after the last: the class map covers U+0000..U+10FFFF,
/// surrogates included because a reader never produces one.
pub(crate) const PAT_SCALARS: u64 = 1114112;

/// Virtual code points `PAT_RAW_BASE..PAT_RAW_END` representing raw bytes `0x80..=0xFF`
/// under `(?-u)` in runtime byte mode (disjoint from Unicode scalars `0..PAT_SCALARS`).
pub(crate) const PAT_RAW_BASE: u64 = 1114112;

pub(crate) const PAT_RAW_END: u64 = 1114240;

/// The scalars in one page of the reader's two-stage map (`scalar >> 8`).
pub(crate) const PAT_PAGE: u64 = 256;

/// How many pages cover every scalar.
pub(crate) const PAT_PAGES: u64 = PAT_SCALARS / PAT_PAGE;

/// The most symbols a pattern may name, end of input included: a mask is one word.
pub(crate) const PAT_CLASSES: u64 = 64;

/// Maximum pattern length in bytes under const-bounded and runtime budgets.
pub(crate) const PAT_BYTES: u64 = 4096;

pub(crate) const PAT_RUNTIME_BYTES: u64 = 1_048_576;

/// The most distinct scalar sets a pattern may name (after deduplication).
pub(crate) const PAT_ATOMS: u64 = 512;

/// The most distinct scalar sets a runtime-budget pattern may name (after deduplication).
pub(crate) const PAT_RUNTIME_ATOMS: u64 = 16384;

/// How deep groups may nest: one frame per group, bounded so a hostile pattern can't grow one.
pub(crate) const PAT_DEPTH: u64 = 32;

/// The widest `{m,n}` span a pattern may unroll (a bound or a `max - min`). The copies are
/// emitted one at a time, so `pat_node_cost <= MAX_NODES` is what actually keeps the unrolled
/// program small; this only says which bounds are expressible, and `{1,4096}` must be.
pub(crate) const PAT_UNROLL: u64 = 4096;

/// Maximum explicit capture groups per pattern (1-based indices `1..=PAT_CAPTURES`).
pub(crate) const PAT_CAPTURES: u64 = 64;

/// Maximum explicit capture groups per runtime-budget pattern (1-based indices `1..=PAT_RUNTIME_CAPTURES`).
pub(crate) const PAT_RUNTIME_CAPTURES: u64 = 16384;

/// The pinned Unicode files a pattern's atoms resolve against: `DerivedGeneralCategory.txt` for
/// `\p{..}`, `PropList.txt` for `\s`, and `CaseFolding.txt` for `(?i:)`. The caller pins the
/// version, so the same text against the same files is the same scanner everywhere.
#[derive(Clone, Debug)]
pub struct Unicode {
pub general: Vec<u8>,
pub properties: Vec<u8>,
pub folding: Vec<u8>,
}

/// A pattern the subset cannot compile: the bytes of its text, and why. `pattern` fails with
/// this, so the `const` that reads it with `?` reports it under the text those bytes spell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
pub from: u64,
pub to: u64,
pub why: Str,
}
rt::shown_piece!(Refused);
impl std::fmt::Display for Refused {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Refused {{ from: {}, to: {}, why: {} }}", self.from, self.to, self.why)
}
}

/// A scalar range, `lo` up to but not including `hi`.
#[derive(Clone, Copy, Debug)]
pub struct Chars {
pub lo: u64,
pub hi: u64,
}

/// The scalars one atom matches, as sorted disjoint ranges.
#[derive(Clone, Debug)]
pub(crate) struct Set {
pub(crate) ranges: Vec<Chars>,
}

/// One node of the parse tree; `kids` are indices into the same `parts`.
#[derive(Clone, Debug)]
pub(crate) enum Part {
/// An empty alternative, which matches nothing.
Nothing,
/// One atom: a class of scalars.
Sym(u64),
/// `$` / `\z`: the input ends here.
AtEnd,
/// `^` / `\A`: the match starts at byte 0.
AtStart,
/// `(?m)^` and `(?m)$` accept a line edge. `R` treats CRLF as one break.
LineStart(bool),
LineEnd(bool),
/// `a b c`, in order.
Series(Vec<u64>),
/// `a|b|c`, the first that matches first.
Choice(Vec<u64>),
/// `a?`, `a*`, `a+`, `a{m,n}`, and their possessive / lazy spellings.
Repeat { body: u64, min: u64, max: u64, possessive: bool, lazy: bool },
/// `(...)`, `(?P<name>...)`, `(?<name>...)`: 1-based open-paren index (`name == ""` if unnamed).
Capture { idx: u64, name: Str, body: u64 },
/// `(?!a)`: the next position is outside `set`, which end of input also satisfies.
/// `unicode` records `Flags.unicode` when `a` was parsed; when true and the pattern permits
/// strict checks, a non-empty assertion rejects an ill-formed UTF-8 byte at that position.
Not { set: u64, unicode: bool },
/// `\b`, `\B`, `\<`, `\>`, or `\b{start}` / `\b{end}` / `\b{start-half}` /
/// `\b{end-half}` against word `set`.
WordBound { set: u64, kind: WordBoundKind },
/// Only PCRE mode admits these. The regular parser rejects them before NFA lowering.
StartSearch,
/// `$` in PCRE mode and `\Z`: the text ends here, optionally before one final newline
/// (`\r\n` as one break when `crlf` is set).
EndTextOptNl(bool),
Atomic(u64),
Look { kind: PcreLookKind, body: u64 },
Backref { idx: u32, icase: bool, unicode: bool },
ResetStart,
Grapheme,
}

/// Lookaround assertion kind.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PcreLookKind {
PosAhead,
NegAhead,
PosBehind,
NegBehind,
}

/// Which word-boundary relation to assert between the preceding and following scalars. `Start`
/// and `End` are the `\<` / `\>` half-boundaries rg spells `\b{start}` / `\b{end}`;
/// `StartHalf` (`\b{start-half}`) asserts only that the preceding scalar is not a word scalar, and
/// `EndHalf` (`\b{end-half}`) only that the following one is not (end of input counts).
#[derive(Clone, Copy, Debug)]
pub(crate) enum WordBoundKind {
Boundary,
NotBoundary,
Start,
End,
StartHalf,
EndHalf,
}

/// Inline parser flags scoped to a group or following atoms: `i`, `u`, `s`, `m`, `R`, `x`, `U`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Flags {
pub(crate) icase: bool,
pub(crate) unicode: bool,
pub(crate) dotall: bool,
pub(crate) multiline: bool,
pub(crate) crlf: bool,
pub(crate) extended: bool,
pub(crate) swap_greed: bool,
}

/// Open group frame kind on the parser stack.
#[derive(Clone, Copy, Debug)]
pub(crate) enum FrameKind {
Plain,
Not,
BranchReset { base_caps: u64, max_caps: u64 },
Capture(u64),
Atomic,
Look(PcreLookKind),
}

/// One open group: the alternatives finished inside it, the one being built, and what to restore
/// when its `)` arrives.
#[derive(Clone, Debug)]
pub(crate) struct Frame {
/// Maximum repeat nesting across the alternatives and siblings in this group.
pub(crate) repeat_depth: u64,
pub(crate) alts: Vec<Vec<u64>>,
pub(crate) outer: Flags,
pub(crate) open: u64,
pub(crate) kind: FrameKind,
/// `Flags.unicode` when this frame's latest single-symbol item was parsed.
pub(crate) sym_unicode: bool,
pub(crate) name: Str,
}

/// The parse: the text, the byte it is at, the pinned Unicode rows (or builtin UCD 16.0.0 tables),
/// and what the atoms and parts named so far.
#[derive(Clone, Debug)]
pub(crate) struct Parser {
pub(crate) text: Str,
pub(crate) at: u64,
pub(crate) flags: Flags,
pub(crate) builtin: bool,
pub(crate) general: Option<Vec<Range>>,
pub(crate) properties: Option<Vec<Range>>,
pub(crate) folds: Option<Vec<Fold>>,
pub(crate) gc_table: Option<Vec<u64>>,
pub(crate) gc_masks: Vec<u64>,
pub(crate) gc_sets: Vec<Set>,
pub(crate) space: Option<Set>,
pub(crate) word: Option<Set>,
pub(crate) digit: Option<Set>,
pub(crate) sets: Vec<Set>,
pub(crate) set_hashes: Vec<u64>,
/// Open-addressed hash table over `sets` (0 = empty, `id + 1` = index), allocated lazily
/// once `sets.len()` reaches `PAT_SET_INDEX_MIN` so small patterns pay zero overhead.
pub(crate) set_index: Vec<u64>,
pub(crate) parts: Vec<Part>,
pub(crate) has_upper: bool,
/// Non-ASCII case-sensitive literal scalars checked lazily in [[Parsed.info]].
pub(crate) upper_candidates: Vec<u32>,
pub(crate) ascii_fast: bool,
pub(crate) has_lazy: bool,
pub(crate) has_choice: bool,
pub(crate) has_multiline: bool,
pub(crate) captures: u64,
pub(crate) capture_names: Vec<Str>,
pub(crate) capture_name_set: rt::Set<Str>,
pub(crate) in_neg_class: bool,
pub(crate) literal_newline_at: Option<u64>,
pub(crate) literal_cr_at: Option<u64>,
pub(crate) literal_nul_at: Option<u64>,
pub(crate) budget: BudgetMode,
pub(crate) pcre_mode: bool,
/// In `pcre_mode`, read bare script properties as `Script_Extensions` (PCRE2) rather than
/// `Script` (Oniguruma/jq). Explicit `scx=` / `Script_Extensions=` prefixes stay honored.
pub(crate) script_extensions: bool,
/// POSIX bracket classes name Unicode properties instead of their ASCII subsets: the
/// Oniguruma reading jq's regex builtins use, where the alpha class matches é. ripgrep keeps
/// the ASCII reading, so only callers that ask for it set this.
pub(crate) posix_ucp: bool,
/// Permit surrogate-escaped raw bytes (`\u{DC80}..=\u{DCFF}`) for ill-formed UTF-8 matching.
pub(crate) raw_ill: bool,
pub(crate) in_quote: bool,
pub(crate) pcre_word: Option<Set>,
}

/// Whether parsing and DFA compilation enforce `const`-refinement ceilings or runtime search caps.
#[derive(Clone, Copy, Debug)]
pub enum BudgetMode {
ConstBounded,
Runtime,
}

/// Maximum pattern length in bytes permitted under `budget`.
pub(crate) fn pat_max_bytes(budget: BudgetMode) -> u64 {
if matches!(budget, BudgetMode::Runtime) {
PAT_RUNTIME_BYTES
} else {
PAT_BYTES
}
}

/// Maximum distinct deduplicated atom sets permitted under `budget`.
pub(crate) fn pat_max_atoms(budget: BudgetMode) -> u64 {
if matches!(budget, BudgetMode::Runtime) {
PAT_RUNTIME_ATOMS
} else {
PAT_ATOMS
}
}

/// Maximum explicit capture groups permitted under `budget`.
pub(crate) fn pat_max_captures(budget: BudgetMode) -> u64 {
if matches!(budget, BudgetMode::Runtime) {
PAT_RUNTIME_CAPTURES
} else {
PAT_CAPTURES
}
}

/// What `pat_peek` returns past the last byte: `0xFF` starts no valid UTF-8, so it never is one.
pub(crate) const PAT_END: u8 = 255;

pub(crate) fn pat_frame(open: u64, outer: Flags, kind: FrameKind) -> Frame {
Frame { alts: vec![Vec::new()], outer, open, kind, repeat_depth: 0, sym_unicode: false, name: Str::new() }
}

/// A parser over `text`, whose `(?i:)` groups fold through `folding` (or builtin UCD 16.0.0).
pub(crate) fn pat_parser(text: &str, builtin: bool) -> Parser {
Parser { text: rt::owned(&text), at: 0, flags: Flags { icase: false, unicode: true, dotall: false, multiline: false, crlf: false, extended: false, swap_greed: false }, builtin, general: None, properties: None, folds: None, gc_table: None, gc_masks: Vec::new(), gc_sets: Vec::new(), space: None, word: None, digit: None, sets: Vec::new(), set_hashes: Vec::new(), set_index: Vec::new(), parts: Vec::new(), has_upper: false, upper_candidates: Vec::new(), ascii_fast: true, has_lazy: false, has_choice: false, has_multiline: false, captures: 0, capture_names: Vec::new(), capture_name_set: rt::Set::<Str>::new(), in_neg_class: false, literal_newline_at: None, literal_cr_at: None, literal_nul_at: None, budget: BudgetMode::ConstBounded, pcre_mode: false, script_extensions: true, posix_ucp: false, raw_ill: false, in_quote: false, pcre_word: None }
}

/// An empty `Unicode` value used when `Parser.builtin` supplies the pinned UCD 16.0.0 tables.
pub(crate) fn empty_unicode() -> Unicode {
Unicode { general: Vec::new(), properties: Vec::new(), folding: Vec::new() }
}

/// The byte at the cursor, or `PAT_END`.
pub(crate) fn pat_peek(p: &mut Parser) -> u8 {
if p.at < p.text.len() as u64 {
p.text.as_bytes()[p.at as usize]
} else {
PAT_END
}
}

/// The `Hex[..Hex] ; property` records of a pinned UCD range file.
pub(crate) fn pat_rows(data: &Vec<u8>) -> Result<Vec<Range>, Refused> {
Ok(match ranges(&data[..data.len()]) { Ok(v) => v, Err(Malformed { at }) => return Err(Refused { from: 0, to: 0, why: rt::text(&[&"malformed pinned Unicode range at table byte ", &at]) }), })
}

/// The `C` and `S` records of a pinned `CaseFolding.txt`: its simple foldings, as a flat list so a
/// lookup is a `buf` read and never fails.
pub(crate) fn pat_pairs(data: &Vec<u8>) -> Result<Vec<Fold>, Refused> {
let rows = match folds(&data[..data.len()]) { Ok(v) => v, Err(Malformed { at }) => return Err(Refused { from: 0, to: 0, why: rt::text(&[&"malformed pinned Unicode fold at table byte ", &at]) }), };
let mut pairs = Vec::new();
for &row in rows.iter() {
pairs.push(row);
}
Ok(pairs)
}

/// Whether a pinned-table row property falls inside general-category bitmask `want`.
pub(crate) fn pat_gc_row_matches(property: &str, want: u64) -> bool {
(gc_mask(property) & want) != 0
}

/// The general-category bitmask `name` names in the current dialect. PCRE2 takes only the 1- and
/// 2-letter codes, matched without regard to case (UAX #44 LM3: `\p{lu}`, `\p{L&}`, `\p{cs}`);
/// the regular dialect also takes long names, a `gc=`/`General_Category=` prefix, and `Is_`.
pub(crate) fn pat_gc_mask(p: &Parser, name: &str) -> u64 {
if p.pcre_mode {
return gc_mask_fold(name);
}
let mask: u64 = gc_mask(name);
if mask != 0 {
mask
} else {
gc_mask_long(name)
}
}

/// The set of scalars whose general category is `name`. `DerivedGeneralCategory.txt` groups its
/// rows by category, not by scalar, so each category's rows are read as one sorted set and the
/// categories are united: `\p{L}` is `Lu`, `Ll`, `Lt`, `Lm` and `Lo` in one.
pub(crate) fn pat_general(p: &mut Parser, name: &str, u: &Unicode) -> Result<Set, Refused> {
if p.builtin {
let mask: u64 = pat_gc_mask(p, name);
if mask == 0 {
return Ok(pat_none());
}
for i in 0..p.gc_masks.len() as u64 {
if p.gc_masks[i as usize] == mask {
return Ok(Set { ranges: rt::clone_vec(&p.gc_sets[i as usize].ranges) });
}
}
if matches!(p.gc_table, None) {
p.gc_table = Some(decode_gc());
}
let ranges: Vec<Chars> = match &p.gc_table {
Some(tbl) => general_ranges_from(&tbl[..tbl.len()], mask),
None => Vec::new(),
};
p.gc_masks.push(mask);
p.gc_sets.push(Set { ranges: rt::clone_vec(&ranges) });
return Ok(Set { ranges });
}
if matches!(p.general, None) {
p.general = Some(pat_rows(&u.general)?);
}
let want: u64 = pat_gc_mask(p, name);
if want == 0 {
return Ok(pat_none());
}
match &p.general {
Some(rows) => Ok(pat_general_table(rows, want)),
None => Ok(pat_none()),
}
}

/// The set of scalars whose general category lies in `want`, over rows already parsed.
pub(crate) fn pat_general_table(rows: &Vec<Range>, want: u64) -> Set {
let mut all: Set = pat_none();
let mut category: Set = pat_none();
let mut held: Str = Str::new();
let mut held_match: bool = false;
for row in rows.iter() {
if row.property != held {
if held_match {
all = pat_union(&all, &category);
}
category = pat_none();
held = row.property.clone();
held_match = pat_gc_row_matches(&held, want);
}
if held_match {
pat_append(&mut category.ranges, Chars { lo: row.lo, hi: row.hi + 1 });
}
}
if held_match {
pat_union(&all, &category)
} else {
all
}
}

/// The set of scalars whose `PropList.txt` property is `name` (`White_Space`). That file is one
/// list in scalar order, so one property's rows are already sorted.
pub(crate) fn pat_property(p: &mut Parser, name: &str, u: &Unicode) -> Result<Set, Refused> {
if matches!(p.properties, None) {
p.properties = Some(pat_rows(&u.properties)?);
}
match &p.properties {
Some(rows) => Ok(pat_property_table(rows, name)),
None => Ok(pat_none()),
}
}

/// The set of scalars whose `PropList.txt` property is `name`, over rows already parsed.
pub(crate) fn pat_property_table(rows: &Vec<Range>, name: &str) -> Set {
let mut out: Vec<Chars> = Vec::new();
for row in rows.iter() {
if row.property == *name {
pat_append(&mut out, Chars { lo: row.lo, hi: row.hi + 1 });
}
}
Set { ranges: out }
}

/// The builtin pinned UCD 16.0.0 set a property name names, and whether it came from a script:
/// scripts, binary properties, `\p{Age=}` and the explicit `\p{scx=}` sets live only in those
/// tables (a pinned `Unicode` carries general categories, `PropList` rows and folding), so a
/// caller pinning ASCII rows still gets `\p{Greek}`/`\p{Han}`/`\p{Alphabetic}`. When `pcre` and
/// `script_extensions` are both set, a bare script name reads as `Script_Extensions`, the way
/// PCRE2 does.
pub(crate) fn pat_builtin_prop(prop: &str, pcre: bool, script_extensions: bool) -> (Set, bool) {
if !pcre && let Some(ranges) = lookup_age_chars(prop) {
// Rust `regex`'s cumulative `\p{Age=3.0}` stays gated on non-PCRE mode.
return (Set { ranges }, false);
}
let ext = if pcre && script_extensions {
lookup_script_ext_chars(prop)
} else {
lookup_prefixed_script_ext_chars(prop)
};
if let Some(ranges) = &ext {
return (Set { ranges: rt::clone_vec(ranges) }, true);
}
match lookup_script_chars(prop) {
Some(ranges) => (Set { ranges }, true),
None => (pat_none(), false),
}
}

/// ASCII `\s`: tab through carriage return (`0x09..0x0D`) and space (`0x20`).
pub(crate) fn pat_ascii_space() -> Set {
let mut out: Vec<Chars> = Vec::new();
out.push(Chars { lo: 9, hi: 14 });
out.push(Chars { lo: 32, hi: 33 });
Set { ranges: out }
}

/// PCRE2 `\h` horizontal whitespace (Unicode or ASCII).
pub(crate) fn pat_pcre_hspace(unicode: bool) -> Set {
let mut out: Vec<Chars> = Vec::new();
out.push(Chars { lo: 9, hi: 10 });
out.push(Chars { lo: 32, hi: 33 });
if unicode {
out.push(Chars { lo: 160, hi: 161 });
out.push(Chars { lo: 5760, hi: 5761 });
out.push(Chars { lo: 6158, hi: 6159 });
out.push(Chars { lo: 8192, hi: 8203 });
out.push(Chars { lo: 8239, hi: 8240 });
out.push(Chars { lo: 8287, hi: 8288 });
out.push(Chars { lo: 12288, hi: 12289 });
}
Set { ranges: out }
}

/// PCRE2 `\v` vertical whitespace (Unicode or ASCII).
pub(crate) fn pat_pcre_vspace(unicode: bool) -> Set {
let mut out: Vec<Chars> = Vec::new();
out.push(Chars { lo: 10, hi: 14 });
if unicode {
out.push(Chars { lo: 133, hi: 134 });
out.push(Chars { lo: 8232, hi: 8234 });
}
Set { ranges: out }
}

/// ASCII `\d`: `0..9`.
pub(crate) fn pat_ascii_digit() -> Set {
pat_single(48, 58)
}

/// ASCII `\w`: `0..9`, `A..Z`, `_`, `a..z`.
pub(crate) fn pat_ascii_word() -> Set {
let mut out: Vec<Chars> = Vec::new();
out.push(Chars { lo: 48, hi: 58 });
out.push(Chars { lo: 65, hi: 91 });
out.push(Chars { lo: 95, hi: 96 });
out.push(Chars { lo: 97, hi: 123 });
Set { ranges: out }
}

/// The scalars `\s` matches under the current `unicode` flag. Default mode uses Unicode
/// `White_Space`; PCRE mode (`p.pcre_mode`) uses PCRE2's `\h | \v`, which also includes U+180E.
pub(crate) fn pat_space(p: &mut Parser, u: &Unicode) -> Result<Set, Refused> {
if !p.flags.unicode {
return Ok(pat_ascii_space());
}
if p.pcre_mode {
return Ok(pat_union(&pat_pcre_hspace(true), &pat_pcre_vspace(true)));
}
if p.builtin {
if matches!(p.space, None) {
p.space = Some(Set { ranges: space_ranges() });
}
return Ok(match &p.space {
Some(sp) => Set { ranges: rt::clone_vec(&sp.ranges) },
None => pat_none(),
});
}
pat_property(p, "White_Space", u)
}

/// The scalars `\d` matches under the current `unicode` flag.
pub(crate) fn pat_digit(p: &mut Parser, u: &Unicode) -> Result<Set, Refused> {
if !p.flags.unicode {
return Ok(pat_ascii_digit());
}
if p.builtin {
if matches!(p.digit, None) {
p.digit = Some(Set { ranges: digit_ranges() });
}
return Ok(match &p.digit {
Some(d) => Set { ranges: rt::clone_vec(&d.ranges) },
None => pat_none(),
});
}
pat_general(p, "Nd", u)
}

/// Whether `p` is compiling raw-byte `(?-u)` semantics: the default engine's
/// `regex::bytes::Regex` pattern, or a PCRE `-P` pattern under `(?-u)` (whole or scoped). Every
/// atom then names bytes `0x00..=0xFF` — `0x80..=0xFF` as the virtual codes
/// `PAT_RAW_BASE..PAT_RAW_END` — so dot, negated classes, ranges and `\xNN` step one raw byte
/// instead of one UTF-8 scalar.
pub(crate) fn pat_runtime_bytes(p: &Parser) -> bool {
!p.flags.unicode && (p.pcre_mode || matches!(p.budget, BudgetMode::Runtime))
}

/// The code a byte-mode atom stores for `v`: the byte itself below 128, else its virtual
/// `PAT_RAW_BASE..PAT_RAW_END` code, so one raw `0x80..=0xFF` never reads as a Unicode scalar.
pub(crate) fn pat_byte_to_raw_code(v: u64) -> u64 {
if v >= 128 {
PAT_RAW_BASE + (v - 128)
} else {
v
}
}

/// Convert an ASCII scalar (`0..128`) or virtual raw high byte (`PAT_RAW_BASE..PAT_RAW_END`) to `u8`.
pub(crate) fn pat_raw_code_to_byte(c: u64) -> Option<u8> {
if c < 128 {
Some(c as u8)
} else if c >= PAT_RAW_BASE && c < PAT_RAW_END {
Some((c - PAT_RAW_BASE + 128) as u8)
} else {
None
}
}

/// Inclusive byte range `lo..=hi_incl` encoded in `(0..128) U (PAT_RAW_BASE..PAT_RAW_END)`.
pub(crate) fn pat_byte_range(lo: u8, hi_incl: u8) -> Set {
let mut out: Vec<Chars> = Vec::new();
let lo_u: u64 = lo as u64;
let hi_u: u64 = hi_incl as u64 + 1;
if lo_u < 128 {
let a_hi: u64 = if hi_u < 128 {
hi_u
} else {
128
};
out.push(Chars { lo: lo_u, hi: a_hi });
}
if hi_u > 128 {
let r_lo: u64 = if lo_u > 128 {
lo_u - 128
} else {
0
};
let r_hi: u64 = hi_u - 128;
out.push(Chars { lo: PAT_RAW_BASE + r_lo, hi: PAT_RAW_BASE + r_hi });
}
Set { ranges: out }
}

/// All 256 raw bytes `0x00..=0xFF`.
pub(crate) fn pat_byte_all() -> Set {
pat_byte_range(0, 255)
}

/// All 256 raw bytes not in `a` (`((0..128) \ a) U ((PAT_RAW_BASE..PAT_RAW_END) \ a)`).
pub(crate) fn pat_byte_complement(a: &Set) -> Set {
pat_union(&pat_complement_to(a, 128), &pat_difference(&pat_single(PAT_RAW_BASE, PAT_RAW_END), a))
}

/// The scalars `\w` matches under the current `unicode` flag. Builtin default mode uses UCD 16.0.0
/// Perl word (`L | M | Nd | Nl | Pc | Other_Alphabetic | Join_Control`) matching `ripgrep`;
/// `-P` (`p.pcre_mode`) uses PCRE2 UCP word (`L | Mn | N | Pc`) matching PCRE2 10.45 / `rg -P`.
pub(crate) fn pat_word(p: &mut Parser, u: &Unicode) -> Result<Set, Refused> {
if !p.flags.unicode {
return Ok(pat_ascii_word());
}
if p.builtin && p.pcre_mode {
if matches!(p.pcre_word, None) {
if matches!(p.gc_table, None) {
p.gc_table = Some(decode_gc());
}
let mask: u64 = gc_mask("L") | gc_mask("Mn") | gc_mask("N") | gc_mask("Pc");
let ranges: Vec<Chars> = match &p.gc_table {
Some(tbl) => general_ranges_from(&tbl[..tbl.len()], mask),
None => Vec::new(),
};
p.pcre_word = Some(Set { ranges });
}
return Ok(match &p.pcre_word {
Some(w) => Set { ranges: rt::clone_vec(&w.ranges) },
None => pat_none(),
});
}
if p.builtin {
if matches!(p.word, None) {
p.word = Some(Set { ranges: word_ranges() });
}
return Ok(match &p.word {
Some(w) => Set { ranges: rt::clone_vec(&w.ranges) },
None => pat_none(),
});
}
let letters: Set = pat_general(p, "L", u)?;
let numbers: Set = pat_general(p, "N", u)?;
if p.pcre_mode {
let marks: Set = pat_general(p, "Mn", u)?;
let conn: Set = pat_general(p, "Pc", u)?;
return Ok(pat_union(&pat_union(&letters, &marks), &pat_union(&numbers, &conn)));
}
Ok(pat_union(&pat_union(&letters, &numbers), &pat_one(95)))
}

/// The one scalar range `lo..hi`.
pub(crate) fn pat_single(lo: u64, hi: u64) -> Set {
let mut out: Vec<Chars> = Vec::new();
out.push(Chars { lo, hi });
Set { ranges: out }
}

/// The empty set, which matches no scalar.
pub(crate) fn pat_none() -> Set {
Set { ranges: Vec::new() }
}

/// The one scalar `c`.
pub(crate) fn pat_one(c: u64) -> Set {
pat_single(c, c + 1)
}

/// Append `x`, merging it with the range before it when they touch or overlap.
pub(crate) fn pat_append(out: &mut Vec<Chars>, x: Chars) {
let n: u64 = out.len() as u64;
if n > 0 && x.lo <= out[(n - 1) as usize].hi {
let last: Chars = out[(n - 1) as usize];
out[(n - 1) as usize] = Chars { lo: last.lo, hi: if x.hi > last.hi {
x.hi
} else {
last.hi
} }
} else {
out.push(x);
}
}

/// Whether every scalar in sorted, disjoint `needle` is contained in sorted, merged `hay`.
pub(crate) fn pat_ranges_subset(hay: &[Chars], needle: &[Chars]) -> bool {
let hn: u64 = hay.len() as u64;
let nn: u64 = needle.len() as u64;
if nn == 0 {
return true;
}
if hn == 0 {
return false;
}
let first_lo: u64 = needle[0].lo;
let last_hi: u64 = needle[(nn - 1) as usize].hi;
if first_lo >= hay[0].lo && last_hi <= hay[0].hi {
return true;
}
if first_lo < hay[0].lo || last_hi > hay[(hn - 1) as usize].hi {
return false;
}
let mut i: u64 = 0;
for j in 0..nn {
let r: Chars = needle[j as usize];
while i < hn && hay[i as usize].hi <= r.lo {
i = i + 1;
}
if i >= hn || hay[i as usize].lo > r.lo || hay[i as usize].hi < r.hi {
return false;
}
}
true
}

/// Write the union of sorted, disjoint `a` and `b` into `out`, reusing its allocation.
pub(crate) fn pat_union_into(a: &[Chars], b: &[Chars], out: &mut Vec<Chars>) {
out.clear();
let an: u64 = a.len() as u64;
let bn: u64 = b.len() as u64;
let need: u64 = if an > bn {
an
} else {
bn
};
if need > 0 {
buf_reserve(out, need);
}
let mut i: u64 = 0;
let mut j: u64 = 0;
while i < an || j < bn {
let from_a: bool = j >= bn || (i < an && a[i as usize].lo <= b[j as usize].lo);
let x: Chars = if from_a {
a[i as usize]
} else {
b[j as usize]
};
if from_a {
i = i + 1;
} else {
j = j + 1;
}
pat_append(out, x);
}
}

/// `a` with `b`'s scalars added, both sorted and disjoint.
pub(crate) fn pat_union(a: &Set, b: &Set) -> Set {
let mut out: Vec<Chars> = Vec::new();
pat_union_into(&a.ranges, &b.ranges, &mut out);
Set { ranges: out }
}

/// Scalars present in both `a` and `b`, both sorted and disjoint.
pub(crate) fn pat_intersect(a: &Set, b: &Set) -> Set {
let mut out: Vec<Chars> = Vec::new();
let mut i: u64 = 0;
let mut j: u64 = 0;
while i < a.ranges.len() as u64 && j < b.ranges.len() as u64 {
let ra: Chars = a.ranges[i as usize];
let rb: Chars = b.ranges[j as usize];
let lo: u64 = if ra.lo > rb.lo {
ra.lo
} else {
rb.lo
};
let hi: u64 = if ra.hi < rb.hi {
ra.hi
} else {
rb.hi
};
if lo < hi {
pat_append(&mut out, Chars { lo, hi });
}
if ra.hi < rb.hi {
i = i + 1;
} else {
j = j + 1;
}
}
Set { ranges: out }
}

/// Scalars present in `a` but not in `b`, both sorted and disjoint (`a -- b`).
pub(crate) fn pat_difference(a: &Set, b: &Set) -> Set {
let mut out: Vec<Chars> = Vec::new();
let mut j: u64 = 0;
for i in 0..a.ranges.len() as u64 {
let ra: Chars = a.ranges[i as usize];
let mut cur: u64 = ra.lo;
while j < b.ranges.len() as u64 && b.ranges[j as usize].hi <= cur {
j = j + 1;
}
let mut k: u64 = j;
while k < b.ranges.len() as u64 && cur < ra.hi {
let rb: Chars = b.ranges[k as usize];
if rb.lo >= ra.hi {
break;
}
if rb.lo > cur {
pat_append(&mut out, Chars { lo: cur, hi: rb.lo });
}
if rb.hi > cur {
cur = rb.hi;
}
if rb.hi <= ra.hi {
k = k + 1;
j = k;
} else {
break;
}
}
if cur < ra.hi {
pat_append(&mut out, Chars { lo: cur, hi: ra.hi });
}
}
Set { ranges: out }
}

/// Scalars present in exactly one of `a` or `b` (`a ~~ b`).
pub(crate) fn pat_sym_difference(a: &Set, b: &Set) -> Set {
pat_union(&pat_difference(a, b), &pat_difference(b, a))
}

/// Every scalar in `0..limit` that `a` does not hold.
pub(crate) fn pat_complement_to(a: &Set, limit: u64) -> Set {
let mut out: Vec<Chars> = Vec::new();
let mut at: u64 = 0;
for i in 0..a.ranges.len() as u64 {
let x: Chars = a.ranges[i as usize];
if x.lo >= limit {
break;
}
if x.lo > at {
out.push(Chars { lo: at, hi: x.lo });
}
let hi: u64 = if x.hi < limit {
x.hi
} else {
limit
};
if hi > at {
at = hi;
}
}
if at < limit {
out.push(Chars { lo: at, hi: limit });
}
Set { ranges: out }
}

/// Every scalar `a` does not hold.
pub(crate) fn pat_complement(a: &Set) -> Set {
pat_complement_to(a, PAT_SCALARS)
}

/// `ranges` sorted and merged, taking ownership to avoid an extra clone on callers that already
/// hold a fresh buffer. Uses `sort_by` (`O(n log n)`) above 16 ranges so broad character classes
/// and case-fold closures never hit quadratic insertion-sort behavior.
pub(crate) fn pat_normalize_owned(ranges: Vec<Chars>) -> Set {
let n: u64 = ranges.len() as u64;
if n <= 1 {
return Set { ranges };
}
let mut list: Vec<Chars> = ranges;
if n <= 16 {
for i in 1..n {
let x: Chars = list[i as usize];
let j: u64 = {
let mut k: u64 = i;
loop {
if k == 0 || list[(k - 1) as usize].lo <= x.lo {
break k;
}
list[k as usize] = list[(k - 1) as usize];
{
k = k - 1;
continue;
};
}
};
list[j as usize] = x;
}
let mut out: Vec<Chars> = Vec::new();
for i in 0..n {
pat_append(&mut out, list[i as usize]);
}
return Set { ranges: out };
}
let mut sorted: Vec<Chars> = Vec::with_capacity(n as usize);
for i in 0..n {
sorted.push(list[i as usize]);
}
rt::sure(rt::vec_::sort_by(&mut sorted, |&a, &b| -> Result<_, std::convert::Infallible> { if a.lo < b.lo {
Ok(Ordering::Less)
} else if a.lo > b.lo {
Ok(Ordering::Greater)
} else if a.hi < b.hi {
Ok(Ordering::Less)
} else if a.hi > b.hi {
Ok(Ordering::Greater)
} else {
Ok(Ordering::Equal)
} }));
let mut out: Vec<Chars> = Vec::new();
for i in 0..n {
pat_append(&mut out, sorted[i as usize]);
}
Set { ranges: out }
}

/// `ranges` sorted and merged, from the order a character class is written in.
pub(crate) fn pat_normalize(ranges: &Vec<Chars>) -> Set {
pat_normalize_owned(rt::clone_vec(ranges))
}

/// Whether `s` holds the scalar `c`.
pub(crate) fn pat_holds(s: &Set, c: u64) -> bool {
slice_holds(&s.ranges[..s.ranges.len()], c)
}

/// Whether sorted disjoint slice `rs` holds `c`.
#[inline]
pub(crate) fn slice_holds(rs: &[Chars], c: u64) -> bool {
let mut lo: u64 = 0;
let mut hi: u64 = rs.len() as u64;
while lo < hi {
let mid: u64 = lo.wrapping_add(hi) >> 1;
let x: Chars = rs[mid as usize];
if c < x.lo {
hi = mid;
} else if c >= x.hi {
lo = mid.wrapping_add(1);
} else {
return true;
}
}
false
}

/// One step of simple folding closure: any pair crossing `s`'s boundary.
pub(crate) fn pat_fold_step(s: &Set, folds: &Vec<Fold>) -> Vec<Chars> {
let mut extra: Vec<Chars> = Vec::new();
let n: u64 = s.ranges.len() as u64;
if n == 0 {
return extra;
}
{
let fs = &folds[..folds.len()];
let rs = &s.ranges[..n as usize];
if n == 1 {
let rlo: u64 = rs[0].lo;
let rhi: u64 = rs[0].hi;
for i in 0..fs.len() as u64 {
let f: Fold = fs[i as usize];
let hp: bool = f.plain >= rlo && f.plain < rhi;
let hf: bool = f.folded >= rlo && f.folded < rhi;
if hp != hf {
extra.push(Chars { lo: f.folded, hi: f.folded.wrapping_add(1) });
extra.push(Chars { lo: f.plain, hi: f.plain.wrapping_add(1) });
}
}
} else {
let min_c: u64 = rs[0].lo;
let max_c: u64 = rs[n.wrapping_sub(1) as usize].hi;
for i in 0..fs.len() as u64 {
let f: Fold = fs[i as usize];
let hp: bool = f.plain >= min_c && f.plain < max_c && slice_holds(rs, f.plain);
let hf: bool = f.folded >= min_c && f.folded < max_c && slice_holds(rs, f.folded);
if hp != hf {
extra.push(Chars { lo: f.folded, hi: f.folded.wrapping_add(1) });
extra.push(Chars { lo: f.plain, hi: f.plain.wrapping_add(1) });
}
}
}
}
extra
}

/// `s` closed under ASCII-only case folding (`A..Z` <-> `a..z`), for `(?i-u)`.
pub(crate) fn pat_fold_ascii(s: &Set) -> Set {
if s.ranges.len() == 1 {
let r: Chars = s.ranges[0];
if r.hi <= 65 || r.lo >= 123 {
return Set { ranges: vec![r] };
}
if r.lo < 128 && r.hi == r.lo + 1 {
let c: u64 = r.lo;
let up: u64 = if c >= 97 && c <= 122 {
c - 32
} else {
c
};
if up >= 65 && up <= 90 {
let lo: u64 = up + 32;
let mut out: Vec<Chars> = Vec::new();
out.push(Chars { lo: up, hi: up + 1 });
out.push(Chars { lo, hi: lo + 1 });
return Set { ranges: out };
}
return Set { ranges: vec![r] };
}
}
let mut extra: Vec<Chars> = Vec::new();
for c in 65u64..91 {
let up: bool = pat_holds(s, c);
let lo: bool = pat_holds(s, c + 32);
if up != lo {
let add: u64 = if up {
c + 32
} else {
c
};
extra.push(Chars { lo: add, hi: add + 1 });
}
}
if extra.is_empty() {
s.clone()
} else {
pat_union(s, &pat_normalize(&extra))
}
}

/// `s` closed transitively under simple folding so equivalence classes like `S`/`s`/`ſ` and
/// `K`/`k`/`K` complete regardless of which member starts in `s`.
pub(crate) fn pat_fold_close(p: &mut Parser, s: &Set, u: &Unicode) -> Result<Set, Refused> {
// Under built-in Unicode simple case folding, every ASCII scalar 0..128 is closed within ASCII
// except S/s (which also folds to U+017F) and K/k (which also folds to U+212A), matching
// `engine/literal.blood:68-71`. Skip loading and scanning the full ~1.5k simple-fold table.
if p.builtin && s.ranges.len() == 1 {
let r: Chars = s.ranges[0];
if r.hi <= 128 && r.hi - r.lo == 1 {
let c: u64 = r.lo;
let up: u64 = if c >= 97 && c <= 122 {
c - 32
} else {
c
};
if up >= 65 && up <= 90 {
let lo: u64 = up + 32;
let mut out: Vec<Chars> = Vec::new();
out.push(Chars { lo: up, hi: up + 1 });
out.push(Chars { lo, hi: lo + 1 });
if up == 83 {
out.push(Chars { lo: 383, hi: 384 });
} else if up == 75 {
out.push(Chars { lo: 8490, hi: 8491 });
}
return Ok(Set { ranges: out });
}
return Ok(Set { ranges: vec![r] });
}
}
if matches!(p.folds, None) {
let pairs: Vec<Fold> = if p.builtin {
simple_folds()
} else {
pat_pairs(&u.folding)?
};
p.folds = Some(pairs);
}
match &p.folds {
Some(folds) => {
let first: Vec<Chars> = pat_fold_step(s, folds);
if first.is_empty() {
Ok(s.clone())
} else {
let mut cur: Set = pat_union(s, &pat_normalize(&first));
Ok(loop {
let extra: Vec<Chars> = pat_fold_step(&cur, folds);
if extra.is_empty() {
break cur;
}
cur = pat_union(&cur, &pat_normalize(&extra));
})
}
},
None => Ok(s.clone()),
}
}

/// `s`, folded when the enclosing group is case-insensitive (Unicode when `u` is set, ASCII under `(?-u)`).
pub(crate) fn pat_folded(p: &mut Parser, s: &Set, u: &Unicode) -> Result<Set, Refused> {
if p.flags.icase {
if !p.flags.unicode {
Ok(pat_fold_ascii(s))
} else {
pat_fold_close(p, s, u)
}
} else {
Ok(s.clone())
}
}
