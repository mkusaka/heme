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
use crate::tests_strptime::*;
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

#[test]
fn take_slot_null_and_flat_deep_merge_owned_avoid_scratch_allocations() {
    rt::testing::check(|| {
        // Exact-capacity len=1 and len=4 buffers must not reallocate under std.mem.replace.
        let mut single = rt::clone_vec(&vec![Value::Bool(true)]);
        let before_single = heap_allocs();
        let got_single = take_slot_null(&mut single, 0);
        assert_eq!(heap_allocs(), before_single);
        assert!(matches!(got_single, Value::Bool(true)));
        assert_eq!(single.len() as u64, 1);
        assert!(matches!(single[0], Value::Null));
        let mut four = Vec::new();
        buf_reserve(&mut four, 4);
        for i in 0..4u64 {
            four.push_grown(number_of(i as f64));
        }
        let mut exact = rt::clone_vec(&four);
        let before_four = heap_allocs();
        let v0 = take_slot_null(&mut exact, 0);
        let v3 = take_slot_null(&mut exact, 3);
        let v1 = take_slot_null(&mut exact, 1);
        let v2 = take_slot_null(&mut exact, 2);
        assert_eq!(heap_allocs(), before_four);
        assert_eq!(&*to_json_text(&v0), "0");
        assert_eq!(&*to_json_text(&v1), "1");
        assert_eq!(&*to_json_text(&v2), "2");
        assert_eq!(&*to_json_text(&v3), "3");
        assert_eq!(exact.len() as u64, 4);
        for i in 0..4u64 {
            assert!(matches!(exact[i as usize], Value::Null));
        }
        // Flat overwrite of 300 existing keys (past DECODE_INDEX_THRESHOLD) needs zero scratch
        // buffers and must not rebuild a hash index just to drop the consumed RHS buffers.
        let mut lhs_acc = ObjAccum::new();
        let mut rhs_acc = ObjAccum::new();
        for i in 0..300u64 {
            let k = rt::text(&[&"k", &i]);
            lhs_acc.set(&k, number_of(1.0));
            rhs_acc.set(&k, number_of(2.0));
        }
        let lhs = lhs_acc.into_value();
        let rhs = rhs_acc.into_value();
        let before_merge = heap_allocs();
        let mut merged = deep_merge_owned(lhs, rhs);
        assert_eq!(heap_allocs(), before_merge);
        match &mut merged {
            Value::Object(JsonObj { keys, values, .. }) => {
                let keys = rt::deep::take(keys);
                let values = rt::deep::take(values);
                assert_eq!(keys.len() as u64, 300);
                assert_eq!(values.len() as u64, 300);
                for i in 0..values.len() as u64 {
                    assert_eq!(&*to_json_text(&values[i as usize]), "2");
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::Str(_) | Value::List(_) => {
                assert!(false);
            }
        }
        // Two nested object siblings exercise both initial and resumed `.Descend` arms while
        // allocating only the single frame stack.
        let mut na_acc = ObjAccum::new();
        na_acc.set("a", object_of(vec![Str::lit("x")], vec![number_of(1.0)]));
        na_acc.set("b", object_of(vec![Str::lit("y")], vec![number_of(1.0)]));
        let mut nb_acc = ObjAccum::new();
        nb_acc.set("a", object_of(vec![Str::lit("x")], vec![number_of(2.0)]));
        nb_acc.set("b", object_of(vec![Str::lit("y")], vec![number_of(2.0)]));
        let nested_a = na_acc.into_value();
        let nested_b = nb_acc.into_value();
        let before_nested = heap_allocs();
        let nested_out = deep_merge_owned(nested_a, nested_b);
        assert_eq!(heap_allocs() - before_nested, 1);
        assert_eq!(&*to_json_text(&nested_out), r#"{"a":{"x":2},"b":{"y":2}}"#);
        // Sibling keys after descending, non-object RHS fallback, and `*=` keep exact semantics.
        let q_muleq = rt::str_concat(
            "reduce ({a:{x:1,y:2},b:1}, {a:{y:3,z:4},b:2,c:{d:5}}) ",
            "as \u{24}o ({}; . *= \u{24}o)",
        );
        assert_eq!(
            &*run_filter(&q_muleq, "null", true)?,
            r#"{"a":{"x":1,"y":3,"z":4},"b":2,"c":{"d":5}}"#
        );
        let keep = deep_merge_owned(
            object_of(vec![Str::lit("k")], vec![number_of(7.0)]),
            Value::Null,
        );
        assert_eq!(&*to_json_text(&keep), r#"{"k":7}"#);
        Ok(())
    });
}

#[test]
fn streamed_user_def_pipes_fuse_length_and_add_across_nested_and_dot_separated_pipes() {
    rt::testing::check(|| {
        // Trailing `, 0` / `, []` makes `f` multi-output so `first(...)` enters `eval_call_stage_iter`.
        // Materializing `[range(20000)]` allocates ~1.6 MB; fused `length`/`add` stays under 64 KiB.
        let cases: Vec<(Str, Str)> = vec![
            (
                Str::lit("def f: ((0 | [range(20000)]) | length), 0; first(f)"),
                Str::lit("20000"),
            ),
            (
                Str::lit("def f: ([range(20000)] | (length | . + 1)), 0; first(f)"),
                Str::lit("20001"),
            ),
            (
                Str::lit("def f: ([range(20000)] | . | length), 0; first(f)"),
                Str::lit("20000"),
            ),
            (
                Str::lit("def f: (([range(20000)] | .) | length), 0; first(f)"),
                Str::lit("20000"),
            ),
            (
                Str::lit("def f: (([range(20000)] | (. | .)) | ((. | .) | length)), 0; first(f)"),
                Str::lit("20000"),
            ),
            (
                Str::lit("def f: ([range(20000)] | .), []; first(f | length)"),
                Str::lit("20000"),
            ),
            (
                Str::lit("def f: ((0 | [range(20000)]) | add), 0; first(f)"),
                Str::lit("199990000"),
            ),
            (
                Str::lit("def f: ([range(20000)] | . | add), 0; first(f)"),
                Str::lit("199990000"),
            ),
            (
                Str::lit("def f: ([range(20000)] | .), []; first(f | add)"),
                Str::lit("199990000"),
            ),
        ];
        for (q, want) in cases.iter() {
            let before = rt::perf::heap_bytes();
            let got = run_filter(q, "null", true)?;
            let used = rt::perf::heap_bytes() - before;
            assert_eq!(&*got, AsRef::<str>::as_ref(&want));
            assert!(used < 65_536);
        }
        // Trailing recursive calls after a fused `add`/`length` inside a nested RHS pipe must stay
        // on `eval_call_stage_iter`'s heap trampoline (5000 exceeds `MAX_CALL_DEPTH = 4096`).
        let rec_add = "def f: if . <= 0 then 0, 1 else [., -1] | (add | f) end; first(5000 | f)";
        assert_eq!(&*run_filter(rec_add, "null", true)?, "0");
        let rec_len = "def f(\u{24}n): if \u{24}n <= 0 then 0, 1 else [1] | (length | f(\u{24}n - 1)) end; 0 | first(f(200))";
        assert_eq!(&*run_filter(rec_len, "null", true)?, "0");
        // `Flow.Single` pipe-tail-recursive calls inside `as $x` stay on the stage evaluator.
        let bind_tail = "def f: if . == 0 then 0 else (. - 1) | f end; def g: ((f as \u{24}x | \u{24}x) | [.] | length), 0; first(6000 | g)";
        assert_eq!(&*run_filter(bind_tail, "null", true)?, "1");
        let bind_pre = "def f: if . == 0 then 0 else (. - 1) | f end; def g: ([6000] | (add | ((f as \u{24}x | \u{24}x) | . + 1))), 0; first(g)";
        assert_eq!(&*run_filter(bind_pre, "null", true)?, "1");
        // An active outer `bind_memo` must not push `add | $y | g` off the trampoline.
        let memo_rec = "def g: if . <= 0 then 0, 1 else (. - 1) as \u{24}y | [1] | (add | \u{24}y | g) end; [1, 2] | . as \u{24}r | (\u{24}r | length) as \u{24}n | first(5000 | g)";
        assert_eq!(&*run_filter(memo_rec, "null", true)?, "0");
        // Multi-output and empty prefixes in fused nested pipes preserve output and fallthrough.
        assert_eq!(
            &*run_filter(
                "def f: ([1] | (length | (., 9) | . + 1)); [f]",
                "null",
                true
            )?,
            "[2,10]"
        );
        assert_eq!(
            &*run_filter(
                "def f: (empty | [1] | (add | . + 1)), 7; first(f)",
                "null",
                true
            )?,
            "7"
        );
        Ok(())
    });
}

#[test]
fn clone_value_and_drop_value_iter_handle_300k_deep_lists_and_objects_in_o_1_stack() {
    rt::testing::check(|| {
        let mut list: Value = Value::Null;
        for _ in 0..300_000u64 {
            list = list_of(vec![list]);
        }
        let list_copy = clone_value(&list);
        drop_value_iter(list);
        let (list_copy, list_depth) = check_owned_depth_measured(list_copy, 300_000)?;
        assert_eq!(list_depth, 300_000);
        drop_value_iter(list_copy);
        let mut obj: Value = Value::Null;
        for _ in 0..300_000u64 {
            obj = object_of(vec![Str::lit("k")], vec![obj]);
        }
        let obj_copy = clone_value(&obj);
        assert!(has_depth_at_least(&obj_copy, FAST_WALK_DEPTH));
        let mut vec: Vec<Value> = vec![obj, obj_copy];
        truncate_vec_values_iter(&mut vec, 0);
        assert!(vec.is_empty());
        Ok(())
    });
}

#[test]
fn owned_reduce_object_multiply_merges_in_place_and_preserves_jq_semantics() {
    rt::testing::check(|| {
        // Quadratic cloning allocates > 500 MB at N=2000; in-place merging stays well under 16 MB.
        let heap_cases: Vec<Str> = vec![
            Str::lit(
                "reduce range(2000) as \u{24}i ({}; . * {(\"k\" + (\u{24}i|tostring)): \u{24}i}) | length",
            ),
            rt::str_concat(
                "reduce range(2000) as \u{24}i ({}; ",
                ". * {(\"k\" + (\u{24}i|tostring)): \u{24}i} | del(.zz)) | length",
            ),
            rt::str_concat(
                "reduce range(2000) as \u{24}i ({}; ",
                ". * {a: {(\"k\" + (\u{24}i|tostring)): \u{24}i}}) | .a | length",
            ),
        ];
        for q in heap_cases.iter() {
            let before = rt::perf::heap_bytes();
            let got = run_filter(q, "null", true)?;
            let used = rt::perf::heap_bytes() - before;
            assert_eq!(&*got, "2000");
            assert!(used < 16_777_216);
        }
        let q_nest = rt::str_concat(
            "reduce ({a:{x:1,y:2},b:[1]}, {a:{y:3,z:4},b:[2],c:null}, {})",
            " as \u{24}o ({}; . * \u{24}o)",
        );
        let q_alias = rt::str_concat(
            "{a:1} as \u{24}b | (reduce range(3) as \u{24}i (\u{24}b; ",
            ". * {(\"k\" + (\u{24}i|tostring)): \u{24}i})) | [length, \u{24}b]",
        );
        let q_empty = rt::str_concat(
            "reduce (1, 2) as \u{24}i ({a:1}; ",
            "if \u{24}i == 2 then . * empty else . * {b:\u{24}i} end)",
        );
        let q_try = rt::str_concat(
            "reduce (1, 2) as \u{24}i ({a:1}; ",
            "try (. * (if \u{24}i == 1 then 5 else {b:2} end)) catch {err:.})",
        );
        let q_mix = "reduce (1, 2) as \u{24}i ({}; (. + {a:\u{24}i}) * {b:(\u{24}i * 10)})";
        let q_ord = rt::str_concat(
            "[({} | ((. * error(\"L\")) * empty)), ",
            "(try ({} | ((. * error(\"L\")) * error(\"R\"))) catch .)]",
        );
        let cases: Vec<(Str, Str)> = vec![
            (
                q_nest,
                Str::from(r#"{"a":{"x":1,"y":3,"z":4},"b":[2],"c":null}"#),
            ),
            (
                Str::lit("reduce ({a:{x:1}}, {a:null}, {a:{y:2}}) as \u{24}o ({}; . * \u{24}o)"),
                Str::from(r#"{"a":{"y":2}}"#),
            ),
            (
                Str::lit("reduce (1, 2) as \u{24}i ({a:0}; . * {a:(.a + \u{24}i), prev:.a})"),
                Str::from(r#"{"a":3,"prev":1}"#),
            ),
            (
                Str::lit("reduce (1, 2) as \u{24}i ({}; . * {a:\u{24}i} * {b:(\u{24}i * 10)})"),
                Str::from(r#"{"a":2,"b":20}"#),
            ),
            (rt::owned(&q_mix), Str::from(r#"{"a":2,"b":20}"#)),
            (q_alias, Str::from(r#"[4,{"a":1}]"#)),
            (q_empty, Str::lit("null")),
            (
                q_try,
                Str::from(
                    r#"{"err":"object ({\"a\":1}) and number (5) cannot be multiplied","b":2}"#,
                ),
            ),
            (q_ord, Str::from(r#"["R"]"#)),
            (
                Str::lit("reduce ({b:2}, {c:3}) as \u{24}o ({a:{x:1}}; .a |= . * \u{24}o)"),
                Str::from(r#"{"a":{"x":1,"b":2,"c":3}}"#),
            ),
        ];
        for (q, want) in cases.iter() {
            assert_eq!(&*run_filter(q, "null", true)?, AsRef::<str>::as_ref(&want));
        }
        let q_break = rt::str_concat(
            "[label \u{24}out | reduce (1, 2, 3) as \u{24}i ({}; ",
            ". * (if \u{24}i == 2 then break \u{24}out else {a:\u{24}i} end))]",
        );
        assert_eq!(&*run_filter(&q_break, "null", true)?, "[]");
        assert_eq!(
            &*run_filter(
                "reduce (1, 2) as \u{24}i ({}; . * ({a:\u{24}i}, {b:\u{24}i}))",
                "null",
                true
            )?,
            r#"{"b":2}"#
        );
        assert_eq!(
            &*r2_msg("reduce (1) as \u{24}i ({a:1}; . * null)", "null"),
            r#"object ({"a":1}) and null (null) cannot be multiplied"#
        );
        assert_eq!(
            &*r2_msg("reduce (1) as \u{24}i (null; . * {a:1})", "null"),
            r#"null (null) and object ({"a":1}) cannot be multiplied"#
        );
        assert_eq!(
            &*r2_msg("reduce (1) as \u{24}i ({a:1}; . * [1])", "null"),
            r#"object ({"a":1}) and array ([1]) cannot be multiplied"#
        );
        Ok(())
    });
}

#[test]
fn owned_reduce_object_multiply_does_not_clone_borrowed_non_object_rhs() {
    rt::testing::check(|| {
        // Cloning a 2000-element array or 8000-byte string on each of 2000 iterations allocates
        // tens to hundreds of MB; borrowing before the type error stays well under 4 MB.
        let heap_cases: Vec<Str> = vec![
            rt::str_concat(
                "[range(2000) | null] | . as \u{24}xs | ",
                "reduce .[] as \u{24}i ({}; try (. * \u{24}xs) catch {})",
            ),
            rt::str_concat(
                "[range(2000) | null] | . as \u{24}xs | ",
                "reduce .[] as \u{24}i ({}; try (. * \u{24}xs * {a:1}) catch {})",
            ),
            rt::str_concat(
                "[range(2000) | null] | . as \u{24}xs | ",
                "reduce .[] as \u{24}i ({}; try ((. + \u{24}xs) * {}) catch {})",
            ),
            rt::str_concat(
                "(\"x\" * 8000) as \u{24}s | ",
                "reduce range(2000) as \u{24}i ({}; try (. * \u{24}s) catch {})",
            ),
        ];
        for q in heap_cases.iter() {
            let before = rt::perf::heap_bytes();
            let got = run_filter(q, "null", true)?;
            let used = rt::perf::heap_bytes() - before;
            assert_eq!(&*got, "{}");
            assert!(used < 4_194_304);
        }
        // Outer `.Var` (like `--argjson`) is not cloned on mismatched RHS or when an inner step
        // fails or yields empty on depth-2 chains.
        let var_cases: Vec<(Str, Str)> = vec![
            (
                Str::lit("reduce range(2000) as \u{24}i ({}; try (. * {} * \u{24}xs) catch {})"),
                Str::lit("{}"),
            ),
            (
                Str::lit(
                    "reduce range(2000) as \u{24}i ({}; try (. * error(\"L\") * \u{24}obj) catch {})",
                ),
                Str::lit("{}"),
            ),
            (
                Str::lit(
                    "reduce range(2000) as \u{24}i ({}; try ((. + error(\"L\")) * \u{24}obj) catch {})",
                ),
                Str::lit("{}"),
            ),
            (
                Str::lit(
                    "reduce range(2000) as \u{24}i ({}; try (. * (2 + 3) * \u{24}obj) catch {})",
                ),
                Str::lit("{}"),
            ),
            (
                Str::lit("reduce range(2000) as \u{24}i (null; {} | . * empty * \u{24}obj)"),
                Str::lit("null"),
            ),
        ];
        for (q_var, want_var) in var_cases.iter() {
            let mut nulls = Vec::new();
            for _ in 0u64..2000 {
                nulls.push_grown(Value::Null);
            }
            let xs = list_of(nulls);
            let obj = object_of(vec![Str::lit("xs")], vec![xs.clone()]);
            let vars: Vec<Var> = vec![
                Var {
                    name: Str::lit("xs"),
                    value: xs,
                },
                Var {
                    name: Str::lit("obj"),
                    value: obj,
                },
            ];
            let mut var_ast = parse_query(rt::owned(&q_var), vars)?;
            let var_root = var_ast.root;
            let before_var = rt::perf::heap_bytes();
            let var_out = {
                let _layer_17 = TestHost::provide();

                eval(&mut var_ast, var_root, Value::Null)?
            };
            let used_var = rt::perf::heap_bytes() - before_var;
            assert_eq!(var_out.len() as u64, 1);
            assert_eq!(&*to_json_text(&var_out[0]), AsRef::<str>::as_ref(&want_var));
            assert!(used_var < 4_194_304);
        }
        // Deferred `.EnvVar` object RHS stays uncloned on inner error; `.Product` and interleaved
        // chains preserve jq ordering.
        let q_env_err = rt::str_concat(
            "{xs: [range(2000) | null]} as \u{24}obj | ",
            "reduce range(2000) as \u{24}i ({}; try (. * error(\"L\") * \u{24}obj) catch {})",
        );
        let before_env = rt::perf::heap_bytes();
        let got_env = run_filter(&q_env_err, "null", true)?;
        assert_eq!(&*got_env, "{}");
        assert!(rt::perf::heap_bytes() - before_env < 4_194_304);
        assert_eq!(
            &*run_filter(
                "{c:3} as \u{24}obj | [{} | (. * ({a:1}, {b:2}) * \u{24}obj)]",
                "null",
                true
            )?,
            r#"[{"a":1,"c":3},{"b":2,"c":3}]"#
        );
        assert_eq!(
            &*run_filter(
                &rt::str_concat(
                    "{c:3,a:9} as \u{24}obj | reduce (1, 2) as \u{24}i ({}; ",
                    ". * {a:\u{24}i} * \u{24}obj * {b:\u{24}i,c:4})"
                ),
                "null",
                true
            )?,
            r#"{"a":9,"c":4,"b":2}"#
        );
        // Depth-2 `+` chains and empty-object `.Mul` RHS must not allocate `r_steps` per iteration
        // (2 allocs/iter baseline vs 3 allocs/iter if deferred).
        let alloc_cases: Vec<(Str, Str)> = vec![
            (
                Str::lit("reduce range(2000) as \u{24}i (\"\"; . + \"a\" + \"b\") | length"),
                Str::lit("4000"),
            ),
            (
                Str::lit("reduce range(2000) as \u{24}i (0; . + \u{24}i + 1)"),
                Str::lit("2001000"),
            ),
            (
                Str::lit("{} as \u{24}o | reduce range(2000) as \u{24}i ({}; . * {} * \u{24}o)"),
                Str::lit("{}"),
            ),
        ];
        for (q, want) in alloc_cases.iter() {
            let before_allocs = heap_allocs();
            let got = run_filter(q, "null", true)?;
            let used_allocs = heap_allocs() - before_allocs;
            assert_eq!(&*got, AsRef::<str>::as_ref(&want));
            assert!(used_allocs < 4_500);
        }
        let q_order = rt::str_concat(
            &rt::str_concat(
                &rt::str_concat(
                    &rt::str_concat(
                        &rt::str_concat(
                            &rt::str_concat(
                                "[null] as \u{24}xs | [",
                                "(try ({} | . * \u{24}xs * empty) catch .), ",
                            ),
                            "(try ({} | . * empty * \u{24}xs) catch .), ",
                        ),
                        "(try ({} | . * \u{24}xs * error(\"R\")) catch .), ",
                    ),
                    "(try ({} | . * error(\"L\") * \u{24}xs) catch .), ",
                ),
                "(try ({} | . * {a:1} * \u{24}xs) catch .), ",
            ),
            "(try ({} | . * \u{24}xs * {a:1}) catch .)]",
        );
        let want_order = rt::str_concat(
            r#"["R","L","object ({\"a\":1}) and array ([null]) cannot be multiplied","#,
            r#""object ({}) and array ([null]) cannot be multiplied"]"#,
        );
        assert_eq!(&*run_filter(&q_order, "null", true)?, &*want_order);
        assert_eq!(
            &*run_filter(
                "reduce (1, 2) as \u{24}i ({}; (. + null) * {a:\u{24}i})",
                "null",
                true
            )?,
            r#"{"a":2}"#
        );
        let err_cases: Vec<(Str, Str)> = vec![
            (
                Str::lit("reduce (1) as \u{24}i ({a:1}; . * .a)"),
                Str::from(r#"object ({"a":1}) and number (1) cannot be multiplied"#),
            ),
            (
                Str::lit("reduce (1) as \u{24}i ({a:1}; . * .missing)"),
                Str::from(r#"object ({"a":1}) and null (null) cannot be multiplied"#),
            ),
            (
                Str::lit("reduce (1) as \u{24}i ({}; . * true)"),
                Str::from(r"object ({}) and boolean (true) cannot be multiplied"),
            ),
            (
                Str::lit("reduce (1) as \u{24}i ({}; . * \"abc\")"),
                Str::from(r#"object ({}) and string ("abc") cannot be multiplied"#),
            ),
        ];
        for (q, want) in err_cases.iter() {
            assert_eq!(&*r2_msg(q, "null"), AsRef::<str>::as_ref(&want));
        }
        Ok(())
    });
}

#[test]
fn owned_reduce_object_multiply_borrows_direct_atom_rhs_without_cloning() {
    rt::testing::check(|| {
        // Steady-state `. * $o` overwrites in place with zero per-iteration RHS clone or scratch
        // buffers (cloning + scratch took ~16,000 allocs and ~3.2 MB at N=2000).
        let q_env = "{b:2} as \u{24}o | reduce range(2000) as \u{24}i ({}; . * \u{24}o)";
        let before_env_allocs = heap_allocs();
        let before_env_bytes = rt::perf::heap_bytes();
        assert_eq!(&*run_filter(q_env, "null", true)?, r#"{"b":2}"#);
        assert!(heap_allocs() - before_env_allocs < 2_500);
        assert!(rt::perf::heap_bytes() - before_env_bytes < 524_288);
        let o_val = object_of(vec![Str::lit("b")], vec![number_of(2.0)]);
        let mut o_ast = parse_query(
            Str::lit("reduce range(2000) as \u{24}i ({}; . * \u{24}o)"),
            vec![Var {
                name: Str::lit("o"),
                value: o_val,
            }],
        )?;
        let o_root = o_ast.root;
        let before_var_allocs = heap_allocs();
        let o_out = {
            let _layer_20 = TestHost::provide();

            eval(&mut o_ast, o_root, Value::Null)?
        };
        assert!(heap_allocs() - before_var_allocs < 2_500);
        assert_eq!(o_out.len() as u64, 1);
        assert_eq!(&*to_json_text(&o_out[0]), r#"{"b":2}"#);
        // Mismatched `.EnvVar` at depth 2 and depth 3 is rejected while borrowed (no `read_direct`
        // clone); a non-SSO (> 23 byte) `.Number` `.Var` also stays uncloned on depth-2 chains.
        let env_mismatch: Vec<Str> = vec![
            rt::str_concat(
                "[range(2000) | null] as \u{24}xs | ",
                "reduce range(2000) as \u{24}i ({}; try (. * {} * \u{24}xs) catch {})",
            ),
            rt::str_concat(
                "[range(2000) | null] as \u{24}xs | ",
                "reduce range(2000) as \u{24}i ({}; try (. * {} * {} * \u{24}xs) catch {})",
            ),
            rt::str_concat(
                "{xs: [range(2000) | null]} as \u{24}o | ",
                "reduce range(2000) as \u{24}i ({}; try (. * 0 * \u{24}o) catch {})",
            ),
        ];
        for q in env_mismatch.iter() {
            let before = rt::perf::heap_bytes();
            assert_eq!(&*run_filter(q, "null", true)?, "{}");
            assert!(rt::perf::heap_bytes() - before < 4_194_304);
        }
        let mut digits = Str::new();
        for _ in 0u64..800 {
            digits.push_str("1234567890");
        }
        let num_cases: Vec<Str> = vec![
            Str::lit(
                "reduce range(2000) as \u{24}i ({}; try (. * error(\"L\") * \u{24}big) catch {})",
            ),
            Str::lit("reduce range(2000) as \u{24}i ({}; try (. * {} * \u{24}big) catch {})"),
            Str::lit("reduce range(2000) as \u{24}i ({}; try (. * \u{24}big) catch {})"),
        ];
        for q in num_cases.iter() {
            let big = Value::Number(Number {
                text: digits.clone(),
            });
            let mut n_ast = parse_query(
                rt::owned(&q),
                vec![Var {
                    name: Str::lit("big"),
                    value: big,
                }],
            )?;
            let n_root = n_ast.root;
            let before = rt::perf::heap_bytes();
            let n_out = {
                let _layer_24 = TestHost::provide();

                eval(&mut n_ast, n_root, Value::Null)?
            };
            let used = rt::perf::heap_bytes() - before;
            assert_eq!(n_out.len() as u64, 1);
            assert_eq!(&*to_json_text(&n_out[0]), "{}");
            assert!(used < 4_194_304);
        }
        // Nested borrowed merges across the depth >= 4 iterative fallback (3, 4, 5, and 100),
        // empty RHS, and self-aliasing `. as $o | . * $o`.
        for &depth in [3u64, 4u64, 5u64, 100u64].iter() {
            let mut lhs = object_of(vec![Str::lit("x")], vec![number_of(1.0)]);
            let mut rhs = object_of(vec![Str::lit("y")], vec![number_of(2.0)]);
            for _ in 0..depth {
                lhs = object_of(vec![Str::lit("k")], vec![lhs]);
                rhs = object_of(vec![Str::lit("k")], vec![rhs]);
            }
            let mut d_ast = parse_query(
                Str::lit(". * \u{24}r"),
                vec![Var {
                    name: Str::lit("r"),
                    value: rhs,
                }],
            )?;
            let d_root = d_ast.root;
            let mut d_out = {
                let _layer_27 = TestHost::provide();

                let mut out = Vec::new();
                eval_owned_into(&mut d_ast, d_root, lhs, &mut out)?;
                out
            };
            assert_eq!(d_out.len() as u64, 1);
            let mut cur = d_out.pop().expect("pop of an empty buffer");
            for _ in 0..depth {
                let Value::Object(obj) = &mut cur else {
                    assert!(false);
                    return Ok(());
                };
                let obj = rt::deep::take(obj);
                let mut vs = obj.values;
                cur = vs.pop().expect("pop of an empty buffer");
            }
            assert_eq!(&*to_json_text(&cur), r#"{"x":1,"y":2}"#);
        }
        assert_eq!(
            &*run_filter("{a:{x:1}} | . as \u{24}o | . * \u{24}o", "null", true)?,
            r#"{"a":{"x":1}}"#
        );
        assert_eq!(
            &*run_filter(
                "{} as \u{24}e | reduce (1, 2) as \u{24}i ({a:1}; . * \u{24}e)",
                "null",
                true
            )?,
            r#"{"a":1}"#
        );
        // Inner `.Mul` mismatch still borrows an outer `.Field` or `.` RHS instead of cloning it.
        for &q_alias in ["try (. * 0 * .big) catch {}", "try (. * 0 * .) catch {}"].iter() {
            let mut nulls = Vec::new();
            for _ in 0u64..20_000 {
                nulls.push_grown(Value::Null);
            }
            let inner = object_of(vec![Str::lit("xs")], vec![list_of(nulls)]);
            let inp = object_of(vec![Str::lit("big")], vec![inner]);
            let mut a_ast = parse_query(rt::owned(&q_alias), Vec::new())?;
            let a_root = a_ast.root;
            let before = rt::perf::heap_bytes();
            let a_out = {
                let _layer_31 = TestHost::provide();

                let mut out = Vec::new();
                eval_owned_into(&mut a_ast, a_root, inp, &mut out)?;
                out
            };
            let used = rt::perf::heap_bytes() - before;
            assert_eq!(a_out.len() as u64, 1);
            assert_eq!(&*to_json_text(&a_out[0]), "{}");
            assert!(used < 65_536);
        }
        Ok(())
    });
}
