use crate::support::*;

fn slice_chunk(bytes: &[u8], start: usize, end: usize) -> Vec<u8> {
    bytes[start..end].to_vec()
}

fn bytes(s: &str) -> Vec<u8> {
    s.into()
}

#[test]
fn assignment_reads_a_right_side_once_per_value_and_limit_stops_at_the_requested_input() {
    big(|| {
        let data = "1\n2\n3\n";
        assert!(
            pull_results("(.a,.b)=input, input", data, Mode::Values, false)?
                == r#"[{"a":1,"b":1},2]"#
        );
        assert!(
            pull_results(".x=(input,input), input", data, Mode::Values, false)?
                == r#"[{"x":1},{"x":2},3]"#
        );
        assert!(pull_results("limit(2;inputs), input", data, Mode::Values, false)? == "[1,2,3]");
        assert!(pull_results("input+(10,20)", data, Mode::Values, false)? == "[11,22]");
        assert!(
            pull_results("{a:(1,2),b:input}", data, Mode::Values, false)?
                == r#"[{"a":1,"b":1},{"a":2,"b":2}]"#
        );
        assert!(
            pull_results(
                "select(input or false), input",
                "true\n1\n",
                Mode::Values,
                false
            )? == "[null,1]"
        );
        assert!(
            pull_results(
                "select(input or false), input",
                "false\n1\n",
                Mode::Values,
                false
            )? == "[1]"
        );
        assert!(
            pull_results(
                "select(input | not), input",
                "true\n1\n",
                Mode::Values,
                false
            )? == "[1]"
        );
        assert!(
            pull_results(
                "select(input | not), input",
                "false\n1\n",
                Mode::Values,
                false
            )? == "[null,1]"
        );
        Ok(())
    })
}

