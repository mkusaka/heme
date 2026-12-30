//! `apps/bjq/scalar_eval_tests.blood`.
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
use crate::tests_stdlib::*;
#[allow(unused_imports)]
use crate::tests_strptime::*;
#[allow(unused_imports)]
use crate::tests_test_support::*;
use crate::*;

#[test]
fn scalar_eval_one_borrowed_dynamic_access_and_direct_to_json_text_preserve_jq_semantics() {
    rt::testing::check(|| {
        // Borrowed DynIndex and DynSlice order, optionality, NaN/float bounds, and UTF-8 boundaries.
        assert_eq!(&*r2_msg("5 | .a[error(\"k\")]?", "null"), "k");
        assert_eq!(
            &*r2_msg("5 | .a[1]?", "null"),
            "Cannot index number with string (\"a\")"
        );
        assert_eq!(&*run_filter("[5 | .a?[1], .a[empty]]", "null", true)?, "[]");
        assert_eq!(&*r2_msg("5 | .a[error(\"f\"):error(\"t\")]", "null"), "f");
        assert_eq!(
            &*r2_msg("5 | .a[1:2]?", "null"),
            "Cannot index number with string (\"a\")"
        );
        assert_eq!(
            &*r2_msg("5 | .[1:2]", "null"),
            "Cannot index number with object ({\"start\":1,\"end\":2})"
        );
        assert_eq!(&*run_filter("[5 | .[1:2]?]", "null", true)?, "[]");
        assert_eq!(
            &*run_filter(
                "[(null | .[nan]), ([10] | .[nan]), ([1,2,3] | .[[2]]), (null | .[\"x\":2])]",
                "null",
                true
            )?,
            "[null,null,[1],null]"
        );
        assert_eq!(
            &*r2_msg("{a:1} | .[nan]", "null"),
            "Cannot index object with number (null)"
        );
        assert_eq!(
            &*r2_msg("{a:1} | .[0+1]", "null"),
            "Cannot index object with number (1)"
        );
        assert_eq!(
            &*r2_msg("\"ab\" | .[\"x\":2]", "null"),
            "Array/string slice indices must be integers"
        );
        assert_eq!(
            &*run_filter("[\"ab\" | .[1.5:2.5], .[nan:2], .[0:nan]]", "null", true)?,
            "[\"b\",\"ab\",\"ab\"]"
        );
        assert_eq!(
            &*run_filter(
                "1 as \u{24}i | [\"aé😀b\" | .[\u{24}i:3], .[:-\u{24}i], .[2:], .[3:1], .[10:]]",
                "null",
                true
            )?,
            "[\"é😀\",\"aé😀\",\"😀b\",\"\",\"\"]"
        );
        assert_eq!(
            &*run_filter(
                "1 as \u{24}i | [\"abcdef\" | .[\u{24}i:4], .[:-\u{24}i], .[0:99], [10,20,30][\u{24}i]]",
                "null",
                true
            )?,
            "[\"bcd\",\"abcde\",\"abcdef\",20]"
        );
        assert_eq!(
            &*run_filter("{m: [7, 8, 9], p: (0 + 2)} | .m[.p]", "null", true)?,
            "9"
        );
        assert_eq!(
            &*run_filter(
                "[10, 20, 30] as \u{24}a | [\u{24}a[0, 2, -1]]",
                "null",
                true
            )?,
            "[10,30,30]"
        );
        // Binary RHS-outer order, short-circuiting, same-read optionality, `.field // ...`, and string fusion.
        assert_eq!(
            &*run_filter(
                "[(1/0) + empty, (empty and true), (empty or true), (empty // 4), (false and error(\"x\")), (true or error(\"x\")), (true and empty)]",
                "null",
                true
            )?,
            "[4,false,true]"
        );
        assert_eq!(
            &*run_filter(
                "[({a: null} | (.a // 5) + 1), ({a: 2} | (.a // 5) + 1), ({a: false} | .a // (7, 8))]",
                "null",
                true
            )?,
            "[6,3,7,8]"
        );
        assert_eq!(
            &*run_filter(
                "([nan] | . == .), ([nan] as \u{24}x | \u{24}x == \u{24}x)",
                "null",
                true
            )?,
            "true\ntrue"
        );
        assert_eq!(&*run_filter("[5 | (.a == .a?)]", "null", true)?, "[]");
        assert_eq!(
            &*r2_msg("5 | (.a? == .a)", "null"),
            "Cannot index number with string (\"a\")"
        );
        assert_eq!(
            &*run_filter(
                "nan as \u{24}n | infinite as \u{24}p | (-infinite) as \u{24}m | (1 + 2) as \u{24}k | [\"x\" + (\u{24}n | tostring), \"x\" + (\u{24}p | tostring), \"x\" + (\u{24}m | tostring), \"x\" + (\u{24}k | tostring)]",
                "null",
                true
            )?,
            "[\"xnull\",\"x1.7976931348623157e+308\",\"x-1.7976931348623157e+308\",\"x3\"]"
        );
        assert_eq!(
            &*run_filter(
                "[null, true, false, 42, (1 + 2), nan, infinite, -infinite, 1.10e2, 1e-7] | map(tojson)",
                "null",
                true
            )?,
            "[\"null\",\"true\",\"false\",\"42\",\"3\",\"null\",\"1.7976931348623157e+308\",\"-1.7976931348623157e+308\",\"110\",\"1E-7\"]"
        );
        assert_eq!(
            &*run_filter(
                "10 as \u{24}x | (def g(\u{24}n): if \u{24}n == 0 then 1 else g(\u{24}n - 1) + 1 end; g(20) + \u{24}x)",
                "null",
                true
            )?,
            "31"
        );
        // `if` returning a `.General` node must not re-evaluate `cond`; `try`/`error` payload and `TryExit`.
        assert_eq!(
            &*run_filter("if (1 | debug) == 1 then [1, 2] else [3] end", "null", true)?,
            "[1,2]"
        );
        assert_eq!(
            &*r2_diag("if (1 | debug) == 1 then [1, 2] else [3] end", "null")?,
            "[\"DEBUG:\",1]\n"
        );
        assert_eq!(
            &*run_filter("[range(4) | try error catch .]", "null", true)?,
            "[0,1,2,3]"
        );
        assert_eq!(
            &*run_filter(
                "[try error({a: 1}) catch ., try error(empty) catch \"no\", (try error(\"drop\") catch empty)]",
                "null",
                true
            )?,
            "[{\"a\":1}]"
        );
        assert_eq!(&*r2_msg("try 1 | error({a: 1})", "null"), "{\"a\":1}");
        assert_eq!(&*r2_msg("try (1, 2) | error(\"boom\")", "null"), "boom");
        assert_eq!(
            &*run_filter(
                "[0 | while(. < 3; . + 1)], [0 | until(. >= 3; . + 1)]",
                "null",
                true
            )?,
            "[0,1,2]\n[3]"
        );
        assert_eq!(
            &*r2_msg(
                "0 | while(if . == 2 then error(\"stop\") else true end; . + 1)",
                "null"
            ),
            "stop"
        );
        // Streamed scalar `CallUser` with pipe tail recursion stays on the heap trampoline (including
        // when wrapped in `if`, `try`, `//`, `=`, `|=`, `as`, `first`, `error`, `select | f`, or
        // owned-forwarding `[...]`, `{...}`, `map(...)`, and `+`), and
        // non-tail scalar recursion hits the typed recursion limit within DEFAULT_STACK_BYTES.
        let df = "def f: if . == 0 then 0 else (. - 1) | f end; ";
        let tramp_cases: Vec<(Str, Str)> = vec![
            (Str::lit("[(6000, 3) | f | . + 1]"), Str::lit("[1,1]")),
            (Str::lit("[(6000, 3) | f] | length"), Str::lit("2")),
            (
                Str::lit("[(6000, 3) | (f as \u{24}x | \u{24}x + 1)] | length"),
                Str::lit("2"),
            ),
            (
                Str::lit("[(6000, 3) | ((. | f) as \u{24}x | \u{24}x + 1)] | length"),
                Str::lit("2"),
            ),
            (
                Str::lit("[(6000, 3) | (if true then f else 0 end)] | length"),
                Str::lit("2"),
            ),
            (
                Str::lit("[(6000, 3) | (try f catch -1) | . + 1]"),
                Str::lit("[1,1]"),
            ),
            (
                Str::lit("[(6000, 3) | (null // f)] | length"),
                Str::lit("2"),
            ),
            (Str::lit("[(6000, 3) | (. = f)] | length"), Str::lit("2")),
            (Str::lit("[(6000, 3) | first(f)] | length"), Str::lit("2")),
            (Str::lit("[(6000, 3) | f]"), Str::lit("[0,0]")),
            (
                Str::lit("[(6000, 3) | (select(true) | f)]"),
                Str::lit("[0,0]"),
            ),
            (
                Str::lit("[(6000, 3) | (if true then . else . end) | f]"),
                Str::lit("[0,0]"),
            ),
            (Str::lit("[(6000, 3) | (null // .) | f]"), Str::lit("[0,0]")),
            (
                Str::lit("[(6000, 3) | (try error(.) catch .) | f]"),
                Str::lit("[0,0]"),
            ),
            (Str::lit("6000 | try error(f) catch ."), Str::lit("0")),
            (
                Str::lit("try error({a: 6000} | (.a |= f)) catch ."),
                Str::lit("{\"a\":0}"),
            ),
            (
                Str::lit("[({a: 6000}, {a: 3}) | (try error(.) catch .) | (.a |= f)]"),
                Str::lit("[{\"a\":0},{\"a\":0}]"),
            ),
            (
                Str::lit("[{a: 6000} | (((if true then . else . end) | (.a |= f)), 1)]"),
                Str::lit("[{\"a\":0},1]"),
            ),
            (
                Str::lit("try error(6000 | [f as \u{24}x | \u{24}x]) catch ."),
                Str::lit("[0]"),
            ),
            (
                Str::lit("[(6000, 3) | (try error(.) catch .) | [f as \u{24}x | \u{24}x]]"),
                Str::lit("[[0],[0]]"),
            ),
            (
                Str::lit(
                    "try error(6000 | [if true then (f as \u{24}x | \u{24}x) else 0 end]) catch .",
                ),
                Str::lit("[0]"),
            ),
            (
                Str::lit("try error(6000 | [try (f as \u{24}x | \u{24}x) catch -1]) catch ."),
                Str::lit("[0]"),
            ),
            (
                Str::lit("try error(6000 | ((f as \u{24}x | \u{24}x) + 0 + 0)) catch ."),
                Str::lit("0"),
            ),
            (
                Str::lit("try error(6000 | {a: 1, b: (f as \u{24}x | \u{24}x)}) catch ."),
                Str::lit("{\"a\":1,\"b\":0}"),
            ),
            (
                Str::lit("try error([6000] | map(f as \u{24}x | \u{24}x)) catch ."),
                Str::lit("[0]"),
            ),
            (
                Str::lit("try error({a: 6000} | map(f as \u{24}x | \u{24}x)) catch ."),
                Str::lit("[0]"),
            ),
            (
                Str::lit("try error({a: 6000} | (.a | [f as \u{24}x | \u{24}x])) catch ."),
                Str::lit("[0]"),
            ),
        ];
        for (q, want) in tramp_cases.iter() {
            assert_eq!(
                &*run_filter(&rt::str_concat(df, q), "null", true)?,
                AsRef::<str>::as_ref(&want)
            );
        }
        assert_eq!(
            &*r2_msg(
                "def f(\u{24}n): if \u{24}n == 0 then 0 else 1 + f(\u{24}n - 1) end; f(10000)",
                "null"
            ),
            "recursion limit exceeded"
        );
        Ok(())
    });
}
