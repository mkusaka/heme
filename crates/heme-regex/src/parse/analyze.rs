//! `pkg/regex/parse/analyze.blood`.
use crate::*;

/// Whether any part is a `(?!X)` assertion. The arena is flat, so one scan sees nested ones.
pub(crate) fn pat_has_lookaround(parts: &Vec<Part>) -> bool {
for i in 0..parts.len() as u64 {
if matches!(parts[i as usize], Part::Not { .. }) {
return true;
}
}
false
}

/// The outermost part with non-capturing groups and captures peeled off (`(?:ab)`, `((ab))`).
pub(crate) fn pat_bare_root(parts: &Vec<Part>, id: u64) -> u64 {
match &parts[id as usize] {
Part::Capture { body, .. } => pat_bare_root(parts, *body),
_ => id,
}
}

/// One scalar as text, or empty when `s` is not exactly one Unicode scalar (a raw byte class
/// under `(?-u)` names a byte, not a scalar).
pub(crate) fn pat_literal_scalar(s: &Set) -> Option<Str> {
let Some(c) = literal_scalar(s) else {
return None;
};
Some(rt::text::from_scalar(c as u32))
}

/// The text of a part that is one or more single-scalar atoms (`ab`, `\x66oo`, `[a]yz`), or empty
/// when any node names something a byte search would not reproduce exactly.
pub(crate) fn pat_literal_arm(parts: &Vec<Part>, sets: &Vec<Set>, id: u64) -> Option<Str> {
match &parts[id as usize] {
Part::Sym(set) => pat_literal_scalar(&sets[*set as usize]),
Part::Capture { body, .. } => pat_literal_arm(parts, sets, *body),
Part::Series(kids) => {
if kids.is_empty() {
return None;
}
let mut out: Str = Str::new();
for k in 0..kids.len() as u64 {
match pat_literal_arm(parts, sets, kids[k as usize]) {
Some(s) => out.push_str(&s),
None => return None,
}
}
Some(out)
},
_ => None,
}
}

/// Every arm of a pattern that is exactly a choice of plain literal runs (`foo|bar`, `(?:ab)`,
/// `\x66oo|bar`), in order; empty when any path names more than literal scalars. Every arm is one
/// or more single-scalar atoms, so a folded `(?i:a)` arm (two scalars) is not literal.
pub(crate) fn pat_literal_alts(parsed: &Parsed) -> Vec<Str> {
let root: u64 = pat_bare_root(&parsed.parts, parsed.root);
let mut out: Vec<Str> = Vec::new();
match &parsed.parts[root as usize] {
Part::Choice(kids) => {
if kids.len() < 2 {
return out;
}
for k in 0..kids.len() as u64 {
match pat_literal_arm(&parsed.parts, &parsed.sets, kids[k as usize]) {
Some(s) => out.push(s),
None => return Vec::new(),
}
}
},
_ => if let Some(s) = pat_literal_arm(&parsed.parts, &parsed.sets, root) {
out.push(s);
},
}
out
}

/// Whether `parsed` is one atom that must consume at least one scalar and whose class holds no
/// ASCII scalar at all (`\p{Greek}`, `\p{Greek}+`, `\p{Han}{2,3}`), so a match implies a
/// non-ASCII byte. `\n` counts as ASCII here: skipping ASCII-only input must skip it too.
pub(crate) fn pat_required_non_ascii_atom(parsed: &Parsed) -> bool {
let root: u64 = pat_bare_root(&parsed.parts, parsed.root);
let set_id: Option<u64> = match &parsed.parts[root as usize] {
Part::Sym(set) => Some(*set),
Part::Repeat { body, min, max, possessive: _, lazy: _ } => {
if *min >= 1 && *max >= 1 {
match &parsed.parts[pat_bare_root(&parsed.parts, *body) as usize] {
Part::Sym(set) => Some(*set),
_ => None,
}
} else {
None
}
},
_ => None,
};
match set_id {
None => false,
Some(id) => {
// Ranges normalize ascending, so the lowest one under 128 is exactly "holds an ASCII
// scalar"; a folded class (`(?i)ſ` also holds `s`/`S`) fails here immediately.
let s = &parsed.sets[id as usize];
!s.ranges.is_empty() && s.ranges[0].lo >= 128
},
}
}

