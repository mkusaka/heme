//! `apps/bawk2/opt/prefilter.blood`.
use crate::*;

// ─── Pass 7: Sound Prefilter (`may_skip` vs `guard_equivalent`) ──────────────
pub(crate) fn is_rec0_expr(ast: &ProgramAst, eid: ExprId) -> bool {
let ue: ExprId = unwrap_group(ast, eid);
match &ast.exprs[ue.raw as u64 as usize] {
ExprNode::Field(expr) => matches!(expr_const_field(ast, *expr), Some(k) if k == 0),
_ => false,
}
}

pub(crate) fn is_num_lit_eq(ast: &ProgramAst, eid: ExprId, want: f64) -> bool {
let ue: ExprId = unwrap_group(ast, eid);
match &ast.exprs[ue.raw as u64 as usize] {
ExprNode::NumLit(val) => *val == want,
_ => false,
}
}

pub(crate) fn opt_is_pure_literal_ere(pat: &[u8]) -> bool {
if pat.is_empty() {
return false;
}
for i in 0..pat.len() as u64 {
let b: u8 = pat[i as usize];
if b == 0 || b == b'\n' || b == b'.' || b == b'^' || b == b'$' || b == b'*' || b == b'+' || b == b'?' || b == b'(' || b == b')' || b == b'[' || b == b']' || b == b'{' || b == b'}' || b == b'\\' || b == b'|' {
return false;
}
}
true
}

pub(crate) fn is_safe_needle(xs: &[u8], enc: Encoding) -> bool {
if xs.is_empty() || bytes_contains_byte(xs, b'\n') {
return false;
}
if matches!(enc, Encoding::Utf8) && !rt::bytes::is_valid_utf8(xs) {
return false;
}
true
}

pub(crate) fn pf_into_inexact(pf: Prefilter) -> Prefilter {
match pf {
Prefilter::ReqLit { needle, .. } => Prefilter::ReqLit { needle, exact: false },
Prefilter::AnyOf { needles, .. } => Prefilter::AnyOf { needles, exact: false },
other => other,
}
}

#[inline]
pub(crate) fn pf_from_all(mut out: Vec<Bytes>, exact: bool) -> (Prefilter, bool) {
if out.is_empty() {
return (Prefilter::Any, false);
}
if out.len() == 1 {
let needle = std::mem::replace(&mut out[0], Bytes::new());
return (Prefilter::ReqLit { needle, exact }, exact);
}
(Prefilter::All(out), false)
}

#[inline]
pub(crate) fn pf_from_any(mut out: Vec<Bytes>, exact: bool) -> (Prefilter, bool) {
if out.len() == 1 {
let needle = std::mem::replace(&mut out[0], Bytes::new());
return (Prefilter::ReqLit { needle, exact }, exact);
}
(Prefilter::AnyOf { needles: out, exact }, exact)
}

pub(crate) fn pf_sanitize(pf: Prefilter, enc: Encoding) -> (Prefilter, bool) {
match pf {
Prefilter::Any => (Prefilter::Any, false),
Prefilter::Never => (Prefilter::Never, true),
Prefilter::ReqLit { needle, exact } => {
if is_safe_needle(&needle, enc) {
(Prefilter::ReqLit { needle, exact }, exact)
} else {
(Prefilter::Any, false)
}
},
Prefilter::All(needles) => {
let mut out: Vec<Bytes> = Vec::new();
for n in needles {
if (out.len() as u64) < OPT_PF_MAX_ALL && is_safe_needle(&n, enc) {
out.push(n);
}
}
pf_from_all(out, false)
},
Prefilter::AnyOf { needles, exact } => {
if needles.is_empty() || needles.len() as u64 > OPT_PF_MAX_ANY {
return (Prefilter::Any, false);
}
for i in 0..needles.len() as u64 {
if !is_safe_needle(&needles[i as usize], enc) {
return (Prefilter::Any, false);
}
}
pf_from_any(needles, exact)
},
}
}

pub(crate) fn pf_regex(pat: &[u8], opts: &CompileOpts) -> (Prefilter, bool) {
let raw: Prefilter = extract_regex_prefilter(pat, opts.enc, opts.posix_mode);
if !matches!(raw, Prefilter::Any) {
return pf_sanitize(raw, opts.enc);
}
if opt_is_pure_literal_ere(pat) && is_safe_needle(pat, opts.enc) {
return (Prefilter::ReqLit { needle: opt_bytes_copy(pat), exact: true }, true);
}
(Prefilter::Any, false)
}

