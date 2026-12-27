//! `apps/bawk2/opt/callgraph.blood`.
use crate::*;

// ─── Pass 2: Transitive Call-Graph SymKind + EffectMask + Provenance ─────────
pub(crate) fn merge_kind(cur: SymKind, incoming: SymKind, line: u32) -> Result<SymKind, CompileError> {
if matches!(incoming, SymKind::Unknown) {
return Ok(cur);
}
if matches!(cur, SymKind::Unknown) {
return Ok(incoming);
}
if (matches!(cur, SymKind::Scalar) && matches!(incoming, SymKind::Array)) || (matches!(cur, SymKind::Array) && matches!(incoming, SymKind::Scalar)) {
return Err(CompileError { line, msg: Str::lit("variable or parameter used as both scalar and array across call"), safe: false });
}
Ok(cur)
}

pub(crate) fn add_spec_read_effects(tag: u32, eff: &mut u32, reads_nf_nr: &mut bool, reads_rec: &mut bool) {
if tag > 255 {
*eff = *eff | EFF_NEEDS_NF | EFF_READS_FS | EFF_MAY_TRAP;
*reads_nf_nr = true;
*reads_rec = true;
return;
}
match SpecialVar::from_u8_tag(tag as u8) {
Some(SpecialVar::Nf) => {
*eff = *eff | EFF_NEEDS_NF;
*reads_rec = true;
},
Some(SpecialVar::Nr) | Some(SpecialVar::Fnr) => {
*reads_nf_nr = true;
},
Some(SpecialVar::Fs) => {
*eff = *eff | EFF_READS_FS;
},
Some(_) => {},
None => {
*eff = *eff | EFF_NEEDS_NF | EFF_READS_FS | EFF_MAY_TRAP;
*reads_nf_nr = true;
*reads_rec = true;
},
}
}

pub(crate) fn add_spec_write_effects(tag: u32, eff: &mut u32, wspec: &mut u16) {
*eff = *eff | EFF_WRITES_SPECIAL;
if tag > 255 {
*wspec = 0xffff;
*eff = *eff | EFF_WRITES_FIELD | EFF_REBUILDS_REC0 | EFF_MAY_CLOBBER_REC | EFF_CLOBBERS_COUNTERS | EFF_WRITES_RSTART | EFF_MAY_TRAP;
return;
}
match SpecialVar::from_u8_tag(tag as u8) {
Some(sv) => {
*wspec = *wspec | special_bit(sv);
match sv {
SpecialVar::Nf => {
*eff = *eff | EFF_WRITES_FIELD | EFF_REBUILDS_REC0 | EFF_MAY_CLOBBER_REC | EFF_MAY_TRAP;
},
SpecialVar::Nr | SpecialVar::Fnr => {
*eff = *eff | EFF_CLOBBERS_COUNTERS;
},
SpecialVar::Fs | SpecialVar::Rs | SpecialVar::Ofs | SpecialVar::Convfmt => {
*eff = *eff | EFF_MAY_CLOBBER_REC;
},
_ => {},
}
},
None => {
*wspec = 0xffff;
*eff = *eff | EFF_WRITES_FIELD | EFF_REBUILDS_REC0 | EFF_MAY_CLOBBER_REC | EFF_CLOBBERS_COUNTERS | EFF_WRITES_RSTART | EFF_MAY_TRAP;
},
}
}

pub(crate) fn add_fld_write_effects(is_const: bool, slot: u32, eff: &mut u32, max_f: &mut u32, reads_rec: &mut bool) {
*eff = *eff | EFF_WRITES_FIELD | EFF_MAY_CLOBBER_REC | EFF_REBUILDS_REC0;
*reads_rec = true;
if !is_const {
*eff = *eff | EFF_DYNAMIC_FIELD | EFF_MAY_TRAP;
*max_f = u32::MAX;
} else if slot > *max_f && *max_f != u32::MAX {
*max_f = slot;
}
}

