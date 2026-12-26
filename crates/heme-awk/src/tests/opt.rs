//! Port of `opt_tests.blood`.
//!
//! Blood builds most of its trees by hand; the same programs are written as source here.
//!
//! Its optimizer finds the types of variables before it runs a program, and refuses to turn
//! a loop into a numeric one when some value might not be a number. Here every loop over
//! plain numbers gets a numeric version, which looks at the values when it starts and leaves
//! them to the ordinary code if they are not numbers. Where Blood checks that no numeric
//! loop was made, the results of the program are checked instead.
//!
//! Blood also records all effects of a program in one mask. Here each question has its own
//! answer: whether records are counted, whether END needs the last record, how many fields
//! are wanted, and whether a statement can change the record under a later rule.

use super::*;
use crate::prefilter::{Prefilter, is_safe};
use crate::tests::*;

fn t_parse_compile(src: impl AsRef<[u8]>) -> Program {
    compile_src(src, UTF8, false).expect("program")
}

fn t_parse_compile_fails(src: &str) -> bool {
    compile_src(src, UTF8, false).is_err()
}

/// Runs a program without input and returns its output.
fn run(src: &str) -> String {
    run_on(src, "")
}

fn run_on(src: &str, stdin: &str) -> String {
    let (code, out, err) = vt_run_balanced(src, stdin, false, false);
    assert!(code == 0 && err.is_none(), "{src}: {err:?}");
    out
}

fn count(p: &Program, f: impl Fn(&Op) -> bool) -> usize {
    p.code.iter().filter(|op| f(op)).count()
}

fn is_call(op: &Op) -> bool {
    matches!(op, Op::Call { .. })
}

fn is_num_loop(op: &Op) -> bool {
    matches!(op, Op::NumLoop { .. })
}

fn main_code(p: &Program) -> &[Op] {
    let s = p.main.as_ref().expect("main rules");
    &p.code[s.entry..s.end]
}

/// Positions within the main rules.
fn positions(p: &Program, f: impl Fn(&Op) -> bool) -> Vec<usize> {
    let code = main_code(p).iter().enumerate();
    code.filter(|(_, op)| f(op)).map(|(i, _)| i).collect()
}

/// Whether the main rules of two programs are the same instructions on the same operands.
fn t_prog_main_eq(a: &Program, b: &Program) -> bool {
    main_code(a) == main_code(b) && a.args == b.args && a.consts == b.consts
}

/// Passing the prefilter is all the condition asks for.
fn guard_equivalent(p: &Program) -> bool {
    p.exact_body.is_some()
}

fn lit(s: &str) -> Prefilter {
    Prefilter::Lit(s.into())
}

/// Whether a later rule can still rely on what the record was like before `stmt`.
fn may_clobber_rec(funcs: &str, stmt: &str) -> bool {
    let p = t_parse_compile(format!("{funcs} /aa/ {{ {stmt} }} /bb/ {{ print 1 }}"));
    match p.prefilter {
        Prefilter::Any => true,
        Prefilter::AnyOf(v) => {
            assert!(v == [b"aa", b"bb"]);
            false
        }
        p => panic!("unexpected {p:?}"),
    }
}

const MANDEL: &str = "BEGIN { sum = 0; for (k = 0; k < 4; k++) { cr = -0.5 + k * 0.6; ci = 0.0; zr = 0.0; zi = 0.0; it = 0; while (it < 50 && zr * zr + zi * zi <= 4.0) { t = zr * zr - zi * zi + cr; zi = 2.0 * zr * zi + ci; zr = t; it++ } sum += it } print sum }";

#[test]
fn opt_if_1_and_if_0_constant_fold() {
    let prog1 = t_parse_compile("/ERR/ { if (1) print 42 }");
    let prog2 = t_parse_compile("/ERR/ { print 42 }");
    // The folded condition leaves its number behind among the constants.
    let ops = |p: &Program| {
        main_code(p)
            .iter()
            .map(std::mem::discriminant)
            .collect::<Vec<_>>()
    };
    assert!(ops(&prog1) == ops(&prog2));
    assert!(guard_equivalent(&prog1));
    let gone = t_parse_compile("/ERR/ { if (0) print 42 }");
    assert!(count(&gone, |op| matches!(op, Op::Print { .. })) == 0);
}

#[test]
fn opt_prefilter_index_match_side_effect_and_eq() {
    // 1. index($0, "ERR")
    let p_idx = t_parse_compile("index($0, \"ERR\")");
    assert!(guard_equivalent(&p_idx));
    assert!(p_idx.prefilter == lit("ERR"));

    // 2. match($0, /ERR/) also sets RSTART and RLENGTH.
    let p_m = t_parse_compile("match($0, /ERR/)");
    assert!(p_m.prefilter == Prefilter::Any);
    assert!(!guard_equivalent(&p_m));

    // 3. side_effect() && /ERR/
    let p_se = t_parse_compile("function side_effect() { return ++g } side_effect() && /ERR/");
    assert!(p_se.prefilter == Prefilter::Any);
    assert!(!guard_equivalent(&p_se));

    // 4. $0 == "ERR" needs the text, but more than that.
    let p_eq = t_parse_compile("$0 == \"ERR\"");
    assert!(!guard_equivalent(&p_eq));
    assert!(p_eq.prefilter == lit("ERR"));
}

#[test]
fn opt_small_function_inlining_eliminates_callfn() {
    let prog = t_parse_compile("function f(x) { return x * 2 } { print f($3) }");
    let calls = main_code(&prog).iter().filter(|op| is_call(op)).count();
    assert!(calls == 0);
}

#[test]
fn opt_nf_i_normalizes_to_i_nf() {
    let p1 = t_parse_compile("{ print (NF >= i) }");
    let p2 = t_parse_compile("{ print (i <= NF) }");
    let ops = |p: &Program| -> Vec<RelOp> {
        let cmp = |op: &Op| match op {
            Op::Cmp { op, .. } => Some(*op),
            _ => None,
        };
        p.code.iter().filter_map(cmp).collect()
    };
    assert!(ops(&p1) == [RelOp::Le]);
    assert!(ops(&p2) == [RelOp::Le]);
    assert!(p1.code.len() == p2.code.len());
}

#[test]
fn opt_s_s_x_identical_to_s_x() {
    let p1 = t_parse_compile("{ s = s + x; print s }");
    let p2 = t_parse_compile("{ s += x; print s }");
    assert!(t_prog_main_eq(&p1, &p2));
}

