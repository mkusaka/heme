//! Argument parsing, output defaults, context, replacement and rendering.
use super::*;

#[test]
fn a_leading_literal_drops_the_byte_a_following_or_0_makes_optional() {
    let https = literal_hints("https?://").unwrap();
    assert!(https.len() == 1 && https[0] == "http");
    let ab = literal_hints("ab?c").unwrap();
    assert!(ab.len() == 1 && ab[0] == "a");
    assert_eq!(literal_hints("a*b").unwrap().len(), 0);
    let brace = literal_hints("ab{0,3}c").unwrap();
    assert!(brace.len() == 1 && brace[0] == "a");
    let got = regex_scan("http://a\nhttps://b\n", "https?://").unwrap();
    assert_eq!(got.lines.len(), 2);
    assert_eq!(got.lines[0].matches[0].start, 0);
    assert_eq!(got.lines[0].matches[0].end, 7);
    let ac = regex_scan("ac\nabc\n", "ab?c").unwrap();
    assert_eq!(ac.lines.len(), 2);
    let b = regex_scan("b\n", "a*b").unwrap();
    assert_eq!(b.lines.len(), 1);
}

#[test]
fn human_and_json_renderers_carry_the_line_text_and_offsets() {
    let data = text("x\nfoo foo\n");
    let needle_foo = text("foo");
    let got = lit_scan(&data[..], &needle_foo[..], false);
    let human = human_of(&data[..], &got, ":");
    assert_eq!(to_str(&human).unwrap(), "a.txt:2:foo foo\n");
    let sink = json_of(&data[..], &got);
    let json = to_str(&sink).unwrap();
    assert!(json.contains("\"type\":\"begin\""));
    assert!(json.contains("\"lines\":{\"text\":\"foo foo\\n\"}"));
    assert!(json.contains("\"line_number\":2"));
    assert!(json.contains("\"absolute_offset\":2"));
    assert!(json.contains("\"submatches\":[{\"match\":{\"text\":\"foo\"},\"start\":0,\"end\":3}"));
    assert!(json.contains("\"type\":\"end\""));
    for line in &text::split(&json, "\n") {
        if !line.is_empty() {
            let _ = json::decode(line).unwrap();
        }
    }
}

#[test]
fn context_windows_merge_overlapping_and_adjacent_groups_and_separate_the_rest() {
    let data = text("l1\nl2\nfoo l3\nl4\nl5\nl6\nl7\nfoo l8\nl9\nl10\nl11\nl12\nfoo l13\n");
    let needle = text("foo");
    let got = lit_scan(&data[..], &needle[..], false);
    let all = context_of(&data[..], &got, 2, 2, 13).unwrap();
    assert_eq!(
        to_str(&all).unwrap(),
        "a.txt-1-l1\na.txt-2-l2\na.txt:3:foo l3\na.txt-4-l4\na.txt-5-l5\na.txt-6-l6\na.txt-7-l7\na.txt:8:foo l8\na.txt-9-l9\na.txt-10-l10\na.txt-11-l11\na.txt-12-l12\na.txt:13:foo l13\n"
    );
    let after = context_of(&data[..], &got, 0, 2, 13).unwrap();
    assert_eq!(
        to_str(&after).unwrap(),
        "a.txt:3:foo l3\na.txt-4-l4\na.txt-5-l5\n--\na.txt:8:foo l8\na.txt-9-l9\na.txt-10-l10\n--\na.txt:13:foo l13\n"
    );
    let before = context_of(&data[..], &got, 2, 0, 13).unwrap();
    assert_eq!(
        to_str(&before).unwrap(),
        "a.txt-1-l1\na.txt-2-l2\na.txt:3:foo l3\n--\na.txt-6-l6\na.txt-7-l7\na.txt:8:foo l8\n--\na.txt-11-l11\na.txt-12-l12\na.txt:13:foo l13\n"
    );
}

#[test]
fn context_stops_after_the_last_match_a_budget_still_needs() {
    let data = text("a\nb\nfoo c\nd\ne\nf\ng\n");
    let needle = text("foo");
    let got = lit_scan(&data[..], &needle[..], false);
    let out = context_of(&data[..], &got, 0, 2, 5).unwrap();
    assert_eq!(
        to_str(&out).unwrap(),
        "a.txt:3:foo c\na.txt-4-d\na.txt-5-e\n"
    );
}

#[test]
fn a_max_count_budget_with_after_context_labels_matches_inside_window_as_without_extending() {
    let mut o = fixed_query("a");
    o.limit = Some(2);
    o.after = 2;
    assert_eq!(
        whole_out("a\na\na\na\na\na\n", &o).unwrap(),
        "a.txt:1:a\na.txt:2:a\na.txt:3:a\na.txt:4:a\n"
    );
    o.limit = Some(1);
    o.after = 2;
    assert_eq!(
        whole_out("1\na A\na B\n4\n5\n", &o).unwrap(),
        "a.txt:2:a A\na.txt:3:a B\na.txt-4-4\n"
    );
    o.after = 0;
    assert_eq!(whole_out("a\na\na\n", &o).unwrap(), "a.txt:1:a\n");
}