pub(crate) fn compute_direct_effects(ctx: &mut OptCtx, fi: u64) {
let mut eff: u32 = EFF_NONE;
let mut max_f: u32 = 0;
let mut wspec: u16 = 0;
let mut reads_nf_nr: bool = false;
let mut reads_rec: bool = false;
let n: u64 = ctx.funcs[fi as usize].insts.len() as u64;
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
match ins.kind {
IrKind::DivModF | IrKind::PowF => {
eff = eff | EFF_MAY_TRAP;
},
IrKind::LdSpec => add_spec_read_effects(ins.a, &mut eff, &mut reads_nf_nr, &mut reads_rec),
IrKind::StSpec => add_spec_write_effects(ins.dst, &mut eff, &mut wspec),
IrKind::LdFldV | IrKind::LdFldNum => {
reads_rec = true;
if (ins.flags & 1) != 0 {
if ins.a == 0 {
eff = eff | EFF_READS_REC0;
} else if ins.a > max_f {
max_f = ins.a;
}
} else {
eff = eff | EFF_DYNAMIC_FIELD | EFF_READS_REC0 | EFF_MAY_TRAP;
max_f = u32::MAX;
}
},
IrKind::CmpFieldNum => {
reads_rec = true;
if (ins.flags & 0x10) != 0 {
if ins.a == 0 {
eff = eff | EFF_READS_REC0;
} else if ins.a > max_f {
max_f = ins.a;
}
} else {
eff = eff | EFF_DYNAMIC_FIELD | EFF_READS_REC0 | EFF_MAY_TRAP;
max_f = u32::MAX;
}
},
IrKind::StFld => add_fld_write_effects((ins.flags & 1) != 0, ins.dst, &mut eff, &mut max_f, &mut reads_rec),
IrKind::IncFld => add_fld_write_effects((ins.flags & 0x10) != 0, ins.a, &mut eff, &mut max_f, &mut reads_rec),
IrKind::StG => {
eff = eff | EFF_WRITES_GLOBAL;
},
IrKind::ArrLd => {
eff = eff | EFF_VIVIFIES_ARR | EFF_WRITES_GLOBAL;
},
IrKind::ArrSt | IrKind::ArrAdd | IrKind::ArrDel | IrKind::ArrDelAll => {
eff = eff | EFF_WRITES_GLOBAL;
},
IrKind::SubOp => {
eff = eff | EFF_SUB_GSUB | EFF_MAY_TRAP;
let sm: IrSubMeta = ctx.sub_metas[ins.a as u64 as usize];
if sm.tgt_kind == TGT_FLD_CONST || sm.tgt_kind == TGT_FLD_IREG {
add_fld_write_effects(sm.tgt_kind == TGT_FLD_CONST, sm.tgt_slot, &mut eff, &mut max_f, &mut reads_rec);
if sm.tgt_kind == TGT_FLD_CONST && sm.tgt_slot == 0 {
eff = eff | EFF_IMPLICIT_REC_TARGET | EFF_READS_REC0;
}
} else if sm.tgt_kind == TGT_GLOBAL_V {
eff = eff | EFF_WRITES_GLOBAL;
} else if sm.tgt_kind == TGT_ARR_ELEM {
eff = eff | EFF_VIVIFIES_ARR | EFF_WRITES_GLOBAL;
} else if sm.tgt_kind == TGT_SPECIAL {
eff = eff | EFF_MAY_CLOBBER_REC;
add_spec_read_effects(sm.tgt_slot, &mut eff, &mut reads_nf_nr, &mut reads_rec);
add_spec_write_effects(sm.tgt_slot, &mut eff, &mut wspec);
}
},
IrKind::PrintRec => {
eff = eff | EFF_IO | EFF_READS_REC0 | EFF_IMPLICIT_REC_TARGET;
reads_rec = true;
if (ins.flags & 0x0f) != RedirKind::None.bytecode_tag() {
eff = eff | EFF_SAFE_FORBIDDEN;
}
},
IrKind::PrintArgs | IrKind::PrintFmt => {
eff = eff | EFF_IO;
if (ins.flags & 0x0f) != RedirKind::None.bytecode_tag() {
eff = eff | EFF_SAFE_FORBIDDEN;
}
},
IrKind::Getline => {
eff = eff | EFF_GETLINE | EFF_IO | EFF_MAY_CLOBBER_REC;
let gm: IrGetlineMeta = ctx.getline_metas[ins.a as u64 as usize];
let mut has_tgt: bool = false;
match gm.mode {
GetlineMode::Plain => {
eff = eff | EFF_CLOBBERS_COUNTERS | EFF_WRITES_FIELD | EFF_IMPLICIT_REC_TARGET;
},
GetlineMode::IntoVar => {
eff = eff | EFF_CLOBBERS_COUNTERS;
has_tgt = true;
},
GetlineMode::FromFile | GetlineMode::FromPipe => {
eff = eff | EFF_SAFE_FORBIDDEN | EFF_WRITES_FIELD | EFF_IMPLICIT_REC_TARGET;
},
GetlineMode::IntoVarFile | GetlineMode::IntoVarPipe => {
eff = eff | EFF_SAFE_FORBIDDEN;
has_tgt = true;
},
}
if has_tgt {
if gm.tgt_kind == TGT_FLD_CONST || gm.tgt_kind == TGT_FLD_IREG {
add_fld_write_effects(gm.tgt_kind == TGT_FLD_CONST, gm.tgt_slot, &mut eff, &mut max_f, &mut reads_rec);
} else if gm.tgt_kind == TGT_GLOBAL_V || gm.tgt_kind == TGT_ARR_ELEM {
eff = eff | EFF_WRITES_GLOBAL;
} else if gm.tgt_kind == TGT_SPECIAL {
add_spec_write_effects(gm.tgt_slot, &mut eff, &mut wspec);
}
}
},
IrKind::NextRec => {
eff = eff | EFF_NEXT;
},
IrKind::NextFile => {
eff = eff | EFF_NEXTFILE | EFF_MAY_CLOBBER_REC | EFF_CLOBBERS_COUNTERS;
},
IrKind::ExitProg => {
if ins.flags != 0 {
eff = eff | EFF_EXIT;
}
},
IrKind::MatchConst | IrKind::MatchDyn => {
if matches!(ins.kind, IrKind::MatchDyn) {
eff = eff | EFF_MAY_TRAP;
}
},
IrKind::CallBuiltin => {
match BuiltinFn::from_u8_tag(ins.flags) {
Some(BuiltinFn::Match) => {
eff = eff | EFF_WRITES_RSTART | EFF_WRITES_SPECIAL | EFF_MAY_TRAP;
wspec = wspec | special_bit(SpecialVar::Rstart) | special_bit(SpecialVar::Rlength);
},
Some(BuiltinFn::Split) => {
eff = eff | EFF_SPLIT_DEST | EFF_READS_FS | EFF_MAY_TRAP | EFF_WRITES_GLOBAL;
},
Some(BuiltinFn::System) => {
eff = eff | EFF_IO | EFF_SAFE_FORBIDDEN | EFF_MAY_TRAP;
},
Some(BuiltinFn::Close) | Some(BuiltinFn::Fflush) => {
eff = eff | EFF_IO;
},
Some(BuiltinFn::Rand) | Some(BuiltinFn::Srand) => {
eff = eff | EFF_USES_RAND;
},
Some(BuiltinFn::Length) => {
if ctx.arg_lists[ins.a as u64 as usize].regs.is_empty() {
eff = eff | EFF_READS_REC0 | EFF_IMPLICIT_REC_TARGET;
reads_rec = true;
}
},
Some(BuiltinFn::Sprintf) | Some(BuiltinFn::Log) | Some(BuiltinFn::Sqrt) => {
eff = eff | EFF_MAY_TRAP;
},
_ => {},
}
},
_ => {},
}
}
ctx.funcs[fi as usize].effects = EffectMask { bits: eff };
ctx.funcs[fi as usize].max_field = max_f;
ctx.funcs[fi as usize].writes_specials = wspec;
ctx.funcs[fi as usize].reads_nr_fnr = reads_nf_nr;
ctx.funcs[fi as usize].reads_rec = reads_rec;
}

