//! `pkg/regex/find/forward.blood`.
use crate::*;

/// Result of a bounded flat-DFA scan or forward extension: a matched byte offset, a definite
/// miss, a table/budget overflow, or a bail offset at an ill-formed/mid-scalar left edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FwdStep {
NoMatch,
Overflow,
Match(u64),
Bail(u64),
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
/// Under lossy `raw_ill`, `pike_prev_dl` delegates to `pike_prev_cls`, so every stray byte is its
/// own width-1 non-word scalar. Otherwise a Unicode `\b`/`\B` with `ill_prev_word` clear reads
/// `pike_prev_dl` (`regex-automata`'s `decode_last`, so `abc\x80` still has `c` before it). An
/// ASCII `\b` or `m.ill_prev_word` (`-w` and Unicode `\b{start-half}`) reads `pike_prev_cls`
/// (requiring a scalar ending at `pos`) and returns `m.ill_prev_word` on a broken edge (non-word
/// for ASCII `\b`, word-preceded when `m.ill_prev_word` is set).
#[cold]
pub(crate) fn match_prev_word_wide(m: &Matcher, d: &[u8], pos: u64) -> bool {
let cls: u64 = if m.word_uni && !m.ill_prev_word {
pike_prev_dl(&m.alphabet, d, pos)
} else {
pike_prev_cls(&m.alphabet, d, pos)
};
if cls == PIKE_CLS_NONE {
m.ill_prev_word
} else {
((m.word_mask >> (cls & 63)) & 1) != 0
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
pub(crate) fn match_prev_ill_wide(m: &Matcher, d: &[u8], pos: u64) -> bool {
pike_prev_cls(&m.alphabet, d, pos) == PIKE_CLS_NONE
}

/// Whether `pos` sits right after an ill-formed UTF-8 byte or mid-scalar where `m`'s 2-lane DFA
/// cannot distinguish a missing prior scalar (`PIKE_CLS_NONE`) from a valid word/non-word scalar.
#[inline]
pub(crate) fn match_prev_ill(m: &Matcher, d: &[u8], pos: u64) -> bool {
pos > 0 && pos <= d.len() as u64 && d[pos.wrapping_sub(1) as usize] >= 128 && m.has_uni_nwb && match_prev_ill_wide(m, d, pos)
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

#[inline]
pub(crate) fn match_wide_cls(pages: &[u16], cells: &[u8], sc: u64) -> u64 {
if pages.is_empty() {
return cells[0] as u64;
}
let page: u64 = pages[(sc >> 8u64) as usize] as u64;
cells[((page << 8u64) | (sc & 255)) as usize] as u64
}

#[cold]
pub(crate) fn match_wide_step_cold(m: &Matcher, d: &[u8], at: u64) -> WideStep {
let ws: WideStep = pike_step(&m.alphabet, d, at);
if ws.width == 0 {
WideStep { width: 0, cls: 0 }
} else {
ws
}
}

/// Decode and classify the non-ASCII UTF-8 scalar at `d[at..]` (`d[at] >= 128`); `width == 0` when ill-formed.
/// Kept out of line so ASCII callers such as `match_accept` do not add prologue spills.
#[inline(never)]
pub(crate) fn match_wide_step(m: &Matcher, d: &[u8], at: u64) -> WideStep {
let dec: Decoded = match rt::bytes::decode_utf8_at(d, at) { Ok(v) => v, Err(_) => return match_wide_step_cold(m, d, at) };
let pages = &m.alphabet.pages[..m.alphabet.pages.len()];
let cells = &m.alphabet.cells[..m.alphabet.cells.len()];
let cp: u32 = dec.c;
WideStep { width: dec.len, cls: match_wide_cls(pages, cells, cp as u64) }
}

/// Direct-mapped stack checkpoint cache recording `(pos, fwd_state)` pairs verified to have no
/// accepting transition at any offset `> pos`, bounding `find_all` on long speculative tails
/// (e.g. `ab([ab]*Z)?` without `Z`) with zero heap allocations. Each non-zero slot packs
/// `((((pos >> ck_shift) << 2) | (pos & 3)) + 1) << 24 | st` (`0` = empty; `st < 2^24`,
/// `pos >> ck_shift < 2^38 - 1`), keeping 2-bit sub-stride remainders for wide UTF-8 crossings.
pub(crate) const DEAD_CK_SLOTS: u64 = 1024;

pub(crate) const DEAD_CK_MASK: u64 = 1023;

pub(crate) const DEAD_CK_MIN_SHIFT: u32 = 4;

pub(crate) const DEAD_CK_MAX_SHIFT: u32 = 20;

pub(crate) const DEAD_CK_ST_BITS: u64 = 24;

pub(crate) const DEAD_CK_ST_LIMIT: u32 = 1u32 << 24u32;

pub(crate) const DEAD_CK_POS_LIMIT: u64 = (1u64 << 38u64) - 1;

pub(crate) const DEAD_CK_TRIGGER: u64 = 512;

#[inline]
pub(crate) fn dead_ck_entry(p: u64, p_key: u64, st: u32) -> u64 {
((p_key << 2u64) | (p & 3)).wrapping_add(1).wrapping_shl(DEAD_CK_ST_BITS as u32) | st as u64
}

#[inline]
pub(crate) fn dead_ck_hit(dead_ck: &[u64], p: u64, stride_shift: u64, st: u32) -> bool {
let p_key: u64 = p.wrapping_shr(stride_shift as u32);
st < DEAD_CK_ST_LIMIT && p_key < DEAD_CK_POS_LIMIT && dead_ck[(p_key & DEAD_CK_MASK) as usize] == dead_ck_entry(p, p_key, st)
}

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
dead_ck[(p_key & DEAD_CK_MASK) as usize] = dead_ck_entry(p, p_key, st);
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
let rem: u64 = p & stride_mask;
if p >= best && rem != 0 && rem < ws.width {
let p_key: u64 = p.wrapping_shr(stride_shift as u32);
if st < DEAD_CK_ST_LIMIT && p_key < DEAD_CK_POS_LIMIT {
dead_ck[(p_key & DEAD_CK_MASK) as usize] = dead_ck_entry(p, p_key, st);
}
}
}
}
}

