//! `pkg/regex/find/forward.blood`.
use crate::*;

/// Result of a bounded flat-DFA scan or forward extension: a matched byte offset, a definite
/// miss, or a table/budget overflow instructing the caller to fall back to the general engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FwdStep {
NoMatch,
Overflow,
Match(u64),
}

#[inline(always)]
pub(crate) fn fwd_step_of(best: Option<u64>) -> FwdStep {
match best {
Some(pos) => FwdStep::Match(pos),
None => FwdStep::NoMatch,
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct WideStep {
pub(crate) width: u64,
pub(crate) cls: u64,
}

/// Whether DFA state `st` (with accept mask `acc`) ends a match at byte `at`.
/// `is_un` selects `m.un.inv` vs `m.inv` only on the cold ill-formed UTF-8 branch.
#[inline]
pub(crate) fn match_accept(m: &Matcher, acc: u64, st: u64, is_un: bool, d: &[u8], at: u64) -> bool {
if at >= d.len() as u64 {
return (acc & (1u64 << (m.stride & 63))) != 0;
}
let b: u8 = d[at as usize];
if b < 128 {
return (acc & (1u64 << (m.alphabet.ascii[b as u64 as usize] as u64 & 63))) != 0;
}
let ws: WideStep = match_wide_step(m, d, at);
if ws.width != 0 {
(acc & (1u64 << (ws.cls & 63))) != 0
} else if is_un {
inv_allows(&m.un.inv, st)
} else {
inv_allows(&m.inv, st)
}
}

/// Whether the scalar before byte `pos` in raw bytes `d` puts `m` into its word-preceded lane.
/// A Unicode `\b`/`\B` reads the scalar `regex-automata`'s `decode_last` decides: walk back over
/// up to three continuation bytes and decode from the lead byte there, so `abc\x80` still has
/// `c` before it. An ASCII `\b` calls the stray byte non-word instead. `m.ill_prev_word` (`-w`
/// and a Unicode `\b{start-half}`) refuses a start beside ill-formed UTF-8, so it answers
/// word-preceded for every broken edge.
#[cold]
pub(crate) fn match_prev_word_wide(m: &Matcher, d: &[u8], pos: u64) -> bool {
let mut p: u64 = pos.wrapping_sub(1);
let mut back: u64 = 0;
while p > 0 && back < 3 && (d[p as usize] & 192) == 128 {
p = p.wrapping_sub(1);
back = back.wrapping_add(1);
}
let b: u8 = d[p as usize];
if b < 128 {
if p.wrapping_add(1) != pos {
if m.ill_prev_word {
return true;
}
if !m.word_uni {
return false;
}
}
((m.word_mask >> (m.alphabet.ascii[b as u64 as usize] as u64 & 63)) & 1) != 0
} else {
let ws: WideStep = match_wide_step(m, d, p);
if ws.width == 0 || p.wrapping_add(ws.width) > pos {
return m.ill_prev_word;
}
if p.wrapping_add(ws.width) != pos {
if m.ill_prev_word {
return true;
}
if !m.word_uni {
return false;
}
}
((m.word_mask >> (ws.cls & 63)) & 1) != 0
}
}

#[inline(always)]
pub(crate) fn match_prev_word_bytes(m: &Matcher, d: &[u8], pos: u64) -> bool {
if pos == 0 || m.word_mask == 0 || pos > d.len() as u64 {
return false;
}
let b: u8 = d[pos.wrapping_sub(1) as usize];
if b < 128 {
return ((m.word_mask >> (m.alphabet.ascii[b as u64 as usize] as u64 & 63)) & 1) != 0;
}
match_prev_word_wide(m, d, pos)
}

#[cold]
pub(crate) fn align_utf8_ceil_slow(d: &[u8], from: u64) -> u64 {
assert!(from > 0 && from < d.len() as u64);
let mut p: u64 = from - 1;
let mut back: u64 = 0;
while p > 0 && back < 2 && (d[p as usize] & 192) == 128 {
p = p - 1;
back = back + 1;
}
let w: u64 = match_utf8(d, p);
if w > from - p {
p + w
} else {
from
}
}

/// Advance `from` past an enclosing valid UTF-8 scalar when `from` lands on one of its
/// continuation bytes. Leaves scalar boundaries and stray ill-formed bytes untouched.
#[inline(always)]
pub(crate) fn align_utf8_ceil(d: &[u8], from: u64) -> u64 {
assert!(from <= d.len() as u64);
if from == 0 || from >= d.len() as u64 || (d[from as usize] & 192) != 128 {
return from;
}
align_utf8_ceil_slow(d, from)
}

/// Byte width of the UTF-8 scalar at `d[at..]`, or 0 when ill-formed.
#[inline(always)]
pub(crate) fn match_utf8(d: &[u8], at: u64) -> u64 {
let b: u8 = d[at as usize];
if b < 128 {
return 1;
}
if b < 194 || b > 244 {
return 0;
}
let width: u64 = if b < 224 {
2
} else if b < 240 {
3
} else {
4
};
if width > (d.len() as u64).wrapping_sub(at) {
return 0;
}
let c: u8 = d[at.wrapping_add(1) as usize];
let lo: u8 = if b == 224 {
160
} else if b == 240 {
144
} else {
128
};
let hi: u8 = if b == 237 {
159
} else if b == 244 {
143
} else {
191
};
if c < lo || c > hi {
return 0;
}
if width >= 3 && (d[at.wrapping_add(2) as usize] & 192) != 128 {
return 0;
}
if width == 4 && (d[at.wrapping_add(3) as usize] & 192) != 128 {
return 0;
}
width
}

/// Decode and classify the non-ASCII UTF-8 scalar at `d[at..]`; `width == 0` when ill-formed.
pub(crate) fn match_wide_step(m: &Matcher, d: &[u8], at: u64) -> WideStep {
let b0: u8 = d[at as usize];
if b0 >= 194 && b0 <= 223 && at.wrapping_add(1) < d.len() as u64 {
let b1: u8 = d[at.wrapping_add(1) as usize];
if (b1 & 192) == 128 {
if m.alphabet.pages.is_empty() {
return WideStep { width: 2, cls: m.alphabet.cells[0] as u64 };
}
let sc: u64 = (((b0 & 31) as u64) << 6u64) | (b1 & 63) as u64;
return WideStep { width: 2, cls: m.alphabet.cells[(((m.alphabet.pages[(sc >> 8u64) as usize] as u64) << 8u64) | (sc & 255)) as usize] as u64 };
}
}
let width: u64 = match_utf8(d, at);
if width < 2 {
if !m.alphabet.raw_ill {
return WideStep { width: 0, cls: 0 };
}
if m.alphabet.pages.is_empty() {
return WideStep { width: 1, cls: m.alphabet.cells[0] as u64 };
}
let sc: u64 = 0xdc00u64.wrapping_add(d[at as usize] as u64);
return WideStep { width: 1, cls: m.alphabet.cells[(((m.alphabet.pages[(sc >> 8) as usize] as u64) << 8) | (sc & 255)) as usize] as u64 };
}
if m.alphabet.pages.is_empty() {
return WideStep { width, cls: m.alphabet.cells[0] as u64 };
}
let b: u8 = d[at as usize];
let c1: u64 = (d[at.wrapping_add(1) as usize] & 63) as u64;
let sc: u64 = if width == 2 {
(((b & 31) as u64) << 6) | c1
} else if width == 3 {
(((b & 15) as u64) << 12) | (c1 << 6) | (d[at.wrapping_add(2) as usize] & 63) as u64
} else {
(((b & 7) as u64) << 18) | (c1 << 12) | (((d[at.wrapping_add(2) as usize] & 63) as u64) << 6) | (d[at.wrapping_add(3) as usize] & 63) as u64
};
WideStep { width, cls: m.alphabet.cells[(((m.alphabet.pages[(sc >> 8) as usize] as u64) << 8) | (sc & 255)) as usize] as u64 }
}

/// Direct-mapped stack checkpoint cache recording `(pos, fwd_state)` pairs verified to have no
/// accepting transition at any offset `> pos`, bounding `find_all` on long speculative tails
/// (e.g. `ab([ab]*Z)?` without `Z`) with zero heap allocations. Each non-zero slot packs
/// `((pos >> ck_shift) + 1) << 24 | st` (`0` = empty; `st < 2^24`, `pos >> ck_shift < 2^40 - 1`),
/// so 1024 slots occupy 8 KiB on `find_all_dfa_cached_tail`'s cold stack frame.
pub(crate) const DEAD_CK_SLOTS: u64 = 1024;

pub(crate) const DEAD_CK_MASK: u64 = 1023;

pub(crate) const DEAD_CK_MIN_SHIFT: u32 = 4;

pub(crate) const DEAD_CK_MAX_SHIFT: u32 = 20;

pub(crate) const DEAD_CK_ST_BITS: u64 = 24;

pub(crate) const DEAD_CK_ST_LIMIT: u32 = 1u32 << 24u32;

pub(crate) const DEAD_CK_POS_LIMIT: u64 = (1u64 << 40u64) - 1;

pub(crate) const DEAD_CK_TRIGGER: u64 = 512;

#[cold]
pub(crate) fn dead_tail_record(m: &Matcher, d: &[u8], lo: u64, best: u64, ck_shift: u32, dead_ck: &mut [u64]) {
if dead_ck.len() as u64 != DEAD_CK_SLOTS {
return;
}
let trans = &m.fwd.trans[..m.fwd.trans.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
if trans.is_empty() || (trans.len() as u64 & tmask) != 0 {
return;
}
let stride_shift: u64 = ck_shift as u64 & 31;
let stride_mask: u64 = 1u64.wrapping_shl(stride_shift as u32).wrapping_sub(1);
let shift: u32 = m.fwd.shift as u32 & 31;
let init: u64 = if m.word_start != 1 && match_prev_word_bytes(m, d, lo) {
m.word_start
} else {
1
};
let mut st: u32 = (init as u32).wrapping_shl(shift) & STATE_MASK;
let mut p: u64 = lo;
while p < d.len() as u64 {
if p >= best && (p & stride_mask) == 0 {
let p_key: u64 = p.wrapping_shr(stride_shift as u32);
if st < DEAD_CK_ST_LIMIT && p_key < DEAD_CK_POS_LIMIT {
dead_ck[(p_key & DEAD_CK_MASK) as usize] = p_key.wrapping_add(1).wrapping_shl(DEAD_CK_ST_BITS as u32) | st as u64;
}
}
let b: u8 = d[p as usize];
if b < 128 {
let e: u32 = trans[((st as u64).wrapping_add(m.alphabet.ascii[b as u64 as usize] as u64) & tmask) as usize];
if e == 0 {
return;
}
st = e & STATE_MASK;
p = p.wrapping_add(1);
} else {
let ws: WideStep = match_wide_step(m, d, p);
if ws.width == 0 {
return;
}
let e: u32 = trans[((st as u64).wrapping_add(ws.cls) & tmask) as usize];
if e == 0 {
return;
}
st = e & STATE_MASK;
p = p.wrapping_add(ws.width);
}
}
}

/// Forward longest-match scan with stack dead-tail checkpoint pruning for `find_all`.
/// Sets `saw_dead = true` when a dead tail past `best` warrants recording into `dead_ck`.
pub(crate) fn str_fwd_longest_cached(m: &Matcher, d: &[u8], lo: u64, dead_ck: &[u64], ck_shift: u32, saw_dead: &mut bool) -> FwdStep {
let trans = &m.fwd.trans[..m.fwd.trans.len()];
let accepts = &m.fwd.accepts[..m.fwd.accepts.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
if trans.is_empty() || accepts.len() < 2 || (trans.len() as u64 & tmask) != 0 || (accepts.len() as u64 & amask) != 0 {
return FwdStep::Overflow;
}
let shift: u32 = m.fwd.shift as u32 & 31;
let init: u64 = if m.word_start != 1 && match_prev_word_bytes(m, d, lo) {
m.word_start
} else {
1
};
let mut best: Option<u64> = if accepts[(init & amask) as usize] != 0 && match_accept(m, accepts[(init & amask) as usize], init, false, d, lo) {
Some(lo)
} else {
None
};
if dead_ck.len() as u64 != DEAD_CK_SLOTS {
let dtrans = &m.fwd.direct[..m.fwd.direct.len()];
let dmask: u64 = (dtrans.len() as u64).wrapping_sub(1);
if dtrans.len() >= 512 && (dtrans.len() as u64) <= DIRECT_MAX_ENTRIES && (dtrans.len() as u64 & dmask) == 0 {
let mut dst: u64 = init << 8u64;
let mut dp: u64 = lo;
while dp < d.len() as u64 {
let e: u32 = dtrans[(dst.wrapping_add(d[dp as usize] as u64) & dmask) as usize] as u32;
if e < DPURE_MATCH_BIT {
dst = e as u64;
dp = dp.wrapping_add(1);
continue;
}
if e >= DDEAD_U32 {
if e == DDEAD_U32 {
break;
}
let wr: FwdWideRes = match_fwd_direct_wide(m, d, dp, dst >> 8u64);
if wr.e == 0 {
break;
}
dst = wr.st;
dp = wr.i;
if wr.e >= PURE_MATCH_BIT && ((wr.e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[((dst >> 8u64) & amask) as usize], dst >> 8u64, false, d, dp)) {
best = Some(dp);
}
continue;
}
dst = (e & DSTATE_MASK) as u64;
dp = dp.wrapping_add(1);
if (e & DPURE_MATCH_BIT) != 0 || match_accept(m, accepts[((dst >> 8u64) & amask) as usize], dst >> 8u64, false, d, dp) {
best = Some(dp);
}
}
if let Some(hi) = best {
if dp.wrapping_sub(hi) >= DEAD_CK_TRIGGER {
*saw_dead = true;
}
return FwdStep::Match(hi);
}
return FwdStep::NoMatch;
}
}
let mut st: u32 = (init as u32).wrapping_shl(shift) & STATE_MASK;
let mut p: u64 = lo;
if dead_ck.len() as u64 == DEAD_CK_SLOTS {
let stride_shift: u64 = ck_shift as u64 & 31;
let stride: u64 = 1u64.wrapping_shl(stride_shift as u32);
let stride_mask: u64 = stride.wrapping_sub(1);
while p < d.len() as u64 {
if (p & stride_mask) == 0 {
let p_key: u64 = p.wrapping_shr(stride_shift as u32);
if st < DEAD_CK_ST_LIMIT && p_key < DEAD_CK_POS_LIMIT {
let want: u64 = p_key.wrapping_add(1).wrapping_shl(DEAD_CK_ST_BITS as u32) | st as u64;
if dead_ck[(p_key & DEAD_CK_MASK) as usize] == want {
return fwd_step_of(best);
}
}
}
let b: u8 = d[p as usize];
if b < 128 {
let e: u32 = trans[((st as u64).wrapping_add(m.alphabet.ascii[b as u64 as usize] as u64) & tmask) as usize];
if e == 0 {
break;
}
p = p.wrapping_add(1);
if e < PURE_MATCH_BIT {
st = e;
continue;
}
st = e & STATE_MASK;
if (e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(st.wrapping_shr(shift) as u64 & amask) as usize], st.wrapping_shr(shift) as u64, false, d, p) {
best = Some(p);
}
} else {
let ws: WideStep = match_wide_step(m, d, p);
if ws.width == 0 {
break;
}
let e: u32 = trans[((st as u64).wrapping_add(ws.cls) & tmask) as usize];
if e == 0 {
break;
}
st = e & STATE_MASK;
p = p.wrapping_add(ws.width);
if e >= PURE_MATCH_BIT && ((e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(st.wrapping_shr(shift) as u64 & amask) as usize], st.wrapping_shr(shift) as u64, false, d, p)) {
best = Some(p);
}
}
}
let rec_thresh: u64 = if stride > DEAD_CK_TRIGGER {
stride
} else {
DEAD_CK_TRIGGER
};
if let Some(hi) = best {
if p.wrapping_sub(hi) >= rec_thresh {
*saw_dead = true;
}
return FwdStep::Match(hi);
}
return FwdStep::NoMatch;
}
while p < d.len() as u64 {
let b: u8 = d[p as usize];
if b < 128 {
let e: u32 = trans[((st as u64).wrapping_add(m.alphabet.ascii[b as u64 as usize] as u64) & tmask) as usize];
if e == 0 {
break;
}
p = p.wrapping_add(1);
if e < PURE_MATCH_BIT {
st = e;
continue;
}
st = e & STATE_MASK;
if (e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(st.wrapping_shr(shift) as u64 & amask) as usize], st.wrapping_shr(shift) as u64, false, d, p) {
best = Some(p);
}
} else {
let ws: WideStep = match_wide_step(m, d, p);
if ws.width == 0 {
break;
}
let e: u32 = trans[((st as u64).wrapping_add(ws.cls) & tmask) as usize];
if e == 0 {
break;
}
st = e & STATE_MASK;
p = p.wrapping_add(ws.width);
if e >= PURE_MATCH_BIT && ((e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(st.wrapping_shr(shift) as u64 & amask) as usize], st.wrapping_shr(shift) as u64, false, d, p)) {
best = Some(p);
}
}
}
if let Some(hi) = best {
if p.wrapping_sub(hi) >= DEAD_CK_TRIGGER {
*saw_dead = true;
}
return FwdStep::Match(hi);
}
FwdStep::NoMatch
}

