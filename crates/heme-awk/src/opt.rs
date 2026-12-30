//! `apps/bawk2/opt.blood`.
use crate::*;

#[derive(Debug)]
pub struct CompileOpts {
pub safe_mode: bool,
pub posix_mode: bool,
pub enc: Encoding,
pub cli_vars: Vec<Str>,
}

pub(crate) const OPT_I53_MAX_F: f64 = 9_007_199_254_740_992.0;

pub(crate) const OPT_I53_MIN_F: f64 = -9_007_199_254_740_992.0;

pub(crate) const OPT_U32_SENTINEL: u32 = 0xffff_ffff;

pub(crate) const OPT_MAX_WIDE_VAL: u64 = 0xffff_fffe;

pub(crate) const OPT_MAX_U16_INLINE: u32 = 65_534;

pub(crate) const OPT_INLINE_MAX_OPS: u64 = 32;

pub(crate) const OPT_INLINE_CALLER_BUDGET: u64 = 1024;

pub(crate) const OPT_INLINE_MAX_ROUNDS: u64 = 2;

pub(crate) const OPT_FOLD_MAX_ROUNDS: u64 = 4;

pub(crate) const OPT_TYPE_MAX_ROUNDS: u64 = 64;

pub(crate) const OPT_PF_MAX_ALL: u64 = 4;

pub(crate) const OPT_PF_MAX_ANY: u64 = 16;

pub(crate) const OPT_NUMLOOP_MAX_OPS: u64 = 256;

pub(crate) const OPT_NUMLOOP_MAX_REGS: u64 = 32;

pub(crate) const OPT_LDL_PEEK: u8 = 0x20;

pub(crate) const ARR_KIND_GLOBAL: u8 = 0;

pub(crate) const ARR_KIND_LOCAL: u8 = 1;

pub(crate) const ARR_KIND_ARGV: u8 = 2;

pub(crate) const ARR_KIND_ENVIRON: u8 = 3;

pub(crate) const TGT_FLD_CONST: u32 = 0;

pub(crate) const TGT_FLD_IREG: u32 = 1;

pub(crate) const TGT_GLOBAL_V: u32 = 2;

pub(crate) const TGT_LOCAL_V: u32 = 3;

pub(crate) const TGT_ARR_ELEM: u32 = 4;

pub(crate) const TGT_SPECIAL: u32 = 5;

pub(crate) const FN_BEGIN: u32 = 0;

pub(crate) const FN_MAIN: u32 = 1;

pub(crate) const FN_MAIN_EXACT: u32 = 2;

pub(crate) const FN_END: u32 = 3;

pub(crate) const FN_USER_BASE: u32 = 4;

pub(crate) const EFF_IMPURE_PREFILTER: u32 = EFF_WRITES_FIELD | EFF_REBUILDS_REC0 | EFF_CLOBBERS_COUNTERS | EFF_MAY_CLOBBER_REC | EFF_IO | EFF_WRITES_RSTART | EFF_VIVIFIES_ARR | EFF_GETLINE | EFF_EXIT | EFF_NEXT | EFF_NEXTFILE | EFF_WRITES_GLOBAL | EFF_WRITES_SPECIAL | EFF_SUB_GSUB | EFF_MAY_TRAP | EFF_USES_RAND;

pub(crate) const EFF_CLOBBER_REC_MASK: u32 = EFF_MAY_CLOBBER_REC | EFF_WRITES_FIELD | EFF_REBUILDS_REC0 | EFF_GETLINE | EFF_SUB_GSUB;

// ─── Numeric & Byte Helpers (no `utf`/`value` DAG import) ────────────────────
#[inline]
pub(crate) fn opt_neg_f64(x: f64) -> f64 {
f64::from_bits(x.to_bits() ^ (1u64 << 63))
}

#[inline]
pub(crate) fn is_neg_zero(x: f64) -> bool {
x.to_bits() == (1u64 << 63)
}

