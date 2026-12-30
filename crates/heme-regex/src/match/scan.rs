//! `pkg/regex/match/scan.blood`.
use crate::*;

/// Whether DFA state `st` accepts immediately before an ill-formed UTF-8 byte.
#[inline]
pub(crate) fn inv_allows(inv: &Vec<u64>, st: u64) -> bool {
let w: u64 = st >> 6;
w < inv.len() as u64 && ((inv[w as usize] >> (st & 63)) & 1) != 0
}

/// Whether `m` accepts an empty match at an interior continuation byte of a `width`-byte scalar.
#[inline(always)]
pub(crate) fn accepts_interior_byte(m: &Matcher, width: u64) -> bool {
m.prog.byte_empty_wb && width > 1 && inv_allows(&m.inv, 1)
}

/// Outcome of one unanchored flat-DFA transition step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnStep {
Cont,
Matched(u64),
Dead,
Bail(u64),
}

/// Outcome of a cold non-ASCII step in an unanchored flat-DFA scanner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnWideStep {
Cont { s: u64, i: u64, win_lo: u64 },
Matched(u64),
Dead,
Bail,
}

#[inline(always)]
pub(crate) fn un_direct_ok(dtrans: &[u16], accepts: &[u64], dmask: u64, amask: u64, min_accepts: u64) -> bool {
dtrans.len() >= 512 && (dtrans.len() as u64) <= DIRECT_MAX_ENTRIES && accepts.len() as u64 >= min_accepts && (dtrans.len() as u64 & dmask) == 0 && (accepts.len() as u64 & amask) == 0
}

#[inline(always)]
pub(crate) fn un_compact_ok(trans: &[u32], accepts: &[u64], tmask: u64, amask: u64) -> bool {
!trans.is_empty() && accepts.len() >= 2 && (trans.len() as u64 & tmask) == 0 && (accepts.len() as u64 & amask) == 0
}

#[inline(always)]
pub(crate) fn un_bad_table(is_bool: bool) -> FwdStep {
if is_bool {
FwdStep::NoMatch
} else {
FwdStep::Overflow
}
}

#[inline(always)]
pub(crate) fn un_start_word(m: &Matcher, accepts: &[u64], shift: u32, start: u32) -> u32 {
if m.word_mask != 0 && accepts.len() > 2 {
2u32.wrapping_shl(shift) & STATE_MASK
} else {
start
}
}

#[inline(always)]
pub(crate) fn un_init_compact(m: &Matcher, d: &[u8], pos: u64, start: u32, start_w: u32) -> u32 {
if start_w != start && pos > 0 && match_prev_word_bytes(m, d, pos) {
start_w
} else {
start
}
}

#[inline(always)]
pub(crate) fn un_init_direct(m: &Matcher, d: &[u8], pos: u64, two_starts: bool) -> u64 {
if two_starts && pos > 0 && match_prev_word_bytes(m, d, pos) {
2
} else {
1
}
}

#[inline(always)]
pub(crate) fn un_jump_compact(m: &Matcher, d: &[u8], hit: u64, start: u32, start_w: u32, s: &mut u32, i: &mut u64, win_lo: &mut u64) -> bool {
*i = hit;
*win_lo = hit;
if start_w != start {
if match_prev_ill(m, d, hit) {
return true;
}
*s = if match_prev_word_bytes(m, d, hit) {
start_w
} else {
start
};
}
false
}

#[inline(always)]
pub(crate) fn un_jump_direct(m: &Matcher, d: &[u8], hit: u64, two_starts: bool, s: &mut u64, i: &mut u64, win_lo: &mut u64) -> bool {
*i = hit;
*win_lo = hit;
if two_starts {
if match_prev_ill(m, d, hit) {
return true;
}
*s = if match_prev_word_bytes(m, d, hit) {
512
} else {
256
};
}
false
}

#[inline(always)]
pub(crate) fn un_eof_accepts(m: &Matcher, accepts: &[u64], state_idx: u64, amask: u64) -> bool {
(accepts[(state_idx & amask) as usize] & (1u64 << (m.stride & 63))) != 0
}

#[inline(always)]
pub(crate) fn un_eof_step(m: &Matcher, accepts: &[u64], state_idx: u64, amask: u64, win_lo: u64, is_bool: bool) -> FwdStep {
if is_bool && un_eof_accepts(m, accepts, state_idx, amask) {
FwdStep::Match(win_lo)
} else {
FwdStep::NoMatch
}
}

