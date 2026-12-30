//! `apps/bsed/fast/plan.blood`.
use crate::*;

// ---------------------------------------------------------------------------
// Plan analysis
// ---------------------------------------------------------------------------
/// The LUT a whole-buffer translit may apply: the line separator is never part of a pattern space,
/// so its translation is ignored (GNU sed leaves the terminating separator alone).
pub(crate) fn fast_effective_lut(lut: [u8; 256], sep: u8) -> [u8; 256] {
let mut out: [u8; 256] = lut;
out[sep as u64 as usize] = sep;
out
}

/// Recognizes a LUT that is identity everywhere except one contiguous range shifted by one delta
/// (`a..z -> A..Z` is `lo=97, hi=122, delta=224`), the shape SIMD `in_range`/`select` blasts.
pub(crate) fn fast_detect_shift(lut: [u8; 256]) -> Option<FastShift> {
let mut lo: u64 = 256;
let mut hi: u64 = 0;
let mut any: bool = false;
let mut i: u64 = 0;
while i < 256 {
let b: u8 = i as u8;
if lut[i as usize] != b {
if !any {
lo = i;
any = true;
}
hi = i;
}
i += 1;
}
if !any {
return None;
}
let b_lo: u8 = lo as u8;
let delta: u8 = lut[lo as usize].wrapping_sub(b_lo);
if delta == 0 {
return None;
}
let mut j: u64 = lo;
while j <= hi {
let b: u8 = j as u8;
if lut[j as usize] != b.wrapping_add(delta) {
return None;
}
j += 1;
}
Some(FastShift { lo: b_lo, hi: hi as u8, delta })
}

/// True when every instruction is an unaddressed global plain-literal `s/pat/repl/g` whose needle
/// is a non-empty separator-free literal (path A).
pub(crate) fn fast_all_literal_chain(prog: &Program, sep: u8) -> bool {
let n = prog.instrs.len() as u64;
if n == 0 {
return false;
}
for i in 0..n {
let ins = prog.instrs[i as usize];
if !ins.addr.is_unaddressed() {
return false;
}
let Op::Subst(subst_id) = ins.op else {
return false;
};
let Some((sid, rid)) = fast_subst_regex(prog, subst_id, true) else {
return false;
};
if !prog.substs[sid as usize].global || !prog.substs[sid as usize].is_plain_literal {
return false;
}
let RegexEngine::Literal { needle, icase } = &prog.regexes[rid as usize].engine else {
return false;
};
if *icase || needle.is_empty() || rt::bytes::find_byte(needle, 0, needle.len() as u64, sep) != needle.len() as u64 {
return false;
}
}
true
}

/// True when `re` can answer "does this pattern space match" from a byte slice alone:
/// bre.blood's `regex_is_match` owns every engine's anchors, case flag and line semantics.
pub(crate) fn fast_engine_filterable(prog: &Program, rid: u64) -> bool {
rid < prog.regexes.len() as u64
}

/// The action a single-address regex instruction performs under path C, when it is one.
/// `quiet` is `-n` / `--quiet` / `#n` (the VM's `prog.quiet || cfg.quiet`).
pub(crate) fn fast_line_filter_action(prog: &Program, ins: Instr, re: RegexId, quiet: bool) -> Option<FilterAction> {
if !fast_engine_filterable(prog, re.raw as u64) {
return None;
}
match ins.op {
Op::Delete => {
if quiet {
return None;
}
let act: FilterAction = if ins.addr.negated {
FilterAction::PrintMatch
} else {
FilterAction::DeleteMatch
};
Some(act)
},
Op::Print => {
if !quiet {
return None;
}
let act: FilterAction = if ins.addr.negated {
FilterAction::DeleteMatch
} else {
FilterAction::PrintMatch
};
Some(act)
},
_ => None,
}
}

pub(crate) fn fast_is_sep_free_lit(prog: &Program, re: RegexId, sep: u8) -> bool {
let rid: u64 = re.raw as u64;
if rid >= prog.regexes.len() as u64 {
return false;
}
match &prog.regexes[rid as usize].engine {
RegexEngine::Literal { needle, .. } => !needle.is_empty() && rt::bytes::find_byte(needle, 0, needle.len() as u64, sep) == needle.len() as u64,
_ => false,
}
}

