//! `apps/bawk2/opt/lower.blood`.
use crate::*;

// ─── Pass 1: Iterative AST -> IR Lowering ────────────────────────────────────
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ValRef {
pub bank: u8,
pub reg: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LoopCtx {
pub break_lbl: u32,
pub cont_lbl: u32,
pub forin_depth: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VarLoc {
Local(u32),
Global(u32),
Special(SpecialVar),
Argv,
Environ,
}

pub(crate) fn resolve_var(ctx: &mut OptCtx, fi: u64, name: &str, line: u32) -> Result<VarLoc, CompileError> {
if name == "ARGV" {
return Ok(VarLoc::Argv);
}
if name == "ENVIRON" {
return Ok(VarLoc::Environ);
}
if let Some(sv) = classify_special_var(name) {
return Ok(VarLoc::Special(sv));
}
if fi >= FN_USER_BASE as u64 {
if let Some(slot) = ctx.funcs[fi as usize].local_map.lookup_str(name) {
return Ok(VarLoc::Local(slot));
}
}
let gid: u32 = ensure_global(ctx, name, line)?;
Ok(VarLoc::Global(gid))
}

pub(crate) fn resolve_array_var(ctx: &mut OptCtx, fi: u64, name: &str, line: u32) -> Result<(u8, u32), CompileError> {
if name == "ARGV" {
return Ok((ARR_KIND_ARGV, 0));
}
if name == "ENVIRON" {
return Ok((ARR_KIND_ENVIRON, 0));
}
if matches!(classify_special_var(name), Some(_)) {
return Err(CompileError { line, msg: Str::lit("cannot index special scalar variable as array"), safe: false });
}
if fi >= FN_USER_BASE as u64 {
if let Some(slot) = ctx.funcs[fi as usize].local_map.lookup_str(name) {
if matches!(ctx.funcs[fi as usize].local_kinds[slot as u64 as usize], SymKind::Scalar) {
return Err(CompileError { line, msg: Str::lit("parameter used as both scalar and array"), safe: false });
}
ctx.funcs[fi as usize].local_kinds[slot as u64 as usize] = SymKind::Array;
return Ok((ARR_KIND_LOCAL, slot));
}
}
let gid: u32 = ensure_global(ctx, name, line)?;
if matches!(ctx.global_kinds[gid as u64 as usize], SymKind::Scalar) {
return Err(CompileError { line, msg: Str::lit("global variable used as both scalar and array"), safe: false });
}
ctx.global_kinds[gid as u64 as usize] = SymKind::Array;
Ok((ARR_KIND_GLOBAL, gid))
}

pub(crate) fn coerce_to_v(ctx: &mut OptCtx, fi: u64, vr: ValRef, line: u32) -> u32 {
if vr.bank == BANK_V {
return vr.reg;
}
if vr.bank == BANK_I {
let dst: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_INT });
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::I2V, 0, dst, vr.reg, 0, line));
return dst;
}
let dst: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_FLOAT });
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::F2V, 0, dst, vr.reg, 0, line));
dst
}

pub(crate) fn coerce_to_f(ctx: &mut OptCtx, fi: u64, vr: ValRef, line: u32) -> u32 {
if vr.bank == BANK_F {
return vr.reg;
}
if vr.bank == BANK_I {
let dst: u32 = fresh_f(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::I2F, 0, dst, vr.reg, 0, line));
return dst;
}
let dst: u32 = fresh_f(&mut ctx.funcs[fi as usize], false);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::V2F, 0, dst, vr.reg, 0, line));
dst
}

pub(crate) fn coerce_to_i_int(ctx: &mut OptCtx, fi: u64, vr: ValRef, line: u32) -> u32 {
if vr.bank == BANK_I {
return vr.reg;
}
if vr.bank == BANK_F {
let dst: u32 = fresh_i(&mut ctx.funcs[fi as usize], false);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::F2I, 0, dst, vr.reg, 0, line));
return dst;
}
let dst: u32 = fresh_i(&mut ctx.funcs[fi as usize], false);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::V2I, 0, dst, vr.reg, 0, line));
dst
}

pub(crate) fn coerce_to_bool(ctx: &mut OptCtx, fi: u64, vr: ValRef, line: u32) -> Result<u32, CompileError> {
if vr.bank == BANK_I {
if ctx.funcs[fi as usize].i_is_bool[vr.reg as u64 as usize] {
return Ok(vr.reg);
}
let zc: u32 = add_i_const(ctx, 0, line)?;
let zr: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ConstI, 0, zr, zc, 0, line));
let dst: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::CmpI, RelOp::Ne.bytecode_tag(), dst, vr.reg, zr, line));
return Ok(dst);
}
if vr.bank == BANK_F {
let zc: u32 = add_f_const(ctx, 0.0, line)?;
let zr: u32 = fresh_f(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ConstF, 0, zr, zc, 0, line));
let dst: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::CmpF, RelOp::Ne.bytecode_tag(), dst, vr.reg, zr, line));
return Ok(dst);
}
let dst: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::V2I, 1, dst, vr.reg, 0, line));
Ok(dst)
}

pub(crate) fn emit_forin_unwind(ctx: &mut OptCtx, fi: u64, count: u32, line: u32) {
for _ in 0..count {
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ForInEnd, 0, 0, 0, 0, line));
}
}

pub(crate) fn expr_const_field(ast: &ProgramAst, eid: ExprId) -> Option<u32> {
let mut cur: ExprId = eid;
loop {
match &ast.exprs[cur.raw as u64 as usize] {
ExprNode::Group(expr) => {
cur = *expr;
},
ExprNode::NumLit(val) => {
if (*val).is_finite() && *val >= 0.0 && *val <= MAX_FIELD_INDEX as f64 && (*val).floor() == *val {
return Some(*val as u32);
}
return None;
},
_ => return None,
}
}
}

pub(crate) fn unwrap_group(ast: &ProgramAst, eid: ExprId) -> ExprId {
let mut cur: ExprId = eid;
loop {
match &ast.exprs[cur.raw as u64 as usize] {
ExprNode::Group(expr) => {
cur = *expr;
},
_ => return cur,
}
}
}

pub(crate) fn emit_load_rec0(ctx: &mut OptCtx, fi: u64, line: u32) -> u32 {
let dst: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_RECSPAN | AWK_TY_STR | AWK_TY_STRNUM });
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::LdFldV, 1, dst, 0, 0, line));
dst
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LvalInfo {
pub kind: u32,
pub slot: u32,
pub key_vreg: u32,
pub arr_kind: u8,
}

pub(crate) fn emit_v(ctx: &mut OptCtx, fi: u64, ty_bits: u8, op: IrKind, flags: u8, a: u32, b: u32, line: u32) -> ValRef {
let r: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: ty_bits });
ctx.funcs[fi as usize].insts.push(mk_ir(op, flags, r, a, b, line));
ValRef { bank: BANK_V, reg: r }
}

pub(crate) fn emit_lval_load(ctx: &mut OptCtx, fi: u64, lv: LvalInfo, line: u32) -> ValRef {
let fld_bits: u8 = AWK_TY_RECSPAN | AWK_TY_STR | AWK_TY_STRNUM;
if lv.kind == TGT_GLOBAL_V {
return emit_v(ctx, fi, AWK_TY_ANY, IrKind::LdG, BANK_V, lv.slot, 0, line);
}
if lv.kind == TGT_LOCAL_V {
return emit_v(ctx, fi, AWK_TY_ANY, IrKind::LdL, BANK_V, lv.slot, 0, line);
}
if lv.kind == TGT_SPECIAL {
return emit_v(ctx, fi, AWK_TY_ANY, IrKind::LdSpec, 0, lv.slot, 0, line);
}
if lv.kind == TGT_FLD_CONST {
return emit_v(ctx, fi, fld_bits, IrKind::LdFldV, 1, lv.slot, 0, line);
}
if lv.kind == TGT_FLD_IREG {
return emit_v(ctx, fi, fld_bits, IrKind::LdFldV, 0, lv.slot, 0, line);
}
emit_v(ctx, fi, AWK_TY_ANY, IrKind::ArrLd, lv.arr_kind, lv.slot, lv.key_vreg, line)
}