/// Saturating upper bound on lowered NFA/PikeVM nodes for `id`, rejecting nested repeat blowup
/// in O(AST) before lowering.
pub(crate) fn pat_node_cost(parts: &Vec<Part>, id: u64) -> u64 {
match &parts[id as usize] {
Part::StartSearch | Part::EndTextOptNl(..) | Part::Atomic(..) | Part::Look { .. } | Part::Backref { .. } | Part::ResetStart | Part::Grapheme => u64::MAX,
Part::Nothing => 0,
Part::Sym(..) | Part::AtEnd | Part::AtStart | Part::LineStart(_) | Part::LineEnd(_) | Part::Not { .. } | Part::WordBound { .. } => 1,
Part::Capture { body, .. } => pat_saturating_add(2, pat_node_cost(parts, *body)),
Part::Series(kids) => {
let mut total: u64 = 0;
for k in 0..kids.len() as u64 {
total = pat_saturating_add(total, pat_node_cost(parts, kids[k as usize]));
}
total
},
Part::Choice(kids) => {
let mut total: u64 = if kids.len() > 1 {
kids.len() as u64 - 1
} else {
0
};
for k in 0..kids.len() as u64 {
total = pat_saturating_add(total, pat_node_cost(parts, kids[k as usize]));
}
total
},
Part::Repeat { body, min, max, possessive, lazy: _ } => {
if *max == 0 {
return 0;
}
let bc: u64 = pat_node_cost(parts, *body);
let step: u64 = if bc == 0 {
1
} else {
bc
};
if *max == u64::MAX {
let nullable_star = *min == 0 && pat_least(parts, *body) == 0;
let extra: u64 = if *possessive || nullable_star {
2
} else {
1
};
pat_saturating_add(pat_saturating_mul(pat_saturating_add(*min, 1), step), extra)
} else {
let req: u64 = pat_saturating_mul(*min, step);
let opt: u64 = pat_saturating_mul(*max - *min, pat_saturating_add(step, 1));
let extra: u64 = if *possessive {
1
} else {
0
};
pat_saturating_add(pat_saturating_add(req, opt), extra)
}
},
}
}

pub(crate) fn part_can_match_nl(parts: &Vec<Part>, sets: &Vec<Set>, id: u64) -> bool {
match &parts[id as usize] {
Part::Sym(set) => pat_holds(&sets[*set as usize], 10),
Part::Series(kids) | Part::Choice(kids) => {
for k in 0..kids.len() as u64 {
if part_can_match_nl(parts, sets, kids[k as usize]) {
return true;
}
}
false
},
Part::Capture { body, .. } => part_can_match_nl(parts, sets, *body),
Part::Repeat { body, min: _, max, possessive: _, lazy: _ } => *max > 0 && part_can_match_nl(parts, sets, *body),
_ => false,
}
}

#[derive(Clone, Debug)]
pub(crate) struct LeadEntry {
pub(crate) text: Str,
pub(crate) open: bool,
}

pub(crate) fn lead_close(cur: &mut Vec<LeadEntry>) {
for item in cur.iter_mut() {
item.open = false;
}
}

pub(crate) fn lead_open(cur: &Vec<LeadEntry>) -> u64 {
let mut n: u64 = 0;
for i in 0..cur.len() as u64 {
if cur[i as usize].open {
n = n + 1;
}
}
n
}

