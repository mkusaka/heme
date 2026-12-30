//! `apps/bjq/execution_tests.blood`.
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

/// Run an explicit pull against a single already-read chunk. This uses
/// the command's input cursor; the test host won't refill it from stdin.
pub(crate) fn pull_results(
    filter: &str,
    input: &str,
    mode: JsonMode,
    seq: bool,
) -> Result<Str, Fault> {
    let mut ast = parse_query(rt::owned(&filter), Vec::new())?;
    let mut feed = input_feed(
        &Vec::new(),
        false,
        false,
        mode,
        seq,
        rt::json::MAX_VALUE_DEPTH,
    );
    rt::push_bytes(&mut feed.data, input.as_bytes());
    feed.started = true;
    feed.eof = true;
    ast.feeds.push_grown(feed);
    let root = ast.root;
    let rows = {
        let _layer_1 = TestHost::provide();

        eval(&mut ast, root, Value::Null)?
    };
    Ok(to_json_text(&list_of(rows)))
}

#[test]
fn assignment_reads_a_right_side_once_per_value_and_limit_stops_at_the_requested_input() {
    rt::testing::check(|| {
        let data = "1\n2\n3\n";
        assert_eq!(
            &*pull_results("(.a,.b)=input, input", data, JsonMode::Values, false)?,
            "[{\"a\":1,\"b\":1},2]"
        );
        assert_eq!(
            &*pull_results(".x=(input,input), input", data, JsonMode::Values, false)?,
            "[{\"x\":1},{\"x\":2},3]"
        );
        assert_eq!(
            &*pull_results("limit(2;inputs), input", data, JsonMode::Values, false)?,
            "[1,2,3]"
        );
        assert_eq!(
            &*pull_results("input+(10,20)", data, JsonMode::Values, false)?,
            "[11,22]"
        );
        assert_eq!(
            &*pull_results("{a:(1,2),b:input}", data, JsonMode::Values, false)?,
            "[{\"a\":1,\"b\":1},{\"a\":2,\"b\":2}]"
        );
        assert_eq!(
            &*pull_results(
                "select(input or false), input",
                "true\n1\n",
                JsonMode::Values,
                false
            )?,
            "[null,1]"
        );
        assert_eq!(
            &*pull_results(
                "select(input or false), input",
                "false\n1\n",
                JsonMode::Values,
                false
            )?,
            "[1]"
        );
        assert_eq!(
            &*pull_results(
                "select(input | not), input",
                "true\n1\n",
                JsonMode::Values,
                false
            )?,
            "[1]"
        );
        assert_eq!(
            &*pull_results(
                "select(input | not), input",
                "false\n1\n",
                JsonMode::Values,
                false
            )?,
            "[null,1]"
        );
        Ok(())
    });
}

#[test]
fn function_value_arguments_nest_left_to_right_while_bare_references_still_run_the_filter() {
    rt::testing::check(|| {
        let q = "def pairs($x;$y): [$x,$y]; pairs((input,input);(input,input))";
        let data = "1\n2\n3\n4\n5\n6\n";
        assert_eq!(
            &*pull_results(q, data, JsonMode::Values, false)?,
            "[[1,2],[1,3],[4,5],[4,6]]"
        );
        assert_eq!(
            &*run_filter("def g($x): [$x,[x]]; [g(1,2)]", "null", true)?,
            "[[1,[1,2]],[2,[1,2]]]"
        );
        assert_eq!(
            &*run_filter("def f($x): $x; first(f(1,error(\"late\")))", "null", true)?,
            "1"
        );
        assert_eq!(
            &*run_filter("def p($k): .[$k]; p(\"a\",\"b\") |= 1", "null", true)?,
            "{\"a\":1,\"b\":1}"
        );
        assert_eq!(
            &*run_filter("42 as $x | def f: $x; 17 as $x | f", "null", true)?,
            "42"
        );
        Ok(())
    });
}

#[test]
fn a_product_keeps_its_prefix_before_the_next_operand_fails() {
    rt::testing::check(|| {
        let (bytes, kind) = r2_doc_prefix("1+(2,3,error(\"late\"))", "null")?;
        assert!(matches!(kind, FaultKind::Runtime) && bytes == "3\n4\n");
        assert_eq!(
            &*run_filter("try (1+(1,2,error(\"late\"))) catch .", "null", true)?,
            "2\n3\n\"late\""
        );
        assert_eq!(&*run_filter("first(pow(2; repeat(3)))", "null", true)?, "8");
        assert_eq!(
            &*run_filter("first({x:repeat(1)})", "null", true)?,
            "{\"x\":1}"
        );
        assert_eq!(&*run_filter("{(.):empty}", "null", true)?, "");
        assert_eq!(
            &*r2_msg("{(.):1}", "null"),
            "Cannot use null (null) as object key"
        );
        assert_eq!(
            &*r2_diag("[first((1,2|debug)+(3,4|debug))]", "null")?,
            "[\"DEBUG:\",3]\n[\"DEBUG:\",1]\n"
        );
        Ok(())
    });
}

#[test]
fn range_bounds_count_sinks_and_combinations_preserve_jq_generator_order() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("[range(empty;error(\"unused\"))]", "null", true)?,
            "[]"
        );
        assert_eq!(&*run_filter("[range(1.00;3)]", "null", true)?, "[1.00,2]");
        assert_eq!(
            &*run_filter("[range(1000) | select(.%2==0)] | length", "null", true)?,
            "500"
        );
        assert_eq!(
            &*run_filter("[1,2]|[combinations((1,2))]|length", "null", true)?,
            "8"
        );
        assert_eq!(
            &*run_filter("[1,2]|first(combinations(512))|length", "null", true)?,
            "512"
        );
        assert!(matches!(
            fault_kind("[1]|combinations(infinite)", "null"),
            FaultKind::Runtime
        ));
        Ok(())
    });
}

#[test]
fn event_parsing_retains_duplicate_keys_empty_containers_and_the_close_path() {
    rt::testing::check(|| {
        let input = "{\"x\":[1,{},2],\"x\":0}\n";
        assert_eq!(
            &*pull_results("inputs", input, JsonMode::Events, false)?,
            "[[[\"x\",0],1],[[\"x\",1],{}],[[\"x\",2],2],[[\"x\",2]],[[\"x\"],0],[[\"x\"]]]"
        );
        assert_eq!(
            &*pull_results("inputs", "[1,]\n2\n", JsonMode::Errors, false)?,
            "[[[0],1],[\"Expected another array element at line 1, column 4\",[1]],[[],2]]"
        );
        assert_eq!(
            &*pull_results(
                "fromstream(inputs)",
                "[1,{\"x\":[]},2]",
                JsonMode::Events,
                false
            )?,
            "[[1,{\"x\":[]},2]]"
        );
        assert_eq!(
            &*pull_results("inputs", "prefix\u{1e}1\n\u{1e}2\n", JsonMode::Values, true)?,
            "[1,2]"
        );
        assert_eq!(
            &*pull_results(
                "try inputs catch .",
                "\u{1e}1\n\u{1e}{bad}\n",
                JsonMode::Values,
                true
            )?,
            "[1,\"Invalid numeric literal at line 2, column 6 (need RS to resync)\"]"
        );
        Ok(())
    });
}

#[test]
fn truncate_stream_evaluates_its_stream_argument_against_null_while_fromstream_keeps_the_input() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("truncate_stream([[0,\"a\"], .])", "1", true)?,
            "[[\"a\"],null]"
        );
        assert_eq!(
            &*run_filter("truncate_stream([[0,\"a\"], .])", "0", true)?,
            "[[0,\"a\"],null]"
        );
        assert_eq!(
            &*run_filter(
                "[truncate_stream([[0,\"a\"], .], [[0], .], [[0,\"a\"]])]",
                "1",
                true
            )?,
            "[[[\"a\"],null],[[\"a\"]]]"
        );
        assert_eq!(&*run_filter("[truncate_stream(empty)]", "1", true)?, "[]");
        assert_eq!(
            &*run_filter("[truncate_stream([[0], 99])]", "1", true)?,
            "[]"
        );
        assert_eq!(
            &*run_filter(
                ". as \u{24}n | truncate_stream([[0,\"a\"], [., \u{24}n]])",
                "1",
                true
            )?,
            "[[\"a\"],[null,1]]"
        );
        assert_eq!(
            &*run_filter("map(truncate_stream([[0,\"a\"], .]))", "[1,2]", true)?,
            "[[[\"a\"],null]]"
        );
        assert_eq!(&*run_filter("fromstream([[], .])", "42", true)?, "42");
        Ok(())
    });
}

#[test]
fn stable_order_folds_keep_the_spelling_of_the_selected_row_across_chunk_boundaries() {
    rt::testing::check(|| {
        let q = "group_by(.) | map({k:first,n:length,t:last})";
        assert_eq!(
            &*run_slurp_chunked(q, b"1.00\n1\n2\n2.0\n", 1)?,
            "[{\"k\":1.00,\"n\":2,\"t\":1},{\"k\":2,\"n\":2,\"t\":2.0}]\n"
        );
        let rows = "{\"id\":\"a\",\"k\":2}\n{\"id\":\"b\",\"k\":1}\n{\"id\":\"c\",\"k\":2}\n";
        assert_eq!(
            &*run_slurp_chunked("sort_by(.k)|last.id", rows.as_bytes(), 3)?,
            "\"c\"\n"
        );
        assert_eq!(
            &*run_slurp_chunked("unique_by(.k)|map(.id)", rows.as_bytes(), 5)?,
            "[\"b\",\"a\"]\n"
        );
        let (out, kind) =
            r2_slurp_prefix("group_by(.k) | map(length) | .[],error(\"tail\")", rows)?;
        assert!(matches!(kind, FaultKind::Runtime) && out == "1\n2\n");
        Ok(())
    });
}

#[test]
fn root_array_folds_validate_before_emitting_their_result() {
    rt::testing::check(|| {
        let _layer_2 = rt::sys::MemFs::provide();
        let _layer_3 = TestHost::provide();

        let (bad, out, msg) = cli_text("[1:2]", &[Str::lit("-ce"), Str::lit("length")])?;
        assert!(
            bad == 5
                && out == ""
                && msg == "jq: parse error: ':' not as part of an object at line 1, column 3\n"
        );
        let (status, bytes, err) = cli_text(
            "[1,2]\n",
            &[Str::lit("-ce"), Str::lit("length|(.,error(\"tail\"))")],
        )?;
        assert!(status == 5 && bytes == "2\n" && err == "jq: error (at <stdin>:1): tail\n");
        let (code, first, _) = cli_text(
            "",
            &[
                Str::lit("-n"),
                Str::lit("--arg"),
                Str::lit("x"),
                Str::lit("one"),
                Str::lit("--argjson"),
                Str::lit("x"),
                Str::lit("!"),
                Str::lit("$x"),
            ],
        )?;
        assert!(code == 0 && first == "\"one\"\n");
        let (negative, _, _) = cli_text("", &[Str::lit("-ne"), Str::lit("halt_error(-3)")])?;
        assert_eq!(negative, 3);
        Ok(())
    });
}

