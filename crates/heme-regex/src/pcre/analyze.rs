//! `pkg/regex/pcre/analyze.blood`.
use crate::*;

/// Scalar width bounds of an AST subtree for lookbehind validation and execution.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WidthBounds {
pub(crate) min: u64,
pub(crate) max: u64,
pub(crate) bounded: bool,
}

/// Which unit `pcre_width` counts: one UTF-8 scalar, or one byte. A one-byte raw `(?-u)` code
/// beside a multi-byte scalar breaks any monotonic `utf8_width` guess, so byte units measure every
/// atom exactly through `set_byte_bounds`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum WidthUnit {
Scalars,
Bytes,
}

/// Compute `[min, max]` width of `node_id` in `unit`, failing closed to `bounded = false` on
/// cycles/overflow. A subtree bounded in scalars is bounded in bytes too, at no more than four
/// times as many (except `\X`), so one recursion serves both readings.
pub(crate) fn pcre_width(ast: &PcreAst, sets: &Vec<Set>, node_id: u64, unit: WidthUnit, visiting: u64, depth: u64) -> WidthBounds {
if depth >= PCRE_MAX_AST_DEPTH {
return WidthBounds { min: 0, max: 0, bounded: false };
}
match &ast.nodes[node_id as usize] {
Part::Nothing | Part::AtStart | Part::AtEnd | Part::LineStart(_) | Part::LineEnd(_) | Part::StartSearch | Part::EndTextOptNl(..) | Part::Not { .. } | Part::WordBound { .. } | Part::Look { .. } | Part::ResetStart => {
WidthBounds { min: 0, max: 0, bounded: true }
},
Part::Sym(set) => {
if matches!(unit, WidthUnit::Scalars) {
WidthBounds { min: 1, max: 1, bounded: true }
} else {
let b: ByteBounds = set_byte_bounds(&sets[*set as usize]);
if b.dead {
WidthBounds { min: 0, max: 0, bounded: true }
} else {
WidthBounds { min: b.min, max: b.max, bounded: true }
}
}
},
Part::Grapheme => WidthBounds { min: 1, max: 0, bounded: false },
Part::Capture { body, .. } | Part::Atomic(body) => pcre_width(ast, sets, *body, unit, visiting, depth + 1),
Part::Backref { idx, icase, unicode } => {
let g: u64 = *idx as u64;
if g == 0 || g > ast.group_bodies.len() as u64 || g > 64 {
return WidthBounds { min: 0, max: 0, bounded: false };
}
let bit: u64 = 1u64 << (g - 1);
if (visiting & bit) != 0 {
return WidthBounds { min: 0, max: 0, bounded: false };
}
let Some(gb) = ast.group_bodies[(g - 1) as usize] else {
return WidthBounds { min: 0, max: 0, bounded: false };
};
if matches!(unit, WidthUnit::Bytes) && *icase && *unicode {
// Under Unicode case folding `\1` need not spell the captured bytes: a slice of
// `bw.min` bytes decodes to as few as `(bw.min + 3) / 4` scalars (`'k'` 1B <->
// `'\u212a'` 3B, `'s'` 1B <-> `'\u017f'` 2B), and each of at most `sw.max` scalars
// spells at most four bytes back.
let sw: WidthBounds = pcre_width(ast, sets, gb, WidthUnit::Scalars, visiting | bit, depth + 1);
let mn: u64 = if pcre_ast_raw_bytes(ast, sets, gb, visiting | bit, depth + 1) {
let bw: WidthBounds = pcre_width(ast, sets, gb, WidthUnit::Bytes, visiting | bit, depth + 1);
pat_saturating_add(bw.min, 3) / 4
} else {
sw.min
};
let mx: u64 = pat_saturating_mul(sw.max, 4);
return WidthBounds { min: mn, max: mx, bounded: sw.bounded && mx <= PCRE_MAX_LOOKBEHIND * 4 };
}
pcre_width(ast, sets, gb, unit, visiting | bit, depth + 1)
},
Part::Series(kids) => {
let mut mn: u64 = 0;
let mut mx: u64 = 0;
let mut ok: bool = true;
for i in 0..kids.len() as u64 {
let w: WidthBounds = pcre_width(ast, sets, kids[i as usize], unit, visiting, depth + 1);
mn = pat_saturating_add(mn, w.min);
if !w.bounded {
ok = false;
} else {
mx = pat_saturating_add(mx, w.max);
}
}
WidthBounds { min: mn, max: mx, bounded: ok }
},
Part::Choice(kids) => {
if kids.is_empty() {
return WidthBounds { min: 0, max: 0, bounded: true };
}
let first: WidthBounds = pcre_width(ast, sets, kids[0], unit, visiting, depth + 1);
let mut mn: u64 = first.min;
let mut mx: u64 = first.max;
let mut ok: bool = first.bounded;
for i in 1..kids.len() as u64 {
let w: WidthBounds = pcre_width(ast, sets, kids[i as usize], unit, visiting, depth + 1);
if w.min < mn {
mn = w.min;
}
if !w.bounded {
ok = false;
} else if w.max > mx {
mx = w.max;
}
}
WidthBounds { min: mn, max: mx, bounded: ok }
},
Part::Repeat { body, min, max, .. } => {
let cap: u64 = if matches!(unit, WidthUnit::Bytes) {
PCRE_MAX_LOOKBEHIND * 4
} else {
PCRE_MAX_LOOKBEHIND
};
let w: WidthBounds = pcre_width(ast, sets, *body, unit, visiting, depth + 1);
let mn: u64 = pat_saturating_mul(*min, w.min);
if *max == u64::MAX {
if w.bounded && w.max == 0 {
WidthBounds { min: 0, max: 0, bounded: true }
} else {
WidthBounds { min: mn, max: 0, bounded: false }
}
} else if !w.bounded {
WidthBounds { min: mn, max: 0, bounded: false }
} else {
let mx: u64 = pat_saturating_mul(*max, w.max);
WidthBounds { min: mn, max: mx, bounded: mx <= cap }
}
},
}
}