pub(crate) fn lead_lits_walk(parts: &Vec<Part>, sets: &Vec<Set>, id: u64, cur: &mut Vec<LeadEntry>, depth: u64) {
let open_cnt: u64 = lead_open(cur);
if depth > PAT_DEPTH || open_cnt == 0 {
lead_close(cur);
return;
}
match &parts[id as usize] {
Part::StartSearch | Part::EndTextOptNl(..) | Part::Atomic(..) | Part::Look { .. } | Part::Backref { .. } | Part::ResetStart | Part::Grapheme => lead_close(cur),
Part::Nothing | Part::AtStart | Part::LineStart(_) | Part::WordBound { .. } | Part::Not { .. } => {},
Part::AtEnd | Part::LineEnd(_) => lead_close(cur),
Part::Capture { body, .. } => lead_lits_walk(parts, sets, *body, cur, depth + 1),
Part::Sym(set) => {
let Some(ch) = pat_literal_scalar(&sets[*set as usize]) else {
lead_close(cur);
return;
};
for item in cur.iter_mut() {
if item.open && (item.text.len() as u64 + ch.len() as u64) <= LITERAL_LIMIT {
item.text.push_str(&ch);
} else {
item.open = false;
}
}
},
Part::Series(kids) => { for k in 0..kids.len() as u64 {
lead_lits_walk(parts, sets, kids[k as usize], cur, depth + 1);
if lead_open(cur) == 0 {
return;
}
} },
Part::Choice(kids) => {
let n: u64 = kids.len() as u64;
if n <= 1 {
if n == 1 {
lead_lits_walk(parts, sets, kids[0], cur, depth + 1);
}
return;
}
if n > 64 || open_cnt > 64 / n || (cur.len() as u64 - open_cnt) + open_cnt * n > 64 {
lead_close(cur);
return;
}
let mut next: Vec<LeadEntry> = Vec::with_capacity(((cur.len() as u64 - open_cnt) + open_cnt * n) as usize);
for i in 0..cur.len() as u64 {
if !cur[i as usize].open {
next.push(LeadEntry { text: cur[i as usize].text.clone(), open: false });
continue;
}
for k in 0..n {
let mut sub: Vec<LeadEntry> = vec![LeadEntry { text: cur[i as usize].text.clone(), open: true }];
lead_lits_walk(parts, sets, kids[k as usize], &mut sub, depth + 1);
if next.len() + sub.len() > 64 {
lead_close(cur);
return;
}
buf_reserve(&mut next, sub.len() as u64);
for item in sub.iter_mut() {
next.push(LeadEntry { text: std::mem::take(&mut item.text), open: item.open });
}
}
}
*cur = next;
},
Part::Repeat { body, min, max, possessive: _, lazy: _ } => {
if *max == 0 {
return;
}
let reps: u64 = if *min <= 64 {
*min
} else {
64
};
for _r in 0..reps {
lead_lits_walk(parts, sets, *body, cur, depth + 1);
if lead_open(cur) == 0 {
return;
}
}
if *max > *min || *min > reps {
lead_close(cur);
}
},
}
}

pub(crate) fn extract_lead_literals(parsed: &Parsed) -> Vec<Str> {
let mut cur: Vec<LeadEntry> = vec![LeadEntry { text: Str::new(), open: true }];
lead_lits_walk(&parsed.parts, &parsed.sets, parsed.root, &mut cur, 0);
let mut out: Vec<Str> = Vec::with_capacity(cur.len());
for item in cur.iter_mut() {
if item.text.is_empty() {
return Vec::new();
}
out.push(std::mem::take(&mut item.text));
}
out
}

pub(crate) const REQ_MAX_ARMS: u64 = 8;

pub(crate) fn req_min_len(lits: &[RequiredLiteral]) -> u64 {
if lits.is_empty() {
return 0;
}
let mut mn: u64 = lits[0].text.len() as u64;
for i in 1..lits.len() as u64 {
if (lits[i as usize].text.len() as u64) < mn {
mn = lits[i as usize].text.len() as u64;
}
}
mn
}

pub(crate) fn req_any_fold(lits: &[RequiredLiteral]) -> bool {
for i in 0..lits.len() as u64 {
if lits[i as usize].fold {
return true;
}
}
false
}

pub(crate) const REQ_FREQ_CEIL: u64 = 1200;

pub(crate) fn req_lit_min_freq(rl: &RequiredLiteral) -> u64 {
let mut best: u64 = REQ_FREQ_CEIL;
for i in 0..rl.text.len() as u64 {
let b: u8 = rl.text.as_bytes()[i as usize];
let lb: u8 = if rl.fold && b >= b'A' && b <= b'Z' {
b | 32
} else {
b
};
let f: u64 = entry_freq(lb, rl.fold);
if f < best {
best = f;
}
}
best
}

