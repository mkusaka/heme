//! `apps/bjq/path_tests.blood`.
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

// One path writer handles owned and general updates. Check the jq
// result at ordinary indices and a bounded refusal above the write limit.
#[test]
fn path_safety_a_step_after_a_piped_path_reads_the_selected_value_not_the_whole_prefix() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("def p: .a | .[0]; p = 9", "{\"a\":[1]}", true)?,
            "{\"a\":[9]}"
        );
        assert_eq!(
            &*run_filter("def p: .a | .[0]; p |= . + 1", "{\"a\":[1]}", true)?,
            "{\"a\":[2]}"
        );
        assert_eq!(
            &*run_filter("def p: .a | .[0] | .x; p = 9", "{\"a\":[{\"x\":1}]}", true)?,
            "{\"a\":[{\"x\":9}]}"
        );
        assert_eq!(
            &*run_filter("def p: .a | .[0]; del(p)", "{\"a\":[1,2]}", true)?,
            "{\"a\":[2]}"
        );
        assert_eq!(
            &*run_filter("(.a | .[0]) = 9", "{\"a\":[1]}", true)?,
            "{\"a\":[9]}"
        );
        Ok(())
    });
}

#[test]
fn path_safety_deep_writes_use_the_same_zipper_for_literal_computed_and_user_paths() {
    rt::testing::check(|| {
        let short = rt::text::repeat(".a", 900);
        let deep = rt::text::repeat(".a", 3000);
        let dynamic = rt::text::repeat("[\u{24}key]", 3000);
        assert_eq!(
            &*run_filter(
                &rt::text(&[&"(", &short, &" = 1) | [..] | length"]),
                "null",
                true
            )?,
            "901"
        );
        assert_eq!(
            &*run_filter(
                &rt::text(&[&"(", &deep, &" = 1) | [..] | length"]),
                "null",
                true
            )?,
            "3001"
        );
        assert_eq!(
            &*run_filter(
                &rt::text(&[&"def p: ", &deep, &"; (p = 1) | (p |= .+1) | p"]),
                "null",
                true
            )?,
            "2"
        );
        assert_eq!(
            &*run_filter(
                &rt::text(&[&"\"a\" as \u{24}key | (.", &dynamic, &" = 1) | ", &deep]),
                "null",
                true
            )?,
            "1"
        );
        Ok(())
    });
}

#[test]
fn path_safety_an_index_past_the_ceiling_fails_before_padding_on_both_writers() {
    rt::testing::check(|| {
        assert!(matches!(
            fault_kind(".[536870912] = 1", "null"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(".[1e18] = 1", "null"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(".[536870912] |= 1", "null"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind(".[536870912]? = 1", "null"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind("[1] | .[536870912] += 1", "null"),
            FaultKind::Runtime
        ));
        // Inside the ceiling the padding still happens, and an empty update still leaves the array.
        assert_eq!(
            &*run_filter("[1] | .[3] = 9", "null", true)?,
            "[1,null,null,9]"
        );
        assert_eq!(
            &*run_filter("[1,2] | .[5] |= empty", "null", true)?,
            "[1,2]"
        );
        Ok(())
    });
}

#[test]
fn path_safety_depth_12000_and_24000_repeated_key_objects_handle_tostream_paths_scalars_and_identity_without_stack_overflow()
 {
    rt::testing::check(|| {
        let expected_12k_path = rt::str_concat(
            &rt::str_concat("[", &rt::text::repeat("\"a\",", 11999)),
            "\"a\"]",
        );
        let expected_12k_ev = rt::str_concat(&rt::str_concat("[", &expected_12k_path), ",1]");
        assert_eq!(
            &*run_filter(
                "setpath([range(12000)|\"a\"];1) | first(tostream)",
                "null",
                true
            )?,
            &*expected_12k_ev
        );
        assert_eq!(
            &*run_filter(
                "setpath([range(12000)|\"a\"];1) | first(paths(scalars))",
                "null",
                true
            )?,
            &*expected_12k_path
        );
        assert_eq!(
            &*run_filter(
                "setpath([range(12000)|\"a\"];1) | first(leaf_paths)",
                "null",
                true
            )?,
            &*expected_12k_path
        );
        assert_eq!(
            &*run_filter(
                "reduce range(12000) as $_ (1; {a:.}) | first(paths(scalars))",
                "null",
                true
            )?,
            &*expected_12k_path
        );
        assert_eq!(
            &*run_filter(
                "setpath([range(12000)|\"a\"];1) | [.. | scalars]",
                "null",
                true
            )?,
            "[1]"
        );
        assert_eq!(
            &*run_filter(
                "setpath([range(12000)|\"a\"];1) | walk(.) | length",
                "null",
                true
            )?,
            "1"
        );
        let expected_24k_doc = rt::str_concat(
            &rt::str_concat(&rt::text::repeat("{\"a\":", 24000), "1"),
            &rt::text::repeat("}", 24000),
        );
        let expected_24k_path = rt::str_concat(
            &rt::str_concat("[", &rt::text::repeat("\"a\",", 23999)),
            "\"a\"]",
        );
        assert_eq!(
            &*run_filter("setpath([range(24000)|\"a\"];1) | .", "null", true)?,
            &*expected_24k_doc
        );
        assert_eq!(
            &*run_filter("reduce range(24000) as $_ (1; {a:.}) | .", "null", true)?,
            &*expected_24k_doc
        );
        assert_eq!(
            &*run_filter(
                "setpath([range(24000)|\"a\"];1) | first(paths(scalars))",
                "null",
                true
            )?,
            &*expected_24k_path
        );
        assert_eq!(
            &*run_filter(
                "setpath([range(24000)|\"a\"];1) | first(tostream) | .[1]",
                "null",
                true
            )?,
            "1"
        );
        assert_eq!(
            &*run_filter("setpath([range(24000)|\"a\"];1) | . == .", "null", true)?,
            "true"
        );
        assert_eq!(
            &*run_filter("setpath([range(24000)|\"a\"];1) | . < .", "null", true)?,
            "false"
        );
        assert_eq!(
            &*run_filter(
                "setpath([range(24000)|\"a\"];1) | . * . | keys | length",
                "null",
                true
            )?,
            "1"
        );
        assert_eq!(
            &*run_filter(
                "setpath([range(24000)|\"a\"];1) | . as $x | contains($x)",
                "null",
                true
            )?,
            "true"
        );
        let read_24k = rt::text::repeat(".a", 24000);
        assert_eq!(
            &*run_filter(
                &rt::text(&[&"setpath([range(24000)|\"a\"];1) | ", &read_24k]),
                "null",
                true
            )?,
            "1"
        );
        assert_eq!(
            &*run_filter("setpath([range(24000)|0];1) | flatten", "null", true)?,
            "[1]"
        );
        Ok(())
    });
}

#[test]
fn path_safety_raw_deep_json_refuses_dom_parsing_cleanly_while_stream_streams_deep_events_and_paths_past_max_tree_depth_fai()
 {
    rt::testing::check(|| {
        {
            let _layer_1 = rt::sys::MemFs::provide();
            let _layer_2 = TestHost::provide();

            let raw_12k = rt::str_concat(
                &rt::str_concat(
                    &rt::str_concat(&rt::text::repeat("{\"a\":", 12000), "1"),
                    &rt::text::repeat("}", 12000),
                ),
                "\n",
            );
            let (c_dom, out_dom, err_dom) = cli_text(&raw_12k, &[Str::lit("-c"), Str::lit(".")])?;
            assert!(
                c_dom == 5
                    && out_dom == ""
                    && err_dom.contains("Exceeds depth limit for parsing at line 1, column 25001")
            );
            let (c_ts, out_ts, err_ts) =
                cli_text(&raw_12k, &[Str::lit("-c"), Str::lit("first(tostream)")])?;
            assert!(
                c_ts == 5
                    && out_ts == ""
                    && err_ts.contains("Exceeds depth limit for parsing at line 1, column 25001")
            );
            assert_eq!(
                &*pull_results("first(inputs) | .[1]", &raw_12k, JsonMode::Events, false)?,
                "[1]"
            );
        }
        assert!(matches!(
            fault_kind("setpath([range(70000)|\"a\"];1)", "null"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind("reduce range(70000) as $_ (1; {a:.})", "null"),
            FaultKind::Runtime
        ));
        assert!(matches!(
            fault_kind("last(foreach range(70000) as $_ (1; {a:.}; 1))", "null"),
            FaultKind::Runtime
        ));
        Ok(())
    });
}

#[test]
fn path_safety_multi_wrapper_folds_grafted_setpath_fromstream_subtrees_and_until_while_enforce_max_tree_depth()
 {
    rt::testing::check(|| {
        // 1. Multi-wrapper reduce (steps <= MAX_TREE_DEPTH, depth > MAX_TREE_DEPTH).
        assert_eq!(
            &*r2_msg(
                "reduce range(10000) as $_ (1; [[[[[[[[.]]]]]]]]) | [., .] | length",
                "null"
            ),
            "Path too deep"
        );
        // 2. Multi-wrapper foreach extracting after crossing MAX_TREE_DEPTH.
        assert_eq!(
            &*r2_msg(
                "foreach range(10000) as $i (1; [[[[[[[[.]]]]]]]]; if $i == 9999 then [., .] | length else empty end)",
                "null"
            ),
            "Path too deep"
        );
        // 3. Chained setpath grafting an existing deep subtree onto a < MAX_TREE_DEPTH path.
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(40000)|0];1) | (. as $v | null | setpath([range(40000)|0];$v))",
                "null"
            ),
            "Path too deep"
        );
        // 4. fromstream leaf event carrying an already-deep subtree past MAX_TREE_DEPTH.
        assert_eq!(
            &*r2_msg(
                "reduce range(3) as $_ (1; . as $d | fromstream(([range(40000)|\"a\"]|[.,$d]),[[\"a\"]]))",
                "null"
            ),
            "Path too deep"
        );
        // 5. until / while / recurse(f) & owned path assignment growing deep trees past MAX_TREE_DEPTH.
        assert_eq!(
            &*r2_msg(
                "[0, 1] | until(.[0] >= 3; [.[0]+1, (.[1] as $v | null | setpath([range(40000)|0]; $v))]) | .[0]",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65520)|0]; 1) | [0, .] | until(.[0] >= 4; [.[0]+1, [[[[[[[[.[1]]]]]]]]]]) | .[0]",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65520)|0]; 1) | [0, .] | last(while(.[0] < 5; [.[0]+1, [[[[[[[[.[1]]]]]]]]]])) | .[0]",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65520)|0]; 1) | [0, .] | [while(.[0] < 5; [.[0]+1, [[[[[[[[.[1]]]]]]]]]])] | length",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65520)|0]; 1) | nth(4; recurse([[[[[[[[.]]]]]]]])) | length",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65530)|\"a\"]; 1) | (. as $v | null | .a.a.a.a.a.a.a.a = $v)",
                "null"
            ),
            "Path too deep"
        );
        Ok(())
    });
}