/// Whether any atom `node_id` consumes names a raw `(?-u)` byte, so a lookbehind over it counts
/// its width in bytes, not UTF-8 scalars. A backreference follows its group body, exactly as
/// `pcre_width` does, and anything unresolvable answers yes (byte units are the conservative read).
pub(crate) fn pcre_ast_raw_bytes(ast: &PcreAst, sets: &Vec<Set>, node_id: u64, visiting: u64, depth: u64) -> bool {
if depth >= PCRE_MAX_AST_DEPTH {
return true;
}
match &ast.nodes[node_id as usize] {
Part::Sym(set) => pcre_set_has_raw_bytes(&sets[*set as usize]),
Part::Capture { body, .. } | Part::Atomic(body) => {
pcre_ast_raw_bytes(ast, sets, *body, visiting, depth + 1)
},
Part::Series(kids) | Part::Choice(kids) => {
for i in 0..kids.len() as u64 {
if pcre_ast_raw_bytes(ast, sets, kids[i as usize], visiting, depth + 1) {
return true;
}
}
false
},
Part::Repeat { body, max, .. } => *max > 0 && pcre_ast_raw_bytes(ast, sets, *body, visiting, depth + 1),
// A `\X` parsed inside `(?-u)` steps one raw byte, so a backreference to it counts bytes.
Part::Grapheme => pcre_is_raw_grapheme(ast, node_id),
Part::Backref { idx, .. } => {
let g: u64 = *idx as u64;
if g == 0 || g > ast.group_bodies.len() as u64 || g > 64 {
return true;
}
let bit: u64 = 1u64 << (g - 1);
if (visiting & bit) != 0 {
return true;
}
let Some(gb) = ast.group_bodies[(g - 1) as usize] else {
return true;
};
pcre_ast_raw_bytes(ast, sets, gb, visiting | bit, depth + 1)
},
_ => false,
}
}

