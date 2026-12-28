//! `apps/bawk2/opt/ownership.blood`.
use crate::*;

// ─── Pass 8: Last-Use Ownership, Sprintf Fusion, PinV & NumLoopPlan ──────────
pub(crate) fn compute_last_uses(ctx: &OptCtx, fi: u64) -> (Vec<u32>, Vec<u32>, Vec<u32>, Vec<u32>, Vec<u32>, Vec<u32>) {
let ni: u64 = ctx.funcs[fi as usize].n_i as u64;
let nf: u64 = ctx.funcs[fi as usize].n_f as u64;
let nv: u64 = ctx.funcs[fi as usize].n_v as u64;
let n: u64 = ctx.funcs[fi as usize].insts.len() as u64;
let mut fi_first: Vec<u32> = vec![OPT_U32_SENTINEL; ni as usize];
let mut fi_last: Vec<u32> = vec![0; ni as usize];
let mut ff_first: Vec<u32> = vec![OPT_U32_SENTINEL; nf as usize];
let mut ff_last: Vec<u32> = vec![0; nf as usize];
let mut fv_first: Vec<u32> = vec![OPT_U32_SENTINEL; nv as usize];
let mut fv_last: Vec<u32> = vec![0; nv as usize];
let mut lbl_pos: Vec<u32> = vec![0; ctx.funcs[fi as usize].n_labels as u64 as usize];
for i in 0..n {
if matches!(ctx.funcs[fi as usize].insts[i as usize].kind, IrKind::Label) {
lbl_pos[ctx.funcs[fi as usize].insts[i as usize].dst as u64 as usize] = i as u32;
}
}
for i in 0..n {
let p: u32 = i as u32;
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
let (db, dr) = inst_def_bank_reg(ins);
if db == BANK_I {
let u: u64 = dr as u64;
if fi_first[u as usize] == OPT_U32_SENTINEL {
fi_first[u as usize] = p;
}
if p > fi_last[u as usize] {
fi_last[u as usize] = p;
}
} else if db == BANK_F {
let u: u64 = dr as u64;
if ff_first[u as usize] == OPT_U32_SENTINEL {
ff_first[u as usize] = p;
}
if p > ff_last[u as usize] {
ff_last[u as usize] = p;
}
} else if db == BANK_V {
let u: u64 = dr as u64;
if fv_first[u as usize] == OPT_U32_SENTINEL {
fv_first[u as usize] = p;
}
if p > fv_last[u as usize] {
fv_last[u as usize] = p;
}
}
// Record uses via temporary single-step counts.
match ins.kind {
IrKind::MovI | IrKind::I2F | IrKind::I2V => {
let u: u64 = ins.a as u64;
if p > fi_last[u as usize] {
fi_last[u as usize] = p;
}
},
IrKind::JmpTrue | IrKind::JmpFalse => {
let u: u64 = ins.dst as u64;
if p > fi_last[u as usize] {
fi_last[u as usize] = p;
}
},
IrKind::MovF | IrKind::F2I | IrKind::F2V | IrKind::NegF => {
let u: u64 = ins.a as u64;
if p > ff_last[u as usize] {
ff_last[u as usize] = p;
}
},
IrKind::StG => {
let u: u64 = ins.a as u64;
if (ins.flags & 0x0f) == BANK_F {
if p > ff_last[u as usize] {
ff_last[u as usize] = p;
}
} else if p > fv_last[u as usize] {
fv_last[u as usize] = p;
}
},
IrKind::MovV | IrKind::V2I | IrKind::V2F | IrKind::StL | IrKind::StSpec | IrKind::ArrDel | IrKind::MatchConst => {
let u: u64 = ins.a as u64;
if p > fv_last[u as usize] {
fv_last[u as usize] = p;
}
},
IrKind::ToStr | IrKind::Ret => {
if ins.flags == BANK_I {
let u: u64 = ins.a as u64;
if p > fi_last[u as usize] {
fi_last[u as usize] = p;
}
} else if ins.flags == BANK_F {
let u: u64 = ins.a as u64;
if p > ff_last[u as usize] {
ff_last[u as usize] = p;
}
} else if ins.flags == BANK_V {
let u: u64 = ins.a as u64;
if p > fv_last[u as usize] {
fv_last[u as usize] = p;
}
}
},
IrKind::PinV => {
if ins.flags == 0 {
let u: u64 = ins.dst as u64;
if p > fv_last[u as usize] {
fv_last[u as usize] = p;
}
}
},
IrKind::AddI | IrKind::SubI | IrKind::MulI | IrKind::CmpI => {
let ua: u64 = ins.a as u64;
let ub: u64 = ins.b as u64;
if p > fi_last[ua as usize] {
fi_last[ua as usize] = p;
}
if p > fi_last[ub as usize] {
fi_last[ub as usize] = p;
}
},
IrKind::DivModF | IrKind::AddF | IrKind::SubF | IrKind::MulF | IrKind::PowF | IrKind::CmpF => {
let ua: u64 = ins.a as u64;
let ub: u64 = ins.b as u64;
if p > ff_last[ua as usize] {
ff_last[ua as usize] = p;
}
if p > ff_last[ub as usize] {
ff_last[ub as usize] = p;
}
},
IrKind::CmpV | IrKind::ConcatTake | IrKind::MatchDyn | IrKind::ArrSt => {
let ua: u64 = ins.a as u64;
let ub: u64 = ins.b as u64;
if p > fv_last[ua as usize] {
fv_last[ua as usize] = p;
}
if p > fv_last[ub as usize] {
fv_last[ub as usize] = p;
}
},
IrKind::ConcatAppend => {
let ua: u64 = ins.a as u64;
if p > fv_last[ua as usize] {
fv_last[ua as usize] = p;
}
},
IrKind::CmpFieldNum => {
if (ins.flags & 0x10) == 0 {
let ua: u64 = ins.a as u64;
if p > fi_last[ua as usize] {
fi_last[ua as usize] = p;
}
}
let ub: u64 = ins.b as u64;
if p > ff_last[ub as usize] {
ff_last[ub as usize] = p;
}
},
IrKind::LdFldV | IrKind::LdFldNum => {
if (ins.flags & 1) == 0 {
let ua: u64 = ins.a as u64;
if p > fi_last[ua as usize] {
fi_last[ua as usize] = p;
}
}
},
IrKind::StFld => {
if (ins.flags & 1) == 0 {
let ud: u64 = ins.dst as u64;
if p > fi_last[ud as usize] {
fi_last[ud as usize] = p;
}
}
let ua: u64 = ins.a as u64;
if p > fv_last[ua as usize] {
fv_last[ua as usize] = p;
}
},
IrKind::IncFld => {
if (ins.flags & 0x10) == 0 {
let ua: u64 = ins.a as u64;
if p > fi_last[ua as usize] {
fi_last[ua as usize] = p;
}
}
},
IrKind::ExitProg => {
if ins.flags == 1 {
let ua: u64 = ins.a as u64;
if p > fi_last[ua as usize] {
fi_last[ua as usize] = p;
}
}
},
IrKind::ArrLd | IrKind::ArrIn => {
let ub: u64 = ins.b as u64;
if p > fv_last[ub as usize] {
fv_last[ub as usize] = p;
}
},
IrKind::ArrAdd => {
let ua: u64 = ins.a as u64;
let ub: u64 = ins.b as u64;
if p > fv_last[ua as usize] {
fv_last[ua as usize] = p;
}
if p > ff_last[ub as usize] {
ff_last[ub as usize] = p;
}
},
IrKind::ForInNext => {
let ua: u64 = ins.a as u64;
if fv_first[ua as usize] == OPT_U32_SENTINEL {
fv_first[ua as usize] = p;
}
if p > fv_last[ua as usize] {
fv_last[ua as usize] = p;
}
},
IrKind::PrintRec => {
if (ins.flags & 0x0f) != RedirKind::None.bytecode_tag() {
let ud: u64 = ins.dst as u64;
if p > fv_last[ud as usize] {
fv_last[ud as usize] = p;
}
}
},
IrKind::PrintArgs => {
if (ins.flags & 0x0f) != RedirKind::None.bytecode_tag() {
let ud: u64 = ins.dst as u64;
if p > fv_last[ud as usize] {
fv_last[ud as usize] = p;
}
}
let al: u64 = ins.a as u64;
for k in 0..ctx.arg_lists[al as usize].regs.len() as u64 {
let u: u64 = ctx.arg_lists[al as usize].regs[k as usize] as u64;
if p > fv_last[u as usize] {
fv_last[u as usize] = p;
}
}
},
IrKind::PrintFmt => {
if (ins.flags & 0x20) == 0 {
let ud: u64 = ins.dst as u64;
if p > fv_last[ud as usize] {
fv_last[ud as usize] = p;
}
}
if (ins.flags & 0x0f) != RedirKind::None.bytecode_tag() {
let ub: u64 = ins.b as u64;
if p > fv_last[ub as usize] {
fv_last[ub as usize] = p;
}
}
let al: u64 = ins.a as u64;
for k in 0..ctx.arg_lists[al as usize].regs.len() as u64 {
let u: u64 = ctx.arg_lists[al as usize].regs[k as usize] as u64;
if p > fv_last[u as usize] {
fv_last[u as usize] = p;
}
}
},
IrKind::CallBuiltin => {
let al: u64 = ins.a as u64;
for k in 0..ctx.arg_lists[al as usize].regs.len() as u64 {
let u: u64 = ctx.arg_lists[al as usize].regs[k as usize] as u64;
if p > fv_last[u as usize] {
fv_last[u as usize] = p;
}
}
},
IrKind::CallFn => {
let mid: u64 = ins.b as u64;
for k in 0..ctx.call_metas[mid as usize].args.len() as u64 {
let ca: IrCallArg = ctx.call_metas[mid as usize].args[k as usize];
if ca.arg_kind == ARG_KIND_VREG {
let u: u64 = ca.slot as u64;
if p > fv_last[u as usize] {
fv_last[u as usize] = p;
}
} else if ca.arg_kind == ARG_KIND_LOCAL && ca.snap != OPT_U32_SENTINEL {
let u: u64 = ca.snap as u64;
if p > fv_last[u as usize] {
fv_last[u as usize] = p;
}
}
}
},
IrKind::SubOp => {
let sm: IrSubMeta = ctx.sub_metas[ins.a as u64 as usize];
if sm.pat_is_vreg && p > fv_last[sm.pat_slot as u64 as usize] {
fv_last[sm.pat_slot as u64 as usize] = p;
}
if p > fv_last[sm.repl_vreg as u64 as usize] {
fv_last[sm.repl_vreg as u64 as usize] = p;
}
if sm.tgt_kind == TGT_FLD_IREG && p > fi_last[sm.tgt_slot as u64 as usize] {
fi_last[sm.tgt_slot as u64 as usize] = p;
}
if sm.tgt_kind == TGT_ARR_ELEM && p > fv_last[sm.key_vreg as u64 as usize] {
fv_last[sm.key_vreg as u64 as usize] = p;
}
},
IrKind::Getline => {
let gm: IrGetlineMeta = ctx.getline_metas[ins.a as u64 as usize];
if gm.tgt_kind == TGT_FLD_IREG && p > fi_last[gm.tgt_slot as u64 as usize] {
fi_last[gm.tgt_slot as u64 as usize] = p;
}
if gm.tgt_kind == TGT_ARR_ELEM && p > fv_last[gm.key_vreg as u64 as usize] {
fv_last[gm.key_vreg as u64 as usize] = p;
}
if (matches!(gm.mode, GetlineMode::FromFile) || matches!(gm.mode, GetlineMode::IntoVarFile) || matches!(gm.mode, GetlineMode::FromPipe) || matches!(gm.mode, GetlineMode::IntoVarPipe)) && p > fv_last[gm.src_vreg as u64 as usize] {
fv_last[gm.src_vreg as u64 as usize] = p;
}
},
IrKind::EnterNumLoop => {
let pidx: u64 = ins.dst as u64;
let ex_p: u32 = lbl_pos[ins.a as u64 as usize];
for k in 0..ctx.num_loops[pidx as usize].map_i.len() as u64 {
let (_, fr) = ctx.num_loops[pidx as usize].map_i[k as usize];
if p > ff_last[fr as u64 as usize] {
ff_last[fr as u64 as usize] = p;
}
if ex_p > ff_last[fr as u64 as usize] {
ff_last[fr as u64 as usize] = ex_p;
}
}
for k in 0..ctx.num_loops[pidx as usize].map_f.len() as u64 {
let (_, fr) = ctx.num_loops[pidx as usize].map_f[k as usize];
if p > ff_last[fr as u64 as usize] {
ff_last[fr as u64 as usize] = p;
}
if ex_p > ff_last[fr as u64 as usize] {
ff_last[fr as u64 as usize] = ex_p;
}
}
for k in 0..ctx.num_loops[pidx as usize].deopt_lives.len() as u64 {
let fr: u64 = ctx.num_loops[pidx as usize].deopt_lives[k as usize].dst_freg as u64;
if ff_first[fr as usize] == OPT_U32_SENTINEL || p < ff_first[fr as usize] {
ff_first[fr as usize] = p;
}
if ex_p > ff_last[fr as usize] {
ff_last[fr as usize] = ex_p;
}
}
},
_ => {},
}
}
// Extend live ranges across enclosing backward jumps (loops).
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::Jmp) || matches!(ins.kind, IrKind::JmpTrue) || matches!(ins.kind, IrKind::JmpFalse) {
let hp: u32 = lbl_pos[ins.a as u64 as usize];
let lp: u32 = i as u32;
if hp < lp {
for r in 0..ni {
if fi_first[r as usize] < hp && fi_last[r as usize] >= hp && fi_last[r as usize] < lp {
fi_last[r as usize] = lp;
}
}
for r in 0..nf {
if ff_first[r as usize] < hp && ff_last[r as usize] >= hp && ff_last[r as usize] < lp {
ff_last[r as usize] = lp;
}
}
for r in 0..nv {
if fv_first[r as usize] < hp && fv_last[r as usize] >= hp && fv_last[r as usize] < lp {
fv_last[r as usize] = lp;
}
}
}
}
}
(fi_first, fi_last, ff_first, ff_last, fv_first, fv_last)
}