#[test]
fn path_safety_walk_f_literal_container_wrappers_and_nested_or_generator_defs_enforce_max_tree_depth()
 {
    rt::testing::check(|| {
        // Exact boundary: 65,536 succeeds; 65,537 fails cleanly with Path too deep.
        assert_eq!(
            &*run_filter(
                "null | setpath([range(65536)|0]; 1) | flatten",
                "null",
                true
            )?,
            "[1]"
        );
        assert_eq!(
            &*r2_msg("null | setpath([range(65537)|0]; 1) | flatten", "null"),
            "Path too deep"
        );
        assert_eq!(
            &*run_filter(
                "null | setpath([range(65535)|0]; 1) | [.] | flatten",
                "null",
                true
            )?,
            "[1]"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65535)|0]; 1) | [[.]] | flatten",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65536)|0]; 1) | [[[[[[[[.]]]]]]]] | flatten",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65536)|0]; 1) | {a:{a:{a:{a:.}}}}",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65536)|0]; 1) | {a: ., b: (1, 2)}",
                "null"
            ),
            "Path too deep"
        );
        // Nested and generator user defs.
        assert_eq!(
            &*r2_msg(
                "def g: [.]; def f: g; null | setpath([range(65536)|0]; 1) | f | flatten",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "def g: [.], [.]; def f: g; null | setpath([range(65536)|0]; 1) | [f] | length",
                "null"
            ),
            "Path too deep"
        );
        // walk(f) leaf-grafting (both deep >= 64 and shallow < 64 outer carriers) and owned Node.If ascent.
        assert_eq!(
            &*run_filter(
                "null | setpath([range(65500)|0]; 1) as $b | (null | setpath([range(36)|0]; 1)) | walk(if type == \"number\" then $b else . end) | flatten",
                "null",
                true
            )?,
            "[1]"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65500)|0]; 1) as $b | (null | setpath([range(100)|0]; 1)) | walk(if type == \"number\" then $b else . end) | flatten",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65530)|0]; 1) as $b | (null | setpath([range(10)|0]; 1)) | walk(if type == \"number\" then $b else . end) | flatten",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*run_filter(
                "null | setpath([range(20000)|\"a\"]; []) | walk(if . == [] then [1] else . + {} end) | getpath([range(20000)|\"a\"])",
                "null",
                true
            )?,
            "[1]"
        );
        // Exact MAX_TREE_DEPTH (65,536) getpath reads must not overflow the call stack.
        assert_eq!(
            &*run_filter(
                "null | setpath([range(65536)|0]; 1) | getpath([range(65536)|0])",
                "null",
                true
            )?,
            "1"
        );
        assert_eq!(
            &*run_filter(
                "null | setpath([range(65536)|\"a\"]; 1) | getpath([range(65536)|\"a\"])",
                "null",
                true
            )?,
            "1"
        );
        assert_eq!(
            &*run_filter(
                "null | setpath([range(65536)|\"a\"]; 1) | getpath([range(65535)|\"a\"] + [\"missing\"])",
                "null",
                true
            )?,
            "null"
        );
        // Keyed `|=` inside reduce / foreach and wrapper builtins (`to_entries`, `group_by`).
        assert_eq!(
            &*r2_msg("reduce range(70000) as $i ({a: 1}; .a |= [.])", "null"),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "[foreach range(70000) as $i ({a: 1}; .a |= [.]; length)] | last",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*run_filter(
                "null | setpath([range(65535)|\"a\"]; 1) | to_entries | length",
                "null",
                true
            )?,
            "1"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65536)|\"a\"]; 1) | to_entries | length",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg("null | setpath([range(65536)|0]; 1) | group_by(1)", "null"),
            "Path too deep"
        );
        Ok(())
    });
}

