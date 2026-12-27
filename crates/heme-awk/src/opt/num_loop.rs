//! `apps/bawk2/opt/num_loop.blood`.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NumVarRef {
pub is_local: bool,
pub slot: u32,
pub parent_freg: u32,
pub written: bool,
pub is_wflag: bool,
pub def_init: bool,
pub needs_wb: bool,
pub wflag_idx: u32,
}

pub(crate) fn find_or_add_num_var(vars: &mut Vec<NumVarRef>, is_local: bool, slot: u32, written: bool) -> u64 {
for i in 0..vars.len() as u64 {
if !vars[i as usize].is_wflag && vars[i as usize].is_local == is_local && vars[i as usize].slot == slot {
if written {
vars[i as usize].written = true;
}
return i;
}
}
let idx: u64 = vars.len() as u64;
vars.push(NumVarRef { is_local, slot, parent_freg: 0, written, is_wflag: false, def_init: false, needs_wb: false, wflag_idx: OPT_U32_SENTINEL });
idx
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum VregLfpMode {
IsInit,
NumUninit,
IsNum,
}

pub(crate) fn opt_vreg_lfp(f: &IrFunc, mode: VregLfpMode, eligible: &Vec<bool>) -> Vec<bool> {
let n: u64 = f.insts.len() as u64;
let nv: u64 = f.n_v as u64;
let mut has_def: Vec<bool> = vec![false; nv as usize];
let mut bad: Vec<bool> = vec![false; nv as usize];
let mut has_mov: Vec<bool> = vec![false; nv as usize];
for i in 0..n {
let ins: IrInst = f.insts[i as usize];
match ins.kind {
IrKind::I2V | IrKind::F2V => {
has_def[ins.dst as u64 as usize] = true;
},
IrKind::ConstS | IrKind::ToStr | IrKind::ConcatAppend | IrKind::ConcatTake => {
let d: u64 = ins.dst as u64;
has_def[d as usize] = true;
if !matches!(mode, VregLfpMode::IsInit) {
bad[d as usize] = true;
}
},
IrKind::ConstU => {
let d: u64 = ins.dst as u64;
has_def[d as usize] = true;
if !matches!(mode, VregLfpMode::NumUninit) {
bad[d as usize] = true;
}
},
IrKind::LdG => if matches!(mode, VregLfpMode::NumUninit) {
let d: u64 = ins.dst as u64;
has_def[d as usize] = true;
if !eligible[ins.a as u64 as usize] {
bad[d as usize] = true;
}
} else {
let (db, dr) = inst_def_bank_reg(ins);
if db == BANK_V {
has_def[dr as u64 as usize] = true;
bad[dr as u64 as usize] = true;
}
},
IrKind::MovV => {
let d: u64 = ins.dst as u64;
has_def[d as usize] = true;
has_mov[d as usize] = true;
},
IrKind::ForInNext => {
let a: u64 = ins.a as u64;
has_def[a as usize] = true;
if !matches!(mode, VregLfpMode::IsInit) {
bad[a as usize] = true;
}
},
IrKind::PinV => if matches!(mode, VregLfpMode::IsInit) {
let d: u64 = ins.dst as u64;
has_def[d as usize] = true;
bad[d as usize] = true;
},
_ => {
let (db, dr) = inst_def_bank_reg(ins);
if db == BANK_V {
has_def[dr as u64 as usize] = true;
bad[dr as u64 as usize] = true;
}
},
}
}
let mut ok: Vec<bool> = vec![false; nv as usize];
for v in 0..nv {
if has_def[v as usize] && !bad[v as usize] && !has_mov[v as usize] {
ok[v as usize] = true;
}
}
let mut all_ok: Vec<bool> = vec![true; nv as usize];
let mut ch: bool = true;
while ch {
ch = false;
for v in 0..nv {
all_ok[v as usize] = true;
}
for i in 0..n {
let ins: IrInst = f.insts[i as usize];
if matches!(ins.kind, IrKind::MovV) && !ok[ins.a as u64 as usize] {
all_ok[ins.dst as u64 as usize] = false;
}
}
for v in 0..nv {
if !ok[v as usize] && has_def[v as usize] && !bad[v as usize] && all_ok[v as usize] {
ok[v as usize] = true;
ch = true;
}
}
}
ok
}

/// Least-fixed-point check: `v_init[v]` is true iff `v` has at least one def in `fi`, every
/// non-`MovV` def produces a guaranteed non-`Uninit` value, and every `MovV` def reads from a
/// `v_init` register (avoids relying on `pass5` `MovV` narrowing over `AWK_TY_ANY`).
pub(crate) fn opt_nl_v_is_init(ctx: &OptCtx, fi: u64) -> Vec<bool> {
opt_vreg_lfp(&ctx.funcs[fi as usize], VregLfpMode::IsInit, &Vec::new())
}

pub(crate) fn opt_nl_stg_is_init(v_init: &Vec<bool>, ins: IrInst) -> bool {
matches!(ins.kind, IrKind::StG) && ins.flags == BANK_V && v_init[ins.a as u64 as usize]
}

pub(crate) fn is_pure_num_type(t: AwkType) -> bool {
t.bits != AWK_TY_EMPTY && (t.bits & (AWK_TY_STR | AWK_TY_STRNUM | AWK_TY_RECSPAN)) == 0
}

pub(crate) fn opt_vec_contains_u32(v: &Vec<u32>, x: u32) -> bool {
for i in 0..v.len() as u64 {
if v[i as usize] == x {
return true;
}
}
false
}

pub(crate) fn opt_nl_rew_u32(r: u32, copy_of: &Vec<u32>) -> u32 {
let mut cur: u32 = r;
let mut steps: u32 = 0;
while steps < 32 {
let nxt: u32 = copy_of[cur as u64 as usize];
if nxt == OPT_U32_SENTINEL {
break;
}
cur = nxt;
steps += 1;
}
cur
}

pub(crate) fn opt_nl_count_defs_uses(ops_k: &Vec<u8>, ops_d: &Vec<u32>, ops_a: &Vec<u32>, ops_b: &Vec<u32>, defs: &mut Vec<u32>, uses: &mut Vec<u32>) {
for s in 0..defs.len() as u64 {
defs[s as usize] = 0;
uses[s as usize] = 0;
}
for i in 0..ops_k.len() as u64 {
let k: u8 = ops_k[i as usize];
if k == 255 || k == 0 || k == 9 {
continue;
}
if k >= 1 && k <= 5 || k == 8 {
defs[ops_d[i as usize] as u64 as usize] = defs[ops_d[i as usize] as u64 as usize] + 1;
uses[ops_a[i as usize] as u64 as usize] = uses[ops_a[i as usize] as u64 as usize] + 1;
uses[ops_b[i as usize] as u64 as usize] = uses[ops_b[i as usize] as u64 as usize] + 1;
} else if k == 6 || k == 7 {
defs[ops_d[i as usize] as u64 as usize] = defs[ops_d[i as usize] as u64 as usize] + 1;
uses[ops_a[i as usize] as u64 as usize] = uses[ops_a[i as usize] as u64 as usize] + 1;
} else if k == 10 || k == 11 {
uses[ops_d[i as usize] as u64 as usize] = uses[ops_d[i as usize] as u64 as usize] + 1;
} else if k == 12 {
uses[ops_a[i as usize] as u64 as usize] = uses[ops_a[i as usize] as u64 as usize] + 1;
uses[ops_b[i as usize] as u64 as usize] = uses[ops_b[i as usize] as u64 as usize] + 1;
}
}
}

pub(crate) fn opt_nl_next_live(ops_k: &Vec<u8>, from: u64) -> u64 {
let mut j: u64 = from;
while j < ops_k.len() as u64 && ops_k[j as usize] == 255 {
j += 1;
}
j
}

pub(crate) fn opt_nl_prev_live(ops_k: &Vec<u8>, before: u64) -> Option<u64> {
let mut j: u64 = before;
while j > 0 {
j -= 1;
if ops_k[j as usize] != 255 {
return Some(j);
}
}
None
}

pub(crate) fn opt_nl_try_extract_one(ctx: &mut OptCtx, fi: u64, skipped_hdr: &mut Vec<u32>) -> Result<bool, CompileError> {
let n: u64 = ctx.funcs[fi as usize].insts.len() as u64;
if n < 5 {
return Ok(false);
}
let mut n_lbls: u64 = ctx.funcs[fi as usize].n_labels as u64;
let mut lbl_pos: Vec<u64> = vec![0; n_lbls as usize];
for i in 0..n {
if matches!(ctx.funcs[fi as usize].insts[i as usize].kind, IrKind::Label) {
lbl_pos[ctx.funcs[fi as usize].insts[i as usize].dst as u64 as usize] = i;
}
}
// Find shortest-span innermost natural loop not yet in `skipped_hdr`.
let mut cand_h: u64 = 0;
let mut cand_l: u64 = 0;
let mut found: bool = false;
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if !(matches!(ins.kind, IrKind::Jmp) || matches!(ins.kind, IrKind::JmpTrue) || matches!(ins.kind, IrKind::JmpFalse)) {
continue;
}
let hdr_lbl: u32 = ins.a;
if opt_vec_contains_u32(skipped_hdr, hdr_lbl) {
continue;
}
let hp: u64 = lbl_pos[hdr_lbl as u64 as usize];
if hp >= i || (i - hp) > OPT_NUMLOOP_MAX_OPS {
continue;
}
let mut has_inner: bool = false;
for j in (hp + 1)..i {
let ji: IrInst = ctx.funcs[fi as usize].insts[j as usize];
if matches!(ji.kind, IrKind::EnterNumLoop) {
has_inner = true;
break;
}
if (matches!(ji.kind, IrKind::Jmp) || matches!(ji.kind, IrKind::JmpTrue) || matches!(ji.kind, IrKind::JmpFalse)) && lbl_pos[ji.a as u64 as usize] < j {
has_inner = true;
break;
}
}
if has_inner {
continue;
}
if !found || (i - hp) < (cand_l - cand_h) {
cand_h = hp;
cand_l = i;
found = true;
}
}
if !found {
return Ok(false);
}
let hdr_lbl: u32 = ctx.funcs[fi as usize].insts[cand_h as usize].dst;
if cand_l + 1 >= n {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
let exit_ins: IrInst = ctx.funcs[fi as usize].insts[(cand_l + 1) as usize];
if !matches!(exit_ins.kind, IrKind::Label) {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
let exit_lbl: u32 = exit_ins.dst;
// Validate all instructions in [cand_h, cand_l] are pure numeric/scalar-var ops.
let fi_v_init: Vec<bool> = opt_nl_v_is_init(ctx, fi);
let mut vars: Vec<NumVarRef> = Vec::new();
let mut has_div_mod: bool = false;
let mut has_neg_f: bool = false;
let mut has_v2i_bool: bool = false;
let mut inside_reads: Vec<u32> = vec![0; ctx.global_names.len()];
for i in cand_h..(cand_l + 1) {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
match ins.kind {
IrKind::Nop | IrKind::Label | IrKind::ConstI | IrKind::ConstF | IrKind::MovI | IrKind::MovF | IrKind::MovV | IrKind::I2F | IrKind::V2F | IrKind::I2V | IrKind::F2V | IrKind::AddI | IrKind::SubI | IrKind::MulI | IrKind::AddF | IrKind::SubF | IrKind::MulF | IrKind::CmpI | IrKind::CmpF | IrKind::CmpV => {},
IrKind::V2I => {
if ins.flags != 1 {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
has_v2i_bool = true;
},
IrKind::NegF => {
has_neg_f = true;
},
IrKind::DivModF => {
has_div_mod = true;
},
IrKind::LdG => {
let gt: AwkType = ctx.global_ty[ins.a as u64 as usize];
if ins.flags != BANK_V || !is_pure_num_type(gt) || gt.bits == AWK_TY_UNINIT {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
inside_reads[ins.a as u64 as usize] = inside_reads[ins.a as u64 as usize] + 1;
let _ = find_or_add_num_var(&mut vars, false, ins.a, false);
},
IrKind::StG => {
if ins.flags != BANK_V || !is_pure_num_type(ctx.global_ty[ins.dst as u64 as usize]) || !opt_nl_stg_is_init(&fi_v_init, ins) {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
let _ = find_or_add_num_var(&mut vars, false, ins.dst, true);
},
IrKind::Jmp | IrKind::JmpTrue | IrKind::JmpFalse => {
let tp: u64 = lbl_pos[ins.a as u64 as usize];
if (tp < cand_h || tp > cand_l) && ins.a != exit_lbl {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
},
_ => {
skipped_hdr.push(hdr_lbl);
return Ok(true);
},
}
}
if vars.is_empty() || vars.len() > 28 {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
// Ensure no external jump targets the header (skipping the preheader), interior, or
// `exit_lbl` at `cand_l + 1` (bypassing the preheader into exit writebacks), and check
// whether an enclosing backward edge can re-enter this loop.
let mut has_outer_back_edge: bool = false;
for i in 0..n {
if i >= cand_h && i <= cand_l {
continue;
}
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::Jmp) || matches!(ins.kind, IrKind::JmpTrue) || matches!(ins.kind, IrKind::JmpFalse) {
let tp: u64 = lbl_pos[ins.a as u64 as usize];
if (tp >= cand_h && tp <= cand_l + 1) || ins.a == exit_lbl {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
if i > cand_l && tp <= cand_h {
has_outer_back_edge = true;
}
} else if matches!(ins.kind, IrKind::EnterNumLoop) {
let tp: u64 = lbl_pos[ins.a as u64 as usize];
if (tp >= cand_h && tp <= cand_l + 1) || ins.a == exit_lbl {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
}
}
let runs_at_most_once: bool = !has_outer_back_edge && (fi == FN_BEGIN as u64 || fi == FN_END as u64);
// Compute which globals are definitely non-Uninit on entry to `cand_h` so 0-iteration or
// untaken conditional stores never materialize `Uninit` as `0.0`. Disqualify any global
// that any active function can store a possibly-`Uninit` value into (e.g. `x = u`).
let ng: u64 = ctx.global_names.len() as u64;
let mut def_init: Vec<bool> = vec![false; ng as usize];
if fi == FN_MAIN as u64 || fi == FN_MAIN_EXACT as u64 {
let bfi: u64 = FN_BEGIN as u64;
if ctx.funcs[bfi as usize].active {
let b_v_init: Vec<bool> = opt_nl_v_is_init(ctx, bfi);
for i in 0..ctx.funcs[bfi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[bfi as usize].insts[i as usize];
if inst_is_barrier(ins) || matches!(ins.kind, IrKind::CallFn) || matches!(ins.kind, IrKind::DivModF) {
break;
}
if opt_nl_stg_is_init(&b_v_init, ins) {
def_init[ins.dst as u64 as usize] = true;
}
}
}
}
for i in 0..cand_h {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if inst_is_barrier(ins) {
break;
}
if opt_nl_stg_is_init(&fi_v_init, ins) {
def_init[ins.dst as u64 as usize] = true;
}
}
let mut bp: u64 = cand_h;
while bp > 0 {
bp -= 1;
let ins: IrInst = ctx.funcs[fi as usize].insts[bp as usize];
if inst_is_barrier(ins) {
break;
}
if opt_nl_stg_is_init(&fi_v_init, ins) {
def_init[ins.dst as u64 as usize] = true;
}
}
for afi in 0..ctx.funcs.len() as u64 {
if !ctx.funcs[afi as usize].active {
continue;
}
let mut touches_def: bool = false;
let ainsts = &ctx.funcs[afi as usize].insts;
for i in 0..ainsts.len() as u64 {
let ins: IrInst = ainsts[i as usize];
if matches!(ins.kind, IrKind::StG) && def_init[ins.dst as u64 as usize] {
touches_def = true;
break;
}
}
if !touches_def {
continue;
}
if afi == fi {
for i in 0..ainsts.len() as u64 {
let ins: IrInst = ainsts[i as usize];
if matches!(ins.kind, IrKind::StG) && !opt_nl_stg_is_init(&fi_v_init, ins) {
def_init[ins.dst as u64 as usize] = false;
}
}
} else {
let a_v_init: Vec<bool> = opt_nl_v_is_init(ctx, afi);
for i in 0..ainsts.len() as u64 {
let ins: IrInst = ainsts[i as usize];
if matches!(ins.kind, IrKind::StG) && !opt_nl_stg_is_init(&a_v_init, ins) {
def_init[ins.dst as u64 as usize] = false;
}
}
}
}
let mut has_wflag: bool = false;
let n_orig_vars: u64 = vars.len() as u64;
for vi in 0..n_orig_vars {
let g: u64 = vars[vi as usize].slot as u64;
let di: bool = def_init[g as usize];
let ro: bool = ctx.global_reads[g as usize] > inside_reads[g as usize];
let needs_wb: bool = ctx.global_reads[g as usize] > 0 && (ro || !runs_at_most_once);
vars[vi as usize].def_init = di;
vars[vi as usize].needs_wb = needs_wb;
if vars[vi as usize].written && !di && needs_wb {
let wf: u32 = vars.len() as u64 as u32;
vars[vi as usize].wflag_idx = wf;
vars.push(NumVarRef { is_local: false, slot: vars[vi as usize].slot, parent_freg: 0, written: false, is_wflag: true, def_init: true, needs_wb: false, wflag_idx: OPT_U32_SENTINEL });
has_wflag = true;
}
}
if vars.len() > 28 {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
// Collect single-def constant tables from entire function (for hoisted constants).
let ni: u64 = ctx.funcs[fi as usize].n_i as u64;
let nf: u64 = ctx.funcs[fi as usize].n_f as u64;
let nv: u64 = ctx.funcs[fi as usize].n_v as u64;
let mut def_cnt_i: Vec<u32> = vec![0; ni as usize];
let mut def_cnt_f: Vec<u32> = vec![0; nf as usize];
let mut const_i_val: Vec<Option<i64>> = vec![None; ni as usize];
let mut const_f_val: Vec<Option<f64>> = vec![None; nf as usize];
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
let (db, dr) = inst_def_bank_reg(ins);
if db == BANK_I {
def_cnt_i[dr as u64 as usize] = def_cnt_i[dr as u64 as usize] + 1;
if matches!(ins.kind, IrKind::ConstI) {
const_i_val[dr as u64 as usize] = Some(ctx.i_consts[ins.a as u64 as usize]);
}
} else if db == BANK_F {
def_cnt_f[dr as u64 as usize] = def_cnt_f[dr as u64 as usize] + 1;
if matches!(ins.kind, IrKind::ConstF) {
const_f_val[dr as u64 as usize] = Some(ctx.f_consts[ins.a as u64 as usize]);
}
}
}
// Assign virtual scalar slots (up to 256 before copy-prop/coalescing/DCE/compaction).
let max_virt: u64 = 256;
let n_vars: u64 = vars.len() as u64;
let mut slot_is_const: Vec<bool> = Vec::new();
let mut slot_const_f: Vec<f64> = Vec::new();
for _k in 0..n_vars {
slot_is_const.push(false);
slot_const_f.push(0.0);
}
let mut ireg_slot: Vec<u32> = vec![OPT_U32_SENTINEL; ni as usize];
let mut freg_slot: Vec<u32> = vec![OPT_U32_SENTINEL; nf as usize];
let mut vreg_slot: Vec<u32> = vec![OPT_U32_SENTINEL; nv as usize];
let mut i64_ok: bool = !has_div_mod;
for i in cand_h..(cand_l + 1) {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
let (db, dr) = inst_def_bank_reg(ins);
if db == BANK_I && ireg_slot[dr as u64 as usize] == OPT_U32_SENTINEL {
if slot_is_const.len() as u64 >= max_virt {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
ireg_slot[dr as u64 as usize] = slot_is_const.len() as u64 as u32;
slot_is_const.push(false);
slot_const_f.push(0.0);
} else if db == BANK_F && freg_slot[dr as u64 as usize] == OPT_U32_SENTINEL {
if slot_is_const.len() as u64 >= max_virt {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
freg_slot[dr as u64 as usize] = slot_is_const.len() as u64 as u32;
slot_is_const.push(false);
slot_const_f.push(0.0);
} else if db == BANK_V && vreg_slot[dr as u64 as usize] == OPT_U32_SENTINEL {
if slot_is_const.len() as u64 >= max_virt {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
vreg_slot[dr as u64 as usize] = slot_is_const.len() as u64 as u32;
slot_is_const.push(false);
slot_const_f.push(0.0);
}
}
// Reject extraction if any register defined inside [cand_h, cand_l] is also defined or used
// outside [cand_h, cand_l] (e.g. an inlined scalar parameter live-in or live-out of the loop).
let mut out_ui: Vec<u32> = vec![0; ni as usize];
let mut out_uf: Vec<u32> = vec![0; nf as usize];
let mut out_uv: Vec<u32> = vec![0; nv as usize];
for i in 0..n {
if i >= cand_h && i <= cand_l {
continue;
}
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
let (db, dr) = inst_def_bank_reg(ins);
if db == BANK_I && ireg_slot[dr as u64 as usize] != OPT_U32_SENTINEL {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
if db == BANK_F && freg_slot[dr as u64 as usize] != OPT_U32_SENTINEL {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
if db == BANK_V && vreg_slot[dr as u64 as usize] != OPT_U32_SENTINEL {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
if matches!(ins.kind, IrKind::ForInNext) && vreg_slot[ins.a as u64 as usize] != OPT_U32_SENTINEL {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
if matches!(ins.kind, IrKind::EnterNumLoop) {
let pidx: u64 = ins.dst as u64;
for k in 0..ctx.num_loops[pidx as usize].map_i.len() as u64 {
let (_, fr) = ctx.num_loops[pidx as usize].map_i[k as usize];
if freg_slot[fr as u64 as usize] != OPT_U32_SENTINEL {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
}
for k in 0..ctx.num_loops[pidx as usize].map_f.len() as u64 {
let (_, fr) = ctx.num_loops[pidx as usize].map_f[k as usize];
if freg_slot[fr as u64 as usize] != OPT_U32_SENTINEL {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
}
for k in 0..ctx.num_loops[pidx as usize].deopt_lives.len() as u64 {
let fr: u64 = ctx.num_loops[pidx as usize].deopt_lives[k as usize].dst_freg as u64;
if freg_slot[fr as usize] != OPT_U32_SENTINEL {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
}
}
sub_uses_in_inst(ctx, ins, &mut out_ui, &mut out_uf, &mut out_uv);
}
for r in 0..ni {
if ireg_slot[r as usize] != OPT_U32_SENTINEL && out_ui[r as usize] > 0 {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
}
for r in 0..nf {
if freg_slot[r as usize] != OPT_U32_SENTINEL && out_uf[r as usize] > 0 {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
}
for r in 0..nv {
if vreg_slot[r as usize] != OPT_U32_SENTINEL && out_uv[r as usize] > 0 {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
}
for i in cand_h..(cand_l + 1) {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
match ins.kind {
IrKind::ConstI => {
if def_cnt_i[ins.dst as u64 as usize] != 1 {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
let s: u64 = ireg_slot[ins.dst as u64 as usize] as u64;
let v: i64 = ctx.i_consts[ins.a as u64 as usize];
slot_is_const[s as usize] = true;
slot_const_f[s as usize] = v as f64;
if !i64_in_i53(v) {
i64_ok = false;
}
},
IrKind::ConstF => {
if def_cnt_f[ins.dst as u64 as usize] != 1 {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
let s: u64 = freg_slot[ins.dst as u64 as usize] as u64;
let v: f64 = ctx.f_consts[ins.a as u64 as usize];
slot_is_const[s as usize] = true;
slot_const_f[s as usize] = v;
if !is_exact_i53(v) {
i64_ok = false;
}
},
_ => {},
}
let need_i_a: bool = matches!(ins.kind, IrKind::MovI) || matches!(ins.kind, IrKind::I2F) || matches!(ins.kind, IrKind::I2V) || matches!(ins.kind, IrKind::AddI) || matches!(ins.kind, IrKind::SubI) || matches!(ins.kind, IrKind::MulI) || matches!(ins.kind, IrKind::CmpI);
let need_i_b: bool = matches!(ins.kind, IrKind::AddI) || matches!(ins.kind, IrKind::SubI) || matches!(ins.kind, IrKind::MulI) || matches!(ins.kind, IrKind::CmpI);
let need_f_a: bool = matches!(ins.kind, IrKind::MovF) || matches!(ins.kind, IrKind::F2I) || matches!(ins.kind, IrKind::F2V) || matches!(ins.kind, IrKind::NegF) || matches!(ins.kind, IrKind::AddF) || matches!(ins.kind, IrKind::SubF) || matches!(ins.kind, IrKind::MulF) || matches!(ins.kind, IrKind::DivModF) || matches!(ins.kind, IrKind::CmpF);
let need_f_b: bool = matches!(ins.kind, IrKind::AddF) || matches!(ins.kind, IrKind::SubF) || matches!(ins.kind, IrKind::MulF) || matches!(ins.kind, IrKind::DivModF) || matches!(ins.kind, IrKind::CmpF);
let need_v_a: bool = matches!(ins.kind, IrKind::MovV) || matches!(ins.kind, IrKind::V2I) || matches!(ins.kind, IrKind::V2F) || matches!(ins.kind, IrKind::StG) || matches!(ins.kind, IrKind::StL) || matches!(ins.kind, IrKind::CmpV);
let need_v_b: bool = matches!(ins.kind, IrKind::CmpV);
if (matches!(ins.kind, IrKind::JmpTrue) || matches!(ins.kind, IrKind::JmpFalse)) && ireg_slot[ins.dst as u64 as usize] == OPT_U32_SENTINEL {
if def_cnt_i[ins.dst as u64 as usize] != 1 || slot_is_const.len() as u64 >= max_virt {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
match const_i_val[ins.dst as u64 as usize] {
Some(cv) => {
ireg_slot[ins.dst as u64 as usize] = slot_is_const.len() as u64 as u32;
slot_is_const.push(true);
slot_const_f.push(cv as f64);
if !i64_in_i53(cv) {
i64_ok = false;
}
},
None => {
skipped_hdr.push(hdr_lbl);
return Ok(true);
},
}
}
if need_i_a && ireg_slot[ins.a as u64 as usize] == OPT_U32_SENTINEL {
if def_cnt_i[ins.a as u64 as usize] != 1 || slot_is_const.len() as u64 >= max_virt {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
match const_i_val[ins.a as u64 as usize] {
Some(cv) => {
ireg_slot[ins.a as u64 as usize] = slot_is_const.len() as u64 as u32;
slot_is_const.push(true);
slot_const_f.push(cv as f64);
if !i64_in_i53(cv) {
i64_ok = false;
}
},
None => {
skipped_hdr.push(hdr_lbl);
return Ok(true);
},
}
}
if need_i_b && ireg_slot[ins.b as u64 as usize] == OPT_U32_SENTINEL {
if def_cnt_i[ins.b as u64 as usize] != 1 || slot_is_const.len() as u64 >= max_virt {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
match const_i_val[ins.b as u64 as usize] {
Some(cv) => {
ireg_slot[ins.b as u64 as usize] = slot_is_const.len() as u64 as u32;
slot_is_const.push(true);
slot_const_f.push(cv as f64);
if !i64_in_i53(cv) {
i64_ok = false;
}
},
None => {
skipped_hdr.push(hdr_lbl);
return Ok(true);
},
}
}
if need_f_a && freg_slot[ins.a as u64 as usize] == OPT_U32_SENTINEL {
if def_cnt_f[ins.a as u64 as usize] != 1 || slot_is_const.len() as u64 >= max_virt {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
match const_f_val[ins.a as u64 as usize] {
Some(cv) => {
freg_slot[ins.a as u64 as usize] = slot_is_const.len() as u64 as u32;
slot_is_const.push(true);
slot_const_f.push(cv);
if !is_exact_i53(cv) {
i64_ok = false;
}
},
None => {
skipped_hdr.push(hdr_lbl);
return Ok(true);
},
}
}
if need_f_b && freg_slot[ins.b as u64 as usize] == OPT_U32_SENTINEL {
if def_cnt_f[ins.b as u64 as usize] != 1 || slot_is_const.len() as u64 >= max_virt {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
match const_f_val[ins.b as u64 as usize] {
Some(cv) => {
freg_slot[ins.b as u64 as usize] = slot_is_const.len() as u64 as u32;
slot_is_const.push(true);
slot_const_f.push(cv);
if !is_exact_i53(cv) {
i64_ok = false;
}
},
None => {
skipped_hdr.push(hdr_lbl);
return Ok(true);
},
}
}
if need_v_a && vreg_slot[ins.a as u64 as usize] == OPT_U32_SENTINEL {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
if need_v_b && vreg_slot[ins.b as u64 as usize] == OPT_U32_SENTINEL {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
}
// Reserve helper constant slots for `Neg` (`-1`), `V2I` bool (`0`), and write flags (`1`).
let mut neg1_slot: u32 = OPT_U32_SENTINEL;
if has_neg_f && i64_ok {
if slot_is_const.len() as u64 >= max_virt {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
neg1_slot = slot_is_const.len() as u64 as u32;
slot_is_const.push(true);
slot_const_f.push(-1.0);
}
let mut zero_slot: u32 = OPT_U32_SENTINEL;
if has_v2i_bool {
if slot_is_const.len() as u64 >= max_virt {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
zero_slot = slot_is_const.len() as u64 as u32;
slot_is_const.push(true);
slot_const_f.push(0.0);
}
let mut one_slot: u32 = OPT_U32_SENTINEL;
if has_wflag {
if slot_is_const.len() as u64 >= max_virt {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
one_slot = slot_is_const.len() as u64 as u32;
slot_is_const.push(true);
slot_const_f.push(1.0);
}
// Lower [cand_h, cand_l] to canonical scalar ops:
// 0=Lbl, 1=Add, 2=Sub, 3=Mul, 4=Div, 5=Mod, 6=Neg, 7=Mov, 8=Cmp, 9=Jmp, 10=JT, 11=JF, 12=CmpJmp, 255=Dead
let mut ops_k: Vec<u8> = Vec::new();
let mut ops_fl: Vec<u8> = Vec::new();
let mut ops_d: Vec<u32> = Vec::new();
let mut ops_a: Vec<u32> = Vec::new();
let mut ops_b: Vec<u32> = Vec::new();
let mut ops_line: Vec<u32> = Vec::new();
for i in cand_h..(cand_l + 1) {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
match ins.kind {
IrKind::Nop | IrKind::ConstI | IrKind::ConstF => {},
IrKind::Label => {
ops_k.push(0);
ops_fl.push(0);
ops_d.push(ins.dst);
ops_a.push(0);
ops_b.push(0);
ops_line.push(ins.line);
},
IrKind::LdG => {
let vi: u64 = find_or_add_num_var(&mut vars, false, ins.a, false);
ops_k.push(7);
ops_fl.push(0);
ops_d.push(vreg_slot[ins.dst as u64 as usize]);
ops_a.push(vi as u32);
ops_b.push(0);
ops_line.push(ins.line);
},
IrKind::StG => {
let vi: u64 = find_or_add_num_var(&mut vars, false, ins.dst, true);
ops_k.push(7);
ops_fl.push(0);
ops_d.push(vi as u32);
ops_a.push(vreg_slot[ins.a as u64 as usize]);
ops_b.push(0);
ops_line.push(ins.line);
let wf: u32 = vars[vi as usize].wflag_idx;
if wf != OPT_U32_SENTINEL {
ops_k.push(7);
ops_fl.push(0);
ops_d.push(wf);
ops_a.push(one_slot);
ops_b.push(0);
ops_line.push(ins.line);
}
},
IrKind::MovI => {
ops_k.push(7);
ops_fl.push(0);
ops_d.push(ireg_slot[ins.dst as u64 as usize]);
ops_a.push(ireg_slot[ins.a as u64 as usize]);
ops_b.push(0);
ops_line.push(ins.line);
},
IrKind::MovF => {
ops_k.push(7);
ops_fl.push(0);
ops_d.push(freg_slot[ins.dst as u64 as usize]);
ops_a.push(freg_slot[ins.a as u64 as usize]);
ops_b.push(0);
ops_line.push(ins.line);
},
IrKind::MovV => {
ops_k.push(7);
ops_fl.push(0);
ops_d.push(vreg_slot[ins.dst as u64 as usize]);
ops_a.push(vreg_slot[ins.a as u64 as usize]);
ops_b.push(0);
ops_line.push(ins.line);
},
IrKind::I2F => {
ops_k.push(7);
ops_fl.push(0);
ops_d.push(freg_slot[ins.dst as u64 as usize]);
ops_a.push(ireg_slot[ins.a as u64 as usize]);
ops_b.push(0);
ops_line.push(ins.line);
},
IrKind::V2I => {
ops_k.push(8);
ops_fl.push(RelOp::Ne.bytecode_tag());
ops_d.push(ireg_slot[ins.dst as u64 as usize]);
ops_a.push(vreg_slot[ins.a as u64 as usize]);
ops_b.push(zero_slot);
ops_line.push(ins.line);
},
IrKind::V2F => {
ops_k.push(7);
ops_fl.push(0);
ops_d.push(freg_slot[ins.dst as u64 as usize]);
ops_a.push(vreg_slot[ins.a as u64 as usize]);
ops_b.push(0);
ops_line.push(ins.line);
},
IrKind::I2V => {
ops_k.push(7);
ops_fl.push(0);
ops_d.push(vreg_slot[ins.dst as u64 as usize]);
ops_a.push(ireg_slot[ins.a as u64 as usize]);
ops_b.push(0);
ops_line.push(ins.line);
},
IrKind::F2V => {
ops_k.push(7);
ops_fl.push(0);
ops_d.push(vreg_slot[ins.dst as u64 as usize]);
ops_a.push(freg_slot[ins.a as u64 as usize]);
ops_b.push(0);
ops_line.push(ins.line);
},
IrKind::AddI => {
ops_k.push(1);
ops_fl.push(0);
ops_d.push(ireg_slot[ins.dst as u64 as usize]);
ops_a.push(ireg_slot[ins.a as u64 as usize]);
ops_b.push(ireg_slot[ins.b as u64 as usize]);
ops_line.push(ins.line);
},
IrKind::SubI => {
ops_k.push(2);
ops_fl.push(0);
ops_d.push(ireg_slot[ins.dst as u64 as usize]);
ops_a.push(ireg_slot[ins.a as u64 as usize]);
ops_b.push(ireg_slot[ins.b as u64 as usize]);
ops_line.push(ins.line);
},
IrKind::MulI => {
ops_k.push(3);
ops_fl.push(0);
ops_d.push(ireg_slot[ins.dst as u64 as usize]);
ops_a.push(ireg_slot[ins.a as u64 as usize]);
ops_b.push(ireg_slot[ins.b as u64 as usize]);
ops_line.push(ins.line);
},
IrKind::AddF => {
ops_k.push(1);
ops_fl.push(0);
ops_d.push(freg_slot[ins.dst as u64 as usize]);
ops_a.push(freg_slot[ins.a as u64 as usize]);
ops_b.push(freg_slot[ins.b as u64 as usize]);
ops_line.push(ins.line);
},
IrKind::SubF => {
ops_k.push(2);
ops_fl.push(0);
ops_d.push(freg_slot[ins.dst as u64 as usize]);
ops_a.push(freg_slot[ins.a as u64 as usize]);
ops_b.push(freg_slot[ins.b as u64 as usize]);
ops_line.push(ins.line);
},
IrKind::MulF => {
ops_k.push(3);
ops_fl.push(0);
ops_d.push(freg_slot[ins.dst as u64 as usize]);
ops_a.push(freg_slot[ins.a as u64 as usize]);
ops_b.push(freg_slot[ins.b as u64 as usize]);
ops_line.push(ins.line);
},
IrKind::DivModF => {
ops_k.push(if ins.flags == 0 {
4
} else {
5
});
ops_fl.push(0);
ops_d.push(freg_slot[ins.dst as u64 as usize]);
ops_a.push(freg_slot[ins.a as u64 as usize]);
ops_b.push(freg_slot[ins.b as u64 as usize]);
ops_line.push(ins.line);
},
IrKind::NegF => {
ops_k.push(6);
ops_fl.push(0);
ops_d.push(freg_slot[ins.dst as u64 as usize]);
ops_a.push(freg_slot[ins.a as u64 as usize]);
ops_b.push(0);
ops_line.push(ins.line);
},
IrKind::CmpI => {
ops_k.push(8);
ops_fl.push(ins.flags);
ops_d.push(ireg_slot[ins.dst as u64 as usize]);
ops_a.push(ireg_slot[ins.a as u64 as usize]);
ops_b.push(ireg_slot[ins.b as u64 as usize]);
ops_line.push(ins.line);
},
IrKind::CmpF => {
ops_k.push(8);
ops_fl.push(ins.flags);
ops_d.push(ireg_slot[ins.dst as u64 as usize]);
ops_a.push(freg_slot[ins.a as u64 as usize]);
ops_b.push(freg_slot[ins.b as u64 as usize]);
ops_line.push(ins.line);
},
IrKind::CmpV => {
ops_k.push(8);
ops_fl.push(ins.flags);
ops_d.push(ireg_slot[ins.dst as u64 as usize]);
ops_a.push(vreg_slot[ins.a as u64 as usize]);
ops_b.push(vreg_slot[ins.b as u64 as usize]);
ops_line.push(ins.line);
},
IrKind::Jmp => {
ops_k.push(9);
ops_fl.push(0);
ops_d.push(0);
ops_a.push(ins.a);
ops_b.push(0);
ops_line.push(ins.line);
},
IrKind::JmpTrue => {
ops_k.push(10);
ops_fl.push(0);
ops_d.push(ireg_slot[ins.dst as u64 as usize]);
ops_a.push(ins.a);
ops_b.push(0);
ops_line.push(ins.line);
},
IrKind::JmpFalse => {
ops_k.push(11);
ops_fl.push(0);
ops_d.push(ireg_slot[ins.dst as u64 as usize]);
ops_a.push(ins.a);
ops_b.push(0);
ops_line.push(ins.line);
},
_ => {
skipped_hdr.push(hdr_lbl);
return Ok(true);
},
}
}
// Iterative cleanup: copy-prop, backward copy-coalescing, jump-threading (for &&/||), DCE.
let n_vslots: u64 = slot_is_const.len() as u64;
let mut copy_of: Vec<u32> = vec![OPT_U32_SENTINEL; n_vslots as usize];
let mut defs: Vec<u32> = vec![0; n_vslots as usize];
let mut uses: Vec<u32> = vec![0; n_vslots as usize];
let mut lbl_op_idx: Vec<u32> = vec![OPT_U32_SENTINEL; n_lbls as usize];
let mut lbl_refs: Vec<u32> = vec![0; n_lbls as usize];
let mut pass: u32 = 0;
while pass < 6 {
pass += 1;
let mut changed: bool = false;
// Stage A: block-local forward copy propagation.
for s in 0..n_vslots {
copy_of[s as usize] = OPT_U32_SENTINEL;
}
for i in 0..ops_k.len() as u64 {
let k: u8 = ops_k[i as usize];
if k == 255 {
continue;
}
if k == 0 {
for s in 0..n_vslots {
copy_of[s as usize] = OPT_U32_SENTINEL;
}
continue;
}
if (k >= 1 && k <= 5) || k == 8 || k == 12 {
let na: u32 = opt_nl_rew_u32(ops_a[i as usize], &copy_of);
let nb: u32 = opt_nl_rew_u32(ops_b[i as usize], &copy_of);
if na != ops_a[i as usize] {
ops_a[i as usize] = na;
changed = true;
}
if nb != ops_b[i as usize] {
ops_b[i as usize] = nb;
changed = true;
}
} else if k == 6 || k == 7 {
let na: u32 = opt_nl_rew_u32(ops_a[i as usize], &copy_of);
if na != ops_a[i as usize] {
ops_a[i as usize] = na;
changed = true;
}
} else if k == 10 || k == 11 {
let nd: u32 = opt_nl_rew_u32(ops_d[i as usize], &copy_of);
if nd != ops_d[i as usize] {
ops_d[i as usize] = nd;
changed = true;
}
}
if k == 7 {
let d: u32 = ops_d[i as usize];
let a: u32 = ops_a[i as usize];
if d == a {
ops_k[i as usize] = 255;
changed = true;
continue;
}
for s in 0..n_vslots {
if copy_of[s as usize] == d {
copy_of[s as usize] = OPT_U32_SENTINEL;
}
}
copy_of[d as u64 as usize] = a;
} else if (k >= 1 && k <= 6) || k == 8 {
let d: u32 = ops_d[i as usize];
copy_of[d as u64 as usize] = OPT_U32_SENTINEL;
for s in 0..n_vslots {
if copy_of[s as usize] == d {
copy_of[s as usize] = OPT_U32_SENTINEL;
}
}
}
}
// Stage B: backward copy coalescing (`t = op(...); v = Mov(t)` for single-def/single-use temp `t`).
opt_nl_count_defs_uses(&ops_k, &ops_d, &ops_a, &ops_b, &mut defs, &mut uses);
for i in 0..ops_k.len() as u64 {
let k: u8 = ops_k[i as usize];
if !((k >= 1 && k <= 6) || k == 8) {
continue;
}
let t: u32 = ops_d[i as usize];
if (t as u64) < n_vars || slot_is_const[t as u64 as usize] {
continue;
}
if defs[t as u64 as usize] != 1 || uses[t as u64 as usize] != 1 {
continue;
}
let j: u64 = opt_nl_next_live(&ops_k, i + 1);
if j < ops_k.len() as u64 && ops_k[j as usize] == 7 && ops_a[j as usize] == t {
ops_d[i as usize] = ops_d[j as usize];
ops_k[j as usize] = 255;
changed = true;
}
}
// Stage C: jump-threading (`&&`/`||` join elimination + jump-to-jump + unreferenced labels) + DCE.
opt_nl_count_defs_uses(&ops_k, &ops_d, &ops_a, &ops_b, &mut defs, &mut uses);
for l in 0..n_lbls {
lbl_op_idx[l as usize] = OPT_U32_SENTINEL;
lbl_refs[l as usize] = 0;
}
for i in 0..ops_k.len() as u64 {
let k: u8 = ops_k[i as usize];
if k == 0 {
lbl_op_idx[ops_d[i as usize] as u64 as usize] = i as u32;
} else if k == 9 || k == 10 || k == 11 {
lbl_refs[ops_a[i as usize] as u64 as usize] = lbl_refs[ops_a[i as usize] as u64 as usize] + 1;
}
}
for i in 0..ops_k.len() as u64 {
let k: u8 = ops_k[i as usize];
if k != 9 && k != 10 && k != 11 {
continue;
}
let tgt: u32 = ops_a[i as usize];
if tgt == exit_lbl {
continue;
}
let li_raw: u32 = lbl_op_idx[tgt as u64 as usize];
if li_raw == OPT_U32_SENTINEL {
continue;
}
let nx: u64 = opt_nl_next_live(&ops_k, li_raw as u64 + 1);
if nx >= ops_k.len() as u64 {
continue;
}
// Jump-to-unconditional-jump threading.
if ops_k[nx as usize] == 9 && ops_a[nx as usize] != tgt {
lbl_refs[tgt as u64 as usize] = lbl_refs[tgt as u64 as usize] - 1;
ops_a[i as usize] = ops_a[nx as usize];
lbl_refs[ops_a[nx as usize] as u64 as usize] = lbl_refs[ops_a[nx as usize] as u64 as usize] + 1;
changed = true;
continue;
}
// Short-circuit `Mov res, cond; JF/JT cond, done; ... Lbl done; JF/JT res, out`.
if (k == 10 || k == 11) && ops_k[nx as usize] == k {
let res: u32 = ops_d[nx as usize];
if res as u64 >= n_vars && !slot_is_const[res as u64 as usize] && uses[res as u64 as usize] == 1 {
if let Some(pi) = opt_nl_prev_live(&ops_k, i) {
if ops_k[pi as usize] == 7 && ops_d[pi as usize] == res && ops_a[pi as usize] == ops_d[i as usize] {
lbl_refs[tgt as u64 as usize] = lbl_refs[tgt as u64 as usize] - 1;
ops_a[i as usize] = ops_a[nx as usize];
lbl_refs[ops_a[nx as usize] as u64 as usize] = lbl_refs[ops_a[nx as usize] as u64 as usize] + 1;
changed = true;
}
}
}
}
}
// Remove unreferenced interior labels (keep `hdr_lbl` only while referenced).
for i in 0..ops_k.len() as u64 {
if ops_k[i as usize] == 0 && lbl_refs[ops_d[i as usize] as u64 as usize] == 0 {
ops_k[i as usize] = 255;
changed = true;
}
}
// Remove dead pure temp definitions (never drop `Div`/`Mod` which may trap).
for i in 0..ops_k.len() as u64 {
let k: u8 = ops_k[i as usize];
if k == 1 || k == 2 || k == 3 || k == 6 || k == 7 || k == 8 {
let d: u32 = ops_d[i as usize];
if d as u64 >= n_vars && !slot_is_const[d as u64 as usize] && uses[d as u64 as usize] == 0 {
ops_k[i as usize] = 255;
changed = true;
}
}
}
if !changed {
break;
}
}
// Compact out dead (`255`) ops.
let mut ck: Vec<u8> = Vec::new();
let mut cfl: Vec<u8> = Vec::new();
let mut cd: Vec<u32> = Vec::new();
let mut ca: Vec<u32> = Vec::new();
let mut cb: Vec<u32> = Vec::new();
let mut cline: Vec<u32> = Vec::new();
for i in 0..ops_k.len() as u64 {
if ops_k[i as usize] != 255 {
ck.push(ops_k[i as usize]);
cfl.push(ops_fl[i as usize]);
cd.push(ops_d[i as usize]);
ca.push(ops_a[i as usize]);
cb.push(ops_b[i as usize]);
cline.push(ops_line[i as usize]);
}
}
ops_k = ck;
ops_fl = cfl;
ops_d = cd;
ops_a = ca;
ops_b = cb;
ops_line = cline;
if ops_k.is_empty() {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
// Fuse adjacent `Cmp d, a, b; JT/JF d, tgt` -> `CmpJmp tgt, a, b` (`k = 12`).
opt_nl_count_defs_uses(&ops_k, &ops_d, &ops_a, &ops_b, &mut defs, &mut uses);
let mut fk: Vec<u8> = Vec::new();
let mut ffl: Vec<u8> = Vec::new();
let mut fd: Vec<u32> = Vec::new();
let mut fa: Vec<u32> = Vec::new();
let mut fb: Vec<u32> = Vec::new();
let mut fline: Vec<u32> = Vec::new();
let mut fi_i: u64 = 0;
while fi_i < ops_k.len() as u64 {
if ops_k[fi_i as usize] == 8 && fi_i + 1 < ops_k.len() as u64 {
let t: u32 = ops_d[fi_i as usize];
let nk: u8 = ops_k[(fi_i + 1) as usize];
if (nk == 10 || nk == 11) && ops_d[(fi_i + 1) as usize] == t && t as u64 >= n_vars && !slot_is_const[t as u64 as usize] && defs[t as u64 as usize] == 1 && uses[t as u64 as usize] == 1 {
let inv: u8 = if nk == 11 {
8
} else {
0
};
fk.push(12);
ffl.push((ops_fl[fi_i as usize] & 7) | inv);
fd.push(ops_a[(fi_i + 1) as usize]);
fa.push(ops_a[fi_i as usize]);
fb.push(ops_b[fi_i as usize]);
fline.push(ops_line[fi_i as usize]);
fi_i += 2;
continue;
}
}
fk.push(ops_k[fi_i as usize]);
ffl.push(ops_fl[fi_i as usize]);
fd.push(ops_d[fi_i as usize]);
fa.push(ops_a[fi_i as usize]);
fb.push(ops_b[fi_i as usize]);
fline.push(ops_line[fi_i as usize]);
fi_i += 1;
}
ops_k = fk;
ops_fl = ffl;
ops_d = fd;
ops_a = fa;
ops_b = fb;
ops_line = fline;
// Stage E: deduplicate constants and compact live slots, then enforce 32-register cap.
opt_nl_count_defs_uses(&ops_k, &ops_d, &ops_a, &ops_b, &mut defs, &mut uses);
let mut slot_remap: Vec<u32> = vec![OPT_U32_SENTINEL; n_vslots as usize];
let mut new_is_const: Vec<bool> = Vec::new();
let mut new_const_f: Vec<f64> = Vec::new();
let mut new_is_var: Vec<bool> = Vec::new();
let mut new_is_written_var: Vec<bool> = Vec::new();
let mut new_var_idx: Vec<u32> = Vec::new();
for v in 0..n_vars {
if defs[v as usize] > 0 || uses[v as usize] > 0 {
slot_remap[v as usize] = new_is_const.len() as u64 as u32;
new_is_const.push(false);
new_const_f.push(0.0);
new_is_var.push(true);
new_is_written_var.push(vars[v as usize].written);
new_var_idx.push(v as u32);
}
}
let mut has_active_neg: bool = false;
for i in 0..ops_k.len() as u64 {
if ops_k[i as usize] == 6 {
has_active_neg = true;
}
}
for s in n_vars..n_vslots {
let keep_neg1: bool = i64_ok && has_active_neg && s as u32 == neg1_slot;
if defs[s as usize] == 0 && uses[s as usize] == 0 && !keep_neg1 {
continue;
}
if slot_is_const[s as usize] {
let bits: u64 = slot_const_f[s as usize].to_bits();
let mut dup: u32 = OPT_U32_SENTINEL;
for c in 0..new_is_const.len() as u64 {
if new_is_const[c as usize] && new_const_f[c as usize].to_bits() == bits {
dup = c as u32;
break;
}
}
if dup != OPT_U32_SENTINEL {
slot_remap[s as usize] = dup;
} else {
slot_remap[s as usize] = new_is_const.len() as u64 as u32;
new_is_const.push(true);
new_const_f.push(slot_const_f[s as usize]);
new_is_var.push(false);
new_is_written_var.push(false);
new_var_idx.push(OPT_U32_SENTINEL);
}
} else {
slot_remap[s as usize] = new_is_const.len() as u64 as u32;
new_is_const.push(false);
new_const_f.push(0.0);
new_is_var.push(false);
new_is_written_var.push(false);
new_var_idx.push(OPT_U32_SENTINEL);
}
}
let n_slots: u64 = new_is_const.len() as u64;
if n_slots == 0 || n_slots > OPT_NUMLOOP_MAX_REGS {
skipped_hdr.push(hdr_lbl);
return Ok(true);
}
let new_neg1: u32 = if neg1_slot != OPT_U32_SENTINEL {
slot_remap[neg1_slot as u64 as usize]
} else {
OPT_U32_SENTINEL
};
for i in 0..ops_k.len() as u64 {
let k: u8 = ops_k[i as usize];
if (k >= 1 && k <= 5) || k == 8 {
ops_d[i as usize] = slot_remap[ops_d[i as usize] as u64 as usize];
ops_a[i as usize] = slot_remap[ops_a[i as usize] as u64 as usize];
ops_b[i as usize] = slot_remap[ops_b[i as usize] as u64 as usize];
} else if k == 6 || k == 7 {
ops_d[i as usize] = slot_remap[ops_d[i as usize] as u64 as usize];
ops_a[i as usize] = slot_remap[ops_a[i as usize] as u64 as usize];
} else if k == 10 || k == 11 {
ops_d[i as usize] = slot_remap[ops_d[i as usize] as u64 as usize];
} else if k == 12 {
ops_a[i as usize] = slot_remap[ops_a[i as usize] as u64 as usize];
ops_b[i as usize] = slot_remap[ops_b[i as usize] as u64 as usize];
}
}
// Check loop-rotation eligibility: `Lbl H; <guard 1..=c_end exiting to exit_lbl>; <body>; Jmp H`.
let mut can_rotate: bool = false;
let mut c_end: u64 = 0;
if ops_k.len() >= 4 && ops_k[0] == 0 && ops_d[0] == hdr_lbl {
let last: u64 = ops_k.len() as u64 - 1;
if ops_k[last as usize] == 9 && ops_a[last as usize] == hdr_lbl {
let max_g: u64 = if last < 5 {
last
} else {
5
};
let mut g: u64 = 1;
while g < max_g {
let gk: u8 = ops_k[g as usize];
if gk == 0 || gk == 9 {
break;
}
if gk == 10 || gk == 11 {
if ops_a[g as usize] == exit_lbl {
can_rotate = true;
c_end = g;
}
break;
}
if gk == 12 {
if ops_d[g as usize] == exit_lbl {
can_rotate = true;
c_end = g;
}
break;
}
g += 1;
}
}
}
if can_rotate && ops_k.len() as u64 + c_end + 1 <= OPT_NUMLOOP_MAX_OPS {
let body_lbl: u32 = ctx.funcs[fi as usize].n_labels;
ctx.funcs[fi as usize].n_labels += 1;
n_lbls = ctx.funcs[fi as usize].n_labels as u64;
let last: u64 = ops_k.len() as u64 - 1;
let mut rk: Vec<u8> = Vec::new();
let mut rfl: Vec<u8> = Vec::new();
let mut rd: Vec<u32> = Vec::new();
let mut ra: Vec<u32> = Vec::new();
let mut rb: Vec<u32> = Vec::new();
let mut rline: Vec<u32> = Vec::new();
// Pre-loop guard: ops[1..=c_end].
for i in 1..(c_end + 1) {
rk.push(ops_k[i as usize]);
rfl.push(ops_fl[i as usize]);
rd.push(ops_d[i as usize]);
ra.push(ops_a[i as usize]);
rb.push(ops_b[i as usize]);
rline.push(ops_line[i as usize]);
}
// Body label + body: ops[(c_end + 1)..last].
rk.push(0);
rfl.push(0);
rd.push(body_lbl);
ra.push(0);
rb.push(0);
rline.push(ops_line[0]);
for i in (c_end + 1)..last {
rk.push(ops_k[i as usize]);
rfl.push(ops_fl[i as usize]);
rd.push(ops_d[i as usize]);
ra.push(ops_a[i as usize]);
rb.push(ops_b[i as usize]);
rline.push(ops_line[i as usize]);
}
// Original header label (so any `continue` jumping to `hdr_lbl` hits the bottom test).
rk.push(0);
rfl.push(0);
rd.push(hdr_lbl);
ra.push(0);
rb.push(0);
rline.push(ops_line[0]);
// Bottom test: ops[1..c_end] + inverted branch to `body_lbl`.
for i in 1..c_end {
rk.push(ops_k[i as usize]);
rfl.push(ops_fl[i as usize]);
rd.push(ops_d[i as usize]);
ra.push(ops_a[i as usize]);
rb.push(ops_b[i as usize]);
rline.push(ops_line[i as usize]);
}
let bk: u8 = ops_k[c_end as usize];
if bk == 12 {
rk.push(12);
rfl.push(ops_fl[c_end as usize] ^ 8);
rd.push(body_lbl);
ra.push(ops_a[c_end as usize]);
rb.push(ops_b[c_end as usize]);
rline.push(ops_line[c_end as usize]);
} else {
rk.push(if bk == 10 {
11
} else {
10
});
rfl.push(0);
rd.push(ops_d[c_end as usize]);
ra.push(body_lbl);
rb.push(0);
rline.push(ops_line[c_end as usize]);
}
ops_k = rk;
ops_fl = rfl;
ops_d = rd;
ops_a = ra;
ops_b = rb;
ops_line = rline;
}
// Stage F: mark `MulI` with `flags = 1u8` when `-0.0` is strictly unobservable.
// In `i64` mode, every existing register is non-`-0.0`, so `-0.0` can be ignored whenever the
// destination is a non-written temp whose every consumer is `Add` (other != d), `Sub` RHS (lhs != d),
// `Cmp`, `CmpJmp`, `JT`, or `JF`.
if i64_ok {
let mut n_used: Vec<u32> = vec![0; n_slots as usize];
let mut nz_obs: Vec<bool> = vec![false; n_slots as usize];
for s in 0..n_slots {
if new_is_written_var[s as usize] {
nz_obs[s as usize] = true;
}
}
for i in 0..ops_k.len() as u64 {
let k: u8 = ops_k[i as usize];
if k == 1 {
let a: u64 = ops_a[i as usize] as u64;
let b: u64 = ops_b[i as usize] as u64;
n_used[a as usize] = n_used[a as usize] + 1;
n_used[b as usize] = n_used[b as usize] + 1;
if a == b {
nz_obs[a as usize] = true;
}
} else if k == 2 {
let a: u64 = ops_a[i as usize] as u64;
let b: u64 = ops_b[i as usize] as u64;
n_used[a as usize] = n_used[a as usize] + 1;
n_used[b as usize] = n_used[b as usize] + 1;
nz_obs[a as usize] = true;
if a == b {
nz_obs[b as usize] = true;
}
} else if k == 3 || k == 4 || k == 5 {
let a: u64 = ops_a[i as usize] as u64;
let b: u64 = ops_b[i as usize] as u64;
n_used[a as usize] = n_used[a as usize] + 1;
n_used[b as usize] = n_used[b as usize] + 1;
nz_obs[a as usize] = true;
nz_obs[b as usize] = true;
} else if k == 6 || k == 7 {
let a: u64 = ops_a[i as usize] as u64;
n_used[a as usize] = n_used[a as usize] + 1;
nz_obs[a as usize] = true;
} else if k == 8 || k == 12 {
n_used[ops_a[i as usize] as u64 as usize] = n_used[ops_a[i as usize] as u64 as usize] + 1;
n_used[ops_b[i as usize] as u64 as usize] = n_used[ops_b[i as usize] as u64 as usize] + 1;
} else if k == 10 || k == 11 {
n_used[ops_d[i as usize] as u64 as usize] = n_used[ops_d[i as usize] as u64 as usize] + 1;
}
}
for i in 0..ops_k.len() as u64 {
if ops_k[i as usize] == 3 {
let d: u64 = ops_d[i as usize] as u64;
if n_used[d as usize] > 0 && !nz_obs[d as usize] {
ops_fl[i as usize] = 1;
}
}
}
}
// Allocate parent `f_regs` now that the loop is guaranteed accepted.
let mut slot_parent_f: Vec<u32> = Vec::with_capacity(n_slots as usize);
for s in 0..n_slots {
let fr: u32 = fresh_f(&mut ctx.funcs[fi as usize], new_is_const[s as usize] && !is_neg_zero(new_const_f[s as usize]));
slot_parent_f.push(fr);
if new_is_var[s as usize] {
vars[new_var_idx[s as usize] as u64 as usize].parent_freg = fr;
}
}
// Stage G: classify `Cmp` slots vs general boolean slots for `mirror_insts`.
let mut slot_has_cmp: Vec<bool> = vec![false; n_slots as usize];
let mut slot_has_non_cmp_def: Vec<bool> = vec![false; n_slots as usize];
let mut slot_read_non_br: Vec<bool> = vec![false; n_slots as usize];
for i in 0..ops_k.len() as u64 {
let k: u8 = ops_k[i as usize];
if k == 8 {
slot_has_cmp[ops_d[i as usize] as u64 as usize] = true;
} else if k >= 1 && k <= 7 {
slot_has_non_cmp_def[ops_d[i as usize] as u64 as usize] = true;
}
if (k >= 1 && k <= 5) || k == 8 || k == 12 {
slot_read_non_br[ops_a[i as usize] as u64 as usize] = true;
slot_read_non_br[ops_b[i as usize] as u64 as usize] = true;
} else if k == 6 || k == 7 {
slot_read_non_br[ops_a[i as usize] as u64 as usize] = true;
}
}
let mut cmp_ireg: Vec<u32> = vec![OPT_U32_SENTINEL; n_slots as usize];
let mut slot_only_cmp: Vec<bool> = vec![false; n_slots as usize];
for s in 0..n_slots {
if slot_has_cmp[s as usize] {
cmp_ireg[s as usize] = fresh_i(&mut ctx.funcs[fi as usize], true);
slot_only_cmp[s as usize] = !slot_has_non_cmp_def[s as usize] && !slot_read_non_br[s as usize] && !new_is_var[s as usize];
}
}
// Compute plan label PCs.
let mut plan_lbl_pc: Vec<i32> = vec![0; n_lbls as usize];
let mut cur_lpc: i32 = 0;
for i in 0..ops_k.len() as u64 {
if ops_k[i as usize] == 0 {
plan_lbl_pc[ops_d[i as usize] as u64 as usize] = cur_lpc;
} else {
cur_lpc += 1;
}
}
plan_lbl_pc[exit_lbl as u64 as usize] = cur_lpc;
let mut plan_code: Vec<Instr> = Vec::new();
let mut deopt_entries: Vec<DeoptPoint> = Vec::new();
let mut deopt_lives: Vec<DeoptLive> = Vec::new();
let mut mirror_insts: Vec<IrInst> = Vec::new();
let plan_idx: u32 = check_u32_limit(ctx.num_loops.len() as u64, 0, "numeric loop plan limit exceeded")?;
for i in 0..ops_k.len() as u64 {
let k: u8 = ops_k[i as usize];
let fl: u8 = ops_fl[i as usize];
let d: u32 = ops_d[i as usize];
let a: u32 = ops_a[i as usize];
let b: u32 = ops_b[i as usize];
let line: u32 = ops_line[i as usize];
let lpc: u32 = plan_code.len() as u64 as u32;
let mut deopt_tag: u32 = 0;
if i64_ok && (k == 1 || k == 2 || k == 3 || k == 6) {
let off: u32 = deopt_lives.len() as u64 as u32;
for s in 0..n_slots {
if !new_is_const[s as usize] && !slot_only_cmp[s as usize] {
deopt_lives.push(DeoptLive { is_int: true, src_reg: s as u8, dst_freg: slot_parent_f[s as usize] });
}
}
let len16: u16 = (deopt_lives.len() as u64 as u32 - off) as u16;
let didx: u32 = deopt_entries.len() as u64 as u32;
deopt_entries.push(DeoptPoint { loop_pc: lpc, target_main_pc: 0, live_map_off: off, live_map_len: len16 });
if plan_idx < 65_534 && didx < 65_535 {
deopt_tag = ((plan_idx + 1) << 16) | didx;
}
}
if k == 0 {
mirror_insts.push(mk_ir(IrKind::Label, 0, d, 0, 0, line));
} else if k == 1 {
plan_code.push(Instr { op: if i64_ok {
NumOp::AddI.bytecode_tag()
} else {
NumOp::AddF.bytecode_tag()
}, flags: 0, dst: d as u16, a: a as u16, b: b as u16 });
let mut mi: IrInst = mk_ir(IrKind::AddF, 0, slot_parent_f[d as u64 as usize], slot_parent_f[a as u64 as usize], slot_parent_f[b as u64 as usize], line);
mi.extra = deopt_tag;
mirror_insts.push(mi);
} else if k == 2 {
plan_code.push(Instr { op: if i64_ok {
NumOp::SubI.bytecode_tag()
} else {
NumOp::SubF.bytecode_tag()
}, flags: 0, dst: d as u16, a: a as u16, b: b as u16 });
let mut mi: IrInst = mk_ir(IrKind::SubF, 0, slot_parent_f[d as u64 as usize], slot_parent_f[a as u64 as usize], slot_parent_f[b as u64 as usize], line);
mi.extra = deopt_tag;
mirror_insts.push(mi);
} else if k == 3 {
plan_code.push(Instr { op: if i64_ok {
NumOp::MulI.bytecode_tag()
} else {
NumOp::MulF.bytecode_tag()
}, flags: fl, dst: d as u16, a: a as u16, b: b as u16 });
let mut mi: IrInst = mk_ir(IrKind::MulF, 0, slot_parent_f[d as u64 as usize], slot_parent_f[a as u64 as usize], slot_parent_f[b as u64 as usize], line);
mi.extra = deopt_tag;
mirror_insts.push(mi);
} else if k == 4 || k == 5 {
plan_code.push(Instr { op: if k == 4 {
NumOp::DivF.bytecode_tag()
} else {
NumOp::ModF.bytecode_tag()
}, flags: 0, dst: d as u16, a: a as u16, b: b as u16 });
mirror_insts.push(mk_ir(IrKind::DivModF, if k == 4 {
0
} else {
1
}, slot_parent_f[d as u64 as usize], slot_parent_f[a as u64 as usize], slot_parent_f[b as u64 as usize], line));
} else if k == 6 {
if i64_ok {
plan_code.push(Instr { op: NumOp::MulI.bytecode_tag(), flags: 0, dst: d as u16, a: a as u16, b: new_neg1 as u16 });
} else {
plan_code.push(Instr { op: NumOp::NegF.bytecode_tag(), flags: 0, dst: d as u16, a: a as u16, b: 0 });
}
let mut mi: IrInst = mk_ir(IrKind::NegF, 0, slot_parent_f[d as u64 as usize], slot_parent_f[a as u64 as usize], 0, line);
mi.extra = deopt_tag;
mirror_insts.push(mi);
} else if k == 7 {
plan_code.push(Instr { op: if i64_ok {
NumOp::MovI.bytecode_tag()
} else {
NumOp::MovF.bytecode_tag()
}, flags: 0, dst: d as u16, a: a as u16, b: 0 });
mirror_insts.push(mk_ir(IrKind::MovF, 0, slot_parent_f[d as u64 as usize], slot_parent_f[a as u64 as usize], 0, line));
} else if k == 8 {
plan_code.push(Instr { op: if i64_ok {
NumOp::CmpI.bytecode_tag()
} else {
NumOp::CmpF.bytecode_tag()
}, flags: fl, dst: d as u16, a: a as u16, b: b as u16 });
let cr: u32 = cmp_ireg[d as u64 as usize];
mirror_insts.push(mk_ir(IrKind::CmpF, fl, cr, slot_parent_f[a as u64 as usize], slot_parent_f[b as u64 as usize], line));
if !slot_only_cmp[d as u64 as usize] {
mirror_insts.push(mk_ir(IrKind::I2F, 0, slot_parent_f[d as u64 as usize], cr, 0, line));
}
} else if k == 9 {
let (ja, jb) = encode_jump_target(plan_lbl_pc[a as u64 as usize]);
plan_code.push(Instr { op: NumOp::Jmp.bytecode_tag(), flags: 0, dst: 0, a: ja, b: jb });
mirror_insts.push(mk_ir(IrKind::Jmp, 0, 0, a, 0, line));
} else if k == 10 || k == 11 {
let (ja, jb) = encode_jump_target(plan_lbl_pc[a as u64 as usize]);
plan_code.push(Instr { op: if k == 10 {
NumOp::JmpTrue.bytecode_tag()
} else {
NumOp::JmpFalse.bytecode_tag()
}, flags: 0, dst: d as u16, a: ja, b: jb });
let cr: u32 = if slot_only_cmp[d as u64 as usize] {
cmp_ireg[d as u64 as usize]
} else {
let zc: u32 = add_f_const(ctx, 0.0, line)?;
let zf: u32 = fresh_f(&mut ctx.funcs[fi as usize], true);
let ci: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
mirror_insts.push(mk_ir(IrKind::ConstF, 0, zf, zc, 0, line));
mirror_insts.push(mk_ir(IrKind::CmpF, RelOp::Ne.bytecode_tag(), ci, slot_parent_f[d as u64 as usize], zf, line));
ci
};
mirror_insts.push(mk_ir(if k == 10 {
IrKind::JmpTrue
} else {
IrKind::JmpFalse
}, 0, cr, a, 0, line));
} else if k == 12 {
let tgt_lpc: u16 = plan_lbl_pc[d as u64 as usize] as u16;
plan_code.push(Instr { op: if i64_ok {
NumOp::CmpJmpI.bytecode_tag()
} else {
NumOp::CmpJmpF.bytecode_tag()
}, flags: fl, dst: tgt_lpc, a: a as u16, b: b as u16 });
let ci: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
mirror_insts.push(mk_ir(IrKind::CmpF, fl & 7, ci, slot_parent_f[a as u64 as usize], slot_parent_f[b as u64 as usize], line));
mirror_insts.push(mk_ir(if (fl & 8) != 0 {
IrKind::JmpFalse
} else {
IrKind::JmpTrue
}, 0, ci, d, 0, line));
}
}
plan_code.push(Instr { op: NumOp::Exit.bytecode_tag(), flags: 0, dst: 0, a: 0, b: 0 });
let mut map_i: Vec<(u8, u32)> = Vec::new();
let mut map_f: Vec<(u8, u32)> = Vec::new();
for s in 0..n_slots {
if new_is_var[s as usize] || new_is_const[s as usize] {
if i64_ok {
map_i.push((s as u8, slot_parent_f[s as usize]));
} else {
map_f.push((s as u8, slot_parent_f[s as usize]));
}
}
}
ctx.num_loops.push(NumLoopPlan { n_i: n_slots as u8, n_f: if i64_ok {
0
} else {
n_slots as u8
}, map_i, map_f, code: plan_code, deopt_entries, deopt_lives });
// Assemble replacement: preheader + EnterNumLoop + f64 mirror + exit_lbl + writebacks.
let mut out: Vec<IrInst> = Vec::new();
for i in 0..cand_h {
out.push(ctx.funcs[fi as usize].insts[i as usize]);
}
for s in 0..n_slots {
if new_is_var[s as usize] {
let v: NumVarRef = vars[new_var_idx[s as usize] as u64 as usize];
if v.is_wflag {
let zc: u32 = add_f_const(ctx, 0.0, 0)?;
out.push(mk_ir(IrKind::ConstF, 0, slot_parent_f[s as usize], zc, 0, 0));
} else {
let tmp_v: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_FLOAT | AWK_TY_INT | AWK_TY_UNINIT });
out.push(mk_ir(IrKind::LdG, BANK_V, tmp_v, v.slot, 0, 0));
out.push(mk_ir(IrKind::V2F, 0, slot_parent_f[s as usize], tmp_v, 0, 0));
}
} else if new_is_const[s as usize] {
let fc: u32 = add_f_const(ctx, new_const_f[s as usize], 0)?;
out.push(mk_ir(IrKind::ConstF, 0, slot_parent_f[s as usize], fc, 0, 0));
}
}
out.push(mk_ir(IrKind::EnterNumLoop, 0, plan_idx, exit_lbl, 0, 0));
for i in 0..mirror_insts.len() as u64 {
out.push(mirror_insts[i as usize]);
}
out.push(exit_ins);
for s in 0..n_slots {
if new_is_written_var[s as usize] {
let v: NumVarRef = vars[new_var_idx[s as usize] as u64 as usize];
if !v.needs_wb {
continue;
}
if v.wflag_idx != OPT_U32_SENTINEL {
let skip_lbl: u32 = ctx.funcs[fi as usize].n_labels;
ctx.funcs[fi as usize].n_labels += 1;
let zc: u32 = add_f_const(ctx, 0.0, 0)?;
let zf: u32 = fresh_f(&mut ctx.funcs[fi as usize], true);
let ci: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
out.push(mk_ir(IrKind::ConstF, 0, zf, zc, 0, 0));
out.push(mk_ir(IrKind::CmpF, RelOp::Ne.bytecode_tag(), ci, vars[v.wflag_idx as u64 as usize].parent_freg, zf, 0));
out.push(mk_ir(IrKind::JmpFalse, 0, ci, skip_lbl, 0, 0));
let tmp_v: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_FLOAT });
out.push(mk_ir(IrKind::F2V, 0, tmp_v, slot_parent_f[s as usize], 0, 0));
out.push(mk_ir(IrKind::StG, BANK_V, v.slot, tmp_v, 0, 0));
out.push(mk_ir(IrKind::Label, 0, skip_lbl, 0, 0, 0));
} else {
let tmp_v: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_FLOAT });
out.push(mk_ir(IrKind::F2V, 0, tmp_v, slot_parent_f[s as usize], 0, 0));
out.push(mk_ir(IrKind::StG, BANK_V, v.slot, tmp_v, 0, 0));
}
}
}
for i in (cand_l + 2)..n {
out.push(ctx.funcs[fi as usize].insts[i as usize]);
}
ctx.funcs[fi as usize].insts = out;
count_global_reads(ctx);
Ok(true)
}

pub(crate) fn pass8_extract_num_loops(ctx: &mut OptCtx, fi: u64) -> Result<(), CompileError> {
count_global_reads(ctx);
let mut skipped_hdr: Vec<u32> = Vec::new();
let mut guard: u32 = 0;
while guard < 64 {
guard += 1;
if !opt_nl_try_extract_one(ctx, fi, &mut skipped_hdr)? {
break;
}
}
Ok(())
}

pub(crate) fn pass8_all(ctx: &mut OptCtx) -> Result<(), CompileError> {
count_global_reads(ctx);
let nf: u64 = ctx.funcs.len() as u64;
for fi in 0..nf {
if !ctx.funcs[fi as usize].active {
continue;
}
pass8_ownership_and_pin(ctx, fi)?;
pass8_extract_num_loops(ctx, fi)?;
}
Ok(())
}
