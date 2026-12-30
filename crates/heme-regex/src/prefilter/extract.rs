//! `pkg/regex/prefilter/extract.blood`.
use crate::*;

pub(crate) fn mask_union(a: ByteMask, b: ByteMask) -> ByteMask {
ByteMask { lo: a.lo | b.lo, hi: a.hi | b.hi, wide: a.wide || b.wide }
}

/// Single-byte `ByteMask` (bytes `>= 128` set `wide` as a sound over-approximation without shifting by `>= 64`).
#[inline]
pub(crate) fn mask_from_byte(b: u8) -> ByteMask {
let bv: u64 = b as u64;
if bv >= 128 {
ByteMask { lo: 0, hi: 0, wide: true }
} else if bv < 64 {
ByteMask { lo: 1u64 << bv, hi: 0, wide: false }
} else {
ByteMask { lo: 0, hi: 1u64 << (bv - 64), wide: false }
}
}

/// Whether `b` is an ASCII word byte `[A-Za-z0-9_]`.
#[inline]
pub(crate) fn is_ascii_word_byte(b: u8) -> bool {
rt::text::is_ascii_alnum(b) || b == b'_'
}

/// Combine an adjacent node's edge mask `near` with the outer fallback `far`: when `near` is
/// always non-empty, `far` is shadowed; otherwise either can supply the boundary byte.
pub(crate) fn edge_combine(near: EdgeMask, far: EdgeMask) -> EdgeMask {
if near.ne {
near
} else {
EdgeMask { mask: mask_union(near.mask, far.mask), ne: far.ne }
}
}

#[inline(always)]
pub(crate) fn utf8_width(c: u64) -> u64 {
if c < 128 || c >= PAT_RAW_BASE {
1
} else if c < 2048 {
2
} else if c < 65536 {
3
} else {
4
}
}

/// Exact `[min, max]` byte-width bounds of one `Set` (accounting for 1-byte raw bytes `>= PAT_RAW_BASE`).
pub(crate) fn set_byte_bounds(s: &Set) -> ByteBounds {
set_byte_bounds_mode(s, false)
}

pub(crate) fn set_byte_bounds_mode(s: &Set, raw_ill: bool) -> ByteBounds {
let n: u64 = s.ranges.len() as u64;
if n == 0 {
return ByteBounds { min: 0, max: 0, dead: true };
}
let mut mn: u64 = 4;
let mut mx: u64 = 1;
let mut any: bool = false;
for i in 0..n {
let r: Chars = s.ranges[i as usize];
if r.lo < 128 || r.hi > PAT_RAW_BASE || (raw_ill && r.lo <= 0xdcff && r.hi > 0xdc80) {
mn = 1;
any = true;
}
if r.lo < PAT_SCALARS {
let slo: u64 = r.lo;
let shi: u64 = if r.hi <= PAT_SCALARS {
r.hi
} else {
PAT_SCALARS
};
if slo < shi {
if !raw_ill {
let wlo: u64 = utf8_width(slo);
let whi: u64 = utf8_width(shi - 1);
if wlo < mn {
mn = wlo;
}
if whi > mx {
mx = whi;
}
any = true;
} else {
if slo < 2048 && shi > 128 {
if 2 < mn {
mn = 2;
}
if 2 > mx {
mx = 2;
}
any = true;
}
if (slo < 55296 && shi > 2048) || (slo < 65536 && shi > 57344) {
if 3 < mn {
mn = 3;
}
if 3 > mx {
mx = 3;
}
any = true;
}
if shi > 65536 {
if 4 > mx {
mx = 4;
}
any = true;
}
}
}
}
}
if raw_ill && !any {
return ByteBounds { min: 0, max: 0, dead: true };
}
ByteBounds { min: mn, max: mx, dead: false }
}

pub(crate) fn set_to_mask(s: &Set) -> ByteMask {
let mut lo: u64 = 0;
let mut hi: u64 = 0;
let mut wide: bool = false;
for i in 0..s.ranges.len() as u64 {
let r: Chars = s.ranges[i as usize];
if r.hi > 128 {
wide = true;
}
let stop: u64 = if r.hi < 128 {
r.hi
} else {
128
};
let mut c: u64 = r.lo;
while c < stop {
if c < 64 {
lo = lo | (1u64 << c);
} else {
hi = hi | (1u64 << (c - 64));
}
c = c + 1;
}
}
ByteMask { lo, hi, wide }
}

pub(crate) fn pf_bounds(parts: &Vec<Part>, sets: &Vec<Set>, id: u64, depth: u64) -> ByteBounds {
pf_bounds_mode(parts, sets, id, depth, false)
}

pub(crate) fn pf_bounds_mode(parts: &Vec<Part>, sets: &Vec<Set>, id: u64, depth: u64, raw_ill: bool) -> ByteBounds {
if depth > PAT_DEPTH {
return ByteBounds { min: 0, max: u64::MAX, dead: false };
}
match &parts[id as usize] {
Part::Nothing | Part::AtStart | Part::AtEnd | Part::LineStart(_) | Part::LineEnd(_) | Part::StartSearch | Part::EndTextOptNl(..) | Part::ResetStart | Part::Look { .. } => ByteBounds { min: 0, max: 0, dead: false },
Part::Backref { .. } | Part::Grapheme => ByteBounds { min: 0, max: u64::MAX, dead: false },
Part::Atomic(body) => pf_bounds_mode(parts, sets, *body, depth + 1, raw_ill),
Part::Capture { body, .. } => pf_bounds_mode(parts, sets, *body, depth + 1, raw_ill),
Part::Not { set: _, unicode: _ } => ByteBounds { min: 0, max: 0, dead: false },
Part::WordBound { set: _, kind: _ } => ByteBounds { min: 0, max: 0, dead: false },
Part::Sym(set) => set_byte_bounds_mode(&sets[*set as usize], raw_ill),
Part::Series(kids) => {
let mut mn: u64 = 0;
let mut mx: u64 = 0;
let dead: bool = 'find_4: { for k in 0..kids.len() as u64 {
let b: ByteBounds = pf_bounds_mode(parts, sets, kids[k as usize], depth + 1, raw_ill);
if b.dead {
break 'find_4 true;
}
mn = pat_saturating_add(mn, b.min);
mx = if mx == u64::MAX || b.max == u64::MAX {
u64::MAX
} else {
pat_saturating_add(mx, b.max)
};
}
false
 };
ByteBounds { min: mn, max: mx, dead }
},
Part::Choice(kids) => {
if kids.is_empty() {
return ByteBounds { min: 0, max: 0, dead: false };
}
let mut mn: u64 = u64::MAX;
let mut mx: u64 = 0;
let mut any_live: bool = false;
for k in 0..kids.len() as u64 {
let b: ByteBounds = pf_bounds_mode(parts, sets, kids[k as usize], depth + 1, raw_ill);
if b.dead {
continue;
}
any_live = true;
if b.min < mn {
mn = b.min;
}
if b.max > mx {
mx = b.max;
}
}
if !any_live {
ByteBounds { min: 0, max: 0, dead: true }
} else {
ByteBounds { min: mn, max: mx, dead: false }
}
},
Part::Repeat { body, min, max, possessive: _, lazy: _ } => {
if *max == 0 {
return ByteBounds { min: 0, max: 0, dead: false };
}
let b: ByteBounds = pf_bounds_mode(parts, sets, *body, depth + 1, raw_ill);
if b.dead {
return if *min == 0 {
ByteBounds { min: 0, max: 0, dead: false }
} else {
ByteBounds { min: 0, max: 0, dead: true }
};
}
let mn: u64 = pat_saturating_mul(b.min, *min);
let mx: u64 = if *max == u64::MAX || b.max == u64::MAX {
if b.max == 0 {
0
} else {
u64::MAX
}
} else {
pat_saturating_mul(b.max, *max)
};
ByteBounds { min: mn, max: mx, dead: false }
},
}
}

