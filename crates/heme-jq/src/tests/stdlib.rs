//! `apps/bjq/stdlib_tests.blood`.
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
use crate::tests_read_origin::*;
#[allow(unused_imports)]
use crate::tests_scalar_eval::*;
#[allow(unused_imports)]
use crate::tests_strptime::*;
#[allow(unused_imports)]
use crate::tests_test_support::*;
use crate::*;

/// The jq 1.7.1 builtins issue #254 adds, asked exactly the way jq asks: every expected byte is
/// what jq 1.7.1 printed for the same input and filter (the lane host's jq for the older names,
/// and jq's own `builtin.jq` definitions for `skip`/`trim`, which 1.7.1 does not spell).
///
/// [[run_filter]] and [[refuses]] are the shared helpers in `apps/bjq/test_support_tests.blood`.
/// The exit status a halt/halt_error filter leaves.
pub(crate) fn halt_status(filter: &str, input: &str) -> u8 {
    match 'try_1: {
        let _ = match run_filter(filter, input, true) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(0)
    } {
        Ok(v) => v,
        Err(f) => f.code(),
    }
}

#[test]
fn any_all_every_arity_object_iteration_and_a_neutral_empty_condition() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("[false,null,true] | any", "null", true)?,
            "true"
        );
        assert_eq!(&*run_filter("[1,2,3] | any(. > 2)", "null", true)?, "true");
        assert_eq!(
            &*run_filter("[1,2,3] | any(.[]; . > 2)", "null", true)?,
            "true"
        );
        assert_eq!(&*run_filter("[true,1] | all", "null", true)?, "true");
        assert_eq!(&*run_filter("[1,2,3] | all(. > 0)", "null", true)?, "true");
        assert_eq!(
            &*run_filter("[1,2,3] | all(.[]; . > 0)", "null", true)?,
            "true"
        );
        assert_eq!(
            &*run_filter("{\"a\":false,\"b\":true} | any, all", "null", true)?,
            "true\nfalse"
        );
        // jq's `isempty(g|cond and empty)` makes a condition that emits nothing neutral.
        assert_eq!(
            &*run_filter("[1,2,3] | all(.[]; empty)", "null", true)?,
            "true"
        );
        assert_eq!(
            &*run_filter("[1,2,3] | any(.[]; empty)", "null", true)?,
            "false"
        );
        assert_eq!(&*run_filter("[] | any, all", "null", true)?, "false\ntrue");
        assert!(refuses("5 | any", "null"));
        assert!(refuses("null | any", "null"));
        Ok(())
    });
}

#[test]
fn flatten_unbounded_depth_limited_zero_depth_and_object_inputs() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("[1,[2,[3]],4] | flatten", "null", true)?,
            "[1,2,3,4]"
        );
        assert_eq!(
            &*run_filter("[1,[2,[3]],4] | flatten(1)", "null", true)?,
            "[1,2,[3],4]"
        );
        assert_eq!(
            &*run_filter("[[1,[2]]] | flatten(0)", "null", true)?,
            "[[1,[2]]]"
        );
        assert_eq!(
            &*run_filter("[1,[2,[3]]] | flatten(10)", "null", true)?,
            "[1,2,3]"
        );
        assert_eq!(
            &*run_filter("{\"a\":1,\"b\":[2]} | flatten", "null", true)?,
            "[1,2]"
        );
        assert!(refuses("[[1]] | flatten(-1)", "null"));
        assert!(refuses("\"abc\" | flatten", "null"));
        Ok(())
    });
}

#[test]
fn with_entries_identity_key_rewrite_entry_stream_and_empty() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("{\"a\":1} | with_entries(.)", "null", true)?,
            "{\"a\":1}"
        );
        assert_eq!(
            &*run_filter(
                "{\"a\":1,\"b\":2} | with_entries(if .key == \"a\" then .key = \"z\" else empty end)",
                "null",
                true
            )?,
            "{\"z\":1}"
        );
        assert_eq!(
            &*run_filter(
                "{\"a\":1,\"b\":2} | with_entries(.key |= . + \"!\")",
                "null",
                true
            )?,
            "{\"a!\":1,\"b!\":2}"
        );
        assert_eq!(
            &*run_filter("{\"a\":1} | with_entries(empty)", "null", true)?,
            "{}"
        );
        Ok(())
    });
}

#[test]
fn type_selectors_answer_select_type_with_jq_s_empty_stream() {
    rt::testing::check(|| {
        let input: Str = Str::lit("[null,true,1,\"s\",[],{}]");
        assert_eq!(&*run_filter("map(arrays)", &input, true)?, "[[]]");
        assert_eq!(&*run_filter("map(objects)", &input, true)?, "[{}]");
        assert_eq!(&*run_filter("map(iterables)", &input, true)?, "[[],{}]");
        assert_eq!(&*run_filter("map(booleans)", &input, true)?, "[true]");
        assert_eq!(&*run_filter("map(numbers)", &input, true)?, "[1]");
        assert_eq!(&*run_filter("map(strings)", &input, true)?, "[\"s\"]");
        assert_eq!(&*run_filter("map(nulls)", &input, true)?, "[null]");
        assert_eq!(
            &*run_filter("map(scalars)", &input, true)?,
            "[null,true,1,\"s\"]"
        );
        // `normals` skips 0, NaN and infinity; `finites` includes NaN (jq's own definition).
        assert_eq!(
            &*run_filter("[0,1,1.5,nan,infinite,\"x\"] | map(normals)", "null", true)?,
            "[1,1.5]"
        );
        assert_eq!(
            &*run_filter("[0,1,1.5,nan,infinite,\"x\"] | map(finites)", "null", true)?,
            "[0,1,1.5,null]"
        );
        Ok(())
    });
}

