//! `apps/bjq/projection_owned_modules_tests.blood`.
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

// Regression tests for #2516 (borrowed dynamic projections), #2527 (owned `+` with dot-reading
// right-hand side), and #3283 (jq 1.8.2 module lookup and `~/.jq` loading).
pub(crate) fn counted_filter_bytes(filter: &str, doc: &str) -> Result<(Str, u64), Fault> {
    let before = rt::perf::heap_bytes();
    let out = run_filter(filter, doc, true)?;
    Ok((out, rt::perf::heap_bytes() - before))
}

pub(crate) fn make_projection_doc(n: u64) -> Result<Str, Fault> {
    let by = r#"([range(.) | {key: ("k\(.)"), value: .}] | from_entries)"#;
    let filter = rt::str_concat(
        &rt::str_concat(
            r"{ids: [range(.)], rows: [range(.) | [., . + 1, . + 2]], by: ",
            by,
        ),
        "}",
    );
    run_filter(&filter, &u64_text(n), true)
}

pub(crate) fn run_with_var(
    filter: &str,
    var_name: &str,
    var_json: &str,
) -> Result<(Str, u64), Fault> {
    let val = decode_document(var_json.as_bytes(), MAX_DOCUMENT_DEPTH)?;
    let vars: Vec<Var> = vec![Var {
        name: rt::owned(&var_name),
        value: val,
    }];
    let mut ast = parse_query(rt::owned(&filter), vars)?;
    let root = ast.root;
    let before = rt::perf::heap_bytes();
    let results = {
        let _layer_1 = TestHost::provide();

        eval(&mut ast, root, Value::Null)?
    };
    let used = rt::perf::heap_bytes() - before;
    let mut out = Bytes::with_capacity(64);
    let fmt = Format {
        compact: true,
        sorted: false,
        zero: false,
        indent: 2,
        tab: false,
        ascii: false,
        color: false,
        seq: false,
    };
    for i in 0..results.len() as u64 {
        if i > 0 {
            rt::push_byte(&mut out, b'\n');
        }
        render(&results[i as usize].clone(), fmt, 0, &mut out);
    }
    Ok((bytes_to_str(&out).unwrap_or_default(), used))
}

#[test]
fn dynamic_projections_over_borrowed_roots_scale_linearly() {
    rt::testing::check(|| {
        let small = make_projection_doc(400)?;
        let large = make_projection_doc(800)?;
        let cases: [(Str, Str); 5] = [
            (
                Str::from(r"[range(.ids | length) as $i | .ids[$i]] | add"),
                Str::lit("319600"),
            ),
            (
                Str::from(r"[range(.rows | length) as $i | .rows[$i][1]] | add"),
                Str::lit("320400"),
            ),
            (
                Str::from(r". as $d | [range(.ids | length) | $d.ids[.]] | add"),
                Str::lit("319600"),
            ),
            (
                Str::from(r". as $d | [.by | keys[] | $d.by[.]] | add"),
                Str::lit("319600"),
            ),
            (
                Str::from(r"reduce range(.ids | length) as $i (.n = 0; .n += .ids[$i]) | .n"),
                Str::lit("319600"),
            ),
        ];
        for (filter, answer) in cases.iter() {
            let (_, once) = counted_filter_bytes(filter, &small)?;
            let (out, twice) = counted_filter_bytes(filter, &large)?;
            assert!(
                out == *answer,
                "{}",
                rt::text(&[&filter, &" gave ", &out, &", not ", &answer])
            );
            assert!(
                twice < once * 3,
                "{}",
                rt::text(&[&filter, &" took ", &once, &" bytes, then ", &twice])
            );
        }
        let var_filter = r"[range($d[0].ids | length) | $d[0].ids[.]] | add";
        let small_arr = rt::text(&[&"[", &small, &"]"]);
        let large_arr = rt::text(&[&"[", &large, &"]"]);
        let (_, var_once) = run_with_var(var_filter, "d", &small_arr)?;
        let (var_out, var_twice) = run_with_var(var_filter, "d", &large_arr)?;
        assert!(
            var_out == "319600",
            "{}",
            rt::text(&[&"var projection gave ", &var_out])
        );
        assert!(
            var_twice < var_once * 3,
            "{}",
            rt::text(&[
                &"var projection took ",
                &var_once,
                &" bytes, then ",
                &var_twice
            ])
        );
        Ok(())
    });
}

