//! `apps/bsed/fast.blood`.
use crate::*;

// Whole-buffer fast paths for `bsed`: GNU `sed 4.9` semantics, byte for byte.
//
// Eight plans, each derived by analyze_fast_plan and driven by run_fast_plan:
//   A  GlobalLiteralChain   chained global literal s/pat/repl/g commands (whole-buffer SIMD).
//   B  WholeTranslit        one y/src/dst/ LUT, SIMD when it is a contiguous shift.
//   C  LineFilter           /re/d and -n /re/p over complete lines.
//   D  LineSlice            Np / N,Mp / Nd / N,Md / Nq line-number slices.
//   E1 SingleRegexSubst     one unaddressed s/// (global, plain non-global literal, or quiet
//                           `-n s///p` when `subst.print` is set); whole-chunk where possible.
//   E3 AddressedSingleSubst one regex-addressed substitution (`/re/s/.../` or `/re/!s/.../`),
//                           any `g` or nth flag.
//   E2 LinearPipeline       2..16 unaddressed s/// / y/// plus /re/d in one pass; `s/^/` and
//                           `s/$/` stage zero-copy, a literal stage skips lines without a hit.
//   F  PairJoin             `N;s/\n/repl/` joins pairs without the cycle loop.
pub const FAST_CHUNK: u64 = 262144;

// ---------------------------------------------------------------------------
// Output: one staging buffer, flushed at chunk boundaries
// ---------------------------------------------------------------------------
/// Cross-chunk state for one whole-buffer plan run.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FastRun {
pub(crate) sep: u8,
/// `--posix`: a failed `N` prints nothing instead of the pattern space.
pub(crate) posix: bool,
/// The last printed pattern space had no separator and more output follows.
pub(crate) pend: bool,
/// Set by `q`: the program is over, flush and report this code.
pub(crate) quit: Option<u8>,
/// Set by a finished line range: nothing more is printed from this file.
pub(crate) stop: bool,
/// Lines already consumed on the current stream (reset per file under `-s`).
pub(crate) line_no: u64,
/// Path F: the first line of a pair is already out, the second one is still owed.
pub(crate) pair_first: bool,
/// Path F: the chunk ended on a pair's first line, kept in `buf_a`.
pub(crate) pair_saved: bool,
/// Whether the hoisted `RegexScratch` has been initialized for `prog`.
pub(crate) scratch_init: bool,
/// Path H: whether a literal regex range is currently open across chunks.
pub(crate) range_active: bool,
}

pub(crate) fn fast_run_new(sep: u8, posix: bool) -> FastRun {
FastRun { sep, posix, pend: false, quit: None, stop: false, line_no: 0, pair_first: false, pair_saved: false, scratch_init: false, range_active: false }
}

/// Populates the hoisted regex scratch once per run when a chunk actually invokes an engine.
#[inline]
pub(crate) fn fast_ensure_scratch(prog: &Program, st: &mut FastRun, scratch: &mut RegexScratch) {
if !st.scratch_init {
*scratch = RegexScratch::for_program(prog);
st.scratch_init = true;
}
}

/// Hands the staged bytes to `out`: `false` once stdout's reader has gone (the plan stops
/// quietly), a `SedError` for any failed write — the same contract `run_vm` keeps, so an `-i`
/// edit is aborted on either path.
pub(crate) fn fast_flush_stage(stage: &mut Bytes, out: &mut OutWriter) -> Result<bool, SedError> {
if stage.is_empty() {
return Ok(true);
}
let st: WriteStatus = out.write_bytes(stage)?;
stage.clear();
Ok(matches!(st, WriteStatus::Ok))
}

/// Appends raw bytes of a full-line run; the deferred separator of an unchomped previous line is
/// emitted first, exactly where GNU sed's output buffer would have emitted it.
#[inline(always)]
pub(crate) fn fast_append(stage: &mut Bytes, st: &mut FastRun, xs: &[u8]) {
if xs.is_empty() {
return;
}
if st.pend {
rt::push_byte(stage, st.sep);
st.pend = false;
}
rt::push_bytes(stage, xs);
}