/// Whether every alternative of `node_id` unconditionally begins with `\G` (`StartSearch`).
pub(crate) fn pcre_is_anchored_search(ast: &PcreAst, node_id: u64, depth: u64) -> bool {
if depth >= PCRE_MAX_AST_DEPTH {
return false;
}
match &ast.nodes[node_id as usize] {
Part::StartSearch => true,
Part::Capture { body, .. } | Part::Atomic(body) => pcre_is_anchored_search(ast, *body, depth + 1),
Part::Series(kids) => !kids.is_empty() && pcre_is_anchored_search(ast, kids[0], depth + 1),
Part::Choice(kids) => {
if kids.is_empty() {
return false;
}
for i in 0..kids.len() as u64 {
if !pcre_is_anchored_search(ast, kids[i as usize], depth + 1) {
return false;
}
}
true
},
Part::Repeat { body, min, .. } => *min >= 1 && pcre_is_anchored_search(ast, *body, depth + 1),
_ => false,
}
}

/// Whether every alternative of `node_id` unconditionally begins with `\A` / non-multiline `^`.
pub(crate) fn pcre_is_anchored(ast: &PcreAst, node_id: u64, depth: u64) -> bool {
if depth >= PCRE_MAX_AST_DEPTH {
return false;
}
match &ast.nodes[node_id as usize] {
Part::AtStart => true,
Part::Capture { body, .. } | Part::Atomic(body) => pcre_is_anchored(ast, *body, depth + 1),
Part::Series(kids) => !kids.is_empty() && pcre_is_anchored(ast, kids[0], depth + 1),
Part::Choice(kids) => {
if kids.is_empty() {
return false;
}
for i in 0..kids.len() as u64 {
if !pcre_is_anchored(ast, kids[i as usize], depth + 1) {
return false;
}
}
true
},
Part::Repeat { body, min, .. } => *min >= 1 && pcre_is_anchored(ast, *body, depth + 1),
_ => false,
}
}

/// Saturating lowered-cost estimate (with `Empty` costing 1) so deeply nested empty bounded
/// repetitions like `((((?:){1024}){1024}){1024}){1024}` are refused immediately before lowering.
pub(crate) fn pcre_node_cost(ast: &PcreAst, node_id: u64, depth: u64) -> u64 {
if depth >= PCRE_MAX_AST_DEPTH {
return PCRE_MAX_OPS + 1;
}
let cap: u64 = PCRE_MAX_OPS + 1;
match &ast.nodes[node_id as usize] {
Part::Nothing | Part::AtStart | Part::AtEnd | Part::LineStart(_) | Part::LineEnd(_) | Part::StartSearch | Part::EndTextOptNl(..) | Part::Not { .. } | Part::Sym(..) | Part::WordBound { .. } | Part::Backref { .. } | Part::ResetStart | Part::Grapheme => 1,
Part::Capture { body, .. } | Part::Atomic(body) | Part::Look { body, .. } => {
let bc: u64 = pcre_node_cost(ast, *body, depth + 1);
let tot: u64 = pat_saturating_add(bc, 2);
if tot > cap {
cap
} else {
tot
}
},
Part::Series(kids) => {
if kids.is_empty() {
return 1;
}
let mut sum: u64 = 0;
for i in 0..kids.len() as u64 {
sum = pat_saturating_add(sum, pcre_node_cost(ast, kids[i as usize], depth + 1));
if sum > PCRE_MAX_OPS {
return cap;
}
}
if sum == 0 {
1
} else {
sum
}
},
Part::Choice(kids) => {
if kids.is_empty() {
return 1;
}
let mut sum: u64 = 0;
for i in 0..kids.len() as u64 {
sum = pat_saturating_add(sum, pat_saturating_add(pcre_node_cost(ast, kids[i as usize], depth + 1), 2));
if sum > PCRE_MAX_OPS {
return cap;
}
}
if sum == 0 {
1
} else {
sum
}
},
Part::Repeat { body, min, max, possessive, .. } => {
if *min == 0 && *max == 0 {
return 1;
}
let poss_ops: u64 = if *possessive {
2
} else {
0
};
if *min <= PCRE_MAX_REPEAT && (*max == u64::MAX || *max <= PCRE_MAX_REPEAT) && pcre_ast_is_bare_sym(ast, *body, depth + 1) {
return 1 + poss_ops;
}
let bc: u64 = pcre_node_cost(ast, *body, depth + 1);
if bc > PCRE_MAX_OPS {
return cap;
}
let step: u64 = if bc > 0 {
bc
} else {
1
};
let tot: u64 = if *max == u64::MAX {
let reps: u64 = if *min <= 1 {
1
} else {
pat_saturating_add(*min, 1)
};
pat_saturating_add(pat_saturating_mul(reps, step), 4 + poss_ops)
} else {
pat_saturating_add(pat_saturating_mul(*max, step), pat_saturating_add(*max - *min, poss_ops))
};
if tot > cap {
cap
} else {
tot
}
},
}
}