/// Bounded forward verification of a single Teddy prefilter candidate `cand` (caller verified that
/// start state(s) cannot accept empty). Returns `.NoMatch` on miss, `.Match(best)` (`best > cand`)
/// on match, or `.Overflow` once speculative scanning reaches 256 bytes past the last acceptance.
pub(crate) fn teddy_pf_verify_fwd(m: &Matcher, d: &[u8], cand: u64) -> FwdStep {
let accepts = &m.fwd.accepts[..m.fwd.accepts.len()];
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
if accepts.len() < 2 || (accepts.len() as u64 & amask) != 0 {
return FwdStep::Overflow;
}
let init: u64 = if m.word_start != 1 && cand > 0 && match_prev_word_bytes(m, d, cand) {
m.word_start
} else {
1
};
let mut best: Option<u64> = None;
let mut spec_base: u64 = cand;
let dtrans = &m.fwd.direct[..m.fwd.direct.len()];
let dmask: u64 = (dtrans.len() as u64).wrapping_sub(1);
if dtrans.len() >= 512 && (dtrans.len() as u64) <= DIRECT_MAX_ENTRIES && (dtrans.len() as u64 & dmask) == 0 {
let mut st: u64 = init << 8u64;
let mut p: u64 = cand;
while p < d.len() as u64 {
let e: u32 = dtrans[(st.wrapping_add(d[p as usize] as u64) & dmask) as usize] as u32;
if e < DPURE_MATCH_BIT {
st = e as u64;
p = p.wrapping_add(1);
if p.wrapping_sub(spec_base) >= 256 {
return FwdStep::Overflow;
}
continue;
}
if e >= DDEAD_U32 {
if e == DDEAD_U32 {
break;
}
let wr: FwdWideRes = match_fwd_direct_wide(m, d, p, st >> 8u64);
if wr.e == 0 {
break;
}
st = wr.st;
p = wr.i;
if wr.e >= PURE_MATCH_BIT && ((wr.e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[((st >> 8u64) & amask) as usize], st >> 8u64, false, d, p)) {
best = Some(p);
spec_base = p;
} else if p.wrapping_sub(spec_base) >= 256 {
return FwdStep::Overflow;
}
continue;
}
st = (e & DSTATE_MASK) as u64;
p = p.wrapping_add(1);
if (e & DPURE_MATCH_BIT) != 0 || match_accept(m, accepts[((st >> 8u64) & amask) as usize], st >> 8u64, false, d, p) {
best = Some(p);
spec_base = p;
} else if p.wrapping_sub(spec_base) >= 256 {
return FwdStep::Overflow;
}
}
return fwd_step_of(best);
}
let trans = &m.fwd.trans[..m.fwd.trans.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
if trans.is_empty() || (trans.len() as u64 & tmask) != 0 {
return FwdStep::Overflow;
}
let shift: u32 = m.fwd.shift as u32 & 31;
let mut st: u32 = (init as u32).wrapping_shl(shift) & STATE_MASK;
let mut p: u64 = cand;
while p < d.len() as u64 {
let b: u8 = d[p as usize];
if b < 128 {
let e: u32 = trans[((st as u64).wrapping_add(m.alphabet.ascii[b as u64 as usize] as u64) & tmask) as usize];
if e == 0 {
break;
}
p = p.wrapping_add(1);
if e < PURE_MATCH_BIT {
st = e;
if p.wrapping_sub(spec_base) >= 256 {
return FwdStep::Overflow;
}
continue;
}
st = e & STATE_MASK;
if (e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(st.wrapping_shr(shift) as u64 & amask) as usize], st.wrapping_shr(shift) as u64, false, d, p) {
best = Some(p);
spec_base = p;
} else if p.wrapping_sub(spec_base) >= 256 {
return FwdStep::Overflow;
}
} else {
let ws: WideStep = match_wide_step(m, d, p);
if ws.width == 0 {
break;
}
let e: u32 = trans[((st as u64).wrapping_add(ws.cls) & tmask) as usize];
if e == 0 {
break;
}
st = e & STATE_MASK;
p = p.wrapping_add(ws.width);
if e >= PURE_MATCH_BIT && ((e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(st.wrapping_shr(shift) as u64 & amask) as usize], st.wrapping_shr(shift) as u64, false, d, p)) {
best = Some(p);
spec_base = p;
} else if p.wrapping_sub(spec_base) >= 256 {
return FwdStep::Overflow;
}
}
}
fwd_step_of(best)
}