pub(crate) const CONCAT_TAKE_SCAN_LIMIT: u64 = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScalarSlot {
Global(u32),
Local(u32),
}

pub(crate) fn is_straight_line_stop(kind: IrKind) -> bool {
match kind {
IrKind::Nop | IrKind::ConstI | IrKind::ConstF | IrKind::ConstS | IrKind::ConstU | IrKind::MovI | IrKind::MovF | IrKind::MovV | IrKind::I2F | IrKind::F2I | IrKind::V2I | IrKind::V2F | IrKind::I2V | IrKind::F2V | IrKind::ToStr | IrKind::PinV | IrKind::AddI | IrKind::SubI | IrKind::MulI | IrKind::DivModF | IrKind::AddF | IrKind::SubF | IrKind::MulF | IrKind::NegF | IrKind::PowF | IrKind::ConcatAppend | IrKind::ConcatTake | IrKind::CmpI | IrKind::CmpF | IrKind::CmpV | IrKind::CmpFieldNum | IrKind::LdG | IrKind::StG | IrKind::LdL | IrKind::StL | IrKind::LdSpec | IrKind::StSpec | IrKind::LdFldV | IrKind::LdFldNum | IrKind::StFld | IrKind::IncFld | IrKind::ArrLd | IrKind::ArrSt | IrKind::ArrAdd | IrKind::ArrIn | IrKind::ArrDel | IrKind::ArrDelAll | IrKind::ArrLen | IrKind::MatchConst | IrKind::MatchDyn | IrKind::CallBuiltin => false,
_ => true,
}
}

