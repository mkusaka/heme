//! Backtracking PCRE VM core (`ExecOutcome`, `ScanStep`, choice and trail stacks, unwind,
//! lookaround evaluation, and `pcre_run_sub_scratch`) for `pkg/regex/pcre.blood`.
use crate::*;

/// Result of running one VM program or lookaround sub-program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExecOutcome {
    Matched,
    NoMatch,
    BudgetExceeded,
}

/// Result of one bounded scan: a straight-line `O(n)` run, a `\X` cluster walk or a
/// backreference comparison. Where it ended (`Hit` always advances), that it did not match, or
/// that it spent its work budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScanStep {
    Hit { end: usize },
    Miss,
    OverBudget,
}

/// Whether the instruction now executing runs inside a live backtracking attempt: a choice was
/// pushed since the attempt began, or it is part of a lookaround sub-program.
#[inline]
pub(crate) fn pcre_in_bt(sc: &PcreScratch, choice_base: usize, depth: usize) -> bool {
    sc.choices.len() > choice_base || depth > 0
}

/// How many units one repetition may scan: all of `max_u` outside a backtracking attempt, and
/// otherwise only what the remaining steps pay for (one step per `PCRE_UNIT_STEP` units).
/// `Option.None` means the step budget is already spent and the attempt must refuse; a cap of `0`
/// is legitimate (`max_u == 0`, as in a lazy `.*?` or `a??`) and must not be read as a refusal.
#[inline]
pub(crate) fn pcre_rep_cap(sc: &PcreScratch, max_u: usize, in_bt: bool) -> Option<usize> {
    if !in_bt {
        return Some(max_u);
    }
    if sc.steps >= PCRE_STEP_BUDGET {
        return None;
    }
    let rem_scaled = (PCRE_STEP_BUDGET - sc.steps) * PCRE_UNIT_STEP;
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
pub(crate) fn pcre_charge_units(
    sc: &mut PcreScratch,
    units: usize,
    in_bt: bool,
    capped: bool,
) -> bool {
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PcreChoice {
    pub(crate) pc: u32,
    pub(crate) trail_len: u32,
    pub(crate) back_step: u32,
    pub(crate) pos: usize,
    pub(crate) back_min: Option<usize>,
}

/// Which slot table a trail undo record restores.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PcreTrailKind {
    Cap,
    OpenCap,
    Loop,
}

/// One undo record on the backtracking trail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PcreTrail {
    pub(crate) kind: PcreTrailKind,
    pub(crate) slot: u16,
    pub(crate) prev: Option<usize>,
}

/// Restore `caps`, `open_caps`, and `loops` by popping trail entries down to `target_len`.
pub(crate) fn pcre_unwind(
    trail: &mut Vec<PcreTrail>,
    target_len: usize,
    caps: &mut [Option<usize>],
    open_caps: &mut [Option<usize>],
    loops: &mut [Option<usize>],
) {
    while trail.len() > target_len {
        let t = match trail.pop() {
            Some(v) => v,
            None => {
                break;
            }
        };
        match t.kind {
            PcreTrailKind::Cap => {
                caps[t.slot as usize] = t.prev;
            }
            PcreTrailKind::OpenCap => {
                open_caps[t.slot as usize] = t.prev;
            }
            PcreTrailKind::Loop => {
                loops[t.slot as usize] = t.prev;
            }
        }
    }
}

/// Push one undo record, or report that the trail is full: an attempt that would grow past
/// `PCRE_MAX_TRAIL` refuses like one that spends `PCRE_STEP_BUDGET`, so a hostile pattern meets a
/// bound instead of exhausting memory.
#[inline]
pub(crate) fn pcre_trail_push(sc: &mut PcreScratch, t: PcreTrail) -> bool {
    if sc.trail.len() >= PCRE_MAX_TRAIL {
        return false;
    }
    sc.trail.push(t);
    true
}

