//! `apps/bawk2/parser_tests.blood`.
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
use crate::tests_opt::*;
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

pub(crate) fn p_bytes(s: &str) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(s.len());
rt::push_bytes(&mut b, s.as_bytes());
b
}

pub(crate) fn parse_ok(src: &str, posix: bool, enc: Encoding) -> ProgramAst {
match parse_program_safe(p_bytes(src), posix, enc, false) { Ok(v) => v, Err(ParseError { .. }) => {
assert!(false);
ProgramAst::new(posix, enc)
}, }
}

pub(crate) fn parse_err(src: &str, posix: bool) -> bool {
match 'try_1: {
let _ = match parse_program_safe(p_bytes(src), posix, Encoding::Utf8, false) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(false)
} { Ok(v) => v, Err(ParseError { .. }) => true, }
}

pub(crate) fn parse_err_msg(src: &str) -> Option<Str> {
match 'try_2: {
let _ = match parse_program_safe(p_bytes(src), false, Encoding::Utf8, false) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(None)
} { Ok(v) => v, Err(ParseError { msg, .. }) => Some(msg), }
}

pub(crate) fn parse_safe_err(src: &str) -> bool {
match 'try_3: {
let _ = match parse_program_safe(p_bytes(src), false, Encoding::Utf8, true) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(false)
} { Ok(v) => v, Err(ParseError { safe, .. }) => safe, }
}

pub(crate) fn parse_safe_ok(src: &str) -> bool {
match 'try_4: {
let _ = match parse_program_safe(p_bytes(src), false, Encoding::Utf8, true) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(true)
} { Ok(v) => v, Err(ParseError { .. }) => false, }
}

/// Returns the sole expression in `BEGIN { <expr>; }`.
pub(crate) fn first_begin_expr(ast: &ProgramAst) -> ExprId {
let s = first_begin_stmt(ast);
let StmtNode::Expr(expr) = &ast.stmts[s.raw as u64 as usize] else {
assert!(false);
return ExprId { raw: 0 };
};
*expr
}

pub(crate) fn first_begin_stmt(ast: &ProgramAst) -> StmtId {
assert_eq!(ast.begins.len() as u64, 1);
let b = ast.begins[0].raw as u64;
let StmtNode::Block(stmts) = &ast.stmts[b as usize] else {
assert!(false);
return StmtId { raw: 0 };
};
assert_eq!(stmts.len() as u64, 1);
stmts[0]
}

pub(crate) fn expect_binary(ast: &ProgramAst, id: ExprId, want: BinOp) -> (ExprId, ExprId) {
let z = ExprId { raw: 0 };
let ExprNode::Binary { op, lhs, rhs } = &ast.exprs[id.raw as u64 as usize] else {
assert!(false);
return (z, z);
};
assert!(*op == want);
(*lhs, *rhs)
}

pub(crate) fn expect_rel(ast: &ProgramAst, id: ExprId, want: RelOp) -> (ExprId, ExprId) {
let z = ExprId { raw: 0 };
let ExprNode::Rel { op, lhs, rhs } = &ast.exprs[id.raw as u64 as usize] else {
assert!(false);
return (z, z);
};
assert!(*op == want);
(*lhs, *rhs)
}

/// Checks whether `id` is a `Binary { op: Match, lhs: Field(NumLit(0.0)), rhs: RegexLit(pat) }`.
pub(crate) fn is_rec0_match(ast: &ProgramAst, id: ExprId, pat: &str) -> bool {
let ExprNode::Binary { op: BinOp::Match, lhs, rhs } = &ast.exprs[id.raw as u64 as usize] else {
return false;
};
is_field_num(ast, *lhs, 0.0) && is_raw_re(ast, *rhs, pat)
}

pub(crate) fn is_raw_re(ast: &ProgramAst, id: ExprId, pat: &str) -> bool {
matches!(&ast.exprs[id.raw as u64 as usize], ExprNode::RegexLit(b) if b == pat.as_bytes())
}

pub(crate) fn is_num(ast: &ProgramAst, id: ExprId, want: f64) -> bool {
matches!(&ast.exprs[id.raw as u64 as usize], ExprNode::NumLit(val) if *val == want)
}

pub(crate) fn is_str(ast: &ProgramAst, id: ExprId, want: &str) -> bool {
matches!(&ast.exprs[id.raw as u64 as usize], ExprNode::StrLit(bytes) if bytes == want.as_bytes())
}

pub(crate) fn is_var(ast: &ProgramAst, id: ExprId, want: &str) -> bool {
matches!(&ast.exprs[id.raw as u64 as usize], ExprNode::Var(name) if name == want)
}

pub(crate) fn is_field_num(ast: &ProgramAst, id: ExprId, want: f64) -> bool {
matches!(&ast.exprs[id.raw as u64 as usize], ExprNode::Field(expr) if is_num(ast, *expr, want))
}

pub(crate) fn push_repeat(out: &mut Bytes, s: &str, count: u64) {
let mut i: u64 = 0;
while i < count {
rt::push_bytes(out, s.as_bytes());
i += 1;
}
}

