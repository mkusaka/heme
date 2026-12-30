//! `apps/bawk2/opt/inline.blood`.
use crate::*;

// ─── Pass 3: Small-Function Inlining ─────────────────────────────────────────
pub(crate) fn count_non_label_ops(insts: &[IrInst]) -> u64 {
let mut c: u64 = 0;
for i in 0..insts.len() as u64 {
if !matches!(insts[i as usize].kind, IrKind::Label) && !matches!(insts[i as usize].kind, IrKind::Nop) {
c += 1;
}
}
c
}

pub(crate) fn can_inline_callee(ctx: &OptCtx, caller_fi: u64, callee_u: u64, caller_ops: u64) -> bool {
if ctx.fn_is_rec[callee_u as usize] {
return false;
}
let cfi: u64 = FN_USER_BASE as u64 + callee_u;
if cfi == caller_fi {
return false;
}
let cops: u64 = count_non_label_ops(&ctx.funcs[cfi as usize].insts);
if cops > OPT_INLINE_MAX_OPS {
return false;
}
if caller_ops + cops > OPT_INLINE_CALLER_BUDGET {
return false;
}
true
}

pub(crate) fn remap_arr_ref(ak: u8, slot: u32, param_is_alias: &Vec<bool>, param_alias_ak: &Vec<u8>, param_alias_slot: &Vec<u32>, loc_map: &Vec<u32>) -> (u8, u32) {
if ak != ARR_KIND_LOCAL {
return (ak, slot);
}
let su: u64 = slot as u64;
if su < param_is_alias.len() as u64 && param_is_alias[su as usize] {
return (param_alias_ak[su as usize], param_alias_slot[su as usize]);
}
(ARR_KIND_LOCAL, loc_map[su as usize])
}

pub(crate) fn remap_v_opt(r: u32, v_map: &Vec<u32>) -> u32 {
if r == OPT_U32_SENTINEL {
OPT_U32_SENTINEL
} else {
v_map[r as u64 as usize]
}
}

