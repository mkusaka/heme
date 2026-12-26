//! Ordered `-t` / `-T` type filtering, glob scoping and clone isolation.
use super::*;

pub fn t_types_for(argv: &[String]) -> Result<TypeFilter, Fault> {
    Ok(parse_argv(argv)?.types)
}

#[test]
fn type_filter_applies_t_and_t_in_order_so_the_last_matching_flag_wins() {
    let empty = TypeFilter::empty();
    assert!(!empty.has_inc && !empty.has_exc);
    assert!(type_filter_allows_bytes(&empty, "a.md".as_bytes()));
    assert!(type_filter_allows_bytes(&empty, "plain".as_bytes()));
    assert!(type_filter_allows_bytes(&empty, "a.".as_bytes()));
    assert!(type_filter_allows_bytes(&empty, ".rs".as_bytes()));
    let attached_order = t_types_for(&[
        "-l".to_string(),
        "-Tmd".to_string(),
        "-tmd".to_string(),
        "hit".to_string(),
    ])
    .unwrap();
    assert!(type_filter_allows_bytes(&attached_order, "a.md".as_bytes()));
    assert!(type_filter_allows_bytes(
        &attached_order,
        ".h.md".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &attached_order,
        "a.rs".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &attached_order,
        "a.txt".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &attached_order,
        "plain".as_bytes()
    ));
    let spaced_order = t_types_for(&[
        "-T".to_string(),
        "md".to_string(),
        "-t".to_string(),
        "md".to_string(),
        "hit".to_string(),
    ])
    .unwrap();
    assert!(type_filter_allows_bytes(&spaced_order, "a.md".as_bytes()));
    assert!(type_filter_allows_bytes(&spaced_order, ".h.md".as_bytes()));
    assert!(!type_filter_allows_bytes(&spaced_order, "a.rs".as_bytes()));
    assert!(!type_filter_allows_bytes(&spaced_order, "a.txt".as_bytes()));
    assert!(!type_filter_allows_bytes(&spaced_order, "plain".as_bytes()));
    let long_order = t_types_for(&[
        "--type-not=md".to_string(),
        "--type=md".to_string(),
        "hit".to_string(),
    ])
    .unwrap();
    assert!(type_filter_allows_bytes(&long_order, "a.md".as_bytes()));
    assert!(type_filter_allows_bytes(&long_order, ".h.md".as_bytes()));
    assert!(!type_filter_allows_bytes(&long_order, "a.rs".as_bytes()));
    assert!(!type_filter_allows_bytes(&long_order, "a.txt".as_bytes()));
    assert!(!type_filter_allows_bytes(&long_order, "plain".as_bytes()));
    let md_then_not_md =
        t_types_for(&["-tmd".to_string(), "-Tmd".to_string(), "hit".to_string()]).unwrap();
    assert!(!type_filter_allows_bytes(
        &md_then_not_md,
        "a.md".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &md_then_not_md,
        ".h.md".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &md_then_not_md,
        "a.rs".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &md_then_not_md,
        "a.txt".as_bytes()
    ));
    let not_inc_not = t_types_for(&[
        "-Tmd".to_string(),
        "-tmd".to_string(),
        "-Tmd".to_string(),
        "hit".to_string(),
    ])
    .unwrap();
    assert!(!type_filter_allows_bytes(&not_inc_not, "a.md".as_bytes()));
    let inc_not_inc = t_types_for(&[
        "-tmd".to_string(),
        "-Tmd".to_string(),
        "-tmd".to_string(),
        "hit".to_string(),
    ])
    .unwrap();
    assert!(type_filter_allows_bytes(&inc_not_inc, "a.md".as_bytes()));
    assert!(!type_filter_allows_bytes(&inc_not_inc, "a.txt".as_bytes()));
    let c_then_not_cpp =
        t_types_for(&["-tc".to_string(), "-Tcpp".to_string(), "hit".to_string()]).unwrap();
    assert!(type_filter_allows_bytes(&c_then_not_cpp, "a.c".as_bytes()));
    assert!(!type_filter_allows_bytes(&c_then_not_cpp, "a.h".as_bytes()));
    assert!(!type_filter_allows_bytes(
        &c_then_not_cpp,
        "a.cpp".as_bytes()
    ));
    let not_cpp_then_c =
        t_types_for(&["-Tcpp".to_string(), "-tc".to_string(), "hit".to_string()]).unwrap();
    assert!(type_filter_allows_bytes(&not_cpp_then_c, "a.c".as_bytes()));
    assert!(type_filter_allows_bytes(&not_cpp_then_c, "a.h".as_bytes()));
    assert!(!type_filter_allows_bytes(
        &not_cpp_then_c,
        "a.cpp".as_bytes()
    ));
    let c_not_cpp_c = t_types_for(&[
        "-tc".to_string(),
        "-Tcpp".to_string(),
        "-tc".to_string(),
        "hit".to_string(),
    ])
    .unwrap();
    assert!(type_filter_allows_bytes(&c_not_cpp_c, "a.c".as_bytes()));
    assert!(type_filter_allows_bytes(&c_not_cpp_c, "a.h".as_bytes()));
    assert!(!type_filter_allows_bytes(&c_not_cpp_c, "a.cpp".as_bytes()));
    let not_md_then_rust =
        t_types_for(&["-Tmd".to_string(), "-trust".to_string(), "hit".to_string()]).unwrap();
    assert!(type_filter_allows_bytes(
        &not_md_then_rust,
        "a.rs".as_bytes()
    ));
    assert!(type_filter_allows_bytes(
        &not_md_then_rust,
        ".rs".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &not_md_then_rust,
        "a.md".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &not_md_then_rust,
        "a.txt".as_bytes()
    ));
    let rust_then_not_md =
        t_types_for(&["-trust".to_string(), "-Tmd".to_string(), "hit".to_string()]).unwrap();
    assert!(type_filter_allows_bytes(
        &rust_then_not_md,
        "a.rs".as_bytes()
    ));
    assert!(type_filter_allows_bytes(
        &rust_then_not_md,
        ".rs".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &rust_then_not_md,
        "a.md".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &rust_then_not_md,
        "a.txt".as_bytes()
    ));
    let not_make_then_make = t_types_for(&[
        "-Tmake".to_string(),
        "-tmake".to_string(),
        "hit".to_string(),
    ])
    .unwrap();
    assert!(type_filter_allows_bytes(
        &not_make_then_make,
        "Makefile".as_bytes()
    ));
    assert!(type_filter_allows_bytes(
        &not_make_then_make,
        "a.mk".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &not_make_then_make,
        "a.rs".as_bytes()
    ));
    let make_then_not_make = t_types_for(&[
        "-tmake".to_string(),
        "-Tmake".to_string(),
        "hit".to_string(),
    ])
    .unwrap();
    assert!(!type_filter_allows_bytes(
        &make_then_not_make,
        "Makefile".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &make_then_not_make,
        "a.mk".as_bytes()
    ));
    let only_not_make = t_types_for(&["-Tmake".to_string(), "hit".to_string()]).unwrap();
    assert!(!type_filter_allows_bytes(
        &only_not_make,
        "Makefile".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(&only_not_make, "a.mk".as_bytes()));
    assert!(type_filter_allows_bytes(&only_not_make, "a.rs".as_bytes()));
    assert!(type_filter_allows_bytes(&only_not_make, "plain".as_bytes()));
    let only_rust =
        t_types_for(&["-t".to_string(), "rust".to_string(), "hit".to_string()]).unwrap();
    assert!(type_filter_allows_bytes(&only_rust, ".rs".as_bytes()));
    assert!(!type_filter_allows_bytes(&only_rust, "rs".as_bytes()));
    assert!(!type_filter_allows_bytes(&only_rust, "a.".as_bytes()));
    assert!(!type_filter_allows_bytes(&only_rust, "plain".as_bytes()));
}

#[test]
fn type_filter_orders_all_and_keeps_clone_type_filter_precedence_intact() {
    let md_then_not_all =
        t_types_for(&["-tmd".to_string(), "-Tall".to_string(), "hit".to_string()]).unwrap();
    assert!(!type_filter_allows_bytes(
        &md_then_not_all,
        "a.md".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &md_then_not_all,
        "a.rs".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &md_then_not_all,
        "d.unknownext".as_bytes()
    ));
    let not_all_then_md =
        t_types_for(&["-Tall".to_string(), "-tmd".to_string(), "hit".to_string()]).unwrap();
    assert!(type_filter_allows_bytes(
        &not_all_then_md,
        "a.md".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &not_all_then_md,
        "a.rs".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &not_all_then_md,
        "d.unknownext".as_bytes()
    ));
    let not_md_then_all =
        t_types_for(&["-Tmd".to_string(), "-tall".to_string(), "hit".to_string()]).unwrap();
    assert!(type_filter_allows_bytes(
        &not_md_then_all,
        "a.md".as_bytes()
    ));
    assert!(type_filter_allows_bytes(
        &not_md_then_all,
        "a.rs".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &not_md_then_all,
        "d.unknownext".as_bytes()
    ));
    let all_then_not_md =
        t_types_for(&["-tall".to_string(), "-Tmd".to_string(), "hit".to_string()]).unwrap();
    assert!(!type_filter_allows_bytes(
        &all_then_not_md,
        "a.md".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &all_then_not_md,
        "d.unknownext".as_bytes()
    ));
    assert!(type_filter_allows_bytes(
        &all_then_not_md,
        "a.rs".as_bytes()
    ));
    let only_not_all = t_types_for(&["-Tall".to_string(), "hit".to_string()]).unwrap();
    assert!(!type_filter_allows_bytes(&only_not_all, "a.md".as_bytes()));
    assert!(type_filter_allows_bytes(
        &only_not_all,
        "d.unknownext".as_bytes()
    ));
    let base = parse_argv(&["-Tcpp".to_string(), "-tc".to_string(), "hit".to_string()]).unwrap();
    let original = &base.types;
    let mut copy = clone_type_filter(original);
    assert!(original.has_inc && original.has_exc);
    assert!(copy.has_inc && copy.has_exc);
    assert!(type_filter_allows_bytes(&copy, "a.c".as_bytes()));
    assert!(type_filter_allows_bytes(&copy, "a.h".as_bytes()));
    assert!(!type_filter_allows_bytes(&copy, "a.cpp".as_bytes()));
    let defs = type_defs_builtin();
    type_filter_add_from(&defs[..], &mut copy, "h", false).unwrap();
    assert!(!type_filter_allows_bytes(&copy, "a.h".as_bytes()));
    assert!(type_filter_allows_bytes(&copy, "a.c".as_bytes()));
    assert!(!type_filter_allows_bytes(&copy, "a.cpp".as_bytes()));
    assert!(type_filter_allows_bytes(original, "a.h".as_bytes()));
    assert!(type_filter_allows_bytes(original, "a.c".as_bytes()));
    assert!(!type_filter_allows_bytes(original, "a.cpp".as_bytes()));
}

#[test]
fn type_filter_scopes_negated_type_add_globs_per_rule_and_leaves_state_unchanged_on_error() {
    let foo_include = t_types_for(&[
        "--type-add".to_string(),
        "foo:*.c".to_string(),
        "--type-add".to_string(),
        "foo:!a.c".to_string(),
        "-tfoo".to_string(),
        "hit".to_string(),
    ])
    .unwrap();
    assert!(type_filter_allows_bytes(&foo_include, "b.c".as_bytes()));
    assert!(!type_filter_allows_bytes(&foo_include, "a.c".as_bytes()));
    assert!(!type_filter_allows_bytes(&foo_include, "c.rs".as_bytes()));
    let foo_exclude = t_types_for(&[
        "--type-add".to_string(),
        "foo:*.c".to_string(),
        "--type-add".to_string(),
        "foo:!a.c".to_string(),
        "-Tfoo".to_string(),
        "hit".to_string(),
    ])
    .unwrap();
    assert!(!type_filter_allows_bytes(&foo_exclude, "b.c".as_bytes()));
    assert!(type_filter_allows_bytes(&foo_exclude, "a.c".as_bytes()));
    assert!(type_filter_allows_bytes(&foo_exclude, "c.rs".as_bytes()));
    let foo_then_c = t_types_for(&[
        "--type-add".to_string(),
        "foo:*.c".to_string(),
        "--type-add".to_string(),
        "foo:!a.c".to_string(),
        "-tfoo".to_string(),
        "-tc".to_string(),
        "hit".to_string(),
    ])
    .unwrap();
    assert!(type_filter_allows_bytes(&foo_then_c, "a.c".as_bytes()));
    assert!(type_filter_allows_bytes(&foo_then_c, "b.c".as_bytes()));
    assert!(!type_filter_allows_bytes(&foo_then_c, "c.rs".as_bytes()));
    let c_then_not_foo = t_types_for(&[
        "--type-add".to_string(),
        "foo:*.c".to_string(),
        "--type-add".to_string(),
        "foo:!a.c".to_string(),
        "-tc".to_string(),
        "-Tfoo".to_string(),
        "hit".to_string(),
    ])
    .unwrap();
    assert!(type_filter_allows_bytes(&c_then_not_foo, "a.c".as_bytes()));
    assert!(!type_filter_allows_bytes(&c_then_not_foo, "b.c".as_bytes()));
    assert!(!type_filter_allows_bytes(
        &c_then_not_foo,
        "c.rs".as_bytes()
    ));
    let rust_only = t_types_for(&["-trust".to_string(), "hit".to_string()]).unwrap();
    assert!(!type_filter_allows_bytes(&rust_only, "".as_bytes()));
    let not_rust = t_types_for(&["-Trust".to_string(), "hit".to_string()]).unwrap();
    assert!(type_filter_allows_bytes(&not_rust, "".as_bytes()));
    let neg_only = t_types_for(&[
        "--type-add".to_string(),
        "negonly:!a.c".to_string(),
        "-tnegonly".to_string(),
        "hit".to_string(),
    ])
    .unwrap();
    assert!(neg_only.has_inc);
    assert!(!type_filter_allows_bytes(&neg_only, "a.c".as_bytes()));
    assert!(!type_filter_allows_bytes(&neg_only, "b.c".as_bytes()));
    let not_neg_only = t_types_for(&[
        "--type-add".to_string(),
        "negonly:!a.c".to_string(),
        "-Tnegonly".to_string(),
        "hit".to_string(),
    ])
    .unwrap();
    assert!(not_neg_only.has_exc);
    assert!(type_filter_allows_bytes(&not_neg_only, "a.c".as_bytes()));
    assert!(type_filter_allows_bytes(&not_neg_only, "b.c".as_bytes()));
    let not_c_then_all = t_types_for(&[
        "--type-add".to_string(),
        "foo:*.c".to_string(),
        "--type-add".to_string(),
        "foo:!a.c".to_string(),
        "-Tc".to_string(),
        "-tall".to_string(),
        "hit".to_string(),
    ])
    .unwrap();
    assert!(type_filter_allows_bytes(&not_c_then_all, "a.c".as_bytes()));
    assert!(type_filter_allows_bytes(&not_c_then_all, "b.c".as_bytes()));
    assert!(type_filter_allows_bytes(&not_c_then_all, "c.rs".as_bytes()));
    assert!(!type_filter_allows_bytes(
        &not_c_then_all,
        "d.unknownext".as_bytes()
    ));
    let only_not_all_custom = t_types_for(&[
        "--type-add".to_string(),
        "foo:*.c".to_string(),
        "--type-add".to_string(),
        "foo:!a.c".to_string(),
        "-Tall".to_string(),
        "hit".to_string(),
    ])
    .unwrap();
    assert!(!type_filter_allows_bytes(
        &only_not_all_custom,
        "a.c".as_bytes()
    ));
    assert!(!type_filter_allows_bytes(
        &only_not_all_custom,
        "b.c".as_bytes()
    ));
    assert!(type_filter_allows_bytes(
        &only_not_all_custom,
        "d.unknownext".as_bytes()
    ));
    let defs = type_defs_builtin();
    let mut tf = TypeFilter::empty();
    let failed = match (|| -> Result<bool, Fault> {
        type_filter_add_from(&defs[..], &mut tf, "no_such_type_xyz", true)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help | Fault::Version | Fault::TypeList) => false,
    };
    assert!(failed);
    assert!(!tf.has_inc && !tf.has_exc);
    assert!(type_filter_allows_bytes(&tf, "a.rs".as_bytes()));
    let mut tf_md = TypeFilter::empty();
    type_filter_add_from(&defs[..], &mut tf_md, "md", true).unwrap();
    let md_failed = match (|| -> Result<bool, Fault> {
        type_filter_add_from(&defs[..], &mut tf_md, "no_such_type_xyz", false)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help | Fault::Version | Fault::TypeList) => false,
    };
    assert!(md_failed);
    assert!(tf_md.has_inc && !tf_md.has_exc);
    assert!(type_filter_allows_bytes(&tf_md, "a.md".as_bytes()));
    assert!(!type_filter_allows_bytes(&tf_md, "a.rs".as_bytes()));
}
