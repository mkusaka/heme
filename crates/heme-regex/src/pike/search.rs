//! `pkg/regex/pike/search.blood`.
use crate::*;

/// Whole-input match via PikeVM (handles lazy/multiline/mixed-anchor `Matcher.matches`).
pub(crate) fn pike_matches_bytes(prog: &PikeProg, alpha: &Alphabet, w: &mut PikeWork, d: &[u8]) -> bool {
if prog.teddy_full {
if let Some(td) = &prog.teddy {
return td.matches_whole(d);
}
}
pike_exec(prog, alpha, w, d, 0, 0, Some(d.len() as u64), true, false)
}

/// Boolean match probe stopping at the first `Match` with zero capture slots.
pub(crate) fn pike_is_match_bytes(prog: &PikeProg, alpha: &Alphabet, w: &mut PikeWork, d: &[u8], from: u64) -> bool {
if from > d.len() as u64 || d.len() as u64 - from < prog.min_bytes {
return false;
}
if prog.teddy_full && !prog.anchored {
if let Some(td) = &prog.teddy {
let start: u64 = if prog.byte_mode {
from
} else {
align_utf8_ceil(d, from)
};
return if start == 0 {
td.is_match(d)
} else {
matches!(td.find_at(d, start), Some(_))
};
}
}
pike_exec(prog, alpha, w, d, from, 0, None, false, false)
}

/// First leftmost-first `Span` in `d` starting at or after `from`, moving `from` up to the next
/// scalar boundary first (a `str` is addressed in scalars).
pub(crate) fn pike_find_first_bytes(prog: &PikeProg, alpha: &Alphabet, w: &mut PikeWork, d: &[u8], from: u64) -> Option<Span> {
pike_find_first(prog, alpha, w, d, from, false, MatchKind::LeftmostFirst)
}

pub(crate) fn pike_find_first(prog: &PikeProg, alpha: &Alphabet, w: &mut PikeWork, d: &[u8], from: u64, raw: bool, kind: MatchKind) -> Option<Span> {
if from > d.len() as u64 || d.len() as u64 - from < prog.min_bytes {
return None;
}
let longest: bool = prog.longest || matches!(kind, MatchKind::LeftmostLongest);
if prog.teddy_full && !prog.anchored {
if let Some(td) = &prog.teddy {
let start: u64 = if (raw && !alpha.raw_ill) || prog.byte_mode {
from
} else {
align_utf8_ceil(d, from)
};
let hit: Option<MultiMatch> = if longest {
td.find_longest_at(d, start)
} else {
td.find_at(d, start)
};
return match hit {
Some(mm) => Some(Span { lo: mm.lo, hi: mm.hi }),
None => None,
};
}
}
if prog.anchored && from == 0 && !longest && !prog.raw_bytes && matches!(prog.run, None) && !pike_accel_active(prog, d.len() as u64, 2, kind) {
let mut slots: [u64; 16] = [PIKE_UNSET; 16];
if pike_try_onepass_slots(prog, alpha, d, 0, 2, &mut slots) {
return Some(Span { lo: slots[0], hi: slots[1] });
}
}
if pike_exec_kind(prog, alpha, w, d, from, 2, None, false, raw, kind) {
Some(Span { lo: w.best_slots[0], hi: w.best_slots[1] })
} else {
None
}
}

/// O(1) anchored empty-match probe at byte `at` in `d`: runs one epsilon closure from
/// `prog.start` without stepping past `at`.
pub(crate) fn pike_matches_empty_at(prog: &PikeProg, alpha: &Alphabet, d: &[u8], at: u64) -> bool {
if at > d.len() as u64 || prog.ops.is_empty() || prog.min_bytes > 0 {
return false;
}
if prog.anchored && at > 0 {
return false;
}
let mut w: PikeWork = pike_work_empty();
pike_ensure_work(prog, &mut w, 0);
w.gen_ = pike_bump_gen(&mut w.seen, &mut w.gen_);
let ops = &prog.ops[..prog.ops.len()];
if prog.raw_bytes {
return pike_add_thread_raw(prog, &mut w, ops, d, prog.start, at, 0, None, 0, false, false, MatchKind::LeftmostFirst);
}
let (prev_cls, prev_dl) = pike_prev_pair(alpha, d, at);
let next_cls: u64 = if at >= d.len() as u64 {
prog.eof_cls
} else if alpha.raw_ill && align_utf8_ceil(d, at) != at {
PIKE_CLS_NONE
} else {
let step: WideStep = pike_step(alpha, d, at);
if step.width == 0 {
PIKE_CLS_NONE
} else {
step.cls
}
};
pike_add_thread(prog, &mut w, ops, d, prog.start, at, prev_cls, prev_dl, next_cls, 0, None, 0, false, false, MatchKind::LeftmostFirst)
}