#[test]
fn parser_smoke_empty_program_comments_rules_and_encoding_propagation() {
rt::testing::check(|| {
let empty: ProgramAst = parse_ok("   \n# comment\n;;\n", false, Encoding::Single);
assert!(empty.begins.is_empty() && empty.rules.is_empty() && empty.ends.is_empty());
assert!(empty.enc == Encoding::Single && !empty.posix_mode);
let p1: ProgramAst = parse_ok("BEGIN { print 1 }", true, Encoding::Utf8);
assert!(p1.posix_mode && p1.enc == Encoding::Utf8 && p1.begins.len() == 1);
let p2: ProgramAst = parse_ok("BEGIN { print \"hi\" } END { print 2 }", false, Encoding::Utf8);
assert!(p2.begins.len() == 1 && p2.ends.len() == 1);
// `1\n{ print }` is two rules (pattern-only + always), whereas `1 { print }` is one.
let two: ProgramAst = parse_ok("1\n{ print }", false, Encoding::Utf8);
assert_eq!(two.rules.len() as u64, 2);
assert!(matches!(two.rules[0].action, None));
assert!(matches!(two.rules[1].pat, RulePattern::Always) && matches!(two.rules[1].action, Some(_)));
let one: ProgramAst = parse_ok("1 { print }", false, Encoding::Utf8);
assert!(one.rules.len() == 1 && matches!(one.rules[0].action, Some(_)));
let rng: ProgramAst = parse_ok("/a/,\n/b/ { print } /c/, /d/", false, Encoding::Utf8);
assert_eq!(rng.rules.len() as u64, 2);
assert!(matches!(rng.rules[0].pat, RulePattern::Range { .. }) && matches!(rng.rules[0].action, Some(_)));
assert!(matches!(rng.rules[1].pat, RulePattern::Range { .. }) && matches!(rng.rules[1].action, None));
assert!(parse_err("BEGIN", false));
assert!(parse_err("END", false));
assert!(parse_err("1, 2, 3 { print }", false));
assert!(parse_err("}", false));
Ok(())
});
}

#[test]
fn parser_posix_1_2024_cat_relop_match_notmatch_and_regex_rhs_promotion() {
rt::testing::check(|| {
// `0 == "x" ~ /y/` -> `(0 == "x") ~ /y/` (raw RegexLit RHS).
let a1: ProgramAst = parse_ok("BEGIN { 0 == \"x\" ~ /y/ }", false, Encoding::Utf8);
let (l1, r1) = expect_binary(&a1, first_begin_expr(&a1), BinOp::Match);
assert!(is_raw_re(&a1, r1, "y"));
let (l1a, r1a) = expect_rel(&a1, l1, RelOp::Eq);
assert!(is_num(&a1, l1a, 0.0));
assert!(is_str(&a1, r1a, "x"));
// `"a" ~ /a/ == 1` -> `"a" ~ (($0 ~ /a/) == 1)`.
let a2: ProgramAst = parse_ok("BEGIN { \"a\" ~ /a/ == 1 }", true, Encoding::Utf8);
let (l2, r2) = expect_binary(&a2, first_begin_expr(&a2), BinOp::Match);
assert!(is_str(&a2, l2, "a"));
let (l2a, r2a) = expect_rel(&a2, r2, RelOp::Eq);
assert!(is_rec0_match(&a2, l2a, "a"));
assert!(is_num(&a2, r2a, 1.0));
// `"a" ~ /a/` keeps raw `RegexLit`; `"a" ~ (/a/)` promotes inner to `$0 ~ /a/`.
let a3: ProgramAst = parse_ok("BEGIN { \"a\" ~ /a/ }", false, Encoding::Utf8);
match &a3.exprs[first_begin_expr(&a3).raw as u64 as usize] {
ExprNode::Binary { op: BinOp::Match, lhs, rhs } => { assert!(is_str(&a3, *lhs, "a") && is_raw_re(&a3, *rhs, "a")); },
_ => { assert!(false); },
}
let a4: ProgramAst = parse_ok("BEGIN { \"a\" ~ (/a/) }", false, Encoding::Utf8);
let (l4, r4) = expect_binary(&a4, first_begin_expr(&a4), BinOp::Match);
assert!(is_str(&a4, l4, "a"));
let ExprNode::Group(g4) = &a4.exprs[r4.raw as u64 as usize] else {
assert!(false);
return Ok(());
};
assert!(is_rec0_match(&a4, *g4, "a"));
// Locked rule 4 (`T.expr:122`): `$1~/abc/ !$2` -> `$1 ~ (($0 ~ /abc/) (!$2))` in both modes.
for pi in 0u64..2 {
let posix: bool = pi == 1;
let a5: ProgramAst = parse_ok("BEGIN { $1~/abc/ !$2 }", posix, Encoding::Utf8);
let (l5, r5) = expect_binary(&a5, first_begin_expr(&a5), BinOp::Match);
assert!(is_field_num(&a5, l5, 1.0));
let (cl, cr) = expect_binary(&a5, r5, BinOp::Concat);
assert!(is_rec0_match(&a5, cl, "abc"));
let ExprNode::Unary { op: UnOp::Not, expr: u5 } = &a5.exprs[cr.raw as u64 as usize] else {
assert!(false);
return Ok(());
};
assert!(is_field_num(&a5, *u5, 2.0));
}
// CAT tighter than relop: `"a" "b" == "ab"` -> `("a" "b") == "ab"`.
let a6: ProgramAst = parse_ok("BEGIN { \"a\" \"b\" == \"ab\" }", false, Encoding::Utf8);
assert!(matches!(a6.exprs[first_begin_expr(&a6).raw as u64 as usize], ExprNode::Rel { op: RelOp::Eq, .. }));
Ok(())
});
}

