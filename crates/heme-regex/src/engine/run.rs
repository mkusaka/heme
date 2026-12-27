//! `pkg/regex/engine/run.blood`.
use crate::*;

#[derive(Clone, Debug)]
pub(crate) enum RunAtom {
Bytes(ByteSet),
/// The ASCII set extends runs, the starts set skips nonmembers, and the usual
/// Unicode page map classifies high bytes after a valid scalar decodes.
Scalars { ascii: ByteSet, wide: u64, starts: ByteSet },
Literal(Str),
}

/// A counted transition. Bounds are scalar counts for Scalars, byte lengths otherwise.
#[derive(Clone, Debug)]
pub(crate) struct CountedRun {
pub(crate) atom: RunAtom,
pub(crate) min: u64,
pub(crate) max: u64,
pub(crate) lazy: bool,
/// Sole matching byte (`0..=255`) when `atom` is a single-byte `Bytes` set, else `256`.
pub(crate) single: u16,
pub(crate) groups: RunGroups,
}

/// Extract the sole byte of a `Single` `ByteSet`, or `256` otherwise.
pub(crate) fn run_single_of(set: ByteSet) -> u16 {
if !matches!(set.mode(), ByteSetMode::Single) {
return 256;
}
let bm: [u64; 4] = set.bitmap();
for w in 0u64..4 {
if bm[w as usize] != 0 {
return (w * 64 + bm[w as usize].trailing_zeros() as u64) as u16;
}
}
256
}

/// A byte sequence over one interned set is a run too. A greedy optional byte goes
/// to the first position that can take it. At any save point the consumed length is
/// `required + min(room, total_extra)`, even in the last copy of a fixed repetition.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RunPrefix {
pub(crate) required: u64,
pub(crate) room: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RunSave {
pub(crate) slot: u64,
pub(crate) prefix: RunPrefix,
}

#[derive(Clone, Debug)]
pub(crate) enum RunGroups {
Unit(u64),
Sequence(Vec<RunSave>),
}

pub(crate) fn add_copies(base: RunPrefix, body: RunPrefix, copies: u64) -> RunPrefix {
RunPrefix { required: base.required + body.required * copies, room: pat_saturating_add(base.room, pat_saturating_mul(body.room, copies)) }
}

/// Only a single symbol can vary in count. `(aa)?`, for instance, cannot yield one `a`.
/// A fixed count can copy a whole sequence: shift its saves to just before the final copy.
pub(crate) fn run_sequence(parts: &Vec<Part>, id: u64, at: &mut RunPrefix, saves: &mut Vec<RunSave>) -> bool {
match &parts[id as usize] {
Part::Sym(..) => { at.required += 1; },
Part::Capture { idx, body, .. } => {
saves.push(RunSave { slot: 2 * *idx, prefix: *at });
if !run_sequence(parts, *body, at, saves) {
return false;
}
saves.push(RunSave { slot: 2 * *idx + 1, prefix: *at });
},
Part::Series(kids) => {
for i in 0..kids.len() as u64 {
if !run_sequence(parts, kids[i as usize], at, saves) {
return false;
}
}
},
Part::Repeat { body, min, max, possessive: false, lazy: false } => {
if matches!(parts[*body as usize], Part::Sym(_)) {
at.required += *min;
at.room = pat_saturating_add(at.room, *max - *min);
} else {
if *min == 0 || *min != *max {
return false;
}
let start = saves.len() as u64;
let mut unit = RunPrefix { required: 0, room: 0 };
if !run_sequence(parts, *body, &mut unit, saves) {
return false;
}
let prefix = add_copies(*at, unit, *min - 1);
for i in start..saves.len() as u64 {
saves[i as usize].prefix = add_copies(prefix, saves[i as usize].prefix, 1);
}
*at = add_copies(prefix, unit, 1);
}
},
_ => return false,
}
true
}

