//! `apps/bgrep/types_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_alt_perf::*;
#[allow(unused_imports)]
use crate::tests_binary::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_compression::*;
#[allow(unused_imports)]
use crate::tests_count_simd::*;
#[allow(unused_imports)]
use crate::tests_fragments::*;
#[allow(unused_imports)]
use crate::tests_glob_not::*;
#[allow(unused_imports)]
use crate::tests_l1_bgrep_fast::*;
#[allow(unused_imports)]
use crate::tests_matching::*;
#[allow(unused_imports)]
use crate::tests_output::*;
#[allow(unused_imports)]
use crate::tests_parallel::*;
#[allow(unused_imports)]
use crate::tests_test_helpers::*;
#[allow(unused_imports)]
use crate::tests_walk::*;
#[allow(unused_imports)]
use crate::tests_expanded_parallel::*;

pub(crate) fn t_types_for(argv: &[Str]) -> Result<TypeFilter, Fault> {
Ok(parse_argv(argv)?.types)
}

#[test]
fn type_filter_applies_t_and_t_in_order_so_the_last_matching_flag_wins() {
rt::testing::check(|| {
let empty: TypeFilter = TypeFilter::empty();
assert!(!empty.has_inc && !empty.has_exc);
assert!(type_filter_allows_bytes(&empty, b"a.md"));
assert!(type_filter_allows_bytes(&empty, b"plain"));
assert!(type_filter_allows_bytes(&empty, b"a."));
assert!(type_filter_allows_bytes(&empty, b".rs"));
let attached_order: TypeFilter = t_types_for(&[Str::lit("-l"), Str::lit("-Tmd"), Str::lit("-tmd"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&attached_order, b"a.md"));
assert!(type_filter_allows_bytes(&attached_order, b".h.md"));
assert!(!type_filter_allows_bytes(&attached_order, b"a.rs"));
assert!(!type_filter_allows_bytes(&attached_order, b"a.txt"));
assert!(!type_filter_allows_bytes(&attached_order, b"plain"));
let spaced_order: TypeFilter = t_types_for(&[Str::lit("-T"), Str::lit("md"), Str::lit("-t"), Str::lit("md"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&spaced_order, b"a.md"));
assert!(type_filter_allows_bytes(&spaced_order, b".h.md"));
assert!(!type_filter_allows_bytes(&spaced_order, b"a.rs"));
assert!(!type_filter_allows_bytes(&spaced_order, b"a.txt"));
assert!(!type_filter_allows_bytes(&spaced_order, b"plain"));
let long_order: TypeFilter = t_types_for(&[Str::lit("--type-not=md"), Str::lit("--type=md"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&long_order, b"a.md"));
assert!(type_filter_allows_bytes(&long_order, b".h.md"));
assert!(!type_filter_allows_bytes(&long_order, b"a.rs"));
assert!(!type_filter_allows_bytes(&long_order, b"a.txt"));
assert!(!type_filter_allows_bytes(&long_order, b"plain"));
let md_then_not_md: TypeFilter = t_types_for(&[Str::lit("-tmd"), Str::lit("-Tmd"), Str::lit("hit")])?;
assert!(!type_filter_allows_bytes(&md_then_not_md, b"a.md"));
assert!(!type_filter_allows_bytes(&md_then_not_md, b".h.md"));
assert!(!type_filter_allows_bytes(&md_then_not_md, b"a.rs"));
assert!(!type_filter_allows_bytes(&md_then_not_md, b"a.txt"));
let not_inc_not: TypeFilter = t_types_for(&[Str::lit("-Tmd"), Str::lit("-tmd"), Str::lit("-Tmd"), Str::lit("hit")])?;
assert!(!type_filter_allows_bytes(&not_inc_not, b"a.md"));
let inc_not_inc: TypeFilter = t_types_for(&[Str::lit("-tmd"), Str::lit("-Tmd"), Str::lit("-tmd"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&inc_not_inc, b"a.md"));
assert!(!type_filter_allows_bytes(&inc_not_inc, b"a.txt"));
let c_then_not_cpp: TypeFilter = t_types_for(&[Str::lit("-tc"), Str::lit("-Tcpp"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&c_then_not_cpp, b"a.c"));
assert!(!type_filter_allows_bytes(&c_then_not_cpp, b"a.h"));
assert!(!type_filter_allows_bytes(&c_then_not_cpp, b"a.cpp"));
let not_cpp_then_c: TypeFilter = t_types_for(&[Str::lit("-Tcpp"), Str::lit("-tc"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&not_cpp_then_c, b"a.c"));
assert!(type_filter_allows_bytes(&not_cpp_then_c, b"a.h"));
assert!(!type_filter_allows_bytes(&not_cpp_then_c, b"a.cpp"));
let c_not_cpp_c: TypeFilter = t_types_for(&[Str::lit("-tc"), Str::lit("-Tcpp"), Str::lit("-tc"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&c_not_cpp_c, b"a.c"));
assert!(type_filter_allows_bytes(&c_not_cpp_c, b"a.h"));
assert!(!type_filter_allows_bytes(&c_not_cpp_c, b"a.cpp"));
let not_md_then_rust: TypeFilter = t_types_for(&[Str::lit("-Tmd"), Str::lit("-trust"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&not_md_then_rust, b"a.rs"));
assert!(type_filter_allows_bytes(&not_md_then_rust, b".rs"));
assert!(!type_filter_allows_bytes(&not_md_then_rust, b"a.md"));
assert!(!type_filter_allows_bytes(&not_md_then_rust, b"a.txt"));
let rust_then_not_md: TypeFilter = t_types_for(&[Str::lit("-trust"), Str::lit("-Tmd"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&rust_then_not_md, b"a.rs"));
assert!(type_filter_allows_bytes(&rust_then_not_md, b".rs"));
assert!(!type_filter_allows_bytes(&rust_then_not_md, b"a.md"));
assert!(!type_filter_allows_bytes(&rust_then_not_md, b"a.txt"));
let not_make_then_make: TypeFilter = t_types_for(&[Str::lit("-Tmake"), Str::lit("-tmake"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&not_make_then_make, b"Makefile"));
assert!(type_filter_allows_bytes(&not_make_then_make, b"a.mk"));
assert!(!type_filter_allows_bytes(&not_make_then_make, b"a.rs"));
let make_then_not_make: TypeFilter = t_types_for(&[Str::lit("-tmake"), Str::lit("-Tmake"), Str::lit("hit")])?;
assert!(!type_filter_allows_bytes(&make_then_not_make, b"Makefile"));
assert!(!type_filter_allows_bytes(&make_then_not_make, b"a.mk"));
let only_not_make: TypeFilter = t_types_for(&[Str::lit("-Tmake"), Str::lit("hit")])?;
assert!(!type_filter_allows_bytes(&only_not_make, b"Makefile"));
assert!(!type_filter_allows_bytes(&only_not_make, b"a.mk"));
assert!(type_filter_allows_bytes(&only_not_make, b"a.rs"));
assert!(type_filter_allows_bytes(&only_not_make, b"plain"));
let only_rust: TypeFilter = t_types_for(&[Str::lit("-t"), Str::lit("rust"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&only_rust, b".rs"));
assert!(!type_filter_allows_bytes(&only_rust, b"rs"));
assert!(!type_filter_allows_bytes(&only_rust, b"a."));
assert!(!type_filter_allows_bytes(&only_rust, b"plain"));
Ok(())
});
}

#[test]
fn type_filter_orders_all_and_keeps_clone_type_filter_precedence_intact() {
rt::testing::check(|| {
let md_then_not_all: TypeFilter = t_types_for(&[Str::lit("-tmd"), Str::lit("-Tall"), Str::lit("hit")])?;
assert!(!type_filter_allows_bytes(&md_then_not_all, b"a.md"));
assert!(!type_filter_allows_bytes(&md_then_not_all, b"a.rs"));
assert!(!type_filter_allows_bytes(&md_then_not_all, b"d.unknownext"));
let not_all_then_md: TypeFilter = t_types_for(&[Str::lit("-Tall"), Str::lit("-tmd"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&not_all_then_md, b"a.md"));
assert!(!type_filter_allows_bytes(&not_all_then_md, b"a.rs"));
assert!(!type_filter_allows_bytes(&not_all_then_md, b"d.unknownext"));
let not_md_then_all: TypeFilter = t_types_for(&[Str::lit("-Tmd"), Str::lit("-tall"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&not_md_then_all, b"a.md"));
assert!(type_filter_allows_bytes(&not_md_then_all, b"a.rs"));
assert!(!type_filter_allows_bytes(&not_md_then_all, b"d.unknownext"));
let all_then_not_md: TypeFilter = t_types_for(&[Str::lit("-tall"), Str::lit("-Tmd"), Str::lit("hit")])?;
assert!(!type_filter_allows_bytes(&all_then_not_md, b"a.md"));
assert!(!type_filter_allows_bytes(&all_then_not_md, b"d.unknownext"));
assert!(type_filter_allows_bytes(&all_then_not_md, b"a.rs"));
let only_not_all: TypeFilter = t_types_for(&[Str::lit("-Tall"), Str::lit("hit")])?;
assert!(!type_filter_allows_bytes(&only_not_all, b"a.md"));
assert!(type_filter_allows_bytes(&only_not_all, b"d.unknownext"));
let base: Options = parse_argv(&[Str::lit("-Tcpp"), Str::lit("-tc"), Str::lit("hit")])?;
let original = &base.types;
let mut copy: TypeFilter = clone_type_filter(original);
assert!(original.has_inc && original.has_exc);
assert!(copy.has_inc && copy.has_exc);
assert!(type_filter_allows_bytes(&copy, b"a.c"));
assert!(type_filter_allows_bytes(&copy, b"a.h"));
assert!(!type_filter_allows_bytes(&copy, b"a.cpp"));
let defs: Vec<TypeDef> = type_defs_builtin();
type_filter_add_from(&defs, &mut copy, "h", false)?;
assert!(!type_filter_allows_bytes(&copy, b"a.h"));
assert!(type_filter_allows_bytes(&copy, b"a.c"));
assert!(!type_filter_allows_bytes(&copy, b"a.cpp"));
assert!(type_filter_allows_bytes(original, b"a.h"));
assert!(type_filter_allows_bytes(original, b"a.c"));
assert!(!type_filter_allows_bytes(original, b"a.cpp"));
Ok(())
});
}

#[test]
fn type_filter_scopes_negated_type_add_globs_per_rule_and_leaves_state_unchanged_on_error() {
rt::testing::check(|| {
let foo_include: TypeFilter = t_types_for(&[Str::lit("--type-add"), Str::lit("foo:*.c"), Str::lit("--type-add"), Str::lit("foo:!a.c"), Str::lit("-tfoo"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&foo_include, b"b.c"));
assert!(!type_filter_allows_bytes(&foo_include, b"a.c"));
assert!(!type_filter_allows_bytes(&foo_include, b"c.rs"));
let foo_exclude: TypeFilter = t_types_for(&[Str::lit("--type-add"), Str::lit("foo:*.c"), Str::lit("--type-add"), Str::lit("foo:!a.c"), Str::lit("-Tfoo"), Str::lit("hit")])?;
assert!(!type_filter_allows_bytes(&foo_exclude, b"b.c"));
assert!(type_filter_allows_bytes(&foo_exclude, b"a.c"));
assert!(type_filter_allows_bytes(&foo_exclude, b"c.rs"));
let foo_then_c: TypeFilter = t_types_for(&[Str::lit("--type-add"), Str::lit("foo:*.c"), Str::lit("--type-add"), Str::lit("foo:!a.c"), Str::lit("-tfoo"), Str::lit("-tc"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&foo_then_c, b"a.c"));
assert!(type_filter_allows_bytes(&foo_then_c, b"b.c"));
assert!(!type_filter_allows_bytes(&foo_then_c, b"c.rs"));
let c_then_not_foo: TypeFilter = t_types_for(&[Str::lit("--type-add"), Str::lit("foo:*.c"), Str::lit("--type-add"), Str::lit("foo:!a.c"), Str::lit("-tc"), Str::lit("-Tfoo"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&c_then_not_foo, b"a.c"));
assert!(!type_filter_allows_bytes(&c_then_not_foo, b"b.c"));
assert!(!type_filter_allows_bytes(&c_then_not_foo, b"c.rs"));
let rust_only: TypeFilter = t_types_for(&[Str::lit("-trust"), Str::lit("hit")])?;
assert!(!type_filter_allows_bytes(&rust_only, b""));
let not_rust: TypeFilter = t_types_for(&[Str::lit("-Trust"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&not_rust, b""));
let neg_only: TypeFilter = t_types_for(&[Str::lit("--type-add"), Str::lit("negonly:!a.c"), Str::lit("-tnegonly"), Str::lit("hit")])?;
assert!(neg_only.has_inc);
assert!(!type_filter_allows_bytes(&neg_only, b"a.c"));
assert!(!type_filter_allows_bytes(&neg_only, b"b.c"));
let not_neg_only: TypeFilter = t_types_for(&[Str::lit("--type-add"), Str::lit("negonly:!a.c"), Str::lit("-Tnegonly"), Str::lit("hit")])?;
assert!(not_neg_only.has_exc);
assert!(type_filter_allows_bytes(&not_neg_only, b"a.c"));
assert!(type_filter_allows_bytes(&not_neg_only, b"b.c"));
let not_c_then_all: TypeFilter = t_types_for(&[Str::lit("--type-add"), Str::lit("foo:*.c"), Str::lit("--type-add"), Str::lit("foo:!a.c"), Str::lit("-Tc"), Str::lit("-tall"), Str::lit("hit")])?;
assert!(type_filter_allows_bytes(&not_c_then_all, b"a.c"));
assert!(type_filter_allows_bytes(&not_c_then_all, b"b.c"));
assert!(type_filter_allows_bytes(&not_c_then_all, b"c.rs"));
assert!(!type_filter_allows_bytes(&not_c_then_all, b"d.unknownext"));
let only_not_all_custom: TypeFilter = t_types_for(&[Str::lit("--type-add"), Str::lit("foo:*.c"), Str::lit("--type-add"), Str::lit("foo:!a.c"), Str::lit("-Tall"), Str::lit("hit")])?;
assert!(!type_filter_allows_bytes(&only_not_all_custom, b"a.c"));
assert!(!type_filter_allows_bytes(&only_not_all_custom, b"b.c"));
assert!(type_filter_allows_bytes(&only_not_all_custom, b"d.unknownext"));
let defs: Vec<TypeDef> = type_defs_builtin();
let mut tf: TypeFilter = TypeFilter::empty();
let failed: bool = match 'try_1: {
match type_filter_add_from(&defs, &mut tf, "no_such_type_xyz", true) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help | Fault::Version | Fault::TypeList) => false, };
assert!(failed);
assert!(!tf.has_inc && !tf.has_exc);
assert!(type_filter_allows_bytes(&tf, b"a.rs"));
let mut tf_md: TypeFilter = TypeFilter::empty();
type_filter_add_from(&defs, &mut tf_md, "md", true)?;
let md_failed: bool = match 'try_2: {
match type_filter_add_from(&defs, &mut tf_md, "no_such_type_xyz", false) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Fault::Usage(..)) => true, Err(Fault::Help | Fault::Version | Fault::TypeList) => false, };
assert!(md_failed);
assert!(tf_md.has_inc && !tf_md.has_exc);
assert!(type_filter_allows_bytes(&tf_md, b"a.md"));
assert!(!type_filter_allows_bytes(&tf_md, b"a.rs"));
Ok(())
});
}
