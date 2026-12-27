//! `apps/bawk2/opt/emit.blood`.
use crate::*;

pub(crate) fn pass9_verify_safe(ctx: &OptCtx) -> Result<(), CompileError> {
if !ctx.opts.safe_mode {
return Ok(());
}
for fi in 0..ctx.funcs.len() as u64 {
if !ctx.funcs[fi as usize].active {
continue;
}
for i in 0..ctx.funcs[fi as usize].insts.len() as u64 {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
match ins.kind {
IrKind::CallBuiltin => {
if ins.flags == BuiltinFn::System.bytecode_tag() {
return Err(CompileError { line: ins.line, msg: Str::lit("system() is forbidden in safe mode"), safe: true });
}
},
IrKind::PrintRec | IrKind::PrintArgs | IrKind::PrintFmt => {
if (ins.flags & 0x0f) != RedirKind::None.bytecode_tag() {
return Err(CompileError { line: ins.line, msg: Str::lit("output redirection is forbidden in safe mode"), safe: true });
}
},
IrKind::Getline => {
let m: GetlineMode = ctx.getline_metas[ins.a as u64 as usize].mode;
if matches!(m, GetlineMode::FromFile) || matches!(m, GetlineMode::IntoVarFile) || matches!(m, GetlineMode::FromPipe) || matches!(m, GetlineMode::IntoVarPipe) {
return Err(CompileError { line: ins.line, msg: Str::lit("redirected getline is forbidden in safe mode"), safe: true });
}
},
_ => {},
}
}
}
Ok(())
}

pub(crate) fn linear_scan_bank(first: &Vec<u32>, last: &Vec<u32>) -> (Vec<u32>, u32) {
let n: u64 = first.len() as u64;
let mut phys: Vec<u32> = vec![0; n as usize];
let mut active_end: Vec<u32> = Vec::new();
// Sort indices by `first` using simple insertion sort when small, or skip dead regs.
let mut order: Vec<u32> = Vec::new();
for r in 0..n {
if first[r as usize] != OPT_U32_SENTINEL {
order.push(r as u32);
}
}
// `order` is already mostly sorted by `first` because vregs are allocated sequentially.
let mut k: u64 = 1;
while k < order.len() as u64 {
let cur: u32 = order[k as usize];
let cf: u32 = first[cur as u64 as usize];
let mut j: u64 = k;
while j > 0 && first[order[(j - 1) as usize] as u64 as usize] > cf {
order[j as usize] = order[(j - 1) as usize];
j -= 1;
}
order[j as usize] = cur;
k += 1;
}
for i in 0..order.len() as u64 {
let r: u64 = order[i as usize] as u64;
let start: u32 = first[r as usize];
let end: u32 = last[r as usize];
let mut chosen: u32 = OPT_U32_SENTINEL;
for p in 0..active_end.len() as u64 {
if active_end[p as usize] < start {
chosen = p as u32;
active_end[p as usize] = end;
break;
}
}
if chosen == OPT_U32_SENTINEL {
chosen = active_end.len() as u64 as u32;
active_end.push(end);
}
phys[r as usize] = chosen;
}
(phys, active_end.len() as u64 as u32)
}

pub(crate) fn encode_wide_op(prog: &mut CompiledProg, pc: u32, slot: u8, val: u32, line: u32) -> Result<u16, CompileError> {
if val == OPT_U32_SENTINEL {
return Err(CompileError { line, msg: Str::lit("bytecode operand exceeds std.u32.MAX - 1"), safe: false });
}
if val <= OPT_MAX_U16_INLINE {
return Ok(val as u16);
}
prog.wide_operands.push(WideEntry { pc, operand_slot: slot, val });
Ok(WIDE_OPERAND)
}

pub(crate) fn emit_op(prog: &mut CompiledProg, op: Op, flags: u8, dst: u32, a: u32, b: u32, line: u32) -> Result<(), CompileError> {
let pc: u32 = check_u32_limit(prog.code.len() as u64, line, "bytecode size limit exceeded")?;
let d16: u16 = encode_wide_op(prog, pc, 0, dst, line)?;
let a16: u16 = encode_wide_op(prog, pc, 1, a, line)?;
let b16: u16 = encode_wide_op(prog, pc, 2, b, line)?;
prog.code.push(Instr { op: op.bytecode_tag(), flags, dst: d16, a: a16, b: b16 });
Ok(())
}

pub(crate) fn emit_jmp_op(prog: &mut CompiledProg, op: Op, cond_reg: u32, target_pc: u32, line: u32) -> Result<(), CompileError> {
if target_pc > 0x7fff_ffff {
return Err(CompileError { line, msg: Str::lit("jump target exceeds signed i32 range"), safe: false });
}
let pc: u32 = check_u32_limit(prog.code.len() as u64, line, "bytecode size limit exceeded")?;
let d16: u16 = encode_wide_op(prog, pc, 0, cond_reg, line)?;
let (a16, b16) = encode_jump_target(target_pc as i32);
prog.code.push(Instr { op: op.bytecode_tag(), flags: 0, dst: d16, a: a16, b: b16 });
Ok(())
}