pub(crate) fn sequence_plan(p: &Parsed, masks: &Vec<u64>) -> Option<CountedRun> {
if p.sets.len() != 1 {
return None;
}
let Some(RunAtom::Bytes(ascii)) = run_symbol(p, masks, 0) else {
return None;
};
let mut at = RunPrefix { required: 0, room: 0 };
let mut saves: Vec<RunSave> = Vec::new();
if !run_sequence(&p.parts, p.root, &mut at, &mut saves) {
return None;
}
let max: u64 = pat_saturating_add(at.required, at.room);
// Variable-length single-set sequences (`at.room > 0`, including unbounded `max == std.u64.MAX`
// such as `a*a{8}`) use the 8-byte `at.required` cutoff once `max >= 16`, so runs like
// `a?^25 a^25` and captured `(a?){25}a{25}` use one counter instead of a DFA. Unlike `run_plan`
// (which accepts single-symbol `+` and bounded repeats like `a{2,16}` with `min < 8`, while
// rejecting unbounded `a{2,}` below 16), `sequence_plan` keeps `at.required < 8` on the
// ordinary DFA/PikeVM even when `max == std.u64.MAX` (e.g. `a*a{7}`). Fixed exact sequences
// (`at.room == 0`) keep the 64-byte cutoff so short literals stay on `LeadSkip.Exact`.
let min_req: u64 = if at.room > 0 && max >= 16 {
8
} else {
64
};
if at.required < min_req {
return None;
}
let single: u16 = run_single_of(ascii);
Some(CountedRun { atom: RunAtom::Bytes(ascii), min: at.required, max, lazy: false, single, groups: RunGroups::Sequence(saves) })
}

pub(crate) fn run_symbol(p: &Parsed, masks: &Vec<u64>, set: u64) -> Option<RunAtom> {
if p.raw_bytes {
let (bm, wide) = pike_byte_mask(&p.sets[set as usize]);
if wide {
return None;
}
return Some(RunAtom::Bytes(rt::ByteSet::from_bitmap([bm.w0, bm.w1, bm.w2, bm.w3])));
}
let mask = set_to_mask(&p.sets[set as usize]);
let ascii = rt::ByteSet::from_bitmap([mask.lo, mask.hi, 0, 0]);
if !mask.wide {
return Some(RunAtom::Bytes(ascii));
}
// A high byte may begin a valid scalar. The page map settles it after the skip.
let starts = rt::ByteSet::from_bitmap([mask.lo, mask.hi, u64::MAX, u64::MAX]);
Some(RunAtom::Scalars { ascii, wide: masks[set as usize], starts })
}

pub(crate) fn run_atom(p: &Parsed, masks: &Vec<u64>, body: u64) -> Option<RunAtom> {
if let Part::Sym(set) = &p.parts[body as usize] {
return run_symbol(p, masks, *set);
}
// Bound the per-candidate work of std.bytes.find even for a highly periodic unit.
// A capture strictly inside the unit needs general Save instructions.
if pat_has_capture(&p.parts, body) {
return None;
}
let Some(unit) = pat_literal_arm(&p.parts, &p.sets, body) else {
return None;
};
if unit.is_empty() || unit.len() as u64 > PREFILTER_MAX_REQS {
return None;
}
Some(RunAtom::Literal(unit))
}

/// Read the tree, never the source spelling. Only parentheses may enclose the run or its
/// unit, so the open-paren numbering alone tells which captures span the final iteration.
pub(crate) fn run_plan(p: &Parsed, masks: &Vec<u64>) -> Option<CountedRun> {
let mut id = p.root;
let mut outer: u64 = 0;
while let Part::Capture { body, .. } = &p.parts[id as usize] {
outer += 1;
id = *body;
}
if matches!(p.parts[id as usize], Part::Series(_)) {
return sequence_plan(p, masks);
}
let Part::Repeat { body, min, max, possessive: false, lazy } = &p.parts[id as usize] else {
return None;
};
if *min == 0 {
return None;
}
// Small runs already fit the ordinary DFA. A single-class `+` still profits from
// skipping entire ASCII stretches and decoding a matching scalar just once.
let inner = pat_bare_root(&p.parts, *body);
if *min == *max && !matches!(p.parts[inner as usize], Part::Sym(_)) {
// A nested fixed repeat can have saves inside the unit: (a{1000}){1000}.
if let Some(seq) = sequence_plan(p, masks) {
return Some(seq);
}
}
if *min < 16 && (*max < 16 || *max == u64::MAX) {
if *min != 1 || *max != u64::MAX || *lazy {
return None;
}
if !matches!(p.parts[inner as usize], Part::Sym(_)) {
return None;
}
}
let Some(atom) = run_atom(p, masks, inner) else {
return None;
};
let width: u64 = match &atom {
RunAtom::Bytes(..) | RunAtom::Scalars { .. } => 1,
RunAtom::Literal(unit) => unit.len() as u64,
};
let single: u16 = if let RunAtom::Bytes(set) = &atom {
run_single_of(*set)
} else {
256
};
Some(CountedRun { atom, min: *min * width, max: pat_saturating_mul(*max, width), lazy: *lazy, single, groups: RunGroups::Unit(outer) })
}