pub(crate) fn req_score(lits: &[RequiredLiteral]) -> u64 {
let n: u64 = lits.len() as u64;
if n == 0 {
return 0;
}
let mn: u64 = req_min_len(lits);
if mn == 0 {
return 0;
}
let mut worst: u64 = 0;
for i in 0..n {
let f: u64 = req_lit_min_freq(&lits[i as usize]);
if f > worst {
worst = f;
}
}
let capped: u64 = if mn > 16 {
16
} else {
mn
};
let trigram_bonus: u64 = if mn >= 3 {
100000
} else {
0
};
let arm_score: u64 = if n <= REQ_MAX_ARMS {
(REQ_MAX_ARMS + 1 - n) * 2000
} else {
0
};
let rarity_bonus: u64 = REQ_FREQ_CEIL - worst;
let exact_bonus: u64 = if req_any_fold(lits) {
0
} else {
50
};
trigram_bonus + arm_score + rarity_bonus + capped * 15 + exact_bonus
}

pub(crate) fn req_pick_better(cur: Vec<RequiredLiteral>, cand: Vec<RequiredLiteral>) -> Vec<RequiredLiteral> {
if req_score(&cand) > req_score(&cur) {
cand
} else {
cur
}
}

pub(crate) fn req_append_byte(cur: &mut Vec<RequiredLiteral>, b: u8, fold: bool) -> bool {
if cur.is_empty() {
return false;
}
for i in 0..cur.len() as u64 {
if cur[i as usize].text.len() as u64 >= LITERAL_LIMIT {
return false;
}
}
let ch: Str = rt::text::from_scalar(b as u32);
for item in cur.iter_mut() {
item.text.push_str(&ch);
if fold {
item.fold = true;
}
}
true
}

pub(crate) fn req_dedup_push(dst: &mut Vec<RequiredLiteral>, item: RequiredLiteral) -> bool {
for i in 0..dst.len() as u64 {
if dst[i as usize].text == item.text && dst[i as usize].fold == item.fold {
return true;
}
}
if dst.len() as u64 >= REQ_MAX_ARMS {
return false;
}
dst.push(item);
true
}

