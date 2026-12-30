//! `apps/bawk2/opt_tests.blood`.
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
use crate::tests_inline_budget::*;
#[allow(unused_imports)]
use crate::tests_num::*;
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

pub(crate) fn t_bytes(s: &str) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len());
rt::push_bytes(&mut b, s.as_bytes());
b
}

pub(crate) fn t_opts() -> CompileOpts {
CompileOpts { safe_mode: false, posix_mode: false, enc: Encoding::Utf8, cli_vars: Vec::new() }
}

pub(crate) fn t_compile(ast: ProgramAst, opts: &CompileOpts) -> Result<CompiledProg, CompileError> {
let mut rc: RegexCache = RegexCache::new();
compile_and_optimize(ast, &mut rc, opts)
}

pub(crate) fn t_compile_fails_safe(ast: ProgramAst) -> bool {
let mut rc: RegexCache = RegexCache::new();
match 'try_1: {
let _ = match compile_and_optimize(ast, &mut rc, &CompileOpts { safe_mode: true, posix_mode: false, enc: Encoding::Utf8, cli_vars: Vec::new() }) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(false)
} { Ok(v) => v, Err(CompileError { safe, .. }) => safe, }
}

pub(crate) fn t_num(a: &mut ProgramAst, v: f64) -> ExprId {
a.push_expr(ExprNode::NumLit(v), 1, 1)
}

pub(crate) fn t_str(a: &mut ProgramAst, s: &str) -> ExprId {
a.push_expr(ExprNode::StrLit(t_bytes(s)), 1, 1)
}

pub(crate) fn t_re(a: &mut ProgramAst, s: &str) -> ExprId {
a.push_expr(ExprNode::RegexLit(t_bytes(s)), 1, 1)
}

pub(crate) fn t_var(a: &mut ProgramAst, name: &str) -> ExprId {
a.push_expr(ExprNode::Var(rt::owned(&name)), 1, 1)
}

pub(crate) fn t_fld(a: &mut ProgramAst, k: f64) -> ExprId {
let ke: ExprId = t_num(a, k);
a.push_expr(ExprNode::Field(ke), 1, 2)
}

pub(crate) fn t_print(a: &mut ProgramAst, args: Vec<ExprId>) -> StmtId {
a.push_stmt(StmtNode::Print { is_printf: false, args, redir: RedirKind::None, target: None }, 1)
}

pub(crate) fn t_count_op(prog: &CompiledProg, want: Op) -> u64 {
let tag: u8 = want.bytecode_tag();
let mut c: u64 = 0;
for i in 0..prog.code.len() as u64 {
if prog.code[i as usize].op == tag {
c += 1;
}
}
c
}

pub(crate) fn t_slice_eq(a: &[Instr], b: &[Instr]) -> bool {
if a.len() != b.len() {
return false;
}
for i in 0..a.len() as u64 {
if !(a[i as usize] == b[i as usize]) {
return false;
}
}
true
}

pub(crate) fn t_prog_main_eq(p1: &CompiledProg, p2: &CompiledProg) -> bool {
match p1.main_rule {
Some(r1) => match p2.main_rule {
Some(r2) => t_slice_eq(&(&p1.code)[r1.entry_pc as u64 as usize..r1.end_pc as u64 as usize], &(&p2.code)[r2.entry_pc as u64 as usize..r2.end_pc as u64 as usize]),
None => false,
},
None => matches!(p2.main_rule, None),
}
}

pub(crate) fn t_make_sum_loop_ast(neg_mul: bool) -> ProgramAst {
// BEGIN { K = 1000; s = 0; for (i = 0; i < K; i++) s += i * 3 (or i * (-3)) }
let mut a: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let vk: ExprId = t_var(&mut a, "K");
let n1000: ExprId = t_num(&mut a, 1000.0);
let set_k_e: ExprId = a.push_expr(ExprNode::Assign { op: AssignOp::Set, target: vk, rhs: n1000 }, 1, 16);
let set_k: StmtId = a.push_stmt(StmtNode::Expr(set_k_e), 1);
let vs0: ExprId = t_var(&mut a, "s");
let n0a: ExprId = t_num(&mut a, 0.0);
let set_s_e: ExprId = a.push_expr(ExprNode::Assign { op: AssignOp::Set, target: vs0, rhs: n0a }, 1, 16);
let set_s: StmtId = a.push_stmt(StmtNode::Expr(set_s_e), 1);
let vi0: ExprId = t_var(&mut a, "i");
let n0b: ExprId = t_num(&mut a, 0.0);
let init_e: ExprId = a.push_expr(ExprNode::Assign { op: AssignOp::Set, target: vi0, rhs: n0b }, 1, 16);
let init_s: StmtId = a.push_stmt(StmtNode::Expr(init_e), 1);
let vi1: ExprId = t_var(&mut a, "i");
let vk1: ExprId = t_var(&mut a, "K");
let cond_e: ExprId = a.push_expr(ExprNode::Rel { op: RelOp::Lt, lhs: vi1, rhs: vk1 }, 1, 10);
let vi2: ExprId = t_var(&mut a, "i");
let post_e: ExprId = a.push_expr(ExprNode::Incr { kind: IncrKind::PostInc, target: vi2 }, 1, 3);
let post_s: StmtId = a.push_stmt(StmtNode::Expr(post_e), 1);
let vi3: ExprId = t_var(&mut a, "i");
let n3: ExprId = t_num(&mut a, 3.0);
let factor: ExprId = if neg_mul {
a.push_expr(ExprNode::Unary { op: UnOp::Neg, expr: n3 }, 1, 6)
} else {
n3
};
let prod: ExprId = a.push_expr(ExprNode::Binary { op: BinOp::Mul, lhs: vi3, rhs: factor }, 1, 7);
let vs1: ExprId = t_var(&mut a, "s");
let add_e: ExprId = a.push_expr(ExprNode::Assign { op: AssignOp::Add, target: vs1, rhs: prod }, 1, 16);
let body_s: StmtId = a.push_stmt(StmtNode::Expr(add_e), 1);
let for_s: StmtId = a.push_stmt(StmtNode::For { init: Some(init_s), cond: Some(cond_e), post: Some(post_s), body: body_s }, 1);
let vs2: ExprId = t_var(&mut a, "s");
let pr: StmtId = t_print(&mut a, vec![vs2]);
let blk: StmtId = a.push_stmt(StmtNode::Block(vec![set_k, set_s, for_s, pr]), 1);
a.begins.push(blk);
a
}

#[test]
fn opt_if_1_and_if_0_constant_fold() {
rt::testing::check(|| {
let mut a1: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let c1: ExprId = t_num(&mut a1, 1.0);
let n42a: ExprId = t_num(&mut a1, 42.0);
let p1: StmtId = t_print(&mut a1, vec![n42a]);
let if1: StmtId = a1.push_stmt(StmtNode::If { cond: c1, then_s: p1, else_s: None }, 1);
let re1: ExprId = t_re(&mut a1, "ERR");
a1.rules.push(RuleAst { pat: RulePattern::Single(re1), action: Some(if1), line: 1 });
let mut a2: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let n42b: ExprId = t_num(&mut a2, 42.0);
let p2: StmtId = t_print(&mut a2, vec![n42b]);
let re2: ExprId = t_re(&mut a2, "ERR");
a2.rules.push(RuleAst { pat: RulePattern::Single(re2), action: Some(p2), line: 1 });
let prog1: CompiledProg = t_compile(a1, &t_opts())?;
let prog2: CompiledProg = t_compile(a2, &t_opts())?;
assert!(t_prog_main_eq(&prog1, &prog2));
assert!(prog1.guard_equivalent);
Ok(())
});
}

