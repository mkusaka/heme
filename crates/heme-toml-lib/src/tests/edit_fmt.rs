//! `pkg/toml/edit_fmt_tests.blood`.
#[allow(unused_imports)]
use crate::tests_cst_path::*;
#[allow(unused_imports)]
use crate::tests_rules::*;
#[allow(unused_imports)]
use crate::tests_toml::*;
use crate::*;

// ── Comment-preserving --set tests ──────────────────────────────────────────────────────────
#[test]
fn set_replaces_scalar_in_place_while_preserving_key_formatting_spaces_and_inline_comments_byte_for_byte()
 {
    rt::testing::check(|| {
        let src: Str = Str::lit(
            "# Top file header\nname   =   \"old\"   # keep this comment!\ncount = 1 # untouched\n\n# Section doc\n[server] # server inline\n  host = \"127.0.0.1\" # bind addr\n  port = 8080 # default port\n",
        );
        let out1: Str = set_value(&src, "name", "\"new\"")?;
        assert_eq!(
            &*out1,
            "# Top file header\nname   =   \"new\"   # keep this comment!\ncount = 1 # untouched\n\n# Section doc\n[server] # server inline\n  host = \"127.0.0.1\" # bind addr\n  port = 8080 # default port\n"
        );
        let out2: Str = set_value(&out1, "server.port", "9090")?;
        assert_eq!(
            &*out2,
            "# Top file header\nname   =   \"new\"   # keep this comment!\ncount = 1 # untouched\n\n# Section doc\n[server] # server inline\n  host = \"127.0.0.1\" # bind addr\n  port = 9090 # default port\n"
        );
        Ok(())
    });
}

#[test]
fn set_inserts_cleanly_into_existing_table_matching_indentation_before_trailing_blank_lines_and_next_table()
 {
    rt::testing::check(|| {
        let src: Str = Str::lit(
            "# Header\n[server]\n  host = \"localhost\" # keep\n  port = 8080\n\n# DB section\n[db]\nurl = \"sqlite://test\"\n",
        );
        let out: Str = set_value(&src, "server.timeout", "30")?;
        assert_eq!(
            &*out,
            "# Header\n[server]\n  host = \"localhost\" # keep\n  port = 8080\n  timeout = 30\n\n# DB section\n[db]\nurl = \"sqlite://test\"\n"
        );
        Ok(())
    });
}

#[test]
fn set_inserts_root_key_before_first_table_section_and_handles_empty_comment_only_files() {
    rt::testing::check(|| {
        let with_tbl: Str = Str::lit("# File header\n\n[server]\nhost = \"localhost\"\n");
        let out1: Str = set_value(&with_tbl, "version", "2")?;
        assert_eq!(
            &*out1,
            "# File header\n\nversion = 2\n\n[server]\nhost = \"localhost\"\n"
        );
        assert!(matches!(
            Value::query(parse(&out1)?, "version")?,
            Some(Value::Int(2))
        ));
        assert!(
            matches!(&mut Value::query(parse(&out1)?, "server.host")?, Some(Value::Str(s)) if s == "localhost")
        );
        assert_eq!(&*set_value("", "a", "1")?, "a = 1\n");
        assert_eq!(
            &*set_value("# only comment\n", "a", "1")?,
            "# only comment\na = 1\n"
        );
        assert_eq!(&*set_value("x = 1", "y", "2")?, "x = 1\ny = 2\n");
        Ok(())
    });
}

#[test]
fn set_creates_new_a_b_section_when_missing_and_extends_dotted_table_inside_existing_section() {
    rt::testing::check(|| {
        let src: Str = Str::lit("# config\nname = \"app\"\n");
        let out1: Str = set_value(&src, "server.tls.enabled", "true")?;
        assert_eq!(
            &*out1,
            "# config\nname = \"app\"\n\n[server.tls]\nenabled = true\n"
        );
        // When a table was created via dotted key in [a], inserting a sibling must use dotted key too!
        let dotted: Str = Str::lit("[a]\nb.x = 1 # keep\n");
        let out2: Str = set_value(&dotted, "a.b.y", "2")?;
        assert_eq!(&*out2, "[a]\nb.x = 1 # keep\nb.y = 2\n");
        assert!(matches!(
            Value::query(parse(&out2)?, "a.b.x")?,
            Some(Value::Int(1))
        ));
        assert!(matches!(
            Value::query(parse(&out2)?, "a.b.y")?,
            Some(Value::Int(2))
        ));
        Ok(())
    });
}

#[test]
fn set_updates_and_inserts_inside_arrays_inline_tables_and_array_of_tables_preserving_comments() {
    rt::testing::check(|| {
        // Multiline array with inline comments
        let arr_src: Str = Str::lit(
            "tags = [\n  \"alpha\", # first\n  \"beta\", # second\n  \"gamma\", # third\n]\n",
        );
        let a1: Str = set_value(&arr_src, "tags[1]", "\"BETA\"")?;
        assert_eq!(
            &*a1,
            "tags = [\n  \"alpha\", # first\n  \"BETA\", # second\n  \"gamma\", # third\n]\n"
        );
        let a2: Str = set_value(&a1, "tags[-1]", "\"GAMMA\"")?;
        assert_eq!(
            &*a2,
            "tags = [\n  \"alpha\", # first\n  \"BETA\", # second\n  \"GAMMA\", # third\n]\n"
        );
        // Inline table update & insert (single-line, empty, TOML 1.1 multiline)
        let it_src: Str = Str::lit("pt = { x = 1, y = 2 } # coords\nempty = {}\n");
        let it1: Str = set_value(&it_src, "pt.x", "10")?;
        assert_eq!(&*it1, "pt = { x = 10, y = 2 } # coords\nempty = {}\n");
        let it2: Str = set_value(&it1, "pt.z", "30")?;
        assert_eq!(
            &*it2,
            "pt = { x = 10, y = 2, z = 30 } # coords\nempty = {}\n"
        );
        let it3: Str = set_value(&it2, "empty.k", "\"v\"")?;
        assert_eq!(
            &*it3,
            "pt = { x = 10, y = 2, z = 30 } # coords\nempty = { k = \"v\" }\n"
        );
        // TOML 1.1 multiline inline table without trailing comma + inline comment!
        let ml_it: Str = Str::lit("cfg = {\n  a = 1 # keep a\n}\n");
        let ml_out: Str = set_value(&ml_it, "cfg.b", "2")?;
        assert_eq!(&*ml_out, "cfg = {\n  a = 1, # keep a\n  b = 2,\n}\n");
        assert!(matches!(
            Value::query(parse(&ml_out)?, "cfg.a")?,
            Some(Value::Int(1))
        ));
        assert!(matches!(
            Value::query(parse(&ml_out)?, "cfg.b")?,
            Some(Value::Int(2))
        ));
        // [[array_of_tables]] update and nested subtable insert!
        let aot: Str =
            Str::lit("[[bin]]\nname = \"first\" # bin 0\n\n[[bin]]\nname = \"second\" # bin 1\n");
        let aot1: Str = set_value(&aot, "bin[1].name", "\"two\"")?;
        assert_eq!(
            &*aot1,
            "[[bin]]\nname = \"first\" # bin 0\n\n[[bin]]\nname = \"two\" # bin 1\n"
        );
        let aot2: Str = set_value(&aot1, "bin[0].meta.tag", "\"v1\"")?;
        assert_eq!(
            &*aot2,
            "[[bin]]\nname = \"first\" # bin 0\n\n[bin.meta]\ntag = \"v1\"\n\n[[bin]]\nname = \"two\" # bin 1\n"
        );
        let aot_crlf: Str =
            Str::lit("[[bin]]\r\nname = \"first\"\r\n\r\n[[bin]]\r\nname = \"second\"\r\n");
        let aot_crlf2: Str = set_value(&aot_crlf, "bin[0].meta.tag", "\"v1\"")?;
        assert_eq!(
            &*aot_crlf2,
            "[[bin]]\r\nname = \"first\"\r\n\r\n[bin.meta]\r\ntag = \"v1\"\r\n\r\n[[bin]]\r\nname = \"second\"\r\n"
        );
        let parsed: Value = parse(&aot2)?;
        assert!(
            matches!(&mut Value::query(parsed.clone(), "bin[0].meta.tag")?, Some(Value::Str(tag)) if tag == "v1")
        );
        assert!(matches!(Value::query(parsed, "bin[1].meta.tag")?, None));
        Ok(())
    });
}