/// 16B scalar lead-in followed by 64B AVX2 `skip_range` for `SkipKind.Range` scanners.
#[inline(always)]
pub(crate) fn un_range_hit(d: &[u8], i: u64, lo: u8, span: u8) -> u64 {
let mut p: u64 = i.wrapping_add(1);
if (d.len() as u64).wrapping_sub(p) >= 32 {
let pm: u32 = (U8x32::load(d, p as usize) - U8x32::splat(lo)).le(U8x32::splat(span)).bitmask();
if pm != 0 {
return p.wrapping_add((pm as u64).trailing_zeros() as u64);
}
return skip_range(d, p.wrapping_add(32), lo, span);
}
while p < d.len() as u64 && d[p as usize].wrapping_sub(lo) > span {
p = p.wrapping_add(1);
}
p
}

#[inline(always)]
pub(crate) fn un_lead_exact_hit(d: &[u8], i: u64, lit: &[u8], o1: u64, c1: u8, o2: u64, c2: u8) -> u64 {
assert!(i <= d.len() as u64 && lit.len() >= 2 && o1 < lit.len() as u64 && o2 < lit.len() as u64);
let rem: u64 = (d.len() as u64).wrapping_sub(i);
if rem < lit.len() as u64 {
d.len() as u64
} else if d[i.wrapping_add(o1) as usize] == c1 && d[i.wrapping_add(o2) as usize] == c2 && lead_exact_eq(d, i, lit) {
i
} else if rem.wrapping_sub(lit.len() as u64) >= 64 {
find_exact_rare_simd(d, i.wrapping_add(1), lit, o1, c1, o2, c2)
} else {
lead_exact_hit(d, i.wrapping_add(1), lit, lit[0], lit[1], lit[(lit.len() as u64).wrapping_sub(1) as usize])
}
}

#[cold]
pub(crate) fn match_un_direct_wide_ill(m: &Matcher, d: &[u8], i: u64, two_starts: bool, accepts: &[u64]) -> UnWideStep {
if m.has_uni_nwb {
return UnWideStep::Bail;
}
let ni: u64 = i.wrapping_add(1);
let pw: bool = m.word_uni && match_prev_word_bytes(m, d, ni);
let ridx: u64 = if pw && two_starts {
2
} else {
1
};
let acc: u64 = accepts[(ridx & (accepts.len() as u64).wrapping_sub(1)) as usize];
if acc != 0 && match_accept(m, acc, ridx, true, d, ni) {
return UnWideStep::Matched(ni);
}
UnWideStep::Cont { s: ridx << 8u64, i: ni, win_lo: ni }
}