#[test]
fn parser_grammar_rules_1_3_5_6_relop_chaining_match_chaining_rhs_assign_ternary_nl_regex_brackets() {
rt::testing::check(|| {
// Rule 1: relational chaining rejected in both modes; parenthesized allowed.
for pi in 0u64..2 {
let posix: bool = pi == 1;
assert!(parse_err("BEGIN { x = (1 < 2 < 3) }", posix));
assert!(parse_err("BEGIN { x = (3 > 2 > 1) }", posix));
assert!(parse_err("BEGIN { x = (1 == 2 == 3) }", posix));
assert!(parse_err("BEGIN { x = (1 != 2 <= 3) }", posix));
assert!(!parse_err("BEGIN { x = ((1 < 2) < 3) }", posix));
assert!(!parse_err("BEGIN { x = (1 < (2 < 3)) }", posix));
}
// Rule 2: match chaining allowed left-associative in both modes.
for pi in 0u64..2 {
let posix: bool = pi == 1;
let am: ProgramAst = parse_ok("BEGIN { \"a\" ~ /a/ ~ /1/ }", posix, Encoding::Utf8);
let (lhs, rhs) = expect_binary(&am, first_begin_expr(&am), BinOp::Match);
assert!(is_raw_re(&am, rhs, "1"));
let (l2, r2) = expect_binary(&am, lhs, BinOp::Match);
assert!(is_str(&am, l2, "a"));
assert!(is_raw_re(&am, r2, "a"));
}
// Rule 3: RHS assignment allowed in both modes; arithmetic LHS assignment rejected.
for pi in 0u64..2 {
let posix: bool = pi == 1;
let ar: ProgramAst = parse_ok("BEGIN { a == b = 1 }", posix, Encoding::Utf8);
let (lhs, rhs) = expect_rel(&ar, first_begin_expr(&ar), RelOp::Eq);
assert!(is_var(&ar, lhs, "a"));
let ExprNode::Assign { op: AssignOp::Set, target, rhs: rv } = &ar.exprs[rhs.raw as u64 as usize] else {
assert!(false);
return Ok(());
};
assert!(is_var(&ar, *target, "b"));
assert!(is_num(&ar, *rv, 1.0));
assert!(!parse_err("BEGIN { a < b += 2 }", posix));
assert!(!parse_err("BEGIN { a ~ b = \"x\" }", posix));
assert!(!parse_err("BEGIN { a || b = 1 }", posix));
assert!(!parse_err("BEGIN { a && b = 1 }", posix));
assert!(!parse_err("BEGIN { a ? b = 1 : c = 2 }", posix));
assert!(!parse_err("BEGIN { a == b = c = 1 }", posix));
assert!(!parse_err("BEGIN { a == c[1] = 2 }", posix));
assert!(!parse_err("BEGIN { a == $1 = 2 }", posix));
assert!(parse_err("BEGIN { a + b = 1 }", posix));
assert!(parse_err("BEGIN { a == (b) = 1 }", posix));
assert!(parse_err("BEGIN { a == 1 = 2 }", posix));
}
// Rule 5: ternary newlines allowed default, rejected under --posix.
assert!(!parse_err("BEGIN { x = (a ?\n 10 :\n 20) }", false));
assert!(parse_err("BEGIN { x = (a ?\n 10 :\n 20) }", true));
assert!(parse_err("BEGIN { x = (a ? 10 :\n 20) }", true));
// Rule 6: unescaped `/` inside `[...]` and `/=foo/` regexes in both modes.
for pi in 0u64..2 {
let posix: bool = pi == 1;
let rb: ProgramAst = parse_ok("BEGIN { x ~ /[/]/ }", posix, Encoding::Utf8);
let (_, rb_rhs) = expect_binary(&rb, first_begin_expr(&rb), BinOp::Match);
assert!(is_raw_re(&rb, rb_rhs, "[/]"));
let req: ProgramAst = parse_ok("BEGIN { x ~ /=foo/ }", posix, Encoding::Utf8);
let (_, req_rhs) = expect_binary(&req, first_begin_expr(&req), BinOp::Match);
assert!(is_raw_re(&req, req_rhs, "=foo"));
assert!(parse_err("BEGIN { /unterminated }", posix));
assert!(parse_err("BEGIN { x ~ /[[:]/ }", posix));
assert!(parse_err("BEGIN { x ~ /[[.]/ }", posix));
assert!(parse_err("BEGIN { x ~ /[[=]/ }", posix));
assert!(parse_err("BEGIN { x ~ /[^[:]/ }", posix));
assert!(parse_err("BEGIN { x ~ /[[:a]b:]]/ }", posix));
assert!(parse_err("BEGIN { x ~ /[[:]:]]/ }", posix));
assert!(!parse_err("BEGIN { x ~ /[[.].]]/ }", posix));
assert!(!parse_err("BEGIN { x ~ /[[=]=]]/ }", posix));
assert!(!parse_err("BEGIN { x ~ /[[...]]/ }", posix));
assert!(!parse_err("BEGIN { x ~ /[[===]]/ }", posix));
assert!(!parse_err("BEGIN { x ~ /[[./.]]/ }", posix));
assert!(!parse_err("BEGIN { x ~ /[[:alpha:]]/ }", posix));
}
Ok(())
});
}