#[test]
fn in_index_and_join_match_jq_s_sql_ish_byte_shapes() {
    rt::testing::check(|| {
        assert_eq!(&*run_filter("2 | IN(1,2,3)", "null", true)?, "true");
        assert_eq!(&*run_filter("2 | IN(empty)", "null", true)?, "false");
        assert_eq!(&*run_filter("[1,2] | IN(.[]; 2)", "null", true)?, "true");
        assert_eq!(
            &*run_filter("[\"a\",\"b\"] | INDEX(.)", "null", true)?,
            "{\"a\":\"a\",\"b\":\"b\"}"
        );
        assert_eq!(
            &*run_filter(
                "[{\"id\":\"a\",\"v\":1},{\"id\":\"b\",\"v\":2}] | INDEX(.[]; .id)",
                "null",
                true
            )?,
            "{\"a\":{\"id\":\"a\",\"v\":1},\"b\":{\"id\":\"b\",\"v\":2}}"
        );
        assert_eq!(
            &*run_filter(
                "({\"1\":{\"x\":9}}) as $i | [{\"id\":\"1\"},{\"id\":\"2\"}] | JOIN($i; .id)",
                "null",
                true
            )?,
            "[[{\"id\":\"1\"},{\"x\":9}],[{\"id\":\"2\"},null]]"
        );
        assert_eq!(
            &*run_filter(
                "({\"1\":{\"x\":9}}) as $i | [{\"id\":\"1\"},{\"id\":\"2\"}] | JOIN($i; .[]; .id)",
                "null",
                true
            )?,
            "[{\"id\":\"1\"},{\"x\":9}]\n[{\"id\":\"2\"},null]"
        );
        assert_eq!(
            &*run_filter(
                "({\"1\":{\"x\":9}}) as $i | [{\"id\":\"1\"},{\"id\":\"2\"}] | JOIN($i; .[]; .id; .[0] + .[1])",
                "null",
                true
            )?,
            "{\"id\":\"1\",\"x\":9}\n{\"id\":\"2\"}"
        );
        Ok(())
    });
}

#[test]
fn pick_keeps_only_the_named_paths_including_a_missing_member_as_null() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter(
                "{\"a\":1,\"b\":{\"c\":2,\"d\":3}} | pick(.a,.b.c)",
                "null",
                true
            )?,
            "{\"a\":1,\"b\":{\"c\":2}}"
        );
        assert_eq!(
            &*run_filter("{\"a\":1} | pick(.b)", "null", true)?,
            "{\"b\":null}"
        );
        assert_eq!(&*run_filter("[1,2] | pick(.[])", "null", true)?, "[1,2]");
        assert_eq!(
            &*run_filter("{\"a\":1} | pick(.)", "null", true)?,
            "{\"a\":1}"
        );
        Ok(())
    });
}

#[test]
fn recurse_and_recurse_down_walk_preorder_and_a_limit_stops_the_generator() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("{\"a\":[1,2]} | [recurse]", "null", true)?,
            "[{\"a\":[1,2]},[1,2],1,2]"
        );
        assert_eq!(&*run_filter("5 | [recurse]", "null", true)?, "[5]");
        assert_eq!(
            &*run_filter("1 | [recurse(. + 1; . < 4)]", "null", true)?,
            "[1,2,3]"
        );
        assert_eq!(
            &*run_filter("{\"a\":[1,2]} | [recurse_down]", "null", true)?,
            "[{\"a\":[1,2]},[1,2],1,2]"
        );
        assert_eq!(
            &*run_filter("1 | first(recurse(. + 1))", "null", true)?,
            "1"
        );
        assert_eq!(
            &*run_filter("[limit(3; recurse(. + [0]))]", "null", true)?,
            "[null,[0],[0,0]]"
        );
        Ok(())
    });
}

#[test]
fn plain_recurse_and_exceed_max_loop_steps_while_custom_recurse_stays_capped() {
    rt::testing::check(|| {
        let mut items: Vec<Value> = Vec::new();
        buf_reserve(&mut items, MAX_LOOP_STEPS);
        for _ in 0..MAX_LOOP_STEPS {
            items.push_grown(Value::Null);
        }
        let big = list_of(items);
        let mut all_out: Vec<Value> = Vec::new();
        let tree_count = {
            let _layer_3 = NoWriteStdio::provide();
            let _layer_4 = TestHost::provide();

            let vars: Vec<Var> = Vec::new();
            let mut ast = parse_query(Str::lit("."), vars)?;
            recurse_all_into(&mut ast, None, None, &big, &mut all_out)?;
            let mut sink = sink_buf(Vec::new());
            let conts: Vec<Cont> = Vec::new();
            recurse_tree_limited(&mut ast, &big, &conts, 0, None, &mut sink)?;
            sink.items.len() as u64
        };
        assert_eq!(all_out.len() as u64, MAX_LOOP_STEPS + 1);
        assert_eq!(tree_count, MAX_LOOP_STEPS + 1);
        assert_eq!(&*r2_msg("recurse(.)", "null"), "recurse ran too long");
        assert_eq!(
            &*r2_msg("first(recurse(.) | empty)", "null"),
            "recurse ran too long"
        );
        Ok(())
    });
}

