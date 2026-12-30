//! `apps/bsed/fast/subst.blood`.
use crate::*;

/// Returns `.Passthrough` when `stage` is empty, otherwise appends unchanged `data` and returns `.Stage`.
#[inline(always)]
pub(crate) fn fast_emit_unchanged(stage: &mut Bytes, data: &[u8]) -> FastChunkOut {
if stage.is_empty() {
return FastChunkOut::Passthrough;
}
rt::push_bytes(stage, data);
FastChunkOut::Stage
}

// ---------------------------------------------------------------------------
// Path E1: one unaddressed global substitution
// ---------------------------------------------------------------------------
pub(crate) fn fast_chunk_single_subst(prog: &Program, subst_id: SubstId, data: &[u8], st: &mut FastRun, stage: &mut Bytes, line_out: &mut Bytes, slab: &mut Bytes, scratch: &mut RegexScratch) -> Result<FastChunkOut, SedError> {
let sid: u64 = subst_id.raw as u64;
if sid >= prog.substs.len() as u64 {
return Ok(FastChunkOut::Stage);
}
let Some(re) = prog.substs[sid as usize].re else {
return Ok(FastChunkOut::Stage);
};
let rid: u64 = re.raw as u64;
if prog.substs[sid as usize].print {
// `analyze_fast_plan` selects `SingleRegexSubst` with `print` only under `-n` / `#n`,
// so emit only matched lines and settle `st.pend` per emitted line (never per chunk).
if rid < prog.regexes.len() as u64 && prog.substs[sid as usize].is_plain_literal && prog.substs[sid as usize].nth <= 1 {
if let RegexEngine::Literal { needle, icase } = &prog.regexes[rid as usize].engine {
let nv = needle;
if !nv.is_empty() && rt::bytes::find_byte(nv, 0, nv.len() as u64, st.sep) == nv.len() as u64 {
fast_quiet_lit_chunk(data, nv, &prog.substs[sid as usize].plain_repl, *icase, prog.substs[sid as usize].global, st, stage);
return Ok(FastChunkOut::Stage);
}
}
}
let _ = fast_single_subst_general(prog, sid, rid, data, st, stage, line_out, scratch)?;
return Ok(FastChunkOut::Stage);
}
fast_begin_all(stage, st, data);
if rid < prog.regexes.len() as u64 {
if prog.substs[sid as usize].is_plain_literal && prog.substs[sid as usize].nth <= 1 {
match &prog.regexes[rid as usize].engine {
RegexEngine::Literal { needle, icase } => {
let nv = needle;
if !nv.is_empty() && rt::bytes::find_byte(nv, 0, nv.len() as u64, st.sep) == nv.len() as u64 {
let rv = &prog.substs[sid as usize].plain_repl;
let is_global = prog.substs[sid as usize].global;
if *icase || !is_global {
let res = if !*icase && rt::bytes::eq(nv, rv) {
fast_emit_unchanged(stage, data)
} else {
fast_single_lit_chunk(data, nv, rv, *icase, is_global, st.sep, stage)
};
fast_end_all(st, data);
return Ok(res);
}
}
},
RegexEngine::AnchorStart | RegexEngine::AnchorEnd => if !prog.regexes[rid as usize].multiline {
let rv = &prog.substs[sid as usize].plain_repl;
let r: Option<FastChunkOut> = if matches!(prog.regexes[rid as usize].engine, RegexEngine::AnchorStart) {
fast_anchor_chunk(data, b"", rv, 0, st.sep, stage, slab)
} else {
fast_anchor_chunk(data, b"", rv, 1, st.sep, stage, slab)
};
if let Some(res) = r {
fast_end_all(st, data);
return Ok(res);
}
},
RegexEngine::Dfa { .. } => {
let tm: u8 = prog.regexes[rid as usize].trim_mode;
if tm > 0 && prog.substs[sid as usize].plain_repl.is_empty() && prog.regexes[rid as usize].trim_table.len() == 256 && prog.regexes[rid as usize].trim_table[st.sep as u64 as usize] == 0 {
let tv = &prog.regexes[rid as usize].trim_table;
let r: Option<FastChunkOut> = if tm >= 3 {
fast_anchor_chunk(data, tv, b"", 3, st.sep, stage, slab)
} else {
fast_anchor_chunk(data, tv, b"", 2, st.sep, stage, slab)
};
if let Some(res) = r {
fast_end_all(st, data);
return Ok(res);
}
}
},
RegexEngine::ByteClassPlus { table, is_range, range_lo, range_hi, .. } => {
if prog.substs[sid as usize].global && table[st.sep as u64 as usize] == 0 {
let res: FastChunkOut = if *is_range && (st.sep < *range_lo || st.sep > *range_hi) {
fast_class_range_replace(data, *range_lo, *range_hi, &prog.substs[sid as usize].plain_repl, b"", false, stage, slab)
} else if fast_class_run_replace(data, *table, &prog.substs[sid as usize].plain_repl, stage) {
FastChunkOut::Passthrough
} else {
FastChunkOut::Stage
};
fast_end_all(st, data);
return Ok(res);
}
},
_ => {},
}
} else if prog.substs[sid as usize].global && prog.substs[sid as usize].nth <= 1 {
if let RegexEngine::ByteClassPlus { table, is_range, range_lo, range_hi, .. } = &prog.regexes[rid as usize].engine {
if *is_range && table[st.sep as u64 as usize] == 0 && (st.sep < *range_lo || st.sep > *range_hi) && stage.is_empty() {
let (ok, pi, si) = fast_class_affix(&prog.substs[sid as usize], prog.regexes[rid as usize].num_groups == 1);
if ok {
let rn: u64 = prog.substs[sid as usize].repl.len() as u64;
let pre: &[u8] = if pi < rn {
match &prog.substs[sid as usize].repl[pi as usize] {
ReplPart::Literal(bytes) => bytes,
_ => &b""[..],
}
} else {
&b""[..]
};
let suf: &[u8] = if si < rn {
match &prog.substs[sid as usize].repl[si as usize] {
ReplPart::Literal(bytes) => bytes,
_ => &b""[..],
}
} else {
&b""[..]
};
let res: FastChunkOut = fast_class_range_replace(data, *range_lo, *range_hi, pre, suf, true, stage, slab);
if !matches!(res, FastChunkOut::Stage) {
fast_end_all(st, data);
return Ok(res);
}
}
}
}
}
match &prog.regexes[rid as usize].engine {
RegexEngine::PivotPair { pivot, left_table, right_table, left_group, right_group, .. } => {
if prog.substs[sid as usize].global && prog.substs[sid as usize].nth <= 1 && *pivot != st.sep && left_table[st.sep as u64 as usize] == 0 && right_table[st.sep as u64 as usize] == 0 {
let res: FastChunkOut = fast_pivot_pair_replace(prog, sid, data, *pivot, *left_table, *right_table, *left_group, *right_group, stage, slab);
fast_end_all(st, data);
return Ok(res);
}
},
_ => {},
}
}
let passthrough: bool = fast_single_subst_general(prog, sid, rid, data, st, stage, line_out, scratch)?;
fast_end_all(st, data);
if passthrough {
Ok(FastChunkOut::Passthrough)
} else {
Ok(FastChunkOut::Stage)
}
}