#[test]
fn opt_prefilter_index_match_side_effect_and_eq() {
rt::testing::check(|| {
// 1. index($0, "ERR") -> ReqLit("ERR") & guard_equivalent
let mut a_idx: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let f0: ExprId = t_fld(&mut a_idx, 0.0);
let err: ExprId = t_str(&mut a_idx, "ERR");
let idx_e: ExprId = a_idx.push_expr(ExprNode::Builtin { func: BuiltinFn::Index, args: vec![f0, err] }, 1, 1);
a_idx.rules.push(RuleAst { pat: RulePattern::Single(idx_e), action: None, line: 1 });
let p_idx: CompiledProg = t_compile(a_idx, &t_opts())?;
assert!(p_idx.guard_equivalent);
assert!(matches!(p_idx.main_exact_rule, Some(_)));
match &p_idx.may_skip {
Prefilter::ReqLit { needle, exact } => {
assert!(needle == b"ERR");
assert!(*exact);
},
_ => { assert!(false); },
}
// 2. match($0, /ERR/) -> Prefilter.Any (unconditionally impure: writes RSTART/RLENGTH)
let mut a_m: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let mf0: ExprId = t_fld(&mut a_m, 0.0);
let mre: ExprId = t_re(&mut a_m, "ERR");
let me: ExprId = a_m.push_expr(ExprNode::Builtin { func: BuiltinFn::Match, args: vec![mf0, mre] }, 1, 1);
a_m.rules.push(RuleAst { pat: RulePattern::Single(me), action: None, line: 1 });
let p_m: CompiledProg = t_compile(a_m, &t_opts())?;
assert!(matches!(p_m.may_skip, Prefilter::Any));
assert!(!p_m.guard_equivalent);
// 3. side_effect() && /ERR/ -> Prefilter.Any
let mut a_se: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let g: ExprId = t_var(&mut a_se, "g");
let inc: ExprId = a_se.push_expr(ExprNode::Incr { kind: IncrKind::PreInc, target: g }, 1, 4);
let ret: StmtId = a_se.push_stmt(StmtNode::Return(Some(inc)), 1);
a_se.funcs.push(FnAst { name: Str::lit("side_effect"), params: Vec::new(), body: ret, line: 1 });
let call: ExprId = a_se.push_expr(ExprNode::Call { name: Str::lit("side_effect"), args: Vec::new() }, 1, 1);
let sre: ExprId = t_re(&mut a_se, "ERR");
let and_e: ExprId = a_se.push_expr(ExprNode::Binary { op: BinOp::And, lhs: call, rhs: sre }, 1, 13);
a_se.rules.push(RuleAst { pat: RulePattern::Single(and_e), action: None, line: 1 });
let p_se: CompiledProg = t_compile(a_se, &t_opts())?;
assert!(matches!(p_se.may_skip, Prefilter::Any));
assert!(!p_se.guard_equivalent);
// 4. $0 == "ERR" -> may_skip = ReqLit("ERR"), guard_equivalent = false
let mut a_eq: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let ef0: ExprId = t_fld(&mut a_eq, 0.0);
let eerr: ExprId = t_str(&mut a_eq, "ERR");
let eq_e: ExprId = a_eq.push_expr(ExprNode::Rel { op: RelOp::Eq, lhs: ef0, rhs: eerr }, 1, 10);
a_eq.rules.push(RuleAst { pat: RulePattern::Single(eq_e), action: None, line: 1 });
let p_eq: CompiledProg = t_compile(a_eq, &t_opts())?;
assert!(!p_eq.guard_equivalent);
match &p_eq.may_skip {
Prefilter::ReqLit { needle, exact } => {
assert!(needle == b"ERR");
assert!(!*exact);
Ok(())
},
_ => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn opt_small_function_inlining_eliminates_callfn() {
rt::testing::check(|| {
let mut a: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let vx: ExprId = t_var(&mut a, "x");
let n2: ExprId = t_num(&mut a, 2.0);
let mul: ExprId = a.push_expr(ExprNode::Binary { op: BinOp::Mul, lhs: vx, rhs: n2 }, 1, 7);
let ret: StmtId = a.push_stmt(StmtNode::Return(Some(mul)), 1);
a.funcs.push(FnAst { name: Str::lit("f"), params: vec![ParamMeta { name: Str::lit("x"), kind: SymKind::Unknown, is_unused: false }], body: ret, line: 1 });
let f3: ExprId = t_fld(&mut a, 3.0);
let call: ExprId = a.push_expr(ExprNode::Call { name: Str::lit("f"), args: vec![f3] }, 2, 1);
let pr: StmtId = t_print(&mut a, vec![call]);
a.rules.push(RuleAst { pat: RulePattern::Always, action: Some(pr), line: 2 });
let prog: CompiledProg = t_compile(a, &t_opts())?;
assert_eq!(prog.call_sites.len() as u64, 0);
let mr: RuleEntry = match prog.main_rule {
Some(r) => r,
None => {
assert!(false);
RuleEntry { entry_pc: 0, end_pc: 0, has_action: false, is_range: false }
},
};
let mut calls_in_main: u64 = 0;
for pc in mr.entry_pc as u64..mr.end_pc as u64 {
if prog.code[pc as usize].op == Op::CallFn.bytecode_tag() {
calls_in_main += 1;
}
}
assert_eq!(calls_in_main, 0);
Ok(())
});
}

#[test]
fn opt_nf_i_normalizes_to_i_nf() {
rt::testing::check(|| {
let mut a1: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let nf1: ExprId = t_var(&mut a1, "NF");
let i1: ExprId = t_var(&mut a1, "i");
let ge: ExprId = a1.push_expr(ExprNode::Rel { op: RelOp::Ge, lhs: nf1, rhs: i1 }, 1, 10);
let pr1: StmtId = t_print(&mut a1, vec![ge]);
a1.rules.push(RuleAst { pat: RulePattern::Always, action: Some(pr1), line: 1 });
let mut a2: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let i2: ExprId = t_var(&mut a2, "i");
let nf2: ExprId = t_var(&mut a2, "NF");
let le: ExprId = a2.push_expr(ExprNode::Rel { op: RelOp::Le, lhs: i2, rhs: nf2 }, 1, 10);
let pr2: StmtId = t_print(&mut a2, vec![le]);
a2.rules.push(RuleAst { pat: RulePattern::Always, action: Some(pr2), line: 1 });
let p1: CompiledProg = t_compile(a1, &t_opts())?;
let p2: CompiledProg = t_compile(a2, &t_opts())?;
// Both must emit Le (`RelOp.Le`), never Ge.
let mut found_le: bool = false;
for pc in 0..p1.code.len() as u64 {
if p1.code[pc as usize].op == Op::CmpV.bytecode_tag() || p1.code[pc as usize].op == Op::CmpF.bytecode_tag() || p1.code[pc as usize].op == Op::CmpI.bytecode_tag() {
assert_eq!((p1.code[pc as usize].flags & 0x3f), RelOp::Le.bytecode_tag());
found_le = true;
}
}
assert!(found_le);
assert_eq!(p1.code.len() as u64, p2.code.len() as u64);
Ok(())
});
}

#[test]
fn opt_s_s_x_identical_to_s_x() {
rt::testing::check(|| {
let mut a1: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let s1a: ExprId = t_var(&mut a1, "s");
let s1b: ExprId = t_var(&mut a1, "s");
let x1: ExprId = t_var(&mut a1, "x");
let add1: ExprId = a1.push_expr(ExprNode::Binary { op: BinOp::Add, lhs: s1b, rhs: x1 }, 1, 8);
let asg1: ExprId = a1.push_expr(ExprNode::Assign { op: AssignOp::Set, target: s1a, rhs: add1 }, 1, 16);
let st1: StmtId = a1.push_stmt(StmtNode::Expr(asg1), 1);
let sv1: ExprId = t_var(&mut a1, "s");
let pr1: StmtId = t_print(&mut a1, vec![sv1]);
let b1: StmtId = a1.push_stmt(StmtNode::Block(vec![st1, pr1]), 1);
a1.rules.push(RuleAst { pat: RulePattern::Always, action: Some(b1), line: 1 });
let mut a2: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let s2: ExprId = t_var(&mut a2, "s");
let x2: ExprId = t_var(&mut a2, "x");
let asg2: ExprId = a2.push_expr(ExprNode::Assign { op: AssignOp::Add, target: s2, rhs: x2 }, 1, 16);
let st2: StmtId = a2.push_stmt(StmtNode::Expr(asg2), 1);
let sv2: ExprId = t_var(&mut a2, "s");
let pr2: StmtId = t_print(&mut a2, vec![sv2]);
let b2: StmtId = a2.push_stmt(StmtNode::Block(vec![st2, pr2]), 1);
a2.rules.push(RuleAst { pat: RulePattern::Always, action: Some(b2), line: 1 });
let p1: CompiledProg = t_compile(a1, &t_opts())?;
let p2: CompiledProg = t_compile(a2, &t_opts())?;
assert!(t_prog_main_eq(&p1, &p2));
Ok(())
});
}

#[test]
fn opt_safe_ir_verifier_rejects_system_print_redir_and_file_pipe_getline() {
rt::testing::check(|| {
// 1. int(system("id"))
let mut a1: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let id_s: ExprId = t_str(&mut a1, "id");
let sys: ExprId = a1.push_expr(ExprNode::Builtin { func: BuiltinFn::System, args: vec![id_s] }, 1, 1);
let ie: ExprId = a1.push_expr(ExprNode::Builtin { func: BuiltinFn::Int, args: vec![sys] }, 1, 1);
let bs1: StmtId = a1.push_stmt(StmtNode::Expr(ie), 1);
a1.begins.push(bs1);
assert!(t_compile_fails_safe(a1));
// 2. print 1 > "out"
let mut a2: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let n1: ExprId = t_num(&mut a2, 1.0);
let tgt: ExprId = t_str(&mut a2, "out");
let bs2: StmtId = a2.push_stmt(StmtNode::Print { is_printf: false, args: vec![n1], redir: RedirKind::Trunc, target: Some(tgt) }, 1);
a2.begins.push(bs2);
assert!(t_compile_fails_safe(a2));
// 3. "cmd" | getline
let mut a3: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let cmd: ExprId = t_str(&mut a3, "cmd");
let gl: ExprId = a3.push_expr(ExprNode::Getline { target: None, source: Some(cmd), is_pipe: true }, 1, 1);
let bs3: StmtId = a3.push_stmt(StmtNode::Expr(gl), 1);
a3.begins.push(bs3);
assert!(t_compile_fails_safe(a3));
Ok(())
});
}

#[test]
fn opt_numloopplan_for_s_i_3_and_s_i_3_with_deoptpoint() {
rt::testing::check(|| {
let p_pos: CompiledProg = t_compile(t_make_sum_loop_ast(false), &t_opts())?;
assert_eq!(p_pos.num_loops.len() as u64, 1);
assert_eq!(t_count_op(&p_pos, Op::EnterNumLoop), 1);
assert!(!p_pos.num_loops[0].deopt_entries.is_empty());
// Verify every DeoptPoint targets a real f64 mirror instruction in prog.code and is sorted by loop_pc.
for i in 0..p_pos.num_loops[0].deopt_entries.len() as u64 {
let dp: DeoptPoint = p_pos.num_loops[0].deopt_entries[i as usize];
assert!((dp.target_main_pc as u64) < p_pos.code.len() as u64);
assert!(dp.live_map_len > 0);
if i > 0 {
assert!(dp.loop_pc > p_pos.num_loops[0].deopt_entries[(i - 1) as usize].loop_pc);
}
}
let p_neg: CompiledProg = t_compile(t_make_sum_loop_ast(true), &t_opts())?;
assert_eq!(p_neg.num_loops.len() as u64, 1);
assert_eq!(t_count_op(&p_neg, Op::EnterNumLoop), 1);
assert!(!p_neg.num_loops[0].deopt_entries.is_empty());
// Confirm unary `-3` folded into f_consts (-3.0) with no separate NegF inside the plan (MulI used).
let mut has_neg3: bool = false;
for i in 0..p_neg.f_consts.len() as u64 {
if p_neg.f_consts[i as usize] == -3.0 {
has_neg3 = true;
}
}
assert!(has_neg3);
// Zero Gauss fold: the loop still exists with a backward jump in the NumLoopPlan!
let mut has_backjmp: bool = false;
for pc in 0..p_neg.num_loops[0].code.len() as u64 {
let ins: Instr = p_neg.num_loops[0].code[pc as usize];
if ins.op == NumOp::Jmp.bytecode_tag() || ins.op == NumOp::JmpTrue.bytecode_tag() || ins.op == NumOp::JmpFalse.bytecode_tag() {
let tgt: i32 = decode_jump_target(ins.a, ins.b);
if (tgt as u64) < pc {
has_backjmp = true;
}
} else if ins.op == NumOp::CmpJmpI.bytecode_tag() || ins.op == NumOp::CmpJmpF.bytecode_tag() {
if (ins.dst as u64) < pc {
has_backjmp = true;
}
}
}
assert!(has_backjmp);
Ok(())
});
}

#[test]
fn opt_prefilter_comparisons_and_or_caps_range_rule_and_earlier_0_mutation() {
rt::testing::check(|| {
// index($0, "ERR") > 0 -> ReqLit("ERR"), guard_equivalent = true
let mut a1: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let f0: ExprId = t_fld(&mut a1, 0.0);
let s: ExprId = t_str(&mut a1, "ERR");
let ix: ExprId = a1.push_expr(ExprNode::Builtin { func: BuiltinFn::Index, args: vec![f0, s] }, 1, 1);
let z: ExprId = t_num(&mut a1, 0.0);
let gt: ExprId = a1.push_expr(ExprNode::Rel { op: RelOp::Gt, lhs: ix, rhs: z }, 1, 10);
a1.rules.push(RuleAst { pat: RulePattern::Single(gt), action: None, line: 1 });
let p1: CompiledProg = t_compile(a1, &t_opts())?;
assert!(p1.guard_equivalent);
match &p1.may_skip {
Prefilter::ReqLit { needle, exact } => {
assert!(needle == b"ERR");
assert!(*exact);
},
_ => { assert!(false); },
}
// index($0, "ERR") && side_effect() -> ReqLit("ERR"), guard_equivalent = false
let mut a2: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let gv: ExprId = t_var(&mut a2, "g");
let inc: ExprId = a2.push_expr(ExprNode::Incr { kind: IncrKind::PreInc, target: gv }, 1, 4);
let ret: StmtId = a2.push_stmt(StmtNode::Return(Some(inc)), 1);
a2.funcs.push(FnAst { name: Str::lit("se"), params: Vec::new(), body: ret, line: 1 });
let f02: ExprId = t_fld(&mut a2, 0.0);
let s2: ExprId = t_str(&mut a2, "ERR");
let ix2: ExprId = a2.push_expr(ExprNode::Builtin { func: BuiltinFn::Index, args: vec![f02, s2] }, 1, 1);
let c2: ExprId = a2.push_expr(ExprNode::Call { name: Str::lit("se"), args: Vec::new() }, 1, 1);
let and2: ExprId = a2.push_expr(ExprNode::Binary { op: BinOp::And, lhs: ix2, rhs: c2 }, 1, 13);
a2.rules.push(RuleAst { pat: RulePattern::Single(and2), action: None, line: 1 });
let p2: CompiledProg = t_compile(a2, &t_opts())?;
assert!(!p2.guard_equivalent);
match &p2.may_skip {
Prefilter::ReqLit { needle, exact } => {
assert!(needle == b"ERR");
assert!(*exact);
},
_ => { assert!(false); },
}
// Range rule disables prefilter
let mut a3: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let r_st: ExprId = t_re(&mut a3, "START");
let r_en: ExprId = t_re(&mut a3, "END");
a3.rules.push(RuleAst { pat: RulePattern::Range { start: r_st, end: r_en }, action: None, line: 1 });
let p3: CompiledProg = t_compile(a3, &t_opts())?;
assert!(matches!(p3.may_skip, Prefilter::Any));
assert!(!p3.guard_equivalent);
// Earlier rule mutating $0 disables prefilter
let mut a4: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let r_a: ExprId = t_re(&mut a4, "AAA");
let t0: ExprId = t_fld(&mut a4, 0.0);
let nv: ExprId = t_str(&mut a4, "BBB");
let mut_e: ExprId = a4.push_expr(ExprNode::Assign { op: AssignOp::Set, target: t0, rhs: nv }, 1, 16);
let mut_s: StmtId = a4.push_stmt(StmtNode::Expr(mut_e), 1);
a4.rules.push(RuleAst { pat: RulePattern::Single(r_a), action: Some(mut_s), line: 1 });
let r_b: ExprId = t_re(&mut a4, "BBB");
a4.rules.push(RuleAst { pat: RulePattern::Single(r_b), action: None, line: 2 });
let p4: CompiledProg = t_compile(a4, &t_opts())?;
assert!(matches!(p4.may_skip, Prefilter::Any));
// Nested subexpressions, record-clobbering special writes, for-in targets, and impure `if`
// guards in an earlier rule also disable multi-rule prefiltering.
let mut_cases: [Str; 9] = [Str::lit("/AAA/ { x = $($0 = \"BBB\") } /BBB/"), Str::lit("/AAA/ { a[$0 = \"BBB\"] = 1 } /BBB/"), Str::lit("/AAA/ { a[$0 = \"BBB\"]++ } /BBB/"), Str::lit("/AAA/ { NF++ } /BBB/"), Str::lit("/AAA/ { sub(/a/, \"b\", FS) } /BBB/"), Str::lit("/AAA/ { gsub(/a/, \"b\", RS) } /BBB/"), Str::lit("/AAA/ { CONVFMT = \"%.2f\" } /BBB/"), Str::lit("/AAA/ { for (OFS in a) {} } /BBB/"), Str::lit("{ if (/AAA/ && ($0 = \"BBB\")) print } /BBB/")];
for src in mut_cases.iter() {
let pm = t_parse_compile(src, &t_opts())?;
assert!(matches!(pm.may_skip, Prefilter::Any));
}
let p_clean = t_parse_compile("/AAA/ { x = $(1); a[x] = 1; a[x]++; x++; sub(/a/, \"b\", x); ORS = \"x\"; for (k in a) {} } /BBB/", &t_opts())?;
assert!(matches!(p_clean.may_skip, Prefilter::AnyOf { .. }));
// A || B -> AnyOf, and >16 ORs collapse to Any
let mut a5: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let mut acc: ExprId = t_re(&mut a5, "K0");
for k in 1u64..20 {
let rk: ExprId = t_re(&mut a5, &rt::text(&[&"K", &k]));
acc = a5.push_expr(ExprNode::Binary { op: BinOp::Or, lhs: acc, rhs: rk }, 1, 14);
}
a5.rules.push(RuleAst { pat: RulePattern::Single(acc), action: None, line: 1 });
let p5: CompiledProg = t_compile(a5, &t_opts())?;
assert!(matches!(p5.may_skip, Prefilter::Any));
Ok(())
});
}

#[test]
fn opt_dead_sprintf_fusion_respects_whole_program_liveness() {
rt::testing::check(|| {
// Dead global `s`: BEGIN { s = sprintf("%d", 7); print s } -> fused PrintFmt (flags & 0x10 != 0)
let mut a1: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let fmt1: ExprId = t_str(&mut a1, "%d");
let n7: ExprId = t_num(&mut a1, 7.0);
let sp1: ExprId = a1.push_expr(ExprNode::Builtin { func: BuiltinFn::Sprintf, args: vec![fmt1, n7] }, 1, 1);
let vs1: ExprId = t_var(&mut a1, "s");
let asg1: ExprId = a1.push_expr(ExprNode::Assign { op: AssignOp::Set, target: vs1, rhs: sp1 }, 1, 16);
let st1: StmtId = a1.push_stmt(StmtNode::Expr(asg1), 1);
let vs1b: ExprId = t_var(&mut a1, "s");
let pr1: StmtId = t_print(&mut a1, vec![vs1b]);
let blk1: StmtId = a1.push_stmt(StmtNode::Block(vec![st1, pr1]), 1);
a1.begins.push(blk1);
let p1: CompiledProg = t_compile(a1, &t_opts())?;
assert_eq!(t_count_op(&p1, Op::PrintFmt), 1);
assert_eq!(t_count_op(&p1, Op::CallBuiltin), 0);
// Live global `s` read in END: NOT fused!
let mut a2: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let fmt2: ExprId = t_str(&mut a2, "%d");
let n7b: ExprId = t_num(&mut a2, 7.0);
let sp2: ExprId = a2.push_expr(ExprNode::Builtin { func: BuiltinFn::Sprintf, args: vec![fmt2, n7b] }, 1, 1);
let vs2: ExprId = t_var(&mut a2, "s");
let asg2: ExprId = a2.push_expr(ExprNode::Assign { op: AssignOp::Set, target: vs2, rhs: sp2 }, 1, 16);
let st2: StmtId = a2.push_stmt(StmtNode::Expr(asg2), 1);
let vs2b: ExprId = t_var(&mut a2, "s");
let pr2: StmtId = t_print(&mut a2, vec![vs2b]);
let blk2: StmtId = a2.push_stmt(StmtNode::Block(vec![st2, pr2]), 1);
a2.begins.push(blk2);
let vs2c: ExprId = t_var(&mut a2, "s");
let end_pr: StmtId = t_print(&mut a2, vec![vs2c]);
a2.ends.push(end_pr);
let p2: CompiledProg = t_compile(a2, &t_opts())?;
assert_eq!(t_count_op(&p2, Op::PrintFmt), 0);
assert_eq!(t_count_op(&p2, Op::CallBuiltin), 1);
Ok(())
});
}

#[test]
fn opt_preserve_0_0_trapping_div0_array_vivification_and_symkind() {
rt::testing::check(|| {
// Unary -0 preserves negative zero bits; 1 / 0 is not deleted by DCE; a[1] is not deleted by DCE.
let mut a: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let z: ExprId = t_num(&mut a, 0.0);
let nz: ExprId = a.push_expr(ExprNode::Unary { op: UnOp::Neg, expr: z }, 1, 6);
let p_nz: StmtId = t_print(&mut a, vec![nz]);
let n1: ExprId = t_num(&mut a, 1.0);
let n0: ExprId = t_num(&mut a, 0.0);
let div0: ExprId = a.push_expr(ExprNode::Binary { op: BinOp::Div, lhs: n1, rhs: n0 }, 1, 7);
let s_div: StmtId = a.push_stmt(StmtNode::Expr(div0), 1);
let k1: ExprId = t_num(&mut a, 1.0);
let viv: ExprId = a.push_expr(ExprNode::Index { arr_name: Str::lit("arr"), keys: vec![k1] }, 1, 1);
let s_viv: StmtId = a.push_stmt(StmtNode::Expr(viv), 1);
let blk: StmtId = a.push_stmt(StmtNode::Block(vec![p_nz, s_div, s_viv]), 1);
a.begins.push(blk);
let p: CompiledProg = t_compile(a, &t_opts())?;
let mut has_nz: bool = false;
for i in 0..p.f_consts.len() as u64 {
if p.f_consts[i as usize].to_bits() == (1u64 << 63) {
has_nz = true;
}
}
assert!(has_nz);
assert_eq!(t_count_op(&p, Op::DivModF), 1);
assert_eq!(t_count_op(&p, Op::ArrLd), 1);
// length(u) before u[1] = 42 does not commit u's kind -> compiles cleanly!
let mut a2: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let vu: ExprId = t_var(&mut a2, "u");
let lu: ExprId = a2.push_expr(ExprNode::Builtin { func: BuiltinFn::Length, args: vec![vu] }, 1, 1);
let pl: StmtId = t_print(&mut a2, vec![lu]);
let uk: ExprId = t_num(&mut a2, 1.0);
let ui: ExprId = a2.push_expr(ExprNode::Index { arr_name: Str::lit("u"), keys: vec![uk] }, 1, 1);
let v42: ExprId = t_num(&mut a2, 42.0);
let ua: ExprId = a2.push_expr(ExprNode::Assign { op: AssignOp::Set, target: ui, rhs: v42 }, 1, 16);
let us: StmtId = a2.push_stmt(StmtNode::Expr(ua), 1);
let blk2: StmtId = a2.push_stmt(StmtNode::Block(vec![pl, us]), 1);
a2.begins.push(blk2);
let p2: CompiledProg = t_compile(a2, &t_opts())?;
assert_eq!(p2.n_global_arr, 1);
// Cross-call scalar vs array conflict is rejected!
let mut a3: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let pk: ExprId = t_num(&mut a3, 1.0);
let pi: ExprId = a3.push_expr(ExprNode::Index { arr_name: Str::lit("p"), keys: vec![pk] }, 1, 1);
let ps: StmtId = a3.push_stmt(StmtNode::Expr(pi), 1);
a3.funcs.push(FnAst { name: Str::lit("takes_arr"), params: vec![ParamMeta { name: Str::lit("p"), kind: SymKind::Unknown, is_unused: false }], body: ps, line: 1 });
let sc: ExprId = t_num(&mut a3, 99.0);
let bad_call: ExprId = a3.push_expr(ExprNode::Call { name: Str::lit("takes_arr"), args: vec![sc] }, 2, 1);
let bs: StmtId = a3.push_stmt(StmtNode::Expr(bad_call), 2);
a3.begins.push(bs);
let mut rc3: RegexCache = RegexCache::new();
let failed: bool = match 'try_12: {
let _ = match compile_and_optimize(a3, &mut rc3, &t_opts()) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(false)
} { Ok(v) => v, Err(CompileError { .. }) => true, };
assert!(failed);
Ok(())
});
}

#[test]
fn opt_10k_deep_nested_expression_lowers_iteratively_without_stack_overflow() {
rt::testing::check(|| {
let mut a: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let mut cur: ExprId = t_num(&mut a, 1.0);
for _ in 0u64..10_000 {
let one: ExprId = t_num(&mut a, 1.0);
cur = a.push_expr(ExprNode::Binary { op: BinOp::Add, lhs: cur, rhs: one }, 1, 8);
}
let pr: StmtId = t_print(&mut a, vec![cur]);
a.begins.push(pr);
let p: CompiledProg = t_compile(a, &t_opts())?;
assert!(matches!(p.begin_rule, Some(_)));
Ok(())
});
}

#[test]
fn opt_f64_default_numloopplan_for_division_loop_and_pinv_before_field_store() {
rt::testing::check(|| {
// Division loop defaults to f64 plan (no i64 deopt entries).
let mut a: ProgramAst = ProgramAst::new(false, Encoding::Utf8);
let vs: ExprId = t_var(&mut a, "s");
let n0: ExprId = t_num(&mut a, 0.0);
let sse: ExprId = a.push_expr(ExprNode::Assign { op: AssignOp::Set, target: vs, rhs: n0 }, 1, 16);
let ss: StmtId = a.push_stmt(StmtNode::Expr(sse), 1);
let vi0: ExprId = t_var(&mut a, "i");
let n1: ExprId = t_num(&mut a, 1.0);
let sie: ExprId = a.push_expr(ExprNode::Assign { op: AssignOp::Set, target: vi0, rhs: n1 }, 1, 16);
let si: StmtId = a.push_stmt(StmtNode::Expr(sie), 1);
let vi1: ExprId = t_var(&mut a, "i");
let n10: ExprId = t_num(&mut a, 10.0);
let cond: ExprId = a.push_expr(ExprNode::Rel { op: RelOp::Le, lhs: vi1, rhs: n10 }, 1, 10);
let vi2: ExprId = t_var(&mut a, "i");
let poste: ExprId = a.push_expr(ExprNode::Incr { kind: IncrKind::PostInc, target: vi2 }, 1, 3);
let post: StmtId = a.push_stmt(StmtNode::Expr(poste), 1);
let n1b: ExprId = t_num(&mut a, 1.0);
let vi3: ExprId = t_var(&mut a, "i");
let dv: ExprId = a.push_expr(ExprNode::Binary { op: BinOp::Div, lhs: n1b, rhs: vi3 }, 1, 7);
let vs2: ExprId = t_var(&mut a, "s");
let bodye: ExprId = a.push_expr(ExprNode::Assign { op: AssignOp::Add, target: vs2, rhs: dv }, 1, 16);
let body: StmtId = a.push_stmt(StmtNode::Expr(bodye), 1);
let fs: StmtId = a.push_stmt(StmtNode::For { init: Some(si), cond: Some(cond), post: Some(post), body }, 1);
let vs3: ExprId = t_var(&mut a, "s");
let pr: StmtId = t_print(&mut a, vec![vs3]);
let blk: StmtId = a.push_stmt(StmtNode::Block(vec![ss, fs, pr]), 1);
a.begins.push(blk);
let p: CompiledProg = t_compile(a, &t_opts())?;
assert_eq!(p.num_loops.len() as u64, 1);
assert_eq!(p.num_loops[0].deopt_entries.len() as u64, 0);
assert!(p.num_loops[0].n_f > 0);
Ok(())
});
}

pub(crate) fn t_parse_compile(src: &str, opts: &CompileOpts) -> Result<CompiledProg, CompileError> {
let ast: ProgramAst = match parse_program_safe(t_bytes(src), opts.posix_mode, opts.enc, opts.safe_mode) { Ok(v) => v, Err(ParseError { msg, .. }) => return Err(CompileError { line: 0, msg, safe: false }), };
t_compile(ast, opts)
}

pub(crate) fn t_parse_compile_fails(src: &str) -> bool {
match 'try_14: {
let _ = match t_parse_compile(src, &t_opts()) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(false)
} { Ok(v) => v, Err(CompileError { .. }) => true, }
}

#[test]
fn opt_p1_regressions_pf_meet_exact_cmpfieldnum_end_demand_forin_array_numloop_guards() {
rt::testing::check(|| {
// pf_meet must never keep exact=true when either operand is Any or dropped.
let p_a: CompiledProg = t_parse_compile("/foo/ && NR == 1 { print }", &t_opts())?;
assert!(!p_a.guard_equivalent && matches!(p_a.main_exact_rule, None));
assert!(matches!(p_a.may_skip, Prefilter::ReqLit { exact: false, .. }));
let p_b: CompiledProg = t_parse_compile("NR == 1 && /foo/ { print }", &t_opts())?;
assert!(!p_b.guard_equivalent && matches!(p_b.main_exact_rule, None));
assert!(matches!(p_b.may_skip, Prefilter::ReqLit { exact: false, .. }));
let p_c: CompiledProg = t_parse_compile("/foo/ && /bar|baz/ { print }", &t_opts())?;
assert!(!p_c.guard_equivalent && matches!(p_c.main_exact_rule, None));
assert!(matches!(p_c.may_skip, Prefilter::ReqLit { exact: false, .. }));
let p_d: CompiledProg = t_parse_compile("/bar|baz/ && /foo/ { print }", &t_opts())?;
assert!(!p_d.guard_equivalent && matches!(p_d.main_exact_rule, None));
assert!(matches!(p_d.may_skip, Prefilter::AnyOf { exact: false, .. }));
let p_e: CompiledProg = t_parse_compile("/a/ && /b/ && /c/ && /d/ && /e/ && /f/ && /g/ && /h/ && /i/ { print }", &t_opts())?;
assert!(!p_e.guard_equivalent && matches!(p_e.main_exact_rule, None));
// Initialized numeric loop still extracts; local-var loop and F2I do not.
let p_ok: CompiledProg = t_parse_compile("BEGIN { s = 0; for (i = 0; i < 100; i++) s += i; print s }", &t_opts())?;
assert_eq!(p_ok.num_loops.len() as u64, 1);
let p_uninit: CompiledProg = t_parse_compile("BEGIN { for (i = 0; i < 100; i++) s += i; print s }", &t_opts())?;
assert_eq!(p_uninit.num_loops.len() as u64, 1);
let p_loc: CompiledProg = t_parse_compile("function f(a,   i) { for (i = 0; i < 0; i++) a = 1; return a } BEGIN { print f(\"hi\") }", &t_opts())?;
assert_eq!(p_loc.num_loops.len() as u64, 0);
// cli_vars and getline/sub targets keep globals out of pure-numeric NumLoopPlan.
let cli_opts: CompileOpts = CompileOpts { safe_mode: false, posix_mode: false, enc: Encoding::Utf8, cli_vars: vec![Str::lit("x")] };
let p_cli: CompiledProg = t_parse_compile("BEGIN { n = 0; if (ARGC > 99) n = 1; for (i = 0; i < n; i++) x = 1; print x }", &cli_opts)?;
assert_eq!(p_cli.num_loops.len() as u64, 0);
let p_sub_g: CompiledProg = t_parse_compile("BEGIN { x = 1; sub(/1/, \"a\", x); n = 0; if (ARGC > 99) n = 1; for (i = 0; i < n; i++) x = 2; print x }", &t_opts())?;
assert_eq!(p_sub_g.num_loops.len() as u64, 0);
// CmpFieldNum sets end_reads_rec for both constant and dynamic field indices.
let p_end1: CompiledProg = t_parse_compile("END { print ($1 == 42) }", &t_opts())?;
assert!(p_end1.end_reads_rec);
let p_endk: CompiledProg = t_parse_compile("END { k = 1; print ($k == 42) }", &t_opts())?;
assert!(p_endk.end_reads_rec);
// for-in loop variable cannot be an array (local param or global, either order).
assert!(t_parse_compile_fails("function f(a) { for (a in a) print 1 } BEGIN { x[1] = 1; f(x) }"));
assert!(t_parse_compile_fails("BEGIN { a[1] = 1; for (a in a) print 1 }"));
assert!(t_parse_compile_fails("BEGIN { b[1] = 1; for (a in b) print 1; a[1] = 2 }"));
Ok(())
});
}

#[test]
fn opt_r2_numloopplan_writeback_and_possibly_uninit_stg_guards() {
rt::testing::check(|| {
// Cross-record and sum_loop extraction remain active.
let p_main: CompiledProg = t_parse_compile("{ for (i = 0; i < 1; i++) y = ++x; print y }", &t_opts())?;
assert_eq!(p_main.num_loops.len() as u64, 1);
let p_sum: CompiledProg = t_parse_compile("BEGIN { s = 0; for (i = 0; i < 1000; i++) s += i * 3; print s }", &t_opts())?;
assert_eq!(p_sum.num_loops.len() as u64, 1);
let p_sum_u: CompiledProg = t_parse_compile("BEGIN { for (i = 0; i < 1000; i++) s += i * 3; print s }", &t_opts())?;
assert_eq!(p_sum_u.num_loops.len() as u64, 1);
// StG copying a possibly-Uninit vreg inside the loop must not extract.
let p_copy_u: CompiledProg = t_parse_compile("BEGIN { for (i = 0; i < 1; i++) { if (i == 10) q = 7; z = q } print \"<\" z \">\" }", &t_opts())?;
assert_eq!(p_copy_u.num_loops.len() as u64, 0);
let p_copy_u2: CompiledProg = t_parse_compile("BEGIN { if (ARGC > 99) x = 1; y = 5; for (i = 0; i < 1; i++) y = x; print \"<\" y \">\" }", &t_opts())?;
assert_eq!(p_copy_u2.num_loops.len() as u64, 0);
Ok(())
});
}

#[test]
fn opt_r4_exit_lbl_bypass_monotonic_pass5_movv_and_live_in_out_loop_reg_guards() {
rt::testing::check(|| {
// External jumps to shared exit_lbl (cand_l + 1) block extraction.
let p_do: CompiledProg = t_parse_compile("BEGIN { x = 7 } { if (NR == 2) do { t++; y = ++x } while (t < 1); print y }", &t_opts())?;
assert_eq!(p_do.num_loops.len() as u64, 0);
let p_w1: CompiledProg = t_parse_compile("BEGIN { x = 42; y = 7; if (ARGC > 100) while (1) x = 2; print x, y }", &t_opts())?;
assert_eq!(p_w1.num_loops.len() as u64, 0);
// Monotonic pass5 preserves AWK_TY_ANY across ternary join
// (no extraction on string-or-num global).
let p_fs: CompiledProg = t_parse_compile("BEGIN { x = (ARGC > 0 ? FS : 1); for (i = 0; i < 1; i++) r = !x; print r }", &t_opts())?;
assert_eq!(p_fs.num_loops.len() as u64, 0);
let p_arr: CompiledProg = t_parse_compile("BEGIN { a[1] = \"9\"; a[2] = \"10\"; x = (ARGC > 0 ? a[1] : 1); y = (ARGC > 0 ? a[2] : 1); for (i = 0; i < 1; i++) r = (x < y); print r }", &t_opts())?;
assert_eq!(p_arr.num_loops.len() as u64, 0);
assert!(!is_pure_num_type(AwkType { bits: AWK_TY_EMPTY }));
// Inlined param live-in and live-out of loop block extraction.
let p_li: CompiledProg = t_parse_compile("function f(a) { for (i = 0; i < 1; i++) { x = a + 1; a = 2 }; return x } BEGIN { if (ARGC) q = 7; print f(q) }", &t_opts())?;
assert_eq!(p_li.num_loops.len() as u64, 0);
let p_lo: CompiledProg = t_parse_compile("function f(a) { for (i = 0; i < 1; i++) a = 2; return a } BEGIN { print f(7) }", &t_opts())?;
assert_eq!(p_lo.num_loops.len() as u64, 0);
let p_lilo: CompiledProg = t_parse_compile("function f(a) { for (i = 0; i < 1; i++) a = a + 3; return a } BEGIN { print f(4) }", &t_opts())?;
assert_eq!(p_lilo.num_loops.len() as u64, 0);
// Hot loops (sum_loop init/uninit + Mandelbrot) still extract.
let p_s1: CompiledProg = t_parse_compile("BEGIN { s = 0; for (i = 0; i < 50000000; i++) s += i * 3; print s }", &t_opts())?;
assert_eq!(p_s1.num_loops.len() as u64, 1);
let p_s2: CompiledProg = t_parse_compile("BEGIN { for (i = 0; i < 50000000; i++) s += i * 3; print s }", &t_opts())?;
assert_eq!(p_s2.num_loops.len() as u64, 1);
let p_m: CompiledProg = t_parse_compile("BEGIN { sum = 0; for (k = 0; k < 4; k++) { cr = -0.5 + k * 0.6; ci = 0.0; zr = 0.0; zi = 0.0; it = 0; while (it < 50 && zr * zr + zi * zi <= 4.0) { t = zr * zr - zi * zi + cr; zi = 2.0 * zr * zi + ci; zr = t; it++ } sum += it } print sum }", &t_opts())?;
assert_eq!(p_m.num_loops.len() as u64, 1);
Ok(())
});
}

#[test]
fn opt_needs_nr_fnr_tracks_sub_gsub_on_nr_fnr_helpers_deep_chains_and_stays_false_otherwise() {
rt::testing::check(|| {
let p_sub_nr: CompiledProg = t_parse_compile("/hit/ { print sub(/^3$/, \"9\", NR) }", &t_opts())?;
assert!(p_sub_nr.needs_nr_fnr);
let p_gsub_fnr: CompiledProg = t_parse_compile("/hit/ { print gsub(/^3$/, \"9\", FNR) }", &t_opts())?;
assert!(p_gsub_fnr.needs_nr_fnr);
let p_end_nr: CompiledProg = t_parse_compile("/hit/ { } END { print sub(/^3$/, \"9\", NR) }", &t_opts())?;
assert!(p_end_nr.needs_nr_fnr);
let p_end_fnr: CompiledProg = t_parse_compile("/hit/ { } END { print gsub(/^3$/, \"9\", FNR) }", &t_opts())?;
assert!(p_end_fnr.needs_nr_fnr);
let p_hlp_main: CompiledProg = t_parse_compile("function h(n) { if (n > 0) return h(n - 1); return sub(/^3$/, \"9\", NR) } /hit/ { print h(0) }", &t_opts())?;
assert!(p_hlp_main.needs_nr_fnr);
let p_hlp_end: CompiledProg = t_parse_compile("function h(n) { if (n > 0) return h(n - 1); return gsub(/^3$/, \"9\", FNR) } /hit/ { } END { print h(0) }", &t_opts())?;
assert!(p_hlp_end.needs_nr_fnr);
// 35-deep non-inlined reverse-order call chain reading NR fails closed when propagation hits the 32-hop cap.
let chain: Str = Str::lit("function f0(n){if(n>0)return f0(n-1);return f1(0)} function f1(n){if(n>0)return f1(n-1);return f2(0)} function f2(n){if(n>0)return f2(n-1);return f3(0)} function f3(n){if(n>0)return f3(n-1);return f4(0)} function f4(n){if(n>0)return f4(n-1);return f5(0)} function f5(n){if(n>0)return f5(n-1);return f6(0)} function f6(n){if(n>0)return f6(n-1);return f7(0)} function f7(n){if(n>0)return f7(n-1);return f8(0)} function f8(n){if(n>0)return f8(n-1);return f9(0)} function f9(n){if(n>0)return f9(n-1);return f10(0)} function f10(n){if(n>0)return f10(n-1);return f11(0)} function f11(n){if(n>0)return f11(n-1);return f12(0)} function f12(n){if(n>0)return f12(n-1);return f13(0)} function f13(n){if(n>0)return f13(n-1);return f14(0)} function f14(n){if(n>0)return f14(n-1);return f15(0)} function f15(n){if(n>0)return f15(n-1);return f16(0)} function f16(n){if(n>0)return f16(n-1);return f17(0)} function f17(n){if(n>0)return f17(n-1);return f18(0)} function f18(n){if(n>0)return f18(n-1);return f19(0)} function f19(n){if(n>0)return f19(n-1);return f20(0)} function f20(n){if(n>0)return f20(n-1);return f21(0)} function f21(n){if(n>0)return f21(n-1);return f22(0)} function f22(n){if(n>0)return f22(n-1);return f23(0)} function f23(n){if(n>0)return f23(n-1);return f24(0)} function f24(n){if(n>0)return f24(n-1);return f25(0)} function f25(n){if(n>0)return f25(n-1);return f26(0)} function f26(n){if(n>0)return f26(n-1);return f27(0)} function f27(n){if(n>0)return f27(n-1);return f28(0)} function f28(n){if(n>0)return f28(n-1);return f29(0)} function f29(n){if(n>0)return f29(n-1);return f30(0)} function f30(n){if(n>0)return f30(n-1);return f31(0)} function f31(n){if(n>0)return f31(n-1);return f32(0)} function f32(n){if(n>0)return f32(n-1);return f33(0)} function f33(n){if(n>0)return f33(n-1);return f34(0)} function f34(n){if(n>0)return f34(n-1);return NR} /hit/ { print f0(0) }");
let p_chain: CompiledProg = t_parse_compile(&chain, &t_opts())?;
assert!(p_chain.needs_nr_fnr);
// Non-NR/FNR programs and hot benchmarks must keep needs_nr_fnr == false.
let p_plain: CompiledProg = t_parse_compile("/hit/ { print $1 }", &t_opts())?;
assert!(!p_plain.needs_nr_fnr);
let p_sub_fld: CompiledProg = t_parse_compile("/hit/ { print sub(/x/, \"y\", $1) }", &t_opts())?;
assert!(!p_sub_fld.needs_nr_fnr);
let p_sub_nf: CompiledProg = t_parse_compile("/hit/ { print sub(/1/, \"2\", NF) }", &t_opts())?;
assert!(!p_sub_nf.needs_nr_fnr);
let p_gl_nr: CompiledProg = t_parse_compile("/hit/ { getline NR; print $1 }", &t_opts())?;
assert!(!p_gl_nr.needs_nr_fnr);
let p_err: CompiledProg = t_parse_compile("/ERR/ { print $1, $3 }", &t_opts())?;
assert!(!p_err.needs_nr_fnr);
let p_ap: CompiledProg = t_parse_compile("/\"(GET|POST) \\/api\\/v[12]\\// && $9 >= 400 { a[$9]+=$10; c[$9]++ } END { for (k in a) print k, c[k], a[k] }", &t_opts())?;
assert!(!p_ap.needs_nr_fnr);
let p_fq: CompiledProg = t_parse_compile("{ if ((getline seq) <= 0 || (getline sep) <= 0 || (getline qual) <= 0) exit 2; if (length(seq) == length(qual)) { reads++; bases += length(seq) } } END { print reads, bases }", &t_opts())?;
assert!(!p_fq.needs_nr_fnr);
Ok(())
});
}

#[test]
fn opt_compute_direct_effects_parity_for_subop_getline_match_and_unknown_special_tags() {
rt::testing::check(|| {
// SubOp on TGT_SPECIAL aligns with LdSpec + StSpec (read + write).
let p_sub_nf: CompiledProg = t_parse_compile("{ sub(/2/, \"1\", NF) }", &t_opts())?;
assert!(p_sub_nf.main_effects.has(EFF_NEEDS_NF) && p_sub_nf.main_effects.has(EFF_WRITES_SPECIAL) && p_sub_nf.main_effects.has(EFF_WRITES_FIELD) && p_sub_nf.main_effects.has(EFF_REBUILDS_REC0) && p_sub_nf.main_effects.has(EFF_MAY_CLOBBER_REC) && p_sub_nf.main_effects.has(EFF_MAY_TRAP));
assert!((p_sub_nf.main_writes_specials & special_bit(SpecialVar::Nf)) != 0);
assert!(!p_sub_nf.needs_nr_fnr);
let p_end_sub_nf: CompiledProg = t_parse_compile("/hit/ { } END { print sub(/3/, \"9\", NF) }", &t_opts())?;
assert!(p_end_sub_nf.end_reads_rec);
let p_sub_nr: CompiledProg = t_parse_compile("{ gsub(/3/, \"9\", NR) }", &t_opts())?;
assert!(p_sub_nr.needs_nr_fnr && p_sub_nr.main_effects.has(EFF_WRITES_SPECIAL) && p_sub_nr.main_effects.has(EFF_CLOBBERS_COUNTERS) && (p_sub_nr.main_writes_specials & special_bit(SpecialVar::Nr)) != 0);
let p_sub_fnr: CompiledProg = t_parse_compile("{ sub(/3/, \"9\", FNR) }", &t_opts())?;
assert!(p_sub_fnr.needs_nr_fnr && p_sub_fnr.main_effects.has(EFF_CLOBBERS_COUNTERS) && (p_sub_fnr.main_writes_specials & special_bit(SpecialVar::Fnr)) != 0);
let p_sub_fs: CompiledProg = t_parse_compile("{ sub(/ /, \",\", FS) }", &t_opts())?;
assert!(p_sub_fs.main_effects.has(EFF_READS_FS) && p_sub_fs.main_effects.has(EFF_WRITES_SPECIAL) && p_sub_fs.main_effects.has(EFF_MAY_CLOBBER_REC) && (p_sub_fs.main_writes_specials & special_bit(SpecialVar::Fs)) != 0);
// SubOp on TGT_FLD_CONST updates max_field; $0 stays 0 with EFF_READS_REC0; $k is dynamic.
let p_sub_f3: CompiledProg = t_parse_compile("{ sub(/a/, \"b\", $3) }", &t_opts())?;
assert_eq!(p_sub_f3.main_max_field, 3);
assert!(!p_sub_f3.main_effects.has(EFF_READS_REC0));
let p_sub_f0: CompiledProg = t_parse_compile("{ sub(/a/, \"b\") }", &t_opts())?;
assert!(p_sub_f0.main_max_field == 0 && p_sub_f0.main_effects.has(EFF_READS_REC0));
let p_sub_fk: CompiledProg = t_parse_compile("{ sub(/a/, \"b\", $k) }", &t_opts())?;
assert!(p_sub_fk.main_max_field == u32::MAX && p_sub_fk.main_effects.has(EFF_DYNAMIC_FIELD));
// SubOp on TGT_ARR_ELEM sets EFF_VIVIFIES_ARR for both global and local arrays.
let p_sub_ag: CompiledProg = t_parse_compile("{ sub(/a/, \"b\", g[1]) }", &t_opts())?;
assert!(p_sub_ag.main_effects.has(EFF_VIVIFIES_ARR) && p_sub_ag.main_effects.has(EFF_WRITES_GLOBAL));
let p_sub_al: CompiledProg = t_parse_compile("function h(n, loc) { if (n > 0) return h(n - 1); return sub(/a/, \"b\", loc[1]) } { h(0) }", &t_opts())?;
assert!(p_sub_al.main_effects.has(EFF_VIVIFIES_ARR));
// Getline IntoVar* on field and special-var targets matches StFld / StSpec; Plain/FromFile stay clean.
let p_gl_plain: CompiledProg = t_parse_compile("END { getline < \"f\" }", &t_opts())?;
assert!(!p_gl_plain.end_reads_rec);
let p_gl_f2: CompiledProg = t_parse_compile("{ getline $2 < \"f\" }", &t_opts())?;
assert!(p_gl_f2.main_max_field == 2 && p_gl_f2.main_effects.has(EFF_WRITES_FIELD) && p_gl_f2.main_effects.has(EFF_REBUILDS_REC0) && p_gl_f2.main_effects.has(EFF_MAY_CLOBBER_REC) && p_gl_f2.main_effects.has(EFF_SAFE_FORBIDDEN));
let p_end_gl_f2: CompiledProg = t_parse_compile("/hit/ { } END { getline $2 < \"f\" }", &t_opts())?;
assert!(p_end_gl_f2.end_reads_rec);
let p_gl_fk: CompiledProg = t_parse_compile("{ getline $k < \"f\" }", &t_opts())?;
assert!(p_gl_fk.main_max_field == u32::MAX && p_gl_fk.main_effects.has(EFF_DYNAMIC_FIELD) && p_gl_fk.main_effects.has(EFF_MAY_TRAP));
let p_gl_nr: CompiledProg = t_parse_compile("{ getline NR < \"f\" }", &t_opts())?;
assert!(p_gl_nr.main_effects.has(EFF_WRITES_SPECIAL) && p_gl_nr.main_effects.has(EFF_CLOBBERS_COUNTERS) && (p_gl_nr.main_writes_specials & special_bit(SpecialVar::Nr)) != 0 && !p_gl_nr.needs_nr_fnr);
let p_gl_fs: CompiledProg = t_parse_compile("{ getline FS < \"f\" }", &t_opts())?;
assert!(p_gl_fs.main_effects.has(EFF_WRITES_SPECIAL) && (p_gl_fs.main_writes_specials & special_bit(SpecialVar::Fs)) != 0);
let p_gl_nf: CompiledProg = t_parse_compile("{ getline NF < \"f\" }", &t_opts())?;
assert!(p_gl_nf.main_effects.has(EFF_WRITES_SPECIAL) && p_gl_nf.main_effects.has(EFF_WRITES_FIELD) && p_gl_nf.main_effects.has(EFF_REBUILDS_REC0) && p_gl_nf.main_effects.has(EFF_MAY_TRAP) && (p_gl_nf.main_writes_specials & special_bit(SpecialVar::Nf)) != 0);
let p_gl_pipe_nr: CompiledProg = t_parse_compile("{ \"echo 9\" | getline NR }", &t_opts())?;
assert!(p_gl_pipe_nr.main_effects.has(EFF_CLOBBERS_COUNTERS) && (p_gl_pipe_nr.main_writes_specials & special_bit(SpecialVar::Nr)) != 0);
let p_gl_arr: CompiledProg = t_parse_compile("{ getline a[1] < \"f\" }", &t_opts())?;
assert!(p_gl_arr.main_effects.has(EFF_WRITES_GLOBAL) && !p_gl_arr.main_effects.has(EFF_VIVIFIES_ARR));
// CallBuiltin Match sets RSTART and RLENGTH bits in writes_specials.
let p_match: CompiledProg = t_parse_compile("{ match($0, /a/) }", &t_opts())?;
assert!((p_match.main_writes_specials & special_bit(SpecialVar::Rstart)) != 0 && (p_match.main_writes_specials & special_bit(SpecialVar::Rlength)) != 0);
// Unknown / out-of-range special-var tags fail closed.
let mut re_eff: u32 = EFF_NONE;
let mut re_nr: bool = false;
let mut re_rec: bool = false;
add_spec_read_effects(256, &mut re_eff, &mut re_nr, &mut re_rec);
assert!(re_nr && re_rec && (re_eff & (EFF_NEEDS_NF | EFF_READS_FS | EFF_MAY_TRAP)) == (EFF_NEEDS_NF | EFF_READS_FS | EFF_MAY_TRAP));
let mut re_eff2: u32 = EFF_NONE;
let mut re_nr2: bool = false;
let mut re_rec2: bool = false;
add_spec_read_effects(99, &mut re_eff2, &mut re_nr2, &mut re_rec2);
assert!(re_nr2 && re_rec2);
let mut we_eff: u32 = EFF_NONE;
let mut we_ws: u16 = 0;
add_spec_write_effects(256, &mut we_eff, &mut we_ws);
assert!(we_ws == 0xffff && (we_eff & EFF_MAY_TRAP) != 0 && (we_eff & EFF_CLOBBERS_COUNTERS) != 0);
let mut we_eff2: u32 = EFF_NONE;
let mut we_ws2: u16 = 0;
add_spec_write_effects(99, &mut we_eff2, &mut we_ws2);
assert_eq!(we_ws2, 0xffff);
Ok(())
});
}

pub(crate) fn t_main_op_pcs(prog: &CompiledProg, want: Op) -> Vec<u64> {
let mut out: Vec<u64> = Vec::new();
let tag: u8 = want.bytecode_tag();
match prog.main_rule {
Some(r) => {
for pc in r.entry_pc as u64..r.end_pc as u64 {
if prog.code[pc as usize].op == tag {
out.push(pc);
}
}
},
None => {},
}
out
}

pub(crate) fn t_main_back_edge(prog: &CompiledProg) -> (u64, u64) {
let jmp: u8 = Op::Jmp.bytecode_tag();
let jt: u8 = Op::JmpTrue.bytecode_tag();
let jf: u8 = Op::JmpFalse.bytecode_tag();
match prog.main_rule {
Some(r) => {
for pc in r.entry_pc as u64..r.end_pc as u64 {
let ins: Instr = prog.code[pc as usize];
if ins.op == jmp || ins.op == jt || ins.op == jf {
let tgt: i32 = decode_jump_target(ins.a, ins.b);
if tgt >= 0 && (tgt as u64) < pc {
return (tgt as u64, pc);
}
}
}
},
None => {},
}
(0, 0)
}

pub(crate) fn t_has_dyn_field_cmp(prog: &CompiledProg) -> bool {
let tag: u8 = Op::CmpFieldNum.bytecode_tag();
for i in 0..prog.code.len() as u64 {
let ins: Instr = prog.code[i as usize];
if ins.op == tag && (ins.flags & 0x10) == 0 {
return true;
}
}
false
}

#[test]
fn opt_range_rules_clear_state_before_action_or_default_print() {
rt::testing::check(|| {
let p_rdef: CompiledProg = t_parse_compile("/start/, /end/", &t_opts())?;
let rd_stg: Vec<u64> = t_main_op_pcs(&p_rdef, Op::StG);
let rd_pr: Vec<u64> = t_main_op_pcs(&p_rdef, Op::PrintRec);
assert!(rd_stg.len() == 3 && rd_pr.len() == 2);
assert!(rd_stg[0] < rd_stg[1] && rd_stg[1] < rd_pr[0] && rd_pr[0] < rd_stg[2] && rd_stg[2] < rd_pr[1]);
let p_ract: CompiledProg = t_parse_compile("/start/, /end/ { print; next }", &t_opts())?;
let ra_stg: Vec<u64> = t_main_op_pcs(&p_ract, Op::StG);
let ra_nxt: Vec<u64> = t_main_op_pcs(&p_ract, Op::NextRec);
assert!(ra_stg.len() == 3 && ra_nxt.len() == 2);
assert!(ra_stg[0] < ra_stg[1] && ra_stg[1] < ra_nxt[0] && ra_nxt[0] < ra_stg[2] && ra_stg[2] < ra_nxt[1]);
Ok(())
});
}

#[test]
fn opt_aliased_local_array_ops_set_eff_writes_global_and_disable_prefilter() {
rt::testing::check(|| {
let p_ald: CompiledProg = t_parse_compile("function f(n, a) { if (n > 0) return f(n - 1, a); return a[1] } { f(0, g) }", &t_opts())?;
let p_ast: CompiledProg = t_parse_compile("function f(n, a) { if (n > 0) return f(n - 1, a); a[1] = 2; return 1 } f(0, g) && /ERR/ { print }", &t_opts())?;
let p_aad: CompiledProg = t_parse_compile("function f(n, a) { if (n > 0) return f(n - 1, a); a[1] += 2; return 1 } f(0, g) && /ERR/ { print }", &t_opts())?;
let p_adl: CompiledProg = t_parse_compile("function f(n, a) { if (n > 0) return f(n - 1, a); delete a[1]; return 1 } f(0, g) && /ERR/ { print }", &t_opts())?;
let p_ada: CompiledProg = t_parse_compile("function f(n, a) { if (n > 0) return f(n - 1, a); delete a; return 1 } f(0, g) && /ERR/ { print }", &t_opts())?;
let p_asb: CompiledProg = t_parse_compile("function f(n, a) { if (n > 0) return f(n - 1, a); return sub(/a/, \"b\", a[1]) } { f(0, g) }", &t_opts())?;
let p_agl: CompiledProg = t_parse_compile("function f(n, a) { if (n > 0) return f(n - 1, a); return (getline a[1] < \"f\") } { f(0, g) }", &t_opts())?;
let p_asp: CompiledProg = t_parse_compile("function f(n, a) { if (n > 0) return f(n - 1, a); return split(\"x y\", a) } { f(0, g) }", &t_opts())?;
assert!(p_ald.main_effects.has(EFF_WRITES_GLOBAL));
assert!(p_ast.main_effects.has(EFF_WRITES_GLOBAL) && matches!(p_ast.may_skip, Prefilter::Any));
assert!(p_aad.main_effects.has(EFF_WRITES_GLOBAL) && matches!(p_aad.may_skip, Prefilter::Any));
assert!(p_adl.main_effects.has(EFF_WRITES_GLOBAL) && matches!(p_adl.may_skip, Prefilter::Any));
assert!(p_ada.main_effects.has(EFF_WRITES_GLOBAL) && matches!(p_ada.may_skip, Prefilter::Any));
assert!(p_asb.main_effects.has(EFF_WRITES_GLOBAL));
assert!(p_agl.main_effects.has(EFF_WRITES_GLOBAL));
assert!(p_asp.main_effects.has(EFF_WRITES_GLOBAL));
Ok(())
});
}

#[test]
fn opt_cmpfieldnum_dce_requires_constant_field_flag() {
rt::testing::check(|| {
assert!(!inst_is_pure_dce_safe(mk_ir(IrKind::CmpFieldNum, RelOp::Eq.bytecode_tag(), 0, 0, 0, 1)));
assert!(inst_is_pure_dce_safe(mk_ir(IrKind::CmpFieldNum, RelOp::Eq.bytecode_tag() | 0x10, 0, 1, 0, 1)));
let p_dyn_cmp: CompiledProg = t_parse_compile("{ y = 1; k = -1; x = (y == $k) }", &t_opts())?;
assert!(t_has_dyn_field_cmp(&p_dyn_cmp));
let p_cst_cmp: CompiledProg = t_parse_compile("{ y = 1; x = (y == $1) }", &t_opts())?;
assert_eq!(t_count_op(&p_cst_cmp, Op::CmpFieldNum), 0);
Ok(())
});
}

#[test]
fn opt_fused_rec0_loads_drop_redundant_ldfldv_and_inst_is_dce_safe_guards_rec0() {
rt::testing::check(|| {
// (1) Fused $0 + 0, $0 == 0, and $0 * $0 drop the redundant LdFldV while keeping the fused op.
let p_add: CompiledProg = t_parse_compile("{ x = $0 + 0 }", &t_opts())?;
assert!(t_count_op(&p_add, Op::LdFldV) == 0 && t_count_op(&p_add, Op::LdFldNum) == 1);
let p_add1: CompiledProg = t_parse_compile("{ x = $1 + 0 }", &t_opts())?;
assert!(t_count_op(&p_add1, Op::LdFldV) == 0 && t_count_op(&p_add1, Op::LdFldNum) == 0);
let p_cmp: CompiledProg = t_parse_compile("{ x = ($0 == 0) }", &t_opts())?;
assert!(t_count_op(&p_cmp, Op::LdFldV) == 0 && t_count_op(&p_cmp, Op::CmpFieldNum) == 1);
let p_mul: CompiledProg = t_parse_compile("{ print $0 * $0 }", &t_opts())?;
assert!(t_count_op(&p_mul, Op::LdFldV) == 0 && t_count_op(&p_mul, Op::LdFldNum) >= 1);
let (cm, om, em) = vt_run_balanced("{ print $0 * $0 }", "6\n", false, false);
assert!(cm == 0 && om == "36\n" && matches!(em, None));
// (2) nop_fused_rec0_load removes a straight-line LdFldV, but stops at conditional branches.
let mut out_ok: Vec<IrInst> = vec![mk_ir(IrKind::LdFldV, 1, 0, 0, 0, 1), mk_ir(IrKind::ConstI, 0, 0, 0, 0, 1)];
let mut cse_ok: Vec<CseEntry> = vec![CseEntry { kind: IrKind::LdFldV, flags: 1, a: 0, b: 0, dst: 0, is_fld: true }];
let mut kv_ok: Vec<bool> = vec![true];
nop_fused_rec0_load(&mut out_ok, &mut cse_ok, &mut kv_ok, 0, 0, 1, 0);
assert!(matches!(out_ok[0].kind, IrKind::Nop) && !kv_ok[0] && cse_ok.is_empty());
for &br in [IrKind::JmpTrue, IrKind::JmpFalse].iter() {
let mut out_br: Vec<IrInst> = vec![mk_ir(IrKind::LdFldV, 1, 0, 0, 0, 1), mk_ir(br, 0, 0, 0, 0, 1)];
let mut cse_br: Vec<CseEntry> = vec![CseEntry { kind: IrKind::LdFldV, flags: 1, a: 0, b: 0, dst: 0, is_fld: true }];
let mut kv_br: Vec<bool> = vec![true];
nop_fused_rec0_load(&mut out_br, &mut cse_br, &mut kv_br, 0, 0, 1, 0);
assert!(matches!(out_br[0].kind, IrKind::LdFldV) && kv_br[0] && cse_br.len() == 1);
}
// (3) inst_is_dce_safe preserves 0-arg length() and constant $0 reads, drops 1-arg length(x) and $1.
let mut ctx = t_new_opt_ctx();
ctx.arg_lists.push(IrArgList { regs: Vec::new() });
ctx.arg_lists.push(IrArgList { regs: vec![0] });
let len_tag = BuiltinFn::Length.bytecode_tag();
assert!(!inst_is_dce_safe(&ctx, mk_ir(IrKind::CallBuiltin, len_tag, 0, 0, 0, 1)));
assert!(inst_is_dce_safe(&ctx, mk_ir(IrKind::CallBuiltin, len_tag, 0, 1, 0, 1)));
let eq_cst = RelOp::Eq.bytecode_tag() | 0x10;
for &(kind, flags) in [(IrKind::LdFldV, 1u8), (IrKind::LdFldNum, 1), (IrKind::CmpFieldNum, eq_cst)].iter() {
assert!(!inst_is_dce_safe(&ctx, mk_ir(kind, flags, 0, 0, 0, 1)));
assert!(inst_is_dce_safe(&ctx, mk_ir(kind, flags, 0, 1, 0, 1)));
}
let p_len0: CompiledProg = t_parse_compile("{ x = length() }", &t_opts())?;
assert_eq!(t_count_op(&p_len0, Op::CallBuiltin), 1);
let p_len1: CompiledProg = t_parse_compile("{ s = \"abc\"; x = length(s) }", &t_opts())?;
assert_eq!(t_count_op(&p_len1, Op::CallBuiltin), 0);
Ok(())
});
}

#[test]
fn opt_licm_keeps_ldspec_nf_inside_loop_when_sub_targets_nf() {
rt::testing::check(|| {
let nf_u16: u16 = SpecialVar::Nf.bytecode_tag() as u16;
let p_nf_sub: CompiledProg = t_parse_compile("{ i = 0; while (i < 2) { print NF; sub(/./, \"1\", NF); i++ } }", &t_opts())?;
let (hdr_s, back_s) = t_main_back_edge(&p_nf_sub);
assert!(back_s > hdr_s);
let nf_pcs_s: Vec<u64> = t_main_op_pcs(&p_nf_sub, Op::LdSpec);
let mut saw_nf_s: bool = false;
for j in 0..nf_pcs_s.len() as u64 {
let pc: u64 = nf_pcs_s[j as usize];
if p_nf_sub.code[pc as usize].a == nf_u16 {
saw_nf_s = true;
assert!(pc >= hdr_s && pc <= back_s);
}
}
assert!(saw_nf_s);
let p_nf_ok: CompiledProg = t_parse_compile("{ i = 0; s = \"a\"; while (i < 2) { print NF; sub(/./, \"1\", s); i++ } }", &t_opts())?;
let (hdr_o, back_o) = t_main_back_edge(&p_nf_ok);
assert!(back_o > hdr_o);
let nf_pcs_o: Vec<u64> = t_main_op_pcs(&p_nf_ok, Op::LdSpec);
let mut hoisted_nf: bool = false;
for j in 0..nf_pcs_o.len() as u64 {
let pc: u64 = nf_pcs_o[j as usize];
if p_nf_ok.code[pc as usize].a == nf_u16 && pc < hdr_o {
hoisted_nf = true;
}
}
assert!(hoisted_nf);
Ok(())
});
}

#[test]
fn opt_pass8d_unbox_globals_inspects_arrdelall_dst() {
rt::testing::check(|| {
let p_unbox: CompiledProg = t_parse_compile("BEGIN { x = 1; if (ARGC > 0) x = 2; a[1] = 3; delete a; print x }", &t_opts())?;
assert_eq!(p_unbox.n_global_f, 1);
let g0: u32 = 0;
let g1: u32 = 1;
let mut begin_fn: IrFunc = t_new_ir_func("__begin", true);
begin_fn.line = 0;
begin_fn.n_i = 1;
begin_fn.i_is_bool = vec![false];
begin_fn.n_v = 1;
begin_fn.v_ty = vec![AwkType { bits: AWK_TY_INT }];
begin_fn.insts = vec![mk_ir(IrKind::ConstI, 0, 0, 0, 0, 1), mk_ir(IrKind::I2V, 0, 0, 0, 0, 1), mk_ir(IrKind::StG, BANK_V, g0, 0, 0, 1), mk_ir(IrKind::StG, BANK_V, g1, 0, 0, 1), mk_ir(IrKind::ArrDelAll, ARR_KIND_GLOBAL, g1, 0, 0, 1)];
let mut ctx: OptCtx = t_new_opt_ctx();
ctx.funcs = vec![begin_fn];
ctx.global_names = vec![Str::lit("g0"), Str::lit("g1")];
ctx.global_kinds = vec![SymKind::Scalar, SymKind::Scalar];
ctx.global_ty = vec![AwkType { bits: AWK_TY_INT }, AwkType { bits: AWK_TY_INT }];
ctx.global_arr_slot = vec![OPT_U32_SENTINEL, OPT_U32_SENTINEL];
ctx.global_f_slot = vec![OPT_U32_SENTINEL, OPT_U32_SENTINEL];
ctx.global_reads = vec![0, 0];
ctx.i_consts = vec![1];
ctx.str_map = rt::Map::<Str, u32>::new();
pass8d_unbox_globals(&mut ctx)?;
assert!(ctx.global_f_slot[g0 as u64 as usize] != OPT_U32_SENTINEL);
assert_eq!(ctx.global_f_slot[g1 as u64 as usize], OPT_U32_SENTINEL);
Ok(())
});
}

#[test]
fn opt_bare_scalar_call_args_snapshot_in_evaluation_order_while_arrays_stay_by_ref() {
rt::testing::check(|| {
// Inlined and non-inlined global scalar mutated by a later argument or callee.
let (c1, o1, e1) = vt_run_balanced("function f(a, b) { return a \" \" b } BEGIN { x = 1; print f(x, x = 2), x }", "", false, false);
assert!(c1 == 0 && o1 == "1 2 2\n" && matches!(e1, None));
let (c2, o2, e2) = vt_run_balanced("function f(a, b) { if (0) return f(a, b); return a \" \" b } BEGIN { x = 1; print f(x, x = 2), x }", "", false, false);
assert!(c2 == 0 && o2 == "1 2 2\n" && matches!(e2, None));
let (c3, o3, e3) = vt_run_balanced("function bump() { if (0) return bump(); x = 9; return 9 } function f(a, b) { if (0) return f(a, b); return a \" \" b } BEGIN { x = 4; print f((x), bump()), x }", "", false, false);
assert!(c3 == 0 && o3 == "4 9 9\n" && matches!(e3, None));
// Inlined and non-inlined local scalar, plus uninitialized scalar mutated later.
let (c4, o4, e4) = vt_run_balanced("function f(a, b) { if (0) return f(a, b); return a \" \" b } function h(x) { if (0) return h(x); return f(x, x = 2) \" \" x } BEGIN { print h(1) }", "", false, false);
assert!(c4 == 0 && o4 == "1 2 2\n" && matches!(e4, None));
let (c5, o5, e5) = vt_run_balanced("function f(a, b) { return a \" \" b } function h(x) { return f(x, x = 2) \" \" x } BEGIN { print h(1) }", "", false, false);
assert!(c5 == 0 && o5 == "1 2 2\n" && matches!(e5, None));
let (c6, o6, e6) = vt_run_balanced("function f(a, b) { if (0) return f(a, b); return \"[\" a \"][\" b \"]\" } BEGIN { print f(u, u = 2), u }", "", false, false);
assert!(c6 == 0 && o6 == "[][2] 2\n" && matches!(e6, None));
// Dynamic string snapshot stays distinct and StrPool-balanced.
let (c7, o7, e7) = vt_run_balanced("function f(a, b) { if (0) return f(a, b); return a \"|\" b } BEGIN { s = sprintf(\"%s\", \"hi\"); print f(s, s = s \"!\"), s }", "", false, false);
assert!(c7 == 0 && o7 == "hi|hi! hi!\n" && matches!(e7, None));
// Arrays, ARGV, and uncommitted variables remain pass-by-ref and uncommitted.
let (c8, o8, e8) = vt_run_balanced("function g(p) { p[2] = 7 } BEGIN { g(a); print a[2] }", "", false, false);
assert!(c8 == 0 && o8 == "7\n" && matches!(e8, None));
let (c9, o9, e9) = vt_run_balanced("function g(p) { if (0) return g(p); p[2] = 7 } BEGIN { g(a); print a[2] }", "", false, false);
assert!(c9 == 0 && o9 == "7\n" && matches!(e9, None));
let (c10, o10, e10) = vt_run_balanced("function f(arr, a, b) { if (0) return f(arr, a, b); return arr[0] \" \" a \" \" b } BEGIN { x = 3; print f(ARGV, x, x = 5), x }", "", false, false);
assert!(c10 == 0 && o10 == "bawk2 3 5 5\n" && matches!(e10, None));
let (c11, o11, e11) = vt_run_balanced("function n(p) { if (0) return n(p); return length(p) } BEGIN { print n(a); a[1] = 42; print n(a); print n(u) }", "", false, false);
assert!(c11 == 0 && o11 == "0\n1\n0\n" && matches!(e11, None));
// Guard-equivalent main_exact lowering also snapshots scalars and keeps arrays by-ref.
let exact_src: Str = Str::lit("function f(a, b) { if (0) return f(a, b); return a \" \" b } BEGIN { x = 1 } /ERR/ { print f(x, x = 2), x }");
let p_exact: CompiledProg = t_parse_compile(&exact_src, &t_opts())?;
assert!(p_exact.guard_equivalent);
let (c12, o12, e12) = vt_run_balanced(&exact_src, "ERR\n", false, false);
assert!(c12 == 0 && o12 == "1 2 2\n" && matches!(e12, None));
let (c13, o13, e13) = vt_run_balanced("function g(p) { if (0) return g(p); p[1] = 9 } /ERR/ { g(a); print a[1] }", "ERR\n", false, false);
assert!(c13 == 0 && o13 == "9\n" && matches!(e13, None));
Ok(())
});
}

pub(crate) fn t_repeat_bytes(pat: &[u8], count: u64) -> Bytes {
let mut out: Bytes = Bytes::with_capacity((pat.len() as u64 * count) as usize);
for _ in 0..count {
rt::push_bytes(&mut out, pat);
}
out
}

pub(crate) fn t_utf8_only_invalid(xs: &[u8]) -> bool {
!is_safe_needle(xs, Encoding::Utf8) && is_safe_needle(xs, Encoding::Single)
}

#[test]
fn opt_is_safe_needle_enforces_empty_newline_and_rfc_3629_utf_8() {
rt::testing::check(|| {
// Empty and newline-bearing needles are rejected in both encodings.
let empty: Bytes = Bytes::new();
assert!(!is_safe_needle(&empty, Encoding::Utf8));
assert!(!is_safe_needle(&empty, Encoding::Single));
assert!(!is_safe_needle(&[b'\n'], Encoding::Utf8));
assert!(!is_safe_needle(&[b'\n'], Encoding::Single));
assert!(!is_safe_needle(b"a\nb", Encoding::Utf8));
assert!(!is_safe_needle(b"a\nb", Encoding::Single));
// Valid ASCII, regex metacharacters, and NUL stay accepted by is_safe_needle
// (ERE metacharacter/NUL rejection happens in opt_is_pure_literal_ere).
assert!(is_safe_needle(b"ERR", Encoding::Utf8));
assert!(is_safe_needle(b"ERR", Encoding::Single));
assert!(is_safe_needle(&[0x00], Encoding::Utf8));
assert!(is_safe_needle(&[b'a', 0x00, b'b'], Encoding::Single));
assert!(is_safe_needle(b".^$*+?()[]{}|\\", Encoding::Utf8));
assert!(is_safe_needle(b".^$*+?()[]{}|\\", Encoding::Single));
assert!(!opt_is_pure_literal_ere(&[0x00]));
assert!(!opt_is_pure_literal_ere(b"a.b"));
// Valid 2/3/4-byte UTF-8, including RFC 3629 boundary code points.
assert!(is_safe_needle(&[0xc2, 0x80], Encoding::Utf8)); // U+0080
assert!(is_safe_needle(&[0xdf, 0xbf], Encoding::Utf8)); // U+07FF
assert!(is_safe_needle(&[0xe0, 0xa0, 0x80], Encoding::Utf8)); // U+0800
assert!(is_safe_needle(&[0xed, 0x9f, 0xbf], Encoding::Utf8)); // U+D7FF
assert!(is_safe_needle(&[0xee, 0x80, 0x80], Encoding::Utf8)); // U+E000
assert!(is_safe_needle(&[0xef, 0xbf, 0xbf], Encoding::Utf8)); // U+FFFF
assert!(is_safe_needle(&[0xf0, 0x90, 0x80, 0x80], Encoding::Utf8)); // U+10000
assert!(is_safe_needle(&[0xf4, 0x8f, 0xbf, 0xbf], Encoding::Utf8)); // U+10FFFF
// Valid ASCII and multi-byte needles past 32-byte and 64/67-byte validator thresholds.
let ascii_40: Bytes = t_repeat_bytes(b"a", 40);
let ascii_72: Bytes = t_repeat_bytes(b"b", 72);
let utf8_40: Bytes = t_repeat_bytes(&[0xc3, 0xa9], 20);
let utf8_72: Bytes = t_repeat_bytes(&[0xf0, 0x9f, 0x98, 0x80], 18);
let utf8_75: Bytes = t_repeat_bytes(&[0xe2, 0x82, 0xac], 25);
assert!(is_safe_needle(&ascii_40, Encoding::Utf8));
assert!(is_safe_needle(&ascii_72, Encoding::Utf8));
assert!(is_safe_needle(&utf8_40, Encoding::Utf8));
assert!(is_safe_needle(&utf8_72, Encoding::Utf8));
assert!(is_safe_needle(&utf8_75, Encoding::Utf8));
// Stray continuations and invalid single lead bytes.
assert!(t_utf8_only_invalid(&[0x80]));
assert!(t_utf8_only_invalid(&[0xbf]));
assert!(t_utf8_only_invalid(&[0xc0]));
assert!(t_utf8_only_invalid(&[0xc1]));
assert!(t_utf8_only_invalid(&[0xf5]));
assert!(t_utf8_only_invalid(&[0xff]));
// Truncated multi-byte sequences.
assert!(t_utf8_only_invalid(&[0xc2]));
assert!(t_utf8_only_invalid(&[0xe0, 0xa0]));
assert!(t_utf8_only_invalid(&[0xf0, 0x90, 0x80]));
assert!(t_utf8_only_invalid(&[b'a', 0xc3]));
// Overlong 2/3/4-byte forms.
assert!(t_utf8_only_invalid(&[0xc0, 0x80]));
assert!(t_utf8_only_invalid(&[0xc0, 0xaf]));
assert!(t_utf8_only_invalid(&[0xc1, 0xbf]));
assert!(t_utf8_only_invalid(&[0xe0, 0x80, 0x80]));
assert!(t_utf8_only_invalid(&[0xe0, 0x9f, 0xbf]));
assert!(t_utf8_only_invalid(&[0xf0, 0x80, 0x80, 0x80]));
assert!(t_utf8_only_invalid(&[0xf0, 0x8f, 0xbf, 0xbf]));
// Surrogates (U+D800, U+DFFF) and code points above U+10FFFF.
assert!(t_utf8_only_invalid(&[0xed, 0xa0, 0x80]));
assert!(t_utf8_only_invalid(&[0xed, 0xbf, 0xbf]));
assert!(t_utf8_only_invalid(&[0xf4, 0x90, 0x80, 0x80]));
assert!(t_utf8_only_invalid(&[0xf5, 0x80, 0x80, 0x80]));
// Non-continuation trailing bytes.
assert!(t_utf8_only_invalid(&[0xc2, 0x7f]));
assert!(t_utf8_only_invalid(&[0xe2, 0x82, 0x20]));
assert!(t_utf8_only_invalid(&[0xf0, 0x9f, 0x98, 0xc0]));
// Long needles (> 32 and > 64/67 bytes) with invalid UTF-8 or embedded newline.
let mut bad_40: Bytes = t_repeat_bytes(b"a", 40);
rt::push_bytes(&mut bad_40, &[0xed, 0xa0, 0x80]);
assert!(t_utf8_only_invalid(&bad_40));
let mut bad_mid_76: Bytes = t_repeat_bytes(b"a", 63);
rt::push_bytes(&mut bad_mid_76, &[0xed, 0xa0, 0x80]);
rt::push_bytes(&mut bad_mid_76, b"0123456789");
assert!(t_utf8_only_invalid(&bad_mid_76));
let mut bad_76: Bytes = t_repeat_bytes(&[0xc3, 0xa9], 36);
rt::push_bytes(&mut bad_76, &[0xf4, 0x90, 0x80, 0x80]);
assert!(t_utf8_only_invalid(&bad_76));
let mut trunc_70: Bytes = t_repeat_bytes(b"x", 70);
rt::push_byte(&mut trunc_70, 0xe2);
assert!(t_utf8_only_invalid(&trunc_70));
let mut nl_72: Bytes = t_repeat_bytes(&[0xc3, 0xa9], 36);
rt::push_byte(&mut nl_72, b'\n');
assert!(!is_safe_needle(&nl_72, Encoding::Utf8));
assert!(!is_safe_needle(&nl_72, Encoding::Single));
Ok(())
});
}

pub(crate) fn t_deep_chain_awk(depth: u64, leaf_body: &str, tail: &str) -> Str {
let mut buf: Bytes = Bytes::new();
for i in 0..depth {
rt::push_bytes(&mut buf, "function f".as_bytes());
rt::bytes::bytes_::push_u64(&mut buf, i);
rt::push_bytes(&mut buf, "(n){if(n>0)return f".as_bytes());
rt::bytes::bytes_::push_u64(&mut buf, i);
rt::push_bytes(&mut buf, "(n-1);".as_bytes());
if i + 1 == depth {
rt::push_bytes(&mut buf, leaf_body.as_bytes());
} else {
rt::push_bytes(&mut buf, "return f".as_bytes());
rt::bytes::bytes_::push_u64(&mut buf, i + 1);
rt::push_bytes(&mut buf, "(0)".as_bytes());
}
rt::push_bytes(&mut buf, "}\n".as_bytes());
}
rt::push_bytes(&mut buf, tail.as_bytes());
rt::text::from_utf8_lossy(&buf)
}

#[test]
fn opt_pass5_non_convergence_widens_reads_rec_effects_max_field_and_writes_specials() {
rt::testing::check(|| {
// 35-deep non-inlined chain reading $0 in END exceeds the 32-hop cap and must retain $0.
let src_rec: Str = t_deep_chain_awk(35, "return $0", "/hit/ { } END { print f0(0) }");
let p_rec: CompiledProg = t_parse_compile(&src_rec, &t_opts())?;
assert!(p_rec.end_reads_rec && p_rec.needs_nr_fnr);
let (cr, or_, er) = vt_run_balanced(&src_rec, "alpha\nbeta\n", false, false);
assert!(cr == 0 && or_ == "beta\n" && matches!(er, None));
// 35-deep chain reading only NR still fails closed on both reads_nr_fnr and reads_rec.
let src_nr: Str = t_deep_chain_awk(35, "return NR", "/hit/ { } END { print f0(0) }");
let p_nr: CompiledProg = t_parse_compile(&src_nr, &t_opts())?;
assert!(p_nr.needs_nr_fnr && p_nr.end_reads_rec);
// 35-deep chain writing $4 and FS widens effects, max_field, and writes_specials without
// setting EFF_SAFE_FORBIDDEN or activating an absent END rule.
let src_eff: Str = t_deep_chain_awk(35, "$4 = \"z\"; FS = \",\"; return 1", "f0(0) && /ERR/ { print }");
let p_eff: CompiledProg = t_parse_compile(&src_eff, &t_opts())?;
assert!(p_eff.needs_nr_fnr);
assert!(p_eff.main_effects.has(EFF_WRITES_FIELD));
assert!(p_eff.main_effects.has(EFF_MAY_CLOBBER_REC));
assert!(p_eff.main_effects.has(EFF_REBUILDS_REC0));
assert!(p_eff.main_effects.has(EFF_WRITES_SPECIAL));
assert!(!p_eff.main_effects.has(EFF_SAFE_FORBIDDEN));
assert_eq!(p_eff.main_max_field, 4);
assert!((p_eff.main_writes_specials & special_bit(SpecialVar::Fs)) != 0);
assert!(matches!(p_eff.may_skip, Prefilter::Any));
assert!(!p_eff.end_reads_rec);
// Prefilter must not skip a 35-deep impure predicate on a non-matching record.
let src_imp: Str = t_deep_chain_awk(35, "g++; return 1", "f0(0) && /ERR/ { print } END { print g }");
let (ci, oi, ei) = vt_run_balanced(&src_imp, "miss\n", false, false);
assert!(ci == 0 && oi == "1\n" && matches!(ei, None));
// Converged short pure chain stays precise.
let src_ok: Str = t_deep_chain_awk(3, "return 1", "f0(0) && /ERR/ { print } END { print 1 }");
let p_ok: CompiledProg = t_parse_compile(&src_ok, &t_opts())?;
assert!(!p_ok.needs_nr_fnr && !p_ok.end_reads_rec);
assert!(!p_ok.main_effects.has(EFF_WRITES_FIELD));
assert!(p_ok.main_max_field == 0 && p_ok.main_writes_specials == 0);
Ok(())
});
}

pub(crate) fn t_new_ir_func(name: &str, active: bool) -> IrFunc {
IrFunc { name: rt::owned(&name), active, n_params: 0, local_names: Vec::new(), local_map: rt::Map::<Str, u32>::new(), local_kinds: Vec::new(), n_i: 0, n_f: 0, n_v: 0, n_labels: 0, i_is_bool: Vec::new(), f_non_neg_zero: Vec::new(), v_ty: Vec::new(), insts: Vec::new(), effects: EffectMask::empty(), max_field: 0, writes_specials: 0, reads_nr_fnr: false, reads_rec: false, line: 1 }
}

pub(crate) fn t_new_opt_ctx() -> OptCtx {
let mut str_map: Map<Str, u32> = rt::Map::<Str, u32>::new();
let _ = str_map.put(Str::new(), 0);
OptCtx { opts: t_opts(), funcs: vec![t_new_ir_func("__begin", false), t_new_ir_func("__main", false), t_new_ir_func("__main_exact", false), t_new_ir_func("__end", false)], fn_map: rt::Map::<Str, u32>::new(), fn_is_rec: Vec::new(), global_names: Vec::new(), global_map: rt::Map::<Str, u32>::new(), global_kinds: Vec::new(), global_ty: Vec::new(), cli_vars: Vec::new(), global_arr_slot: Vec::new(), global_f_slot: Vec::new(), global_reads: Vec::new(), n_global_arr: 0, n_global_f: 0, i_consts: Vec::new(), f_consts: Vec::new(), str_blob: Bytes::new(), str_spans: vec![ByteSpan { off: 0, len: 0 }], str_map, fmt_plans: Vec::new(), regex_handles: Vec::new(), arg_lists: Vec::new(), call_metas: Vec::new(), sub_metas: Vec::new(), getline_metas: Vec::new(), num_loops: Vec::new(), num_loop_metas: Vec::new(), range_count: 0, range_state_globals: Vec::new(), main_exact_stmt: None, main_exact_is_default: false, main_exact_used: false, main_has_action: false, main_has_range: false, sym_local_off: Vec::new(), sym_may_be_arr: Vec::new(), i_map: rt::Map::<i64, u32>::new(), f_map: rt::Map::<u64, u32>::new() }
}

pub(crate) fn t_add_global(ctx: &mut OptCtx, name: &str, kind: SymKind) -> u32 {
let id: u32 = ctx.global_names.len() as u64 as u32;
ctx.global_names.push(rt::owned(&name));
let _ = ctx.global_map.put(rt::owned(&name), id);
ctx.global_kinds.push(kind);
ctx.global_ty.push(AwkType { bits: AWK_TY_UNINIT });
ctx.global_arr_slot.push(OPT_U32_SENTINEL);
ctx.global_f_slot.push(OPT_U32_SENTINEL);
ctx.global_reads.push(0);
id
}

pub(crate) fn t_add_v(f: &mut IrFunc, bits: u8) -> u32 {
let id: u32 = f.n_v;
f.n_v += 1;
f.v_ty.push(AwkType { bits });
id
}

pub(crate) fn t_add_i(f: &mut IrFunc) -> u32 {
let id: u32 = f.n_i;
f.n_i += 1;
f.i_is_bool.push(false);
id
}

pub(crate) fn t_add_local(f: &mut IrFunc, name: &str, kind: SymKind) -> u32 {
let id: u32 = f.local_names.len() as u64 as u32;
f.local_names.push(rt::owned(&name));
let _ = f.local_map.put(rt::owned(&name), id);
f.local_kinds.push(kind);
id
}

pub(crate) fn t_push_call_meta(ctx: &mut OptCtx, fn_idx: u32, args: Vec<IrCallArg>) -> u32 {
let id: u32 = ctx.call_metas.len() as u64 as u32;
ctx.call_metas.push(IrCallMeta { fn_idx, args, has_ret: false });
id
}

pub(crate) fn t_has_stl_slot(insts: &Vec<IrInst>, slot: u32) -> bool {
for i in 0..insts.len() as u64 {
if matches!(insts[i as usize].kind, IrKind::StL) && insts[i as usize].dst == slot {
return true;
}
}
false
}

#[test]
fn opt_pass4_local_reads_preserves_stl_read_by_local_arrlen() {
rt::testing::check(|| {
let mut ctx: OptCtx = t_new_opt_ctx();
let _ = t_add_global(&mut ctx, "g0", SymKind::Unknown);
let _ = t_add_global(&mut ctx, "g1", SymKind::Unknown);
let _ = t_add_global(&mut ctx, "g2", SymKind::Unknown);
let mut f: IrFunc = t_new_ir_func("f", true);
f.n_params = 3;
let l0: u32 = t_add_local(&mut f, "l0", SymKind::Unknown);
let l1: u32 = t_add_local(&mut f, "l1", SymKind::Unknown);
let l2: u32 = t_add_local(&mut f, "l2", SymKind::Unknown);
let v0: u32 = t_add_v(&mut f, AWK_TY_STR);
let i0: u32 = t_add_i(&mut f);
let i1: u32 = t_add_i(&mut f);
let i2: u32 = t_add_i(&mut f);
let s01: u32 = t_add_i(&mut f);
let s012: u32 = t_add_i(&mut f);
let soff: u32 = ctx.str_blob.len() as u64 as u32;
rt::push_bytes(&mut ctx.str_blob, "abcd".as_bytes());
let sid: u32 = ctx.str_spans.len() as u64 as u32;
ctx.str_spans.push(ByteSpan { off: soff, len: 4 });
f.insts = vec![mk_ir(IrKind::ConstS, 0, v0, sid, 0, 1), mk_ir(IrKind::StL, BANK_V, l0, v0, 0, 1), mk_ir(IrKind::StL, BANK_V, l1, v0, 0, 1), mk_ir(IrKind::StL, BANK_V, l2, v0, 0, 1), mk_ir(IrKind::ArrLen, ARR_KIND_LOCAL | 4, i0, l0, 0, 1), mk_ir(IrKind::ArrLen, ARR_KIND_LOCAL, i1, l1, 0, 1), mk_ir(IrKind::ArrLen, ARR_KIND_GLOBAL, i2, 2, 0, 1), mk_ir(IrKind::AddI, 0, s01, i0, i1, 1), mk_ir(IrKind::AddI, 0, s012, s01, i2, 1), mk_ir(IrKind::ExitProg, 1, 0, s012, 0, 1)];
let fi: u64 = ctx.funcs.len() as u64;
ctx.funcs.push(f);
count_global_reads(&mut ctx);
let _ = pass4_fold_func(&mut ctx, fi)?;
assert!(t_has_stl_slot(&ctx.funcs[fi as usize].insts, l0));
assert!(t_has_stl_slot(&ctx.funcs[fi as usize].insts, l1));
assert!(!t_has_stl_slot(&ctx.funcs[fi as usize].insts, l2));
let (cl, ol, el) = vt_run_balanced("function f(s) { s = \"abcd\"; return length(s) } function g(a) { a[1] = 10; a[2] = 20; return length(a) } BEGIN { print f(\"x\"), g(b) }", "", false, false);
assert!(cl == 0 && ol == "4 2\n" && matches!(el, None));
Ok(())
});
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TInlineSnap {
pub n_i: u32,
pub i_len: u64,
pub n_f: u32,
pub f_len: u64,
pub n_v: u32,
pub v_len: u64,
pub n_labels: u32,
pub out_len: u64,
pub al_len: u64,
pub cm_len: u64,
pub sm_len: u64,
pub gm_len: u64,
}

pub(crate) fn t_inline_snap(ctx: &OptCtx, caller_fi: u64, out: &Vec<IrInst>) -> TInlineSnap {
TInlineSnap { n_i: ctx.funcs[caller_fi as usize].n_i, i_len: ctx.funcs[caller_fi as usize].i_is_bool.len() as u64, n_f: ctx.funcs[caller_fi as usize].n_f, f_len: ctx.funcs[caller_fi as usize].f_non_neg_zero.len() as u64, n_v: ctx.funcs[caller_fi as usize].n_v, v_len: ctx.funcs[caller_fi as usize].v_ty.len() as u64, n_labels: ctx.funcs[caller_fi as usize].n_labels, out_len: out.len() as u64, al_len: ctx.arg_lists.len() as u64, cm_len: ctx.call_metas.len() as u64, sm_len: ctx.sub_metas.len() as u64, gm_len: ctx.getline_metas.len() as u64 }
}

pub(crate) fn t_make_inline_callee(n_params: u32, kinds: &[SymKind]) -> IrFunc {
let mut f: IrFunc = t_new_ir_func("callee", true);
f.n_params = n_params;
for p in 0..kinds.len() as u64 {
let _ = t_add_local(&mut f, &rt::text(&[&"p", &p]), kinds[p as usize]);
}
let _ = t_add_i(&mut f);
f.n_f = 1;
f.f_non_neg_zero.push(false);
let _ = t_add_v(&mut f, AWK_TY_ANY);
f.n_labels = 1;
f
}

#[test]
fn opt_inline_call_site_ignores_extra_args_past_n_params_and_leaves_state_untouched_on_reject() {
rt::testing::check(|| {
// 1. Non-user caller passing extra array arg beyond n_params must not match non-param local array.
let mut ctx1: OptCtx = t_new_opt_ctx();
let g_arr: u32 = t_add_global(&mut ctx1, "g_arr", SymKind::Array);
let caller1: u64 = FN_BEGIN as u64;
ctx1.funcs[caller1 as usize].active = true;
let cv1: u32 = t_add_v(&mut ctx1.funcs[caller1 as usize], AWK_TY_INT);
let mut callee1: IrFunc = t_make_inline_callee(1, &[SymKind::Scalar, SymKind::Array]);
callee1.insts = vec![mk_ir(IrKind::Ret, 3, 0, 0, 0, 1)];
ctx1.funcs.push(callee1);
let mid1: u32 = t_push_call_meta(&mut ctx1, 0, vec![IrCallArg { arg_kind: ARG_KIND_VREG, slot: cv1, snap: OPT_U32_SENTINEL }, IrCallArg { arg_kind: ARG_KIND_GLOBAL, slot: g_arr, snap: OPT_U32_SENTINEL }]);
let mut out1: Vec<IrInst> = vec![mk_ir(IrKind::Nop, 0, 0, 0, 0, 1)];
let snap1: TInlineSnap = t_inline_snap(&ctx1, caller1, &out1);
assert!(!inline_call_site(&mut ctx1, caller1, mk_ir(IrKind::CallFn, 0, OPT_U32_SENTINEL, 0, mid1, 1), &mut out1)?);
assert!(t_inline_snap(&ctx1, caller1, &out1) == snap1);
// 2. User caller: array param with invalid VREG arg leaves caller and out untouched.
let mut ctx2: OptCtx = t_new_opt_ctx();
let mut callee2: IrFunc = t_make_inline_callee(2, &[SymKind::Scalar, SymKind::Array]);
callee2.insts = vec![mk_ir(IrKind::Ret, 3, 0, 0, 0, 1)];
ctx2.funcs.push(callee2);
let mut ucaller2: IrFunc = t_new_ir_func("caller", true);
let cv2: u32 = t_add_v(&mut ucaller2, AWK_TY_INT);
let caller2: u64 = ctx2.funcs.len() as u64;
ctx2.funcs.push(ucaller2);
let mid2: u32 = t_push_call_meta(&mut ctx2, 0, vec![IrCallArg { arg_kind: ARG_KIND_VREG, slot: cv2, snap: OPT_U32_SENTINEL }, IrCallArg { arg_kind: ARG_KIND_VREG, slot: cv2, snap: OPT_U32_SENTINEL }]);
let mut out2: Vec<IrInst> = vec![mk_ir(IrKind::Nop, 0, 0, 0, 0, 1)];
let snap2: TInlineSnap = t_inline_snap(&ctx2, caller2, &out2);
assert!(!inline_call_site(&mut ctx2, caller2, mk_ir(IrKind::CallFn, 0, OPT_U32_SENTINEL, 0, mid2, 1), &mut out2)?);
assert!(t_inline_snap(&ctx2, caller2, &out2) == snap2);
// 3. Scalar param with invalid ARGV arg leaves caller and out untouched.
let mut ctx3: OptCtx = t_new_opt_ctx();
let caller3: u64 = FN_BEGIN as u64;
ctx3.funcs[caller3 as usize].active = true;
let cv3: u32 = t_add_v(&mut ctx3.funcs[caller3 as usize], AWK_TY_INT);
let mut callee3: IrFunc = t_make_inline_callee(2, &[SymKind::Scalar, SymKind::Scalar]);
callee3.insts = vec![mk_ir(IrKind::Ret, 3, 0, 0, 0, 1)];
ctx3.funcs.push(callee3);
let mid3: u32 = t_push_call_meta(&mut ctx3, 0, vec![IrCallArg { arg_kind: ARG_KIND_VREG, slot: cv3, snap: OPT_U32_SENTINEL }, IrCallArg { arg_kind: ARG_KIND_ARGV, slot: 0, snap: OPT_U32_SENTINEL }]);
let mut out3: Vec<IrInst> = vec![mk_ir(IrKind::Nop, 0, 0, 0, 0, 1)];
let snap3: TInlineSnap = t_inline_snap(&ctx3, caller3, &out3);
assert!(!inline_call_site(&mut ctx3, caller3, mk_ir(IrKind::CallFn, 0, OPT_U32_SENTINEL, 0, mid3, 1), &mut out3)?);
assert!(t_inline_snap(&ctx3, caller3, &out3) == snap3);
// 4. Callee with PrintArgs + EnterNumLoop leaves caller, out, and arg_lists untouched.
let mut ctx4: OptCtx = t_new_opt_ctx();
let caller4: u64 = FN_BEGIN as u64;
ctx4.funcs[caller4 as usize].active = true;
let cv4: u32 = t_add_v(&mut ctx4.funcs[caller4 as usize], AWK_TY_INT);
let al4: u32 = ctx4.arg_lists.len() as u64 as u32;
ctx4.arg_lists.push(IrArgList { regs: vec![0] });
let mut callee4: IrFunc = t_make_inline_callee(1, &[SymKind::Scalar]);
callee4.insts = vec![mk_ir(IrKind::PrintArgs, RedirKind::None.bytecode_tag(), 0, al4, 0, 1), mk_ir(IrKind::EnterNumLoop, 0, 0, 0, 0, 1)];
ctx4.funcs.push(callee4);
let mid4: u32 = t_push_call_meta(&mut ctx4, 0, vec![IrCallArg { arg_kind: ARG_KIND_VREG, slot: cv4, snap: OPT_U32_SENTINEL }]);
let mut out4: Vec<IrInst> = vec![mk_ir(IrKind::Nop, 0, 0, 0, 0, 1)];
let snap4: TInlineSnap = t_inline_snap(&ctx4, caller4, &out4);
assert!(!inline_call_site(&mut ctx4, caller4, mk_ir(IrKind::CallFn, 0, OPT_U32_SENTINEL, 0, mid4, 1), &mut out4)?);
assert!(t_inline_snap(&ctx4, caller4, &out4) == snap4);
// 5. Callee with SubOp targeting a vreg-promoted local leaves caller and out untouched.
let mut ctx5: OptCtx = t_new_opt_ctx();
let caller5: u64 = FN_BEGIN as u64;
ctx5.funcs[caller5 as usize].active = true;
let cv5: u32 = t_add_v(&mut ctx5.funcs[caller5 as usize], AWK_TY_STR);
let sm5: u32 = ctx5.sub_metas.len() as u64 as u32;
ctx5.sub_metas.push(IrSubMeta { pat_is_vreg: false, pat_slot: 0, repl_vreg: 0, tgt_kind: TGT_LOCAL_V, tgt_slot: 0, key_vreg: 0, arr_kind: 0 });
let mut callee5: IrFunc = t_make_inline_callee(1, &[SymKind::Scalar]);
callee5.insts = vec![mk_ir(IrKind::SubOp, 0, 0, sm5, 0, 1)];
ctx5.funcs.push(callee5);
let mid5: u32 = t_push_call_meta(&mut ctx5, 0, vec![IrCallArg { arg_kind: ARG_KIND_VREG, slot: cv5, snap: OPT_U32_SENTINEL }]);
let mut out5: Vec<IrInst> = vec![mk_ir(IrKind::Nop, 0, 0, 0, 0, 1)];
let snap5: TInlineSnap = t_inline_snap(&ctx5, caller5, &out5);
assert!(!inline_call_site(&mut ctx5, caller5, mk_ir(IrKind::CallFn, 0, OPT_U32_SENTINEL, 0, mid5, 1), &mut out5)?);
assert!(t_inline_snap(&ctx5, caller5, &out5) == snap5);
// 6. Positive contrast: extra arg still evaluates, scalar callee inlines, and non-param scalar gets ConstU.
let src_ok: Str = Str::lit("function f(a) { return a + 1 } BEGIN { print f(41, x = 9), x }");
let p_ok: CompiledProg = t_parse_compile(&src_ok, &t_opts())?;
assert_eq!(t_count_op(&p_ok, Op::CallFn), 0);
let (co, oo, eo) = vt_run_balanced(&src_ok, "", false, false);
assert!(co == 0 && oo == "42 9\n" && matches!(eo, None));
let (cu, ou, eu) = vt_run_balanced("function f(a, tmp) { tmp[1] = a; return tmp[1] } function g() { return f(7) } BEGIN { print g() }", "", false, false);
assert!(cu == 0 && ou == "7\n" && matches!(eu, None));
let mut ctx6: OptCtx = t_new_opt_ctx();
let caller6: u64 = FN_BEGIN as u64;
ctx6.funcs[caller6 as usize].active = true;
let cv6a: u32 = t_add_v(&mut ctx6.funcs[caller6 as usize], AWK_TY_INT);
let cv6b: u32 = t_add_v(&mut ctx6.funcs[caller6 as usize], AWK_TY_INT);
let mut callee6: IrFunc = t_make_inline_callee(1, &[SymKind::Scalar, SymKind::Scalar]);
callee6.insts = vec![mk_ir(IrKind::Ret, 3, 0, 0, 0, 1)];
ctx6.funcs.push(callee6);
let mid6: u32 = t_push_call_meta(&mut ctx6, 0, vec![IrCallArg { arg_kind: ARG_KIND_VREG, slot: cv6a, snap: OPT_U32_SENTINEL }, IrCallArg { arg_kind: ARG_KIND_VREG, slot: cv6b, snap: OPT_U32_SENTINEL }]);
let mut out6: Vec<IrInst> = Vec::new();
assert!(inline_call_site(&mut ctx6, caller6, mk_ir(IrKind::CallFn, 0, OPT_U32_SENTINEL, 0, mid6, 1), &mut out6)?);
assert!(out6.len() >= 2 && matches!(out6[0].kind, IrKind::MovV) && out6[0].a == cv6a && matches!(out6[1].kind, IrKind::ConstU));
Ok(())
});
}

#[test]
fn opt_concat_load_take_emits_move_flags_and_preserves_numeric_global_unboxing() {
rt::testing::check(|| {
let p_cat = t_parse_compile("{ s = s $1 \"\\n\" } END { print length(s) }", &t_opts())?;
let mut ldg_takes = 0u64;
let mut cat_takes = 0u64;
for &ins in p_cat.code.iter() {
if ins.op == Op::LdG.bytecode_tag() && (ins.flags & LOAD_TAKE) != 0 {
ldg_takes += 1;
}
if ins.op == Op::ConcatTake.bytecode_tag() && (ins.flags & 1) != 0 {
cat_takes += 1;
}
}
assert!(ldg_takes >= 1);
assert!(cat_takes >= 2);
let p_in = t_parse_compile("function join(n,  i, r) { for (i = 1; i <= n; i++) r = r a[i]; return r } { a[NR] = $1 } END { print length(join(NR)) }", &t_opts())?;
assert_eq!(t_count_op(&p_in, Op::CallFn), 0);
let mut in_cat_takes = 0u64;
if let Some(end_r) = p_in.end_rule {
for pc in end_r.entry_pc as u64..end_r.end_pc as u64 {
let ins = p_in.code[pc as usize];
if ins.op == Op::ConcatTake.bytecode_tag() && (ins.flags & 1) != 0 {
in_cat_takes += 1;
}
}
}
assert!(in_cat_takes >= 1);
let p_rec = t_parse_compile("function join(n, sep,  i, r) { if (n < 0) return join(n + 1, sep); for (i = 1; i <= n; i++) r = r sep a[i]; return r } { a[NR] = $1 } END { print length(join(NR, \",\")) }", &t_opts())?;
let mut ldl_takes = 0u64;
for &ins in p_rec.code.iter() {
if ins.op == Op::LdL.bytecode_tag() && (ins.flags & LOAD_TAKE) != 0 {
ldl_takes += 1;
}
}
assert!(ldl_takes >= 1);
let num_src = "{ n += $1 } END { s = n \"x\"; n = 0; print s }";
let p_num = t_parse_compile(num_src, &t_opts())?;
let mut num_ldg_takes = 0u64;
for &ins in p_num.code.iter() {
if ins.op == Op::LdG.bytecode_tag() && (ins.flags & LOAD_TAKE) != 0 {
num_ldg_takes += 1;
}
}
assert_eq!(num_ldg_takes, 0);
let mut n_unboxed = false;
for i in 0..p_num.global_names.len() as u64 {
if p_num.global_names[i as usize] == "n" {
n_unboxed = p_num.global_f_slot[i as usize] != OPT_U32_SENTINEL;
}
}
assert!(n_unboxed);
let (cn, on, en) = vt_run_balanced(num_src, "2\n3\n", false, false);
assert!(cn == 0 && on == "5x\n" && matches!(en, None));
Ok(())
});
}
