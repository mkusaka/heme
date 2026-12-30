//! `pkg/regex/pike/vm.blood`.
use crate::*;

/// Decode and classify the UTF-8 scalar at `d[at..]`; returns `width == 0` on ill-formed bytes.
#[inline]
pub(crate) fn pike_step(alpha: &Alphabet, d: &[u8], at: u64) -> WideStep {
let b: u8 = d[at as usize];
if b < 128 {
return WideStep { width: 1, cls: alpha.ascii[b as u64 as usize] as u64 };
}
let width: u64 = match_utf8(d, at);
if width < 2 {
if !alpha.raw_ill || align_utf8_ceil(d, at) != at {
return WideStep { width: 0, cls: PIKE_CLS_NONE };
}
if alpha.pages.is_empty() {
return WideStep { width: 1, cls: alpha.cells[0] as u64 };
}
let sc: u64 = 0xdc00u64.wrapping_add(b as u64);
return WideStep { width: 1, cls: alpha.cells[(((alpha.pages[(sc >> 8) as usize] as u64) << 8) | (sc & 255)) as usize] as u64 };
}
if alpha.pages.is_empty() {
return WideStep { width, cls: alpha.cells[0] as u64 };
}
let c1: u64 = (d[at.wrapping_add(1) as usize] & 63) as u64;
let sc: u64 = if width == 2 {
(((b & 31) as u64) << 6) | c1
} else if width == 3 {
(((b & 15) as u64) << 12) | (c1 << 6) | (d[at.wrapping_add(2) as usize] & 63) as u64
} else {
(((b & 7) as u64) << 18) | (c1 << 12) | (((d[at.wrapping_add(2) as usize] & 63) as u64) << 6) | (d[at.wrapping_add(3) as usize] & 63) as u64
};
WideStep { width, cls: alpha.cells[(((alpha.pages[(sc >> 8) as usize] as u64) << 8) | (sc & 255)) as usize] as u64 }
}

/// Start offset and class of the scalar ending at `pos`, stepping a stray byte as width 1 under
/// lossy `raw_ill`, or `(pos, PIKE_CLS_NONE)` at `pos == 0`, mid-scalar, or (without `raw_ill`)
/// ill-formed bytes.
#[inline]
pub(crate) fn pike_prev_step(alpha: &Alphabet, d: &[u8], pos: u64) -> (u64, u64) {
if pos == 0 {
return (0, PIKE_CLS_NONE);
}
let mut p: u64 = pos - 1;
let b: u8 = d[p as usize];
if b < 128 {
return (p, alpha.ascii[b as u64 as usize] as u64);
}
let mut back: u64 = 0;
while p > 0 && back < 3 && (d[p as usize] & 192) == 128 {
p = p - 1;
back = back + 1;
}
let ws: WideStep = pike_step(alpha, d, p);
if ws.width == pos - p {
(p, ws.cls)
} else if alpha.raw_ill && p + ws.width < pos {
(pos - 1, pike_step(alpha, d, pos - 1).cls)
} else {
(pos, PIKE_CLS_NONE)
}
}

/// Class of the valid UTF-8 scalar ending immediately at `pos`, or `PIKE_CLS_NONE`; under lossy
/// `raw_ill` stray bytes step as width 1 (matching `pike_prev_step`).
pub(crate) fn pike_prev_cls(alpha: &Alphabet, d: &[u8], pos: u64) -> u64 {
let (_start, cls) = pike_prev_step(alpha, d, pos);
cls
}

/// Class of the scalar `regex-automata`'s `decode_last` decides for the bytes ending at `pos`:
/// under lossy `raw_ill` the same width-1 stepping as `pike_prev_cls`; otherwise the same walk
/// back over at most three continuation bytes, but that scalar need not end exactly at `pos`
/// (`abc\x80` still reads `c`), and `PIKE_CLS_NONE` when no scalar starts there.
pub(crate) fn pike_prev_dl(alpha: &Alphabet, d: &[u8], pos: u64) -> u64 {
if alpha.raw_ill {
return pike_prev_cls(alpha, d, pos);
}
if pos == 0 {
return PIKE_CLS_NONE;
}
let mut p: u64 = pos - 1;
let mut back: u64 = 0;
while p > 0 && back < 3 && (d[p as usize] & 192) == 128 {
p = p - 1;
back = back + 1;
}
let b: u8 = d[p as usize];
if b < 128 {
return alpha.ascii[b as u64 as usize] as u64;
}
let ws: WideStep = pike_step(alpha, d, p);
if ws.width == 0 || p + ws.width > pos {
PIKE_CLS_NONE
} else {
ws.cls
}
}

/// Both `(pike_prev_cls, pike_prev_dl)` for `pos`, reusing the first walk whenever it matches.
#[inline]
pub(crate) fn pike_prev_pair(alpha: &Alphabet, d: &[u8], pos: u64) -> (u64, u64) {
let cls: u64 = pike_prev_cls(alpha, d, pos);
if pos == 0 || cls != PIKE_CLS_NONE || alpha.raw_ill {
(cls, cls)
} else {
(cls, pike_prev_dl(alpha, d, pos))
}
}

/// Haystack length above which anchored `accel_kind` skips the DFA/one-pass pre-scan.
pub(crate) const PIKE_ACCEL_MIN_LEN: u64 = 512;

/// Whether `pike_exec_kind`'s dotstar accelerator can fire on `len` bytes with `nslots` and `kind`.
#[inline]
pub(crate) fn pike_accel_active(prog: &PikeProg, len: u64, nslots: u64, kind: MatchKind) -> bool {
!prog.longest && !matches!(kind, MatchKind::LeftmostLongest) && len > PIKE_ACCEL_MIN_LEN && (prog.accel_kind >= 4 || (prog.accel_kind != 0 && nslots <= 2))
}

/// Grow `w`'s reusable arrays only if smaller than required (no-op on warm reuse).
pub(crate) fn pike_ensure_work(prog: &PikeProg, w: &mut PikeWork, nslots: u64) {
let nops: u64 = prog.ops.len() as u64;
if (w.seen.len() as u64) < nops {
{ let spare__ = nops - w.seen.len() as u64; buf_reserve(&mut w.seen, spare__) };
}
while (w.seen.len() as u64) < nops {
w.seen.push(0);
}
if (w.nxt_seen.len() as u64) < nops {
{ let spare__ = nops - w.nxt_seen.len() as u64; buf_reserve(&mut w.nxt_seen, spare__) };
}
while (w.nxt_seen.len() as u64) < nops {
w.nxt_seen.push(0);
}
if (w.best_slots.len() as u64) < nslots {
{ let spare__ = nslots - w.best_slots.len() as u64; buf_reserve(&mut w.best_slots, spare__) };
}
while (w.best_slots.len() as u64) < nslots {
w.best_slots.push(PIKE_UNSET);
}
}

#[inline]
pub(crate) fn pike_bump_gen(seen: &mut Vec<u32>, gen_: &mut u32) -> u32 {
if *gen_ >= 0xffff_fffe {
for i in 0..seen.len() as u64 {
seen[i as usize] = 0;
}
*gen_ = 1;
} else {
*gen_ = *gen_ + 1;
}
*gen_
}

/// Commit pending `undo_slot[clen..]` writes at `at` onto the persistent `SaveNode` chain.
#[inline]
pub(crate) fn pike_flush_saves(w: &mut PikeWork, ccap: &mut u32, clen: &mut u64, at: u64) -> u32 {
let ulen: u64 = w.undo_slot.len() as u64;
while *clen < ulen {
let slen: u64 = w.saves.len() as u64;
assert!(slen < PIKE_CAP_NONE as u64);
let id: u32 = slen as u32;
w.saves.push(SaveNode { prev: *ccap, slot: w.undo_slot[*clen as usize] as u32, val: at });
*ccap = id;
*clen = *clen + 1;
}
*ccap
}

/// Pop the next queued PC, unwinding any `PIKE_UNDO_TAG` markers; returns `PIKE_UNDO_TAG` when empty.
#[inline]
pub(crate) fn pike_pop_pc(w: &mut PikeWork, ccap: &mut u32, clen: &mut u64) -> u32 {
while !w.stack_pc.is_empty() {
let top: u32 = w.stack_pc.pop().expect("pop of an empty buffer");
if top != PIKE_UNDO_TAG {
return top;
}
let _ = w.undo_slot.pop().expect("pop of an empty buffer");
if (w.undo_slot.len() as u64) < *clen {
*ccap = w.saves[*ccap as u64 as usize].prev;
*clen = *clen - 1;
}
}
PIKE_UNDO_TAG
}