/// Matches `[Literal] (&|\0|\1) [Literal]` replacements (no case mods); `len` marks absent affix.
pub(crate) fn fast_class_affix(sub: &SubstCmd, has_g1: bool) -> (bool, u64, u64) {
let n: u64 = sub.repl.len() as u64;
let mut pre: u64 = n;
let mut suf: u64 = n;
let mut seen: bool = false;
for i in 0u64..n {
match &sub.repl[i as usize] {
ReplPart::Literal(..) => if !seen {
if pre < n {
return (false, n, n);
}
pre = i;
} else {
if suf < n {
return (false, n, n);
}
suf = i;
},
ReplPart::WholeMatch => {
if seen {
return (false, n, n);
}
seen = true;
},
ReplPart::Group(idx) => {
if seen || !(*idx == 0 || (has_g1 && *idx == 1)) {
return (false, n, n);
}
seen = true;
},
ReplPart::Case(..) => return (false, n, n),
}
}
(seen, pre, suf)
}

#[inline(always)]
pub(crate) fn fast_anchor_step(data: &[u8], tbl: &[u8], p: u64, mode: u8, repl: &[u8], rv: U8x32, sep: u8, emit: &mut u64, op: &mut u64, changed: &mut bool, dst: &mut [u8]) {
if mode == 0 {
*op = fast_copy_wild(dst, *op, data, *emit, p.wrapping_add(1).wrapping_sub(*emit));
if p.wrapping_add(1) < data.len() as u64 {
*op = fast_emit_repl_wild(dst, *op, repl, repl.len() as u64, rv);
}
*emit = p.wrapping_add(1);
} else if mode == 1 {
*op = fast_copy_wild(dst, *op, data, *emit, p.wrapping_sub(*emit));
*op = fast_emit_repl_wild(dst, *op, repl, repl.len() as u64, rv);
dst[*op as usize] = sep;
*op = (*op).wrapping_add(1);
*emit = p.wrapping_add(1);
} else if mode == 2 {
let ls: u64 = p.wrapping_add(1);
if ls < data.len() as u64 && tbl[data[ls as usize] as u64 as usize] != 0 {
let mut j: u64 = ls.wrapping_add(1);
while j < data.len() as u64 && tbl[data[j as usize] as u64 as usize] != 0 {
j = j.wrapping_add(1);
}
*op = fast_copy_wild(dst, *op, data, *emit, ls.wrapping_sub(*emit));
*emit = j;
*changed = true;
}
} else if p > 0 && tbl[data[p.wrapping_sub(1) as usize] as u64 as usize] != 0 {
let mut s: u64 = p.wrapping_sub(1);
while s > 0 && tbl[data[s.wrapping_sub(1) as usize] as u64 as usize] != 0 {
s = s.wrapping_sub(1);
}
*op = fast_copy_wild(dst, *op, data, *emit, s.wrapping_sub(*emit));
*emit = p;
*changed = true;
}
}

/// Whole-chunk anchored subst into `slab`: `mode` 0=`s/^/r/`, 1=`s/$/r/`, 2=`s/^[c]*//`, 3=`s/[c]*$//`.
#[inline(always)]
pub(crate) fn fast_anchor_chunk(data: &[u8], tbl: &[u8], repl: &[u8], mode: u8, sep: u8, stage: &mut Bytes, slab: &mut Bytes) -> Option<FastChunkOut> {
let rlen: u64 = repl.len() as u64;
let n: u64 = data.len() as u64;
if mode <= 1 && rlen == 0 {
return Some(fast_emit_unchanged(stage, data));
}
let lines: u64 = if mode <= 1 {
fast_count_lines(data, sep)
} else {
0
};
if !stage.is_empty() || (mode <= 1 && (lines > heme_regex::FAST_SPARE_LIMIT / rlen || n > heme_regex::FAST_SPARE_LIMIT.wrapping_sub(lines.wrapping_mul(rlen)))) || n > heme_regex::FAST_SPARE_LIMIT {
return None;
}
let slen: u64 = fast_slab_ensure(slab, n.wrapping_add(lines.wrapping_mul(rlen)).wrapping_add(FAST_SLAB_PAD));
let rv: U8x32 = fast_pack_repl32(repl);
let dst = &mut slab[..slen as usize];
let mut emit: u64 = 0;
let mut op: u64 = if mode == 0 {
fast_emit_repl_wild(dst, 0, repl, rlen, rv)
} else {
0
};
let mut at: u64 = 0;
let mut changed: bool = mode <= 1;
if mode == 2 && tbl[data[0] as u64 as usize] != 0 {
let mut j: u64 = 1;
while j < n && tbl[data[j as usize] as u64 as usize] != 0 {
j = j.wrapping_add(1);
}
emit = j;
at = j;
changed = true;
}
while n.wrapping_sub(at) >= 64 {
let mut mask: u64 = rt::bytes::mask64(data, at, sep);
while mask != 0 {
let p: u64 = at.wrapping_add(mask.trailing_zeros() as u64);
mask = rt::u64_::clear_lowest(mask);
fast_anchor_step(data, tbl, p, mode, repl, rv, sep, &mut emit, &mut op, &mut changed, dst);
}
at = at.wrapping_add(64);
}
while at < n {
let p: u64 = rt::bytes::find_byte(data, at, n, sep);
if p >= n {
break;
}
fast_anchor_step(data, tbl, p, mode, repl, rv, sep, &mut emit, &mut op, &mut changed, dst);
at = p.wrapping_add(1);
}
if mode == 3 && data[n.wrapping_sub(1) as usize] != sep {
fast_anchor_step(data, tbl, n, 3, repl, rv, sep, &mut emit, &mut op, &mut changed, dst);
}
if !changed {
return Some(FastChunkOut::Passthrough);
}
if emit < n {
op = fast_copy_wild(dst, op, data, emit, n.wrapping_sub(emit));
if mode == 1 {
op = fast_emit_repl_wild(dst, op, repl, rlen, rv);
}
}
Some(FastChunkOut::Slab(op))
}

/// Safe upper bound on output bytes for replacing maximal `[class]+` runs with `repl` (or `pre+match+suf`).
#[inline]
pub(crate) fn fast_class_spare_max(data_len: u64, repl_len: u64, keep: bool) -> Option<u64> {
if data_len == 0 {
return Some(0);
}
let extra: u64 = if keep {
repl_len
} else if repl_len <= 1 {
0
} else {
repl_len.wrapping_sub(1)
};
if extra == 0 {
return if data_len <= heme_regex::FAST_SPARE_LIMIT {
Some(data_len)
} else {
None
};
}
let cap_lim: u64 = heme_regex::fast_lit_spare_cap_lim(data_len);
if data_len >= cap_lim {
return None;
}
let max_runs: u64 = data_len.wrapping_add(1) / 2;
if extra > cap_lim.wrapping_sub(data_len) / max_runs {
None
} else {
Some(data_len.wrapping_add(max_runs.wrapping_mul(extra)))
}
}