#[test]
fn set_rejects_type_conflicts_out_of_bounds_indices_invalid_values_and_toml_1_0_violations() {
    rt::testing::check(|| {
        // Traversing through scalar
        let c1: bool = match 'try_1: {
            let _ = match set_value("a = 1\n", "a.b", "2") {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(EditError::Conflict { .. }) => true,
            Err(EditError::Parse(..) | EditError::NotFound(..)) => false,
        };
        assert!(c1);
        // Out-of-bounds array index
        let c2: bool = match 'try_2: {
            let _ = match set_value("a = [1, 2]\n", "a[5]", "3") {
                Ok(v) => v,
                Err(e) => break 'try_2 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(EditError::Conflict { .. }) => true,
            Err(EditError::Parse(..) | EditError::NotFound(..)) => false,
        };
        assert!(c2);
        // Non-integer key on array
        let c3: bool = match 'try_3: {
            let _ = match set_value("a = [1, 2]\n", "a.foo", "3") {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(EditError::Conflict { .. }) => true,
            Err(EditError::Parse(..) | EditError::NotFound(..)) => false,
        };
        assert!(c3);
        // Indexing inline table as array
        let c4: bool = match 'try_4: {
            let _ = match set_value("a = { x = 1 }\n", "a[0]", "2") {
                Ok(v) => v,
                Err(e) => break 'try_4 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(EditError::Conflict { .. }) => true,
            Err(EditError::Parse(..) | EditError::NotFound(..)) => false,
        };
        assert!(c4);
        // Injected extra statement in value
        let p1: bool = match 'try_5: {
            let _ = match set_value("a = 1\n", "a", "2\nb = 3") {
                Ok(v) => v,
                Err(e) => break 'try_5 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(EditError::Parse(..)) => true,
            Err(EditError::Conflict { .. } | EditError::NotFound(..)) => false,
        };
        assert!(p1);
        // TOML 1.1 value rejected under TOML 1.0
        let p2: bool = match 'try_6: {
            let _ = match set_value_with("a = 1\n", "a", "07:32", Spec::V1_0) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(EditError::Parse(..)) => true,
            Err(EditError::Conflict { .. } | EditError::NotFound(..)) => false,
        };
        assert!(p2);
        Ok(())
    });
}

// ── Comment-preserving --del tests ──────────────────────────────────────────────────────────
#[test]
fn del_removes_top_level_and_table_keys_cleanly_while_preserving_comments_on_other_entries() {
    rt::testing::check(|| {
        let src: Str = Str::lit(
            "# Header\nfirst = 1 # keep 1\nsecond = 2 # del 2\n# comment for third\nthird = 3 # keep 3\n",
        );
        let out: Str = delete_path(&src, "second")?;
        assert_eq!(
            &*out,
            "# Header\nfirst = 1 # keep 1\n# comment for third\nthird = 3 # keep 3\n"
        );
        // Deleting an entry sitting between two blank lines does not leave a double blank line.
        let spaced: Str = Str::lit("a = 1\n\nb = 2\n\nc = 3\n");
        assert_eq!(&*delete_path(&spaced, "b")?, "a = 1\n\nc = 3\n");
        Ok(())
    });
}

#[test]
fn del_removes_entire_table_subtables_and_specific_array_of_tables_elements_cleanly() {
    rt::testing::check(|| {
        let src: Str = Str::lit(
            "[a]\nx = 1\n\n# b doc\n[b]\ny = 2\n\n[b.sub]\nz = 3\n\n# c doc\n[c]\nw = 4\n",
        );
        let out: Str = delete_path(&src, "b")?;
        assert_eq!(&*out, "[a]\nx = 1\n\n# c doc\n[c]\nw = 4\n");
        // Trailing section deletion trims its preceding blank separator.
        let tail_del: Str = delete_path("[a]\nx = 1\n\n[b]\ny = 2\n", "b")?;
        assert_eq!(&*tail_del, "[a]\nx = 1\n");
        // Delete single element of [[items]] while keeping siblings intact.
        let aot: Str = Str::lit(
            "[[items]]\nid = 0\n\n[[items]]\nid = 1\n[items.meta]\ntag = \"mid\"\n\n[[items]]\nid = 2\n",
        );
        let aot_del: Str = delete_path(&aot, "items[1]")?;
        assert_eq!(
            &*encode_json(&parse(&aot_del)?, false),
            "{\"items\":[{\"id\":0},{\"id\":2}]}"
        );
        // Missing path fails with NotFound unless if_exists is true.
        let nf: bool = match 'try_7: {
            let _ = match delete_path("a = 1\n", "missing") {
                Ok(v) => v,
                Err(e) => break 'try_7 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(EditError::NotFound(..)) => true,
            Err(EditError::Parse(..) | EditError::Conflict { .. }) => false,
        };
        assert!(nf);
        assert_eq!(
            &*delete_path_with("a = 1\n", "missing", true, Spec::V1_1)?,
            "a = 1\n"
        );
        Ok(())
    });
}

// ── Comment-preserving canonical fmt tests ──────────────────────────────────────────────────
#[test]
fn format_handles_empty_whitespace_only_comment_only_indent_4_and_sort_keys_with_aot() {
    rt::testing::check(|| {
        assert_eq!(&*format("")?, "");
        assert_eq!(&*format("   \n\t\n")?, "");
        assert_eq!(&*format("# hello   \n\n")?, "# hello\n");
        let nested: Str = Str::lit("arr = [\n1,\n[\n2,\n],\n]\n");
        let ind4: Str = format_with(
            &nested,
            FmtOptions {
                indent: 4,
                sort_keys: false,
                spec: Spec::V1_1,
            },
        )?;
        assert_eq!(&*ind4, "arr = [\n    1,\n    [\n        2,\n    ],\n]\n");
        assert_eq!(
            &*format_with(
                &ind4,
                FmtOptions {
                    indent: 4,
                    sort_keys: false,
                    spec: Spec::V1_1
                }
            )?,
            &*ind4
        );
        // --sort-keys sorts entries (with attached comments), inline tables, and plain tables
        // while keeping [[items]] order and [items.sub] attached to the right item!
        let unsorted: Str = Str::lit(
            "# File header\n\n# z doc\nz = { b = 2, a = 1 }\n# a doc\na = 1\n\n[zebra]\nk = 1\n\n[[items]]\nname = \"first\"\n[items.meta]\nz = 2\na = 1\n\n[[items]]\nname = \"second\"\n[items.meta]\ny = 3\n\n[alpha]\nk = 2\n",
        );
        let sorted: Str = format_with(
            &unsorted,
            FmtOptions {
                indent: 2,
                sort_keys: true,
                spec: Spec::V1_1,
            },
        )?;
        assert_eq!(
            &*format_with(
                &sorted,
                FmtOptions {
                    indent: 2,
                    sort_keys: true,
                    spec: Spec::V1_1
                }
            )?,
            &*sorted
        );
        assert!(sorted.contains("# a doc\na = 1\n# z doc\nz = { a = 1, b = 2 }"));
        // Verify semantic invariance on [[items]] order & subtables!
        let p0: Value = parse(&unsorted)?;
        let p1: Value = parse(&sorted)?;
        assert!(
            matches!(&mut Value::query(p1.clone(), "items[0].name")?, Some(Value::Str(n0)) if n0 == "first")
        );
        assert!(matches!(
            Value::query(p1.clone(), "items[0].meta.a")?,
            Some(Value::Int(1))
        ));
        assert!(
            matches!(&mut Value::query(p1.clone(), "items[1].name")?, Some(Value::Str(n1)) if n1 == "second")
        );
        assert!(matches!(
            Value::query(p1.clone(), "items[1].meta.y")?,
            Some(Value::Int(3))
        ));
        assert_eq!(
            &*encode_json(
                &Value::query(p0, "alpha.k")?.unwrap_or_else(|| Value::Bool(false)),
                false
            ),
            &*encode_json(
                &Value::query(p1, "alpha.k")?.unwrap_or_else(|| Value::Bool(false)),
                false
            )
        );
        Ok(())
    });
}

