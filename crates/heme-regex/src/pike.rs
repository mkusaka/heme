//! `pkg/regex/pike.blood`.
use crate::*;

/// Zero-width line or text anchor evaluated by `Pike` without consuming input.
#[derive(Clone, Copy, Debug)]
pub(crate) enum AssertKind {
StartText,
EndText,
StartLine(bool),
EndLine(bool),
}

/// A CR and LF each form a break under `R`, but never assert between the two.
#[inline]
pub(crate) fn pike_assertion(kind: AssertKind, d: &[u8], at: u64) -> bool {
match kind {
AssertKind::StartText => at == 0,
AssertKind::EndText => at == d.len() as u64,
AssertKind::StartLine(crlf) => at == 0 || d[(at - 1) as usize] == b'\n' || (crlf && d[(at - 1) as usize] == b'\r' && (at == d.len() as u64 || d[at as usize] != b'\n')),
AssertKind::EndLine(crlf) => at == d.len() as u64 || (crlf && d[at as usize] == b'\r') || (d[at as usize] == b'\n' && (!crlf || at == 0 || d[(at - 1) as usize] != b'\r')),
}
}

/// 256-bit byte membership mask for byte-stepping `Pike` (`(?-u)` raw-byte mode).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ByteMask256 {
pub(crate) w0: u64,
pub(crate) w1: u64,
pub(crate) w2: u64,
pub(crate) w3: u64,
}

#[inline]
pub(crate) fn byte_mask256_empty() -> ByteMask256 {
ByteMask256 { w0: 0, w1: 0, w2: 0, w3: 0 }
}

#[inline]
pub(crate) fn byte_mask256_holds(m: ByteMask256, b: u8) -> bool {
let v: u64 = b as u64;
if v < 64 {
((m.w0 >> v) & 1) != 0
} else if v < 128 {
((m.w1 >> (v - 64)) & 1) != 0
} else if v < 192 {
((m.w2 >> (v - 128)) & 1) != 0
} else {
((m.w3 >> (v - 192)) & 1) != 0
}
}

pub(crate) fn byte_mask256_set_range(m: &mut ByteMask256, lo: u8, hi_incl: u8) {
let mut c: u64 = lo as u64;
let stop: u64 = hi_incl as u64 + 1;
while c < stop {
if c < 64 {
m.w0 = m.w0 | (1u64 << c);
} else if c < 128 {
m.w1 = m.w1 | (1u64 << (c - 64));
} else if c < 192 {
m.w2 = m.w2 | (1u64 << (c - 128));
} else {
m.w3 = m.w3 | (1u64 << (c - 192));
}
c = c + 1;
}
}