#[test]
fn path_safety_construction_time_graft_depth_guard_and_container_guards_refuse_max_tree_depth_before_emission()
 {
    rt::testing::check(|| {
        let chain400 = rt::text::repeat(".a", 400);
        // 163 * 400 + 1 = 65,201 <= 65,536 succeeds; 165 * 400 + 1 = 66,001 > 65,536 fails cleanly.
        assert_eq!(
            &*run_filter(
                &rt::text(&[
                    &"(label $out | foreach range(163) as $i ({}; ",
                    &chain400,
                    &" = .; if $i == 162 then ., break $out else empty end)) | first(tostream) | .[0] | length"
                ]),
                "null",
                true
            )?,
            "65200"
        );
        assert_eq!(
            &*r2_msg(
                &rt::text(&[
                    &"(label $out | foreach range(165) as $i ({}; ",
                    &chain400,
                    &" = .; if $i == 164 then ., break $out else empty end)) | first(tostream) | .[0] | length"
                ]),
                "null"
            ),
            "Path too deep"
        );
        // Zero stdout bytes emitted on `label`/`break` or streaming `foreach` crossing MAX_TREE_DEPTH.
        {
            let _layer_3 = rt::sys::MemFs::provide();
            let _layer_4 = TestHost::provide();

            let (c_brk, o_brk, e_brk) = cli_text(
                "",
                &[
                    Str::lit("-n"),
                    Str::lit("-c"),
                    rt::text(&[
                        &"label $out | foreach range(165) as $i ({}; ",
                        &chain400,
                        &" = .; if $i == 164 then ., break $out else empty end)",
                    ]),
                ],
            )?;
            assert!(c_brk == 5 && o_brk == "" && e_brk.contains("Path too deep"));
            let (c_str, o_str, e_str) = cli_text(
                "",
                &[
                    Str::lit("-n"),
                    Str::lit("-c"),
                    rt::text(&[
                        &"foreach range(165) as $i ({}; ",
                        &chain400,
                        &" = .; if $i == 164 then . else empty end)",
                    ]),
                ],
            )?;
            assert!(c_str == 5 && o_str == "" && e_str.contains("Path too deep"));
        }
        // Container wrappers (`map`, `map_values`, `with_entries`, `walk`, `.[] |=`, `INDEX`, `JOIN`, and root-key `reduce`).
        assert_eq!(
            &*r2_msg("[null | setpath([range(65535)|0]; 1)] | map([.])", "null"),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "{a: (null | setpath([range(65535)|0]; 1))} | map_values([.])",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "{a: (null | setpath([range(65535)|0]; 1))} | with_entries(.value |= [.])",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65535)|0]; 1) as $d | {a: 1} | walk(if . == 1 then [$d] else . end)",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65536)|0]; 1) as $d | reduce range(1) as $i ({}; .a = $d)",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg("[null | setpath([range(65535)|0]; 1)] | .[] |= [.]", "null"),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "(null | setpath([range(65536)|0]; 1)) as $d | [1] | INDEX($d; \u{22}k\u{22})",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*run_filter(
                "(null | setpath([range(65535)|0]; 1)) as $d | JOIN({\u{22}k\u{22}: $d}; {\u{22}x\u{22}:\u{22}k\u{22}}; .x) | length",
                "null",
                true
            )?,
            "2"
        );
        assert_eq!(
            &*r2_msg(
                "(null | setpath([range(65535)|0]; 1)) as $d | JOIN({\u{22}k\u{22}: $d}; {\u{22}x\u{22}:\u{22}k\u{22}}; .x; [.])",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*run_filter(
                "(null | setpath([range(65534)|0]; 1)) as $d | [{\u{22}x\u{22}:\u{22}k\u{22}}] | JOIN({\u{22}k\u{22}: $d}; .x) | length",
                "null",
                true
            )?,
            "1"
        );
        assert_eq!(
            &*r2_msg(
                "(null | setpath([range(65535)|0]; 1)) as $d | [{\u{22}x\u{22}:\u{22}k\u{22}}] | JOIN({\u{22}k\u{22}: $d}; .x)",
                "null"
            ),
            "Path too deep"
        );
        Ok(())
    });
}

#[test]
fn path_safety_live_foreach_items_stream_local_bindings_and_escaped_collect_sinks_enforce_exact_max_tree_depth()
 {
    rt::testing::check(|| {
        // Exact 65,536 boundary succeeds while 65,537 and 65,538 fail cleanly after update resets state to 0.
        assert_eq!(
            &*run_filter(
                "(null | foreach ((null | setpath([range(65530)|0]; 1)), 1) as $item (0; (null | setpath([range(65536)|0]; 1) | 0); if $item != 1 then [[[[[[$item]]]]]] else empty end)) | first(tostream) | .[0] | length",
                "null",
                true
            )?,
            "65536"
        );
        assert_eq!(
            &*r2_msg(
                "(null | foreach ((null | setpath([range(65530)|0]; 1)), 1) as $item (0; (null | setpath([range(65536)|0]; 1) | 0); if $item != 1 then [[[[[[[$item]]]]]]] else empty end)) | first(tostream) | .[0] | length",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "(null | foreach ((null | setpath([range(65530)|0]; 1)), 1) as $item (0; (null | setpath([range(65536)|0]; 1) | 0); if $item != 1 then [[[[[[[[$item]]]]]]]] else empty end)) | first(tostream) | .[0] | length",
                "null"
            ),
            "Path too deep"
        );
        // Zero stdout bytes emitted when live foreach item crosses MAX_TREE_DEPTH in extract.
        {
            let _layer_5 = rt::sys::MemFs::provide();
            let _layer_6 = TestHost::provide();

            let (code, out, err) = cli_text(
                "",
                &[
                    Str::lit("-n"),
                    Str::lit("-c"),
                    Str::lit(
                        "null | foreach ((null | setpath([range(65530)|0]; 1)), 1) as $item (0; (null | setpath([range(65536)|0]; 1) | 0); if $item != 1 then [[[[[[[[$item]]]]]]]] else empty end)",
                    ),
                ],
            )?;
            assert!(code == 5 && out == "" && err.contains("Path too deep"));
        }
        // Destructured item binding, suspended source-stream pipe/comma frame, nested foreach, and escaped collect sink.
        assert_eq!(
            &*r2_msg(
                "(null | foreach ([0, (null | setpath([range(65529)|0]; 1))], [1, 0]) as [$tag, $item] (0; (null | setpath([range(65536)|0]; 1) | 0); if $tag == 0 then [[[[[[[[$item]]]]]]]] else empty end)) | first(tostream) | .[0] | length",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "(foreach ((null | setpath([range(65530)|0]; 1)) | (1, [[[[[[[[.]]]]]]]])) as $item (0; (null | setpath([range(65536)|0]; 1) | 0); $item)) | if . == 1 then empty else (first(tostream) | .[0] | length) end",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "foreach (1, (foreach (2) as $x (0; (null | setpath([range(65536)|0]; 1) | 0); $x))) as $y (0; if $y == 1 then (null | setpath([range(65530)|0]; 1)) else [[[[[[[[.]]]]]]]] end; length)",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*run_filter(
                "[[[[[[foreach range(32766) as $i (0; if $i < 32765 then [[.]] else 0 end; if $i >= 32764 then . else empty end)]]]]]] | length",
                "null",
                true
            )?,
            "1"
        );
        assert_eq!(
            &*r2_msg(
                "[[[[[[[[foreach range(32766) as $i (0; if $i < 32765 then [[.]] else 0 end; if $i >= 32764 then . else empty end)]]]]]]]] | length",
                "null"
            ),
            "Path too deep"
        );
        Ok(())
    });
}

#[test]
fn path_safety_deep_error_payloads_from_reduce_and_foreach_preserve_max_tree_depth_across_catch() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_msg(
                "try (reduce 1 as $x (null; null | setpath([range(65535)|0]; 1) | error(.))) catch ([[.]] | flatten)",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "try (reduce 1 as $x (null; null | setpath([range(65536)|0]; 1) | error(.))) catch ([.] | flatten)",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "try (foreach 1 as $x (null; null | setpath([range(65535)|0]; 1) | error(.); .)) catch ([[.]] | flatten)",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "try (foreach 1 as $x (null; null | setpath([range(65536)|0]; 1) | error(.); .)) catch ([.] | flatten)",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "try (foreach 1 as $x (null; null | setpath([range(65535)|0]; 1); error(.))) catch ([[.]] | flatten)",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "try (foreach 1 as $x (null; (0, (null | setpath([range(65535)|0]; 1) | error(.))); .)) catch ([[.]] | flatten)",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "try (foreach 1 as $x (null; (0, (null | setpath([range(65535)|0]; 1))); if . == 0 then 0 else error(.) end)) catch ([[.]] | flatten)",
                "null"
            ),
            "Path too deep"
        );
        Ok(())
    });
}

