//! `pkg/regex/pcre/vm.blood`.
use crate::*;

/// Result of running one VM program or lookaround sub-program.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ExecOutcome {
Matched,
NoMatch,
BudgetExceeded,
}

/// Result of one bounded scan: a straight-line `O(n)` run, a `\X` cluster walk or a
/// backreference comparison. Where it ended (`Hit` always advances), that it did not match, or
/// that it spent its work budget.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ScanStep {
Hit(u64),
Miss,
OverBudget,
}

/// Whether the instruction now executing runs inside a live backtracking attempt: a choice was
/// pushed since the attempt began, or it is part of a lookaround sub-program.
#[inline]
pub(crate) fn pcre_in_bt(sc: &PcreScratch, choice_base: u64, depth: u64) -> bool {
sc.choices.len() as u64 > choice_base || depth > 0
}

/// How many units one repetition may scan: all of `max_u` outside a backtracking attempt, and
/// otherwise only what the remaining steps pay for (one step per `PCRE_UNIT_STEP` units).
/// `Option.None` means the step budget is already spent and the attempt must refuse; a cap of `0`
/// is legitimate (`max_u == 0`, as in a lazy `.*?` or `a??`) and must not be read as a refusal.
#[inline]
pub(crate) fn pcre_rep_cap(sc: &PcreScratch, max_u: u64, in_bt: bool) -> Option<u64> {
if !in_bt {
return Some(max_u);
}
if sc.steps >= PCRE_STEP_BUDGET {
return None;
}
let rem_scaled: u64 = (PCRE_STEP_BUDGET - sc.steps) * PCRE_UNIT_STEP;
Some(if max_u < rem_scaled {
max_u
} else {
rem_scaled
})
}

/// Charge `units` scanned repetition units and report whether execution may go on. A live
/// backtracking attempt pays one step per `PCRE_UNIT_STEP` units, and a run its own step cap cut
/// short (`capped`) refuses once no steps are left. A straight run instead pays one instruction
/// per unit against the search-wide `insn_ceiling`, so a multi-start `\w{65534,65535}?x` or
/// `a++(?:b|c)` that never matches cannot rescan billions of units while charging nothing.
#[inline]
pub(crate) fn pcre_charge_units(sc: &mut PcreScratch, units: u64, in_bt: bool, capped: bool) -> bool {
if in_bt {
sc.steps += units >> PCRE_UNIT_SHIFT;
return !(capped && sc.steps >= PCRE_STEP_BUDGET);
}
sc.total_insns += units;
sc.total_insns < sc.insn_ceiling
}

/// Backtrack choice frame. For greedy `RepSet`/`RepBytes`, `back_min` is `.Some(min_pos)` (plain
/// `Split` frames leave it `.None`). When `PCRE_BACK_LAZY` is set in `back_step`, `back_min` is the
/// remaining lazy-repeat budget (`.None` when unbounded).
#[derive(Clone, Copy, Debug)]
pub(crate) struct PcreChoice {
pub(crate) pc: u32,
pub(crate) trail_len: u32,
pub(crate) back_step: u32,
pub(crate) pos: u64,
pub(crate) back_min: Option<u64>,
}

/// Which slot table a trail undo record restores.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PcreTrailKind {
Cap,
OpenCap,
Loop,
}

/// One undo record on the backtracking trail.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PcreTrail {
pub(crate) kind: PcreTrailKind,
pub(crate) slot: u16,
pub(crate) prev: Option<u64>,
}

/// Restore `caps`, `open_caps`, and `loops` by popping trail entries down to `target_len`.
pub(crate) fn pcre_unwind(trail: &mut Vec<PcreTrail>, target_len: u64, caps: &mut Vec<Option<u64>>, open_caps: &mut Vec<Option<u64>>, loops: &mut Vec<Option<u64>>) {
while trail.len() as u64 > target_len {
let t: PcreTrail = match trail.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => break, };
match t.kind {
PcreTrailKind::Cap => {
caps[t.slot as u64 as usize] = t.prev;
},
PcreTrailKind::OpenCap => {
open_caps[t.slot as u64 as usize] = t.prev;
},
PcreTrailKind::Loop => {
loops[t.slot as u64 as usize] = t.prev;
},
}
}
}