#[test]
fn after_max_count_the_selected_line_searcher_decides_whether_context_can_match() {
    let data = "import a\nimport b\nimport c\nimport d\nimport e\n".to_string();
    let slow = "1:import a\n2-import b\n3-import c\n4-import d\n".to_string();
    let fast = "1:import a\n2:import b\n3:import c\n4:import d\n".to_string();
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-P".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "^import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        slow
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-P".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        slow
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-P".to_string(),
                "-F".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        slow
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-P".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "^import(?= )".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        slow
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-P".to_string(),
                "-nv".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "absent".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        slow
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-P".to_string(),
                "-nvo".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "import b".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        slow
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-P".to_string(),
                "-no".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:import\n2-import b\n3-import c\n4-import d\n"
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-P".to_string(),
                "-c".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1\n"
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-P".to_string(),
                "--count-matches".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1\n"
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--auto-hybrid-regex".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "^import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        fast
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--auto-hybrid-regex".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "^import(?= )".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        slow
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "\\Aimport".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        slow
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-c".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "\\Aimport".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1\n"
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "import .\\z".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        slow
    );
    let gap = "import a\nx\nimport b\ny\nimport c\n".to_string();
    assert_eq!(
        whole_out(
            &gap,
            &argv_opts(&[
                "-I".to_string(),
                "-P".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:import a\n2-x\n3-import b\n4-y\n"
    );
    assert_eq!(
        whole_out(
            &gap,
            &argv_opts(&[
                "-I".to_string(),
                "-P".to_string(),
                "-n".to_string(),
                "-m2".to_string(),
                "-A2".to_string(),
                "import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:import a\n2-x\n3:import b\n4-y\n5-import c\n"
    );
    let j = whole_out(
        &data,
        &argv_opts(&[
            "-P".to_string(),
            "--json".to_string(),
            "-n".to_string(),
            "-m1".to_string(),
            "-A3".to_string(),
            "^import".to_string(),
        ])
        .unwrap(),
    )
    .unwrap();
    assert!(
        text::count(&j, "\"type\":\"match\"") == 1 && text::count(&j, "\"type\":\"context\"") == 3
    );
    assert!(j.contains("\"line_number\":4,\"absolute_offset\":27,\"submatches\":[]"));
    assert!(
        j.contains("\"bytes_searched\":36,") && j.contains("\"matched_lines\":1,\"matches\":1")
    );
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = t_fresh("hgrep_context_limit").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let path = t_text(&root, "a.txt", &data).unwrap();
        for flag in &["--mmap".to_string(), "--no-mmap".to_string()] {
            let (_, out) = t_search(
                &path,
                &[
                    flag.to_string(),
                    "-I".to_string(),
                    "-P".to_string(),
                    "-n".to_string(),
                    "-m1".to_string(),
                    "-A3".to_string(),
                    "import".to_string(),
                ],
                PathOrigin::Explicit,
            )
            .unwrap();
            assert_eq!(out, slow);
        }
    };
}

#[test]
fn after_max_count_multiline_context_tests_each_remaining_line_independently() {
    let data = "import a\nimport b\nimport c\nimport d\nimport e\n".to_string();
    let fast = "1:import a\n2:import b\n3:import c\n4:import d\n".to_string();
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-U".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "^import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        fast
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-P".to_string(),
                "-U".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "^import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        fast
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-P".to_string(),
                "-U".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "^import(?= )".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        fast
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-U".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "\\Aimport".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        fast
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-U".to_string(),
                "-no".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "\\Aimport".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:import\n2:import b\n3:import c\n4:import d\n"
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-U".to_string(),
                "-no".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "^import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:import\n2:import\n3:import\n4:import\n"
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-U".to_string(),
                "-c".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "^import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "4\n"
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-P".to_string(),
                "-U".to_string(),
                "-c".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "^import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "4\n"
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "-U".to_string(),
                "--count-matches".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "^import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "4\n"
    );
    let short = "import\nimport\nimport\nimport".to_string();
    assert_eq!(
        whole_out(
            &short,
            &argv_opts(&[
                "-I".to_string(),
                "-U".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "^import$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:import\n2:import\n3:import\n4:import\n"
    );
    let gap = "import a\nx\nimport b\ny\nimport c\n".to_string();
    assert_eq!(
        whole_out(
            &gap,
            &argv_opts(&[
                "-I".to_string(),
                "-U".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "^import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:import a\n2-x\n3:import b\n4-y\n"
    );
    assert_eq!(
        whole_out(
            &gap,
            &argv_opts(&[
                "-I".to_string(),
                "-U".to_string(),
                "--crlf".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "-r".to_string(),
                "X".to_string(),
                "^import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:X a\r\n2-x\n3:X b\r\n4-y\n"
    );
    let pairs = "a\nb\na\nb\na\nb\n".to_string();
    let cross = "1:a\n2:b\n3-a\n4-b\n5-a\n".to_string();
    assert_eq!(
        whole_out(
            &pairs,
            &argv_opts(&[
                "-I".to_string(),
                "-U".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "a\\nb".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        cross
    );
    assert_eq!(
        whole_out(
            &pairs,
            &argv_opts(&[
                "-I".to_string(),
                "-P".to_string(),
                "-U".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "a\\nb".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        cross
    );
    assert_eq!(
        whole_out(
            &pairs,
            &argv_opts(&[
                "-I".to_string(),
                "-U".to_string(),
                "--multiline-dotall".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "a.b".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        cross
    );
    assert_eq!(
        whole_out(
            &pairs,
            &argv_opts(&[
                "-I".to_string(),
                "-U".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "a\\nb|a".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:a\n2:b\n3:a\n4-b\n5:a\n"
    );
    assert_eq!(
        whole_out(
            &pairs,
            &argv_opts(&[
                "-I".to_string(),
                "-U".to_string(),
                "-c".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "a\\nb|a".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "3\n"
    );
    assert_eq!(
        whole_out(
            "aa\naa\naa\n",
            &argv_opts(&[
                "-I".to_string(),
                "-P".to_string(),
                "-U".to_string(),
                "--count-matches".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "a".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "4\n"
    );
    let j = whole_out(
        &data,
        &argv_opts(&[
            "-U".to_string(),
            "--json".to_string(),
            "-n".to_string(),
            "-m1".to_string(),
            "-A3".to_string(),
            "^import".to_string(),
        ])
        .unwrap(),
    )
    .unwrap();
    assert!(text::count(&j, "\"type\":\"match\"") == 4 && !j.contains("\"type\":\"context\""));
    for i in 0..4 {
        assert!(j.contains(&format!(
            "\"line_number\":{},\"absolute_offset\":{},",
            i + 1,
            i * 9
        )));
    }
    assert_eq!(
        text::count(&j, "\"match\":{\"text\":\"import\"},\"start\":0,\"end\":6"),
        4
    );
    assert!(j.contains("\"matched_lines\":4,\"matches\":4"));
}

#[test]
fn after_max_count_nul_records_retain_the_requested_multiline_search_mode() {
    let data = from_utf8_lossy(b"import\x00import\x00import\x00import\x00import\x00");
    let slow = from_utf8_lossy(b"1:import\x002-import\x003-import\x004-import\x00");
    let fast = from_utf8_lossy(b"1:import\x002:import\x003:import\x004:import\x00");
    let j = whole_out(
        &data,
        &argv_opts(&[
            "--null-data".to_string(),
            "-P".to_string(),
            "-U".to_string(),
            "--json".to_string(),
            "-m1".to_string(),
            "-A3".to_string(),
            "^imp(?=ort)".to_string(),
        ])
        .unwrap(),
    )
    .unwrap();
    assert!(
        text::count(&j, "\"type\":\"match\"") == 4
            && j.contains("\"matched_lines\":4,\"matches\":1")
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-P".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        slow
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-P".to_string(),
                "-U".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        fast
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "\\Aimport".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        fast
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "--auto-hybrid-regex".to_string(),
                "-n".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "import|\\x00".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        slow
    );
    assert!(t_record(
        &whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-P".to_string(),
                "-c".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1"
    ));
    assert!(t_record(
        &whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-P".to_string(),
                "-U".to_string(),
                "-c".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "4"
    ));
    assert!(t_record(
        &whole_out(
            "import import",
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-P".to_string(),
                "-U".to_string(),
                "-c".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2"
    ));
    assert!(t_record(
        &whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-c".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "\\Aimport".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "4"
    ));
}

#[test]
fn after_max_count_nul_tail_spans_use_the_file_offset_including_across_reads() {
    let internal = from_utf8_lossy(b"import a\x00foo\nimport b\x00");
    let adjacent = from_utf8_lossy(b"import a\x00import b\x00");
    let whole = from_utf8_lossy(b"1:import\x002:import b\x00");
    let only = from_utf8_lossy(b"1:import\x002:import\x00");
    let replaced = from_utf8_lossy(b"1:X a\x002:foo\nX b\x00");
    for engine in &["--engine=default".to_string(), "-P".to_string()] {
        assert_eq!(
            whole_out(
                &internal,
                &argv_opts(&[
                    "-I".to_string(),
                    engine.to_string(),
                    "--null-data".to_string(),
                    "-U".to_string(),
                    "-m1".to_string(),
                    "-A3".to_string(),
                    "-no".to_string(),
                    "^import".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            only
        );
        assert_eq!(
            whole_out(
                &internal,
                &argv_opts(&[
                    "-I".to_string(),
                    engine.to_string(),
                    "--null-data".to_string(),
                    "-U".to_string(),
                    "-m1".to_string(),
                    "-A3".to_string(),
                    "-n".to_string(),
                    "-r".to_string(),
                    "X".to_string(),
                    "^import".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            replaced
        );
        let j = whole_out(
            &internal,
            &argv_opts(&[
                "-I".to_string(),
                engine.to_string(),
                "--null-data".to_string(),
                "-U".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "--json".to_string(),
                "^import".to_string(),
            ])
            .unwrap(),
        )
        .unwrap();
        assert!(
            j.contains("\"match\":{\"text\":\"import\"},\"start\":4,\"end\":10")
                && j.contains("\"matched_lines\":2,\"matches\":2")
        );
        assert_eq!(
            whole_out(
                &adjacent,
                &argv_opts(&[
                    "-I".to_string(),
                    engine.to_string(),
                    "--null-data".to_string(),
                    "-U".to_string(),
                    "-m1".to_string(),
                    "-A3".to_string(),
                    "-no".to_string(),
                    "(?m)^import".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            whole
        );
    }
    assert_eq!(
        whole_out(
            &adjacent,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "-no".to_string(),
                "(?-m)^import".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        whole
    );
    {
        let (_, _, out) = stream_two(
            &[
                "-I".to_string(),
                "--null-data".to_string(),
                "-P".to_string(),
                "-U".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "-no".to_string(),
                "^imp(?=ort)|x".to_string(),
            ],
            b"import a\x00",
            b"import b\x00foo\nimport c\x00",
        )
        .unwrap();
        assert_eq!(out, from_utf8_lossy(b"1:imp\x002:import b\x003:imp\x00"));
    };
}

#[test]
fn after_max_count_nul_tail_end_anchors_follow_the_selected_engine() {
    let data = from_utf8_lossy(b"foo\nbar\x00foo\x00");
    let both = from_utf8_lossy(b"1:X\nbar\x002:X\x00");
    let first = from_utf8_lossy(b"1:X\nbar\x002:foo\x00");
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-U".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "-n".to_string(),
                "-r".to_string(),
                "X".to_string(),
                "foo$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        both
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-U".to_string(),
                "--auto-hybrid-regex".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "-n".to_string(),
                "-r".to_string(),
                "X".to_string(),
                "foo$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        both
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-U".to_string(),
                "-P".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "-n".to_string(),
                "-r".to_string(),
                "X".to_string(),
                "foo$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        first
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-U".to_string(),
                "--auto-hybrid-regex".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "-n".to_string(),
                "-r".to_string(),
                "X".to_string(),
                "foo(?=$)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        first
    );
}

#[test]
fn after_max_count_nul_tail_spans_keep_the_file_start_and_record_end() {
    let data = from_utf8_lossy(b"import a\x00foo\nimport b\x00");
    let ends = from_utf8_lossy(b"1:import\x002:b\x00");
    assert!(t_record(
        &whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-U".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "--count-matches".to_string(),
                "^import|b$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "3"
    ));
    assert!(t_record(
        &whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-P".to_string(),
                "-U".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "--count-matches".to_string(),
                "^import|b$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2"
    ));
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-U".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "-no".to_string(),
                "^import|b$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        from_utf8_lossy(b"1:import\x002:import\x002:b\x00")
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-U".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "-no".to_string(),
                "\\Aimport|b\\z".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        ends
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "-no".to_string(),
                "\\Aimport|b\\z".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        ends
    );
    assert_eq!(
        whole_out(
            &data,
            &argv_opts(&[
                "-I".to_string(),
                "--null-data".to_string(),
                "-P".to_string(),
                "-U".to_string(),
                "-m1".to_string(),
                "-A3".to_string(),
                "-no".to_string(),
                "\\Aimport|b\\z".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        from_utf8_lossy(b"1:import\x002:foo\nimport b\x00")
    );
}

#[test]
fn after_max_count_an_empty_match_before_nul_differs_from_one_at_eof() {
    let data = from_utf8_lossy(b"foo\nbar\x00foo\x00");
    let opts = argv_opts(&[
        "-I".to_string(),
        "--null-data".to_string(),
        "-U".to_string(),
        "-m1".to_string(),
        "-A3".to_string(),
        "-n".to_string(),
        "-r".to_string(),
        "X".to_string(),
        "$".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out(&data, &opts).unwrap(),
        from_utf8_lossy(b"1:fooX\nbarX\x002:fooX\x00")
    );
    assert_eq!(
        whole_out(&from_utf8_lossy(b"foo\nbar\x00foo"), &opts).unwrap(),
        from_utf8_lossy(b"1:fooX\nbarX\x002:foo\x00")
    );
    for pat in &["foo\\nbar|\\z".to_string(), "foo\\nbar|(?-m)$".to_string()] {
        assert_eq!(
            whole_out(
                &data,
                &argv_opts(&[
                    "-I".to_string(),
                    "--null-data".to_string(),
                    "-U".to_string(),
                    "-m1".to_string(),
                    "-A3".to_string(),
                    "-n".to_string(),
                    "-r".to_string(),
                    "X".to_string(),
                    pat.to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            from_utf8_lossy(b"1:X\x002:fooX\x00")
        );
    }
}

#[test]
fn after_max_count_multiline_tail_keeps_only_real_spans_and_prints_rows_without_columns() {
    let data = "import a\nimport b\nimport c\n".to_string();
    let only = "1:import\n2:import b\n3:import c\n".to_string();
    for engine in &["--engine=default".to_string(), "-P".to_string()] {
        assert_eq!(
            whole_out(
                &data,
                &argv_opts(&[
                    "-I".to_string(),
                    engine.to_string(),
                    "-U".to_string(),
                    "-no".to_string(),
                    "-m1".to_string(),
                    "-A3".to_string(),
                    "\\Aimport|import b".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            only
        );
        assert_eq!(
            whole_out(
                &data,
                &argv_opts(&[
                    "-I".to_string(),
                    engine.to_string(),
                    "-U".to_string(),
                    "-no".to_string(),
                    "-m1".to_string(),
                    "-A3".to_string(),
                    "-e".to_string(),
                    "\\Aimport".to_string(),
                    "-e".to_string(),
                    "other".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            only
        );
        assert_eq!(
            whole_out(
                &data,
                &argv_opts(&[
                    "-I".to_string(),
                    engine.to_string(),
                    "-U".to_string(),
                    "-n".to_string(),
                    "-r".to_string(),
                    "X".to_string(),
                    "-m1".to_string(),
                    "-A3".to_string(),
                    "\\Aimport|import b".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "1:X a\n2:X\n3:import c\n"
        );
        let mut vim = argv_opts(&[
            engine.to_string(),
            "-U".to_string(),
            "--vimgrep".to_string(),
            "-m1".to_string(),
            "-A3".to_string(),
            "\\Aimport".to_string(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut vim,
            OutputEnv {
                stdout_tty: false,
                single_file: true,
                sole_stdin: false,
            },
        );
        assert_eq!(
            whole_out(&data, &vim).unwrap(),
            "a.txt:1:1:import a\na.txt:2:import b\na.txt:3:import c\n"
        );
        let end = argv_opts(&[
            "-I".to_string(),
            engine.to_string(),
            "-U".to_string(),
            "-no".to_string(),
            "-m1".to_string(),
            "-A3".to_string(),
            "\\Aimport|b\\z".to_string(),
        ])
        .unwrap();
        assert!(
            whole_out(&data, &end).unwrap() == only
                && whole_out("import a\nimport b", &end).unwrap() == "1:import\n2:b\n"
        );
        assert_eq!(
            whole_out(
                "import a\nimport b\nimport c\nimport d",
                &argv_opts(&[
                    "-I".to_string(),
                    engine.to_string(),
                    "-U".to_string(),
                    "-c".to_string(),
                    "--stats".to_string(),
                    "-m1".to_string(),
                    "-A3".to_string(),
                    "$".to_string()
                ])
                .unwrap()
            )
            .unwrap(),
            "4\n"
        );
    }
    let j = whole_out(
        "a\nb\na\nb\na\nb\n",
        &argv_opts(&[
            "-I".to_string(),
            "-U".to_string(),
            "--json".to_string(),
            "-m1".to_string(),
            "-A3".to_string(),
            "a\\nb|a".to_string(),
        ])
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        text::count(&j, "\"match\":{\"text\":\"a\"},\"start\":0,\"end\":1"),
        2
    );
}

#[test]
fn count_and_file_list_modes_never_print_context() {
    let mut o = fixed_query("a");
    o.after = 2;
    o.mode = Mode::Count;
    assert_eq!(whole_out("a\nb\na\n", &o).unwrap(), "a.txt:2\n");
    o.mode = Mode::List;
    assert_eq!(whole_out("a\nb\na\n", &o).unwrap(), "a.txt\n");
    o.mode = Mode::Count;
    o.before = 1;
    o.after = 0;
    assert_eq!(whole_out("a\nb\na\n", &o).unwrap(), "a.txt:2\n");
}

#[test]
fn a_count_argument_past_u64_fails_cleanly_and_accepts_optional_leading() {
    let ovf1 = match (|| -> Result<bool, Fault> {
        let _ = count_value("999999999999999999999", "-m")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help) => false,
        Err(Fault::Version) => false,
        Err(Fault::TypeList) => false,
    };
    let ovf2 = match (|| -> Result<bool, Fault> {
        let _ = count_value("18446744073709551616", "-m")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help) => false,
        Err(Fault::Version) => false,
        Err(Fault::TypeList) => false,
    };
    let bad_plus = match (|| -> Result<bool, Fault> {
        let _ = count_value("+", "-m")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help) => false,
        Err(Fault::Version) => false,
        Err(Fault::TypeList) => false,
    };
    let bad_pp = match (|| -> Result<bool, Fault> {
        let _ = count_value("++1", "-m")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help) => false,
        Err(Fault::Version) => false,
        Err(Fault::TypeList) => false,
    };
    assert!(ovf1 && ovf2 && bad_plus && bad_pp);
    assert_eq!(
        count_value("18446744073709551615", "-m").unwrap(),
        usize::MAX
    );
    assert_eq!(count_value("+1", "-m").unwrap(), 1);
    assert_eq!(count_value("+0", "-m").unwrap(), 0);
    assert_eq!(count_value("0", "-m").unwrap(), 0);
    assert_eq!(count_value("18", "-m").unwrap(), 18);
}

#[test]
fn a_n_bound_is_refused_and_0_n_makes_the_byte_before_it_optional_in_a_hint() {
    let o_bad_bnd = argv_opts(&["ab{,3}c".to_string()]).unwrap();
    assert!(
        (|| -> Result<bool, heme_regex::Refused> {
            let _ = Engine::new(&o_bad_bnd)?;
            Ok(false)
        })()
        .unwrap_or(true)
    );
    let h = literal_hints("ab{0,3}c").unwrap();
    assert!(h.len() == 1 && h[0] == "a");
    let got = regex_scan("ac\nabc\nabbbc\nabbbbc\n", "ab{0,3}c").unwrap();
    assert_eq!(got.lines.len(), 3);
    assert_eq!(got.lines[0].number, 1);
}

#[test]
fn a_streamed_budget_keeps_its_trailing_context_across_a_read_boundary() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_ctx").unwrap();
        let path = path::join(&root, "big.log");
        let mut line = vec![97; 63];
        line.push(10);
        let mut hit_line = text("hit here");
        for _i in 0..55 {
            hit_line.push(32);
        }
        hit_line.push(10);
        let mut body = Vec::with_capacity(5400000);
        for _i in 0..65663 {
            body.extend_from_slice(&line[..]);
        }
        assert_eq!(body.len(), 4202432);
        body.extend_from_slice(&hit_line[..]);
        assert_eq!(body.len(), 4202496);
        let ctx_lines = text("c1\nc2\nc3\n");
        body.extend_from_slice(&ctx_lines[..]);
        while body.len() < 4500000 {
            body.extend_from_slice(&line[..]);
        }
        sys::Fs::write(&path, &body).unwrap();
        let mut opts = Options::new();
        opts.query = "hit here".to_string();
        opts.fixed = true;
        opts.limit = Some(1);
        opts.after = 2;
        let e = Engine::new(&opts).unwrap();
        let mut scratch = Vec::with_capacity(65536);
        let mut sink = Vec::with_capacity(65536);
        let mut ctx = Ctx::new(opts.before, opts.after);
        let hit = search_file(
            path.as_bytes(),
            &opts,
            &e,
            false,
            PathOrigin::Walked,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let streamed = to_str(&sink).unwrap();
        assert!(streamed.contains("hit here"));
        assert!(streamed.contains("c1"));
        assert!(streamed.contains("c2"));
        assert!(!streamed.contains("c3"));
        let data = sys::Fs::read(&path).unwrap();
        let mut want_scratch = Vec::with_capacity(data.len() + 1);
        want_scratch.extend_from_slice(&data[..]);
        let mut want = Vec::with_capacity(65536);
        let mut want_ctx = Ctx::new(opts.before, opts.after);
        let paint = t_paint(&path, ":", false, false, false, true, true);
        let whole = search_whole(
            &path,
            &opts,
            &e,
            false,
            &want_scratch,
            &mut want,
            &mut want_ctx,
            &paint,
            file_shape(&opts),
        )
        .unwrap();
        assert_eq!(streamed, to_str(&want).unwrap());
        assert_eq!(hit.matched_lines, whole.matched_lines);
        os::remove_all(&root).unwrap()
    };
}

#[test]
fn u64_max_context_and_max_count_values_saturate_instead_of_overflow_trapping() {
    let max = usize::MAX;
    // Literal with -A u64.MAX and -m 1.
    let mut o = fixed_query("a");
    o.after = max;
    o.limit = Some(1);
    assert_eq!(
        whole_out("a\na\nb\n", &o).unwrap(),
        "a.txt:1:a\na.txt:2:a\na.txt-3-b\n"
    );
    // -C u64.MAX and -m u64.MAX (no limit cap reached).
    o.before = max;
    o.limit = Some(max);
    assert_eq!(
        whole_out("x\na\ny\n", &o).unwrap(),
        "a.txt-1-x\na.txt:2:a\na.txt-3-y\n"
    );
    // Empty query, invert, regex prefix, alternation, and unhinted regex with -A u64.MAX.
    let mut emp = fixed_query("");
    emp.after = max;
    emp.limit = Some(1);
    assert_eq!(
        whole_out("one\ntwo\n", &emp).unwrap(),
        "a.txt:1:one\na.txt:2:two\n"
    );
    let mut inv = fixed_query("z");
    inv.invert = true;
    inv.after = max;
    inv.limit = Some(1);
    assert_eq!(
        whole_out("one\ntwo\n", &inv).unwrap(),
        "a.txt:1:one\na.txt:2:two\n"
    );
    let mut rp = Options::new();
    rp.query = "fn [a-z]+".to_string();
    rp.after = max;
    rp.limit = Some(1);
    assert_eq!(
        whole_out("fn a\nfn b\n", &rp).unwrap(),
        "a.txt:1:fn a\na.txt:2:fn b\n"
    );
    let mut alt = Options::new();
    alt.query = "ERR|WARN".to_string();
    alt.after = max;
    alt.limit = Some(1);
    assert_eq!(
        whole_out("ERR 1\nWARN 2\n", &alt).unwrap(),
        "a.txt:1:ERR 1\na.txt:2:WARN 2\n"
    );
    let mut raw = Options::new();
    raw.query = "[a-z]+".to_string();
    raw.after = max;
    raw.limit = Some(1);
    assert_eq!(
        whole_out("aa\nbb\n", &raw).unwrap(),
        "a.txt:1:aa\na.txt:2:bb\n"
    );
    // window_end and stream_part starting past line 1 both saturate at u64.MAX.
    let data = text("a\nb\n");
    let na = text("a");
    let scan = lit_scan(&data[..], &na[..], false);
    assert_eq!(window_end(&scan, Some(1), max), max);
    assert_eq!(window_end(&scan, None, max), max);
    let mut so = fixed_query("a");
    so.after = max;
    so.limit = Some(1);
    let eng = Engine::new(&so).unwrap();
    let mut st = StreamState {
        base: 500,
        line_no: 100,
        remaining: so.limit,
        matched_lines: 0,
        matches: 0,
        started: false,
        stopped: None,
        stop_line: 0,
        done: false,
        binary_offset: None,
        bytes_printed: 0,
        start_ns: 0,
        last_match_end: 0,
        keep_summary_after: false,
    };
    let mut sink = Vec::with_capacity(128);
    let mut ctx = Ctx::new(0, max);
    let paint = t_paint("a.txt", ":", false, false, false, true, true);
    stream_part(
        "a.txt".as_bytes(),
        &so,
        &eng,
        &mut st,
        &mut sink,
        &mut ctx,
        &paint,
        Shape::Context,
        &data[..],
    )
    .unwrap();
    assert_eq!(st.stop_line, max);
    assert!(!st.done);
    ctx.finish_with(&mut sink, &paint, &t_empty_engine())
        .unwrap();
    assert_eq!(to_str(&sink).unwrap(), "a.txt:100:a\na.txt-101-b\n");
}

#[test]
fn count_mode_with_m_and_a_counts_matches_inside_the_after_context_window_rg_parity() {
    let mut o = fixed_query("a");
    o.mode = Mode::Count;
    o.limit = Some(1);
    o.after = 2;
    assert_eq!(whole_out("a\na\na\na\n", &o).unwrap(), "a.txt:3\n");
    o.limit = Some(2);
    assert_eq!(whole_out("a\na\na\na\n", &o).unwrap(), "a.txt:4\n");
    let mut alt = Options::new();
    alt.query = "ERR|WARN".to_string();
    alt.mode = Mode::Count;
    alt.limit = Some(1);
    alt.after = 3;
    assert_eq!(
        whole_out("ERR 1\nWARN 2\nERR 3\n", &alt).unwrap(),
        "a.txt:3\n"
    );
}

#[test]
fn color_on_queries_std_sys_stdio_is_tty_1_only_for_colormode_auto() {
    {
        let mut o = Options::new();
        o.color = sys::ColorMode::Auto;
        assert!({
            let _layers = layers(&["XtermEnv", "FakeTty"]);
            color_on(&o)
        });
        assert!(!{
            let _layers = layers(&["XtermEnv", "FakePipe"]);
            color_on(&o)
        });
        o.color = sys::ColorMode::Always;
        assert!({
            let _layers = layers(&["EmptyEnv", "FakePipe"]);
            color_on(&o)
        });
        o.color = sys::ColorMode::Never;
        assert!(!{
            let _layers = layers(&["XtermEnv", "FakeTty"]);
            color_on(&o)
        });
    };
}

#[test]
fn color_on_matches_rg_color_auto_no_color_clicolor_0_term_and_a_pipe_beats_clicolor_force() {
    {
        let mut o = Options::new();
        o.color = sys::ColorMode::Auto;
        // NO_COLOR is presence-only (empty or `0` still disables on a TTY).
        assert!(!{
            let _layers = layers(&["EnvNoColor", "FakeTty"]);
            color_on(&o)
        });
        assert!(!{
            let _layers = layers(&["EnvNoColorEmpty", "FakeTty"]);
            color_on(&o)
        });
        assert!(!{
            let _layers = layers(&["EnvCliColorZero", "FakeTty"]);
            color_on(&o)
        });
        // CLICOLOR_FORCE never colors a pipe, matching `rg`; it is irrelevant on a TTY.
        assert!(!{
            let _layers = layers(&["EnvCliColorForce", "FakePipe"]);
            color_on(&o)
        });
        assert!({
            let _layers = layers(&["EnvCliColorForce", "FakeTty"]);
            color_on(&o)
        });
        // TERM=dumb suppresses color everywhere; unset TERM suppresses on POSIX, allowed on Windows.
        let unset_term_color = {
            let _layers = layers(&["EmptyEnv", "FakeTty"]);
            color_on(&o)
        };
        assert_eq!(unset_term_color, (os::target_os() == 2));
        assert!(!{
            let _layers = layers(&["EnvTermDumb", "FakeTty"]);
            color_on(&o)
        });
        // Explicit --color=always / --color=never override every environment rule.
        o.color = sys::ColorMode::Always;
        assert!({
            let _layers = layers(&["EnvNoColor", "FakePipe"]);
            color_on(&o)
        });
        o.color = sys::ColorMode::Never;
        assert!(!{
            let _layers = layers(&["XtermEnv", "FakeTty"]);
            color_on(&o)
        });
    };
}

#[test]
fn smart_case_folds_lowercase_patterns_keeps_uppercase_sensitive_and_lets_the_last_flag_win() {
    assert!(
        argv_opts(&["-S".to_string(), "foo".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "Foo".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        argv_opts(&["--smart-case".to_string(), "foo\\s+".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        argv_opts(&["-S".to_string(), "foo\\D".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "foo\\p{Lu}".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "Foo\\p{Lu}".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "foo\\\\D".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "foo[A-Z]".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-S".to_string(), "-F".to_string(), "foo\\D".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        argv_opts(&["-S".to_string(), "-i".to_string(), "Foo".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-i".to_string(), "-S".to_string(), "Foo".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        argv_opts(&["-i".to_string(), "-S".to_string(), "foo".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&["-i".to_string(), "-s".to_string(), "foo".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        !argv_opts(&[
            "-S".to_string(),
            "--case-sensitive".to_string(),
            "foo".to_string()
        ])
        .unwrap()
        .ignore_case
    );
    assert!(
        argv_opts(&["-s".to_string(), "-S".to_string(), "foo".to_string()])
            .unwrap()
            .ignore_case
    );
    assert!(
        argv_opts(&[
            "-S".to_string(),
            "-e".to_string(),
            "foo".to_string(),
            "-e".to_string(),
            "bar".to_string()
        ])
        .unwrap()
        .ignore_case
    );
    assert!(
        !argv_opts(&[
            "-S".to_string(),
            "-e".to_string(),
            "foo".to_string(),
            "-e".to_string(),
            "Bar".to_string()
        ])
        .unwrap()
        .ignore_case
    );
}

#[test]
fn o_emits_each_match_span_on_its_own_line_and_matches_rg_across_flags() {
    let sample = "foo bar foo\nFOO baz\nhello world\nfoobar barfoo\nfoo".to_string();
    let basic = argv_opts(&["-o".to_string(), "foo".to_string()]).unwrap();
    assert_eq!(
        whole_out(&sample, &basic).unwrap(),
        "a.txt:1:foo\na.txt:1:foo\na.txt:4:foo\na.txt:4:foo\na.txt:5:foo\n"
    );
    let folded = argv_opts(&[
        "--only-matching".to_string(),
        "-i".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("foo FOO\n", &folded).unwrap(),
        "a.txt:1:foo\na.txt:1:FOO\n"
    );
    let worded = argv_opts(&["-o".to_string(), "-w".to_string(), "foo".to_string()]).unwrap();
    assert_eq!(
        whole_out(&sample, &worded).unwrap(),
        "a.txt:1:foo\na.txt:1:foo\na.txt:5:foo\n"
    );
    let fixed = argv_opts(&[
        "-o".to_string(),
        "-F".to_string(),
        "-e".to_string(),
        "a+b".to_string(),
        "-e".to_string(),
        "c*d".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("x a+b y c*d z\n", &fixed).unwrap(),
        "a.txt:1:a+b\na.txt:1:c*d\n"
    );
    // -o -m N stops at the Nth matching line after emitting all spans on that line.
    let lim = argv_opts(&[
        "-o".to_string(),
        "-m".to_string(),
        "1".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out(&sample, &lim).unwrap(),
        "a.txt:1:foo\na.txt:1:foo\n"
    );
    // -o -c behaves like --count-matches (total individual matches, 0 on inverted matching lines).
    let cnt = argv_opts(&["-o".to_string(), "-c".to_string(), "foo".to_string()]).unwrap();
    assert_eq!(whole_out(&sample, &cnt).unwrap(), "a.txt:5\n");
    let cnt_lim = argv_opts(&[
        "-o".to_string(),
        "-c".to_string(),
        "-m".to_string(),
        "1".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out(&sample, &cnt_lim).unwrap(), "a.txt:2\n");
    // -v -o matches ripgrep: prints full non-matching lines; -v -o -c counts non-matching lines.
    let inv = argv_opts(&["-v".to_string(), "-o".to_string(), "foo".to_string()]).unwrap();
    assert_eq!(
        whole_out("foo bar\nFOO baz\nhello\n", &inv).unwrap(),
        "a.txt:2:FOO baz\na.txt:3:hello\n"
    );
    let inv_cnt = argv_opts(&[
        "-v".to_string(),
        "-o".to_string(),
        "-c".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("foo\nbar\n", &inv_cnt).unwrap(), "a.txt:1\n");
    assert_eq!(whole_out("a\nfoo\nb\n", &inv_cnt).unwrap(), "a.txt:2\n");
    assert_eq!(whole_out("foo\n", &inv_cnt).unwrap(), "");
    // -o with --color=always wraps non-empty spans in ANSI_MATCH and omits it for zero-length spans.
    let colored = whole_out_color("foo\n", &basic, true).unwrap();
    assert_eq!(
        colored,
        format!(
            "{ANSI_PATH}a.txt{ANSI_RESET}:{ANSI_NUMBER}1{ANSI_RESET}:{ANSI_MATCH}foo{ANSI_RESET}\n"
        )
    );
    let zopts = argv_opts(&["-o".to_string(), "^".to_string()]).unwrap();
    let zcol = whole_out_color("ab\n", &zopts, true).unwrap();
    assert_eq!(
        zcol,
        format!("{ANSI_PATH}a.txt{ANSI_RESET}:{ANSI_NUMBER}1{ANSI_RESET}:\n")
    );
    // -o with --json matches ripgrep (JSON keeps full line records and ignores -o).
    let jo = argv_opts(&["--json".to_string(), "-o".to_string(), "foo".to_string()]).unwrap();
    let jplain = argv_opts(&["--json".to_string(), "foo".to_string()]).unwrap();
    assert_eq!(
        strip_json_elapsed(&whole_out("foo bar foo\n", &jo).unwrap()).unwrap(),
        strip_json_elapsed(&whole_out("foo bar foo\n", &jplain).unwrap()).unwrap()
    );
    // -o with context prints context lines whole and match lines one span per line.
    let ctx_o = argv_opts(&[
        "-o".to_string(),
        "-C".to_string(),
        "1".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("c1\nfoo bar foo\nc2\nskip\nc3\nfoo\n", &ctx_o).unwrap(),
        "a.txt-1-c1\na.txt:2:foo\na.txt:2:foo\na.txt-3-c2\n--\na.txt-5-c3\na.txt:6:foo\n"
    );
    // -o respects --field-match-separator and streaming blocks.
    let sep_o = argv_opts(&[
        "-o".to_string(),
        "--field-match-separator=|".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("foo x foo\n", &sep_o).unwrap(),
        "a.txt|1|foo\na.txt|1|foo\n"
    );
    let so = argv_opts(&["-o".to_string(), "foo".to_string()]).unwrap();
    let eng = Engine::new(&so).unwrap();
    let mut st = StreamState {
        base: 0,
        line_no: 10,
        remaining: None,
        matched_lines: 0,
        matches: 0,
        started: false,
        stopped: None,
        stop_line: 0,
        done: false,
        binary_offset: None,
        bytes_printed: 0,
        start_ns: 0,
        last_match_end: 0,
        keep_summary_after: false,
    };
    let mut sink = Vec::with_capacity(128);
    let mut ctx = Ctx::new(0, 0);
    let paint = t_paint("a.txt", ":", false, false, true, true, true);
    let sdata = text("foo bar foo\n");
    stream_part(
        "a.txt".as_bytes(),
        &so,
        &eng,
        &mut st,
        &mut sink,
        &mut ctx,
        &paint,
        Shape::Plain,
        &sdata[..],
    )
    .unwrap();
    assert_eq!(to_str(&sink).unwrap(), "a.txt:10:foo\na.txt:10:foo\n");
    assert_eq!(st.matches, 2);
}

#[test]
fn matchflags_word_true_with_spans_false_never_silently_drops_word_boundaries() {
    let none: Option<usize> = None;
    let wf = MatchFlags {
        fold: false,
        word: true,
        spans: false,
        pike_spans: false,
        crlf: false,
        ascii_fold: false,
        anchor_hit: usize::MAX,
    };
    let d = text("foobar\nfoo bar\n");
    // Literal
    let lit_n = text("foo");
    let r_lit = scan_literal(&d[..], &lit_n[..], wf, none);
    assert!(
        r_lit.lines.len() == 1 && r_lit.lines[0].number == 2 && r_lit.lines[0].matches.is_empty()
    );
    // Alternation (each & dispatch)
    let small = AltPlan::build(&[text("foo"), text("foo-")], false);
    let d_alt = text("xfoo-bar\nfoo-bar\n");
    let r_sm = scan_alternation_plan(&d_alt[..], &small, wf, none);
    assert!(r_sm.lines.len() == 1 && r_sm.lines[0].number == 2 && r_sm.lines[0].matches.is_empty());
    let big = AltPlan::build(
        &[text("foo"), text("foo-"), text("qux"), text("quux")],
        false,
    );
    let r_bg = scan_alternation_plan(&d_alt[..], &big, wf, none);
    assert!(r_bg.lines.len() == 1 && r_bg.lines[0].number == 2 && r_bg.lines[0].matches.is_empty());
    // Regex prefix, prefilter, lines, and all (whole-word boundaries compiled via Matcher.compile_with_unicode)
    let m_pre = heme_regex::Matcher::compile_with_unicode(
        "foo[0-9]*",
        &heme_regex::ascii(),
        heme_regex::CompileOptions {
            word: true,
            ..heme_regex::CompileOptions::default()
        },
    )
    .unwrap();
    let r_pre = scan_regex_prefix(&d[..], &m_pre, None, &lit_n[..], false, wf, none);
    assert!(
        r_pre.lines.len() == 1 && r_pre.lines[0].number == 2 && r_pre.lines[0].matches.is_empty()
    );
    let m_pf = heme_regex::Matcher::compile_with_unicode(
        "[0-9]{4}-[0-9]{2}-[0-9]{2}",
        &heme_regex::ascii(),
        heme_regex::CompileOptions {
            word: true,
            ..heme_regex::CompileOptions::default()
        },
    )
    .unwrap();
    let d_pf = text("x2026-01-01y\n 2026-01-02 \n");
    let r_pf = scan_regex_prefilter(&d_pf[..], &m_pf, None, m_pf.prefilter(), wf, none);
    assert!(r_pf.lines.len() == 1 && r_pf.lines[0].number == 2 && r_pf.lines[0].matches.is_empty());
    let m_ln = heme_regex::Matcher::compile_with_unicode(
        "foo[0-9]*|baz[0-9]*",
        &heme_regex::ascii(),
        heme_regex::CompileOptions {
            word: true,
            ..heme_regex::CompileOptions::default()
        },
    )
    .unwrap();
    let r_ln = scan_regex_lines(
        &d[..],
        &m_ln,
        None,
        &[text("foo"), text("baz")],
        None,
        false,
        wf,
        none,
    );
    assert!(r_ln.lines.len() == 1 && r_ln.lines[0].number == 2 && r_ln.lines[0].matches.is_empty());
    let r_all = scan_regex_all(&d[..], &m_pre, None, wf, none);
    assert!(
        r_all.lines.len() == 1 && r_all.lines[0].number == 2 && r_all.lines[0].matches.is_empty()
    );
}

#[test]
fn colors_consumes_its_argument_and_rejects_unknown_colors_prefixes() {
    let eq_argv: Vec<String> = vec![
        "--colors=match:fg:red".to_string(),
        "needle".to_string(),
        "a.txt".to_string(),
    ];
    let eq_opts = parse_argv(&eq_argv[..]).unwrap();
    assert!(eq_opts.patterns.len() == 1 && eq_opts.patterns[0] == "needle");
    assert!(eq_opts.roots.len() == 1 && root_is(&eq_opts, 0, "a.txt"));
    let sp_argv: Vec<String> = vec![
        "--colors".to_string(),
        "match:fg:red".to_string(),
        "needle".to_string(),
        "a.txt".to_string(),
    ];
    let sp_opts = parse_argv(&sp_argv[..]).unwrap();
    assert!(sp_opts.patterns.len() == 1 && sp_opts.patterns[0] == "needle");
    assert!(sp_opts.roots.len() == 1 && root_is(&sp_opts, 0, "a.txt"));
    let bp_argv: Vec<String> = vec!["--colorsfoo".to_string(), "needle".to_string()];
    let bm_argv: Vec<String> = vec!["--colors".to_string()];
    let bad_prefix = match (|| -> Result<bool, Fault> {
        let _ = parse_argv(&bp_argv[..])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help | Fault::Version | Fault::TypeList) => false,
    };
    let bad_missing = match (|| -> Result<bool, Fault> {
        let _ = parse_argv(&bm_argv[..])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help | Fault::Version | Fault::TypeList) => false,
    };
    assert!(bad_prefix && bad_missing);
}

#[test]
fn ctx_with_before_0_emits_matches_and_a_context_without_buffering_lines() {
    let mut ctx = Ctx::new(0, 1);
    let mut out = Vec::new();
    let paint = t_paint("f.txt", ":", false, false, false, true, true);
    let mut sub: Vec<Submatch> = Vec::new();
    sub.push(Submatch { start: 0, end: 3 });
    let l1 = "skip\n".as_bytes().to_vec();
    let l2 = "hit\n".as_bytes().to_vec();
    let l3 = "after\n".as_bytes().to_vec();
    let l4 = "later\n".as_bytes().to_vec();
    ctx.push_with(
        &mut out,
        &paint,
        &t_empty_engine(),
        1,
        0,
        &l1[..],
        false,
        &Vec::new(),
    )
    .unwrap();
    ctx.push_with(
        &mut out,
        &paint,
        &t_empty_engine(),
        2,
        5,
        &l2[..],
        true,
        &sub,
    )
    .unwrap();
    ctx.push_with(
        &mut out,
        &paint,
        &t_empty_engine(),
        3,
        9,
        &l3[..],
        false,
        &Vec::new(),
    )
    .unwrap();
    ctx.push_with(
        &mut out,
        &paint,
        &t_empty_engine(),
        4,
        15,
        &l4[..],
        false,
        &Vec::new(),
    )
    .unwrap();
    assert!(ctx.ring.is_empty() && ctx.count == 0);
    ctx.finish_with(&mut out, &paint, &t_empty_engine())
        .unwrap();
    assert_eq!(to_str(&out).unwrap(), "f.txt:2:hit\nf.txt-3-after\n");
}

#[test]
fn clustered_short_flags_h_help_v_version_i_no_filename_n_no_line_number_a_line_buffered() {
    let fi = argv_opts(&["-Fi".to_string(), "foo[0]".to_string()]).unwrap();
    assert!(fi.fixed && fi.ignore_case && fi.implicit_root);
    let inc = argv_opts(&["-ci".to_string(), "foo".to_string(), "dir".to_string()]).unwrap();
    assert!(matches!(inc.mode, Mode::Count) && inc.ignore_case && !inc.implicit_root);
    let rn = argv_opts(&["-rn".to_string(), "foo".to_string()]).unwrap();
    assert!(match &rn.replace {
        Some(v) => v == "n",
        None => false,
    });
    let in_o = argv_opts(&["-in".to_string(), "foo".to_string()]).unwrap();
    assert!(in_o.ignore_case && in_o.line_number && in_o.explicit_line_number);
    let af = argv_opts(&["-aFIN.".to_string(), "foo".to_string()]).unwrap();
    assert!(af.text && af.fixed && !af.with_filename && !af.line_number && af.hidden);
    let trail = argv_opts(&["-Fiefoo".to_string(), "bar".to_string()]).unwrap();
    assert!(
        trail.fixed
            && trail.ignore_case
            && trail.patterns.len() == 1
            && trail.patterns[0] == "foo"
            && trail.roots.len() == 1
            && root_is(&trail, 0, "bar")
    );
    let trail_sp = argv_opts(&[
        "-inm".to_string(),
        "3".to_string(),
        "pat".to_string(),
        "-".to_string(),
    ])
    .unwrap();
    assert!(trail_sp.ignore_case && trail_sp.line_number && root_is(&trail_sp, 0, "-"));
    assert!(match trail_sp.limit {
        Some(v) => v == 3,
        None => false,
    });
    let lb = argv_opts(&["--line-buffered".to_string(), "pat".to_string()]).unwrap();
    assert!(matches!(lb.buffer, BufferMode::Line));
    let bb = argv_opts(&[
        "--line-buffered".to_string(),
        "--block-buffered".to_string(),
        "pat".to_string(),
    ])
    .unwrap();
    assert!(matches!(bb.buffer, BufferMode::Block));
    let long_flags = argv_opts(&[
        "--text".to_string(),
        "--no-filename".to_string(),
        "--no-line-number".to_string(),
        "pat".to_string(),
    ])
    .unwrap();
    assert!(long_flags.text && !long_flags.with_filename && !long_flags.line_number);
    let dash_last = argv_opts(&[
        "-I".to_string(),
        "-H".to_string(),
        "-N".to_string(),
        "-n".to_string(),
        "pat".to_string(),
    ])
    .unwrap();
    assert!(dash_last.with_filename && dash_last.line_number);
    let h_short = match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&["-h".to_string()])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Help) => true,
        Err(Fault::Usage { .. } | Fault::Version | Fault::TypeList) => false,
    };
    let h_long = match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&["--help".to_string()])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Help) => true,
        Err(Fault::Usage { .. } | Fault::Version | Fault::TypeList) => false,
    };
    let v_short = match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&["-V".to_string()])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Version) => true,
        Err(Fault::Usage { .. } | Fault::Help | Fault::TypeList) => false,
    };
    let v_long = match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&["--version".to_string()])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Version) => true,
        Err(Fault::Usage { .. } | Fault::Help | Fault::TypeList) => false,
    };
    assert!(h_short && h_long && v_short && v_long);
    assert_eq!(t_dp("./src/a.blood".as_bytes(), true), "src/a.blood");
    assert_eq!(t_dp("./src/a.blood".as_bytes(), false), "./src/a.blood");
    assert_eq!(t_dp("plain.blood".as_bytes(), true), "plain.blood");
    assert_eq!(
        whole_out(
            "alpha\nbeta\n",
            &argv_opts(&["-I".to_string(), "beta".to_string()]).unwrap()
        )
        .unwrap(),
        "2:beta\n"
    );
    assert_eq!(
        whole_out(
            "alpha\nbeta\n",
            &argv_opts(&["-N".to_string(), "beta".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:beta\n"
    );
    assert_eq!(
        whole_out(
            "alpha\nbeta\n",
            &argv_opts(&["-IN".to_string(), "beta".to_string()]).unwrap()
        )
        .unwrap(),
        "beta\n"
    );
    assert_eq!(
        whole_out(
            "alpha\nbeta\n",
            &argv_opts(&["-Ic".to_string(), "beta".to_string()]).unwrap()
        )
        .unwrap(),
        "1\n"
    );
}

#[test]
fn json_line_record_emits_rfc_4648_base64_bytes_object_for_invalid_utf_8() {
    let raw: Vec<u8> = vec![255, 32, 32, 32, 102, 111, 111, 10];
    let subs: Vec<Submatch> = vec![Submatch { start: 4, end: 7 }];
    let mut out = Vec::new();
    json_line_record(
        &mut out,
        "bad.txt".as_bytes(),
        true,
        1,
        0,
        &raw[..],
        &subs[..],
        LineKind::Match,
        None,
        &t_empty_engine(),
    );
    let js = to_str(&out).unwrap();
    assert!(js.contains("\"lines\":{\"bytes\":\"/yAgIGZvbwo=\"}"));
    assert!(js.contains("\"match\":{\"text\":\"foo\"}"));
    assert!(js.contains("\"start\":4,\"end\":7"));
    assert!(!js.contains("<non-utf8>"));
}

#[test]
fn has_empty_with_non_empty_literal_preserves_non_empty_spans_under_o_color_and_json() {
    let o_only = argv_opts(&[
        "-o".to_string(),
        "-F".to_string(),
        "-e".to_string(),
        "foo".to_string(),
        "-e".to_string(),
        String::new(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("foo\nbar\nafoob\n", &o_only).unwrap(),
        "a.txt:1:foo\na.txt:2:\na.txt:2:\na.txt:2:\na.txt:2:\na.txt:3:\na.txt:3:foo\na.txt:3:\n"
    );
    let o_emp_first = argv_opts(&[
        "-o".to_string(),
        "-F".to_string(),
        "-e".to_string(),
        String::new(),
        "-e".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("foo\n", &o_emp_first).unwrap(),
        "a.txt:1:\na.txt:1:\na.txt:1:\na.txt:1:\n"
    );
    let o_col = argv_opts(&[
        "-F".to_string(),
        "-e".to_string(),
        "foo".to_string(),
        "-e".to_string(),
        String::new(),
    ])
    .unwrap();
    let colored = whole_out_color("foo\nbar\n", &o_col, true).unwrap();
    assert!(colored.contains(&format!("{ANSI_MATCH}foo{ANSI_RESET}")));
    let o_js = argv_opts(&[
        "--json".to_string(),
        "-F".to_string(),
        "-e".to_string(),
        "foo".to_string(),
        "-e".to_string(),
        String::new(),
    ])
    .unwrap();
    let js = whole_out("foo\nbar\n", &o_js).unwrap();
    assert!(js.contains("\"match\":{\"text\":\"foo\"},\"start\":0,\"end\":3"));
}

#[test]
fn regex_matches_valid_utf_8_spans_on_lines_with_invalid_utf_8_across_default_o_c_w_v_and_json() {
    let mut raw = Vec::new();
    raw.push(0xff);
    raw.extend_from_slice(" café ".as_bytes());
    raw.push(0xfe);
    raw.extend_from_slice(" cafés\n".as_bytes());
    raw.extend_from_slice("plain ".as_bytes());
    raw.push(0x80);
    raw.extend_from_slice("\n".as_bytes());
    raw.extend_from_slice("2026-12-07 ".as_bytes());
    raw.push(0xff);
    raw.push(10);
    let d = &raw[..];
    // Leading-literal prefix path (`caf\w+`) with invalid UTF-8 BEFORE the match.
    let o_only = argv_opts(&["-o".to_string(), "caf\\w+".to_string()]).unwrap();
    let e_caf = Engine::new(&o_only).unwrap();
    let mut out_o = Vec::new();
    let mut ctx = Ctx::new(0, 0);
    let _ = search_slice(
        "bad.txt".as_bytes(),
        &o_only,
        &e_caf,
        false,
        d,
        BinaryCheck::Checked,
        &mut out_o,
        &mut ctx,
        &make_paint("bad.txt".as_bytes(), &o_only, false, file_shape(&o_only)),
        file_shape(&o_only),
    )
    .unwrap();
    assert_eq!(to_str(&out_o).unwrap(), "bad.txt:1:café\nbad.txt:1:cafés\n");
    // `-c` (zero-alloc count_regex_prefix) and `-v` (invert) agree on count.
    let o_cnt = argv_opts(&["-c".to_string(), "caf\\w+".to_string()]).unwrap();
    assert_eq!(count_block(d, &o_cnt, &e_caf, None).unwrap(), 1);
    let o_inv = argv_opts(&["-c".to_string(), "-v".to_string(), "caf\\w+".to_string()]).unwrap();
    assert_eq!(count_block(d, &o_inv, &e_caf, None).unwrap(), 2);
    // `-w` on a line containing invalid UTF-8.
    let o_word = argv_opts(&["-w".to_string(), "-o".to_string(), "caf\\w+".to_string()]).unwrap();
    let e_word = Engine::new(&o_word).unwrap();
    let s_word = scan_block(d, &o_word, &e_word, None, true).unwrap();
    assert!(s_word.lines.len() == 1 && s_word.lines[0].matches.len() == 2);
    // `--json` emits base64 `bytes` for the invalid line and valid UTF-8 submatch `text`.
    let o_json = argv_opts(&["--json".to_string(), "2026-12-\\d+".to_string()]).unwrap();
    let e_date = Engine::new(&o_json).unwrap();
    let mut out_j = Vec::new();
    let _ = search_slice(
        "bad.txt".as_bytes(),
        &o_json,
        &e_date,
        false,
        d,
        BinaryCheck::Checked,
        &mut out_j,
        &mut ctx,
        &make_paint("bad.txt".as_bytes(), &o_json, false, file_shape(&o_json)),
        file_shape(&o_json),
    )
    .unwrap();
    let js = to_str(&out_j).unwrap();
    assert!(js.contains("\"bytes\":\"MjAyNi0xMi0wNyD/Cg==\""));
    assert!(js.contains("\"match\":{\"text\":\"2026-12-07\"}"));
    assert!(js.contains("\"start\":0,\"end\":10"));
}

#[test]
fn regex_w_covers_unicode_words_non_word_edges_invalid_utf_8_o_c_and_json() {
    assert_eq!(
        whole_out(
            "xx café! yy\ncaféx\nécafé\n",
            &argv_opts(&["-w".to_string(), "caf[éè]".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:xx café! yy\n"
    );
    assert_eq!(
        whole_out(
            "éfoo\nfooé\n—foo—\n",
            &argv_opts(&["-w".to_string(), "-o".to_string(), "fo[o0]".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:3:foo\n"
    );
    assert_eq!(
        whole_out(
            "foo- bar\nfoo-bar\n",
            &argv_opts(&["-w".to_string(), "-o".to_string(), "fo[o]-".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:foo-\n"
    );
    assert_eq!(
        whole_out(
            "xx café!\ncafé!\ncaféx\n",
            &argv_opts(&["-w".to_string(), "-c".to_string(), "caf[éè]".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2\n"
    );
    let j = whole_out(
        "éfoo foo- bar\n",
        &argv_opts(&[
            "-w".to_string(),
            "--json".to_string(),
            "fo[o]-?".to_string(),
        ])
        .unwrap(),
    )
    .unwrap();
    assert!(j.contains("\"text\":\"foo-\""));
    assert!(j.contains("\"start\":6,\"end\":10"));
    // Whole-word `-w` requires valid UTF-8 non-word scalars or BOF/EOF on both sides (matching `rg 16.0.0`),
    // while explicit `\b` still treats invalid UTF-8 as non-word and `-P -w` uses `(?<!\w)...(?!\w)`.
    let mut bad: Vec<u8> = Vec::new();
    bad.push(0xff);
    for b in "foo".as_bytes() {
        bad.push(*b);
    }
    bad.push(0xff);
    bad.push(10);
    bad.push(97);
    bad.push(0xff);
    for b in "foo".as_bytes() {
        bad.push(*b);
    }
    bad.push(10);
    bad.push(97);
    for b in "foo".as_bytes() {
        bad.push(*b);
    }
    bad.push(10);
    bad.push(97);
    bad.push(0xff);
    bad.push(32);
    for b in "foo".as_bytes() {
        bad.push(*b);
    }
    bad.push(10);
    let o_w = argv_opts(&["-w".to_string(), "-o".to_string(), "fo[o]".to_string()]).unwrap();
    let e_w = Engine::new(&o_w).unwrap();
    let sc = scan_block(&bad[..], &o_w, &e_w, None, true).unwrap();
    assert_eq!(sc.lines.len(), 1);
    assert!(
        sc.lines[0].number == 4
            && sc.lines[0].matches[0].start == 3
            && sc.lines[0].matches[0].end == 6
    );
    let o_pw = argv_opts(&[
        "-P".to_string(),
        "-w".to_string(),
        "-o".to_string(),
        "fo[o]".to_string(),
    ])
    .unwrap();
    let sc_pw = scan_block(&bad[..], &o_pw, &Engine::new(&o_pw).unwrap(), None, true).unwrap();
    assert_eq!(sc_pw.lines.len(), 3);
}

#[test]
fn apply_output_defaults_matches_rg_tty_pipe_single_file_heading_and_column_rules() {
    // Piped multi-file: path on, line numbers off, heading off.
    let mut pm = argv_opts(&["pat".to_string(), "dir".to_string()]).unwrap();
    apply_output_defaults(
        &mut pm,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
    assert!(pm.with_filename && !pm.line_number && !pm.heading);
    // Piped single-file: path off, line numbers off, heading off.
    let mut ps = argv_opts(&["pat".to_string(), "one.txt".to_string()]).unwrap();
    apply_output_defaults(
        &mut ps,
        OutputEnv {
            stdout_tty: false,
            single_file: true,
            sole_stdin: false,
        },
    );
    assert!(!ps.with_filename && !ps.line_number && !ps.heading);
    // TTY multi-file: path on, line numbers on, heading on.
    let mut tm = argv_opts(&["pat".to_string(), "dir".to_string()]).unwrap();
    apply_output_defaults(
        &mut tm,
        OutputEnv {
            stdout_tty: true,
            single_file: false,
            sole_stdin: false,
        },
    );
    assert!(tm.with_filename && tm.line_number && tm.heading);
    // TTY single-file: path off, line numbers on, heading off.
    let mut ts = argv_opts(&["pat".to_string(), "one.txt".to_string()]).unwrap();
    apply_output_defaults(
        &mut ts,
        OutputEnv {
            stdout_tty: true,
            single_file: true,
            sole_stdin: false,
        },
    );
    assert!(!ts.with_filename && ts.line_number && !ts.heading);
    // Explicit overrides always win.
    let mut ov = argv_opts(&[
        "-H".to_string(),
        "-n".to_string(),
        "--no-heading".to_string(),
        "pat".to_string(),
        "one.txt".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut ov,
        OutputEnv {
            stdout_tty: false,
            single_file: true,
            sole_stdin: false,
        },
    );
    assert!(ov.with_filename && ov.line_number && !ov.heading);
    let mut hd = argv_opts(&[
        "--heading".to_string(),
        "pat".to_string(),
        "dir".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut hd,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
    assert!(hd.with_filename && !hd.line_number && hd.heading);
    // --column implies -n unless -N was passed in either order.
    let mut col = argv_opts(&[
        "--column".to_string(),
        "pat".to_string(),
        "one.txt".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut col,
        OutputEnv {
            stdout_tty: false,
            single_file: true,
            sole_stdin: false,
        },
    );
    assert!(col.line_number);
    let mut col_n1 = argv_opts(&[
        "--column".to_string(),
        "-N".to_string(),
        "pat".to_string(),
        "one.txt".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut col_n1,
        OutputEnv {
            stdout_tty: false,
            single_file: true,
            sole_stdin: false,
        },
    );
    assert!(!col_n1.line_number);
    let mut col_n2 = argv_opts(&[
        "-N".to_string(),
        "--column".to_string(),
        "pat".to_string(),
        "one.txt".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut col_n2,
        OutputEnv {
            stdout_tty: false,
            single_file: true,
            sole_stdin: false,
        },
    );
    assert!(!col_n2.line_number);
}

#[test]
fn unknown_flags_and_missing_invalid_values_name_the_exact_flag() {
    assert_eq!(
        usage_msg(&["--no-such-flag".to_string(), "pat".to_string()]),
        "hgrep: unrecognized flag '--no-such-flag'"
    );
    assert_eq!(
        usage_msg(&["--bogus=123".to_string(), "pat".to_string()]),
        "hgrep: unrecognized flag '--bogus'"
    );
    assert_eq!(
        usage_msg(&["-Z".to_string(), "pat".to_string()]),
        "hgrep: unrecognized flag '-Z'"
    );
    assert_eq!(
        usage_msg(&["-iZ".to_string(), "pat".to_string()]),
        "hgrep: unrecognized flag '-Z'"
    );
    assert_eq!(
        usage_msg(&["-r".to_string()]),
        "hgrep: flag '-r' requires a value"
    );
    assert_eq!(
        usage_msg(&["--replace".to_string()]),
        "hgrep: flag '--replace' requires a value"
    );
    assert_eq!(
        usage_msg(&["--after-context".to_string()]),
        "hgrep: flag '--after-context' requires a value"
    );
    assert!(usage_msg(&["-m".to_string(), "abc".to_string(), "pat".to_string()]).contains("'-m'"));
    assert!(
        usage_msg(&[
            "--color".to_string(),
            "purple".to_string(),
            "pat".to_string()
        ])
        .contains("purple")
    );
}

#[test]
fn r_and_replace_expand_literal_0_captures_o_c_color_and_json() {
    assert_eq!(
        whole_out(
            "alpha\nfoo bar foo\nbaz\n",
            &argv_opts(&["-r".to_string(), "[$0]".to_string(), "foo".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:2:[foo] bar [foo]\n"
    );
    assert_eq!(
        whole_out(
            "foo bar foo\n",
            &argv_opts(&["--replace=[${0}]".to_string(), "foo".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:[foo] bar [foo]\n"
    );
    assert_eq!(
        whole_out(
            "foo bar\n",
            &argv_opts(&["-r".to_string(), "$$".to_string(), "foo".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:$ bar\n"
    );
    assert_eq!(
        whole_out(
            "foo bar\n",
            &argv_opts(&["-r".to_string(), String::new(), "foo".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1: bar\n"
    );
    assert_eq!(
        whole_out(
            "foo bar\n",
            &argv_opts(&["-r".to_string(), "[$1][$9]".to_string(), "foo".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:[][] bar\n"
    );
    assert_eq!(
        whole_out(
            "foo bar\n",
            &argv_opts(&["-r".to_string(), "[$1]".to_string(), "f(oo)".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:[oo] bar\n"
    );
    assert_eq!(
        whole_out(
            "2026-12\n",
            &argv_opts(&[
                "-r".to_string(),
                "${m}/${y}".to_string(),
                "(?P<y>[0-9]{4})-(?P<m>[0-9]{2})".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:12/2026\n"
    );
    assert_eq!(
        whole_out(
            "foo bar foo\n",
            &argv_opts(&[
                "-o".to_string(),
                "-r".to_string(),
                "[$0]".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:[foo]\na.txt:1:[foo]\n"
    );
    assert_eq!(
        whole_out(
            "foo\nbaz\n",
            &argv_opts(&[
                "-r".to_string(),
                "X".to_string(),
                "-A1".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:X\na.txt-2-baz\n"
    );
    let col_out = whole_out_color(
        "foo\n",
        &argv_opts(&[
            "-I".to_string(),
            "-N".to_string(),
            "-r".to_string(),
            "[$0]".to_string(),
            "foo".to_string(),
        ])
        .unwrap(),
        true,
    )
    .unwrap();
    assert_eq!(col_out, "\x1b[0m\x1b[1m\x1b[31m[foo]\x1b[0m\n");
    let js_out = whole_out(
        "foo\n",
        &argv_opts(&[
            "--json".to_string(),
            "-r".to_string(),
            "[$0]".to_string(),
            "foo".to_string(),
        ])
        .unwrap(),
    )
    .unwrap();
    assert!(js_out.contains("\"replacement\":{\"text\":\"[foo]\"}"));
}

#[test]
fn r_leftmost_first_regex_replacement_and_non_utf_8_capture_preservation_match_rg_15_2_0() {
    // 1. Alternation divergence: (a*|b) on "aba\n", (a|ab) on "ab\n", unparenthesized a|ab, and leading-literal foo(a|ab).
    assert_eq!(
        whole_out(
            "aba\n",
            &argv_opts(&["-r".to_string(), "[$1]".to_string(), "(a*|b)".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:[a]b[a]\n"
    );
    assert_eq!(
        whole_out(
            "ab\n",
            &argv_opts(&["-r".to_string(), "[$1]".to_string(), "(a|ab)".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:[a]b\n"
    );
    assert_eq!(
        whole_out(
            "abab\n",
            &argv_opts(&["-r".to_string(), "[$1]".to_string(), "(a|ab)".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:[a]b[a]b\n"
    );
    assert_eq!(
        whole_out(
            "ab\n",
            &argv_opts(&["-r".to_string(), "[$0]".to_string(), "a|ab".to_string()]).unwrap()
        )
        .unwrap(),
        "a.txt:1:[a]b\n"
    );
    assert_eq!(
        whole_out(
            "ab\n",
            &argv_opts(&[
                "-r".to_string(),
                "[$0]".to_string(),
                "-e".to_string(),
                "a".to_string(),
                "-e".to_string(),
                "ab".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:[a]b\n"
    );
    assert_eq!(
        whole_out(
            "a.bc\n",
            &argv_opts(&[
                "-F".to_string(),
                "-r".to_string(),
                "[$0]".to_string(),
                "-e".to_string(),
                "a.b".to_string(),
                "-e".to_string(),
                "a.bc".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:[a.b]c\n"
    );
    assert_eq!(
        whole_out(
            "ab\n",
            &argv_opts(&[
                "-F".to_string(),
                "-r".to_string(),
                "X".to_string(),
                "-e".to_string(),
                String::new(),
                "-e".to_string(),
                "a".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:XaXbX\n"
    );
    assert_eq!(
        whole_out(
            "xx fooab yy\n",
            &argv_opts(&[
                "-r".to_string(),
                "[$1]".to_string(),
                "foo(a|ab)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:xx [a]b yy\n"
    );
    assert_eq!(
        whole_out(
            "aba\n",
            &argv_opts(&[
                "-o".to_string(),
                "-r".to_string(),
                "[$1]".to_string(),
                "(a*|b)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:[a]\na.txt:1:[a]\n"
    );
    assert_eq!(
        whole_out(
            "ab\n",
            &argv_opts(&[
                "-o".to_string(),
                "-r".to_string(),
                "[$1]".to_string(),
                "(a|ab)".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:[a]\n"
    );
    let js_ab = whole_out(
        "ab\n",
        &argv_opts(&[
            "--json".to_string(),
            "-r".to_string(),
            "[$1]".to_string(),
            "(a|ab)".to_string(),
        ])
        .unwrap(),
    )
    .unwrap();
    assert!(js_ab.contains(
        "\"match\":{\"text\":\"a\"},\"replacement\":{\"text\":\"[a]\"},\"start\":0,\"end\":1"
    ));
    assert!(js_ab.contains("\"matches\":1"));
    // 2. Non-UTF-8 line preserves numbered ($1) and named (${x}) captures across plain, -o, and --json.
    let mut raw = Vec::new();
    raw.push(b'a');
    raw.push(0xff);
    raw.push(b'b');
    raw.push(NL);
    let d = &raw[..];
    let o_num = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-r".to_string(),
        "[$1]".to_string(),
        "(a|b)".to_string(),
    ])
    .unwrap();
    let e_num = Engine::new(&o_num).unwrap();
    let mut out_num = Vec::new();
    let mut ctx = Ctx::new(0, 0);
    let _ = search_slice(
        "bad.txt".as_bytes(),
        &o_num,
        &e_num,
        false,
        d,
        BinaryCheck::Checked,
        &mut out_num,
        &mut ctx,
        &make_paint("bad.txt".as_bytes(), &o_num, false, file_shape(&o_num)),
        file_shape(&o_num),
    )
    .unwrap();
    let v_num = &out_num[..];
    assert!(
        v_num.len() == 8
            && v_num[0] == b'['
            && v_num[1] == b'a'
            && v_num[2] == b']'
            && v_num[3] == 0xff
            && v_num[4] == b'['
            && v_num[5] == b'b'
            && v_num[6] == b']'
            && v_num[7] == NL
    );
    let o_nam = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-o".to_string(),
        "-r".to_string(),
        "[${x}]".to_string(),
        "(?P<x>a|b)".to_string(),
    ])
    .unwrap();
    let e_nam = Engine::new(&o_nam).unwrap();
    let mut out_nam = Vec::new();
    let _ = search_slice(
        "bad.txt".as_bytes(),
        &o_nam,
        &e_nam,
        false,
        d,
        BinaryCheck::Checked,
        &mut out_nam,
        &mut ctx,
        &make_paint("bad.txt".as_bytes(), &o_nam, false, file_shape(&o_nam)),
        file_shape(&o_nam),
    )
    .unwrap();
    assert_eq!(to_str(&out_nam).unwrap(), "[a]\n[b]\n");
    let o_js = argv_opts(&[
        "--json".to_string(),
        "-r".to_string(),
        "[$1]".to_string(),
        "(a|b)".to_string(),
    ])
    .unwrap();
    let e_js = Engine::new(&o_js).unwrap();
    let mut out_js = Vec::new();
    let _ = search_slice(
        "bad.txt".as_bytes(),
        &o_js,
        &e_js,
        false,
        d,
        BinaryCheck::Checked,
        &mut out_js,
        &mut ctx,
        &make_paint("bad.txt".as_bytes(), &o_js, false, file_shape(&o_js)),
        file_shape(&o_js),
    )
    .unwrap();
    let js_bad = to_str(&out_js).unwrap();
    assert!(js_bad.contains("\"bytes\":\"Yf9iCg==\""));
    assert!(js_bad.contains("\"replacement\":{\"text\":\"[a]\"}"));
    assert!(js_bad.contains("\"replacement\":{\"text\":\"[b]\"}"));
}

#[test]
fn rg_15_2_0_parity_c_v_o_empty_pattern_spans_0_heading_m_o_00_and_z_y_y_refusal() {
    // 1. -c -v -o and --count-matches -v -o return inverted matched line count.
    assert_eq!(
        whole_out(
            "a\nfoo\nb\n",
            &argv_opts(&[
                "-I".to_string(),
                "-c".to_string(),
                "-v".to_string(),
                "-o".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2\n"
    );
    assert_eq!(
        whole_out(
            "a\nfoo foo\nb\n",
            &argv_opts(&[
                "-I".to_string(),
                "--count-matches".to_string(),
                "-v".to_string(),
                "-o".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2\n"
    );
    // 2. Empty pattern "" steps byte boundaries (0..=len) matching rg 16.0.0 when spans are collected.
    assert_eq!(
        whole_out(
            "abc\n",
            &argv_opts(&[
                "-I".to_string(),
                "--count-matches".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "4\n"
    );
    assert_eq!(
        whole_out(
            "abc\n",
            &argv_opts(&[
                "-I".to_string(),
                "-F".to_string(),
                "--count-matches".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "4\n"
    );
    assert_eq!(
        whole_out(
            "abc\n",
            &argv_opts(&[
                "-I".to_string(),
                "-c".to_string(),
                "-o".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "4\n"
    );
    assert_eq!(
        whole_out(
            "abc\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-r".to_string(),
                "X".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "XaXbXcX\n"
    );
    assert_eq!(
        whole_out(
            "abc\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-r".to_string(),
                "X".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "XaXbXcX\n"
    );
    assert_eq!(
        whole_out(
            "aé\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "-b".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "0:\n1:\n2:\n3:\n"
    );
    assert_eq!(
        whole_out(
            "aé\n",
            &argv_opts(&[
                "-I".to_string(),
                "--count-matches".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "4\n"
    );
    assert_eq!(
        whole_out(
            "\n",
            &argv_opts(&[
                "-I".to_string(),
                "--count-matches".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "1\n"
    );
    assert_eq!(
        whole_out(
            "\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-r".to_string(),
                "X".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "X\n"
    );
    assert_eq!(
        whole_out(
            "abc\n",
            &argv_opts(&[
                "-I".to_string(),
                "--column".to_string(),
                "-b".to_string(),
                "-o".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:1:0:\n1:2:1:\n1:3:2:\n1:4:3:\n"
    );
    // 3. -0 with --heading emits NUL-terminated file heading once per file + blank line between files (matching rg 15.2.0).
    let o_nh = argv_opts(&[
        "-0".to_string(),
        "--heading".to_string(),
        "-n".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    let e_nh = Engine::new(&o_nh).unwrap();
    let s_nh = file_shape(&o_nh);
    let mut sink_nh = Vec::new();
    let mut ctx_nh = Ctx::new(0, 0);
    let f1 = text("foo 1\nbar\nfoo 2\n");
    let f2 = text("foo 3\n");
    let _ = search_slice(
        "a.txt".as_bytes(),
        &o_nh,
        &e_nh,
        false,
        &f1[..],
        BinaryCheck::Checked,
        &mut sink_nh,
        &mut ctx_nh,
        &make_paint("a.txt".as_bytes(), &o_nh, false, s_nh),
        s_nh,
    )
    .unwrap();
    let _ = search_slice(
        "b.txt".as_bytes(),
        &o_nh,
        &e_nh,
        false,
        &f2[..],
        BinaryCheck::Checked,
        &mut sink_nh,
        &mut ctx_nh,
        &make_paint("b.txt".as_bytes(), &o_nh, false, s_nh),
        s_nh,
    )
    .unwrap();
    let mut want_nh = Vec::new();
    want_nh.extend_from_slice("a.txt".as_bytes());
    want_nh.push(0);
    want_nh.extend_from_slice("1:foo 1\n3:foo 2\n\nb.txt".as_bytes());
    want_nh.push(0);
    want_nh.extend_from_slice("1:foo 3\n".as_bytes());
    assert!(sink_nh[..] == want_nh[..]);
    // 4. -M -o checks each printed span (or replaced span) against max_columns.
    assert_eq!(
        whole_out(
            "foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-M".to_string(),
                "2".to_string(),
                "-o".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "[Omitted long matching line]\n"
    );
    assert_eq!(
        whole_out(
            "foo bar foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-M".to_string(),
                "5".to_string(),
                "-o".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\nfoo\n"
    );
    assert_eq!(
        whole_out(
            "foo bar foobar\n",
            &argv_opts(&[
                "-I".to_string(),
                "-M".to_string(),
                "5".to_string(),
                "-n".to_string(),
                "--column".to_string(),
                "-b".to_string(),
                "-o".to_string(),
                "foo\\w*".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:1:0:foo\n1:9:8:[Omitted long matching line]\n"
    );
    assert_eq!(
        whole_out(
            "foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-M".to_string(),
                "4".to_string(),
                "-o".to_string(),
                "-r".to_string(),
                "12345".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "[Omitted long matching line]\n"
    );
    assert_eq!(
        whole_out(
            "foobar\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-M".to_string(),
                "4".to_string(),
                "-o".to_string(),
                "-r".to_string(),
                "x".to_string(),
                "foobar".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "x\n"
    );
    assert_eq!(
        whole_out(
            "foobar\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-M".to_string(),
                "4".to_string(),
                "-r".to_string(),
                "x".to_string(),
                "foobar".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "x\n"
    );
    // 5. Literal and regex -r '$00' / '${00}' expand group 0 via pkg/regex expand_template_into.
    assert_eq!(
        whole_out(
            "foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-r".to_string(),
                "$00".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    assert_eq!(
        whole_out(
            "foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-r".to_string(),
                "${00}".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    assert_eq!(
        whole_out(
            "foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-r".to_string(),
                "$00".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    assert_eq!(
        whole_out(
            "foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-r".to_string(),
                "${00}".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    assert_eq!(
        whole_out(
            "foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-r".to_string(),
                "$0a".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "\n"
    );
    assert_eq!(
        whole_out(
            "foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-r".to_string(),
                "${}".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "${}\n"
    );
    // 6. \A and \z are supported; \Z, \y, and \Y are refused.
    assert_eq!(
        whole_out(
            "foo\nbar\n",
            &argv_opts(&["-I".to_string(), "-N".to_string(), "\\Afoo\\z".to_string()]).unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    let o_bad_z = argv_opts(&["foo\\Z".to_string()]).unwrap();
    let o_bad_y = argv_opts(&["\\yfoo".to_string()]).unwrap();
    let o_bad_yy = argv_opts(&["\\Yfoo".to_string()]).unwrap();
    assert!(
        (|| -> Result<bool, heme_regex::Refused> {
            let _ = Engine::new(&o_bad_z)?;
            Ok(false)
        })()
        .unwrap_or(true)
    );
    assert!(
        (|| -> Result<bool, heme_regex::Refused> {
            let _ = Engine::new(&o_bad_y)?;
            Ok(false)
        })()
        .unwrap_or(true)
    );
    assert!(
        (|| -> Result<bool, heme_regex::Refused> {
            let _ = Engine::new(&o_bad_yy)?;
            Ok(false)
        })()
        .unwrap_or(true)
    );
}

#[test]
fn torture_test_fixes_utf_8_escape_regex_leftmost_first_empty_alt_m_terminator_color_merge_eof_empty_step_cli_validation()
 {
    // 1. P0 Panic #1: escape_regex must not trap on non-ASCII UTF-8 bytes under -F -x and -F -e ... -r.
    assert_eq!(
        whole_out(
            "café\nfoo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-x".to_string(),
                "café".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "café\n"
    );
    assert_eq!(
        whole_out(
            "café.1\ncaféX1\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-x".to_string(),
                "café.1".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "café.1\n"
    );
    assert_eq!(
        whole_out(
            "café\nbar\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-e".to_string(),
                "café".to_string(),
                "-e".to_string(),
                "bar".to_string(),
                "-r".to_string(),
                "X".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "X\nX\n"
    );
    // 3. Multi-literal leftmost-first tie-breaking (both small <= 3 and SlimTeddy >= 4).
    assert_eq!(
        whole_out(
            "foo bar foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "foo|foo bar".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\nfoo\n"
    );
    assert_eq!(
        whole_out(
            "foo bar foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "foo bar|foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo bar\nfoo\n"
    );
    assert_eq!(
        whole_out(
            "foo bar baz\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "foo|foo bar|baz|qux|quux|zap".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\nbaz\n"
    );
    assert_eq!(
        whole_out(
            "foo bar foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-o".to_string(),
                "-e".to_string(),
                "foo".to_string(),
                "-e".to_string(),
                "foo bar".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\nfoo\n"
    );
    // 4. Empty + non-empty literal alternation branch order & shadowing.
    assert_eq!(
        whole_out(
            "afoob\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-o".to_string(),
                "-e".to_string(),
                "foo".to_string(),
                "-e".to_string(),
                String::new(),
                "-e".to_string(),
                "b".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "\nfoo\n\n"
    );
    assert_eq!(
        whole_out(
            "afoob\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-o".to_string(),
                "-e".to_string(),
                "b".to_string(),
                "-e".to_string(),
                String::new(),
                "-e".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "\n\n\n\nb\n"
    );
    assert_eq!(
        whole_out(
            "afoob",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-o".to_string(),
                "-e".to_string(),
                "foo".to_string(),
                "-e".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "\nfoo\n"
    );
    assert_eq!(
        whole_out(
            "foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-F".to_string(),
                "-o".to_string(),
                "-w".to_string(),
                "-e".to_string(),
                String::new(),
                "-e".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    // 6. -M / --max-columns includes trailing \n / \r\n in line length.
    assert_eq!(
        whole_out(
            "12345\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-M".to_string(),
                "5".to_string(),
                "1".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "[Omitted long matching line]\n"
    );
    assert_eq!(
        whole_out(
            "12345\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-M".to_string(),
                "6".to_string(),
                "1".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "12345\n"
    );
    assert_eq!(
        whole_out(
            "12345",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-M".to_string(),
                "5".to_string(),
                "1".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "12345\n"
    );
    assert_eq!(
        whole_out(
            "12345\r\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-M".to_string(),
                "6".to_string(),
                "1".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "[Omitted long matching line]\n"
    );
    assert_eq!(
        whole_out(
            "12345\r\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-M".to_string(),
                "7".to_string(),
                "1".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "12345\r\n"
    );
    assert_eq!(
        whole_out(
            "12345\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-M".to_string(),
                "5".to_string(),
                "-r".to_string(),
                "12345".to_string(),
                "12345".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "[Omitted long line with 1 matches]\n"
    );
    assert_eq!(
        whole_out(
            "12345\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-M".to_string(),
                "6".to_string(),
                "-r".to_string(),
                "12345".to_string(),
                "12345".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "12345\n"
    );
    // 8. AnchorWindow soundness on > 1 KiB single line (including overlapping greedy NEEDLE runs).
    let mut big_line = Vec::with_capacity(4200);
    for _i in 0..4000 {
        big_line.push(97);
    }
    big_line.extend_from_slice("FOO_123NEEDLEbarXNEEDLENEEDLEz\n".as_bytes());
    let big_str = to_str(&big_line).unwrap();
    assert_eq!(
        whole_out(
            &big_str,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "[A-Z0-9_]+NEEDLE".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "FOO_123NEEDLE\nXNEEDLENEEDLE\n"
    );
    // 11. --color=always adjacent span merge (plain and -r) & empty-match EOF without trailing \n.
    assert_eq!(
        whole_out_color(
            "quxqux\n",
            &argv_opts(&["-I".to_string(), "-N".to_string(), "qux".to_string()]).unwrap(),
            true
        )
        .unwrap(),
        format!("{ANSI_MATCH}quxqux{ANSI_RESET}\n")
    );
    assert_eq!(
        whole_out_color(
            "quxqux\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-r".to_string(),
                "XY".to_string(),
                "qux".to_string()
            ])
            .unwrap(),
            true
        )
        .unwrap(),
        format!("{ANSI_MATCH}XYXY{ANSI_RESET}\n")
    );
    assert_eq!(
        whole_out(
            "abc",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "\n\n\n"
    );
    assert_eq!(
        whole_out(
            "abc\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "\n\n\n\n"
    );
    assert_eq!(
        whole_out(
            "abc",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "a*".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a\n\n"
    );
    assert_eq!(
        whole_out(
            "abc",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "abc\n"
    );
    assert_eq!(
        whole_out(
            "abc\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "\n"
    );
    assert_eq!(
        whole_out(
            "abc",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "--count-matches".to_string(),
                "$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1\n"
    );
    assert_eq!(
        whole_out(
            "abc",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-r".to_string(),
                "X".to_string(),
                String::new()
            ])
            .unwrap()
        )
        .unwrap(),
        "XaXbXc\n"
    );
    // 12. CLI validation: overflow, leading +, empty --colors, invalid -g globs, strerror format, --help.
    assert!(match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&[
            "-j".to_string(),
            "99999999999999999999".to_string(),
            "a".to_string(),
        ])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help) => false,
        Err(Fault::Version) => false,
        Err(Fault::TypeList) => false,
    });
    assert!(match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&["--colors=".to_string(), "a".to_string()])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help) => false,
        Err(Fault::Version) => false,
        Err(Fault::TypeList) => false,
    });
    assert!(match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&["--colors".to_string(), String::new(), "a".to_string()])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help) => false,
        Err(Fault::Version) => false,
        Err(Fault::TypeList) => false,
    });
    assert!(match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&["-g".to_string(), "[z-a]".to_string(), "a".to_string()])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help) => false,
        Err(Fault::Version) => false,
        Err(Fault::TypeList) => false,
    });
    assert!(match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&["-g".to_string(), "[unclosed".to_string(), "a".to_string()])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help) => false,
        Err(Fault::Version) => false,
        Err(Fault::TypeList) => false,
    });
    assert!(match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&["-g".to_string(), "{a,b".to_string(), "a".to_string()])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help) => false,
        Err(Fault::Version) => false,
        Err(Fault::TypeList) => false,
    });
    assert!(match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&["-g".to_string(), "a,b}".to_string(), "a".to_string()])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help) => false,
        Err(Fault::Version) => false,
        Err(Fault::TypeList) => false,
    });
    assert!(match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&["-g".to_string(), "foo\\".to_string(), "a".to_string()])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help) => false,
        Err(Fault::Version) => false,
        Err(Fault::TypeList) => false,
    });
    assert_eq!(
        argv_opts(&[
            "-g".to_string(),
            "[]a]".to_string(),
            "-g".to_string(),
            "[a-]".to_string(),
            "-g".to_string(),
            "[-a]".to_string(),
            "-g".to_string(),
            String::new(),
            "a".to_string()
        ])
        .unwrap()
        .globs
        .len(),
        4
    );
    assert!(fmt_errno_msg("/x".as_bytes(), os::EACCES).starts_with("hgrep: /x: "));
    assert!(!fmt_errno_msg("/x".as_bytes(), os::EACCES).contains("errno "));
    assert!(HELP_TEXT.contains("never, always, auto, or ansi"));
    assert!(HELP_TEXT.contains("-uuu binary"));
}

#[test]
fn regression_t_type_t_type_not_type_list_and_streaming_v_invert_parity() {
    let tl_err = match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&["--type-list".to_string()])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::TypeList) => true,
        Err(Fault::Help) => false,
        Err(Fault::Version) => false,
        Err(Fault::Usage { .. }) => false,
    };
    assert!(tl_err);
    let tl = format_type_list();
    assert!(
        tl.contains("blood: *.blood")
            && tl.contains("rust: *.rs")
            && tl.contains("ts: *.cts, *.mts, *.ts, *.tsx")
    );
    let bad_t = match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&[
            "-t".to_string(),
            "not_a_real_type_xyz".to_string(),
            "foo".to_string(),
        ])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help) => false,
        Err(Fault::Version) => false,
        Err(Fault::TypeList) => false,
    };
    assert!(bad_t);
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_types").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::write(&path::join(&root, "a.rs"), "HIT\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "b.blood"), "HIT\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "c.py"), "HIT\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "d.h"), "HIT\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "e.c"), "HIT\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "Dockerfile.dev"), "HIT\n".as_bytes()).unwrap();
        let (m1, _, _, o1) = run_par_dir(
            &root,
            &argv_opts(&[
                "-t".to_string(),
                "rs".to_string(),
                "-tblood".to_string(),
                "HIT".to_string(),
            ])
            .unwrap(),
            false,
            2,
        )
        .unwrap();
        assert!(m1 && o1.contains("a.rs") && o1.contains("b.blood") && !o1.contains("c.py"));
        let (m2, _, _, o2) = run_par_dir(
            &root,
            &argv_opts(&[
                "--type=c".to_string(),
                "--type-not=h".to_string(),
                "HIT".to_string(),
            ])
            .unwrap(),
            false,
            2,
        )
        .unwrap();
        assert!(m2 && o2.contains("e.c") && !o2.contains("d.h"));
        let (m3, _, _, o3) = run_par_dir(
            &root,
            &argv_opts(&[
                "-tdocker".to_string(),
                "--sort=none".to_string(),
                "HIT".to_string(),
            ])
            .unwrap(),
            false,
            2,
        )
        .unwrap();
        assert!(m3 && o3.contains("Dockerfile.dev") && !o3.contains("a.rs"));
    };
    let mut big_v = Vec::new();
    for i in 0..40 {
        if i % 5 == 0 {
            big_v.extend_from_slice("plain_row_without_mark_".as_bytes());
            push_u64(&mut big_v, i);
            big_v.push(10);
        } else if i % 5 == 1 {
            big_v.extend_from_slice("UPPER_E_ROW_".as_bytes());
            push_u64(&mut big_v, i);
            big_v.push(10);
        } else {
            big_v.extend_from_slice("contains_e_here_padding_0123456789_".as_bytes());
            push_u64(&mut big_v, i);
            big_v.push(10);
        }
    }
    big_v.extend_from_slice("tail_no_nl".as_bytes());
    let bv = &big_v[..];
    let ov1 = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-v".to_string(),
        "e".to_string(),
    ])
    .unwrap();
    assert_eq!(
        count_block(bv, &ov1, &Engine::new(&ov1).unwrap(), None).unwrap(),
        17
    );
    let (hh1, out1) = scan_human_block(
        bv,
        "x".as_bytes(),
        1,
        &ov1,
        &Engine::new(&ov1).unwrap(),
        None,
        Vec::new(),
    )
    .unwrap();
    assert!(hh1.matched_lines == 17 && text::contains(&to_str(&out1).unwrap(), "tail_no_nl\n"));
    let ovi = argv_opts(&[
        "-I".to_string(),
        "-n".to_string(),
        "-i".to_string(),
        "-v".to_string(),
        "-m3".to_string(),
        "e".to_string(),
    ])
    .unwrap();
    let (hhi, outi) = scan_human_block(
        bv,
        "x".as_bytes(),
        1,
        &ovi,
        &Engine::new(&ovi).unwrap(),
        Some(3),
        Vec::new(),
    )
    .unwrap();
    assert!(
        hhi.matched_lines == 3
            && to_str(&outi).unwrap()
                == "1:plain_row_without_mark_0\n6:plain_row_without_mark_5\n11:plain_row_without_mark_10\n"
    );
    let ovm = argv_opts(&[
        "-I".to_string(),
        "-n".to_string(),
        "-v".to_string(),
        "contains_e".to_string(),
    ])
    .unwrap();
    let (hhm, _) = scan_human_block(
        bv,
        "x".as_bytes(),
        1,
        &ovm,
        &Engine::new(&ovm).unwrap(),
        None,
        Vec::new(),
    )
    .unwrap();
    assert_eq!(hhm.matched_lines, 17);
}

#[test]
fn final_crush_parity_i_literal_fold_a_b_vs_c_m_0_json_json_n_x_foo_w_empty_m_count_v_ctx_i_heading()
 {
    // 1. Hoisted (?i) literal carries `fold: true` across -v, -c, count_block, and scan_human_block.
    assert_eq!(
        whole_out(
            "FOO\nbar\nfoo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-v".to_string(),
                "(?i)foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "bar\n"
    );
    assert_eq!(
        whole_out(
            "FOO\nbar\nfoo\n",
            &argv_opts(&["-I".to_string(), "-c".to_string(), "(?i)foo".to_string()]).unwrap()
        )
        .unwrap(),
        "2\n"
    );
    let o_ci = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-v".to_string(),
        "(?i)foo".to_string(),
    ])
    .unwrap();
    let d_ci = text("FOO\nbar\nfoo\n");
    assert_eq!(
        count_block(&d_ci[..], &o_ci, &Engine::new(&o_ci).unwrap(), None).unwrap(),
        1
    );
    // 2. -A / -B always override -C regardless of CLI order.
    let c_before = argv_opts(&[
        "-C".to_string(),
        "3".to_string(),
        "-A".to_string(),
        "1".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert!(c_before.before == 3 && c_before.after == 1);
    let c_after = argv_opts(&[
        "-A".to_string(),
        "1".to_string(),
        "-C".to_string(),
        "3".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert!(c_after.before == 3 && c_after.after == 1);
    let b_after = argv_opts(&[
        "-B".to_string(),
        "0".to_string(),
        "-C".to_string(),
        "2".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert!(b_after.before == 0 && b_after.after == 2);
    // 3. --json defaults line_number = true and honors -N ("line_number":null).
    let j_def = whole_out(
        "foo\n",
        &argv_opts(&["--json".to_string(), "foo".to_string()]).unwrap(),
    )
    .unwrap();
    assert!(j_def.contains("\"line_number\":1"));
    let j_no_ln = whole_out(
        "foo\n",
        &argv_opts(&["--json".to_string(), "-N".to_string(), "foo".to_string()]).unwrap(),
    )
    .unwrap();
    assert!(j_no_ln.contains("\"line_number\":null"));
    // 4. -x strips redundant top-level ^ / $ anchors per alternation branch.
    assert_eq!(
        whole_out(
            "foo\nfoobar\nbar\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-x".to_string(),
                "^foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\n"
    );
    assert_eq!(
        whole_out(
            "foo\nfoobar\nbar\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-x".to_string(),
                "-e".to_string(),
                "^foo$".to_string(),
                "-e".to_string(),
                "bar$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "foo\nbar\n"
    );
    // 5. -w with empty pattern compiles cleanly via Matcher.compile(..., word: true) (matches rg: 0 on "a b", 1 on "a  b").
    let o_we = argv_opts(&[
        "-I".to_string(),
        "-c".to_string(),
        "-w".to_string(),
        String::new(),
    ])
    .unwrap();
    let e_we = Engine::new(&o_we).unwrap();
    let d_we0 = text("a b\n");
    let d_we1 = text("a  b\n");
    assert_eq!(count_block(&d_we0[..], &o_we, &e_we, None).unwrap(), 0);
    assert_eq!(count_block(&d_we1[..], &o_we, &e_we, None).unwrap(), 1);
    // 6. -M omits long matching lines with `[Omitted long line with N matches]` when spans are active.
    assert_eq!(
        whole_out(
            "foo foo foo foo foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-M".to_string(),
                "10".to_string(),
                "--column".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:[Omitted long line with 5 matches]\n"
    );
    assert_eq!(
        whole_out(
            "foo foo foo foo foo\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-M".to_string(),
                "10".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "[Omitted long matching line]\n"
    );
    // 7. -v context lines populate submatches across --json, -o, -r, --color=always, and --column.
    assert_eq!(
        whole_out(
            "hello world\nfoo bar baz bar\nline3\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-v".to_string(),
                "-o".to_string(),
                "-C".to_string(),
                "1".to_string(),
                "bar".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "hello world\nbar\nbar\nline3\n"
    );
    assert_eq!(
        whole_out(
            "hello world\nfoo bar baz\nline3\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-v".to_string(),
                "-r".to_string(),
                "[$0]".to_string(),
                "-C".to_string(),
                "1".to_string(),
                "bar".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "hello world\nfoo [bar] baz\nline3\n"
    );
    assert_eq!(
        whole_out(
            "hello world\nfoo bar baz\nline3\n",
            &argv_opts(&[
                "-I".to_string(),
                "-n".to_string(),
                "-v".to_string(),
                "--column".to_string(),
                "-C".to_string(),
                "1".to_string(),
                "bar".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:hello world\n2-5-foo bar baz\n3:line3\n"
    );
    let j_vc = whole_out(
        "hello world\nfoo bar baz\nline3\n",
        &argv_opts(&[
            "--json".to_string(),
            "-v".to_string(),
            "-C".to_string(),
            "1".to_string(),
            "bar".to_string(),
        ])
        .unwrap(),
    )
    .unwrap();
    assert!(j_vc.contains("\"type\":\"context\"") && j_vc.contains("\"text\":\"bar\""));
    // 8. -I --heading still emits blank line separators between files without printing filenames.
    let o_ih = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "--heading".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    let e_ih = Engine::new(&o_ih).unwrap();
    let s_ih = file_shape(&o_ih);
    let mut sink_ih = Vec::new();
    let mut ctx_ih = Ctx::new(0, 0);
    let f1 = text("foo 1\n");
    let f2 = text("foo 2\n");
    let _ = search_slice(
        "a.txt".as_bytes(),
        &o_ih,
        &e_ih,
        false,
        &f1[..],
        BinaryCheck::Checked,
        &mut sink_ih,
        &mut ctx_ih,
        &make_paint("a.txt".as_bytes(), &o_ih, false, s_ih),
        s_ih,
    )
    .unwrap();
    let _ = search_slice(
        "b.txt".as_bytes(),
        &o_ih,
        &e_ih,
        false,
        &f2[..],
        BinaryCheck::Checked,
        &mut sink_ih,
        &mut ctx_ih,
        &make_paint("b.txt".as_bytes(), &o_ih, false, s_ih),
        s_ih,
    )
    .unwrap();
    assert_eq!(to_str(&sink_ih).unwrap(), "foo 1\n\nfoo 2\n");
}

#[test]
fn drop_in_parity_vimgrep_passthru_crlf_stats_and_max_filesize_cli() {
    // 1. --vimgrep implies -n, --column, --no-heading, -H and emits one line per match.
    let mut o_vg = argv_opts(&["--vimgrep".to_string(), "foo".to_string()]).unwrap();
    apply_output_defaults(
        &mut o_vg,
        OutputEnv {
            stdout_tty: true,
            single_file: false,
            sole_stdin: false,
        },
    );
    assert!(o_vg.vimgrep && o_vg.line_number && o_vg.column && !o_vg.heading && o_vg.with_filename);
    assert_eq!(
        whole_out("foo bar foo\nno match\nfoo\n", &o_vg).unwrap(),
        "a.txt:1:1:foo bar foo\na.txt:1:9:foo bar foo\na.txt:3:1:foo\n"
    );
    let mut o_vg_r = argv_opts(&[
        "--vimgrep".to_string(),
        "-r".to_string(),
        "XX".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut o_vg_r,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
    assert_eq!(
        whole_out("foo bar foo\n", &o_vg_r).unwrap(),
        "a.txt:1:1:XX bar XX\na.txt:1:8:XX bar XX\n"
    );
    let mut o_vg_c = argv_opts(&[
        "--vimgrep".to_string(),
        "-C".to_string(),
        "1".to_string(),
        "baz".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut o_vg_c,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
    assert_eq!(
        whole_out("one\nbaz\ntwo\n", &o_vg_c).unwrap(),
        "a.txt-1-one\na.txt:2:1:baz\na.txt-3-two\n"
    );
    // 2. --passthru prints every line (matches with ':', non-matches with '-') without '--' separators.
    let o_pt = argv_opts(&[
        "--passthru".to_string(),
        "-n".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("a\nfoo\nb\nfoo\nc\n", &o_pt).unwrap(),
        "a.txt-1-a\na.txt:2:foo\na.txt-3-b\na.txt:4:foo\na.txt-5-c\n"
    );
    let o_pt_m = argv_opts(&[
        "--passthru".to_string(),
        "-n".to_string(),
        "-m".to_string(),
        "1".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("a\nfoo\nb\nfoo\n", &o_pt_m).unwrap(),
        "a.txt-1-a\na.txt:2:foo\na.txt-3-b\na.txt-4-foo\n"
    );
    let o_pt_v = argv_opts(&[
        "--passthru".to_string(),
        "-n".to_string(),
        "-v".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("a\nfoo\nb\n", &o_pt_v).unwrap(),
        "a.txt:1:a\na.txt-2-foo\na.txt:3:b\n"
    );
    // 3. --crlf treats \r\n as terminator for $ and -x while preserving \r\n in output (matching rg).
    let crlf_data = "alpha\r\nbeta\r\ngamma\r\n".to_string();
    let o_no_crlf = argv_opts(&["-I".to_string(), "-N".to_string(), "beta$".to_string()]).unwrap();
    assert_eq!(whole_out(&crlf_data, &o_no_crlf).unwrap(), "");
    let o_crlf = argv_opts(&[
        "--crlf".to_string(),
        "-I".to_string(),
        "-N".to_string(),
        "beta$".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out(&crlf_data, &o_crlf).unwrap(), "beta\r\n");
    let o_crlf_x = argv_opts(&[
        "--crlf".to_string(),
        "-I".to_string(),
        "-N".to_string(),
        "-x".to_string(),
        "-F".to_string(),
        "beta".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out(&crlf_data, &o_crlf_x).unwrap(), "beta\r\n");
    let o_crlf_c = argv_opts(&[
        "--crlf".to_string(),
        "-I".to_string(),
        "-c".to_string(),
        "a$".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out(&crlf_data, &o_crlf_c).unwrap(), "3\r\n");
    let o_crlf_o = argv_opts(&[
        "--crlf".to_string(),
        "-I".to_string(),
        "-N".to_string(),
        "-o".to_string(),
        "beta$".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out(&crlf_data, &o_crlf_o).unwrap(), "beta\r\n");
    let o_crlf_v = argv_opts(&[
        "--crlf".to_string(),
        "-I".to_string(),
        "-N".to_string(),
        "-v".to_string(),
        "beta$".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out(&crlf_data, &o_crlf_v).unwrap(),
        "alpha\r\ngamma\r\n"
    );
    let o_crlf_pt = argv_opts(&[
        "--crlf".to_string(),
        "-I".to_string(),
        "-N".to_string(),
        "--passthru".to_string(),
        "beta$".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out(&crlf_data, &o_crlf_pt).unwrap(),
        "alpha\r\nbeta\r\ngamma\r\n"
    );
    // 4. --stats footer formatting and --max-filesize K/M/G (case-insensitive) parsing.
    let mut s_out = Vec::new();
    push_human_stats(
        &mut s_out,
        Totals {
            searches: 2,
            matched_files: 1,
            bytes: 120,
            lines: 3,
            matches: 5,
            bytes_printed: 42,
            elapsed_ns: 1_234_567,
        },
        2_000_000,
    );
    let stxt = to_str(&s_out).unwrap();
    assert_eq!(
        stxt,
        "\n5 matches\n3 matched lines\n1 files contained matches\n2 files searched\n42 bytes printed\n120 bytes searched\n0.001235 seconds spent searching\n0.002000 seconds total\n"
    );
    let o_mf1 = argv_opts(&[
        "--max-filesize".to_string(),
        "512".to_string(),
        "x".to_string(),
    ])
    .unwrap();
    assert!(matches!(o_mf1.max_filesize, Some(512)));
    let o_mfk = argv_opts(&["--max-filesize=2k".to_string(), "x".to_string()]).unwrap();
    assert!(matches!(o_mfk.max_filesize, Some(2048)));
    let o_mfm = argv_opts(&[
        "--max-filesize".to_string(),
        "1M".to_string(),
        "x".to_string(),
    ])
    .unwrap();
    assert!(matches!(o_mfm.max_filesize, Some(1048576)));
    let o_mfg = argv_opts(&[
        "--max-filesize".to_string(),
        "1g".to_string(),
        "x".to_string(),
    ])
    .unwrap();
    assert!(matches!(o_mfg.max_filesize, Some(1073741824)));
    assert!(
        parse_argv(&[
            "--max-filesize".to_string(),
            "bad".to_string(),
            "x".to_string()
        ])
        .is_err()
    );
    assert!(parse_argv(&["-d".to_string(), "nope".to_string(), "x".to_string()]).is_err());
}

#[test]
fn p1_1_p1_3_p1_6_p1_8_and_torture_8_crlf_preservation_pwd_g_prefix_vimgrep_b_r_v_ctx_and_color_always()
 {
    // P1-1: --crlf preserves \r\n across plain, color, -C, --passthru, -r, -o, --vimgrep, and EOF no-NL.
    let d = "alpha\r\nbeta\r\ngamma\r\n".to_string();
    assert_eq!(
        whole_out(
            &d,
            &argv_opts(&[
                "--crlf".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "-r".to_string(),
                "XX".to_string(),
                "beta$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "XX\r\n"
    );
    assert_eq!(
        whole_out(
            &d,
            &argv_opts(&[
                "--crlf".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "-o".to_string(),
                "-r".to_string(),
                "XX".to_string(),
                "beta$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "XX\r\n"
    );
    assert_eq!(
        whole_out_color(
            &d,
            &argv_opts(&[
                "--crlf".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "--color".to_string(),
                "always".to_string(),
                "beta$".to_string()
            ])
            .unwrap(),
            true
        )
        .unwrap(),
        "\x1b[0m\x1b[1m\x1b[31mbeta\x1b[0m\r\n"
    );
    assert_eq!(
        whole_out_color(
            &d,
            &argv_opts(&[
                "--crlf".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "--color".to_string(),
                "always".to_string(),
                "-r".to_string(),
                "XX".to_string(),
                "beta$".to_string()
            ])
            .unwrap(),
            true
        )
        .unwrap(),
        "\x1b[0m\x1b[1m\x1b[31mXX\x1b[0m\r\n"
    );
    assert_eq!(
        whole_out(
            &d,
            &argv_opts(&[
                "--crlf".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "-C".to_string(),
                "1".to_string(),
                "beta$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "alpha\r\nbeta\r\ngamma\r\n"
    );
    assert_eq!(
        whole_out(
            "hit\r\na\r\nb\r\nc\r\nhit\r\n",
            &argv_opts(&[
                "--crlf".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "-C".to_string(),
                "1".to_string(),
                "hit$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "hit\r\na\r\n--\r\nc\r\nhit\r\n"
    );
    assert_eq!(
        whole_out(
            "beta",
            &argv_opts(&[
                "--crlf".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "beta$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "beta\r\n"
    );
    assert_eq!(
        whole_out(
            "beta\r\n",
            &argv_opts(&[
                "--crlf".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "-M".to_string(),
                "5".to_string(),
                "beta".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "[Omitted long matching line]\r\n"
    );
    assert_eq!(
        whole_out(
            "beta\r\n",
            &argv_opts(&[
                "--crlf".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "-M".to_string(),
                "6".to_string(),
                "beta".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "beta\r\n"
    );
    let mut o_vcrlf = argv_opts(&[
        "--crlf".to_string(),
        "--vimgrep".to_string(),
        "-r".to_string(),
        "XX".to_string(),
        "beta$".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut o_vcrlf,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
    assert_eq!(whole_out(&d, &o_vcrlf).unwrap(), "a.txt:2:1:XX\r\n");
    // P1-3: glob_prefix_with_cwd strips $PWD/ and repeated ./ prefixes without dropping absolute roots.
    assert_eq!(
        glob_prefix_with_cwd("/work/repo/apps/hgrep/", "/work/repo"),
        "apps/hgrep"
    );
    assert_eq!(glob_prefix_with_cwd("/work/repo/", "/work/repo"), "");
    assert_eq!(
        glob_prefix_with_cwd("/other/dir/apps/hgrep/", "/work/repo"),
        "/other/dir/apps/hgrep"
    );
    assert_eq!(glob_prefix_with_cwd("././apps/hgrep/", ""), "apps/hgrep");
    let gp_under = make_glob_parent(
        &glob_prefix_with_cwd("/work/repo/apps/hgrep/", "/work/repo"),
        "".as_bytes(),
    );
    let mut gs1 = walker::EntryScratch::new();
    let o_g1 = argv_opts(&[
        "-g".to_string(),
        "apps/hgrep/cli.blood".to_string(),
        "x".to_string(),
    ])
    .unwrap();
    assert!(walker::allowed_entry(
        &o_g1.globs[..],
        gp_under.as_bytes(),
        "cli.blood".as_bytes(),
        walker::EntryKind::File,
        &mut gs1
    ));
    let o_g2 = argv_opts(&["-g".to_string(), "/cli.blood".to_string(), "x".to_string()]).unwrap();
    gs1.reset();
    assert!(!walker::allowed_entry(
        &o_g2.globs[..],
        gp_under.as_bytes(),
        "cli.blood".as_bytes(),
        walker::EntryKind::File,
        &mut gs1
    ));
    // P1-6: --vimgrep -b -r pairs post-replacement column with post-replacement byte offset.
    let mut o_vbr = argv_opts(&[
        "--vimgrep".to_string(),
        "-b".to_string(),
        "-r".to_string(),
        "X".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut o_vbr,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
    assert_eq!(
        whole_out("ééfoo bar foo\n", &o_vbr).unwrap(),
        "a.txt:1:5:4:ééX bar X\na.txt:1:11:10:ééX bar X\n"
    );
    // P1-8: -v context preserves crlf, replace, patterns, and fixed in probe_opts (leftmost-first PikeVM).
    let o_vpike = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-v".to_string(),
        "-C".to_string(),
        "1".to_string(),
        "-r".to_string(),
        "XXX".to_string(),
        "-e".to_string(),
        "foo".to_string(),
        "-e".to_string(),
        "foobar".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("keep1\nfoobar\nkeep2\n", &o_vpike).unwrap(),
        "keep1\nXXXbar\nkeep2\n"
    );
    let o_vc = argv_opts(&[
        "--crlf".to_string(),
        "-I".to_string(),
        "-N".to_string(),
        "-v".to_string(),
        "-C".to_string(),
        "1".to_string(),
        "-r".to_string(),
        "XXX".to_string(),
        "bar$".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("keep1\r\nfoo bar\r\nkeep2\r\n", &o_vc).unwrap(),
        "keep1\r\nfoo XXX\r\nkeep2\r\n"
    );
    // Torture #8: --color always adds magenta path codes to -c/--count-matches/-l/--files-without-match/--files
    // and highlights only that row's submatch in --vimgrep (with and without -r).
    let mp = "\x1b[0m\x1b[35ma.txt\x1b[0m".to_string();
    assert_eq!(
        whole_out_color(
            "foo bar foo\n",
            &argv_opts(&[
                "--color".to_string(),
                "always".to_string(),
                "-H".to_string(),
                "-c".to_string(),
                "foo".to_string()
            ])
            .unwrap(),
            true
        )
        .unwrap(),
        format!("{mp}:1\n")
    );
    assert_eq!(
        whole_out_color(
            "foo bar foo\n",
            &argv_opts(&[
                "--color".to_string(),
                "always".to_string(),
                "-H".to_string(),
                "--count-matches".to_string(),
                "foo".to_string()
            ])
            .unwrap(),
            true
        )
        .unwrap(),
        format!("{mp}:2\n")
    );
    assert_eq!(
        whole_out_color(
            "foo bar foo\n",
            &argv_opts(&[
                "--color".to_string(),
                "always".to_string(),
                "-l".to_string(),
                "foo".to_string()
            ])
            .unwrap(),
            true
        )
        .unwrap(),
        format!("{mp}\n")
    );
    assert_eq!(
        whole_out_color(
            "baz\n",
            &argv_opts(&[
                "--color".to_string(),
                "always".to_string(),
                "--files-without-match".to_string(),
                "foo".to_string()
            ])
            .unwrap(),
            true
        )
        .unwrap(),
        format!("{mp}\n")
    );
    let mut fp_out = Vec::new();
    push_path(
        &mut fp_out,
        "a.txt".as_bytes(),
        &argv_opts(&["--files".to_string()]).unwrap(),
        true,
    );
    assert_eq!(to_str(&fp_out).unwrap(), format!("{mp}\n"));
    let mut o_vc1 = argv_opts(&[
        "--color".to_string(),
        "always".to_string(),
        "--vimgrep".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut o_vc1,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
    assert_eq!(
        whole_out_color("foo bar foo\n", &o_vc1, true).unwrap(),
        format!(
            "{mp}:\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m1\x1b[0m:\x1b[0m\x1b[1m\x1b[31mfoo\x1b[0m bar foo\n{mp}:\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m9\x1b[0m:foo bar \x1b[0m\x1b[1m\x1b[31mfoo\x1b[0m\n"
        )
    );
    let mut o_vcr = argv_opts(&[
        "--color".to_string(),
        "always".to_string(),
        "--vimgrep".to_string(),
        "-r".to_string(),
        "XX".to_string(),
        "foo".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut o_vcr,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
    assert_eq!(
        whole_out_color("foo bar foo\n", &o_vcr, true).unwrap(),
        format!(
            "{mp}:\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m1\x1b[0m:\x1b[0m\x1b[1m\x1b[31mXX\x1b[0m bar XX\n{mp}:\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m8\x1b[0m:XX bar \x1b[0m\x1b[1m\x1b[31mXX\x1b[0m\n"
        )
    );
}

#[test]
fn help_advertises_short_flag_parsing_accepts_alone_and_help_heads_with_0_1_6() {
    assert_eq!(VERSION_TEXT, format!("hgrep {VERSION_TRIPLE}"));
    assert!(help_text().starts_with(&format!("{VERSION_TEXT}\n")));
    assert!(HELP_TEXT.contains("\n  -., --hidden"));
    assert!(!HELP_TEXT.contains("-.  --hidden"));
    assert!(
        argv_opts(&["-.".to_string(), "pat".to_string()])
            .unwrap()
            .hidden
    );
    assert!(
        argv_opts(&["-a.".to_string(), "pat".to_string()])
            .unwrap()
            .text
            && argv_opts(&["-a.".to_string(), "pat".to_string()])
                .unwrap()
                .hidden
    );
    assert!(
        usage_msg(&["-.,".to_string(), "pat".to_string()]).starts_with("hgrep: unrecognized flag")
    );
}

#[test]
fn trim_trims_leading_ascii_whitespace_on_match_context_o_and_passthru_lines() {
    let o = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "--trim".to_string(),
        "alpha".to_string(),
    ])
    .unwrap();
    assert!(o.trim);
    assert_eq!(
        whole_out("   alpha one\n\t beta two\nno indent alpha\n", &o).unwrap(),
        "alpha one\nno indent alpha\n"
    );
    let ctx = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "--trim".to_string(),
        "-A1".to_string(),
        "a".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("  a\n\t ctx\n  a\n", &ctx).unwrap(),
        "a\nctx\na\n"
    );
    let om = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "--trim".to_string(),
        "-o".to_string(),
        " alpha".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("   alpha beta\n", &om).unwrap(), "alpha\n");
    let pass = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "--trim".to_string(),
        "--passthru".to_string(),
        "a".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("  a\n  other\n", &pass).unwrap(), "a\nother\n");
    // Columns stay based on the original line, like `rg --trim --column`.
    let col = argv_opts(&[
        "-I".to_string(),
        "-n".to_string(),
        "--column".to_string(),
        "--trim".to_string(),
        "alpha".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("   alpha\n", &col).unwrap(), "1:4:alpha\n");
}

#[test]
fn context_separator_and_no_context_separator_control_only_the_group_separator() {
    let def = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-A1".to_string(),
        "a|b".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("a\nx\ny\nb\n", &def).unwrap(), "a\nx\n--\nb\n");
    let custom = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-A1".to_string(),
        "--context-separator=~~".to_string(),
        "a|b".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("a\nx\ny\nb\n", &custom).unwrap(), "a\nx\n~~\nb\n");
    let empty = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-A1".to_string(),
        "--context-separator=".to_string(),
        "a|b".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("a\nx\ny\nb\n", &empty).unwrap(), "a\nx\n\nb\n");
    let none = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-A1".to_string(),
        "--no-context-separator".to_string(),
        "a|b".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("a\nx\ny\nb\n", &none).unwrap(), "a\nx\nb\n");
    // A later --context-separator wins over --no-context-separator, and vice versa.
    let back = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-A1".to_string(),
        "--no-context-separator".to_string(),
        "--context-separator=%%".to_string(),
        "a|b".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("a\nx\ny\nb\n", &back).unwrap(), "a\nx\n%%\nb\n");
    let off = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-A1".to_string(),
        "--context-separator=%%".to_string(),
        "--no-context-separator".to_string(),
        "a|b".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("a\nx\ny\nb\n", &off).unwrap(), "a\nx\nb\n");
}

#[test]
fn trim_with_r_replaces_against_the_original_body_then_trims_the_replacement_output() {
    // The capture sees the indentation that --trim later removes.
    let caps = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "--trim".to_string(),
        "-r".to_string(),
        "$1".to_string(),
        "^\\s+(\\w+)".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("   alpha beta\n", &caps).unwrap(), "alpha beta\n");
    // Whitespace introduced by the replacement template is trimmed too.
    let lead = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "--trim".to_string(),
        "-r".to_string(),
        "   X".to_string(),
        "alpha".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("   alpha one\n", &lead).unwrap(), "X one\n");
    // Trim happens before --max-columns measures the replaced line.
    let maxed = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "--trim".to_string(),
        "-r".to_string(),
        "abcdef".to_string(),
        "-M".to_string(),
        "7".to_string(),
        "alpha".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("   alpha\n", &maxed).unwrap(), "abcdef\n");
}

#[test]
fn trim_shortens_vimgrep_bodies_before_max_columns_and_its_preview() {
    let mut o_plain = argv_opts(&[
        "--trim".to_string(),
        "--vimgrep".to_string(),
        "abcdef".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut o_plain,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
    assert_eq!(
        whole_out("   abcdef\n", &o_plain).unwrap(),
        "a.txt:1:4:abcdef\n"
    );
    let mut o_omit = argv_opts(&[
        "--trim".to_string(),
        "--vimgrep".to_string(),
        "-M".to_string(),
        "7".to_string(),
        "abcdef".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut o_omit,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
    assert_eq!(
        whole_out("   abcdef\n", &o_omit).unwrap(),
        "a.txt:1:4:abcdef\n"
    );
    let mut o_prev = argv_opts(&[
        "--trim".to_string(),
        "--vimgrep".to_string(),
        "-M".to_string(),
        "5".to_string(),
        "--max-columns-preview".to_string(),
        "abcdef".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut o_prev,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
    assert_eq!(
        whole_out("   abcdef\n", &o_prev).unwrap(),
        "a.txt:1:4:abcde [... 0 more matches]\n"
    );
}

#[test]
fn u_o_trim_trims_each_multi_line_segment_before_max_columns() {
    let o = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-U".to_string(),
        "-o".to_string(),
        "--trim".to_string(),
        "alpha\n +beta".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("   alpha\n   beta\n", &o).unwrap(),
        "alpha\nbeta\n"
    );
    let maxed = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-U".to_string(),
        "-o".to_string(),
        "--trim".to_string(),
        "-M".to_string(),
        "5".to_string(),
        "alpha\n +beta".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("   alpha\n   beta\n", &maxed).unwrap(),
        "alpha\nbeta\n"
    );
}

#[test]
fn context_separator_consumes_a_following_no_config_as_its_value_config_scan() {
    assert!(long_flag_takes_value(
        &cli_spec(),
        "--context-separator".as_bytes()
    ));
    assert!(!argv_has_no_config(&[
        "hgrep".to_string(),
        "--context-separator".to_string(),
        "--no-config".to_string(),
        "pat".to_string()
    ]));
    assert!(argv_has_no_config(&[
        "hgrep".to_string(),
        "--no-config".to_string(),
        "pat".to_string()
    ]));
    let o = argv_opts(&[
        "--context-separator".to_string(),
        "--no-config".to_string(),
        "pat".to_string(),
    ])
    .unwrap();
    assert!(match &o.context_separator {
        Some(s) => s == "--no-config",
        None => false,
    });
}

#[test]
fn uo_trim_emits_whitespace_only_segments_instead_of_dropping_them() {
    let o = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-Uo".to_string(),
        "--trim".to_string(),
        "   ".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("   foo\n", &o).unwrap(), "\n");
    assert_eq!(whole_out("foo\n   \nbar\n", &o).unwrap(), "\n");
    let n = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-Uo".to_string(),
        "--trim".to_string(),
        "-n".to_string(),
        "   ".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("foo\n   \nbar\n", &n).unwrap(), "2:\n");
    // A newline-only match still emits nothing, matching rg.
    let nl = argv_opts(&[
        "-I".to_string(),
        "-N".to_string(),
        "-Uo".to_string(),
        "--trim".to_string(),
        "\\n".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("foo\nbar\n", &nl).unwrap(), "");
}

#[test]
fn color_on_windows_term_policy_allows_unset_term_on_windows_tty_while_still_honoring_term_dumb() {
    // Windows target (2u8): unset TERM does not disable --color=auto; TERM=dumb still disables it.
    assert!(!term_disables_color(None, 2));
    assert!(term_disables_color(Some("dumb".to_string()).as_deref(), 2));
    assert!(!term_disables_color(
        Some("xterm-256color".to_string()).as_deref(),
        2
    ));
    // Unix targets (0u8 Linux, 1u8 macOS): unset TERM or TERM=dumb disables --color=auto.
    assert!(term_disables_color(None, 0));
    assert!(term_disables_color(None, 1));
    assert!(term_disables_color(Some("dumb".to_string()).as_deref(), 0));
    assert!(!term_disables_color(
        Some("xterm-256color".to_string()).as_deref(),
        1
    ));
    // display_path strips leading ./ everywhere, and .\ only on Windows (never on Unix).
    assert_eq!(t_dp_for("./a/b.txt".as_bytes(), true, 0), "a/b.txt");
    assert_eq!(t_dp_for(".\\a\\b.txt".as_bytes(), true, 0), ".\\a\\b.txt");
    assert_eq!(t_dp_for(".\\a\\b.txt".as_bytes(), true, 2), "a\\b.txt");
    assert_eq!(t_dp_for(".\\a\\b.txt".as_bytes(), false, 2), ".\\a\\b.txt");
    // Non-Windows enable_vt_out() is a safe true no-op.
    if os::target_os() != 2 {
        assert!({ sys::enable_vt_out() });
    }
}

#[test]
fn regression_crlf_terminates_c_count_matches_and_l_records_with_crlf() {
    {
        let _layers = layers(&["EmptyEnv", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_crlf").unwrap();
        let _later = Defer(|| {
            let _ = sys::Fs::remove_tree(&root);
        });
        let f = t_host_join(&root, "c.txt");
        sys::Fs::write(&f, &text("x\r\nneedle\r\n")).unwrap();
        let mut scratch = Vec::with_capacity(READ_BLOCK);
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let o_c = argv_opts(&[
            "--crlf".to_string(),
            "-c".to_string(),
            "--no-filename".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        let _hc = search_file(
            f.clone().as_bytes(),
            &o_c,
            &Engine::new(&o_c).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert_eq!(to_str(&sink).unwrap(), "1\r\n");
        sink.clear();
        let o_m = argv_opts(&[
            "--crlf".to_string(),
            "--count-matches".to_string(),
            "--no-filename".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        let _hm = search_file(
            f.clone().as_bytes(),
            &o_m,
            &Engine::new(&o_m).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert_eq!(to_str(&sink).unwrap(), "1\r\n");
        let (m_l, err_l, _t, out_l) = run_par_dir(
            &root.clone(),
            &argv_opts(&["--crlf".to_string(), "-l".to_string(), "needle".to_string()]).unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(m_l && !err_l && out_l == format!("{f}\r\n"));
        // --files keeps its plain '\n' under --crlf, matching ripgrep.
        let (m_f, err_f, _tf, out_f) = run_par_dir(
            &root,
            &argv_opts(&["--crlf".to_string(), "--files".to_string()]).unwrap(),
            false,
            1,
        )
        .unwrap();
        assert!(m_f && !err_f && out_f == format!("{f}\n"));
    };
}

#[test]
fn short_attached_x_value_strips_one_leading_so_every_rg_spelled_flag_parses() {
    let o = argv_opts(&[
        "-e=alpha".to_string(),
        "-g=*.txt".to_string(),
        "-t=txt".to_string(),
        "-T=rs".to_string(),
        "-E=utf-8".to_string(),
        "-r=REPL".to_string(),
        "-f=pat.txt".to_string(),
        "dir".to_string(),
    ])
    .unwrap();
    assert!(o.patterns.len() == 1 && o.patterns[0] == "alpha");
    assert!(o.globs.len() == 1 && o.globs[0].pattern == b"*.txt");
    assert!(o.pattern_files.len() == 1 && o.pattern_files[0] == "pat.txt");
    assert!(o.roots.len() == 1 && root_is(&o, 0, "dir"));
    assert!(matches!(o.encoding, Encoding::Utf8));
    assert!(match &o.replace {
        Some(v) => v == "REPL",
        None => false,
    });
    assert!(
        type_filter_allows_bytes(&o.types, "a.txt".as_bytes())
            && !type_filter_allows_bytes(&o.types, "a.rs".as_bytes())
    );
    let a = argv_opts(&["-A=1".to_string(), "x".to_string()]).unwrap();
    assert!(a.after == 1 && a.before == 0);
    let b = argv_opts(&["-B=1".to_string(), "x".to_string()]).unwrap();
    assert!(b.before == 1 && b.after == 0);
    let c = argv_opts(&["-C=1".to_string(), "x".to_string()]).unwrap();
    assert!(c.before == 1 && c.after == 1);
    let m = argv_opts(&["-m=1".to_string(), "x".to_string()]).unwrap();
    assert!(match m.limit {
        Some(v) => v == 1,
        None => false,
    });
    assert_eq!(
        argv_opts(&["-j=1".to_string(), "x".to_string()])
            .unwrap()
            .threads,
        1
    );
    let d = argv_opts(&["-d=1".to_string(), "x".to_string()]).unwrap();
    assert!(match d.max_depth {
        Some(v) => v == 1,
        None => false,
    });
    let cols = argv_opts(&["-M=10".to_string(), "x".to_string()]).unwrap();
    assert!(match cols.max_columns {
        Some(v) => v == 10,
        None => false,
    });
    // Exactly one leading '=' is stripped; a value that really starts with '=' keeps the rest.
    assert_eq!(
        argv_opts(&["-e==lit".to_string()]).unwrap().patterns[0],
        "=lit"
    );
    assert_eq!(
        argv_opts(&["-e===-x".to_string()]).unwrap().patterns[0],
        "==-x"
    );
    assert_eq!(
        argv_opts(&["-e".to_string(), "=lit".to_string()])
            .unwrap()
            .patterns[0],
        "=lit"
    );
    let empty = argv_opts(&["-e=".to_string(), "dir".to_string()]).unwrap();
    assert!(empty.patterns.len() == 1 && empty.patterns[0].is_empty() && root_is(&empty, 0, "dir"));
    // A malformed count still fails instead of becoming a stray value.
    assert!(parse_fails(&["-m=".to_string(), "x".to_string()]));
    // `--` stops rewriting: everything after it is a pattern or a path, `=` and all.
    let dd_pat =
        argv_opts(&["--".to_string(), "-e=alpha".to_string(), "file".to_string()]).unwrap();
    assert!(
        dd_pat.query == "-e=alpha"
            && dd_pat.patterns.len() == 1
            && dd_pat.patterns[0] == "-e=alpha"
    );
    assert!(dd_pat.roots.len() == 1 && root_is(&dd_pat, 0, "file"));
    let dd_path =
        argv_opts(&["pat".to_string(), "--".to_string(), "-e=alpha".to_string()]).unwrap();
    assert!(dd_path.query == "pat" && dd_path.roots.len() == 1 && root_is(&dd_path, 0, "-e=alpha"));
    // A flag's separate value is data: `-e -e=alpha` is the pattern, `-g -e=alpha` and
    // `--glob -e=alpha` are globs, and none of them splits the `=`.
    let sep_pat =
        argv_opts(&["-e".to_string(), "-e=alpha".to_string(), "file".to_string()]).unwrap();
    assert!(sep_pat.patterns.len() == 1 && sep_pat.patterns[0] == "-e=alpha");
    assert!(sep_pat.roots.len() == 1 && root_is(&sep_pat, 0, "file"));
    let sep_glob = argv_opts(&[
        "-g".to_string(),
        "-e=alpha".to_string(),
        "pat".to_string(),
        "file".to_string(),
    ])
    .unwrap();
    assert!(sep_glob.globs.len() == 1 && sep_glob.globs[0].pattern == b"-e=alpha");
    assert!(sep_glob.query == "pat" && sep_glob.roots.len() == 1 && root_is(&sep_glob, 0, "file"));
    let long_glob = argv_opts(&[
        "--glob".to_string(),
        "-e=alpha".to_string(),
        "pat".to_string(),
        "file".to_string(),
    ])
    .unwrap();
    assert!(long_glob.globs.len() == 1 && long_glob.globs[0].pattern == b"-e=alpha");
    assert_eq!(long_glob.query, "pat");
    // A clustered short flag ending in a value-taking flag still splits after that flag.
    let cluster = argv_opts(&["-ie=alpha".to_string(), "file".to_string()]).unwrap();
    assert!(cluster.ignore_case && cluster.patterns.len() == 1 && cluster.patterns[0] == "alpha");
    assert!(cluster.roots.len() == 1 && root_is(&cluster, 0, "file"));
}

#[test]
fn invalid_utf_8_argv_in_e_positional_patterns_and_r_fails_closed_instead_of_lossy_u_fffd() {
    let mut e_bad: Vec<Vec<u8>> = Vec::new();
    e_bad.push(raw_str("-e"));
    e_bad.push(raw_token("", 0xFF));
    assert!(argv_utf8_msg(&e_bad).contains("pattern given is not valid UTF-8"));
    let mut pos_bad: Vec<Vec<u8>> = Vec::new();
    pos_bad.push(raw_token("", 0xFE));
    assert!(argv_utf8_msg(&pos_bad).contains("pattern given is not valid UTF-8"));
    let mut r_bad: Vec<Vec<u8>> = Vec::new();
    r_bad.push(raw_str("-r"));
    r_bad.push(raw_token("", 0xFD));
    assert!(argv_utf8_msg(&r_bad).contains("replacement value is not valid UTF-8"));
    let mut eq_bad: Vec<Vec<u8>> = Vec::new();
    eq_bad.push(raw_token("-e=", 0xFF));
    assert!(argv_utf8_msg(&eq_bad).contains("pattern given is not valid UTF-8"));
    let mut lr_bad: Vec<Vec<u8>> = Vec::new();
    lr_bad.push(raw_token("--regexp=", 0xFE));
    assert!(argv_utf8_msg(&lr_bad).contains("pattern given is not valid UTF-8"));
    let mut lrep_bad: Vec<Vec<u8>> = Vec::new();
    lrep_bad.push(raw_token("--replace=", 0xFD));
    assert!(argv_utf8_msg(&lrep_bad).contains("replacement value is not valid UTF-8"));
    // A positional after -- is still the pattern when no -e/-f was given.
    let mut dd_bad: Vec<Vec<u8>> = Vec::new();
    dd_bad.push(raw_str("--"));
    dd_bad.push(raw_token("", 0xFF));
    assert!(argv_utf8_msg(&dd_bad).contains("pattern given is not valid UTF-8"));
    // Paths, globs, and -f file names stay arbitrary bytes, and valid argv still passes.
    let mut path_bad: Vec<Vec<u8>> = Vec::new();
    path_bad.push(raw_str("-e"));
    path_bad.push(raw_str("x"));
    path_bad.push(raw_token("dir", 0xFF));
    assert_eq!(argv_utf8_msg(&path_bad), "<ok>");
    let mut f_bad: Vec<Vec<u8>> = Vec::new();
    f_bad.push(raw_str("-f"));
    f_bad.push(raw_token("pat", 0xFF));
    assert_eq!(argv_utf8_msg(&f_bad), "<ok>");
    let mut files_bad: Vec<Vec<u8>> = Vec::new();
    files_bad.push(raw_str("--files"));
    files_bad.push(raw_token("dir", 0xFE));
    assert_eq!(argv_utf8_msg(&files_bad), "<ok>");
    // Offsets come from raw bytes, never from a lossy `str`: a token like `-` + 0xFF + `e=` is not
    // a flag, so it is an ill-formed positional pattern, and no offset may run off the slice end.
    let mut lead_bad: Vec<Vec<u8>> = Vec::new();
    let mut t_eq = raw_str("-");
    t_eq.push(0xFF);
    t_eq.extend_from_slice("e=".as_bytes());
    lead_bad.push(t_eq);
    assert!(argv_utf8_msg(&lead_bad).contains("pattern given is not valid UTF-8"));
    let mut lead_fe: Vec<Vec<u8>> = Vec::new();
    let mut t_fe = raw_str("-");
    t_fe.push(0xFF);
    t_fe.extend_from_slice("e".as_bytes());
    t_fe.push(0xFE);
    lead_fe.push(t_fe);
    assert!(argv_utf8_msg(&lead_fe).contains("pattern given is not valid UTF-8"));
    // `-e` as the value of `-g` is not a pattern flag: the ill-formed positional is still a pattern.
    let mut g_then_e: Vec<Vec<u8>> = Vec::new();
    g_then_e.push(raw_str("-g"));
    g_then_e.push(raw_str("-e"));
    g_then_e.push(raw_token("", 0xFF));
    assert!(argv_utf8_msg(&g_then_e).contains("pattern given is not valid UTF-8"));
    // `--files` as the value of `--glob` does not turn positionals into paths either.
    let mut glob_then_files: Vec<Vec<u8>> = Vec::new();
    glob_then_files.push(raw_str("--glob"));
    glob_then_files.push(raw_str("--files"));
    glob_then_files.push(raw_token("", 0xFF));
    assert!(argv_utf8_msg(&glob_then_files).contains("pattern given is not valid UTF-8"));
    // A glob value stays arbitrary bytes, and a valid positional still passes after it.
    let mut glob_bad_value: Vec<Vec<u8>> = Vec::new();
    glob_bad_value.push(raw_str("-g"));
    glob_bad_value.push(raw_token("", 0xFF));
    glob_bad_value.push(raw_str("pat"));
    assert_eq!(argv_utf8_msg(&glob_bad_value), "<ok>");
}

pub fn cli_run_slice(
    args: &[String],
    input: &str,
    path: &str,
    single_file: bool,
) -> Result<(FileHit, String), Failure> {
    let mut opts = argv_opts(args)?;
    apply_output_defaults(
        &mut opts,
        OutputEnv {
            stdout_tty: false,
            single_file,
            sole_stdin: false,
        },
    );
    let e = Engine::new(&opts)?;
    let color = matches!(opts.color, sys::ColorMode::Always);
    let shape = file_shape(&opts);
    let mut ctx = Ctx::new(opts.before, opts.after);
    if matches!(shape, Shape::Context) {
        ctx.begin_file();
    }
    let paint = make_paint(path.as_bytes(), &opts, color, shape);
    let mut sink = Vec::new();
    let data = input.as_bytes().to_vec();
    let hit = search_slice(
        path.as_bytes(),
        &opts,
        &e,
        color,
        &data[..],
        BinaryCheck::Needed,
        &mut sink,
        &mut ctx,
        &paint,
        shape,
    )?;
    Ok((hit, from_utf8_lossy(&sink[..])))
}

/// Runs `-l`-style directory search over `root` through the live parallel walker, returning
/// `(matched, stdout)` so hidden/ignore parity can be asserted end to end.
pub fn cli_dir_list(root: &str, args: &[String]) -> Result<(bool, String), Failure> {
    let mut opts = argv_opts(args)?;
    apply_output_defaults(
        &mut opts,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
    let mut totals = Totals::default();
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(0, 0);
    let res = par_search_dir(
        root.as_bytes(),
        RootPrefix::Keep,
        None,
        &[],
        &opts,
        &Engine::new(&opts)?,
        false,
        2,
        SinkMode::Buffer,
        &mut totals,
        &mut sink,
        &mut ctx,
    )?;
    Ok((res.matched, from_utf8_lossy(&sink[..])))
}

#[test]
fn top8_2_u_multiline_and_multiline_dotall_across_plain_n_o_c_count_matches_l_c_json_vimgrep_r_v() {
    // Basic multiline match across \n (without -U, \n is refused; with -U, it matches).
    let (h1, o1) = cli_run_slice(
        &[
            "-U".to_string(),
            "-n".to_string(),
            "alpha\\nbeta".to_string(),
        ],
        "alpha\nbeta\ngamma\ndelta\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert!(h1.matched && o1 == "1:alpha\n2:beta\n");
    // -U alone does NOT make `.` match `\n`; `--multiline-dotall` enables it; `--multiline-dotall` alone does NOT enable multiline.
    let (h_nodot, _) = cli_run_slice(
        &["-U".to_string(), "alpha.beta".to_string()],
        "alpha\nbeta\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert!(!h_nodot.matched);
    let (h_dot, o_dot) = cli_run_slice(
        &[
            "-U".to_string(),
            "--multiline-dotall".to_string(),
            "alpha.beta".to_string(),
        ],
        "alpha\nbeta\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert!(h_dot.matched && o_dot == "alpha\nbeta\n");
    let (h_dot_only, _) = cli_run_slice(
        &["--multiline-dotall".to_string(), "alpha.beta".to_string()],
        "alpha\nbeta\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert!(!h_dot_only.matched);
    // -o splits multiline match spans per line with line numbers.
    let (_, o_only) = cli_run_slice(
        &[
            "-U".to_string(),
            "-n".to_string(),
            "-o".to_string(),
            "bar\\nbaz".to_string(),
        ],
        "foo bar\nbaz qux\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_only, "1:bar\n2:baz\n");
    // -c vs --count-matches on multiline spans.
    let (_, o_cnt) = cli_run_slice(
        &["-U".to_string(), "-c".to_string(), "a.\\nb.".to_string()],
        "a1\nb1\na2\nb2\nc3\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_cnt, "2\n");
    let (_, o_cm) = cli_run_slice(
        &[
            "-U".to_string(),
            "--count-matches".to_string(),
            "a.\\nb.".to_string(),
        ],
        "a1\nb1\na2\nb2\nc3\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_cm, "2\n");
    let (_, o_cnt3) = cli_run_slice(
        &[
            "-U".to_string(),
            "-c".to_string(),
            "a1\\nb1\\nc1".to_string(),
        ],
        "a1\nb1\nc1\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_cnt3, "1\n");
    // -l and --files-without-match.
    let (hl_yes, ol_yes) = cli_run_slice(
        &[
            "-U".to_string(),
            "-l".to_string(),
            "alpha\\nbeta".to_string(),
        ],
        "alpha\nbeta\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert!(hl_yes.matched && ol_yes == "f.txt\n");
    let (hl_no, ol_no) = cli_run_slice(
        &[
            "-U".to_string(),
            "--files-without-match".to_string(),
            "zzz\\nyyy".to_string(),
        ],
        "alpha\nbeta\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert!(hl_no.matched && ol_no == "f.txt\n");
    // -C context lines and `--` group separator.
    let (_, o_ctx) = cli_run_slice(
        &[
            "-U".to_string(),
            "-n".to_string(),
            "-C".to_string(),
            "1".to_string(),
            "beta\\ngamma".to_string(),
        ],
        "alpha\nbeta\ngamma\ndelta\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_ctx, "1-alpha\n2:beta\n3:gamma\n4-delta\n");
    let (_, o_sep) = cli_run_slice(
        &[
            "-U".to_string(),
            "-n".to_string(),
            "-C".to_string(),
            "1".to_string(),
            "a.\\nb.".to_string(),
        ],
        "l1\na1\nb1\nl2\nl3\nl4\na2\nb2\nl5\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(
        o_sep,
        "1-l1\n2:a1\n3:b1\n4-l2\n--\n6-l4\n7:a2\n8:b2\n9-l5\n"
    );
    // --json emits one match record spanning lines with exact offsets and stats.
    let (_, o_json) = cli_run_slice(
        &[
            "-U".to_string(),
            "--json".to_string(),
            "alpha\\nbeta".to_string(),
        ],
        "alpha\nbeta\ngamma\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert!(o_json.contains("\"lines\":{\"text\":\"alpha\\nbeta\\n\"}"));
    assert!(o_json.contains("\"line_number\":1,\"absolute_offset\":0"));
    assert!(o_json.contains("\"match\":{\"text\":\"alpha\\nbeta\"},\"start\":0,\"end\":10"));
    assert!(o_json.contains("\"matched_lines\":2,\"matches\":1"));
    // --vimgrep prints first line of each submatch.
    let (_, o_vg) = cli_run_slice(
        &[
            "-U".to_string(),
            "--vimgrep".to_string(),
            "alpha\\nbeta".to_string(),
        ],
        "alpha\nbeta\ngamma\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_vg, "f.txt:1:1:alpha\n");
    // -r replacement across newlines (including capture groups).
    let (_, o_rep) = cli_run_slice(
        &[
            "-U".to_string(),
            "-n".to_string(),
            "-r".to_string(),
            "X".to_string(),
            "bar\\nbaz".to_string(),
        ],
        "foo bar\nbaz qux\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_rep, "1:foo X qux\n");
    let (_, o_cap) = cli_run_slice(
        &[
            "-U".to_string(),
            "-r".to_string(),
            "$2-$1".to_string(),
            "(alpha)\\n(beta)".to_string(),
        ],
        "alpha\nbeta\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_cap, "beta-alpha\n");
    // -v invert omits all lines covered by multiline matches.
    let (_, o_inv) = cli_run_slice(
        &[
            "-U".to_string(),
            "-v".to_string(),
            "-n".to_string(),
            "alpha\\nbeta".to_string(),
        ],
        "alpha\nbeta\ngamma\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_inv, "3:gamma\n");
    // -F literal with embedded newline under -U.
    let (_, o_fix) = cli_run_slice(
        &[
            "-U".to_string(),
            "-F".to_string(),
            "alpha\nbeta".to_string(),
        ],
        "alpha\nbeta\ngamma\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_fix, "alpha\nbeta\n");
}

#[test]
fn multiline_output_keeps_shown_and_json_paths_across_match_context_replace_and_json() {
    let input = "head\nfoo\nbar\ntail\n".to_string();
    let pat = "foo\\nbar".to_string();
    let (_, o_m1) = cli_run_slice(
        &[
            "-U".to_string(),
            "-H".to_string(),
            "-n".to_string(),
            pat.clone(),
        ],
        &input,
        "dir/f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_m1, "dir/f.txt:2:foo\ndir/f.txt:3:bar\n");
    let (_, o_m2) = cli_run_slice(
        &["-U".to_string(), "-n".to_string(), pat.clone()],
        &input,
        "dir/f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_m2, "2:foo\n3:bar\n");
    let (_, o_m3) = cli_run_slice(
        &[
            "-U".to_string(),
            "-H".to_string(),
            "-n".to_string(),
            "--path-separator".to_string(),
            "|".to_string(),
            pat.clone(),
        ],
        &input,
        "dir/f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_m3, "dir|f.txt:2:foo\ndir|f.txt:3:bar\n");
    let (_, o_c1) = cli_run_slice(
        &[
            "-U".to_string(),
            "-H".to_string(),
            "-n".to_string(),
            "-C".to_string(),
            "1".to_string(),
            pat.clone(),
        ],
        &input,
        "dir/f.txt",
        true,
    )
    .unwrap();
    assert_eq!(
        o_c1,
        "dir/f.txt-1-head\ndir/f.txt:2:foo\ndir/f.txt:3:bar\ndir/f.txt-4-tail\n"
    );
    let (_, o_c2) = cli_run_slice(
        &[
            "-U".to_string(),
            "-n".to_string(),
            "-C".to_string(),
            "1".to_string(),
            pat.clone(),
        ],
        &input,
        "dir/f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_c2, "1-head\n2:foo\n3:bar\n4-tail\n");
    let (_, o_c3) = cli_run_slice(
        &[
            "-U".to_string(),
            "-H".to_string(),
            "-n".to_string(),
            "-C".to_string(),
            "1".to_string(),
            "--path-separator".to_string(),
            "|".to_string(),
            pat.clone(),
        ],
        &input,
        "dir/f.txt",
        true,
    )
    .unwrap();
    assert_eq!(
        o_c3,
        "dir|f.txt-1-head\ndir|f.txt:2:foo\ndir|f.txt:3:bar\ndir|f.txt-4-tail\n"
    );
    let (_, o_r1) = cli_run_slice(
        &[
            "-U".to_string(),
            "-H".to_string(),
            "-n".to_string(),
            "-r".to_string(),
            "X".to_string(),
            pat.clone(),
        ],
        &input,
        "dir/f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_r1, "dir/f.txt:2:X\n");
    let (_, o_r2) = cli_run_slice(
        &[
            "-U".to_string(),
            "-n".to_string(),
            "-r".to_string(),
            "X".to_string(),
            pat.clone(),
        ],
        &input,
        "dir/f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_r2, "2:X\n");
    let (_, o_r3) = cli_run_slice(
        &[
            "-U".to_string(),
            "-H".to_string(),
            "-n".to_string(),
            "-r".to_string(),
            "X".to_string(),
            "--path-separator".to_string(),
            "|".to_string(),
            pat.clone(),
        ],
        &input,
        "dir/f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_r3, "dir|f.txt:2:X\n");
    let (_, o_j1) = cli_run_slice(
        &["-U".to_string(), "--json".to_string(), pat.clone()],
        &input,
        "dir/f.txt",
        true,
    )
    .unwrap();
    assert!(o_j1.contains("\"path\":{\"text\":\"dir/f.txt\"}"));
    let (_, o_j2) = cli_run_slice(
        &[
            "-U".to_string(),
            "-H".to_string(),
            "--json".to_string(),
            "--path-separator".to_string(),
            "|".to_string(),
            pat.clone(),
        ],
        &input,
        "dir/f.txt",
        true,
    )
    .unwrap();
    assert!(o_j2.contains("\"path\":{\"text\":\"dir/f.txt\"}") && !o_j2.contains("dir|f.txt"));
    let (_, o_j3) = cli_run_slice(
        &[
            "-U".to_string(),
            "--json".to_string(),
            "-C".to_string(),
            "1".to_string(),
            "--path-separator".to_string(),
            "|".to_string(),
            pat.clone(),
        ],
        &input,
        "dir/f.txt",
        true,
    )
    .unwrap();
    let ctx_prefix =
        "{\"type\":\"context\",\"data\":{\"path\":{\"text\":\"dir/f.txt\"}".to_string();
    assert!(o_j3.contains(&ctx_prefix) && !o_j3.contains("dir|f.txt"));
    let mut ctx_seen: usize = 0;
    for line in &text::split(&o_j3, "\n") {
        if line.contains("\"type\":\"context\"") {
            assert!(line.starts_with(&ctx_prefix));
            assert!(line.contains("\"path\":{\"text\":\"dir/f.txt\"}"));
            ctx_seen += 1;
        }
    }
    assert_eq!(ctx_seen, 2);
}

#[test]
fn top8_3_4_p_pcre2_auto_hybrid_regex_engine_and_no_config() {
    // -P routes PCRE-only constructs through Engine.Pcre, while non-PCRE stays on fast SIMD/DFA!
    let e_pcre =
        Engine::new(&argv_opts(&["-P".to_string(), "foo(?=\\d+)".to_string()]).unwrap()).unwrap();
    assert!(matches!(e_pcre, Engine::Pcre { .. }));
    let e_fast_lit =
        Engine::new(&argv_opts(&["-P".to_string(), "hello".to_string()]).unwrap()).unwrap();
    assert!(matches!(e_fast_lit, Engine::Literal { .. }));
    let e_fast_dfa =
        Engine::new(&argv_opts(&["-P".to_string(), "[a-z]+[0-9]+".to_string()]).unwrap()).unwrap();
    assert!(matches!(e_fast_dfa, Engine::Regex { .. }));
    // Lookahead, negative lookahead, lookbehind, negative lookbehind, backreferences.
    let (_, o_la) = cli_run_slice(
        &[
            "-P".to_string(),
            "-o".to_string(),
            "foo(?=\\d+)".to_string(),
        ],
        "foo123 fooabc\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_la, "foo\n");
    let (_, o_nla) = cli_run_slice(
        &[
            "-P".to_string(),
            "-o".to_string(),
            "foo(?!\\d+)".to_string(),
        ],
        "foo123 fooabc\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_nla, "foo\n");
    let (_, o_lb) = cli_run_slice(
        &[
            "-P".to_string(),
            "-o".to_string(),
            "(?<=foo)\\d+".to_string(),
        ],
        "foo123 bar456\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_lb, "123\n");
    let (_, o_nlb) = cli_run_slice(
        &[
            "-P".to_string(),
            "-o".to_string(),
            "(?<!foo)\\d+".to_string(),
        ],
        "foo123 bar456\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_nlb, "23\n456\n");
    let (_, o_br) = cli_run_slice(
        &["-P".to_string(), "-o".to_string(), "(\\w+) \\1".to_string()],
        "hello hello world world!\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_br, "hello hello\nworld world\n");
    // -P with -i, -S smart-case, -r captures, -w, and -U multiline!
    let (_, o_ci) = cli_run_slice(
        &[
            "-P".to_string(),
            "-i".to_string(),
            "-o".to_string(),
            "(\\w+) \\1".to_string(),
        ],
        "Hello hello\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_ci, "Hello hello\n");
    let (_, o_sc) = cli_run_slice(
        &[
            "-P".to_string(),
            "-S".to_string(),
            "-o".to_string(),
            "foo(?=\\d+)".to_string(),
        ],
        "FOO123\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_sc, "FOO\n");
    let (_, o_rep) = cli_run_slice(
        &[
            "-P".to_string(),
            "-r".to_string(),
            "$1=$2".to_string(),
            "([a-z]+)(\\d+)(?=\\s|$)".to_string(),
        ],
        "foo123 bar456\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_rep, "foo=123 bar=456\n");
    let (_, o_mu) = cli_run_slice(
        &[
            "-P".to_string(),
            "-U".to_string(),
            "-n".to_string(),
            "foo(?=\\nbar)".to_string(),
        ],
        "foo\nbar\nbaz\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_mu, "1:foo\n");
    let (_, o_mui) = cli_run_slice(
        &[
            "-P".to_string(),
            "-i".to_string(),
            "-U".to_string(),
            "-n".to_string(),
            "foo(?=\\nbar)".to_string(),
        ],
        "FOO\nbar\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_mui, "1:FOO\n");
    // --no-config, --auto-hybrid-regex, --engine auto|default|pcre2, invalid --engine -> Usage.
    let (h_nc, o_nc) = cli_run_slice(
        &[
            "--no-config".to_string(),
            "--auto-hybrid-regex".to_string(),
            "-o".to_string(),
            "foo(?=\\d+)".to_string(),
        ],
        "foo123\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert!(h_nc.matched && o_nc == "foo\n");
    let (h_ea, o_ea) = cli_run_slice(
        &[
            "--engine".to_string(),
            "auto".to_string(),
            "-o".to_string(),
            "(?<=foo)\\d+".to_string(),
        ],
        "foo99\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert!(h_ea.matched && o_ea == "99\n");
    let bad_eng = match (|| -> Result<bool, Fault> {
        let _ = argv_opts(&[
            "--engine".to_string(),
            "bogus".to_string(),
            "foo".to_string(),
        ])?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Fault::Usage { .. }) => true,
        Err(Fault::Help | Fault::Version | Fault::TypeList) => false,
    };
    assert!(bad_eng);
}

#[test]
fn top8_6_include_zero_under_c_and_count_matches_across_single_multi_file_and_multiline() {
    // Single file with 0 matches emits "0\n" and matched == false (exit 1).
    let (h0, o0) = cli_run_slice(
        &[
            "-c".to_string(),
            "--include-zero".to_string(),
            "zzzz".to_string(),
        ],
        "hello\nworld\n",
        "a.txt",
        true,
    )
    .unwrap();
    assert!(!h0.matched && o0 == "0\n");
    // Multi-file with 0 matches emits "a.txt:0\n" and matched == false.
    let (h0m, o0m) = cli_run_slice(
        &[
            "-c".to_string(),
            "--include-zero".to_string(),
            "zzzz".to_string(),
        ],
        "hello\n",
        "a.txt",
        false,
    )
    .unwrap();
    assert!(!h0m.matched && o0m == "a.txt:0\n");
    // --count-matches with --include-zero emits "a.txt:0\n" on miss and "a.txt:2\n" on hit.
    let (hcm0, ocm0) = cli_run_slice(
        &[
            "--count-matches".to_string(),
            "--include-zero".to_string(),
            "zzzz".to_string(),
        ],
        "hello\n",
        "a.txt",
        false,
    )
    .unwrap();
    assert!(!hcm0.matched && ocm0 == "a.txt:0\n");
    let (hcm2, ocm2) = cli_run_slice(
        &[
            "--count-matches".to_string(),
            "--include-zero".to_string(),
            "hi".to_string(),
        ],
        "hi hi\n",
        "a.txt",
        false,
    )
    .unwrap();
    assert!(hcm2.matched && ocm2 == "a.txt:2\n");
    // Multiline -U -c --include-zero.
    let (hu0, ou0) = cli_run_slice(
        &[
            "-U".to_string(),
            "-c".to_string(),
            "--include-zero".to_string(),
            "foo\\nbar".to_string(),
        ],
        "hello\nworld\n",
        "a.txt",
        false,
    )
    .unwrap();
    assert!(!hu0.matched && ou0 == "a.txt:0\n");
    // Walked directory: emits path:0 for text misses, skips binary files.
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_top8_iz").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::write(&path::join(&root, "a.txt"), "hello\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&root, "b.txt"), "world\n".as_bytes()).unwrap();
        let bin: Vec<u8> = vec![97, 0, 98, 10];
        sys::Fs::write(&path::join(&root, "bin.dat"), &bin).unwrap();
        let mut opts = argv_opts(&[
            "-c".to_string(),
            "--include-zero".to_string(),
            "hello".to_string(),
            root.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut opts,
            OutputEnv {
                stdout_tty: false,
                single_file: false,
                sole_stdin: false,
            },
        );
        let mut tot = Totals::default();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let res = par_search_dir(
            root.as_bytes(),
            RootPrefix::Keep,
            None,
            &[],
            &opts,
            &Engine::new(&opts).unwrap(),
            false,
            1,
            SinkMode::Buffer,
            &mut tot,
            &mut sink,
            &mut ctx,
        )
        .unwrap();
        let out = from_utf8_lossy(&sink[..]);
        assert!(res.matched);
        assert!(out.contains("a.txt:1\n") && out.contains("b.txt:0\n") && !out.contains("bin.dat"));
    };
}

#[test]
fn top8_7_max_columns_preview_exact_ripgrep_suffix_color_clipping_utf_8_boundaries_r_c_o_vimgrep_crlf()
 {
    let long_line = "0123456789abcdefghijKLMNOabcPQabcVWXYZ\n".to_string();
    // Plain (no submatches collected): [... omitted end of long line]
    let (_, o_plain) = cli_run_slice(
        &[
            "--max-columns".to_string(),
            "20".to_string(),
            "--max-columns-preview".to_string(),
            "abc".to_string(),
        ],
        &long_line,
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(
        o_plain,
        "0123456789abcdefghij [... omitted end of long line]\n"
    );
    // Color always: counts remaining matches after preview cut (0 / 1 / 2 -> plural/singular).
    let (_, o_c0) = cli_run_slice(
        &[
            "--max-columns".to_string(),
            "20".to_string(),
            "--max-columns-preview".to_string(),
            "--color".to_string(),
            "always".to_string(),
            "abc".to_string(),
        ],
        "0123456789abcdefghijKLMNOPQRSTUVWXYZ\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(
        o_c0,
        "0123456789\x1b[0m\x1b[1m\x1b[31mabc\x1b[0mdefghij [... 0 more matches]\n"
    );
    let (_, o_c1) = cli_run_slice(
        &[
            "--max-columns".to_string(),
            "20".to_string(),
            "--max-columns-preview".to_string(),
            "--color".to_string(),
            "always".to_string(),
            "abc".to_string(),
        ],
        "0123456789abcdefghijKLMNOabcPQRSTUVWXYZ\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(
        o_c1,
        "0123456789\x1b[0m\x1b[1m\x1b[31mabc\x1b[0mdefghij [... 1 more match]\n"
    );
    let (_, o_c2) = cli_run_slice(
        &[
            "--max-columns".to_string(),
            "20".to_string(),
            "--max-columns-preview".to_string(),
            "--color".to_string(),
            "always".to_string(),
            "abc".to_string(),
        ],
        &long_line,
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(
        o_c2,
        "0123456789\x1b[0m\x1b[1m\x1b[31mabc\x1b[0mdefghij [... 2 more matches]\n"
    );
    // Match straddling the preview boundary is clipped cleanly inside the ANSI highlight.
    let (_, o_split) = cli_run_slice(
        &[
            "--max-columns".to_string(),
            "20".to_string(),
            "--max-columns-preview".to_string(),
            "--color".to_string(),
            "always".to_string(),
            "ABC".to_string(),
        ],
        "0123456789abcdefghiABC_SPLIT_XYZ\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(
        o_split,
        "0123456789abcdefghi\x1b[0m\x1b[1m\x1b[31mA\x1b[0m [... 0 more matches]\n"
    );
    // -r replace preview and --column preview.
    let (_, o_rep) = cli_run_slice(
        &[
            "--max-columns".to_string(),
            "20".to_string(),
            "--max-columns-preview".to_string(),
            "-r".to_string(),
            "REP".to_string(),
            "abc".to_string(),
        ],
        &long_line,
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_rep, "0123456789REPdefghij [... 2 more matches]\n");
    let (_, o_col) = cli_run_slice(
        &[
            "--max-columns".to_string(),
            "20".to_string(),
            "--max-columns-preview".to_string(),
            "--column".to_string(),
            "abc".to_string(),
        ],
        &long_line,
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_col, "1:11:0123456789abcdefghij [... 2 more matches]\n");
    // UTF-8 char boundary (2-byte é and 3-byte €): never splits a multibyte sequence.
    let (_, o_u2) = cli_run_slice(
        &[
            "--max-columns".to_string(),
            "17".to_string(),
            "--max-columns-preview".to_string(),
            "abc".to_string(),
        ],
        "0123456789abcdefééééé\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_u2, "0123456789abcdefé [... omitted end of long line]\n");
    let (_, o_u3) = cli_run_slice(
        &[
            "--max-columns".to_string(),
            "18".to_string(),
            "--max-columns-preview".to_string(),
            "abc".to_string(),
        ],
        "0123456789abcdef€€€\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_u3, "0123456789abcdef€€ [... omitted end of long line]\n");
    // Context line preview, -o preview, --vimgrep preview, and --crlf terminator.
    let (_, o_ctx) = cli_run_slice(
        &[
            "--max-columns".to_string(),
            "20".to_string(),
            "--max-columns-preview".to_string(),
            "-C".to_string(),
            "1".to_string(),
            "line2".to_string(),
        ],
        "0123456789abcdefghijKLMNOPQRSTUVWXYZ\nline2_short\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(
        o_ctx,
        "0123456789abcdefghij [... omitted end of long line]\nline2_short\n"
    );
    let (_, o_only) = cli_run_slice(
        &[
            "--max-columns".to_string(),
            "20".to_string(),
            "--max-columns-preview".to_string(),
            "-o".to_string(),
            "0123456789abcdefghijKLMNO".to_string(),
        ],
        "0123456789abcdefghijKLMNOPQRSTUVWXYZ\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_only, "0123456789abcdefghij [... 0 more matches]\n");
    let (_, o_crlf) = cli_run_slice(
        &[
            "--crlf".to_string(),
            "--max-columns".to_string(),
            "20".to_string(),
            "--max-columns-preview".to_string(),
            "abc".to_string(),
        ],
        "0123456789abcdefghijKLMNOPQRSTUVWXYZ\r\n",
        "f.txt",
        true,
    )
    .unwrap();
    assert_eq!(
        o_crlf,
        "0123456789abcdefghij [... omitted end of long line]\r\n"
    );
}

#[test]
fn top8_8_p_pretty_shorthand_flag_overrides_and_help_documentation() {
    let mut o_p = argv_opts(&[
        "-p".to_string(),
        "hello".to_string(),
        "a.txt".to_string(),
        "b.txt".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut o_p,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
    assert!(matches!(o_p.color, sys::ColorMode::Always) && o_p.heading && o_p.line_number);
    let mut o_long = argv_opts(&[
        "--pretty".to_string(),
        "hello".to_string(),
        "a.txt".to_string(),
        "b.txt".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut o_long,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
    assert!(matches!(o_long.color, sys::ColorMode::Always) && o_long.heading && o_long.line_number);
    // Later explicit flags override -p / --pretty.
    let mut o_nh = argv_opts(&[
        "-p".to_string(),
        "--no-heading".to_string(),
        "--color".to_string(),
        "never".to_string(),
        "-N".to_string(),
        "hello".to_string(),
        "a.txt".to_string(),
        "b.txt".to_string(),
    ])
    .unwrap();
    apply_output_defaults(
        &mut o_nh,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
    assert!(matches!(o_nh.color, sys::ColorMode::Never) && !o_nh.heading && !o_nh.line_number);
    // End-to-end rendered output under -p (heading + color + line-number).
    let (_, rendered) = cli_run_slice(
        &["-p".to_string(), "hello".to_string()],
        "hello\n",
        "a.txt",
        false,
    )
    .unwrap();
    assert_eq!(
        rendered,
        "\x1b[0m\x1b[35ma.txt\x1b[0m\n\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m\x1b[1m\x1b[31mhello\x1b[0m\n"
    );
    // --help documents all 8 new flags.
    assert!(HELP_TEXT.contains("--type-add"));
    assert!(HELP_TEXT.contains("--multiline"));
    assert!(HELP_TEXT.contains("--multiline-dotall"));
    assert!(HELP_TEXT.contains("--pcre2"));
    assert!(HELP_TEXT.contains("--no-config"));
    assert!(HELP_TEXT.contains("--encoding"));
    assert!(HELP_TEXT.contains("--include-zero"));
    assert!(HELP_TEXT.contains("--max-columns-preview"));
    assert!(HELP_TEXT.contains("--pretty"));
}

#[test]
fn pass2_fixes_p0_p1_p2_audit_12_u_blocks_crlf_bin_col_p_named_syntax_t_all_include_x_p_stats_e_s()
{
    // P0: adjacent non-overlapping `-U` blocks never coalesce (`-m 1`, `-m 2`, `--json`).
    let adj = "a1\nb1\na2\nb2\na3\nb3\nc4\n".to_string();
    let (_, o_m1) = cli_run_slice(
        &[
            "-U".to_string(),
            "-m".to_string(),
            "1".to_string(),
            "a[0-9]\\nb[0-9]".to_string(),
        ],
        &adj,
        "ml_adj.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_m1, "a1\nb1\n");
    let (_, o_m2) = cli_run_slice(
        &[
            "-U".to_string(),
            "-m".to_string(),
            "2".to_string(),
            "a[0-9]\\nb[0-9]".to_string(),
        ],
        &adj,
        "ml_adj.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_m2, "a1\nb1\na2\nb2\n");
    let (_, o_jadj) = cli_run_slice(
        &[
            "-U".to_string(),
            "--json".to_string(),
            "a[0-9]\\nb[0-9]".to_string(),
        ],
        &adj,
        "ml_adj.txt",
        true,
    )
    .unwrap();
    assert!(o_jadj.contains("\"line_number\":1"));
    assert!(o_jadj.contains("\"line_number\":3"));
    assert!(o_jadj.contains("\"line_number\":5"));
    // P1-1: `-U --crlf` matches `$` before `\r\n`, excludes `\r` from `.`, and works with `-P` and `-x`.
    let crlf_ml = "foo\r\nbar\r\nbaz\rqux\r\n".to_string();
    let (_, o_c1) = cli_run_slice(
        &["-U".to_string(), "--crlf".to_string(), "^foo$".to_string()],
        &crlf_ml,
        "c.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_c1, "foo\r\n");
    let (_, o_c2) = cli_run_slice(
        &[
            "-U".to_string(),
            "--crlf".to_string(),
            "^foo$\\r?\\n^bar$".to_string(),
        ],
        &crlf_ml,
        "c.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_c2, "foo\r\nbar\r\n");
    let (h_cdot, _) = cli_run_slice(
        &["-U".to_string(), "--crlf".to_string(), "foo.".to_string()],
        &crlf_ml,
        "c.txt",
        true,
    )
    .unwrap();
    assert!(!h_cdot.matched);
    let (_, o_cp) = cli_run_slice(
        &[
            "-U".to_string(),
            "--crlf".to_string(),
            "-P".to_string(),
            "^foo$".to_string(),
        ],
        &crlf_ml,
        "c.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_cp, "foo\r\n");
    let (_, o_cx) = cli_run_slice(
        &[
            "-U".to_string(),
            "--crlf".to_string(),
            "-x".to_string(),
            "foo".to_string(),
        ],
        &crlf_ml,
        "c.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_cx, "foo\r\n");
    // P1-2: `-P` named capture groups wired into `--replace` (`${tag}`, `$k`, `\K` + `$1`).
    let pcre_in = "<b>hi</b> <i>yo</i>\nhello hello\nabcdef\n".to_string();
    let (_, o_tag) = cli_run_slice(
        &[
            "-P".to_string(),
            "-o".to_string(),
            "-r".to_string(),
            "${tag}".to_string(),
            "<(?<tag>[a-z]+)>.*?</\\k<tag>>".to_string(),
        ],
        &pcre_in,
        "p.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_tag, "b\ni\n");
    let (_, o_k) = cli_run_slice(
        &[
            "-P".to_string(),
            "-o".to_string(),
            "-r".to_string(),
            "$k".to_string(),
            "(?P<k>\\w+) \\k<k>".to_string(),
        ],
        &pcre_in,
        "p.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_k, "hello\n");
    let (_, o_kr) = cli_run_slice(
        &[
            "-P".to_string(),
            "-o".to_string(),
            "-r".to_string(),
            "$1".to_string(),
            "(abc)\\K(def)".to_string(),
        ],
        &pcre_in,
        "p.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_kr, "abc\n");
    // P2-2: `-x` does not strip `^` when followed by a quantifier (`?`/`+`/`*`/`{`).
    let basic = "alpha 10\nbeta 20\n".to_string();
    let (_, o_xq) = cli_run_slice(
        &["-x".to_string(), "^?alpha 10".to_string()],
        &basic,
        "b.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_xq, "alpha 10\n");
    let (_, o_xp) = cli_run_slice(
        &["-x".to_string(), "^+alpha 10".to_string()],
        &basic,
        "b.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_xp, "alpha 10\n");
    let (_, o_xs) = cli_run_slice(
        &["-x".to_string(), "^*alpha 10".to_string()],
        &basic,
        "b.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_xs, "alpha 10\n");
    let (_, o_xb) = cli_run_slice(
        &["-x".to_string(), "^{0,1}alpha 10".to_string()],
        &basic,
        "b.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_xb, "alpha 10\n");
    // P2-3: `-p --stats` counts visible uncolored bytes only (excluding ANSI SGR escape sequences).
    let (h_ps, _) = cli_run_slice(
        &["-p".to_string(), "--stats".to_string(), "hit".to_string()],
        "hit one\nmiss\nhit two\n",
        "h.txt",
        true,
    )
    .unwrap();
    assert_eq!(h_ps.bytes_printed, 20);
    let (h_ph, _) = cli_run_slice(
        &[
            "--color".to_string(),
            "always".to_string(),
            "--stats".to_string(),
            "-H".to_string(),
            "--heading".to_string(),
            "-n".to_string(),
            "hit".to_string(),
        ],
        "hit one\nmiss\nhit two\n",
        "h.txt",
        false,
    )
    .unwrap();
    assert_eq!(h_ph.bytes_printed, 26);
    let (h_pm, _) = cli_run_slice(
        &[
            "-p".to_string(),
            "--stats".to_string(),
            "-U".to_string(),
            "hit one\\nmiss".to_string(),
        ],
        "hit one\nmiss\nhit two\n",
        "h.txt",
        true,
    )
    .unwrap();
    assert_eq!(h_pm.bytes_printed, 17);
    // P2-5: `-P` `(?P=name)`, `\k'name'`, `(?>...)`, and `\K`.
    let (_, o_py) = cli_run_slice(
        &["-P".to_string(), "(?P<w>\\w+) (?P=w)".to_string()],
        "foo foo\nbar baz\n",
        "p2.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_py, "foo foo\n");
    let (_, o_sq) = cli_run_slice(
        &["-P".to_string(), "(?<w>\\w+) \\k'w'".to_string()],
        "foo foo\nbar baz\n",
        "p2.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_sq, "foo foo\n");
    let (h_at, _) = cli_run_slice(
        &["-P".to_string(), "(?>a+)ab".to_string()],
        "aaab\n",
        "p2.txt",
        true,
    )
    .unwrap();
    assert!(!h_at.matched);
    let (_, o_kk) = cli_run_slice(
        &[
            "-P".to_string(),
            "-o".to_string(),
            "-b".to_string(),
            "abc\\Kdef".to_string(),
        ],
        "abcdef\n",
        "p2.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_kk, "3:def\n");
    // P2-6: `-U` continuation lines repeat match start offset (`-o -b`) and start column (`--column`).
    let ml_c = "123456alpha\nline2 beta\n".to_string();
    let (_, o_obc) = cli_run_slice(
        &[
            "-U".to_string(),
            "-o".to_string(),
            "-n".to_string(),
            "-b".to_string(),
            "--column".to_string(),
            "alpha\\nline2 beta".to_string(),
        ],
        &ml_c,
        "mc.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_obc, "1:7:6:alpha\n2:7:6:line2 beta\n");
    let (_, o_nc) = cli_run_slice(
        &[
            "-U".to_string(),
            "-n".to_string(),
            "--column".to_string(),
            "alpha\\nline2 beta".to_string(),
        ],
        &ml_c,
        "mc.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_nc, "1:7:123456alpha\n2:7:line2 beta\n");
    let (_, o_nb) = cli_run_slice(
        &[
            "-U".to_string(),
            "-n".to_string(),
            "-b".to_string(),
            "alpha\\nline2 beta".to_string(),
        ],
        &ml_c,
        "mc.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_nb, "1:0:123456alpha\n2:12:line2 beta\n");
    // A12-P1-3: `[0-9](?!\s)` matches digits right before `\n` (not skipped by whole_buf_ok).
    let (_, o_eol) = cli_run_slice(
        &["[0-9](?!\\s)".to_string()],
        "x1\ny2 \nz3\n",
        "eol.txt",
        true,
    )
    .unwrap();
    assert_eq!(o_eol, "x1\nz3\n");
    // A12-P2-3: `pkg/regex`'s PCRE break scan handles nested brackets and `(?x)` comments.
    assert!(heme_regex::pcre_literal_nl_at("[[a-z]--[x]]").is_none());
    // PCRE2 closes `[^a[b]` at the first `]`, leaving `\n` at byte 6 outside the class.
    assert!(matches!(
        heme_regex::pcre_literal_nl_at("[^a[b]\n]"),
        Some(6)
    ));
    assert!(heme_regex::pcre_literal_nl_at("[^a[b\n]").is_none());
    assert!(heme_regex::pcre_literal_nl_at("(?x) foo # comment\n bar").is_none());
    // File-backed tests: P1-3 (`-U --json` binary), P2-1 (`include:html,css` & `-t all`), P2-4 (`-E` edge cases).
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_pass2").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // P1-3: `-U --json` on explicit binary file preserves real line numbers, binary_offset, and bytes_searched.
        let p_bin = path::join(&root, "ml_bin.bin");
        let mut bin_bytes = "pre1\npre2\nfoo\nbar\n".as_bytes().to_vec();
        bin_bytes.push(0);
        for b in "after_nul\nfoo\nbar\n".as_bytes() {
            bin_bytes.push(*b);
        }
        sys::Fs::write(&p_bin, &bin_bytes).unwrap();
        let mut o_bj = argv_opts(&[
            "-U".to_string(),
            "--json".to_string(),
            "foo\\nbar".to_string(),
            p_bin.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut o_bj,
            OutputEnv {
                stdout_tty: false,
                single_file: true,
                sole_stdin: false,
            },
        );
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        let h_bj = search_file(
            p_bin.as_bytes(),
            &o_bj,
            &Engine::new(&o_bj).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        let js_out = from_utf8_lossy(&sink[..]);
        assert!(h_bj.matched && h_bj.searched == 18);
        assert!(js_out.contains("\"line_number\":3"));
        assert!(js_out.contains("\"line_number\":6"));
        assert!(js_out.contains("\"binary_offset\":18"));
        assert!(js_out.contains("\"bytes_searched\":18"));
        // P2-1: `--type-add web2:include:html,css` and `-t all` / `-T all`.
        let tdir = path::join(&root, "tdir");
        sys::Fs::create_dir(&tdir).unwrap();
        sys::Fs::write(&path::join(&tdir, "a.html"), "needle\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&tdir, "b.css"), "needle\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&tdir, "c.rs"), "needle\n".as_bytes()).unwrap();
        sys::Fs::write(&path::join(&tdir, "d.unknownext"), "needle\n".as_bytes()).unwrap();
        let o_web2 = argv_opts(&[
            "--type-add".to_string(),
            "web2:include:html,css".to_string(),
            "-t".to_string(),
            "web2".to_string(),
            "needle".to_string(),
            tdir.clone(),
        ])
        .unwrap();
        assert!(type_filter_allows_bytes(&o_web2.types, "a.html".as_bytes()));
        assert!(type_filter_allows_bytes(&o_web2.types, "b.css".as_bytes()));
        assert!(!type_filter_allows_bytes(&o_web2.types, "c.rs".as_bytes()));
        let o_tall = argv_opts(&[
            "-t".to_string(),
            "all".to_string(),
            "--files".to_string(),
            tdir.clone(),
        ])
        .unwrap();
        assert!(type_filter_allows_bytes(&o_tall.types, "a.html".as_bytes()));
        assert!(type_filter_allows_bytes(&o_tall.types, "b.css".as_bytes()));
        assert!(type_filter_allows_bytes(&o_tall.types, "c.rs".as_bytes()));
        assert!(!type_filter_allows_bytes(
            &o_tall.types,
            "d.unknownext".as_bytes()
        ));
        let o_notall = argv_opts(&[
            "-T".to_string(),
            "all".to_string(),
            "--files".to_string(),
            tdir.clone(),
        ])
        .unwrap();
        assert!(!type_filter_allows_bytes(
            &o_notall.types,
            "a.html".as_bytes()
        ));
        assert!(type_filter_allows_bytes(
            &o_notall.types,
            "d.unknownext".as_bytes()
        ));
        // P2-4: `-E latin1` (`0x80 -> €`), `-E ascii`, `-E utf-8` invalid -> U+FFFD, UTF-16 BOM precedence.
        let p_l1 = path::join(&root, "l1.txt");
        let l1_raw: Vec<u8> = vec![0x80, 10];
        sys::Fs::write(&p_l1, &l1_raw).unwrap();
        sink.clear();
        let mut o_l1 = argv_opts(&[
            "-E".to_string(),
            "latin1".to_string(),
            "€".to_string(),
            p_l1.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut o_l1,
            OutputEnv {
                stdout_tty: false,
                single_file: true,
                sole_stdin: false,
            },
        );
        let h_l1 = search_file(
            p_l1.clone().as_bytes(),
            &o_l1,
            &Engine::new(&o_l1).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_l1.matched && from_utf8_lossy(&sink[..]) == "€\n");
        sink.clear();
        let mut o_asc = argv_opts(&[
            "-E".to_string(),
            "ascii".to_string(),
            "€".to_string(),
            p_l1.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut o_asc,
            OutputEnv {
                stdout_tty: false,
                single_file: true,
                sole_stdin: false,
            },
        );
        let h_asc = search_file(
            p_l1.as_bytes(),
            &o_asc,
            &Engine::new(&o_asc).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_asc.matched && from_utf8_lossy(&sink[..]) == "€\n");
        let p_badu8 = path::join(&root, "bad_u8.txt");
        let bad_raw: Vec<u8> = vec![111, 107, 0xFF, 0x80, 104, 105, 116, 10];
        sys::Fs::write(&p_badu8, &bad_raw).unwrap();
        sink.clear();
        let mut o_u8 = argv_opts(&[
            "-E".to_string(),
            "utf-8".to_string(),
            "hit".to_string(),
            p_badu8.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut o_u8,
            OutputEnv {
                stdout_tty: false,
                single_file: true,
                sole_stdin: false,
            },
        );
        let h_u8 = search_file(
            p_badu8.as_bytes(),
            &o_u8,
            &Engine::new(&o_u8).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_u8.matched && from_utf8_lossy(&sink[..]) == "ok��hit\n");
        // UTF-16BE BOM overrides explicit `-E utf-16le` and `-E utf-8`.
        let p_be = path::join(&root, "bom_be.txt");
        let be_raw: Vec<u8> = vec![0xFE, 0xFF, 0, 104, 0, 105, 0, 10];
        sys::Fs::write(&p_be, &be_raw).unwrap();
        sink.clear();
        let mut o_be = argv_opts(&[
            "-E".to_string(),
            "utf-16le".to_string(),
            "hi".to_string(),
            p_be.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut o_be,
            OutputEnv {
                stdout_tty: false,
                single_file: true,
                sole_stdin: false,
            },
        );
        let h_be = search_file(
            p_be.as_bytes(),
            &o_be,
            &Engine::new(&o_be).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_be.matched && from_utf8_lossy(&sink[..]) == "hi\n");
    };
}

#[test]
fn top8_9_p_simd_prefilter_soundness_across_lookbehind_i_long_s_kelvin_o_v_c_m_e_crlf() {
    let sample = "fn alpha()\nmut fn beta_new()\nfn gamma_new()\nſtruct PcreUni\nSTRUCT PcreAsc\nthe the word\nαβ αβ uni\nlet x = VeryLongCamelCaseIdent;\nfoo\n".to_string();
    // 1. Positive lookbehind + `-o` exact spans.
    let (h1, o1) = cli_run_slice(
        &[
            "-P".to_string(),
            "-o".to_string(),
            "(?<=fn )[a-z_]+(?=\\()".to_string(),
        ],
        &sample,
        "s.blood",
        true,
    )
    .unwrap();
    assert!(h1.matched && o1 == "alpha\nbeta_new\ngamma_new\n");
    // 2. Negative lookbehind skips `mut fn beta_new()` and hits `fn gamma_new()`.
    let (h2, o2) = cli_run_slice(
        &[
            "-P".to_string(),
            "(?<!mut )\\bfn [a-z_]+_new\\b".to_string(),
        ],
        &sample,
        "s.blood",
        true,
    )
    .unwrap();
    assert!(h2.matched && o2 == "fn gamma_new()\n");
    // 3. `-P -i` lookbehind matches both `ſtruct PcreUni` and `STRUCT PcreAsc`.
    let (h3, o3) = cli_run_slice(
        &[
            "-P".to_string(),
            "-i".to_string(),
            "(?<=struct )pcre[a-z]+".to_string(),
        ],
        &sample,
        "s.blood",
        true,
    )
    .unwrap();
    assert!(h3.matched && o3 == "ſtruct PcreUni\nSTRUCT PcreAsc\n");
    // 4. Backreference word-dup matches both ASCII and Unicode lines.
    let (h4, o4) = cli_run_slice(
        &["-P".to_string(), "\\b(\\w+)\\s+\\1\\b".to_string()],
        &sample,
        "s.blood",
        true,
    )
    .unwrap();
    assert!(h4.matched && o4 == "the the word\nαβ αβ uni\n");
    // 5. No-literal StartSkip + pos_masks lookahead.
    let (h5, o5) = cli_run_slice(
        &[
            "-P".to_string(),
            "(?=[A-Z][a-z]+[A-Z])[A-Za-z]{20,}".to_string(),
        ],
        &sample,
        "s.blood",
        true,
    )
    .unwrap();
    assert!(h5.matched && o5 == "let x = VeryLongCamelCaseIdent;\n");
    // 6. `-P -c`, `-P -m 1`, `-P -e ... -e ...`, and `-P -v -c`.
    let (h6, o6) = cli_run_slice(
        &[
            "-P".to_string(),
            "-c".to_string(),
            "(?<=fn )[a-z_]+".to_string(),
        ],
        &sample,
        "s.blood",
        true,
    )
    .unwrap();
    assert!(h6.matched && o6 == "3\n");
    let (h7, o7) = cli_run_slice(
        &[
            "-P".to_string(),
            "-m".to_string(),
            "1".to_string(),
            "(?<=fn )[a-z_]+".to_string(),
        ],
        &sample,
        "s.blood",
        true,
    )
    .unwrap();
    assert!(h7.matched && o7 == "fn alpha()\n");
    let (h8, o8) = cli_run_slice(
        &[
            "-P".to_string(),
            "-e".to_string(),
            "(?<=fn )alpha".to_string(),
            "-e".to_string(),
            "(?<=STRUCT )PcreAsc".to_string(),
        ],
        &sample,
        "s.blood",
        true,
    )
    .unwrap();
    assert!(h8.matched && o8 == "fn alpha()\nSTRUCT PcreAsc\n");
    let (h9, o9) = cli_run_slice(
        &[
            "-P".to_string(),
            "-v".to_string(),
            "-c".to_string(),
            "(?<=fn )[a-z_]+".to_string(),
        ],
        &sample,
        "s.blood",
        true,
    )
    .unwrap();
    assert!(h9.matched && o9 == "6\n");
    // 7. `-P --crlf` with CRLF line endings.
    let (h10, o10) = cli_run_slice(
        &[
            "-P".to_string(),
            "--crlf".to_string(),
            "(?<=fn )[a-z]+$".to_string(),
        ],
        "fn one\r\nfn two\r\nother\r\n",
        "crlf.txt",
        true,
    )
    .unwrap();
    assert!(h10.matched && o10 == "fn one\r\nfn two\r\n");
}

#[test]
fn top8_10_skeptical_pass_3_all_8_regressions_p3_p0_1_5_p3_p2_1_3() {
    // P3-P0-1: \K inside lookarounds is rejected cleanly (Refused -> exit 2).
    let o_k1 = argv_opts(&[
        "-P".to_string(),
        "-o".to_string(),
        "ab(?=cd\\K)c".to_string(),
    ])
    .unwrap();
    assert!(
        (|| -> Result<bool, heme_regex::Refused> {
            let _ = Engine::new(&o_k1)?;
            Ok(false)
        })()
        .unwrap_or(true)
    );
    let o_k2 = argv_opts(&["-P".to_string(), "-o".to_string(), "(?=a\\K)".to_string()]).unwrap();
    assert!(
        (|| -> Result<bool, heme_regex::Refused> {
            let _ = Engine::new(&o_k2)?;
            Ok(false)
        })()
        .unwrap_or(true)
    );
    // P3-P0-2: exact repeat {20} >= 17 followed by literal + lookahead.
    let (h_p02, o_p02) = cli_run_slice(
        &["-P".to_string(), "x_{20}y(?=z)".to_string()],
        "x____________________yz\n",
        "p02.txt",
        true,
    )
    .unwrap();
    assert!(h_p02.matched && o_p02 == "x____________________yz\n");
    // P3-P0-3: auto-possessification before \1 when group 1 uses zero-width PosAhead.
    let (h_p03a, o_p03a) = cli_run_slice(
        &["-P".to_string(), "((?=[0-9]))0[a-z]+\\1[a-z]".to_string()],
        "0abc\n",
        "p03.txt",
        true,
    )
    .unwrap();
    assert!(h_p03a.matched && o_p03a == "0abc\n");
    let (h_p03b, o_p03b) = cli_run_slice(
        &[
            "-P".to_string(),
            "((?=[0-9])[a-z]*)0[a-z]+\\1[a-z]".to_string(),
        ],
        "0abc\n",
        "p03.txt",
        true,
    )
    .unwrap();
    assert!(h_p03b.matched && o_p03b == "0abc\n");
    // P3-P0-4: wrapped PosAhead + Backref minimum byte span (both short lines and near-EOL long lines).
    let (h_p04a, o_p04a) = cli_run_slice(
        &["-P".to_string(), "((?=foobar))foobar".to_string()],
        "xxxxxxxxxxfoobar\n",
        "p04.txt",
        true,
    )
    .unwrap();
    assert!(h_p04a.matched && o_p04a == "xxxxxxxxxxfoobar\n");
    let (h_p04b, o_p04b) = cli_run_slice(
        &["-P".to_string(), "(?:(?=foobar)^)foobar".to_string()],
        "foobar\n",
        "p04.txt",
        true,
    )
    .unwrap();
    assert!(h_p04b.matched && o_p04b == "foobar\n");
    let (h_p04c, o_p04c) = cli_run_slice(
        &["-P".to_string(), "((?=foobar))foobar\\1".to_string()],
        "foobar\n",
        "p04.txt",
        true,
    )
    .unwrap();
    assert!(h_p04c.matched && o_p04c == "foobar\n");
    // P3-P0-5: wrapped PosAhead 4-byte position masks.
    let (h_p05a, o_p05a) = cli_run_slice(
        &["-P".to_string(), "((?=ab))ab_+".to_string()],
        "ab________\n",
        "p05.txt",
        true,
    )
    .unwrap();
    assert!(h_p05a.matched && o_p05a == "ab________\n");
    let (h_p05b, o_p05b) = cli_run_slice(
        &["-P".to_string(), "(?>(?=ab))ab_+".to_string()],
        "ab________\n",
        "p05.txt",
        true,
    )
    .unwrap();
    assert!(h_p05b.matched && o_p05b == "ab________\n");
    let (h_p05c, o_p05c) = cli_run_slice(
        &["-P".to_string(), "(?:(?=ab)^)ab_+".to_string()],
        "ab________\n",
        "p05.txt",
        true,
    )
    .unwrap();
    assert!(h_p05c.matched && o_p05c == "ab________\n");
    // P3-P2-1: AltLits whole-buffer prefilter across multiple buffers.
    let (h_p21a, o_p21a) = cli_run_slice(
        &["-P".to_string(), "(?:alpha|beta)(?=[0-9])".to_string()],
        "                beta1\n",
        "a.txt",
        true,
    )
    .unwrap();
    assert!(h_p21a.matched && o_p21a == "                beta1\n");
    let (h_p21b, o_p21b) = cli_run_slice(
        &["-P".to_string(), "(?:alpha|beta)(?=[0-9])".to_string()],
        "  alpha2             \n",
        "b.txt",
        true,
    )
    .unwrap();
    assert!(h_p21b.matched && o_p21b == "  alpha2             \n");
    // P3-P2-2: -P -r capture alignment after zero-width \K match.
    let (h_p22a, o_p22a) = cli_run_slice(
        &[
            "-P".to_string(),
            "-r".to_string(),
            "[$1]".to_string(),
            "(a)?a\\K".to_string(),
        ],
        "aaaa\n",
        "p22.txt",
        true,
    )
    .unwrap();
    assert!(h_p22a.matched && o_p22a == "aa[a]aa[]\n");
    let (h_p22b, o_p22b) = cli_run_slice(
        &[
            "-P".to_string(),
            "-r".to_string(),
            "[$1]".to_string(),
            "(?:(a)b\\K|(b)?(?=a))".to_string(),
        ],
        "aba\n",
        "p22.txt",
        true,
    )
    .unwrap();
    assert!(h_p22b.matched && o_p22b == "ab[a]a\n");
    // P3-P2-3: raw-NUL multiline slice behavior matching rg (-U '^bar\nbaz' misses on "foo\0bar\nbaz\n",
    // while preserving -a/--text and binary file matches notice semantics).
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_pass3").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let p_nul = path::join(&root, "nul_ml.dat");
        let mut raw_nul = "foo".as_bytes().to_vec();
        raw_nul.push(0);
        for b in "bar\nbaz\n".as_bytes() {
            raw_nul.push(*b);
        }
        sys::Fs::write(&p_nul, &raw_nul).unwrap();
        let mut scratch = Vec::new();
        let mut sink = Vec::new();
        let mut ctx = Ctx::new(0, 0);
        // 1. -U '^bar\nbaz' must NOT match after mid-line NUL (human, -c, and -a).
        let mut o_miss =
            argv_opts(&["-U".to_string(), "^bar\\nbaz".to_string(), p_nul.clone()]).unwrap();
        apply_output_defaults(
            &mut o_miss,
            OutputEnv {
                stdout_tty: false,
                single_file: true,
                sole_stdin: false,
            },
        );
        let h_miss = search_file(
            p_nul.clone().as_bytes(),
            &o_miss,
            &Engine::new(&o_miss).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!h_miss.matched && sink.is_empty());
        sink.clear();
        let mut o_mc = argv_opts(&[
            "-U".to_string(),
            "-c".to_string(),
            "^bar\\nbaz".to_string(),
            p_nul.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut o_mc,
            OutputEnv {
                stdout_tty: false,
                single_file: true,
                sole_stdin: false,
            },
        );
        let h_mc = search_file(
            p_nul.clone().as_bytes(),
            &o_mc,
            &Engine::new(&o_mc).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!h_mc.matched && sink.is_empty());
        sink.clear();
        let mut o_ma = argv_opts(&[
            "-U".to_string(),
            "-a".to_string(),
            "^bar\\nbaz".to_string(),
            p_nul.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut o_ma,
            OutputEnv {
                stdout_tty: false,
                single_file: true,
                sole_stdin: false,
            },
        );
        let h_ma = search_file(
            p_nul.clone().as_bytes(),
            &o_ma,
            &Engine::new(&o_ma).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(!h_ma.matched && sink.is_empty());
        // 2. -U 'bar\nbaz' DOES match and emits the binary file matches notice (without raw NULs), and -a prints raw text.
        sink.clear();
        let mut o_hit =
            argv_opts(&["-U".to_string(), "bar\\nbaz".to_string(), p_nul.clone()]).unwrap();
        apply_output_defaults(
            &mut o_hit,
            OutputEnv {
                stdout_tty: false,
                single_file: true,
                sole_stdin: false,
            },
        );
        let h_hit = search_file(
            p_nul.clone().as_bytes(),
            &o_hit,
            &Engine::new(&o_hit).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_hit.matched);
        assert!(text::contains(
            &from_utf8_lossy(&sink[..]),
            "binary file matches"
        ));
        sink.clear();
        let mut o_ha = argv_opts(&[
            "-U".to_string(),
            "-a".to_string(),
            "bar\\nbaz".to_string(),
            p_nul.clone(),
        ])
        .unwrap();
        apply_output_defaults(
            &mut o_ha,
            OutputEnv {
                stdout_tty: false,
                single_file: true,
                sole_stdin: false,
            },
        );
        let h_ha = search_file(
            p_nul.as_bytes(),
            &o_ha,
            &Engine::new(&o_ha).unwrap(),
            false,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )
        .unwrap();
        assert!(h_ha.matched && sink.len() == 12);
    };
}

#[test]
fn top8_rg_16_built_in_file_types_resolve_csharp_zsh_fish_elm_julia_gleam_typst_svg_jsonl_verilog_vhdl_d_fortran_blood()
 {
    let names: Vec<String> = vec![
        "csharp".to_string(),
        "zsh".to_string(),
        "fish".to_string(),
        "elm".to_string(),
        "julia".to_string(),
        "gleam".to_string(),
        "typst".to_string(),
        "svg".to_string(),
        "jsonl".to_string(),
        "verilog".to_string(),
        "vhdl".to_string(),
        "d".to_string(),
        "fortran".to_string(),
        "blood".to_string(),
    ];
    let tl = format_type_list();
    let mut listed: Vec<String> = Vec::new();
    for line in &text::split(&tl, "\n") {
        let colon = find_byte(line.as_bytes(), 0, line.len(), 58);
        if colon > 0 {
            listed.push(line[..colon].to_string());
        }
    }
    // 231 types from `rg 16.0.0 --type-list` plus bgrep's long-standing aliases and `blood`.
    assert_eq!(listed.len(), 249);
    for name in &names {
        assert!(listed.contains(name));
        let _ = argv_opts(&["-t".to_string(), name.to_string(), "needle".to_string()]).unwrap();
    }
    // Spot-check rg's exact glob lists for types that changed or were previously missing.
    assert!(tl.contains("jsonl: *.jsonl"));
    assert!(tl.contains("svg: *.svg"));
    assert!(tl.contains("verilog: *.sv, *.svh, *.v, *.vh"));
    assert!(tl.contains("fortran: *.F, *.F77, *.F90, *.F95, *.f, *.f77, *.f90, *.f95, *.pfo"));
    assert!(tl.contains("blood: *.blood"));
}

#[test]
fn v016_parity_pcre_buf_tag_p0_p_nesting_backref_class_u_empty_line_p_o_z_byte_step_b_invalid_utf_8()
 {
    // 1. P0 pcre_buf_tag bounds crash repros (8-byte and 12-byte blocks).
    let (h1a, o1a) = cli_run_slice(
        &["-P".to_string(), "(?=x)|(?=y)".to_string()],
        "qqq\nqqq\n",
        "p0.txt",
        true,
    )
    .unwrap();
    assert!(!h1a.matched && o1a.is_empty());
    let (h1b, o1b) = cli_run_slice(
        &["-P".to_string(), "(?|e|o)".to_string()],
        "hello world\n",
        "p0.txt",
        true,
    )
    .unwrap();
    assert!(h1b.matched && o1b == "hello world\n");
    let (h1c, o1c) = cli_run_slice(
        &[
            "-P".to_string(),
            "-e".to_string(),
            "a(?!b)".to_string(),
            "-e".to_string(),
            "line".to_string(),
        ],
        "zzz\nqqq\n",
        "p0.txt",
        true,
    )
    .unwrap();
    assert!(!h1c.matched && o1c.is_empty());
    let (h1d, o1d) = cli_run_slice(
        &["--auto-hybrid-regex".to_string(), "(?=x)|(?=y)".to_string()],
        "qqq\nqqq\n",
        "p0.txt",
        true,
    )
    .unwrap();
    assert!(!h1d.matched && o1d.is_empty());
    // 2. P1 -P semantic: multi-digit backref \10 and literal [a&&b] / [a~~b].
    let (h3a, o3a) = cli_run_slice(
        &[
            "-P".to_string(),
            "(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)\\10".to_string(),
        ],
        "abcdefghijj\n",
        "p3.txt",
        true,
    )
    .unwrap();
    assert!(h3a.matched && o3a == "abcdefghijj\n");
    let (h3af, _) = cli_run_slice(
        &[
            "-P".to_string(),
            "(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)\\10".to_string(),
        ],
        "abcdefghija0\n",
        "p3.txt",
        true,
    )
    .unwrap();
    assert!(!h3af.matched);
    let (h3b, o3b) = cli_run_slice(
        &["-P".to_string(), "[a&&b]".to_string()],
        "ab\n",
        "p3.txt",
        true,
    )
    .unwrap();
    assert!(h3b.matched && o3b == "ab\n");
    let (h3bt, o3bt) = cli_run_slice(
        &["-P".to_string(), "[a~~b]".to_string()],
        "~\n",
        "p3.txt",
        true,
    )
    .unwrap();
    assert!(h3bt.matched && o3bt == "~\n");
    // 3. P1 -U '\w*\s*$' includes empty line 2 in plain/-n output while keeping -c/-o at 2.
    let (h4a, o4a) = cli_run_slice(
        &["-U".to_string(), "\\w*\\s*$".to_string()],
        "x\n\ny\n",
        "u.txt",
        true,
    )
    .unwrap();
    assert!(h4a.matched && o4a == "x\n\ny\n");
    let (_, o4a_n) = cli_run_slice(
        &["-U".to_string(), "-n".to_string(), "\\w*\\s*$".to_string()],
        "x\n\ny\n",
        "u.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4a_n, "1:x\n2:\n3:y\n");
    let (_, o4a_c) = cli_run_slice(
        &["-U".to_string(), "-c".to_string(), "\\w*\\s*$".to_string()],
        "x\n\ny\n",
        "u.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4a_c, "2\n");
    let (_, o4a_o) = cli_run_slice(
        &[
            "-U".to_string(),
            "-o".to_string(),
            "-b".to_string(),
            "\\w*\\s*$".to_string(),
        ],
        "x\n\ny\n",
        "u.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4a_o, "0:x\n3:y\n");
    let (h4ap, o4ap) = cli_run_slice(
        &[
            "-P".to_string(),
            "-U".to_string(),
            "-n".to_string(),
            "\\w*\\s*$".to_string(),
        ],
        "x\n\ny\n",
        "u.txt",
        true,
    )
    .unwrap();
    assert!(h4ap.matched && o4ap == "1:x\n2:\n3:y\n");
    let (_, o4ap_c) = cli_run_slice(
        &[
            "-P".to_string(),
            "-U".to_string(),
            "-c".to_string(),
            "\\w*\\s*$".to_string(),
        ],
        "x\n\ny\n",
        "u.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4ap_c, "2\n");
    let (_, o4a_neg) = cli_run_slice(
        &["-U".to_string(), "-n".to_string(), "x\\n".to_string()],
        "x\n\ny\n",
        "u.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4a_neg, "1:x\n");
    let (_, o4a_pos) = cli_run_slice(
        &["-U".to_string(), "-n".to_string(), "x\\n|q*".to_string()],
        "x\nyz\n",
        "u.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4a_pos, "1:x\n2:yz\n");
    // 3b. -U unterminated EOF count & -o, and -U -m budget (both default and -P).
    let (_, o4u_c) = cli_run_slice(
        &["-U".to_string(), "-c".to_string(), "\\w*\\s*$".to_string()],
        "x\n!",
        "u.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4u_c, "1\n");
    let (_, o4u_cm) = cli_run_slice(
        &[
            "-U".to_string(),
            "--count-matches".to_string(),
            "\\w*\\s*$".to_string(),
        ],
        "x\n!",
        "u.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4u_cm, "1\n");
    let (_, o4u_o) = cli_run_slice(
        &[
            "-U".to_string(),
            "-o".to_string(),
            "-b".to_string(),
            "\\w*\\s*$".to_string(),
        ],
        "x\n!",
        "u.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4u_o, "0:x\n");
    let (_, o4pu_c) = cli_run_slice(
        &[
            "-P".to_string(),
            "-U".to_string(),
            "-c".to_string(),
            "\\w*\\s*$".to_string(),
        ],
        "x\n!",
        "u.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4pu_c, "1\n");
    let (_, o4pu_o) = cli_run_slice(
        &[
            "-P".to_string(),
            "-U".to_string(),
            "-o".to_string(),
            "-b".to_string(),
            "\\w*\\s*$".to_string(),
        ],
        "x\n!",
        "u.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4pu_o, "0:x\n");
    let (_, o4m1) = cli_run_slice(
        &[
            "-U".to_string(),
            "-m".to_string(),
            "1".to_string(),
            "\\w*\\s*$".to_string(),
        ],
        "x\n\ny\n",
        "u.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4m1, "x\n");
    let (_, o4m2) = cli_run_slice(
        &[
            "-U".to_string(),
            "-m".to_string(),
            "2".to_string(),
            "\\w*\\s*$".to_string(),
        ],
        "x\n\ny\n",
        "u.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4m2, "x\n\n");
    let (_, o4pm1) = cli_run_slice(
        &[
            "-P".to_string(),
            "-U".to_string(),
            "-m".to_string(),
            "1".to_string(),
            "\\w*\\s*$".to_string(),
        ],
        "x\n\ny\n",
        "u.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4pm1, "x\n");
    let (_, o4pm2) = cli_run_slice(
        &[
            "-P".to_string(),
            "-U".to_string(),
            "-m".to_string(),
            "2".to_string(),
            "\\w*\\s*$".to_string(),
        ],
        "x\n\ny\n",
        "u.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4pm2, "x\n\n");
    let (_, o4cm2) = cli_run_slice(
        &[
            "-U".to_string(),
            "-c".to_string(),
            "-m".to_string(),
            "2".to_string(),
            "\\w*\\s*$".to_string(),
        ],
        "x\n\ny\n",
        "u.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4cm2, "1\n");
    // 4. P1 -P -o '\Z' on unterminated last line matches rg (prints whole line, rc=0).
    let (h4b, o4b) = cli_run_slice(
        &["-P".to_string(), "-o".to_string(), "\\Z".to_string()],
        "abc",
        "z.txt",
        true,
    )
    .unwrap();
    assert!(h4b.matched && o4b == "abc\n");
    let (h4bb, o4bb) = cli_run_slice(
        &[
            "-P".to_string(),
            "-o".to_string(),
            "-b".to_string(),
            "\\Z".to_string(),
        ],
        "abc",
        "z.txt",
        true,
    )
    .unwrap();
    assert!(h4bb.matched && o4bb == "0:abc\n");
    let (_, o4bc) = cli_run_slice(
        &[
            "-P".to_string(),
            "--count-matches".to_string(),
            "\\Z".to_string(),
        ],
        "abc",
        "z.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4bc, "1\n");
    // 5. P1 zero-width matches step per byte on multi-byte UTF-8.
    let (_, o4c1) = cli_run_slice(
        &[
            "-o".to_string(),
            "-b".to_string(),
            "-e".to_string(),
            String::new(),
        ],
        "xßy\n",
        "z.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4c1, "0:\n1:\n2:\n3:\n4:\n");
    let (_, o4c2) = cli_run_slice(
        &["--count-matches".to_string(), "a|".to_string()],
        "xßy\n",
        "z.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4c2, "5\n");
    let (_, o4c3) = cli_run_slice(
        &[
            "-P".to_string(),
            "-o".to_string(),
            "-b".to_string(),
            "a|".to_string(),
        ],
        "xßy\n",
        "z.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4c3, "0:\n1:\n2:\n3:\n4:\n");
    let (_, o4c4) = cli_run_slice(
        &[
            "-P".to_string(),
            "--count-matches".to_string(),
            "a|".to_string(),
        ],
        "xßy\n",
        "z.txt",
        true,
    )
    .unwrap();
    assert_eq!(o4c4, "5\n");
    // 6. P1 --null-data trailing '\n' does not drop '\z' match; --stats --count-matches keeps floor 1.
    let (h_nd, o_nd) = cli_run_slice(
        &[
            "-P".to_string(),
            "--null-data".to_string(),
            "-o".to_string(),
            "-b".to_string(),
            "\\z".to_string(),
        ],
        "ab\n\x00",
        "z.txt",
        true,
    )
    .unwrap();
    assert!(h_nd.matched && o_nd == "3:\x00");
    let (h_stcm, o_stcm) = cli_run_slice(
        &[
            "-P".to_string(),
            "--stats".to_string(),
            "--count-matches".to_string(),
            "\\Z".to_string(),
        ],
        "abc",
        "z.txt",
        true,
    )
    .unwrap();
    assert!(h_stcm.matched && o_stcm == "1\n" && h_stcm.matches == 1);
}

#[test]
fn p1_a_refused_stdout_write_is_the_documented_i_o_status_2_epipe_included() {
    // `flush` writes through `std.os.write_raw_all`, so a reader that closes the pipe surfaces as
    // the kernel's EPIPE and every write path -- values, -c lines, --version, help -- lands here.
    {
        let _layers = layers(&["Stdio.BrokenPipe"]);
        assert_eq!(errno_exit(os::EPIPE), 2);
    };
    // The full-disk errno takes the same status: a write that did not happen is an I/O error.
    {
        let _layers = layers(&["Stdio.Full"]);
        assert_eq!(errno_exit(os::ENOSPC), 2);
    };
}

/// `ch` repeated `n` times.
pub fn flags_repeat(ch: &str, n: usize) -> String {
    let mut out = String::with_capacity(n);
    for _i in 0..n {
        out.push_str(ch);
    }
    out
}

/// Runs a metadata-sorted search and returns `(matched, stdout)`.
pub fn flags_sorted(args: &[String]) -> Result<(bool, String), Failure> {
    let opts = t_opts(args)?;
    let mut totals = Totals::default();
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(0, 0);
    let mut status = RunResult {
        quiet: false,
        ..RunResult::default()
    };
    let out = search_time_sorted(
        &opts,
        &Engine::new(&opts)?,
        false,
        &mut totals,
        &mut sink,
        &mut ctx,
        SinkMode::Buffer,
        &mut status,
    )?;
    Ok((out.matched, from_utf8_lossy(&sink[..])))
}

/// Sets `path`'s mtime to `stamp` (`yyyyMMddHHmm` UTC/local: `touch -t` on POSIX, PowerShell on Windows).
pub fn flags_touch(path: &str, stamp: &str) -> Result<(), sys::IoError> {
    if os::target_os() == 2 {
        let mut cmd = sys::command("powershell");
        sys::arg(&mut cmd, "-NoProfile");
        sys::arg(&mut cmd, "-NonInteractive");
        sys::arg(&mut cmd, "-Command");
        sys::arg(
            &mut cmd,
            &format!(
                "(Get-Item -LiteralPath '{path}').LastWriteTimeUtc = [datetime]::ParseExact('{stamp}', 'yyyyMMddHHmm', $null)"
            ),
        );
        let outs = sys::run_batch(&[cmd], 1)?;
        if outs.len() != 1 || !matches!(outs[0].status, sys::Exit::Code { code: 0 }) {
            return Err(sys::IoError {
                kind: sys::IoKind::Other { code: 1 },
                path: path.to_string(),
            });
        }
        return Ok(());
    }
    let mut cmd = sys::command("touch");
    sys::arg(&mut cmd, "-t");
    sys::arg(&mut cmd, stamp);
    sys::arg(&mut cmd, path);
    let outs = sys::run_batch(&[cmd], 1)?;
    if outs.len() != 1 || !matches!(outs[0].status, sys::Exit::Code { code: 0 }) {
        return Err(sys::IoError {
            kind: sys::IoKind::Other { code: 1 },
            path: path.to_string(),
        });
    }
    Ok(())
}

/// Explicitly stamps `path`'s creation, modification, and access times (`yyyyMMddHHmm`) so
/// `--sort accessed` and `--sort created` tests stay deterministic even when NTFS disables
/// automatic `LastAccessTime` updates or APFS uses `relatime`.
pub fn flags_stamp_times(
    path: &str,
    created: &str,
    modified: &str,
    accessed: &str,
) -> Result<(), sys::IoError> {
    if os::target_os() == 2 {
        let mut cmd = sys::command("powershell");
        sys::arg(&mut cmd, "-NoProfile");
        sys::arg(&mut cmd, "-NonInteractive");
        sys::arg(&mut cmd, "-Command");
        sys::arg(
            &mut cmd,
            &format!(
                "$it = Get-Item -LiteralPath '{path}'; $it.CreationTimeUtc = [datetime]::ParseExact('{created}', 'yyyyMMddHHmm', $null); $it.LastWriteTimeUtc = [datetime]::ParseExact('{modified}', 'yyyyMMddHHmm', $null); $it.LastAccessTimeUtc = [datetime]::ParseExact('{accessed}', 'yyyyMMddHHmm', $null)"
            ),
        );
        let outs = sys::run_batch(&[cmd], 1)?;
        if outs.len() != 1 || !matches!(outs[0].status, sys::Exit::Code { code: 0 }) {
            return Err(sys::IoError {
                kind: sys::IoKind::Other { code: 1 },
                path: path.to_string(),
            });
        }
        return Ok(());
    }
    // POSIX: move birthtime backwards first (macOS APFS/HFS+), then set mtime and atime separately.
    let mut c1 = sys::command("touch");
    sys::arg(&mut c1, "-t");
    sys::arg(&mut c1, created);
    sys::arg(&mut c1, path);
    let outs1 = sys::run_batch(&[c1], 1)?;
    if outs1.len() != 1 || !matches!(outs1[0].status, sys::Exit::Code { code: 0 }) {
        return Err(sys::IoError {
            kind: sys::IoKind::Other { code: 1 },
            path: path.to_string(),
        });
    }
    let mut c2 = sys::command("touch");
    sys::arg(&mut c2, "-m");
    sys::arg(&mut c2, "-t");
    sys::arg(&mut c2, modified);
    sys::arg(&mut c2, path);
    let outs2 = sys::run_batch(&[c2], 1)?;
    if outs2.len() != 1 || !matches!(outs2[0].status, sys::Exit::Code { code: 0 }) {
        return Err(sys::IoError {
            kind: sys::IoKind::Other { code: 1 },
            path: path.to_string(),
        });
    }
    let mut c3 = sys::command("touch");
    sys::arg(&mut c3, "-a");
    sys::arg(&mut c3, "-t");
    sys::arg(&mut c3, accessed);
    sys::arg(&mut c3, path);
    let outs3 = sys::run_batch(&[c3], 1)?;
    if outs3.len() != 1 || !matches!(outs3[0].status, sys::Exit::Code { code: 0 }) {
        return Err(sys::IoError {
            kind: sys::IoKind::Other { code: 1 },
            path: path.to_string(),
        });
    }
    Ok(())
}

#[test]
fn v0_1_5_r1_no_unicode_makes_w_ascii_only() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_uni").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let p = t_text(&root, "u.txt", "café word\n").unwrap();
        let (h_def, out_def) = t_search(
            &p,
            &["-I".to_string(), "-o".to_string(), "\\w+".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_def.matched && out_def == "café\nword\n");
        let (h_asc, out_asc) = t_search(
            &p,
            &[
                "-I".to_string(),
                "-o".to_string(),
                "--no-unicode".to_string(),
                "\\w+".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_asc.matched && out_asc == "caf\nword\n");
        // `--no-pcre2-unicode` scopes PCRE2's `\w` to ASCII (`(?-u)`), and `--no-unicode` makes
        // `-w`'s boundary ASCII and `-i` fold ASCII-only.
        let o_np = t_opts(&["--no-pcre2-unicode".to_string(), "x".to_string()]).unwrap();
        assert!(o_np.no_unicode);
        let p_pw = t_text(&root, "p.txt", "café\n").unwrap();
        let (h_p, out_p) = t_search(
            &p_pw,
            &[
                "-I".to_string(),
                "-P".to_string(),
                "-o".to_string(),
                "\\w+".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_p.matched && out_p == "café\n");
        let (h_pn, out_pn) = t_search(
            &p_pw,
            &[
                "-I".to_string(),
                "-P".to_string(),
                "--no-pcre2-unicode".to_string(),
                "-o".to_string(),
                "\\w+".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_pn.matched && out_pn == "caf\n");
        let p_w2 = t_text(&root, "w2.txt", "aé\n").unwrap();
        let (h_wu, out_wu) = t_search(
            &p_w2,
            &["-I".to_string(), "-w".to_string(), "a".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_wu.matched && out_wu.is_empty());
        let (h_wa, out_wa) = t_search(
            &p_w2,
            &[
                "-I".to_string(),
                "--no-unicode".to_string(),
                "-w".to_string(),
                "a".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_wa.matched && out_wa == "aé\n");
        let p_sk = t_text(&root, "sk.txt", "ſſ\nss\n").unwrap();
        let (h_sk, out_sk) = t_search(
            &p_sk,
            &["-I".to_string(), "-i".to_string(), "ss".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_sk.matched && out_sk == "ſſ\nss\n");
        let (h_skn, out_skn) = t_search(
            &p_sk,
            &[
                "-I".to_string(),
                "--no-unicode".to_string(),
                "-i".to_string(),
                "ss".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_skn.matched && out_skn == "ss\n");
        let (h_fix, out_fix) = t_search(
            &p,
            &[
                "-I".to_string(),
                "-F".to_string(),
                "--no-unicode".to_string(),
                "café".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_fix.matched && out_fix.contains("café"));
    };
}

#[test]
fn v0_1_5_r1_g_accepts_a_posix_class_inside_a_character_class_and_rejects_an_unclosed_one() {
    assert!(!t_parse_fails(&[
        "-g".to_string(),
        "[[:alpha:]}]*".to_string(),
        "needle".to_string()
    ]));
    assert!(!t_parse_fails(&[
        "-g".to_string(),
        "[[:alpha:]]*".to_string(),
        "needle".to_string()
    ]));
    assert!(!t_parse_fails(&[
        "-g".to_string(),
        "[[:alpha:]]".to_string(),
        "needle".to_string()
    ]));
    assert!(t_parse_fails(&[
        "-g".to_string(),
        "[[:alpha:]".to_string(),
        "needle".to_string()
    ]));
    assert!(t_parse_fails(&[
        "-g".to_string(),
        "[[:alpha:]}".to_string(),
        "needle".to_string()
    ]));
}

/// Searches `paths` in order through one `Ctx`, as `main` does for explicit roots.
pub fn flags_search_seq(paths: &[String], args: &[String]) -> Result<(bool, String), Failure> {
    let opts = t_opts(args)?;
    let e = Engine::new(&opts)?;
    let color = matches!(opts.color, sys::ColorMode::Always);
    let mut ctx = Ctx::new(opts.before, opts.after);
    let mut scratch = Vec::with_capacity(READ_BLOCK);
    let mut sink = Vec::new();
    let mut matched = false;
    for i in 0..paths.len() {
        let hit = search_file(
            paths[i].as_bytes(),
            &opts,
            &e,
            color,
            PathOrigin::Explicit,
            &mut scratch,
            &mut sink,
            &mut ctx,
            SinkMode::Buffer,
        )?;
        if hit.matched {
            matched = true;
        }
    }
    Ok((matched, from_utf8_lossy(&sink[..])))
}

/// Runs a directory search the way `main` does, globs and ignore files included.
pub fn flags_dir_filtered(root: &str, args: &[String]) -> Result<(bool, String), Failure> {
    let opts = t_opts(args)?;
    let wo = walk_opts(&[root.to_string()], &opts, gitignore_policy(&opts));
    let mut totals = Totals::default();
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(0, 0);
    let res = par_search_dir(
        root.as_bytes(),
        RootPrefix::Keep,
        wo.global_ignore.as_ref(),
        &wo.excludes[..],
        &opts,
        &Engine::new(&opts)?,
        false,
        2,
        SinkMode::Buffer,
        &mut totals,
        &mut sink,
        &mut ctx,
    )?;
    Ok((res.matched, from_utf8_lossy(&sink[..])))
}

#[test]
fn v0_1_5_r1_r4_p_no_pcre2_unicode_folds_ascii_only_never_rebuilding_a_unicode_needle() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v015_pcrefold").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let p = t_text(&root, "sk.txt", "ſſ\n").unwrap();
        // `MatchFlags.ascii_fold` has to read `query_no_unicode`: the literal engine is already
        // built ASCII-only, so a false flag here would rebuild a Unicode fold needle and match
        // `ſſ`. `--no-pcre2-unicode` is the PCRE2-scoped alias, and the Unicode default still folds.
        let (h_np, out_np) = t_search(
            &p,
            &[
                "-I".to_string(),
                "-P".to_string(),
                "--no-pcre2-unicode".to_string(),
                "-i".to_string(),
                "ss".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_np.matched && out_np.is_empty());
        let (h_nu, out_nu) = t_search(
            &p,
            &[
                "-I".to_string(),
                "-P".to_string(),
                "--no-unicode".to_string(),
                "-i".to_string(),
                "ss".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_nu.matched && out_nu.is_empty());
        let (h_u, out_u) = t_search(
            &p,
            &[
                "-I".to_string(),
                "-P".to_string(),
                "-i".to_string(),
                "ss".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_u.matched && out_u == "ſſ\n");
    };
}

/// Parses `argv` exactly as `main` does (config expansion excluded), leaving the options raw:
/// each helper builds its engine on that parse first and settles `normalize_multiline` and the
/// pipe defaults afterwards, which is `run_with_args`' order.
pub fn config_opts(argv: &[String]) -> Result<Options, Fault> {
    parse_argv(argv)
}

/// `rg`'s pipe output defaults, applied after `normalize_multiline` as `run_with_args` does.
pub fn config_output_defaults(opts: &mut Options) {
    apply_output_defaults(
        opts,
        OutputEnv {
            stdout_tty: false,
            single_file: false,
            sole_stdin: false,
        },
    );
}

pub fn config_put(path: &str, text: &str) -> Result<(), sys::IoError> {
    sys::Fs::write(path, text.as_bytes())?;
    Ok(())
}

/// Runs one directory search through `par_search_dir` at `workers` and returns its stdout.
pub fn config_files_par(root: &str, args: &[String], workers: usize) -> Result<String, Failure> {
    let mut opts = config_opts(args)?;
    let e = Engine::new(&opts)?;
    normalize_multiline(&mut opts);
    config_output_defaults(&mut opts);
    let wo = walk_opts(&[root.to_string()], &opts, gitignore_policy(&opts));
    let mut totals = Totals::default();
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(opts.before, opts.after);
    let _out = par_search_dir(
        root.as_bytes(),
        RootPrefix::Keep,
        wo.global_ignore.as_ref(),
        &wo.excludes[..],
        &opts,
        &e,
        false,
        workers,
        SinkMode::Buffer,
        &mut totals,
        &mut sink,
        &mut ctx,
    )?;
    Ok(from_utf8_lossy(&sink[..]))
}

/// Runs one directory search through the unsorted multi-root walker and returns its stdout.
pub fn config_files_unsorted(root: &str, args: &[String]) -> Result<String, Failure> {
    let mut opts = config_opts(args)?;
    let e = Engine::new(&opts)?;
    normalize_multiline(&mut opts);
    config_output_defaults(&mut opts);
    let mut totals = Totals::default();
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(opts.before, opts.after);
    let _out = par_search_dirs_unsorted(
        &[path_bytes(root.as_bytes())],
        RootPrefix::Keep,
        &opts,
        &e,
        false,
        2,
        SinkMode::Buffer,
        &mut totals,
        &mut sink,
        &mut ctx,
    )?;
    Ok(from_utf8_lossy(&sink[..]))
}

/// Runs one `--sort modified` (`--files` collection) search and returns its stdout.
pub fn config_files_time(_root: &str, args: &[String]) -> Result<String, Failure> {
    let mut opts = config_opts(args)?;
    let e = Engine::new(&opts)?;
    normalize_multiline(&mut opts);
    config_output_defaults(&mut opts);
    let mut totals = Totals::default();
    let mut sink = Vec::new();
    let mut ctx = Ctx::new(0, 0);
    let mut status = RunResult::default();
    let _out = search_time_sorted(
        &opts,
        &e,
        false,
        &mut totals,
        &mut sink,
        &mut ctx,
        SinkMode::Buffer,
        &mut status,
    )?;
    Ok(from_utf8_lossy(&sink[..]))
}

/// Searches one explicit file after loading `-f`/`--file` patterns, as `main` does.
pub fn config_search(
    path: &str,
    args: &[String],
    origin: PathOrigin,
) -> Result<(FileHit, String), Failure> {
    let mut opts = config_opts(args)?;
    if !opts.pattern_files.is_empty() {
        let _ = load_pattern_files(&mut opts)?;
    }
    let e = Engine::new(&opts)?;
    normalize_multiline(&mut opts);
    config_output_defaults(&mut opts);
    let color = matches!(opts.color, sys::ColorMode::Always);
    let shape = file_shape(&opts);
    let mut ctx = Ctx::new(opts.before, opts.after);
    if matches!(shape, Shape::Context) {
        ctx.begin_file();
    }
    let mut scratch = Vec::with_capacity(READ_BLOCK);
    let mut sink = Vec::new();
    let hit = search_file(
        path.as_bytes(),
        &opts,
        &e,
        color,
        origin,
        &mut scratch,
        &mut sink,
        &mut ctx,
        SinkMode::Buffer,
    )?;
    Ok((hit, from_utf8_lossy(&sink[..])))
}

#[test]
fn v0_1_5_windows_roots_format_with_backslash_separators_and_posix_roots_keep_slashes() {
    let win = path::PathFlavor::Windows;
    let px = path::PathFlavor::Posix;
    // 1. The shown root gains the platform separator exactly once (drive, forward-slash drive, UNC).
    assert_eq!(
        t_msp_in("C:\\dir".as_bytes(), RootPrefix::Keep, win),
        "C:\\dir\\"
    );
    assert_eq!(
        t_msp_in("C:/dir".as_bytes(), RootPrefix::Keep, win),
        "C:/dir\\"
    );
    assert_eq!(
        t_msp_in("\\\\server\\share".as_bytes(), RootPrefix::Keep, win),
        "\\\\server\\share\\"
    );
    assert_eq!(
        t_msp_in("C:\\dir\\".as_bytes(), RootPrefix::Keep, win),
        "C:\\dir\\"
    );
    assert_eq!(t_msp_in(".".as_bytes(), RootPrefix::StripDot, win), "");
    assert_eq!(t_msp_in("d".as_bytes(), RootPrefix::Keep, px), "d/");
    assert_eq!(
        t_msp_in("/abs/dir".as_bytes(), RootPrefix::Keep, px),
        "/abs/dir/"
    );
    // 2. Displayed leaves join with the flavor separator (never `C:\dir/sub/file.txt`).
    assert_eq!(
        t_fsl_in(
            "C:\\dir\\".as_bytes(),
            "sub".as_bytes(),
            b"file.txt",
            true,
            win
        ),
        "C:\\dir\\sub\\file.txt"
    );
    assert_eq!(
        t_fsl_in("d\\".as_bytes(), "a/b".as_bytes(), b"c.txt", true, win),
        "d\\a\\b\\c.txt"
    );
    assert_eq!(
        t_fsl_in("".as_bytes(), "".as_bytes(), b"top.txt", true, win),
        "top.txt"
    );
    assert_eq!(
        t_fsl_in("".as_bytes(), "a/b".as_bytes(), b"c.txt", true, win),
        "a\\b\\c.txt"
    );
    assert_eq!(
        t_fsl_in(
            "C:\\dir\\".as_bytes(),
            "sub".as_bytes(),
            b"file.txt",
            false,
            win
        ),
        ""
    );
    assert_eq!(
        t_fsl_in("dir/".as_bytes(), "sub".as_bytes(), b"file.txt", true, px),
        "dir/sub/file.txt"
    );
    assert_eq!(
        t_fsl_in("".as_bytes(), "".as_bytes(), b"top.txt", true, px),
        "top.txt"
    );
}

/// Writes `xs` verbatim and returns the path.
pub fn stream_raw(root: &str, name: &str, xs: &[u8]) -> Result<String, sys::IoError> {
    let p = t_host_join(root, name);
    let mut v = "".as_bytes().to_vec();
    for i in 0..xs.len() {
        v.push(xs[i]);
    }
    sys::Fs::write(&p, &v)?;
    Ok(p.clone())
}

/// Writes `parts` as UTF-16 code units, each part followed by one NUL unit, with an optional BOM.
pub fn stream_utf16(
    root: &str,
    name: &str,
    parts: &[String],
    be: bool,
    bom: bool,
) -> Result<String, sys::IoError> {
    let p = t_host_join(root, name);
    let mut v = "".as_bytes().to_vec();
    if bom {
        if be {
            v.push(0xFE);
            v.push(0xFF);
        } else {
            v.push(0xFF);
            v.push(0xFE);
        }
    }
    for k in 0..parts.len() {
        let t = &parts[k];
        for i in 0..t.len() {
            let c = t.as_bytes()[i];
            if be {
                v.push(0);
                v.push(c);
            } else {
                v.push(c);
                v.push(0);
            }
        }
        v.push(0);
        v.push(0);
    }
    sys::Fs::write(&p, &v)?;
    Ok(p.clone())
}

/// Whether `out` is exactly `n` NUL-terminated records holding no bytes.
pub fn stream_nul_records(out: &str, n: usize) -> bool {
    if out.len() != n {
        return false;
    }
    for i in 0..out.len() {
        if out.as_bytes()[i] != 0 {
            return false;
        }
    }
    true
}

/// Whether `Engine.new` refuses `argv`'s query with `regex.Refused` (the exit-2 pattern errors).
pub fn stream_engine_refuses(argv: &[String]) -> Result<bool, Fault> {
    Ok(
        match (|| -> Result<bool, Failure> {
            let o = t_opts(argv)?;
            let _e = Engine::new(&o)?;
            Ok(false)
        })() {
            Ok(v) => v,
            Err(Failure::Refused(heme_regex::Refused { .. })) => true,
            Err(Failure::Fault(Fault::Usage { .. })) => false,
            Err(
                Failure::Fault(Fault::Help)
                | Failure::Fault(Fault::Version)
                | Failure::Fault(Fault::TypeList),
            ) => false,
            Err(e) => panic!("{e:?}"),
        },
    )
}

/// The single value of `--path-separator` in `o` as text, or `""` when unset (one byte, printed
/// as the scalar of the same value; the output itself writes the raw byte).
pub fn stream_sep(o: &Options) -> String {
    match o.path_separator {
        Some(b) => from_scalar(b as u32),
        None => String::new(),
    }
}

#[test]
fn v0_1_6_no_unicode_matches_raw_bytes_and_u_restores_unicode() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v016_nouni").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let ff = stream_raw(&root, "ff", b"\xff\n").unwrap();
        let cafe = t_text(&root, "cafe", "café\n").unwrap();
        let eacute = t_text(&root, "eacute", "é\n").unwrap();
        // `\xff` matches the raw byte in byte mode only (rg writes 377, not U+00FF's UTF-8).
        let (h_ff, out_ff) = t_search(
            &ff,
            &[
                "--no-unicode".to_string(),
                "-a".to_string(),
                "-I".to_string(),
                "--count-matches".to_string(),
                "\\xff".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_ff.matched && out_ff == "1\n");
        let (h_ffu, out_ffu) = t_search(
            &ff,
            &["-a".to_string(), "-I".to_string(), "\\xff".to_string()],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_ffu.matched && out_ffu.is_empty());
        // Dot and a negated class step single bytes: `é` is two matches, not one.
        let (h_d, out_d) = t_search(
            &eacute,
            &[
                "--no-unicode".to_string(),
                "-I".to_string(),
                "--count-matches".to_string(),
                ".".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_d.matched && out_d == "2\n");
        let (h_du, out_du) = t_search(
            &eacute,
            &[
                "-I".to_string(),
                "--count-matches".to_string(),
                ".".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_du.matched && out_du == "1\n");
        let (h_n, out_n) = t_search(
            &eacute,
            &[
                "--no-unicode".to_string(),
                "-I".to_string(),
                "--count-matches".to_string(),
                "[^a]".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_n.matched && out_n == "2\n");
        // `\w+` is ASCII-only until an inline `(?u)` widens it back over `café`.
        let (h_w, out_w) = t_search(
            &cafe,
            &[
                "--no-unicode".to_string(),
                "-I".to_string(),
                "-o".to_string(),
                "\\w+".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_w.matched && out_w == "caf\n");
        let (h_u, out_u) = t_search(
            &cafe,
            &[
                "--no-unicode".to_string(),
                "-I".to_string(),
                "-o".to_string(),
                "(?u)\\w+".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_u.matched && out_u == "café\n");
        let (h_us, out_us) = t_search(
            &cafe,
            &[
                "--no-unicode".to_string(),
                "-I".to_string(),
                "-o".to_string(),
                "(?u:\\w+)".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_us.matched && out_us == "café\n");
        // `--pcre2-unicode` and `--unicode` re-enable the Unicode fold/classes, last-flag-wins.
        let (h_p, out_p) = t_search(
            &eacute,
            &[
                "--no-unicode".to_string(),
                "--pcre2-unicode".to_string(),
                "-I".to_string(),
                "-o".to_string(),
                "\\w+".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_p.matched && out_p == "é\n");
        let (h_r, out_r) = t_search(
            &eacute,
            &[
                "--pcre2-unicode".to_string(),
                "--no-unicode".to_string(),
                "-I".to_string(),
                "-o".to_string(),
                "\\w+".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_r.matched && out_r.is_empty());
    };
}

#[test]
fn v0_1_6_r3a_f_stays_literal_under_byte_mode_w() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v016_r3a").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let axb = t_text(&root, "axb", "axb\n").unwrap();
        let adotb = t_text(&root, "adotb", "a.b\n").unwrap();
        let abr = t_text(&root, "abr", "a[0\n").unwrap();
        let iflag = t_text(&root, "iflag", "(?i)ABC\n(?i)abc\n").unwrap();
        // \`-F\` under byte-mode \`-w\` escapes the literal before the regex engine sees it, so \`a.b\`
        // is three bytes (not "any byte") and \`a[0\` compiles instead of exiting 2.
        let (h_bad, out_bad) = t_search(
            &axb,
            &[
                "--no-unicode".to_string(),
                "-I".to_string(),
                "-w".to_string(),
                "-F".to_string(),
                "--count-matches".to_string(),
                "a.b".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(!h_bad.matched);
        assert_eq!(out_bad.len(), 0);
        let (h_dot, out_dot) = t_search(
            &adotb,
            &[
                "--no-unicode".to_string(),
                "-I".to_string(),
                "-w".to_string(),
                "-F".to_string(),
                "--count-matches".to_string(),
                "a.b".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_dot.matched && out_dot == "1\n");
        let (h_br, out_br) = t_search(
            &abr,
            &[
                "--no-unicode".to_string(),
                "-I".to_string(),
                "-w".to_string(),
                "-F".to_string(),
                "--count-matches".to_string(),
                "a[0".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_br.matched && out_br == "1\n");
        let (h_cs, out_cs) = t_search(
            &iflag,
            &[
                "--no-unicode".to_string(),
                "-I".to_string(),
                "-w".to_string(),
                "-F".to_string(),
                "-s".to_string(),
                "--count-matches".to_string(),
                "(?i)ABC".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_cs.matched && out_cs == "1\n");
        let (h_ci, out_ci) = t_search(
            &iflag,
            &[
                "--no-unicode".to_string(),
                "-I".to_string(),
                "-w".to_string(),
                "-F".to_string(),
                "-i".to_string(),
                "--count-matches".to_string(),
                "(?i)ABC".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_ci.matched && out_ci == "2\n");
    };
}

#[test]
fn v0_1_6_r3b_byte_mode_w_accepts_an_ill_formed_byte_as_a_non_word_neighbour() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v016_r3b").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let ff1 = stream_raw(&root, "ff1", b"\xfffoo\n").unwrap();
        let ff2 = stream_raw(&root, "ff2", b"foo\xff\n").unwrap();
        // An ill-formed byte next to the match is a non-word byte in byte mode, so \`-w\` matches
        // (rg counts one for each).
        let (h_ff1, out_ff1) = t_search(
            &ff1,
            &[
                "--no-unicode".to_string(),
                "-a".to_string(),
                "-I".to_string(),
                "-w".to_string(),
                "--count-matches".to_string(),
                "foo".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_ff1.matched && out_ff1 == "1\n");
        let (h_ff2, out_ff2) = t_search(
            &ff2,
            &[
                "--no-unicode".to_string(),
                "-a".to_string(),
                "-I".to_string(),
                "-w".to_string(),
                "--count-matches".to_string(),
                "foo".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_ff2.matched && out_ff2 == "1\n");
    };
}

#[test]
fn v0_1_6_r3c_crlf_pcre2_fallback_validates_the_byte_dialect() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        // A non-ASCII class is refused under \`--no-unicode\` (rg exits 2) instead of silently
        // compiling in PCRE2, which is where the \`--crlf\` multiline shortcut sends the pattern.
        assert!(
            stream_engine_refuses(&[
                "--crlf".to_string(),
                "-x".to_string(),
                "--no-unicode".to_string(),
                "[é]".to_string()
            ])
            .unwrap()
        );
    };
}

#[test]
fn v0_1_6_r3d_byte_mode_empty_matches_step_one_byte_lazy_or_replaced() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_v016_r3d").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let eacute = t_text(&root, "eacute", "é\n").unwrap();
        // \`a*?\` takes the PikeVM, whose scan must not round the start up to a scalar boundary in
        // byte mode: \`é\n\` holds three empty matches, and the replacement prints each byte.
        let (h_lazy, out_lazy) = t_search(
            &eacute,
            &[
                "--no-unicode".to_string(),
                "-I".to_string(),
                "--count-matches".to_string(),
                "a*?".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_lazy.matched && out_lazy == "3\n");
        let (h_rep, out_rep) = t_search(
            &eacute,
            &[
                "--no-unicode".to_string(),
                "-I".to_string(),
                "-r".to_string(),
                "X".to_string(),
                "a*".to_string(),
            ],
            PathOrigin::Explicit,
        )
        .unwrap();
        assert!(h_rep.matched && out_rep == from_utf8_lossy(b"X\xc3X\xa9X\n"));
    };
}

#[test]
fn p0_vimgrep_emits_one_exact_row_per_match_on_a_2048_match_line_buffered_and_live() {
    {
        let mut line = vec![65; 2048];
        line.push(10);
        let data = &line[..];
        let o = t_opts(&["--vimgrep".to_string(), ".".to_string()]).unwrap();
        let e = Engine::new(&o).unwrap();
        let found = scan_block(data, &o, &e, None, true).unwrap();
        assert_eq!(found.lines.len(), 1);
        assert_eq!(found.lines[0].matches.len(), 2048);
        let mut buf = Vec::new();
        render_scan_block(
            &mut buf,
            "a.txt".as_bytes(),
            data,
            &found,
            1,
            0,
            &o,
            &e,
            false,
        );
        let rendered = to_str(&buf).unwrap();
        assert_eq!(text::count(&rendered, "\n"), 2048);
        assert!(rendered.starts_with("a.txt:1:1:AAAA"));
        assert!(rendered.contains("a.txt:1:2048:"));
        // The in-memory (Buffer) route through search_slice_live is the same renderer, byte for byte.
        let bshape = file_shape(&o);
        let mut bsink = Vec::new();
        let mut bctx = Ctx::new(0, 0);
        let _bh = search_slice_live(
            "a.txt".as_bytes(),
            &o,
            &e,
            false,
            data,
            BinaryCheck::Checked,
            &mut bsink,
            &mut bctx,
            &make_paint("a.txt".as_bytes(), &o, false, bshape),
            bshape,
            SinkMode::Buffer,
        )
        .unwrap();
        assert_eq!(to_str(&bsink).unwrap(), rendered);
        // The live row loop stays under OUT_CHUNK here, so no row flush ever reaches fd 1 while
        // its bytes still have to match the buffered twin exactly.
        let mut small = vec![65; 200];
        small.push(10);
        let sdata = &small[..];
        let sfound = scan_block(sdata, &o, &e, None, true).unwrap();
        let mut sbuf = Vec::new();
        render_scan_block(
            &mut sbuf,
            "a.txt".as_bytes(),
            sdata,
            &sfound,
            1,
            0,
            &o,
            &e,
            false,
        );
        let want = to_str(&sbuf).unwrap();
        let mut live = Vec::new();
        let emitted = render_scan_block_live(
            &mut live,
            "a.txt".as_bytes(),
            sdata,
            &sfound,
            1,
            0,
            &o,
            &e,
            false,
            SinkMode::Flush,
        )
        .unwrap();
        let got = to_str(&live).unwrap();
        assert_eq!(emitted, got.len());
        assert_eq!(got, want);
        assert_eq!(text::count(&got, "\n"), 200);
        assert!(got.starts_with("a.txt:1:1:AAAA"));
        assert!(got.contains("a.txt:1:200:"));
    };
}

#[test]
fn p1_json_base64s_an_invalid_utf_8_giant_line_identically_buffered_and_streamed() {
    {
        let mut pad = vec![128; 6000];
        let hitv = "hit\n".as_bytes().to_vec();
        pad.extend_from_slice(&hitv[..]);
        let data = &pad[..];
        let o = t_opts(&["-a".to_string(), "--json".to_string(), "hit".to_string()]).unwrap();
        let e = Engine::new(&o).unwrap();
        let mut b64 = String::new();
        enc::push_base64(&mut b64, data, data.len(), enc::Base64::Standard);
        let want = format!(
            "{{\"type\":\"match\",\"data\":{{\"path\":{{\"text\":\"a.txt\"}},\"lines\":{{\"bytes\":\"{b64}\"}},\"line_number\":1,\"absolute_offset\":0,\"submatches\":[{{\"match\":{{\"text\":\"hit\"}},\"start\":6000,\"end\":6003}}]}}}}\n"
        );
        let found = scan_block(data, &o, &e, None, true).unwrap();
        assert!(found.lines.len() == 1 && found.lines[0].matches.len() == 1);
        let mut buf = Vec::new();
        render_scan_block(
            &mut buf,
            "a.txt".as_bytes(),
            data,
            &found,
            1,
            0,
            &o,
            &e,
            false,
        );
        assert_eq!(to_str(&buf).unwrap(), want);
        let mut live = Vec::new();
        let emitted = render_scan_block_live(
            &mut live,
            "a.txt".as_bytes(),
            data,
            &found,
            1,
            0,
            &o,
            &e,
            false,
            SinkMode::Flush,
        )
        .unwrap();
        assert_eq!(emitted, want.len());
        assert_eq!(to_str(&live).unwrap(), want);
    };
}

#[test]
fn p1_u_r_keeps_a_replacement_s_newline_and_json_sees_0_across_the_block() {
    let o_a = argv_opts(&[
        "-U".to_string(),
        "-F".to_string(),
        "-e".to_string(),
        "b\n".to_string(),
        "-r".to_string(),
        "[$0]".to_string(),
        "-I".to_string(),
        "-N".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("ab\ncb\n", &o_a).unwrap(), "a[b\n]c[b\n]\n");
    // `-N` is no-line-number; only `-I` drops the filename prefix.
    let o_n = argv_opts(&[
        "-U".to_string(),
        "-F".to_string(),
        "-e".to_string(),
        "b\n".to_string(),
        "-r".to_string(),
        "[$0]".to_string(),
        "-N".to_string(),
    ])
    .unwrap();
    assert!(text::starts_with(
        &whole_out("ab\ncb\n", &o_n).unwrap(),
        "a.txt:"
    ));
    let o_x = argv_opts(&[
        "-U".to_string(),
        "-F".to_string(),
        "-e".to_string(),
        "b\n".to_string(),
        "-r".to_string(),
        "X".to_string(),
        "-I".to_string(),
        "-N".to_string(),
    ])
    .unwrap();
    assert_eq!(whole_out("ab\ncb\n", &o_x).unwrap(), "aXcX\n");
    let o_na = argv_opts(&[
        "-U".to_string(),
        "-n".to_string(),
        "-F".to_string(),
        "-e".to_string(),
        "b\n".to_string(),
        "-r".to_string(),
        "[$0]".to_string(),
        "-I".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("ab\ncb\n", &o_na).unwrap(),
        "1:a[b\n2:]c[b\n3:]\n"
    );
    let o_nb = argv_opts(&[
        "-U".to_string(),
        "-n".to_string(),
        "-F".to_string(),
        "-e".to_string(),
        "b\n".to_string(),
        "-r".to_string(),
        "[$0]".to_string(),
        "-I".to_string(),
    ])
    .unwrap();
    assert_eq!(
        whole_out("ab\ncd\ncb\n", &o_nb).unwrap(),
        "1:a[b\n2:]\n3:c[b\n4:]\n"
    );
    // A multiline replacement expands $0 against the whole block, newline included.
    let o_j = argv_opts(&[
        "--json".to_string(),
        "-U".to_string(),
        "-F".to_string(),
        "-e".to_string(),
        "b\n".to_string(),
        "-r".to_string(),
        "[$0]".to_string(),
    ])
    .unwrap();
    assert!(text::contains(
        &whole_out("ab\ncb\n", &o_j).unwrap(),
        "\"replacement\":{\"text\":\"[b\\n]\"}"
    ));
    // open_line replaces into a continued line: line 1 has no path prefix, line 2 does.
    let o_ol = t_opts(&[
        "-U".to_string(),
        "-F".to_string(),
        "-N".to_string(),
        "ab".to_string(),
    ])
    .unwrap();
    let e_ol = Engine::new(&o_ol).unwrap();
    let fmt_ol = fmt_for(&o_ol, false);
    assert!(fmt_ol.show_path && !fmt_ol.show_line);
    let data_ol = text("ab\ncd\n");
    let d_ol = &data_ol[..];
    let blk_ol = MultiBlock {
        start: 0,
        full_end: d_ol.len(),
        first_line: 1,
        line_count: 2,
        subs: vec![Submatch {
            start: 0,
            end: d_ol.len(),
        }],
    };
    let p_ol = b"dir/f.txt";
    let mut out_ol = Vec::new();
    let open_ol = emit_multi_replace_block(
        &mut out_ol,
        p_ol,
        d_ol,
        &blk_ol,
        "X\nY\n",
        &o_ol,
        fmt_ol,
        &e_ol,
        true,
    );
    assert!(!open_ol && to_str(&out_ol).unwrap() == "X\ndir/f.txt:Y\n");
    let mut empty_ol = Vec::new();
    let empty_open = emit_multi_replace_block(
        &mut empty_ol,
        p_ol,
        d_ol,
        &blk_ol,
        "",
        &o_ol,
        fmt_ol,
        &e_ol,
        true,
    );
    assert!(empty_open && empty_ol.is_empty());
    let empty_stay = emit_multi_replace_block(
        &mut empty_ol,
        p_ol,
        d_ol,
        &blk_ol,
        "",
        &o_ol,
        fmt_ol,
        &e_ol,
        false,
    );
    assert!(!empty_stay && empty_ol.is_empty());
}

#[test]
fn p1_passthru_v_keeps_o_r_json_and_vimgrep_spans() {
    let base = "foobar\nbaz\n".to_string();
    assert_eq!(
        whole_out(
            &base,
            &argv_opts(&[
                "--passthru".to_string(),
                "-v".to_string(),
                "-o".to_string(),
                "-I".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1-foo\n2:baz\n"
    );
    assert_eq!(
        whole_out(
            &base,
            &argv_opts(&[
                "--passthru".to_string(),
                "-v".to_string(),
                "-r".to_string(),
                "X".to_string(),
                "-I".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1-Xbar\n2:baz\n"
    );
    assert_eq!(
        whole_out(
            &base,
            &argv_opts(&[
                "--passthru".to_string(),
                "-v".to_string(),
                "-o".to_string(),
                "-r".to_string(),
                "X".to_string(),
                "-I".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1-X\n2:baz\n"
    );
    assert_eq!(
        whole_out(
            &base,
            &argv_opts(&[
                "--passthru".to_string(),
                "-v".to_string(),
                "-n".to_string(),
                "-o".to_string(),
                "-I".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1-foo\n2:baz\n"
    );
    let j = whole_out(
        &base,
        &argv_opts(&[
            "--passthru".to_string(),
            "-v".to_string(),
            "--json".to_string(),
            "foo".to_string(),
        ])
        .unwrap(),
    )
    .unwrap();
    assert_eq!(text::count(&j, "\"type\":\"context\""), 1);
    assert_eq!(text::count(&j, "\"type\":\"match\""), 1);
    assert!(j.contains("\"line_number\":1,\"absolute_offset\":0,\"submatches\":[{\"match\":{\"text\":\"foo\"},\"start\":0,\"end\":3}]"));
    assert!(j.contains("\"line_number\":2,\"absolute_offset\":7,\"submatches\":[]"));
    assert_eq!(
        whole_out(
            &base,
            &t_opts(&[
                "--passthru".to_string(),
                "-v".to_string(),
                "--vimgrep".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt-1-1-foobar\na.txt:2:baz\n"
    );
    // `-U -v --passthru` prints every line once in order; the -v-selected line keeps its context
    // separator and the pattern line keeps the match separator.
    assert_eq!(
        whole_out(
            &base,
            &argv_opts(&[
                "-U".to_string(),
                "-v".to_string(),
                "--passthru".to_string(),
                "-n".to_string(),
                "-I".to_string(),
                "foo".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1-foobar\n2:baz\n"
    );
}

pub fn passthru_opt_eq(got: Option<usize>, want: usize) -> bool {
    match got {
        Some(v) => v == want,
        None => false,
    }
}

pub fn stream_two(
    args: &[String],
    p1: &[u8],
    p2: &[u8],
) -> Result<(FileHit, StreamState, String), Failure> {
    let opts = argv_opts(args)?;
    let e = Engine::new(&opts)?;
    let shape = file_shape(&opts);
    let mut st = StreamState {
        base: 0,
        line_no: 1,
        remaining: file_limit(&opts),
        matched_lines: 0,
        matches: 0,
        started: false,
        stopped: None,
        stop_line: 0,
        done: false,
        binary_offset: None,
        bytes_printed: 0,
        start_ns: 0,
        last_match_end: 0,
        keep_summary_after: false,
    };
    let mut sink = Vec::with_capacity(256);
    let mut ctx = Ctx::new(opts.before, opts.after);
    let paint = make_paint(b"a.txt", &opts, false, shape);
    stream_part(
        b"a.txt", &opts, &e, &mut st, &mut sink, &mut ctx, &paint, shape, p1,
    )?;
    if !st.done {
        stream_part(
            b"a.txt", &opts, &e, &mut st, &mut sink, &mut ctx, &paint, shape, p2,
        )?;
    }
    let hit = finish_stream_ok(
        b"a.txt",
        &opts,
        &e,
        st,
        p1.len() + p2.len(),
        &mut sink,
        &mut ctx,
        &paint,
        shape,
        SinkMode::Buffer,
    )?;
    Ok((hit, st, from_utf8_lossy(&sink[..])))
}

#[test]
fn passthru_v_m_shares_inverted_match_budget_across_whole_null_data_and_streamed_output() {
    let doc = "a\nx\nb\nc\n".to_string();
    let (hw, ow) = cli_run_slice(
        &[
            "--passthru".to_string(),
            "-n".to_string(),
            "-v".to_string(),
            "-m".to_string(),
            "1".to_string(),
            "-I".to_string(),
            "x".to_string(),
        ],
        &doc,
        "a.txt",
        true,
    )
    .unwrap();
    assert!(hw.matched && hw.matched_lines == 1 && hw.matches == 0);
    assert_eq!(ow, "1:a\n2-x\n3-b\n4-c\n");
    let (hwp, owp) = cli_run_slice(
        &[
            "--passthru".to_string(),
            "-n".to_string(),
            "-v".to_string(),
            "-m".to_string(),
            "1".to_string(),
            "x".to_string(),
        ],
        &doc,
        "a.txt",
        false,
    )
    .unwrap();
    assert!(hwp.matched && hwp.matched_lines == 1);
    assert_eq!(owp, "a.txt:1:a\na.txt-2-x\na.txt-3-b\na.txt-4-c\n");
    let (hw2, ow2) = cli_run_slice(
        &[
            "--passthru".to_string(),
            "-n".to_string(),
            "-v".to_string(),
            "-m".to_string(),
            "2".to_string(),
            "-I".to_string(),
            "x".to_string(),
        ],
        &doc,
        "a.txt",
        true,
    )
    .unwrap();
    assert!(hw2.matched && hw2.matched_lines == 2);
    assert_eq!(ow2, "1:a\n2-x\n3:b\n4-c\n");
    let (hw0, ow0) = cli_run_slice(
        &[
            "--passthru".to_string(),
            "-n".to_string(),
            "-v".to_string(),
            "-m".to_string(),
            "0".to_string(),
            "-I".to_string(),
            "x".to_string(),
        ],
        &doc,
        "a.txt",
        true,
    )
    .unwrap();
    assert!(!hw0.matched && hw0.matched_lines == 0 && ow0.is_empty());
    let (hall, oall) = cli_run_slice(
        &[
            "--passthru".to_string(),
            "-n".to_string(),
            "-v".to_string(),
            "-m".to_string(),
            "1".to_string(),
            "-I".to_string(),
            "x".to_string(),
        ],
        "x\nx\n",
        "a.txt",
        true,
    )
    .unwrap();
    assert!(!hall.matched && hall.matched_lines == 0 && oall == "1-x\n2-x\n");
    let (hq, oq) = cli_run_slice(
        &[
            "--passthru".to_string(),
            "-v".to_string(),
            "-q".to_string(),
            "-m".to_string(),
            "1".to_string(),
            "x".to_string(),
        ],
        &doc,
        "a.txt",
        true,
    )
    .unwrap();
    assert!(hq.matched && hq.matched_lines == 1 && oq.is_empty());
    let (hj, oj) = cli_run_slice(
        &[
            "--passthru".to_string(),
            "-n".to_string(),
            "-v".to_string(),
            "-m".to_string(),
            "1".to_string(),
            "--json".to_string(),
            "x".to_string(),
        ],
        &doc,
        "a.txt",
        true,
    )
    .unwrap();
    assert!(hj.matched && hj.matched_lines == 1 && hj.matches == 0);
    assert_eq!(text::count(&oj, "\"type\":\"match\""), 1);
    assert_eq!(text::count(&oj, "\"type\":\"context\""), 3);
    assert!(oj.contains("\"matched_lines\":1,\"matches\":0"));
    // True multiline (crossing pattern) keeps uncovered lines as matches under -m > 0 and reports
    // the rendered count, while still suppressing output under -m 0 (matching rg 16.0.0).
    let mdoc = "a\nx\ny\nb\nc\n".to_string();
    let (hml, oml) = cli_run_slice(
        &[
            "-U".to_string(),
            "--passthru".to_string(),
            "-n".to_string(),
            "-v".to_string(),
            "-m".to_string(),
            "1".to_string(),
            "-I".to_string(),
            "x\\ny".to_string(),
        ],
        &mdoc,
        "a.txt",
        true,
    )
    .unwrap();
    assert!(hml.matched && hml.matched_lines == 3 && hml.matches == 0);
    assert_eq!(oml, "1:a\n2-x\n3-y\n4:b\n5:c\n");
    let (hmlj, omlj) = cli_run_slice(
        &[
            "-U".to_string(),
            "--passthru".to_string(),
            "-n".to_string(),
            "-v".to_string(),
            "-m".to_string(),
            "1".to_string(),
            "--json".to_string(),
            "x\\ny".to_string(),
        ],
        &mdoc,
        "a.txt",
        true,
    )
    .unwrap();
    assert!(hmlj.matched && hmlj.matched_lines == 3 && hmlj.matches == 0);
    assert_eq!(text::count(&omlj, "\"type\":\"match\""), 3);
    assert_eq!(text::count(&omlj, "\"type\":\"context\""), 2);
    assert!(omlj.contains("\"matched_lines\":3,\"matches\":0"));
    let (hml0, oml0) = cli_run_slice(
        &[
            "-U".to_string(),
            "--passthru".to_string(),
            "-n".to_string(),
            "-v".to_string(),
            "-m".to_string(),
            "0".to_string(),
            "-I".to_string(),
            "x\\ny".to_string(),
        ],
        &mdoc,
        "a.txt",
        true,
    )
    .unwrap();
    assert!(!hml0.matched && hml0.matched_lines == 0 && oml0.is_empty());
    let (hml0j, oml0j) = cli_run_slice(
        &[
            "-U".to_string(),
            "--passthru".to_string(),
            "-n".to_string(),
            "-v".to_string(),
            "-m".to_string(),
            "0".to_string(),
            "--json".to_string(),
            "x\\ny".to_string(),
        ],
        &mdoc,
        "a.txt",
        true,
    )
    .unwrap();
    assert!(!hml0j.matched && hml0j.matched_lines == 0 && oml0j.is_empty());
    let (hml_all, oml_all) = cli_run_slice(
        &[
            "-U".to_string(),
            "--passthru".to_string(),
            "-n".to_string(),
            "-v".to_string(),
            "-m".to_string(),
            "1".to_string(),
            "-I".to_string(),
            "x\\ny".to_string(),
        ],
        "x\ny\n",
        "a.txt",
        true,
    )
    .unwrap();
    assert!(!hml_all.matched && hml_all.matched_lines == 0 && oml_all == "1-x\n2-y\n");
    // NUL-delimited records share the same inverted-match budget.
    let nd = b"a\x00x\x00b\x00c\x00";
    let o_nd = argv_opts(&[
        "--null-data".to_string(),
        "--passthru".to_string(),
        "-n".to_string(),
        "-v".to_string(),
        "-m".to_string(),
        "1".to_string(),
        "-I".to_string(),
        "x".to_string(),
    ])
    .unwrap();
    let e_nd = Engine::new(&o_nd).unwrap();
    let sh_nd = file_shape(&o_nd);
    let mut sink_nd = Vec::new();
    let mut ctx_nd = Ctx::new(0, 0);
    let h_nd = search_slice(
        b"a.txt",
        &o_nd,
        &e_nd,
        false,
        nd,
        BinaryCheck::Checked,
        &mut sink_nd,
        &mut ctx_nd,
        &make_paint(b"a.txt", &o_nd, false, sh_nd),
        sh_nd,
    )
    .unwrap();
    let want_nd = b"1:a\x002-x\x003-b\x004-c\x00";
    assert!(h_nd.matched && h_nd.matched_lines == 1 && &sink_nd[..] == want_nd);
    let o_ndj = argv_opts(&[
        "--null-data".to_string(),
        "--passthru".to_string(),
        "-n".to_string(),
        "-v".to_string(),
        "-m".to_string(),
        "1".to_string(),
        "--json".to_string(),
        "x".to_string(),
    ])
    .unwrap();
    let e_ndj = Engine::new(&o_ndj).unwrap();
    let sh_ndj = file_shape(&o_ndj);
    let mut sink_ndj = Vec::new();
    let mut ctx_ndj = Ctx::new(0, 0);
    let h_ndj = search_slice(
        b"a.txt",
        &o_ndj,
        &e_ndj,
        false,
        nd,
        BinaryCheck::Checked,
        &mut sink_ndj,
        &mut ctx_ndj,
        &make_paint(b"a.txt", &o_ndj, false, sh_ndj),
        sh_ndj,
    )
    .unwrap();
    let out_ndj = from_utf8_lossy(&sink_ndj[..]);
    assert!(h_ndj.matched && h_ndj.matched_lines == 1);
    assert_eq!(text::count(&out_ndj, "\"type\":\"match\""), 1);
    assert_eq!(text::count(&out_ndj, "\"type\":\"context\""), 3);
    assert!(out_ndj.contains("\"matched_lines\":1,\"matches\":0"));
    // Streamed blocks split after line 1 carry the remaining budget without debiting positive hits.
    {
        let (hs, sts, os) = stream_two(
            &[
                "--passthru".to_string(),
                "-n".to_string(),
                "-v".to_string(),
                "-m".to_string(),
                "1".to_string(),
                "-I".to_string(),
                "x".to_string(),
            ],
            b"a\n",
            b"x\nb\nc\n",
        )
        .unwrap();
        assert!(hs.matched && hs.matched_lines == 1 && hs.matches == 0);
        assert!(sts.matched_lines == 1 && passthru_opt_eq(sts.remaining, 0) && !sts.done);
        assert_eq!(os, "1:a\n2-x\n3-b\n4-c\n");
        let (hsj, stj, osj) = stream_two(
            &[
                "--passthru".to_string(),
                "-n".to_string(),
                "-v".to_string(),
                "-m".to_string(),
                "1".to_string(),
                "--json".to_string(),
                "x".to_string(),
            ],
            b"a\n",
            b"x\nb\nc\n",
        )
        .unwrap();
        assert!(hsj.matched && hsj.matched_lines == 1 && stj.matched_lines == 1);
        assert_eq!(text::count(&osj, "\"type\":\"begin\""), 1);
        assert_eq!(text::count(&osj, "\"type\":\"match\""), 1);
        assert_eq!(text::count(&osj, "\"type\":\"context\""), 3);
        assert_eq!(text::count(&osj, "\"type\":\"end\""), 1);
        assert!(osj.contains("\"matched_lines\":1,\"matches\":0"));
        // Positive hits in the first block must not spend the inverted-match budget.
        let (hp, stp, op) = stream_two(
            &[
                "--passthru".to_string(),
                "-n".to_string(),
                "-v".to_string(),
                "-m".to_string(),
                "2".to_string(),
                "-I".to_string(),
                "x".to_string(),
            ],
            b"x\nx\na\n",
            b"b\nc\n",
        )
        .unwrap();
        assert!(hp.matched && hp.matched_lines == 2 && passthru_opt_eq(stp.remaining, 0));
        assert_eq!(op, "1-x\n2-x\n3:a\n4:b\n5-c\n");
        let (hsq, stq, osq) = stream_two(
            &[
                "--passthru".to_string(),
                "-v".to_string(),
                "-q".to_string(),
                "-m".to_string(),
                "1".to_string(),
                "x".to_string(),
            ],
            b"a\n",
            b"x\nb\nc\n",
        )
        .unwrap();
        assert!(
            hsq.matched
                && hsq.matched_lines == 1
                && passthru_opt_eq(stq.remaining, 0)
                && osq.is_empty()
        );
        let (hsnd, stnd, osnd) = stream_two(
            &[
                "--null-data".to_string(),
                "--passthru".to_string(),
                "-n".to_string(),
                "-v".to_string(),
                "-m".to_string(),
                "1".to_string(),
                "-I".to_string(),
                "x".to_string(),
            ],
            b"a\x00",
            b"x\x00b\x00c\x00",
        )
        .unwrap();
        assert!(hsnd.matched && hsnd.matched_lines == 1 && passthru_opt_eq(stnd.remaining, 0));
        let bsnd = osnd.as_bytes().to_vec();
        assert!(&bsnd[..] == want_nd);
    };
}

#[test]
fn p1_vimgrep_o_columns_and_offsets_follow_the_rewritten_line() {
    assert_eq!(
        whole_out(
            "aba\n",
            &t_opts(&[
                "--vimgrep".to_string(),
                "-o".to_string(),
                "-r".to_string(),
                "XX".to_string(),
                "a".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:1:XX\na.txt:1:4:XX\n"
    );
    assert_eq!(
        whole_out(
            "xabyab\n",
            &argv_opts(&[
                "-N".to_string(),
                "-r".to_string(),
                "$1".to_string(),
                "-o".to_string(),
                "-b".to_string(),
                "(a)b".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "a.txt:1:a\na.txt:3:a\n"
    );
    assert_eq!(
        whole_out(
            "aXbXc\n",
            &argv_opts(&[
                "-I".to_string(),
                "-o".to_string(),
                "-b".to_string(),
                "--column".to_string(),
                "-r".to_string(),
                "ZZZZ".to_string(),
                "X".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:2:1:ZZZZ\n1:7:6:ZZZZ\n"
    );
}

#[test]
fn p1_crlf_counts_a_final_on_an_unterminated_eof_line() {
    assert_eq!(
        whole_out(
            "a\r\nb",
            &argv_opts(&[
                "--crlf".to_string(),
                "--count-matches".to_string(),
                "-I".to_string(),
                "$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2\r\n"
    );
    assert_eq!(
        whole_out(
            "a\r\nb",
            &argv_opts(&[
                "--crlf".to_string(),
                "-c".to_string(),
                "-I".to_string(),
                "$".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2\r\n"
    );
    let j = whole_out(
        "a\r\nb",
        &argv_opts(&["--crlf".to_string(), "--json".to_string(), "$".to_string()]).unwrap(),
    )
    .unwrap();
    assert!(j.contains("\"matched_lines\":2"));
    assert!(j.contains("\"line_number\":2,\"absolute_offset\":3,\"submatches\":[]"));
    assert_eq!(text::count(&j, "\"type\":\"match\""), 2);
}

#[test]
fn p1_c_count_matches_count_a_match_inside_the_after_context_window() {
    assert_eq!(
        whole_out(
            "a\na\na\n",
            &argv_opts(&[
                "-I".to_string(),
                "-C".to_string(),
                "1".to_string(),
                "-c".to_string(),
                "-m".to_string(),
                "2".to_string(),
                "a".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "3\n"
    );
    assert_eq!(
        whole_out(
            "a\nx\na\nx\na\n",
            &argv_opts(&[
                "-I".to_string(),
                "-C".to_string(),
                "1".to_string(),
                "-c".to_string(),
                "-m".to_string(),
                "2".to_string(),
                "a".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2\n"
    );
    assert_eq!(
        whole_out(
            "a\na\na\n",
            &argv_opts(&[
                "-I".to_string(),
                "-A".to_string(),
                "2".to_string(),
                "-c".to_string(),
                "-m".to_string(),
                "1".to_string(),
                "a".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "3\n"
    );
    assert_eq!(
        whole_out(
            "a\na\na\n",
            &argv_opts(&[
                "-I".to_string(),
                "-B".to_string(),
                "1".to_string(),
                "-c".to_string(),
                "-m".to_string(),
                "2".to_string(),
                "a".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "2\n"
    );
    assert_eq!(
        whole_out(
            "a\na\na\n",
            &argv_opts(&[
                "-I".to_string(),
                "-C".to_string(),
                "1".to_string(),
                "--count-matches".to_string(),
                "-m".to_string(),
                "2".to_string(),
                "a".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "3\n"
    );
}

#[test]
fn p1_true_multiline_u_v_passthru_matches_rg_16_0_0() {
    let doc = "aa\na\nb\ncc\n".to_string();
    assert_eq!(
        whole_out(
            &doc,
            &argv_opts(&[
                "-U".to_string(),
                "-v".to_string(),
                "--passthru".to_string(),
                "-n".to_string(),
                "-I".to_string(),
                "a\\nb".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:aa\n2-a\n3-b\n4:cc\n"
    );
    assert_eq!(
        whole_out(
            &doc,
            &argv_opts(&[
                "-U".to_string(),
                "-v".to_string(),
                "--passthru".to_string(),
                "-o".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "a\\nb".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "aa\na\nb\ncc\n"
    );
    assert_eq!(
        whole_out(
            &doc,
            &argv_opts(&[
                "-U".to_string(),
                "-v".to_string(),
                "--passthru".to_string(),
                "-r".to_string(),
                "X".to_string(),
                "-I".to_string(),
                "-N".to_string(),
                "a\\nb".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "aa\na\nb\ncc\n"
    );
    let j = whole_out(
        &doc,
        &argv_opts(&[
            "-U".to_string(),
            "-v".to_string(),
            "--passthru".to_string(),
            "--json".to_string(),
            "a\\nb".to_string(),
        ])
        .unwrap(),
    )
    .unwrap();
    assert_eq!(text::count(&j, "\"type\":\"match\""), 2);
    assert_eq!(text::count(&j, "\"type\":\"context\""), 2);
    assert!(j.contains("\"matched_lines\":2,\"matches\":0"));
}

#[test]
fn homebrew_tap_36_mmap_no_mmap_parse_last_wins_and_the_run_settles_ripgrep_s_map_choice() {
    {
        assert!(matches!(
            parse_argv(&["x".to_string()]).unwrap().mmap,
            MmapMode::Auto
        ));
        assert!(matches!(
            parse_argv(&["--mmap".to_string(), "x".to_string()])
                .unwrap()
                .mmap,
            MmapMode::Always
        ));
        assert!(matches!(
            parse_argv(&[
                "--mmap".to_string(),
                "--no-mmap".to_string(),
                "x".to_string()
            ])
            .unwrap()
            .mmap,
            MmapMode::Never
        ));
        assert!(matches!(
            parse_argv(&[
                "--no-mmap".to_string(),
                "--mmap".to_string(),
                "x".to_string()
            ])
            .unwrap()
            .mmap,
            MmapMode::Always
        ));
        let root = os::temp_dir("/tmp", "b2_hgrep_n36_run").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        let file = named_put(&root, b"a.txt", b"needle\n").unwrap();
        let mut o = named_opts(MmapMode::Auto);
        o.roots = vec![file.clone()];
        // Linux (0) and Windows (2) map up to 10 named regular files; macOS (1) never maps.
        assert!(matches!(mmap_for_run(&o, 0), MmapMode::Always));
        assert!(matches!(mmap_for_run(&o, 2), MmapMode::Always));
        assert!(matches!(mmap_for_run(&o, 1), MmapMode::Never));
        o.mmap = MmapMode::Always;
        assert!(matches!(mmap_for_run(&o, 1), MmapMode::Never));
        o.mmap = MmapMode::Never;
        assert!(matches!(mmap_for_run(&o, 0), MmapMode::Never));
        // Default census: a directory, stdin, an 11th path or the implicit `.` turns maps off.
        o.mmap = MmapMode::Auto;
        o.roots = vec![file.clone(), path_bytes(root.as_bytes())];
        assert!(matches!(mmap_for_run(&o, 0), MmapMode::Never));
        o.roots = vec![path_bytes(b"-")];
        assert!(matches!(mmap_for_run(&o, 0), MmapMode::Never));
        o.roots = vec![
            file.clone(),
            file.clone(),
            file.clone(),
            file.clone(),
            file.clone(),
            file.clone(),
            file.clone(),
            file.clone(),
            file.clone(),
            file.clone(),
        ];
        assert!(matches!(mmap_for_run(&o, 0), MmapMode::Always));
        o.roots.push(file.clone());
        assert!(matches!(mmap_for_run(&o, 0), MmapMode::Never));
        o.implicit_root = true;
        o.roots = vec![path_bytes(b".")];
        assert!(matches!(mmap_for_run(&o, 0), MmapMode::Never));
    };
}

#[test]
fn homebrew_tap_36_a_mapped_stop_prints_owed_b_lines_and_counts_its_match_like_rg_stats() {
    {
        let _layers = layers(&["Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_n36_stop").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        // 6000 `filler NNNNNN` lines (84000 bytes), then the lines under test.
        let mut fill = Vec::new();
        for i in 1..6001 {
            fill.extend_from_slice("filler ".as_bytes());
            let mut digits = Vec::new();
            push_u64(&mut digits, i);
            for _k in digits.len()..6 {
                fill.push(48);
            }
            fill.extend_from_slice(&digits[..]);
            fill.push(NL);
        }
        let mut bm = fill.clone();
        bm.extend_from_slice(b"ctx_before_1\nctx_before_2\nneedle \x00 match\nneedle after\n");
        let bm_path = named_put(&root, b"bm.txt", &bm[..]).unwrap();
        let mut b2 = fill.clone();
        b2.extend_from_slice(b"pre line\nctx \x00 line\nneedle x\n");
        let b2_path = named_put(&root, b"b2.txt", &b2[..]).unwrap();
        let mut o = named_opts(MmapMode::Always);
        o.line_number = true;
        o.before = 2;
        // The NUL line matches: its two `-B` lines print, then the notice.
        let got_bm = named_search(&bm_path[..], &o).unwrap();
        let mut want_bm = Vec::new();
        want_bm.extend_from_slice(b"6001-ctx_before_1\n6002-ctx_before_2\n");
        let notice_bm = named_notice(84033);
        want_bm.extend_from_slice(&notice_bm[..]);
        assert!(got_bm[..] == want_bm[..]);
        // The NUL line is `-B` context of the next match: the owed line before it prints, no
        // match ever did, so no notice and no match.
        let (hit_b2, got_b2) = named_hit(&b2_path[..], &o).unwrap();
        assert!(!hit_b2.matched);
        assert!(&got_b2[..] == b"6001-pre line\n");
        // `--stats`: a mapped stop counts the NUL match line and searches up to its NUL; the
        // read buffer counts its first match too and searches up to the buffer's start.
        let body = named_late2();
        let late2 = named_put(&root, b"late2.txt", &body[..]).unwrap();
        let mut st_map = named_opts(MmapMode::Always);
        st_map.stats = true;
        let (hit_map, _out_map) = named_hit(&late2[..], &st_map).unwrap();
        assert!(hit_map.matched_lines == 10001 && hit_map.searched == 118901);
        let mut st_read = named_opts(MmapMode::Never);
        st_read.stats = true;
        let (hit_read, _out_read) = named_hit(&late2[..], &st_read).unwrap();
        assert!(hit_read.matched_lines == 5554 && hit_read.searched == 65529);
    };
}

#[test]
fn push_path_styled_percent_encodes_esc_bel_c1_and_uri_unsafe_bytes_in_osc_8_urls() {
    let opts = t_opts(&[
        "--color".to_string(),
        "always".to_string(),
        "--hyperlink-format".to_string(),
        "default".to_string(),
        "needle".to_string(),
    ])
    .unwrap();
    let fmt = fmt_for(&opts, true);
    // Path containing ESC (0x1b), BEL (0x07), ST (0x1b 0x5c), C1 CSI (0x9b), space, #, ?, %.
    let bad: Vec<u8> = vec![
        b'.', b'/', b'b', b'a', b'd', 0x1B, 0x5C, b'x', 0x07, b'y', 0x9B, b' ', b'#', b'?', b'%',
        b'.', b't', b'x', b't',
    ];
    let mut out = Vec::new();
    push_path_styled(&mut out, &bad[..], fmt);
    let raw = &out[..];
    // Extract the OSC-8 URL between `\x1b]8;;file://` and the first `\x1b\\` terminator.
    let prefix = "\x1b]8;;file://".to_string();
    assert!(raw.len() > prefix.len());
    assert!(&raw[..prefix.len()] == prefix.as_bytes());
    let mut end_url = prefix.len();
    while end_url + 1 < raw.len() {
        if raw[end_url] == 0x1B && raw[end_url + 1] == 0x5C {
            break;
        }
        end_url += 1;
    }
    assert!(end_url + 1 < raw.len());
    let url = to_str(&raw[prefix.len()..end_url]).unwrap();
    // Windows reads `\` as a path separator and links it as `/`; elsewhere 0x5C is a name byte.
    let want = if os::target_os() == 2 {
        "./bad%1B/x%07y%9B%20%23%3F%25.txt".to_string()
    } else {
        "./bad%1B%5Cx%07y%9B%20%23%3F%25.txt".to_string()
    };
    assert_eq!(url, want);
    // Every byte inside the OSC-8 URL must be printable ASCII (no C0/ESC/BEL/DEL/C1).
    for b in &raw[prefix.len()..end_url] {
        assert!(*b >= 0x21 && *b <= 0x7E);
    }
}

#[test]
fn hyperlink_value_allowlist_and_q_with_stats_json_summary_behavior() {
    assert!(HELP_TEXT.contains("  -q, --quiet                 Suppress match/path output; exit 0 on first match (--stats/--json\n                              scan all and print summary unless -m 0 or zero total patterns from\n                              -f without -v; --files --stats still scans and prints no summary)\n"));
    assert!(matches!(
        hyperlink_value("none").unwrap(),
        HyperlinkFormat::None
    ));
    for fmt in &[
        "default".to_string(),
        "file".to_string(),
        "grep+".to_string(),
        "kitty".to_string(),
        "vscode".to_string(),
        "vscode-insiders".to_string(),
        "file://localhost/tmp".to_string(),
        "file://".to_string(),
    ] {
        assert!(matches!(
            hyperlink_value(fmt).unwrap(),
            HyperlinkFormat::Default
        ));
    }
    for bad in &[
        String::new(),
        "unknown".to_string(),
        "always".to_string(),
        "vscode://file/{path}:{line}".to_string(),
        "http://example.com".to_string(),
    ] {
        let bad_ok = match (|| -> Result<bool, Fault> {
            let _fmt = hyperlink_value(bad)?;
            Ok(false)
        })() {
            Ok(v) => v,
            Err(Fault::Usage { .. }) => true,
            Err(e) => panic!("{e:?}"),
        };
        assert!(bad_ok);
    }
    {
        let _layers = layers(&["FakePipe", "Tasks.Deterministic"]);
        let root = os::temp_dir("/tmp", "b2_hgrep_quiet_sum").unwrap();
        let _later = Defer(|| {
            t_cleanup(&root);
        });
        sys::Fs::write(
            &t_host_join(&root, "a.txt"),
            "needle one\nneedle two\n".as_bytes(),
        )
        .unwrap();
        sys::Fs::write(&t_host_join(&root, "b.txt"), "plain\n".as_bytes()).unwrap();
        sys::Fs::make_dir_all(&t_host_join(&root, "sub")).unwrap();
        sys::Fs::write(
            &t_host_join(&t_host_join(&root, "sub"), "c.txt"),
            "needle three\n".as_bytes(),
        )
        .unwrap();
        let o_q = argv_opts(&[
            "--no-ignore".to_string(),
            "--sort=path".to_string(),
            "-q".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        let (mq, eq, tq, out_q) = run_par_dir(&root, &o_q, false, 1).unwrap();
        // stop_on_match() skips sorting and 2 of 3 files match, so stopping on first match searches at most 2 files.
        assert!(mq && !eq && out_q.is_empty() && tq.matched_files == 1 && tq.searches <= 2);
        let o_q2 = argv_opts(&[
            "--no-ignore".to_string(),
            "-q".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        let (mq2, eq2, _, out_q2) = run_par_dir(&root, &o_q2, false, 2).unwrap();
        assert!(mq2 && !eq2 && out_q2.is_empty());
        let mut s_q = Vec::new();
        push_run_summary(&mut s_q, &o_q, tq, 1000);
        assert_eq!(s_q.len(), 0);
        let o_qs = argv_opts(&[
            "--no-ignore".to_string(),
            "--sort=path".to_string(),
            "-q".to_string(),
            "--stats".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        let (mqs, eqs, tqs, out_qs) = run_par_dir(&root, &o_qs, false, 1).unwrap();
        assert!(
            mqs && !eqs
                && out_qs.is_empty()
                && tqs.searches == 3
                && tqs.matched_files == 2
                && tqs.lines == 3
                && tqs.matches == 3
        );
        let o_qs2 = argv_opts(&[
            "--no-ignore".to_string(),
            "-q".to_string(),
            "--stats".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        let (mqp, eqp, tqp, out_qp) = run_par_dir(&root, &o_qs2, false, 2).unwrap();
        assert!(
            mqp && !eqp
                && out_qp.is_empty()
                && tqp.searches == 3
                && tqp.matched_files == 2
                && tqp.lines == 3
                && tqp.matches == 3
        );
        let mut s_stats = Vec::new();
        push_run_summary(&mut s_stats, &o_qs, tqs, 1000);
        let stats_txt = from_utf8_lossy(&s_stats[..]);
        assert!(stats_txt.contains("2 files contained matches"));
        assert!(stats_txt.contains("3 files searched"));
        assert!(stats_txt.contains("3 matched lines"));
        assert!(stats_txt.contains("3 matches"));
        let o_qj = argv_opts(&[
            "--no-ignore".to_string(),
            "--sort=path".to_string(),
            "-q".to_string(),
            "--json".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        let (mqj1, eqj1, tqj, out_qj1) = run_par_dir(&root, &o_qj, false, 1).unwrap();
        assert!(
            mqj1 && !eqj1
                && out_qj1.is_empty()
                && tqj.searches == 3
                && tqj.matched_files == 2
                && tqj.lines == 3
                && tqj.matches == 3
        );
        let o_qj2 = argv_opts(&[
            "--no-ignore".to_string(),
            "-q".to_string(),
            "--json".to_string(),
            "needle".to_string(),
        ])
        .unwrap();
        let (mqj2, eqj2, tqj2, out_qj2) = run_par_dir(&root, &o_qj2, false, 2).unwrap();
        assert!(
            mqj2 && !eqj2
                && out_qj2.is_empty()
                && tqj2.searches == 3
                && tqj2.matched_files == 2
                && tqj2.lines == 3
                && tqj2.matches == 3
        );
        let mut s_json = Vec::new();
        push_run_summary(&mut s_json, &o_qj, tqj, 1000);
        let json_txt = from_utf8_lossy(&s_json[..]);
        assert!(json_txt.contains("\"type\":\"summary\""));
        assert!(json_txt.contains("\"searches\":3"));
        assert!(json_txt.contains("\"searches_with_match\":2"));
        assert!(json_txt.contains("\"matched_lines\":3"));
        assert!(json_txt.contains("\"matches\":3"));
        let o_qfs = argv_opts(&[
            "--no-ignore".to_string(),
            "-q".to_string(),
            "--files".to_string(),
            "--stats".to_string(),
            root.clone(),
        ])
        .unwrap();
        assert!(!o_qfs.stop_on_match());
        let (mqfs, eqfs, _, out_qfs) = run_par_dir(&root, &o_qfs, false, 1).unwrap();
        assert!(mqfs && !eqfs && out_qfs.is_empty());
        let mut s_qfs = Vec::new();
        push_run_summary(&mut s_qfs, &o_qfs, Totals::default(), 1000);
        assert_eq!(s_qfs.len(), 0);
    };
}

#[test]
fn multiline_crlf_zero_span_fallback_terminators_and_vimgrep_ansi_clamp_match_ripgrep() {
    // 1. Zero-span after-`-m` tail fallback preserves existing LF under --crlf (for --vimgrep,
    //    -o, --column, -r, and --color always), matching ripgrep 16.0.0, while appending CRLF at EOF
    //    when the trailing line has no terminator.
    let lf_data = "import a\nimport b\n".to_string();
    let env = OutputEnv {
        stdout_tty: false,
        single_file: true,
        sole_stdin: false,
    };
    let mut o_vim = argv_opts(&[
        "-U".to_string(),
        "--crlf".to_string(),
        "--vimgrep".to_string(),
        "-m1".to_string(),
        "-A1".to_string(),
        "\\Aimport".to_string(),
    ])
    .unwrap();
    apply_output_defaults(&mut o_vim, env);
    assert_eq!(
        whole_out(&lf_data, &o_vim).unwrap(),
        "a.txt:1:1:import a\r\na.txt:2:import b\n"
    );
    assert_eq!(
        whole_out(
            &lf_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "--crlf".to_string(),
                "-o".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "\\Aimport".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "import\r\nimport b\n"
    );
    assert_eq!(
        whole_out(
            &lf_data,
            &argv_opts(&[
                "-I".to_string(),
                "-U".to_string(),
                "--crlf".to_string(),
                "--column".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "\\Aimport".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:1:import a\r\n2:import b\n"
    );
    assert_eq!(
        whole_out_color(
            &lf_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "--crlf".to_string(),
                "--color".to_string(),
                "always".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "\\Aimport".to_string()
            ])
            .unwrap(),
            true
        )
        .unwrap(),
        "\x1b[0m\x1b[1m\x1b[31mimport\x1b[0m a\r\nimport b\n"
    );
    assert_eq!(
        whole_out(
            &lf_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "--crlf".to_string(),
                "-r".to_string(),
                "X".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "\\Aimport".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "X a\r\nimport b\n"
    );
    let no_nl = "import a\nimport b".to_string();
    assert_eq!(
        whole_out(&no_nl, &o_vim).unwrap(),
        "a.txt:1:1:import a\r\na.txt:2:import b\r\n"
    );
    assert_eq!(
        whole_out(
            &no_nl,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "--crlf".to_string(),
                "-o".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "\\Aimport".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "import\r\nimport b\r\n"
    );
    assert_eq!(
        whole_out(
            &no_nl,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "--crlf".to_string(),
                "-r".to_string(),
                "X".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "\\Aimport".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "X a\r\nimport b\r\n"
    );
    assert_eq!(
        whole_out(
            "import a\r\nimport b\r\n",
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "--crlf".to_string(),
                "-r".to_string(),
                "X".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "\\Aimport".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "X a\r\nimport b\r\n"
    );
    // When the tail line has a real submatch, both -o and --vimgrep still emit CRLF;
    // when a single block spans an empty middle line, every line in the block emits CRLF.
    assert_eq!(
        whole_out(
            &lf_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "--crlf".to_string(),
                "-o".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "\\Aimport|import b".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "import\r\nimport b\r\n"
    );
    assert_eq!(
        whole_out(
            &lf_data,
            &argv_opts(&[
                "-I".to_string(),
                "-N".to_string(),
                "-U".to_string(),
                "--crlf".to_string(),
                "-r".to_string(),
                "X".to_string(),
                "-m1".to_string(),
                "-A1".to_string(),
                "\\Aimport|import b".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "X a\r\nX\r\n"
    );
    assert_eq!(
        whole_out(
            "a\n\nc\n",
            &argv_opts(&[
                "-I".to_string(),
                "-U".to_string(),
                "--crlf".to_string(),
                "--column".to_string(),
                "a\\n\\nc".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:1:a\r\n2:1:\r\n3:1:c\r\n"
    );
    assert_eq!(
        whole_out(
            "a\nb\n",
            &argv_opts(&[
                "-I".to_string(),
                "-U".to_string(),
                "--crlf".to_string(),
                "--column".to_string(),
                "-v".to_string(),
                "z".to_string()
            ])
            .unwrap()
        )
        .unwrap(),
        "1:a\n2:b\n"
    );
    // 2. --vimgrep --crlf --color always clamps rel_hi to crlf_text_end so spans crossing CR
    //    keep their ANSI highlight, while matches starting at CR or LF stay unhighlighted with
    //    their 1-based column preserved.
    let crlf_data = "foo\r\nbar\r\n".to_string();
    let mut o_vcol = argv_opts(&[
        "-I".to_string(),
        "-U".to_string(),
        "--crlf".to_string(),
        "--vimgrep".to_string(),
        "--color".to_string(),
        "always".to_string(),
        "foo\\s+bar".to_string(),
    ])
    .unwrap();
    apply_output_defaults(&mut o_vcol, env);
    assert_eq!(
        whole_out_color(&crlf_data, &o_vcol, true).unwrap(),
        "\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m1\x1b[0m:\x1b[0m\x1b[1m\x1b[31mfoo\x1b[0m\r\n"
    );
    let mut o_vcol2 = argv_opts(&[
        "-I".to_string(),
        "-U".to_string(),
        "--crlf".to_string(),
        "--vimgrep".to_string(),
        "--color".to_string(),
        "always".to_string(),
        "foo\\r\\nbar".to_string(),
    ])
    .unwrap();
    apply_output_defaults(&mut o_vcol2, env);
    assert_eq!(
        whole_out_color(&crlf_data, &o_vcol2, true).unwrap(),
        "\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m1\x1b[0m:\x1b[0m\x1b[1m\x1b[31mfoo\x1b[0m\r\n"
    );
    let mut o_vpart = argv_opts(&[
        "-I".to_string(),
        "-U".to_string(),
        "--crlf".to_string(),
        "--vimgrep".to_string(),
        "--color".to_string(),
        "always".to_string(),
        "o\\r\\nb".to_string(),
    ])
    .unwrap();
    apply_output_defaults(&mut o_vpart, env);
    assert_eq!(
        whole_out_color(&crlf_data, &o_vpart, true).unwrap(),
        "\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m3\x1b[0m:fo\x1b[0m\x1b[1m\x1b[31mo\x1b[0m\r\n"
    );
    let mut o_vcr = argv_opts(&[
        "-I".to_string(),
        "-U".to_string(),
        "--crlf".to_string(),
        "--vimgrep".to_string(),
        "--color".to_string(),
        "always".to_string(),
        "\\r\\n".to_string(),
    ])
    .unwrap();
    apply_output_defaults(&mut o_vcr, env);
    assert_eq!(
        whole_out_color(&crlf_data, &o_vcr, true).unwrap(),
        "\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m4\x1b[0m:foo\r\n\x1b[0m\x1b[32m2\x1b[0m:\x1b[0m4\x1b[0m:bar\r\n"
    );
    let mut o_vlf = argv_opts(&[
        "-I".to_string(),
        "-U".to_string(),
        "--crlf".to_string(),
        "--vimgrep".to_string(),
        "--color".to_string(),
        "always".to_string(),
        "\\n".to_string(),
    ])
    .unwrap();
    apply_output_defaults(&mut o_vlf, env);
    assert_eq!(
        whole_out_color(&crlf_data, &o_vlf, true).unwrap(),
        "\x1b[0m\x1b[32m1\x1b[0m:\x1b[0m5\x1b[0m:foo\r\n\x1b[0m\x1b[32m2\x1b[0m:\x1b[0m5\x1b[0m:bar\r\n"
    );
}