/// Replaces the runs of one 64-byte block from its membership mask into `w`, starting outside a run.
#[inline(always)]
pub(crate) fn fast_class_walk_spare(data: &[u8], repl: &[u8], mask: u64, at: u64, emit_pos: u64, w: &mut SpareWriter) -> (u64, bool) {
let all: u64 = 0xFFFF_FFFF_FFFF_FFFF;
let mut emit: u64 = emit_pos;
let mut m: u64 = mask;
while m != 0 {
let tz: u64 = m.trailing_zeros() as u64;
w.push_bytes(&data[emit as usize..at.wrapping_add(tz) as usize]);
let z: u64 = (!m) & all.wrapping_shl(tz as u32);
if z == 0 {
return (at.wrapping_add(tz), true);
}
let rel: u64 = z.trailing_zeros() as u64;
w.push_bytes(repl);
emit = at.wrapping_add(rel);
m = m & all.wrapping_shl(rel as u32);
}
(emit, false)
}

/// 64-bit membership mask for `lo <= data[at + i] <= hi` using 2x `u8x32` with one slice check.
#[inline(always)]
pub(crate) fn fast_range_mask64(data: &[u8], at: u64, lo_v: U8x32, span: u8) -> u64 {
let w = &data[at as usize..at.wrapping_add(64) as usize];
let w0_: &[_; 64] = rt::window(w, 0);
let m0: u32 = (U8x32::load(w0_, 0) - lo_v).le(U8x32::splat(span)).bitmask();
let m1: u32 = (U8x32::load(w0_, 32) - lo_v).le(U8x32::splat(span)).bitmask();
m0 as u64 | ((m1 as u64) << 32u64)
}

#[inline(always)]
pub(crate) fn fast_class_emit_run(dst: &mut [u8], op_in: u64, data: &[u8], rs: u64, re: u64, repl: &[u8], rlen: u64, rv: U8x32, suf: &[u8], sv: U8x32, keep: bool) -> u64 {
let op: u64 = fast_emit_repl_wild(dst, op_in, repl, rlen, rv);
if keep {
let o1: u64 = fast_copy_wild(dst, op, data, rs, re.wrapping_sub(rs));
fast_emit_repl_wild(dst, o1, suf, suf.len() as u64, sv)
} else {
op
}
}

#[inline(always)]
pub(crate) fn fast_class_walk_slice(data: &[u8], repl: &[u8], rlen: u64, rv: U8x32, suf: &[u8], sv: U8x32, keep: bool, mask: u64, at: u64, emit_pos: u64, dst: &mut [u8], op_in: u64) -> (u64, u64, bool) {
let all: u64 = 0xFFFF_FFFF_FFFF_FFFF;
let mut emit: u64 = emit_pos;
let mut op: u64 = op_in;
let mut m: u64 = mask;
while m != 0 {
let tz: u64 = m.trailing_zeros() as u64;
op = fast_copy_wild(dst, op, data, emit, at.wrapping_add(tz).wrapping_sub(emit));
let z: u64 = (!m) & all.wrapping_shl(tz as u32);
if z == 0 {
return (at.wrapping_add(tz), op, true);
}
let rel: u64 = z.trailing_zeros() as u64;
op = fast_class_emit_run(dst, op, data, at.wrapping_add(tz), at.wrapping_add(rel), repl, rlen, rv, suf, sv, keep);
emit = at.wrapping_add(rel);
m = m & all.wrapping_shl(rel as u32);
}
(emit, op, false)
}

/// Inner `s/[class]+/repl/g` into `dst`; yields `(at, emit, op, in_run, need_copy)` on gaps `> FAST_MEMCPY_MIN`.
#[inline(always)]
pub(crate) fn fast_class_range_step(data: &[u8], at_in: u64, emit_in: u64, op_in: u64, in_in: bool, lo: u8, span: u8, lo_v: U8x32, repl: &[u8], rlen: u64, rv: U8x32, suf: &[u8], sv: U8x32, keep: bool, dst: &mut [u8]) -> (u64, u64, u64, bool, bool) {
let all: u64 = 0xFFFF_FFFF_FFFF_FFFF;
let n: u64 = data.len() as u64;
let mut at: u64 = at_in;
let mut emit: u64 = emit_in;
let mut op: u64 = op_in;
let mut in_run: bool = in_in;
while n.wrapping_sub(at) >= 64 {
let m: u64 = fast_range_mask64(data, at, lo_v, span);
if in_run {
if m == all {
at = at.wrapping_add(64);
continue;
}
let rel_end: u64 = (!m).trailing_zeros() as u64;
op = fast_class_emit_run(dst, op, data, emit, at.wrapping_add(rel_end), repl, rlen, rv, suf, sv, keep);
emit = at.wrapping_add(rel_end);
in_run = false;
let rest: u64 = m & all.wrapping_shl(rel_end as u32);
if rest != 0 {
let (e, o, r) = fast_class_walk_slice(data, repl, rlen, rv, suf, sv, keep, rest, at, emit, dst, op);
emit = e;
op = o;
in_run = r;
}
at = at.wrapping_add(64);
continue;
}
if m == 0 {
at = at.wrapping_add(64);
while n.wrapping_sub(at) >= 128 {
let w = &data[at as usize..at.wrapping_add(128) as usize];
let w1_: &[_; 128] = rt::window(w, 0);
let z0: M8x32 = (U8x32::load(w1_, 0) - lo_v).le(U8x32::splat(span));
let z1: M8x32 = (U8x32::load(w1_, 32) - lo_v).le(U8x32::splat(span));
let z2: M8x32 = (U8x32::load(w1_, 64) - lo_v).le(U8x32::splat(span));
let z3: M8x32 = (U8x32::load(w1_, 96) - lo_v).le(U8x32::splat(span));
if ((z0 | z1) | (z2 | z3)).any() {
break;
}
at = at.wrapping_add(128);
}
continue;
}
if at.wrapping_sub(emit) > FAST_MEMCPY_MIN {
return (at, emit, op, false, true);
}
let (e2, o2, r2) = fast_class_walk_slice(data, repl, rlen, rv, suf, sv, keep, m, at, emit, dst, op);
emit = e2;
op = o2;
in_run = r2;
at = at.wrapping_add(64);
}
while at < n {
let cls: bool = data[at as usize].wrapping_sub(lo) <= span;
if !in_run {
if cls {
if at.wrapping_sub(emit) > FAST_MEMCPY_MIN {
return (at, emit, op, false, true);
}
op = fast_copy_wild(dst, op, data, emit, at.wrapping_sub(emit));
emit = at;
in_run = true;
}
} else if !cls {
op = fast_class_emit_run(dst, op, data, emit, at, repl, rlen, rv, suf, sv, keep);
emit = at;
in_run = false;
}
at = at.wrapping_add(1);
}
if in_run {
op = fast_class_emit_run(dst, op, data, emit, n, repl, rlen, rv, suf, sv, keep);
emit = n;
}
(n, emit, op, false, false)
}

pub(crate) fn fast_class_step_plain(data: &[u8], at: u64, emit: u64, op: u64, ir: bool, lo: u8, sp: u8, lv: U8x32, repl: &[u8], rl: u64, rv: U8x32, dst: &mut [u8]) -> (u64, u64, u64, bool, bool) {
fast_class_range_step(data, at, emit, op, ir, lo, sp, lv, repl, rl, rv, b"", rv, false, dst)
}