/// First/Last bound consumed bytes for the regular planner. Start also incorporates
/// leading positive lookaheads. Tail bounds the predecessor of a PCRE required run.
#[derive(Clone, Copy, Debug)]
pub(crate) enum EdgeSide {
First,
Last,
Start,
Tail,
}

pub(crate) const EDGE_EMPTY: EdgeMask = EdgeMask { mask: MASK_EMPTY, ne: false };

pub(crate) const EDGE_UNKNOWN: EdgeMask = EdgeMask { mask: MASK_ANY, ne: false };

#[inline]
pub(crate) fn mask_intersect(a: ByteMask, b: ByteMask) -> ByteMask {
ByteMask { lo: a.lo & b.lo, hi: a.hi & b.hi, wide: a.wide && b.wide }
}

#[inline]
pub(crate) fn mask_is_empty(m: ByteMask) -> bool {
m.lo == 0 && m.hi == 0 && !m.wide
}

#[inline]
pub(crate) fn mask_is_any(m: ByteMask) -> bool {
m.lo == u64::MAX && m.hi == u64::MAX && m.wide
}

pub(crate) fn pf_edge(parts: &Vec<Part>, sets: &Vec<Set>, id: u64, side: EdgeSide, depth: u64) -> EdgeMask {
if depth >= PCRE_MAX_AST_DEPTH || (depth > PAT_DEPTH && matches!(side, EdgeSide::First | EdgeSide::Last)) {
return EDGE_UNKNOWN;
}
match &parts[id as usize] {
Part::Nothing | Part::AtStart | Part::AtEnd | Part::LineStart(_) | Part::LineEnd(_) | Part::StartSearch | Part::EndTextOptNl(..) | Part::Not { .. } | Part::WordBound { .. } | Part::ResetStart => EDGE_EMPTY,
Part::Capture { body, .. } | Part::Atomic(body) => pf_edge(parts, sets, *body, side, depth + 1),
Part::Look { kind, body } => if matches!(side, EdgeSide::Start) && matches!(*kind, PcreLookKind::PosAhead) {
pf_edge(parts, sets, *body, side, depth + 1)
} else {
EDGE_EMPTY
},
Part::Backref { .. } => EDGE_UNKNOWN,
Part::Grapheme => EdgeMask { mask: MASK_ANY, ne: true },
Part::Sym(set) => {
let s = &sets[*set as usize];
EdgeMask { mask: set_to_mask(s), ne: !s.ranges.is_empty() }
},
Part::Series(kids) => {
let mut acc = EDGE_EMPTY;
let mut required = EDGE_EMPTY;
let n = kids.len() as u64;
for step in 0..n {
let idx = if matches!(side, EdgeSide::Last | EdgeSide::Tail) {
n - 1 - step
} else {
step
};
let kid = kids[idx as usize];
if matches!(side, EdgeSide::Start) {
if let Part::Look { kind, body } = &parts[kid as usize] {
if matches!(*kind, PcreLookKind::PosAhead) && mask_is_empty(acc.mask) {
let ahead = pf_edge(parts, sets, *body, side, depth + 1);
if ahead.ne {
required = if required.ne {
EdgeMask { mask: mask_intersect(required.mask, ahead.mask), ne: true }
} else {
ahead
};
}
}
continue;
}
}
acc = edge_combine(acc, pf_edge(parts, sets, kid, side, depth + 1));
if acc.ne {
break;
}
}
if !required.ne {
acc
} else if !acc.ne {
required
} else {
EdgeMask { mask: mask_intersect(required.mask, acc.mask), ne: true }
}
},
Part::Choice(kids) => {
if kids.is_empty() {
return EdgeMask { mask: MASK_EMPTY, ne: false };
}
let mut acc: ByteMask = MASK_EMPTY;
let mut all_ne: bool = true;
for k in 0..kids.len() as u64 {
let em: EdgeMask = pf_edge(parts, sets, kids[k as usize], side, depth + 1);
acc = mask_union(acc, em.mask);
if !em.ne {
all_ne = false;
}
}
EdgeMask { mask: acc, ne: all_ne }
},
Part::Repeat { body, min, max, possessive: _, lazy: _ } => {
if *max == 0 {
return EdgeMask { mask: MASK_EMPTY, ne: false };
}
let em: EdgeMask = pf_edge(parts, sets, *body, side, depth + 1);
EdgeMask { mask: em.mask, ne: *min >= 1 && em.ne }
},
}
}

pub(crate) fn max_add(a: u64, b: u64) -> u64 {
if a == u64::MAX || b == u64::MAX {
u64::MAX
} else {
pat_saturating_add(a, b)
}
}

pub(crate) fn advance_state(st: &mut WalkState, b: ByteBounds) {
if b.dead {
st.dead = true;
return;
}
st.min_before = pat_saturating_add(st.min_before, b.min);
st.max_before = max_add(st.max_before, b.max);
if b.min == b.max && b.max != u64::MAX {
st.seg_off = pat_saturating_add(st.seg_off, b.min);
} else {
st.seg = st.seg + 1;
st.seg_off = 0;
}
}