#[test]
fn getpath_setpath_and_delpaths_agree_with_jq_s_path_arrays() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter(
                "{\"a\":[10,20]} | getpath([\"a\",1]), getpath([\"z\",0])",
                "null",
                true
            )?,
            "20\nnull"
        );
        assert_eq!(
            &*run_filter("{\"a\":1} | getpath([])", "null", true)?,
            "{\"a\":1}"
        );
        assert_eq!(&*run_filter("[1,2] | getpath([1.7])", "null", true)?, "2");
        assert!(refuses("{\"a\":1} | getpath([\"a\",\"b\"])", "null"));
        assert_eq!(
            &*run_filter("null | setpath([\"a\",0,\"b\"];5)", "null", true)?,
            "{\"a\":[{\"b\":5}]}"
        );
        assert_eq!(&*run_filter("null | setpath([0];9)", "null", true)?, "[9]");
        assert_eq!(
            &*run_filter("[1,2] | setpath([-1];9)", "null", true)?,
            "[1,9]"
        );
        assert_eq!(
            &*run_filter(
                "{\"a\":{\"b\":1,\"c\":2}} | delpaths([[\"a\",\"b\"]])",
                "null",
                true
            )?,
            "{\"a\":{\"c\":2}}"
        );
        assert_eq!(
            &*run_filter("[[1,2,3],[4,5]] | delpaths([[0],[1,0]])", "null", true)?,
            "[[5]]"
        );
        assert_eq!(
            &*run_filter("[1,2,3] | delpaths([[0],[2]])", "null", true)?,
            "[2]"
        );
        assert_eq!(
            &*run_filter("{\"a\":1} | delpaths(empty)", "null", true)?,
            ""
        );
        assert_eq!(
            &*run_filter("{\"a\":1} | setpath(empty;9)", "null", true)?,
            ""
        );
        Ok(())
    });
}

#[test]
fn paths_and_leaf_paths_list_every_non_root_path_in_jq_s_preorder() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("[1,[2],{\"a\":3}] | [paths]", "null", true)?,
            "[[0],[1],[1,0],[2],[2,\"a\"]]"
        );
        assert_eq!(
            &*run_filter("[1,[2],{\"a\":3}] | [paths(numbers)]", "null", true)?,
            "[[0],[1,0],[2,\"a\"]]"
        );
        assert_eq!(
            &*run_filter("[1,[2],{\"a\":3}] | [leaf_paths]", "null", true)?,
            "[[0],[1,0],[2,\"a\"]]"
        );
        assert_eq!(&*run_filter("1 | [paths]", "null", true)?, "[]");
        Ok(())
    });
}

#[test]
fn skip_drops_its_count_and_refuses_a_negative_one() {
    rt::testing::check(|| {
        assert_eq!(&*run_filter("[skip(2; 1,2,3)]", "null", true)?, "[3]");
        assert_eq!(&*run_filter("[skip(0; 1,2,3)]", "null", true)?, "[1,2,3]");
        assert_eq!(&*run_filter("[skip(5; 1,2)]", "null", true)?, "[]");
        assert!(refuses("skip(-1; 1,2)", "null"));
        Ok(())
    });
}

#[test]
fn builtins_uses_jq_1_8_name_arity_order_including_the_9_additions_and_omitting_pow10() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter(
                "builtins | [length, .[0], .[1], .[2], .[41], .[42], .[43], .[52], .[131], .[132], .[168], .[169], .[170], .[189], .[-1]]",
                "null",
                true
            )?,
            "[226,\"have_literal_numbers/0\",\"have_decnum/0\",\"input_line_number/0\",\"rtrim/0\",\"ltrim/0\",\"trim/0\",\"toboolean/0\",\"add/1\",\"add/0\",\"ltrimstr/1\",\"rtrimstr/1\",\"trimstr/1\",\"skip/2\",\"builtins/0\"]"
        );
        assert_eq!(
            &*run_filter(
                "builtins as $b | all(\"add/1\",\"have_decnum/0\",\"have_literal_numbers/0\",\"ltrim/0\",\"rtrim/0\",\"skip/2\",\"toboolean/0\",\"trim/0\",\"trimstr/1\"; . as $s | any($b[]; . == $s))",
                "null",
                true
            )?,
            "true"
        );
        assert_eq!(
            &*run_filter(
                "builtins | any(. == \"pow10/0\" or . == \"leaf_paths/0\" or . == \"recurse_down/0\")",
                "null",
                true
            )?,
            "false"
        );
        assert!(matches!(fault_kind("pow10", "1"), FaultKind::Compile(_)));
        assert!(matches!(
            fault_kind("add(1; 2)", "null"),
            FaultKind::Compile(_)
        ));
        assert!(matches!(
            fault_kind("trim(1)", "\"x\""),
            FaultKind::Compile(_)
        ));
        assert!(matches!(
            fault_kind("trimstr", "\"x\""),
            FaultKind::Compile(_)
        ));
        assert_eq!(
            &*run_filter(
                "builtins | index(\"any/0\") != null and index(\"any/1\") != null and index(\"any/2\") != null",
                "null",
                true
            )?,
            "true"
        );
        assert_eq!(
            &*run_filter(
                "builtins | index(\"IN/2\") != null and index(\"INDEX/1\") != null and index(\"JOIN/4\") != null",
                "null",
                true
            )?,
            "true"
        );
        assert_eq!(
            &*run_filter(
                "builtins | index(\"flatten/0\") != null and index(\"flatten/1\") != null",
                "null",
                true
            )?,
            "true"
        );
        assert_eq!(
            &*run_filter(
                "builtins | index(\"with_entries/1\") != null and index(\"builtins/0\") != null",
                "null",
                true
            )?,
            "true"
        );
        Ok(())
    });
}