/// Longest valid UTF-8 match end of `m.fwd` starting at `lo`, `.NoMatch` if none, or `.Overflow`.
pub(crate) fn str_fwd_longest(m: &Matcher, d: &[u8], lo: u64, budget: u64) -> FwdStep {
let trans = &m.fwd.trans[..m.fwd.trans.len()];
let accepts = &m.fwd.accepts[..m.fwd.accepts.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
if trans.is_empty() || accepts.len() < 2 || (trans.len() as u64 & tmask) != 0 || (accepts.len() as u64 & amask) != 0 {
return FwdStep::Overflow;
}
let shift: u32 = m.fwd.shift as u32 & 31;
let init: u64 = if m.word_start != 1 && match_prev_word_bytes(m, d, lo) {
m.word_start
} else {
1
};
let mut best: Option<u64> = if accepts[(init & amask) as usize] != 0 && match_accept(m, accepts[(init & amask) as usize], init, false, d, lo) {
Some(lo)
} else {
None
};
if budget == u64::MAX {
let dtrans = &m.fwd.direct[..m.fwd.direct.len()];
let dmask: u64 = (dtrans.len() as u64).wrapping_sub(1);
if dtrans.len() >= 512 && (dtrans.len() as u64) <= DIRECT_MAX_ENTRIES && (dtrans.len() as u64 & dmask) == 0 {
let mut dst: u64 = init << 8u64;
let mut dp: u64 = lo;
while dp < d.len() as u64 {
let e: u32 = dtrans[(dst.wrapping_add(d[dp as usize] as u64) & dmask) as usize] as u32;
if e < DPURE_MATCH_BIT {
dst = e as u64;
dp = dp.wrapping_add(1);
continue;
}
if e >= DDEAD_U32 {
if e == DDEAD_U32 {
break;
}
let wr: FwdWideRes = match_fwd_direct_wide(m, d, dp, dst >> 8u64);
if wr.e == 0 {
break;
}
dst = wr.st;
dp = wr.i;
if wr.e >= PURE_MATCH_BIT && ((wr.e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[((dst >> 8u64) & amask) as usize], dst >> 8u64, false, d, dp)) {
best = Some(dp);
}
continue;
}
dst = (e & DSTATE_MASK) as u64;
dp = dp.wrapping_add(1);
if (e & DPURE_MATCH_BIT) != 0 || match_accept(m, accepts[((dst >> 8u64) & amask) as usize], dst >> 8u64, false, d, dp) {
best = Some(dp);
}
}
return fwd_step_of(best);
}
}
let mut st: u32 = (init as u32).wrapping_shl(shift) & STATE_MASK;
let mut p: u64 = lo;
if budget == u64::MAX {
while p < d.len() as u64 {
let b: u8 = d[p as usize];
if b < 128 {
let e: u32 = trans[((st as u64).wrapping_add(m.alphabet.ascii[b as u64 as usize] as u64) & tmask) as usize];
if e == 0 {
break;
}
p = p.wrapping_add(1);
if e < PURE_MATCH_BIT {
st = e;
continue;
}
st = e & STATE_MASK;
if (e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(st.wrapping_shr(shift) as u64 & amask) as usize], st.wrapping_shr(shift) as u64, false, d, p) {
best = Some(p);
}
} else {
let ws: WideStep = match_wide_step(m, d, p);
if ws.width == 0 {
break;
}
let e: u32 = trans[((st as u64).wrapping_add(ws.cls) & tmask) as usize];
if e == 0 {
break;
}
st = e & STATE_MASK;
p = p.wrapping_add(ws.width);
if e >= PURE_MATCH_BIT && ((e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(st.wrapping_shr(shift) as u64 & amask) as usize], st.wrapping_shr(shift) as u64, false, d, p)) {
best = Some(p);
}
}
}
return fwd_step_of(best);
}
let mut steps: u64 = 0;
while p < d.len() as u64 {
if matches!(best, None) && steps >= budget {
return FwdStep::Overflow;
}
steps = steps.wrapping_add(1);
let b: u8 = d[p as usize];
if b < 128 {
let e: u32 = trans[((st as u64).wrapping_add(m.alphabet.ascii[b as u64 as usize] as u64) & tmask) as usize];
if e == 0 {
break;
}
p = p.wrapping_add(1);
if e < PURE_MATCH_BIT {
st = e;
continue;
}
st = e & STATE_MASK;
if (e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(st.wrapping_shr(shift) as u64 & amask) as usize], st.wrapping_shr(shift) as u64, false, d, p) {
best = Some(p);
}
} else {
let ws: WideStep = match_wide_step(m, d, p);
if ws.width == 0 {
break;
}
let e: u32 = trans[((st as u64).wrapping_add(ws.cls) & tmask) as usize];
if e == 0 {
break;
}
st = e & STATE_MASK;
p = p.wrapping_add(ws.width);
if e >= PURE_MATCH_BIT && ((e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(st.wrapping_shr(shift) as u64 & amask) as usize], st.wrapping_shr(shift) as u64, false, d, p)) {
best = Some(p);
}
}
}
fwd_step_of(best)
}