/// Evaluate lookaround sub-program `sub` at `pos`, propagating budget exhaustion faithfully.
pub(crate) fn pcre_eval_look_scratch(
    m: &PcreMatcher,
    hay: &[u8],
    sub: PcreSub,
    pos: usize,
    sc: &mut PcreScratch,
    depth: usize,
) -> ExecOutcome {
    if depth >= PCRE_MAX_DEPTH {
        return ExecOutcome::NoMatch;
    }
    match sub.kind {
        PcreLookKind::PosAhead | PcreLookKind::NegAhead => {
            let mark = sc.trail.len();
            let res = pcre_run_sub_scratch(m, hay, sub.entry, pos, pos, None, sc, depth + 1);
            match res {
                ExecOutcome::BudgetExceeded => ExecOutcome::BudgetExceeded,
                ExecOutcome::Matched => {
                    if matches!(sub.kind, PcreLookKind::PosAhead) {
                        ExecOutcome::Matched
                    } else {
                        pcre_unwind(
                            &mut sc.trail,
                            mark,
                            &mut sc.caps,
                            &mut sc.open_caps,
                            &mut sc.loops,
                        );
                        ExecOutcome::NoMatch
                    }
                }
                ExecOutcome::NoMatch => {
                    pcre_unwind(
                        &mut sc.trail,
                        mark,
                        &mut sc.caps,
                        &mut sc.open_caps,
                        &mut sc.loops,
                    );
                    if matches!(sub.kind, PcreLookKind::PosAhead) {
                        ExecOutcome::NoMatch
                    } else {
                        ExecOutcome::Matched
                    }
                }
            }
        }
        PcreLookKind::PosBehind | PcreLookKind::NegBehind => {
            let is_pos = matches!(sub.kind, PcreLookKind::PosBehind);
            if sub.min_width == sub.max_width {
                let mut cur = pos;
                let mut ok_back = true;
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
                        if cur > 0 && hay[cur - 1] < 128 {
                            cur -= 1;
                        } else {
                            match pcre_prev_scalar(hay, cur) {
                                Some(prev) => {
                                    cur = prev;
                                }
                                None => {
                                    ok_back = false;
                                    break;
                                }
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
                let mark = sc.trail.len();
                let res =
                    pcre_run_sub_scratch(m, hay, sub.entry, cur, cur, Some(pos), sc, depth + 1);
                return match res {
                    ExecOutcome::BudgetExceeded => ExecOutcome::BudgetExceeded,
                    ExecOutcome::Matched => {
                        if is_pos {
                            ExecOutcome::Matched
                        } else {
                            pcre_unwind(
                                &mut sc.trail,
                                mark,
                                &mut sc.caps,
                                &mut sc.open_caps,
                                &mut sc.loops,
                            );
                            ExecOutcome::NoMatch
                        }
                    }
                    ExecOutcome::NoMatch => {
                        pcre_unwind(
                            &mut sc.trail,
                            mark,
                            &mut sc.caps,
                            &mut sc.open_caps,
                            &mut sc.loops,
                        );
                        if is_pos {
                            ExecOutcome::NoMatch
                        } else {
                            ExecOutcome::Matched
                        }
                    }
                };
            }
            let starts_base = sc.look_starts.len();
            sc.look_starts.push(pos);
            if sub.byte_units {
                // Byte units: every byte offset back to `max_width` (bounded by `pos`) is a
                // candidate start, whether it sits on a scalar boundary or inside one.
                let span: usize = if sub.max_width > pos {
                    pos
                } else {
                    sub.max_width
                };
                let mut w: usize = 1;
                while w <= span {
                    sc.look_starts.push(pos - w);
                    w += 1;
                }
            } else {
                let mut cur = pos;
                for _i in 0..sub.max_width {
                    if cur > 0 && hay[cur - 1] < 128 {
                        cur -= 1;
                        sc.look_starts.push(cur);
                    } else {
                        match pcre_prev_scalar(hay, cur) {
                            Some(prev) => {
                                cur = prev;
                                sc.look_starts.push(cur);
                            }
                            None => {
                                break;
                            }
                        }
                    }
                }
            }
            let avail = (sc.look_starts.len() - starts_base) - 1;
            if avail < sub.min_width {
                sc.look_starts.truncate(starts_base);
                return if is_pos {
                    ExecOutcome::NoMatch
                } else {
                    ExecOutcome::Matched
                };
            }
            if sub.arms_len > 0 {
                let base_arm = sub.arms_off as usize;
                let n_arms = sub.arms_len as usize;
                for ai in 0..n_arms {
                    let arm = m.look_arms[base_arm + ai];
                    let amin = arm.min_width as usize;
                    if avail < amin {
                        continue;
                    }
                    let amax = arm.max_width as usize;
                    let mut w: usize = if avail < amax { avail } else { amax };
                    loop {
                        let start_off = sc.look_starts[starts_base + w];
                        let mark = sc.trail.len();
                        let res = pcre_run_sub_scratch(
                            m,
                            hay,
                            arm.entry,
                            start_off,
                            start_off,
                            Some(pos),
                            sc,
                            depth + 1,
                        );
                        match res {
                            ExecOutcome::BudgetExceeded => {
                                sc.look_starts.truncate(starts_base);
                                return ExecOutcome::BudgetExceeded;
                            }
                            ExecOutcome::Matched => {
                                sc.look_starts.truncate(starts_base);
                                if is_pos {
                                    return ExecOutcome::Matched;
                                } else {
                                    pcre_unwind(
                                        &mut sc.trail,
                                        mark,
                                        &mut sc.caps,
                                        &mut sc.open_caps,
                                        &mut sc.loops,
                                    );
                                    return ExecOutcome::NoMatch;
                                }
                            }
                            ExecOutcome::NoMatch => {
                                pcre_unwind(
                                    &mut sc.trail,
                                    mark,
                                    &mut sc.caps,
                                    &mut sc.open_caps,
                                    &mut sc.loops,
                                );
                            }
                        }
                        if w == amin {
                            break;
                        }
                        w -= 1;
                    }
                }
                sc.look_starts.truncate(starts_base);
                return if is_pos {
                    ExecOutcome::NoMatch
                } else {
                    ExecOutcome::Matched
                };
            }
            let mut w = avail;
            loop {
                let start_off = sc.look_starts[starts_base + w];
                let mark = sc.trail.len();
                let res = pcre_run_sub_scratch(
                    m,
                    hay,
                    sub.entry,
                    start_off,
                    start_off,
                    Some(pos),
                    sc,
                    depth + 1,
                );
                match res {
                    ExecOutcome::BudgetExceeded => {
                        sc.look_starts.truncate(starts_base);
                        return ExecOutcome::BudgetExceeded;
                    }
                    ExecOutcome::Matched => {
                        sc.look_starts.truncate(starts_base);
                        if is_pos {
                            return ExecOutcome::Matched;
                        } else {
                            pcre_unwind(
                                &mut sc.trail,
                                mark,
                                &mut sc.caps,
                                &mut sc.open_caps,
                                &mut sc.loops,
                            );
                            return ExecOutcome::NoMatch;
                        }
                    }
                    ExecOutcome::NoMatch => {
                        pcre_unwind(
                            &mut sc.trail,
                            mark,
                            &mut sc.caps,
                            &mut sc.open_caps,
                            &mut sc.loops,
                        );
                    }
                }
                if w == sub.min_width {
                    break;
                }
                w -= 1;
            }
            sc.look_starts.truncate(starts_base);
            if is_pos {
                ExecOutcome::NoMatch
            } else {
                ExecOutcome::Matched
            }
        }
    }
}

/// Execute bytecode starting at `entry_pc` from byte offset `start_pos`, reusing `sc`.
pub(crate) fn pcre_run_sub_scratch(
    m: &PcreMatcher,
    hay: &[u8],
    entry_pc: u32,
    start_pos: usize,
    match_start: usize,
    target_pos: Option<usize>,
    sc: &mut PcreScratch,
    depth: usize,
) -> ExecOutcome {
    if depth == 0 && m.has_reset_start {
        sc.caps[0] = Some(match_start);
    }
    let ops = &m.ops[..];
    let sets = &m.sets[..];
    let lits = &m.lit_pool[..];
    let choice_base = sc.choices.len();
    let mut pc = entry_pc;
    let mut pos = start_pos;
    loop {
        // Every executed instruction costs work, so a pattern cannot spend millions of `Byte`,
        // `Save`, `LoopCheck` or assertion ops while charging only its splits.
        sc.insns += 1;
        if sc.insns >= PCRE_INSN_BUDGET {
            sc.choices.truncate(choice_base);
            return ExecOutcome::BudgetExceeded;
        }
        let mut ok = true;
        match ops[pc as usize] {
            PcreOp::Byte { b } => {
                if pos < hay.len() && hay[pos] == b {
                    pos += 1;
                    pc += 1;
                } else {
                    ok = false;
                }
            }
            PcreOp::Bytes { off, len } => {
                let o = off as usize;
                let l = len as usize;
                if pcre_exact_holds(hay, pos, &lits[o..o + l]) {
                    pos += l;
                    pc += 1;
                } else {
                    ok = false;
                }
            }
            PcreOp::Char { ch } => {
                let (sc_val, w) = pcre_decode_utf8(hay, pos);
                if w > 0 && sc_val == ch as usize {
                    pos += w;
                    pc += 1;
                } else {
                    ok = false;
                }
            }
            PcreOp::Set { id } => {
                // One raw byte for a byte-mode set, else one whole UTF-8 scalar.
                let w = pcre_set_unit(&sets[id as usize], hay, pos);
                if w > 0 {
                    pos += w;
                    pc += 1;
                } else {
                    ok = false;
                }
            }
            PcreOp::RepSet {
                set_id,
                min,
                max,
                possessive,
            } => {
                let set = &sets[set_id as usize];
                let min_u = min as usize;
                let max_u: usize = if max == u32::MAX {
                    usize::MAX
                } else {
                    max as usize
                };
                let in_bt = pcre_in_bt(sc, choice_base, depth);
                let Some(cap_u) = pcre_rep_cap(sc, max_u, in_bt) else {
                    sc.choices.truncate(choice_base);
                    return ExecOutcome::BudgetExceeded;
                };
                let byte_unit = pcre_set_byte_units(set);
                let mut matched: usize = 0;
                let mut min_pos = pos;
                let mut prev_pos = pos;
                while matched < cap_u && pos < hay.len() {
                    let w = pcre_set_unit(set, hay, pos);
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
                    sc.choices.truncate(choice_base);
                    return ExecOutcome::BudgetExceeded;
                }
                if matched < min_u {
                    ok = false;
                } else {
                    if !possessive && matched > min_u {
                        sc.choices.push(PcreChoice {
                            pc: pc + 1,
                            trail_len: sc.trail.len() as u32, // A byte-mode `RepSet` moved one byte per unit, so its pop steps
                            // one byte back through the same fixed-step branch `RepBytes` uses.
                            back_step: if byte_unit { 1 } else { 0 },
                            pos: prev_pos,
                            back_min: Some(min_pos),
                        });
                    }
                    pc += 1;
                }
            }
            PcreOp::RepSetLazy { set_id, min, max } => {
                let set = &sets[set_id as usize];
                let min_u = min as usize;
                let in_bt = pcre_in_bt(sc, choice_base, depth);
                let Some(cap_u) = pcre_rep_cap(sc, min_u, in_bt) else {
                    sc.choices.truncate(choice_base);
                    return ExecOutcome::BudgetExceeded;
                };
                let mut matched: usize = 0;
                while matched < cap_u && pos < hay.len() {
                    let w = pcre_set_unit(set, hay, pos);
                    if w == 0 {
                        break;
                    }
                    pos += w;
                    matched += 1;
                }
                if !pcre_charge_units(sc, matched, in_bt, matched >= cap_u && cap_u < min_u) {
                    sc.choices.truncate(choice_base);
                    return ExecOutcome::BudgetExceeded;
                }
                if matched < min_u {
                    ok = false;
                } else {
                    let can_grow = max == u32::MAX || max > min;
                    if can_grow && pos < hay.len() {
                        let next_w = pcre_set_unit(set, hay, pos);
                        if next_w > 0 {
                            let next_rem: Option<usize> = if max == u32::MAX {
                                None
                            } else {
                                Some((max - min - 1) as usize)
                            };
                            sc.choices.push(PcreChoice {
                                pc: pc + 1,
                                trail_len: sc.trail.len() as u32,
                                back_step: set_id | PCRE_BACK_LAZY,
                                pos: pos + next_w,
                                back_min: next_rem,
                            });
                        }
                    }
                    pc += 1;
                }
            }
            PcreOp::RepBytes {
                off,
                len,
                min,
                max,
                possessive,
            } => {
                let o = off as usize;
                let l = len as usize;
                let pat_sl = &lits[o..o + l];
                let min_u = min as usize;
                let max_u: usize = if max == u32::MAX {
                    usize::MAX
                } else {
                    max as usize
                };
                let in_bt = pcre_in_bt(sc, choice_base, depth);
                let Some(cap_u) = pcre_rep_cap(sc, max_u, in_bt) else {
                    sc.choices.truncate(choice_base);
                    return ExecOutcome::BudgetExceeded;
                };
                let base_pos = pos;
                let mut matched: usize = 0;
                while matched < cap_u && pcre_exact_holds(hay, pos, pat_sl) {
                    pos += l;
                    matched += 1;
                }
                if !pcre_charge_units(sc, matched, in_bt, matched >= cap_u && cap_u < max_u) {
                    sc.choices.truncate(choice_base);
                    return ExecOutcome::BudgetExceeded;
                }
                if matched < min_u {
                    ok = false;
                } else {
                    if !possessive && matched > min_u {
                        sc.choices.push(PcreChoice {
                            pc: pc + 1,
                            trail_len: sc.trail.len() as u32,
                            back_step: l as u32,
                            pos: pos - l,
                            back_min: Some(base_pos + min_u * l),
                        });
                    }
                    pc += 1;
                }
            }
            PcreOp::Anchor { kind } => {
                if pcre_check_anchor(kind, hay, pos, sc.search_start) {
                    pc += 1;
                } else {
                    ok = false;
                }
            }
            PcreOp::Grapheme { unicode } => {
                let in_bt = pcre_in_bt(sc, choice_base, depth);
                match pcre_grapheme_end(hay, pos, unicode, in_bt, sc) {
                    // A cluster is at least one byte, so a hit always advances.
                    ScanStep::Hit { end } => {
                        pos = end;
                        pc += 1;
                    }
                    ScanStep::Miss => {
                        ok = false;
                    }
                    ScanStep::OverBudget => {
                        sc.choices.truncate(choice_base);
                        return ExecOutcome::BudgetExceeded;
                    }
                }
            }
            PcreOp::WordBound { set_id, negate } => {
                if pcre_check_word_bound(&sets[set_id as usize], negate, hay, pos) {
                    pc += 1;
                } else {
                    ok = false;
                }
            }
            PcreOp::Jump { to } => {
                pc = to;
            }
            PcreOp::Split { first, second } => {
                if sc.steps >= PCRE_STEP_BUDGET {
                    sc.choices.truncate(choice_base);
                    return ExecOutcome::BudgetExceeded;
                }
                sc.steps += 1;
                sc.choices.push(PcreChoice {
                    pc: second,
                    trail_len: sc.trail.len() as u32,
                    back_step: 0,
                    pos,
                    back_min: None,
                });
                pc = first;
            }
            PcreOp::Save { slot } => {
                let s = slot as usize;
                if (!sc.choices.is_empty() || depth > 0)
                    && !pcre_trail_push(
                        sc,
                        PcreTrail {
                            kind: PcreTrailKind::Cap,
                            slot,
                            prev: sc.caps[s],
                        },
                    )
                {
                    sc.choices.truncate(choice_base);
                    return ExecOutcome::BudgetExceeded;
                }
                sc.caps[s] = Some(pos);
                pc += 1;
            }
            PcreOp::CapOpen { group } => {
                let g = group as usize;
                if (!sc.choices.is_empty() || depth > 0)
                    && !pcre_trail_push(
                        sc,
                        PcreTrail {
                            kind: PcreTrailKind::OpenCap,
                            slot: group,
                            prev: sc.open_caps[g],
                        },
                    )
                {
                    sc.choices.truncate(choice_base);
                    return ExecOutcome::BudgetExceeded;
                }
                sc.open_caps[g] = Some(pos);
                pc += 1;
            }
            PcreOp::CapClose { group } => {
                let g = group as usize;
                let base = g * 2;
                if !sc.choices.is_empty() || depth > 0 {
                    let lo_ok = pcre_trail_push(
                        sc,
                        PcreTrail {
                            kind: PcreTrailKind::Cap,
                            slot: base as u16,
                            prev: sc.caps[base],
                        },
                    );
                    let hi_ok = pcre_trail_push(
                        sc,
                        PcreTrail {
                            kind: PcreTrailKind::Cap,
                            slot: (base + 1) as u16,
                            prev: sc.caps[base + 1],
                        },
                    );
                    if !lo_ok || !hi_ok {
                        sc.choices.truncate(choice_base);
                        return ExecOutcome::BudgetExceeded;
                    }
                }
                sc.caps[base] = sc.open_caps[g];
                sc.caps[base + 1] = Some(pos);
                pc += 1;
            }
            PcreOp::LoopEnter { slot } => {
                let s = slot as usize;
                if (!sc.choices.is_empty() || depth > 0)
                    && !pcre_trail_push(
                        sc,
                        PcreTrail {
                            kind: PcreTrailKind::Loop,
                            slot,
                            prev: sc.loops[s],
                        },
                    )
                {
                    sc.choices.truncate(choice_base);
                    return ExecOutcome::BudgetExceeded;
                }
                sc.loops[s] = Some(pos);
                pc += 1;
            }
            PcreOp::LoopCheck { slot, exit } => {
                if sc.loops[slot as usize] == Some(pos) {
                    pc = exit;
                } else {
                    pc += 1;
                }
            }
            PcreOp::AtomSave { slot } => {
                sc.atoms[slot as usize] = sc.choices.len() as u32;
                pc += 1;
            }
            PcreOp::AtomCut { slot } => {
                let cut = sc.atoms[slot as usize] as usize;
                if sc.choices.len() > cut {
                    sc.choices.truncate(cut);
                }
                pc += 1;
            }
            PcreOp::Backref {
                group,
                icase,
                unicode,
            } => {
                let base = group as usize * 2;
                let in_bt = pcre_in_bt(sc, choice_base, depth);
                match pcre_match_backref(
                    m,
                    hay,
                    pos,
                    sc.caps[base],
                    sc.caps[base + 1],
                    icase,
                    unicode,
                    in_bt,
                    sc,
                ) {
                    ScanStep::Hit { end } => {
                        pos = end;
                        pc += 1;
                    }
                    ScanStep::Miss => {
                        ok = false;
                    }
                    ScanStep::OverBudget => {
                        sc.choices.truncate(choice_base);
                        return ExecOutcome::BudgetExceeded;
                    }
                }
            }
            PcreOp::Look { sub_idx } => {
                if sc.steps >= PCRE_STEP_BUDGET {
                    sc.choices.truncate(choice_base);
                    return ExecOutcome::BudgetExceeded;
                }
                sc.steps += 1;
                let sub = m.subs[sub_idx as usize];
                match pcre_eval_look_scratch(m, hay, sub, pos, sc, depth) {
                    ExecOutcome::Matched => {
                        pc += 1;
                    }
                    ExecOutcome::NoMatch => {
                        ok = false;
                    }
                    ExecOutcome::BudgetExceeded => {
                        sc.choices.truncate(choice_base);
                        return ExecOutcome::BudgetExceeded;
                    }
                }
            }
            PcreOp::LookAheadLit { off, len, positive } => {
                let o = off as usize;
                let l = len as usize;
                if pcre_exact_holds(hay, pos, &lits[o..o + l]) == positive {
                    pc += 1;
                } else {
                    ok = false;
                }
            }
            PcreOp::LookBehindLit { off, len, positive } => {
                let o = off as usize;
                let l = len as usize;
                let hit = pos >= l && pcre_exact_holds(hay, pos - l, &lits[o..o + l]);
                if hit == positive {
                    pc += 1;
                } else {
                    ok = false;
                }
            }
            PcreOp::LookAheadSet { set_id, positive } => {
                let hit = pcre_set_unit(&sets[set_id as usize], hay, pos) > 0;
                if hit == positive {
                    pc += 1;
                } else {
                    ok = false;
                }
            }
            PcreOp::LookBehindSet { set_id, positive } => {
                let hit = pcre_set_prev_unit(&sets[set_id as usize], hay, pos) > 0;
                if hit == positive {
                    pc += 1;
                } else {
                    ok = false;
                }
            }
            PcreOp::MatchAtTarget => {
                if target_pos == Some(pos) {
                    sc.choices.truncate(choice_base);
                    return ExecOutcome::Matched;
                } else {
                    ok = false;
                }
            }
            PcreOp::Match => {
                if depth == 0 {
                    if !m.has_reset_start {
                        sc.caps[0] = Some(match_start);
                    }
                    sc.caps[1] = Some(pos);
                }
                sc.choices.truncate(choice_base);
                return ExecOutcome::Matched;
            }
        }
        if !ok {
            if sc.choices.len() == choice_base {
                return ExecOutcome::NoMatch;
            }
            if sc.steps >= PCRE_STEP_BUDGET {
                sc.choices.truncate(choice_base);
                return ExecOutcome::BudgetExceeded;
            }
            sc.steps += 1;
            let c = match sc.choices.pop() {
                Some(v) => v,
                None => {
                    return ExecOutcome::NoMatch;
                }
            };
            pcre_unwind(
                &mut sc.trail,
                c.trail_len as usize,
                &mut sc.caps,
                &mut sc.open_caps,
                &mut sc.loops,
            );
            if (c.back_step & PCRE_BACK_LAZY) != 0 {
                let has_more = match c.back_min {
                    None => true,
                    Some(rem) => rem > 0,
                };
                if has_more && c.pos < hay.len() {
                    let lset = &sets[(c.back_step & PCRE_BACK_ID) as usize];
                    let nw = pcre_set_unit(lset, hay, c.pos);
                    if nw > 0 {
                        let next_rem: Option<usize> = c.back_min.map(|rem| rem - 1);
                        sc.choices.push(PcreChoice {
                            pc: c.pc,
                            trail_len: c.trail_len,
                            back_step: c.back_step,
                            pos: c.pos + nw,
                            back_min: next_rem,
                        });
                    }
                }
            } else if let Some(bmin) = c.back_min
                && c.pos > bmin
            {
                if c.back_step > 0 {
                    let sb = c.back_step as usize;
                    if c.pos >= bmin + sb {
                        sc.choices.push(PcreChoice {
                            pc: c.pc,
                            trail_len: c.trail_len,
                            back_step: c.back_step,
                            pos: c.pos - sb,
                            back_min: Some(bmin),
                        });
                    }
                } else if c.pos > 0 && hay[c.pos - 1] < 128 {
                    let prev_p = c.pos - 1;
                    if prev_p >= bmin {
                        sc.choices.push(PcreChoice {
                            pc: c.pc,
                            trail_len: c.trail_len,
                            back_step: 0,
                            pos: prev_p,
                            back_min: Some(bmin),
                        });
                    }
                } else if let Some(prev_p) = pcre_prev_scalar(hay, c.pos)
                    && prev_p >= bmin
                {
                    sc.choices.push(PcreChoice {
                        pc: c.pc,
                        trail_len: c.trail_len,
                        back_step: 0,
                        pos: prev_p,
                        back_min: Some(bmin),
                    });
                }
            }
            pc = c.pc;
            pos = c.pos;
        }
    }
}
