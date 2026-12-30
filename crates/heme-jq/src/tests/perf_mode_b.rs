//! `apps/bjq/perf_mode_b_tests.blood`.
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

// Mode B performance contracts: the zero-allocation JSON string scanner, zero-DOM fast paths
// over UTF-8 and escaped sibling keys, Ast-level read/identity tables, and owned pipe steps.
pub(crate) fn scan_ok(data: &[u8]) -> bool {
    match scan_json_str_span(data, 0) {
        Some((end, esc)) => end == data.len() as u64 && !esc,
        None => false,
    }
}

pub(crate) fn scan_esc(data: &[u8]) -> bool {
    match scan_json_str_span(data, 0) {
        Some((end, esc)) => end == data.len() as u64 && esc,
        None => false,
    }
}

pub(crate) fn scan_bad(data: &[u8]) -> bool {
    matches!(scan_json_str_span(data, 0), None)
}

pub(crate) fn quoted_bytes(inner: &[u8]) -> Bytes {
    let mut b: Bytes = Bytes::new();
    rt::push_byte(&mut b, 34);
    rt::push_bytes(&mut b, inner);
    rt::push_byte(&mut b, 34);
    b
}

#[test]
fn scan_json_str_span_accepts_valid_utf_8_and_escapes() {
    rt::testing::check(|| {
        assert!(scan_ok(b"\"\""));
        assert!(scan_ok(b"\"abc\""));
        let utf8: Vec<u8> = "\"café 日本語 😀\"".as_bytes().to_vec();
        assert!(scan_ok(&utf8));
        assert!(scan_esc(b"\"\\u007f\""));
        assert!(scan_esc(b"\"\\n\""));
        assert!(scan_esc(b"\"\\t\\r\\b\\f\""));
        assert!(scan_esc(b"\"\\\"\""));
        assert!(scan_esc(b"\"\\\\\""));
        assert!(scan_esc(b"\"\\/\""));
        assert!(scan_esc(b"\"\\u0041\""));
        assert!(scan_esc(b"\"\\u00e9\""));
        assert!(scan_esc(b"\"\\uD83D\\uDE00\""));
        let with_suffix: &[u8] = b"\"a\\nb\"xyz";
        assert!(matches!(
            scan_json_str_span(with_suffix, 0),
            Some((6, true))
        ));
        Ok(())
    });
}

#[test]
fn scan_json_str_span_rejects_malformed_strings() {
    rt::testing::check(|| {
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
        let ctl: Bytes = quoted_bytes(&[1]);
        assert!(scan_bad(&ctl));
        let nl: Bytes = quoted_bytes(&[10]);
        assert!(scan_bad(&nl));
        let cont: Bytes = quoted_bytes(&[0x82]);
        assert!(scan_bad(&cont));
        let overlong: Bytes = quoted_bytes(&[0xc0, 0x80]);
        assert!(scan_bad(&overlong));
        let surr: Bytes = quoted_bytes(&[0xed, 0xa0, 0x80]);
        assert!(scan_bad(&surr));
        let big: Bytes = quoted_bytes(&[0xf4, 0x90, 0x80, 0x80]);
        assert!(scan_bad(&big));
        let trunc: Bytes = quoted_bytes(&[0xe2, 0x82]);
        assert!(scan_bad(&trunc));
        let ok: Bytes = quoted_bytes(&[0xf0, 0x9f, 0x98, 0x80]);
        assert!(scan_ok(&ok));
        Ok(())
    });
}

/// Runs the object fast plan over data, mirroring engine_tests' helper.
pub(crate) fn fast_obj_accepts(filter: &str, data: &[u8]) -> Result<bool, Fault> {
    let vars: Vec<Var> = Vec::new();
    let ast: Ast = parse_query(rt::owned(&filter), vars)?;
    let root: NodeId = ast.root;
    let fmt: Format = Format {
        compact: true,
        sorted: false,
        zero: false,
        indent: 2,
        tab: false,
        ascii: false,
        color: false,
        seq: false,
    };
    let style: EmitStyle = EmitStyle::Json;
    let plan: FastPlan = match fast_plan_of(&ast, root, fmt, style) {
        Some(value) => value,
        None => return Ok(false),
    };
    let at: u64 = skip_json_space(data, 0);
    if at >= data.len() as u64 || data[at as usize] != 123 {
        return Ok(false);
    }
    let mut out: Bytes = Bytes::new();
    let mut slots: Vec<Span> = make_slots(plan.slot_count);
    let mut dup: DupScratch = make_dup_scratch();
    match fast_plan_at_mode(
        &mut out, &mut slots, &mut dup, data, at, &plan, fmt, style, false,
    ) {
        StepOutcome::Emitted { end, .. } => Ok(skip_json_space(data, end) == data.len() as u64),
        StepOutcome::Skipped(end) => Ok(skip_json_space(data, end) == data.len() as u64),
        StepOutcome::Fallback => Ok(false),
    }
}

/// Runs the array fast plan over data, mirroring the direct_at road.
pub(crate) fn fast_arr_accepts(filter: &str, data: &[u8]) -> Result<bool, Fault> {
    let ctx: Ctx = make_test_ctx(filter)?;
    let plan: ArrayFastPlan = match &ctx.direct {
        DirectPlan::Array(plan) => plan.clone(),
        _ => return Ok(false),
    };
    let at: u64 = skip_json_space(data, 0);
    if at >= data.len() as u64 || data[at as usize] != 91 {
        return Ok(false);
    }
    let slot_count: u64 = match &plan.elem {
        Some(fp) => fp.slot_count,
        None => 0,
    };
    let mut out: Bytes = Bytes::new();
    let mut slots: Vec<Span> = make_slots(slot_count);
    let mut dup: DupScratch = make_dup_scratch();
    let fmt: Format = Format {
        compact: true,
        sorted: false,
        zero: false,
        indent: 2,
        tab: false,
        ascii: false,
        color: false,
        seq: false,
    };
    match fast_array_at(
        &mut out,
        &mut slots,
        &mut dup,
        data,
        at,
        &plan,
        fmt,
        EmitStyle::Json,
    ) {
        StepOutcome::Emitted { end, .. } => Ok(skip_json_space(data, end) == data.len() as u64),
        StepOutcome::Skipped(end) => Ok(skip_json_space(data, end) == data.len() as u64),
        StepOutcome::Fallback => Ok(false),
    }
}

pub(crate) fn identity_fast_accepts(data: &[u8]) -> bool {
    let mut out: Bytes = Bytes::new();
    let mut dup: DupScratch = make_dup_scratch();
    let mut span: u64 = 0;
    match fast_identity_compact_at(
        &mut out,
        &mut dup,
        data,
        0,
        true,
        EmitStyle::Json,
        &mut span,
    ) {
        StepOutcome::Emitted { end, .. } => skip_json_space(data, end) == data.len() as u64,
        _ => false,
    }
}