// ── Regression: multiline containers, sorted header paragraphs, CRLF error offsets ──────────
#[test]
fn set_inserts_inside_a_multiline_inline_table_whose_closing_brace_shares_the_last_entry_s_line() {
    rt::testing::check(|| {
        // Nested: the new key must land in `outer.inner`, never as a sibling in `outer`.
        let nested: Str = Str::lit("outer = {\n  inner = {\n    a = 1 },\n}\n");
        let n1: Str = set_value(&nested, "outer.inner.b", "2")?;
        assert_eq!(
            &*n1,
            "outer = {\n  inner = {\n    a = 1,\n    b = 2,\n  },\n}\n"
        );
        let p1: Value = parse(&n1)?;
        assert!(matches!(
            Value::query(p1.clone(), "outer.inner.a")?,
            Some(Value::Int(1))
        ));
        assert!(matches!(
            Value::query(p1.clone(), "outer.inner.b")?,
            Some(Value::Int(2))
        ));
        assert!(matches!(Value::query(p1, "outer.b")?, None));
        // Top level, with and without a trailing comma before `}`.
        assert_eq!(
            &*set_value("t = {\n  a = 1 }\n", "t.b", "2")?,
            "t = {\n  a = 1,\n  b = 2,\n}\n"
        );
        assert_eq!(
            &*set_value("t = {\n  a = 1, }\n", "t.b", "2")?,
            "t = {\n  a = 1,\n  b = 2,\n}\n"
        );
        // CRLF keeps CRLF on both new lines.
        assert_eq!(
            &*set_value("t = {\r\n  a = 1 }\r\n", "t.b", "2")?,
            "t = {\r\n  a = 1,\r\n  b = 2,\r\n}\r\n"
        );
        // First entry on the `{` line, last entry sharing the `}` line.
        assert_eq!(
            &*set_value("t = { a = 1,\n  b = 2 }\n", "t.c", "3")?,
            "t = { a = 1,\n  b = 2,\n  c = 3,\n}\n"
        );
        Ok(())
    });
}

#[test]
fn del_in_multiline_arrays_and_inline_tables_keeps_sibling_and_standalone_comments() {
    rt::testing::check(|| {
        // Last element sharing its line with the closing delimiter.
        let last_arr: Str =
            Str::lit("arr = [\n  1, # keep comment on 1\n  # keep standalone comment\n  2]\n");
        assert_eq!(
            &*delete_path(&last_arr, "arr[1]")?,
            "arr = [\n  1, # keep comment on 1\n  # keep standalone comment\n]\n"
        );
        let last_tbl: Str = Str::lit("t = {\n  a = 1, # keep a\n  # keep standalone\n  b = 2}\n");
        assert_eq!(
            &*delete_path(&last_tbl, "t.b")?,
            "t = {\n  a = 1, # keep a\n  # keep standalone\n}\n"
        );
        // First element sharing its line with the opening delimiter.
        assert_eq!(
            &*delete_path("arr = [1,\n  # comment on 2\n  2,\n]\n", "arr[0]")?,
            "arr = [\n  # comment on 2\n  2,\n]\n"
        );
        assert_eq!(
            &*delete_path("t = {a = 1,\n  # about b\n  b = 2,\n}\n", "t.a")?,
            "t = {\n  # about b\n  b = 2,\n}\n"
        );
        // Comments between a value and its comma survive, for a sole element and for a first element.
        assert_eq!(
            &*delete_path("arr = [\n  1\n  # keep\n  ,\n]\n", "arr[0]")?,
            "arr = [\n  # keep\n]\n"
        );
        assert_eq!(
            &*delete_path("arr = [\n  1\n  # keep\n  , 2,\n]\n", "arr[0]")?,
            "arr = [\n  # keep\n  2,\n]\n"
        );
        // Last element on the previous comma's line takes that comma and its own comment with it.
        assert_eq!(
            &*delete_path("arr = [\n  1, 2 # two\n]\n", "arr[1]")?,
            "arr = [\n  1\n]\n"
        );
        Ok(())
    });
}

#[test]
fn format_with_sort_keys_keeps_every_header_comment_paragraph_above_the_sorted_entries() {
    rt::testing::check(|| {
        let opts = FmtOptions {
            indent: 2,
            sort_keys: true,
            spec: Spec::V1_1,
        };
        let root: Str =
            Str::lit("# one\n\n# two\n\n# three\n\n# about b\nb = 2\na = 1\n\n# trailer\n");
        let f1: Str = format_with(&root, opts)?;
        assert_eq!(
            &*f1,
            "# one\n\n# two\n\n# three\n\na = 1\n# about b\nb = 2\n\n# trailer\n"
        );
        assert_eq!(&*format_with(&f1, opts)?, &*f1);
        let tbl: Str = Str::lit("[t]\n# one\n\n# two\n\nz = 1\ny = 2\n");
        let f2: Str = format_with(&tbl, opts)?;
        assert_eq!(&*f2, "[t]\n# one\n\n# two\n\ny = 2\nz = 1\n");
        assert_eq!(&*format_with(&f2, opts)?, &*f2);
        Ok(())
    });
}

#[test]
fn set_reports_trailing_content_errors_at_raw_byte_offsets_in_crlf_values() {
    rt::testing::check(|| {
        let (crlf_line, crlf_col, crlf_off): (u64, u64, u64) = match 'try_8: {
            let _ = match set_value("a = 1\r\n", "a", "\"\"\"x\r\ny\"\"\"\r\nb = 2") {
                Ok(v) => v,
                Err(e) => break 'try_8 Err(e),
            };
            Ok((0, 0, 0))
        } {
            Ok(v) => v,
            Err(EditError::Parse(error)) => (error.line, error.col, error.offset),
            Err(EditError::Conflict { .. } | EditError::NotFound(..)) => (0, 0, 0),
        };
        // Offset 10 is the `\r` right after the closing `"""` in the caller's raw bytes.
        assert!(crlf_line == 2 && crlf_col == 5 && crlf_off == 10);
        let (lf_line, lf_col, lf_off): (u64, u64, u64) = match 'try_9: {
            let _ = match set_value("a = 1\n", "a", "\"\"\"x\ny\"\"\"\nb = 2") {
                Ok(v) => v,
                Err(e) => break 'try_9 Err(e),
            };
            Ok((0, 0, 0))
        } {
            Ok(v) => v,
            Err(EditError::Parse(error)) => (error.line, error.col, error.offset),
            Err(EditError::Conflict { .. } | EditError::NotFound(..)) => (0, 0, 0),
        };
        assert!(lf_line == 2 && lf_col == 5 && lf_off == 9);
        Ok(())
    });
}

#[test]
fn set_reports_value_errors_at_offsets_into_the_untrimmed_input_past_leading_spaces_utf_8_and_crlf()
{
    rt::testing::check(|| {
        // Grammar error caught by the full-document probe: `@` is byte 8 of the input as written.
        let (g_line, g_col, g_off): (u64, u64, u64) = match 'try_10: {
            let _ = match set_value("a = 1\r\n", "a", "[\"é\",\r\n@]") {
                Ok(v) => v,
                Err(e) => break 'try_10 Err(e),
            };
            Ok((0, 0, 0))
        } {
            Ok(v) => v,
            Err(EditError::Parse(error)) => (error.line, error.col, error.offset),
            Err(EditError::Conflict { .. } | EditError::NotFound(..)) => (0, 0, 0),
        };
        assert!(g_line == 2 && g_col == 1 && g_off == 8);
        // Trailing content after a value with two leading spaces: the `\r` after `]` is byte 12.
        let (t_line, t_col, t_off): (u64, u64, u64) = match 'try_11: {
            let _ = match set_value("a = 1\r\n", "a", "  [\"é\",\r\n1]\r\nb=2") {
                Ok(v) => v,
                Err(e) => break 'try_11 Err(e),
            };
            Ok((0, 0, 0))
        } {
            Ok(v) => v,
            Err(EditError::Parse(error)) => (error.line, error.col, error.offset),
            Err(EditError::Conflict { .. } | EditError::NotFound(..)) => (0, 0, 0),
        };
        assert!(t_line == 2 && t_col == 3 && t_off == 12);
        Ok(())
    });
}

#[test]
fn cst_keys_arrays_and_inline_tables_keep_every_item_past_their_first_reservation() {
    rt::testing::check(|| {
        let src: Str = Str::lit(
            "a.b.c = 1\n\n[x.y.z]\ne = []\none = [1]\ntwo = [1, 2]\nfive = [1, 2, 3, 4, 5]\nt0 = {}\nt1 = { k = 1 }\nt3 = { k = 1, l.m = 2, n = 3 }\n",
        );
        assert_eq!(&*format(&src)?, &*src);
        let doc: CstDoc = parse_cst_bytes_with(src.as_bytes(), Spec::V1_1)?;
        assert!(
            matches!(&doc.sections[0].items[0], Item::Entry(root) if root.keys.len() == 3 && root.keys[2].name == "c")
        );
        assert_eq!(doc.sections[1].header_keys.len() as u64, 3);
        let items = &doc.sections[1].items;
        assert!(
            (if let Item::Entry(e) = &items[0]
                && let CstValue::Array(arr) = &e.value
                && arr.items.is_empty()
            {
                true
            } else {
                false
            })
        );
        assert!(
            (if let Item::Entry(f) = &items[3]
                && let CstValue::Array(arr) = &f.value
                && arr.items.len() == 5
            {
                true
            } else {
                false
            })
        );
        assert!(
            (if let Item::Entry(t0) = &items[4]
                && let CstValue::InlineTable(tbl) = &t0.value
                && tbl.entries.is_empty()
            {
                true
            } else {
                false
            })
        );
        assert!(
            (if let Item::Entry(t3) = &items[6]
                && let CstValue::InlineTable(tbl) = &t3.value
                && tbl.entries.len() == 3
                && tbl.entries[1].keys.len() == 2
                && tbl.entries[1].keys[1].name == "m"
            {
                true
            } else {
                false
            })
        );
        Ok(())
    });
}

