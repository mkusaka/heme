use crate::support::*;

#[test]
fn non_path_stages_discarded_by_downstream_empty_select_or_control_flow_succeed_across_path_del_pick_and_updates()
 {
    big(|| {
        assert!(
            run_filter(
                r#"try [path((try error("x") catch .) | empty)] catch ."#,
                "null",
                true
            )? == "[]"
        );
        assert!(
            run_filter(
                r#"try del((try error("x") catch .) | empty) catch ."#,
                r#"{"a":1}"#,
                true
            )? == r#"{"a":1}"#
        );
        assert!(
            run_filter(
                r#"try (((try error("x") catch .) | empty) |= 9) catch ."#,
                r#"{"a":1}"#,
                true
            )? == r#"{"a":1}"#
        );
        assert!(
            run_filter(
                r#"try (((try error("x") catch .) | empty) = 9) catch ."#,
                r#"{"a":1}"#,
                true
            )? == r#"{"a":1}"#
        );
        assert!(
            run_filter(
                r#"try (((try error("x") catch .) | empty) += 9) catch ."#,
                r#"{"a":1}"#,
                true
            )? == r#"{"a":1}"#
        );
        assert!(
            run_filter(
                r#"try pick(.a, ((try error("x") catch .) | empty)) catch ."#,
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"{"a":1}"#
        );

        assert!(run_filter(r#"try [path({"c":9} | empty)] catch ."#, "null", true)? == "[]");
        assert!(run_filter("try [path(1 | select(false))] catch .", "null", true)? == "[]");
        assert!(
            run_filter(
                r#"try del(("x" | empty), (1 | select(false))) catch ."#,
                r#"{"a":1}"#,
                true
            )? == r#"{"a":1}"#
        );
        assert!(
            run_filter(
                r#"try del(.a, ((try error("x") catch .) | empty)) catch ."#,
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"{"b":2}"#
        );
        assert!(
            run_filter(
                r#"try ((.a, ((try error("x") catch .) | empty)) |= (. + 10)) catch ."#,
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"{"a":11,"b":2}"#
        );
        assert!(
            run_filter(
                r#"try ((.a, ({"c":9} | empty)) = 7) catch ."#,
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"{"a":7,"b":2}"#
        );
        assert!(
            run_filter(
                r#"try ((.a, ({"c":9} | empty)) += 7) catch ."#,
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"{"a":8,"b":2}"#
        );

        assert!(
            run_filter(
                r#"[path((1, .) | select(type == "object") | .a)]"#,
                r#"{"a":1}"#,
                true
            )? == r#"[["a"]]"#
        );
        assert!(
            run_filter(
                "((.a[] | (if . == 1 then . else 99 end) | select(. == 1)) |= 10)",
                r#"{"a":[1,2]}"#,
                true
            )? == r#"{"a":[10,2]}"#
        );
        assert!(
            run_filter(
                "del(if .a == 1 then .a else (99 | empty) end)",
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"{"b":2}"#
        );
        assert!(
            run_filter(
                "(if .a == 2 then .a else (99 | select(false)) end) |= 99",
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"{"a":1,"b":2}"#
        );

        assert!(
            run_filter(
                "[[path((.a // 99) | empty)], [path((1 // 2) | empty)], [path((false // 2) | empty)]]",
                r#"{"a":false}"#,
                true
            )? == "[[],[],[]]"
        );
        assert!(
            run_filter(
                "[[path(1 | (99 as $x | empty))], [path(def f: 1; f | empty)], [path(def f(g): g | empty; f(1))]]",
                r#"{"a":1}"#,
                true
            )? == "[[],[],[]]"
        );
        assert!(
            run_filter(
                "[[path(label $out | (.a, (1 | break $out)))], [path(label $out | (1 | (break $out, .a)))]]",
                r#"{"a":1}"#,
                true
            )? == r#"[[["a"]],[]]"#
        );
        assert!(run_filter("[[path(1 | nulls)], [path(1 | arrays)]]", "null", true)? == "[[],[]]");
        Ok(())
    })
}

#[test]
fn catch_handlers_and_spine_expressions_producing_matching_null_or_boolean_immediates_preserve_path_identity()
 {
    big(|| {
        assert!(
            run_filter(
                r#"[ (null | [path(try error("x") catch null)]), (true | [path(try error("x") catch true)]), (false | [path(try error("x") catch false)]) ]"#,
                "null",
                true
            )? == "[[[]],[[]],[[]]]"
        );
        assert!(
            run_filter(
                r#"[path(.a | try error("x") catch null)]"#,
                r#"{"a":null}"#,
                true
            )? == r#"[["a"]]"#
        );
        assert!(
            run_filter(
                r#"[path(.a | try error("x") catch true)]"#,
                r#"{"a":true}"#,
                true
            )? == r#"[["a"]]"#
        );

        // Unwinding a partial prefix inside `try` restores `at_path` to the pre-`try` node.
        assert!(run_filter(r#"[path(try (.a | error("x")) catch null)]"#, "null", true)? == "[[]]");
        assert!(
            r2_msg(r#"path(try (.a | error("x")) catch null)"#, r#"{"a":1}"#)
                == "Invalid path expression with result null"
        );

        // `error(null)` on `null` enters `catch` intact at `null`, while on `{\"a\":1}` it enters detached at `null`.
        assert!(run_filter("[path(try error(null) catch .a)]", "null", true)? == r#"[["a"]]"#);
        assert!(
            r2_msg("path(try error(null) catch .a)", r#"{"a":1}"#)
                == r#"Invalid path expression near attempt to access element "a" of null"#
        );

        // Reattaching immediate `null`/`bool` across pipes, `//`, `getpath`, `isempty`, `del` and `|=`.
        assert!(
            run_filter(
                r#"[ (null | [path(1 | null)]), (true | [path(false // true)]), (false | [path(false // .)]), (null | [path({"a":null} | getpath(["a"]))]), (true | [path(isempty(empty))]) ]"#,
                "null",
                true
            )? == "[[[]],[[]],[[]],[[]],[[]]]"
        );
        assert!(run_filter(r#"(try error("x") catch null) |= 42"#, "null", true)? == "42");
        assert!(run_filter(r#"del(try error("x") catch true)"#, "true", true)? == "null");
        assert!(
            run_filter(
                r#"del(.a | try error("x") catch null)"#,
                r#"{"a":null,"b":2}"#,
                true
            )? == r#"{"b":2}"#
        );
        Ok(())
    })
}

#[test]
fn invalid_path_diagnostics_distinguish_result_element_access_and_iteration_across_catch_brackets_and_optional_steps()
 {
    big(|| {
        assert!(
            r2_msg(r#"path(try error("x") catch .)"#, "null")
                == r#"Invalid path expression with result "x""#
        );
        assert!(
            r2_msg(r#"path((try error("x") catch .) | .[])"#, "null")
                == r#"Invalid path expression near attempt to iterate through "x""#
        );
        assert!(
            r2_msg(r#"path((try error("x") catch .) | .a)"#, "null")
                == r#"Invalid path expression near attempt to access element "a" of "x""#
        );
        assert!(
            r2_msg(r#"path(try error("x") catch (.a | empty))"#, r#"{"a":1}"#)
                == r#"Invalid path expression near attempt to access element "a" of "x""#
        );
        assert!(
            r2_msg(r#"del(try error("x") catch .a)"#, r#"{"a":1}"#)
                == r#"Invalid path expression near attempt to access element "a" of "x""#
        );
        assert!(
            r2_msg(
                r#"(try error("x") catch .a) |= (. + 10)"#,
                r#"{"a":1,"b":2}"#
            ) == r#"Invalid path expression near attempt to access element "a" of "x""#
        );
        assert!(
            r2_msg("path((1, 2) | if . == 1 then empty else . end)", "null")
                == "Invalid path expression with result 2"
        );

        // `INDEX_OPT` / `EACH_OPT` (`.a?`, `.[0]?`, `.[0:1]?`, `.[]?`) still reject detached targets,
        // whereas outer `(expr)?` (`FORK_OPT`) catches the runtime fault.
        assert!(
            r2_msg("path(1 | .a?)", "null")
                == r#"Invalid path expression near attempt to access element "a" of 1"#
        );
        assert!(
            r2_msg("path(1 | .a? | empty)", "null")
                == r#"Invalid path expression near attempt to access element "a" of 1"#
        );
        assert!(
            r2_msg("path(1 | .[0]?)", "null")
                == "Invalid path expression near attempt to access element 0 of 1"
        );
        assert!(
            r2_msg("path(1 | .[0:1]?)", "null")
                == r#"Invalid path expression near attempt to access element {"start":0,"end":1} of 1"#
        );
        assert!(
            r2_msg("path(1 | .[]?)", "null")
                == "Invalid path expression near attempt to iterate through 1"
        );
        assert!(
            run_filter(
                "[[path((1 | .a)?)], [path((1 | .[])?)], [path((1)? | empty)]]",
                "null",
                true
            )? == "[[],[],[]]"
        );
        assert!(r2_msg("path((1)?)", "null") == "Invalid path expression with result 1");

        // Dynamic bracket chains and 0-arg/1-arg `first`/`last`/`nth`.
        assert!(
            r2_msg(r#"path((try error("x") catch .)["a"])"#, r#"{"a":1}"#)
                == r#"Invalid path expression near attempt to access element "a" of "x""#
        );
        assert!(
            r2_msg(r#"path(("z")["c"] | empty)"#, r#"{"a":1}"#)
                == r#"Invalid path expression near attempt to access element "c" of "z""#
        );
        assert!(
            r2_msg(r#"path((1)["a"]?)"#, "null")
                == r#"Invalid path expression near attempt to access element "a" of 1"#
        );
        assert!(
            r2_msg("path((1)[0:1]?)", "null")
                == r#"Invalid path expression near attempt to access element {"start":0,"end":1} of 1"#
        );
        assert!(run_filter("[path(1 | .[empty])]", "null", true)? == "[]");
        assert!(
            r2_msg("path([1,2] | first | empty)", "null")
                == "Invalid path expression near attempt to access element 0 of [1,2]"
        );
        assert!(
            r2_msg("path([1,2] | nth(0) | empty)", "null")
                == "Invalid path expression near attempt to access element 0 of [1,2]"
        );

        // Key preview uses jq's 29-byte `char[30]` truncation budget rather than 14 bytes.
        let long_err = r2_msg(
            r#"path(1 | .["12345678901234567890123456789012345"])"#,
            "null",
        );
        assert!(long_err.starts_with(
            "Invalid path expression near attempt to access element \"1234567890123456789012"
        ));
        assert!(long_err.ends_with(" of 1"));

        // Nested `try` exit boundaries: `PATH_END` and downstream stages outside `try` are not caught by an exited inner `try`.
        assert!(
            r2_msg(r#"path(try 1 catch "caught")"#, "null")
                == "Invalid path expression with result 1"
        );
        assert!(
            r2_msg("path(try 1 catch null)", "null") == "Invalid path expression with result 1"
        );
        assert!(
            r2_msg(r#"path(try (try 1 catch "a") catch "b")"#, "null")
                == "Invalid path expression with result 1"
        );
        assert!(
            r2_msg("path((try 1 catch .a) | .b)", r#"{"a":1}"#)
                == r#"Invalid path expression near attempt to access element "b" of 1"#
        );
        assert!(
            r2_msg(r#"path(try ((try 1 catch "a") | .x) catch "b")"#, "null")
                == r#"Invalid path expression with result "b""#
        );
        Ok(())
    })
}

#[test]
fn streaming_path_and_generators_inside_path_preserve_causal_effects_short_circuiting_and_bounds() {
    big(|| {
        // Streaming consumers outside `path(...)` stop early before later invalid/faulting branches run.
        assert!(run_filter("first(path(.a, (1 | .b)))", r#"{"a":1}"#, true)? == r#"["a"]"#);
        assert!(
            run_filter(r#"[limit(1; path(.a, error("boom")))]"#, r#"{"a":1}"#, true)?
                == r#"[["a"]]"#
        );
        assert!(
            run_filter(
                "[isempty(path(empty)), isempty(path(.a, (1 | .b)))]",
                r#"{"a":1}"#,
                true
            )? == "[true,false]"
        );
        assert!(run_filter("first(path(.[range(1000000000)]))", "[]", true)? == "[0]");
        assert!(
            r2_msg("path(1 | .[range(1000000000)])", "null")
                == "Invalid path expression near attempt to access element 0 of 1"
        );
        assert!(r2_msg("path(.[range(1000000000)])", "1") == "Cannot index number with number (0)");
        assert!(r2_msg("path(repeat(1))", "null") == "Invalid path expression with result 1");
        assert!(
            r2_msg(
                r#"path(.a, error("second")) | error("first")"#,
                r#"{"a":1}"#
            ) == "first"
        );
        assert!(
            r2_msg(
                r#"path(try .a catch "caught") | error("downstream")"#,
                r#"{"a":1}"#
            ) == "downstream"
        );
        assert!(
            run_filter(
                "label $out | path(.a, (1 | .b)) | ., break $out",
                r#"{"a":1}"#,
                true
            )? == r#"["a"]"#
        );

        // Bounded & recursive generators inside `path(...)`.
        assert!(
            run_filter(
                "[[path(first(.[] | .a))], [path(limit(1; .[] | .a))]]",
                r#"[{"a":1}, 2]"#,
                true
            )? == r#"[[[0,"a"]],[[0,"a"]]]"#
        );
        assert!(
            run_filter("[path(skip(1; .[]) | .a)]", r#"[2, {"a":1}]"#, true)? == r#"[[1,"a"]]"#
        );
        assert!(
            run_filter(
                "[[path(limit(0.5; .a, .b))], [path(skip(0.5; .a, .b))], [path(skip(1.5; .a, .b))], [path(nth(0.5; .a, .b))], [path(nth(1.5; .a, .b))]]",
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"[[["a"]],[["a"],["b"]],[["b"]],[["a"]],[["b"]]]"#
        );
        assert!(
            run_filter(
                "[[path(skip(1; 1, .b))], [path(nth(1; 1, .b))], [path(limit(0; 1))], [path(limit(1; 1, .a) | empty)]]",
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"[[["b"]],[["b"]],[],[]]"#
        );
        assert!(run_filter(r#"[path(limit("x"; 1 | empty))]"#, r#"{"a":1}"#, true)? == "[]");
        assert!(
            r2_msg(r#"path(limit("x"; .a))"#, r#"{"a":1}"#)
                == r#"string ("x") and number (1) cannot be subtracted"#
        );
        assert!(r2_msg("path(limit(-1; empty))", "null") == "limit doesn't support negative count");
        assert!(r2_msg("path(skip(-1; empty))", "null") == "skip doesn't support negative count");
        assert!(r2_msg("path(nth(-1; empty))", "null") == "nth doesn't support negative indices");

        assert!(
            run_filter(
                r#"[path(until(has("b")?; .a))]"#,
                r#"{"a":{"a":{"b":1}}}"#,
                true
            )? == r#"[["a","a"]]"#
        );
        assert!(
            run_filter(
                r#"[path(while(type == "object"; .a))]"#,
                r#"{"a":{"a":1}}"#,
                true
            )? == r#"[[],["a"]]"#
        );
        assert!(
            run_filter(
                "[[path(1 | while(. < 1; . + 1))], [path(1 | until(true; .a) | empty)]]",
                "null",
                true
            )? == "[[],[]]"
        );
        assert!(
            run_filter(
                r#"[path(recurse(if type == "object" then .[] else empty end))]"#,
                r#"{"a":{"b":1}}"#,
                true
            )? == r#"[[],["a"],["a","b"]]"#
        );
        assert!(
            run_filter("[path(recurse(.a; . != null))]", r#"{"a":{"b":1}}"#, true)?
                == r#"[[],["a"]]"#
        );
        assert!(
            run_filter("[path(limit(2; repeat(.a)))]", r#"{"a":1}"#, true)? == r#"[["a"],["a"]]"#
        );
        assert!(r2_msg("path(1 | ..)", "null") == "Invalid path expression with result 1");
        assert!(
            r2_msg("path(1 | .. | empty)", "null")
                == "Invalid path expression near attempt to iterate through 1"
        );

        // `debug` preserves path tracking and records diagnostics even when downstream drops a detached value.
        assert!(run_filter("[path(.a | debug)]", r#"{"a":1}"#, true)? == r#"[["a"]]"#);
        assert!(r2_diag("[path(1 | debug | empty)]", "null")? == "[\"DEBUG:\",1]\n");

        // Dynamic slice/subarray keys, detached bracket targets that reattach, and assignment RHS/LHS order.
        assert!(
            run_filter(
                r#"[path(.[{"start":0,"end":2}, {"start":1,"end":3}])]"#,
                r#""hello""#,
                true
            )? == r#"[[{"start":0,"end":2}],[{"start":1,"end":3}]]"#
        );
        assert!(run_filter("[path(.[[1,2]])]", "[1,2,1,2]", true)? == "[[[1,2]]]");
        assert!(
            run_filter(
                r#"[path(try error({"k":"a"}) catch ((null)[(.k)]))]"#,
                "null",
                true
            )? == r#"[["a"]]"#
        );
        assert!(
            r2_msg(
                r#"path(try error({"k":"a"}) catch (.x[(.k)]))"#,
                r#"{"k":"v"}"#
            ) == r#"Invalid path expression near attempt to access element "x" of {"k":"a"}"#
        );
        assert!(
            run_filter("[path(getpath(path(.a.b)))]", r#"{"a":{"b":1}}"#, true)?
                == r#"[["a","b"]]"#
        );
        assert!(
            r2_msg("path(path(.a))", r#"{"a":1}"#)
                == r#"Invalid path expression with result ["a"]"#
        );

        assert!(r2_msg(r#"del(error("boom") | empty)"#, r#"{"a":1}"#) == "boom");
        assert!(r2_msg(r#"(error("boom") | empty) |= 1"#, r#"{"a":1}"#) == "boom");
        assert!(
            r2_msg("((1/0) | empty) |= 1", r#"{"a":1}"#)
                == "number (1) and number (0) cannot be divided because the divisor is zero"
        );
        assert!(run_filter("[((1 | .a) = empty)]", r#"{"a":1}"#, true)? == "[]");
        assert!(
            r2_msg("(1 | .a) |= empty", r#"{"a":1}"#)
                == r#"Invalid path expression near attempt to access element "a" of 1"#
        );
        assert!(
            run_filter(
                "[((.a, (1 | empty)) |= (10, 20))]",
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"[{"a":10,"b":2}]"#
        );
        assert!(
            run_filter("[((.a, (1 | empty)) = (10, 20))]", r#"{"a":1,"b":2}"#, true)?
                == r#"[{"a":10,"b":2},{"a":20,"b":2}]"#
        );
        assert!(run_filter(r#"((try error("x") catch null) |= empty)"#, "null", true)? == "null");
        assert!(r2_msg(".[range(1000000000)] |= 9", "1") == "Cannot index number with number (0)");
        assert!(r2_msg(".[range(1000000000)] = 9", "1") == "Cannot index number with number (0)");

        // Deep flat pipe chain, deep `..` (`FAST_WALK_DEPTH` handoff), and array-write ceiling stay stack-safe and bounded.
        let deep_chain = repeat(".a", 2000);
        assert!(run_filter(&*format!("path({}) | length", deep_chain), "null", true)? == "2000");
        assert!(run_filter(&*format!("del({})", deep_chain), "null", true)? == "null");
        let open_b = repeat("[", 200);
        let close_b = repeat("]", 200);
        let deep_nest = &*format!("{}0{}", open_b, close_b);
        assert!(run_filter("[path(..)] | length", deep_nest, true)? == "201");
        assert!(run_filter("first(skip(200; path(..))) | length", deep_nest, true)? == "200");
        assert!(r2_msg(".[536870912] |= 1", "null") == "Array index too large");
        Ok(())
    })
}

#[test]
fn runaway_repeat_inside_path_del_and_updates_faults_at_max_loop_steps() {
    big(|| {
        assert!(r2_msg("first(path(repeat(empty)))", "null") == "repeat ran too long");
        assert!(r2_msg("[path(repeat(.a))]", r#"{"a":1}"#) == "repeat ran too long");
        assert!(r2_msg("del(repeat(.a))", r#"{"a":1}"#) == "repeat ran too long");
        assert!(r2_msg("(repeat(.a) |= 2)", r#"{"a":1}"#) == "repeat ran too long");
        assert!(
            run_filter("[limit(3; path(repeat(.a)))]", r#"{"a":1}"#, true)?
                == r#"[["a"],["a"],["a"]]"#
        );
        assert!(
            run_filter("[path(limit(3; repeat(.a)))]", r#"{"a":1}"#, true)?
                == r#"[["a"],["a"],["a"]]"#
        );
        Ok(())
    })
}

#[test]
fn multi_generator_sub_operands_in_path_del_pick_and_updates_stream_causally_without_re_evaluating()
{
    big(|| {
        // All 9 V3-2 witnesses from independent review §3.
        assert!(
            r2_msg(
                r#"path(.["x", error("second")]) | error("first")"#,
                r#"{"x":1}"#
            ) == "first"
        );
        assert!(
            run_filter(
                r#"first(path(.["x", error("boom")].y))"#,
                r#"{"x":{"y":1}}"#,
                true
            )? == r#"["x","y"]"#
        );
        assert!(
            run_filter(r#"first(path(.["x", error("boom")]?))"#, r#"{"x":1}"#, true)? == r#"["x"]"#
        );
        assert!(
            r2_msg(r#"path(.[0, error("second")])"#, "{}") == "Cannot index object with number (0)"
        );
        assert!(
            run_filter(
                r#"first(path(.a["x", error("boom")]))"#,
                r#"{"a":{"x":1}}"#,
                true
            )? == r#"["a","x"]"#
        );
        assert!(
            r2_msg(r#"path((1)["x", error("second")])"#, "null")
                == r#"Invalid path expression near attempt to access element "x" of 1"#
        );
        assert!(
            run_filter(r#"first(path(.[0 : (1, error("boom"))]))"#, "[]", true)?
                == r#"[{"start":0,"end":1}]"#
        );
        assert!(
            r2_msg(r#".a["x", error("second")] |= 9"#, r#"{"a":1}"#)
                == r#"Cannot index number with string ("x")"#
        );
        assert!(
            run_filter(
                r#"first(path(("a", error("boom")) as $k | .[$k]))"#,
                r#"{"a":1}"#,
                true
            )? == r#"["a"]"#
        );

        // Chained multi-generator brackets, slices, optional skips, and causal outer-key-first order.
        assert!(r2_msg(r#"path((error("target"))[error("key")])"#, "null") == "key");
        assert!(r2_msg(r#"path(.[error("k")][error("j")])"#, "null") == "j");
        assert!(
            run_filter(
                r#"[path((.a, .b)["x", "y"])]"#,
                r#"{"a":{"x":1,"y":2},"b":{"x":3,"y":4}}"#,
                true
            )? == r#"[["a","x"],["b","x"],["a","y"],["b","y"]]"#
        );
        assert!(
            run_filter("[path(.a[0, 1][0, 1])]", r#"{"a":[[10,20],[30,40]]}"#, true)?
                == r#"[["a",0,0],["a",1,0],["a",0,1],["a",1,1]]"#
        );
        assert!(
            run_filter(
                r#"first(path(.a[0, error("inner")][0, error("outer")]))"#,
                r#"{"a":[[10,20],[30,40]]}"#,
                true
            )? == r#"["a",0,0]"#
        );
        assert!(
            run_filter(
                r#"[limit(2; path(.a[0, 1][0, error("outer")]))]"#,
                r#"{"a":[[10,20],[30,40]]}"#,
                true
            )? == r#"[["a",0,0],["a",1,0]]"#
        );
        assert!(r2_msg(r#"path(.[error("start") : error("end")])"#, "null") == "start");
        assert!(
            r2_msg(
                r#"path((error("tgt"))[error("start") : error("end")])"#,
                "null"
            ) == "start"
        );
        assert!(
            run_filter("[path(.[(0, 1) : (1, 2)])]", "[10,20,30]", true)?
                == r#"[[{"start":0,"end":1}],[{"start":0,"end":2}],[{"start":1,"end":1}],[{"start":1,"end":2}]]"#
        );
        assert!(
            run_filter(
                r#"first(path(.[(0, error("s2")) : (1, error("e2"))]))"#,
                "[10,20,30]",
                true
            )? == r#"[{"start":0,"end":1}]"#
        );
        assert!(
            run_filter(
                r#"[limit(2; path(.[(0, error("s2")) : (1, 2)]))]"#,
                "[10,20,30]",
                true
            )? == r#"[[{"start":0,"end":1}],[{"start":0,"end":2}]]"#
        );
        assert!(run_filter(r#"first(path(.["bad", 0, error("boom")]?))"#, "[10]", true)? == "[0]");

        // Assignment, update, del and pick with multi-generator keys and inner `first(...)` cuts.
        assert!(
            r2_msg(r#".a["x", error("second")] = 9"#, r#"{"a":1}"#)
                == r#"Cannot index number with string ("x")"#
        );
        assert!(
            r2_msg(r#".a["x", error("second")] += 9"#, r#"{"a":1}"#)
                == r#"Cannot index number with string ("x")"#
        );
        assert!(
            r2_msg(r#"del(.a["x", error("second")])"#, r#"{"a":1}"#)
                == r#"Cannot index number with string ("x")"#
        );
        assert!(
            r2_msg(r#"pick(.a["x", error("second")])"#, r#"{"a":1}"#)
                == r#"Cannot index number with string ("x")"#
        );
        assert!(
            run_filter(
                r#"del(first(.["a", error("boom")]))"#,
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"{"b":2}"#
        );
        assert!(
            run_filter(
                r#"(first(.["a", error("boom")]) |= 99)"#,
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"{"a":99,"b":2}"#
        );

        // Streaming sub-operands across `nth(k)`, `getpath(p)`, `select(cond)`, `if cond`, `def f($x)`,
        // `limit`/`skip`/`nth` counts, `while`/`until`/`recurse` predicates, and detached spine generators.
        assert!(run_filter(r#"first(path(nth(0, error("boom"))))"#, "[10,20]", true)? == "[0]");
        assert!(
            r2_msg(
                r#"path(nth(0, error("second"))) | error("first")"#,
                "[10,20]"
            ) == "first"
        );
        assert!(
            r2_msg(r#"path(1 | nth(0, error("second")))"#, "null")
                == "Invalid path expression near attempt to access element 0 of 1"
        );
        assert!(
            run_filter(
                r#"first(path(getpath(["a","b"], error("boom"))))"#,
                r#"{"a":{"b":1}}"#,
                true
            )? == r#"["a","b"]"#
        );
        assert!(
            r2_msg(r#"path(getpath(1, error("second")))"#, r#"{"a":1}"#)
                == "Path must be specified as an array"
        );
        assert!(
            run_filter(
                r#"first(path(.a | select(false, true, error("boom"))))"#,
                r#"{"a":1}"#,
                true
            )? == r#"["a"]"#
        );
        assert!(
            run_filter(
                r#"first(path(if (true, error("boom")) then .a else .b end))"#,
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"["a"]"#
        );
        assert!(
            run_filter(
                r#"[limit(2; path(if (true, false, error("boom")) then .a else .b end))]"#,
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"[["a"],["b"]]"#
        );
        assert!(
            run_filter(
                r#"first(path(def f($k): .[$k]; f("a", error("boom"))))"#,
                r#"{"a":1}"#,
                true
            )? == r#"["a"]"#
        );
        assert!(
            run_filter(
                r#"first(path(def f($a; $b): .[$a][$b]; f("a", error("a2"); "x", error("b2"))))"#,
                r#"{"a":{"x":1}}"#,
                true
            )? == r#"["a","x"]"#
        );
        assert!(
            run_filter(
                r#"first(path(limit((1, error("boom")); .a, .b)))"#,
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"["a"]"#
        );
        assert!(
            r2_msg(r#"path(limit((-1, error("second")); .a))"#, r#"{"a":1}"#)
                == "limit doesn't support negative count"
        );
        assert!(
            run_filter(
                r#"first(path(skip((1, error("boom")); .a, .b)))"#,
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"["b"]"#
        );
        assert!(
            run_filter(
                r#"first(path(nth((1, error("boom")); .a, .b)))"#,
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"["b"]"#
        );
        assert!(
            run_filter(
                r#"first(path(while((true, error("boom")); .a)))"#,
                r#"{"a":{"b":1}}"#,
                true
            )? == "[]"
        );
        assert!(
            run_filter(
                r#"first(path(until((true, error("boom")); .a)))"#,
                r#"{"a":{"b":1}}"#,
                true
            )? == "[]"
        );
        assert!(
            run_filter(
                r#"[limit(2; path(recurse(.a; (true, error("boom")))))]"#,
                r#"{"a":{"b":1}}"#,
                true
            )? == r#"[[],["a"]]"#
        );
        assert!(run_filter(r#"first(path((null, error("boom"))))"#, "null", true)? == "[]");
        assert!(r2_msg(r#"path((null, error("second"))) | error("first")"#, "null") == "first");
        assert!(
            r2_msg(r#"path((1, error("second")) | .a)"#, "null")
                == r#"Invalid path expression near attempt to access element "a" of 1"#
        );

        // Nested `path(...)` inside sub-operand, `try` exit propagation across `PathOperand`,
        // single-evaluation proof via `debug`, and 3,000-deep `[$k]` stack-safety preservation.
        assert!(
            run_filter(
                r#"first(path((path(.a, error("inner_unused")), error("outer_unused")) as $p | getpath($p)))"#,
                r#"{"a":1}"#,
                true
            )? == r#"["a"]"#
        );
        assert!(
            r2_msg(
                r#"path((try ("a", "b") catch "caught") as $k | .[$k])"#,
                "1"
            ) == r#"Cannot index number with string ("a")"#
        );
        assert!(
            r2_msg(
                r#"path((try ((try ("a", "b") catch "sub") as $k | .[$k]) catch "outer") | (1 | .x))"#,
                r#"{"a":1}"#
            ) == r#"Invalid path expression near attempt to access element "x" of 1"#
        );
        assert!(
            r2_diag(
                r#"first(path(.a[("x" | debug), ("y" | debug)]))"#,
                r#"{"a":{"x":1,"y":2}}"#
            )? == "[\"DEBUG:\",\"x\"]\n"
        );
        assert!(
            r2_diag(
                r#"first(path((("a" | debug), ("b" | debug)) as $k | .[$k]))"#,
                r#"{"a":1}"#
            )? == "[\"DEBUG:\",\"a\"]\n"
        );
        let deep_dyn = repeat("[$k]", 3000);
        assert!(
            run_filter(
                &*format!("\"a\" as $k | path(.{}) | length", deep_dyn),
                "null",
                true
            )? == "3000"
        );
        Ok(())
    })
}

#[test]
fn computed_pattern_keys_nested_try_label_sub_operands_and_retries_preserve_cardinality_and_escape_boundaries()
 {
    big(|| {
        // V4-1: `Node.Bind` with multi-output computed object-pattern keys (`{("a","b"): $k}`) across
        // root brackets, `del`, chained brackets, dynamic slices, `|=` updates, and outer `as $p`.
        assert!(
            run_filter(
                r#"[path(.[{"a":"x","b":"y"} as {("a","b"): $k} | $k])]"#,
                r#"{"x":1,"y":2}"#,
                true
            )? == r#"[["x"],["y"]]"#
        );
        assert!(
            run_filter(
                r#"del(.[{"a":"x","b":"y"} as {("a","b"): $k} | $k])"#,
                r#"{"x":1,"y":2}"#,
                true
            )? == "{}"
        );
        assert!(
            run_filter(
                r#"[path(.d[{"a":"x","b":"y"} as {("a","b"): $k} | $k])]"#,
                r#"{"d":{"x":1,"y":2}}"#,
                true
            )? == r#"[["d","x"],["d","y"]]"#
        );
        assert!(
            run_filter(
                r#"[path(.[({"a":0,"b":1} as {("a","b"): $i} | $i) : 2])]"#,
                "[10,20,30]",
                true
            )? == r#"[[{"start":0,"end":2}],[{"start":1,"end":2}]]"#
        );
        assert!(
            run_filter(
                r#"[path(.[2 : ({"a":2,"b":3} as {("a","b"): $i} | $i)])]"#,
                "[10,20,30]",
                true
            )? == r#"[[{"start":2,"end":2}],[{"start":2,"end":3}]]"#
        );
        assert!(
            run_filter(
                r#"[path(({"a":"x","b":"y"} as {("a","b"): $k} | $k) as $p | .[$p])]"#,
                r#"{"x":1,"y":2}"#,
                true
            )? == r#"[["x"],["y"]]"#
        );
        assert!(
            run_filter(
                r#"[path(.[[{"a":"x","b":"y"}] as [{("a","b"): $k}] | $k])]"#,
                r#"{"x":1,"y":2}"#,
                true
            )? == r#"[["x"],["y"]]"#
        );
        assert!(
            run_filter(
                r#"[path(.[{"a":"x","b":"y"} as [$k] ?// {("a","b"): $k} | $k])]"#,
                r#"{"x":1,"y":2}"#,
                true
            )? == r#"[["x"],["y"]]"#
        );
        assert!(
            run_filter(
                r#"first(path(.[{"a":"x","b":"y"} as {("a","b"): $k} | if $k == "x" then $k else error("boom") end]))"#,
                r#"{"x":1,"y":2}"#,
                true
            )? == r#"["x"]"#
        );
        assert!(
            r2_msg(
                r#".[{"a":"x","b":"y"} as {("a","b"): $k} | if $k == "x" then 0 else error("second") end] |= 9"#,
                r#"{"x":1}"#
            ) == "Cannot index object with number (0)"
        );
        assert!(
            run_filter(
                r#"[path(def f($k): .[$k]; f({"a":"x","b":"y"} as {("a","b"): $k} | $k))]"#,
                r#"{"x":1,"y":2}"#,
                true
            )? == r#"[["x"],["y"]]"#
        );

        // V4-2: Nested `try` / `?` / `label` inside streamed sub-operands must never swallow faults
        // raised by the enclosing path step or downstream pipeline.
        assert!(
            r2_msg(r#"path(.[(("a", "b")?)?])"#, "1") == r#"Cannot index number with string ("a")"#
        );
        assert!(
            r2_msg(
                r#"path(.[try (try ("a", "b") catch empty) catch empty])"#,
                "1"
            ) == r#"Cannot index number with string ("a")"#
        );
        assert!(
            r2_msg(
                r#"path((try (try ("a", "b") catch "inner") catch "outer") as $k | .[$k])"#,
                "1"
            ) == r#"Cannot index number with string ("a")"#
        );
        assert!(
            r2_msg(
                r#"path((try (try error("e") catch ("a", "b")) catch "outer") as $k | .[$k])"#,
                "1"
            ) == r#"Cannot index number with string ("a")"#
        );
        assert!(
            r2_msg(
                r#"path((label $l1 | label $l2 | ("a", break $l2, break $l1)) as $k | .[$k])"#,
                "1"
            ) == r#"Cannot index number with string ("a")"#
        );
        assert!(
            r2_msg(
                r#"[(try (try (1, 2) catch "inner") catch "outer") | if . == 1 then error("boom") else . end]"#,
                "null"
            ) == "boom"
        );
        assert!(
            run_filter(
                r#"[label $out | (try path((try ("a", "b") catch "sub") as $k | .[$k]) catch ["mid"]) | ., break $out]"#,
                r#"{"a":1,"b":2}"#,
                true
            )? == r#"[["a"]]"#
        );

        // V4-3: `?//` (`Pattern.Choice`) retries clear stale `escaped` and `try_escape` latches across
        // both path-mode and value-mode alternative arms.
        assert!(
            run_filter(
                r#"[path([1] as [$a] ?// $a | if $a == 1 then .x else ((try (1 | .bad) catch empty), .y) end) | if . == ["x"] then error("downstream") else . end]"#,
                r#"{"x":1,"y":2}"#,
                true,
            )? == r#"[["y"]]"#
        );
        assert!(
            run_filter(
                r#"[path((try ((([1] as [$x] ?// $x | if $x == 1 then ("a","a") else empty end) as $k | .[$k]), (1 | .bad)) catch empty) | if . == 1 then (1 | .after_try) else . end)]"#,
                r#"{"a":1,"b":2}"#,
                true,
            )? == "[]"
        );
        assert!(
            run_filter(
                r#"[limit(5; (try ([1] as [$a] ?// $a | if $a == 1 then 10 else (try error("inner") catch 20) end) catch "outer") | if . == 10 then error("downstream") else . end)]"#,
                "null",
                true,
            )? == "[20]"
        );
        // Destructuring establishes bindings without contributing to the tracked path (matching
        // upstream jq #3602 / gojq; jq 1.8.2 predates #3602 and suffers from jqlang/jq#3128, where
        // destructuring rejects non-null inputs and object literals with "Invalid path expression"
        // while accidentally yielding [["a"],["b"]] on null only because null == null["a"]).
        assert!(run_filter(r#"[path(. as {("a","b"):$x} | .)]"#, "null", true)? == "[[],[]]");
        assert!(run_filter(r#"[path(. as {("a","b"):$x} | .)]"#, "{}", true)? == "[[],[]]");
        assert!(
            run_filter(
                r#"[path(. as {("a","b"):$x} | .)]"#,
                r#"{"a":1,"b":2}"#,
                true
            )? == "[[],[]]"
        );
        assert!(
            run_filter(
                r#"[path(limit(1; (([1,2] as [$k] ?// [$_,$k] | if $k == 1 then .a else .b end), .c)) | if . == 1 then error("e") else . end)]"#,
                r#"{"a":1,"b":2,"c":3}"#,
                true,
            )? == r#"[["b"]]"#
        );
        assert!(
            run_filter(
                r#"[path(. as {("a","b"):$k} | .[$k])]"#,
                r#"{"a":"x","b":"y","x":1,"y":2}"#,
                true
            )? == r#"[["x"],["y"]]"#
        );
        assert!(
            run_filter("del(. as {a:$k} | .[$k])", r#"{"a":"x","x":1,"y":2}"#, true)?
                == r#"{"a":"x","y":2}"#
        );
        assert!(
            run_filter(
                r#"[path({a:"x",b:"y"} as {("a",error("e")):$k} ?// {b:$k} | .[$k])]"#,
                r#"{"x":1,"y":2}"#,
                true,
            )? == r#"[["x"],["y"]]"#
        );
        assert!(
            r2_msg(
                r#"path(try ({a:"x",b:"y"} as {("a","b"):$k} | .[$k]) catch empty) | if . == ["x"] then error("downstream") else . end"#,
                r#"{"x":1,"y":2}"#,
            ) == "downstream"
        );
        Ok(())
    })
}

#[test]
fn bad_numeric_and_range_key_diagnostics_match_jq_1_8_2_previews_and_path_value_continues_past_nan()
{
    big(|| {
        // Witness 1 & Witness 2 (`path(.[0, error(...)])` preview and `getpath([nan, [1,2]])` continuation).
        assert!(
            r2_msg(r#"path(.[0, error("later")])"#, "{}") == "Cannot index object with number (0)"
        );
        assert!(r2_msg("getpath([nan, [1,2]])", "[0]") == "Cannot index null with array ([1,2])");
        assert!(
            r2_msg(r#"getpath([nan, "a", 0, [1,2]])"#, "[0]")
                == "Cannot index null with array ([1,2])"
        );
        assert!(r2_msg("getpath([nan, true])", "[0]") == "Cannot index null with boolean (true)");
        assert!(r2_msg("getpath([nan, [1,2]])", "null") == "Cannot index null with array ([1,2])");
        assert!(
            run_filter(
                r#"[getpath([nan, {"a":1}]), getpath([nan, {"start":0,"end":1}]), getpath([nan, 0]), getpath([nan, "a"])]"#,
                "[0]",
                true
            )? == "[null,null,null,null]"
        );

        // Exact numeric & 29-byte bounded previews across lookup, count, owned and borrowed projections.
        assert!(r2_msg(".[0]", "{}") == "Cannot index object with number (0)");
        assert!(r2_msg(".[-1]", "true") == "Cannot index boolean with number (-1)");
        assert!(r2_msg(".[1.5]", "{}") == "Cannot index object with number (1.5)");
        assert!(r2_msg(".[-1.500]", "{}") == "Cannot index object with number (-1.500)");
        assert!(r2_msg(".[1e2]", "{}") == "Cannot index object with number (1E+2)");
        assert!(r2_msg(".[nan]", r#""abc""#) == "Cannot index string with number (null)");
        assert!(
            r2_msg(".[infinite]", "{}")
                == "Cannot index object with number (1.7976931348623157e+308)"
        );
        assert!(
            r2_msg(".[12345678901234567890123456789]", "{}")
                == "Cannot index object with number (12345678901234567890123456789)"
        );
        assert!(
            r2_msg(".[123456789012345678901234567890]", "{}")
                == "Cannot index object with number (12345678901234567890123456...)"
        );
        assert!(
            r2_msg(".[[range(2000)]]", "{}")
                == "Cannot index object with array ([0,1,2,3,4,5,6,7,8,9,10,1...])"
        );
        assert!(r2_msg("[.[0]] | length", "{}") == "Cannot index object with number (0)");
        assert!(r2_msg("select(.[5])", "{}") == "Cannot index object with number (5)");
        assert!(r2_msg("({a:1}) | .[-3]", "null") == "Cannot index object with number (-3)");
        assert!(r2_msg("({a:1}) | .[1.5]", "null") == "Cannot index object with number (1.5)");
        assert!(r2_msg(".a[7].b", r#"{"a":{}}"#) == "Cannot index object with number (7)");

        // Range/slice messages and preserved key representations across lookup, path, getpath and setpath.
        assert!(
            r2_msg(".[0:1]", "{}") == r#"Cannot index object with object ({"start":0,"end":1})"#
        );
        assert!(
            r2_msg(".[:2]", "false")
                == r#"Cannot index boolean with object ({"start":null,"end":2})"#
        );
        assert!(
            r2_msg(".[1.50:2.50]", "{}")
                == r#"Cannot index object with object ({"start":1.50,"end":2.50})"#
        );
        assert!(
            r2_msg(".[1e2:2e3]", "{}")
                == r#"Cannot index object with object ({"start":1E+2,"end":2E+3})"#
        );
        assert!(
            r2_msg(".[12345678901234567890:98765432109876543210]", "{}")
                == r#"Cannot index object with object ({"start":1234567890123456...})"#
        );
        assert!(r2_msg(r#".["a":1]"#, "[1,2]") == "Array/string slice indices must be integers");
        assert!(
            r2_msg(r#".["a":1]"#, "{}")
                == r#"Cannot index object with object ({"start":"a","end":1})"#
        );
        assert!(run_filter(r#".["a":1]"#, "null", true)? == "null");
        assert!(
            r2_msg(r#"getpath([{"start":0,"end":1,"extra":99}])"#, "{}")
                == r#"Cannot index object with object ({"start":0,"end":1,"extra...})"#
        );
        assert!(
            r2_msg(r#"setpath([{"start":0,"end":1,"extra":99}]; [9])"#, "{}")
                == r#"Cannot index object with object ({"start":0,"end":1,"extra...})"#
        );
        assert!(
            r2_msg(r#"setpath([{"start":0,"end":1}]; "x")"#, r#""abc""#)
                == "Cannot update string slices"
        );
        assert!(
            r2_msg("setpath([nan, [1,2]]; 9)", "[1,2]") == "Cannot set array element at NaN index"
        );
        assert!(
            r2_msg("setpath([nan, [1,2]]; 9)", "null") == "Cannot set array element at NaN index"
        );
        assert!(r2_msg("setpath([-5, [1,2]]; 9)", "[1,2]") == "Out of bounds negative array index");
        assert!(
            run_filter(
                r#"[path(.[1e2]), path(.[123456789012345678901234567890]), path(.[1e2:2e3]), path(.[1.50:2.50]), path(.[9007199254740993:9007199254740995]), path(.[{"start":0,"end":1,"extra":99}])]"#,
                "[1,2,3]",
                true
            )? == r#"[[1E+2],[123456789012345678901234567890],[{"start":1E+2,"end":2E+3}],[{"start":1.50,"end":2.50}],[{"start":9007199254740993,"end":9007199254740995}],[{"start":0,"end":1,"extra":99}]]"#
        );

        // Assignment, optional suppression, destructuring and index-backed builtins.
        assert!(r2_msg(".[1.5] = 9", "{}") == "Cannot index object with number (1.5)");
        assert!(
            r2_msg(r#".a[1.5, error("later")] |= 9"#, r#"{"a":{}}"#)
                == "Cannot index object with number (1.5)"
        );
        assert!(
            run_filter(
                r#"[.[0]?, .[1.5]?, .[nan]?, .[0:1]?, .["a":1]?, path(.[0]?), ([.[0]?] | length)]"#,
                "{}",
                true
            )? == "[0]"
        );
        assert!(r2_msg("reverse", r#""abc""#) == "Cannot index string with number (2)");
        assert!(r2_msg("transpose", r#"[[1], "abc"]"#) == "Cannot index string with number (0)");
        assert!(r2_msg("combinations", r#""abc""#) == "Cannot index string with number (0)");
        assert!(
            r2_msg(r#"rindex("a")"#, r#"{"a":5}"#)
                == r#"Cannot index number with object ({"start":-1,"end":null})"#
        );
        assert!(
            r2_msg(r#"rindex("a")"#, r#"{"a":"hello"}"#) == "Cannot index string with number (0)"
        );
        assert!(
            r2_msg("1.5 as $k | . as {($k): $x} | $x", r#"{"a":1}"#)
                == "Cannot index object with number (1.5)"
        );
        Ok(())
    })
}