/// Step one or more consecutive non-ASCII scalars in the direct unanchored DFA.
/// Stops before an ill-formed byte when `cur > i` so callers keep `i + 1` exact on unit `.Bail`,
/// and yields on idle when an inner or skip prefilter is active.
pub(crate) fn match_un_direct_wide(m: &Matcher, d: &[u8], i: u64, s_idx: u64, win_lo: u64, two_starts: bool, accepts: &[u64]) -> UnWideStep {
let trans = &m.un.trans[..m.un.trans.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
if trans.is_empty() || (trans.len() as u64 & tmask) != 0 {
return UnWideStep::Dead;
}
let pages = &m.alphabet.pages[..m.alphabet.pages.len()];
let cells = &m.alphabet.cells[..m.alphabet.cells.len()];
let shift: u64 = (m.un.shift as u32 & 31) as u64;
let idle_row: u64 = u64::wrapping_shl((if two_starts {
2
} else {
1
}), shift as u32);
let mut s_row: u64 = s_idx.wrapping_shl(shift as u32);
let mut cur: u64 = i;
let mut cur_win: u64 = win_lo;
loop {
let dec: Decoded = rt::bytes::decode_utf8_at(d, cur).unwrap_or_else(|_| Decoded { c: rt::text::Char(0), len: 0 });
let mut width: u64 = dec.len;
let mut cls: u64 = 0;
if width != 0 {
let cp: u32 = dec.c;
cls = match_wide_cls(pages, cells, cp as u64);
} else {
let ws: WideStep = match_wide_step_cold(m, d, cur);
if ws.width == 0 {
if cur == i {
return match_un_direct_wide_ill(m, d, i, two_starts, accepts);
}
break;
}
width = ws.width;
cls = ws.cls;
}
let we: u32 = trans[(s_row.wrapping_add(cls) & tmask) as usize];
if we == 0 {
return if accepts_interior_byte(m, width) {
UnWideStep::Matched(cur.wrapping_add(1))
} else {
UnWideStep::Dead
};
}
let ns_row: u64 = (we & STATE_MASK) as u64;
if accepts_interior_byte(m, width) {
return UnWideStep::Matched(if ns_row <= idle_row {
cur.wrapping_add(1)
} else {
cur_win
});
}
let ni: u64 = cur.wrapping_add(width);
let nw: u64 = if ns_row <= idle_row {
ni
} else {
cur_win
};
if we >= PURE_MATCH_BIT {
if (we & PURE_MATCH_BIT) != 0 {
return UnWideStep::Matched(nw);
}
let nidx: u64 = ns_row.wrapping_shr(shift as u32);
if match_accept(m, accepts[(nidx & (accepts.len() as u64).wrapping_sub(1)) as usize], nidx, true, d, ni) {
return UnWideStep::Matched(nw);
}
}
s_row = ns_row;
cur = ni;
cur_win = nw;
if cur >= d.len() as u64 || d[cur as usize] < 128 {
break;
}
if s_row <= idle_row && (!matches!(m.inner, InnerSkip::None) || !matches!(m.skip, SkipKind::None)) {
break;
}
}
UnWideStep::Cont { s: s_row.wrapping_shr(shift as u32) << 8u64, i: cur, win_lo: cur_win }
}

#[cold]
pub(crate) fn match_un_wide(m: &Matcher, d: &[u8], i: u64, s: u32, win_lo: u64, start: u32, start_w: u32, shift: u32, trans: &[u32], tmask: u64, accepts: &[u64], amask: u64, track_win: bool) -> UnWideStep {
let ws: WideStep = match_wide_step(m, d, i);
if ws.width == 0 {
if m.has_uni_nwb {
return UnWideStep::Bail;
}
let pw: bool = m.word_uni && match_prev_word_bytes(m, d, i.wrapping_add(1));
let rst: u32 = if pw {
start_w
} else {
start
};
let ridx: u64 = if pw && accepts.len() > 2 {
2
} else {
1
};
let ni: u64 = i.wrapping_add(1);
if accepts[ridx as usize] != 0 && match_accept(m, accepts[ridx as usize], ridx, true, d, ni) {
return UnWideStep::Matched(ni);
}
return UnWideStep::Cont { s: rst as u64, i: ni, win_lo: ni };
}
let e: u32 = trans[((s as u64).wrapping_add(ws.cls) & tmask) as usize];
let interior = accepts_interior_byte(m, ws.width);
if e == 0 {
return if interior {
UnWideStep::Matched(i.wrapping_add(1))
} else {
UnWideStep::Dead
};
}
let ns: u32 = e & STATE_MASK;
if interior {
return UnWideStep::Matched(if !track_win || ns <= start_w {
i.wrapping_add(1)
} else {
win_lo
});
}
let ni: u64 = i.wrapping_add(ws.width);
let nw: u64 = if track_win && ns <= start_w {
ni
} else {
win_lo
};
let idx: u64 = ns.wrapping_shr(shift) as u64;
if e >= PURE_MATCH_BIT && ((e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(idx & amask) as usize], idx, true, d, ni)) {
return UnWideStep::Matched(nw);
}
UnWideStep::Cont { s: ns as u64, i: ni, win_lo: nw }
}

#[inline(always)]
pub(crate) fn match_un_direct_step(m: &Matcher, d: &[u8], dtrans: &[u16], dmask: u64, accepts: &[u64], amask: u64, idle_lim: u64, two_starts: bool, track_win: bool, s: &mut u64, i: &mut u64, win_lo: &mut u64) -> UnStep {
assert!(*i < d.len() as u64);
let e: u32 = dtrans[((*s).wrapping_add(d[*i as usize] as u64) & dmask) as usize] as u32;
if e < DPURE_MATCH_BIT {
*s = e as u64;
*i = (*i).wrapping_add(1);
if track_win && *s <= idle_lim {
*win_lo = *i;
}
return UnStep::Cont;
}
if e >= DDEAD_U32 {
if e == DDEAD_U32 {
return UnStep::Dead;
}
return match match_un_direct_wide(m, d, *i, *s >> 8u64, *win_lo, two_starts, accepts) {
UnWideStep::Matched(pos) => UnStep::Matched(pos),
UnWideStep::Dead => UnStep::Dead,
UnWideStep::Bail => UnStep::Bail((*i).wrapping_add(1)),
UnWideStep::Cont { s: ns, i: ni, win_lo: nw } => {
*s = ns;
*i = ni;
if track_win {
*win_lo = nw;
}
UnStep::Cont
},
};
}
*s = (e & DSTATE_MASK) as u64;
*i = (*i).wrapping_add(1);
if track_win && *s <= idle_lim {
*win_lo = *i;
}
let idx: u64 = *s >> 8u64;
if (e & DPURE_MATCH_BIT) != 0 || match_accept(m, accepts[(idx & amask) as usize], idx, true, d, *i) {
return UnStep::Matched(*win_lo);
}
UnStep::Cont
}