/// One bytecode instruction in a compiled Thompson / PikeVM program (`const`/BIR-VM safe).
#[derive(Clone, Copy, Debug)]
pub(crate) enum PikeOp {
/// Consume one valid UTF-8 scalar whose class bit is set in `mask`, jumping to `to`.
Sym { mask: u64, to: u32 },
/// Consume one raw byte whose bit is set in `byte_sets[set_id]`, jumping to `to`.
ByteSym { set_id: u32, to: u32 },
/// Consume one ill-formed UTF-8 byte (not inside a valid scalar) in `byte_sets[set_id]`, jumping to `to`.
IllByteSym { set_id: u32, to: u32 },
/// Positive one-symbol lookahead against class bits plus EOF (`eof_cls`); `inv` permits ill-formed UTF-8.
Ahead { mask: u64, inv: bool, to: u32 },
/// Negative one-symbol lookahead in raw-byte mode (`!pike_raw_set_matches_at(raw_not_sets[set_id])`).
/// When `reject_ill` is set (strict-Unicode non-empty `(?!X)`), ill-formed UTF-8 bytes at `at` fail.
RawNot { set_id: u32, reject_ill: bool, to: u32 },
/// Word boundary (`\b`, `\B`, `\<`, `\>`) against word class bitmask `mask`. `unicode`
/// selects `decode_last` for the scalar before it instead of the literal preceding byte.
WordBound { mask: u64, kind: WordBoundKind, unicode: bool, to: u32 },
/// Word boundary in raw-byte mode (`unicode` selects UCD 16.0.0 Perl word vs ASCII word).
RawWordBound { unicode: bool, kind: WordBoundKind, to: u32 },
/// Preceding valid scalar is not in `mask` (`^|\P{word}` for whole-word matchers); `inv`
/// permits an ill-formed byte, which byte-mode (`--no-unicode`) reads as non-word.
PrevNotWord { mask: u64, inv: bool, to: u32 },
/// Next valid scalar is not in `mask` (`$|\P{word}` for whole-word matchers); `inv` permits an
/// ill-formed byte, as above.
NextNotWord { mask: u64, inv: bool, to: u32 },
/// Preceding boundary for `-w` in raw-byte mode (`at == 0` or valid non-word scalar/byte).
RawPrevNotWord { unicode: bool, to: u32 },
/// Following boundary for `-w` in raw-byte mode (`at == d.len` or valid non-word scalar/byte).
RawNextNotWord { unicode: bool, to: u32 },
/// Ordered epsilon split: `first` has strictly higher priority than `second`.
Fork { first: u32, second: u32 },
/// A repetition head, split like `Fork`. Re-entering it at the same byte is a zero-width
/// iteration (Perl/Rust leftmost-first semantics), so the thread leaves through `exit`
/// instead of looping again: `(|a)*` matches empty, not `a`.
Loop { first: u32, second: u32, exit: u32 },
/// Record current byte offset in capture `slot`, jumping to `to`.
Save { slot: u16, to: u32 },
/// Zero-width anchor assertion (`^`, `$`, `\A`, `\z`, `(?m)^`, `(?m)$`).
Assert { kind: AssertKind, to: u32 },
/// Accepting state (highest-priority thread to reach `Match` wins).
Match,
}

/// Sentinel stored in unassigned capture slots.
pub(crate) const PIKE_UNSET: u64 = u64::MAX;

/// Sentinel class for "no valid UTF-8 scalar" (before byte 0 or at an ill-formed byte).
pub(crate) const PIKE_CLS_NONE: u64 = 64;

/// Extra headroom above `MAX_NODES` for the outer `Match` and word-wrap guards.
pub(crate) const PIKE_MAX_OPS: u64 = MAX_NODES + 8;

/// Runtime PikeVM bytecode ceiling (`2M` ops, supporting `x{1000}{1000}` and `(x{1000}){1000}`).
pub(crate) const PIKE_RUNTIME_MAX_OPS: u64 = 2097152;

/// Stack marker distinguishing a deferred `Save` undo record from a bytecode PC.
pub(crate) const PIKE_UNDO_TAG: u32 = 0xffff_ffff;

/// Sentinel `SaveNode` index for an empty persistent capture chain.
pub(crate) const PIKE_CAP_NONE: u32 = 0xffff_ffff;

/// Initial `SaveNode` arena length threshold before compacting live capture chains.
pub(crate) const PIKE_SAVE_INIT_LIMIT: u64 = 8192;

/// One persistent capture-slot write in `PikeWork.saves` (16 bytes, `prev < idx` or `PIKE_CAP_NONE`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct SaveNode {
pub(crate) prev: u32,
pub(crate) slot: u32,
pub(crate) val: u64,
}