#[test]
fn parser_precedence_pow_unary_field_incr_index_in_getline() {
rt::testing::check(|| {
// `-2^2` -> `-(2^2)`
let an: ProgramAst = parse_ok("BEGIN { -2^2 }", false, Encoding::Utf8);
let ExprNode::Unary { op: UnOp::Neg, expr: neg } = &an.exprs[first_begin_expr(&an).raw as u64 as usize] else {
assert!(false);
return Ok(());
};
let (nl, nr) = expect_binary(&an, *neg, BinOp::Pow);
assert!(is_num(&an, nl, 2.0));
assert!(is_num(&an, nr, 2.0));
// `2^3^2` -> `2^(3^2)`
let ap: ProgramAst = parse_ok("BEGIN { 2^3^2 }", false, Encoding::Utf8);
let (pl, pr) = expect_binary(&ap, first_begin_expr(&ap), BinOp::Pow);
assert!(is_num(&ap, pl, 2.0));
let (pl2, pr2) = expect_binary(&ap, pr, BinOp::Pow);
assert!(is_num(&ap, pl2, 3.0));
assert!(is_num(&ap, pr2, 2.0));
// `$1++` -> `($1)++`
let af: ProgramAst = parse_ok("BEGIN { $1++ }", false, Encoding::Utf8);
match &af.exprs[first_begin_expr(&af).raw as u64 as usize] {
ExprNode::Incr { kind: IncrKind::PostInc, target } => { assert!(is_field_num(&af, *target, 1.0)); },
_ => { assert!(false); },
}
// `c[tolower($1)]++`, `a[b[1]]++`, `$(a[1])++`, `a++++b`, `1++b`
let ac: ProgramAst = parse_ok("BEGIN { c[tolower($1)]++ }", false, Encoding::Utf8);
assert!(matches!(ac.exprs[first_begin_expr(&ac).raw as u64 as usize], ExprNode::Incr { kind: IncrKind::PostInc, .. }));
assert!(!parse_err("BEGIN { a[b[1]]++; $(a[1])++; a++++b; 1++b; $1; $++i; ++$1; 2^-3^2 }", false));
assert!(parse_err("BEGIN { 1++ }", false));
assert!(parse_err("BEGIN { (a)++ }", false));
assert!(parse_err("BEGIN { ++1 }", false));
// `++b ++c` -> `(++b) (++c)`: a prefix operand never takes a postfix operator.
for (src, want) in [(Str::lit("BEGIN { ++b ++c }"), IncrKind::PreInc), (Str::lit("BEGIN { --b --c }"), IncrKind::PreDec)].iter() {
let ai = parse_ok(src, true, Encoding::Utf8);
let (il, ir) = expect_binary(&ai, first_begin_expr(&ai), BinOp::Concat);
for (side, name) in [(il, Str::lit("b")), (ir, Str::lit("c"))].iter() {
let ExprNode::Incr { kind, target } = &ai.exprs[side.raw as u64 as usize] else {
assert!(false);
return Ok(());
};
assert!(*kind == *want);
assert!(is_var(&ai, *target, name));
}
}
assert!(!parse_err("BEGIN { ++a[1] ++c; ++$1 --c; ++$i ++c; $++i++; ++b^2; -++b --c }", true));
assert!(parse_err("BEGIN { ++b++ }", false));
assert!(parse_err("BEGIN { ++$i++ }", false));
assert!(parse_err("BEGIN { ++b ++1 }", false));
// `(e1, e2) in arr` and `e1 in arr`
let ain: ProgramAst = parse_ok("BEGIN { (a, b + 1) in arr }", false, Encoding::Utf8);
match &ain.exprs[first_begin_expr(&ain).raw as u64 as usize] {
ExprNode::InArray { keys, arr_name } => { assert!(keys.len() == 2 && arr_name == "arr"); },
_ => { assert!(false); },
}
assert!(!parse_err("BEGIN { k in arr }", false));
assert!(parse_err("BEGIN { (a, b) + 1 }", false));
assert!(parse_err("BEGIN { () }", false));
// `getline` forms and `getline / 2` division
let agd: ProgramAst = parse_ok("BEGIN { getline / 2 }", false, Encoding::Utf8);
let (dl, dr) = expect_binary(&agd, first_begin_expr(&agd), BinOp::Div);
assert!(matches!(agd.exprs[dl.raw as u64 as usize], ExprNode::Getline { target: None, source: None, is_pipe: false }));
assert!(is_num(&agd, dr, 2.0));
let agf: ProgramAst = parse_ok("BEGIN { getline x < \"a\" \"b\" }", false, Encoding::Utf8);
match &agf.exprs[first_begin_expr(&agf).raw as u64 as usize] {
ExprNode::Getline { target: Some(t), source: Some(s), is_pipe: false } => {
assert!(is_var(&agf, *t, "x"));
assert!(matches!(agf.exprs[s.raw as u64 as usize], ExprNode::Binary { op: BinOp::Concat, .. }));
},
_ => { assert!(false); },
}
let agp: ProgramAst = parse_ok("BEGIN { \"echo \" \"1\" | getline y }", false, Encoding::Utf8);
match &agp.exprs[first_begin_expr(&agp).raw as u64 as usize] {
ExprNode::Getline { target: Some(t), source: Some(s), is_pipe: true } => {
assert!(is_var(&agp, *t, "y"));
assert!(matches!(agp.exprs[s.raw as u64 as usize], ExprNode::Binary { op: BinOp::Concat, .. }));
},
_ => { assert!(false); },
}
// `"cmd" | getline [lvalue] > 0` compares the getline result.
for &src in ["BEGIN { \"c\" | getline > 0 }", "BEGIN { \"c\" | getline x > 0 }", "BEGIN { \"c\" | getline a[1] > 0 }", "BEGIN { \"c\" | getline $1 > 0 }"].iter() {
let agr = parse_ok(src, true, Encoding::Utf8);
let (gl, gr) = expect_rel(&agr, first_begin_expr(&agr), RelOp::Gt);
assert!(matches!(agr.exprs[gl.raw as u64 as usize], ExprNode::Getline { is_pipe: true, .. }));
assert!(is_num(&agr, gr, 0.0));
}
assert!(!parse_err("BEGIN { while (\"c\" | getline > 0) n++; for (; \"c\" | getline x > 0;) n++ }", true));
assert!(!parse_err("BEGIN { getline; getline $1; getline a[1, 2]; \"c\" | getline }", false));
assert!(parse_err("BEGIN { getline a[] }", false));
assert!(parse_err("BEGIN { \"c\" | getline a[] }", false));
assert!(!parse_err("BEGIN { x = 2**3 }", false));
assert!(parse_err("BEGIN { x = 2**3 }", true));
Ok(())
});
}

