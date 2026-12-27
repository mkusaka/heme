//! Internal PikeVM match, find, and capture drivers (`pike_matches_bytes`, `pike_find_*`,
//! `pike_pack_captures`, `pike_captures_*`, and empty-match stepping) for `pkg/regex/pike.blood`.
use crate::*;

/// Whole-input match via PikeVM (handles lazy/multiline/mixed-anchor `Matcher.matches`).
pub(crate) fn pike_matches_bytes(
    prog: &PikeProg,
    alpha: &Alphabet,
    w: &mut PikeWork,
    d: &[u8],
) -> bool {
    if prog.teddy_full
        && let Some(td) = &prog.teddy
    {
        return td.matches_whole(d);
    }
    pike_exec(prog, alpha, w, d, 0, 0, true, false, false)
}

/// Boolean match probe stopping at the first `Match` with zero capture slots.
pub(crate) fn pike_is_match_bytes(
    prog: &PikeProg,
    alpha: &Alphabet,
    w: &mut PikeWork,
    d: &[u8],
    from: usize,
) -> bool {
    if from > d.len() || d.len() - from < prog.min_bytes {
        return false;
    }
    if prog.teddy_full
        && !prog.anchored
        && let Some(td) = &prog.teddy
    {
        let start: usize = if prog.byte_mode {
            from
        } else {
            align_utf8_ceil(d, from)
        };
        return if start == 0 {
            td.is_match(d)
        } else {
            td.find_at(d, start).is_some()
        };
    }
    pike_exec(prog, alpha, w, d, from, 0, false, false, false)
}

/// First leftmost-first `Span` in `d` starting at or after `from`, moving `from` up to the next
/// scalar boundary first (a `str` is addressed in scalars).
pub(crate) fn pike_find_first_bytes(
    prog: &PikeProg,
    alpha: &Alphabet,
    w: &mut PikeWork,
    d: &[u8],
    from: usize,
) -> Option<Span> {
    pike_find_first(prog, alpha, w, d, from, false)
}

/// `pike_find_first_bytes` for a `[u8]` haystack: `from` is used as given, even on a
/// continuation byte, so a zero-width match can land there (`rg`'s bytes mode).
pub(crate) fn pike_find_first_raw_bytes(
    prog: &PikeProg,
    alpha: &Alphabet,
    w: &mut PikeWork,
    d: &[u8],
    from: usize,
) -> Option<Span> {
    pike_find_first(prog, alpha, w, d, from, true)
}

pub(crate) fn pike_find_first(
    prog: &PikeProg,
    alpha: &Alphabet,
    w: &mut PikeWork,
    d: &[u8],
    from: usize,
    raw: bool,
) -> Option<Span> {
    if from > d.len() || d.len() - from < prog.min_bytes {
        return None;
    }
    if prog.teddy_full
        && !prog.anchored
        && let Some(td) = &prog.teddy
    {
        let start: usize = if (raw && !alpha.raw_ill) || prog.byte_mode {
            from
        } else {
            align_utf8_ceil(d, from)
        };
        let hit: Option<MultiMatch> = if prog.longest {
            td.find_longest_at(d, start)
        } else {
            td.find_at(d, start)
        };
        return hit.map(|mm| Span {
            lo: mm.lo,
            hi: mm.hi,
        });
    }
    if pike_exec(prog, alpha, w, d, from, 2, false, false, raw) {
        Some(Span {
            lo: w.best_slots[0],
            hi: w.best_slots[1],
        })
    } else {
        None
    }
}