/// A counted transition or Pike bytecode without the scalar `Alphabet`, shared by `Pike` and `Matcher`.
#[derive(Clone, Debug)]
pub(crate) struct PikeProg {
pub(crate) run: Option<CountedRun>,
pub(crate) ops: Vec<PikeOp>,
pub(crate) byte_sets: Vec<ByteMask256>,
pub(crate) raw_not_sets: Vec<Set>,
pub(crate) raw_bytes: bool,
/// Empty matches step one byte for raw atoms, a byte-mode haystack, or `byte_empty_wb`.
/// A large Unicode alphabet can use byte instructions without changing this policy.
pub(crate) byte_mode: bool,
/// True when an unanchored nullable pattern contains a built-in ASCII `\B`, `\b{start-half}`,
/// or `\b{end-half}` that can match empty at an interior UTF-8 continuation byte.
pub(crate) byte_empty_wb: bool,
pub(crate) min_bytes: u64,
pub(crate) start: u32,
pub(crate) eof_cls: u64,
pub(crate) all_mask: u64,
pub(crate) anchored: bool,
pub(crate) captures: u64,
pub(crate) names: Vec<Str>,
pub(crate) has_names: bool,
pub(crate) lead: LeadSkip,
pub(crate) lead_lit: Str,
pub(crate) skip: SkipKind,
pub(crate) inner: InnerSkip,
pub(crate) rev_inner: Option<Dfa>,
pub(crate) teddy: Option<Teddy>,
pub(crate) teddy_full: bool,
pub(crate) longest: bool,
pub(crate) raw_ill: bool,
pub(crate) accel_pc: u32,
pub(crate) accel_kind: u8,
pub(crate) accel_len: u8,
pub(crate) accel_sole_line: bool,
pub(crate) accel_lit: [u8; 16],
}

/// Standalone linear-time `O(m * n)` PikeVM engine bundled with its scalar `Alphabet`.
#[derive(Clone, Debug)]
pub struct Pike {
pub(crate) prog: PikeProg,
pub(crate) alphabet: Alphabet,
}

/// Reusable scratch buffers for zero-allocation warm PikeVM execution.
#[derive(Clone, Debug)]
pub struct PikeWork {
pub(crate) raw_cur_pc: Vec<u32>,
pub(crate) raw_cur_cap: Vec<u64>,
pub(crate) raw_nxt_pc: Vec<u32>,
pub(crate) raw_nxt_cap: Vec<u64>,
pub(crate) saves: Vec<SaveNode>,
pub(crate) gc_mark: Vec<u8>,
pub(crate) gc_remap: Vec<u32>,
pub(crate) save_limit: u64,
pub(crate) best_cap: u32,
pub(crate) best_end: u64,
pub(crate) seen: Vec<u32>,
pub(crate) nxt_seen: Vec<u32>,
pub(crate) gen_: u32,
pub(crate) nxt_gen: u32,
pub(crate) stack_pc: Vec<u32>,
pub(crate) undo_slot: Vec<u16>,
pub(crate) scratch: Vec<u64>,
pub(crate) best_slots: Vec<u64>,
}

/// Inline slot capacity inside `Captures` (group 0 + up to 7 explicit groups without heap alloc).
pub(crate) const CAP_INLINE_SLOTS: u64 = 16;

/// Captured byte spans of one match (`0` = full match, `1..=captures` = explicit groups).
/// Patterns with up to 7 explicit groups store slots inline with zero heap allocation per match.
#[derive(Clone, Debug)]
pub struct Captures {
pub(crate) nslots: u64,
pub(crate) inline_slots: [u64; 16],
pub(crate) extra: Vec<u64>,
pub(crate) names: Vec<Str>,
}

/// Empty placeholder `PikeProg` used while building intermediate `Matcher` tables.
pub(crate) fn empty_pike_prog() -> PikeProg {
PikeProg { ops: Vec::new(), byte_sets: Vec::new(), raw_not_sets: Vec::new(), raw_bytes: false, byte_mode: false, min_bytes: 0, start: 0, eof_cls: 0, all_mask: 0, anchored: false, captures: 0, names: Vec::new(), has_names: false, lead: LeadSkip::None, lead_lit: Str::new(), skip: SkipKind::None, inner: InnerSkip::None, teddy: None, teddy_full: false, run: None, byte_empty_wb: false, rev_inner: None, longest: false, raw_ill: false, accel_pc: 0xffff_ffff, accel_kind: 0, accel_len: 0, accel_sole_line: false, accel_lit: [0u8; 16] }
}

