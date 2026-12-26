//! Ported from `apps/bcsv/bcsv_tests.blood`.
use super::support::*;

#[test]
fn a_delimiter_that_is_the_quote_or_a_line_break_is_refused() -> Res<()> {
    assert_eq!(delim_or(","), 44_u8);
    assert_eq!(delim_or("tab"), 9_u8);
    assert_eq!(delim_or("\""), 0_u8);
    assert_eq!(delim_or("\n"), 0_u8);
    assert_eq!(delim_or("\r"), 0_u8);
    assert_eq!(delim_or(",,"), 0_u8);
    Ok(())
}

#[test]
fn a_number_token_is_a_column_and_a_digit_prefixed_name_is_a_header() -> Res<()> {
    let opts = Options::RFC4180;
    let data = "1st,total\n".as_bytes();
    let hdr = spans_of(data);
    let by_name = cols_or("1st", data, &hdr, opts);
    assert!(by_name.len() == 1 && by_name[0] == 0);
    let by_number = cols_or("2", data, &hdr, opts);
    assert!(by_number.len() == 1 && by_number[0] == 1);
    assert_eq!(cols_or("0", data, &hdr, opts)[0], 999);
    assert_eq!(cols_or("missing", data, &hdr, opts)[0], 999);
    Ok(())
}

#[test]
fn a_slice_window_rejects_the_rows_before_its_start_without_subtracting_below_zero() -> Res<()> {
    // The old guard did idx - start before idx >= start, trapping on row 0 for --start 1.
    assert!(!in_window(0, 1, Some(2)));
    assert!(in_window(1, 1, Some(2)));
    assert!(in_window(2, 1, Some(2)));
    assert!(!in_window(3, 1, Some(2)));
    assert!(in_window(0, 0, None));
    assert!(in_window(9, 0, None));
    assert!(!in_window(0, 0, Some(0)));
    assert!(in_window(1, 1, Some(usize::MAX)));
    assert!(!in_window(0, 1, Some(usize::MAX)));
    Ok(())
}

#[test]
fn slice_fast_skip_does_not_overflow_when_start_len_exceeds_u64_max() -> Res<()> {
    let data = "h\na\nb\nc\n".as_bytes();
    let max_s = "18446744073709551615";
    assert_eq!(
        run_stream_text(&words!["slice", "--start", "1", "--len", max_s, "-"], data)?,
        "h\nb\nc\n"
    );
    assert_eq!(
        run_stream_chunked(
            &words!["slice", "--start", "1", "--len", max_s, "-"],
            data,
            4
        )?,
        "h\nb\nc\n"
    );
    assert_eq!(
        run_stream_chunked(
            &words!["slice", "--start", "1", "--len", max_s, "-"],
            data,
            2
        )?,
        "h\nb\nc\n"
    );
    assert_eq!(
        run_stream_text(&words!["slice", "--start", "0", "--len", max_s, "-"], data)?,
        "h\na\nb\nc\n"
    );
    assert_eq!(
        run_stream_text(&words!["slice", "--start", max_s, "--len", "1", "-"], data)?,
        "h\n"
    );
    assert_eq!(
        run_stream_text(
            &words!["slice", "--start", max_s, "--len", max_s, "-"],
            data
        )?,
        "h\n"
    );
    assert_eq!(
        run_stream_text(
            &words!["--no-headers", "slice", "--start", "1", "--len", max_s, "-"],
            "a\nb\nc\n"
        )?,
        "b\nc\n"
    );
    Ok(())
}

#[test]
fn repeated_headers_are_preserved_deterministically_without_collisions() -> Res<()> {
    let opts = Options::RFC4180;
    let data = "a,b,a,c\n".as_bytes();
    let hdr = spans_of(data);
    let names = distinct_names(data, &hdr, &opts)?;
    assert_eq!(names.len(), 4);
    assert!(names[0] == "a" && names[1] == "b" && names[2] == "a_2" && names[3] == "c");
    let data2 = "a,a,a_2\n".as_bytes();
    let n2 = distinct_names(data2, &spans_of(data2), &opts)?;
    assert!(n2.len() == 3 && n2[0] == "a" && n2[1] == "a_3" && n2[2] == "a_2");
    Ok(())
}

#[test]
fn an_escaped_header_and_its_unescaped_spelling_disambiguate_cleanly() -> Res<()> {
    let opts = Options::RFC4180;
    let data = "\"a\"\"b\",x,a\"b\n".as_bytes();
    let hdr: Vec<csv::FieldSpan> = vec![
        csv::FieldSpan {
            start: 1,
            end: 5,
            quoting: Quoting::Escaped,
        },
        csv::FieldSpan {
            start: 7,
            end: 8,
            quoting: Quoting::Plain,
        },
        csv::FieldSpan {
            start: 9,
            end: 12,
            quoting: Quoting::Plain,
        },
    ];
    let names = distinct_names(data, &hdr, &opts)?;
    assert_eq!(names.len(), 3);
    assert!(names[0] == "a\"b" && names[1] == "x" && names[2] == "a\"b_2");
    Ok(())
}

#[test]
fn a_wide_header_row_is_disambiguated_in_one_pass_not_in_its_square() -> Res<()> {
    let opts = Options::RFC4180;
    let mut text: Vec<u8> = Vec::<u8>::with_capacity(40000);
    for i in 0..4000 {
        if i > 0 {
            text.push(44_u8);
        }
        push_str(&mut text, "c");
        push_num(&mut text, i % 2000);
    }
    text.push(10_u8);
    {
        let v = &text;
        let hdr = spans_of(v);
        let names = distinct_names(v, &hdr, &opts)?;
        assert_eq!(names.len(), 4000);
        assert!(names[0] == "c0" && names[2000] == "c0_2" && names[3999] == "c1999_2");
    }
    Ok(())
}

#[test]
fn a_non_utf_8_header_reports_invalidutf8_with_1_based_line_number() -> Res<()> {
    let opts = Options::RFC4180;
    let raw: Vec<u8> = vec![0xff_u8, 44_u8, 97_u8, 44_u8, 97_u8, 10_u8];
    {
        let v = &raw;
        let hdr = spans_of(v);
        let got_line: usize = match (|| -> Result<_, Fault> {
            let _ = distinct_names(v, &hdr, &opts)?;
            Ok(0)
        })() {
            Ok(x) => x,
            Err(Fault::Utf8 { line, byte }) => {
                assert_eq!(byte, 1);
                line
            }
            Err(e) => panic!("{e}"),
        };
        assert_eq!(got_line, 1);
    }
    Ok(())
}

#[test]
fn ends_option_parsing_so_dash_prefixed_arguments_and_files_stay_literal() -> Res<()> {
    match parse_ok(&words!["count", "--", "-weird.csv"]) {
        Some(o) => {
            assert!(matches!(o.action, Act::Run(Command::Count)));
            assert!(display(&o.input) == "-weird.csv" && !is_stdin(&o.input));
            assert_eq!(o.args.len(), 0);
        }
        None => {
            panic!("not reached");
        }
    }
    match parse_ok(&words!["filter", "--", "score", "==", "-5", "--file.csv"]) {
        Some(o) => {
            assert!(matches!(o.action, Act::Run(Command::Filter)));
            assert_eq!(o.args.len(), 3);
            assert!(o.args[0] == "score" && o.args[1] == "==" && o.args[2] == "-5");
            assert!(display(&o.input) == "--file.csv" && !is_stdin(&o.input));
        }
        None => {
            panic!("not reached");
        }
    }
    assert!(parse_ok(&words!["count", "-unknown.csv"]).is_none());
    assert!(parse_ok(&words!["--no-headers", "to-json", "--", "-in.csv"]).is_some());
    Ok(())
}

#[test]
fn filter_matches_exact_substring_numeric_lexical_and_escaped_values_and_rejects_bad_ops() -> Res<()>
{
    let opts = Options::RFC4180;
    let data = "alice,10,\"hi \"\"world\"\"\"\nbob,-3,plain\n".as_bytes();
    let mut spans = vec![];
    let r1 = csv::parse_row(data, 0, &opts, 1, &mut spans)?;
    let next_at = match r1 {
        Some(row) => {
            assert!(row_matches(data, &spans, 0, opts, "==", "alice"));
            assert!(!row_matches(data, &spans, 0, opts, "!=", "alice"));
            assert!(row_matches(data, &spans, 0, opts, "contains", "lic"));
            // Numeric 10 > 2 (unlike lexical "10" < "2").
            assert!(row_matches(data, &spans, 1, opts, ">", "2"));
            assert!(!row_matches(data, &spans, 1, opts, "<", "2"));
            // Lexical fallback when non-numeric.
            assert!(row_matches(data, &spans, 0, opts, "<", "bob"));
            assert!(!row_matches(data, &spans, 0, opts, ">", "bob"));
            // Escaped quotes unescape before comparing.
            assert!(row_matches(data, &spans, 2, opts, "==", "hi \"world\""));
            assert!(row_matches(data, &spans, 2, opts, "contains", "\"world\""));
            row.next
        }
        None => {
            panic!("not reached");
        }
    };
    let r2 = csv::parse_row(data, next_at, &opts, 2, &mut spans)?;
    match r2 {
        Some(row) => {
            assert!(row_matches(data, &spans, 1, opts, "<", "0"));
            assert!(row_matches(data, &spans, 1, opts, ">", "-10"));
            let _ = row;
        }
        None => {
            panic!("not reached");
        }
    }
    assert!(parse_ok(&words!["filter", "1", "~=", "x", "f.csv"]).is_none());
    Ok(())
}

#[test]
fn no_headers_keeps_the_first_row_as_data_and_skips_header_lookup() -> Res<()> {
    let opts = Options::RFC4180;
    let parsed = parse_ok(&words!["--no-headers", "to-json", "f.csv"]);
    match parsed {
        Some(o) => {
            assert!(!o.headers);
            let mut hdr = vec![];
            let data = "1,2\n3,4\n".as_bytes();
            let cur = read_header(&o, data, &mut hdr)?;
            assert_eq!(cur.at, 0);
            assert_eq!(cur.line, 1);
            assert_eq!(hdr.len(), 0);
            assert_eq!(distinct_names(data, &hdr, &opts)?.len(), 0);
            {
                let disk = tempfile::tempdir().unwrap();
                {
                    let mut host = Fake::new(Stdio::Null, Jobs::StreamOnly);
                    host.root = Some(disk.path().to_owned());
                    write_file(disk_path(&host, "f.csv"), "1,2\n3,4\n")?;
                    assert_eq!(
                        exec_words(&mut host, &words!["--no-headers", "to-json", "f.csv"]),
                        0_u8
                    );
                }
            }
        }
        None => {
            panic!("not reached");
        }
    }
    let with_bom = parse_ok(&words!["--no-headers", "--bom", "count", "f.csv"]);
    match with_bom {
        Some(o) => {
            let mut hdr = vec![];
            let data: Vec<u8> = vec![0xef_u8, 0xbb_u8, 0xbf_u8, 97_u8, 44_u8, 98_u8, 10_u8];
            {
                let cur = read_header(&o, data.as_ref(), &mut hdr)?;
                assert_eq!(cur.at, 3);
                assert_eq!(hdr.len(), 0);
            }
        }
        None => {
            panic!("not reached");
        }
    }
    Ok(())
}

#[test]
fn push_json_escapes_controls_and_passes_valid_utf_8() -> Res<()> {
    assert_eq!(json_of("hi".as_ref()), Some("\"hi\"".to_owned()));
    assert_eq!(
        json_of("a\"b\\c\n\r\t\x08\x0c".as_ref()),
        Some("\"a\\\"b\\\\c\\n\\r\\t\\b\\f\"".to_owned())
    );
    let ctrl: Vec<u8> = vec![0_u8, 0x1f_u8, 0x7f_u8];
    assert_eq!(
        json_of(ctrl.as_ref()),
        Some("\"\\u0000\\u001f\x7f\"".to_owned())
    );
    assert_eq!(
        json_of("café 日本語 🚀".as_ref()),
        Some("\"café 日本語 🚀\"".to_owned())
    );
    Ok(())
}

#[test]
fn push_json_rejects_invalid_utf_8_without_emitting_raw_bytes() -> Res<()> {
    let bad_ff: Vec<u8> = vec![0xff_u8];
    let stray_cont: Vec<u8> = vec![0x61_u8, 0x80_u8, 0x62_u8];
    let trunc2: Vec<u8> = vec![0xc3_u8];
    let trunc3: Vec<u8> = vec![0xe2_u8, 0x82_u8];
    let trunc4: Vec<u8> = vec![0xf0_u8, 0x9f_u8, 0x98_u8];
    let overlong2: Vec<u8> = vec![0xc0_u8, 0xaf_u8];
    let overlong3: Vec<u8> = vec![0xe0_u8, 0x80_u8, 0xaf_u8];
    let surrogate: Vec<u8> = vec![0xed_u8, 0xa0_u8, 0x80_u8];
    let too_high: Vec<u8> = vec![0xf4_u8, 0x90_u8, 0x80_u8, 0x80_u8];
    {
        assert!(json_of(bad_ff.as_ref()).is_none());
        assert!(json_of(stray_cont.as_ref()).is_none());
        assert!(json_of(trunc2.as_ref()).is_none());
        assert!(json_of(trunc3.as_ref()).is_none());
        assert!(json_of(trunc4.as_ref()).is_none());
        assert!(json_of(overlong2.as_ref()).is_none());
        assert!(json_of(overlong3.as_ref()).is_none());
        assert!(json_of(surrogate.as_ref()).is_none());
        assert!(json_of(too_high.as_ref()).is_none());
    }
    Ok(())
}

#[test]
fn exec_words_supports_h_v_rejects_invalid_utf_8_in_json_modes_handles_missing_files_and_quiet_epipe()
-> Res<()> {
    assert!(matches!(parse_words(&words!["-h"])?.action, Act::Help));
    assert!(matches!(parse_words(&words!["--help"])?.action, Act::Help));
    assert!(matches!(parse_words(&words!["-V"])?.action, Act::Version));
    assert!(matches!(
        parse_words(&words!["--version"])?.action,
        Act::Version
    ));
    {
        let mut host = Fake::new(Stdio::Null, Jobs::StreamOnly);
        let root = fresh_dir("exec")?;
        let good = format!("{root}/good.csv");
        let bad_val = format!("{root}/bad_val.csv");
        let bad_hdr = format!("{root}/bad_hdr.csv");
        let bad_esc = format!("{root}/bad_esc.csv");
        write_file(disk_path(&host, &good), "name,score\nalice,10\n")?;
        // name,val\nalice,\xff\n
        write_file(
            &bad_val,
            [
                110_u8, 97_u8, 109_u8, 101_u8, 44_u8, 118_u8, 97_u8, 108_u8, 10_u8, 97_u8, 44_u8,
                0xff_u8, 10_u8,
            ],
        )?;
        // \xff,val\n1,2\n
        write_file(
            &bad_hdr,
            [0xff_u8, 44_u8, 118_u8, 10_u8, 49_u8, 44_u8, 50_u8, 10_u8],
        )?;
        // k\n"a""\xff"\n
        write_file(
            &bad_esc,
            [
                107_u8, 10_u8, 34_u8, 97_u8, 34_u8, 34_u8, 0xff_u8, 34_u8, 10_u8,
            ],
        )?;
        assert_eq!(exec_words(&mut host, &words!["-h"]), 0_u8);
        assert_eq!(exec_words(&mut host, &words!["--help"]), 0_u8);
        assert_eq!(exec_words(&mut host, &words!["-V"]), 0_u8);
        assert_eq!(exec_words(&mut host, &words!["--version"]), 0_u8);
        assert_eq!(exec_words(&mut host, &words!["count", good.clone()]), 0_u8);
        assert_eq!(
            exec_words(&mut host, &words!["to-json", good.clone()]),
            0_u8
        );
        assert_eq!(exec_words(&mut host, &words!["dump", good.clone()]), 0_u8);
        // Non-JSON commands stay byte-transparent on non-UTF-8 CSV.
        assert_eq!(
            exec_words(&mut host, &words!["count", bad_val.clone()]),
            0_u8
        );
        assert_eq!(
            exec_words(&mut host, &words!["to-tsv", bad_val.clone()]),
            0_u8
        );
        // JSON commands refuse malformed UTF-8 cleanly with exit 2.
        assert_eq!(
            exec_words(&mut host, &words!["to-json", bad_val.clone()]),
            2_u8
        );
        assert_eq!(
            exec_words(&mut host, &words!["dump", bad_val.clone()]),
            2_u8
        );
        assert_eq!(
            exec_words(&mut host, &words!["to-json", bad_hdr.clone()]),
            2_u8
        );
        assert_eq!(
            exec_words(&mut host, &words!["to-json", bad_esc.clone()]),
            2_u8
        );
        // Extra positional arguments, unknown commands, and missing files exit 2.
        assert_eq!(
            exec_words(&mut host, &words!["count", "extra", good.clone()]),
            2_u8
        );
        assert_eq!(exec_words(&mut host, &words!["nope", good.clone()]), 2_u8);
        assert_eq!(
            exec_words(&mut host, &words!["count", format!("{root}/missing.csv")]),
            2_u8
        );
    }
    {
        let mut host = Fake::new(Stdio::BrokenPipe, Jobs::StreamOnly);
        assert_eq!(exec_words(&mut host, &words!["-h"]), 0_u8);
        assert_eq!(exec_words(&mut host, &words!["-V"]), 0_u8);
    }
    {
        let mut host = Fake::new(Stdio::Full, Jobs::StreamOnly);
        assert_eq!(exec_words(&mut host, &words!["-V"]), 2_u8);
    }
    Ok(())
}

#[test]
fn lone_reads_stdin_while_reads_literal_file_named() -> Res<()> {
    let s1 = parse_words(&words!["count", "-"])?;
    assert!(display(&s1.input) == "-" && matches!(s1.input, Input::Stdin));
    let s2 = parse_words(&words!["count", "--", "-"])?;
    assert!(display(&s2.input) == "-" && !is_stdin(&s2.input));
    assert!(matches!(
        parse_words(&words!["count", "-", "--no-headers"])?.input,
        Input::Stdin
    ));
    assert!(matches!(
        parse_words(&words!["count", "-", "--"])?.input,
        Input::Stdin
    ));
    assert!(matches!(
        parse_words(&words!["filter", "col", "==", "-", "-"])?.input,
        Input::Stdin
    ));
    assert!(!is_stdin(
        &parse_words(&words!["filter", "col", "==", "-", "--", "-"])?.input
    ));
    assert!(matches!(
        parse_words(&words!["count", "-d", "-", "-"])?.input,
        Input::Stdin
    ));
    assert!(!is_stdin(
        &parse_words(&words!["count", "-d", "-", "--", "-"])?.input
    ));
    assert!(matches!(
        parse_words(&words!["count", "-dd", "-"])?.input,
        Input::Stdin
    ));
    assert!(!is_stdin(&parse_words(&words!["--", "count", "-"])?.input));
    {
        let disk = tempfile::tempdir().unwrap();
        {
            let mut host = Fake::new(Stdio::Capture, Jobs::StreamOnly);
            host.root = Some(disk.path().to_owned());
            host.feed("a,b\n1,2\n");
            assert_eq!(exec_words(&mut host, &words!["count", "-"]), 0_u8);
            assert_eq!(host.stdout_text()?, "1\t2\n");
            assert_eq!(exec_words(&mut host, &words!["count", "--", "-"]), 2_u8);
            host.out.clear();
            write_file(disk_path(&host, "-"), "x,y,z\n1,2,3\n4,5,6\n")?;
            assert_eq!(exec_words(&mut host, &words!["count", "--", "-"]), 0_u8);
            assert_eq!(host.stdout_text()?, "2\t3\n");
            host.feed(b"a,b\n1,\xff\n");
            assert_eq!(exec_words(&mut host, &words!["count", "-"]), 0_u8);
            host.feed(b"a,b\n1,\xff\n");
            assert_eq!(exec_words(&mut host, &words!["to-json", "-"]), 2_u8);
        }
        {
            let mut host = Fake::new(Stdio::BrokenPipeStdin, Jobs::StreamOnly);
            host.root = Some(disk.path().to_owned());
            assert_eq!(exec_words(&mut host, &words!["count", "-"]), 2_u8);
        }
    }
    Ok(())
}

#[test]
fn a_stdin_filter_needs_only_stdio_and_processes_the_final_unterminated_record() -> Res<()> {
    {
        let mut host = Fake::new(Stdio::Capture, Jobs::StreamOnly);
        host.feed("id,k\n1,3\n2,-7");
        let o = parse_words(&words!["filter", "k", "==", "-7", "-"])?;
        assert_eq!(run_stdin(&mut host, o)?, 0);
        assert_eq!(host.stdout_text()?, "id,k\n2,-7\n");
    }
    Ok(())
}

#[test]
fn field_scans_agree_across_word_tail_and_long_field_boundaries() -> Res<()> {
    let mut data: [u8; 66] = [0xff_u8; 66];
    assert!(!has_any(&data[1..1], b',', b'\n', b'\r'));
    for end in 2..67 {
        assert!(!has_any(&data[1..end], b',', b'\n', b'\r'));
        data[end - 1] = b'\r';
        assert!(has_any(&data[1..end], b',', b'\n', b'\r'));
        assert!(!has_any(&data[1..end], b'\t', b'"', b'"'));
        data[end - 1] = b'"';
        assert!(has_any(&data[1..end], b'\t', b'"', b'"'));
        assert!(has_any(&data[1..end], b'"', b'"', b'"'));
        data[end - 1] = 0xff
    }
    Ok(())
}

#[test]
fn carry_free_swar_handles_comma_minus_in_to_tsv_and_newline_vtab_in_to_json() -> Res<()> {
    {
        let mut host = Fake::new(Stdio::Null, Jobs::StreamOnly);
        let root = fresh_dir("swar_edges")?;
        let p_tsv = format!("{root}/neg.csv");
        let p_vt = format!("{root}/vtab.csv");
        // Repeat enough rows to exceed the 64-byte fast-path threshold, with ",-" across every alignment.
        let mut b: Vec<u8> = Vec::<u8>::with_capacity(512);
        push_str(&mut b, "a,b,c,d\n");
        for i in 0..8 {
            push_num(&mut b, i);
            push_str(&mut b, ",-1,-23,-456\n")
        }
        {
            let v = &b;
            let got = run_stream_text(&words!["to-tsv", "-"], v)?;
            assert!(got.starts_with("a\tb\tc\td\n0\t-1\t-23\t-456\n"));
            assert!(!got.contains(","));
        }
        let mut vt: Vec<u8> = Vec::<u8>::with_capacity(256);
        push_str(&mut vt, "k,v\n");
        for _i in 0..10 {
            push_str(&mut vt, "row,ok\n")
        }
        vt.push(0x0b_u8);
        push_str(&mut vt, ",after\n");
        {
            let vv = &vt;
            let got_json = run_stream_text(&words!["to-json", "-"], vv)?;
            assert!(got_json.contains("\"k\":\"\\u000b\",\"v\":\"after\""));
            let got_dump = run_stream_text(&words!["dump", "-"], vv)?;
            assert!(got_dump.contains("[\"\\u000b\",\"after\"]"));
        }
        write_file(&p_tsv, &b)?;
        write_file(&p_vt, &vt)?;
        assert_eq!(
            exec_words(&mut host, &words!["to-tsv", p_tsv.clone()]),
            0_u8
        );
        assert_eq!(
            exec_words(&mut host, &words!["to-json", p_vt.clone()]),
            0_u8
        );
        assert_eq!(exec_words(&mut host, &words!["dump", p_vt.clone()]), 0_u8);
    }
    Ok(())
}

