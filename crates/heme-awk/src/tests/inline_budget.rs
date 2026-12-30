//! `apps/bawk2/inline_budget_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_array::*;
#[allow(unused_imports)]
use crate::tests_compound_assign::*;
#[allow(unused_imports)]
use crate::tests_eval_parity::*;
#[allow(unused_imports)]
use crate::tests_fmt::*;
#[allow(unused_imports)]
use crate::tests_num::*;
#[allow(unused_imports)]
use crate::tests_opt::*;
#[allow(unused_imports)]
use crate::tests_parser::*;
#[allow(unused_imports)]
use crate::tests_pinv::*;
#[allow(unused_imports)]
use crate::tests_prefilter_arr_len::*;
#[allow(unused_imports)]
use crate::tests_record::*;
#[allow(unused_imports)]
use crate::tests_regex_ere::*;
#[allow(unused_imports)]
use crate::tests_spine::*;
#[allow(unused_imports)]
use crate::tests_streams::*;
#[allow(unused_imports)]
use crate::tests_value_parity::*;
#[allow(unused_imports)]
use crate::tests_vm::*;

pub(crate) fn count_ir_calls(insts: &[IrInst]) -> u64 {
let mut c: u64 = 0;
for &ins in insts.iter() {
if matches!(ins.kind, IrKind::CallFn) {
c += 1;
}
}
c
}

pub(crate) fn make_two_call_ctx(suffix_ops: u64, callee_body_ops: u64) -> OptCtx {
let mut ctx: OptCtx = t_new_opt_ctx();
let caller: u64 = FN_BEGIN as u64;
ctx.funcs[caller as usize].active = true;
let cv: u32 = t_add_v(&mut ctx.funcs[caller as usize], AWK_TY_ANY);
ctx.funcs[caller as usize].n_labels = 1;
let mut callee: IrFunc = t_make_inline_callee(0, &[]);
callee.insts.push(mk_ir(IrKind::Label, 0, 0, 0, 0, 1));
callee.insts.push(mk_ir(IrKind::Nop, 0, 0, 0, 0, 1));
for _ in 0..callee_body_ops {
callee.insts.push(mk_ir(IrKind::ConstU, 0, 0, 0, 0, 1));
}
callee.insts.push(mk_ir(IrKind::Ret, 3, 0, 0, 0, 1));
ctx.funcs.push(callee);
ctx.fn_is_rec.push(false);
let mid0: u32 = t_push_call_meta(&mut ctx, 0, Vec::new());
let mid1: u32 = t_push_call_meta(&mut ctx, 0, Vec::new());
ctx.funcs[caller as usize].insts.push(mk_ir(IrKind::CallFn, 0, OPT_U32_SENTINEL, 0, mid0, 1));
ctx.funcs[caller as usize].insts.push(mk_ir(IrKind::CallFn, 0, OPT_U32_SENTINEL, 0, mid1, 1));
ctx.funcs[caller as usize].insts.push(mk_ir(IrKind::Label, 0, 0, 0, 0, 1));
ctx.funcs[caller as usize].insts.push(mk_ir(IrKind::Nop, 0, 0, 0, 0, 1));
for _ in 0..suffix_ops {
ctx.funcs[caller as usize].insts.push(mk_ir(IrKind::ConstU, 0, cv, 0, 0, 1));
}
ctx
}

#[test]
fn opt_pass3_inline_func_counts_unvisited_suffix_ops_against_opt_inline_caller_budget() {
rt::testing::check(|| {
let caller: u64 = FN_BEGIN as u64;
// Callee has 10 non-label ops (9 ConstU + trailing void Ret, which emits 0 ops when inlined
// with OPT_U32_SENTINEL dst, so each inline replaces 1 CallFn with 9 non-label ops).
// 2 calls + 1005 suffix = 1007: first fits (1007 + 10 <= 1024) -> 1015; second exceeds
// budget (1015 + 10 = 1025 > 1024) once the unvisited suffix stays counted.
let mut ctx_tight: OptCtx = make_two_call_ctx(OPT_INLINE_CALLER_BUDGET - 19, 9);
pass3_inline_func(&mut ctx_tight, caller)?;
assert_eq!(count_ir_calls(&ctx_tight.funcs[caller as usize].insts), 1);
assert_eq!(count_non_label_ops(&ctx_tight.funcs[caller as usize].insts), OPT_INLINE_CALLER_BUDGET - 9);
// One fewer suffix op (2 + 1004 = 1006 -> 1014; 1014 + 10 = 1024 <= 1024, ignoring
// Label/Nop): both calls inline, leaving 1022 non-label ops.
let mut ctx_fit: OptCtx = make_two_call_ctx(OPT_INLINE_CALLER_BUDGET - 20, 9);
pass3_inline_func(&mut ctx_fit, caller)?;
assert_eq!(count_ir_calls(&ctx_fit.funcs[caller as usize].insts), 0);
assert_eq!(count_non_label_ops(&ctx_fit.funcs[caller as usize].insts), OPT_INLINE_CALLER_BUDGET - 2);
Ok(())
});
}