/// Parse `text` against pinned `u` and compile a standalone linear-time `Pike` engine.
pub fn pike(text: &str, u: &Unicode) -> Result<Pike, Refused> {
pike_from_parsed(&parse(text, u)?)
}

/// Parse `text` against builtin UCD 16.0.0 tables and compile a standalone linear-time `Pike` engine.
pub fn pike_unicode(text: &str) -> Result<Pike, Refused> {
pike_from_parsed(&parse_unicode(text)?)
}

/// Compile an already-parsed `Parsed` tree into a standalone linear-time `Pike` engine.
pub fn pike_from_parsed(parsed: &Parsed) -> Result<Pike, Refused> {
let plan: PrefilterPlan = extract_prefilter_plan(parsed);
let tex: TeddyExtract = extract_teddy(parsed, false, !matches!(plan.inner, InnerSkip::None));
if !parsed.raw_bytes {
let words = pat_sig_words(parsed.sets.len() as u64);
let mut sig: Vec<u64> = vec![0; words as usize];
let split = pat_partition_mode(&parsed.sets, &mut sig, words, parsed.raw_ill);
let pieces = pat_compact(&(if parsed.raw_ill {
split
} else {
pat_coalesce_surrogates(split)
}), &mut sig, words);
let count = sig.len() as u64 / words;
if count + 1 <= PAT_CLASSES {
let masks = pat_masks(&sig, words, parsed.sets.len() as u64);
let mut prog = match counted_program(parsed, &masks) {
Some(run) => run,
None => pike_compile_prog_with_cap(parsed, &masks, count, 0, false, false, plan.inner, tex.teddy, tex.full, PIKE_RUNTIME_MAX_OPS)?,
};
let alphabet: Alphabet = pat_alphabet_mode(&pieces, parsed.raw_ill);
if matches!(prog.run, None) {
pike_init_accel(&mut prog, &alphabet);
}
return Ok(Pike { prog, alphabet });
}
if !parsed.builtin {
return Err(Refused { from: 0, to: parsed.text_len, why: Str::lit("the pattern names more classes than one mask holds") });
}
}
let prog = pike_compile_raw_prog(parsed, false, false, plan.inner, tex.teddy, tex.full, PIKE_RUNTIME_MAX_OPS)?;
let pieces = vec![Piece { lo: 0, hi: PAT_SCALARS, class: 0 }];
Ok(Pike { prog, alphabet: pat_alphabet_mode(&pieces, parsed.raw_ill) })
}

/// Empty reusable `PikeWork` (zero heap allocations; grows lazily in `pike_ensure_work`).
pub(crate) fn pike_work_empty() -> PikeWork {
PikeWork { raw_cur_pc: Vec::new(), raw_cur_cap: Vec::new(), raw_nxt_pc: Vec::new(), raw_nxt_cap: Vec::new(), saves: Vec::new(), gc_mark: Vec::new(), gc_remap: Vec::new(), save_limit: PIKE_SAVE_INIT_LIMIT, best_cap: PIKE_CAP_NONE, best_end: PIKE_UNSET, seen: Vec::new(), nxt_seen: Vec::new(), gen_: 0, nxt_gen: 0, stack_pc: Vec::new(), undo_slot: Vec::new(), scratch: Vec::new(), best_slots: Vec::new() }
}