pub(crate) fn pike_find_all_first(prog: &PikeProg, alpha: &Alphabet, w: &mut PikeWork, d: &[u8], byte_step: bool) -> Vec<Span> {
let mut out: Vec<Span> = Vec::new();
pike_find_all_first_into(prog, alpha, w, d, byte_step, MatchKind::LeftmostFirst, &mut out);
out
}

pub(crate) fn pike_find_all_first_into(prog: &PikeProg, alpha: &Alphabet, w: &mut PikeWork, d: &[u8], byte_step: bool, kind: MatchKind, out: &mut Vec<Span>) {
if (d.len() as u64) < prog.min_bytes {
return;
}
let bs = byte_step || prog.byte_mode;
if prog.teddy_full && !prog.anchored {
if let Some(td) = &prog.teddy {
teddy_find_all_spans_into_pure(td, d, prog.longest || matches!(kind, MatchKind::LeftmostLongest), out);
return;
}
}
let mut at: u64 = 0;
let mut last_end: Option<u64> = None;
while at <= d.len() as u64 {
let found: Option<Span> = pike_find_first(prog, alpha, w, d, at, bs, kind);
match found {
Some(sp) => {
if sp.lo == sp.hi && last_end == Some(sp.hi) {
at = pike_step_empty_mode(d, sp.lo, bs);
} else {
out.push(sp);
last_end = Some(sp.hi);
at = pike_advance_mode(d, sp, bs);
}
},
None => break,
}
}
}

pub(crate) fn pike_pack_captures(prog: &PikeProg, w: &PikeWork, nslots: u64) -> Captures {
let mut inline_slots: [u64; 16] = [PIKE_UNSET; 16];
let mut extra: Vec<u64> = Vec::new();
if nslots <= CAP_INLINE_SLOTS {
for s in 0..nslots {
inline_slots[s as usize] = w.best_slots[s as usize];
}
} else {
extra = vec![PIKE_UNSET; nslots as usize];
for s in 0..nslots {
extra[s as usize] = w.best_slots[s as usize];
}
}
let names: Vec<Str> = if prog.has_names {
pike_clone_names(&prog.names)
} else {
Vec::new()
};
Captures { nslots, inline_slots, extra, names }
}

/// First leftmost-first `Captures` in `d` starting at or after `from`.
pub(crate) fn pike_captures_bytes(prog: &PikeProg, alpha: &Alphabet, w: &mut PikeWork, d: &[u8], from: u64) -> Option<Captures> {
pike_captures_from(prog, alpha, w, d, from, false)
}

/// `pike_captures_bytes` with `from` used as given, even on a continuation byte.
pub(crate) fn pike_captures_from(prog: &PikeProg, alpha: &Alphabet, w: &mut PikeWork, d: &[u8], from: u64, raw: bool) -> Option<Captures> {
let nslots: u64 = (prog.captures + 1) * 2;
if prog.anchored && from == 0 && !raw && !pike_accel_active(prog, d.len() as u64, nslots, MatchKind::LeftmostFirst) {
if let Some(cap) = pike_try_captures_onepass_at(prog, alpha, d, 0) {
return Some(cap);
}
}
if !pike_exec(prog, alpha, w, d, from, nslots, None, false, raw) {
return None;
}
Some(pike_pack_captures(prog, w, nslots))
}

/// Whether `pike_captures_exact_at` should attempt the speculative one-pass probe at `span.lo`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum OnepassProbe {
Try,
Skip,
}

#[inline(always)]
pub(crate) fn pike_inline_captures(prog: &PikeProg, nslots: u64, inline_slots: [u64; 16]) -> Captures {
let names: Vec<Str> = if prog.has_names {
pike_clone_names(&prog.names)
} else {
Vec::new()
};
Captures { nslots, inline_slots, extra: Vec::new(), names }
}

/// Stack-only speculative one-pass anchored capture at byte `lo` (zero `PikeWork` allocation).
#[inline(always)]
pub(crate) fn pike_try_captures_onepass_at(prog: &PikeProg, alpha: &Alphabet, d: &[u8], lo: u64) -> Option<Captures> {
let nslots: u64 = (prog.captures + 1) * 2;
if nslots > CAP_INLINE_SLOTS {
return None;
}
let mut inline_slots: [u64; 16] = [PIKE_UNSET; 16];
if !pike_try_onepass_slots(prog, alpha, d, lo, nslots, &mut inline_slots) {
return None;
}
Some(pike_inline_captures(prog, nslots, inline_slots))
}