#[test]
fn escaped_sibling_keys_skip_fast_paths_unless_referenced() {
    rt::testing::check(|| {
        let fmt: Format = Format {
            compact: true,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        assert_eq!(
            &*run_doc_bytes(
                ".",
                b"{\"id\":1,\"x\\ty\":\"hello\\nworld\",\"u\\u0069d\":2}",
                fmt,
                EmitStyle::Json
            )?,
            "{\"id\":1,\"x\\ty\":\"hello\\nworld\",\"uid\":2}\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".",
                b"{\"a\":1,\"\\u0061\":2,\"b\":3}",
                fmt,
                EmitStyle::Json
            )?,
            "{\"a\":2,\"b\":3}\n"
        );
        assert_eq!(
            &*run_doc_bytes(".", b"{\"\\u0061\":1,\"a\":2}", fmt, EmitStyle::Json)?,
            "{\"a\":2}\n"
        );
        let utf8_doc: Vec<u8> = "{\"caf\\u00e9\":\"ok\",\"emoji\\u0021\":\"😀\"}"
            .as_bytes()
            .to_vec();
        assert_eq!(
            &*run_doc_bytes(".", &utf8_doc, fmt, EmitStyle::Json)?,
            "{\"café\":\"ok\",\"emoji!\":\"😀\"}\n"
        );
        assert_eq!(
            &*run_doc_bytes(".", b"\"a\\nb\"", fmt, EmitStyle::Raw)?,
            "a\nb\n"
        );
        assert_eq!(
            &*run_doc_bytes(".", b"{\"a\":\"x\\u007fy\"}", fmt, EmitStyle::Json)?,
            "{\"a\":\"x\\u007fy\"}\n"
        );
        assert_eq!(
            &*run_doc_bytes(".", b"{\"s\":\"\\uD83D\\uDE00\"}", fmt, EmitStyle::Json)?,
            "{\"s\":\"😀\"}\n"
        );
        let identity_doc: Vec<u8> = "{\"id\":1,\"note\\u0074\":\"x\",\"emoji\\u0021\":\"😀\"}"
            .as_bytes()
            .to_vec();
        assert!(identity_fast_accepts(&identity_doc));
        assert!(!identity_fast_accepts(b"{\"a\":1,\"\\u0061\":2}"));
        assert!(!identity_fast_accepts(b"{\"id\":1,\"x\":\"\\uD800\"}"));
        assert!(fast_obj_accepts(
            ".id",
            b"{\"id\":3,\"note\\u0074\":\"x\"}"
        )?);
        assert!(!fast_obj_accepts(
            ".id",
            b"{\"\\u0069d\":3,\"note\\u0074\":\"x\"}"
        )?);
        let obj_utf8: Vec<u8> = "{\"status\":500,\"x\\u0074\":\"é😀\"}".as_bytes().to_vec();
        assert!(fast_obj_accepts(
            "select(.status >= 400) | {id}",
            &obj_utf8
        )?);
        assert!(!fast_obj_accepts(
            "select(.status >= 400) | {id}",
            b"{\"\\u0073tatus\":500,\"id\":1}"
        )?);
        let arr_utf8: Vec<u8> =
            "[{\"id\":1,\"note\\u0074\":\"x\"},{\"id\":2,\"emoji\\u0021\":\"😀\"}]"
                .as_bytes()
                .to_vec();
        assert!(fast_arr_accepts(".[].id", &arr_utf8)?);
        assert!(!fast_arr_accepts(
            ".[].id",
            b"[{\"\\u0069d\":1},{\"id\":2}]"
        )?);
        assert_eq!(
            &*run_doc_bytes(".id", b"{\"id\":7}", fmt, EmitStyle::Json)?,
            "7\n"
        );
        assert_eq!(
            &*run_doc_bytes(".[].id", b"[{\"id\":1},{\"id\":2}]", fmt, EmitStyle::Json)?,
            "1\n2\n"
        );
        Ok(())
    });
}

#[test]
fn reads_dot_and_same_read_eq_tables_are_precomputed_on_ast() {
    rt::testing::check(|| {
        let ast1: Ast = parse_query(Str::lit(".[] as $x | $x.id"), Vec::new())?;
        let body1: NodeId = match &ast1.nodes[ast1.root.raw as usize] {
            Node::Bind { body, .. } => *body,
            _ => ast1.root,
        };
        assert!(matches!(
            ast1.nodes[ast1.root.raw as usize],
            Node::Bind { .. }
        ));
        assert!(ast1.reads_dot[ast1.root.raw as usize]);
        assert!(!reads_dot_at(&ast1, body1));
        assert_eq!(
            &*run_filter(".[] as $x | $x.id", "[{\"id\":1},{\"id\":2}]", true)?,
            "1\n2"
        );
        let ast2: Ast = parse_query(Str::lit("[.[] as $x | [., $x.id]]"), Vec::new())?;
        let body2: NodeId = match &ast2.nodes[ast2.root.raw as usize] {
            Node::Bind { body, .. } => *body,
            _ => ast2.root,
        };
        assert!(reads_dot_at(&ast2, body2));
        assert_eq!(
            &*run_filter("[.[] as $x | [., $x.id]]", "[{\"id\":1},{\"id\":2}]", true)?,
            "[[[{\"id\":1},{\"id\":2}],1],[[{\"id\":1},{\"id\":2}],2]]"
        );
        assert_eq!(
            &*run_filter("[.[] as $x | [., $x.id]]", "[{\"id\":1}]", true)?,
            "[[[{\"id\":1}],1]]"
        );
        let ast3: Ast = parse_query(Str::lit("def f: if . then f else 1 end; f"), Vec::new())?;
        assert!(reads_dot_at(&ast3, ast3.root));
        let same: Ast = parse_query(Str::lit("{\"a\":1} | .a == .a"), Vec::new())?;
        let diff: Ast = parse_query(Str::lit("{\"a\":1} | .a == .b"), Vec::new())?;
        let nan_self: Ast = parse_query(Str::lit("nan | . == ."), Vec::new())?;
        let nan_index: Ast = parse_query(Str::lit("[nan] | .[0] == .[0]"), Vec::new())?;
        assert!(binary_same_read(&same));
        assert!(!binary_same_read(&diff));
        assert!(binary_same_read(&nan_self));
        assert!(binary_same_read(&nan_index));
        assert_eq!(&*run_filter("[nan] | . == .", "null", true)?, "true");
        assert_eq!(&*run_filter("[nan] | . != .", "null", true)?, "false");
        assert_eq!(&*run_filter("[nan] | .[0] == .[0]", "null", true)?, "false");
        assert_eq!(&*run_filter("[nan] | .[0] != .[0]", "null", true)?, "true");
        assert_eq!(
            &*run_filter("{\"a\":[nan]} | .a == .a", "null", true)?,
            "true"
        );
        Ok(())
    });
}

pub(crate) fn binary_same_read(ast: &Ast) -> bool {
    for i in 0..ast.nodes.len() as u64 {
        if matches!(ast.nodes[i as usize], Node::Binary { op: BinOp::Eq, .. }) {
            return ast.same_read_eq[i as usize];
        }
    }
    false
}

#[test]
fn owned_pipe_steps_preserve_filter_semantics() {
    rt::testing::check(|| {
        assert_eq!(&*run_filter(".[] | .id?", "[1,{\"id\":2}]", true)?, "2");
        assert_eq!(&*run_filter("[1,2] | .[-1]", "null", true)?, "2");
        assert_eq!(
            &*run_filter("{\"a\":{\"b\":[10,20]}} | .a.b[1]", "null", true)?,
            "20"
        );
        assert_eq!(
            &*run_filter("{\"a\":[0,1,2,3,4]} | .a[1:3]", "null", true)?,
            "[1,2]"
        );
        assert_eq!(
            &*run_filter("[{\"id\":1},{\"id\":2}] | .[] | \"x\"", "null", true)?,
            "\"x\"\n\"x\""
        );
        assert_eq!(
            &*run_filter("first(.[] as $x | $x.id)", "[{\"id\":1},{\"id\":2}]", true)?,
            "1"
        );
        assert_eq!(
            &*run_filter(
                "limit(2; .[] as $x | $x.id)",
                "[{\"id\":1},{\"id\":2},{\"id\":3}]",
                true
            )?,
            "1\n2"
        );
        assert_eq!(
            &*run_filter(".[] as $x | {all: ., id: $x.id}", "[{\"id\":1}]", true)?,
            "{\"all\":[{\"id\":1}],\"id\":1}"
        );
        Ok(())
    });
}