pub(crate) fn fast_class_step_keep(data: &[u8], at: u64, emit: u64, op: u64, ir: bool, lo: u8, sp: u8, lv: U8x32, repl: &[u8], rl: u64, rv: U8x32, suf: &[u8], sv: U8x32, dst: &mut [u8]) -> (u64, u64, u64, bool, bool) {
fast_class_range_step(data, at, emit, op, ir, lo, sp, lv, repl, rl, rv, suf, sv, true, dst)
}

pub(crate) fn fast_class_range_replace_slab(data: &[u8], start_at: u64, lo: u8, hi: u8, repl: &[u8], suf: &[u8], keep: bool, slab: &mut Bytes, max_add: u64) -> u64 {
let slen: u64 = fast_slab_ensure(slab, max_add.wrapping_add(FAST_SLAB_PAD));
let span: u8 = hi.wrapping_sub(lo);
let rlen: u64 = repl.len() as u64;
let lo_v: U8x32 = U8x32::splat(lo);
let rv: U8x32 = fast_pack_repl32(repl);
let sv: U8x32 = fast_pack_repl32(suf);
let mut at: u64 = start_at;
let mut emit: u64 = 0;
let mut op: u64 = 0;
let mut in_run: bool = false;
if at > 0 {
copy_bytes(slab, 0, data, 0, at);
emit = at;
op = at;
}
loop {
let (na, ne, no, ni, need_copy) = {
let dst = &mut slab[..slen as usize];
if keep {
fast_class_step_keep(data, at, emit, op, in_run, lo, span, lo_v, repl, rlen, rv, suf, sv, dst)
} else {
fast_class_step_plain(data, at, emit, op, in_run, lo, span, lo_v, repl, rlen, rv, dst)
}
};
if !need_copy {
if data.len() as u64 > ne {
copy_bytes(slab, no, data, ne, (data.len() as u64).wrapping_sub(ne));
}
return no.wrapping_add((data.len() as u64).wrapping_sub(ne));
}
let gap: u64 = na.wrapping_sub(ne);
copy_bytes(slab, no, data, ne, gap);
at = na;
emit = na;
op = no.wrapping_add(gap);
in_run = ni;
}
}

/// `s/[class]+/repl/g` (or `pre+match+suf`) for a contiguous range: skips unchanged chunks, then writes into `slab` or `stage`.
pub(crate) fn fast_class_range_replace(data: &[u8], lo: u8, hi: u8, repl: &[u8], suf: &[u8], keep: bool, stage: &mut Bytes, slab: &mut Bytes) -> FastChunkOut {
let n: u64 = data.len() as u64;
if lo > hi {
return fast_emit_unchanged(stage, data);
}
let lo_v: U8x32 = U8x32::splat(lo);
let span: u8 = hi - lo;
let mut at: u64 = 0;
let mut found: bool = false;
while n - at >= 64 {
if fast_range_mask64(data, at, lo_v, span) != 0 {
found = true;
break;
}
at += 64;
}
if !found {
while at < n {
let b: u8 = data[at as usize];
if b >= lo && b <= hi {
found = true;
break;
}
at += 1;
}
}
if !found {
return fast_emit_unchanged(stage, data);
}
if stage.is_empty() {
if let Some(max_add) = fast_class_spare_max(n, repl.len() as u64 + suf.len() as u64, keep) {
return FastChunkOut::Slab(fast_class_range_replace_slab(data, at, lo, hi, repl, suf, keep, slab, max_add));
}
}
if keep {
return FastChunkOut::Stage;
}
let mut pos: u64 = at;
let mut emit_from: u64 = 0;
while pos < n {
if data[pos as usize] < lo || data[pos as usize] > hi {
pos += 1;
continue;
}
let run_start: u64 = pos;
while pos < n && data[pos as usize] >= lo && data[pos as usize] <= hi {
pos += 1;
}
rt::push_bytes(stage, &data[emit_from as usize..run_start as usize]);
rt::push_bytes(stage, repl);
emit_from = pos;
}
rt::push_bytes(stage, &data[emit_from as usize..n as usize]);
FastChunkOut::Stage
}

/// 64-bit membership mask for an arbitrary ASCII-only class via two `u8x32.swizzle` lookups.
/// `lo_v[b & 15]` holds a bitmask of matching high nibbles `0..7`; `hi_v[8..15]` is 0 so bytes
/// `>= 128` always produce 0.
#[inline(always)]
pub(crate) fn fast_ascii_class_mask64(data: &[u8], at: u64, lo_v: U8x32, hi_v: U8x32, mask_f: U8x32, sh4: U8x32) -> u64 {
let w = &data[at as usize..at.wrapping_add(64) as usize];
let w2_: &[_; 64] = rt::window(w, 0);
let v0: U8x32 = U8x32::load(w2_, 0);
let v1: U8x32 = U8x32::load(w2_, 32);
let h0: U8x32 = lo_v.swizzle(v0 & mask_f) & hi_v.swizzle(v0 >> sh4);
let h1: U8x32 = lo_v.swizzle(v1 & mask_f) & hi_v.swizzle(v1 >> sh4);
let m0: u32 = !h0.eq(U8x32::splat(0u8)).bitmask();
let m1: u32 = !h1.eq(U8x32::splat(0u8)).bitmask();
m0 as u64 | ((m1 as u64) << 32u64)
}

pub(crate) fn fast_class_ascii_replace_spare(data: &[u8], start_at: u64, table: [u8; 256], lo_v: U8x32, hi_v: U8x32, repl: &[u8], w: &mut SpareWriter) {
let all: u64 = 0xFFFF_FFFF_FFFF_FFFF;
let n: u64 = data.len() as u64;
let mask_f: U8x32 = U8x32::splat(15);
let sh4: U8x32 = U8x32::splat(4);
let mut at: u64 = start_at;
let mut emit_pos: u64 = 0;
let mut in_run: bool = false;
while n.wrapping_sub(at) >= 64 {
let m: u64 = fast_ascii_class_mask64(data, at, lo_v, hi_v, mask_f, sh4);
if in_run {
if m == all {
at = at.wrapping_add(64);
continue;
}
let rel_end: u64 = (!m).trailing_zeros() as u64;
w.push_bytes(repl);
emit_pos = at.wrapping_add(rel_end);
in_run = false;
let rest: u64 = m & all.wrapping_shl(rel_end as u32);
if rest != 0 {
let (e, r) = fast_class_walk_spare(data, repl, rest, at, emit_pos, w);
emit_pos = e;
in_run = r;
}
at = at.wrapping_add(64);
continue;
}
if m == 0 {
at = at.wrapping_add(64);
continue;
}
let (e2, r2) = fast_class_walk_spare(data, repl, m, at, emit_pos, w);
emit_pos = e2;
in_run = r2;
at = at.wrapping_add(64);
}
while at < n {
let cls: bool = table[data[at as usize] as u64 as usize] != 0;
if !in_run {
if cls {
w.push_bytes(&data[emit_pos as usize..at as usize]);
emit_pos = at;
in_run = true;
}
} else if !cls {
w.push_bytes(repl);
emit_pos = at;
in_run = false;
}
at = at.wrapping_add(1);
}
if in_run {
w.push_bytes(repl);
emit_pos = n;
}
w.push_bytes(&data[emit_pos as usize..n as usize]);
}