#[test]
fn parser_printarg_default_vs_posix_print_a_b_redirections_and_print_x_getline() {
rt::testing::check(|| {
// `print 1 > 2` -> Trunc to `2`
let p1: ProgramAst = parse_ok("BEGIN { print 1 > 2 }", false, Encoding::Utf8);
match &p1.stmts[first_begin_stmt(&p1).raw as u64 as usize] {
StmtNode::Print { is_printf: false, args, redir: RedirKind::Trunc, target: Some(t) } => {
assert!(args.len() == 1 && is_num(&p1, args[0], 1.0) && is_num(&p1, *t, 2.0));
},
_ => { assert!(false); },
}
// `print (1 > 2)` -> single arg `Group(Rel(Gt, 1, 2))`, no redirect
let p2: ProgramAst = parse_ok("BEGIN { print (1 > 2) }", true, Encoding::Utf8);
let StmtNode::Print { is_printf: false, args: p2_args, redir: RedirKind::None, target: None } = &p2.stmts[first_begin_stmt(&p2).raw as u64 as usize] else {
assert!(false);
return Ok(());
};
assert_eq!(p2_args.len() as u64, 1);
let ExprNode::Group(p2_g) = &p2.exprs[p2_args[0].raw as u64 as usize] else {
assert!(false);
return Ok(());
};
assert!(matches!(p2.exprs[p2_g.raw as u64 as usize], ExprNode::Rel { op: RelOp::Gt, .. }));
// Locked rule 7: `print "x" | getline` -> output pipe redirect whose target is `getline`
for pi in 0u64..2 {
let posix: bool = pi == 1;
let pp: ProgramAst = parse_ok("BEGIN { print \"x\" | getline }", posix, Encoding::Utf8);
match &pp.stmts[first_begin_stmt(&pp).raw as u64 as usize] {
StmtNode::Print { is_printf: false, args, redir: RedirKind::Pipe, target: Some(t) } => {
assert!(args.len() == 1 && is_str(&pp, args[0], "x"));
assert!(matches!(pp.exprs[t.raw as u64 as usize], ExprNode::Getline { target: None, source: None, is_pipe: false }));
},
_ => { assert!(false); },
}
}
// `print (a, b)`, `print (1, 2) in a`, `print (1) + 2`, `print (1), 2`, `>>`, full target expr
let pab: ProgramAst = parse_ok("BEGIN { print (a, b) >> \"d\" \"f\" }", true, Encoding::Utf8);
match &pab.stmts[first_begin_stmt(&pab).raw as u64 as usize] {
StmtNode::Print { args, redir: RedirKind::Append, target: Some(t), .. } => {
assert!(args.len() == 2 && is_var(&pab, args[0], "a") && is_var(&pab, args[1], "b"));
assert!(matches!(pab.exprs[t.raw as u64 as usize], ExprNode::Binary { op: BinOp::Concat, .. }));
},
_ => { assert!(false); },
}
let pin: ProgramAst = parse_ok("BEGIN { print (1, 2) in a }", true, Encoding::Utf8);
match &pin.stmts[first_begin_stmt(&pin).raw as u64 as usize] {
StmtNode::Print { args, .. } => { assert!(args.len() == 1 && matches!(pin.exprs[args[0].raw as u64 as usize], ExprNode::InArray { .. })); },
_ => { assert!(false); },
}
assert!(!parse_err("BEGIN { print (1) + 2; print (1), 2; print > \"f\"; printf \"%s\", x; printf (\"%s\", x) }", true));
assert!(!parse_err("BEGIN { print (\"x\" | getline) }", true));
// Default vs `--posix` PrintArg naked relops & input functions
assert!(!parse_err("BEGIN { print 1 < 2 }", false));
assert!(!parse_err("BEGIN { print getline }", false));
assert!(!parse_err("BEGIN { print getline x < \"f\" }", false));
assert!(parse_err("BEGIN { print 1 < 2 > \"f\" }", false));
assert!(parse_err("BEGIN { print 1 < 2 >> \"f\" }", false));
assert!(!parse_err("BEGIN { print (1 < 2) > \"f\"; print ((1 < 2), \"a\") > \"f\" }", false));
assert!(parse_err("BEGIN { print 1 < 2 }", true));
assert!(parse_err("BEGIN { print 1 == 2 }", true));
assert!(parse_err("BEGIN { print getline }", true));
assert!(parse_err("BEGIN { print getline x < \"f\" }", true));
assert!(!parse_err("BEGIN { print (1 < 2); print (getline); print (getline x < \"f\"); print a ~ /x/ }", true));
// Bare `printf` and empty parens rejected in both modes
assert!(parse_err("BEGIN { printf }", false));
assert!(parse_err("BEGIN { printf }", true));
assert!(parse_err("BEGIN { printf > \"f\" }", false));
assert!(parse_err("BEGIN { print () }", false));
assert!(parse_err("BEGIN { printf () }", false));
assert!(parse_err("BEGIN { print (1, 2), 3 }", false));
Ok(())
});
}