#[test]
fn streaming_handles_chunk_boundaries_past_256_kib_including_split_quotes_crlf_and_trailing_errors()
-> Res<()> {
    {
        let mut host = Fake::new(Stdio::Null, Jobs::StreamOnly);
        let root = fresh_dir("stream_256k")?;
        let path = format!("{root}/big.csv");
        let mut b: Vec<u8> = Vec::<u8>::with_capacity(300000);
        push_str(&mut b, "id,val\n");
        let mut r = 0;
        while b.len() < 262130 {
            push_num(&mut b, r);
            push_str(&mut b, ",plain_value_abcdef\n");
            r += 1;
        }
        // Span a multiline escaped-quote record right across byte 262,144 (IN_CHUNK).
        push_str(
            &mut b,
            "999999,\"line1\nwith \"\"escaped\"\" quote spanning 256k boundary\nline3\"\r\n",
        );
        // Also place a CRLF and plain rows after the boundary.
        for j in 0..16 {
            push_num(&mut b, 1000000 + j);
            push_str(&mut b, ",tail\r\n")
        }
        write_file(&path, &b)?;
        assert_eq!(exec_words(&mut host, &words!["count", path.clone()]), 0_u8);
        assert_eq!(
            exec_words(&mut host, &words!["headers", path.clone()]),
            0_u8
        );
        assert_eq!(
            exec_words(&mut host, &words!["select", "2,1", path.clone()]),
            0_u8
        );
        assert_eq!(
            exec_words(
                &mut host,
                &words!["filter", "val", "contains", "escaped", path.clone()]
            ),
            0_u8
        );
        assert_eq!(
            exec_words(
                &mut host,
                &words!["filter", "val", "contains", "\"escaped\"", path.clone()]
            ),
            0_u8
        );
        assert_eq!(
            exec_words(
                &mut host,
                &words!["slice", "--start", "0", "--len", "5", path.clone()]
            ),
            0_u8
        );
        assert_eq!(exec_words(&mut host, &words!["to-tsv", path.clone()]), 0_u8);
        assert_eq!(
            exec_words(&mut host, &words!["to-json", path.clone()]),
            0_u8
        );
        assert_eq!(exec_words(&mut host, &words!["dump", path.clone()]), 0_u8);
        // Trailing syntax error past 256 KiB is rejected even by `slice --start 0 --len 1`.
        let bad = format!("{root}/bad_tail.csv");
        let mut bb: Vec<u8> = Vec::<u8>::with_capacity(270000);
        push_str(&mut bb, "a,b\n");
        while bb.len() < 262200 {
            push_str(&mut bb, "1,2\n")
        }
        push_str(&mut bb, "3,\"unclosed\n");
        write_file(&bad, &bb)?;
        assert_eq!(exec_words(&mut host, &words!["count", bad.clone()]), 2_u8);
        assert_eq!(
            exec_words(
                &mut host,
                &words!["slice", "--start", "0", "--len", "1", bad.clone()]
            ),
            2_u8
        );
        // Header-only file with invalid UTF-8 header exits 0 in to-json (0 data rows).
        let hdr_only = format!("{root}/hdr_only.csv");
        write_file(&hdr_only, [0xff_u8, 44_u8, 97_u8, 10_u8])?;
        assert_eq!(
            exec_words(&mut host, &words!["to-json", hdr_only.clone()]),
            0_u8
        );
    }
    Ok(())
}

#[test]
fn parse_i64_range_matches_signed_64_bit_decimal_boundaries() -> Res<()> {
    assert_eq!(parse_int("0".as_bytes()), Some(0_i64));
    assert_eq!(parse_int("+42".as_bytes()), Some(42_i64));
    assert_eq!(parse_int("-42".as_bytes()), Some(-42_i64));
    assert_eq!(
        parse_int("9223372036854775807".as_bytes()),
        Some(9223372036854775807_i64)
    );
    assert_eq!(
        parse_int("-9223372036854775808".as_bytes()),
        Some(-9223372036854775808_i64)
    );
    assert!(parse_int("9223372036854775808".as_bytes()).is_none());
    assert!(parse_int("-9223372036854775809".as_bytes()).is_none());
    assert!(parse_int("".as_bytes()).is_none());
    assert!(parse_int("-".as_bytes()).is_none());
    assert!(parse_int("12x".as_bytes()).is_none());
    Ok(())
}

#[test]
fn filter_contains_empty_string_matches_empty_fields_and_blank_header_rows_are_preserved() -> Res<()>
{
    let opts = Options::RFC4180;
    let data = ",x\n\"\",y\nfoo,z\n".as_bytes();
    let mut spans = vec![];
    let r1 = csv::parse_row(data, 0, &opts, 1, &mut spans)?;
    assert!(r1.is_some());
    assert!(row_matches(data, &spans, 0, opts, "contains", ""));
    // Out-of-range missing column is treated as empty and also contains "".
    assert!(row_matches(data, &spans, 5, opts, "contains", ""));
    {
        let root = fresh_dir("parity2")?;
        // Exercise emit_filter_fast (> 64 bytes) with empty fields and contains "".
        let fast_f = format!("{root}/fast_empty.csv");
        let mut fb: Vec<u8> = Vec::<u8>::new();
        push_str(&mut fb, "a,b\n");
        for _i in 0..8 {
            push_str(&mut fb, ",0123456789abcdef\n")
        }
        push_str(&mut fb, "foo,0123456789abcdef\n");
        let fast_want = text(&fb)?;
        write_file(&fast_f, &fb)?;
        let cap_out = run_stream_text(
            &words!["filter", "a", "contains", "", fast_f.clone()],
            &fast_want,
        )?;
        assert_eq!(cap_out, fast_want);
        // Blank first row `\n` is preserved (not conflated with empty input `""`).
        let tsv_blank = run_stream_text(&words!["to-tsv", "-"], "\na,b\n")?;
        let tsv_empty = run_stream_text(&words!["to-tsv", "-"], "")?;
        assert_eq!(tsv_blank, "\na\tb\n");
        assert_eq!(tsv_empty.len(), 0);
    }
    Ok(())
}

#[test]
fn quoted_count_and_slice_via_noopsink_and_cross_namespace_csv_for_each_row_preserve_exact_rows_and_lines()
-> Res<()> {
    let mut b = Vec::<u8>::with_capacity(2048);
    push_str(&mut b, "id,note\n");
    for i in 0..32 {
        push_num(&mut b, i);
        push_str(&mut b, ",\"line1\r\nwith \"\"quote\"\" #");
        push_num(&mut b, i);
        push_str(&mut b, "\"\n")
    }
    let text = text(&b)?;
    let mut seen = 0;
    let mut esc_fields = 0;
    csv::for_each_row::<csv::Error>(text.as_bytes(), &Options::RFC4180, |r, fields| {
        assert!(r.fields == 2 && fields.len() == 2);
        if fields[1].quoting == Quoting::Escaped {
            esc_fields += 1;
        }
        seen += 1;
        Ok(())
    })?;
    assert!(seen == 33 && esc_fields == 32);
    let cnt_str = run_stream_text(&words!["count", "-"], &text)?;
    let slc_str = run_stream_text(&words!["slice", "--start", "10", "--len", "2", "-"], &text)?;
    assert_eq!(cnt_str, "32\t2\n");
    assert!(slc_str.starts_with(
        "id,note\n10,\"line1\r\nwith \"\"quote\"\" #10\"\n11,\"line1\r\nwith \"\"quote\"\" #11\"\n"
    ));
    Ok(())
}

#[test]
fn one_column_select_emits_quoted_empty_record_across_64b_slow_path_64b_fast_path_blank_rows_and_ragged_rows()
-> Res<()> {
    // 1. < 64 B input with leading empty field, `""`, ragged missing col 3, and blank row.
    let slow_in = ",Portland\n\"\",Seattle\n\nAlice,Boston\n";
    let out_c1 = run_stream_text(&words!["--no-headers", "select", "1", "-"], slow_in)?;
    let out_c3 = run_stream_text(
        &words!["--no-headers", "select", "3", "-"],
        "a,b,x\nc\n\nd,e\n",
    )?;
    let dump_c1 = run_stream_text(&words!["--no-headers", "dump", "-"], &out_c1)?;
    assert_eq!(out_c1, "\"\"\n\"\"\n\"\"\nAlice\n");
    assert_eq!(out_c3, "x\n\"\"\n\"\"\n\"\"\n");
    assert_eq!(dump_c1, "[\"\"]\n[\"\"]\n[\"\"]\n[\"Alice\"]\n");
    // 2. >= 64 B input with empty col 1, ragged missing col 3, and blank line.
    let mut fast_in = Vec::<u8>::with_capacity(256);
    let mut want_f1 = Vec::<u8>::with_capacity(128);
    let mut want_f3 = Vec::<u8>::with_capacity(128);
    for i in 0..8 {
        if (i % 3) == 0 {
            push_str(&mut fast_in, "Alice,Seattle,OR\n");
            push_str(&mut want_f1, "Alice\n");
            push_str(&mut want_f3, "OR\n")
        } else if (i % 3) == 1 {
            push_str(&mut fast_in, ",Portland\n");
            push_str(&mut want_f1, "\"\"\n");
            push_str(&mut want_f3, "\"\"\n")
        } else {
            push_str(&mut fast_in, "Bob,Austin\n\n");
            push_str(&mut want_f1, "Bob\n\"\"\n");
            push_str(&mut want_f3, "\"\"\n\"\"\n")
        }
    }
    let got_f1 = run_stream_text(&words!["--no-headers", "select", "1", "-"], &fast_in)?;
    let got_f3 = run_stream_text(&words!["--no-headers", "select", "3", "-"], &fast_in)?;
    assert!(fast_in.len() >= 64);
    assert_eq!(got_f1.as_bytes(), want_f1);
    assert_eq!(got_f3.as_bytes(), want_f3);
    Ok(())
}

#[test]
fn filter_accepts_negative_and_dash_prefixed_values_and_omits_file_for_piped_stdin() -> Res<()> {
    let f1 = parse_words(&words!["filter", "v", ">", "-7", "f.csv"])?;
    assert!(
        (matches!(f1.action, Act::Run(Command::Filter)))
            && f1.args[0] == "v"
            && f1.args[1] == ">"
            && f1.args[2] == "-7"
    );
    assert!(display(&f1.input) == "f.csv" && !is_stdin(&f1.input));
    let f2 = parse_words(&words!["filter", "v", "==", "-5", "f.csv"])?;
    assert!(f2.args[2] == "-5" && display(&f2.input) == "f.csv" && !is_stdin(&f2.input));
    let f3 = parse_words(&words!["filter", "k", "==", "-h", "f.csv"])?;
    assert!(
        (matches!(f3.action, Act::Run(Command::Filter)))
            && f3.args[2] == "-h"
            && display(&f3.input) == "f.csv"
    );
    let f4 = parse_words(&words!["filter", "v", ">", "-7", "-"])?;
    assert!(f4.args[2] == "-7" && display(&f4.input) == "-" && matches!(f4.input, Input::Stdin));
    let f5 = parse_words(&words!["filter", "v", ">", "-7", "--", "-"])?;
    assert!(f5.args[2] == "-7" && display(&f5.input) == "-" && !is_stdin(&f5.input));
    let f6 = parse_words(&words!["filter", "k", "==", "-d", "-"])?;
    assert!(f6.args[2] == "-d" && display(&f6.input) == "-" && matches!(f6.input, Input::Stdin));
    let f7 = parse_words(&words!["filter", "v", ">", "-7", "--no-headers", "f.csv"])?;
    assert!(!f7.headers && f7.args[2] == "-7" && display(&f7.input) == "f.csv");
    // Piped stdin without explicit `-`.
    let p1 = parse_words(&words!["count"])?;
    assert!((matches!(p1.action, Act::Run(Command::Count))) && matches!(p1.input, Input::Implicit));
    let p2 = parse_words(&words!["filter", "v", ">", "2"])?;
    assert!(
        (matches!(p2.action, Act::Run(Command::Filter)))
            && p2.args[2] == "2"
            && matches!(p2.input, Input::Implicit)
    );
    let p3 = parse_words(&words!["filter", "v", ">", "-7"])?;
    assert!(p3.args[2] == "-7" && matches!(p3.input, Input::Implicit));
    let p4 = parse_words(&words!["select", "1,2"])?;
    assert!(
        (matches!(p4.action, Act::Run(Command::Select)))
            && p4.args[0] == "1,2"
            && matches!(p4.input, Input::Implicit)
    );
    let p5 = parse_words(&words!["headers"])?;
    assert!(
        (matches!(p5.action, Act::Run(Command::Headers))) && matches!(p5.input, Input::Implicit)
    );
    let p6 = parse_words(&words!["filter", "k", "==", "--", "-7"])?;
    assert!(p6.args[2] == "-7" && matches!(p6.input, Input::Implicit));
    let p7 = parse_words(&words!["filter", "k", "==", "--", "--", "f.csv"])?;
    assert!(p7.args[2] == "--" && display(&p7.input) == "f.csv" && !is_stdin(&p7.input));
    // `-h` outside the filter <VAL> slot still triggers help.
    assert!(matches!(
        parse_words(&words!["filter", "-h"])?.action,
        Act::Help
    ));
    assert!(matches!(
        parse_words(&words!["filter", "v", ">", "-7", "-h"])?.action,
        Act::Help
    ));
    // `headers --no-headers` and bad invocations return specific diagnostic reasons.
    match usage_err(&words!["headers", "--no-headers", "f.csv"]) {
        Some(value) => {
            assert!(value.contains("--no-headers"));
        }
        None => {
            panic!("not reached");
        }
    }
    match usage_err(&words![]) {
        Some(value) => {
            assert!(value.contains("missing command"));
        }
        None => {
            panic!("not reached");
        }
    }
    match usage_err(&words!["nope", "f.csv"]) {
        Some(value) => {
            assert!(value.contains("unknown command"));
        }
        None => {
            panic!("not reached");
        }
    }
    {
        let disk = tempfile::tempdir().unwrap();
        {
            let mut host = Fake::new(Stdio::Capture, Jobs::StreamOnly);
            host.root = Some(disk.path().to_owned());
            host.feed("a,b\n1,2\n");
            assert_eq!(exec_words(&mut host, &words!["count"]), 0_u8);
            assert_eq!(host.stdout_text()?, "1\t2\n");
        }
    }
    Ok(())
}

#[test]
fn filter_numeric_comparison_handles_floats_large_i64_rejects_non_numeric_cells_and_keeps_lexical_dates()
-> Res<()> {
    let opts = Options::RFC4180;
    let data = "2.5,10.2,-5.0,1e3,abc,-,inf,nan,,9007199254740993,2026-01-15\n".as_bytes();
    let mut spans = vec![];
    let _ = csv::parse_row(data, 0, &opts, 1, &mut spans)?;
    // Float & scientific comparisons.
    let w2 = Number::parse("2.5".as_bytes());
    assert!(w2.is_some());
    assert!(!row_matches(data, &spans, 0, opts, ">", "2.5"));
    assert!(row_matches(data, &spans, 1, opts, ">", "2.5"));
    assert!(row_matches(data, &spans, 0, opts, "<", "10.2"));
    assert!(row_matches(data, &spans, 2, opts, "<", "-4.5"));
    assert!(row_matches(data, &spans, 2, opts, ">", "-6"));
    assert!(!row_matches(data, &spans, 2, opts, ">", "-5"));
    assert!(!row_matches(data, &spans, 2, opts, "<", "-5"));
    assert!(row_matches(data, &spans, 3, opts, ">", "999"));
    assert!(!row_matches(data, &spans, 3, opts, ">", "1000.0"));
    // Non-numeric / non-finite / empty cells NEVER match numeric `>` or `<`.
    for col in [4, 5, 6, 7, 8] {
        assert!(!row_matches(data, &spans, col, opts, ">", "0"));
        assert!(!row_matches(data, &spans, col, opts, "<", "0"));
        assert!(!row_matches(data, &spans, col, opts, ">", "-999"));
        assert!(!row_matches(data, &spans, col, opts, "<", "999"));
    }
    assert!(Number::parse("inf".as_bytes()).is_none());
    assert!(Number::parse("nan".as_bytes()).is_none());
    assert!(Number::parse("1e500".as_bytes()).is_none());
    // Exact 64-bit integer precision vs float `2^53`.
    assert!(row_matches(
        data,
        &spans,
        9,
        opts,
        ">",
        "9007199254740992.0"
    ));
    assert!(!row_matches(
        data,
        &spans,
        9,
        opts,
        "<",
        "9007199254740992.0"
    ));
    // Non-numeric target (ISO date) still uses lexicographic comparison.
    assert!(Number::parse("2026-01-01".as_bytes()).is_none());
    assert!(row_matches(data, &spans, 10, opts, ">", "2026-01-01"));
    assert!(row_matches(data, &spans, 10, opts, "<", "2026-02-01"));
    Ok(())
}

#[test]
fn out_of_range_column_indexes_exit_2_and_select_preserves_spaced_header_names() -> Res<()> {
    let opts = Options::RFC4180;
    let spaced = " a ,b, \n".as_bytes();
    let hdr = spans_of(spaced);
    // Exact match with spaces wins before trimming; ` b` trims to `b` when no exact match exists.
    let c_exact = resolve_cols(" a , b, ", spaced, &hdr, Some(hdr.len()), true, opts)?;
    assert!(c_exact.len() == 3 && c_exact[0] == 0 && c_exact[1] == 1 && c_exact[2] == 2);
    // Out-of-range index fails.
    assert_eq!(cols_or("4", spaced, &hdr, opts)[0], 999);
    assert_eq!(cols_or("99", spaced, &hdr, opts)[0], 999);
    {
        let disk = tempfile::tempdir().unwrap();
        {
            let mut host = Fake::new(Stdio::Null, Jobs::StreamOnly);
            host.root = Some(disk.path().to_owned());
            write_file(disk_path(&host, "two.csv"), "a,b\n1,2\n")?;
            assert_eq!(
                exec_words(&mut host, &words!["select", "99", "two.csv"]),
                2_u8
            );
            assert_eq!(
                exec_words(&mut host, &words!["select", "3", "two.csv"]),
                2_u8
            );
            assert_eq!(
                exec_words(&mut host, &words!["filter", "99", "==", "1", "two.csv"]),
                2_u8
            );
            assert_eq!(
                exec_words(
                    &mut host,
                    &words!["--no-headers", "select", "99", "two.csv"]
                ),
                2_u8
            );
            assert_eq!(
                exec_words(
                    &mut host,
                    &words!["--no-headers", "filter", "3", "==", "1", "two.csv"]
                ),
                2_u8
            );
            assert_eq!(
                exec_words(&mut host, &words!["--no-headers", "select", "a", "two.csv"]),
                2_u8
            );
            assert_eq!(
                exec_words(&mut host, &words!["select", "2", "two.csv"]),
                0_u8
            );
            assert_eq!(
                exec_words(&mut host, &words!["--no-headers", "select", "2", "two.csv"]),
                0_u8
            );
        }
    }
    Ok(())
}

#[test]
fn filter_and_handle_floats_negative_numbers_large_i64_and_reject_non_numeric_cells() -> Res<()> {
    let opts = Options::RFC4180;
    let data = "9.5,10,99.5,500,500.01,-12.5,abc,nan,inf,,9007199254740993\n".as_bytes();
    let mut spans = vec![];
    let _ = csv::parse_row(data, 0, &opts, 1, &mut spans)?;
    // Classic string-compare traps: "9.5" > "10" and "abc" > "10" MUST be false!
    assert!(!row_matches(data, &spans, 0, opts, ">", "10"));
    assert!(row_matches(data, &spans, 0, opts, "<", "10"));
    assert!(!row_matches(data, &spans, 6, opts, ">", "10"));
    assert!(!row_matches(data, &spans, 6, opts, ">=", "10"));
    assert!(!row_matches(data, &spans, 6, opts, "<=", "10"));
    // Inclusive >= and <= on decimals and integers.
    let _w99 = Number::parse("99.5".as_bytes());
    assert!(row_matches(data, &spans, 2, opts, ">=", "99.5"));
    assert!(row_matches(data, &spans, 2, opts, "<=", "99.5"));
    assert!(!row_matches(data, &spans, 2, opts, ">", "99.5"));
    assert!(!row_matches(data, &spans, 2, opts, "<", "99.5"));
    assert!(row_matches(data, &spans, 3, opts, ">=", "500"));
    assert!(row_matches(data, &spans, 4, opts, ">", "500"));
    assert!(row_matches(data, &spans, 5, opts, "<=", "-12.5"));
    assert!(row_matches(data, &spans, 5, opts, ">=", "-12.5"));
    // Non-numeric / nan / inf / empty NEVER match any numeric ordering op.
    for col in [6, 7, 8, 9] {
        for op in [">", "<", ">=", "<="] {
            assert!(!row_matches(data, &spans, col, opts, op, "0"));
            assert!(!row_matches(data, &spans, col, opts, op, "99.5"));
        }
    }
    // Exact >53-bit i64 precision preserved with >= and <=.
    assert!(row_matches(
        data,
        &spans,
        10,
        opts,
        ">=",
        "9007199254740993"
    ));
    assert!(row_matches(
        data,
        &spans,
        10,
        opts,
        "<=",
        "9007199254740993"
    ));
    assert!(!row_matches(
        data,
        &spans,
        10,
        opts,
        "<=",
        "9007199254740992"
    ));
    // End-to-end CRLF fast path (>= 64 B) with float filter `amount < 99.5` and `>= 500`.
    let mut big = Vec::<u8>::with_capacity(256);
    push_str(
        &mut big,
        "id,amount\r\n1,9.5\r\n2,99.49\r\n3,99.5\r\n4,500\r\n5,500.5\r\n6,abc\r\n7,10.25\r\n8,1200.0\r\n",
    );
    {
        let got_lt = run_stream_text(&words!["filter", "amount", "<", "99.5", "-"], &big)?;
        assert_eq!(got_lt, "id,amount\n1,9.5\n2,99.49\n7,10.25\n");
        let got_ge = run_stream_text(&words!["filter", "amount", ">=", "500", "-"], &big)?;
        assert_eq!(got_ge, "id,amount\n4,500\n5,500.5\n8,1200.0\n");
    }
    Ok(())
}

#[test]
fn actionable_1_line_errors_for_bad_column_select_0_select_99_bad_filter_op_and_negative_slice()
-> Res<()> {
    let opts = Options::RFC4180;
    let data = "a,b,c\n1,2,3\n".as_bytes();
    let hdr = spans_of(data);
    let e_name = match (|| -> Result<_, Fault> {
        let _ = resolve_cols("foo", data, &hdr, Some(3), true, opts)?;
        Ok(String::new())
    })() {
        Ok(x) => x,
        Err(Fault::Usage(msg)) => msg,
        Err(e) => panic!("{e}"),
    };
    assert!(e_name == "no column named 'foo'" && !e_name.contains("\n"));
    let e_zero = match (|| -> Result<_, Fault> {
        let _ = resolve_cols("0", data, &hdr, Some(3), true, opts)?;
        Ok(String::new())
    })() {
        Ok(x) => x,
        Err(Fault::Usage(msg)) => msg,
        Err(e) => panic!("{e}"),
    };
    assert!(e_zero.contains("1-based") && !e_zero.contains("\n"));
    let e_oob = match (|| -> Result<_, Fault> {
        let _ = resolve_cols("99", data, &hdr, Some(3), true, opts)?;
        Ok(String::new())
    })() {
        Ok(x) => x,
        Err(Fault::Usage(msg)) => msg,
        Err(e) => panic!("{e}"),
    };
    assert!(e_oob == "column index 99 out of range (1..=3)" && !e_oob.contains("\n"));
    let e_op = match (|| -> Result<_, Fault> {
        let _ = Op::parse("~=")?;
        Ok(String::new())
    })() {
        Ok(x) => x,
        Err(Fault::Usage(msg)) => msg,
        Err(e) => panic!("{e}"),
    };
    assert!(
        e_op.contains("unknown operator '~='")
            && e_op.contains(">=")
            && e_op.contains("<=")
            && !e_op.contains("\n")
    );
    match usage_err(&words!["slice", "--start", "-1", "f.csv"]) {
        Some(value) => {
            assert!(value.contains("non-negative") && !value.contains("\n"));
        }
        None => {
            panic!("not reached");
        }
    }
    match usage_err(&words!["slice", "--len", "-5", "f.csv"]) {
        Some(value) => {
            assert!(value.contains("non-negative") && !value.contains("\n"));
        }
        None => {
            panic!("not reached");
        }
    }
    match usage_err(&words!["slice", "--start=-2", "f.csv"]) {
        Some(value) => {
            assert!(value.contains("non-negative") && !value.contains("\n"));
        }
        None => {
            panic!("not reached");
        }
    }
    // Empty file rejects out-of-range select index with exit 2.
    {
        let disk = tempfile::tempdir().unwrap();
        {
            let mut host = Fake::new(Stdio::Null, Jobs::StreamOnly);
            host.root = Some(disk.path().to_owned());
            write_file(disk_path(&host, "empty.csv"), "")?;
            assert_eq!(
                exec_words(&mut host, &words!["select", "1", "empty.csv"]),
                2_u8
            );
        }
    }
    Ok(())
}

