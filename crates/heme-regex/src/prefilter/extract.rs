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

/// Sound inner required-byte or fixed-gap pair skip backed by `max_before` or newline boundary.
#[derive(Clone, Copy, Debug)]
pub(crate) enum InnerSkip {
None,
Byte { b: u8, fold: bool, min_before: u64, max_before: u64, min_after: u64, prev: ByteMask, next: ByteMask, line_bound: bool, before: ByteMask, use_before: bool },
Pair { b1: u8, fold1: bool, b2: u8, fold2: bool, gap: u64, pick2: bool, min_before: u64, max_before: u64, min_after2: u64, prev: ByteMask, next: ByteMask, prev2: ByteMask, next2: ByteMask, line_bound: bool, before: ByteMask, use_before: bool },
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
for i in 1..n {
let r: ReqEntry = st.reqs[i as usize];
let raw: u64 = entry_freq(r.b, r.fold);
let eff: u64 = entry_eff(r);
if raw < best_raw || (raw == best_raw && eff < best_eff) {
best_i = i;
best_raw = raw;
best_eff = eff;
}
}
// Best fixed-gap pair sharing one segment (`1 <= gap <= PREFILTER_MAX_GAP`).
let mut has_pair: bool = false;
let mut pi: u64 = 0;
let mut pj: u64 = 0;
let mut best_pscore: u64 = u64::MAX;
for i in 0..n {
let a: ReqEntry = st.reqs[i as usize];
let fa: u64 = entry_freq(a.b, a.fold);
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
let fb: u64 = entry_freq(b.b, b.fold);
let near: u64 = if gap < 4 {
gap
} else {
4
};
let same: bool = a.b == b.b && a.fold == b.fold;
let div: u64 = if same {
4000
} else {
10000
};
let mut score: u64 = (fa * fb + div - 1) / div;
score = score * 4 / near;
if same {
score = score + 1;
}
if !has_pair || score < best_pscore {
has_pair = true;
pi = i;
pj = j;
best_pscore = score;
}
}
}
// Keep an ultra-rare single byte (`@`, `$`, `%`, `Q`, …) on a 1-load scan; otherwise take a
// fixed-gap pair whenever it beats the rarest single byte.
if has_pair && best_pscore < best_raw {
let a: ReqEntry = st.reqs[pi as usize];
let b: ReqEntry = st.reqs[pj as usize];
let gap: u64 = b.seg_off - a.seg_off;
let bounded = a.max_before <= PREFILTER_MAX_GAP || a.min_before == a.max_before;
let inner: InnerSkip = if bounded || no_nl {
let use_b: bool = (a.before.lo.count_ones() as u64 + a.before.hi.count_ones() as u64) <= 96 && (bounded || !a.before.allows(10));
InnerSkip::Pair { b1: a.b, fold1: a.fold, b2: b.b, fold2: b.fold, gap, pick2: entry_freq(b.b, b.fold) < entry_freq(a.b, a.fold), min_before: a.min_before, max_before: a.max_before, min_after2: b.min_after, prev: a.prev, next: a.next, prev2: b.prev, next2: b.next, line_bound: !bounded && no_nl, before: a.before, use_before: use_b }
} else {
InnerSkip::None
};
return PrefilterPlan { pf: Prefilter::Pair { first: to_req_byte(a), b2: b.b, fold2: b.fold, gap, min_after2: b.min_after, prev2: b.prev, next2: b.next }, inner };
}
let selective = best_raw <= 400 || (best_eff <= 25 && best_raw <= 700);
let a = st.reqs[best_i as usize];
let bounded = a.max_before <= PREFILTER_MAX_GAP || a.min_before == a.max_before;
if selective || (!bounded && no_nl) {
let mut has_after: bool = false;
let mut after_b: u8 = 0;
let mut after_fold: bool = false;
let mut after_gap: u64 = 0;
let mut after_freq: u64 = u64::MAX;
for j in best_i + 1..n {
let c: ReqEntry = st.reqs[j as usize];
if c.min_before <= a.min_before {
continue;
}
let cf: u64 = entry_freq(c.b, c.fold);
if cf < after_freq {
has_after = true;
after_b = c.b;
after_fold = c.fold;
after_gap = c.min_before - a.min_before;
after_freq = cf;
}
}
let inner: InnerSkip = if bounded || no_nl {
let use_b: bool = (a.before.lo.count_ones() as u64 + a.before.hi.count_ones() as u64) <= 96 && (bounded || !a.before.allows(10));
InnerSkip::Byte { b: a.b, fold: a.fold, min_before: a.min_before, max_before: a.max_before, min_after: a.min_after, prev: a.prev, next: a.next, line_bound: !bounded && no_nl, before: a.before, use_before: use_b }
} else {
InnerSkip::None
};
return PrefilterPlan { pf: if selective {
Prefilter::Byte { anchor: to_req_byte(a), has_after, after_b, after_fold, after_gap }
} else {
Prefilter::None
}, inner };
}
PrefilterPlan { pf: Prefilter::None, inner: InnerSkip::None }
}