pub(crate) fn part_byte_mask(parts: &Vec<Part>, sets: &Vec<Set>, id: u64, depth: u64) -> ByteMask {
if depth > PAT_DEPTH {
return MASK_ANY;
}
match &parts[id as usize] {
Part::Nothing | Part::AtStart | Part::AtEnd | Part::LineStart(_) | Part::LineEnd(_) | Part::StartSearch | Part::EndTextOptNl(..) | Part::Not { .. } | Part::WordBound { .. } | Part::ResetStart | Part::Look { .. } => MASK_EMPTY,
Part::Backref { .. } | Part::Grapheme => MASK_ANY,
Part::Atomic(body) | Part::Capture { body, .. } => part_byte_mask(parts, sets, *body, depth + 1),
Part::Sym(set) => set_to_mask(&sets[*set as usize]),
Part::Series(kids) | Part::Choice(kids) => {
let mut acc: ByteMask = MASK_EMPTY;
for k in 0..kids.len() as u64 {
acc = mask_union(acc, part_byte_mask(parts, sets, kids[k as usize], depth + 1));
if mask_is_any(acc) {
return MASK_ANY;
}
}
acc
},
Part::Repeat { body, max, .. } => if *max == 0 {
MASK_EMPTY
} else {
part_byte_mask(parts, sets, *body, depth + 1)
},
}
}

pub(crate) fn pf_collect(parts: &Vec<Part>, sets: &Vec<Set>, id: u64, st: &mut WalkState, ctx_prev: EdgeMask, ctx_next: EdgeMask, min_after: u64, depth: u64) {
if st.dead {
return;
}
let raw_ill: bool = st.raw_ill;
if depth > PAT_DEPTH {
st.seen_mask = MASK_ANY;
advance_state(st, pf_bounds_mode(parts, sets, id, depth, raw_ill));
return;
}
match &parts[id as usize] {
Part::Nothing | Part::AtStart | Part::AtEnd | Part::LineStart(_) | Part::LineEnd(_) | Part::StartSearch | Part::EndTextOptNl(..) | Part::ResetStart | Part::Look { .. } => {},
Part::Backref { .. } | Part::Grapheme => {
st.seen_mask = MASK_ANY;
advance_state(st, pf_bounds_mode(parts, sets, id, depth, raw_ill));
},
Part::Atomic(body) => pf_collect(parts, sets, *body, st, ctx_prev, ctx_next, min_after, depth + 1),
Part::Capture { body, .. } => pf_collect(parts, sets, *body, st, ctx_prev, ctx_next, min_after, depth + 1),
Part::Not { set: _, unicode: _ } => {},
Part::WordBound { set: _, kind: _ } => {},
Part::Sym(set) => {
let s = &sets[*set as usize];
if s.ranges.is_empty() {
st.dead = true;
return;
}
let ex: ExactByte = exact_ascii(s);
if ex.ok && (st.reqs.len() as u64) < PREFILTER_MAX_REQS {
st.reqs.push(ReqEntry { b: ex.b, fold: ex.fold, seg: st.seg, seg_off: st.seg_off, min_before: st.min_before, max_before: st.max_before, min_after, prev: if ctx_prev.ne {
ctx_prev.mask
} else {
MASK_ANY
}, next: if ctx_next.ne {
ctx_next.mask
} else {
MASK_ANY
}, before: st.seen_mask });
}
st.seen_mask = mask_union(st.seen_mask, set_to_mask(s));
advance_state(st, set_byte_bounds_mode(s, raw_ill));
},
Part::Series(kids) => {
let n: u64 = kids.len() as u64;
if n == 0 {
return;
}
let mut suf_min: Vec<u64> = vec![0; n as usize];
let mut suf_next: Vec<EdgeMask> = vec![ctx_next; n as usize];
let mut run_min: u64 = min_after;
let mut run_next: EdgeMask = ctx_next;
for step in 0..n {
let k: u64 = n - 1 - step;
suf_min[k as usize] = run_min;
suf_next[k as usize] = run_next;
let kb: ByteBounds = pf_bounds_mode(parts, sets, kids[k as usize], depth + 1, raw_ill);
if kb.dead {
st.dead = true;
return;
}
run_min = pat_saturating_add(run_min, kb.min);
run_next = edge_combine(pf_edge(parts, sets, kids[k as usize], EdgeSide::First, depth + 1), run_next);
}
let mut cur_prev: EdgeMask = ctx_prev;
for k in 0..n {
let kid: u64 = kids[k as usize];
pf_collect(parts, sets, kid, st, cur_prev, suf_next[k as usize], suf_min[k as usize], depth + 1);
if st.dead {
return;
}
cur_prev = edge_combine(pf_edge(parts, sets, kid, EdgeSide::Last, depth + 1), cur_prev);
}
},
Part::Choice(kids) => {
if kids.len() == 1 {
pf_collect(parts, sets, kids[0], st, ctx_prev, ctx_next, min_after, depth + 1);
} else {
st.seen_mask = mask_union(st.seen_mask, part_byte_mask(parts, sets, id, depth));
advance_state(st, pf_bounds_mode(parts, sets, id, depth, raw_ill));
}
},
Part::Repeat { body, min, max, possessive: _, lazy: _ } => {
let total: ByteBounds = pf_bounds_mode(parts, sets, id, depth, raw_ill);
if total.dead {
st.dead = true;
return;
}
if *min == 0 || *max == 0 {
if *max > 0 {
st.seen_mask = mask_union(st.seen_mask, part_byte_mask(parts, sets, *body, depth + 1));
}
advance_state(st, total);
return;
}
// Skip unrolling a multi-byte character class repeat like `[0-9]{4}` or `\w+`.
match &parts[*body as usize] {
Part::Sym(set) => {
if !exact_ascii(&sets[*set as usize]).ok {
st.seen_mask = mask_union(st.seen_mask, set_to_mask(&sets[*set as usize]));
advance_state(st, total);
return;
}
},
_ => {},
}
let bb: ByteBounds = pf_bounds_mode(parts, sets, *body, depth + 1, raw_ill);
if bb.dead {
st.dead = true;
return;
}
let b_first: EdgeMask = pf_edge(parts, sets, *body, EdgeSide::First, depth + 1);
let b_last: EdgeMask = pf_edge(parts, sets, *body, EdgeSide::Last, depth + 1);
let tail_next: EdgeMask = if *max > *min {
EdgeMask { mask: mask_union(b_first.mask, ctx_next.mask), ne: ctx_next.ne }
} else {
ctx_next
};
if bb.min == bb.max && bb.max != u64::MAX && bb.min > 0 {
let take: u64 = if *min <= PREFILTER_MAX_UNROLL {
*min
} else {
PREFILTER_MAX_UNROLL
};
let mut r_prev: EdgeMask = ctx_prev;
for i in 0..take {
// Keep the last mandatory copy as well as the first few. Otherwise a
// fixed suffix in a{1000}b can pair only with bytes 993+ places away.
let last = i + 1 == take;
let r = if last {
*min - 1
} else {
i
};
if r > i {
let rest = pat_saturating_mul(r - i, bb.min);
st.min_before = pat_saturating_add(st.min_before, rest);
st.max_before = max_add(st.max_before, rest);
st.seg_off = pat_saturating_add(st.seg_off, rest);
}
let rem_after = pat_saturating_add(min_after, pat_saturating_mul(*min - 1 - r, bb.min));
let r_next = if last {
tail_next
} else {
edge_combine(b_first, tail_next)
};
pf_collect(parts, sets, *body, st, r_prev, r_next, rem_after, depth + 1);
if st.dead {
return;
}
r_prev = edge_combine(b_last, r_prev);
}
if *max > *min {
let extra: u64 = if *max == u64::MAX {
u64::MAX
} else {
pat_saturating_mul(*max - *min, bb.max)
};
st.max_before = max_add(st.max_before, extra);
st.seg = st.seg + 1;
st.seg_off = 0;
}
} else {
let rem_after: u64 = pat_saturating_add(min_after, pat_saturating_mul(*min - 1, bb.min));
let r_next: EdgeMask = if *min > 1 {
edge_combine(b_first, tail_next)
} else {
tail_next
};
pf_collect(parts, sets, *body, st, ctx_prev, r_next, rem_after, depth + 1);
if st.dead {
return;
}
if *min > 1 {
st.min_before = pat_saturating_add(st.min_before, pat_saturating_mul(*min - 1, bb.min));
}
if *max > 1 {
let extra: u64 = if *max == u64::MAX || bb.max == u64::MAX {
u64::MAX
} else {
pat_saturating_mul(*max - 1, bb.max)
};
st.max_before = max_add(st.max_before, extra);
st.seg = st.seg + 1;
st.seg_off = 0;
}
}
},
}
}