#[inline]
pub(crate) fn fast_class_scalar_replace_into<W: FastByteSink>(data: &[u8], table: [u8; 256], repl: &[u8], out: &mut W) {
let n = data.len() as u64;
let mut pos: u64 = 0;
let mut emit_from: u64 = 0;
while pos < n {
if table[data[pos as usize] as u64 as usize] == 0 {
pos = pos.wrapping_add(1);
continue;
}
let run_start = pos;
while pos < n && table[data[pos as usize] as u64 as usize] != 0 {
pos = pos.wrapping_add(1);
}
out.push_chunk(&data[emit_from as usize..run_start as usize]);
out.push_chunk(repl);
emit_from = pos;
}
out.push_chunk(&data[emit_from as usize..n as usize]);
}

/// `s/[class]+/repl/g` for a non-contiguous class: ASCII-only classes use an exact 128-bit
/// `pshufb` nibble bitmap (2x `u8x32`) + `SpareWriter`; classes containing bytes `>= 128` fall back
/// to the 256-byte LUT with `SpareWriter`.
pub(crate) fn fast_class_run_replace(data: &[u8], table: [u8; 256], repl: &[u8], stage: &mut Bytes) -> bool {
let n: u64 = data.len() as u64;
let mut ascii_only: bool = true;
let mut hi_i: u64 = 128;
while hi_i < 256 {
if table[hi_i as usize] != 0 {
ascii_only = false;
break;
}
hi_i += 1;
}
if ascii_only {
let mut lo_tbl: [u8; 16] = [0u8; 16];
let mut b: u64 = 0;
while b < 128 {
if table[b as usize] != 0 {
let lo_n: u64 = b & 15;
let hi_n: u8 = (b >> 4u64) as u8;
lo_tbl[lo_n as usize] = lo_tbl[lo_n as usize] | (1u8 << hi_n);
}
b += 1;
}
let hi_tbl: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0];
let lo_v: U8x32 = U8x32::from_array(rt::bytes::repeat_lut16_to_32(lo_tbl));
let hi_v: U8x32 = U8x32::from_array(rt::bytes::repeat_lut16_to_32(hi_tbl));
let mask_f: U8x32 = U8x32::splat(15);
let sh4: U8x32 = U8x32::splat(4);
let mut at: u64 = 0;
let mut found: bool = false;
while n - at >= 64 {
if fast_ascii_class_mask64(data, at, lo_v, hi_v, mask_f, sh4) != 0 {
found = true;
break;
}
at += 64;
}
if !found {
while at < n {
if table[data[at as usize] as u64 as usize] != 0 {
found = true;
break;
}
at += 1;
}
}
if !found {
return matches!(fast_emit_unchanged(stage, data), FastChunkOut::Passthrough);
}
if let Some(max_add) = fast_class_spare_max(n, repl.len() as u64, false) {
let _ = write_spare(stage, max_add, |w: &mut SpareWriter| fast_class_ascii_replace_spare(data, at, table, lo_v, hi_v, repl, w));
return false;
}
}
if let Some(max_add) = fast_class_spare_max(n, repl.len() as u64, false) {
let _ = write_spare(stage, max_add, |w: &mut SpareWriter| fast_class_scalar_replace_into(data, table, repl, w));
return false;
}
fast_class_scalar_replace_into(data, table, repl, stage);
false
}

/// Safe upper bound on output bytes for direct (case-modifier-free) pivot-pair replacement, or `.None`.
pub(crate) fn fast_pivot_spare_max(sub: &SubstCmd, data_len: u64, left_group: u8, right_group: u8) -> Option<u64> {
let mut whole_cnt: u64 = 0;
let mut left_cnt: u64 = 0;
let mut right_cnt: u64 = 0;
let mut lit_bytes: u64 = 0;
let mut p: u64 = 0;
let total: u64 = sub.repl.len() as u64;
while p < total {
match &sub.repl[p as usize] {
ReplPart::Case(..) => return None,
ReplPart::Literal(bytes) => {
let blen: u64 = bytes.len() as u64;
if blen > heme_regex::FAST_SPARE_LIMIT - lit_bytes {
return None;
}
lit_bytes += blen;
},
ReplPart::WholeMatch => {
whole_cnt += 1;
},
ReplPart::Group(idx) => {
if *idx == 0 {
whole_cnt += 1;
} else if left_group > 0 && *idx == left_group {
left_cnt += 1;
} else if right_group > 0 && *idx == right_group {
right_cnt += 1;
}
},
}
p += 1;
}
if whole_cnt == 0 && left_cnt <= 1 && right_cnt <= 1 && lit_bytes <= 1 {
return if data_len <= heme_regex::FAST_SPARE_LIMIT {
Some(data_len)
} else {
None
};
}
let cap_lim: u64 = heme_regex::fast_lit_spare_cap_lim(data_len);
if data_len == 0 {
return Some(0);
}
let side_max: u64 = if left_cnt > right_cnt {
left_cnt
} else {
right_cnt
};
let mult: u64 = whole_cnt + side_max;
let eff_mult: u64 = if mult > 1 {
mult
} else {
1
};
if eff_mult > cap_lim / data_len {
return None;
}
let base: u64 = eff_mult * data_len;
let max_matches: u64 = data_len / 3;
if max_matches == 0 || lit_bytes == 0 {
return if base <= cap_lim {
Some(base)
} else {
None
};
}
if base > cap_lim || lit_bytes > (cap_lim - base) / max_matches {
None
} else {
Some(base + max_matches * lit_bytes)
}
}

#[inline(always)]
pub(crate) fn fast_pivot_emit_slice(sub: &SubstCmd, data: &[u8], lo: u64, p: u64, hi: u64, left_group: u8, right_group: u8, swap_mode: u8, sep_b: u8, dst: &mut [u8], op_in: u64) -> u64 {
let mut op: u64 = op_in;
if swap_mode == 1 {
op = fast_copy_wild(dst, op, data, p.wrapping_add(1), hi.wrapping_sub(p).wrapping_sub(1));
dst[op as usize] = sep_b;
return fast_copy_wild(dst, op.wrapping_add(1), data, lo, p.wrapping_sub(lo));
}
if swap_mode == 2 {
op = fast_copy_wild(dst, op, data, lo, p.wrapping_sub(lo));
dst[op as usize] = sep_b;
return fast_copy_wild(dst, op.wrapping_add(1), data, p.wrapping_add(1), hi.wrapping_sub(p).wrapping_sub(1));
}
let mut idx: u64 = 0;
let total: u64 = sub.repl.len() as u64;
while idx < total {
match &sub.repl[idx as usize] {
ReplPart::Literal(bytes) => {
let bv = bytes;
op = fast_copy_wild(dst, op, bv, 0, bv.len() as u64);
},
ReplPart::WholeMatch => {
op = fast_copy_wild(dst, op, data, lo, hi.wrapping_sub(lo));
},
ReplPart::Group(g) => {
if *g == 0 {
op = fast_copy_wild(dst, op, data, lo, hi.wrapping_sub(lo));
} else if left_group > 0 && *g == left_group {
op = fast_copy_wild(dst, op, data, lo, p.wrapping_sub(lo));
} else if right_group > 0 && *g == right_group {
op = fast_copy_wild(dst, op, data, p.wrapping_add(1), hi.wrapping_sub(p).wrapping_sub(1));
}
},
ReplPart::Case(..) => {},
}
idx = idx.wrapping_add(1);
}
op
}