#[inline]
pub(crate) fn pike_push_next(w: &mut PikeWork, to: u32, ngen: u32, nslots: u64, lo: u64, ccap: &mut u32, clen: &mut u64, at: u64) {
let tou: u64 = to as u64;
if w.nxt_seen[tou as usize] == ngen {
return;
}
w.nxt_seen[tou as usize] = ngen;
w.raw_nxt_pc.push(to);
if nslots == 2 {
w.raw_nxt_cap.push(lo);
} else if nslots > 2 {
let cap: u32 = pike_flush_saves(w, ccap, clen, at);
w.raw_nxt_cap.push(cap as u64);
}
}

/// Record a winning leftmost-first match in O(1) (pending saves are flushed lazily).
#[inline]
pub(crate) fn pike_accept(w: &mut PikeWork, at: u64, nslots: u64, lo: u64, ccap: &mut u32, clen: &mut u64) {
if nslots == 2 {
w.best_slots[0] = lo;
w.best_slots[1] = at;
} else if nslots > 2 {
w.best_cap = pike_flush_saves(w, ccap, clen, at);
w.best_end = at;
}
}

#[inline]
pub(crate) fn pike_accept_longest(w: &mut PikeWork, lo: u64, at: u64, nslots: u64) {
if nslots == 0 {
return;
}
w.best_slots[0] = lo;
if nslots >= 2 {
w.best_slots[1] = at;
}
}

/// Mark reachable `SaveNode`s: `0` = dead, `2` = single reachable child (non-root),
/// `3` = live root or branch point (`>= 2` reachable children), `4` = shadowed (set later).
pub(crate) fn pike_mark_cap(saves: &Vec<SaveNode>, mark: &mut Vec<u8>, root: u32) {
if root == PIKE_CAP_NONE {
return;
}
let ru: u64 = root as u64;
let m0: u8 = mark[ru as usize];
mark[ru as usize] = 3;
if m0 != 0 {
return;
}
let mut u: u32 = saves[ru as usize].prev;
while u != PIKE_CAP_NONE {
let uu: u64 = u as u64;
let mu: u8 = mark[uu as usize];
if mu == 0 {
mark[uu as usize] = 2;
u = saves[uu as usize].prev;
} else {
if mu == 2 {
mark[uu as usize] = 3;
}
return;
}
}
}

/// Max epsilon-closure generations between two `pike_finish_step` calls: the step itself
/// plus the `byte_empty_wb` interior-byte probe. Each generation commits at most `nops + 1`
/// `SaveNode`s (one per `Save` op visited once in `w.seen`, plus the seed slot).
pub(crate) const PIKE_MAX_STEP_GENS: u64 = 2;

/// Worst-case `SaveNode` writes one `pike_finish_step` interval can emit.
pub(crate) fn pike_step_save_reserve(nops: u64) -> u64 {
assert!(nops <= PIKE_RUNTIME_MAX_OPS);
PIKE_MAX_STEP_GENS * (nops + 1)
}

/// Next `w.save_limit` after compacting down to `kept` live `SaveNode`s. Reserves
/// `pike_step_save_reserve(nops)` below `PIKE_CAP_NONE` while `kept < soft_max`, staying
/// monotonic and strictly above `kept` for all `kept <= PIKE_CAP_NONE`.
#[inline]
pub(crate) fn pike_next_save_limit(kept: u64, nops: u64) -> u64 {
assert!(kept <= PIKE_CAP_NONE as u64 && nops <= PIKE_RUNTIME_MAX_OPS);
let cap_max: u64 = PIKE_CAP_NONE as u64;
let soft_max: u64 = cap_max - pike_step_save_reserve(nops);
if kept <= soft_max / 4 {
PIKE_SAVE_INIT_LIMIT.max(kept * 4)
} else if kept < soft_max {
soft_max
} else if kept < cap_max {
cap_max
} else {
cap_max + 1
}
}

/// Compact `w.saves` in place in O(n + roots) using reusable `PikeWork` scratch. Preserves shared
/// prefixes and drops shadowed writes along each non-branching segment, so `kept <= n` and
/// `kept <= (2 * roots - 1) * nslots` always hold while retaining `w.saves` capacity.
pub(crate) fn pike_compact_saves(w: &mut PikeWork, nslots: u64, matched: bool, nops: u64) {
let n: u64 = w.saves.len() as u64;
if n == 0 {
return;
}
let cap_max: u64 = PIKE_CAP_NONE as u64;
assert!(n <= cap_max);
if (w.gc_mark.len() as u64) < n {
{ let spare__ = n - w.gc_mark.len() as u64; buf_reserve(&mut w.gc_mark, spare__) };
while (w.gc_mark.len() as u64) < n {
w.gc_mark.push(0);
}
}
for i in 0..n {
w.gc_mark[i as usize] = 0;
}
if (w.gc_remap.len() as u64) < n {
{ let spare__ = n - w.gc_remap.len() as u64; buf_reserve(&mut w.gc_remap, spare__) };
while (w.gc_remap.len() as u64) < n {
w.gc_remap.push(PIKE_CAP_NONE);
}
}
if (w.scratch.len() as u64) < nslots {
{ let spare__ = nslots - w.scratch.len() as u64; buf_reserve(&mut w.scratch, spare__) };
while (w.scratch.len() as u64) < nslots {
w.scratch.push(PIKE_UNSET);
}
}
for i in 0..w.raw_cur_cap.len() as u64 {
{ let root = w.raw_cur_cap[i as usize] as u32; pike_mark_cap(&w.saves, &mut w.gc_mark, root) };
}
if matched {
{ let root = w.best_cap; pike_mark_cap(&w.saves, &mut w.gc_mark, root) };
}
// Drop older writes to the same slot inside each disjoint non-branching chain.
for i in 0..n {
if w.gc_mark[i as usize] != 3 {
continue;
}
let mut u: u32 = i as u32;
while u != PIKE_CAP_NONE {
let uu: u64 = u as u64;
if uu != i && w.gc_mark[uu as usize] != 2 {
break;
}
let nd: SaveNode = w.saves[uu as usize];
let sl: u64 = nd.slot as u64;
if w.scratch[sl as usize] == PIKE_UNSET {
w.scratch[sl as usize] = 1;
} else {
w.gc_mark[uu as usize] = 4;
}
u = nd.prev;
}
let mut r: u32 = i as u32;
while r != u {
let nd: SaveNode = w.saves[r as u64 as usize];
w.scratch[nd.slot as u64 as usize] = PIKE_UNSET;
r = nd.prev;
}
}
// `prev < i` holds on entry, so `kept <= i` compacts in place and keeps `prev < idx`.
let mut kept: u64 = 0;
for i in 0..n {
let mk: u8 = w.gc_mark[i as usize];
if mk == 0 {
continue;
}
let nd: SaveNode = w.saves[i as usize];
let np: u32 = if nd.prev == PIKE_CAP_NONE {
PIKE_CAP_NONE
} else {
w.gc_remap[nd.prev as u64 as usize]
};
if mk == 4 {
w.gc_remap[i as usize] = np;
} else {
w.saves[kept as usize] = SaveNode { prev: np, slot: nd.slot, val: nd.val };
w.gc_remap[i as usize] = kept as u32;
kept = kept + 1;
}
}
w.saves.truncate(kept as usize);
for i in 0..w.raw_cur_cap.len() as u64 {
let r: u32 = w.raw_cur_cap[i as usize] as u32;
if r != PIKE_CAP_NONE {
w.raw_cur_cap[i as usize] = w.gc_remap[r as u64 as usize] as u64;
}
}
if matched && w.best_cap != PIKE_CAP_NONE {
w.best_cap = w.gc_remap[w.best_cap as u64 as usize];
}
w.save_limit = pike_next_save_limit(kept, nops);
}

pub(crate) fn pike_materialize_best(w: &mut PikeWork, nslots: u64) {
for s in 0..nslots {
w.best_slots[s as usize] = PIKE_UNSET;
}
w.best_slots[1] = w.best_end;
let mut u: u32 = w.best_cap;
while u != PIKE_CAP_NONE {
let nd: SaveNode = w.saves[u as u64 as usize];
let sl: u64 = nd.slot as u64;
if w.best_slots[sl as usize] == PIKE_UNSET {
w.best_slots[sl as usize] = nd.val;
}
u = nd.prev;
}
}

