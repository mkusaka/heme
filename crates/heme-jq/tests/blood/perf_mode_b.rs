use crate::support::*;
use heme_jq::ast::Bin;
use heme_jq::fast::identity;
use heme_jq::fast::matching::safe_arith;
use heme_jq::fast::scan::{Dup, skip_str};
use heme_jq::fold::Fold;
use heme_jq::num::push_double;
use heme_jq::stream::Cursor;

pub fn scan_ok(d: impl AsRef<[u8]>) -> bool {
    let d = d.as_ref();
    skip_str(d, 0) == Some((d.len(), false))
}

pub fn scan_esc(d: impl AsRef<[u8]>) -> bool {
    let d = d.as_ref();
    skip_str(d, 0) == Some((d.len(), true))
}

pub fn scan_bad(d: impl AsRef<[u8]>) -> bool {
    skip_str(d.as_ref(), 0).is_none()
}

fn quoted_bytes(inner: &[u8]) -> Vec<u8> {
    [b"\"", inner, b"\""].concat()
}

fn identity_fast_accepts(d: impl AsRef<[u8]>) -> bool {
    let d = d.as_ref();
    let hit = identity::compact(&mut vec![], &mut Dup::default(), d, 0, true, Style::Json);
    hit.is_some_and(|h| end_of(&h) == d.len())
}

fn format_double_str(x: f64) -> String {
    let mut out = vec![];
    push_double(&mut out, x);
    String::from_utf8(out).unwrap()
}

// Mode B performance contracts: the zero-allocation JSON string scanner, zero-DOM fast paths
// over UTF-8 and escaped sibling keys, Ast-level read/identity tables, and owned pipe steps.

#[test]
fn scan_json_str_span_accepts_valid_utf_8_and_escapes() {
    big(|| {
        assert!(scan_ok(b"\"\""));
        assert!(scan_ok(b"\"abc\""));
        let utf8 = r#""café 日本語 😀""#;
        assert!(scan_ok(utf8));
        assert!(scan_esc(b"\"\\u007f\""));
        assert!(scan_esc(b"\"\\n\""));
        assert!(scan_esc(b"\"\\t\\r\\b\\f\""));
        assert!(scan_esc(b"\"\\\"\""));
        assert!(scan_esc(b"\"\\\\\""));
        assert!(scan_esc(b"\"\\/\""));
        assert!(scan_esc(b"\"\\u0041\""));
        assert!(scan_esc(b"\"\\u00e9\""));
        assert!(scan_esc(b"\"\\uD83D\\uDE00\""));
        let with_suffix = b"\"a\\nb\"xyz";
        assert!(matches!(skip_str(with_suffix, 0), Some((6, true))));
        Ok(())
    })
}

#[test]
fn scan_json_str_span_rejects_malformed_strings() {
    big(|| {
        assert!(scan_bad(b"abc\""));
        assert!(scan_bad(b"\"abc"));
        assert!(scan_bad(b"\"\\x\""));
        assert!(scan_bad(b"\"\\u12\""));
        assert!(scan_bad(b"\"\\uZZZZ\""));
        assert!(scan_bad(b"\"\\uD800\""));
        assert!(scan_bad(b"\"\\uD800\\u0041\""));
        assert!(scan_bad(b"\"\\uDC00\""));
        assert!(scan_bad(b"\"\\uD83D\""));
        assert!(scan_bad(b"\"\\uD83D\\u0041\""));
        assert!(scan_bad(b"\"\\"));
        let ctl = quoted_bytes(&[1]);
        assert!(scan_bad(ctl));
        let nl = quoted_bytes(&[10]);
        assert!(scan_bad(nl));
        let cont = quoted_bytes(&[0x82]);
        assert!(scan_bad(cont));
        let overlong = quoted_bytes(&[0xc0, 0x80]);
        assert!(scan_bad(overlong));
        let surr = quoted_bytes(&[0xedu8, 0xa0, 0x80]);
        assert!(scan_bad(surr));
        let big = quoted_bytes(&[0xf4, 0x90, 0x80, 0x80]);
        assert!(scan_bad(big));
        let trunc = quoted_bytes(&[0xe2, 0x82]);
        assert!(scan_bad(trunc));
        let ok = quoted_bytes(&[0xf0, 0x9fu8, 0x98, 0x80]);
        assert!(scan_ok(ok));
        Ok(())
    })
}

#[test]
fn escaped_sibling_keys_skip_fast_paths_unless_referenced() {
    big(|| {
        let fmt = fmt(true, false);
        assert!(
            run_doc_bytes(
                ".",
                b"{\"id\":1,\"x\\ty\":\"hello\\nworld\",\"u\\u0069d\":2}",
                fmt,
                Style::Json
            )? == "{\"id\":1,\"x\\ty\":\"hello\\nworld\",\"uid\":2}\n"
        );
        assert!(
            run_doc_bytes(".", b"{\"a\":1,\"\\u0061\":2,\"b\":3}", fmt, Style::Json)?
                == "{\"a\":2,\"b\":3}\n"
        );
        assert!(run_doc_bytes(".", b"{\"\\u0061\":1,\"a\":2}", fmt, Style::Json)? == "{\"a\":2}\n");
        let utf8_doc = r#"{"caf\u00e9":"ok","emoji\u0021":"😀"}"#;
        assert!(
            run_doc_bytes(".", utf8_doc, fmt, Style::Json)?
                == "{\"café\":\"ok\",\"emoji!\":\"😀\"}\n"
        );
        assert!(run_doc_bytes(".", b"\"a\\nb\"", fmt, Style::Raw)? == "a\nb\n");
        assert!(
            run_doc_bytes(".", b"{\"a\":\"x\\u007fy\"}", fmt, Style::Json)?
                == "{\"a\":\"x\\u007fy\"}\n"
        );
        assert!(
            run_doc_bytes(".", b"{\"s\":\"\\uD83D\\uDE00\"}", fmt, Style::Json)?
                == "{\"s\":\"😀\"}\n"
        );

        let identity_doc = r#"{"id":1,"note\u0074":"x","emoji\u0021":"😀"}"#;
        assert!(identity_fast_accepts(identity_doc));
        assert!(!identity_fast_accepts(b"{\"a\":1,\"\\u0061\":2}"));
        assert!(!identity_fast_accepts(b"{\"id\":1,\"x\":\"\\uD800\"}"));

        assert!(fast_accepts(".id", b"{\"id\":3,\"note\\u0074\":\"x\"}")?);
        assert!(!fast_accepts(
            ".id",
            b"{\"\\u0069d\":3,\"note\\u0074\":\"x\"}"
        )?);
        let obj_utf8 = r#"{"status":500,"x\u0074":"é😀"}"#;
        assert!(fast_accepts("select(.status >= 400) | {id}", obj_utf8)?);
        assert!(!fast_accepts(
            "select(.status >= 400) | {id}",
            b"{\"\\u0073tatus\":500,\"id\":1}"
        )?);

        let arr_utf8 = r#"[{"id":1,"note\u0074":"x"},{"id":2,"emoji\u0021":"😀"}]"#;
        assert!(fast_arr_accepts(".[].id", arr_utf8)?);
        assert!(!fast_arr_accepts(
            ".[].id",
            b"[{\"\\u0069d\":1},{\"id\":2}]"
        )?);
        assert!(run_doc_bytes(".id", b"{\"id\":7}", fmt, Style::Json)? == "7\n");
        assert!(run_doc_bytes(".[].id", b"[{\"id\":1},{\"id\":2}]", fmt, Style::Json)? == "1\n2\n");
        Ok(())
    })
}

