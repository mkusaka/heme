//! `pkg/regex/pcre/search.blood`.
use crate::*;

/// An explicit byte probe can find an empty match inside a scalar (rg -P).
/// Align consuming starts and inferred lookbehind floors, never the offset tested by \G.
#[inline]
pub(crate) fn pcre_first_pos(m: &PcreMatcher, hay: &[u8], from: u64) -> u64 {
let pos = if from < m.plan.min_behind_bytes {
m.plan.min_behind_bytes
} else {
from
};
if !m.unicode || pos >= hay.len() as u64 {
return pos;
}
if pos == from && m.plan.min_match_bytes == 0 {
return from;
}
align_utf8_ceil(hay, pos)
}

#[inline]
pub(crate) fn pcre_step(m: &PcreMatcher, hay: &[u8], pos: u64) -> u64 {
if !m.unicode || hay[pos as usize] < 128 {
return pos + 1;
}
let w = match_utf8(hay, pos);
pos + (if w > 0 {
w
} else {
1
})
}

/// Result of a scratch-free straight-line search.
#[derive(Clone, Copy, Debug)]
pub(crate) enum LinearSearch {
Hit(Span),
Miss,
OverBudget,
}

/// The candidate starts a literal hit at `k` opens: the maximal `X+` run ending at the literal,
/// or the `X` run before an optional `Y*` gap. Windows of different literal hits never overlap
/// (the literal's first byte is ASCII and outside both `X` and `Y`), so no start is tried twice
/// and no watermark is needed.
pub(crate) fn pcre_anchor_window(m: &PcreMatcher, hay: &[u8], k: u64, start_floor: u64) -> Option<Span> {
if k == 0 {
return None;
}
let x_set = &m.sets[m.plan.anchor.x_set as u64 as usize];
let mut w_lo: u64 = 0;
let mut w_hi: u64 = 0;
if pcre_set_prev_unit(x_set, hay, k) > 0 {
w_lo = pcre_run_start(x_set, hay, k);
w_hi = k;
} else if m.plan.anchor.has_gap {
let y_set = &m.sets[m.plan.anchor.gap_set as u64 as usize];
if pcre_set_prev_unit(y_set, hay, k) == 0 {
return None;
}
let g: u64 = pcre_gap_start(y_set, hay, k, u64::MAX);
if g == 0 || pcre_set_prev_unit(x_set, hay, g) == 0 {
return None;
}
w_lo = pcre_run_start(x_set, hay, g);
w_hi = g;
} else {
return None;
}
let lo: u64 = w_lo.max(start_floor);
if lo >= w_hi {
return None;
}
Some(Span { lo, hi: w_hi })
}

/// The run-end skip: a start that failed inside a maximal `X+` run can only retry shorter runs
/// ending inside that same run, so when the run's end is followed by no byte the required atom
/// can start with, every later start inside the run fails the same way and the whole run is
/// skipped. `Some(e)` with `e == hay.len` means the run reaches EOF, where the atom that needs a
/// byte after it cannot match at all.
///
/// When the run end *does* hold a byte the required atom can start with, the run gives no skip,
/// and `skip_checked` records that end: `pcre_run_end` answers the same `e` for every start inside
/// one run, so a start below the watermark is already known to offer no skip and never rescans the
/// run. That keeps the whole search at `O(hay.len)` for shapes like `[aA]{2}[cd][yz]`, whose
/// `follow_mask` (`[cd]`) admits the byte after a megabyte-long run.
pub(crate) fn pcre_run_skip(m: &PcreMatcher, hay: &[u8], pos: u64, skip_checked: &mut u64) -> Option<u64> {
if !m.plan.anchor.ok || !m.plan.anchor.run_skip_ok {
return None;
}
if pos < *skip_checked {
return None;
}
let xs = &m.sets[m.plan.anchor.x_set as u64 as usize];
if pcre_set_unit(xs, hay, pos) == 0 {
return None;
}
let e: u64 = pcre_run_end(xs, hay, pos);
if e < hay.len() as u64 && m.plan.anchor.follow_mask.allows(hay[e as usize]) {
*skip_checked = e;
return None;
}
Some(e)
}

/// Stateless straight-line `O(n)` execution for `m.is_linear == true`. `work` is the search's
/// running count of executed instructions and scanned units and `limit` its ceiling: one start
/// offset costs `O(n)` here, so only that register budget stops the `O(n²)` sum over every start
/// offset (`\w+!$` over a long run, or `a++b++c` where every `b` lands inside `follow_mask`).
pub(crate) fn pcre_run_linear(ops: &[PcreOp], sets: &[PcreSet], lits: &[u8], hay: &[u8], entry_pc: u32, start_pos: u64, search_start: u64, work: &mut u64, limit: u64) -> ScanStep {
let mut pc: u64 = entry_pc as u64;
let mut pos: u64 = start_pos;
loop {
*work += 1;
if *work >= limit {
return ScanStep::OverBudget;
}
match ops[pc as usize] {
PcreOp::Byte(b) => {
if pos >= hay.len() as u64 || hay[pos as usize] != b {
return ScanStep::Miss;
}
pos += 1;
pc += 1;
},
PcreOp::Bytes { off, len } => {
let o: u64 = off as u64;
let l: u64 = len as u64;
if !pcre_exact_holds(hay, pos, &lits[o as usize..(o + l) as usize]) {
return ScanStep::Miss;
}
pos += l;
pc += 1;
},
PcreOp::Char(ch) => {
let (sc_val, w): (u64, u64) = pcre_decode_utf8(hay, pos);
if w == 0 || sc_val != ch as u64 {
return ScanStep::Miss;
}
pos += w;
pc += 1;
},
PcreOp::Set(id) => {
let w: u64 = pcre_set_unit(&sets[id as u64 as usize], hay, pos);
if w == 0 {
return ScanStep::Miss;
}
pos += w;
pc += 1;
},
PcreOp::RepSet { set_id, min, max, .. } => {
let set = &sets[set_id as u64 as usize];
let min_u: u64 = min as u64;
let max_u: u64 = if max == u32::MAX {
u64::MAX
} else {
max as u64
};
let mut matched: u64 = 0;
while matched < max_u && pos < hay.len() as u64 {
let w: u64 = pcre_set_unit(set, hay, pos);
if w == 0 {
break;
}
pos += w;
matched += 1;
}
*work += matched;
if *work >= limit {
return ScanStep::OverBudget;
}
if matched < min_u {
return ScanStep::Miss;
}
pc += 1;
},
PcreOp::RepBytes { off, len, min, max, .. } => {
let o: u64 = off as u64;
let l: u64 = len as u64;
let pat_sl = &lits[o as usize..(o + l) as usize];
let min_u: u64 = min as u64;
let max_u: u64 = if max == u32::MAX {
u64::MAX
} else {
max as u64
};
let mut matched: u64 = 0;
while matched < max_u && pcre_exact_holds(hay, pos, pat_sl) {
pos += l;
matched += 1;
}
*work += matched;
if *work >= limit {
return ScanStep::OverBudget;
}
if matched < min_u {
return ScanStep::Miss;
}
pc += 1;
},
PcreOp::Anchor(kind) => {
if !pcre_check_anchor(kind, hay, pos, search_start) {
return ScanStep::Miss;
}
pc += 1;
},
PcreOp::WordBound { set_id, negate } => {
if !pcre_check_word_bound(&sets[set_id as u64 as usize], negate, hay, pos) {
return ScanStep::Miss;
}
pc += 1;
},
PcreOp::LookAheadLit { off, len, positive } => {
let o: u64 = off as u64;
let l: u64 = len as u64;
if pcre_exact_holds(hay, pos, &lits[o as usize..(o + l) as usize]) != positive {
return ScanStep::Miss;
}
pc += 1;
},
PcreOp::LookBehindLit { off, len, positive } => {
let o: u64 = off as u64;
let l: u64 = len as u64;
let hit: bool = pos >= l && pcre_exact_holds(hay, pos - l, &lits[o as usize..(o + l) as usize]);
if hit != positive {
return ScanStep::Miss;
}
pc += 1;
},
PcreOp::LookAheadSet { set_id, positive } => {
let hit: bool = pcre_set_unit(&sets[set_id as u64 as usize], hay, pos) > 0;
if hit != positive {
return ScanStep::Miss;
}
pc += 1;
},
PcreOp::LookBehindSet { set_id, positive } => {
let hit: bool = pcre_set_prev_unit(&sets[set_id as u64 as usize], hay, pos) > 0;
if hit != positive {
return ScanStep::Miss;
}
pc += 1;
},
PcreOp::Match => return ScanStep::Hit(pos),
// `\X` makes `m.is_linear` false, so this straight-line VM never sees one; every other
// instruction (splits, saves, backreferences, sub-programs) belongs to the budgeted VM.
_ => return ScanStep::Miss,
}
}
}