#[test]
fn dynamic_projections_match_jq_semantics_and_deep_borrowed_chains() {
    rt::testing::check(|| {
        assert_eq!(&*run_filter(r"1 as $i | .a[$i]", "{}", true)?, "null");
        assert_eq!(
            &*run_filter(r"9 as $i | .a[$i]", r#"{"a":[1,2]}"#, true)?,
            "null"
        );
        assert_eq!(
            &*run_filter(r"-1 as $i | .a[$i]", r#"{"a":[1,2,3]}"#, true)?,
            "3"
        );
        assert_eq!(&*run_filter(r"0 as $i | .a[$i]", "null", true)?, "null");
        assert_eq!(&*run_filter(r"0 as $i | .a?[$i]", "1", true)?, "");
        assert_eq!(&*run_filter(r"0 as $i | .a[$i]?", r#"{"a":1}"#, true)?, "");
        assert!(matches!(
            fault_kind(r"0 as $i | .a[$i]", "1"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(r"1.5 as $i | .a[$i]", r#"{"a":1}"#),
            FaultKind::Runtime
        ));
        assert_eq!(
            &*run_filter(r"nan as $i | .a[$i]", r#"{"a":[1,2]}"#, true)?,
            "null"
        );
        assert!(matches!(
            fault_kind(r"nan as $i | .a[$i]", r#"{"a":1}"#),
            FaultKind::Runtime
        ));
        assert_eq!(
            &*run_filter(r"nan as $i | .a[$i]?", r#"{"a":1}"#, true)?,
            ""
        );
        assert_eq!(
            &*run_filter(r"1 as $i | .a[$i]", r#"{"a":[10,20]}"#, true)?,
            "20"
        );
        assert_eq!(
            &*run_filter(r".a[0, 2]", r#"{"a":[10,20,30]}"#, true)?,
            "10\n30"
        );
        assert_eq!(
            &*run_filter(r"1 as $i | .[][$i]", "[[1,2],[3,4]]", true)?,
            "2\n4"
        );
        assert_eq!(
            &*run_filter(r"0 as $i | .[][$i]?", "[[10],30]", true)?,
            "10"
        );
        assert!(matches!(
            fault_kind(r"0 as $i | .[][$i]", "[[10],30]"),
            FaultKind::Runtime
        ));
        assert_eq!(&*run_filter(r".[[2, 3]]", "[1,2,3,2,3]", true)?, "[1,3]");
        assert_eq!(
            &*run_filter(r"1 as $i | .a[$i:3]", r#"{"a":[0,1,2,3]}"#, true)?,
            "[1,2]"
        );
        assert_eq!(
            &*run_filter(r"0 as $i | .a[0:2][$i]", r#"{"a":[7,8,9]}"#, true)?,
            "7"
        );
        assert_eq!(
            &*run_filter(r"1 as $k | .[0:2][][$k]", "[[10,20],[30,40]]", true)?,
            "20\n40"
        );
        assert_eq!(
            &*run_filter(
                r"2 as $n | 1 as $k | .[0:$n][][$k]",
                "[[10,20],[30,40]]",
                true
            )?,
            "20\n40"
        );
        assert_eq!(
            &*run_filter(r"0 as $k | .[0:2][]?[$k]?", "[[10],30]", true)?,
            "10"
        );
        assert_eq!(&*run_filter(r"1 as $i | .[0][$i]", "[[5,6]]", true)?, "6");
        assert_eq!(
            &*run_filter(r"1 as $i | (.[0:2])[$i]", "[4,5,6]", true)?,
            "5"
        );
        assert_eq!(
            &*run_filter(r"1 as $i | [10,20,30][$i]", "null", true)?,
            "20"
        );
        assert!(matches!(
            fault_kind(r#"0 as $i | .a[0, error("k")]"#, r#"{"a":[1]}"#),
            FaultKind::Runtime
        ));
        // Exercise `project_borrowed_deep` past `FAST_WALK_DEPTH`.
        let depth = FAST_WALK_DEPTH + 16;
        let mut open = Bytes::new();
        let mut close = Bytes::new();
        let mut query = Bytes::new();
        for _ in 0..depth {
            rt::push_bytes(&mut open, r#"{"a":"#.as_bytes());
            rt::push_byte(&mut close, b'}');
            rt::push_bytes(&mut query, ".a".as_bytes());
        }
        let prefix = bytes_to_str(&open).unwrap_or_default();
        let suffix = bytes_to_str(&close).unwrap_or_default();
        let deep_doc = rt::text(&[&prefix, &"[11,42]", &suffix]);
        let deep_scalar = rt::text(&[&prefix, &"1", &suffix]);
        let deep_null = rt::text(&[&prefix, &"null", &suffix]);
        rt::push_bytes(&mut query, "[$i]".as_bytes());
        let deep_query = bytes_to_str(&query).unwrap_or_default();
        let deep_filter = rt::text(&[&"1 as $i | ", &deep_query]);
        assert_eq!(&*run_filter(&deep_filter, &deep_doc, true)?, "42");
        // Deep null walk and optional mismatch past `FAST_WALK_DEPTH`.
        assert_eq!(&*run_filter(&deep_filter, "null", true)?, "null");
        assert_eq!(
            &*run_filter(&rt::text(&[&deep_filter, &"[$i]"]), &deep_null, true)?,
            "null"
        );
        let deep_opt = rt::text(&[&deep_filter, &"?"]);
        assert_eq!(&*run_filter(&deep_opt, &deep_scalar, true)?, "");
        assert!(matches!(
            fault_kind(&deep_filter, &deep_scalar),
            FaultKind::Runtime
        ));
        // Deep `.[]` fanout uses the bounded cursor stack in forward order.
        let mut each_open = Bytes::new();
        let mut each_close = Bytes::new();
        let mut each_q = Bytes::new();
        for _ in 0..depth {
            rt::push_byte(&mut each_open, b'[');
            rt::push_byte(&mut each_close, b']');
            rt::push_bytes(&mut each_q, ".[]".as_bytes());
        }
        rt::push_bytes(&mut each_open, "[[7,8],[9,10]]".as_bytes());
        rt::push_bytes(&mut each_open, &each_close);
        rt::push_bytes(&mut each_q, "[][$i]".as_bytes());
        let each_doc = bytes_to_str(&each_open).unwrap_or_default();
        let each_query = bytes_to_str(&each_q).unwrap_or_default();
        assert_eq!(
            &*run_filter(&rt::text(&[&"1 as $i | ", &each_query]), &each_doc, true)?,
            "8\n10"
        );
        Ok(())
    });
}

#[test]
fn owned_add_with_dot_reading_right_hand_side_scales_linearly() {
    rt::testing::check(|| {
        let cases: [(Str, Str, Str); 6] = [
            (
                Str::from(r"reduce range(N) as $x ([0]; . + [.[-1] + $x]) | last"),
                Str::lit("319600"),
                Str::lit("1279200"),
            ),
            (
                Str::from(r"reduce range(N) as $x ([]; . + [length]) | length"),
                Str::lit("800"),
                Str::lit("1600"),
            ),
            (
                Str::from(
                    r"reduce range(N) as $x ([]; if length > 0 then . + [.[-1] + 1] else [0] end) | last",
                ),
                Str::lit("799"),
                Str::lit("1599"),
            ),
            (
                Str::from(r#"reduce range(N) as $x ("a"; . + .[-1:]) | length"#),
                Str::lit("801"),
                Str::lit("1601"),
            ),
            (
                Str::from(r"reduce range(N) as $x ({}; . + {($x | tostring): length}) | length"),
                Str::lit("800"),
                Str::lit("1600"),
            ),
            (
                Str::from(r"reduce range(N) as $x ([0]; (. + [.[-1]]) + [$x]) | length"),
                Str::lit("1601"),
                Str::lit("3201"),
            ),
        ];
        for (tmpl, small_want, large_want) in cases.iter() {
            let f_small = rt::text::replace(tmpl, "range(N)", "range(800)");
            let f_large = rt::text::replace(tmpl, "range(N)", "range(1600)");
            let (out_s, once) = counted_filter_bytes(&f_small, "null")?;
            let (out_l, twice) = counted_filter_bytes(&f_large, "null")?;
            assert!(
                out_s == *small_want,
                "{}",
                rt::text(&[&tmpl, &" small gave ", &out_s, &", not ", &small_want])
            );
            assert!(
                out_l == *large_want,
                "{}",
                rt::text(&[&tmpl, &" large gave ", &out_l, &", not ", &large_want])
            );
            assert!(
                twice < once * 3,
                "{}",
                rt::text(&[&tmpl, &" took ", &once, &" bytes, then ", &twice])
            );
        }
        // `bjq -n` chains keep the owned `value_add_owned` path when `input` is `null`.
        let (ns, n_once) = counted_filter_bytes(&null_add_chain(2000, 100), "null")?;
        let (nl, n_twice) = counted_filter_bytes(&null_add_chain(4000, 200), "null")?;
        assert_eq!(&*ns, "2100");
        assert_eq!(&*nl, "4200");
        assert!(
            n_twice < n_once * 3,
            "{}",
            rt::text(&[&"null add chain took ", &n_once, &" bytes, then ", &n_twice])
        );
        Ok(())
    });
}

pub(crate) fn null_add_chain(base: u64, appends: u64) -> Str {
    let mut b = Bytes::new();
    rt::push_bytes(
        &mut b,
        rt::text(&[&"[range(", &u64_text(base), &")]"]).as_bytes(),
    );
    for _ in 0..appends {
        rt::push_bytes(&mut b, " + [1]".as_bytes());
    }
    rt::push_bytes(&mut b, " | length".as_bytes());
    bytes_to_str(&b).unwrap_or_default()
}

#[test]
fn owned_add_walks_50000_term_flat_chains_in_constant_stack() {
    rt::testing::check(|| {
        let mut chain = Bytes::with_capacity(200000);
        rt::push_byte(&mut chain, b'.');
        for _ in 0u64..49999 {
            rt::push_bytes(&mut chain, " + .".as_bytes());
        }
        let filter = bytes_to_str(&chain).unwrap_or_default();
        let docs: [Str; 3] = [Str::from(r#""""#), Str::lit("[]"), Str::lit("{}")];
        for doc in docs.iter() {
            assert_eq!(
                &*run_filter(&filter, doc, true)?,
                AsRef::<str>::as_ref(&doc)
            );
        }
        // Also exercise iterative `input_free` inside `object_owned_into` under an outer owned `+`.
        assert_eq!(
            &*run_filter(&rt::text(&[&"{k: (", &filter, &")} + ."]), "null", true)?,
            r#"{"k":null}"#
        );
        let mut zeros = Bytes::with_capacity(200000);
        rt::push_byte(&mut zeros, b'0');
        for _ in 0u64..49999 {
            rt::push_bytes(&mut zeros, " + 0".as_bytes());
        }
        let zfilter = bytes_to_str(&zeros).unwrap_or_default();
        assert_eq!(
            &*run_filter(&rt::text(&[&"{k: (", &zfilter, &")} + ."]), "null", true)?,
            r#"{"k":0}"#
        );
        Ok(())
    });
}

#[test]
fn owned_add_preserves_rhs_outer_order_errors_and_non_list_values() {
    rt::testing::check(|| {
        assert_eq!(&*run_filter("(1/0) + empty", "[1,2]", true)?, "");
        assert_eq!(&*run_filter(". + empty", "[1,2]", true)?, "");
        assert_eq!(
            &*run_filter(r#"try (error("l") + error("r")) catch ."#, "[1]", true)?,
            r#""r""#
        );
        assert_eq!(&*run_filter(". + .", "[1,2]", true)?, "[1,2,1,2]");
        assert_eq!(&*run_filter(". + null", "[1,2]", true)?, "[1,2]");
        assert_eq!(&*run_filter("null + .", "[1,2]", true)?, "[1,2]");
        assert_eq!(
            &*run_filter(r"try (. + error({code: 7})) catch .code", "[1]", true)?,
            "7"
        );
        assert_eq!(
            &*run_filter(
                r"label $out | reduce range(5) as $x ([]; . + if $x == 3 then break $out else [$x] end)",
                "null",
                true
            )?,
            ""
        );
        assert_eq!(
            &*run_filter(". + ([.[0]], [.[0]])", "[1]", true)?,
            "[1,1]\n[1,1]"
        );
        assert!(matches!(
            fault_kind(r#". + "bad""#, "[1]"),
            FaultKind::Runtime
        ));
        assert_eq!(
            &*run_filter(r"reduce range(3) as $x ({a: 1}; . + {b: .a})", "null", true)?,
            r#"{"a":1,"b":1}"#
        );
        assert_eq!(
            &*run_filter(r"reduce range(5) as $x (0; . + $x)", "null", true)?,
            "10"
        );
        let chain_cases: [(Str, Str, Str); 6] = [
            (
                Str::from(r#"try ((error("a") + error("b")) + error("c")) catch ."#),
                Str::lit("[1]"),
                Str::from(r#""c""#),
            ),
            (
                Str::from(r#"try ((error("a") + error("b")) + empty) catch ."#),
                Str::lit("[1]"),
                Str::new(),
            ),
            (
                Str::from(r#"try ((error("a") + empty) + error("c")) catch ."#),
                Str::lit("[1]"),
                Str::from(r#""c""#),
            ),
            (
                Str::lit("((1, 2) + 10) + 100"),
                Str::lit("null"),
                Str::lit("111\n112"),
            ),
            (
                Str::lit("1 + (10, 20) + (100, 200)"),
                Str::lit("null"),
                Str::lit("111\n121\n211\n221"),
            ),
            (
                Str::from(r"(. + [2]) + [3]"),
                Str::lit("[1]"),
                Str::lit("[1,2,3]"),
            ),
        ];
        for (filter, doc, want) in chain_cases.iter() {
            assert_eq!(
                &*run_filter(filter, doc, true)?,
                AsRef::<str>::as_ref(&want)
            );
        }
        Ok(())
    });
}

pub(crate) fn command_cli_text(words: &[Str]) -> Result<(u8, Str, Str), Malformed> {
    {
        let _layer_12 = rt::sys::stdio::Capture::provide();

        let code = exec_words(words, DEFAULT_STACK_BYTES);
        Ok((
            code,
            rt::sys::stdio::Capture::stdout_text()?,
            rt::sys::stdio::Capture::stderr_text()?,
        ))
    }
}

pub(crate) fn write_module(path: &str, content: &str) -> Result<(), IoError> {
    rt::sys::fs::write(path, &content.as_bytes().to_vec())
}

#[test]
fn module_lookup_resolves_relative_search_jq_main_tilde_origin_and_dot_jq() {
    rt::testing::check(|| {
        {
            let _layer_18 = rt::sys::SystemEnv::provide();
            let _layer_19 = rt::sys::SystemFs::provide();
            let _layer_20 = rt::sys::clock::Live::provide();
            let _layer_21 = rt::sys::stdio::Null::provide();

            let root = fresh_dir("modules")?;
            let end_13__ = 'defer_13: {
                match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/lib/geo/sub"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/lib/ord/jq"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/lib/ord2/jq"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/lib/sub/nest/jq"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/lib/dpkg/jq"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/lib/dpkg2/jq"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/subprog/sub"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/home/mods"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/home_dir/.jq"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/home_imp"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/home_bad"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(&rt::text(&[&root, &"/lib/math.jq"]), "def pi: 3;\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/lib/geo/circle.jq"]),
                    r#"import "math" as m {search: "../"}; def area: m::pi * . * .;"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/lib/geo/sib.jq"]),
                    r#"def who: "geo";"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/lib/geo/rel_here.jq"]),
                    r#"import "sib" as s {search: "./"}; def r: s::who;"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/lib/geo/rel_empty.jq"]),
                    r#"import "sib" as s {search: ""}; def r: s::who;"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/lib/geo/rel_dot.jq"]),
                    r#"import "sib" as s {search: "."}; def r: s::who;"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/lib/geo/rel_arr.jq"]),
                    r#"import "sib" as s {search: ["./nope", "./"]}; def r: s::who;"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/lib/geo/sub/s.jq"]),
                    r#"def who: "geo_sub";"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/lib/geo/rel_sub.jq"]),
                    r#"import "s" as s {search: "sub"}; def r: s::who;"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/lib/geo/no_fallback.jq"]),
                    r#"import "math" as m {search: "./nope"}; def r: m::pi;"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(&rt::text(&[&root, &"/lib/use_hi.jq"]), "def in_mod: hi;") {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/lib/inc.jq"]),
                    r#"def hi: "from_inc";"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(&rt::text(&[&root, &"/lib/ord.jq"]), r#"def v: "dot_jq";"#) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/lib/ord/ord.jq"]),
                    r#"def v: "same_jq";"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/lib/ord/jq/main.jq"]),
                    r#"def v: "jq_main";"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/lib/ord2/ord2.jq"]),
                    r#"def v: "same_jq";"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/lib/ord2/jq/main.jq"]),
                    r#"module {src: "jq_main"}; def v: "jq_main";"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/lib/sub/nest/jq/main.jq"]),
                    r#"def v: "nest_main";"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(&rt::text(&[&root, &"/lib/dpkg/jq/main.json"]), "42\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(&rt::text(&[&root, &"/lib/dpkg2/dpkg2.json"]), "1\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(&rt::text(&[&root, &"/lib/dpkg2/jq/main.json"]), "2\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/subprog/sp.jq"]),
                    r#"def who: "subprog";"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/subprog/p_rel.jq"]),
                    r#"import "sp" as s {search: "./"}; s::who"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/subprog/p_dot.jq"]),
                    r#"import "sp" as s {search: "."}; s::who"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/subprog/p_up.jq"]),
                    r#"import "math" as m {search: "../lib"}; m::pi"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(&rt::text(&[&root, &"/subprog/p_hi.jq"]), "hi") {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(&rt::text(&[&root, &"/home/mods/a.jq"]), "def f: 1;\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(&rt::text(&[&root, &"/home/hroot.jq"]), "def f: 9;\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(&rt::text(&[&root, &"/home/.jq"]), r#"def hi: "hello";"#) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/home_dir/.jq/d.jq"]),
                    "def fromdir: 7;\n",
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(&rt::text(&[&root, &"/home_imp/dep.jq"]), "def dep: 5;\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/home_imp/.jq"]),
                    r#"include "dep" {search: "./"}; def exposed: dep;"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                match write_module(&rt::text(&[&root, &"/home_bad/.jq"]), "def x: 1; 2\n") {
                    Ok(v) => v,
                    Err(e) => break 'defer_13 Err(e.into()),
                };
                let lib = rt::text(&[&root, &"/lib"]);
                {
                    let _layer_15 = rt::sys::env::Test::provide();

                    {
                        let _layer_14 = CommandHost::provide();

                        rt::sys::env::Test::set("HOME", &rt::text(&[&root, &"/home"]));
                        // Relative `search` inside modules.
                        let (c1, o1, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::from(r#"import "geo/circle" as c; 2 | c::area"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(c1, 0);
                        assert_eq!(&*o1, "12\n");
                        let (c2, o2, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::from(r#"import "geo/rel_here" as r; r::r"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(c2, 0);
                        assert_eq!(&*o2, "\"geo\"\n");
                        let (c3, o3, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::from(r#"import "geo/rel_empty" as r; r::r"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(c3, 0);
                        assert_eq!(&*o3, "\"geo\"\n");
                        let (c4, o4, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::from(r#"import "geo/rel_sub" as r; r::r"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(c4, 0);
                        assert_eq!(&*o4, "\"geo_sub\"\n");
                        let (c5, o5, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::from(r#"import "geo/rel_arr" as r; r::r"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(c5, 0);
                        assert_eq!(&*o5, "\"geo\"\n");
                        // Exact `.` stays anchored to cwd and does not match the module's folder.
                        let (c6, _, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::from(r#"import "geo/rel_dot" as r; r::r"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(c6, 3);
                        let (c7, _, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::from(r#"import "geo/no_fallback" as r; r::r"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(c7, 3);
                        // Relative `search` inside `-f` programs.
                        let (f1, fo1, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-f"),
                            rt::text(&[&root, &"/subprog/p_rel.jq"]),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(f1, 0);
                        assert_eq!(&*fo1, "\"subprog\"\n");
                        let (f2, _, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-f"),
                            rt::text(&[&root, &"/subprog/p_dot.jq"]),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(f2, 3);
                        let (f3, fo3, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-f"),
                            rt::text(&[&root, &"/subprog/p_up.jq"]),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(f3, 0);
                        assert_eq!(&*fo3, "3\n");
                        let (f4, fo4, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-f"),
                            rt::text(&[&root, &"/subprog/p_hi.jq"]),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(f4, 0);
                        assert_eq!(&*fo4, "\"hello\"\n");
                        // Candidate precedence: `name<ext>`, `name/jq/main<ext>`, `name/<child><ext>`.
                        let (p1, po1, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::from(r#"import "ord" as o; o::v"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(p1, 0);
                        assert_eq!(&*po1, "\"dot_jq\"\n");
                        let (p2, po2, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::from(r#"import "ord2" as o; o::v"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(p2, 0);
                        assert_eq!(&*po2, "\"jq_main\"\n");
                        let (p3, po3, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::from(r#"import "sub/nest" as o; o::v"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(p3, 0);
                        assert_eq!(&*po3, "\"nest_main\"\n");
                        let (p4, po4, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::from(r#"import "dpkg" as $d; $d"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(p4, 0);
                        assert_eq!(&*po4, "[42]\n");
                        let (p5, po5, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::from(r#"import "dpkg2" as $d; $d"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(p5, 0);
                        assert_eq!(&*po5, "[2]\n");
                        // `-L` preserves deferred `~/...`, `$ORIGIN/...`, and missing paths until lookup.
                        let (t1, to1, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            Str::lit("~/mods"),
                            Str::from(r#"import "a" as a; a::f"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(t1, 0);
                        assert_eq!(&*to1, "1\n");
                        let (t2, to2, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            Str::lit("~/mods"),
                            Str::lit("get_search_list"),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(t2, 0);
                        assert_eq!(&*to2, "[\"~/mods\"]\n");
                        let (t3, _, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            Str::lit("~"),
                            Str::from(r#"import "hroot" as h; h::f"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(t3, 3);
                        let (t4, to4, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            Str::lit("$ORIGIN/x"),
                            Str::lit("get_search_list"),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(t4, 0);
                        assert_eq!(&*to4, "[\"$ORIGIN/x\"]\n");
                        let (t5, to5, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            rt::text(&[&root, &"/missing_dir"]),
                            Str::lit("get_search_list"),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(t5, 0);
                        let want_missing =
                            to_json_text(&Value::Str(rt::text(&[&root, &"/missing_dir"])));
                        assert_eq!(&*to5, &*rt::text(&[&"[", &want_missing, &"]\n"]));
                        let expanded =
                            resolve_search_dir(&rt::OsPath::from_str("$ORIGIN/mods"), &None);
                        let want = rt::OsPath::from_str(&query_host::origin()).join_str("mods");
                        assert!(matches!(&expanded, Some(p) if p.view_of() == want.view_of()));
                        // `modulemeta` sees `jq/main.jq` and `~/mods`.
                        let (m1, mo1, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::from(r#""ord2" | modulemeta | [.src, .defs]"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(m1, 0);
                        assert_eq!(&*mo1, "[\"jq_main\",[\"v/0\"]]\n");
                        let (m1b, mo1b, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::from(r#""sub/nest" | modulemeta | .defs"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(m1b, 0);
                        assert_eq!(&*mo1b, "[\"v/0\"]\n");
                        let (m2, mo2, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            Str::lit("~/mods"),
                            Str::from(r#""a" | modulemeta | .defs"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(m2, 0);
                        assert_eq!(&*mo2, "[\"f/0\"]\n");
                        // `~/.jq` file autoload, shadowing, and module isolation.
                        let (h1, ho1, _) =
                            match command_cli_text(&[Str::lit("-nc"), Str::lit("hi")]) {
                                Ok(v) => v,
                                Err(e) => break 'defer_13 Err(e.into()),
                            };
                        assert_eq!(h1, 0);
                        assert_eq!(&*ho1, "\"hello\"\n");
                        let (h2, ho2, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::lit("hi"),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(h2, 0);
                        assert_eq!(&*ho2, "\"hello\"\n");
                        let (h3, ho3, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::from(r#"def hi: "prog"; hi"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(h3, 0);
                        assert_eq!(&*ho3, "\"prog\"\n");
                        let (h4, ho4, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::from(r#"include "inc"; hi"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(h4, 0);
                        assert_eq!(&*ho4, "\"from_inc\"\n");
                        let (h5, _, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            lib.clone(),
                            Str::from(r#"import "use_hi" as u; u::in_mod"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(h5, 3);
                        // `~/.jq` as a directory is skipped for autoload and stays a default search root.
                        rt::sys::env::Test::set("HOME", &rt::text(&[&root, &"/home_dir"]));
                        let (hd1, hdo1, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::from(r#"import "d" as d; d::fromdir"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(hd1, 0);
                        assert_eq!(&*hdo1, "7\n");
                        // `~/.jq` imports stay private to `~/.jq`.
                        rt::sys::env::Test::set("HOME", &rt::text(&[&root, &"/home_imp"]));
                        let (hi1, hio1, _) =
                            match command_cli_text(&[Str::lit("-nc"), Str::lit("exposed")]) {
                                Ok(v) => v,
                                Err(e) => break 'defer_13 Err(e.into()),
                            };
                        assert_eq!(hi1, 0);
                        assert_eq!(&*hio1, "5\n");
                        let (hi2, _, _) =
                            match command_cli_text(&[Str::lit("-nc"), Str::lit("dep")]) {
                                Ok(v) => v,
                                Err(e) => break 'defer_13 Err(e.into()),
                            };
                        assert_eq!(hi2, 3);
                        // `~/.jq` with a main expression is a compile error.
                        rt::sys::env::Test::set("HOME", &rt::text(&[&root, &"/home_bad"]));
                        let (hb1, _, _) = match command_cli_text(&[Str::lit("-nc"), Str::lit("1")])
                        {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(hb1, 3);
                        // Empty `HOME` skips `~/.jq` and `~/` expansion.
                        rt::sys::env::Test::set("HOME", "");
                        let (he1, _, _) = match command_cli_text(&[Str::lit("-nc"), Str::lit("hi")])
                        {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(he1, 3);
                        let (he2, _, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            Str::lit("~/mods"),
                            Str::from(r#"import "a" as a; a::f"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(he2, 3);
                    }
                }
                // Unset `HOME` also skips `~/.jq` and `~/` expansion.
                {
                    let _layer_17 = rt::sys::env::Test::provide();

                    {
                        let _layer_16 = CommandHost::provide();

                        let (hu1, _, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-L"),
                            Str::lit("~/mods"),
                            Str::from(r#"import "a" as a; a::f"#),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_13 Err(e.into()),
                        };
                        assert_eq!(hu1, 3);
                        Ok(())
                    }
                }
            };
            let _ = rt::sys::fs::remove_tree(&root);
            end_13__
        }
    });
}

#[test]
fn module_lookup_without_search_checks_cwd_before_l_while_modulemeta_skips_cwd() {
    rt::testing::check(|| {
        {
            let _layer_23 = rt::sys::MemFs::provide();
            let _layer_24 = rt::sys::env::Test::provide();
            let _layer_25 = rt::sys::clock::Live::provide();
            let _layer_26 = rt::sys::stdio::Null::provide();

            {
                let _layer_22 = CommandHost::provide();

                rt::sys::fs::make_dir_all("lib")?;
                rt::sys::write_text("w.jq", r#"def who: "cwd";"#)?;
                rt::sys::write_text("only_cwd.jq", r"def only_cwd: 1;")?;
                rt::sys::write_text("lib/w.jq", r#"def who: "lib";"#)?;
                rt::sys::write_text("lib/only_lib.jq", r"def only_lib: 2;")?;
                rt::sys::write_text("lib/x.jq", "def from_lib: 1;\n")?;
                rt::sys::write_text("x.jq", "def from_cwd: 1;\n")?;
                rt::sys::write_text(".jq", "def leak_dotjq: 1;\n")?;
                let (c1, o1, _) = command_cli_text(&[
                    Str::lit("-nc"),
                    Str::lit("-L"),
                    Str::lit("lib"),
                    Str::from(r#"import "w" as w; w::who"#),
                ])?;
                assert_eq!(c1, 0);
                assert_eq!(&*o1, "\"cwd\"\n");
                let (c2, o2, _) = command_cli_text(&[
                    Str::lit("-nc"),
                    Str::from(r#"import "only_cwd" as o; o::only_cwd"#),
                ])?;
                assert_eq!(c2, 0);
                assert_eq!(&*o2, "1\n");
                let (c3, o3, _) = command_cli_text(&[
                    Str::lit("-nc"),
                    Str::lit("-L"),
                    Str::lit("lib"),
                    Str::from(r#"import "only_lib" as o; o::only_lib"#),
                ])?;
                assert_eq!(c3, 0);
                assert_eq!(&*o3, "2\n");
                let (c4, o4, _) = command_cli_text(&[
                    Str::lit("-nc"),
                    Str::lit("-L"),
                    Str::lit("lib"),
                    Str::from(r#""x" | modulemeta | .defs"#),
                ])?;
                assert_eq!(c4, 0);
                assert_eq!(&*o4, "[\"from_lib/0\"]\n");
                let (c5, _, _) =
                    command_cli_text(&[Str::lit("-nc"), Str::from(r#""only_cwd" | modulemeta"#)])?;
                assert_eq!(c5, 5);
                // Unset `HOME` in `Env.Test` must never fall back to `./.jq`.
                let (c6, _, _) = command_cli_text(&[Str::lit("-nc"), Str::lit("leak_dotjq")])?;
                assert_eq!(c6, 3);
                Ok(())
            }
        }
    });
}

#[test]
fn module_lookup_handles_double_slashes_relative_home_symlinks_and_raw_l() {
    rt::testing::check(|| {
        assert!(matches!(file_parent(&rt::OsPath::from_str("p.jq")), None));
        assert!(
            matches!(file_parent(&rt::OsPath::from_str("sub/p.jq")), Some(sp) if sp.eq_bytes(b"sub"))
        );
        {
            let _layer_29 = rt::sys::MemFs::provide();
            let _layer_30 = rt::sys::env::Test::provide();
            let _layer_31 = rt::sys::clock::Live::provide();
            let _layer_32 = rt::sys::stdio::Null::provide();

            {
                let _layer_28 = CommandHost::provide();

                // `USERPROFILE` applies only on Windows when `HOME` is unset, never when `HOME=""`.
                rt::sys::env::Test::set("USERPROFILE", "/up");
                let want_up = { "" };
                assert_eq!(&*query_host::home(), AsRef::<str>::as_ref(&want_up));
                rt::sys::env::Test::set("HOME", "");
                assert_eq!(&*query_host::home(), "");
                // Double slashes after `~/` and `$ORIGIN/` keep their base instead of resetting to `/`.
                rt::sys::env::Test::set("HOME", "/h");
                let orig = rt::OsPath::from_str(&query_host::origin());
                let slash_cases: [(Str, OsPath); 4] = [
                    (
                        Str::lit("~//mods"),
                        rt::OsPath::from_str("/h").join_str("mods"),
                    ),
                    (Str::lit("~//"), rt::OsPath::from_str("/h")),
                    (Str::lit("$ORIGIN//mods"), orig.join_str("mods")),
                    (Str::lit("$ORIGIN//"), orig.clone()),
                ];
                for (raw, want) in slash_cases.iter() {
                    let got = resolve_search_dir(&rt::OsPath::from_str(raw), &None);
                    assert!(matches!(&got, Some(p) if p.view_of() == want.view_of()));
                }
                // Windows strips `\` too and rejects drive-prefixed suffixes instead of dropping `base`.
                assert!(matches!(
                    join_prefix_suffix(PathFlavor::Windows, r"C:\h", b"/C:\\mods"),
                    None
                ));
                assert!(matches!(
                    join_prefix_suffix(PathFlavor::Windows, r"C:\bin", b"//D:mods"),
                    None
                ));
                let win_ok = join_prefix_suffix(PathFlavor::Windows, r"C:\h", b"/\\mods");
                assert!(matches!(&win_ok, Some(wp) if wp.eq_bytes(b"C:\\h\\mods")));
                // Dangling symlink `-L bsym` stays verbatim and anchors to `-f`'s directory.
                rt::sys::fs::symlink("/missing_target", "bsym")?;
                rt::sys::fs::make_dir_all("sub/bsym")?;
                rt::sys::write_text("sub/bsym/k.jq", "def v: 42;\n")?;
                rt::sys::write_text("sub/p.jq", r#"import "k" as k; k::v"#)?;
                let (d1, do1, _) = command_cli_text(&[
                    Str::lit("-nc"),
                    Str::lit("-L"),
                    Str::lit("bsym"),
                    Str::lit("get_search_list"),
                ])?;
                assert_eq!(d1, 0);
                assert_eq!(&*do1, "[\"bsym\"]\n");
                let (d2, do2, _) = command_cli_text(&[
                    Str::lit("-nc"),
                    Str::lit("-L"),
                    Str::lit("bsym"),
                    Str::lit("-f"),
                    Str::lit("sub/p.jq"),
                ])?;
                assert_eq!(d2, 0);
                assert_eq!(&*do2, "42\n");
                // Relative `HOME` falls through to join `from_dir`; bare `-f` anchors to cwd.
                rt::sys::env::Test::set("HOME", "rh");
                rt::sys::fs::make_dir_all("sub/rh/m")?;
                rt::sys::write_text("sub/rh/m/r.jq", "def v: 7;\n")?;
                rt::sys::write_text("sub/p_rh.jq", r#"import "r" as r; r::v"#)?;
                let (r1, ro1, _) = command_cli_text(&[
                    Str::lit("-nc"),
                    Str::lit("-L"),
                    Str::lit("~/m"),
                    Str::lit("-f"),
                    Str::lit("sub/p_rh.jq"),
                ])?;
                assert_eq!(r1, 0);
                assert_eq!(&*ro1, "7\n");
                rt::sys::write_text("b.jq", "def v: 9;\n")?;
                rt::sys::write_text("p_bare.jq", r#"import "b" as b {search: "./"}; b::v"#)?;
                let (b1, bo1, _) =
                    command_cli_text(&[Str::lit("-nc"), Str::lit("-f"), Str::lit("p_bare.jq")])?;
                assert_eq!(b1, 0);
                assert_eq!(&*bo1, "9\n");
                // `HOME=.` with `~/` or `~//` joins `from_dir` rather than hitting the literal `.` rule.
                rt::sys::env::Test::set("HOME", ".");
                rt::sys::write_text("dm.jq", r#"def v: "cwd";"#)?;
                rt::sys::write_text("sub/dm.jq", r#"def v: "sub";"#)?;
                rt::sys::write_text("sub/p_dm.jq", r#"import "dm" as d {search: "~/"}; d::v"#)?;
                rt::sys::write_text("sub/p_dm2.jq", r#"import "dm" as d {search: "~//"}; d::v"#)?;
                let (dm1, dmo1, _) =
                    command_cli_text(&[Str::lit("-nc"), Str::lit("-f"), Str::lit("sub/p_dm.jq")])?;
                assert_eq!(dm1, 0);
                assert_eq!(&*dmo1, "\"sub\"\n");
                let (dm2, dmo2, _) =
                    command_cli_text(&[Str::lit("-nc"), Str::lit("-f"), Str::lit("sub/p_dm2.jq")])?;
                assert_eq!(dm2, 0);
                assert_eq!(&*dmo2, "\"sub\"\n");
                // Existing relative `-L lib` stays cwd-anchored even when `Fs.resolve(".")` returns `"."`.
                rt::sys::fs::make_dir_all("lib")?;
                rt::sys::fs::make_dir_all("sub/lib")?;
                rt::sys::write_text("lib/cm.jq", r#"def v: "cwd_lib";"#)?;
                rt::sys::write_text("sub/lib/cm.jq", r#"def v: "sub_lib";"#)?;
                rt::sys::write_text("sub/p_cm.jq", r#"import "cm" as c; c::v"#)?;
                let (cm1, cmo1, _) = command_cli_text(&[
                    Str::lit("-nc"),
                    Str::lit("-L"),
                    Str::lit("lib"),
                    Str::lit("-f"),
                    Str::lit("sub/p_cm.jq"),
                ])?;
                assert_eq!(cm1, 0);
                assert_eq!(&*cmo1, "\"cwd_lib\"\n");
                // Existing literal `~/mods` stays anchored for `modulemeta` instead of expanding `HOME`.
                rt::sys::fs::make_dir_all("~/mods")?;
                rt::sys::fs::make_dir_all("/h/mods")?;
                rt::sys::write_text("~/mods/lm.jq", "def from_lit: 1;\n")?;
                rt::sys::write_text("/h/mods/lm.jq", "def from_home: 2;\n")?;
                rt::sys::env::Test::set("HOME", "/h");
                let (lm1, lmo1, _) = command_cli_text(&[
                    Str::lit("-nc"),
                    Str::lit("-L"),
                    Str::lit("~/mods"),
                    Str::from(r#""lm" | modulemeta | .defs"#),
                ])?;
                assert_eq!(lm1, 0);
                assert_eq!(&*lmo1, "[\"from_lit/0\"]\n");
            }
        }
        {
            let _layer_38 = rt::sys::SystemEnv::provide();
            let _layer_39 = rt::sys::SystemFs::provide();
            let _layer_40 = rt::sys::SystemProcess::provide();
            let _layer_41 = rt::sys::clock::Live::provide();
            let _layer_42 = rt::sys::stdio::Null::provide();

            let root = fresh_dir("modules-sym")?;
            let end_33__ = 'defer_33: {
                match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/real"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_33 Err(e.into()),
                };
                match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/sub"])) {
                    Ok(v) => v,
                    Err(e) => break 'defer_33 Err(e.into()),
                };
                match write_module(
                    &rt::text(&[&root, &"/real/p.jq"]),
                    r#"import "y" as y {search: "./"}; y::v"#,
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_33 Err(e.into()),
                };
                match write_module(&rt::text(&[&root, &"/real/y.jq"]), r#"def v: "real";"#) {
                    Ok(v) => v,
                    Err(e) => break 'defer_33 Err(e.into()),
                };
                match write_module(&rt::text(&[&root, &"/sub/y.jq"]), r#"def v: "sub";"#) {
                    Ok(v) => v,
                    Err(e) => break 'defer_33 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&root, &"/real/p.jq"]),
                    &rt::text(&[&root, &"/sub/p.jq"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_33 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&root, &"/sub"]),
                    &rt::text(&[&root, &"/link_dir"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_33 Err(e.into()),
                };
                match rt::sys::fs::symlink(
                    &rt::text(&[&root, &"/missing_target"]),
                    &rt::text(&[&root, &"/bsym"]),
                ) {
                    Ok(v) => v,
                    Err(e) => break 'defer_33 Err(e.into()),
                };
                {
                    let _layer_37 = rt::sys::env::Test::provide();

                    {
                        let _layer_36 = CommandHost::provide();

                        let (s1, so1, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-f"),
                            rt::text(&[&root, &"/sub/p.jq"]),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_33 Err(e.into()),
                        };
                        assert_eq!(s1, 0);
                        assert_eq!(&*so1, "\"sub\"\n");
                        let (s2, so2, _) = match command_cli_text(&[
                            Str::lit("-nc"),
                            Str::lit("-f"),
                            rt::text(&[&root, &"/link_dir/p.jq"]),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_33 Err(e.into()),
                        };
                        assert_eq!(s2, 0);
                        assert_eq!(&*so2, "\"sub\"\n");
                        match write_module(&rt::text(&[&root, &"/sub/orig.jq"]), "get_prog_origin")
                        {
                            Ok(v) => v,
                            Err(e) => break 'defer_33 Err(e.into()),
                        };
                        let (so_rc, so_out, _) = match command_cli_text(&[
                            Str::lit("-nr"),
                            Str::lit("-f"),
                            rt::text(&[&root, &"/link_dir/orig.jq"]),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_33 Err(e.into()),
                        };
                        assert_eq!(so_rc, 0);
                        let want_orig = match rt::sys::fs::resolve(&rt::text(&[&root, &"/sub"])) {
                            Ok(v) => v,
                            Err(e) => break 'defer_33 Err(e.into()),
                        };
                        assert_eq!(&*so_out, &*rt::text(&[&want_orig, &"\n"]));
                        let (s3, so3, _) = match command_cli_text(&[
                            Str::lit("-nr"),
                            Str::lit("-L"),
                            rt::text(&[&root, &"/bsym"]),
                            Str::lit("get_search_list[0]"),
                        ]) {
                            Ok(v) => v,
                            Err(e) => break 'defer_33 Err(e.into()),
                        };
                        assert_eq!(s3, 0);
                        assert_eq!(&*so3, &*rt::text(&[&root, &"/bsym\n"]));
                        // `~/.jq` skips non-regular entries and follows symlinks to regular files.
                        match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/home_dev"])) {
                            Ok(v) => v,
                            Err(e) => break 'defer_33 Err(e.into()),
                        };
                        match rt::sys::fs::symlink(
                            "/dev/zero",
                            &rt::text(&[&root, &"/home_dev/.jq"]),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_33 Err(e.into()),
                        };
                        rt::sys::env::Test::set("HOME", &rt::text(&[&root, &"/home_dev"]));
                        let (dv_rc, dv_out, _) =
                            match command_cli_text(&[Str::lit("-nc"), Str::lit("1")]) {
                                Ok(v) => v,
                                Err(e) => break 'defer_33 Err(e.into()),
                            };
                        assert_eq!(dv_rc, 0);
                        assert_eq!(&*dv_out, "1\n");
                        match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/home_fifo"])) {
                            Ok(v) => v,
                            Err(e) => break 'defer_33 Err(e.into()),
                        };
                        let mut mk = rt::sys::command("mkfifo");
                        rt::sys::arg(&mut mk, &rt::text(&[&root, &"/home_fifo/.jq"]));
                        assert!(
                            (match rt::sys::process::run_status(&mk) {
                                Ok(v) => v,
                                Err(e) => break 'defer_33 Err(e.into()),
                            })
                            .status
                                == Exit::Code(0)
                        );
                        rt::sys::env::Test::set("HOME", &rt::text(&[&root, &"/home_fifo"]));
                        let (ff_rc, ff_out, _) =
                            match command_cli_text(&[Str::lit("-nc"), Str::lit("1")]) {
                                Ok(v) => v,
                                Err(e) => break 'defer_33 Err(e.into()),
                            };
                        assert_eq!(ff_rc, 0);
                        assert_eq!(&*ff_out, "1\n");
                        match rt::sys::fs::make_dir_all(&rt::text(&[&root, &"/home_sym"])) {
                            Ok(v) => v,
                            Err(e) => break 'defer_33 Err(e.into()),
                        };
                        match write_module(&rt::text(&[&root, &"/real_dot.jq"]), "def sym_hi: 5;\n")
                        {
                            Ok(v) => v,
                            Err(e) => break 'defer_33 Err(e.into()),
                        };
                        match rt::sys::fs::symlink(
                            &rt::text(&[&root, &"/real_dot.jq"]),
                            &rt::text(&[&root, &"/home_sym/.jq"]),
                        ) {
                            Ok(v) => v,
                            Err(e) => break 'defer_33 Err(e.into()),
                        };
                        rt::sys::env::Test::set("HOME", &rt::text(&[&root, &"/home_sym"]));
                        let (hs_rc, hs_out, _) =
                            match command_cli_text(&[Str::lit("-nc"), Str::lit("sym_hi")]) {
                                Ok(v) => v,
                                Err(e) => break 'defer_33 Err(e.into()),
                            };
                        assert_eq!(hs_rc, 0);
                        assert_eq!(&*hs_out, "5\n");
                        rt::sys::env::Test::set("HOME", "");
                        // Existing relative non-UTF-8 `-L` dir anchors to cwd instead of `from_dir`.
                        if cfg!(target_os = "linux") {
                            let raw_dir_b =
                                heme_cli::raw_arg(&rt::text(&[&root, &"/lib-"]), &[0xff]);
                            let raw_dir = rt::OsPath::from_bytes(&raw_dir_b);
                            match rt::sys::fs::create_dir_mode_os(&raw_dir, 493) {
                                Ok(v) => v,
                                Err(e) => break 'defer_33 Err(e.into()),
                            };
                            match rt::sys::fs::write_atomic_os(
                                &raw_dir.join_str("m.jq"),
                                b"def v: 77;\n",
                            ) {
                                Ok(v) => v,
                                Err(e) => break 'defer_33 Err(e.into()),
                            };
                            let cwd = match rt::sys::fs::resolve(".") {
                                Ok(v) => v,
                                Err(e) => break 'defer_33 Err(e.into()),
                            };
                            let mut rel_b = Bytes::new();
                            let mut deep = Bytes::new();
                            rt::push_bytes(&mut deep, root.as_bytes());
                            let cwd_bytes = cwd.as_bytes();
                            for i in 0..cwd_bytes.len() as u64 {
                                if cwd_bytes[i as usize] == b'/' && i + 1 < cwd_bytes.len() as u64 {
                                    rt::push_bytes(&mut rel_b, "../".as_bytes());
                                    rt::push_bytes(&mut deep, "/d".as_bytes());
                                }
                            }
                            rt::push_bytes(&mut deep, "/d/d".as_bytes());
                            let root_abs = match rt::sys::fs::resolve(&root) {
                                Ok(v) => v,
                                Err(e) => break 'defer_33 Err(e.into()),
                            };
                            rt::push_bytes(&mut rel_b, (&root_abs[1..root_abs.len()]).as_bytes());
                            rt::push_bytes(&mut rel_b, b"/lib-\xff");
                            let rel_path = rt::OsPath::from_bytes(&rel_b);
                            assert!(
                                matches!(library_arg_path(&rel_path), LibraryEntry::Anchored(ap) if ap.is_absolute())
                            );
                            let deep_dir = bytes_to_str(&deep).unwrap_or_default();
                            match rt::sys::fs::make_dir_all(&deep_dir) {
                                Ok(v) => v,
                                Err(e) => break 'defer_33 Err(e.into()),
                            };
                            let deep_prog = rt::text(&[&deep_dir, &"/p.jq"]);
                            match write_module(&deep_prog, r#"import "m" as m; m::v"#) {
                                Ok(v) => v,
                                Err(e) => break 'defer_33 Err(e.into()),
                            };
                            {
                                let _layer_35 = rt::sys::stdio::Capture::provide();

                                let code = exec_raw_words(
                                    &[
                                        heme_cli::raw_arg("-nc", &[]),
                                        heme_cli::raw_arg("-L", &[]),
                                        rel_b,
                                        heme_cli::raw_arg("-f", &[]),
                                        heme_cli::raw_arg(&deep_prog, &[]),
                                    ],
                                    DEFAULT_STACK_BYTES,
                                );
                                assert_eq!(code, 0);
                                assert_eq!(
                                    &*(match rt::sys::stdio::Capture::stdout_text() {
                                        Ok(v) => v,
                                        Err(e) => break 'defer_33 Err(e.into()),
                                    }),
                                    "77\n"
                                );
                            }
                        };
                        Ok(())
                    }
                }
            };
            let _ = rt::sys::fs::remove_tree(&root);
            end_33__
        }
    });
}

#[test]
fn streamed_defs_borrow_projected_variable_chains_across_caller_continuations() {
    rt::testing::check(|| {
        // Cloning a 2000-element array 500 times allocates > 80 MB; borrowing stays under 4 MiB.
        let budget: u64 = 4_194_304;
        let bind = r"{b:[range(1; 2001)]} as $a | ";
        let sl = r"[range(500) | f | length] | add";
        let s0 = r"[range(500) | f | .[0]] | add";
        let q_dot = rt::str_concat(
            &rt::str_concat(
                bind,
                r"def f: ($a | .b | .), []; [range(500) | first(f | . | length)]",
            ),
            " | add",
        );
        let q_nest = rt::str_concat(
            r"{b:{c:[range(1; 2001)]}} as $a | def f: $a | .b | .c; ",
            sl,
        );
        let q_idx = rt::str_concat(
            r"[[range(1; 2001)]] as $a | def f: $a | .[0]?; ",
            r"[range(500) | f | . | length] | add",
        );
        let q_arg = rt::str_concat(
            &rt::str_concat(r"def outer($a): def f: $a | .b; ", sl),
            r"; outer({b:[range(1; 2001)]})",
        );
        let cases: Vec<(Str, Str)> = vec![
            (
                rt::str_concat(&rt::str_concat(bind, r"def f: $a | .b; "), sl),
                Str::lit("1000000"),
            ),
            (
                rt::str_concat(&rt::str_concat(bind, r"def f: $a | .b; "), s0),
                Str::lit("500"),
            ),
            (
                rt::str_concat(&rt::str_concat(bind, r"def f: ($a | .b) | .; "), sl),
                Str::lit("1000000"),
            ),
            (
                rt::str_concat(&rt::str_concat(bind, r"def f: ($a | .b) | .; "), s0),
                Str::lit("500"),
            ),
            (
                rt::str_concat(&rt::str_concat(bind, r"def f: 0 | $a | .b; "), sl),
                Str::lit("1000000"),
            ),
            (
                rt::str_concat(&rt::str_concat(bind, r"def f: 0 | $a | .b; "), s0),
                Str::lit("500"),
            ),
            (q_dot, Str::lit("1000000")),
            (q_nest, Str::lit("1000000")),
            (q_idx, Str::lit("1000000")),
            (
                rt::str_concat(bind, r"def f: $a | .b?; [range(500) | f | type] | length"),
                Str::lit("500"),
            ),
            (q_arg, Str::lit("1000000")),
        ];
        for (filter, want) in cases.iter() {
            let (got, used) = counted_filter_bytes(filter, "null")?;
            assert!(
                got == *want,
                "{}",
                rt::text(&[&filter, &" gave ", &got, &", not ", &want])
            );
            assert!(
                used < budget,
                "{}",
                rt::text(&[&filter, &" used ", &used, &" bytes"])
            );
        }
        let var_doc = run_filter("{b:[range(1; 2001)]}", "null", true)?;
        let var_cases: Vec<(Str, Str)> = vec![
            (rt::str_concat(r"def f: $a | .b; ", sl), Str::lit("1000000")),
            (
                rt::str_concat(r"def f: ($a | .b) | .; ", s0),
                Str::lit("500"),
            ),
            (
                rt::str_concat(r"def f: 0 | $a | .b; ", sl),
                Str::lit("1000000"),
            ),
        ];
        for (filter, want) in var_cases.iter() {
            let (got, used) = run_with_var(filter, "a", &var_doc)?;
            assert!(
                got == *want,
                "{}",
                rt::text(&[&"var ", &filter, &" gave ", &got, &", not ", &want])
            );
            assert!(
                used < budget,
                "{}",
                rt::text(&[&"var ", &filter, &" used ", &used, &" bytes"])
            );
        }
        let q_suf = rt::str_concat(
            &rt::str_concat(
                r"1 as $a | def f: if . > 0 then ($a | .b?), (. - 1 | f) else 0 end; [2000 | f",
                &rt::text::repeat(" | length", 2000),
            ),
            "] | add",
        );
        let q_flat = rt::str_concat(
            &rt::str_concat(
                r"{b:[1]} as $a | [1] as $one | def f: ([]",
                &rt::text::repeat(r" | . + $one", 2000),
            ),
            r" | $a | .b), []; first(f | length)",
        );
        let q_d63 = rt::str_concat(
            &rt::str_concat(
                &rt::str_concat(
                    r"(reduce range(63) as $_ ([range(1; 2001)]; {b: .})) as $a | def f: $a",
                    &rt::text::repeat(" | .b", 63),
                ),
                "; ",
            ),
            sl,
        );
        let q_d64 = rt::str_concat(
            &rt::str_concat(
                r"(reduce range(64) as $_ ([range(1; 2001)]; {b: .})) as $a | def f: $a",
                &rt::text::repeat(" | .b", 64),
            ),
            "; f | length",
        );
        let scaled: Vec<(Str, Str, Str, u64)> = vec![
            (Str::lit("opt_miss_suffix"), q_suf, Str::lit("0"), budget),
            (Str::lit("depth_63"), q_d63, Str::lit("1000000"), budget),
            (Str::lit("depth_64"), q_d64, Str::lit("2000"), budget),
            (
                Str::lit("flat_prefix_add"),
                q_flat,
                Str::lit("1"),
                budget * 2,
            ),
        ];
        for (name, filter, want, cap) in scaled.iter() {
            let (got, used) = counted_filter_bytes(filter, "null")?;
            assert!(
                got == *want,
                "{}",
                rt::text(&[&name, &" gave ", &got, &", not ", &want])
            );
            assert!(
                used < *cap,
                "{}",
                rt::text(&[&name, &" used ", &used, &" bytes"])
            );
        }
        Ok(())
    });
}

#[test]
fn streamed_defs_returning_projected_variable_chains_preserve_scope_and_control_flow() {
    rt::testing::check(|| {
        let sh = r"{b:{outer:1}} as $a | def f($k): ($a | .b), {}; ";
        let q_sh1 = rt::str_concat(
            sh,
            r#""outer" as $k | [first(f("in") | .[$k]), first(f("in") | has($k))]"#,
        );
        let q_sh2 = rt::str_concat(
            &rt::str_concat(sh, r#""miss" as $k | [first(f("outer") | .[$k]), "#),
            r#"first(f("outer") | has($k))]"#,
        );
        let q_loc = rt::str_concat(
            r"def f: {b:[1,2,3]} as $a | ($a | .b), []; ",
            r"{b:[]} as $a | [first(f | length), ($a.b | length)]",
        );
        let q_err = rt::str_concat(
            r#"{b:[1,2]} as $a | def f: (error("boom") | $a | .b), []; "#,
            r"try first(f | length) catch .",
        );
        let q_own = r"{b:[1,2]} as $a | def f: ($a | .b), []; [first(f), first(f | . + [4])]";
        let q_rec = rt::str_concat(
            r"{b:[1,2,3,4]} as $a | def f: if . == 0 then ($a | .b), [] ",
            r"else (. - 1 | f) end; first(5000 | f | length)",
        );
        let cases: Vec<(Str, Str)> = vec![
            (q_sh1, Str::lit("[1,true]")),
            (q_sh2, Str::lit("[null,false]")),
            (
                Str::from(r"def f: {b:[.,2,3]} as $a | ($a | .b), []; 1 | first(f | length)"),
                Str::lit("3"),
            ),
            (q_loc, Str::lit("[3,0]")),
            (
                Str::from(r"{b:[1,2]} as $a | def f: (empty | $a | .b), [9]; [f | length]"),
                Str::lit("[1]"),
            ),
            (q_err, Str::from(r#""boom""#)),
            (
                Str::from(r"1 as $a | def f: ($a | .b?), [7,8]; [f | length]"),
                Str::lit("[2]"),
            ),
            (
                Str::from(r"1 as $a | def f: ($a | .[0]?), [7]; [f | length]"),
                Str::lit("[1]"),
            ),
            (
                Str::from(r"{b:[10,20,30]} as $a | def f: ($a | .b), f; [limit(3; f | length)]"),
                Str::lit("[3,3,3]"),
            ),
            (
                Str::from(r"{b:[10,20,30]} as $a | def f: ($a | .b), []; first(f | .[])"),
                Str::lit("10"),
            ),
            (rt::owned(&q_own), Str::lit("[[1,2],[1,2,4]]")),
            (
                Str::from(r"{b:{y:1,x:2}} as $a | def f: ($a | .b), {}; first(f | keys)"),
                Str::from(r#"["x","y"]"#),
            ),
            (
                Str::from(
                    r"{b:[1,2]} as $a | def f: ($a | .b) | .; [range(500) | f | has(0)] | length",
                ),
                Str::lit("500"),
            ),
            (q_rec, Str::lit("4")),
        ];
        for (filter, want) in cases.iter() {
            let got = run_filter(filter, "null", true)?;
            assert!(
                got == *want,
                "{}",
                rt::text(&[&filter, &" gave ", &got, &", not ", &want])
            );
        }
        let budget: u64 = 4_194_304;
        let pad = r"{b:{c:{outer:1}, pad:[range(1; 2001)]}} as $a | def f($k): ($a | .b), {}; ";
        let q_hit = rt::str_concat(
            &rt::str_concat(
                pad,
                r#""outer" as $k | [range(500) | first(f("in") | .c | has($k))] "#,
            ),
            "| map(if . then 1 else 0 end) | add",
        );
        let q_miss = rt::str_concat(pad, r#""miss" as $k | first(f("outer") | .c | has($k))"#);
        let q_lim = rt::str_concat(
            r"{b:[range(1; 2001)]} as $a | def f: ($a | .b), f; ",
            "[limit(500; f | length)] | add",
        );
        let bounded: Vec<(Str, Str, Str)> = vec![
            (Str::lit("partial_has_hit"), q_hit, Str::lit("500")),
            (Str::lit("partial_has_miss"), q_miss, Str::lit("false")),
            (Str::lit("limit_rec"), q_lim, Str::lit("1000000")),
        ];
        for (name, filter, want) in bounded.iter() {
            let (got, used) = counted_filter_bytes(filter, "null")?;
            assert!(
                got == *want,
                "{}",
                rt::text(&[&name, &" gave ", &got, &", not ", &want])
            );
            assert!(
                used < budget,
                "{}",
                rt::text(&[&name, &" used ", &used, &" bytes"])
            );
        }
        Ok(())
    });
}

#[test]
fn commandhost_writes_diagnostic_bytes_verbatim_through_stdio_without_libc() {
    rt::testing::check(|| {
        let _layer_49 = rt::sys::MemFs::provide();
        let _layer_50 = rt::sys::env::Test::provide();
        let _layer_51 = rt::sys::clock::Live::provide();
        let _layer_52 = rt::sys::stdio::Capture::provide();

        {
            let _layer_48 = CommandHost::provide();

            let mut tape: Vec<Str> = Vec::new();
            query_host::diagnostic(&mut tape, "raw-no-nl");
            query_host::diagnostic(&mut tape, "\nsecond\n");
            assert_eq!(tape.len() as u64, 0);
        }
        assert_eq!(
            &*rt::sys::stdio::Capture::stderr_text()?,
            "raw-no-nl\nsecond\n"
        );
        Ok(())
    });
}