/// Allocate reusable `PikeWork` sized for `prog`.
pub(crate) fn pike_work_for(prog: &PikeProg) -> PikeWork {
let nops: u64 = prog.ops.len() as u64;
let nslots: u64 = (prog.captures + 1) * 2;
PikeWork { raw_cur_pc: Vec::new(), raw_cur_cap: Vec::new(), raw_nxt_pc: Vec::new(), raw_nxt_cap: Vec::new(), saves: Vec::new(), gc_mark: Vec::new(), gc_remap: Vec::new(), save_limit: PIKE_SAVE_INIT_LIMIT, best_cap: PIKE_CAP_NONE, best_end: PIKE_UNSET, seen: vec![0; nops as usize], nxt_seen: vec![0; nops as usize], gen_: 0, nxt_gen: 0, stack_pc: Vec::new(), undo_slot: Vec::new(), scratch: Vec::new(), best_slots: vec![PIKE_UNSET; nslots as usize] }
}

impl Pike {
/// Allocate reusable `PikeWork` scratch space for `p` (zero allocations on warm reuse).
pub fn work(&self) -> PikeWork {
pike_work_for(&self.prog)
}
}

#[inline]
pub(crate) fn cap_slot(c: &Captures, idx: u64) -> u64 {
if c.nslots <= CAP_INLINE_SLOTS {
c.inline_slots[idx as usize]
} else {
c.extra[idx as usize]
}
}

impl Captures {
/// Single-span `Captures` binding group `0` (`$0`, `${0}`, `$00`, `${00}`) to `lo..hi` without heap allocation.
pub fn span(lo: u64, hi: u64) -> Captures {
let mut inline_slots: [u64; 16] = [PIKE_UNSET; 16];
inline_slots[0] = lo;
inline_slots[1] = hi;
Captures { nslots: 2, inline_slots, extra: Vec::new(), names: Vec::new() }
}
}

impl Captures {
/// Number of capture slots including group 0 (the entire match): `1 + explicit_captures`.
#[inline]
pub fn len(&self) -> u64 {
self.nslots / 2
}
}

impl Captures {
/// Half-open byte `Span` of capture group `idx` (`0` = full match), or `None` if unmatched.
#[inline]
pub fn get(&self, idx: u64) -> Option<Span> {
if idx >= self.nslots / 2 {
return None;
}
let base: u64 = idx * 2;
let lo: u64 = cap_slot(self, base);
let hi: u64 = cap_slot(self, base + 1);
if lo == PIKE_UNSET || hi == PIKE_UNSET || lo > hi {
None
} else {
Some(Span { lo, hi })
}
}
}

impl Captures {
/// Half-open `(lo, hi)` byte bounds of capture group `idx`, or `None` if unmatched.
pub fn group(&self, idx: u64) -> Option<(u64, u64)> {
match self.get(idx) {
Some(sp) => Some((sp.lo, sp.hi)),
None => None,
}
}
}

impl Captures {
/// Half-open byte `Span` of named capture group `name`, or `None` if unknown or unmatched.
pub fn name(&self, name: &str) -> Option<Span> {
match pike_name_index(&self.names, name) {
Some(idx) => self.get(idx),
None => None,
}
}
}

impl Captures {
/// Half-open `(lo, hi)` byte bounds of named capture group `name`, or `None` if unknown or unmatched.
pub fn named(&self, name: &str) -> Option<(u64, u64)> {
match self.name(name) {
Some(sp) => Some((sp.lo, sp.hi)),
None => None,
}
}
}

impl Captures {
/// Substring of `hay` matched by capture group `idx`, or `None` if unmatched or out of bounds.
pub fn text(&self, hay: &str, idx: u64) -> Option<Str> {
match self.get(idx) {
// A byte-mode match may split a scalar (`--no-unicode .` on `é`), so the slice is read
// as bytes and repaired lossily rather than trapping on the UTF-8 boundary check.
Some(sp) => if sp.hi <= hay.len() as u64 && sp.lo <= sp.hi {
let bytes = hay.as_bytes();
Some(rt::text::from_utf8_lossy(&bytes[sp.lo as usize..sp.hi as usize]))
} else {
None
},
None => None,
}
}
}

/// First leftmost-first match of `p` in `s`, returning all capture group spans.
pub fn captures(p: &Pike, w: &mut PikeWork, s: &str) -> Option<Captures> {
pike_captures_bytes(&p.prog, &p.alphabet, w, s.as_bytes(), 0)
}