/// Detects `\2<byte>\1` (1) or `\1<byte>\2` (2) so the pivot hot loop skips the `ReplPart` switch.
pub(crate) fn fast_pivot_swap_mode(sub: &SubstCmd, left_group: u8, right_group: u8) -> (u8, u8) {
if sub.repl.len() != 3 || left_group == 0 || right_group == 0 {
return (0, 0);
}
let sep_b: u8 = match &sub.repl[1] {
ReplPart::Literal(bytes) => if bytes.len() == 1 {
bytes[0]
} else {
return (0, 0);
},
_ => return (0, 0),
};
let g0: u8 = match &sub.repl[0] {
ReplPart::Group(idx) => *idx,
_ => return (0, 0),
};
let g2: u8 = match &sub.repl[2] {
ReplPart::Group(idx) => *idx,
_ => return (0, 0),
};
if g0 == right_group && g2 == left_group {
(1, sep_b)
} else if g0 == left_group && g2 == right_group {
(2, sep_b)
} else {
(0, 0)
}
}

/// Expands pivot pairs into `dst`: uses branchless `u8x32` range scans when both classes are contiguous.
pub(crate) fn fast_pivot_pair_replace_slice(sub: &SubstCmd, data: &[u8], first_p: u64, pivot: u8, left_table: [u8; 256], right_table: [u8; 256], left_group: u8, right_group: u8, dst: &mut [u8]) -> u64 {
let n: u64 = data.len() as u64;
let (swap_mode, sep_b) = fast_pivot_swap_mode(sub, left_group, right_group);
let (l_is_r, l_lo, l_hi) = detect_contiguous_range(left_table);
let (r_is_r, r_lo, r_hi) = detect_contiguous_range(right_table);
let l_span: u8 = l_hi.wrapping_sub(l_lo);
let r_span: u8 = r_hi.wrapping_sub(r_lo);
let l_lo_v: U8x32 = U8x32::splat(l_lo);
let r_lo_v: U8x32 = U8x32::splat(r_lo);
let mut emit_pos: u64 = 0;
let mut floor: u64 = 0;
let mut op: u64 = 0;
let mut at: u64 = first_p;
let both_range: bool = l_is_r && r_is_r;
if both_range && n >= 64 {
let lim64: u64 = n.wrapping_sub(64);
while at <= lim64 {
let mut mask: u64 = rt::bytes::mask64(data, at, pivot);
while mask != 0 {
let p: u64 = at.wrapping_add(mask.trailing_zeros() as u64);
mask = rt::u64_::clear_lowest(mask);
if p <= floor || p.wrapping_add(1) >= n {
continue;
}
if data[p.wrapping_sub(1) as usize].wrapping_sub(l_lo) > l_span || data[p.wrapping_add(1) as usize].wrapping_sub(r_lo) > r_span {
continue;
}
let lo: u64 = if p >= 32 {
let lm: u32 = (U8x32::load(data, p.wrapping_sub(32) as usize) - l_lo_v).le(U8x32::splat(l_span)).bitmask();
let nlm: u32 = !lm;
if nlm != 0 {
let c: u64 = p.wrapping_sub(nlm.leading_zeros() as u32 as u64);
if c < floor {
floor
} else {
c
}
} else {
let mut c: u64 = if p.wrapping_sub(32) < floor {
floor
} else {
p.wrapping_sub(32)
};
while c > floor && data[c.wrapping_sub(1) as usize].wrapping_sub(l_lo) <= l_span {
c = c.wrapping_sub(1);
}
c
}
} else {
let mut c: u64 = p.wrapping_sub(1);
while c > floor && data[c.wrapping_sub(1) as usize].wrapping_sub(l_lo) <= l_span {
c = c.wrapping_sub(1);
}
c
};
let hi: u64 = if n.wrapping_sub(p) >= 33 {
let rm: u32 = (U8x32::load(data, p.wrapping_add(1) as usize) - r_lo_v).le(U8x32::splat(r_span)).bitmask();
let nrm: u32 = !rm;
if nrm != 0 {
p.wrapping_add(1).wrapping_add(nrm.trailing_zeros() as u32 as u64)
} else {
let mut c: u64 = p.wrapping_add(33);
while c < n && data[c as usize].wrapping_sub(r_lo) <= r_span {
c = c.wrapping_add(1);
}
c
}
} else {
let mut c: u64 = p.wrapping_add(2);
while c < n && data[c as usize].wrapping_sub(r_lo) <= r_span {
c = c.wrapping_add(1);
}
c
};
op = fast_copy_wild(dst, op, data, emit_pos, lo.wrapping_sub(emit_pos));
op = fast_pivot_emit_slice(sub, data, lo, p, hi, left_group, right_group, swap_mode, sep_b, dst, op);
emit_pos = hi;
floor = hi;
}
at = at.wrapping_add(64);
}
} else if n >= 64 {
let lim64: u64 = n.wrapping_sub(64);
while at <= lim64 {
let mut mask: u64 = rt::bytes::mask64(data, at, pivot);
while mask != 0 {
let p: u64 = at.wrapping_add(mask.trailing_zeros() as u64);
mask = rt::u64_::clear_lowest(mask);
if p <= floor || p.wrapping_add(1) >= n {
continue;
}
if left_table[data[p.wrapping_sub(1) as usize] as u64 as usize] == 0 || right_table[data[p.wrapping_add(1) as usize] as u64 as usize] == 0 {
continue;
}
let mut lo: u64 = p.wrapping_sub(1);
while lo > floor && left_table[data[lo.wrapping_sub(1) as usize] as u64 as usize] != 0 {
lo = lo.wrapping_sub(1);
}
let mut hi: u64 = p.wrapping_add(2);
while hi < n && right_table[data[hi as usize] as u64 as usize] != 0 {
hi = hi.wrapping_add(1);
}
op = fast_copy_wild(dst, op, data, emit_pos, lo.wrapping_sub(emit_pos));
op = fast_pivot_emit_slice(sub, data, lo, p, hi, left_group, right_group, swap_mode, sep_b, dst, op);
emit_pos = hi;
floor = hi;
}
at = at.wrapping_add(64);
}
}
while at < n {
if data[at as usize] == pivot && at > floor && at.wrapping_add(1) < n && left_table[data[at.wrapping_sub(1) as usize] as u64 as usize] != 0 && right_table[data[at.wrapping_add(1) as usize] as u64 as usize] != 0 {
let p: u64 = at;
let mut lo: u64 = p.wrapping_sub(1);
while lo > floor && left_table[data[lo.wrapping_sub(1) as usize] as u64 as usize] != 0 {
lo = lo.wrapping_sub(1);
}
let mut hi: u64 = p.wrapping_add(2);
while hi < n && right_table[data[hi as usize] as u64 as usize] != 0 {
hi = hi.wrapping_add(1);
}
op = fast_copy_wild(dst, op, data, emit_pos, lo.wrapping_sub(emit_pos));
op = fast_pivot_emit_slice(sub, data, lo, p, hi, left_group, right_group, swap_mode, sep_b, dst, op);
emit_pos = hi;
floor = hi;
at = hi;
} else {
at = at.wrapping_add(1);
}
}
fast_copy_wild(dst, op, data, emit_pos, n.wrapping_sub(emit_pos))
}

