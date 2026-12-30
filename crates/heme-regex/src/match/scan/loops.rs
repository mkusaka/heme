//! `pkg/regex/match/scan/loops.blood`.
use crate::*;

/// Start index of the idle-checking tail inside a haystack of `len` bytes for a pattern needing at
/// least `min_bytes` bytes. The tail is empty when `min_bytes <= 1` (EOF acceptance is handled
/// separately); from this index onward only an in-flight match can finish, and by
/// [[match_unanchored]]'s invariant an idle start state holds no partial match.
#[inline(always)]
pub(crate) fn un_tail_stop(len: u64, min_bytes: u64) -> u64 {
assert!(min_bytes <= len);
if min_bytes > 1 {
len.wrapping_sub(min_bytes).wrapping_add(1)
} else {
len
}
}

/// Outcome of `un_eof_prepare` before running an unanchored EOF-only membership scan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EofPrep {
Scan(u64),
Miss,
Bail(u64),
}

/// Reject EOF-only scans that are too short or whose final ASCII byte cannot enter an accepting
/// state, and jump `from` to the UTF-8-aligned bounded tail when `m.eof_anchor` is `Bounded`.
#[cold]
pub(crate) fn un_eof_prepare(m: &Matcher, d: &[u8], from: u64) -> EofPrep {
if from > d.len() as u64 || (d.len() as u64).wrapping_sub(from) < m.prog.min_bytes {
return EofPrep::Miss;
}
let (max_bytes, last_mask) = match m.eof_anchor {
EofAnchor::Absent => return EofPrep::Scan(from),
EofAnchor::Unbounded(last_mask) => (u64::MAX, last_mask),
EofAnchor::Bounded { max_bytes, last_mask } => (max_bytes, last_mask),
};
if d.len() as u64 > from {
let lb: u8 = d[(d.len() as u64).wrapping_sub(1) as usize];
if lb < 128 && ((last_mask >> (m.alphabet.ascii[lb as u64 as usize] as u64 & 63)) & 1) == 0 {
return EofPrep::Miss;
}
}
if max_bytes < (d.len() as u64).wrapping_sub(from) {
let raw_tail: u64 = (d.len() as u64).wrapping_sub(max_bytes);
// Scalar DFAs (no `raw_bytes`, no `byte_empty_wb`) never start mid-scalar, even in `byte_mode`.
let tail: u64 = align_utf8_ceil(d, raw_tail);
if (d.len() as u64).wrapping_sub(tail) < m.prog.min_bytes {
return EofPrep::Miss;
}
if tail > from && match_prev_ill(m, d, tail) {
return EofPrep::Bail(tail);
}
return EofPrep::Scan(tail);
}
EofPrep::Scan(from)
}

#[inline]
pub(crate) fn match_un_plain_direct_bool_step(m: &Matcher, d: &[u8], from: u64) -> FwdStep {
if matches!(m.eof_anchor, EofAnchor::Absent) {
return match_un_plain_direct_bool_from(m, d, from);
}
match un_eof_prepare(m, d, from) {
EofPrep::Scan(start) => match_un_plain_direct_bool_from(m, d, start),
EofPrep::Miss => FwdStep::NoMatch,
EofPrep::Bail(pos) => FwdStep::Bail(pos),
}
}