#[test]
fn conversion_diagnostics_distinguish_a_non_number_a_malformed_token_and_a_malformed_string() {
    rt::testing::check(|| {
        assert_eq!(
            &*r2_msg("tonumber", "\"false\""),
            "string (\"false\") cannot be parsed as a number"
        );
        assert_eq!(
            &*r2_msg("fromjson", "\"true\\u0000x\""),
            "Invalid literal at EOF at line 1, column 6 (while parsing 'true')"
        );
        assert_eq!(
            &*r2_msg("tonumber", "\"1\\u0000x\""),
            "string (\"1\\u0000x\") cannot be parsed as a number"
        );
        assert_eq!(&*run_filter("fromjson", "\"1\\u0000x\"", true)?, "1");
        assert_eq!(
            &*run_filter(
                "[indices(\"a\"), match(\"a\").offset]",
                "\"\u{1f49a}a\"",
                true
            )?,
            "[[1],1]"
        );
        assert_eq!(&*run_filter("delpaths([[0],[0,1]])", "[1,2]", true)?, "[2]");
        assert_eq!(&*run_filter("bsearch(1)", "[1,1,1,1]", true)?, "2");
        Ok(())
    });
}

#[test]
fn module_headers_and_optional_imports_share_the_lexical_scope_of_ordinary_definitions() {
    rt::testing::check(|| {
        let _layer_4 = TestHost::provide();

        let program = "module {version:\"1.0\"}; include \"absent\" {optional:true}; def plus($x): .+$x; plus(2)";
        let mut ast = command_program(
            rt::owned(&program),
            Vec::new(),
            Vec::new(),
            &None,
            DEFAULT_STACK_BYTES,
        )?;
        let root = ast.root;
        let answers = eval(&mut ast, root, num_value(3))?;
        assert!(answers.len() == 1 && to_json_text(&answers[0]) == "5");
        Ok(())
    });
}

#[test]
fn foreach_extract_streams_values_emitted_before_break() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter(
                "label $out | foreach range(1000000000) as $x (0; . + $x; if . > 10 then ., break $out else . end)",
                "null",
                true
            )?,
            "0\n1\n3\n6\n10\n15"
        );
        assert_eq!(
            &*run_filter(
                "[label $out | foreach range(1000000000) as $x (0; . + $x; if . > 10 then ., break $out else . end)]",
                "null",
                true
            )?,
            "[0,1,3,6,10,15]"
        );
        Ok(())
    });
}

#[test]
fn regex_compile_diagnostics_map_pkg_regex_refusals_to_jq_1_7_messages() {
    rt::testing::check(|| {
        assert_eq!(
            &*run_filter("try test(\"(?i\") catch .", "\"aaa\"", true)?,
            "\"Regex failure: end pattern in group\""
        );
        assert_eq!(
            &*run_filter("try test(\"(?\") catch .", "\"aaa\"", true)?,
            "\"Regex failure: end pattern in group\""
        );
        assert_eq!(
            &*run_filter("try test(\"[a\") catch .", "\"aaa\"", true)?,
            "\"Regex failure: premature end of char-class\""
        );
        assert_eq!(
            &*run_filter("try test(\"(a\") catch .", "\"aaa\"", true)?,
            "\"Regex failure: end pattern with unmatched parenthesis\""
        );
        assert_eq!(
            &*run_filter("try test(\"a)b\") catch .", "\"aaa\"", true)?,
            "\"Regex failure: unmatched close parenthesis\""
        );
        Ok(())
    });
}

pub struct StdioTestHost;
impl StdioTestHost {
    pub fn provide() -> rt::service::Provided {
        QUERY_HOST.provide_fixed(&(&Self as &dyn QueryHost))
    }
}
impl QueryHost for StdioTestHost {
    fn refill(
        &self,
        _source: &Input,
        _fd: &mut Option<i32>,
        data: &mut Bytes,
    ) -> Result<bool, Fault> {
        Ok(
            match 'try_5: {
                Ok((match rt::sys::stdio::read_in(data) {
                    Ok(v) => v,
                    Err(e) => break 'try_5 Err(e),
                }) == 0)
            } {
                Ok(v) => v,
                Err(IoError { kind, .. }) => return Err(io("<stdin>", &kind.message())),
            },
        )
    }
    fn release(&self, _fd: &mut Option<i32>) {}
    fn diagnostic(&self, _tape: &mut Vec<Str>, text: &str) {
        rt::sys::stdio::eprintln(&rt::text::trim_end(text));
    }
    fn now_ns(&self) -> i64 {
        0
    }
    fn zone_offset(&self, _seconds: i64) -> Option<i64> {
        Some(0)
    }
    fn zone_name(&self, _offset: i64) -> Str {
        Str::lit("UTC")
    }
    fn no_color(&self) -> bool {
        true
    }
    fn environment(&self) -> Value {
        ObjAccum::new().into_value()
    }
    fn program_name(&self) -> Str {
        Str::lit("hjq")
    }
    fn origin(&self) -> Str {
        Str::lit(".")
    }
    fn directory(&self) -> Str {
        Str::lit(".")
    }
    fn home(&self) -> Str {
        Str::lit(".")
    }
    fn module_file(&self, _path: &OsPath) -> Option<ModuleFile> {
        None
    }
}

pub(crate) fn cli_stdio_text(
    stdin: &str,
    words: &[Str],
) -> Result<(u8, Str, Str), rt::OneOf2<Fault, Malformed>> {
    {
        let _layer_6 = rt::sys::stdio::Capture::provide();
        let _layer_7 = StdioTestHost::provide();

        rt::sys::stdio::Capture::feed_text(stdin);
        let code: u8 = exec_words(words, DEFAULT_STACK_BYTES);
        Ok((
            code,
            rt::sys::stdio::Capture::stdout_text().map_err(rt::OneOf2::B)?,
            rt::sys::stdio::Capture::stderr_text().map_err(rt::OneOf2::B)?,
        ))
    }
}

#[test]
fn a_missing_file_literally_named_stdout_does_not_stop_the_next_input() {
    rt::testing::check(|| {
        let _layer_8 = rt::sys::MemFs::provide();
        let _layer_9 = rt::sys::stdio::Capture::provide();
        let _layer_10 = StdioTestHost::provide();

        let (code, out, err) = cli_stdio_text(
            "[42]\n",
            &[
                Str::lit("-c"),
                Str::lit("."),
                Str::lit("<stdout>"),
                Str::lit("-"),
            ],
        )?;
        assert!(code == 2 && out == "[42]\n");
        assert_eq!(
            &*err,
            "jq: error: Could not open file <stdout>: No such file or directory\n"
        );
        Ok(())
    });
}

#[test]
fn rfc_7464_seq_reports_truncated_containers_and_strings_interrupted_by_rs_across_all_reader_modes()
{
    rt::testing::check(|| {
        assert_eq!(
            &*pull_results(
                "[try input catch ., input]",
                "\u{1e}{\"bad\":\u{1e}[2,3]\n",
                JsonMode::Values,
                true
            )?,
            "[[\"Truncated value at line 1, column 9\",[2,3]]]"
        );
        assert_eq!(
            &*pull_results(
                "[try input catch ., input]",
                "\u{1e}\"unclosed\u{1e}[2,3]\n",
                JsonMode::Values,
                true
            )?,
            "[[\"Truncated value at line 1, column 11\",[2,3]]]"
        );
        assert_eq!(
            &*pull_results(
                "[inputs]",
                "\u{1e}\"unclosed\u{1e}1\n",
                JsonMode::Errors,
                true
            )?,
            "[[[\"Invalid numeric literal at line 1, column 11\",[]],[[],1]]]"
        );
        assert_eq!(
            &*pull_results(
                "[inputs]",
                "\u{1e}{\"bad\":\u{1e}1\n",
                JsonMode::Errors,
                true
            )?,
            "[[[\"Truncated value at line 1, column 9\",[\"bad\"]],[[],1]]]"
        );
        {
            let _layer_11 = rt::sys::MemFs::provide();
            let _layer_12 = rt::sys::stdio::Capture::provide();
            let _layer_13 = StdioTestHost::provide();

            let (rc1, out1, err1) = cli_stdio_text(
                "\u{1e}{\"bad\":\u{1e}[2,3]\n",
                &[
                    Str::lit("-cn"),
                    Str::lit("--seq"),
                    Str::lit("[try input catch ., input]"),
                ],
            )?;
            assert!(
                rc1 == 0
                    && out1 == "\u{1e}[\"Truncated value at line 1, column 9\",[2,3]]\n"
                    && err1 == ""
            );
            let (rc2, out2, err2) = cli_stdio_text(
                "\u{1e}\"unclosed\u{1e}[2,3]\n",
                &[
                    Str::lit("-cn"),
                    Str::lit("--seq"),
                    Str::lit("[try input catch ., input]"),
                ],
            )?;
            assert!(
                rc2 == 0
                    && out2 == "\u{1e}[\"Truncated value at line 1, column 11\",[2,3]]\n"
                    && err2 == ""
            );
            let (rc3, out3, err3) = cli_stdio_text(
                "\u{1e}\"unclosed\u{1e}1\n",
                &[
                    Str::lit("-cn"),
                    Str::lit("--stream-errors"),
                    Str::lit("--seq"),
                    Str::lit("[inputs]"),
                ],
            )?;
            assert!(
                rc3 == 0
                    && out3
                        == "\u{1e}[[\"Invalid numeric literal at line 1, column 11\",[]],[[],1]]\n"
                    && err3 == ""
            );
            let (rc4, out4, err4) = cli_stdio_text(
                "\u{1e}{\"bad\":\u{1e}[2,3]\n",
                &[Str::lit("-c"), Str::lit("--seq"), Str::lit(".")],
            )?;
            assert!(
                rc4 == 0
                    && out4 == "\u{1e}[2,3]\n"
                    && err4 == "jq: ignoring parse error: Truncated value at line 1, column 9\n"
            );
            Ok(())
        }
    });
}

#[test]
fn input_object_closes_at_the_slot_limit_and_preserves_first_key_position_and_last_value() {
    rt::testing::check(|| {
        let mut left = Str::new();
        let mut right = Str::new();
        for _ in 0u64..9998 {
            left.push_str("[");
            right.push_str("]");
        }
        let deep = rt::str_concat(
            &rt::str_concat(&left, "{\"b\":1,\"a\":0,\"\\u0062\":3}"),
            &right,
        );
        let want = rt::str_concat(
            &rt::str_concat(&rt::str_concat(&left, "{\"b\":3,\"a\":0}"), &right),
            "\n",
        );
        {
            let _layer_15 = rt::sys::MemFs::provide();
            let _layer_16 = rt::sys::stdio::Capture::provide();
            let _layer_17 = StdioTestHost::provide();

            let (rc, out, err) = cli_stdio_text(&deep, &[Str::lit("-cn"), Str::lit("input")])?;
            assert!(rc == 0 && out == want && err == "");
            // The overwritten value is also deep enough to need iterative teardown.
            let replaced = rt::str_concat(
                &rt::str_concat(
                    &rt::str_concat(&rt::str_concat("{\"a\":", &left), "1"),
                    &right,
                ),
                ",\"a\":2}",
            );
            let (status, text, diag) = cli_stdio_text(&replaced, &[Str::lit("-c"), Str::lit(".")])?;
            assert!(status == 0 && text == "{\"a\":2}\n" && diag == "");
            Ok(())
        }
    });
}

