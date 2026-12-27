//! `apps/bsed/fast/pipeline.blood`.
use crate::*;

// ---------------------------------------------------------------------------
// Path E2: linear single-line pipeline
// ---------------------------------------------------------------------------
#[inline(always)]
pub(crate) fn pipe_read<'a>(raw: &'a [u8], buf_a: &'a Bytes, buf_b: &'a Bytes, slot: u8) -> &'a [u8] {
if slot == 0 {
raw
} else if slot == 1 {
buf_a
} else {
buf_b
}
}

pub(crate) fn pipe_step(raw: &[u8], buf_a: &mut Bytes, buf_b: &mut Bytes, slot: &mut u8, mut f: impl FnMut(&[u8], &mut Bytes) -> bool) {
if *slot == 1 {
if f(buf_a, buf_b) {
*slot = 2;
}
} else {
let src = if *slot == 0 {
raw
} else {
&buf_b[..]
};
if f(src, buf_a) {
*slot = 1;
}
}
}

/// `head` then `src` into a fresh stage (an intermediate `s/^/head/`).
#[inline(always)]
pub(crate) fn fast_prepend_into(head: &[u8], src: &[u8], dst: &mut Bytes) {
dst.clear();
rt::push_bytes(dst, head);
rt::push_bytes(dst, src);
}

/// `src` then `tail` into a fresh stage (an intermediate `s/$/tail/`).
#[inline(always)]
pub(crate) fn fast_append_into(src: &[u8], tail: &[u8], dst: &mut Bytes) {
dst.clear();
rt::push_bytes(dst, src);
rt::push_bytes(dst, tail);
}

/// Whole-chunk shortcut for 2-stage sep-free global `s/lit/repl/g` followed by `/re/d`.
pub(crate) fn fast_chunk_pipeline_lit_del(prog: &Program, data: &[u8], sep: u8, st: &mut FastRun, stage: &mut Bytes, buf_a: &mut Bytes, slab: &mut Bytes, scratch: &mut RegexScratch) -> Result<Option<FastChunkOut>, SedError> {
if st.pend || !stage.is_empty() || prog.instrs.len() != 2 || !prog.instrs[0].addr.is_unaddressed() || !matches!(prog.instrs[1].op, Op::Delete) {
return Ok(None);
}
let AddrSpec::One(AddrKind::Regex(Some(del_re))) = prog.instrs[1].addr.spec else {
return Ok(None);
};
let Op::Subst(subst_id) = prog.instrs[0].op else {
return Ok(None);
};
let sid: u64 = subst_id.raw as u64;
if sid >= prog.substs.len() as u64 || !prog.substs[sid as usize].global || prog.substs[sid as usize].nth > 1 || !prog.substs[sid as usize].is_plain_literal {
return Ok(None);
}
let Some(re) = prog.substs[sid as usize].re else {
return Ok(None);
};
if re.raw as u64 >= prog.regexes.len() as u64 {
return Ok(None);
}
let RegexEngine::Literal { needle, icase } = &prog.regexes[re.raw as u64 as usize].engine else {
return Ok(None);
};
let nv = needle;
let rv = &prog.substs[sid as usize].plain_repl;
let dlen: u64 = data.len() as u64;
if *icase || nv.is_empty() || rt::bytes::find_byte(nv, 0, nv.len() as u64, sep) < nv.len() as u64 || rt::bytes::find_byte(rv, 0, rv.len() as u64, sep) < rv.len() as u64 {
return Ok(None);
}
let hit: u64 = if rt::bytes::eq(nv, rv) {
dlen
} else if nv.len() == 1 {
rt::bytes::find_byte(data, 0, dlen, nv[0])
} else {
rt::bytes::find(data, 0, dlen, nv)
};
if hit >= dlen {
return Ok(Some(if fast_chunk_line_filter(prog, del_re, FilterAction::DeleteMatch, data, st, stage, scratch)? {
FastChunkOut::Passthrough
} else {
FastChunkOut::Stage
}));
}
if nv.len() == 1 && rv.len() == 1 {
buf_a.clear();
fast_replace_byte(data, nv[0], rv[0], buf_a);
if fast_chunk_line_filter(prog, del_re, FilterAction::DeleteMatch, buf_a, st, stage, scratch)? {
std::mem::swap(stage, buf_a);
}
return Ok(Some(FastChunkOut::Stage));
}
let lp = heme_regex::fast_lit_pair_new(nv);
let Some(max_add) = fast_lit_spare_max(dlen, hit, lp.m, rv.len() as u64) else {
return Ok(None);
};
let sl: u64 = fast_lit_replace_slab(data, hit, nv, rv, lp, slab, max_add);
if sl == 0 {
return Ok(None);
}
Ok(Some(if fast_chunk_line_filter(prog, del_re, FilterAction::DeleteMatch, &slab[..sl as usize], st, stage, scratch)? {
FastChunkOut::Slab(sl)
} else {
FastChunkOut::Stage
}))
}