pub(crate) fn match_un_plain_direct_bool_from(m: &Matcher, d: &[u8], from: u64) -> FwdStep {
let dtrans = &m.un.direct[..m.un.direct.len()];
let accepts = &m.un.accepts[..m.un.accepts.len()];
let dmask: u64 = (dtrans.len() as u64).wrapping_sub(1);
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
if !un_direct_ok(dtrans, accepts, dmask, amask, 2) {
return FwdStep::NoMatch;
}
let min_bytes: u64 = m.prog.min_bytes;
if from > d.len() as u64 || (d.len() as u64).wrapping_sub(from) < min_bytes {
return FwdStep::NoMatch;
}
let two_starts: bool = m.word_mask != 0 && accepts.len() > 2;
let init: u64 = un_init_direct(m, d, from, two_starts);
if accepts[(init & amask) as usize] != 0 && match_accept(m, accepts[(init & amask) as usize], init, true, d, from) {
return FwdStep::Match(from);
}
let idle_lim: u64 = if two_starts {
512
} else {
256
};
let stop: u64 = un_tail_stop(d.len() as u64, min_bytes);
// Slice once so the unrolled loop needs no per-byte `i < d.len()` check. On the first special
// transition (match, dead, conditional accept, or wide UTF-8) or trailing < 4 bytes, fall
// straight through to the flat scalar loop over full `d` so multi-byte scalars starting before
// `stop` can decode past it and break-heavy inputs (such as `$` or dense non-ASCII) neither
// re-probe speculatively nor incur nested-loop register spills.
let head = &d[..stop as usize];
let mut s: u64 = init << 8u64;
let mut i: u64 = from;
let mut win_lo: u64 = from;
if i < head.len() as u64 && head[i as usize] < 128 {
while (head.len() as u64).wrapping_sub(i) >= 4 {
let e0: u32 = dtrans[(s.wrapping_add(head[i as usize] as u64) & dmask) as usize] as u32;
let e1: u32 = dtrans[((e0 as u64).wrapping_add(head[i.wrapping_add(1) as usize] as u64) & dmask) as usize] as u32;
let e2: u32 = dtrans[((e1 as u64).wrapping_add(head[i.wrapping_add(2) as usize] as u64) & dmask) as usize] as u32;
let e3: u32 = dtrans[((e2 as u64).wrapping_add(head[i.wrapping_add(3) as usize] as u64) & dmask) as usize] as u32;
if (e0 | e1 | e2 | e3) >= DPURE_MATCH_BIT {
break;
}
s = e3 as u64;
i = i.wrapping_add(4);
}
}
while i < stop {
match match_un_direct_step(m, d, dtrans, dmask, accepts, amask, idle_lim, two_starts, false, &mut s, &mut i, &mut win_lo) {
UnStep::Cont => {},
UnStep::Matched(_) => return FwdStep::Match(from),
UnStep::Dead => return FwdStep::NoMatch,
UnStep::Bail(pos) => return FwdStep::Bail(pos),
}
}
while i < d.len() as u64 {
if s <= idle_lim {
return FwdStep::NoMatch;
}
match match_un_direct_step(m, d, dtrans, dmask, accepts, amask, idle_lim, two_starts, false, &mut s, &mut i, &mut win_lo) {
UnStep::Cont => {},
UnStep::Matched(_) => return FwdStep::Match(from),
UnStep::Dead => return FwdStep::NoMatch,
UnStep::Bail(pos) => return FwdStep::Bail(pos),
}
}
un_eof_step(m, accepts, s >> 8u64, amask, from, true)
}

#[inline(always)]
pub(crate) fn match_un_plain_direct_win(m: &Matcher, d: &[u8], from: u64, two_starts: bool) -> FwdStep {
let dtrans = &m.un.direct[..m.un.direct.len()];
let accepts = &m.un.accepts[..m.un.accepts.len()];
let dmask: u64 = (dtrans.len() as u64).wrapping_sub(1);
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
let min_accepts: u64 = if two_starts {
3
} else {
2
};
if !un_direct_ok(dtrans, accepts, dmask, amask, min_accepts) {
return FwdStep::Overflow;
}
let init: u64 = un_init_direct(m, d, from, two_starts);
if accepts[(init & amask) as usize] != 0 && match_accept(m, accepts[(init & amask) as usize], init, true, d, from) {
return FwdStep::Match(from);
}
let idle_lim: u64 = if two_starts {
512
} else {
256
};
let mut s: u64 = init << 8u64;
let mut win_lo: u64 = from;
let mut i: u64 = from;
while i < d.len() as u64 {
match match_un_direct_step(m, d, dtrans, dmask, accepts, amask, idle_lim, two_starts, true, &mut s, &mut i, &mut win_lo) {
UnStep::Cont => {},
UnStep::Matched(pos) => return FwdStep::Match(pos),
UnStep::Dead => return FwdStep::NoMatch,
UnStep::Bail(pos) => return FwdStep::Bail(pos),
}
}
un_eof_step(m, accepts, s >> 8u64, amask, win_lo, true)
}

pub(crate) fn match_un_plain_direct_win1(m: &Matcher, d: &[u8], from: u64) -> FwdStep {
match_un_plain_direct_win(m, d, from, false)
}

pub(crate) fn match_un_plain_direct_win2(m: &Matcher, d: &[u8], from: u64) -> FwdStep {
match_un_plain_direct_win(m, d, from, true)
}