pub(crate) fn mask_freq(m: ByteMask) -> u64 {
if m.lo == u64::MAX && m.hi == u64::MAX {
return 10000;
}
let mut total: u64 = if m.wide {
1000
} else {
0
};
let mut lo: u64 = m.lo;
while lo != 0 {
total = total + BYTE_FREQ[lo.trailing_zeros() as u64 as usize] as u64;
if total >= 10000 {
return 10000;
}
lo = rt::u64_::clear_lowest(lo);
}
let mut hi: u64 = m.hi;
while hi != 0 {
total = total + BYTE_FREQ[(64 + hi.trailing_zeros() as u64) as usize] as u64;
if total >= 10000 {
return 10000;
}
hi = rt::u64_::clear_lowest(hi);
}
if total == 0 {
1
} else {
total
}
}

pub(crate) fn entry_eff(r: ReqEntry) -> u64 {
let f: u64 = entry_freq(r.b, r.fold);
let pf: u64 = if r.min_before > 0 {
mask_freq(r.prev)
} else {
10000
};
let nf: u64 = if r.min_after > 0 {
mask_freq(r.next)
} else {
10000
};
let e: u64 = f * pf / 10000 * nf / 10000;
if e == 0 {
1
} else {
e
}
}

pub(crate) fn to_req_byte(r: ReqEntry) -> ReqByte {
ReqByte { b: r.b, fold: r.fold, min_before: r.min_before, min_after: r.min_after, prev: r.prev, next: r.next }
}

pub(crate) const INNER_LIT_MAX: u64 = 24;

pub(crate) const INNER_MAX_BEFORE: u64 = 4096;

/// Sound inner required-byte, fixed-gap pair, or contiguous literal skip.
#[derive(Clone, Copy, Debug)]
pub(crate) enum InnerSkip {
None,
Byte { b: u8, fold: bool, min_before: u64, max_before: u64, min_after: u64, prev: ByteMask, next: ByteMask, line_bound: bool, before: ByteMask, use_before: bool },
Pair { b1: u8, fold1: bool, b2: u8, fold2: bool, gap: u64, pick2: bool, min_before: u64, max_before: u64, min_after2: u64, prev: ByteMask, next: ByteMask, prev2: ByteMask, next2: ByteMask, line_bound: bool, before: ByteMask, use_before: bool },
Lit { bytes: [u8; 24], len: u8, fmask: u32, o1: u8, c1: u8, m1: u8, o2: u8, c2: u8, m2: u8, min_before: u64, max_before: u64, min_after: u64, line_bound: bool, before: ByteMask, use_before: bool },
}

/// Scaled two-probe frequency product (per 10^8 bytes; repeated bytes penalized 2.5x).
/// `ceil(pf_pair_prod / 10000)` matches `ceil(fa * fb / 4000)` for identical probes.
#[inline]
pub(crate) fn pf_pair_prod(b1: u8, fold1: bool, b2: u8, fold2: bool) -> u64 {
let p: u64 = entry_freq(b1, fold1) * entry_freq(b2, fold2);
if b1 == b2 && fold1 == fold2 {
(p * 5 + 1) / 2
} else {
p
}
}

#[inline]
pub(crate) fn before_excludes(before: ByteMask, b: u8, fold: bool) -> bool {
!before.allows(b) && (!fold || b < b'a' || b > b'z' || !before.allows(b - 32))
}

/// Shared `(bounded, line_bound, use_before)` policy for `InnerSkip.{Byte, Pair, Lit}`.
/// Backward scans run only when `min_before <= PREFILTER_MAX_GAP` or the anchor byte itself stops
/// the walk, keeping total backward scanning `O(n)` across consecutive hits. Bounded
/// `Pair`/`Lit` filters with `PREFILTER_MAX_GAP < max_before <= max_cap` keep `line_bound` so
/// the scan clamps to `max_before` and then stops at the hit's line start.
#[inline]
pub(crate) fn inner_floor_flags(a: ReqEntry, max_cap: u64, allow_sparse: bool) -> (bool, bool, bool) {
let bounded: bool = a.max_before <= max_cap || a.min_before == a.max_before;
let pre_no_nl: bool = !a.before.allows(10);
let pop: u64 = a.before.lo.count_ones() as u64 + a.before.hi.count_ones() as u64;
let excl: bool = before_excludes(a.before, a.b, a.fold);
let short_min: bool = a.min_before <= PREFILTER_MAX_GAP;
let use_b: bool = if bounded || pre_no_nl {
pop <= 96 && (short_min || excl)
} else {
allow_sparse && pop <= 64 && excl
};
let line_b: bool = (!bounded || (a.max_before > PREFILTER_MAX_GAP && a.min_before != a.max_before && !use_b)) && pre_no_nl && (use_b || short_min || a.b == 10);
(bounded, line_b, use_b)
}

