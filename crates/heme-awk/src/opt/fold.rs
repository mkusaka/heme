//! `apps/bawk2/opt/fold.blood`.
use crate::*;

// ─── Pass 4: Const Fold / Algebraic Norm / Copy-Prop / CSE / DCE ─────────────
pub(crate) fn inst_is_pure_dce_safe(ins: IrInst) -> bool {
match ins.kind {
IrKind::Nop | IrKind::ConstI | IrKind::ConstF | IrKind::ConstS | IrKind::ConstU | IrKind::MovI | IrKind::MovF | IrKind::MovV | IrKind::I2F | IrKind::F2I | IrKind::V2I | IrKind::V2F | IrKind::I2V | IrKind::F2V | IrKind::ToStr | IrKind::AddI | IrKind::SubI | IrKind::MulI | IrKind::AddF | IrKind::SubF | IrKind::MulF | IrKind::NegF | IrKind::ConcatTake | IrKind::CmpI | IrKind::CmpF | IrKind::CmpV | IrKind::LdG | IrKind::LdL | IrKind::LdSpec | IrKind::ArrIn | IrKind::ArrLen | IrKind::MatchConst => true,
IrKind::LdFldV | IrKind::LdFldNum => (ins.flags & 1) != 0,
IrKind::CmpFieldNum => (ins.flags & 0x10) != 0,
IrKind::CallBuiltin => match BuiltinFn::from_u8_tag(ins.flags) {
Some(BuiltinFn::Atan2) | Some(BuiltinFn::Cos) | Some(BuiltinFn::Sin) | Some(BuiltinFn::Exp) | Some(BuiltinFn::Int) | Some(BuiltinFn::Index) | Some(BuiltinFn::Length) | Some(BuiltinFn::Substr) | Some(BuiltinFn::Tolower) | Some(BuiltinFn::Toupper) => true,
_ => false,
},
_ => false,
}
}

pub(crate) fn inst_def_bank_reg(ins: IrInst) -> (u8, u32) {
match ins.kind {
IrKind::ConstI | IrKind::MovI | IrKind::F2I | IrKind::V2I | IrKind::AddI | IrKind::SubI | IrKind::MulI | IrKind::CmpI | IrKind::CmpF | IrKind::CmpV | IrKind::CmpFieldNum | IrKind::ArrIn | IrKind::ArrLen | IrKind::ForInNext | IrKind::MatchConst | IrKind::MatchDyn | IrKind::SubOp | IrKind::Getline => (BANK_I, ins.dst),
IrKind::LdSpec => if (ins.flags & 0x10) != 0 {
(BANK_I, ins.dst)
} else {
(BANK_V, ins.dst)
},
IrKind::ConstF | IrKind::MovF | IrKind::I2F | IrKind::V2F | IrKind::DivModF | IrKind::AddF | IrKind::SubF | IrKind::MulF | IrKind::NegF | IrKind::PowF | IrKind::LdFldNum | IrKind::IncFld => (BANK_F, ins.dst),
IrKind::LdG => if ins.flags == BANK_F {
(BANK_F, ins.dst)
} else {
(BANK_V, ins.dst)
},
IrKind::ConstS | IrKind::ConstU | IrKind::MovV | IrKind::I2V | IrKind::F2V | IrKind::ToStr | IrKind::ConcatAppend | IrKind::ConcatTake | IrKind::LdL | IrKind::LdFldV | IrKind::ArrLd | IrKind::CallBuiltin => (BANK_V, ins.dst),
IrKind::CallFn => if ins.dst != OPT_U32_SENTINEL {
(BANK_V, ins.dst)
} else {
(255, 0)
},
_ => (255, 0),
}
}

pub(crate) fn inst_clobbers_mem(ins: IrInst) -> bool {
match ins.kind {
IrKind::CallFn | IrKind::SubOp | IrKind::Getline | IrKind::StG | IrKind::StL | IrKind::StSpec | IrKind::StFld | IrKind::IncFld | IrKind::ArrSt | IrKind::ArrAdd | IrKind::ArrDel | IrKind::ArrDelAll | IrKind::ForInBeg | IrKind::ForInNext | IrKind::ForInEnd => true,
IrKind::CallBuiltin => ins.flags == BuiltinFn::Split.bytecode_tag() || ins.flags == BuiltinFn::Match.bytecode_tag(),
_ => false,
}
}

pub(crate) fn inst_is_barrier(ins: IrInst) -> bool {
match ins.kind {
IrKind::Label | IrKind::Jmp | IrKind::JmpTrue | IrKind::JmpFalse | IrKind::EnterNumLoop | IrKind::Ret | IrKind::NextRec | IrKind::NextFile | IrKind::ExitProg => true,
_ => false,
}
}