#[test]
fn path_safety_walk_container_ascent_refuses_max_tree_depth_before_callback_observation_or_error_escape()
 {
    rt::testing::check(|| {
        {
            let _layer_7 = rt::sys::MemFs::provide();
            let _layer_8 = TestHost::provide();

            let (c1, o1, e1) = cli_text(
                "",
                &[
                    Str::lit("-n"),
                    Str::lit("-c"),
                    Str::lit(
                        "(null | setpath([range(65500)|0]; 1)) as $b | {top: (null | setpath([range(70)|0]; 1))} | walk(if type == \"number\" then $b elif (type == \"object\" and has(\"top\")) then ((first(tostream) | .[0] | length | debug), .) else . end)",
                    ),
                ],
            )?;
            assert!(c1 == 5 && o1 == "" && !e1.contains("DEBUG") && e1.contains("Path too deep"));
        }
        assert_eq!(
            &*run_filter(
                "(null | setpath([range(65500)|0]; 1)) as $b | {top: (null | setpath([range(70)|0]; 1))} | try walk(if type == \"number\" then $b elif (type == \"object\" and has(\"top\")) then error(.) else . end) catch .",
                "null",
                true
            )?,
            "\"Path too deep\""
        );
        assert_eq!(
            &*run_filter(
                "(null | setpath([range(65530)|0]; 1)) as $b | {top: [[[[[[[[1]]]]]]]]} | try walk(if type == \"number\" then $b elif (type == \"object\" and has(\"top\")) then error(.) else . end) catch .",
                "null",
                true
            )?,
            "\"Path too deep\""
        );
        assert_eq!(
            &*run_filter(
                "(null | setpath([range(65530)|0]; 1)) as $b | {top: [[[[[1]]]]]} | walk(if type == \"number\" then $b else . end) | first(tostream) | .[0] | length",
                "null",
                true
            )?,
            "65536"
        );
        assert_eq!(
            &*r2_msg(
                "(null | setpath([range(65530)|0]; 1)) as $b | {top: [[[[[[1]]]]]]} | walk(if type == \"number\" then $b else . end) | first(tostream) | .[0] | length",
                "null"
            ),
            "Path too deep"
        );
        Ok(())
    });
}

#[test]
fn path_safety_fused_eval_count_and_count_map_enforce_wrapper_depth_identically_to_unfused_compositions()
 {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter(
                "null | [setpath([range(65535)|0]; 1)] | length",
                "null",
                true
            )?,
            "1"
        );
        assert_eq!(
            &*r2_msg("null | [setpath([range(65536)|0]; 1)] | length", "null"),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg("null | [[setpath([range(65536)|0]; 1)]] | length", "null"),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65535)|0]; 1) | [[[.]]] | length",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*run_filter(
                "null | setpath([range(65534)|0]; 1) | [[.]] | length",
                "null",
                true
            )?,
            "1"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65535)|0]; 1) | [[.]] | length",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*run_filter(
                "null | setpath([range(65536)|0]; 1) | [[empty]] | length",
                "null",
                true
            )?,
            "1"
        );
        assert_eq!(
            &*run_filter(
                "[null | setpath([range(65534)|0]; 1)] | map([.]) | length",
                "null",
                true
            )?,
            "1"
        );
        assert_eq!(
            &*r2_msg(
                "[null | setpath([range(65535)|0]; 1)] | map([.]) | length",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65535)|0]; 1) | [{a: .}] | length",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "null | [(setpath([range(65536)|0]; 1), 1)] | length",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "null | [(setpath([range(65536)|0]; 1), error(\"second\"))] | length",
                "null"
            ),
            "second"
        );
        assert_eq!(
            &*r2_msg(
                "null | [(setpath([range(65536)|0]; 1), error(\"second\"))] | . | length",
                "null"
            ),
            "second"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65536)|0]; 1) | [select(true)] | length",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*run_filter(
                "null | setpath([range(65536)|0]; 1) | [select(false)] | length",
                "null",
                true
            )?,
            "0"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65536)|0]; 1) | [values] | length",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65536)|0]; 1) | [[.[]]] | length",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "[1, 2] | map(if . == 1 then (null | setpath([range(65536)|0]; 1)) else error(\"second\") end) | length",
                "null"
            ),
            "second"
        );
        assert_eq!(
            &*r2_msg(
                "[1, 2] | map(if . == 1 then (null | setpath([range(65536)|0]; 1)) else error(\"second\") end) | . | length",
                "null"
            ),
            "second"
        );
        assert_eq!(
            &*r2_msg(
                "[1, 2] | map(if . == 1 then (null | setpath([range(65536)|0]; 1)) else 0 end) | length",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "[1, 2] | [.[] | if . == 1 then [(null | setpath([range(65536)|0]; 1))] else error(\"second\") end] | length",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "[1, 2] | [.[] | if . == 1 then [(null | setpath([range(65536)|0]; 1))] else error(\"second\") end] | . | length",
                "null"
            ),
            "Path too deep"
        );
        assert_eq!(
            &*r2_msg(
                "[1, 2] | [.[] | if . == 1 then [(null | setpath([range(65535)|0]; 1))] else error(\"second\") end] | length",
                "null"
            ),
            "second"
        );
        Ok(())
    });
}

#[test]
fn generator_and_slurped_last_include_the_decoded_input_in_the_fold_depth() {
    rt::testing::check(|| {
        let deep = rt::str_concat(
            &rt::str_concat(&rt::text::repeat("[", 200), "0"),
            &rt::text::repeat("]", 200),
        );
        {
            let _layer_9 = rt::sys::MemFs::provide();

            let q = "foreach range(65470) as $_ (.; [.]; if $_ == 65469 then (first(tostream) | .[0] | length) else empty end)";
            let (gen_, prefix, diag) = cli_text(&deep, &[Str::lit("-c"), rt::owned(&q)])?;
            assert!(gen_ == 5 && prefix == "" && diag.contains("Path too deep"));
            let last =
                "last | reduce range(65470) as $_ (.; [.]) | first(tostream) | .[0] | length";
            let (slurp, line, err) = cli_text(&deep, &[Str::lit("-cs"), rt::owned(&last)])?;
            assert!(slurp == 5 && line == "" && err.contains("Path too deep"));
            let (ok, text, msg) = cli_text(
                &deep,
                &[
                    Str::lit("-cs"),
                    Str::lit(
                        "last | reduce range(65336) as $_ (.; [.]) | first(tostream) | .[0] | length",
                    ),
                ],
            )?;
            assert!(ok == 0 && text == "65536\n" && msg == "");
            Ok(())
        }
    });
}

