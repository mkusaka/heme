//! PikeVM thread-list core (alphabet-class and raw-byte stepping, work-buffer and generation
//! tracking, `pike_add_thread*`, `pike_exec_raw`, and `pike_exec`) for `pkg/regex/pike.blood`.
use crate::*;

/// Decode and classify the UTF-8 scalar at `d[at..]`; returns `width == 0` on ill-formed bytes.
#[inline]
pub(crate) fn pike_step(alpha: &Alphabet, d: &[u8], at: usize) -> WideStep {
    let b = d[at];
    if b < 128 {
        return WideStep {
            width: 1,
            cls: alpha.ascii[b as usize] as usize,
        };
    }
    let width = match_utf8(d, at);
    if width < 2 {
        if !alpha.raw_ill {
            return WideStep {
                width: 0,
                cls: PIKE_CLS_NONE,
            };
        }
        if alpha.pages.is_empty() {
            return WideStep {
                width: 1,
                cls: alpha.cells[0] as usize,
            };
        }
        let sc = (b as usize).wrapping_add(0xdc00);
        return WideStep {
            width: 1,
            cls: alpha.cells[((alpha.pages[sc >> 8] as usize) << 8) | (sc & 255)] as usize,
        };
    }
    if alpha.pages.is_empty() {
        return WideStep {
            width,
            cls: alpha.cells[0] as usize,
        };
    }
    let c1 = (d[at.wrapping_add(1)] & 63) as usize;
    let sc: usize = if width == 2 {
        (((b & 31) as usize) << 6) | c1
    } else if width == 3 {
        (((b & 15) as usize) << 12) | (c1 << 6) | (d[at.wrapping_add(2)] & 63) as usize
    } else {
        (((b & 7) as usize) << 18)
            | (c1 << 12)
            | (((d[at.wrapping_add(2)] & 63) as usize) << 6)
            | (d[at.wrapping_add(3)] & 63) as usize
    };
    WideStep {
        width,
        cls: alpha.cells[((alpha.pages[sc >> 8] as usize) << 8) | (sc & 255)] as usize,
    }
}

/// Class of the valid UTF-8 scalar ending immediately at `pos`, or `PIKE_CLS_NONE`.
pub(crate) fn pike_prev_cls(alpha: &Alphabet, d: &[u8], pos: usize) -> usize {
    if pos == 0 {
        return PIKE_CLS_NONE;
    }
    let mut p = pos - 1;
    let mut back: usize = 0;
    while p > 0 && back < 3 && (d[p] & 192) == 128 {
        p -= 1;
        back += 1;
    }
    let ws = pike_step(alpha, d, p);
    if ws.width == pos - p {
        ws.cls
    } else {
        PIKE_CLS_NONE
    }
}

/// Class of the scalar `regex-automata`'s `decode_last` decides for the bytes ending at `pos`:
/// the same walk back over at most three continuation bytes, but that scalar need not end exactly
/// at `pos` (`abc\x80` still reads `c`), and `PIKE_CLS_NONE` when no scalar starts there.
pub(crate) fn pike_prev_dl(alpha: &Alphabet, d: &[u8], pos: usize) -> usize {
    if pos == 0 {
        return PIKE_CLS_NONE;
    }
    let mut p = pos - 1;
    let mut back: usize = 0;
    while p > 0 && back < 3 && (d[p] & 192) == 128 {
        p -= 1;
        back += 1;
    }
    let b = d[p];
    if b < 128 {
        return alpha.ascii[b as usize] as usize;
    }
    let ws = pike_step(alpha, d, p);
    if ws.width == 0 || p + ws.width > pos {
        PIKE_CLS_NONE
    } else {
        ws.cls
    }
}

/// Grow `w`'s reusable arrays only if smaller than required (no-op on warm reuse).
pub(crate) fn pike_ensure_work(prog: &PikeProg, w: &mut PikeWork, nslots: usize) {
    let nops = prog.ops.len();
    if w.seen.len() < nops {
        w.seen.reserve(nops - w.seen.len());
    }
    while w.seen.len() < nops {
        w.seen.push(0);
    }
    if w.nxt_seen.len() < nops {
        w.nxt_seen.reserve(nops - w.nxt_seen.len());
    }
    while w.nxt_seen.len() < nops {
        w.nxt_seen.push(0);
    }
    if w.scratch.len() < nslots {
        w.scratch.reserve(nslots - w.scratch.len());
    }
    while w.scratch.len() < nslots {
        w.scratch.push(PIKE_UNSET);
    }
    if w.best_slots.len() < nslots {
        w.best_slots.reserve(nslots - w.best_slots.len());
    }
    while w.best_slots.len() < nslots {
        w.best_slots.push(PIKE_UNSET);
    }
}

#[inline]
pub(crate) fn pike_bump_gen(seen: &mut [u32], gen_: &mut u32) -> u32 {
    if *gen_ >= 0xffff_fffe {
        for i in 0..seen.len() {
            seen[i] = 0;
        }
        *gen_ = 1;
    } else {
        *gen_ += 1;
    }
    *gen_
}

/// A seed is the only writer of group zero's start. Earlier starts have already
/// completed their closure at this byte; if one reached the entry instruction,
/// a fresh start cannot win at it. Re-entry *inside* a closure still uses Loop.exit.
#[inline]
pub(crate) fn pike_seed(w: &mut PikeWork, entry: u32, at: usize, nslots: usize) -> bool {
    if w.seen[entry as usize] == w.gen_ {
        return false;
    }
    if nslots > 0 {
        w.scratch[0] = at;
        for s in 1..nslots {
            w.scratch[s] = PIKE_UNSET;
        }
    }
    true
}

/// Only a winning thread needs the end of group zero. An empty-match probe has
/// no slots at all.
#[inline]
pub(crate) fn pike_accept(w: &mut PikeWork, at: usize, nslots: usize) {
    if nslots == 0 {
        return;
    }
    w.best_slots[0] = w.scratch[0];
    w.best_slots[1] = at;
    for s in 2..nslots {
        w.best_slots[s] = w.scratch[s];
    }
}

#[inline]
pub(crate) fn pike_accept_longest(w: &mut PikeWork, lo: usize, at: usize, nslots: usize) {
    if nslots == 0 {
        return;
    }
    w.best_slots[0] = lo;
    if nslots >= 2 {
        w.best_slots[1] = at;
    }
}

