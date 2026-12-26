use crate::support::*;

#[test]
fn read_origin_path_tracks_a_bound_value_through_its_original_selection() {
    big(|| {
        let obj = r#"{"a":{"b":2}}"#;
        assert!(run_filter(". as $x | [path($x.a)]", obj, true)? == r#"[["a"]]"#);
        assert!(run_filter("[path(. as $x | $x.a)]", obj, true)? == r#"[["a"]]"#);
        assert!(run_filter(".a as $x | [path(.a | $x.b)]", obj, true)? == r#"[["a","b"]]"#);
        assert!(run_filter(".a as $x | .a | path($x.b)", obj, true)? == r#"["b"]"#);
        assert!(run_filter(". as $x | path(0 | $x.a)", obj, true)? == r#"["a"]"#);
        assert!(run_filter(". as $x | . as $y | path($x.a)", obj, true)? == r#"["a"]"#);
        assert!(run_filter(". as $x | del($x.a)", obj, true)? == "{}");
        assert!(run_filter(". as $x | ($x.a.b |= .+1)", obj, true)? == r#"{"a":{"b":3}}"#);
        assert!(
            run_filter(
                ".[0].a as $x | .[0].a | path($x.b)",
                &*format!("[{}]", obj),
                true
            )? == r#"["b"]"#
        );
        Ok(())
    })
}

#[test]
fn read_origin_equal_data_from_another_constructor_branch_or_binding_is_not_the_path() {
    big(|| {
        let obj = r#"{"a":1}"#;
        assert!(fault_kind(". as $x | {a:1} | path($x)", obj) == Kind::Runtime);
        assert!(fault_kind(". as $x | path(.a | $x)", obj) == Kind::Runtime);
        assert!(fault_kind(". as $x | path(.a | 0 | $x)", obj) == Kind::Runtime);
        assert!(fault_kind(". as $x | path(0 | . as $y | $y)", obj) == Kind::Runtime);
        assert!(fault_kind(". as $x | {a:1} as $x | path($x)", obj) == Kind::Runtime);
        assert!(fault_kind(".[0] as $x | .[1] | path($x)", "[[],[]]") == Kind::Runtime);
        assert!(fault_kind(". as $x | path(.[] | $x)", "[1,2]") == Kind::Runtime);
        assert!(fault_kind(".a as $x | path($x)", obj) == Kind::Runtime);
        Ok(())
    })
}

#[test]
fn read_origin_stderr_passes_the_same_selection_through_exactly_once() {
    big(|| {
        assert!(run_filter("[path(.a | stderr)]", r#"{"a":1}"#, true)? == r#"[["a"]]"#);
        assert!(r2_diag("[path(.a | stderr)]", r#"{"a":"once"}"#)? == "once");
        assert!(r2_diag("[path(1 | stderr | empty)]", "null")? == "1");
        assert!(fault_kind("[path({} | stderr)]", "{}") == Kind::Runtime);
        Ok(())
    })
}

#[test]
fn read_origin_saved_container_equality_is_distinct_from_numeric_comparisons_in_bsearch() {
    big(|| {
        assert!(
            run_filter(
                "[nan] | . as $x | [. == $x, $x == ., .[0] == $x[0]]",
                "null",
                true
            )? == "[true,true,false]"
        );
        assert!(
            run_filter(
                "[[nan],[nan]] | .[0] as $x | [.[0] == $x, .[1] == $x]",
                "null",
                true
            )? == "[true,false]"
        );
        assert!(run_filter("[[nan,1] | bsearch(nan),bsearch(1)]", "null", true)? == "[-1,1]");
        assert!(run_filter("[null,nan,1] | bsearch(nan)", "null", true)? == "-2");
        assert!(run_filter("[[nan],[1]] | bsearch([nan])", "null", true)? == "-1");
        assert!(run_filter("[1,1,1,1] | bsearch(1)", "null", true)? == "2");
        Ok(())
    })
}

#[test]
fn read_origin_long_aliases_stay_iterative_and_a_pure_protected_read_remains_the_same_value() {
    big(|| {
        let steps = repeat(" | $x", 3000);
        assert!(
            run_filter(
                &*format!(". as $x | path($x{}.a)", steps),
                r#"{"a":1}"#,
                true
            )? == r#"["a"]"#
        );
        assert!(run_filter("[nan] | . as $x | [(try . catch .) == $x]", "null", true)? == "[true]");
        assert!(
            run_filter(
                "[nan] | . as $x | [(try .bad catch [nan]) == $x]",
                "null",
                true
            )? == "[false]"
        );
        Ok(())
    })
}

#[test]
fn read_origin_unproven_variables_and_stderr_also_run_in_flat_path_pipes() {
    big(|| {
        let frames = repeat(" | $x", 3000);
        assert!(run_filter(&*format!("null as $x | path($x{})", frames), "null", true)? == "[]");
        let pipes = repeat(" | stderr", 1200);
        assert!(run_filter(&*format!("path(stderr{})", pipes), r#""""#, true)? == "[]");
        assert!(
            r2_diag(
                ". as $x | [path(2 | stderr | $x | .a | stderr)]",
                r#"{"a":1}"#
            )? == "21"
        );
        assert!(fault_kind("null as $x | path($x | $x)", "{}") == Kind::Runtime);
        Ok(())
    })
}

#[test]
fn read_origin_a_jq_search_takes_the_upper_midpoint_of_an_even_interval() {
    big(|| {
        assert!(run_filter("bsearch(1)", "[1,1]", true)? == "1");
        assert!(
            run_filter(
                "[1,nan] | [bsearch(nan),bsearch(1),bsearch(0),bsearch(2)]",
                "null",
                true
            )? == "[-1,-3,-3,-3]"
        );
        assert!(
            run_filter(
                "[0,1,nan,2] | [bsearch(0),bsearch(1),bsearch(2),bsearch(nan)]",
                "null",
                true
            )? == "[-4,-4,3,-1]"
        );
        Ok(())
    })
}

#[test]
fn read_origin_leading_aliases_and_same_input_subexpressions_keep_identity() {
    big(|| {
        assert!(
            run_filter(
                ". as $x | [$x.a == .a, .a == $x.a, $x.a == $x.a]",
                r#"{"a":[nan]}"#,
                true
            )? == "[true,true,true]"
        );
        assert!(
            run_filter(
                ".a as $x | [$x.b == .a.b, .a.b == $x.b]",
                r#"{"a":{"b":[nan]}}"#,
                true
            )? == "[true,true]"
        );
        assert!(
            run_filter(
                ".a as $x | [$x.b == .b, .b == $x.b]",
                r#"{"a":{"b":[nan]},"b":[nan]}"#,
                true
            )? == "[false,false]"
        );
        assert!(
            run_filter(
                ". as $x | [(try $x catch null).a == .a, (. | $x) == .]",
                r#"{"a":[nan]}"#,
                true
            )? == "[true,true]"
        );
        assert!(
            run_filter(
                ". as $x | if $x == . then [path($x.a)] else [] end",
                r#"{"a":1}"#,
                true
            )? == r#"[["a"]]"#
        );
        assert!(
            run_filter(
                ". as $x | reduce path($x.a) as $p ([]; . + [$p])",
                r#"{"a":1}"#,
                true
            )? == r#"[["a"]]"#
        );
        assert!(
            run_filter(
                ". as $x | [foreach path($x.a) as $p ([]; . + [$p])]",
                r#"{"a":1}"#,
                true
            )? == r#"[[["a"]]]"#
        );
        assert!(
            run_filter(
                ".a as $x | (.eq = ($x == .a))",
                r#"{"a":[nan],"eq":false}"#,
                true
            )? == r#"{"a":[null],"eq":true}"#
        );
        assert!(
            run_filter(
                ".a as $x | (.eq |= ($x == .))",
                r#"{"a":[nan],"eq":[nan]}"#,
                true
            )? == r#"{"a":[null],"eq":false}"#
        );
        assert!(
            run_filter(
                r#". as $x | [isempty(path($x.a)), any(path($x.a); . == ["a"]), all(path($x.a); . == ["a"])]"#,
                r#"{"a":1}"#,
                true
            )? == "[false,true,true]"
        );
        assert!(
            run_filter(
                ". as $x | [.[path($x.a)[0]], {(path($x.a)[0]): .a}]",
                r#"{"a":1}"#,
                true
            )? == r#"[1,{"a":1}]"#
        );
        assert!(
            run_filter(
                ". as $x | .[path($x[0])[0]:path($x[1])[0]]",
                "[10,20]",
                true
            )? == "[10]"
        );
        assert!(
            run_filter(
                ". as $x | [path((1 + 2) | $x.a), path((.a + 2) | $x.a)]",
                r#"{"a":1}"#,
                true
            )? == r#"[["a"],["a"]]"#
        );
        assert!(
            run_filter(
                ". as $x | [path((.a * 1) | (if true then $x else . end) | .a)]",
                r#"{"a":1}"#,
                true
            )? == r#"[["a"]]"#
        );
        assert!(fault_kind(". as $x | [path(.a | (1 + 2) | $x.a)]", r#"{"a":1}"#) == Kind::Runtime);
        assert!(fault_kind(". as $x | [path((.a // 0) | $x.a)]", r#"{"a":1}"#) == Kind::Runtime);
        assert!(
            fault_kind(r#". as $x | [path(getpath(["a"]) | $x.a)]"#, r#"{"a":1}"#) == Kind::Runtime
        );
        assert!(fault_kind(". as $x | [path(.a | $x | $x.a)]", r#"{"a":1}"#) == Kind::Runtime);
        Ok(())
    })
}
#[test]
fn read_origin_v6_2_path_advancing_filters_never_falsely_retain_selected() {
    big(|| {
        assert!(fault_kind(". as $x | del((-.a) | $x.a)", r#"{"a":1,"b":2}"#) == Kind::Runtime);
        assert!(fault_kind(".a as $x | [path((-.a) | $x)]", r#"{"a":1}"#) == Kind::Runtime);
        assert!(run_filter(". as $x | [path((-1) | $x.a)]", r#"{"a":1}"#, true)? == r#"[["a"]]"#);
        assert!(
            fault_kind(". as $x | [path((.a and true) | $x.a)]", r#"{"a":true}"#) == Kind::Runtime
        );
        assert!(
            fault_kind(". as $x | [path((false or .a) | $x.a)]", r#"{"a":true}"#) == Kind::Runtime
        );
        assert!(fault_kind(". as $x | [path((.a |= 2) | $x.a)]", r#"{"a":1}"#) == Kind::Runtime);
        assert!(
            run_filter(". as $x | [path((.a = 2) | $x.a)]", r#"{"a":1}"#, true)? == r#"[["a"]]"#
        );
        assert!(
            run_filter(". as $x | [path(del(.a) | $x.a)]", r#"{"a":1}"#, true)? == r#"[["a"]]"#
        );
        assert!(run_filter(r#". as $x | [path(test("a") | $x)]"#, r#""a""#, true)? == "[[]]");
        assert!(fault_kind(r#". as $x | [path(match("a") | $x)]"#, r#""a""#) == Kind::Runtime);
        assert!(
            fault_kind(
                ". as $x | [path((reduce (1,2) as $y (.a; . + $y)) | $x.a)]",
                r#"{"a":1}"#
            ) == Kind::Runtime
        );
        assert!(
            fault_kind(
                ". as $x | [path((foreach (1,2) as $y (.a; . + $y)) | $x.a)]",
                r#"{"a":1}"#
            ) == Kind::Runtime
        );
        Ok(())
    })
}

#[test]
fn read_origin_v6_1_compound_non_iterative_path_pipes_hit_recursion_limit_cleanly() {
    big(|| {
        let trys = repeat(" | (try .)", 150);
        assert!(fault_kind(&*format!("[path((try .){})]", trys), "null") == Kind::Runtime);
        let lims = repeat(" | limit(1; .)", 150);
        assert!(fault_kind(&*format!("[path(limit(1; .){})]", lims), "null") == Kind::Runtime);
        let firsts = repeat(" | first(.)", 150);
        assert!(fault_kind(&*format!("[path(first(.){})]", firsts), "null") == Kind::Runtime);
        let binds = repeat(" | (0 as $y | .)", 250);
        assert!(fault_kind(&*format!("[path((0 as $y | .){})]", binds), "null") == Kind::Runtime);
        Ok(())
    })
}
#[test]
fn read_origin_v6_1b_live_path_borrows_cap_stops_borrow_stacking_across_compound_stages() {
    big(|| {
        let a63 = repeat(".a", 63);
        let seg = &*format!("{} | (0 as $y | .)", a63);
        let q = &*format!("[path({}{})]", repeat(&format!("{} | ", seg), 19), seg);
        let out = run_filter(q, "null", true)?;
        assert!(out.len() == 2 + 1260 * 4 - 1 + 2);
        let deep = repeat(&format!("{} | select(true) | ", a63), 80);
        assert!(fault_kind(&*format!("[path({}.a)]", deep), "null") == Kind::Runtime);
        let deeptry = repeat(&format!("{} | (try .) | ", a63), 80);
        assert!(run_filter(&*format!("[path({}.a)]", deeptry), "null", true)? == "[]");
        Ok(())
    })
}

#[test]
fn read_origin_mixed_optional_field_and_index_comparisons_keep_identity_and_failure_order() {
    big(|| {
        assert!(
            run_filter(
                "{a:[nan]} | [.a? == .a, .a == .a?, .a? == .a?, .a? != .a, .a != .a?]",
                "null",
                true
            )? == "[true,true,true,false,false]"
        );
        assert!(
            run_filter(
                "{a:{b:nan}} | [.a? == .a, .a == .a?, .a.b? == .a.b, .a.b == .a.b?]",
                "null",
                true
            )? == "[true,true,false,false]"
        );
        assert!(
            run_filter(
                "{a:[nan]} | [(.a)? == .a, .a == (.a)?, .a? == (.a)?, (try .a) == .a]",
                "null",
                true
            )? == "[true,true,true,true]"
        );
        assert!(
            run_filter(
                r#"{a:[nan]} | [.["a"]? == .a, .a == .["a"]?, .["a"] == .a?]"#,
                "null",
                true
            )? == "[true,true,true]"
        );
        assert!(
            run_filter(
                "[[nan]] | [.[0]? == .[0], .[0] == .[0]?, .[0]? == .[0]?, .[0]? != .[0], .[0] != .[0]?]",
                "null",
                true
            )? == "[true,true,true,false,false]"
        );
        assert!(
            run_filter(
                "[[nan]] | [.[-1]? == .[-1], .[-1] == .[-1]?, (.[0])? == .[0], .[0] == (.[0])?]",
                "null",
                true
            )? == "[true,true,true,true]"
        );
        assert!(
            run_filter(
                "[nan] | [.[0]? == .[0], .[0] == .[0]?, .[0]? != .[0], .[0] != .[0]?]",
                "null",
                true
            )? == "[false,false,true,true]"
        );
        assert!(
            run_filter(
                "{a:[[nan]]} | [.a?[0] == .a[0]?, .a[0]? == .a?[0], .a?[0]? == .a[0], .a[0] == .a?[0]?]",
                "null",
                true
            )? == "[true,true,true,true]"
        );
        assert!(
            run_filter(
                "{a:[{b:[nan]}]} | [.a?[0].b? == .a[0]?.b, .a[0]?.b == .a?[0].b?, (.a[0].b)? == .a[0].b, .a[0].b == (.a[0].b)?]",
                "null",
                true
            )? == "[true,true,true,true]"
        );
        assert!(
            run_filter(
                ". as $x | [$x.a? == .a, .a == $x.a?, .a? == $x.a, $x.a == .a?]",
                r#"{"a":[nan]}"#,
                true
            )? == "[true,true,true,true]"
        );
        assert!(
            run_filter(
                ".a? as $x | [$x == .a, .a == $x, (.a | . == $x)]",
                r#"{"a":[nan]}"#,
                true
            )? == "[true,true,true]"
        );
        assert!(
            run_filter(
                ".a as $x | [$x == .a?, .a? == $x, (.a? | . == $x)]",
                r#"{"a":[nan]}"#,
                true
            )? == "[true,true,true]"
        );
        assert!(
            run_filter(".a? as $x | [path(.a | $x.b)]", r#"{"a":{"b":2}}"#, true)?
                == r#"[["a","b"]]"#
        );
        assert!(
            run_filter(".a as $x | [path(.a? | $x.b)]", r#"{"a":{"b":2}}"#, true)?
                == r#"[["a","b"]]"#
        );
        assert!(
            run_filter(
                "{a:[nan]} | [((.a? == .a) == true) == true, ((.a == .a?) == true) == true]",
                "null",
                true
            )? == "[true,true]"
        );
        assert!(
            run_filter(
                "1 | (try .a catch [nan]) == (try .a catch [nan])",
                "null",
                true
            )? == "false"
        );
        assert!(fault_kind("1 | .a == (try .a catch [nan])", "null") == Kind::Runtime);
        assert!(
            run_filter(
                "null | [.a? == .a, .a == .a?, .[0]? == .[0], .[0] == .[0]?]",
                "null",
                true
            )? == "[true,true,true,true]"
        );
        assert!(run_filter("{} | [.a? == .a, .a == .a?]", "null", true)? == "[true,true]");
        assert!(run_filter("[1] | [.[5]? == .[5], .[5] == .[5]?]", "null", true)? == "[true,true]");

        assert!(fault_kind(".a? == .a", "1") == Kind::Runtime);
        assert!(fault_kind(".a? != .a", "1") == Kind::Runtime);
        assert!(run_filter(".a == .a?", "1", true)? == "");
        assert!(run_filter(".a != .a?", "1", true)? == "");
        assert!(run_filter(".a? == .a?", "1", true)? == "");
        assert!(fault_kind(".a? == .a", "[1]") == Kind::Runtime);
        assert!(run_filter(".a == .a?", "[1]", true)? == "");
        assert!(fault_kind(".a? == .a", r#""hi""#) == Kind::Runtime);
        assert!(run_filter(".a == .a?", r#""hi""#, true)? == "");
        assert!(fault_kind(".[0]? == .[0]", "1") == Kind::Runtime);
        assert!(fault_kind(".[0]? != .[0]", "1") == Kind::Runtime);
        assert!(run_filter(".[0] == .[0]?", "1", true)? == "");
        assert!(run_filter(".[0] != .[0]?", "1", true)? == "");
        assert!(run_filter(".[0]? == .[0]?", "1", true)? == "");
        assert!(fault_kind(".[0]? == .[0]", r#"{"a":1}"#) == Kind::Runtime);
        assert!(run_filter(".[0] == .[0]?", r#"{"a":1}"#, true)? == "");
        assert!(fault_kind(".[0]? == .[0]", r#""hi""#) == Kind::Runtime);
        assert!(run_filter(".[0] == .[0]?", r#""hi""#, true)? == "");
        assert!(fault_kind("(.a)? == .a", "1") == Kind::Runtime);
        assert!(run_filter(".a == (.a)?", "1", true)? == "");
        assert!(fault_kind("(.[0])? == .[0]", "1") == Kind::Runtime);
        assert!(run_filter(".[0] == (.[0])?", "1", true)? == "");
        assert!(fault_kind("(.a.b)? == .a.b", r#"{"a":1}"#) == Kind::Runtime);
        assert!(run_filter(".a.b == (.a.b)?", r#"{"a":1}"#, true)? == "");
        assert!(run_filter(".a?[0] == .a[0]?", r#"{"a":1}"#, true)? == "");
        assert!(fault_kind(".a[0]? == .a?[0]", r#"{"a":1}"#) == Kind::Runtime);
        assert!(fault_kind(".a?[0] == .a[0]?", "1") == Kind::Runtime);
        assert!(run_filter(".a[0]? == .a?[0]", "1", true)? == "");
        assert!(run_filter(".a.b? == .a?.b", "1", true)? == "");
        assert!(fault_kind(".a?.b == .a.b?", "1") == Kind::Runtime);
        assert!(fault_kind(".a.b? == .a?.b", r#"{"a":1}"#) == Kind::Runtime);
        assert!(run_filter(".a?.b == .a.b?", r#"{"a":1}"#, true)? == "");
        assert!(fault_kind("((.a? == .a) == true) == true", "1") == Kind::Runtime);
        assert!(run_filter("((.a == .a?) == true) == true", "1", true)? == "");
        assert!(fault_kind(". as $x | $x.a? == .a", "1") == Kind::Runtime);
        assert!(run_filter(". as $x | .a == $x.a?", "1", true)? == "");
        assert!(run_filter(".a? as $x | $x == .a", "1", true)? == "");
        assert!(fault_kind(".a as $x | $x == .a?", "1") == Kind::Runtime);
        assert!(fault_kind(".a? as $x | $x.b? == .a.b", r#"{"a":1}"#) == Kind::Runtime);
        assert!(run_filter(".a? as $x | .a.b == $x.b?", r#"{"a":1}"#, true)? == "");
        Ok(())
    })
}