/// True when `target` is definitely overwritten in the same straight-line block after `start`
/// with no intervening read of `target`, and `loaded_v` feeds a consuming `ConcatTake` LHS first.
pub(crate) fn slot_overwritten_after_concat(insts: &Vec<IrInst>, start: u64, target: ScalarSlot, loaded_v: u32) -> bool {
let n = insts.len() as u64;
let end = if n - start > CONCAT_TAKE_SCAN_LIMIT {
start + CONCAT_TAKE_SCAN_LIMIT
} else {
n
};
let mut saw_concat = false;
for j in start..end {
let ins = insts[j as usize];
if is_straight_line_stop(ins.kind) {
return false;
}
match target {
ScalarSlot::Global(slot) => match ins.kind {
IrKind::LdG => if ins.a == slot {
return false;
},
IrKind::ArrLen => if (ins.flags & 3) == ARR_KIND_GLOBAL && ins.a == slot {
return false;
},
IrKind::StG => if ins.dst == slot {
return saw_concat && (ins.flags & 0x0f) == BANK_V;
},
_ => {},
},
ScalarSlot::Local(slot) => match ins.kind {
IrKind::LdL => if ins.a == slot {
return false;
},
IrKind::ArrLen => if (ins.flags & 3) == ARR_KIND_LOCAL && ins.a == slot {
return false;
},
IrKind::StL => if ins.dst == slot {
return saw_concat;
},
_ => {},
},
}
if matches!(ins.kind, IrKind::ConcatTake) && ins.a == loaded_v && (ins.flags & 1) != 0 {
saw_concat = true;
} else if !saw_concat {
let (db, dr) = inst_def_bank_reg(ins);
if db == BANK_V && dr == loaded_v {
return false;
}
}
}
false
}