/// Iterative DFS epsilon closure from `start_pc` at byte `at`. Uses an undo stack for `Save` so
/// non-saving `Fork`s copy zero capture slots. Returns `true` if a `Match` was recorded.
pub(crate) fn pike_add_thread(
    prog: &PikeProg,
    w: &mut PikeWork,
    ops: &[PikeOp],
    d: &[u8],
    start_pc: u32,
    at: usize,
    prev_cls: usize,
    prev_dl: usize,
    next_cls: usize,
    nslots: usize,
    full: bool,
) -> bool {
    w.stack_pc.clear();
    w.undo_slot.clear();
    w.undo_val.clear();
    w.stack_pc.push(start_pc);
    let longest = prog.longest && !full && nslots == 2;
    let mut found = false;
    let gen_ = w.gen_;
    while let Some(pc) = w.stack_pc.pop() {
        if pc == PIKE_UNDO_TAG {
            let sl = w.undo_slot.pop().unwrap() as usize;
            let old = w.undo_val.pop().unwrap();
            w.scratch[sl] = old;
            continue;
        }
        let pcu = pc as usize;
        if w.seen[pcu] == gen_ {
            if let PikeOp::Loop { exit, .. } = ops[pcu] {
                w.stack_pc.push(exit);
            }
            continue;
        }
        w.seen[pcu] = gen_;
        match ops[pcu] {
            PikeOp::Match => {
                if !full || at == d.len() {
                    if !longest {
                        pike_accept(w, at, nslots);
                        return true;
                    }
                    found = true;
                }
            }
            PikeOp::Sym { mask, .. } => {
                // Only a symbol that matches the scalar at `at` can advance; keep its
                // capture copy off the dead branch. `seen` was stamped above, so revisits
                // still collapse identically.
                if next_cls < 64 && (mask.wrapping_shr(next_cls as u32) & 1) != 0 {
                    w.cur_pc.push(pc);
                    for s in 0..nslots {
                        w.cur_slots.push(w.scratch[s]);
                    }
                }
            }
            PikeOp::Fork { first, second } => {
                w.stack_pc.push(second);
                w.stack_pc.push(first);
            }
            PikeOp::Loop { first, second, .. } => {
                w.stack_pc.push(second);
                w.stack_pc.push(first);
            }
            PikeOp::Save { slot, to } => {
                let sl = slot as usize;
                if sl < nslots {
                    w.undo_slot.push(slot);
                    w.undo_val.push(w.scratch[sl]);
                    w.stack_pc.push(PIKE_UNDO_TAG);
                    w.scratch[sl] = at;
                }
                w.stack_pc.push(to);
            }
            PikeOp::Assert { kind, to } => {
                if pike_assertion(kind, d, at) {
                    w.stack_pc.push(to);
                }
            }
            PikeOp::Ahead { mask, inv, to } => {
                let ok = if next_cls <= prog.eof_cls {
                    (mask.wrapping_shr(next_cls as u32) & 1) != 0
                } else {
                    inv
                };
                if ok {
                    w.stack_pc.push(to);
                }
            }
            PikeOp::WordBound {
                mask,
                kind,
                unicode,
                to,
            } => {
                let pc: usize = if unicode { prev_dl } else { prev_cls };
                let pw = pc < prog.eof_cls && (mask.wrapping_shr(pc as u32) & 1) != 0;
                let nw = next_cls < prog.eof_cls && (mask.wrapping_shr(next_cls as u32) & 1) != 0;
                let ok = match kind {
                    WordBoundKind::Boundary => pw != nw,
                    WordBoundKind::NotBoundary => {
                        if unicode {
                            let prev_ok = at == 0 || prev_dl < prog.eof_cls;
                            let next_ok = at == d.len() || next_cls < prog.eof_cls;
                            prev_ok && next_ok && pw == nw
                        } else {
                            pw == nw
                        }
                    }
                    WordBoundKind::Start => !pw && nw,
                    WordBoundKind::End => pw && !nw,
                    WordBoundKind::StartHalf => !pw,
                    WordBoundKind::EndHalf => !nw,
                };
                if ok {
                    w.stack_pc.push(to);
                }
            }
            PikeOp::PrevNotWord { mask, inv, to } => {
                // `PIKE_CLS_NONE` is an ill-formed byte: non-word only where `inv` says so, since
                // byte-mode (`--no-unicode`) boundaries read raw bytes and Unicode ones refuse them.
                let ok = at == 0
                    || (inv && prev_cls == PIKE_CLS_NONE)
                    || (prev_cls < prog.eof_cls && (mask.wrapping_shr(prev_cls as u32) & 1) == 0);
                if ok {
                    w.stack_pc.push(to);
                }
            }
            PikeOp::NextNotWord { mask, inv, to } => {
                let ok = (inv && next_cls == PIKE_CLS_NONE)
                    || (next_cls <= prog.eof_cls && (mask.wrapping_shr(next_cls as u32) & 1) == 0);
                if ok {
                    w.stack_pc.push(to);
                }
            }
            _ => {}
        }
    }
    found
}

#[inline]
pub(crate) fn pike_is_ascii_word(b: u8) -> bool {
    is_ascii_word_byte(b)
}

#[inline]
pub(crate) fn pike_raw_decode_utf8(d: &[u8], at: usize) -> (u32, usize) {
    if at >= d.len() {
        return (0, 0);
    }
    let b = d[at];
    if b < 128 {
        return (b as u32, 1);
    }
    let w = match_utf8(d, at);
    if w < 2 {
        return (0, 0);
    }
    let c1 = (d[at.wrapping_add(1)] & 63) as u32;
    let sc: u32 = if w == 2 {
        (((b & 31) as u32) << 6) | c1
    } else if w == 3 {
        (((b & 15) as u32) << 12) | (c1 << 6) | (d[at.wrapping_add(2)] & 63) as u32
    } else {
        (((b & 7) as u32) << 18)
            | (c1 << 12)
            | (((d[at.wrapping_add(2)] & 63) as u32) << 6)
            | (d[at.wrapping_add(3)] & 63) as u32
    };
    (sc, w)
}

/// Evaluate `(valid, is_word)` for the scalar/byte ending at `at` in `d`.
/// When `decode_last` is true (Unicode `\b`/`\B`), stray continuation bytes inherit the preceding
/// scalar within `decode_last`'s 3-byte lookback (`p + w <= at`); when false (`-w`/`PrevNotWord`),
/// the scalar must end strictly at `at`.
pub(crate) fn pike_raw_prev_word(
    d: &[u8],
    at: usize,
    unicode: bool,
    decode_last: bool,
) -> (bool, bool) {
    if at == 0 {
        return (true, false);
    }
    let lb = d[at - 1];
    if !unicode || lb < 128 {
        return (true, pike_is_ascii_word(lb));
    }
    let mut p = at - 1;
    let mut back: usize = 0;
    while p > 0 && back < 3 && (d[p] & 192) == 128 {
        p -= 1;
        back += 1;
    }
    let (sc, w) = pike_raw_decode_utf8(d, p);
    if w > 0
        && (if decode_last {
            p + w <= at
        } else {
            p + w == at
        })
    {
        (true, is_word_scalar(sc))
    } else {
        (false, false)
    }
}

