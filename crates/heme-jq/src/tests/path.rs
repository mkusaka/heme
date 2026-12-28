//! `apps/bjq/path_tests.blood`.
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
use crate::tests_read_origin::*;
#[allow(unused_imports)]
use crate::tests_stdlib::*;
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