/// Leftmost-longest valid UTF-8 match starting at or after byte `from`, moving `from` up to the
/// next scalar boundary first (a `str` is addressed in scalars).
#[inline]
pub(crate) fn search(m: &Matcher, d: &[u8], from: u64) -> Option<Span> {
if needs_unicode_pike(m, d) {
return pike_search(m, d, from);
}
search_at(m, d, from, false)
}

/// First lazy match at or after `start`, gated by `m`'s flat membership DFA.
/// Caller ensures `m.use_pike && has_match_dfa(m) && !needs_unicode_pike(m, d)` and
/// `start <= d.len()` (scalar-aligned when `!raw && !m.prog.byte_mode`).
pub(crate) fn lazy_pike_find(m: &Matcher, d: &[u8], start: u64, raw: bool, w: &mut PikeWork) -> Option<Span> {
if d.len() as u64 - start < m.prog.min_bytes {
return None;
}
let mut floor: u64 = start;
if m.anchored {
if start > 0 {
return None;
}
if d.len() <= 512 {
let mut slots: [u64; 16] = [PIKE_UNSET; 16];
if pike_try_onepass_slots(&m.prog, &m.alphabet, d, 0, 2, &mut slots) {
return Some(Span { lo: slots[0], hi: slots[1] });
}
}
if !lazy_skip_anc_dfa(m, d.len() as u64) && !match_run_anchored(m, d) {
return None;
}
} else if !raw || m.prog.byte_mode || align_utf8_ceil(d, start) == start {
match str_un_window(m, d, start) {
FwdStep::NoMatch => return None,
FwdStep::Match(pos) => { floor = pos; },
FwdStep::Overflow => {},
}
}
if raw {
pike_find_first_raw_bytes(&m.prog, &m.alphabet, w, d, floor)
} else {
pike_find_first_bytes(&m.prog, &m.alphabet, w, d, floor)
}
}