pub(crate) fn counted_program(p: &Parsed, masks: &Vec<u64>) -> Option<PikeProg> {
let Some(run) = run_plan(p, masks) else {
return None;
};
let mut prog = empty_pike_prog();
prog.min_bytes = run.min;
prog.byte_mode = p.raw_bytes || p.byte_mode;
prog.captures = p.captures;
prog.names = pike_clone_names(&p.capture_names);
prog.has_names = pike_has_names(&prog.names);
prog.run = Some(run);
Some(prog)
}

/// For small bounds a block search beats repeated probes on sparse input.
pub(crate) const RUN_BLOCK: u64 = 64;

/// First offset in `d[from..end]` not equal to `c`, or `end` when every byte equals `c`.
#[inline]
pub(crate) fn run_find_not_byte(c: u8, d: &[u8], from: u64, end: u64) -> u64 {
assert!(from <= end && end <= d.len() as u64);
let rem: u64 = end.wrapping_sub(from);
if rem >= 32 {
let mut pos: u64 = from;
let lim: u64 = end.wrapping_sub(32);
while pos < lim {
let m: u32 = (!U8x32::load(d, pos as usize).eq(U8x32::splat(c))).bitmask();
if m != 0 {
return pos.wrapping_add(m.trailing_zeros() as u32 as u64);
}
pos = pos.wrapping_add(32);
}
let tail: u32 = (!U8x32::load(d, lim as usize).eq(U8x32::splat(c))).bitmask();
if tail != 0 {
return lim.wrapping_add(tail.trailing_zeros() as u32 as u64);
}
return end;
}
if rem >= 16 {
let m0: u32 = (!U8x16::load(d, from as usize).eq(U8x16::splat(c))).bitmask();
if m0 != 0 {
return from.wrapping_add(m0.trailing_zeros() as u32 as u64);
}
let lim: u64 = end.wrapping_sub(16);
if lim > from {
let m1: u32 = (!U8x16::load(d, lim as usize).eq(U8x16::splat(c))).bitmask();
if m1 != 0 {
return lim.wrapping_add(m1.trailing_zeros() as u32 as u64);
}
}
return end;
}
let mut pos: u64 = from;
while pos < end {
if d[pos as usize] != c {
return pos;
}
pos = pos.wrapping_add(1);
}
end
}

/// Earliest start `>= from` in `d` where both `d[at]` and `d[at + need - 1]` equal `c`,
/// using a 128-byte SIMD first-byte gate with a second-byte check at `need - 1`. Returns the
/// tail position once fewer than 32 candidate starts remain.
pub(crate) fn run_skip_pair(c: u8, d: &[u8], from: u64, need: u64) -> u64 {
assert!(need >= 1 && from <= d.len() as u64 && need <= (d.len() as u64).wrapping_sub(from));
let starts: u64 = (d.len() as u64).wrapping_sub(need).wrapping_add(1);
let probe: u64 = need.wrapping_sub(1);
let s1 = &d[..starts as usize];
let s2 = &d[probe as usize..probe.wrapping_add(starts) as usize];
if s1.len() as u64 != starts || s2.len() as u64 != starts {
return from;
}
let vc: U8x32 = U8x32::splat(c);
let mut at: u64 = from;
if starts >= 128 {
let lim128: u64 = starts.wrapping_sub(128);
while at <= lim128 {
let c0 = U8x32::load(s1, at as usize).eq(vc);
let c1 = U8x32::load(s1, at.wrapping_add(32) as usize).eq(vc);
let c2 = U8x32::load(s1, at.wrapping_add(64) as usize).eq(vc);
let c3 = U8x32::load(s1, at.wrapping_add(96) as usize).eq(vc);
if ((c0 | c1) | (c2 | c3)).bitmask() != 0 {
let ha: u64 = (c0 & U8x32::load(s2, at as usize).eq(vc)).bitmask() as u64 | (((c1 & U8x32::load(s2, at.wrapping_add(32) as usize).eq(vc)).bitmask() as u64) << 32u64);
if ha != 0 {
return at.wrapping_add(ha.trailing_zeros() as u64);
}
let hb: u64 = (c2 & U8x32::load(s2, at.wrapping_add(64) as usize).eq(vc)).bitmask() as u64 | (((c3 & U8x32::load(s2, at.wrapping_add(96) as usize).eq(vc)).bitmask() as u64) << 32u64);
if hb != 0 {
return at.wrapping_add(64).wrapping_add(hb.trailing_zeros() as u64);
}
}
at = at.wrapping_add(128);
}
}
if starts >= 32 {
let lim32: u64 = starts.wrapping_sub(32);
while at <= lim32 {
let m: u32 = (U8x32::load(s1, at as usize).eq(vc) & U8x32::load(s2, at as usize).eq(vc)).bitmask();
if m != 0 {
return at.wrapping_add(m.trailing_zeros() as u32 as u64);
}
at = at.wrapping_add(32);
}
}
at
}