#[test]
fn feature_flags_report_decnumber_and_literal_number_preservation_matching_jq_1_8() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("[have_decnum, have_literal_numbers]", "null", true)?,
            "[true,true]"
        );
        assert_eq!(
            &*run_filter(
                "[1, \"x\", [], {} | [have_decnum, have_literal_numbers]]",
                "null",
                true
            )?,
            "[[true,true],[true,true],[true,true],[true,true]]"
        );
        assert_eq!(
            &*run_filter(
                "if have_decnum and have_literal_numbers then [1.50, -12.50, (-1e309 | length), 9007199254740993 | tojson] else [] end",
                "null",
                true
            )?,
            "[\"1.50\",\"-12.50\",\"1E+309\",\"9007199254740993\"]"
        );
        Ok(())
    });
}

#[test]
fn toboolean_parses_booleans_and_exact_true_false_strings_and_rejects_all_other_inputs() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter(
                "[true, false, \"true\", \"false\"] | map(toboolean)",
                "null",
                true
            )?,
            "[true,false,true,false]"
        );
        assert_eq!(
            &*run_filter(
                "[null, 0, 1, \"TRUE\", \"tru\", \"truee\", \"fals\", \"falsee\", \" true \", \"true\\u0000x\", [], {}] | map(try toboolean catch .)",
                "null",
                true
            )?,
            "[\"null (null) cannot be parsed as a boolean\",\"number (0) cannot be parsed as a boolean\",\"number (1) cannot be parsed as a boolean\",\"string (\\\"TRUE\\\") cannot be parsed as a boolean\",\"string (\\\"tru\\\") cannot be parsed as a boolean\",\"string (\\\"truee\\\") cannot be parsed as a boolean\",\"string (\\\"fals\\\") cannot be parsed as a boolean\",\"string (\\\"falsee\\\") cannot be parsed as a boolean\",\"string (\\\" true \\\") cannot be parsed as a boolean\",\"string (\\\"true\\\\u0000x\\\") cannot be parsed as a boolean\",\"array ([]) cannot be parsed as a boolean\",\"object ({}) cannot be parsed as a boolean\"]"
        );
        Ok(())
    });
}

#[test]
fn ltrimstr_rtrimstr_and_trimstr_enforce_string_typing_and_generator_laziness_like_jq_1_8() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter(
                "[\"fo\", \"foo\", \"barfoo\", \"foobarfoo\", \"foob\"] | map(trimstr(\"foo\"))",
                "null",
                true
            )?,
            "[\"fo\",\"\",\"bar\",\"bar\",\"b\"]"
        );
        assert_eq!(
            &*run_filter(
                "\"abhelloab\" | [ltrimstr(\"ab\"), rtrimstr(\"ab\"), trimstr(\"ab\"), trimstr(\"a\")]",
                "null",
                true
            )?,
            "[\"helloab\",\"abhello\",\"hello\",\"bhelloab\"]"
        );
        assert_eq!(
            &*run_filter(
                "[(\"aaa\" | trimstr(\"aa\")), (\"aa\" | trimstr(\"aa\")), (\"aba\" | trimstr(\"ab\")), (\"abab\" | trimstr(\"ab\")), (\"abc\" | trimstr(\"\")), (\"abc\" | rtrimstr(\"\")), (\"\" | trimstr(\"a\"))]",
                "null",
                true
            )?,
            "[\"a\",\"\",\"a\",\"\",\"abc\",\"abc\",\"\"]"
        );
        assert_eq!(
            &*run_filter(
                "\"h\\u00e9ll\\u00f6\" | [ltrimstr(\"h\\u00e9\"), rtrimstr(\"l\\u00f6\"), trimstr(\"h\")]",
                "null",
                true
            )?,
            "[\"ll\u{f6}\",\"h\u{e9}l\",\"\u{e9}ll\u{f6}\"]"
        );
        assert_eq!(
            &*run_filter(
                "[[\"hi\",1],[1,\"hi\"],[\"hi\",\"hi\"],[1,1]] | map(. as [$x, $y] | try [\"ok\", ($x | ltrimstr($y))] catch [\"ko\", .])",
                "null",
                true
            )?,
            "[[\"ko\",\"startswith() requires string inputs\"],[\"ko\",\"startswith() requires string inputs\"],[\"ok\",\"\"],[\"ko\",\"startswith() requires string inputs\"]]"
        );
        assert_eq!(
            &*run_filter(
                "[[\"hi\",1],[1,\"hi\"],[\"hi\",\"hi\"],[1,1]] | map(. as [$x, $y] | try [\"ok\", ($x | rtrimstr($y))] catch [\"ko\", .])",
                "null",
                true
            )?,
            "[[\"ko\",\"endswith() requires string inputs\"],[\"ko\",\"endswith() requires string inputs\"],[\"ok\",\"\"],[\"ko\",\"endswith() requires string inputs\"]]"
        );
        assert_eq!(
            &*run_filter(
                "[[\"hi\",1],[1,\"hi\"],[\"hi\",\"hi\"],[1,1]] | map(. as [$x, $y] | try [\"ok\", ($x | trimstr($y))] catch [\"ko\", .])",
                "null",
                true
            )?,
            "[[\"ko\",\"startswith() requires string inputs\"],[\"ko\",\"startswith() requires string inputs\"],[\"ok\",\"\"],[\"ko\",\"startswith() requires string inputs\"]]"
        );
        assert_eq!(
            &*run_filter(
                "[(1 | ltrimstr(empty)), (1 | rtrimstr(empty)), (1 | trimstr(empty))]",
                "null",
                true
            )?,
            "[]"
        );
        assert_eq!(
            &*run_filter("first(\"abca\" | trimstr(\"a\", 1/0))", "null", true)?,
            "\"bc\""
        );
        Ok(())
    });
}

