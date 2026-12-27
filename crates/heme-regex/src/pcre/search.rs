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
let pm: PcrePosMasks = m.plan.pos_masks;
let covers: bool = m.lit_covers_masks;
let skip_pc: u32 = m.lit_skip_pc;
let skip_b: u64 = m.lit_skip_bytes;
loop {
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
PcreStartScan::None => {},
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

/// Earliest occurrence `>= from` of `lit` in `d`, charging scanned probe bytes and each literal
/// comparison against `work` / `limit` with zero allocations.
pub(crate) fn pcre_lit_find_budgeted(lit: &PcreLitSpec, d: &[u8], from: u64, work: &mut u64, limit: u64) -> ScanStep {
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
pcre_ensure_slots(m, sc);
sc.search_start = from;
sc.trail.clear();
sc.choices.clear();
let has_state: bool = m.active_captures > 0 || m.loop_slots > 0;
if has_state {
pcre_reset_slots(sc);
}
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
return pcre_search_anchor(m, hay, pos, sc);
}
let min_m: u64 = m.plan.min_match_bytes;
let smask: ByteMask = m.plan.start_mask;
let pm: PcrePosMasks = m.plan.pos_masks;
let covers: bool = m.lit_covers_masks;
let skip_pc: u32 = m.lit_skip_pc;
let skip_b: u64 = m.lit_skip_bytes;
let mut skip_checked: u64 = 0;
loop {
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
PcreStartScan::None => {},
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
if quick_ok {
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