/// Evaluate `(valid, is_word)` for the scalar/byte starting at `at` in `d`.
pub(crate) fn pike_raw_next_word(d: &[u8], at: usize, unicode: bool) -> (bool, bool) {
    if at >= d.len() {
        return (true, false);
    }
    let rb = d[at];
    if !unicode || rb < 128 {
        return (true, pike_is_ascii_word(rb));
    }
    let (sc, w) = pike_raw_decode_utf8(d, at);
    if w > 0 {
        (true, is_word_scalar(sc))
    } else {
        (false, false)
    }
}

pub(crate) fn pike_raw_set_matches_at(s: &Set, d: &[u8], at: usize, raw_ill: bool) -> bool {
    if at >= d.len() {
        return false;
    }
    let b = d[at];
    if b < 128 {
        return pat_holds(s, b as usize);
    }
    if pat_holds(s, PAT_RAW_BASE + (b as usize - 128)) {
        return true;
    }
    let (sc, w) = pike_raw_decode_utf8(d, at);
    if w > 0 {
        return pat_holds(s, sc as usize);
    }
    raw_ill && align_utf8_ceil(d, at) == at && pat_holds(s, 0xdc00 + b as usize)
}

pub(crate) fn pike_add_thread_raw(
    prog: &PikeProg,
    w: &mut PikeWork,
    ops: &[PikeOp],
    d: &[u8],
    start_pc: u32,
    at: usize,
    nslots: usize,
    full: bool,
) -> bool {
    w.stack_pc.clear();
    w.undo_slot.clear();
    w.undo_val.clear();
    w.stack_pc.push(start_pc);
    let longest = prog.longest && !full && nslots == 2;
    let mut found = false;
    let gen_ = w.gen_;
    while let Some(pc) = w.stack_pc.pop() {
        if pc == PIKE_UNDO_TAG {
            let sl = w.undo_slot.pop().unwrap() as usize;
            let old = w.undo_val.pop().unwrap();
            w.scratch[sl] = old;
            continue;
        }
        let pcu = pc as usize;
        if w.seen[pcu] == gen_ {
            if let PikeOp::Loop { exit, .. } = ops[pcu] {
                w.stack_pc.push(exit);
            }
            continue;
        }
        w.seen[pcu] = gen_;
        match ops[pcu] {
            PikeOp::Match => {
                if !full || at == d.len() {
                    if !longest {
                        pike_accept(w, at, nslots);
                        return true;
                    }
                    found = true;
                }
            }
            PikeOp::ByteSym { set_id, .. } => {
                // Filter raw-byte branches against `d[at]` before copying capture slots.
                if at < d.len() && byte_mask256_holds(prog.byte_sets[set_id as usize], d[at]) {
                    w.cur_pc.push(pc);
                    for s in 0..nslots {
                        w.cur_slots.push(w.scratch[s]);
                    }
                }
            }
            PikeOp::IllByteSym { set_id, .. } => {
                if at < d.len()
                    && byte_mask256_holds(prog.byte_sets[set_id as usize], d[at])
                    && match_utf8(d, at) == 0
                    && align_utf8_ceil(d, at) == at
                {
                    w.cur_pc.push(pc);
                    for s in 0..nslots {
                        w.cur_slots.push(w.scratch[s]);
                    }
                }
            }
            PikeOp::Fork { first, second } => {
                w.stack_pc.push(second);
                w.stack_pc.push(first);
            }
            PikeOp::Loop { first, second, .. } => {
                w.stack_pc.push(second);
                w.stack_pc.push(first);
            }
            PikeOp::Save { slot, to } => {
                let sl = slot as usize;
                if sl < nslots {
                    w.undo_slot.push(slot);
                    w.undo_val.push(w.scratch[sl]);
                    w.stack_pc.push(PIKE_UNDO_TAG);
                    w.scratch[sl] = at;
                }
                w.stack_pc.push(to);
            }
            PikeOp::Assert { kind, to } => {
                if pike_assertion(kind, d, at) {
                    w.stack_pc.push(to);
                }
            }
            PikeOp::RawNot {
                set_id,
                reject_ill,
                to,
            } => {
                let bad_utf8 = reject_ill && at < d.len() && d[at] >= 128 && match_utf8(d, at) == 0;
                if !bad_utf8
                    && !pike_raw_set_matches_at(
                        &prog.raw_not_sets[set_id as usize],
                        d,
                        at,
                        prog.raw_ill,
                    )
                {
                    w.stack_pc.push(to);
                }
            }
            PikeOp::RawWordBound { unicode, kind, to } => {
                let (pv, pw) = pike_raw_prev_word(d, at, unicode, unicode);
                let (nv, nw) = pike_raw_next_word(d, at, unicode);
                let ok = match kind {
                    WordBoundKind::Boundary => pw != nw,
                    WordBoundKind::NotBoundary => {
                        if unicode {
                            pv && nv && pw == nw
                        } else {
                            pw == nw
                        }
                    }
                    WordBoundKind::Start => !pw && nw,
                    WordBoundKind::End => pw && !nw,
                    WordBoundKind::StartHalf => !pw,
                    WordBoundKind::EndHalf => !nw,
                };
                if ok {
                    w.stack_pc.push(to);
                }
            }
            PikeOp::RawPrevNotWord { unicode, to } => {
                let (pv, pw) = pike_raw_prev_word(d, at, unicode, false);
                if pv && !pw {
                    w.stack_pc.push(to);
                }
            }
            PikeOp::RawNextNotWord { unicode, to } => {
                let (nv, nw) = pike_raw_next_word(d, at, unicode);
                if nv && !nw {
                    w.stack_pc.push(to);
                }
            }
            _ => {}
        }
    }
    found
}