#[test]
fn format_preserves_space_separated_datetimes_crlf_multiline_scalars_and_inline_empty_containers() {
    rt::testing::check(|| {
        let dt: Str = Str::lit(
            "a = 2020-01-01 12:00:00   # keep\nb = [2020-01-01 12:00:00 , 42]\nc = { t = 2020-01-01 12:00:00 }\nd = 2020-01-01 12:00:00",
        );
        assert_eq!(
            &*format(&dt)?,
            "a = 2020-01-01 12:00:00 # keep\nb = [2020-01-01 12:00:00, 42]\nc = { t = 2020-01-01 12:00:00 }\nd = 2020-01-01 12:00:00\n"
        );
        let crlf_ml: Str =
            Str::lit("s = \"\"\"\r\nline1\r\nline2\"\"\"\r\ndt = 2020-01-01 12:00:00\r\n");
        assert_eq!(
            &*format(&crlf_ml)?,
            "s = \"\"\"\nline1\nline2\"\"\"\ndt = 2020-01-01 12:00:00\n"
        );
        let lf_ml: Str = Str::lit("s = \"\"\"\nline1\nline2\"\"\"\n");
        assert_eq!(&*format(&lf_ml)?, &*lf_ml);
        // Empty newline-only nested containers still collapse inline without forcing outer multiline.
        assert_eq!(
            &*format("a = [[\n]]\nb = [{\n}]\nc = [{ x = [\n] }]\n")?,
            "a = [[]]\nb = [{}]\nc = [{ x = [] }]\n"
        );
        // Sort-keys boundary section counts (0, 1, 2 named tables) and 1-entry inline table.
        let s1: Str = Str::lit("t = { z = 1 }\n\n[only]\nb = 2\na = 1\n");
        let sort_opts = FmtOptions {
            indent: 2,
            sort_keys: true,
            spec: Spec::V1_1,
        };
        assert_eq!(
            &*format_with(&s1, sort_opts)?,
            "t = { z = 1 }\n\n[only]\na = 1\nb = 2\n"
        );
        Ok(())
    });
}

#[test]
fn format_toml_string_escapes_across_simd_block_boundaries_in_long_strings() {
    rt::testing::check(|| {
        let pad: Str = rt::text::repeat("a", 40);
        // Pure ASCII and multibyte UTF-8 (bytes >= 128 are never escaped).
        let ascii: Str = rt::text::repeat("abcdefghij", 12);
        assert_eq!(
            &*format_toml_string(&ascii),
            &*rt::text(&[&"\"", &ascii, &"\""])
        );
        let utf8: Str = rt::text::repeat("Ãé😀x", 20);
        assert_eq!(
            &*format_toml_string(&utf8),
            &*rt::text(&[&"\"", &utf8, &"\""])
        );
        // Quote and backslash at offsets around the 32-byte block edges.
        let offs: [u64; 6] = [0, 31, 32, 33, 63, 64];
        let mut k: u64 = 0;
        while k < 6 {
            let off: u64 = offs[k as usize];
            let head: Str = rt::text::repeat("b", off);
            let tail: Str = rt::text::repeat("c", 120 - off);
            assert_eq!(
                &*format_toml_string(&rt::text(&[&head, &"\"", &tail])),
                &*rt::text(&[&"\"", &head, &"\\\"", &tail, &"\""])
            );
            assert_eq!(
                &*format_toml_string(&rt::text(&[&head, &"\\", &tail])),
                &*rt::text(&[&"\"", &head, &"\\\\", &tail, &"\""])
            );
            assert_eq!(
                &*format_toml_string(&rt::text(&[&head, &"é\t", &tail])),
                &*rt::text(&[&"\"", &head, &"é\\t", &tail, &"\""])
            );
            k += 1;
        }
        // Control bytes (0x00, 0x08, 0x1f, 0x7f).
        let mut b_nul: Bytes = Bytes::new();
        rt::push_bytes(&mut b_nul, pad.as_bytes());
        rt::push_byte(&mut b_nul, 0);
        rt::push_bytes(&mut b_nul, pad.as_bytes());
        rt::push_bytes(&mut b_nul, pad.as_bytes());
        let mut b_bs: Bytes = Bytes::new();
        rt::push_bytes(&mut b_bs, pad.as_bytes());
        rt::push_byte(&mut b_bs, 8);
        rt::push_bytes(&mut b_bs, pad.as_bytes());
        rt::push_bytes(&mut b_bs, pad.as_bytes());
        let mut b_us: Bytes = Bytes::new();
        rt::push_bytes(&mut b_us, pad.as_bytes());
        rt::push_byte(&mut b_us, 31);
        rt::push_bytes(&mut b_us, pad.as_bytes());
        rt::push_bytes(&mut b_us, pad.as_bytes());
        let mut b_del: Bytes = Bytes::new();
        rt::push_bytes(&mut b_del, pad.as_bytes());
        rt::push_byte(&mut b_del, 127);
        rt::push_bytes(&mut b_del, pad.as_bytes());
        rt::push_bytes(&mut b_del, pad.as_bytes());
        assert_eq!(
            &*format_toml_string(&bytes_to_str(&b_nul)?),
            &*rt::text(&[&"\"", &pad, &"\\u0000", &pad, &pad, &"\""])
        );
        assert_eq!(
            &*format_toml_string(&bytes_to_str(&b_bs)?),
            &*rt::text(&[&"\"", &pad, &"\\b", &pad, &pad, &"\""])
        );
        assert_eq!(
            &*format_toml_string(&bytes_to_str(&b_us)?),
            &*rt::text(&[&"\"", &pad, &"\\u001F", &pad, &pad, &"\""])
        );
        assert_eq!(
            &*format_toml_string(&bytes_to_str(&b_del)?),
            &*rt::text(&[&"\"", &pad, &"\\u007F", &pad, &pad, &"\""])
        );
        Ok(())
    });
}

#[test]
fn set_indents_empty_nested_multiline_inline_tables_and_keeps_tight_shared_closing_braces_intact() {
    rt::testing::check(|| {
        // Empty nested multiline inline table inherits outer line indent + 2 spaces (LF and CRLF).
        let empty_nested: Str = Str::lit("outer = {\n  inner = {\n    # keep\n  },\n}\n");
        let r1: Str = set_value(&empty_nested, "outer.inner.a", "1")?;
        assert_eq!(
            &*r1,
            "outer = {\n  inner = {\n    # keep\n    a = 1,\n  },\n}\n"
        );
        assert!(matches!(
            Value::query(parse(&r1)?, "outer.inner.a")?,
            Some(Value::Int(1))
        ));
        let empty_crlf: Str = Str::lit("outer = {\r\n  inner = {\r\n    # keep\r\n  },\r\n}\r\n");
        assert_eq!(
            &*set_value(&empty_crlf, "outer.inner.a", "1")?,
            "outer = {\r\n  inner = {\r\n    # keep\r\n    a = 1,\r\n  },\r\n}\r\n"
        );
        // Tight adjacent closing braces `}}` and trailing comment after shared-line `}`.
        let tight: Str = Str::lit("outer = {\n  inner = {\n    a = 1 }}\n");
        let r2: Str = set_value(&tight, "outer.inner.b", "2")?;
        assert_eq!(
            &*r2,
            "outer = {\n  inner = {\n    a = 1,\n    b = 2,\n  }}\n"
        );
        let p2: Value = parse(&r2)?;
        assert!(matches!(
            Value::query(p2.clone(), "outer.inner.b")?,
            Some(Value::Int(2))
        ));
        assert!(matches!(Value::query(p2, "outer.b")?, None));
        let commented: Str = Str::lit("outer = {\n  inner = {\n    a = 1 } # keep\n}\n");
        assert_eq!(
            &*set_value(&commented, "outer.inner.b", "2")?,
            "outer = {\n  inner = {\n    a = 1,\n    b = 2,\n  } # keep\n}\n"
        );
        // Single-line nested and trailing-comment inline tables.
        assert_eq!(
            &*set_value("t = { a = { b = 1 } }\n", "t.a.c", "2")?,
            "t = { a = { b = 1, c = 2 } }\n"
        );
        assert_eq!(
            &*set_value("t = { a = 1 } # keep\n", "t.b", "2")?,
            "t = { a = 1, b = 2 } # keep\n"
        );
        assert_eq!(&*set_value("t = {}\n", "t.a", "1")?, "t = { a = 1 }\n");
        Ok(())
    });
}