/// First leftmost-first match of `p` in raw bytes `d` at or after `from`, returning captures.
pub fn captures_bytes(p: &Pike, w: &mut PikeWork, d: &[u8], from: u64) -> Option<Captures> {
pike_captures_bytes(&p.prog, &p.alphabet, w, d, from)
}

/// Leftmost-first captures of `p` matching the exact half-open byte `span` in `d`,
/// evaluating anchors and word boundaries against the full `d`. Returns `.None` when
/// `span.lo > span.hi`, `span.hi > d.len()`, `span` splits a UTF-8 scalar in scalar mode,
/// or `p` does not match `span.lo..span.hi`.
pub fn captures_bytes_span(p: &Pike, w: &mut PikeWork, d: &[u8], span: Span) -> Option<Captures> {
pike_captures_span(&p.prog, &p.alphabet, w, d, span)
}

/// Every non-overlapping leftmost-first match of `p` in raw bytes `d`, returning captures.
pub fn captures_all_bytes(p: &Pike, w: &mut PikeWork, d: &[u8]) -> Vec<Captures> {
pike_prog_captures_all(&p.prog, &p.alphabet, w, d, false)
}

/// Every non-overlapping leftmost-first `Captures` of `m` in raw bytes `d`, suppressing empty
/// matches adjacent to the end of the previous non-empty match and stepping past UTF-8 scalars.
pub fn pike_captures_all_bytes(m: &Matcher, d: &[u8]) -> Vec<Captures> {
if (d.len() as u64) < m.prog.min_bytes {
return Vec::new();
}
let mut w: PikeWork = pike_work_empty();
pike_prog_captures_all(&m.prog, &m.alphabet, &mut w, d, false)
}

/// Raw-byte twin of `pike_captures_all_bytes` for `rg`-compatible searchers: empty matches step
/// one byte and never snap to a scalar boundary.
pub fn pike_captures_all_bytes_raw(m: &Matcher, d: &[u8]) -> Vec<Captures> {
if (d.len() as u64) < m.prog.min_bytes {
return Vec::new();
}
let mut w: PikeWork = pike_work_empty();
pike_prog_captures_all(&m.prog, &m.alphabet, &mut w, d, true)
}

/// Every non-overlapping leftmost-first match `Span` of `m` in raw bytes `d`, suppressing empty
/// matches adjacent to the end of the previous non-empty match and stepping past UTF-8 scalars.
pub fn pike_find_all_bytes(m: &Matcher, d: &[u8]) -> Vec<Span> {
if (d.len() as u64) < m.prog.min_bytes {
return Vec::new();
}
let mut w: PikeWork = pike_work_empty();
pike_find_all_first(&m.prog, &m.alphabet, &mut w, d, false)
}

/// Raw-byte twin of `pike_find_all_bytes` for `rg`-compatible searchers: empty matches step one
/// byte and never snap to a scalar boundary.
pub fn pike_find_all_bytes_raw(m: &Matcher, d: &[u8]) -> Vec<Span> {
if (d.len() as u64) < m.prog.min_bytes {
return Vec::new();
}
let mut w: PikeWork = pike_work_empty();
pike_find_all_first(&m.prog, &m.alphabet, &mut w, d, true)
}

/// First leftmost-first match `Span` of `p` in raw bytes `d` at or after `from`.
pub fn find_first_bytes(p: &Pike, w: &mut PikeWork, d: &[u8], from: u64) -> Option<Span> {
pike_find_first_bytes(&p.prog, &p.alphabet, w, d, from)
}

/// Every non-overlapping leftmost-first match `Span` of `p` in raw bytes `d`.
pub fn find_all_first_bytes(p: &Pike, w: &mut PikeWork, d: &[u8]) -> Vec<Span> {
pike_find_all_first(&p.prog, &p.alphabet, w, d, false)
}