pub(crate) fn emit_lval_store(ctx: &mut OptCtx, fi: u64, lv: LvalInfo, vr: ValRef, line: u32) {
let reg: u32 = coerce_to_v(ctx, fi, vr, line);
if lv.kind == TGT_GLOBAL_V {
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::StG, BANK_V, lv.slot, reg, 0, line));
return;
}
if lv.kind == TGT_LOCAL_V {
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::StL, BANK_V, lv.slot, reg, 0, line));
return;
}
if lv.kind == TGT_SPECIAL {
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::StSpec, 0, lv.slot, reg, 0, line));
return;
}
if lv.kind == TGT_FLD_CONST {
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::StFld, 1, lv.slot, reg, 0, line));
return;
}
if lv.kind == TGT_FLD_IREG {
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::StFld, 0, lv.slot, reg, 0, line));
return;
}
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ArrSt, lv.arr_kind, lv.slot, lv.key_vreg, reg, line));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Task {
Stmt(u32),
Expr { eid: u32, need_val: bool },
Lval(u32),
JoinKeys { n: u32, line: u32 },
DropVal,
CoerceTopToV(u32),
EmitLabel(u32),
EmitJmp(u32),
JmpIfFalse { lbl: u32, line: u32 },
JmpIfTrue { lbl: u32, line: u32 },
UnaryDone { op: UnOp, line: u32, need_val: bool },
BinaryDone { op: BinOp, line: u32, need_val: bool },
RelDone { op: RelOp, line: u32, need_val: bool },
FieldDone { line: u32, need_val: bool },
LvalFieldDone,
LvalIndexDone { eid: u32, line: u32 },
IndexDone { eid: u32, line: u32, need_val: bool },
InArrayDone { eid: u32, line: u32, need_val: bool },
MatchConstDone { re_idx: u32, neg: bool, line: u32, need_val: bool },
LogicMid { is_and: bool, rhs: u32, res_i: u32, done_lbl: u32, line: u32 },
LogicEnd { res_i: u32, done_lbl: u32, line: u32, need_val: bool },
TernMid { then_e: u32, else_e: u32, res_v: u32, else_lbl: u32, done_lbl: u32, line: u32 },
TernStoreThen { res_v: u32, done_lbl: u32, line: u32 },
TernEnd { res_v: u32, done_lbl: u32, line: u32, need_val: bool },
LvalLoadPeek(u32),
AssignDone { op: AssignOp, line: u32, need_val: bool, has_cur: bool },
IncrDone { kind: IncrKind, line: u32, need_val: bool },
BuiltinDone { eid: u32, func: BuiltinFn, argc: u32, line: u32, need_val: bool, sep_is_regex: bool },
SubDone { mode: SubMode, has_const_re: bool, re_idx: u32, has_target: bool, line: u32, need_val: bool },
CallDone { eid: u32, argc: u32, line: u32, need_val: bool },
CallArgVar { eid: u32, line: u32 },
GetlineDone { has_tgt: bool, has_src: bool, is_pipe: bool, line: u32, need_val: bool },
PrintDone { is_printf: bool, argc: u32, redir: RedirKind, has_tgt: bool, fmt_eid: u32, has_fmt_eid: bool, line: u32 },
IfCondDone { then_s: u32, has_else: bool, else_s: u32, line: u32 },
DelElemDone { sid: u32, line: u32 },
PushLoop { break_lbl: u32, cont_lbl: u32 },
PopLoop,
ForInInit { sid: u32, body: u32, head_lbl: u32, break_lbl: u32, line: u32 },
ForInPop,
ExitDone { has_code: bool, line: u32 },
ReturnDone { has_val: bool, line: u32 },
RangeRuleStart { gid: u32, end_e: u32, has_act: bool, act_s: u32, skip_lbl: u32, line: u32 },
RangeRuleEnd { gid: u32, line: u32 },
PushConstStr { sc: u32, line: u32 },
RangeCheck { gid: u32, active_lbl: u32, line: u32 },
}

pub(crate) fn push_join_keys(stack: &mut Vec<Task>, keys: &Vec<ExprId>, line: u32) {
let n: u64 = keys.len() as u64;
stack.push(Task::JoinKeys { n: n as u32, line });
let mut i: u64 = n;
while i > 0 {
i -= 1;
stack.push(Task::Expr { eid: keys[i as usize].raw, need_val: true });
}
}

pub(crate) fn emit_arith_assign(ctx: &mut OptCtx, fi: u64, op: AssignOp, lv: LvalInfo, cur: ValRef, rhs: ValRef, line: u32) -> ValRef {
let lf: u32 = coerce_to_f(ctx, fi, cur, line);
let rf: u32 = coerce_to_f(ctx, fi, rhs, line);
let dst: u32 = fresh_f(&mut ctx.funcs[fi as usize], false);
match op {
AssignOp::Set => {},
AssignOp::Add => ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::AddF, 0, dst, lf, rf, line)),
AssignOp::Sub => ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::SubF, 0, dst, lf, rf, line)),
AssignOp::Mul => ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::MulF, 0, dst, lf, rf, line)),
AssignOp::Div => ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::DivModF, 0, dst, lf, rf, line)),
AssignOp::Mod => ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::DivModF, 1, dst, lf, rf, line)),
AssignOp::Pow => ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::PowF, 0, dst, lf, rf, line)),
}
let out: ValRef = ValRef { bank: BANK_F, reg: dst };
emit_lval_store(ctx, fi, lv, out, line);
out
}

pub(crate) fn resolve_scalar_lval(ctx: &mut OptCtx, fi: u64, name: &str, line: u32, arr_msg: &str, builtin_msg: &str) -> Result<LvalInfo, CompileError> {
match resolve_var(ctx, fi, name, line)? {
VarLoc::Local(slot) => {
if matches!(ctx.funcs[fi as usize].local_kinds[slot as u64 as usize], SymKind::Array) {
return Err(CompileError { line, msg: rt::owned(&arr_msg), safe: false });
}
ctx.funcs[fi as usize].local_kinds[slot as u64 as usize] = SymKind::Scalar;
Ok(LvalInfo { kind: TGT_LOCAL_V, slot, key_vreg: 0, arr_kind: 0 })
},
VarLoc::Global(id) => {
if matches!(ctx.global_kinds[id as u64 as usize], SymKind::Array) {
return Err(CompileError { line, msg: rt::owned(&arr_msg), safe: false });
}
ctx.global_kinds[id as u64 as usize] = SymKind::Scalar;
Ok(LvalInfo { kind: TGT_GLOBAL_V, slot: id, key_vreg: 0, arr_kind: 0 })
},
VarLoc::Special(sv) => Ok(LvalInfo { kind: TGT_SPECIAL, slot: sv.bytecode_tag() as u32, key_vreg: 0, arr_kind: 0 }),
VarLoc::Argv | VarLoc::Environ => Err(CompileError { line, msg: rt::owned(&builtin_msg), safe: false }),
}
}

pub(crate) fn emit_loop_jump(ctx: &mut OptCtx, fi: u64, loops: &[LoopCtx], forin_depth: u32, is_break: bool, line: u32) -> Result<(), CompileError> {
if loops.is_empty() {
let msg: &str = if is_break {
"break statement outside of loop"
} else {
"continue statement outside of loop"
};
return Err(CompileError { line, msg: rt::owned(&msg), safe: false });
}
let lc: LoopCtx = loops[loops.len() - 1];
if forin_depth > lc.forin_depth {
emit_forin_unwind(ctx, fi, forin_depth - lc.forin_depth, line);
}
let lbl: u32 = if is_break {
lc.break_lbl
} else {
lc.cont_lbl
};
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::Jmp, 0, 0, lbl, 0, line));
Ok(())
}

#[inline]
pub(crate) fn pop_val(vals: &mut Vec<ValRef>) -> ValRef {
let v: ValRef = vals[vals.len() - 1];
vals.truncate(vals.len() - 1);
v
}

#[inline]
pub(crate) fn pop_lval(lvals: &mut Vec<LvalInfo>) -> LvalInfo {
let v: LvalInfo = lvals[lvals.len() - 1];
lvals.truncate(lvals.len() - 1);
v
}