#[test]
fn del_drops_leading_comma_last_element_lines_cleanly_and_keeps_trailing_container_comments() {
    rt::testing::check(|| {
        let lead_arr: Str = Str::lit("arr = [\n  1\n  # keep\n  , 2 # drop\n]\n");
        assert_eq!(
            &*delete_path(&lead_arr, "arr[1]")?,
            "arr = [\n  1\n  # keep\n]\n"
        );
        let lead_crlf: Str = Str::lit("arr = [\r\n  1\r\n  # keep\r\n  , 2,\r\n]\r\n");
        assert_eq!(
            &*delete_path(&lead_crlf, "arr[1]")?,
            "arr = [\r\n  1\r\n  # keep\r\n]\r\n"
        );
        let lead_close: Str = Str::lit("t = {\n  a = 1\n  # keep\n  , b = 2 } # outer\n");
        assert_eq!(
            &*delete_path(&lead_close, "t.b")?,
            "t = {\n  a = 1\n  # keep\n} # outer\n"
        );
        let lead_nested: Str =
            Str::lit("outer = {\n  inner = {\n    a = 1\n    # keep\n    , b = 2 },\n}\n");
        assert_eq!(
            &*delete_path(&lead_nested, "outer.inner.b")?,
            "outer = {\n  inner = {\n    a = 1\n    # keep\n  },\n}\n"
        );
        assert_eq!(
            &*delete_path("t = { a = 1, b = 2 } # keep\n", "t.b")?,
            "t = { a = 1 } # keep\n"
        );
        assert_eq!(
            &*delete_path("t = { a = 1, b = 2 } # keep\n", "t.a")?,
            "t = { b = 2 } # keep\n"
        );
        assert_eq!(
            &*delete_path("t = { a = 1 } # keep\n", "t.a")?,
            "t = {} # keep\n"
        );
        Ok(())
    });
}

#[test]
fn raw_offset_handles_empty_past_end_lone_cr_utf_8_and_escaped_quote_crlf_values() {
    rt::testing::check(|| {
        assert_eq!(raw_offset(b"", 0), 0);
        assert_eq!(raw_offset(b"", 4), 0);
        assert_eq!(raw_offset(b"\r\n", 0), 0);
        assert_eq!(raw_offset(b"\r\n", 1), 2);
        assert_eq!(raw_offset(b"\r\n", 9), 2);
        assert_eq!(raw_offset(b"a\rb\r\nc", 1), 1);
        assert_eq!(raw_offset(b"a\rb\r\nc", 2), 2);
        assert_eq!(raw_offset(b"a\rb\r\nc", 3), 3);
        assert_eq!(raw_offset(b"a\rb\r\nc", 4), 5);
        // `é` (2 bytes) + `\r\n` + `😀` (4 bytes) + `\r\n` + `x`
        let utf8 = "é\r\n😀\r\nx".as_bytes();
        assert_eq!(raw_offset(utf8, 2), 2);
        assert_eq!(raw_offset(utf8, 3), 4);
        assert_eq!(raw_offset(utf8, 7), 8);
        assert_eq!(raw_offset(utf8, 8), 10);
        // Empty and whitespace-only values fail at byte 0; escaped quotes before CRLF keep raw byte offset.
        for &blank in ["", "   \t"].iter() {
            let off: u64 = match 'try_14: {
                let _ = match set_value("a = 1\n", "a", blank) {
                    Ok(v) => v,
                    Err(e) => break 'try_14 Err(e),
                };
                Ok(99)
            } {
                Ok(v) => v,
                Err(EditError::Parse(error)) => error.offset,
                Err(EditError::Conflict { .. } | EditError::NotFound(..)) => 99,
            };
            assert_eq!(off, 0);
        }
        let esc_off: u64 = match 'try_15: {
            let _ = match set_value("a = 1\r\n", "a", "  \"x\\\"y\"\r\nb = 2") {
                Ok(v) => v,
                Err(e) => break 'try_15 Err(e),
            };
            Ok(99)
        } {
            Ok(v) => v,
            Err(EditError::Parse(error)) => error.offset,
            Err(EditError::Conflict { .. } | EditError::NotFound(..)) => 99,
        };
        // `  ` (2) + `"x\"y"` (6) = 8, pointing at `\r`.
        assert_eq!(esc_off, 8);
        Ok(())
    });
}

#[test]
fn format_preserves_crlf_multi_paragraph_head_comments_and_cst_edits_spill_aot_hash_slots() {
    rt::testing::check(|| {
        let sort_opts = FmtOptions {
            indent: 2,
            sort_keys: true,
            spec: Spec::V1_1,
        };
        let crlf_heads: Str =
            Str::lit("# first\r\n# first-b\r\n\r\n# second\r\n\r\nb = 2\r\na = 1\r\n");
        let fh: Str = format_with(&crlf_heads, sort_opts)?;
        assert_eq!(&*fh, "# first\n# first-b\n\n# second\n\na = 1\nb = 2\n");
        assert_eq!(&*format_with(&fh, sort_opts)?, &*fh);
        let only_comments: Str = Str::lit("# p1\r\n\r\n# p2\r\n\r\n# p3\r\n");
        let fc: Str = format_with(&only_comments, sort_opts)?;
        assert_eq!(&*fc, "# p1\n\n# p2\n\n# p3\n");
        assert_eq!(&*format_with(&fc, sort_opts)?, &*fc);
        // 34 distinct `[[aN]]` groups exceed SMALL_TABLE_LIMIT (16) and the 64-slot rehash threshold (32).
        let mut out = Bytes::with_capacity(1024);
        for i in 0u64..34 {
            rt::push_bytes(
                &mut out,
                rt::text(&[
                    &"[[a",
                    &i,
                    &"]]\nv = ",
                    &i,
                    &"\n[[a",
                    &i,
                    &"]]\nv = ",
                    &(i + 100),
                    &"\n",
                ])
                .as_bytes(),
            );
        }
        let src: Str = bytes_to_str(&out)?;
        let updated: Str = set_value(&src, "a33[-1].v", "999")?;
        let parsed: Value = parse(&updated)?;
        assert!(matches!(
            Value::query(parsed.clone(), "a0[0].v")?,
            Some(Value::Int(0))
        ));
        assert!(matches!(
            Value::query(parsed.clone(), "a33[0].v")?,
            Some(Value::Int(33))
        ));
        assert!(matches!(
            Value::query(parsed, "a33[1].v")?,
            Some(Value::Int(999))
        ));
        let removed: Str = delete_path(&updated, "a16[0]")?;
        assert!(matches!(
            Value::query(parse(&removed)?, "a16[0].v")?,
            Some(Value::Int(116))
        ));
        Ok(())
    });
}

#[test]
fn is_valid_bare_key_handles_simd_block_boundaries_and_reject_bytes() {
    rt::testing::check(|| {
        let mut all64: Str = Str::new();
        for _ in 0..64u64 {
            rt::text::push_byte(&mut all64, b'a');
        }
        for &n in [0u64, 1u64, 15u64, 16u64, 17u64, 31u64, 32u64, 33u64, 64u64].iter() {
            assert!(is_valid_bare_key(&all64[..n as usize]) == (n > 0));
        }
        let long_ok: Str = Str::lit("abcdefghijklmnopq-_09AZaz");
        assert!(is_valid_bare_key(&long_ok));
        let bads: [Str; 4] = [
            Str::lit("a b"),
            Str::lit("a.b"),
            Str::lit("a/b"),
            Str::lit("ä"),
        ];
        for bad in bads.iter() {
            assert!(!is_valid_bare_key(bad));
        }
        let mut ok_out = Bytes::new();
        write_toml_key_seg(&mut ok_out, &long_ok);
        assert_eq!(&*bytes_to_str(&ok_out)?, &*long_ok);
        let mut quoted_out = Bytes::new();
        write_toml_key_seg(&mut quoted_out, "a b");
        assert_eq!(&*bytes_to_str(&quoted_out)?, "\"a b\"");
        Ok(())
    });
}