/// Returns a sound exhaustive disjunction of required contiguous ASCII literals for `id`,
/// or an empty vec when `id` may match without any fixed ASCII literal.
pub(crate) fn req_lits_walk(parts: &Vec<Part>, sets: &Vec<Set>, id: u64, depth: u64) -> Vec<RequiredLiteral> {
if depth > PAT_DEPTH {
return Vec::new();
}
match &parts[id as usize] {
Part::StartSearch | Part::EndTextOptNl(..) | Part::Atomic(..) | Part::Look { .. } | Part::Backref { .. } | Part::ResetStart | Part::Grapheme => Vec::new(),
Part::Nothing | Part::AtStart | Part::AtEnd | Part::LineStart(_) | Part::LineEnd(_) | Part::WordBound { .. } | Part::Not { .. } => Vec::new(),
Part::Capture { body, .. } => req_lits_walk(parts, sets, *body, depth + 1),
Part::Sym(set) => {
let ExactByte { ok, b, fold } = exact_ascii(&sets[*set as usize]);
if !ok {
return Vec::new();
}
vec![RequiredLiteral { text: rt::text::from_scalar(b as u32), fold }]
},
Part::Series(kids) => {
let mut best: Vec<RequiredLiteral> = Vec::new();
let mut run: Vec<RequiredLiteral> = vec![RequiredLiteral { text: Str::new(), fold: false }];
for k in 0..kids.len() as u64 {
let kid: u64 = kids[k as usize];
match &parts[kid as usize] {
Part::Nothing | Part::AtStart | Part::LineStart(_) | Part::WordBound { .. } | Part::Not { .. } => {},
Part::AtEnd | Part::LineEnd(_) => {
best = req_pick_better(best, run);
run = vec![RequiredLiteral { text: Str::new(), fold: false }];
},
Part::Sym(set) => {
let ExactByte { ok, b, fold } = exact_ascii(&sets[*set as usize]);
if ok && req_append_byte(&mut run, b, fold) {} else {
best = req_pick_better(best, run);
run = vec![RequiredLiteral { text: Str::new(), fold: false }];
}
},
Part::Repeat { body, min, max, possessive: _, lazy: _ } => {
let mut handled: bool = false;
if *min >= 1 && *max >= *min {
if let Part::Sym(set) = &parts[*body as usize] {
let ExactByte { ok, b, fold } = exact_ascii(&sets[*set as usize]);
if ok {
let reps: u64 = if *min <= LITERAL_LIMIT {
*min
} else {
LITERAL_LIMIT
};
for _r in 0..reps {
if !req_append_byte(&mut run, b, fold) {
break;
}
}
if *max > *min || *min > reps {
best = req_pick_better(best, run);
run = vec![RequiredLiteral { text: Str::new(), fold: false }];
}
handled = true;
}
}
}
if !handled {
best = req_pick_better(best, run);
run = vec![RequiredLiteral { text: Str::new(), fold: false }];
if *min >= 1 && *max >= *min {
let sub: Vec<RequiredLiteral> = req_lits_walk(parts, sets, *body, depth + 1);
best = req_pick_better(best, sub);
}
}
},
_ => {
let sub: Vec<RequiredLiteral> = req_lits_walk(parts, sets, kid, depth + 1);
let mut appended: bool = false;
// Extend the current contiguous run only when `kid` is a `Part.Capture`
// unwrapping via `pat_bare_root` to a single exact-ASCII-byte `Part.Sym`.
if matches!(parts[kid as usize], Part::Capture { .. }) {
let bare: u64 = pat_bare_root(parts, kid);
if let Part::Sym(set) = &parts[bare as usize] {
let ExactByte { ok, b, fold } = exact_ascii(&sets[*set as usize]);
if ok && req_append_byte(&mut run, b, fold) {
appended = true;
}
}
}
if !appended {
best = req_pick_better(best, run);
best = req_pick_better(best, sub);
run = vec![RequiredLiteral { text: Str::new(), fold: false }];
}
},
}
}
req_pick_better(best, run)
},
Part::Choice(kids) => {
if kids.is_empty() {
return Vec::new();
}
let mut out: Vec<RequiredLiteral> = Vec::new();
for k in 0..kids.len() as u64 {
let mut arm: Vec<RequiredLiteral> = req_lits_walk(parts, sets, kids[k as usize], depth + 1);
if arm.is_empty() || req_min_len(&arm) == 0 {
return Vec::new();
}
for item in arm.iter_mut() {
if !req_dedup_push(&mut out, RequiredLiteral { text: std::mem::take(&mut item.text), fold: item.fold }) {
return Vec::new();
}
}
}
out
},
Part::Repeat { body, min, max, possessive: _, lazy: _ } => {
if *min == 0 || *max == 0 {
return Vec::new();
}
if let Part::Sym(set) = &parts[*body as usize] {
let ExactByte { ok, b, fold } = exact_ascii(&sets[*set as usize]);
if ok {
let reps: u64 = if *min <= LITERAL_LIMIT {
*min
} else {
LITERAL_LIMIT
};
let mut s: Str = Str::new();
let ch: Str = rt::text::from_scalar(b as u32);
for _r in 0..reps {
s.push_str(&ch);
}
return vec![RequiredLiteral { text: s, fold }];
}
}
req_lits_walk(parts, sets, *body, depth + 1)
},
}
}

pub(crate) fn extract_required_literals(parsed: &Parsed) -> Vec<RequiredLiteral> {
let raw: Vec<RequiredLiteral> = req_lits_walk(&parsed.parts, &parsed.sets, parsed.root, 0);
if raw.is_empty() || req_min_len(&raw) == 0 {
return Vec::new();
}
raw
}

pub(crate) fn small_ascii_set(s: &Set, max_n: u64) -> Vec<u8> {
let mut out: Vec<u8> = Vec::new();
for i in 0..s.ranges.len() as u64 {
let r: Chars = s.ranges[i as usize];
if r.lo >= r.hi {
continue;
}
if r.hi > 128 {
return Vec::new();
}
if out.len() as u64 + (r.hi - r.lo) > max_n {
return Vec::new();
}
for v in r.lo..r.hi {
if v == 10 {
return Vec::new();
}
out.push(v as u8);
}
}
out
}

pub(crate) fn str_push_unique(dst: &mut Vec<Str>, s: Str, max_n: u64) -> bool {
for i in 0..dst.len() as u64 {
if dst[i as usize] == s {
return true;
}
}
if dst.len() as u64 >= max_n {
return false;
}
dst.push(s);
true
}

