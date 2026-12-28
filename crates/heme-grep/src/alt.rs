//! `apps/bgrep/alt.blood`.
use crate::*;

pub(crate) fn in_set(set: &[u8], b: u8) -> bool {
for i in 0..set.len() as u64 {
if set[i as usize] == b {
return true;
}
}
false
}

pub(crate) fn push_unique(vals: &mut Vec<u8>, b: u8) {
if !in_set(vals, b) {
vals.push(b);
}
}

#[inline]
pub(crate) fn improves(cand: u64, best: Option<u64>) -> bool {
if let Some(cur) = best {
cand < cur
} else {
true
}
}

/// A contiguous ASCII byte range `(x | fold_mask)` in `[lo, lo + span]`.
#[derive(Clone, Copy, Debug)]
pub struct AltSpan {
pub lo: u8,
pub span: u8,
pub fold_mask: u8,
pub weight: u64,
}

/// Exact `<= 5`-byte column (`set_col`) paired with one or two narrow non-folded range columns.
#[derive(Clone, Copy, Debug)]
pub struct SetRange {
pub set_col: u64,
pub rng_col: u64,
pub has_rng2: bool,
pub rng2_col: u64,
pub max_col: u64,
pub sa: [u8; 5],
pub lo: u8,
pub span: u8,
pub lo2: u8,
pub span2: u8,
}

/// Two-stage 2-column AVX2 filter for `> 5` bytes/column: optional spill-free `6..8`-byte set +
/// narrow range skip (`has_fast`), confirmed by exact `<= 8` column pairs (`has_pair`).
#[derive(Clone, Copy, Debug)]
pub struct PairSet {
pub c0: u64,
pub c1: u64,
pub c2: u64,
pub c3: u64,
pub max_col: u64,
pub sa: [u8; 8],
pub n_set: u8,
pub lo: u8,
pub span: u8,
pub has_fast: bool,
pub pa: [u8; 8],
pub pb: [u8; 8],
pub pc: [u8; 8],
pub pd: [u8; 8],
pub fm0: u8,
pub fm1: u8,
pub has_pair: bool,
pub has_trip: bool,
}

/// Direct `std.simd.u8x32` 2- or 3-column filter for 2 or 3 non-empty branches (`min_len >= 2`).
#[derive(Clone, Copy, Debug)]
pub struct SmallPair {
pub c0: u64,
pub c1: u64,
pub c2: u64,
pub a0: u8,
pub b0: u8,
pub d0: u8,
pub a1: u8,
pub b1: u8,
pub d1: u8,
pub a2: u8,
pub b2: u8,
pub d2: u8,
pub fm0: u8,
pub fm1: u8,
pub two: bool,
pub has_c2: bool,
}

/// Two rarest columns where every branch of a small exact alternation holds the identical byte,
/// enabling single-byte 256B/iter and 2-byte 64B/iter AVX2 prefiltering via `prefilter.blood`.
#[derive(Clone, Copy, Debug)]
pub struct AltCommonPair {
pub k1: u64,
pub k2: u64,
pub c1: u8,
pub c2: u8,
pub c1_rare: bool,
}

/// Precomputed dispatch plan for a multi-literal alternation (`Engine.Literals` and `hint_plan`).
/// Direct `std.simd.u8x32` 2-column-first (or 1-column when `rare_c0`) exact filter for 4
/// non-empty branches (`min_len >= 2`), with optional lazy 3rd-column filtering on hits.
#[derive(Clone, Copy, Debug)]
pub struct SmallQuad {
pub c0: u64,
pub c1: u64,
pub c2: u64,
pub a0: u8,
pub b0: u8,
pub d0: u8,
pub a1: u8,
pub b1: u8,
pub d1: u8,
pub a2: u8,
pub b2: u8,
pub d2: u8,
pub a3: u8,
pub b3: u8,
pub d3: u8,
pub has_c2: bool,
pub rare_c0: bool,
}

#[derive(Clone, Debug)]
pub struct AltPlan {
pub needles: Vec<Vec<u8>>,
pub fold: bool,
pub min_len: u64,
pub slot: Vec<u8>,
pub set: Vec<u8>,
pub by_first_off: Vec<u32>,
pub by_first_idx: Vec<u32>,
pub common_pair: Option<AltCommonPair>,
pub small_pair: Option<SmallPair>,
pub small_quad: Option<SmallQuad>,
pub teddy: Option<heme_regex::Teddy>,
/// One Aho–Corasick pass over every arm (`> 64` arms, where Teddy's bucket tables stop).
/// Built from the same needles in alternation order, so leftmost-first and `-w` arm choice
/// match the scalar `alt_at` answer exactly.
pub wide: Option<heme_regex::AhoCorasick>,
pub set_range: Option<SetRange>,
pub set_range_alt: Option<SetRange>,
pub pair_set: Option<PairSet>,
pub range0: Option<AltSpan>,
pub range1: Option<AltSpan>,
pub col1: u64,
pub each: bool,
}