pub(crate) fn pike_search_with(m: &Matcher, d: &[u8], from: u64, w: &mut PikeWork) -> Option<Span> {
if from > d.len() as u64 || (m.anchored && from > 0) || d.len() as u64 - from < m.prog.min_bytes {
return None;
}
if m.use_pike && has_match_dfa(m) && !needs_unicode_pike(m, d) {
let s0: u64 = if m.prog.byte_mode {
from
} else {
align_utf8_ceil(d, from)
};
return lazy_pike_find(m, d, s0, false, w);
}
pike_find_first_bytes(&m.prog, &m.alphabet, w, d, from)
}

pub(crate) fn pike_search(m: &Matcher, d: &[u8], from: u64) -> Option<Span> {
if from > d.len() as u64 || (m.anchored && from > 0) || d.len() as u64 - from < m.prog.min_bytes {
return None;
}
let mut w = pike_work_for(&m.prog);
pike_find_first_bytes(&m.prog, &m.alphabet, &mut w, d, from)
}

/// The caller has ruled out a Unicode `\B` on non-ASCII input. A raw search keeps `from`
/// even on a continuation byte, so an empty match can land there (rg's bytes mode).
pub(crate) fn search_at(m: &Matcher, d: &[u8], from: u64, raw: bool) -> Option<Span> {
if let Some(run) = &m.prog.run {
return run_find(run, &m.alphabet, d, from, if m.longest {
RunQuery::Longest
} else {
RunQuery::First
});
}
if from > d.len() as u64 {
return None;
}
if m.anchored {
if from > 0 {
return None;
}
if !m.use_pike && !m.fwd.trans.is_empty() {
return match str_fwd_longest(m, d, 0, u64::MAX) {
FwdStep::NoMatch => None,
FwdStep::Overflow => bytes_search_slow(m, d, 0),
FwdStep::Match(hi) => Some(Span { lo: 0, hi }),
};
}
}
let start: u64 = if (raw && !m.alphabet.raw_ill) || m.prog.byte_mode {
from
} else {
align_utf8_ceil(d, from)
};
if d.len() as u64 - start < m.prog.min_bytes {
return None;
}
// A wide literal alternation is one Aho–Corasick pass: no DFA, no per-arm stepping.
if !m.anchored && let Some(ac) = &m.wide {
return ac_find_pike(ac, m, d, start);
}
if !m.anchored && !m.use_pike {
if let Some(td) = &m.teddy {
if m.teddy_full {
return match td.find_longest_at(d, start) {
Some(mm) => Some(Span { lo: mm.lo, hi: mm.hi }),
None => None,
};
}
if !m.fwd.trans.is_empty() && !m.un.trans.is_empty() {
return search_fast(m, d, start);
}
if !m.fwd.trans.is_empty() {
return search_teddy_fwd(m, td, d, start);
}
}
}
if !m.anchored && !m.use_pike && !m.fwd.trans.is_empty() && !m.un.trans.is_empty() {
return search_fast(m, d, start);
}
if m.use_pike {
let mut w: PikeWork = pike_work_empty();
if has_match_dfa(m) {
return lazy_pike_find(m, d, start, raw, &mut w);
}
return if raw {
pike_find_first_raw_bytes(&m.prog, &m.alphabet, &mut w, d, start)
} else {
pike_find_first_bytes(&m.prog, &m.alphabet, &mut w, d, start)
};
}
if !m.fwd.trans.is_empty() {
return search_forward_only(m, d, start);
}
bytes_search_slow(m, d, start)
}