/// Runs the instruction list over one line (`data`, `buf_a`, or `buf_b` ping-pong).
pub(crate) fn fast_chunk_pipeline(prog: &Program, data: &[u8], st: &mut FastRun, stage: &mut Bytes, buf_a: &mut Bytes, buf_b: &mut Bytes, slab: &mut Bytes, scratch: &mut RegexScratch) -> Result<FastChunkOut, SedError> {
let sep: u8 = st.sep;
let n: u64 = prog.instrs.len() as u64;
let dlen: u64 = data.len() as u64;
if let Some(out) = fast_chunk_pipeline_lit_del(prog, data, sep, st, stage, buf_a, slab, scratch)? {
return Ok(out);
}
let mut lps = [heme_regex::FastLitPair { k1: 0, k2: 0, q0: 0, q1: 0, m: 0, k3: 0, tail: 0, c1: 0, c2: 0, c3: 0 }; 16];
let mut has_lp = [false; 16];
let mut skip: [bool; 16] = [false; 16];
let mut next_hit: [u64; 16] = [0u64; 16];
let mut pf_rids: [u64; 16] = [0u64; 16];
let mut lo_l: [u64; 16] = [0u64; 16];
let mut hi_l: [u64; 16] = [0u64; 16];
let mut has_line_addr: bool = false;
let mut can_jump: bool = true;
let mut unchanged_so_far: bool = true;
let mut any_active: bool = false;
let mut needs_scratch: bool = false;
let mut pk: u64 = 0;
while pk < n {
let ins: Instr = prog.instrs[pk as usize];
let mut is_line_spec: bool = false;
match ins.addr.spec {
AddrSpec::One(AddrKind::Line(ln)) => {
lo_l[pk as usize] = ln;
hi_l[pk as usize] = ln;
is_line_spec = true;
},
AddrSpec::Range { a1: AddrKind::Line(n1), a2: AddrKind::Line(n2), .. } => {
lo_l[pk as usize] = n1;
hi_l[pk as usize] = if n2 < n1 {
n1
} else {
n2
};
is_line_spec = true;
},
_ => {},
}
if is_line_spec {
has_line_addr = true;
can_jump = false;
if st.line_no >= hi_l[pk as usize] {
skip[pk as usize] = true;
pk += 1;
continue;
}
}
let spec_eff: AddrSpec = if is_line_spec {
AddrSpec::Any
} else {
ins.addr.spec
};
match spec_eff {
AddrSpec::One(AddrKind::Regex(Some(re))) => {
let rid: u64 = re.raw as u64;
if rid < prog.regexes.len() as u64 {
let is_lit: bool = match &prog.regexes[rid as usize].engine {
RegexEngine::Literal { needle, icase } => !*icase && !needle.is_empty(),
_ => false,
};
if is_lit {
let nv = &prog.regexes[rid as usize].prefilter_lit;
let lp = heme_regex::fast_lit_pair_new(nv);
lps[pk as usize] = lp;
has_lp[pk as usize] = true;
if !nv.is_empty() && rt::bytes::find_byte(nv, 0, nv.len() as u64, sep) == nv.len() as u64 {
let h: u64 = fast_lit_find_from(data, 0, nv, lp);
next_hit[pk as usize] = h;
pf_rids[pk as usize] = rid;
if unchanged_so_far && h >= dlen {
skip[pk as usize] = true;
}
} else {
can_jump = false;
}
} else if fast_prefilter_usable(prog, rid, sep) {
let pv = &prog.regexes[rid as usize].prefilter_lit;
let lp = heme_regex::fast_lit_pair_new(pv);
lps[pk as usize] = lp;
let h: u64 = fast_lit_find_from(data, 0, pv, lp);
next_hit[pk as usize] = h;
pf_rids[pk as usize] = rid;
if unchanged_so_far && h >= dlen {
skip[pk as usize] = true;
}
if !skip[pk as usize] {
needs_scratch = true;
}
} else {
can_jump = false;
needs_scratch = true;
}
} else {
can_jump = false;
}
},
AddrSpec::One(..) | AddrSpec::Range { .. } => {
can_jump = false;
},
AddrSpec::Any => match ins.op {
Op::Subst(subst_id) => {
let sid: u64 = subst_id.raw as u64;
let mut stage_skipped: bool = false;
if sid < prog.substs.len() as u64 {
if let Some(re) = prog.substs[sid as usize].re {
let rid: u64 = re.raw as u64;
if rid < prog.regexes.len() as u64 {
let plain: bool = prog.substs[sid as usize].is_plain_literal && prog.substs[sid as usize].nth <= 1;
match &prog.regexes[rid as usize].engine {
RegexEngine::Literal { needle, icase } => {
let nv = needle;
if !*icase && !nv.is_empty() {
let lp = heme_regex::fast_lit_pair_new(nv);
lps[pk as usize] = lp;
has_lp[pk as usize] = true;
if rt::bytes::find_byte(nv, 0, nv.len() as u64, sep) == nv.len() as u64 {
let h: u64 = fast_lit_find_from(data, 0, nv, lp);
next_hit[pk as usize] = h;
pf_rids[pk as usize] = rid;
if unchanged_so_far && h >= dlen {
skip[pk as usize] = true;
stage_skipped = true;
}
} else {
can_jump = false;
}
if !stage_skipped && !plain {
needs_scratch = true;
}
} else {
can_jump = false;
needs_scratch = true;
}
},
RegexEngine::AnchorStart | RegexEngine::AnchorEnd => {
can_jump = false;
if !(plain && !prog.regexes[rid as usize].multiline) {
needs_scratch = true;
}
},
_ => {
if fast_prefilter_usable(prog, rid, sep) {
let pv = &prog.regexes[rid as usize].prefilter_lit;
let lp = heme_regex::fast_lit_pair_new(pv);
lps[pk as usize] = lp;
let h: u64 = fast_lit_find_from(data, 0, pv, lp);
next_hit[pk as usize] = h;
pf_rids[pk as usize] = rid;
if unchanged_so_far && h >= dlen {
skip[pk as usize] = true;
stage_skipped = true;
}
} else {
can_jump = false;
}
if !stage_skipped {
needs_scratch = true;
}
},
}
} else {
can_jump = false;
}
} else {
can_jump = false;
}
} else {
can_jump = false;
}
if !stage_skipped {
unchanged_so_far = false;
}
},
Op::Translit(..) => {
can_jump = false;
unchanged_so_far = false;
},
_ => {
can_jump = false;
},
},
}
if !skip[pk as usize] {
any_active = true;
}
pk += 1;
}
if !any_active {
if has_line_addr {
st.line_no += fast_count_lines(data, sep);
}
if !st.pend && stage.is_empty() {
st.pend = data[(dlen - 1) as usize] != sep;
return Ok(FastChunkOut::Passthrough);
}
fast_emit_span(stage, st, data);
return Ok(FastChunkOut::Stage);
}
if needs_scratch {
fast_ensure_scratch(prog, st, scratch);
}
let mut pos: u64 = 0;
let mut emit: u64 = 0;
while pos < dlen {
if has_line_addr {
st.line_no += 1;
}
let nl: u64 = if can_jump {
let mut min_hit: u64 = dlen;
let mut jk: u64 = 0;
while jk < n {
if !skip[jk as usize] {
let mut nh: u64 = next_hit[jk as usize];
if nh < pos {
let pv = &prog.regexes[pf_rids[jk as usize] as usize].prefilter_lit;
nh = fast_lit_find_from(data, pos, pv, lps[jk as usize]);
next_hit[jk as usize] = nh;
}
if nh < min_hit {
min_hit = nh;
}
}
jk += 1;
}
if min_hit >= dlen {
break;
}
pos = fast_line_begin_simd(data, min_hit, sep);
rt::bytes::find_byte(data, min_hit, dlen, sep)
} else {
rt::bytes::find_byte(data, pos, dlen, sep)
};
let chomped: bool = nl < dlen;
let le: u64 = if chomped {
nl + 1
} else {
dlen
};
let raw = &data[pos as usize..nl as usize];
let mut slot: u8 = 0;
let mut deleted: bool = false;
let mut printed: bool = false;
let mut k: u64 = 0;
while k < n {
if skip[k as usize] || (hi_l[k as usize] > 0 && (st.line_no < lo_l[k as usize] || st.line_no > hi_l[k as usize])) || (can_jump && slot == 0 && next_hit[k as usize] >= nl) {
k += 1;
continue;
}
let ins: Instr = prog.instrs[k as usize];
match ins.addr.spec {
AddrSpec::One(AddrKind::Regex(Some(re))) => {
let rid: u64 = re.raw as u64;
let cur = pipe_read(raw, buf_a, buf_b, slot);
let matched: bool = if has_lp[k as usize] {
let lp = lps[k as usize];
match &prog.regexes[rid as usize].engine {
RegexEngine::Literal { needle, .. } => {
(slot == 0 && can_jump) || fast_lit_find_from(cur, 0, needle, lp) < cur.len() as u64
},
_ => false,
}
} else {
fast_line_match(prog, rid, cur, scratch)?
};
if matched {
deleted = true;
break;
}
},
AddrSpec::One(AddrKind::Regex(..) | AddrKind::Last | AddrKind::Step { .. } | AddrKind::RelPlus(..) | AddrKind::RelMult(..)) => {},
AddrSpec::One(AddrKind::Line(..)) | AddrSpec::Range { .. } | AddrSpec::Any => {
match ins.op {
Op::Subst(subst_id) => {
let sid: u64 = subst_id.raw as u64;
if sid < prog.substs.len() as u64 {
let rid: u64 = match prog.substs[sid as usize].re {
Some(re) => re.raw as u64,
None => prog.regexes.len() as u64,
};
if rid < prog.regexes.len() as u64 {
let is_last: bool = k + 1 == n;
let plain: bool = prog.substs[sid as usize].is_plain_literal && prog.substs[sid as usize].nth <= 1;
let mut handled: bool = false;
match &prog.regexes[rid as usize].engine {
RegexEngine::AnchorStart => {
if plain && !prog.regexes[rid as usize].multiline {
handled = true;
let rv = &prog.substs[sid as usize].plain_repl;
if is_last {
fast_emit_head(stage, st, rv, pipe_read(raw, buf_a, buf_b, slot), chomped);
printed = true;
} else {
pipe_step(raw, buf_a, buf_b, &mut slot, |src, dst| {
fast_prepend_into(rv, src, dst);
true
});
}
}
},
RegexEngine::AnchorEnd => {
if plain && !prog.regexes[rid as usize].multiline {
handled = true;
let rv = &prog.substs[sid as usize].plain_repl;
if is_last {
fast_emit_tail(stage, st, pipe_read(raw, buf_a, buf_b, slot), rv, chomped);
printed = true;
} else {
pipe_step(raw, buf_a, buf_b, &mut slot, |src, dst| {
fast_append_into(src, rv, dst);
true
});
}
}
},
RegexEngine::Literal { needle, icase } => {
if !*icase && plain && !needle.is_empty() {
handled = true;
let lp = lps[k as usize];
let is_g: bool = prog.substs[sid as usize].global;
let nv = needle;
let rv = &prog.substs[sid as usize].plain_repl;
let was_raw: bool = slot == 0;
pipe_step(raw, buf_a, buf_b, &mut slot, |src, dst| {
dst.clear();
if was_raw && can_jump && !is_g {
let h: u64 = next_hit[k as usize];
rt::push_bytes(dst, &data[pos as usize..h as usize]);
rt::push_bytes(dst, rv);
rt::push_bytes(dst, &data[(h + lp.m) as usize..nl as usize]);
true
} else if is_g {
fast_literal_into_if_match_pre(src, nv, rv, lp, dst)
} else {
fast_literal_first_into_if_match_pre(src, nv, rv, lp, dst)
}
});
}
},
_ => {},
}
if printed {
break;
}
if !handled {
if slot == 1 {
buf_b.clear();
if fast_subst_line(&prog.substs[sid as usize], &prog.regexes[rid as usize], rid, scratch, buf_a, buf_b)? {
slot = 2;
}
} else {
buf_a.clear();
let src = if slot == 0 {
raw
} else {
&buf_b[..]
};
if fast_subst_line(&prog.substs[sid as usize], &prog.regexes[rid as usize], rid, scratch, src, buf_a)? {
slot = 1;
}
}
}
}
}
},
Op::Translit(lut_id) => {
let lid: u64 = lut_id.raw as u64;
if lid < prog.luts.len() as u64 {
// Pattern space already excludes the terminating sep, so any embedded
// sep (e.g. inserted by an earlier s///) must translate like the VM.
let lut: [u8; 256] = prog.luts[lid as usize];
if slot == 0 {
buf_a.clear();
fast_translit_into(raw, lut, buf_a);
slot = 1;
} else if slot == 1 {
let n_a: u64 = buf_a.len() as u64;
let s = &mut buf_a[..n_a as usize];
fast_translit_lut_inplace(s, lut);
} else {
let n_b: u64 = buf_b.len() as u64;
let s = &mut buf_b[..n_b as usize];
fast_translit_lut_inplace(s, lut);
}
}
},
_ => {},
}
},
}
k += 1;
}
if can_jump {
if deleted || slot != 0 {
if pos > emit {
fast_emit_span(stage, st, &data[emit as usize..pos as usize]);
}
if !deleted {
fast_emit_pattern(stage, st, pipe_read(raw, buf_a, buf_b, slot), chomped);
}
emit = le;
}
} else if !deleted && !printed {
fast_emit_pattern(stage, st, pipe_read(raw, buf_a, buf_b, slot), chomped);
}
pos = le;
}
if can_jump {
if emit == 0 && !st.pend && stage.is_empty() {
st.pend = data[(dlen - 1) as usize] != sep;
return Ok(FastChunkOut::Passthrough);
}
if emit < dlen {
fast_emit_span(stage, st, &data[emit as usize..dlen as usize]);
}
}
Ok(FastChunkOut::Stage)
}