pub(crate) fn pike_exec_raw(
    prog: &PikeProg,
    w: &mut PikeWork,
    d: &[u8],
    from: usize,
    nslots: usize,
    full: bool,
    start_only: bool,
    raw_from: bool,
) -> bool {
    if from > d.len() || prog.ops.is_empty() {
        return false;
    }
    if (prog.anchored || full) && from > 0 {
        return false;
    }
    if d.len().wrapping_sub(from) < prog.min_bytes {
        return false;
    }
    pike_ensure_work(prog, w, nslots);
    w.raw_cur_pc.clear();
    w.raw_cur_slots.clear();
    for s in 0..nslots {
        w.best_slots[s] = PIKE_UNSET;
    }
    let ops = &prog.ops[..];
    let bsets = &prog.byte_sets[..];
    let anchored = prog.anchored || full || start_only;
    let use_inner = !anchored && inner_ready(prog.inner, d, from);
    let use_lead = !anchored && !use_inner && !matches!(prog.lead, LeadSkip::None);
    let use_skip = !anchored && !use_inner && !use_lead && !matches!(prog.skip, SkipKind::None);
    let min_b = inner_min_before(prog.inner);
    let lead_lit = prog.lead_lit.as_bytes();
    let mut has_hit = false;
    let mut next_hit: usize = 0;
    let mut matched = false;
    let mut at = from;
    loop {
        if !anchored && !matched && w.raw_cur_pc.is_empty() && at < d.len() {
            let mut jump = at;
            if let Some(td) = &prog.teddy {
                jump = td.find_candidate_at(d, at);
                if jump >= d.len() {
                    break;
                }
            } else if use_inner && (!has_hit || at.wrapping_add(min_b) > next_hit) {
                let hit = inner_find_hit(prog.inner, d, at);
                if hit >= d.len() {
                    break;
                }
                has_hit = true;
                next_hit = hit;
                jump = inner_start_floor(prog.inner, d, at, hit);
            } else if use_lead {
                jump = lead_next(prog.lead, lead_lit, d, at);
                if jump >= d.len() {
                    break;
                }
            } else if use_skip && !skip_hits_byte(prog.skip, d[at]) {
                jump = skip_next(prog.skip, d, at.wrapping_add(1));
                if jump >= d.len() {
                    break;
                }
            }
            if jump > at {
                at = jump;
            }
            if d.len().wrapping_sub(at) < prog.min_bytes {
                break;
            }
        }
        w.gen_ = pike_bump_gen(&mut w.seen, &mut w.gen_);
        w.cur_pc.clear();
        w.cur_slots.clear();
        let longest = prog.longest && !full && nslots == 2;
        let nraw = w.raw_cur_pc.len();
        for ti in 0..nraw {
            let base = ti.wrapping_mul(nslots);
            let lo: usize = if longest { w.raw_cur_slots[base] } else { 0 };
            if longest && matched && lo > w.best_slots[0] {
                break;
            }
            for s in 0..nslots {
                w.scratch[s] = w.raw_cur_slots[base.wrapping_add(s)];
            }
            if pike_add_thread_raw(prog, w, ops, d, w.raw_cur_pc[ti], at, nslots, full) {
                if !longest {
                    matched = true;
                    break;
                }
                if !matched
                    || lo < w.best_slots[0]
                    || (lo == w.best_slots[0] && at > w.best_slots[1])
                {
                    pike_accept_longest(w, lo, at, nslots);
                }
                matched = true;
            }
        }
        // UTF-8 lowering is an implementation detail. A scalar search must not seed
        // an empty match between continuation bytes, even on the byte machine.
        if !matched
            && (!anchored || at == from)
            && ((raw_from && !prog.raw_ill) || prog.byte_mode || align_utf8_ceil(d, at) == at)
            && pike_seed(w, prog.start, at, nslots)
            && pike_add_thread_raw(prog, w, ops, d, prog.start, at, nslots, full)
        {
            if longest {
                pike_accept_longest(w, at, at, nslots);
            }
            matched = true;
        }
        if matched && nslots == 0 {
            return true;
        }
        if at >= d.len() {
            break;
        }
        if w.cur_pc.is_empty() && (matched || anchored) {
            break;
        }
        w.raw_nxt_pc.clear();
        w.raw_nxt_slots.clear();
        w.nxt_gen = pike_bump_gen(&mut w.nxt_seen, &mut w.nxt_gen);
        let ngen = w.nxt_gen;
        let cur_b = d[at];
        let ncur = w.cur_pc.len();
        for ti in 0..ncur {
            match ops[w.cur_pc[ti] as usize] {
                PikeOp::ByteSym { set_id, to } => {
                    if byte_mask256_holds(bsets[set_id as usize], cur_b)
                        && w.nxt_seen[to as usize] != ngen
                    {
                        w.nxt_seen[to as usize] = ngen;
                        w.raw_nxt_pc.push(to);
                        let base = ti.wrapping_mul(nslots);
                        for s in 0..nslots {
                            w.raw_nxt_slots.push(w.cur_slots[base.wrapping_add(s)]);
                        }
                    }
                }
                PikeOp::IllByteSym { to, .. } if w.nxt_seen[to as usize] != ngen => {
                    w.nxt_seen[to as usize] = ngen;
                    w.raw_nxt_pc.push(to);
                    let base = ti.wrapping_mul(nslots);
                    for s in 0..nslots {
                        w.raw_nxt_slots.push(w.cur_slots[base.wrapping_add(s)]);
                    }
                }
                _ => {}
            }
        }
        let tmp_pc = std::mem::take(&mut w.raw_cur_pc);
        w.raw_cur_pc = std::mem::take(&mut w.raw_nxt_pc);
        w.raw_nxt_pc = tmp_pc;
        let tmp_sl = std::mem::take(&mut w.raw_cur_slots);
        w.raw_cur_slots = std::mem::take(&mut w.raw_nxt_slots);
        w.raw_nxt_slots = tmp_sl;
        if w.raw_cur_pc.is_empty() && (matched || anchored) {
            break;
        }
        at = at.wrapping_add(1);
    }
    matched
}

#[inline]
pub(crate) fn pike_ascii_guard(
    op: PikeOp,
    eof: usize,
    d: &[u8],
    at: usize,
    prev_cls: usize,
    next_cls: usize,
) -> Option<u32> {
    match op {
        PikeOp::Assert { kind, to } => {
            if pike_assertion(kind, d, at) {
                Some(to)
            } else {
                None
            }
        }
        PikeOp::Ahead { mask, to, .. } => {
            if (mask.wrapping_shr(next_cls as u32) & 1) != 0 {
                Some(to)
            } else {
                None
            }
        }
        PikeOp::PrevNotWord { mask, to, .. } => {
            if at == 0 || (mask.wrapping_shr(prev_cls as u32) & 1) == 0 {
                Some(to)
            } else {
                None
            }
        }
        PikeOp::NextNotWord { mask, to, .. } => {
            if (mask.wrapping_shr(next_cls as u32) & 1) == 0 {
                Some(to)
            } else {
                None
            }
        }
        PikeOp::WordBound { mask, kind, to, .. } => {
            let pw = prev_cls < eof && (mask.wrapping_shr(prev_cls as u32) & 1) != 0;
            let nw = next_cls < eof && (mask.wrapping_shr(next_cls as u32) & 1) != 0;
            let ok = match kind {
                WordBoundKind::Boundary => pw != nw,
                WordBoundKind::NotBoundary => pw == nw,
                WordBoundKind::Start => !pw && nw,
                WordBoundKind::End => pw && !nw,
                WordBoundKind::StartHalf => !pw,
                WordBoundKind::EndHalf => !nw,
            };
            if ok { Some(to) } else { None }
        }
        _ => None,
    }
}