#[inline]
pub(crate) fn make_inner_lit(bytes: [u8; 24], slen: u64, fmask: u32, pr: LiteralProbes, min_before: u64, max_before: u64, min_after: u64, line_bound: bool, before: ByteMask, use_before: bool) -> InnerSkip {
InnerSkip::Lit { bytes, len: slen as u8, fmask, o1: pr.o1 as u8, c1: pr.c1, m1: pr.m1, o2: pr.o2 as u8, c2: pr.c2, m2: pr.m2, min_before, max_before, min_after, line_bound, before, use_before }
}

/// Best skipping contiguous ASCII literal run of length `3..=INNER_LIT_MAX` in `reqs`.
/// Unbounded cross-newline literals without a sparse prefix are deferred to `resolve_inner` so
/// they are chosen only when a reverse-prefix DFA actually builds.
pub(crate) fn pick_inner_lit(reqs: &Vec<ReqEntry>) -> InnerSkip {
let n: u64 = reqs.len() as u64;
let mut best: InnerSkip = InnerSkip::None;
let mut best_score: u64 = u64::MAX;
let mut best_tier: u64 = 3;
let mut best_len: u64 = 0;
let mut rs: u64 = 0;
while rs < n {
let mut re: u64 = rs + 1;
while re < n && reqs[re as usize].seg == reqs[(re - 1) as usize].seg && reqs[re as usize].seg_off < u64::MAX && reqs[re as usize].seg_off > reqs[(re - 1) as usize].seg_off && reqs[re as usize].seg_off - reqs[(re - 1) as usize].seg_off == 1 {
re += 1;
}
let rlen: u64 = re - rs;
if rlen >= 3 {
let slen: u64 = if rlen > INNER_LIT_MAX {
INNER_LIT_MAX
} else {
rlen
};
for s0 in rs..(re - slen + 1) {
let a: ReqEntry = reqs[s0 as usize];
let (bounded, line_b, use_b) = inner_floor_flags(a, INNER_MAX_BEFORE, true);
if !bounded && !line_b && !use_b {
continue;
}
let mut bytes: [u8; 24] = [0u8; 24];
let mut fmask: u32 = 0;
for k in 0..slen {
let r: ReqEntry = reqs[(s0 + k) as usize];
bytes[k as usize] = r.b;
if r.fold {
fmask = fmask | (1u32 << k as u32);
}
}
let pr: LiteralProbes = literal_probes(&bytes[..slen as usize], fmask as u64, LiteralUse::Lead);
let tier: u64 = if bounded {
0
} else if line_b {
1
} else {
2
};
let better: bool = matches!(best, InnerSkip::None) || pr.score < best_score || (pr.score == best_score && (tier < best_tier || (tier == best_tier && slen > best_len)));
if better {
best = make_inner_lit(bytes, slen, fmask, pr, a.min_before, a.max_before, reqs[(s0 + slen - 1) as usize].min_after, line_b, a.before, use_b);
best_score = pr.score;
best_tier = tier;
best_len = slen;
}
}
}
rs = re;
}
best
}

/// Whether a candidate `InnerSkip.Lit` with probes `(c1, m1)`/`(c2, m2)` beats `fallback` on
/// selectivity (strictly rarer than a 1-load `Byte` unless `c1` is already as rare, and strictly
/// rarer than a bounded or line-bounded `Lit`).
pub(crate) fn lit_beats_inner(c1: u8, m1: u8, c2: u8, m2: u8, fallback: InnerSkip) -> bool {
let f1: bool = m1 != 0;
let lp: u64 = pf_pair_prod(c1, f1, c2, m2 != 0);
match fallback {
InnerSkip::None => true,
InnerSkip::Byte { b, fold, .. } => {
let br: u64 = entry_freq(b, fold);
let lr: u64 = (lp + 9999) / 10000;
lr < br || (lr == br && entry_freq(c1, f1) <= br)
},
InnerSkip::Pair { b1, fold1, b2, fold2, .. } => lp <= pf_pair_prod(b1, fold1, b2, fold2),
InnerSkip::Lit { c1: bc1, m1: bm1, c2: bc2, m2: bm2, min_before, max_before, line_bound, .. } => {
let bp: u64 = pf_pair_prod(bc1, bm1 != 0, bc2, bm2 != 0);
let tight: bool = line_bound || max_before <= INNER_MAX_BEFORE || min_before == max_before;
if tight {
lp < bp
} else {
lp <= bp
}
},
}
}