#[test]
fn borrowed_variable_pipes_and_bind_fast_paths_preserve_semantics() {
    rt::testing::check(|| {
        let rows = "[{\"id\":1,\"k\":\"a\"},{\"id\":2,\"k\":\"b\"}]";
        assert_eq!(
            &*run_filter(". as $root | .[] | {id, n: ($root | length)}", rows, true)?,
            "{\"id\":1,\"n\":2}\n{\"id\":2,\"n\":2}"
        );
        assert_eq!(
            &*run_filter(
                ". as $r | ($r.a.b | length)",
                "{\"a\":{\"b\":[10,20,30]}}",
                true
            )?,
            "3"
        );
        assert_eq!(
            &*run_filter(". as $r | ($r.missing? | length)", "{}", true)?,
            "0"
        );
        assert_eq!(
            &*run_filter("1 as $r | ($r.missing? | length)", "null", true)?,
            ""
        );
        assert_eq!(
            &*run_filter("1 as $r | ($r[0]? | length)", "null", true)?,
            ""
        );
        assert_eq!(
            &*run_filter(
                ". as $r | ($r.a[1] | length)",
                "{\"a\":[\"x\",\"hello\"]}",
                true
            )?,
            "5"
        );
        assert_eq!(
            &*run_filter(". as $r | ($r | keys)", "{\"b\":1,\"a\":2}", true)?,
            "[\"a\",\"b\"]"
        );
        assert_eq!(
            &*run_filter(". as $r | ($r | keys_unsorted)", "{\"b\":1,\"a\":2}", true)?,
            "[\"b\",\"a\"]"
        );
        assert_eq!(
            &*run_filter(". as $r | ($r | type)", "{\"a\":1}", true)?,
            "\"object\""
        );
        assert_eq!(
            &*run_filter(". as $r | ($r | utf8bytelength)", "\"é\"", true)?,
            "2"
        );
        assert_eq!(&*run_filter(". as $r | ($r | not)", "false", true)?, "true");
        assert_eq!(
            &*run_filter(". as $r | ($r | tonumber)", "\"42\"", true)?,
            "42"
        );
        assert_eq!(
            &*run_filter(". as $r | ($r | tostring)", "42", true)?,
            "\"42\""
        );
        assert_eq!(
            &*run_filter(". as $r | ($r | ascii_upcase)", "\"Ab\"", true)?,
            "\"AB\""
        );
        assert_eq!(
            &*run_filter(". as $r | ($r | ascii_downcase)", "\"Ab\"", true)?,
            "\"ab\""
        );
        assert_eq!(
            &*run_filter(". as $r | [$r | empty | .a]", "{\"a\":1}", true)?,
            "[]"
        );
        assert_eq!(
            &*run_filter(". as $r | ($r.a + 1)", "{\"a\":4}", true)?,
            "5"
        );
        assert_eq!(
            &*run_filter(". as $r | ($r | length) + 1", "[1,2,3]", true)?,
            "4"
        );
        assert_eq!(
            &*run_filter(
                ". as $r | [1,2] | .[] | select(. > 1) | $r | length",
                "[10,20,30]",
                true
            )?,
            "3"
        );
        assert_eq!(
            &*run_filter(
                ". as $r | {x: ($r | length), y: ($r | type)} | .x",
                "[1,2]",
                true
            )?,
            "2"
        );
        assert!(refuses("1 as $r | $r.a", "null"));
        assert!(refuses("true as $r | ($r | length)", "null"));
        assert_eq!(
            &*run_filter("try (1 as $r | $r.a) catch \"err\"", "null", true)?,
            "\"err\""
        );
        assert_eq!(
            &*run_filter(
                "try (true as $r | ($r | length)) catch \"err\"",
                "null",
                true
            )?,
            "\"err\""
        );
        assert_eq!(&*run_filter(".[] as $x | $x.id", rows, true)?, "1\n2");
        assert_eq!(&*run_filter(".[] as $x | $x", "[1,2]", true)?, "1\n2");
        assert_eq!(&*run_filter(".[] as $x | . | length", rows, true)?, "2\n2");
        assert_eq!(
            &*run_filter(". as $x | .[] as $x | $x.id", rows, true)?,
            "1\n2"
        );
        assert_eq!(
            &*run_filter(".[] as $x | . as $y | [$x.id, ($y | length)]", rows, true)?,
            "[1,2]\n[2,2]"
        );
        assert_eq!(
            &*run_filter(".[] as [$a] ?// $a | $a", "[[1],2]", true)?,
            "1\n2"
        );
        // Zero-DOM array fast plan accepts `.[] as $x | $x...` and rejects dot-reading or inner-var tails.
        let fmt = Format {
            compact: false,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        let compact_fmt = Format {
            compact: true,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        assert!(matches!(
            make_test_ctx(".[] as $x | $x.id")?.direct,
            DirectPlan::Array(_)
        ));
        assert!(matches!(
            make_test_ctx(".items[] as $x | $x.id")?.direct,
            DirectPlan::Array(_)
        ));
        assert!(matches!(
            make_test_ctx(".[] as $x | $x | select(.id > 1) | .id")?.direct,
            DirectPlan::Array(_)
        ));
        assert!(!matches!(
            make_test_ctx(".[] as $x | $x")?.direct,
            DirectPlan::Array(_)
        ));
        assert!(!matches!(
            make_test_ctx(".[] as $x | . | length")?.direct,
            DirectPlan::Array(_)
        ));
        assert!(!matches!(
            make_test_ctx(".[] as $x | . | .id")?.direct,
            DirectPlan::Array(_)
        ));
        assert!(!matches!(
            make_test_ctx(".[] as $x | $x | {a: $x.id}")?.direct,
            DirectPlan::Array(_)
        ));
        assert!(!matches!(
            make_test_ctx(".[] as $a ?// $b | $a.id")?.direct,
            DirectPlan::Array(_)
        ));
        assert_eq!(
            &*run_doc_bytes(".[] as $x | $x.id", rows.as_bytes(), fmt, EmitStyle::Json)?,
            "1\n2\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".items[] as $x | $x.id",
                b"{\"items\":[{\"id\":3},{\"id\":4}]}",
                compact_fmt,
                EmitStyle::Json
            )?,
            "3\n4\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".[] as $x | . | length",
                rows.as_bytes(),
                compact_fmt,
                EmitStyle::Json
            )?,
            "2\n2\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ". as $root | .[] | {id, n: ($root | length)}",
                rows.as_bytes(),
                compact_fmt,
                EmitStyle::Json
            )?,
            "{\"id\":1,\"n\":2}\n{\"id\":2,\"n\":2}\n"
        );
        {
            let _layer_2 = rt::sys::MemFs::provide();

            let (rc, out, err) = cli_text(
                "null",
                &[
                    Str::lit("-cn"),
                    Str::lit("--argjson"),
                    Str::lit("r"),
                    Str::lit("[1,2,3]"),
                    Str::lit("$r | length"),
                ],
            )?;
            assert!(rc == 0 && out == "3\n" && err == "");
            let (rc2, out2, err2) = cli_text(
                rows,
                &[
                    Str::lit("-c"),
                    Str::lit("--argjson"),
                    Str::lit("x"),
                    Str::lit("99"),
                    Str::lit(".[] as $x | $x | {a: $x.id}"),
                ],
            )?;
            assert!(rc2 == 0 && out2 == "{\"a\":1}\n{\"a\":2}\n" && err2 == "");
            let (rc3, out3, err3) = cli_text(
                rows,
                &[
                    Str::lit("-c"),
                    Str::lit("--argjson"),
                    Str::lit("y"),
                    Str::lit("99"),
                    Str::lit(".[] as $x | $x | {id, y: $y}"),
                ],
            )?;
            assert!(rc3 == 0 && out3 == "{\"id\":1,\"y\":99}\n{\"id\":2,\"y\":99}\n" && err3 == "");
            Ok(())
        }
    });
}