pub(crate) fn run_lower_stack(ast: &ProgramAst, ctx: &mut OptCtx, re_cache: &mut RegexCache, fi: u64, stack: &mut Vec<Task>) -> Result<(), CompileError> {
let mut vals: Vec<ValRef> = Vec::new();
let mut lvals: Vec<LvalInfo> = Vec::new();
let mut loops: Vec<LoopCtx> = Vec::new();
let mut forin_depth: u32 = 0;
while !stack.is_empty() {
let task: Task = stack[stack.len() - 1];
stack.truncate(stack.len() - 1);
match task {
Task::PushConstStr { sc, line } => {
vals.push(emit_v(ctx, fi, AWK_TY_STR, IrKind::ConstS, 0, sc, 0, line));
},
Task::RangeCheck { gid, active_lbl, line } => {
let st_v: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_INT });
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::LdG, BANK_V, st_v, gid, 0, line));
let st_b: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::V2I, 1, st_b, st_v, 0, line));
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::JmpTrue, 0, st_b, active_lbl, 0, line));
},
Task::CoerceTopToV(line) => {
let vr: ValRef = vals[vals.len() - 1];
let reg: u32 = coerce_to_v(ctx, fi, vr, line);
let at_6__ = vals.len() - 1;
vals[at_6__] = ValRef { bank: BANK_V, reg };
},
Task::DropVal => {
if !vals.is_empty() {
vals.truncate(vals.len() - 1);
}
},
Task::EmitLabel(lbl) => {
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::Label, 0, lbl, 0, 0, 0));
},
Task::EmitJmp(lbl) => {
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::Jmp, 0, 0, lbl, 0, 0));
},
Task::JmpIfFalse { lbl, line } => {
let vr: ValRef = pop_val(&mut vals);
let br: u32 = coerce_to_bool(ctx, fi, vr, line)?;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::JmpFalse, 0, br, lbl, 0, line));
},
Task::JmpIfTrue { lbl, line } => {
let vr: ValRef = pop_val(&mut vals);
let br: u32 = coerce_to_bool(ctx, fi, vr, line)?;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::JmpTrue, 0, br, lbl, 0, line));
},
Task::PushLoop { break_lbl, cont_lbl } => {
loops.push(LoopCtx { break_lbl, cont_lbl, forin_depth });
},
Task::PopLoop => {
if !loops.is_empty() {
loops.truncate(loops.len() - 1);
}
},
Task::ForInPop => {
if forin_depth > 0 {
forin_depth -= 1;
}
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ForInEnd, 0, 0, 0, 0, 0));
},
Task::JoinKeys { n, line } => {
let nu: u64 = n as u64;
let start: u64 = vals.len() as u64 - nu;
let mut acc: u32 = coerce_to_v(ctx, fi, vals[start as usize], line);
let mut k: u64 = 1;
while k < nu {
let sep: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_STR });
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::LdSpec, 0, sep, SpecialVar::Subsep.bytecode_tag() as u32, 0, line));
let t1: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_STR });
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ConcatTake, if k > 1 {
1
} else {
0
}, t1, acc, sep, line));
let rhs: u32 = coerce_to_v(ctx, fi, vals[(start + k) as usize], line);
let t2: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_STR });
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ConcatTake, 1, t2, t1, rhs, line));
acc = t2;
k += 1;
}
vals.truncate(start as usize);
vals.push(ValRef { bank: BANK_V, reg: acc });
},
Task::Lval(eid) => {
let ue: ExprId = unwrap_group(ast, ExprId { raw: eid });
let line: u32 = ast.expr_lines[ue.raw as u64 as usize];
match &ast.exprs[ue.raw as u64 as usize] {
ExprNode::Var(name) => lvals.push(resolve_scalar_lval(ctx, fi, name, line, "cannot assign to array as scalar", "cannot assign to built-in array")?),
ExprNode::Field(expr) => {
match expr_const_field(ast, *expr) {
Some(k) => lvals.push(LvalInfo { kind: TGT_FLD_CONST, slot: k, key_vreg: 0, arr_kind: 0 }),
None => {
stack.push(Task::LvalFieldDone);
stack.push(Task::Expr { eid: expr.raw, need_val: true });
},
}
},
ExprNode::Index { keys, .. } => {
stack.push(Task::LvalIndexDone { eid: ue.raw, line });
push_join_keys(stack, keys, line);
},
_ => return Err(CompileError { line, msg: Str::lit("illegal assignment target"), safe: false }),
}
},
Task::LvalFieldDone => {
let vr: ValRef = pop_val(&mut vals);
let ir: u32 = coerce_to_i_int(ctx, fi, vr, 0);
lvals.push(LvalInfo { kind: TGT_FLD_IREG, slot: ir, key_vreg: 0, arr_kind: 0 });
},
Task::LvalIndexDone { eid, line } => {
let kv: ValRef = pop_val(&mut vals);
match &ast.exprs[eid as u64 as usize] {
ExprNode::Index { arr_name, .. } => {
let (ak, aslot) = resolve_array_var(ctx, fi, arr_name, line)?;
lvals.push(LvalInfo { kind: TGT_ARR_ELEM, slot: aslot, key_vreg: kv.reg, arr_kind: ak });
},
_ => {},
}
},
Task::Expr { eid, need_val } => {
let ue: ExprId = unwrap_group(ast, ExprId { raw: eid });
let line: u32 = ast.expr_lines[ue.raw as u64 as usize];
match &ast.exprs[ue.raw as u64 as usize] {
ExprNode::NumLit(val) => {
if !need_val {
continue;
}
if is_exact_i53(*val) {
let c: u32 = add_i_const(ctx, *val as i64, line)?;
let r: u32 = fresh_i(&mut ctx.funcs[fi as usize], *val == 0.0 || *val == 1.0);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ConstI, 0, r, c, 0, line));
vals.push(ValRef { bank: BANK_I, reg: r });
} else {
let c: u32 = add_f_const(ctx, *val, line)?;
let r: u32 = fresh_f(&mut ctx.funcs[fi as usize], !is_neg_zero(*val));
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ConstF, 0, r, c, 0, line));
vals.push(ValRef { bank: BANK_F, reg: r });
}
},
ExprNode::StrLit(bytes) => {
if !need_val {
continue;
}
let c: u32 = add_str_const(ctx, bytes, line)?;
vals.push(emit_v(ctx, fi, AWK_TY_STR, IrKind::ConstS, 0, c, 0, line));
},
ExprNode::RegexLit(pat) => {
let re_idx: u32 = add_regex(ctx, re_cache, pat, line)?;
let rec0: u32 = emit_load_rec0(ctx, fi, line);
if need_val {
let r: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::MatchConst, 0, r, rec0, re_idx, line));
vals.push(ValRef { bank: BANK_I, reg: r });
}
},
ExprNode::Var(name) => {
let lv: LvalInfo = resolve_scalar_lval(ctx, fi, name, line, "cannot use array in scalar context", "cannot use built-in array in scalar context")?;
if need_val {
vals.push(emit_lval_load(ctx, fi, lv, line));
}
},
ExprNode::Group(..) => {},
ExprNode::Field(expr) => {
match expr_const_field(ast, *expr) {
Some(k) => {
if need_val {
vals.push(emit_v(ctx, fi, AWK_TY_RECSPAN | AWK_TY_STR | AWK_TY_STRNUM, IrKind::LdFldV, 1, k, 0, line));
}
},
None => {
stack.push(Task::FieldDone { line, need_val });
stack.push(Task::Expr { eid: expr.raw, need_val: true });
},
}
},
ExprNode::Index { keys, .. } => {
// Always execute ArrLd even if !need_val (array element vivification!).
stack.push(Task::IndexDone { eid: ue.raw, line, need_val });
push_join_keys(stack, keys, line);
},
ExprNode::InArray { keys, .. } => {
stack.push(Task::InArrayDone { eid: ue.raw, line, need_val });
push_join_keys(stack, keys, line);
},
ExprNode::Unary { op, expr } => {
stack.push(Task::UnaryDone { op: *op, line, need_val });
stack.push(Task::Expr { eid: expr.raw, need_val: true });
},
ExprNode::Binary { op, lhs, rhs } => {
if matches!(*op, BinOp::And) || matches!(*op, BinOp::Or) {
let is_and: bool = matches!(*op, BinOp::And);
let res_i: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
let done_lbl: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
stack.push(Task::LogicMid { is_and, rhs: rhs.raw, res_i, done_lbl, line });
stack.push(Task::Expr { eid: lhs.raw, need_val: true });
if !need_val {
// Drop happens after LogicEnd pushes; handle via wrapper.
let mid: Task = stack[stack.len() - 2];
let le: Task = stack[stack.len() - 1];
stack.truncate(stack.len() - 2);
stack.push(Task::DropVal);
stack.push(mid);
stack.push(le);
}
continue;
}
if matches!(*op, BinOp::Match) || matches!(*op, BinOp::NotMatch) {
let ur: ExprId = unwrap_group(ast, *rhs);
match &ast.exprs[ur.raw as u64 as usize] {
ExprNode::RegexLit(pat) => {
let re_idx: u32 = add_regex(ctx, re_cache, pat, line)?;
stack.push(Task::MatchConstDone { re_idx, neg: matches!(*op, BinOp::NotMatch), line, need_val });
stack.push(Task::Expr { eid: lhs.raw, need_val: true });
continue;
},
_ => {},
}
}
stack.push(Task::BinaryDone { op: *op, line, need_val });
stack.push(Task::Expr { eid: rhs.raw, need_val: true });
stack.push(Task::Expr { eid: lhs.raw, need_val: true });
},
ExprNode::Rel { op, lhs, rhs } => {
stack.push(Task::RelDone { op: *op, line, need_val });
stack.push(Task::Expr { eid: rhs.raw, need_val: true });
stack.push(Task::Expr { eid: lhs.raw, need_val: true });
},
ExprNode::Ternary { cond, then_e, else_e } => {
let res_v: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_ANY });
let else_lbl: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
let done_lbl: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
if !need_val {
stack.push(Task::DropVal);
}
stack.push(Task::TernMid { then_e: then_e.raw, else_e: else_e.raw, res_v, else_lbl, done_lbl, line });
stack.push(Task::Expr { eid: cond.raw, need_val: true });
},
ExprNode::Assign { op, target, rhs } => {
let is_arr_add_stmt: bool = !need_val && matches!(*op, AssignOp::Add) && matches!(ast.exprs[unwrap_group(ast, *target).raw as u64 as usize], ExprNode::Index { .. });
let load_before: bool = !matches!(*op, AssignOp::Set) && !is_arr_add_stmt;
stack.push(Task::AssignDone { op: *op, line, need_val, has_cur: load_before });
stack.push(Task::Expr { eid: rhs.raw, need_val: true });
if load_before {
stack.push(Task::LvalLoadPeek(line));
}
stack.push(Task::Lval(target.raw));
},
ExprNode::Incr { kind, target } => {
stack.push(Task::IncrDone { kind: *kind, line, need_val });
stack.push(Task::Lval(target.raw));
},
ExprNode::Builtin { func, args } => {
let (lo, hi) = builtin_arity_bounds(*func);
let argc: u64 = args.len() as u64;
if argc < lo || argc > hi {
return Err(CompileError { line, msg: Str::lit("wrong number of arguments to builtin function"), safe: false });
}
if matches!(*func, BuiltinFn::Sub) || matches!(*func, BuiltinFn::Gsub) {
let mode: SubMode = if matches!(*func, BuiltinFn::Sub) {
SubMode::Sub
} else {
SubMode::Gsub
};
let up: ExprId = unwrap_group(ast, args[0]);
let mut has_const_re: bool = false;
let mut re_idx: u32 = 0;
match &ast.exprs[up.raw as u64 as usize] {
ExprNode::RegexLit(pat) => {
re_idx = add_regex(ctx, re_cache, pat, line)?;
has_const_re = true;
},
_ => {},
}
let has_target: bool = argc == 3;
stack.push(Task::SubDone { mode, has_const_re, re_idx, has_target, line, need_val });
if has_target {
stack.push(Task::Lval(args[2].raw));
}
stack.push(Task::Expr { eid: args[1].raw, need_val: true });
if !has_const_re {
stack.push(Task::Expr { eid: args[0].raw, need_val: true });
}
continue;
}
if matches!(*func, BuiltinFn::Length) && argc == 1 {
let ua: ExprId = unwrap_group(ast, args[0]);
match &ast.exprs[ua.raw as u64 as usize] {
ExprNode::Var(name) => {
let mut is_arr_or_unk: bool = false;
let mut ak: u8 = 0;
let mut aslot: u32 = 0;
match resolve_var(ctx, fi, name, line)? {
VarLoc::Argv => {
is_arr_or_unk = true;
ak = ARR_KIND_ARGV;
aslot = 0;
},
VarLoc::Environ => {
is_arr_or_unk = true;
ak = ARR_KIND_ENVIRON;
aslot = 0;
},
VarLoc::Local(slot) => {
if !matches!(ctx.funcs[fi as usize].local_kinds[slot as u64 as usize], SymKind::Scalar) {
// Do NOT commit SymKind here (length(u) leaves u uncommitted!).
is_arr_or_unk = true;
ak = ARR_KIND_LOCAL;
aslot = slot;
}
},
VarLoc::Global(id) => {
if !matches!(ctx.global_kinds[id as u64 as usize], SymKind::Scalar) {
is_arr_or_unk = true;
ak = ARR_KIND_GLOBAL;
aslot = id;
}
},
VarLoc::Special(..) => {},
}
if is_arr_or_unk {
if need_val {
let r: u32 = fresh_i(&mut ctx.funcs[fi as usize], false);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ArrLen, ak | 4, r, aslot, 0, line));
vals.push(ValRef { bank: BANK_I, reg: r });
}
continue;
}
},
_ => {},
}
}
if matches!(*func, BuiltinFn::Split) {
let ua: ExprId = unwrap_group(ast, args[1]);
match &ast.exprs[ua.raw as u64 as usize] {
ExprNode::Var(name) => {
let (ak, aslot) = resolve_array_var(ctx, fi, name, line)?;
let sep_is_regex: bool = if argc == 3 {
let us0: ExprId = unwrap_group(ast, args[2]);
matches!(ast.exprs[us0.raw as u64 as usize], ExprNode::RegexLit(..))
} else {
false
};
stack.push(Task::BuiltinDone { eid: ue.raw, func: *func, argc: argc as u32, line, need_val, sep_is_regex });
if argc == 3 {
let us: ExprId = unwrap_group(ast, args[2]);
match &ast.exprs[us.raw as u64 as usize] {
ExprNode::RegexLit(pat) => {
let sc: u32 = add_str_const(ctx, pat, line)?;
stack.push(Task::PushConstStr { sc, line });
},
_ => stack.push(Task::Expr { eid: args[2].raw, need_val: true }),
}
}
lvals.push(LvalInfo { kind: TGT_ARR_ELEM, slot: aslot, key_vreg: 0, arr_kind: ak });
stack.push(Task::Expr { eid: args[0].raw, need_val: true });
continue;
},
_ => return Err(CompileError { line, msg: Str::lit("second argument to split must be an array"), safe: false }),
}
}
stack.push(Task::BuiltinDone { eid: ue.raw, func: *func, argc: argc as u32, line, need_val, sep_is_regex: false });
let mut k: u64 = argc;
while k > 0 {
k -= 1;
if matches!(*func, BuiltinFn::Match) && k == 1 {
let ur: ExprId = unwrap_group(ast, args[1]);
match &ast.exprs[ur.raw as u64 as usize] {
ExprNode::RegexLit(pat) => {
let _ = add_regex(ctx, re_cache, pat, line)?;
let sc: u32 = add_str_const(ctx, pat, line)?;
stack.push(Task::PushConstStr { sc, line });
continue;
},
_ => {},
}
}
stack.push(Task::Expr { eid: args[k as usize].raw, need_val: true });
}
},
ExprNode::Call { name, args } => {
if !ctx.fn_map.contains_str(name) {
return Err(CompileError { line, msg: rt::text(&[&"calling undefined function ", &name]), safe: false });
}
let argc: u64 = args.len() as u64;
stack.push(Task::CallDone { eid: ue.raw, argc: argc as u32, line, need_val });
let mut k: u64 = argc;
while k > 0 {
k -= 1;
let ua: ExprId = unwrap_group(ast, args[k as usize]);
let is_bare_non_spec: bool = match &ast.exprs[ua.raw as u64 as usize] {
ExprNode::Var(aname) => matches!(classify_special_var(aname), None),
_ => false,
};
if is_bare_non_spec {
stack.push(Task::CallArgVar { eid: args[k as usize].raw, line });
} else {
stack.push(Task::Expr { eid: args[k as usize].raw, need_val: true });
}
}
},
ExprNode::Getline { target, source, is_pipe } => {
let has_tgt: bool = matches!(*target, Some(_));
let has_src: bool = matches!(*source, Some(_));
stack.push(Task::GetlineDone { has_tgt, has_src, is_pipe: *is_pipe, line, need_val });
if let Some(se) = *source {
stack.push(Task::Expr { eid: se.raw, need_val: true });
}
if let Some(te) = *target {
stack.push(Task::Lval(te.raw));
}
},
}
},
Task::FieldDone { line, need_val } => {
let vr: ValRef = pop_val(&mut vals);
let ir: u32 = coerce_to_i_int(ctx, fi, vr, line);
let dst: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_RECSPAN | AWK_TY_STR | AWK_TY_STRNUM });
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::LdFldV, 0, dst, ir, 0, line));
if need_val {
vals.push(ValRef { bank: BANK_V, reg: dst });
}
},
Task::IndexDone { eid, line, need_val } => {
let kv: ValRef = pop_val(&mut vals);
match &ast.exprs[eid as u64 as usize] {
ExprNode::Index { arr_name, .. } => {
let (ak, aslot) = resolve_array_var(ctx, fi, arr_name, line)?;
let dst: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_ANY });
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ArrLd, ak, dst, aslot, kv.reg, line));
if need_val {
vals.push(ValRef { bank: BANK_V, reg: dst });
}
},
_ => {},
}
},
Task::InArrayDone { eid, line, need_val } => {
let kv: ValRef = pop_val(&mut vals);
match &ast.exprs[eid as u64 as usize] {
ExprNode::InArray { arr_name, .. } => {
let (ak, aslot) = resolve_array_var(ctx, fi, arr_name, line)?;
if need_val {
let dst: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ArrIn, ak, dst, aslot, kv.reg, line));
vals.push(ValRef { bank: BANK_I, reg: dst });
}
},
_ => {},
}
},
Task::MatchConstDone { re_idx, neg, line, need_val } => {
let hv: ValRef = pop_val(&mut vals);
let hreg: u32 = coerce_to_v(ctx, fi, hv, line);
if need_val {
let dst: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::MatchConst, if neg {
1
} else {
0
}, dst, hreg, re_idx, line));
vals.push(ValRef { bank: BANK_I, reg: dst });
}
},
Task::UnaryDone { op, line, need_val } => {
let vr: ValRef = pop_val(&mut vals);
if !need_val {
continue;
}
match op {
UnOp::Plus => {
let fr: u32 = coerce_to_f(ctx, fi, vr, line);
vals.push(ValRef { bank: BANK_F, reg: fr });
},
UnOp::Neg => {
let fr: u32 = coerce_to_f(ctx, fi, vr, line);
let dst: u32 = fresh_f(&mut ctx.funcs[fi as usize], false);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::NegF, 0, dst, fr, 0, line));
vals.push(ValRef { bank: BANK_F, reg: dst });
},
UnOp::Not => {
let br: u32 = coerce_to_bool(ctx, fi, vr, line)?;
let zc: u32 = add_i_const(ctx, 0, line)?;
let zr: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ConstI, 0, zr, zc, 0, line));
let dst: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::CmpI, RelOp::Eq.bytecode_tag(), dst, br, zr, line));
vals.push(ValRef { bank: BANK_I, reg: dst });
},
}
},
Task::BinaryDone { op, line, need_val } => {
let rhs: ValRef = vals[vals.len() - 1];
let lhs: ValRef = vals[vals.len() - 2];
vals.truncate(vals.len() - 2);
match op {
BinOp::Add | BinOp::Sub | BinOp::Mul => {
let lf: u32 = coerce_to_f(ctx, fi, lhs, line);
let rf: u32 = coerce_to_f(ctx, fi, rhs, line);
if !need_val {
continue;
}
let dst: u32 = fresh_f(&mut ctx.funcs[fi as usize], false);
let k: IrKind = if matches!(op, BinOp::Add) {
IrKind::AddF
} else if matches!(op, BinOp::Sub) {
IrKind::SubF
} else {
IrKind::MulF
};
ctx.funcs[fi as usize].insts.push(mk_ir(k, 0, dst, lf, rf, line));
vals.push(ValRef { bank: BANK_F, reg: dst });
},
BinOp::Div | BinOp::Mod => {
let lf: u32 = coerce_to_f(ctx, fi, lhs, line);
let rf: u32 = coerce_to_f(ctx, fi, rhs, line);
let dst: u32 = fresh_f(&mut ctx.funcs[fi as usize], false);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::DivModF, if matches!(op, BinOp::Mod) {
1
} else {
0
}, dst, lf, rf, line));
if need_val {
vals.push(ValRef { bank: BANK_F, reg: dst });
}
},
BinOp::Pow => {
let lf: u32 = coerce_to_f(ctx, fi, lhs, line);
let rf: u32 = coerce_to_f(ctx, fi, rhs, line);
let dst: u32 = fresh_f(&mut ctx.funcs[fi as usize], false);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::PowF, 0, dst, lf, rf, line));
if need_val {
vals.push(ValRef { bank: BANK_F, reg: dst });
}
},
BinOp::Concat => {
if !need_val {
continue;
}
let lv: u32 = coerce_to_v(ctx, fi, lhs, line);
let rv: u32 = coerce_to_v(ctx, fi, rhs, line);
vals.push(emit_v(ctx, fi, AWK_TY_STR, IrKind::ConcatTake, 0, lv, rv, line));
},
BinOp::Match | BinOp::NotMatch => {
let lv: u32 = coerce_to_v(ctx, fi, lhs, line);
let rv: u32 = coerce_to_v(ctx, fi, rhs, line);
let dst: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::MatchDyn, if matches!(op, BinOp::NotMatch) {
1
} else {
0
}, dst, lv, rv, line));
if need_val {
vals.push(ValRef { bank: BANK_I, reg: dst });
}
},
BinOp::And | BinOp::Or => {},
}
},
Task::RelDone { op, line, need_val } => {
let rhs: ValRef = vals[vals.len() - 1];
let lhs: ValRef = vals[vals.len() - 2];
vals.truncate(vals.len() - 2);
if !need_val {
continue;
}
let dst: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
if lhs.bank == BANK_I && rhs.bank == BANK_I {
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::CmpI, op.bytecode_tag(), dst, lhs.reg, rhs.reg, line));
} else if (lhs.bank == BANK_I || lhs.bank == BANK_F) && (rhs.bank == BANK_I || rhs.bank == BANK_F) {
let lf: u32 = coerce_to_f(ctx, fi, lhs, line);
let rf: u32 = coerce_to_f(ctx, fi, rhs, line);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::CmpF, op.bytecode_tag(), dst, lf, rf, line));
} else {
let lv: u32 = coerce_to_v(ctx, fi, lhs, line);
let rv: u32 = coerce_to_v(ctx, fi, rhs, line);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::CmpV, op.bytecode_tag(), dst, lv, rv, line));
}
vals.push(ValRef { bank: BANK_I, reg: dst });
},
Task::LogicMid { is_and, rhs, res_i, done_lbl, line } => {
let lv: ValRef = pop_val(&mut vals);
let lb: u32 = coerce_to_bool(ctx, fi, lv, line)?;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::MovI, 0, res_i, lb, 0, line));
let jk: IrKind = if is_and {
IrKind::JmpFalse
} else {
IrKind::JmpTrue
};
ctx.funcs[fi as usize].insts.push(mk_ir(jk, 0, lb, done_lbl, 0, line));
stack.push(Task::LogicEnd { res_i, done_lbl, line, need_val: true });
stack.push(Task::Expr { eid: rhs, need_val: true });
},
Task::LogicEnd { res_i, done_lbl, line, need_val } => {
let rv: ValRef = pop_val(&mut vals);
let rb: u32 = coerce_to_bool(ctx, fi, rv, line)?;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::MovI, 0, res_i, rb, 0, line));
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::Label, 0, done_lbl, 0, 0, line));
if need_val {
vals.push(ValRef { bank: BANK_I, reg: res_i });
}
},
Task::TernMid { then_e, else_e, res_v, else_lbl, done_lbl, line } => {
let cv: ValRef = pop_val(&mut vals);
let cb: u32 = coerce_to_bool(ctx, fi, cv, line)?;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::JmpFalse, 0, cb, else_lbl, 0, line));
stack.push(Task::TernEnd { res_v, done_lbl, line, need_val: true });
stack.push(Task::Expr { eid: else_e, need_val: true });
stack.push(Task::EmitLabel(else_lbl));
stack.push(Task::TernStoreThen { res_v, done_lbl, line });
stack.push(Task::Expr { eid: then_e, need_val: true });
},
Task::TernStoreThen { res_v, done_lbl, line } => {
let tv: ValRef = pop_val(&mut vals);
let tr: u32 = coerce_to_v(ctx, fi, tv, line);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::MovV, 0, res_v, tr, 0, line));
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::Jmp, 0, 0, done_lbl, 0, line));
},
Task::TernEnd { res_v, done_lbl, line, need_val } => {
let ev: ValRef = pop_val(&mut vals);
let er: u32 = coerce_to_v(ctx, fi, ev, line);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::MovV, 0, res_v, er, 0, line));
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::Label, 0, done_lbl, 0, 0, line));
if need_val {
vals.push(ValRef { bank: BANK_V, reg: res_v });
}
},
Task::LvalLoadPeek(line) => {
let lv: LvalInfo = lvals[lvals.len() - 1];
let cur: ValRef = emit_lval_load(ctx, fi, lv, line);
vals.push(cur);
},
Task::AssignDone { op, line, need_val, has_cur } => {
let rhs: ValRef = pop_val(&mut vals);
let lv: LvalInfo = pop_lval(&mut lvals);
if matches!(op, AssignOp::Set) {
emit_lval_store(ctx, fi, lv, rhs, line);
if need_val {
vals.push(rhs);
}
} else if lv.kind == TGT_ARR_ELEM && matches!(op, AssignOp::Add) && !need_val && !has_cur {
let df: u32 = coerce_to_f(ctx, fi, rhs, line);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ArrAdd, lv.arr_kind, lv.slot, lv.key_vreg, df, line));
} else {
let cur: ValRef = if has_cur {
let c: ValRef = pop_val(&mut vals);
c
} else {
emit_lval_load(ctx, fi, lv, line)
};
let out: ValRef = emit_arith_assign(ctx, fi, op, lv, cur, rhs, line);
if need_val {
vals.push(out);
}
}
},
Task::IncrDone { kind, line, need_val } => {
let lv: LvalInfo = pop_lval(&mut lvals);
if lv.kind == TGT_FLD_CONST || lv.kind == TGT_FLD_IREG {
let dst: u32 = fresh_f(&mut ctx.funcs[fi as usize], false);
let fl: u8 = kind.bytecode_tag() | (if lv.kind == TGT_FLD_CONST {
0x10
} else {
0
});
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::IncFld, fl, dst, lv.slot, 0, line));
if need_val {
vals.push(ValRef { bank: BANK_F, reg: dst });
}
continue;
}
if lv.kind == TGT_ARR_ELEM && !need_val {
let is_inc_a: bool = matches!(kind, IncrKind::PreInc) || matches!(kind, IncrKind::PostInc);
let dc: u32 = add_f_const(ctx, if is_inc_a {
1.0
} else {
-1.0
}, line)?;
let dr: u32 = fresh_f(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ConstF, 0, dr, dc, 0, line));
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ArrAdd, lv.arr_kind, lv.slot, lv.key_vreg, dr, line));
continue;
}
let is_inc: bool = matches!(kind, IncrKind::PreInc) || matches!(kind, IncrKind::PostInc);
let is_post: bool = matches!(kind, IncrKind::PostInc) || matches!(kind, IncrKind::PostDec);
let cur: ValRef = emit_lval_load(ctx, fi, lv, line);
let cf: u32 = coerce_to_f(ctx, fi, cur, line);
let oc: u32 = add_f_const(ctx, 1.0, line)?;
let one_r: u32 = fresh_f(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ConstF, 0, one_r, oc, 0, line));
let nf: u32 = fresh_f(&mut ctx.funcs[fi as usize], false);
ctx.funcs[fi as usize].insts.push(mk_ir(if is_inc {
IrKind::AddF
} else {
IrKind::SubF
}, 0, nf, cf, one_r, line));
emit_lval_store(ctx, fi, lv, ValRef { bank: BANK_F, reg: nf }, line);
if need_val {
vals.push(ValRef { bank: BANK_F, reg: if is_post {
cf
} else {
nf
} });
}
},
Task::SubDone { mode, has_const_re, re_idx, has_target, line, need_val } => {
let lv: LvalInfo = if has_target {
let t: LvalInfo = pop_lval(&mut lvals);
t
} else {
LvalInfo { kind: TGT_FLD_CONST, slot: 0, key_vreg: 0, arr_kind: 0 }
};
let repl_v: ValRef = pop_val(&mut vals);
let repl_r: u32 = coerce_to_v(ctx, fi, repl_v, line);
let mut pat_slot: u32 = re_idx;
let pat_is_vreg: bool = !has_const_re;
if pat_is_vreg {
let pv: ValRef = pop_val(&mut vals);
pat_slot = coerce_to_v(ctx, fi, pv, line);
}
let mid: u32 = push_sub_meta(ctx, IrSubMeta { pat_is_vreg, pat_slot, repl_vreg: repl_r, tgt_kind: lv.kind, tgt_slot: lv.slot, key_vreg: lv.key_vreg, arr_kind: lv.arr_kind }, line)?;
let dst: u32 = fresh_i(&mut ctx.funcs[fi as usize], false);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::SubOp, mode.bytecode_tag(), dst, mid, lv.arr_kind as u32, line));
if need_val {
vals.push(ValRef { bank: BANK_I, reg: dst });
}
},
Task::BuiltinDone { eid, func, argc, line, need_val, sep_is_regex } => {
let _ = eid;
let mut regs: Vec<u32> = Vec::new();
let mut split_extra: u32 = 0;
let mut split_ak: u8 = 0;
if matches!(func, BuiltinFn::Split) {
let lv: LvalInfo = pop_lval(&mut lvals);
split_extra = lv.slot;
split_ak = lv.arr_kind;
let n_pushed: u64 = if argc == 3 {
2
} else {
1
};
let start: u64 = vals.len() as u64 - n_pushed;
regs.push(coerce_to_v(ctx, fi, vals[start as usize], line));
if argc == 3 {
regs.push(coerce_to_v(ctx, fi, vals[(start + 1) as usize], line));
}
vals.truncate(start as usize);
} else {
let nu: u64 = argc as u64;
let start: u64 = vals.len() as u64 - nu;
for i in 0..nu {
regs.push(coerce_to_v(ctx, fi, vals[(start + i) as usize], line));
}
vals.truncate(start as usize);
}
let al: u32 = push_arg_list(ctx, regs, line)?;
let ret_ty: AwkType = match func {
BuiltinFn::Sprintf | BuiltinFn::Substr | BuiltinFn::Tolower | BuiltinFn::Toupper => AwkType { bits: AWK_TY_STR },
BuiltinFn::Length | BuiltinFn::Index | BuiltinFn::Match | BuiltinFn::Split | BuiltinFn::System | BuiltinFn::Close | BuiltinFn::Fflush => AwkType { bits: AWK_TY_INT },
_ => AwkType { bits: AWK_TY_FLOAT },
};
let dst: u32 = fresh_v(&mut ctx.funcs[fi as usize], ret_ty);
let split_b: u32 = split_ak as u32 | (if sep_is_regex {
4
} else {
0
});
let mut ins: IrInst = mk_ir(IrKind::CallBuiltin, func.bytecode_tag(), dst, al, split_b, line);
ins.extra = split_extra;
ctx.funcs[fi as usize].insts.push(ins);
if need_val {
vals.push(ValRef { bank: BANK_V, reg: dst });
}
},
Task::CallArgVar { eid, line } => {
let ue: ExprId = unwrap_group(ast, ExprId { raw: eid });
match &ast.exprs[ue.raw as u64 as usize] {
ExprNode::Var(name) => {
match resolve_var(ctx, fi, name, line)? {
VarLoc::Local(slot) => {
vals.push(emit_v(ctx, fi, AWK_TY_ANY, IrKind::LdL, BANK_V, slot, 0, line));
},
VarLoc::Global(id) => {
vals.push(emit_v(ctx, fi, AWK_TY_ANY, IrKind::LdG, BANK_V, id, 0, line));
},
VarLoc::Argv | VarLoc::Environ | VarLoc::Special(..) => {},
}
},
_ => {},
}
},
Task::CallDone { eid, argc, line, need_val } => {
match &ast.exprs[eid as u64 as usize] {
ExprNode::Call { name, args } => {
let fn_idx: u32 = match ctx.fn_map.lookup_str(name) {
Some(idx) => idx,
None => return Err(CompileError { line, msg: rt::text(&[&"calling undefined function ", &name]), safe: false }),
};
let mut n_expr: u64 = 0;
let nu: u64 = argc as u64;
for k in 0..nu {
let ua: ExprId = unwrap_group(ast, args[k as usize]);
let mut takes_val: bool = true;
match &ast.exprs[ua.raw as u64 as usize] {
ExprNode::Var(aname) => {
if matches!(classify_special_var(aname), None) {
match resolve_var(ctx, fi, aname, line)? {
VarLoc::Argv | VarLoc::Environ | VarLoc::Special(..) => {
takes_val = false;
},
_ => {},
}
}
},
_ => {},
}
if takes_val {
n_expr += 1;
}
}
let base: u64 = vals.len() as u64 - n_expr;
let mut ei: u64 = 0;
let mut cargs: Vec<IrCallArg> = Vec::new();
for k in 0..nu {
let ua: ExprId = unwrap_group(ast, args[k as usize]);
match &ast.exprs[ua.raw as u64 as usize] {
ExprNode::Var(aname) => {
if matches!(classify_special_var(aname), None) {
match resolve_var(ctx, fi, aname, line)? {
VarLoc::Argv => cargs.push(IrCallArg { arg_kind: ARG_KIND_ARGV, slot: 0, snap: OPT_U32_SENTINEL }),
VarLoc::Environ => cargs.push(IrCallArg { arg_kind: ARG_KIND_ENVIRON, slot: 0, snap: OPT_U32_SENTINEL }),
VarLoc::Local(slot) => {
let vr: ValRef = vals[(base + ei) as usize];
ei += 1;
cargs.push(IrCallArg { arg_kind: ARG_KIND_LOCAL, slot, snap: vr.reg });
},
VarLoc::Global(id) => {
let vr: ValRef = vals[(base + ei) as usize];
ei += 1;
cargs.push(IrCallArg { arg_kind: ARG_KIND_GLOBAL, slot: id, snap: vr.reg });
},
VarLoc::Special(..) => {},
}
continue;
}
},
_ => {},
}
let vr: ValRef = vals[(base + ei) as usize];
ei += 1;
let vreg: u32 = coerce_to_v(ctx, fi, vr, line);
cargs.push(IrCallArg { arg_kind: ARG_KIND_VREG, slot: vreg, snap: OPT_U32_SENTINEL });
}
vals.truncate(base as usize);
let mid: u32 = push_call_meta(ctx, fn_idx, cargs, need_val, line)?;
let dst: u32 = if need_val {
fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_ANY })
} else {
OPT_U32_SENTINEL
};
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::CallFn, 0, dst, fn_idx, mid, line));
if need_val {
vals.push(ValRef { bank: BANK_V, reg: dst });
}
},
_ => {},
}
},
Task::GetlineDone { has_tgt, has_src, is_pipe, line, need_val } => {
let src_vreg: u32 = if has_src {
let sv: ValRef = pop_val(&mut vals);
coerce_to_v(ctx, fi, sv, line)
} else {
0
};
let lv: LvalInfo = if has_tgt {
let t: LvalInfo = pop_lval(&mut lvals);
t
} else {
LvalInfo { kind: TGT_FLD_CONST, slot: 0, key_vreg: 0, arr_kind: 0 }
};
let mode: GetlineMode = if is_pipe {
if has_tgt {
GetlineMode::IntoVarPipe
} else {
GetlineMode::FromPipe
}
} else if has_src {
if has_tgt {
GetlineMode::IntoVarFile
} else {
GetlineMode::FromFile
}
} else {
if has_tgt {
GetlineMode::IntoVar
} else {
GetlineMode::Plain
}
};
let mid: u32 = push_getline_meta(ctx, IrGetlineMeta { mode, tgt_kind: lv.kind, tgt_slot: lv.slot, key_vreg: lv.key_vreg, arr_kind: lv.arr_kind, src_vreg }, line)?;
let dst: u32 = fresh_i(&mut ctx.funcs[fi as usize], false);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::Getline, mode.bytecode_tag(), dst, mid, 0, line));
if need_val {
vals.push(ValRef { bank: BANK_I, reg: dst });
}
},
Task::PrintDone { is_printf, argc, redir, has_tgt, fmt_eid, has_fmt_eid, line } => {
let redir_v: u32 = if has_tgt {
let tv: ValRef = pop_val(&mut vals);
coerce_to_v(ctx, fi, tv, line)
} else {
0
};
let nu: u64 = argc as u64;
let start: u64 = vals.len() as u64 - nu;
if !is_printf && nu == 0 {
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::PrintRec, redir.bytecode_tag(), redir_v, 0, 0, line));
continue;
}
if is_printf {
if nu == 0 {
return Err(CompileError { line, msg: Str::lit("printf requires a format string"), safe: false });
}
let plan_opt: Option<u32> = if has_fmt_eid {
let uf: ExprId = unwrap_group(ast, ExprId { raw: fmt_eid });
match &ast.exprs[uf.raw as u64 as usize] {
ExprNode::StrLit(bytes) => try_compile_fmt(ctx, bytes),
_ => None,
}
} else {
None
};
let fmt_reg: u32 = coerce_to_v(ctx, fi, vals[start as usize], line);
let mut regs: Vec<u32> = Vec::new();
for i in 1..nu {
regs.push(coerce_to_v(ctx, fi, vals[(start + i) as usize], line));
}
vals.truncate(start as usize);
let al: u32 = push_arg_list(ctx, regs, line)?;
match plan_opt {
Some(pid) => {
let ins: IrInst = mk_ir(IrKind::PrintFmt, redir.bytecode_tag() | 0x20, pid, al, redir_v, line);
ctx.funcs[fi as usize].insts.push(ins);
},
None => {
let ins: IrInst = mk_ir(IrKind::PrintFmt, redir.bytecode_tag(), fmt_reg, al, redir_v, line);
ctx.funcs[fi as usize].insts.push(ins);
},
}
continue;
}
let mut regs: Vec<u32> = Vec::new();
for i in 0..nu {
regs.push(coerce_to_v(ctx, fi, vals[(start + i) as usize], line));
}
vals.truncate(start as usize);
let al: u32 = push_arg_list(ctx, regs, line)?;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::PrintArgs, redir.bytecode_tag(), redir_v, al, 0, line));
},
Task::IfCondDone { then_s, has_else, else_s, line } => {
let cv: ValRef = pop_val(&mut vals);
let cb: u32 = coerce_to_bool(ctx, fi, cv, line)?;
if has_else {
let else_lbl: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
let end_lbl: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::JmpFalse, 0, cb, else_lbl, 0, line));
stack.push(Task::EmitLabel(end_lbl));
stack.push(Task::Stmt(else_s));
stack.push(Task::EmitLabel(else_lbl));
stack.push(Task::EmitJmp(end_lbl));
stack.push(Task::Stmt(then_s));
} else {
let end_lbl: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::JmpFalse, 0, cb, end_lbl, 0, line));
stack.push(Task::EmitLabel(end_lbl));
stack.push(Task::Stmt(then_s));
}
},
Task::DelElemDone { sid, line } => {
let kv: ValRef = pop_val(&mut vals);
match &ast.stmts[sid as u64 as usize] {
StmtNode::DeleteElem { arr_name, .. } => {
let (ak, aslot) = resolve_array_var(ctx, fi, arr_name, line)?;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ArrDel, ak, aslot, kv.reg, 0, line));
},
_ => {},
}
},
Task::ForInInit { sid, body, head_lbl, break_lbl, line } => {
match &ast.stmts[sid as u64 as usize] {
StmtNode::ForIn { var_name, arr_name, .. } => {
let (ak, aslot) = resolve_array_var(ctx, fi, arr_name, line)?;
let vloc: LvalInfo = resolve_scalar_lval(ctx, fi, var_name, line, "for-in loop variable cannot be an array", "for-in loop variable cannot be an array")?;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ForInBeg, ak, 0, aslot, 0, line));
forin_depth += 1;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::Label, 0, head_lbl, 0, 0, line));
let ok_i: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
let key_v: u32 = fresh_v(&mut ctx.funcs[fi as usize], AwkType { bits: AWK_TY_STR });
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ForInNext, 0, ok_i, key_v, 0, line));
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::JmpFalse, 0, ok_i, break_lbl, 0, line));
emit_lval_store(ctx, fi, vloc, ValRef { bank: BANK_V, reg: key_v }, line);
stack.push(Task::ForInPop);
stack.push(Task::EmitLabel(break_lbl));
stack.push(Task::PopLoop);
stack.push(Task::EmitJmp(head_lbl));
stack.push(Task::Stmt(body));
loops.push(LoopCtx { break_lbl, cont_lbl: head_lbl, forin_depth });
},
_ => {},
}
},
Task::ExitDone { has_code, line } => {
if has_code {
let cv: ValRef = pop_val(&mut vals);
let ci: u32 = coerce_to_i_int(ctx, fi, cv, line);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ExitProg, 1, 0, ci, 0, line));
} else {
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ExitProg, 2, 0, 0, 0, line));
}
},
Task::ReturnDone { has_val, line } => {
emit_forin_unwind(ctx, fi, forin_depth, line);
if has_val {
let rv: ValRef = pop_val(&mut vals);
let reg: u32 = coerce_to_v(ctx, fi, rv, line);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::Ret, BANK_V, 0, reg, 0, line));
} else {
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::Ret, 3, 0, 0, 0, line));
}
},
Task::RangeRuleStart { gid, end_e, has_act, act_s, skip_lbl, line } => {
let sv: ValRef = pop_val(&mut vals);
let sb: u32 = coerce_to_bool(ctx, fi, sv, line)?;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::JmpFalse, 0, sb, skip_lbl, 0, line));
let oc: u32 = add_i_const(ctx, 1, line)?;
let oi: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ConstI, 0, oi, oc, 0, line));
let ov: u32 = coerce_to_v(ctx, fi, ValRef { bank: BANK_I, reg: oi }, line);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::StG, BANK_V, gid, ov, 0, line));
if has_act {
stack.push(Task::Stmt(act_s));
} else {
stack.push(Task::PrintDone { is_printf: false, argc: 0, redir: RedirKind::None, has_tgt: false, fmt_eid: 0, has_fmt_eid: false, line });
}
stack.push(Task::RangeRuleEnd { gid, line });
stack.push(Task::Expr { eid: end_e, need_val: true });
},
Task::RangeRuleEnd { gid, line } => {
let ev: ValRef = pop_val(&mut vals);
let eb: u32 = coerce_to_bool(ctx, fi, ev, line)?;
let keep_lbl: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::JmpFalse, 0, eb, keep_lbl, 0, line));
let zc: u32 = add_i_const(ctx, 0, line)?;
let zi: u32 = fresh_i(&mut ctx.funcs[fi as usize], true);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ConstI, 0, zi, zc, 0, line));
let zv: u32 = coerce_to_v(ctx, fi, ValRef { bank: BANK_I, reg: zi }, line);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::StG, BANK_V, gid, zv, 0, line));
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::Label, 0, keep_lbl, 0, 0, line));
},
Task::Stmt(sid) => {
let line: u32 = ast.stmt_lines[sid as u64 as usize];
match &ast.stmts[sid as u64 as usize] {
StmtNode::Empty => {},
StmtNode::Expr(expr) => {
stack.push(Task::Expr { eid: expr.raw, need_val: false });
},
StmtNode::Block(stmts) => {
let mut i: u64 = stmts.len() as u64;
while i > 0 {
i -= 1;
stack.push(Task::Stmt(stmts[i as usize].raw));
}
},
StmtNode::Print { is_printf, args, redir, target } => {
let argc: u64 = args.len() as u64;
let has_tgt: bool = matches!(*target, Some(_));
let has_fmt_eid: bool = *is_printf && argc > 0;
let fmt_eid: u32 = if has_fmt_eid {
args[0].raw
} else {
0
};
stack.push(Task::PrintDone { is_printf: *is_printf, argc: argc as u32, redir: *redir, has_tgt, fmt_eid, has_fmt_eid, line });
if let Some(te) = *target {
stack.push(Task::Expr { eid: te.raw, need_val: true });
}
let mut i: u64 = argc;
while i > 0 {
i -= 1;
stack.push(Task::CoerceTopToV(line));
stack.push(Task::Expr { eid: args[i as usize].raw, need_val: true });
}
},
StmtNode::If { cond, then_s, else_s } => {
match *else_s {
Some(es) => stack.push(Task::IfCondDone { then_s: then_s.raw, has_else: true, else_s: es.raw, line }),
None => stack.push(Task::IfCondDone { then_s: then_s.raw, has_else: false, else_s: 0, line }),
}
stack.push(Task::Expr { eid: cond.raw, need_val: true });
},
StmtNode::While { cond, body } => {
let head: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
let brk: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
stack.push(Task::EmitLabel(brk));
stack.push(Task::PopLoop);
stack.push(Task::EmitJmp(head));
stack.push(Task::Stmt(body.raw));
stack.push(Task::PushLoop { break_lbl: brk, cont_lbl: head });
stack.push(Task::JmpIfFalse { lbl: brk, line });
stack.push(Task::Expr { eid: cond.raw, need_val: true });
stack.push(Task::EmitLabel(head));
},
StmtNode::DoWhile { body, cond } => {
let top: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
let cont: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
let brk: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
stack.push(Task::EmitLabel(brk));
stack.push(Task::JmpIfTrue { lbl: top, line });
stack.push(Task::Expr { eid: cond.raw, need_val: true });
stack.push(Task::EmitLabel(cont));
stack.push(Task::PopLoop);
stack.push(Task::Stmt(body.raw));
stack.push(Task::PushLoop { break_lbl: brk, cont_lbl: cont });
stack.push(Task::EmitLabel(top));
},
StmtNode::For { init, cond, post, body } => {
let head: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
let cont: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
let brk: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
stack.push(Task::EmitLabel(brk));
stack.push(Task::EmitJmp(head));
if let Some(ps) = *post {
stack.push(Task::Stmt(ps.raw));
}
stack.push(Task::EmitLabel(cont));
stack.push(Task::PopLoop);
stack.push(Task::Stmt(body.raw));
stack.push(Task::PushLoop { break_lbl: brk, cont_lbl: cont });
if let Some(ce) = *cond {
stack.push(Task::JmpIfFalse { lbl: brk, line });
stack.push(Task::Expr { eid: ce.raw, need_val: true });
}
stack.push(Task::EmitLabel(head));
if let Some(is_) = *init {
stack.push(Task::Stmt(is_.raw));
}
},
StmtNode::ForIn { body, .. } => {
let head: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
let brk: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
stack.push(Task::ForInInit { sid, body: body.raw, head_lbl: head, break_lbl: brk, line });
},
StmtNode::DeleteElem { keys, .. } => {
stack.push(Task::DelElemDone { sid, line });
push_join_keys(stack, keys, line);
},
StmtNode::DeleteAll(arr_name) => {
let (ak, aslot) = resolve_array_var(ctx, fi, arr_name, line)?;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ArrDelAll, ak, aslot, 0, 0, line));
},
StmtNode::Break => emit_loop_jump(ctx, fi, &loops, forin_depth, true, line)?,
StmtNode::Continue => emit_loop_jump(ctx, fi, &loops, forin_depth, false, line)?,
StmtNode::Next => {
emit_forin_unwind(ctx, fi, forin_depth, line);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::NextRec, 0, 0, 0, 0, line));
},
StmtNode::Nextfile => {
emit_forin_unwind(ctx, fi, forin_depth, line);
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::NextFile, 0, 0, 0, 0, line));
},
StmtNode::Exit(code) => {
match *code {
Some(ce) => {
stack.push(Task::ExitDone { has_code: true, line });
stack.push(Task::Expr { eid: ce.raw, need_val: true });
},
None => stack.push(Task::ExitDone { has_code: false, line }),
}
},
StmtNode::Return(val) => {
if fi < FN_USER_BASE as u64 {
return Err(CompileError { line, msg: Str::lit("return statement outside of function"), safe: false });
}
match *val {
Some(ve) => {
stack.push(Task::ReturnDone { has_val: true, line });
stack.push(Task::Expr { eid: ve.raw, need_val: true });
},
None => stack.push(Task::ReturnDone { has_val: false, line }),
}
},
}
},
}
}
Ok(())
}

