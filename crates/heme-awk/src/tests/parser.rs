//! Port of `parser_tests.blood`.
//!
//! Where Blood takes a tree apart node by node, the whole tree is compared here in a
//! written form with every operator in parentheses. A regex on its own stands for the
//! pattern itself, while `($0 ~ /x/)` is the test of the record it is as a value.

use super::*;
use crate::tests::*;

fn parse_with(src: impl AsRef<[u8]>, posix: bool, utf8: bool, safe: bool) -> Res<Ast> {
    parse(src.as_ref(), posix, utf8, safe).map(|p| p.0)
}

fn parse_ok(src: &str, posix: bool, utf8: bool) -> Ast {
    parse_with(src, posix, utf8, false).expect("program")
}

fn parse_err(src: impl AsRef<[u8]>, posix: bool) -> bool {
    parse_with(src, posix, UTF8, false).is_err()
}

fn parse_err_msg(src: &str) -> Option<String> {
    parse_with(src, false, UTF8, false).err().map(|e| e.msg)
}

fn parse_safe_err(src: &str) -> bool {
    parse_with(src, false, UTF8, true).is_err_and(|e| e.safe)
}

fn parse_safe_ok(src: &str) -> bool {
    parse_with(src, false, UTF8, true).is_ok()
}

fn list(a: &Ast, v: &[ExprId]) -> String {
    v.iter().map(|e| show(a, *e)).collect::<Vec<_>>().join(", ")
}

fn arith_name(op: ArithOp) -> &'static str {
    match op {
        ArithOp::Add => "+",
        ArithOp::Sub => "-",
        ArithOp::Mul => "*",
        ArithOp::Div => "/",
        ArithOp::Mod => "%",
        ArithOp::Pow => "^",
    }
}

fn show(a: &Ast, id: ExprId) -> String {
    let e = |id: &ExprId| show(a, *id);
    match a.expr(id) {
        Expr::Num(x) => x.to_string(),
        Expr::Str(s) => format!("{:?}", lossy(s)),
        Expr::Regex(i) => format!("/{}/", lossy(&a.regexes[*i as usize].text)),
        Expr::Var(n) => a.name(*n).to_string(),
        Expr::Group(x) => format!("[{}]", e(x)),
        Expr::Field(x) => format!("${}", e(x)),
        Expr::Index(n, k) => format!("{}[{}]", a.name(*n), list(a, k)),
        Expr::Unary(op, x) => {
            let op = match op {
                UnOp::Plus => "+",
                UnOp::Neg => "-",
                UnOp::Not => "!",
            };
            format!("({op} {})", e(x))
        }
        Expr::Binary(op, x, y) => {
            let op = match op {
                BinOp::Arith(op) => arith_name(*op),
                BinOp::Concat => ".",
                BinOp::And => "&&",
                BinOp::Or => "||",
                BinOp::Match => "~",
                BinOp::NotMatch => "!~",
            };
            format!("({} {op} {})", e(x), e(y))
        }
        Expr::Rel(op, x, y) => {
            let op = match op {
                RelOp::Eq => "==",
                RelOp::Ne => "!=",
                RelOp::Lt => "<",
                RelOp::Le => "<=",
                RelOp::Gt => ">",
                RelOp::Ge => ">=",
            };
            format!("({} {op} {})", e(x), e(y))
        }
        Expr::In(k, n) => format!("(({}) in {})", list(a, k), a.name(*n)),
        Expr::Ternary(x, y, z) => format!("({} ? {} : {})", e(x), e(y), e(z)),
        Expr::Assign(op, t, x) => {
            format!("({} {}= {})", e(t), op.map_or("", arith_name), e(x))
        }
        Expr::Incr(how, t) => match how {
            Incr::PreInc => format!("(++ {})", e(t)),
            Incr::PreDec => format!("(-- {})", e(t)),
            Incr::PostInc => format!("({} ++)", e(t)),
            Incr::PostDec => format!("({} --)", e(t)),
        },
        Expr::Builtin(f, v) => format!("{f:?}({})", list(a, v)),
        Expr::Call(n, v) => format!("{}({})", a.name(*n), list(a, v)),
        Expr::Getline {
            target,
            source,
            pipe,
        } => {
            let t = target.map_or(String::new(), |t| format!(" {}", e(&t)));
            match source {
                None => format!("(getline{t})"),
                Some(s) if *pipe => format!("({} | getline{t})", e(s)),
                Some(s) => format!("(getline{t} < {})", e(s)),
            }
        }
    }
}