/// Scratch-free search for `m.is_linear == true`: the leftmost-first span, a clean miss, or
/// `OverBudget` once the register work counter spends the search-wide instruction ceiling.
///
/// Three things keep the `O(n)` cost of one start offset from summing into `O(n²)`: a literal
/// anchor dispatches to `pcre_search_linear_anchor` so only the windows before literal hits are
/// tried, `pcre_run_skip` jumps a failed maximal `X+` run that cannot be followed by the next
/// atom, and the register work ceiling still bounds whatever remains quadratic (`\w+!$` over a long
/// run, or `a++b++c` where every `b` lands inside `follow_mask`). Skipping a run whose end *does*
/// admit the next atom would need proof that no capture or lookbehind can depend on where inside
/// the run the match started, so that stays a budget problem and never a guess.
pub(crate) fn pcre_search_linear(m: &PcreMatcher, hay: &[u8], from: u64) -> LinearSearch {
let mut ist: PcreInnerState = pcre_inner_state_new();
pcre_search_linear_state(m, hay, from, &mut ist)
}

/// Same as `pcre_search_linear`, reusing `ist` across non-decreasing `from` on one `hay`.
pub(crate) fn pcre_search_linear_state(m: &PcreMatcher, hay: &[u8], from: u64, ist: &mut PcreInnerState) -> LinearSearch {
if (hay.len() as u64) < m.plan.min_line_bytes {
return LinearSearch::Miss;
}
let mut pos = pcre_first_pos(m, hay, from);
if pos > hay.len() as u64 {
return LinearSearch::Miss;
}
let ops = &m.ops[..];
let sets = &m.sets[..];
let lits = &m.lit_pool[..];
let limit: u64 = pcre_search_insn_ceiling(hay.len() as u64, m.ops.len() as u64);
let mut work: u64 = 0;
let mut skip_checked: u64 = 0;
if m.anchored {
if pos > 0 || (hay.len() as u64) < m.plan.min_match_bytes {
return LinearSearch::Miss;
}
if pos < hay.len() as u64 && !m.plan.start_mask.allows(hay[pos as usize]) {
return LinearSearch::Miss;
}
if !pcre_pos_masks_ok(m.plan.pos_masks, hay, 0) {
return LinearSearch::Miss;
}
let out: ScanStep = pcre_run_linear(ops, sets, lits, hay, 0, 0, from, &mut work, limit);
if matches!(out, ScanStep::OverBudget) {
return LinearSearch::OverBudget;
}
if let ScanStep::Hit(end) = out {
return LinearSearch::Hit(Span { lo: 0, hi: end });
}
return LinearSearch::Miss;
}
if m.anchored_search {
if pos != from || hay.len() as u64 - pos < m.plan.min_match_bytes {
return LinearSearch::Miss;
}
if pos < hay.len() as u64 && !m.plan.start_mask.allows(hay[pos as usize]) {
return LinearSearch::Miss;
}
if !pcre_pos_masks_ok(m.plan.pos_masks, hay, pos) {
return LinearSearch::Miss;
}
let out: ScanStep = pcre_run_linear(ops, sets, lits, hay, 0, pos, from, &mut work, limit);
if matches!(out, ScanStep::OverBudget) {
return LinearSearch::OverBudget;
}
if let ScanStep::Hit(end) = out {
return LinearSearch::Hit(Span { lo: pos, hi: end });
}
return LinearSearch::Miss;
}
if m.plan.anchor.ok && m.plan.anchor.use_lit {
return pcre_search_linear_anchor(m, hay, pos);
}
let min_m: u64 = m.plan.min_match_bytes;
let smask: ByteMask = m.plan.start_mask;
let pforbid: ByteMask = m.plan.prev_forbid;
let has_pforbid: bool = !mask_is_empty(pforbid);
let pm: PcrePosMasks = m.plan.pos_masks;
let covers: bool = m.lit_covers_masks;
let skip_pc: u32 = m.lit_skip_pc;
let skip_b: u64 = m.lit_skip_bytes;
let (use_inner, in_min, in_max): (bool, u64, u64) = pcre_inner_gate(&m.plan);
let mut alt_first: u64 = 0;
loop {
if use_inner {
match pcre_inner_advance(m, hay, pos, from, in_min, in_max, ist, &mut work, limit, &mut alt_first) {
ScanStep::Hit(end) => { pos = end; },
ScanStep::Miss => return LinearSearch::Miss,
ScanStep::OverBudget => return LinearSearch::OverBudget,
}
}
let pos_before: u64 = pos;
match &m.plan.start_scan {
PcreStartScan::Lit { lit, behind_shift } => {
if pos < *behind_shift {
pos = *behind_shift;
}
if pos > hay.len() as u64 {
return LinearSearch::Miss;
}
let hit: u64 = match pcre_lit_find_budgeted(lit, hay, pos - *behind_shift, &mut work, limit) {
ScanStep::Hit(end) => end,
ScanStep::Miss => return LinearSearch::Miss,
ScanStep::OverBudget => return LinearSearch::OverBudget,
};
if hit >= hay.len() as u64 || hit + *behind_shift > hay.len() as u64 {
return LinearSearch::Miss;
}
pos = hit + *behind_shift;
},
PcreStartScan::Skip(kind) => {
let hit: u64 = skip_next(*kind, hay, pos);
if hit >= hay.len() as u64 {
return LinearSearch::Miss;
}
pos = hit;
},
PcreStartScan::WordStart(..) => {
let hit: u64 = pcre_next_word_start(hay, pos);
if hit >= hay.len() as u64 {
return LinearSearch::Miss;
}
pos = hit;
},
PcreStartScan::None => {
if has_pforbid {
pos = pcre_skip_prev_forbid(hay, pos, smask, pforbid);
}
},
}
if use_inner && pos > pos_before && (pos > ist.req_hit || ist.req_hit - pos < in_min) {
continue;
}
if hay.len() as u64 - pos < min_m {
return LinearSearch::Miss;
}
let mut quick_ok: bool = covers;
if !quick_ok {
quick_ok = true;
if pos < hay.len() as u64 && !smask.allows(hay[pos as usize]) {
quick_ok = false;
} else if pm.len > 0 && !pcre_pos_masks_ok(pm, hay, pos) {
quick_ok = false;
}
}
if quick_ok && pos > 0 && pforbid.allows(hay[(pos - 1) as usize]) {
quick_ok = false;
}
if quick_ok {
let out: ScanStep = pcre_run_linear(ops, sets, lits, hay, skip_pc, pos + skip_b, from, &mut work, limit);
if matches!(out, ScanStep::OverBudget) {
return LinearSearch::OverBudget;
}
if let ScanStep::Hit(end) = out {
return LinearSearch::Hit(Span { lo: pos, hi: end });
}
}
if pos >= hay.len() as u64 {
return LinearSearch::Miss;
}
if let Some(skip_to) = pcre_run_skip(m, hay, pos, &mut skip_checked) {
if skip_to >= hay.len() as u64 {
return LinearSearch::Miss;
}
pos = skip_to;
continue;
}
pos = pcre_step(m, hay, pos);
}
}

