//! `apps/bjq/add_fold_tests.blood`.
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
use crate::tests_stdlib::*;
#[allow(unused_imports)]
use crate::tests_test_support::*;
use crate::*;

#[test]
fn fused_array_add_and_add_error_prefixes_preserve_jq_1_8_2_semantics() {
    rt::testing::check(|| {
        // Empty, null skipping, literal preservation, signed zero, and 2^53 rounding boundary.
        assert_eq!(
            &*run_filter(
                "[([ ] | add), ([null, null] | add), ([null, 0, null] | add | -.), ([0, 0] | add | -.), ([1.50] | add), ([true] | add), ([null, true, null] | add), ([[empty]] | add), ([{a: empty}] | add)]",
                "null",
                true
            )?,
            "[null,null,0,-0,1.50,true,true,[],null]"
        );
        assert_eq!(
            &*run_filter(
                "[([-0.0, -0.0] | add), ([-0, -0] | add), ([0, -0.0] | add), ([((0+0)|-.), ((0+0)|-.)] | add), ([((0+0)|-.), 0] | add), ([((0+0)|-.)] | add)]",
                "null",
                true
            )?,
            "[0,0,0,-0,0,-0]"
        );
        assert_eq!(
            &*run_filter(
                "[([9007199254740992, 1] | add), ([9007199254740993, 1] | add), ([9007199254740993] | add), ([-9007199254740992, -1] | add)]",
                "null",
                true
            )?,
            "[9007199254740992,9007199254740992,9007199254740993,-9007199254740992]"
        );
        // Accumulated LHS in type errors matches jq 1.8.2 for both fused `[...] | add` and `$x | add`.
        let err_cases: Vec<(Str, Str)> = vec![
            (
                Str::lit("[\"a\", \"b\", 1]"),
                Str::lit("string (\"ab\") and number (1) cannot be added"),
            ),
            (
                Str::lit("[[1], [2], 3]"),
                Str::lit("array ([1,2]) and number (3) cannot be added"),
            ),
            (
                Str::lit("[[empty], 1]"),
                Str::lit("array ([]) and number (1) cannot be added"),
            ),
            (
                Str::lit("[1.50, \"a\"]"),
                Str::lit("number (1.50) and string (\"a\") cannot be added"),
            ),
            (
                Str::lit("[1.50, null, \"a\"]"),
                Str::lit("number (1.50) and string (\"a\") cannot be added"),
            ),
            (
                Str::lit("[1.50, 0, \"a\"]"),
                Str::lit("number (1.5) and string (\"a\") cannot be added"),
            ),
            (
                Str::lit("[1, 2, \"a\"]"),
                Str::lit("number (3) and string (\"a\") cannot be added"),
            ),
            (
                Str::lit("[{a: 1}, {b: 2}, 3]"),
                Str::lit("object ({\"a\":1,\"b\":2}) and number (3) cannot be added"),
            ),
            (
                Str::lit("[true, false]"),
                Str::lit("boolean (true) and boolean (false) cannot be added"),
            ),
        ];
        for (arr, want) in err_cases.iter() {
            assert_eq!(
                &*r2_msg(&rt::text(&[&arr, &" | add"]), "null"),
                AsRef::<str>::as_ref(&want)
            );
            assert_eq!(
                &*r2_msg(&rt::text(&[&arr, &" as \u{24}x | \u{24}x | add"]), "null"),
                AsRef::<str>::as_ref(&want)
            );
        }
        // Deferred type error stays behind later body errors, `break`, and outside inner `try`.
        assert_eq!(
            &*run_filter(
                "try ([1, \"a\", error(\"boom\")] | add) catch .",
                "null",
                true
            )?,
            "\"boom\""
        );
        assert_eq!(
            &*run_filter(
                "[label \u{24}out | ([1, \"a\", break \u{24}out] | add), \"after\"]",
                "null",
                true
            )?,
            "[]"
        );
        assert_eq!(
            &*r2_msg("[try (1, \"a\") catch \"x\"] | add", "null"),
            "number (1) and string (\"a\") cannot be added"
        );
        assert_eq!(
            &*run_filter(
                "try (add(try (1, \"a\") catch \"x\")) catch .",
                "null",
                true
            )?,
            "\"number (1) and string (\\\"a\\\") cannot be added\""
        );
        // Direct `[e]` and 1-entry `{k: v}`, key/value evaluation order, limits, and pipe shapes.
        assert_eq!(
            &*run_filter(
                "[range(50) | [.]] | add | [length, first, last]",
                "null",
                true
            )?,
            "[50,0,49]"
        );
        assert_eq!(
            &*run_filter("[limit(3; range(10) | [.])] | add", "null", true)?,
            "[0,1,2]"
        );
        assert_eq!(
            &*run_filter(
                "[range(50) | {(tostring): .}] | add | [length, .[\"0\"], .[\"49\"]]",
                "null",
                true
            )?,
            "[50,0,49]"
        );
        assert_eq!(
            &*run_filter("[range(4) | {a: .}] | add", "null", true)?,
            "{\"a\":3}"
        );
        assert_eq!(
            &*run_filter(
                "1 as \u{24}k | [range(1) | {(\u{24}k): empty}] | add",
                "null",
                true
            )?,
            "null"
        );
        assert_eq!(
            &*r2_msg(
                "1 as \u{24}k | [range(1) | {(\u{24}k): error(\"v\")}] | add",
                "null"
            ),
            "v"
        );
        assert_eq!(
            &*r2_msg("[{(error(\"k\")): error(\"v\")}] | add", "null"),
            "k"
        );
        assert_eq!(
            &*run_filter("0 | [range(5) | [.]] | add | length", "null", true)?,
            "5"
        );
        assert_eq!(
            &*run_filter("[(1, 3) | [range(.) | [.]] | add]", "null", true)?,
            "[[0],[0,1,2]]"
        );
        assert_eq!(
            &*run_filter("def f: [range(.) | [.]] | add; 4 | f", "null", true)?,
            "[0,1,2,3]"
        );
        assert_eq!(
            &*run_filter("[.[]] | add", "[\"x\",null,\"yz\"]", true)?,
            "\"xyz\""
        );
        assert_eq!(&*run_filter("[.[]] | add", "[null,10,20,30]", true)?, "60");
        assert_eq!(
            &*run_filter(
                "[foreach range(4) as \u{24}x (0; . + \u{24}x; [.])] | add",
                "null",
                true
            )?,
            "[0,1,3,6]"
        );
        // Bounded constant `repeat` string fold and u64::MAX sink-count saturation on `repeat("")`.
        assert_eq!(
            &*run_filter(
                "[limit(1000; repeat(\"a\"))] | add | [length, .[:3]]",
                "null",
                true
            )?,
            "[1000,\"aaa\"]"
        );
        assert_eq!(
            &*run_filter(
                "[limit(1000; repeat(\"ab\"))] | add | [length, .[:4]]",
                "null",
                true
            )?,
            "[2000,\"abab\"]"
        );
        assert_eq!(
            &*run_filter(
                "[\"x\", limit(3; repeat(\"y\")), \"z\"] | add",
                "null",
                true
            )?,
            "\"xyyyz\""
        );
        assert_eq!(
            &*run_filter("[limit(0; repeat(\"a\"))] | add", "null", true)?,
            "null"
        );
        assert_eq!(
            &*run_filter("[limit(3; repeat(.))] | add", "\"ab\"", true)?,
            "\"ababab\""
        );
        assert_eq!(
            &*run_filter(
                "[(range(2050) | limit(9007199254740991; repeat(\"\"))), limit(2; \"o\", \"k\", \"!\")] | add",
                "null",
                true
            )?,
            "\"ok\""
        );
        Ok(())
    });
}