/// Anchored flat-DFA membership test (compact frame keeps `trans`/`tmask` in hardware registers).
pub(crate) fn match_run_anchored(m: &Matcher, d: &[u8]) -> bool {
let trans = &m.fwd.trans[..m.fwd.trans.len()];
let accepts = &m.fwd.accepts[..m.fwd.accepts.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
if trans.is_empty() || accepts.len() < 2 || (trans.len() as u64 & tmask) != 0 || (accepts.len() as u64 & amask) != 0 {
return false;
}
if accepts[1] != 0 && match_accept(m, accepts[1], 1, false, d, 0) {
return true;
}
let dtrans = &m.fwd.direct[..m.fwd.direct.len()];
let dmask: u64 = (dtrans.len() as u64).wrapping_sub(1);
if dtrans.len() >= 512 && (dtrans.len() as u64) <= DIRECT_MAX_ENTRIES && (dtrans.len() as u64 & dmask) == 0 {
let mut ds: u64 = 256;
let mut di: u64 = 0;
while di < d.len() as u64 {
let e: u32 = dtrans[(ds.wrapping_add(d[di as usize] as u64) & dmask) as usize] as u32;
if e < DPURE_MATCH_BIT {
ds = e as u64;
di = di.wrapping_add(1);
continue;
}
if e >= DDEAD_U32 {
if e == DDEAD_U32 {
return false;
}
let wr: FwdWideRes = match_fwd_direct_wide(m, d, di, ds >> 8u64);
if wr.e == 0 {
return false;
}
ds = wr.st;
di = wr.i;
if wr.e >= PURE_MATCH_BIT && ((wr.e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[((ds >> 8u64) & amask) as usize], ds >> 8u64, false, d, di)) {
return true;
}
continue;
}
ds = (e & DSTATE_MASK) as u64;
di = di.wrapping_add(1);
if (e & DPURE_MATCH_BIT) != 0 || match_accept(m, accepts[((ds >> 8u64) & amask) as usize], ds >> 8u64, false, d, di) {
return true;
}
}
return (accepts[((ds >> 8u64) & amask) as usize] & (1u64 << (m.stride & 63))) != 0;
}
let shift: u32 = m.fwd.shift as u32 & 31;
let mut s: u32 = 1u32.wrapping_shl(shift) & STATE_MASK;
let mut i: u64 = 0;
while i < d.len() as u64 {
let b: u8 = d[i as usize];
if b < 128 {
let e: u32 = trans[((s as u64).wrapping_add(m.alphabet.ascii[b as u64 as usize] as u64) & tmask) as usize];
if e == 0 {
return false;
}
if e < PURE_MATCH_BIT {
s = e;
i = i.wrapping_add(1);
continue;
}
s = e & STATE_MASK;
if (e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(s.wrapping_shr(shift) as u64 & amask) as usize], s.wrapping_shr(shift) as u64, false, d, i.wrapping_add(1)) {
return true;
}
i = i.wrapping_add(1);
} else {
let ws: WideStep = match_wide_step(m, d, i);
if ws.width == 0 {
return false;
}
let e: u32 = trans[((s as u64).wrapping_add(ws.cls) & tmask) as usize];
if e == 0 {
return false;
}
s = e & STATE_MASK;
if e >= PURE_MATCH_BIT && ((e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(s.wrapping_shr(shift) as u64 & amask) as usize], s.wrapping_shr(shift) as u64, false, d, i.wrapping_add(ws.width))) {
return true;
}
i = i.wrapping_add(ws.width);
}
}
(accepts[(s.wrapping_shr(shift) as u64 & amask) as usize] & (1u64 << (m.stride & 63))) != 0
}

/// Unanchored flat-DFA membership test dispatching to compact 4-arg loops (zero register spills,
/// local `tmask`/`amask` lets LLVM eliminate every inner-loop bounds check).
pub(crate) fn match_run_unanchored(m: &Matcher, d: &[u8], raw_from: u64) -> bool {
if let Some(td) = &m.prog.teddy {
return matches!(match_un_teddy(m, td, d, raw_from, true), FwdStep::Match(_));
}
let from: u64 = if matches!(m.eof_anchor, EofAnchor::Absent) {
raw_from
} else {
// Sole caller (`is_match_bytes_at`) handles `has_uni_nwb` first, so `.Bail` is unreachable.
let EofPrep::Scan(start) = un_eof_prepare(m, d, raw_from) else {
return false;
};
start
};
if inner_ready(m.inner, d, from) {
let (floor, hit) = inner_next_window(&m.prog, &m.alphabet, d, from);
if hit >= d.len() as u64 {
return false;
}
let step: FwdStep = if m.un.direct.len() >= 512 {
match_un_inner_seeded_direct(m, d, floor, hit, true)
} else {
match_un_inner_seeded(m, d, floor, hit, true)
};
return matches!(step, FwdStep::Match(_));
}
if matches!(m.lead, LeadSkip::Exact { .. }) && m.word_mask == 0 && !m.ill_prev_word && !m.word_uni && m.prog.lead_lit.len() >= 2 {
return match_un_lead_exact_bool(m, d, from);
}
if !matches!(m.lead, LeadSkip::None) {
return matches!(match_un_lead(m, d, from, true), FwdStep::Match(_));
}
if !matches!(m.skip, SkipKind::None) {
return matches!(match_un_skip(m, d, from, true), FwdStep::Match(_));
}
if m.un.direct.len() >= 512 {
return matches!(match_un_plain_direct_bool_from(m, d, from), FwdStep::Match(_));
}
matches!(match_un_plain(m, d, from, true), FwdStep::Match(_))
}