#[test]
fn bracket_index_parsing_enforces_u64_and_i64_bounds_without_slicing_the_path() {
    rt::testing::check(|| {
        let max_seg: Vec<PathSeg> = parse_segments("a[9223372036854775807]")?;
        assert!(max_seg[1] == PathSeg::Index(9223372036854775807));
        let min_neg: Vec<PathSeg> = parse_segments("a[-9223372036854775807]")?;
        assert!(min_neg[1] == PathSeg::Index(-9223372036854775807));
        for &bad in [
            "a[9223372036854775808]",
            "a[-9223372036854775808]",
            "a[18446744073709551616]",
            "a[-18446744073709551616]",
            "a[999999999999999999999999999999999999]",
        ]
        .iter()
        {
            let failed: bool = match 'try_21: {
                let _ = match parse_segments(bad) {
                    Ok(v) => v,
                    Err(e) => break 'try_21 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error { .. }) => true,
            };
            assert!(failed);
        }
        let parts: Vec<Str> = parse_path("a[0].b[12]")?;
        assert!(
            parts.len() == 4
                && parts[0] == "a"
                && parts[1] == "0"
                && parts[2] == "b"
                && parts[3] == "12"
        );
        Ok(())
    });
}

#[test]
fn del_removes_wide_dotted_subtrees_from_inline_tables_in_one_splice_preserving_comments_and_siblings()
 {
    rt::testing::check(|| {
        // 2000 dotted siblings interleaved with unrelated entries and standalone comments.
        let mut src_buf = Bytes::with_capacity(80_000);
        rt::push_bytes(
            &mut src_buf,
            "t = {\n  # keep top\n  first = 1, # keep first\n".as_bytes(),
        );
        for i in 0u64..1000 {
            rt::push_bytes(
                &mut src_buf,
                rt::text(&[&"  drop.k", &i, &" = ", &i, &", # drop ", &i, &"\n"]).as_bytes(),
            );
        }
        rt::push_bytes(
            &mut src_buf,
            "  # keep mid\n  mid = \"ok\", # keep mid entry\n".as_bytes(),
        );
        for i in 1000u64..2000 {
            rt::push_bytes(
                &mut src_buf,
                rt::text(&[&"  drop.k", &i, &" = ", &i, &", # drop ", &i, &"\n"]).as_bytes(),
            );
        }
        rt::push_bytes(
            &mut src_buf,
            "  # keep bottom\n  last = true,\n  # keep trailer\n}\n".as_bytes(),
        );
        let wide_out: Str = delete_path(&bytes_to_str(&src_buf)?, "t.drop")?;
        assert_eq!(
            &*wide_out,
            "t = {\n  # keep top\n  first = 1, # keep first\n  # keep mid\n  mid = \"ok\", # keep mid entry\n  # keep bottom\n  last = true,\n  # keep trailer\n}\n"
        );
        let parsed: Value = parse(&wide_out)?;
        assert!(matches!(Value::query(parsed.clone(), "t.drop")?, None));
        assert!(matches!(
            Value::query(parsed.clone(), "t.first")?,
            Some(Value::Int(1))
        ));
        assert!(
            matches!(&mut Value::query(parsed.clone(), "t.mid")?, Some(Value::Str(m)) if m == "ok")
        );
        assert!(matches!(
            Value::query(parsed, "t.last")?,
            Some(Value::Bool(true))
        ));
        // 2000 consecutive dotted siblings sharing one line inside a multiline inline table.
        let mut one_line = Bytes::with_capacity(48_000);
        rt::push_bytes(&mut one_line, "t = {\n  # keep\n  ".as_bytes());
        for i in 0u64..2000 {
            rt::push_bytes(
                &mut one_line,
                rt::text(&[&"drop.k", &i, &" = ", &i, &", "]).as_bytes(),
            );
        }
        rt::push_bytes(&mut one_line, "keep = 7,\n}\n".as_bytes());
        assert_eq!(
            &*delete_path(&bytes_to_str(&one_line)?, "t.drop")?,
            "t = {\n  # keep\n  keep = 7,\n}\n"
        );
        // 1000 dotted siblings interleaved with kept siblings on a single line (many runs on one line).
        let mut inter_src = Bytes::with_capacity(48_000);
        let mut inter_want = Bytes::with_capacity(24_000);
        rt::push_bytes(&mut inter_src, "t = {\n  ".as_bytes());
        rt::push_bytes(&mut inter_want, "t = {\n  ".as_bytes());
        for i in 0u64..1000 {
            rt::push_bytes(
                &mut inter_src,
                rt::text(&[&"drop.k", &i, &" = ", &i, &", k", &i, &" = ", &i, &", "]).as_bytes(),
            );
            rt::push_bytes(
                &mut inter_want,
                rt::text(&[&"k", &i, &" = ", &i, &", "]).as_bytes(),
            );
        }
        rt::push_bytes(&mut inter_src, "tail = 0\n}\n".as_bytes());
        rt::push_bytes(&mut inter_want, "tail = 0\n}\n".as_bytes());
        assert_eq!(
            &*delete_path(&bytes_to_str(&inter_src)?, "t.drop")?,
            &*bytes_to_str(&inter_want)?
        );
        // Trailing deleted siblings, shared delimiters, leading commas, pre-comma comments, and CRLF.
        assert_eq!(
            &*delete_path("t = {\n  b = 1, a.x = 2, a.y = 3 }\n", "t.a")?,
            "t = {\n  b = 1 }\n"
        );
        assert_eq!(
            &*delete_path("t = {\n  b = 1, a.x = 2, a.y = 3\n}\n", "t.a")?,
            "t = {\n  b = 1\n}\n"
        );
        assert_eq!(
            &*delete_path("t = {\n  b = 1, a.x = 2,\n  a.y = 3,\n}\n", "t.a")?,
            "t = {\n  b = 1\n}\n"
        );
        assert_eq!(
            &*delete_path("t = {\n  a.x = 1, b = 2, a.y = 3, a.z = 4\n}\n", "t.a")?,
            "t = {\n  b = 2\n}\n"
        );
        assert_eq!(
            &*delete_path("t = {\n  b = 1\n  # keep\n  , a.x = 2, a.y = 3 }\n", "t.a")?,
            "t = {\n  b = 1\n  # keep\n}\n"
        );
        assert_eq!(
            &*delete_path(
                "t = {\n  a.x = 1 # d1\n  # keep between\n  , a.y = 2, # d2\n  b = 3,\n}\n",
                "t.a"
            )?,
            "t = {\n  # keep between\n  b = 3,\n}\n"
        );
        assert_eq!(
            &*delete_path(
                "t = {\n  a.x = 1 # d1\n  # keep between\n  , a.y = 2, # d2\n}\n",
                "t.a"
            )?,
            "t = {\n  # keep between\n}\n"
        );
        assert_eq!(
            &*delete_path("t = { a.x = 1, a.y = 2,\n  b = 3,\n}\n", "t.a")?,
            "t = {\n  b = 3,\n}\n"
        );
        assert_eq!(
            &*delete_path(
                "outer = {\n  inner = {\n    # keep\n    a.x = 1, a.y = 2 },\n}\n",
                "outer.inner.a"
            )?,
            "outer = {\n  inner = {\n    # keep\n  },\n}\n"
        );
        assert_eq!(
            &*delete_path("t = {\n  a.x = 1,\n  a.y = 2,\n}\n", "t.a")?,
            "t = {}\n"
        );
        assert_eq!(
            &*delete_path("t = {\n  # stay\n  a.x = 1,\n  a.y = 2,\n}\n", "t.a")?,
            "t = {\n  # stay\n}\n"
        );
        assert_eq!(
            &*delete_path(
                "t = {\r\n  # keep\r\n  a.x = 1,\r\n  b = 2,\r\n  a.y = 3,\r\n}\r\n",
                "t.a"
            )?,
            "t = {\r\n  # keep\r\n  b = 2,\r\n}\r\n"
        );
        // Pre-comma comment split-run guard runs before consuming the kept sibling's comma.
        assert_eq!(
            &*delete_path("t = {\n  b = 1, a.x = 2\n  # keep\n  ,\n}\n", "t.a")?,
            "t = {\n  b = 1,\n  # keep\n}\n"
        );
        assert_eq!(
            &*delete_path("t = {\n  b = 1, a = 2\n  # keep\n  ,\n}\n", "t.a")?,
            "t = {\n  b = 1,\n  # keep\n}\n"
        );
        assert_eq!(
            &*delete_path(
                "t = {\n  b = 1, a.x = 2\n  # keep\n  ,\n  a.y = 3,\n}\n",
                "t.a"
            )?,
            "t = {\n  b = 1,\n  # keep\n}\n"
        );
        // Non-line-owning comma keeps surrounding horizontal whitespace; line-owning comma drops its line.
        assert_eq!(
            &*delete_path("t = {\n  b = 1, a.x = 2  \n}\n", "t.a")?,
            "t = {\n  b = 1  \n}\n"
        );
        assert_eq!(
            &*delete_path("t = {\n  b = 1, a = 2  \n}\n", "t.a")?,
            "t = {\n  b = 1  \n}\n"
        );
        assert_eq!(
            &*delete_path("t = {\n  b = 1, a.x = 2, a.y = 3  \n}\n", "t.a")?,
            "t = {\n  b = 1  \n}\n"
        );
        assert_eq!(
            &*delete_path("t = {\n  b = 1 , a.x = 2  \n}\n", "t.a")?,
            "t = {\n  b = 1   \n}\n"
        );
        assert_eq!(
            &*delete_path("t = {\n  b = 1, a.x = 2,  \n}\n", "t.a")?,
            "t = {\n  b = 1  \n}\n"
        );
        assert_eq!(
            &*delete_path("t = {\n  b = 1\n  , a.x = 2  \n}\n", "t.a")?,
            "t = {\n  b = 1\n}\n"
        );
        // Single-line TOML 1.0 and 1.1 multi-sibling dotted deletion.
        assert_eq!(
            &*delete_path_with(
                "t = { a.b = 1, x = 2, a.c = 3, a.d = 4 }\n",
                "t.a",
                false,
                Spec::V1_0
            )?,
            "t = { x = 2 }\n"
        );
        assert_eq!(
            &*delete_path_with(
                "t = { a.b = 1, a.c = 2, x = 3 }\n",
                "t.a",
                false,
                Spec::V1_0
            )?,
            "t = { x = 3 }\n"
        );
        assert_eq!(
            &*delete_path("t = { x = 3, a.b = 1, a.c = 2, }\n", "t.a")?,
            "t = { x = 3 }\n"
        );
        assert_eq!(
            &*delete_path("t = { a.b = 1, a.c = 2, }\n", "t.a")?,
            "t = {}\n"
        );
        Ok(())
    });
}