/// Push one undo record, or report that the trail is full: an attempt that would grow past
/// `PCRE_MAX_TRAIL` refuses like one that spends `PCRE_STEP_BUDGET`, so a hostile pattern meets a
/// bound instead of exhausting memory.
#[inline]
pub(crate) fn pcre_trail_push(sc: &mut PcreScratch, t: PcreTrail) -> bool {
if sc.trail.len() as u64 >= PCRE_MAX_TRAIL {
return false;
}
sc.trail.push(t);
true
}

/// Evaluate lookaround sub-program `sub` at `pos`, propagating budget exhaustion faithfully.
pub(crate) fn pcre_eval_look_scratch(m: &PcreMatcher, hay: &[u8], sub: PcreSub, pos: u64, sc: &mut PcreScratch, depth: u64) -> ExecOutcome {
if depth >= PCRE_MAX_DEPTH {
return ExecOutcome::NoMatch;
}
match sub.kind {
PcreLookKind::PosAhead | PcreLookKind::NegAhead => {
let mark: u64 = sc.trail.len() as u64;
let res: ExecOutcome = pcre_run_sub_scratch(m, hay, sub.entry, pos, pos, None, sc, depth + 1);
match res {
ExecOutcome::BudgetExceeded => ExecOutcome::BudgetExceeded,
ExecOutcome::Matched => {
if matches!(sub.kind, PcreLookKind::PosAhead) {
ExecOutcome::Matched
} else {
pcre_unwind(&mut sc.trail, mark, &mut sc.caps, &mut sc.open_caps, &mut sc.loops);
ExecOutcome::NoMatch
}
},
ExecOutcome::NoMatch => {
pcre_unwind(&mut sc.trail, mark, &mut sc.caps, &mut sc.open_caps, &mut sc.loops);
if matches!(sub.kind, PcreLookKind::PosAhead) {
ExecOutcome::NoMatch
} else {
ExecOutcome::Matched
}
},
}
},
PcreLookKind::PosBehind | PcreLookKind::NegBehind => {
let is_pos: bool = matches!(sub.kind, PcreLookKind::PosBehind);
if sub.min_width == sub.max_width {
let mut cur: u64 = pos;
let mut ok_back: bool = true;
if sub.byte_units {
// A byte-unit lookbehind of width `w` starts exactly `w` bytes back, so
// `(?-u)(?<=..)a` finds its start in O(1) even when those bytes spell `é`.
if sub.min_width <= pos {
cur = pos - sub.min_width;
} else {
ok_back = false;
}
} else {
for _i in 0..sub.min_width {
if cur > 0 && hay[(cur - 1) as usize] < 128 {
cur -= 1;
} else {
match pcre_prev_scalar(hay, cur) {
Some(prev) => {
cur = prev;
},
None => {
ok_back = false;
break;
},
}
}
}
}
if !ok_back {
return if is_pos {
ExecOutcome::NoMatch
} else {
ExecOutcome::Matched
};
}
let mark: u64 = sc.trail.len() as u64;
let res: ExecOutcome = pcre_run_sub_scratch(m, hay, sub.entry, cur, cur, Some(pos), sc, depth + 1);
return match res {
ExecOutcome::BudgetExceeded => ExecOutcome::BudgetExceeded,
ExecOutcome::Matched => {
if is_pos {
ExecOutcome::Matched
} else {
pcre_unwind(&mut sc.trail, mark, &mut sc.caps, &mut sc.open_caps, &mut sc.loops);
ExecOutcome::NoMatch
}
},
ExecOutcome::NoMatch => {
pcre_unwind(&mut sc.trail, mark, &mut sc.caps, &mut sc.open_caps, &mut sc.loops);
if is_pos {
ExecOutcome::NoMatch
} else {
ExecOutcome::Matched
}
},
};
}
let starts_base: u64 = sc.look_starts.len() as u64;
sc.look_starts.push(pos);
if sub.byte_units {
// Byte units: every byte offset back to `max_width` (bounded by `pos`) is a
// candidate start, whether it sits on a scalar boundary or inside one.
let span: u64 = if sub.max_width > pos {
pos
} else {
sub.max_width
};
let mut w: u64 = 1;
while w <= span {
sc.look_starts.push(pos - w);
w += 1;
}
} else {
let mut cur: u64 = pos;
for _i in 0..sub.max_width {
if cur > 0 && hay[(cur - 1) as usize] < 128 {
cur -= 1;
sc.look_starts.push(cur);
} else {
match pcre_prev_scalar(hay, cur) {
Some(prev) => {
cur = prev;
sc.look_starts.push(cur);
},
None => break,
}
}
}
}
let avail: u64 = (sc.look_starts.len() as u64 - starts_base) - 1;
if avail < sub.min_width {
sc.look_starts.truncate(starts_base as usize);
return if is_pos {
ExecOutcome::NoMatch
} else {
ExecOutcome::Matched
};
}
if sub.arms_len > 0 {
let base_arm: u64 = sub.arms_off as u64;
let n_arms: u64 = sub.arms_len as u64;
for ai in 0..n_arms {
let arm: PcreLookArm = m.look_arms[(base_arm + ai) as usize];
let amin: u64 = arm.min_width as u64;
if avail < amin {
continue;
}
let amax: u64 = arm.max_width as u64;
let mut w: u64 = if avail < amax {
avail
} else {
amax
};
loop {
let start_off: u64 = sc.look_starts[(starts_base + w) as usize];
let mark: u64 = sc.trail.len() as u64;
let res: ExecOutcome = pcre_run_sub_scratch(m, hay, arm.entry, start_off, start_off, Some(pos), sc, depth + 1);
match res {
ExecOutcome::BudgetExceeded => {
sc.look_starts.truncate(starts_base as usize);
return ExecOutcome::BudgetExceeded;
},
ExecOutcome::Matched => {
sc.look_starts.truncate(starts_base as usize);
if is_pos {
return ExecOutcome::Matched;
} else {
pcre_unwind(&mut sc.trail, mark, &mut sc.caps, &mut sc.open_caps, &mut sc.loops);
return ExecOutcome::NoMatch;
}
},
ExecOutcome::NoMatch => {
pcre_unwind(&mut sc.trail, mark, &mut sc.caps, &mut sc.open_caps, &mut sc.loops);
},
}
if w == amin {
break;
}
w -= 1;
}
}
sc.look_starts.truncate(starts_base as usize);
return if is_pos {
ExecOutcome::NoMatch
} else {
ExecOutcome::Matched
};
}
let mut w: u64 = avail;
loop {
let start_off: u64 = sc.look_starts[(starts_base + w) as usize];
let mark: u64 = sc.trail.len() as u64;
let res: ExecOutcome = pcre_run_sub_scratch(m, hay, sub.entry, start_off, start_off, Some(pos), sc, depth + 1);
match res {
ExecOutcome::BudgetExceeded => {
sc.look_starts.truncate(starts_base as usize);
return ExecOutcome::BudgetExceeded;
},
ExecOutcome::Matched => {
sc.look_starts.truncate(starts_base as usize);
if is_pos {
return ExecOutcome::Matched;
} else {
pcre_unwind(&mut sc.trail, mark, &mut sc.caps, &mut sc.open_caps, &mut sc.loops);
return ExecOutcome::NoMatch;
}
},
ExecOutcome::NoMatch => {
pcre_unwind(&mut sc.trail, mark, &mut sc.caps, &mut sc.open_caps, &mut sc.loops);
},
}
if w == sub.min_width {
break;
}
w -= 1;
}
sc.look_starts.truncate(starts_base as usize);
if is_pos {
ExecOutcome::NoMatch
} else {
ExecOutcome::Matched
}
},
}
}

