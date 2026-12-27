//! `pkg/regex/pcre/prefilter/extract.blood`.
use crate::*;

/// Mutable accumulator for required-literal extraction.
#[derive(Clone, Debug)]
pub(crate) struct ReqAcc {
pub(crate) cur: Vec<u8>,
pub(crate) fmask: u64,
pub(crate) runs: Vec<PcreLitSpec>,
/// Last scalar of the pattern walked so far in this concatenation.
pub(crate) prev: EdgeMask,
/// Predecessor constraint captured when the current run started.
pub(crate) run_pre: ByteMask,
pub(crate) run_pre_ne: bool,
}

pub(crate) fn req_acc_new(prev: EdgeMask) -> ReqAcc {
ReqAcc { cur: Vec::new(), fmask: 0, runs: Vec::new(), prev, run_pre: MASK_ANY, run_pre_ne: false }
}

pub(crate) fn req_acc_flush(acc: &mut ReqAcc) {
if acc.cur.is_empty() {
return;
}
if (acc.runs.len() as u64) < PCRE_MAX_RUNS {
let mut lit: PcreLitSpec = pcre_lit_finish(rt::clone_vec(&acc.cur), acc.fmask);
lit.pre = acc.run_pre;
lit.pre_ne = acc.run_pre_ne;
acc.runs.push(lit);
}
acc.cur.clear();
acc.fmask = 0;
acc.run_pre = MASK_ANY;
acc.run_pre_ne = false;
}

pub(crate) fn req_acc_push_fixed(acc: &mut ReqAcc, fs: FixedScalar) {
if fs.width == 0 {
req_acc_flush(acc);
return;
}
if acc.cur.len() as u64 + fs.width > LITERAL_LIMIT {
req_acc_flush(acc);
acc.prev = EDGE_UNKNOWN;
}
if acc.cur.is_empty() {
acc.run_pre_ne = acc.prev.ne && !mask_is_any(acc.prev.mask);
acc.run_pre = if acc.run_pre_ne {
acc.prev.mask
} else {
MASK_ANY
};
}
literal_push(&mut acc.cur, &mut acc.fmask, fs);
}

/// Extract the trailing fixed literal of a `PosBehind` body (right-to-left, reversed at end).
pub(crate) fn pcre_extract_suffix_rev(ast: &PcreAst, sets: &Vec<Set>, node_id: u64, depth: u64, rev_b: &mut Vec<u8>, rev_f: &mut Vec<u8>) -> bool {
if depth >= PCRE_MAX_AST_DEPTH || rev_b.len() as u64 >= LITERAL_LIMIT {
return false;
}
match &ast.nodes[node_id as usize] {
Part::Nothing | Part::AtStart | Part::AtEnd | Part::LineStart(_) | Part::LineEnd(_) | Part::StartSearch | Part::EndTextOptNl(..) | Part::Not { .. } | Part::WordBound { .. } | Part::ResetStart | Part::Look { .. } => true,
Part::Sym(set) => {
let fs: FixedScalar = fixed_scalar(&sets[*set as usize]);
if fs.width == 0 || rev_b.len() as u64 + fs.width > LITERAL_LIMIT {
return false;
}
if fs.width == 1 {
rev_b.push(fs.scalar as u8);
rev_f.push(if fs.fold {
1
} else {
0
});
} else {
let mut tmp: Vec<u8> = Vec::with_capacity(4);
literal_push_scalar(fs.scalar, &mut tmp);
let mut k: u64 = tmp.len() as u64;
while k > 0 {
k -= 1;
rev_b.push(tmp[k as usize]);
rev_f.push(0);
}
}
true
},
Part::Capture { body, .. } | Part::Atomic(body) => {
pcre_extract_suffix_rev(ast, sets, *body, depth + 1, rev_b, rev_f)
},
Part::Series(kids) => {
let mut i: u64 = kids.len() as u64;
while i > 0 {
i -= 1;
if !pcre_extract_suffix_rev(ast, sets, kids[i as usize], depth + 1, rev_b, rev_f) {
return false;
}
}
true
},
Part::Repeat { body, min, max, .. } => {
if *min == 0 {
return false;
}
if *min == 1 && *max == 1 {
return pcre_extract_suffix_rev(ast, sets, *body, depth + 1, rev_b, rev_f);
}
let reps: u64 = if *min > 16 {
16
} else {
*min
};
for _r in 0..reps {
if !pcre_extract_suffix_rev(ast, sets, *body, depth + 1, rev_b, rev_f) {
return false;
}
}
*min == *max && reps == *min
},
Part::Choice(..) | Part::Backref { .. } | Part::Grapheme => false,
}
}