/// Path C/H: one instruction, one addressed regex or literal regex range, nothing written to files.
pub(crate) fn fast_line_filter_plan(prog: &Program, quiet: bool, sep: u8) -> Option<FastPlan> {
if prog.instrs.len() != 1 {
return None;
}
let ins: Instr = prog.instrs[0];
match ins.addr.spec {
AddrSpec::One(AddrKind::Regex(Some(re))) => match fast_line_filter_action(prog, ins, re, quiet) {
None => None,
Some(action) => Some(FastPlan::LineFilter { re, action }),
},
AddrSpec::Range { a1: AddrKind::Regex(Some(r1)), a2: AddrKind::Regex(Some(r2)), .. } => {
if !fast_is_sep_free_lit(prog, r1, sep) || !fast_is_sep_free_lit(prog, r2, sep) {
return None;
}
match fast_line_filter_action(prog, ins, r1, quiet) {
None => None,
Some(action) => Some(FastPlan::LineRangeFilter { re1: r1, re2: r2, action }),
}
},
_ => None,
}
}

pub(crate) fn fast_line_range(spec: AddrSpec, allow_range: bool, allow_rel: bool) -> Option<(u64, u64)> {
match spec {
AddrSpec::One(AddrKind::Line(n)) if n >= 1 => Some((n, n)),
AddrSpec::Range { a1: AddrKind::Line(n1), a2: AddrKind::Line(n2), .. } if allow_range && n1 >= 1 => {
Some((n1, if n2 < n1 {
n1
} else {
n2
}))
},
AddrSpec::Range { a1: AddrKind::Line(n1), a2: AddrKind::RelPlus(offset), .. } if allow_rel && n1 >= 1 => {
Some((n1, n1.saturating_add(offset)))
},
_ => None,
}
}

pub(crate) fn fast_sole_unaddressed(prog: &Program) -> Option<Instr> {
if prog.instrs.len() != 1 || !prog.instrs[0].addr.is_unaddressed() {
return None;
}
Some(prog.instrs[0])
}

#[inline]
pub(crate) fn fast_subst_ids(prog: &Program, subst_id: SubstId) -> Option<(u64, u64)> {
let sid: u64 = subst_id.raw as u64;
if sid >= prog.substs.len() as u64 || matches!(prog.substs[sid as usize].write_file, Some(_)) {
return None;
}
let Some(re) = prog.substs[sid as usize].re else {
return None;
};
let rid: u64 = re.raw as u64;
if rid >= prog.regexes.len() as u64 {
return None;
}
Some((sid, rid))
}

pub(crate) fn fast_subst_regex(prog: &Program, subst_id: SubstId, max_once: bool) -> Option<(u64, u64)> {
let Some((sid, rid)) = fast_subst_ids(prog, subst_id) else {
return None;
};
if prog.substs[sid as usize].print {
return None;
}
if max_once && prog.substs[sid as usize].nth > 1 {
return None;
}
Some((sid, rid))
}

/// Path E1 (quiet): one unaddressed `-n s///p` (any `g` or `nth` flag, no `w`).
pub(crate) fn fast_quiet_subst_plan(prog: &Program) -> Option<FastPlan> {
let Some(ins) = fast_sole_unaddressed(prog) else {
return None;
};
let Op::Subst(subst_id) = ins.op else {
return None;
};
let Some((sid, _)) = fast_subst_ids(prog, subst_id) else {
return None;
};
if !prog.substs[sid as usize].print {
return None;
}
Some(FastPlan::SingleRegexSubst(subst_id))
}