#[test]
fn to_json_preserves_duplicate_headers_and_ragged_extra_fields_and_skips_blank_lines_on_slow_and_fast_paths()
-> Res<()> {
    // Slow path (< 64 B): duplicate header `a,b,a`, blank line, quoted empty `""`, ragged extra columns.
    let small = "a,b,a\n1,2,3\n\n4,5,6,7,8\n9\n\"\"\n".as_bytes();
    let got_small = run_stream_text(&words!["to-json", "-"], small)?;
    let want_small = "{\"a\":\"1\",\"b\":\"2\",\"a_2\":\"3\"}\n{\"a\":\"4\",\"b\":\"5\",\"a_2\":\"6\",\"_extra_1\":\"7\",\"_extra_2\":\"8\"}\n{\"a\":\"9\",\"b\":\"\",\"a_2\":\"\"}\n{\"a\":\"\",\"b\":\"\",\"a_2\":\"\"}\n";
    assert_eq!(got_small, want_small);
    // Header collision avoidance for both `_2` and `_extra_1`.
    let col = "a,a,a_2,_extra_1\n1,2,3,4,5\n".as_bytes();
    let got_col = run_stream_text(&words!["to-json", "-"], col)?;
    assert_eq!(
        got_col,
        "{\"a\":\"1\",\"a_3\":\"2\",\"a_2\":\"3\",\"_extra_1\":\"4\",\"_extra_2\":\"5\"}\n"
    );
    // Fast path (>= 64 B, CRLF, valid UTF-8, blank CRLF lines, ragged extra fields, duplicate header).
    let mut fast = Vec::<u8>::with_capacity(512);
    push_str(
        &mut fast,
        "k,k\r\ncafé,naïve\r\n\r\n東京,大阪,extra_a,extra_b\r\nshort_only\r\n",
    );
    push_str(
        &mut fast,
        "pad01234567890123456789,pad01234567890123456789\r\n",
    );
    {
        let got_fast = run_stream_text(&words!["to-json", "-"], &fast)?;
        let mut want = Vec::<u8>::new();
        push_str(&mut want, "{\"k\":\"café\",\"k_2\":\"naïve\"}\n");
        push_str(
            &mut want,
            "{\"k\":\"東京\",\"k_2\":\"大阪\",\"_extra_1\":\"extra_a\",\"_extra_2\":\"extra_b\"}\n",
        );
        push_str(&mut want, "{\"k\":\"short_only\",\"k_2\":\"\"}\n");
        push_str(
            &mut want,
            "{\"k\":\"pad01234567890123456789\",\"k_2\":\"pad01234567890123456789\"}\n",
        );
        assert_eq!(got_fast, (text(&(want)).unwrap()));
        // `dump` still preserves blank lines as `[]\n` even on CRLF fast path!
        let got_dump = run_stream_text(&words!["dump", "-"], &fast)?;
        assert!(got_dump.contains("\n[]\n"));
    }
    Ok(())
}

#[test]
fn utf_8_bom_is_stripped_by_default_bom_is_accepted_and_keep_bom_preserves_raw_bytes() -> Res<()> {
    let mut raw = Vec::<u8>::new();
    raw.push(0xef_u8);
    raw.push(0xbb_u8);
    raw.push(0xbf_u8);
    push_str(&mut raw, "a,b\n1,2\n");
    {
        let v = &raw;
        // Default strips BOM so `select a` works without passing `--bom`!
        assert_eq!(run_stream_text(&words!["select", "a", "-"], v)?, "a\n1\n");
        assert_eq!(
            run_stream_text(&words!["--bom", "select", "a", "-"], v)?,
            "a\n1\n"
        );
        assert_eq!(
            run_stream_text(&words!["to-json", "-"], v)?,
            "{\"a\":\"1\",\"b\":\"2\"}\n"
        );
        // `--keep-bom` keeps raw `\xef\xbb\xbfa`, so `select a` reports missing column.
        let keep_failed: bool = match (|| -> Result<_, Fault> {
            let _ = run_stream_text(&words!["--keep-bom", "select", "a", "-"], v)?;
            Ok(false)
        })() {
            Ok(x) => x,
            Err(Fault::Usage(msg)) => msg == "no column named 'a'",
            Err(e) => return Err(e),
        };
        assert!(keep_failed);
    }
    Ok(())
}

#[test]
fn implicit_stdin_works_for_all_commands_and_rejects_interactive_tty_without_explicit() -> Res<()> {
    let mut cmds: Vec<Vec<OsString>> = vec![];
    cmds.push(words!["count"].to_vec());
    cmds.push(words!["headers"].to_vec());
    cmds.push(words!["select", "1"].to_vec());
    cmds.push(words!["filter", "1", "==", "1"].to_vec());
    cmds.push(words!["slice", "--start", "0", "--len", "1"].to_vec());
    cmds.push(words!["to-tsv"].to_vec());
    cmds.push(words!["to-json"].to_vec());
    cmds.push(words!["dump"].to_vec());
    for ci in 0..cmds.len() {
        let words = cmds[ci].clone();
        let o = parse_words(&words)?;
        assert!(matches!(o.input, Input::Implicit));
        {
            let disk = tempfile::tempdir().unwrap();
            {
                let mut host = Fake::new(Stdio::Capture, Jobs::StreamOnly);
                host.root = Some(disk.path().to_owned());
                host.feed("a,b\n1,2\n");
                assert_eq!(exec_words(&mut host, &words), 0_u8);
                assert!(!host.out.clone().is_empty());
                host.set_tty(true);
                assert_eq!(exec_words(&mut host, &words), 2_u8);
            }
        }
    }
    // Explicit `-` is allowed even when stdin reports TTY.
    {
        let disk = tempfile::tempdir().unwrap();
        {
            let mut host = Fake::new(Stdio::Capture, Jobs::StreamOnly);
            host.root = Some(disk.path().to_owned());
            host.set_tty(true);
            assert_eq!(exec_words(&mut host, &words!["count", "-"]), 0_u8);
        }
    }
    Ok(())
}

#[test]
fn lenient_vs_strict_quoting_handles_trailing_text_and_bare_quotes_consistently_in_bcsv() -> Res<()>
{
    let data = "a,b\n\"ab\"cd,x\"y\n".as_bytes();
    let got_dump = run_stream_text(&words!["dump", "-"], data)?;
    assert_eq!(got_dump, "[\"a\",\"b\"]\n[\"\\\"ab\\\"cd\",\"x\\\"y\"]\n");
    assert_eq!(run_stream_text(&words!["count", "-"], data)?, "1\t2\n");
    {
        let disk = tempfile::tempdir().unwrap();
        {
            let mut host = Fake::new(Stdio::Null, Jobs::StreamOnly);
            host.root = Some(disk.path().to_owned());
            write_file(disk_path(&host, "trail.csv"), "a,b\n1,2\n\"ab\"cd,3\n")?;
            write_file(disk_path(&host, "bare.csv"), "a,b\n1,2\nx\"y,3\n")?;
            assert_eq!(exec_words(&mut host, &words!["count", "trail.csv"]), 0_u8);
            assert_eq!(exec_words(&mut host, &words!["count", "bare.csv"]), 0_u8);
            assert_eq!(
                exec_words(&mut host, &words!["--strict", "count", "trail.csv"]),
                2_u8
            );
            assert_eq!(
                exec_words(&mut host, &words!["--strict", "count", "bare.csv"]),
                2_u8
            );
        }
    }
    Ok(())
}

#[test]
fn invalid_utf_8_reports_exact_1_based_line_numbers_in_to_json_and_dump_including_multiline_and_post_fast_path_rows()
-> Res<()> {
    // 1. Plain row 4 (past >= 64 B valid UTF-8 fast-path prefix!).
    let mut b1 = Vec::<u8>::new();
    push_str(
        &mut b1,
        "k,v\ncafé_01234567890123456789,ok1\ncafé_01234567890123456789,ok2\nbad,",
    );
    b1.push(0xff_u8);
    b1.push(10_u8);
    {
        let v = &b1;
        let ln_json: usize = match (|| -> Result<_, Fault> {
            let _ = run_stream_text(&words!["to-json", "-"], v)?;
            Ok(0)
        })() {
            Ok(x) => x,
            Err(Fault::Utf8 { line, byte }) => {
                assert_eq!(byte, 1);
                line
            }
            Err(e) => return Err(e),
        };
        assert_eq!(ln_json, 4);
        let ln_dump: usize = match (|| -> Result<_, Fault> {
            let _ = run_stream_text(&words!["dump", "-"], v)?;
            Ok(0)
        })() {
            Ok(x) => x,
            Err(Fault::Utf8 { line, byte }) => {
                assert_eq!(byte, 1);
                line
            }
            Err(e) => return Err(e),
        };
        assert_eq!(ln_dump, 4);
    }
    // 2. Multiline quoted/escaped field with invalid UTF-8 on line 4 inside row starting on line 2.
    let mut b2 = Vec::<u8>::new();
    push_str(&mut b2, "k\n\"line2\n\"\"line3\"\"\nxy");
    b2.push(0x80_u8);
    push_str(&mut b2, "\"\n");
    {
        let ln_ml: usize = match (|| -> Result<_, Fault> {
            let _ = run_stream_text(&words!["to-json", "-"], &b2)?;
            Ok(0)
        })() {
            Ok(x) => x,
            Err(Fault::Utf8 { line, .. }) => line,
            Err(e) => return Err(e),
        };
        assert_eq!(ln_ml, 4);
    }
    // 3. Multiline header with invalid UTF-8 on line 2.
    let mut b3 = Vec::<u8>::new();
    push_str(&mut b3, "\"h1\n");
    b3.push(0xff_u8);
    push_str(&mut b3, "\",b\n1,2\n");
    {
        let ln_h: usize = match (|| -> Result<_, Fault> {
            let _ = run_stream_text(&words!["to-json", "-"], &b3)?;
            Ok(0)
        })() {
            Ok(x) => x,
            Err(Fault::Utf8 { line, .. }) => line,
            Err(e) => return Err(e),
        };
        assert_eq!(ln_h, 2);
    }
    Ok(())
}

#[test]
fn select_remaps_validated_lf_spans_clears_missing_slots_and_rolls_partial_rows_back() -> Res<()> {
    let mut data = Vec::<u8>::new();
    let mut expected = Vec::<u8>::new();
    push_str(&mut data, "id;city;note\n");
    push_str(&mut expected, "note;id;city;note\n");
    for _i in 0..12 {
        push_str(
            &mut data,
            "1;'Oslo';'two;\nlines ''ok'''\n2;Paris\n3;;''\n\n",
        );
        push_str(
            &mut expected,
            "'two;\nlines ''ok''';1;Oslo;'two;\nlines ''ok'''\n;2;Paris;\n;3;;\n;;;\n",
        )
    }
    push_str(&mut data, "4;Berlin;'end;here'\r\n5;Rome;tail");
    push_str(
        &mut expected,
        "'end;here';4;Berlin;'end;here'\ntail;5;Rome;tail\n",
    );
    for size in [1, 64, 95, 129, 257, 65536] {
        let words = words![
            "--strict",
            "-d",
            ";",
            "-q",
            "'",
            "select",
            "note,id,city,note"
        ]
        .to_vec();
        let got = run_stream_chunked(&words, &data, size)?;
        assert_eq!(got.as_bytes(), expected);
    }
    Ok(())
}

#[test]
fn select_recognizes_a_quoted_field_starting_at_a_simd_boundary_with_no_separator_in_its_block()
-> Res<()> {
    let wide = "0123456789012345678901234567890123456789012345678901234567890123";
    let input = format!("a,b\n\"{wide}\",1\n\"\",2\n\"{wide}\",3\n\"\",4\n");
    assert_eq!(
        run_stream_text(&words!["select", "b,a,b"], &input)?,
        format!("b,a,b\n1,{wide},1\n2,,2\n3,{wide},3\n4,,4\n")
    );
    assert_eq!(
        run_stream_text(&words!["select", "a"], &input)?,
        format!("a\n{wide}\n\"\"\n{wide}\n\"\"\n")
    );
    Ok(())
}

#[test]
fn select_protects_only_the_leading_copy_of_a_repeated_comment_field() -> Res<()> {
    let input = "id,note\n#skip\n1,\"#first\"\n2,\"#two\nlines\"\n3,\"\"\n";
    for size in [1, 65536] {
        assert_eq!(
            run_stream_chunked(
                &words!["--comment", "#", "select", "note,id,note"],
                input,
                size
            )?,
            "note,id,note\n\"#first\",1,#first\n\"#two\nlines\",2,\"#two\nlines\"\n,3,\n"
        );
    }
    Ok(())
}

#[test]
fn reordered_select_skips_unrequested_plain_blocks_and_reports_a_late_strict_quote_error() -> Res<()>
{
    let mut input = Vec::<u8>::new();
    push_str(&mut input, "id,skip,tail\n");
    let mut expected = Vec::<u8>::new();
    push_str(&mut expected, "tail,id\n");
    for _i in 0..8 {
        push_str(
            &mut input,
            "1,abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz,ok\n",
        );
        push_str(&mut expected, "ok,1\n")
    }
    let got = run_stream_text(&words!["select", "tail,id"], &input)?;
    assert_eq!(got.as_bytes(), expected);
    push_str(&mut input, "2,bad\"quote,broken\n");
    for _i in 0..16 {
        push_str(&mut input, "3,x,y\n")
    }
    for size in [1, 65536] {
        let line = match (|| -> Result<_, Fault> {
            let _ = run_stream_chunked(&words!["--strict", "select", "tail,id"], &input, size)?;
            Ok(0)
        })() {
            Ok(x) => x,
            Err(Fault::Csv(csv::Error {
                problem: csv::Problem::BareQuote,
                line,
                ..
            })) => line,
            Err(e) => return Err(e),
        };
        assert_eq!(line, 10);
    }
    Ok(())
}

#[test]
fn crlf_fast_paths_normalize_to_lf_bare_cr_falls_back_safely_and_sparse_late_column_select_matches()
-> Res<()> {
    let mut crlf = Vec::<u8>::with_capacity(512);
    push_str(&mut crlf, "a,b,c\r\n");
    for i in 0..16 {
        push_num(&mut crlf, i);
        push_str(&mut crlf, ",val_xyz,tail\r\n")
    }
    // Add a bare CR record at the end so bare-CR fallback is exercised in the same buffer.
    push_str(&mut crlf, "99,bare,cr\r100,last,ok\r\n");
    {
        let v = &crlf;
        assert_eq!(run_stream_text(&words!["count", "-"], v)?, "18\t3\n");
        let tsv = run_stream_text(&words!["to-tsv", "-"], v)?;
        assert!(!tsv.contains("\r") && tsv.contains("99\tbare\tcr\n100\tlast\tok\n"));
        let slc = run_stream_text(&words!["slice", "--start", "15", "--len", "3", "-"], v)?;
        assert_eq!(slc, "a,b,c\n15,val_xyz,tail\n99,bare,cr\n100,last,ok\n");
        let sel = run_stream_text(&words!["select", "3,1,3", "-"], v)?;
        assert!(
            sel.starts_with("c,a,c\ntail,0,tail\n")
                && sel.contains("cr,99,cr\n")
                && !sel.contains("\r")
        );
    }
    // Valid UTF-8 with ASCII delimiter passes dump; splitting inside UTF-8 via 0xc3 delimiter fails BadUtf8.
    let mut hi = Vec::<u8>::new();
    for _i in 0..8 {
        push_str(&mut hi, "café_0123456789\n")
    }
    {
        let v = &hi;
        let ok_dump = run_stream_text(&words!["dump", "-"], v)?;
        assert!(ok_dump.contains("\"café_0123456789\""));
        let mut o = parse_words(&words!["dump", "-"])?;
        o.dialect.delimiter = 0xc3_u8;
        let mut st = stream_new(o);
        let rejected: bool = {
            let mut host = Fake::new(Stdio::Null, Jobs::StreamOnly);
            match (|| -> Result<_, Fault> {
                st.feed(&mut host, v.as_ref())?;
                st.end(&mut host)?;
                Ok(false)
            })() {
                Ok(x) => x,
                Err(Fault::Utf8 { .. }) => true,
                Err(e) => return Err(e),
            }
        };
        assert!(rejected);
    }
    Ok(())
}

#[test]
fn streamreader_chunked_parity_across_1_2_3_7_17_64_512_65536_byte_chunks_for_all_commands()
-> Res<()> {
    let mut raw = Vec::<u8>::with_capacity(2048);
    // Leading UTF-8 BOM + CRLF + quoted newlines + escaped quotes + blank lines + ragged rows + UTF-8 + no trailing NL
    raw.push(0xef_u8);
    raw.push(0xbb_u8);
    raw.push(0xbf_u8);
    push_str(&mut raw, "id,name,score,note,id\r\n");
    push_str(
        &mut raw,
        "1,\"Smith, Alice\",98.5,\"line1\r\nwith \"\"escaped\"\"\nline3\",x1\r\n",
    );
    push_str(&mut raw, "\r\n");
    push_str(&mut raw, "2,Bob,-4.25,\"\",x2,extra_col\n");
    push_str(&mut raw, "3,café,100\r\n");
    push_str(
        &mut raw,
        "4,bare_cr,12.0,ok,x4\r5,日本語,55.5,\"trailing\tquote\"\"end\"\"\",x5",
    );
    let data = &raw;
    let mut cmds: Vec<Vec<OsString>> = vec![];
    cmds.push(words!["count", "-"].to_vec());
    cmds.push(words!["--no-headers", "count", "-"].to_vec());
    cmds.push(words!["headers", "-"].to_vec());
    cmds.push(words!["select", "2,4", "-"].to_vec());
    cmds.push(words!["select", "5,1,3,1", "-"].to_vec());
    cmds.push(words!["select", "2", "-"].to_vec());
    cmds.push(words!["--no-headers", "select", "1,3", "-"].to_vec());
    cmds.push(words!["filter", "score", ">", "50", "-"].to_vec());
    cmds.push(words!["filter", "note", "contains", "\"escaped\"", "-"].to_vec());
    cmds.push(words!["filter", "note", "==", "", "-"].to_vec());
    cmds.push(words!["--no-headers", "filter", "3", "<=", "55.5", "-"].to_vec());
    cmds.push(words!["slice", "--start", "1", "--len", "3", "-"].to_vec());
    cmds.push(words!["--no-headers", "slice", "--start", "0", "--len", "2", "-"].to_vec());
    cmds.push(words!["to-tsv", "-"].to_vec());
    cmds.push(words!["--no-headers", "to-tsv", "-"].to_vec());
    cmds.push(words!["to-json", "-"].to_vec());
    cmds.push(words!["--no-headers", "to-json", "-"].to_vec());
    cmds.push(words!["dump", "-"].to_vec());
    let sizes: [usize; 8] = [1, 2, 3, 7, 17, 64, 512, 65536];
    for ci in 0..cmds.len() {
        let words = cmds[ci].clone();
        let want = run_stream_text(&words, data)?;
        for si in 0..8 {
            let got = run_stream_chunked(&words, data, sizes[si])?;
            assert_eq!(got, want);
        }
    }
    Ok(())
}

#[test]
fn streamreader_64_kib_boundary_splits_crlf_multiline_quoted_fields_and_trailing_errors_cleanly()
-> Res<()> {
    let mut b = Vec::<u8>::with_capacity(140000);
    push_str(&mut b, "id,name,score,note\r\n");
    let mut i = 0;
    // Land a CRLF pair and multiline escaped-quote row squarely across 65,536 (IN_CHUNK).
    while b.len() < 65520 {
        push_num(&mut b, i);
        push_str(&mut b, ",plain_row,42.5,payload_0123456789\r\n");
        i += 1;
    }
    push_str(
        &mut b,
        "777777,\"Span, Quote\",99.9,\"across\r\n64KiB \"\"boundary\"\"\nend\"\r\n",
    );
    let mut j = 0;
    while b.len() < 131200 {
        push_num(&mut b, 800000 + j);
        push_str(&mut b, ",after_row,10.0,tail_payload_012345\r\n");
        j += 1;
    }
    let data = &b;
    let expected_rows = i + 1 + j;
    let cnt_whole = run_stream_text(&words!["count", "-"], data)?;
    let cnt_64k = run_stream_chunked(&words!["count", "-"], data, 65536)?;
    let cnt_4k = run_stream_chunked(&words!["count", "-"], data, 4096)?;
    assert_eq!(cnt_whole, format!("{expected_rows}\t4\n"));
    assert!(cnt_64k == cnt_whole && cnt_4k == cnt_whole);
    let flt_whole = run_stream_text(
        &words!["filter", "note", "contains", "\"boundary\"", "-"],
        data,
    )?;
    let flt_64k = run_stream_chunked(
        &words!["filter", "note", "contains", "\"boundary\"", "-"],
        data,
        65536,
    )?;
    assert_eq!(flt_64k, flt_whole);
    assert_eq!(
        flt_64k,
        "id,name,score,note\n777777,\"Span, Quote\",99.9,\"across\r\n64KiB \"\"boundary\"\"\nend\"\n"
    );
    let sel_whole = run_stream_text(&words!["select", "name,score", "-"], data)?;
    let sel_64k = run_stream_chunked(&words!["select", "name,score", "-"], data, 65536)?;
    assert_eq!(sel_64k, sel_whole);
    let tsv_whole = run_stream_text(&words!["to-tsv", "-"], data)?;
    let tsv_64k = run_stream_chunked(&words!["to-tsv", "-"], data, 65536)?;
    assert_eq!(tsv_64k, tsv_whole);
    let jsn_whole = run_stream_text(&words!["to-json", "-"], data)?;
    let jsn_64k = run_stream_chunked(&words!["to-json", "-"], data, 65536)?;
    assert_eq!(jsn_64k, jsn_whole);
    let dmp_whole = run_stream_text(&words!["dump", "-"], data)?;
    let dmp_64k = run_stream_chunked(&words!["dump", "-"], data, 65536)?;
    assert_eq!(dmp_64k, dmp_whole);
    // Error offset and line parity across 64 KiB boundary (including BOM offset shift!).
    let mut bad = Vec::<u8>::with_capacity(70000);
    bad.push(0xef_u8);
    bad.push(0xbb_u8);
    bad.push(0xbf_u8);
    push_str(&mut bad, "a,b\n");
    while bad.len() < 65600 {
        push_str(&mut bad, "1,2\n")
    }
    push_str(&mut bad, "3,\"unclosed_past_64k\n");
    let bv = &bad;
    let e_whole: (usize, usize) = match (|| -> Result<_, Fault> {
        let _ = run_stream_text(&words!["count", "-"], bv)?;
        Ok((0, 0))
    })() {
        Ok(x) => x,
        Err(Fault::Csv(csv::Error {
            problem: csv::Problem::UnclosedQuote,
            line,
            offset,
            ..
        })) => (line, offset),
        Err(e) => return Err(e),
    };
    let e_64k: (usize, usize) = match (|| -> Result<_, Fault> {
        let _ = run_stream_chunked(&words!["count", "-"], bv, 65536)?;
        Ok((0, 0))
    })() {
        Ok(x) => x,
        Err(Fault::Csv(csv::Error {
            problem: csv::Problem::UnclosedQuote,
            line,
            offset,
            ..
        })) => (line, offset),
        Err(e) => return Err(e),
    };
    let e_4k: (usize, usize) = match (|| -> Result<_, Fault> {
        let _ = run_stream_chunked(&words!["count", "-"], bv, 4096)?;
        Ok((0, 0))
    })() {
        Ok(x) => x,
        Err(Fault::Csv(csv::Error {
            problem: csv::Problem::UnclosedQuote,
            line,
            offset,
            ..
        })) => (line, offset),
        Err(e) => return Err(e),
    };
    assert!(e_whole.0 > 10000 && e_64k == e_whole && e_4k == e_whole);
    Ok(())
}

#[test]
fn the_start_and_len_belong_to_slice_and_are_refused_by_every_other_command() -> Res<()> {
    assert_eq!(
        cmd_message(&words!["count", "--start", "1", "f.csv"]),
        "'--start' and '--len' only apply to 'slice'"
    );
    assert_eq!(
        cmd_message(&words!["to-json", "--len", "2", "f.csv"]),
        "'--start' and '--len' only apply to 'slice'"
    );
    assert!(cmd_refused(&words!["headers", "--start", "1"]));
    assert!(cmd_refused(&words!["select", "1", "--len", "1", "f.csv"]));
    assert!(cmd_refused(&words![
        "filter", "a", "==", "1", "--start", "0", "--len", "3"
    ]));
    assert!(cmd_refused(&words!["to-tsv", "--len", "1"]));
    assert!(cmd_refused(&words!["dump", "--start", "2"]));
    assert!(!cmd_refused(&words![
        "slice", "--start", "1", "--len", "2", "f.csv"
    ]));
    assert!(!cmd_refused(&words!["slice", "--start", "0", "f.csv"]));
    assert!(!cmd_refused(&words!["count", "f.csv"]));
    Ok(())
}