#[inline(always)]
pub(crate) fn match_un_compact_step(m: &Matcher, d: &[u8], trans: &[u32], tmask: u64, accepts: &[u64], amask: u64, shift: u32, start: u32, start_w: u32, track_win: bool, s: &mut u32, i: &mut u64, win_lo: &mut u64) -> UnStep {
assert!(*i < d.len() as u64);
let b: u8 = d[*i as usize];
if b < 128 {
let e: u32 = trans[((*s as u64).wrapping_add(m.alphabet.ascii[b as u64 as usize] as u64) & tmask) as usize];
if e == 0 {
return UnStep::Dead;
}
if e < PURE_MATCH_BIT {
*s = e;
*i = (*i).wrapping_add(1);
if track_win && *s <= start_w {
*win_lo = *i;
}
return UnStep::Cont;
}
*s = e & STATE_MASK;
*i = (*i).wrapping_add(1);
if track_win && *s <= start_w {
*win_lo = *i;
}
let idx: u64 = (*s).wrapping_shr(shift) as u64;
if (e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(idx & amask) as usize], idx, true, d, *i) {
return UnStep::Matched(*win_lo);
}
return UnStep::Cont;
}
match match_un_wide(m, d, *i, *s, *win_lo, start, start_w, shift, trans, tmask, accepts, amask, track_win) {
UnWideStep::Matched(pos) => UnStep::Matched(pos),
UnWideStep::Dead => UnStep::Dead,
UnWideStep::Bail => UnStep::Bail((*i).wrapping_add(1)),
UnWideStep::Cont { s: ns, i: ni, win_lo: nw } => {
*s = ns as u32;
*i = ni;
*win_lo = nw;
UnStep::Cont
},
}
}

/// Latest position `win_lo` where `m.un` held idle state before its first valid UTF-8 accept in
/// `d[from..]`, `.NoMatch` on miss, `.Bail(pos)` on a broken left edge, or `.Overflow`.
pub(crate) fn str_un_window(m: &Matcher, d: &[u8], from: u64) -> FwdStep {
if from > d.len() as u64 {
return FwdStep::NoMatch;
}
if match_prev_ill(m, d, from) {
return FwdStep::Bail(from);
}
if let Some(td) = &m.prog.teddy {
return match_un_teddy(m, td, d, from, false);
}
if inner_ready(m.inner, d, from) {
let (floor, hit) = inner_next_window(&m.prog, &m.alphabet, d, from);
if hit >= d.len() as u64 {
return FwdStep::NoMatch;
}
if match_prev_ill(m, d, floor) {
return FwdStep::Bail(floor);
}
return if m.un.direct.len() >= 512 {
match_un_inner_seeded_direct(m, d, floor, hit, false)
} else {
match_un_inner_seeded(m, d, floor, hit, false)
};
}
if !matches!(m.lead, LeadSkip::None) {
return match_un_lead(m, d, from, false);
}
if !matches!(m.skip, SkipKind::None) {
return match_un_skip(m, d, from, false);
}
if m.un.direct.len() >= 512 {
return if m.word_mask == 0 || m.un.accepts.len() <= 2 {
match_un_plain_direct_win1(m, d, from)
} else {
match_un_plain_direct_win2(m, d, from)
};
}
match_un_plain(m, d, from, false)
}