#[test]
fn slurping_an_input_at_the_parser_ceiling_adds_a_value_slot_only() {
    rt::testing::check(|| {
        let mut deep = Str::new();
        for _ in 0u64..10000 {
            deep.push_str("[");
        }
        deep.push_str("0");
        for _ in 0u64..10000 {
            deep.push_str("]");
        }
        {
            let _layer_20 = rt::sys::MemFs::provide();
            let _layer_21 = rt::sys::stdio::Capture::provide();
            let _layer_22 = StdioTestHost::provide();

            let (rc, out, err) =
                cli_stdio_text(&deep, &[Str::lit("-csn"), Str::lit("input | length")])?;
            assert!(rc == 0 && out == "1\n" && err == "");
            Ok(())
        }
    });
}

#[test]
fn container_comparisons_distinguish_jq_relations_from_stable_order_on_nan() {
    rt::testing::check(|| {
        let q = "[[nan] < [nan], [nan,2] < [nan,1], [nan] <= [nan], [nan] > [nan], [nan] >= [nan], {x:nan} < {x:nan}, [nan] == [nan]]";
        assert_eq!(
            &*run_filter(q, "null", true)?,
            "[true,true,true,false,false,true,false]"
        );
        assert_eq!(
            &*run_filter("reduce range(96) as $_ (nan; [.]) | . < .", "null", true)?,
            "true"
        );
        assert_eq!(
            &*run_filter("[min_by(nan),max_by(nan),sort_by(nan)]", "[1,2,3]", true)?,
            "[3,1,[1,2,3]]"
        );
        let rows = "1\n2\n3\n";
        assert_eq!(
            &*run_slurp_chunked("min_by([nan,.])", rows.as_bytes(), 2)?,
            "3\n"
        );
        assert_eq!(
            &*run_slurp_chunked("max_by(nan)", rows.as_bytes(), 2)?,
            "1\n"
        );
        assert_eq!(
            &*run_slurp_chunked("sort_by(nan) | first", rows.as_bytes(), 2)?,
            "1\n"
        );
        assert_eq!(
            &*run_slurp_chunked("sort_by(nan) | last", rows.as_bytes(), 2)?,
            "3\n"
        );
        Ok(())
    });
}

#[derive(Debug)]
pub(crate) struct ChunkStdinState {
    pub(crate) chunks: Vec<Vec<u8>>,
    pub(crate) index: u64,
}

pub trait ChunkStdinTape: Send + Sync {
    fn push(&self, bytes: &[u8]) {
        rt::service::undefined("ChunkStdinTape.push")
    }
    fn next(&self, into: &mut Bytes) -> u64 {
        rt::service::undefined("ChunkStdinTape.next")
    }
}
pub static CHUNK_STDIN_TAPE: rt::service::Service<dyn ChunkStdinTape> = rt::service::Service::new();
pub mod chunk_stdin_tape {
    use super::*;
    pub fn push(bytes: &[u8]) {
        match CHUNK_STDIN_TAPE.active() {
            Some(layer) => layer.push(bytes),
            None => CHUNK_STDIN_TAPE.required("ChunkStdinTape").push(bytes),
        }
    }
    pub fn next(into: &mut Bytes) -> u64 {
        match CHUNK_STDIN_TAPE.active() {
            Some(layer) => layer.next(into),
            None => CHUNK_STDIN_TAPE.required("ChunkStdinTape").next(into),
        }
    }
}

pub struct ChunkStdinTapeMem {
    state: std::sync::Arc<rt::sync::Mutex<ChunkStdinState>>,
}
impl ChunkStdinTapeMem {
    pub fn provide() -> rt::service::Provided {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(ChunkStdinState {
            chunks: Vec::new(),
            index: 0,
        }));
        let layer = std::sync::Arc::new(Self { state });
        CHUNK_STDIN_TAPE.provide(layer)
    }
}
impl ChunkStdinTape for ChunkStdinTapeMem {
    fn push(&self, bytes: &[u8]) {
        (|st: &mut ChunkStdinState| -> () {
            let mut copy: Vec<u8> = Vec::new();
            copy.extend_from_slice(bytes);
            st.chunks.push_grown(copy);
        })(&mut *self.state.lock());
    }
    fn next(&self, into: &mut Bytes) -> u64 {
        let mut got: Vec<u8> = Vec::new();
        (|st: &mut ChunkStdinState| {
            if st.index < st.chunks.len() as u64 {
                got = rt::clone_vec(&st.chunks[st.index as usize]);
                st.index += 1;
            }
        })(&mut *self.state.lock());
        let n = got.len() as u64;
        rt::push_bytes(into, &got);
        n
    }
}

pub struct ChunkStdinStdio;
impl ChunkStdinStdio {
    pub fn provide() -> rt::service::Provided {
        rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
    }
}
impl rt::sys::Stdio for ChunkStdinStdio {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        Ok(chunk_stdin_tape::next(into))
    }
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_out(bytes)
    }
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_err_bytes(bytes)
    }
    fn eprintln(&self, s: &str) {
        rt::sys::stdio::eprintln(s);
    }
    fn is_tty(&self, fd: i32) -> bool {
        rt::sys::stdio::is_tty(fd)
    }
}

pub struct ChunkStdinHost;
impl ChunkStdinHost {
    pub fn provide() -> rt::service::Provided {
        QUERY_HOST.provide_fixed(&(&Self as &dyn QueryHost))
    }
}
impl QueryHost for ChunkStdinHost {
    fn refill(
        &self,
        _source: &Input,
        _fd: &mut Option<i32>,
        data: &mut Bytes,
    ) -> Result<bool, Fault> {
        Ok(chunk_stdin_tape::next(data) == 0)
    }
    fn release(&self, _fd: &mut Option<i32>) {}
    fn diagnostic(&self, _tape: &mut Vec<Str>, text: &str) {
        rt::sys::stdio::eprintln(&rt::text::trim_end(text));
    }
    fn now_ns(&self) -> i64 {
        0
    }
    fn zone_offset(&self, _seconds: i64) -> Option<i64> {
        Some(0)
    }
    fn zone_name(&self, _offset: i64) -> Str {
        Str::lit("UTC")
    }
    fn no_color(&self) -> bool {
        true
    }
    fn environment(&self) -> Value {
        ObjAccum::new().into_value()
    }
    fn program_name(&self) -> Str {
        Str::lit("hjq")
    }
    fn origin(&self) -> Str {
        Str::lit(".")
    }
    fn directory(&self) -> Str {
        Str::lit(".")
    }
    fn home(&self) -> Str {
        Str::lit(".")
    }
    fn module_file(&self, _path: &OsPath) -> Option<ModuleFile> {
        None
    }
}

pub(crate) fn cli_chunked_stdin(
    chunks: &[Vec<u8>],
    words: &[Str],
) -> Result<(u8, Str, Str), rt::OneOf2<Fault, Malformed>> {
    {
        let _layer_26 = rt::sys::stdio::Capture::provide();
        let _layer_27 = ChunkStdinTapeMem::provide();

        {
            let _layer_24 = ChunkStdinStdio::provide();
            let _layer_25 = ChunkStdinHost::provide();

            for chunk in chunks.iter() {
                chunk_stdin_tape::push(chunk);
            }
            let code: u8 = exec_words(words, DEFAULT_STACK_BYTES);
            Ok((
                code,
                rt::sys::stdio::Capture::stdout_text().map_err(rt::OneOf2::B)?,
                rt::sys::stdio::Capture::stderr_text().map_err(rt::OneOf2::B)?,
            ))
        }
    }
}