/// Single-byte specialization of `run_bytes`, avoiding `ByteSet` copying and mode dispatch.
pub(crate) fn run_single_byte(c: u8, d: &[u8], from: u64, need: u64, limit: u64) -> Option<Span> {
assert!(need >= 1 && from <= d.len() as u64);
let len: u64 = d.len() as u64;
let mut at: u64 = from;
let probe_off: u64 = need.wrapping_sub(1);
while need <= len.wrapping_sub(at) {
if d[at.wrapping_add(probe_off) as usize] != c {
at = at.wrapping_add(need);
let left: u64 = len.wrapping_sub(at);
if need > left {
return None;
}
if need < RUN_BLOCK {
if need == 1 {
at = rt::bytes::find_byte(d, at, len, c);
} else if left >= need.wrapping_add(31) {
at = run_skip_pair(c, d, at, need);
}
}
continue;
}
let rem: u64 = len.wrapping_sub(at);
let end: u64 = at.wrapping_add((if limit < rem {
limit
} else {
rem
}));
let stop: u64 = run_find_not_byte(c, d, at, end);
if stop.wrapping_sub(at) >= need {
return Some(Span { lo: at, hi: stop });
}
at = stop.wrapping_add(1);
}
None
}

/// Test the last required byte first. A blocker rules out all `need` starts at once.
/// Otherwise extend to the first nonmember with SIMD. Failed runs are disjoint.
pub(crate) fn run_bytes(set: ByteSet, d: &[u8], from: u64, need: u64, limit: u64) -> Option<Span> {
let mut at = from;
while need <= d.len() as u64 - at {
if !set.contains(d[(at + need - 1) as usize]) {
at += need;
if need < RUN_BLOCK && at < d.len() as u64 {
at = set.find_first(d, at).unwrap_or_else(|| d.len() as u64);
}
continue;
}
let end = at + limit.min(d.len() as u64 - at);
let stop = set.find_first_not(&d[..end as usize], at).unwrap_or(end);
if stop - at >= need {
return Some(Span { lo: at, hi: stop });
}
at = stop + 1;
}
None
}

/// With wide members only an ASCII nonmember at the probe is a certain blocker. A high
/// byte could be part of a scalar, so walk those in order and let invalid bytes end a run.
pub(crate) fn run_scalars(ascii: ByteSet, mask: u64, starts: ByteSet, alpha: &Alphabet, d: &[u8], from: u64, need: u64, limit: u64) -> Option<Span> {
let mut at = if alpha.raw_ill {
align_utf8_ceil(d, from)
} else {
from
};
let no_ascii = matches!(ascii.mode(), ByteSetMode::Empty);
while need <= d.len() as u64 - at {
if no_ascii {
at = rt::bytes::find_non_ascii(d, at, d.len() as u64);
if need > d.len() as u64 - at {
break;
}
}
let probe = d[(at + need - 1) as usize];
if probe < 128 && !ascii.contains(probe) {
at += need;
if need < RUN_BLOCK {
at = starts.find_first(d, at).unwrap_or_else(|| d.len() as u64);
}
continue;
}
let lo = at;
let mut n: u64 = 0;
while at < d.len() as u64 && n < limit {
if d[at as usize] < 128 {
let end = at + (limit - n).min(d.len() as u64 - at);
let stop = ascii.find_first_not(&d[..end as usize], at).unwrap_or(end);
n += stop - at;
at = stop;
if at == end || d[at as usize] < 128 {
break;
}
}
let step = pike_step(alpha, d, at);
if step.width == 0 || ((mask >> step.cls) & 1) == 0 {
break;
}
n += 1;
at += step.width;
}
if n >= need {
return Some(Span { lo, hi: at });
}
if at == d.len() as u64 {
break;
}
at = if alpha.raw_ill {
align_utf8_ceil(d, at + 1)
} else {
at + 1
};
}
None
}

