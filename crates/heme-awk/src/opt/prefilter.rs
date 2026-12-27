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

pub(crate) fn pf_clone(pf: &Prefilter) -> Prefilter {
match pf {
Prefilter::Any => Prefilter::Any,
Prefilter::Never => Prefilter::Never,
Prefilter::ReqLit { needle, exact } => Prefilter::ReqLit { needle: opt_bytes_copy(needle), exact: *exact },
Prefilter::All(needles) => {
let mut v: Vec<Bytes> = Vec::new();
for i in 0..needles.len() as u64 {
v.push(opt_bytes_copy(&needles[i as usize]));
}
Prefilter::All(v)
},
Prefilter::AnyOf { needles, exact } => {
let mut v: Vec<Bytes> = Vec::new();
for i in 0..needles.len() as u64 {
v.push(opt_bytes_copy(&needles[i as usize]));
}
Prefilter::AnyOf { needles: v, exact: *exact }
},
}
}

pub(crate) fn pf_sanitize(pf: &Prefilter, enc: Encoding) -> (Prefilter, bool) {
match pf {
Prefilter::Any => (Prefilter::Any, false),
Prefilter::Never => (Prefilter::Never, true),
Prefilter::ReqLit { needle, exact } => {
if is_safe_needle(needle, enc) {
(Prefilter::ReqLit { needle: opt_bytes_copy(needle), exact: *exact }, *exact)
} else {
(Prefilter::Any, false)
}
},
Prefilter::All(needles) => {
let mut out: Vec<Bytes> = Vec::new();
for i in 0..needles.len() as u64 {
if is_safe_needle(&needles[i as usize], enc) && (out.len() as u64) < OPT_PF_MAX_ALL {
out.push(opt_bytes_copy(&needles[i as usize]));
}
}
if out.is_empty() {
(Prefilter::Any, false)
} else if out.len() == 1 {
(Prefilter::ReqLit { needle: std::mem::replace(&mut out[0], Bytes::new()), exact: false }, false)
} else {
(Prefilter::All(out), false)
}
},
Prefilter::AnyOf { needles, exact } => {
if needles.is_empty() || needles.len() as u64 > OPT_PF_MAX_ANY {
return (Prefilter::Any, false);
}
let mut out: Vec<Bytes> = Vec::new();
for i in 0..needles.len() as u64 {
if !is_safe_needle(&needles[i as usize], enc) {
return (Prefilter::Any, false);
}
out.push(opt_bytes_copy(&needles[i as usize]));
}
if out.len() == 1 {
(Prefilter::ReqLit { needle: std::mem::replace(&mut out[0], Bytes::new()), exact: *exact }, *exact)
} else {
(Prefilter::AnyOf { needles: out, exact: *exact }, *exact)
}
},
}
}

pub(crate) fn pf_regex(pat: &[u8], opts: &CompileOpts) -> (Prefilter, bool) {
let raw: Prefilter = extract_regex_prefilter(pat, opts.enc, opts.posix_mode);
if !matches!(raw, Prefilter::Any) {
return pf_sanitize(&raw, opts.enc);
}
if opt_is_pure_literal_ere(pat) && is_safe_needle(pat, opts.enc) {
return (Prefilter::ReqLit { needle: opt_bytes_copy(pat), exact: true }, true);
}
(Prefilter::Any, false)
}

pub(crate) fn push_unique_needle(dst: &mut Vec<Bytes>, xs: &[u8], cap: u64) -> bool {
for i in 0..dst.len() as u64 {
if rt::bytes::eq(&dst[i as usize], xs) {
return true;
}
}
if dst.len() as u64 >= cap {
return false;
}
dst.push(opt_bytes_copy(xs));
true
}

pub(crate) fn pf_clone_inexact(pf: &Prefilter) -> Prefilter {
match pf {
Prefilter::Any => Prefilter::Any,
Prefilter::Never => Prefilter::Never,
Prefilter::ReqLit { needle, .. } => Prefilter::ReqLit { needle: opt_bytes_copy(needle), exact: false },
Prefilter::All(needles) => {
let mut v: Vec<Bytes> = Vec::new();
for i in 0..needles.len() as u64 {
v.push(opt_bytes_copy(&needles[i as usize]));
}
Prefilter::All(v)
},
Prefilter::AnyOf { needles, .. } => {
let mut v: Vec<Bytes> = Vec::new();
for i in 0..needles.len() as u64 {
v.push(opt_bytes_copy(&needles[i as usize]));
}
Prefilter::AnyOf { needles: v, exact: false }
},
}
}