#[test]
fn del_applies_overlapping_slices_indexes_and_inner_paths_in_the_order_jq_does() {
    rt::testing::check(|| {
        check_eval(&[
            (
                Str::lit("del(.[1:3], .[1])"),
                Str::lit("[0,1,2,3]"),
                Str::lit("[0,3]"),
            ),
            (
                Str::lit("del(.[1], .[1:3])"),
                Str::lit("[0,1,2,3]"),
                Str::lit("[0,3]"),
            ),
            (
                Str::lit("delpaths([[{\"start\":1,\"end\":3}],[1]])"),
                Str::lit("[0,1,2,3]"),
                Str::lit("[0,3]"),
            ),
            (
                Str::lit("del(.[1:4], .[1:4][1:])"),
                Str::lit("[0,1,2,3,4,5]"),
                Str::lit("[0,4,5]"),
            ),
            (
                Str::lit("del(.[1:4][1:], .[1:4])"),
                Str::lit("[0,1,2,3,4,5]"),
                Str::lit("[0,4,5]"),
            ),
            (
                Str::lit("del(.[:-1], .[0:2][0])"),
                Str::lit("[0,1,2,3]"),
                Str::lit("[3]"),
            ),
            (
                Str::lit("del(.[-1], .[0:2][0])"),
                Str::lit("[0,1,2,3]"),
                Str::lit("[1,2]"),
            ),
            (
                Str::lit("del(.[1:3][0], .[2:5][0], .[2:5][-1])"),
                Str::lit("[0,1,2,3,4,5]"),
                Str::lit("[0,2,4]"),
            ),
            (
                Str::lit("del(.[0], .[-1], .[0:2])"),
                Str::lit("[0,1,2,3]"),
                Str::lit("[2]"),
            ),
            (
                Str::lit("del(.[1], .[1.5])"),
                Str::lit("[0,1,2,3]"),
                Str::lit("[0,2,3]"),
            ),
            (
                Str::lit("del(.[nan], .[0])"),
                Str::lit("[0,1,2]"),
                Str::lit("[1,2]"),
            ),
            (
                Str::lit("del(.[nan:3][0], .[nan:3])"),
                Str::lit("[0,1,2,3]"),
                Str::lit("[]"),
            ),
            (
                Str::lit(
                    "delpaths([[{\"start\":nan,\"end\":3}, 0], [{\"start\":nan,\"end\":3}, 1]])",
                ),
                Str::lit("[0,1,2,3]"),
                Str::lit("[1,3]"),
            ),
            (
                Str::lit("del(.[nan:3][1], .[nan:3][0])"),
                Str::lit("[0,1,2,3]"),
                Str::lit("[2,3]"),
            ),
            (
                Str::lit("del(.[nan:3][0], .[nan:3][1])"),
                Str::lit("[0,1,2,3]"),
                Str::lit("[1,3]"),
            ),
            (
                Str::lit("del(.[2:nan][0], .[0:nan][0])"),
                Str::lit("[0,1,2,3]"),
                Str::lit("[1,3]"),
            ),
            (
                Str::lit("del(.[0:nan][0], .[2:nan][0])"),
                Str::lit("[0,1,2,3]"),
                Str::lit("[1,2]"),
            ),
            (
                Str::lit("del(.[3:1], .[2:2])"),
                Str::lit("[0,1,2,3,4]"),
                Str::lit("[0,1,2,3,4]"),
            ),
            (
                Str::lit("del(.[3:1], .[1:3])"),
                Str::lit("[0,1,2,3,4]"),
                Str::lit("[0,3,4]"),
            ),
            (
                Str::lit("del(.[1:4], .[2:5])"),
                Str::lit("[0,1,2,3,4]"),
                Str::lit("[0]"),
            ),
            (
                Str::lit("del(.[2:5], .[1:4])"),
                Str::lit("[0,1,2,3,4]"),
                Str::lit("[0]"),
            ),
            (
                Str::lit("del(.[:-1] | ..)"),
                Str::lit("[0,1,2,3]"),
                Str::lit("[3]"),
            ),
            (
                Str::lit("del(.[:-1] | ..)"),
                Str::lit("[[1,2],[3,4],[5,6]]"),
                Str::lit("[[5,6]]"),
            ),
            (
                Str::lit("try delpaths([[range(65537) | 0], [range(35000) | 0] + [1]]) catch ."),
                Str::lit("null"),
                Str::lit("\"Path too deep\""),
            ),
            (
                Str::lit("del(.[1:3], .[-9], .[9])"),
                Str::lit("[0,1,2,3]"),
                Str::lit("[0,3]"),
            ),
            (
                Str::lit("del(.a[1:3], .a[1], .b.c)"),
                Str::lit("{\"a\":[0,1,2,3],\"b\":{\"c\":1,\"d\":2}}"),
                Str::lit("{\"a\":[0,3],\"b\":{\"d\":2}}"),
            ),
            (
                Str::lit("del(.a.b.c, .a.b.d)"),
                Str::lit("{\"a\":null,\"z\":1}"),
                Str::lit("{\"a\":null,\"z\":1}"),
            ),
            (
                Str::lit("del(.a.b.c, .a.b.d)"),
                Str::lit("{\"z\":1}"),
                Str::lit("{\"z\":1}"),
            ),
            (
                Str::lit("(.[1:3], .[1]) |= empty"),
                Str::lit("[0,1,2,3]"),
                Str::lit("[0,3]"),
            ),
            (
                Str::lit("try del(.[0], .a) catch ."),
                Str::lit("[0,1]"),
                Str::lit("\"Cannot index array with string (\\\"a\\\")\""),
            ),
            (
                Str::lit("try del(.a.b, .a[0]) catch ."),
                Str::lit("{\"a\":{\"b\":1}}"),
                Str::lit("\"Cannot index object with number (0)\""),
            ),
            (
                Str::lit("del(.[1], .)"),
                Str::lit("[1,2]"),
                Str::lit("null"),
            ),
            (
                Str::lit(
                    "reduce range(30000) as $_ ({a: 1, b: 2, c: 3}; [.]) | del(getpath([range(30000) | 0] + ([\"a\"], [\"b\"]))) | getpath([range(30000) | 0])",
                ),
                Str::lit("null"),
                Str::lit("{\"c\":3}"),
            ),
        ])?;
        Ok(())
    });
}