#[test]
fn pulling_and_streaming_bom_gates_handle_split_bom_split_non_bom_and_short_eof() {
    rt::testing::check(|| {
        {
            let _layer_31 = rt::sys::MemFs::provide();
            let _layer_32 = rt::sys::stdio::Null::provide();
            let _layer_33 = TestHost::provide();

            // Split valid UTF-8 BOM across 1+rest, 2+rest, and 1+1+1+rest reads.
            let (c1, o1, e1) = cli_chunked_stdin(
                &[
                    vec![0xef],
                    vec![0xbb, 0xbf, b'{', b'"', b'a', b'"', b':', b'1', b'}'],
                ],
                &[Str::lit("-nc"), Str::lit("[inputs]")],
            )?;
            assert!(c1 == 0 && o1 == "[{\"a\":1}]\n" && e1 == "");
            let (c2, o2, e2) = cli_chunked_stdin(
                &[vec![0xef, 0xbb], vec![0xbf, b'1', b'\n']],
                &[Str::lit("-nc"), Str::lit("[inputs]")],
            )?;
            assert!(c2 == 0 && o2 == "[1]\n" && e2 == "");
            let (c3, o3, e3) = cli_chunked_stdin(
                &[vec![0xef], vec![0xbb], vec![0xbf], vec![b'2']],
                &[Str::lit("-nc"), Str::lit("[inputs]")],
            )?;
            assert!(c3 == 0 && o3 == "[2]\n" && e3 == "");
            // Same split BOM handling on --stream, --stream-errors, --seq, and cursor streaming.
            let (cs, os, es) = cli_chunked_stdin(
                &[
                    vec![0xef],
                    vec![0xbb],
                    vec![0xbf, b'{', b'"', b'a', b'"', b':', b'1', b'}'],
                ],
                &[Str::lit("-c"), Str::lit("--stream"), Str::lit(".")],
            )?;
            assert!(cs == 0 && os == "[[\"a\"],1]\n[[\"a\"]]\n" && es == "");
            let (ce, oe, ee) = cli_chunked_stdin(
                &[vec![0xef], vec![0xbb, 0xbf, b'1']],
                &[Str::lit("-c"), Str::lit("--stream-errors"), Str::lit(".")],
            )?;
            assert!(ce == 0 && oe == "[[],1]\n" && ee == "");
            let (cq, oq, eq) = cli_chunked_stdin(
                &[vec![0xef], vec![0xbb, 0xbf, 0x1e, b'1', b'\n']],
                &[Str::lit("-nc"), Str::lit("--seq"), Str::lit("[inputs]")],
            )?;
            assert!(cq == 0 && oq == "\u{1e}[1]\n" && eq == "");
            let (cd, od, ed) = cli_chunked_stdin(
                &[vec![0xef], vec![0xbb], vec![0xbf, b'9']],
                &[Str::lit("-c"), Str::lit(".")],
            )?;
            assert!(cd == 0 && od == "9\n" && ed == "");
            // Raw input (-R) keeps the split BOM verbatim.
            let (cr, oraw, er) = cli_chunked_stdin(
                &[vec![0xef], vec![0xbb, 0xbf, b'a']],
                &[Str::lit("-nc"), Str::lit("-R"), Str::lit("[inputs]")],
            )?;
            assert!(cr == 0 && oraw == "[\"\u{feff}a\"]\n" && er == "");
            // Bare BOM prefixes ending at EOF are empty documents (matching jq and stream.blood).
            let (e1c, e1o, e1e) =
                cli_chunked_stdin(&[vec![0xef]], &[Str::lit("-nc"), Str::lit("[inputs]")])?;
            assert!(e1c == 0 && e1o == "[]\n" && e1e == "");
            let (e2c, e2o, e2e) = cli_chunked_stdin(
                &[vec![0xef, 0xbb]],
                &[Str::lit("-nc"), Str::lit("[inputs]")],
            )?;
            assert!(e2c == 0 && e2o == "[]\n" && e2e == "");
            let (e3c, e3o, e3e) = cli_chunked_stdin(
                &[vec![0xef], vec![0xbb]],
                &[Str::lit("-nc"), Str::lit("[inputs]")],
            )?;
            assert!(e3c == 0 && e3o == "[]\n" && e3e == "");
            let (e4c, e4o, e4e) = cli_chunked_stdin(
                &[vec![0xef], vec![0xbb], vec![0xbf]],
                &[Str::lit("-nc"), Str::lit("[inputs]")],
            )?;
            assert!(e4c == 0 && e4o == "[]\n" && e4e == "");
            // Broken BOM prefixes fail with Malformed BOM (whether split or single-chunk) and stay sticky.
            let (b1c, b1o, b1e) = cli_chunked_stdin(
                &[vec![0xef], vec![0x00]],
                &[Str::lit("-nc"), Str::lit("[inputs]")],
            )?;
            assert!(b1c == 5 && b1o == "" && b1e.contains("Malformed BOM"));
            let (b2c, b2o, b2e) = cli_chunked_stdin(
                &[vec![0xef, 0xbb], vec![0x00]],
                &[Str::lit("-nc"), Str::lit("[inputs]")],
            )?;
            assert!(b2c == 5 && b2o == "" && b2e.contains("Malformed BOM"));
            let (b3c, b3o, b3e) = cli_chunked_stdin(
                &[vec![0xef], vec![0xbb], vec![b'{', b'}']],
                &[Str::lit("-nc"), Str::lit("[inputs]")],
            )?;
            assert!(b3c == 5 && b3o == "" && b3e.contains("Malformed BOM"));
            let (b4c, b4o, b4e) = cli_chunked_stdin(
                &[vec![0xef, 0x00]],
                &[Str::lit("-nc"), Str::lit("[inputs]")],
            )?;
            assert!(b4c == 5 && b4o == "" && b4e.contains("Malformed BOM"));
            let (b5c, b5o, b5e) = cli_chunked_stdin(
                &[vec![0xef, 0x00, b'\n', b'1', b'\n']],
                &[
                    Str::lit("-nc"),
                    Str::lit("[try input catch ., try input catch .]"),
                ],
            )?;
            assert!(b5c == 0 && b5o == "[\"Malformed BOM\",\"Malformed BOM\"]\n" && b5e == "");
            // Line accounting on BOM failure matches jq (1 when newline-terminated, 0 without newline).
            let (l1c, l1o, l1e) = cli_chunked_stdin(
                &[vec![0xef, 0x00, b'\n']],
                &[
                    Str::lit("-nc"),
                    Str::lit("[try input catch input_line_number]"),
                ],
            )?;
            assert!(l1c == 0 && l1o == "[1]\n" && l1e == "");
            let (l2c, l2o, l2e) = cli_chunked_stdin(
                &[vec![0xef], vec![0x00, b'\n']],
                &[
                    Str::lit("-nc"),
                    Str::lit("[try input catch input_line_number]"),
                ],
            )?;
            assert!(l2c == 0 && l2o == "[1]\n" && l2e == "");
            let (l3c, l3o, l3e) = cli_chunked_stdin(
                &[vec![0xef, b'\n']],
                &[
                    Str::lit("-nc"),
                    Str::lit("[try input catch input_line_number]"),
                ],
            )?;
            assert!(l3c == 0 && l3o == "[1]\n" && l3e == "");
            let (l4c, l4o, l4e) = cli_chunked_stdin(
                &[vec![0xef, 0x00]],
                &[
                    Str::lit("-nc"),
                    Str::lit("[try input catch [., input_line_number]]"),
                ],
            )?;
            assert!(l4c == 0 && l4o == "[[\"Malformed BOM\",0]]\n" && l4e == "");
            let (l5c, l5o, l5e) = cli_chunked_stdin(
                &[vec![0xef, 0x00, b'\n', b'1', b'\n']],
                &[
                    Str::lit("-nc"),
                    Str::lit(
                        "[try input catch [., input_line_number], try input catch [., input_line_number]]",
                    ),
                ],
            )?;
            assert!(
                l5c == 0 && l5o == "[[\"Malformed BOM\",1],[\"Malformed BOM\",1]]\n" && l5e == ""
            );
            // A non-BOM leading byte (not 0xEF) is passed to the JSON parser, not called Malformed BOM.
            let (nb_c, nb_o, nb_e) = cli_chunked_stdin(
                &[vec![0xee, 0x00]],
                &[Str::lit("-nc"), Str::lit("[inputs]")],
            )?;
            assert!(nb_c == 5 && nb_o == "" && !nb_e.contains("Malformed BOM"));
            // --seq strips leading UTF-8 BOM prefix bytes without advancing column while keeping SeekRecord resync at 0x1e.
            let seq_resync: Vec<Vec<Vec<u8>>> = vec![
                vec![vec![0xef, 0x00, 0x1e, b'1', b'\n']],
                vec![vec![0xef], vec![0x00, 0x1e, b'1', b'\n']],
                vec![vec![0xef, 0x00], vec![0x1e, b'1', b'\n']],
                vec![vec![0xef, 0xbb, 0x00, 0x1e, b'1', b'\n']],
                vec![vec![0xef], vec![0xbb], vec![0x00, 0x1e, b'1', b'\n']],
                vec![vec![0xef, 0xbb, 0x1e, b'1', b'\n']],
                vec![vec![0xef], vec![0xbb, 0x1e, b'1', b'\n']],
                vec![vec![0xef, 0xbb, 0xbf, 0x1e, b'1', b'\n']],
                vec![vec![0xef], vec![0xbb, 0xbf, 0x1e, b'1', b'\n']],
            ];
            for case in seq_resync.iter() {
                let (rc, out, err) =
                    cli_chunked_stdin(case, &[Str::lit("-c"), Str::lit("--seq"), Str::lit(".")])?;
                assert!(rc == 0 && out == "\u{1e}1\n" && err == "");
                let (ic, io, ie) = cli_chunked_stdin(
                    case,
                    &[
                        Str::lit("-nc"),
                        Str::lit("--seq"),
                        Str::lit("[try input catch ., input]"),
                    ],
                )?;
                assert!(ic == 5 && io == "" && ie.contains("break"));
            }
            let (s2c, s2o, s2e) = cli_chunked_stdin(
                &[vec![0xef, 0x00, 0x1e, b'1', b'\n', 0x1e, b'2', b'\n']],
                &[
                    Str::lit("-nc"),
                    Str::lit("--seq"),
                    Str::lit("[try input catch ., input]"),
                ],
            )?;
            assert!(s2c == 0 && s2o == "\u{1e}[1,2]\n" && s2e == "");
            // Bare BOM prefixes at EOF under --seq are unfinished abandoned text, not empty documents.
            let seq_eof: Vec<Vec<Vec<u8>>> = vec![
                vec![vec![0xef]],
                vec![vec![0xef, 0xbb]],
                vec![vec![0xef], vec![0xbb]],
                vec![vec![0xef, 0xbb, 0xbf]],
            ];
            for case in seq_eof.iter() {
                let (rc, out, err) = cli_chunked_stdin(
                    case,
                    &[Str::lit("-nc"), Str::lit("--seq"), Str::lit("[inputs]")],
                )?;
                assert!(
                    rc == 5
                        && out == ""
                        && err.contains("Unfinished abandoned text at EOF at line 1, column 0")
                );
            }
            // Leading UTF-8 BOM (single or split) must not shift line-1 --seq error columns (column 3, not 6).
            let seq_col3: Vec<Vec<Vec<u8>>> = vec![
                vec![vec![0xef, 0xbb, 0xbf, 0x1e, b'[', b'}', b'\n']],
                vec![vec![0xef], vec![0xbb, 0xbf, 0x1e, b'[', b'}', b'\n']],
                vec![
                    vec![0xef],
                    vec![0xbb],
                    vec![0xbf],
                    vec![0x1e, b'[', b'}', b'\n'],
                ],
                vec![vec![0xef, 0xbb, 0x1e, b'[', b'}', b'\n']],
                vec![vec![0xef], vec![0xbb, 0x1e, b'[', b'}', b'\n']],
                vec![vec![0xef, 0x1e, b'[', b'}', b'\n']],
            ];
            for case in seq_col3.iter() {
                let (rc, out, err) =
                    cli_chunked_stdin(case, &[Str::lit("-c"), Str::lit("--seq"), Str::lit(".")])?;
                assert!(
                    rc == 0 && out == "" && err.contains("at line 1, column 3 (need RS to resync)")
                );
                let (tc, to, te) = cli_chunked_stdin(
                    case,
                    &[
                        Str::lit("-nc"),
                        Str::lit("--seq"),
                        Str::lit("[try input catch .]"),
                    ],
                )?;
                assert!(
                    tc == 0 && te == "" && to.contains("at line 1, column 3 (need RS to resync)")
                );
                let (sc, so, se) = cli_chunked_stdin(
                    case,
                    &[
                        Str::lit("-c"),
                        Str::lit("--seq"),
                        Str::lit("--stream-errors"),
                        Str::lit("."),
                    ],
                )?;
                assert!(
                    sc == 0 && se == "" && so.contains("at line 1, column 3 (need RS to resync)")
                );
            }
            // Empty --seq input stays unaffected (no spurious abandoned-text error).
            let (ec, eo, ee) = cli_chunked_stdin(
                &[Vec::new()],
                &[Str::lit("-nc"), Str::lit("--seq"), Str::lit("[inputs]")],
            )?;
            assert!(ec == 0 && eo == "\u{1e}[]\n" && ee == "");
            // Non-BOM byte after stripped BOM prefix still counts toward column (a -> col 4).
            let (ac, ao, ae) = cli_chunked_stdin(
                &[vec![0xef], vec![0xbb, 0xbf, b'a', 0x1e, b'[', b'}', b'\n']],
                &[Str::lit("-c"), Str::lit("--seq"), Str::lit(".")],
            )?;
            assert!(ac == 0 && ao == "" && ae.contains("at line 1, column 4 (need RS to resync)"));
        }
        // BOM state resets between input files on the pulling path.
        {
            let _layer_34 = rt::sys::SystemEnv::provide();
            let _layer_35 = rt::sys::SystemFs::provide();
            let _layer_36 = rt::sys::stdio::Capture::provide();

            let td = rt::TempDir::with_prefix("bjq-pull-bom")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let dir = rt::TempDir::path(td);
            let f1 = rt::text(&[&dir, &"/short.json"]);
            let f2 = rt::text(&[&dir, &"/bom.json"]);
            rt::sys::fs::write(&f1, &vec![0xef])?;
            rt::sys::fs::write(&f2, &vec![0xef, 0xbb, 0xbf, b'3', b'\n'])?;
            let rc = exec_words_sandboxed(
                &[Str::lit("-nc"), Str::lit("[inputs]"), f1, f2],
                DEFAULT_STACK_BYTES,
            );
            assert!(
                rc == 0
                    && rt::sys::stdio::Capture::stdout_text()? == "[3]\n"
                    && rt::sys::stdio::Capture::stderr_text()? == ""
            );
            Ok(())
        }
    });
}