/// Appends a run of complete lines and records the missing separator of its last line.
#[inline(always)]
pub(crate) fn fast_emit_span(stage: &mut Bytes, st: &mut FastRun, xs: &[u8]) {
if xs.is_empty() {
return;
}
fast_append(stage, st, xs);
st.pend = xs[xs.len() - 1] != st.sep;
}

/// Prints one pattern space the way `p`/auto-print does: a separator only when it was chomped.
#[inline(always)]
pub(crate) fn fast_emit_pattern(stage: &mut Bytes, st: &mut FastRun, text: &[u8], chomped: bool) {
if st.pend {
rt::push_byte(stage, st.sep);
st.pend = false;
}
if !text.is_empty() {
rt::push_bytes(stage, text);
}
if chomped {
rt::push_byte(stage, st.sep);
}
st.pend = !chomped;
}

/// Prints `s/^/head/` for one pattern space: the whole stage is `head` then the line.
#[inline(always)]
pub(crate) fn fast_emit_head(stage: &mut Bytes, st: &mut FastRun, head: &[u8], body: &[u8], chomped: bool) {
if st.pend {
rt::push_byte(stage, st.sep);
st.pend = false;
}
rt::push_bytes(stage, head);
rt::push_bytes(stage, body);
if chomped {
rt::push_byte(stage, st.sep);
}
st.pend = !chomped;
}

/// Prints `s/$/tail/` for one pattern space: the whole stage is the line then `tail`.
#[inline(always)]
pub(crate) fn fast_emit_tail(stage: &mut Bytes, st: &mut FastRun, body: &[u8], tail: &[u8], chomped: bool) {
if st.pend {
rt::push_byte(stage, st.sep);
st.pend = false;
}
rt::push_bytes(stage, body);
rt::push_bytes(stage, tail);
if chomped {
rt::push_byte(stage, st.sep);
}
st.pend = !chomped;
}

/// Every line of this chunk is printed (paths A, B, E1): the deferred separator belongs to the
/// previous file, and this file's last input byte decides the next one.
#[inline(always)]
pub(crate) fn fast_begin_all(stage: &mut Bytes, st: &mut FastRun, data: &[u8]) {
if data.is_empty() {
return;
}
if st.pend {
rt::push_byte(stage, st.sep);
st.pend = false;
}
}

#[inline(always)]
pub(crate) fn fast_end_all(st: &mut FastRun, data: &[u8]) {
if !data.is_empty() {
st.pend = data[data.len() - 1] != st.sep;
}
}

// ---------------------------------------------------------------------------
// Lines, separators and pattern-space matching
// ---------------------------------------------------------------------------
pub(crate) fn fast_count_lines(data: &[u8], sep: u8) -> u64 {
if data.is_empty() {
return 0;
}
let c: u64 = rt::bytes::count_byte(data, sep);
if data[data.len() - 1] == sep {
c
} else {
c + 1
}
}

/// End (exclusive) of the chunk starting at `from`: the first separator at or after FAST_CHUNK
/// bytes, so every chunk but the last holds only complete lines.
pub(crate) fn fast_chunk_end(data: &[u8], from: u64, sep: u8) -> u64 {
let limit: u64 = from + FAST_CHUNK;
if limit >= data.len() as u64 {
return data.len() as u64;
}
let hit: u64 = rt::bytes::find_byte(data, limit, data.len() as u64, sep);
if hit < data.len() as u64 {
return hit + 1;
}
data.len() as u64
}

/// Offset just past the last `sep` in `data[lo..hi]`, or `lo` if none exists (32-byte SIMD scan).
#[inline]
pub(crate) fn fast_rfind_sep_after(data: &[u8], lo: u64, hi: u64, sep: u8) -> u64 {
if hi <= lo || hi > data.len() as u64 {
return lo;
}
let mut i: u64 = hi;
while i.wrapping_sub(lo) >= 32 {
let m: u32 = U8x32::load(data, i.wrapping_sub(32) as usize).eq(U8x32::splat(sep)).bitmask();
if m != 0 {
let high: u32 = 31u32.wrapping_sub(m.leading_zeros() as u32);
return i.wrapping_sub(32).wrapping_add(high as u64).wrapping_add(1);
}
i = i.wrapping_sub(32);
}
while i > lo && data[i.wrapping_sub(1) as usize] != sep {
i = i.wrapping_sub(1);
}
i
}