/// Bitmask probe for one-pass anchored capture: bit 0 = consumes `next_cls`, bit 1 = reaches `Match`, 3 = unknown.
pub(crate) fn pike_onepass_probe(
    ops: &[PikeOp],
    eof: usize,
    d: &[u8],
    pc: u32,
    at: usize,
    prev_cls: usize,
    next_cls: usize,
    depth: usize,
) -> u8 {
    let mut cur = pc;
    let mut dd = depth;
    while dd < 12 {
        let op = ops[cur as usize];
        match op {
            PikeOp::Match => {
                return 2;
            }
            PikeOp::Sym { mask, .. } => {
                return if at < d.len()
                    && next_cls < eof
                    && (mask.wrapping_shr(next_cls as u32) & 1) != 0
                {
                    1
                } else {
                    0
                };
            }
            PikeOp::Save { to, .. } => {
                cur = to;
                dd = dd.wrapping_add(1);
            }
            PikeOp::Fork { first, second } | PikeOp::Loop { first, second, .. } => {
                let r1 = pike_onepass_probe(
                    ops,
                    eof,
                    d,
                    first,
                    at,
                    prev_cls,
                    next_cls,
                    dd.wrapping_add(1),
                );
                if r1 == 3 {
                    return 3;
                }
                return r1
                    | pike_onepass_probe(
                        ops,
                        eof,
                        d,
                        second,
                        at,
                        prev_cls,
                        next_cls,
                        dd.wrapping_add(1),
                    );
            }
            PikeOp::Assert { .. }
            | PikeOp::Ahead { .. }
            | PikeOp::WordBound { .. }
            | PikeOp::PrevNotWord { .. }
            | PikeOp::NextNotWord { .. } => {
                match pike_ascii_guard(op, eof, d, at, prev_cls, next_cls) {
                    Some(nxt) => {
                        cur = nxt;
                        dd = dd.wrapping_add(1);
                    }
                    None => {
                        return 0;
                    }
                }
            }
            _ => {
                return 3;
            }
        }
    }
    3
}

/// Speculative single-thread anchored leftmost-first capture execution for ASCII matches into a
/// caller-owned 16-slot stack array (zero heap allocation). Returns `false` on ambiguity/non-ASCII/dead-end.
pub(crate) fn pike_try_onepass_slots(
    prog: &PikeProg,
    alpha: &Alphabet,
    d: &[u8],
    lo: usize,
    nslots: usize,
    slots: &mut [usize; 16],
) -> bool {
    if prog.raw_bytes || prog.longest || prog.run.is_some() || prog.ops.is_empty() || lo > d.len() {
        return false;
    }
    if (prog.anchored && lo > 0) || d.len().wrapping_sub(lo) < prog.min_bytes {
        return false;
    }
    let eof = prog.eof_cls;
    let mut prev_cls: usize = if lo == 0 {
        PIKE_CLS_NONE
    } else if d[lo.wrapping_sub(1)] < 128 {
        alpha.ascii[d[lo.wrapping_sub(1)] as usize] as usize
    } else {
        return false;
    };
    if nslots > 0 {
        slots[0] = lo;
    }
    let ops = &prog.ops[..];
    let mut pc = prog.start;
    let mut at = lo;
    let mut eps: usize = 0;
    let mut next_cls: usize = if at >= d.len() {
        eof
    } else if d[at] < 128 {
        alpha.ascii[d[at] as usize] as usize
    } else {
        return false;
    };
    loop {
        let op = ops[pc as usize];
        match op {
            PikeOp::Sym { mask, to } => {
                if next_cls >= eof || (mask.wrapping_shr(next_cls as u32) & 1) == 0 {
                    return false;
                }
                prev_cls = next_cls;
                at = at.wrapping_add(1);
                pc = to;
                eps = 0;
                if at >= d.len() {
                    next_cls = eof;
                } else {
                    let nb = d[at];
                    if nb >= 128 {
                        return false;
                    }
                    next_cls = alpha.ascii[nb as usize & 127] as usize;
                }
            }
            PikeOp::Save { slot, to } => {
                let su = slot as usize;
                if su < nslots {
                    slots[su & 15] = at;
                }
                pc = to;
                eps = eps.wrapping_add(1);
                if eps > 64 {
                    return false;
                }
            }
            PikeOp::Match => {
                if nslots >= 2 {
                    slots[1] = at;
                }
                return true;
            }
            PikeOp::Fork { first, second } | PikeOp::Loop { first, second, .. } => {
                // Fast tight loop for greedy single-class self-loops (`[0-9]+`, `\w+`, etc.) whose exit
                // is either direct `Match` (after optional `Save`s) or a disjoint `Sym` class.
                if matches!(op, PikeOp::Loop { .. })
                    && let PikeOp::Sym { mask: lm, to: lto } = ops[first as usize]
                    && lto == pc
                {
                    let mut ex = second;
                    let mut ex_ok = false;
                    let mut ex_steps: usize = 0;
                    while ex_steps < 6 {
                        match ops[ex as usize] {
                            PikeOp::Save { to: nt, .. } => {
                                ex = nt;
                                ex_steps = ex_steps.wrapping_add(1);
                            }
                            PikeOp::Match => {
                                ex_ok = true;
                                break;
                            }
                            PikeOp::Sym { mask: em, .. } => {
                                ex_ok = (em & lm) == 0;
                                break;
                            }
                            _ => {
                                break;
                            }
                        }
                    }
                    if ex_ok {
                        while next_cls < eof && (lm.wrapping_shr(next_cls as u32) & 1) != 0 {
                            prev_cls = next_cls;
                            at = at.wrapping_add(1);
                            if at >= d.len() {
                                next_cls = eof;
                            } else {
                                let nb = d[at];
                                if nb >= 128 {
                                    return false;
                                }
                                next_cls = alpha.ascii[nb as usize & 127] as usize;
                            }
                        }
                        pc = second;
                        eps = 0;
                        continue;
                    }
                }
                eps = eps.wrapping_add(1);
                if eps > 64 {
                    return false;
                }
                let c1 = pike_onepass_probe(ops, eof, d, first, at, prev_cls, next_cls, 0);
                if c1 == 3 {
                    return false;
                }
                let c2 = pike_onepass_probe(ops, eof, d, second, at, prev_cls, next_cls, 0);
                if c2 == 3 {
                    return false;
                }
                if (c1 != 0 && c2 == 0) || (c1 == 1 && c2 == 2) || (c1 == 2 && c2 == 1) {
                    pc = first;
                } else if c1 == 0 && c2 != 0 {
                    pc = second;
                } else {
                    return false;
                }
            }
            _ => match pike_ascii_guard(op, eof, d, at, prev_cls, next_cls) {
                Some(nxt) => {
                    pc = nxt;
                    eps = eps.wrapping_add(1);
                    if eps > 64 {
                        return false;
                    }
                }
                None => {
                    return false;
                }
            },
        }
    }
}

