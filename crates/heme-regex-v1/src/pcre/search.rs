//! Search drivers (UTF-8 start stepping, scratch-free linear fast path, slot reset, and
//! literal-anchored or backtracking start-offset loops) for `pkg/regex/pcre.blood`.
use crate::*;

/// An explicit byte probe can find an empty match inside a scalar (rg -P).
/// Align consuming starts and inferred lookbehind floors, never the offset tested by \G.
#[inline]
pub(crate) fn pcre_first_pos(m: &PcreMatcher, hay: &[u8], from: usize) -> usize {
    let pos = if from < m.plan.min_behind_bytes {
        m.plan.min_behind_bytes
    } else {
        from
    };
    if !m.unicode || pos >= hay.len() {
        return pos;
    }
    if pos == from && m.plan.min_match_bytes == 0 {
        return from;
    }
    align_utf8_ceil(hay, pos)
}

#[inline]
pub(crate) fn pcre_step(m: &PcreMatcher, hay: &[u8], pos: usize) -> usize {
    if !m.unicode || hay[pos] < 128 {
        return pos + 1;
    }
    let w = match_utf8(hay, pos);
    pos + (if w > 0 { w } else { 1 })
}

/// Result of a scratch-free straight-line search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LinearSearch {
    Hit { span: Span },
    Miss,
    OverBudget,
}