#[inline]
pub(crate) fn pcre_charge_work(work: &mut u64, limit: u64, cost: u64) -> bool {
if *work >= limit || cost >= limit - *work {
*work = limit;
return false;
}
*work += cost;
true
}

#[inline]
pub(crate) fn pcre_skip_prev_forbid(hay: &[u8], from: u64, smask: ByteMask, pforbid: ByteMask) -> u64 {
let mut p: u64 = from;
let n: u64 = hay.len() as u64;
while p < n && hay[p as usize] < 128 && (!smask.allows(hay[p as usize]) || (p > 0 && pforbid.allows(hay[(p - 1) as usize]))) {
p += 1;
}
p
}

/// Returns `(active, min_before, max_before)` for gating candidate starts with `plan.buf_pf`.
pub(crate) fn pcre_inner_gate(plan: &PcrePlan) -> (bool, u64, u64) {
if let PcreStartScan::Lit { lit, .. } = &plan.start_scan {
if lit.bytes.len() >= 4 {
return (false, 0, u64::MAX);
}
if let PcreBufPf::Lit1 { req, .. } | PcreBufPf::Lit2 { req1: req, .. } = &plan.buf_pf {
if req.bytes.len() <= lit.bytes.len() && req.score >= lit.score {
return (false, 0, u64::MAX);
}
}
}
match &plan.buf_pf {
PcreBufPf::Lit1 { req, .. } | PcreBufPf::Lit2 { req1: req, .. } => {
let ok: bool = req.bytes.len() >= 2;
if req.from_behind {
(ok, 0, u64::MAX)
} else {
(ok, req.min_before, req.max_before)
}
},
PcreBufPf::AltLits { lits, .. } => {
if lits.is_empty() {
return (false, 0, u64::MAX);
}
let mut mn: u64 = u64::MAX;
let mut mx: u64 = 0;
for i in 0..lits.len() as u64 {
if lits[i as usize].from_behind || lits[i as usize].bytes.len() < 2 {
return (false, 0, u64::MAX);
}
if lits[i as usize].min_before < mn {
mn = lits[i as usize].min_before;
}
if lits[i as usize].max_before > mx {
mx = lits[i as usize].max_before;
}
}
(true, mn, mx)
},
PcreBufPf::None | PcreBufPf::StartSkip(_) => (false, 0, u64::MAX),
}
}

/// Optional inner-gate window and disarm thresholds (1/4 of `PCRE_SEARCH_INSN_PER_BYTE`; each
/// single-literal probe gets half so `Lit2` stays `<= 16/B` combined, plus its own
/// `PCRE_GATE_MIN_WORK` floor and one window of up to `PCRE_GATE_WIN * m` work per probe).
pub(crate) const PCRE_GATE_WIN: u64 = 4096;

pub(crate) const PCRE_GATE_MIN_WORK: u64 = 1u64 << 20;

pub(crate) const PCRE_GATE_PER_BYTE: u64 = PCRE_SEARCH_INSN_PER_BYTE / 4;

pub(crate) const PCRE_GATE_LIT_PER_BYTE: u64 = PCRE_GATE_PER_BYTE / 2;

/// Monotonic fold-twin scan cursors indexed by `LongS` (0), `Kelvin` (1), `Both` (2).
/// For non-decreasing outer starts `from`, no twin of slot `i` starts in `from..clean_to[i]`,
/// and bit `i` of `has_mask` marks a twin starting at `clean_to[i]`. Kept at 32 B so
/// `PcreInnerState` fits in 64 B.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PcreTwinCursors {
pub(crate) clean_to: [u64; 3],
pub(crate) has_mask: u8,
}

