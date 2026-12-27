//! `apps/bawk2/opt/unbox.blood`.
use crate::*;

pub(crate) fn opt_block_inst_globals(ctx: &OptCtx, ins: IrInst, blocked: &mut Vec<bool>, has_argv_getline: &mut bool) {
match ins.kind {
IrKind::CallFn => {
let mid: u64 = ins.b as u64;
for k in 0..ctx.call_metas[mid as usize].args.len() as u64 {
let ca: IrCallArg = ctx.call_metas[mid as usize].args[k as usize];
if ca.arg_kind == ARG_KIND_GLOBAL {
blocked[ca.slot as u64 as usize] = true;
}
}
},
IrKind::SubOp => {
let sm: IrSubMeta = ctx.sub_metas[ins.a as u64 as usize];
if sm.tgt_kind == TGT_GLOBAL_V {
blocked[sm.tgt_slot as u64 as usize] = true;
}
},
IrKind::Getline => {
let gm: IrGetlineMeta = ctx.getline_metas[ins.a as u64 as usize];
if gm.tgt_kind == TGT_GLOBAL_V {
blocked[gm.tgt_slot as u64 as usize] = true;
}
if matches!(gm.mode, GetlineMode::Plain) || matches!(gm.mode, GetlineMode::IntoVar) {
*has_argv_getline = true;
}
},
IrKind::ArrLen => {
if (ins.flags & 3) == ARR_KIND_GLOBAL {
blocked[ins.a as u64 as usize] = true;
}
},
_ => {},
}
}

/// Promotes scalar globals that are strictly written once in `fi`'s entry straight-line block
/// before any read, branch, call, or exit — and never referenced in any other function (except
/// the mutually exclusive `sibling_fi`) — into a fresh record-local `v_reg`.
pub(crate) fn promote_record_locals_func(ctx: &mut OptCtx, fi: u64, sibling_fi: u64) {
let ng: u64 = ctx.global_names.len() as u64;
let n: u64 = ctx.funcs[fi as usize].insts.len() as u64;
if ng == 0 || n == 0 {
return;
}
let mut blocked: Vec<bool> = vec![false; ng as usize];
for g in 0..ng {
if !matches!(ctx.global_kinds[g as usize], SymKind::Scalar) {
blocked[g as usize] = true;
}
}
// Exclude globals read/aliased/mutated by any other function (BEGIN, END, or user funcs).
let mut has_argv_getline: bool = false;
for ofi in 0..ctx.funcs.len() as u64 {
if ofi == fi || ofi == sibling_fi {
continue;
}
if !ctx.funcs[ofi as usize].active && ofi < FN_USER_BASE as u64 {
continue;
}
for i in 0..ctx.funcs[ofi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[ofi as usize].insts[i as usize];
match ins.kind {
IrKind::LdG => {
blocked[ins.a as u64 as usize] = true;
},
IrKind::StG => {
blocked[ins.dst as u64 as usize] = true;
},
_ => opt_block_inst_globals(ctx, ins, &mut blocked, &mut has_argv_getline),
}
}
}
// Compute loop spans inside `fi` so we do not block `NumLoopPlan` on loop-invariant globals.
let mut lbl_pos: Vec<u64> = vec![0; ctx.funcs[fi as usize].n_labels as u64 as usize];
for i in 0..n {
if matches!(ctx.funcs[fi as usize].insts[i as usize].kind, IrKind::Label) {
lbl_pos[ctx.funcs[fi as usize].insts[i as usize].dst as u64 as usize] = i;
}
}
let mut in_loop: Vec<bool> = vec![false; n as usize];
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::Jmp) || matches!(ins.kind, IrKind::JmpTrue) || matches!(ins.kind, IrKind::JmpFalse) {
let hp: u64 = lbl_pos[ins.a as u64 as usize];
if hp < i {
for k in hp..(i + 1) {
in_loop[k as usize] = true;
}
}
}
}
let mut stg_cnt: Vec<u32> = vec![0; ng as usize];
let mut ldg_cnt: Vec<u32> = vec![0; ng as usize];
let mut wrote_entry: Vec<bool> = vec![false; ng as usize];
let mut in_entry: bool = true;
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if in_entry && (inst_is_barrier(ins) || matches!(ins.kind, IrKind::CallFn)) {
in_entry = false;
}
match ins.kind {
IrKind::LdG => {
let g: u64 = ins.a as u64;
ldg_cnt[g as usize] = ldg_cnt[g as usize] + 1;
if in_entry && !wrote_entry[g as usize] {
blocked[g as usize] = true;
}
if in_loop[i as usize] {
blocked[g as usize] = true;
}
},
IrKind::StG => {
let g: u64 = ins.dst as u64;
if ins.flags != BANK_V {
blocked[g as usize] = true;
}
stg_cnt[g as usize] = stg_cnt[g as usize] + 1;
if in_entry && !blocked[g as usize] {
wrote_entry[g as usize] = true;
}
},
_ => opt_block_inst_globals(ctx, ins, &mut blocked, &mut has_argv_getline),
}
}
if has_argv_getline {
if opt_prog_mutates_argv(ctx) {
return;
}
for g in 0..ng {
if opt_is_cli_var(ctx, &ctx.global_names[g as usize]) {
blocked[g as usize] = true;
}
}
}
let mut promo_reg: Vec<u32> = vec![OPT_U32_SENTINEL; ng as usize];
let mut any: bool = false;
for g in 0..ng {
if !blocked[g as usize] && wrote_entry[g as usize] && stg_cnt[g as usize] == 1 && ldg_cnt[g as usize] > 0 {
promo_reg[g as usize] = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_ANY });
any = true;
}
}
if !any {
return;
}
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::StG) && promo_reg[ins.dst as u64 as usize] != OPT_U32_SENTINEL {
ctx.funcs[fi as usize].insts[i as usize] = mk_ir(IrKind::MovV, 0, promo_reg[ins.dst as u64 as usize], ins.a, 0, ins.line);
} else if matches!(ins.kind, IrKind::LdG) && promo_reg[ins.a as u64 as usize] != OPT_U32_SENTINEL {
ctx.funcs[fi as usize].insts[i as usize] = mk_ir(IrKind::MovV, 0, ins.dst, promo_reg[ins.a as u64 as usize], 0, ins.line);
}
}
}