/// Zero-allocation leftmost-longest search using the flat DFAs, falling back to `bytes_search_slow`.
pub(crate) fn search_fast(m: &Matcher, d: &[u8], from: u64) -> Option<Span> {
if from > d.len() as u64 {
return None;
}
if m.anchored {
return match str_fwd_longest(m, d, 0, u64::MAX) {
FwdStep::NoMatch => None,
FwdStep::Overflow | FwdStep::Bail(_) => bytes_search_slow(m, d, 0),
FwdStep::Match(hi) => Some(Span { lo: 0, hi }),
};
}
match m.lead {
LeadSkip::Exact { full: true, o1, c1, o2, c2 } => {
let lit = m.prog.lead_lit.as_bytes();
let hit: u64 = if lit.len() >= 2 && d.len() as u64 - from >= 128 && o1 < lit.len() as u64 && o2 < lit.len() as u64 {
find_exact_rare_simd(d, from, lit, o1, c1, o2, c2)
} else {
rt::bytes::find(d, from, d.len() as u64, lit)
};
return if hit < d.len() as u64 {
Some(Span { lo: hit, hi: hit + lit.len() as u64 })
} else {
None
};
},
LeadSkip::Fold { full: true, o1, c1, m1, o2, c2, m2, fmask } => {
let hit: u64 = lead_fold_next(d, from, m.prog.lead_lit.as_bytes(), o1, c1, m1, o2, c2, m2, fmask);
return if hit < d.len() as u64 {
Some(Span { lo: hit, hi: hit + m.prog.lead_lit.len() as u64 })
} else {
None
};
},
_ => {},
}
let empty_ck: &[u64] = &[];
let mut saw_dead: bool = false;
search_fast_cached(m, d, from, empty_ck, DEAD_CK_MIN_SHIFT, &mut saw_dead)
}

/// Resolve the leftmost-longest match starting at or after a `str_un_window` floor `win_lo`.
#[inline]
pub(crate) fn search_from_window(m: &Matcher, d: &[u8], win_lo: u64) -> Option<Span> {
let empty_ck: &[u64] = &[];
let mut saw_dead: bool = false;
let mut bail: Option<u64> = None;
let res: Option<Span> = search_fast_extend(m, d, win_lo, empty_ck, DEAD_CK_MIN_SHIFT, &mut saw_dead, &mut bail);
if let Some(pos) = bail {
pike_search_raw(m, d, pos)
} else {
res
}
}

/// Like `search_fast` for unanchored flat-DFA `find_all`, pruning repeated long dead forward
/// tails via a caller-owned stack checkpoint slice `dead_ck`.
pub(crate) fn search_fast_cached(m: &Matcher, d: &[u8], from: u64, dead_ck: &[u64], ck_shift: u32, saw_dead: &mut bool) -> Option<Span> {
if from > d.len() as u64 {
return None;
}
let win_lo: u64 = match str_un_window(m, d, from) {
FwdStep::NoMatch => return None,
FwdStep::Overflow => return if m.has_uni_nwb {
pike_search_raw(m, d, from)
} else {
bytes_search_slow(m, d, from)
},
FwdStep::Bail(pos) => return search_uni_nwb_cold(m, d, pos, dead_ck, ck_shift, saw_dead),
FwdStep::Match(pos) => pos,
};
let mut bail: Option<u64> = None;
let res: Option<Span> = search_fast_extend(m, d, win_lo, dead_ck, ck_shift, saw_dead, &mut bail);
if let Some(pos) = bail {
pike_search_raw(m, d, pos)
} else {
res
}
}

/// Extend a verified `str_un_window` floor `win_lo` (`!match_prev_ill(m, d, win_lo)`), updating
/// `saw_dead` only on a DFA `.Match` with a long dead tail and setting `bail` for `has_uni_nwb`.
pub(crate) fn search_fast_extend(m: &Matcher, d: &[u8], win_lo: u64, dead_ck: &[u64], ck_shift: u32, saw_dead: &mut bool, bail: &mut Option<u64>) -> Option<Span> {
let mut lo: u64 = win_lo;
let mut tries: u64 = 0;
while lo <= d.len() as u64 {
if tries >= 16 {
return fwd_slow_or_bail(m, d, win_lo, None, bail);
}
tries = tries + 1;
// The first candidate gets one full forward pass; later retries stay bounded pre-accept.
let budget: u64 = if tries == 1 {
u64::MAX
} else {
64
};
let step: FwdStep = if d.len() as u64 - lo >= DEAD_CK_TRIGGER {
str_fwd_longest_cached(m, d, lo, budget, dead_ck, ck_shift, saw_dead)
} else {
str_fwd_longest(m, d, lo, budget)
};
match step {
FwdStep::Overflow | FwdStep::Bail(_) => return fwd_slow_or_bail(m, d, win_lo, None, bail),
FwdStep::Match(hi) => return Some(Span { lo, hi }),
FwdStep::NoMatch => {},
}
if lo >= d.len() as u64 {
break;
}
let w: u64 = if m.prog.byte_empty_wb {
1
} else {
match_utf8(d, lo)
};
lo = lo + (if w == 0 {
1
} else {
w
});
}
None
}