/// Stack-only memoized bit-state anchored capture over `span` (zero `PikeWork` allocation).
pub(crate) fn pike_captures_bitstate_at(prog: &PikeProg, alpha: &Alphabet, d: &[u8], span: Span, bound: BitBound) -> Option<Captures> {
let nslots: u64 = (prog.captures + 1) * 2;
if !pike_bitstate_fits(prog, d.len() as u64, span, nslots) {
return None;
}
let mut inline_slots: [u64; 16] = [PIKE_UNSET; 16];
if !pike_bitstate_slots(prog, alpha, d, span, bound, nslots, &mut inline_slots) {
return None;
}
Some(pike_inline_captures(prog, nslots, inline_slots))
}

/// Anchored leftmost-first `Captures` directly via `pike_exec` (skipping fast probes).
pub(crate) fn pike_captures_vm_at(prog: &PikeProg, alpha: &Alphabet, w: &mut PikeWork, d: &[u8], lo: u64) -> Option<Captures> {
let nslots: u64 = (prog.captures + 1) * 2;
if !pike_exec(prog, alpha, w, d, lo, nslots, None, true, false) {
return None;
}
Some(pike_pack_captures(prog, w, nslots))
}

/// Leftmost-first `Captures` anchored strictly at `span.lo`, where `span.hi` is a sound upper
/// bound on the leftmost-first match end (not an exact end; DFA and Teddy paths return
/// leftmost-longest spans, while wide Aho-Corasick paths return leftmost-first or leftmost-longest).
pub(crate) fn pike_captures_exact_at(prog: &PikeProg, alpha: &Alphabet, w: &mut PikeWork, d: &[u8], span: Span, probe: OnepassProbe) -> Option<Captures> {
if matches!(probe, OnepassProbe::Try) {
if let Some(cap) = pike_try_captures_onepass_at(prog, alpha, d, span.lo) {
return Some(cap);
}
}
if let Some(cap) = pike_captures_bitstate_at(prog, alpha, d, span, BitBound::Hard) {
return Some(cap);
}
pike_captures_vm_at(prog, alpha, w, d, span.lo)
}

/// Leftmost-first `Captures` matching the exact half-open byte `span` in `d`.
pub(crate) fn pike_captures_span(prog: &PikeProg, alpha: &Alphabet, w: &mut PikeWork, d: &[u8], span: Span) -> Option<Captures> {
if span.lo > span.hi || span.hi > d.len() as u64 {
return None;
}
let nslots: u64 = (prog.captures + 1) * 2;
if !pike_exec(prog, alpha, w, d, span.lo, nslots, Some(span.hi), true, false) {
return None;
}
Some(pike_pack_captures(prog, w, nslots))
}

/// Every non-overlapping leftmost-first `Captures` in `d`, suppressing empty matches immediately
/// adjacent to the end of the previous non-empty match (matching `ripgrep` / Rust `regex`).
pub(crate) fn pike_prog_captures_all(prog: &PikeProg, alpha: &Alphabet, w: &mut PikeWork, d: &[u8], byte_step: bool) -> Vec<Captures> {
let mut out: Vec<Captures> = Vec::new();
if (d.len() as u64) < prog.min_bytes {
return out;
}
let bs = byte_step || prog.byte_mode;
let mut at: u64 = 0;
let mut last_end: Option<u64> = None;
while at <= d.len() as u64 {
match pike_captures_from(prog, alpha, w, d, at, bs) {
Some(cap) => {
let sp: Span = Span { lo: cap_slot(&cap, 0), hi: cap_slot(&cap, 1) };
if sp.lo == sp.hi && last_end == Some(sp.hi) {
at = pike_step_empty_mode(d, sp.lo, bs);
} else {
out.push(cap);
last_end = Some(sp.hi);
at = pike_advance_mode(d, sp, bs);
}
},
None => break,
}
}
out
}

/// Step one valid UTF-8 scalar (or 1 ill-formed byte) past `pos`, or `d.len + 1` at EOF.
#[inline]
pub(crate) fn pike_step_empty(d: &[u8], pos: u64) -> u64 {
if pos < d.len() as u64 {
let cw: u64 = match_utf8(d, pos);
pos + (if cw == 0 {
1
} else {
cw
})
} else {
d.len() as u64 + 1
}
}

#[inline]
pub(crate) fn pike_step_empty_mode(d: &[u8], pos: u64, raw_bytes: bool) -> u64 {
if raw_bytes {
if pos < d.len() as u64 {
pos + 1
} else {
d.len() as u64 + 1
}
} else {
pike_step_empty(d, pos)
}
}

#[inline]
pub(crate) fn pike_advance_mode(d: &[u8], sp: Span, raw_bytes: bool) -> u64 {
if sp.hi > sp.lo {
sp.hi
} else {
pike_step_empty_mode(d, sp.lo, raw_bytes)
}
}