#[test]
fn top_level_bare_scalar_followed_by_invalid_punctuation_does_not_emit_a_bogus_event_in_stream_or_input_mode()
 {
    rt::testing::check(|| {
        {
            let _layer_38 = rt::sys::MemFs::provide();
            let _layer_39 = rt::sys::stdio::Capture::provide();
            let _layer_40 = StdioTestHost::provide();

            for &bad in ["1:2", "1]", "1}", "1,", "0:1", "true:1", "false:", "null]"].iter() {
                let (rc, out, err) =
                    cli_stdio_text(bad, &[Str::lit("--stream"), Str::lit("-c"), Str::lit(".")])?;
                assert!(rc == 5 && out == "" && !err.is_empty());
                let (rc_se, out_se, _) = cli_stdio_text(
                    bad,
                    &[Str::lit("--stream-errors"), Str::lit("-c"), Str::lit(".")],
                )?;
                assert!(rc_se == 0 && !out_se.is_empty() && !out_se.starts_with("[[],"));
                // Pulling `input` exercises `read_json` in Values mode (unlike top-level `.`).
                let (rc_in, out_in, err_in) =
                    cli_stdio_text(bad, &[Str::lit("-nc"), Str::lit("input")])?;
                assert!(rc_in == 5 && out_in == "" && !err_in.is_empty());
            }
            let (rc_exact, out_exact, _) = cli_stdio_text(
                "1:2",
                &[Str::lit("--stream-errors"), Str::lit("-c"), Str::lit(".")],
            )?;
            assert!(
                rc_exact == 0
                    && out_exact == "[\"':' not as part of an object at line 1, column 2\",[]]\n"
            );
            // Valid adjacent top-level values still stream cleanly.
            let (rc_ok, out_ok, _) = cli_stdio_text(
                "1[2]",
                &[Str::lit("--stream"), Str::lit("-c"), Str::lit(".")],
            )?;
            assert!(rc_ok == 0 && out_ok == "[[],1]\n[[0],2]\n[[0]]\n");
            Ok(())
        }
    });
}

pub(crate) fn slice_chunk(bytes: &[u8], start: u64, end: u64) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&bytes[start as usize..end as usize]);
    out
}

#[test]
fn stream_input_filename_and_line_stay_consistent_across_chunk_splits() {
    rt::testing::check(|| {
        {
            let _layer_44 = rt::sys::MemFs::provide();
            let _layer_45 = rt::sys::stdio::Null::provide();
            let _layer_46 = TestHost::provide();

            let want: Str = Str::lit("\"<stdin>\"\n\"<stdin>\"\n\"<stdin>\"\n\"<stdin>\"\n");
            for &src in ["[[1],2]", "[[1],2]\n", "[1][2]"].iter() {
                let raw: Vec<u8> = src.as_bytes().to_vec();
                let bytes = &raw[..];
                let single: Vec<Vec<u8>> = vec![slice_chunk(bytes, 0, bytes.len() as u64)];
                let (base_rc, base_out, base_err) = cli_chunked_stdin(
                    &single,
                    &[
                        Str::lit("-c"),
                        Str::lit("--stream"),
                        Str::lit("input_filename"),
                    ],
                )?;
                assert!(base_rc == 0 && base_out == want && base_err == "");
                for cut in 1u64..bytes.len() as u64 {
                    let split: Vec<Vec<u8>> = vec![
                        slice_chunk(bytes, 0, cut),
                        slice_chunk(bytes, cut, bytes.len() as u64),
                    ];
                    let (rc, out, err) = cli_chunked_stdin(
                        &split,
                        &[
                            Str::lit("-c"),
                            Str::lit("--stream"),
                            Str::lit("input_filename"),
                        ],
                    )?;
                    assert!(rc == base_rc && out == base_out && err == base_err);
                }
                let mut by_byte: Vec<Vec<u8>> = Vec::with_capacity(bytes.len());
                for i in 0u64..bytes.len() as u64 {
                    by_byte.push_grown(slice_chunk(bytes, i, i + 1));
                }
                let (b_rc, b_out, b_err) = cli_chunked_stdin(
                    &by_byte,
                    &[
                        Str::lit("-c"),
                        Str::lit("--stream"),
                        Str::lit("input_filename"),
                    ],
                )?;
                assert!(b_rc == base_rc && b_out == base_out && b_err == base_err);
            }
            // Queued close markers at a chunk boundary also keep the active line number.
            let nested_single: Vec<Vec<u8>> = vec!["[\n[1],2]".as_bytes().to_vec()];
            let nested_split: Vec<Vec<u8>> =
                vec!["[\n[1]".as_bytes().to_vec(), ",2]".as_bytes().to_vec()];
            let (lc1, lo1, le1) = cli_chunked_stdin(
                &nested_single,
                &[
                    Str::lit("-c"),
                    Str::lit("--stream"),
                    Str::lit("[input_filename, input_line_number, .]"),
                ],
            )?;
            let (lc2, lo2, le2) = cli_chunked_stdin(
                &nested_split,
                &[
                    Str::lit("-c"),
                    Str::lit("--stream"),
                    Str::lit("[input_filename, input_line_number, .]"),
                ],
            )?;
            assert!(lc1 == 0 && le1 == "");
            assert_eq!(
                &*lo1,
                "[\"<stdin>\",1,[[0,0],1]]\n[\"<stdin>\",1,[[0,0]]]\n[\"<stdin>\",1,[[1],2]]\n[\"<stdin>\",1,[[1]]]\n"
            );
            assert!(lc2 == lc1 && lo2 == lo1 && le2 == le1);
            assert_eq!(
                &*pull_results(
                    "inputs | [input_line_number, .]",
                    "[1,\n2]",
                    JsonMode::Events,
                    false
                )?,
                "[[1,[[0],1]],[1,[[1],2]],[1,[[1]]]]"
            );
            Ok(())
        }
    });
}

#[test]
fn stream_errors_advances_input_line_number_past_skipped_rejected_lines() {
    rt::testing::check(|| {
        let q = "[input_line_number,.]";
        let err1 = "[\"Invalid numeric literal at line 1, column 6\",[null]]";
        let err2 = "[\"Invalid numeric literal at line 1, column 11\",[null]]";
        let ok = "[[\"ok\"],1]";
        let ok_end = "[[\"ok\"]]";
        {
            let _layer_47 = rt::sys::SystemEnv::provide();
            let _layer_48 = rt::sys::SystemFs::provide();

            let want_one = rt::text(&[&"[1,", &err1, &"]\n[2,", &ok, &"]\n[2,", &ok_end, &"]\n"]);
            expect_sandbox_ok(
                "{oops}\n{\"ok\":1}\n",
                &[Str::lit("-c"), Str::lit("--stream-errors"), rt::owned(&q)],
                &want_one,
            )?;
            expect_sandbox_ok(
                "{oops}\n{\"ok\":1}\n",
                &[
                    Str::lit("-cs"),
                    Str::lit("--stream-errors"),
                    Str::lit("input_line_number"),
                ],
                "2\n",
            )?;
            expect_sandbox_ok(
                "{oops}\n",
                &[
                    Str::lit("-cs"),
                    Str::lit("--stream-errors"),
                    Str::lit("input_line_number"),
                ],
                "1\n",
            )?;
            // Multiple rejected lines and CRLF keep parser error coordinates unadvanced (jq 1.8.2).
            let want_two = rt::text(&[
                &"[1,", &err1, &"]\n[2,", &err2, &"]\n[3,", &ok, &"]\n[3,", &ok_end, &"]\n",
            ]);
            expect_sandbox_ok(
                "{oops}\n{bad}\n{\"ok\":1}\n",
                &[Str::lit("-c"), Str::lit("--stream-errors"), rt::owned(&q)],
                &want_two,
            )?;
            expect_sandbox_ok(
                "{oops}\r\n{bad}\r\n{\"ok\":1}\r\n",
                &[Str::lit("-c"), Str::lit("--stream-errors"), rt::owned(&q)],
                &want_two,
            )?;
            // Trailing lines without a newline keep the previous terminated-line count.
            let want_tail_bad = "[1,[[\"a\"],1]]\n[1,[[\"a\"]]]\n[1,[\"Invalid numeric literal at line 2, column 6\",[null]]]\n";
            expect_sandbox_ok(
                "{\"a\":1}\n{oops}",
                &[Str::lit("-c"), Str::lit("--stream-errors"), rt::owned(&q)],
                want_tail_bad,
            )?;
            let want_tail_ok =
                rt::text(&[&"[1,", &err1, &"]\n[1,", &ok, &"]\n[1,", &ok_end, &"]\n"]);
            expect_sandbox_ok(
                "{oops}\n{\"ok\":1}",
                &[Str::lit("-c"), Str::lit("--stream-errors"), rt::owned(&q)],
                &want_tail_ok,
            )?;
            // A bare token rejected on '\n' already advanced reader.line and must not double-count.
            let want_bare = rt::text(&[
                &"[1,[\"Invalid numeric literal at line 2, column 0\",[]]]\n[2,",
                &ok,
                &"]\n[2,",
                &ok_end,
                &"]\n",
            ]);
            expect_sandbox_ok(
                "oops\n{\"ok\":1}\n",
                &[Str::lit("-c"), Str::lit("--stream-errors"), rt::owned(&q)],
                &want_bare,
            )?;
            // Explicit `input` recovery shares SkipLine.
            let in_q = "[try input catch [input_line_number, .], [input_line_number, input, input_line_number]]";
            let want_in =
                "[[1,\"Invalid numeric literal at line 1, column 6\"],[1,{\"ok\":1},2]]\n";
            expect_sandbox_ok(
                "{oops}\n{\"ok\":1}\n",
                &[Str::lit("-nc"), rt::owned(&in_q)],
                want_in,
            )?;
            // Skipped-line count resets on the next input file.
            let td = rt::TempDir::with_prefix("bjq-stream-err-lines")?;
            let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
            let td = &mut *td_scope;
            let dir = rt::TempDir::path(td);
            let f1 = rt::text(&[&dir, &"/a.json"]);
            let f2 = rt::text(&[&dir, &"/b.json"]);
            let f1_json = to_json_text(&Value::Str(f1.clone()));
            let f2_json = to_json_text(&Value::Str(f2.clone()));
            rt::sys::fs::write(&f1, &b"{oops}\n{\"ok\":1}\n".to_vec())?;
            rt::sys::fs::write(&f2, &b"{\"b\":2}\n{bad}\n{\"c\":3}\n".to_vec())?;
            let want_files = rt::text(&[
                &"[", &f1_json, &",1]\n[", &f1_json, &",2]\n[", &f1_json, &",2]\n[", &f2_json,
                &",1]\n[", &f2_json, &",1]\n[", &f2_json, &",2]\n[", &f2_json, &",3]\n[", &f2_json,
                &",3]\n",
            ]);
            expect_sandbox_ok(
                "",
                &[
                    Str::lit("-c"),
                    Str::lit("--stream-errors"),
                    Str::lit("[input_filename,input_line_number]"),
                    f1,
                    f2,
                ],
                &want_files,
            )?;
            Ok(())
        }
    });
}