/// Blood's compiler checks a tree again for what `-safe` forbids. Here only the parser does.
#[test]
fn opt_safe_ir_verifier_rejects_system_print_redir_and_file_pipe_getline() {
    for src in [
        "BEGIN { int(system(\"id\")) }",
        "BEGIN { print 1 > \"out\" }",
        "BEGIN { \"cmd\" | getline }",
    ] {
        let r = crate::parser::parse(src.as_bytes(), false, UTF8, true);
        assert!(r.is_err_and(|e| e.safe));
    }
}

/// Blood's integer loops list where to go on in floating point. Here such a loop goes on
/// with the same instructions on the other kind of number.
#[test]
fn opt_numloopplan_for_s_i_3_and_s_i_3_with_deoptpoint() {
    let src = |k: &str| {
        format!("BEGIN {{ K = 1000; s = 0; for (i = 0; i < K; i++) s += i * {k}; print s }}")
    };
    for (k, want) in [("3", "1498500\n"), ("(-3)", "-1498500\n")] {
        let p = t_parse_compile(src(k));
        assert!(p.loops.len() == 1);
        assert!(count(&p, is_num_loop) == 1);
        // The loop was not replaced by its result: it still jumps back.
        let back = p.loops[0].code.iter().enumerate().any(|(pc, op)| match op {
            NumOp::Jmp { t } | NumOp::JTrue { t, .. } => usize::from(*t) <= pc,
            NumOp::JLt { t, .. }
            | NumOp::JNotLt { t, .. }
            | NumOp::JLe { t, .. }
            | NumOp::JNotLe { t, .. }
            | NumOp::JEq { t, .. }
            | NumOp::JNe { t, .. } => usize::from(*t) <= pc,
            _ => false,
        });
        assert!(back);
        assert!(run(&src(k)) == want);
    }
    let p_neg = t_parse_compile(src("(-3)"));
    // `-3` is a constant of the loop.
    assert!(p_neg.loops[0].consts.iter().any(|c| c.1 == -3.0));
    assert!(
        !p_neg.loops[0]
            .code
            .iter()
            .any(|op| matches!(op, NumOp::Neg { .. }))
    );
    // A loop of sums runs on integers.
    let sum = t_parse_compile("BEGIN { s = 0; for (i = 0; i < 1000; i++) s += i; print s }");
    assert!(sum.loops.len() == 1 && sum.loops[0].integers);
}

#[test]
fn opt_prefilter_comparisons_and_or_caps_range_rule_and_earlier_0_mutation() {
    let p1 = t_parse_compile("index($0, \"ERR\") > 0");
    assert!(guard_equivalent(&p1));
    assert!(p1.prefilter == lit("ERR"));

    // The text alone is not enough when more follows.
    let p2 = t_parse_compile("function se() { return ++g } index($0, \"ERR\") && se()");
    assert!(!guard_equivalent(&p2));
    assert!(p2.prefilter == lit("ERR"));

    let p3 = t_parse_compile("/START/, /END/");
    assert!(p3.prefilter == Prefilter::Any);
    assert!(!guard_equivalent(&p3));

    // An earlier rule changes the record.
    let p4 = t_parse_compile("/AAA/ { $0 = \"BBB\" } /BBB/");
    assert!(p4.prefilter == Prefilter::Any);

    // More than 16 alternatives.
    let any: Vec<_> = (0..20).map(|k| format!("/K{k}/")).collect();
    assert!(t_parse_compile(any[..2].join(" || ")).prefilter != Prefilter::Any);
    assert!(t_parse_compile(any.join(" || ")).prefilter == Prefilter::Any);
}

#[test]
fn opt_dead_sprintf_fusion_respects_whole_program_liveness() {
    let fused = |p: &Program| count(p, |op| matches!(op, Op::Printf { ln: true, .. }));
    let sprintf = |p: &Program| count(p, |op| matches!(op, Op::Sprintf { .. }));
    let p1 = t_parse_compile("BEGIN { s = sprintf(\"%d\", 7); print s }");
    assert!(fused(&p1) == 1);
    assert!(sprintf(&p1) == 0);
    // END still reads the variable.
    let p2 = t_parse_compile("BEGIN { s = sprintf(\"%d\", 7); print s } END { print s }");
    assert!(fused(&p2) == 0);
    assert!(sprintf(&p2) == 1);
}

#[test]
fn opt_preserve_0_0_trapping_div0_array_vivification_and_symkind() {
    // -0 keeps its sign, 1 / 0 stays although nobody wants it, and so does a[1].
    let p = t_parse_compile("BEGIN { print -0; 1 / 0; arr[1] }");
    let is_neg_zero = |c: &Const| matches!(c, Const::Num(x) if x.to_bits() == 1 << 63);
    assert!(p.consts.iter().any(is_neg_zero));
    let is_div = |op: &Op| {
        matches!(
            op,
            Op::Arith {
                op: ArithOp::Div,
                ..
            }
        )
    };
    assert!(count(&p, is_div) == 1);
    assert!(count(&p, |op| matches!(op, Op::Get { .. })) == 1);

    // length(u) does not decide what `u` is.
    let p2 = t_parse_compile("BEGIN { print length(u); u[1] = 42 }");
    assert!(p2.globals == [("u".to_string(), true)]);

    // A number given to a function that wants an array.
    assert!(t_parse_compile_fails(
        "function takes_arr(p) { p[1] } BEGIN { takes_arr(99) }"
    ));
}

#[test]
fn opt_10k_deep_nested_expression_lowers_iteratively_without_stack_overflow() {
    let src = format!("BEGIN {{ print 1{} }}", " + 1".repeat(10_000));
    let p = t_parse_compile(&src);
    assert!(p.begin.is_some());
    assert!(run(&src) == "10001\n");
}

#[test]
fn opt_f64_default_numloopplan_for_division_loop_and_pinv_before_field_store() {
    let src = "BEGIN { s = 0; for (i = 1; i <= 10; i++) s += 1 / i; print s }";
    let p = t_parse_compile(src);
    assert!(p.loops.len() == 1);
    assert!(!p.loops[0].integers);
    assert!(run(src) == "2.92897\n");
}