/// `s/(left)=+(right)/repl/` over the whole chunk: writes into `slab` when bounded and `stage` is empty.
pub(crate) fn fast_pivot_pair_replace(prog: &Program, sid: u64, data: &[u8], pivot: u8, left_table: [u8; 256], right_table: [u8; 256], left_group: u8, right_group: u8, stage: &mut Bytes, slab: &mut Bytes) -> FastChunkOut {
let n: u64 = data.len() as u64;
let first_p: u64 = rt::bytes::find_byte(data, 0, n, pivot);
if first_p >= n {
return fast_emit_unchanged(stage, data);
}
if stage.is_empty() {
if let Some(max_add) = fast_pivot_spare_max(&prog.substs[sid as usize], n, left_group, right_group) {
let slen: u64 = fast_slab_ensure(slab, max_add + FAST_SLAB_PAD);
let dst = &mut slab[..slen as usize];
return FastChunkOut::Slab(fast_pivot_pair_replace_slice(&prog.substs[sid as usize], data, first_p, pivot, left_table, right_table, left_group, right_group, dst));
}
}
let mut caps: MatchCaps = MatchCaps { matched: false, starts: [0u64; 10], ends: [0u64; 10], present: [false; 10] };
caps.matched = true;
caps.present[0] = true;
if left_group > 0 {
caps.present[left_group as u64 as usize] = true;
}
if right_group > 0 {
caps.present[right_group as u64 as usize] = true;
}
let mut scan: u64 = first_p;
let mut emit_pos: u64 = 0;
let mut floor: u64 = 0;
while scan < n {
let p: u64 = if scan == first_p {
first_p
} else {
rt::bytes::find_byte(data, scan, n, pivot)
};
if p >= n {
break;
}
if p <= floor || left_table[data[(p - 1) as usize] as u64 as usize] == 0 || p + 1 >= n || right_table[data[(p + 1) as usize] as u64 as usize] == 0 {
scan = p + 1;
continue;
}
let mut lo: u64 = p - 1;
while lo > floor && left_table[data[(lo - 1) as usize] as u64 as usize] != 0 {
lo -= 1;
}
let mut hi: u64 = p + 1;
while hi < n && right_table[data[hi as usize] as u64 as usize] != 0 {
hi += 1;
}
rt::push_bytes(stage, &data[emit_pos as usize..lo as usize]);
caps.starts[0] = lo;
caps.ends[0] = hi;
if left_group > 0 {
caps.starts[left_group as u64 as usize] = lo;
caps.ends[left_group as u64 as usize] = p;
}
if right_group > 0 {
caps.starts[right_group as u64 as usize] = p + 1;
caps.ends[right_group as u64 as usize] = hi;
}
expand_replacement(&prog.substs[sid as usize], data, caps, stage);
emit_pos = hi;
floor = hi;
scan = hi;
}
rt::push_bytes(stage, &data[emit_pos as usize..n as usize]);
FastChunkOut::Stage
}

/// Whole-chunk `-n s/lit/repl/[g][I]p` for a non-empty, separator-free literal and plain
/// replacement (`nth <= 1`). Jumps straight between hits and sets `st.pend` from whether the
/// last emitted input line ended with `st.sep` (not the replacement bytes), matching `vm_emit_ps`.
pub(crate) fn fast_quiet_lit_chunk(data: &[u8], needle: &[u8], repl: &[u8], icase: bool, global: bool, st: &mut FastRun, stage: &mut Bytes) {
let sep: u8 = st.sep;
let n: u64 = data.len() as u64;
let m: u64 = needle.len() as u64;
let lp = if icase {
heme_regex::FastLitPair { k1: 0, k2: 0, q0: 0, q1: 0, m: 0, k3: 0, tail: 0, c1: 0, c2: 0, c3: 0 }
} else {
heme_regex::fast_lit_pair_new(needle)
};
let ip = if icase {
heme_regex::fast_icase_pair_new(needle)
} else {
heme_regex::FastIcasePair { k1: 0, k2: 0, q0: 0, q1: 0, fm0: 0, fm1: 0, m: 0, k3: 0, tail: 0, c1: 0, m1: 0, c2: 0, m2: 0, c3: 0, m3: 0 }
};
let mut pos: u64 = 0;
let mut hit: u64 = fast_find_lit_or_icase(data, 0, needle, icase, lp, ip);
while hit < n {
let ls: u64 = fast_rfind_sep_after(data, pos, hit, sep);
let nl: u64 = rt::bytes::find_byte(data, hit + m, n, sep);
if st.pend {
rt::push_byte(stage, sep);
st.pend = false;
}
rt::push_bytes(stage, &data[ls as usize..hit as usize]);
rt::push_bytes(stage, repl);
let mut emit: u64 = hit + m;
let mut next_hit: u64 = n;
if global {
// `needle` holds no `sep` (and `sep` is never an ASCII letter), so no hit straddles
// or starts at `nl`; the first hit `>= nl` is already the next matching line's hit.
next_hit = fast_find_lit_or_icase(data, emit, needle, icase, lp, ip);
while next_hit < nl {
rt::push_bytes(stage, &data[emit as usize..next_hit as usize]);
rt::push_bytes(stage, repl);
emit = next_hit + m;
next_hit = fast_find_lit_or_icase(data, emit, needle, icase, lp, ip);
}
}
if nl >= n {
rt::push_bytes(stage, &data[emit as usize..n as usize]);
st.pend = true;
break;
}
rt::push_bytes(stage, &data[emit as usize..(nl + 1) as usize]);
pos = nl + 1;
if global {
hit = next_hit;
} else if n - pos < m {
break;
} else {
hit = fast_find_lit_or_icase(data, pos, needle, icase, lp, ip);
}
}
}