/// Earliest offset `>= at` where an idle `m.fwd` scan may restart, using the same sound
/// prefilter precedence as `search_forward_only` and the PikeVM (Teddy, inner anchor, lead
/// literal, idle skip byte). `(has_hit, next_hit)` carries the inner-anchor watermark so a
/// long line of idle bytes after one hit does not re-scan to the anchor from every position.
#[inline]
pub(crate) fn fwd64_prefilter(m: &Matcher, d: &[u8], at: u64, use_inner: bool, use_lead: bool, use_skip: bool, min_b: u64, has_hit: &mut bool, next_hit: &mut u64) -> u64 {
assert!(at <= d.len() as u64);
if let Some(td) = &m.prog.teddy {
return td.find_candidate_at(d, at);
}
if use_inner {
if !*has_hit || at.wrapping_add(min_b) > *next_hit {
let (floor, hit) = inner_next_window(&m.prog, &m.alphabet, d, at);
if hit >= d.len() as u64 {
return d.len() as u64;
}
*has_hit = true;
*next_hit = hit;
return floor;
}
return at;
}
if use_lead {
return lead_next(m.prog.lead, m.prog.lead_lit.as_bytes(), d, at);
}
if use_skip && at < d.len() as u64 && !skip_hits_byte(m.prog.skip, d[at as usize]) {
return skip_next(m.prog.skip, d, at.wrapping_add(1));
}
at
}