pub(crate) fn choose_inner(lit: InnerSkip, fallback: InnerSkip) -> InnerSkip {
if let InnerSkip::Lit { c1, m1, c2, m2, .. } = lit {
if lit_beats_inner(c1, m1, c2, m2, fallback) {
return lit;
}
}
fallback
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PrefilterPlan {
pub(crate) pf: Prefilter,
pub(crate) inner: InnerSkip,
}

/// Extract a sound required-byte or fixed-gap byte-pair prefilter plus `InnerSkip` bounds.
pub(crate) fn extract_prefilter_plan(parsed: &Parsed) -> PrefilterPlan {
let mut st: WalkState = WalkState { seg: 0, seg_off: 0, min_before: 0, max_before: 0, seen_mask: MASK_EMPTY, reqs: Vec::new(), dead: false, raw_ill: parsed.raw_ill };
let open: EdgeMask = EdgeMask { mask: MASK_EMPTY, ne: false };
pf_collect(&parsed.parts, &parsed.sets, parsed.root, &mut st, open, open, 0, 0);
let n: u64 = st.reqs.len() as u64;
if st.dead || n == 0 {
return PrefilterPlan { pf: Prefilter::None, inner: InnerSkip::None };
}
let no_nl: bool = !part_can_match_nl(&parsed.parts, &parsed.sets, parsed.root);
// Best single byte by raw frequency (breaking ties by adjacent-mask selectivity).
let mut best_i: u64 = 0;
let mut best_raw: u64 = entry_freq(st.reqs[0].b, st.reqs[0].fold);
let mut best_eff: u64 = entry_eff(st.reqs[0]);
// Best floor-eligible single byte, tracked separately from the global rarest anchor.
let mut has_ib: bool = false;
let (mut ib_i, mut ib_raw, mut ib_eff): (u64, u64, u64) = (0, 0, 0);
let (mut ib_line, mut ib_use): (bool, bool) = (false, false);
for i in 0..n {
let r: ReqEntry = st.reqs[i as usize];
let raw: u64 = entry_freq(r.b, r.fold);
let eff: u64 = entry_eff(r);
if raw < best_raw || (raw == best_raw && eff < best_eff) {
best_i = i;
best_raw = raw;
best_eff = eff;
}
let sel: bool = raw <= 400 || (eff <= 25 && raw <= 700);
let (bb, bl, bu) = inner_floor_flags(r, PREFILTER_MAX_GAP, sel);
if (sel || (!bb && no_nl)) && (bb || bl || bu) && (!has_ib || raw < ib_raw || (raw == ib_raw && eff < ib_eff)) {
has_ib = true;
ib_i = i;
ib_raw = raw;
ib_eff = eff;
ib_line = bl;
ib_use = bu;
}
}
// Best fixed-gap pair sharing one segment (`1 <= gap <= PREFILTER_MAX_GAP`).
let mut has_pair: bool = false;
let mut pi: u64 = 0;
let mut pj: u64 = 0;
let mut best_pscore: u64 = u64::MAX;
let mut has_ip: bool = false;
let (mut ip_i, mut ip_j, mut ip_score): (u64, u64, u64) = (0, 0, 0);
let (mut ip_line, mut ip_use): (bool, bool) = (false, false);
for i in 0..n {
let a: ReqEntry = st.reqs[i as usize];
let (ab, al, au) = inner_floor_flags(a, INNER_MAX_BEFORE, true);
let a_ok: bool = ab || al || au;
for j in i + 1..n {
let b: ReqEntry = st.reqs[j as usize];
if b.seg != a.seg {
break;
}
if b.seg_off <= a.seg_off {
continue;
}
let gap: u64 = b.seg_off - a.seg_off;
if gap > PREFILTER_MAX_GAP {
break;
}
let near: u64 = if gap < 4 {
gap
} else {
4
};
let same: bool = a.b == b.b && a.fold == b.fold;
let mut score: u64 = ((pf_pair_prod(a.b, a.fold, b.b, b.fold) + 9999) / 10000) * 4 / near;
if same {
score = score + 1;
}
if !has_pair || score < best_pscore {
has_pair = true;
pi = i;
pj = j;
best_pscore = score;
}
if a_ok && (!has_ip || score < ip_score) {
has_ip = true;
ip_i = i;
ip_j = j;
ip_score = score;
ip_line = al;
ip_use = au;
}
}
}
let lit_inner: InnerSkip = pick_inner_lit(&st.reqs);
let use_ip: bool = has_ip && (ip_score < best_raw || ip_score <= 400) && (!has_ib || ip_score < ib_raw);
let base_inner: InnerSkip = if use_ip {
let a: ReqEntry = st.reqs[ip_i as usize];
let b: ReqEntry = st.reqs[ip_j as usize];
InnerSkip::Pair { b1: a.b, fold1: a.fold, b2: b.b, fold2: b.fold, gap: b.seg_off - a.seg_off, pick2: entry_freq(b.b, b.fold) < entry_freq(a.b, a.fold), min_before: a.min_before, max_before: a.max_before, min_after2: b.min_after, prev: a.prev, next: a.next, prev2: b.prev, next2: b.next, line_bound: ip_line, before: a.before, use_before: ip_use }
} else if has_ib {
let a: ReqEntry = st.reqs[ib_i as usize];
InnerSkip::Byte { b: a.b, fold: a.fold, min_before: a.min_before, max_before: a.max_before, min_after: a.min_after, prev: a.prev, next: a.next, line_bound: ib_line, before: a.before, use_before: ib_use }
} else {
InnerSkip::None
};
let inner: InnerSkip = choose_inner(lit_inner, base_inner);
// Keep an ultra-rare single byte (`@`, `$`, `%`, `Q`, …) on a 1-load scan; otherwise take a
// fixed-gap pair whenever it beats the rarest single byte.
if has_pair && best_pscore < best_raw {
let a: ReqEntry = st.reqs[pi as usize];
let b: ReqEntry = st.reqs[pj as usize];
let gap: u64 = b.seg_off - a.seg_off;
return PrefilterPlan { pf: Prefilter::Pair { first: to_req_byte(a), b2: b.b, fold2: b.fold, gap, min_after2: b.min_after, prev2: b.prev, next2: b.next }, inner };
}
let selective = best_raw <= 400 || (best_eff <= 25 && best_raw <= 700);
if selective {
let ba = st.reqs[best_i as usize];
let mut has_after: bool = false;
let mut after_b: u8 = 0;
let mut after_fold: bool = false;
let mut after_gap: u64 = 0;
let mut after_freq: u64 = u64::MAX;
for j in best_i + 1..n {
let c: ReqEntry = st.reqs[j as usize];
if c.min_before <= ba.min_before {
continue;
}
let cf: u64 = entry_freq(c.b, c.fold);
if cf < after_freq {
has_after = true;
after_b = c.b;
after_fold = c.fold;
after_gap = c.min_before - ba.min_before;
after_freq = cf;
}
}
return PrefilterPlan { pf: Prefilter::Byte { anchor: to_req_byte(ba), has_after, after_b, after_fold, after_gap }, inner };
}
PrefilterPlan { pf: Prefilter::None, inner }
}

pub(crate) fn lit_is_border_free(bytes: [u8; 24], llen: u64, fmask: u32) -> bool {
for b in 1..llen {
let eq: bool = 'find_24: { for i in 0..b {
let j: u64 = llen - b + i;
let fx: bool = ((fmask >> i as u32) & 1) != 0;
let fy: bool = ((fmask >> j as u32) & 1) != 0;
let same: bool = if fx || fy {
(bytes[i as usize] | 32) == (bytes[j as usize] | 32)
} else {
bytes[i as usize] == bytes[j as usize]
};
if !same {
break 'find_24 false;
}
}
true
 };
if eq {
return false;
}
}
true
}

pub(crate) const REV_INNER_MAX_TRIES: u64 = 4;

pub(crate) const REV_INNER_MAX_STATES: u64 = 512;

#[derive(Clone, Copy, Debug)]
pub(crate) struct RevCand {
pub(crate) score: u64,
pub(crate) run_k: u64,
pub(crate) s0: u64,
pub(crate) len: u64,
pub(crate) min_before: u64,
pub(crate) max_before: u64,
}

pub(crate) const REV_CAND_EMPTY: RevCand = RevCand { score: 0, run_k: 0, s0: 0, len: 0, min_before: 0, max_before: 0 };