#[test]
fn a_start_of_zero_is_still_a_slice_window_the_other_commands_refuse() -> Res<()> {
    // The flag was accepted and ignored; a start of 0 reads as "no window", so the check tracks
    // whether --start was written at all rather than comparing its value.
    assert_eq!(
        cmd_message(&words!["count", "--start", "0", "f.csv"]),
        "'--start' and '--len' only apply to 'slice'"
    );
    assert!(cmd_refused(&words!["headers", "--start=0", "f.csv"]));
    assert!(cmd_refused(&words!["to-tsv", "--start", "0"]));
    assert!(cmd_refused(&words!["select", "1", "--start", "0", "f.csv"]));
    assert!(!cmd_refused(&words!["slice", "--start", "0", "f.csv"]));
    assert!(!cmd_refused(&words![
        "slice", "--start", "0", "--len", "0", "f.csv"
    ]));
    Ok(())
}

#[test]
fn help_and_version_print_the_one_version_constant() -> Res<()> {
    let text = cli::HELP.to_owned();
    assert!(text.starts_with(&format!("{TOOL} {VERSION_TRIPLE}")));
    assert!(text.contains(&format!("hcsv {VERSION_TRIPLE}")));
    assert!(text.contains("Usage: hcsv [OPTIONS] COMMAND [ARGS] [FILE]"));
    assert_eq!(VERSION_TRIPLE, env!("CARGO_PKG_VERSION"));
    Ok(())
}

#[test]
fn the_start_len_are_refused_inside_parse_words_before_any_file_open_or_tty_probe() -> Res<()> {
    // The refusal is parse-time, not dispatch-time: parse_words itself carries the one line.
    assert_eq!(
        words_message(&words!["count", "--start", "0", "missing.csv"]),
        "'--start' and '--len' only apply to 'slice'"
    );
    assert_eq!(
        words_message(&words!["count", "--start", "0"]),
        "'--start' and '--len' only apply to 'slice'"
    );
    assert_eq!(
        words_message(&words!["to-json", "--len", "2", "f.csv"]),
        "'--start' and '--len' only apply to 'slice'"
    );
    assert_eq!(words_message(&words!["slice", "--start", "0", "f.csv"]), "");
    // A TTY stdin with a window but the wrong verb refuses before `Stdio.is_tty(0)` would say
    // "no input file": the slice line wins and nothing is read.
    {
        let mut host = Fake::new(Stdio::Capture, Jobs::StreamOnly);
        host.set_tty(true);
        assert_eq!(
            exec_words(&mut host, &words!["count", "--start", "0"]),
            2_u8
        );
        assert_eq!(
            host.stderr_text()?,
            "hcsv: '--start' and '--len' only apply to 'slice'\n"
        );
        assert_eq!(host.input.len(), 0);
    }
    // A missing file refuses with the slice line, never the file system's `not_found`: the exit
    // happens before `Fs.open` is ever reached.
    {
        let mut host = Fake::new(Stdio::Capture, Jobs::StreamOnly);
        assert_eq!(
            exec_words(
                &mut host,
                &words!["count", "--start", "0", "/nonexistent/bcsv/missing.csv"]
            ),
            2_u8
        );
        let err = host.stderr_text()?;
        assert_eq!(err, "hcsv: '--start' and '--len' only apply to 'slice'\n");
        assert!(!err.contains("not_found"));
    }
    Ok(())
}

#[test]
fn custom_quoting_and_comments_work_across_every_command_and_one_byte_input_splits() -> Res<()> {
    let raw = "# \"broken\r\nid;note\r#'\n1;'hi\n#data'\r\n2;'it''s'\n# ignored".as_bytes();
    let cmds = [
        words!["count"].to_vec(),
        words!["headers"].to_vec(),
        words!["select", "note,id"].to_vec(),
        words!["filter", "note", "==", "it's"].to_vec(),
        words!["slice", "--start", "1"].to_vec(),
        words!["to-tsv"].to_vec(),
        words!["to-json"].to_vec(),
        words!["dump"].to_vec(),
    ];
    let expected: Vec<&str> = vec![
        "2\t2\n",
        "1\tid\n2\tnote\n",
        "note;id\n'hi\n#data';1\n'it''s';2\n",
        "id;note\n2;'it''s'\n",
        "id;note\n2;'it''s'\n",
        "id\tnote\n1\t\"hi\n#data\"\n2\tit's\n",
        "{\"id\":\"1\",\"note\":\"hi\\n#data\"}\n{\"id\":\"2\",\"note\":\"it's\"}\n",
        "[\"id\",\"note\"]\n[\"1\",\"hi\\n#data\"]\n[\"2\",\"it's\"]\n",
    ];
    for i in 0..cmds.len() {
        let mut words = words!["--comment", "#", "-q", "'", "-d", ";", "--strict"].to_vec();
        for word in &cmds[i] {
            words.push(word.clone());
        }
        for chunk in [1, 2, 7, 64, 65536] {
            assert_eq!(run_stream_chunked(&words, raw, chunk)?, expected[i]);
        }
    }
    Ok(())
}

#[test]
fn strict_custom_input_quotes_do_not_exempt_literal_double_quotes_in_tsv_output() -> Res<()> {
    let raw = "a;\"b\"\n\"x;z\"\n".as_bytes();
    assert_eq!(
        run_stream_text(&words!["--strict", "-q", "'", "-d", ";", "to-tsv"], raw)?,
        "a\t\"\"\"b\"\"\"\n\"\"\"x\"\t\"z\"\"\"\n"
    );
    Ok(())
}

#[test]
fn bad_flags_and_operators_fail_before_reading_double_dash_protects_a_literal_long_value() -> Res<()>
{
    assert!(cmd_refused(&words!["filter", "1", "==", "--unknown"]));
    assert!(cmd_refused(&words!["filter", "1", "==", "-oops"]));
    assert!(cmd_refused(&words!["count", "--version"]));
    assert!(cmd_refused(&words!["--help", "--bad-flag"]));
    assert!(cmd_refused(&words!["filter", "1", "~", "v", "absent"]));
    assert!(cmd_refused(&words!["count", "--comment", ","]));
    assert!(cmd_refused(&words!["count", "--quote", "\r"]));
    assert!(cmd_refused(&words!["count", "--quote", ","]));
    assert!(cmd_refused(&words!["count", "-q", "'", "-d", "'"]));
    assert!(cmd_refused(&words!["count", "--tsv", "--delimiter", ","]));
    assert!(cmd_refused(&words!["count", "--bom", "--keep-bom"]));
    assert!(cmd_refused(&words!["slice", "--len", "1", "--len", "2"]));
    assert!(cmd_refused(&words!["count", "--max-field-bytes", "-1"]));
    assert_eq!(
        run_stream_text(
            &words!["filter", "1", "==", "--", "--unknown"],
            "k\n--unknown\n"
        )?,
        "k\n--unknown\n"
    );
    Ok(())
}

#[test]
fn write_failures_propagate_on_final_and_midstream_flushes() -> Res<()> {
    {
        let disk = tempfile::tempdir().unwrap();
        {
            let mut host = Fake::new(Stdio::Full, Jobs::StreamOnly);
            host.root = Some(disk.path().to_owned());
            write_file(disk_path(&host, "small"), "h\nv\n")?;
            let mut data = Vec::<u8>::new();
            for _ in 0..10000 {
                push_str(&mut data, "alpha,beta\n")
            }
            write_file(disk_path(&host, "large"), text(&data)?)?;
            assert_eq!(exec_words(&mut host, &words!["count", "small"]), 2);
            assert_eq!(exec_words(&mut host, &words!["dump", "large"]), 2);
        }
    }
    Ok(())
}

#[test]
fn stats_excludes_headers_and_nonnumbers_decodes_quotes_and_includes_row_one_without_headers()
-> Res<()> {
    let expected = "count,sum,min,max,mean,stddev\n2,6.0,2.0,4.0,3.0,1.0\n";
    let input = "id,n\n1,2\n2,\"4.0\"\n3,\n4,NaN\n5\n6,\"a\"\"3\"".as_bytes();
    assert_eq!(
        run_stream_chunked(&words!["stats", "n"], input, 3)?,
        expected
    );
    assert_eq!(
        run_stream_text(&words!["--no-headers", "stats", "2"], "first,2\nnext,4")?,
        expected
    );
    assert_eq!(
        run_stream_text(&words!["stats", "x"], "x\ninf\nabc")?,
        "count,sum,min,max,mean,stddev\n0,0,,,,\n"
    );
    Ok(())
}

#[test]
fn plain_projections_skip_whole_masks_but_keep_ragged_and_empty_cells() -> Res<()> {
    let mut input = Vec::<u8>::new();
    let mut selected = Vec::<u8>::new();
    for i in 0..200 {
        if i > 0 {
            input.push(b',');
        }
        push_num(&mut input, i);
    }
    push_str(&mut input, "\nx,,z\n\n,,\n");
    push_str(&mut selected, "0,99,199\nx,,\n,,\n,,\n");
    for _i in 0..5 {
        for i in 0..200 {
            if i > 0 {
                input.push(b',');
            }
            push_num(&mut input, i);
        }
        input.push(b'\n');
        push_str(&mut selected, "0,99,199\n")
    }
    let want = text(&selected)?;
    for size in [7, 129, 513, 8192] {
        assert_eq!(
            run_stream_chunked(&words!["select", "1,100,200"], &input, size)?,
            want
        );
        assert_eq!(
            run_stream_chunked(&words!["filter", "100", "==", ""], &input, size)?,
            run_stream_chunked(&words!["filter", "100", "==", ""], &input, 11)?
        );
    }
    Ok(())
}

#[test]
fn json_transcodes_doubled_and_permissive_quotes_including_split_utf_8_and_controls() -> Res<()> {
    let data = "k,v\nA,\"he \"\"said\"\"\n\"\"yes\"\"\"\nB,a\"bc\nC,é\\x\nD,tab\tend\n".as_bytes();
    let want = "{\"k\":\"A\",\"v\":\"he \\\"said\\\"\\n\\\"yes\\\"\"}\n{\"k\":\"B\",\"v\":\"a\\\"bc\"}\n{\"k\":\"C\",\"v\":\"é\\\\x\"}\n{\"k\":\"D\",\"v\":\"tab\\tend\"}\n";
    for size in [1, 9, 25, 32, 128] {
        assert_eq!(run_stream_chunked(&words!["to-json"], data, size)?, want);
    }
    Ok(())
}

#[test]
fn blank_header_keeps_json_objects_only_no_headers_emits_arrays() -> Res<()> {
    for size in [1, 64] {
        assert_eq!(
            run_stream_chunked(&words!["to-json"], "\n1\n2,3\n", size)?,
            "{\"_extra_1\":\"1\"}\n{\"_extra_1\":\"2\",\"_extra_2\":\"3\"}\n"
        );
        assert_eq!(
            run_stream_chunked(&words!["--no-headers", "to-json"], "\n1\n2,3\n", size)?,
            "[\"1\"]\n[\"2\",\"3\"]\n"
        );
    }
    Ok(())
}

#[test]
fn eight_scoped_reads_count_each_complete_stripe_once() -> Res<()> {
    let mut st = stream_new(parse_words(&words!["--jobs", "8", "count", "in"])?);
    {
        let mut host = Fake::new(Stdio::Null, Jobs::StreamOnly);
        let root = fresh_dir("eight_csv")?;
        let path = format!("{root}/parallel.csv");
        let mut batch = Vec::<u8>::new();
        push_str(&mut batch, "key,amount\n");
        for _i in 0..32768 {
            push_str(&mut batch, "\"two\nlines\",2\nx,4\n")
        }
        write_file(&path, &batch)?;
        let fd = open_file(&path)?;
        st.feed(&mut host, "key,amount\n".as_ref())?;
        assert!(reduce_file(&fd, Path::new(&path), &mut st));
        assert!(matches!(st.sink, Active::Count { rows: 65536, .. }));
    }
    Ok(())
}

#[test]
fn parallel_summaries_commit_complete_records_in_order_and_reject_a_torn_quoted_stripe() -> Res<()>
{
    assert!(cmd_refused(&words!["--jobs", "0", "count", "in"]));
    assert!(cmd_refused(&words!["--jobs", "2", "select", "1", "in"]));
    assert!(cmd_refused(&words!["--jobs", "2", "count", "-"]));
    let o = parse_words(&words!["--jobs", "2", "stats", "amount", "in"])?;
    let mut st = stream_new(o);
    {
        let mut host = Fake::new(Stdio::Null, Jobs::StreamOnly);
        let root = fresh_dir("parallel_csv")?;
        let path = format!("{root}/parallel.csv");
        let mut batch = Vec::<u8>::new();
        push_str(&mut batch, "key,amount\n");
        for _i in 0..8192 {
            push_str(&mut batch, "\"two\nlines\",2\nx,4\n")
        }
        let len = batch.len();
        write_file(&path, &batch)?;
        let fd = open_file(&path)?;
        st.feed(&mut host, "key,amount\n".as_ref())?;
        let split = (11, 16);
        assert!(reduce_stripe(&fd, split, len, &st.o.dialect, None).is_none());
        assert!(reduce_file(&fd, Path::new(&path), &mut st));
        let Active::Stats { stats, .. } = st.sink else {
            panic!("not reached");
        };
        assert_eq!(stats.values.n, 16384);
        assert_eq!(stats.values.total(), 49152.0);
        assert_eq!(stats.values.mean(), 3.0);
        assert_eq!(stats.values.m2, 16384.0);
    }
    Ok(())
}

fn stream_err_msg(words: &[std::ffi::OsString], input: &[u8]) -> Res<String> {
    Ok(
        match (|| -> Result<_, Fault> {
            let _ = run_stream_text(words, input)?;
            Ok(String::new())
        })() {
            Ok(x) => x,
            Err(Fault::Usage(msg)) => msg,
            Err(e) => return Err(e),
        },
    )
}

fn assert_serial_eq_parallel_stats(host: &mut Fake, path: &str, col: &str) -> Res<()> {
    host.out.clear();
    assert_eq!(
        exec_words(host, &words!["--jobs", "1", "stats", col, path]),
        0
    );
    let serial = host.stdout_text()?;
    host.out.clear();
    assert_eq!(
        exec_words(host, &words!["--jobs", "8", "stats", col, path]),
        0
    );
    let parallel = host.stdout_text()?;
    assert!(serial == parallel && serial.starts_with("count,sum,min,max,mean,stddev\n"));
    Ok(())
}

#[test]
fn stats_and_filter_resolve_one_decoded_header_while_select_supports_rfc_4180_quoting_for_commas()
-> Res<()> {
    let comma_csv = "\"Cost, USD\",other\n12.5,x\n7.5,y\n".as_bytes();
    let want_stats = "count,sum,min,max,mean,stddev\n2,20.0,7.5,12.5,10.0,2.5\n";
    for size in [1, 7, 64] {
        assert_eq!(
            run_stream_chunked(&words!["stats", "Cost, USD"], comma_csv, size)?,
            want_stats
        );
        assert_eq!(
            run_stream_chunked(&words!["filter", "Cost, USD", ">", "10"], comma_csv, size)?,
            "\"Cost, USD\",other\n12.5,x\n"
        );
        assert_eq!(
            run_stream_chunked(&words!["select", "\"Cost, USD\",other"], comma_csv, size)?,
            "\"Cost, USD\",other\n12.5,x\n7.5,y\n"
        );
    }
    let ambig = "a,b,\"a,b\"\n1,2,3\n4,5,6\n".as_bytes();
    assert_eq!(
        run_stream_text(&words!["stats", "a,b"], ambig)?,
        "count,sum,min,max,mean,stddev\n2,9.0,3.0,6.0,4.5,1.5\n"
    );
    assert_eq!(
        run_stream_text(&words!["filter", "a,b", "==", "3"], ambig)?,
        "a,b,\"a,b\"\n1,2,3\n"
    );
    assert_eq!(
        run_stream_text(&words!["select", "a,b"], ambig)?,
        "a,b\n1,2\n4,5\n"
    );
    assert_eq!(
        run_stream_text(&words!["select", "\"a,b\""], ambig)?,
        "\"a,b\"\n3\n6\n"
    );
    assert_eq!(
        run_stream_text(&words!["select", "a,\"a,b\",b"], ambig)?,
        "a,\"a,b\",b\n1,3,2\n4,6,5\n"
    );
    Ok(())
}

#[test]
fn headers_stats_filter_and_select_handle_exact_quotes_multiline_breaks_tabs_backslashes_and_numeric_or_empty_names()
-> Res<()> {
    let tricky = "\"Note \"\"A\"\"\",\"\"\"exact\"\"\",\"\"\"open\",\"Multi\nLine\",\"CR\rLF\r\nEnd\",\"Tab\tCol\",\"Back\\Slash\",plain\n10,20,30,40,50,60,70,80\n".as_bytes();
    let want_headers = "1\tNote \"A\"\n2\t\"exact\"\n3\t\"open\n4\tMulti\\nLine\n5\tCR\\rLF\\r\\nEnd\n6\tTab\\tCol\n7\tBack\\\\Slash\n8\tplain\n";
    for size in [1, 5, 64] {
        assert_eq!(
            run_stream_chunked(&words!["headers"], tricky, size)?,
            want_headers
        );
    }
    // Single-column stats and filter take the exact decoded field bytes without CSV double-quoting.
    let want_tricky = "\"Note \"\"A\"\"\",\"\"\"exact\"\"\",\"\"\"open\",\"Multi\nLine\",\"CR\rLF\r\nEnd\",Tab\tCol,Back\\Slash,plain\n10,20,30,40,50,60,70,80\n";
    assert_eq!(
        run_stream_text(&words!["filter", "Note \"A\"", "==", "10"], tricky)?,
        want_tricky
    );
    assert_eq!(
        run_stream_text(&words!["filter", "\"exact\"", "==", "20"], tricky)?,
        want_tricky
    );
    assert_eq!(
        run_stream_text(&words!["filter", "\"open", "==", "30"], tricky)?,
        want_tricky
    );
    assert_eq!(
        run_stream_text(&words!["filter", "Multi\nLine", "==", "40"], tricky)?,
        want_tricky
    );
    assert_eq!(
        run_stream_text(&words!["filter", "CR\rLF\r\nEnd", "==", "50"], tricky)?,
        want_tricky
    );
    assert_eq!(
        run_stream_text(&words!["filter", "Tab\tCol", "==", "60"], tricky)?,
        want_tricky
    );
    assert_eq!(
        run_stream_text(&words!["filter", "Back\\Slash", "==", "70"], tricky)?,
        want_tricky
    );
    assert_eq!(
        run_stream_text(&words!["stats", "Multi\nLine"], tricky)?,
        "count,sum,min,max,mean,stddev\n1,40.0,40.0,40.0,40.0,0.0\n"
    );
    assert_eq!(
        run_stream_text(&words!["stats", "\"open"], tricky)?,
        "count,sum,min,max,mean,stddev\n1,30.0,30.0,30.0,30.0,0.0\n"
    );
    // select parses its comma list via pkg/csv RFC 4180 quoting.
    assert_eq!(
        run_stream_chunked(
            &words![
                "select",
                "\"Note \"\"A\"\"\",\"\"\"exact\"\"\",\"\"\"open\",\"Multi\nLine\",\"CR\rLF\r\nEnd\",Tab\tCol,\"Back\\Slash\""
            ],
            tricky,
            3
        )?,
        "\"Note \"\"A\"\"\",\"\"\"exact\"\"\",\"\"\"open\",\"Multi\nLine\",\"CR\rLF\r\nEnd\",Tab\tCol,Back\\Slash\n10,20,30,40,50,60,70\n"
    );
    // Custom input dialect (-d ';' -q '\'') decodes headers and still accepts comma-list select.
    let custom = "'Cost, USD;EUR';'it''s';'Multi\nLine'\n15;ok;9\n".as_bytes();
    assert_eq!(
        run_stream_text(&words!["-d", ";", "-q", "'", "headers"], custom)?,
        "1\tCost, USD;EUR\n2\tit's\n3\tMulti\\nLine\n"
    );
    assert_eq!(
        run_stream_text(
            &words![
                "-d",
                ";",
                "-q",
                "'",
                "select",
                "\"Cost, USD;EUR\",it's,\"Multi\nLine\""
            ],
            custom
        )?,
        "'Cost, USD;EUR';'it''s';'Multi\nLine'\n15;ok;9\n"
    );
    // Non-UTF-8 bytes in headers remain byte-transparent for `headers`.
    {
        let disk = tempfile::tempdir().unwrap();
        {
            let mut host = Fake::new(Stdio::Capture, Jobs::StreamOnly);
            host.root = Some(disk.path().to_owned());
            write_file(
                disk_path(&host, "latin1.csv"),
                [
                    0xe9_u8, b',', b'v', b'\t', b'1', b'\n', b'1', b',', b'2', b'\n',
                ],
            )?;
            assert_eq!(exec_words(&mut host, &words!["headers", "latin1.csv"]), 0);
            assert_eq!(
                host.out.clone(),
                [
                    b'1', b'\t', 0xe9_u8, b'\n', b'2', b'\t', b'v', b'\\', b't', b'1', b'\n'
                ]
            );
        }
    }
    // Quoted numeric and empty header names in select disambiguate from 1-based indices and empty tokens.
    let num_hdr = "0,100\n7,9\n".as_bytes();
    assert_eq!(
        run_stream_text(&words!["select", "2,1"], num_hdr)?,
        "100,0\n9,7\n"
    );
    assert_eq!(
        run_stream_text(&words!["select", "\"100\",\"0\""], num_hdr)?,
        "100,0\n9,7\n"
    );
    assert!(stream_err_msg(&words!["select", "0"], num_hdr)?.contains("1-based"));
    assert_eq!(
        stream_err_msg(&words!["--no-headers", "select", "\"1\""], num_hdr)?,
        "cannot reference column '1' by name with --no-headers"
    );
    let empty_hdr = ",b\n7,9\n".as_bytes();
    assert_eq!(
        run_stream_text(&words!["headers"], empty_hdr)?,
        "1\t\n2\tb\n"
    );
    assert_eq!(
        run_stream_text(&words!["select", "\"\",b"], empty_hdr)?,
        ",b\n7,9\n"
    );
    assert_eq!(run_stream_text(&words!["headers"], "\"\"\n7\n")?, "1\t\n");
    assert_eq!(
        run_stream_text(&words!["select", "\"\""], "\"\"\n7\n")?,
        "\"\"\n7\n"
    );
    // Blank header row (0 columns) preserves ded68495c semantics across headers, select, stats, filter, and to-json.
    let blank_hdr = "\n1\n2,3\n".as_bytes();
    assert_eq!(run_stream_text(&words!["headers"], blank_hdr)?, "");
    assert_eq!(run_stream_text(&words!["count"], blank_hdr)?, "2\t0\n");
    assert_eq!(
        run_stream_text(&words!["to-json"], blank_hdr)?,
        "{\"_extra_1\":\"1\"}\n{\"_extra_1\":\"2\",\"_extra_2\":\"3\"}\n"
    );
    assert_eq!(
        stream_err_msg(&words!["select", "1"], blank_hdr)?,
        "column index 1 out of range (0 columns)"
    );
    assert_eq!(
        stream_err_msg(&words!["stats", "1"], blank_hdr)?,
        "column index 1 out of range (0 columns)"
    );
    assert_eq!(
        stream_err_msg(&words!["filter", "1", "==", "1"], blank_hdr)?,
        "column index 1 out of range (0 columns)"
    );
    assert_eq!(
        stream_err_msg(&words!["select", "\"\""], blank_hdr)?,
        "no column named ''"
    );
    Ok(())
}

#[test]
fn selector_diagnostics_refuse_malformed_csv_lists_preserve_tabs_and_newlines_and_never_break_stderr_line_framing()
-> Res<()> {
    let plain = "Col,Tab\n1,2\n".as_bytes();
    // Control whitespace (LF, CR, TAB) is never stripped to match a plain column name.
    let e_lf = stream_err_msg(&words!["stats", "Col\n"], plain)?;
    assert!(e_lf == "no column named 'Col\\n'" && !e_lf.contains("\n"));
    let e_tab = stream_err_msg(&words!["filter", "\tTab", "==", "2"], plain)?;
    assert!(e_tab == "no column named '\\tTab'" && !e_tab.contains("\t"));
    // Quoted spaces in select demand an exact match rather than trimming.
    let spaced = " a ,b\n1,2\n".as_bytes();
    assert_eq!(
        run_stream_text(&words!["select", " a , b"], spaced)?,
        " a ,b\n1,2\n"
    );
    assert_eq!(
        stream_err_msg(&words!["select", "\" b\""], spaced)?,
        "no column named ' b'"
    );
    // Malformed select lists fail cleanly on a single line.
    let opts = Options::RFC4180;
    let hdr = spans_of(plain);
    for bad in [
        "",
        ",a",
        "a,",
        "a,,b",
        "   ",
        "\"unclosed",
        "a\"b,c",
        "\"a\"b,c",
        "a\nb",
        "a\n",
        "\n",
        "\"a\"\n",
    ] {
        let msg = match (|| -> Result<_, Fault> {
            let _ = resolve_cols(bad, plain, &hdr, Some(2), true, opts)?;
            Ok(String::new())
        })() {
            Ok(x) => x,
            Err(Fault::Usage(err)) => err,
            Err(e) => panic!("{e}"),
        };
        assert!(
            !msg.is_empty() && !msg.contains("\n") && !msg.contains("\r") && !msg.contains("\t")
        );
    }
    assert_eq!(
        stream_err_msg(&words!["select", "\"unclosed"], plain)?,
        "unclosed quote in column selector '\"unclosed'"
    );
    assert!(stream_err_msg(&words!["select", "a\nb"], plain)?.contains("a\\nb"));
    let no_hdr_ml = stream_err_msg(&words!["--no-headers", "stats", "bad\ncol\tname"], plain)?;
    assert_eq!(
        no_hdr_ml,
        "cannot reference column 'bad\\ncol\\tname' by name with --no-headers"
    );
    Ok(())
}