#[test]
fn opt_p1_regressions_pf_meet_exact_cmpfieldnum_end_demand_forin_array_numloop_guards() {
    // A condition is no longer exact when a part of it is unknown or left out.
    for (src, any_of) in [
        ("/foo/ && NR == 1 { print }", false),
        ("NR == 1 && /foo/ { print }", false),
        ("/foo/ && /bar|baz/ { print }", false),
        ("/bar|baz/ && /foo/ { print }", true),
    ] {
        let p = t_parse_compile(src);
        assert!(!guard_equivalent(&p));
        if any_of {
            assert!(matches!(p.prefilter, Prefilter::AnyOf(_)));
        } else {
            assert!(p.prefilter == lit("foo"));
        }
    }
    let p_e =
        t_parse_compile("/a/ && /b/ && /c/ && /d/ && /e/ && /f/ && /g/ && /h/ && /i/ { print }");
    assert!(!guard_equivalent(&p_e));

    // Sums from a set and an unset variable.
    for src in [
        "BEGIN { s = 0; for (i = 0; i < 100; i++) s += i; print s }",
        "BEGIN { for (i = 0; i < 100; i++) s += i; print s }",
    ] {
        assert!(t_parse_compile(src).loops.len() == 1);
        assert!(run(src) == "4950\n");
    }
    // Text in a variable that the loop would assign a number.
    assert!(
        run(
            "function f(a,   i) { for (i = 0; i < 0; i++) a = 1; return a } BEGIN { print f(\"hi\") }"
        ) == "hi\n"
    );
    let prog = "BEGIN { n = 0; if (ARGC > 99) n = 1; for (i = 0; i < n; i++) x = 1; print x }";
    assert!(vt_cli(["-v", "x=foo", prog], "").1 == "foo\n");
    assert!(
        run(
            "BEGIN { x = 1; sub(/1/, \"a\", x); n = 0; if (ARGC > 99) n = 1; for (i = 0; i < n; i++) x = 2; print x }"
        ) == "a\n"
    );

    // Comparing a field in END needs the last record.
    assert!(t_parse_compile("END { print ($1 == 42) }").end_uses_record);
    assert!(t_parse_compile("END { k = 1; print ($k == 42) }").end_uses_record);

    // The variable of a for-in loop cannot be an array.
    assert!(t_parse_compile_fails(
        "function f(a) { for (a in a) print 1 } BEGIN { x[1] = 1; f(x) }"
    ));
    assert!(t_parse_compile_fails(
        "BEGIN { a[1] = 1; for (a in a) print 1 }"
    ));
    assert!(t_parse_compile_fails(
        "BEGIN { b[1] = 1; for (a in b) print 1; a[1] = 2 }"
    ));
}

#[test]
fn opt_r2_numloopplan_writeback_and_possibly_uninit_stg_guards() {
    let p_main = t_parse_compile("{ for (i = 0; i < 1; i++) y = ++x; print y }");
    assert!(p_main.loops.len() == 1);
    for src in [
        "BEGIN { s = 0; for (i = 0; i < 1000; i++) s += i * 3; print s }",
        "BEGIN { for (i = 0; i < 1000; i++) s += i * 3; print s }",
    ] {
        assert!(t_parse_compile(src).loops.len() == 1);
        assert!(run(src) == "1498500\n");
    }

    // Copying a variable that is not set leaves the copy unset.
    assert!(
        run("BEGIN { for (i = 0; i < 1; i++) { if (i == 10) q = 7; z = q } print \"<\" z \">\" }")
            == "<>\n"
    );
    assert!(
        run(
            "BEGIN { if (ARGC > 99) x = 1; y = 5; for (i = 0; i < 1; i++) y = x; print \"<\" y \">\" }"
        ) == "<>\n"
    );
}

#[test]
fn opt_r4_exit_lbl_bypass_monotonic_pass5_movv_and_live_in_out_loop_reg_guards() {
    // Jumps past a loop do not store what it would have.
    assert!(
        run_on(
            "BEGIN { x = 7 } { if (NR == 2) do { t++; y = ++x } while (t < 1); print y }",
            "a\nb\n"
        ) == "\n8\n"
    );
    assert!(
        run("BEGIN { x = 42; y = 7; if (ARGC > 100) while (1) x = 2; print x, y }") == "42 7\n"
    );

    // Values that may be text.
    assert!(
        run("BEGIN { x = (ARGC > 0 ? FS : 1); for (i = 0; i < 1; i++) r = !x; print r }") == "0\n"
    );
    assert!(
        run(
            "BEGIN { a[1] = \"9\"; a[2] = \"10\"; x = (ARGC > 0 ? a[1] : 1); y = (ARGC > 0 ? a[2] : 1); for (i = 0; i < 1; i++) r = (x < y); print r }"
        ) == "0\n"
    );

    // Parameters that live on before or after a loop of an inlined function.
    assert!(
        run(
            "function f(a) { for (i = 0; i < 1; i++) { x = a + 1; a = 2 }; return x } BEGIN { if (ARGC) q = 7; print f(q) }"
        ) == "8\n"
    );
    assert!(
        run("function f(a) { for (i = 0; i < 1; i++) a = 2; return a } BEGIN { print f(7) }")
            == "2\n"
    );
    assert!(
        run("function f(a) { for (i = 0; i < 1; i++) a = a + 3; return a } BEGIN { print f(4) }")
            == "7\n"
    );

    // The hot loops still have a numeric version.
    for src in [
        "BEGIN { s = 0; for (i = 0; i < 50000000; i++) s += i * 3; print s }",
        "BEGIN { for (i = 0; i < 50000000; i++) s += i * 3; print s }",
        MANDEL,
    ] {
        assert!(t_parse_compile(src).loops.len() == 1);
    }
    assert!(run(MANDEL) == "105\n");
}