#[test]
fn in_place_container_updates_and_setpath_enforce_exact_max_tree_depth_boundaries() {
    rt::testing::check(|| {
        let d3 = "null | setpath([range(65533)|0]; 1)";
        let d4 = "null | setpath([range(65534)|0]; 1)";
        let d5 = "null | setpath([range(65535)|0]; 1)";
        let d6 = "null | setpath([range(65536)|0]; 1)";
        let o5 = "null | setpath([range(65535)|\"k\"]; 1)";
        let e5 = "null | setpath([range(65535)|0]; [])";
        let e6 = "null | setpath([range(65536)|0]; [])";
        let ts_ok = "null | setpath([range(65535)|0] + [{\"start\":0,\"end\":1}]; [1]) | length";
        let ts_bad = "null | setpath([range(65535)|0] + [{\"start\":0,\"end\":1}]; [[1]]) | length";
        let ts_over = "null | setpath([range(65536)|0] + [{\"start\":0,\"end\":1}]; [1]) | length";
        let is_ok = "null | setpath([{\"start\":0,\"end\":1}] + [range(65535)|0]; [1]) | length";
        let is_bad = "null | setpath([{\"start\":0,\"end\":1}] + [range(65535)|0]; [[1]]) | length";
        let is_over = "null | setpath([{\"start\":0,\"end\":1}] + [range(65536)|0]; 1) | length";
        let wrap36 =
            "null | setpath([range(65500)|0]; 1) | reduce range(36) as $_ (.; [.]) | length";
        let wrap37 =
            "null | setpath([range(65500)|0]; 1) | reduce range(37) as $_ (.; [.]) | length";
        let p64 = "setpath([range(64)|0]; 1) as $x | []";
        let s64 = "({start: 0, end: 1} | setpath([\"k\"] + [range(63)|0]; 1)) as $s | []";
        let o64 = "setpath([range(64)|\"k\"]; 1) as $x | null";
        let ds64 = "setpath([range(64)|0]; 1) as $x | null";
        let too_deep = "Path too deep";
        // Exact MAX_TREE_DEPTH passes across `+=`, `*=`, `//=`, `. |=`, `setpath`, and slices.
        check_eval(&[
            (
                rt::text(&[&"(", &d4, &") as $x | {a: []} | .a += [$x] | .a | length"]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[
                    &"(",
                    &d3,
                    &") as $x | {a: {k: []}} | .a[\"k\"] += [$x] | .a.k | length",
                ]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[
                    &"(",
                    &d4,
                    &") as $x | {a: {}} | .a += {b: $x} | .a | length",
                ]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[
                    &"(",
                    &d5,
                    &") as $x | [[1]] | .[0][0:1] += $x | .[0] | length",
                ]),
                Str::lit("null"),
                Str::lit("2"),
            ),
            (
                rt::text(&[&"(", &d5, &") as $x | {a: $x} | .a += null | .a | length"]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                Str::lit("{} | .a += null"),
                Str::lit("null"),
                Str::lit("{\"a\":null}"),
            ),
            (
                rt::text(&[&"(", &d6, &") | . += [1] | length"]),
                Str::lit("null"),
                Str::lit("2"),
            ),
            (
                rt::text(&[
                    &"(",
                    &d4,
                    &") as $x | {a: {}} | .a *= {b: $x} | .a | length",
                ]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[
                    &"(",
                    &d3,
                    &") as $x | {a: {b: {}}} | .a *= {b: {c: $x}} | .a.b | length",
                ]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[&"(", &d6, &") as $x | {a: [1]} | .a //= $x | .a"]),
                Str::lit("null"),
                Str::lit("[1]"),
            ),
            (
                rt::text(&[&"(", &d5, &") as $x | {a: false} | .a //= $x | .a | length"]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[&"[", &d5, &"] | .[0:1][0] += [1] | length"]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[&"[", &d5, &"] | .[0:1][0] += null | length"]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[&"[", &d5, &"] | .[0:1][0] //= [1] | length"]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[&"[", &o5, &"] | .[0:1][0] *= {z: 1} | length"]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[&"[", &d5, &"] | .[0:1][0:1] += [1] | length"]),
                Str::lit("null"),
                Str::lit("2"),
            ),
            (
                rt::text(&[&"[", &d5, &"] | .[0:1][0:1][0] += [1] | length"]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[&"[[", &d5, &"] | .[0:1][0] += (null, [1]) | length]"]),
                Str::lit("null"),
                Str::lit("[1,1]"),
            ),
            (
                rt::text(&[&"(", &d5, &") as $x | null | .[0:1][0] = $x | length"]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[&"(", &d5, &") as $x | [] | .[0:1][0:1][0] = $x | length"]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[&"(", &d5, &") as $x | [1] | .[0:0][0] = $x | length"]),
                Str::lit("null"),
                Str::lit("2"),
            ),
            (
                rt::text(&[&"(", &d6, &") as $x | null | .[0:1][0:1] = $x | length"]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                Str::lit("null | .[0:1] = []"),
                Str::lit("null"),
                Str::lit("[]"),
            ),
            (rt::owned(&is_ok), Str::lit("null"), Str::lit("1")),
            (
                rt::text(&[&"(", &d6, &") | . |= . | length"]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[&"(", &e6, &") | . |= . | length"]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[&"(", &d5, &") as $x | [] | setpath([0]; $x) | length"]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[&"(", &e5, &") as $x | [] | setpath([0]; $x) | length"]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[&"(", &d6, &") as $x | [] | setpath([]; $x) | length"]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                Str::lit("null | setpath([range(65536)|0]; []) | length"),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                Str::lit("[null | setpath([range(65536)|0]; [], {}) | length]"),
                Str::lit("null"),
                Str::lit("[1,1]"),
            ),
            (rt::owned(&ts_ok), Str::lit("null"), Str::lit("1")),
            (rt::owned(&wrap36), Str::lit("null"), Str::lit("1")),
            (
                rt::text(&[
                    &p64,
                    &" | setpath([range(65471)|0]; first(path(.[$x]))) | length",
                ]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[
                    &s64,
                    &" | setpath([range(65471)|0]; first(path(.[$s]))) | length",
                ]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[
                    &ds64,
                    &" | setpath([range(65470)|0]; first(path(.[$x : 1]))) | length",
                ]),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                rt::text(&[
                    &"(",
                    &d4,
                    &") as $x | null | first(path(.[$x : 1])) | length",
                ]),
                Str::lit("null"),
                Str::lit("1"),
            ),
        ])?;
        // MAX_TREE_DEPTH + 1 and over-deep paths fail cleanly with the expected fault.
        assert_eq!(
            &*r2_msg(
                &rt::text(&[&"(", &d5, &") as $x | {a: []} | .a += [$x]"]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(
                &rt::text(&[&"(", &d4, &") as $x | {a: {k: []}} | .a[\"k\"] += [$x]"]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(
                &rt::text(&[&"(", &d5, &") as $x | {a: {}} | .a += {b: $x}"]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(
                &rt::text(&[&"(", &d6, &") as $x | [[1]] | .[0][0:1] += $x"]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(
                &rt::text(&[&"(", &d5, &") as $x | {a: {}} | .a *= {b: $x}"]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(
                &rt::text(&[&"(", &d4, &") as $x | {a: {b: {}}} | .a *= {b: {c: $x}}"]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(
                &rt::text(&[&"(", &d6, &") as $x | {a: false} | .a //= $x"]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(
                &rt::text(&[&"(", &d6, &") as $x | [", &d5, &"] | .[0:1][0] += $x"]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(
                &rt::text(&[
                    &"(",
                    &d6,
                    &") as $x | [",
                    &d5,
                    &"] | .[0:1][0] += (null, $x)"
                ]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(
                &rt::text(&[&"(", &d5, &") as $x | [", &o5, &"] | .[0:1][0] *= {b: $x}"]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(
                &rt::text(&[&"(", &d6, &") as $x | [false] | .[0:1][0] //= $x"]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(
                &rt::text(&[&"(", &d6, &") as $x | null | .[0:1][0] = $x"]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(
                &rt::text(&[&"(", &d6, &") as $x | [] | .[0:1][0:1][0] = $x"]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(
                &rt::text(&[&"(", &d6, &") as $x | [1] | .[0:0][0] = $x"]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(&rt::text(&[&"[", &d5, &"] | .[0:1][0] |= [.]"]), "null"),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(&*r2_msg(is_bad, "null"), AsRef::<str>::as_ref(&too_deep));
        assert_eq!(&*r2_msg(is_over, "null"), AsRef::<str>::as_ref(&too_deep));
        assert_eq!(
            &*r2_msg(
                "null | setpath([range(65537)|{\"start\":0,\"end\":1}]; [1])",
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg("null | .[0:1] = \"no\"", "null"),
            "A slice of an array can only be assigned another array"
        );
        assert_eq!(
            &*r2_msg("null | getpath([range(65537)|0]) += null", "null"),
            AsRef::<str>::as_ref(&too_deep)
        );
        let gp_alt = "null | getpath([range(65537)|0] + [{\"start\":0,\"end\":0}]) //= 1";
        let gp_alt_edge = "null | getpath([range(65536)|0] + [{\"start\":0,\"end\":0}]) //= 1";
        assert_eq!(&*r2_msg(gp_alt, "null"), AsRef::<str>::as_ref(&too_deep));
        assert_eq!(
            &*r2_msg(gp_alt_edge, "null"),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(
                "{} | .a += null | reduce range(65536) as $_ (.; [.])",
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        let viv2 = "{} | .a[\"b\"] += null | reduce range(65535) as $_ (.; [.])";
        assert_eq!(&*r2_msg(viv2, "null"), AsRef::<str>::as_ref(&too_deep));
        assert_eq!(
            &*r2_msg(&rt::text(&[&"(", &d6, &") | . |= [.]"]), "null"),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(&rt::text(&[&"(", &e6, &") | . |= [.]"]), "null"),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(
                &rt::text(&[&"(", &d6, &") as $x | [] | setpath([0]; $x)"]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg("null | setpath([range(65536)|0]; [1])", "null"),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg("null | setpath([range(65537)|0]; [])", "null"),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(&*r2_msg(ts_bad, "null"), AsRef::<str>::as_ref(&too_deep));
        assert_eq!(&*r2_msg(ts_over, "null"), AsRef::<str>::as_ref(&too_deep));
        assert_eq!(
            &*r2_msg(
                &rt::text(&[&"(", &d6, &") as $x | 5 | setpath([\"a\"]; $x)"]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(&*r2_msg(wrap37, "null"), AsRef::<str>::as_ref(&too_deep));
        let p64_bad = rt::text(&[
            &p64,
            &" | setpath([range(65472)|0]; first(path(.[$x]))) | length",
        ]);
        let s64_bad = rt::text(&[
            &s64,
            &" | setpath([range(65472)|0]; first(path(.[$s]))) | length",
        ]);
        let o64_bad = rt::text(&[
            &o64,
            &" | setpath([range(65472)|0]; first(path(.[$x]))) | length",
        ]);
        assert_eq!(&*r2_msg(&p64_bad, "null"), AsRef::<str>::as_ref(&too_deep));
        assert_eq!(&*r2_msg(&s64_bad, "null"), AsRef::<str>::as_ref(&too_deep));
        assert_eq!(&*r2_msg(&o64_bad, "null"), AsRef::<str>::as_ref(&too_deep));
        let ds64_bad = rt::text(&[
            &ds64,
            &" | setpath([range(65471)|0]; first(path(.[$x : 1]))) | length",
        ]);
        let ds64_start = rt::text(&[
            &ds64,
            &" | setpath([range(65471)|0]; first(path(.[($x, 0) : 1]))) | length",
        ]);
        let ds64_end = rt::text(&[
            &ds64,
            &" | setpath([range(65471)|0]; first(path(.[1 : ($x, 0)]))) | length",
        ]);
        assert_eq!(&*r2_msg(&ds64_bad, "null"), AsRef::<str>::as_ref(&too_deep));
        assert_eq!(
            &*r2_msg(&ds64_start, "null"),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(&*r2_msg(&ds64_end, "null"), AsRef::<str>::as_ref(&too_deep));
        assert_eq!(
            &*r2_msg(
                &rt::text(&[
                    &"(",
                    &d5,
                    &") as $x | null | first(path(.[$x : 1])) | length"
                ]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg(
                &rt::text(&[&"(", &d6, &") as $x | [] | first(path(.[$x])) | length"]),
                "null"
            ),
            AsRef::<str>::as_ref(&too_deep)
        );
        assert_eq!(
            &*r2_msg("[1, 2] | .[0:1] += {a: 1}", "null"),
            "array ([1]) and object ({\"a\":1}) cannot be added"
        );
        assert!(
            r2_msg(
                &rt::text(&[&"(", &d6, &") as $x | {a: {}} | .a += $x"]),
                "null"
            )
            .contains("cannot be added")
        );
        assert!(
            r2_msg(&rt::text(&[&"null | setpath((", &d6, &"); 1)"]), "null")
                .contains("Cannot index null with array")
        );
        Ok(())
    });
}

#[test]
fn large_identity_update_and_setpath_folds_produce_exact_results() {
    rt::testing::check(|| {
        let arr_add = "reduce range(10000) as $i ([]; . += [$i]) | [first, last, length]";
        let fld_add =
            "reduce range(10000) as $i ({a: []}; .a += [$i]) | .a | [first, last, length]";
        let nested = "reduce range(10000) as $i ({a: {k: []}}; .a[\"k\"] += [$i]) | .a.k";
        let obj_add = "reduce range(10000) as $i ({}; . += {(\"k\" + ($i|tostring)): $i})";
        let obj_mul = "reduce range(10000) as $i ({}; . *= {(\"k\" + ($i|tostring)): $i})";
        let dot_upd = "reduce range(10000) as $i ([]; . |= . + [$i]) | [first, last, length]";
        let sp_grow = "reduce range(10000) as $i ([]; setpath([$i]; $i)) | [first, last, length]";
        let sp_in = "[range(10000)] | reduce range(length) as $i (.; setpath([$i]; 0))";
        let add_nil = "[range(10000)] | reduce range(1000) as $i (.; . += null)";
        let alt_ok = "{a: [range(10000)]} | reduce range(1000) as $i (.; .a //= [2]) | .a";
        check_eval(&[
            (
                rt::owned(&arr_add),
                Str::lit("null"),
                Str::lit("[0,9999,10000]"),
            ),
            (
                rt::owned(&fld_add),
                Str::lit("null"),
                Str::lit("[0,9999,10000]"),
            ),
            (
                rt::text(&[&nested, &" | [first, last, length]"]),
                Str::lit("null"),
                Str::lit("[0,9999,10000]"),
            ),
            (
                rt::text(&[&obj_add, &" | [.k0, .k9999, length]"]),
                Str::lit("null"),
                Str::lit("[0,9999,10000]"),
            ),
            (
                rt::text(&[&obj_mul, &" | [.k0, .k9999, length]"]),
                Str::lit("null"),
                Str::lit("[0,9999,10000]"),
            ),
            (
                rt::owned(&dot_upd),
                Str::lit("null"),
                Str::lit("[0,9999,10000]"),
            ),
            (
                rt::owned(&sp_grow),
                Str::lit("null"),
                Str::lit("[0,9999,10000]"),
            ),
            (
                rt::text(&[&sp_in, &" | [add, length]"]),
                Str::lit("null"),
                Str::lit("[0,10000]"),
            ),
            (
                rt::text(&[&add_nil, &" | [first, last, length]"]),
                Str::lit("null"),
                Str::lit("[0,9999,10000]"),
            ),
            (
                rt::text(&[&alt_ok, &" | [first, last, length]"]),
                Str::lit("null"),
                Str::lit("[0,9999,10000]"),
            ),
        ])?;
        // A trailing empty container at `limit` clamps to `limit` so `max_depth_ub` never exceeds
        // `MAX_TREE_DEPTH`.
        let mut deep_empty = list_of(Vec::new());
        for _ in 0..FAST_WALK_DEPTH {
            deep_empty = list_of(vec![deep_empty]);
        }
        let (checked, ub) = check_owned_depth_measured(deep_empty, FAST_WALK_DEPTH)?;
        drop_value_iter(checked);
        assert_eq!(ub, FAST_WALK_DEPTH);
        let clamp_q =
            "(null | setpath([range(65535)|0]; [])) as $x | [] | setpath([0]; $x) | length";
        let mut clamp_ast = parse_query(rt::owned(&clamp_q), Vec::new())?;
        let clamp_root = clamp_ast.root;
        let mut clamp_out = {
            let _layer_11 = TestHost::provide();

            eval(&mut clamp_ast, clamp_root, Value::Null)?
        };
        drain_buf_iter(&mut clamp_out);
        assert_eq!(clamp_ast.max_depth_ub, MAX_TREE_DEPTH);
        Ok(())
    });
}

pub struct DeepModuleMeta;
impl DeepModuleMeta {
    pub fn provide() -> rt::service::Provided {
        QUERY_HOST.provide_fixed(&(&Self as &dyn QueryHost))
    }
}
impl QueryHost for DeepModuleMeta {
    fn refill(
        &self,
        source: &Input,
        fd: &mut Option<i32>,
        data: &mut Bytes,
    ) -> Result<bool, Fault> {
        query_host::refill(source, fd, data)
    }
    fn release(&self, fd: &mut Option<i32>) {
        query_host::release(fd)
    }
    fn diagnostic(&self, tape: &mut Vec<Str>, text: &str) {
        query_host::diagnostic(tape, text)
    }
    fn now_ns(&self) -> i64 {
        query_host::now_ns()
    }
    fn zone_offset(&self, seconds: i64) -> Option<i64> {
        query_host::zone_offset(seconds)
    }
    fn zone_name(&self, offset: i64) -> Str {
        query_host::zone_name(offset)
    }
    fn no_color(&self) -> bool {
        query_host::no_color()
    }
    fn environment(&self) -> Value {
        query_host::environment()
    }
    fn program_name(&self) -> Str {
        query_host::program_name()
    }
    fn origin(&self) -> Str {
        query_host::origin()
    }
    fn directory(&self) -> Str {
        query_host::directory()
    }
    fn home(&self) -> Str {
        query_host::home()
    }
    fn module_file(&self, path: &OsPath) -> Option<ModuleFile> {
        // 62 nested arrays inside `{a: ...}` stays under MAX_QUERY_DEPTH (64), and `modulemeta`
        // wraps each import's options inside `{deps: [...]}` for a total depth of 65.
        let open = rt::text::repeat("[", 62);
        let close = rt::text::repeat("]", 62);
        let text = rt::text(&[&"import \"x\" as x {\"a\": ", &open, &"1", &close, &"};"]);
        Some(ModuleFile {
            path: path.clone(),
            text,
        })
    }
}

#[test]
fn modulemeta_tracks_depth_upper_bound_before_owned_setpath() {
    rt::testing::check(|| {
        let ok_q = "[] | setpath([range(65471)|0]; (\"deep\" | modulemeta)) | length";
        let bad_q = "[] | setpath([range(65472)|0]; (\"deep\" | modulemeta)) | length";
        let mut ok_ast = parse_query(rt::owned(&ok_q), Vec::new())?;
        let ok_root = ok_ast.root;
        let mut ok_out = {
            let _layer_13 = TestHost::provide();

            {
                let _layer_12 = DeepModuleMeta::provide();

                eval(&mut ok_ast, ok_root, Value::Null)?
            }
        };
        assert_eq!(ok_out.len() as u64, 1);
        assert_eq!(&*to_json_text(&ok_out[0]), "1");
        drain_buf_iter(&mut ok_out);
        let mut bad_ast = parse_query(rt::owned(&bad_q), Vec::new())?;
        let bad_root = bad_ast.root;
        let bad_msg: Str = {
            let _layer_16 = TestHost::provide();

            {
                let _layer_15 = DeepModuleMeta::provide();

                match 'try_14: {
                    let mut got = match eval(&mut bad_ast, bad_root, Value::Null) {
                        Ok(v) => v,
                        Err(e) => break 'try_14 Err(e),
                    };
                    drain_buf_iter(&mut got);
                    Ok(Str::new())
                } {
                    Ok(v) => v,
                    Err(Fault { msg, .. }) => msg,
                }
            }
        };
        assert_eq!(&*bad_msg, "Path too deep");
        Ok(())
    });
}

#[test]
fn path_safety_overlapping_inverted_and_mixed_slice_deletions_stay_exact() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter(
                "del(.[1:4], .[2:6], .[5:3], .[-2:], .[0])",
                "[0,1,2,3,4,5,6,7,8,9]",
                true
            )?,
            "[6,7]"
        );
        assert_eq!(
            &*run_filter("del(.[0:0], .[3:1], .[9:20])", "[10,20,30]", true)?,
            "[10,20,30]"
        );
        assert_eq!(&*run_filter("del(.[0:5], .[1:3])", "[]", true)?, "[]");
        // Distinct overlapping slices cover [1, 4000), leaving only element 0.
        let q = "[range(4000)] | delpaths([range(1; 2001) | [{start: ., end: 4000}]])";
        assert_eq!(&*run_filter(q, "null", true)?, "[0]");
        Ok(())
    });
}

#[test]
fn walk_checks_max_tree_depth_on_retained_pre_fault_root_outputs_without_leaking_error_payload() {
    rt::testing::check(|| {
        // In-bounds pre-fault root output and structured error(v) payload are both preserved.
        assert_eq!(
            &*run_filter("[try walk((., error({\"k\":1}))) catch .]", "5", true)?,
            "[5,{\"k\":1}]"
        );
        // Inject an oversized pre-fault root output directly (bypassing parse-time depth guards) to
        // verify both `walk_into` and `walk_owned_into` enforce `MAX_TREE_DEPTH` before re-raising.
        for &owned in [false, true].iter() {
            let mut ast = parse_query(
                Str::lit("\u{24}big, error({\"k\":1})"),
                vec![Var {
                    name: Str::lit("big"),
                    value: Value::Null,
                }],
            )?;
            let mut big: Value = Value::Null;
            for _ in 0..(MAX_TREE_DEPTH + 1) {
                big = list_of(vec![big]);
            }
            ast.vars[0].value = big;
            ast.max_depth_ub = MAX_TREE_DEPTH;
            let f = ast.root;
            let mut out = Vec::new();
            let msg: Str = {
                let _layer_20 = TestHost::provide();

                match 'try_19: {
                    if owned {
                        match walk_owned_into(&mut ast, f, Value::Null, &mut out) {
                            Ok(v) => v,
                            Err(e) => break 'try_19 Err(e),
                        };
                    } else {
                        match walk_into(&mut ast, f, &Value::Null, &mut out) {
                            Ok(v) => v,
                            Err(e) => break 'try_19 Err(e),
                        };
                    }
                    Ok(Str::new())
                } {
                    Ok(v) => v,
                    Err(Fault { msg, .. }) => msg,
                }
            };
            assert_eq!(&*msg, "Path too deep");
            assert_eq!(out.len() as u64, 0);
            assert_eq!(ast.error_values.len() as u64, 0);
        }
        Ok(())
    });
}

#[test]
fn paths_f_drains_f_on_the_root_document_without_emitting_the_empty_path() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_msg("paths(test(\"a\"))", "[\"aB\"]"),
            "array ([\"aB\"]) cannot be matched, as it is not a string"
        );
        assert_eq!(
            &*r2_msg("first(paths(true, error(\"boom\")))", "{\"a\":1}"),
            "boom"
        );
        assert_eq!(
            &*r2_msg("isempty(paths(true, error(\"boom\")))", "{\"a\":1}"),
            "boom"
        );
        assert_eq!(&*r2_msg("paths(error(\"boom\"))", "1"), "boom");
        assert_eq!(&*r2_msg("paths(error(\"boom\"))", "[]"), "boom");
        assert_eq!(&*r2_msg("paths(error(\"boom\"))", "{}"), "boom");
        assert_eq!(
            &*r2_msg(
                "first(paths(if type == \"object\" then true else error(\"child\") end))",
                "{\"a\":1}"
            ),
            "child"
        );
        // Draining more than u64::MAX root outputs must not overflow or fail as an array length.
        // A deep value produced by f on the root is dropped iteratively without overflowing.
        check_eval(&[
            (
                Str::lit("[paths(true)]"),
                Str::lit("[\"aB\"]"),
                Str::lit("[[0]]"),
            ),
            (Str::lit("[paths(true)]"), Str::lit("1"), Str::lit("[]")),
            (
                Str::lit("[paths(empty)]"),
                Str::lit("{\"a\":1}"),
                Str::lit("[]"),
            ),
            (
                Str::lit("[paths(true, true)]"),
                Str::lit("{\"a\":1}"),
                Str::lit("[[\"a\"],[\"a\"]]"),
            ),
            (
                Str::lit("[paths(false, true)]"),
                Str::lit("{\"a\":1}"),
                Str::lit("[[\"a\"]]"),
            ),
            (
                Str::lit("[limit(0; paths(error(\"boom\")))]"),
                Str::lit("{\"a\":1}"),
                Str::lit("[]"),
            ),
            (
                Str::lit("[paths(limit(1; true, error(\"boom\")))]"),
                Str::lit("[\"aB\"]"),
                Str::lit("[[0]]"),
            ),
            (
                Str::lit("[try paths(error(\"boom\")) catch .]"),
                Str::lit("{\"a\":1}"),
                Str::lit("[\"boom\"]"),
            ),
            (
                Str::lit("[try paths(error({\"k\":1})) catch .]"),
                Str::lit("{\"a\":1}"),
                Str::lit("[{\"k\":1}]"),
            ),
            (
                Str::lit("[label $x | paths(break $x)]"),
                Str::lit("{\"a\":1}"),
                Str::lit("[]"),
            ),
            (
                Str::lit("[paths(strings)]"),
                Str::lit("[\"aB\"]"),
                Str::lit("[[0]]"),
            ),
            (
                Str::lit("[paths(arrays)]"),
                Str::lit("[\"aB\"]"),
                Str::lit("[]"),
            ),
            (
                Str::lit("[paths]"),
                Str::lit("{\"a\":1,\"b\":[2]}"),
                Str::lit("[[\"a\"],[\"b\"],[\"b\",0]]"),
            ),
            (
                Str::lit("[leaf_paths]"),
                Str::lit("{\"a\":1,\"b\":[2]}"),
                Str::lit("[[\"a\"],[\"b\",0]]"),
            ),
            (
                Str::lit("[paths(range(20000) | range(999999999999999))]"),
                Str::lit("1"),
                Str::lit("[]"),
            ),
            (
                Str::lit("[paths(range(3000) | limit(9000000000000000; repeat(true)))]"),
                Str::lit("1"),
                Str::lit("[]"),
            ),
            (
                Str::lit("[paths(null | setpath([range(65536)|0]; 1))]"),
                Str::lit("1"),
                Str::lit("[]"),
            ),
        ])?;
        assert_eq!(
            &*r2_diag("[paths(debug | true)]", "{\"a\":1}")?,
            "[\"DEBUG:\",{\"a\":1}]\n[\"DEBUG:\",1]\n"
        );
        {
            let _layer_21 = rt::sys::MemFs::provide();
            let _layer_22 = TestHost::provide();

            let (rc, rout, rerr) = cli_text(
                "[\"aB\"]\n",
                &[Str::lit("-c"), Str::lit("paths(test(\"a\"))")],
            )?;
            assert_eq!(rc, 5);
            assert_eq!(&*rout, "");
            assert!(rerr.contains("array ([\"aB\"]) cannot be matched, as it is not a string"));
            Ok(())
        }
    });
}