pub(crate) fn opt_is_cli_var(ctx: &OptCtx, name: &str) -> bool {
for c in 0..ctx.cli_vars.len() as u64 {
if ctx.cli_vars[c as usize] == *name {
return true;
}
}
false
}

pub(crate) fn opt_prog_mutates_argv(ctx: &OptCtx) -> bool {
for fi in 0..ctx.funcs.len() as u64 {
if !ctx.funcs[fi as usize].active {
continue;
}
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
match ins.kind {
IrKind::ArrSt | IrKind::ArrAdd | IrKind::ArrDel | IrKind::ArrDelAll => {
if (ins.flags & 3) == ARR_KIND_ARGV {
return true;
}
},
IrKind::CallBuiltin => {
if ins.flags == BuiltinFn::Split.bytecode_tag() && (ins.b & 3) as u8 == ARR_KIND_ARGV {
return true;
}
},
IrKind::SubOp => {
let sm: IrSubMeta = ctx.sub_metas[ins.a as u64 as usize];
if sm.tgt_kind == TGT_ARR_ELEM && sm.arr_kind == ARR_KIND_ARGV {
return true;
}
},
IrKind::Getline => {
let gm: IrGetlineMeta = ctx.getline_metas[ins.a as u64 as usize];
if gm.tgt_kind == TGT_ARR_ELEM && gm.arr_kind == ARR_KIND_ARGV {
return true;
}
},
IrKind::CallFn => {
let mid: u64 = ins.b as u64;
for k in 0..ctx.call_metas[mid as usize].args.len() as u64 {
if ctx.call_metas[mid as usize].args[k as usize].arg_kind == ARG_KIND_ARGV {
return true;
}
}
},
_ => {},
}
}
}
false
}