/// Pick up to `REV_INNER_MAX_TRIES` border-free direct-`Series` literal candidates
/// (`4..=INNER_LIT_MAX` B) after an unbounded cross-newline prefix that beat `base_inner`,
/// keeping the best window per 64 B chunk so a rejected chunk cannot crowd out earlier ones.
pub(crate) fn pick_rev_inner(parts: &Vec<Part>, sets: &Vec<Set>, kids: &Vec<u64>, base_inner: InnerSkip) -> ([RevCand; 4], u64) {
let nk: u64 = kids.len() as u64;
let mut top: [RevCand; 4] = [REV_CAND_EMPTY; 4];
let mut ntop: u64 = 0;
if nk < 5 {
return (top, 0);
}
let (mut pre_min, mut pre_max, mut pre_nl): (u64, u64, bool) = (0, 0, false);
let mut k: u64 = 0;
while k < nk {
// Every scalar is <= 4 UTF-8 bytes and needs >= 1 Take node, so > 4096 B exceeds the 1024-node cap.
if pre_min > 4096 {
break;
}
if k > 0 && pre_nl && pre_max > INNER_MAX_BEFORE && pre_min != pre_max {
let mut rb: [u8; 64] = [0u8; 64];
let (mut rf, mut rlen, mut j): (u64, u64, u64) = (0, 0, k);
while j < nk && rlen < 64 {
match &parts[kids[j as usize] as usize] {
Part::Nothing | Part::AtStart | Part::AtEnd | Part::LineStart(_) | Part::LineEnd(_) | Part::Not { .. } | Part::WordBound { .. } => {
j += 1;
},
Part::Sym(set) => {
let ex: ExactByte = exact_ascii(&sets[*set as usize]);
if !ex.ok {
break;
}
rb[rlen as usize] = ex.b;
if ex.fold {
rf = rf | (1u64 << rlen);
}
rlen += 1;
j += 1;
},
_ => break,
}
}
if j > k {
if rlen >= 4 {
let slen: u64 = if rlen > INNER_LIT_MAX {
INNER_LIT_MAX
} else {
rlen
};
let rpr: LiteralProbes = literal_probes(&rb[..rlen as usize], rf, LiteralUse::Lead);
let mut run_best: RevCand = REV_CAND_EMPTY;
let mut cur_len: u64 = if rpr.c1 != rpr.c2 && lit_beats_inner(rpr.c1, rpr.m1, rpr.c2, rpr.m2, base_inner) {
slen
} else {
0
};
while cur_len >= 4 {
let smask: u64 = (1u64 << cur_len) - 1;
let mut saw_bordered: bool = false;
for s0 in 0..(rlen - cur_len + 1) {
let fmask: u32 = ((rf >> s0) & smask) as u32;
let pr: LiteralProbes = literal_probes(&rb[s0 as usize..(s0 + cur_len) as usize], fmask as u64, LiteralUse::Lead);
if pr.c1 == pr.c2 || !lit_beats_inner(pr.c1, pr.m1, pr.c2, pr.m2, base_inner) {
continue;
}
let mut bytes: [u8; 24] = [0u8; 24];
for t in 0..cur_len {
bytes[t as usize] = rb[(s0 + t) as usize];
}
if !lit_is_border_free(bytes, cur_len, fmask) {
saw_bordered = true;
continue;
}
if run_best.len == 0 || pr.score < run_best.score {
run_best = RevCand { score: pr.score, run_k: k, s0, len: cur_len, min_before: pat_saturating_add(pre_min, s0), max_before: max_add(pre_max, s0) };
}
}
if run_best.len > 0 || !saw_bordered {
break;
}
cur_len -= 1;
}
if run_best.len > 0 {
let mut pos: u64 = ntop;
for i in 0..ntop {
let c: RevCand = top[i as usize];
if run_best.score < c.score || (run_best.score == c.score && run_best.len > c.len) {
pos = i;
break;
}
}
if pos < REV_INNER_MAX_TRIES {
let end: u64 = if ntop < REV_INNER_MAX_TRIES {
ntop
} else {
REV_INNER_MAX_TRIES - 1
};
let mut idx: u64 = end;
while idx > pos {
top[idx as usize] = top[(idx - 1) as usize];
idx -= 1;
}
top[pos as usize] = run_best;
if ntop < REV_INNER_MAX_TRIES {
ntop += 1;
}
}
}
}
pre_min = pat_saturating_add(pre_min, rlen);
pre_max = max_add(pre_max, rlen);
k = j;
continue;
}
}
let kid: u64 = kids[k as usize];
let bb: ByteBounds = pf_bounds(parts, sets, kid, 1);
if bb.dead {
return (top, 0);
}
if !pre_nl && part_can_match_nl(parts, sets, kid) {
pre_nl = true;
}
pre_min = pat_saturating_add(pre_min, bb.min);
pre_max = max_add(pre_max, bb.max);
k += 1;
}
(top, ntop)
}

/// Lower `parts[i]` in reverse, dropping zero-width assertions for a sound over-approximation.
pub(crate) fn pat_lower_rev(n: &mut Nfa, parts: &Vec<Part>, i: u64, masks: &Vec<u64>, to: u64) -> u64 {
if n.over || n.nodes.len() > 1024 {
n.over = true;
return to;
}
match &parts[i as usize] {
Part::Nothing | Part::AtStart | Part::AtEnd | Part::LineStart(_) | Part::LineEnd(_) | Part::Not { .. } | Part::WordBound { .. } => to,
Part::Sym(set) => take(n, masks[*set as usize], to),
Part::Capture { body, .. } => pat_lower_rev(n, parts, *body, masks, to),
Part::Series(kids) => {
let mut p: u64 = to;
for k in 0..kids.len() as u64 {
p = pat_lower_rev(n, parts, kids[k as usize], masks, p);
}
p
},
Part::Choice(kids) => {
if kids.is_empty() {
return to;
}
let mut p: u64 = pat_lower_rev(n, parts, kids[0], masks, to);
for k in 1..kids.len() as u64 {
let arm: u64 = pat_lower_rev(n, parts, kids[k as usize], masks, to);
p = alt(n, p, arm);
}
p
},
Part::Repeat { body, min, max, .. } => {
if *max == 0 {
return to;
}
if *min > 1024 || (*max != u64::MAX && *max > 1024) {
n.over = true;
return to;
}
let mut q: u64 = if *max == u64::MAX {
if let Part::Sym(set) = &parts[*body as usize] {
star(n, masks[*set as usize], to)
} else {
let r: Repeat = open_repeat(n, to);
let inner: u64 = pat_lower_rev(n, parts, *body, masks, r.head);
close_repeat(n, r, inner)
}
} else {
let mut p: u64 = to;
for _k in 0..*max - *min {
let step: u64 = pat_lower_rev(n, parts, *body, masks, p);
p = alt(n, step, to);
if n.over {
return to;
}
}
p
};
for _k in 0..*min {
q = pat_lower_rev(n, parts, *body, masks, q);
if n.over {
return to;
}
}
q
},
Part::StartSearch | Part::EndTextOptNl(_) | Part::Atomic(_) | Part::Look { .. } | Part::Backref { .. } | Part::ResetStart | Part::Grapheme => {
n.over = true;
to
},
}
}