#[test]
fn fused_array_add_matches_max_tree_depth_and_trailing_empty_container_order() {
    rt::testing::check(|| {
        let q_empty = rt::str_concat(
            &rt::str_concat(
                &rt::str_concat(
                    &rt::str_concat(
                        &rt::str_concat(
                            &rt::str_concat(
                                "(null | setpath([range(65534)|0]; [])) as \u{24}d | [",
                                "(try ([[\u{24}d]] | add | length) catch .), ",
                            ),
                            "(try ([[[\u{24}d]]] | add | length) catch .), ",
                        ),
                        "(try ([range(1) | [\u{24}d]] | add | length) catch .), ",
                    ),
                    "(try ([range(1) | [[\u{24}d]]] | add | length) catch .), ",
                ),
                "(try ([range(1) | {a: \u{24}d}] | add | length) catch .), ",
            ),
            "(try ([range(1) | {a: [\u{24}d]}] | add | length) catch .)]",
        );
        assert_eq!(
            &*run_filter(&q_empty, "null", true)?,
            "[1,\"Path too deep\",1,\"Path too deep\",1,\"Path too deep\"]"
        );
        let q_order = rt::str_concat(
            &rt::str_concat(
                &rt::str_concat(
                    &rt::str_concat(
                        &rt::str_concat(
                            &rt::str_concat(
                                &rt::str_concat(
                                    &rt::str_concat(
                                        &rt::str_concat(
                                            "(null | setpath([range(65535)|0]; 1)) as \u{24}s | ([\u{24}s]) as \u{24}s6 | [",
                                            "(try ([\u{24}s] | add | length) catch .), ",
                                        ),
                                        "(try ([\u{24}s6] | add | length) catch .), ",
                                    ),
                                    "(try ([\u{24}s6, error(\"boom\")] | add) catch .), ",
                                ),
                                "(try ([1, \"a\", \u{24}s6] | add) catch .), ",
                            ),
                            "(try ([try \u{24}s6 catch \"x\"] | add) catch .), ",
                        ),
                        "(try ([(range(1) | [\u{24}s]), error(\"boom\")] | add) catch .), ",
                    ),
                    "(try ([(range(1) | [\u{24}s6]), error(\"boom\")] | add) catch .), ",
                ),
                "(try ([try (range(1) | [\u{24}s6]) catch \"x\"] | add) catch .), ",
            ),
            "(1 as \u{24}k | try ([range(1) | {(\u{24}k): \u{24}s6}] | add) catch .)]",
        );
        assert_eq!(
            &*run_filter(&q_order, "null", true)?,
            "[1,\"Path too deep\",\"boom\",\"Path too deep\",\"Path too deep\",\"boom\",\"Path too deep\",\"x\",\"Cannot use number (1) as object key\"]"
        );
        // Discarding a deep temporary inside `foreach` extract must not latch `ast.max_depth_ub`
        // across later steps, while a deep value folded into `AddFold` still restores it on finish.
        let q_drop = "[foreach range(8) as \u{24}i ([]; . + [\u{24}i]; if \u{24}i == 0 then (((\"[\" * 64) + \"0\" + (\"]\" * 64)) | fromjson | 1) else 1 end)] | add";
        let mut drop_ast = parse_query(rt::owned(&q_drop), Vec::new())?;
        let drop_root = drop_ast.root;
        let mut drop_out = {
            let _layer_2 = TestHost::provide();

            eval(&mut drop_ast, drop_root, Value::Null)?
        };
        assert!(drop_out.len() == 1 && to_json_text(&drop_out[0]) == "8");
        drain_buf_iter(&mut drop_out);
        assert_eq!(drop_ast.max_depth_ub, FAST_WALK_DEPTH);
        let q_keep = "[foreach range(2) as \u{24}i ([]; . + [\u{24}i]; if \u{24}i == 0 then (null | setpath([range(65535)|0]; 1)) else [1] end)] | add | [.] | [.]";
        assert_eq!(&*r2_msg(q_keep, "null"), "Path too deep");
        let q_keep_ub = "[foreach range(2) as \u{24}i ([]; . + [\u{24}i]; if \u{24}i == 0 then (((\"[\" * 63) + \"0\" + (\"]\" * 63)) | fromjson | [.]) else [1] end)] | add";
        let mut keep_ast = parse_query(rt::owned(&q_keep_ub), Vec::new())?;
        let keep_root = keep_ast.root;
        let mut keep_out = {
            let _layer_3 = TestHost::provide();

            eval(&mut keep_ast, keep_root, Value::Null)?
        };
        drain_buf_iter(&mut keep_out);
        assert!(keep_ast.max_depth_ub >= FAST_WALK_DEPTH + 1);
        Ok(())
    });
}