#[test]
fn parallel_jobs_8_stats_matches_serial_jobs_1_across_bom_crlf_missing_final_lf_and_comma_quote_multiline_tab_headers()
-> Res<()> {
    {
        let mut host = Fake::new(Stdio::Capture, Jobs::System);
        let root = fresh_dir("special_hdr_jobs")?;
        let path = format!("{root}/special.csv");
        let mut batch = Vec::<u8>::with_capacity(900000);
        batch.push(0xef_u8);
        batch.push(0xbb_u8);
        batch.push(0xbf_u8);
        push_str(
            &mut batch,
            "\"Multi\r\nLine\",\"Cost, USD\",\"Note \"\"A\"\"\",\"Tab\tCol\"\r\n",
        );
        for i in 0..32000 {
            push_str(&mut batch, "\"row\r\n");
            push_num(&mut batch, i);
            push_str(&mut batch, "\",1.5,2.25,-0.5");
            if i + 1 < 32000 {
                push_str(&mut batch, "\r\n")
            }
        }
        write_file(&path, &batch)?;
        // Prove the 8-worker stripe reducer itself succeeds after the multiline BOM+CRLF header.
        {
            let mut st = stream_new(parse_words(&words![
                "--jobs",
                "8",
                "stats",
                "Cost, USD",
                path.clone()
            ])?);
            let fd = open_file(&path)?;
            st.feed(&mut host, [0xef_u8, 0xbb_u8, 0xbf_u8].as_ref())?;
            st.feed(
                &mut host,
                "\"Multi\r\nLine\",\"Cost, USD\",\"Note \"\"A\"\"\",\"Tab\tCol\"\r\n".as_ref(),
            )?;
            assert!(matches!(st.sink, Active::Stats { .. }));
            assert!(reduce_file(&fd, Path::new(&path), &mut st));
            let Active::Stats { stats, .. } = st.sink else {
                panic!("not reached");
            };
            assert!(stats.values.n == 32000 && stats.values.total() == 48000.0);
        }
        // Replay full CLI exec_words end-to-end: serial (--jobs 1) vs parallel (--jobs 8).
        assert_serial_eq_parallel_stats(&mut host, &path, "Cost, USD")?;
        assert_serial_eq_parallel_stats(&mut host, &path, "Note \"A\"")?;
        assert_serial_eq_parallel_stats(&mut host, &path, "Multi\r\nLine")?;
        assert_serial_eq_parallel_stats(&mut host, &path, "Tab\tCol")?;
    }
    Ok(())
}

#[test]
fn comment_markers_are_quoted_only_at_the_start_of_an_output_record() -> Res<()> {
    for size in [1, 7, 65536] {
        let input = "a,#b\r\n1,#x\r\n2,mid#x\r\n";
        let selected =
            run_stream_chunked(&words!["--comment", "#", "select", "2,1,2"], input, size)?;
        assert_eq!(selected, "\"#b\",a,#b\n\"#x\",1,#x\nmid#x,2,mid#x\n");
        assert_eq!(
            run_stream_chunked(&words!["--comment", "#", "count"], &selected, size)?,
            "2\t3\n"
        );
        assert_eq!(
            run_stream_chunked(&words!["--comment", "#", "select", "2"], input, size)?,
            "\"#b\"\n\"#x\"\nmid#x\n"
        );
        assert_eq!(
            run_stream_chunked(&words!["select", "2,1"], input, size)?,
            "#b,a\n#x,1\nmid#x,2\n"
        );
        let rows = "\"#head\",b\n#skip\n\"#x\",1\n\"#two\n#lines\",2\n";
        let keep = "\"#head\",b\n\"#x\",1\n\"#two\n#lines\",2\n";
        assert_eq!(
            run_stream_chunked(&words!["--comment", "#", "slice"], rows, size)?,
            keep
        );
        assert_eq!(
            run_stream_chunked(
                &words!["--comment", "#", "filter", "1", "contains", "#"],
                rows,
                size
            )?,
            keep
        );
        assert_eq!(
            run_stream_chunked(
                &words!["--comment", "#", "filter", "2", ">", "0"],
                rows,
                size
            )?,
            keep
        );
        let tsv = run_stream_chunked(&words!["--comment", "#", "to-tsv"], rows, size)?;
        assert_eq!(tsv, "\"#head\"\tb\n\"#x\"\t1\n\"#two\n#lines\"\t2\n");
        assert_eq!(
            run_stream_chunked(&words!["--tsv", "--comment", "#", "count"], &tsv, size)?,
            "2\t2\n"
        );
        let custom = "a,b\n';x',;y\n';it''s',2\n";
        assert_eq!(
            run_stream_chunked(&words!["--comment", ";", "-q", "'", "slice"], custom, size)?,
            custom
        );
        assert_eq!(
            run_stream_chunked(&words!["--comment", ";", "-q", "'", "to-tsv"], custom, size)?,
            "a\tb\n\";x\"\t;y\n\";it's\"\t2\n"
        );
    }
    Ok(())
}

#[test]
fn bcsv_index_builds_exact_serial_parallel_sidecar_indexes_and_accelerates_count_and_slice_byte_identically()
-> Res<()> {
    {
        let mut host = Fake::new(Stdio::Capture, Jobs::System);
        let root = fresh_dir("bcsv_index_e2e")?;
        // 1. Quoted + multiline + escaped + BOM CSV large enough to exercise 8-worker parallel index.
        let path = format!("{root}/data.csv");
        let mut b = Vec::<u8>::with_capacity(400000);
        b.push(0xef_u8);
        b.push(0xbb_u8);
        b.push(0xbf_u8);
        push_str(&mut b, "id,region,amount,note\n");
        for i in 0..8000 {
            push_num(&mut b, i);
            push_str(&mut b, ",\"us-east\",");
            push_num(&mut b, (i % 100) + 1);
            if i % 10 == 0 {
                push_str(&mut b, ",\"line1 \"\"q\"\"\nline2 #");
                push_num(&mut b, i);
                push_str(&mut b, "\"\n")
            } else {
                push_str(&mut b, ",\"plain, note ");
                push_num(&mut b, i);
                push_str(&mut b, "\"\n")
            }
        }
        write_file(&path, &b)?;
        // Capture unindexed baselines.
        host.out.clear();
        assert_eq!(exec_words(&mut host, &words!["count", path.clone()]), 0_u8);
        let unidx_count = host.stdout_text()?;
        assert_eq!(unidx_count, "8000\t4\n");
        host.out.clear();
        assert_eq!(
            exec_words(
                &mut host,
                &words!["slice", "--start", "4095", "--len", "17", path.clone()]
            ),
            0_u8
        );
        let unidx_slice_mid = host.stdout_text()?;
        host.out.clear();
        assert_eq!(
            exec_words(
                &mut host,
                &words!["slice", "--start", "4096", "--len", "5", path.clone()]
            ),
            0_u8
        );
        let unidx_slice_exact = host.stdout_text()?;
        host.out.clear();
        assert_eq!(
            exec_words(
                &mut host,
                &words!["slice", "--start", "7998", "--len", "10", path.clone()]
            ),
            0_u8
        );
        let unidx_slice_tail = host.stdout_text()?;
        host.out.clear();
        assert_eq!(
            exec_words(
                &mut host,
                &words!["slice", "--start", "9000", "--len", "5", path.clone()]
            ),
            0_u8
        );
        let unidx_slice_past = host.stdout_text()?;
        // Build index serial (-o .idx1) and parallel --jobs 8 (default .idx) -> must be byte-identical.
        let idx1_path = format!("{root}/data.idx1");
        let idx_path = format!("{root}/data.csv.idx");
        assert_eq!(
            exec_words(
                &mut host,
                &words![
                    "index",
                    "--stride",
                    "64",
                    "-o",
                    idx1_path.clone(),
                    path.clone()
                ]
            ),
            0_u8
        );
        assert_eq!(
            exec_words(
                &mut host,
                &words!["--jobs", "8", "index", "--stride", "64", path.clone()]
            ),
            0_u8
        );
        let raw1 = read_file(&idx1_path)?;
        let raw8 = read_file(&idx_path)?;
        assert!(raw1.len() == raw8.len() && raw1 == raw8);
        // Indexed count & slice must match unindexed byte-for-byte across every boundary.
        host.out.clear();
        assert_eq!(exec_words(&mut host, &words!["count", path.clone()]), 0_u8);
        assert_eq!(host.stdout_text()?, unidx_count);
        host.out.clear();
        assert_eq!(
            exec_words(
                &mut host,
                &words!["slice", "--start", "4095", "--len", "17", path.clone()]
            ),
            0_u8
        );
        assert_eq!(host.stdout_text()?, unidx_slice_mid);
        host.out.clear();
        assert_eq!(
            exec_words(
                &mut host,
                &words!["slice", "--start", "4096", "--len", "5", path.clone()]
            ),
            0_u8
        );
        assert_eq!(host.stdout_text()?, unidx_slice_exact);
        host.out.clear();
        assert_eq!(
            exec_words(
                &mut host,
                &words!["slice", "--start", "7998", "--len", "10", path.clone()]
            ),
            0_u8
        );
        assert_eq!(host.stdout_text()?, unidx_slice_tail);
        host.out.clear();
        assert_eq!(
            exec_words(
                &mut host,
                &words!["slice", "--start", "9000", "--len", "5", path.clone()]
            ),
            0_u8
        );
        assert_eq!(host.stdout_text()?, unidx_slice_past);
        // Dialect mismatch (--no-headers against a headered index) must ignore the index cleanly.
        host.out.clear();
        assert_eq!(
            exec_words(&mut host, &words!["--no-headers", "count", path.clone()]),
            0_u8
        );
        assert_eq!(host.stdout_text()?, "8001\t4\n");
        // Corrupt / truncated index must fail closed (never trap) and fall back to exact results.
        write_file(
            &idx_path,
            [66_u8, 67_u8, 83_u8, 86_u8, 88_u8, 49_u8, 0_u8, 0_u8, 1_u8],
        )?;
        host.out.clear();
        assert_eq!(exec_words(&mut host, &words!["count", path.clone()]), 0_u8);
        assert_eq!(host.stdout_text()?, unidx_count);
        host.out.clear();
        assert_eq!(
            exec_words(
                &mut host,
                &words!["slice", "--start", "4095", "--len", "17", path.clone()]
            ),
            0_u8
        );
        assert_eq!(host.stdout_text()?, unidx_slice_mid);
        // Rebuild fresh index, then mutate file (same size, different header) -> header_hash catches staleness!
        assert_eq!(exec_words(&mut host, &words!["index", path.clone()]), 0_u8);
        let orig = read_file(&path)?;
        let orig_st = stat(&path)?;
        let idx_raw = read_file(&idx_path)?;
        let cnt_opts = parse_words(&words!["count", path.clone()])?;
        let src_fd = open_file(&path)?;
        let stamp = source_stamp(&src_fd).unwrap_or(Stamp { ctime: 0, inode: 0 });
        drop(src_fd);
        assert!(
            decode_checked(
                &idx_raw,
                &cnt_opts,
                size_and_time(&orig_st),
                stamp,
                fnv1a(&orig[0..4096])
            )
            .is_some()
        );
        // Same size + same mtime but different header hash -> refused!
        assert!(
            decode_checked(&idx_raw, &cnt_opts, size_and_time(&orig_st), stamp, 12345).is_none()
        );
        // Same size, mtime and header, but a different change time or inode -> refused.
        let moved = Stamp {
            ctime: stamp.ctime + 1,
            inode: stamp.inode,
        };
        assert!(
            decode_checked(
                &idx_raw,
                &cnt_opts,
                size_and_time(&orig_st),
                moved,
                fnv1a(&orig[0..4096])
            )
            .is_none()
        );
        let copied = Stamp {
            ctime: stamp.ctime,
            inode: stamp.inode + 1,
        };
        assert!(
            decode_checked(
                &idx_raw,
                &cnt_opts,
                size_and_time(&orig_st),
                copied,
                fnv1a(&orig[0..4096])
            )
            .is_none()
        );
        // Grow file -> stale index ignored automatically.
        let mut grown = Vec::<u8>::with_capacity(orig.len() + 32);
        grown.extend_from_slice(&orig);
        push_str(&mut grown, "8000,\"us-west\",9,\"added\"\n");
        write_file(&path, &grown)?;
        host.out.clear();
        assert_eq!(exec_words(&mut host, &words!["count", path.clone()]), 0_u8);
        assert_eq!(host.stdout_text()?, "8001\t4\n");
        // --comment, --no-headers, empty file, single-row file, and usage rejections.
        let cpath = format!("{root}/comments.csv");
        let ctxt = "# lead\n\"#h\",v\n# skip\n\"#r0\",10\n2,20\n# mid\n3,30\n";
        let mut cb = Vec::<u8>::new();
        push_str(&mut cb, ctxt);
        write_file(&cpath, &cb)?;
        assert_eq!(
            exec_words(
                &mut host,
                &words!["--comment", "#", "index", "--stride", "1", cpath.clone()]
            ),
            0_u8
        );
        host.out.clear();
        assert_eq!(
            exec_words(&mut host, &words!["--comment", "#", "count", cpath.clone()]),
            0_u8
        );
        assert_eq!(host.stdout_text()?, "3\t2\n");
        host.out.clear();
        assert_eq!(
            exec_words(
                &mut host,
                &words![
                    "--comment",
                    "#",
                    "slice",
                    "--start",
                    "1",
                    "--len",
                    "2",
                    cpath.clone()
                ]
            ),
            0_u8
        );
        assert_eq!(host.stdout_text()?, "\"#h\",v\n2,20\n3,30\n");
        let epath = format!("{root}/empty.csv");
        write_file(&epath, [])?;
        assert_eq!(exec_words(&mut host, &words!["index", epath.clone()]), 0_u8);
        host.out.clear();
        assert_eq!(exec_words(&mut host, &words!["count", epath.clone()]), 0_u8);
        assert_eq!(host.stdout_text()?, "0\t0\n");
        // QuotedSink chunk-boundary rollback parity: stats/select/filter must never double-count
        // a row that straddles a chunk boundary after the target column was already parsed.
        let mut qbuf = Vec::<u8>::with_capacity(200000);
        push_str(&mut qbuf, "id,region,amount,note\n");
        for i in 0..2500 {
            push_num(&mut qbuf, i);
            push_str(&mut qbuf, ",\"us-east\",");
            push_num(&mut qbuf, (i % 50) + 1);
            push_str(
                &mut qbuf,
                ",\"quoted, note padding to force straddling chunk cuts ",
            );
            push_num(&mut qbuf, i);
            push_str(&mut qbuf, "\"\n")
        }
        let qdata = &qbuf;
        let stats_whole = run_stream_chunked(&words!["stats", "amount"], qdata, qdata.len())?;
        for sz in [129, 513, 4096, 65536] {
            assert_eq!(
                run_stream_chunked(&words!["stats", "amount"], qdata, sz)?,
                stats_whole
            );
        }
        let sel_whole = run_stream_chunked(&words!["select", "2,3"], qdata, qdata.len())?;
        assert_eq!(
            run_stream_chunked(&words!["select", "2,3"], qdata, 513)?,
            sel_whole
        );
        let flt_whole = run_stream_chunked(
            &words!["filter", "region", "==", "us-east"],
            qdata,
            qdata.len(),
        )?;
        assert_eq!(
            run_stream_chunked(&words!["filter", "region", "==", "us-east"], qdata, 513)?,
            flt_whole
        );
        // Usage errors for index.
        assert!(cmd_refused(&words!["index", "-"]));
        assert!(cmd_refused(&words!["index"]));
        assert!(cmd_refused(&words!["index", "--stride", "0", path.clone()]));
        assert!(cmd_refused(&words![
            "index",
            "--stride",
            "-1",
            path.clone()
        ]));
        assert!(cmd_refused(&words![
            "index",
            "--stride",
            "1000001",
            path.clone()
        ]));
        assert!(cmd_refused(&words![
            "count",
            "--stride",
            "16",
            path.clone()
        ]));
        assert!(cmd_refused(&words!["count", "-o", idx1_path, path]));
    }
    Ok(())
}

fn assert_e15_stats(out: &str) {
    let want_prefix = "count,sum,min,max,mean,stddev\n65536,6.553600000000003e19,1000000000000000.0,1000000000000001.0,1000000000000000.5,";
    assert!(out.starts_with(want_prefix));
    let tail = &out[want_prefix.len()..out.len() - 1];
    let Some(Number::Float(sd)) = Number::parse(tail.as_bytes()) else {
        panic!("not reached");
    };
    assert!((sd - 0.5).abs() < 1e-12);
}

#[test]
fn bcsv_stats_shifted_anchor_welford_and_chan_merge_stay_exact_at_2_51_and_10_15_across_serial_parallel_and_indexed_paths()
-> Res<()> {
    // 1. Unit check: 2^51 * 4 + (2^51 + 1) * 4
    let mut m1 = Moments::default();
    for _ in 0..4 {
        m1.add(2251799813685248.0);
    }
    for _ in 0..4 {
        m1.add(2251799813685249.0);
    }
    assert_eq!(m1.n, 8);
    assert_eq!(m1.mean(), 2251799813685248.5);
    assert_eq!((m1.m2 / m1.n as f64).sqrt(), 0.5);
    // Parallel split merge across 4 shards (including single-value shards with distinct anchors).
    let mut s0 = Moments::default();
    s0.add(2251799813685248.0);
    s0.add(2251799813685248.0);
    let mut s1 = Moments::default();
    s1.add(2251799813685248.0);
    s1.add(2251799813685248.0);
    let mut s2 = Moments::default();
    s2.add(2251799813685249.0);
    s2.add(2251799813685249.0);
    let mut s3 = Moments::default();
    s3.add(2251799813685249.0);
    s3.add(2251799813685249.0);
    s0.merge(&s1);
    s0.merge(&s2);
    s0.merge(&s3);
    assert_eq!(s0.n, 8);
    assert_eq!(s0.mean(), 2251799813685248.5);
    assert_eq!((s0.m2 / s0.n as f64).sqrt(), 0.5);
    // 2. End-to-end CLI checks for both 2^51 (--jobs 1, --jobs 4) and 10^15 (--jobs 1, --jobs 8 unindexed & indexed).
    {
        let mut host = Fake::new(Stdio::Capture, Jobs::System);
        let root = fresh_dir("bcsv_stats_stability")?;
        // Repro 2: 2^51 * 4 + (2^51 + 1) * 4
        let p51 = format!("{root}/pow51.csv");
        let mut b51 = Vec::<u8>::new();
        push_str(&mut b51, "x\n");
        for _ in 0..4 {
            push_str(&mut b51, "2251799813685248\n")
        }
        for _ in 0..4 {
            push_str(&mut b51, "2251799813685249\n")
        }
        write_file(&p51, &b51)?;
        let want51 = "count,sum,min,max,mean,stddev\n8,1.8014398509481988e16,2251799813685248.0,2251799813685249.0,2251799813685248.5,0.5\n";
        host.out.clear();
        assert_eq!(
            exec_words(&mut host, &words!["stats", "x", p51.clone()]),
            0_u8
        );
        assert_eq!(host.stdout_text()?, want51);
        host.out.clear();
        assert_eq!(
            exec_words(&mut host, &words!["--jobs", "4", "stats", "x", p51.clone()]),
            0_u8
        );
        assert_eq!(host.stdout_text()?, want51);
        // Repro 1: 10^15 * 32768 + (10^15 + 1) * 32768 (~1.1 MiB -> exercises 8-stripe parallel unindexed & indexed)
        let p15 = format!("{root}/e15.csv");
        let mut b15 = Vec::<u8>::with_capacity(1200000);
        push_str(&mut b15, "x\n");
        for _ in 0..32768 {
            push_str(&mut b15, "1000000000000000\n")
        }
        for _ in 0..32768 {
            push_str(&mut b15, "1000000000000001\n")
        }
        write_file(&p15, &b15)?;
        host.out.clear();
        assert_eq!(
            exec_words(&mut host, &words!["stats", "x", p15.clone()]),
            0_u8
        );
        assert_e15_stats(&host.stdout_text()?);
        // Parallel --jobs 8 unindexed must preserve exact mean and <=1e-12 stddev.
        host.out.clear();
        assert_eq!(
            exec_words(&mut host, &words!["--jobs", "8", "stats", "x", p15.clone()]),
            0_u8
        );
        assert_e15_stats(&host.stdout_text()?);
        // Build sidecar index, then parallel --jobs 8 indexed must preserve exact mean and <=1e-12 stddev.
        assert_eq!(exec_words(&mut host, &words!["index", p15.clone()]), 0_u8);
        host.out.clear();
        assert_eq!(
            exec_words(&mut host, &words!["--jobs", "8", "stats", "x", p15.clone()]),
            0_u8
        );
        assert_e15_stats(&host.stdout_text()?);
        // Repro 3: large mixed-sign cancellation [4e15, -4e15, 1] and reversed [1, 4e15, -4e15]
        let pmix = format!("{root}/mixed.csv");
        let mut bmix = Vec::<u8>::new();
        push_str(&mut bmix, "x\n4000000000000000\n-4000000000000000\n1\n");
        write_file(&pmix, &bmix)?;
        let want_mix_prefix = "count,sum,min,max,mean,stddev\n3,1.0,-4000000000000000.0,4000000000000000.0,0.3333333333333333,";
        host.out.clear();
        assert_eq!(
            exec_words(&mut host, &words!["stats", "x", pmix.clone()]),
            0_u8
        );
        assert!(host.stdout_text()?.starts_with(want_mix_prefix));
        host.out.clear();
        assert_eq!(
            exec_words(
                &mut host,
                &words!["--jobs", "4", "stats", "x", pmix.clone()]
            ),
            0_u8
        );
        assert!(host.stdout_text()?.starts_with(want_mix_prefix));
        let prev = format!("{root}/mixed_rev.csv");
        let mut brev = Vec::<u8>::new();
        push_str(&mut brev, "x\n1\n4000000000000000\n-4000000000000000\n");
        write_file(&prev, &brev)?;
        host.out.clear();
        assert_eq!(
            exec_words(&mut host, &words!["stats", "x", prev.clone()]),
            0_u8
        );
        assert!(host.stdout_text()?.starts_with(want_mix_prefix));
        host.out.clear();
        assert_eq!(
            exec_words(
                &mut host,
                &words!["--jobs", "4", "stats", "x", prev.clone()]
            ),
            0_u8
        );
        assert!(host.stdout_text()?.starts_with(want_mix_prefix));
        // Direct unit merge check across separate shards for [4e15], [-4e15], [1] and [1], [4e15], [-4e15].
        let mut ma = Moments::default();
        ma.add(4000000000000000.0);
        let mut mb = Moments::default();
        mb.add(-4000000000000000.0);
        let mut mc = Moments::default();
        mc.add(1.0);
        ma.merge(&mb);
        ma.merge(&mc);
        assert!(ma.total() == 1.0 && ma.mean() == 1.0 / 3.0);
        let mut ra = Moments::default();
        ra.add(1.0);
        let mut rb = Moments::default();
        rb.add(4000000000000000.0);
        let mut rc = Moments::default();
        rc.add(-4000000000000000.0);
        ra.merge(&rb);
        ra.merge(&rc);
        assert!(ra.total() == 1.0 && ra.mean() == 1.0 / 3.0);
    }
    Ok(())
}