#[test]
fn root_bound_array_fast_plan_and_memoized_pure_variable_binds() {
    rt::testing::check(|| {
        let rows = "[{\"id\":1},{\"id\":2}]";
        let compact = Format {
            compact: true,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        let sorted = Format {
            compact: true,
            sorted: true,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        let pretty = Format {
            compact: false,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        // Zero-DOM array fast plan accepts top-level `. as $$root` with `($$root | length)` or unused `$$root`.
        assert!(matches!(
            make_test_ctx(". as $root | .[] | {id, n: ($root | length)}")?.direct,
            DirectPlan::Array(_)
        ));
        assert!(matches!(
            make_test_ctx(". as $root | .items[] | {id, n: ($root | length)}")?.direct,
            DirectPlan::Array(_)
        ));
        assert!(matches!(
            make_test_ctx(". as $root | .[] | select(.id == 1) | {id, n: ($root | length)}")?
                .direct,
            DirectPlan::Array(_)
        ));
        assert!(matches!(
            make_test_ctx(". as $root | .[] | {id}")?.direct,
            DirectPlan::Array(_)
        ));
        assert!(matches!(
            make_test_ctx(". as $root | .[] | {id, n: ($root | length), x: (.id + 1)}")?.direct,
            DirectPlan::Array(_)
        ));
        assert_eq!(
            &*run_doc_bytes(
                ". as $root | .[] | {id, n: ($root | length), x: (.id + 1)}",
                rows.as_bytes(),
                compact,
                EmitStyle::Json
            )?,
            "{\"id\":1,\"n\":2,\"x\":2}\n{\"id\":2,\"n\":2,\"x\":3}\n"
        );
        assert!(matches!(
            run_doc_bytes(
                ". as $root | .[] | {id, n: ($root | length), x: (.id + 1)}",
                b"[{\"id\":\"bad\"}]",
                compact,
                EmitStyle::Json
            ),
            Err(_)
        ));
        assert!(!matches!(
            make_test_ctx(". as $root | .[] | {id, n: ($root | length), x: (.id | tostring)}")?
                .direct,
            DirectPlan::Array(_)
        ));
        assert!(!matches!(
            make_test_ctx(". as $root | .[] | {a: $root.x}")?.direct,
            DirectPlan::Array(_)
        ));
        assert!(!matches!(
            make_test_ctx(". as $root | .[] | select($root | length) | {id}")?.direct,
            DirectPlan::Array(_)
        ));
        assert!(!matches!(
            make_test_ctx(". as $root | .[] | . as $r2 | {id, n: ($root | length)}")?.direct,
            DirectPlan::Array(_)
        ));
        assert_eq!(
            &*run_doc_bytes(
                ". as $root | .[] | {id, n: ($root | length)}",
                rows.as_bytes(),
                compact,
                EmitStyle::Json
            )?,
            "{\"id\":1,\"n\":2}\n{\"id\":2,\"n\":2}\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ". as $root | .[] | {id, n: ($root | length)}",
                b"[]",
                compact,
                EmitStyle::Json
            )?,
            ""
        );
        assert_eq!(
            &*run_doc_bytes(
                ". as $root | .[] | select(.id == 1) | {id, n: ($root | length)}",
                rows.as_bytes(),
                compact,
                EmitStyle::Json
            )?,
            "{\"id\":1,\"n\":2}\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ". as $root | .[] | {n: ($root | length), id}",
                rows.as_bytes(),
                sorted,
                EmitStyle::Json
            )?,
            "{\"id\":1,\"n\":2}\n{\"id\":2,\"n\":2}\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ". as $root | .[] | {id, n: ($root | length)}",
                b"[{\"id\":1}]",
                pretty,
                EmitStyle::Json
            )?,
            "{\n  \"id\": 1,\n  \"n\": 1\n}\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ". as $root | .items[] | {id, n: ($root | length)}",
                b"{\"items\":[{\"id\":7}],\"a\":2}",
                compact,
                EmitStyle::Json
            )?,
            "{\"id\":7,\"n\":2}\n"
        );
        // Duplicate root key falls back so `length` counts unique keys (2, not 3).
        assert_eq!(
            &*run_doc_bytes(
                ". as $root | .items[] | {id, n: ($root | length)}",
                b"{\"a\":1,\"a\":2,\"items\":[{\"id\":7}]}",
                compact,
                EmitStyle::Json
            )?,
            "{\"id\":7,\"n\":2}\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ". as $root | .[] | {id}",
                rows.as_bytes(),
                compact,
                EmitStyle::Json
            )?,
            "{\"id\":1}\n{\"id\":2}\n"
        );
        for &bad in ["{\"a\":1}", "[1,2]", "true", "123", "\"abc\"", "null"].iter() {
            assert!(matches!(
                run_doc_bytes(
                    ". as $root | .[] | {id, n: ($root | length)}",
                    bad.as_bytes(),
                    compact,
                    EmitStyle::Json
                ),
                Err(_)
            ));
        }
        // General evaluator zero-clone `bind_memo` and unused/owned binds.
        assert_eq!(
            &*run_filter(
                ". as $root | .[] | {id, n: ($root | length), x: (.id + 1)}",
                rows,
                true
            )?,
            "{\"id\":1,\"n\":2,\"x\":2}\n{\"id\":2,\"n\":2,\"x\":3}"
        );
        assert_eq!(
            &*run_filter(". as $r | .[] | {id, x: (.id + 1)}", rows, true)?,
            "{\"id\":1,\"x\":2}\n{\"id\":2,\"x\":3}"
        );
        assert_eq!(
            &*run_filter(
                ". as $r | .[] | {id, t: ($r | type), n: ($r | length)}",
                rows,
                true
            )?,
            "{\"id\":1,\"t\":\"array\",\"n\":2}\n{\"id\":2,\"t\":\"array\",\"n\":2}"
        );
        assert_eq!(
            &*run_filter(
                ". as $r | [($r | utf8bytelength), ($r | length), ($r | type)]",
                "\"é\"",
                true
            )?,
            "[2,1,\"string\"]"
        );
        assert_eq!(&*run_filter(". as $r | $r | length", "[1,2,3]", true)?, "3");
        assert_eq!(
            &*run_filter(". as $r | [length, ($r | length)]", "[1,2,3]", true)?,
            "[3,3]"
        );
        assert_eq!(
            &*run_filter(
                ". as $r | ($r | length) as $n | .[] | {id, n: $n}",
                rows,
                true
            )?,
            "{\"id\":1,\"n\":2}\n{\"id\":2,\"n\":2}"
        );
        // Lazy error semantics on empty streams and real errors on evaluated binds.
        assert_eq!(
            &*run_filter("true as $r | empty | ($r | length)", "null", true)?,
            ""
        );
        assert_eq!(
            &*run_filter(". as $r | empty | ($r | length)", "true", true)?,
            ""
        );
        assert_eq!(
            &*run_filter(". as $r | empty | ($r | utf8bytelength)", "[1,2]", true)?,
            ""
        );
        assert!(refuses("true | . as $r | ($r | length)", "null"));
        assert!(refuses(". as $r | ($r | length)", "true"));
        assert!(refuses(". as $r | path($r | length)", "[1,2]"));
        // Recursive defs, streaming continuations, filter closures, and inner defs capturing `$$r`.
        assert_eq!(
            &*run_filter(
                "def f: . as $r | if length == 0 then 0 else ($r | length) + (.[1:] | f) end; f",
                "[1,2,3]",
                true
            )?,
            "6"
        );
        assert_eq!(
            &*run_filter(
                "def f: . as $r | (if length == 0 then 0 else .[1:] | f end) | . + ($r | length); f",
                "[1,2,3]",
                true
            )?,
            "6"
        );
        assert_eq!(
            &*run_filter(
                "def f(k): . as $r | if length == 0 then k else .[1:] | f(($r | length) + k) end; f(0)",
                "[1,2,3]",
                true
            )?,
            "6"
        );
        assert_eq!(
            &*run_filter(". as $r | def g: $r | length; g", "[1,2,3]", true)?,
            "3"
        );
        assert_eq!(
            &*run_filter(
                ". as $r | . as $y | [($r | length), ($y | type)]",
                "[1,2]",
                true
            )?,
            "[2,\"array\"]"
        );
        assert_eq!(
            &*run_filter(
                ". as $r | .a as $r | ($r | length)",
                "{\"a\":[1,2,3]}",
                true
            )?,
            "3"
        );
        // Deep strict document (>= 16 levels) and lone high surrogate remain validated on the single-scan path.
        let deep = "[[[[[[[[[[[[[[[[[[1]]]]]]]]]]]]]]]]]]";
        assert_eq!(
            &*run_doc_bytes(".. | numbers", deep.as_bytes(), compact, EmitStyle::Json)?,
            "1\n"
        );
        assert!(refuses(". as $r | .[]", "[{\"id\":1}] 123"));
        {
            let _layer_4 = rt::sys::MemFs::provide();

            let (rc, _, err) = cli_text(
                "true",
                &[Str::lit("-c"), Str::lit(". as $r | ($r | length)")],
            )?;
            assert!(rc == 5 && err.contains("boolean (true) has no length"));
            let (rc2, _, _) = cli_text("\"\\uD800\"", &[Str::lit("-c"), Str::lit(".")])?;
            assert_eq!(rc2, 5);
        }
        // Memoized bindings survive `eval_pipe_tail` transitions and `pick(...)` path checks.
        assert_eq!(
            &*run_filter(". as $r | reverse | ($r | length)", "[10,20,30]", true)?,
            "3"
        );
        assert_eq!(
            &*run_filter(". as $r | reverse | ($r | type)", "[10,20,30]", true)?,
            "\"array\""
        );
        assert_eq!(
            &*run_filter(
                ". as $r | ascii_upcase | ($r | utf8bytelength)",
                "\"é\"",
                true
            )?,
            "2"
        );
        assert_eq!(
            &*run_filter(
                ". as $r | [., (($r | length) | ($r | length))]",
                "[10,20,30]",
                true
            )?,
            "[[10,20,30],3]"
        );
        assert_eq!(
            &*run_filter(
                ". as $r | reverse | ($r | length) | . + 1",
                "[10,20,30]",
                true
            )?,
            "4"
        );
        assert_eq!(
            &*run_filter(
                ". as $r | reverse | empty | ($r | length)",
                "[10,20,30]",
                true
            )?,
            ""
        );
        assert_eq!(
            &*run_filter(
                "try (. as $r | [.] | pick($r | length)) catch .",
                "[10,20]",
                true
            )?,
            "\"Invalid path expression with result 2\""
        );
        assert_eq!(
            &*run_filter(
                "try (. as $r | [.] | pick($r | utf8bytelength)) catch .",
                "\"é\"",
                true
            )?,
            "\"Invalid path expression with result 2\""
        );
        Ok(())
    });
}