#[test]
fn parser_unified_builtin_arity_regex_lvalue_args_and_safe_enforcement() {
rt::testing::check(|| {
assert!(!parse_err("BEGIN { x = (int(rand())); y = (int(length())); z = (f(g())); w = length + 1; u = sin (0) }", false));
assert!(!parse_err("BEGIN { srand(); srand(1); fflush(); fflush(\"\"); close(\"f\") }", false));
// `f (1)` is concat, NOT a call (POSIX zero-whitespace rule for user functions).
let fc: ProgramAst = parse_ok("BEGIN { f (1) }", false, Encoding::Utf8);
assert!(matches!(fc.exprs[first_begin_expr(&fc).raw as u64 as usize], ExprNode::Binary { op: BinOp::Concat, .. }));
// Regex-taking builtins preserve raw `RegexLit`; `index` rejects it.
let sub_ast: ProgramAst = parse_ok("BEGIN { sub(/a/, \"b\", $1) }", false, Encoding::Utf8);
match &sub_ast.exprs[first_begin_expr(&sub_ast).raw as u64 as usize] {
ExprNode::Builtin { func: BuiltinFn::Sub, args } => { assert!(args.len() == 3 && is_raw_re(&sub_ast, args[0], "a")); },
_ => { assert!(false); },
}
let m_ast: ProgramAst = parse_ok("BEGIN { match(s, /a/) }", false, Encoding::Utf8);
match &m_ast.exprs[first_begin_expr(&m_ast).raw as u64 as usize] {
ExprNode::Builtin { func: BuiltinFn::Match, args } => { assert!(args.len() == 2 && is_raw_re(&m_ast, args[1], "a")); },
_ => { assert!(false); },
}
let sp_ast: ProgramAst = parse_ok("BEGIN { split(s, a, /:/) }", false, Encoding::Utf8);
match &sp_ast.exprs[first_begin_expr(&sp_ast).raw as u64 as usize] {
ExprNode::Builtin { func: BuiltinFn::Split, args } => { assert!(args.len() == 3 && is_raw_re(&sp_ast, args[2], ":")); },
_ => { assert!(false); },
}
assert!(parse_err("BEGIN { index(s, /a/) }", false));
assert!(parse_err("BEGIN { sub(/a/, \"b\", 1) }", false));
assert!(parse_err("BEGIN { split(s, 1) }", false));
assert!(parse_err("BEGIN { split(s, (a)) }", false));
// Unified arity failures (including 2+-token inner args).
assert!(parse_err("BEGIN { int(split(1+0)) }", false));
assert!(parse_err("BEGIN { print 1 + int(atan2(1+0)) }", false));
assert!(parse_err("BEGIN { print int(rand(1+0)) }", false));
assert!(parse_err("BEGIN { print int(substr(1+0)) }", false));
assert!(parse_err("BEGIN { print int(substr(\"a\", 1, 2, 3)) }", false));
assert!(parse_err("BEGIN { print int(match(1+0)) }", false));
assert!(parse_err("BEGIN { print int(sub(1+0)) }", false));
assert!(parse_err("BEGIN { print int(gsub(1+0)) }", false));
assert!(parse_err("BEGIN { print int(index(1+0)) }", false));
assert!(parse_err("BEGIN { sprintf() }", false));
assert!(parse_err("BEGIN { length(1, 2) }", false));
assert!(parse_err("BEGIN { srand(1, 2) }", false));
assert!(parse_err("BEGIN { fflush(1, 2) }", false));
assert!(parse_err("BEGIN { close() }", false));
assert!(parse_err("BEGIN { close \"x\" }", false));
assert!(parse_err("BEGIN { 2 close $ FS }", false));
assert!(parse_err("BEGIN { sin() }", false));
assert!(parse_err("BEGIN { sin(1, 2) }", false));
assert!(parse_err("BEGIN { a[] }", false));
// `-safe` gate on every path (including nested calls).
assert!(parse_safe_err("BEGIN { (int(system(\"id\"))) }"));
assert!(parse_safe_err("BEGIN { int(system(\"i\" \"d\")) }"));
assert!(parse_safe_err("BEGIN { system() }"));
assert!(parse_safe_err("BEGIN { print 1 > \"f\" }"));
assert!(parse_safe_err("BEGIN { print 1 >> \"f\" }"));
assert!(parse_safe_err("BEGIN { print 1 | \"cat\" }"));
assert!(parse_safe_err("BEGIN { \"cat\" | getline }"));
assert!(parse_safe_err("BEGIN { \"cat\" | getline x }"));
assert!(parse_safe_err("BEGIN { getline < \"f\" }"));
assert!(parse_safe_err("BEGIN { getline x < \"f\" }"));
assert!(parse_safe_ok("BEGIN { getline; getline x; print x; close(\"f\") }"));
Ok(())
});
}

