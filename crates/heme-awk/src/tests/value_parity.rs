//! `apps/bawk2/value_parity_tests.blood`.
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
use crate::tests_vm::*;

pub(crate) fn vp_storage_check(prog_tmpl: &str, stdin_data: &str, want: &str) {
// Each entry is (assign_target, is_local): local storage runs inside `function run(  x)`.
let targets: [Str; 5] = [Str::lit("$0"), Str::lit("$1"), Str::lit("g"), Str::lit("l"), Str::lit("a[1]")];
for i in 0..targets.len() as u64 {
let slot = &targets[i as usize];
let prog: Str = rt::text::replace(prog_tmpl, "__S__", slot);
let full: Str = if slot == "l" {
rt::text(&[&"function __vp_run(  l) { ", &prog, &" } { __vp_run() }"])
} else {
rt::text(&[&"{ ", &prog, &" }"])
};
let (rc, out, _) = vt_run_balanced(&full, stdin_data, false, false);
assert_eq!(rc, 0);
assert_eq!(&*out, AsRef::<str>::as_ref(&want));
}
}

#[test]
fn vm_storage_equivalence_across_0_1_global_local_and_array_element() {
rt::testing::check(|| {
// Integer assignment: numeric vs string comparison and truthiness.
vp_storage_check("__S__ = 10; print (__S__ > 9), (__S__ < 9), (__S__ == 10), (__S__ == \"10\"), (__S__ > \"9\"), (__S__ ? 1 : 0)", "x\n", "1 0 1 1 0 1\n");
vp_storage_check("__S__ = 0; print (__S__ == 0), (__S__ == \"0\"), (__S__ ? 1 : 0)", "x\n", "1 1 0\n");
// Plain string assignment: stays string (lexicographic vs number, "0" is truthy).
vp_storage_check("__S__ = \"10\"; print (__S__ > 9), (__S__ < 9), (__S__ == \"10\"), (__S__ ? 1 : 0)", "x\n", "0 1 1 1\n");
vp_storage_check("__S__ = \"0\"; print (__S__ == 0), (__S__ == \"0\"), (__S__ ? 1 : 0)", "x\n", "1 1 1\n");
vp_storage_check("__S__ = \"007\"; print (__S__ == 7), (__S__ == \"007\"), (__S__ ? 1 : 0)", "x\n", "0 1 1\n");
vp_storage_check("__S__ = \"\"; print (__S__ == 0), (__S__ == \"\"), (__S__ ? 1 : 0)", "x\n", "0 1 0\n");
// Input numeric string (strnum): preserves numeric comparison and falsiness of "0".
// Save fields into globals first so overwriting `$0` or `$1` does not overwrite the source.
vp_storage_check("s0 = $2; s10 = $3; s7 = $4; __S__ = s0; a0 = (__S__ ? 1 : 0); __S__ = s10; a10 = (__S__ > 9); __S__ = s7; a7 = (__S__ == 7); print a0, a10, a7", "k 0 10 007\n", "0 1 1\n");
// Uninitialized value (including overwrite of a prior string via missing array element).
vp_storage_check("__S__ = \"admin\"; __S__ = missing[\"nope\"]; print (__S__ == \"admin\"), (__S__ == 0), (__S__ == \"\"), (__S__ ? 1 : 0)", "x\n", "0 1 1 0\n");
// Full IEEE-754 precision across arithmetic, comparisons, and printf (no 6-digit rounding).
vp_storage_check("__S__ = 1 / 3; printf \"%.12f\\n\", __S__ * 3", "x\n", "1.000000000000\n");
vp_storage_check("__S__ = 1234567 * 1.5; printf \"%.2f %d %d\\n\", __S__ + 0, (__S__ == 1851850.5), (__S__ > 1851850)", "x\n", "1851850.50 1 1\n");
vp_storage_check("v = $2; __S__ = v * 1; print (__S__ < 1000000), (__S__ == 1000000), (__S__ > 1000000)", "a 999999.70\nb 1000000.40\n", "1 0 0\n0 0 1\n");
// Running totals preserve fractional cents.
vp_storage_check("p = $2 * $3; __S__ = p; total += __S__; if (NR == 2) printf \"%.2f\\n\", total", "laptop 13 949.99\ndesk 21 612.45\n", "25211.32\n");
// Formatting respects OFMT for print, CONVFMT for string conversion, and %c for numbers vs strings.
vp_storage_check("OFMT = \"%.2f\"; __S__ = 1234567 * 1.5; print __S__", "x\n", "1851850.50\n");
vp_storage_check("__S__ = 1234567 * 1.5; CONVFMT = \"%.1f\"; print (__S__ \"\"), length(__S__), (__S__ == \"1851850.5\")", "x\n", "1851850.5 9 1\n");
vp_storage_check("__S__ = 65; printf \"[%c]\\n\", __S__", "x\n", "[A]\n");
vp_storage_check("__S__ = \"65\"; printf \"[%c]\\n\", __S__", "x\n", "[6]\n");
// Copy into another variable (including reusing a heap string slot) and increment preserve numeric type.
vp_storage_check("y = \"ab\" \"cd\"; __S__ = 9; ++__S__; y = __S__; print (__S__ > 9), (y > 9), (__S__ == y)", "x\n", "1 1 1\n");
// Non-matching sub preserves numeric provenance; matching sub converts to plain string.
vp_storage_check("__S__ = 10; sub(/9/, \"X\", __S__); b1 = (__S__ > 9); sub(/0/, \"0\", __S__); b2 = (__S__ > 9); print b1, b2", "x\n", "1 0\n");
Ok(())
});
}