/// The only statement of `BEGIN { ... }`. Redirections are written as words.
fn tree(src: &str, posix: bool) -> String {
    let a = parse_ok(src, posix, UTF8);
    assert!(a.begins.len() == 1);
    let Stmt::Block(v) = a.stmt(a.begins[0]) else {
        panic!("not a block")
    };
    assert!(v.len() == 1);
    match a.stmt(v[0]) {
        Stmt::Expr(e) => show(&a, *e),
        Stmt::Print {
            printf: false,
            args,
            redir,
            target,
        } => match target {
            None => format!("print {}", list(&a, args)),
            Some(t) => format!("print {} {redir:?} {}", list(&a, args), show(&a, *t)),
        },
        _ => panic!("unexpected statement"),
    }
}

fn push_repeat(out: &mut Vec<u8>, s: &str, count: usize) {
    out.push_str(&s.repeat(count));
}

#[test]
fn parser_smoke_empty_program_comments_rules_and_encoding_propagation() {
    let empty = parse_ok("   \n# comment\n;;\n", false, SINGLE);
    assert!(empty.begins.is_empty() && empty.rules.is_empty() && empty.ends.is_empty());
    // The tree does not record the encoding and the mode; the caller has them.

    let p1 = parse_ok("BEGIN { print 1 }", true, UTF8);
    assert!(p1.begins.len() == 1);

    let p2 = parse_ok("BEGIN { print \"hi\" } END { print 2 }", false, UTF8);
    assert!(p2.begins.len() == 1 && p2.ends.len() == 1);

    // `1\n{ print }` is two rules (pattern-only + always), whereas `1 { print }` is one.
    let two = parse_ok("1\n{ print }", false, UTF8);
    assert!(two.rules.len() == 2);
    assert!(two.rules[0].action.is_none());
    assert!(matches!(two.rules[1].pat, Pattern::Always) && two.rules[1].action.is_some());

    let one = parse_ok("1 { print }", false, UTF8);
    assert!(one.rules.len() == 1 && one.rules[0].action.is_some());

    let rng = parse_ok("/a/,\n/b/ { print } /c/, /d/", false, UTF8);
    assert!(rng.rules.len() == 2);
    assert!(matches!(rng.rules[0].pat, Pattern::Range(..)) && rng.rules[0].action.is_some());
    assert!(matches!(rng.rules[1].pat, Pattern::Range(..)) && rng.rules[1].action.is_none());

    assert!(parse_err("BEGIN", false));
    assert!(parse_err("END", false));
    assert!(parse_err("1, 2, 3 { print }", false));
    assert!(parse_err("}", false));
}