/// Execute bytecode starting at `entry_pc` from byte offset `start_pos`, reusing `sc`.
pub(crate) fn pcre_run_sub_scratch(m: &PcreMatcher, hay: &[u8], entry_pc: u32, start_pos: u64, match_start: u64, target_pos: Option<u64>, sc: &mut PcreScratch, depth: u64) -> ExecOutcome {
if depth == 0 && m.has_reset_start {
sc.caps[0] = Some(match_start);
}
let ops = &m.ops[..];
let sets = &m.sets[..];
let lits = &m.lit_pool[..];
let choice_base: u64 = sc.choices.len() as u64;
let mut pc: u32 = entry_pc;
let mut pos: u64 = start_pos;
loop {
// Every executed instruction costs work, so a pattern cannot spend millions of `Byte`,
// `Save`, `LoopCheck` or assertion ops while charging only its splits.
sc.insns += 1;
if sc.insns >= PCRE_INSN_BUDGET {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
}
let mut ok: bool = true;
match ops[pc as u64 as usize] {
PcreOp::Byte(b) => {
if pos < hay.len() as u64 && hay[pos as usize] == b {
pos += 1;
pc += 1;
} else {
ok = false;
}
},
PcreOp::Bytes { off, len } => {
let o: u64 = off as u64;
let l: u64 = len as u64;
if pcre_exact_holds(hay, pos, &lits[o as usize..(o + l) as usize]) {
pos += l;
pc += 1;
} else {
ok = false;
}
},
PcreOp::Char(ch) => {
let (sc_val, w): (u64, u64) = pcre_decode_utf8(hay, pos);
if w > 0 && sc_val == ch as u64 {
pos += w;
pc += 1;
} else {
ok = false;
}
},
PcreOp::Set(id) => {
// One raw byte for a byte-mode set, else one whole UTF-8 scalar.
let w: u64 = pcre_set_unit(&sets[id as u64 as usize], hay, pos);
if w > 0 {
pos += w;
pc += 1;
} else {
ok = false;
}
},
PcreOp::RepSet { set_id, min, max, possessive } => {
let set = &sets[set_id as u64 as usize];
let min_u: u64 = min as u64;
let max_u: u64 = if max == u32::MAX {
u64::MAX
} else {
max as u64
};
let in_bt: bool = pcre_in_bt(sc, choice_base, depth);
let Some(cap_u) = pcre_rep_cap(sc, max_u, in_bt) else {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
};
let byte_unit: bool = pcre_set_byte_units(set);
let mut matched: u64 = 0;
let mut min_pos: u64 = pos;
let mut prev_pos: u64 = pos;
while matched < cap_u && pos < hay.len() as u64 {
let w: u64 = pcre_set_unit(set, hay, pos);
if w == 0 {
break;
}
prev_pos = pos;
pos += w;
matched += 1;
if matched == min_u {
min_pos = pos;
}
}
if !pcre_charge_units(sc, matched, in_bt, matched >= cap_u && cap_u < max_u) {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
}
if matched < min_u {
ok = false;
} else {
if !possessive && matched > min_u {
sc.choices.push(PcreChoice {
pc: pc + 1,
trail_len: sc.trail.len() as u64 as u32,
// A byte-mode `RepSet` moved one byte per unit, so its pop steps
// one byte back through the same fixed-step branch `RepBytes` uses.
back_step: if byte_unit {
1
} else {
0
},
pos: prev_pos,
back_min: Some(min_pos)
});
}
pc += 1;
}
},
PcreOp::RepSetLazy { set_id, min, max } => {
let set = &sets[set_id as u64 as usize];
let min_u: u64 = min as u64;
let in_bt: bool = pcre_in_bt(sc, choice_base, depth);
let Some(cap_u) = pcre_rep_cap(sc, min_u, in_bt) else {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
};
let mut matched: u64 = 0;
while matched < cap_u && pos < hay.len() as u64 {
let w: u64 = pcre_set_unit(set, hay, pos);
if w == 0 {
break;
}
pos += w;
matched += 1;
}
if !pcre_charge_units(sc, matched, in_bt, matched >= cap_u && cap_u < min_u) {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
}
if matched < min_u {
ok = false;
} else {
let can_grow: bool = max == u32::MAX || max > min;
if can_grow && pos < hay.len() as u64 {
let next_w: u64 = pcre_set_unit(set, hay, pos);
if next_w > 0 {
let next_rem: Option<u64> = if max == u32::MAX {
None
} else {
Some((max - min - 1) as u64)
};
sc.choices.push(PcreChoice { pc: pc + 1, trail_len: sc.trail.len() as u64 as u32, back_step: set_id | PCRE_BACK_LAZY, pos: pos + next_w, back_min: next_rem });
}
}
pc += 1;
}
},
PcreOp::RepBytes { off, len, min, max, possessive } => {
let o: u64 = off as u64;
let l: u64 = len as u64;
let pat_sl = &lits[o as usize..(o + l) as usize];
let min_u: u64 = min as u64;
let max_u: u64 = if max == u32::MAX {
u64::MAX
} else {
max as u64
};
let in_bt: bool = pcre_in_bt(sc, choice_base, depth);
let Some(cap_u) = pcre_rep_cap(sc, max_u, in_bt) else {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
};
let base_pos: u64 = pos;
let mut matched: u64 = 0;
while matched < cap_u && pcre_exact_holds(hay, pos, pat_sl) {
pos += l;
matched += 1;
}
if !pcre_charge_units(sc, matched, in_bt, matched >= cap_u && cap_u < max_u) {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
}
if matched < min_u {
ok = false;
} else {
if !possessive && matched > min_u {
sc.choices.push(PcreChoice { pc: pc + 1, trail_len: sc.trail.len() as u64 as u32, back_step: l as u32, pos: pos - l, back_min: Some(base_pos + min_u * l) });
}
pc += 1;
}
},
PcreOp::Anchor(kind) => {
if pcre_check_anchor(kind, hay, pos, sc.search_start) {
pc += 1;
} else {
ok = false;
}
},
PcreOp::Grapheme(unicode) => {
let in_bt: bool = pcre_in_bt(sc, choice_base, depth);
match pcre_grapheme_end(hay, pos, unicode, in_bt, sc) {
// A cluster is at least one byte, so a hit always advances.
ScanStep::Hit(end) => {
pos = end;
pc += 1;
},
ScanStep::Miss => {
ok = false;
},
ScanStep::OverBudget => {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
},
}
},
PcreOp::WordBound { set_id, negate } => {
if pcre_check_word_bound(&sets[set_id as u64 as usize], negate, hay, pos) {
pc += 1;
} else {
ok = false;
}
},
PcreOp::Jump(to) => {
pc = to;
},
PcreOp::Split { first, second } => {
if sc.steps >= PCRE_STEP_BUDGET {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
}
sc.steps += 1;
sc.choices.push(PcreChoice { pc: second, trail_len: sc.trail.len() as u64 as u32, back_step: 0, pos, back_min: None });
pc = first;
},
PcreOp::Save(slot) => {
let s: u64 = slot as u64;
if !sc.choices.is_empty() || depth > 0 {
if !{ let t = PcreTrail { kind: PcreTrailKind::Cap, slot, prev: sc.caps[s as usize] }; pcre_trail_push(sc, t) } {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
}
}
sc.caps[s as usize] = Some(pos);
pc += 1;
},
PcreOp::CapOpen(group) => {
let g: u64 = group as u64;
if !sc.choices.is_empty() || depth > 0 {
if !{ let t = PcreTrail { kind: PcreTrailKind::OpenCap, slot: group, prev: sc.open_caps[g as usize] }; pcre_trail_push(sc, t) } {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
}
}
sc.open_caps[g as usize] = Some(pos);
pc += 1;
},
PcreOp::CapClose(group) => {
let g: u64 = group as u64;
let base: u64 = g * 2;
if !sc.choices.is_empty() || depth > 0 {
let lo_ok: bool = { let t = PcreTrail { kind: PcreTrailKind::Cap, slot: base as u16, prev: sc.caps[base as usize] }; pcre_trail_push(sc, t) };
let hi_ok: bool = { let t = PcreTrail { kind: PcreTrailKind::Cap, slot: (base + 1) as u16, prev: sc.caps[(base + 1) as usize] }; pcre_trail_push(sc, t) };
if !lo_ok || !hi_ok {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
}
}
sc.caps[base as usize] = sc.open_caps[g as usize];
sc.caps[(base + 1) as usize] = Some(pos);
pc += 1;
},
PcreOp::LoopEnter(slot) => {
let s: u64 = slot as u64;
if !sc.choices.is_empty() || depth > 0 {
if !{ let t = PcreTrail { kind: PcreTrailKind::Loop, slot, prev: sc.loops[s as usize] }; pcre_trail_push(sc, t) } {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
}
}
sc.loops[s as usize] = Some(pos);
pc += 1;
},
PcreOp::LoopCheck { slot, exit } => {
if sc.loops[slot as u64 as usize] == Some(pos) {
pc = exit;
} else {
pc += 1;
}
},
PcreOp::AtomSave(slot) => {
sc.atoms[slot as u64 as usize] = sc.choices.len() as u64 as u32;
pc += 1;
},
PcreOp::AtomCut(slot) => {
let cut: u64 = sc.atoms[slot as u64 as usize] as u64;
if sc.choices.len() as u64 > cut {
sc.choices.truncate(cut as usize);
}
pc += 1;
},
PcreOp::Backref { group, icase, unicode } => {
let base: u64 = group as u64 * 2;
let in_bt: bool = pcre_in_bt(sc, choice_base, depth);
match { let lo_opt = sc.caps[base as usize]; let hi_opt = sc.caps[(base + 1) as usize]; pcre_match_backref(m, hay, pos, lo_opt, hi_opt, icase, unicode, in_bt, sc) } {
ScanStep::Hit(end) => {
pos = end;
pc += 1;
},
ScanStep::Miss => {
ok = false;
},
ScanStep::OverBudget => {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
},
}
},
PcreOp::Look(sub_idx) => {
if sc.steps >= PCRE_STEP_BUDGET {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
}
sc.steps += 1;
let sub: PcreSub = m.subs[sub_idx as u64 as usize];
match pcre_eval_look_scratch(m, hay, sub, pos, sc, depth) {
ExecOutcome::Matched => {
pc += 1;
},
ExecOutcome::NoMatch => {
ok = false;
},
ExecOutcome::BudgetExceeded => {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
},
}
},
PcreOp::LookAheadLit { off, len, positive } => {
let o: u64 = off as u64;
let l: u64 = len as u64;
if pcre_exact_holds(hay, pos, &lits[o as usize..(o + l) as usize]) == positive {
pc += 1;
} else {
ok = false;
}
},
PcreOp::LookBehindLit { off, len, positive } => {
let o: u64 = off as u64;
let l: u64 = len as u64;
let hit: bool = pos >= l && pcre_exact_holds(hay, pos - l, &lits[o as usize..(o + l) as usize]);
if hit == positive {
pc += 1;
} else {
ok = false;
}
},
PcreOp::LookAheadSet { set_id, positive } => {
let hit: bool = pcre_set_unit(&sets[set_id as u64 as usize], hay, pos) > 0;
if hit == positive {
pc += 1;
} else {
ok = false;
}
},
PcreOp::LookBehindSet { set_id, positive } => {
let hit: bool = pcre_set_prev_unit(&sets[set_id as u64 as usize], hay, pos) > 0;
if hit == positive {
pc += 1;
} else {
ok = false;
}
},
PcreOp::MatchAtTarget => {
if target_pos == Some(pos) {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::Matched;
} else {
ok = false;
}
},
PcreOp::Match => {
if depth == 0 {
if !m.has_reset_start {
sc.caps[0] = Some(match_start);
}
sc.caps[1] = Some(pos);
}
sc.choices.truncate(choice_base as usize);
return ExecOutcome::Matched;
},
}
if !ok {
if sc.choices.len() as u64 == choice_base {
return ExecOutcome::NoMatch;
}
if sc.steps >= PCRE_STEP_BUDGET {
sc.choices.truncate(choice_base as usize);
return ExecOutcome::BudgetExceeded;
}
sc.steps += 1;
let c: PcreChoice = match sc.choices.pop().ok_or(NotFound {}) { Ok(v) => v, Err(NotFound {  }) => return ExecOutcome::NoMatch, };
pcre_unwind(&mut sc.trail, c.trail_len as u64, &mut sc.caps, &mut sc.open_caps, &mut sc.loops);
if (c.back_step & PCRE_BACK_LAZY) != 0 {
let has_more: bool = match c.back_min {
None => true,
Some(rem) => rem > 0,
};
if has_more && c.pos < hay.len() as u64 {
let lset = &sets[(c.back_step & PCRE_BACK_ID) as u64 as usize];
let nw: u64 = pcre_set_unit(lset, hay, c.pos);
if nw > 0 {
let next_rem: Option<u64> = match c.back_min {
None => None,
Some(rem) => Some(rem - 1),
};
sc.choices.push(PcreChoice { pc: c.pc, trail_len: c.trail_len, back_step: c.back_step, pos: c.pos + nw, back_min: next_rem });
}
}
} else if let Some(bmin) = c.back_min {
if c.pos > bmin {
if c.back_step > 0 {
let sb: u64 = c.back_step as u64;
if c.pos >= bmin + sb {
sc.choices.push(PcreChoice { pc: c.pc, trail_len: c.trail_len, back_step: c.back_step, pos: c.pos - sb, back_min: Some(bmin) });
}
} else if c.pos > 0 && hay[(c.pos - 1) as usize] < 128 {
let prev_p: u64 = c.pos - 1;
if prev_p >= bmin {
sc.choices.push(PcreChoice { pc: c.pc, trail_len: c.trail_len, back_step: 0, pos: prev_p, back_min: Some(bmin) });
}
} else if let Some(prev_p) = pcre_prev_scalar(hay, c.pos) {
if prev_p >= bmin {
sc.choices.push(PcreChoice { pc: c.pc, trail_len: c.trail_len, back_step: 0, pos: prev_p, back_min: Some(bmin) });
}
}
}
}
pc = c.pc;
pos = c.pos;
}
}
}