/// Unboxes proven-numeric scalar globals into `vm.g_f` (`BANK_F`), excluding any global touched
/// by CLI `-v` / `ARGV` `var=val` (or any global when `ARGV` can be mutated), `SubOp`, `Getline`,
/// `CallFn` unresolved args, arrays, or `for-in` targets. Preserves exact `Uninit` (`""`) on
/// non-numeric reads via per-slot `g_f_init` (`flags & 0x20u8`) whenever not definitely written
/// in `BEGIN`'s straight-line entry block.
pub(crate) fn opt_compute_num_uninit(f: &IrFunc, eligible: &Vec<bool>) -> Vec<bool> {
opt_vreg_lfp(f, VregLfpMode::NumUninit, eligible)
}

#[derive(Debug)]
pub(crate) struct UnboxFuncInfo {
pub touched: bool,
pub uv: Vec<u32>,
pub def_cnt_v: Vec<u32>,
pub v_nu: Vec<bool>,
pub num_uses_v: Vec<u32>,
pub sole_use_idx: Vec<u64>,
}

#[inline]
pub(crate) fn opt_vfrom_get(tbl: &Vec<u32>, t_gen: &Vec<u64>, t_blk: &Vec<u64>, r_gen: &Vec<u64>, blk_gen: u64, v: u64) -> u32 {
if t_blk[v as usize] != blk_gen {
return OPT_U32_SENTINEL;
}
let r: u32 = tbl[v as usize];
if r == OPT_U32_SENTINEL {
return OPT_U32_SENTINEL;
}
let ru: u64 = r as u64;
if ru < r_gen.len() as u64 && r_gen[ru as usize] == t_gen[v as usize] {
r
} else {
OPT_U32_SENTINEL
}
}

#[inline]
pub(crate) fn opt_vfrom_set(tbl: &mut Vec<u32>, t_gen: &mut Vec<u64>, t_blk: &mut Vec<u64>, r_gen: &mut Vec<u64>, blk_gen: u64, v: u64, r: u32) {
let ru: u64 = r as u64;
while (r_gen.len() as u64) <= ru {
r_gen.push(1);
}
tbl[v as usize] = r;
t_gen[v as usize] = r_gen[ru as usize];
t_blk[v as usize] = blk_gen;
}

#[inline]
pub(crate) fn opt_vfrom_kill(r_gen: &mut Vec<u64>, r: u32) {
let ru: u64 = r as u64;
if ru < r_gen.len() as u64 {
r_gen[ru as usize] = r_gen[ru as usize] + 1;
}
}

