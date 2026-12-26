use crate::support::*;
use heme_jq::time::{civil, days};

const CIVIL_MIN_DAY: i64 = -784_353_015_833;
const CIVIL_MAX_DAY: i64 = 784_351_576_776;

#[test]
fn any_all_every_arity_object_iteration_and_a_neutral_empty_condition() {
    big(|| {
        assert!(run_filter("[false,null,true] | any", "null", true)? == "true");
        assert!(run_filter("[1,2,3] | any(. > 2)", "null", true)? == "true");
        assert!(run_filter("[1,2,3] | any(.[]; . > 2)", "null", true)? == "true");
        assert!(run_filter("[true,1] | all", "null", true)? == "true");
        assert!(run_filter("[1,2,3] | all(. > 0)", "null", true)? == "true");
        assert!(run_filter("[1,2,3] | all(.[]; . > 0)", "null", true)? == "true");
        assert!(run_filter(r#"{"a":false,"b":true} | any, all"#, "null", true)? == "true\nfalse");
        // jq's `isempty(g|cond and empty)` makes a condition that emits nothing neutral.
        assert!(run_filter("[1,2,3] | all(.[]; empty)", "null", true)? == "true");
        assert!(run_filter("[1,2,3] | any(.[]; empty)", "null", true)? == "false");
        assert!(run_filter("[] | any, all", "null", true)? == "false\ntrue");
        assert!(refuses("5 | any", "null"));
        assert!(refuses("null | any", "null"));
        Ok(())
    })
}

#[test]
fn flatten_unbounded_depth_limited_zero_depth_and_object_inputs() {
    big(|| {
        assert!(run_filter("[1,[2,[3]],4] | flatten", "null", true)? == "[1,2,3,4]");
        assert!(run_filter("[1,[2,[3]],4] | flatten(1)", "null", true)? == "[1,2,[3],4]");
        assert!(run_filter("[[1,[2]]] | flatten(0)", "null", true)? == "[[1,[2]]]");
        assert!(run_filter("[1,[2,[3]]] | flatten(10)", "null", true)? == "[1,2,3]");
        assert!(run_filter(r#"{"a":1,"b":[2]} | flatten"#, "null", true)? == "[1,2]");
        assert!(refuses("[[1]] | flatten(-1)", "null"));
        assert!(refuses(r#""abc" | flatten"#, "null"));
        Ok(())
    })
}

#[test]
fn with_entries_identity_key_rewrite_entry_stream_and_empty() {
    big(|| {
        assert!(run_filter(r#"{"a":1} | with_entries(.)"#, "null", true)? == r#"{"a":1}"#);
        assert!(
            run_filter(
                r#"{"a":1,"b":2} | with_entries(if .key == "a" then .key = "z" else empty end)"#,
                "null",
                true
            )? == r#"{"z":1}"#
        );
        assert!(
            run_filter(
                r#"{"a":1,"b":2} | with_entries(.key |= . + "!")"#,
                "null",
                true
            )? == r#"{"a!":1,"b!":2}"#
        );
        assert!(run_filter(r#"{"a":1} | with_entries(empty)"#, "null", true)? == "{}");
        Ok(())
    })
}

#[test]
fn type_selectors_answer_select_type_with_jq_s_empty_stream() {
    big(|| {
        let input = r#"[null,true,1,"s",[],{}]"#;
        assert!(run_filter("map(arrays)", input, true)? == "[[]]");
        assert!(run_filter("map(objects)", input, true)? == "[{}]");
        assert!(run_filter("map(iterables)", input, true)? == "[[],{}]");
        assert!(run_filter("map(booleans)", input, true)? == "[true]");
        assert!(run_filter("map(numbers)", input, true)? == "[1]");
        assert!(run_filter("map(strings)", input, true)? == r#"["s"]"#);
        assert!(run_filter("map(nulls)", input, true)? == "[null]");
        assert!(run_filter("map(scalars)", input, true)? == r#"[null,true,1,"s"]"#);
        // `normals` skips 0, NaN and infinity; `finites` includes NaN (jq's own definition).
        assert!(
            run_filter(r#"[0,1,1.5,nan,infinite,"x"] | map(normals)"#, "null", true)? == "[1,1.5]"
        );
        assert!(
            run_filter(r#"[0,1,1.5,nan,infinite,"x"] | map(finites)"#, "null", true)?
                == "[0,1,1.5,null]"
        );
        Ok(())
    })
}

#[test]
fn in_index_and_join_match_jq_s_sql_ish_byte_shapes() {
    big(|| {
        assert!(run_filter("2 | IN(1,2,3)", "null", true)? == "true");
        assert!(run_filter("2 | IN(empty)", "null", true)? == "false");
        assert!(run_filter("[1,2] | IN(.[]; 2)", "null", true)? == "true");
        assert!(run_filter(r#"["a","b"] | INDEX(.)"#, "null", true)? == r#"{"a":"a","b":"b"}"#);
        assert!(
            run_filter(
                r#"[{"id":"a","v":1},{"id":"b","v":2}] | INDEX(.[]; .id)"#,
                "null",
                true
            )? == r#"{"a":{"id":"a","v":1},"b":{"id":"b","v":2}}"#
        );
        assert!(
            run_filter(
                r#"({"1":{"x":9}}) as $i | [{"id":"1"},{"id":"2"}] | JOIN($i; .id)"#,
                "null",
                true
            )? == r#"[[{"id":"1"},{"x":9}],[{"id":"2"},null]]"#
        );
        assert!(
            run_filter(
                r#"({"1":{"x":9}}) as $i | [{"id":"1"},{"id":"2"}] | JOIN($i; .[]; .id)"#,
                "null",
                true
            )? == "[{\"id\":\"1\"},{\"x\":9}]\n[{\"id\":\"2\"},null]"
        );
        assert!(
            run_filter(
                r#"({"1":{"x":9}}) as $i | [{"id":"1"},{"id":"2"}] | JOIN($i; .[]; .id; .[0] + .[1])"#,
                "null",
                true
            )? == "{\"id\":\"1\",\"x\":9}\n{\"id\":\"2\"}"
        );
        Ok(())
    })
}

#[test]
fn pick_keeps_only_the_named_paths_including_a_missing_member_as_null() {
    big(|| {
        assert!(
            run_filter(r#"{"a":1,"b":{"c":2,"d":3}} | pick(.a,.b.c)"#, "null", true)?
                == r#"{"a":1,"b":{"c":2}}"#
        );
        assert!(run_filter(r#"{"a":1} | pick(.b)"#, "null", true)? == r#"{"b":null}"#);
        assert!(run_filter("[1,2] | pick(.[])", "null", true)? == "[1,2]");
        assert!(run_filter(r#"{"a":1} | pick(.)"#, "null", true)? == r#"{"a":1}"#);
        Ok(())
    })
}

#[test]
fn recurse_and_recurse_down_walk_preorder_and_a_limit_stops_the_generator() {
    big(|| {
        assert!(
            run_filter(r#"{"a":[1,2]} | [recurse]"#, "null", true)? == r#"[{"a":[1,2]},[1,2],1,2]"#
        );
        assert!(run_filter("5 | [recurse]", "null", true)? == "[5]");
        assert!(run_filter("1 | [recurse(. + 1; . < 4)]", "null", true)? == "[1,2,3]");
        assert!(
            run_filter(r#"{"a":[1,2]} | [recurse_down]"#, "null", true)?
                == r#"[{"a":[1,2]},[1,2],1,2]"#
        );
        assert!(run_filter("1 | first(recurse(. + 1))", "null", true)? == "1");
        assert!(run_filter("[limit(3; recurse(. + [0]))]", "null", true)? == "[null,[0],[0,0]]");
        Ok(())
    })
}

#[test]
fn getpath_setpath_and_delpaths_agree_with_jq_s_path_arrays() {
    big(|| {
        assert!(
            run_filter(
                r#"{"a":[10,20]} | getpath(["a",1]), getpath(["z",0])"#,
                "null",
                true
            )? == "20\nnull"
        );
        assert!(run_filter(r#"{"a":1} | getpath([])"#, "null", true)? == r#"{"a":1}"#);
        assert!(run_filter("[1,2] | getpath([1.7])", "null", true)? == "2");
        assert!(refuses(r#"{"a":1} | getpath(["a","b"])"#, "null"));
        assert!(
            run_filter(r#"null | setpath(["a",0,"b"];5)"#, "null", true)? == r#"{"a":[{"b":5}]}"#
        );
        assert!(run_filter("null | setpath([0];9)", "null", true)? == "[9]");
        assert!(run_filter("[1,2] | setpath([-1];9)", "null", true)? == "[1,9]");
        assert!(
            run_filter(
                r#"{"a":{"b":1,"c":2}} | delpaths([["a","b"]])"#,
                "null",
                true
            )? == r#"{"a":{"c":2}}"#
        );
        assert!(run_filter("[[1,2,3],[4,5]] | delpaths([[0],[1,0]])", "null", true)? == "[[5]]");
        assert!(run_filter("[1,2,3] | delpaths([[0],[2]])", "null", true)? == "[2]");
        assert!(run_filter(r#"{"a":1} | delpaths(empty)"#, "null", true)? == "");
        assert!(run_filter(r#"{"a":1} | setpath(empty;9)"#, "null", true)? == "");
        Ok(())
    })
}

#[test]
fn paths_and_leaf_paths_list_every_non_root_path_in_jq_s_preorder() {
    big(|| {
        assert!(
            run_filter(r#"[1,[2],{"a":3}] | [paths]"#, "null", true)?
                == r#"[[0],[1],[1,0],[2],[2,"a"]]"#
        );
        assert!(
            run_filter(r#"[1,[2],{"a":3}] | [paths(numbers)]"#, "null", true)?
                == r#"[[0],[1,0],[2,"a"]]"#
        );
        assert!(
            run_filter(r#"[1,[2],{"a":3}] | [leaf_paths]"#, "null", true)?
                == r#"[[0],[1,0],[2,"a"]]"#
        );
        assert!(run_filter("1 | [paths]", "null", true)? == "[]");
        Ok(())
    })
}

#[test]
fn skip_drops_its_count_and_refuses_a_negative_one() {
    big(|| {
        assert!(run_filter("[skip(2; 1,2,3)]", "null", true)? == "[3]");
        assert!(run_filter("[skip(0; 1,2,3)]", "null", true)? == "[1,2,3]");
        assert!(run_filter("[skip(5; 1,2)]", "null", true)? == "[]");
        assert!(refuses("skip(-1; 1,2)", "null"));
        Ok(())
    })
}

#[test]
fn builtins_uses_jq_1_8_name_arity_order_including_the_9_additions_and_omitting_pow10() {
    big(|| {
        assert!(
            run_filter(
                "builtins | [length, .[0], .[1], .[2], .[41], .[42], .[43], .[52], .[131], .[132], .[168], .[169], .[170], .[189], .[-1]]",
                "null",
                true
            )? == r#"[226,"have_literal_numbers/0","have_decnum/0","input_line_number/0","rtrim/0","ltrim/0","trim/0","toboolean/0","add/1","add/0","ltrimstr/1","rtrimstr/1","trimstr/1","skip/2","builtins/0"]"#
        );
        assert!(
            run_filter(
                r#"builtins as $b | all("add/1","have_decnum/0","have_literal_numbers/0","ltrim/0","rtrim/0","skip/2","toboolean/0","trim/0","trimstr/1"; . as $s | any($b[]; . == $s))"#,
                "null",
                true
            )? == "true"
        );
        assert!(
            run_filter(
                r#"builtins | any(. == "pow10/0" or . == "leaf_paths/0" or . == "recurse_down/0")"#,
                "null",
                true
            )? == "false"
        );
        assert!(fault_kind("pow10", "1") == Kind::Compile);
        assert!(fault_kind("add(1; 2)", "null") == Kind::Compile);
        assert!(fault_kind("trim(1)", r#""x""#) == Kind::Compile);
        assert!(fault_kind("trimstr", r#""x""#) == Kind::Compile);
        assert!(
            run_filter(
                r#"builtins | index("any/0") != null and index("any/1") != null and index("any/2") != null"#,
                "null",
                true
            )? == "true"
        );
        assert!(
            run_filter(
                r#"builtins | index("IN/2") != null and index("INDEX/1") != null and index("JOIN/4") != null"#,
                "null",
                true
            )? == "true"
        );
        assert!(
            run_filter(
                r#"builtins | index("flatten/0") != null and index("flatten/1") != null"#,
                "null",
                true
            )? == "true"
        );
        assert!(
            run_filter(
                r#"builtins | index("with_entries/1") != null and index("builtins/0") != null"#,
                "null",
                true
            )? == "true"
        );
        Ok(())
    })
}

#[test]
fn feature_flags_report_decnumber_and_literal_number_preservation_matching_jq_1_8() {
    big(|| {
        assert!(run_filter("[have_decnum, have_literal_numbers]", "null", true)? == "[true,true]");
        assert!(
            run_filter(
                r#"[1, "x", [], {} | [have_decnum, have_literal_numbers]]"#,
                "null",
                true
            )? == "[[true,true],[true,true],[true,true],[true,true]]"
        );
        assert!(
            run_filter(
                "if have_decnum and have_literal_numbers then [1.50, -12.50, (-1e309 | length), 9007199254740993 | tojson] else [] end",
                "null",
                true
            )? == r#"["1.50","-12.50","1E+309","9007199254740993"]"#
        );
        Ok(())
    })
}

#[test]
fn toboolean_parses_booleans_and_exact_true_false_strings_and_rejects_all_other_inputs() {
    big(|| {
        assert!(
            run_filter(
                r#"[true, false, "true", "false"] | map(toboolean)"#,
                "null",
                true
            )? == "[true,false,true,false]"
        );
        assert!(
            run_filter(
                r#"[null, 0, 1, "TRUE", "tru", "truee", "fals", "falsee", " true ", "true\u0000x", [], {}] | map(try toboolean catch .)"#,
                "null",
                true
            )? == r#"["null (null) cannot be parsed as a boolean","number (0) cannot be parsed as a boolean","number (1) cannot be parsed as a boolean","string (\"TRUE\") cannot be parsed as a boolean","string (\"tru\") cannot be parsed as a boolean","string (\"truee\") cannot be parsed as a boolean","string (\"fals\") cannot be parsed as a boolean","string (\"falsee\") cannot be parsed as a boolean","string (\" true \") cannot be parsed as a boolean","string (\"true\\u0000x\") cannot be parsed as a boolean","array ([]) cannot be parsed as a boolean","object ({}) cannot be parsed as a boolean"]"#
        );
        Ok(())
    })
}

#[test]
fn ltrimstr_rtrimstr_and_trimstr_enforce_string_typing_and_generator_laziness_like_jq_1_8() {
    big(|| {
        assert!(
            run_filter(
                r#"["fo", "foo", "barfoo", "foobarfoo", "foob"] | map(trimstr("foo"))"#,
                "null",
                true
            )? == r#"["fo","","bar","bar","b"]"#
        );
        assert!(
            run_filter(
                r#""abhelloab" | [ltrimstr("ab"), rtrimstr("ab"), trimstr("ab"), trimstr("a")]"#,
                "null",
                true
            )? == r#"["helloab","abhello","hello","bhelloab"]"#
        );
        assert!(
            run_filter(
                r#"[("aaa" | trimstr("aa")), ("aa" | trimstr("aa")), ("aba" | trimstr("ab")), ("abab" | trimstr("ab")), ("abc" | trimstr("")), ("abc" | rtrimstr("")), ("" | trimstr("a"))]"#,
                "null",
                true
            )? == r#"["a","","a","","abc","abc",""]"#
        );
        assert!(
            run_filter(
                r#""h\u00e9ll\u00f6" | [ltrimstr("h\u00e9"), rtrimstr("l\u00f6"), trimstr("h")]"#,
                "null",
                true
            )? == r#"["llö","hél","éllö"]"#
        );
        assert!(
            run_filter(
                r#"[["hi",1],[1,"hi"],["hi","hi"],[1,1]] | map(. as [$x, $y] | try ["ok", ($x | ltrimstr($y))] catch ["ko", .])"#,
                "null",
                true
            )? == r#"[["ko","startswith() requires string inputs"],["ko","startswith() requires string inputs"],["ok",""],["ko","startswith() requires string inputs"]]"#
        );
        assert!(
            run_filter(
                r#"[["hi",1],[1,"hi"],["hi","hi"],[1,1]] | map(. as [$x, $y] | try ["ok", ($x | rtrimstr($y))] catch ["ko", .])"#,
                "null",
                true
            )? == r#"[["ko","endswith() requires string inputs"],["ko","endswith() requires string inputs"],["ok",""],["ko","endswith() requires string inputs"]]"#
        );
        assert!(
            run_filter(
                r#"[["hi",1],[1,"hi"],["hi","hi"],[1,1]] | map(. as [$x, $y] | try ["ok", ($x | trimstr($y))] catch ["ko", .])"#,
                "null",
                true
            )? == r#"[["ko","startswith() requires string inputs"],["ko","startswith() requires string inputs"],["ok",""],["ko","startswith() requires string inputs"]]"#
        );
        assert!(
            run_filter(
                "[(1 | ltrimstr(empty)), (1 | rtrimstr(empty)), (1 | trimstr(empty))]",
                "null",
                true
            )? == "[]"
        );
        assert!(run_filter(r#"first("abca" | trimstr("a", 1/0))"#, "null", true)? == r#""bc""#);
        Ok(())
    })
}

#[test]
fn trim_ltrim_and_rtrim_strip_jq_1_8_unicode_white_space_and_fault_with_jq_s_message() {
    big(|| {
        let ws = r#"\u0009\u000a\u000b\u000c\u000d \u0085\u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000"#;
        let sample = &*format!("\"{}abc{}\"", ws, ws);
        assert!(
            run_filter("[trim, (ltrim | length), (rtrim | length)]", sample, true)?
                == r#"["abc",28,28]"#
        );
        assert!(
            run_filter(&*format!("\"{}\" | [trim, ltrim, rtrim]", ws), "null", true)?
                == r#"["","",""]"#
        );
        assert!(
            run_filter(
                r#""\u0008\u000e\u180e\u200b\u2060\ufeff" | [trim == ., ltrim == ., rtrim == .]"#,
                "null",
                true
            )? == "[true,true,true]"
        );
        assert!(
            run_filter(r#"" \u0000 " | [trim, ltrim, rtrim]"#, "null", true)?
                == r#"["\u0000","\u0000 "," \u0000"]"#
        );
        assert!(
            run_filter(
                "[null, 123, true, [], {}] | map([try trim catch ., try ltrim catch ., try rtrim catch .] | unique)",
                "null",
                true
            )? == r#"[["trim input must be a string"],["trim input must be a string"],["trim input must be a string"],["trim input must be a string"],["trim input must be a string"]]"#
        );
        Ok(())
    })
}

#[test]
fn add_1_folds_streamed_generators_in_place_across_all_jq_types_nan_stdin_inputs_breaks_and_errors()
{
    big(|| {
        assert!(run_filter("add(.[].a)", r#"[{"a":1},{"a":2},{"a":3}]"#, true)? == "6");
        assert!(run_filter("{x: 10, arr: [1, 2, 3]} | add(.x + .arr[])", "null", true)? == "36");
        assert!(
            run_filter(
                "[add(empty), add((null, null)), (add((null, 1.50, null)) | tojson), (add((9007199254740993, null)) | tojson), add((null, true, null))]",
                "null",
                true
            )? == r#"[null,null,"1.50","9007199254740993",true]"#
        );
        assert!(
            run_filter(
                "[(add(nan) | isnan), (add((null, nan)) | isnan), (add((1, nan)) | isnan), (add((nan, 1)) | isnan)]",
                "null",
                true
            )? == "[true,true,true,true]"
        );
        assert!(
            run_filter(
                r#"[(add(range(200) | "a") | length), (add(range(200) | [.]) | length), (add(range(200) | {("k\(.)"): .}) | length)]"#,
                "null",
                true
            )? == "[200,200,200]"
        );
        assert!(
            run_filter(
                "[add(limit(4; range(1000000000))), add(skip(2; limit(5; range(1000000000))))]",
                "null",
                true
            )? == "[6,9]"
        );
        {
            let (code, out, err) = cli_text("10\n20\n30\n", ["-c", "[., add(inputs)]"])?;
            assert!(code == 0 && out == "[10,50]\n" && err == "");
            let (ncode, nout, nerr) = cli_text("1\n2\n3\n", ["-n", "-c", "add(inputs)"])?;
            assert!(ncode == 0 && nout == "6\n" && nerr == "");
        }
        assert!(
            run_filter(
                r#"[try add((1, "bad", (1/0))) catch ., try add((true, false)) catch .]"#,
                "null",
                true
            )? == r#"["number (1) and string (\"bad\") cannot be added","boolean (true) and boolean (false) cannot be added"]"#
        );
        assert!(
            run_filter(
                "[[label $out | add((1, 2, break $out))], [add(label $out | (1, 2, break $out))]]",
                "null",
                true
            )? == "[[],[3]]"
        );
        Ok(())
    })
}

#[test]
fn skip_2_matches_jq_1_8_on_non_numbers_nan_negative_tiny_literals_fractions_and_lazy_counts() {
    big(|| {
        assert!(
            run_filter(
                "[[skip(0.5; 1,2,3)], [skip(1.5; 1,2,3)], [skip(-0.0; 1,2,3)], [skip(1e-400; 1,2)], [skip(infinite; 1,2)], [skip((1,2); 10,20,30)]]",
                "null",
                true
            )? == "[[1,2,3],[2,3],[1,2,3],[1,2],[],[20,30,30]]"
        );
        assert!(run_filter("first(skip((1, 1/0); (10, 20)))", "null", true)? == "20");
        assert!(
            run_filter(
                r#"[skip("a"; empty), skip([]; empty), skip({}; empty)]"#,
                "null",
                true
            )? == "[]"
        );
        assert!(
            run_filter(
                "[-1, -0.5, -1e-400, -infinite, nan, null, false, true] | map(try [skip(.; 1,2)] catch .) | unique",
                "null",
                true
            )? == r#"["skip doesn't support negative count"]"#
        );
        assert!(
            run_filter("try [skip(.; 1,2)] catch .", "-1e-400", true)?
                == r#""skip doesn't support negative count""#
        );
        assert!(run_filter("[skip(.; 1,2)]", "1e-400", true)? == "[1,2]");
        assert!(
            run_filter(
                r#"["a", [], {}] | map(try [skip(.; 1)] catch .)"#,
                "null",
                true
            )? == r#"["string (\"a\") and number (1) cannot be subtracted","array ([]) and number (1) cannot be subtracted","object ({}) and number (1) cannot be subtracted"]"#
        );
        Ok(())
    })
}

#[test]
fn special_numbers_and_predicates_match_jq_s_bytes_and_non_number_answers() {
    big(|| {
        assert!(run_filter("nan", "null", true)? == "null");
        assert!(run_filter("infinite", "null", true)? == "1.7976931348623157e+308");
        assert!(run_filter("nan | isnan", "null", true)? == "true");
        assert!(
            run_filter(r#"[nan,1,"x",null] | map(isnan)"#, "null", true)?
                == "[true,false,false,false]"
        );
        assert!(
            run_filter(r#"[infinite,1,"x"] | map(isinfinite)"#, "null", true)?
                == "[true,false,false]"
        );
        assert!(
            run_filter(r#"[infinite,1,"x",nan] | map(isfinite)"#, "null", true)?
                == "[false,true,false,true]"
        );
        assert!(
            run_filter(
                r#"[0,1,1e-310,infinite,nan,"x"] | map(isnormal)"#,
                "null",
                true
            )? == "[false,true,false,false,false,false]"
        );
        Ok(())
    })
}

#[test]
fn the_float_family_computes_jq_s_exact_doubles() {
    big(|| {
        assert!(run_filter("[-3.7,-0.5,2] | map(abs)", "null", true)? == "[3.7,0.5,2]");
        assert!(run_filter("[-3.7,-0.5,2] | map(fabs)", "null", true)? == "[3.7,0.5,2]");
        assert!(run_filter("[-3.7,-0.5,0.9,2] | map(trunc)", "null", true)? == "[-3,-0,0,2]");
        assert!(run_filter("[0,4,9] | map(sqrt)", "null", true)? == "[0,2,3]");
        assert!(run_filter("[8,27,64] | map(cbrt)", "null", true)? == "[2,3.0000000000000004,4]");
        assert!(run_filter("pow(2;10), pow(9;0.5)", "null", true)? == "1024\n3");
        assert!(run_filter("(1 | log), (8 | log2), (100 | log10)", "null", true)? == "0\n3\n2");
        assert!(run_filter("(0 | exp), (3 | exp2)", "null", true)? == "1\n8");
        assert!(run_filter("atan2(1;1)", "null", true)? == "0.7853981633974483");
        assert!(run_filter("hypot(3;4)", "null", true)? == "5");
        assert!(run_filter("fmax(1;2), fmin(1;2)", "null", true)? == "2\n1");
        assert!(run_filter("fmod(7;3), fmod(-7;3), fmod(1;0)", "null", true)? == "1\n-1\nnull");
        assert!(refuses(r#""x" | fabs"#, "null"));
        Ok(())
    })
}

#[test]
fn gmtime_mktime_and_strftime_write_jq_s_utc_fields_and_format_bytes() {
    big(|| {
        assert!(run_filter("0 | gmtime", "null", true)? == "[1970,0,1,0,0,0,4,0]");
        assert!(run_filter("1.9 | gmtime", "null", true)? == "[1970,0,1,0,0,1.9,4,0]");
        assert!(run_filter("(-1.5) | gmtime", "null", true)? == "[1969,11,31,23,59,59.5,3,364]");
        assert!(run_filter("[1970,0,1,0,0,0,4,0] | mktime", "null", true)? == "0");
        assert!(run_filter("[2023,12,1,0,0,0,0,0] | mktime", "null", true)? == "1704067200");
        assert!(
            run_filter(r#"0 | strftime("%Y-%m-%dT%H:%M:%SZ")"#, "null", true)?
                == r#""1970-01-01T00:00:00Z""#
        );
        assert!(
            run_filter(
                r#"0 | strftime("%a %A %b %B %j %e %p %I %s %Z %z %%")"#,
                "null",
                true
            )? == r#""Thu Thursday Jan January 001  1 AM 12 0 UTC +0000 %""#
        );
        assert!(
            run_filter(r#"[1970,1,15,0,0,0,0,0] | strftime("%F %T")"#, "null", true)?
                == r#""1970-02-15 00:00:00""#
        );
        assert!(
            run_filter("(0 | todate), (0 | todateiso8601)", "null", true)?
                == "\"1970-01-01T00:00:00Z\"\n\"1970-01-01T00:00:00Z\""
        );
        assert!(run_filter(r#""1970-01-01T00:00:00Z" | fromdate"#, "null", true)? == "0");
        assert!(run_filter("now | type", "null", true)? == r#""number""#);
        Ok(())
    })
}

#[test]
fn civil_from_days_and_days_from_civil_match_std_time_bounds_and_i64_extremes() {
    big(|| {
        assert!(civil(CIVIL_MIN_DAY) == (-2147483648, 1, 1));
        assert!(civil(CIVIL_MIN_DAY - 1) == (-2147483649, 12, 31));
        assert!(civil(CIVIL_MAX_DAY) == (2147483647, 12, 31));
        assert!(civil(CIVIL_MAX_DAY + 1) == (2147483648, 1, 1));
        assert!(civil(i64::MIN) == (-25252734927764585, 6, 7));
        assert!(civil(i64::MAX) == (25252734927768524, 7, 27));
        assert!(days(-2147483649, 12, 31) == CIVIL_MIN_DAY - 1);
        assert!(days(2147483648, 1, 1) == CIVIL_MAX_DAY + 1);
        assert!(days(0, 1, 1) == -719528);
        assert!(days(-1, 12, 31) == -719529);
        assert!(days(2024, 2, 29) - days(2024, 2, 28) == 1);
        assert!(run_filter("-62135596800 | todate", "null", true)? == r#""0001-01-01T00:00:00Z""#);
        assert!(run_filter("253402300799 | todate", "null", true)? == r#""9999-12-31T23:59:59Z""#);
        assert!(refuses("todate", "-62135596801"));
        assert!(refuses("todate", "253402300800"));
        Ok(())
    })
}

#[test]
fn diagnostics_pass_their_input_through_while_halt_carries_its_status() {
    big(|| {
        assert!(run_filter("1 | debug", "null", true)? == "1");
        assert!(run_filter("5 | debug(. + 1)", "null", true)? == "5");
        assert!(run_filter(r#""hi" | stderr"#, "null", true)? == r#""hi""#);
        assert!(fault_kind("halt", "null") == Kind::Halt);
        assert!(halt_status("halt", "null") == 0);
        assert!(fault_kind(r#""boom" | halt_error(7)"#, "null") == Kind::Halt);
        assert!(halt_status(r#""boom" | halt_error(7)"#, "null") == 7);
        assert!(halt_status("null | halt_error", "null") == 5);
        Ok(())
    })
}

#[test]
fn with_entries_maps_every_entry_before_checking_the_same_keys_as_from_entries() {
    big(|| {
        let row = r#"{"a":1,"b":2}"#;
        assert!(
            run_filter("try with_entries(null) catch .", row, true)?
                == r#""Cannot use null (null) as object key""#
        );
        assert!(
            run_filter("try with_entries(1) catch .", row, true)?
                == r#""Cannot index number with string (\"key\")""#
        );
        assert!(
            run_filter("try with_entries({key:2}) catch .", row, true)?
                == r#""Cannot use number (2) as object key""#
        );
        let late = r#"try with_entries(if .key == "a" then 0 else error("second") end) catch ."#;
        assert!(run_filter(late, row, true)? == r#""second""#);
        Ok(())
    })
}

#[test]
fn stream_and_count_helpers_drain_deeply_nested_buffers_iteratively_on_return_and_fault() {
    big(|| {
        let deep = &*format!("{}1{}", repeat("[", 128), repeat("]", 128));
        assert!(run_filter("isempty(.) | .", deep, true)? == "false");
        assert!(run_filter("isempty(empty) | .", deep, true)? == "true");
        assert!(run_filter("[isempty(.)]", deep, true)? == "[false]");
        assert!(run_filter("[isempty(empty)]", deep, true)? == "[true]");
        assert!(run_filter("first(.) | length", deep, true)? == "1");
        assert!(run_filter("[first(.)] | .[0] | length", deep, true)? == "1");
        assert!(run_filter("[first(empty)]", deep, true)? == "[]");
        assert!(run_filter("[limit(.; empty)]", deep, true)? == "[]");
        assert!(run_filter("[nth(.; empty)]", deep, true)? == "[]");
        assert!(run_filter("try error(.) catch . | length", deep, true)? == "1");
        assert!(run_filter("[error(empty)]", deep, true)? == "[]");
        assert!(refuses("limit(.; 1)", deep));
        assert!(refuses("nth(.; 1)", deep));
        assert!(refuses("[[1]] | combinations(.)", deep));
        assert!(refuses(r#"[[1]] | combinations(1, error("stop"))"#, "null"));
        Ok(())
    })
}