/// True when `v` is definitely overwritten in the same straight-line block starting at `start`
/// before any read of `v`.
pub(crate) fn vreg_overwritten_before_read(ctx: &OptCtx, fi: u64, start: u64, v: u32, ui: &mut Vec<u32>, uf: &mut Vec<u32>, uv: &mut Vec<u32>) -> bool {
let n = ctx.funcs[fi as usize].insts.len() as u64;
let end = if n - start > CONCAT_TAKE_SCAN_LIMIT {
start + CONCAT_TAKE_SCAN_LIMIT
} else {
n
};
if uv.is_empty() {
*ui = vec![0; ctx.funcs[fi as usize].n_i as u64 as usize];
*uf = vec![0; ctx.funcs[fi as usize].n_f as u64 as usize];
*uv = vec![0; ctx.funcs[fi as usize].n_v as u64 as usize];
}
let vi = v as u64;
for j in start..end {
let ins = ctx.funcs[fi as usize].insts[j as usize];
if is_straight_line_stop(ins.kind) {
return false;
}
uv[vi as usize] = 0;
sub_uses_in_inst(ctx, ins, ui, uf, uv);
if uv[vi as usize] != 0 {
return false;
}
let (db, dr) = inst_def_bank_reg(ins);
if db == BANK_V && dr == v {
return true;
}
}
false
}

