//! `apps/bjq/read_origin_tests.blood`.
#[allow(unused_imports)]
use crate::tests_add_fold::*;
#[allow(unused_imports)]
use crate::tests_builtins::*;
#[allow(unused_imports)]
use crate::tests_cli::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_engine::*;
#[allow(unused_imports)]
use crate::tests_execution::*;
#[allow(unused_imports)]
use crate::tests_fast_array_whole::*;
#[allow(unused_imports)]
use crate::tests_language::*;
#[allow(unused_imports)]
use crate::tests_path::*;
#[allow(unused_imports)]
use crate::tests_path_generator::*;
#[allow(unused_imports)]
use crate::tests_perf_mode_b::*;
#[allow(unused_imports)]
use crate::tests_projection_owned_modules::*;
#[allow(unused_imports)]
use crate::tests_scalar_eval::*;
#[allow(unused_imports)]
use crate::tests_stdlib::*;
#[allow(unused_imports)]
use crate::tests_strptime::*;
#[allow(unused_imports)]
use crate::tests_test_support::*;
use crate::*;

#[test]
fn read_origin_path_tracks_a_bound_value_through_its_original_selection() {
    rt::testing::check(|| {
        let obj = "{\"a\":{\"b\":2}}";
        assert_eq!(
            &*run_filter(". as $x | [path($x.a)]", obj, true)?,
            "[[\"a\"]]"
        );
        assert_eq!(
            &*run_filter("[path(. as $x | $x.a)]", obj, true)?,
            "[[\"a\"]]"
        );
        assert_eq!(
            &*run_filter(".a as $x | [path(.a | $x.b)]", obj, true)?,
            "[[\"a\",\"b\"]]"
        );
        assert_eq!(
            &*run_filter(".a as $x | .a | path($x.b)", obj, true)?,
            "[\"b\"]"
        );
        assert_eq!(
            &*run_filter(". as $x | path(0 | $x.a)", obj, true)?,
            "[\"a\"]"
        );
        assert_eq!(
            &*run_filter(". as $x | . as $y | path($x.a)", obj, true)?,
            "[\"a\"]"
        );
        assert_eq!(&*run_filter(". as $x | del($x.a)", obj, true)?, "{}");
        assert_eq!(
            &*run_filter(". as $x | ($x.a.b |= .+1)", obj, true)?,
            "{\"a\":{\"b\":3}}"
        );
        assert_eq!(
            &*run_filter(
                ".[0].a as $x | .[0].a | path($x.b)",
                &rt::text(&[&"[", &obj, &"]"]),
                true
            )?,
            "[\"b\"]"
        );
        Ok(())
    });
}

#[test]
fn read_origin_equal_data_from_another_constructor_branch_or_binding_is_not_the_path() {
    rt::testing::check(|| {
        let obj = "{\"a\":1}";
        assert!(matches!(
            fault_kind(". as $x | {a:1} | path($x)", obj),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(". as $x | path(.a | $x)", obj),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(". as $x | path(.a | 0 | $x)", obj),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(". as $x | path(0 | . as $y | $y)", obj),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(". as $x | {a:1} as $x | path($x)", obj),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(".[0] as $x | .[1] | path($x)", "[[],[]]"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(". as $x | path(.[] | $x)", "[1,2]"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(".a as $x | path($x)", obj),
            FaultKind::Runtime
        ));
        Ok(())
    });
}

#[test]
fn read_origin_stderr_passes_the_same_selection_through_exactly_once() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("[path(.a | stderr)]", "{\"a\":1}", true)?,
            "[[\"a\"]]"
        );
        assert_eq!(
            &*r2_diag("[path(.a | stderr)]", "{\"a\":\"once\"}")?,
            "once"
        );
        assert_eq!(&*r2_diag("[path(1 | stderr | empty)]", "null")?, "1");
        assert!(matches!(
            fault_kind("[path({} | stderr)]", "{}"),
            FaultKind::Runtime
        ));
        Ok(())
    });
}