/// Path D: one whole-buffer line-number slice. Combined line numbers only hold for one stream, so a
/// multi-file `Combined` run without `-s` stays on the VM.
pub(crate) fn fast_line_slice_plan(prog: &Program, cfg: &CliConfig) -> Option<FastPlan> {
if prog.instrs.len() != 1 || (!matches!(cfg.mode, RunMode::Separate) && cfg.files.len() > 1) {
return None;
}
let quiet: bool = prog.quiet || cfg.quiet;
let ins: Instr = prog.instrs[0];
if ins.addr.negated {
return None;
}
let (op, quit_code, allow_range, allow_rel) = match ins.op {
Op::Print if quiet => (LineSliceOp::PrintRange, 0u8, true, true),
Op::Delete if !quiet => (LineSliceOp::DeleteRange, 0, true, false),
Op::Quit(code) if !quiet => (LineSliceOp::QuitAt, code, false, false),
_ => return None,
};
let Some((start_line, end_line)) = fast_line_range(ins.addr.spec, allow_range, allow_rel) else {
return None;
};
Some(FastPlan::LineSlice { op, start_line, end_line, quit_code })
}

/// Path B: one unaddressed `y///`.
pub(crate) fn fast_translit_plan(prog: &Program, sep: u8) -> Option<FastPlan> {
let Some(ins) = fast_sole_unaddressed(prog) else {
return None;
};
let Op::Translit(lut_id) = ins.op else {
return None;
};
let lid: u64 = lut_id.raw as u64;
if lid >= prog.luts.len() as u64 {
return None;
}
let lut: [u8; 256] = fast_effective_lut(prog.luts[lid as usize], sep);
Some(FastPlan::WholeTranslit { lut_id, shift: fast_detect_shift(lut) })
}

/// Path E1: one unaddressed global substitution, or one non-global plain literal `s/lit/repl/`.
pub(crate) fn fast_single_subst_plan(prog: &Program) -> Option<FastPlan> {
let Some(ins) = fast_sole_unaddressed(prog) else {
return None;
};
let Op::Subst(subst_id) = ins.op else {
return None;
};
let Some((sid, rid)) = fast_subst_regex(prog, subst_id, true) else {
return None;
};
if !prog.substs[sid as usize].global {
let lit_ok: bool = prog.substs[sid as usize].is_plain_literal && (match &prog.regexes[rid as usize].engine {
RegexEngine::Literal { needle, .. } => !needle.is_empty(),
RegexEngine::AnchorStart | RegexEngine::AnchorEnd => !prog.regexes[rid as usize].multiline,
RegexEngine::Dfa { .. } => prog.regexes[rid as usize].trim_mode > 0 && prog.substs[sid as usize].plain_repl.is_empty(),
_ => false,
});
if !lit_ok {
return None;
}
}
Some(FastPlan::SingleRegexSubst(subst_id))
}

/// Path E3: one regex-addressed substitution (`/re/s/.../` or `/re/!s/.../`), any `g`/nth flag.
pub(crate) fn fast_addressed_subst_plan(prog: &Program) -> Option<FastPlan> {
if prog.instrs.len() != 1 {
return None;
}
let ins: Instr = prog.instrs[0];
let AddrSpec::One(AddrKind::Regex(Some(addr_re))) = ins.addr.spec else {
return None;
};
if addr_re.raw as u64 >= prog.regexes.len() as u64 {
return None;
}
let Op::Subst(subst_id) = ins.op else {
return None;
};
if matches!(fast_subst_regex(prog, subst_id, false), None) {
return None;
}
Some(FastPlan::AddressedSingleSubst { subst_id, addr_re, negated: ins.addr.negated })
}

pub(crate) fn fast_pipeline_op_ok(prog: &Program, op: Op) -> bool {
match op {
Op::Subst(subst_id) => matches!(fast_subst_regex(prog, subst_id, false), Some(_)),
Op::Translit(lut_id) => (lut_id.raw as u64) < prog.luts.len() as u64,
_ => false,
}
}