impl AltPlan {
/// Builds a reusable [[AltPlan]] from `needles`.
pub fn build(needles: &Vec<Vec<u8>>, fold: bool) -> AltPlan {
let mut set: Vec<u8> = Vec::new();
let mut slot: Vec<u8> = vec![0; 256];
let mut min_len_opt: Option<u64> = None;
let mut non_empty: u64 = 0;
for i in 0..needles.len() as u64 {
let h = &needles[i as usize];
if h.is_empty() {
continue;
}
non_empty = non_empty + 1;
if improves(h.len() as u64, min_len_opt) {
min_len_opt = Some(h.len() as u64);
}
let first: u8 = if fold {
h[0].to_ascii_lowercase()
} else {
h[0]
};
push_unique(&mut set, first);
let mark: u8 = if i < 254 {
(i + 1) as u8
} else {
255
};
slot[first as u64 as usize] = if slot[first as u64 as usize] == 0 {
mark
} else {
255
};
if fold {
let other: u8 = unfold_byte(first);
if other != first {
push_unique(&mut set, other);
slot[other as u64 as usize] = if slot[other as u64 as usize] == 0 {
mark
} else {
255
};
}
}
}
let min_len: u64 = if let Some(n) = min_len_opt {
n
} else {
0
};
let (by_first_off, by_first_idx) = build_first_byte_csr(needles, fold);
let common_pair: Option<AltCommonPair> = best_common_pair(needles, min_len, fold, non_empty);
let small_pair: Option<SmallPair> = if non_empty >= 2 && non_empty <= 3 && !set.is_empty() {
best_small_pair(needles, min_len, fold, non_empty, !matches!(common_pair, None))
} else {
None
};
let small_quad: Option<SmallQuad> = if !fold && non_empty == 4 && !set.is_empty() {
best_small_quad(needles, min_len, non_empty)
} else {
None
};
let each: bool = non_empty <= 3 && matches!(small_pair, None);
let mut teddy: Option<heme_regex::Teddy> = None;
let mut set_range: Option<SetRange> = None;
let mut set_range_alt: Option<SetRange> = None;
let mut pair_set: Option<PairSet> = None;
let mut range0: Option<AltSpan> = None;
let mut range1: Option<AltSpan> = None;
let mut col1: u64 = 0;
// Build Aho–Corasick first: when present, both `alt_next_dispatch` and `drive_alternation_plan`
// return through `alt_next_wide` and never read the narrow-plan tables below.
let wide: Option<heme_regex::AhoCorasick> = if non_empty > 64 {
build_wide(needles, fold)
} else {
None
};
if matches!(wide, None) && non_empty > 3 && !set.is_empty() {
set_range = best_set_range(needles, min_len, fold, None);
match set_range {
Some(first_sr) => { set_range_alt = best_set_range(needles, min_len, fold, Some(first_sr.set_col)); },
None => {
pair_set = best_pair_set(needles, min_len, fold);
},
}
teddy = build_regex_teddy(needles, fold, non_empty);
range0 = alt_span_col(needles, 0, fold, 3);
if matches!(range0, Some(_)) && min_len >= 2 {
let cap: u64 = if min_len < 8 {
min_len
} else {
8
};
let mut best_w: Option<u64> = None;
for c in 1..cap {
if let Some(sp) = alt_span_col(needles, c, fold, 1) && improves(sp.weight, best_w) {
best_w = Some(sp.weight);
range1 = Some(sp);
col1 = c;
}
}
}
}
AltPlan { needles: rt::clone_vec(needles), fold, min_len, slot, set, by_first_off, by_first_idx, common_pair, small_pair, small_quad, teddy, wide, set_range, set_range_alt, pair_set, range0, range1, col1, each }
}
}

/// Selects the two rarest columns shared verbatim by every needle in `needles` (`2..=16` non-empty
/// exact branches, `min_len >= 2`) when their combined `BYTE_FREQ` product is selective (`<= 65536`).
pub(crate) fn best_common_pair(needles: &Vec<Vec<u8>>, min_len: u64, fold: bool, non_empty: u64) -> Option<AltCommonPair> {
if fold || min_len < 2 || non_empty < 2 || non_empty > 16 || non_empty != needles.len() as u64 {
return None;
}
let h0 = &needles[0];
let mut k1: u64 = 0;
let mut c1: u8 = 0;
let mut f1: Option<u64> = None;
let mut k2: u64 = 0;
let mut c2: u8 = 0;
let mut f2: Option<u64> = None;
for c in 0..min_len {
let b: u8 = h0[c as usize];
let shared: bool = 'find_5: { for i in 1..needles.len() as u64 {
if (&needles[i as usize])[c as usize] != b {
break 'find_5 false;
}
}
true
 };
if !shared {
continue;
}
let f: u64 = heme_regex::BYTE_FREQ[b as u64 as usize] as u64;
if improves(f, f1) {
if matches!(f1, Some(_)) {
k2 = k1;
c2 = c1;
f2 = f1;
}
k1 = c;
c1 = b;
f1 = Some(f);
} else if improves(f, f2) {
k2 = c;
c2 = b;
f2 = Some(f);
}
}
if let Some(v1) = f1 && let Some(v2) = f2 && v1 * v2 <= 65536 {
Some(AltCommonPair { k1, k2, c1, c2, c1_rare: v1 <= 64 })
} else {
None
}
}