#[test]
fn streaming_fmt_preserves_interior_blank_lines_in_multiline_arrays_and_matches_cst() {
    rt::testing::check(|| {
        let cases = [
            "a = [\n  1,\n\n  2,\n]\n",
            "a = [1,\n\n2]\n",
            "a = [\n  1,\n  \t \n  2,\n]\n",
            "a = [\n  1,\n\n\n  2,\n]\n",
            "a = [\n\n  1,\n  2,\n]\n",
            "a = [\n  1,\n  2,\n\n]\n",
            "a = [\n]\n",
            "a = [\n\n]\n",
            "a = [\n  \"x\",\n  \"y\",\n\n  \"z\",\n]\n",
        ];
        for &src in cases.iter() {
            for &spec in [Spec::V1_0, Spec::V1_1].iter() {
                for &indent in [2u64, 4u64].iter() {
                    let fast: Str = format_with(
                        src,
                        FmtOptions {
                            indent,
                            sort_keys: false,
                            spec,
                        },
                    )?;
                    let cst: Str = format_with(
                        src,
                        FmtOptions {
                            indent,
                            sort_keys: true,
                            spec,
                        },
                    )?;
                    assert_eq!(&*fast, &*cst);
                }
            }
        }
        assert_eq!(
            &*format_with(
                "a = [\n  1,\n\n  2,\n]\n",
                FmtOptions {
                    indent: 2,
                    sort_keys: false,
                    spec: Spec::V1_1
                }
            )?,
            "a = [\n  1,\n\n  2,\n]\n"
        );
        assert_eq!(
            &*format_with(
                "a = [1,\n\n2]\n",
                FmtOptions {
                    indent: 2,
                    sort_keys: false,
                    spec: Spec::V1_1
                }
            )?,
            "a = [\n  1,\n\n  2,\n]\n"
        );
        Ok(())
    });
}

pub(crate) fn batch_clone_op(op: &EditOp) -> EditOp {
    match op {
        EditOp::Set {
            path,
            raw_value,
            as_string,
        } => EditOp::Set {
            path: rt::owned(&path),
            raw_value: rt::owned(&raw_value),
            as_string: *as_string,
        },
        EditOp::Del { path, if_exists } => EditOp::Del {
            path: rt::owned(&path),
            if_exists: *if_exists,
        },
    }
}

pub(crate) fn run_single_op_seq(
    src: &[u8],
    ops: &[EditOp],
    spec: Spec,
) -> Result<Bytes, EditError> {
    let mut cur = Bytes::with_capacity(src.len());
    rt::push_bytes(&mut cur, src);
    if ops.is_empty() {
        let _ = match check_bytes_with_cr(&cur, spec) {
            Ok(v) => v,
            Err(e) => return Err(EditError::Parse(e)),
        };
        return Ok(cur);
    }
    for op in ops.iter() {
        let one: Vec<EditOp> = vec![batch_clone_op(op)];
        let step: Result<Bytes, EditError> = match 'try_30: {
            Ok(Ok(match edit_bytes_with(&cur, &one, spec) {
                Ok(v) => v,
                Err(e) => break 'try_30 Err(e),
            }))
        } {
            Ok(v) => v,
            Err(e) => Err(e.clone()),
        };
        match step {
            Ok(next) => {
                cur = next;
            }
            Err(e) => return Err(e),
        }
    }
    Ok(cur)
}