pub(crate) fn arms_product(a: &[Str], b: &[Str], max_n: u64) -> Vec<Str> {
if a.is_empty() || b.is_empty() || a.len() as u64 > max_n || b.len() as u64 > max_n / a.len() as u64 {
return Vec::new();
}
let mut out: Vec<Str> = Vec::with_capacity((a.len() as u64 * b.len() as u64) as usize);
for i in 0..a.len() as u64 {
for j in 0..b.len() as u64 {
if a[i as usize].len() as u64 + b[j as usize].len() as u64 > LITERAL_LIMIT {
return Vec::new();
}
let joined: Str = rt::text(&[&a[i as usize], &b[j as usize]]);
if !str_push_unique(&mut out, joined, max_n) {
return Vec::new();
}
}
}
out
}

pub(crate) fn exact_ascii_arms(parts: &Vec<Part>, sets: &Vec<Set>, id: u64, max_n: u64, depth: u64) -> Vec<Str> {
if depth > PAT_DEPTH || max_n == 0 {
return Vec::new();
}
match &parts[id as usize] {
Part::Capture { body, .. } => exact_ascii_arms(parts, sets, *body, max_n, depth + 1),
Part::Sym(set) => {
let bs: Vec<u8> = small_ascii_set(&sets[*set as usize], max_n);
let mut out: Vec<Str> = Vec::with_capacity(bs.len());
for i in 0..bs.len() as u64 {
out.push(rt::text::from_scalar(bs[i as usize] as u32));
}
out
},
Part::Series(kids) => {
if kids.is_empty() {
return Vec::new();
}
let mut acc: Vec<Str> = vec![Str::new()];
for k in 0..kids.len() as u64 {
let arms: Vec<Str> = exact_ascii_arms(parts, sets, kids[k as usize], max_n, depth + 1);
if arms.is_empty() {
return Vec::new();
}
acc = arms_product(&acc, &arms, max_n);
if acc.is_empty() {
return Vec::new();
}
}
for i in 0..acc.len() as u64 {
if acc[i as usize].is_empty() {
return Vec::new();
}
}
acc
},
Part::Choice(kids) => {
if kids.is_empty() {
return Vec::new();
}
let mut out: Vec<Str> = Vec::new();
for k in 0..kids.len() as u64 {
let mut arms: Vec<Str> = exact_ascii_arms(parts, sets, kids[k as usize], max_n, depth + 1);
if arms.is_empty() || arms.len() as u64 > max_n {
return Vec::new();
}
for item in arms.iter_mut() {
if !str_push_unique(&mut out, std::mem::take(item), max_n) {
return Vec::new();
}
}
}
out
},
Part::Repeat { body, min, max, possessive: _, lazy: _ } => {
if *min == 0 || *min != *max || *min > 8 {
return Vec::new();
}
let unit: Vec<Str> = exact_ascii_arms(parts, sets, *body, max_n, depth + 1);
if unit.is_empty() {
return Vec::new();
}
if *min == 1 {
return unit;
}
let mut acc: Vec<Str> = arms_product(&unit, &unit, max_n);
if acc.is_empty() {
return Vec::new();
}
for _r in 2..*min {
acc = arms_product(&acc, &unit, max_n);
if acc.is_empty() {
return Vec::new();
}
}
acc
},
_ => Vec::new(),
}
}

pub(crate) fn flush_alt_run(run: &mut Vec<Str>, out: &mut Vec<Vec<Str>>) {
if out.len() < 64 && run.len() >= 2 && (run.len() as u64) <= REQ_MAX_ARMS {
let mut mn: u64 = run[0].len() as u64;
for i in 1..run.len() as u64 {
if (run[i as usize].len() as u64) < mn {
mn = run[i as usize].len() as u64;
}
}
if mn >= 3 {
out.push(std::mem::take(run));
}
}
*run = vec![Str::new()];
}