/// DFA/Pike substitution: hoisted scratch and line buffer, jumping between candidate lines when
/// the regex has a required literal. When `subst.print` is set (quiet `-n s///p`), emits only
/// lines where the substitution matched and never returns passthrough.
pub(crate) fn fast_single_subst_general(prog: &Program, sid: u64, rid: u64, data: &[u8], st: &mut FastRun, stage: &mut Bytes, line_out: &mut Bytes, scratch: &mut RegexScratch) -> Result<bool, SedError> {
let print_only: bool = prog.substs[sid as usize].print;
if rid >= prog.regexes.len() as u64 {
return Ok(!print_only && matches!(fast_emit_unchanged(stage, data), FastChunkOut::Passthrough));
}
let sep: u8 = st.sep;
let n: u64 = data.len() as u64;
let jump: bool = fast_prefilter_usable(prog, rid, sep);
let jump_lp = if jump {
heme_regex::fast_lit_pair_new(&prog.regexes[rid as usize].prefilter_lit)
} else {
heme_regex::FastLitPair { k1: 0, k2: 0, q0: 0, q1: 0, m: 0, k3: 0, tail: 0, c1: 0, c2: 0, c3: 0 }
};
let mut first_hit: u64 = 0;
if jump {
first_hit = fast_lit_find_from(data, 0, &prog.regexes[rid as usize].prefilter_lit, jump_lp);
if first_hit >= n {
return Ok(!print_only && matches!(fast_emit_unchanged(stage, data), FastChunkOut::Passthrough));
}
}
fast_ensure_scratch(prog, st, scratch);
let mut emit: u64 = 0;
let mut pos: u64 = 0;
while pos < n {
let mut ls: u64 = pos;
let mut scan_from: u64 = pos;
if jump {
let hit: u64 = if pos == 0 {
first_hit
} else {
fast_lit_find_from(data, pos, &prog.regexes[rid as usize].prefilter_lit, jump_lp)
};
if hit >= n {
break;
}
ls = fast_rfind_sep_after(data, pos, hit, sep);
scan_from = hit;
}
let nl: u64 = rt::bytes::find_byte(data, scan_from, n, sep);
let chomped: bool = nl < n;
let le: u64 = if chomped {
nl + 1
} else {
n
};
line_out.clear();
let changed: bool = fast_subst_line(&prog.substs[sid as usize], &prog.regexes[rid as usize], rid, scratch, &data[ls as usize..nl as usize], line_out)?;
if changed {
if print_only {
fast_emit_pattern(stage, st, line_out, chomped);
} else {
if ls > emit {
rt::push_bytes(stage, &data[emit as usize..ls as usize]);
}
rt::push_bytes(stage, line_out);
emit = nl;
}
}
pos = le;
}
if print_only {
return Ok(false);
}
if emit == 0 && stage.is_empty() {
return Ok(true);
}
if emit < n {
rt::push_bytes(stage, &data[emit as usize..n as usize]);
}
Ok(false)
}

#[inline]
pub(crate) fn fast_exact_lit_pair(prog: &Program, rid: u64) -> Option<heme_regex::FastLitPair> {
let RegexEngine::Literal { needle, icase } = &prog.regexes[rid as usize].engine else {
return None;
};
if *icase || needle.is_empty() {
return None;
}
Some(heme_regex::fast_lit_pair_new(needle))
}

/// Path E3: one regex-addressed substitution (`/re/s/.../` or `/re/!s/.../`).
/// Jumps between candidate lines using the longer usable required literal (address or subst when
/// positive; subst only when negated) and copies unmodified runs straight from `data`.
pub(crate) fn fast_chunk_addressed_subst(prog: &Program, subst_id: SubstId, addr_re: RegexId, negated: bool, data: &[u8], st: &mut FastRun, stage: &mut Bytes, line_out: &mut Bytes, scratch: &mut RegexScratch) -> Result<bool, SedError> {
let arid = addr_re.raw as u64;
if arid >= prog.regexes.len() as u64 {
return Ok(false);
}
let Some((sid, srid)) = fast_subst_ids(prog, subst_id) else {
return Ok(false);
};
fast_begin_all(stage, st, data);
let sep: u8 = st.sep;
let n: u64 = data.len() as u64;
let addr_ok: bool = !negated && fast_prefilter_usable(prog, arid, sep);
let sub_ok: bool = !matches!(prog.regexes[arid as usize].engine, RegexEngine::Pcre { .. }) && fast_prefilter_usable(prog, srid, sep);
let mut jump_rid: u64 = prog.regexes.len() as u64;
let mut addr_exact_jump: bool = false;
if addr_ok && (!sub_ok || prog.regexes[arid as usize].prefilter_lit.len() >= prog.regexes[srid as usize].prefilter_lit.len()) {
jump_rid = arid;
addr_exact_jump = matches!(prog.regexes[arid as usize].engine, RegexEngine::Literal { .. });
} else if sub_ok {
jump_rid = srid;
}
let use_jump: bool = jump_rid < prog.regexes.len() as u64;
let jump_lp = if use_jump {
heme_regex::fast_lit_pair_new(&prog.regexes[jump_rid as usize].prefilter_lit)
} else {
heme_regex::FastLitPair { k1: 0, k2: 0, q0: 0, q1: 0, m: 0, k3: 0, tail: 0, c1: 0, c2: 0, c3: 0 }
};
let mut first_hit: u64 = 0;
if use_jump {
first_hit = fast_lit_find_from(data, 0, &prog.regexes[jump_rid as usize].prefilter_lit, jump_lp);
if first_hit >= n {
fast_end_all(st, data);
return Ok(matches!(fast_emit_unchanged(stage, data), FastChunkOut::Passthrough));
}
}
let sub_lp_opt: Option<heme_regex::FastLitPair> = if prog.substs[sid as usize].is_plain_literal && prog.substs[sid as usize].global && prog.substs[sid as usize].nth <= 1 {
fast_exact_lit_pair(prog, srid)
} else {
None
};
let addr_lp_opt: Option<heme_regex::FastLitPair> = if addr_exact_jump {
None
} else {
fast_exact_lit_pair(prog, arid)
};
if (!addr_exact_jump && matches!(addr_lp_opt, None)) || matches!(sub_lp_opt, None) {
fast_ensure_scratch(prog, st, scratch);
}
let mut emit: u64 = 0;
let mut pos: u64 = 0;
while pos < n {
let mut ls: u64 = pos;
let mut scan_from: u64 = pos;
if use_jump {
let hit: u64 = if pos == 0 {
first_hit
} else {
fast_lit_find_from(data, pos, &prog.regexes[jump_rid as usize].prefilter_lit, jump_lp)
};
if hit >= n {
break;
}
ls = fast_line_begin_simd(data, hit, sep);
scan_from = hit;
}
let nl: u64 = rt::bytes::find_byte(data, scan_from, n, sep);
let addr_hit: bool = if addr_exact_jump {
true
} else if let Some(addr_lp) = addr_lp_opt {
match &prog.regexes[arid as usize].engine {
RegexEngine::Literal { needle, .. } => fast_lit_find_from(&data[ls as usize..nl as usize], 0, needle, addr_lp) < nl - ls,
_ => false,
}
} else {
fast_line_match(prog, arid, &data[ls as usize..nl as usize], scratch)?
};
if addr_hit != negated {
line_out.clear();
let changed: bool = if let Some(sub_lp) = sub_lp_opt {
match &prog.regexes[srid as usize].engine {
RegexEngine::Literal { needle, .. } => fast_literal_into_if_match_pre(&data[ls as usize..nl as usize], needle, &prog.substs[sid as usize].plain_repl, sub_lp, line_out),
_ => false,
}
} else {
fast_subst_line(&prog.substs[sid as usize], &prog.regexes[srid as usize], srid, scratch, &data[ls as usize..nl as usize], line_out)?
};
if changed {
if ls > emit {
rt::push_bytes(stage, &data[emit as usize..ls as usize]);
}
rt::push_bytes(stage, line_out);
emit = nl;
}
}
if nl >= n {
break;
}
pos = nl + 1;
}
fast_end_all(st, data);
if emit == 0 && stage.is_empty() {
return Ok(true);
}
if emit < n {
rt::push_bytes(stage, &data[emit as usize..n as usize]);
}
Ok(false)
}