/// Moves a scalar out of its global, local, or loop-carried vreg when it feeds a `ConcatTake`
/// LHS and the same slot is unconditionally overwritten before any intervening read, keeping
/// `StrPool` refcount at 1 across multi-operand appends like `s = s $1 "\n"` and inlined locals.
pub(crate) fn mark_concat_load_takes(ctx: &mut OptCtx, fi: u64) {
let n = ctx.funcs[fi as usize].insts.len() as u64;
let mut ui: Vec<u32> = Vec::new();
let mut uf: Vec<u32> = Vec::new();
let mut uv: Vec<u32> = Vec::new();
for i in 0..n {
let ins = ctx.funcs[fi as usize].insts[i as usize];
match ins.kind {
IrKind::LdG => if ins.flags == BANK_V && !is_pure_num_type(ctx.global_ty[ins.a as u64 as usize]) && slot_overwritten_after_concat(&ctx.funcs[fi as usize].insts, i + 1, ScalarSlot::Global(ins.a), ins.dst) {
ctx.funcs[fi as usize].insts[i as usize].flags = BANK_V | LOAD_TAKE;
},
IrKind::LdL => if ins.flags == BANK_V && slot_overwritten_after_concat(&ctx.funcs[fi as usize].insts, i + 1, ScalarSlot::Local(ins.a), ins.dst) {
ctx.funcs[fi as usize].insts[i as usize].flags = BANK_V | LOAD_TAKE;
},
IrKind::ConcatTake => if (ins.flags & 1) == 0 && ins.a != ins.b && (ins.dst == ins.a || vreg_overwritten_before_read(ctx, fi, i + 1, ins.a, &mut ui, &mut uf, &mut uv)) {
ctx.funcs[fi as usize].insts[i as usize].flags = ins.flags | 1;
},
_ => {},
}
}
}