#[test]
fn fast_keys_at_returns_keys_for_small_16_boundary_16_17_empty_and_multi_doc_objects() {
    rt::testing::check(|| {
        let compact: Format = Format {
            compact: true,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        let pretty: Format = Format {
            compact: false,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        assert_eq!(
            &*run_doc_bytes("keys", b"{\"b\":1,\"a\":2}", compact, EmitStyle::Json)?,
            "[\"a\",\"b\"]\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                "keys_unsorted",
                b"{\"b\":1,\"a\":2}",
                compact,
                EmitStyle::Json
            )?,
            "[\"b\",\"a\"]\n"
        );
        assert_eq!(
            &*run_doc_bytes("keys", b"{\"b\":1,\"a\":2}", pretty, EmitStyle::Json)?,
            "[\n  \"a\",\n  \"b\"\n]\n"
        );
        assert_eq!(
            &*run_doc_bytes("keys", b"{}", compact, EmitStyle::Json)?,
            "[]\n"
        );
        assert_eq!(
            &*run_doc_bytes("keys_unsorted", b"{}", compact, EmitStyle::Json)?,
            "[]\n"
        );
        // Exact 16-key (DUP_SMALL_CAP) and 17-key (promoted HT) boundaries.
        let obj16 = "{\"k16\":16,\"k01\":1,\"k02\":2,\"k03\":3,\"k04\":4,\"k05\":5,\"k06\":6,\"k07\":7,\"k08\":8,\"k09\":9,\"k10\":10,\"k11\":11,\"k12\":12,\"k13\":13,\"k14\":14,\"k15\":15}";
        let want16 = "[\"k01\",\"k02\",\"k03\",\"k04\",\"k05\",\"k06\",\"k07\",\"k08\",\"k09\",\"k10\",\"k11\",\"k12\",\"k13\",\"k14\",\"k15\",\"k16\"]\n";
        let want16_u = "[\"k16\",\"k01\",\"k02\",\"k03\",\"k04\",\"k05\",\"k06\",\"k07\",\"k08\",\"k09\",\"k10\",\"k11\",\"k12\",\"k13\",\"k14\",\"k15\"]\n";
        assert_eq!(
            &*run_doc_bytes("keys", obj16.as_bytes(), compact, EmitStyle::Json)?,
            AsRef::<str>::as_ref(&want16)
        );
        assert_eq!(
            &*run_doc_bytes("keys_unsorted", obj16.as_bytes(), compact, EmitStyle::Json)?,
            AsRef::<str>::as_ref(&want16_u)
        );
        let obj17 = "{\"k17\":17,\"k01\":1,\"k02\":2,\"k03\":3,\"k04\":4,\"k05\":5,\"k06\":6,\"k07\":7,\"k08\":8,\"k09\":9,\"k10\":10,\"k11\":11,\"k12\":12,\"k13\":13,\"k14\":14,\"k15\":15,\"k16\":16}";
        let want17 = "[\"k01\",\"k02\",\"k03\",\"k04\",\"k05\",\"k06\",\"k07\",\"k08\",\"k09\",\"k10\",\"k11\",\"k12\",\"k13\",\"k14\",\"k15\",\"k16\",\"k17\"]\n";
        assert_eq!(
            &*run_doc_bytes("keys", obj17.as_bytes(), compact, EmitStyle::Json)?,
            AsRef::<str>::as_ref(&want17)
        );
        // Multi-doc DupScratch reuse: 17-key -> 2-key -> empty -> 16-key must never leak stale keys.
        {
            let _layer_5 = rt::sys::MemFs::provide();

            let multi = rt::text(&[&obj17, &"\n{\"z\":1,\"a\":2}\n{}\n", &obj16, &"\n"]);
            let (rc1, out1, err1) = cli_text(&multi, &[Str::lit("-c"), Str::lit("keys")])?;
            assert!(
                rc1 == 0
                    && err1 == ""
                    && out1 == rt::text(&[&want17, &"[\"a\",\"z\"]\n[]\n", &want16])
            );
            let (rc2, out2, err2) = cli_text(&multi, &[Str::lit("-c"), Str::lit("keys_unsorted")])?;
            assert!(
                rc2 == 0
                    && err2 == ""
                    && out2
                        == rt::text(&[
                            &"[\"k17\",\"k01\",\"k02\",\"k03\",\"k04\",\"k05\",\"k06\",\"k07\",\"k08\",\"k09\",\"k10\",\"k11\",\"k12\",\"k13\",\"k14\",\"k15\",\"k16\"]\n[\"z\",\"a\"]\n[]\n",
                            &want16_u
                        ])
            );
        }
        // Duplicate key fallback still deduplicates.
        assert_eq!(
            &*run_doc_bytes("keys", b"{\"a\":1,\"a\":2}", compact, EmitStyle::Json)?,
            "[\"a\"]\n"
        );
        Ok(())
    });
}

pub(crate) fn format_double_str(x: f64) -> Str {
    let mut b: Bytes = Bytes::with_capacity(32);
    push_double(&mut b, x);
    bytes_to_str(&b).unwrap_or_default()
}

#[test]
fn fast_fieldop_length_matches_jq_semantics_and_falls_back_cleanly_on_edge_cases() {
    rt::testing::check(|| {
        let compact: Format = Format {
            compact: true,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        assert!(fast_obj_accepts(".tags | length", b"{\"tags\":[]}")?);
        assert!(fast_obj_accepts(".tags | length", b"{\"tags\": [ ] }")?);
        assert!(fast_obj_accepts(
            ".tags | length",
            b"{\"tags\":[\"a\",\"b\",\"c\"]}"
        )?);
        assert!(fast_obj_accepts(
            ".tags | length",
            b"{\"tags\":[1,[2,3],{\"a\":\"b,c\"},\"x\\\"]y\",true,false,null]}"
        )?);
        assert!(fast_obj_accepts(".tags | length", b"{\"tags\":\"\"}")?);
        assert!(fast_obj_accepts(".tags | length", b"{\"tags\":\"hello\"}")?);
        assert!(fast_obj_accepts(".tags | length", b"{\"tags\":null}")?);
        assert!(fast_obj_accepts(".tags | length", b"{}")?);
        assert!(fast_obj_accepts(".tags | length", b"{\"tags\":{}}")?);
        assert!(fast_obj_accepts(
            ".tags | length",
            b"{\"tags\":{\"a\":1,\"b\":2}}"
        )?);
        assert!(fast_obj_accepts(
            ".tags | length",
            b"{\"tags\":[1],\"tags\":[1,2,3]}"
        )?);
        assert!(fast_obj_accepts(
            ".a.b.c | length",
            b"{\"a\":{\"b\":{\"c\":[1,2,3,4]}}}"
        )?);
        assert!(fast_obj_accepts(
            ".a.b | length",
            b"{\"a\":{\"b\":[1,2]},\"a\":{\"c\":1}}"
        )?);
        assert!(fast_obj_accepts(
            ".a.b | length",
            b"{\"a\":{\"b\":[1,2]},\"a\":null}"
        )?);
        let utf8_str: Vec<u8> = "{\"tags\":\"café\"}".as_bytes().to_vec();
        assert!(!fast_obj_accepts(".tags | length", &utf8_str)?);
        assert!(!fast_obj_accepts(
            ".tags | length",
            b"{\"tags\":\"a\\nb\"}"
        )?);
        assert!(!fast_obj_accepts(
            ".tags | length",
            b"{\"tags\":\"a\\uD83D\\uDE00b\"}"
        )?);
        assert!(!fast_obj_accepts(
            ".tags | length",
            b"{\"tags\":{\"a\":1,\"a\":2}}"
        )?);
        assert!(!fast_obj_accepts(
            ".tags | length",
            b"{\"tags\":{\"\\u0061\":1}}"
        )?);
        assert!(!fast_obj_accepts(".tags | length", b"{\"tags\":true}")?);
        assert!(!fast_obj_accepts(".tags | length", b"{\"tags\":false}")?);
        assert!(!fast_obj_accepts(".tags | length", b"{\"tags\":-3}")?);
        assert!(!fast_obj_accepts(".tags | length", b"{\"tags\":-0}")?);
        assert!(!fast_obj_accepts(".tags | length", b"{\"tags\":1e5}")?);
        assert!(!fast_obj_accepts(
            ".tags | length",
            b"{\"\\u0074ags\":[1,2]}"
        )?);
        assert!(!fast_obj_accepts(
            ".tags | length",
            b"{\"tags\":[1],\"bad\":]}"
        )?);
        assert!(!fast_obj_accepts(".tags | length", b"{\"tags\":[1,]}")?);
        assert!(!fast_obj_accepts(".tags? | length", b"{\"tags\":[1]}")?);
        assert!(!fast_obj_accepts(".tags | length", b"null")?);
        assert!(!fast_obj_accepts(".tags | length", b"1")?);
        assert!(!fast_obj_accepts(".tags | length", b"[1,2]")?);
        assert_eq!(
            &*run_doc_bytes(".tags | length", b"{\"tags\":[]}", compact, EmitStyle::Json)?,
            "0\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".tags | length",
                b"{\"tags\": [ ] }",
                compact,
                EmitStyle::Json
            )?,
            "0\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".tags | length",
                b"{\"tags\":[1,[2,3],{\"a\":\"b,c\"},\"x\\\"]y\",true,false,null]}",
                compact,
                EmitStyle::Json
            )?,
            "7\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".tags | length",
                b"{\"tags\":\"hello\"}",
                compact,
                EmitStyle::Raw
            )?,
            "5\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".tags | length",
                b"{\"tags\":\"hello\"}",
                compact,
                EmitStyle::Join
            )?,
            "5"
        );
        assert_eq!(
            &*run_doc_bytes(".tags | length", &utf8_str, compact, EmitStyle::Json)?,
            "4\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".tags | length",
                b"{\"tags\":\"a\\nb\"}",
                compact,
                EmitStyle::Json
            )?,
            "3\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".tags | length",
                b"{\"tags\":\"a\\uD83D\\uDE00b\"}",
                compact,
                EmitStyle::Json
            )?,
            "3\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".tags | length",
                b"{\"tags\":{\"a\":1,\"a\":2}}",
                compact,
                EmitStyle::Json
            )?,
            "1\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".tags | length",
                b"{\"tags\":{\"a\":1,\"b\":2}}",
                compact,
                EmitStyle::Json
            )?,
            "2\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".tags | length",
                b"{\"tags\":null}",
                compact,
                EmitStyle::Json
            )?,
            "0\n"
        );
        assert_eq!(
            &*run_doc_bytes(".tags | length", b"{}", compact, EmitStyle::Json)?,
            "0\n"
        );
        assert_eq!(
            &*run_doc_bytes(".tags | length", b"{\"tags\":-3}", compact, EmitStyle::Json)?,
            "3\n"
        );
        assert_eq!(
            &*run_doc_bytes(".tags | length", b"{\"tags\":-0}", compact, EmitStyle::Json)?,
            "0\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".tags | length",
                b"{\"tags\":-1.5}",
                compact,
                EmitStyle::Json
            )?,
            "1.5\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".tags | length",
                b"{\"tags\":[1],\"tags\":[1,2,3]}",
                compact,
                EmitStyle::Json
            )?,
            "3\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".a.b | length",
                b"{\"a\":{\"b\":[1,2]},\"a\":{\"c\":1}}",
                compact,
                EmitStyle::Json
            )?,
            "0\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".a.b | length",
                b"{\"a\":{\"b\":[1,2]},\"a\":null}",
                compact,
                EmitStyle::Json
            )?,
            "0\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".a.b | length",
                b"{\"a\":{\"b\":[1]},\"a\":{\"b\":[1,2,3]}}",
                compact,
                EmitStyle::Json
            )?,
            "3\n"
        );
        assert_eq!(
            &*run_doc_bytes(".tags | length", b"null", compact, EmitStyle::Json)?,
            "0\n"
        );
        let o17 = "{\"tags\":{\"k0\":0,\"k1\":1,\"k2\":2,\"k3\":3,\"k4\":4,\"k5\":5,\"k6\":6,\"k7\":7,\"k8\":8,\"k9\":9,\"k10\":10,\"k11\":11,\"k12\":12,\"k13\":13,\"k14\":14,\"k15\":15,\"k16\":16}}";
        let o17_dup = "{\"tags\":{\"k0\":0,\"k1\":1,\"k2\":2,\"k3\":3,\"k4\":4,\"k5\":5,\"k6\":6,\"k7\":7,\"k8\":8,\"k9\":9,\"k10\":10,\"k11\":11,\"k12\":12,\"k13\":13,\"k14\":14,\"k15\":15,\"k16\":16,\"k0\":99}}";
        {
            let _layer_6 = rt::sys::MemFs::provide();

            let (rc1, out1, err1) = cli_text(
                &rt::text(&[&o17, &"\n", &o17_dup, &"\n{\"tags\":{\"a\":1}}\n"]),
                &[Str::lit(".tags | length")],
            )?;
            assert!(rc1 == 0 && err1 == "" && out1 == "17\n17\n1\n");
            let (rc_b, _, err_b) = cli_text("{\"tags\":true}\n", &[Str::lit(".tags | length")])?;
            assert!(rc_b == 5 && err_b.contains("boolean (true) has no length"));
            let (rc_bad, _, _) =
                cli_text("{\"tags\":[1],\"bad\":]}\n", &[Str::lit(".tags | length")])?;
            assert_eq!(rc_bad, 5);
            let (rc_garb, out_garb, _) =
                cli_text("{\"tags\":[1]} garbage\n", &[Str::lit(".tags | length")])?;
            assert!(rc_garb == 5 && out_garb == "1\n");
            let (rc_e, out_e, _) = cli_text(
                "{\"tags\":[]}\n",
                &[Str::lit("-e"), Str::lit(".tags | length")],
            )?;
            assert!(rc_e == 0 && out_e == "0\n");
            let (rc_j, out_j, _) = cli_text(
                "{\"tags\":[1,2]}\n{\"tags\":[]}\n",
                &[Str::lit("-j"), Str::lit(".tags | length")],
            )?;
            assert!(rc_j == 0 && out_j == "20");
            let (rc_u, out_u, _) = cli_text(
                "{\"tags\":[1]}\n{\"tags\":[2,3]}\n",
                &[Str::lit("--unbuffered"), Str::lit(".tags | length")],
            )?;
            assert!(rc_u == 0 && out_u == "1\n2\n");
            let (rc_sel, out_sel, _) = cli_text(
                "{\"ok\":true,\"tags\":[1,2]}\n{\"ok\":false,\"tags\":true}\n",
                &[Str::lit("select(.ok) | .tags | length")],
            )?;
            assert!(rc_sel == 0 && out_sel == "2\n");
            // Count modes must still raise runtime errors when a bool element lacks length.
            let (rc_ac, _, _) = cli_text(
                "[{\"tags\":[1]},{\"tags\":true}]\n",
                &[Str::lit("[.[] | .tags | length] | length")],
            )?;
            assert_eq!(rc_ac, 5);
            let (rc_sc, _, _) = cli_text(
                "{\"tags\":[1]}\n{\"tags\":true}\n",
                &[Str::lit("-s"), Str::lit("map(.tags | length) | length")],
            )?;
            assert_eq!(rc_sc, 5);
            let (rc_map, out_map, _) = cli_text(
                "[{\"tags\":[1]},{\"tags\":\"hi\"},{\"tags\":null}]\n",
                &[Str::lit("-c"), Str::lit("[.[] | .tags | length]")],
            )?;
            assert!(rc_map == 0 && out_map == "[1,2,0]\n");
            let (rc_sl, out_sl, _) = cli_text(
                "{\"a\":1}{\"b\":2}\n[1,2]\n\"x\"\n123\n",
                &[Str::lit("-s"), Str::lit("length")],
            )?;
            assert!(rc_sl == 0 && out_sl == "5\n");
            let (rc_sb, _, _) =
                cli_text("{\"a\":1}{bad}\n", &[Str::lit("-s"), Str::lit("length")])?;
            assert_eq!(rc_sb, 5);
            let (rc_st, _, _) =
                cli_text("{\"a\":1}\n{\"b\":", &[Str::lit("-s"), Str::lit("length")])?;
            assert_eq!(rc_st, 5);
            // Cross DUP_SMALL_CAP (32) with 34 keys to exercise dup_promote_ht and reset across rows.
            let o34 = "{\"tags\":{\"k0\":0,\"k1\":1,\"k2\":2,\"k3\":3,\"k4\":4,\"k5\":5,\"k6\":6,\"k7\":7,\"k8\":8,\"k9\":9,\"k10\":10,\"k11\":11,\"k12\":12,\"k13\":13,\"k14\":14,\"k15\":15,\"k16\":16,\"k17\":17,\"k18\":18,\"k19\":19,\"k20\":20,\"k21\":21,\"k22\":22,\"k23\":23,\"k24\":24,\"k25\":25,\"k26\":26,\"k27\":27,\"k28\":28,\"k29\":29,\"k30\":30,\"k31\":31,\"k32\":32,\"k33\":33}}";
            let o34_dup = "{\"tags\":{\"k0\":0,\"k1\":1,\"k2\":2,\"k3\":3,\"k4\":4,\"k5\":5,\"k6\":6,\"k7\":7,\"k8\":8,\"k9\":9,\"k10\":10,\"k11\":11,\"k12\":12,\"k13\":13,\"k14\":14,\"k15\":15,\"k16\":16,\"k17\":17,\"k18\":18,\"k19\":19,\"k20\":20,\"k21\":21,\"k22\":22,\"k23\":23,\"k24\":24,\"k25\":25,\"k26\":26,\"k27\":27,\"k28\":28,\"k29\":29,\"k30\":30,\"k31\":31,\"k32\":32,\"k33\":33,\"k0\":99,\"k33\":88}}";
            let (rc34, out34, err34) = cli_text(
                &rt::text(&[&o34, &"\n", &o34_dup, &"\n{\"tags\":{\"a\":1}}\n"]),
                &[Str::lit(".tags | length")],
            )?;
            assert!(rc34 == 0 && err34 == "" && out34 == "34\n34\n1\n");
            // Adjacent concatenated values without whitespace for `-s length`.
            let (rc_adj1, out_adj1, err_adj1) =
                cli_text("\"\"{}", &[Str::lit("-s"), Str::lit("length")])?;
            assert!(rc_adj1 == 0 && err_adj1 == "" && out_adj1 == "2\n");
            let (rc_adj2, out_adj2, err_adj2) =
                cli_text("\"a\"123", &[Str::lit("-s"), Str::lit("length")])?;
            assert!(rc_adj2 == 0 && err_adj2 == "" && out_adj2 == "2\n");
            // Unescaped control byte (< 0x20) rejected for FieldOp.Length (both fast check and CLI).
            let (rc_ctl, _, _) =
                cli_text("{\"tags\":\"a\u{01}b\"}\n", &[Str::lit(".tags | length")])?;
            assert_eq!(rc_ctl, 5);
            // `-s map(.tags | length)` (MapInto) returns exact results and skips unsupported FastPlan.
            let (rc_sm, out_sm, err_sm) = cli_text(
                "{\"tags\":[1]}\n{\"tags\":[2,3]}\n",
                &[
                    Str::lit("-c"),
                    Str::lit("-s"),
                    Str::lit("map(.tags | length)"),
                ],
            )?;
            assert!(rc_sm == 0 && err_sm == "" && out_sm == "[1,2]\n");
            let (rc_sme, _, _) = cli_text(
                "{\"tags\":[1]}\n{\"tags\":true}\n",
                &[Str::lit("-s"), Str::lit("map(.tags | length)")],
            )?;
            assert_eq!(rc_sme, 5);
        }
        assert!(!fast_obj_accepts(
            ".tags | length",
            b"{\"tags\":\"a\x01b\"}"
        )?);
        Ok(())
    });
}