pub(crate) fn push_unique_needle(dst: &mut Vec<Bytes>, needle: Bytes, cap: u64) -> bool {
for i in 0..dst.len() as u64 {
if rt::bytes::eq(&dst[i as usize], &needle) {
return true;
}
}
if dst.len() as u64 >= cap {
return false;
}
dst.push(needle);
true
}

pub(crate) fn pf_push_needles(out: &mut Vec<Bytes>, p: Prefilter, is_join: bool, cap: u64, all_fit: &mut bool) -> bool {
match p {
Prefilter::ReqLit { needle, .. } => {
if !push_unique_needle(out, needle, cap) {
*all_fit = false;
}
true
},
Prefilter::All(needles) => {
if is_join {
return false;
}
for n in needles {
if !push_unique_needle(out, n, cap) {
*all_fit = false;
}
}
true
},
Prefilter::AnyOf { needles, .. } => {
if !is_join {
return false;
}
for n in needles {
if !push_unique_needle(out, n, cap) {
*all_fit = false;
break;
}
}
true
},
_ => false,
}
}

pub(crate) fn pf_meet(a: Prefilter, ea: bool, b: Prefilter, eb: bool) -> (Prefilter, bool) {
if matches!(a, Prefilter::Never) || matches!(b, Prefilter::Never) {
return (Prefilter::Never, true);
}
if matches!(a, Prefilter::Any) {
return (pf_into_inexact(b), false);
}
if matches!(b, Prefilter::Any) || matches!(a, Prefilter::AnyOf { .. }) {
return (pf_into_inexact(a), false);
}
let mut out: Vec<Bytes> = Vec::new();
let mut all_fit: bool = true;
if !pf_push_needles(&mut out, a, false, OPT_PF_MAX_ALL, &mut all_fit) {
all_fit = false;
}
if !pf_push_needles(&mut out, b, false, OPT_PF_MAX_ALL, &mut all_fit) {
all_fit = false;
}
pf_from_all(out, ea && eb && all_fit)
}