/// Start of the line holding `at`.
#[inline]
pub(crate) fn fast_line_begin_simd(data: &[u8], at: u64, sep: u8) -> u64 {
fast_rfind_sep_after(data, 0, at, sep)
}

/// End (exclusive) of the line holding `at`, including its separator when it has one.
#[inline(always)]
pub(crate) fn fast_line_end(data: &[u8], at: u64, sep: u8) -> u64 {
let nl: u64 = rt::bytes::find_byte(data, at, data.len() as u64, sep);
if nl < data.len() as u64 {
nl + 1
} else {
data.len() as u64
}
}

/// Scans `data` with 2x `u8x32` (`std.bytes.mask64`) + popcount for the `want`-th `sep` (`want >= 1`).
pub(crate) fn fast_find_nth_sep_scan(data: &[u8], want: u64, sep: u8) -> (u64, u64) {
if want == 0 {
return (0, 0);
}
let n: u64 = data.len() as u64;
let mut at: u64 = 0;
let mut found: u64 = 0;
while n.wrapping_sub(at) >= 64 {
let mask: u64 = rt::bytes::mask64(data, at, sep);
if mask == 0 {
at = at.wrapping_add(64);
continue;
}
let c: u64 = mask.count_ones() as u64;
if found.wrapping_add(c) < want {
found = found.wrapping_add(c);
at = at.wrapping_add(64);
continue;
}
let mut m: u64 = mask;
let mut k: u64 = found;
while m != 0 {
let tz: u64 = m.trailing_zeros() as u64;
k = k.wrapping_add(1);
if k == want {
return (at.wrapping_add(tz).wrapping_add(1), k);
}
m = rt::u64_::clear_lowest(m);
}
found = k;
at = at.wrapping_add(64);
}
let mut i: u64 = at;
let mut k2: u64 = found;
while i < n {
if data[i as usize] == sep {
k2 = k2.wrapping_add(1);
if k2 == want {
return (i.wrapping_add(1), k2);
}
}
i = i.wrapping_add(1);
}
(n, k2)
}

/// One `s///` on one pattern space (bre.blood), appending to `out`.
pub(crate) fn fast_subst_line(sub: &SubstCmd, cr: &CompiledRegex, re_idx: u64, scratch: &mut RegexScratch, line: &[u8], out: &mut Bytes) -> Result<bool, SedError> {
apply_subst_on_slice(sub, cr, re_idx, line, scratch, out)
}

/// Does this pattern space match? Delegated to bre.blood, so every engine keeps its own
/// anchors, case flag and line semantics.
pub(crate) fn fast_engine_matches(prog: &Program, rid: u64, line: &[u8], sc: &mut RegexScratch) -> Result<bool, SedError> {
if rid >= prog.regexes.len() as u64 {
return Ok(false);
}
regex_is_match(&prog.regexes[rid as usize], rid, line, sc)
}

/// A case-sensitive non-empty literal in `line`, answered with a byte search instead of the
/// engine, or `.None` when the engine (case folding, classes, anchors) has to decide.
pub(crate) fn fast_literal_hit(prog: &Program, rid: u64, line: &[u8]) -> Option<bool> {
if rid >= prog.regexes.len() as u64 {
return Some(false);
}
match &prog.regexes[rid as usize].engine {
RegexEngine::Literal { needle, icase } => {
if *icase || needle.is_empty() {
None
} else {
Some(rt::bytes::find(line, 0, line.len() as u64, needle) < line.len() as u64)
}
},
_ => None,
}
}

/// Does this pattern space match, taking the literal shortcut when it is exact?
pub(crate) fn fast_line_match(prog: &Program, rid: u64, line: &[u8], sc: &mut RegexScratch) -> Result<bool, SedError> {
match fast_literal_hit(prog, rid, line) {
Some(v) => Ok(v),
None => fast_engine_matches(prog, rid, line, sc),
}
}