/// Whether the reversed prefix NFA `n` can consume `rev(bytes[0..llen])` from any `Take` node.
pub(crate) fn rev_nfa_can_contain_lit(n: &Nfa, bytes: [u8; 24], llen: u64, fmask: u32, ascii: &[u8]) -> bool {
assert!(ascii.len() == 128);
let nlen: u64 = n.nodes.len() as u64;
let mut seen: Vec<u32> = vec![0; nlen as usize];
let mut stack: Vec<u64> = Vec::new();
for pc in 0..nlen {
stack.push(pc);
}
let mut next: Vec<u64> = Vec::new();
for step in 0..llen {
let idx: u64 = llen - 1 - step;
let b: u8 = bytes[idx as usize];
let mut bm: u64 = 1u64 << ascii[b as u64 as usize] as u64;
if ((fmask >> idx as u32) & 1) != 0 {
bm = bm | (1u64 << ascii[(b - 32) as u64 as usize] as u64);
}
next.clear();
let gen_: u32 = (step + 1) as u32;
while !stack.is_empty() {
let pc: u64 = stack.pop().expect("pop of an empty buffer");
if pc >= nlen || seen[pc as usize] == gen_ {
continue;
}
seen[pc as usize] = gen_;
match n.nodes[pc as usize] {
Node::Take { mask, to } => if (mask & bm) != 0 {
next.push(to);
},
Node::Fork { first, second } => {
stack.push(second);
stack.push(first);
},
Node::Ahead { .. } | Node::Match => {},
}
}
if next.is_empty() {
return false;
}
for i in 0..next.len() as u64 {
stack.push(next[i as usize]);
}
}
true
}

/// Build a compact reverse-prefix DFA for `kids[0..split]` when the border-free literal cannot
/// occur inside the over-approximated prefix `A_over`.
pub(crate) fn build_rev_inner_at(parsed: &Parsed, masks: &Vec<u64>, count: u64, ascii: &[u8], kids: &Vec<u64>, split: u64, bytes: [u8; 24], llen: u64, fmask: u32) -> Option<Dfa> {
assert!(ascii.len() == 128);
let mut n: Nfa = nfa();
let mut rev_start: u64 = accept(&mut n);
for k in 0..split {
rev_start = pat_lower_rev(&mut n, &parsed.parts, kids[k as usize], masks, rev_start);
if n.over {
return None;
}
}
if n.nodes.len() > 1024 || rev_nfa_can_contain_lit(&n, bytes, llen, fmask, ascii) {
return None;
}
let (mut full, mut settled, mut blow): (bool, bool, bool) = (false, false, false);
let rm: Matcher = match_dfa(&n, rev_start, rev_start, count + 1, REV_INNER_MAX_STATES, &mut full, &mut settled, &mut blow);
if full || !settled || blow || rm.accepts.len() as u64 > REV_INNER_MAX_STATES {
return None;
}
let mut ok: bool = false;
let dfa: Dfa = match_flat(&rm, count + 1, &mut ok);
if ok {
Some(dfa)
} else {
None
}
}

/// Finalize `(inner, rev_inner)` against `lead`, promoting an unbounded cross-newline `Lit` over
/// `raw_inner` only when it beats `base_inner` on selectivity and its reverse-prefix DFA builds.
pub(crate) fn resolve_inner(parsed: &Parsed, is_raw: bool, masks: &Vec<u64>, count: u64, ascii: &[u8], lead: LeadSkip, raw_inner: InnerSkip) -> (InnerSkip, Option<Dfa>) {
assert!(is_raw || ascii.len() == 128);
if parsed.anchored {
return (InnerSkip::None, None);
}
let base_inner: InnerSkip = if prefer_inner(lead, raw_inner) {
raw_inner
} else {
InnerSkip::None
};
if is_raw || parsed.raw_bytes || parsed.raw_ill || parsed.byte_mode || count == 0 || count >= 64 || !lead_allows_inner(lead) {
return (base_inner, None);
}
let rid: u64 = pat_bare_root(&parsed.parts, parsed.root);
if let Part::Series(kids) = &parsed.parts[rid as usize] {
let (top, ntop) = pick_rev_inner(&parsed.parts, &parsed.sets, kids, base_inner);
for ci in 0..ntop {
let c: RevCand = top[ci as usize];
let (mut split, mut seen_s): (u64, u64) = (c.run_k, 0);
while seen_s < c.s0 {
if matches!(parsed.parts[kids[split as usize] as usize], Part::Sym(_)) {
seen_s += 1;
}
split += 1;
}
while !matches!(parsed.parts[kids[split as usize] as usize], Part::Sym(_)) {
split += 1;
}
let mut bytes: [u8; 24] = [0u8; 24];
let mut fmask: u32 = 0;
let (mut seen_l, mut after_k): (u64, u64) = (0, split);
while seen_l < c.len {
if let Part::Sym(set) = &parsed.parts[kids[after_k as usize] as usize] {
let ex: ExactByte = exact_ascii(&parsed.sets[*set as usize]);
bytes[seen_l as usize] = ex.b;
if ex.fold {
fmask = fmask | (1u32 << seen_l as u32);
}
seen_l += 1;
}
after_k += 1;
}
if let Some(dfa) = build_rev_inner_at(parsed, masks, count, ascii, kids, split, bytes, c.len, fmask) {
let mut min_after: u64 = 0;
let after_dead: bool = 'find_46: { for t in after_k..kids.len() as u64 {
let bb: ByteBounds = pf_bounds(&parsed.parts, &parsed.sets, kids[t as usize], 1);
if bb.dead {
break 'find_46 true;
}
min_after = pat_saturating_add(min_after, bb.min);
}
false
 };
if after_dead {
return (base_inner, None);
}
let pr: LiteralProbes = literal_probes(&bytes[..c.len as usize], fmask as u64, LiteralUse::Lead);
return (make_inner_lit(bytes, c.len, fmask, pr, c.min_before, c.max_before, min_after, false, MASK_ANY, false), Some(dfa));
}
}
}
(base_inner, None)
}