#[test]
fn function_value_arguments_nest_left_to_right_while_bare_references_still_run_the_filter() {
    big(|| {
        let q = "def pairs($x;$y): [$x,$y]; pairs((input,input);(input,input))";
        let data = "1\n2\n3\n4\n5\n6\n";
        assert!(pull_results(q, data, Mode::Values, false)? == "[[1,2],[1,3],[4,5],[4,6]]");
        assert!(
            run_filter("def g($x): [$x,[x]]; [g(1,2)]", "null", true)? == "[[1,[1,2]],[2,[1,2]]]"
        );
        assert!(run_filter(r#"def f($x): $x; first(f(1,error("late")))"#, "null", true)? == "1");
        assert!(
            run_filter(r#"def p($k): .[$k]; p("a","b") |= 1"#, "null", true)? == r#"{"a":1,"b":1}"#
        );
        assert!(run_filter("42 as $x | def f: $x; 17 as $x | f", "null", true)? == "42");
        Ok(())
    })
}

#[test]
fn a_product_keeps_its_prefix_before_the_next_operand_fails() {
    big(|| {
        let (bytes, kind) = r2_doc_prefix(r#"1+(2,3,error("late"))"#, "null")?;
        assert!(kind == Kind::Runtime && bytes == "3\n4\n");
        assert!(
            run_filter(r#"try (1+(1,2,error("late"))) catch ."#, "null", true)? == "2\n3\n\"late\""
        );
        assert!(run_filter("first(pow(2; repeat(3)))", "null", true)? == "8");
        assert!(run_filter("first({x:repeat(1)})", "null", true)? == r#"{"x":1}"#);
        assert!(run_filter("{(.):empty}", "null", true)? == "");
        assert!(r2_msg("{(.):1}", "null") == "Cannot use null (null) as object key");
        assert!(
            r2_diag("[first((1,2|debug)+(3,4|debug))]", "null")?
                == "[\"DEBUG:\",3]\n[\"DEBUG:\",1]\n"
        );
        Ok(())
    })
}

#[test]
fn range_bounds_count_sinks_and_combinations_preserve_jq_generator_order() {
    big(|| {
        assert!(run_filter(r#"[range(empty;error("unused"))]"#, "null", true)? == "[]");
        assert!(run_filter("[range(1.00;3)]", "null", true)? == "[1.00,2]");
        assert!(run_filter("[range(1000) | select(.%2==0)] | length", "null", true)? == "500");
        assert!(run_filter("[1,2]|[combinations((1,2))]|length", "null", true)? == "8");
        assert!(run_filter("[1,2]|first(combinations(512))|length", "null", true)? == "512");
        assert!(fault_kind("[1]|combinations(infinite)", "null") == Kind::Runtime);
        Ok(())
    })
}

#[test]
fn event_parsing_retains_duplicate_keys_empty_containers_and_the_close_path() {
    big(|| {
        let input = "{\"x\":[1,{},2],\"x\":0}\n";
        assert!(
            pull_results("inputs", input, Mode::Events, false)?
                == r#"[[["x",0],1],[["x",1],{}],[["x",2],2],[["x",2]],[["x"],0],[["x"]]]"#
        );
        assert!(
            pull_results("inputs", "[1,]\n2\n", Mode::Errors, false)?
                == r#"[[[0],1],["Expected another array element at line 1, column 4",[1]],[[],2]]"#
        );
        assert!(
            pull_results(
                "fromstream(inputs)",
                r#"[1,{"x":[]},2]"#,
                Mode::Events,
                false
            )? == r#"[[1,{"x":[]},2]]"#
        );
        assert!(pull_results("inputs", "prefix\u{1e}1\n\u{1e}2\n", Mode::Values, true)? == "[1,2]");
        assert!(
            pull_results(
                "try inputs catch .",
                "\u{1e}1\n\u{1e}{bad}\n",
                Mode::Values,
                true
            )? == r#"[1,"Invalid numeric literal at line 2, column 6 (need RS to resync)"]"#
        );
        Ok(())
    })
}

#[test]
fn truncate_stream_evaluates_its_stream_argument_against_null_while_fromstream_keeps_the_input() {
    big(|| {
        assert!(run_filter(r#"truncate_stream([[0,"a"], .])"#, "1", true)? == r#"[["a"],null]"#);
        assert!(run_filter(r#"truncate_stream([[0,"a"], .])"#, "0", true)? == r#"[[0,"a"],null]"#);
        assert!(
            run_filter(
                r#"[truncate_stream([[0,"a"], .], [[0], .], [[0,"a"]])]"#,
                "1",
                true
            )? == r#"[[["a"],null],[["a"]]]"#
        );
        assert!(run_filter("[truncate_stream(empty)]", "1", true)? == "[]");
        assert!(run_filter("[truncate_stream([[0], 99])]", "1", true)? == "[]");
        assert!(
            run_filter(
                r#". as $n | truncate_stream([[0,"a"], [., $n]])"#,
                "1",
                true
            )? == r#"[["a"],[null,1]]"#
        );
        assert!(
            run_filter(r#"map(truncate_stream([[0,"a"], .]))"#, "[1,2]", true)?
                == r#"[[["a"],null]]"#
        );
        assert!(run_filter("fromstream([[], .])", "42", true)? == "42");
        Ok(())
    })
}

#[test]
fn stable_order_folds_keep_the_spelling_of_the_selected_row_across_chunk_boundaries() {
    big(|| {
        let q = "group_by(.) | map({k:first,n:length,t:last})";
        assert!(
            run_slurp_chunked(q, "1.00\n1\n2\n2.0\n", 1)?
                == "[{\"k\":1.00,\"n\":2,\"t\":1},{\"k\":2,\"n\":2,\"t\":2.0}]\n"
        );
        let rows = "{\"id\":\"a\",\"k\":2}\n{\"id\":\"b\",\"k\":1}\n{\"id\":\"c\",\"k\":2}\n";
        assert!(run_slurp_chunked("sort_by(.k)|last.id", rows, 3)? == "\"c\"\n");
        assert!(run_slurp_chunked("unique_by(.k)|map(.id)", rows, 5)? == "[\"b\",\"a\"]\n");
        let (out, kind) =
            r2_slurp_prefix(r#"group_by(.k) | map(length) | .[],error("tail")"#, rows)?;
        assert!(kind == Kind::Runtime && out == "1\n2\n");
        Ok(())
    })
}

#[test]
fn root_array_folds_validate_before_emitting_their_result() {
    big(|| {
        {
            let (bad, out, msg) = cli_text("[1:2]", ["-ce", "length"])?;
            assert!(
                bad == 5
                    && out == ""
                    && msg == "jq: parse error: ':' not as part of an object at line 1, column 3\n"
            );
            let (status, bytes, err) = cli_text("[1,2]\n", ["-ce", r#"length|(.,error("tail"))"#])?;
            assert!(status == 5 && bytes == "2\n" && err == "jq: error (at <stdin>:1): tail\n");
            let (code, first, _) =
                cli_text("", ["-n", "--arg", "x", "one", "--argjson", "x", "!", "$x"])?;
            assert!(code == 0 && first == "\"one\"\n");
            let (negative, _, _) = cli_text("", ["-ne", "halt_error(-3)"])?;
            assert!(negative == 3);
        }
        Ok(())
    })
}

#[test]
fn conversion_diagnostics_distinguish_a_non_number_a_malformed_token_and_a_malformed_string() {
    big(|| {
        assert!(
            r2_msg("tonumber", r#""false""#) == r#"string ("false") cannot be parsed as a number"#
        );
        assert!(
            r2_msg("fromjson", r#""true\u0000x""#)
                == "Invalid literal at EOF at line 1, column 6 (while parsing 'true')"
        );
        assert!(
            r2_msg("tonumber", r#""1\u0000x""#)
                == r#"string ("1\u0000x") cannot be parsed as a number"#
        );
        assert!(run_filter("fromjson", r#""1\u0000x""#, true)? == "1");
        assert!(run_filter(r#"[indices("a"), match("a").offset]"#, r#""💚a""#, true)? == "[[1],1]");
        assert!(run_filter("delpaths([[0],[0,1]])", "[1,2]", true)? == "[2]");
        assert!(run_filter("bsearch(1)", "[1,1,1,1]", true)? == "2");
        Ok(())
    })
}

#[test]
fn module_headers_and_optional_imports_share_the_lexical_scope_of_ordinary_definitions() {
    big(|| {
        {
            let program = r#"module {version:"1.0"}; include "absent" {optional:true}; def plus($x): .+$x; plus(2)"#;
            assert!(run_filter(program, "3", true)? == "5");
        }
        Ok(())
    })
}

#[test]
fn foreach_extract_streams_values_emitted_before_break() {
    big(|| {
        assert!(
            run_filter(
                "label $out | foreach range(1000000000) as $x (0; . + $x; if . > 10 then ., break $out else . end)",
                "null",
                true
            )? == "0\n1\n3\n6\n10\n15"
        );
        assert!(
            run_filter(
                "[label $out | foreach range(1000000000) as $x (0; . + $x; if . > 10 then ., break $out else . end)]",
                "null",
                true
            )? == "[0,1,3,6,10,15]"
        );
        Ok(())
    })
}

#[test]
fn regex_compile_diagnostics_map_pkg_regex_refusals_to_jq_1_7_messages() {
    big(|| {
        assert!(
            run_filter(r#"try test("(?i") catch ."#, r#""aaa""#, true)?
                == r#""Regex failure: end pattern in group""#
        );
        assert!(
            run_filter(r#"try test("(?") catch ."#, r#""aaa""#, true)?
                == r#""Regex failure: end pattern in group""#
        );
        assert!(
            run_filter(r#"try test("[a") catch ."#, r#""aaa""#, true)?
                == r#""Regex failure: premature end of char-class""#
        );
        assert!(
            run_filter(r#"try test("(a") catch ."#, r#""aaa""#, true)?
                == r#""Regex failure: end pattern with unmatched parenthesis""#
        );
        assert!(
            run_filter(r#"try test("a)b") catch ."#, r#""aaa""#, true)?
                == r#""Regex failure: unmatched close parenthesis""#
        );
        Ok(())
    })
}

#[test]
fn a_missing_file_literally_named_stdout_does_not_stop_the_next_input() {
    big(|| {
        {
            let (code, out, err) = cli_text("[42]\n", ["-c", ".", "<stdout>", "-"])?;
            assert!(code == 2 && out == "[42]\n");
            assert!(err == "jq: error: Could not open file <stdout>: No such file or directory\n");
        }
        Ok(())
    })
}

#[test]
fn rfc_7464_seq_reports_truncated_containers_and_strings_interrupted_by_rs_across_all_reader_modes()
{
    big(|| {
        assert!(
            pull_results(
                "[try input catch ., input]",
                "\u{1e}{\"bad\":\u{1e}[2,3]\n",
                Mode::Values,
                true
            )? == r#"[["Truncated value at line 1, column 9",[2,3]]]"#
        );
        assert!(
            pull_results(
                "[try input catch ., input]",
                "\u{1e}\"unclosed\u{1e}[2,3]\n",
                Mode::Values,
                true
            )? == r#"[["Truncated value at line 1, column 11",[2,3]]]"#
        );
        assert!(
            pull_results("[inputs]", "\u{1e}\"unclosed\u{1e}1\n", Mode::Errors, true)?
                == r#"[[["Invalid numeric literal at line 1, column 11",[]],[[],1]]]"#
        );
        assert!(
            pull_results("[inputs]", "\u{1e}{\"bad\":\u{1e}1\n", Mode::Errors, true)?
                == r#"[[["Truncated value at line 1, column 9",["bad"]],[[],1]]]"#
        );
        {
            let (rc1, out1, err1) = cli_text(
                "\u{1e}{\"bad\":\u{1e}[2,3]\n",
                ["-cn", "--seq", "[try input catch ., input]"],
            )?;
            assert!(
                rc1 == 0
                    && out1 == "\u{1e}[\"Truncated value at line 1, column 9\",[2,3]]\n"
                    && err1 == ""
            );

            let (rc2, out2, err2) = cli_text(
                "\u{1e}\"unclosed\u{1e}[2,3]\n",
                ["-cn", "--seq", "[try input catch ., input]"],
            )?;
            assert!(
                rc2 == 0
                    && out2 == "\u{1e}[\"Truncated value at line 1, column 11\",[2,3]]\n"
                    && err2 == ""
            );

            let (rc3, out3, err3) = cli_text(
                "\u{1e}\"unclosed\u{1e}1\n",
                ["-cn", "--stream-errors", "--seq", "[inputs]"],
            )?;
            assert!(
                rc3 == 0
                    && out3
                        == "\u{1e}[[\"Invalid numeric literal at line 1, column 11\",[]],[[],1]]\n"
                    && err3 == ""
            );

            let (rc4, out4, err4) = cli_text("\u{1e}{\"bad\":\u{1e}[2,3]\n", ["-c", "--seq", "."])?;
            assert!(
                rc4 == 0
                    && out4 == "\u{1e}[2,3]\n"
                    && err4 == "jq: ignoring parse error: Truncated value at line 1, column 9\n"
            );
        }
        Ok(())
    })
}

#[test]
fn input_object_closes_at_the_slot_limit_and_preserves_first_key_position_and_last_value() {
    big(|| {
        let mut left = String::from("");
        let mut right = String::from("");
        for _ in 0..9998 {
            left.push('[');
            right.push(']')
        }
        let deep = left.concat(r#"{"b":1,"a":0,"\u0062":3}"#).concat(&right);
        let want = left.concat(r#"{"b":3,"a":0}"#).concat(&right).concat("\n");
        {
            let (rc, out, err) = cli_text(deep, ["-cn", "input"])?;
            assert!(rc == 0 && out == want && err == "");
            // The overwritten value is also deep enough to need iterative teardown.
            let replaced = r#"{"a":"#.concat(left).concat("1").concat(&right).concat(r#","a":2}"#);
            let (status, text, diag) = cli_text(replaced, ["-c", "."])?;
            assert!(status == 0 && text == "{\"a\":2}\n" && diag == "");
        }
        Ok(())
    })
}

#[test]
fn slurping_an_input_at_the_parser_ceiling_adds_a_value_slot_only() {
    big(|| {
        let mut deep = String::from("");
        for _ in 0..10000 {
            deep.push('[')
        }
        deep.push('0');
        for _ in 0..10000 {
            deep.push(']')
        }
        {
            let (rc, out, err) = cli_text(deep, ["-csn", "input | length"])?;
            assert!(rc == 0 && out == "1\n" && err == "");
        }
        Ok(())
    })
}

#[test]
fn container_comparisons_distinguish_jq_relations_from_stable_order_on_nan() {
    big(|| {
        let q = "[[nan] < [nan], [nan,2] < [nan,1], [nan] <= [nan], [nan] > [nan], [nan] >= [nan], {x:nan} < {x:nan}, [nan] == [nan]]";
        assert!(run_filter(q, "null", true)? == "[true,true,true,false,false,true,false]");
        assert!(run_filter("reduce range(96) as $_ (nan; [.]) | . < .", "null", true)? == "true");
        assert!(
            run_filter("[min_by(nan),max_by(nan),sort_by(nan)]", "[1,2,3]", true)?
                == "[3,1,[1,2,3]]"
        );
        let rows = "1\n2\n3\n";
        assert!(run_slurp_chunked("min_by([nan,.])", rows, 2)? == "3\n");
        assert!(run_slurp_chunked("max_by(nan)", rows, 2)? == "1\n");
        assert!(run_slurp_chunked("sort_by(nan) | first", rows, 2)? == "1\n");
        assert!(run_slurp_chunked("sort_by(nan) | last", rows, 2)? == "3\n");
        Ok(())
    })
}

#[test]
fn pulling_and_streaming_bom_gates_handle_split_bom_split_non_bom_and_short_eof() {
    big(|| {
        {
            // Split valid UTF-8 BOM across 1+rest, 2+rest, and 1+1+1+rest reads.
            let (c1, o1, e1) = cli_chunked_stdin(
                vec![
                    vec![0xefu8],
                    vec![0xbbu8, 0xbfu8, b'{', b'"', b'a', b'"', b':', b'1', b'}'],
                ],
                ["-nc", "[inputs]"],
            )?;
            assert!(c1 == 0 && o1 == "[{\"a\":1}]\n" && e1 == "");
            let (c2, o2, e2) = cli_chunked_stdin(
                vec![vec![0xefu8, 0xbbu8], vec![0xbfu8, b'1', b'\n']],
                ["-nc", "[inputs]"],
            )?;
            assert!(c2 == 0 && o2 == "[1]\n" && e2 == "");
            let (c3, o3, e3) = cli_chunked_stdin(
                vec![vec![0xefu8], vec![0xbbu8], vec![0xbfu8], vec![b'2']],
                ["-nc", "[inputs]"],
            )?;
            assert!(c3 == 0 && o3 == "[2]\n" && e3 == "");

            // Same split BOM handling on --stream, --stream-errors, --seq, and cursor streaming.
            let (cs, os, es) = cli_chunked_stdin(
                vec![
                    vec![0xefu8],
                    vec![0xbbu8],
                    vec![0xbfu8, b'{', b'"', b'a', b'"', b':', b'1', b'}'],
                ],
                ["-c", "--stream", "."],
            )?;
            assert!(cs == 0 && os == "[[\"a\"],1]\n[[\"a\"]]\n" && es == "");
            let (ce, oe, ee) = cli_chunked_stdin(
                vec![vec![0xefu8], vec![0xbbu8, 0xbfu8, b'1']],
                ["-c", "--stream-errors", "."],
            )?;
            assert!(ce == 0 && oe == "[[],1]\n" && ee == "");
            let (cq, oq, eq) = cli_chunked_stdin(
                vec![vec![0xefu8], vec![0xbbu8, 0xbfu8, 0x1eu8, b'1', b'\n']],
                ["-nc", "--seq", "[inputs]"],
            )?;
            assert!(cq == 0 && oq == "\u{1e}[1]\n" && eq == "");
            let (cd, od, ed) = cli_chunked_stdin(
                vec![vec![0xefu8], vec![0xbbu8], vec![0xbfu8, b'9']],
                ["-c", "."],
            )?;
            assert!(cd == 0 && od == "9\n" && ed == "");

            // Raw input (-R) keeps the split BOM verbatim.
            let (cr, oraw, er) = cli_chunked_stdin(
                vec![vec![0xefu8], vec![0xbbu8, 0xbfu8, b'a']],
                ["-nc", "-R", "[inputs]"],
            )?;
            assert!(cr == 0 && oraw == "[\"\u{feff}a\"]\n" && er == "");

            // Bare BOM prefixes ending at EOF are empty documents (matching jq and stream.blood).
            let (e1c, e1o, e1e) = cli_chunked_stdin(vec![vec![0xefu8]], ["-nc", "[inputs]"])?;
            assert!(e1c == 0 && e1o == "[]\n" && e1e == "");
            let (e2c, e2o, e2e) =
                cli_chunked_stdin(vec![vec![0xefu8, 0xbbu8]], ["-nc", "[inputs]"])?;
            assert!(e2c == 0 && e2o == "[]\n" && e2e == "");
            let (e3c, e3o, e3e) =
                cli_chunked_stdin(vec![vec![0xefu8], vec![0xbbu8]], ["-nc", "[inputs]"])?;
            assert!(e3c == 0 && e3o == "[]\n" && e3e == "");
            let (e4c, e4o, e4e) = cli_chunked_stdin(
                vec![vec![0xefu8], vec![0xbbu8], vec![0xbfu8]],
                ["-nc", "[inputs]"],
            )?;
            assert!(e4c == 0 && e4o == "[]\n" && e4e == "");

            // Broken BOM prefixes fail with Malformed BOM (whether split or single-chunk) and stay sticky.
            let (b1c, b1o, b1e) =
                cli_chunked_stdin(vec![vec![0xefu8], vec![0x00]], ["-nc", "[inputs]"])?;
            assert!(b1c == 5 && b1o == "" && b1e.contains("Malformed BOM"));
            let (b2c, b2o, b2e) =
                cli_chunked_stdin(vec![vec![0xefu8, 0xbbu8], vec![0x00]], ["-nc", "[inputs]"])?;
            assert!(b2c == 5 && b2o == "" && b2e.contains("Malformed BOM"));
            let (b3c, b3o, b3e) = cli_chunked_stdin(
                vec![vec![0xefu8], vec![0xbbu8], vec![b'{', b'}']],
                ["-nc", "[inputs]"],
            )?;
            assert!(b3c == 5 && b3o == "" && b3e.contains("Malformed BOM"));
            let (b4c, b4o, b4e) = cli_chunked_stdin(vec![vec![0xefu8, 0x00]], ["-nc", "[inputs]"])?;
            assert!(b4c == 5 && b4o == "" && b4e.contains("Malformed BOM"));
            let (b5c, b5o, b5e) = cli_chunked_stdin(
                vec![vec![0xefu8, 0x00, b'\n', b'1', b'\n']],
                ["-nc", "[try input catch ., try input catch .]"],
            )?;
            assert!(b5c == 0 && b5o == "[\"Malformed BOM\",\"Malformed BOM\"]\n" && b5e == "");

            // Line accounting on BOM failure matches jq (1 when newline-terminated, 0 without newline).
            let (l1c, l1o, l1e) = cli_chunked_stdin(
                vec![vec![0xefu8, 0x00, b'\n']],
                ["-nc", "[try input catch input_line_number]"],
            )?;
            assert!(l1c == 0 && l1o == "[1]\n" && l1e == "");
            let (l2c, l2o, l2e) = cli_chunked_stdin(
                vec![vec![0xefu8], vec![0x00, b'\n']],
                ["-nc", "[try input catch input_line_number]"],
            )?;
            assert!(l2c == 0 && l2o == "[1]\n" && l2e == "");
            let (l3c, l3o, l3e) = cli_chunked_stdin(
                vec![vec![0xefu8, b'\n']],
                ["-nc", "[try input catch input_line_number]"],
            )?;
            assert!(l3c == 0 && l3o == "[1]\n" && l3e == "");
            let (l4c, l4o, l4e) = cli_chunked_stdin(
                vec![vec![0xefu8, 0x00]],
                ["-nc", "[try input catch [., input_line_number]]"],
            )?;
            assert!(l4c == 0 && l4o == "[[\"Malformed BOM\",0]]\n" && l4e == "");
            let (l5c, l5o, l5e) = cli_chunked_stdin(
                vec![vec![0xefu8, 0x00, b'\n', b'1', b'\n']],
                [
                    "-nc",
                    "[try input catch [., input_line_number], try input catch [., input_line_number]]",
                ],
            )?;
            assert!(
                l5c == 0 && l5o == "[[\"Malformed BOM\",1],[\"Malformed BOM\",1]]\n" && l5e == ""
            );

            // A non-BOM leading byte (not 0xEF) is passed to the JSON parser, not called Malformed BOM.
            let (nb_c, nb_o, nb_e) =
                cli_chunked_stdin(vec![vec![0xeeu8, 0x00]], ["-nc", "[inputs]"])?;
            assert!(nb_c == 5 && nb_o == "" && !nb_e.contains("Malformed BOM"));

            // --seq strips leading UTF-8 BOM prefix bytes without advancing column while keeping SeekRecord resync at 0x1e.
            let seq_resync = [
                vec![vec![0xefu8, 0x00, 0x1eu8, b'1', b'\n']],
                vec![vec![0xefu8], vec![0x00, 0x1eu8, b'1', b'\n']],
                vec![vec![0xefu8, 0x00], vec![0x1eu8, b'1', b'\n']],
                vec![vec![0xefu8, 0xbbu8, 0x00, 0x1eu8, b'1', b'\n']],
                vec![vec![0xefu8], vec![0xbbu8], vec![0x00, 0x1eu8, b'1', b'\n']],
                vec![vec![0xefu8, 0xbbu8, 0x1eu8, b'1', b'\n']],
                vec![vec![0xefu8], vec![0xbbu8, 0x1eu8, b'1', b'\n']],
                vec![vec![0xefu8, 0xbbu8, 0xbfu8, 0x1eu8, b'1', b'\n']],
                vec![vec![0xefu8], vec![0xbbu8, 0xbfu8, 0x1eu8, b'1', b'\n']],
            ];
            for case in seq_resync {
                let (rc, out, err) = cli_chunked_stdin(&case, ["-c", "--seq", "."])?;
                assert!(rc == 0 && out == "\u{1e}1\n" && err == "");
                let (ic, io, ie) =
                    cli_chunked_stdin(&case, ["-nc", "--seq", "[try input catch ., input]"])?;
                assert!(ic == 5 && io == "" && ie.contains("break"));
            }
            let (s2c, s2o, s2e) = cli_chunked_stdin(
                vec![vec![0xefu8, 0x00, 0x1eu8, b'1', b'\n', 0x1eu8, b'2', b'\n']],
                ["-nc", "--seq", "[try input catch ., input]"],
            )?;
            assert!(s2c == 0 && s2o == "\u{1e}[1,2]\n" && s2e == "");
            // Bare BOM prefixes at EOF under --seq are unfinished abandoned text, not empty documents.
            let seq_eof = [
                vec![vec![0xefu8]],
                vec![vec![0xefu8, 0xbbu8]],
                vec![vec![0xefu8], vec![0xbbu8]],
                vec![vec![0xefu8, 0xbbu8, 0xbfu8]],
            ];
            for case in seq_eof {
                let (rc, out, err) = cli_chunked_stdin(&case, ["-nc", "--seq", "[inputs]"])?;
                assert!(
                    rc == 5
                        && out == ""
                        && err.contains("Unfinished abandoned text at EOF at line 1, column 0")
                );
            }
            // Leading UTF-8 BOM (single or split) must not shift line-1 --seq error columns (column 3, not 6).
            let seq_col3 = [
                vec![vec![0xefu8, 0xbbu8, 0xbfu8, 0x1eu8, b'[', b'}', b'\n']],
                vec![
                    vec![0xefu8],
                    vec![0xbbu8, 0xbfu8, 0x1eu8, b'[', b'}', b'\n'],
                ],
                vec![
                    vec![0xefu8],
                    vec![0xbbu8],
                    vec![0xbfu8],
                    vec![0x1eu8, b'[', b'}', b'\n'],
                ],
                vec![vec![0xefu8, 0xbbu8, 0x1eu8, b'[', b'}', b'\n']],
                vec![vec![0xefu8], vec![0xbbu8, 0x1eu8, b'[', b'}', b'\n']],
                vec![vec![0xefu8, 0x1eu8, b'[', b'}', b'\n']],
            ];
            for case in seq_col3 {
                let (rc, out, err) = cli_chunked_stdin(&case, ["-c", "--seq", "."])?;
                assert!(
                    rc == 0 && out == "" && err.contains("at line 1, column 3 (need RS to resync)")
                );
                let (tc, to, te) =
                    cli_chunked_stdin(&case, ["-nc", "--seq", "[try input catch .]"])?;
                assert!(
                    tc == 0 && te == "" && to.contains("at line 1, column 3 (need RS to resync)")
                );
                let (sc, so, se) =
                    cli_chunked_stdin(&case, ["-c", "--seq", "--stream-errors", "."])?;
                assert!(
                    sc == 0 && se == "" && so.contains("at line 1, column 3 (need RS to resync)")
                );
            }
            // Empty --seq input stays unaffected (no spurious abandoned-text error).
            let (ec, eo, ee) = cli_chunked_stdin(vec![vec![]], ["-nc", "--seq", "[inputs]"])?;
            assert!(ec == 0 && eo == "\u{1e}[]\n" && ee == "");
            // Non-BOM byte after stripped BOM prefix still counts toward column (a -> col 4).
            let (ac, ao, ae) = cli_chunked_stdin(
                vec![
                    vec![0xefu8],
                    vec![0xbbu8, 0xbfu8, b'a', 0x1eu8, b'[', b'}', b'\n'],
                ],
                ["-c", "--seq", "."],
            )?;
            assert!(ac == 0 && ao == "" && ae.contains("at line 1, column 4 (need RS to resync)"));
        }

        // BOM state resets between input files on the pulling path.
        {
            let td = tempfile::Builder::new().prefix("bjq-pull-bom").tempdir()?;
            std::fs::write(td.path().join("short.json"), [0xefu8])?;
            std::fs::write(
                td.path().join("bom.json"),
                [0xefu8, 0xbbu8, 0xbfu8, b'3', b'\n'],
            )?;
            let (rc, out, err) =
                cli_text_in(td.path(), "", ["-nc", "[inputs]", "short.json", "bom.json"])?;
            assert!(rc == 0 && out == "[3]\n" && err == "");
        }
        Ok(())
    })
}

#[test]
fn top_level_bare_scalar_followed_by_invalid_punctuation_does_not_emit_a_bogus_event_in_stream_or_input_mode()
 {
    big(|| {
        {
            for bad in ["1:2", "1]", "1}", "1,", "0:1", "true:1", "false:", "null]"] {
                let (rc, out, err) = cli_text(bad, ["--stream", "-c", "."])?;
                assert!(rc == 5 && out == "" && !err.is_empty());
                let (rc_se, out_se, _) = cli_text(bad, ["--stream-errors", "-c", "."])?;
                assert!(rc_se == 0 && !out_se.is_empty() && !out_se.starts_with("[[],"));
                // Pulling `input` exercises `read_json` in Values mode (unlike top-level `.`).
                let (rc_in, out_in, err_in) = cli_text(bad, ["-nc", "input"])?;
                assert!(rc_in == 5 && out_in == "" && !err_in.is_empty());
            }
            let (rc_exact, out_exact, _) = cli_text("1:2", ["--stream-errors", "-c", "."])?;
            assert!(
                rc_exact == 0
                    && out_exact == "[\"':' not as part of an object at line 1, column 2\",[]]\n"
            );
            // Valid adjacent top-level values still stream cleanly.
            let (rc_ok, out_ok, _) = cli_text("1[2]", ["--stream", "-c", "."])?;
            assert!(rc_ok == 0 && out_ok == "[[],1]\n[[0],2]\n[[0]]\n");
        }
        Ok(())
    })
}

#[test]
fn stream_input_filename_and_line_stay_consistent_across_chunk_splits() {
    big(|| {
        {
            let want = "\"<stdin>\"\n\"<stdin>\"\n\"<stdin>\"\n\"<stdin>\"\n";
            for src in ["[[1],2]", "[[1],2]\n", "[1][2]"] {
                let raw = bytes(src);
                let bytes = raw;
                let single = [slice_chunk(&bytes, 0, bytes.len())];
                let (base_rc, base_out, base_err) =
                    cli_chunked_stdin(single, ["-c", "--stream", "input_filename"])?;
                assert!(base_rc == 0 && base_out == want && base_err == "");
                for cut in 1..bytes.len() {
                    let split = [
                        slice_chunk(&bytes, 0, cut),
                        slice_chunk(&bytes, cut, bytes.len()),
                    ];
                    let (rc, out, err) =
                        cli_chunked_stdin(split, ["-c", "--stream", "input_filename"])?;
                    assert!(rc == base_rc && out == base_out && err == base_err);
                }
                let mut by_byte = Vec::with_capacity(bytes.len());
                for i in 0..bytes.len() {
                    by_byte.push(slice_chunk(&bytes, i, i + 1));
                }
                let (b_rc, b_out, b_err) =
                    cli_chunked_stdin(by_byte, ["-c", "--stream", "input_filename"])?;
                assert!(b_rc == base_rc && b_out == base_out && b_err == base_err);
            }

            // Queued close markers at a chunk boundary also keep the active line number.
            let nested_single = [bytes("[\n[1],2]")];
            let nested_split = [bytes("[\n[1]"), bytes(",2]")];
            let (lc1, lo1, le1) = cli_chunked_stdin(
                nested_single,
                ["-c", "--stream", "[input_filename, input_line_number, .]"],
            )?;
            let (lc2, lo2, le2) = cli_chunked_stdin(
                nested_split,
                ["-c", "--stream", "[input_filename, input_line_number, .]"],
            )?;
            assert!(lc1 == 0 && le1 == "");
            assert!(
                lo1 == "[\"<stdin>\",1,[[0,0],1]]\n[\"<stdin>\",1,[[0,0]]]\n[\"<stdin>\",1,[[1],2]]\n[\"<stdin>\",1,[[1]]]\n"
            );
            assert!(lc2 == lc1 && lo2 == lo1 && le2 == le1);
            assert!(
                pull_results(
                    "inputs | [input_line_number, .]",
                    "[1,\n2]",
                    Mode::Events,
                    false
                )? == "[[1,[[0],1]],[1,[[1],2]],[1,[[1]]]]"
            );
        }
        Ok(())
    })
}

#[test]
fn streaming_output_reformats_decimal_literals_with_exponents_and_tiny_fractions() {
    big(|| {
        let input = "1e-7\n1.10e2\n0.0000001\n-0.0000000\n1e309\n1e-1000000000\n1.23456789012345678901234567890e20\n";
        let want =
            "1E-7\n110\n1E-7\n-0E-7\n1E+309\n1E-1000000000\n123456789012345678901.234567890\n";
        {
            let (rc, out, err) = cli_text(input, ["-c", "."])?;
            assert!(rc == 0 && out == want && err == "");
            let (prc, pout, perr) = cli_text(input, ["."])?;
            assert!(prc == 0 && pout == want && perr == "");
        }
        Ok(())
    })
}

#[test]
fn values_made_before_a_fault_reach_the_output_in_every_generator_position() {
    big(|| {
        check_eval([
            (r#"[(1, 2, error("x"))?]"#, "null", "[1,2]"),
            (
                r#"[try (1, 2, error("x")) catch .]"#,
                "null",
                r#"[1,2,"x"]"#,
            ),
            (
                r#"[try .[(1, 2, error("x")):] catch .]"#,
                "[1,2,3,4]",
                r#"[[2,3,4],[3,4],"x"]"#,
            ),
            (
                r#"[try .[(0, 1):(2, error("x"))] catch .]"#,
                "[1,2,3,4]",
                r#"[[1,2],"x"]"#,
            ),
            (
                r#"[try .[:(1, error("x"))][0] catch .]"#,
                "[1,2,3,4]",
                r#"[1,"x"]"#,
            ),
            (
                r#". as $d | [try $d[(0, 1, error("x"))] catch .]"#,
                "[1,2,3,4]",
                r#"[1,2,"x"]"#,
            ),
            (
                r#"[try (. as {("a", "b", error("x")): $v} | $v) catch .]"#,
                r#"{"a":1,"b":2}"#,
                r#"[1,2,"x"]"#,
            ),
            (
                r#"[try (. as {("a", "b"): $v, ("a", error("x")): $w} | [$v, $w]) catch .]"#,
                r#"{"a":1,"b":2}"#,
                r#"[[1,1],"x"]"#,
            ),
            (
                r#"[try ([{a:1,b:2},{c:3}] as [{("a","b"):$x},{("c",error("x")):$y}] | $x) catch .]"#,
                "null",
                r#"[1,2,"x"]"#,
            ),
            (
                r#"[try ([{a:1,b:2},{c:3}] as [{("a","b"):$x},{("c",error("x")):$y}] | [$x,$y]) catch .]"#,
                "null",
                r#"[[1,3],[2,3],"x"]"#,
            ),
            (
                r#"[[{a:1,b:2},{c:3,d:4}] as [{("a","b"):$x},{("c","d"):$y}] | [$x,$y]]"#,
                "null",
                "[[1,3],[2,3],[1,4],[2,4]]",
            ),
            (
                r#"[try ([42,{c:3}] as [{a:$x},{(error("x")):$y}] | [$x,$y]) catch .]"#,
                "null",
                r#"["x"]"#,
            ),
            ("[1,2] as [$x,$x] | $x", "null", "2"),
            ("[1,null] as [$x,$x] | $x", "null", "null"),
            ("{a:1,b:2} as {a:$x,b:$x} | $x", "null", "1"),
            ("[1,2] as [$x,$x] ?// [$x] | $x", "null", "1"),
            ("{a:1,b:2} as {a:$x,b:$x} ?// {a:$x} | $x", "null", "2"),
            (
                r#"[try (reduce (1, 2) as $i ((0, 10, error("x")); . + $i)) catch .]"#,
                "null",
                r#"[3,13,"x"]"#,
            ),
            (
                r#"[try (foreach (1, 2) as $i ((0, error("x")); . + $i)) catch .]"#,
                "null",
                r#"[1,3,"x"]"#,
            ),
            (
                r#"[try (foreach (1, 2) as $i (0; (. + $i, error("x")))) catch .]"#,
                "null",
                r#"[1,"x"]"#,
            ),
            (
                r#"[try repeat(1, error("x")) catch .]"#,
                "null",
                r#"[1,"x"]"#,
            ),
            (r#"[limit(1; repeat((1, error("x")) // 3))]"#, "null", "[1]"),
            (
                r#"[try while(. < 4; (. + 1, error("x"))) catch .]"#,
                "1",
                r#"[1,2,3,"x"]"#,
            ),
            (
                r#"[try while((. < 3, error("x")); . + 1) catch .]"#,
                "1",
                r#"[1,2,"x"]"#,
            ),
            (
                r#"[try until((. > 2, error("x")); . + 1) catch .]"#,
                "3",
                r#"[3,"x"]"#,
            ),
            (
                r#"[try until(. > 2; (. + 1, error("x"))) catch .]"#,
                "1",
                r#"[3,"x"]"#,
            ),
            (
                r#"[try recurse(if . < 3 then . + 1, error("x") else empty end) catch .]"#,
                "1",
                r#"[1,2,3,"x"]"#,
            ),
            (
                r#"[try recurse(. + 1; (. < 3, error("x"))) catch .]"#,
                "1",
                r#"[1,2,"x"]"#,
            ),
            (
                r#"[try JOIN({"1": 2}; (1, error("x")); tostring) catch .]"#,
                "null",
                r#"[[1,2],"x"]"#,
            ),
            (
                r#"[try JOIN(({"1": 2}, error("x")); 1; tostring) catch .]"#,
                "null",
                r#"[[1,2],"x"]"#,
            ),
            (
                r#"[try JOIN(({"1": 2}, error("x")); tostring) catch .]"#,
                "[1]",
                r#"[[[1,2]],"x"]"#,
            ),
            (
                r#"[try JOIN({"1": 2}; 1; tostring; (., error("x"))) catch .]"#,
                "null",
                r#"[[1,2],"x"]"#,
            ),
            (
                r#"[try (.[0] = (7, 8, error("x"))) catch .]"#,
                "[0]",
                r#"[[7],[8],"x"]"#,
            ),
            ("[label $f | .[(0, 1, break $f)]]", "[1,2,3,4]", "[1,2]"),
            ("[label $f | repeat(1, 2, break $f)]", "null", "[1,2]"),
            (
                r#"[try (.[(0, error({y: 1}))] | try error("in") catch .) catch .]"#,
                "[1,2,3,4]",
                r#"["in",{"y":1}]"#,
            ),
            (
                "[try (.[(0, error({y: 1}))] | try (1 / 0) catch 2) catch .]",
                "[1,2,3,4]",
                r#"[2,{"y":1}]"#,
            ),
            (
                r#"{a: ., b: [try ((1, error("x")) // 3) catch .]}"#,
                "null",
                r#"{"a":null,"b":[1,"x"]}"#,
            ),
            (
                r#"{a: ., b: [try (((null // (1, error("x"))) // 2) // 3) catch .]}"#,
                "null",
                r#"{"a":null,"b":[1,"x"]}"#,
            ),
            (
                r#"{a: ., b: [try ((((1, error("x")) // 2) + (10, "a")) // 3) catch .]}"#,
                "null",
                r#"{"a":null,"b":[11,"x"]}"#,
            ),
            (
                r#"{a: ., b: [try ((((1, error("x")) // 2) and (true, error("y"))) // 3) catch .]}"#,
                "null",
                r#"{"a":null,"b":[true,"y"]}"#,
            ),
            (
                r#"{a: ., b: [try (if false then 1 elif (true, error("x")) then 2 else 3 end) catch .]}"#,
                "null",
                r#"{"a":null,"b":[2,"x"]}"#,
            ),
            (
                r#"[try (if false then 1 elif (true, error("x")) then 2 else 3 end) catch .]"#,
                "null",
                r#"[2,"x"]"#,
            ),
            (
                r#"[try (if true then (if (true, error("x")) then 2 else 3 end) else 1 end) catch .]"#,
                "null",
                r#"[2,"x"]"#,
            ),
            (
                r#"[try walk((., error("x")) // 3) catch .]"#,
                "1",
                r#"[1,"x"]"#,
            ),
            (
                r#"[{a:1,b:2} as {a:$x,(error("e")):$y} ?// {b:$y} | [$x,$y]]"#,
                "null",
                "[[null,2]]",
            ),
            (
                r#"[try ({a:1} as {("a",error("e")):$x} | $x) catch .]"#,
                "null",
                r#"[1,"e"]"#,
            ),
            (
                r#"[try ({a:1,b:2} as {(try ("a","b") catch "caught"):$x} | if $x == 1 then error("body") else $x end) catch "outer:\(.)"]"#,
                "null",
                r#"["outer:body"]"#,
            ),
            (
                r#"[try ({a:1,b:2} as {(try ("a",error("key")) catch "b"):$x} | $x) catch .]"#,
                "null",
                "[1,2]",
            ),
            (
                r#"[{a:1,b:2} as {(try ("a","b") catch "c"):$x} ?// {b:$x} | if $x == 1 then error("body") else $x end]"#,
                "null",
                "[2]",
            ),
            (r#"[42 as {(empty):$x} | "ok"]"#, "null", "[]"),
            (
                r#"[foreach {a:1,b:2} as {("a","b"):$x,("b","a"):$y} (0; . + 1; [.,$x,$y])]"#,
                "null",
                "[[1,1,2],[2,1,1],[3,2,2],[4,2,1]]",
            ),
            (
                r#"[foreach {a:1,b:2} as {("a",error("e")):$x} ?// {b:$x} (0; . + 1; [.,$x])]"#,
                "null",
                "[[1,1],[2,2]]",
            ),
            (
                r#"[foreach {a:1,b:2} as {a:$x} ?// {b:$x} (0; . + 1; if $x == 1 then error("e") else [.,$x] end)]"#,
                "null",
                "[[2,2]]",
            ),
            (
                r#"[foreach {a:1,b:2} as {a:$x} ?// {b:$x} (10; if $x == 1 then (. + 1, error("u")) else . + $x end; .)]"#,
                "null",
                "[11,13]",
            ),
            (
                "[foreach {a:1,b:2} as {(empty):$x} (0; . + 1; [.,$x])]",
                "null",
                "[]",
            ),
            (
                r#"[reduce {a:1,b:2} as {("a","b"):$x,("b","a"):$y} ([]; . + [[$x,$y]])]"#,
                "null",
                "[[[1,2],[1,1],[2,2],[2,1]]]",
            ),
            (
                r#"[reduce {a:1,b:2} as {a:$x,(error("e")):$y} ?// {b:$y} ([]; . + [[$x,$y]])]"#,
                "null",
                "[[[null,2]]]",
            ),
            (
                r#"[reduce {a:1,b:2} as {a:$x} ?// {b:$x} (10; if $x == 1 then (. + 1, error("u")) else . + $x end)]"#,
                "null",
                "[13]",
            ),
            (
                "[reduce {a:1,b:2} as {(empty):$x} (99; . + 1)]",
                "null",
                "[99]",
            ),
            (
                r#"[try ({a:1} as {([1,"a"] as [$k] ?// [$_,$k] | $k):$x} | $x) catch .]"#,
                "null",
                "[1]",
            ),
            (
                r#"[try ({a:1,b:2} as {(["a","b"] as [$k] ?// [$_,$k] | $k):$x} | if $x == 1 then error("e") else $x end) catch .]"#,
                "null",
                "[2]",
            ),
            (
                r#"def f: [1,"a"] as [$k] ?// [$_,$k] | $k; [try ({a:1} as {(f):$x} | $x) catch .]"#,
                "null",
                "[1]",
            ),
            (
                r#"[try ({a:1} as {(try ([1,"a"] as [$k] ?// [$_,$k] | $k) catch "b"):$x} | $x) catch .]"#,
                "null",
                "[1]",
            ),
            (
                r#"[try ({a:1} | .[([1,"a"] as [$k] ?// [$_,$k] | $k)]) catch .]"#,
                "null",
                "[1]",
            ),
            (
                "[foreach (1,2) as $x (0; (. + $x, . + 10 * $x); .)]",
                "null",
                "[1,10,12,30]",
            ),
            (
                "[foreach (1,2) as $x (5; if $x == 1 then empty else . + $x end; .)]",
                "null",
                "[2]",
            ),
            (
                r#"[foreach {a:1,b:2} as {a:$x} ?// {b:$x} (10; if $x == 1 then (. + 1, . + 100) else . + $x end; if . == 11 then error("e") else . end)]"#,
                "null",
                "[13]",
            ),
            (
                r#"[foreach {a:1,b:2} as {a:$x} ?// {b:$x} (10; if $x == 1 then error("u") else . + $x end; .)]"#,
                "null",
                "[2]",
            ),
            (
                r#"[reduce {a:1,b:2} as {a:$x} ?// {b:$x} (10; if $x == 1 then error("u") else . + $x end)]"#,
                "null",
                "[2]",
            ),
            (
                "[foreach (1,2) as $x (0; foreach (10,20) as $y (.; . + $x + $y); .)]",
                "null",
                "[11,32,44,66]",
            ),
            (
                r#"[try (foreach 1 as $x (0; try (1, 2) catch 9; if . == 1 then error("e") else . end)) catch "outer:\(.)"]"#,
                "null",
                r#"["outer:e"]"#,
            ),
            (
                r#"[reduce 1 as $x (["a", 2] as [$u] ?// [$_, $u] | $u; . + $x)]"#,
                "null",
                "[3]",
            ),
            (
                r#"[try (reduce 1 as $x ((1, repeat(1)); error("e"))) catch .]"#,
                "null",
                r#"["e"]"#,
            ),
            (
                r#"[foreach 1 as $x (0; limit(1; (([1,2] as [$k] ?// [$_,$k] | $k), 3)); if . == 1 then error("e") else . end)]"#,
                "null",
                "[2]",
            ),
            (
                r#"[foreach 1 as $x (0; limit(2; (([1,2] as [$k] ?// [$_,$k] | $k), 3, 4)); if . == 1 then error("e") else . end)]"#,
                "null",
                "[2]",
            ),
            (
                r#"[foreach 1 as $x (0; limit(1; (([1,2,3] as [$k] ?// [$_,$k] ?// [$_,$_,$k] | $k), 4)); if . <= 2 then error("e") else . end)]"#,
                "null",
                "[3]",
            ),
        ])?;
        Ok(())
    })
}

#[test]
fn a_large_flat_computed_key_pattern_evaluates_iteratively_without_blowing_stack() {
    big(|| {
        let fields = repeat(r#"("a"):$x,"#, 3999).concat(r#"("a"):$x"#);
        let query = &*format!("{{a:1}} as {{{}}} | $x", fields);
        assert!(run_filter(query, "null", true)? == "1");
        let branched = &*format!("{{a:1,b:2}} as {{(\"a\",\"b\"):$k,{}}} | [$k,$x]", fields);
        assert!(run_filter(&*format!("[{}]", branched), "null", true)? == "[[1,1],[2,1]]");
        Ok(())
    })
}

#[test]
fn a_fault_right_after_the_last_value_a_cutoff_wants_is_never_raised() {
    big(|| {
        check_eval([
            (r#"first(.[(0, error("x")):])"#, "[1,2,3]", "[1,2,3]"),
            ("[label $f | first(.[(0, break $f):])]", "[1,2]", "[[1,2]]"),
            (
                r#"first(JOIN(({"1": 2}, error("x")); 1; tostring))"#,
                "null",
                "[1,2]",
            ),
            (
                r#"first(JOIN({"1": 2}; 1; tostring; (., error("x"))))"#,
                "null",
                "[1,2]",
            ),
            (
                r#"first(JOIN({"1": 2}; 1; tostring; repeat(range(1; infinite))))"#,
                "null",
                "1",
            ),
            (r#"first({a:1} as {(repeat("a")):$x} | $x)"#, "null", "1"),
            (
                r#"first(foreach 1 as $i ((0, error("x")); .))"#,
                "null",
                "0",
            ),
            (
                r#"limit(1; reduce 1 as $i ((0, error("x")); .))"#,
                "null",
                "0",
            ),
            (r#"first(until((true, error("x")); .))"#, "1", "1"),
            (
                r#"map_values(.[(0, error("x")):])"#,
                r#"{"a":[1,2]}"#,
                r#"{"a":[1,2]}"#,
            ),
            (
                r#"walk(if type == "array" then .[(0, error("x")):] else . end)"#,
                r#"{"a":[1,2]}"#,
                r#"{"a":[1,2]}"#,
            ),
        ])?;
        Ok(())
    })
}