#[test]
fn bcsv_index_enforces_max_field_bytes_cap_and_writes_idx_atomically_without_leftover_temp_files()
-> Res<()> {
    {
        let mut host = Fake::new(Stdio::Capture, Jobs::System);
        let root = fresh_dir("bcsv_index_polish")?;
        let path = format!("{root}/wide.csv");
        let mut b = Vec::<u8>::new();
        push_str(
            &mut b,
            "id,val\n1,short\n2,this_field_is_longer_than_twelve_bytes\n3,ok\n",
        );
        write_file(&path, &b)?;
        // 1. Building with default --max-field-bytes succeeds; subsequent query with stricter
        // --max-field-bytes 12 MUST ignore the index and fail with FieldTooLarge (exit 2).
        assert_eq!(
            exec_words(&mut host, &words!["index", "--stride", "1", path.clone()]),
            0_u8
        );
        host.out.clear();
        assert_eq!(exec_words(&mut host, &words!["count", path.clone()]), 0_u8);
        assert_eq!(host.stdout_text()?, "3\t2\n");
        host.err.clear();
        assert_eq!(
            exec_words(
                &mut host,
                &words!["--max-field-bytes", "12", "count", path.clone()]
            ),
            2_u8
        );
        assert!(host.stderr_text()?.contains("field"));
        host.err.clear();
        assert_eq!(
            exec_words(
                &mut host,
                &words![
                    "--max-field-bytes",
                    "12",
                    "slice",
                    "--start",
                    "0",
                    "--len",
                    "1",
                    path.clone()
                ]
            ),
            2_u8
        );
        // 2. Building with --max-field-bytes 12 fails immediately (no index written for invalid cap).
        let strict_idx = format!("{root}/strict.idx");
        assert_eq!(
            exec_words(
                &mut host,
                &words![
                    "--max-field-bytes",
                    "12",
                    "index",
                    "-o",
                    strict_idx.clone(),
                    path.clone()
                ]
            ),
            2_u8
        );
        assert!(!exists(&strict_idx)?);
        // 3. Re-indexing over existing .idx atomically replaces it with zero leftover temp files,
        // and failing to write over an existing directory leaves zero temp files behind.
        assert_eq!(
            exec_words(&mut host, &words!["index", "--stride", "2", path.clone()]),
            0_u8
        );
        let entries_after = list(&root)?;
        assert_eq!(entries_after.len(), 2);
        let blocker = format!("{root}/dir_target");
        create_dir(&blocker)?;
        assert_eq!(
            exec_words(&mut host, &words!["index", "-o", blocker, path]),
            2_u8
        );
        let entries_fail = list(&root)?;
        assert_eq!(entries_fail.len(), 3);
    }
    Ok(())
}

#[test]
fn bcsv_index_is_ignored_after_a_same_size_edit_past_the_header_sample_that_keeps_the_mtime()
-> Res<()> {
    {
        let mut host = Fake::new(Stdio::Capture, Jobs::System);
        let root = fresh_dir("bcsv_index_stamp")?;
        let nine = "9".as_bytes();
        // Turn the newline at byte 6007 into a digit, merging two rows without changing the
        // size or the first 4 KiB: once in place (same inode) and once by replacing the file.
        for replace in [false, true] {
            let path = format!("{root}/rows-{replace}.csv");
            let idx_path = format!("{path}.idx");
            let mut b = Vec::<u8>::new();
            push_str(&mut b, "n\n");
            for _i in 0..3000 {
                push_str(&mut b, "12345\n")
            }
            write_file(&path, &b)?;
            assert_eq!(
                exec_words(&mut host, &words!["index", "--stride", "1", path.clone()]),
                0_u8
            );
            if replace {
                let mut edited = Vec::<u8>::new();
                push_str(&mut edited, "n\n");
                for _i in 0..3000 {
                    push_str(&mut edited, "12345\n")
                }
                edited[6007] = b'9';
                write_file(&path, &edited)?;
            } else {
                let fd = open_file(&path)?;
                assert_eq!(write_at(&fd, nine, 6007)?, 1);
            }
            // Equivalent to `touch -r` restoring the old mtime: store the new mtime in the index.
            let raw = read_file(&idx_path)?;
            let mut patched = Vec::<u8>::new();
            patched.extend_from_slice(&raw);
            put_word(&mut patched, 24, size_and_time(&stat(&path)?).1);
            reseal_index_checksum(&mut patched);
            write_file(&idx_path, &patched)?;
            host.out.clear();
            assert_eq!(exec_words(&mut host, &words!["count", path.clone()]), 0_u8);
            assert_eq!(host.stdout_text()?, "2999\t1\n");
            host.out.clear();
            assert_eq!(
                exec_words(
                    &mut host,
                    &words!["slice", "--start", "2998", "--len", "5", path.clone()]
                ),
                0_u8
            );
            assert_eq!(host.stdout_text()?, "n\n12345\n");
        }
    }
    Ok(())
}

fn reseal_index_checksum(buf: &mut [u8]) {
    let body_len = buf.len() - CHECKSUM;
    let sum = checksum(&buf[0..body_len]);
    put_word(buf, body_len, sum)
}

fn flip_index_byte(raw: &[u8], at: usize) -> Vec<u8> {
    let mut buf = Vec::<u8>::with_capacity(raw.len());
    buf.extend_from_slice(raw);
    let b: u8 = buf[at] ^ 1_u8;
    buf[at] = b;
    buf
}

#[test]
fn bcsv_index_rejects_single_bit_header_and_offset_corruption_and_falls_back_to_streaming()
-> Res<()> {
    {
        let mut host = Fake::new(Stdio::Capture, Jobs::System);
        let root = fresh_dir("bcsv_index_checksum")?;
        let path = format!("{root}/two.csv");
        let idx_path = format!("{path}.idx");
        let csv_bytes = "a,b\n1,2\n3,4\n".as_bytes().to_vec();
        write_file(&path, &csv_bytes)?;
        assert_eq!(exec_words(&mut host, &words!["index", path.clone()]), 0_u8);
        let idx_raw = read_file(&idx_path)?;
        let src_st = stat(&path)?;
        let src_fd = open_file(&path)?;
        let cnt_opts = parse_words(&words!["count", path.clone()])?;
        let stamp = source_stamp(&src_fd).unwrap_or(Stamp { ctime: 0, inode: 0 });
        let hdr_hash = fnv1a(&csv_bytes);
        assert_eq!(idx_raw.len(), MIN_BYTES + 8);
        assert_eq!(idx_raw[8], VERSION);
        assert_eq!(word_at(&idx_raw, 40), 2);
        assert!(
            decode_checked(&idx_raw, &cnt_opts, size_and_time(&src_st), stamp, hdr_hash).is_some()
        );
        if cfg!(unix) {
            set_mtime_after(&idx_path, stamp.ctime)?;
            assert!(load_index(&src_fd, &path, &cnt_opts, stamp).is_some());
        }
        // Flip the low bit of total_rows (2 -> 3 at byte 40); both counts share one checkpoint at stride 256.
        let flipped_rows = flip_index_byte(&idx_raw, 40);
        assert_eq!(word_at(&flipped_rows, 40), 3);
        assert!(
            decode_checked(
                &flipped_rows,
                &cnt_opts,
                size_and_time(&src_st),
                stamp,
                hdr_hash
            )
            .is_none()
        );
        write_file(&idx_path, &flipped_rows)?;
        if cfg!(unix) {
            set_mtime_after(&idx_path, stamp.ctime)?;
            assert!(load_index(&src_fd, &path, &cnt_opts, stamp).is_none());
        }
        host.out.clear();
        assert_eq!(exec_words(&mut host, &words!["count", path.clone()]), 0_u8);
        assert_eq!(host.stdout_text()?, "2\t2\n");
        // Flip a bit in the trailing checksum and downgrade the version byte even after resealing.
        let flipped_sum = flip_index_byte(&idx_raw, idx_raw.len() - 1);
        assert!(
            decode_checked(
                &flipped_sum,
                &cnt_opts,
                size_and_time(&src_st),
                stamp,
                hdr_hash
            )
            .is_none()
        );
        let mut old_ver = Vec::<u8>::with_capacity(idx_raw.len());
        old_ver.extend_from_slice(&idx_raw);
        old_ver[8] = 3_u8;
        reseal_index_checksum(&mut old_ver);
        assert!(
            decode_checked(&old_ver, &cnt_opts, size_and_time(&src_st), stamp, hdr_hash).is_none()
        );
        // With stride 1, flip offsets[1] from 8 to 9 (still strictly increasing and < source_size 12).
        assert_eq!(
            exec_words(&mut host, &words!["index", "--stride", "1", path]),
            0_u8
        );
        let s1_raw = read_file(&idx_path)?;
        assert_eq!(s1_raw.len(), MIN_BYTES + 16);
        assert!(
            decode_checked(&s1_raw, &cnt_opts, size_and_time(&src_st), stamp, hdr_hash).is_some()
        );
        let flipped_off = flip_index_byte(&s1_raw, HEAD + 8);
        assert!(
            decode_checked(
                &flipped_off,
                &cnt_opts,
                size_and_time(&src_st),
                stamp,
                hdr_hash
            )
            .is_none()
        );
    }
    Ok(())
}