#[test]
fn opt_needs_nr_fnr_tracks_sub_gsub_on_nr_fnr_helpers_deep_chains_and_stays_false_otherwise() {
    let p_sub_nr = t_parse_compile("/hit/ { print sub(/^3$/, \"9\", NR) }");
    assert!(p_sub_nr.uses_nr);
    let p_gsub_fnr = t_parse_compile("/hit/ { print gsub(/^3$/, \"9\", FNR) }");
    assert!(p_gsub_fnr.uses_nr);
    let p_end_nr = t_parse_compile("/hit/ { } END { print sub(/^3$/, \"9\", NR) }");
    assert!(p_end_nr.uses_nr);
    let p_end_fnr = t_parse_compile("/hit/ { } END { print gsub(/^3$/, \"9\", FNR) }");
    assert!(p_end_fnr.uses_nr);
    let p_hlp_main = t_parse_compile(
        "function h(n) { if (n > 0) return h(n - 1); return sub(/^3$/, \"9\", NR) } /hit/ { print h(0) }",
    );
    assert!(p_hlp_main.uses_nr);
    let p_hlp_end = t_parse_compile(
        "function h(n) { if (n > 0) return h(n - 1); return gsub(/^3$/, \"9\", FNR) } /hit/ { } END { print h(0) }",
    );
    assert!(p_hlp_end.uses_nr);

    // 35-deep non-inlined reverse-order call chain reading NR counts records as well.
    let chain = "function f0(n){if(n>0)return f0(n-1);return f1(0)} function f1(n){if(n>0)return f1(n-1);return f2(0)} function f2(n){if(n>0)return f2(n-1);return f3(0)} function f3(n){if(n>0)return f3(n-1);return f4(0)} function f4(n){if(n>0)return f4(n-1);return f5(0)} function f5(n){if(n>0)return f5(n-1);return f6(0)} function f6(n){if(n>0)return f6(n-1);return f7(0)} function f7(n){if(n>0)return f7(n-1);return f8(0)} function f8(n){if(n>0)return f8(n-1);return f9(0)} function f9(n){if(n>0)return f9(n-1);return f10(0)} function f10(n){if(n>0)return f10(n-1);return f11(0)} function f11(n){if(n>0)return f11(n-1);return f12(0)} function f12(n){if(n>0)return f12(n-1);return f13(0)} function f13(n){if(n>0)return f13(n-1);return f14(0)} function f14(n){if(n>0)return f14(n-1);return f15(0)} function f15(n){if(n>0)return f15(n-1);return f16(0)} function f16(n){if(n>0)return f16(n-1);return f17(0)} function f17(n){if(n>0)return f17(n-1);return f18(0)} function f18(n){if(n>0)return f18(n-1);return f19(0)} function f19(n){if(n>0)return f19(n-1);return f20(0)} function f20(n){if(n>0)return f20(n-1);return f21(0)} function f21(n){if(n>0)return f21(n-1);return f22(0)} function f22(n){if(n>0)return f22(n-1);return f23(0)} function f23(n){if(n>0)return f23(n-1);return f24(0)} function f24(n){if(n>0)return f24(n-1);return f25(0)} function f25(n){if(n>0)return f25(n-1);return f26(0)} function f26(n){if(n>0)return f26(n-1);return f27(0)} function f27(n){if(n>0)return f27(n-1);return f28(0)} function f28(n){if(n>0)return f28(n-1);return f29(0)} function f29(n){if(n>0)return f29(n-1);return f30(0)} function f30(n){if(n>0)return f30(n-1);return f31(0)} function f31(n){if(n>0)return f31(n-1);return f32(0)} function f32(n){if(n>0)return f32(n-1);return f33(0)} function f33(n){if(n>0)return f33(n-1);return f34(0)} function f34(n){if(n>0)return f34(n-1);return NR} /hit/ { print f0(0) }";
    let p_chain = t_parse_compile(chain);
    assert!(p_chain.uses_nr);

    // Non-NR/FNR programs and hot benchmarks must keep needs_nr_fnr == false.
    let p_plain = t_parse_compile("/hit/ { print $1 }");
    assert!(!p_plain.uses_nr);
    let p_sub_fld = t_parse_compile("/hit/ { print sub(/x/, \"y\", $1) }");
    assert!(!p_sub_fld.uses_nr);
    let p_sub_nf = t_parse_compile("/hit/ { print sub(/1/, \"2\", NF) }");
    assert!(!p_sub_nf.uses_nr);
    let p_gl_nr = t_parse_compile("/hit/ { getline NR; print $1 }");
    assert!(!p_gl_nr.uses_nr);
    let p_err = t_parse_compile("/ERR/ { print $1, $3 }");
    assert!(!p_err.uses_nr);
    let p_ap = t_parse_compile(
        "/\"(GET|POST) \\/api\\/v[12]\\// && $9 >= 400 { a[$9]+=$10; c[$9]++ } END { for (k in a) print k, c[k], a[k] }",
    );
    assert!(!p_ap.uses_nr);
    let p_fq = t_parse_compile(
        "{ if ((getline seq) <= 0 || (getline sep) <= 0 || (getline qual) <= 0) exit 2; if (length(seq) == length(qual)) { reads++; bases += length(seq) } } END { print reads, bases }",
    );
    assert!(!p_fq.uses_nr);
}

#[test]
fn opt_compute_direct_effects_parity_for_subop_getline_match_and_unknown_special_tags() {
    // `sub` on NF reads and writes it, and rebuilds the record.
    assert!(may_clobber_rec("", "sub(/2/, \"1\", NF)"));
    assert!(!t_parse_compile("{ sub(/2/, \"1\", NF) }").uses_nr);
    assert!(t_parse_compile("/hit/ { } END { print sub(/3/, \"9\", NF) }").end_uses_record);

    // On NR and FNR it reads the count.
    assert!(t_parse_compile("{ gsub(/3/, \"9\", NR) }").uses_nr);
    assert!(t_parse_compile("{ sub(/3/, \"9\", FNR) }").uses_nr);

    // FS applies from the next record on.
    assert!(
        run_on(
            "NR == 1 { sub(/ /, \",\", FS); print $1 } NR == 2 { print $1 }",
            "a b\nc,d\n"
        ) == "a\nc\n"
    );

    // A field with a constant number raises the number of fields to split; $0 needs none
    // and $k needs all.
    assert!(t_parse_compile("{ sub(/a/, \"b\", $3) }").last_field == 3);
    assert!(t_parse_compile("{ sub(/a/, \"b\") }").last_field == 0);
    assert!(t_parse_compile("{ sub(/a/, \"b\", $k) }").last_field == usize::MAX);

    // On an element it creates the element, in a global or a local array.
    assert!(run_on("{ sub(/a/, \"b\", g[1]) } END { print length(g) }", "x\n") == "1\n");
    assert!(
        run_on(
            "function h(n, loc) { if (n > 0) return h(n - 1); sub(/a/, \"b\", loc[1]); return length(loc) } { print h(0) }",
            "x\n"
        ) == "1\n"
    );

    // `getline` into fields and special variables is an assignment to them.
    assert!(!t_parse_compile("END { getline < \"f\" }").end_uses_record);
    assert!(t_parse_compile("{ getline $2 < \"f\" }").last_field == 2);
    assert!(may_clobber_rec("", "getline $2 < \"f\""));
    assert!(t_parse_compile("/hit/ { } END { getline $2 < \"f\" }").end_uses_record);
    assert!(t_parse_compile("{ getline $k < \"f\" }").last_field == usize::MAX);
    assert!(!t_parse_compile("{ getline NR < \"f\" }").uses_nr);
    assert!(may_clobber_rec("", "getline NF < \"f\""));
    assert!(!t_parse_compile("{ \"echo 9\" | getline NR }").uses_nr);

    // Creating an element by `getline` waits until there is something to store.
    let p = t_parse_compile("{ getline a[1] < \"f\" }");
    assert!(p.getlines.len() == 1 && matches!(p.getlines[0].target, Some(Place::Elem(..))));
    assert!(run("BEGIN { getline a[1] < \"/none\"; print length(a) }") == "0\n");

    // `match` sets RSTART and RLENGTH.
    assert!(run_on("{ match($0, /a/); print RSTART, RLENGTH }", "xa\n") == "2 1\n");

    // Blood ends with special variables it does not know, by number. They are an enum here.
}