/// A non-empty, case-sensitive, separator-free required literal lets a scan jump between lines.
pub(crate) fn fast_prefilter_usable(prog: &Program, rid: u64, sep: u8) -> bool {
if rid >= prog.regexes.len() as u64 {
return false;
}
if prog.regexes[rid as usize].icase {
return false;
}
let l: u64 = prog.regexes[rid as usize].prefilter_lit.len() as u64;
if l == 0 {
return false;
}
rt::bytes::find_byte(&prog.regexes[rid as usize].prefilter_lit, 0, l, sep) == l
}

// ---------------------------------------------------------------------------
// Chunk dispatch
// ---------------------------------------------------------------------------
/// Where `fast_process_chunk` placed the chunk's output bytes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum FastChunkOut {
Stage,
Passthrough,
Slab(u64),
}

/// Processes `data` into `stage`, `slab`, or leaves it unchanged (`.Passthrough`).
pub(crate) fn fast_process_chunk(prog: &Program, plan: FastPlan, data: &[u8], st: &mut FastRun, stage: &mut Bytes, buf_a: &mut Bytes, buf_b: &mut Bytes, slab: &mut Bytes, scratch: &mut RegexScratch) -> Result<FastChunkOut, SedError> {
if data.is_empty() || st.stop || matches!(st.quit, Some(_)) {
return Ok(FastChunkOut::Stage);
}
match plan {
FastPlan::GlobalLiteralChain => Ok(fast_chunk_literal_chain(prog, data, st, stage, buf_a, buf_b, slab)),
FastPlan::WholeTranslit { lut_id, shift } => if fast_chunk_translit(prog, lut_id, shift, data, st, stage) {
Ok(FastChunkOut::Passthrough)
} else {
Ok(FastChunkOut::Stage)
},
FastPlan::LineFilter { re, action } => if fast_chunk_line_filter(prog, re, action, data, st, stage, scratch)? {
Ok(FastChunkOut::Passthrough)
} else {
Ok(FastChunkOut::Stage)
},
FastPlan::LineSlice { op, start_line, end_line, quit_code } => if fast_chunk_line_slice(op, start_line, end_line, quit_code, data, st, stage) {
Ok(FastChunkOut::Passthrough)
} else {
Ok(FastChunkOut::Stage)
},
FastPlan::SingleRegexSubst(subst_id) => fast_chunk_single_subst(prog, subst_id, data, st, stage, buf_a, slab, scratch),
FastPlan::AddressedSingleSubst { subst_id, addr_re, negated } => if fast_chunk_addressed_subst(prog, subst_id, addr_re, negated, data, st, stage, buf_a, scratch)? {
Ok(FastChunkOut::Passthrough)
} else {
Ok(FastChunkOut::Stage)
},
FastPlan::LinearPipeline => fast_chunk_pipeline(prog, data, st, stage, buf_a, buf_b, slab, scratch),
FastPlan::PairJoin(subst_id) => {
fast_chunk_pair_join(prog, subst_id, data, st, stage, buf_a);
Ok(FastChunkOut::Stage)
},
FastPlan::Identity(dup) => Ok(fast_chunk_identity(dup, data, st, stage, slab)),
FastPlan::LineRangeFilter { re1, re2, action } => if fast_chunk_line_range(prog, re1, re2, action, data, st, stage) {
Ok(FastChunkOut::Passthrough)
} else {
Ok(FastChunkOut::Stage)
},
FastPlan::None => Ok(FastChunkOut::Stage),
}
}

