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
if !alpha.raw_ill {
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

/// Class of the valid UTF-8 scalar ending immediately at `pos`, or `PIKE_CLS_NONE`.
pub(crate) fn pike_prev_cls(alpha: &Alphabet, d: &[u8], pos: u64) -> u64 {
if pos == 0 {
return PIKE_CLS_NONE;
}
let mut p: u64 = pos - 1;
let mut back: u64 = 0;
while p > 0 && back < 3 && (d[p as usize] & 192) == 128 {
p = p - 1;
back = back + 1;
}
let ws: WideStep = pike_step(alpha, d, p);
if ws.width == pos - p {
ws.cls
} else {
PIKE_CLS_NONE
}
}

/// Class of the scalar `regex-automata`'s `decode_last` decides for the bytes ending at `pos`:
/// the same walk back over at most three continuation bytes, but that scalar need not end exactly
/// at `pos` (`abc\x80` still reads `c`), and `PIKE_CLS_NONE` when no scalar starts there.
pub(crate) fn pike_prev_dl(alpha: &Alphabet, d: &[u8], pos: u64) -> u64 {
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
if (w.scratch.len() as u64) < nslots {
{ let spare__ = nslots - w.scratch.len() as u64; buf_reserve(&mut w.scratch, spare__) };
}
while (w.scratch.len() as u64) < nslots {
w.scratch.push(PIKE_UNSET);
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

/// A seed is the only writer of group zero's start. Earlier starts have already
/// completed their closure at this byte; if one reached the entry instruction,
/// a fresh start cannot win at it. Re-entry *inside* a closure still uses Loop.exit.
#[inline]
pub(crate) fn pike_seed(w: &mut PikeWork, entry: u32, at: u64, nslots: u64) -> bool {
if w.seen[entry as u64 as usize] == w.gen_ {
return false;
}
if nslots > 0 {
w.scratch[0] = at;
for s in 1..nslots {
w.scratch[s as usize] = PIKE_UNSET;
}
}
true
}

/// Only a winning thread needs the end of group zero. An empty-match probe has
/// no slots at all.
#[inline]
pub(crate) fn pike_accept(w: &mut PikeWork, at: u64, nslots: u64) {
if nslots == 0 {
return;
}
w.best_slots[0] = w.scratch[0];
w.best_slots[1] = at;
for s in 2..nslots {
w.best_slots[s as usize] = w.scratch[s as usize];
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

/// Iterative DFS epsilon closure from `start_pc` at byte `at`. Uses an undo stack for `Save` so
/// non-saving `Fork`s copy zero capture slots. Returns `true` if a `Match` was recorded.
pub(crate) fn pike_add_thread(prog: &PikeProg, w: &mut PikeWork, ops: &[PikeOp], d: &[u8], start_pc: u32, at: u64, prev_cls: u64, prev_dl: u64, next_cls: u64, nslots: u64, full: bool) -> bool {
w.stack_pc.truncate(0);
w.undo_slot.truncate(0);
w.undo_val.truncate(0);
w.stack_pc.push(start_pc);
let longest: bool = prog.longest && !full && nslots == 2;
let mut found: bool = false;
let gen_: u32 = w.gen_;
while !w.stack_pc.is_empty() {
let pc: u32 = w.stack_pc.pop().expect("pop of an empty buffer");
if pc == PIKE_UNDO_TAG {
let sl: u64 = w.undo_slot.pop().expect("pop of an empty buffer") as u64;
let old: u64 = w.undo_val.pop().expect("pop of an empty buffer");
w.scratch[sl as usize] = old;
continue;
}
let pcu: u64 = pc as u64;
if w.seen[pcu as usize] == gen_ {
if let PikeOp::Loop { exit, .. } = ops[pcu as usize] {
w.stack_pc.push(exit);
}
continue;
}
w.seen[pcu as usize] = gen_;
match ops[pcu as usize] {
PikeOp::Match => {
if !full || at == d.len() as u64 {
if !longest {
pike_accept(w, at, nslots);
return true;
}
found = true;
}
},
PikeOp::Sym { mask, .. } => {
// Only a symbol that matches the scalar at `at` can advance; keep its
// capture copy off the dead branch. `seen` was stamped above, so revisits
// still collapse identically.
if next_cls < 64 && (mask.wrapping_shr(next_cls as u32) & 1) != 0 {
w.cur_pc.push(pc);
for s in 0..nslots {
w.cur_slots.push(w.scratch[s as usize]);
}
}
},
PikeOp::Fork { first, second } => {
w.stack_pc.push(second);
w.stack_pc.push(first);
},
PikeOp::Loop { first, second, .. } => {
w.stack_pc.push(second);
w.stack_pc.push(first);
},
PikeOp::Save { slot, to } => {
let sl: u64 = slot as u64;
if sl < nslots {
w.undo_slot.push(slot);
w.undo_val.push(w.scratch[sl as usize]);
w.stack_pc.push(PIKE_UNDO_TAG);
w.scratch[sl as usize] = at;
}
w.stack_pc.push(to);
},
PikeOp::Assert { kind, to } => {
if pike_assertion(kind, d, at) {
w.stack_pc.push(to);
}
},
PikeOp::Ahead { mask, inv, to } => {
let ok: bool = if next_cls <= prog.eof_cls {
(mask.wrapping_shr(next_cls as u32) & 1) != 0
} else {
inv
};
if ok {
w.stack_pc.push(to);
}
},
PikeOp::WordBound { mask, kind, unicode, to } => {
let pc: u64 = if unicode {
prev_dl
} else {
prev_cls
};
let pw: bool = pc < prog.eof_cls && (mask.wrapping_shr(pc as u32) & 1) != 0;
let nw: bool = next_cls < prog.eof_cls && (mask.wrapping_shr(next_cls as u32) & 1) != 0;
let ok: bool = match kind {
WordBoundKind::Boundary => pw != nw,
WordBoundKind::NotBoundary => if unicode {
let prev_ok: bool = at == 0 || prev_dl < prog.eof_cls;
let next_ok: bool = at == d.len() as u64 || next_cls < prog.eof_cls;
prev_ok && next_ok && pw == nw
} else {
pw == nw
},
WordBoundKind::Start => !pw && nw,
WordBoundKind::End => pw && !nw,
WordBoundKind::StartHalf => !pw,
WordBoundKind::EndHalf => !nw,
};
if ok {
w.stack_pc.push(to);
}
},
PikeOp::PrevNotWord { mask, inv, to } => {
// `PIKE_CLS_NONE` is an ill-formed byte: non-word only where `inv` says so, since
// byte-mode (`--no-unicode`) boundaries read raw bytes and Unicode ones refuse them.
let ok: bool = at == 0 || (inv && prev_cls == PIKE_CLS_NONE) || (prev_cls < prog.eof_cls && (mask.wrapping_shr(prev_cls as u32) & 1) == 0);
if ok {
w.stack_pc.push(to);
}
},
PikeOp::NextNotWord { mask, inv, to } => {
let ok: bool = (inv && next_cls == PIKE_CLS_NONE) || (next_cls <= prog.eof_cls && (mask.wrapping_shr(next_cls as u32) & 1) == 0);
if ok {
w.stack_pc.push(to);
}
},
_ => {},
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

/// Evaluate `(valid, is_word)` for the scalar/byte ending at `at` in `d`.
/// When `decode_last` is true (Unicode `\b`/`\B`), stray continuation bytes inherit the preceding
/// scalar within `decode_last`'s 3-byte lookback (`p + w <= at`); when false (`-w`/`PrevNotWord`),
/// the scalar must end strictly at `at`.
pub(crate) fn pike_raw_prev_word(d: &[u8], at: u64, unicode: bool, decode_last: bool) -> (bool, bool) {
if at == 0 {
return (true, false);
}
let lb: u8 = d[(at - 1) as usize];
if !unicode || lb < 128 {
return (true, pike_is_ascii_word(lb));
}
let mut p: u64 = at - 1;
let mut back: u64 = 0;
while p > 0 && back < 3 && (d[p as usize] & 192) == 128 {
p = p - 1;
back = back + 1;
}
let (sc, w): (u32, u64) = pike_raw_decode_utf8(d, p);
if w > 0 && (if decode_last {
p + w <= at
} else {
p + w == at
}) {
(true, is_word_scalar(sc))
} else {
(false, false)
}
}

/// Evaluate `(valid, is_word)` for the scalar/byte starting at `at` in `d`.
pub(crate) fn pike_raw_next_word(d: &[u8], at: u64, unicode: bool) -> (bool, bool) {
if at >= d.len() as u64 {
return (true, false);
}
let rb: u8 = d[at as usize];
if !unicode || rb < 128 {
return (true, pike_is_ascii_word(rb));
}
let (sc, w): (u32, u64) = pike_raw_decode_utf8(d, at);
if w > 0 {
(true, is_word_scalar(sc))
} else {
(false, false)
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

pub(crate) fn pike_add_thread_raw(prog: &PikeProg, w: &mut PikeWork, ops: &[PikeOp], d: &[u8], start_pc: u32, at: u64, nslots: u64, full: bool) -> bool {
w.stack_pc.truncate(0);
w.undo_slot.truncate(0);
w.undo_val.truncate(0);
w.stack_pc.push(start_pc);
let longest: bool = prog.longest && !full && nslots == 2;
let mut found: bool = false;
let gen_: u32 = w.gen_;
while !w.stack_pc.is_empty() {
let pc: u32 = w.stack_pc.pop().expect("pop of an empty buffer");
if pc == PIKE_UNDO_TAG {
let sl: u64 = w.undo_slot.pop().expect("pop of an empty buffer") as u64;
let old: u64 = w.undo_val.pop().expect("pop of an empty buffer");
w.scratch[sl as usize] = old;
continue;
}
let pcu: u64 = pc as u64;
if w.seen[pcu as usize] == gen_ {
if let PikeOp::Loop { exit, .. } = ops[pcu as usize] {
w.stack_pc.push(exit);
}
continue;
}
w.seen[pcu as usize] = gen_;
match ops[pcu as usize] {
PikeOp::Match => {
if !full || at == d.len() as u64 {
if !longest {
pike_accept(w, at, nslots);
return true;
}
found = true;
}
},
PikeOp::ByteSym { set_id, .. } => {
// Filter raw-byte branches against `d[at]` before copying capture slots.
if at < d.len() as u64 && byte_mask256_holds(prog.byte_sets[set_id as u64 as usize], d[at as usize]) {
w.cur_pc.push(pc);
for s in 0..nslots {
w.cur_slots.push(w.scratch[s as usize]);
}
}
},
PikeOp::IllByteSym { set_id, .. } => {
if at < d.len() as u64 && byte_mask256_holds(prog.byte_sets[set_id as u64 as usize], d[at as usize]) && match_utf8(d, at) == 0 && align_utf8_ceil(d, at) == at {
w.cur_pc.push(pc);
for s in 0..nslots {
w.cur_slots.push(w.scratch[s as usize]);
}
}
},
PikeOp::Fork { first, second } => {
w.stack_pc.push(second);
w.stack_pc.push(first);
},
PikeOp::Loop { first, second, .. } => {
w.stack_pc.push(second);
w.stack_pc.push(first);
},
PikeOp::Save { slot, to } => {
let sl: u64 = slot as u64;
if sl < nslots {
w.undo_slot.push(slot);
w.undo_val.push(w.scratch[sl as usize]);
w.stack_pc.push(PIKE_UNDO_TAG);
w.scratch[sl as usize] = at;
}
w.stack_pc.push(to);
},
PikeOp::Assert { kind, to } => {
if pike_assertion(kind, d, at) {
w.stack_pc.push(to);
}
},
PikeOp::RawNot { set_id, reject_ill, to } => {
let bad_utf8: bool = reject_ill && at < d.len() as u64 && d[at as usize] >= 128 && match_utf8(d, at) == 0;
if !bad_utf8 && !pike_raw_set_matches_at(&prog.raw_not_sets[set_id as u64 as usize], d, at, prog.raw_ill) {
w.stack_pc.push(to);
}
},
PikeOp::RawWordBound { unicode, kind, to } => {
let (pv, pw): (bool, bool) = pike_raw_prev_word(d, at, unicode, unicode);
let (nv, nw): (bool, bool) = pike_raw_next_word(d, at, unicode);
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
w.stack_pc.push(to);
}
},
PikeOp::RawPrevNotWord { unicode, to } => {
let (pv, pw): (bool, bool) = pike_raw_prev_word(d, at, unicode, false);
if pv && !pw {
w.stack_pc.push(to);
}
},
PikeOp::RawNextNotWord { unicode, to } => {
let (nv, nw): (bool, bool) = pike_raw_next_word(d, at, unicode);
if nv && !nw {
w.stack_pc.push(to);
}
},
_ => {},
}
}
found
}

pub(crate) fn pike_exec_raw(prog: &PikeProg, w: &mut PikeWork, d: &[u8], from: u64, nslots: u64, full: bool, start_only: bool, raw_from: bool) -> bool {
if from > d.len() as u64 || prog.ops.is_empty() {
return false;
}
if (prog.anchored || full) && from > 0 {
return false;
}
if (d.len() as u64).wrapping_sub(from) < prog.min_bytes {
return false;
}
pike_ensure_work(prog, w, nslots);
w.raw_cur_pc.truncate(0);
w.raw_cur_slots.truncate(0);
for s in 0..nslots {
w.best_slots[s as usize] = PIKE_UNSET;
}
let ops = &prog.ops[..prog.ops.len()];
let bsets = &prog.byte_sets[..prog.byte_sets.len()];
let anchored: bool = prog.anchored || full || start_only;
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
let hit: u64 = inner_find_hit(prog.inner, d, at);
if hit >= d.len() as u64 {
break;
}
has_hit = true;
next_hit = hit;
jump = inner_start_floor(prog.inner, d, at, hit);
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
w.gen_ = pike_bump_gen(&mut w.seen, &mut w.gen_);
w.cur_pc.truncate(0);
w.cur_slots.truncate(0);
let longest: bool = prog.longest && !full && nslots == 2;
let nraw: u64 = w.raw_cur_pc.len() as u64;
for ti in 0..nraw {
let base: u64 = ti.wrapping_mul(nslots);
let lo: u64 = if longest {
w.raw_cur_slots[base as usize]
} else {
0
};
if longest && matched && lo > w.best_slots[0] {
break;
}
for s in 0..nslots {
w.scratch[s as usize] = w.raw_cur_slots[base.wrapping_add(s) as usize];
}
if { let start_pc = w.raw_cur_pc[ti as usize]; pike_add_thread_raw(prog, w, ops, d, start_pc, at, nslots, full) } {
if !longest {
matched = true;
break;
}
if !matched || lo < w.best_slots[0] || (lo == w.best_slots[0] && at > w.best_slots[1]) {
pike_accept_longest(w, lo, at, nslots);
}
matched = true;
}
}
// UTF-8 lowering is an implementation detail. A scalar search must not seed
// an empty match between continuation bytes, even on the byte machine.
if !matched && (!anchored || at == from) && ((raw_from && !prog.raw_ill) || prog.byte_mode || align_utf8_ceil(d, at) == at) && pike_seed(w, prog.start, at, nslots) {
if pike_add_thread_raw(prog, w, ops, d, prog.start, at, nslots, full) {
if longest {
pike_accept_longest(w, at, at, nslots);
}
matched = true;
}
}
if matched && nslots == 0 {
return true;
}
if at >= d.len() as u64 {
break;
}
if w.cur_pc.is_empty() && (matched || anchored) {
break;
}
w.raw_nxt_pc.truncate(0);
w.raw_nxt_slots.truncate(0);
w.nxt_gen = pike_bump_gen(&mut w.nxt_seen, &mut w.nxt_gen);
let ngen: u32 = w.nxt_gen;
let cur_b: u8 = d[at as usize];
let ncur: u64 = w.cur_pc.len() as u64;
for ti in 0..ncur {
match ops[w.cur_pc[ti as usize] as u64 as usize] {
PikeOp::ByteSym { set_id, to } => {
if byte_mask256_holds(bsets[set_id as u64 as usize], cur_b) && w.nxt_seen[to as u64 as usize] != ngen {
w.nxt_seen[to as u64 as usize] = ngen;
w.raw_nxt_pc.push(to);
let base: u64 = ti.wrapping_mul(nslots);
for s in 0..nslots {
w.raw_nxt_slots.push(w.cur_slots[base.wrapping_add(s) as usize]);
}
}
},
PikeOp::IllByteSym { to, .. } => {
if w.nxt_seen[to as u64 as usize] != ngen {
w.nxt_seen[to as u64 as usize] = ngen;
w.raw_nxt_pc.push(to);
let base: u64 = ti.wrapping_mul(nslots);
for s in 0..nslots {
w.raw_nxt_slots.push(w.cur_slots[base.wrapping_add(s) as usize]);
}
}
},
_ => {},
}
}
std::mem::swap(&mut w.raw_cur_pc, &mut w.raw_nxt_pc);
std::mem::swap(&mut w.raw_cur_slots, &mut w.raw_nxt_slots);
if w.raw_cur_pc.is_empty() && (matched || anchored) {
break;
}
at = at.wrapping_add(1);
}
matched
}

#[inline]
pub(crate) fn pike_ascii_guard(op: PikeOp, eof: u64, d: &[u8], at: u64, prev_cls: u64, next_cls: u64) -> Option<u32> {
match op {
PikeOp::Assert { kind, to } => if pike_assertion(kind, d, at) {
Some(to)
} else {
None
},
PikeOp::Ahead { mask, to, .. } => if (mask.wrapping_shr(next_cls as u32) & 1) != 0 {
Some(to)
} else {
None
},
PikeOp::PrevNotWord { mask, to, .. } => if at == 0 || (mask.wrapping_shr(prev_cls as u32) & 1) == 0 {
Some(to)
} else {
None
},
PikeOp::NextNotWord { mask, to, .. } => if (mask.wrapping_shr(next_cls as u32) & 1) == 0 {
Some(to)
} else {
None
},
PikeOp::WordBound { mask, kind, to, .. } => {
let pw: bool = prev_cls < eof && (mask.wrapping_shr(prev_cls as u32) & 1) != 0;
let nw: bool = next_cls < eof && (mask.wrapping_shr(next_cls as u32) & 1) != 0;
let ok: bool = match kind {
WordBoundKind::Boundary => pw != nw,
WordBoundKind::NotBoundary => pw == nw,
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
_ => None,
}
}

/// Bitmask probe for one-pass anchored capture: bit 0 = consumes `next_cls`, bit 1 = reaches `Match`, 3 = unknown.
pub(crate) fn pike_onepass_probe(ops: &[PikeOp], eof: u64, d: &[u8], pc: u32, at: u64, prev_cls: u64, next_cls: u64, depth: u64) -> u8 {
let mut cur: u32 = pc;
let mut dd: u64 = depth;
while dd < 12 {
let op: PikeOp = ops[cur as u64 as usize];
match op {
PikeOp::Match => return 2,
PikeOp::Sym { mask, .. } => return if at < d.len() as u64 && next_cls < eof && (mask.wrapping_shr(next_cls as u32) & 1) != 0 {
1
} else {
0
},
PikeOp::Save { to, .. } => {
cur = to;
dd = dd.wrapping_add(1);
},
PikeOp::Fork { first, second } | PikeOp::Loop { first, second, .. } => {
let r1: u8 = pike_onepass_probe(ops, eof, d, first, at, prev_cls, next_cls, dd.wrapping_add(1));
if r1 == 3 {
return 3;
}
return r1 | pike_onepass_probe(ops, eof, d, second, at, prev_cls, next_cls, dd.wrapping_add(1));
},
PikeOp::Assert { .. } | PikeOp::Ahead { .. } | PikeOp::WordBound { .. } | PikeOp::PrevNotWord { .. } | PikeOp::NextNotWord { .. } => {
match pike_ascii_guard(op, eof, d, at, prev_cls, next_cls) {
Some(nxt) => {
cur = nxt;
dd = dd.wrapping_add(1);
},
None => return 0,
}
},
_ => return 3,
}
}
3
}

/// Speculative single-thread anchored leftmost-first capture execution for ASCII matches into a
/// caller-owned 16-slot stack array (zero heap allocation). Returns `false` on ambiguity/non-ASCII/dead-end.
pub(crate) fn pike_try_onepass_slots(prog: &PikeProg, alpha: &Alphabet, d: &[u8], lo: u64, nslots: u64, slots: &mut [u64; 16]) -> bool {
if prog.raw_bytes || prog.longest || matches!(prog.run, Some(_)) || prog.ops.is_empty() || lo > d.len() as u64 {
return false;
}
if (prog.anchored && lo > 0) || (d.len() as u64).wrapping_sub(lo) < prog.min_bytes {
return false;
}
let eof: u64 = prog.eof_cls;
let mut prev_cls: u64 = if lo == 0 {
PIKE_CLS_NONE
} else if d[lo.wrapping_sub(1) as usize] < 128 {
alpha.ascii[d[lo.wrapping_sub(1) as usize] as u64 as usize] as u64
} else {
return false;
};
if nslots > 0 {
slots[0] = lo;
}
let ops = &prog.ops[..prog.ops.len()];
let mut pc: u32 = prog.start;
let mut at: u64 = lo;
let mut eps: u64 = 0;
let mut next_cls: u64 = if at >= d.len() as u64 {
eof
} else if d[at as usize] < 128 {
alpha.ascii[d[at as usize] as u64 as usize] as u64
} else {
return false;
};
loop {
let op: PikeOp = ops[pc as u64 as usize];
match op {
PikeOp::Sym { mask, to } => {
if next_cls >= eof || (mask.wrapping_shr(next_cls as u32) & 1) == 0 {
return false;
}
prev_cls = next_cls;
at = at.wrapping_add(1);
pc = to;
eps = 0;
if at >= d.len() as u64 {
next_cls = eof;
} else {
let nb: u8 = d[at as usize];
if nb >= 128 {
return false;
}
next_cls = alpha.ascii[(nb as u64 & 127) as usize] as u64;
}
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
// Fast tight loop for greedy single-class self-loops (`[0-9]+`, `\w+`, etc.) whose exit
// is either direct `Match` (after optional `Save`s) or a disjoint `Sym` class.
if matches!(op, PikeOp::Loop { .. }) && let PikeOp::Sym { mask: lm, to: lto } = ops[first as u64 as usize] && lto == pc {
let mut ex: u32 = second;
let mut ex_ok: bool = false;
let mut ex_steps: u64 = 0;
while ex_steps < 6 {
match ops[ex as u64 as usize] {
PikeOp::Save { to: nt, .. } => {
ex = nt;
ex_steps = ex_steps.wrapping_add(1);
},
PikeOp::Match => {
ex_ok = true;
break;
},
PikeOp::Sym { mask: em, .. } => {
ex_ok = (em & lm) == 0;
break;
},
_ => break,
}
}
if ex_ok {
while next_cls < eof && (lm.wrapping_shr(next_cls as u32) & 1) != 0 {
prev_cls = next_cls;
at = at.wrapping_add(1);
if at >= d.len() as u64 {
next_cls = eof;
} else {
let nb: u8 = d[at as usize];
if nb >= 128 {
return false;
}
next_cls = alpha.ascii[(nb as u64 & 127) as usize] as u64;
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
let c1: u8 = pike_onepass_probe(ops, eof, d, first, at, prev_cls, next_cls, 0);
if c1 == 3 {
return false;
}
let c2: u8 = pike_onepass_probe(ops, eof, d, second, at, prev_cls, next_cls, 0);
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
},
_ => match pike_ascii_guard(op, eof, d, at, prev_cls, next_cls) {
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
if prog.raw_bytes || matches!(prog.run, Some(_)) || prog.eof_cls == 0 || prog.eof_cls >= 64 {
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
/// When `full` is true, matches only the entire slice `0..d.len`.
/// When `start_only` is true, seeds `prog.start` only at `at == from` (DFA-prefiltered capture).
/// `raw_from` keeps `from` even on a continuation byte (a `[u8]` haystack is addressed in bytes).
pub(crate) fn pike_exec(prog: &PikeProg, alpha: &Alphabet, w: &mut PikeWork, d: &[u8], from: u64, nslots: u64, full: bool, start_only: bool, raw_from: bool) -> bool {
if let Some(run) = &prog.run {
let q: RunQuery = if full {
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
if from > d.len() as u64 || prog.ops.is_empty() {
return false;
}
if (prog.anchored || full) && from > 0 {
return false;
}
let start: u64 = if (raw_from && !alpha.raw_ill) || prog.byte_mode {
from
} else {
align_utf8_ceil(d, from)
};
if start_only && start != from {
return false;
}
if (d.len() as u64).wrapping_sub(start) < prog.min_bytes {
return false;
}
pike_ensure_work(prog, w, nslots);
w.raw_cur_pc.truncate(0);
w.raw_cur_slots.truncate(0);
for s in 0..nslots {
w.best_slots[s as usize] = PIKE_UNSET;
}
let ops = &prog.ops[..prog.ops.len()];
let anchored: bool = prog.anchored || full || start_only;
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
let mut prev_cls: u64 = pike_prev_cls(alpha, d, start);
let mut prev_dl: u64 = pike_prev_dl(alpha, d, start);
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
let hit: u64 = inner_find_hit(prog.inner, d, at);
if hit >= d.len() as u64 {
break;
}
has_hit = true;
next_hit = hit;
jump = inner_start_floor(prog.inner, d, at, hit);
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
prev_cls = pike_prev_cls(alpha, d, at);
prev_dl = pike_prev_dl(alpha, d, at);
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
} else if prog.accel_kind != 0 && w.raw_cur_pc.len() == 1 && w.raw_cur_pc[0] == prog.accel_pc && !matched && !full && !prog.longest && at >= accel_until && at < d.len() as u64 {
let ak: u8 = prog.accel_kind;
if ak == 1 && nslots <= 2 {
let nl: u64 = rt::bytes::find_byte(d, at, d.len() as u64, 10);
if nl == at || rt::bytes::is_ascii(&d[at as usize..nl as usize]) {
if nslots >= 2 {
w.best_slots[0] = w.raw_cur_slots[0];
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
if stop < d.len() as u64 && (stop == at || rt::bytes::is_ascii(&d[at as usize..stop as usize])) && (ak == 3 || rt::bytes::find_byte(d, at, stop, 10) == stop) {
if nslots >= 2 {
w.best_slots[0] = w.raw_cur_slots[0];
w.best_slots[1] = stop.wrapping_add(llen);
}
return true;
}
accel_until = if stop < d.len() as u64 {
stop.wrapping_add(1)
} else {
d.len() as u64
};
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
w.raw_cur_pc.truncate(0);
w.raw_cur_slots.truncate(0);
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
let step: WideStep = if at < d.len() as u64 {
pike_step(alpha, d, at)
} else {
WideStep { width: 0, cls: prog.eof_cls }
};
w.gen_ = pike_bump_gen(&mut w.seen, &mut w.gen_);
w.cur_pc.truncate(0);
w.cur_slots.truncate(0);
let longest: bool = prog.longest && !full && nslots == 2;
let nraw: u64 = w.raw_cur_pc.len() as u64;
for ti in 0..nraw {
let base: u64 = ti.wrapping_mul(nslots);
let lo: u64 = if longest {
w.raw_cur_slots[base as usize]
} else {
0
};
if longest && matched && lo > w.best_slots[0] {
break;
}
for s in 0..nslots {
w.scratch[s as usize] = w.raw_cur_slots[base.wrapping_add(s) as usize];
}
if { let start_pc = w.raw_cur_pc[ti as usize]; pike_add_thread(prog, w, ops, d, start_pc, at, prev_cls, prev_dl, step.cls, nslots, full) } {
if !longest {
matched = true;
break;
}
if !matched || lo < w.best_slots[0] || (lo == w.best_slots[0] && at > w.best_slots[1]) {
pike_accept_longest(w, lo, at, nslots);
}
matched = true;
}
}
if !matched && (!anchored || at == start) && (!start_line || at == 0 || d[at.wrapping_sub(1) as usize] == 10) && pike_seed(w, prog.start, at, nslots) {
if pike_add_thread(prog, w, ops, d, prog.start, at, prev_cls, prev_dl, step.cls, nslots, full) {
if longest {
pike_accept_longest(w, at, at, nslots);
}
matched = true;
}
}
if matched && nslots == 0 {
return true;
}
if at >= d.len() as u64 {
break;
}
if w.cur_pc.is_empty() && (matched || anchored) {
break;
}
w.raw_nxt_pc.truncate(0);
w.raw_nxt_slots.truncate(0);
if step.width == 0 {
if matched || anchored {
break;
}
w.raw_cur_pc.truncate(0);
w.raw_cur_slots.truncate(0);
prev_cls = PIKE_CLS_NONE;
at = at.wrapping_add(1);
prev_dl = pike_prev_dl(alpha, d, at);
continue;
}
w.nxt_gen = pike_bump_gen(&mut w.nxt_seen, &mut w.nxt_gen);
let ngen: u32 = w.nxt_gen;
let cls_bit: u64 = 1u64.wrapping_shl(step.cls as u32);
let ncur: u64 = w.cur_pc.len() as u64;
for ti in 0..ncur {
if let PikeOp::Sym { mask, to } = ops[w.cur_pc[ti as usize] as u64 as usize] {
if (mask & cls_bit) != 0 && w.nxt_seen[to as u64 as usize] != ngen {
w.nxt_seen[to as u64 as usize] = ngen;
w.raw_nxt_pc.push(to);
let base: u64 = ti.wrapping_mul(nslots);
for s in 0..nslots {
w.raw_nxt_slots.push(w.cur_slots[base.wrapping_add(s) as usize]);
}
}
}
}
std::mem::swap(&mut w.raw_cur_pc, &mut w.raw_nxt_pc);
std::mem::swap(&mut w.raw_cur_slots, &mut w.raw_nxt_slots);
if w.raw_cur_pc.is_empty() && (matched || anchored) {
break;
}
prev_cls = step.cls;
prev_dl = step.cls;
at = at.wrapping_add(step.width);
}
matched
}
