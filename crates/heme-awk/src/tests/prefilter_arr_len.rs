//! `apps/bawk2/prefilter_arr_len_tests.blood`.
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
use crate::tests_parser::*;
#[allow(unused_imports)]
use crate::tests_pinv::*;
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

pub(crate) fn prefilter_len_check(src: &str, input: &str, want: &str) -> Result<(), rt::OneOf2<CompileError, ParseError>> {
let ast = parse_program_safe(vt_bytes(src), false, Encoding::Utf8, false).map_err(rt::OneOf2::B)?;
let mut re_cache = RegexCache::new();
let prog = compile_and_optimize(ast, &mut re_cache, &CompileOpts { safe_mode: false, posix_mode: false, enc: Encoding::Utf8, cli_vars: Vec::new() }).map_err(rt::OneOf2::A)?;
assert!(prog.guard_equivalent);
assert!(matches!(prog.main_exact_rule, Some(_)));
let (rc, out, err) = vt_run_balanced(src, input, false, false);
assert_eq!(rc, 0);
assert!(matches!(err, None));
assert_eq!(&*out, AsRef::<str>::as_ref(&want));
assert_eq!(&*vt_mem_str(src, input), AsRef::<str>::as_ref(&want));
Ok(())
}

#[test]
fn length_array_returns_element_count_inside_guard_equivalent_literal_rules() {
rt::testing::check(|| {
let lines = "a b c\nx\na a\n";
prefilter_len_check("/a/ { split($0, q); print length(q) }", lines, "3\n2\n")?;
prefilter_len_check("/a|z/ { split($0, q); print length(q) }", "a b\ny\nz c d\n", "2\n3\n")?;
prefilter_len_check("index($0, \"a\") { split($0, q); print length(q) }", lines, "3\n2\n")?;
prefilter_len_check("{ if (/a/) { split($0, q); print length(q) } }", lines, "3\n2\n")?;
prefilter_len_check("/a/ { seen[$2]; print length(seen) }", "a b\nx y\na c\n", "1\n2\n")?;
prefilter_len_check("BEGIN { x = \"hello\" } /a/ { split($0, q); print length(q) }", lines, "3\n2\n")?;
prefilter_len_check("function fill(a) { a[1] = 1; a[2] = 2 } /a/ { fill(arr); print length(arr) }", "a\nx\na\n", "2\n2\n")?;
prefilter_len_check("/a/ { s = \"abcd\"; print length(s), length(uninit_var) }", "a\n", "4 0\n")?;
let (rc_argv, out_argv, err_argv) = vt_run_balanced("/a/ { print (length(ARGV) >= 1) }", "a\n", false, false);
assert_eq!(rc_argv, 0);
assert!(matches!(err_argv, None));
assert_eq!(&*out_argv, "1\n");
// Also verify `length(x)` where `x` is passed to a helper only after the `length` call.
prefilter_len_check("function mark(a) { a[1] = 1 } /a/ { n = length(arr); mark(arr); print n }", "a\nx\na\n", "0\n1\n")?;
Ok(())
});
}

#[test]
fn guard_equivalent_prefilter_preserves_global_stores_through_whole_program_dce() {
rt::testing::check(|| {
let lines = "ab1\nxx\nab2\n";
let call_body = "print g(3); m = NR; g(1); print m";
// Direct rule-body stores across an inlined call label survive on four guard-equivalent shapes.
prefilter_len_check(&rt::text(&[&"function g(x) { return x } /ab/ { ", &call_body, &" }"]), lines, "3\n1\n3\n3\n")?;
prefilter_len_check(&rt::text(&[&"function g(x) { return x } /ab|cd/ { ", &call_body, &" }"]), "ab1\nxx\ncd2\n", "3\n1\n3\n3\n")?;
prefilter_len_check(&rt::text(&[&"function g(x) { return x } index($0, \"ab\") { ", &call_body, &" }"]), lines, "3\n1\n3\n3\n")?;
prefilter_len_check(&rt::text(&[&"function g(x) { return x } { if (/ab/) { ", &call_body, &" } }"]), lines, "3\n1\n3\n3\n")?;
// Constant-branch labels without any user call also keep the global store.
prefilter_len_check("/ab/ { if (1) { y = 1 } m = NR; if (1) { y = 2 } print m }", lines, "1\n3\n")?;
// String, numeric, length(m), and record-span ($0) globals survive before a later mutation.
prefilter_len_check("function g(x) { return x } /ab/ { print g(3); m = \"hi\"; g(1); print length(m), m }", lines, "3\n2 hi\n3\n2 hi\n")?;
prefilter_len_check("function g(x) { return x } /ab/ { print g(3); m = NR; g(1); print m + 10 }", lines, "3\n11\n3\n13\n")?;
prefilter_len_check("function g(x) { return x } /ab/ { print g(3); m = $0; g(1); $0 = \"ZZ\"; print m }", lines, "3\nab1\n3\nab2\n")?;
// Stores inside inlined helpers survive because FN_MAIN_EXACT is inlined before Pass 4 DCE.
prefilter_len_check("function g() { m = 5 } /ab/ { g(); print m }", "ab\n", "5\n")?;
prefilter_len_check("function g(x) { m = x } /ab/ { g(NR); print m }", lines, "1\n3\n")?;
prefilter_len_check("function h() { m = 7 } function g() { h() } /ab/ { g(); print m }", lines, "7\n7\n")?;
// Pure guard calls keep the candidate; impure guard calls drop it after Pass 5 effects.
prefilter_len_check("function p() { return 1 } function g() { m = 4 } (0 && p()) || /ab/ { g(); print m }", lines, "4\n4\n")?;
let imp_src = "function f() { print \"s\"; return 1 } (f() && 0) || /ab/ { m = 1; print m }";
let imp_ast = parse_program_safe(vt_bytes(imp_src), false, Encoding::Utf8, false)?;
let mut imp_re = RegexCache::new();
let imp_prog = compile_and_optimize(imp_ast, &mut imp_re, &CompileOpts { safe_mode: false, posix_mode: false, enc: Encoding::Utf8, cli_vars: Vec::new() })?;
assert!(!imp_prog.guard_equivalent);
assert!(matches!(imp_prog.main_exact_rule, None));
assert_eq!(&*vt_mem_str(imp_src, lines), "s\n1\ns\ns\n1\n");
let dead_imp = "function f() { print \"s\"; return 1 } (0 && f()) || /ab/ { print NR }";
let dead_ast = parse_program_safe(vt_bytes(dead_imp), false, Encoding::Utf8, false)?;
let mut dead_re = RegexCache::new();
let dead_prog = compile_and_optimize(dead_ast, &mut dead_re, &CompileOpts { safe_mode: false, posix_mode: false, enc: Encoding::Utf8, cli_vars: Vec::new() })?;
assert!(!dead_prog.guard_equivalent);
assert!(matches!(dead_prog.main_exact_rule, None));
assert_eq!(&*vt_mem_str(dead_imp, lines), "1\n3\n");
Ok(())
});
}