#[test]
fn opt_range_rules_clear_state_before_action_or_default_print() {
    let on = |op: &Op| matches!(op, Op::SetRange { on: true, .. });
    let off = |op: &Op| matches!(op, Op::SetRange { on: false, .. });
    let print = |op: &Op| matches!(op, Op::Print { .. });
    // Blood has a copy of the action for each way into the range; here there is one.
    let p_rdef = t_parse_compile("/start/, /end/");
    let (a, b, c) = (
        positions(&p_rdef, on),
        positions(&p_rdef, off),
        positions(&p_rdef, print),
    );
    assert!(a.len() == 1 && b.len() == 1 && c.len() == 1);
    assert!(a[0] < b[0] && b[0] < c[0]);

    let p_ract = t_parse_compile("/start/, /end/ { print; next }");
    let next = positions(&p_ract, |op| matches!(op, Op::Next));
    let (a, b) = (positions(&p_ract, on), positions(&p_ract, off));
    assert!(a.len() == 1 && b.len() == 1 && next.len() == 1);
    assert!(a[0] < b[0] && b[0] < next[0]);
    let input = "start\n1\nend\n2\n";
    assert!(
        run_on("/start/, /end/ { print; next } { print \"-\" }", input) == "start\n1\nend\n-\n"
    );
}

#[test]
fn opt_aliased_local_array_ops_set_eff_writes_global_and_disable_prefilter() {
    // What a function does to an array parameter is done to the caller's array.
    for (body, want) in [
        ("return a[1]", "1"),
        ("a[1] = 2; return 1", "1"),
        ("a[1] += 2; return 1", "1"),
        ("return sub(/a/, \"b\", a[1])", "1"),
        ("return split(\"x y\", a)", "2"),
    ] {
        let f = format!("function f(n, a) {{ if (n > 0) return f(n - 1, a); {body} }}");
        let p = t_parse_compile(format!("{f} f(0, g) && /ERR/ {{ print }}"));
        assert!(p.prefilter == Prefilter::Any);
        let src = format!("{f} {{ f(0, g) }} END {{ print length(g) }}");
        assert!(run_on(&src, "x\n") == format!("{want}\n"));
    }
    for body in [
        "delete a[1]; return 1",
        "delete a; return 1",
        "return (getline a[1] < \"f\")",
    ] {
        let f = format!("function f(n, a) {{ if (n > 0) return f(n - 1, a); {body} }}");
        let p = t_parse_compile(format!("{f} f(0, g) && /ERR/ {{ print }}"));
        assert!(p.prefilter == Prefilter::Any);
    }
}

#[test]
fn opt_cmpfieldnum_dce_requires_constant_field_flag() {
    // Nobody reads `x`, but a field number that is computed may be out of range.
    let is_cmp = |op: &Op| matches!(op, Op::Cmp { .. });
    let src = "{ y = 1; k = -1; x = (y == $k) }";
    assert!(count(&t_parse_compile(src), |op| matches!(op, Op::FieldNo { .. })) == 1);
    let (code, _, err) = vt_run_balanced(src, "a\n", false, false);
    assert!(code == 2 && err.is_some());
    assert!(count(&t_parse_compile("{ y = 1; x = (y == $1) }"), is_cmp) == 0);
}

#[test]
fn opt_licm_keeps_ldspec_nf_inside_loop_when_sub_targets_nf() {
    let is_nf = |op: &Op| {
        matches!(
            op,
            Op::Special {
                sv: Special::Nf,
                ..
            } | Op::SpecialNum {
                sv: Special::Nf,
                ..
            }
        )
    };
    // The first instruction of the loop, and the jump back to it.
    let back_edge = |p: &Program| {
        let entry = p.main.as_ref().unwrap().entry;
        let mut edges = main_code(p).iter().enumerate().filter_map(|(pc, op)| {
            let mut op = *op;
            let t = *op.target()? as usize - entry;
            (t < pc).then_some((t, pc))
        });
        edges.next().expect("a loop")
    };
    let p = t_parse_compile("{ i = 0; while (i < 2) { print NF; sub(/./, \"1\", NF); i++ } }");
    let (header, back) = back_edge(&p);
    let at = positions(&p, is_nf);
    assert!(!at.is_empty());
    assert!(at.iter().all(|pc| (header..=back).contains(pc)));

    let p = t_parse_compile(
        "{ i = 0; s = \"a\"; while (i < 2) { print NF; sub(/./, \"1\", s); i++ } }",
    );
    let (header, _) = back_edge(&p);
    assert!(positions(&p, is_nf).iter().any(|pc| *pc < header));
}

/// Blood keeps globals that are always numbers without a tag, unless one is also cleared as
/// an array. Globals always have a tag here, so only the programs are checked.
#[test]
fn opt_pass8d_unbox_globals_inspects_arrdelall_dst() {
    assert!(run("BEGIN { x = 1; if (ARGC > 0) x = 2; a[1] = 3; delete a; print x }") == "2\n");
    let p = t_parse_compile("BEGIN { x = 1; if (ARGC > 0) x = 2; a[1] = 3; delete a; print x }");
    assert!(p.globals == [("x".to_string(), false), ("a".to_string(), true)]);
    assert!(count(&p, |op| matches!(op, Op::Clear { .. })) == 1);
}