pub(crate) fn pass8d_unbox_globals(ctx: &mut OptCtx) -> Result<(), CompileError> {
let ng: u64 = ctx.global_names.len() as u64;
if ng == 0 || opt_prog_mutates_argv(ctx) {
return Ok(());
}
let mut eligible: Vec<bool> = vec![false; ng as usize];
if ctx.cli_vars.is_empty() {
for g in 0..ng {
if matches!(ctx.global_kinds[g as usize], SymKind::Scalar) {
eligible[g as usize] = true;
}
}
} else {
let mut cli_map: Map<Str, u32> = rt::Map::<Str, u32>::with_capacity(ctx.cli_vars.len() as u64);
for c in 0..ctx.cli_vars.len() as u64 {
let _ = cli_map.put(ctx.cli_vars[c as usize].clone(), 0);
}
for g in 0..ng {
if !matches!(ctx.global_kinds[g as usize], SymKind::Scalar) {
continue;
}
if !cli_map.contains_str(&ctx.global_names[g as usize]) {
eligible[g as usize] = true;
}
}
}
let mut has_stg: Vec<bool> = vec![false; ng as usize];
for fi in 0..ctx.funcs.len() as u64 {
if !ctx.funcs[fi as usize].active {
continue;
}
let n: u64 = ctx.funcs[fi as usize].insts.len() as u64;
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
match ins.kind {
IrKind::CallFn => {
let mid: u64 = ins.b as u64;
for k in 0..ctx.call_metas[mid as usize].args.len() as u64 {
let ca: IrCallArg = ctx.call_metas[mid as usize].args[k as usize];
if ca.arg_kind == ARG_KIND_GLOBAL {
eligible[ca.slot as u64 as usize] = false;
}
}
},
IrKind::SubOp => {
let sm: IrSubMeta = ctx.sub_metas[ins.a as u64 as usize];
if sm.tgt_kind == TGT_GLOBAL_V {
eligible[sm.tgt_slot as u64 as usize] = false;
}
},
IrKind::Getline => {
let gm: IrGetlineMeta = ctx.getline_metas[ins.a as u64 as usize];
if gm.tgt_kind == TGT_GLOBAL_V {
eligible[gm.tgt_slot as u64 as usize] = false;
}
},
IrKind::ArrLen | IrKind::ForInBeg => {
if (ins.flags & 3) == ARR_KIND_GLOBAL && (ins.a as u64) < ng {
eligible[ins.a as u64 as usize] = false;
}
},
IrKind::ArrDelAll => {
if (ins.flags & 3) == ARR_KIND_GLOBAL && (ins.dst as u64) < ng {
eligible[ins.dst as u64 as usize] = false;
}
},
_ => {},
}
}
// Least fixed point: `v_is_num[v]` iff `v` has at least one def and every def is `I2V`/`F2V`
// or `MovV` from a proven-numeric `v_reg`.
let v_is_num: Vec<bool> = opt_vreg_lfp(&ctx.funcs[fi as usize], VregLfpMode::IsNum, &Vec::new());
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::StG) {
let g: u64 = ins.dst as u64;
has_stg[g as usize] = true;
if ins.flags != BANK_V || !v_is_num[ins.a as u64 as usize] {
eligible[g as usize] = false;
}
} else if matches!(ins.kind, IrKind::LdG) && ins.flags != BANK_V {
eligible[ins.a as u64 as usize] = false;
}
}
}
let mut any_elig: bool = false;
for g in 0..ng {
if eligible[g as usize] && !has_stg[g as usize] {
eligible[g as usize] = false;
}
if eligible[g as usize] {
any_elig = true;
}
}
if !any_elig {
return Ok(());
}
// Check which eligible globals are definitely written in `BEGIN`'s straight-line entry block
// before any read, branch, call, exit, or potentially trapping `DivModF`.
let mut def_init_begin: Vec<bool> = vec![false; ng as usize];
let mut read_before_begin: Vec<bool> = vec![false; ng as usize];
let bfi: u64 = FN_BEGIN as u64;
if ctx.funcs[bfi as usize].active {
for i in 0..ctx.funcs[bfi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[bfi as usize].insts[i as usize];
if inst_is_barrier(ins) || matches!(ins.kind, IrKind::CallFn) || matches!(ins.kind, IrKind::DivModF) {
break;
}
if matches!(ins.kind, IrKind::LdG) {
let g: u64 = ins.a as u64;
if eligible[g as usize] && !def_init_begin[g as usize] {
read_before_begin[g as usize] = true;
}
} else if matches!(ins.kind, IrKind::StG) {
let g: u64 = ins.dst as u64;
if eligible[g as usize] && !read_before_begin[g as usize] {
def_init_begin[g as usize] = true;
}
}
}
}
// Assign `g_f` slots.
for g in 0..ng {
if eligible[g as usize] {
ctx.global_f_slot[g as usize] = ctx.n_global_f;
ctx.n_global_f += 1;
}
}
// Determine whether each promoted global is ever read in a non-numeric context while possibly `Uninit`,
// caching per-function use analysis once for the rewrite pass below.
let mut needs_init_track: Vec<bool> = vec![false; ng as usize];
let mut finfos: Vec<UnboxFuncInfo> = Vec::with_capacity(ctx.funcs.len());
for fi in 0..ctx.funcs.len() as u64 {
let n: u64 = ctx.funcs[fi as usize].insts.len() as u64;
let mut touched: bool = false;
if ctx.funcs[fi as usize].active {
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if (matches!(ins.kind, IrKind::LdG) && eligible[ins.a as u64 as usize]) || (matches!(ins.kind, IrKind::StG) && eligible[ins.dst as u64 as usize]) {
touched = true;
break;
}
}
}
if !touched {
finfos.push(UnboxFuncInfo { touched: false, uv: Vec::new(), def_cnt_v: Vec::new(), v_nu: Vec::new(), num_uses_v: Vec::new(), sole_use_idx: Vec::new() });
continue;
}
let nv: u64 = ctx.funcs[fi as usize].n_v as u64;
let mut ui: Vec<u32> = vec![0; ctx.funcs[fi as usize].n_i as u64 as usize];
let mut uf: Vec<u32> = vec![0; ctx.funcs[fi as usize].n_f as u64 as usize];
let mut uv: Vec<u32> = vec![0; nv as usize];
let mut def_cnt_v: Vec<u32> = vec![0; nv as usize];
let v_nu: Vec<bool> = opt_compute_num_uninit(&ctx.funcs[fi as usize], &eligible);
let mut num_uses_v: Vec<u32> = vec![0; nv as usize];
let mut sole_use_idx: Vec<u64> = vec![n; nv as usize];
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
sub_uses_in_inst(ctx, ins, &mut ui, &mut uf, &mut uv);
let (db, dr) = inst_def_bank_reg(ins);
if db == BANK_V {
def_cnt_v[dr as u64 as usize] = def_cnt_v[dr as u64 as usize] + 1;
}
if matches!(ins.kind, IrKind::ForInNext) {
def_cnt_v[ins.a as u64 as usize] = def_cnt_v[ins.a as u64 as usize] + 1;
}
if matches!(ins.kind, IrKind::V2F) || matches!(ins.kind, IrKind::V2I) {
num_uses_v[ins.a as u64 as usize] = num_uses_v[ins.a as u64 as usize] + 1;
sole_use_idx[ins.a as u64 as usize] = i;
} else if matches!(ins.kind, IrKind::CmpV) && v_nu[ins.a as u64 as usize] && v_nu[ins.b as u64 as usize] {
num_uses_v[ins.a as u64 as usize] = num_uses_v[ins.a as u64 as usize] + 1;
num_uses_v[ins.b as u64 as usize] = num_uses_v[ins.b as u64 as usize] + 1;
}
}
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::LdG) && eligible[ins.a as u64 as usize] && !def_init_begin[ins.a as u64 as usize] {
let d: u64 = ins.dst as u64;
if def_cnt_v[d as usize] != 1 || uv[d as usize] != num_uses_v[d as usize] {
needs_init_track[ins.a as u64 as usize] = true;
}
}
}
finfos.push(UnboxFuncInfo { touched: true, uv, def_cnt_v, v_nu, num_uses_v, sole_use_idx });
}
// Rewrite every active function's `LdG`/`StG` for promoted globals.
for fi in 0..ctx.funcs.len() as u64 {
if !finfos[fi as usize].touched {
continue;
}
let n: u64 = ctx.funcs[fi as usize].insts.len() as u64;
let nv: u64 = ctx.funcs[fi as usize].n_v as u64;
let uv: Vec<u32> = std::mem::take(&mut finfos[fi as usize].uv);
let def_cnt_v: Vec<u32> = std::mem::take(&mut finfos[fi as usize].def_cnt_v);
let v_nu: Vec<bool> = std::mem::take(&mut finfos[fi as usize].v_nu);
let num_uses_v: Vec<u32> = std::mem::take(&mut finfos[fi as usize].num_uses_v);
let sole_use_idx: Vec<u64> = std::mem::take(&mut finfos[fi as usize].sole_use_idx);
// Pre-fuse `LdG g -> d; ...; V2F dst_f, d` in the same basic block when no write/barrier intervenes.
let mut fused_v2f_idx: Vec<bool> = vec![false; n as usize];
let mut fused_v2f_g: Vec<u32> = vec![0; n as usize];
let mut skip_ldg: Vec<bool> = vec![false; n as usize];
let mut next_barrier: u64 = n;
let mut next_stg: Vec<u64> = vec![n; ng as usize];
let mut scan_i: u64 = n;
while scan_i > 0 {
scan_i -= 1;
let ins: IrInst = ctx.funcs[fi as usize].insts[scan_i as usize];
if matches!(ins.kind, IrKind::LdG) && eligible[ins.a as u64 as usize] {
let d: u64 = ins.dst as u64;
if def_cnt_v[d as usize] == 1 && uv[d as usize] == 1 && num_uses_v[d as usize] == 1 {
let u_idx: u64 = sole_use_idx[d as usize];
if u_idx > scan_i && u_idx < n && matches!(ctx.funcs[fi as usize].insts[u_idx as usize].kind, IrKind::V2F) {
if next_barrier >= u_idx && next_stg[ins.a as u64 as usize] >= u_idx {
skip_ldg[scan_i as usize] = true;
fused_v2f_idx[u_idx as usize] = true;
fused_v2f_g[u_idx as usize] = ins.a;
}
}
}
}
if inst_is_barrier(ins) || matches!(ins.kind, IrKind::CallFn) {
next_barrier = scan_i;
}
if matches!(ins.kind, IrKind::StG) {
let sg: u64 = ins.dst as u64;
if eligible[sg as usize] {
next_stg[sg as usize] = scan_i;
}
}
}
let mut v_to_f_load: Vec<u32> = vec![OPT_U32_SENTINEL; nv as usize];
let mut v_from_f: Vec<u32> = vec![OPT_U32_SENTINEL; nv as usize];
let mut v_from_f_gen: Vec<u64> = vec![0; nv as usize];
let mut v_from_f_blk: Vec<u64> = vec![0; nv as usize];
let mut v_from_i: Vec<u32> = vec![OPT_U32_SENTINEL; nv as usize];
let mut v_from_i_gen: Vec<u64> = vec![0; nv as usize];
let mut v_from_i_blk: Vec<u64> = vec![0; nv as usize];
let mut f_gen: Vec<u64> = vec![1; ctx.funcs[fi as usize].n_f as u64 as usize];
let mut i_gen: Vec<u64> = vec![1; ctx.funcs[fi as usize].n_i as u64 as usize];
let mut blk_gen: u64 = 1;
let mut v_def_out: Vec<u64> = vec![0; nv as usize];
let mut uv_rem: Vec<u32> = vec![0; nv as usize];
for v in 0..nv {
uv_rem[v as usize] = uv[v as usize];
}
let mut out: Vec<IrInst> = Vec::with_capacity(n as usize);
for i in 0..n {
if skip_ldg[i as usize] {
continue;
}
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if fused_v2f_idx[i as usize] {
out.push(mk_ir(IrKind::LdG, BANK_F, ins.dst, fused_v2f_g[i as usize], 0, ins.line));
opt_vfrom_kill(&mut f_gen, ins.dst);
continue;
}
if matches!(ins.kind, IrKind::Label) {
blk_gen += 1;
out.push(ins);
continue;
}
if matches!(ins.kind, IrKind::LdG) && eligible[ins.a as u64 as usize] {
let d: u64 = ins.dst as u64;
let g: u64 = ins.a as u64;
if def_cnt_v[d as usize] == 1 && uv[d as usize] == num_uses_v[d as usize] {
if uv[d as usize] > 0 {
let tf: u32 = fresh_f(&mut ctx.funcs[fi as usize], false);
v_to_f_load[d as usize] = tf;
out.push(mk_ir(IrKind::LdG, BANK_F, tf, ins.a, 0, ins.line));
}
} else if needs_init_track[g as usize] {
v_from_f[d as usize] = OPT_U32_SENTINEL;
v_from_i[d as usize] = OPT_U32_SENTINEL;
out.push(mk_ir(IrKind::LdG, BANK_F | 0x20, ins.dst, ins.a, 0, ins.line));
} else {
let tf: u32 = fresh_f(&mut ctx.funcs[fi as usize], false);
out.push(mk_ir(IrKind::LdG, BANK_F, tf, ins.a, 0, ins.line));
opt_vfrom_set(&mut v_from_f, &mut v_from_f_gen, &mut v_from_f_blk, &mut f_gen, blk_gen, d, tf);
v_from_i[d as usize] = OPT_U32_SENTINEL;
v_def_out[d as usize] = out.len() as u64;
out.push(mk_ir(IrKind::F2V, 0, ins.dst, tf, 0, ins.line));
}
continue;
}
if matches!(ins.kind, IrKind::V2F) {
let au: u64 = ins.a as u64;
if v_to_f_load[au as usize] != OPT_U32_SENTINEL {
out.push(mk_ir(IrKind::MovF, 0, ins.dst, v_to_f_load[au as usize], 0, ins.line));
opt_vfrom_kill(&mut f_gen, ins.dst);
continue;
}
let ff_au: u32 = opt_vfrom_get(&v_from_f, &v_from_f_gen, &v_from_f_blk, &f_gen, blk_gen, au);
if ff_au != OPT_U32_SENTINEL {
out.push(mk_ir(IrKind::MovF, 0, ins.dst, ff_au, 0, ins.line));
opt_vfrom_kill(&mut f_gen, ins.dst);
continue;
}
let fi_au: u32 = opt_vfrom_get(&v_from_i, &v_from_i_gen, &v_from_i_blk, &i_gen, blk_gen, au);
if fi_au != OPT_U32_SENTINEL {
out.push(mk_ir(IrKind::I2F, 0, ins.dst, fi_au, 0, ins.line));
opt_vfrom_kill(&mut f_gen, ins.dst);
continue;
}
}
if matches!(ins.kind, IrKind::V2I) {
let au: u64 = ins.a as u64;
let tf: u32 = if v_to_f_load[au as usize] != OPT_U32_SENTINEL {
v_to_f_load[au as usize]
} else {
opt_vfrom_get(&v_from_f, &v_from_f_gen, &v_from_f_blk, &f_gen, blk_gen, au)
};
if tf != OPT_U32_SENTINEL {
if ins.flags == 0 {
out.push(mk_ir(IrKind::F2I, 0, ins.dst, tf, 0, ins.line));
} else {
let zc: u32 = add_f_const(ctx, 0.0, ins.line)?;
let zf: u32 = fresh_f(&mut ctx.funcs[fi as usize], true);
out.push(mk_ir(IrKind::ConstF, 0, zf, zc, 0, ins.line));
out.push(mk_ir(IrKind::CmpF, RelOp::Ne.bytecode_tag(), ins.dst, tf, zf, ins.line));
}
opt_vfrom_kill(&mut i_gen, ins.dst);
continue;
}
}
if matches!(ins.kind, IrKind::CmpV) && v_nu[ins.a as u64 as usize] && v_nu[ins.b as u64 as usize] {
let au: u64 = ins.a as u64;
let bu: u64 = ins.b as u64;
let ff_au: u32 = opt_vfrom_get(&v_from_f, &v_from_f_gen, &v_from_f_blk, &f_gen, blk_gen, au);
let ff_bu: u32 = opt_vfrom_get(&v_from_f, &v_from_f_gen, &v_from_f_blk, &f_gen, blk_gen, bu);
let fi_au: u32 = opt_vfrom_get(&v_from_i, &v_from_i_gen, &v_from_i_blk, &i_gen, blk_gen, au);
let fi_bu: u32 = opt_vfrom_get(&v_from_i, &v_from_i_gen, &v_from_i_blk, &i_gen, blk_gen, bu);
let has_unboxed: bool = v_to_f_load[au as usize] != OPT_U32_SENTINEL || v_to_f_load[bu as usize] != OPT_U32_SENTINEL || ff_au != OPT_U32_SENTINEL || ff_bu != OPT_U32_SENTINEL || fi_au != OPT_U32_SENTINEL || fi_bu != OPT_U32_SENTINEL;
if has_unboxed {
let fa: u32 = if v_to_f_load[au as usize] != OPT_U32_SENTINEL {
v_to_f_load[au as usize]
} else if ff_au != OPT_U32_SENTINEL {
ff_au
} else if fi_au != OPT_U32_SENTINEL {
let nf_r: u32 = fresh_f(&mut ctx.funcs[fi as usize], true);
out.push(mk_ir(IrKind::I2F, 0, nf_r, fi_au, 0, ins.line));
nf_r
} else {
let nf_r: u32 = fresh_f(&mut ctx.funcs[fi as usize], true);
out.push(mk_ir(IrKind::V2F, 0, nf_r, ins.a, 0, ins.line));
nf_r
};
let fb: u32 = if bu == au {
fa
} else if v_to_f_load[bu as usize] != OPT_U32_SENTINEL {
v_to_f_load[bu as usize]
} else if ff_bu != OPT_U32_SENTINEL {
ff_bu
} else if fi_bu != OPT_U32_SENTINEL {
let nf_r: u32 = fresh_f(&mut ctx.funcs[fi as usize], true);
out.push(mk_ir(IrKind::I2F, 0, nf_r, fi_bu, 0, ins.line));
nf_r
} else {
let nf_r: u32 = fresh_f(&mut ctx.funcs[fi as usize], true);
out.push(mk_ir(IrKind::V2F, 0, nf_r, ins.b, 0, ins.line));
nf_r
};
out.push(mk_ir(IrKind::CmpF, ins.flags, ins.dst, fa, fb, ins.line));
opt_vfrom_kill(&mut i_gen, ins.dst);
continue;
}
}
if matches!(ins.kind, IrKind::StG) && eligible[ins.dst as u64 as usize] {
let g: u64 = ins.dst as u64;
let a: u64 = ins.a as u64;
let sfl: u8 = BANK_F | (if needs_init_track[g as usize] {
0x20
} else {
0
});
let sf: u32 = opt_vfrom_get(&v_from_f, &v_from_f_gen, &v_from_f_blk, &f_gen, blk_gen, a);
if sf != OPT_U32_SENTINEL {
out.push(mk_ir(IrKind::StG, sfl, ins.dst, sf, 0, ins.line));
if uv_rem[a as usize] > 0 {
uv_rem[a as usize] = uv_rem[a as usize] - 1;
}
if uv_rem[a as usize] == 0 && def_cnt_v[a as usize] == 1 {
out[v_def_out[a as usize] as usize] = mk_ir(IrKind::Nop, 0, 0, 0, 0, 0);
}
} else {
let si: u32 = opt_vfrom_get(&v_from_i, &v_from_i_gen, &v_from_i_blk, &i_gen, blk_gen, a);
if si != OPT_U32_SENTINEL {
let tf: u32 = fresh_f(&mut ctx.funcs[fi as usize], true);
out.push(mk_ir(IrKind::I2F, 0, tf, si, 0, ins.line));
out.push(mk_ir(IrKind::StG, sfl, ins.dst, tf, 0, ins.line));
if uv_rem[a as usize] > 0 {
uv_rem[a as usize] = uv_rem[a as usize] - 1;
}
if uv_rem[a as usize] == 0 && def_cnt_v[a as usize] == 1 {
out[v_def_out[a as usize] as usize] = mk_ir(IrKind::Nop, 0, 0, 0, 0, 0);
}
} else {
let tf: u32 = fresh_f(&mut ctx.funcs[fi as usize], false);
out.push(mk_ir(IrKind::V2F, 0, tf, ins.a, 0, ins.line));
out.push(mk_ir(IrKind::StG, sfl, ins.dst, tf, 0, ins.line));
}
}
continue;
}
let (db, dr) = inst_def_bank_reg(ins);
if db == BANK_F {
opt_vfrom_kill(&mut f_gen, dr);
} else if db == BANK_I {
opt_vfrom_kill(&mut i_gen, dr);
} else if db == BANK_V {
let du: u64 = dr as u64;
v_from_f[du as usize] = OPT_U32_SENTINEL;
v_from_i[du as usize] = OPT_U32_SENTINEL;
if matches!(ins.kind, IrKind::F2V) {
opt_vfrom_set(&mut v_from_f, &mut v_from_f_gen, &mut v_from_f_blk, &mut f_gen, blk_gen, du, ins.a);
v_def_out[du as usize] = out.len() as u64;
} else if matches!(ins.kind, IrKind::I2V) {
opt_vfrom_set(&mut v_from_i, &mut v_from_i_gen, &mut v_from_i_blk, &mut i_gen, blk_gen, du, ins.a);
v_def_out[du as usize] = out.len() as u64;
}
}
if matches!(ins.kind, IrKind::ForInNext) {
v_from_f[ins.a as u64 as usize] = OPT_U32_SENTINEL;
v_from_i[ins.a as u64 as usize] = OPT_U32_SENTINEL;
}
if matches!(ins.kind, IrKind::EnterNumLoop) {
let pidx: u64 = ins.dst as u64;
for k in 0..ctx.num_loops[pidx as usize].map_i.len() as u64 {
let (_, fr) = ctx.num_loops[pidx as usize].map_i[k as usize];
opt_vfrom_kill(&mut f_gen, fr);
}
for k in 0..ctx.num_loops[pidx as usize].map_f.len() as u64 {
let (_, fr) = ctx.num_loops[pidx as usize].map_f[k as usize];
opt_vfrom_kill(&mut f_gen, fr);
}
}
out.push(ins);
}
ctx.funcs[fi as usize].insts = out;
}
Ok(())
}