pub(crate) fn pass8_ownership_and_pin(ctx: &mut OptCtx, fi: u64) -> Result<(), CompileError> {
let n: u64 = ctx.funcs[fi as usize].insts.len() as u64;
if n == 0 {
return Ok(());
}
let nv: u64 = ctx.funcs[fi as usize].n_v as u64;
// Step 8a: Last-use string ownership on ConcatTake & ConcatAppend.
let (_, _, _, _, fv_first, fv_last) = compute_last_uses(ctx, fi);
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::ConcatTake) && ins.a != ins.b {
let mut fl: u8 = ctx.funcs[fi as usize].insts[i as usize].flags;
if fv_last[ins.a as u64 as usize] <= i as u32 {
fl = fl | 1;
}
if fv_last[ins.b as u64 as usize] <= i as u32 {
fl = fl | 2;
}
ctx.funcs[fi as usize].insts[i as usize].flags = fl;
}
}
// Fuse `LdG g -> r; [Const*...]; ConcatTake(r, rhs) -> r2; StG g, r2` -> `ConcatAppend(r, rhs); StG g, r`
// when `r` is not used elsewhere and only pure constants (not redefining `r`) sit between them.
for i in 0..n {
if i + 2 >= n {
break;
}
let i0: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if !matches!(i0.kind, IrKind::LdG) || i0.flags != BANK_V {
continue;
}
let mut j: u64 = i + 1;
while j + 1 < n {
let mid: IrInst = ctx.funcs[fi as usize].insts[j as usize];
let is_c: bool = matches!(mid.kind, IrKind::ConstI) || matches!(mid.kind, IrKind::ConstF) || matches!(mid.kind, IrKind::ConstS) || matches!(mid.kind, IrKind::ConstU);
if !is_c {
break;
}
if (matches!(mid.kind, IrKind::ConstS) || matches!(mid.kind, IrKind::ConstU)) && mid.dst == i0.dst {
break;
}
j += 1;
}
if j + 1 >= n {
continue;
}
let i1: IrInst = ctx.funcs[fi as usize].insts[j as usize];
let i2: IrInst = ctx.funcs[fi as usize].insts[(j + 1) as usize];
if matches!(i1.kind, IrKind::ConcatTake) && matches!(i2.kind, IrKind::StG) && (i2.flags & 0x0f) == BANK_V {
if i0.a == i2.dst && i1.a == i0.dst && i1.a != i1.b && i2.a == i1.dst {
if fv_last[i0.dst as u64 as usize] == j as u32 && fv_last[i1.dst as u64 as usize] == (j + 1) as u32 {
ctx.funcs[fi as usize].insts[j as usize] = mk_ir(IrKind::ConcatAppend, 0, i0.dst, i1.b, 0, i1.line);
ctx.funcs[fi as usize].insts[(j + 1) as usize] = mk_ir(IrKind::StG, BANK_V, i2.dst, i0.dst, 0, i2.line);
}
}
}
}
mark_concat_load_takes(ctx, fi);
// Step 8b: Whole-program-dead `sprintf` + `print` fusion.
let nl: u64 = ctx.funcs[fi as usize].local_names.len() as u64;
let mut local_reads: Vec<u32> = vec![0; nl as usize];
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
match ins.kind {
IrKind::LdL => {
local_reads[ins.a as u64 as usize] = local_reads[ins.a as u64 as usize] + 1;
},
IrKind::CallFn => {
let mid: u64 = ins.b as u64;
for k in 0..ctx.call_metas[mid as usize].args.len() as u64 {
if ctx.call_metas[mid as usize].args[k as usize].arg_kind == ARG_KIND_LOCAL {
let lidx: u64 = ctx.call_metas[mid as usize].args[k as usize].slot as u64;
local_reads[lidx as usize] = local_reads[lidx as usize] + 1;
}
}
},
IrKind::SubOp => {
let sm: IrSubMeta = ctx.sub_metas[ins.a as u64 as usize];
if sm.tgt_kind == TGT_LOCAL_V {
let lidx: u64 = sm.tgt_slot as u64;
local_reads[lidx as usize] = local_reads[lidx as usize] + 1;
}
},
IrKind::ArrLen => {
if (ins.flags & 3) == ARR_KIND_LOCAL {
local_reads[ins.a as u64 as usize] = local_reads[ins.a as u64 as usize] + 1;
}
},
_ => {},
}
}
let mut const_str_of_v: Vec<u32> = vec![OPT_U32_SENTINEL; nv as usize];
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::ConstS) {
const_str_of_v[ins.dst as u64 as usize] = ins.a;
}
}
let mut ui: Vec<u32> = vec![0; ctx.funcs[fi as usize].n_i as u64 as usize];
let mut uf: Vec<u32> = vec![0; ctx.funcs[fi as usize].n_f as u64 as usize];
let mut uv: Vec<u32> = vec![0; nv as usize];
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
{ let ins = ctx.funcs[fi as usize].insts[i as usize]; sub_uses_in_inst(ctx, ins, &mut ui, &mut uf, &mut uv) };
}
let m: u64 = ctx.funcs[fi as usize].insts.len() as u64;
let mut i: u64 = 0;
while i < m {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::CallBuiltin) && ins.flags == BuiltinFn::Sprintf.bytecode_tag() {
let rs: u32 = ins.dst;
let mut fuse_end: u64 = 0;
let mut print_ins: IrInst = ins;
let mut can_fuse: bool = false;
if i + 1 < m && uv[rs as u64 as usize] == 1 {
let p: IrInst = ctx.funcs[fi as usize].insts[(i + 1) as usize];
if matches!(p.kind, IrKind::PrintArgs) && ctx.arg_lists[p.a as u64 as usize].regs.len() == 1 && ctx.arg_lists[p.a as u64 as usize].regs[0] == rs {
can_fuse = true;
fuse_end = i + 2;
print_ins = p;
}
}
if !can_fuse && i + 2 < m && uv[rs as u64 as usize] <= 2 {
let st: IrInst = ctx.funcs[fi as usize].insts[(i + 1) as usize];
let p: IrInst = ctx.funcs[fi as usize].insts[(i + 2) as usize];
if matches!(p.kind, IrKind::PrintArgs) && ctx.arg_lists[p.a as u64 as usize].regs.len() == 1 && ctx.arg_lists[p.a as u64 as usize].regs[0] == rs {
if (matches!(st.kind, IrKind::StG) && st.a == rs && ctx.global_reads[st.dst as u64 as usize] == 0) || (matches!(st.kind, IrKind::StL) && st.a == rs && local_reads[st.dst as u64 as usize] == 0) {
can_fuse = true;
fuse_end = i + 3;
print_ins = p;
}
}
}
if !can_fuse && i + 3 < m && uv[rs as u64 as usize] == 1 {
let st: IrInst = ctx.funcs[fi as usize].insts[(i + 1) as usize];
let ld: IrInst = ctx.funcs[fi as usize].insts[(i + 2) as usize];
let p: IrInst = ctx.funcs[fi as usize].insts[(i + 3) as usize];
if matches!(p.kind, IrKind::PrintArgs) && ctx.arg_lists[p.a as u64 as usize].regs.len() == 1 {
let is_dead_g: bool = matches!(st.kind, IrKind::StG) && matches!(ld.kind, IrKind::LdG) && st.dst == ld.a && st.a == rs && ctx.global_reads[st.dst as u64 as usize] == 1;
let is_dead_l: bool = matches!(st.kind, IrKind::StL) && matches!(ld.kind, IrKind::LdL) && st.dst == ld.a && st.a == rs && local_reads[st.dst as u64 as usize] == 1;
if (is_dead_g || is_dead_l) && ctx.arg_lists[p.a as u64 as usize].regs[0] == ld.dst && uv[ld.dst as u64 as usize] == 1 {
can_fuse = true;
fuse_end = i + 4;
print_ins = p;
}
}
}
if can_fuse {
let sargs: Vec<u32> = rt::clone_vec(&ctx.arg_lists[ins.a as u64 as usize].regs);
if sargs.len() >= 1 {
let fmt_r: u32 = sargs[0];
let mut rest: Vec<u32> = Vec::new();
for k in 1..sargs.len() as u64 {
rest.push(sargs[k as usize]);
}
let nal: u32 = push_arg_list(ctx, rest, print_ins.line)?;
let mut fl: u8 = (print_ins.flags & 0x0f) | 0x10;
let mut mut_dst: u32 = fmt_r;
let csi: u32 = const_str_of_v[fmt_r as u64 as usize];
if csi != OPT_U32_SENTINEL {
let sp: ByteSpan = ctx.str_spans[csi as u64 as usize];
let lo: u64 = sp.off as u64;
let raw_fmt: Bytes = opt_bytes_copy(&ctx.str_blob[lo as usize..(lo + sp.len as u64) as usize]);
if let Some(pid) = try_compile_fmt(ctx, &raw_fmt) {
fl = fl | 0x20;
mut_dst = pid;
}
}
ctx.funcs[fi as usize].insts[i as usize] = mk_ir(IrKind::PrintFmt, fl, mut_dst, nal, print_ins.dst, print_ins.line);
for k in (i + 1)..fuse_end {
ctx.funcs[fi as usize].insts[k as usize] = mk_ir(IrKind::Nop, 0, 0, 0, 0, 0);
}
i = fuse_end;
continue;
}
}
}
i += 1;
}
// Step 8c: Insert `PinV` before any record-clobbering op when a `RecSpan` vreg is live.
let mut out: Vec<IrInst> = Vec::new();
for k in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[k as usize];
if matches!(ins.kind, IrKind::Nop) {
continue;
}
let clobbers: bool = match ins.kind {
IrKind::StFld | IrKind::IncFld | IrKind::Getline => true,
IrKind::StSpec => matches!(SpecialVar::from_u8_tag(ins.dst as u8), Some(SpecialVar::Nf) | Some(SpecialVar::Fs) | Some(SpecialVar::Rs) | Some(SpecialVar::Ofs) | Some(SpecialVar::Convfmt)),
IrKind::SubOp => {
let sm: IrSubMeta = ctx.sub_metas[ins.a as u64 as usize];
sm.tgt_kind == TGT_FLD_CONST || sm.tgt_kind == TGT_FLD_IREG
},
IrKind::CallFn => {
let cfi: u64 = FN_USER_BASE as u64 + ins.a as u64;
ctx.funcs[cfi as usize].effects.has(EFF_MAY_CLOBBER_REC)
},
_ => false,
};
if clobbers {
let p: u32 = k as u32;
let mut live_cnt: u32 = 0;
let mut live_r: u32 = 0;
for r in 0..nv {
if fv_first[r as usize] < p && fv_last[r as usize] >= p && ctx.funcs[fi as usize].v_ty[r as usize].has(AWK_TY_RECSPAN) {
live_cnt += 1;
live_r = r as u32;
}
}
if live_cnt == 1 {
out.push(mk_ir(IrKind::PinV, 0, live_r, 0, 0, ins.line));
} else if live_cnt > 1 {
out.push(mk_ir(IrKind::PinV, 1, 0, 0, 0, ins.line));
}
}
out.push(ins);
}
ctx.funcs[fi as usize].insts = out;
Ok(())
}