#[test]
fn opt_bare_scalar_call_args_snapshot_in_evaluation_order_while_arrays_stay_by_ref() {
    // Inlined and non-inlined global scalar mutated by a later argument or callee.
    let (c1, o1, e1) = vt_run_balanced(
        "function f(a, b) { return a \" \" b } BEGIN { x = 1; print f(x, x = 2), x }",
        "",
        false,
        false,
    );
    assert!(c1 == 0u8 && o1 == "1 2 2\n" && e1.is_none());
    let (c2, o2, e2) = vt_run_balanced(
        "function f(a, b) { if (0) return f(a, b); return a \" \" b } BEGIN { x = 1; print f(x, x = 2), x }",
        "",
        false,
        false,
    );
    assert!(c2 == 0u8 && o2 == "1 2 2\n" && e2.is_none());
    let (c3, o3, e3) = vt_run_balanced(
        "function bump() { if (0) return bump(); x = 9; return 9 } function f(a, b) { if (0) return f(a, b); return a \" \" b } BEGIN { x = 4; print f((x), bump()), x }",
        "",
        false,
        false,
    );
    assert!(c3 == 0u8 && o3 == "4 9 9\n" && e3.is_none());

    // Inlined and non-inlined local scalar, plus uninitialized scalar mutated later.
    let (c4, o4, e4) = vt_run_balanced(
        "function f(a, b) { if (0) return f(a, b); return a \" \" b } function h(x) { if (0) return h(x); return f(x, x = 2) \" \" x } BEGIN { print h(1) }",
        "",
        false,
        false,
    );
    assert!(c4 == 0u8 && o4 == "1 2 2\n" && e4.is_none());
    let (c5, o5, e5) = vt_run_balanced(
        "function f(a, b) { return a \" \" b } function h(x) { return f(x, x = 2) \" \" x } BEGIN { print h(1) }",
        "",
        false,
        false,
    );
    assert!(c5 == 0u8 && o5 == "1 2 2\n" && e5.is_none());
    let (c6, o6, e6) = vt_run_balanced(
        "function f(a, b) { if (0) return f(a, b); return \"[\" a \"][\" b \"]\" } BEGIN { print f(u, u = 2), u }",
        "",
        false,
        false,
    );
    assert!(c6 == 0u8 && o6 == "[][2] 2\n" && e6.is_none());

    // Dynamic string snapshot stays distinct and StrPool-balanced.
    let (c7, o7, e7) = vt_run_balanced(
        "function f(a, b) { if (0) return f(a, b); return a \"|\" b } BEGIN { s = sprintf(\"%s\", \"hi\"); print f(s, s = s \"!\"), s }",
        "",
        false,
        false,
    );
    assert!(c7 == 0u8 && o7 == "hi|hi! hi!\n" && e7.is_none());

    // Arrays, ARGV, and uncommitted variables remain pass-by-ref and uncommitted.
    let (c8, o8, e8) = vt_run_balanced(
        "function g(p) { p[2] = 7 } BEGIN { g(a); print a[2] }",
        "",
        false,
        false,
    );
    assert!(c8 == 0u8 && o8 == "7\n" && e8.is_none());
    let (c9, o9, e9) = vt_run_balanced(
        "function g(p) { if (0) return g(p); p[2] = 7 } BEGIN { g(a); print a[2] }",
        "",
        false,
        false,
    );
    assert!(c9 == 0u8 && o9 == "7\n" && e9.is_none());
    let (c10, o10, e10) = vt_run_balanced(
        "function f(arr, a, b) { if (0) return f(arr, a, b); return arr[0] \" \" a \" \" b } BEGIN { x = 3; print f(ARGV, x, x = 5), x }",
        "",
        false,
        false,
    );
    assert!(c10 == 0u8 && o10 == "bawk2 3 5 5\n" && e10.is_none());
    let (c11, o11, e11) = vt_run_balanced(
        "function n(p) { if (0) return n(p); return length(p) } BEGIN { print n(a); a[1] = 42; print n(a); print n(u) }",
        "",
        false,
        false,
    );
    assert!(c11 == 0u8 && o11 == "0\n1\n0\n" && e11.is_none());

    // Guard-equivalent main_exact lowering also snapshots scalars and keeps arrays by-ref.
    let exact_src = "function f(a, b) { if (0) return f(a, b); return a \" \" b } BEGIN { x = 1 } /ERR/ { print f(x, x = 2), x }";
    let p_exact = t_parse_compile(exact_src);
    assert!(guard_equivalent(&p_exact));
    let (c12, o12, e12) = vt_run_balanced(exact_src, "ERR\n", false, false);
    assert!(c12 == 0u8 && o12 == "1 2 2\n" && e12.is_none());
    let (c13, o13, e13) = vt_run_balanced(
        "function g(p) { if (0) return g(p); p[1] = 9 } /ERR/ { g(a); print a[1] }",
        "ERR\n",
        false,
        false,
    );
    assert!(c13 == 0u8 && o13 == "9\n" && e13.is_none());
}

fn t_repeat_bytes(pat: &[u8], count: usize) -> Vec<u8> {
    pat.repeat(count)
}

fn t_utf8_only_invalid(xs: &[u8]) -> bool {
    !is_safe(xs, UTF8) && is_safe(xs, SINGLE)
}