/// Extract exact fixed UTF-8 bytes when `node_id` is deterministic and has no kept captures or side effects.
pub(crate) fn pcre_try_exact_bytes(ast: &PcreAst, p: &Parser, keep_cap: &[bool], node_id: u64, depth: u64, out: &mut Vec<u8>) -> bool {
if depth >= PCRE_MAX_AST_DEPTH {
return false;
}
match &ast.nodes[node_id as usize] {
Part::Nothing => true,
Part::Sym(set) => match literal_scalar(&p.sets[*set as usize]) {
Some(c) => {
if out.len() as u64 + utf8_width(c) > 4096 {
return false;
}
literal_push_scalar(c, out);
true
},
None => match pcre_raw_byte(&p.sets[*set as usize]) {
Some(b) => {
if out.len() >= 4096 {
return false;
}
out.push(b);
true
},
None => false,
},
},
Part::Capture { idx, body, .. } => {
let g: u64 = *idx;
if g < keep_cap.len() as u64 && keep_cap[g as usize] {
false
} else {
pcre_try_exact_bytes(ast, p, keep_cap, *body, depth + 1, out)
}
},
Part::Atomic(body) => pcre_try_exact_bytes(ast, p, keep_cap, *body, depth + 1, out),
Part::Series(kids) => {
for i in 0..kids.len() as u64 {
if !pcre_try_exact_bytes(ast, p, keep_cap, kids[i as usize], depth + 1, out) {
return false;
}
}
true
},
Part::Repeat { body, min, max, .. } => {
if *min == 0 && *max == 0 {
return true;
}
if *min != *max || *min > 64 {
return false;
}
let mut sub: Vec<u8> = Vec::new();
if !pcre_try_exact_bytes(ast, p, keep_cap, *body, depth + 1, &mut sub) {
return false;
}
if out.len() as u64 + *min * sub.len() as u64 > 4096 {
return false;
}
for _r in 0..*min {
for j in 0..sub.len() as u64 {
out.push(sub[j as usize]);
}
}
true
},
_ => false,
}
}

/// Whether `node_id` is a single `.Sym` with no explicit `.Capture` wrapper (lowered as 1 `RepSet*` op).
pub(crate) fn pcre_ast_is_bare_sym(ast: &PcreAst, node_id: u64, depth: u64) -> bool {
if depth >= PCRE_MAX_AST_DEPTH {
return false;
}
match &ast.nodes[node_id as usize] {
Part::Sym(..) => true,
Part::Atomic(body) => pcre_ast_is_bare_sym(ast, *body, depth + 1),
Part::Series(kids) => kids.len() == 1 && pcre_ast_is_bare_sym(ast, kids[0], depth + 1),
_ => false,
}
}

/// Unwrap transparent non-capturing / elided-capture / atomic wrappers around a single `.Sym`.
pub(crate) fn pcre_unwrap_sym(ast: &PcreAst, keep_cap: &[bool], node_id: u64, depth: u64) -> Option<u32> {
if depth >= PCRE_MAX_AST_DEPTH {
return None;
}
match &ast.nodes[node_id as usize] {
Part::Sym(set) => Some(*set as u32),
Part::Capture { idx, body, .. } => {
let g: u64 = *idx;
if g < keep_cap.len() as u64 && keep_cap[g as usize] {
None
} else {
pcre_unwrap_sym(ast, keep_cap, *body, depth + 1)
}
},
Part::Atomic(body) => pcre_unwrap_sym(ast, keep_cap, *body, depth + 1),
Part::Series(kids) => {
if kids.len() == 1 {
pcre_unwrap_sym(ast, keep_cap, kids[0], depth + 1)
} else {
None
}
},
_ => None,
}
}