#[test]
fn streaming_output_reformats_decimal_literals_with_exponents_and_tiny_fractions() {
    rt::testing::check(|| {
        let input = "1e-7\n1.10e2\n0.0000001\n-0.0000000\n1e309\n1e-1000000000\n1.23456789012345678901234567890e20\n";
        let want =
            "1E-7\n110\n1E-7\n-0E-7\n1E+309\n1E-1000000000\n123456789012345678901.234567890\n";
        {
            let _layer_49 = rt::sys::MemFs::provide();
            let _layer_50 = rt::sys::stdio::Capture::provide();
            let _layer_51 = StdioTestHost::provide();

            let (rc, out, err) = cli_stdio_text(input, &[Str::lit("-c"), Str::lit(".")])?;
            assert!(rc == 0 && out == *want && err == "");
            let (prc, pout, perr) = cli_stdio_text(input, &[Str::lit(".")])?;
            assert!(prc == 0 && pout == *want && perr == "");
            Ok(())
        }
    });
}

#[test]
fn values_made_before_a_fault_reach_the_output_in_every_generator_position() {
    rt::testing::check(|| {
        check_eval(&[
            (
                Str::lit("[(1, 2, error(\"x\"))?]"),
                Str::lit("null"),
                Str::lit("[1,2]"),
            ),
            (
                Str::lit("[try (1, 2, error(\"x\")) catch .]"),
                Str::lit("null"),
                Str::lit("[1,2,\"x\"]"),
            ),
            (
                Str::lit("[try .[(1, 2, error(\"x\")):] catch .]"),
                Str::lit("[1,2,3,4]"),
                Str::lit("[[2,3,4],[3,4],\"x\"]"),
            ),
            (
                Str::lit("[try .[(0, 1):(2, error(\"x\"))] catch .]"),
                Str::lit("[1,2,3,4]"),
                Str::lit("[[1,2],\"x\"]"),
            ),
            (
                Str::lit("[try .[:(1, error(\"x\"))][0] catch .]"),
                Str::lit("[1,2,3,4]"),
                Str::lit("[1,\"x\"]"),
            ),
            (
                Str::lit(". as $d | [try $d[(0, 1, error(\"x\"))] catch .]"),
                Str::lit("[1,2,3,4]"),
                Str::lit("[1,2,\"x\"]"),
            ),
            (
                Str::lit("[try (. as {(\"a\", \"b\", error(\"x\")): $v} | $v) catch .]"),
                Str::lit("{\"a\":1,\"b\":2}"),
                Str::lit("[1,2,\"x\"]"),
            ),
            (
                Str::lit(
                    "[try (. as {(\"a\", \"b\"): $v, (\"a\", error(\"x\")): $w} | [$v, $w]) catch .]",
                ),
                Str::lit("{\"a\":1,\"b\":2}"),
                Str::lit("[[1,1],\"x\"]"),
            ),
            (
                Str::lit(
                    "[try ([{a:1,b:2},{c:3}] as [{(\"a\",\"b\"):$x},{(\"c\",error(\"x\")):$y}] | $x) catch .]",
                ),
                Str::lit("null"),
                Str::lit("[1,2,\"x\"]"),
            ),
            (
                Str::lit(
                    "[try ([{a:1,b:2},{c:3}] as [{(\"a\",\"b\"):$x},{(\"c\",error(\"x\")):$y}] | [$x,$y]) catch .]",
                ),
                Str::lit("null"),
                Str::lit("[[1,3],[2,3],\"x\"]"),
            ),
            (
                Str::lit(
                    "[[{a:1,b:2},{c:3,d:4}] as [{(\"a\",\"b\"):$x},{(\"c\",\"d\"):$y}] | [$x,$y]]",
                ),
                Str::lit("null"),
                Str::lit("[[1,3],[2,3],[1,4],[2,4]]"),
            ),
            (
                Str::lit("[try ([42,{c:3}] as [{a:$x},{(error(\"x\")):$y}] | [$x,$y]) catch .]"),
                Str::lit("null"),
                Str::lit("[\"x\"]"),
            ),
            (
                Str::lit("[1,2] as [$x,$x] | $x"),
                Str::lit("null"),
                Str::lit("2"),
            ),
            (
                Str::lit("[1,null] as [$x,$x] | $x"),
                Str::lit("null"),
                Str::lit("null"),
            ),
            (
                Str::lit("{a:1,b:2} as {a:$x,b:$x} | $x"),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                Str::lit("[1,2] as [$x,$x] ?// [$x] | $x"),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                Str::lit("{a:1,b:2} as {a:$x,b:$x} ?// {a:$x} | $x"),
                Str::lit("null"),
                Str::lit("2"),
            ),
            (
                Str::lit("[try (reduce (1, 2) as $i ((0, 10, error(\"x\")); . + $i)) catch .]"),
                Str::lit("null"),
                Str::lit("[3,13,\"x\"]"),
            ),
            (
                Str::lit("[try (foreach (1, 2) as $i ((0, error(\"x\")); . + $i)) catch .]"),
                Str::lit("null"),
                Str::lit("[1,3,\"x\"]"),
            ),
            (
                Str::lit("[try (foreach (1, 2) as $i (0; (. + $i, error(\"x\")))) catch .]"),
                Str::lit("null"),
                Str::lit("[1,\"x\"]"),
            ),
            (
                Str::lit("[try repeat(1, error(\"x\")) catch .]"),
                Str::lit("null"),
                Str::lit("[1,\"x\"]"),
            ),
            (
                Str::lit("[limit(1; repeat((1, error(\"x\")) // 3))]"),
                Str::lit("null"),
                Str::lit("[1]"),
            ),
            (
                Str::lit("[try while(. < 4; (. + 1, error(\"x\"))) catch .]"),
                Str::lit("1"),
                Str::lit("[1,2,3,\"x\"]"),
            ),
            (
                Str::lit("[try while((. < 3, error(\"x\")); . + 1) catch .]"),
                Str::lit("1"),
                Str::lit("[1,2,\"x\"]"),
            ),
            (
                Str::lit("[try until((. > 2, error(\"x\")); . + 1) catch .]"),
                Str::lit("3"),
                Str::lit("[3,\"x\"]"),
            ),
            (
                Str::lit("[try until(. > 2; (. + 1, error(\"x\"))) catch .]"),
                Str::lit("1"),
                Str::lit("[3,\"x\"]"),
            ),
            (
                Str::lit("[try recurse(if . < 3 then . + 1, error(\"x\") else empty end) catch .]"),
                Str::lit("1"),
                Str::lit("[1,2,3,\"x\"]"),
            ),
            (
                Str::lit("[try recurse(. + 1; (. < 3, error(\"x\"))) catch .]"),
                Str::lit("1"),
                Str::lit("[1,2,\"x\"]"),
            ),
            (
                Str::lit("[try JOIN({\"1\": 2}; (1, error(\"x\")); tostring) catch .]"),
                Str::lit("null"),
                Str::lit("[[1,2],\"x\"]"),
            ),
            (
                Str::lit("[try JOIN(({\"1\": 2}, error(\"x\")); 1; tostring) catch .]"),
                Str::lit("null"),
                Str::lit("[[1,2],\"x\"]"),
            ),
            (
                Str::lit("[try JOIN(({\"1\": 2}, error(\"x\")); tostring) catch .]"),
                Str::lit("[1]"),
                Str::lit("[[[1,2]],\"x\"]"),
            ),
            (
                Str::lit("[try JOIN({\"1\": 2}; 1; tostring; (., error(\"x\"))) catch .]"),
                Str::lit("null"),
                Str::lit("[[1,2],\"x\"]"),
            ),
            (
                Str::lit("[try (.[0] = (7, 8, error(\"x\"))) catch .]"),
                Str::lit("[0]"),
                Str::lit("[[7],[8],\"x\"]"),
            ),
            (
                Str::lit("[label $f | .[(0, 1, break $f)]]"),
                Str::lit("[1,2,3,4]"),
                Str::lit("[1,2]"),
            ),
            (
                Str::lit("[label $f | repeat(1, 2, break $f)]"),
                Str::lit("null"),
                Str::lit("[1,2]"),
            ),
            (
                Str::lit("[try (.[(0, error({y: 1}))] | try error(\"in\") catch .) catch .]"),
                Str::lit("[1,2,3,4]"),
                Str::lit("[\"in\",{\"y\":1}]"),
            ),
            (
                Str::lit("[try (.[(0, error({y: 1}))] | try (1 / 0) catch 2) catch .]"),
                Str::lit("[1,2,3,4]"),
                Str::lit("[2,{\"y\":1}]"),
            ),
            (
                Str::lit("{a: ., b: [try ((1, error(\"x\")) // 3) catch .]}"),
                Str::lit("null"),
                Str::lit("{\"a\":null,\"b\":[1,\"x\"]}"),
            ),
            (
                Str::lit("{a: ., b: [try (((null // (1, error(\"x\"))) // 2) // 3) catch .]}"),
                Str::lit("null"),
                Str::lit("{\"a\":null,\"b\":[1,\"x\"]}"),
            ),
            (
                Str::lit(
                    "{a: ., b: [try ((((1, error(\"x\")) // 2) + (10, \"a\")) // 3) catch .]}",
                ),
                Str::lit("null"),
                Str::lit("{\"a\":null,\"b\":[11,\"x\"]}"),
            ),
            (
                Str::lit(
                    "{a: ., b: [try ((((1, error(\"x\")) // 2) and (true, error(\"y\"))) // 3) catch .]}",
                ),
                Str::lit("null"),
                Str::lit("{\"a\":null,\"b\":[true,\"y\"]}"),
            ),
            (
                Str::lit(
                    "{a: ., b: [try (if false then 1 elif (true, error(\"x\")) then 2 else 3 end) catch .]}",
                ),
                Str::lit("null"),
                Str::lit("{\"a\":null,\"b\":[2,\"x\"]}"),
            ),
            (
                Str::lit(
                    "[try (if false then 1 elif (true, error(\"x\")) then 2 else 3 end) catch .]",
                ),
                Str::lit("null"),
                Str::lit("[2,\"x\"]"),
            ),
            (
                Str::lit(
                    "[try (if true then (if (true, error(\"x\")) then 2 else 3 end) else 1 end) catch .]",
                ),
                Str::lit("null"),
                Str::lit("[2,\"x\"]"),
            ),
            (
                Str::lit("[try walk((., error(\"x\")) // 3) catch .]"),
                Str::lit("1"),
                Str::lit("[1,\"x\"]"),
            ),
            (
                Str::lit("[{a:1,b:2} as {a:$x,(error(\"e\")):$y} ?// {b:$y} | [$x,$y]]"),
                Str::lit("null"),
                Str::lit("[[null,2]]"),
            ),
            (
                Str::lit("[try ({a:1} as {(\"a\",error(\"e\")):$x} | $x) catch .]"),
                Str::lit("null"),
                Str::lit("[1,\"e\"]"),
            ),
            (
                Str::lit(
                    "[try ({a:1,b:2} as {(try (\"a\",\"b\") catch \"caught\"):$x} | if $x == 1 then error(\"body\") else $x end) catch \"outer:\\(.)\"]",
                ),
                Str::lit("null"),
                Str::lit("[\"outer:body\"]"),
            ),
            (
                Str::lit(
                    "[try ({a:1,b:2} as {(try (\"a\",error(\"key\")) catch \"b\"):$x} | $x) catch .]",
                ),
                Str::lit("null"),
                Str::lit("[1,2]"),
            ),
            (
                Str::lit(
                    "[{a:1,b:2} as {(try (\"a\",\"b\") catch \"c\"):$x} ?// {b:$x} | if $x == 1 then error(\"body\") else $x end]",
                ),
                Str::lit("null"),
                Str::lit("[2]"),
            ),
            (
                Str::lit("[42 as {(empty):$x} | \"ok\"]"),
                Str::lit("null"),
                Str::lit("[]"),
            ),
            (
                Str::lit(
                    "[foreach {a:1,b:2} as {(\"a\",\"b\"):$x,(\"b\",\"a\"):$y} (0; . + 1; [.,$x,$y])]",
                ),
                Str::lit("null"),
                Str::lit("[[1,1,2],[2,1,1],[3,2,2],[4,2,1]]"),
            ),
            (
                Str::lit(
                    "[foreach {a:1,b:2} as {(\"a\",error(\"e\")):$x} ?// {b:$x} (0; . + 1; [.,$x])]",
                ),
                Str::lit("null"),
                Str::lit("[[1,1],[2,2]]"),
            ),
            (
                Str::lit(
                    "[foreach {a:1,b:2} as {a:$x} ?// {b:$x} (0; . + 1; if $x == 1 then error(\"e\") else [.,$x] end)]",
                ),
                Str::lit("null"),
                Str::lit("[[2,2]]"),
            ),
            (
                Str::lit(
                    "[foreach {a:1,b:2} as {a:$x} ?// {b:$x} (10; if $x == 1 then (. + 1, error(\"u\")) else . + $x end; .)]",
                ),
                Str::lit("null"),
                Str::lit("[11,13]"),
            ),
            (
                Str::lit("[foreach {a:1,b:2} as {(empty):$x} (0; . + 1; [.,$x])]"),
                Str::lit("null"),
                Str::lit("[]"),
            ),
            (
                Str::lit(
                    "[reduce {a:1,b:2} as {(\"a\",\"b\"):$x,(\"b\",\"a\"):$y} ([]; . + [[$x,$y]])]",
                ),
                Str::lit("null"),
                Str::lit("[[[1,2],[1,1],[2,2],[2,1]]]"),
            ),
            (
                Str::lit(
                    "[reduce {a:1,b:2} as {a:$x,(error(\"e\")):$y} ?// {b:$y} ([]; . + [[$x,$y]])]",
                ),
                Str::lit("null"),
                Str::lit("[[[null,2]]]"),
            ),
            (
                Str::lit(
                    "[reduce {a:1,b:2} as {a:$x} ?// {b:$x} (10; if $x == 1 then (. + 1, error(\"u\")) else . + $x end)]",
                ),
                Str::lit("null"),
                Str::lit("[13]"),
            ),
            (
                Str::lit("[reduce {a:1,b:2} as {(empty):$x} (99; . + 1)]"),
                Str::lit("null"),
                Str::lit("[99]"),
            ),
            (
                Str::lit("[try ({a:1} as {([1,\"a\"] as [$k] ?// [$_,$k] | $k):$x} | $x) catch .]"),
                Str::lit("null"),
                Str::lit("[1]"),
            ),
            (
                Str::lit(
                    "[try ({a:1,b:2} as {([\"a\",\"b\"] as [$k] ?// [$_,$k] | $k):$x} | if $x == 1 then error(\"e\") else $x end) catch .]",
                ),
                Str::lit("null"),
                Str::lit("[2]"),
            ),
            (
                Str::lit(
                    "def f: [1,\"a\"] as [$k] ?// [$_,$k] | $k; [try ({a:1} as {(f):$x} | $x) catch .]",
                ),
                Str::lit("null"),
                Str::lit("[1]"),
            ),
            (
                Str::lit(
                    "[try ({a:1} as {(try ([1,\"a\"] as [$k] ?// [$_,$k] | $k) catch \"b\"):$x} | $x) catch .]",
                ),
                Str::lit("null"),
                Str::lit("[1]"),
            ),
            (
                Str::lit("[try ({a:1} | .[([1,\"a\"] as [$k] ?// [$_,$k] | $k)]) catch .]"),
                Str::lit("null"),
                Str::lit("[1]"),
            ),
            (
                Str::lit("[foreach (1,2) as $x (0; (. + $x, . + 10 * $x); .)]"),
                Str::lit("null"),
                Str::lit("[1,10,12,30]"),
            ),
            (
                Str::lit("[foreach (1,2) as $x (5; if $x == 1 then empty else . + $x end; .)]"),
                Str::lit("null"),
                Str::lit("[2]"),
            ),
            (
                Str::lit(
                    "[foreach {a:1,b:2} as {a:$x} ?// {b:$x} (10; if $x == 1 then (. + 1, . + 100) else . + $x end; if . == 11 then error(\"e\") else . end)]",
                ),
                Str::lit("null"),
                Str::lit("[13]"),
            ),
            (
                Str::lit(
                    "[foreach {a:1,b:2} as {a:$x} ?// {b:$x} (10; if $x == 1 then error(\"u\") else . + $x end; .)]",
                ),
                Str::lit("null"),
                Str::lit("[2]"),
            ),
            (
                Str::lit(
                    "[reduce {a:1,b:2} as {a:$x} ?// {b:$x} (10; if $x == 1 then error(\"u\") else . + $x end)]",
                ),
                Str::lit("null"),
                Str::lit("[2]"),
            ),
            (
                Str::lit("[foreach (1,2) as $x (0; foreach (10,20) as $y (.; . + $x + $y); .)]"),
                Str::lit("null"),
                Str::lit("[11,32,44,66]"),
            ),
            (
                Str::lit(
                    "[try (foreach 1 as $x (0; try (1, 2) catch 9; if . == 1 then error(\"e\") else . end)) catch \"outer:\\(.)\"]",
                ),
                Str::lit("null"),
                Str::lit("[\"outer:e\"]"),
            ),
            (
                Str::lit("[reduce 1 as $x ([\"a\", 2] as [$u] ?// [$_, $u] | $u; . + $x)]"),
                Str::lit("null"),
                Str::lit("[3]"),
            ),
            (
                Str::lit("[try (reduce 1 as $x ((1, repeat(1)); error(\"e\"))) catch .]"),
                Str::lit("null"),
                Str::lit("[\"e\"]"),
            ),
            (
                Str::lit(
                    "[foreach 1 as $x (0; limit(1; (([1,2] as [$k] ?// [$_,$k] | $k), 3)); if . == 1 then error(\"e\") else . end)]",
                ),
                Str::lit("null"),
                Str::lit("[2]"),
            ),
            (
                Str::lit(
                    "[foreach 1 as $x (0; limit(2; (([1,2] as [$k] ?// [$_,$k] | $k), 3, 4)); if . == 1 then error(\"e\") else . end)]",
                ),
                Str::lit("null"),
                Str::lit("[2]"),
            ),
            (
                Str::lit(
                    "[foreach 1 as $x (0; limit(1; (([1,2,3] as [$k] ?// [$_,$k] ?// [$_,$_,$k] | $k), 4)); if . <= 2 then error(\"e\") else . end)]",
                ),
                Str::lit("null"),
                Str::lit("[3]"),
            ),
        ])?;
        Ok(())
    });
}