#[test]
fn parser_statements_standalone_str_next_nextfile_in_fn_func_under_posix_and_param_collisions() {
rt::testing::check(|| {
// Standalone `"str"` statement allowed.
let ss: ProgramAst = parse_ok("BEGIN { \"str\" }", true, Encoding::Utf8);
assert!(is_str(&ss, first_begin_expr(&ss), "str"));
// `next` / `nextfile` allowed in rules and functions, rejected in BEGIN/END.
assert!(!parse_err("function f() { next; nextfile } { next; nextfile }", true));
assert!(parse_err("BEGIN { next }", false));
assert!(parse_err("END { nextfile }", false));
// `break` / `continue` / `return` / `exit`.
assert!(!parse_err("function f(x) { while (x) { break; continue } return x } BEGIN { exit 1 }", true));
assert!(!parse_err("BEGIN { do { break } while (0); for (;;) break; for (k in a) continue }", true));
assert!(!parse_err("BEGIN { for (i = 0; i < 3; i++) x += i; for (k in a; k < 2; k++) x += k }", true));
for &block in ["BEGIN", "END", "", "function f()"].iter() {
assert!(matches!(parse_err_msg(&rt::text(&[&block, &" { break }"])), Some(text_16) if text_16 == "break illegal outside of loops"));
assert!(matches!(parse_err_msg(&rt::text(&[&block, &" { continue }"])), Some(text_17) if text_17 == "continue illegal outside of loops"));
}
for &block in ["BEGIN", "END"].iter() {
assert!(parse_err_msg(&rt::text(&[&block, &" { while (1) next }"])) == Some(rt::text(&[&"illegal next or nextfile from ", &block])));
assert!(parse_err_msg(&rt::text(&[&block, &" { nextfile }"])) == Some(rt::text(&[&"illegal next or nextfile from ", &block])));
}
assert!(parse_err("BEGIN { return 1 }", false));
assert!(parse_err("{ return }", false));
// `if`/`else` dangling else and separators.
assert!(!parse_err("BEGIN { if (a) if (b) x = 1; else y = 2 }", true));
assert!(!parse_err("BEGIN { if (a) { x = 1 }; else x = 2 }", true));
assert!(parse_err("BEGIN { if (a) x = 1 else x = 2 }", true));
// `delete`.
assert!(!parse_err("BEGIN { delete a; delete a[1, 2] }", true));
assert!(parse_err("BEGIN { delete a[] }", true));
// `func` allowed default, rejected as function keyword under `--posix`.
let fd: ProgramAst = parse_ok("func f(x) { return x + 1 }", false, Encoding::Utf8);
assert!(fd.funcs.len() == 1 && fd.funcs[0].name == "f" && fd.funcs[0].params.len() == 1);
assert!(parse_err("func f(x) { return x + 1 }", true));
assert!(!parse_err("BEGIN { func = 1 }", true));
let fp: ProgramAst = parse_ok("func f() { print 1 }", true, Encoding::Utf8);
assert_eq!(fp.funcs.len() as u64, 0);
// Duplicate functions, builtin redefinition, and special-variable collisions.
assert!(parse_err("function f() {} function f() {}", false));
assert!(parse_err("function int() {}", false));
assert!(parse_err("function NF() {}", false));
assert!(parse_err("function ARGV() {}", false));
assert!(parse_err("function ENVIRON() {}", false));
assert!(parse_err("function f(f) {}", false));
assert!(parse_err("function f(a, a) {}", false));
assert!(parse_err("function f(NF) {}", false));
assert!(parse_err("function f(ARGV) {}", false));
assert!(parse_err("function f(ENVIRON) {}", false));
assert!(parse_err("function f(length) {}", false));
assert!(parse_err("function f(a,) {}", false));
assert!(parse_err("BEGIN { function f() {} }", false));
Ok(())
});
}