/// O(1) anchored empty-match probe at byte `at` in `d`: runs one epsilon closure from
/// `prog.start` without stepping past `at`.
pub(crate) fn pike_matches_empty_at(
    prog: &PikeProg,
    alpha: &Alphabet,
    d: &[u8],
    at: usize,
) -> bool {
    if at > d.len() || prog.ops.is_empty() || prog.min_bytes > 0 {
        return false;
    }
    if prog.anchored && at > 0 {
        return false;
    }
    let mut w = pike_work_for(prog);
    pike_ensure_work(prog, &mut w, 0);
    w.gen_ = pike_bump_gen(&mut w.seen, &mut w.gen_);
    let ops = &prog.ops[..];
    if prog.raw_bytes {
        return pike_add_thread_raw(prog, &mut w, ops, d, prog.start, at, 0, false);
    }
    let prev_cls = pike_prev_cls(alpha, d, at);
    let prev_dl = pike_prev_dl(alpha, d, at);
    let next_cls: usize = if at >= d.len() {
        prog.eof_cls
    } else {
        let step = pike_step(alpha, d, at);
        if step.width == 0 {
            PIKE_CLS_NONE
        } else {
            step.cls
        }
    };
    pike_add_thread(
        prog, &mut w, ops, d, prog.start, at, prev_cls, prev_dl, next_cls, 0, false,
    )
}

pub(crate) fn pike_find_all_first(
    prog: &PikeProg,
    alpha: &Alphabet,
    w: &mut PikeWork,
    d: &[u8],
    byte_step: bool,
) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    pike_find_all_first_into(prog, alpha, w, d, byte_step, &mut out);
    out
}

pub(crate) fn pike_find_all_first_into(
    prog: &PikeProg,
    alpha: &Alphabet,
    w: &mut PikeWork,
    d: &[u8],
    byte_step: bool,
    out: &mut Vec<Span>,
) {
    if d.len() < prog.min_bytes {
        return;
    }
    let bs = byte_step || prog.byte_mode;
    if prog.teddy_full
        && !prog.anchored
        && let Some(td) = &prog.teddy
    {
        teddy_find_all_spans_into_pure(td, d, prog.longest, out);
        return;
    }
    let mut at: usize = 0;
    let mut last_end: Option<usize> = None;
    while at <= d.len() {
        let found: Option<Span> = if bs {
            pike_find_first_raw_bytes(prog, alpha, w, d, at)
        } else {
            pike_find_first_bytes(prog, alpha, w, d, at)
        };
        match found {
            Some(sp) => {
                if sp.lo == sp.hi && last_end == Some(sp.hi) {
                    at = pike_step_empty_mode(d, sp.lo, bs);
                } else {
                    out.push(sp);
                    last_end = Some(sp.hi);
                    at = pike_advance_mode(d, sp, bs);
                }
            }
            None => {
                break;
            }
        }
    }
}

pub(crate) fn pike_pack_captures(prog: &PikeProg, w: &PikeWork, nslots: usize) -> Captures {
    let mut inline_slots: [usize; 16] = [PIKE_UNSET; 16];
    let mut extra: Vec<usize> = Vec::new();
    if nslots <= CAP_INLINE_SLOTS {
        inline_slots[..nslots].copy_from_slice(&w.best_slots[..nslots]);
    } else {
        extra = vec![PIKE_UNSET; nslots];
        extra[..nslots].copy_from_slice(&w.best_slots[..nslots]);
    }
    let names = if prog.has_names {
        pike_clone_names(&prog.names)
    } else {
        Vec::new()
    };
    Captures {
        nslots,
        inline_slots,
        extra,
        names,
    }
}

/// First leftmost-first `Captures` in `d` starting at or after `from`.
pub(crate) fn pike_captures_bytes(
    prog: &PikeProg,
    alpha: &Alphabet,
    w: &mut PikeWork,
    d: &[u8],
    from: usize,
) -> Option<Captures> {
    pike_captures_from(prog, alpha, w, d, from, false)
}

/// `pike_captures_bytes` with `from` used as given, even on a continuation byte.
pub(crate) fn pike_captures_from(
    prog: &PikeProg,
    alpha: &Alphabet,
    w: &mut PikeWork,
    d: &[u8],
    from: usize,
    raw: bool,
) -> Option<Captures> {
    let nslots = (prog.captures + 1) * 2;
    if !pike_exec(prog, alpha, w, d, from, nslots, false, false, raw) {
        return None;
    }
    Some(pike_pack_captures(prog, w, nslots))
}