#[test]
fn trim_ltrim_and_rtrim_strip_jq_1_8_unicode_white_space_and_fault_with_jq_s_message() {
    rt::testing::check(|| {
        let ws = "\\u0009\\u000a\\u000b\\u000c\\u000d \\u0085\\u00a0\\u1680\\u2000\\u2001\\u2002\\u2003\\u2004\\u2005\\u2006\\u2007\\u2008\\u2009\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000";
        let sample = rt::text(&[&"\"", &ws, &"abc", &ws, &"\""]);
        assert_eq!(
            &*run_filter("[trim, (ltrim | length), (rtrim | length)]", &sample, true)?,
            "[\"abc\",28,28]"
        );
        assert_eq!(
            &*run_filter(
                &rt::text(&[&"\"", &ws, &"\" | [trim, ltrim, rtrim]"]),
                "null",
                true
            )?,
            "[\"\",\"\",\"\"]"
        );
        assert_eq!(
            &*run_filter(
                "\"\\u0008\\u000e\\u180e\\u200b\\u2060\\ufeff\" | [trim == ., ltrim == ., rtrim == .]",
                "null",
                true
            )?,
            "[true,true,true]"
        );
        assert_eq!(
            &*run_filter("\" \\u0000 \" | [trim, ltrim, rtrim]", "null", true)?,
            "[\"\\u0000\",\"\\u0000 \",\" \\u0000\"]"
        );
        assert_eq!(
            &*run_filter(
                "[null, 123, true, [], {}] | map([try trim catch ., try ltrim catch ., try rtrim catch .] | unique)",
                "null",
                true
            )?,
            "[[\"trim input must be a string\"],[\"trim input must be a string\"],[\"trim input must be a string\"],[\"trim input must be a string\"],[\"trim input must be a string\"]]"
        );
        Ok(())
    });
}

#[test]
fn add_1_folds_streamed_generators_in_place_across_all_jq_types_nan_stdin_inputs_breaks_and_errors()
{
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("add(.[].a)", "[{\"a\":1},{\"a\":2},{\"a\":3}]", true)?,
            "6"
        );
        assert_eq!(
            &*run_filter("{x: 10, arr: [1, 2, 3]} | add(.x + .arr[])", "null", true)?,
            "36"
        );
        assert_eq!(
            &*run_filter(
                "[add(empty), add((null, null)), (add((null, 1.50, null)) | tojson), (add((9007199254740993, null)) | tojson), add((null, true, null))]",
                "null",
                true
            )?,
            "[null,null,\"1.50\",\"9007199254740993\",true]"
        );
        assert_eq!(
            &*run_filter(
                "[(add(nan) | isnan), (add((null, nan)) | isnan), (add((1, nan)) | isnan), (add((nan, 1)) | isnan)]",
                "null",
                true
            )?,
            "[true,true,true,true]"
        );
        assert_eq!(
            &*run_filter(
                "[(add(range(200) | \"a\") | length), (add(range(200) | [.]) | length), (add(range(200) | {(\"k\\(.)\"): .}) | length)]",
                "null",
                true
            )?,
            "[200,200,200]"
        );
        assert_eq!(
            &*run_filter(
                "[add(limit(4; range(1000000000))), add(skip(2; limit(5; range(1000000000))))]",
                "null",
                true
            )?,
            "[6,9]"
        );
        {
            let _layer_5 = rt::sys::MemFs::provide();
            let _layer_6 = rt::sys::stdio::Capture::provide();
            let _layer_7 = StdioTestHost::provide();

            let (code, out, err) = cli_stdio_text(
                "10\n20\n30\n",
                &[Str::lit("-c"), Str::lit("[., add(inputs)]")],
            )?;
            assert!(code == 0 && out == "[10,50]\n" && err == "");
            let (ncode, nout, nerr) = cli_stdio_text(
                "1\n2\n3\n",
                &[Str::lit("-n"), Str::lit("-c"), Str::lit("add(inputs)")],
            )?;
            assert!(ncode == 0 && nout == "6\n" && nerr == "");
        }
        assert_eq!(
            &*run_filter(
                "[try add((1, \"bad\", (1/0))) catch ., try add((true, false)) catch .]",
                "null",
                true
            )?,
            "[\"number (1) and string (\\\"bad\\\") cannot be added\",\"boolean (true) and boolean (false) cannot be added\"]"
        );
        assert_eq!(
            &*run_filter(
                "[[label $out | add((1, 2, break $out))], [add(label $out | (1, 2, break $out))]]",
                "null",
                true
            )?,
            "[[],[3]]"
        );
        Ok(())
    });
}