/// Extract a trailing fixed literal from any `PosBehind` at offset 0 of `node_id`.
pub(crate) fn pcre_extract_behind_lit(ast: &PcreAst, sets: &Vec<Set>, node_id: u64, depth: u64, best_b: &mut Vec<u8>, best_f: &mut u64) -> bool {
if depth >= PCRE_MAX_AST_DEPTH {
return false;
}
match &ast.nodes[node_id as usize] {
Part::Nothing | Part::AtStart | Part::AtEnd | Part::LineStart(_) | Part::LineEnd(_) | Part::StartSearch | Part::EndTextOptNl(..) | Part::Not { .. } | Part::WordBound { .. } | Part::ResetStart => true,
Part::Capture { body, .. } | Part::Atomic(body) => {
pcre_extract_behind_lit(ast, sets, *body, depth + 1, best_b, best_f)
},
Part::Look { kind, body } => {
if matches!(*kind, PcreLookKind::PosBehind) {
let mut rb: Vec<u8> = Vec::new();
let mut rf: Vec<u8> = Vec::new();
let _ = pcre_extract_suffix_rev(ast, sets, *body, depth + 1, &mut rb, &mut rf);
if rb.len() > best_b.len() {
best_b.clear();
*best_f = 0;
let mut i: u64 = rb.len() as u64;
while i > 0 {
i -= 1;
let idx: u64 = best_b.len() as u64;
best_b.push(rb[i as usize]);
if rf[i as usize] != 0 {
*best_f |= 1u64 << idx;
}
}
}
}
true
},
Part::Series(kids) => {
for i in 0..kids.len() as u64 {
if !pcre_extract_behind_lit(ast, sets, kids[i as usize], depth + 1, best_b, best_f) {
return false;
}
}
true
},
_ => false,
}
}