pub(crate) fn pass2_callgraph_and_kinds(ctx: &mut OptCtx) -> Result<(), CompileError> {
let nf: u64 = ctx.funcs.len() as u64;
for fi in 0..nf {
if ctx.funcs[fi as usize].active {
compute_direct_effects(ctx, fi);
}
}
// Build call-graph reachability for user functions (detect recursion).
let nu: u64 = if nf > FN_USER_BASE as u64 {
nf - FN_USER_BASE as u64
} else {
0
};
ctx.fn_is_rec = vec![false; nu as usize];
if nu > 0 {
if nu <= 256 {
let mut reach: Vec<bool> = vec![false; (nu * nu) as usize];
for u in 0..nu {
let fi: u64 = FN_USER_BASE as u64 + u;
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::CallFn) {
let callee: u64 = ins.a as u64;
reach[(u * nu + callee) as usize] = true;
}
}
}
for k in 0..nu {
for i in 0..nu {
if !reach[(i * nu + k) as usize] {
continue;
}
for j in 0..nu {
if reach[(k * nu + j) as usize] {
reach[(i * nu + j) as usize] = true;
}
}
}
}
for u in 0..nu {
ctx.fn_is_rec[u as usize] = reach[(u * nu + u) as usize];
}
} else {
for u in 0..nu {
ctx.fn_is_rec[u as usize] = true;
}
}
}
// Fixpoint: SymKind propagation + transitive EffectMask / max_field / writes_specials.
let mut changed: bool = true;
let mut kind_changed: bool = true;
let mut iter: u64 = 0;
while changed && iter < 64 {
changed = false;
kind_changed = false;
iter += 1;
for fi in 0..nf {
if !ctx.funcs[fi as usize].active {
continue;
}
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if !matches!(ins.kind, IrKind::CallFn) {
continue;
}
let callee_u: u64 = ins.a as u64;
let cfi: u64 = FN_USER_BASE as u64 + callee_u;
// Propagate effects.
let old_eff: u32 = ctx.funcs[fi as usize].effects.bits;
let new_eff: u32 = old_eff | ctx.funcs[cfi as usize].effects.bits;
if new_eff != old_eff {
ctx.funcs[fi as usize].effects = EffectMask { bits: new_eff };
changed = true;
}
let cmf: u32 = ctx.funcs[cfi as usize].max_field;
if cmf > ctx.funcs[fi as usize].max_field {
ctx.funcs[fi as usize].max_field = cmf;
changed = true;
}
let cws: u16 = ctx.funcs[cfi as usize].writes_specials;
if (ctx.funcs[fi as usize].writes_specials | cws) != ctx.funcs[fi as usize].writes_specials {
ctx.funcs[fi as usize].writes_specials = ctx.funcs[fi as usize].writes_specials | cws;
changed = true;
}
if ctx.funcs[cfi as usize].reads_nr_fnr && !ctx.funcs[fi as usize].reads_nr_fnr {
ctx.funcs[fi as usize].reads_nr_fnr = true;
changed = true;
}
if ctx.funcs[cfi as usize].reads_rec && !ctx.funcs[fi as usize].reads_rec {
ctx.funcs[fi as usize].reads_rec = true;
changed = true;
}
// Propagate SymKind between actual args and formal params.
let mid: u64 = ins.b as u64;
let argc: u64 = ctx.call_metas[mid as usize].args.len() as u64;
let np: u64 = ctx.funcs[cfi as usize].n_params as u64;
let bound: u64 = if argc < np {
argc
} else {
np
};
for p in 0..bound {
let arg: IrCallArg = ctx.call_metas[mid as usize].args[p as usize];
let pk: SymKind = ctx.funcs[cfi as usize].local_kinds[p as usize];
let ak: SymKind = if arg.arg_kind == ARG_KIND_ARGV || arg.arg_kind == ARG_KIND_ENVIRON {
SymKind::Array
} else if arg.arg_kind == ARG_KIND_GLOBAL {
ctx.global_kinds[arg.slot as u64 as usize]
} else if arg.arg_kind == ARG_KIND_LOCAL {
ctx.funcs[fi as usize].local_kinds[arg.slot as u64 as usize]
} else {
SymKind::Scalar
};
let merged: SymKind = merge_kind(pk, ak, ins.line)?;
if !(merged == pk) {
ctx.funcs[cfi as usize].local_kinds[p as usize] = merged;
changed = true;
kind_changed = true;
}
if arg.arg_kind == ARG_KIND_GLOBAL && !(merged == ak) {
ctx.global_kinds[arg.slot as u64 as usize] = merged;
changed = true;
kind_changed = true;
} else if arg.arg_kind == ARG_KIND_LOCAL && !(merged == ak) {
ctx.funcs[fi as usize].local_kinds[arg.slot as u64 as usize] = merged;
changed = true;
kind_changed = true;
}
}
}
}
}
if kind_changed {
mark_unconverged_array_aliases(ctx);
} else {
ctx.sym_local_off = Vec::new();
ctx.sym_may_be_arr = Vec::new();
}
// Resolve `ArrLen` with uncertain bit `4` if symbol resolved to Scalar or Array.
for fi in 0..nf {
if !ctx.funcs[fi as usize].active {
continue;
}
let mut out: Vec<IrInst> = Vec::new();
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::ArrLen) && (ins.flags & 4) != 0 {
let ak: u8 = ins.flags & 3;
if ak == ARR_KIND_GLOBAL || ak == ARR_KIND_LOCAL {
let sk: SymKind = if ak == ARR_KIND_GLOBAL {
ctx.global_kinds[ins.a as u64 as usize]
} else {
ctx.funcs[fi as usize].local_kinds[ins.a as u64 as usize]
};
if matches!(sk, SymKind::Scalar) {
let load_op: IrKind = if ak == ARR_KIND_GLOBAL {
IrKind::LdG
} else {
IrKind::LdL
};
let lv: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_ANY });
out.push(mk_ir(load_op, BANK_V, lv, ins.a, 0, ins.line));
let al: u32 = push_arg_list(ctx, vec![lv], ins.line)?;
let rv: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_INT });
out.push(mk_ir(IrKind::CallBuiltin, BuiltinFn::Length.bytecode_tag(), rv, al, 0, ins.line));
out.push(mk_ir(IrKind::V2I, 0, ins.dst, rv, 0, ins.line));
continue;
}
if matches!(sk, SymKind::Array) {
out.push(mk_ir(IrKind::ArrLen, ak, ins.dst, ins.a, 0, ins.line));
continue;
}
} else {
out.push(mk_ir(IrKind::ArrLen, ak, ins.dst, ins.a, 0, ins.line));
continue;
}
}
out.push(ins);
}
ctx.funcs[fi as usize].insts = out;
}
// Assign compact array slot indices for global arrays.
let ng: u64 = ctx.global_names.len() as u64;
for g in 0..ng {
if matches!(ctx.global_kinds[g as usize], SymKind::Array) {
ctx.global_arr_slot[g as usize] = ctx.n_global_arr;
ctx.n_global_arr += 1;
}
}
Ok(())
}