pub(crate) fn inst_is_term(ins: IrInst) -> bool {
match ins.kind {
IrKind::Jmp | IrKind::Ret | IrKind::NextRec | IrKind::NextFile | IrKind::ExitProg => true,
_ => false,
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CseEntry {
pub kind: IrKind,
pub flags: u8,
pub a: u32,
pub b: u32,
pub dst: u32,
pub is_fld: bool,
}

pub(crate) fn sub_uses_in_inst(ctx: &OptCtx, ins: IrInst, ui: &mut Vec<u32>, uf: &mut Vec<u32>, uv: &mut Vec<u32>) {
match ins.kind {
IrKind::MovI | IrKind::I2F | IrKind::I2V => {
ui[ins.a as u64 as usize] = ui[ins.a as u64 as usize] + 1;
},
IrKind::JmpTrue | IrKind::JmpFalse => {
ui[ins.dst as u64 as usize] = ui[ins.dst as u64 as usize] + 1;
},
IrKind::MovF | IrKind::F2I | IrKind::F2V | IrKind::NegF => {
uf[ins.a as u64 as usize] = uf[ins.a as u64 as usize] + 1;
},
IrKind::StG => {
if (ins.flags & 0x0f) == BANK_F {
uf[ins.a as u64 as usize] = uf[ins.a as u64 as usize] + 1;
} else {
uv[ins.a as u64 as usize] = uv[ins.a as u64 as usize] + 1;
}
},
IrKind::MovV | IrKind::V2I | IrKind::V2F | IrKind::StL | IrKind::StSpec => {
uv[ins.a as u64 as usize] = uv[ins.a as u64 as usize] + 1;
},
IrKind::ToStr => {
if ins.flags == BANK_I {
ui[ins.a as u64 as usize] = ui[ins.a as u64 as usize] + 1;
} else if ins.flags == BANK_F {
uf[ins.a as u64 as usize] = uf[ins.a as u64 as usize] + 1;
} else {
uv[ins.a as u64 as usize] = uv[ins.a as u64 as usize] + 1;
}
},
IrKind::PinV => {
if ins.flags == 0 {
uv[ins.dst as u64 as usize] = uv[ins.dst as u64 as usize] + 1;
}
},
IrKind::AddI | IrKind::SubI | IrKind::MulI | IrKind::CmpI => {
ui[ins.a as u64 as usize] = ui[ins.a as u64 as usize] + 1;
ui[ins.b as u64 as usize] = ui[ins.b as u64 as usize] + 1;
},
IrKind::DivModF | IrKind::AddF | IrKind::SubF | IrKind::MulF | IrKind::PowF | IrKind::CmpF => {
uf[ins.a as u64 as usize] = uf[ins.a as u64 as usize] + 1;
uf[ins.b as u64 as usize] = uf[ins.b as u64 as usize] + 1;
},
IrKind::CmpV | IrKind::ConcatTake | IrKind::MatchDyn => {
uv[ins.a as u64 as usize] = uv[ins.a as u64 as usize] + 1;
uv[ins.b as u64 as usize] = uv[ins.b as u64 as usize] + 1;
},
IrKind::ConcatAppend => {
uv[ins.dst as u64 as usize] = uv[ins.dst as u64 as usize] + 1;
uv[ins.a as u64 as usize] = uv[ins.a as u64 as usize] + 1;
},
IrKind::CmpFieldNum => {
if (ins.flags & 0x10) == 0 {
ui[ins.a as u64 as usize] = ui[ins.a as u64 as usize] + 1;
}
uf[ins.b as u64 as usize] = uf[ins.b as u64 as usize] + 1;
},
IrKind::Ret => {
if ins.flags == BANK_I {
ui[ins.a as u64 as usize] = ui[ins.a as u64 as usize] + 1;
} else if ins.flags == BANK_F {
uf[ins.a as u64 as usize] = uf[ins.a as u64 as usize] + 1;
} else if ins.flags == BANK_V {
uv[ins.a as u64 as usize] = uv[ins.a as u64 as usize] + 1;
}
},
IrKind::LdFldV | IrKind::LdFldNum => {
if (ins.flags & 1) == 0 {
ui[ins.a as u64 as usize] = ui[ins.a as u64 as usize] + 1;
}
},
IrKind::StFld => {
if (ins.flags & 1) == 0 {
ui[ins.dst as u64 as usize] = ui[ins.dst as u64 as usize] + 1;
}
uv[ins.a as u64 as usize] = uv[ins.a as u64 as usize] + 1;
},
IrKind::IncFld => {
if (ins.flags & 0x10) == 0 {
ui[ins.a as u64 as usize] = ui[ins.a as u64 as usize] + 1;
}
},
IrKind::ExitProg => {
if ins.flags == 1 {
ui[ins.a as u64 as usize] = ui[ins.a as u64 as usize] + 1;
}
},
IrKind::ArrLd | IrKind::ArrIn => {
uv[ins.b as u64 as usize] = uv[ins.b as u64 as usize] + 1;
},
IrKind::ArrSt => {
uv[ins.a as u64 as usize] = uv[ins.a as u64 as usize] + 1;
uv[ins.b as u64 as usize] = uv[ins.b as u64 as usize] + 1;
},
IrKind::ArrAdd => {
uv[ins.a as u64 as usize] = uv[ins.a as u64 as usize] + 1;
uf[ins.b as u64 as usize] = uf[ins.b as u64 as usize] + 1;
},
IrKind::ArrDel | IrKind::MatchConst => {
uv[ins.a as u64 as usize] = uv[ins.a as u64 as usize] + 1;
},
IrKind::ForInNext => {
uv[ins.a as u64 as usize] = uv[ins.a as u64 as usize] + 1;
},
IrKind::PrintRec => {
if (ins.flags & 0x0f) != RedirKind::None.bytecode_tag() {
uv[ins.dst as u64 as usize] = uv[ins.dst as u64 as usize] + 1;
}
},
IrKind::PrintArgs => {
if (ins.flags & 0x0f) != RedirKind::None.bytecode_tag() {
uv[ins.dst as u64 as usize] = uv[ins.dst as u64 as usize] + 1;
}
let rs = &ctx.arg_lists[ins.a as u64 as usize].regs;
for k in 0..rs.len() as u64 {
let ridx: u64 = rs[k as usize] as u64;
uv[ridx as usize] = uv[ridx as usize] + 1;
}
},
IrKind::PrintFmt => {
if (ins.flags & 0x20) == 0 {
uv[ins.dst as u64 as usize] = uv[ins.dst as u64 as usize] + 1;
}
if (ins.flags & 0x0f) != RedirKind::None.bytecode_tag() {
uv[ins.b as u64 as usize] = uv[ins.b as u64 as usize] + 1;
}
let rs = &ctx.arg_lists[ins.a as u64 as usize].regs;
for k in 0..rs.len() as u64 {
let ridx: u64 = rs[k as usize] as u64;
uv[ridx as usize] = uv[ridx as usize] + 1;
}
},
IrKind::CallBuiltin => {
let rs = &ctx.arg_lists[ins.a as u64 as usize].regs;
for k in 0..rs.len() as u64 {
let ridx: u64 = rs[k as usize] as u64;
uv[ridx as usize] = uv[ridx as usize] + 1;
}
},
IrKind::CallFn => {
let mid: u64 = ins.b as u64;
for k in 0..ctx.call_metas[mid as usize].args.len() as u64 {
let ca: IrCallArg = ctx.call_metas[mid as usize].args[k as usize];
if ca.arg_kind == ARG_KIND_VREG {
uv[ca.slot as u64 as usize] = uv[ca.slot as u64 as usize] + 1;
} else if ca.arg_kind == ARG_KIND_LOCAL && ca.snap != OPT_U32_SENTINEL {
uv[ca.snap as u64 as usize] = uv[ca.snap as u64 as usize] + 1;
}
}
},
IrKind::SubOp => {
let sm: IrSubMeta = ctx.sub_metas[ins.a as u64 as usize];
if sm.pat_is_vreg {
uv[sm.pat_slot as u64 as usize] = uv[sm.pat_slot as u64 as usize] + 1;
}
uv[sm.repl_vreg as u64 as usize] = uv[sm.repl_vreg as u64 as usize] + 1;
if sm.tgt_kind == TGT_FLD_IREG {
ui[sm.tgt_slot as u64 as usize] = ui[sm.tgt_slot as u64 as usize] + 1;
}
if sm.tgt_kind == TGT_ARR_ELEM {
uv[sm.key_vreg as u64 as usize] = uv[sm.key_vreg as u64 as usize] + 1;
}
},
IrKind::Getline => {
let gm: IrGetlineMeta = ctx.getline_metas[ins.a as u64 as usize];
if gm.tgt_kind == TGT_FLD_IREG {
ui[gm.tgt_slot as u64 as usize] = ui[gm.tgt_slot as u64 as usize] + 1;
}
if gm.tgt_kind == TGT_ARR_ELEM {
uv[gm.key_vreg as u64 as usize] = uv[gm.key_vreg as u64 as usize] + 1;
}
if matches!(gm.mode, GetlineMode::FromFile) || matches!(gm.mode, GetlineMode::IntoVarFile) || matches!(gm.mode, GetlineMode::FromPipe) || matches!(gm.mode, GetlineMode::IntoVarPipe) {
uv[gm.src_vreg as u64 as usize] = uv[gm.src_vreg as u64 as usize] + 1;
}
},
_ => {},
}
}

pub(crate) fn count_global_reads(ctx: &mut OptCtx) {
let ng: u64 = ctx.global_names.len() as u64;
ctx.global_reads = vec![0; ng as usize];
for fi in 0..ctx.funcs.len() as u64 {
if !ctx.funcs[fi as usize].active {
continue;
}
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
match ins.kind {
IrKind::LdG => {
ctx.global_reads[ins.a as u64 as usize] = ctx.global_reads[ins.a as u64 as usize] + 1;
},
IrKind::CallFn => {
let mid: u64 = ins.b as u64;
for k in 0..ctx.call_metas[mid as usize].args.len() as u64 {
let ca: IrCallArg = ctx.call_metas[mid as usize].args[k as usize];
if ca.arg_kind == ARG_KIND_GLOBAL {
ctx.global_reads[ca.slot as u64 as usize] = ctx.global_reads[ca.slot as u64 as usize] + 1;
}
}
},
IrKind::SubOp => {
let sm: IrSubMeta = ctx.sub_metas[ins.a as u64 as usize];
if sm.tgt_kind == TGT_GLOBAL_V {
ctx.global_reads[sm.tgt_slot as u64 as usize] = ctx.global_reads[sm.tgt_slot as u64 as usize] + 1;
}
},
IrKind::ArrLen => {
if (ins.flags & 3) == ARR_KIND_GLOBAL {
ctx.global_reads[ins.a as u64 as usize] = ctx.global_reads[ins.a as u64 as usize] + 1;
}
},
_ => {},
}
}
}
}

pub(crate) fn rewrite_reg(r: u32, tbl: &Vec<u32>) -> u32 {
let mut cur: u32 = r;
let mut steps: u32 = 0;
while (cur as u64) < tbl.len() as u64 && tbl[cur as u64 as usize] != OPT_U32_SENTINEL && steps < 32 {
cur = tbl[cur as u64 as usize];
steps += 1;
}
cur
}

pub(crate) fn rewrite_inst_uses(ctx: &mut OptCtx, ins: IrInst, ci: &Vec<u32>, cf: &Vec<u32>, cv: &Vec<u32>) -> IrInst {
let mut r: IrInst = ins;
match r.kind {
IrKind::MovI | IrKind::I2F | IrKind::I2V => {
r.a = rewrite_reg(r.a, ci);
},
IrKind::JmpTrue | IrKind::JmpFalse => {
r.dst = rewrite_reg(r.dst, ci);
},
IrKind::MovF | IrKind::F2I | IrKind::F2V | IrKind::NegF => {
r.a = rewrite_reg(r.a, cf);
},
IrKind::StG => {
if (r.flags & 0x0f) == BANK_F {
r.a = rewrite_reg(r.a, cf);
} else {
r.a = rewrite_reg(r.a, cv);
}
},
IrKind::MovV | IrKind::V2I | IrKind::V2F | IrKind::StL | IrKind::StSpec => {
r.a = rewrite_reg(r.a, cv);
},
IrKind::ToStr => {
if r.flags == BANK_I {
r.a = rewrite_reg(r.a, ci);
} else if r.flags == BANK_F {
r.a = rewrite_reg(r.a, cf);
} else {
r.a = rewrite_reg(r.a, cv);
}
},
IrKind::PinV => {
if r.flags == 0 {
r.dst = rewrite_reg(r.dst, cv);
}
},
IrKind::AddI | IrKind::SubI | IrKind::MulI | IrKind::CmpI => {
r.a = rewrite_reg(r.a, ci);
r.b = rewrite_reg(r.b, ci);
},
IrKind::DivModF | IrKind::AddF | IrKind::SubF | IrKind::MulF | IrKind::PowF | IrKind::CmpF => {
r.a = rewrite_reg(r.a, cf);
r.b = rewrite_reg(r.b, cf);
},
IrKind::CmpV | IrKind::ConcatTake | IrKind::MatchDyn => {
r.a = rewrite_reg(r.a, cv);
r.b = rewrite_reg(r.b, cv);
},
IrKind::ConcatAppend => {
r.a = rewrite_reg(r.a, cv);
},
IrKind::CmpFieldNum => {
if (r.flags & 0x10) == 0 {
r.a = rewrite_reg(r.a, ci);
}
r.b = rewrite_reg(r.b, cf);
},
IrKind::Ret => {
if r.flags == BANK_I {
r.a = rewrite_reg(r.a, ci);
} else if r.flags == BANK_F {
r.a = rewrite_reg(r.a, cf);
} else if r.flags == BANK_V {
r.a = rewrite_reg(r.a, cv);
}
},
IrKind::LdFldV | IrKind::LdFldNum => {
if (r.flags & 1) == 0 {
r.a = rewrite_reg(r.a, ci);
}
},
IrKind::StFld => {
if (r.flags & 1) == 0 {
r.dst = rewrite_reg(r.dst, ci);
}
r.a = rewrite_reg(r.a, cv);
},
IrKind::IncFld => {
if (r.flags & 0x10) == 0 {
r.a = rewrite_reg(r.a, ci);
}
},
IrKind::ExitProg => {
if r.flags == 1 {
r.a = rewrite_reg(r.a, ci);
}
},
IrKind::ArrLd | IrKind::ArrIn => {
r.b = rewrite_reg(r.b, cv);
},
IrKind::ArrSt => {
r.a = rewrite_reg(r.a, cv);
r.b = rewrite_reg(r.b, cv);
},
IrKind::ArrAdd => {
r.a = rewrite_reg(r.a, cv);
r.b = rewrite_reg(r.b, cf);
},
IrKind::ArrDel | IrKind::MatchConst => {
r.a = rewrite_reg(r.a, cv);
},
IrKind::PrintRec => {
if (r.flags & 0x0f) != RedirKind::None.bytecode_tag() {
r.dst = rewrite_reg(r.dst, cv);
}
},
IrKind::PrintArgs => {
if (r.flags & 0x0f) != RedirKind::None.bytecode_tag() {
r.dst = rewrite_reg(r.dst, cv);
}
let al: u64 = r.a as u64;
for k in 0..ctx.arg_lists[al as usize].regs.len() as u64 {
ctx.arg_lists[al as usize].regs[k as usize] = rewrite_reg(ctx.arg_lists[al as usize].regs[k as usize], cv);
}
},
IrKind::PrintFmt => {
if (r.flags & 0x20) == 0 {
r.dst = rewrite_reg(r.dst, cv);
}
if (r.flags & 0x0f) != RedirKind::None.bytecode_tag() {
r.b = rewrite_reg(r.b, cv);
}
let al: u64 = r.a as u64;
for k in 0..ctx.arg_lists[al as usize].regs.len() as u64 {
ctx.arg_lists[al as usize].regs[k as usize] = rewrite_reg(ctx.arg_lists[al as usize].regs[k as usize], cv);
}
},
IrKind::CallBuiltin => {
let al: u64 = r.a as u64;
for k in 0..ctx.arg_lists[al as usize].regs.len() as u64 {
ctx.arg_lists[al as usize].regs[k as usize] = rewrite_reg(ctx.arg_lists[al as usize].regs[k as usize], cv);
}
},
IrKind::CallFn => {
let mid: u64 = r.b as u64;
for k in 0..ctx.call_metas[mid as usize].args.len() as u64 {
let ca: IrCallArg = ctx.call_metas[mid as usize].args[k as usize];
if ca.arg_kind == ARG_KIND_VREG {
ctx.call_metas[mid as usize].args[k as usize].slot = rewrite_reg(ca.slot, cv);
} else if ca.arg_kind == ARG_KIND_LOCAL && ca.snap != OPT_U32_SENTINEL {
ctx.call_metas[mid as usize].args[k as usize].snap = rewrite_reg(ca.snap, cv);
}
}
},
IrKind::SubOp => {
let mid: u64 = r.a as u64;
if ctx.sub_metas[mid as usize].pat_is_vreg {
ctx.sub_metas[mid as usize].pat_slot = rewrite_reg(ctx.sub_metas[mid as usize].pat_slot, cv);
}
ctx.sub_metas[mid as usize].repl_vreg = rewrite_reg(ctx.sub_metas[mid as usize].repl_vreg, cv);
if ctx.sub_metas[mid as usize].tgt_kind == TGT_FLD_IREG {
ctx.sub_metas[mid as usize].tgt_slot = rewrite_reg(ctx.sub_metas[mid as usize].tgt_slot, ci);
}
if ctx.sub_metas[mid as usize].tgt_kind == TGT_ARR_ELEM {
ctx.sub_metas[mid as usize].key_vreg = rewrite_reg(ctx.sub_metas[mid as usize].key_vreg, cv);
}
},
IrKind::Getline => {
let mid: u64 = r.a as u64;
if ctx.getline_metas[mid as usize].tgt_kind == TGT_FLD_IREG {
ctx.getline_metas[mid as usize].tgt_slot = rewrite_reg(ctx.getline_metas[mid as usize].tgt_slot, ci);
}
if ctx.getline_metas[mid as usize].tgt_kind == TGT_ARR_ELEM {
ctx.getline_metas[mid as usize].key_vreg = rewrite_reg(ctx.getline_metas[mid as usize].key_vreg, cv);
}
let m: GetlineMode = ctx.getline_metas[mid as usize].mode;
if matches!(m, GetlineMode::FromFile) || matches!(m, GetlineMode::IntoVarFile) || matches!(m, GetlineMode::FromPipe) || matches!(m, GetlineMode::IntoVarPipe) {
ctx.getline_metas[mid as usize].src_vreg = rewrite_reg(ctx.getline_metas[mid as usize].src_vreg, cv);
}
},
_ => {},
}
r
}

pub(crate) fn kill_reg_in_tbl(tbl: &mut Vec<u32>, reg: u32) {
if (reg as u64) < tbl.len() as u64 {
tbl[reg as u64 as usize] = OPT_U32_SENTINEL;
}
for slot in tbl.iter_mut() {
if *slot == reg {
*slot = OPT_U32_SENTINEL;
}
}
}

pub(crate) fn pass4_fold_func(ctx: &mut OptCtx, fi: u64) -> Result<bool, CompileError> {
let mut changed: bool = false;
let ni: u64 = ctx.funcs[fi as usize].n_i as u64;
let mut nf: u64 = ctx.funcs[fi as usize].n_f as u64;
let nv: u64 = ctx.funcs[fi as usize].n_v as u64;
let ng: u64 = ctx.global_names.len() as u64;
let nl: u64 = ctx.funcs[fi as usize].local_names.len() as u64;
let mut ci: Vec<u32> = vec![OPT_U32_SENTINEL; ni as usize];
let mut cf: Vec<u32> = vec![OPT_U32_SENTINEL; nf as usize];
let mut cv: Vec<u32> = vec![OPT_U32_SENTINEL; nv as usize];
let mut ki_has: Vec<bool> = vec![false; ni as usize];
let mut ki_val: Vec<i64> = vec![0; ni as usize];
let mut kf_has: Vec<bool> = vec![false; nf as usize];
let mut kf_val: Vec<f64> = vec![0.0; nf as usize];
let mut kv_is_i: Vec<bool> = vec![false; nv as usize];
let mut kv_ireg: Vec<u32> = vec![0; nv as usize];
let mut kv_is_f: Vec<bool> = vec![false; nv as usize];
let mut kv_freg: Vec<u32> = vec![0; nv as usize];
let mut kv_is_fld: Vec<bool> = vec![false; nv as usize];
let mut kv_fld_const: Vec<bool> = vec![false; nv as usize];
let mut kv_fld_k: Vec<u32> = vec![0; nv as usize];
let mut kv_fld_out_idx: Vec<u64> = vec![0; nv as usize];
let mut not_of: Vec<u32> = vec![OPT_U32_SENTINEL; ni as usize];
let mut bi_bool: Vec<bool> = vec![false; ni as usize];
let mut bf_nnz: Vec<bool> = vec![false; nf as usize];
for k in 0..ni {
bi_bool[k as usize] = ctx.funcs[fi as usize].i_is_bool[k as usize];
}
for k in 0..nf {
bf_nnz[k as usize] = ctx.funcs[fi as usize].f_non_neg_zero[k as usize];
}
let mut g_val: Vec<u32> = vec![OPT_U32_SENTINEL; ng as usize];
let mut l_val: Vec<u32> = vec![OPT_U32_SENTINEL; nl as usize];
let mut cse: Vec<CseEntry> = Vec::new();
let n: u64 = ctx.funcs[fi as usize].insts.len() as u64;
let mut out: Vec<IrInst> = Vec::with_capacity(n as usize);
let mut dead_tail: bool = false;
let mut ui_pre: Vec<u32> = vec![0; ni as usize];
let mut uf_pre: Vec<u32> = vec![0; nf as usize];
let mut uv_pre: Vec<u32> = vec![0; nv as usize];
for pidx in 0..n {
{ let ins = ctx.funcs[fi as usize].insts[pidx as usize]; sub_uses_in_inst(ctx, ins, &mut ui_pre, &mut uf_pre, &mut uv_pre) };
}
for idx in 0..n {
let mut ins: IrInst = ctx.funcs[fi as usize].insts[idx as usize];
if matches!(ins.kind, IrKind::Nop) {
continue;
}
if dead_tail && !matches!(ins.kind, IrKind::Label) {
changed = true;
continue;
}
if matches!(ins.kind, IrKind::Label) {
dead_tail = false;
for k in 0..ni {
ci[k as usize] = OPT_U32_SENTINEL;
ki_has[k as usize] = false;
not_of[k as usize] = OPT_U32_SENTINEL;
bi_bool[k as usize] = ctx.funcs[fi as usize].i_is_bool[k as usize];
}
for k in 0..nf {
cf[k as usize] = OPT_U32_SENTINEL;
kf_has[k as usize] = false;
bf_nnz[k as usize] = ctx.funcs[fi as usize].f_non_neg_zero[k as usize];
}
for k in 0..nv {
cv[k as usize] = OPT_U32_SENTINEL;
kv_is_i[k as usize] = false;
kv_is_f[k as usize] = false;
kv_is_fld[k as usize] = false;
}
for k in 0..ng {
g_val[k as usize] = OPT_U32_SENTINEL;
}
for k in 0..nl {
l_val[k as usize] = OPT_U32_SENTINEL;
}
cse.clear();
out.push(ins);
continue;
}
let orig_a: u32 = ins.a;
let orig_b: u32 = ins.b;
ins = rewrite_inst_uses(ctx, ins, &ci, &cf, &cv);
// Simplify V2I/V2F of just-boxed I2V/F2V.
if matches!(ins.kind, IrKind::V2F) && kv_is_f[ins.a as u64 as usize] {
let src_f: u32 = kv_freg[ins.a as u64 as usize];
ins = mk_ir(IrKind::MovF, 0, ins.dst, src_f, 0, ins.line);
changed = true;
} else if matches!(ins.kind, IrKind::V2F) && kv_is_i[ins.a as u64 as usize] {
let src_i: u32 = kv_ireg[ins.a as u64 as usize];
ins = mk_ir(IrKind::I2F, 0, ins.dst, src_i, 0, ins.line);
changed = true;
} else if matches!(ins.kind, IrKind::V2I) && ins.flags == 0 && kv_is_i[ins.a as u64 as usize] {
let src_i: u32 = kv_ireg[ins.a as u64 as usize];
ins = mk_ir(IrKind::MovI, 0, ins.dst, src_i, 0, ins.line);
changed = true;
} else if matches!(ins.kind, IrKind::V2I) && ins.flags == 1 && kv_is_i[ins.a as u64 as usize] {
let src_i: u32 = kv_ireg[ins.a as u64 as usize];
if bi_bool[src_i as u64 as usize] {
ins = mk_ir(IrKind::MovI, 0, ins.dst, src_i, 0, ins.line);
changed = true;
}
}
// Fuse single-use V2F(LdFldV) -> LdFldNum when no record-clobber intervened.
if matches!(ins.kind, IrKind::V2F) && kv_is_fld[ins.a as u64 as usize] && uv_pre[ins.a as u64 as usize] == 1 {
let fa: u64 = ins.a as u64;
if kv_fld_const[fa as usize] {
ins = mk_ir(IrKind::LdFldNum, 1, ins.dst, kv_fld_k[fa as usize], 0, ins.line);
changed = true;
} else if orig_a == ins.a && !out.is_empty() && kv_fld_out_idx[fa as usize] + 1 == out.len() as u64 {
out[kv_fld_out_idx[fa as usize] as usize] = mk_ir(IrKind::Nop, 0, 0, 0, 0, 0);
ins = mk_ir(IrKind::LdFldNum, 0, ins.dst, kv_fld_k[fa as usize], 0, ins.line);
changed = true;
}
}
// Fuse CmpV(LdFldV, num) / CmpV(num, LdFldV) -> CmpFieldNum.
if matches!(ins.kind, IrKind::CmpV) {
let fa: u64 = ins.a as u64;
let fb: u64 = ins.b as u64;
let a_is_fld: bool = kv_is_fld[fa as usize];
let b_is_fld: bool = kv_is_fld[fb as usize];
let a_is_num: bool = kv_is_f[fa as usize] || kv_is_i[fa as usize];
let b_is_num: bool = kv_is_f[fb as usize] || kv_is_i[fb as usize];
if (a_is_fld && b_is_num && !b_is_fld) || (b_is_fld && a_is_num && !a_is_fld) {
let fld_on_a: bool = a_is_fld;
let fv: u64 = if fld_on_a {
fa
} else {
fb
};
let num_v: u64 = if fld_on_a {
fb
} else {
fa
};
let fld_orig: u32 = if fld_on_a {
orig_a
} else {
orig_b
};
let fc: bool = kv_fld_const[fv as usize];
let oi: u64 = kv_fld_out_idx[fv as usize];
let dyn_adj: bool = !fc && uv_pre[fv as usize] == 1 && fld_orig == fv as u32 && !out.is_empty() && oi + 1 == out.len() as u64;
if fc || dyn_adj {
let nf_reg: u32 = if kv_is_f[num_v as usize] {
kv_freg[num_v as usize]
} else {
let nr: u32 = fresh_f(&mut ctx.funcs[fi as usize], true);
cf.push(OPT_U32_SENTINEL);
kf_has.push(false);
kf_val.push(0.0);
bf_nnz.push(true);
nf += 1;
out.push(mk_ir(IrKind::I2F, 0, nr, kv_ireg[num_v as usize], 0, ins.line));
nr
};
if dyn_adj {
out[oi as usize] = mk_ir(IrKind::Nop, 0, 0, 0, 0, 0);
}
let rop0: RelOp = rel_op_of_tag(ins.flags);
let rop: RelOp = if fld_on_a {
rop0
} else {
flip_rel_op(rop0)
};
let cfl: u8 = rop.bytecode_tag() | (if fc {
0x10
} else {
0
});
ins = mk_ir(IrKind::CmpFieldNum, cfl, ins.dst, kv_fld_k[fv as usize], nf_reg, ins.line);
changed = true;
}
}
}
// Convert LdG/LdL to MovV when recently stored/loaded in same block.
if matches!(ins.kind, IrKind::LdG) && ins.flags == BANK_V && g_val[ins.a as u64 as usize] != OPT_U32_SENTINEL {
ins = mk_ir(IrKind::MovV, 0, ins.dst, g_val[ins.a as u64 as usize], 0, ins.line);
changed = true;
} else if matches!(ins.kind, IrKind::LdL) && ins.flags == BANK_V && l_val[ins.a as u64 as usize] != OPT_U32_SENTINEL {
ins = mk_ir(IrKind::MovV, 0, ins.dst, l_val[ins.a as u64 as usize], 0, ins.line);
changed = true;
}
// Fold `!!b -> b` ONLY when `b` is proven boolean.
if matches!(ins.kind, IrKind::CmpI) && ins.flags == RelOp::Eq.bytecode_tag() {
let is_a_zero: bool = ki_has[ins.a as u64 as usize] && ki_val[ins.a as u64 as usize] == 0;
let is_b_zero: bool = ki_has[ins.b as u64 as usize] && ki_val[ins.b as u64 as usize] == 0;
let inner: u32 = if is_b_zero {
ins.a
} else if is_a_zero {
ins.b
} else {
OPT_U32_SENTINEL
};
if inner != OPT_U32_SENTINEL && not_of[inner as u64 as usize] != OPT_U32_SENTINEL {
let orig: u32 = not_of[inner as u64 as usize];
if bi_bool[orig as u64 as usize] {
ins = mk_ir(IrKind::MovI, 0, ins.dst, orig, 0, ins.line);
changed = true;
}
}
}
// Algebraic normalization: canonicalize commutative ops (const on RHS) & flip Gt/Ge -> Lt/Le.
match ins.kind {
IrKind::AddI | IrKind::MulI => {
if ki_has[ins.a as u64 as usize] && !ki_has[ins.b as u64 as usize] {
let t: u32 = ins.a;
ins.a = ins.b;
ins.b = t;
changed = true;
}
},
IrKind::AddF | IrKind::MulF => {
if kf_has[ins.a as u64 as usize] && !kf_has[ins.b as u64 as usize] {
let t: u32 = ins.a;
ins.a = ins.b;
ins.b = t;
changed = true;
}
// Elide `+ 0.0` ONLY when non-neg-zero is proved!
if matches!(ins.kind, IrKind::AddF) && kf_has[ins.b as u64 as usize] && kf_val[ins.b as u64 as usize] == 0.0 && bf_nnz[ins.a as u64 as usize] {
ins = mk_ir(IrKind::MovF, 0, ins.dst, ins.a, 0, ins.line);
changed = true;
}
},
IrKind::CmpI | IrKind::CmpF | IrKind::CmpV => {
let rop: RelOp = rel_op_of_tag(ins.flags);
if matches!(rop, RelOp::Gt) || matches!(rop, RelOp::Ge) {
let t: u32 = ins.a;
ins.a = ins.b;
ins.b = t;
ins.flags = flip_rel_op(rop).bytecode_tag();
changed = true;
} else if (matches!(rop, RelOp::Eq) || matches!(rop, RelOp::Ne)) {
let a_c: bool = if matches!(ins.kind, IrKind::CmpI) {
ki_has[ins.a as u64 as usize]
} else if matches!(ins.kind, IrKind::CmpF) {
kf_has[ins.a as u64 as usize]
} else {
false
};
let b_c: bool = if matches!(ins.kind, IrKind::CmpI) {
ki_has[ins.b as u64 as usize]
} else if matches!(ins.kind, IrKind::CmpF) {
kf_has[ins.b as u64 as usize]
} else {
false
};
if a_c && !b_c {
let t: u32 = ins.a;
ins.a = ins.b;
ins.b = t;
changed = true;
}
}
},
_ => {},
}
// Constant folding (never fold DivModF by 0.0; preserve -0.0 via opt_neg_f64).
match ins.kind {
IrKind::I2F => {
if ki_has[ins.a as u64 as usize] {
let fv: f64 = ki_val[ins.a as u64 as usize] as f64;
let fc: u32 = add_f_const(ctx, fv, ins.line)?;
ins = mk_ir(IrKind::ConstF, 0, ins.dst, fc, 0, ins.line);
changed = true;
}
},
IrKind::F2I => {
if kf_has[ins.a as u64 as usize] && is_exact_i53(kf_val[ins.a as u64 as usize]) {
let ic: u32 = add_i_const(ctx, kf_val[ins.a as u64 as usize] as i64, ins.line)?;
ins = mk_ir(IrKind::ConstI, 0, ins.dst, ic, 0, ins.line);
changed = true;
}
},
IrKind::NegF => {
if kf_has[ins.a as u64 as usize] {
let nv_: f64 = opt_neg_f64(kf_val[ins.a as u64 as usize]);
let fc: u32 = add_f_const(ctx, nv_, ins.line)?;
ins = mk_ir(IrKind::ConstF, 0, ins.dst, fc, 0, ins.line);
changed = true;
}
},
IrKind::AddI => {
if ki_has[ins.a as u64 as usize] && ki_has[ins.b as u64 as usize] {
if let Some(v) = checked_i53_add(ki_val[ins.a as u64 as usize], ki_val[ins.b as u64 as usize]) {
let c: u32 = add_i_const(ctx, v, ins.line)?;
ins = mk_ir(IrKind::ConstI, 0, ins.dst, c, 0, ins.line);
changed = true;
}
}
},
IrKind::SubI => {
if ki_has[ins.a as u64 as usize] && ki_has[ins.b as u64 as usize] {
if let Some(v) = checked_i53_sub(ki_val[ins.a as u64 as usize], ki_val[ins.b as u64 as usize]) {
let c: u32 = add_i_const(ctx, v, ins.line)?;
ins = mk_ir(IrKind::ConstI, 0, ins.dst, c, 0, ins.line);
changed = true;
}
}
},
IrKind::MulI => {
if ki_has[ins.a as u64 as usize] && ki_has[ins.b as u64 as usize] {
if let Some(v) = checked_i53_mul(ki_val[ins.a as u64 as usize], ki_val[ins.b as u64 as usize]) {
let c: u32 = add_i_const(ctx, v, ins.line)?;
ins = mk_ir(IrKind::ConstI, 0, ins.dst, c, 0, ins.line);
changed = true;
}
}
},
IrKind::AddF => {
if kf_has[ins.a as u64 as usize] && kf_has[ins.b as u64 as usize] {
let c: u32 = add_f_const(ctx, kf_val[ins.a as u64 as usize] + kf_val[ins.b as u64 as usize], ins.line)?;
ins = mk_ir(IrKind::ConstF, 0, ins.dst, c, 0, ins.line);
changed = true;
}
},
IrKind::SubF => {
if kf_has[ins.a as u64 as usize] && kf_has[ins.b as u64 as usize] {
let c: u32 = add_f_const(ctx, kf_val[ins.a as u64 as usize] - kf_val[ins.b as u64 as usize], ins.line)?;
ins = mk_ir(IrKind::ConstF, 0, ins.dst, c, 0, ins.line);
changed = true;
}
},
IrKind::MulF => {
if kf_has[ins.a as u64 as usize] && kf_has[ins.b as u64 as usize] {
let c: u32 = add_f_const(ctx, kf_val[ins.a as u64 as usize] * kf_val[ins.b as u64 as usize], ins.line)?;
ins = mk_ir(IrKind::ConstF, 0, ins.dst, c, 0, ins.line);
changed = true;
}
},
IrKind::DivModF => {
if kf_has[ins.a as u64 as usize] && kf_has[ins.b as u64 as usize] && kf_val[ins.b as u64 as usize] != 0.0 {
let res: Option<f64> = if ins.flags == 0 {
Some(kf_val[ins.a as u64 as usize] / kf_val[ins.b as u64 as usize])
} else {
awk_mod(kf_val[ins.a as u64 as usize], kf_val[ins.b as u64 as usize]).ok()
};
if let Some(v) = res {
let c: u32 = add_f_const(ctx, v, ins.line)?;
ins = mk_ir(IrKind::ConstF, 0, ins.dst, c, 0, ins.line);
changed = true;
}
}
},
IrKind::CmpI => {
if ki_has[ins.a as u64 as usize] && ki_has[ins.b as u64 as usize] {
let v: i64 = eval_rel_i(rel_op_of_tag(ins.flags), ki_val[ins.a as u64 as usize], ki_val[ins.b as u64 as usize]);
let c: u32 = add_i_const(ctx, v, ins.line)?;
ins = mk_ir(IrKind::ConstI, 0, ins.dst, c, 0, ins.line);
changed = true;
}
},
IrKind::CmpF => {
if kf_has[ins.a as u64 as usize] && kf_has[ins.b as u64 as usize] {
let v: i64 = eval_rel_f(rel_op_of_tag(ins.flags), kf_val[ins.a as u64 as usize], kf_val[ins.b as u64 as usize]);
let c: u32 = add_i_const(ctx, v, ins.line)?;
ins = mk_ir(IrKind::ConstI, 0, ins.dst, c, 0, ins.line);
changed = true;
}
},
IrKind::JmpTrue => {
if ki_has[ins.dst as u64 as usize] {
changed = true;
if ki_val[ins.dst as u64 as usize] != 0 {
ins = mk_ir(IrKind::Jmp, 0, 0, ins.a, 0, ins.line);
} else {
continue;
}
}
},
IrKind::JmpFalse => {
if ki_has[ins.dst as u64 as usize] {
changed = true;
if ki_val[ins.dst as u64 as usize] == 0 {
ins = mk_ir(IrKind::Jmp, 0, 0, ins.a, 0, ins.line);
} else {
continue;
}
}
},
_ => {},
}
// Local CSE for pure non-move ops.
let is_cse_cand: bool = match ins.kind {
IrKind::ConstI | IrKind::ConstF | IrKind::ConstS | IrKind::I2F | IrKind::AddI | IrKind::SubI | IrKind::MulI | IrKind::AddF | IrKind::SubF | IrKind::MulF | IrKind::NegF | IrKind::CmpI | IrKind::CmpF | IrKind::CmpV => true,
IrKind::LdFldV | IrKind::LdFldNum => (ins.flags & 1) != 0,
_ => false,
};
if is_cse_cand {
let mut hit: u32 = OPT_U32_SENTINEL;
for k in 0..cse.len() as u64 {
let e: CseEntry = cse[k as usize];
if e.kind == ins.kind && e.flags == ins.flags && e.a == ins.a && e.b == ins.b {
hit = e.dst;
break;
}
}
if hit != OPT_U32_SENTINEL && hit != ins.dst {
let (db, _) = inst_def_bank_reg(ins);
if db == BANK_I {
ins = mk_ir(IrKind::MovI, 0, ins.dst, hit, 0, ins.line);
changed = true;
} else if db == BANK_F {
ins = mk_ir(IrKind::MovF, 0, ins.dst, hit, 0, ins.line);
changed = true;
} else if db == BANK_V {
ins = mk_ir(IrKind::MovV, 0, ins.dst, hit, 0, ins.line);
changed = true;
}
} else {
let is_fld: bool = matches!(ins.kind, IrKind::LdFldV) || matches!(ins.kind, IrKind::LdFldNum);
if cse.len() < 128 {
cse.push(CseEntry { kind: ins.kind, flags: ins.flags, a: ins.a, b: ins.b, dst: ins.dst, is_fld });
}
}
}
// Update tracking tables for the definition / side effects of `ins`.
let (db, dr) = inst_def_bank_reg(ins);
if db == BANK_I {
let prev_src_bool: bool = if matches!(ins.kind, IrKind::MovI) && ins.dst != ins.a {
bi_bool[ins.a as u64 as usize]
} else {
false
};
let prev_src_not: u32 = if matches!(ins.kind, IrKind::MovI) && ins.dst != ins.a {
not_of[ins.a as u64 as usize]
} else {
OPT_U32_SENTINEL
};
let prev_not_src: u32 = if matches!(ins.kind, IrKind::CmpI) && ins.flags == RelOp::Eq.bytecode_tag() {
if ki_has[ins.b as u64 as usize] && ki_val[ins.b as u64 as usize] == 0 {
ins.a
} else if ki_has[ins.a as u64 as usize] && ki_val[ins.a as u64 as usize] == 0 {
ins.b
} else {
OPT_U32_SENTINEL
}
} else {
OPT_U32_SENTINEL
};
kill_reg_in_tbl(&mut ci, dr);
kill_reg_in_tbl(&mut not_of, dr);
ki_has[dr as u64 as usize] = false;
bi_bool[dr as u64 as usize] = ctx.funcs[fi as usize].i_is_bool[dr as u64 as usize];
if matches!(ins.kind, IrKind::ConstI) {
ki_has[dr as u64 as usize] = true;
ki_val[dr as u64 as usize] = ctx.i_consts[ins.a as u64 as usize];
let v: i64 = ki_val[dr as u64 as usize];
if v == 0 || v == 1 {
bi_bool[dr as u64 as usize] = true;
}
} else if matches!(ins.kind, IrKind::MovI) && ins.dst != ins.a {
ci[dr as u64 as usize] = ins.a;
ki_has[dr as u64 as usize] = ki_has[ins.a as u64 as usize];
ki_val[dr as u64 as usize] = ki_val[ins.a as u64 as usize];
bi_bool[dr as u64 as usize] = prev_src_bool || bi_bool[dr as u64 as usize];
if prev_src_not != dr {
not_of[dr as u64 as usize] = prev_src_not;
}
} else if prev_not_src != OPT_U32_SENTINEL && prev_not_src != dr {
not_of[dr as u64 as usize] = prev_not_src;
}
for k in 0..nv {
if kv_is_i[k as usize] && kv_ireg[k as usize] == dr {
kv_is_i[k as usize] = false;
}
if kv_is_fld[k as usize] && !kv_fld_const[k as usize] && kv_fld_k[k as usize] == dr {
kv_is_fld[k as usize] = false;
}
}
} else if db == BANK_F {
let prev_f_nnz: bool = if matches!(ins.kind, IrKind::MovF) && ins.dst != ins.a {
bf_nnz[ins.a as u64 as usize]
} else if matches!(ins.kind, IrKind::AddF) {
bf_nnz[ins.a as u64 as usize] || bf_nnz[ins.b as u64 as usize]
} else {
false
};
kill_reg_in_tbl(&mut cf, dr);
kf_has[dr as u64 as usize] = false;
bf_nnz[dr as u64 as usize] = ctx.funcs[fi as usize].f_non_neg_zero[dr as u64 as usize];
if matches!(ins.kind, IrKind::ConstF) {
kf_has[dr as u64 as usize] = true;
kf_val[dr as u64 as usize] = ctx.f_consts[ins.a as u64 as usize];
if !is_neg_zero(kf_val[dr as u64 as usize]) {
bf_nnz[dr as u64 as usize] = true;
}
} else if matches!(ins.kind, IrKind::MovF) && ins.dst != ins.a {
cf[dr as u64 as usize] = ins.a;
kf_has[dr as u64 as usize] = kf_has[ins.a as u64 as usize];
kf_val[dr as u64 as usize] = kf_val[ins.a as u64 as usize];
bf_nnz[dr as u64 as usize] = prev_f_nnz || bf_nnz[dr as u64 as usize];
} else if matches!(ins.kind, IrKind::AddF) {
if prev_f_nnz {
bf_nnz[dr as u64 as usize] = true;
}
}
for k in 0..nv {
if kv_is_f[k as usize] && kv_freg[k as usize] == dr {
kv_is_f[k as usize] = false;
}
}
} else if db == BANK_V {
kill_reg_in_tbl(&mut cv, dr);
kv_is_i[dr as u64 as usize] = false;
kv_is_f[dr as u64 as usize] = false;
kv_is_fld[dr as u64 as usize] = false;
for k in 0..ng {
if g_val[k as usize] == dr {
g_val[k as usize] = OPT_U32_SENTINEL;
}
}
for k in 0..nl {
if l_val[k as usize] == dr {
l_val[k as usize] = OPT_U32_SENTINEL;
}
}
if matches!(ins.kind, IrKind::MovV) && ins.dst != ins.a {
cv[dr as u64 as usize] = ins.a;
kv_is_i[dr as u64 as usize] = kv_is_i[ins.a as u64 as usize];
kv_ireg[dr as u64 as usize] = kv_ireg[ins.a as u64 as usize];
kv_is_f[dr as u64 as usize] = kv_is_f[ins.a as u64 as usize];
kv_freg[dr as u64 as usize] = kv_freg[ins.a as u64 as usize];
if kv_is_fld[ins.a as u64 as usize] && kv_fld_const[ins.a as u64 as usize] {
kv_is_fld[dr as u64 as usize] = true;
kv_fld_const[dr as u64 as usize] = true;
kv_fld_k[dr as u64 as usize] = kv_fld_k[ins.a as u64 as usize];
}
} else if matches!(ins.kind, IrKind::I2V) {
kv_is_i[dr as u64 as usize] = true;
kv_ireg[dr as u64 as usize] = ins.a;
} else if matches!(ins.kind, IrKind::F2V) {
kv_is_f[dr as u64 as usize] = true;
kv_freg[dr as u64 as usize] = ins.a;
} else if matches!(ins.kind, IrKind::LdFldV) {
kv_is_fld[dr as u64 as usize] = true;
kv_fld_const[dr as u64 as usize] = (ins.flags & 1) != 0;
kv_fld_k[dr as u64 as usize] = ins.a;
kv_fld_out_idx[dr as u64 as usize] = out.len() as u64;
} else if matches!(ins.kind, IrKind::LdG) && ins.flags == BANK_V {
g_val[ins.a as u64 as usize] = dr;
} else if matches!(ins.kind, IrKind::LdL) && ins.flags == BANK_V {
l_val[ins.a as u64 as usize] = dr;
}
}
// Invalidate CSE entries killed by `dr` or record-clobbering ops.
if db != 255 {
let mut k: u64 = 0;
while k < cse.len() as u64 {
let e: CseEntry = cse[k as usize];
if e.dst == dr || e.a == dr || e.b == dr {
let _ = match swap_remove_at(&mut cse, k) { Ok(v) => v, Err(_) => break };
} else {
k += 1;
}
}
}
if matches!(ins.kind, IrKind::StG) {
g_val[ins.dst as u64 as usize] = ins.a;
} else if matches!(ins.kind, IrKind::StL) {
l_val[ins.dst as u64 as usize] = ins.a;
} else if inst_clobbers_mem(ins) {
if matches!(ins.kind, IrKind::CallFn) || matches!(ins.kind, IrKind::SubOp) || matches!(ins.kind, IrKind::Getline) {
for k in 0..ng {
g_val[k as usize] = OPT_U32_SENTINEL;
}
for k in 0..nl {
l_val[k as usize] = OPT_U32_SENTINEL;
}
}
if matches!(ins.kind, IrKind::StFld) || matches!(ins.kind, IrKind::IncFld) || matches!(ins.kind, IrKind::StSpec) || matches!(ins.kind, IrKind::Getline) || matches!(ins.kind, IrKind::SubOp) || matches!(ins.kind, IrKind::CallFn) {
for k in 0..nv {
kv_is_fld[k as usize] = false;
}
let mut k: u64 = 0;
while k < cse.len() as u64 {
if cse[k as usize].is_fld {
let _ = match swap_remove_at(&mut cse, k) { Ok(v) => v, Err(_) => break };
} else {
k += 1;
}
}
}
}
if inst_is_term(ins) {
dead_tail = true;
}
out.push(ins);
}
ctx.funcs[fi as usize].insts = out;
// DCE + unused label cleanup.
let mut ui: Vec<u32> = vec![0; ni as usize];
let mut uf: Vec<u32> = vec![0; nf as usize];
let mut uv: Vec<u32> = vec![0; nv as usize];
let mut ul: Vec<u32> = vec![0; ctx.funcs[fi as usize].n_labels as u64 as usize];
let mut local_reads: Vec<u32> = vec![0; nl as usize];
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
sub_uses_in_inst(ctx, ins, &mut ui, &mut uf, &mut uv);
if matches!(ins.kind, IrKind::Jmp) || matches!(ins.kind, IrKind::JmpTrue) || matches!(ins.kind, IrKind::JmpFalse) {
ul[ins.a as u64 as usize] = ul[ins.a as u64 as usize] + 1;
} else if matches!(ins.kind, IrKind::EnterNumLoop) {
ul[ins.a as u64 as usize] = ul[ins.a as u64 as usize] + 1;
} else if matches!(ins.kind, IrKind::LdL) {
local_reads[ins.a as u64 as usize] = local_reads[ins.a as u64 as usize] + 1;
} else if matches!(ins.kind, IrKind::SubOp) && ctx.sub_metas[ins.a as u64 as usize].tgt_kind == TGT_LOCAL_V {
let lidx: u64 = ctx.sub_metas[ins.a as u64 as usize].tgt_slot as u64;
local_reads[lidx as usize] = local_reads[lidx as usize] + 1;
} else if matches!(ins.kind, IrKind::ArrLen) && (ins.flags & 3) == ARR_KIND_LOCAL {
local_reads[ins.a as u64 as usize] = local_reads[ins.a as u64 as usize] + 1;
} else if matches!(ins.kind, IrKind::CallFn) {
let mid: u64 = ins.b as u64;
for k in 0..ctx.call_metas[mid as usize].args.len() as u64 {
if ctx.call_metas[mid as usize].args[k as usize].arg_kind == ARG_KIND_LOCAL {
let lidx: u64 = ctx.call_metas[mid as usize].args[k as usize].slot as u64;
local_reads[lidx as usize] = local_reads[lidx as usize] + 1;
}
}
}
}
let mut kept: Vec<IrInst> = Vec::with_capacity(ctx.funcs[fi as usize].insts.len());
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::Label) && ul[ins.dst as u64 as usize] == 0 {
changed = true;
continue;
}
if matches!(ins.kind, IrKind::StG) && ctx.global_reads[ins.dst as u64 as usize] == 0 {
changed = true;
continue;
}
if matches!(ins.kind, IrKind::StL) && local_reads[ins.dst as u64 as usize] == 0 {
changed = true;
continue;
}
if inst_is_pure_dce_safe(ins) {
let (db, dr) = inst_def_bank_reg(ins);
let dead: bool = (db == BANK_I && ui[dr as u64 as usize] == 0) || (db == BANK_F && uf[dr as u64 as usize] == 0) || (db == BANK_V && uv[dr as u64 as usize] == 0);
if dead {
changed = true;
continue;
}
}
// Jump-to-next-label peephole.
if matches!(ins.kind, IrKind::Jmp) && i + 1 < ctx.funcs[fi as usize].insts.len() as u64 {
let nxt: IrInst = ctx.funcs[fi as usize].insts[(i + 1) as usize];
if matches!(nxt.kind, IrKind::Label) && nxt.dst == ins.a {
changed = true;
continue;
}
}
kept.push(ins);
}
ctx.funcs[fi as usize].insts = kept;
Ok(changed)
}

pub(crate) fn pass4_fold_cse_dce(ctx: &mut OptCtx) -> Result<(), CompileError> {
for _ in 0..OPT_FOLD_MAX_ROUNDS {
count_global_reads(ctx);
let mut any: bool = false;
for fi in 0..ctx.funcs.len() as u64 {
if ctx.funcs[fi as usize].active {
if pass4_fold_func(ctx, fi)? {
any = true;
}
}
}
if !any {
break;
}
}
Ok(())
}