/// Handles a mandatory repeat (`min >= 1`) without a full exact expansion (either `min != max` or
/// an exact `min == max` power exceeding `REQ_MAX_ARMS`, `LITERAL_LIMIT`, or `min > 8`): joins one
/// copy of `body` onto `run` and flushes (later copies separate the first copy from any following
/// sibling), or recurses into `body` when it has no bounded exact ASCII arm set.
pub(crate) fn collect_repeat_body_fallback(parts: &Vec<Part>, sets: &Vec<Set>, body: u64, depth: u64, run: &mut Vec<Str>, out: &mut Vec<Vec<Str>>) {
let arms: Vec<Str> = exact_ascii_arms(parts, sets, body, REQ_MAX_ARMS, depth + 1);
let prod: Vec<Str> = arms_product(run, &arms, REQ_MAX_ARMS);
if !prod.is_empty() {
*run = prod;
flush_alt_run(run, out);
} else {
flush_alt_run(run, out);
if !arms.is_empty() {
let mut tmp_run: Vec<Str> = arms;
flush_alt_run(&mut tmp_run, out);
} else {
collect_required_alt_sets(parts, sets, body, depth + 1, out);
}
}
}

/// Handles a `Part.Repeat` node in `collect_required_alt_sets`, sharing exact-power expansion and
/// `collect_repeat_body_fallback` between standalone repeats and `Part.Series` children.
pub(crate) fn collect_repeat_node(parts: &Vec<Part>, sets: &Vec<Set>, node: u64, body: u64, min: u64, max: u64, depth: u64, run: &mut Vec<Str>, out: &mut Vec<Vec<Str>>) {
if min == 0 || max < min {
flush_alt_run(run, out);
} else if min == max {
let arms: Vec<Str> = exact_ascii_arms(parts, sets, node, REQ_MAX_ARMS, depth + 1);
let prod: Vec<Str> = arms_product(run, &arms, REQ_MAX_ARMS);
if !prod.is_empty() {
*run = prod;
} else if !arms.is_empty() {
flush_alt_run(run, out);
*run = arms;
} else {
collect_repeat_body_fallback(parts, sets, body, depth, run, out);
}
} else {
collect_repeat_body_fallback(parts, sets, body, depth, run, out);
}
}

pub(crate) fn collect_required_alt_sets(parts: &Vec<Part>, sets: &Vec<Set>, id: u64, depth: u64, out: &mut Vec<Vec<Str>>) {
if depth > PAT_DEPTH || out.len() >= 64 {
return;
}
match &parts[id as usize] {
Part::Capture { body, .. } => collect_required_alt_sets(parts, sets, *body, depth + 1, out),
Part::Choice(..) => {
let mut arms: Vec<Str> = exact_ascii_arms(parts, sets, id, REQ_MAX_ARMS, depth);
if arms.len() >= 2 {
flush_alt_run(&mut arms, out);
}
},
Part::Repeat { body, min, max, possessive: _, lazy: _ } => {
let mut run: Vec<Str> = vec![Str::new()];
collect_repeat_node(parts, sets, id, *body, *min, *max, depth, &mut run, out);
flush_alt_run(&mut run, out);
},
Part::Series(kids) => {
let mut run: Vec<Str> = vec![Str::new()];
for k in 0..kids.len() as u64 {
let kid: u64 = kids[k as usize];
let bare: u64 = pat_bare_root(parts, kid);
match &parts[bare as usize] {
Part::Nothing => {},
Part::Repeat { body, min, max, possessive: _, lazy: _ } => {
collect_repeat_node(parts, sets, bare, *body, *min, *max, depth, &mut run, out);
},
_ => {
let arms: Vec<Str> = exact_ascii_arms(parts, sets, bare, REQ_MAX_ARMS, depth + 1);
if !arms.is_empty() {
let prod: Vec<Str> = arms_product(&run, &arms, REQ_MAX_ARMS);
if !prod.is_empty() {
run = prod;
} else {
flush_alt_run(&mut run, out);
run = arms;
}
} else {
flush_alt_run(&mut run, out);
collect_required_alt_sets(parts, sets, bare, depth + 1, out);
}
},
}
}
flush_alt_run(&mut run, out);
},
_ => {},
}
}