/// Applies a length-preserving 1-to-1 chunk plan directly inside `buf[0..cut]` when possible,
/// avoiding a copy into `stage`. Caller already cleared `st.pend`; `st.pend` is updated from
/// the pre-transform last input byte to match `fast_end_all`.
#[inline]
pub(crate) fn fast_try_inplace_chunk(prog: &Program, plan: FastPlan, buf: &mut Bytes, cut: u64, st: &mut FastRun) -> bool {
if cut == 0 || st.stop || matches!(st.quit, Some(_)) {
return false;
}
match plan {
FastPlan::WholeTranslit { lut_id, shift } => {
let lid: u64 = lut_id.raw as u64;
if lid >= prog.luts.len() as u64 {
return false;
}
let last_is_sep: bool = buf[(cut - 1) as usize] == st.sep;
match shift {
Some(sh) => {
let s = &mut buf[..cut as usize];
fast_translit_shift_inplace(s, sh.lo, sh.hi, sh.delta);
},
None => {
let lut: [u8; 256] = fast_effective_lut(prog.luts[lid as usize], st.sep);
let s = &mut buf[..cut as usize];
fast_translit_lut_inplace(s, lut);
},
}
st.pend = !last_is_sep;
true
},
FastPlan::GlobalLiteralChain => {
if prog.instrs.len() != 1 {
return false;
}
match prog.instrs[0].op {
Op::Subst(subst_id) => {
let sid: u64 = subst_id.raw as u64;
if sid >= prog.substs.len() as u64 {
return false;
}
let Some(re) = prog.substs[sid as usize].re else {
return false;
};
let rid: u64 = re.raw as u64;
if rid >= prog.regexes.len() as u64 {
return false;
}
match &prog.regexes[rid as usize].engine {
RegexEngine::Literal { needle, .. } => {
let nv = needle;
let rv = &prog.substs[sid as usize].plain_repl;
if nv.is_empty() || nv.len() != rv.len() {
return false;
}
let last_is_sep: bool = buf[(cut - 1) as usize] == st.sep;
if nv.len() == 1 {
let pat: u8 = nv[0];
let rep: u8 = rv[0];
if pat != rep {
let s = &mut buf[..cut as usize];
fast_replace_byte_inplace(s, pat, rep);
}
} else if !rt::bytes::eq(nv, rv) {
let hit: u64 = rt::bytes::find(&buf[..cut as usize], 0, cut, nv);
if hit < cut {
let lp = heme_regex::fast_lit_pair_new(nv);
let s = &mut buf[..cut as usize];
fast_lit_replace_inplace(s, hit, nv, rv, lp);
}
}
st.pend = !last_is_sep;
true
},
_ => false,
}
},
_ => false,
}
},
FastPlan::SingleRegexSubst(subst_id) => {
let sid: u64 = subst_id.raw as u64;
if sid >= prog.substs.len() as u64 || prog.substs[sid as usize].print || !prog.substs[sid as usize].is_plain_literal || prog.substs[sid as usize].nth > 1 {
return false;
}
let Some(re) = prog.substs[sid as usize].re else {
return false;
};
let rid: u64 = re.raw as u64;
if rid >= prog.regexes.len() as u64 {
return false;
}
match &prog.regexes[rid as usize].engine {
RegexEngine::Literal { needle, icase } => {
let nv = needle;
let rv = &prog.substs[sid as usize].plain_repl;
if nv.is_empty() || nv.len() != rv.len() || rt::bytes::find_byte(nv, 0, nv.len() as u64, st.sep) < nv.len() as u64 {
return false;
}
let last_is_sep: bool = buf[(cut - 1) as usize] == st.sep;
if *icase || !rt::bytes::eq(nv, rv) {
fast_lit_replace_one_inplace(buf, cut, nv, rv, *icase, prog.substs[sid as usize].global, st.sep);
}
st.pend = !last_is_sep;
true
},
_ => false,
}
},
_ => false,
}
}

/// Whether `plan` may execute in-place via `fast_try_inplace_chunk`.
#[inline]
pub(crate) fn fast_plan_is_inplace(prog: &Program, plan: FastPlan) -> bool {
match plan {
FastPlan::WholeTranslit { .. } => true,
FastPlan::SingleRegexSubst(subst_id) => {
let sid: u64 = subst_id.raw as u64;
sid < prog.substs.len() as u64 && !prog.substs[sid as usize].print
},
FastPlan::GlobalLiteralChain => prog.instrs.len() == 1,
_ => false,
}
}