#[test]
fn a_large_flat_computed_key_pattern_evaluates_iteratively_without_blowing_stack() {
    rt::testing::check(|| {
        let fields = rt::str_concat(&rt::text::repeat("(\"a\"):$x,", 3999), "(\"a\"):$x");
        let query = rt::text(&[&"{a:1} as {", &fields, &"} | $x"]);
        assert_eq!(&*run_filter(&query, "null", true)?, "1");
        let branched = rt::text(&[&"{a:1,b:2} as {(\"a\",\"b\"):$k,", &fields, &"} | [$k,$x]"]);
        assert_eq!(
            &*run_filter(&rt::text(&[&"[", &branched, &"]"]), "null", true)?,
            "[[1,1],[2,1]]"
        );
        Ok(())
    });
}

#[test]
fn a_fault_right_after_the_last_value_a_cutoff_wants_is_never_raised() {
    rt::testing::check(|| {
        check_eval(&[
            (
                Str::lit("first(.[(0, error(\"x\")):])"),
                Str::lit("[1,2,3]"),
                Str::lit("[1,2,3]"),
            ),
            (
                Str::lit("[label $f | first(.[(0, break $f):])]"),
                Str::lit("[1,2]"),
                Str::lit("[[1,2]]"),
            ),
            (
                Str::lit("first(JOIN(({\"1\": 2}, error(\"x\")); 1; tostring))"),
                Str::lit("null"),
                Str::lit("[1,2]"),
            ),
            (
                Str::lit("first(JOIN({\"1\": 2}; 1; tostring; (., error(\"x\"))))"),
                Str::lit("null"),
                Str::lit("[1,2]"),
            ),
            (
                Str::lit("first(JOIN({\"1\": 2}; 1; tostring; repeat(range(1; infinite))))"),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                Str::lit("first({a:1} as {(repeat(\"a\")):$x} | $x)"),
                Str::lit("null"),
                Str::lit("1"),
            ),
            (
                Str::lit("first(foreach 1 as $i ((0, error(\"x\")); .))"),
                Str::lit("null"),
                Str::lit("0"),
            ),
            (
                Str::lit("limit(1; reduce 1 as $i ((0, error(\"x\")); .))"),
                Str::lit("null"),
                Str::lit("0"),
            ),
            (
                Str::lit("first(until((true, error(\"x\")); .))"),
                Str::lit("1"),
                Str::lit("1"),
            ),
            (
                Str::lit("map_values(.[(0, error(\"x\")):])"),
                Str::lit("{\"a\":[1,2]}"),
                Str::lit("{\"a\":[1,2]}"),
            ),
            (
                Str::lit("walk(if type == \"array\" then .[(0, error(\"x\")):] else . end)"),
                Str::lit("{\"a\":[1,2]}"),
                Str::lit("{\"a\":[1,2]}"),
            ),
        ])?;
        Ok(())
    });
}

pub(crate) fn expect_exit_status_case(
    stdin: &str,
    words: &[Str],
    want_rc: u8,
    want_out: &str,
) -> Result<(), rt::OneOf2<Fault, Malformed>> {
    let (rc, out, err) = cli_stdio_text(stdin, words)?;
    assert_eq!(rc, want_rc);
    assert_eq!(&*out, AsRef::<str>::as_ref(&want_out));
    assert!(err.contains("x"));
    Ok(())
}