pub(crate) fn args_are_contiguous(regs: &Vec<u32>, pv: &Vec<u32>) -> bool {
if regs.is_empty() {
return true;
}
let base: u32 = pv[regs[0] as u64 as usize];
for k in 1..regs.len() as u64 {
if pv[regs[k as usize] as u64 as usize] != base + k as u32 {
return false;
}
}
true
}

pub(crate) fn intern_prog_i(prog: &mut CompiledProg, val: i64, line: u32) -> Result<u32, CompileError> {
for i in 0..prog.i_consts.len() as u64 {
if prog.i_consts[i as usize] == val {
return Ok(i as u32);
}
}
let idx: u32 = check_u32_limit(prog.i_consts.len() as u64, line, "integer constant pool limit exceeded")?;
prog.i_consts.push(val);
Ok(idx)
}

pub(crate) fn intern_prog_f(prog: &mut CompiledProg, val: f64, line: u32) -> Result<u32, CompileError> {
let bits: u64 = val.to_bits();
for i in 0..prog.f_consts.len() as u64 {
if prog.f_consts[i as usize].to_bits() == bits {
return Ok(i as u32);
}
}
let idx: u32 = check_u32_limit(prog.f_consts.len() as u64, line, "float constant pool limit exceeded")?;
prog.f_consts.push(val);
Ok(idx)
}

pub(crate) fn intern_prog_s(prog: &mut CompiledProg, bytes: &[u8]) -> Result<u32, CompileError> {
if bytes.is_empty() {
return Ok(0);
}
for i in 1..prog.str_spans.len() as u64 {
let sp: ByteSpan = prog.str_spans[i as usize];
let lo: u64 = sp.off as u64;
if rt::bytes::eq(&prog.str_blob[lo as usize..(lo + sp.len as u64) as usize], bytes) {
return Ok(i as u32);
}
}
prog.add_const_str(bytes)
}

pub(crate) fn arg_is_last_unique(rs: &Vec<u32>, k: u64, fv_last: &Vec<u32>, pos: u32) -> bool {
let r: u32 = rs[k as usize];
if fv_last[r as u64 as usize] > pos {
return false;
}
for j in (k + 1)..rs.len() as u64 {
if rs[j as usize] == r {
return false;
}
}
true
}

pub(crate) fn arg_is_unique_in(rs: &Vec<u32>, k: u64) -> bool {
let r: u32 = rs[k as usize];
for j in 0..rs.len() as u64 {
if j != k && rs[j as usize] == r {
return false;
}
}
true
}

pub(crate) fn map_arr_slot_for_emit(ctx: &OptCtx, ak: u8, slot: u32) -> u32 {
if ak == ARR_KIND_GLOBAL {
let mapped: u32 = ctx.global_arr_slot[slot as u64 as usize];
if mapped != OPT_U32_SENTINEL {
return mapped;
}
}
slot
}