// ---------------------------------------------------------------------------
// Input: 256 KiB line-aligned streaming through `std.sys.Fs` / `std.sys.Stdio`
// ---------------------------------------------------------------------------
/// Streams `src` through its reusable 256 KiB buffer, cut at the last separator so every chunk but
/// the last holds complete lines (a line longer than the buffer is stitched across reads).
pub(crate) fn fast_process_stream(prog: &Program, plan: FastPlan, src: &mut ChunkSource, st: &mut FastRun, stage: &mut Bytes, buf_a: &mut Bytes, buf_b: &mut Bytes, slab: &mut Bytes, scratch: &mut RegexScratch, out: &mut OutWriter) -> Result<(), SedError> {
let mut eof: bool = false;
let can_inplace: bool = fast_plan_is_inplace(prog, plan);
// Bytes in `src.buf[0..searched]` are already known to contain no `st.sep`.
let mut searched: u64 = 0;
loop {
if !eof {
let got: u64 = src.read_more()?;
if got == 0 {
eof = true;
}
}
let blen: u64 = src.buf.len() as u64;
if blen == 0 {
break;
}
let mut cut: u64 = blen;
if !eof {
let back: u64 = fast_rfind_sep_after(&src.buf, searched, blen, st.sep);
if back == searched {
searched = blen;
continue;
}
cut = back;
}
let mut mut_done: bool = false;
if can_inplace && !st.pend && stage.is_empty() {
mut_done = fast_try_inplace_chunk(prog, plan, &mut src.buf, cut, st);
}
let chunk_out: FastChunkOut = if mut_done {
FastChunkOut::Passthrough
} else {
fast_process_chunk(prog, plan, &src.buf[..cut as usize], st, stage, buf_a, buf_b, slab, scratch)?
};
match chunk_out {
FastChunkOut::Passthrough => {
let wst: WriteStatus = out.write_bytes(&src.buf[..cut as usize])?;
src.buf.drain(..cut as usize);
searched = blen - cut;
if !matches!(wst, WriteStatus::Ok) {
st.quit = Some(0);
st.stop = true;
}
},
FastChunkOut::Slab(len) => {
src.buf.drain(..cut as usize);
searched = blen - cut;
if len > 0 {
let wst: WriteStatus = out.write_bytes(&slab[..len as usize])?;
if !matches!(wst, WriteStatus::Ok) {
st.quit = Some(0);
st.stop = true;
}
}
},
FastChunkOut::Stage => {
src.buf.drain(..cut as usize);
searched = blen - cut;
if !fast_flush_stage(stage, out)? {
st.quit = Some(0);
st.stop = true;
}
},
}
if st.stop || matches!(st.quit, Some(_)) {
break;
}
};
Ok(())
}

/// Streams one `ChunkSource` through the selected plan, closing its descriptor on every exit.
pub(crate) fn fast_process_source(prog: &Program, plan: FastPlan, mut src: ChunkSource, st: &mut FastRun, stage: &mut Bytes, buf_a: &mut Bytes, buf_b: &mut Bytes, slab: &mut Bytes, scratch: &mut RegexScratch, out: &mut OutWriter) -> Result<(), SedError> {
let res: Option<SedError> = match 'try_7: {
match fast_process_stream(prog, plan, &mut src, st, stage, buf_a, buf_b, slab, scratch, out) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
src.close_quiet();
if let Some(err) = &res {
return Err(err.clone());
};
Ok(())
}