#[test]
fn skip_2_matches_jq_1_8_on_non_numbers_nan_negative_tiny_literals_fractions_and_lazy_counts() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter(
                "[[skip(0.5; 1,2,3)], [skip(1.5; 1,2,3)], [skip(-0.0; 1,2,3)], [skip(1e-400; 1,2)], [skip(infinite; 1,2)], [skip((1,2); 10,20,30)]]",
                "null",
                true
            )?,
            "[[1,2,3],[2,3],[1,2,3],[1,2],[],[20,30,30]]"
        );
        assert_eq!(
            &*run_filter("first(skip((1, 1/0); (10, 20)))", "null", true)?,
            "20"
        );
        assert_eq!(
            &*run_filter(
                "[skip(\"a\"; empty), skip([]; empty), skip({}; empty)]",
                "null",
                true
            )?,
            "[]"
        );
        assert_eq!(
            &*run_filter(
                "[-1, -0.5, -1e-400, -infinite, nan, null, false, true] | map(try [skip(.; 1,2)] catch .) | unique",
                "null",
                true
            )?,
            "[\"skip doesn't support negative count\"]"
        );
        assert_eq!(
            &*run_filter("try [skip(.; 1,2)] catch .", "-1e-400", true)?,
            "\"skip doesn't support negative count\""
        );
        assert_eq!(&*run_filter("[skip(.; 1,2)]", "1e-400", true)?, "[1,2]");
        assert_eq!(
            &*run_filter(
                "[\"a\", [], {}] | map(try [skip(.; 1)] catch .)",
                "null",
                true
            )?,
            "[\"string (\\\"a\\\") and number (1) cannot be subtracted\",\"array ([]) and number (1) cannot be subtracted\",\"object ({}) and number (1) cannot be subtracted\"]"
        );
        Ok(())
    });
}

#[test]
fn special_numbers_and_predicates_match_jq_s_bytes_and_non_number_answers() {
    rt::testing::check(|| {
        assert_eq!(&*run_filter("nan", "null", true)?, "null");
        assert_eq!(
            &*run_filter("infinite", "null", true)?,
            "1.7976931348623157e+308"
        );
        assert_eq!(&*run_filter("nan | isnan", "null", true)?, "true");
        assert_eq!(
            &*run_filter("[nan,1,\"x\",null] | map(isnan)", "null", true)?,
            "[true,false,false,false]"
        );
        assert_eq!(
            &*run_filter("[infinite,1,\"x\"] | map(isinfinite)", "null", true)?,
            "[true,false,false]"
        );
        assert_eq!(
            &*run_filter("[infinite,1,\"x\",nan] | map(isfinite)", "null", true)?,
            "[false,true,false,true]"
        );
        assert_eq!(
            &*run_filter(
                "[0,1,1e-310,infinite,nan,\"x\"] | map(isnormal)",
                "null",
                true
            )?,
            "[false,true,false,false,false,false]"
        );
        Ok(())
    });
}

#[test]
fn the_float_family_computes_jq_s_exact_doubles() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("[-3.7,-0.5,2] | map(abs)", "null", true)?,
            "[3.7,0.5,2]"
        );
        assert_eq!(
            &*run_filter("[-3.7,-0.5,2] | map(fabs)", "null", true)?,
            "[3.7,0.5,2]"
        );
        assert_eq!(
            &*run_filter("[-3.7,-0.5,0.9,2] | map(trunc)", "null", true)?,
            "[-3,-0,0,2]"
        );
        assert_eq!(
            &*run_filter("[0,4,9] | map(sqrt)", "null", true)?,
            "[0,2,3]"
        );
        assert_eq!(
            &*run_filter("[8,27,64] | map(cbrt)", "null", true)?,
            "[2,3,4]"
        );
        assert_eq!(
            &*run_filter("pow(2;10), pow(9;0.5)", "null", true)?,
            "1024\n3"
        );
        assert_eq!(
            &*run_filter("(1 | log), (8 | log2), (100 | log10)", "null", true)?,
            "0\n3\n2"
        );
        assert_eq!(&*run_filter("(0 | exp), (3 | exp2)", "null", true)?, "1\n8");
        assert_eq!(
            &*run_filter("atan2(1;1)", "null", true)?,
            "0.7853981633974483"
        );
        assert_eq!(&*run_filter("hypot(3;4)", "null", true)?, "5");
        assert_eq!(&*run_filter("fmax(1;2), fmin(1;2)", "null", true)?, "2\n1");
        assert_eq!(
            &*run_filter("fmod(7;3), fmod(-7;3), fmod(1;0)", "null", true)?,
            "1\n-1\nnull"
        );
        assert!(refuses("\"x\" | fabs", "null"));
        Ok(())
    });
}