#[test]
fn read_origin_saved_container_equality_is_distinct_from_numeric_comparisons_in_bsearch() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter(
                "[nan] | . as $x | [. == $x, $x == ., .[0] == $x[0]]",
                "null",
                true
            )?,
            "[true,true,false]"
        );
        assert_eq!(
            &*run_filter(
                "[[nan],[nan]] | .[0] as $x | [.[0] == $x, .[1] == $x]",
                "null",
                true
            )?,
            "[true,false]"
        );
        assert_eq!(
            &*run_filter("[[nan,1] | bsearch(nan),bsearch(1)]", "null", true)?,
            "[-1,1]"
        );
        assert_eq!(
            &*run_filter("[null,nan,1] | bsearch(nan)", "null", true)?,
            "-2"
        );
        assert_eq!(
            &*run_filter("[[nan],[1]] | bsearch([nan])", "null", true)?,
            "-1"
        );
        assert_eq!(&*run_filter("[1,1,1,1] | bsearch(1)", "null", true)?, "2");
        Ok(())
    });
}

#[test]
fn read_origin_long_aliases_stay_iterative_and_a_pure_protected_read_remains_the_same_value() {
    rt::testing::check(|| {
        let steps = rt::text::repeat(" | $x", 3000);
        assert_eq!(
            &*run_filter(
                &rt::text(&[&". as $x | path($x", &steps, &".a)"]),
                "{\"a\":1}",
                true
            )?,
            "[\"a\"]"
        );
        assert_eq!(
            &*run_filter("[nan] | . as $x | [(try . catch .) == $x]", "null", true)?,
            "[true]"
        );
        assert_eq!(
            &*run_filter(
                "[nan] | . as $x | [(try .bad catch [nan]) == $x]",
                "null",
                true
            )?,
            "[false]"
        );
        Ok(())
    });
}

#[test]
fn read_origin_unproven_variables_and_stderr_also_run_in_flat_path_pipes() {
    rt::testing::check(|| {
        let frames = rt::text::repeat(" | $x", 3000);
        assert_eq!(
            &*run_filter(
                &rt::text(&[&"null as $x | path($x", &frames, &")"]),
                "null",
                true
            )?,
            "[]"
        );
        let pipes = rt::text::repeat(" | stderr", 1200);
        assert_eq!(
            &*run_filter(&rt::text(&[&"path(stderr", &pipes, &")"]), "\"\"", true)?,
            "[]"
        );
        assert_eq!(
            &*r2_diag(
                ". as $x | [path(2 | stderr | $x | .a | stderr)]",
                "{\"a\":1}"
            )?,
            "21"
        );
        assert!(matches!(
            fault_kind("null as $x | path($x | $x)", "{}"),
            FaultKind::Runtime
        ));
        Ok(())
    });
}

#[test]
fn read_origin_a_jq_search_takes_the_upper_midpoint_of_an_even_interval() {
    rt::testing::check(|| {
        assert_eq!(&*run_filter("bsearch(1)", "[1,1]", true)?, "1");
        assert_eq!(
            &*run_filter(
                "[1,nan] | [bsearch(nan),bsearch(1),bsearch(0),bsearch(2)]",
                "null",
                true
            )?,
            "[-1,-3,-3,-3]"
        );
        assert_eq!(
            &*run_filter(
                "[0,1,nan,2] | [bsearch(0),bsearch(1),bsearch(2),bsearch(nan)]",
                "null",
                true
            )?,
            "[-4,-4,3,-1]"
        );
        Ok(())
    });
}

