//! `apps/bsed/vm/addr.blood`.
use crate::*;

/// Whether an address may be evaluated ahead of `G;h` when folding `G;h;d`: forms that record VM
/// state (a regex updates `last_regex`, a range advances a slot) are refused. `.Last` is allowed
/// even though it may flush due output, latch `broken_pipe`, or probe the reader (opening a later
/// file, reporting an unreadable file, or failing on a read error), because `G` and unaddressed `h`
/// always fall straight through to `d` without touching output, the reader, `w` files, or control
/// flow.
pub(crate) fn vm_addr_is_pure(addr: AddrRange) -> bool {
match addr.spec {
AddrSpec::Any => true,
AddrSpec::Range { .. } => false,
AddrSpec::One(a) => match a {
AddrKind::Line(..) | AddrKind::Last | AddrKind::Step { .. } => true,
AddrKind::Regex(..) | AddrKind::RelPlus(..) | AddrKind::RelMult(..) => false,
},
}
}

// ============================================================================
// Addresses
// ============================================================================
/// Resolves `re` to an index into `prog.regexes`, remembering it as the last regex. `//` (`None`)
/// takes the remembered one and fails with exit code 2 when no regex has been evaluated yet.
pub(crate) fn vm_resolve_regex(st: &mut VmState, re: Option<RegexId>) -> Result<u64, SedError> {
match re {
Some(id) => {
st.last_regex = Some(id);
Ok(id.raw as u64)
},
None => match st.last_regex {
Some(prev) => Ok(prev.raw as u64),
None => Err(make_error("no previous regular expression")),
},
}
}

/// `!` inverts a decision: `No` becomes a match, and `Inside`/`End` become no match.
pub(crate) fn vm_apply_neg(mk: MatchKind, negated: bool) -> MatchKind {
if !negated {
return mk;
}
match mk {
MatchKind::No => MatchKind::End,
MatchKind::Inside => MatchKind::No,
MatchKind::End => MatchKind::No,
}
}

/// Whether `a` is the `0` of `0,/re/`, whose range is already open on the first line.
pub(crate) fn vm_is_zero_line(a: AddrKind) -> bool {
match a {
AddrKind::Line(n) => n == 0,
AddrKind::Last | AddrKind::Step { .. } | AddrKind::Regex(..) | AddrKind::RelPlus(..) | AddrKind::RelMult(..) => false,
}
}

/// Whether `a` is a plain line number, the one address kind GNU treats as absolute in a range.
pub(crate) fn vm_is_plain_line(a: AddrKind) -> bool {
match a {
AddrKind::Line(..) => true,
AddrKind::Last | AddrKind::Step { .. } | AddrKind::Regex(..) | AddrKind::RelPlus(..) | AddrKind::RelMult(..) => false,
}
}

/// The line number of a `.Line` address, and `0` for every other kind.
pub(crate) fn vm_line_addr(a: AddrKind) -> u64 {
match a {
AddrKind::Line(n) => n,
AddrKind::Last | AddrKind::Step { .. } | AddrKind::Regex(..) | AddrKind::RelPlus(..) | AddrKind::RelMult(..) => 0,
}
}

/// Evaluates one address against this line, updating the last regex and probing EOF lazily for `$`.
/// A `.Step` has a positive stride: the parser represents `M~0` as `.Line(M)`.
pub(crate) fn vm_match_single(prog: &Program, st: &mut VmState, out: &mut OutWriter, a: AddrKind) -> Result<bool, SedError> {
match a {
AddrKind::Line(n) => Ok(st.line_num == n),
AddrKind::Last => vm_is_last_line(st, out),
AddrKind::Step { first, step } => Ok(st.line_num >= first && (st.line_num - first) % step == 0),
AddrKind::Regex(re) => {
let idx: u64 = vm_resolve_regex(st, re)?;
regex_is_match(&prog.regexes[idx as usize], idx, vm_ps_view(&st.ps, st.ps_start), &mut st.re_scratch)
},
AddrKind::RelPlus(..) | AddrKind::RelMult(..) => Ok(false),
}
}