#[inline]
pub(crate) fn pike_reset_exec(w: &mut PikeWork, nslots: u64) {
w.raw_cur_pc.truncate(0);
w.raw_cur_cap.truncate(0);
if nslots > 2 {
w.saves.truncate(0);
w.save_limit = PIKE_SAVE_INIT_LIMIT;
w.best_cap = PIKE_CAP_NONE;
w.best_end = PIKE_UNSET;
}
}

/// Swap `raw_cur_*` with `raw_nxt_*` and reset or compact `saves`; returns `true` when the search ends.
#[inline]
pub(crate) fn pike_finish_step(w: &mut PikeWork, nslots: u64, matched: bool, anchored: bool, nops: u64) -> bool {
if w.raw_nxt_pc.is_empty() && (matched || anchored) {
return true;
}
std::mem::swap(&mut w.raw_cur_pc, &mut w.raw_nxt_pc);
std::mem::swap(&mut w.raw_cur_cap, &mut w.raw_nxt_cap);
if nslots > 2 {
if w.raw_cur_pc.is_empty() {
w.saves.truncate(0);
w.save_limit = PIKE_SAVE_INIT_LIMIT;
} else if w.saves.len() as u64 >= w.save_limit {
pike_compact_saves(w, nslots, matched, nops);
}
}
false
}

/// Evaluate a zero-width scalar guard (`Assert`, `Ahead`, `WordBound`, `PrevNotWord`, `NextNotWord`).
#[inline]
pub(crate) fn pike_guard_next(op: PikeOp, eof: u64, d: &[u8], at: u64, prev_cls: u64, prev_dl: u64, next_cls: u64) -> Option<u32> {
match op {
PikeOp::Assert { kind, to } => if pike_assertion(kind, d, at) {
Some(to)
} else {
None
},
PikeOp::Ahead { mask, inv, to } => {
let ok: bool = if next_cls <= eof {
(mask.wrapping_shr(next_cls as u32) & 1) != 0
} else {
inv
};
if ok {
Some(to)
} else {
None
}
},
PikeOp::WordBound { mask, kind, unicode, to } => {
let pc: u64 = if unicode {
prev_dl
} else {
prev_cls
};
let pw: bool = pc < eof && (mask.wrapping_shr(pc as u32) & 1) != 0;
let nw: bool = next_cls < eof && (mask.wrapping_shr(next_cls as u32) & 1) != 0;
let ok: bool = match kind {
WordBoundKind::Boundary => pw != nw,
WordBoundKind::NotBoundary => if unicode {
(at == 0 || prev_dl < eof) && (at == d.len() as u64 || next_cls < eof) && pw == nw
} else {
pw == nw
},
WordBoundKind::Start => !pw && nw,
WordBoundKind::End => pw && !nw,
WordBoundKind::StartHalf => !pw,
WordBoundKind::EndHalf => !nw,
};
if ok {
Some(to)
} else {
None
}
},
PikeOp::PrevNotWord { mask, inv, to } => {
// `PIKE_CLS_NONE` is an ill-formed byte: non-word only where `inv` says so.
let ok: bool = at == 0 || (inv && prev_cls == PIKE_CLS_NONE) || (prev_cls < eof && (mask.wrapping_shr(prev_cls as u32) & 1) == 0);
if ok {
Some(to)
} else {
None
}
},
PikeOp::NextNotWord { mask, inv, to } => {
let ok: bool = (inv && next_cls == PIKE_CLS_NONE) || (next_cls <= eof && (mask.wrapping_shr(next_cls as u32) & 1) == 0);
if ok {
Some(to)
} else {
None
}
},
_ => None,
}
}

/// Iterative DFS epsilon closure from `start_pc` at byte `at`, fused with `raw_nxt_*` stepping and
/// lazy persistent `SaveNode` commits. Returns `true` if a `Match` was recorded.
pub(crate) fn pike_add_thread(prog: &PikeProg, w: &mut PikeWork, ops: &[PikeOp], d: &[u8], start_pc: u32, at: u64, prev_cls: u64, prev_dl: u64, next_cls: u64, nslots: u64, end_at: Option<u64>, in_cap: u64, seed_start: bool, can_step: bool, kind: MatchKind) -> bool {
w.stack_pc.truncate(0);
let lo: u64 = if seed_start {
at
} else {
in_cap
};
let mut ccap: u32 = if nslots > 2 && !seed_start {
in_cap as u32
} else {
PIKE_CAP_NONE
};
let mut clen: u64 = 0;
if nslots > 2 {
w.undo_slot.truncate(0);
if seed_start {
w.undo_slot.push(0);
}
}
let longest: bool = (prog.longest || matches!(kind, MatchKind::LeftmostLongest)) && matches!(end_at, None) && nslots == 2;
let mut found: bool = false;
let gen_: u32 = w.gen_;
let ngen: u32 = w.nxt_gen;
let mut pc: u32 = start_pc;
loop {
let pcu: u64 = pc as u64;
if w.seen[pcu as usize] != gen_ {
w.seen[pcu as usize] = gen_;
let op: PikeOp = ops[pcu as usize];
match op {
PikeOp::Match => {
let at_end: bool = match end_at {
None => true,
Some(end) => at == end,
};
if at_end {
if !longest {
pike_accept(w, at, nslots, lo, &mut ccap, &mut clen);
return true;
}
found = true;
}
},
PikeOp::Sym { mask, to } => {
if can_step && next_cls < 64 && (mask.wrapping_shr(next_cls as u32) & 1) != 0 {
pike_push_next(w, to, ngen, nslots, lo, &mut ccap, &mut clen, at);
}
},
PikeOp::Fork { first, second } | PikeOp::Loop { first, second, .. } => {
w.stack_pc.push(second);
pc = first;
continue;
},
PikeOp::Save { slot, to } => {
if nslots > 2 && (slot as u64) < nslots {
w.undo_slot.push(slot);
w.stack_pc.push(PIKE_UNDO_TAG);
}
pc = to;
continue;
},
_ => {
if let Some(to) = pike_guard_next(op, prog.eof_cls, d, at, prev_cls, prev_dl, next_cls) {
pc = to;
continue;
}
},
}
}
pc = pike_pop_pc(w, &mut ccap, &mut clen);
if pc == PIKE_UNDO_TAG {
break;
}
}
found
}

#[inline]
pub(crate) fn pike_is_ascii_word(b: u8) -> bool {
is_ascii_word_byte(b)
}

#[inline]
pub(crate) fn pike_raw_decode_utf8(d: &[u8], at: u64) -> (u32, u64) {
if at >= d.len() as u64 {
return (0, 0);
}
let b: u8 = d[at as usize];
if b < 128 {
return (b as u32, 1);
}
let w: u64 = match_utf8(d, at);
if w < 2 {
return (0, 0);
}
let c1: u32 = (d[at.wrapping_add(1) as usize] & 63) as u32;
let sc: u32 = if w == 2 {
(((b & 31) as u32) << 6) | c1
} else if w == 3 {
(((b & 15) as u32) << 12) | (c1 << 6) | (d[at.wrapping_add(2) as usize] & 63) as u32
} else {
(((b & 7) as u32) << 18) | (c1 << 12) | (((d[at.wrapping_add(2) as usize] & 63) as u32) << 6) | (d[at.wrapping_add(3) as usize] & 63) as u32
};
(sc, w)
}

/// How the raw-byte VM reads the scalar or byte adjacent to a word-boundary check.
#[derive(Clone, Copy, Debug)]
pub(crate) enum RawWordMode {
Ascii,
Exact,
DecodeLast,
Lossy,
}

/// Evaluate `(valid, is_word)` for the scalar/byte ending at `at` in `d`.
/// `Ascii` reads the preceding raw byte; `DecodeLast` lets stray continuation bytes inherit the
/// preceding scalar within the 3-byte lookback (`p + w <= at`); `Exact` requires the scalar to end
/// at `at`; `Lossy` reads a stray byte as a valid width-1 non-word scalar. Mid-scalar offsets
/// return `(false, false)`.
pub(crate) fn pike_raw_prev_word(d: &[u8], at: u64, mode: RawWordMode) -> (bool, bool) {
if at == 0 {
return (true, false);
}
let lb: u8 = d[(at - 1) as usize];
if matches!(mode, RawWordMode::Ascii) || lb < 128 {
return (true, pike_is_ascii_word(lb));
}
let mut p: u64 = at - 1;
let mut back: u64 = 0;
while p > 0 && back < 3 && (d[p as usize] & 192) == 128 {
p = p - 1;
back = back + 1;
}
let (sc, w): (u32, u64) = pike_raw_decode_utf8(d, p);
if w > 0 && p + w == at {
return (true, is_word_scalar(sc));
}
if w > 0 && p + w > at {
return (false, false);
}
match mode {
RawWordMode::DecodeLast => if w > 0 {
(true, is_word_scalar(sc))
} else {
(false, false)
},
RawWordMode::Lossy => (true, false),
RawWordMode::Exact | RawWordMode::Ascii => (false, false),
}
}