#[test]
fn fast_emitkind_fieldarith_and_push_double_match_jq_semantics() {
    rt::testing::check(|| {
        let compact: Format = Format {
            compact: true,
            sorted: false,
            zero: false,
            indent: 2,
            tab: false,
            ascii: false,
            color: false,
            seq: false,
        };
        assert!(fast_obj_accepts(".x + 1", b"{\"x\":41}")?);
        assert!(fast_obj_accepts(".x + 1", b"{\"x\":12.5}")?);
        assert!(fast_obj_accepts(".x + 1", b"{\"x\":null}")?);
        assert!(fast_obj_accepts(".x + 1", b"{}")?);
        assert!(fast_obj_accepts(".x + 1.0", b"{}")?);
        assert!(fast_obj_accepts(".x - 1", b"{\"x\":5}")?);
        assert!(fast_obj_accepts("1 - .x", b"{\"x\":5}")?);
        assert!(fast_obj_accepts("1 + .x", b"{\"x\":5}")?);
        assert!(fast_obj_accepts("2 * .x", b"{\"x\":3.5}")?);
        assert!(fast_obj_accepts(
            ".a.b + 1",
            b"{\"a\":{\"b\":1},\"a\":{\"b\":5}}"
        )?);
        assert!(fast_obj_accepts(
            "select(.ok) | .x + 1",
            b"{\"ok\":true,\"x\":2}"
        )?);
        assert!(!fast_obj_accepts(".x - 1", b"{\"x\":null}")?);
        assert!(!fast_obj_accepts("1 - .x", b"{}")?);
        assert!(!fast_obj_accepts(".x * 2", b"{\"x\":null}")?);
        assert!(!fast_obj_accepts(".x + 1", b"{\"x\":true}")?);
        assert!(!fast_obj_accepts(".x + 1", b"{\"x\":\"hi\"}")?);
        assert!(!fast_obj_accepts(".x + 1", b"{\"x\":[1]}")?);
        assert!(!fast_obj_accepts(".x + 1", b"{\"x\":{}}")?);
        assert!(!fast_obj_accepts(".x + 1", b"{\"x\":9007199254740992}")?);
        assert!(!fast_obj_accepts(".x + 1", b"{\"x\":1e20}")?);
        assert!(!fast_obj_accepts(".x * 10", b"{\"x\":1e308}")?);
        assert!(!fast_obj_accepts(".x * (-0)", b"{\"x\":1}")?);
        assert!(!fast_obj_accepts(".x + 1", b"{\"\\u0078\":1}")?);
        assert!(!fast_obj_accepts(".x + 1", b"{\"x\":1,\"bad\":]}")?);
        assert!(!fast_obj_accepts(".x? + 1", b"{\"x\":1}")?);
        assert_eq!(
            &*run_doc_bytes(".x + 1", b"{\"x\":12.5}", compact, EmitStyle::Json)?,
            "13.5\n"
        );
        assert_eq!(
            &*run_doc_bytes(".x + 1", b"{\"x\":12.0}", compact, EmitStyle::Json)?,
            "13\n"
        );
        assert_eq!(
            &*run_doc_bytes(".x + 0.2", b"{\"x\":0.1}", compact, EmitStyle::Json)?,
            "0.30000000000000004\n"
        );
        assert_eq!(
            &*run_doc_bytes(".x + 1", b"{\"x\":null}", compact, EmitStyle::Json)?,
            "1\n"
        );
        assert_eq!(
            &*run_doc_bytes(".x + 1", b"{}", compact, EmitStyle::Json)?,
            "1\n"
        );
        assert_eq!(
            &*run_doc_bytes(".x + 1.0", b"{}", compact, EmitStyle::Json)?,
            "1.0\n"
        );
        assert_eq!(
            &*run_doc_bytes("1.0 + .x", b"{\"x\":null}", compact, EmitStyle::Json)?,
            "1.0\n"
        );
        assert_eq!(
            &*run_doc_bytes(".x + (-1)", b"{}", compact, EmitStyle::Json)?,
            "-1\n"
        );
        assert_eq!(
            &*run_doc_bytes(".x + (-1)", b"{\"x\":5}", compact, EmitStyle::Json)?,
            "4\n"
        );
        assert_eq!(
            &*run_doc_bytes("1 - .x", b"{\"x\":5}", compact, EmitStyle::Json)?,
            "-4\n"
        );
        assert_eq!(
            &*run_doc_bytes("2 * .x", b"{\"x\":3.5}", compact, EmitStyle::Json)?,
            "7\n"
        );
        assert_eq!(
            &*run_doc_bytes(".x + 0.0", b"{\"x\":-0.0}", compact, EmitStyle::Json)?,
            "0\n"
        );
        assert_eq!(
            &*run_doc_bytes(".x - 0.0", b"{\"x\":-0.0}", compact, EmitStyle::Json)?,
            "-0\n"
        );
        assert_eq!(
            &*run_doc_bytes("0 - .x", b"{\"x\":-0.0}", compact, EmitStyle::Json)?,
            "0\n"
        );
        assert_eq!(
            &*run_doc_bytes(".x * 0", b"{\"x\":-1}", compact, EmitStyle::Json)?,
            "-0\n"
        );
        assert_eq!(
            &*run_doc_bytes(".x * (-1)", b"{\"x\":0}", compact, EmitStyle::Json)?,
            "-0\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".x + 1",
                b"{\"x\":999999999999999}",
                compact,
                EmitStyle::Json
            )?,
            "1000000000000000\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".x - 1",
                b"{\"x\":-999999999999999}",
                compact,
                EmitStyle::Json
            )?,
            "-1000000000000000\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".x + 1",
                b"{\"x\":9999999999999999}",
                compact,
                EmitStyle::Json
            )?,
            "1e+16\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".x + 1",
                b"{\"x\":9007199254740991}",
                compact,
                EmitStyle::Json
            )?,
            "9007199254740992\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".x + 1",
                b"{\"x\":9007199254740992}",
                compact,
                EmitStyle::Json
            )?,
            "9007199254740992\n"
        );
        assert_eq!(
            &*run_doc_bytes(".x + 1", b"{\"x\":1e20}", compact, EmitStyle::Json)?,
            "1e+20\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".x * 31622776",
                b"{\"x\":31622776}",
                compact,
                EmitStyle::Json
            )?,
            "999999961946176\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".x * 31622777",
                b"{\"x\":31622777}",
                compact,
                EmitStyle::Json
            )?,
            "1000000025191729\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".a.b + 1",
                b"{\"a\":{\"b\":1},\"a\":{\"b\":5}}",
                compact,
                EmitStyle::Json
            )?,
            "6\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                ".a.b + 1",
                b"{\"a\":{\"b\":1},\"a\":null}",
                compact,
                EmitStyle::Json
            )?,
            "1\n"
        );
        assert_eq!(
            &*run_doc_bytes(".x + 1", b"{\"x\":2}", compact, EmitStyle::Join)?,
            "3"
        );
        // Plain-range fast path boundaries in push_double.
        assert_eq!(&*format_double_str(0.0), "0");
        assert_eq!(&*format_double_str(-0.0), "-0");
        assert_eq!(&*format_double_str(0.0001), "0.0001");
        assert_eq!(&*format_double_str(-0.0001), "-0.0001");
        assert_eq!(&*format_double_str(0.00009), "9e-05");
        assert_eq!(
            &*format_double_str(0.00009999999999999999),
            "9.999999999999999e-05"
        );
        assert_eq!(
            &*format_double_str(0.00012345678901234567),
            "0.00012345678901234567"
        );
        assert_eq!(&*format_double_str(1e15), "1000000000000000");
        assert_eq!(&*format_double_str(9999999999999998.0), "9999999999999998");
        assert_eq!(&*format_double_str(1e16), "1e+16");
        assert_eq!(&*format_double_str(f64::NAN), "null");
        assert_eq!(&*format_double_str(1.0 / 0.0), "1.7976931348623157e+308");
        assert_eq!(&*format_double_str(-1.0 / 0.0), "-1.7976931348623157e+308");
        {
            let _layer_7 = rt::sys::MemFs::provide();

            let (rc_e, out_e, _) = cli_text("{\"x\":1}\n", &[Str::lit("-e"), Str::lit(".x - 1")])?;
            assert!(rc_e == 0 && out_e == "0\n");
            let (rc_s, _, _) = cli_text("{\"x\":null}\n", &[Str::lit(".x - 1")])?;
            assert_eq!(rc_s, 5);
            let (rc_rs, _, _) = cli_text("{\"x\":null}\n", &[Str::lit("1 - .x")])?;
            assert_eq!(rc_rs, 5);
            let (rc_m, _, _) = cli_text("{\"x\":null}\n", &[Str::lit(".x * 2")])?;
            assert_eq!(rc_m, 5);
            let (rc_b, _, _) = cli_text("{\"x\":true}\n", &[Str::lit(".x + 1")])?;
            assert_eq!(rc_b, 5);
            let (rc_map, out_map, _) = cli_text(
                "[{\"x\":1},{\"x\":2.5},{\"x\":null}]\n",
                &[Str::lit("-c"), Str::lit("[.[] | .x + 1]")],
            )?;
            assert!(rc_map == 0 && out_map == "[2,3.5,1]\n");
            let (rc_sc, _, _) = cli_text(
                "{\"x\":1}\n{\"x\":\"bad\"}\n",
                &[Str::lit("-s"), Str::lit("map(.x + 1) | length")],
            )?;
            assert_eq!(rc_sc, 5);
            // ArrayAgg.Count must still reject non-numeric elements in FieldArith.
            let (rc_ac, _, _) = cli_text(
                "[{\"x\":1},{\"x\":\"bad\"}]\n",
                &[Str::lit("[.[] | .x + 1] | length")],
            )?;
            assert_eq!(rc_ac, 5);
            // `--argjson` edge numbers (-0 and 1.0) in FieldArith.
            let (rc_nz1, out_nz1, err_nz1) = cli_text(
                "{\"x\":1}\n",
                &[
                    Str::lit("--argjson"),
                    Str::lit("k"),
                    Str::lit("-0"),
                    Str::lit(".x * \u{24}k"),
                ],
            )?;
            assert!(rc_nz1 == 0 && err_nz1 == "" && out_nz1 == "-0\n");
            let (rc_nz2, out_nz2, err_nz2) = cli_text(
                "{\"x\":-0}\n",
                &[
                    Str::lit("--argjson"),
                    Str::lit("k"),
                    Str::lit("-0"),
                    Str::lit(".x + \u{24}k"),
                ],
            )?;
            assert!(rc_nz2 == 0 && err_nz2 == "" && out_nz2 == "-0\n");
            let (rc_f1, out_f1, err_f1) = cli_text(
                "{}\n",
                &[
                    Str::lit("--argjson"),
                    Str::lit("k"),
                    Str::lit("1.0"),
                    Str::lit(".x + \u{24}k"),
                ],
            )?;
            assert!(rc_f1 == 0 && err_f1 == "" && out_f1 == "1.0\n");
        }
        // Flipped `1 - .x` around the 15-digit checked_arith_i64 bound and 18-digit integers.
        assert_eq!(
            &*run_doc_bytes(
                "1 - .x",
                b"{\"x\":999999999999999}",
                compact,
                EmitStyle::Json
            )?,
            "-999999999999998\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                "1 - .x",
                b"{\"x\":1000000000000000}",
                compact,
                EmitStyle::Json
            )?,
            "-999999999999999\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                "1 - .x",
                b"{\"x\":100000000000000000}",
                compact,
                EmitStyle::Json
            )?,
            "-1e+17\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                "1 - .x",
                b"{\"x\":-100000000000000000}",
                compact,
                EmitStyle::Json
            )?,
            "1e+17\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                "1 - .x",
                b"{\"x\":999999999999999999}",
                compact,
                EmitStyle::Json
            )?,
            "-1e+18\n"
        );
        assert_eq!(
            &*run_doc_bytes(
                "1 - .x",
                b"{\"x\":-999999999999999999}",
                compact,
                EmitStyle::Json
            )?,
            "1e+18\n"
        );
        assert!(matches!(checked_arith_i64(BinOp::Sub, 1, i64::MIN), None));
        assert!(matches!(checked_arith_i64(BinOp::Add, 1, i64::MAX), None));
        Ok(())
    });
}

