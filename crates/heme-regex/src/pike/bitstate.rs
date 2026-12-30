//! `pkg/regex/pike/bitstate.blood`.
use crate::*;

pub(crate) const BITSTATE_WORDS: u64 = 64;

pub(crate) const BITSTATE_MAX_BITS: u64 = BITSTATE_WORDS * 64;

pub(crate) const BITSTATE_STACK_CAP: u64 = 128;

pub(crate) const BITSTATE_RESTORE_BIT: u32 = 1u32 << 31;

pub(crate) const BITSTATE_UNSET_OFF: u32 = 0xffff;

/// Whether `span.hi` is a proven leftmost-first match-end ceiling or a speculative window cap.
#[derive(Clone, Copy, Debug)]
pub(crate) enum BitBound {
/// The leftmost-first match starting at `span.lo`, if any, ends at or before `span.hi`.
Hard,
/// Speculative cap below `d.len()`; bail if any `Sym` could step past `span.hi`.
Soft,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum GuardStep {
Next(u32),
Fail,
Bail,
}

/// Largest speculative `span.hi - span.lo` that fits in the fixed bitset for `prog`, or `0`.
#[inline]
pub(crate) fn pike_bitstate_max_span(prog: &PikeProg) -> u64 {
let nops: u64 = prog.ops.len() as u64;
if nops == 0 || nops > BITSTATE_MAX_BITS {
return 0;
}
BITSTATE_MAX_BITS / nops - 1
}

/// Returns `true` only when `pike_try_onepass_slots` is guaranteed to return `false` on every
/// input: either `prog` uses a rejected mode or every path from `prog.start` must hit a greedy
/// single-class self-loop whose exit `Sym` is a subset of the loop class.
pub(crate) fn pike_onepass_blocked(prog: &PikeProg) -> bool {
if prog.raw_bytes || prog.longest || matches!(prog.run, Some(_)) {
return true;
}
let nops: u64 = prog.ops.len() as u64;
if nops == 0 {
return true;
}
let ops = &prog.ops[..nops as usize];
let mut pc: u32 = prog.start;
for _step in 0u64..64 {
match ops[pc as u64 as usize] {
PikeOp::Sym { to, .. } | PikeOp::Save { to, .. } | PikeOp::Assert { to, .. } | PikeOp::Ahead { to, .. } | PikeOp::WordBound { to, .. } | PikeOp::PrevNotWord { to, .. } | PikeOp::NextNotWord { to, .. } => {
pc = to;
},
PikeOp::Loop { first, second, exit } => {
let Some(gl) = pike_greedy_self_loop(ops, pc, first, second, exit) else {
return false;
};
match gl.exit {
GreedyLoopExit::SubsetSym(_) => return true,
GreedyLoopExit::DisjointSym(_) => {
pc = second;
},
GreedyLoopExit::Match | GreedyLoopExit::PartialSym(_) => return false,
}
},
PikeOp::Match | PikeOp::Fork { .. } | PikeOp::ByteSym { .. } | PikeOp::IllByteSym { .. } | PikeOp::RawNot { .. } | PikeOp::RawWordBound { .. } | PikeOp::RawPrevNotWord { .. } | PikeOp::RawNextNotWord { .. } => return false,
}
}
false
}

/// Mark `(pc, off)` in `vis`; returns `true` when the bit was previously clear.
#[inline]
pub(crate) fn bitstate_mark(vis: &mut [u64; 64], bidx: u64) -> bool {
let wi: u64 = (bidx >> 6) & BITSTATE_WORDS.wrapping_sub(1);
let bm: u64 = 1u64 << (bidx & 63);
let wv: u64 = vis[wi as usize];
if (wv & bm) != 0 {
return false;
}
vis[wi as usize] = wv | bm;
true
}

/// Evaluate a zero-width scalar guard at `at` against the full haystack `d`.
#[inline]
pub(crate) fn bitstate_guard(op: PikeOp, alpha: &Alphabet, eof: u64, d: &[u8], at: u64) -> GuardStep {
let ns: WideStep = pike_onepass_decode(alpha, d, at, eof);
if ns.cls == PIKE_CLS_NONE {
return GuardStep::Bail;
}
let (prev_cls, prev_dl): (u64, u64) = pike_prev_pair(alpha, d, at);
match pike_guard_next(op, eof, d, at, prev_cls, prev_dl, ns.cls) {
Some(to) => GuardStep::Next(to),
None => GuardStep::Fail,
}
}

/// Cheap mode, bounds, and bitset-capacity check before initializing capture slots or stack state.
#[inline]
pub(crate) fn pike_bitstate_fits(prog: &PikeProg, d_len: u64, span: Span, nslots: u64) -> bool {
if prog.raw_bytes || prog.longest || matches!(prog.run, Some(_)) || nslots > CAP_INLINE_SLOTS {
return false;
}
if span.lo > span.hi || span.hi > d_len || (prog.anchored && span.lo > 0) {
return false;
}
let span_len: u64 = span.hi.wrapping_sub(span.lo);
let nops: u64 = prog.ops.len() as u64;
if nops == 0 || nops > BITSTATE_MAX_BITS || span_len < prog.min_bytes || span_len >= BITSTATE_MAX_BITS {
return false;
}
nops.wrapping_mul(span_len.wrapping_add(1)) <= BITSTATE_MAX_BITS
}

/// Stack-only anchored leftmost-first capture search starting strictly at `span.lo` and consuming
/// no bytes past `span.hi`. Caller must initialize `slots[0..nslots]` to `PIKE_UNSET`. `Match` is
/// accepted at any offset in `span.lo..=span.hi` in DFS priority order, and assertions inspect the
/// full `d`. Returns `false` when the search exceeds the stack or bitset budget, hits a
/// `.Soft` ceiling, encounters ill-formed UTF-8, uses an unsupported program mode, or finds no
/// match, so the caller falls back to `pike_exec`. Kept `@inline(never)` so its 1 KiB stack arrays
/// do not inflate callers' one-pass fast-path frames.
#[inline(never)]
pub(crate) fn pike_bitstate_slots(prog: &PikeProg, alpha: &Alphabet, d: &[u8], span: Span, bound: BitBound, nslots: u64, slots: &mut [u64; 16]) -> bool {
if !pike_bitstate_fits(prog, d.len() as u64, span, nslots) {
return false;
}
let lo: u64 = span.lo;
let limit: u64 = span.hi;
let nops: u64 = prog.ops.len() as u64;
let stride: u64 = limit.wrapping_sub(lo).wrapping_add(1);
let eof: u64 = prog.eof_cls;
if lo < d.len() as u64 && d[lo as usize] >= 128 && pike_onepass_decode(alpha, d, lo, eof).cls == PIKE_CLS_NONE {
return false;
}
let soft: bool = matches!(bound, BitBound::Soft);
let ops = &prog.ops[..nops as usize];
let mut vis: [u64; 64] = [0u64; 64];
let mut stack: [u32; 128] = [0u32; 128];
let mut sp: u64 = 0;
if nslots > 0 {
slots[0] = lo;
}
let mut pc: u32 = prog.start;
let mut at: u64 = lo;
loop {
let pcu: u64 = pc as u64;
let off: u64 = at.wrapping_sub(lo);
if bitstate_mark(&mut vis, pcu.wrapping_mul(stride).wrapping_add(off)) {
let op: PikeOp = ops[pcu as usize];
match op {
PikeOp::Match => {
if nslots >= 2 {
slots[1] = at;
}
return true;
},
PikeOp::Sym { mask, to } => {
if at >= limit {
if soft {
return false;
}
} else {
let ns: WideStep = pike_onepass_decode(alpha, d, at, eof);
if ns.cls == PIKE_CLS_NONE {
return false;
}
if ns.cls < eof && (mask.wrapping_shr(ns.cls as u32) & 1) != 0 {
if at.wrapping_add(ns.width) > limit {
if soft {
return false;
}
} else {
at = at.wrapping_add(ns.width);
pc = to;
continue;
}
}
}
},
PikeOp::Save { slot, to } => {
let su: u64 = slot as u64;
if nslots > 2 && su < nslots {
let old: u64 = slots[(su & 15) as usize];
if old != at {
if sp >= BITSTATE_STACK_CAP {
return false;
}
let old_off: u32 = if old == PIKE_UNSET {
BITSTATE_UNSET_OFF
} else {
old.wrapping_sub(lo) as u32
};
stack[(sp & BITSTATE_STACK_CAP.wrapping_sub(1)) as usize] = BITSTATE_RESTORE_BIT | ((su as u32) << 16) | old_off;
sp = sp.wrapping_add(1);
slots[(su & 15) as usize] = at;
}
}
pc = to;
continue;
},
PikeOp::Fork { first, second } | PikeOp::Loop { first, second, .. } => {
let mut split: bool = true;
if let PikeOp::Loop { exit, .. } = op {
if let Some(gl) = pike_greedy_self_loop(ops, pc, first, second, exit) {
let lm: u64 = gl.loop_mask;
match gl.exit {
GreedyLoopExit::Match => {
loop {
if at >= limit {
if soft {
return false;
}
break;
}
let ns: WideStep = pike_onepass_decode(alpha, d, at, eof);
if ns.cls == PIKE_CLS_NONE {
return false;
}
if ns.cls >= eof || (lm.wrapping_shr(ns.cls as u32) & 1) == 0 {
break;
}
if at.wrapping_add(ns.width) > limit {
if soft {
return false;
}
break;
}
at = at.wrapping_add(ns.width);
}
pc = second;
continue;
},
GreedyLoopExit::DisjointSym(em) | GreedyLoopExit::PartialSym(em) | GreedyLoopExit::SubsetSym(em) => {
// Consume `lm` greedily, queueing `second` only where `em` can
// also match so LIFO unwinding tries the rightmost viable exit.
let base: u64 = pcu.wrapping_mul(stride);
let mut enter_exit: bool = false;
loop {
if at >= limit {
if soft {
return false;
}
break;
}
let ns: WideStep = pike_onepass_decode(alpha, d, at, eof);
if ns.cls == PIKE_CLS_NONE {
return false;
}
let match_l: bool = ns.cls < eof && (lm.wrapping_shr(ns.cls as u32) & 1) != 0;
let match_e: bool = ns.cls < eof && (em.wrapping_shr(ns.cls as u32) & 1) != 0;
if (match_l || match_e) && at.wrapping_add(ns.width) > limit {
if soft {
return false;
}
break;
}
if !match_l {
enter_exit = match_e;
break;
}
if match_e {
if sp >= BITSTATE_STACK_CAP {
return false;
}
stack[(sp & BITSTATE_STACK_CAP.wrapping_sub(1)) as usize] = (second << 16) | at.wrapping_sub(lo) as u32;
sp = sp.wrapping_add(1);
}
at = at.wrapping_add(ns.width);
if !bitstate_mark(&mut vis, base.wrapping_add(at.wrapping_sub(lo))) {
break;
}
}
if enter_exit {
pc = second;
continue;
}
split = false;
},
}
}
}
if split {
if sp >= BITSTATE_STACK_CAP {
return false;
}
stack[(sp & BITSTATE_STACK_CAP.wrapping_sub(1)) as usize] = (second << 16) | off as u32;
sp = sp.wrapping_add(1);
pc = first;
continue;
}
},
PikeOp::Assert { .. } | PikeOp::Ahead { .. } | PikeOp::WordBound { .. } | PikeOp::PrevNotWord { .. } | PikeOp::NextNotWord { .. } => {
match bitstate_guard(op, alpha, eof, d, at) {
GuardStep::Next(to) => {
pc = to;
continue;
},
GuardStep::Fail => {},
GuardStep::Bail => return false,
}
},
PikeOp::ByteSym { .. } | PikeOp::IllByteSym { .. } | PikeOp::RawNot { .. } | PikeOp::RawWordBound { .. } | PikeOp::RawPrevNotWord { .. } | PikeOp::RawNextNotWord { .. } => {
return false;
},
}
}
let mut popped: bool = false;
while sp > 0 {
sp = sp.wrapping_sub(1);
let job: u32 = stack[(sp & BITSTATE_STACK_CAP.wrapping_sub(1)) as usize];
if (job & BITSTATE_RESTORE_BIT) != 0 {
let su: u64 = ((job >> 16) & 15) as u64;
let old_off: u32 = job & 0xffff;
slots[su as usize] = if old_off == BITSTATE_UNSET_OFF {
PIKE_UNSET
} else {
lo.wrapping_add(old_off as u64)
};
} else {
pc = job >> 16;
at = lo.wrapping_add((job & 0xffff) as u64);
popped = true;
break;
}
}
if !popped {
return false;
}
}
}