#[test]
fn cbrt_handles_exact_cubes_signed_zeros_nan_infinities_subnormals_and_dbl_max() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("[0,1,125,1000,1000000000] | map(cbrt)", "null", true)?,
            "[0,1,5,10,1000]"
        );
        assert_eq!(
            &*run_filter(
                "[-1,-8,-27,-64,-125,-1000,-1000000000] | map(cbrt)",
                "null",
                true
            )?,
            "[-1,-2,-3,-4,-5,-10,-1000]"
        );
        assert_eq!(&*run_filter("map(cbrt)", "[0,-0]", true)?, "[0,-0]");
        assert_eq!(
            &*run_filter("[0, (-0.5 | trunc)] | map(cbrt)", "null", true)?,
            "[0,-0]"
        );
        assert_eq!(&*run_filter("nan | cbrt", "null", true)?, "null");
        assert_eq!(&*run_filter("nan | cbrt | isnan", "null", true)?, "true");
        assert_eq!(
            &*run_filter("infinite | cbrt | isinfinite", "null", true)?,
            "true"
        );
        assert_eq!(
            &*run_filter("(-infinite) | cbrt | isinfinite", "null", true)?,
            "true"
        );
        assert_eq!(
            &*run_filter("infinite | cbrt", "null", true)?,
            "1.7976931348623157e+308"
        );
        assert_eq!(
            &*run_filter("(-infinite) | cbrt", "null", true)?,
            "-1.7976931348623157e+308"
        );
        assert_eq!(
            &*run_filter("5e-324 | cbrt", "null", true)?,
            "1.7031839360032603e-108"
        );
        assert_eq!(
            &*run_filter("(-5e-324) | cbrt", "null", true)?,
            "-1.7031839360032603e-108"
        );
        assert_eq!(
            &*run_filter("2.225073858507201e-308 | cbrt", "null", true)?,
            "2.812644285236262e-103"
        );
        assert_eq!(
            &*run_filter("1.7976931348623157e+308 | cbrt", "null", true)?,
            "5.643803094122362e+102"
        );
        assert_eq!(
            &*run_filter("(-1.7976931348623157e+308) | cbrt", "null", true)?,
            "-5.643803094122362e+102"
        );
        assert!(refuses(r#""x" | cbrt"#, "null"));
        Ok(())
    });
}

#[test]
fn gmtime_mktime_and_strftime_write_jq_s_utc_fields_and_format_bytes() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("0 | gmtime", "null", true)?,
            "[1970,0,1,0,0,0,4,0]"
        );
        assert_eq!(
            &*run_filter("1.9 | gmtime", "null", true)?,
            "[1970,0,1,0,0,1.9,4,0]"
        );
        assert_eq!(
            &*run_filter("(-1.5) | gmtime", "null", true)?,
            "[1969,11,31,23,59,59.5,3,364]"
        );
        assert_eq!(
            &*run_filter("[1970,0,1,0,0,0,4,0] | mktime", "null", true)?,
            "0"
        );
        assert_eq!(
            &*run_filter("[2023,12,1,0,0,0,0,0] | mktime", "null", true)?,
            "1704067200"
        );
        assert_eq!(
            &*run_filter("0 | strftime(\"%Y-%m-%dT%H:%M:%SZ\")", "null", true)?,
            "\"1970-01-01T00:00:00Z\""
        );
        assert_eq!(
            &*run_filter(
                "0 | strftime(\"%a %A %b %B %j %e %p %I %s %Z %z %%\")",
                "null",
                true
            )?,
            "\"Thu Thursday Jan January 001  1 AM 12 0 UTC +0000 %\""
        );
        assert_eq!(
            &*run_filter("[1970,1,15,0,0,0,0,0] | strftime(\"%F %T\")", "null", true)?,
            "\"1970-02-15 00:00:00\""
        );
        assert_eq!(
            &*run_filter("(0 | todate), (0 | todateiso8601)", "null", true)?,
            "\"1970-01-01T00:00:00Z\"\n\"1970-01-01T00:00:00Z\""
        );
        assert_eq!(
            &*run_filter("\"1970-01-01T00:00:00Z\" | fromdate", "null", true)?,
            "0"
        );
        assert_eq!(&*run_filter("now | type", "null", true)?, "\"number\"");
        Ok(())
    });
}

pub(crate) fn bjq_civil_is(days: i64, y: i64, m: i64, d: i64) -> bool {
    let mut gy: i64 = 0;
    let mut gm: i64 = 0;
    let mut gd: i64 = 0;
    civil_from_days(days, &mut gy, &mut gm, &mut gd);
    gy == y && gm == m && gd == d
}

#[test]
fn civil_from_days_and_days_from_civil_match_std_time_bounds_and_i64_extremes() {
    rt::testing::check(|| {
        assert!(bjq_civil_is(-784_353_015_833i64, -2147483648, 1, 1));
        assert!(bjq_civil_is(-784_353_015_833i64 - 1, -2147483649, 12, 31));
        assert!(bjq_civil_is(784_351_576_776i64, 2147483647, 12, 31));
        assert!(bjq_civil_is(784_351_576_776i64 + 1, 2147483648, 1, 1));
        assert!(bjq_civil_is(i64::MIN, -25252734927764585, 6, 7));
        assert!(bjq_civil_is(i64::MAX, 25252734927768524, 7, 27));
        assert_eq!(
            days_from_civil(-2147483649, 12, 31),
            -784_353_015_833i64 - 1
        );
        assert_eq!(days_from_civil(2147483648, 1, 1), 784_351_576_776i64 + 1);
        assert_eq!(days_from_civil(0, 1, 1), -719528);
        assert_eq!(days_from_civil(-1, 12, 31), -719529);
        assert_eq!(
            days_from_civil(2024, 2, 29) - days_from_civil(2024, 2, 28),
            1
        );
        assert_eq!(
            &*run_filter("-62135596800 | todate", "null", true)?,
            "\"0001-01-01T00:00:00Z\""
        );
        assert_eq!(
            &*run_filter("253402300799 | todate", "null", true)?,
            "\"9999-12-31T23:59:59Z\""
        );
        assert!(refuses("todate", "-62135596801"));
        assert!(refuses("todate", "253402300800"));
        Ok(())
    });
}

