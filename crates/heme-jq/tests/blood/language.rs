use crate::support::*;
use heme_jq::ast::Bin;
use heme_jq::eval::binary;
use heme_jq::json::{decode_surrogate_pair, escape, is_high_surrogate, is_low_surrogate};
use heme_jq::parse::escape_run_end;
use heme_jq::value::eq as value_eq;

// bjq's jq-language contract: what each expression means, what bytes it writes, and which
// failures it raises. Cases are pinned to what jq 1.7/1.8 prints for the same query and input;
// jq's own bytes are the oracle. Fixtures live in test_support_tests.blood.

// --- Documents, fields, indexes, slices and iteration ---

const ACCESS: [(&str, &str, &str); 30] = [
    (".", r#"{"b":1,"a":[1,2]}"#, r#"{"b":1,"a":[1,2]}"#),
    (".a.b", r#"{"a":{"b":7}}"#, "7"),
    (r#"."a b""#, r#"{"a b":5}"#, "5"),
    (".a.z", r#"{"a":{"b":1}}"#, "null"),
    (".a", "null", "null"),
    (".a?", "5", ""),
    (".[1], .[-1], .[-2]", "[10,20,30]", "20\n30\n20"),
    (".[99], .[-99]", "[10,20,30]", "null\nnull"),
    (".[1.5]", "[10,20,30]", "20"),
    (".[]?", "3", ""),
    (".[1:3]", "[0,1,2,3,4]", "[1,2]"),
    (".[:2], .[3:], .[-2:]", "[0,1,2,3,4]", "[0,1]\n[3,4]\n[3,4]"),
    (".[-99:2], .[2:99]", "[0,1,2,3,4]", "[0,1]\n[2,3,4]"),
    (".[3:1]", "[0,1,2,3,4]", "[]"),
    (".[999999999999]", "[1,2,3]", "null"),
    (".[-999999999999]", "[1,2,3]", "null"),
    (".[1:999999999999]", "[1,2,3]", "[2,3]"),
    (".[-999999999999:]", "[1,2,3]", "[1,2,3]"),
    (".[1:3]", r#""abcdef""#, r#""bc""#),
    (".[-2:]", r#""abcdef""#, r#""ef""#),
    (".", r#""a\tb\u00e9\u0001""#, r#""a\tbé\u0001""#),
    (".", r#""\ud83d\ude00""#, r#""😀""#),
    (".items[]", r#"{"items":[1,2]}"#, "1\n2"),
    (".items[] | . * 2", r#"{"items":[1,2]}"#, "2\n4"),
    (".a.b[]", r#"{"a":{"b":[1,2]}}"#, "1\n2"),
    (".[] | . + 1", "[1,2]", "2\n3"),
    ("[[1,2]] | .[0].[1]", "null", "2"),
    (r#"{"a":[7]} | .a.[0]"#, "null", "7"),
    (r#"{"a":{"b":1}} | .a.["b"]"#, "null", "1"),
    (r#"[{"x":1}] | .[0].["x"]"#, "null", "1"),
];
#[test]
fn identity_fields_indexes_slices_and_iteration_match_jq() {
    big(|| {
        check_eval(ACCESS)?;
        assert!(
            run_filter(".", r#"{"b":1,"a":[1,2]}"#, false)?
                == "{\n  \"b\": 1,\n  \"a\": [\n    1,\n    2\n  ]\n}"
        );
        Ok(())
    })
}

const FLOW: [(&str, &str, &str); 16] = [
    (".a, .b", r#"{"a":1,"b":2}"#, "1\n2"),
    ("[.[] | . * 2]", "[1,2,3]", "[2,4,6]"),
    (".[] | select(. > 1, . > 2)", "[1,2,3]", "2\n3\n3"),
    ("{a, b: .x}", r#"{"a":1,"x":2}"#, r#"{"a":1,"b":2}"#),
    ("{(.k): .v}", r#"{"k":"name","v":9}"#, r#"{"name":9}"#),
    (
        r#"if . == 1 then "one" elif . == 2 then "two" else "many" end"#,
        "2",
        r#""two""#,
    ),
    (r#"if . == 2 then "y" end"#, "1", "1"),
    (r#"if . == 1 then "y" else empty end"#, "2", ""),
    (r#". // "fallback""#, "false", r#""fallback""#),
    (r#". // "fallback""#, "0", "0"),
    (r#"."a\(1)""#, r#"{"a1":99}"#, "99"),
    (r#"{"a\(1)"}"#, r#"{"a1":99}"#, r#"{"a1":99}"#),
    (".[empty]", "1", ""),
    (".[empty:1]", "1", ""),
    (".[1:empty]", "1", ""),
    (r#".["a":1]?"#, "[1,2]", ""),
];
const FLOW_NULL: [(&str, &str); 43] = [
    (r#"{"c d": 1}"#, r#"{"c d":1}"#),
    (r#"{"": 1}"#, r#"{"":1}"#),
    ("{a: (1,2)}", "{\"a\":1}\n{\"a\":2}"),
    (
        "{a: (1,2), b: (3,4)}",
        "{\"a\":1,\"b\":3}\n{\"a\":1,\"b\":4}\n{\"a\":2,\"b\":3}\n{\"a\":2,\"b\":4}",
    ),
    ("{a: 1, b: 2, a: 3}", r#"{"a":3,"b":2}"#),
    (
        "if (true, false) then 1 elif false then 2 else 3 end",
        "1\n3",
    ),
    (r#". // "fallback""#, r#""fallback""#),
    ("null // false // 3", "3"),
    ("(1,null,2) // 9", "1\n2"),
    ("1, 2 | . + 10", "11\n12"),
    ("1, 2, 3 | . * 10", "10\n20\n30"),
    ("[1, 2 | . + 1]", "[2,3]"),
    ("1 | ., . + 1 | . * 10", "10\n20"),
    ("{a: 1, b: 2}", r#"{"a":1,"b":2}"#),
    ("{a: 1, b: 2} | .a, .b", "1\n2"),
    ("{a: (1 | . + 1), b: 2}", r#"{"a":2,"b":2}"#),
    ("(1,2) + (10,20)", "11\n12\n21\n22"),
    (
        "(1,2) + (10,20) + (100,200)",
        "111\n112\n121\n122\n211\n212\n221\n222",
    ),
    ("(1/0) + empty", ""),
    ("(1/0) + 1 + empty", ""),
    ("{a: empty, b: (1/0)}", ""),
    ("{(empty): (1/0)}", ""),
    ("{a: (1,2), b: empty, c: (1/0)}", ""),
    (
        r#"1 < 2, 2 <= 2, "a" < "b", null < false"#,
        "true\ntrue\ntrue\ntrue",
    ),
    ("[] < {}, {} < []", "true\nfalse"),
    ("1 == 1.0, 1.10 == 1.1", "true\ntrue"),
    (r#"{"a":1,"b":2} == {"b":2,"a":1}"#, "true"),
    ("true and false, true or false", "false\ntrue"),
    ("false and (1/0)", "false"),
    ("null and (1/0)", "false"),
    ("true or (1/0)", "true"),
    ("0 or (1/0)", "true"),
    ("false and empty", "false"),
    ("true or empty", "true"),
    ("empty and (1/0)", ""),
    ("empty or (1/0)", ""),
    ("(false, true) and (true, false)", "false\ntrue\nfalse"),
    ("(true, false) or (true, false)", "true\ntrue\nfalse"),
    (
        r#""a\(1,2)b\(3,4)""#,
        "\"a1b3\"\n\"a2b3\"\n\"a1b4\"\n\"a2b4\"",
    ),
    (r#""a\(empty)b""#, ""),
    (r#""outer \("a\(1+2)b") end""#, r#""outer a3b end""#),
    ("([1,2],[10,20])[0,1]", "1\n10\n2\n20"),
    (r#".["a":"b"]"#, "null"),
];
#[test]
fn constructors_pipes_commas_comparisons_and_control_flow_match_jq() {
    big(|| {
        check_eval(FLOW)?;
        check_null(FLOW_NULL)?;
        Ok(())
    })
}

#[test]
fn object_values_take_jq_1_8_expressions_on_both_sides_of_a_pipe() {
    big(|| {
        expect_eval(
            "{total: .price * .qty, ok: .qty > 0}",
            r#"{"price":2,"qty":3}"#,
            r#"{"total":6,"ok":true}"#,
        )?;
        check_null([
            ("{a: 1 | . + 1, b: 2}", r#"{"a":2,"b":2}"#),
            ("{a: 1 + 2 | . * 3, b: .x // 4}", r#"{"a":9,"b":4}"#),
            (
                "{a: if . then 1 else 2 end, b: try error(3) catch .}",
                r#"{"a":2,"b":3}"#,
            ),
            ("{a: reduce (1,2) as $i (0; . + $i)}", r#"{"a":3}"#),
            (
                "[{a: foreach (1,2) as $i (0; . + $i)}]",
                r#"[{"a":1},{"a":3}]"#,
            ),
            ("{a: .x |= 1, b: 2?}", r#"{"a":{"x":1},"b":2}"#),
        ])?;
        Ok(())
    })
}

#[test]
fn an_odd_backslash_run_continues_a_comment_across_lf_or_crlf() {
    big(|| {
        for newline in ["\n", "\r\n"] {
            expect_eval(&format!("[1,#\\{}2,\n3]", newline), "null", "[1,3]")?;
            expect_eval(&format!("[1,#\\\\{}2,\n3]", newline), "null", "[1,2,3]")?;
            expect_eval(
                &format!("[1,#\\\\\\{}2,\\{}3,\n4]", newline, newline),
                "null",
                "[1,4]",
            )?;
        }
        expect_eval("[1,#\\\r2,\n3]", "null", "[1,3]")?;
        expect_eval("[1,#\\\n\n2]", "null", "[1,2]")?;
        expect_eval("1 #\\", "null", "1")?;
        check_cli([
            CliCase {
                stdin: "",
                flags: Flags::Null,
                filter: "1 + #a\\\nb\\\nc",
                rc: 3,
                out: "",
                err: Err::Contains("line 3:"),
            },
            CliCase {
                stdin: "",
                flags: Flags::Null,
                filter: "1 + #a\\\r\n",
                rc: 3,
                out: "",
                err: Err::Contains("line 1:"),
            },
        ])?;
        Ok(())
    })
}

#[test]
fn eof_points_to_the_comment_terminator_or_the_following_blank_line() {
    big(|| {
        // bjq appends one space per byte before the error: none for column 1, eight for column 9.
        assert!(r2_fault("1 + #\\\nabc\n\n", "null").path == " at <top-level>, line 3:\n");
        assert!(r2_fault("1 + #\\\nabc\r\n\n", "null").path == " at <top-level>, line 3:\n");
        assert!(r2_fault("1 + #abc\n\n", "null").path == " at <top-level>, line 2:\n");
        assert!(
            r2_fault("1 + #abc\n", "null").path == " at <top-level>, line 1:\n1 + #abc        "
        );
        assert!(
            r2_fault("1 + #abc\r\n", "null").path == " at <top-level>, line 1:\n1 + #abc\r        "
        );
        Ok(())
    })
}

const STRICT: [(&str, &str); 23] = [
    (
        "reduce range(93) as $_ (nan; [{foo:.}]) | [. < ., . <= ., . > ., . >= ., . == ., . != .]",
        "[true,true,false,false,true,false]",
    ),
    ("nan | [. == ., . != .]", "[false,true]"),
    (
        "[nan] as $a | [$a == $a, $a != $a, $a[0] == $a[0]]",
        "[true,false,false]",
    ),
    (
        "{x:[[nan]], y:[[nan]]} | [.x == .x, .x[0] == .x[0], .x == .y]",
        "[true,true,false]",
    ),
    (
        "[nan] | [(. | .) == ., ((. == .) == true) == true]",
        "[true,true]",
    ),
    ("[[nan] == [nan], {x:nan} == {x:nan}]", "[false,false]"),
    ("[nan, 1] | [.[] == .[]]", "[false,false,false,true]"),
    ("1 | [.x? == .x?]", "[]"),
    ("(1/0 // 2) + empty", ""),
    ("(1, 2) + (10, 20)", "11\n12\n21\n22"),
    ("(null // 1, 2) + (10, 20)", "11\n12\n21\n22"),
    ("((1/0 // 2) + empty) * 3", ""),
    ("((1/0 // 2) + 3/0) + empty", ""),
    ("((1/0 // 2) + empty) // 9", "9"),
    ("(((1/0 // 2) + empty) // 9) + 100", "109"),
    (
        "(((null // 2) + empty) // (8, 9)) + (10, 20)",
        "18\n19\n28\n29",
    ),
    ("((1/0 // 2) and empty) + empty", ""),
    (
        "(((1, 2) // 99) * (10, 20)) + (100, 200)",
        "110\n120\n120\n140\n210\n220\n220\n240",
    ),
    ("(((1/0 // 2) + empty) and 5) // 99", "99"),
    ("(((1/0 // 2) + empty) or 5) // 99", "99"),
    ("(((false and (1/0)) or true) and empty) // 42", "42"),
    ("[nan] as $a | (($a == $a) and true) and true", "true"),
    ("1 | ((.x? == .x?) and true) // 42", "42"),
];
#[test]
fn strict_binary_chains_and_shared_nan_equality_match_jq() {
    big(|| {
        check_null(STRICT)?;
        Ok(())
    })
}

// --- Values, collections and strings ---

const ENTRIES: [(&str, &str, &str); 21] = [
    ("length", r#""abcd""#, "4"),
    ("length", "-5", "5"),
    ("keys", r#"{"b":1,"a":2}"#, r#"["a","b"]"#),
    ("keys", "[5,6]", "[0,1]"),
    ("keys_unsorted", r#"{"b":1,"a":2}"#, r#"["b","a"]"#),
    ("type", "[]", r#""array""#),
    (r#"has("a"), has("z")"#, r#"{"a":1}"#, "true\nfalse"),
    ("map(.n)", r#"[{"n":1},{"n":2}]"#, "[1,2]"),
    ("map(type)", r#"{"a":1,"b":"x"}"#, r#"["number","string"]"#),
    (
        "to_entries",
        r#"{"b":2,"a":1}"#,
        r#"[{"key":"b","value":2},{"key":"a","value":1}]"#,
    ),
    (
        "to_entries | from_entries",
        r#"{"b":2,"a":1}"#,
        r#"{"b":2,"a":1}"#,
    ),
    (
        "from_entries",
        r#"[{"name":"c","value":3},{"Name":"d","Value":4}]"#,
        r#"{"c":3,"d":4}"#,
    ),
    ("from_entries", r#"[{"key":"a","":99}]"#, r#"{"a":null}"#),
    (
        "from_entries",
        r#"[{"key":"a","value":false,"":99}]"#,
        r#"{"a":false}"#,
    ),
    (
        "from_entries",
        r#"[{"key":"a","value":null,"Value":7}]"#,
        r#"{"a":null}"#,
    ),
    ("from_entries", r#"[{"key":"a","Value":7}]"#, r#"{"a":7}"#),
    ("from_entries", r#"[{"key":"a"}]"#, r#"{"a":null}"#),
    ("from_entries", r#"[{"key":"","value":1}]"#, r#"{"":1}"#),
    (
        "from_entries",
        r#"[{"key":false,"Key":"b","value":1}]"#,
        r#"{"b":1}"#,
    ),
    (
        "from_entries",
        r#"[{"key":null,"Key":"b","value":1}]"#,
        r#"{"b":1}"#,
    ),
    (
        "from_entries",
        r#"[{"key":"a","value":1},{"key":"b","value":2},{"key":"a","value":3}]"#,
        r#"{"a":3,"b":2}"#,
    ),
];
#[test]
fn length_keys_type_has_map_and_entries_match_jq() {
    big(|| {
        check_eval(ENTRIES)?;
        Ok(())
    })
}

/// jq 1.8 stops seeding last() with null, and add preserves single-element literal digits.
const COLLECT: [(&str, &str, &str); 30] = [
    (
        "sort",
        r#"[3,"a",[1],null,true,false,2]"#,
        r#"[null,false,true,2,3,"a",[1]]"#,
    ),
    ("unique", "[3,1,2,1,3]", "[1,2,3]"),
    (
        "unique",
        r#"[{"a":1},{"a":1},{"b":1}]"#,
        r#"[{"a":1},{"b":1}]"#,
    ),
    ("reverse", "[1,2,3]", "[3,2,1]"),
    ("add", "[1,2,3]", "6"),
    ("add", "[]", "null"),
    ("first, last", "[1,2,3]", "1\n3"),
    ("last(.[])", "[]", ""),
    ("last(.[] | select(. > 5))", "[1,9,2]", "9"),
    ("[last(.[])]", "[1,2]", "[2]"),
    ("add", "[-0.0]", "-0.0"),
    ("add", "[-0.0, -0.0]", "-0"),
    ("add", "[-0, -0]", "-0"),
    ("add(.[])", "[-0, -0]", "-0"),
    (".[0] + .[1]", "[-0, -0]", "-0"),
    (". - 0", "-0", "-0"),
    (
        "group_by(.k)",
        r#"[{"k":2,"v":1},{"k":1,"v":2},{"k":2,"v":3}]"#,
        r#"[[{"k":1,"v":2}],[{"k":2,"v":1},{"k":2,"v":3}]]"#,
    ),
    (
        "sort_by(.k)",
        r#"[{"k":2,"v":"a"},{"k":1,"v":"b"},{"k":2,"v":"c"}]"#,
        r#"[{"k":1,"v":"b"},{"k":2,"v":"a"},{"k":2,"v":"c"}]"#,
    ),
    (
        "unique_by(.k)",
        r#"[{"k":2,"v":"a"},{"k":1,"v":"b"},{"k":2,"v":"c"}]"#,
        r#"[{"k":1,"v":"b"},{"k":2,"v":"a"}]"#,
    ),
    ("min", "[1,1.0,2]", "1"),
    ("max", "[1,1.0,0]", "1.0"),
    (
        "min_by(.k)",
        r#"[{"k":1,"v":"a"},{"k":1,"v":"b"}]"#,
        r#"{"k":1,"v":"a"}"#,
    ),
    (
        "max_by(.k)",
        r#"[{"k":1,"v":"a"},{"k":1,"v":"b"}]"#,
        r#"{"k":1,"v":"b"}"#,
    ),
    ("first(.[] | 10 / .)", "[1, 0]", "10"),
    (
        "map_values(., .+10)",
        r#"{"a":1,"b":2}"#,
        r#"{"a":1,"b":2}"#,
    ),
    ("map_values(., .+10)", "[1,2]", "[1,2]"),
    ("map_values(empty)", r#"{"a":1,"b":2}"#, "{}"),
    (
        "tojson | fromjson",
        r#"{"a":[1,true,null]}"#,
        r#"{"a":[1,true,null]}"#,
    ),
    (
        "fromjson",
        r#""{\"a\":1,\"b\":2,\"a\":3}""#,
        r#"{"a":3,"b":2}"#,
    ),
    ("utf8bytelength", r#""hé😀""#, "7"),
];
const COLLECT_NULL: [(&str, &str); 27] = [
    ("last(empty)", ""),
    ("[last(empty)]", "[]"),
    ("first(empty)", ""),
    ("[first(empty)]", "[]"),
    ("last(1,2,3)", "3"),
    ("first(1,2,3)", "1"),
    ("[1.10] | add", "1.10"),
    ("[null, 1.10, null] | add", "1.10"),
    ("[1.10, 0] | add", "1.1"),
    ("[1e2] | add", "1E+2"),
    ("[-0.0, -0.0] | add", "0"),
    ("add((-0.0, -0.0))", "0"),
    (r#"[null, "ab", null, "cd"] | add"#, r#""abcd""#),
    ("[null, [1,2], null, [3]] | add", "[1,2,3]"),
    (
        r#"[{"a":1,"b":2}, null, {"b":9,"c":3}] | add"#,
        r#"{"a":1,"b":9,"c":3}"#,
    ),
    ("[true] | add", "true"),
    ("[null, null] | add", "null"),
    ("first(1, (1/0))", "1"),
    ("last(1, 2, 3)", "3"),
    ("1 | in([10,20])", "true"),
    (r#""a" | in(null)"#, "false"),
    ("[1] | inside([1,2])", "true"),
    ("[last(last(empty))]", "[]"),
    ("[last(null,empty)]", "[null]"),
    ("[last(1,2,false)]", "[false]"),
    ("[last(1,limit(0;2))]", "[1]"),
    ("[last(foreach range(5) as $x (0; .+$x))]", "[10]"),
];
#[test]
fn sort_unique_reverse_add_first_last_and_collections_match_jq() {
    big(|| {
        check_eval(COLLECT)?;
        check_null(COLLECT_NULL)?;
        Ok(())
    })
}

const IMPLODE: [(&str, &str, &str); 11] = [
    ("implode", "[55296]", r#""�""#),
    ("implode", "[57343]", r#""�""#),
    ("implode", "[65, 55296, 66]", r#""A�B""#),
    ("implode", "[-1]", r#""�""#),
    ("implode", "[1114112]", r#""�""#),
    ("implode", "[1e30]", r#""�""#),
    ("implode", "[-1e30]", r#""�""#),
    ("implode", "[1.5]", r#""\u0001""#),
    ("implode", "[-0.5]", r#""\u0000""#),
    ("implode", "[0]", r#""\u0000""#),
    ("implode", "[1114111]", r#""􏿿""#),
];
#[test]
fn implode_maps_surrogates_and_out_of_range_numbers_to_u_fffd() {
    big(|| {
        check_eval(IMPLODE)?;
        Ok(())
    })
}

const STRINGS: [(&str, &str, &str); 40] = [
    (r#"contains("bc")"#, r#""abcd""#, "true"),
    ("contains([2,3])", "[1,2,3,4]", "true"),
    (
        r#"contains({"a":{"b":1}})"#,
        r#"{"a":{"b":1,"c":2}}"#,
        "true",
    ),
    (
        r#"startswith("abc"), endswith("def")"#,
        r#""abcdef""#,
        "true\ntrue",
    ),
    (
        "ascii_downcase, ascii_upcase",
        r#""AbCé""#,
        "\"abcé\"\n\"ABCé\"",
    ),
    (r#"split(",")"#, r#""a,b,,c""#, r#"["a","b","","c"]"#),
    (r#"join("-")"#, r#"["x",1,null,true]"#, r#""x-1--true""#),
    ("startswith(empty)", r#""abc""#, ""),
    ("split(empty)", r#""a,b""#, ""),
    ("join(empty)", r#"["a","b"]"#, ""),
    (r#"startswith("a", "b")"#, r#""abc""#, "true\nfalse"),
    (
        r#"split(",", "b")"#,
        r#""a,b""#,
        "[\"a\",\"b\"]\n[\"a,\",\"\"]",
    ),
    (r#"join(",", "-")"#, r#"["a","b"]"#, "\"a,b\"\n\"a-b\""),
    ("contains([null])", "[1]", "false"),
    ("contains([null])", "[1,null]", "true"),
    (r#"contains({"a":null})"#, r#"{"a":1}"#, "false"),
    (r#"contains({"a":null})"#, r#"{"a":null}"#, "true"),
    (r#"contains(["a"])"#, "[1,2]", "false"),
    (r#"contains({"a":"x"})"#, r#"{"a":1}"#, "false"),
    ("has(-0.1)", "[10,20]", "true"),
    ("has(-0.5)", "[10,20]", "true"),
    ("has(-0.9)", "[10,20]", "true"),
    ("has(-0.1)", "[]", "false"),
    ("has(-1.0)", "[10,20]", "false"),
    ("has(-1)", "[10,20]", "false"),
    ("has(0)", "[10,20]", "true"),
    ("has(0.5)", "[10,20]", "true"),
    ("has(1.9)", "[10,20]", "true"),
    ("has(2)", "[10,20]", "false"),
    ("has(1e30)", "[10,20]", "false"),
    ("has(-1e30)", "[10,20]", "false"),
    ("contains(true)", "true", "true"),
    ("contains(false)", "false", "true"),
    ("contains([false])", "[true]", "false"),
    (r#"contains({"a":false})"#, r#"{"a":true}"#, "false"),
    ("contains(1)", "0", "false"),
    (r#"split(",")"#, r#""""#, "[]"),
    (r#"split("")"#, r#""""#, "[]"),
    (r#"split("")"#, r#""abc""#, r#"["a","b","c"]"#),
    (r#"split("")"#, r#""café🚀""#, r#"["c","a","f","é","🚀"]"#),
];
const STRINGS_NULL: [(&str, &str); 18] = [
    ("contains(null)", "true"),
    (r#""aaaa" | indices("aa")"#, "[0,1,2]"),
    (r#""héllo" | indices("l")"#, "[2,3]"),
    (
        r#""héllo" | [index("l"), rindex("l"), index("é"), rindex("o")]"#,
        "[2,3,1,4]",
    ),
    (
        r#""😀😁😀😁😀" | [indices("😀😁"), index("😀😁"), rindex("😀😁")]"#,
        "[[0,2],0,2]",
    ),
    (
        r#""ééé" | [indices("éé"), index("éé"), rindex("éé")]"#,
        "[[0,1],0,1]",
    ),
    (
        r#""a\u0000b\u0000a" | [indices("a"), indices("\u0000"), index("b"), rindex("a")]"#,
        "[[0,4],[1,3],2,4]",
    ),
    (
        r#"[("abc" | indices("")), ("abc" | index("")), ("abc" | rindex(""))]"#,
        "[[],null,null]",
    ),
    ("[1,2,1] | indices(1)", "[0,2]"),
    ("[1,2,3,1,2] | indices([1,2])", "[0,3]"),
    ("[1,2,3] | index(3), rindex(3)", "2\n2"),
    (r#""abc" | index("z")"#, "null"),
    (r#""foo.rb" | ltrimstr("foo.")"#, r#""rb""#),
    (r#""foo.rb" | rtrimstr(".rb")"#, r#""foo""#),
    (r#""foo" | ltrimstr("x")"#, r#""foo""#),
    (r#""  x  " | ltrim"#, r#""x  ""#),
    (r#""  x  " | rtrim"#, r#""  x""#),
    (r#""  x  " | ltrim | rtrim"#, r#""x""#),
];
#[test]
fn string_builtins_contains_and_has_match_jq() {
    big(|| {
        check_eval(STRINGS)?;
        check_null(STRINGS_NULL)?;
        Ok(())
    })
}

const CONV: [(&str, &str, &str); 25] = [
    ("tostring", r#"[1,"x"]"#, r#""[1,\"x\"]""#),
    ("tonumber", r#""1.5""#, "1.5"),
    (".[0.5:2.5]", "[0,1,2,3,4]", "[0,1,2]"),
    (".[-2.5:-0.5]", "[0,1,2,3,4]", "[2,3,4]"),
    (".[0.5:2.5]", r#""abcde""#, r#""abc""#),
    (".[-2.5:-0.5]", r#""héllo""#, r#""llo""#),
    (".[:-0.0]", r#""abc""#, r#""""#),
    (r#". as $i | "abc"[:$i]"#, "-0.0", r#""""#),
    (".[(1e309-1e309):2]", "[0,1,2,3]", "[0,1]"),
    (".[1:(1e309-1e309)]", "[0,1,2,3]", "[1,2,3]"),
    ("add", r#"{"a":1,"b":2,"c":3}"#, "6"),
    ("add", "{}", "null"),
    (r#"join(",")"#, r#"{"a":"x","b":null,"c":1}"#, r#""x,,1""#),
    (
        "from_entries",
        r#"{"x":{"key":"a","value":1},"y":{"name":"b","Value":2}}"#,
        r#"{"a":1,"b":2}"#,
    ),
    ("join(empty)", "123", ""),
    ("split(empty)", "123", ""),
    ("startswith(empty)", "123", ""),
    ("endswith(empty)", "123", ""),
    ("tonumber", r#""+1.5""#, "1.5"),
    ("tonumber", r#""01""#, "1"),
    ("tonumber", r#"".5""#, "0.5"),
    ("tonumber", r#""1.""#, "1"),
    ("tonumber | type", r#""NaN""#, r#""number""#),
    ("tonumber", r#""Infinity""#, "1.7976931348623157e+308"),
    ("tonumber", r#""-Infinity""#, "-1.7976931348623157e+308"),
];
const CONV_NULL: [(&str, &str); 11] = [
    ("tostring", r#""null""#),
    (r#""nan" | tonumber"#, "null"),
    (r#""nAn" | tonumber"#, "null"),
    (r#""-nan" | tonumber"#, "null"),
    (r#""NaN" | tonumber | type"#, r#""number""#),
    (r#""infinity" | tonumber"#, "1.7976931348623157e+308"),
    (r#""+inf" | tonumber"#, "1.7976931348623157e+308"),
    (r#""-Infinity" | tonumber"#, "-1.7976931348623157e+308"),
    (r#""sNaN0" | tonumber | type"#, r#""number""#),
    (r#"has("a")"#, "false"),
    ("has(0)", "false"),
];
#[test]
fn tostring_tonumber_float_slices_and_null_object_builtins_match_jq() {
    big(|| {
        check_eval(CONV)?;
        check_null(CONV_NULL)?;
        Ok(())
    })
}

const EQ: [(&str, &str, &str); 10] = [
    (r#". == {"a":1,"a":2}"#, r#"{"a":1,"a":2}"#, "true"),
    (r#". == {"a":2}"#, r#"{"a":1,"a":2}"#, "true"),
    (r#". == {"a":2}"#, r#"{"a":2,"a":1}"#, "false"),
    (r#". == {"b":3,"a":2}"#, r#"{"a":1,"a":2,"b":3}"#, "true"),
    (r#". == {"a":1,"a":1}"#, r#"{"a":1}"#, "true"),
    (". == .", r#"{"a":1,"a":2}"#, "true"),
    (r#". > {"a":2}"#, r#"{"a":1,"a":2}"#, "false"),
    (r#". < {"a":2}"#, r#"{"a":1,"a":2}"#, "false"),
    ("unique | length", r#"[{"a":1,"a":2},{"a":3},{"a":2}]"#, "2"),
    ("unique | length", r#"[{"a":2},{"a":3},{"a":1,"a":2}]"#, "2"),
];
#[test]
fn value_eq_and_value_cmp_are_reflexive_and_last_wins_on_duplicate_keys() {
    big(|| {
        check_eval(EQ)?;
        // Exercise indexed ObjAccum path (>= OBJ_MAP_THRESHOLD) with duplicate keys.
        let mut big_a = String::from(r#"{"k0":999"#);
        let mut big_b = String::from("{");
        for i in 0..40 {
            big_a.push_str(&format!(",\"k{}\":{}", i, i));
            if i > 0 {
                big_b.push(',')
            }
            big_b.push_str(&format!("\"k{}\":{}", i, i));
        }
        big_a.push('}');
        big_b.push('}');
        let va = decode_strict_str(&big_a)?;
        let vb = decode_strict_str(&big_b)?;
        assert!(value_eq(&va, &va));
        assert!(value_eq(&va, &vb));
        assert!(value_eq(&vb, &va));
        Ok(())
    })
}

const GROUP: [(&str, &str); 19] = [
    (
        r#"[{"k":"b"},{"k":"a"},{"k":"b"},{"k":"c"}] | group_by(.k) | map(map(.k))"#,
        r#"[["a"],["b","b"],["c"]]"#,
    ),
    (
        r#"[{"k":"b","n":1},{"k":"a","n":2},{"k":"b","n":3}] | group_by(.k) | map(map(.n))"#,
        "[[2],[1,3]]",
    ),
    (
        r#"[{"k":1},{"k":1.0},{"k":2}] | group_by(.k) | map(length)"#,
        "[2,1]",
    ),
    (
        r#"[{"k":"b"},{"x":1},{"k":"a"}] | group_by(.k)"#,
        r#"[[{"x":1}],[{"k":"a"}],[{"k":"b"}]]"#,
    ),
    ("[3,1,1,2] | group_by(.) | length", "3"),
    ("[1,2] | group_by(empty) | length", "1"),
    (
        r#"[{"k":"a","j":2},{"k":"a","j":1}] | group_by(.k, .j) | map(map(.j))"#,
        "[[1],[2]]",
    ),
    ("[] | group_by(.k)", "[]"),
    (
        "[range(40) | {k: (. % 3)}] | group_by(.k) | map(length)",
        "[14,13,13]",
    ),
    (
        r#"[range(60) | {k: ("k" + ((. % 7) | tostring))}] | group_by(.k) | map(length)"#,
        "[9,9,9,9,8,8,8]",
    ),
    (
        r#"[range(50) | {k: (if . % 2 == 0 then null else "x" end)}] | group_by(.k) | map(length)"#,
        "[25,25]",
    ),
    (
        "[range(200) | {k: (. % 5), n: .}] | group_by(.k) | map(map(.n)) | length",
        "5",
    ),
    (
        "[range(200) | {k: (. % 5), n: .}] | group_by(.k) | map(map(.n)) | .[0] | .[0:4]",
        "[0,5,10,15]",
    ),
    (
        "[range(40) | {k: (. % 3)}] | sort_by(.k) | map(.k) | length",
        "40",
    ),
    (
        "[range(40) | {k: (. % 3)}] | unique_by(.k) | map(.k)",
        "[0,1,2]",
    ),
    (
        "[range(40) | {k: (. % 3)}] | sort_by(.k) | map(.k) | .[0:3]",
        "[0,0,0]",
    ),
    (
        r#"[{"k":"b"},{"k":"a"},{"k":"b"}] | unique_by(.k) | map(.k)"#,
        r#"["a","b"]"#,
    ),
    (
        r#"[{"k":"b"},{"k":"a"},{"k":"a"}] | sort_by(.k) | map(.k)"#,
        r#"["a","a","b"]"#,
    ),
    (
        r#"[{"k":2,"n":"x"},{"k":1,"n":"y"},{"k":2,"n":"z"}] | group_by(.k) | map(map(.n))"#,
        r#"[["y"],["x","z"]]"#,
    ),
];
#[test]
fn group_by_unique_by_and_sort_by_stay_stable_across_sizes() {
    big(|| {
        check_null(GROUP)?;
        Ok(())
    })
}

// --- Numbers and their bytes ---

const ARITH: [(&str, &str, &str); 11] = [
    (". + [3]", "[1,2]", "[1,2,3]"),
    (r#". + "cd", . * 3"#, r#""ab""#, "\"abcd\"\n\"ababab\""),
    (r#". + {"b":2}"#, r#"{"a":1}"#, r#"{"a":1,"b":2}"#),
    (". - [1]", "[1,2,3,1]", "[2,3]"),
    (
        r#". * {"a":{"c":2}}"#,
        r#"{"a":{"b":1}}"#,
        r#"{"a":{"b":1,"c":2}}"#,
    ),
    (
        ". - [9007199254740992,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]",
        "[9007199254740992,9007199254740993,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]",
        "[9007199254740993]",
    ),
    (
        ". - ([9007199254740992 + 0] + [range(16)])",
        "[9007199254740992,9007199254740993,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]",
        "[]",
    ),
    (".[-9223372036854775808]", "[1,2,3]", "null"),
    (".[-9223372036854775808:]", "[1,2,3]", "[1,2,3]"),
    (".[:9223372036854775808]", "[1,2,3]", "[1,2,3]"),
    // GitHub issue #241: * / % associate left to right.
    ("10 / . * 3", "5", "6"),
];
const ARITH_NULL: [(&str, &str); 44] = [
    (
        "1 + 2 * 3, (1 + 2) * 3, 7 % 3, 7 / 2, -7 % 3, -7 / 2",
        "7\n9\n1\n3.5\n-1\n-3.5",
    ),
    ("1e30 % 3", "1"),
    ("-1e30 % 3", "-2"),
    ("-(1e30 % 3)", "-1"),
    ("5 % 1e30", "5"),
    ("(-6) % 3", "0"),
    ("-6 % 3", "0"),
    ("-(6 % 3)", "-0"),
    ("1 / 3", "0.3333333333333333"),
    ("0.1 + 0.2", "0.30000000000000004"),
    ("1e16 * 1", "1e+16"),
    ("([range(20)] + [20, 21]) - [range(20)]", "[20,21]"),
    (
        r#"[0, 1.0, 1e0, -0, 1.5, 2, null, true, false, "a", "b", [1], {"k":1}, 99, 100, 101] - ([range(18)] + [null, true, "a"])"#,
        r#"[1.5,false,"b",[1],{"k":1},99,100,101]"#,
    ),
    (
        "[-5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11] - ([range(-5; 12; 2)] + [range(100; 108)])",
        "[-4,-2,0,2,4,6,8,10]",
    ),
    (
        r#"([range(30)] + [null, true, "foobar"]) | contains([range(0; 30; 2)] + [null, true, 1.0, -0])"#,
        "true",
    ),
    ("[range(30)] | contains([range(0; 30; 2)] + [999])", "false"),
    ("[range(30)] | contains([range(0; 30; 2)] + [nan])", "false"),
    (
        r#"([range(20)] + ["foobar"]) | contains([range(16)] + ["bar"])"#,
        "true",
    ),
    (
        "[9007199254740992,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15] | contains([9007199254740993,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15])",
        "false",
    ),
    (
        "([9007199254740992 + 0] + [range(16)]) | contains([9007199254740993,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15])",
        "true",
    ),
    (
        "([range(20)] + [1.5]) | contains([range(16)] + [1.5])",
        "true",
    ),
    ("-(-3)", "3"),
    ("-(-3.5)", "3.5"),
    ("(-3 | length)", "3"),
    ("(-3.7 | length)", "3.7"),
    ("-(-7) % 3", "1"),
    ("-9223372036854775808 % -1", "0"),
    (r#""" * 1e20"#, r#""""#),
    (r#""x" * -1"#, "null"),
    (r#""x" * 0"#, r#""""#),
    (r#""ab" * 2"#, r#""abab""#),
    // repeat_str guards huge float counts without fptosi overflow.
    (r#""" * 1e30"#, r#""""#),
    (r#""a" * 0.9"#, r#""""#),
    (r#""a" * -1e30"#, "null"),
    // GitHub issue #241: * / % associate left to right.
    ("16/4/2", "2"),
    ("7 % 4 * 2", "6"),
    ("6 / 3 * 2", "4"),
    ("6 * 3 / 2", "9"),
    ("12 / 2 % 4", "2"),
    ("12 % 5 / 2", "1"),
    ("6 / -3 / 2", "-1"),
    ("6 * -3 / 2", "-9"),
    ("-6 / 3 * 2", "-4"),
    ("24 % 7 * 2", "6"),
];
#[test]
fn arithmetic_remainder_precedence_wide_arrays_and_2_53_boundary_match_jq() {
    big(|| {
        check_eval(ARITH)?;
        check_null(ARITH_NULL)?;
        let (nan_val, one_val) = (Value::Num(f64::NAN), Value::Int(1));
        assert!(
            binary(Bin::Mod, nan_val.clone(), one_val.clone())?
                .as_f64()
                .unwrap()
                .is_nan()
        );
        assert!(
            binary(Bin::Mod, one_val, nan_val)?
                .as_f64()
                .unwrap()
                .is_nan()
        );
        Ok(())
    })
}

/// Written numbers keep their digits; exponents follow decNumber's 999999999 cap and subnormal rounding.
const NUMFMT: [(&str, &str, &str); 37] = [
    (".", "1.10", "1.10"),
    (".", "3.000", "3.000"),
    (".", "-0", "-0"),
    (".", "1e2", "1E+2"),
    (".", "1.10e2", "110"),
    (".", "1.2300e-5", "0.000012300"),
    (".", "1e400", "1E+400"),
    (".", "9007199254740993", "9007199254740993"),
    (".", "0.5e1", "5"),
    (".", "0.05e1", "0.5"),
    (".", "0.10e1", "1.0"),
    (".", "0.0e0", "0.0"),
    (".", "-0.0e0", "-0.0"),
    (".", "0e-100", "0E-100"),
    (".", "123.456e2", "12345.6"),
    (".", "1e+10000000", "1E+10000000"),
    (".", "1e-10000000", "1E-10000000"),
    (".", "1e999999999", "1E+999999999"),
    (".", "0.1e1000000000", "1E+999999999"),
    (".", "1e1000000000", "1.7976931348623157e+308"),
    (".", "-1e1000000000", "-1.7976931348623157e+308"),
    (".", "0e1000000000", "0E+999999999"),
    (".", "1e100000000000000000000", "1.7976931348623157e+308"),
    (".", "1e+0000000000000002", "1E+2"),
    (".", "1e-1147483646", "1E-1147483646"),
    (".", "123e-1147483646", "1.23E-1147483644"),
    (".", "123e-1147483647", "1.2E-1147483645"),
    (".", "123e-1147483648", "1E-1147483646"),
    (".", "4e-1147483647", "0E-1147483646"),
    (".", "5e-1147483647", "1E-1147483646"),
    (".", "15e-1147483647", "2E-1147483646"),
    (".", "25e-1147483647", "3E-1147483646"),
    (".", "95e-1147483647", "1.0E-1147483645"),
    (".", "995e-1147483647", "1.00E-1147483644"),
    (".", "1e-999999999999999999999", "0E-1147483646"),
    (".", "-1e-999999999999999999999", "-0E-1147483646"),
    (".", "0e-999999999999999999999", "0E-1147483646"),
];
#[test]
fn written_numbers_exponents_and_decnumber_underflow_match_jq() {
    big(|| {
        check_eval(NUMFMT)?;
        Ok(())
    })
}

/// Two literals compare as exact decimals; computed operands round through f64. Tiny fractions (< 1e-6) format as E-7+.
const DEC: [(&str, &str, &str); 11] = [
    (". == 0", "-0", "true"),
    (".[0] == .[1]", "[-0,0]", "true"),
    (". == -0", "-0", "true"),
    (".", "0.0000001", "1E-7"),
    (".", "0.0000000", "0E-7"),
    (".", "-0.0000000", "-0E-7"),
    (".", "0.00000010", "1.0E-7"),
    (".", "0.000001", "0.000001"),
    ("sort", "[-1e309, -1e310]", "[-1E+310,-1E+309]"),
    ("-.a % 3", r#"{"a":6}"#, "0"),
    ("-(.a % 3)", r#"{"a":6}"#, "-0"),
];
const DEC_NULL: [(&str, &str); 34] = [
    ("9007199254740993 == 9007199254740992", "false"),
    ("01", "1"),
    ("00", "0"),
    ("01.5", "1.5"),
    ("00.0", "0.0"),
    // jq 1.8 prints a negated zero query literal as 0 (jq 1.7 printed -0).
    ("-00", "0"),
    ("9007199254740992 == 9007199254740993.0", "false"),
    ("1e309 == 1e310", "false"),
    ("1e-400 == 0", "false"),
    ("1.00000000000000001 == 1.00000000000000002", "false"),
    ("1e309 == 1e308 * 2", "true"),
    ("9007199254740993 == 9007199254740992 + 0", "true"),
    ("1e1000000000 == 1e2000000000", "true"),
    ("5e-1147483647 == 1e-1147483646", "true"),
    ("1e-1147483647 == 0", "true"),
    ("-1e-400 < 0", "true"),
    ("-1e-400 == 0", "false"),
    ("-1e-400 < 1e-400", "true"),
    ("-1e-1147483647 == 0", "true"),
    ("-1e-1147483647 < 0", "false"),
    ("-5e-1147483647 < 0", "true"),
    ("-5e-1147483647 == -1e-1147483646", "true"),
    // Unary minus binds tighter than * / % (jq 1.8).
    ("6 / -3 * 2", "-4"),
    ("6 / -(3 * 2)", "-1"),
    ("6 / -3 % 2", "0"),
    ("(-1e30) % 3", "-2"),
    ("(-9223372036854775808) % 2", "0"),
    ("(-9223372036854775808) % 3", "-2"),
    ("(-9223372036854775808) % -1", "0"),
    ("(1e309 - 1e309) % 1", "null"),
    ("(1e309 - 1e309) % 1 | type", r#""number""#),
    ("(1e309 - 1e309) == (1e309 - 1e309)", "false"),
    ("[1, -1e309, 1e309 - 1e309, 0] | sort", "[null,-1E+309,0,1]"),
    (
        "[1e309 - 1e309, 1e309 - 1e309, 1] | unique",
        "[null,null,1]",
    ),
];
#[test]
fn exact_decimal_comparison_tiny_fractions_and_i64_min_mod_match_jq() {
    big(|| {
        check_eval(DEC)?;
        check_null(DEC_NULL)?;
        let fmt = fmt(true, false);
        assert!(run_doc_bytes(".", b"0.0000001", fmt, Style::Json)? == "1E-7\n");
        assert!(run_doc_bytes(".x", b"{\"x\":0.0000001}", fmt, Style::Json)? == "1E-7\n");
        assert!(run_doc_bytes("add", b"[0.0000001]", fmt, Style::Json)? == "1E-7\n");
        assert!(
            run_doc_bytes(
                "select(.x == 123.0000000000000001)",
                b"{\"x\":123}",
                fmt,
                Style::Json
            )? == ""
        );
        assert!(
            run_doc_bytes(
                "select(.x == 0.1)",
                b"{\"x\":0.1000000000000000001}",
                fmt,
                Style::Json
            )? == ""
        );
        assert!(
            run_doc_bytes("select(.x == 0.1)", b"{\"x\":0.10}", fmt, Style::Json)?
                == "{\"x\":0.10}\n"
        );
        Ok(())
    })
}

/// jq 1.8 abs and unary minus keep lexical digits (e.g. trailing zeros, where jq 1.7 printed -12.5) and never add a sign to a literal zero.
const SIGN: [(&str, &str, &str); 29] = [
    ("length", "-0", "0"),
    ("length", "-0.0", "0.0"),
    ("length", "-12.50", "12.50"),
    ("abs", "0.0", "0.0"),
    ("abs", "-0.0", "-0.0"),
    ("abs", "-0e5", "-0E+5"),
    ("abs", "-12.50", "12.50"),
    ("abs", "-1e-400", "1E-400"),
    ("abs", "-1e309", "1E+309"),
    ("abs", "-1e-1147483647", "-0E-1147483646"),
    ("abs", "-5e-1147483647", "1E-1147483646"),
    ("-.", "12.50", "-12.50"),
    ("-.", "-12.50", "12.50"),
    ("-.", "1e3", "-1E+3"),
    ("-.", "1.0e3", "-1.0E+3"),
    ("-.", "1e-3", "-0.001"),
    ("-.", "100", "-100"),
    (
        "-.",
        "123456789012345678901234567890",
        "-123456789012345678901234567890",
    ),
    ("-.", "0", "0"),
    ("-.", "-0", "0"),
    ("-.", "0.0", "0.0"),
    ("-.", "-0.0", "0.0"),
    ("-.", "0.00", "0.00"),
    ("-.", "0e5", "0E+5"),
    ("-.", "-0e5", "0E+5"),
    ("-. | -.", "12.50", "12.50"),
    ("-.", "4e-1147483647", "0E-1147483646"),
    ("-.", "-4e-1147483647", "0E-1147483646"),
    ("-.", "5e-1147483647", "-1E-1147483646"),
];
const SIGN_NULL: [(&str, &str); 30] = [
    ("(-0) | length", "0"),
    ("(-0.0) | length", "0.0"),
    ("((0 * -1) | length)", "0"),
    ("(-1e309) | length", "1E+309"),
    ("((-1e308 * 10) | length)", "1.7976931348623157e+308"),
    ("(1e308 * 10) - (1e308 * 10)", "null"),
    ("(1e308 * 10) + (-1e308 * 10)", "null"),
    ("(1e308 * 10) * 0", "null"),
    ("(1e308 * 10) / (1e308 * 10)", "null"),
    ("1e309 == (1e309 * 1)", "true"),
    ("(-1e309) == (-1e308 * 10)", "true"),
    ("(1e308 * 10) == (1e308 * 100)", "true"),
    ("(1e308 * 10) == 1.7976931348623157e+308", "false"),
    ("1e309 > 1.7976931348623157e+308", "true"),
    ("-1e309 < -1.7976931348623157e+308", "true"),
    ("1e308 * 10", "1.7976931348623157e+308"),
    ("-(1e308 * 10)", "-1.7976931348623157e+308"),
    ("1 / (1e308 * 10)", "0"),
    ("1 / (-1e308 * 10)", "-0"),
    ("0.0 | abs", "0.0"),
    ("1.50 | abs", "1.50"),
    ("1e2 | abs", "1E+2"),
    ("-0.0 | abs", "0.0"),
    ("-100.0 | abs", "100.0"),
    ("(0 * -1) | abs", "-0"),
    ("1 + 1 | -.", "-2"),
    ("-(0)", "0"),
    ("-0.0 | [abs, floor, ceil, round]", "[0.0,0,0,0]"),
    ("(1 - 1) | -.", "-0"),
    ("(0 * -1) | -.", "0"),
];
#[test]
fn length_0_normalization_inf_nan_abs_and_unary_minus_match_jq() {
    big(|| {
        check_eval(SIGN)?;
        check_null(SIGN_NULL)?;
        Ok(())
    })
}

// --- Query syntax and parser limits ---

const SYNTAX: [(&str, &str, &str); 24] = [
    (".[1e2]", "[10,20,30]", "null"),
    (".[-1.5]", "[10,20,30]", "30"),
    (".[-0.5]", "[10,20,30]", "10"),
    (r#"."café""#, r#"{"café":9}"#, "9"),
    (".[1:3]?", "[1,2,3,4]", "[2,3]"),
    (".[:2]?", "[1,2,3,4]", "[1,2]"),
    (".[2:]?", "[1,2,3,4]", "[3,4]"),
    (".[1:3]?", r#""abcd""#, r#""bc""#),
    (".[1:3]?", "42", ""),
    (".[1:3]?", r#"{"a":1}"#, ""),
    (r#".[1:3]? // "nope""#, "42", r#""nope""#),
    ("(.a)?", "42", ""),
    ("(.[0])?", "42", ""),
    ("(.a)?", r#"{"a":1}"#, "1"),
    ("(1/0)?", "42", ""),
    ("(1, .a, 2)?", "42", "1"),
    ("(.a, 1)?", "42", ""),
    ("(.a) ?", "42", ""),
    ("((.a)?)?", "42", ""),
    (r#"(.a)? // "fallback""#, "42", r#""fallback""#),
    ("(.a)? | length", r#"{"a":[1,2]}"#, "2"),
    ("(.a)? | length", "42", ""),
    (".[.5]", "[10,20]", "10"),
    ("{a,}", r#"{"a":7}"#, r#"{"a":7}"#),
];
const SYNTAX_NULL: [(&str, &str); 15] = [
    ("1.", "1"),
    ("0.", "0"),
    ("1. + 2", "3"),
    ("[1., 2.]", "[1,2]"),
    ("1.e2", "1E+2"),
    (r#""café""#, r#""café""#),
    (r#""😀x""#, r#""😀x""#),
    (".[1:3]?", "null"),
    (".5", "0.5"),
    ("-.5", "-0.5"),
    (".50", "0.50"),
    (".5e2", "5E+1"),
    ("[.5, .25]", "[0.5,0.25]"),
    (r#"{"a":1,}"#, r#"{"a":1}"#),
    (r#"{"a":1, "b":2, }"#, r#"{"a":1,"b":2}"#),
];
#[test]
fn loose_syntax_optional_slices_leading_dot_floats_and_shorthand_match_jq() {
    big(|| {
        check_eval(SYNTAX)?;
        check_null(SYNTAX_NULL)?;
        eval_with_var("{$x, b: 2,}", "x", "hi", r#"{"x":"hi","b":2}"#)?;
        eval_with_var("{$k: 9}", "k", "dyn", r#"{"dyn":9}"#)?;
        Ok(())
    })
}

/// jq 1.8.2 decodes lone low surrogates to U+FFFD and rejects unpaired high surrogates with rc=3.
const QSTR_SURR: [(&str, &str); 5] = [
    (r#""\uDC00\u0041""#, r#""�A""#),
    (r#""\uDC00\uD83D\uDE00""#, r#""�😀""#),
    (r#""\uDFFF""#, r#""�""#),
    (r#""\uDC00\(1)""#, r#""�1""#),
    (r#""\\uD800""#, r#""\\uD800""#),
];
const QSTR_SURR_BAD: [&str; 9] = [
    r#""\uD800\u0041""#,
    r#""\uD800\uD800\uDC00""#,
    r#""\uD800\uD801""#,
    r#""\uD800""#,
    r#""\uD800\uZZZZ""#,
    r#""\uD800\uDC0Z""#,
    r#""\uD800\u12""#,
    r#""\uD800\(1)""#,
    r#""abc\uD800xyz""#,
];
#[test]
fn query_string_surrogates_and_escape_offsets_match_jq() {
    big(|| {
        check_null(QSTR_SURR)?;
        // The escape's letter is at 2; the decoder may read no further than the end of the run.
        let s_bad = r#""\uD800\u123é""#.as_bytes();
        let end_bad = escape_run_end(s_bad, 1);
        assert!(end_bad == 13);
        assert!(escape(&s_bad[2..end_bad], &mut vec![]).is_err());
        let s_ok = r#""\uD800\uDC00\u123é""#.as_bytes();
        let end_ok = escape_run_end(s_ok, 1);
        assert!(end_ok == 19);
        let mut out_ok = vec![];
        escape(&s_ok[2..end_ok], &mut out_ok).unwrap();
        assert!(out_ok == "𐀀".as_bytes());
        {
            for q in QSTR_SURR_BAD {
                let (rc, out, err) = cli_text("", ["-cn", q])?;
                assert!(
                    rc == 3
                        && out == ""
                        && err.contains(r#"Invalid \uXXXX\uXXXX surrogate pair escape"#)
                );
            }
            let (rc_mid, _, err_mid) = cli_text("", ["-cn", r#""abc\uD800xyz""#])?;
            assert!(rc_mid == 3 && err_mid.contains(r#"Invalid \uXXXX\uXXXX surrogate pair escape at line 1, column 8 (while parsing '"\uD800"')"#) && err_mid.contains(" at <top-level>, line 1:"));
            let (rc_hex, _, err_hex) = cli_text("", ["-cn", r#""\uD80Z""#])?;
            assert!(rc_hex == 3 && err_hex.contains(r#"Invalid characters in \uXXXX escape at line 1, column 8 (while parsing '"\uD80Z"')"#));
            let (rc_short, _, err_short) = cli_text("", ["-cn", r#""\u12""#])?;
            assert!(
                rc_short == 3
                    && err_short.contains(
                        r#"Invalid \uXXXX escape at line 1, column 6 (while parsing '"\u12"')"#
                    )
            );
            let (rc_ishort, _, err_ishort) = cli_text("", ["-cn", r#""\u12\(1)""#])?;
            assert!(
                rc_ishort == 3
                    && err_ishort.contains(
                        r#"Invalid \uXXXX escape at line 1, column 6 (while parsing '"\u12"')"#
                    )
            );
        }
        Ok(())
    })
}

#[test]
fn flat_chains_over_64_items_compile_and_deep_nesting_is_refused() {
    big(|| {
        let mut arr = String::from("[");
        for i in 1..201 {
            if i > 1 {
                arr.push(',')
            }
            arr.push_str(&(i).to_string());
        }
        arr.push(']');
        assert!(run_filter(arr.concat(" | length"), "null", true)? == "200");
        assert!(run_filter(wrap_query("", "1", " + 1", 119), "null", true)? == "120");
        assert!(run_filter(wrap_query("", ".", " | . + 1", 100), "0", true)? == "100");
        let mut if_q = String::from("if . == 0 then 0");
        for i in 1..80 {
            if_q.push_str(" elif . == ");
            if_q.push_str(&(i).to_string());
            if_q.push_str(" then ");
            if_q.push_str(&(i * 10).to_string());
        }
        if_q.push_str(" else -1 end");
        assert!(run_filter(if_q, "75", true)? == "750");
        assert!(run_filter(wrap_query(".a", "", "", 80), "null", true)? == "null");
        assert!(!refuses(wrap_query("[", "1", "]", 64), "null"));
        assert!(fault_kind(wrap_query("[", "1", "]", 65), "null") == Kind::Compile);
        assert!(fault_kind(wrap_query("(", ".", ")", 65), "1") == Kind::Compile);
        assert!(fault_kind(wrap_query("{a:", "1", "}", 65), "null") == Kind::Compile);
        assert!(run_filter(wrap_query("", "(1)", " + (1)", 100), "null", true)? == "101");
        assert!(fault_kind(wrap_query("-", "1", "", 200), "null") == Kind::Compile);
        assert!(fault_kind(wrap_query("(", ".", ")", 200), "1") == Kind::Compile);
        Ok(())
    })
}

// --- Variables, defs, reduce and foreach ---

/// jq 1.8: `as` is looser than +/*/= and tighter than `,`; foreach's source is a whole expression (jq 1.7 requires parens), and INIT runs before PATTERN is bound.
const BIND: [(&str, &str, &str); 27] = [
    (".a as $x | $x, [$x]", r#"{"a":7}"#, "7\n[7]"),
    (". as $x | . as $y | [$x,$y]", "1", "[1,1]"),
    (".a as {b: $v} | $v", r#"{"a":{"b":3}}"#, "3"),
    (". as [$a,$b,$c] | [$c,$b,$a]", "[1,2]", "[null,2,1]"),
    (
        ". as {a: [$x, {b: $y}]} | [$x,$y]",
        r#"{"a":[1,{"b":2}]}"#,
        "[1,2]",
    ),
    (". as {$a,$b} | [$a,$b]", r#"{"a":1,"b":2}"#, "[1,2]"),
    (". as {a: $v, $b} | [$v,$b]", r#"{"a":1,"b":2}"#, "[1,2]"),
    (".a as $x | .b as $x | $x", r#"{"a":1,"b":2}"#, "2"),
    (". as $x | [$x, (1 as $x | $x), $x]", "7", "[7,1,7]"),
    (".[] as $x | [$x, $x*2]", "[1,2]", "[1,2]\n[2,4]"),
    (
        ". as $x | {v: $x, w: [$x]}",
        r#"{"k":1}"#,
        r#"{"v":{"k":1},"w":[{"k":1}]}"#,
    ),
    ("[.[] | . as $v | $v + 1]", "[1,2]", "[2,3]"),
    (".a as $y | {$y}", r#"{"a":9}"#, r#"{"y":9}"#),
    (". as {a: $x} | $x", "{}", "null"),
    (". as [$a] | $a", "[]", "null"),
    (".[]? as $x | $x", "5", ""),
    (r#". as $x | "v=\($x)""#, r#"{"k":1}"#, r#""v={\"k\":1}""#),
    ("reduce .[] as $x (0; .+$x)", "[1,2,3]", "6"),
    ("reduce .[] as [$a,$b] (0; .+$a+$b)", "[[1,2],[3,4]]", "10"),
    (
        "reduce .[] as $x ({}; . + {($x|tostring): $x})",
        "[1,2]",
        r#"{"1":1,"2":2}"#,
    ),
    (
        "reduce .[] as {k: $k, v: $v} ({}; . + {($k): $v})",
        r#"[{"k":"a","v":1},{"k":"b","v":2}]"#,
        r#"{"a":1,"b":2}"#,
    ),
    ("reduce .[] as $x (0; .+$x) | . * 2", "[1,2]", "6"),
    ("foreach .[] as $x (0; .+$x)", "[1,2,3]", "1\n3\n6"),
    (
        "foreach .[] as $x (0; .+$x; [$x, .])",
        "[1,2]",
        "[1,1]\n[2,3]",
    ),
    (
        "foreach .[] as $x (0; .+$x) | select(. > 1)",
        "[1,2,3]",
        "3\n6",
    ),
    ("[foreach .[] as $x (0; .+$x)]", "[1,2]", "[1,3]"),
    (".a = 1 + 2 as $x | $x", r#"{"a":0}"#, r#"{"a":3}"#),
];
const BIND_NULL: [(&str, &str); 23] = [
    ("1 as $x | 2 as $x | $x", "2"),
    (r#""a\(1 as $x | $x)b""#, r#""a1b""#),
    ("reduce (1,2) as $x (0,100; .+$x)", "3\n103"),
    ("reduce (1,2,3) as $x (0; ., .+100)", "300"),
    ("reduce empty as $x (99; .+$x)", "99"),
    ("reduce (1,2) as $x (0; empty)", "null"),
    (
        "reduce (1,2) as $x (0; if $x==1 then empty else .+10 end)",
        "10",
    ),
    ("foreach (1,2) as $x (0,5; .+$x; .)", "1\n3\n6\n8"),
    ("foreach (1,2) as $x (0; .+$x, .*10)", "1\n0\n2\n0"),
    ("foreach empty as $x (0; .+$x)", ""),
    ("1 + 2 as $x | $x * 10", "30"),
    ("1, 2 as $x | $x * 10", "1\n20"),
    ("[1+2 as $x | $x]", "[3]"),
    (r#"("k"+"ey") as $x | $x"#, r#""key""#),
    ("10 as $x | reduce (1,2) as $x ($x; .+$x)", "13"),
    ("10 as $x | foreach (1,2) as $x ($x; .+$x)", "11\n13"),
    ("1 as $x | reduce (2,3) as $x ($x*10; .+$x)", "15"),
    ("10 as $x | foreach (1,2) as $x ($x; .+$x; $x)", "1\n2"),
    ("reduce 1+2 as $x (0; .+$x)", "3"),
    ("reduce (1+2) as $x (0; .+$x)", "3"),
    ("reduce 2*3 as $x (0; .+$x)", "6"),
    ("reduce -1 as $x (0; .+$x)", "-1"),
    ("foreach 1+2 as $x (0; .+$x)", "3"),
];
#[test]
fn as_bindings_destructuring_reduce_and_foreach_match_jq() {
    big(|| {
        check_eval(BIND)?;
        check_null(BIND_NULL)?;
        Ok(())
    })
}

const DEF: [(&str, &str); 20] = [
    (
        "def fact: if . <= 1 then 1 else . * ((. - 1) | fact) end; 5 | fact",
        "120",
    ),
    (
        "def fact($n): if $n <= 1 then 1 else $n * fact($n - 1) end; 0 | fact(6)",
        "720",
    ),
    ("def add($x): . + $x; 10 | add(1,2)", "11\n12"),
    ("def map2(f): [ .[] | f ]; [1,2,3] | map2(. * 2)", "[2,4,6]"),
    ("def twice(f): (f), (f); 3 | twice(. + 1)", "4\n4"),
    ("def sev: 7; def pick(f): f; 0 | pick(sev)", "7"),
    ("1 as $x | (def f: $x; 2 as $x | f)", "1"),
    ("[def f: 2; f, f]", "[2,2]"),
    ("def f: 1; 2 | def g: . + f; g", "3"),
    ("def a(f): def b: f; b; 5 | a(. + 1)", "6"),
    ("def f(a; b): a | b; 5 | f(. + 1; . * 2)", "12"),
    ("def f(g): [.[] | g]; [1,2,3] | f(select(. > 1))", "[2,3]"),
    ("1 | def inc: . + 1; inc", "2"),
    ("[1,2] | def arr: .; arr | length", "2"),
    ("def f: 1; def f(x): x + 10; [f, f(5)]", "[1,15]"),
    ("def f(x): x; def f: 1; [f, f(2)]", "[1,2]"),
    ("def f(x): x; def f: 1; f(2)", "2"),
    ("def first: 99; [first, first(10, 20)]", "[99,10]"),
    ("def first(x): x; first", "null"),
    (
        "def f($n): if $n <= 0 then 0 else 1 + f($n - 1) end; 0 | f(150)",
        "150",
    ),
];
#[test]
fn def_binds_recurses_resolves_by_arity_and_keeps_lexical_scope() {
    big(|| {
        check_null(DEF)?;
        Ok(())
    })
}

#[test]
fn infinite_and_runaway_recursion_stop_as_a_typed_fault() {
    big(|| {
        // Request the grown stack first so deep calls hit the typed cap instead of the guard page.
        {
            let stack_bytes = ensure_stack();
            assert!(fault_kind_deep("def f: f; f", "null", stack_bytes) == Kind::Runtime);
            assert!(
                fault_kind_deep(
                    "def f($n): if $n <= 0 then 0 else 1 + f($n - 1) end; 0 | f(5000)",
                    "null",
                    stack_bytes
                ) == Kind::Runtime
            );
        }
        Ok(())
    })
}

#[test]
fn recursion_reaches_jq_s_depths_then_stops_as_a_typed_fault() {
    big(|| {
        {
            let stack_bytes = ensure_stack();
            // 2048 calls of a bare (filter) parameter, 4096 of a value parameter, where the stack
            // can grow; both stay well inside the budget the cap was computed from.
            {
                assert!(
                    run_filter_deep(
                        "def f(n): if n <= 0 then 0 else f(n - 1) end; 0 | f(2000)",
                        "null",
                        true,
                        stack_bytes
                    )? == "0"
                );
                assert!(
                    run_filter_deep(
                        "def f($n): if $n <= 0 then 0 else f($n - 1) end; 0 | f(3000)",
                        "null",
                        true,
                        stack_bytes
                    )? == "0"
                );
            }
            assert!(
                fault_kind_deep(
                    "def f(n): if n <= 0 then 0 else f(n - 1) end; 0 | f(20000)",
                    "null",
                    stack_bytes
                ) == Kind::Runtime
            );
        }
        Ok(())
    })
}

/// Top-level foreach flushes earlier values before a later source, update, extract or branch faults.
const CLI_FOREACH: [CliCase; 7] = [
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: "foreach (1,(1/0)) as $x (0; .+$x)",
        rc: 5,
        out: "1\n",
        err: Err::Any,
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: "foreach (1,2) as $x (0; if $x==2 then 1/0 else .+$x end)",
        rc: 5,
        out: "1\n",
        err: Err::Any,
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: "foreach (1,2,3) as $x (0; .+$x; if $x==2 then 1/0 else . end)",
        rc: 5,
        out: "1\n",
        err: Err::Any,
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: "foreach (1,2,3) as $x (0; .+$x; .)",
        rc: 0,
        out: "1\n3\n6\n",
        err: Err::Any,
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: r#"foreach (0, 1) as $i ({a: 1, b: "x"}; .["k\($i)"] = $i; (.a, .b) + 1)"#,
        rc: 5,
        out: "2\n",
        err: Err::Contains("cannot be added"),
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: r#"foreach (0, 1) as $i ({a: 10}; .["k\($i)"] = $i; .[("a", 1)])"#,
        rc: 5,
        out: "10\n",
        err: Err::Contains("Cannot index object with number"),
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: r#"foreach (0, 1) as $i ({a: 10}; .["k\($i)"] = $i; has("a", 1))"#,
        rc: 5,
        out: "true\n",
        err: Err::Contains("Cannot check whether object has a number key"),
    },
];
#[test]
fn foreach_streams_its_source_update_extract_and_generator_order() {
    big(|| {
        check_cli(CLI_FOREACH)?;
        Ok(())
    })
}

// --- Paths, del and in-place updates ---

const ASSIGN: [(&str, &str, &str); 50] = [
    (".a = 5", r#"{"a":1}"#, r#"{"a":5}"#),
    (".a = (5,6)", r#"{"a":1}"#, "{\"a\":5}\n{\"a\":6}"),
    (".a = 5,6", r#"{"a":1}"#, "{\"a\":5}\n6"),
    (".a |= .+1", r#"{"a":1}"#, r#"{"a":2}"#),
    (".a |= empty", r#"{"a":1}"#, "{}"),
    (".a |= (1,2)", r#"{"a":1}"#, r#"{"a":1}"#),
    (".a |= (empty, 5)", r#"{"a":1}"#, r#"{"a":5}"#),
    (".a += 1", r#"{"a":1}"#, r#"{"a":2}"#),
    (".a += (1,2)", r#"{"a":10}"#, "{\"a\":11}\n{\"a\":12}"),
    (".a -= 1", r#"{"a":5}"#, r#"{"a":4}"#),
    (".a *= 2", r#"{"a":5}"#, r#"{"a":10}"#),
    (".a /= 2", r#"{"a":5}"#, r#"{"a":2.5}"#),
    (".a %= 2", r#"{"a":5}"#, r#"{"a":1}"#),
    (".a //= 7", r#"{"a":null}"#, r#"{"a":7}"#),
    (".a //= (7,8)", r#"{"a":null}"#, "{\"a\":7}\n{\"a\":8}"),
    (".a //= 9", r#"{"a":1}"#, r#"{"a":1}"#),
    (r#".a += "x""#, r#"{"a":"y"}"#, r#"{"a":"yx"}"#),
    (".a += [1]", r#"{"a":[2]}"#, r#"{"a":[2,1]}"#),
    (".a += {b:1}", r#"{"a":{"c":2}}"#, r#"{"a":{"c":2,"b":1}}"#),
    (".a.b.c = 1", "{}", r#"{"a":{"b":{"c":1}}}"#),
    (".[2] = 1", "[]", "[null,null,1]"),
    (".[-1] = 1", "[1,2]", "[1,1]"),
    ("(.a,.b) = 3", r#"{"a":1,"b":2}"#, r#"{"a":3,"b":3}"#),
    ("(.a,.b) += 1", r#"{"a":1,"b":10}"#, r#"{"a":2,"b":11}"#),
    (
        "(.a,.c) += (1,2)",
        r#"{"a":1,"b":10,"c":100}"#,
        "{\"a\":2,\"b\":10,\"c\":101}\n{\"a\":3,\"b\":10,\"c\":102}",
    ),
    (
        "(.a,.c) //= (7,8)",
        r#"{"a":1,"c":null}"#,
        "{\"a\":1,\"c\":7}\n{\"a\":1,\"c\":8}",
    ),
    (".[] |= .+1", "[1,2]", "[2,3]"),
    (".[] = 9", "[1,2]", "[9,9]"),
    (".[] |= empty", "[1,2]", "[]"),
    (
        ".[] |= (if . == 2 then empty else . end)",
        "[1,2,3]",
        "[1,3]",
    ),
    (".a = .b", r#"{"a":1,"b":2}"#, r#"{"a":2,"b":2}"#),
    (
        ".a = (.b,.c)",
        r#"{"a":1,"b":2,"c":3}"#,
        "{\"a\":2,\"b\":2,\"c\":3}\n{\"a\":3,\"b\":2,\"c\":3}",
    ),
    (".a = null", r#"{"a":1}"#, r#"{"a":null}"#),
    ("empty = 1", r#"{"a":1}"#, r#"{"a":1}"#),
    ("empty = (1,2)", r#"{"a":1}"#, "{\"a\":1}\n{\"a\":1}"),
    (".a.b += 1", "{}", r#"{"a":{"b":1}}"#),
    (
        "to_entries | .[] |= (.value *= 10)",
        r#"{"a":1}"#,
        r#"[{"key":"a","value":10}]"#,
    ),
    (".[1:2] = [9]", "[1,2,3]", "[1,9,3]"),
    (".[1:3] |= map(. * 10)", "[1,2,3,4]", "[1,20,30,4]"),
    (".a[1:2] = [9]", r#"{"a":[1,2,3]}"#, r#"{"a":[1,9,3]}"#),
    (
        r#".. |= (if type == "number" then . + 1 else . end)"#,
        r#"{"a":[1,2]}"#,
        r#"{"a":[2,3]}"#,
    ),
    (
        r#"(.. | select(type == "number")) |= . * 2"#,
        r#"{"a":[1,2]}"#,
        r#"{"a":[2,4]}"#,
    ),
    (
        "reduce .[] as $x ({}; .[$x] = true)",
        r#"["a","b"]"#,
        r#"{"a":true,"b":true}"#,
    ),
    (".[] |= (. + 1)", "[1,2,3]", "[2,3,4]"),
    (".[] += 1", "[1,2,3]", "[2,3,4]"),
    (".[] = 7", "[1,2]", "[7,7]"),
    (".[] |= (. * 2) | length", "[1,2,3]", "3"),
    (".[] |= empty", "[1,2,3]", "[]"),
    (".[] |= empty | length", "[1,2,3]", "0"),
    (".[] |= (., . + 10)", "[1,2]", "[1,2]"),
];
const ASSIGN_NULL: [(&str, &str); 26] = [
    (".a[2] = 1", r#"{"a":[null,null,1]}"#),
    (r#"{"a":1,"b":2} | .[] |= (. + 1)"#, r#"{"a":2,"b":3}"#),
    (r#"{"z":1,"a":2} | .[] |= (. * 2)"#, r#"{"z":2,"a":4}"#),
    (
        r#"{"a":[1,2],"b":3} | .a[] |= (. * 2)"#,
        r#"{"a":[2,4],"b":3}"#,
    ),
    ("[] | .[] |= (. + 1)", "[]"),
    ("{} | .[] |= (. + 1)", "{}"),
    (r#"{"a":1,"b":2} | .[] |= empty"#, "{}"),
    (r#"{"a":[1,2],"b":3} | .a[] |= empty"#, r#"{"a":[],"b":3}"#),
    (r#"{"a":1,"b":2} | .a |= empty"#, r#"{"b":2}"#),
    (r#"{"a":{"b":1,"c":2}} | .a.b |= empty"#, r#"{"a":{"c":2}}"#),
    ("[1,2,3] | .[1] |= empty", "[1,3]"),
    ("[1,2,3] | (.[0],.[1]) |= empty", "[3]"),
    (r#"{"a":1,"b":2} | (.a,.b) |= empty"#, "{}"),
    ("[[1,2],[3]] | .[] |= (.[])", "[1,3]"),
    ("[0] | .[] |= (empty, 1)", "[1]"),
    (r#"{"a":[7]} | .a[0] |= (1,2)"#, r#"{"a":[1]}"#),
    (r#"{"count":9} | .count += 1"#, r#"{"count":10}"#),
    (r#"{"count":9} | .count |= . * 2"#, r#"{"count":18}"#),
    (r#"{"a":1,"b":2} | .a = 9"#, r#"{"a":9,"b":2}"#),
    (
        r#"{"a":{"b":1,"c":2},"d":3} | .a.b |= (. + 1)"#,
        r#"{"a":{"b":2,"c":2},"d":3}"#,
    ),
    (r#"{"list":[1,2]} | .list[0] = 9"#, r#"{"list":[9,2]}"#),
    ("[1,2,3] | .[1] |= (. + 1)", "[1,3,3]"),
    ("[1,2,3] | .[-1] |= (. * 10)", "[1,2,30]"),
    ("[1,2,3] | .[1:3] |= reverse", "[1,3,2]"),
    (r#"{"a":null} | .a //= 5"#, r#"{"a":5}"#),
    (r#"{"a":1} | .a //= 5"#, r#"{"a":1}"#),
];
#[test]
fn op_and_slice_assignment_match_jq() {
    big(|| {
        check_eval(ASSIGN)?;
        check_null(ASSIGN_NULL)?;
        Ok(())
    })
}

#[test]
fn fallback_binds_below_every_assignment_and_assignments_cannot_chain() {
    big(|| {
        for op in ["=", "|=", "+=", "-=", "*=", "/=", "%=", "//="] {
            expect_eval(&format!(".x // .y {} 2", op), r#"{"x":4,"y":8}"#, "4")?;
            assert!(fault_kind(&*format!(".x {} .y = 1", op), "{}") == Kind::Compile);
        }
        expect_eval(r#".x = .missing // "default""#, "{}", r#"{"x":null}"#)?;
        expect_eval(
            r#".x = (.missing // "default")"#,
            "{}",
            r#"{"x":"default"}"#,
        )?;
        expect_eval(".x = empty # no result\n // 1", "{}", "1")?;
        expect_eval(".x // .y = 2", r#"{"x":null}"#, r#"{"x":null,"y":2}"#)?;
        expect_eval("null // 3 as $x | $x", "null", "3")?;
        expect_eval(".x = null // .y = 1", "{}", r#"{"x":null}"#)?;
        expect_eval("null // (false, 1, 2) // error", "null", "1\n2")?;
        expect_eval("null // false // (false, null)", "null", "false\nnull")?;
        expect_eval("reduce null // 3 as $x (0; . + $x)", "null", "3")?;
        expect_eval("foreach null // 3 as $x (0; . + $x)", "null", "3")?;
        Ok(())
    })
}

const DEL: [(&str, &str, &str); 58] = [
    ("del(.a)", r#"{"a":1,"b":2}"#, r#"{"b":2}"#),
    ("del(.a,.b)", r#"{"a":1,"b":2,"c":3}"#, r#"{"c":3}"#),
    ("del(.[0,2])", "[1,2,3]", "[2]"),
    ("del(.a[])", r#"{"a":[1,2]}"#, r#"{"a":[]}"#),
    ("del(..)", r#"{"a":[1]}"#, "null"),
    ("del(.a[1])", r#"{"a":[1,2,3]}"#, r#"{"a":[1,3]}"#),
    ("del(.a[-1])", r#"{"a":[1,2,3]}"#, r#"{"a":[1,2]}"#),
    ("del(.[] | select(. == 2))", "[1,2,3]", "[1,3]"),
    ("del(.[0])", "[]", "[]"),
    ("del(.[1:3])", "[1,2,3,4]", "[1,4]"),
    ("del(.zz)", r#"{"a":1}"#, r#"{"a":1}"#),
    ("del(.[] | select(. > 1))", "[1,2,3]", "[1]"),
    (
        "del(.a, .b.c)",
        r#"{"a":1,"b":{"c":2,"d":3}}"#,
        r#"{"b":{"d":3}}"#,
    ),
    (
        "del(.[].a)",
        r#"[{"a":1,"b":2},{"a":3}]"#,
        r#"[{"b":2},{}]"#,
    ),
    ("del(.[])", "[1,2]", "[]"),
    (
        "del(.a[] | select(. > 1))",
        r#"{"a":[1,2,3]}"#,
        r#"{"a":[1]}"#,
    ),
    ("del(empty)", r#"{"a":1}"#, r#"{"a":1}"#),
    (
        ".a[.k] = 9",
        r#"{"k":"x","a":{}}"#,
        r#"{"k":"x","a":{"x":9}}"#,
    ),
    (
        ".a[.k] = 9",
        r#"{"k":"b","a":{"b":1}}"#,
        r#"{"k":"b","a":{"b":9}}"#,
    ),
    ("del(.a.b)", "{}", "{}"),
    (".a.b |= empty", "{}", "{}"),
    ("del(.a[0].b)", "{}", "{}"),
    ("del(.[0],.[0])", "[1,2,3]", "[2,3]"),
    ("del(.[-1],.[2])", "[1,2,3]", "[1,2]"),
    ("del(.[-1],.[-2])", "[1,2,3]", "[1]"),
    ("del(.[1],.[0],.[0])", "[1,2,3]", "[3]"),
    ("del(.[-5])", "[1,2,3]", "[1,2,3]"),
    ("del(.a[-1], .a[-1])", r#"{"a":[1,2,3]}"#, r#"{"a":[1,2]}"#),
    ("del(.a[-3])", r#"{"a":[1,2,3]}"#, r#"{"a":[2,3]}"#),
    ("(.[0],.[0]) |= .+1", "[1,2]", "[3,2]"),
    ("(.[0],.[1]) |= empty", "[1,2,3]", "[3]"),
    ("(.[1],.[0]) |= empty", "[1,2,3]", "[3]"),
    (
        "(.[0],.[1]) |= (if .==1 then empty else .+100 end)",
        "[1,2,3]",
        "[102,3]",
    ),
    (
        "(.a, .a.b) |= null",
        r#"{"a":{"b":1}}"#,
        r#"{"a":{"b":null}}"#,
    ),
    ("(.a.b, .a) |= null", r#"{"a":{"b":1}}"#, r#"{"a":null}"#),
    ("(.[-1],.[-2]) |= empty", "[1,2,3]", "[1]"),
    ("(.[-1],.[-1]) |= .+10", "[1,2,3]", "[1,2,23]"),
    ("(.a,.a) |= .+1", r#"{"a":1}"#, r#"{"a":3}"#),
    // A bare `=` is one byte: `.[0]=9` must not swallow the digit; jq 1.7 resolves `.[1:3][-1]` inside the slice (3), and inverted ranges stay empty.
    (".[0]=9", "[1,2]", "[9,2]"),
    (".[1:3][0]", "[1,2,3,4]", "2"),
    (".[1:3][0]=99", "[1,2,3,4]", "[1,99,3,4]"),
    ("del(.[1:3][0])", "[1,2,3,4]", "[1,3,4]"),
    (
        "(.a,.a[-1]) |= (if .==null then [10,20] else empty end)",
        "{}",
        r#"{"a":[10]}"#,
    ),
    ("del(.[1:3][-1])", "[1,2,3,4]", "[1,2,4]"),
    (".[1:3][-1] |= empty", "[1,2,3,4]", "[1,2,4]"),
    ("del(.[1:3][-2])", "[1,2,3,4]", "[1,3,4]"),
    ("del(.[3:1])", "[1,2,3,4]", "[1,2,3,4]"),
    ("del(.[3:1][0])", "[1,2,3,4]", "[1,2,3,4]"),
    (".[3:1][0]=99", "[1,2,3,4]", "[1,2,3,99,4]"),
    ("del(.[3:3])", "[1,2,3,4]", "[1,2,3,4]"),
    ("del(.[5:2])", "[1,2,3,4]", "[1,2,3,4]"),
    ("del(.[3], .[1:3])", "[10,20,30,40,50]", "[10,50]"),
    ("del(.[-2:], .[-4:-2])", "[10,20,30,40,50]", "[10]"),
    ("(. as $s | .[] |= (. + 1))", "[1,2,3]", "[2,3,4]"),
    (
        "(. as $s | .a.b |= (. + 1))",
        r#"{"a":{"b":1}}"#,
        r#"{"a":{"b":2}}"#,
    ),
    ("(. as $s | .[] |= empty)", "[1,2]", "[]"),
    (".a = empty", "5", ""),
    (".a += empty", "5", ""),
];
const DEL_NULL: [(&str, &str); 14] = [
    ("del(.a)", "null"),
    ("{} | .a.b = 9", r#"{"a":{"b":9}}"#),
    ("[3,1,2] | .[3] |= (. + 1)", "[3,1,2,1]"),
    (r#"{"a":1} | .b = 2"#, r#"{"a":1,"b":2}"#),
    ("5 | .[]? |= (. + 1)", "5"),
    ("null | .[]? |= (. + 1)", "null"),
    ("1 | . |= (. + 1)", "2"),
    ("[[1,2],[3,4]] | (.[][] = 9)", "[[9,9],[9,9]]"),
    ("[[1,2],[3,4]] | (.[][] |= (. + 1))", "[[2,3],[4,5]]"),
    (
        r#"{"a":[[1,2],[3]]} | (.a[][] |= (. * 10))"#,
        r#"{"a":[[10,20],[30]]}"#,
    ),
    ("42 | (.[]? |= . + 1)", "42"),
    (
        r#"(. as $s | [{"k":"b"},{"k":"a"}] | group_by(.k) | map(map(.k)))"#,
        r#"[["a"],["b"]]"#,
    ),
    ("{} | .a = empty", ""),
    ("empty = 1", "null"),
];
#[test]
fn del_path_dynamic_keys_overlapping_paths_and_slices_match_jq() {
    big(|| {
        check_eval(DEL)?;
        check_null(DEL_NULL)?;
        Ok(())
    })
}

const LVAL: [(&str, &str, &str); 11] = [
    // GitHub issue #253: bindings work inside path expressions targeting the input (filter parameters like `def at(k)` and `as`-bound indices like `.[$k]`).
    ("def x: .[1,2]; x=10", "[0,1,2]", "[0,10,10]"),
    (
        "def inc(x): x |= .+1; inc(.[].a)",
        r#"[{"a":1,"b":2}]"#,
        r#"[{"a":2,"b":2}]"#,
    ),
    (
        r#"(.a as $x | .b) = "b""#,
        r#"{"a":null,"b":null}"#,
        r#"{"a":null,"b":"b"}"#,
    ),
    (
        r#"def at(k): .[k]; at("a") = 7"#,
        r#"{"a":1,"b":2}"#,
        r#"{"a":7,"b":2}"#,
    ),
    (
        "(.a as $k | .[$k]) = 9",
        r#"{"a":"b","b":1}"#,
        r#"{"a":"b","b":9}"#,
    ),
    ("def x: .[1]; del(x)", "[1,2,3]", "[1,3]"),
    // Optional path expressions (postfix ? and try/catch) suppress path errors such as incompatible indexing while preserving paths already emitted.
    ("del((.a)?)", r#"{"a":1,"b":2}"#, r#"{"b":2}"#),
    ("[path((.a)?)]", "1", "[]"),
    ("[path((.a.b)?,.c)]", r#"{"a":1,"c":2}"#, r#"[["c"]]"#),
    (
        r#"[path(try (.a, error("x")) catch empty)]"#,
        "{}",
        r#"[["a"]]"#,
    ),
    (
        "(.a?, .b?) |= . + 1",
        r#"{"a":1,"b":5}"#,
        r#"{"a":2,"b":6}"#,
    ),
];
#[test]
fn binding_lvalues_and_optional_path_expressions_match_jq() {
    big(|| {
        check_eval(LVAL)?;
        Ok(())
    })
}

// --- Formatters ---

const FMT: [(&str, &str, &str); 34] = [
    ("@text", r#""ab""#, r#""ab""#),
    ("@text", r#"{"a":1}"#, r#""{\"a\":1}""#),
    ("@json", r#"{"a":[1,2]}"#, r#""{\"a\":[1,2]}""#),
    (
        "@html",
        r#""<a href=\"x\">&\u0027</a>""#,
        r#""&lt;a href=&quot;x&quot;&gt;&amp;&apos;&lt;/a&gt;""#,
    ),
    ("@html", "1", r#""1""#),
    (
        "@html",
        r#"{"a":"<"}"#,
        r#""{&quot;a&quot;:&quot;&lt;&quot;}""#,
    ),
    (
        "@uri",
        r#""a b/c?d=e&f~g_.-*\u00e9""#,
        r#""a%20b%2Fc%3Fd%3De%26f~g_.-%2A%C3%A9""#,
    ),
    ("@uri", "1", r#""1""#),
    (
        "@uri",
        r#""a@b:$&+,;=!*()\u0027""#,
        r#""a%40b%3A%24%26%2B%2C%3B%3D%21%2A%28%29%27""#,
    ),
    (
        "@csv",
        r#"[1,"a b",null,true,false]"#,
        r#""1,\"a b\",,true,false""#,
    ),
    (
        "@csv",
        r#"["a\"b","c,d","e\nf"]"#,
        r#""\"a\"\"b\",\"c,d\",\"e\nf\"""#,
    ),
    ("@csv", "[]", r#""""#),
    (
        "@csv",
        "[1.50,1e100,-0,1.10,0.1]",
        r#""1.50,1E+100,-0,1.10,0.1""#,
    ),
    (
        "@tsv",
        r#"[1,"a\tb","c\nd","e\\f",null,true]"#,
        r#""1\ta\\tb\tc\\nd\te\\\\f\t\ttrue""#,
    ),
    ("@tsv", r#"[1,"a\rb"]"#, r#""1\ta\\rb""#),
    ("@tsv", "[]", r#""""#),
    (
        "@sh",
        r#"["a b","it\u0027s","c$d","e\\f",""]"#,
        r#""'a b' 'it'\\''s' 'c$d' 'e\\f' ''""#,
    ),
    ("@sh", r#""a b""#, r#""'a b'""#),
    ("@sh", "[1,null,true]", r#""1 null true""#),
    ("@sh", "1.50", r#""1.50""#),
    ("@base64", r#""hello\u0000\u00ff""#, r#""aGVsbG8Aw78=""#),
    ("@base64", "[1]", r#""WzFd""#),
    ("@base64d", r#""aGVsbG8=""#, r#""hello""#),
    ("@base64d", r#""/w==""#, r#""�""#),
    ("@text, @json", r#""x""#, "\"x\"\n\"\\\"x\\\"\""),
    ("@uri", r#""\u00ff\u0100""#, r#""%C3%BF%C4%80""#),
    ("@base64d", r#""aGk""#, r#""hi""#),
    ("@base64d", r#""AB""#, r#""\u0000""#),
    ("@base64d", r#""ABC""#, r#""\u0000\u0010""#),
    ("@base64d", r#""AAAA=""#, r#""\u0000\u0000\u0000""#),
    ("@base64d", r#""AB=C""#, r#""\u0000""#),
    ("@base64d", r#""AB==""#, r#""\u0000""#),
    ("@base64d", r#""////""#, r#""���""#),
    ("@tsv", r#"["a\u0000b"]"#, r#""a\\0b""#),
];
const FMT_NULL: [(&str, &str); 9] = [
    ("@text", r#""null""#),
    ("@base64", r#""bnVsbA==""#),
    (r#"@html "x\(@uri "a b")y""#, r#""xa by""#),
    (r#"@uri "a\(@html "<b>")c""#, r#""a%3Cb%3Ec""#),
    (r#"@html "a\(1)\(@uri "x y")\(2)b""#, r#""a1x y2b""#),
    (r#"@csv "x=\(["\("hi")"])""#, r#""x=\"hi\"""#),
    (r#"@uri "x=\({"a b":99}|.["\("a b")"])""#, r#""x=99""#),
    (r#"@uri "x=\("a b \("c d")")""#, r#""x=a%20b%20c%20d""#),
    (r#""eyJhIjoxfQ" | @base64d | fromjson"#, r#"{"a":1}"#),
];
#[test]
fn formatters_text_through_base64d_and_tsv_nul_escape_match_jq() {
    big(|| {
        check_eval(FMT)?;
        check_null(FMT_NULL)?;
        Ok(())
    })
}

/// jq's @sh escapes single quotes as '\'' and NUL as \0; other control bytes pass through verbatim.
const FMT_SH: [(&str, &str, &str); 13] = [
    ("@sh", r#""a\u0000b""#, r#""'a\\0b'""#),
    ("@sh", r#""\u0000""#, r#""'\\0'""#),
    ("@sh", r#""a'\u0000b""#, r#""'a'\\''\\0b'""#),
    (
        "@sh",
        r#"["a\u0000b","c'd",1,true,null]"#,
        r#""'a\\0b' 'c'\\''d' 1 true null""#,
    ),
    ("@sh", r#""ab\u0000""#, r#""'ab\\0'""#),
    ("@sh", r#""\u0000ab""#, r#""'\\0ab'""#),
    ("@sh", r#""\u0000\u0000""#, r#""'\\0\\0'""#),
    ("@sh", r#""a\u0001\u001fb""#, r#""'a\u0001\u001fb'""#),
    ("@sh", r#""tab\tnl\ncr\r""#, r#""'tab\tnl\ncr\r'""#),
    ("@sh", r#""x\u007fy""#, r#""'x\u007fy'""#),
    ("@sh | length", r#""a\u0000b""#, "6"),
    ("@sh | length", r#""\u0000""#, "4"),
    ("@sh | length", r#""x\u007fy""#, "5"),
];
#[test]
fn sh_escapes_single_quotes_and_nul_bytes_like_jq() {
    big(|| {
        check_eval(FMT_SH)?;
        Ok(())
    })
}

// --- Regex ---

/// GitHub issue #252: trailing empty matches stay in the global match stream; jq 1.8.2 advances one byte in Oniguruma while reporting codepoint offsets without splitting UTF-8.
const RE_EMPTY: [(&str, &str, &str); 26] = [
    (
        r#"[scan("a*")]"#,
        r#""banana""#,
        r#"["","a","","a","","a",""]"#,
    ),
    (r#"gsub("(a*)*";"x")"#, r#""aaaa""#, r#""xx""#),
    (
        r#"[splits("a*")]"#,
        r#""banana""#,
        r#"["","b","","n","","n","",""]"#,
    ),
    (r#"sub("a*";"x")"#, r#""banana""#, r#""xbanana""#),
    (r#"gsub("a*";"x")"#, r#""banana""#, r#""xbxxnxxnxx""#),
    (r#"test("( )*";"gn")"#, r#""abc""#, "false"),
    (r#"test("( )*";"n")"#, r#""abc""#, "false"),
    (r#"test("a*";"n")"#, r#""banana""#, "true"),
    (r#"[scan("a*";"n")]"#, r#""banana""#, r#"["a","a","a"]"#),
    (r#"[match("( )*";"n")]"#, r#""abc""#, "[]"),
    (
        r#"[match("a*";"n")]"#,
        r#""banana""#,
        r#"[{"offset":1,"length":1,"string":"a","captures":[]}]"#,
    ),
    (r#"sub("a*";"X";"n")"#, r#""banana""#, r#""bXnana""#),
    (r#"capture("(?<x>a*)";"n")"#, r#""banana""#, r#"{"x":"a"}"#),
    (r#"[scan("")] | length"#, r#""éé""#, "5"),
    (r#"[scan("")]"#, r#""éé""#, r#"["","","","",""]"#),
    (r#"[match(""; "g") | .offset]"#, r#""éé""#, "[0,1,1,2,2]"),
    (
        r#"[sub(""; "X"), gsub(""; "X"), [splits("")], split(""; "")]"#,
        r#""éé""#,
        r#"["Xéé","XéXXéXX",["","é","","é","",""],["","é","","é","",""]]"#,
    ),
    (
        r#"[([scan("")] | length), [match(""; "g") | .offset], gsub(""; "-")]"#,
        r#""😀b""#,
        r#"[6,[0,1,1,1,1,2],"-😀----b-"]"#,
    ),
    (
        r#"[[scan("a*")], gsub("a*"; "X"), [match("a*"; "g") | .offset]]"#,
        r#""caféa""#,
        r#"[["","a","","","","a",""],"XcXXfXéXXX",[0,1,2,3,4,4,5]]"#,
    ),
    (
        r#"[[scan("(a)?")], [scan("()(a)?")], [capture("(?<x>a)?"; "g")], gsub("(?<x>a)?"; "[\(.x // "N")]")]"#,
        r#""é""#,
        r#"[[[null],[null],[null]],[["",null],["",null],["",null]],[{"x":null},{"x":null},{"x":null}],"[N]é[N][N]"]"#,
    ),
    (
        r#"match("(?=(ab))(z)?")"#,
        r#""ab""#,
        r#"{"offset":0,"length":0,"string":"","captures":[{"offset":0,"string":"","length":0,"name":null},{"offset":-1,"string":null,"length":0,"name":null}]}"#,
    ),
    // Unanchored empty branch in ^-alternation echoes like jq 1.8.2; positive lookahead, ^, \A and ASCII (?<=a) do not.
    (
        r#"[[match("^|"; "g") | .offset], [match("(?=é)"; "g") | .offset], [match("^"; "g") | .offset], [match("\\A"; "g") | .offset]]"#,
        r#""éé""#,
        "[[0,1,1,2,2],[0,1],[0],[0]]",
    ),
    (r#"[match("(?<=a)"; "g") | .offset]"#, r#""aé""#, "[1]"),
    // Empty lookbehind must not consume part of the next character; jq 1.8.2 can report a spurious nonempty match at offset zero here.
    (
        r#"[match("(?<=é)"; "g") | [.offset, .length, .string]]"#,
        r#""éé""#,
        r#"[[1,0,""],[2,0,""],[2,0,""]]"#,
    ),
    (r#"gsub("(?<=é)"; "X")"#, r#""abcéé""#, r#""abcéXéXX""#),
    // jq 1.8 streams split/splits flag arguments independently.
    (
        r#"[[splits("a"; "i", "")], [split("a"; "i", "")], first(splits("a"; "i", "bad")), first(split("a"; "i", "bad"))]"#,
        r#""éAé""#,
        r#"[["é","é","éAé"],[["é","é"],["éAé"]],"é",["é","é"]]"#,
    ),
];
#[test]
fn regex_global_matching_empty_match_utf_8_advance_and_n_flag() {
    big(|| {
        check_eval(RE_EMPTY)?;
        Ok(())
    })
}

const RE_SUB: [(&str, &str, &str); 39] = [
    (r#""aaaa" | sub("a";"b";"g")"#, "null", r#""bbbb""#),
    (r#""aaaa" | gsub("A";"b";"i")"#, "null", r#""bbbb""#),
    (r#""aaaa" | sub("a";"b";"i")"#, "null", r#""baaa""#),
    (r#""aaaa" | sub("a";"b";null)"#, "null", r#""baaa""#),
    (r#""a-b-c" | gsub("-";"_";null)"#, "null", r#""a_b_c""#),
    (
        r#""AbC" | [sub("a"; "X"; "i"), gsub("A"; "X"; "i")]"#,
        "null",
        r#"["XbC","XbC"]"#,
    ),
    (r#""abc" | test("B"; null)"#, "null", "false"),
    (r#""abc" | test("b"; null)"#, "null", "true"),
    (r#""abc" | match("b"; null) | .string"#, "null", r#""b""#),
    (r#"[splits("b"; null)]"#, r#""abc""#, r#"["a","c"]"#),
    (r#"[scan("b"; null)]"#, r#""abc""#, r#"["b"]"#),
    (r#""ab" | [sub("a"; "x", "y")]"#, "null", r#"["xb","yb"]"#),
    (
        r#""a" | [gsub("a"; "x", "y", "z")]"#,
        "null",
        r#"["x","y","z"]"#,
    ),
    (
        r#""aba" | [gsub("a"; "x", "y")]"#,
        "null",
        r#"["xbx","yby"]"#,
    ),
    (
        r#""aba" | [sub("a"; "x", "y"; "g")]"#,
        "null",
        r#"["xbx","yby"]"#,
    ),
    (
        r#""abc" | [gsub("a","b","c"; "x", "y")]"#,
        "null",
        r#"["xbc","ybc","axc","ayc","abx","aby"]"#,
    ),
    (
        r#""aX" | [gsub("(?<x>a)|(?<y>X)"; (if .x then "A","B" else "C" end))]"#,
        "null",
        r#"["AC","B"]"#,
    ),
    (r#""ab" | [sub("a"; empty)]"#, "null", r#"["ab"]"#),
    (r#""ab" | [gsub("q"; "x", "y")]"#, "null", r#"["ab"]"#),
    (
        r#""ab" | match("(a)(?<opt>c)?(b)")"#,
        "null",
        r#"{"offset":0,"length":2,"string":"ab","captures":[{"offset":0,"length":1,"string":"a","name":null},{"offset":-1,"string":null,"length":0,"name":"opt"},{"offset":1,"length":1,"string":"b","name":null}]}"#,
    ),
    (
        r#""acb" | match("(a)(?<opt>c)?(b)")"#,
        "null",
        r#"{"offset":0,"length":3,"string":"acb","captures":[{"offset":0,"length":1,"string":"a","name":null},{"offset":1,"length":1,"string":"c","name":"opt"},{"offset":2,"length":1,"string":"b","name":null}]}"#,
    ),
    (
        r#""abc" | [match("(a)(?<n>b)")]"#,
        "null",
        r#"[{"offset":0,"length":2,"string":"ab","captures":[{"offset":0,"length":1,"string":"a","name":null},{"offset":1,"length":1,"string":"b","name":"n"}]}]"#,
    ),
    (
        r#""héllo" | match("l")"#,
        "null",
        r#"{"offset":2,"length":1,"string":"l","captures":[]}"#,
    ),
    (
        r#""abc" | [match("."; "g")] | map(.offset)"#,
        "null",
        "[0,1,2]",
    ),
    (
        r#""abc" | capture("(?<x>.)(?<y>.)")"#,
        "null",
        r#"{"x":"a","y":"b"}"#,
    ),
    (r#""abc" | capture("z")"#, "null", ""),
    (
        r#""ab" | capture("(?<x>a)(?<y>z)?")"#,
        "null",
        r#"{"x":"a","y":null}"#,
    ),
    (r#""ÄBC" | test("äbc"; "i")"#, "null", "true"),
    (r#""abc" | test("B"; "i")"#, "null", "true"),
    (
        r#""a1b2" | [scan("([0-9])(x)?")]"#,
        "null",
        r#"[["1",null],["2",null]]"#,
    ),
    (r#""a,b,,c" | [splits(",")]"#, "null", r#"["a","b","","c"]"#),
    (r#""abc" | [splits("")]"#, "null", r#"["","a","b","c",""]"#),
    (r#""" | [splits(",")]"#, "null", r#"[""]"#),
    (r#""abc" | sub("b"; "X")"#, "null", r#""aXc""#),
    (
        r#""abc" | sub("(?<x>b)"; "\(.x)-\(.x)")"#,
        "null",
        r#""ab-bc""#,
    ),
    (r#""a-b-c" | gsub("-"; "_")"#, "null", r#""a_b_c""#),
    (r#""abc" | sub("b"; empty)"#, "null", r#""abc""#),
    (r#""abc" | gsub(""; "-")"#, "null", r#""-a-b-c-""#),
    (
        r#""x=12" | gsub("(?<d>[0-9])"; "<\(.d)>")"#,
        "null",
        r#""x=<1><2>""#,
    ),
];
#[test]
fn regex_flags_replacement_streaming_match_and_capture_match_jq() {
    big(|| {
        check_eval(RE_SUB)?;
        Ok(())
    })
}

/// POSIX bracket classes follow Oniguruma's Unicode properties (so `é` is alpha in every locale) while negated and ASCII-only classes keep their contrast.
const RE_ANCHOR: [(&str, &str, &str); 36] = [
    (r#"test("a$")"#, r#""a\n""#, "true"),
    (r#"test("a$"; "s")"#, r#""a\n""#, "true"),
    (r#"test("a$"; "m")"#, r#""a\n""#, "true"),
    (r#"test("a$")"#, r#""a\nb""#, "false"),
    (r#"test("^b")"#, r#""a\nb""#, "false"),
    (r#"test("(?m)a$")"#, r#""a\nb""#, "true"),
    (r#"test("a[$]")"#, r#""a\n""#, "false"),
    (r#"test("a\\$")"#, r#""a\n""#, "false"),
    (r#"test("a\\z")"#, r#""a\n""#, "false"),
    (r#"test("a\\Z")"#, r#""a\n""#, "true"),
    (r#"test("a$")"#, r#""a\n\n""#, "false"),
    (r#"test("a$")"#, r#""a\r\n""#, "false"),
    (r#"test("^$")"#, r#""\n""#, "true"),
    (
        r#"match("a$")"#,
        r#""a\n""#,
        r#"{"offset":0,"length":1,"string":"a","captures":[]}"#,
    ),
    (r#"[match("$"; "g")] | map(.offset)"#, r#""a\n""#, "[1,2]"),
    (r#"sub("a$"; "X")"#, r#""a\n""#, r#""X\n""#),
    (r#"gsub("$"; "X")"#, r#""a\n""#, r#""aX\nX""#),
    (r#"test("^[[:alpha:]]+$")"#, r#""é""#, "true"),
    (r#"test("^[[:alpha:]]+$")"#, r#""Éñ日本""#, "true"),
    (r#"test("[[:alpha:]]")"#, r#""é""#, "true"),
    (r#"test("a[[:alpha:]]")"#, r#""aé""#, "true"),
    (r#"test("^[[:alnum:]]+$")"#, r#""é1""#, "true"),
    (r#"test("^[[:lower:]]+$")"#, r#""é""#, "true"),
    (r#"test("^[[:upper:]]+$")"#, r#""É""#, "true"),
    (r#"test("^[[:digit:]]+$")"#, r#""٣""#, "true"),
    (r#"test("^[[:space:]]$")"#, r#""\u00a0""#, "true"),
    (r#"[scan("[[:alpha:]]+")] | length"#, r#""1é2""#, "1"),
    (r#"[scan("[[:alpha:]]+")]"#, r#""1é2""#, r#"["é"]"#),
    (r#"gsub("[[:alpha:]]";"X")"#, r#""aéb""#, r#""XXX""#),
    (r#"[splits("[[:alpha:]]")] | length"#, r#""aé b""#, "4"),
    (r#"test("^[[:^alpha:]]+$")"#, r#""12""#, "true"),
    (r#"test("^[[:^alpha:]]+$")"#, r#""é""#, "false"),
    (r#"test("^[[:ascii:]]$")"#, r#""é""#, "false"),
    (r#"test("^[[:ascii:]]$")"#, r#""a""#, "true"),
    (r#"test("^[[:alpha:]]+$")"#, r#""abc""#, "true"),
    (r#"test("^[[:alpha:]]+$")"#, r#""ab1""#, "false"),
];
#[test]
fn regex_anchor_and_unicode_posix_bracket_classes_match_jq() {
    big(|| {
        check_eval(RE_ANCHOR)?;
        Ok(())
    })
}

// --- Sequence and transform builtins ---

const SEQ: [(&str, &str); 22] = [
    ("[range(5)]", "[0,1,2,3,4]"),
    ("[range(2;5)]", "[2,3,4]"),
    ("[range(-2;1)]", "[-2,-1,0]"),
    ("[range(3)] | length", "3"),
    ("[range(10;0;-2)]", "[10,8,6,4,2]"),
    ("[range(0;6;2)]", "[0,2,4]"),
    ("[range(0;3;0)]", "[]"),
    ("[range(0;3;-1)]", "[]"),
    ("[range(0;1;0.25)]", "[0,0.25,0.5,0.75]"),
    ("[range((1,2);(4,5);1)]", "[1,2,3,1,2,3,4,2,3,2,3,4]"),
    ("[range(0; 10; 3)]", "[0,3,6,9]"),
    ("[[1],[2,3]] | transpose", "[[1,2],[null,3]]"),
    ("[[1,2],[3,4],[5,6]] | transpose", "[[1,3,5],[2,4,6]]"),
    ("[] | transpose", "[]"),
    ("[[1,2],[3,4]] | combinations", "[1,3]\n[1,4]\n[2,3]\n[2,4]"),
    ("[1,2] | combinations(2)", "[1,1]\n[1,2]\n[2,1]\n[2,2]"),
    ("[] | combinations", "[]"),
    ("[1,2,3,4] | bsearch(3)", "2"),
    ("[1,2,3,4] | bsearch(2.5)", "-3"),
    ("[1,5] | bsearch(4)", "-2"),
    ("[1,3,5] | bsearch(0)", "-1"),
    ("[1,3,5] | bsearch(9)", "-4"),
];
#[test]
fn range_transpose_combinations_and_bsearch_match_jq() {
    big(|| {
        check_null(SEQ)?;
        Ok(())
    })
}

const GEN: [(&str, &str, &str); 39] = [
    (
        r#"{"a":[1,{"b":2}]} | walk(if type == "number" then .+1 else . end)"#,
        "null",
        r#"{"a":[2,{"b":3}]}"#,
    ),
    ("[1,2,3] | [limit(2; .[])]", "null", "[1,2]"),
    ("[limit(3; repeat(1))]", "null", "[1,1,1]"),
    ("[1,2,3] | nth(1)", "null", "2"),
    ("[1,2] | nth(5)", "null", "null"),
    ("[1,2,3] | [nth(2; .[])]", "null", "[3]"),
    ("[1] | [nth(5; .[])]", "null", "[]"),
    ("[isempty(empty), isempty(1)]", "null", "[true,false]"),
    ("1 | until(. > 10; . * 2)", "null", "16"),
    ("1 | [while(. < 5; . + 1)]", "null", "[1,2,3,4]"),
    ("limit(2; 1,2,3)", "null", "1\n2"),
    ("limit(1.5; 1,2,3)", "null", "1\n2"),
    ("limit(0; 1,2)", "null", ""),
    ("[limit(5; repeat(1))]", "null", "[1,1,1,1,1]"),
    ("[limit(3; while(true; . + 1))]", "null", "[null,1,2]"),
    ("[limit(2; until(. > 100; . + 1))]", "null", "[101]"),
    ("[first(repeat(1,2) | select(. == 2))]", "null", "[2]"),
    ("[limit(3; repeat(1) | . + 1)]", "null", "[2,2,2]"),
    ("[limit(3; repeat(1) | .+1 | .+1)]", "null", "[3,3,3]"),
    ("[limit(2; repeat(1) | ., . + 10)]", "null", "[1,11]"),
    ("[limit(3; while(true; . + 1))]", "0", "[0,1,2]"),
    (
        "[limit(2; [1,2,3] | combinations(2))]",
        "null",
        "[[1,1],[1,2]]",
    ),
    ("[limit(3; range(1000000))]", "null", "[0,1,2]"),
    (
        "[limit(2; ..)]",
        r#"{"a":{"b":1}}"#,
        r#"[{"a":{"b":1}},{"b":1}]"#,
    ),
    ("[limit(0; repeat(1))]", "null", "[]"),
    ("[7,8,9] | [first(.[])]", "null", "[7]"),
    ("[first(repeat(1) | . + 1)]", "null", "[2]"),
    ("[first(1, (1/0))]", "null", "[1]"),
    // `isempty` shares the single-item sink cap and stops `repeat` after the first value.
    ("[isempty(repeat(1))]", "null", "[false]"),
    // A recursive def respects the sink limit instead of hitting the recursion limit.
    ("[limit(2; def f: 1, f; f)]", "null", "[1,1]"),
    (r#"[limit("bad";empty),skip({};empty)]"#, "null", "[]"),
    ("[limit(1e-400;0,1)]", "null", "[0]"),
    ("[limit(1.5;0,1,2),skip(1.5;0,1,2)]", "null", "[0,1,1,2]"),
    (
        r#"[limit(0;error("unused")),limit(1;42,error("unused"))]"#,
        "null",
        "[42]",
    ),
    ("[limit((1,2);0,1,2)]", "null", "[0,0,1]"),
    // Each `nth` selection stops reading the generator after its requested item.
    (
        r#"[nth((0.5,1.5);10,20,error("unused"))]"#,
        "null",
        "[10,20]",
    ),
    (r#"[nth("x"; empty)]"#, "null", "[]"),
    (
        r#"try nth("x"; 10) catch ."#,
        "null",
        r#""string (\"x\") and number (1) cannot be subtracted""#,
    ),
    (
        "try nth(-1; empty) catch .",
        "null",
        r#""nth doesn't support negative indices""#,
    ),
];
const CLI_LIMIT: [CliCase; 7] = [
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: "limit(null; 1,2,3)",
        rc: 5,
        out: "",
        err: Err::Contains("limit doesn't support negative count"),
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: "limit(null; 1)",
        rc: 5,
        out: "",
        err: Err::Any,
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: "limit(true; 1)",
        rc: 5,
        out: "",
        err: Err::Any,
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: "limit(false; 1)",
        rc: 5,
        out: "",
        err: Err::Any,
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: r#"limit("2"; 1)"#,
        rc: 5,
        out: "",
        err: Err::Any,
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: "limit({}; 1)",
        rc: 5,
        out: "",
        err: Err::Any,
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: "limit([]; 1)",
        rc: 5,
        out: "",
        err: Err::Any,
    },
];
#[test]
fn walk_limit_skip_nth_isempty_until_while_and_repeat_match_jq() {
    big(|| {
        check_eval(GEN)?;
        assert!(
            run_stream(r#"[nth((0.5,1.5);10,20,error("unused"))]"#, "null", None)? == "[10,20]"
        );
        check_cli(CLI_LIMIT)?;
        Ok(())
    })
}

/// Generators and `as` sources stream one value at a time into the sink so `limit` and `first` stop before later `repeat` or fault stages run.
const LIMIT: [(&str, &str); 32] = [
    ("first([1,2,3])", "[1,2,3]"),
    ("first([1,2,3] | map(. + 1))", "[2,3,4]"),
    ("first(reduce (1,2,3) as $x (0; .+$x))", "6"),
    ("first({a: (1,2,3)})", r#"{"a":1}"#),
    ("[limit(1; range(10) | select(. > 5))]", "[6]"),
    ("[limit(3; range(10) | select(. > 5))]", "[6,7,8]"),
    ("[first((1,2,3) | select(. > 1))]", "[2]"),
    ("0 | [limit(3; while(true; . + 1))]", "[0,1,2]"),
    ("first(last(1,2,3))", "3"),
    ("first([1,2,3] | walk(.))", "[1,2,3]"),
    ("first([range(5)] | length)", "5"),
    (
        "first([{a:1,b:2},{a:1,b:1}] | sort_by(.a, .b))",
        r#"[{"a":1,"b":1},{"a":1,"b":2}]"#,
    ),
    ("first([10,20] | (.[0,1] = 9))", "[9,9]"),
    ("[first((1,2) as $x | select($x > 1) | $x)]", "[2]"),
    ("[limit(1; 10 | range(.) | select(. > 5))]", "[6]"),
    ("[limit(2; 10 | range(.) | select(. > 5))]", "[6,7]"),
    ("[first(0 | repeat(1,2) | select(. == 2))]", "[2]"),
    ("[first(def g: 1,2; g | select(. > 1))]", "[2]"),
    (
        "[first([1,2] | combinations(2) | select(.[0] == 2))]",
        "[[2,1]]",
    ),
    ("first([1/0]?, 2, (1/0))", "2"),
    ("first(try [1/0] catch repeat(1))", "1"),
    ("10 | range(.) | select(. > 5)", "6\n7\n8\n9"),
    ("def g: 1,2; g | select(. > 1)", "2"),
    ("def g: 1,2; 100 as $y | [first(g | .+$y)]", "[101]"),
    (
        "def apply(f): 10 as $k | f | .+$k; [first(apply((1,2)))]",
        "[11]",
    ),
    ("def g: 1,2; def h: .+10; [first(g | h)]", "[11]"),
    ("[first(repeat(1) as $x | $x)]", "[1]"),
    ("[first((1, (1/0)) as $x | $x)]", "[1]"),
    ("first(if true then repeat(1) else 0 end)", "1"),
    ("first([[1,2],[3,4]] | combinations)", "[1,3]"),
    ("[limit(2; [[1,2],[3,4]] | combinations)]", "[[1,3],[1,4]]"),
    ("[first(if false then (1/0) else 1 end)]", "[1]"),
];
#[test]
fn limit_and_first_count_the_sink_not_inner_buffers_or_frames() {
    big(|| {
        check_null(LIMIT)?;
        Ok(())
    })
}

const LOOP: [(&str, &str); 49] = [
    ("0 | [while(. < 3; . + 1, . + 2)]", "[0,1,2,2]"),
    ("0 | [until(. >= 3; . + 1, . + 2)]", "[3,4,3,3,4]"),
    ("0 | [while((. < 2, . == 0); . + 1)]", "[0,1,0,1]"),
    ("0 | [until((. >= 2, . >= 1); . + 1)]", "[2,2,1,2,2,1]"),
    (
        "0 | [until((. >= 2, . >= 1); . + 1, . + 2)]",
        "[2,2,3,3,1,2,2,2,2,3,3,1,2,2]",
    ),
    (
        "0 | [until((. >= 2, . >= 1, true); . + 1)]",
        "[2,2,2,1,1,2,2,2,1,1,0]",
    ),
    ("0 | [while(empty; . + 1)]", "[]"),
    ("0 | [until(empty; . + 1)]", "[]"),
    ("0 | [while(. < 2; empty)]", "[0]"),
    ("0 | [until(. >= 2; empty)]", "[]"),
    ("0 | [while((true, true); empty)]", "[0,0]"),
    ("0 | [until((true, true); empty)]", "[0,0]"),
    ("0 | [until((false, true); empty)]", "[0]"),
    ("0 | [while((. < 2, . < 1); . + 1, . + 2)]", "[0,1,0,1]"),
    ("0 | [while((. < 2, false, . < 2); . + 1)]", "[0,1,1,0,1,1]"),
    (
        "0 | [while((true, true); if . == 0 then 1, 2 else empty end)]",
        "[0,1,1,2,2,0,1,1,2,2]",
    ),
    (
        "0 | [until((false, true); if . == 0 then 1 else empty end)]",
        "[1,0]",
    ),
    (
        "0 | [until((. >= 2, false); if . < 2 then . + 1 else empty end)]",
        "[2,2,2,2]",
    ),
    ("0 | until(. == 20000; . + 1)", "20000"),
    ("0 | [limit(2; while(. < 3; . + 1, . + 2))]", "[0,1]"),
    ("0 | [limit(3; while(. < 3; . + 1, . + 2))]", "[0,1,2]"),
    ("0 | [limit(4; while(. < 3; . + 1, . + 2))]", "[0,1,2,2]"),
    ("0 | [limit(2; while((true, true); . + 1))]", "[0,1]"),
    ("0 | [limit(3; while((. < 2, . == 0); . + 1))]", "[0,1,0]"),
    ("0 | [limit(1; while(true; 1/0))]", "[0]"),
    ("0 | [limit(1; while((true, false); 1/0))]", "[0]"),
    ("0 | [limit(2; while((true, true); empty))]", "[0,0]"),
    ("0 | [limit(1; while((true, true); empty))]", "[0]"),
    ("0 | [limit(0; while(1/0; . + 1))]", "[]"),
    ("0 | [limit(5; while(empty; . + 1))]", "[]"),
    ("0 | [limit(5; while(. < 2; empty))]", "[0]"),
    (
        "0 | [limit(4; while((true, true); if . == 0 then 1, 2 else empty end))]",
        "[0,1,1,2]",
    ),
    ("0 | [limit(2; until(. >= 3; . + 1, . + 2))]", "[3,4]"),
    ("0 | [limit(3; until((. >= 2, . >= 1); . + 1))]", "[2,2,1]"),
    ("0 | [limit(1; until((true, false); 1/0))]", "[0]"),
    ("0 | [limit(1; until((true, false); 1/0) | . + 10)]", "[10]"),
    ("0 | [limit(1; until((true, false); 1/0)) | . + 10]", "[10]"),
    ("0 | first(until((. >= 2, . == 1); . + 1))", "2"),
    ("0 | [limit(3; until((. >= 2, . == 1); . + 1))]", "[2,3,4]"),
    (
        "0 | [limit(2; until((. >= 2, . == 1); . + 1) | select(. > 2))]",
        "[3,4]",
    ),
    // `isempty` and `nth` stop `until` early without forcing unvisited branches.
    ("0 | isempty(until((true, false); 1/0))", "false"),
    ("0 | nth(0; until((true, false); 1/0))", "0"),
    ("0 | [limit(0; until(1/0; 1/0))]", "[]"),
    (
        "0 | [limit(4; until((. >= 2, false); (. + 1, . + 10)))]",
        "[2,3,4,5]",
    ),
    (
        "0 | [limit(4; while(. < 2 and (true, true); (. + 1, . + 10)))]",
        "[0,1,1,0]",
    ),
    ("0 | [limit(1; while((true, true); 1/0))]", "[0]"),
    (
        "[range(0;5)] | [limit(2; until((true, true); 1/0))] | map(length)",
        "[5,5]",
    ),
    (
        "[range(0;10000)] | limit(1; while(range(0;5000); empty)) | length",
        "10000",
    ),
    (
        "[range(0;10000)] | limit(1; until((true, range(0;5000)); 1/0)) | length",
        "10000",
    ),
];
/// Diverging and wide fan-out while/until streams fault at MAX_LOOP_STEPS.
const LOOP_FAULTS: [(&str, &str); 7] = [
    ("0 | [until((. >= 2, . == 1); . + 1)]", "until ran too long"),
    ("0 | [while((true, true); . + 1)]", "while ran too long"),
    (
        "0 | [limit(1; while((true, true); . + 1) | select(. < 0))]",
        "while ran too long",
    ),
    ("0 | [while(true; range(0; 2000))]", "while ran too long"),
    ("0 | [until(false; range(0; 2000))]", "until ran too long"),
    (
        "0 | [limit(1; while(range(0; 2000); . + 1) | select(. < 0))]",
        "while ran too long",
    ),
    (
        "0 | [limit(1; until(range(0; 2000) | false; . + 1))]",
        "until ran too long",
    ),
];
#[test]
fn while_and_until_explore_dfs_branches_and_stop_early_under_limit() {
    big(|| {
        check_null(LOOP)?;
        for (filter, want) in LOOP_FAULTS {
            assert_eq!(r2_msg(filter, "null"), want, "{filter}");
        }
        Ok(())
    })
}

// --- Dates ---

const DATE: [(&str, &str); 7] = [
    (r#""2023-01-02T03:04:05Z" | fromdateiso8601"#, "1672628645"),
    (r#""2023-01-02T03:04:05Z" | fromdate"#, "1672628645"),
    ("1672628645 | todateiso8601", r#""2023-01-02T03:04:05Z""#),
    ("1672628645 | todate", r#""2023-01-02T03:04:05Z""#),
    ("0 | todateiso8601", r#""1970-01-01T00:00:00Z""#),
    ("-1 | todateiso8601", r#""1969-12-31T23:59:59Z""#),
    (
        r#""2024-02-29T00:00:00Z" | fromdateiso8601 | todateiso8601"#,
        r#""2024-02-29T00:00:00Z""#,
    ),
];
#[test]
fn iso_8601_date_builtins_match_jq() {
    big(|| {
        check_null(DATE)?;
        Ok(())
    })
}

// --- Errors, escaping and input decoding ---

const ERR: [(&str, &str, &str); 9] = [
    (r#"try .a catch try .b catch "c""#, "1", r#""c""#),
    (".?", "1", "1"),
    ("keys?", "1", ""),
    (".a??", "1", ""),
    ("(.a)??", "1", ""),
    (".a ?", "1", ""),
    (". .a", r#"{"a":1}"#, "1"),
    (r#". ["a"]"#, r#"{"a":1}"#, "1"),
    ("..", r#"{"a":[1,2]}"#, "{\"a\":[1,2]}\n[1,2]\n1\n2"),
];
const ERR_NULL: [(&str, &str); 13] = [
    (r#"try error({"a":42}) catch .a"#, "42"),
    ("try error(42) catch . + 1", "43"),
    ("try error(null) catch . == null", "true"),
    ("try error([1,2]) catch .[1]", "2"),
    ("try (1/0) catch type", r#""string""#),
    (
        r#"try ((error({"a":1})?), (1/0)) catch type"#,
        r#""string""#,
    ),
    ("try (1/0) catch 42", "42"),
    ("try (1, (1/0), 2) catch 99", "1\n99"),
    ("try 1 catch 2 + 10", "11"),
    (r#"try -"a" catch "ok""#, r#""ok""#),
    ("1?", "1"),
    (r#"[try error("boom") catch .]"#, r#"["boom"]"#),
    (r#""v" | [try error catch .]"#, r#"["v"]"#),
];
#[test]
fn error_payload_try_catch_and_optional_operator_match_jq() {
    big(|| {
        check_eval(ERR)?;
        check_null(ERR_NULL)?;
        Ok(())
    })
}

const FAULT_COMPILE: [(&str, &str); 39] = [
    ("{a: 1, 2}", "null"),
    ("{a: . as $x | $x}", "null"),
    ("{a: def f: 1; f}", "null"),
    ("{a: 1 | def f: 2; f}", "null"),
    ("{a: label $out | 1}", "null"),
    ("1 == 1 == true", "null"),
    ("1 < 2 < 3", "null"),
    ("1 != 2 != true", "null"),
    ("1 <= 2 >= 1", "null"),
    ("1e+", "[10,20,30]"),
    ("1e-", "[10,20,30]"),
    ("1e", "[10,20,30]"),
    ("1.e+", "[10,20,30]"),
    ("1.a", "[10,20,30]"),
    ("1abc", "[10,20,30]"),
    (".[-]", "[10,20,30]"),
    (".[:-]", "[10,20,30]"),
    (".[1:-]", "[10,20,30]"),
    (".[foo]", "[10,20,30]"),
    ("{123:1}", "[10,20,30]"),
    ("{0:1}", "[10,20,30]"),
    ("(.a)?.b", r#"{"a":{"b":1}}"#),
    (".[:]", "[1,2]"),
    (".[:]?", "[1,2]"),
    ("{,}", "null"),
    (r#"{"a":1,,}"#, "null"),
    (".5a", "null"),
    (".5e", "null"),
    (".5.6", "null"),
    // An unbound `$x` in INIT is a compile error, never an out-of-bounds read at run time.
    ("reduce (1,2) as $x ($x; .+$x)", "null"),
    ("foreach (1,2) as $x ($x; .+$x)", "null"),
    ("$nope", "null"),
    ("reduce .[] as $x (0; .+$x", "null"),
    ("foreach .[] as (0; .)", "null"),
    ("try 1/0 catch .", "null"),
    (".a??.b", "1"),
    (".?.a", "1"),
    ("nosuch", "1"),
    (". ,", "1"),
];
#[test]
fn compile_faults_match_jq() {
    big(|| {
        check_faults(FAULT_COMPILE, |k| k == Kind::Compile);
        Ok(())
    })
}

const FAULT_RUNTIME: [(&str, &str); 92] = [
    ("empty + (1/0)", "null"),
    ("1 + empty + (1/0)", "null"),
    ("from_entries", r#"[{"key":0,"Key":"b","value":1}]"#),
    ("implode", r#"["a"]"#),
    ("tonumber", r#"" 2 ""#),
    (r#"" inf " | tonumber"#, "null"),
    (r#""sNaN1" | tonumber"#, "null"),
    (r#""1\u0000" | tonumber"#, "null"),
    (r#"" 12 " | tonumber"#, "null"),
    (r#""12\n" | tonumber"#, "null"),
    (r#""1 2" | tonumber"#, "null"),
    (r#""infx" | tonumber"#, "null"),
    (r#""0x10" | tonumber"#, "null"),
    ("startswith(123)", r#""abc""#),
    ("endswith(null)", r#""abc""#),
    ("split(123)", r#""a,b""#),
    ("join(123)", r#"["a","b"]"#),
    ("contains(null)", "1"),
    ("contains(null)", r#""a""#),
    ("contains(null)", "true"),
    ("contains(null)", "[]"),
    ("contains(null)", "{}"),
    ("5 % 0", "null"),
    ("5 % 0.5", "null"),
    ("(-5) % 0.5", "null"),
    ("[true, false] | add", "null"),
    (r#"[1, "a"] | add"#, "null"),
    ("contains(false)", "true"),
    ("contains(true)", "false"),
    ("true | inside(false)", "null"),
    // repeat_str guards huge float counts without fptosi overflow.
    (r#""a" * 1e30"#, "null"),
    (r#""a" * (1e308 * 10)"#, "null"),
    ("tonumber", r#"" 1e2 ""#),
    ("tonumber", r#""+-1""#),
    ("tonumber", r#""-+1""#),
    (r#"-"a""#, "null"),
    ("(false, true) and (1/0)", "null"),
    ("(true, false) or (1/0)", "null"),
    (r#"error("x")"#, "null"),
    (r#"range("a")"#, "null"),
    ("5 | .a = 1", "null"),
    (r#"[1] | .[] |= error("boom")"#, "null"),
    ("5 | .[] |= (. + 1)", "null"),
    (r#"{"a":{"b":1}} | .a |= . + 1"#, "null"),
    (".a |= empty", "5"),
    (".a = 1", "5"),
    ("(1+1) = 2", "null"),
    ("def f: 1+1; f = 2", "null"),
    // A recursive path def is a typed fault, never a native stack overflow.
    ("def f: f; f = 1", "null"),
    (".a = 1", "[1,2]"),
    (".[-3] = 1", "[1,2]"),
    ("1 = 2", "null"),
    ("del(.a.b)", r#"{"a":1}"#),
    (".a[0] = 1", r#"{"a":{}}"#),
    (".a |= .+1", "[1]"),
    (".[] = 1", r#""str""#),
    (r#".a *= "x""#, r#"{"a":"ab"}"#),
    ("@csv", r#""abc""#),
    ("1 as [$a] | $a", "null"),
    ("1 as {a: $v} | $v", "null"),
    (".[1:2] = 9", "[1,2,3]"),
    ("@tsv", r#"[[1],{"a":1}]"#),
    ("@sh", r#"{"a":1}"#),
    ("@base64d", r#""!!!""#),
    ("@base64d", "1"),
    ("@nope", "null"),
    ("1 //= 2", "null"),
    ("@base64d", r#""A""#),
    ("@base64d", r#""A===""#),
    ("@base64d", r#""e y J h""#),
    (r#""abc" | sub("a";"b";"q")"#, "null"),
    (r#"range("a";3)"#, "null"),
    ("limit(-1; 1)", "null"),
    ("[limit(null; 1,2,3)]", "null"),
    // Unlike jq (where this never finishes), discarding every output fails with a runtime fault at MAX_LOOP_STEPS instead of looping forever or exhausting memory.
    ("[repeat(1) | empty]", "null"),
    // `combinations(n)` checks the synthetic pick count against `MAX_PICKS` before iterative enumeration, so a huge `n` fails with a runtime fault.
    ("[1] | combinations(100000) | length", "null"),
    ("[3,1,2] | group_by(.k)", "null"),
    ("try 1/0", "null"),
    (". / 0", "1"),
    (". % 0", "1"),
    (".[]", "1"),
    (".a", r#""s""#),
    ("path(try .a catch .)", "1"),
    ("limit(-1e-400;empty)", "null"),
    ("limit(nan;empty)", "null"),
    ("1 | .x == .x", "null"),
    ("(1/0 // 2) + 1", "null"),
    ("empty + (1/0 // 2)", "null"),
    ("(1/0 // 2) and empty", "null"),
    ("(((1/0) + empty) + (2/0)) // 7", "null"),
    ("0 | [limit(2; while((true, true); 1/0))]", "null"),
    ("0 | [limit(2; until((true, false); 1/0))]", "null"),
];
#[test]
fn runtime_faults_and_safety_bounds() {
    big(|| {
        check_faults(FAULT_RUNTIME, |k| k == Kind::Runtime);
        Ok(())
    })
}

const FAULT_PARSE: [(&str, &str); 5] = [
    (".", r#""\ud800""#),
    (".", r#""\ud800x""#),
    (".", r#""\ud800\u0041""#),
    (".", r#""\ud800\udc0Z""#),
    (".a", r#"{"a":1,"b":"\ud800"}"#),
];
const REFUSES: [(&str, &str); 17] = [
    (".a", "5"),
    (".[]", "null"),
    ("keys", "null"),
    ("length", "true"),
    ("to_entries | from_entries", r#"["x","y"]"#),
    ("reverse", r#""abc""#),
    ("tonumber", r#""0x10""#),
    (r#""x" * 1e20"#, "null"),
    (
        "foreach (1,2) as $x (10; if $x==1 then empty else .*2 end; .)",
        "null",
    ),
    ("def f($x): $x; f(1; 2)", "null"),
    ("def f(f): f; f", "null"),
    ("def f: 1; f(2)", "null"),
    ("def f(x): x; f", "null"),
    (r#"test("["; "")"#, r#""abc""#),
    (r#"test("a"; "q")"#, r#""abc""#),
    ("fromdateiso8601", r#""abc""#),
    ("todateiso8601", r#""x""#),
];
#[test]
fn parse_faults_and_refusals_match_jq() {
    big(|| {
        check_faults(FAULT_PARSE, |k| k == Kind::Parse);
        check_refuses(REFUSES);
        Ok(())
    })
}

/// Partial stdout flushes before mid-stream faults; postfix ? and try do not swallow downstream errors.
const CLI_ERRORS: [CliCase; 14] = [
    // A recursive path def exits 5 with a typed fault, never a native stack overflow.
    CliCase {
        stdin: "1\n",
        flags: Flags::Plain,
        filter: "def f: f; f = 1",
        rc: 5,
        out: "",
        err: Err::Contains("recursion limit"),
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: r#"(1,error("x")) // 2"#,
        rc: 5,
        out: "1\n",
        err: Err::Contains("x"),
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: r#"(false,error("x")) // 2"#,
        rc: 5,
        out: "",
        err: Err::Contains("x"),
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: "(false,null) // 2",
        rc: 0,
        out: "2\n",
        err: Err::Empty,
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: r#"limit(2; 1,error("x"),3)"#,
        rc: 5,
        out: "1\n",
        err: Err::Contains("x"),
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: r#"limit(2; 1,error("x"),3) | . + 1"#,
        rc: 5,
        out: "2\n",
        err: Err::Contains("x"),
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: r#"limit(1; 1,error("x"),3)"#,
        rc: 0,
        out: "1\n",
        err: Err::Empty,
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: r#"(1)?|error("boom")"#,
        rc: 5,
        out: "",
        err: Err::Contains("boom"),
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: r#"try 1 | error("boom")"#,
        rc: 5,
        out: "",
        err: Err::Contains("boom"),
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: r#"((1)?|error("boom"))?"#,
        rc: 0,
        out: "",
        err: Err::Empty,
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: r#"(1,error("a"))?|. + 1"#,
        rc: 0,
        out: "2\n",
        err: Err::Empty,
    },
    CliCase {
        stdin: "",
        flags: Flags::BundledNc,
        filter: r#"(1,2)?|if . == 2 then error("b") else . end"#,
        rc: 5,
        out: "1\n",
        err: Err::Contains("b"),
    },
    CliCase {
        stdin: "1\n",
        flags: Flags::Compact,
        filter: "nosuch_builtin(.)",
        rc: 3,
        out: "",
        err: Err::Contains("nosuch_builtin/1 is not defined"),
    },
    CliCase {
        stdin: "",
        flags: Flags::Null,
        filter: "(1/0 // 2) + empty",
        rc: 0,
        out: "",
        err: Err::Empty,
    },
];
#[test]
fn cli_mid_stream_errors_postfix_unknown_function_and_recursion_guard() {
    big(|| {
        check_cli(CLI_ERRORS)?;
        Ok(())
    })
}

/// ?// lexes atomically and rejects non-destructuring uses with compile error rc=3.
const CLI_ALT: [CliCase; 21] = [
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: "1 ?// 2",
        rc: 3,
        out: "",
        err: Err::Contains("syntax error, unexpected ?//, expecting end of file"),
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: "1??// 2",
        rc: 3,
        out: "",
        err: Err::Contains("syntax error, unexpected ?//, expecting end of file"),
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: r#"error("boom") ?// 2"#,
        rc: 3,
        out: "",
        err: Err::Contains("syntax error, unexpected ?//"),
    },
    CliCase {
        stdin: "1\n",
        flags: Flags::Compact,
        filter: ".a?// 2",
        rc: 3,
        out: "",
        err: Err::Contains("syntax error, unexpected ?//"),
    },
    CliCase {
        stdin: "1\n",
        flags: Flags::Compact,
        filter: ".[0]?// 2",
        rc: 3,
        out: "",
        err: Err::Contains("syntax error, unexpected ?//"),
    },
    CliCase {
        stdin: "1\n",
        flags: Flags::Compact,
        filter: ".[]?// 2",
        rc: 3,
        out: "",
        err: Err::Contains("syntax error, unexpected ?//"),
    },
    CliCase {
        stdin: "1\n",
        flags: Flags::Compact,
        filter: r#".["a"]?// 2"#,
        rc: 3,
        out: "",
        err: Err::Contains("syntax error, unexpected ?//"),
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: "1 as $a ? | $a",
        rc: 3,
        out: "",
        err: Err::Contains("syntax error, unexpected '?', expecting '|'"),
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: "1? // 2",
        rc: 0,
        out: "1\n",
        err: Err::Any,
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: r#"error("boom")? // 2"#,
        rc: 0,
        out: "2\n",
        err: Err::Any,
    },
    CliCase {
        stdin: "[42]\n",
        flags: Flags::Compact,
        filter: ". as {$a} ?// [$a] | $a",
        rc: 0,
        out: "42\n",
        err: Err::Any,
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: "(1) ?// 2",
        rc: 3,
        out: "",
        err: Err::Contains("syntax error, unexpected ?//"),
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: "(1)?// 2",
        rc: 3,
        out: "",
        err: Err::Contains("syntax error, unexpected ?//"),
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: "(1) ??// 2",
        rc: 3,
        out: "",
        err: Err::Contains("syntax error, unexpected ?//"),
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: r#"(error("boom")) ?// 2"#,
        rc: 3,
        out: "",
        err: Err::Contains("syntax error, unexpected ?//"),
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: "([1]) ?// 2",
        rc: 3,
        out: "",
        err: Err::Contains("syntax error, unexpected ?//"),
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: "((1)?) ?// 2",
        rc: 3,
        out: "",
        err: Err::Contains("syntax error, unexpected ?//"),
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: "(1)? // 2",
        rc: 0,
        out: "1\n",
        err: Err::Any,
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: r#"(error("boom"))? // 2"#,
        rc: 0,
        out: "2\n",
        err: Err::Any,
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: "({b:1})?.b",
        rc: 3,
        out: "",
        err: Err::NonEmpty,
    },
    CliCase {
        stdin: "",
        flags: Flags::SplitNc,
        filter: "(({b:1})?).b",
        rc: 0,
        out: "1\n",
        err: Err::Any,
    },
];
#[test]
fn cli_atomic_lexing_and_parenthesized_postfix_match_jq() {
    big(|| {
        check_cli(CLI_ALT)?;
        Ok(())
    })
}

/// jq 1.8.2 surrogate parity across document decoding, fromjson, --stream, --stream-errors and --seq.
const IN_SURR: [(&str, &str, &str); 12] = [
    (".", r#""\udc00x""#, r#""�x""#),
    (".", r#""\ud800\udc00\udbff\udfff""#, r#""𐀀􏿿""#),
    (r#""\ud800\udc00\udbff\udfff""#, "null", r#""𐀀􏿿""#),
    (r#""\udc00\udfff""#, "null", r#""��""#),
    (".", r#""\udc00\ud83d\ude00""#, r#""�😀""#),
    (".", r#"{"k":"\udfff"}"#, r#"{"k":"�"}"#),
    (".", r#""\\ud800""#, r#""\\ud800""#),
    (".a", r#"{"a":1,"b":"\\ud800"}"#, "1"),
    (".a", r#"{"a":"\udc00"}"#, r#""�""#),
    ("fromjson", r#""\"\\udc00\"""#, r#""�""#),
    ("fromjson", r#""\"\\\\ud800\"""#, r#""\\ud800""#),
    (
        "try fromjson catch .",
        r#""\"\\ud800\"""#,
        r#""Invalid \\uXXXX\\uXXXX surrogate pair escape at line 1, column 8 (while parsing '\"\\ud800\"')""#,
    ),
];
#[test]
fn input_surrogate_escapes_helpers_and_stream_seq_cli_modes_match_jq() {
    big(|| {
        check_eval(IN_SURR)?;
        assert!(
            is_high_surrogate(0xd800)
                && is_high_surrogate(0xdbff)
                && !is_high_surrogate(0xd7ff)
                && !is_high_surrogate(0xdc00)
        );
        assert!(
            is_low_surrogate(0xdc00)
                && is_low_surrogate(0xdfff)
                && !is_low_surrogate(0xdbff)
                && !is_low_surrogate(0xe000)
        );
        assert!(matches!(
            decode_surrogate_pair(0xd83d, b"\\ude00"),
            Some(0x1f600)
        ));
        assert!(decode_surrogate_pair(0xd800, b"\\u0041").is_none());
        assert!(decode_surrogate_pair(0xd800, b"\\udc0").is_none());
        {
            let (c1, _, e1) = cli_text("\"\\ud800\\udc0Z\"\n", ["-c", "."])?;
            assert!(
                c1 == 5
                    && e1.contains(
                        r#"Invalid \uXXXX\uXXXX surrogate pair escape at line 1, column 14"#
                    )
            );
            let (c2, _, e2) = cli_text("\"\\ud80Z\"\n", ["-c", "."])?;
            assert!(
                c2 == 5 && e2.contains("Invalid characters in \\uXXXX escape at line 1, column 8")
            );
            let (c3, _, e3) = cli_text("\"\\x\\ud800\"\n", ["-c", "."])?;
            assert!(c3 == 5 && e3.contains("Invalid escape at line 1, column 10"));
            let (c4, _, e4) = cli_text("{\"a\": tru, \"b\": \"\\ud800\"}\n", ["-c", "."])?;
            assert!(c4 == 5 && e4.contains("Invalid literal at line 1, column 10"));
            {
                let (c5, o5, e5) =
                    cli_text("{\"a\":\"\\ud800\"}\n", ["-c", "--stream-errors", "."])?;
                assert!(
                    c5 == 0
                        && e5 == ""
                        && o5
                            == "[\"Invalid \\\\uXXXX\\\\uXXXX surrogate pair escape at line 1, column 13\",[\"a\"]]\n"
                );
                let (c6, o6, e6) = cli_text("{\"a\":\"\\udc00\"}\n", ["-c", "--stream", "."])?;
                assert!(c6 == 0 && e6 == "" && o6 == "[[\"a\"],\"�\"]\n[[\"a\"]]\n");
                let (c7, o7, e7) = cli_text("{\"a\":\"\\ud800\"}\n", ["-c", "--stream", "."])?;
                assert!(
                    c7 == 5
                        && o7 == ""
                        && e7.contains(
                            r#"Invalid \uXXXX\uXXXX surrogate pair escape at line 1, column 13"#
                        )
                );
                let (c8, o8, e8) = cli_text(
                    "\u{1e}\"\\ud800\"\n\u{1e}\"\\udc00\"\n",
                    ["-c", "--seq", "."],
                )?;
                assert!(c8 == 0 && o8 == "\u{1e}\"�\"\n" && e8.contains(r#"ignoring parse error: Invalid \uXXXX\uXXXX surrogate pair escape at line 1, column 9"#));
            }
        }
        Ok(())
    })
}