/// Zero-allocation bitmask simulation over `m.fwd` when `states <= 64` and `m.un` overflowed
/// (e.g. `[a-z_][a-z0-9_]{12,}`): avoids per-match heap buffers and skips idle bytes with the
/// same SIMD prefilters as the fast path. The two 64-slot arrays are declared only after an
/// initial prefilter jump so a no-match call pays no 1 KiB initialization.
pub(crate) fn bytes_search_fwd64_bail(m: &Matcher, d: &[u8], from: u64, bail: &mut Option<u64>) -> Option<Span> {
if from > d.len() as u64 {
return None;
}
let trans = &m.fwd.trans[..m.fwd.trans.len()];
let accepts = &m.fwd.accepts[..m.fwd.accepts.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
let states: u64 = m.accepts.len() as u64;
if trans.is_empty() || accepts.len() < 2 || states > 64 || (trans.len() as u64 & tmask) != 0 || (accepts.len() as u64 & amask) != 0 {
return fwd_slow_or_bail(m, d, from, None, bail);
}
let shift: u32 = m.fwd.shift as u32 & 31;
let has_wb: bool = m.word_start != 1;
let init1_acc: u64 = accepts[1];
let idle_acc_ok: bool = init1_acc == 0 && (!has_wb || accepts[(m.word_start & amask) as usize] == 0);
let use_inner: bool = !m.anchored && inner_ready(m.prog.inner, d, from);
let use_lead: bool = !m.anchored && !use_inner && !matches!(m.prog.lead, LeadSkip::None);
let use_skip: bool = !m.anchored && !use_inner && !use_lead && !matches!(m.prog.skip, SkipKind::None);
let has_teddy: bool = matches!(m.prog.teddy, Some(_));
let can_jump: bool = !m.anchored && idle_acc_ok && (use_inner || use_lead || use_skip || has_teddy);
let min_b: u64 = inner_min_before(m.prog.inner);
let mut has_hit: bool = false;
let mut next_hit: u64 = 0;
let mut at: u64 = from;
if can_jump {
let j: u64 = fwd64_prefilter(m, d, at, use_inner, use_lead, use_skip, min_b, &mut has_hit, &mut next_hit);
if j >= d.len() as u64 {
return None;
}
if j > at {
at = j;
}
}
if !m.anchored && match_prev_ill(m, d, at) {
*bail = Some(at);
return None;
}
let mut live: [u64; 64] = [0u64; 64];
let mut next: [u64; 64] = [0u64; 64];
let mut live_mask: u64 = 0;
let mut hit: Option<Span> = None;
let mut best: u64 = u64::MAX;
let mut prev_w: bool = m.word_start != 1 && match_prev_word_bytes(m, d, at);
let mut first_pass: bool = true;
while at < d.len() as u64 {
if can_jump && live_mask == 0 && !first_pass {
let jump: u64 = fwd64_prefilter(m, d, at, use_inner, use_lead, use_skip, min_b, &mut has_hit, &mut next_hit);
if jump >= d.len() as u64 {
return hit;
}
if jump > at {
at = jump;
if match_prev_ill(m, d, at) {
*bail = Some(at);
return None;
}
prev_w = has_wb && match_prev_word_bytes(m, d, at);
}
}
first_pass = false;
let b: u8 = d[at as usize];
let mut width: u64 = 1;
let mut cls: u64 = 0;
if b < 128 {
cls = m.alphabet.ascii[b as u64 as usize] as u64;
// Fast idle skip: no live thread, no empty match here, and init state goes dead.
if live_mask == 0 && !has_wb && idle_acc_ok && !m.anchored {
let row1: u64 = 1u64.wrapping_shl(shift as u64 as u32);
let e0: u32 = trans[(row1.wrapping_add(cls) & tmask) as usize];
if e0 == 0 {
at = at.wrapping_add(1);
continue;
}
let to0: u64 = (e0 & STATE_MASK).wrapping_shr(shift) as u64 & 63;
let stop0: u64 = at.wrapping_add(1);
if e0 >= PURE_MATCH_BIT && ((e0 & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(to0 & amask) as usize], to0, false, d, stop0)) {
hit = better(hit, Span { lo: at, hi: stop0 });
if at < best {
best = at;
}
}
live[to0 as usize] = at;
live_mask = 1u64.wrapping_shl(to0 as u32);
at = stop0;
continue;
}
} else {
let ws: WideStep = match_wide_step(m, d, at);
width = ws.width;
cls = ws.cls;
}
let init: u64 = if prev_w {
m.word_start
} else {
1
};
let fresh: bool = at == from || !m.anchored;
if width == 0 {
if fresh && inv_allows(&m.inv, init) {
hit = better(hit, Span { lo: at, hi: at });
if at < best {
best = at;
}
}
if m.anchored || best != u64::MAX {
return hit;
}
if m.has_uni_nwb {
*bail = Some(at.wrapping_add(1));
return None;
}
live_mask = 0;
prev_w = m.word_uni && match_prev_word_bytes(m, d, at.wrapping_add(1));
at = at.wrapping_add(1);
continue;
}
if fresh && (accepts[(init & amask) as usize] & (1u64 << (cls & 63))) != 0 {
hit = better(hit, Span { lo: at, hi: at });
if at < best {
best = at;
}
}
let mut next_mask: u64 = 0;
let mut lm: u64 = live_mask;
while lm != 0 {
let st: u64 = lm.trailing_zeros() as u64;
lm = lm & lm.wrapping_sub(1);
let lo: u64 = live[st as usize];
let e: u32 = trans[(st.wrapping_shl(shift as u64 as u32).wrapping_add(cls) & tmask) as usize];
if e != 0 {
let to: u64 = (e & STATE_MASK).wrapping_shr(shift) as u64 & 63;
let bit: u64 = 1u64.wrapping_shl(to as u32);
if (next_mask & bit) == 0 {
next[to as usize] = lo;
next_mask = next_mask | bit;
} else if lo < next[to as usize] {
next[to as usize] = lo;
}
}
}
if fresh {
let e: u32 = trans[(init.wrapping_shl(shift as u64 as u32).wrapping_add(cls) & tmask) as usize];
if e != 0 {
let to: u64 = (e & STATE_MASK).wrapping_shr(shift) as u64 & 63;
let bit: u64 = 1u64.wrapping_shl(to as u32);
if (next_mask & bit) == 0 {
next[to as usize] = at;
next_mask = next_mask | bit;
} else if at < next[to as usize] {
next[to as usize] = at;
}
}
}
let stop: u64 = at.wrapping_add(width);
let mut low: u64 = u64::MAX;
let mut nm: u64 = next_mask;
while nm != 0 {
let st: u64 = nm.trailing_zeros() as u64;
nm = nm & nm.wrapping_sub(1);
let lo: u64 = next[st as usize];
live[st as usize] = lo;
if lo < low {
low = lo;
}
let acc: u64 = accepts[(st & amask) as usize];
if acc != 0 && match_accept(m, acc, st, false, d, stop) {
hit = better(hit, Span { lo, hi: stop });
if lo < best {
best = lo;
}
}
}
if accepts_interior_byte(m, width) && at.wrapping_add(1) < best {
let mid = at.wrapping_add(1);
hit = better(hit, Span { lo: mid, hi: mid });
best = mid;
}
live_mask = next_mask;
prev_w = has_wb && (m.word_mask.wrapping_shr(cls as u32) & 1) != 0;
if low > best {
return hit;
}
at = stop;
}
if !m.anchored || (from == 0 && d.is_empty()) {
let init_eof: u64 = if prev_w {
m.word_start
} else {
1
};
if (accepts[(init_eof & amask) as usize] & (1u64 << (m.stride & 63))) != 0 {
hit = better(hit, Span { lo: d.len() as u64, hi: d.len() as u64 });
}
}
hit
}