#[test]
fn diagnostics_pass_their_input_through_while_halt_carries_its_status() {
    rt::testing::check(|| {
        assert_eq!(&*run_filter("1 | debug", "null", true)?, "1");
        assert_eq!(&*run_filter("5 | debug(. + 1)", "null", true)?, "5");
        assert_eq!(&*run_filter("\"hi\" | stderr", "null", true)?, "\"hi\"");
        assert!(matches!(fault_kind("halt", "null"), FaultKind::Halt));
        assert_eq!(halt_status("halt", "null"), 0);
        assert!(matches!(
            fault_kind("\"boom\" | halt_error(7)", "null"),
            FaultKind::Halt
        ));
        assert_eq!(halt_status("\"boom\" | halt_error(7)", "null"), 7);
        assert_eq!(halt_status("null | halt_error", "null"), 5);
        Ok(())
    });
}

#[test]
fn with_entries_maps_every_entry_before_checking_the_same_keys_as_from_entries() {
    rt::testing::check(|| {
        let row = "{\"a\":1,\"b\":2}";
        assert_eq!(
            &*run_filter("try with_entries(null) catch .", row, true)?,
            "\"Cannot use null (null) as object key\""
        );
        assert_eq!(
            &*run_filter("try with_entries(1) catch .", row, true)?,
            "\"Cannot index number with string (\\\"key\\\")\""
        );
        assert_eq!(
            &*run_filter("try with_entries({key:2}) catch .", row, true)?,
            "\"Cannot use number (2) as object key\""
        );
        let late = "try with_entries(if .key == \"a\" then 0 else error(\"second\") end) catch .";
        assert_eq!(&*run_filter(late, row, true)?, "\"second\"");
        Ok(())
    });
}

#[test]
fn stream_and_count_helpers_drain_deeply_nested_buffers_iteratively_on_return_and_fault() {
    rt::testing::check(|| {
        let deep: Str = rt::text(&[
            &rt::text::repeat("[", 128),
            &"1",
            &rt::text::repeat("]", 128),
        ]);
        assert_eq!(&*run_filter("isempty(.) | .", &deep, true)?, "false");
        assert_eq!(&*run_filter("isempty(empty) | .", &deep, true)?, "true");
        assert_eq!(&*run_filter("[isempty(.)]", &deep, true)?, "[false]");
        assert_eq!(&*run_filter("[isempty(empty)]", &deep, true)?, "[true]");
        assert_eq!(&*run_filter("first(.) | length", &deep, true)?, "1");
        assert_eq!(
            &*run_filter("[first(.)] | .[0] | length", &deep, true)?,
            "1"
        );
        assert_eq!(&*run_filter("[first(empty)]", &deep, true)?, "[]");
        assert_eq!(&*run_filter("[limit(.; empty)]", &deep, true)?, "[]");
        assert_eq!(&*run_filter("[nth(.; empty)]", &deep, true)?, "[]");
        assert_eq!(
            &*run_filter("try error(.) catch . | length", &deep, true)?,
            "1"
        );
        assert_eq!(&*run_filter("[error(empty)]", &deep, true)?, "[]");
        assert!(refuses("limit(.; 1)", &deep));
        assert!(refuses("nth(.; 1)", &deep));
        assert!(refuses("[[1]] | combinations(.)", &deep));
        assert!(refuses("[[1]] | combinations(1, error(\"stop\"))", "null"));
        Ok(())
    });
}

#[test]
fn fromdate_and_fromdateiso8601_match_strptime_and_mktime() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("fromdate", r#""2015-3-5T3:1:7Z""#, true)?,
            "1425524467"
        );
        assert_eq!(
            &*run_filter("fromdateiso8601", r#""2015-3-5T3:1:7Z""#, true)?,
            "1425524467"
        );
        assert_eq!(
            &*run_filter("fromdate", r#""1-1-1T0:0:0Z""#, true)?,
            "-62135596800"
        );
        assert_eq!(
            &*run_filter("fromdate", r#""0-1-1T0:0:0Z""#, true)?,
            "-62167219200"
        );
        assert_eq!(&*run_filter("fromdate", r#""1970-1-1T0:0:0Z""#, true)?, "0");
        assert_eq!(
            &*run_filter("fromdate", r#""9999-12-31T23:59:59Z""#, true)?,
            "253402300799"
        );
        assert_eq!(
            &*run_filter("fromdate", r#"" 2015-03-05T03:01:07Z""#, true)?,
            "1425524467"
        );
        assert_eq!(
            &*run_filter("fromdate", r#""2015-03-05T03:01:07Z extra""#, true)?,
            "1425524467"
        );
        assert_eq!(
            &*run_filter("fromdate", r#""2015-02-30T00:00:00Z""#, true)?,
            "1425254400"
        );
        assert_eq!(
            &*run_filter("fromdate", r#""2015-03-05T03:01:61Z""#, true)?,
            "1425524521"
        );
        assert_eq!(
            &*r2_msg("fromdate", r#""1969-12-31T23:59:59Z""#),
            "invalid gmtime representation"
        );
        assert_eq!(
            &*r2_msg("fromdate", r#""abc""#),
            r#"date "abc" does not match format "%Y-%m-%dT%H:%M:%SZ""#
        );
        assert_eq!(
            &*r2_msg("fromdate", "123"),
            "strptime/1 requires string inputs and arguments"
        );
        assert_eq!(
            &*r2_msg("fromdateiso8601", "null"),
            "strptime/1 requires string inputs and arguments"
        );
        Ok(())
    });
}