#[test]
fn exit_status_e_keeps_last_completed_input_result_across_a_failing_input() {
    rt::testing::check(|| {
        let f_sel = "if . == 2 then error(\"x\") else select(. == 1) end";
        let f_false = "if . == 1 then false elif . == 2 then error(\"x\") else empty end";
        let f_null = "if . == 1 then null elif . == 2 then error(\"x\") else empty end";
        let f_empty = "if . == 2 then error(\"x\") else empty end";
        let f_part_f = "if . == 1 then true elif . == 2 then (false, error(\"x\")) else empty end";
        let f_part_t = "if . == 1 then false elif . == 2 then (true, error(\"x\")) else empty end";
        let f_part_e = "if . == 1 then empty elif . == 2 then (true, error(\"x\")) else empty end";
        let f_two_err = "if . == 1 then true elif . == 4 then empty else error(\"x\") end";
        let f_over = "if . == 1 then true elif . == 2 then error(\"x\") else false end";
        let f_raw =
            "if . == \"1\" then true elif . == \"2\" then (false, error(\"x\")) else empty end";
        let s_head = "if length != 2 then empty elif .[0] == [0] then true ";
        let f_stream = rt::str_concat(
            s_head,
            "elif .[0] == [1] then (false, error(\"x\")) else empty end",
        );
        let m_head = "map(.) | if .[0] == 1 then true ";
        let f_map = rt::str_concat(
            m_head,
            "elif .[0] == 2 then (false, error(\"x\")) else empty end",
        );
        {
            let _layer_52 = rt::sys::MemFs::provide();
            let _layer_53 = rt::sys::stdio::Capture::provide();
            let _layer_54 = StdioTestHost::provide();

            expect_exit_status_case("1 2 3", &[Str::lit("-e"), rt::owned(&f_sel)], 0, "1\n")?;
            expect_exit_status_case(
                "1 2 3",
                &[Str::lit("-e"), rt::owned(&f_false)],
                1,
                "false\n",
            )?;
            expect_exit_status_case("1 2 3", &[Str::lit("-e"), rt::owned(&f_null)], 1, "null\n")?;
            expect_exit_status_case("1 2 3", &[Str::lit("-e"), rt::owned(&f_empty)], 4, "")?;
            expect_exit_status_case(
                "1 2 3",
                &[Str::lit("-e"), rt::owned(&f_part_f)],
                0,
                "true\nfalse\n",
            )?;
            expect_exit_status_case(
                "1 2",
                &[Str::lit("-e"), rt::owned(&f_part_f)],
                5,
                "true\nfalse\n",
            )?;
            expect_exit_status_case(
                "1 2 3",
                &[Str::lit("-e"), rt::owned(&f_part_t)],
                1,
                "false\ntrue\n",
            )?;
            expect_exit_status_case(
                "1 2 3",
                &[Str::lit("-e"), rt::owned(&f_part_e)],
                4,
                "true\n",
            )?;
            expect_exit_status_case(
                "1 2 3 4",
                &[Str::lit("-e"), rt::owned(&f_two_err)],
                0,
                "true\n",
            )?;
            expect_exit_status_case("1 2", &[Str::lit("-e"), rt::owned(&f_sel)], 5, "1\n")?;
            expect_exit_status_case(
                "1 2 3",
                &[Str::lit("-e"), rt::owned(&f_over)],
                1,
                "true\nfalse\n",
            )?;
            expect_exit_status_case("[1] [2] [3]", &[Str::lit("-e"), f_map], 0, "true\nfalse\n")?;
            expect_exit_status_case(
                "1\n2\n3\n",
                &[Str::lit("-eR"), rt::owned(&f_raw)],
                0,
                "true\nfalse\n",
            )?;
            expect_exit_status_case(
                "[1,2,3]",
                &[Str::lit("-e"), Str::lit("--stream"), f_stream],
                0,
                "true\nfalse\n",
            )?;
            Ok(())
        }
    });
}

pub(crate) fn run_sandbox_cli(stdin: &str, words: &[Str]) -> Result<(u8, Str, Str), Malformed> {
    {
        let _layer_55 = rt::sys::stdio::Capture::provide();

        rt::sys::stdio::Capture::feed_text(stdin);
        let code = exec_words_sandboxed(words, DEFAULT_STACK_BYTES);
        Ok((
            code,
            rt::sys::stdio::Capture::stdout_text()?,
            rt::sys::stdio::Capture::stderr_text()?,
        ))
    }
}

pub(crate) fn expect_sandbox_ok(
    stdin: &str,
    words: &[Str],
    want_out: &str,
) -> Result<(), Malformed> {
    let (rc, out, err) = run_sandbox_cli(stdin, words)?;
    assert_eq!(rc, 0);
    assert_eq!(&*out, AsRef::<str>::as_ref(&want_out));
    assert_eq!(&*err, "");
    Ok(())
}

#[test]
fn input_filename_and_input_line_number_keep_last_source_after_inputs_end() {
    rt::testing::check(|| {
        let _layer_56 = rt::sys::SystemEnv::provide();
        let _layer_57 = rt::sys::SystemFs::provide();

        let td = rt::TempDir::with_prefix("bjq-input-eof")?;
        let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
        let td = &mut *td_scope;
        let dir = rt::TempDir::path(td);
        let bare = rt::text(&[&dir, &"/bare.json"]);
        let ended = rt::text(&[&dir, &"/ended.json"]);
        let blank = rt::text(&[&dir, &"/empty.json"]);
        let raw_bare = rt::text(&[&dir, &"/raw.txt"]);
        let raw_nl = rt::text(&[&dir, &"/raw_nl.txt"]);
        let missing = rt::text(&[&dir, &"/missing.json"]);
        let bare_json = to_json_text(&Value::Str(bare.clone()));
        let ended_json = to_json_text(&Value::Str(ended.clone()));
        let blank_json = to_json_text(&Value::Str(blank.clone()));
        let raw_bare_json = to_json_text(&Value::Str(raw_bare.clone()));
        let raw_nl_json = to_json_text(&Value::Str(raw_nl.clone()));
        let missing_json = to_json_text(&Value::Str(missing.clone()));
        rt::sys::fs::write(&bare, &b"[1,2]".to_vec())?;
        rt::sys::fs::write(&ended, &b"[1,2]\n".to_vec())?;
        rt::sys::fs::write(&blank, &Vec::new())?;
        rt::sys::fs::write(&raw_bare, &b"a\nb".to_vec())?;
        rt::sys::fs::write(&raw_nl, &b"a\nb\n".to_vec())?;
        let pair = "[inputs] | [input_filename, input_line_number]";
        let twice = "[inputs], [inputs], [input_filename, input_line_number]";
        let slurp_q = "., (try input catch .), [input_filename, input_line_number]";
        let after_q = "try input catch [., input_filename, input_line_number]";
        expect_sandbox_ok(
            "",
            &[Str::lit("-nc"), rt::owned(&pair), bare.clone()],
            &rt::text(&[&"[", &bare_json, &",0]\n"]),
        )?;
        expect_sandbox_ok(
            "",
            &[Str::lit("-nc"), rt::owned(&pair), ended.clone()],
            &rt::text(&[&"[", &ended_json, &",1]\n"]),
        )?;
        expect_sandbox_ok(
            "",
            &[Str::lit("-nc"), rt::owned(&twice), ended.clone()],
            &rt::text(&[&"[[1,2]]\n[]\n[", &ended_json, &",1]\n"]),
        )?;
        expect_sandbox_ok(
            "",
            &[Str::lit("-nc"), rt::owned(&pair), blank.clone()],
            &rt::text(&[&"[", &blank_json, &",0]\n"]),
        )?;
        expect_sandbox_ok(
            "",
            &[
                Str::lit("-nc"),
                rt::owned(&pair),
                ended.clone(),
                blank.clone(),
            ],
            &rt::text(&[&"[", &blank_json, &",0]\n"]),
        )?;
        expect_sandbox_ok(
            "",
            &[
                Str::lit("-nc"),
                Str::lit("[input_filename, input_line_number]"),
                bare.clone(),
            ],
            "[null,0]\n",
        )?;
        expect_sandbox_ok(
            "",
            &[Str::lit("-nRc"), rt::owned(&pair), raw_bare.clone()],
            &rt::text(&[&"[", &raw_bare_json, &",1]\n"]),
        )?;
        expect_sandbox_ok(
            "",
            &[Str::lit("-nRc"), rt::owned(&twice), raw_nl.clone()],
            &rt::text(&[&"[\"a\",\"b\"]\n[]\n[", &raw_nl_json, &",2]\n"]),
        )?;
        let want_s = rt::text(&[&"[[1,2]]\n\"break\"\n[", &ended_json, &",1]\n"]);
        expect_sandbox_ok(
            "",
            &[Str::lit("-sc"), rt::owned(&slurp_q), ended.clone()],
            &want_s,
        )?;
        let want_sr = rt::text(&[&"\"a\\nb\\n\"\n\"break\"\n[", &raw_nl_json, &",2]\n"]);
        expect_sandbox_ok(
            "",
            &[Str::lit("-sRc"), rt::owned(&slurp_q), raw_nl.clone()],
            &want_sr,
        )?;
        expect_sandbox_ok(
            "",
            &[
                Str::lit("-nc"),
                Str::lit("--stream"),
                rt::owned(&pair),
                bare.clone(),
            ],
            &rt::text(&[&"[", &bare_json, &",0]\n"]),
        )?;
        expect_sandbox_ok(
            "",
            &[Str::lit("-nc"), rt::owned(&pair)],
            "[\"<stdin>\",0]\n",
        )?;
        expect_sandbox_ok(
            "[1,2]",
            &[Str::lit("-nc"), rt::owned(&pair)],
            "[\"<stdin>\",0]\n",
        )?;
        expect_sandbox_ok(
            "[1,2]\n",
            &[Str::lit("-nc"), rt::owned(&pair)],
            "[\"<stdin>\",1]\n",
        )?;
        expect_sandbox_ok(
            "",
            &[Str::lit("-c"), rt::owned(&after_q), bare.clone()],
            &rt::text(&[&"[\"break\",", &bare_json, &",0]\n"]),
        )?;
        expect_sandbox_ok(
            "",
            &[Str::lit("-c"), rt::owned(&after_q), ended.clone()],
            &rt::text(&[&"[\"break\",", &ended_json, &",1]\n"]),
        )?;
        let (erc, eout, eerr) = run_sandbox_cli(
            "",
            &[
                Str::lit("-nc"),
                Str::lit("[inputs] | error(\"boom\")"),
                bare.clone(),
            ],
        )?;
        assert_eq!(erc, 5);
        assert_eq!(&*eout, "");
        assert!(eerr.contains(&*rt::text(&[&"at ", &bare, &":0"])));
        let (mrc, mout, merr) = run_sandbox_cli(
            "",
            &[Str::lit("-nc"), rt::owned(&pair), ended, missing.clone()],
        )?;
        assert_eq!(mrc, 2);
        assert_eq!(&*mout, &*rt::text(&[&"[", &missing_json, &",0]\n"]));
        assert!(merr.contains(&*missing));
        Ok(())
    });
}