fn index_limit_err(checkpoints: usize, stride: usize) -> String {
    match (|| -> Result<_, Fault> {
        check_checkpoints(checkpoints, "big.csv", stride)?;
        Ok(String::new())
    })() {
        Ok(x) => x,
        Err(Fault::Usage(msg)) => msg,
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn bcsv_index_shares_checkpoint_limit_between_writer_and_reader_and_rejects_oversized_builds_before_publishing()
-> Res<()> {
    assert_eq!(MIN_BYTES, 112);
    assert_eq!(MAX_BYTES, 134_217_728);
    assert_eq!(MAX_CHECKPOINTS, 16_777_202);
    // v3 (no 8-byte trailer) fit 16,777,203 checkpoints in 128 MiB; v4 encodes that as 134,217,736 bytes.
    assert_eq!((MAX_BYTES - HEAD) / 8, 16_777_203);
    assert_eq!(MIN_BYTES + 16_777_202 * 8, 134_217_728);
    assert_eq!(MIN_BYTES + 16_777_203 * 8, 134_217_736);
    assert_eq!(checkpoints_for(0, 1), 0);
    assert_eq!(checkpoints_for(1, 1), 1);
    assert_eq!(checkpoints_for(16_777_202, 1), MAX_CHECKPOINTS);
    assert_eq!(checkpoints_for(16_777_203, 1), MAX_CHECKPOINTS + 1);
    assert_eq!(checkpoints_for(16_777_203, 2), 8_388_602);
    assert_eq!(checkpoints_for(MAX_CHECKPOINTS * 256, 256), MAX_CHECKPOINTS);
    assert_eq!(
        checkpoints_for(MAX_CHECKPOINTS * 256 + 1, 256),
        MAX_CHECKPOINTS + 1
    );
    assert_eq!(checkpoints_for(usize::MAX, 1), usize::MAX);
    assert_eq!(encoded_bytes(0), Some(MIN_BYTES));
    assert_eq!(encoded_bytes(MAX_CHECKPOINTS), Some(MAX_BYTES));
    assert!(encoded_bytes(MAX_CHECKPOINTS + 1).is_none());
    assert!(encoded_bytes(usize::MAX).is_none());
    assert_eq!(
        encoded_bytes(checkpoints_for(16_777_203, 2)),
        Some(67_108_928)
    );
    assert_eq!(index_limit_err(MAX_CHECKPOINTS, 1), "");
    let err_s1 = index_limit_err(MAX_CHECKPOINTS + 1, 1);
    assert!(
        err_s1.contains("134217728")
            && err_s1.contains("16777202")
            && err_s1.contains("increase --stride")
    );
    assert!(err_s1.contains(&format!("{MAX_STRIDE}")) && !err_s1.contains("\n"));
    let err_max = index_limit_err(MAX_CHECKPOINTS + 1, MAX_STRIDE);
    assert!(err_max.contains("maximum --stride") && !err_max.contains("increase --stride"));
    assert!(index_limit_err(usize::MAX, 1).contains("16777202"));
    {
        let dir = fresh_dir("bcsv_index_limit")?;
        let path = format!("{dir}/one.csv");
        let idx_path = format!("{path}.idx");
        let csv_bytes = "a\n1\n".as_bytes().to_vec();
        let sentinel = "keep".as_bytes().to_vec();
        write_file(&path, &csv_bytes)?;
        {
            let mut host = Fake::new(Stdio::Capture, Jobs::TooLarge);
            host.err.clear();
            assert_eq!(
                exec_words(
                    &mut host,
                    &words!["--jobs", "2", "index", "--stride", "1", path.clone()]
                ),
                2_u8
            );
            let msg = host.stderr_text()?;
            assert!(
                msg.contains("increase --stride")
                    && msg.contains("16777202")
                    && msg.contains("134217728")
            );
            assert!(!exists(&idx_path)?);
            write_file(&idx_path, &sentinel)?;
            host.err.clear();
            assert_eq!(
                exec_words(
                    &mut host,
                    &words!["--jobs", "2", "index", "--stride", "1", path.clone()]
                ),
                2_u8
            );
            assert_eq!(&read_file(&idx_path)?, &sentinel);
        }
        {
            let mut host = Fake::new(Stdio::Capture, Jobs::Oversized);
            host.err.clear();
            assert_eq!(
                exec_words(
                    &mut host,
                    &words!["--jobs", "2", "index", "--stride", "1", path.clone()]
                ),
                2_u8
            );
            let msg = host.stderr_text()?;
            assert!(msg.contains("increase --stride") && msg.contains("16777202"));
            assert_eq!(&read_file(&idx_path)?, &sentinel);
        }
        {
            let mut host = Fake::new(Stdio::Capture, Jobs::StreamOnly);
            assert_eq!(exec_words(&mut host, &words!["index", path.clone()]), 0_u8);
            let valid_raw = read_file(&idx_path)?;
            assert_eq!(valid_raw.len(), MIN_BYTES + 8);
            let mut claimed = Vec::<u8>::with_capacity(valid_raw.len());
            claimed.extend_from_slice(&valid_raw);
            let fake_src_size: usize = 33_554_410;
            put_word(&mut claimed, 16, (fake_src_size) as u64);
            put_word(&mut claimed, 32, (1) as u64);
            put_word(&mut claimed, 40, (MAX_CHECKPOINTS + 1) as u64);
            reseal_index_checksum(&mut claimed);
            let src_st = stat(&path)?;
            let cnt_opts = parse_words(&words!["count", path.clone()])?;
            let hdr_hash = fnv1a(&csv_bytes);
            let zero_stamp = Stamp { ctime: 0, inode: 0 };
            assert!(
                decode_checked(
                    &claimed,
                    &cnt_opts,
                    (fake_src_size, size_and_time(&src_st).1),
                    zero_stamp,
                    hdr_hash
                )
                .is_none()
            );
        }
    }
    Ok(())
}

// one typed verb, parsed once
#[test]
fn parse_cmd_maps_each_verb_once_and_rejects_every_other_word() -> Res<()> {
    assert!(matches!(
        Command::parse("count".as_bytes()),
        Some(Command::Count)
    ));
    assert!(matches!(
        Command::parse("index".as_bytes()),
        Some(Command::Index)
    ));
    assert!(matches!(
        Command::parse("stats".as_bytes()),
        Some(Command::Stats)
    ));
    assert!(matches!(
        Command::parse("headers".as_bytes()),
        Some(Command::Headers)
    ));
    assert!(matches!(
        Command::parse("select".as_bytes()),
        Some(Command::Select)
    ));
    assert!(matches!(
        Command::parse("filter".as_bytes()),
        Some(Command::Filter)
    ));
    assert!(matches!(
        Command::parse("slice".as_bytes()),
        Some(Command::Slice)
    ));
    assert!(matches!(
        Command::parse("to-tsv".as_bytes()),
        Some(Command::ToTsv)
    ));
    assert!(matches!(
        Command::parse("to-json".as_bytes()),
        Some(Command::ToJson)
    ));
    assert!(matches!(
        Command::parse("dump".as_bytes()),
        Some(Command::Dump)
    ));
    assert!(Command::parse("Count".as_bytes()).is_none());
    assert!(Command::parse("to_json".as_bytes()).is_none());
    assert!(Command::parse("".as_bytes()).is_none());
    // Name, arity and file slot come from the same variant, so they cannot drift from the words.
    assert!(
        Command::Count.name() == "count"
            && Command::ToTsv.name() == "to-tsv"
            && Command::ToJson.name() == "to-json"
    );
    assert!(
        Command::Stats.name() == "stats"
            && Command::Filter.name() == "filter"
            && Command::Dump.name() == "dump"
    );
    assert!(
        Command::Filter.arity() == 3 && Command::Stats.arity() == 1 && Command::Select.arity() == 1
    );
    assert!(
        Command::Count.arity() == 0 && Command::Index.arity() == 0 && Command::Headers.arity() == 0
    );
    assert!(
        Command::Count.file_slot() == 1
            && Command::Select.file_slot() == 2
            && Command::Filter.file_slot() == 4
    );
    // Every word `Cmd.name` prints parses back to the same variant.
    assert!(matches!(
        Command::parse(Command::Slice.name().as_bytes()),
        Some(Command::Slice)
    ));
    assert!(matches!(
        Command::parse(Command::ToTsv.name().as_bytes()),
        Some(Command::ToTsv)
    ));
    assert!(matches!(
        Command::parse(Command::ToJson.name().as_bytes()),
        Some(Command::ToJson)
    ));
    assert!(matches!(
        Command::parse(Command::Dump.name().as_bytes()),
        Some(Command::Dump)
    ));
    Ok(())
}

#[test]
fn the_verb_word_is_validated_by_parsing_itself_and_version_must_stand_alone() -> Res<()> {
    assert!(words_message(&words!["nope", "f.csv"]).contains("unknown command 'nope'"));
    assert_eq!(
        words_message(&words!["count", "--version"]),
        "use --version on its own"
    );
    assert_eq!(
        words_message(&words!["-V", "count"]),
        "use --version on its own"
    );
    // A parsed line carries the typed verb, not the word that spelled it.
    match parse_ok(&words!["slice", "--start", "1", "--len", "2", "f.csv"]) {
        Some(o) => {
            assert!(matches!(o.action, Act::Run(Command::Slice)));
            assert!(o.start == Some(1) && o.len == Some(2));
        }
        None => {
            panic!("not reached");
        }
    }
    Ok(())
}

#[test]
fn a_predicate_value_owns_its_slot_without_a_placeholder_and_a_later_flag_still_parses() -> Res<()>
{
    // A dash-prefixed predicate in slot 4 is data even when it spells one of our short flags.
    let two_d = parse_words(&words!["filter", "k", "==", "-d", "-d", ";", "f.csv"])?;
    assert!(matches!(two_d.action, Act::Run(Command::Filter)) && two_d.args[2] == "-d");
    assert!(two_d.dialect.delimiter == b';' && display(&two_d.input) == "f.csv");
    let neg = parse_words(&words!["filter", "v", ">", "-7", "--no-headers", "f.csv"])?;
    assert!(neg.args[2] == "-7" && !neg.headers);
    // The predicate never reaches the option parser, so a header name that looks like a
    // placeholder cannot come back as one.
    let dotted = parse_words(&words!["filter", "v", "<", "-.5", "f.csv"])?;
    assert_eq!(dotted.args[2], "-.5");
    Ok(())
}

#[test]
fn output_paths_and_stride_belong_to_index_and_an_empty_path_is_refused_once() -> Res<()> {
    assert_eq!(
        cmd_message(&words!["index", "--output=", "f.csv"]),
        "invalid empty --output path"
    );
    assert_eq!(
        cmd_message(&words!["index", "-o", "", "f.csv"]),
        "invalid empty --output path"
    );
    assert_eq!(
        words_message(&words!["index", "-o/tmp/x.idx", "--stride", "4", "f.csv"]),
        ""
    );
    let o = parse_words(&words!["index", "-o/tmp/x.idx", "--stride", "4", "f.csv"])?;
    assert!(matches!(&o.output, Some(p) if p.as_os_str().as_bytes() == b"/tmp/x.idx"));
    assert_eq!(o.stride, Some(4));
    let eq = parse_words(&words!["index", "--output=/tmp/y.idx", "f.csv"])?;
    assert!(matches!(&eq.output, Some(p) if p.as_os_str().as_bytes() == b"/tmp/y.idx"));
    assert!(eq.stride.is_none());
    assert_eq!(
        cmd_message(&words!["count", "-o", "x.idx", "f.csv"]),
        "'--output' and '--stride' only apply to 'index'"
    );
    assert_eq!(
        cmd_message(&words!["count", "--stride", "4", "f.csv"]),
        "'--output' and '--stride' only apply to 'index'"
    );
    assert_eq!(
        cmd_message(&words!["count", "--stride", "256", "f.csv"]),
        "'--output' and '--stride' only apply to 'index'"
    );
    assert_eq!(
        cmd_message(&words!["index", "--stride", "0", "f.csv"]),
        format!("--stride must be in 1..{MAX_STRIDE}")
    );
    Ok(())
}

#[test]
fn opts_phase_enums_and_option_fields_cover_start_len_stdin_and_help_version_precedence() -> Res<()>
{
    // --start / --len Option states (including explicit 0 vs absent).
    let none = parse_words(&words!["slice"])?;
    assert!(none.start.is_none() && none.len.is_none());
    let s0 = parse_words(&words!["slice", "--start", "0"])?;
    assert!(s0.start == Some(0) && s0.len.is_none());
    let l0 = parse_words(&words!["slice", "--len", "0"])?;
    assert!(l0.start.is_none() && l0.len == Some(0));
    let both = parse_words(&words!["slice", "--start=3", "--len=5", "-"])?;
    assert!(both.start == Some(3) && both.len == Some(5) && matches!(both.input, Input::Stdin));
    assert_eq!(
        cmd_message(&words!["count", "--len", "0"]),
        "'--start' and '--len' only apply to 'slice'"
    );
    // Implicit stdin vs explicit `-` vs literal file.
    assert!(matches!(
        parse_words(&words!["count"])?.input,
        Input::Implicit
    ));
    assert!(matches!(
        parse_words(&words!["count", "-"])?.input,
        Input::Stdin
    ));
    assert!(matches!(
        parse_words(&words!["count", "--", "-"])?.input,
        Input::File { .. }
    ));
    assert!(is_stdin(&parse_words(&words!["count"])?.input));
    assert!(is_stdin(&parse_words(&words!["count", "-"])?.input));
    assert!(!is_stdin(&parse_words(&words!["count", "--", "-"])?.input));
    // --help beats --version when both appear; --version alone prints Version, otherwise refused.
    assert!(matches!(
        parse_words(&words!["--help-all"])?.action,
        Act::Help
    ));
    assert!(matches!(
        parse_words(&words!["--help", "--version"])?.action,
        Act::Help
    ));
    assert!(matches!(
        parse_words(&words!["--version", "--help"])?.action,
        Act::Help
    ));
    assert!(matches!(parse_words(&words!["-Vh"])?.action, Act::Help));
    assert!(matches!(parse_words(&words!["-V"])?.action, Act::Version));
    assert!(matches!(
        parse_words(&words!["--version"])?.action,
        Act::Version
    ));
    assert_eq!(
        words_message(&words!["-V", "--no-headers"]),
        "use --version on its own"
    );
    assert_eq!(
        words_message(&words!["-Vd", ";", "count"]),
        "use --version on its own"
    );
    assert!(cmd_refused(&words!["--help", "--jobs", "0"]));
    Ok(())
}

#[test]
fn derived_cli_help_lists_every_verb_and_flag_and_cli_arity_rejects_missing_extra_args() -> Res<()>
{
    let text = cli::HELP.to_owned();
    assert!(text.contains("Commands:") && text.contains("Options:"));
    for (name, _) in COMMANDS {
        assert!(text.contains(name));
    }
    let flags: [&str; 21] = [
        "-d",
        "--delimiter",
        "--tsv",
        "-q",
        "--quote",
        "--comment",
        "--max-field-bytes",
        "--jobs",
        "--start",
        "--len",
        "-o",
        "--output",
        "--stride",
        "--no-headers",
        "--strict",
        "--bom",
        "--keep-bom",
        "-h",
        "--help",
        "-V",
        "--version",
    ];
    for fl in flags {
        assert!(text.contains(fl));
    }
    {
        let mut host = Fake::new(Stdio::Capture, Jobs::StreamOnly);
        assert_eq!(exec_words(&mut host, &words!["--help"]), 0);
        assert_eq!(host.stdout_text()?, text);
        host.out.clear();
        assert_eq!(exec_words(&mut host, &words!["-h"]), 0);
        assert_eq!(host.stdout_text()?, text);
        host.out.clear();
        assert_eq!(exec_words(&mut host, &words!["--version"]), 0);
        assert_eq!(host.stdout_text()?, format!("{TOOL} {VERSION_TRIPLE}\n"));
    }
    // Missing and extra command operands, plus missing option values and negative integer flags.
    assert!(words_message(&words!["stats"]).contains("'stats' requires COL"));
    assert!(words_message(&words!["select"]).contains("'select' requires a column list"));
    assert!(words_message(&words!["filter", "1", "=="]).contains("'filter' requires COL OP VAL"));
    assert!(
        words_message(&words!["count", "a.csv", "b.csv"])
            .contains("unexpected argument 'b.csv' for 'count'")
    );
    assert!(cmd_refused(&words!["count", "-d"]));
    assert!(cmd_refused(&words!["count", "--delimiter"]));
    assert!(cmd_refused(&words!["slice", "--start"]));
    assert!(cmd_refused(&words!["slice", "--len"]));
    assert!(cmd_refused(&words!["index", "-o"]));
    assert!(cmd_refused(&words!["count", "--completions"]));
    assert!(words_message(&words!["slice", "--len=-2"]).contains("non-negative"));
    assert!(words_message(&words!["index", "--stride=-3", "f.csv"]).contains("non-negative"));
    assert!(words_message(&words!["index", "--stride", "-4", "f.csv"]).contains("non-negative"));
    // Option value consuming `-` or `-h` must not leak into operands or help.
    assert!(words_message(&words!["count", "-d", "-h"]).contains("delimiter must be one byte"));
    let dash_delim = parse_words(&words!["count", "-d", "-"])?;
    assert!(dash_delim.dialect.delimiter == b'-' && matches!(dash_delim.input, Input::Implicit));
    // `std/cli` stops a short cluster at unknown `-x`, so `--len=-1` is rejected (not swallowed by `-d`).
    assert!(words_message(&words!["-hxd", "--len=-1"]).contains("non-negative"));
    {
        let mut host = Fake::new(Stdio::Capture, Jobs::StreamOnly);
        // Bundled `-ho<raw>` and `-Vo<raw>` are not exempted from UTF-8 validation.
        assert_eq!(exec(&mut host, &[raw_arg("-ho", &[0xff_u8])]), 2);
        assert!(host.stderr_text()?.contains(&bad_utf8(1, 3, 0xff)));
        host.err.clear();
        assert_eq!(exec(&mut host, &[raw_arg("-Vo", &[0xff_u8])]), 2);
        assert!(host.stderr_text()?.contains(&bad_utf8(1, 3, 0xff)));
        host.err.clear();
        assert_eq!(
            exec(&mut host, &[raw_arg("-hxd", &[]), raw_arg("--len=-1", &[])]),
            2
        );
        // Standalone `-o<raw>` and `--output=<raw>` remain raw `OsPath` bytes on POSIX.
        if cfg!(unix) {
            let raw_o = raw_arg("-o", &[0xff_u8]);
            let parsed_o =
                parse_raw(&[raw_arg("index", &[]), raw_o.clone(), raw_arg("f.csv", &[])])?;
            assert!(matches!(&parsed_o.output, Some(p) if p.as_os_str().as_bytes() == b"\xff"));
            let raw_eq = raw_arg("--output=", &[0xfe_u8]);
            let parsed_eq = parse_raw(&[raw_arg("index", &[]), raw_eq, raw_arg("f.csv", &[])])?;
            assert!(matches!(&parsed_eq.output, Some(p) if p.as_os_str().as_bytes() == b"\xfe"));
            host.err.clear();
            assert_eq!(exec(&mut host, &[raw_o, raw_arg("--help", &[])]), 0);
        }
    }
    Ok(())
}

#[test]
fn unified_csv_quote_emission_handles_delimiters_quotes_cr_lf_custom_dialects_comments_and_empty_fields()
-> Res<()> {
    let rfc = Options::RFC4180;
    let strict = csv::Options {
        strict_quotes: true,
        ..Options::RFC4180
    };
    let tsv = Options::TSV;
    let semi = csv::Options {
        delimiter: b';',
        quote: b'\'',
        strict_quotes: true,
        ..Options::RFC4180
    };
    let hash: Option<u8> = Some(b'#');
    // write_field_for across plain, quoted, escaped, and cross-dialect rewrites.
    assert_eq!(
        fmt_field(0, "plain", Quoting::Plain, rfc, rfc, None)?,
        "plain"
    );
    assert_eq!(fmt_field(0, "", Quoting::Plain, rfc, rfc, None)?, "");
    assert_eq!(
        fmt_field(0, "a,b", Quoting::Quoted, rfc, rfc, None)?,
        "\"a,b\""
    );
    assert_eq!(
        fmt_field(0, "a\nb", Quoting::Quoted, rfc, rfc, None)?,
        "\"a\nb\""
    );
    assert_eq!(
        fmt_field(0, "a\rb", Quoting::Quoted, rfc, rfc, None)?,
        "\"a\rb\""
    );
    assert_eq!(
        fmt_field(0, "a\r\nb", Quoting::Quoted, rfc, rfc, None)?,
        "\"a\r\nb\""
    );
    assert_eq!(
        fmt_field(0, "unneeded", Quoting::Quoted, rfc, rfc, None)?,
        "unneeded"
    );
    assert_eq!(
        fmt_field(0, "a\"\"b", Quoting::Escaped, rfc, rfc, None)?,
        "\"a\"\"b\""
    );
    assert_eq!(
        fmt_field(0, "a\"b", Quoting::Plain, rfc, rfc, None)?,
        "\"a\"\"b\""
    );
    assert_eq!(
        fmt_field(0, "a\tb", Quoting::Plain, strict, tsv, None)?,
        "\"a\tb\""
    );
    assert_eq!(
        fmt_field(0, "a\"b", Quoting::Plain, semi, tsv, None)?,
        "\"a\"\"b\""
    );
    assert_eq!(
        fmt_field(0, "a;b", Quoting::Quoted, semi, semi, None)?,
        "'a;b'"
    );
    assert_eq!(
        fmt_field(0, "it''s", Quoting::Escaped, semi, semi, None)?,
        "'it''s'"
    );
    assert_eq!(
        fmt_field(
            0,
            "it's",
            Quoting::Plain,
            csv::Options {
                delimiter: b';',
                quote: b'\'',
                ..Options::RFC4180
            },
            csv::Options {
                delimiter: b';',
                quote: b'\'',
                ..Options::RFC4180
            },
            None
        )?,
        "'it''s'"
    );
    assert_eq!(
        fmt_field(0, "#note", Quoting::Plain, rfc, rfc, hash)?,
        "\"#note\""
    );
    assert_eq!(
        fmt_field(1, "#note", Quoting::Plain, rfc, rfc, hash)?,
        "#note"
    );
    // emit_normalized_lf_row shares the same quoting, comment-guard, and single-empty-row rules.
    assert_eq!(fmt_norm_row("\n", rfc, None)?, "\n");
    assert_eq!(fmt_norm_row("\"\"\n", rfc, None)?, "\"\"\n");
    assert_eq!(fmt_norm_row("\"\",b\n", rfc, None)?, ",b\n");
    assert_eq!(fmt_norm_row("a,\"\"\n", rfc, None)?, "a,\n");
    assert_eq!(
        fmt_norm_row("\"abc\",\"d,e\",\"f\"\"g\",\"h\ni\"\n", rfc, None)?,
        "abc,\"d,e\",\"f\"\"g\",\"h\ni\"\n"
    );
    assert_eq!(fmt_norm_row("#c,#d\n", rfc, hash)?, "\"#c\",#d\n");
    assert_eq!(fmt_norm_row("\"#c\",\"#d\"\n", rfc, hash)?, "\"#c\",#d\n");
    assert_eq!(
        fmt_norm_row("'x';'y;z';'it''s'\n", semi, None)?,
        "x;'y;z';'it''s'\n"
    );
    assert_eq!(fmt_norm_row("''\n", semi, None)?, "''\n");
    // Place escaped, multiline, empty, padded, and NUL-bearing rows before >= 128 B of filler so
    // `visit_quoted`'s 64-byte SIMD scanner (which keeps a 65-byte lookahead) processes them directly.
    let mut big = String::from("k,v,w\n");
    big.push_str("1,\"x\"\"y\",\"m\nn\"\n");
    big.push_str("1,\"\",\"\"\n");
    big.push_str("1, lead ,\" trail \"\n");
    big.push_str("1,\"a\x00b\",\"c\x00d,e\"\n");
    for _ in 0..10 {
        big.push_str("1,\"plain\",\"a,b\"\n");
    }
    let mut want_flt = String::from("k,v,w\n");
    want_flt.push_str("1,\"x\"\"y\",\"m\nn\"\n");
    want_flt.push_str("1,,\n");
    want_flt.push_str("1, lead , trail \n");
    want_flt.push_str("1,a\x00b,\"c\x00d,e\"\n");
    for _ in 0..10 {
        want_flt.push_str("1,plain,\"a,b\"\n");
    }
    assert_eq!(
        run_stream_text(&words!["filter", "k", "==", "1"], &big)?,
        want_flt
    );
    let mut want_sel = String::from("w,v,w\n");
    want_sel.push_str("\"m\nn\",\"x\"\"y\",\"m\nn\"\n");
    want_sel.push_str(",,\n");
    want_sel.push_str(" trail , lead , trail \n");
    want_sel.push_str("\"c\x00d,e\",a\x00b,\"c\x00d,e\"\n");
    for _ in 0..10 {
        want_sel.push_str("\"a,b\",plain,\"a,b\"\n");
    }
    assert_eq!(run_stream_text(&words!["select", "3,2,3"], &big)?, want_sel);
    Ok(())
}

fn assert_chunk_parity(words: &[std::ffi::OsString], data: &[u8]) -> Res<()> {
    let want = run_stream_text(words, data)?;
    let sizes: [usize; 5] = [1, 7, 63, 64, 65536];
    for si in 0..5 {
        let got = run_stream_chunked(words, data, sizes[si])?;
        assert_eq!(got, want);
    }
    Ok(())
}

#[test]
fn crlf_fast_paths_cover_every_64_byte_shift_offset_multi_cr_blocks_tabs_quotes_and_bare_cr_bailout()
-> Res<()> {
    // Each 65-byte body row steps CR by 1 mod 64 (gcd(65, 64) == 1) with > 64 B between CRs,
    // so every single-CR 64-byte block offset 0..=63 is exercised; tail adds multi-CR blocks.
    let mut buf = Vec::<u8>::new();
    push_str(&mut buf, "a,b,n\r\n");
    for r in 10..80 {
        let mut pad = Vec::<u8>::new();
        for _ in 0..57 {
            pad.push(b'x');
        }
        buf.extend_from_slice(&pad);
        push_str(&mut buf, format!(",ok,{r}\r\n"))
    }
    for _ in 0..8 {
        push_str(&mut buf, "\r\n1,2,3\r\n")
    }
    push_str(&mut buf, "4,5\r\n6,7,8\r\n");
    let crlf = &buf;
    let mut seen_offs = 0;
    let mut multi_cr = 0;
    let mut blk = 7;
    while blk + 64 <= crlf.len() {
        let mut cnt = 0;
        let mut off = 0;
        for j in 0..64 {
            if crlf[blk + j] == 13_u8 {
                cnt += 1;
                off = j;
            }
        }
        if cnt == 1 {
            seen_offs |= 1 << off;
        } else if cnt > 1 {
            multi_cr += 1;
        }
        blk += 64;
    }
    assert!(seen_offs == usize::MAX && multi_cr > 0);
    assert_chunk_parity(&words!["to-tsv", "-"], crlf)?;
    assert_chunk_parity(&words!["slice", "--start", "0", "--len", "0", "-"], crlf)?;
    assert_chunk_parity(&words!["slice", "--start", "0", "--len", "3", "-"], crlf)?;
    assert_chunk_parity(&words!["slice", "--start", "10", "--len", "25", "-"], crlf)?;
    assert_chunk_parity(&words!["slice", "--start", "72", "--len", "10", "-"], crlf)?;
    assert_chunk_parity(&words!["slice", "--start", "999", "-"], crlf)?;
    assert_chunk_parity(&words!["stats", "n", "-"], crlf)?;
    assert_chunk_parity(&words!["stats", "a", "-"], crlf)?;
    assert_chunk_parity(&words!["filter", "b", "==", "ok", "-"], crlf)?;
    assert_chunk_parity(&words!["filter", "n", ">", "35", "-"], crlf)?;
    // TSV-to-TSV CRLF and embedded-tab bailout.
    let mut tsv = Vec::<u8>::new();
    push_str(&mut tsv, "k\tv\r\n");
    for i in 0..40 {
        push_str(&mut tsv, format!("row_{i}\tval_{i}\r\n"))
    }
    assert_chunk_parity(&words!["--tsv", "to-tsv", "-"], &tsv)?;
    let mut with_tab = Vec::<u8>::new();
    push_str(&mut with_tab, "k,v\r\n");
    for i in 0..30 {
        push_str(&mut with_tab, format!("r{i},a\tb\r\n"))
    }
    assert_chunk_parity(&words!["to-tsv", "-"], &with_tab)?;
    // Bare CR and quote after CR must bail out without corrupting output or stats Moments.
    let mut bare = Vec::<u8>::new();
    push_str(&mut bare, "k,n\r\n");
    for i in 0..20 {
        push_str(&mut bare, format!("p{i},{i}\r\n"))
    }
    push_str(&mut bare, "q,100\rraw,200\r\n");
    assert_chunk_parity(&words!["to-tsv", "-"], &bare)?;
    assert_chunk_parity(&words!["slice", "--start", "5", "--len", "20", "-"], &bare)?;
    assert_chunk_parity(&words!["stats", "n", "-"], &bare)?;
    assert_chunk_parity(&words!["filter", "k", "==", "p5", "-"], &bare)?;
    let mut qafter = Vec::<u8>::new();
    push_str(&mut qafter, "k,n\r\n");
    for i in 0..30 {
        push_str(&mut qafter, format!("p{i},10\r\n"))
    }
    push_str(&mut qafter, "q,\"20\"\r\n");
    assert_chunk_parity(&words!["stats", "n", "-"], &qafter)?;
    assert_eq!(
        run_stream_text(&words!["stats", "n", "-"], &qafter)?,
        "count,sum,min,max,mean,stddev\n31,320.0,10.0,20.0,10.32258064516129,1.7668469596940843\n"
    );
    Ok(())
}

#[test]
fn filter_plain_fast_path_handles_sparse_needle_skip_dense_bailout_2_53_boundary_and_impossible_needles()
-> Res<()> {
    let mut buf = Vec::<u8>::new();
    push_str(&mut buf, "id,tag,email,amt\n");
    for i in 0..400 {
        let tag = if i % 2 == 0 {
            "US"
        } else if i == 37 {
            "rare_tag"
        } else {
            "USD"
        };
        let em = if i % 11 == 0 {
            "ab@xy_xy.org"
        } else {
            &format!("u{i}@other.net")
        };
        push_str(&mut buf, format!("row_{i},{tag},{em},{i}.5\n"))
    }
    push_str(&mut buf, "rare_tag,other,x@y,1\n");
    push_str(&mut buf, "\n");
    push_str(&mut buf, "ragged_only\n");
    push_str(&mut buf, "id_e,,e@f,\n");
    let data = &buf;
    // Sparse ==, false-positive substring (USD vs US), wrong column, col 0, repeated contains on one row.
    assert_chunk_parity(&words!["filter", "tag", "==", "rare_tag", "-"], data)?;
    assert_chunk_parity(&words!["filter", "id", "==", "rare_tag", "-"], data)?;
    assert_chunk_parity(&words!["filter", "tag", "==", "US", "-"], data)?;
    // triggers dense Mode A -> Mode B handoff
    assert_chunk_parity(&words!["filter", "tag", "!=", "US", "-"], data)?;
    assert_chunk_parity(&words!["filter", "email", "contains", "xy", "-"], data)?;
    assert_chunk_parity(
        &words!["filter", "email", "contains", "@other.net", "-"],
        data,
    )?;
    assert_chunk_parity(&words!["filter", "tag", "==", "", "-"], data)?;
    assert_chunk_parity(&words!["filter", "id", "==", "", "-"], data)?;
    // Needles containing delimiter/LF/CR cannot match any plain cell.
    assert_chunk_parity(&words!["filter", "tag", "==", "a,b", "-"], data)?;
    assert_chunk_parity(&words!["filter", "tag", "contains", "a\nb", "-"], data)?;
    assert_chunk_parity(&words!["filter", "tag", "!=", "a,b", "-"], data)?;
    // Exact i64 vs f64 boundary around 2^53 (15-digit vs 16-digit).
    let mut nbuf = Vec::<u8>::new();
    push_str(&mut nbuf, "k,v\n");
    for i in 0..16 {
        push_str(&mut nbuf, format!("p{i},0\n"))
    }
    let vals: [&str; 12] = [
        "-9007199254740993",
        "-9007199254740992",
        "-0.0",
        "0",
        "999999999999999",
        "9007199254740992",
        "9007199254740993",
        "1e20",
        "nan",
        "inf",
        "abc",
        "",
    ];
    for i in 0..12 {
        push_str(&mut nbuf, format!("n{i},{}\n", vals[i]))
    }
    let nd = &nbuf;
    for op in [">", ">=", "<", "<="] {
        assert_chunk_parity(&words!["filter", "v", op, "9007199254740992", "-"], nd)?;
        assert_chunk_parity(&words!["filter", "v", op, "-9007199254740992", "-"], nd)?;
        assert_chunk_parity(&words!["filter", "v", op, "0", "-"], nd)?;
    }
    let gt = run_stream_text(&words!["filter", "v", ">", "9007199254740992", "-"], nd)?;
    assert_eq!(gt, "k,v\nn6,9007199254740993\nn7,1e20\n");
    Ok(())
}

#[test]
fn to_json_and_dump_utf_8_plain_and_quoted_fast_paths_match_slow_path_and_report_exact_badutf8()
-> Res<()> {
    let mut ubuf = Vec::<u8>::new();
    push_str(
        &mut ubuf,
        "id,name,city,this_is_a_very_long_header_key_over_32_bytes\n",
    );
    for i in 0..20 {
        push_str(&mut ubuf, format!("{i},René_{i},東京,café_\x7f_{i}\n"))
    }
    assert_chunk_parity(&words!["to-json", "-"], &ubuf)?;
    assert_chunk_parity(&words!["dump", "-"], &ubuf)?;
    // Quoted UTF-8 + escaped quotes + multiline + blank lines + >32B header.
    let mut qbuf = Vec::<u8>::new();
    push_str(
        &mut qbuf,
        "id,note,this_is_a_very_long_header_key_over_32_bytes\n",
    );
    for i in 0..20 {
        push_str(
            &mut qbuf,
            format!("{i},\"café, \"\"{i}\"\"\n東京\",\"plain_{i}\"\n"),
        )
    }
    push_str(
        &mut qbuf,
        "\n\"\"\n99,\"a_very_long_field_value_exceeding_thirty_two_bytes_total\",z\n",
    );
    assert_chunk_parity(&words!["to-json", "-"], &qbuf)?;
    assert_chunk_parity(&words!["--no-headers", "to-json", "-"], &qbuf)?;
    assert_chunk_parity(&words!["dump", "-"], &qbuf)?;
    assert_chunk_parity(&words!["slice", "--start", "5", "--len", "18", "-"], &qbuf)?;
    // Backslash and control byte bailout.
    let mut esc = Vec::<u8>::new();
    push_str(&mut esc, "k,v\r\n");
    for i in 0..20 {
        push_str(&mut esc, format!("{i},a\\b\tc\r\n"))
    }
    assert_chunk_parity(&words!["to-json", "-"], &esc)?;
    // Invalid UTF-8 in plain >=128B chunk reports exact 1-based line and field byte.
    let mut bad = Vec::<u8>::new();
    push_str(&mut bad, "k,v\n");
    for i in 0..20 {
        push_str(&mut bad, format!("{i},café_ok\n"))
    }
    push_str(&mut bad, "99,ab");
    bad.push(0xff_u8);
    push_str(&mut bad, "cd\n");
    let err_line: usize = match (|| -> Result<_, Fault> {
        let _ = run_stream_text(&words!["to-json", "-"], &bad)?;
        Ok(0)
    })() {
        Ok(x) => x,
        Err(Fault::Utf8 { line, byte }) => {
            assert_eq!(byte, 3);
            line
        }
        Err(e) => return Err(e),
    };
    assert_eq!(err_line, 22);
    // json_ascii delegates to scan_json_chunk cleanly.
    assert!(is_clean("hello\n\x7f".as_bytes()));
    assert!(!is_clean("hello\r\n".as_bytes()));
    assert!(!is_clean("hello\\world".as_bytes()));
    assert!(!is_clean("hello\tworld".as_bytes()));
    assert!(!is_clean("café".as_bytes()));
    assert_eq!(
        classify("café\n".as_bytes(), 34_u8),
        Text::Plain {
            crlf: false,
            ascii: false
        }
    );
    assert_eq!(
        classify("café\r\n".as_bytes(), 34_u8),
        Text::Plain {
            crlf: true,
            ascii: false
        }
    );
    assert_eq!(
        classify("\"café\"\n".as_bytes(), 34_u8),
        Text::Quoted { ascii: false }
    );
    Ok(())
}

#[test]
fn resolve_selector_core_matches_across_indexed_wide_headers_spaces_quotes_and_errors() -> Res<()> {
    let hdr_s = " a ,c1,c2,c3,c4,c5,c6,c7,c8,\"Cost, USD\",\"q\"\"h\"\n";
    let mut spans: Vec<csv::FieldSpan> = vec![];
    let opts = Options::RFC4180;
    let _ = csv::parse_row(hdr_s.as_bytes(), 0, &opts, 1, &mut spans)?;
    // 10 items (> 8) on 11 headers (> 8) activates hdr_map; compare with single-column linear lookup.
    let spec = " a ,c2,c3,c4,c5,c6,c7,c8,\"Cost, USD\",\"q\"\"h\"";
    let got = resolve_cols(spec, hdr_s.as_ref(), &spans, Some(spans.len()), true, opts)?;
    assert_eq!(got.len(), 10);
    assert!(got[0] == 0 && got[8] == 9 && got[9] == 10);
    assert_eq!(
        resolve_col(
            "Cost, USD",
            hdr_s.as_ref(),
            &spans,
            Some(spans.len()),
            true,
            opts
        )?,
        9
    );
    let no_hdr_err = match (|| -> Result<_, Fault> {
        let _ = resolve_cols(spec, hdr_s.as_ref(), &spans, Some(spans.len()), false, opts)?;
        Ok(false)
    })() {
        Ok(x) => x,
        Err(Fault::Usage(_)) => true,
        Err(e) => panic!("{e}"),
    };
    assert!(no_hdr_err);
    Ok(())
}

#[test]
fn indexed_slice_plain_lf_and_crlf_fast_path_matches_streaming_across_64_kib_and_unterminated_tail()
-> Res<()> {
    {
        let mut host = Fake::new(Stdio::Capture, Jobs::System);
        let root = fresh_dir("bcsv_idx_plain")?;
        for mode in 0..2 {
            let eol = if mode == 0 { "\n" } else { "\r\n" };
            let path = format!("{root}/plain_{mode}.csv");
            let mut b = Vec::<u8>::with_capacity(140000);
            push_str(&mut b, format!("id,val,tag{eol}"));
            for i in 0..4000 {
                push_str(&mut b, format!("r{i},value_{i},tag_{}{eol}", i % 17))
            }
            push_str(&mut b, "last,unterminated,tail");
            let hdr_hash = fnv1a(&b[0..4096]);
            write_file(&path, &b)?;
            host.out.clear();
            assert_eq!(
                exec_words(
                    &mut host,
                    &words!["slice", "--start", "300", "--len", "3000", path.clone()]
                ),
                0_u8
            );
            let want_mid = host.stdout_text()?;
            host.out.clear();
            assert_eq!(
                exec_words(
                    &mut host,
                    &words!["slice", "--start", "3995", "--len", "20", path.clone()]
                ),
                0_u8
            );
            let want_tail = host.stdout_text()?;
            assert_eq!(
                exec_words(&mut host, &words!["index", "--stride", "128", path.clone()]),
                0_u8
            );
            let idx_path = format!("{path}.idx");
            let idx_raw = read_file(&idx_path)?;
            let src_st = stat(&path)?;
            let src_fd = open_file(&path)?;
            let slc_opts = parse_words(&words![
                "slice",
                "--start",
                "300",
                "--len",
                "3000",
                path.clone()
            ])?;
            let stamp = source_stamp(&src_fd).unwrap_or(Stamp { ctime: 0, inode: 0 });
            assert!(
                decode_checked(&idx_raw, &slc_opts, size_and_time(&src_st), stamp, hdr_hash)
                    .is_some()
            );
            if cfg!(unix) {
                set_mtime_after(&idx_path, stamp.ctime)?;
                assert!(load_index(&src_fd, &path, &slc_opts, stamp).is_some());
            }
            host.out.clear();
            assert_eq!(
                exec_words(
                    &mut host,
                    &words!["slice", "--start", "300", "--len", "3000", path.clone()]
                ),
                0_u8
            );
            assert_eq!(host.stdout_text()?, want_mid);
            host.out.clear();
            assert_eq!(
                exec_words(
                    &mut host,
                    &words!["slice", "--start", "3995", "--len", "20", path.clone()]
                ),
                0_u8
            );
            assert_eq!(host.stdout_text()?, want_tail);
        }
    }
    Ok(())
}

#[test]
fn filter_plain_fast_path_bails_out_linearly_on_dense_post_8_kib_hits_and_long_non_matching_prefixes()
-> Res<()> {
    // 1. Long col-0 prefix starting at 8192 with 56,000 'a's, flanked by matching rows in one 64 KiB chunk.
    let mut b1 = Vec::<u8>::with_capacity(65000);
    push_str(&mut b1, "a,b\np,aa\n");
    for _ in 0..8192 {
        b1.push(b'x');
    }
    for _ in 0..56000 {
        b1.push(b'a');
    }
    push_str(&mut b1, ",z\nq,aa\ny,nope\naa,end\n");
    let d1 = &b1;
    let want1 = "a,b\np,aa\nq,aa\n";
    assert_eq!(
        run_stream_text(&words!["filter", "b", "contains", "aa", "-"], d1)?,
        want1
    );
    assert_eq!(
        run_stream_chunked(&words!["filter", "b", "contains", "aa", "-"], d1, 63)?,
        want1
    );
    assert_eq!(
        run_stream_chunked(&words!["filter", "b", "contains", "aa", "-"], d1, 65536)?,
        want1
    );
    // 2. High-column exact match after 8 KiB prefix (no match in row, then a matching row in same chunk).
    let mut b2 = Vec::<u8>::with_capacity(65000);
    for _ in 0..8192 {
        b2.push(b'x');
    }
    for _ in 0..7999 {
        push_str(&mut b2, ",aa")
    }
    push_str(&mut b2, ",no\n");
    let match_start = b2.len();
    b2.push(b'y');
    for _ in 0..8000 {
        push_str(&mut b2, ",aa")
    }
    b2.push(b'\n');
    let d2 = &b2;
    let got2 = run_stream_text(
        &words!["--no-headers", "filter", "8001", "==", "aa", "-"],
        d2,
    )?;
    assert_eq!(
        got2,
        run_stream_chunked(
            &words!["--no-headers", "filter", "8001", "==", "aa", "-"],
            d2,
            64
        )?
    );
    assert_eq!(got2.len(), d2.len() - match_start);
    // 3. Very-high-column (20001) exact match after 8 KiB with 12,000 ',aa' hits (no matching row).
    let mut b3 = Vec::<u8>::with_capacity(65000);
    for _ in 0..20000 {
        b3.push(b',');
    }
    b3.push(b'\n');
    for _ in 0..8192 {
        b3.push(b'x');
    }
    for _ in 0..12000 {
        push_str(&mut b3, ",aa")
    }
    b3.push(b'\n');
    let d3 = &b3;
    assert_eq!(
        run_stream_text(
            &words!["--no-headers", "filter", "20001", "==", "aa", "-"],
            d3
        )?,
        ""
    );
    // 4. Sparse first 10 KiB (0 hits) followed by dense hits (> 1 per 342 B) triggering density bailout.
    let mut b4 = Vec::<u8>::with_capacity(16000);
    push_str(&mut b4, "id,tag\n0,US\n");
    for i in 0..1000 {
        push_str(&mut b4, format!("{i},OTHER_VAL\n"))
    }
    for i in 0..100 {
        push_str(&mut b4, format!("m{i},US\n"))
    }
    let d4 = &b4;
    let want4 = run_stream_chunked(&words!["filter", "tag", "==", "US", "-"], d4, 64)?;
    assert_eq!(
        run_stream_text(&words!["filter", "tag", "==", "US", "-"], d4)?,
        want4
    );
    assert_eq!(
        run_stream_chunked(&words!["filter", "tag", "==", "US", "-"], d4, 65536)?,
        want4
    );
    Ok(())
}

fn verify_comment_index(
    host: &mut Fake,
    root: &str,
    name: &str,
    data: &[u8],
    headers: bool,
    want_bom: usize,
    want_data_start: usize,
    want_rows: usize,
    want_cols: usize,
    want_offsets: &[usize],
    want_count: &str,
    slice_start: &str,
    slice_len: &str,
    want_slice: &str,
) -> Res<()> {
    let path = format!("{root}/{name}.csv");
    let mut buf = Vec::<u8>::with_capacity(data.len());
    buf.extend_from_slice(data);
    let sample_len = if data.len() < 4096 { data.len() } else { 4096 };
    let hdr_hash = fnv1a(&data[0..sample_len]);
    write_file(&path, &buf)?;
    let idx_words = if headers {
        words!["--comment", "#", "index", "--stride", "1", path.clone()].to_vec()
    } else {
        words![
            "--no-headers",
            "--comment",
            "#",
            "index",
            "--stride",
            "1",
            path.clone()
        ]
        .to_vec()
    };
    assert_eq!(exec_words(host, &idx_words), 0_u8);
    let idx_path = format!("{path}.idx");
    let idx_raw = read_file(&idx_path)?;
    let src_st = stat(&path)?;
    let src_fd = open_file(&path)?;
    let stamp = source_stamp(&src_fd).unwrap_or(Stamp { ctime: 0, inode: 0 });
    drop(src_fd);
    let cnt_words = if headers {
        words!["--comment", "#", "count", path.clone()].to_vec()
    } else {
        words!["--no-headers", "--comment", "#", "count", path.clone()].to_vec()
    };
    let cnt_opts = parse_words(&cnt_words)?;
    let Some(idx) = decode_checked(&idx_raw, &cnt_opts, size_and_time(&src_st), stamp, hdr_hash)
    else {
        panic!("not reached");
    };
    assert_eq!(idx.bom, want_bom);
    assert_eq!(idx.data_start, want_data_start);
    assert_eq!(idx.rows, want_rows);
    assert_eq!(idx.columns, want_cols);
    assert_eq!(idx.offsets.len(), want_offsets.len());
    for i in 0..want_offsets.len() {
        assert_eq!(idx.offsets[i], want_offsets[i]);
    }
    if cfg!(unix) {
        set_mtime_after(&idx_path, stamp.ctime)?;
        let chk_fd = open_file(&path)?;
        let loaded = load_index(&chk_fd, &path, &cnt_opts, stamp).is_some();
        drop(chk_fd);
        assert!(loaded);
    }
    host.out.clear();
    assert_eq!(exec_words(host, &cnt_words), 0_u8);
    assert_eq!(host.stdout_text()?, want_count);
    let slc_words = if headers {
        words![
            "--comment",
            "#",
            "slice",
            "--start",
            slice_start,
            "--len",
            slice_len,
            path.clone()
        ]
        .to_vec()
    } else {
        words![
            "--no-headers",
            "--comment",
            "#",
            "slice",
            "--start",
            slice_start,
            "--len",
            slice_len,
            path.clone()
        ]
        .to_vec()
    };
    host.out.clear();
    assert_eq!(exec_words(host, &slc_words), 0_u8);
    assert_eq!(host.stdout_text()?, want_slice);
    Ok(())
}

#[test]
fn bcsv_index_records_data_start_offset_after_post_header_comments() -> Res<()> {
    let _: () = {
        let mut host = Fake::new(Stdio::Capture, Jobs::System);
        let root = fresh_dir("bcsv_idx_comment")?;
        let no_offs: Vec<usize> = vec![];
        // Header + 0 comments + data.
        verify_comment_index(
            &mut host,
            &root.to_string(),
            "none",
            "h1,h2\n1,2\n3,4\n".as_ref(),
            true,
            0,
            6,
            2,
            2,
            &[6, 10],
            "2\t2\n",
            "1",
            "1",
            "h1,h2\n3,4\n",
        )?;
        // Header + single post-header comment + data.
        verify_comment_index(
            &mut host,
            &root.to_string(),
            "one",
            "h1,h2\n#note\n1,2\n".as_ref(),
            true,
            0,
            12,
            1,
            2,
            &[12],
            "1\t2\n",
            "0",
            "1",
            "h1,h2\n1,2\n",
        )?;
        // Header + multiple comments (LF, CRLF, unbalanced quote) + mid-file comment + data.
        verify_comment_index(
            &mut host,
            &root.to_string(),
            "multi",
            "h1,h2\n#c1\n#c2 \"q\r\n#c3\n1,2\n#mid\n3,4\n".as_ref(),
            true,
            0,
            22,
            2,
            2,
            &[22, 31],
            "2\t2\n",
            "1",
            "1",
            "h1,h2\n3,4\n",
        )?;
        // Header + post-header comment + blank line (preserved as row 0) + data.
        verify_comment_index(
            &mut host,
            &root.to_string(),
            "blank",
            "h1,h2\n#note\n\n1,2\n".as_ref(),
            true,
            0,
            12,
            2,
            2,
            &[12, 13],
            "2\t2\n",
            "1",
            "1",
            "h1,h2\n1,2\n",
        )?;
        // Header + comments + EOF (terminated and unterminated, 0 data rows).
        verify_comment_index(
            &mut host,
            &root.to_string(),
            "eof_term",
            "h1,h2\n#c1\n#c2\n".as_ref(),
            true,
            0,
            14,
            0,
            2,
            &no_offs,
            "0\t2\n",
            "0",
            "5",
            "h1,h2\n",
        )?;
        verify_comment_index(
            &mut host,
            &root.to_string(),
            "eof_unterm",
            "h1,h2\n#tail".as_ref(),
            true,
            0,
            11,
            0,
            2,
            &no_offs,
            "0\t2\n",
            "0",
            "5",
            "h1,h2\n",
        )?;
        // No header + leading comments + data, and comments-only EOF.
        verify_comment_index(
            &mut host,
            &root.to_string(),
            "nohdr",
            "#lead1\n#lead2\n1,2\n#mid\n3,4\n".as_ref(),
            false,
            0,
            14,
            2,
            2,
            &[14, 23],
            "2\t2\n",
            "1",
            "1",
            "3,4\n",
        )?;
        verify_comment_index(
            &mut host,
            &root.to_string(),
            "nohdr_only",
            "#only\n".as_ref(),
            false,
            0,
            6,
            0,
            0,
            &no_offs,
            "0\t0\n",
            "0",
            "5",
            "",
        )?;
        // UTF-8 BOM + header + post-header comment + data.
        let mut bom_after = Vec::<u8>::new();
        bom_after.push(0xef_u8);
        bom_after.push(0xbb_u8);
        bom_after.push(0xbf_u8);
        push_str(&mut bom_after, "h1,h2\n#note\n1,2\n");
        verify_comment_index(
            &mut host,
            &root.to_string(),
            "bom_after",
            bom_after.as_ref(),
            true,
            3,
            15,
            1,
            2,
            &[15],
            "1\t2\n",
            "0",
            "1",
            "h1,h2\n1,2\n",
        )?;
        // UTF-8 BOM + leading comment + quoted comment-marker header + post-header comment + data.
        let mut bom_both = Vec::<u8>::new();
        bom_both.push(0xef_u8);
        bom_both.push(0xbb_u8);
        bom_both.push(0xbf_u8);
        push_str(&mut bom_both, "#lead\n\"#h\",v\n#skip\n\"#r0\",10\n2,20\n");
        verify_comment_index(
            &mut host,
            &root.to_string(),
            "bom_both",
            bom_both.as_ref(),
            true,
            3,
            22,
            2,
            2,
            &[22, 31],
            "2\t2\n",
            "0",
            "1",
            "\"#h\",v\n\"#r0\",10\n",
        )?;
        // Post-header comment crossing IN_CHUNK (65536) with CRLF split across bytes 65535 and 65536.
        let mut big = Vec::<u8>::with_capacity(65544);
        push_str(&mut big, "h1,h2\n#");
        for _ in 0..65528 {
            big.push(b'x');
        }
        push_str(&mut big, "\r\n1,2\n");
        verify_comment_index(
            &mut host,
            &root.to_string(),
            "split_crlf",
            big.as_ref(),
            true,
            0,
            65537,
            1,
            2,
            &[65537],
            "1\t2\n",
            "0",
            "1",
            "h1,h2\n1,2\n",
        )?
    };
    Ok(())
}

#[test]
fn bcsv_indexed_slice_bounds_header_reads_across_large_post_header_comments() -> Res<()> {
    {
        let mut host = Fake::new(Stdio::Capture, Jobs::System);
        let root = fresh_dir("bcsv_idx_hdr_bound")?;
        let path = format!("{root}/huge_comment.csv");
        let comment_body = CHUNK * 3;
        let data_start = 6 + 1 + comment_body + 1;
        let mut buf = Vec::<u8>::with_capacity(data_start + 4);
        push_str(&mut buf, "h1,h2\n#");
        for _ in 0..comment_body {
            buf.push(b'x');
        }
        push_str(&mut buf, "\n1,2\n");
        write_file(&path, &buf)?;
        assert_eq!(
            exec_words(
                &mut host,
                &words!["--comment", "#", "index", "--stride", "1", path.clone()]
            ),
            0_u8
        );
        if cfg!(unix) {
            let src_fd = open_file(&path)?;
            let stamp = source_stamp(&src_fd).unwrap_or(Stamp { ctime: 0, inode: 0 });
            set_mtime_after(format!("{path}.idx"), stamp.ctime)?;
            let slc0 = parse_words(&words![
                "--comment",
                "#",
                "slice",
                "--start",
                "0",
                "--len",
                "0",
                path.clone()
            ])?;
            let slc1 = parse_words(&words![
                "--comment",
                "#",
                "slice",
                "--start",
                "0",
                "--len",
                "1",
                path.clone()
            ])?;
            {
                host.forbidden = Some(CHUNK..data_start);
                host.out.clear();
                assert!(index::slice(&mut host, &src_fd, &slc0)?);
                assert_eq!(host.stdout_text()?, "h1,h2\n");
                host.out.clear();
                assert!(index::slice(&mut host, &src_fd, &slc1)?);
                assert_eq!(host.stdout_text()?, "h1,h2\n1,2\n");
            }
        }
    }
    Ok(())
}

#[test]
fn bcsv_index_reports_physical_line_and_byte_offset_after_post_header_comments() -> Res<()> {
    {
        let mut host = Fake::new(Stdio::Capture, Jobs::System);
        let root = fresh_dir("bcsv_idx_err_line")?;
        let path = format!("{root}/bad.csv");
        write_file(disk_path(&host, &path), "h\n#note\na\"b\n")?;
        let words = words!["--strict", "--comment", "#", "index", path.clone()].to_vec();
        let raw = words.clone();
        let loc: (usize, usize) = match (|| -> Result<_, Fault> {
            crate::run(&mut host, &raw)?;
            Ok((0, 0))
        })() {
            Ok(x) => x,
            Err(Fault::Csv(csv::Error {
                problem: csv::Problem::BareQuote,
                line,
                offset,
                ..
            })) => (line, offset),
            Err(e) => return Err(e),
        };
        assert_eq!(loc, (3, 10));
        host.err.clear();
        assert_eq!(exec_words(&mut host, &words), 2_u8);
        assert_eq!(
            host.stderr_text()?,
            "hcsv: quote inside an unquoted field at line 3, byte 10\n"
        );
    }
    Ok(())
}

#[test]
fn w33bcsv_moments_stays_free_of_nan_when_sum_delta_or_merge_overflows_f64() -> Res<()> {
    let mut m1 = Moments::default();
    m1.add(1.0e308);
    m1.add(1.0e308);
    assert!(m1.total().is_infinite() && m1.total() > 0.0);
    assert_eq!(m1.mean(), 1.0e308);
    assert_eq!(m1.m2, 0.0);
    let mut m2 = Moments::default();
    m2.add(-1.0e308);
    m2.add(-1.0e308);
    assert!(m2.total().is_infinite() && m2.total() < 0.0);
    assert_eq!(m2.mean(), -1.0e308);
    // Opposite-sign wide inputs overflow dx = x - anchor; mean and scaled stddev stay finite and exact.
    let mut m3 = Moments::default();
    m3.add(1.5e308);
    m3.add(-1.5e308);
    assert_eq!(m3.total(), 0.0);
    assert_eq!(m3.mean(), 0.0);
    assert!(m3.m2.is_finite() && m3.m2 > 0.0);
    assert_eq!(m3.stddev(), 1.5e308);
    // Overflowing sum followed by cancellation keeps mean_val positive, total_sum non-NaN, and stddev accurate.
    let mut m4 = Moments::default();
    m4.add(1.0e308);
    m4.add(1.0e308);
    m4.add(-1.0e308);
    assert!(!m4.total().is_nan());
    assert!(m4.mean().is_finite() && m4.mean() > 3.0e307 && m4.mean() < 3.5e307);
    assert!(m4.m2.is_finite() && m4.m2 > 0.0);
    let m4_sd = m4.stddev();
    assert!(m4_sd.is_finite() && (m4_sd - 9.428090415820634e307).abs() < 1.0e293);
    // Merge of opposite-sign overflowing buckets avoids inf - inf NaN and keeps stddev exact.
    let mut merged = m1;
    merged.merge(&m2);
    assert_eq!(merged.mean(), 0.0);
    assert_eq!(merged.total(), 0.0);
    assert!(merged.m2.is_finite() && merged.m2 > 0.0);
    assert_eq!(merged.stddev(), 1.0e308);
    // End-to-end CSV stats avoids NaN on overflowing same-sign column.
    let rendered = run_stream_text(&words!["stats", "v"], "v\n1e308\n1e308\n")?;
    assert!(!rendered.contains("NaN") && !rendered.contains("nan"));
    // Guard against ha rounding 1 ULP past HALF_MAX to 2^1023 after >= 2^53 merge doublings.
    let mut big = Moments::default();
    big.add(1.7976931348623157e308);
    for _ in 0..55 {
        let dup = big;
        big.merge(&dup);
    }
    let mut wide = Moments::default();
    wide.add(2.9937604643020797e292);
    wide.merge(&big);
    let mut wide_add = wide;
    wide_add.add(-1.7976931348623157e308);
    assert!(wide_add.mean().is_finite() && wide_add.mean() > 1.7e308);
    assert!(wide_add.m2.is_finite() && wide_add.m2 > 0.0);
    assert_rel_close(wide_add.stddev(), 2.1177548319895424e300, 1e-14);
    let mut neg_one = Moments::default();
    neg_one.add(-1.7976931348623157e308);
    let mut wide_merge = wide;
    wide_merge.merge(&neg_one);
    assert!(wide_merge.mean().is_finite() && wide_merge.mean() > 1.7e308);
    assert!(wide_merge.m2.is_finite() && wide_merge.m2 > 0.0);
    assert_rel_close(wide_merge.stddev(), 2.1177548319895424e300, 1e-14);
    Ok(())
}

fn assert_rel_close(got: f64, want: f64, rel: f64) {
    assert!(got.is_finite() && !got.is_nan());
    if want == 0.0 {
        assert_eq!(got, 0.0);
    } else {
        assert!((got - want).abs() <= want.abs() * rel);
    }
}

#[test]
fn bcsv_stats_scales_second_moment_without_overflow_or_underflow() -> Res<()> {
    // End-to-end rendered CSV outputs for issue #2686 and extreme f64 scales.
    assert_eq!(
        run_stream_text(&words!["stats", "v"], "v\n0\n1e155\n")?,
        "count,sum,min,max,mean,stddev\n2,1e155,0.0,1e155,5e154,5e154\n"
    );
    assert_eq!(
        run_stream_text(&words!["stats", "v"], "v\n0\n1e-200\n")?,
        "count,sum,min,max,mean,stddev\n2,1e-200,0.0,1e-200,5e-201,5e-201\n"
    );
    assert_eq!(
        run_stream_text(&words!["stats", "v"], "v\n0\n1e308\n")?,
        "count,sum,min,max,mean,stddev\n2,1e308,0.0,1e308,5e307,5e307\n"
    );
    assert_eq!(
        run_stream_text(&words!["stats", "v"], "v\n0\n1e-308\n")?,
        "count,sum,min,max,mean,stddev\n2,1e-308,0.0,1e-308,5e-309,5e-309\n"
    );
    assert_eq!(
        run_stream_text(&words!["stats", "v"], "v\n1e308\n1.5e308\n")?,
        "count,sum,min,max,mean,stddev\n2,inf,1e308,1.5e308,1.25e308,2.5e307\n"
    );
    assert_eq!(
        run_stream_text(&words!["stats", "v"], "v\n-1e308\n1e308\n")?,
        "count,sum,min,max,mean,stddev\n2,0.0,-1e308,1e308,0.0,1e308\n"
    );
    // Exact extreme endpoints, shifted huge cluster, and subnormal pairs.
    let mut ext = Moments::default();
    ext.add(-f64::MAX);
    ext.add(f64::MAX);
    assert_eq!(ext.mean(), 0.0);
    assert_eq!(ext.stddev(), f64::MAX);
    let mut adj = Moments::default();
    let step_hi = f64::from_bits(0x7ca0_0000_0000_0000);
    // 2^971
    adj.add(1.0e308);
    adj.add(1.0e308 + step_hi);
    assert_rel_close(adj.stddev(), step_hi * 0.5, 1e-15);
    let subs: [(f64, f64); 4] = [
        (1e-320_f64, 5e-321_f64),
        (2e-320_f64, 1e-320_f64),
        (1e-323_f64, 5e-324_f64),
        (f64::from_bits(1), 0.0_f64),
    ];
    for pair in subs {
        let mut sub = Moments::default();
        sub.add(0.0);
        sub.add(pair.0);
        assert_eq!(sub.stddev(), pair.1);
    }
    // Chan merge across extreme scales, mixed scales, and large counts.
    let mut z = Moments::default();
    z.add(0.0);
    let mut hi155 = Moments::default();
    hi155.add(1e155);
    for _ in 0..17 {
        let dz = z;
        z.merge(&dz);
        let dh = hi155;
        hi155.merge(&dh);
    }
    let mut m155 = z;
    m155.merge(&hi155);
    assert_eq!(m155.stddev(), 5e154);
    let mut pos_max = Moments::default();
    pos_max.add(f64::MAX);
    let mut neg_max = Moments::default();
    neg_max.add(-f64::MAX);
    for _ in 0..20 {
        let dp = pos_max;
        pos_max.merge(&dp);
        let dn = neg_max;
        neg_max.merge(&dn);
    }
    let mut m_max = neg_max;
    m_max.merge(&pos_max);
    assert_rel_close(m_max.stddev(), f64::MAX, 1e-14);
    let mut tiny_z = Moments::default();
    tiny_z.add(0.0);
    tiny_z.add(0.0);
    let mut tiny_v = Moments::default();
    tiny_v.add(1e-200);
    tiny_v.add(1e-200);
    let mut m_tiny = tiny_z;
    m_tiny.merge(&tiny_v);
    assert_eq!(m_tiny.stddev(), 5e-201);
    // Equal-mean merge of already-scaled buckets.
    let mut eq_a = Moments::default();
    eq_a.add(0.0);
    eq_a.add(1e155);
    let eq_b = eq_a;
    eq_a.merge(&eq_b);
    assert_eq!(eq_a.stddev(), 5e154);
    // Merging opposite extremes discards the negligible tiny m2 without shift overflow.
    let mut mix_lo = Moments::default();
    mix_lo.add(0.0);
    mix_lo.add(1e-320);
    let mut mix_hi = Moments::default();
    mix_hi.add(0.0);
    mix_hi.add(1e308);
    mix_lo.merge(&mix_hi);
    assert_rel_close(mix_lo.stddev(), 4.330127018922193e307, 1e-14);
    // Parallel --jobs 2 end-to-end CSV exceeding 2 * 64 KiB stripe threshold.
    {
        let mut host = Fake::new(Stdio::Capture, Jobs::System);
        let root = fresh_dir("bcsv_stats_scaled")?;
        let p = format!("{root}/wide.csv");
        let mut buf = Vec::<u8>::with_capacity(400000);
        push_str(&mut buf, "v\n");
        for _ in 0..40000 {
            push_str(&mut buf, "0\n")
        }
        for _ in 0..40000 {
            push_str(&mut buf, "1e155\n")
        }
        write_file(&p, &buf)?;
        host.out.clear();
        assert_eq!(
            exec_words(&mut host, &words!["--jobs", "2", "stats", "v", p.clone()]),
            0_u8
        );
        let par_out = host.stdout_text()?;
        let want_prefix = "count,sum,min,max,mean,stddev\n80000,4e159,0.0,1e155,5e154,";
        assert!(par_out.starts_with(want_prefix));
        let tail = &par_out[want_prefix.len()..par_out.len() - 1];
        let Some(Number::Float(sd)) = Number::parse(tail.as_bytes()) else {
            panic!("not reached");
        };
        assert_rel_close(sd, 5e154, 1e-14);
    }
    Ok(())
}