/// Forward longest-match scan with optional stack dead-tail checkpoint pruning (`dead_ck.len() == DEAD_CK_SLOTS`).
/// Sets `saw_dead = true` when a dead tail past `best` warrants recording into `dead_ck`.
pub(crate) fn str_fwd_longest_cached(m: &Matcher, d: &[u8], lo: u64, budget: u64, dead_ck: &[u64], ck_shift: u32, saw_dead: &mut bool) -> FwdStep {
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
if dead_ck.len() as u64 != DEAD_CK_SLOTS && budget == u64::MAX {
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
let mut steps: u64 = 0;
if dead_ck.len() as u64 == DEAD_CK_SLOTS {
let stride_shift: u64 = ck_shift as u64 & 31;
let stride: u64 = 1u64.wrapping_shl(stride_shift as u32);
let stride_mask: u64 = stride.wrapping_sub(1);
while p < d.len() as u64 {
if (p & stride_mask) == 0 && dead_ck_hit(dead_ck, p, stride_shift, st) {
return fwd_step_of(best);
}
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
let rem: u64 = p & stride_mask;
if rem != 0 && rem < ws.width && dead_ck_hit(dead_ck, p, stride_shift, st) {
return fwd_step_of(best);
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
} else {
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
#[inline]
pub(crate) fn str_fwd_longest(m: &Matcher, d: &[u8], lo: u64, budget: u64) -> FwdStep {
let empty_ck: &[u64] = &[];
let mut saw_dead: bool = false;
str_fwd_longest_cached(m, d, lo, budget, empty_ck, DEAD_CK_MIN_SHIFT, &mut saw_dead)
}

/// Leftmost-longest valid UTF-8 match starting at or after byte `from`, moving `from` up to the
/// next scalar boundary first (a `str` is addressed in scalars).
#[inline]
pub(crate) fn search(m: &Matcher, d: &[u8], from: u64) -> Option<Span> {
search_at(m, d, from, false)
}

/// First lazy match at or after `start`, gated by `m`'s flat membership DFA.
/// Caller ensures `m.use_pike && has_match_dfa(m)` (which implies `!m.has_uni_nwb`) and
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
if !m.longest && (d.len() as u64) <= PIKE_ACCEL_MIN_LEN {
let mut slots: [u64; 16] = [PIKE_UNSET; 16];
if pike_try_onepass_slots(&m.prog, &m.alphabet, d, 0, 2, &mut slots) {
return Some(Span { lo: slots[0], hi: slots[1] });
}
}
if !lazy_skip_anc_dfa(m, d.len() as u64, 2, matcher_kind(m)) && !match_run_anchored(m, d) {
return None;
}
} else if !raw || m.prog.byte_mode || align_utf8_ceil(d, start) == start {
match str_un_window(m, d, start) {
FwdStep::NoMatch => return None,
FwdStep::Match(pos) | FwdStep::Bail(pos) => { floor = pos; },
FwdStep::Overflow => {},
}
}
pike_find_first(&m.prog, &m.alphabet, w, d, floor, raw, matcher_kind(m))
}

pub(crate) fn pike_search_with(m: &Matcher, d: &[u8], from: u64, w: &mut PikeWork) -> Option<Span> {
if from > d.len() as u64 || (m.anchored && from > 0) || d.len() as u64 - from < m.prog.min_bytes {
return None;
}
if m.use_pike && has_match_dfa(m) {
let s0: u64 = if m.prog.byte_mode {
from
} else {
align_utf8_ceil(d, from)
};
return lazy_pike_find(m, d, s0, false, w);
}
pike_find_first(&m.prog, &m.alphabet, w, d, from, false, matcher_kind(m))
}

#[cold]
pub(crate) fn pike_search_raw(m: &Matcher, d: &[u8], from: u64) -> Option<Span> {
if from > d.len() as u64 || (m.anchored && from > 0) || d.len() as u64 - from < m.prog.min_bytes {
return None;
}
let mut w: PikeWork = pike_work_empty();
pike_find_first(&m.prog, &m.alphabet, &mut w, d, from, true, matcher_kind(m))
}

/// Probe consecutive ill-formed or mid-scalar left edges from `pos` with the PikeVM. Returns
/// `(.Some(sp), _)` on the first hit, or `(.None, next)` with `next > d.len` (done) or
/// `!match_prev_ill(m, d, next)` so the flat DFA can resume.
#[cold]
pub(crate) fn uni_nwb_probe_ill(m: &Matcher, d: &[u8], pos: u64, nslots: u64, w: &mut PikeWork) -> (Option<Span>, u64) {
let min_b: u64 = m.prog.min_bytes;
let kind: MatchKind = if nslots == 2 {
matcher_kind(m)
} else {
MatchKind::LeftmostFirst
};
let mut cur: u64 = pos;
while cur <= d.len() as u64 {
if d.len() as u64 - cur < min_b {
return (None, d.len() as u64 + 1);
}
if !match_prev_ill(m, d, cur) {
return (None, cur);
}
let cw: u64 = if cur < d.len() as u64 {
match_utf8(d, cur)
} else {
0
};
if cur < d.len() as u64 && cw == 0 {
if min_b == 0 && pike_exec_kind(&m.prog, &m.alphabet, w, d, cur, 0, None, true, true, MatchKind::LeftmostFirst) {
return (Some(Span { lo: cur, hi: cur }), d.len() as u64 + 1);
}
cur = cur + 1;
continue;
}
// Hand off unanchored once for inner anchors to avoid O(N^2) `inner_next_window` rescans.
let anchored: bool = matches!(m.prog.inner, InnerSkip::None);
if pike_exec_kind(&m.prog, &m.alphabet, w, d, cur, nslots, None, anchored, true, kind) {
let sp: Span = if nslots == 2 {
Span { lo: w.best_slots[0], hi: w.best_slots[1] }
} else {
Span { lo: cur, hi: cur }
};
return (Some(sp), d.len() as u64 + 1);
}
if !anchored || cur >= d.len() as u64 {
return (None, d.len() as u64 + 1);
}
cur = cur + (if cw == 0 {
1
} else {
cw
});
}
(None, d.len() as u64 + 1)
}

/// Unanchored search for `m.has_uni_nwb && !m.anchored && !m.prog.teddy_full`, reusing `w` on cold
/// ill-formed/mid-scalar left-edge bails and keeping `dead_ck` active on valid spans.
pub(crate) fn search_uni_nwb_with(m: &Matcher, d: &[u8], start: u64, dead_ck: &[u64], ck_shift: u32, saw_dead: &mut bool, w: &mut PikeWork) -> Option<Span> {
if !m.fwd.trans.is_empty() && !m.un.trans.is_empty() {
let mut cur: u64 = start;
while cur <= d.len() as u64 {
if d.len() as u64 - cur < m.prog.min_bytes {
return None;
}
match str_un_window(m, d, cur) {
FwdStep::NoMatch => return None,
FwdStep::Match(win_lo) => {
let mut bail: Option<u64> = None;
let res: Option<Span> = search_fast_extend(m, d, win_lo, dead_ck, ck_shift, saw_dead, &mut bail);
if let Some(pos) = bail {
return pike_find_first(&m.prog, &m.alphabet, w, d, pos, true, matcher_kind(m));
}
return res;
},
FwdStep::Overflow => return pike_find_first(&m.prog, &m.alphabet, w, d, cur, true, matcher_kind(m)),
FwdStep::Bail(pos) => {
let (hit, next) = uni_nwb_probe_ill(m, d, pos, 2, w);
if matches!(hit, Some(_)) {
return hit;
}
cur = next;
},
}
}
return None;
}
let mut bail: Option<u64> = None;
let res: Option<Span> = search_fwd_no_un(m, d, start, &mut bail);
if let Some(pos) = bail {
return pike_find_first(&m.prog, &m.alphabet, w, d, pos, true, matcher_kind(m));
}
res
}

/// Forward-only search when `m.un` is absent; sets `bail` when `m.has_uni_nwb` must hand off to PikeVM.
pub(crate) fn search_fwd_no_un(m: &Matcher, d: &[u8], start: u64, bail: &mut Option<u64>) -> Option<Span> {
if m.fwd.trans.is_empty() {
return fwd_slow_or_bail(m, d, start, None, bail);
}
if let Some(td) = &m.prog.teddy {
return search_teddy_fwd(m, td, d, start, bail);
}
search_forward_only(m, d, start, bail)
}

#[cold]
pub(crate) fn search_uni_nwb_cold(m: &Matcher, d: &[u8], pos: u64, dead_ck: &[u64], ck_shift: u32, saw_dead: &mut bool) -> Option<Span> {
let mut w: PikeWork = pike_work_empty();
search_uni_nwb_with(m, d, pos, dead_ck, ck_shift, saw_dead, &mut w)
}

#[inline]
pub(crate) fn fwd_slow_or_bail(m: &Matcher, d: &[u8], pos: u64, inner_hit: Option<u64>, bail: &mut Option<u64>) -> Option<Span> {
assert!(matches!(inner_hit, None) || (!m.anchored && m.prog.min_bytes > 0 && !matches!(m.prog.inner, InnerSkip::None)));
if m.has_uni_nwb && !m.anchored {
*bail = Some(pos);
return None;
}
bytes_search_slow_inner(m, d, pos, inner_hit)
}

#[inline]
pub(crate) fn fwd_fallback_or_bail(m: &Matcher, d: &[u8], pos: u64, bail: &mut Option<u64>) -> Option<Span> {
if m.accepts.len() <= 64 {
bytes_search_fwd64_bail(m, d, pos, bail)
} else {
fwd_slow_or_bail(m, d, pos, None, bail)
}
}

/// A raw search keeps `from` even on a continuation byte, so an empty match can land there
/// (rg's bytes mode). Matchers with `has_uni_nwb` bail to PikeVM only at broken left edges.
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
FwdStep::Overflow | FwdStep::Bail(_) => bytes_search_slow(m, d, 0),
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
if let Some(td) = &m.prog.teddy {
if m.prog.teddy_full {
return match td.find_longest_at(d, start) {
Some(mm) => Some(Span { lo: mm.lo, hi: mm.hi }),
None => None,
};
}
if !m.fwd.trans.is_empty() && !m.un.trans.is_empty() {
return search_fast(m, d, start);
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
return pike_find_first(&m.prog, &m.alphabet, &mut w, d, start, raw, matcher_kind(m));
}
let mut bail: Option<u64> = None;
let res: Option<Span> = search_fwd_no_un(m, d, start, &mut bail);
if let Some(pos) = bail {
pike_search_raw(m, d, pos)
} else {
res
}
}

/// A forward DFA can outlive its unanchored table. Probe up to 32 prefiltered starts with a
/// bounded retry budget before falling back to a single concurrent scan (or setting `bail`).
pub(crate) fn search_forward_only(m: &Matcher, d: &[u8], from: u64, bail: &mut Option<u64>) -> Option<Span> {
if m.accepts.len() <= 64 {
return bytes_search_fwd64_bail(m, d, from, bail);
}
if m.prog.min_bytes == 0 {
return fwd_slow_or_bail(m, d, from, None, bail);
}
let use_inner: bool = inner_ready(m.prog.inner, d, from);
let use_lead: bool = !use_inner && !matches!(m.prog.lead, LeadSkip::None);
let min_b: u64 = if use_inner {
inner_min_before(m.prog.inner)
} else {
0
};
let mut inner_hit: Option<u64> = None;
let mut cur: u64 = from;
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
let need: bool = match inner_hit {
None => true,
Some(nh) => nh < min_b || cur > nh - min_b,
};
if need {
let (floor, hit) = inner_next_window(&m.prog, &m.alphabet, d, cur);
if hit >= d.len() as u64 {
return None;
}
inner_hit = Some(hit);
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
if match_prev_ill(m, d, lo) {
*bail = Some(lo);
return None;
}
match str_fwd_longest(m, d, lo, if tries == 0 {
u64::MAX
} else {
256
}) {
FwdStep::Overflow | FwdStep::Bail(_) => return fwd_slow_or_bail(m, d, lo, inner_hit, bail),
FwdStep::Match(hi) => return Some(Span { lo, hi }),
FwdStep::NoMatch => {},
}
cur = lo + match_utf8(d, lo).max(1);
}
fwd_slow_or_bail(m, d, cur, inner_hit, bail)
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
bytes_search_slow_inner(m, d, from, None)
}

pub(crate) fn bytes_search_slow_inner(m: &Matcher, d: &[u8], from: u64, first_hit: Option<u64>) -> Option<Span> {
assert!(matches!(first_hit, None) || (!m.anchored && m.prog.min_bytes > 0 && !matches!(m.prog.inner, InnerSkip::None)));
if from > d.len() as u64 || (m.anchored && from > 0) {
return None;
}
let states = m.accepts.len() as u64;
let mut live = vec![LiveStart { state: 0, lo: 0 }; states as usize];
let mut seen: Vec<u64> = vec![0; states as usize];
let mut inner_hit: Option<u64> = first_hit;
bytes_search_slow_with(m, d, from, 1, &mut live, &mut seen, false, [0u8; 32], 0, &[], &mut inner_hit)
}

/// Re-queries `inner_next_window` outside `bytes_search_slow_window` so hoisted `u8x32` nibble masks do not spill.
pub(crate) fn bytes_search_slow_with(m: &Matcher, d: &[u8], from: u64, seen_base: u64, live: &mut Vec<LiveStart>, seen: &mut Vec<u64>, use_nib: bool, nib_lo: [u8; 32], wb: u8, first128: &[u32], inner_hit: &mut Option<u64>) -> Option<Span> {
assert!(matches!(*inner_hit, None) || (!m.anchored && m.prog.min_bytes > 0 && !matches!(m.prog.inner, InnerSkip::None)));
if from > d.len() as u64 || (m.anchored && from > 0) {
return None;
}
let mut cur: u64 = from;
if matches!(*inner_hit, None) {
return bytes_search_slow_window(m, d, &mut cur, d.len() as u64, seen_base, live, seen, use_nib, nib_lo, wb, first128);
}
let min_b: u64 = inner_min_before(m.prog.inner);
while cur <= d.len() as u64 {
let mut inner_lim: u64 = if let Some(nh) = *inner_hit {
inner_scan_lim(nh, min_b, d.len() as u64)
} else {
d.len() as u64
};
if cur >= inner_lim {
if cur >= d.len() as u64 {
return None;
}
let (floor, h2) = inner_next_window(&m.prog, &m.alphabet, d, cur);
if h2 >= d.len() as u64 {
return None;
}
*inner_hit = Some(h2);
inner_lim = inner_scan_lim(h2, min_b, d.len() as u64);
if floor > cur {
cur = floor;
if d.len() as u64 - cur < m.prog.min_bytes {
return None;
}
}
}
let res: Option<Span> = bytes_search_slow_window(m, d, &mut cur, inner_lim, seen_base, live, seen, use_nib, nib_lo, wb, first128);
if matches!(res, Some(_)) || cur >= d.len() as u64 {
return res;
}
}
None
}

/// `first128` is ignored when `!use_ft` (len != 128); when `use_ft`, holds pre-shifted tagged state-1 transitions for ASCII `0..128`.
pub(crate) fn bytes_search_slow_window(m: &Matcher, d: &[u8], cur: &mut u64, inner_lim: u64, seen_base: u64, live: &mut Vec<LiveStart>, seen: &mut Vec<u64>, use_nib: bool, nib_lo: [u8; 32], wb: u8, first128: &[u32]) -> Option<Span> {
assert!(*cur <= d.len() as u64 && inner_lim <= d.len() as u64);
let from: u64 = *cur;
*cur = d.len() as u64;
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
let stop: u64 = if from < d.len() as u64 {
inner_lim.max(from.wrapping_add(1))
} else {
d.len() as u64
};
let nib_end: u64 = if use_nib && d.len() >= 32 {
inner_lim.min((d.len() as u64).wrapping_sub(31))
} else {
0
};
let mut at = from;
while at < d.len() as u64 {
if !idle_ok && matches!(hit, None) && count == 0 && at >= stop {
*cur = at;
return None;
}
if idle_ok && matches!(hit, None) && count == 0 {
while at < nib_end {
let v: U8x32 = U8x32::load(d, at as usize);
let pm: u32 = (!((lv.swizzle(v & m0f) & hv.swizzle(v >> sh4)) | (v & wbv)).eq(z)).bitmask();
if pm != 0 {
at = at.wrapping_add((pm as u64).trailing_zeros() as u64);
break;
}
at = at.wrapping_add(32);
}
if at >= stop {
if at >= d.len() as u64 {
break;
}
*cur = at;
return None;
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
prev_w = m.word_uni && match_prev_word_bytes(m, d, at);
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
let mut inner_hit: Option<u64> = None;
let mut init_at: u64 = 0;
if use_inner {
let (floor, hit) = inner_next_window(&m.prog, &m.alphabet, d, 0);
if hit >= d.len() as u64 {
return;
}
inner_hit = Some(hit);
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
let start: u64 = if bs {
at
} else {
align_utf8_ceil(d, at)
};
if (d.len() as u64).wrapping_sub(start) < m.prog.min_bytes {
break;
}
let fsl = if use_f128 {
&first128[..128]
} else {
&first128[..0]
};
let res = bytes_search_slow_with(m, d, start, seen_base, &mut live, &mut seen, use_nib, nib_lo, wb, fsl, &mut inner_hit);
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