/// Evaluate `(valid, is_word)` for the scalar/byte starting at `at` in `d`; lossy `raw_ill`
/// reads a width-1 stray byte at a scalar boundary as a non-word scalar.
pub(crate) fn pike_raw_next_word(d: &[u8], at: u64, mode: RawWordMode) -> (bool, bool) {
if at >= d.len() as u64 {
return (true, false);
}
let rb: u8 = d[at as usize];
if matches!(mode, RawWordMode::Ascii) || rb < 128 {
return (true, pike_is_ascii_word(rb));
}
let (sc, w): (u32, u64) = pike_raw_decode_utf8(d, at);
if w > 0 {
(true, is_word_scalar(sc))
} else {
(matches!(mode, RawWordMode::Lossy) && align_utf8_ceil(d, at) == at, false)
}
}

pub(crate) fn pike_raw_set_matches_at(s: &Set, d: &[u8], at: u64, raw_ill: bool) -> bool {
if at >= d.len() as u64 {
return false;
}
let b: u8 = d[at as usize];
if b < 128 {
return pat_holds(s, b as u64);
}
if pat_holds(s, PAT_RAW_BASE + (b as u64 - 128)) {
return true;
}
let (sc, w): (u32, u64) = pike_raw_decode_utf8(d, at);
if w > 0 {
return pat_holds(s, sc as u64);
}
raw_ill && align_utf8_ceil(d, at) == at && pat_holds(s, 0xdc00 + b as u64)
}

pub(crate) fn pike_add_thread_raw(prog: &PikeProg, w: &mut PikeWork, ops: &[PikeOp], d: &[u8], start_pc: u32, at: u64, nslots: u64, end_at: Option<u64>, in_cap: u64, seed_start: bool, can_step: bool, match_kind: MatchKind) -> bool {
w.stack_pc.truncate(0);
let lo: u64 = if seed_start {
at
} else {
in_cap
};
let mut ccap: u32 = if nslots > 2 && !seed_start {
in_cap as u32
} else {
PIKE_CAP_NONE
};
let mut clen: u64 = 0;
if nslots > 2 {
w.undo_slot.truncate(0);
if seed_start {
w.undo_slot.push(0);
}
}
let longest: bool = (prog.longest || matches!(match_kind, MatchKind::LeftmostLongest)) && matches!(end_at, None) && nslots == 2;
let mut found: bool = false;
let gen_: u32 = w.gen_;
let ngen: u32 = w.nxt_gen;
let mut pc: u32 = start_pc;
loop {
let pcu: u64 = pc as u64;
if w.seen[pcu as usize] != gen_ {
w.seen[pcu as usize] = gen_;
match ops[pcu as usize] {
PikeOp::Match => {
let at_end: bool = match end_at {
None => true,
Some(end) => at == end,
};
if at_end {
if !longest {
pike_accept(w, at, nslots, lo, &mut ccap, &mut clen);
return true;
}
found = true;
}
},
PikeOp::ByteSym { set_id, to } => {
if can_step && byte_mask256_holds(prog.byte_sets[set_id as u64 as usize], d[at as usize]) {
pike_push_next(w, to, ngen, nslots, lo, &mut ccap, &mut clen, at);
}
},
PikeOp::IllByteSym { set_id, to } => {
if can_step && byte_mask256_holds(prog.byte_sets[set_id as u64 as usize], d[at as usize]) && match_utf8(d, at) == 0 && align_utf8_ceil(d, at) == at {
pike_push_next(w, to, ngen, nslots, lo, &mut ccap, &mut clen, at);
}
},
PikeOp::Fork { first, second } | PikeOp::Loop { first, second, .. } => {
w.stack_pc.push(second);
pc = first;
continue;
},
PikeOp::Save { slot, to } => {
if nslots > 2 && (slot as u64) < nslots {
w.undo_slot.push(slot);
w.stack_pc.push(PIKE_UNDO_TAG);
}
pc = to;
continue;
},
PikeOp::Assert { kind, to } => {
if pike_assertion(kind, d, at) {
pc = to;
continue;
}
},
PikeOp::RawNot { set_id, reject_ill, to } => {
let bad_utf8: bool = reject_ill && at < d.len() as u64 && d[at as usize] >= 128 && match_utf8(d, at) == 0;
if !bad_utf8 && !pike_raw_set_matches_at(&prog.raw_not_sets[set_id as u64 as usize], d, at, prog.raw_ill) {
pc = to;
continue;
}
},
PikeOp::RawWordBound { unicode, kind, to } => {
let mode: RawWordMode = if !unicode {
RawWordMode::Ascii
} else if prog.raw_ill {
RawWordMode::Lossy
} else {
RawWordMode::DecodeLast
};
let (pv, pw): (bool, bool) = pike_raw_prev_word(d, at, mode);
let (nv, nw): (bool, bool) = pike_raw_next_word(d, at, mode);
let ok: bool = match kind {
WordBoundKind::Boundary => pw != nw,
WordBoundKind::NotBoundary => if unicode {
pv && nv && pw == nw
} else {
pw == nw
},
WordBoundKind::Start => !pw && nw,
WordBoundKind::End => pw && !nw,
WordBoundKind::StartHalf => !pw,
WordBoundKind::EndHalf => !nw,
};
if ok {
pc = to;
continue;
}
},
PikeOp::RawPrevNotWord { unicode, to } => {
let mode: RawWordMode = if !unicode {
RawWordMode::Ascii
} else if prog.raw_ill {
RawWordMode::Lossy
} else {
RawWordMode::Exact
};
let (pv, pw): (bool, bool) = pike_raw_prev_word(d, at, mode);
if pv && !pw {
pc = to;
continue;
}
},
PikeOp::RawNextNotWord { unicode, to } => {
let mode: RawWordMode = if !unicode {
RawWordMode::Ascii
} else if prog.raw_ill {
RawWordMode::Lossy
} else {
RawWordMode::Exact
};
let (nv, nw): (bool, bool) = pike_raw_next_word(d, at, mode);
if nv && !nw {
pc = to;
continue;
}
},
_ => {},
}
}
pc = pike_pop_pc(w, &mut ccap, &mut clen);
if pc == PIKE_UNDO_TAG {
break;
}
}
found
}