/// Opens a range whose first address matched: decides whether it also ends on this line.
pub(crate) fn vm_open_range(prog: &Program, st: &mut VmState, out: &mut OutWriter, a2: AddrKind, slot: u64) -> Result<MatchKind, SedError> {
match a2 {
AddrKind::Line(n) => {
if n <= st.line_num {
st.range_states[slot as usize].active = false;
return Ok(MatchKind::End);
}
st.range_states[slot as usize].end_line = n;
Ok(MatchKind::Inside)
},
AddrKind::RelPlus(offset) => {
if offset == 0 {
st.range_states[slot as usize].active = false;
return Ok(MatchKind::End);
}
st.range_states[slot as usize].end_line = st.line_num.saturating_add(offset);
Ok(MatchKind::Inside)
},
AddrKind::RelMult(mult) => {
if mult == 0 {
st.range_states[slot as usize].active = false;
return Ok(MatchKind::End);
}
let q: u64 = st.line_num / mult;
st.range_states[slot as usize].end_line = if q >= u64::MAX / mult {
u64::MAX
} else {
(q + 1) * mult
};
Ok(MatchKind::Inside)
},
AddrKind::Last | AddrKind::Step { .. } => {
let hit: bool = vm_match_single(prog, st, out, a2)?;
if hit {
st.range_states[slot as usize].active = false;
return Ok(MatchKind::End);
}
Ok(MatchKind::Inside)
},
AddrKind::Regex(..) => Ok(MatchKind::Inside),
}
}

/// Decides whether a second address ends an open range on this line.
pub(crate) fn vm_close_range(prog: &Program, st: &mut VmState, out: &mut OutWriter, a2: AddrKind, slot: u64) -> Result<MatchKind, SedError> {
match a2 {
AddrKind::Line(..) => {
if st.line_num > st.range_states[slot as usize].end_line {
st.range_states[slot as usize].active = false;
return Ok(MatchKind::No);
}
if st.line_num == st.range_states[slot as usize].end_line {
st.range_states[slot as usize].active = false;
return Ok(MatchKind::End);
}
Ok(MatchKind::Inside)
},
AddrKind::RelPlus(..) | AddrKind::RelMult(..) => {
if st.line_num >= st.range_states[slot as usize].end_line {
st.range_states[slot as usize].active = false;
return Ok(MatchKind::End);
}
Ok(MatchKind::Inside)
},
AddrKind::Last | AddrKind::Step { .. } | AddrKind::Regex(_) => {
let hit: bool = vm_match_single(prog, st, out, a2)?;
if hit {
st.range_states[slot as usize].active = false;
return Ok(MatchKind::End);
}
Ok(MatchKind::Inside)
},
}
}

/// A two-address range: `(active, hit_zero)` spells GNU's inactive / active / closed states, since
/// a range that has already run is `!active && hit_zero`.
pub(crate) fn vm_eval_range(prog: &Program, st: &mut VmState, out: &mut OutWriter, a1: AddrKind, a2: AddrKind, slot: u64) -> Result<MatchKind, SedError> {
let active: bool = st.range_states[slot as usize].active;
let started: bool = st.range_states[slot as usize].hit_zero;
if !active {
if vm_is_zero_line(a1) {
// `0,/re/` is open before the first line, so the regex is tested on line 1.
if started {
return Ok(MatchKind::No);
}
st.range_states[slot as usize].hit_zero = true;
st.range_states[slot as usize].active = true;
let hit2: bool = vm_match_single(prog, st, out, a2)?;
if hit2 {
st.range_states[slot as usize].active = false;
return Ok(MatchKind::End);
}
return Ok(MatchKind::Inside);
}
if vm_is_plain_line(a1) {
// A line number is absolute: it opens once input reaches it, except an N,M range
// whose start was skipped by an earlier delete does not match past M.
let n1: u64 = vm_line_addr(a1);
if started || st.line_num < n1 {
return Ok(MatchKind::No);
}
if st.line_num > n1 && vm_is_plain_line(a2) && st.line_num > vm_line_addr(a2) {
st.range_states[slot as usize].hit_zero = true;
return Ok(MatchKind::No);
}
} else {
let hit1: bool = vm_match_single(prog, st, out, a1)?;
if !hit1 {
return Ok(MatchKind::No);
}
}
st.range_states[slot as usize].hit_zero = true;
st.range_states[slot as usize].active = true;
return vm_open_range(prog, st, out, a2, slot);
}
vm_close_range(prog, st, out, a2, slot)
}

/// Evaluates a command's address range, including `!`. Callers must check `st.broken_pipe` because
/// probing `$` flushes due output before reading or opening a later file.
pub(crate) fn vm_eval_addr(prog: &Program, st: &mut VmState, out: &mut OutWriter, addr: AddrRange) -> Result<MatchKind, SedError> {
match addr.spec {
AddrSpec::Any => Ok(vm_apply_neg(MatchKind::End, addr.negated)),
AddrSpec::One(a1) => {
let hit: bool = vm_match_single(prog, st, out, a1)?;
let base: MatchKind = if hit {
MatchKind::End
} else {
MatchKind::No
};
Ok(vm_apply_neg(base, addr.negated))
},
AddrSpec::Range { a1, a2, slot } => {
let raw: MatchKind = vm_eval_range(prog, st, out, a1, a2, slot as u64)?;
Ok(vm_apply_neg(raw, addr.negated))
},
}
}