#[test]
fn slurp_length_handles_multi_chunk_pump_splits_and_slurp_fast_plan_rejects_mapinto_fieldop_length()
{
    rt::testing::check(|| {
        let ast_mi = parse_query(Str::lit("map(.tags | length)"), Vec::new())?;
        assert!(matches!(
            slurp_fast_plan(&ast_mi, &slurp_plan_of(&ast_mi, ast_mi.root)),
            None
        ));
        let ast_mip = parse_query(Str::lit("map(select(.a > 0) | .tags | length)"), Vec::new())?;
        assert!(matches!(
            slurp_fast_plan(&ast_mip, &slurp_plan_of(&ast_mip, ast_mip.root)),
            Some(_)
        ));
        {
            let _layer_9 = NoWriteStdio::provide();
            let _layer_10 = TestHost::provide();

            let ast_len = parse_query(Str::lit("length"), Vec::new())?;
            let opts = RunOptions {
                fmt: Format {
                    compact: true,
                    sorted: false,
                    zero: false,
                    indent: 2,
                    tab: false,
                    ascii: false,
                    color: false,
                    seq: false,
                },
                style: EmitStyle::Json,
                slurp: true,
                unbuffered: false,
                depth_cap: MAX_DOCUMENT_DEPTH,
            };
            let mut ctx = make_ctx(ast_len, opts);
            let mut cur = Cursor::new();
            let chunks: Vec<&[u8]> = vec![
                &b"{\"a\":"[..],
                &b"1}{\"b\":2}\n\"ab"[..],
                &b"c\"12"[..],
                &b"3\"\"{}"[..],
            ];
            for &ch in chunks.iter() {
                rt::push_bytes(&mut cur.buf, ch);
                pump(&mut cur, false, &mut ctx)?;
            }
            pump(&mut cur, true, &mut ctx)?;
            slurped(&mut ctx)?;
            assert!(cur.framer.is_idle() && cur.buf.is_empty());
            assert_eq!(&*bytes_to_str(&ctx.out).unwrap_or_default(), "6\n");
            Ok(())
        }
    });
}