#[inline]
pub(crate) fn candidate_mask64(data: &[u8], at: u64, b: u8, fold: bool) -> u64 {
assert!(at <= data.len() as u64 && (data.len() as u64).wrapping_sub(at) >= 64);
if fold {
rt::bytes::mask64(data, at, b) | rt::bytes::mask64(data, at, b.wrapping_sub(32))
} else {
rt::bytes::mask64(data, at, b)
}
}

impl Matcher {
/// Earliest byte offset in `from..to` that can belong to a match, using the same sound Teddy
/// and AST prefilters as the DFA. Any match starting inside `from..to` whose required byte sits
/// at or past `to` spans `to - 1`, so required-byte prefilters scan to `data.len` and report
/// `hit` when inside `from..to` or `to - 1` when at or past `to`; every match starting inside
/// `from..to` is answered below `to`, at or before one of its own bytes. The answer may be a false positive,
/// never a false negative. Line-oriented callers can verify only the records owning these candidates.
pub fn next_candidate(&self, data: &[u8], from: u64, to: u64) -> u64 {
assert!(from <= to && to <= data.len() as u64);
if from >= to {
return to;
}
if let Some(ac) = &self.wide {
return ac_next_candidate(ac, self, data, from, to);
}
if let Some(td) = &self.prog.teddy {
let hit: u64 = td.find_candidate_at(data, from);
return if hit < to {
hit
} else {
to
};
}
match self.prefilter {
Prefilter::None => from,
Prefilter::Byte { anchor, .. } => {
// The required byte sits at least `min_before` bytes inside the match and may sit at
// or past `to`, so scan to `data.len`: no hit proves no match starts in `from..to`.
if anchor.min_before > (data.len() as u64).wrapping_sub(from) {
return to;
}
let lo: u64 = from.wrapping_add(anchor.min_before);
let hit: u64 = if anchor.fold {
rt::bytes::find_byte2(data, lo, data.len() as u64, anchor.b, anchor.b.wrapping_sub(32))
} else {
rt::bytes::find_byte(data, lo, data.len() as u64, anchor.b)
};
if hit >= data.len() as u64 {
return to;
}
if hit < to {
hit
} else {
to.wrapping_sub(1)
}
},
Prefilter::Pair { first, b2, fold2, gap, .. } => {
// Either partner may sit at or past `to` for a match starting inside `from..to`, so
// scan to `data.len` with `gap < data.len - at`.
if first.min_before > (data.len() as u64).wrapping_sub(from) {
return to;
}
let mut at: u64 = from.wrapping_add(first.min_before);
while gap < (data.len() as u64).wrapping_sub(at) {
if (data.len() as u64).wrapping_sub(at).wrapping_sub(gap) >= 64 {
let hits: u64 = candidate_mask64(data, at, first.b, first.fold) & candidate_mask64(data, at.wrapping_add(gap), b2, fold2);
if hits != 0 {
let hit: u64 = at.wrapping_add(hits.trailing_zeros() as u64);
return if hit < to {
hit
} else {
to.wrapping_sub(1)
};
}
at = at.wrapping_add(64);
} else {
let b1: u8 = data[at as usize];
let c2: u8 = data[at.wrapping_add(gap) as usize];
let ok1: bool = if first.fold {
(b1 | 32) == first.b
} else {
b1 == first.b
};
let ok2: bool = if fold2 {
(c2 | 32) == b2
} else {
c2 == b2
};
if ok1 && ok2 {
return if at < to {
at
} else {
to.wrapping_sub(1)
};
}
at = at.wrapping_add(1);
}
}
to
},
}
}
}