/// The candidate starts a literal hit at `k` opens: the maximal `X+` run ending at the literal,
/// or the `X` run before an optional `Y*` gap. Windows of different literal hits never overlap
/// (the literal's first byte is ASCII and outside both `X` and `Y`), so no start is tried twice
/// and no watermark is needed.
pub(crate) fn pcre_anchor_window(
    m: &PcreMatcher,
    hay: &[u8],
    k: usize,
    start_floor: usize,
) -> Option<Span> {
    if k == 0 {
        return None;
    }
    let x_set = &m.sets[m.plan.anchor.x_set as usize];
    let w_lo: usize;
    let w_hi: usize;
    if pcre_set_prev_unit(x_set, hay, k) > 0 {
        w_lo = pcre_run_start(x_set, hay, k);
        w_hi = k;
    } else if m.plan.anchor.has_gap {
        let y_set = &m.sets[m.plan.anchor.gap_set as usize];
        if pcre_set_prev_unit(y_set, hay, k) == 0 {
            return None;
        }
        let g = pcre_gap_start(y_set, hay, k, usize::MAX);
        if g == 0 || pcre_set_prev_unit(x_set, hay, g) == 0 {
            return None;
        }
        w_lo = pcre_run_start(x_set, hay, g);
        w_hi = g;
    } else {
        return None;
    }
    let lo = w_lo.max(start_floor);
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
pub(crate) fn pcre_run_skip(
    m: &PcreMatcher,
    hay: &[u8],
    pos: usize,
    skip_checked: &mut usize,
) -> Option<usize> {
    if !m.plan.anchor.ok || !m.plan.anchor.run_skip_ok {
        return None;
    }
    if pos < *skip_checked {
        return None;
    }
    let xs = &m.sets[m.plan.anchor.x_set as usize];
    if pcre_set_unit(xs, hay, pos) == 0 {
        return None;
    }
    let e = pcre_run_end(xs, hay, pos);
    if e < hay.len() && m.plan.anchor.follow_mask.allows(hay[e]) {
        *skip_checked = e;
        return None;
    }
    Some(e)
}

/// Stateless straight-line `O(n)` execution for `m.is_linear == true`. `work` is the search's
/// running count of executed instructions and scanned units and `limit` its ceiling: one start
/// offset costs `O(n)` here, so only that register budget stops the `O(n²)` sum over every start
/// offset (`\w+!$` over a long run, or `a++b++c` where every `b` lands inside `follow_mask`).
pub(crate) fn pcre_run_linear(
    ops: &[PcreOp],
    sets: &[PcreSet],
    lits: &[u8],
    hay: &[u8],
    entry_pc: u32,
    start_pos: usize,
    search_start: usize,
    work: &mut usize,
    limit: usize,
) -> ScanStep {
    let mut pc = entry_pc as usize;
    let mut pos = start_pos;
    loop {
        *work += 1;
        if *work >= limit {
            return ScanStep::OverBudget;
        }
        match ops[pc] {
            PcreOp::Byte { b } => {
                if pos >= hay.len() || hay[pos] != b {
                    return ScanStep::Miss;
                }
                pos += 1;
                pc += 1;
            }
            PcreOp::Bytes { off, len } => {
                let o = off as usize;
                let l = len as usize;
                if !pcre_exact_holds(hay, pos, &lits[o..o + l]) {
                    return ScanStep::Miss;
                }
                pos += l;
                pc += 1;
            }
            PcreOp::Char { ch } => {
                let (sc_val, w) = pcre_decode_utf8(hay, pos);
                if w == 0 || sc_val != ch as usize {
                    return ScanStep::Miss;
                }
                pos += w;
                pc += 1;
            }
            PcreOp::Set { id } => {
                let w = pcre_set_unit(&sets[id as usize], hay, pos);
                if w == 0 {
                    return ScanStep::Miss;
                }
                pos += w;
                pc += 1;
            }
            PcreOp::RepSet {
                set_id, min, max, ..
            } => {
                let set = &sets[set_id as usize];
                let min_u = min as usize;
                let max_u: usize = if max == u32::MAX {
                    usize::MAX
                } else {
                    max as usize
                };
                let mut matched: usize = 0;
                while matched < max_u && pos < hay.len() {
                    let w = pcre_set_unit(set, hay, pos);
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
            }
            PcreOp::RepBytes {
                off, len, min, max, ..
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
                let mut matched: usize = 0;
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
            }
            PcreOp::Anchor { kind } => {
                if !pcre_check_anchor(kind, hay, pos, search_start) {
                    return ScanStep::Miss;
                }
                pc += 1;
            }
            PcreOp::WordBound { set_id, negate } => {
                if !pcre_check_word_bound(&sets[set_id as usize], negate, hay, pos) {
                    return ScanStep::Miss;
                }
                pc += 1;
            }
            PcreOp::LookAheadLit { off, len, positive } => {
                let o = off as usize;
                let l = len as usize;
                if pcre_exact_holds(hay, pos, &lits[o..o + l]) != positive {
                    return ScanStep::Miss;
                }
                pc += 1;
            }
            PcreOp::LookBehindLit { off, len, positive } => {
                let o = off as usize;
                let l = len as usize;
                let hit = pos >= l && pcre_exact_holds(hay, pos - l, &lits[o..o + l]);
                if hit != positive {
                    return ScanStep::Miss;
                }
                pc += 1;
            }
            PcreOp::LookAheadSet { set_id, positive } => {
                let hit = pcre_set_unit(&sets[set_id as usize], hay, pos) > 0;
                if hit != positive {
                    return ScanStep::Miss;
                }
                pc += 1;
            }
            PcreOp::LookBehindSet { set_id, positive } => {
                let hit = pcre_set_prev_unit(&sets[set_id as usize], hay, pos) > 0;
                if hit != positive {
                    return ScanStep::Miss;
                }
                pc += 1;
            }
            PcreOp::Match => {
                return ScanStep::Hit { end: pos };
            }
            // `\X` makes `m.is_linear` false, so this straight-line VM never sees one; every other
            // instruction (splits, saves, backreferences, sub-programs) belongs to the budgeted VM.
            _ => {
                return ScanStep::Miss;
            }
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
pub(crate) fn pcre_search_linear(m: &PcreMatcher, hay: &[u8], from: usize) -> LinearSearch {
    if hay.len() < m.plan.min_line_bytes {
        return LinearSearch::Miss;
    }
    let mut pos = pcre_first_pos(m, hay, from);
    if pos > hay.len() {
        return LinearSearch::Miss;
    }
    let ops = &m.ops[..];
    let sets = &m.sets[..];
    let lits = &m.lit_pool[..];
    let limit = pcre_search_insn_ceiling(hay.len(), m.ops.len());
    let mut work: usize = 0;
    let mut skip_checked: usize = 0;
    if m.anchored {
        if pos > 0 || hay.len() < m.plan.min_match_bytes {
            return LinearSearch::Miss;
        }
        if pos < hay.len() && !m.plan.start_mask.allows(hay[pos]) {
            return LinearSearch::Miss;
        }
        if !pcre_pos_masks_ok(m.plan.pos_masks, hay, 0) {
            return LinearSearch::Miss;
        }
        let out = pcre_run_linear(ops, sets, lits, hay, 0, 0, from, &mut work, limit);
        if matches!(out, ScanStep::OverBudget) {
            return LinearSearch::OverBudget;
        }
        if let ScanStep::Hit { end } = out {
            return LinearSearch::Hit {
                span: Span { lo: 0, hi: end },
            };
        }
        return LinearSearch::Miss;
    }
    if m.anchored_search {
        if pos != from || hay.len() - pos < m.plan.min_match_bytes {
            return LinearSearch::Miss;
        }
        if pos < hay.len() && !m.plan.start_mask.allows(hay[pos]) {
            return LinearSearch::Miss;
        }
        if !pcre_pos_masks_ok(m.plan.pos_masks, hay, pos) {
            return LinearSearch::Miss;
        }
        let out = pcre_run_linear(ops, sets, lits, hay, 0, pos, from, &mut work, limit);
        if matches!(out, ScanStep::OverBudget) {
            return LinearSearch::OverBudget;
        }
        if let ScanStep::Hit { end } = out {
            return LinearSearch::Hit {
                span: Span { lo: pos, hi: end },
            };
        }
        return LinearSearch::Miss;
    }
    if m.plan.anchor.ok && m.plan.anchor.use_lit {
        return pcre_search_linear_anchor(m, hay, pos);
    }
    let min_m = m.plan.min_match_bytes;
    let smask = m.plan.start_mask;
    let pm = m.plan.pos_masks;
    let covers = m.lit_covers_masks;
    let skip_pc = m.lit_skip_pc;
    let skip_b = m.lit_skip_bytes;
    loop {
        match &m.plan.start_scan {
            PcreStartScan::Lit { lit, behind_shift } => {
                if pos < *behind_shift {
                    pos = *behind_shift;
                }
                if pos > hay.len() {
                    return LinearSearch::Miss;
                }
                let hit: usize =
                    match pcre_lit_find_budgeted(lit, hay, pos - *behind_shift, &mut work, limit) {
                        ScanStep::Hit { end } => end,
                        ScanStep::Miss => {
                            return LinearSearch::Miss;
                        }
                        ScanStep::OverBudget => {
                            return LinearSearch::OverBudget;
                        }
                    };
                if hit >= hay.len() || hit + *behind_shift > hay.len() {
                    return LinearSearch::Miss;
                }
                pos = hit + *behind_shift;
            }
            PcreStartScan::Skip { kind } => {
                let hit = skip_next(*kind, hay, pos);
                if hit >= hay.len() {
                    return LinearSearch::Miss;
                }
                pos = hit;
            }
            PcreStartScan::WordStart { .. } => {
                let hit = pcre_next_word_start(hay, pos);
                if hit >= hay.len() {
                    return LinearSearch::Miss;
                }
                pos = hit;
            }
            PcreStartScan::None => {}
        }
        if hay.len() - pos < min_m {
            return LinearSearch::Miss;
        }
        let mut quick_ok = covers;
        if !quick_ok {
            quick_ok = true;
            if pos < hay.len() && !smask.allows(hay[pos]) {
                quick_ok = false;
            } else if pm.len > 0 && !pcre_pos_masks_ok(pm, hay, pos) {
                quick_ok = false;
            }
        }
        if quick_ok {
            let out = pcre_run_linear(
                ops,
                sets,
                lits,
                hay,
                skip_pc,
                pos + skip_b,
                from,
                &mut work,
                limit,
            );
            if matches!(out, ScanStep::OverBudget) {
                return LinearSearch::OverBudget;
            }
            if let ScanStep::Hit { end } = out {
                return LinearSearch::Hit {
                    span: Span { lo: pos, hi: end },
                };
            }
        }
        if pos >= hay.len() {
            return LinearSearch::Miss;
        }
        if let Some(skip_to) = pcre_run_skip(m, hay, pos, &mut skip_checked) {
            if skip_to >= hay.len() {
                return LinearSearch::Miss;
            }
            pos = skip_to;
            continue;
        }
        pos = pcre_step(m, hay, pos);
    }
}

#[inline]
pub(crate) fn pcre_charge_work(work: &mut usize, limit: usize, cost: usize) -> bool {
    if *work >= limit || cost >= limit - *work {
        *work = limit;
        return false;
    }
    *work += cost;
    true
}

/// Earliest occurrence `>= from` of `lit` in `d`, charging scanned probe bytes and each literal
/// comparison against `work` / `limit` with zero allocations.
pub(crate) fn pcre_lit_find_budgeted(
    lit: &PcreLitSpec,
    d: &[u8],
    from: usize,
    work: &mut usize,
    limit: usize,
) -> ScanStep {
    let bv = &lit.bytes[..];
    let m = bv.len();
    if m == 0 {
        if !pcre_charge_work(work, limit, 1) {
            return ScanStep::OverBudget;
        }
        return if from <= d.len() {
            ScanStep::Hit { end: from }
        } else {
            ScanStep::Miss
        };
    }
    if from >= d.len() || d.len() - from < m {
        return ScanStep::Miss;
    }
    if m == 1 && !lit.any_fold {
        let hit = find_byte(d, from, d.len(), bv[0]);
        let scanned: usize = if hit < d.len() {
            hit - from + 1
        } else {
            d.len() - from
        };
        if !pcre_charge_work(work, limit, scanned) {
            return ScanStep::OverBudget;
        }
        return if hit < d.len() {
            ScanStep::Hit { end: hit }
        } else {
            ScanStep::Miss
        };
    }
    let o1: usize = if lit.o1 < m { lit.o1 } else { 0 };
    let o2: usize = if lit.o2 < m { lit.o2 } else { o1 };
    let c1: u8 = if lit.o1 < m { lit.c1 } else { bv[0] };
    let c2: u8 = if lit.o2 < m { lit.c2 } else { c1 };
    if lit.any_fold {
        let m1: u8 = if lit.o1 < m {
            lit.m1
        } else if (lit.fmask & 1) != 0 {
            32
        } else {
            0
        };
        let m2: u8 = if lit.o2 < m { lit.m2 } else { m1 };
        let f1 = m1 != 0;
        let last = d.len() - m + o1 + 1;
        let mut scan = from + o1;
        while scan < last {
            if *work >= limit {
                return ScanStep::OverBudget;
            }
            let rem = limit - *work;
            let probe_last: usize = if rem < last - scan { scan + rem } else { last };
            let hit = pf_scan_byte(d, scan, probe_last, c1, f1);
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
            let cand = hit - o1;
            if (d[cand + o2] | m2) == c2 && eq_fold_lit(d, cand, bv, lit.fmask) {
                return ScanStep::Hit { end: cand };
            }
            scan = hit + 1;
        }
        return ScanStep::Miss;
    }
    let starts = d.len() - from - m + 1;
    let a = &d[from + o1..from + o1 + starts];
    let mut at: usize = 0;
    if starts >= 2048 {
        let mut fp: usize = 0;
        while at < starts {
            let hit = pcre_next_byte256(a, at, c1);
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
                return ScanStep::Hit { end: from + hit };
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
            let hit = pcre_next_byte256(a, at, c1);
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
                return ScanStep::Hit { end: from + hit };
            }
            at = hit + 1;
        }
        return ScanStep::Miss;
    }
    let b = &d[from + o2..from + o2 + starts];
    while at < starts {
        let hit = pcre_next_pair128(a, b, at, c1, c2);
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
            return ScanStep::Hit { end: from + hit };
        }
        at = hit + 1;
    }
    ScanStep::Miss
}

/// Earliest occurrence `>= from` of `lit` in `hay`, charged against `sc.total_insns` and
/// `sc.insn_ceiling`. Marks `sc.budget_hit` when the scan exhausts the search-wide ceiling.
#[inline]
pub(crate) fn pcre_lit_find_scratch(
    lit: &PcreLitSpec,
    hay: &[u8],
    from: usize,
    sc: &mut PcreScratch,
) -> ScanStep {
    let limit = sc.insn_ceiling;
    let out = pcre_lit_find_budgeted(lit, hay, from, &mut sc.total_insns, limit);
    if matches!(out, ScanStep::OverBudget) {
        sc.budget_hit = true;
    }
    out
}

/// Literal-anchored straight-line search: every match of the anchored pattern holds
/// `m.plan.anchor.lit` right after a maximal `X+` run (and optional `Y*` gap), so only starts
/// inside that run before each literal hit are tried.
pub(crate) fn pcre_search_linear_anchor(m: &PcreMatcher, hay: &[u8], from: usize) -> LinearSearch {
    let ops = &m.ops[..];
    let sets = &m.sets[..];
    let lits = &m.lit_pool[..];
    let limit = pcre_search_insn_ceiling(hay.len(), m.ops.len());
    let mut work: usize = 0;
    let mut scan_from = from;
    while scan_from < hay.len() {
        let k: usize =
            match pcre_lit_find_budgeted(&m.plan.anchor.lit, hay, scan_from, &mut work, limit) {
                ScanStep::Hit { end } => end,
                ScanStep::Miss => {
                    return LinearSearch::Miss;
                }
                ScanStep::OverBudget => {
                    return LinearSearch::OverBudget;
                }
            };
        if let Some(win) = pcre_anchor_window(m, hay, k, from) {
            let mut p = win.lo;
            while p < win.hi {
                let out = pcre_run_linear(ops, sets, lits, hay, 0, p, from, &mut work, limit);
                if matches!(out, ScanStep::OverBudget) {
                    return LinearSearch::OverBudget;
                }
                if let ScanStep::Hit { end } = out {
                    return LinearSearch::Hit {
                        span: Span { lo: p, hi: end },
                    };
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
    let nc = sc.caps.len();
    for i in 0..nc {
        sc.caps[i] = None;
    }
    let no = sc.open_caps.len();
    for i in 0..no {
        sc.open_caps[i] = None;
    }
    let nl = sc.loops.len();
    for i in 0..nl {
        sc.loops[i] = None;
    }
}

/// Literal-anchored start search: every match of the anchored pattern contains the mandatory
/// literal right after a maximal `X+` run (and optional `Y*`), so only starts inside that run
/// before each literal hit are tried. This is exact leftmost-first (literal hits are visited in
/// order and their windows are disjoint) and skips megabytes of runs that are not followed by the
/// literal, turning the quadratic `(\w+) == \1` line scan linear.
pub(crate) fn pcre_search_anchor(
    m: &PcreMatcher,
    hay: &[u8],
    at: usize,
    sc: &mut PcreScratch,
) -> bool {
    let has_state = m.active_captures > 0 || m.loop_slots > 0;
    let start_floor: usize = if at > m.plan.min_behind_bytes {
        at
    } else {
        m.plan.min_behind_bytes
    };
    let mut scan_from = start_floor;
    while scan_from < hay.len() {
        let k: usize = match pcre_lit_find_scratch(&m.plan.anchor.lit, hay, scan_from, sc) {
            ScanStep::Hit { end } => end,
            ScanStep::Miss => {
                return false;
            }
            ScanStep::OverBudget => {
                sc.trail.clear();
                if has_state {
                    pcre_reset_slots(sc);
                }
                return false;
            }
        };
        if let Some(win) = pcre_anchor_window(m, hay, k, start_floor) {
            let mut p = win.lo;
            while p < win.hi {
                let out = pcre_run_sub_scratch(m, hay, 0, p, p, None, sc, 0);
                match out {
                    ExecOutcome::Matched => {
                        return true;
                    }
                    ExecOutcome::BudgetExceeded => {
                        sc.trail.clear();
                        if has_state {
                            pcre_reset_slots(sc);
                        }
                        sc.budget_hit = true;
                        return false;
                    }
                    ExecOutcome::NoMatch => {
                        sc.trail.clear();
                        if has_state {
                            pcre_reset_slots(sc);
                        }
                    }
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
pub(crate) fn pcre_search_into_scratch(
    m: &PcreMatcher,
    hay: &[u8],
    from: usize,
    sc: &mut PcreScratch,
) -> bool {
    // A search can start here directly (`find_at`, `captures_at`, `has_multiline_match`), so the
    // cumulative ceilings are set from this haystack and program, not from a previous search.
    pcre_clear_budget(sc, hay.len(), m.ops.len());
    pcre_search_with_budget(m, hay, from, sc)
}

/// Same as `pcre_search_into_scratch` without resetting the caller's cumulative budget.
pub(crate) fn pcre_search_with_budget(
    m: &PcreMatcher,
    hay: &[u8],
    from: usize,
    sc: &mut PcreScratch,
) -> bool {
    pcre_ensure_slots(m, sc);
    sc.search_start = from;
    sc.trail.clear();
    sc.choices.clear();
    let has_state = m.active_captures > 0 || m.loop_slots > 0;
    if has_state {
        pcre_reset_slots(sc);
    }
    if hay.len() < m.plan.min_line_bytes {
        return false;
    }
    let mut pos = pcre_first_pos(m, hay, from);
    if pos > hay.len() {
        return false;
    }
    if m.anchored {
        if pos > 0 || hay.len() < m.plan.min_match_bytes {
            return false;
        }
        if pos < hay.len() && !m.plan.start_mask.allows(hay[pos]) {
            return false;
        }
        if !pcre_pos_masks_ok(m.plan.pos_masks, hay, 0) {
            return false;
        }
        let out = pcre_run_sub_scratch(m, hay, 0, 0, 0, None, sc, 0);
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
        if pos != from || hay.len() - pos < m.plan.min_match_bytes {
            return false;
        }
        if pos < hay.len() && !m.plan.start_mask.allows(hay[pos]) {
            return false;
        }
        if !pcre_pos_masks_ok(m.plan.pos_masks, hay, pos) {
            return false;
        }
        let out = pcre_run_sub_scratch(m, hay, 0, pos, pos, None, sc, 0);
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
    let min_m = m.plan.min_match_bytes;
    let smask = m.plan.start_mask;
    let pm = m.plan.pos_masks;
    let covers = m.lit_covers_masks;
    let skip_pc = m.lit_skip_pc;
    let skip_b = m.lit_skip_bytes;
    let mut skip_checked: usize = 0;
    loop {
        match &m.plan.start_scan {
            PcreStartScan::Lit { lit, behind_shift } => {
                if pos < *behind_shift {
                    pos = *behind_shift;
                }
                if pos > hay.len() {
                    return false;
                }
                let hit: usize = match pcre_lit_find_scratch(lit, hay, pos - *behind_shift, sc) {
                    ScanStep::Hit { end } => end,
                    ScanStep::Miss => {
                        return false;
                    }
                    ScanStep::OverBudget => {
                        sc.trail.clear();
                        if has_state {
                            pcre_reset_slots(sc);
                        }
                        return false;
                    }
                };
                if hit >= hay.len() || *behind_shift > hay.len() - hit {
                    return false;
                }
                pos = hit + *behind_shift;
            }
            PcreStartScan::Skip { kind } => {
                let hit = skip_next(*kind, hay, pos);
                if hit >= hay.len() {
                    return false;
                }
                pos = hit;
            }
            PcreStartScan::WordStart { .. } => {
                let hit = pcre_next_word_start(hay, pos);
                if hit >= hay.len() {
                    return false;
                }
                pos = hit;
            }
            PcreStartScan::None => {}
        }
        if hay.len() - pos < min_m {
            return false;
        }
        let mut quick_ok = covers;
        if !quick_ok {
            quick_ok = true;
            if pos < hay.len() && !smask.allows(hay[pos]) {
                quick_ok = false;
            } else if pm.len > 0 && !pcre_pos_masks_ok(pm, hay, pos) {
                quick_ok = false;
            }
        }
        if quick_ok {
            let out = pcre_run_sub_scratch(m, hay, skip_pc, pos + skip_b, pos, None, sc, 0);
            match out {
                ExecOutcome::Matched => {
                    return true;
                }
                ExecOutcome::BudgetExceeded => {
                    sc.trail.clear();
                    if has_state {
                        pcre_reset_slots(sc);
                    }
                    sc.budget_hit = true;
                    return false;
                }
                ExecOutcome::NoMatch => {}
            }
            sc.trail.clear();
            if has_state {
                pcre_reset_slots(sc);
            }
            if !pcre_next_attempt(sc) {
                return false;
            }
        }
        if pos >= hay.len() {
            return false;
        }
        if let Some(skip_to) = pcre_run_skip(m, hay, pos, &mut skip_checked) {
            if skip_to >= hay.len() {
                return false;
            }
            pos = skip_to;
            continue;
        }
        pos = pcre_step(m, hay, pos);
    }
}