/// `d[start..pos]` repeats the first unit. Extend by comparing two slices one period apart.
pub(crate) fn run_period_end(d: &[u8], start: u64, width: u64, end: u64) -> u64 {
let mut pos = start + width;
while end - pos >= 32 {
let a = U8x32::load(d, (pos - width) as usize);
let b = U8x32::load(d, pos as usize);
let diff = (!a.eq(b)).bitmask();
if diff != 0 {
return pos + (diff as u64).trailing_zeros() as u64;
}
pos += 32;
}
while pos < end && d[pos as usize] == d[(pos - width) as usize] {
pos += 1;
}
pos
}

pub(crate) fn run_literal(unit: &[u8], d: &[u8], from: u64, need: u64, limit: u64) -> Option<Span> {
let mut at = from;
let last = d.len() as u64 - need;
while at <= last {
let lo = rt::bytes::find(d, at, last + unit.len() as u64, unit);
if lo > last {
break;
}
let end = lo + limit.min(d.len() as u64 - lo);
let stop = run_period_end(d, lo, unit.len() as u64, end);
if stop - lo >= need {
return Some(Span { lo, hi: stop - (stop - lo) % unit.len() as u64 });
}
// The unequal pair at stop-width and stop eliminates every start through
// stop-width. Keep the last width-1 bytes: the next unit can overlap them.
at = stop - unit.len() as u64 + 1;
}
None
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RunQuery {
Any,
First,
Longest,
Whole,
}

#[inline]
pub(crate) fn run_find(run: &CountedRun, alpha: &Alphabet, d: &[u8], from: u64, query: RunQuery) -> Option<Span> {
let n: u64 = d.len() as u64;
if from > n || run.min == 0 || run.min > n - from {
return None;
}
let whole = matches!(query, RunQuery::Whole);
let shortest = matches!(query, RunQuery::Any) || (run.lazy && matches!(query, RunQuery::First));
let limit = if shortest {
run.min
} else {
run.max
};
if run.single < 256 {
if whole && n > limit {
return None;
}
if whole && n == 0 {
return None;
}
let need: u64 = if whole {
n
} else {
run.min
};
let hit = run_single_byte(run.single as u8, d, from, need, limit);
if whole && let Some(sp) = hit && (sp.lo != 0 || sp.hi != n) {
return None;
}
return hit;
}
let hit: Option<Span> = match &run.atom {
RunAtom::Bytes(set) => {
if whole && n > limit {
return None;
}
run_bytes(*set, d, from, if whole {
n
} else {
run.min
}, limit)
},
RunAtom::Scalars { ascii, wide, starts } => run_scalars(*ascii, *wide, *starts, alpha, d, from, run.min, limit),
RunAtom::Literal(unit) => {
if whole && (n > limit || n % unit.len() as u64 != 0) {
return None;
}
run_literal(unit.as_bytes(), d, from, if whole {
n
} else {
run.min
}, limit)
},
};
if whole && let Some(sp) = hit && (sp.lo != 0 || sp.hi != n) {
return None;
}
hit
}

/// The implicit start/end saves and every explicit capture are known from the one span.
pub(crate) fn run_slots(run: &CountedRun, d: &[u8], sp: Span, nslots: u64, w: &mut PikeWork) {
if nslots < 2 {
return;
}
w.best_slots[0] = sp.lo;
w.best_slots[1] = sp.hi;
if nslots == 2 {
return;
}
match &run.groups {
RunGroups::Unit(outer) => {
let last = match &run.atom {
RunAtom::Bytes(..) => sp.hi - 1,
RunAtom::Scalars { .. } => {
// In lossy mode a stray continuation byte is a 1-byte unit, so only keep
// the backed-up offset when a valid UTF-8 scalar ends right at `sp.hi`.
let p = align_utf8_floor(d, sp.lo, sp.hi - 1);
if match_utf8(d, p) == sp.hi - p {
p
} else {
sp.hi - 1
}
},
RunAtom::Literal(unit) => sp.hi - unit.len() as u64,
};
for i in 1..(nslots / 2) {
w.best_slots[(i * 2) as usize] = if i <= *outer {
sp.lo
} else {
last
};
w.best_slots[(i * 2 + 1) as usize] = sp.hi;
}
},
RunGroups::Sequence(saves) => {
let extra = sp.hi - sp.lo - run.min;
for &save in saves.iter() {
let n = save.prefix.required + save.prefix.room.min(extra);
w.best_slots[save.slot as usize] = sp.lo + n;
}
},
}
}