#[test]
fn opt_is_safe_needle_enforces_empty_newline_and_rfc_3629_utf_8() {
    // Empty and newline-bearing needles are rejected in both encodings.
    let empty = Vec::<u8>::new();
    assert!(!is_safe(&empty[..], UTF8));
    assert!(!is_safe(&empty[..], SINGLE));
    assert!(!is_safe(b"\n", UTF8));
    assert!(!is_safe(b"\n", SINGLE));
    assert!(!is_safe("a\nb".as_bytes(), UTF8));
    assert!(!is_safe("a\nb".as_bytes(), SINGLE));

    // Valid ASCII, regex metacharacters, and NUL stay accepted by is_safe_needle
    // here; the pattern itself decides whether they are operators.
    assert!(is_safe("ERR".as_bytes(), UTF8));
    assert!(is_safe("ERR".as_bytes(), SINGLE));
    assert!(is_safe(&[0x00u8], UTF8));
    assert!(is_safe(&[b'a', 0x00u8, b'b'], SINGLE));
    assert!(is_safe(".^$*+?()[]{}|\\".as_bytes(), UTF8));
    assert!(is_safe(".^$*+?()[]{}|\\".as_bytes(), SINGLE));
    assert!(!crate::input::is_literal(b"a.b", UTF8));

    // Valid 2/3/4-byte UTF-8, including RFC 3629 boundary code points.
    assert!(is_safe(&[0xc2u8, 0x80u8], UTF8)); // U+0080
    assert!(is_safe(&[0xdfu8, 0xbfu8], UTF8)); // U+07FF
    assert!(is_safe(&[0xe0u8, 0xa0u8, 0x80u8], UTF8)); // U+0800
    assert!(is_safe(&[0xedu8, 0x9fu8, 0xbfu8], UTF8)); // U+D7FF
    assert!(is_safe(&[0xeeu8, 0x80u8, 0x80u8], UTF8)); // U+E000
    assert!(is_safe(&[0xefu8, 0xbfu8, 0xbfu8], UTF8)); // U+FFFF
    assert!(is_safe(&[0xf0u8, 0x90u8, 0x80u8, 0x80u8], UTF8)); // U+10000
    assert!(is_safe(&[0xf4u8, 0x8fu8, 0xbfu8, 0xbfu8], UTF8)); // U+10FFFF

    // Valid ASCII and multi-byte needles past 32-byte and 64/67-byte validator thresholds.
    let ascii_40 = t_repeat_bytes(b"a", 40);
    let ascii_72 = t_repeat_bytes(b"b", 72);
    let utf8_40 = t_repeat_bytes(&[0xc3u8, 0xa9u8], 20);
    let utf8_72 = t_repeat_bytes(&[0xf0u8, 0x9fu8, 0x98u8, 0x80u8], 18);
    let utf8_75 = t_repeat_bytes(&[0xe2u8, 0x82u8, 0xacu8], 25);
    assert!(is_safe(&ascii_40[..], UTF8));
    assert!(is_safe(&ascii_72[..], UTF8));
    assert!(is_safe(&utf8_40[..], UTF8));
    assert!(is_safe(&utf8_72[..], UTF8));
    assert!(is_safe(&utf8_75[..], UTF8));

    // Stray continuations and invalid single lead bytes.
    assert!(t_utf8_only_invalid(&[0x80u8]));
    assert!(t_utf8_only_invalid(&[0xbfu8]));
    assert!(t_utf8_only_invalid(&[0xc0u8]));
    assert!(t_utf8_only_invalid(&[0xc1u8]));
    assert!(t_utf8_only_invalid(&[0xf5u8]));
    assert!(t_utf8_only_invalid(&[0xffu8]));

    // Truncated multi-byte sequences.
    assert!(t_utf8_only_invalid(&[0xc2u8]));
    assert!(t_utf8_only_invalid(&[0xe0u8, 0xa0u8]));
    assert!(t_utf8_only_invalid(&[0xf0u8, 0x90u8, 0x80u8]));
    assert!(t_utf8_only_invalid(&[b'a', 0xc3u8]));

    // Overlong 2/3/4-byte forms.
    assert!(t_utf8_only_invalid(&[0xc0u8, 0x80u8]));
    assert!(t_utf8_only_invalid(&[0xc0u8, 0xafu8]));
    assert!(t_utf8_only_invalid(&[0xc1u8, 0xbfu8]));
    assert!(t_utf8_only_invalid(&[0xe0u8, 0x80u8, 0x80u8]));
    assert!(t_utf8_only_invalid(&[0xe0u8, 0x9fu8, 0xbfu8]));
    assert!(t_utf8_only_invalid(&[0xf0u8, 0x80u8, 0x80u8, 0x80u8]));
    assert!(t_utf8_only_invalid(&[0xf0u8, 0x8fu8, 0xbfu8, 0xbfu8]));

    // Surrogates (U+D800, U+DFFF) and code points above U+10FFFF.
    assert!(t_utf8_only_invalid(&[0xedu8, 0xa0u8, 0x80u8]));
    assert!(t_utf8_only_invalid(&[0xedu8, 0xbfu8, 0xbfu8]));
    assert!(t_utf8_only_invalid(&[0xf4u8, 0x90u8, 0x80u8, 0x80u8]));
    assert!(t_utf8_only_invalid(&[0xf5u8, 0x80u8, 0x80u8, 0x80u8]));

    // Non-continuation trailing bytes.
    assert!(t_utf8_only_invalid(&[0xc2u8, 0x7fu8]));
    assert!(t_utf8_only_invalid(&[0xe2u8, 0x82u8, 0x20u8]));
    assert!(t_utf8_only_invalid(&[0xf0u8, 0x9fu8, 0x98u8, 0xc0u8]));

    // Long needles (> 32 and > 64/67 bytes) with invalid UTF-8 or embedded newline.
    let mut bad_40 = t_repeat_bytes(b"a", 40);
    bad_40.push_bytes(&[0xedu8, 0xa0u8, 0x80u8]);
    assert!(t_utf8_only_invalid(&bad_40[..]));

    let mut bad_mid_76 = t_repeat_bytes(b"a", 63);
    bad_mid_76.push_bytes(&[0xedu8, 0xa0u8, 0x80u8]);
    bad_mid_76.push_bytes(b"0123456789");
    assert!(t_utf8_only_invalid(&bad_mid_76[..]));

    let mut bad_76 = t_repeat_bytes(&[0xc3u8, 0xa9u8], 36);
    bad_76.push_bytes(&[0xf4u8, 0x90u8, 0x80u8, 0x80u8]);
    assert!(t_utf8_only_invalid(&bad_76[..]));

    let mut trunc_70 = t_repeat_bytes(b"x", 70);
    trunc_70.push(0xe2u8);
    assert!(t_utf8_only_invalid(&trunc_70[..]));

    let mut nl_72 = t_repeat_bytes(&[0xc3u8, 0xa9u8], 36);
    nl_72.push(b'\n');
    assert!(!is_safe(&nl_72[..], UTF8));
    assert!(!is_safe(&nl_72[..], SINGLE));
}

