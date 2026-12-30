//! `apps/bawk2/pinv_tests.blood`.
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

pub(crate) fn has_pinv_before(prog: &CompiledProg, target: Op) -> bool {
let pin_tag = Op::PinV.bytecode_tag();
let tgt_tag = target.bytecode_tag();
for i in 1..prog.code.len() as u64 {
if prog.code[i as usize].op == tgt_tag && prog.code[(i - 1) as usize].op == pin_tag {
return true;
}
}
false
}

#[test]
fn opt_pinv_precedes_subop_and_stspec_on_record_clobbering_specials_only() {
rt::testing::check(|| {
let clobber_subs: [Str; 5] = [Str::lit("{ print $2, sub(/3/, \"1\", NF) }"), Str::lit("{ print $2, sub(/ /, \",\", FS) }"), Str::lit("{ print $2, sub(/\\n/, \"\", RS) }"), Str::lit("{ print $2, gsub(/ /, \",\", OFS) }"), Str::lit("{ print $2, sub(/g/, \"f\", CONVFMT) }")];
for src in clobber_subs.iter() {
let p = t_parse_compile(src, &t_opts())?;
assert!(has_pinv_before(&p, Op::SubOp));
}
let p_st_nf = t_parse_compile("{ print $2, (NF = 1) }", &t_opts())?;
assert!(has_pinv_before(&p_st_nf, Op::StSpec));
let p_st_ofs = t_parse_compile("{ print $2, (OFS = \",\") }", &t_opts())?;
assert!(has_pinv_before(&p_st_ofs, Op::StSpec));
let p_sub_nr = t_parse_compile("{ print $2, sub(/1/, \"2\", NR) }", &t_opts())?;
assert!(!p_sub_nr.main_effects.has(EFF_MAY_CLOBBER_REC));
assert_eq!(t_count_op(&p_sub_nr, Op::PinV), 0);
let p_sub_ors = t_parse_compile("{ print $2, sub(/\\n/, \"!\", ORS) }", &t_opts())?;
assert!(!p_sub_ors.main_effects.has(EFF_MAY_CLOBBER_REC));
assert_eq!(t_count_op(&p_sub_ors, Op::PinV), 0);
let p_st_nr = t_parse_compile("{ print $2, (NR = 9) }", &t_opts())?;
assert_eq!(t_count_op(&p_st_nr, Op::PinV), 0);
let p_sub_loc = t_parse_compile("function f(x) { if (x) return sub(/a/, \"b\", x) + f(0) } { print $2, f(\"a\") }", &t_opts())?;
assert!(t_count_op(&p_sub_loc, Op::CallFn) >= 1);
assert_eq!(t_count_op(&p_sub_loc, Op::PinV), 0);
// Non-inlined calls containing sub/gsub on non-clobbering specials skip caller-side PinV,
// while record-clobbering specials still propagate EFF_MAY_CLOBBER_REC and pin.
let non_clobber_calls: [Str; 2] = [Str::lit("function f(x) { if (x) return sub(/1/, \"2\", NR) + f(0) } { print $2, f(1) }"), Str::lit("function f(x) { if (x) return gsub(/\\n/, \"!\", ORS) + f(0) } { print $2, f(1) }")];
for src in non_clobber_calls.iter() {
let p = t_parse_compile(src, &t_opts())?;
assert!(t_count_op(&p, Op::CallFn) >= 1);
assert!(!p.main_effects.has(EFF_MAY_CLOBBER_REC));
assert_eq!(t_count_op(&p, Op::PinV), 0);
}
let clobber_calls: [Str; 5] = [Str::lit("function f(x) { if (x) return sub(/3/, \"1\", NF) + f(0) } { print $2, f(1) }"), Str::lit("function f(x) { if (x) return sub(/ /, \",\", FS) + f(0) } { print $2, f(1) }"), Str::lit("function f(x) { if (x) return sub(/\\n/, \"\", RS) + f(0) } { print $2, f(1) }"), Str::lit("function f(x) { if (x) return gsub(/ /, \",\", OFS) + f(0) } { print $2, f(1) }"), Str::lit("function f(x) { if (x) return sub(/g/, \"f\", CONVFMT) + f(0) } { print $2, f(1) }")];
for src in clobber_calls.iter() {
let p = t_parse_compile(src, &t_opts())?;
assert!(p.main_effects.has(EFF_MAY_CLOBBER_REC));
assert!(has_pinv_before(&p, Op::CallFn));
}
Ok(())
});
}

#[test]
fn opt_spec_write_clobbers_rec_fails_closed_on_unknown_tags_and_preserves_sub_output() {
rt::testing::check(|| {
assert!(spec_write_clobbers_rec(SpecialVar::Nf.bytecode_tag() as u32));
assert!(!spec_write_clobbers_rec(SpecialVar::Nr.bytecode_tag() as u32));
assert!(spec_write_clobbers_rec(255));
// Must not truncate 256 + Nr tag down to Nr.
assert!(spec_write_clobbers_rec(256 + SpecialVar::Nr.bytecode_tag() as u32));
let (rc1, out1, err1) = vt_run_balanced("{ print $2, sub(/3/, \"1\", NF), $0 }", "alpha beta gamma\n", false, false);
assert_eq!(rc1, 0);
assert_eq!(&*out1, "beta 1 alpha\n");
assert!(matches!(err1, None));
let (rc2, out2, err2) = vt_run_balanced("{ $1 = \"x\"; print $2, gsub(/ /, \",\", OFS), $0 }", "alpha beta gamma\n", false, false);
assert_eq!(rc2, 0);
assert_eq!(&*out2, "beta,1,x beta gamma\n");
assert!(matches!(err2, None));
Ok(())
});
}