#[test]
fn read_origin_leading_aliases_and_same_input_subexpressions_keep_identity() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter(
                ". as $x | [$x.a == .a, .a == $x.a, $x.a == $x.a]",
                "{\"a\":[nan]}",
                true
            )?,
            "[true,true,true]"
        );
        assert_eq!(
            &*run_filter(
                ".a as $x | [$x.b == .a.b, .a.b == $x.b]",
                "{\"a\":{\"b\":[nan]}}",
                true
            )?,
            "[true,true]"
        );
        assert_eq!(
            &*run_filter(
                ".a as $x | [$x.b == .b, .b == $x.b]",
                "{\"a\":{\"b\":[nan]},\"b\":[nan]}",
                true
            )?,
            "[false,false]"
        );
        assert_eq!(
            &*run_filter(
                ". as $x | [(try $x catch null).a == .a, (. | $x) == .]",
                "{\"a\":[nan]}",
                true
            )?,
            "[true,true]"
        );
        assert_eq!(
            &*run_filter(
                ". as $x | if $x == . then [path($x.a)] else [] end",
                "{\"a\":1}",
                true
            )?,
            "[[\"a\"]]"
        );
        assert_eq!(
            &*run_filter(
                ". as $x | reduce path($x.a) as $p ([]; . + [$p])",
                "{\"a\":1}",
                true
            )?,
            "[[\"a\"]]"
        );
        assert_eq!(
            &*run_filter(
                ". as $x | [foreach path($x.a) as $p ([]; . + [$p])]",
                "{\"a\":1}",
                true
            )?,
            "[[[\"a\"]]]"
        );
        assert_eq!(
            &*run_filter(
                ".a as $x | (.eq = ($x == .a))",
                "{\"a\":[nan],\"eq\":false}",
                true
            )?,
            "{\"a\":[null],\"eq\":true}"
        );
        assert_eq!(
            &*run_filter(
                ".a as $x | (.eq |= ($x == .))",
                "{\"a\":[nan],\"eq\":[nan]}",
                true
            )?,
            "{\"a\":[null],\"eq\":false}"
        );
        assert_eq!(
            &*run_filter(
                ". as $x | [isempty(path($x.a)), any(path($x.a); . == [\"a\"]), all(path($x.a); . == [\"a\"])]",
                "{\"a\":1}",
                true
            )?,
            "[false,true,true]"
        );
        assert_eq!(
            &*run_filter(
                ". as $x | [.[path($x.a)[0]], {(path($x.a)[0]): .a}]",
                "{\"a\":1}",
                true
            )?,
            "[1,{\"a\":1}]"
        );
        assert_eq!(
            &*run_filter(
                ". as $x | .[path($x[0])[0]:path($x[1])[0]]",
                "[10,20]",
                true
            )?,
            "[10]"
        );
        assert_eq!(
            &*run_filter(
                ". as $x | [path((1 + 2) | $x.a), path((.a + 2) | $x.a)]",
                "{\"a\":1}",
                true
            )?,
            "[[\"a\"],[\"a\"]]"
        );
        assert_eq!(
            &*run_filter(
                ". as $x | [path((.a * 1) | (if true then $x else . end) | .a)]",
                "{\"a\":1}",
                true
            )?,
            "[[\"a\"]]"
        );
        assert!(matches!(
            fault_kind(". as $x | [path(.a | (1 + 2) | $x.a)]", "{\"a\":1}"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(". as $x | [path((.a // 0) | $x.a)]", "{\"a\":1}"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(". as $x | [path(getpath([\"a\"]) | $x.a)]", "{\"a\":1}"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(". as $x | [path(.a | $x | $x.a)]", "{\"a\":1}"),
            FaultKind::Runtime
        ));
        Ok(())
    });
}