/// Stack-only speculative one-pass anchored capture at byte `lo` (zero `PikeWork` allocation).
#[inline(always)]
pub(crate) fn pike_try_captures_onepass_at(
    prog: &PikeProg,
    alpha: &Alphabet,
    d: &[u8],
    lo: usize,
) -> Option<Captures> {
    let nslots = (prog.captures + 1) * 2;
    if nslots > CAP_INLINE_SLOTS {
        return None;
    }
    let mut inline_slots: [usize; 16] = [PIKE_UNSET; 16];
    if !pike_try_onepass_slots(prog, alpha, d, lo, nslots, &mut inline_slots) {
        return None;
    }
    let names = if prog.has_names {
        pike_clone_names(&prog.names)
    } else {
        Vec::new()
    };
    Some(Captures {
        nslots,
        inline_slots,
        extra: Vec::new(),
        names,
    })
}

/// Leftmost-first `Captures` anchored strictly at byte `lo` (caller proved `lo` is match start).
pub(crate) fn pike_captures_exact_at(
    prog: &PikeProg,
    alpha: &Alphabet,
    w: &mut PikeWork,
    d: &[u8],
    lo: usize,
) -> Option<Captures> {
    if let Some(cap) = pike_try_captures_onepass_at(prog, alpha, d, lo) {
        return Some(cap);
    }
    let nslots = (prog.captures + 1) * 2;
    if !pike_exec(prog, alpha, w, d, lo, nslots, false, true, false) {
        return None;
    }
    Some(pike_pack_captures(prog, w, nslots))
}

/// Every non-overlapping leftmost-first `Captures` in `d`, suppressing empty matches immediately
/// adjacent to the end of the previous non-empty match (matching `ripgrep` / Rust `regex`).
pub(crate) fn pike_prog_captures_all(
    prog: &PikeProg,
    alpha: &Alphabet,
    w: &mut PikeWork,
    d: &[u8],
    byte_step: bool,
) -> Vec<Captures> {
    let mut out: Vec<Captures> = Vec::new();
    if d.len() < prog.min_bytes {
        return out;
    }
    let bs = byte_step || prog.byte_mode;
    let mut at: usize = 0;
    let mut last_end: Option<usize> = None;
    while at <= d.len() {
        match pike_captures_from(prog, alpha, w, d, at, bs) {
            Some(cap) => {
                let sp = Span {
                    lo: cap_slot(&cap, 0),
                    hi: cap_slot(&cap, 1),
                };
                if sp.lo == sp.hi && last_end == Some(sp.hi) {
                    at = pike_step_empty_mode(d, sp.lo, bs);
                } else {
                    out.push(cap);
                    last_end = Some(sp.hi);
                    at = pike_advance_mode(d, sp, bs);
                }
            }
            None => {
                break;
            }
        }
    }
    out
}

/// Step one valid UTF-8 scalar (or 1 ill-formed byte) past `pos`, or `d.len + 1` at EOF.
#[inline]
pub(crate) fn pike_step_empty(d: &[u8], pos: usize) -> usize {
    if pos < d.len() {
        let cw = match_utf8(d, pos);
        pos + (if cw == 0 { 1 } else { cw })
    } else {
        d.len() + 1
    }
}

#[inline]
pub(crate) fn pike_step_empty_mode(d: &[u8], pos: usize, raw_bytes: bool) -> usize {
    if raw_bytes {
        if pos < d.len() { pos + 1 } else { d.len() + 1 }
    } else {
        pike_step_empty(d, pos)
    }
}

#[inline]
pub(crate) fn pike_advance_mode(d: &[u8], sp: Span, raw_bytes: bool) -> usize {
    if sp.hi > sp.lo {
        sp.hi
    } else {
        pike_step_empty_mode(d, sp.lo, raw_bytes)
    }
}