/// Plain unanchored flat-DFA loop (no prefilter). Local `tmask`/`amask` proves zero bounds checks.
pub(crate) fn match_un_plain(m: &Matcher, d: &[u8], from: u64, is_bool: bool) -> FwdStep {
if m.un.direct.len() >= 512 {
if is_bool {
return match_un_plain_direct_bool_step(m, d, from);
}
if m.word_mask == 0 || m.un.accepts.len() <= 2 {
return match_un_plain_direct_win1(m, d, from);
}
return match_un_plain_direct_win2(m, d, from);
}
let trans = &m.un.trans[..m.un.trans.len()];
let accepts = &m.un.accepts[..m.un.accepts.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
if !un_compact_ok(trans, accepts, tmask, amask) {
return un_bad_table(is_bool);
}
let min_bytes: u64 = m.prog.min_bytes;
if is_bool && (from > d.len() as u64 || (d.len() as u64).wrapping_sub(from) < min_bytes) {
return FwdStep::NoMatch;
}
let shift: u32 = m.un.shift as u32 & 31;
let start: u32 = 1u32.wrapping_shl(shift) & STATE_MASK;
let start_w: u32 = un_start_word(m, accepts, shift, start);
let init: u64 = if start_w != start && from > 0 && match_prev_word_bytes(m, d, from) {
2
} else {
1
};
if accepts[(init & amask) as usize] != 0 && match_accept(m, accepts[(init & amask) as usize], init, true, d, from) {
return FwdStep::Match(from);
}
let mut s: u32 = if init == 2 {
start_w
} else {
start
};
let mut i: u64 = from;
let mut win_lo: u64 = from;
if is_bool {
let stop: u64 = un_tail_stop(d.len() as u64, min_bytes);
while i < stop {
match match_un_compact_step(m, d, trans, tmask, accepts, amask, shift, start, start_w, false, &mut s, &mut i, &mut win_lo) {
UnStep::Cont => {},
UnStep::Matched(_) => return FwdStep::Match(from),
UnStep::Dead => return FwdStep::NoMatch,
UnStep::Bail(pos) => return FwdStep::Bail(pos),
}
}
while i < d.len() as u64 {
if s <= start_w {
return FwdStep::NoMatch;
}
match match_un_compact_step(m, d, trans, tmask, accepts, amask, shift, start, start_w, false, &mut s, &mut i, &mut win_lo) {
UnStep::Cont => {},
UnStep::Matched(_) => return FwdStep::Match(from),
UnStep::Dead => return FwdStep::NoMatch,
UnStep::Bail(pos) => return FwdStep::Bail(pos),
}
}
return un_eof_step(m, accepts, s.wrapping_shr(shift) as u64, amask, from, true);
}
while i < d.len() as u64 {
match match_un_compact_step(m, d, trans, tmask, accepts, amask, shift, start, start_w, true, &mut s, &mut i, &mut win_lo) {
UnStep::Cont => {},
UnStep::Matched(pos) => return FwdStep::Match(pos),
UnStep::Dead => return FwdStep::NoMatch,
UnStep::Bail(pos) => return FwdStep::Bail(pos),
}
}
FwdStep::NoMatch
}

/// Unanchored flat-DFA scan for `SkipKind.Range` (zero per-byte enum dispatch; 16B scalar lead-in
/// stays at ~1 cyc/B on dense ranges like `a..o` while jumping to 64B AVX2 `skip_range` on sparse runs).
pub(crate) fn match_un_range_direct(m: &Matcher, d: &[u8], from: u64, lo: u8, span: u8, is_bool: bool) -> FwdStep {
let dtrans = &m.un.direct[..m.un.direct.len()];
let accepts = &m.un.accepts[..m.un.accepts.len()];
let dmask: u64 = (dtrans.len() as u64).wrapping_sub(1);
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
if !un_direct_ok(dtrans, accepts, dmask, amask, 2) {
return un_bad_table(is_bool);
}
let two_starts: bool = m.word_mask != 0 && accepts.len() > 2;
let start_w: u64 = if two_starts {
512
} else {
256
};
let mut s: u64 = un_init_direct(m, d, from, two_starts) << 8u64;
let mut win_lo: u64 = from;
let mut i: u64 = from;
let track_win: bool = !is_bool;
while i < d.len() as u64 {
if s <= start_w && d[i as usize].wrapping_sub(lo) > span {
let hit: u64 = un_range_hit(d, i, lo, span);
if hit >= d.len() as u64 {
return FwdStep::NoMatch;
}
if un_jump_direct(m, d, hit, two_starts, &mut s, &mut i, &mut win_lo) {
return FwdStep::Bail(hit);
}
}
match match_un_direct_step(m, d, dtrans, dmask, accepts, amask, start_w, two_starts, track_win, &mut s, &mut i, &mut win_lo) {
UnStep::Cont => {},
UnStep::Matched(pos) => return FwdStep::Match(pos),
UnStep::Dead => return FwdStep::NoMatch,
UnStep::Bail(pos) => return FwdStep::Bail(pos),
}
}
un_eof_step(m, accepts, s >> 8u64, amask, win_lo, true)
}

pub(crate) fn match_un_range(m: &Matcher, d: &[u8], from: u64, lo: u8, span: u8, is_bool: bool) -> FwdStep {
if m.un.direct.len() >= 512 {
return match_un_range_direct(m, d, from, lo, span, is_bool);
}
let trans = &m.un.trans[..m.un.trans.len()];
let accepts = &m.un.accepts[..m.un.accepts.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
if !un_compact_ok(trans, accepts, tmask, amask) {
return un_bad_table(is_bool);
}
let shift: u32 = m.un.shift as u32 & 31;
let start: u32 = 1u32.wrapping_shl(shift) & STATE_MASK;
let start_w: u32 = un_start_word(m, accepts, shift, start);
let mut s: u32 = un_init_compact(m, d, from, start, start_w);
let mut win_lo: u64 = from;
let mut i: u64 = from;
let track_win: bool = !is_bool;
while i < d.len() as u64 {
if s <= start_w && d[i as usize].wrapping_sub(lo) > span {
let hit: u64 = un_range_hit(d, i, lo, span);
if hit >= d.len() as u64 {
return FwdStep::NoMatch;
}
if un_jump_compact(m, d, hit, start, start_w, &mut s, &mut i, &mut win_lo) {
return FwdStep::Bail(hit);
}
}
match match_un_compact_step(m, d, trans, tmask, accepts, amask, shift, start, start_w, track_win, &mut s, &mut i, &mut win_lo) {
UnStep::Cont => {},
UnStep::Matched(pos) => return FwdStep::Match(pos),
UnStep::Dead => return FwdStep::NoMatch,
UnStep::Bail(pos) => return FwdStep::Bail(pos),
}
}
un_eof_step(m, accepts, s.wrapping_shr(shift) as u64, amask, win_lo, is_bool)
}

/// Unanchored flat-DFA scan accelerated by `m.skip` (`Byte`/`Byte2`/`Byte3`/`Fold2`/`Fold3`/`Range`).
pub(crate) fn match_un_skip(m: &Matcher, d: &[u8], from: u64, is_bool: bool) -> FwdStep {
if let SkipKind::Range { lo, span } = m.skip {
if m.un.direct.len() >= 512 {
return match_un_range_direct(m, d, from, lo, span, is_bool);
}
return match_un_range(m, d, from, lo, span, is_bool);
}
let trans = &m.un.trans[..m.un.trans.len()];
let accepts = &m.un.accepts[..m.un.accepts.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
if !un_compact_ok(trans, accepts, tmask, amask) {
return un_bad_table(is_bool);
}
let shift: u32 = m.un.shift as u32 & 31;
let start: u32 = 1u32.wrapping_shl(shift) & STATE_MASK;
let start_w: u32 = un_start_word(m, accepts, shift, start);
let mut is_single: bool = false;
let mut is_fold: bool = false;
let mut ka: u8 = 0;
let mut kb: u8 = 0;
let mut kc: u8 = 0;
match m.skip {
SkipKind::Byte(b) => {
is_single = true;
ka = b;
kb = b;
kc = b;
},
SkipKind::Byte2 { a, b } => {
ka = a;
kb = b;
kc = b;
},
SkipKind::Byte3 { a, b, c } => {
ka = a;
kb = b;
kc = c;
},
SkipKind::Fold2 { a, b } => {
is_fold = true;
ka = a;
kb = b;
kc = b;
},
SkipKind::Fold3 { a, b, c } => {
is_fold = true;
ka = a;
kb = b;
kc = c;
},
_ => {},
}
let fmask: u8 = if is_fold {
32
} else {
0
};
let mut s: u32 = un_init_compact(m, d, from, start, start_w);
let mut win_lo: u64 = from;
let mut i: u64 = from;
let track_win: bool = !is_bool;
while i < d.len() as u64 {
if s <= start_w {
let v: u8 = d[i as usize] | fmask;
if v != ka && v != kb && v != kc {
let hit: u64 = if is_single {
rt::bytes::find_byte(d, i.wrapping_add(1), d.len() as u64, ka)
} else if is_fold {
skip_fold3(d, i.wrapping_add(1), ka, kb, kc)
} else {
rt::bytes::find_byte3(d, i.wrapping_add(1), d.len() as u64, ka, kb, kc)
};
if hit >= d.len() as u64 {
return FwdStep::NoMatch;
}
if un_jump_compact(m, d, hit, start, start_w, &mut s, &mut i, &mut win_lo) {
return FwdStep::Bail(hit);
}
}
}
match match_un_compact_step(m, d, trans, tmask, accepts, amask, shift, start, start_w, track_win, &mut s, &mut i, &mut win_lo) {
UnStep::Cont => {},
UnStep::Matched(pos) => return FwdStep::Match(pos),
UnStep::Dead => return FwdStep::NoMatch,
UnStep::Bail(pos) => return FwdStep::Bail(pos),
}
}
un_eof_step(m, accepts, s.wrapping_shr(shift) as u64, amask, win_lo, is_bool)
}

/// Unanchored flat-DFA scan accelerated by multi-literal SIMD `Teddy` prefilter.
pub(crate) fn match_un_teddy(m: &Matcher, td: &Teddy, d: &[u8], raw_from: u64, is_bool: bool) -> FwdStep {
let trans = &m.un.trans[..m.un.trans.len()];
let accepts = &m.un.accepts[..m.un.accepts.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
if !un_compact_ok(trans, accepts, tmask, amask) {
return un_bad_table(is_bool);
}
let from: u64 = if matches!(m.eof_anchor, EofAnchor::Absent) {
raw_from
} else {
match un_eof_prepare(m, d, raw_from) {
EofPrep::Scan(start) => start,
EofPrep::Miss => return FwdStep::NoMatch,
EofPrep::Bail(pos) => return FwdStep::Bail(pos),
}
};
let shift: u32 = m.un.shift as u32 & 31;
let start: u32 = 1u32.wrapping_shl(shift) & STATE_MASK;
let start_w: u32 = un_start_word(m, accepts, shift, start);
let mut s: u32 = un_init_compact(m, d, from, start, start_w);
let mut win_lo: u64 = from;
let mut i: u64 = from;
let track_win: bool = !is_bool;
while i < d.len() as u64 {
if s <= start_w {
let hit: u64 = td.find_candidate_at(d, i);
if hit >= d.len() as u64 {
return FwdStep::NoMatch;
}
if hit > i && un_jump_compact(m, d, hit, start, start_w, &mut s, &mut i, &mut win_lo) {
return FwdStep::Bail(hit);
}
}
match match_un_compact_step(m, d, trans, tmask, accepts, amask, shift, start, start_w, track_win, &mut s, &mut i, &mut win_lo) {
UnStep::Cont => {},
UnStep::Matched(pos) => return FwdStep::Match(pos),
UnStep::Dead => return FwdStep::NoMatch,
UnStep::Bail(pos) => return FwdStep::Bail(pos),
}
}
un_eof_step(m, accepts, s.wrapping_shr(shift) as u64, amask, win_lo, is_bool)
}

/// Teddy prefix-prefiltered forward-DFA search used when `m.un` overflowed while `m.fwd` built,
/// with a strict linear-time work budget falling back to `bytes_search_fwd64_bail` / `bytes_search_slow`.
pub(crate) fn search_teddy_fwd(m: &Matcher, td: &Teddy, d: &[u8], from: u64, bail: &mut Option<u64>) -> Option<Span> {
let mut at: u64 = from;
let mut failed: u64 = 0;
while at < d.len() as u64 {
let lo: u64 = td.find_candidate_at(d, at);
if lo >= d.len() as u64 {
return None;
}
if match_prev_ill(m, d, lo) {
*bail = Some(lo);
return None;
}
match str_fwd_longest(m, d, lo, if failed == 0 {
u64::MAX
} else {
64
}) {
FwdStep::Overflow | FwdStep::Bail(_) => return fwd_fallback_or_bail(m, d, lo, bail),
FwdStep::Match(hi) => return Some(Span { lo, hi }),
FwdStep::NoMatch => {},
}
failed = failed.wrapping_add(1);
if failed >= 32 && failed.wrapping_mul(64) > lo.wrapping_sub(from).wrapping_add(64) {
return fwd_fallback_or_bail(m, d, lo, bail);
}
let w: u64 = match_utf8(d, lo);
at = lo.wrapping_add((if w == 0 {
1
} else {
w
}));
}
None
}

/// Next candidate `>= i` for exact `lit` (`lit.len >= 2`); skips `find` on hits and `<= 64`B tails.
#[inline]
pub(crate) fn lead_exact_hit(d: &[u8], i: u64, lit: &[u8], b0: u8, b1: u8, blast: u8) -> u64 {
assert!(i <= d.len() as u64 && lit.len() >= 2);
let rem: u64 = (d.len() as u64).wrapping_sub(i);
let loff: u64 = (lit.len() as u64).wrapping_sub(1);
if rem < lit.len() as u64 {
return d.len() as u64;
}
if d[i as usize] == b0 && d[i.wrapping_add(1) as usize] == b1 && d[i.wrapping_add(loff) as usize] == blast {
return i;
}
if rem == lit.len() as u64 {
return d.len() as u64;
}
if rem <= 64 {
let lim: u64 = (d.len() as u64).wrapping_sub(loff);
let mut p: u64 = i.wrapping_add(1);
let mut misses: u64 = 0;
while p < lim {
let hit: u64 = rt::bytes::find_byte(d, p, lim, b0);
if hit >= lim {
return d.len() as u64;
}
if d[hit.wrapping_add(1) as usize] == b1 && d[hit.wrapping_add(loff) as usize] == blast {
return hit;
}
misses = misses.wrapping_add(1);
p = hit.wrapping_add(1);
if misses >= 2 {
return rt::bytes::find(d, p, d.len() as u64, lit);
}
}
return d.len() as u64;
}
rt::bytes::find(d, i.wrapping_add(1), d.len() as u64, lit)
}

/// Bool-only exact-lead unanchored ASCII DFA scan without word-boundary transitions.
pub(crate) fn match_un_lead_exact_bool(m: &Matcher, d: &[u8], from: u64) -> bool {
let lit = m.prog.lead_lit.as_bytes();
if from > d.len() as u64 || lit.len() < 2 || (d.len() as u64).wrapping_sub(from) < lit.len() as u64 {
return false;
}
let trans = &m.un.trans[..m.un.trans.len()];
let accepts = &m.un.accepts[..m.un.accepts.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
if !un_compact_ok(trans, accepts, tmask, amask) {
return false;
}
let shift: u32 = m.un.shift as u32 & 31;
let start: u32 = 1u32.wrapping_shl(shift) & STATE_MASK;
let mut o1: u64 = 0;
let mut c1: u8 = lit[0];
let mut o2: u64 = 1;
let mut c2: u8 = lit[1];
if let LeadSkip::Exact { o1: po1, c1: pc1, o2: po2, c2: pc2, .. } = m.lead {
if po1 < lit.len() as u64 && po2 < lit.len() as u64 {
o1 = po1;
c1 = pc1;
o2 = po2;
c2 = pc2;
}
}
let mut s: u32 = start;
let mut i: u64 = from;
let mut win: u64 = from;
while i < d.len() as u64 {
if s == start {
let hit: u64 = un_lead_exact_hit(d, i, lit, o1, c1, o2, c2);
if hit >= d.len() as u64 {
return false;
}
i = hit;
win = hit;
}
let b: u8 = d[i as usize];
if b >= 128 {
return matches!(match_un_lead(m, d, win, true), FwdStep::Match(_));
}
let e: u32 = trans[((s as u64).wrapping_add(m.alphabet.ascii[b as u64 as usize] as u64) & tmask) as usize];
if e == 0 {
return false;
}
if e < PURE_MATCH_BIT {
s = e;
i = i.wrapping_add(1);
continue;
}
s = e & STATE_MASK;
i = i.wrapping_add(1);
let idx: u64 = s.wrapping_shr(shift) as u64;
if (e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(idx & amask) as usize], idx, true, d, i) {
return true;
}
}
un_eof_accepts(m, accepts, s.wrapping_shr(shift) as u64, amask)
}

/// Unanchored flat-DFA scan accelerated by `Copy` `m.lead` + borrowed `m.prog.lead_lit` slice.
pub(crate) fn match_un_lead(m: &Matcher, d: &[u8], from: u64, is_bool: bool) -> FwdStep {
let trans = &m.un.trans[..m.un.trans.len()];
let accepts = &m.un.accepts[..m.un.accepts.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
if !un_compact_ok(trans, accepts, tmask, amask) {
return un_bad_table(is_bool);
}
let shift: u32 = m.un.shift as u32 & 31;
let start: u32 = 1u32.wrapping_shl(shift) & STATE_MASK;
let start_w: u32 = un_start_word(m, accepts, shift, start);
let lead: LeadSkip = m.lead;
let lit = m.prog.lead_lit.as_bytes();
let mut s: u32 = un_init_compact(m, d, from, start, start_w);
let mut win_lo: u64 = from;
let mut i: u64 = from;
let track_win: bool = !is_bool;
while i < d.len() as u64 {
if s <= start_w {
let hit: u64 = match lead {
LeadSkip::Exact { o1, c1, o2, c2, .. } => if lit.len() >= 2 && o1 < lit.len() as u64 && o2 < lit.len() as u64 {
un_lead_exact_hit(d, i, lit, o1, c1, o2, c2)
} else {
lead_next(lead, lit, d, i)
},
LeadSkip::Fold { o1, c1, m1, o2, c2, m2, .. } => if (d.len() as u64).wrapping_sub(i) < lit.len() as u64 {
d.len() as u64
} else if o1 < lit.len() as u64 && o2 < lit.len() as u64 {
if (d[i.wrapping_add(o1) as usize] | m1) == c1 && (d[i.wrapping_add(o2) as usize] | m2) == c2 {
i
} else {
lead_next(lead, lit, d, i.wrapping_add(1))
}
} else {
lead_next(lead, lit, d, i)
},
LeadSkip::Byte3 { a, b: b3, c } => if d[i as usize] == a || d[i as usize] == b3 || d[i as usize] == c {
i
} else {
rt::bytes::find_byte3(d, i.wrapping_add(1), d.len() as u64, a, b3, c)
},
LeadSkip::None => i,
};
if hit >= d.len() as u64 {
return FwdStep::NoMatch;
}
if hit > i && un_jump_compact(m, d, hit, start, start_w, &mut s, &mut i, &mut win_lo) {
return FwdStep::Bail(hit);
}
}
match match_un_compact_step(m, d, trans, tmask, accepts, amask, shift, start, start_w, track_win, &mut s, &mut i, &mut win_lo) {
UnStep::Cont => {},
UnStep::Matched(pos) => return FwdStep::Match(pos),
UnStep::Dead => return FwdStep::NoMatch,
UnStep::Bail(pos) => return FwdStep::Bail(pos),
}
}
un_eof_step(m, accepts, s.wrapping_shr(shift) as u64, amask, win_lo, is_bool)
}

/// Unanchored flat-DFA scan accelerated by `m.inner` starting at an already-located `first_hit`.
pub(crate) fn match_un_inner_seeded_direct(m: &Matcher, d: &[u8], from: u64, first_hit: u64, is_bool: bool) -> FwdStep {
let dtrans = &m.un.direct[..m.un.direct.len()];
let accepts = &m.un.accepts[..m.un.accepts.len()];
let dmask: u64 = (dtrans.len() as u64).wrapping_sub(1);
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
if !un_direct_ok(dtrans, accepts, dmask, amask, 2) {
return un_bad_table(is_bool);
}
let two_starts: bool = m.word_mask != 0 && accepts.len() > 2;
let start_w: u64 = if two_starts {
512
} else {
256
};
let min_b: u64 = inner_min_before(m.inner);
let mut s: u64 = un_init_direct(m, d, from, two_starts) << 8u64;
let mut win_lo: u64 = from;
let mut i: u64 = from;
if !is_bool {
let mut scan_lim: u64 = inner_scan_lim(first_hit, min_b, d.len() as u64);
while i < d.len() as u64 {
if s <= start_w && i >= scan_lim {
let (floor, hit) = inner_next_window(&m.prog, &m.alphabet, d, i);
if hit >= d.len() as u64 {
return FwdStep::NoMatch;
}
scan_lim = inner_scan_lim(hit, min_b, d.len() as u64);
if floor > i && un_jump_direct(m, d, floor, two_starts, &mut s, &mut i, &mut win_lo) {
return FwdStep::Bail(floor);
}
}
while i < d.len() as u64 {
let e: u32 = dtrans[(s.wrapping_add(d[i as usize] as u64) & dmask) as usize] as u32;
if e < DPURE_MATCH_BIT {
s = e as u64;
i = i.wrapping_add(1);
if s <= start_w {
win_lo = i;
if i >= scan_lim {
break;
}
}
continue;
}
match match_un_direct_step(m, d, dtrans, dmask, accepts, amask, start_w, two_starts, true, &mut s, &mut i, &mut win_lo) {
UnStep::Cont => if s <= start_w && i >= scan_lim {
break;
},
UnStep::Matched(pos) => return FwdStep::Match(pos),
UnStep::Dead => return FwdStep::NoMatch,
UnStep::Bail(pos) => return FwdStep::Bail(pos),
}
}
}
return un_eof_step(m, accepts, s >> 8u64, amask, win_lo, true);
}
let mut next_hit: u64 = first_hit;
let track_win: bool = !is_bool;
while i < d.len() as u64 {
if s <= start_w && i.wrapping_add(min_b) > next_hit {
let (floor, hit) = inner_next_window(&m.prog, &m.alphabet, d, i);
if hit >= d.len() as u64 {
return FwdStep::NoMatch;
}
next_hit = hit;
if floor > i && un_jump_direct(m, d, floor, two_starts, &mut s, &mut i, &mut win_lo) {
return FwdStep::Bail(floor);
}
}
match match_un_direct_step(m, d, dtrans, dmask, accepts, amask, start_w, two_starts, track_win, &mut s, &mut i, &mut win_lo) {
UnStep::Cont => {},
UnStep::Matched(pos) => return FwdStep::Match(pos),
UnStep::Dead => return FwdStep::NoMatch,
UnStep::Bail(pos) => return FwdStep::Bail(pos),
}
}
un_eof_step(m, accepts, s >> 8u64, amask, win_lo, is_bool)
}

pub(crate) fn match_un_inner_seeded(m: &Matcher, d: &[u8], from: u64, first_hit: u64, is_bool: bool) -> FwdStep {
if m.un.direct.len() >= 512 {
return match_un_inner_seeded_direct(m, d, from, first_hit, is_bool);
}
let trans = &m.un.trans[..m.un.trans.len()];
let accepts = &m.un.accepts[..m.un.accepts.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
if !un_compact_ok(trans, accepts, tmask, amask) {
return un_bad_table(is_bool);
}
let shift: u32 = m.un.shift as u32 & 31;
let start: u32 = 1u32.wrapping_shl(shift) & STATE_MASK;
let start_w: u32 = un_start_word(m, accepts, shift, start);
let min_b: u64 = inner_min_before(m.inner);
let mut s: u32 = un_init_compact(m, d, from, start, start_w);
let mut win_lo: u64 = from;
let mut i: u64 = from;
let mut next_hit: u64 = first_hit;
let track_win: bool = !is_bool;
while i < d.len() as u64 {
if s <= start_w && i.wrapping_add(min_b) > next_hit {
let (floor, hit) = inner_next_window(&m.prog, &m.alphabet, d, i);
if hit >= d.len() as u64 {
return FwdStep::NoMatch;
}
next_hit = hit;
if floor > i && un_jump_compact(m, d, floor, start, start_w, &mut s, &mut i, &mut win_lo) {
return FwdStep::Bail(floor);
}
}
match match_un_compact_step(m, d, trans, tmask, accepts, amask, shift, start, start_w, track_win, &mut s, &mut i, &mut win_lo) {
UnStep::Cont => {},
UnStep::Matched(pos) => return FwdStep::Match(pos),
UnStep::Dead => return FwdStep::NoMatch,
UnStep::Bail(pos) => return FwdStep::Bail(pos),
}
}
un_eof_step(m, accepts, s.wrapping_shr(shift) as u64, amask, win_lo, is_bool)
}