pub(crate) fn pass1_lower(ast: &ProgramAst, ctx: &mut OptCtx, re_cache: &mut RegexCache) -> Result<(), CompileError> {
// Register user functions first so forward calls resolve cleanly.
for i in 0..ast.funcs.len() as u64 {
let name = &ast.funcs[i as usize].name;
let line: u32 = ast.funcs[i as usize].line;
if ctx.fn_map.contains_str(name) {
return Err(CompileError { line, msg: Str::lit("duplicate function definition"), safe: false });
}
if matches!(classify_builtin_name(name), Some(_)) || matches!(classify_special_var(name), Some(_)) || name == "ARGV" || name == "ENVIRON" {
return Err(CompileError { line, msg: Str::lit("function name conflicts with built-in"), safe: false });
}
let _ = ctx.fn_map.put(rt::owned(&name), i as u32);
let mut f: IrFunc = ir_func_new(name, line);
f.active = true;
f.n_params = ast.funcs[i as usize].params.len() as u64 as u32;
for p in 0..ast.funcs[i as usize].params.len() as u64 {
let pname = &ast.funcs[i as usize].params[p as usize].name;
if pname == name || matches!(classify_special_var(pname), Some(_)) || pname == "ARGV" || pname == "ENVIRON" {
return Err(CompileError { line, msg: Str::lit("invalid function parameter name"), safe: false });
}
if f.local_map.contains_str(pname) {
return Err(CompileError { line, msg: Str::lit("duplicate function parameter name"), safe: false });
}
let _ = ensure_local(&mut f, pname);
}
ctx.funcs.push(f);
}
// BEGIN
if !ast.begins.is_empty() {
let fi: u64 = FN_BEGIN as u64;
ctx.funcs[fi as usize].active = true;
let mut stack: Vec<Task> = Vec::new();
let mut i: u64 = ast.begins.len() as u64;
while i > 0 {
i -= 1;
stack.push(Task::Stmt(ast.begins[i as usize].raw));
}
run_lower_stack(ast, ctx, re_cache, fi, &mut stack)?;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ExitProg, 0, 0, 0, 0, 0));
}
// MAIN rules
if !ast.rules.is_empty() {
let fi: u64 = FN_MAIN as u64;
ctx.funcs[fi as usize].active = true;
let mut stack: Vec<Task> = Vec::new();
let mut i: u64 = ast.rules.len() as u64;
while i > 0 {
i -= 1;
let rule: RuleAst = ast.rules[i as usize];
if matches!(rule.action, Some(_)) {
ctx.main_has_action = true;
}
match rule.pat {
RulePattern::Always => {
match rule.action {
Some(sid) => stack.push(Task::Stmt(sid.raw)),
None => stack.push(Task::PrintDone { is_printf: false, argc: 0, redir: RedirKind::None, has_tgt: false, fmt_eid: 0, has_fmt_eid: false, line: rule.line }),
}
},
RulePattern::Single(pat) => {
let skip: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
stack.push(Task::EmitLabel(skip));
match rule.action {
Some(sid) => stack.push(Task::Stmt(sid.raw)),
None => stack.push(Task::PrintDone { is_printf: false, argc: 0, redir: RedirKind::None, has_tgt: false, fmt_eid: 0, has_fmt_eid: false, line: rule.line }),
}
stack.push(Task::JmpIfFalse { lbl: skip, line: rule.line });
stack.push(Task::Expr { eid: pat.raw, need_val: true });
},
RulePattern::Range { start, end } => {
ctx.main_has_range = true;
let ridx: u32 = ctx.range_count;
ctx.range_count += 1;
let gid: u32 = alloc_internal_global(ctx, "__rng_", ridx, rule.line)?;
ctx.range_state_globals.push(gid);
let skip: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
let active_lbl: u32 = fresh_label(&mut ctx.funcs[fi as usize]);
let (has_act, act_s) = match rule.action {
Some(sid) => (true, sid.raw),
None => (false, 0),
};
stack.push(Task::EmitLabel(skip));
if has_act {
stack.push(Task::Stmt(act_s));
} else {
stack.push(Task::PrintDone { is_printf: false, argc: 0, redir: RedirKind::None, has_tgt: false, fmt_eid: 0, has_fmt_eid: false, line: rule.line });
}
stack.push(Task::RangeRuleEnd { gid, line: rule.line });
stack.push(Task::Expr { eid: end.raw, need_val: true });
stack.push(Task::EmitLabel(active_lbl));
stack.push(Task::EmitJmp(skip));
stack.push(Task::RangeRuleStart { gid, end_e: end.raw, has_act, act_s, skip_lbl: skip, line: rule.line });
stack.push(Task::Expr { eid: start.raw, need_val: true });
stack.push(Task::RangeCheck { gid, active_lbl, line: rule.line });
},
}
}
run_lower_stack(ast, ctx, re_cache, fi, &mut stack)?;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ExitProg, 0, 0, 0, 0, 0));
}
// END
if !ast.ends.is_empty() {
let fi: u64 = FN_END as u64;
ctx.funcs[fi as usize].active = true;
let mut stack: Vec<Task> = Vec::new();
let mut i: u64 = ast.ends.len() as u64;
while i > 0 {
i -= 1;
stack.push(Task::Stmt(ast.ends[i as usize].raw));
}
run_lower_stack(ast, ctx, re_cache, fi, &mut stack)?;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ExitProg, 0, 0, 0, 0, 0));
}
// User functions
for i in 0..ast.funcs.len() as u64 {
let fi: u64 = FN_USER_BASE as u64 + i;
let mut stack: Vec<Task> = vec![Task::Stmt(ast.funcs[i as usize].body.raw)];
run_lower_stack(ast, ctx, re_cache, fi, &mut stack)?;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::Ret, 3, 0, 0, 0, ast.funcs[i as usize].line));
}
Ok(())
}