/// Whether `cls` represents strictly the single ASCII byte `want` among `0..128`.
pub(crate) fn pike_solo_ascii(alpha: &Alphabet, want: u8, cls: usize) -> bool {
    for b in 0..128 {
        if b != want as usize && alpha.ascii[b] as usize == cls {
            return false;
        }
    }
    true
}

/// Extract a required ASCII literal prefix (`1..=16` bytes) starting at `start`, returning `(len, ends_match)`.
pub(crate) fn pike_extract_lit(
    ops: &[PikeOp],
    alpha: &Alphabet,
    eof: usize,
    wide_cls: usize,
    start: u32,
    lit: &mut [u8; 16],
) -> (u8, bool) {
    let mut llen: usize = 0;
    let mut cur = start;
    let mut steps: usize = 0;
    while steps < 24 {
        steps += 1;
        match ops[cur as usize] {
            PikeOp::Match => {
                return (llen as u8, true);
            }
            PikeOp::Save { slot, to: nxt } => {
                if slot >= 2 {
                    cur = nxt;
                } else {
                    break;
                }
            }
            PikeOp::Sym { mask: em, to: nxt } => {
                if llen >= 16 || em.count_ones() as usize != 1 {
                    break;
                }
                let ec = em.trailing_zeros() as usize;
                if ec >= eof || ec == wide_cls {
                    break;
                }
                let mut found_b: u8 = 0;
                let mut cnt: usize = 0;
                for b in 0..128 {
                    if alpha.ascii[b] as usize == ec {
                        found_b = b as u8;
                        cnt += 1;
                        if cnt > 1 {
                            break;
                        }
                    }
                }
                if cnt != 1 {
                    break;
                }
                lit[llen] = found_b;
                llen += 1;
                cur = nxt;
            }
            _ => {
                break;
            }
        }
    }
    (llen as u8, false)
}

/// Whether no symbol matches LF and every path from `start` to `Match` passes through `accel_pc`.
pub(crate) fn pike_sole_line(ops: &[PikeOp], start: u32, accel_pc: u32, nl_bit: usize) -> bool {
    assert!(ops.len() <= 256);
    for i in 0..ops.len() {
        match ops[i] {
            PikeOp::Sym { mask, .. } => {
                if (mask & nl_bit) != 0 {
                    return false;
                }
            }
            PikeOp::ByteSym { .. }
            | PikeOp::IllByteSym { .. }
            | PikeOp::RawNot { .. }
            | PikeOp::RawWordBound { .. }
            | PikeOp::RawPrevNotWord { .. }
            | PikeOp::RawNextNotWord { .. } => {
                return false;
            }
            _ => {}
        }
    }
    let mut vis: [bool; 256] = [false; 256];
    let mut stk: [u32; 256] = [0; 256];
    let mut sp: usize = 0;
    if (start as usize) < ops.len() && start != accel_pc {
        vis[start as usize & 255] = true;
        stk[0] = start;
        sp = 1;
    }
    while sp > 0 {
        sp -= 1;
        let pc = stk[sp & 255] as usize;
        let t0;
        let mut t1 = accel_pc;
        let mut t2 = accel_pc;
        match ops[pc] {
            PikeOp::Match => {
                return false;
            }
            PikeOp::Sym { to, .. }
            | PikeOp::Ahead { to, .. }
            | PikeOp::WordBound { to, .. }
            | PikeOp::PrevNotWord { to, .. }
            | PikeOp::NextNotWord { to, .. }
            | PikeOp::Save { to, .. }
            | PikeOp::Assert { to, .. } => {
                t0 = to;
            }
            PikeOp::Fork { first, second } => {
                t0 = first;
                t1 = second;
            }
            PikeOp::Loop {
                first,
                second,
                exit,
            } => {
                t0 = first;
                t1 = second;
                t2 = exit;
            }
            _ => {
                return false;
            }
        }
        if t0 != accel_pc && (t0 as usize) < ops.len() && !vis[t0 as usize & 255] {
            vis[t0 as usize & 255] = true;
            stk[sp & 255] = t0;
            sp += 1;
        }
        if t1 != accel_pc && (t1 as usize) < ops.len() && !vis[t1 as usize & 255] {
            vis[t1 as usize & 255] = true;
            stk[sp & 255] = t1;
            sp += 1;
        }
        if t2 != accel_pc && (t2 as usize) < ops.len() && !vis[t2 as usize & 255] {
            vis[t2 as usize & 255] = true;
            stk[sp & 255] = t2;
            sp += 1;
        }
    }
    true
}

/// Precompute at compile time whether `prog` holds a single dotstar self-loop to accelerate in `pike_exec`:
/// 1 = greedy `.*$` (LF), 2 = lazy `.*?lit` (non-LF), 3 = lazy `(?s).*?lit`, 4 = greedy `.*lit` (non-LF),
/// 5 = greedy `(?s).*lit`, 6 = lazy `.*?lit...` (non-LF), 7 = lazy `(?s).*?lit...`.
pub(crate) fn pike_init_accel(prog: &mut PikeProg, alpha: &Alphabet) {
    if prog.raw_bytes || prog.run.is_some() || prog.eof_cls == 0 || prog.eof_cls >= 64 {
        return;
    }
    let ops = &prog.ops[..];
    if ops.is_empty() || ops.len() > 256 {
        return;
    }
    let all_ne = (1 << prog.eof_cls) - 1;
    let nl_cls = alpha.ascii[10] as usize;
    let all_no_nl = all_ne ^ (1 << nl_cls);
    let solo_nl = pike_solo_ascii(alpha, 10, nl_cls);
    let flat_wide = alpha.pages.is_empty() && alpha.cells.len() <= 1;
    let wide_cls: usize = if alpha.cells.len() == 1 {
        alpha.cells[0] as usize
    } else {
        255
    };
    for i in 0..ops.len() {
        let pc0 = i as u32;
        let PikeOp::Loop { first, second, .. } = ops[i] else {
            continue;
        };
        if let PikeOp::Sym { mask, to } = ops[first as usize]
            && to == pc0
        {
            if mask == all_no_nl
                && solo_nl
                && let PikeOp::Assert {
                    kind: AssertKind::EndLine { crlf: false },
                    to: t2,
                } = ops[second as usize]
                && matches!(ops[t2 as usize], PikeOp::Match)
            {
                prog.accel_pc = pc0;
                prog.accel_kind = 1;
                return;
            }
            if flat_wide && (mask == all_ne || (mask == all_no_nl && solo_nl)) {
                let mut lit: [u8; 16] = [0; 16];
                let (raw_len, _em) =
                    pike_extract_lit(ops, alpha, prog.eof_cls, wide_cls, second, &mut lit);
                let mut llen = raw_len;
                if mask != all_ne {
                    for k in 0..16 {
                        if k >= llen as usize {
                            break;
                        }
                        if lit[k] == 10 {
                            llen = k as u8;
                            break;
                        }
                    }
                }
                if llen >= 1 {
                    prog.accel_pc = pc0;
                    prog.accel_kind = if mask == all_ne { 5 } else { 4 };
                    prog.accel_len = llen;
                    prog.accel_lit = lit;
                    prog.accel_sole_line = mask != all_ne
                        && !alpha.raw_ill
                        && pike_sole_line(ops, prog.start, pc0, 1 << nl_cls);
                    return;
                }
            }
        }
        if flat_wide
            && let PikeOp::Sym { mask, to } = ops[second as usize]
            && to == pc0
            && (mask == all_ne || (mask == all_no_nl && solo_nl))
        {
            let mut lit: [u8; 16] = [0; 16];
            let (mut llen, ends_match) =
                pike_extract_lit(ops, alpha, prog.eof_cls, wide_cls, first, &mut lit);
            if ends_match && llen >= 1 {
                prog.accel_pc = pc0;
                prog.accel_kind = if mask == all_ne { 3 } else { 2 };
                prog.accel_len = llen;
                prog.accel_lit = lit;
                return;
            }
            if mask != all_ne {
                for k in 0..16 {
                    if k >= llen as usize {
                        break;
                    }
                    if lit[k] == 10 {
                        llen = k as u8;
                        break;
                    }
                }
            }
            if llen >= 1 {
                prog.accel_pc = pc0;
                prog.accel_kind = if mask == all_ne { 7 } else { 6 };
                prog.accel_len = llen;
                prog.accel_lit = lit;
                prog.accel_sole_line = mask != all_ne
                    && !alpha.raw_ill
                    && pike_sole_line(ops, prog.start, pc0, 1 << nl_cls);
                return;
            }
        }
    }
}