// ---------------------------------------------------------------------------
// Path F: pair joining (`N;s/\n/repl/`)
// ---------------------------------------------------------------------------
pub(crate) fn fast_pair_join_spare(repl: &[u8], data: &[u8], sep: u8, st: &mut FastRun, w: &mut SpareWriter, buf_a: &mut Bytes) {
let n: u64 = data.len() as u64;
let mut pos: u64 = 0;
while pos < n {
let hit: u64 = rt::bytes::find_byte(data, pos, n, sep);
if hit >= n {
break;
}
if st.pair_saved {
w.push_bytes(buf_a);
w.push_bytes(repl);
w.push_bytes(&data[pos as usize..hit.wrapping_add(1) as usize]);
buf_a.clear();
st.pair_saved = false;
} else if st.pair_first {
w.push_bytes(&data[pos as usize..hit.wrapping_add(1) as usize]);
st.pair_first = false;
} else if hit.wrapping_add(1) < n {
w.push_bytes(&data[pos as usize..hit as usize]);
w.push_bytes(repl);
st.pair_first = true;
} else {
buf_a.clear();
rt::push_bytes(buf_a, &data[pos as usize..hit as usize]);
st.pair_saved = true;
}
pos = hit.wrapping_add(1);
}
if pos < n {
if st.pair_saved {
w.push_bytes(buf_a);
w.push_bytes(repl);
w.push_bytes(&data[pos as usize..n as usize]);
buf_a.clear();
st.pair_saved = false;
} else if st.pair_first {
w.push_bytes(&data[pos as usize..n as usize]);
st.pair_first = false;
} else if !st.posix {
w.push_bytes(&data[pos as usize..n as usize]);
}
}
}