/// Path E2: 2..16 linear single-line commands (`s///`, `y///`, `/re/d`, plus line/range-addressed `s///`/`y///`).
pub(crate) fn fast_linear_pipeline_plan(prog: &Program, cfg: &CliConfig) -> Option<FastPlan> {
let n: u64 = prog.instrs.len() as u64;
if n < 2 || n > 16 {
return None;
}
let line_ok: bool = matches!(cfg.mode, RunMode::Separate) || cfg.files.len() <= 1;
let mut k: u64 = 0;
while k < n {
let ins: Instr = prog.instrs[k as usize];
if ins.addr.negated {
return None;
}
let ok: bool = match ins.addr.spec {
AddrSpec::One(AddrKind::Regex(Some(re))) => matches!(ins.op, Op::Delete) && fast_engine_filterable(prog, re.raw as u64),
AddrSpec::One(AddrKind::Line(ln)) => line_ok && ln >= 1 && fast_pipeline_op_ok(prog, ins.op),
AddrSpec::Range { a1: AddrKind::Line(n1), a2: AddrKind::Line(..), .. } => line_ok && n1 >= 1 && fast_pipeline_op_ok(prog, ins.op),
AddrSpec::Any => fast_pipeline_op_ok(prog, ins.op),
_ => false,
};
if !ok {
return None;
}
k += 1;
}
Some(FastPlan::LinearPipeline)
}

/// Path F: `N;s/\n/repl/` over one stream. `N` consumes the following line and inserts the
/// separator, so the substitution has exactly one match per pair; joining pair by pair reproduces
/// the VM's cycle, including GNU's print of an unpaired last line and POSIX's silence.
///
/// One stream only (`files.len() <= 1`): under `Combined` a `N` at a file's end reads into the
/// next file, which a per-file fast run never sees, and multi-file `N` stays on the VM.
pub(crate) fn fast_pair_join_plan(prog: &Program, cfg: &CliConfig, sep: u8, quiet: bool) -> Option<FastPlan> {
if quiet || !prog.write_files.is_empty() || cfg.files.len() > 1 || prog.instrs.len() != 2 {
return None;
}
let app: Instr = prog.instrs[0];
let ins: Instr = prog.instrs[1];
if !app.addr.is_unaddressed() || !matches!(app.op, Op::NextAppend) || !ins.addr.is_unaddressed() {
return None;
}
let Op::Subst(subst_id) = ins.op else {
return None;
};
let Some((sid, rid)) = fast_subst_regex(prog, subst_id, true) else {
return None;
};
if !prog.substs[sid as usize].is_plain_literal {
return None;
}
// The joined separator is the very byte `N` inserts, so the pattern must be that one
// literal byte (`s/\n/x/`, or `s/x/x/` under `-z`); anything else needs the engine.
let ok: bool = match &prog.regexes[rid as usize].engine {
RegexEngine::Literal { needle, icase } => !*icase && needle.len() == 1 && needle[0] == sep,
_ => false,
};
if ok {
Some(FastPlan::PairJoin(subst_id))
} else {
None
}
}

/// Picks the best whole-buffer plan for `prog`, or `.None` so the VM keeps full semantics.
pub(crate) fn analyze_fast_plan(prog: &Program, cfg: &CliConfig) -> FastPlan {
if !prog.write_files.is_empty() || matches!(cfg.buffering, Buffering::Unbuffered) {
return FastPlan::None;
}
let sep: u8 = sep_byte(cfg.sep);
let quiet: bool = prog.quiet || cfg.quiet;
if prog.instrs.is_empty() {
return if !quiet {
FastPlan::Identity(false)
} else {
FastPlan::None
};
}
if prog.instrs.len() == 1 && prog.instrs[0].addr.is_unaddressed() && matches!(prog.instrs[0].op, Op::Print) {
return FastPlan::Identity(!quiet);
}
if !quiet {
if fast_all_literal_chain(prog, sep) {
return FastPlan::GlobalLiteralChain;
}
if let Some(plan) = fast_translit_plan(prog, sep) {
return plan;
}
}
if let Some(plan) = fast_line_filter_plan(prog, quiet, sep) {
return plan;
}
if let Some(plan) = fast_line_slice_plan(prog, cfg) {
return plan;
}
if !quiet {
if let Some(plan) = fast_single_subst_plan(prog) {
return plan;
}
if let Some(plan) = fast_addressed_subst_plan(prog) {
return plan;
}
if let Some(plan) = fast_linear_pipeline_plan(prog, cfg) {
return plan;
}
if let Some(plan) = fast_pair_join_plan(prog, cfg, sep, quiet) {
return plan;
}
} else if let Some(plan) = fast_quiet_subst_plan(prog) {
return plan;
}
FastPlan::None
}