pub(crate) fn extract_required_literal_sets(parsed: &Parsed) -> Vec<Vec<Str>> {
let mut out: Vec<Vec<Str>> = Vec::new();
let mut whole: Vec<Str> = exact_ascii_arms(&parsed.parts, &parsed.sets, parsed.root, REQ_MAX_ARMS, 0);
if whole.len() >= 2 {
flush_alt_run(&mut whole, &mut out);
if !out.is_empty() {
return out;
}
}
collect_required_alt_sets(&parsed.parts, &parsed.sets, parsed.root, 0, &mut out);
out
}

/// Whether every path through part `i` consumes zero scalars (anchors, empty, lookaheads, `{0}`).
pub(crate) fn pat_always_zero(parts: &Vec<Part>, i: u64) -> bool {
match &parts[i as usize] {
Part::Sym(..) => false,
Part::Capture { body, .. } => pat_always_zero(parts, *body),
Part::Series(kids) | Part::Choice(kids) => {
for k in 0..kids.len() as u64 {
if !pat_always_zero(parts, kids[k as usize]) {
return false;
}
}
true
},
Part::Repeat { body, min: _, max, possessive: _, lazy: _ } => *max == 0 || pat_always_zero(parts, *body),
_ => true,
}
}

/// Whether every reachable `Part.AtStart` in part `i` can only execute at byte 0 when the match
/// begins here (`front == true`). When false, the DFA cannot drop `Part.AtStart` and `Matcher`
/// routes through PikeVM to evaluate `AssertKind.StartText` at runtime.
pub(crate) fn pat_front(parts: &Vec<Part>, i: u64, front: bool) -> bool {
match &parts[i as usize] {
Part::AtStart => front,
Part::Series(kids) => {
let mut at_front: bool = front;
for k in 0..kids.len() as u64 {
let kid: u64 = kids[k as usize];
if !pat_front(parts, kid, at_front) {
return false;
}
if at_front && !pat_always_zero(parts, kid) {
at_front = false;
}
}
true
},
Part::Choice(kids) => {
for k in 0..kids.len() as u64 {
if !pat_front(parts, kids[k as usize], front) {
return false;
}
}
true
},
Part::Capture { body, .. } => pat_front(parts, *body, front),
Part::Repeat { body, min: _, max, possessive: _, lazy: _ } => {
if *max == 0 {
true
} else if front && pat_always_zero(parts, *body) {
pat_front(parts, *body, true)
} else {
pat_front(parts, *body, false)
}
},
_ => true,
}
}

/// Where `^` sits in a part: nowhere, at the front of every way through it, or in only some.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Front {
None,
All,
Some,
}

/// Where part `i`'s `^` sits. A series scans past zero-width prefixes (`^^alpha`, `()^foo`,
/// `^?^foo`), a choice merges every branch, and a repeat propagates `Front.All` when `min > 0`
/// (`^+foo`) or `Front.Some` when `min == 0` (`^?foo`). `Front.Some` (or `!pat_front`) sets
/// `Parsed.mixed_anchor` so `Matcher` routes through PikeVM instead of pinning every branch to 0.
pub(crate) fn pat_starting(parts: &Vec<Part>, i: u64) -> Front {
match &parts[i as usize] {
Part::AtStart => Front::All,
Part::Capture { body, .. } => pat_starting(parts, *body),
Part::Series(kids) => {
let mut saw_some: bool = false;
for k in 0..kids.len() as u64 {
let kid: u64 = kids[k as usize];
match pat_starting(parts, kid) {
Front::All => return Front::All,
Front::Some => { saw_some = true; },
Front::None => {},
}
if !pat_always_zero(parts, kid) {
break;
}
}
if saw_some {
Front::Some
} else {
Front::None
}
},
Part::Choice(kids) => {
let mut all: bool = true;
let mut any: bool = false;
for k in 0..kids.len() as u64 {
match pat_starting(parts, kids[k as usize]) {
Front::All => { any = true; },
Front::Some => {
all = false;
any = true;
},
Front::None => { all = false; },
}
}
if !all && any {
Front::Some
} else if !kids.is_empty() && all {
Front::All
} else {
Front::None
}
},
Part::Repeat { body, min, max, possessive: _, lazy: _ } => {
if *max == 0 {
Front::None
} else {
match pat_starting(parts, *body) {
Front::All => if *min > 0 {
Front::All
} else {
Front::Some
},
Front::Some => Front::Some,
Front::None => Front::None,
}
}
},
_ => Front::None,
}
}