pub(crate) fn pf_join(a: Prefilter, ea: bool, b: Prefilter, eb: bool) -> (Prefilter, bool) {
if matches!(a, Prefilter::Never) {
return (b, eb);
}
if matches!(b, Prefilter::Never) {
return (a, ea);
}
if matches!(a, Prefilter::Any) || matches!(b, Prefilter::Any) {
return (Prefilter::Any, false);
}
let mut out: Vec<Bytes> = Vec::new();
let mut ok: bool = true;
if !pf_push_needles(&mut out, a, true, OPT_PF_MAX_ANY, &mut ok) || !ok {
return (Prefilter::Any, false);
}
if !pf_push_needles(&mut out, b, true, OPT_PF_MAX_ANY, &mut ok) || !ok {
return (Prefilter::Any, false);
}
pf_from_any(out, ea && eb)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CallPurity {
/// Pre-Pass-2 candidate check: skips uninitialized `effects`; `pass7_prefilter` re-checks.
Optimistic,
/// Post-Pass-5 soundness check: requires `EFF_IMPURE_PREFILTER` clear on declared callees.
FromEffects,
}

pub(crate) fn ast_expr_is_pure(ast: &ProgramAst, ctx: &OptCtx, root: ExprId, purity: CallPurity) -> bool {
let mut st: Vec<u32> = vec![root.raw];
while !st.is_empty() {
let id: u32 = st[st.len() - 1];
st.truncate(st.len() - 1);
match &ast.exprs[id as u64 as usize] {
ExprNode::NumLit(..) | ExprNode::StrLit(..) | ExprNode::RegexLit(..) | ExprNode::Var(..) => {},
ExprNode::Group(expr) | ExprNode::Unary { expr, .. } => st.push(expr.raw),
ExprNode::Field(expr) => {
if matches!(expr_const_field(ast, *expr), None) {
return false;
}
},
ExprNode::Binary { op, lhs, rhs } => {
if matches!(*op, BinOp::Div) || matches!(*op, BinOp::Mod) || matches!(*op, BinOp::Pow) {
return false;
}
if matches!(*op, BinOp::Match) || matches!(*op, BinOp::NotMatch) {
let ur: ExprId = unwrap_group(ast, *rhs);
if !matches!(ast.exprs[ur.raw as u64 as usize], ExprNode::RegexLit(..)) {
return false;
}
}
st.push(lhs.raw);
st.push(rhs.raw);
},
ExprNode::Rel { lhs, rhs, .. } => {
st.push(lhs.raw);
st.push(rhs.raw);
},
ExprNode::InArray { keys, .. } => {
for i in 0..keys.len() as u64 {
st.push(keys[i as usize].raw);
}
},
ExprNode::Ternary { cond, then_e, else_e } => {
st.push(cond.raw);
st.push(then_e.raw);
st.push(else_e.raw);
},
ExprNode::Builtin { func, args } => {
// `match()` mutates RSTART/RLENGTH even on miss -> unconditionally impure!
let ok: bool = match *func {
BuiltinFn::Atan2 | BuiltinFn::Cos | BuiltinFn::Sin | BuiltinFn::Exp | BuiltinFn::Int | BuiltinFn::Index | BuiltinFn::Length | BuiltinFn::Substr | BuiltinFn::Tolower | BuiltinFn::Toupper => true,
_ => false,
};
if !ok {
return false;
}
for i in 0..args.len() as u64 {
st.push(args[i as usize].raw);
}
},
ExprNode::Call { name, args } => {
match ctx.fn_map.lookup_str(name) {
Some(u) => {
if matches!(purity, CallPurity::FromEffects) {
let cfi = FN_USER_BASE as u64 + u as u64;
if (ctx.funcs[cfi as usize].effects.bits & EFF_IMPURE_PREFILTER) != 0 {
return false;
}
}
},
None => return false,
}
for i in 0..args.len() as u64 {
st.push(args[i as usize].raw);
}
},
ExprNode::Index { .. } | ExprNode::Assign { .. } | ExprNode::Incr { .. } | ExprNode::Getline { .. } => return false,
}
}
true
}

pub(crate) fn ast_var_mutates_rec(name: &str) -> bool {
let Some(sv) = classify_special_var(name) else {
return false;
};
spec_write_clobbers_rec(sv.bytecode_tag() as u32)
}

pub(crate) fn ast_target_mutates_rec(ast: &ProgramAst, target: ExprId) -> bool {
let ut = unwrap_group(ast, target);
match &ast.exprs[ut.raw as u64 as usize] {
ExprNode::Field(..) => true,
ExprNode::Var(name) => ast_var_mutates_rec(name),
_ => false,
}
}

pub(crate) fn ast_stmt_mutates_rec(ast: &ProgramAst, ctx: &OptCtx, root: StmtId, purity: CallPurity) -> bool {
let mut sst: Vec<u32> = vec![root.raw];
let mut est: Vec<u32> = Vec::new();
while !sst.is_empty() {
let sid: u32 = sst[sst.len() - 1];
sst.truncate(sst.len() - 1);
match &ast.stmts[sid as u64 as usize] {
StmtNode::Empty | StmtNode::Break | StmtNode::Continue | StmtNode::Next | StmtNode::Nextfile | StmtNode::DeleteAll(..) => {},
StmtNode::Expr(expr) => est.push(expr.raw),
StmtNode::Block(stmts) => {
for i in 0..stmts.len() as u64 {
sst.push(stmts[i as usize].raw);
}
},
StmtNode::Print { args, target, .. } => {
for i in 0..args.len() as u64 {
est.push(args[i as usize].raw);
}
if let Some(t) = *target {
est.push(t.raw);
}
},
StmtNode::If { cond, then_s, else_s } => {
est.push(cond.raw);
sst.push(then_s.raw);
if let Some(e) = *else_s {
sst.push(e.raw);
}
},
StmtNode::While { cond, body } | StmtNode::DoWhile { body, cond } => {
est.push(cond.raw);
sst.push(body.raw);
},
StmtNode::For { init, cond, post, body } => {
if let Some(s) = *init {
sst.push(s.raw);
}
if let Some(e) = *cond {
est.push(e.raw);
}
if let Some(s) = *post {
sst.push(s.raw);
}
sst.push(body.raw);
},
StmtNode::ForIn { var_name, body, .. } => {
if ast_var_mutates_rec(var_name) {
return true;
}
sst.push(body.raw);
},
StmtNode::DeleteElem { keys, .. } => {
for i in 0..keys.len() as u64 {
est.push(keys[i as usize].raw);
}
},
StmtNode::Exit(code) => {
if let Some(e) = *code {
est.push(e.raw);
}
},
StmtNode::Return(val) => {
if let Some(e) = *val {
est.push(e.raw);
}
},
}
}
while !est.is_empty() {
let eid: u32 = est[est.len() - 1];
est.truncate(est.len() - 1);
match &ast.exprs[eid as u64 as usize] {
ExprNode::NumLit(..) | ExprNode::StrLit(..) | ExprNode::RegexLit(..) | ExprNode::Var(..) => {},
ExprNode::Field(expr) | ExprNode::Group(expr) | ExprNode::Unary { expr, .. } => est.push(expr.raw),
ExprNode::Binary { lhs, rhs, .. } | ExprNode::Rel { lhs, rhs, .. } => {
est.push(lhs.raw);
est.push(rhs.raw);
},
ExprNode::Index { keys, .. } | ExprNode::InArray { keys, .. } => {
for i in 0..keys.len() as u64 {
est.push(keys[i as usize].raw);
}
},
ExprNode::Ternary { cond, then_e, else_e } => {
est.push(cond.raw);
est.push(then_e.raw);
est.push(else_e.raw);
},
ExprNode::Assign { target, rhs, .. } => {
if ast_target_mutates_rec(ast, *target) {
return true;
}
est.push(target.raw);
est.push(rhs.raw);
},
ExprNode::Incr { target, .. } => {
if ast_target_mutates_rec(ast, *target) {
return true;
}
est.push(target.raw);
},
ExprNode::Builtin { func, args } => {
if (matches!(*func, BuiltinFn::Sub) || matches!(*func, BuiltinFn::Gsub)) && (args.len() < 3 || ast_target_mutates_rec(ast, args[2])) {
return true;
}
for i in 0..args.len() as u64 {
est.push(args[i as usize].raw);
}
},
ExprNode::Call { name, args } => {
match ctx.fn_map.lookup_str(name) {
Some(u) => {
if matches!(purity, CallPurity::FromEffects) {
let cfi = FN_USER_BASE as u64 + u as u64;
if (ctx.funcs[cfi as usize].effects.bits & EFF_CLOBBER_REC_MASK) != 0 {
return true;
}
}
},
None => return true,
}
for i in 0..args.len() as u64 {
est.push(args[i as usize].raw);
}
},
ExprNode::Getline { .. } => return true,
}
}
false
}

pub(crate) fn safe_str_lit(ast: &ProgramAst, eid: ExprId, enc: Encoding) -> Option<Bytes> {
let ue: ExprId = unwrap_group(ast, eid);
if let ExprNode::StrLit(bytes) = &ast.exprs[ue.raw as u64 as usize] && is_safe_needle(bytes, enc) {
return Some(opt_bytes_copy(bytes));
}
None
}

pub(crate) fn match_index_rec0_lit(ast: &ProgramAst, eid: ExprId, enc: Encoding) -> Option<Bytes> {
let ue: ExprId = unwrap_group(ast, eid);
let ExprNode::Builtin { func: BuiltinFn::Index, args } = &ast.exprs[ue.raw as u64 as usize] else {
return None;
};
if args.len() != 2 || !is_rec0_expr(ast, args[0]) {
return None;
}
safe_str_lit(ast, args[1], enc)
}

pub(crate) fn is_pos_index_cmp(ast: &ProgramAst, op: RelOp, lit: ExprId) -> bool {
match op {
RelOp::Gt | RelOp::Ne => is_num_lit_eq(ast, lit, 0.0),
RelOp::Ge => is_num_lit_eq(ast, lit, 1.0),
_ => false,
}
}

pub(crate) fn extract_expr_pf(ast: &ProgramAst, ctx: &OptCtx, eid: ExprId, purity: CallPurity) -> (Prefilter, bool) {
extract_expr_pf_d(ast, ctx, eid, purity, 0)
}

pub(crate) fn extract_expr_pf_d(ast: &ProgramAst, ctx: &OptCtx, eid: ExprId, purity: CallPurity, depth: u32) -> (Prefilter, bool) {
if depth > 128 {
return (Prefilter::Any, false);
}
let ue: ExprId = unwrap_group(ast, eid);
match &ast.exprs[ue.raw as u64 as usize] {
ExprNode::NumLit(val) => {
if *val == 0.0 {
(Prefilter::Never, true)
} else {
(Prefilter::Any, false)
}
},
ExprNode::StrLit(bytes) => {
if bytes.is_empty() {
(Prefilter::Never, true)
} else {
(Prefilter::Any, false)
}
},
ExprNode::RegexLit(pat) => pf_regex(pat, &ctx.opts),
ExprNode::Builtin { .. } => match match_index_rec0_lit(ast, ue, ctx.opts.enc) {
Some(b) => (Prefilter::ReqLit { needle: b, exact: true }, true),
None => (Prefilter::Any, false),
},
ExprNode::Rel { op, lhs, rhs } => {
// index($0, lit) > 0 | != 0 | >= 1 (and symmetric forms)
if is_pos_index_cmp(ast, *op, *rhs) {
if let Some(b) = match_index_rec0_lit(ast, *lhs, ctx.opts.enc) {
return (Prefilter::ReqLit { needle: b, exact: true }, true);
}
}
if is_pos_index_cmp(ast, flip_rel_op(*op), *lhs) {
if let Some(b) = match_index_rec0_lit(ast, *rhs, ctx.opts.enc) {
return (Prefilter::ReqLit { needle: b, exact: true }, true);
}
}
// $0 == "lit" or "lit" == $0 -> may_skip = ReqLit(lit), guard_equivalent = false
if matches!(*op, RelOp::Eq) {
let lit_e: Option<ExprId> = if is_rec0_expr(ast, *lhs) {
Some(*rhs)
} else if is_rec0_expr(ast, *rhs) {
Some(*lhs)
} else {
None
};
if let Some(le) = lit_e && let Some(b) = safe_str_lit(ast, le, ctx.opts.enc) {
return (Prefilter::ReqLit { needle: b, exact: false }, false);
}
}
(Prefilter::Any, false)
},
ExprNode::Binary { op, lhs, rhs } => {
if matches!(*op, BinOp::Match) {
let ul: ExprId = unwrap_group(ast, *lhs);
if let ExprNode::Field(fe) = &ast.exprs[ul.raw as u64 as usize] && let Some(fk) = expr_const_field(ast, *fe) {
let ur: ExprId = unwrap_group(ast, *rhs);
if let ExprNode::RegexLit(pat) = &ast.exprs[ur.raw as u64 as usize] {
let (pf, ex) = pf_regex(pat, &ctx.opts);
if fk == 0 {
return (pf, ex);
}
return (pf_into_inexact(pf), false);
}
}
return (Prefilter::Any, false);
}
if matches!(*op, BinOp::And) {
let (pl, el) = extract_expr_pf_d(ast, ctx, *lhs, purity, depth + 1);
if !ast_expr_is_pure(ast, ctx, *lhs, purity) || !ast_expr_is_pure(ast, ctx, *rhs, purity) {
return (pl, false);
}
let (pr, er) = extract_expr_pf_d(ast, ctx, *rhs, purity, depth + 1);
return pf_meet(pl, el, pr, er);
}
if matches!(*op, BinOp::Or) {
if !ast_expr_is_pure(ast, ctx, *rhs, purity) || !ast_expr_is_pure(ast, ctx, *lhs, purity) {
return (Prefilter::Any, false);
}
let (pl, el) = extract_expr_pf_d(ast, ctx, *lhs, purity, depth + 1);
let (pr, er) = extract_expr_pf_d(ast, ctx, *rhs, purity, depth + 1);
return pf_join(pl, el, pr, er);
}
(Prefilter::Any, false)
},
_ => (Prefilter::Any, false),
}
}

pub(crate) fn unwrap_single_stmt(ast: &ProgramAst, sid: StmtId) -> StmtId {
let mut cur: StmtId = sid;
loop {
match &ast.stmts[cur.raw as u64 as usize] {
StmtNode::Block(stmts) => {
if stmts.len() != 1 {
return cur;
}
cur = stmts[0];
},
StmtNode::If { cond, then_s, else_s } => {
let uc: ExprId = unwrap_group(ast, *cond);
let ExprNode::NumLit(val) = &ast.exprs[uc.raw as u64 as usize] else {
return cur;
};
if *val != 0.0 {
cur = *then_s;
} else if let Some(es) = *else_s {
cur = es;
} else {
return cur;
}
},
_ => return cur,
}
}
}

pub(crate) fn analyze_prefilter(ast: &ProgramAst, ctx: &mut OptCtx, purity: CallPurity) -> (Prefilter, bool) {
let nr: u64 = ast.rules.len() as u64;
if nr == 0 || ctx.main_has_range {
return (Prefilter::Any, false);
}
let mut acc: Prefilter = Prefilter::Never;
let mut acc_exact: bool = true;
for i in 0..nr {
let rule: RuleAst = ast.rules[i as usize];
let (cond, body) = match rule.pat {
RulePattern::Range { .. } => return (Prefilter::Any, false),
RulePattern::Single(pat) => (pat, rule.action),
RulePattern::Always => {
let Some(sid) = rule.action else {
return (Prefilter::Any, false);
};
let us: StmtId = unwrap_single_stmt(ast, sid);
let StmtNode::If { cond, then_s, else_s: None } = &ast.stmts[us.raw as u64 as usize] else {
return (Prefilter::Any, false);
};
(*cond, Some(*then_s))
},
};
let pure: bool = ast_expr_is_pure(ast, ctx, cond, purity);
let (rp, re) = extract_expr_pf(ast, ctx, cond, purity);
if !pure && matches!(rp, Prefilter::Any) {
return (Prefilter::Any, false);
}
let (np, ne) = pf_join(acc, acc_exact, rp, re && pure);
acc = np;
acc_exact = ne;
if nr == 1 {
ctx.main_exact_stmt = body;
ctx.main_exact_is_default = matches!(body, None);
} else if i + 1 < nr {
if !pure {
return (Prefilter::Any, false);
}
if let Some(sid) = body && ast_stmt_mutates_rec(ast, ctx, sid, purity) {
return (Prefilter::Any, false);
}
}
}
let guard_eq: bool = nr == 1 && acc_exact && (match &acc {
Prefilter::ReqLit { exact, .. } | Prefilter::AnyOf { exact, .. } => *exact,
_ => false,
});
(acc, guard_eq)
}

/// Lowers a single-rule `FN_MAIN_EXACT` candidate before Pass 2 so it runs once through the
/// canonical Passes 2-6; `pass7_prefilter` verifies callee effects and drops rejected candidates.
pub(crate) fn pass1_lower_main_exact(ast: &ProgramAst, ctx: &mut OptCtx, re_cache: &mut RegexCache) -> Result<(), CompileError> {
if ast.rules.len() != 1 || ctx.main_has_range {
return Ok(());
}
let (_, candidate) = analyze_prefilter(ast, ctx, CallPurity::Optimistic);
if !candidate {
return Ok(());
}
let fi = FN_MAIN_EXACT as u64;
ctx.funcs[fi as usize].active = true;
let mut stack: Vec<Task> = Vec::new();
if ctx.main_exact_is_default {
stack.push(Task::PrintDone { is_printf: false, argc: 0, redir: RedirKind::None, has_tgt: false, fmt_eid: 0, has_fmt_eid: false, line: ast.rules[0].line });
} else if let Some(sid) = ctx.main_exact_stmt {
stack.push(Task::Stmt(sid.raw));
}
run_lower_stack(ast, ctx, re_cache, fi, &mut stack)?;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ExitProg, 0, 0, 0, 0, 0));
Ok(())
}

pub(crate) fn pass7_prefilter(ast: &ProgramAst, ctx: &mut OptCtx) -> (Prefilter, bool) {
let fi = FN_MAIN_EXACT as u64;
let had_candidate = ctx.funcs[fi as usize].active;
let (acc, exact) = analyze_prefilter(ast, ctx, CallPurity::FromEffects);
let guard_eq = exact && had_candidate;
ctx.funcs[fi as usize].active = guard_eq;
ctx.main_exact_used = guard_eq;
(acc, guard_eq)
}