/// Joins pairs over a line-aligned chunk. Every complete line is either 1) the second half of a
/// pair saved by the previous chunk, 2) the first half (printed at once when another byte
/// follows in this chunk, else kept in `buf_a` until the next chunk or EOF says more), or 3) the
/// second half, printed whole with its separator. A chomped tail is the last line of the file.
pub(crate) fn fast_chunk_pair_join(prog: &Program, subst_id: SubstId, data: &[u8], st: &mut FastRun, stage: &mut Bytes, buf_a: &mut Bytes) {
let sid: u64 = subst_id.raw as u64;
if sid >= prog.substs.len() as u64 {
return;
}
let sep: u8 = st.sep;
let repl = &prog.substs[sid as usize].plain_repl;
let n: u64 = data.len() as u64;
fast_begin_all(stage, st, data);
let saved_len: u64 = if st.pair_saved {
buf_a.len() as u64
} else {
0
};
let mult: u64 = if repl.len() > 1 {
repl.len() as u64
} else {
1
};
if n <= heme_regex::FAST_SPARE_LIMIT / 8 && repl.len() <= 8 && saved_len <= heme_regex::FAST_SPARE_LIMIT / 2 {
let max_add: u64 = saved_len + repl.len() as u64 + n * mult;
if max_add <= heme_regex::FAST_SPARE_LIMIT {
let _ = write_spare(stage, max_add, |w: &mut SpareWriter| fast_pair_join_spare(repl, data, sep, st, w, buf_a));
fast_end_all(st, data);
return;
}
}
let mut pos: u64 = 0;
while pos < n {
let hit: u64 = rt::bytes::find_byte(data, pos, n, sep);
if hit >= n {
break;
}
if st.pair_saved {
rt::push_bytes(stage, buf_a);
rt::push_bytes(stage, repl);
rt::push_bytes(stage, &data[pos as usize..(hit + 1) as usize]);
buf_a.clear();
st.pair_saved = false;
} else if st.pair_first {
rt::push_bytes(stage, &data[pos as usize..(hit + 1) as usize]);
st.pair_first = false;
} else if hit + 1 < n {
rt::push_bytes(stage, &data[pos as usize..hit as usize]);
rt::push_bytes(stage, repl);
st.pair_first = true;
} else {
buf_a.clear();
rt::push_bytes(buf_a, &data[pos as usize..hit as usize]);
st.pair_saved = true;
}
pos = hit + 1;
}
if pos < n {
if st.pair_saved {
rt::push_bytes(stage, buf_a);
rt::push_bytes(stage, repl);
rt::push_bytes(stage, &data[pos as usize..n as usize]);
buf_a.clear();
st.pair_saved = false;
} else if st.pair_first {
rt::push_bytes(stage, &data[pos as usize..n as usize]);
st.pair_first = false;
} else if !st.posix {
rt::push_bytes(stage, &data[pos as usize..n as usize]);
}
}
fast_end_all(st, data);
}

/// End of a stream for path F: `N` on the last line has no next line, so GNU prints that line
/// followed by its separator while POSIX prints nothing at all.
pub(crate) fn fast_pair_finish(st: &mut FastRun, stage: &mut Bytes, buf_a: &mut Bytes) {
if st.pair_saved {
if !st.posix {
rt::push_bytes(stage, buf_a);
rt::push_byte(stage, st.sep);
st.pend = false;
}
buf_a.clear();
st.pair_saved = false;
}
st.pair_first = false;
}