// ---------------------------------------------------------------------------
// Entrypoints
// ---------------------------------------------------------------------------
/// Runs `prog.fast_plan` over `files` (stdin when empty), or answers `.None` so the VM runs.
pub(crate) fn run_fast_plan(prog: &Program, cfg: &CliConfig, files: &[Str], out: &mut OutWriter) -> Result<Option<StreamResult>, SedError> {
let plan: FastPlan = prog.fast_plan;
if matches!(plan, FastPlan::None) || matches!(cfg.buffering, Buffering::Unbuffered) {
return Ok(None);
}
let sep: u8 = sep_byte(cfg.sep);
let mut st: FastRun = fast_run_new(sep, cfg.posix);
let mut stage: Bytes = Bytes::new();
let mut buf_a: Bytes = Bytes::new();
let mut buf_b: Bytes = Bytes::new();
let mut slab: Bytes = Bytes::new();
let mut scratch: RegexScratch = regex_scratch_empty();
let mut had_open_err: bool = false;
if files.is_empty() {
let src: ChunkSource = ChunkSource::open_stdin();
fast_process_source(prog, plan, src, &mut st, &mut stage, &mut buf_a, &mut buf_b, &mut slab, &mut scratch, out)?;
} else {
let mut k: u64 = 0;
while k < files.len() as u64 {
if matches!(st.quit, Some(_)) {
break;
}
st.stop = false;
if matches!(cfg.mode, RunMode::Separate) {
st.line_no = 0;
st.range_active = false;
}
let opened: Result<ChunkSource, IoError> = match 'try_9: {
Ok(Ok(match ChunkSource::open_file(&files[k as usize]) { Ok(v) => v, Err(e) => break 'try_9 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match opened {
Ok(src) => fast_process_source(prog, plan, src, &mut st, &mut stage, &mut buf_a, &mut buf_b, &mut slab, &mut scratch, out)?,
Err(err) => {
let bad_path = &files[k as usize];
rt::sys::stdio::eprintln(&rt::text(&[&"hsed: can't read ", &bad_path, &": ", &err.kind.message()]));
had_open_err = true;
},
}
k += 1;
}
}
match plan {
FastPlan::PairJoin(..) => fast_pair_finish(&mut st, &mut stage, &mut buf_a),
_ => {},
}
let staged: bool = fast_flush_stage(&mut stage, out)?;
let flushed: WriteStatus = out.flush()?;
if !staged || matches!(flushed, WriteStatus::BrokenPipe) {
return Ok(Some(StreamResult { code: 0, had_io_error: had_open_err, quit: false }));
}
match st.quit {
Some(code) => {
let exit_code: u8 = if code == 0 && had_open_err {
2
} else {
code
};
Ok(Some(StreamResult { code: exit_code, had_io_error: had_open_err, quit: true }))
},
None => Ok(Some(StreamResult { code: if had_open_err {
2
} else {
0
}, had_io_error: had_open_err, quit: false })),
}
}

/// In-memory hook: runs the plan over `input` and appends the result to `out_bytes`.
pub(crate) fn run_fast_bytes(prog: &Program, cfg: &CliConfig, input: &[u8], out_bytes: &mut Bytes) -> Result<bool, SedError> {
let plan: FastPlan = prog.fast_plan;
if matches!(plan, FastPlan::None) {
return Ok(false);
}
let sep: u8 = sep_byte(cfg.sep);
let mut st: FastRun = fast_run_new(sep, cfg.posix);
let mut stage: Bytes = Bytes::new();
let mut buf_a: Bytes = Bytes::new();
let mut buf_b: Bytes = Bytes::new();
let mut slab: Bytes = Bytes::new();
let mut scratch: RegexScratch = regex_scratch_empty();
let mut pos: u64 = 0;
while pos < input.len() as u64 {
if st.stop || matches!(st.quit, Some(_)) {
break;
}
let end: u64 = fast_chunk_end(input, pos, sep);
match fast_process_chunk(prog, plan, &input[pos as usize..end as usize], &mut st, &mut stage, &mut buf_a, &mut buf_b, &mut slab, &mut scratch)? {
FastChunkOut::Passthrough => rt::push_bytes(out_bytes, &input[pos as usize..end as usize]),
FastChunkOut::Slab(len) => if len > 0 {
rt::push_bytes(out_bytes, &slab[..len as usize]);
},
FastChunkOut::Stage => if !stage.is_empty() {
rt::push_bytes(out_bytes, &stage);
stage.clear();
},
}
pos = end;
}
match plan {
FastPlan::PairJoin(..) => {
fast_pair_finish(&mut st, &mut stage, &mut buf_a);
if !stage.is_empty() {
rt::push_bytes(out_bytes, &stage);
stage.clear();
}
},
_ => {},
}
Ok(true)
}