#[test]
fn parser_posix_1_2024_cat_relop_match_notmatch_and_regex_rhs_promotion() {
    // `0 == "x" ~ /y/` -> `(0 == "x") ~ /y/` (raw RegexLit RHS).
    assert!(tree("BEGIN { 0 == \"x\" ~ /y/ }", false) == r#"((0 == "x") ~ /y/)"#);

    // `"a" ~ /a/ == 1` -> `"a" ~ (($0 ~ /a/) == 1)`.
    assert!(tree("BEGIN { \"a\" ~ /a/ == 1 }", true) == r#"("a" ~ (($0 ~ /a/) == 1))"#);

    // `"a" ~ /a/` keeps raw `RegexLit`; `"a" ~ (/a/)` promotes inner to `$0 ~ /a/`.
    assert!(tree("BEGIN { \"a\" ~ /a/ }", false) == r#"("a" ~ /a/)"#);
    assert!(tree("BEGIN { \"a\" ~ (/a/) }", false) == r#"("a" ~ [($0 ~ /a/)])"#);

    // Locked rule 4 (`T.expr:122`): `$1~/abc/ !$2` -> `$1 ~ (($0 ~ /abc/) (!$2))` in both modes.
    for pi in 0..2 {
        let posix = pi == 1;
        assert!(tree("BEGIN { $1~/abc/ !$2 }", posix) == "($1 ~ (($0 ~ /abc/) . (! $2)))");
    }

    // CAT tighter than relop: `"a" "b" == "ab"` -> `("a" "b") == "ab"`.
    assert!(tree("BEGIN { \"a\" \"b\" == \"ab\" }", false) == r#"(("a" . "b") == "ab")"#);
}

#[test]
fn parser_grammar_rules_1_3_5_6_relop_chaining_match_chaining_rhs_assign_ternary_nl_regex_brackets()
{
    // Rule 1: relational chaining rejected in both modes; parenthesized allowed.
    for pi in 0..2 {
        let posix = pi == 1;
        assert!(parse_err("BEGIN { x = (1 < 2 < 3) }", posix));
        assert!(parse_err("BEGIN { x = (3 > 2 > 1) }", posix));
        assert!(parse_err("BEGIN { x = (1 == 2 == 3) }", posix));
        assert!(parse_err("BEGIN { x = (1 != 2 <= 3) }", posix));
        assert!(!parse_err("BEGIN { x = ((1 < 2) < 3) }", posix));
        assert!(!parse_err("BEGIN { x = (1 < (2 < 3)) }", posix));
    }

    // Rule 2: match chaining allowed left-associative in both modes.
    for pi in 0..2 {
        let posix = pi == 1;
        assert!(tree("BEGIN { \"a\" ~ /a/ ~ /1/ }", posix) == r#"(("a" ~ /a/) ~ /1/)"#);
    }

    // Rule 3: RHS assignment allowed in both modes; arithmetic LHS assignment rejected.
    for pi in 0..2 {
        let posix = pi == 1;
        assert!(tree("BEGIN { a == b = 1 }", posix) == "(a == (b = 1))");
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
    for pi in 0..2 {
        let posix = pi == 1;
        assert!(tree("BEGIN { x ~ /[/]/ }", posix) == "(x ~ /[/]/)");
        assert!(tree("BEGIN { x ~ /=foo/ }", posix) == "(x ~ /=foo/)");
        assert!(parse_err("BEGIN { /unterminated }", posix));
    }
}

#[test]
fn parser_precedence_pow_unary_field_incr_index_in_getline() {
    // `-2^2` -> `-(2^2)`
    assert!(tree("BEGIN { -2^2 }", false) == "(- (2 ^ 2))");

    // `2^3^2` -> `2^(3^2)`
    assert!(tree("BEGIN { 2^3^2 }", false) == "(2 ^ (3 ^ 2))");

    // `$1++` -> `($1)++`
    assert!(tree("BEGIN { $1++ }", false) == "($1 ++)");

    // `c[tolower($1)]++`, `a[b[1]]++`, `$(a[1])++`, `a++++b`, `1++b`
    assert!(tree("BEGIN { c[tolower($1)]++ }", false) == "(c[Tolower($1)] ++)");
    assert!(!parse_err(
        "BEGIN { a[b[1]]++; $(a[1])++; a++++b; 1++b; $1; $++i; ++$1; 2^-3^2 }",
        false
    ));
    assert!(parse_err("BEGIN { 1++ }", false));
    assert!(parse_err("BEGIN { (a)++ }", false));
    assert!(parse_err("BEGIN { ++1 }", false));

    // `++b ++c` -> `(++b) (++c)`: a prefix operand never takes a postfix operator.
    for (src, want) in [
        ("BEGIN { ++b ++c }", "((++ b) . (++ c))"),
        ("BEGIN { --b --c }", "((-- b) . (-- c))"),
    ] {
        assert!(tree(src, true) == want);
    }
    assert!(!parse_err(
        "BEGIN { ++a[1] ++c; ++$1 --c; ++$i ++c; $++i++; ++b^2; -++b --c }",
        true
    ));
    assert!(parse_err("BEGIN { ++b++ }", false));
    assert!(parse_err("BEGIN { ++$i++ }", false));
    assert!(parse_err("BEGIN { ++b ++1 }", false));

    // `(e1, e2) in arr` and `e1 in arr`
    assert!(tree("BEGIN { (a, b + 1) in arr }", false) == "((a, (b + 1)) in arr)");
    assert!(!parse_err("BEGIN { k in arr }", false));
    assert!(parse_err("BEGIN { (a, b) + 1 }", false));
    assert!(parse_err("BEGIN { () }", false));

    // `getline` forms and `getline / 2` division
    assert!(tree("BEGIN { getline / 2 }", false) == "((getline) / 2)");
    assert!(tree("BEGIN { getline x < \"a\" \"b\" }", false) == r#"(getline x < ("a" . "b"))"#);
    assert!(
        tree("BEGIN { \"echo \" \"1\" | getline y }", false) == r#"(("echo " . "1") | getline y)"#
    );

    // `"cmd" | getline [lvalue] > 0` compares the getline result.
    for (src, want) in [
        ("BEGIN { \"c\" | getline > 0 }", r#"(("c" | getline) > 0)"#),
        (
            "BEGIN { \"c\" | getline x > 0 }",
            r#"(("c" | getline x) > 0)"#,
        ),
        (
            "BEGIN { \"c\" | getline a[1] > 0 }",
            r#"(("c" | getline a[1]) > 0)"#,
        ),
        (
            "BEGIN { \"c\" | getline $1 > 0 }",
            r#"(("c" | getline $1) > 0)"#,
        ),
    ] {
        assert!(tree(src, true) == want);
    }
    assert!(!parse_err(
        "BEGIN { while (\"c\" | getline > 0) n++; for (; \"c\" | getline x > 0;) n++ }",
        true
    ));
    assert!(!parse_err(
        "BEGIN { getline; getline $1; getline a[1, 2]; \"c\" | getline }",
        false
    ));
    assert!(parse_err("BEGIN { getline a[] }", false));
    assert!(parse_err("BEGIN { \"c\" | getline a[] }", false));
    assert!(!parse_err("BEGIN { x = 2**3 }", false));
    assert!(parse_err("BEGIN { x = 2**3 }", true));
}

#[test]
fn parser_printarg_default_vs_posix_print_a_b_redirections_and_print_x_getline() {
    // `print 1 > 2` -> Trunc to `2`
    assert!(tree("BEGIN { print 1 > 2 }", false) == "print 1 Trunc 2");

    // `print (1 > 2)` -> single arg `Group(Rel(Gt, 1, 2))`, no redirect
    assert!(tree("BEGIN { print (1 > 2) }", true) == "print [(1 > 2)]");

    // Locked rule 7: `print "x" | getline` -> output pipe redirect whose target is `getline`
    for pi in 0..2 {
        let posix = pi == 1;
        assert!(tree("BEGIN { print \"x\" | getline }", posix) == r#"print "x" Pipe (getline)"#);
    }

    // `print (a, b)`, `print (1, 2) in a`, `print (1) + 2`, `print (1), 2`, `>>`, full target expr
    assert!(
        tree("BEGIN { print (a, b) >> \"d\" \"f\" }", true) == r#"print a, b Append ("d" . "f")"#
    );
    assert!(tree("BEGIN { print (1, 2) in a }", true) == "print ((1, 2) in a)");
    assert!(!parse_err(
        "BEGIN { print (1) + 2; print (1), 2; print > \"f\"; printf \"%s\", x; printf (\"%s\", x) }",
        true
    ));
    assert!(!parse_err("BEGIN { print (\"x\" | getline) }", true));

    // Default vs `--posix` PrintArg naked relops & input functions
    assert!(!parse_err("BEGIN { print 1 < 2 }", false));
    assert!(!parse_err("BEGIN { print getline }", false));
    assert!(!parse_err("BEGIN { print getline x < \"f\" }", false));
    assert!(parse_err("BEGIN { print 1 < 2 > \"f\" }", false));
    assert!(parse_err("BEGIN { print 1 < 2 >> \"f\" }", false));
    assert!(!parse_err(
        "BEGIN { print (1 < 2) > \"f\"; print ((1 < 2), \"a\") > \"f\" }",
        false
    ));

    assert!(parse_err("BEGIN { print 1 < 2 }", true));
    assert!(parse_err("BEGIN { print 1 == 2 }", true));
    assert!(parse_err("BEGIN { print getline }", true));
    assert!(parse_err("BEGIN { print getline x < \"f\" }", true));
    assert!(!parse_err(
        "BEGIN { print (1 < 2); print (getline); print (getline x < \"f\"); print a ~ /x/ }",
        true
    ));

    // Bare `printf` and empty parens rejected in both modes
    assert!(parse_err("BEGIN { printf }", false));
    assert!(parse_err("BEGIN { printf }", true));
    assert!(parse_err("BEGIN { printf > \"f\" }", false));
    assert!(parse_err("BEGIN { print () }", false));
    assert!(parse_err("BEGIN { printf () }", false));
    assert!(parse_err("BEGIN { print (1, 2), 3 }", false));
}

#[test]
fn parser_unified_builtin_arity_regex_lvalue_args_and_safe_enforcement() {
    assert!(!parse_err(
        "BEGIN { x = (int(rand())); y = (int(length())); z = (f(g())); w = length + 1; u = sin (0) }",
        false
    ));
    assert!(!parse_err(
        "BEGIN { srand(); srand(1); fflush(); fflush(\"\"); close(\"f\") }",
        false
    ));

    // `f (1)` is concat, NOT a call (POSIX zero-whitespace rule for user functions).
    assert!(tree("BEGIN { f (1) }", false) == "(f . [1])");

    // Regex-taking builtins preserve raw `RegexLit`; `index` rejects it.
    assert!(tree("BEGIN { sub(/a/, \"b\", $1) }", false) == r#"Sub(/a/, "b", $1)"#);
    assert!(tree("BEGIN { match(s, /a/) }", false) == "Match(s, /a/)");
    assert!(tree("BEGIN { split(s, a, /:/) }", false) == "Split(s, a, /:/)");
    assert!(parse_err("BEGIN { index(s, /a/) }", false));
    assert!(parse_err("BEGIN { sub(/a/, \"b\", 1) }", false));
    assert!(parse_err("BEGIN { split(s, 1) }", false));
    assert!(parse_err("BEGIN { split(s, (a)) }", false));

    // Unified arity failures (including 2+-token inner args).
    assert!(parse_err("BEGIN { int(split(1+0)) }", false));
    assert!(parse_err("BEGIN { print 1 + int(atan2(1+0)) }", false));
    assert!(parse_err("BEGIN { print int(rand(1+0)) }", false));
    assert!(parse_err("BEGIN { print int(substr(1+0)) }", false));
    assert!(parse_err(
        "BEGIN { print int(substr(\"a\", 1, 2, 3)) }",
        false
    ));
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
    assert!(parse_safe_ok(
        "BEGIN { getline; getline x; print x; close(\"f\") }"
    ));
}

#[test]
fn parser_statements_standalone_str_next_nextfile_in_fn_func_under_posix_and_param_collisions() {
    // Standalone `"str"` statement allowed.
    assert!(tree("BEGIN { \"str\" }", true) == r#""str""#);

    // `next` / `nextfile` allowed in rules and functions, rejected in BEGIN/END.
    assert!(!parse_err(
        "function f() { next; nextfile } { next; nextfile }",
        true
    ));
    assert!(parse_err("BEGIN { next }", false));
    assert!(parse_err("END { nextfile }", false));

    // `break` / `continue` / `return` / `exit`.
    assert!(!parse_err(
        "function f(x) { while (x) { break; continue } return x } BEGIN { exit 1 }",
        true
    ));
    assert!(!parse_err(
        "BEGIN { do { break } while (0); for (;;) break; for (k in a) continue }",
        true
    ));
    assert!(!parse_err(
        "BEGIN { for (i = 0; i < 3; i++) x += i; for (k in a; k < 2; k++) x += k }",
        true
    ));
    for block in ["BEGIN", "END", "", "function f()"] {
        assert!(
            parse_err_msg(&format!("{block} {{ break }}")).as_deref()
                == Some("break illegal outside of loops")
        );
        assert!(
            parse_err_msg(&format!("{block} {{ continue }}")).as_deref()
                == Some("continue illegal outside of loops")
        );
    }
    for block in ["BEGIN", "END"] {
        assert!(
            parse_err_msg(&format!("{block} {{ while (1) next }}")).as_deref()
                == Some(&format!("illegal next or nextfile from {block}"))
        );
        assert!(
            parse_err_msg(&format!("{block} {{ nextfile }}")).as_deref()
                == Some(&format!("illegal next or nextfile from {block}"))
        );
    }
    assert!(parse_err("BEGIN { return 1 }", false));
    assert!(parse_err("{ return }", false));

    // `if`/`else` dangling else and separators.
    assert!(!parse_err(
        "BEGIN { if (a) if (b) x = 1; else y = 2 }",
        true
    ));
    assert!(!parse_err("BEGIN { if (a) { x = 1 }; else x = 2 }", true));
    assert!(parse_err("BEGIN { if (a) x = 1 else x = 2 }", true));

    // `delete`.
    assert!(!parse_err("BEGIN { delete a; delete a[1, 2] }", true));
    assert!(parse_err("BEGIN { delete a[] }", true));

    // `func` allowed default, rejected as function keyword under `--posix`.
    let fd = parse_ok("func f(x) { return x + 1 }", false, UTF8);
    assert!(
        fd.funcs.len() == 1 && fd.name(fd.funcs[0].name) == "f" && fd.funcs[0].params.len() == 1
    );
    assert!(parse_err("func f(x) { return x + 1 }", true));
    assert!(!parse_err("BEGIN { func = 1 }", true));
    let fp = parse_ok("func f() { print 1 }", true, UTF8);
    assert!(fp.funcs.is_empty());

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
}

#[test]
fn parser_10_000_deep_iterative_nesting_int_parens_braces_dollars_if_assign_and_depth_cap() {
    let d = 10_000;

    let mut s_int = Vec::from("BEGIN { print ");
    push_repeat(&mut s_int, "int(", d);
    s_int.push(b'1');
    push_repeat(&mut s_int, ")", d);
    s_int.push_str(" }");
    assert!(!parse_err(s_int, false));

    let mut s_paren = Vec::from("BEGIN { print ");
    push_repeat(&mut s_paren, "(1+", d);
    s_paren.push(b'0');
    push_repeat(&mut s_paren, ")", d);
    s_paren.push_str(" }");
    assert!(!parse_err(s_paren, false));

    let mut s_brace = Vec::from("BEGIN ");
    push_repeat(&mut s_brace, "{", d);
    s_brace.push_str("print 1");
    push_repeat(&mut s_brace, "}", d);
    assert!(!parse_err(s_brace, false));

    let mut s_dollar = Vec::from("BEGIN { print ");
    push_repeat(&mut s_dollar, "$", d);
    s_dollar.push_str("0 }");
    assert!(!parse_err(s_dollar, false));

    let mut s_if = Vec::from("BEGIN { ");
    push_repeat(&mut s_if, "if (1) ", d);
    s_if.push_str("x = 1 }");
    assert!(!parse_err(s_if, false));

    let mut s_asgn = Vec::from("BEGIN { ");
    push_repeat(&mut s_asgn, "a = ", d);
    s_asgn.push_str("1 }");
    assert!(!parse_err(s_asgn, false));

    // Exceeding `MAX_PARSE_DEPTH` (65,536) fails cleanly with `ParseError` (expr and stmt stacks).
    // (Note: `print (...)` consumes the outermost `(` in `parse_print_stmt`, so test `x = (...)`.)
    let over = MAX_DEPTH + 1;
    let mut s_over = Vec::from("BEGIN { x = ");
    push_repeat(&mut s_over, "(", over);
    s_over.push(b'1');
    push_repeat(&mut s_over, ")", over);
    s_over.push_str(" }");
    let expr_failed = parse_err(s_over, false);
    assert!(expr_failed);

    let mut b_over = Vec::from("BEGIN ");
    push_repeat(&mut b_over, "{", over);
    b_over.push_str("print 1");
    push_repeat(&mut b_over, "}", over);
    let stmt_failed = parse_err(b_over, false);
    assert!(stmt_failed);
}

#[test]
fn parser_extra_edge_cases_logical_newlines_assign_newline_sub_regex_promo_for_header_print_block_else()
 {
    assert!(!parse_err("BEGIN { x = a &&\n b ||\n c }", true));
    assert!(parse_err("BEGIN { x =\n 1 }", false));
    assert!(!parse_err(
        "BEGIN { for (print 1; i < 2; print i++ > \"f\") ; }",
        true
    ));
    assert!(!parse_err(
        "BEGIN { if (a) { if (b) x = 1 } else y = 2 }",
        true
    ));
    assert!(!parse_err(
        "BEGIN { if (1) x = 1; else if (2) x = 2; else x = 3 }",
        true
    ));
    assert!(!parse_err("BEGIN { int(int(\")\" ~ /\\)/) + 1) }", true));
    assert!(!parse_err("BEGIN { if (getline x < f > 0) print x }", true));

    // `sub(/a/ "c", "b")` promotes `/a/` to `$0 ~ /a/` because CAT consumes it as LHS.
    assert!(tree("BEGIN { sub(/a/ \"c\", \"b\") }", true) == r#"Sub((($0 ~ /a/) . "c"), "b")"#);
}