pub(crate) fn pf_push_needles(p: &Prefilter, is_join: bool, cap: u64, out: &mut Vec<Bytes>, all_fit: &mut bool) -> bool {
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
for i in 0..needles.len() as u64 {
if !push_unique_needle(out, &needles[i as usize], cap) {
*all_fit = false;
}
}
true
},
Prefilter::AnyOf { needles, .. } => {
if !is_join {
return false;
}
for i in 0..needles.len() as u64 {
if !push_unique_needle(out, &needles[i as usize], cap) {
*all_fit = false;
break;
}
}
true
},
_ => false,
}
}

pub(crate) fn pf_meet(a: &Prefilter, ea: bool, b: &Prefilter, eb: bool) -> (Prefilter, bool) {
if matches!(a, Prefilter::Never) || matches!(b, Prefilter::Never) {
return (Prefilter::Never, true);
}
if matches!(a, Prefilter::Any) {
return (pf_clone_inexact(b), false);
}
if matches!(b, Prefilter::Any) {
return (pf_clone_inexact(a), false);
}
let mut out: Vec<Bytes> = Vec::new();
let mut all_fit: bool = true;
if !pf_push_needles(a, false, OPT_PF_MAX_ALL, &mut out, &mut all_fit) {
return (pf_clone_inexact(a), false);
}
if !pf_push_needles(b, false, OPT_PF_MAX_ALL, &mut out, &mut all_fit) {
all_fit = false;
}
let ex: bool = ea && eb && all_fit;
if out.is_empty() {
(Prefilter::Any, false)
} else if out.len() == 1 {
(Prefilter::ReqLit { needle: std::mem::replace(&mut out[0], Bytes::new()), exact: ex }, ex)
} else {
(Prefilter::All(out), false)
}
}

pub(crate) fn pf_join(a: &Prefilter, ea: bool, b: &Prefilter, eb: bool) -> (Prefilter, bool) {
if matches!(a, Prefilter::Never) {
return (pf_clone(b), eb);
}
if matches!(b, Prefilter::Never) {
return (pf_clone(a), ea);
}
if matches!(a, Prefilter::Any) || matches!(b, Prefilter::Any) {
return (Prefilter::Any, false);
}
let mut out: Vec<Bytes> = Vec::new();
let mut ok: bool = true;
if !pf_push_needles(a, true, OPT_PF_MAX_ANY, &mut out, &mut ok) || !ok {
return (Prefilter::Any, false);
}
if !pf_push_needles(b, true, OPT_PF_MAX_ANY, &mut out, &mut ok) || !ok {
return (Prefilter::Any, false);
}
let ex: bool = ea && eb;
if out.len() == 1 {
(Prefilter::ReqLit { needle: std::mem::replace(&mut out[0], Bytes::new()), exact: ex }, ex)
} else {
(Prefilter::AnyOf { needles: out, exact: ex }, ex)
}
}