#[inline]
pub(crate) fn is_exact_i53(x: f64) -> bool {
x.is_finite() && x >= OPT_I53_MIN_F && x <= OPT_I53_MAX_F && x.floor() == x && !is_neg_zero(x)
}

#[inline]
pub(crate) fn i64_in_i53(x: i64) -> bool {
x >= -9_007_199_254_740_992 && x <= 9_007_199_254_740_992
}

pub(crate) fn checked_i53_add(a: i64, b: i64) -> Option<i64> {
let r: i64 = match a.checked_add(b).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return None, };
if i64_in_i53(r) {
Some(r)
} else {
None
}
}

pub(crate) fn checked_i53_sub(a: i64, b: i64) -> Option<i64> {
let r: i64 = match a.checked_sub(b).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return None, };
if i64_in_i53(r) {
Some(r)
} else {
None
}
}

pub(crate) fn checked_i53_mul(a: i64, b: i64) -> Option<i64> {
if (a == 0 && b < 0) || (b == 0 && a < 0) {
return None;
}
let r: i64 = match a.checked_mul(b).ok_or(Overflow {}) { Ok(v) => v, Err(Overflow {  }) => return None, };
if i64_in_i53(r) {
Some(r)
} else {
None
}
}

pub(crate) fn opt_bytes_copy(src: &[u8]) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(src.len());
rt::push_bytes(&mut out, src);
out
}

pub(crate) fn bytes_contains_byte(xs: &[u8], needle: u8) -> bool {
for i in 0..xs.len() as u64 {
if xs[i as usize] == needle {
return true;
}
}
false
}

pub(crate) fn flip_rel_op(op: RelOp) -> RelOp {
match op {
RelOp::Eq => RelOp::Eq,
RelOp::Ne => RelOp::Ne,
RelOp::Lt => RelOp::Gt,
RelOp::Le => RelOp::Ge,
RelOp::Gt => RelOp::Lt,
RelOp::Ge => RelOp::Le,
}
}

pub(crate) fn eval_rel_i(op: RelOp, a: i64, b: i64) -> i64 {
let ok: bool = match op {
RelOp::Eq => a == b,
RelOp::Ne => a != b,
RelOp::Lt => a < b,
RelOp::Le => a <= b,
RelOp::Gt => a > b,
RelOp::Ge => a >= b,
};
if ok {
1
} else {
0
}
}

pub(crate) fn eval_rel_f(op: RelOp, a: f64, b: f64) -> i64 {
let ok: bool = match op {
RelOp::Eq => a == b,
RelOp::Ne => a != b,
RelOp::Lt => a < b,
RelOp::Le => a <= b,
RelOp::Gt => a > b,
RelOp::Ge => a >= b,
};
if ok {
1
} else {
0
}
}

pub(crate) fn rel_op_of_tag(t: u8) -> RelOp {
match RelOp::from_u8_tag(t) {
Some(r) => r,
None => RelOp::Eq,
}
}

pub(crate) fn check_u32_limit(n: u64, line: u32, msg: &str) -> Result<u32, CompileError> {
if n > OPT_MAX_WIDE_VAL {
return Err(CompileError { line, msg: rt::owned(&msg), safe: false });
}
Ok(n as u32)
}

pub(crate) fn builtin_arity_bounds(f: BuiltinFn) -> (u64, u64) {
match f {
BuiltinFn::Atan2 => (2, 2),
BuiltinFn::Cos | BuiltinFn::Sin | BuiltinFn::Exp | BuiltinFn::Log | BuiltinFn::Sqrt | BuiltinFn::Int | BuiltinFn::Tolower | BuiltinFn::Toupper | BuiltinFn::System | BuiltinFn::Close => (1, 1),
BuiltinFn::Rand => (0, 0),
BuiltinFn::Srand | BuiltinFn::Length | BuiltinFn::Fflush => (0, 1),
BuiltinFn::Index | BuiltinFn::Match => (2, 2),
BuiltinFn::Split | BuiltinFn::Substr => (2, 3),
BuiltinFn::Sprintf => (1, 65_535),
BuiltinFn::Sub | BuiltinFn::Gsub => (2, 3),
}
}