#[test]
fn reads_dot_and_same_read_eq_tables_are_precomputed_on_ast() {
    big(|| {
        // The port has no such tables: a value is shared, so keeping `.` for a body costs nothing,
        // and `==` compares the addresses of what both sides read. The answers are the same.
        assert!(run_filter(".[] as $x | $x.id", r#"[{"id":1},{"id":2}]"#, true)? == "1\n2");
        assert!(
            run_filter("[.[] as $x | [., $x.id]]", r#"[{"id":1},{"id":2}]"#, true)?
                == r#"[[[{"id":1},{"id":2}],1],[[{"id":1},{"id":2}],2]]"#
        );
        assert!(
            run_filter("[.[] as $x | [., $x.id]]", r#"[{"id":1}]"#, true)? == r#"[[[{"id":1}],1]]"#
        );
        assert!(run_filter("def f: if . then f else 1 end; f", "false", true)? == "1");
        assert!(run_filter(r#"{"a":1} | .a == .a"#, "null", true)? == "true");
        assert!(run_filter(r#"{"a":1} | .a == .b"#, "null", true)? == "false");
        assert!(run_filter("nan | . == .", "null", true)? == "false");
        assert!(run_filter("[nan] | . == .", "null", true)? == "true");
        assert!(run_filter("[nan] | . != .", "null", true)? == "false");
        assert!(run_filter("[nan] | .[0] == .[0]", "null", true)? == "false");
        assert!(run_filter("[nan] | .[0] != .[0]", "null", true)? == "true");
        assert!(run_filter(r#"{"a":[nan]} | .a == .a"#, "null", true)? == "true");
        Ok(())
    })
}

#[test]
fn owned_pipe_steps_preserve_filter_semantics() {
    big(|| {
        assert!(run_filter(".[] | .id?", r#"[1,{"id":2}]"#, true)? == "2");
        assert!(run_filter("[1,2] | .[-1]", "null", true)? == "2");
        assert!(run_filter(r#"{"a":{"b":[10,20]}} | .a.b[1]"#, "null", true)? == "20");
        assert!(run_filter(r#"{"a":[0,1,2,3,4]} | .a[1:3]"#, "null", true)? == "[1,2]");
        assert!(run_filter(r#"[{"id":1},{"id":2}] | .[] | "x""#, "null", true)? == "\"x\"\n\"x\"");
        assert!(run_filter("first(.[] as $x | $x.id)", r#"[{"id":1},{"id":2}]"#, true)? == "1");
        assert!(
            run_filter(
                "limit(2; .[] as $x | $x.id)",
                r#"[{"id":1},{"id":2},{"id":3}]"#,
                true
            )? == "1\n2"
        );
        assert!(
            run_filter(".[] as $x | {all: ., id: $x.id}", r#"[{"id":1}]"#, true)?
                == r#"{"all":[{"id":1}],"id":1}"#
        );
        Ok(())
    })
}

#[test]
fn borrowed_variable_pipes_and_bind_fast_paths_preserve_semantics() {
    big(|| {
        let rows = r#"[{"id":1,"k":"a"},{"id":2,"k":"b"}]"#;
        assert!(
            run_filter(". as $root | .[] | {id, n: ($root | length)}", rows, true)?
                == "{\"id\":1,\"n\":2}\n{\"id\":2,\"n\":2}"
        );
        assert!(
            run_filter(
                ". as $r | ($r.a.b | length)",
                r#"{"a":{"b":[10,20,30]}}"#,
                true
            )? == "3"
        );
        assert!(run_filter(". as $r | ($r.missing? | length)", "{}", true)? == "0");
        assert!(run_filter("1 as $r | ($r.missing? | length)", "null", true)? == "");
        assert!(run_filter("1 as $r | ($r[0]? | length)", "null", true)? == "");
        assert!(
            run_filter(
                ". as $r | ($r.a[1] | length)",
                r#"{"a":["x","hello"]}"#,
                true
            )? == "5"
        );
        assert!(run_filter(". as $r | ($r | keys)", r#"{"b":1,"a":2}"#, true)? == r#"["a","b"]"#);
        assert!(
            run_filter(". as $r | ($r | keys_unsorted)", r#"{"b":1,"a":2}"#, true)?
                == r#"["b","a"]"#
        );
        assert!(run_filter(". as $r | ($r | type)", r#"{"a":1}"#, true)? == r#""object""#);
        assert!(run_filter(". as $r | ($r | utf8bytelength)", r#""é""#, true)? == "2");
        assert!(run_filter(". as $r | ($r | not)", "false", true)? == "true");
        assert!(run_filter(". as $r | ($r | tonumber)", r#""42""#, true)? == "42");
        assert!(run_filter(". as $r | ($r | tostring)", "42", true)? == r#""42""#);
        assert!(run_filter(". as $r | ($r | ascii_upcase)", r#""Ab""#, true)? == r#""AB""#);
        assert!(run_filter(". as $r | ($r | ascii_downcase)", r#""Ab""#, true)? == r#""ab""#);
        assert!(run_filter(". as $r | [$r | empty | .a]", r#"{"a":1}"#, true)? == "[]");
        assert!(run_filter(". as $r | ($r.a + 1)", r#"{"a":4}"#, true)? == "5");
        assert!(run_filter(". as $r | ($r | length) + 1", "[1,2,3]", true)? == "4");
        assert!(
            run_filter(
                ". as $r | [1,2] | .[] | select(. > 1) | $r | length",
                "[10,20,30]",
                true
            )? == "3"
        );
        assert!(
            run_filter(
                ". as $r | {x: ($r | length), y: ($r | type)} | .x",
                "[1,2]",
                true
            )? == "2"
        );
        assert!(refuses("1 as $r | $r.a", "null"));
        assert!(refuses("true as $r | ($r | length)", "null"));
        assert!(run_filter(r#"try (1 as $r | $r.a) catch "err""#, "null", true)? == r#""err""#);
        assert!(
            run_filter(
                r#"try (true as $r | ($r | length)) catch "err""#,
                "null",
                true
            )? == r#""err""#
        );

        assert!(run_filter(".[] as $x | $x.id", rows, true)? == "1\n2");
        assert!(run_filter(".[] as $x | $x", "[1,2]", true)? == "1\n2");
        assert!(run_filter(".[] as $x | . | length", rows, true)? == "2\n2");
        assert!(run_filter(". as $x | .[] as $x | $x.id", rows, true)? == "1\n2");
        assert!(
            run_filter(".[] as $x | . as $y | [$x.id, ($y | length)]", rows, true)?
                == "[1,2]\n[2,2]"
        );
        assert!(run_filter(".[] as [$a] ?// $a | $a", "[[1],2]", true)? == "1\n2");

        // Zero-DOM array fast plan accepts `.[] as $x | $x...` and rejects dot-reading or inner-var tails.
        let pretty = fmt(false, false);
        let compact_fmt = fmt(true, false);
        assert!(takes_array_plan(".[] as $x | $x.id")?);
        assert!(takes_array_plan(".items[] as $x | $x.id")?);
        assert!(takes_array_plan(".[] as $x | $x | select(.id > 1) | .id")?);
        assert!(!takes_array_plan(".[] as $x | $x")?);
        assert!(!takes_array_plan(".[] as $x | . | length")?);
        assert!(!takes_array_plan(".[] as $x | . | .id")?);
        assert!(!takes_array_plan(".[] as $x | $x | {a: $x.id}")?);
        assert!(!takes_array_plan(".[] as $a ?// $b | $a.id")?);
        assert!(run_doc_bytes(".[] as $x | $x.id", rows, pretty, Style::Json)? == "1\n2\n");
        assert!(
            run_doc_bytes(
                ".items[] as $x | $x.id",
                r#"{"items":[{"id":3},{"id":4}]}"#,
                compact_fmt,
                Style::Json
            )? == "3\n4\n"
        );
        assert!(
            run_doc_bytes(".[] as $x | . | length", rows, compact_fmt, Style::Json)? == "2\n2\n"
        );
        assert!(
            run_doc_bytes(
                ". as $root | .[] | {id, n: ($root | length)}",
                rows,
                compact_fmt,
                Style::Json
            )? == "{\"id\":1,\"n\":2}\n{\"id\":2,\"n\":2}\n"
        );

        {
            let (rc, out, err) =
                cli_text("null", ["-cn", "--argjson", "r", "[1,2,3]", "$r | length"])?;
            assert!(rc == 0 && out == "3\n" && err == "");
            let (rc2, out2, err2) = cli_text(
                rows,
                ["-c", "--argjson", "x", "99", ".[] as $x | $x | {a: $x.id}"],
            )?;
            assert!(rc2 == 0 && out2 == "{\"a\":1}\n{\"a\":2}\n" && err2 == "");
            let (rc3, out3, err3) = cli_text(
                rows,
                ["-c", "--argjson", "y", "99", ".[] as $x | $x | {id, y: $y}"],
            )?;
            assert!(rc3 == 0 && out3 == "{\"id\":1,\"y\":99}\n{\"id\":2,\"y\":99}\n" && err3 == "");
        }
        Ok(())
    })
}

#[test]
fn root_bound_array_fast_plan_and_memoized_pure_variable_binds() {
    big(|| {
        let rows = r#"[{"id":1},{"id":2}]"#;
        let compact = fmt(true, false);
        let sorted = fmt(true, true);
        let pretty = fmt(false, false);

        // Zero-DOM array fast plan accepts top-level `. as $$root` with `($$root | length)` or unused `$$root`.
        assert!(takes_array_plan(
            ". as $root | .[] | {id, n: ($root | length)}"
        )?);
        assert!(takes_array_plan(
            ". as $root | .items[] | {id, n: ($root | length)}"
        )?);
        assert!(takes_array_plan(
            ". as $root | .[] | select(.id == 1) | {id, n: ($root | length)}"
        )?);
        assert!(takes_array_plan(". as $root | .[] | {id}")?);
        assert!(!takes_array_plan(
            ". as $root | .[] | {id, n: ($root | length), x: (.id + 1)}"
        )?);
        assert!(!takes_array_plan(". as $root | .[] | {a: $root.x}")?);
        assert!(!takes_array_plan(
            ". as $root | .[] | select($root | length) | {id}"
        )?);
        assert!(!takes_array_plan(
            ". as $root | .[] | . as $r2 | {id, n: ($root | length)}"
        )?);

        assert!(
            run_doc_bytes(
                ". as $root | .[] | {id, n: ($root | length)}",
                rows,
                compact,
                Style::Json
            )? == "{\"id\":1,\"n\":2}\n{\"id\":2,\"n\":2}\n"
        );
        assert!(
            run_doc_bytes(
                ". as $root | .[] | {id, n: ($root | length)}",
                "[]",
                compact,
                Style::Json
            )? == ""
        );
        assert!(
            run_doc_bytes(
                ". as $root | .[] | select(.id == 1) | {id, n: ($root | length)}",
                rows,
                compact,
                Style::Json
            )? == "{\"id\":1,\"n\":2}\n"
        );
        assert!(
            run_doc_bytes(
                ". as $root | .[] | {n: ($root | length), id}",
                rows,
                sorted,
                Style::Json
            )? == "{\"id\":1,\"n\":2}\n{\"id\":2,\"n\":2}\n"
        );
        assert!(
            run_doc_bytes(
                ". as $root | .[] | {id, n: ($root | length)}",
                r#"[{"id":1}]"#,
                pretty,
                Style::Json
            )? == "{\n  \"id\": 1,\n  \"n\": 1\n}\n"
        );
        assert!(
            run_doc_bytes(
                ". as $root | .items[] | {id, n: ($root | length)}",
                r#"{"items":[{"id":7}],"a":2}"#,
                compact,
                Style::Json
            )? == "{\"id\":7,\"n\":2}\n"
        );
        // Duplicate root key falls back so `length` counts unique keys (2, not 3).
        assert!(
            run_doc_bytes(
                ". as $root | .items[] | {id, n: ($root | length)}",
                r#"{"a":1,"a":2,"items":[{"id":7}]}"#,
                compact,
                Style::Json
            )? == "{\"id\":7,\"n\":2}\n"
        );
        assert!(
            run_doc_bytes(". as $root | .[] | {id}", rows, compact, Style::Json)?
                == "{\"id\":1}\n{\"id\":2}\n"
        );
        assert!(refuses(
            ". as $root | .[] | {id, n: ($root | length)}",
            r#"{"a":1}"#
        ));
        assert!(refuses(
            ". as $root | .[] | {id, n: ($root | length)}",
            "[1,2]"
        ));
        assert!(refuses(
            ". as $root | .[] | {id, n: ($root | length)}",
            "true"
        ));
        assert!(refuses(
            ". as $root | .[] | {id, n: ($root | length)}",
            "123"
        ));
        assert!(refuses(
            ". as $root | .[] | {id, n: ($root | length)}",
            r#""abc""#
        ));
        assert!(refuses(
            ". as $root | .[] | {id, n: ($root | length)}",
            "null"
        ));

        // General evaluator zero-clone `bind_memo` and unused/owned binds.
        assert!(
            run_filter(
                ". as $root | .[] | {id, n: ($root | length), x: (.id + 1)}",
                rows,
                true
            )? == "{\"id\":1,\"n\":2,\"x\":2}\n{\"id\":2,\"n\":2,\"x\":3}"
        );
        assert!(
            run_filter(". as $r | .[] | {id, x: (.id + 1)}", rows, true)?
                == "{\"id\":1,\"x\":2}\n{\"id\":2,\"x\":3}"
        );
        assert!(
            run_filter(
                ". as $r | .[] | {id, t: ($r | type), n: ($r | length)}",
                rows,
                true
            )? == "{\"id\":1,\"t\":\"array\",\"n\":2}\n{\"id\":2,\"t\":\"array\",\"n\":2}"
        );
        assert!(
            run_filter(
                ". as $r | [($r | utf8bytelength), ($r | length), ($r | type)]",
                r#""é""#,
                true
            )? == r#"[2,1,"string"]"#
        );
        assert!(run_filter(". as $r | $r | length", "[1,2,3]", true)? == "3");
        assert!(run_filter(". as $r | [length, ($r | length)]", "[1,2,3]", true)? == "[3,3]");
        assert!(
            run_filter(
                ". as $r | ($r | length) as $n | .[] | {id, n: $n}",
                rows,
                true
            )? == "{\"id\":1,\"n\":2}\n{\"id\":2,\"n\":2}"
        );

        // Lazy error semantics on empty streams and real errors on evaluated binds.
        assert!(run_filter("true as $r | empty | ($r | length)", "null", true)? == "");
        assert!(run_filter(". as $r | empty | ($r | length)", "true", true)? == "");
        assert!(run_filter(". as $r | empty | ($r | utf8bytelength)", "[1,2]", true)? == "");
        assert!(refuses("true | . as $r | ($r | length)", "null"));
        assert!(refuses(". as $r | ($r | length)", "true"));
        assert!(refuses(". as $r | path($r | length)", "[1,2]"));

        // Recursive defs, streaming continuations, filter closures, and inner defs capturing `$$r`.
        assert!(
            run_filter(
                "def f: . as $r | if length == 0 then 0 else ($r | length) + (.[1:] | f) end; f",
                "[1,2,3]",
                true
            )? == "6"
        );
        assert!(
            run_filter(
                "def f: . as $r | (if length == 0 then 0 else .[1:] | f end) | . + ($r | length); f",
                "[1,2,3]",
                true
            )? == "6"
        );
        assert!(
            run_filter(
                "def f(k): . as $r | if length == 0 then k else .[1:] | f(($r | length) + k) end; f(0)",
                "[1,2,3]",
                true
            )? == "6"
        );
        assert!(run_filter(". as $r | def g: $r | length; g", "[1,2,3]", true)? == "3");
        assert!(
            run_filter(
                ". as $r | . as $y | [($r | length), ($y | type)]",
                "[1,2]",
                true
            )? == r#"[2,"array"]"#
        );
        assert!(
            run_filter(
                ". as $r | .a as $r | ($r | length)",
                r#"{"a":[1,2,3]}"#,
                true
            )? == "3"
        );

        // Deep strict document (>= 16 levels) and lone high surrogate remain validated on the single-scan path.
        let deep = "[[[[[[[[[[[[[[[[[[1]]]]]]]]]]]]]]]]]]";
        assert!(run_doc_bytes(".. | numbers", deep, compact, Style::Json)? == "1\n");
        assert!(refuses(". as $r | .[]", r#"[{"id":1}] 123"#));
        {
            let (rc, _, err) = cli_text("true", ["-c", ". as $r | ($r | length)"])?;
            assert!(rc == 5 && err.contains("boolean (true) has no length"));
            let (rc2, _, _) = cli_text(r#""\uD800""#, ["-c", "."])?;
            assert!(rc2 == 5);
        }

        // Memoized bindings survive `eval_pipe_tail` transitions and `pick(...)` path checks.
        assert!(run_filter(". as $r | reverse | ($r | length)", "[10,20,30]", true)? == "3");
        assert!(run_filter(". as $r | reverse | ($r | type)", "[10,20,30]", true)? == r#""array""#);
        assert!(
            run_filter(
                ". as $r | ascii_upcase | ($r | utf8bytelength)",
                r#""é""#,
                true
            )? == "2"
        );
        assert!(
            run_filter(
                ". as $r | [., (($r | length) | ($r | length))]",
                "[10,20,30]",
                true
            )? == "[[10,20,30],3]"
        );
        assert!(
            run_filter(
                ". as $r | reverse | ($r | length) | . + 1",
                "[10,20,30]",
                true
            )? == "4"
        );
        assert!(
            run_filter(
                ". as $r | reverse | empty | ($r | length)",
                "[10,20,30]",
                true
            )? == ""
        );
        assert!(
            run_filter(
                "try (. as $r | [.] | pick($r | length)) catch .",
                "[10,20]",
                true
            )? == r#""Invalid path expression with result 2""#
        );
        assert!(
            run_filter(
                "try (. as $r | [.] | pick($r | utf8bytelength)) catch .",
                r#""é""#,
                true
            )? == r#""Invalid path expression with result 2""#
        );
        Ok(())
    })
}

#[test]
fn fast_keys_at_returns_keys_for_small_16_boundary_16_17_empty_and_multi_doc_objects() {
    big(|| {
        let compact = fmt(true, false);
        let pretty = fmt(false, false);
        assert!(
            run_doc_bytes("keys", r#"{"b":1,"a":2}"#, compact, Style::Json)? == "[\"a\",\"b\"]\n"
        );
        assert!(
            run_doc_bytes("keys_unsorted", r#"{"b":1,"a":2}"#, compact, Style::Json)?
                == "[\"b\",\"a\"]\n"
        );
        assert!(
            run_doc_bytes("keys", r#"{"b":1,"a":2}"#, pretty, Style::Json)?
                == "[\n  \"a\",\n  \"b\"\n]\n"
        );
        assert!(run_doc_bytes("keys", "{}", compact, Style::Json)? == "[]\n");
        assert!(run_doc_bytes("keys_unsorted", "{}", compact, Style::Json)? == "[]\n");

        // Exact 16-key (DUP_SMALL_CAP) and 17-key (promoted HT) boundaries.
        let obj16 = r#"{"k16":16,"k01":1,"k02":2,"k03":3,"k04":4,"k05":5,"k06":6,"k07":7,"k08":8,"k09":9,"k10":10,"k11":11,"k12":12,"k13":13,"k14":14,"k15":15}"#;
        let want16 = "[\"k01\",\"k02\",\"k03\",\"k04\",\"k05\",\"k06\",\"k07\",\"k08\",\"k09\",\"k10\",\"k11\",\"k12\",\"k13\",\"k14\",\"k15\",\"k16\"]\n";
        let want16_u = "[\"k16\",\"k01\",\"k02\",\"k03\",\"k04\",\"k05\",\"k06\",\"k07\",\"k08\",\"k09\",\"k10\",\"k11\",\"k12\",\"k13\",\"k14\",\"k15\"]\n";
        assert!(run_doc_bytes("keys", obj16, compact, Style::Json)? == want16);
        assert!(run_doc_bytes("keys_unsorted", obj16, compact, Style::Json)? == want16_u);

        let obj17 = r#"{"k17":17,"k01":1,"k02":2,"k03":3,"k04":4,"k05":5,"k06":6,"k07":7,"k08":8,"k09":9,"k10":10,"k11":11,"k12":12,"k13":13,"k14":14,"k15":15,"k16":16}"#;
        let want17 = "[\"k01\",\"k02\",\"k03\",\"k04\",\"k05\",\"k06\",\"k07\",\"k08\",\"k09\",\"k10\",\"k11\",\"k12\",\"k13\",\"k14\",\"k15\",\"k16\",\"k17\"]\n";
        assert!(run_doc_bytes("keys", obj17, compact, Style::Json)? == want17);

        // Multi-doc DupScratch reuse: 17-key -> 2-key -> empty -> 16-key must never leak stale keys.
        {
            let multi = &*format!("{}\n{{\"z\":1,\"a\":2}}\n{{}}\n{}\n", obj17, obj16);
            let (rc1, out1, err1) = cli_text(multi, ["-c", "keys"])?;
            assert!(
                rc1 == 0
                    && err1 == ""
                    && out1 == *format!("{}[\"a\",\"z\"]\n[]\n{}", want17, want16)
            );
            let (rc2, out2, err2) = cli_text(multi, ["-c", "keys_unsorted"])?;
            assert!(
                rc2 == 0
                    && err2 == ""
                    && out2
                        == *format!(
                            "[\"k17\",\"k01\",\"k02\",\"k03\",\"k04\",\"k05\",\"k06\",\"k07\",\"k08\",\"k09\",\"k10\",\"k11\",\"k12\",\"k13\",\"k14\",\"k15\",\"k16\"]\n[\"z\",\"a\"]\n[]\n{}",
                            want16_u
                        )
            );
        }

        // Duplicate key fallback still deduplicates.
        assert!(run_doc_bytes("keys", r#"{"a":1,"a":2}"#, compact, Style::Json)? == "[\"a\"]\n");
        Ok(())
    })
}

#[test]
fn fast_fieldop_length_matches_jq_semantics_and_falls_back_cleanly_on_edge_cases() {
    big(|| {
        let compact = fmt(true, false);
        assert!(fast_accepts(".tags | length", b"{\"tags\":[]}")?);
        assert!(fast_accepts(".tags | length", b"{\"tags\": [ ] }")?);
        assert!(fast_accepts(
            ".tags | length",
            b"{\"tags\":[\"a\",\"b\",\"c\"]}"
        )?);
        assert!(fast_accepts(
            ".tags | length",
            b"{\"tags\":[1,[2,3],{\"a\":\"b,c\"},\"x\\\"]y\",true,false,null]}"
        )?);
        assert!(fast_accepts(".tags | length", b"{\"tags\":\"\"}")?);
        assert!(fast_accepts(".tags | length", b"{\"tags\":\"hello\"}")?);
        assert!(fast_accepts(".tags | length", b"{\"tags\":null}")?);
        assert!(fast_accepts(".tags | length", b"{}")?);
        assert!(fast_accepts(".tags | length", b"{\"tags\":{}}")?);
        assert!(fast_accepts(
            ".tags | length",
            b"{\"tags\":{\"a\":1,\"b\":2}}"
        )?);
        assert!(fast_accepts(
            ".tags | length",
            b"{\"tags\":[1],\"tags\":[1,2,3]}"
        )?);
        assert!(fast_accepts(
            ".a.b.c | length",
            b"{\"a\":{\"b\":{\"c\":[1,2,3,4]}}}"
        )?);
        assert!(fast_accepts(
            ".a.b | length",
            b"{\"a\":{\"b\":[1,2]},\"a\":{\"c\":1}}"
        )?);
        assert!(fast_accepts(
            ".a.b | length",
            b"{\"a\":{\"b\":[1,2]},\"a\":null}"
        )?);

        let utf8_str = r#"{"tags":"café"}"#;
        assert!(!fast_accepts(".tags | length", utf8_str)?);
        assert!(!fast_accepts(".tags | length", b"{\"tags\":\"a\\nb\"}")?);
        assert!(!fast_accepts(
            ".tags | length",
            b"{\"tags\":\"a\\uD83D\\uDE00b\"}"
        )?);
        assert!(!fast_accepts(
            ".tags | length",
            b"{\"tags\":{\"a\":1,\"a\":2}}"
        )?);
        assert!(!fast_accepts(
            ".tags | length",
            b"{\"tags\":{\"\\u0061\":1}}"
        )?);
        assert!(!fast_accepts(".tags | length", b"{\"tags\":true}")?);
        assert!(!fast_accepts(".tags | length", b"{\"tags\":false}")?);
        assert!(!fast_accepts(".tags | length", b"{\"tags\":-3}")?);
        assert!(!fast_accepts(".tags | length", b"{\"tags\":-0}")?);
        assert!(!fast_accepts(".tags | length", b"{\"tags\":1e5}")?);
        assert!(!fast_accepts(".tags | length", b"{\"\\u0074ags\":[1,2]}")?);
        assert!(!fast_accepts(
            ".tags | length",
            b"{\"tags\":[1],\"bad\":]}"
        )?);
        assert!(!fast_accepts(".tags | length", b"{\"tags\":[1,]}")?);
        assert!(!fast_accepts(".tags? | length", b"{\"tags\":[1]}")?);
        assert!(!fast_accepts(".tags | length", b"null")?);
        assert!(!fast_accepts(".tags | length", b"1")?);
        assert!(!fast_accepts(".tags | length", b"[1,2]")?);

        assert!(run_doc_bytes(".tags | length", b"{\"tags\":[]}", compact, Style::Json)? == "0\n");
        assert!(
            run_doc_bytes(".tags | length", b"{\"tags\": [ ] }", compact, Style::Json)? == "0\n"
        );
        assert!(
            run_doc_bytes(
                ".tags | length",
                b"{\"tags\":[1,[2,3],{\"a\":\"b,c\"},\"x\\\"]y\",true,false,null]}",
                compact,
                Style::Json
            )? == "7\n"
        );
        assert!(
            run_doc_bytes(
                ".tags | length",
                b"{\"tags\":\"hello\"}",
                compact,
                Style::Raw
            )? == "5\n"
        );
        assert!(
            run_doc_bytes(
                ".tags | length",
                b"{\"tags\":\"hello\"}",
                compact,
                Style::Join
            )? == "5"
        );
        assert!(run_doc_bytes(".tags | length", utf8_str, compact, Style::Json)? == "4\n");
        assert!(
            run_doc_bytes(
                ".tags | length",
                b"{\"tags\":\"a\\nb\"}",
                compact,
                Style::Json
            )? == "3\n"
        );
        assert!(
            run_doc_bytes(
                ".tags | length",
                b"{\"tags\":\"a\\uD83D\\uDE00b\"}",
                compact,
                Style::Json
            )? == "3\n"
        );
        assert!(
            run_doc_bytes(
                ".tags | length",
                b"{\"tags\":{\"a\":1,\"a\":2}}",
                compact,
                Style::Json
            )? == "1\n"
        );
        assert!(
            run_doc_bytes(
                ".tags | length",
                b"{\"tags\":{\"a\":1,\"b\":2}}",
                compact,
                Style::Json
            )? == "2\n"
        );
        assert!(
            run_doc_bytes(".tags | length", b"{\"tags\":null}", compact, Style::Json)? == "0\n"
        );
        assert!(run_doc_bytes(".tags | length", b"{}", compact, Style::Json)? == "0\n");
        assert!(run_doc_bytes(".tags | length", b"{\"tags\":-3}", compact, Style::Json)? == "3\n");
        assert!(run_doc_bytes(".tags | length", b"{\"tags\":-0}", compact, Style::Json)? == "0\n");
        assert!(
            run_doc_bytes(".tags | length", b"{\"tags\":-1.5}", compact, Style::Json)? == "1.5\n"
        );
        assert!(
            run_doc_bytes(
                ".tags | length",
                b"{\"tags\":[1],\"tags\":[1,2,3]}",
                compact,
                Style::Json
            )? == "3\n"
        );
        assert!(
            run_doc_bytes(
                ".a.b | length",
                b"{\"a\":{\"b\":[1,2]},\"a\":{\"c\":1}}",
                compact,
                Style::Json
            )? == "0\n"
        );
        assert!(
            run_doc_bytes(
                ".a.b | length",
                b"{\"a\":{\"b\":[1,2]},\"a\":null}",
                compact,
                Style::Json
            )? == "0\n"
        );
        assert!(
            run_doc_bytes(
                ".a.b | length",
                b"{\"a\":{\"b\":[1]},\"a\":{\"b\":[1,2,3]}}",
                compact,
                Style::Json
            )? == "3\n"
        );
        assert!(run_doc_bytes(".tags | length", b"null", compact, Style::Json)? == "0\n");

        let o17 = r#"{"tags":{"k0":0,"k1":1,"k2":2,"k3":3,"k4":4,"k5":5,"k6":6,"k7":7,"k8":8,"k9":9,"k10":10,"k11":11,"k12":12,"k13":13,"k14":14,"k15":15,"k16":16}}"#;
        let o17_dup = r#"{"tags":{"k0":0,"k1":1,"k2":2,"k3":3,"k4":4,"k5":5,"k6":6,"k7":7,"k8":8,"k9":9,"k10":10,"k11":11,"k12":12,"k13":13,"k14":14,"k15":15,"k16":16,"k0":99}}"#;
        {
            let (rc1, out1, err1) = cli_text(
                &*format!("{}\n{}\n{{\"tags\":{{\"a\":1}}}}\n", o17, o17_dup),
                [".tags | length"],
            )?;
            assert!(rc1 == 0 && err1 == "" && out1 == "17\n17\n1\n");
            let (rc_b, _, err_b) = cli_text("{\"tags\":true}\n", [".tags | length"])?;
            assert!(rc_b == 5 && err_b.contains("boolean (true) has no length"));
            let (rc_bad, _, _) = cli_text("{\"tags\":[1],\"bad\":]}\n", [".tags | length"])?;
            assert!(rc_bad == 5);
            let (rc_garb, out_garb, _) = cli_text("{\"tags\":[1]} garbage\n", [".tags | length"])?;
            assert!(rc_garb == 5 && out_garb == "1\n");
            let (rc_e, out_e, _) = cli_text("{\"tags\":[]}\n", ["-e", ".tags | length"])?;
            assert!(rc_e == 0 && out_e == "0\n");
            let (rc_j, out_j, _) = cli_text(
                "{\"tags\":[1,2]}\n{\"tags\":[]}\n",
                ["-j", ".tags | length"],
            )?;
            assert!(rc_j == 0 && out_j == "20");
            let (rc_u, out_u, _) = cli_text(
                "{\"tags\":[1]}\n{\"tags\":[2,3]}\n",
                ["--unbuffered", ".tags | length"],
            )?;
            assert!(rc_u == 0 && out_u == "1\n2\n");
            let (rc_sel, out_sel, _) = cli_text(
                "{\"ok\":true,\"tags\":[1,2]}\n{\"ok\":false,\"tags\":true}\n",
                ["select(.ok) | .tags | length"],
            )?;
            assert!(rc_sel == 0 && out_sel == "2\n");
            // Count modes must still raise runtime errors when a bool element lacks length.
            let (rc_ac, _, _) = cli_text(
                "[{\"tags\":[1]},{\"tags\":true}]\n",
                ["[.[] | .tags | length] | length"],
            )?;
            assert!(rc_ac == 5);
            let (rc_sc, _, _) = cli_text(
                "{\"tags\":[1]}\n{\"tags\":true}\n",
                ["-s", "map(.tags | length) | length"],
            )?;
            assert!(rc_sc == 5);
            let (rc_map, out_map, _) = cli_text(
                "[{\"tags\":[1]},{\"tags\":\"hi\"},{\"tags\":null}]\n",
                ["-c", "[.[] | .tags | length]"],
            )?;
            assert!(rc_map == 0 && out_map == "[1,2,0]\n");
            let (rc_sl, out_sl, _) =
                cli_text("{\"a\":1}{\"b\":2}\n[1,2]\n\"x\"\n123\n", ["-s", "length"])?;
            assert!(rc_sl == 0 && out_sl == "5\n");
            let (rc_sb, _, _) = cli_text("{\"a\":1}{bad}\n", ["-s", "length"])?;
            assert!(rc_sb == 5);
            let (rc_st, _, _) = cli_text("{\"a\":1}\n{\"b\":", ["-s", "length"])?;
            assert!(rc_st == 5);

            // Cross DUP_SMALL_CAP (32) with 34 keys to exercise dup_promote_ht and reset across rows.
            let o34 = r#"{"tags":{"k0":0,"k1":1,"k2":2,"k3":3,"k4":4,"k5":5,"k6":6,"k7":7,"k8":8,"k9":9,"k10":10,"k11":11,"k12":12,"k13":13,"k14":14,"k15":15,"k16":16,"k17":17,"k18":18,"k19":19,"k20":20,"k21":21,"k22":22,"k23":23,"k24":24,"k25":25,"k26":26,"k27":27,"k28":28,"k29":29,"k30":30,"k31":31,"k32":32,"k33":33}}"#;
            let o34_dup = r#"{"tags":{"k0":0,"k1":1,"k2":2,"k3":3,"k4":4,"k5":5,"k6":6,"k7":7,"k8":8,"k9":9,"k10":10,"k11":11,"k12":12,"k13":13,"k14":14,"k15":15,"k16":16,"k17":17,"k18":18,"k19":19,"k20":20,"k21":21,"k22":22,"k23":23,"k24":24,"k25":25,"k26":26,"k27":27,"k28":28,"k29":29,"k30":30,"k31":31,"k32":32,"k33":33,"k0":99,"k33":88}}"#;
            let (rc34, out34, err34) = cli_text(
                &*format!("{}\n{}\n{{\"tags\":{{\"a\":1}}}}\n", o34, o34_dup),
                [".tags | length"],
            )?;
            assert!(rc34 == 0 && err34 == "" && out34 == "34\n34\n1\n");

            // Adjacent concatenated values without whitespace for `-s length`.
            let (rc_adj1, out_adj1, err_adj1) = cli_text(r#"""{}"#, ["-s", "length"])?;
            assert!(rc_adj1 == 0 && err_adj1 == "" && out_adj1 == "2\n");
            let (rc_adj2, out_adj2, err_adj2) = cli_text(r#""a"123"#, ["-s", "length"])?;
            assert!(rc_adj2 == 0 && err_adj2 == "" && out_adj2 == "2\n");

            // Unescaped control byte (< 0x20) rejected for FieldOp.Length (both fast check and CLI).
            let (rc_ctl, _, _) = cli_text("{\"tags\":\"a\u{1}b\"}\n", [".tags | length"])?;
            assert!(rc_ctl == 5);

            // `-s map(.tags | length)` (MapInto) returns exact results and skips unsupported FastPlan.
            let (rc_sm, out_sm, err_sm) = cli_text(
                "{\"tags\":[1]}\n{\"tags\":[2,3]}\n",
                ["-c", "-s", "map(.tags | length)"],
            )?;
            assert!(rc_sm == 0 && err_sm == "" && out_sm == "[1,2]\n");
            let (rc_sme, _, _) = cli_text(
                "{\"tags\":[1]}\n{\"tags\":true}\n",
                ["-s", "map(.tags | length)"],
            )?;
            assert!(rc_sme == 5);
        }
        assert!(!fast_accepts(".tags | length", b"{\"tags\":\"a\x01b\"}")?);
        Ok(())
    })
}

#[test]
fn fast_emitkind_fieldarith_and_push_double_match_jq_semantics() {
    big(|| {
        let compact = fmt(true, false);
        assert!(fast_accepts(".x + 1", b"{\"x\":41}")?);
        assert!(fast_accepts(".x + 1", b"{\"x\":12.5}")?);
        assert!(fast_accepts(".x + 1", b"{\"x\":null}")?);
        assert!(fast_accepts(".x + 1", b"{}")?);
        assert!(fast_accepts(".x + 1.0", b"{}")?);
        assert!(fast_accepts(".x - 1", b"{\"x\":5}")?);
        assert!(fast_accepts("1 - .x", b"{\"x\":5}")?);
        assert!(fast_accepts("1 + .x", b"{\"x\":5}")?);
        assert!(fast_accepts("2 * .x", b"{\"x\":3.5}")?);
        assert!(fast_accepts(
            ".a.b + 1",
            b"{\"a\":{\"b\":1},\"a\":{\"b\":5}}"
        )?);
        assert!(fast_accepts(
            "select(.ok) | .x + 1",
            b"{\"ok\":true,\"x\":2}"
        )?);

        assert!(!fast_accepts(".x - 1", b"{\"x\":null}")?);
        assert!(!fast_accepts("1 - .x", b"{}")?);
        assert!(!fast_accepts(".x * 2", b"{\"x\":null}")?);
        assert!(!fast_accepts(".x + 1", b"{\"x\":true}")?);
        assert!(!fast_accepts(".x + 1", b"{\"x\":\"hi\"}")?);
        assert!(!fast_accepts(".x + 1", b"{\"x\":[1]}")?);
        assert!(!fast_accepts(".x + 1", b"{\"x\":{}}")?);
        assert!(!fast_accepts(".x + 1", b"{\"x\":9007199254740992}")?);
        assert!(!fast_accepts(".x + 1", b"{\"x\":1e20}")?);
        assert!(!fast_accepts(".x * 10", b"{\"x\":1e308}")?);
        assert!(!fast_accepts(".x * (-0)", b"{\"x\":1}")?);
        assert!(!fast_accepts(".x + 1", b"{\"\\u0078\":1}")?);
        assert!(!fast_accepts(".x + 1", b"{\"x\":1,\"bad\":]}")?);
        assert!(!fast_accepts(".x? + 1", b"{\"x\":1}")?);

        assert!(run_doc_bytes(".x + 1", b"{\"x\":12.5}", compact, Style::Json)? == "13.5\n");
        assert!(run_doc_bytes(".x + 1", b"{\"x\":12.0}", compact, Style::Json)? == "13\n");
        assert!(
            run_doc_bytes(".x + 0.2", b"{\"x\":0.1}", compact, Style::Json)?
                == "0.30000000000000004\n"
        );
        assert!(run_doc_bytes(".x + 1", b"{\"x\":null}", compact, Style::Json)? == "1\n");
        assert!(run_doc_bytes(".x + 1", b"{}", compact, Style::Json)? == "1\n");
        assert!(run_doc_bytes(".x + 1.0", b"{}", compact, Style::Json)? == "1.0\n");
        assert!(run_doc_bytes("1.0 + .x", b"{\"x\":null}", compact, Style::Json)? == "1.0\n");
        assert!(run_doc_bytes(".x + (-1)", b"{}", compact, Style::Json)? == "-1\n");
        assert!(run_doc_bytes(".x + (-1)", b"{\"x\":5}", compact, Style::Json)? == "4\n");
        assert!(run_doc_bytes("1 - .x", b"{\"x\":5}", compact, Style::Json)? == "-4\n");
        assert!(run_doc_bytes("2 * .x", b"{\"x\":3.5}", compact, Style::Json)? == "7\n");
        assert!(run_doc_bytes(".x + 0.0", b"{\"x\":-0.0}", compact, Style::Json)? == "0\n");
        assert!(run_doc_bytes(".x - 0.0", b"{\"x\":-0.0}", compact, Style::Json)? == "-0\n");
        assert!(run_doc_bytes("0 - .x", b"{\"x\":-0.0}", compact, Style::Json)? == "0\n");
        assert!(run_doc_bytes(".x * 0", b"{\"x\":-1}", compact, Style::Json)? == "-0\n");
        assert!(run_doc_bytes(".x * (-1)", b"{\"x\":0}", compact, Style::Json)? == "-0\n");
        assert!(
            run_doc_bytes(".x + 1", b"{\"x\":999999999999999}", compact, Style::Json)?
                == "1000000000000000\n"
        );
        assert!(
            run_doc_bytes(".x - 1", b"{\"x\":-999999999999999}", compact, Style::Json)?
                == "-1000000000000000\n"
        );
        assert!(
            run_doc_bytes(".x + 1", b"{\"x\":9999999999999999}", compact, Style::Json)?
                == "1e+16\n"
        );
        assert!(
            run_doc_bytes(".x + 1", b"{\"x\":9007199254740991}", compact, Style::Json)?
                == "9007199254740992\n"
        );
        assert!(
            run_doc_bytes(".x + 1", b"{\"x\":9007199254740992}", compact, Style::Json)?
                == "9007199254740992\n"
        );
        assert!(run_doc_bytes(".x + 1", b"{\"x\":1e20}", compact, Style::Json)? == "1e+20\n");
        assert!(
            run_doc_bytes(".x * 31622776", b"{\"x\":31622776}", compact, Style::Json)?
                == "999999961946176\n"
        );
        assert!(
            run_doc_bytes(".x * 31622777", b"{\"x\":31622777}", compact, Style::Json)?
                == "1000000025191729\n"
        );
        assert!(
            run_doc_bytes(
                ".a.b + 1",
                b"{\"a\":{\"b\":1},\"a\":{\"b\":5}}",
                compact,
                Style::Json
            )? == "6\n"
        );
        assert!(
            run_doc_bytes(
                ".a.b + 1",
                b"{\"a\":{\"b\":1},\"a\":null}",
                compact,
                Style::Json
            )? == "1\n"
        );
        assert!(run_doc_bytes(".x + 1", b"{\"x\":2}", compact, Style::Join)? == "3");

        // Plain-range fast path boundaries in push_double.
        assert!(format_double_str(0.0) == "0");
        assert!(format_double_str(-0.0) == "-0");
        assert!(format_double_str(0.0001) == "0.0001");
        assert!(format_double_str(-0.0001) == "-0.0001");
        assert!(format_double_str(0.00009) == "9e-05");
        assert!(format_double_str(0.00009999999999999999) == "9.999999999999999e-05");
        assert!(format_double_str(0.00012345678901234567) == "0.00012345678901234567");
        assert!(format_double_str(1e15) == "1000000000000000");
        assert!(format_double_str(9999999999999998.0) == "9999999999999998");
        assert!(format_double_str(1e16) == "1e+16");
        assert!(format_double_str(f64::NAN) == "null");
        assert!(format_double_str(1.0 / 0.0) == "1.7976931348623157e+308");
        assert!(format_double_str(-1.0 / 0.0) == "-1.7976931348623157e+308");

        {
            let (rc_e, out_e, _) = cli_text("{\"x\":1}\n", ["-e", ".x - 1"])?;
            assert!(rc_e == 0 && out_e == "0\n");
            let (rc_s, _, _) = cli_text("{\"x\":null}\n", [".x - 1"])?;
            assert!(rc_s == 5);
            let (rc_rs, _, _) = cli_text("{\"x\":null}\n", ["1 - .x"])?;
            assert!(rc_rs == 5);
            let (rc_m, _, _) = cli_text("{\"x\":null}\n", [".x * 2"])?;
            assert!(rc_m == 5);
            let (rc_b, _, _) = cli_text("{\"x\":true}\n", [".x + 1"])?;
            assert!(rc_b == 5);
            let (rc_map, out_map, _) = cli_text(
                "[{\"x\":1},{\"x\":2.5},{\"x\":null}]\n",
                ["-c", "[.[] | .x + 1]"],
            )?;
            assert!(rc_map == 0 && out_map == "[2,3.5,1]\n");
            let (rc_sc, _, _) = cli_text(
                "{\"x\":1}\n{\"x\":\"bad\"}\n",
                ["-s", "map(.x + 1) | length"],
            )?;
            assert!(rc_sc == 5);
            // ArrayAgg.Count must still reject non-numeric elements in FieldArith.
            let (rc_ac, _, _) =
                cli_text("[{\"x\":1},{\"x\":\"bad\"}]\n", ["[.[] | .x + 1] | length"])?;
            assert!(rc_ac == 5);
            // `--argjson` edge numbers (-0 and 1.0) in FieldArith.
            let (rc_nz1, out_nz1, err_nz1) =
                cli_text("{\"x\":1}\n", ["--argjson", "k", "-0", ".x * $k"])?;
            assert!(rc_nz1 == 0 && err_nz1 == "" && out_nz1 == "-0\n");
            let (rc_nz2, out_nz2, err_nz2) =
                cli_text("{\"x\":-0}\n", ["--argjson", "k", "-0", ".x + $k"])?;
            assert!(rc_nz2 == 0 && err_nz2 == "" && out_nz2 == "-0\n");
            let (rc_f1, out_f1, err_f1) = cli_text("{}\n", ["--argjson", "k", "1.0", ".x + $k"])?;
            assert!(rc_f1 == 0 && err_f1 == "" && out_f1 == "1.0\n");
        }
        // Flipped `1 - .x` around the 15-digit checked_arith_i64 bound and 18-digit integers.
        assert!(
            run_doc_bytes("1 - .x", b"{\"x\":999999999999999}", compact, Style::Json)?
                == "-999999999999998\n"
        );
        assert!(
            run_doc_bytes("1 - .x", b"{\"x\":1000000000000000}", compact, Style::Json)?
                == "-999999999999999\n"
        );
        assert!(
            run_doc_bytes(
                "1 - .x",
                b"{\"x\":100000000000000000}",
                compact,
                Style::Json
            )? == "-1e+17\n"
        );
        assert!(
            run_doc_bytes(
                "1 - .x",
                b"{\"x\":-100000000000000000}",
                compact,
                Style::Json
            )? == "1e+17\n"
        );
        assert!(
            run_doc_bytes(
                "1 - .x",
                b"{\"x\":999999999999999999}",
                compact,
                Style::Json
            )? == "-1e+18\n"
        );
        assert!(
            run_doc_bytes(
                "1 - .x",
                b"{\"x\":-999999999999999999}",
                compact,
                Style::Json
            )? == "1e+18\n"
        );
        assert!(safe_arith(Bin::Sub, 1, i64::MIN).is_none());
        assert!(safe_arith(Bin::Add, 1, i64::MAX).is_none());
        Ok(())
    })
}

#[test]
fn slurp_length_handles_multi_chunk_pump_splits_and_slurp_fast_plan_rejects_mapinto_fieldop_length()
{
    big(|| {
        assert!(Fold::new(parse_query("map(.tags | length)")?).row.is_none());
        assert!(
            Fold::new(parse_query("map(select(.a > 0) | .tags | length)")?)
                .row
                .is_some()
        );
        {
            let mut ctx = make_ctx(parse_query("length")?, fmt(true, false), true);
            let mut cur = Cursor::new();
            for ch in ["{\"a\":", "1}{\"b\":2}\n\"ab", "c\"12", "3\"\"{}"] {
                feed(&mut ctx, &mut cur, ch.as_bytes(), false)?;
            }
            feed(&mut ctx, &mut cur, b"", true)?;
            slurped(&mut ctx)?;
            assert!(cur.b.rest().is_empty());
            assert!(output(&ctx) == "6\n");
        }
        Ok(())
    })
}