#[inline]
pub(crate) fn pike_find_lit(
    d: &[u8],
    from: usize,
    to: usize,
    lit: &[u8; 16],
    llen: usize,
) -> usize {
    assert!(from <= to && to <= d.len() && (1..=16).contains(&llen));
    if llen == 1 {
        find_byte(d, from, to, lit[0])
    } else {
        find_run(d, from, to, &lit[..llen])
    }
}

/// Core linear-time `O(m * n)` PikeVM simulation over `d` starting at byte `from`.
/// When `full` is true, matches only the entire slice `0..d.len`.
/// When `start_only` is true, seeds `prog.start` only at `at == from` (DFA-prefiltered capture).
/// `raw_from` keeps `from` even on a continuation byte (a `[u8]` haystack is addressed in bytes).
pub(crate) fn pike_exec(
    prog: &PikeProg,
    alpha: &Alphabet,
    w: &mut PikeWork,
    d: &[u8],
    from: usize,
    nslots: usize,
    full: bool,
    start_only: bool,
    raw_from: bool,
) -> bool {
    if let Some(run) = &prog.run {
        let q = if full {
            RunQuery::Whole
        } else if nslots == 0 {
            RunQuery::Any
        } else if prog.longest && nslots == 2 {
            RunQuery::Longest
        } else {
            RunQuery::First
        };
        let Some(sp) = run_find(run, alpha, d, from, q) else {
            return false;
        };
        if start_only && sp.lo != from {
            return false;
        }
        if nslots == 0 {
            return true;
        }
        pike_ensure_work(prog, w, nslots);
        run_slots(run, d, sp, nslots, w);
        return true;
    }
    if prog.raw_bytes {
        return pike_exec_raw(prog, w, d, from, nslots, full, start_only, raw_from);
    }
    if from > d.len() || prog.ops.is_empty() {
        return false;
    }
    if (prog.anchored || full) && from > 0 {
        return false;
    }
    let start: usize = if (raw_from && !alpha.raw_ill) || prog.byte_mode {
        from
    } else {
        align_utf8_ceil(d, from)
    };
    if start_only && start != from {
        return false;
    }
    if d.len().wrapping_sub(start) < prog.min_bytes {
        return false;
    }
    pike_ensure_work(prog, w, nslots);
    w.raw_cur_pc.clear();
    w.raw_cur_slots.clear();
    for s in 0..nslots {
        w.best_slots[s] = PIKE_UNSET;
    }
    let ops = &prog.ops[..];
    let anchored = prog.anchored || full || start_only;
    let use_inner = !anchored && inner_ready(prog.inner, d, start);
    let use_lead = !anchored && !use_inner && !matches!(prog.lead, LeadSkip::None);
    let use_skip = !anchored && !use_inner && !use_lead && !matches!(prog.skip, SkipKind::None);
    let min_b = inner_min_before(prog.inner);
    let lead_lit = prog.lead_lit.as_bytes();
    let mut has_hit = false;
    let mut next_hit: usize = 0;
    let mut accel_until: usize = 0;
    let mut accel_nl_end: usize = 0;
    let mut accel_nl_valid = false;
    let mut matched = false;
    let start_line = matches!(
        ops[prog.start as usize],
        PikeOp::Assert {
            kind: AssertKind::StartLine { crlf: false },
            ..
        }
    );
    let nl_cls = alpha.ascii[10] as usize;
    let mut prev_cls = pike_prev_cls(alpha, d, start);
    let mut prev_dl = pike_prev_dl(alpha, d, start);
    let mut at = start;
    loop {
        if !anchored && !matched && w.raw_cur_pc.is_empty() && at < d.len() {
            let mut jump = at;
            if let Some(td) = &prog.teddy {
                jump = td.find_candidate_at(d, at);
                if jump >= d.len() {
                    break;
                }
            } else if use_inner && (!has_hit || at.wrapping_add(min_b) > next_hit) {
                let hit = inner_find_hit(prog.inner, d, at);
                if hit >= d.len() {
                    break;
                }
                has_hit = true;
                next_hit = hit;
                jump = inner_start_floor(prog.inner, d, at, hit);
            } else if use_lead {
                jump = lead_next(prog.lead, lead_lit, d, at);
                if jump >= d.len() {
                    break;
                }
            } else if use_skip && !skip_hits_byte(prog.skip, d[at]) {
                jump = skip_next(prog.skip, d, at.wrapping_add(1));
                if jump >= d.len() {
                    break;
                }
            }
            if jump > at {
                at = jump;
                prev_cls = pike_prev_cls(alpha, d, at);
                prev_dl = pike_prev_dl(alpha, d, at);
            }
            if start_line && at > 0 && at < d.len() && d[at.wrapping_sub(1)] != 10 {
                let nl = find_byte(d, at, d.len(), 10);
                if nl >= d.len() {
                    break;
                }
                at = nl.wrapping_add(1);
                prev_cls = nl_cls;
                prev_dl = nl_cls;
                continue;
            }
        } else if prog.accel_kind != 0
            && w.raw_cur_pc.len() == 1
            && w.raw_cur_pc[0] == prog.accel_pc
            && !matched
            && !full
            && !prog.longest
            && at >= accel_until
            && at < d.len()
        {
            let ak = prog.accel_kind;
            if ak == 1 && nslots <= 2 {
                let nl = find_byte(d, at, d.len(), 10);
                if nl == at || is_ascii(&d[at..nl]) {
                    if nslots >= 2 {
                        w.best_slots[0] = w.raw_cur_slots[0];
                        w.best_slots[1] = nl;
                    }
                    return true;
                }
                accel_until = if nl < d.len() {
                    nl.wrapping_add(1)
                } else {
                    d.len()
                };
            } else if (ak == 2 || ak == 3) && nslots <= 2 {
                let llen = prog.accel_len as usize;
                let stop = pike_find_lit(d, at, d.len(), &prog.accel_lit, llen);
                if stop < d.len()
                    && (stop == at || is_ascii(&d[at..stop]))
                    && (ak == 3 || find_byte(d, at, stop, 10) == stop)
                {
                    if nslots >= 2 {
                        w.best_slots[0] = w.raw_cur_slots[0];
                        w.best_slots[1] = stop.wrapping_add(llen);
                    }
                    return true;
                }
                accel_until = if stop < d.len() {
                    stop.wrapping_add(1)
                } else {
                    d.len()
                };
            } else if ((ak == 4 || ak == 6)
                && (anchored
                    || prog.accel_sole_line
                    || (start_line && at > 0 && d[at.wrapping_sub(1)] != 10)))
                || ((ak == 5 || ak == 7) && anchored)
            {
                let lim: usize = if ak == 4 || ak == 6 {
                    if !accel_nl_valid || at > accel_nl_end {
                        accel_nl_end = find_byte(d, at, d.len(), 10);
                        accel_nl_valid = true;
                    }
                    accel_nl_end
                } else {
                    d.len()
                };
                let llen = prog.accel_len as usize;
                let stop = pike_find_lit(d, at, lim, &prog.accel_lit, llen);
                if stop >= lim {
                    if anchored || lim >= d.len() {
                        break;
                    }
                    w.raw_cur_pc.clear();
                    w.raw_cur_slots.clear();
                    at = lim.wrapping_add(1);
                    prev_cls = nl_cls;
                    prev_dl = nl_cls;
                    continue;
                }
                if stop == at {
                    accel_until = at.wrapping_add(1);
                } else if is_ascii(&d[at..stop]) {
                    accel_until = stop.wrapping_add(1);
                    at = stop;
                    prev_cls = alpha.ascii[d[stop.wrapping_sub(1)] as usize] as usize;
                    prev_dl = prev_cls;
                } else {
                    accel_until = if lim < d.len() {
                        lim.wrapping_add(1)
                    } else {
                        d.len()
                    };
                }
            }
        }
        let step = if at < d.len() {
            pike_step(alpha, d, at)
        } else {
            WideStep {
                width: 0,
                cls: prog.eof_cls,
            }
        };
        w.gen_ = pike_bump_gen(&mut w.seen, &mut w.gen_);
        w.cur_pc.clear();
        w.cur_slots.clear();
        let longest = prog.longest && !full && nslots == 2;
        let nraw = w.raw_cur_pc.len();
        for ti in 0..nraw {
            let base = ti.wrapping_mul(nslots);
            let lo: usize = if longest { w.raw_cur_slots[base] } else { 0 };
            if longest && matched && lo > w.best_slots[0] {
                break;
            }
            for s in 0..nslots {
                w.scratch[s] = w.raw_cur_slots[base.wrapping_add(s)];
            }
            if pike_add_thread(
                prog,
                w,
                ops,
                d,
                w.raw_cur_pc[ti],
                at,
                prev_cls,
                prev_dl,
                step.cls,
                nslots,
                full,
            ) {
                if !longest {
                    matched = true;
                    break;
                }
                if !matched
                    || lo < w.best_slots[0]
                    || (lo == w.best_slots[0] && at > w.best_slots[1])
                {
                    pike_accept_longest(w, lo, at, nslots);
                }
                matched = true;
            }
        }
        if !matched
            && (!anchored || at == start)
            && (!start_line || at == 0 || d[at.wrapping_sub(1)] == 10)
            && pike_seed(w, prog.start, at, nslots)
            && pike_add_thread(
                prog, w, ops, d, prog.start, at, prev_cls, prev_dl, step.cls, nslots, full,
            )
        {
            if longest {
                pike_accept_longest(w, at, at, nslots);
            }
            matched = true;
        }
        if matched && nslots == 0 {
            return true;
        }
        if at >= d.len() {
            break;
        }
        if w.cur_pc.is_empty() && (matched || anchored) {
            break;
        }
        w.raw_nxt_pc.clear();
        w.raw_nxt_slots.clear();
        if step.width == 0 {
            if matched || anchored {
                break;
            }
            w.raw_cur_pc.clear();
            w.raw_cur_slots.clear();
            prev_cls = PIKE_CLS_NONE;
            at = at.wrapping_add(1);
            prev_dl = pike_prev_dl(alpha, d, at);
            continue;
        }
        w.nxt_gen = pike_bump_gen(&mut w.nxt_seen, &mut w.nxt_gen);
        let ngen = w.nxt_gen;
        let cls_bit = 1usize.wrapping_shl(step.cls as u32);
        let ncur = w.cur_pc.len();
        for ti in 0..ncur {
            if let PikeOp::Sym { mask, to } = ops[w.cur_pc[ti] as usize]
                && (mask & cls_bit) != 0
                && w.nxt_seen[to as usize] != ngen
            {
                w.nxt_seen[to as usize] = ngen;
                w.raw_nxt_pc.push(to);
                let base = ti.wrapping_mul(nslots);
                for s in 0..nslots {
                    w.raw_nxt_slots.push(w.cur_slots[base.wrapping_add(s)]);
                }
            }
        }
        let tmp_pc = std::mem::take(&mut w.raw_cur_pc);
        w.raw_cur_pc = std::mem::take(&mut w.raw_nxt_pc);
        w.raw_nxt_pc = tmp_pc;
        let tmp_sl = std::mem::take(&mut w.raw_cur_slots);
        w.raw_cur_slots = std::mem::take(&mut w.raw_nxt_slots);
        w.raw_nxt_slots = tmp_sl;
        if w.raw_cur_pc.is_empty() && (matched || anchored) {
            break;
        }
        prev_cls = step.cls;
        prev_dl = step.cls;
        at = at.wrapping_add(step.width);
    }
    matched
}