pub(crate) fn ast_expr_is_pure(ast: &ProgramAst, ctx: &OptCtx, root: ExprId) -> bool {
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
let cfi: u64 = FN_USER_BASE as u64 + u as u64;
if (ctx.funcs[cfi as usize].effects.bits & EFF_IMPURE_PREFILTER) != 0 {
return false;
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

pub(crate) fn ast_stmt_mutates_rec(ast: &ProgramAst, ctx: &OptCtx, root: StmtId) -> bool {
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
StmtNode::ForIn { body, .. } => sst.push(body.raw),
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
ExprNode::Field(..) | ExprNode::NumLit(..) | ExprNode::StrLit(..) | ExprNode::RegexLit(..) | ExprNode::Var(..) => {},
ExprNode::Group(expr) | ExprNode::Unary { expr, .. } => est.push(expr.raw),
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
let ut: ExprId = unwrap_group(ast, *target);
match &ast.exprs[ut.raw as u64 as usize] {
ExprNode::Field(..) => return true,
ExprNode::Var(name) => if name == "NF" || name == "FS" || name == "RS" || name == "OFS" {
return true;
},
_ => {},
}
est.push(rhs.raw);
},
ExprNode::Incr { target, .. } => {
let ut: ExprId = unwrap_group(ast, *target);
if matches!(ast.exprs[ut.raw as u64 as usize], ExprNode::Field(..)) {
return true;
}
},
ExprNode::Builtin { func, args } => {
if matches!(*func, BuiltinFn::Sub) || matches!(*func, BuiltinFn::Gsub) {
if args.len() == 2 {
return true;
}
let ut: ExprId = unwrap_group(ast, args[2]);
if matches!(ast.exprs[ut.raw as u64 as usize], ExprNode::Field(..)) {
return true;
}
}
for i in 0..args.len() as u64 {
est.push(args[i as usize].raw);
}
},
ExprNode::Call { name, args } => {
match ctx.fn_map.lookup_str(name) {
Some(u) => {
let cfi: u64 = FN_USER_BASE as u64 + u as u64;
if (ctx.funcs[cfi as usize].effects.bits & EFF_CLOBBER_REC_MASK) != 0 {
return true;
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

pub(crate) fn match_index_rec0_lit(ast: &ProgramAst, eid: ExprId, enc: Encoding) -> Option<Bytes> {
let ue: ExprId = unwrap_group(ast, eid);
match &ast.exprs[ue.raw as u64 as usize] {
ExprNode::Builtin { func, args } => {
if !matches!(*func, BuiltinFn::Index) || args.len() != 2 {
return None;
}
if !is_rec0_expr(ast, args[0]) {
return None;
}
let ul: ExprId = unwrap_group(ast, args[1]);
match &ast.exprs[ul.raw as u64 as usize] {
ExprNode::StrLit(bytes) => {
if is_safe_needle(bytes, enc) {
Some(opt_bytes_copy(bytes))
} else {
None
}
},
_ => None,
}
},
_ => None,
}
}

pub(crate) fn extract_expr_pf(ast: &ProgramAst, ctx: &OptCtx, eid: ExprId) -> (Prefilter, bool) {
extract_expr_pf_d(ast, ctx, eid, 0)
}

pub(crate) fn extract_expr_pf_d(ast: &ProgramAst, ctx: &OptCtx, eid: ExprId, depth: u32) -> (Prefilter, bool) {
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
ExprNode::Builtin { func, .. } => {
if matches!(*func, BuiltinFn::Match) {
return (Prefilter::Any, false);
}
match match_index_rec0_lit(ast, ue, ctx.opts.enc) {
Some(b) => (Prefilter::ReqLit { needle: b, exact: true }, true),
None => (Prefilter::Any, false),
}
},
ExprNode::Rel { op, lhs, rhs } => {
// index($0, lit) > 0 | != 0 | >= 1 (and symmetric forms)
let idx_hit: bool = match *op {
RelOp::Gt => is_num_lit_eq(ast, *rhs, 0.0),
RelOp::Ge => is_num_lit_eq(ast, *rhs, 1.0),
RelOp::Ne => is_num_lit_eq(ast, *rhs, 0.0),
_ => false,
};
if idx_hit {
if let Some(b) = match_index_rec0_lit(ast, *lhs, ctx.opts.enc) {
return (Prefilter::ReqLit { needle: b, exact: true }, true);
}
}
let idx_hit_rev: bool = match *op {
RelOp::Lt => is_num_lit_eq(ast, *lhs, 0.0),
RelOp::Le => is_num_lit_eq(ast, *lhs, 1.0),
RelOp::Ne => is_num_lit_eq(ast, *lhs, 0.0),
_ => false,
};
if idx_hit_rev {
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
if let Some(le) = lit_e {
let ul: ExprId = unwrap_group(ast, le);
match &ast.exprs[ul.raw as u64 as usize] {
ExprNode::StrLit(bytes) => {
if is_safe_needle(bytes, ctx.opts.enc) {
return (Prefilter::ReqLit { needle: opt_bytes_copy(bytes), exact: false }, false);
}
},
_ => {},
}
}
}
(Prefilter::Any, false)
},
ExprNode::Binary { op, lhs, rhs } => {
if matches!(*op, BinOp::Match) {
let ul: ExprId = unwrap_group(ast, *lhs);
if let ExprNode::Field(fe) = &ast.exprs[ul.raw as u64 as usize] {
if let Some(fk) = expr_const_field(ast, *fe) {
let ur: ExprId = unwrap_group(ast, *rhs);
match &ast.exprs[ur.raw as u64 as usize] {
ExprNode::RegexLit(pat) => {
let (pf, ex) = pf_regex(pat, &ctx.opts);
if fk == 0 {
return (pf, ex);
}
return (pf_clone_inexact(&pf), false);
},
_ => {},
}
}
}
return (Prefilter::Any, false);
}
if matches!(*op, BinOp::And) {
let (pl, el) = extract_expr_pf_d(ast, ctx, *lhs, depth + 1);
if !ast_expr_is_pure(ast, ctx, *lhs) {
return (pl, false);
}
if !ast_expr_is_pure(ast, ctx, *rhs) {
return (pl, false);
}
let (pr, er) = extract_expr_pf_d(ast, ctx, *rhs, depth + 1);
return pf_meet(&pl, el, &pr, er);
}
if matches!(*op, BinOp::Or) {
if !ast_expr_is_pure(ast, ctx, *rhs) {
return (Prefilter::Any, false);
}
let (pl, el) = extract_expr_pf_d(ast, ctx, *lhs, depth + 1);
if !ast_expr_is_pure(ast, ctx, *lhs) {
return (Prefilter::Any, false);
}
let (pr, er) = extract_expr_pf_d(ast, ctx, *rhs, depth + 1);
return pf_join(&pl, el, &pr, er);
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
if stmts.len() == 1 {
cur = stmts[0];
continue;
}
return cur;
},
StmtNode::If { cond, then_s, else_s } => {
let uc: ExprId = unwrap_group(ast, *cond);
match &ast.exprs[uc.raw as u64 as usize] {
ExprNode::NumLit(val) => {
if *val != 0.0 {
cur = *then_s;
continue;
}
match *else_s {
Some(es) => {
cur = es;
continue;
},
None => return cur,
}
},
_ => return cur,
}
},
_ => return cur,
}
}
}

pub(crate) fn pass7_prefilter(ast: &ProgramAst, ctx: &mut OptCtx, re_cache: &mut RegexCache) -> Result<(Prefilter, bool), CompileError> {
let nr: u64 = ast.rules.len() as u64;
if nr == 0 || ctx.main_has_range {
return Ok((Prefilter::Any, false));
}
let mut acc: Prefilter = Prefilter::Never;
let mut acc_exact: bool = true;
for i in 0..nr {
let rule: RuleAst = ast.rules[i as usize];
let mut mutates: bool = false;
match rule.pat {
RulePattern::Range { .. } => return Ok((Prefilter::Any, false)),
RulePattern::Single(pat) => {
if !ast_expr_is_pure(ast, ctx, pat) {
let (rp, _) = extract_expr_pf(ast, ctx, pat);
if matches!(rp, Prefilter::Any) {
return Ok((Prefilter::Any, false));
}
let (np, ne) = pf_join(&acc, acc_exact, &rp, false);
acc = np;
acc_exact = ne;
mutates = true;
} else {
let (rp, re) = extract_expr_pf(ast, ctx, pat);
let (np, ne) = pf_join(&acc, acc_exact, &rp, re);
acc = np;
acc_exact = ne;
}
if let Some(sid) = rule.action {
if ast_stmt_mutates_rec(ast, ctx, sid) {
mutates = true;
}
}
if nr == 1 {
ctx.main_exact_stmt = rule.action;
ctx.main_exact_is_default = matches!(rule.action, None);
}
},
RulePattern::Always => {
match rule.action {
None => return Ok((Prefilter::Any, false)),
Some(sid) => {
let us: StmtId = unwrap_single_stmt(ast, sid);
match &ast.stmts[us.raw as u64 as usize] {
StmtNode::If { cond, then_s, else_s } => {
if matches!(*else_s, None) {
let pure: bool = ast_expr_is_pure(ast, ctx, *cond);
let (rp, re) = extract_expr_pf(ast, ctx, *cond);
let (np, ne) = pf_join(&acc, acc_exact, &rp, re && pure);
acc = np;
acc_exact = ne;
if nr == 1 {
ctx.main_exact_stmt = Some(*then_s);
ctx.main_exact_is_default = false;
}
if ast_stmt_mutates_rec(ast, ctx, *then_s) {
mutates = true;
}
} else {
return Ok((Prefilter::Any, false));
}
},
_ => return Ok((Prefilter::Any, false)),
}
},
}
},
}
if mutates && i + 1 < nr {
return Ok((Prefilter::Any, false));
}
}
let guard_eq: bool = nr == 1 && !ctx.main_has_range && acc_exact && (match &acc {
Prefilter::ReqLit { exact, .. } => *exact,
Prefilter::AnyOf { exact, .. } => *exact,
_ => false,
});
if guard_eq {
let fi: u64 = FN_MAIN_EXACT as u64;
ctx.funcs[fi as usize].active = true;
let mut stack: Vec<Task> = Vec::new();
if ctx.main_exact_is_default {
stack.push(Task::PrintDone { is_printf: false, argc: 0, redir: RedirKind::None, has_tgt: false, fmt_eid: 0, has_fmt_eid: false, line: ast.rules[0].line });
} else {
if let Some(sid) = ctx.main_exact_stmt {
stack.push(Task::Stmt(sid.raw));
}
}
run_lower_stack(ast, ctx, re_cache, fi, &mut stack)?;
ctx.funcs[fi as usize].insts.push(mk_ir(IrKind::ExitProg, 0, 0, 0, 0, 0));
pass2b_snapshot_scalar_args_func(ctx, fi);
pass3_inline_func(ctx, fi)?;
promote_record_locals_func(ctx, fi, FN_MAIN as u64);
for _ in 0..OPT_FOLD_MAX_ROUNDS {
if !pass4_fold_func(ctx, fi)? {
break;
}
}
pass6_licm_func(ctx, fi);
ctx.main_exact_used = true;
}
Ok((acc, guard_eq))
}