#[test]
fn parser_10_000_deep_iterative_nesting_int_parens_braces_dollars_if_assign_and_depth_cap() {
rt::testing::check(|| {
let d: u64 = 10_000;
let mut s_int: Bytes = p_bytes("BEGIN { print ");
push_repeat(&mut s_int, "int(", d);
rt::push_byte(&mut s_int, b'1');
push_repeat(&mut s_int, ")", d);
rt::push_bytes(&mut s_int, " }".as_bytes());
let _ = parse_program_safe(s_int, false, Encoding::Utf8, false)?;
let mut s_paren: Bytes = p_bytes("BEGIN { print ");
push_repeat(&mut s_paren, "(1+", d);
rt::push_byte(&mut s_paren, b'0');
push_repeat(&mut s_paren, ")", d);
rt::push_bytes(&mut s_paren, " }".as_bytes());
let _ = parse_program_safe(s_paren, false, Encoding::Utf8, false)?;
let mut s_brace: Bytes = p_bytes("BEGIN ");
push_repeat(&mut s_brace, "{", d);
rt::push_bytes(&mut s_brace, "print 1".as_bytes());
push_repeat(&mut s_brace, "}", d);
let _ = parse_program_safe(s_brace, false, Encoding::Utf8, false)?;
let mut s_dollar: Bytes = p_bytes("BEGIN { print ");
push_repeat(&mut s_dollar, "$", d);
rt::push_bytes(&mut s_dollar, "0 }".as_bytes());
let _ = parse_program_safe(s_dollar, false, Encoding::Utf8, false)?;
let mut s_if: Bytes = p_bytes("BEGIN { ");
push_repeat(&mut s_if, "if (1) ", d);
rt::push_bytes(&mut s_if, "x = 1 }".as_bytes());
let _ = parse_program_safe(s_if, false, Encoding::Utf8, false)?;
let mut s_asgn: Bytes = p_bytes("BEGIN { ");
push_repeat(&mut s_asgn, "a = ", d);
rt::push_bytes(&mut s_asgn, "1 }".as_bytes());
let _ = parse_program_safe(s_asgn, false, Encoding::Utf8, false)?;
// Exceeding `MAX_PARSE_DEPTH` (65,536) fails cleanly with `ParseError` (expr and stmt stacks).
// (Note: `print (...)` consumes the outermost `(` in `parse_print_stmt`, so test `x = (...)`.)
let over: u64 = MAX_PARSE_DEPTH + 1;
let mut s_over: Bytes = p_bytes("BEGIN { x = ");
push_repeat(&mut s_over, "(", over);
rt::push_byte(&mut s_over, b'1');
push_repeat(&mut s_over, ")", over);
rt::push_bytes(&mut s_over, " }".as_bytes());
assert!((match 'try_19: {
let _ = match parse_program_safe(s_over, false, Encoding::Utf8, false) { Ok(v) => v, Err(e) => break 'try_19 Err(e) };
Ok(false)
} { Ok(v) => v, Err(ParseError { .. }) => true, }));
let mut b_over: Bytes = p_bytes("BEGIN ");
push_repeat(&mut b_over, "{", over);
rt::push_bytes(&mut b_over, "print 1".as_bytes());
push_repeat(&mut b_over, "}", over);
assert!((match 'try_20: {
let _ = match parse_program_safe(b_over, false, Encoding::Utf8, false) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
Ok(false)
} { Ok(v) => v, Err(ParseError { .. }) => true, }));
Ok(())
});
}

#[test]
fn parser_extra_edge_cases_logical_newlines_assign_newline_sub_regex_promo_for_header_print_block_else() {
rt::testing::check(|| {
assert!(!parse_err("BEGIN { x = a &&\n b ||\n c }", true));
assert!(parse_err("BEGIN { x =\n 1 }", false));
assert!(!parse_err("BEGIN { for (print 1; i < 2; print i++ > \"f\") ; }", true));
assert!(parse_err("BEGIN { if (a) { if (b) x = 1 } else y = 2 }", true) == false);
assert!(!parse_err("BEGIN { if (1) x = 1; else if (2) x = 2; else x = 3 }", true));
assert!(!parse_err("BEGIN { int(int(\")\" ~ /\\)/) + 1) }", true));
assert!(!parse_err("BEGIN { if (getline x < f > 0) print x }", true));
// `sub(/a/ "c", "b")` promotes `/a/` to `$0 ~ /a/` because CAT consumes it as LHS.
let sp: ProgramAst = parse_ok("BEGIN { sub(/a/ \"c\", \"b\") }", true, Encoding::Utf8);
let ExprNode::Builtin { func: BuiltinFn::Sub, args } = &sp.exprs[first_begin_expr(&sp).raw as u64 as usize] else {
assert!(false);
return Ok(());
};
assert_eq!(args.len() as u64, 2);
let (sl, sr) = expect_binary(&sp, args[0], BinOp::Concat);
assert!(is_rec0_match(&sp, sl, "a"));
assert!(is_str(&sp, sr, "c"));
Ok(())
});
}

#[test]
fn parser_regex_literal_keeps_backslash_literal_inside_posix_inner_brackets() {
rt::testing::check(|| {
for &posix in [false, true].iter() {
assert!(!parse_err("BEGIN { x ~ /[[.\\.]]/ }", posix));
assert!(!parse_err("BEGIN { x ~ /[[=\\=]]/ }", posix));
assert!(!parse_err("BEGIN { x ~ /[[.\\/.]]/ }", posix));
// Two backslashes form a multi-character collating element and must be rejected.
assert!(parse_err("BEGIN { x ~ /[[.\\\\.]]/ }", posix));
// Trailing EOF and backslash-newline inside an inner bracket stay unterminated.
assert!(parse_err("BEGIN { x ~ /[[.\\", posix));
assert!(parse_err("BEGIN { x ~ /[[.\\\n.]]/ }", posix));
// A same-line pair must not merge across `&&` into one regex literal.
let ast: ProgramAst = parse_ok("BEGIN { x ~ /[[.\\.]]/ && y ~ /[[.a.]]/ }", posix, Encoding::Utf8);
let (lhs, rhs) = expect_binary(&ast, first_begin_expr(&ast), BinOp::And);
let (_, lp) = expect_binary(&ast, lhs, BinOp::Match);
let (_, rp) = expect_binary(&ast, rhs, BinOp::Match);
assert!(matches!(&ast.exprs[lp.raw as u64 as usize], ExprNode::RegexLit(pat) if pat == b"[[.\\.]]"));
assert!(matches!(&ast.exprs[rp.raw as u64 as usize], ExprNode::RegexLit(pat) if pat == b"[[.a.]]"));
}
Ok(())
});
}