#[test]
fn value_add_owned_moves_non_null_operand_with_zero_heap_allocation_on_null_b_and_a_null() {
    rt::testing::check(|| {
        let mut deep: Value = Value::Null;
        for _ in 0..128u64 {
            deep = list_of(vec![deep]);
        }
        let before_rhs = rt::perf::heap_bytes();
        let moved_rhs = value_add_owned(Value::Null, deep)?;
        assert_eq!(rt::perf::heap_bytes(), before_rhs);
        assert!(has_depth_at_least(&moved_rhs, FAST_WALK_DEPTH));
        let before_lhs = rt::perf::heap_bytes();
        let moved_lhs = value_add_owned(moved_rhs, Value::Null)?;
        assert_eq!(rt::perf::heap_bytes(), before_lhs);
        assert!(has_depth_at_least(&moved_lhs, FAST_WALK_DEPTH));
        // Non-SSO number text (> 23 bytes) also moves without cloning on `num + null`.
        let big_num = Value::Number(Number {
            text: rt::str_concat("123456789012345", "678901234567890"),
        });
        let before_num = rt::perf::heap_bytes();
        let moved_num = value_add_owned(big_num, Value::Null)?;
        assert_eq!(rt::perf::heap_bytes(), before_num);
        assert_eq!(&*to_json_text(&moved_num), "123456789012345678901234567890");
        Ok(())
    });
}