#[inline]
pub(crate) fn pcre_twin_init() -> PcreTwinCursors {
PcreTwinCursors { clean_to: [0, 0, 0], has_mask: 0 }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PcreInnerState {
pub(crate) req_hit: u64,
pub(crate) gate_work: u64,
pub(crate) gate_base: u64,
pub(crate) tw: PcreTwinCursors,
pub(crate) has_hit: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum PcreWinScan {
/// Earliest possible literal start `pos` (exact hit, twin floor, or conservative stop when
/// `dense`), plus `hold` (the matched offset or twin offset so callers do not rescan before it).
Hit { pos: u64, hold: u64, dense: bool },
Miss,
OverBudget,
}

#[inline]
pub(crate) fn pcre_inner_state_new() -> PcreInnerState {
PcreInnerState { req_hit: 0, gate_work: 0, gate_base: 0, tw: pcre_twin_init(), has_hit: false }
}

#[inline]
pub(crate) fn pcre_gate_dense(gate_work: u64, base: u64, end: u64, per_byte: u64) -> bool {
let span: u64 = if end > base {
end - base
} else {
0
};
gate_work >= PCRE_GATE_MIN_WORK && gate_work > pat_saturating_mul(span, per_byte)
}

#[inline]
pub(crate) fn pcre_inner_floor(hay: &[u8], pos: u64, hit: u64, in_max: u64, unicode: bool) -> u64 {
if in_max < u64::MAX && hit > in_max && hit - in_max > pos {
let floor: u64 = hit - in_max;
if unicode {
align_utf8_floor(hay, pos, floor)
} else {
floor
}
} else {
pos
}
}

#[inline]
pub(crate) fn pcre_twin_slot(twins: AcFoldTwins) -> u64 {
match twins {
AcFoldTwins::AsciiOnly | AcFoldTwins::LongS => 0,
AcFoldTwins::Kelvin => 1,
AcFoldTwins::Both => 2,
}
}

/// Probe the earliest twin of `twins` starting in `cur..tw_to`, advancing `tc` monotonically so
/// each byte of `d` is scanned at most once per slot and clamping budgeted scans to `limit - work`.
pub(crate) fn pcre_twin_probe(d: &[u8], cur: u64, tw_to: u64, twins: AcFoldTwins, tc: &mut PcreTwinCursors, mode: PcreTwinMode, work: &mut u64, limit: u64) -> ScanStep {
if matches!(twins, AcFoldTwins::AsciiOnly) {
return ScanStep::Miss;
}
let budgeted: bool = matches!(mode, PcreTwinMode::Budgeted);
let ti: u64 = pcre_twin_slot(twins);
let bit: u8 = 1u8 << ti as u8;
let mut clean: u64 = tc.clean_to[ti as usize];
let mut has_end: bool = (tc.has_mask & bit) != 0;
if clean < cur {
clean = cur;
has_end = false;
tc.clean_to[ti as usize] = cur;
tc.has_mask = tc.has_mask & !bit;
}
if has_end {
return if clean < tw_to {
ScanStep::Hit(clean)
} else {
ScanStep::Miss
};
}
if clean >= tw_to {
return ScanStep::Miss;
}
let cap: u64 = if budgeted {
if *work >= limit {
return ScanStep::OverBudget;
}
let rem: u64 = limit - *work;
if tw_to - clean > rem {
clean + rem
} else {
tw_to
}
} else {
tw_to
};
let tw: u64 = pcre_first_twin(d, clean, cap, twins);
if tw < cap {
if budgeted && !pcre_charge_work(work, limit, tw - clean + 1) {
return ScanStep::OverBudget;
}
tc.clean_to[ti as usize] = tw;
tc.has_mask = tc.has_mask | bit;
return ScanStep::Hit(tw);
}
if budgeted {
if cap < tw_to {
tc.clean_to[ti as usize] = cap;
*work = limit;
return ScanStep::OverBudget;
}
if !pcre_charge_work(work, limit, tw_to - clean) {
return ScanStep::OverBudget;
}
}
tc.clean_to[ti as usize] = tw_to;
ScanStep::Miss
}

/// Doubling-window scan for literals with Unicode `s`/`k` fold twins over starts in
/// `from..start_stop` (reading trailing bytes/continuations from `d`). Probes twins before ASCII,
/// clamps ASCII starts to the twin floor, and sets `hold` to the twin offset (or ASCII hit) so
/// callers never rescan bytes before a twin.
pub(crate) fn pcre_lit_find_twin(lit: &PcreLitSpec, d: &[u8], from: u64, start_stop: u64, hold: &mut u64, tc: &mut PcreTwinCursors, mode: PcreTwinMode, work: &mut u64, limit: u64) -> ScanStep {
let budgeted: bool = matches!(mode, PcreTwinMode::Budgeted);
let bv = &lit.bytes[..];
let m: u64 = bv.len() as u64;
let n: u64 = d.len() as u64;
if m == 0 || from >= n || n - from < m || from >= start_stop {
return ScanStep::Miss;
}
let max_start: u64 = n - m + 1;
let end_start: u64 = if start_stop < max_start {
start_stop
} else {
max_start
};
let max_w: u64 = m + lit.twin_extra as u64;
let mut cur: u64 = from;
// Continue at full gate-window size once a prior window warmed this cursor and budget allows.
let clean0: u64 = tc.clean_to[pcre_twin_slot(lit.twins) as usize];
let warm: bool = clean0 > from && clean0 >= PCRE_GATE_WIN && (!budgeted || (limit > *work && limit - *work >= PCRE_GATE_WIN + max_w));
let mut step: u64 = if warm {
PCRE_GATE_WIN
} else {
AC_TWIN_CHUNK_MIN
};
while cur < end_start {
if budgeted && *work >= limit {
return ScanStep::OverBudget;
}
let stop: u64 = if end_start - cur > step {
cur + step
} else {
end_start
};
let tw_to: u64 = if n - stop < max_w {
n
} else {
stop + (max_w - 1)
};
let mut has_cand: bool = false;
let mut tw_pos: u64 = 0;
let mut ascii_stop: u64 = stop;
match pcre_twin_probe(d, cur, tw_to, lit.twins, tc, mode, work, limit) {
ScanStep::Hit(tw) => {
let cand: u64 = pcre_twin_floor(lit, d, cur, tw, stop, mode);
if cand < stop {
if cand == cur {
*hold = tw;
return ScanStep::Hit(cur);
}
has_cand = true;
tw_pos = tw;
ascii_stop = cand;
}
},
ScanStep::Miss => {},
ScanStep::OverBudget => return ScanStep::OverBudget,
}
let fold_end: u64 = ascii_stop + (m - 1);
let hit: u64 = if budgeted {
match pcre_lit_find_budgeted_ascii(lit, &d[..fold_end as usize], cur, work, limit) {
ScanStep::Hit(end) => if end < ascii_stop {
end
} else {
ascii_stop
},
ScanStep::Miss => ascii_stop,
ScanStep::OverBudget => return ScanStep::OverBudget,
}
} else {
let raw: u64 = lead_fold_next(&d[..fold_end as usize], cur, bv, lit.o1, lit.c1, lit.m1, lit.o2, lit.c2, lit.m2, lit.fmask);
if raw < ascii_stop {
raw
} else {
ascii_stop
}
};
if hit < ascii_stop {
*hold = hit;
return ScanStep::Hit(hit);
}
if has_cand {
*hold = tw_pos;
return ScanStep::Hit(ascii_stop);
}
cur = stop;
if step < AC_TWIN_CHUNK_MAX {
step = step * 2;
}
}
ScanStep::Miss
}

/// Budgeted search for `lit` over starts in `from..start_stop`, clamping each scan to `limit - work`.
pub(crate) fn pcre_lit_find_budgeted_until(lit: &PcreLitSpec, d: &[u8], from: u64, start_stop: u64, hold: &mut u64, tc: &mut PcreTwinCursors, work: &mut u64, limit: u64) -> ScanStep {
if !matches!(lit.twins, AcFoldTwins::AsciiOnly) {
return pcre_lit_find_twin(lit, d, from, start_stop, hold, tc, PcreTwinMode::Budgeted, work, limit);
}
let m: u64 = lit.bytes.len() as u64;
let n: u64 = d.len() as u64;
if m == 0 || from >= n || n - from < m || from >= start_stop {
return ScanStep::Miss;
}
let max_start: u64 = n - m + 1;
let es: u64 = if start_stop < max_start {
start_stop
} else {
max_start
};
if *work >= limit {
return ScanStep::OverBudget;
}
let rem: u64 = limit - *work;
let cs: u64 = if es - from > rem {
from + rem
} else {
es
};
let fold_end: u64 = cs + (m - 1);
match pcre_lit_find_budgeted_ascii(lit, &d[..fold_end as usize], from, work, limit) {
ScanStep::Hit(end) => {
*hold = end;
ScanStep::Hit(end)
},
ScanStep::Miss => if cs < es {
*work = limit;
ScanStep::OverBudget
} else {
ScanStep::Miss
},
ScanStep::OverBudget => ScanStep::OverBudget,
}
}

/// Windowed budgeted literal scan shared by `from_behind`, `req`, and `req2`. Stops conservatively
/// with `dense: true` once cumulative `gate_work` exceeds `PCRE_GATE_LIT_PER_BYTE` past `PCRE_GATE_MIN_WORK`.
pub(crate) fn pcre_lit_find_windowed(lit: &PcreLitSpec, d: &[u8], from: u64, base: u64, gate_work: &mut u64, tc: &mut PcreTwinCursors, work: &mut u64, limit: u64) -> PcreWinScan {
let m: u64 = lit.bytes.len() as u64;
let n: u64 = d.len() as u64;
if m == 0 || from >= n || n - from < m {
return PcreWinScan::Miss;
}
let max_start: u64 = n - m + 1;
let mut cur: u64 = from;
while cur < max_start {
let stop: u64 = if max_start - cur > PCRE_GATE_WIN {
cur + PCRE_GATE_WIN
} else {
max_start
};
let w0: u64 = *work;
let mut hold: u64 = 0;
let step: ScanStep = pcre_lit_find_budgeted_until(lit, d, cur, stop, &mut hold, tc, work, limit);
*gate_work = pat_saturating_add(*gate_work, *work - w0);
match step {
ScanStep::Hit(end) => {
return PcreWinScan::Hit { pos: end, hold, dense: pcre_gate_dense(*gate_work, base, end, PCRE_GATE_LIT_PER_BYTE) };
},
ScanStep::Miss => {
if stop < max_start && pcre_gate_dense(*gate_work, base, stop, PCRE_GATE_LIT_PER_BYTE) {
return PcreWinScan::Hit { pos: stop, hold: n, dense: true };
}
},
ScanStep::OverBudget => return PcreWinScan::OverBudget,
}
cur = stop;
}
PcreWinScan::Miss
}

/// Budgeted windowed `AltLits` scan: caps each arm's starts at `best`, shares monotonic twin
/// cursors across arms and calls, clamps each window to `limit - work`, and returns `dense: true`
/// to disarm back to `start_scan` + VM when probe-dense.
pub(crate) fn pcre_alt_lits_next_budgeted(lits: &Vec<PcreLitSpec>, data: &[u8], from: u64, alt_first: &mut u64, st: &mut PcreInnerState, work: &mut u64, limit: u64) -> PcreWinScan {
let n: u64 = data.len() as u64;
let first: u64 = if *alt_first < lits.len() as u64 {
*alt_first
} else {
0
};
let mut cur: u64 = from;
while cur < n {
if *work >= limit {
return PcreWinScan::OverBudget;
}
let rem: u64 = limit - *work;
let win: u64 = if rem < PCRE_GATE_WIN {
rem
} else {
PCRE_GATE_WIN
};
let stop: u64 = if n - cur > win {
cur + win
} else {
n
};
let mut best: u64 = stop;
let mut best_hold: u64 = stop;
for j in 0..lits.len() as u64 {
let i: u64 = if j == 0 {
first
} else if j == first {
0
} else {
j
};
let mut arm_hold: u64 = 0;
let w0: u64 = *work;
match pcre_lit_find_budgeted_until(&lits[i as usize], data, cur, best, &mut arm_hold, &mut st.tw, work, limit) {
ScanStep::Hit(hit) => {
if hit < best {
*alt_first = i;
best = hit;
best_hold = arm_hold;
}
},
ScanStep::Miss => {},
ScanStep::OverBudget => return PcreWinScan::OverBudget,
}
st.gate_work = pat_saturating_add(st.gate_work, *work - w0);
if best == cur {
break;
}
if j + 1 < lits.len() as u64 && pcre_gate_dense(st.gate_work, st.gate_base, best, PCRE_GATE_PER_BYTE) {
return PcreWinScan::Hit { pos: cur, hold: n, dense: true };
}
}
if best < stop {
return PcreWinScan::Hit { pos: best, hold: best_hold, dense: pcre_gate_dense(st.gate_work, st.gate_base, best, PCRE_GATE_PER_BYTE) };
}
if stop < n && pcre_gate_dense(st.gate_work, st.gate_base, stop, PCRE_GATE_PER_BYTE) {
return PcreWinScan::Hit { pos: stop, hold: n, dense: true };
}
cur = stop;
}
PcreWinScan::Miss
}

/// Advance `pos` using `m.plan.buf_pf`, holding `st.req_hit` through any matched literal or twin
/// offset (or `hay.len()` once a probe-dense primary gate disarms). A dense one-shot `req2` stops
/// early without disarming `req1`, and uses fresh twin cursors because `r2_from` may precede `scan_from`.
pub(crate) fn pcre_inner_advance(m: &PcreMatcher, hay: &[u8], pos: u64, from: u64, in_min: u64, in_max: u64, st: &mut PcreInnerState, work: &mut u64, limit: u64, alt_first: &mut u64) -> ScanStep {
if st.has_hit && pos <= st.req_hit && st.req_hit - pos >= in_min {
return ScanStep::Hit(pos);
}
let n: u64 = hay.len() as u64;
let mut jump_hit: u64 = 0;
match &m.plan.buf_pf {
PcreBufPf::Lit1 { req, .. } | PcreBufPf::Lit2 { req1: req, .. } => {
if req.from_behind {
st.has_hit = true;
st.req_hit = n;
if from == 0 {
let mut fb_work: u64 = 0;
let mut fb_tw: PcreTwinCursors = pcre_twin_init();
match pcre_lit_find_windowed(req, hay, 0, 0, &mut fb_work, &mut fb_tw, work, limit) {
PcreWinScan::Hit { .. } => {},
PcreWinScan::Miss => return ScanStep::Miss,
PcreWinScan::OverBudget => return ScanStep::OverBudget,
}
}
return ScanStep::Hit(pos);
}
if pos > n || n - pos < in_min {
return ScanStep::Miss;
}
let scan_from: u64 = pos + in_min;
if !st.has_hit && st.gate_work == 0 {
st.gate_base = scan_from;
}
let (hit, raw_hold, dense): (u64, u64, bool) = match { let base = st.gate_base; pcre_lit_find_windowed(req, hay, scan_from, base, &mut st.gate_work, &mut st.tw, work, limit) } {
PcreWinScan::Hit { pos: h, hold: hd, dense: d } => (h, hd, d),
PcreWinScan::Miss => return ScanStep::Miss,
PcreWinScan::OverBudget => return ScanStep::OverBudget,
};
let hold: u64 = if dense {
n
} else {
raw_hold
};
if !st.has_hit && hold < n {
if let PcreBufPf::Lit2 { req2, .. } = &m.plan.buf_pf {
if !req2.from_behind && req2.bytes.len() >= 2 {
let r2_pos: u64 = pcre_inner_floor(hay, pos, hit, in_max, m.unicode);
if n - r2_pos < req2.min_before || n - r2_pos - req2.min_before < req2.bytes.len() as u64 {
return ScanStep::Miss;
}
let r2_from: u64 = r2_pos + req2.min_before;
let mut r2_work: u64 = 0;
let mut r2_tw: PcreTwinCursors = pcre_twin_init();
match pcre_lit_find_windowed(req2, hay, r2_from, r2_from, &mut r2_work, &mut r2_tw, work, limit) {
PcreWinScan::Hit { .. } => {},
PcreWinScan::Miss => return ScanStep::Miss,
PcreWinScan::OverBudget => return ScanStep::OverBudget,
}
}
}
}
st.has_hit = true;
st.req_hit = hold;
jump_hit = hit;
},
PcreBufPf::AltLits { lits, .. } => {
if pos > n || n - pos < in_min {
return ScanStep::Miss;
}
let scan_from: u64 = pos + in_min;
if !st.has_hit && st.gate_work == 0 {
st.gate_base = scan_from;
}
let (hit, raw_hold, dense): (u64, u64, bool) = match pcre_alt_lits_next_budgeted(lits, hay, scan_from, alt_first, st, work, limit) {
PcreWinScan::Hit { pos: h, hold: hd, dense: d } => (h, hd, d),
PcreWinScan::Miss => return ScanStep::Miss,
PcreWinScan::OverBudget => return ScanStep::OverBudget,
};
st.has_hit = true;
st.req_hit = if dense {
n
} else {
raw_hold
};
jump_hit = hit;
},
PcreBufPf::None | PcreBufPf::StartSkip(_) => return ScanStep::Hit(pos),
}
ScanStep::Hit(pcre_inner_floor(hay, pos, jump_hit, in_max, m.unicode))
}

/// Earliest occurrence `>= from` of `lit` in `d`, charging scanned probe bytes and each literal
/// comparison against `work` / `limit` with zero allocations.
pub(crate) fn pcre_lit_find_budgeted(lit: &PcreLitSpec, d: &[u8], from: u64, work: &mut u64, limit: u64) -> ScanStep {
if matches!(lit.twins, AcFoldTwins::AsciiOnly) {
return pcre_lit_find_budgeted_ascii(lit, d, from, work, limit);
}
let mut hold: u64 = 0;
let mut tw: PcreTwinCursors = pcre_twin_init();
pcre_lit_find_twin(lit, d, from, d.len() as u64, &mut hold, &mut tw, PcreTwinMode::Budgeted, work, limit)
}

pub(crate) fn pcre_lit_find_budgeted_ascii(lit: &PcreLitSpec, d: &[u8], from: u64, work: &mut u64, limit: u64) -> ScanStep {
let bv = &lit.bytes[..];
let m: u64 = bv.len() as u64;
if m == 0 {
if !pcre_charge_work(work, limit, 1) {
return ScanStep::OverBudget;
}
return if from <= d.len() as u64 {
ScanStep::Hit(from)
} else {
ScanStep::Miss
};
}
if from >= d.len() as u64 || d.len() as u64 - from < m {
return ScanStep::Miss;
}
if m == 1 && !lit.any_fold {
let hit: u64 = rt::bytes::find_byte(d, from, d.len() as u64, bv[0]);
let scanned: u64 = if hit < d.len() as u64 {
hit - from + 1
} else {
d.len() as u64 - from
};
if !pcre_charge_work(work, limit, scanned) {
return ScanStep::OverBudget;
}
return if hit < d.len() as u64 {
ScanStep::Hit(hit)
} else {
ScanStep::Miss
};
}
let o1: u64 = if lit.o1 < m {
lit.o1
} else {
0
};
let o2: u64 = if lit.o2 < m {
lit.o2
} else {
o1
};
let c1: u8 = if lit.o1 < m {
lit.c1
} else {
bv[0]
};
let c2: u8 = if lit.o2 < m {
lit.c2
} else {
c1
};
if lit.any_fold {
let m1: u8 = if lit.o1 < m {
lit.m1
} else if (lit.fmask & 1) != 0 {
32
} else {
0
};
let m2: u8 = if lit.o2 < m {
lit.m2
} else {
m1
};
if o1 != o2 {
let starts: u64 = d.len() as u64 - from - m + 1;
let a = &d[(from + o1) as usize..(from + o1 + starts) as usize];
let b = &d[(from + o2) as usize..(from + o2 + starts) as usize];
let mut at: u64 = 0;
while at < starts {
if *work >= limit {
return ScanStep::OverBudget;
}
let rem: u64 = limit - *work;
let stop: u64 = if rem < starts - at {
at + rem
} else {
starts
};
let hit: u64 = pcre_next_pair128_masked(&a[..stop as usize], &b[..stop as usize], at, c1, m1, c2, m2);
if hit >= stop {
if stop < starts {
let _ = pcre_charge_work(work, limit, rem);
return ScanStep::OverBudget;
}
return if pcre_charge_work(work, limit, starts - at) {
ScanStep::Miss
} else {
ScanStep::OverBudget
};
}
if !pcre_charge_work(work, limit, (hit - at) + m) {
return ScanStep::OverBudget;
}
if eq_fold_lit(d, from + hit, bv, lit.fmask) {
return ScanStep::Hit(from + hit);
}
at = hit + 1;
}
return ScanStep::Miss;
}
let f1: bool = m1 != 0;
let last: u64 = d.len() as u64 - m + o1 + 1;
let mut scan: u64 = from + o1;
while scan < last {
if *work >= limit {
return ScanStep::OverBudget;
}
let rem: u64 = limit - *work;
let probe_last: u64 = if rem < last - scan {
scan + rem
} else {
last
};
let hit: u64 = pf_scan_byte(d, scan, probe_last, c1, f1);
if hit >= probe_last {
if probe_last < last {
let _ = pcre_charge_work(work, limit, rem);
return ScanStep::OverBudget;
}
return if pcre_charge_work(work, limit, last - scan) {
ScanStep::Miss
} else {
ScanStep::OverBudget
};
}
if !pcre_charge_work(work, limit, (hit - scan) + m) {
return ScanStep::OverBudget;
}
let cand: u64 = hit - o1;
if (d[(cand + o2) as usize] | m2) == c2 && eq_fold_lit(d, cand, bv, lit.fmask) {
return ScanStep::Hit(cand);
}
scan = hit + 1;
}
return ScanStep::Miss;
}
let starts: u64 = d.len() as u64 - from - m + 1;
let a = &d[(from + o1) as usize..(from + o1 + starts) as usize];
let mut at: u64 = 0;
if starts >= 2048 {
let mut fp: u64 = 0;
while at < starts {
let hit: u64 = pcre_next_byte256(a, at, c1);
if hit >= starts {
return if pcre_charge_work(work, limit, starts - at) {
ScanStep::Miss
} else {
ScanStep::OverBudget
};
}
if !pcre_charge_work(work, limit, (hit - at) + m) {
return ScanStep::OverBudget;
}
if pcre_exact_holds(d, from + hit, bv) {
return ScanStep::Hit(from + hit);
}
fp += 1;
at = hit + 1;
if fp >= 8 && at < fp * 2048 {
break;
}
}
}
if o1 == o2 {
while at < starts {
let hit: u64 = pcre_next_byte256(a, at, c1);
if hit >= starts {
return if pcre_charge_work(work, limit, starts - at) {
ScanStep::Miss
} else {
ScanStep::OverBudget
};
}
if !pcre_charge_work(work, limit, (hit - at) + m) {
return ScanStep::OverBudget;
}
if pcre_exact_holds(d, from + hit, bv) {
return ScanStep::Hit(from + hit);
}
at = hit + 1;
}
return ScanStep::Miss;
}
let b = &d[(from + o2) as usize..(from + o2 + starts) as usize];
while at < starts {
let hit: u64 = pcre_next_pair128(a, b, at, c1, c2);
if hit >= starts {
return if pcre_charge_work(work, limit, starts - at) {
ScanStep::Miss
} else {
ScanStep::OverBudget
};
}
if !pcre_charge_work(work, limit, (hit - at) + m) {
return ScanStep::OverBudget;
}
if pcre_exact_holds(d, from + hit, bv) {
return ScanStep::Hit(from + hit);
}
at = hit + 1;
}
ScanStep::Miss
}

/// Earliest occurrence `>= from` of `lit` in `hay`, charged against `sc.total_insns` and
/// `sc.insn_ceiling`. Marks `sc.budget_hit` when the scan exhausts the search-wide ceiling.
#[inline]
pub(crate) fn pcre_lit_find_scratch(lit: &PcreLitSpec, hay: &[u8], from: u64, sc: &mut PcreScratch) -> ScanStep {
let limit: u64 = sc.insn_ceiling;
let out: ScanStep = pcre_lit_find_budgeted(lit, hay, from, &mut sc.total_insns, limit);
if matches!(out, ScanStep::OverBudget) {
sc.budget_hit = true;
}
out
}

/// Literal-anchored straight-line search: every match of the anchored pattern holds
/// `m.plan.anchor.lit` right after a maximal `X+` run (and optional `Y*` gap), so only starts
/// inside that run before each literal hit are tried.
pub(crate) fn pcre_search_linear_anchor(m: &PcreMatcher, hay: &[u8], from: u64) -> LinearSearch {
let ops = &m.ops[..];
let sets = &m.sets[..];
let lits = &m.lit_pool[..];
let limit: u64 = pcre_search_insn_ceiling(hay.len() as u64, m.ops.len() as u64);
let mut work: u64 = 0;
let mut scan_from: u64 = from;
while scan_from < hay.len() as u64 {
let k: u64 = match pcre_lit_find_budgeted(&m.plan.anchor.lit, hay, scan_from, &mut work, limit) {
ScanStep::Hit(end) => end,
ScanStep::Miss => return LinearSearch::Miss,
ScanStep::OverBudget => return LinearSearch::OverBudget,
};
if let Some(win) = pcre_anchor_window(m, hay, k, from) {
let mut p: u64 = win.lo;
while p < win.hi {
let out: ScanStep = pcre_run_linear(ops, sets, lits, hay, 0, p, from, &mut work, limit);
if matches!(out, ScanStep::OverBudget) {
return LinearSearch::OverBudget;
}
if let ScanStep::Hit(end) = out {
return LinearSearch::Hit(Span { lo: p, hi: end });
}
p = pcre_step(m, hay, p);
}
}
scan_from = k + 1;
}
LinearSearch::Miss
}

/// Reset capture and loop slots to `.None` after an attempt that wrote without trailing.
#[inline]
pub(crate) fn pcre_reset_slots(sc: &mut PcreScratch) {
let nc: u64 = sc.caps.len() as u64;
for i in 0..nc {
sc.caps[i as usize] = None;
}
let no: u64 = sc.open_caps.len() as u64;
for i in 0..no {
sc.open_caps[i as usize] = None;
}
let nl: u64 = sc.loops.len() as u64;
for i in 0..nl {
sc.loops[i as usize] = None;
}
}

/// Literal-anchored start search: every match of the anchored pattern contains the mandatory
/// literal right after a maximal `X+` run (and optional `Y*`), so only starts inside that run
/// before each literal hit are tried. This is exact leftmost-first (literal hits are visited in
/// order and their windows are disjoint) and skips megabytes of runs that are not followed by the
/// literal, turning the quadratic `(\w+) == \1` line scan linear.
pub(crate) fn pcre_search_anchor(m: &PcreMatcher, hay: &[u8], at: u64, sc: &mut PcreScratch) -> bool {
let has_state: bool = m.active_captures > 0 || m.loop_slots > 0;
let start_floor: u64 = if at > m.plan.min_behind_bytes {
at
} else {
m.plan.min_behind_bytes
};
let mut scan_from: u64 = start_floor;
while scan_from < hay.len() as u64 {
let k: u64 = match pcre_lit_find_scratch(&m.plan.anchor.lit, hay, scan_from, sc) {
ScanStep::Hit(end) => end,
ScanStep::Miss => return false,
ScanStep::OverBudget => {
sc.trail.clear();
if has_state {
pcre_reset_slots(sc);
}
return false;
},
};
if let Some(win) = pcre_anchor_window(m, hay, k, start_floor) {
let mut p: u64 = win.lo;
while p < win.hi {
let out: ExecOutcome = pcre_run_sub_scratch(m, hay, 0, p, p, None, sc, 0);
match out {
ExecOutcome::Matched => return true,
ExecOutcome::BudgetExceeded => {
sc.trail.clear();
if has_state {
pcre_reset_slots(sc);
}
sc.budget_hit = true;
return false;
},
ExecOutcome::NoMatch => {
sc.trail.clear();
if has_state {
pcre_reset_slots(sc);
}
},
}
if !pcre_next_attempt(sc) {
return false;
}
p = pcre_step(m, hay, p);
}
}
scan_from = k + 1;
}
false
}

/// Search `hay` from `from` for the first match, writing capture offsets into `sc.caps`.
/// Resets the step and instruction counters per candidate start offset `pos` (matching PCRE2's
/// per-attempt `match_limit`), folds every finished attempt into the search-wide totals, and sets
/// `sc.budget_hit = true` whenever one attempt spends `PCRE_STEP_BUDGET` steps,
/// `PCRE_INSN_BUDGET` instructions or `PCRE_MAX_TRAIL` undo records, or every candidate started
/// so far together spends the cumulative `PCRE_SEARCH_STEP_BUDGET` ceiling.
pub(crate) fn pcre_search_into_scratch(m: &PcreMatcher, hay: &[u8], from: u64, sc: &mut PcreScratch) -> bool {
// A search can start here directly (`find_at`, `captures_at`, `has_multiline_match`), so the
// cumulative ceilings are set from this haystack and program, not from a previous search.
pcre_clear_budget(sc, hay.len() as u64, m.ops.len() as u64);
pcre_search_with_budget(m, hay, from, sc)
}

/// Same as `pcre_search_into_scratch` without resetting the caller's cumulative budget.
pub(crate) fn pcre_search_with_budget(m: &PcreMatcher, hay: &[u8], from: u64, sc: &mut PcreScratch) -> bool {
let mut ist: PcreInnerState = pcre_inner_state_new();
pcre_search_with_budget_state(m, hay, from, sc, &mut ist)
}

/// Same as `pcre_search_with_budget`, reusing `ist` across non-decreasing `from` on one `hay`.
pub(crate) fn pcre_search_with_budget_state(m: &PcreMatcher, hay: &[u8], from: u64, sc: &mut PcreScratch, ist: &mut PcreInnerState) -> bool {
sc.search_start = from;
sc.trail.clear();
sc.choices.clear();
let has_state: bool = m.active_captures > 0 || m.loop_slots > 0;
if (hay.len() as u64) < m.plan.min_line_bytes {
return false;
}
let mut pos = pcre_first_pos(m, hay, from);
if pos > hay.len() as u64 {
return false;
}
if m.anchored {
if pos > 0 || (hay.len() as u64) < m.plan.min_match_bytes {
return false;
}
if pos < hay.len() as u64 && !m.plan.start_mask.allows(hay[pos as usize]) {
return false;
}
if !pcre_pos_masks_ok(m.plan.pos_masks, hay, 0) {
return false;
}
pcre_ensure_slots(m, sc);
if has_state {
pcre_reset_slots(sc);
}
let out: ExecOutcome = pcre_run_sub_scratch(m, hay, 0, 0, 0, None, sc, 0);
if matches!(out, ExecOutcome::BudgetExceeded) {
sc.trail.clear();
if has_state {
pcre_reset_slots(sc);
}
sc.budget_hit = true;
return false;
}
return matches!(out, ExecOutcome::Matched);
}
if m.anchored_search {
if pos != from || hay.len() as u64 - pos < m.plan.min_match_bytes {
return false;
}
if pos < hay.len() as u64 && !m.plan.start_mask.allows(hay[pos as usize]) {
return false;
}
if !pcre_pos_masks_ok(m.plan.pos_masks, hay, pos) {
return false;
}
pcre_ensure_slots(m, sc);
if has_state {
pcre_reset_slots(sc);
}
let out: ExecOutcome = pcre_run_sub_scratch(m, hay, 0, pos, pos, None, sc, 0);
if matches!(out, ExecOutcome::BudgetExceeded) {
sc.trail.clear();
if has_state {
pcre_reset_slots(sc);
}
sc.budget_hit = true;
return false;
}
return matches!(out, ExecOutcome::Matched);
}
if m.plan.anchor.ok && m.plan.anchor.use_lit {
pcre_ensure_slots(m, sc);
if has_state {
pcre_reset_slots(sc);
}
return pcre_search_anchor(m, hay, pos, sc);
}
let min_m: u64 = m.plan.min_match_bytes;
let smask: ByteMask = m.plan.start_mask;
let pforbid: ByteMask = m.plan.prev_forbid;
let has_pforbid: bool = !mask_is_empty(pforbid);
let pm: PcrePosMasks = m.plan.pos_masks;
let covers: bool = m.lit_covers_masks;
let skip_pc: u32 = m.lit_skip_pc;
let skip_b: u64 = m.lit_skip_bytes;
let mut skip_checked: u64 = 0;
let (use_inner, in_min, in_max): (bool, u64, u64) = pcre_inner_gate(&m.plan);
let mut slots_ready: bool = false;
loop {
if use_inner {
let limit: u64 = sc.insn_ceiling;
let mut alt_first: u64 = sc.alt_first;
let step: ScanStep = pcre_inner_advance(m, hay, pos, from, in_min, in_max, ist, &mut sc.total_insns, limit, &mut alt_first);
sc.alt_first = alt_first;
match step {
ScanStep::Hit(end) => { pos = end; },
ScanStep::Miss => return false,
ScanStep::OverBudget => {
sc.budget_hit = true;
sc.trail.clear();
if has_state {
pcre_reset_slots(sc);
}
return false;
},
}
}
let pos_before: u64 = pos;
match &m.plan.start_scan {
PcreStartScan::Lit { lit, behind_shift } => {
if pos < *behind_shift {
pos = *behind_shift;
}
if pos > hay.len() as u64 {
return false;
}
let hit: u64 = match pcre_lit_find_scratch(lit, hay, pos - *behind_shift, sc) {
ScanStep::Hit(end) => end,
ScanStep::Miss => return false,
ScanStep::OverBudget => {
sc.trail.clear();
if has_state {
pcre_reset_slots(sc);
}
return false;
},
};
if hit >= hay.len() as u64 || *behind_shift > hay.len() as u64 - hit {
return false;
}
pos = hit + *behind_shift;
},
PcreStartScan::Skip(kind) => {
let hit: u64 = skip_next(*kind, hay, pos);
if hit >= hay.len() as u64 {
return false;
}
pos = hit;
},
PcreStartScan::WordStart(..) => {
let hit: u64 = pcre_next_word_start(hay, pos);
if hit >= hay.len() as u64 {
return false;
}
pos = hit;
},
PcreStartScan::None => {
if has_pforbid {
pos = pcre_skip_prev_forbid(hay, pos, smask, pforbid);
}
},
}
if use_inner && pos > pos_before && (pos > ist.req_hit || ist.req_hit - pos < in_min) {
continue;
}
if hay.len() as u64 - pos < min_m {
return false;
}
let mut quick_ok: bool = covers;
if !quick_ok {
quick_ok = true;
if pos < hay.len() as u64 && !smask.allows(hay[pos as usize]) {
quick_ok = false;
} else if pm.len > 0 && !pcre_pos_masks_ok(pm, hay, pos) {
quick_ok = false;
}
}
if quick_ok && pos > 0 && pforbid.allows(hay[(pos - 1) as usize]) {
quick_ok = false;
}
if quick_ok {
if !slots_ready {
pcre_ensure_slots(m, sc);
if has_state {
pcre_reset_slots(sc);
}
slots_ready = true;
}
let out: ExecOutcome = pcre_run_sub_scratch(m, hay, skip_pc, pos + skip_b, pos, None, sc, 0);
match out {
ExecOutcome::Matched => return true,
ExecOutcome::BudgetExceeded => {
sc.trail.clear();
if has_state {
pcre_reset_slots(sc);
}
sc.budget_hit = true;
return false;
},
ExecOutcome::NoMatch => {},
}
sc.trail.clear();
if has_state {
pcre_reset_slots(sc);
}
if !pcre_next_attempt(sc) {
return false;
}
}
if pos >= hay.len() as u64 {
return false;
}
if let Some(skip_to) = pcre_run_skip(m, hay, pos, &mut skip_checked) {
if skip_to >= hay.len() as u64 {
return false;
}
pos = skip_to;
continue;
}
pos = pcre_step(m, hay, pos);
}
}