pub fn alt_next_dispatch(data: &[u8], p: u64, plan: &AltPlan, word: bool, mode: &mut u8, fp_streak: &mut u64) -> Option<Submatch> {
if matches!(plan.wide, Some(..)) {
return alt_next_wide(data, p, plan, word);
}
if *mode != 3 && let Some(cp) = plan.common_pair {
return alt_next_common_pair(data, p, cp, plan, word, mode, fp_streak);
}
if let Some(sp) = plan.small_pair {
return alt_next_small_pair(data, p, sp, plan, word);
}
if let Some(sq) = plan.small_quad {
return alt_next_quad_exact(data, p, sq, plan, word);
}
if let Some(td) = &plan.teddy {
return alt_next_teddy(data, p, td, plan, word);
}
if *mode == 0 {
match plan.set_range {
Some(sr) => return alt_next_set_range(data, p, sr, plan, word, mode, matches!(plan.set_range_alt, Some(_)), fp_streak),
None => match plan.pair_set {
Some(ps) => return alt_next_pair_set(data, p, ps, plan, word, mode, fp_streak),
None => { *mode = 2; },
},
}
}
if *mode == 1 {
match plan.set_range_alt {
Some(sr) => return alt_next_set_range(data, p, sr, plan, word, mode, false, fp_streak),
None => { *mode = 2; },
}
}
match plan.range0 {
Some(r0) => match plan.range1 {
Some(r1) => alt_next_range_pair(data, p, r0, r1, plan.col1, plan, word),
None => alt_next_range_one(data, p, r0, plan, word),
},
None => alt_next(data, p, plan, word),
}
}

pub(crate) fn alt_next_each(data: &[u8], cursor: u64, needles: &Vec<Vec<u8>>, cached: &mut Vec<u64>, fold: bool, word: bool) -> Option<Submatch> {
let mut best: u64 = data.len() as u64;
let mut width: u64 = 0;
for i in 0..needles.len() as u64 {
let h = &needles[i as usize];
if h.is_empty() {
continue;
}
let mut at: u64 = cached[i as usize];
if at == NO_POS || at < cursor {
let mut from: u64 = cursor;
at = data.len() as u64;
while from < data.len() as u64 {
let cand: u64 = find_lit(data, from, data.len() as u64, h, fold);
if cand >= data.len() as u64 {
break;
}
if !word || word_ok(data, cand, cand + h.len() as u64) {
at = cand;
break;
}
from = cand + 1;
}
cached[i as usize] = at;
}
if at < best {
best = at;
width = h.len() as u64;
}
}
if best >= data.len() as u64 {
None
} else {
Some(Submatch { start: best, end: best + width })
}
}

pub fn drive_alternation_plan<S: MatchSink>(data: &[u8], plan: &AltPlan, flags: MatchFlags, limit: Option<u64>, sink: &mut S) {
if budget_spent(limit) || plan.set.is_empty() {
return;
}
if let Some(cp) = plan.common_pair {
drive_common_pair(data, cp, plan, flags, limit, sink);
return;
}
if !flags.fold && let Some(sq) = plan.small_quad {
drive_small_quad(data, sq, plan, flags, limit, sink);
return;
}
if !plan.each && matches!(plan.small_pair, None) {
// 65+ arms: one Aho–Corasick pass answers every mode (human, -o, -c, -l, --json).
if let Some(_ac) = &plan.wide {
let mut p: u64 = 0;
while p < data.len() as u64 {
match alt_next_wide(data, p, plan, flags.word) {
None => break,
Some(sm) => {
p = sink.on_span(data, sm.start, sm.end, flags.spans, limit);
},
}
}
return;
}
if let Some(td) = &plan.teddy {
let mut p: u64 = 0;
if !flags.word {
while p < data.len() as u64 {
match td.find_at(data, p) {
None => break,
Some(mm) => {
p = sink.on_span(data, mm.lo, mm.hi, flags.spans, limit);
},
}
}
} else {
while p < data.len() as u64 {
match alt_next_teddy_word(data, p, td, plan) {
None => break,
Some(sm) => {
p = sink.on_span(data, sm.start, sm.end, flags.spans, limit);
},
}
}
}
return;
}
}
let mut cached: Vec<u64> = Vec::new();
if plan.each {
for _i in 0..plan.needles.len() as u64 {
cached.push(NO_POS);
}
}
let mut p: u64 = 0;
let mut mode: u8 = 0;
let mut fp_streak: u64 = 0;
while p < data.len() as u64 {
let found: Option<Submatch> = if plan.each {
alt_next_each(data, p, &plan.needles, &mut cached, plan.fold, flags.word)
} else {
alt_next_dispatch(data, p, plan, flags.word, &mut mode, &mut fp_streak)
};
match found {
None => break,
Some(sm) => {
p = sink.on_span(data, sm.start, sm.end, flags.spans, limit);
},
}
}
}