/// What must immediately follow a node in the current continuation, for sound auto-possessification.
#[derive(Clone, Copy, Debug)]
pub(crate) enum FollowInfo {
Any,
MustSet { set_id: u32, icase: bool, unicode: bool },
EndText,
EndLine(bool),
}

/// Whether `s` names any wide Unicode scalar (`128..PAT_SCALARS`).
pub(crate) fn pcre_set_has_wide_scalars(s: &Set) -> bool {
for i in 0..s.ranges.len() as u64 {
let r: Chars = s.ranges[i as usize];
if r.lo < PAT_SCALARS && r.hi > 128 {
return true;
}
}
false
}

/// Whether `s` names any raw `(?-u)` byte (`PAT_RAW_BASE..PAT_RAW_END`).
pub(crate) fn pcre_set_has_raw_bytes(s: &Set) -> bool {
let n: u64 = s.ranges.len() as u64;
n > 0 && s.ranges[(n - 1) as usize].hi > PAT_SCALARS
}

/// Whether two sorted disjoint scalar `Set`s share zero scalars.
pub(crate) fn pcre_sets_disjoint(a: &Set, b: &Set) -> bool {
// A raw `(?-u)` byte and a wide Unicode scalar overlap in the haystack: the byte can be the
// lead or continuation byte of that scalar's UTF-8 form, so neither class proves disjoint.
if (pcre_set_has_wide_scalars(a) && pcre_set_has_raw_bytes(b)) || (pcre_set_has_raw_bytes(a) && pcre_set_has_wide_scalars(b)) {
return false;
}
let mut i: u64 = 0;
let mut j: u64 = 0;
let na: u64 = a.ranges.len() as u64;
let nb: u64 = b.ranges.len() as u64;
while i < na && j < nb {
let ra: Chars = a.ranges[i as usize];
let rb: Chars = b.ranges[j as usize];
if ra.hi <= rb.lo {
i += 1;
} else if rb.hi <= ra.lo {
j += 1;
} else {
return false;
}
}
true
}

/// Whether `s` holds scalar `c` (binary search over sorted disjoint `Set.ranges`).
pub(crate) fn pcre_raw_set_holds(s: &Set, c: u64) -> bool {
let mut lo: u64 = 0;
let mut hi: u64 = s.ranges.len() as u64;
while lo < hi {
let mid: u64 = (lo + hi) >> 1;
let r: Chars = s.ranges[mid as usize];
if c < r.lo {
hi = mid;
} else if c >= r.hi {
lo = mid + 1;
} else {
return true;
}
}
false
}

/// Whether `node_id` is guaranteed to consume zero bytes and can be skipped when computing `FollowInfo`.
pub(crate) fn pcre_is_follow_transparent(ast: &PcreAst, node_id: u64) -> bool {
match &ast.nodes[node_id as usize] {
Part::Nothing | Part::ResetStart | Part::WordBound { .. } | Part::AtStart | Part::LineStart(_) | Part::StartSearch | Part::EndTextOptNl(..) => true,
Part::Look { kind, .. } => !matches!(*kind, PcreLookKind::PosAhead),
_ => false,
}
}

