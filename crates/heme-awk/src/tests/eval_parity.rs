//! `apps/bawk2/eval_parity_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_array::*;
#[allow(unused_imports)]
use crate::tests_compound_assign::*;
#[allow(unused_imports)]
use crate::tests_fmt::*;
#[allow(unused_imports)]
use crate::tests_inline_budget::*;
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

/// Counts `MulI` instructions in `plan` with `flags == 1` (suppressed `-0.0` check).
pub(crate) fn count_relaxed_mul_i(plan: &NumLoopPlan) -> u64 {
let tag = NumOp::MulI.bytecode_tag();
let mut count: u64 = 0;
for &ins in (&plan.code).iter() {
if ins.op == tag && (ins.flags & 1) != 0 {
count += 1;
}
}
count
}

#[test]
fn num_loop_i64_plan_preserves_0_0_when_adding_or_subtracting_products_and_negations() {
rt::testing::check(|| {
let sum_two = r#"BEGIN {
        a = -1; b = 0; c = -2; d = 0
        for (i = 0; i < 3; i++) s = a * b + c * d
        printf "%g\n", s
    }"#;
let prog = t_parse_compile(sum_two, &t_opts())?;
assert_eq!(prog.num_loops.len() as u64, 1);
assert_eq!(prog.num_loops[0].n_f, 0);
expect_awk_output(sum_two, "", "-0\n");
assert_eq!(count_relaxed_mul_i(&prog.num_loops[0]), 0);
expect_awk_output(r#"BEGIN { a = -1; b = 0; for (i = 0; i < 3; i++) s = a * b + a * b; printf "%g\n", s }"#, "", "-0\n");
expect_awk_output(r#"BEGIN { a = -1; b = 0; for (i = 0; i < 3; i++) s = a * b + (-b); printf "%g\n", s }"#, "", "-0\n");
expect_awk_output(r#"BEGIN {
            a = -1; b = 0
            for (i = 0; i < 3; i++) { t = a * b; s = (-b) - t }
            printf "%g\n", s
        }"#, "", "0\n");
expect_awk_output(r#"BEGIN {
            a = -1; b = 0
            for (i = 0; i < 3; i++) s = a * b - (-a) * b
            printf "%g\n", s
        }"#, "", "-0\n");
// Accumulating into a non-`-0.0` register keeps the relaxed `MulI` fast path.
let accum = r#"BEGIN { s = 0; for (i = 0; i < 4; i++) s += i * (-3); printf "%g\n", s }"#;
let accum_prog = t_parse_compile(accum, &t_opts())?;
assert_eq!(accum_prog.num_loops.len() as u64, 1);
assert_eq!(accum_prog.num_loops[0].n_f, 0);
assert_eq!(count_relaxed_mul_i(&accum_prog.num_loops[0]), 1);
expect_awk_output(accum, "", "-18\n");
let add_zero = r#"BEGIN {
        a = -1; b = 0; for (i = 0; i < 3; i++) s = a * b + 0; printf "%g\n", s
    }"#;
let add_zero_prog = t_parse_compile(add_zero, &t_opts())?;
assert_eq!(add_zero_prog.num_loops.len() as u64, 1);
assert_eq!(count_relaxed_mul_i(&add_zero_prog.num_loops[0]), 1);
expect_awk_output(add_zero, "", "0\n");
expect_awk_output(r#"BEGIN { s = 0; for (i = 0; i < 3; i++) s -= i * (-3); printf "%g\n", s }"#, "", "9\n");
Ok(())
});
}

#[test]
fn getline_cmd_getline_lval_evaluates_cmd_before_target_lvalue() {
rt::testing::check(|| {
expect_awk_output(r#"function f() { log_s = log_s "C"; return "echo hi" }
function g() { log_s = log_s "L"; return "k" }
BEGIN { r = (f() | getline a[g()]); print r, log_s }"#, "", "-1 CL\n");
expect_awk_output(r#"function f() { log_s = log_s "C"; return "echo hi" }
function g() { log_s = log_s "L"; return 1 }
BEGIN { r = (f() | getline $(g())); print r, log_s }"#, "", "-1 CL\n");
// `$0` captured as `cmd` stays intact when the target subscript overwrites `$0`.
expect_awk_output(r#"BEGIN { $0 = "echo hi"; r = ($0 | getline a[($0 = "")]); print r }"#, "", "-1\n");
let (rc_empty, _, err_empty) = vt_run_balanced(r#"BEGIN { $0 = ""; r = ($0 | getline a[($0 = "echo hi")]); print r }"#, "", false, false);
assert_eq!(rc_empty, 2);
assert!(matches!(err_empty, Some(_)));
Ok(())
});
}

#[test]
fn getline_cmd_getline_lval_runs_evaluated_cmd_and_stores_into_later_lvalue() {
rt::testing::check(|| {
let cases: [(Str, Str); 2] = [(Str::from(r#"BEGIN {
                k = 1
                ("printf " (++k)) | getline a[++k]
                close("printf 2")
                print k, a[2], a[3]
            }"#), Str::lit("3  2\n")), (Str::from(r#"BEGIN {
                $0 = "printf hi"
                $0 | getline a[($0 = "k")]
                close("printf hi")
                print a["k"]
            }"#), Str::lit("hi\n"))];
for (src, want) in cases.iter() {
{
let _layer_3 = rt::sys::stdio::Capture::provide();
let _layer_4 = rt::sys::SystemFs::provide();
let _layer_5 = rt::sys::SystemEnv::provide();
let _layer_6 = rt::sys::SystemProcess::provide();
let _layer_7 = rt::sys::clock::Fixed::provide();
let _layer_8 = rt::sys::random::Fixed::provide();

let rc = exec_raw_args(b"bawk2", &vec![vt_bytes(src)]);
let out = rt::text::from_utf8_lossy(&rt::sys::stdio::Capture::stdout_bytes());
assert_eq!(rc, 0);
assert_eq!(&*out, AsRef::<str>::as_ref(&want));
}
}
Ok(())
});
}

#[test]
fn record_posix_applies_to_regex_rs_compilation_on_main_input_and_getline() {
rt::testing::check(|| {
let (rc_def, out_def, err_def) = vt_run_balanced(r#"BEGIN { RS = "{2}" } { print "<" $0 ">" }"#, "a{2}b", false, false);
assert!(matches!(err_def, None));
assert_eq!(rc_def, 0);
assert_eq!(&*out_def, "<a>\n<b>\n");
let invalid_cases: [(Str, Str); 5] = [(Str::from(r#"BEGIN { RS = "{2}" } { print $0 }"#), Str::lit("a{2}b")), (Str::from(r#"BEGIN { RS = "{2}" } { print $0 }"#), Str::new()), (Str::from(r#"BEGIN { RS = "{2}"; getline x }"#), Str::lit("a{2}b")), (Str::from(r#"BEGIN { RS = "{2}"; getline x < "-" }"#), Str::lit("a{2}b")), (Str::from(r#"BEGIN { RS = "{2}"; getline < "-" }"#), Str::lit("a{2}b"))];
for (src, input) in invalid_cases.iter() {
let (rc, _, err) = vt_run_balanced(src, input, true, false);
assert_eq!(rc, 2);
let Some(msg) = &err else {
assert!(false);
return Ok(());
};
assert!(msg.contains("quantifier"));
}
let (rc_ok, out_ok, err_ok) = vt_run_balanced(r#"BEGIN { RS = "[,;]+" } { print "<" $0 ">" }"#, "a,b;;c", true, false);
assert!(matches!(err_ok, None));
assert_eq!(rc_ok, 0);
assert_eq!(&*out_ok, "<a>\n<b>\n<c>\n");
let (rc_iv, out_iv, err_iv) = vt_run_balanced(r#"BEGIN { RS = "a{2}" } { print "<" $0 ">" }"#, "xaay", true, false);
assert!(matches!(err_iv, None));
assert_eq!(rc_iv, 0);
assert_eq!(&*out_iv, "<x>\n<y>\n");
Ok(())
});
}

#[test]
fn record_nf_preserves_fractional_and_0_0_numeric_overrides_until_reset() {
rt::testing::check(|| {
let prog = r#"BEGIN {
        NF = 2.7; print NF, NF + 0, (NF == 2.7), (NF == 2), (NF > 2), "[" $0 "]"
        NF = 0.5; print NF, "[" $0 "]"
        NF = -0.0; print NF, NF + 0, sprintf("%g", NF)
        NF = -0.5; print NF, NF + 0
        NF = 2.0; print NF
        NF = "2.7"; print NF, NF + 0
        NF = 2.7; print NF++, NF
        NF = 2.7; OFMT = "%.2f"; print NF; OFMT = "%.6g"
        NF = 2.7; $4 = "x"; print NF, "[" $0 "]"
        NF = 2.7; $0 = "p q r"; print NF, "[" $0 "]"
    }"#;
let want = "2.7 2.7 1 0 1 [ ]\n0.5 []\n0 0 -0\n-0.5 -0.5\n2\n2.7 2.7\n2.7 3.7\n2.70\n4 [   x]\n3 [p q r]\n";
for &posix in [false, true].iter() {
let (rc, out, err) = vt_run_balanced(prog, "", posix, false);
assert!(matches!(err, None) && rc == 0);
assert_eq!(&*out, AsRef::<str>::as_ref(&want));
}
expect_awk_output(r#"NR == 1 { NF = 2.7; print NF, "[" $0 "]", "[" $1 "]", "[" $2 "]", "[" $3 "]", "[" $NF "]" } NR == 2 { print NF, "[" $0 "]" }"#, "a b c d\ne f\n", "2.7 [a b] [a] [b] [] [b]\n2 [e f]\n");
for &bad in [r"BEGIN { NF = -1 }", r"BEGIN { NF = 1e20 }", r"BEGIN { NF = sqrt(-1) }"].iter() {
let (rc, _, err) = vt_run_balanced(bad, "", false, false);
assert!(rc == 2 && matches!(err, Some(_)));
}
Ok(())
});
}