pub(crate) fn inline_call_site(ctx: &mut OptCtx, caller_fi: u64, call_ins: IrInst, out: &mut Vec<IrInst>) -> Result<bool, CompileError> {
let callee_u: u64 = call_ins.a as u64;
let cfi: u64 = FN_USER_BASE as u64 + callee_u;
let mid: u64 = call_ins.b as u64;
let n_params: u64 = ctx.funcs[cfi as usize].n_params as u64;
let n_locals: u64 = ctx.funcs[cfi as usize].local_names.len() as u64;
let argc: u64 = ctx.call_metas[mid as usize].args.len() as u64;
if !ctx.sym_may_be_arr.is_empty() {
for p in 0..argc {
if ctx.call_metas[mid as usize].args[p as usize].snap != OPT_U32_SENTINEL {
return Ok(false);
}
}
for p in 0..n_params {
if ctx.sym_may_be_arr[(ctx.sym_local_off[cfi as usize] + p) as usize] {
return Ok(false);
}
}
for i in 0..ctx.funcs[cfi as usize].insts.len() as u64 {
let cins: IrInst = ctx.funcs[cfi as usize].insts[i as usize];
if matches!(cins.kind, IrKind::CallFn) {
let cmid: u64 = cins.b as u64;
for k in 0..ctx.call_metas[cmid as usize].args.len() as u64 {
if ctx.call_metas[cmid as usize].args[k as usize].snap != OPT_U32_SENTINEL {
return Ok(false);
}
}
}
}
}
// Bail out if inlining a function with non-trivial local array/unresolved params into a non-user caller
// (top-level BEGIN/MAIN/END have no local_slots frame, so we map scalar params to fresh vregs instead).
let caller_is_user: bool = caller_fi >= FN_USER_BASE as u64;
if !caller_is_user {
for p in 0..n_locals {
if matches!(ctx.funcs[cfi as usize].local_kinds[p as usize], SymKind::Array) || matches!(ctx.funcs[cfi as usize].local_kinds[p as usize], SymKind::Unknown) {
if p < n_params && p < argc {
let ak: u8 = ctx.call_metas[mid as usize].args[p as usize].arg_kind;
if ak == ARG_KIND_VREG || (ak == ARG_KIND_GLOBAL && !matches!(ctx.global_kinds[ctx.call_metas[mid as usize].args[p as usize].slot as u64 as usize], SymKind::Array)) {
return Ok(false);
}
} else {
return Ok(false);
}
}
}
}
// Validate and classify callee locals and instructions before mutating `ctx` or `out`.
let mut loc_is_vreg: Vec<bool> = vec![false; n_locals as usize];
let mut param_is_alias: Vec<bool> = vec![false; n_params as usize];
let mut param_alias_ak: Vec<u8> = vec![0; n_params as usize];
let mut param_alias_slot: Vec<u32> = vec![0; n_params as usize];
for p in 0..n_locals {
if p < n_params && p < argc {
let arg: IrCallArg = ctx.call_metas[mid as usize].args[p as usize];
if matches!(ctx.funcs[cfi as usize].local_kinds[p as usize], SymKind::Array) {
param_is_alias[p as usize] = true;
if arg.arg_kind == ARG_KIND_ARGV {
param_alias_ak[p as usize] = ARR_KIND_ARGV;
param_alias_slot[p as usize] = 0;
} else if arg.arg_kind == ARG_KIND_ENVIRON {
param_alias_ak[p as usize] = ARR_KIND_ENVIRON;
param_alias_slot[p as usize] = 0;
} else if arg.arg_kind == ARG_KIND_GLOBAL {
param_alias_ak[p as usize] = ARR_KIND_GLOBAL;
param_alias_slot[p as usize] = arg.slot;
} else if arg.arg_kind == ARG_KIND_LOCAL {
param_alias_ak[p as usize] = ARR_KIND_LOCAL;
param_alias_slot[p as usize] = arg.slot;
} else {
return Ok(false);
}
continue;
}
if matches!(ctx.funcs[cfi as usize].local_kinds[p as usize], SymKind::Scalar) {
if arg.arg_kind != ARG_KIND_VREG && arg.arg_kind != ARG_KIND_GLOBAL && arg.arg_kind != ARG_KIND_LOCAL {
return Ok(false);
}
loc_is_vreg[p as usize] = true;
continue;
}
}
// Missing formal or extra local: only scalars can be initialized to fresh Uninit.
if matches!(ctx.funcs[cfi as usize].local_kinds[p as usize], SymKind::Scalar) {
loc_is_vreg[p as usize] = true;
} else {
return Ok(false);
}
}
let cinsts_len: u64 = ctx.funcs[cfi as usize].insts.len() as u64;
for i in 0..cinsts_len {
let ins: IrInst = ctx.funcs[cfi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::EnterNumLoop) {
return Ok(false);
}
if matches!(ins.kind, IrKind::SubOp) {
let sm: IrSubMeta = ctx.sub_metas[ins.a as u64 as usize];
if sm.tgt_kind == TGT_LOCAL_V && loc_is_vreg[sm.tgt_slot as u64 as usize] {
return Ok(false);
}
} else if matches!(ins.kind, IrKind::Getline) {
let gm: IrGetlineMeta = ctx.getline_metas[ins.a as u64 as usize];
if gm.tgt_kind == TGT_LOCAL_V && loc_is_vreg[gm.tgt_slot as u64 as usize] {
return Ok(false);
}
}
}
let mut i_map: Vec<u32> = Vec::new();
for k in 0..ctx.funcs[cfi as usize].n_i as u64 {
i_map.push({ let _ = &ctx.funcs[caller_fi as usize]; let is_bool = ctx.funcs[cfi as usize].i_is_bool[k as usize]; fresh_i(&mut ctx.funcs[caller_fi as usize], is_bool) });
}
let mut f_map: Vec<u32> = Vec::new();
for k in 0..ctx.funcs[cfi as usize].n_f as u64 {
f_map.push({ let _ = &ctx.funcs[caller_fi as usize]; let non_neg_zero = ctx.funcs[cfi as usize].f_non_neg_zero[k as usize]; fresh_f(&mut ctx.funcs[caller_fi as usize], non_neg_zero) });
}
let mut v_map: Vec<u32> = Vec::new();
for k in 0..ctx.funcs[cfi as usize].n_v as u64 {
v_map.push({ let _ = &ctx.funcs[caller_fi as usize]; let ty = ctx.funcs[cfi as usize].v_ty[k as usize]; fresh_v(&mut ctx.funcs[caller_fi as usize], ty) });
}
let mut l_map: Vec<u32> = Vec::new();
for _ in 0..ctx.funcs[cfi as usize].n_labels as u64 {
l_map.push(fresh_label(&mut ctx.funcs[caller_fi as usize]));
}
let done_lbl: u32 = fresh_label(&mut ctx.funcs[caller_fi as usize]);
// Bind scalar params/locals to fresh vreg slots (array params already alias caller root).
let mut loc_vreg: Vec<u32> = vec![0; n_locals as usize];
let loc_map: Vec<u32> = vec![0; n_locals as usize];
for p in 0..n_locals {
if !loc_is_vreg[p as usize] {
continue;
}
if p < n_params && p < argc {
let arg: IrCallArg = ctx.call_metas[mid as usize].args[p as usize];
let vr: u32 = fresh_v(&mut ctx.funcs[caller_fi as usize], AwkType { bits: AWK_TY_ANY });
loc_vreg[p as usize] = vr;
if arg.arg_kind == ARG_KIND_VREG {
out.push(mk_ir(IrKind::MovV, 0, vr, arg.slot, 0, call_ins.line));
} else if arg.arg_kind == ARG_KIND_GLOBAL {
out.push(mk_ir(IrKind::LdG, BANK_V, vr, arg.slot, 0, call_ins.line));
} else {
out.push(mk_ir(IrKind::LdL, BANK_V, vr, arg.slot, 0, call_ins.line));
}
} else {
let vr: u32 = fresh_v(&mut ctx.funcs[caller_fi as usize], AwkType { bits: AWK_TY_UNINIT });
loc_vreg[p as usize] = vr;
out.push(mk_ir(IrKind::ConstU, 0, vr, 0, 0, call_ins.line));
}
}
// Clone and remap callee instructions.
let has_ret: bool = call_ins.dst != OPT_U32_SENTINEL;
for i in 0..cinsts_len {
let ins: IrInst = ctx.funcs[cfi as usize].insts[i as usize];
match ins.kind {
IrKind::Nop => {},
IrKind::Label => out.push(mk_ir(IrKind::Label, 0, l_map[ins.dst as u64 as usize], 0, 0, ins.line)),
IrKind::ConstI => out.push(mk_ir(IrKind::ConstI, 0, i_map[ins.dst as u64 as usize], ins.a, 0, ins.line)),
IrKind::ConstF => out.push(mk_ir(IrKind::ConstF, 0, f_map[ins.dst as u64 as usize], ins.a, 0, ins.line)),
IrKind::ConstS => out.push(mk_ir(IrKind::ConstS, 0, v_map[ins.dst as u64 as usize], ins.a, 0, ins.line)),
IrKind::ConstU => out.push(mk_ir(IrKind::ConstU, 0, v_map[ins.dst as u64 as usize], 0, 0, ins.line)),
IrKind::MovI => out.push(mk_ir(IrKind::MovI, ins.flags, i_map[ins.dst as u64 as usize], i_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::MovF => out.push(mk_ir(IrKind::MovF, ins.flags, f_map[ins.dst as u64 as usize], f_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::MovV => out.push(mk_ir(IrKind::MovV, ins.flags, v_map[ins.dst as u64 as usize], v_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::I2F => out.push(mk_ir(IrKind::I2F, 0, f_map[ins.dst as u64 as usize], i_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::F2I => out.push(mk_ir(IrKind::F2I, 0, i_map[ins.dst as u64 as usize], f_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::V2I => out.push(mk_ir(IrKind::V2I, ins.flags, i_map[ins.dst as u64 as usize], v_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::V2F => out.push(mk_ir(IrKind::V2F, 0, f_map[ins.dst as u64 as usize], v_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::I2V => out.push(mk_ir(IrKind::I2V, 0, v_map[ins.dst as u64 as usize], i_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::F2V => out.push(mk_ir(IrKind::F2V, 0, v_map[ins.dst as u64 as usize], f_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::ToStr => {
let sa: u32 = if ins.flags == BANK_I {
i_map[ins.a as u64 as usize]
} else if ins.flags == BANK_F {
f_map[ins.a as u64 as usize]
} else {
v_map[ins.a as u64 as usize]
};
out.push(mk_ir(IrKind::ToStr, ins.flags, v_map[ins.dst as u64 as usize], sa, 0, ins.line));
},
IrKind::PinV => out.push(mk_ir(IrKind::PinV, ins.flags, if ins.flags == 0 {
v_map[ins.dst as u64 as usize]
} else {
0
}, 0, 0, ins.line)),
IrKind::AddI | IrKind::SubI | IrKind::MulI | IrKind::CmpI => out.push(mk_ir(ins.kind, ins.flags, i_map[ins.dst as u64 as usize], i_map[ins.a as u64 as usize], i_map[ins.b as u64 as usize], ins.line)),
IrKind::AddF | IrKind::SubF | IrKind::MulF | IrKind::DivModF | IrKind::PowF => out.push(mk_ir(ins.kind, ins.flags, f_map[ins.dst as u64 as usize], f_map[ins.a as u64 as usize], f_map[ins.b as u64 as usize], ins.line)),
IrKind::NegF => out.push(mk_ir(IrKind::NegF, 0, f_map[ins.dst as u64 as usize], f_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::CmpF => out.push(mk_ir(IrKind::CmpF, ins.flags, i_map[ins.dst as u64 as usize], f_map[ins.a as u64 as usize], f_map[ins.b as u64 as usize], ins.line)),
IrKind::CmpV => out.push(mk_ir(IrKind::CmpV, ins.flags, i_map[ins.dst as u64 as usize], v_map[ins.a as u64 as usize], v_map[ins.b as u64 as usize], ins.line)),
IrKind::CmpFieldNum => {
let fa: u32 = if (ins.flags & 0x10) != 0 {
ins.a
} else {
i_map[ins.a as u64 as usize]
};
out.push(mk_ir(IrKind::CmpFieldNum, ins.flags, i_map[ins.dst as u64 as usize], fa, f_map[ins.b as u64 as usize], ins.line));
},
IrKind::ConcatAppend => out.push(mk_ir(IrKind::ConcatAppend, ins.flags, v_map[ins.dst as u64 as usize], v_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::ConcatTake => out.push(mk_ir(IrKind::ConcatTake, ins.flags, v_map[ins.dst as u64 as usize], v_map[ins.a as u64 as usize], v_map[ins.b as u64 as usize], ins.line)),
IrKind::Jmp => out.push(mk_ir(IrKind::Jmp, 0, 0, l_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::JmpTrue | IrKind::JmpFalse => out.push(mk_ir(ins.kind, 0, i_map[ins.dst as u64 as usize], l_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::Ret => {
if has_ret {
if ins.flags == 3 {
out.push(mk_ir(IrKind::ConstU, 0, call_ins.dst, 0, 0, ins.line));
} else {
out.push(mk_ir(IrKind::MovV, 0, call_ins.dst, v_map[ins.a as u64 as usize], 0, ins.line));
}
}
if i + 1 < cinsts_len {
out.push(mk_ir(IrKind::Jmp, 0, 0, done_lbl, 0, ins.line));
}
},
IrKind::LdG => out.push(mk_ir(IrKind::LdG, ins.flags, v_map[ins.dst as u64 as usize], ins.a, 0, ins.line)),
IrKind::StG => out.push(mk_ir(IrKind::StG, ins.flags, ins.dst, v_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::LdL => {
let lu: u64 = ins.a as u64;
if loc_is_vreg[lu as usize] {
out.push(mk_ir(IrKind::MovV, 0, v_map[ins.dst as u64 as usize], loc_vreg[lu as usize], 0, ins.line));
} else {
out.push(mk_ir(IrKind::LdL, ins.flags, v_map[ins.dst as u64 as usize], loc_map[lu as usize], 0, ins.line));
}
},
IrKind::StL => {
let lu: u64 = ins.dst as u64;
if loc_is_vreg[lu as usize] {
out.push(mk_ir(IrKind::MovV, 0, loc_vreg[lu as usize], v_map[ins.a as u64 as usize], 0, ins.line));
} else {
out.push(mk_ir(IrKind::StL, ins.flags, loc_map[lu as usize], v_map[ins.a as u64 as usize], 0, ins.line));
}
},
IrKind::LdSpec => out.push(mk_ir(IrKind::LdSpec, ins.flags, if (ins.flags & 0x10) != 0 {
i_map[ins.dst as u64 as usize]
} else {
v_map[ins.dst as u64 as usize]
}, ins.a, 0, ins.line)),
IrKind::StSpec => out.push(mk_ir(IrKind::StSpec, ins.flags, ins.dst, v_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::LdFldV => out.push(mk_ir(IrKind::LdFldV, ins.flags, v_map[ins.dst as u64 as usize], if (ins.flags & 1) != 0 {
ins.a
} else {
i_map[ins.a as u64 as usize]
}, 0, ins.line)),
IrKind::LdFldNum => out.push(mk_ir(IrKind::LdFldNum, ins.flags, f_map[ins.dst as u64 as usize], if (ins.flags & 1) != 0 {
ins.a
} else {
i_map[ins.a as u64 as usize]
}, 0, ins.line)),
IrKind::StFld => out.push(mk_ir(IrKind::StFld, ins.flags, if (ins.flags & 1) != 0 {
ins.dst
} else {
i_map[ins.dst as u64 as usize]
}, v_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::IncFld => out.push(mk_ir(IrKind::IncFld, ins.flags, f_map[ins.dst as u64 as usize], if (ins.flags & 0x10) != 0 {
ins.a
} else {
i_map[ins.a as u64 as usize]
}, 0, ins.line)),
IrKind::NextRec | IrKind::NextFile | IrKind::ForInEnd => out.push(ins),
IrKind::ExitProg => out.push(mk_ir(IrKind::ExitProg, ins.flags, 0, if ins.flags == 1 {
i_map[ins.a as u64 as usize]
} else {
0
}, 0, ins.line)),
IrKind::ArrLd => {
let (ak, sl) = remap_arr_ref(ins.flags & 3, ins.a, &param_is_alias, &param_alias_ak, &param_alias_slot, &loc_map);
out.push(mk_ir(IrKind::ArrLd, ak, v_map[ins.dst as u64 as usize], sl, v_map[ins.b as u64 as usize], ins.line));
},
IrKind::ArrSt => {
let (ak, sl) = remap_arr_ref(ins.flags & 3, ins.dst, &param_is_alias, &param_alias_ak, &param_alias_slot, &loc_map);
out.push(mk_ir(IrKind::ArrSt, ak, sl, v_map[ins.a as u64 as usize], v_map[ins.b as u64 as usize], ins.line));
},
IrKind::ArrAdd => {
let (ak, sl) = remap_arr_ref(ins.flags & 3, ins.dst, &param_is_alias, &param_alias_ak, &param_alias_slot, &loc_map);
out.push(mk_ir(IrKind::ArrAdd, ak, sl, v_map[ins.a as u64 as usize], f_map[ins.b as u64 as usize], ins.line));
},
IrKind::ArrIn => {
let (ak, sl) = remap_arr_ref(ins.flags & 3, ins.a, &param_is_alias, &param_alias_ak, &param_alias_slot, &loc_map);
out.push(mk_ir(IrKind::ArrIn, ak, i_map[ins.dst as u64 as usize], sl, v_map[ins.b as u64 as usize], ins.line));
},
IrKind::ArrDel => {
let (ak, sl) = remap_arr_ref(ins.flags & 3, ins.dst, &param_is_alias, &param_alias_ak, &param_alias_slot, &loc_map);
out.push(mk_ir(IrKind::ArrDel, ak, sl, v_map[ins.a as u64 as usize], 0, ins.line));
},
IrKind::ArrDelAll => {
let (ak, sl) = remap_arr_ref(ins.flags & 3, ins.dst, &param_is_alias, &param_alias_ak, &param_alias_slot, &loc_map);
out.push(mk_ir(IrKind::ArrDelAll, ak, sl, 0, 0, ins.line));
},
IrKind::ArrLen => {
let (ak, sl) = remap_arr_ref(ins.flags & 3, ins.a, &param_is_alias, &param_alias_ak, &param_alias_slot, &loc_map);
out.push(mk_ir(IrKind::ArrLen, (ins.flags & 0xfc) | ak, i_map[ins.dst as u64 as usize], sl, 0, ins.line));
},
IrKind::ForInBeg => {
let (ak, sl) = remap_arr_ref(ins.flags & 3, ins.a, &param_is_alias, &param_alias_ak, &param_alias_slot, &loc_map);
out.push(mk_ir(IrKind::ForInBeg, ak, 0, sl, 0, ins.line));
},
IrKind::ForInNext => out.push(mk_ir(IrKind::ForInNext, 0, i_map[ins.dst as u64 as usize], v_map[ins.a as u64 as usize], 0, ins.line)),
IrKind::MatchConst => out.push(mk_ir(IrKind::MatchConst, ins.flags, i_map[ins.dst as u64 as usize], v_map[ins.a as u64 as usize], ins.b, ins.line)),
IrKind::MatchDyn => out.push(mk_ir(IrKind::MatchDyn, ins.flags, i_map[ins.dst as u64 as usize], v_map[ins.a as u64 as usize], v_map[ins.b as u64 as usize], ins.line)),
IrKind::PrintRec => {
let rv: u32 = if (ins.flags & 0x0f) != RedirKind::None.bytecode_tag() {
v_map[ins.dst as u64 as usize]
} else {
0
};
out.push(mk_ir(IrKind::PrintRec, ins.flags, rv, 0, 0, ins.line));
},
IrKind::PrintArgs => {
let old_regs = &ctx.arg_lists[ins.a as u64 as usize].regs;
let mut nregs: Vec<u32> = Vec::new();
for k in 0..old_regs.len() as u64 {
nregs.push(v_map[old_regs[k as usize] as u64 as usize]);
}
let nal: u32 = push_arg_list(ctx, nregs, ins.line)?;
let rv: u32 = if (ins.flags & 0x0f) != RedirKind::None.bytecode_tag() {
v_map[ins.dst as u64 as usize]
} else {
0
};
out.push(mk_ir(IrKind::PrintArgs, ins.flags, rv, nal, 0, ins.line));
},
IrKind::PrintFmt => {
let old_regs = &ctx.arg_lists[ins.a as u64 as usize].regs;
let mut nregs: Vec<u32> = Vec::new();
for k in 0..old_regs.len() as u64 {
nregs.push(v_map[old_regs[k as usize] as u64 as usize]);
}
let nal: u32 = push_arg_list(ctx, nregs, ins.line)?;
let dst: u32 = if (ins.flags & 0x20) != 0 {
ins.dst
} else {
v_map[ins.dst as u64 as usize]
};
let rv: u32 = if (ins.flags & 0x0f) != RedirKind::None.bytecode_tag() {
v_map[ins.b as u64 as usize]
} else {
0
};
out.push(mk_ir(IrKind::PrintFmt, ins.flags, dst, nal, rv, ins.line));
},
IrKind::CallBuiltin => {
let old_regs = &ctx.arg_lists[ins.a as u64 as usize].regs;
let mut nregs: Vec<u32> = Vec::new();
for k in 0..old_regs.len() as u64 {
nregs.push(v_map[old_regs[k as usize] as u64 as usize]);
}
let nal: u32 = push_arg_list(ctx, nregs, ins.line)?;
let (ak, sl) = if ins.flags == BuiltinFn::Split.bytecode_tag() {
remap_arr_ref((ins.b & 3) as u8, ins.extra, &param_is_alias, &param_alias_ak, &param_alias_slot, &loc_map)
} else {
(0, 0)
};
let mut nins: IrInst = mk_ir(IrKind::CallBuiltin, ins.flags, v_map[ins.dst as u64 as usize], nal, ak as u32 | (ins.b & 4), ins.line);
nins.extra = sl;
out.push(nins);
},
IrKind::CallFn => {
let om: u64 = ins.b as u64;
let mut nargs: Vec<IrCallArg> = Vec::new();
for k in 0..ctx.call_metas[om as usize].args.len() as u64 {
let ca: IrCallArg = ctx.call_metas[om as usize].args[k as usize];
if ca.arg_kind == ARG_KIND_VREG {
nargs.push(IrCallArg { arg_kind: ARG_KIND_VREG, slot: v_map[ca.slot as u64 as usize], snap: OPT_U32_SENTINEL });
} else if ca.arg_kind == ARG_KIND_LOCAL {
let lu: u64 = ca.slot as u64;
if loc_is_vreg[lu as usize] {
nargs.push(IrCallArg { arg_kind: ARG_KIND_VREG, slot: loc_vreg[lu as usize], snap: OPT_U32_SENTINEL });
} else if lu < param_is_alias.len() as u64 && param_is_alias[lu as usize] {
let pak: u8 = param_alias_ak[lu as usize];
let nk: u8 = if pak == ARR_KIND_ARGV {
ARG_KIND_ARGV
} else if pak == ARR_KIND_ENVIRON {
ARG_KIND_ENVIRON
} else if pak == ARR_KIND_GLOBAL {
ARG_KIND_GLOBAL
} else {
ARG_KIND_LOCAL
};
nargs.push(IrCallArg { arg_kind: nk, slot: param_alias_slot[lu as usize], snap: OPT_U32_SENTINEL });
} else {
nargs.push(IrCallArg { arg_kind: ARG_KIND_LOCAL, slot: loc_map[lu as usize], snap: OPT_U32_SENTINEL });
}
} else {
nargs.push(ca);
}
}
let nmid: u32 = push_call_meta(ctx, ins.a, nargs, ins.dst != OPT_U32_SENTINEL, ins.line)?;
out.push(mk_ir(IrKind::CallFn, 0, remap_v_opt(ins.dst, &v_map), ins.a, nmid, ins.line));
},
IrKind::SubOp => {
let sm: IrSubMeta = ctx.sub_metas[ins.a as u64 as usize];
let (nak, nsl) = if sm.tgt_kind == TGT_ARR_ELEM {
remap_arr_ref(sm.arr_kind, sm.tgt_slot, &param_is_alias, &param_alias_ak, &param_alias_slot, &loc_map)
} else {
(sm.arr_kind, if sm.tgt_kind == TGT_LOCAL_V {
loc_map[sm.tgt_slot as u64 as usize]
} else if sm.tgt_kind == TGT_FLD_IREG {
i_map[sm.tgt_slot as u64 as usize]
} else {
sm.tgt_slot
})
};
let nmid: u32 = push_sub_meta(ctx, IrSubMeta { pat_is_vreg: sm.pat_is_vreg, pat_slot: if sm.pat_is_vreg {
v_map[sm.pat_slot as u64 as usize]
} else {
sm.pat_slot
}, repl_vreg: v_map[sm.repl_vreg as u64 as usize], tgt_kind: sm.tgt_kind, tgt_slot: nsl, key_vreg: if sm.tgt_kind == TGT_ARR_ELEM {
v_map[sm.key_vreg as u64 as usize]
} else {
0
}, arr_kind: nak }, ins.line)?;
out.push(mk_ir(IrKind::SubOp, ins.flags, i_map[ins.dst as u64 as usize], nmid, nak as u32, ins.line));
},
IrKind::Getline => {
let gm: IrGetlineMeta = ctx.getline_metas[ins.a as u64 as usize];
let (nak, nsl) = if gm.tgt_kind == TGT_ARR_ELEM {
remap_arr_ref(gm.arr_kind, gm.tgt_slot, &param_is_alias, &param_alias_ak, &param_alias_slot, &loc_map)
} else {
(gm.arr_kind, if gm.tgt_kind == TGT_LOCAL_V {
loc_map[gm.tgt_slot as u64 as usize]
} else if gm.tgt_kind == TGT_FLD_IREG {
i_map[gm.tgt_slot as u64 as usize]
} else {
gm.tgt_slot
})
};
let has_src: bool = matches!(gm.mode, GetlineMode::FromFile) || matches!(gm.mode, GetlineMode::IntoVarFile) || matches!(gm.mode, GetlineMode::FromPipe) || matches!(gm.mode, GetlineMode::IntoVarPipe);
let nmid: u32 = push_getline_meta(ctx, IrGetlineMeta { mode: gm.mode, tgt_kind: gm.tgt_kind, tgt_slot: nsl, key_vreg: if gm.tgt_kind == TGT_ARR_ELEM {
v_map[gm.key_vreg as u64 as usize]
} else {
0
}, arr_kind: nak, src_vreg: if has_src {
v_map[gm.src_vreg as u64 as usize]
} else {
0
} }, ins.line)?;
out.push(mk_ir(IrKind::Getline, ins.flags, i_map[ins.dst as u64 as usize], nmid, 0, ins.line));
},
IrKind::EnterNumLoop => return Ok(false),
}
}
out.push(mk_ir(IrKind::Label, 0, done_lbl, 0, 0, call_ins.line));
Ok(true)
}

pub(crate) fn pass3_inline_func(ctx: &mut OptCtx, fi: u64) -> Result<(), CompileError> {
if !ctx.funcs[fi as usize].active {
return Ok(());
}
let mut round: u64 = 0;
while round < OPT_INLINE_MAX_ROUNDS {
round += 1;
let mut ops: u64 = count_non_label_ops(&ctx.funcs[fi as usize].insts);
let mut did: bool = false;
let mut out: Vec<IrInst> = Vec::new();
let n: u64 = ctx.funcs[fi as usize].insts.len() as u64;
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::CallFn) && can_inline_callee(ctx, fi, ins.a as u64, ops) {
let save_len: u64 = out.len() as u64;
if inline_call_site(ctx, fi, ins, &mut out)? {
// Replace the single `CallFn` op while keeping the unvisited suffix in `ops`.
ops = ops - 1 + count_non_label_ops(&(&out)[save_len as usize..out.len()]);
did = true;
continue;
}
out.truncate(save_len as usize);
}
out.push(ins);
}
ctx.funcs[fi as usize].insts = out;
if !did {
break;
}
}
Ok(())
}

pub(crate) fn pass3_inline(ctx: &mut OptCtx) -> Result<(), CompileError> {
let nf: u64 = ctx.funcs.len() as u64;
for fi in 0..nf {
pass3_inline_func(ctx, fi)?;
}
Ok(())
}