/// Compute what must hold immediately at the start of `node_id` (sound for auto-possessification).
/// When `allow_lookahead` is `false` (inside `.Backref`), zero-width `PosAhead` assertions are
/// ignored because a backreference replays only bytes strictly consumed by the referenced group.
pub(crate) fn pcre_follow_of(ast: &PcreAst, node_id: u64, visiting: u64, allow_lookahead: bool, depth: u64) -> FollowInfo {
if depth >= PCRE_MAX_AST_DEPTH {
return FollowInfo::Any;
}
match &ast.nodes[node_id as usize] {
Part::Sym(set) => FollowInfo::MustSet { set_id: *set as u32, icase: false, unicode: false },
Part::Capture { body, .. } | Part::Atomic(body) => {
pcre_follow_of(ast, *body, visiting, allow_lookahead, depth + 1)
},
Part::Repeat { body, min, .. } => {
if *min >= 1 {
pcre_follow_of(ast, *body, visiting, allow_lookahead, depth + 1)
} else {
FollowInfo::Any
}
},
Part::AtEnd => FollowInfo::EndText,
Part::LineEnd(crlf) => FollowInfo::EndLine(*crlf),
Part::Look { kind, body } => {
if allow_lookahead && matches!(*kind, PcreLookKind::PosAhead) {
pcre_follow_of(ast, *body, visiting, true, depth + 1)
} else {
FollowInfo::Any
}
},
Part::Backref { idx, icase, unicode } => {
let g: u64 = *idx as u64;
if g == 0 || g > ast.group_bodies.len() as u64 || g > 64 {
return FollowInfo::Any;
}
let bit: u64 = 1u64 << (g - 1);
if (visiting & bit) != 0 {
return FollowInfo::Any;
}
let Some(gb) = ast.group_bodies[(g - 1) as usize] else {
return FollowInfo::Any;
};
match pcre_follow_of(ast, gb, visiting | bit, false, depth + 1) {
FollowInfo::MustSet { set_id, icase: gi, unicode: gu } => {
FollowInfo::MustSet { set_id, icase: *icase || gi, unicode: *unicode || gu }
},
_ => FollowInfo::Any,
}
},
Part::Series(kids) => {
for i in 0..kids.len() as u64 {
let k: u64 = kids[i as usize];
if pcre_is_follow_transparent(ast, k) {
continue;
}
if let Part::Look { kind, body } = &ast.nodes[k as usize] {
if allow_lookahead && matches!(*kind, PcreLookKind::PosAhead) {
let f: FollowInfo = pcre_follow_of(ast, *body, visiting, true, depth + 1);
if !matches!(f, FollowInfo::Any) {
return f;
}
}
continue;
}
return pcre_follow_of(ast, k, visiting, allow_lookahead, depth + 1);
}
FollowInfo::Any
},
_ => FollowInfo::Any,
}
}

/// Whether greedy repetition of `set_id` is guaranteed disjoint from `follow`, so auto-possessifying
/// preserves 100% exact leftmost-first semantics (matches, captures, and backreferences).
pub(crate) fn pcre_follow_disjoint(p: &mut Parser, u: &Unicode, set_id: u32, follow: FollowInfo) -> Result<bool, Refused> {
let a: Set = p.sets[set_id as u64 as usize].clone();
match follow {
FollowInfo::Any => Ok(false),
FollowInfo::EndText => Ok(true),
FollowInfo::EndLine(crlf) => {
Ok(!pcre_raw_set_holds(&a, 10) && (!crlf || !pcre_raw_set_holds(&a, 13)))
},
FollowInfo::MustSet { set_id: b_id, icase, unicode } => {
let b: Set = p.sets[b_id as u64 as usize].clone();
if !icase {
Ok(pcre_sets_disjoint(&a, &b))
} else if !unicode {
Ok(pcre_sets_disjoint(&a, &pat_fold_ascii(&b)))
} else {
Ok(pcre_sets_disjoint(&a, &pat_fold_close(p, &b, u)?))
}
},
}
}

/// Whether exact first scalar `c0` is disjoint from `follow` (sound auto-possessification for `RepBytes`).
pub(crate) fn pcre_scalar_disjoint_follow(p: &mut Parser, u: &Unicode, c0: u64, follow: FollowInfo) -> Result<bool, Refused> {
match follow {
FollowInfo::Any => Ok(false),
FollowInfo::EndText => Ok(true),
FollowInfo::EndLine(crlf) => Ok(c0 != 10 && (!crlf || c0 != 13)),
FollowInfo::MustSet { set_id: b_id, icase, unicode } => {
let b: Set = p.sets[b_id as u64 as usize].clone();
// A raw byte and a wide Unicode scalar overlap: the raw byte spells part of that
// scalar's UTF-8 form, so `c0` proves nothing about the bytes `follow` starts with.
if (c0 >= PAT_RAW_BASE && pcre_set_has_wide_scalars(&b)) || (c0 >= 128 && c0 < PAT_SCALARS && pcre_set_has_raw_bytes(&b)) {
return Ok(false);
}
if !icase {
Ok(!pcre_raw_set_holds(&b, c0))
} else if !unicode {
Ok(!pcre_raw_set_holds(&pat_fold_ascii(&b), c0))
} else {
Ok(!pcre_raw_set_holds(&pat_fold_close(p, &b, u)?, c0))
}
},
}
}