pub(crate) fn pike_exec_raw(prog: &PikeProg, w: &mut PikeWork, d: &[u8], from: u64, nslots: u64, end_at: Option<u64>, start_only: bool, raw_from: bool, kind: MatchKind) -> bool {
let limit: u64 = match end_at {
None => d.len() as u64,
Some(end) => {
if end > d.len() as u64 {
return false;
}
end
},
};
if from > limit || prog.ops.is_empty() {
return false;
}
if prog.anchored && from > 0 {
return false;
}
if limit.wrapping_sub(from) < prog.min_bytes {
return false;
}
pike_reset_exec(w, nslots);
let mut ensured: bool = false;
let ops = &prog.ops[..prog.ops.len()];
let anchored: bool = prog.anchored || matches!(end_at, Some(_)) || start_only;
let use_inner: bool = !anchored && inner_ready(prog.inner, d, from);
let use_lead: bool = !anchored && !use_inner && !matches!(prog.lead, LeadSkip::None);
let use_skip: bool = !anchored && !use_inner && !use_lead && !matches!(prog.skip, SkipKind::None);
let min_b: u64 = inner_min_before(prog.inner);
let lead_lit = prog.lead_lit.as_bytes();
let mut has_hit: bool = false;
let mut next_hit: u64 = 0;
let mut matched: bool = false;
let mut at: u64 = from;
loop {
if !anchored && !matched && w.raw_cur_pc.is_empty() && at < d.len() as u64 {
let mut jump: u64 = at;
if let Some(td) = &prog.teddy {
jump = td.find_candidate_at(d, at);
if jump >= d.len() as u64 {
break;
}
} else if use_inner && (!has_hit || at.wrapping_add(min_b) > next_hit) {
let (floor, hit) = inner_next_floor(prog.inner, d, at);
if hit >= d.len() as u64 {
break;
}
has_hit = true;
next_hit = hit;
jump = floor;
} else if use_lead {
jump = lead_next(prog.lead, lead_lit, d, at);
if jump >= d.len() as u64 {
break;
}
} else if use_skip && !skip_hits_byte(prog.skip, d[at as usize]) {
jump = skip_next(prog.skip, d, at.wrapping_add(1));
if jump >= d.len() as u64 {
break;
}
}
if jump > at {
at = jump;
}
if (d.len() as u64).wrapping_sub(at) < prog.min_bytes {
break;
}
}
if !ensured {
pike_ensure_work(prog, w, nslots);
ensured = true;
}
w.gen_ = pike_bump_gen(&mut w.seen, &mut w.gen_);
let can_step: bool = at < limit;
if can_step {
w.raw_nxt_pc.truncate(0);
w.raw_nxt_cap.truncate(0);
w.nxt_gen = pike_bump_gen(&mut w.nxt_seen, &mut w.nxt_gen);
}
let longest: bool = (prog.longest || matches!(kind, MatchKind::LeftmostLongest)) && matches!(end_at, None) && nslots == 2;
let nraw: u64 = w.raw_cur_pc.len() as u64;
for ti in 0..nraw {
let in_cap: u64 = if nslots >= 2 {
w.raw_cur_cap[ti as usize]
} else {
0
};
if longest && matched && in_cap > w.best_slots[0] {
break;
}
if { let start_pc = w.raw_cur_pc[ti as usize]; pike_add_thread_raw(prog, w, ops, d, start_pc, at, nslots, end_at, in_cap, false, can_step, kind) } {
if !longest {
matched = true;
break;
}
if !matched || in_cap < w.best_slots[0] || (in_cap == w.best_slots[0] && at > w.best_slots[1]) {
pike_accept_longest(w, in_cap, at, nslots);
}
matched = true;
}
}
// UTF-8 lowering is an implementation detail. A scalar search must not seed
// an empty match between continuation bytes, even on the byte machine.
if !matched && (!anchored || at == from) && ((raw_from && !prog.raw_ill) || prog.byte_mode || align_utf8_ceil(d, at) == at) && w.seen[prog.start as u64 as usize] != w.gen_ {
if pike_add_thread_raw(prog, w, ops, d, prog.start, at, nslots, end_at, at, true, can_step, kind) {
if longest {
pike_accept_longest(w, at, at, nslots);
}
matched = true;
}
}
if matched && nslots == 0 {
return true;
}
if !can_step {
break;
}
if pike_finish_step(w, nslots, matched, anchored, ops.len() as u64) {
break;
}
at = at.wrapping_add(1);
}
if matched && nslots > 2 {
pike_materialize_best(w, nslots);
}
matched
}

/// Decode one valid UTF-8 scalar for one-pass execution; returns `cls == PIKE_CLS_NONE` on ill-formed bytes.
#[inline(always)]
pub(crate) fn pike_onepass_decode(alpha: &Alphabet, d: &[u8], at: u64, eof: u64) -> WideStep {
if at >= d.len() as u64 {
return WideStep { width: 0, cls: eof };
}
let nb: u8 = d[at as usize];
if nb < 128 {
return WideStep { width: 1, cls: alpha.ascii[(nb as u64 & 127) as usize] as u64 };
}
let ws: WideStep = pike_step(alpha, d, at);
if ws.width < 2 {
WideStep { width: 0, cls: PIKE_CLS_NONE }
} else {
ws
}
}

#[inline]
pub(crate) fn pike_skip_saves(ops: &[PikeOp], start: u32) -> u32 {
let mut cur: u32 = start;
let mut steps: u64 = 0;
while steps < 6 {
if let PikeOp::Save { to, .. } = ops[cur as u64 as usize] {
cur = to;
steps = steps + 1;
} else {
break;
}
}
cur
}