fn t_deep_chain_awk(depth: usize, leaf_body: &str, tail: &str) -> String {
    let mut buf = String::new();
    for i in 0..depth {
        let body = if i + 1 == depth {
            leaf_body.to_string()
        } else {
            format!("return f{}(0)", i + 1)
        };
        buf += &format!("function f{i}(n){{if(n>0)return f{i}(n-1);{body}}}\n");
    }
    buf + tail
}

/// Blood gives up after 32 calls in a row and then assumes the worst of everything. Here
/// effects spread as far as they go, so programs keep what is known about them.
#[test]
fn opt_pass5_non_convergence_widens_reads_rec_effects_max_field_and_writes_specials() {
    let src_rec = t_deep_chain_awk(35, "return $0", "/hit/ { } END { print f0(0) }");
    let p_rec = t_parse_compile(&src_rec);
    assert!(p_rec.end_uses_record && !p_rec.uses_nr);
    assert!(run_on(&src_rec, "alpha\nbeta\n") == "beta\n");

    let src_nr = t_deep_chain_awk(35, "return NR", "/hit/ { } END { print f0(0) }");
    let p_nr = t_parse_compile(&src_nr);
    assert!(p_nr.uses_nr && !p_nr.end_uses_record);
    assert!(run_on(&src_nr, "alpha\nbeta\n") == "2\n");

    let leaf = "$4 = \"z\"; FS = \",\"; return 1";
    let p_eff = t_parse_compile(t_deep_chain_awk(35, leaf, "f0(0) && /ERR/ { print }"));
    assert!(p_eff.last_field >= 4);
    assert!(p_eff.prefilter == Prefilter::Any);
    assert!(!p_eff.end_uses_record);
    assert!(may_clobber_rec(&t_deep_chain_awk(35, leaf, ""), "f0(0)"));

    // The condition has an effect on records that do not match.
    let src_imp = t_deep_chain_awk(
        35,
        "g++; return 1",
        "f0(0) && /ERR/ { print } END { print g }",
    );
    assert!(run_on(&src_imp, "miss\n") == "1\n");

    let p_ok = t_parse_compile(t_deep_chain_awk(
        3,
        "return 1",
        "f0(0) && /ERR/ { print } END { print 1 }",
    ));
    assert!(!p_ok.uses_nr && !p_ok.end_uses_record);
    assert!(p_ok.last_field == 0);
    assert!(!may_clobber_rec(
        &t_deep_chain_awk(3, "return 1", ""),
        "f0(0)"
    ));
}

#[test]
fn opt_pass4_local_reads_preserves_stl_read_by_local_arrlen() {
    // The assignment is only read by `length`.
    let src = "function f(s) { s = \"abcd\"; return length(s) } function g(a) { a[1] = 10; a[2] = 20; return length(a) } BEGIN { print f(\"x\"), g(b) }";
    assert!(run(src) == "4 2\n");
    // One that nobody reads goes away.
    let p = t_parse_compile(
        "function f(s, t) { if (0) return f(s); s = \"abcd\"; t = \"abcd\"; return length(s) } BEGIN { print f(\"x\") }",
    );
    let text = p
        .consts
        .iter()
        .position(|c| *c == Const::Str(b"abcd".to_vec()))
        .unwrap();
    let text = Opd::new(Tag::Const, text as u32);
    let sets = count(&p, |op| matches!(op, Op::Set { a, .. } if *a == text));
    let direct = p.args.contains(&text);
    assert!(sets + usize::from(direct) == 1);
}

/// An optimizer with one call of function 0 with `args`.
fn one_call(args: Vec<Arg>) -> Opt {
    let mut p = Program::default();
    p.calls.push(CallMeta { func: 0, args });
    Opt {
        p,
        labels: 1,
        body: None,
        num_consts: HashMap::new(),
        clobbers: vec![],
    }
}

fn callee(kinds: Vec<Kind>) -> Unit {
    Unit {
        code: vec![Op::Return { a: Opd::NONE }, Op::End],
        params: kinds.len(),
        values: kinds.len() + 1,
        nums: 1,
        kinds,
    }
}

/// Blood tells parameters from other locals and has instructions that keep a function from
/// being inlined. Here all locals are parameters, and the numeric loops come later.
#[test]
fn opt_inline_call_site_ignores_extra_args_past_n_params_and_leaves_state_untouched_on_reject() {
    let val = |i| Arg::Val(vreg(i));
    let argv = Arg::Arr(Arr::shared(1));
    for (kinds, args) in [
        // A local array gets no array from the caller.
        (vec![Kind::Scalar, Kind::Array], vec![val(0)]),
        // An array parameter gets a value.
        (vec![Kind::Scalar, Kind::Array], vec![val(0), val(0)]),
        // A scalar parameter gets an array.
        (vec![Kind::Scalar, Kind::Scalar], vec![val(0), argv]),
    ] {
        let mut o = one_call(args);
        let mut u = callee(vec![]);
        let mut out = vec![Op::End];
        let before = (u.values, u.nums, u.code.clone(), o.labels, o.p.args.len());
        assert!(!o.call_body(&callee(kinds), 0, 0, &mut u, &mut out));
        let after = (u.values, u.nums, u.code.clone(), o.labels, o.p.args.len());
        assert!(after == before && out == [Op::End]);
        assert!(o.p.calls.len() == 1 && o.p.subs.is_empty() && o.p.getlines.is_empty());
    }

    // An extra argument is still evaluated.
    let src_ok = "function f(a) { return a + 1 } BEGIN { print f(41, x = 9), x }";
    assert!(count(&t_parse_compile(src_ok), is_call) == 0);
    assert!(run(src_ok) == "42 9\n");
    assert!(
        run(
            "function f(a, tmp) { tmp[1] = a; return tmp[1] } function g() { return f(7) } BEGIN { print g() }"
        ) == "7\n"
    );

    // A parameter without an argument starts unset.
    let mut o = one_call(vec![val(0)]);
    let mut u = callee(vec![]);
    u.values = 2;
    let mut out = vec![];
    let scalars = callee(vec![Kind::Scalar, Kind::Scalar]);
    assert!(o.call_body(&scalars, 1, 0, &mut u, &mut out));
    assert!(out.len() >= 2);
    assert!(matches!(out[0], Op::Set { a, .. } if a == vreg(0)));
    let Op::Set { a, .. } = out[1] else {
        panic!("not a copy")
    };
    assert!(o.p.consts[a.index()] == Const::Uninit);
}