#[test]
fn vm_changing_convfmt_leaves_pending_0_rebuild_lazy_while_ofs_stays_eager() {
rt::testing::check(|| {
for (prog, want) in [(Str::lit("{ $2 = 1/3; CONVFMT = \"%.3f\"; print $0, $2 \"\", $2 }"), Str::lit("a 0.333 0.333 0.333333\n")), (Str::lit("{ $2 = 1/3; print $0; CONVFMT = \"%.3f\"; print $0, $2 \"\", $2 }"), Str::lit("a 0.333333\na 0.333333 0.333 0.333333\n")), (Str::lit("{ $2 = 1/3; OFS = \":\"; print $0 }"), Str::lit("a 0.333333\n")), (Str::lit("{ $2 = 1/3; CONVFMT = \"%.2f\"; OFS = \":\"; print $0 }"), Str::lit("a 0.33\n")), (Str::lit("{ $2 = 1/3; OFS = \":\"; CONVFMT = \"%.2f\"; print $0 }"), Str::lit("a 0.333333\n")), (Str::lit("{ $2 = 1/3; CONVFMT = \"%.2f\"; CONVFMT = \"%.4f\"; print $0 }"), Str::lit("a 0.3333\n")), (Str::lit("{ $2 = 1/3; sub(/6g/, \"3f\", CONVFMT); print $0 }"), Str::lit("a 0.333\n")), (Str::lit("{ $2 = 1/3; print $0, (CONVFMT = \"%.3f\"), $0 }"), Str::lit("a 0.333333 %.3f a 0.333333\n")), (Str::lit("{ $2 = 1/3; x = $0; CONVFMT = \"%.2f\"; print $0 }"), Str::lit("a 0.333333\n")), (Str::lit("function f(  x) { x = $0 } { $2 = 1/3; f(); CONVFMT = \"%.2f\"; print $0 }"), Str::lit("a 0.333333\n")), (Str::lit("{ $2 = 1/3; $0; CONVFMT = \"%.2f\"; print $0 }"), Str::lit("a 0.333333\n")), (Str::lit("{ $2 = 1/3; length(); CONVFMT = \"%.2f\"; print $0 }"), Str::lit("a 0.333333\n")), (Str::lit("{ $2 = 1/3; length($0); CONVFMT = \"%.2f\"; print $0 }"), Str::lit("a 0.333333\n")), (Str::lit("{ $2 = 1/3; $0 == \"x\"; CONVFMT = \"%.2f\"; print $0 }"), Str::lit("a 0.333333\n")), (Str::lit("{ $2 = 1/3; $0 + 0; CONVFMT = \"%.2f\"; print $0 }"), Str::lit("a 0.333333\n")), (Str::lit("{ $2 = 1/3; x = ($0 == 0); CONVFMT = \"%.2f\"; print $0 }"), Str::lit("a 0.333333\n")), (Str::lit("{ $2 = 1/3; x = ($0 + 0); CONVFMT = \"%.2f\"; print $0 }"), Str::lit("a 0.333333\n")), (Str::lit("{ $2 = 1/3; /a/; CONVFMT = \"%.2f\"; print $0 }"), Str::lit("a 0.333333\n"))].iter() {
for &posix in [false, true].iter() {
let (rc, out, err) = vt_run_balanced(prog, "a b\n", posix, false);
assert_eq!(rc, 0);
assert_eq!(&*out, AsRef::<str>::as_ref(&want));
assert!(matches!(err, None));
}
}
Ok(())
});
}