pub(crate) fn assert_batch_parity(src: &[u8], ops: &[EditOp], spec: Spec) {
    let batched: Result<Bytes, EditError> = match 'try_31: {
        Ok(Ok(match edit_bytes_with(src, ops, spec) {
            Ok(v) => v,
            Err(e) => break 'try_31 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(e) => Err(e),
    };
    let sequential: Result<Bytes, EditError> = run_single_op_seq(src, ops, spec);
    match (batched, sequential) {
        (Ok(b), Ok(s)) => {
            assert!(&b == &s);
        }
        (Err(be), Err(se)) => {
            assert!(be == se);
        }
        (Ok(_), Err(_)) => {
            assert!(false);
        }
        (Err(_), Ok(_)) => {
            assert!(false);
        }
    }
}

#[test]
fn batched_edits_match_sequential_execution_on_blank_lines_eof_empty_roots_and_crlf_transitions() {
    rt::testing::check(|| {
        // Adjacent deletes collapsing surrounding blank lines.
        let blanks: Str = Str::lit("a = 1\n\nb = 2\nc = 3\n\nd = 4\n");
        let del_adj: Vec<EditOp> = vec![
            EditOp::Del {
                path: Str::lit("b"),
                if_exists: false,
            },
            EditOp::Del {
                path: Str::lit("c"),
                if_exists: false,
            },
        ];
        assert_batch_parity(blanks.as_bytes(), &del_adj, Spec::V1_1);
        assert_batch_parity(b"a = 1\n\nb = 2\n\nc = 3\n\nd = 4\n", &del_adj, Spec::V1_1);
        assert_batch_parity(
            b"a = 1\n\nb = 2\n\n\nc = 3\n\nd = 4\n",
            &del_adj,
            Spec::V1_1,
        );
        // No trailing newline: replace + insert, multi-insert, and empty comment-only file.
        let no_eol_ops: Vec<EditOp> = vec![
            EditOp::Set {
                path: Str::lit("a"),
                raw_value: Str::lit("10"),
                as_string: false,
            },
            EditOp::Set {
                path: Str::lit("b"),
                raw_value: Str::lit("20"),
                as_string: false,
            },
            EditOp::Set {
                path: Str::lit("c"),
                raw_value: Str::lit("30"),
                as_string: false,
            },
        ];
        assert_batch_parity(b"a = 1", &no_eol_ops, Spec::V1_1);
        assert_batch_parity(
            b"[s]\n  x = 1",
            &[
                EditOp::Set {
                    path: Str::lit("s.y"),
                    raw_value: Str::lit("2"),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("s.z"),
                    raw_value: Str::lit("3"),
                    as_string: false,
                },
            ],
            Spec::V1_1,
        );
        assert_batch_parity(
            b"[s]",
            &[
                EditOp::Set {
                    path: Str::lit("s.x"),
                    raw_value: Str::lit("1"),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("s.y"),
                    raw_value: Str::lit("2"),
                    as_string: false,
                },
            ],
            Spec::V1_1,
        );
        assert_batch_parity(
            b"# only comment",
            &[
                EditOp::Set {
                    path: Str::lit("x"),
                    raw_value: Str::lit("1"),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("y"),
                    raw_value: Str::lit("2"),
                    as_string: false,
                },
            ],
            Spec::V1_1,
        );
        assert_batch_parity(
            b"",
            &[
                EditOp::Set {
                    path: Str::lit("x"),
                    raw_value: Str::lit("1"),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("y"),
                    raw_value: Str::lit("2"),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("z"),
                    raw_value: Str::lit("3"),
                    as_string: false,
                },
            ],
            Spec::V1_1,
        );
        // Empty root before [table] inserts double-EOL only once.
        assert_batch_parity(
            b"# top\n[s]\nx = 1\n",
            &[
                EditOp::Set {
                    path: Str::lit("r1"),
                    raw_value: Str::lit("1"),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("r2"),
                    raw_value: Str::lit("2"),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("r3"),
                    raw_value: Str::lit("3"),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("s.x"),
                    raw_value: Str::lit("9"),
                    as_string: false,
                },
            ],
            Spec::V1_1,
        );
        // Pure CRLF batch preserves CRLF across replaces and chained inserts.
        let crlf_doc: Str = Str::lit("a = 1\r\nb = 2\r\n[s]\r\n  x = 3\r\n");
        assert_batch_parity(
            crlf_doc.as_bytes(),
            &[
                EditOp::Set {
                    path: Str::lit("a"),
                    raw_value: Str::lit("10"),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("s.x"),
                    raw_value: Str::lit("30"),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("s.y"),
                    raw_value: Str::lit("40"),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("s.z"),
                    raw_value: Str::lit("50"),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("c"),
                    raw_value: Str::lit("60"),
                    as_string: false,
                },
            ],
            Spec::V1_1,
        );
        // CRLF -> LF flip when line 1 value introduces an earlier LF newline.
        assert_batch_parity(
            crlf_doc.as_bytes(),
            &[
                EditOp::Set {
                    path: Str::lit("a"),
                    raw_value: Str::lit("\"\"\"m\nn\"\"\""),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("s.y"),
                    raw_value: Str::lit("40"),
                    as_string: false,
                },
            ],
            Spec::V1_1,
        );
        // LF -> CRLF flip when line 1 value introduces an earlier CRLF newline.
        assert_batch_parity(
            b"a = 1\n[s]\nx = 2\n",
            &[
                EditOp::Set {
                    path: Str::lit("a"),
                    raw_value: Str::lit("\"\"\"m\r\nn\"\"\""),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("s.y"),
                    raw_value: Str::lit("40"),
                    as_string: false,
                },
            ],
            Spec::V1_1,
        );
        // Mixed LF/CRLF where deleting line 1 flips the first EOL from LF to CRLF.
        assert_batch_parity(
            b"a = 1\nb = 2\r\n[s]\r\nx = 3\r\n",
            &[
                EditOp::Del {
                    path: Str::lit("a"),
                    if_exists: false,
                },
                EditOp::Set {
                    path: Str::lit("s.y"),
                    raw_value: Str::lit("40"),
                    as_string: false,
                },
            ],
            Spec::V1_1,
        );
        // All missing if_exists deletes and 0/1-op edge cases.
        assert_batch_parity(b"a = 1\n", &[], Spec::V1_1);
        assert_batch_parity(
            b"a = 1\n",
            &[EditOp::Del {
                path: Str::lit("nope"),
                if_exists: true,
            }],
            Spec::V1_1,
        );
        assert_batch_parity(
            b"a = 1\n",
            &[
                EditOp::Del {
                    path: Str::lit("nope1"),
                    if_exists: true,
                },
                EditOp::Del {
                    path: Str::lit("nope2"),
                    if_exists: true,
                },
            ],
            Spec::V1_1,
        );
        assert_batch_parity(
            b"a = [",
            &[
                EditOp::Set {
                    path: Str::lit("a"),
                    raw_value: Str::lit("1"),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("b"),
                    raw_value: Str::lit("2"),
                    as_string: false,
                },
            ],
            Spec::V1_1,
        );
        // Nesting-depth overflow (> 64 containers) keeps exact sequential error even when a later op shifts offsets.
        let mut deep: Str = Str::new();
        for _ in 0u64..64 {
            rt::text::push_byte(&mut deep, b'[');
        }
        for _ in 0u64..64 {
            rt::text::push_byte(&mut deep, b']');
        }
        assert_batch_parity(
            b"a = 1\nb = [0]\n",
            &[
                EditOp::Set {
                    path: Str::lit("b[0]"),
                    raw_value: deep.clone(),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("a"),
                    raw_value: Str::lit("99999999"),
                    as_string: false,
                },
            ],
            Spec::V1_1,
        );
        assert_batch_parity(
            b"a = 1\nb = [0]\n",
            &[
                EditOp::Set {
                    path: Str::lit("b[0]"),
                    raw_value: deep,
                    as_string: false,
                },
                EditOp::Del {
                    path: Str::lit("missing"),
                    if_exists: false,
                },
            ],
            Spec::V1_1,
        );
        // Dotted key insert/delete and section delete interleaved with batched edits.
        let dotted_doc: Str =
            Str::lit("x = 1\n[s]\nd.a = 1\nd.b = 2\nkeep = 3\n\n[drop]\na = 1\nb = 2\n");
        assert_batch_parity(
            dotted_doc.as_bytes(),
            &[
                EditOp::Set {
                    path: Str::lit("x"),
                    raw_value: Str::lit("2"),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("s.d.c"),
                    raw_value: Str::lit("3"),
                    as_string: false,
                },
                EditOp::Set {
                    path: Str::lit("drop.c"),
                    raw_value: Str::lit("3"),
                    as_string: false,
                },
                EditOp::Del {
                    path: Str::lit("drop"),
                    if_exists: false,
                },
                EditOp::Del {
                    path: Str::lit("s.d"),
                    if_exists: false,
                },
                EditOp::Set {
                    path: Str::lit("s.d.z"),
                    raw_value: Str::lit("9"),
                    as_string: false,
                },
            ],
            Spec::V1_1,
        );
        Ok(())
    });
}

#[test]
fn format_bytes_with_rejects_indent_above_64_and_bounds_indent_cols() {
    rt::testing::check(|| {
        let src: Str = Str::lit("a = [\n1,\n]\n");
        let ok64: Str = format_with(
            &src,
            FmtOptions {
                indent: 64,
                sort_keys: false,
                spec: Spec::V1_1,
            },
        )?;
        let pad64: Str = rt::text::repeat(" ", 64);
        assert_eq!(&*ok64, &*rt::text(&[&"a = [\n", &pad64, &"1,\n]\n"]));
        for &bad_indent in [65u64, 1_000_000_000u64, u64::MAX].iter() {
            let failed: bool = match 'try_35: {
                let _ = match format_bytes_with(
                    src.as_bytes(),
                    FmtOptions {
                        indent: bad_indent,
                        sort_keys: false,
                        spec: Spec::V1_1,
                    },
                ) {
                    Ok(v) => v,
                    Err(e) => break 'try_35 Err(e),
                };
                Ok(false)
            } {
                Ok(v) => v,
                Err(Error { msg, .. }) => msg == "indent must be between 0 and 64",
            };
            assert!(failed);
        }
        assert_eq!(indent_cols(0, 4), 0);
        assert_eq!(indent_cols(65, 64), MAX_INDENT_COLS);
        assert_eq!(indent_cols(u64::MAX, u64::MAX), MAX_INDENT_COLS);
        Ok(())
    });
}

#[test]
fn delete_inline_entries_ignores_invalid_spans_and_out_of_range_indices() {
    rt::testing::check(|| {
        let zero_src: &[u8] = b"t = {}";
        let zero_tbl = CstInlineTable {
            span: Span { start: 0, end: 0 },
            multiline: false,
            entries: Vec::new(),
            trailing: Vec::new(),
        };
        let r_zero = delete_inline_entries(zero_src, &zero_tbl, &[0]);
        assert!(&r_zero == zero_src);
        let single_src: &[u8] = b"t = { a = 1, b = 2 }\n";
        let single_doc: CstDoc = parse_cst_bytes_with(single_src, Spec::V1_1)?;
        let Item::Entry(single_entry) = &single_doc.sections[0].items[0] else {
            assert!(false);
            return Ok(());
        };
        let CstValue::InlineTable(single_tbl) = &single_entry.value else {
            assert!(false);
            return Ok(());
        };
        assert!(&delete_inline_entries(single_src, single_tbl, &[99]) == single_src);
        assert!(&delete_inline_entries(single_src, single_tbl, &[0, 99]) == single_src);
        let multi_src: &[u8] = b"t = {\n  a = 1,\n  b = 2,\n}\n";
        let multi_doc: CstDoc = parse_cst_bytes_with(multi_src, Spec::V1_1)?;
        let Item::Entry(multi_entry) = &multi_doc.sections[0].items[0] else {
            assert!(false);
            return Ok(());
        };
        let CstValue::InlineTable(multi_tbl) = &multi_entry.value else {
            assert!(false);
            return Ok(());
        };
        assert!(&delete_inline_entries(multi_src, multi_tbl, &[99]) == multi_src);
        assert!(&delete_inline_entries(multi_src, multi_tbl, &[0, 99]) == multi_src);
        Ok(())
    });
}