pub(crate) fn special_bit(sv: SpecialVar) -> u16 {
1u16 << sv.bytecode_tag()
}

// ─── Internal IR & Symbol Table ──────────────────────────────────────────────
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IrKind {
Nop,
Label,
ConstI,
ConstF,
ConstS,
ConstU,
MovI,
MovF,
MovV,
I2F,
F2I,
V2I,
V2F,
I2V,
F2V,
ToStr,
PinV,
AddI,
SubI,
MulI,
DivModF,
AddF,
SubF,
MulF,
NegF,
PowF,
ConcatAppend,
ConcatTake,
CmpI,
CmpF,
CmpV,
CmpFieldNum,
Jmp,
JmpTrue,
JmpFalse,
EnterNumLoop,
CallFn,
Ret,
LdG,
StG,
LdL,
StL,
LdSpec,
StSpec,
LdFldV,
LdFldNum,
StFld,
IncFld,
NextRec,
NextFile,
ExitProg,
ArrLd,
ArrSt,
ArrAdd,
ArrIn,
ArrDel,
ArrDelAll,
ArrLen,
ForInBeg,
ForInNext,
ForInEnd,
MatchConst,
MatchDyn,
SubOp,
PrintRec,
PrintArgs,
PrintFmt,
Getline,
CallBuiltin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IrInst {
pub kind: IrKind,
pub flags: u8,
pub dst: u32,
pub a: u32,
pub b: u32,
pub extra: u32,
pub line: u32,
}

#[inline]
pub(crate) fn mk_ir(kind: IrKind, flags: u8, dst: u32, a: u32, b: u32, line: u32) -> IrInst {
IrInst { kind, flags, dst, a, b, extra: 0, line }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IrCallArg {
pub arg_kind: u8,
pub slot: u32,
pub snap: u32,
}

#[derive(Debug)]
pub(crate) struct IrArgList {
pub regs: Vec<u32>,
}

#[derive(Debug)]
pub(crate) struct IrCallMeta {
pub fn_idx: u32,
pub args: Vec<IrCallArg>,
pub has_ret: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IrSubMeta {
pub pat_is_vreg: bool,
pub pat_slot: u32,
pub repl_vreg: u32,
pub tgt_kind: u32,
pub tgt_slot: u32,
pub key_vreg: u32,
pub arr_kind: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IrGetlineMeta {
pub mode: GetlineMode,
pub tgt_kind: u32,
pub tgt_slot: u32,
pub key_vreg: u32,
pub arr_kind: u8,
pub src_vreg: u32,
}

#[derive(Debug)]
pub(crate) struct IrFunc {
pub name: Str,
pub active: bool,
pub n_params: u32,
pub local_names: Vec<Str>,
pub local_map: Map<Str, u32>,
pub local_kinds: Vec<SymKind>,
pub n_i: u32,
pub n_f: u32,
pub n_v: u32,
pub n_labels: u32,
pub i_is_bool: Vec<bool>,
pub f_non_neg_zero: Vec<bool>,
pub v_ty: Vec<AwkType>,
pub insts: Vec<IrInst>,
pub effects: EffectMask,
pub max_field: u32,
pub writes_specials: u16,
pub reads_nr_fnr: bool,
pub reads_rec: bool,
pub line: u32,
}

pub(crate) fn ir_func_new(name: &str, line: u32) -> IrFunc {
IrFunc { name: rt::owned(&name), active: false, n_params: 0, local_names: Vec::new(), local_map: rt::Map::<Str, u32>::new(), local_kinds: Vec::new(), n_i: 0, n_f: 0, n_v: 0, n_labels: 0, i_is_bool: Vec::new(), f_non_neg_zero: Vec::new(), v_ty: Vec::new(), insts: Vec::new(), effects: EffectMask::empty(), max_field: 0, writes_specials: 0, reads_nr_fnr: false, reads_rec: false, line }
}

pub(crate) fn fresh_i(f: &mut IrFunc, is_bool: bool) -> u32 {
let id: u32 = f.n_i;
f.n_i += 1;
f.i_is_bool.push(is_bool);
id
}

pub(crate) fn fresh_f(f: &mut IrFunc, non_neg_zero: bool) -> u32 {
let id: u32 = f.n_f;
f.n_f += 1;
f.f_non_neg_zero.push(non_neg_zero);
id
}

pub(crate) fn fresh_v(f: &mut IrFunc, ty: AwkType) -> u32 {
let id: u32 = f.n_v;
f.n_v += 1;
f.v_ty.push(ty);
id
}

pub(crate) fn fresh_label(f: &mut IrFunc) -> u32 {
let id: u32 = f.n_labels;
f.n_labels += 1;
id
}

pub(crate) fn ensure_local(f: &mut IrFunc, name: &str) -> u32 {
match f.local_map.lookup_str(name) {
Some(id) => id,
None => {
let id: u32 = f.local_names.len() as u64 as u32;
f.local_names.push(rt::owned(&name));
let _ = f.local_map.put(rt::owned(&name), id);
f.local_kinds.push(SymKind::Unknown);
id
},
}
}

#[derive(Debug)]
pub(crate) struct IrNumLoopMeta {
pub plan_idx: u32,
pub exit_lbl: u32,
pub mirror_deopt_ir_idx: Vec<(u32, u32)>,
}

#[derive(Debug)]
pub(crate) struct OptCtx {
pub opts: CompileOpts,
pub funcs: Vec<IrFunc>,
pub fn_map: Map<Str, u32>,
pub fn_is_rec: Vec<bool>,
pub global_names: Vec<Str>,
pub global_map: Map<Str, u32>,
pub global_kinds: Vec<SymKind>,
pub global_ty: Vec<AwkType>,
pub cli_vars: Vec<Str>,
pub global_arr_slot: Vec<u32>,
pub global_f_slot: Vec<u32>,
pub global_reads: Vec<u32>,
pub n_global_arr: u32,
pub n_global_f: u32,
pub i_consts: Vec<i64>,
pub i_map: Map<i64, u32>,
pub f_consts: Vec<f64>,
pub f_map: Map<u64, u32>,
pub str_blob: Bytes,
pub str_spans: Vec<ByteSpan>,
pub str_map: Map<Str, u32>,
pub fmt_plans: Vec<FmtPlan>,
pub regex_handles: Vec<RegexHandle>,
pub arg_lists: Vec<IrArgList>,
pub call_metas: Vec<IrCallMeta>,
pub sub_metas: Vec<IrSubMeta>,
pub getline_metas: Vec<IrGetlineMeta>,
pub num_loops: Vec<NumLoopPlan>,
pub num_loop_metas: Vec<IrNumLoopMeta>,
pub range_count: u32,
pub range_state_globals: Vec<u32>,
pub main_exact_stmt: Option<StmtId>,
pub main_exact_is_default: bool,
pub main_exact_used: bool,
pub main_has_action: bool,
pub main_has_range: bool,
pub sym_local_off: Vec<u64>,
pub sym_may_be_arr: Vec<bool>,
}

impl OptCtx {
pub(crate) fn new(opts: &CompileOpts) -> OptCtx {
let funcs: Vec<IrFunc> = vec![ir_func_new("__begin", 0), ir_func_new("__main", 0), ir_func_new("__main_exact", 0), ir_func_new("__end", 0)];
let mut str_map: Map<Str, u32> = rt::Map::<Str, u32>::new();
let _ = str_map.put(Str::new(), 0);
let mut cli_vars: Vec<Str> = Vec::new();
for i in 0..opts.cli_vars.len() as u64 {
cli_vars.push(opts.cli_vars[i as usize].clone());
}
OptCtx { opts: CompileOpts { safe_mode: opts.safe_mode, posix_mode: opts.posix_mode, enc: opts.enc, cli_vars: Vec::new() }, funcs, fn_map: rt::Map::<Str, u32>::new(), fn_is_rec: Vec::new(), global_names: Vec::new(), global_map: rt::Map::<Str, u32>::new(), global_kinds: Vec::new(), global_ty: Vec::new(), cli_vars, global_arr_slot: Vec::new(), global_f_slot: Vec::new(), global_reads: Vec::new(), n_global_arr: 0, n_global_f: 0, i_consts: Vec::new(), i_map: rt::Map::<i64, u32>::new(), f_consts: Vec::new(), f_map: rt::Map::<u64, u32>::new(), str_blob: Bytes::new(), str_spans: vec![ByteSpan { off: 0, len: 0 }], str_map, fmt_plans: Vec::new(), regex_handles: Vec::new(), arg_lists: Vec::new(), call_metas: Vec::new(), sub_metas: Vec::new(), getline_metas: Vec::new(), num_loops: Vec::new(), num_loop_metas: Vec::new(), range_count: 0, range_state_globals: Vec::new(), main_exact_stmt: None, main_exact_is_default: false, main_exact_used: false, main_has_action: false, main_has_range: false, sym_local_off: Vec::new(), sym_may_be_arr: Vec::new() }
}
}

pub(crate) fn add_i_const(ctx: &mut OptCtx, val: i64, line: u32) -> Result<u32, CompileError> {
if let Some(idx) = ctx.i_map.get_cloned(&val) {
return Ok(idx);
}
let idx: u32 = check_u32_limit(ctx.i_consts.len() as u64, line, "integer constant pool limit exceeded")?;
ctx.i_consts.push(val);
ctx.i_map.insert(val, idx);
Ok(idx)
}

pub(crate) fn add_f_const(ctx: &mut OptCtx, val: f64, line: u32) -> Result<u32, CompileError> {
let bits: u64 = val.to_bits();
if let Some(idx) = ctx.f_map.get_cloned(&bits) {
return Ok(idx);
}
let idx: u32 = check_u32_limit(ctx.f_consts.len() as u64, line, "float constant pool limit exceeded")?;
ctx.f_consts.push(val);
ctx.f_map.insert(bits, idx);
Ok(idx)
}

impl OptCtx {
pub(crate) fn push_str_const(&mut self, bytes: &[u8], line: u32) -> Result<u32, CompileError> {
let off: u64 = self.str_blob.len() as u64;
if bytes.len() > 0x7fff_fffe || off > 0x7fff_fffe - bytes.len() as u64 || self.str_spans.len() >= 0x7fff_fffe {
return Err(CompileError { line, msg: Str::lit("constant string table limit exceeded"), safe: false });
}
rt::push_bytes(&mut self.str_blob, bytes);
let idx: u32 = self.str_spans.len() as u64 as u32;
self.str_spans.push(ByteSpan { off: off as u32, len: bytes.len() as u64 as u32 });
Ok(idx)
}
}

pub(crate) fn add_str_const(ctx: &mut OptCtx, bytes: &[u8], line: u32) -> Result<u32, CompileError> {
if bytes.is_empty() {
return Ok(0);
}
if let Ok(s) = bytes_to_str(bytes) {
if let Some(idx) = ctx.str_map.lookup_str(&s) {
return Ok(idx);
}
let idx: u32 = ctx.push_str_const(bytes, line)?;
ctx.str_map.insert(s.clone(), idx);
return Ok(idx);
}
for i in 1..ctx.str_spans.len() as u64 {
let sp: ByteSpan = ctx.str_spans[i as usize];
let lo: u64 = sp.off as u64;
if rt::bytes::eq(&ctx.str_blob[lo as usize..(lo + sp.len as u64) as usize], bytes) {
return Ok(i as u32);
}
}
ctx.push_str_const(bytes, line)
}

pub(crate) fn add_regex(ctx: &mut OptCtx, re_cache: &mut RegexCache, pat: &[u8], line: u32) -> Result<u32, CompileError> {
let handle: RegexHandle = match re_cache.get_or_compile(pat, ctx.opts.enc, ctx.opts.posix_mode, false) { Ok(v) => v, Err(RegexError::Invalid(msg)) => return Err(CompileError { line, msg, safe: false }), Err(RegexError::TooDeep) => return Err(CompileError { line, msg: Str::lit("regular expression too deeply nested"), safe: false }), Err(RegexError::BudgetExceeded) => return Err(CompileError { line, msg: Str::lit("regular expression cache budget exceeded"), safe: false }), };
re_cache.pin(handle);
for i in 0..ctx.regex_handles.len() as u64 {
if ctx.regex_handles[i as usize] == handle {
return Ok(i as u32);
}
}
let idx: u32 = check_u32_limit(ctx.regex_handles.len() as u64, line, "regex table limit exceeded")?;
ctx.regex_handles.push(handle);
Ok(idx)
}

pub(crate) fn ensure_global(ctx: &mut OptCtx, name: &str, line: u32) -> Result<u32, CompileError> {
match ctx.global_map.lookup_str(name) {
Some(id) => Ok(id),
None => {
if ctx.fn_map.contains_str(name) {
return Err(CompileError { line, msg: Str::lit("cannot use function name as variable"), safe: false });
}
let id: u32 = check_u32_limit(ctx.global_names.len() as u64, line, "global variable limit exceeded")?;
ctx.global_names.push(rt::owned(&name));
let _ = ctx.global_map.put(rt::owned(&name), id);
ctx.global_kinds.push(SymKind::Unknown);
ctx.global_ty.push(AwkType { bits: AWK_TY_UNINIT });
ctx.global_arr_slot.push(OPT_U32_SENTINEL);
ctx.global_f_slot.push(OPT_U32_SENTINEL);
ctx.global_reads.push(0);
Ok(id)
},
}
}

pub(crate) fn alloc_internal_global(ctx: &mut OptCtx, prefix: &str, idx: u32, line: u32) -> Result<u32, CompileError> {
let id: u32 = check_u32_limit(ctx.global_names.len() as u64, line, "global variable limit exceeded")?;
let name: Str = rt::text(&[&prefix, &idx]);
ctx.global_names.push(name);
ctx.global_kinds.push(SymKind::Scalar);
ctx.global_ty.push(AwkType { bits: AWK_TY_INT });
ctx.global_arr_slot.push(OPT_U32_SENTINEL);
ctx.global_f_slot.push(OPT_U32_SENTINEL);
ctx.global_reads.push(0);
Ok(id)
}

pub(crate) fn push_arg_list(ctx: &mut OptCtx, regs: Vec<u32>, line: u32) -> Result<u32, CompileError> {
let idx: u32 = check_u32_limit(ctx.arg_lists.len() as u64, line, "argument list limit exceeded")?;
ctx.arg_lists.push(IrArgList { regs });
Ok(idx)
}

pub(crate) fn push_call_meta(ctx: &mut OptCtx, fn_idx: u32, args: Vec<IrCallArg>, has_ret: bool, line: u32) -> Result<u32, CompileError> {
let idx: u32 = check_u32_limit(ctx.call_metas.len() as u64, line, "call site limit exceeded")?;
ctx.call_metas.push(IrCallMeta { fn_idx, args, has_ret });
Ok(idx)
}

pub(crate) fn push_sub_meta(ctx: &mut OptCtx, m: IrSubMeta, line: u32) -> Result<u32, CompileError> {
let idx: u32 = check_u32_limit(ctx.sub_metas.len() as u64, line, "sub metadata limit exceeded")?;
ctx.sub_metas.push(m);
Ok(idx)
}

pub(crate) fn push_getline_meta(ctx: &mut OptCtx, m: IrGetlineMeta, line: u32) -> Result<u32, CompileError> {
let idx: u32 = check_u32_limit(ctx.getline_metas.len() as u64, line, "getline metadata limit exceeded")?;
ctx.getline_metas.push(m);
Ok(idx)
}

pub(crate) fn try_compile_fmt(ctx: &mut OptCtx, raw: &[u8]) -> Option<u32> {
let plan: FmtPlan = match fmt_compile(raw) { Ok(v) => v, Err(RuntimeError { .. }) => return None, };
if ctx.fmt_plans.len() as u64 >= OPT_MAX_WIDE_VAL {
return None;
}
let idx: u32 = ctx.fmt_plans.len() as u64 as u32;
ctx.fmt_plans.push(plan);
Some(idx)
}

/// Compiles and optimizes `ast` into a `CompiledProg`.
pub fn compile_and_optimize(ast: ProgramAst, re_cache: &mut RegexCache, opts: &CompileOpts) -> Result<CompiledProg, CompileError> {
let mut ctx: OptCtx = OptCtx::new(opts);
// Pass 1: Iterative AST -> IR lowering (plus any single-rule FN_MAIN_EXACT candidate).
pass1_lower(&ast, &mut ctx, re_cache)?;
pass1_lower_main_exact(&ast, &mut ctx, re_cache)?;
// Pass 2: Transitive call-graph SymKind + provenance (before inlining).
pass2_callgraph_and_kinds(&mut ctx)?;
// Pass 2b: Materialize evaluation-order snapshots for proven scalar bare call args.
pass2b_snapshot_scalar_args(&mut ctx);
// Pass 3: Small-function inlining.
pass3_inline(&mut ctx)?;
// Record-local promotion for FN_MAIN and FN_MAIN_EXACT write-before-read temp globals.
if ctx.funcs[FN_MAIN as u64 as usize].active {
promote_record_locals_func(&mut ctx, FN_MAIN as u64, FN_MAIN_EXACT as u64);
}
if ctx.funcs[FN_MAIN_EXACT as u64 as usize].active {
promote_record_locals_func(&mut ctx, FN_MAIN_EXACT as u64, FN_MAIN as u64);
}
// Pass 4: Const fold / algebraic norm / copy-prop / CSE / DCE.
pass4_fold_cse_dce(&mut ctx)?;
// Pass 5: Whole-program AwkType + EffectMask + field demand.
pass5_types_and_demand(&mut ctx);
// Pass 6: Pure-only LICM.
pass6_licm(&mut ctx);
// Pass 7: Sound prefilter (`may_skip` vs `guard_equivalent`).
let (may_skip, guard_eq) = pass7_prefilter(&ast, &mut ctx);
// Pass 8: Last-use string ownership, whole-program-dead sprintf fusion, PinV, NumLoopPlan.
pass8_all(&mut ctx)?;
// Pass 8d: Unbox proven-numeric scalar globals into `g_f` (`BANK_F`).
pass8d_unbox_globals(&mut ctx)?;
// Pass 9: `-safe` verifier + regalloc + 68-op 8 B Instr emission.
pass9_verify_safe(&ctx)?;
let mut prog: CompiledProg = CompiledProg::new();
let mut max_i: u32 = 0;
let mut max_f: u32 = 0;
let mut max_v: u32 = 0;
if ctx.funcs[FN_BEGIN as u64 as usize].active {
let (ep, xp, ni, nf, nv) = pass9_emit_func(&mut ctx, &mut prog, FN_BEGIN as u64)?;
if ni > max_i {
max_i = ni;
}
if nf > max_f {
max_f = nf;
}
if nv > max_v {
max_v = nv;
}
prog.begin_rule = Some(RuleEntry { entry_pc: ep, end_pc: xp, has_action: true, is_range: false });
}
if ctx.funcs[FN_MAIN as u64 as usize].active {
let (ep, xp, ni, nf, nv) = pass9_emit_func(&mut ctx, &mut prog, FN_MAIN as u64)?;
if ni > max_i {
max_i = ni;
}
if nf > max_f {
max_f = nf;
}
if nv > max_v {
max_v = nv;
}
prog.main_rule = Some(RuleEntry { entry_pc: ep, end_pc: xp, has_action: ctx.main_has_action, is_range: ctx.main_has_range });
}
if ctx.funcs[FN_MAIN_EXACT as u64 as usize].active && ctx.main_exact_used {
let (ep, xp, ni, nf, nv) = pass9_emit_func(&mut ctx, &mut prog, FN_MAIN_EXACT as u64)?;
if ni > max_i {
max_i = ni;
}
if nf > max_f {
max_f = nf;
}
if nv > max_v {
max_v = nv;
}
prog.main_exact_rule = Some(RuleEntry { entry_pc: ep, end_pc: xp, has_action: true, is_range: false });
}
if ctx.funcs[FN_END as u64 as usize].active {
let (ep, xp, ni, nf, nv) = pass9_emit_func(&mut ctx, &mut prog, FN_END as u64)?;
if ni > max_i {
max_i = ni;
}
if nf > max_f {
max_f = nf;
}
if nv > max_v {
max_v = nv;
}
prog.end_rule = Some(RuleEntry { entry_pc: ep, end_pc: xp, has_action: true, is_range: false });
}
for fi in FN_USER_BASE as u64..ctx.funcs.len() as u64 {
let (ep, xp, ni, nf, nv) = pass9_emit_func(&mut ctx, &mut prog, fi)?;
let fm: FnMeta = FnMeta { name: ctx.funcs[fi as usize].name.clone(), entry_pc: ep, end_pc: xp, n_i: ni, n_f: nf, n_v: nv, n_params: ctx.funcs[fi as usize].n_params, n_local_slots: ctx.funcs[fi as usize].local_names.len() as u64 as u32, effects: ctx.funcs[fi as usize].effects };
prog.funcs.push(fm);
}
prog.main_n_i = max_i;
prog.main_n_f = max_f;
prog.main_n_v = max_v;
prog.n_global_i = 0;
prog.n_global_f = ctx.n_global_f;
prog.n_global_v = ctx.global_names.len() as u64 as u32;
prog.n_global_arr = ctx.n_global_arr;
prog.global_names = ctx.global_names;
prog.global_arr_slot = ctx.global_arr_slot;
prog.global_f_slot = ctx.global_f_slot;
prog.fmt_plans = ctx.fmt_plans;
prog.regex_handles = ctx.regex_handles;
prog.num_loops = ctx.num_loops;
prog.may_skip = may_skip;
prog.guard_equivalent = guard_eq;
let main_fi: u64 = FN_MAIN as u64;
let end_fi: u64 = FN_END as u64;
prog.needs_nr_fnr = ctx.funcs[main_fi as usize].reads_nr_fnr || ctx.funcs[end_fi as usize].reads_nr_fnr;
prog.end_reads_rec = ctx.funcs[end_fi as usize].reads_rec;
prog.main_effects = ctx.funcs[main_fi as usize].effects;
prog.main_writes_specials = ctx.funcs[main_fi as usize].writes_specials;
prog.main_max_field = ctx.funcs[main_fi as usize].max_field;
let ld_spec_op: u8 = Op::LdSpec.bytecode_tag();
let subsep_tag: u16 = SpecialVar::Subsep.bytecode_tag() as u16;
for ci in 0..prog.code.len() as u64 {
let cins: Instr = prog.code[ci as usize];
if cins.op == ld_spec_op && cins.a == subsep_tag {
prog.default_subsep_const = intern_prog_s(&mut prog, b"\x1c")?;
break;
}
}
re_cache.const_count = re_cache.entries.len() as u64;
Ok(prog)
}