/// A forward DFA can outlive its unanchored table. Probe up to 32 prefiltered starts with a
/// bounded retry budget before falling back to a single concurrent scan.
pub(crate) fn search_forward_only(m: &Matcher, d: &[u8], from: u64) -> Option<Span> {
if m.accepts.len() <= 64 {
return bytes_search_fwd64(m, d, from);
}
if m.prog.min_bytes == 0 {
return bytes_search_slow(m, d, from);
}
let use_inner: bool = inner_ready(m.prog.inner, d, from);
let use_lead: bool = !use_inner && !matches!(m.prog.lead, LeadSkip::None);
let min_b: u64 = if use_inner {
inner_min_before(m.prog.inner)
} else {
0
};
let (mut has_hit, mut next_hit, mut cur): (bool, u64, u64) = (false, 0, from);
let max_tries: u64 = if use_inner || use_lead {
32
} else {
1
};
for tries in 0u64..max_tries {
if cur >= d.len() as u64 || d.len() as u64 - cur < m.prog.min_bytes {
return None;
}
let mut lo: u64 = cur;
if use_inner {
if !has_hit || next_hit < min_b || cur > next_hit - min_b {
let (floor, hit) = inner_next_window(m.prog.inner, &m.prog, &m.alphabet, d, cur);
if hit >= d.len() as u64 {
return None;
}
has_hit = true;
next_hit = hit;
lo = floor;
}
} else if use_lead {
lo = lead_next(m.prog.lead, m.prog.lead_lit.as_bytes(), d, cur);
} else {
lo = skip_next(m.prog.skip, d, cur);
}
if lo >= d.len() as u64 || d.len() as u64 - lo < m.prog.min_bytes {
return None;
}
match str_fwd_longest(m, d, lo, if tries == 0 {
u64::MAX
} else {
256
}) {
FwdStep::Overflow => return bytes_search_slow(m, d, lo),
FwdStep::Match(hi) => return Some(Span { lo, hi }),
FwdStep::NoMatch => {},
}
cur = lo + match_utf8(d, lo).max(1);
}
bytes_search_slow(m, d, cur)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LiveStart {
pub(crate) state: u64,
pub(crate) lo: u64,
}

/// Maintain the earliest start at each state in increasing start order. A DFA step has
/// at most one successor, so the frontier compacts in place. `seen` is stamped with the
/// exclusive byte end: a dead or sparse frontier never sweeps the rest of the table.
pub(crate) fn bytes_search_slow(m: &Matcher, d: &[u8], from: u64) -> Option<Span> {
if from > d.len() as u64 || (m.anchored && from > 0) {
return None;
}
let states = m.accepts.len() as u64;
let mut live = vec![LiveStart { state: 0, lo: 0 }; states as usize];
let mut seen: Vec<u64> = vec![0; states as usize];
bytes_search_slow_with(m, d, from, 1, &mut live, &mut seen, false, [0u8; 32], 0, &[])
}

/// `first128` is ignored when `!use_ft` (len != 128); when `use_ft`, holds pre-shifted tagged state-1 transitions for ASCII `0..128`.
pub(crate) fn bytes_search_slow_with(m: &Matcher, d: &[u8], from: u64, seen_base: u64, live: &mut Vec<LiveStart>, seen: &mut Vec<u64>, use_nib: bool, nib_lo: [u8; 32], wb: u8, first128: &[u32]) -> Option<Span> {
if from > d.len() as u64 || (m.anchored && from > 0) {
return None;
}
let mut count: u64 = 0;
let mut hit: Option<Span> = None;
let mut prev_w = m.word_start != 1 && match_prev_word_bytes(m, d, from);
let stride: u64 = m.stride;
let next_sl = &m.next[..m.next.len()];
let acc_sl = &m.accepts[..m.accepts.len()];
let idle_ok: bool = m.word_start == 1 && !m.anchored && acc_sl.len() > 1 && acc_sl[1] == 0 && !inv_allows(&m.inv, 1);
let ftrans = &m.fwd.trans[..m.fwd.trans.len()];
let fmask: u64 = (ftrans.len() as u64).wrapping_sub(1);
let fshift: u32 = m.fwd.shift as u32 & 31;
let use_ft: bool = first128.len() == 128 && !ftrans.is_empty() && (ftrans.len() as u64 & fmask) == 0;
let lv: U8x32 = U8x32::from_array(nib_lo);
let hv: U8x32 = U8x32::from_array(ASCII_NIB_HI);
let m0f: U8x32 = U8x32::splat(15);
let sh4: U8x32 = U8x32::splat(4);
let z: U8x32 = U8x32::splat(0);
let wbv: U8x32 = U8x32::splat(wb);
let mut at = from;
while at < d.len() as u64 {
if idle_ok && matches!(hit, None) && count == 0 {
while use_nib && (d.len() as u64).wrapping_sub(at) >= 32 {
let v: U8x32 = U8x32::load(d, at as usize);
let pm: u32 = (!((lv.swizzle(v & m0f) & hv.swizzle(v >> sh4)) | (v & wbv)).eq(z)).bitmask();
if pm != 0 {
at = at.wrapping_add((pm as u64).trailing_zeros() as u64);
break;
}
at = at.wrapping_add(32);
}
if at >= d.len() as u64 {
break;
}
let b0: u8 = d[at as usize];
if use_ft && b0 < 128 {
let e0: u32 = first128[b0 as u64 as usize];
if e0 == 0 {
at = at.wrapping_add(1);
continue;
}
let mut s1: u32 = e0 & STATE_MASK;
let mut lo1: u64 = at;
at = at.wrapping_add(1);
if e0 >= PURE_MATCH_BIT && ((e0 & PURE_MATCH_BIT) != 0 || match_accept(m, acc_sl[s1.wrapping_shr(fshift) as u64 as usize], s1.wrapping_shr(fshift) as u64, false, d, at)) {
hit = Some(Span { lo: lo1, hi: at });
live[0] = LiveStart { state: s1.wrapping_shr(fshift) as u64, lo: lo1 };
count = 1;
continue;
}
let mut s2: u32 = 0;
let mut lo2: u64 = 0;
while at < d.len() as u64 {
let b1: u8 = d[at as usize];
if b1 >= 128 {
break;
}
let c1: u64 = m.alphabet.ascii[b1 as u64 as usize] as u64;
let fe: u32 = first128[b1 as u64 as usize];
let e1: u32 = ftrans[((s1 as u64).wrapping_add(c1) & fmask) as usize];
let n1: u32 = e1 & STATE_MASK;
let nf: u32 = fe & STATE_MASK;
let mut r1: u32 = 0;
let mut l1: u64 = 0;
let mut r2: u32 = 0;
let mut l2: u64 = 0;
let mut tags: u32 = e1 | fe;
if s2 == 0 {
if n1 != 0 {
r1 = n1;
l1 = lo1;
if nf != 0 && nf != n1 {
r2 = nf;
l2 = at;
}
} else {
r1 = nf;
l1 = at;
}
} else {
let e2: u32 = ftrans[((s2 as u64).wrapping_add(c1) & fmask) as usize];
let n2: u32 = e2 & STATE_MASK;
tags = tags | e2;
if n1 != 0 {
r1 = n1;
l1 = lo1;
}
if n2 != 0 && n2 != r1 {
if r1 == 0 {
r1 = n2;
l1 = lo2;
} else {
r2 = n2;
l2 = lo2;
}
}
if nf != 0 && nf != r1 && nf != r2 {
if r1 == 0 {
r1 = nf;
l1 = at;
} else if r2 == 0 {
r2 = nf;
l2 = at;
} else {
break;
}
}
}
at = at.wrapping_add(1);
s1 = r1;
lo1 = l1;
s2 = r2;
lo2 = l2;
if s1 == 0 {
break;
}
if tags >= PURE_MATCH_BIT {
let u1: u64 = s1.wrapping_shr(fshift) as u64;
if acc_sl[u1 as usize] != 0 && match_accept(m, acc_sl[u1 as usize], u1, false, d, at) {
hit = Some(Span { lo: lo1, hi: at });
s2 = 0;
break;
}
if s2 != 0 {
let u2: u64 = s2.wrapping_shr(fshift) as u64;
if acc_sl[u2 as usize] != 0 && match_accept(m, acc_sl[u2 as usize], u2, false, d, at) {
hit = Some(Span { lo: lo2, hi: at });
break;
}
}
}
}
if s1 != 0 {
live[0] = LiveStart { state: s1.wrapping_shr(fshift) as u64, lo: lo1 };
count = 1;
if s2 != 0 {
live[1] = LiveStart { state: s2.wrapping_shr(fshift) as u64, lo: lo2 };
count = 2;
}
}
continue;
} else if b0 < 128 {
let mut s1: u64 = next_sl[stride.wrapping_add(m.alphabet.ascii[b0 as u64 as usize] as u64) as usize] as u64;
let mut lo1: u64 = at;
at = at.wrapping_add(1);
while s1 != 0 {
if acc_sl[s1 as usize] != 0 && match_accept(m, acc_sl[s1 as usize], s1, false, d, at) {
hit = Some(Span { lo: lo1, hi: at });
break;
}
if at >= d.len() as u64 || d[at as usize] >= 128 {
break;
}
let c1: u64 = m.alphabet.ascii[d[at as usize] as u64 as usize] as u64;
let ns: u64 = next_sl[s1.wrapping_mul(stride).wrapping_add(c1) as usize] as u64;
let fs: u64 = next_sl[stride.wrapping_add(c1) as usize] as u64;
if fs != 0 && ns != 0 && fs != ns {
break;
}
at = at.wrapping_add(1);
if ns == 0 {
if fs == 0 {
s1 = 0;
break;
}
s1 = fs;
lo1 = at.wrapping_sub(1);
} else {
s1 = ns;
}
}
if s1 != 0 {
live[0] = LiveStart { state: s1, lo: lo1 };
count = 1;
}
continue;
}
}
let b: u8 = d[at as usize];
let step: WideStep = if b < 128 {
WideStep { width: 1, cls: m.alphabet.ascii[b as u64 as usize] as u64 }
} else {
match_wide_step(m, d, at)
};
let init: u64 = if prev_w {
m.word_start
} else {
1
};
let fresh = (at == from || !m.anchored) && matches!(hit, None);
if step.width == 0 {
if fresh && inv_allows(&m.inv, init) {
return Some(Span { lo: at, hi: at });
}
if m.anchored || matches!(hit, Some(_)) {
return hit;
}
count = 0;
at = at.wrapping_add(1);
prev_w = m.ill_prev_word || (m.word_uni && match_prev_word_bytes(m, d, at));
continue;
}
if fresh {
if (m.accepts[init as usize].wrapping_shr(step.cls as u32) & 1) != 0 {
hit = Some(Span { lo: at, hi: at });
}
// One entry per non-dead state leaves one spare row for a new start.
live[count as usize] = LiveStart { state: init, lo: at };
count = count.wrapping_add(1);
}
let mid = at.wrapping_add(1);
at = at.wrapping_add(step.width);
let mut kept: u64 = 0;
for i in 0..count {
let item = live[i as usize];
let state = next_sl[item.state.wrapping_mul(stride).wrapping_add(step.cls) as usize] as u64;
let stamp: u64 = seen_base.wrapping_add(at);
if state == 0 || seen[state as usize] == stamp {
continue;
}
seen[state as usize] = stamp;
live[kept as usize] = LiveStart { state, lo: item.lo };
kept = kept.wrapping_add(1);
let acc = acc_sl[state as usize];
if acc != 0 && match_accept(m, acc, state, false, d, at) {
hit = Some(Span { lo: item.lo, hi: at });
// Later starts can no longer win. Keep this one to extend it greedily.
break;
}
}
if matches!(hit, None) && accepts_interior_byte(m, step.width) {
hit = Some(Span { lo: mid, hi: mid });
}
count = kept;
if count == 0 && (m.anchored || matches!(hit, Some(_))) {
return hit;
}
prev_w = m.word_start != 1 && (m.word_mask.wrapping_shr(step.cls as u32) & 1) != 0;
}
if matches!(hit, None) && (!m.anchored || d.is_empty()) {
let init: u64 = if prev_w {
m.word_start
} else {
1
};
if (m.accepts[init as usize].wrapping_shr(m.stride as u32) & 1) != 0 {
return Some(Span { lo: d.len() as u64, hi: d.len() as u64 });
}
}
hit
}

/// Single-allocation `find_all` loop for oversized forward-only DFAs (`states > 64`).
pub(crate) fn find_all_slow_into(m: &Matcher, d: &[u8], byte_step: bool, out: &mut Vec<Span>) {
let use_inner: bool = !m.anchored && m.prog.min_bytes > 0 && inner_ready(m.prog.inner, d, 0);
let min_b: u64 = if use_inner {
inner_min_before(m.prog.inner)
} else {
0
};
let mut has_hit: bool = false;
let mut next_hit: u64 = 0;
let mut init_at: u64 = 0;
if use_inner {
let (floor, hit) = inner_next_window(m.prog.inner, &m.prog, &m.alphabet, d, 0);
if hit >= d.len() as u64 {
return;
}
has_hit = true;
next_hit = hit;
init_at = floor;
}
let states: u64 = m.accepts.len() as u64;
let mut live: Vec<LiveStart> = vec![LiveStart { state: 0, lo: 0 }; states as usize];
let mut seen: Vec<u64> = vec![0; states as usize];
let mut nib_lo: [u8; 32] = [0u8; 32];
let mut first128: [u32; 128] = [0u32; 128];
let mut use_nib: bool = false;
let mut use_f128: bool = false;
let mut wb: u8 = 0;
if m.word_start == 1 && states > 1 && m.accepts[1] == 0 && m.stride > 0 && d.len() >= 64 {
let ft_len: u64 = m.fwd.trans.len() as u64;
let fsh: u64 = (m.fwd.shift & 31) as u64;
use_f128 = ft_len > 0 && (ft_len & ft_len.wrapping_sub(1)) == 0;
let mut esc: u64 = 0;
for b in 0u64..128 {
let c: u64 = m.alphabet.ascii[b as usize] as u64;
if use_f128 {
first128[b as usize] = m.fwd.trans[(1u64.wrapping_shl(fsh as u32).wrapping_add(c) & ft_len.wrapping_sub(1)) as usize];
}
if m.next[m.stride.wrapping_add(c) as usize] != 0 {
ascii_nib_add(&mut nib_lo, b as u8);
esc = esc.wrapping_add(1);
}
}
if !m.alphabet.pages.is_empty() || m.alphabet.cells.len() != 1 || ((m.alphabet.cells[0] as u64) < m.stride && m.next[m.stride.wrapping_add(m.alphabet.cells[0] as u64) as usize] != 0) {
wb = 128;
}
use_nib = esc <= 32;
}
let bs: bool = (byte_step && !m.alphabet.raw_ill) || m.prog.byte_mode;
let step_bs: bool = byte_step || m.prog.byte_mode;
let mut at: u64 = init_at;
let mut seen_base: u64 = 1;
let mut last_end: Option<u64> = None;
let span_w: u64 = (d.len() as u64).wrapping_add(1);
while at <= d.len() as u64 {
let mut start: u64 = if bs {
at
} else {
align_utf8_ceil(d, at)
};
if use_inner && (!has_hit || next_hit < min_b || start > next_hit.wrapping_sub(min_b)) {
let (floor, hit) = inner_next_window(m.prog.inner, &m.prog, &m.alphabet, d, start);
if hit >= d.len() as u64 {
break;
}
has_hit = true;
next_hit = hit;
start = if bs {
floor
} else {
align_utf8_ceil(d, floor)
};
}
if (d.len() as u64).wrapping_sub(start) < m.prog.min_bytes {
break;
}
let fsl = if use_f128 {
&first128[..128]
} else {
&first128[..0]
};
let res = bytes_search_slow_with(m, d, start, seen_base, &mut live, &mut seen, use_nib, nib_lo, wb, fsl);
let rem_stamp: u64 = u64::MAX.wrapping_sub(seen_base);
if rem_stamp < span_w || rem_stamp.wrapping_sub(span_w) < d.len() as u64 {
for z in 0u64..seen.len() as u64 {
seen[z as usize] = 0;
}
seen_base = 1;
} else {
seen_base = seen_base.wrapping_add(span_w);
}
match res {
Some(sp) => if sp.lo == sp.hi && last_end == Some(sp.hi) {
at = pike_step_empty_mode(d, sp.lo, step_bs);
} else {
out.push(sp);
last_end = Some(sp.hi);
at = pike_advance_mode(d, sp, step_bs);
},
None => break,
}
}
}

/// `best`, or `cand` when it starts earlier, or as early and ends later.
pub(crate) fn better(best: Option<Span>, cand: Span) -> Option<Span> {
if let Some(old) = best {
if cand.lo < old.lo || (cand.lo == old.lo && cand.hi > old.hi) {
Some(cand)
} else {
best
}
} else {
Some(cand)
}
}