pub(crate) fn pass9_emit_func(ctx: &mut OptCtx, prog: &mut CompiledProg, fi: u64) -> Result<(u32, u32, u32, u32, u32), CompileError> {
let (fi_first, fi_last, ff_first, ff_last, fv_first, fv_last) = compute_last_uses(ctx, fi);
let (pi, n_i) = linear_scan_bank(&fi_first, &fi_last);
let (pf, n_f) = linear_scan_bank(&ff_first, &ff_last);
let (pv, n_v_base) = linear_scan_bank(&fv_first, &fv_last);
// Remap `NumLoopPlan` register maps & deopt_lives for any plan entered in this function.
let n: u64 = ctx.funcs[fi as usize].insts.len() as u64;
let mut max_scratch_v: u32 = 0;
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
if matches!(ins.kind, IrKind::EnterNumLoop) {
let pidx: u64 = ins.dst as u64;
for k in 0..ctx.num_loops[pidx as usize].map_i.len() as u64 {
let (lr, vr) = ctx.num_loops[pidx as usize].map_i[k as usize];
ctx.num_loops[pidx as usize].map_i[k as usize] = (lr, pf[vr as u64 as usize]);
}
for k in 0..ctx.num_loops[pidx as usize].map_f.len() as u64 {
let (lr, vr) = ctx.num_loops[pidx as usize].map_f[k as usize];
ctx.num_loops[pidx as usize].map_f[k as usize] = (lr, pf[vr as u64 as usize]);
}
for k in 0..ctx.num_loops[pidx as usize].deopt_lives.len() as u64 {
let dl: DeoptLive = ctx.num_loops[pidx as usize].deopt_lives[k as usize];
ctx.num_loops[pidx as usize].deopt_lives[k as usize] = DeoptLive { is_int: dl.is_int, src_reg: dl.src_reg, dst_freg: pf[dl.dst_freg as u64 as usize] };
}
} else if matches!(ins.kind, IrKind::PrintArgs) || matches!(ins.kind, IrKind::CallBuiltin) {
let rs = &ctx.arg_lists[ins.a as u64 as usize].regs;
if !args_are_contiguous(rs, &pv) && rs.len() as u64 as u32 > max_scratch_v {
max_scratch_v = rs.len() as u64 as u32;
}
} else if matches!(ins.kind, IrKind::PrintFmt) {
let rs = &ctx.arg_lists[ins.a as u64 as usize].regs;
let has_redir: bool = (ins.flags & 0x0f) != RedirKind::None.bytecode_tag();
let need: u32 = rs.len() as u64 as u32 + (if has_redir {
1
} else {
0
});
if (has_redir || !args_are_contiguous(rs, &pv)) && need > max_scratch_v {
max_scratch_v = need;
}
}
}
let n_v: u32 = check_u32_limit(n_v_base as u64 + max_scratch_v as u64, 0, "vreg count limit exceeded")?;
let entry_pc: u32 = check_u32_limit(prog.code.len() as u64, 0, "bytecode size limit exceeded")?;
// Compute exact PC of every label before emitting (fixed 1-slot instruction width!).
let mut lbl_pc: Vec<u32> = vec![0; ctx.funcs[fi as usize].n_labels as u64 as usize];
let mut sim_pc: u64 = entry_pc as u64;
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
match ins.kind {
IrKind::Nop => {},
IrKind::Label => {
lbl_pc[ins.dst as u64 as usize] = sim_pc as u32;
},
IrKind::PrintArgs | IrKind::CallBuiltin => {
let rs = &ctx.arg_lists[ins.a as u64 as usize].regs;
if !args_are_contiguous(rs, &pv) {
sim_pc += rs.len() as u64;
}
sim_pc += 1;
},
IrKind::PrintFmt => {
let rs = &ctx.arg_lists[ins.a as u64 as usize].regs;
let has_redir: bool = (ins.flags & 0x0f) != RedirKind::None.bytecode_tag();
if has_redir || !args_are_contiguous(rs, &pv) {
sim_pc += rs.len() as u64 + (if has_redir {
1
} else {
0
});
}
sim_pc += 1;
},
_ => {
sim_pc += 1;
},
}
}
let _ = check_u32_limit(sim_pc, 0, "bytecode size limit exceeded")?;
// Emit instructions in strictly increasing PC order (keeps `wide_operands` sorted!).
for i in 0..n {
let ins: IrInst = ctx.funcs[fi as usize].insts[i as usize];
let line: u32 = ins.line;
if (matches!(ins.kind, IrKind::AddF) || matches!(ins.kind, IrKind::SubF) || matches!(ins.kind, IrKind::MulF) || matches!(ins.kind, IrKind::NegF)) && ins.extra != 0 {
let pidx: u64 = ((ins.extra >> 16) - 1) as u64;
let didx: u64 = (ins.extra & 0xffff) as u64;
ctx.num_loops[pidx as usize].deopt_entries[didx as usize].target_main_pc = prog.code.len() as u64 as u32;
}
match ins.kind {
IrKind::Nop | IrKind::Label => {},
IrKind::ConstI => {
let ci: u32 = intern_prog_i(prog, ctx.i_consts[ins.a as u64 as usize], line)?;
emit_op(prog, Op::ConstI, 0, pi[ins.dst as u64 as usize], ci, 0, line)?;
},
IrKind::ConstF => {
let cf: u32 = intern_prog_f(prog, ctx.f_consts[ins.a as u64 as usize], line)?;
emit_op(prog, Op::ConstF, 0, pf[ins.dst as u64 as usize], cf, 0, line)?;
},
IrKind::ConstS => {
let sp: ByteSpan = ctx.str_spans[ins.a as u64 as usize];
let lo: u64 = sp.off as u64;
let cs: u32 = intern_prog_s(prog, &ctx.str_blob[lo as usize..(lo + sp.len as u64) as usize])?;
emit_op(prog, Op::ConstS, 0, pv[ins.dst as u64 as usize], cs, 0, line)?;
},
IrKind::ConstU => emit_op(prog, Op::ConstU, 0, pv[ins.dst as u64 as usize], 0, 0, line)?,
IrKind::MovI => emit_op(prog, Op::MovI, ins.flags, pi[ins.dst as u64 as usize], pi[ins.a as u64 as usize], 0, line)?,
IrKind::MovF => emit_op(prog, Op::MovF, ins.flags, pf[ins.dst as u64 as usize], pf[ins.a as u64 as usize], 0, line)?,
IrKind::MovV => {
let mv: u8 = if ins.flags != 0 || fv_last[ins.a as u64 as usize] <= i as u32 {
1
} else {
0
};
emit_op(prog, Op::MovV, mv, pv[ins.dst as u64 as usize], pv[ins.a as u64 as usize], 0, line)?;
},
IrKind::I2F => emit_op(prog, Op::I2F, 0, pf[ins.dst as u64 as usize], pi[ins.a as u64 as usize], 0, line)?,
IrKind::F2I => emit_op(prog, Op::F2I, 0, pi[ins.dst as u64 as usize], pf[ins.a as u64 as usize], 0, line)?,
IrKind::V2I => emit_op(prog, Op::V2I, ins.flags, pi[ins.dst as u64 as usize], pv[ins.a as u64 as usize], 0, line)?,
IrKind::V2F => {
let da: u8 = if fv_last[ins.a as u64 as usize] <= i as u32 {
0x80
} else {
0
};
emit_op(prog, Op::V2F, da, pf[ins.dst as u64 as usize], pv[ins.a as u64 as usize], 0, line)?;
},
IrKind::I2V => emit_op(prog, Op::I2V, 0, pv[ins.dst as u64 as usize], pi[ins.a as u64 as usize], 0, line)?,
IrKind::F2V => emit_op(prog, Op::F2V, 0, pv[ins.dst as u64 as usize], pf[ins.a as u64 as usize], 0, line)?,
IrKind::ToStr => {
let sa: u32 = if ins.flags == BANK_I {
pi[ins.a as u64 as usize]
} else if ins.flags == BANK_F {
pf[ins.a as u64 as usize]
} else {
pv[ins.a as u64 as usize]
};
emit_op(prog, Op::ToStr, ins.flags, pv[ins.dst as u64 as usize], sa, 0, line)?;
},
IrKind::PinV => emit_op(prog, Op::PinV, ins.flags, if ins.flags == 0 {
pv[ins.dst as u64 as usize]
} else {
0
}, 0, 0, line)?,
IrKind::AddI => emit_op(prog, Op::AddI, 0, pi[ins.dst as u64 as usize], pi[ins.a as u64 as usize], pi[ins.b as u64 as usize], line)?,
IrKind::SubI => emit_op(prog, Op::SubI, 0, pi[ins.dst as u64 as usize], pi[ins.a as u64 as usize], pi[ins.b as u64 as usize], line)?,
IrKind::MulI => emit_op(prog, Op::MulI, 0, pi[ins.dst as u64 as usize], pi[ins.a as u64 as usize], pi[ins.b as u64 as usize], line)?,
IrKind::DivModF => emit_op(prog, Op::DivModF, ins.flags, pf[ins.dst as u64 as usize], pf[ins.a as u64 as usize], pf[ins.b as u64 as usize], line)?,
IrKind::AddF => emit_op(prog, Op::AddF, 0, pf[ins.dst as u64 as usize], pf[ins.a as u64 as usize], pf[ins.b as u64 as usize], line)?,
IrKind::SubF => emit_op(prog, Op::SubF, 0, pf[ins.dst as u64 as usize], pf[ins.a as u64 as usize], pf[ins.b as u64 as usize], line)?,
IrKind::MulF => emit_op(prog, Op::MulF, 0, pf[ins.dst as u64 as usize], pf[ins.a as u64 as usize], pf[ins.b as u64 as usize], line)?,
IrKind::NegF => emit_op(prog, Op::NegF, 0, pf[ins.dst as u64 as usize], pf[ins.a as u64 as usize], 0, line)?,
IrKind::PowF => emit_op(prog, Op::PowF, 0, pf[ins.dst as u64 as usize], pf[ins.a as u64 as usize], pf[ins.b as u64 as usize], line)?,
IrKind::ConcatAppend => emit_op(prog, Op::ConcatAppend, ins.flags, pv[ins.dst as u64 as usize], pv[ins.a as u64 as usize], 0, line)?,
IrKind::ConcatTake => emit_op(prog, Op::ConcatTake, ins.flags, pv[ins.dst as u64 as usize], pv[ins.a as u64 as usize], pv[ins.b as u64 as usize], line)?,
IrKind::CmpI => emit_op(prog, Op::CmpI, ins.flags, pi[ins.dst as u64 as usize], pi[ins.a as u64 as usize], pi[ins.b as u64 as usize], line)?,
IrKind::CmpF => emit_op(prog, Op::CmpF, ins.flags, pi[ins.dst as u64 as usize], pf[ins.a as u64 as usize], pf[ins.b as u64 as usize], line)?,
IrKind::CmpV => {
let da: u8 = if fv_last[ins.a as u64 as usize] <= i as u32 {
0x40
} else {
0
};
let db: u8 = if fv_last[ins.b as u64 as usize] <= i as u32 {
0x80
} else {
0
};
emit_op(prog, Op::CmpV, (ins.flags & 0x3f) | da | db, pi[ins.dst as u64 as usize], pv[ins.a as u64 as usize], pv[ins.b as u64 as usize], line)?;
},
IrKind::CmpFieldNum => emit_op(prog, Op::CmpFieldNum, ins.flags, pi[ins.dst as u64 as usize], if (ins.flags & 0x10) != 0 {
ins.a
} else {
pi[ins.a as u64 as usize]
}, pf[ins.b as u64 as usize], line)?,
IrKind::Jmp => emit_jmp_op(prog, Op::Jmp, 0, lbl_pc[ins.a as u64 as usize], line)?,
IrKind::JmpTrue => emit_jmp_op(prog, Op::JmpTrue, pi[ins.dst as u64 as usize], lbl_pc[ins.a as u64 as usize], line)?,
IrKind::JmpFalse => emit_jmp_op(prog, Op::JmpFalse, pi[ins.dst as u64 as usize], lbl_pc[ins.a as u64 as usize], line)?,
IrKind::EnterNumLoop => emit_op(prog, Op::EnterNumLoop, 0, ins.dst, lbl_pc[ins.a as u64 as usize], 0, line)?,
IrKind::CallFn => {
let mid: u64 = ins.b as u64;
let aux_off: u32 = check_u32_limit(prog.call_args.len() as u64, line, "call args limit exceeded")?;
let argc: u32 = check_u32_limit(ctx.call_metas[mid as usize].args.len() as u64, line, "call argc limit exceeded")?;
let mut wide_snaps: Vec<u32> = Vec::new();
for k in 0..ctx.call_metas[mid as usize].args.len() as u64 {
let ca: IrCallArg = ctx.call_metas[mid as usize].args[k as usize];
let slot: u32 = if ca.arg_kind == ARG_KIND_VREG {
pv[ca.slot as u64 as usize]
} else if ca.arg_kind == ARG_KIND_GLOBAL {
if matches!(ctx.global_kinds[ca.slot as u64 as usize], SymKind::Array) {
ctx.global_arr_slot[ca.slot as u64 as usize]
} else {
ca.slot
}
} else {
ca.slot
};
let mut tag: u8 = 0;
let mut aux: u16 = 0;
if ca.arg_kind == ARG_KIND_VREG {
tag = BANK_V;
} else if ca.arg_kind == ARG_KIND_GLOBAL && matches!(ctx.global_kinds[ca.slot as u64 as usize], SymKind::Array) {
tag = 1;
} else if ca.arg_kind == ARG_KIND_LOCAL && ca.snap != OPT_U32_SENTINEL {
let ps: u32 = pv[ca.snap as u64 as usize];
if ps <= OPT_MAX_U16_INLINE {
tag = 1;
aux = ps as u16;
} else {
let wi: u64 = wide_snaps.len() as u64;
if wi > OPT_MAX_U16_INLINE as u64 {
return Err(CompileError { line, msg: Str::lit("wide local snapshot args limit exceeded"), safe: false });
}
tag = 2;
aux = wi as u16;
wide_snaps.push(ps);
}
}
prog.call_args.push(CallArgDesc { arg_kind: ca.arg_kind, bank_or_root_tag: tag, aux, slot });
}
if !wide_snaps.is_empty() {
let _ = check_u32_limit(prog.call_args.len() as u64 + wide_snaps.len() as u64, line, "call args limit exceeded")?;
for k in 0..wide_snaps.len() as u64 {
prog.call_args.push(CallArgDesc { arg_kind: ARG_KIND_VREG, bank_or_root_tag: BANK_V, aux: 0, slot: wide_snaps[k as usize] });
}
}
let cs_id: u32 = check_u32_limit(prog.call_sites.len() as u64, line, "call site limit exceeded")?;
let ret_reg: u32 = if ins.dst == OPT_U32_SENTINEL {
NO_RET_REG
} else {
pv[ins.dst as u64 as usize]
};
prog.call_sites.push(CallSite { aux_off, argc, ret_bank: BANK_V, ret_reg });
emit_op(prog, Op::CallFn, 0, 0, ins.a, cs_id, line)?;
},
IrKind::Ret => {
let sa: u32 = if ins.flags == BANK_I {
pi[ins.a as u64 as usize]
} else if ins.flags == BANK_F {
pf[ins.a as u64 as usize]
} else if ins.flags == BANK_V {
pv[ins.a as u64 as usize]
} else {
0
};
emit_op(prog, Op::Ret, ins.flags, 0, sa, 0, line)?;
},
IrKind::LdG => {
if ins.flags == BANK_F {
emit_op(prog, Op::LdG, BANK_F, pf[ins.dst as u64 as usize], ctx.global_f_slot[ins.a as u64 as usize], 0, line)?;
} else if (ins.flags & 0x0f) == BANK_F {
emit_op(prog, Op::LdG, ins.flags, pv[ins.dst as u64 as usize], ctx.global_f_slot[ins.a as u64 as usize], 0, line)?;
} else {
emit_op(prog, Op::LdG, ins.flags, pv[ins.dst as u64 as usize], ins.a, 0, line)?;
}
},
IrKind::StG => {
if (ins.flags & 0x0f) == BANK_F {
emit_op(prog, Op::StG, ins.flags, ctx.global_f_slot[ins.dst as u64 as usize], pf[ins.a as u64 as usize], 0, line)?;
} else {
let mv: u8 = if fv_last[ins.a as u64 as usize] <= i as u32 {
0x10
} else {
0
};
emit_op(prog, Op::StG, ins.flags | mv, ins.dst, pv[ins.a as u64 as usize], 0, line)?;
}
},
IrKind::LdL => emit_op(prog, Op::LdL, ins.flags, pv[ins.dst as u64 as usize], ins.a, 0, line)?,
IrKind::StL => {
let mv: u8 = if fv_last[ins.a as u64 as usize] <= i as u32 {
0x10
} else {
0
};
emit_op(prog, Op::StL, ins.flags | mv, ins.dst, pv[ins.a as u64 as usize], 0, line)?;
},
IrKind::LdSpec => emit_op(prog, Op::LdSpec, ins.flags, if (ins.flags & 0x10) != 0 {
pi[ins.dst as u64 as usize]
} else {
pv[ins.dst as u64 as usize]
}, ins.a, 0, line)?,
IrKind::StSpec => emit_op(prog, Op::StSpec, ins.flags, ins.dst, pv[ins.a as u64 as usize], 0, line)?,
IrKind::LdFldV => emit_op(prog, Op::LdFldV, ins.flags, pv[ins.dst as u64 as usize], if (ins.flags & 1) != 0 {
ins.a
} else {
pi[ins.a as u64 as usize]
}, 0, line)?,
IrKind::LdFldNum => emit_op(prog, Op::LdFldNum, ins.flags, pf[ins.dst as u64 as usize], if (ins.flags & 1) != 0 {
ins.a
} else {
pi[ins.a as u64 as usize]
}, 0, line)?,
IrKind::StFld => emit_op(prog, Op::StFld, ins.flags, if (ins.flags & 1) != 0 {
ins.dst
} else {
pi[ins.dst as u64 as usize]
}, pv[ins.a as u64 as usize], 0, line)?,
IrKind::IncFld => emit_op(prog, Op::IncFld, ins.flags, pf[ins.dst as u64 as usize], if (ins.flags & 0x10) != 0 {
ins.a
} else {
pi[ins.a as u64 as usize]
}, 0, line)?,
IrKind::NextRec => emit_op(prog, Op::NextRec, 0, 0, 0, 0, line)?,
IrKind::NextFile => emit_op(prog, Op::NextFile, 0, 0, 0, 0, line)?,
IrKind::ExitProg => emit_op(prog, Op::ExitProg, ins.flags, 0, if ins.flags == 1 {
pi[ins.a as u64 as usize]
} else {
0
}, 0, line)?,
IrKind::ArrLd => {
let sl: u32 = map_arr_slot_for_emit(ctx, ins.flags & 3, ins.a);
let dk: u8 = if fv_last[ins.b as u64 as usize] <= i as u32 {
0x20
} else {
0
};
emit_op(prog, Op::ArrLd, (ins.flags & 3) | dk, pv[ins.dst as u64 as usize], sl, pv[ins.b as u64 as usize], line)?;
},
IrKind::ArrSt => {
let sl: u32 = map_arr_slot_for_emit(ctx, ins.flags & 3, ins.dst);
let mv: u8 = if ins.b != ins.a && fv_last[ins.b as u64 as usize] <= i as u32 {
0x10
} else {
0
};
let dk: u8 = if fv_last[ins.a as u64 as usize] <= i as u32 {
0x20
} else {
0
};
emit_op(prog, Op::ArrSt, (ins.flags & 3) | mv | dk, sl, pv[ins.a as u64 as usize], pv[ins.b as u64 as usize], line)?;
},
IrKind::ArrAdd => {
let sl: u32 = map_arr_slot_for_emit(ctx, ins.flags & 3, ins.dst);
let dk: u8 = if fv_last[ins.a as u64 as usize] <= i as u32 {
0x20
} else {
0
};
emit_op(prog, Op::ArrAdd, (ins.flags & 3) | dk, sl, pv[ins.a as u64 as usize], pf[ins.b as u64 as usize], line)?;
},
IrKind::ArrIn => {
let sl: u32 = map_arr_slot_for_emit(ctx, ins.flags & 3, ins.a);
let dk: u8 = if fv_last[ins.b as u64 as usize] <= i as u32 {
0x20
} else {
0
};
emit_op(prog, Op::ArrIn, (ins.flags & 3) | dk, pi[ins.dst as u64 as usize], sl, pv[ins.b as u64 as usize], line)?;
},
IrKind::ArrDel => {
let sl: u32 = map_arr_slot_for_emit(ctx, ins.flags & 3, ins.dst);
let dk: u8 = if fv_last[ins.a as u64 as usize] <= i as u32 {
0x20
} else {
0
};
emit_op(prog, Op::ArrDel, (ins.flags & 3) | dk, sl, pv[ins.a as u64 as usize], 0, line)?;
},
IrKind::ArrDelAll => {
let sl: u32 = map_arr_slot_for_emit(ctx, ins.flags & 3, ins.dst);
emit_op(prog, Op::ArrDelAll, ins.flags, sl, 0, 0, line)?;
},
IrKind::ArrLen => {
let sl: u32 = map_arr_slot_for_emit(ctx, ins.flags & 3, ins.a);
emit_op(prog, Op::ArrLen, ins.flags, pi[ins.dst as u64 as usize], sl, 0, line)?;
},
IrKind::ForInBeg => {
let sl: u32 = map_arr_slot_for_emit(ctx, ins.flags & 3, ins.a);
emit_op(prog, Op::ForInBeg, ins.flags, 0, sl, 0, line)?;
},
IrKind::ForInNext => emit_op(prog, Op::ForInNext, 0, pi[ins.dst as u64 as usize], pv[ins.a as u64 as usize], 0, line)?,
IrKind::ForInEnd => emit_op(prog, Op::ForInEnd, 0, 0, 0, 0, line)?,
IrKind::MatchConst => emit_op(prog, Op::MatchConst, ins.flags, pi[ins.dst as u64 as usize], pv[ins.a as u64 as usize], ins.b, line)?,
IrKind::MatchDyn => emit_op(prog, Op::MatchDyn, ins.flags, pi[ins.dst as u64 as usize], pv[ins.a as u64 as usize], pv[ins.b as u64 as usize], line)?,
IrKind::SubOp => {
let sm: IrSubMeta = ctx.sub_metas[ins.a as u64 as usize];
let aoff: u32 = check_u32_limit(prog.aux.len() as u64, line, "aux table limit exceeded")?;
prog.aux.push(if sm.pat_is_vreg {
1
} else {
0
});
prog.aux.push(if sm.pat_is_vreg {
pv[sm.pat_slot as u64 as usize]
} else {
sm.pat_slot
});
prog.aux.push(pv[sm.repl_vreg as u64 as usize]);
prog.aux.push(sm.tgt_kind);
let tsl: u32 = if sm.tgt_kind == TGT_FLD_IREG {
pi[sm.tgt_slot as u64 as usize]
} else if sm.tgt_kind == TGT_ARR_ELEM {
map_arr_slot_for_emit(ctx, sm.arr_kind, sm.tgt_slot)
} else {
sm.tgt_slot
};
prog.aux.push(tsl);
prog.aux.push(if sm.tgt_kind == TGT_ARR_ELEM {
pv[sm.key_vreg as u64 as usize]
} else {
0
});
emit_op(prog, Op::SubOp, ins.flags, pi[ins.dst as u64 as usize], aoff, sm.arr_kind as u32, line)?;
},
IrKind::PrintRec => {
let rv: u32 = if (ins.flags & 0x0f) != RedirKind::None.bytecode_tag() {
pv[ins.dst as u64 as usize]
} else {
0
};
emit_op(prog, Op::PrintRec, ins.flags, rv, 0, 0, line)?;
},
IrKind::PrintArgs => {
let rs = &ctx.arg_lists[ins.a as u64 as usize].regs;
let base: u32 = if args_are_contiguous(rs, &pv) {
if rs.is_empty() {
0
} else {
pv[rs[0] as u64 as usize]
}
} else {
for k in 0..rs.len() as u64 {
emit_op(prog, Op::MovV, 0, n_v_base + k as u32, pv[rs[k as usize] as u64 as usize], 0, line)?;
}
n_v_base
};
let rv: u32 = if (ins.flags & 0x0f) != RedirKind::None.bytecode_tag() {
pv[ins.dst as u64 as usize]
} else {
0
};
emit_op(prog, Op::PrintArgs, ins.flags, rv, base, rs.len() as u64 as u32, line)?;
},
IrKind::PrintFmt => {
let rs = &ctx.arg_lists[ins.a as u64 as usize].regs;
let has_redir: bool = (ins.flags & 0x0f) != RedirKind::None.bytecode_tag();
let base: u32 = if !has_redir && args_are_contiguous(rs, &pv) {
if rs.is_empty() {
0
} else {
pv[rs[0] as u64 as usize]
}
} else {
for k in 0..rs.len() as u64 {
emit_op(prog, Op::MovV, 0, n_v_base + k as u32, pv[rs[k as usize] as u64 as usize], 0, line)?;
}
if has_redir {
emit_op(prog, Op::MovV, 0, n_v_base + rs.len() as u64 as u32, pv[ins.b as u64 as usize], 0, line)?;
}
n_v_base
};
let d: u32 = if (ins.flags & 0x20) != 0 {
ins.dst
} else {
pv[ins.dst as u64 as usize]
};
emit_op(prog, Op::PrintFmt, ins.flags, d, base, rs.len() as u64 as u32, line)?;
},
IrKind::Getline => {
let gm: IrGetlineMeta = ctx.getline_metas[ins.a as u64 as usize];
let aoff: u32 = check_u32_limit(prog.aux.len() as u64, line, "aux table limit exceeded")?;
prog.aux.push(gm.tgt_kind);
let tsl: u32 = if gm.tgt_kind == TGT_FLD_IREG {
pi[gm.tgt_slot as u64 as usize]
} else if gm.tgt_kind == TGT_ARR_ELEM {
map_arr_slot_for_emit(ctx, gm.arr_kind, gm.tgt_slot)
} else {
gm.tgt_slot
};
prog.aux.push(tsl);
prog.aux.push(if gm.tgt_kind == TGT_ARR_ELEM {
pv[gm.key_vreg as u64 as usize]
} else {
0
});
prog.aux.push(gm.arr_kind as u32);
let has_src: bool = matches!(gm.mode, GetlineMode::FromFile) || matches!(gm.mode, GetlineMode::IntoVarFile) || matches!(gm.mode, GetlineMode::FromPipe) || matches!(gm.mode, GetlineMode::IntoVarPipe);
prog.aux.push(if has_src {
pv[gm.src_vreg as u64 as usize]
} else {
0
});
emit_op(prog, Op::Getline, ins.flags, pi[ins.dst as u64 as usize], aoff, 0, line)?;
},
IrKind::CallBuiltin => {
let rs = &ctx.arg_lists[ins.a as u64 as usize].regs;
let contig: bool = args_are_contiguous(rs, &pv);
let base: u32 = if contig {
if rs.is_empty() {
0
} else {
pv[rs[0] as u64 as usize]
}
} else {
for k in 0..rs.len() as u64 {
let mv: u8 = if arg_is_last_unique(rs, k, &fv_last, i as u32) {
1
} else {
0
};
emit_op(prog, Op::MovV, mv, n_v_base + k as u32, pv[rs[k as usize] as u64 as usize], 0, line)?;
}
n_v_base
};
if ins.flags == BuiltinFn::Split.bytecode_tag() {
let drop0: bool = rs.len() >= 1 && (!contig || (fv_last[rs[0] as u64 as usize] <= i as u32 && arg_is_unique_in(rs, 0)));
let drop1: bool = rs.len() >= 2 && (!contig || (fv_last[rs[1] as u64 as usize] <= i as u32 && arg_is_unique_in(rs, 1)));
let df: u32 = (if drop0 {
8
} else {
0
}) | (if drop1 {
16
} else {
0
});
let aoff: u32 = check_u32_limit(prog.aux.len() as u64, line, "aux table limit exceeded")?;
prog.aux.push(base);
prog.aux.push(rs.len() as u64 as u32);
prog.aux.push((ins.b & 7) | df);
prog.aux.push(map_arr_slot_for_emit(ctx, (ins.b & 3) as u8, ins.extra));
emit_op(prog, Op::CallBuiltin, ins.flags, pv[ins.dst as u64 as usize], aoff, rs.len() as u64 as u32, line)?;
} else {
let drop0: bool = rs.len() >= 1 && (!contig || (fv_last[rs[0] as u64 as usize] <= i as u32 && arg_is_unique_in(rs, 0)));
let df: u8 = if drop0 {
0x80
} else {
0
};
emit_op(prog, Op::CallBuiltin, (ins.flags & 0x7f) | df, pv[ins.dst as u64 as usize], base, rs.len() as u64 as u32, line)?;
}
},
}
}
let end_pc: u32 = check_u32_limit(prog.code.len() as u64, 0, "bytecode size limit exceeded")?;
Ok((entry_pc, end_pc, n_i, n_f, n_v))
}