pub(crate) fn uf_find(parent: &mut Vec<u64>, x: u64) -> u64 {
let mut r: u64 = x;
while parent[r as usize] != r {
let p: u64 = parent[r as usize];
let gp: u64 = parent[p as usize];
parent[r as usize] = gp;
r = gp;
}
r
}

/// When `pass2_callgraph_and_kinds` stops at its 64-iteration cap while `SymKind` is still
/// propagating, mark every symbol connected via bare call-argument edges to any `SymKind.Array`
/// (or `ARGV`/`ENVIRON`) so `pass2b_snapshot_scalar_args` does not emit an eager `LdL`/`LdG`
/// snapshot that prematurely commits an uncommitted local to `LocalSlot.Scalar` before a
/// deeper callee promotes its root to an array.
pub(crate) fn mark_unconverged_array_aliases(ctx: &mut OptCtx) {
let nf: u64 = ctx.funcs.len() as u64;
let ng: u64 = ctx.global_kinds.len() as u64;
let mut local_off: Vec<u64> = Vec::with_capacity(nf as usize);
let mut total: u64 = ng;
for fi in 0..nf {
local_off.push(total);
total += ctx.funcs[fi as usize].local_kinds.len() as u64;
}
let mut parent: Vec<u64> = Vec::with_capacity(total as usize);
for i in 0..total {
parent.push(i);
}
let mut has_arr: Vec<bool> = vec![false; total as usize];
for g in 0..ng {
if matches!(ctx.global_kinds[g as usize], SymKind::Array) {
has_arr[g as usize] = true;
}
}
for fi in 0..nf {
let base: u64 = local_off[fi as usize];
for l in 0..ctx.funcs[fi as usize].local_kinds.len() as u64 {
if matches!(ctx.funcs[fi as usize].local_kinds[l as usize], SymKind::Array) {
has_arr[(base + l) as usize] = true;
}
}
}
for fi in 0..nf {
if !ctx.funcs[fi as usize].active {
continue;
}
let base: u64 = local_off[fi as usize];
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if !matches!(ins.kind, IrKind::CallFn) {
continue;
}
let cfi: u64 = FN_USER_BASE as u64 + ins.a as u64;
let cbase: u64 = local_off[cfi as usize];
let mid: u64 = ins.b as u64;
let argc: u64 = ctx.call_metas[mid as usize].args.len() as u64;
let np: u64 = ctx.funcs[cfi as usize].n_params as u64;
let bound: u64 = if argc < np {
argc
} else {
np
};
for p in 0..bound {
let arg: IrCallArg = ctx.call_metas[mid as usize].args[p as usize];
let rf: u64 = uf_find(&mut parent, cbase + p);
if arg.arg_kind == ARG_KIND_ARGV || arg.arg_kind == ARG_KIND_ENVIRON {
has_arr[rf as usize] = true;
} else if arg.arg_kind == ARG_KIND_GLOBAL || arg.arg_kind == ARG_KIND_LOCAL {
let an: u64 = if arg.arg_kind == ARG_KIND_GLOBAL {
arg.slot as u64
} else {
base + arg.slot as u64
};
let ra: u64 = uf_find(&mut parent, an);
if ra != rf {
if has_arr[ra as usize] {
has_arr[rf as usize] = true;
}
parent[ra as usize] = rf;
}
}
}
}
}
let mut may: Vec<bool> = Vec::with_capacity(total as usize);
for i in 0..total {
may.push(has_arr[uf_find(&mut parent, i) as usize]);
}
ctx.sym_local_off = local_off;
ctx.sym_may_be_arr = may;
}