/// Collect all sound required literal runs from `node_id` (main body, `PosAhead`, `PosBehind`, `\K`).
/// Never descends into `NegAhead`, `NegBehind`, optional quantifiers (`min == 0`), or `Backref`.
pub(crate) fn pcre_collect_reqs(ast: &PcreAst, sets: &Vec<Set>, node_id: u64, depth: u64, acc: &mut ReqAcc) {
if depth >= PCRE_MAX_AST_DEPTH {
req_acc_flush(acc);
acc.prev = EDGE_UNKNOWN;
return;
}
let tail = pf_edge(&ast.nodes, sets, node_id, EdgeSide::Tail, depth);
match &ast.nodes[node_id as usize] {
Part::Nothing | Part::AtStart | Part::AtEnd | Part::LineStart(_) | Part::LineEnd(_) | Part::StartSearch | Part::EndTextOptNl(..) | Part::Not { .. } | Part::WordBound { .. } | Part::ResetStart => {},
Part::Sym(set) => {
let fs: FixedScalar = fixed_scalar(&sets[*set as usize]);
req_acc_push_fixed(acc, fs);
},
Part::Capture { body, .. } | Part::Atomic(body) => {
pcre_collect_reqs(ast, sets, *body, depth + 1, acc);
},
Part::Series(kids) => {
for i in 0..kids.len() as u64 {
pcre_collect_reqs(ast, sets, kids[i as usize], depth + 1, acc);
}
},
Part::Repeat { body, min, max, .. } => {
if *min == 0 {
req_acc_flush(acc);
} else if *min == 1 && *max == 1 {
pcre_collect_reqs(ast, sets, *body, depth + 1, acc);
} else {
let saved: EdgeMask = acc.prev;
// A later iteration's body starts after the previous iteration's tail, not after
// the outer prefix, so runs at the body start get no predecessor constraint.
if *max != 1 {
acc.prev = EDGE_UNKNOWN;
}
pcre_collect_reqs(ast, sets, *body, depth + 1, acc);
acc.prev = saved;
let mut single_sym: bool = false;
if *min > 1 {
if let Part::Sym(set) = &ast.nodes[*body as usize] {
let fs: FixedScalar = fixed_scalar(&sets[*set as usize]);
if fs.width != 0 {
single_sym = true;
let extra: u64 = if *min - 1 > 15 {
15
} else {
*min - 1
};
for _k in 0..extra {
req_acc_push_fixed(acc, fs);
}
}
}
}
if *max > *min || *min > 16 || (*min > 1 && !single_sym) {
req_acc_flush(acc);
}
}
},
Part::Look { kind, body } => {
if matches!(*kind, PcreLookKind::PosAhead) && !acc.cur.is_empty() && (acc.cur.len() as u64) < LITERAL_LIMIT && (acc.runs.len() as u64) < PCRE_MAX_RUNS {
let ahead = literal_prefix(&ast.nodes, sets, *body, depth + 1, LiteralUse::Probe);
let ap_b = &ahead.bytes[..];
let ap_f = ahead.fmask;
if !ap_b.is_empty() {
let mut jb: Vec<u8> = rt::clone_vec(&acc.cur);
let mut jf: u64 = acc.fmask;
literal_append_masked(&mut jb, &mut jf, ap_b, ap_f);
let mut lit: PcreLitSpec = pcre_lit_finish(jb, jf);
lit.pre = acc.run_pre;
lit.pre_ne = acc.run_pre_ne;
acc.runs.push(lit);
}
}
if matches!(*kind, PcreLookKind::PosAhead | PcreLookKind::PosBehind) {
let mut sub_acc: ReqAcc = req_acc_new(if matches!(*kind, PcreLookKind::PosAhead) {
acc.prev
} else {
EDGE_UNKNOWN
});
pcre_collect_reqs(ast, sets, *body, depth + 1, &mut sub_acc);
req_acc_flush(&mut sub_acc);
for i in 0..sub_acc.runs.len() as u64 {
if (acc.runs.len() as u64) < PCRE_MAX_RUNS {
acc.runs.push(pcre_lit_clone(&sub_acc.runs[i as usize]));
}
}
}
},
Part::Choice(kids) => {
req_acc_flush(acc);
if kids.len() >= 2 {
let prefix = literal_prefix(&ast.nodes, sets, node_id, depth, LiteralUse::Probe);
if !prefix.bytes.is_empty() && (acc.runs.len() as u64) < PCRE_MAX_RUNS {
acc.runs.push(pcre_lit_finish(prefix.bytes, prefix.fmask));
}
}
},
Part::Backref { .. } | Part::Grapheme => {
req_acc_flush(acc);
},
}
acc.prev = edge_combine(tail, acc.prev);
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PcreMinSpan {
pub(crate) consumed: u64,
pub(crate) needed: u64,
pub(crate) behind: u64,
pub(crate) max_consumed: u64,
}

/// Byte floors before and after a match start. A lookahead needs input without consuming
/// it. Only a prefix's *maximum* consumption can safely discount a later lookbehind:
/// `a?(?<=a)` may consume the whole assertion even though its minimum prefix is empty.
pub(crate) fn pcre_min_span(ast: &PcreAst, sets: &Vec<Set>, node_id: u64, visiting: u64, depth: u64) -> PcreMinSpan {
if depth >= PCRE_MAX_AST_DEPTH {
return PcreMinSpan { max_consumed: u64::MAX, consumed: 0, needed: 0, behind: 0 };
}
match &ast.nodes[node_id as usize] {
Part::Nothing | Part::AtStart | Part::AtEnd | Part::LineStart(_) | Part::LineEnd(_) | Part::StartSearch | Part::EndTextOptNl(..) | Part::Not { .. } | Part::WordBound { .. } | Part::ResetStart => PcreMinSpan { consumed: 0, needed: 0, behind: 0, max_consumed: 0 },
Part::Look { kind, body } => {
if matches!(*kind, PcreLookKind::PosAhead) {
let b = pcre_min_span(ast, sets, *body, visiting, depth + 1);
PcreMinSpan { needed: b.needed, behind: b.behind, consumed: 0, max_consumed: 0 }
} else if matches!(*kind, PcreLookKind::PosBehind) {
PcreMinSpan { behind: pcre_width(ast, sets, *body, WidthUnit::Bytes, visiting, depth + 1).min, consumed: 0, needed: 0, max_consumed: 0 }
} else {
PcreMinSpan { consumed: 0, needed: 0, behind: 0, max_consumed: 0 }
}
},
Part::Sym(set) => {
// Exact byte bounds: a byte-mode `(?-u)` class spends one byte, and a class holding a
// wide scalar beside a raw byte is not monotonic in `utf8_width` over its ranges.
let b: ByteBounds = set_byte_bounds(&sets[*set as usize]);
if b.dead {
return PcreMinSpan { consumed: 0, needed: 0, behind: 0, max_consumed: 0 };
}
PcreMinSpan { consumed: b.min, needed: b.min, max_consumed: b.max, behind: 0 }
},
Part::Grapheme => PcreMinSpan { consumed: 1, needed: 1, max_consumed: u64::MAX, behind: 0 },
Part::Capture { body, .. } | Part::Atomic(body) => {
pcre_min_span(ast, sets, *body, visiting, depth + 1)
},
Part::Series(kids) => {
let mut span = PcreMinSpan { consumed: 0, needed: 0, behind: 0, max_consumed: 0 };
for i in 0..kids.len() as u64 {
let cs = pcre_min_span(ast, sets, kids[i as usize], visiting, depth + 1);
let req = pat_saturating_add(span.consumed, cs.needed);
if req > span.needed {
span.needed = req;
}
if cs.behind > span.max_consumed {
let before = cs.behind - span.max_consumed;
if before > span.behind {
span.behind = before;
}
}
span.consumed = pat_saturating_add(span.consumed, cs.consumed);
span.max_consumed = pat_saturating_add(span.max_consumed, cs.max_consumed);
}
span
},
Part::Choice(kids) => {
if kids.is_empty() {
return PcreMinSpan { consumed: 0, needed: 0, behind: 0, max_consumed: 0 };
}
let mut span = pcre_min_span(ast, sets, kids[0], visiting, depth + 1);
for i in 1..kids.len() as u64 {
let cs = pcre_min_span(ast, sets, kids[i as usize], visiting, depth + 1);
if cs.consumed < span.consumed {
span.consumed = cs.consumed;
}
if cs.needed < span.needed {
span.needed = cs.needed;
}
if cs.behind < span.behind {
span.behind = cs.behind;
}
if cs.max_consumed > span.max_consumed {
span.max_consumed = cs.max_consumed;
}
}
span
},
Part::Repeat { body, min, max, .. } => {
let bs = pcre_min_span(ast, sets, *body, visiting, depth + 1);
let max_consumed = pat_saturating_mul(*max, bs.max_consumed);
if *min == 0 {
return PcreMinSpan { max_consumed, consumed: 0, needed: 0, behind: 0 };
}
let consumed = pat_saturating_mul(*min, bs.consumed);
let needed = pat_saturating_add(pat_saturating_mul(*min - 1, bs.consumed), bs.needed);
PcreMinSpan { consumed, needed, behind: bs.behind, max_consumed }
},
Part::Backref { .. } => {
let c: u64 = pcre_width(ast, sets, node_id, WidthUnit::Bytes, visiting, depth).min;
PcreMinSpan { consumed: c, needed: c, max_consumed: u64::MAX, behind: 0 }
},
}
}

pub(crate) fn pcre_pos_masks_empty() -> PcrePosMasks {
PcrePosMasks { len: 0, m0: MASK_ANY, m1: MASK_ANY, m2: MASK_ANY, m3: MASK_ANY }
}

#[inline]
pub(crate) fn pcre_pos_masks_get(pm: PcrePosMasks, idx: u64) -> ByteMask {
if idx == 0 {
pm.m0
} else if idx == 1 {
pm.m1
} else if idx == 2 {
pm.m2
} else {
pm.m3
}
}

pub(crate) fn pcre_pos_masks_set(pm: &mut PcrePosMasks, idx: u64, m: ByteMask) {
if idx == 0 {
pm.m0 = m;
} else if idx == 1 {
pm.m1 = m;
} else if idx == 2 {
pm.m2 = m;
} else if idx == 3 {
pm.m3 = m;
}
}

pub(crate) fn pcre_pos_masks_intersect(a: PcrePosMasks, b: PcrePosMasks) -> PcrePosMasks {
let mut out: PcrePosMasks = a;
if b.len > out.len {
out.len = b.len;
}
let n: u64 = out.len as u64;
for i in 0..n {
let ma: ByteMask = if i < a.len as u64 {
pcre_pos_masks_get(a, i)
} else {
MASK_ANY
};
let mb: ByteMask = if i < b.len as u64 {
pcre_pos_masks_get(b, i)
} else {
MASK_ANY
};
pcre_pos_masks_set(&mut out, i, mask_intersect(ma, mb));
}
out
}

/// Extract up to 4 fixed-offset pure-ASCII `ByteMask`s starting at offset 0 of `node_id`.
pub(crate) fn pcre_extract_pos_masks_walk(ast: &PcreAst, sets: &Vec<Set>, node_id: u64, depth: u64, pm: &mut PcrePosMasks) -> bool {
if depth >= PCRE_MAX_AST_DEPTH || pm.len >= 4 {
return false;
}
match &ast.nodes[node_id as usize] {
Part::Nothing | Part::AtStart | Part::AtEnd | Part::LineStart(_) | Part::LineEnd(_) | Part::StartSearch | Part::EndTextOptNl(..) | Part::Not { .. } | Part::WordBound { .. } | Part::ResetStart => true,
Part::Capture { body, .. } | Part::Atomic(body) => {
pcre_extract_pos_masks_walk(ast, sets, *body, depth + 1, pm)
},
Part::Look { kind, body } => {
if matches!(*kind, PcreLookKind::PosAhead) && pm.len == 0 {
let mut sub: PcrePosMasks = pcre_pos_masks_empty();
let _ = pcre_extract_pos_masks_walk(ast, sets, *body, depth + 1, &mut sub);
if sub.len > 0 {
*pm = sub;
return false;
}
}
true
},
Part::Sym(set) => {
let m: ByteMask = set_to_mask(&sets[*set as usize]);
if m.wide || mask_is_empty(m) {
return false;
}
let idx: u64 = pm.len as u64;
pcre_pos_masks_set(pm, idx, m);
pm.len += 1;
true
},
Part::Repeat { body, min, max, .. } => {
if *min == 0 {
return false;
}
if let Part::Sym(set) = &ast.nodes[*body as usize] {
let m: ByteMask = set_to_mask(&sets[*set as usize]);
if m.wide || mask_is_empty(m) {
return false;
}
let fill: u64 = if *min > 4 {
4
} else {
*min
};
for _i in 0..fill {
if pm.len >= 4 {
break;
}
let idx: u64 = pm.len as u64;
pcre_pos_masks_set(pm, idx, m);
pm.len += 1;
}
return *min == *max && *min <= 4;
}
if *min == 1 && *max == 1 {
return pcre_extract_pos_masks_walk(ast, sets, *body, depth + 1, pm);
}
false
},
Part::Series(kids) => {
let mut ahead_pm: PcrePosMasks = pcre_pos_masks_empty();
for i in 0..kids.len() as u64 {
let k: u64 = kids[i as usize];
if pm.len == 0 {
if let Part::Look { kind, body } = &ast.nodes[k as usize] {
if matches!(*kind, PcreLookKind::PosAhead) {
let mut sub: PcrePosMasks = pcre_pos_masks_empty();
let _ = pcre_extract_pos_masks_walk(ast, sets, *body, depth + 1, &mut sub);
if sub.len > 0 {
ahead_pm = pcre_pos_masks_intersect(ahead_pm, sub);
}
}
continue;
}
}
if matches!(ast.nodes[k as usize], Part::Look { .. }) {
continue;
}
if !pcre_extract_pos_masks_walk(ast, sets, k, depth + 1, pm) {
if ahead_pm.len > 0 {
*pm = pcre_pos_masks_intersect(*pm, ahead_pm);
}
return false;
}
}
let unconsumed_ahead: bool = ahead_pm.len > pm.len;
if ahead_pm.len > 0 {
*pm = pcre_pos_masks_intersect(*pm, ahead_pm);
}
!unconsumed_ahead
},
Part::Choice(..) | Part::Backref { .. } | Part::Grapheme => false,
}
}

/// Fast check of `pm` (offsets `0..pm.len`) at `d[at..]`.
#[inline]
pub(crate) fn pcre_pos_masks_ok(pm: PcrePosMasks, d: &[u8], at: u64) -> bool {
let n: u64 = pm.len as u64;
if n == 0 {
return true;
}
if d.len() as u64 - at < n {
return false;
}
if !pm.m0.allows(d[at as usize]) {
return false;
}
if n >= 2 && !pm.m1.allows(d[(at + 1) as usize]) {
return false;
}
if n >= 3 && !pm.m2.allows(d[(at + 2) as usize]) {
return false;
}
if n >= 4 && !pm.m3.allows(d[(at + 3) as usize]) {
return false;
}
true
}

/// Detect a leading positive word boundary at offset 0 of this node.
pub(crate) fn pcre_leading_word_bound(ast: &PcreAst, node_id: u64, depth: u64) -> Option<u32> {
if depth >= PCRE_MAX_AST_DEPTH {
return None;
}
match &ast.nodes[node_id as usize] {
Part::WordBound { set, kind } => if matches!(*kind, WordBoundKind::Boundary) {
Some(*set as u32)
} else {
None
},
Part::Capture { body, .. } | Part::Atomic(body) => pcre_leading_word_bound(ast, *body, depth + 1),
Part::Series(kids) => {
for i in 0..kids.len() as u64 {
let k: u64 = kids[i as usize];
match &ast.nodes[k as usize] {
Part::Nothing | Part::AtStart | Part::AtEnd | Part::LineStart(_) | Part::LineEnd(_) | Part::StartSearch | Part::EndTextOptNl(..) | Part::Not { .. } | Part::ResetStart | Part::Look { .. } => continue,
Part::WordBound { set, kind } => {
if matches!(*kind, WordBoundKind::Boundary) {
return Some(*set as u32);
}
continue;
},
_ => return pcre_leading_word_bound(ast, k, depth + 1),
}
}
None
},
_ => None,
}
}

/// ASCII bitmask for standard `[A-Za-z0-9_]` (`0..9` in `lo`, `A..Z`, `_`, `a..z` in `hi`).
pub(crate) const PCRE_ASCII_WORD_LO: u64 = 0x03ff_0000_0000_0000;

pub(crate) const PCRE_ASCII_WORD_HI: u64 = 0x07ff_fffe_87ff_fffe;

/// Check whether `s` has standard ASCII word bits `[A-Za-z0-9_]`.
#[inline]
pub(crate) fn pcre_is_std_word_ascii(s: &PcreSet) -> bool {
s.ascii_lo == PCRE_ASCII_WORD_LO && s.ascii_hi == PCRE_ASCII_WORD_HI
}

/// Find the earliest offset `>= from` in `d` where a `\b` + ASCII-word start (or any non-ASCII byte
/// boundary adjacent to `pos`) occurs, using 32-byte AVX2 SIMD.
/// 100% Unicode-sound: any byte `>= 128` or preceded by a byte `>= 128` is conservatively returned.
// Wrapping lane subtractions (`((v | 32) - 97) <= 25`, `(v - 48) <= 9`) classify ASCII ranges.
pub(crate) fn pcre_next_word_start(d: &[u8], from: u64) -> u64 {
let n: u64 = d.len() as u64;
if from >= n {
return n;
}
let mut at: u64 = from;
let mut prev_word: u32 = if at > 0 && is_ascii_word_byte(d[at.wrapping_sub(1) as usize]) {
1
} else {
0
};
let mut prev_wide: u32 = if at > 0 && d[at.wrapping_sub(1) as usize] >= 128 {
1
} else {
0
};
while n.wrapping_sub(at) >= 32 {
let v: U8x32 = U8x32::load(d, at as usize);
let alpha: M8x32 = ((v | U8x32::splat(32u8)) - U8x32::splat(97u8)).le(U8x32::splat(25u8));
let digit: M8x32 = (v - U8x32::splat(48u8)).le(U8x32::splat(9u8));
let under: M8x32 = v.eq(U8x32::splat(95u8));
let wm: u32 = (alpha | digit | under).bitmask();
let wide: u32 = v.ge(U8x32::splat(128u8)).bitmask();
let prev_w: u32 = (wm << 1u32) | prev_word;
let prev_hi: u32 = (wide << 1u32) | prev_wide;
let cand: u32 = (wm & !prev_w) | wide | prev_hi;
if cand != 0 {
return at.wrapping_add((cand as u64).trailing_zeros() as u64);
}
prev_word = wm >> 31u32;
prev_wide = wide >> 31u32;
at = at.wrapping_add(32);
}
while at < n {
let b: u8 = d[at as usize];
if b >= 128 || prev_wide != 0 {
return at;
}
let is_w: bool = is_ascii_word_byte(b);
if is_w && prev_word == 0 {
return at;
}
prev_word = if is_w {
1
} else {
0
};
prev_wide = 0;
at = at.wrapping_add(1);
}
n
}

/// Try to extract top-level `AltLits` when `node_id` is a `Choice` of `2..=8` branches and every
/// branch has a sound required literal.
pub(crate) fn pcre_extract_alt_lits(ast: &PcreAst, sets: &Vec<Set>, node_id: u64, depth: u64) -> Option<Vec<PcreLitSpec>> {
if depth >= PCRE_MAX_AST_DEPTH {
return None;
}
match &ast.nodes[node_id as usize] {
Part::Capture { body, .. } | Part::Atomic(body) => pcre_extract_alt_lits(ast, sets, *body, depth + 1),
Part::Series(kids) => {
if kids.len() == 1 {
pcre_extract_alt_lits(ast, sets, kids[0], depth + 1)
} else {
None
}
},
Part::Choice(kids) => {
if kids.len() < 2 || kids.len() as u64 > PCRE_MAX_ALT_LITS {
return None;
}
let mut out: Vec<PcreLitSpec> = Vec::with_capacity(kids.len());
for i in 0..kids.len() as u64 {
let mut acc: ReqAcc = req_acc_new(EDGE_EMPTY);
pcre_collect_reqs(ast, sets, kids[i as usize], depth + 1, &mut acc);
req_acc_flush(&mut acc);
if acc.runs.is_empty() {
return None;
}
let mut best_i: u64 = 0;
for j in 1..acc.runs.len() as u64 {
if acc.runs[j as usize].score < acc.runs[best_i as usize].score {
best_i = j;
}
}
out.push(pcre_lit_clone(&acc.runs[best_i as usize]));
}
Some(out)
},
_ => None,
}
}

/// Extract the full sound `PcrePlan` from a parsed `PcreAst` and its deduplicated `Set`s.
pub(crate) fn pcre_extract_plan(ast: &PcreAst, sets: &Vec<Set>, pcre_sets: &Vec<PcreSet>, root: u64, anchored: bool) -> PcrePlan {
// 1. Collect all required literal runs (body, PosAhead, PosBehind, \K).
let mut acc: ReqAcc = req_acc_new(EDGE_EMPTY);
pcre_collect_reqs(ast, sets, root, 0, &mut acc);
req_acc_flush(&mut acc);
// 2. Extract exact prefix literal at offset 0 and fixed PosBehind trailing literal before offset 0.
let prefix = literal_prefix(&ast.nodes, sets, root, 0, LiteralUse::Probe);
let pref_b = prefix.bytes;
let pref_f = prefix.fmask;
let mut beh_b: Vec<u8> = Vec::new();
let mut beh_f: u64 = 0;
let _ = pcre_extract_behind_lit(ast, sets, root, 0, &mut beh_b, &mut beh_f);
// Combine `behind_lit + prefix_lit` when both exist (e.g. `(?<=struct )pcre` -> `"truct pcre"`).
let mut comb_b: Vec<u8> = Vec::new();
let mut comb_f: u64 = 0;
let mut comb_shift: u64 = 0;
if !beh_b.is_empty() && !pref_b.is_empty() && (beh_b.len() as u64 + pref_b.len() as u64) <= LITERAL_LIMIT {
literal_append_masked(&mut comb_b, &mut comb_f, &beh_b, beh_f);
literal_append_masked(&mut comb_b, &mut comb_f, &pref_b, pref_f);
comb_shift = beh_b.len() as u64;
// Also add the combined literal as a candidate required literal!
if (acc.runs.len() as u64) < PCRE_MAX_RUNS {
acc.runs.push(pcre_lit_finish(rt::clone_vec(&comb_b), comb_f));
}
}
// 3. Pick best (rarest) `req1` and distinct second-best `req2` from `acc.runs`.
let mut best1: Option<u64> = None;
for i in 0..acc.runs.len() as u64 {
let better: bool = match best1 {
None => true,
Some(b1) => acc.runs[i as usize].score < acc.runs[b1 as usize].score,
};
if better {
best1 = Some(i);
}
}
let mut best2: Option<u64> = None;
if let Some(b1) = best1 {
for i in 0..acc.runs.len() as u64 {
if i == b1 {
continue;
}
// Skip duplicate identical byte slices so req2 actually adds filtering power.
if literal_eq_masked(&acc.runs[b1 as usize].bytes, acc.runs[b1 as usize].fmask, &acc.runs[i as usize].bytes, acc.runs[i as usize].fmask) {
continue;
}
let better: bool = match best2 {
None => true,
Some(b2) => acc.runs[i as usize].score < acc.runs[b2 as usize].score,
};
if better {
best2 = Some(i);
}
}
}
// 4. Compute start edge mask, 4-byte pos masks, and minimum byte lengths.
let start_edge = pf_edge(&ast.nodes, sets, root, EdgeSide::Start, 0);
let start_mask: ByteMask = if start_edge.ne {
start_edge.mask
} else {
MASK_ANY
};
let mut pos_masks: PcrePosMasks = pcre_pos_masks_empty();
let _ = pcre_extract_pos_masks_walk(ast, sets, root, 0, &mut pos_masks);
let span = pcre_min_span(ast, sets, root, 0, 0);
let min_match_bytes = span.needed;
let min_behind_bytes = span.behind;
let mut min_line_bytes: u64 = pat_saturating_add(min_behind_bytes, min_match_bytes);
if let Some(b1) = best1 {
if acc.runs[b1 as usize].bytes.len() as u64 > min_line_bytes {
min_line_bytes = acc.runs[b1 as usize].bytes.len() as u64;
}
}
// 5. Compute ASCII start `SkipKind` (plus 3-byte `s`/`S`/`ſ` or `k`/`K`/`K` twin check).
let mut start_skip: SkipKind = edge_to_ascii_skip(start_edge);
if start_edge.ne && start_edge.mask.wide {
// Check if start is a single Sym matching exact `s`/`S`/`ſ` or `k`/`K`/`K`.
if let Part::Sym(set) = &ast.nodes[root as usize] {
start_skip = literal_twin(&sets[*set as usize]);
}
}
let has_beh: bool = !beh_b.is_empty();
// Check before transferring the prefix into the start scanner. Only an equal
// byte sequence with an identical fold mask proves a line-start constraint.
let mut at_line_start = false;
if anchored && !has_beh {
if let Some(b1) = best1 {
at_line_start = literal_eq_masked(&pref_b, pref_f, &acc.runs[b1 as usize].bytes, acc.runs[b1 as usize].fmask);
}
}
let mut start_scan: PcreStartScan = PcreStartScan::None;
if !anchored {
if !comb_b.is_empty() {
start_scan = PcreStartScan::Lit { lit: pcre_lit_finish(comb_b, comb_f), behind_shift: comb_shift };
} else if !pref_b.is_empty() && beh_b.is_empty() {
start_scan = PcreStartScan::Lit { lit: pcre_lit_finish(pref_b, pref_f), behind_shift: 0 };
} else if !beh_b.is_empty() {
let bshift: u64 = beh_b.len() as u64;
start_scan = PcreStartScan::Lit { lit: pcre_lit_finish(beh_b, beh_f), behind_shift: bshift };
} else if !matches!(start_skip, SkipKind::None) {
start_scan = PcreStartScan::Skip(start_skip);
} else if let Some(ws_id) = pcre_leading_word_bound(ast, root, 0) {
let ws = &pcre_sets[ws_id as u64 as usize];
if pcre_is_std_word_ascii(ws) && start_edge.ne && (start_edge.mask.lo | start_edge.mask.hi) != 0 && (start_edge.mask.lo & !PCRE_ASCII_WORD_LO) == 0 && (start_edge.mask.hi & !PCRE_ASCII_WORD_HI) == 0 {
start_scan = PcreStartScan::WordStart(ws_id);
}
}
}
// 7. Choose whole-buffer candidate prefilter `PcreBufPf` (for `bgrep -P`).
let mut buf_pf: PcreBufPf = PcreBufPf::None;
if let Some(b1) = best1 {
let req1: PcreLitSpec = pcre_lit_clone(&acc.runs[b1 as usize]);
if let Some(b2) = best2 {
let req2: PcreLitSpec = pcre_lit_clone(&acc.runs[b2 as usize]);
buf_pf = PcreBufPf::Lit2 { req1, req2, at_line_start };
} else {
buf_pf = PcreBufPf::Lit1 { req: req1, at_line_start };
}
} else if let Some(alits) = pcre_extract_alt_lits(ast, sets, root, 0) {
let mut any_nl: bool = false;
let mut any_cr: bool = false;
for i in 0..alits.len() as u64 {
if alits[i as usize].has_nl {
any_nl = true;
}
if alits[i as usize].has_cr {
any_cr = true;
}
}
buf_pf = PcreBufPf::AltLits { lits: alits, any_nl, any_cr };
} else if !matches!(start_skip, SkipKind::None) {
buf_pf = PcreBufPf::StartSkip(start_skip);
}
PcrePlan { start_scan, start_mask, pos_masks, min_match_bytes, min_behind_bytes, min_line_bytes, buf_pf, anchor: pcre_run_anchor_none() }
}