/// Exit target and class-overlap relation of a greedy single-class `PikeOp.Loop` self-loop.
#[derive(Clone, Copy, Debug)]
pub(crate) enum GreedyLoopExit {
Match,
DisjointSym(u64),
PartialSym(u64),
SubsetSym(u64),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct GreedySelfLoop {
pub(crate) loop_mask: u64,
pub(crate) exit: GreedyLoopExit,
}

/// Classify a greedy single-class self-loop (`second == exit`, `ops[first]` is `Sym` back to `pc`)
/// whose exit (past up to 6 `Save` ops) is `Match` or `Sym`. Shared by one-pass and bit-state.
#[inline]
pub(crate) fn pike_greedy_self_loop(ops: &[PikeOp], pc: u32, first: u32, second: u32, exit: u32) -> Option<GreedySelfLoop> {
if second != exit {
return None;
}
let PikeOp::Sym { mask: loop_mask, to } = ops[first as u64 as usize] else {
return None;
};
if to != pc {
return None;
}
let after: PikeOp = ops[pike_skip_saves(ops, second) as u64 as usize];
if matches!(after, PikeOp::Match) {
return Some(GreedySelfLoop { loop_mask, exit: GreedyLoopExit::Match });
}
if let PikeOp::Sym { mask: exit_mask, .. } = after {
let overlap: u64 = exit_mask & loop_mask;
let kind: GreedyLoopExit = if overlap == exit_mask {
GreedyLoopExit::SubsetSym(exit_mask)
} else if overlap == 0 {
GreedyLoopExit::DisjointSym(exit_mask)
} else {
GreedyLoopExit::PartialSym(exit_mask)
};
return Some(GreedySelfLoop { loop_mask, exit: kind });
}
None
}

/// Sound liveness probe: returns `false` only when `pc` is proven dead at `at`.
/// Uses an explicit fixed 24-slot stack matching the 24-op step budget (no recursion, no heap).
pub(crate) fn pike_onepass_can_live(ops: &[PikeOp], alpha: &Alphabet, eof: u64, d: &[u8], pc: u32, at: u64, prev_cls: u64, prev_dl: u64, next_cls: u64, next_w: u64) -> bool {
let mut stack: [u32; 24] = [0u32; 24];
let mut budget: u64 = stack.len() as u64;
let mut sp: u64 = 0;
let mut cur: u32 = pc;
while budget > 0 {
budget = budget.wrapping_sub(1);
let op: PikeOp = ops[cur as u64 as usize];
match op {
PikeOp::Match => return true,
PikeOp::Sym { mask, to } => {
if at < d.len() as u64 && next_cls < eof && (mask.wrapping_shr(next_cls as u32) & 1) != 0 {
let mut p: u64 = at.wrapping_add(next_w);
let mut pk: u32 = to;
let mut peeks: u64 = 0;
let mut saves: u64 = 0;
let mut dead: bool = false;
while peeks < 3 && saves < 8 {
match ops[pk as u64 as usize] {
PikeOp::Save { to: nt, .. } => {
pk = nt;
saves = saves.wrapping_add(1);
},
PikeOp::Sym { mask: pm, to: nt } => {
if p >= d.len() as u64 {
dead = true;
break;
}
let pb: u8 = d[p as usize];
if pb >= 128 {
return true;
}
let pc2: u64 = alpha.ascii[pb as u64 as usize] as u64;
if pc2 >= eof || (pm.wrapping_shr(pc2 as u32) & 1) == 0 {
dead = true;
break;
}
p = p.wrapping_add(1);
pk = nt;
peeks = peeks.wrapping_add(1);
},
_ => return true,
}
}
if !dead {
return true;
}
}
},
PikeOp::Save { to, .. } => {
cur = to;
continue;
},
PikeOp::Fork { first, second } | PikeOp::Loop { first, second, .. } => {
// Each push consumes one unit of `budget` (initially 24), so `sp < 24` holds.
if sp >= stack.len() as u64 {
return true;
}
stack[sp as usize] = second;
sp = sp.wrapping_add(1);
cur = first;
continue;
},
PikeOp::Assert { .. } | PikeOp::Ahead { .. } | PikeOp::WordBound { .. } | PikeOp::PrevNotWord { .. } | PikeOp::NextNotWord { .. } => {
if let Some(nxt) = pike_guard_next(op, eof, d, at, prev_cls, prev_dl, next_cls) {
cur = nxt;
continue;
}
},
_ => return true,
}
if sp == 0 {
return false;
}
sp = sp.wrapping_sub(1);
cur = stack[sp as usize];
}
true
}

/// Speculative single-thread anchored leftmost-first execution over valid UTF-8 into a caller-owned
/// 16-slot stack array (zero heap allocation). Never skips a live higher-priority branch; returns
/// `false` on ill-formed UTF-8, epsilon cycle, or dead end so the caller falls back to `pike_exec`.
pub(crate) fn pike_try_onepass_slots(prog: &PikeProg, alpha: &Alphabet, d: &[u8], lo: u64, nslots: u64, slots: &mut [u64; 16]) -> bool {
if prog.raw_bytes || prog.longest || matches!(prog.run, Some(_)) || prog.ops.is_empty() || lo > d.len() as u64 || nslots > CAP_INLINE_SLOTS {
return false;
}
if (prog.anchored && lo > 0) || (d.len() as u64).wrapping_sub(lo) < prog.min_bytes {
return false;
}
let eof: u64 = prog.eof_cls;
let (mut prev_cls, mut prev_dl) = pike_prev_pair(alpha, d, lo);
let init: WideStep = pike_onepass_decode(alpha, d, lo, eof);
if init.cls == PIKE_CLS_NONE {
return false;
}
let mut next_cls: u64 = init.cls;
let mut next_w: u64 = init.width;
if nslots > 0 {
slots[0] = lo;
}
let ops = &prog.ops[..prog.ops.len()];
let mut pc: u32 = prog.start;
let mut at: u64 = lo;
let mut eps: u64 = 0;
loop {
let op: PikeOp = ops[pc as u64 as usize];
match op {
PikeOp::Sym { mask, to } => {
if next_cls >= eof || (mask.wrapping_shr(next_cls as u32) & 1) == 0 {
return false;
}
prev_cls = next_cls;
prev_dl = next_cls;
at = at.wrapping_add(next_w);
pc = to;
eps = 0;
let ns: WideStep = pike_onepass_decode(alpha, d, at, eof);
if ns.cls == PIKE_CLS_NONE {
return false;
}
next_cls = ns.cls;
next_w = ns.width;
},
PikeOp::Save { slot, to } => {
let su: u64 = slot as u64;
if su < nslots {
slots[(su & 15) as usize] = at;
}
pc = to;
eps = eps.wrapping_add(1);
if eps > 64 {
return false;
}
},
PikeOp::Match => {
if nslots >= 2 {
slots[1] = at;
}
return true;
},
PikeOp::Fork { first, second } | PikeOp::Loop { first, second, .. } => {
if let PikeOp::Loop { exit, .. } = op {
// Greedy single-class self-loop exiting to `Match` or a disjoint `Sym`.
if let Some(gl) = pike_greedy_self_loop(ops, pc, first, second, exit) {
let ex_ok: bool = match gl.exit {
GreedyLoopExit::Match | GreedyLoopExit::DisjointSym(_) => true,
GreedyLoopExit::SubsetSym(_) => return false,
GreedyLoopExit::PartialSym(_) => false,
};
if ex_ok {
let lm: u64 = gl.loop_mask;
while next_cls < eof && (lm.wrapping_shr(next_cls as u32) & 1) != 0 {
prev_cls = next_cls;
prev_dl = next_cls;
at = at.wrapping_add(next_w);
let ns: WideStep = pike_onepass_decode(alpha, d, at, eof);
if ns.cls == PIKE_CLS_NONE {
return false;
}
next_cls = ns.cls;
next_w = ns.width;
}
pc = second;
eps = 0;
continue;
}
}
// Lazy single-class self-loop skipping scalars that cannot enter `first`'s `Sym`.
if let PikeOp::Sym { mask: lm, to: lto } = ops[second as u64 as usize] {
if lto == pc {
if let PikeOp::Sym { mask: em, .. } = ops[pike_skip_saves(ops, first) as u64 as usize] {
while next_cls < eof && (em.wrapping_shr(next_cls as u32) & 1) == 0 && (lm.wrapping_shr(next_cls as u32) & 1) != 0 {
prev_cls = next_cls;
prev_dl = next_cls;
at = at.wrapping_add(next_w);
eps = 0;
let ns: WideStep = pike_onepass_decode(alpha, d, at, eof);
if ns.cls == PIKE_CLS_NONE {
return false;
}
next_cls = ns.cls;
next_w = ns.width;
}
}
}
}
}
eps = eps.wrapping_add(1);
if eps > 64 {
return false;
}
if pike_onepass_can_live(ops, alpha, eof, d, first, at, prev_cls, prev_dl, next_cls, next_w) {
pc = first;
} else {
pc = second;
}
},
_ => match pike_guard_next(op, eof, d, at, prev_cls, prev_dl, next_cls) {
Some(nxt) => {
pc = nxt;
eps = eps.wrapping_add(1);
if eps > 64 {
return false;
}
},
None => return false,
},
}
}
}

/// Whether `cls` represents strictly the single ASCII byte `want` among `0..128`.
pub(crate) fn pike_solo_ascii(alpha: &Alphabet, want: u8, cls: u64) -> bool {
for b in 0u64..128 {
if b != want as u64 && alpha.ascii[b as usize] as u64 == cls {
return false;
}
}
true
}

/// Extract a required ASCII literal prefix (`1..=16` bytes) starting at `start`, returning `(len, ends_match)`.
pub(crate) fn pike_extract_lit(ops: &[PikeOp], alpha: &Alphabet, eof: u64, wide_cls: u64, start: u32, lit: &mut [u8; 16]) -> (u8, bool) {
let mut llen: u64 = 0;
let mut cur: u32 = start;
let mut steps: u64 = 0;
while steps < 24 {
steps = steps + 1;
match ops[cur as u64 as usize] {
PikeOp::Match => return (llen as u8, true),
PikeOp::Save { slot, to: nxt } => if slot >= 2 {
cur = nxt;
} else {
break;
},
PikeOp::Sym { mask: em, to: nxt } => {
if llen >= 16 || em.count_ones() as u64 != 1 {
break;
}
let ec: u64 = em.trailing_zeros() as u64;
if ec >= eof || ec == wide_cls {
break;
}
let mut found_b: u8 = 0;
let mut cnt: u64 = 0;
for b in 0u64..128 {
if alpha.ascii[b as usize] as u64 == ec {
found_b = b as u8;
cnt = cnt + 1;
if cnt > 1 {
break;
}
}
}
if cnt != 1 {
break;
}
lit[llen as usize] = found_b;
llen = llen + 1;
cur = nxt;
},
_ => break,
}
}
(llen as u8, false)
}

/// Whether no symbol matches LF and every path from `start` to `Match` passes through `accel_pc`.
pub(crate) fn pike_sole_line(ops: &[PikeOp], start: u32, accel_pc: u32, nl_bit: u64) -> bool {
assert!(ops.len() <= 256);
for i in 0u64..ops.len() as u64 {
match ops[i as usize] {
PikeOp::Sym { mask, .. } => if (mask & nl_bit) != 0 {
return false;
},
PikeOp::ByteSym { .. } | PikeOp::IllByteSym { .. } | PikeOp::RawNot { .. } | PikeOp::RawWordBound { .. } | PikeOp::RawPrevNotWord { .. } | PikeOp::RawNextNotWord { .. } => return false,
_ => {},
}
}
let mut vis: [bool; 256] = [false; 256];
let mut stk: [u32; 256] = [0u32; 256];
let mut sp: u64 = 0;
if (start as u64) < ops.len() as u64 && start != accel_pc {
vis[(start as u64 & 255) as usize] = true;
stk[0] = start;
sp = 1;
}
while sp > 0 {
sp -= 1;
let pc: u64 = stk[(sp & 255) as usize] as u64;
let mut t0: u32 = accel_pc;
let mut t1: u32 = accel_pc;
let mut t2: u32 = accel_pc;
match ops[pc as usize] {
PikeOp::Match => return false,
PikeOp::Sym { to, .. } | PikeOp::Ahead { to, .. } | PikeOp::WordBound { to, .. } | PikeOp::PrevNotWord { to, .. } | PikeOp::NextNotWord { to, .. } | PikeOp::Save { to, .. } | PikeOp::Assert { to, .. } => {
t0 = to;
},
PikeOp::Fork { first, second } => {
t0 = first;
t1 = second;
},
PikeOp::Loop { first, second, exit } => {
t0 = first;
t1 = second;
t2 = exit;
},
_ => return false,
}
if t0 != accel_pc && (t0 as u64) < ops.len() as u64 && !vis[(t0 as u64 & 255) as usize] {
vis[(t0 as u64 & 255) as usize] = true;
stk[(sp & 255) as usize] = t0;
sp += 1;
}
if t1 != accel_pc && (t1 as u64) < ops.len() as u64 && !vis[(t1 as u64 & 255) as usize] {
vis[(t1 as u64 & 255) as usize] = true;
stk[(sp & 255) as usize] = t1;
sp += 1;
}
if t2 != accel_pc && (t2 as u64) < ops.len() as u64 && !vis[(t2 as u64 & 255) as usize] {
vis[(t2 as u64 & 255) as usize] = true;
stk[(sp & 255) as usize] = t2;
sp += 1;
}
}
true
}

/// Precompute at compile time whether `prog` holds a single dotstar self-loop to accelerate in `pike_exec`:
/// 1 = greedy `.*$` (LF), 2 = lazy `.*?lit` (non-LF), 3 = lazy `(?s).*?lit`, 4 = greedy `.*lit` (non-LF),
/// 5 = greedy `(?s).*lit`, 6 = lazy `.*?lit...` (non-LF), 7 = lazy `(?s).*?lit...`.
pub(crate) fn pike_init_accel(prog: &mut PikeProg, alpha: &Alphabet) {
if prog.raw_bytes || prog.byte_empty_wb || matches!(prog.run, Some(_)) || prog.eof_cls == 0 || prog.eof_cls >= 64 {
return;
}
let ops = &prog.ops[..prog.ops.len()];
if ops.is_empty() || ops.len() > 256 {
return;
}
let all_ne: u64 = (1u64 << prog.eof_cls) - 1;
let nl_cls: u64 = alpha.ascii[10] as u64;
let all_no_nl: u64 = all_ne ^ (1u64 << nl_cls);
let solo_nl: bool = pike_solo_ascii(alpha, 10, nl_cls);
let flat_wide: bool = alpha.pages.is_empty() && alpha.cells.len() <= 1;
let wide_cls: u64 = if alpha.cells.len() == 1 {
alpha.cells[0] as u64
} else {
255
};
for i in 0..ops.len() as u64 {
let pc0: u32 = i as u32;
let PikeOp::Loop { first, second, .. } = ops[i as usize] else {
continue;
};
if let PikeOp::Sym { mask, to } = ops[first as u64 as usize] && to == pc0 {
if mask == all_no_nl && solo_nl && let PikeOp::Assert { kind: AssertKind::EndLine(false), to: t2 } = ops[second as u64 as usize] && matches!(ops[t2 as u64 as usize], PikeOp::Match) {
prog.accel_pc = pc0;
prog.accel_kind = 1;
return;
}
if flat_wide && (mask == all_ne || (mask == all_no_nl && solo_nl)) {
let mut lit: [u8; 16] = [0u8; 16];
let (raw_len, _em) = pike_extract_lit(ops, alpha, prog.eof_cls, wide_cls, second, &mut lit);
let mut llen: u8 = raw_len;
if mask != all_ne {
for k in 0u64..16 {
if k >= llen as u64 {
break;
}
if lit[k as usize] == 10 {
llen = k as u8;
break;
}
}
}
if llen >= 1 {
prog.accel_pc = pc0;
prog.accel_kind = if mask == all_ne {
5
} else {
4
};
prog.accel_len = llen;
prog.accel_lit = lit;
prog.accel_sole_line = mask != all_ne && !alpha.raw_ill && pike_sole_line(ops, prog.start, pc0, 1u64 << nl_cls);
return;
}
}
}
if flat_wide && let PikeOp::Sym { mask, to } = ops[second as u64 as usize] && to == pc0 && (mask == all_ne || (mask == all_no_nl && solo_nl)) {
let mut lit: [u8; 16] = [0u8; 16];
let (mut llen, ends_match) = pike_extract_lit(ops, alpha, prog.eof_cls, wide_cls, first, &mut lit);
if ends_match && llen >= 1 {
prog.accel_pc = pc0;
prog.accel_kind = if mask == all_ne {
3
} else {
2
};
prog.accel_len = llen;
prog.accel_lit = lit;
return;
}
if mask != all_ne {
for k in 0u64..16 {
if k >= llen as u64 {
break;
}
if lit[k as usize] == 10 {
llen = k as u8;
break;
}
}
}
if llen >= 1 {
prog.accel_pc = pc0;
prog.accel_kind = if mask == all_ne {
7
} else {
6
};
prog.accel_len = llen;
prog.accel_lit = lit;
prog.accel_sole_line = mask != all_ne && !alpha.raw_ill && pike_sole_line(ops, prog.start, pc0, 1u64 << nl_cls);
return;
}
}
}
}

#[inline]
pub(crate) fn pike_find_lit(d: &[u8], from: u64, to: u64, lit: [u8; 16], llen: u64) -> u64 {
assert!(from <= to && to <= d.len() as u64 && llen >= 1 && llen <= 16);
if llen == 1 {
rt::bytes::find_byte(d, from, to, lit[0])
} else {
rt::bytes::find(d, from, to, &lit[..llen as usize])
}
}

/// Core linear-time `O(m * n)` PikeVM simulation over `d` starting at byte `from`.
/// `end_at: .Some(end)` matches strictly `from..end` (seeding only at `from` and accepting
/// `Match` only at `end`) while evaluating assertions and word boundaries against the full `d`.
/// `end_at: .None` searches the rest of `d` leftmost-first.
/// When `start_only` is true, seeds `prog.start` only at `at == from` (DFA-prefiltered capture).
/// `raw_from` keeps `from` even on a continuation byte (a `[u8]` haystack is addressed in bytes).
pub(crate) fn pike_exec(prog: &PikeProg, alpha: &Alphabet, w: &mut PikeWork, d: &[u8], from: u64, nslots: u64, end_at: Option<u64>, start_only: bool, raw_from: bool) -> bool {
pike_exec_kind(prog, alpha, w, d, from, nslots, end_at, start_only, raw_from, MatchKind::LeftmostFirst)
}

/// Like `pike_exec`, combining per-call `kind` with `prog.longest` for whole-match (`nslots == 2`) spans.
pub(crate) fn pike_exec_kind(prog: &PikeProg, alpha: &Alphabet, w: &mut PikeWork, d: &[u8], from: u64, nslots: u64, end_at: Option<u64>, start_only: bool, raw_from: bool, kind: MatchKind) -> bool {
let want_longest: bool = prog.longest || matches!(kind, MatchKind::LeftmostLongest);
if let Some(run) = &prog.run {
if let Some(end) = end_at {
if end > d.len() as u64 || from > end {
return false;
}
let check_utf8: bool = matches!(run.atom, RunAtom::Scalars { .. }) || (!prog.byte_mode && !(raw_from && !alpha.raw_ill));
if check_utf8 && (align_utf8_ceil(d, from) != from || align_utf8_ceil(d, end) != end) {
return false;
}
// CountedRun carries no assertions, so slicing d[from..end] after the UTF-8 guard preserves semantics.
if matches!(run_find(run, alpha, &d[from as usize..end as usize], 0, RunQuery::Whole), None) {
return false;
}
if nslots == 0 {
return true;
}
pike_ensure_work(prog, w, nslots);
run_slots(run, d, Span { lo: from, hi: end }, nslots, w);
return true;
}
let q: RunQuery = if nslots == 0 {
RunQuery::Any
} else if want_longest && nslots == 2 {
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
return pike_exec_raw(prog, w, d, from, nslots, end_at, start_only, raw_from, kind);
}
let limit: u64 = match end_at {
None => d.len() as u64,
Some(end) => {
if end > d.len() as u64 {
return false;
}
end
},
};
if from > limit || prog.ops.is_empty() {
return false;
}
if prog.anchored && from > 0 {
return false;
}
let start: u64 = if (raw_from && !alpha.raw_ill) || prog.byte_mode {
from
} else {
align_utf8_ceil(d, from)
};
if (start_only || matches!(end_at, Some(_))) && start != from {
return false;
}
if start > limit || limit.wrapping_sub(start) < prog.min_bytes {
return false;
}
pike_reset_exec(w, nslots);
let mut ensured: bool = false;
let ops = &prog.ops[..prog.ops.len()];
let anchored: bool = prog.anchored || matches!(end_at, Some(_)) || start_only;
let use_inner: bool = !anchored && inner_ready(prog.inner, d, start);
let use_lead: bool = !anchored && !use_inner && !matches!(prog.lead, LeadSkip::None);
let use_skip: bool = !anchored && !use_inner && !use_lead && !matches!(prog.skip, SkipKind::None);
let min_b: u64 = inner_min_before(prog.inner);
let lead_lit = prog.lead_lit.as_bytes();
let mut has_hit: bool = false;
let mut next_hit: u64 = 0;
let mut accel_until: u64 = 0;
let mut accel_nl_end: u64 = 0;
let mut accel_nl_valid: bool = false;
let mut matched: bool = false;
let start_line: bool = matches!(ops[prog.start as u64 as usize], PikeOp::Assert { kind: AssertKind::StartLine(false), .. });
let nl_cls: u64 = alpha.ascii[10] as u64;
let (mut prev_cls, mut prev_dl) = pike_prev_pair(alpha, d, start);
let mut at: u64 = start;
loop {
if !anchored && !matched && w.raw_cur_pc.is_empty() && at < d.len() as u64 {
let mut jump: u64 = at;
if let Some(td) = &prog.teddy {
jump = td.find_candidate_at(d, at);
if jump >= d.len() as u64 {
break;
}
} else if use_inner && (!has_hit || at.wrapping_add(min_b) > next_hit) {
let (floor, hit) = inner_next_window(prog, alpha, d, at);
if hit >= d.len() as u64 {
break;
}
has_hit = true;
next_hit = hit;
jump = floor;
} else if use_lead {
jump = lead_next(prog.lead, lead_lit, d, at);
if jump >= d.len() as u64 {
break;
}
} else if use_skip && !skip_hits_byte(prog.skip, d[at as usize]) {
jump = skip_next(prog.skip, d, at.wrapping_add(1));
if jump >= d.len() as u64 {
break;
}
}
if jump > at {
at = jump;
let (pc, pd) = pike_prev_pair(alpha, d, at);
prev_cls = pc;
prev_dl = pd;
}
if start_line && at > 0 && at < d.len() as u64 && d[at.wrapping_sub(1) as usize] != 10 {
let nl: u64 = rt::bytes::find_byte(d, at, d.len() as u64, 10);
if nl >= d.len() as u64 {
break;
}
at = nl.wrapping_add(1);
prev_cls = nl_cls;
prev_dl = nl_cls;
continue;
}
} else if prog.accel_kind != 0 && w.raw_cur_pc.len() == 1 && w.raw_cur_pc[0] == prog.accel_pc && !matched && matches!(end_at, None) && !want_longest && at >= accel_until && at < d.len() as u64 {
let ak: u8 = prog.accel_kind;
if ak == 1 && nslots <= 2 {
let nl: u64 = rt::bytes::find_byte(d, at, d.len() as u64, 10);
if nl == at || rt::bytes::is_ascii(&d[at as usize..nl as usize]) {
if nslots == 2 {
w.best_slots[0] = w.raw_cur_cap[0];
w.best_slots[1] = nl;
}
return true;
}
accel_until = if nl < d.len() as u64 {
nl.wrapping_add(1)
} else {
d.len() as u64
};
} else if (ak == 2 || ak == 3) && nslots <= 2 {
let llen: u64 = prog.accel_len as u64;
let stop: u64 = pike_find_lit(d, at, d.len() as u64, prog.accel_lit, llen);
let no_nl: bool = stop < d.len() as u64 && (ak == 3 || rt::bytes::find_byte(d, at, stop, 10) == stop);
if !no_nl {
if anchored {
break;
}
accel_until = if stop < d.len() as u64 {
stop.wrapping_add(1)
} else {
d.len() as u64
};
} else if stop == at || rt::bytes::is_ascii(&d[at as usize..stop as usize]) {
if nslots == 2 {
w.best_slots[0] = w.raw_cur_cap[0];
w.best_slots[1] = stop.wrapping_add(llen);
}
return true;
} else {
accel_until = stop.wrapping_add(1);
}
} else if ((ak == 4 || ak == 6) && (anchored || prog.accel_sole_line || (start_line && at > 0 && d[at.wrapping_sub(1) as usize] != 10))) || ((ak == 5 || ak == 7) && anchored) {
let lim: u64 = if ak == 4 || ak == 6 {
if !accel_nl_valid || at > accel_nl_end {
accel_nl_end = rt::bytes::find_byte(d, at, d.len() as u64, 10);
accel_nl_valid = true;
}
accel_nl_end
} else {
d.len() as u64
};
let llen: u64 = prog.accel_len as u64;
let stop: u64 = pike_find_lit(d, at, lim, prog.accel_lit, llen);
if stop >= lim {
if anchored || lim >= d.len() as u64 {
break;
}
pike_reset_exec(w, nslots);
at = lim.wrapping_add(1);
prev_cls = nl_cls;
prev_dl = nl_cls;
continue;
}
if stop == at {
accel_until = at.wrapping_add(1);
} else if rt::bytes::is_ascii(&d[at as usize..stop as usize]) {
accel_until = stop.wrapping_add(1);
at = stop;
prev_cls = alpha.ascii[d[stop.wrapping_sub(1) as usize] as u64 as usize] as u64;
prev_dl = prev_cls;
} else {
accel_until = if lim < d.len() as u64 {
lim.wrapping_add(1)
} else {
d.len() as u64
};
}
}
}
if !ensured {
pike_ensure_work(prog, w, nslots);
ensured = true;
}
let step: WideStep = if at < d.len() as u64 {
pike_step(alpha, d, at)
} else {
WideStep { width: 0, cls: prog.eof_cls }
};
w.gen_ = pike_bump_gen(&mut w.seen, &mut w.gen_);
let can_step: bool = at < limit && step.width > 0;
if can_step {
w.raw_nxt_pc.truncate(0);
w.raw_nxt_cap.truncate(0);
w.nxt_gen = pike_bump_gen(&mut w.nxt_seen, &mut w.nxt_gen);
}
let longest: bool = want_longest && matches!(end_at, None) && nslots == 2;
let nraw: u64 = w.raw_cur_pc.len() as u64;
for ti in 0..nraw {
let in_cap: u64 = if nslots >= 2 {
w.raw_cur_cap[ti as usize]
} else {
0
};
if longest && matched && in_cap > w.best_slots[0] {
break;
}
if { let start_pc = w.raw_cur_pc[ti as usize]; pike_add_thread(prog, w, ops, d, start_pc, at, prev_cls, prev_dl, step.cls, nslots, end_at, in_cap, false, can_step, kind) } {
if !longest {
matched = true;
break;
}
if !matched || in_cap < w.best_slots[0] || (in_cap == w.best_slots[0] && at > w.best_slots[1]) {
pike_accept_longest(w, in_cap, at, nslots);
}
matched = true;
}
}
if !matched && (!anchored || at == start) && (!start_line || at == 0 || d[at.wrapping_sub(1) as usize] == 10) && w.seen[prog.start as u64 as usize] != w.gen_ {
if pike_add_thread(prog, w, ops, d, prog.start, at, prev_cls, prev_dl, step.cls, nslots, end_at, at, true, can_step, kind) {
if longest {
pike_accept_longest(w, at, at, nslots);
}
matched = true;
}
}
if matched && nslots == 0 {
return true;
}
if at >= limit {
break;
}
if step.width == 0 {
if matched || anchored {
break;
}
pike_reset_exec(w, nslots);
at = at.wrapping_add(1);
let (pc2, pd2) = pike_prev_pair(alpha, d, at);
prev_cls = pc2;
prev_dl = pd2;
continue;
}
if !matched && !anchored && prog.byte_empty_wb && step.width > 1 && !start_line {
// No scalar `Sym` can match at a continuation byte, and every offset in
// `at + 1..at + step.width` sees identical `PIKE_CLS_NONE` context, so probe `at + 1`
// once. Threads left in `raw_nxt_pc` started at `<= at` and stay live to beat it.
// Second w.seen generation in this step; keep PIKE_MAX_STEP_GENS in sync.
let k = at.wrapping_add(1);
w.gen_ = pike_bump_gen(&mut w.seen, &mut w.gen_);
if pike_add_thread(prog, w, ops, d, prog.start, k, PIKE_CLS_NONE, PIKE_CLS_NONE, PIKE_CLS_NONE, nslots, None, k, true, false, kind) {
if longest {
pike_accept_longest(w, k, k, nslots);
}
matched = true;
if nslots == 0 {
return true;
}
}
}
if pike_finish_step(w, nslots, matched, anchored, ops.len() as u64) {
break;
}
prev_cls = step.cls;
prev_dl = step.cls;
at = at.wrapping_add(step.width);
}
if matched && nslots > 2 {
pike_materialize_best(w, nslots);
}
matched
}