pub(crate) fn pass2b_snapshot_scalar_args_func(ctx: &mut OptCtx, fi: u64) {
if !ctx.funcs[fi as usize].active {
return;
}
let mut drop_v: Vec<u32> = Vec::new();
let mut peek_v: Vec<u32> = Vec::new();
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if !matches!(ins.kind, IrKind::CallFn) {
continue;
}
let cfi: u64 = FN_USER_BASE as u64 + ins.a as u64;
let callee_np: u64 = ctx.funcs[cfi as usize].n_params as u64;
let mid: u64 = ins.b as u64;
let argc: u64 = ctx.call_metas[mid as usize].args.len() as u64;
for k in 0..argc {
let ca: IrCallArg = ctx.call_metas[mid as usize].args[k as usize];
if ca.snap == OPT_U32_SENTINEL {
continue;
}
if !(ca.arg_kind == ARG_KIND_GLOBAL || ca.arg_kind == ARG_KIND_LOCAL) {
continue;
}
let is_global: bool = ca.arg_kind == ARG_KIND_GLOBAL;
let kind: SymKind = if is_global {
ctx.global_kinds[ca.slot as u64 as usize]
} else {
ctx.funcs[fi as usize].local_kinds[ca.slot as u64 as usize]
};
// Globals split statically into scalar vs array storage and cannot promote at runtime,
// so eager `LdG` snapshots never commit an uncommitted array root. Unconverged locals
// that may reach an array keep `ARG_KIND_LOCAL` and use a non-committing `OPT_LDL_PEEK`
// snapshot when a later argument runs and the callee actually binds the parameter.
let may_be_arr: bool = !is_global && !ctx.sym_may_be_arr.is_empty() && ctx.sym_may_be_arr[(ctx.sym_local_off[fi as usize] + ca.slot as u64) as usize];
if matches!(kind, SymKind::Scalar) && !may_be_arr {
ctx.call_metas[mid as usize].args[k as usize].arg_kind = ARG_KIND_VREG;
ctx.call_metas[mid as usize].args[k as usize].slot = ca.snap;
ctx.call_metas[mid as usize].args[k as usize].snap = OPT_U32_SENTINEL;
} else if matches!(kind, SymKind::Scalar) && k + 1 < argc && k < callee_np {
peek_v.push(ca.snap);
} else {
drop_v.push(ca.snap);
ctx.call_metas[mid as usize].args[k as usize].snap = OPT_U32_SENTINEL;
}
}
}
if !peek_v.is_empty() {
let mut peek_mask: Vec<bool> = vec![false; ctx.funcs[fi as usize].n_v as u64 as usize];
for j in 0..peek_v.len() as u64 {
peek_mask[peek_v[j as usize] as u64 as usize] = true;
}
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::LdL) && ins.flags == BANK_V && peek_mask[ins.dst as u64 as usize] {
ctx.funcs[fi as usize].insts[i as usize].flags = BANK_V | OPT_LDL_PEEK;
}
}
}
if !drop_v.is_empty() {
let mut drop_mask: Vec<bool> = vec![false; ctx.funcs[fi as usize].n_v as u64 as usize];
for j in 0..drop_v.len() as u64 {
drop_mask[drop_v[j as usize] as u64 as usize] = true;
}
let mut out: Vec<IrInst> = Vec::new();
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
let drop: bool = (matches!(ins.kind, IrKind::LdL) || matches!(ins.kind, IrKind::LdG)) && ins.flags == BANK_V && drop_mask[ins.dst as u64 as usize];
if !drop {
out.push(ins);
}
}
ctx.funcs[fi as usize].insts = out;
}
}

pub(crate) fn pass2b_snapshot_scalar_args(ctx: &mut OptCtx) {
for fi in 0..ctx.funcs.len() as u64 {
pass2b_snapshot_scalar_args_func(ctx, fi);
}
}