#[test]
fn read_origin_v6_2_path_advancing_filters_never_falsely_retain_selected() {
    rt::testing::check(|| {
        assert!(matches!(
            fault_kind(". as $x | del((-.a) | $x.a)", "{\"a\":1,\"b\":2}"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(".a as $x | [path((-.a) | $x)]", "{\"a\":1}"),
            FaultKind::Runtime
        ));
        assert_eq!(
            &*run_filter(". as $x | [path((-1) | $x.a)]", "{\"a\":1}", true)?,
            "[[\"a\"]]"
        );
        assert!(matches!(
            fault_kind(". as $x | [path((.a and true) | $x.a)]", "{\"a\":true}"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(". as $x | [path((false or .a) | $x.a)]", "{\"a\":true}"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(". as $x | [path((.a |= 2) | $x.a)]", "{\"a\":1}"),
            FaultKind::Runtime
        ));
        assert_eq!(
            &*run_filter(". as $x | [path((.a = 2) | $x.a)]", "{\"a\":1}", true)?,
            "[[\"a\"]]"
        );
        assert_eq!(
            &*run_filter(". as $x | [path(del(.a) | $x.a)]", "{\"a\":1}", true)?,
            "[[\"a\"]]"
        );
        assert_eq!(
            &*run_filter(". as $x | [path(test(\"a\") | $x)]", "\"a\"", true)?,
            "[[]]"
        );
        assert!(matches!(
            fault_kind(". as $x | [path(match(\"a\") | $x)]", "\"a\""),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(
                ". as $x | [path((reduce (1,2) as $y (.a; . + $y)) | $x.a)]",
                "{\"a\":1}"
            ),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(
                ". as $x | [path((foreach (1,2) as $y (.a; . + $y)) | $x.a)]",
                "{\"a\":1}"
            ),
            FaultKind::Runtime
        ));
        Ok(())
    });
}

#[test]
fn read_origin_v6_1_compound_non_iterative_path_pipes_hit_recursion_limit_cleanly() {
    rt::testing::check(|| {
        let trys = rt::text::repeat(" | (try .)", 150);
        assert!(matches!(
            fault_kind(&rt::text(&[&"[path((try .)", &trys, &")]"]), "null"),
            FaultKind::Runtime
        ));
        let lims = rt::text::repeat(" | limit(1; .)", 150);
        assert!(matches!(
            fault_kind(&rt::text(&[&"[path(limit(1; .)", &lims, &")]"]), "null"),
            FaultKind::Runtime
        ));
        let firsts = rt::text::repeat(" | first(.)", 150);
        assert!(matches!(
            fault_kind(&rt::text(&[&"[path(first(.)", &firsts, &")]"]), "null"),
            FaultKind::Runtime
        ));
        let binds = rt::text::repeat(" | (0 as $y | .)", 250);
        assert!(matches!(
            fault_kind(&rt::text(&[&"[path((0 as $y | .)", &binds, &")]"]), "null"),
            FaultKind::Runtime
        ));
        Ok(())
    });
}

#[test]
fn read_origin_v6_1b_live_path_borrows_cap_stops_borrow_stacking_across_compound_stages() {
    rt::testing::check(|| {
        let a63 = rt::text::repeat(".a", 63);
        let seg = rt::text(&[&a63, &" | (0 as $y | .)"]);
        let q = rt::text(&[
            &"[path(",
            &rt::text::repeat(&rt::text(&[&seg, &" | "]), 19),
            &seg,
            &")]",
        ]);
        let out = run_filter(&q, "null", true)?;
        assert_eq!(out.len() as u64, 2 + 1260 * 4 - 1 + 2);
        let deep = rt::text::repeat(&rt::text(&[&a63, &" | select(true) | "]), 80);
        assert!(matches!(
            fault_kind(&rt::text(&[&"[path(", &deep, &".a)]"]), "null"),
            FaultKind::Runtime
        ));
        let deeptry = rt::text::repeat(&rt::text(&[&a63, &" | (try .) | "]), 80);
        assert_eq!(
            &*run_filter(&rt::text(&[&"[path(", &deeptry, &".a)]"]), "null", true)?,
            "[]"
        );
        Ok(())
    });
}

#[test]
fn read_origin_mixed_optional_field_and_index_comparisons_keep_identity_and_failure_order() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter(
                "{a:[nan]} | [.a? == .a, .a == .a?, .a? == .a?, .a? != .a, .a != .a?]",
                "null",
                true
            )?,
            "[true,true,true,false,false]"
        );
        assert_eq!(
            &*run_filter(
                "{a:{b:nan}} | [.a? == .a, .a == .a?, .a.b? == .a.b, .a.b == .a.b?]",
                "null",
                true
            )?,
            "[true,true,false,false]"
        );
        assert_eq!(
            &*run_filter(
                "{a:[nan]} | [(.a)? == .a, .a == (.a)?, .a? == (.a)?, (try .a) == .a]",
                "null",
                true
            )?,
            "[true,true,true,true]"
        );
        assert_eq!(
            &*run_filter(
                "{a:[nan]} | [.[\"a\"]? == .a, .a == .[\"a\"]?, .[\"a\"] == .a?]",
                "null",
                true
            )?,
            "[true,true,true]"
        );
        assert_eq!(
            &*run_filter(
                "[[nan]] | [.[0]? == .[0], .[0] == .[0]?, .[0]? == .[0]?, .[0]? != .[0], .[0] != .[0]?]",
                "null",
                true
            )?,
            "[true,true,true,false,false]"
        );
        assert_eq!(
            &*run_filter(
                "[[nan]] | [.[-1]? == .[-1], .[-1] == .[-1]?, (.[0])? == .[0], .[0] == (.[0])?]",
                "null",
                true
            )?,
            "[true,true,true,true]"
        );
        assert_eq!(
            &*run_filter(
                "[nan] | [.[0]? == .[0], .[0] == .[0]?, .[0]? != .[0], .[0] != .[0]?]",
                "null",
                true
            )?,
            "[false,false,true,true]"
        );
        assert_eq!(
            &*run_filter(
                "{a:[[nan]]} | [.a?[0] == .a[0]?, .a[0]? == .a?[0], .a?[0]? == .a[0], .a[0] == .a?[0]?]",
                "null",
                true
            )?,
            "[true,true,true,true]"
        );
        assert_eq!(
            &*run_filter(
                "{a:[{b:[nan]}]} | [.a?[0].b? == .a[0]?.b, .a[0]?.b == .a?[0].b?, (.a[0].b)? == .a[0].b, .a[0].b == (.a[0].b)?]",
                "null",
                true
            )?,
            "[true,true,true,true]"
        );
        assert_eq!(
            &*run_filter(
                ". as $x | [$x.a? == .a, .a == $x.a?, .a? == $x.a, $x.a == .a?]",
                "{\"a\":[nan]}",
                true
            )?,
            "[true,true,true,true]"
        );
        assert_eq!(
            &*run_filter(
                ".a? as $x | [$x == .a, .a == $x, (.a | . == $x)]",
                "{\"a\":[nan]}",
                true
            )?,
            "[true,true,true]"
        );
        assert_eq!(
            &*run_filter(
                ".a as $x | [$x == .a?, .a? == $x, (.a? | . == $x)]",
                "{\"a\":[nan]}",
                true
            )?,
            "[true,true,true]"
        );
        assert_eq!(
            &*run_filter(".a? as $x | [path(.a | $x.b)]", "{\"a\":{\"b\":2}}", true)?,
            "[[\"a\",\"b\"]]"
        );
        assert_eq!(
            &*run_filter(".a as $x | [path(.a? | $x.b)]", "{\"a\":{\"b\":2}}", true)?,
            "[[\"a\",\"b\"]]"
        );
        assert_eq!(
            &*run_filter(
                "{a:[nan]} | [((.a? == .a) == true) == true, ((.a == .a?) == true) == true]",
                "null",
                true
            )?,
            "[true,true]"
        );
        assert_eq!(
            &*run_filter(
                "1 | (try .a catch [nan]) == (try .a catch [nan])",
                "null",
                true
            )?,
            "false"
        );
        assert!(matches!(
            fault_kind("1 | .a == (try .a catch [nan])", "null"),
            FaultKind::Runtime
        ));
        assert_eq!(
            &*run_filter(
                "null | [.a? == .a, .a == .a?, .[0]? == .[0], .[0] == .[0]?]",
                "null",
                true
            )?,
            "[true,true,true,true]"
        );
        assert_eq!(
            &*run_filter("{} | [.a? == .a, .a == .a?]", "null", true)?,
            "[true,true]"
        );
        assert_eq!(
            &*run_filter("[1] | [.[5]? == .[5], .[5] == .[5]?]", "null", true)?,
            "[true,true]"
        );
        assert!(matches!(fault_kind(".a? == .a", "1"), FaultKind::Runtime));
        assert!(matches!(fault_kind(".a? != .a", "1"), FaultKind::Runtime));
        assert_eq!(&*run_filter(".a == .a?", "1", true)?, "");
        assert_eq!(&*run_filter(".a != .a?", "1", true)?, "");
        assert_eq!(&*run_filter(".a? == .a?", "1", true)?, "");
        assert!(matches!(fault_kind(".a? == .a", "[1]"), FaultKind::Runtime));
        assert_eq!(&*run_filter(".a == .a?", "[1]", true)?, "");
        assert!(matches!(
            fault_kind(".a? == .a", "\"hi\""),
            FaultKind::Runtime
        ));
        assert_eq!(&*run_filter(".a == .a?", "\"hi\"", true)?, "");
        assert!(matches!(
            fault_kind(".[0]? == .[0]", "1"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(".[0]? != .[0]", "1"),
            FaultKind::Runtime
        ));
        assert_eq!(&*run_filter(".[0] == .[0]?", "1", true)?, "");
        assert_eq!(&*run_filter(".[0] != .[0]?", "1", true)?, "");
        assert_eq!(&*run_filter(".[0]? == .[0]?", "1", true)?, "");
        assert!(matches!(
            fault_kind(".[0]? == .[0]", "{\"a\":1}"),
            FaultKind::Runtime
        ));
        assert_eq!(&*run_filter(".[0] == .[0]?", "{\"a\":1}", true)?, "");
        assert!(matches!(
            fault_kind(".[0]? == .[0]", "\"hi\""),
            FaultKind::Runtime
        ));
        assert_eq!(&*run_filter(".[0] == .[0]?", "\"hi\"", true)?, "");
        assert!(matches!(fault_kind("(.a)? == .a", "1"), FaultKind::Runtime));
        assert_eq!(&*run_filter(".a == (.a)?", "1", true)?, "");
        assert!(matches!(
            fault_kind("(.[0])? == .[0]", "1"),
            FaultKind::Runtime
        ));
        assert_eq!(&*run_filter(".[0] == (.[0])?", "1", true)?, "");
        assert!(matches!(
            fault_kind("(.a.b)? == .a.b", "{\"a\":1}"),
            FaultKind::Runtime
        ));
        assert_eq!(&*run_filter(".a.b == (.a.b)?", "{\"a\":1}", true)?, "");
        assert_eq!(&*run_filter(".a?[0] == .a[0]?", "{\"a\":1}", true)?, "");
        assert!(matches!(
            fault_kind(".a[0]? == .a?[0]", "{\"a\":1}"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(".a?[0] == .a[0]?", "1"),
            FaultKind::Runtime
        ));
        assert_eq!(&*run_filter(".a[0]? == .a?[0]", "1", true)?, "");
        assert_eq!(&*run_filter(".a.b? == .a?.b", "1", true)?, "");
        assert!(matches!(
            fault_kind(".a?.b == .a.b?", "1"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(".a.b? == .a?.b", "{\"a\":1}"),
            FaultKind::Runtime
        ));
        assert_eq!(&*run_filter(".a?.b == .a.b?", "{\"a\":1}", true)?, "");
        assert!(matches!(
            fault_kind("((.a? == .a) == true) == true", "1"),
            FaultKind::Runtime
        ));
        assert_eq!(
            &*run_filter("((.a == .a?) == true) == true", "1", true)?,
            ""
        );
        assert!(matches!(
            fault_kind(". as $x | $x.a? == .a", "1"),
            FaultKind::Runtime
        ));
        assert_eq!(&*run_filter(". as $x | .a == $x.a?", "1", true)?, "");
        assert_eq!(&*run_filter(".a? as $x | $x == .a", "1", true)?, "");
        assert!(matches!(
            fault_kind(".a as $x | $x == .a?", "1"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(".a? as $x | $x.b? == .a.b", "{\"a\":1}"),
            FaultKind::Runtime
        ));
        assert_eq!(
            &*run_filter(".a? as $x | .a.b == $x.b?", "{\"a\":1}", true)?,
            ""
        );
        Ok(())
    });
}
