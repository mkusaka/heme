//! `pkg/toml/edit_fmt_tests.blood`: edits that keep the text around them, and the layout.
use super::*;
use crate::cst::{self, Container, Entry, Line, Shape};
use crate::edit::container::remove_entries;
use crate::text::{is_bare, raw_offset};
use std::ops::Range;

/// Line, column and offset of the mistake in a value.
#[track_caller]
fn refused_at(result: Result<String, Refusal>) -> (usize, usize, usize) {
    match result {
        Err(Refusal::Parse(e)) => (e.line, e.col, e.offset),
        other => panic!("{other:?}"),
    }
}

fn array<'e>(entry: &'e Entry) -> &'e Container<'e> {
    match &entry.value.shape {
        Shape::Array(items) => items,
        other => panic!("{other:?}"),
    }
}

fn table<'e>(entry: &'e Entry) -> &'e Container<'e> {
    match &entry.value.shape {
        Shape::Inline(items) => items,
        other => panic!("{other:?}"),
    }
}

fn is_bare_key(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(is_bare)
}

/// The operations one after the other, each with a document of its own.
fn run_single_op_seq(src: &str, ops: &[Op], spec: Spec) -> Result<String, Refusal> {
    if ops.is_empty() {
        return check_with(src, spec)
            .map(|()| src.into())
            .map_err(Refusal::Parse);
    }
    ops.iter().try_fold(src.to_string(), |text, op| {
        edit::edit(text.as_bytes(), std::slice::from_ref(op), spec)
    })
}

#[track_caller]
fn assert_batch_parity(src: &str, ops: &[Op], spec: Spec) {
    let batched = edit::edit(src.as_bytes(), ops, spec);
    assert_eq!(batched, run_single_op_seq(src, ops, spec));
}

// ── Comment-preserving --set tests ──────────────────────────────────────────────────────────

#[test]
fn set_replaces_scalar_in_place_while_preserving_key_formatting_spaces_and_inline_comments_byte_for_byte()
 {
    let src = "# Top file header\nname   =   \"old\"   # keep this comment!\ncount = 1 # untouched\n\n# Section doc\n[server] # server inline\n  host = \"127.0.0.1\" # bind addr\n  port = 8080 # default port\n";
    let out1 = set_value(src, "name", "\"new\"").unwrap();
    assert_eq!(
        out1,
        "# Top file header\nname   =   \"new\"   # keep this comment!\ncount = 1 # untouched\n\n# Section doc\n[server] # server inline\n  host = \"127.0.0.1\" # bind addr\n  port = 8080 # default port\n"
    );
    let out2 = set_value(&out1, "server.port", "9090").unwrap();
    assert_eq!(
        out2,
        "# Top file header\nname   =   \"new\"   # keep this comment!\ncount = 1 # untouched\n\n# Section doc\n[server] # server inline\n  host = \"127.0.0.1\" # bind addr\n  port = 9090 # default port\n"
    );
}

#[test]
fn set_inserts_cleanly_into_existing_table_matching_indentation_before_trailing_blank_lines_and_next_table()
 {
    let src = "# Header\n[server]\n  host = \"localhost\" # keep\n  port = 8080\n\n# DB section\n[db]\nurl = \"sqlite://test\"\n";
    let out = set_value(src, "server.timeout", "30").unwrap();
    assert_eq!(
        out,
        "# Header\n[server]\n  host = \"localhost\" # keep\n  port = 8080\n  timeout = 30\n\n# DB section\n[db]\nurl = \"sqlite://test\"\n"
    );
}

#[test]
fn set_inserts_root_key_before_first_table_section_and_handles_empty_comment_only_files() {
    let with_tbl = "# File header\n\n[server]\nhost = \"localhost\"\n";
    let out1 = set_value(with_tbl, "version", "2").unwrap();
    assert_eq!(
        out1,
        "# File header\n\nversion = 2\n\n[server]\nhost = \"localhost\"\n"
    );
    assert_eq!(
        query(&parse(&out1).unwrap(), "version"),
        Some(Value::Int(2))
    );
    assert_eq!(
        query(&parse(&out1).unwrap(), "server.host"),
        Some(Value::Str("localhost".into()))
    );

    assert_eq!(set_value("", "a", "1").unwrap(), "a = 1\n");
    assert_eq!(
        set_value("# only comment\n", "a", "1").unwrap(),
        "# only comment\na = 1\n"
    );
    assert_eq!(set_value("x = 1", "y", "2").unwrap(), "x = 1\ny = 2\n");
}

#[test]
fn set_creates_new_a_b_section_when_missing_and_extends_dotted_table_inside_existing_section() {
    let src = "# config\nname = \"app\"\n";
    let out1 = set_value(src, "server.tls.enabled", "true").unwrap();
    assert_eq!(
        out1,
        "# config\nname = \"app\"\n\n[server.tls]\nenabled = true\n"
    );

    // When a table was created via dotted key in [a], inserting a sibling must use dotted key too!
    let dotted = "[a]\nb.x = 1 # keep\n";
    let out2 = set_value(dotted, "a.b.y", "2").unwrap();
    assert_eq!(out2, "[a]\nb.x = 1 # keep\nb.y = 2\n");
    assert_eq!(query(&parse(&out2).unwrap(), "a.b.x"), Some(Value::Int(1)));
    assert_eq!(query(&parse(&out2).unwrap(), "a.b.y"), Some(Value::Int(2)));
}

#[test]
fn set_updates_and_inserts_inside_arrays_inline_tables_and_array_of_tables_preserving_comments() {
    // Multiline array with inline comments
    let arr_src = "tags = [\n  \"alpha\", # first\n  \"beta\", # second\n  \"gamma\", # third\n]\n";
    let a1 = set_value(arr_src, "tags[1]", "\"BETA\"").unwrap();
    assert_eq!(
        a1,
        "tags = [\n  \"alpha\", # first\n  \"BETA\", # second\n  \"gamma\", # third\n]\n"
    );
    let a2 = set_value(&a1, "tags[-1]", "\"GAMMA\"").unwrap();
    assert_eq!(
        a2,
        "tags = [\n  \"alpha\", # first\n  \"BETA\", # second\n  \"GAMMA\", # third\n]\n"
    );

    // Inline table update & insert (single-line, empty, TOML 1.1 multiline)
    let it_src = "pt = { x = 1, y = 2 } # coords\nempty = {}\n";
    let it1 = set_value(it_src, "pt.x", "10").unwrap();
    assert_eq!(it1, "pt = { x = 10, y = 2 } # coords\nempty = {}\n");
    let it2 = set_value(&it1, "pt.z", "30").unwrap();
    assert_eq!(it2, "pt = { x = 10, y = 2, z = 30 } # coords\nempty = {}\n");
    let it3 = set_value(&it2, "empty.k", "\"v\"").unwrap();
    assert_eq!(
        it3,
        "pt = { x = 10, y = 2, z = 30 } # coords\nempty = { k = \"v\" }\n"
    );

    // TOML 1.1 multiline inline table without trailing comma + inline comment!
    let ml_it = "cfg = {\n  a = 1 # keep a\n}\n";
    let ml_out = set_value(ml_it, "cfg.b", "2").unwrap();
    assert_eq!(ml_out, "cfg = {\n  a = 1, # keep a\n  b = 2,\n}\n");
    assert_eq!(
        query(&parse(&ml_out).unwrap(), "cfg.a"),
        Some(Value::Int(1))
    );
    assert_eq!(
        query(&parse(&ml_out).unwrap(), "cfg.b"),
        Some(Value::Int(2))
    );

    // [[array_of_tables]] update and nested subtable insert!
    let aot = "[[bin]]\nname = \"first\" # bin 0\n\n[[bin]]\nname = \"second\" # bin 1\n";
    let aot1 = set_value(aot, "bin[1].name", "\"two\"").unwrap();
    assert_eq!(
        aot1,
        "[[bin]]\nname = \"first\" # bin 0\n\n[[bin]]\nname = \"two\" # bin 1\n"
    );
    let aot2 = set_value(&aot1, "bin[0].meta.tag", "\"v1\"").unwrap();
    assert_eq!(
        aot2,
        "[[bin]]\nname = \"first\" # bin 0\n\n[bin.meta]\ntag = \"v1\"\n\n[[bin]]\nname = \"two\" # bin 1\n"
    );
    let aot_crlf = "[[bin]]\r\nname = \"first\"\r\n\r\n[[bin]]\r\nname = \"second\"\r\n";
    let aot_crlf2 = set_value(aot_crlf, "bin[0].meta.tag", "\"v1\"").unwrap();
    assert_eq!(
        aot_crlf2,
        "[[bin]]\r\nname = \"first\"\r\n\r\n[bin.meta]\r\ntag = \"v1\"\r\n\r\n[[bin]]\r\nname = \"second\"\r\n"
    );
    let parsed = parse(&aot2).unwrap();
    assert_eq!(
        query(&parsed, "bin[0].meta.tag"),
        Some(Value::Str("v1".into()))
    );
    assert_eq!(query(&parsed, "bin[1].meta.tag"), None);
}

#[test]
fn set_rejects_type_conflicts_out_of_bounds_indices_invalid_values_and_toml_1_0_violations() {
    // Traversing through scalar
    assert!(matches!(
        set_value("a = 1\n", "a.b", "2"),
        Err(Refusal::Conflict { .. })
    ));
    // Out-of-bounds array index
    assert!(matches!(
        set_value("a = [1, 2]\n", "a[5]", "3"),
        Err(Refusal::Conflict { .. })
    ));
    // Non-integer key on array
    assert!(matches!(
        set_value("a = [1, 2]\n", "a.foo", "3"),
        Err(Refusal::Conflict { .. })
    ));
    // Indexing inline table as array
    assert!(matches!(
        set_value("a = { x = 1 }\n", "a[0]", "2"),
        Err(Refusal::Conflict { .. })
    ));
    // Injected extra statement in value
    assert!(matches!(
        set_value("a = 1\n", "a", "2\nb = 3"),
        Err(Refusal::Parse(_))
    ));
    // TOML 1.1 value rejected under TOML 1.0
    assert!(matches!(
        edit::edit(b"a = 1\n", &[set_op("a", "07:32")], Spec::V1_0),
        Err(Refusal::Parse(_))
    ));
}

// ── Comment-preserving --del tests ──────────────────────────────────────────────────────────

#[test]
fn del_removes_top_level_and_table_keys_cleanly_while_preserving_comments_on_other_entries() {
    let src = "# Header\nfirst = 1 # keep 1\nsecond = 2 # del 2\n# comment for third\nthird = 3 # keep 3\n";
    let out = delete_path(src, "second").unwrap();
    assert_eq!(
        out,
        "# Header\nfirst = 1 # keep 1\n# comment for third\nthird = 3 # keep 3\n"
    );

    // Deleting an entry sitting between two blank lines does not leave a double blank line.
    let spaced = "a = 1\n\nb = 2\n\nc = 3\n";
    assert_eq!(delete_path(spaced, "b").unwrap(), "a = 1\n\nc = 3\n");
}

#[test]
fn del_removes_entire_table_subtables_and_specific_array_of_tables_elements_cleanly() {
    let src = "[a]\nx = 1\n\n# b doc\n[b]\ny = 2\n\n[b.sub]\nz = 3\n\n# c doc\n[c]\nw = 4\n";
    let out = delete_path(src, "b").unwrap();
    assert_eq!(out, "[a]\nx = 1\n\n# c doc\n[c]\nw = 4\n");

    // Trailing section deletion trims its preceding blank separator.
    let tail_del = delete_path("[a]\nx = 1\n\n[b]\ny = 2\n", "b").unwrap();
    assert_eq!(tail_del, "[a]\nx = 1\n");

    // Delete single element of [[items]] while keeping siblings intact.
    let aot = "[[items]]\nid = 0\n\n[[items]]\nid = 1\n[items.meta]\ntag = \"mid\"\n\n[[items]]\nid = 2\n";
    let aot_del = delete_path(aot, "items[1]").unwrap();
    assert_eq!(
        encode_json(&parse(&aot_del).unwrap(), false),
        "{\"items\":[{\"id\":0},{\"id\":2}]}"
    );

    // Missing path fails with NotFound unless if_exists is true.
    assert!(matches!(
        delete_path("a = 1\n", "missing"),
        Err(Refusal::NotFound(_))
    ));
    assert_eq!(
        edit::edit(b"a = 1\n", &[del_if_op("missing")], Spec::V1_1).unwrap(),
        "a = 1\n"
    );
}

// ── Comment-preserving canonical fmt tests ──────────────────────────────────────────────────

#[test]
fn format_handles_empty_whitespace_only_comment_only_indent_4_and_sort_keys_with_aot() {
    assert_eq!(format("").unwrap(), "");
    assert_eq!(format("   \n\t\n").unwrap(), "");
    assert_eq!(format("# hello   \n\n").unwrap(), "# hello\n");

    let nested = "arr = [\n1,\n[\n2,\n],\n]\n";
    let ind4 = format_with(nested, 4, false).unwrap();
    assert_eq!(ind4, "arr = [\n    1,\n    [\n        2,\n    ],\n]\n");
    assert_eq!(format_with(&ind4, 4, false).unwrap(), ind4);

    // --sort-keys sorts entries (with attached comments), inline tables, and plain tables
    // while keeping [[items]] order and [items.sub] attached to the right item!
    let unsorted = "# File header\n\n# z doc\nz = { b = 2, a = 1 }\n# a doc\na = 1\n\n[zebra]\nk = 1\n\n[[items]]\nname = \"first\"\n[items.meta]\nz = 2\na = 1\n\n[[items]]\nname = \"second\"\n[items.meta]\ny = 3\n\n[alpha]\nk = 2\n";
    let sorted = format_with(unsorted, 2, true).unwrap();
    assert_eq!(format_with(&sorted, 2, true).unwrap(), sorted);
    assert!(sorted.contains("# a doc\na = 1\n# z doc\nz = { a = 1, b = 2 }"));
    // Verify semantic invariance on [[items]] order & subtables!
    let p0 = parse(unsorted).unwrap();
    let p1 = parse(&sorted).unwrap();
    assert_eq!(
        query(&p1, "items[0].name"),
        Some(Value::Str("first".into()))
    );
    assert_eq!(query(&p1, "items[0].meta.a"), Some(Value::Int(1)));
    assert_eq!(
        query(&p1, "items[1].name"),
        Some(Value::Str("second".into()))
    );
    assert_eq!(query(&p1, "items[1].meta.y"), Some(Value::Int(3)));
    assert_eq!(
        encode_json(&query(&p0, "alpha.k").unwrap_or(Value::Bool(false)), false),
        encode_json(&query(&p1, "alpha.k").unwrap_or(Value::Bool(false)), false)
    );
}

// ── Regression: multiline containers, sorted header paragraphs, CRLF error offsets ──────────

#[test]
fn set_inserts_inside_a_multiline_inline_table_whose_closing_brace_shares_the_last_entry_s_line() {
    // Nested: the new key must land in `outer.inner`, never as a sibling in `outer`.
    let nested = "outer = {\n  inner = {\n    a = 1 },\n}\n";
    let n1 = set_value(nested, "outer.inner.b", "2").unwrap();
    assert_eq!(
        n1,
        "outer = {\n  inner = {\n    a = 1,\n    b = 2,\n  },\n}\n"
    );
    let p1 = parse(&n1).unwrap();
    assert_eq!(query(&p1, "outer.inner.a"), Some(Value::Int(1)));
    assert_eq!(query(&p1, "outer.inner.b"), Some(Value::Int(2)));
    assert_eq!(query(&p1, "outer.b"), None);

    // Top level, with and without a trailing comma before `}`.
    assert_eq!(
        set_value("t = {\n  a = 1 }\n", "t.b", "2").unwrap(),
        "t = {\n  a = 1,\n  b = 2,\n}\n"
    );
    assert_eq!(
        set_value("t = {\n  a = 1, }\n", "t.b", "2").unwrap(),
        "t = {\n  a = 1,\n  b = 2,\n}\n"
    );
    // CRLF keeps CRLF on both new lines.
    assert_eq!(
        set_value("t = {\r\n  a = 1 }\r\n", "t.b", "2").unwrap(),
        "t = {\r\n  a = 1,\r\n  b = 2,\r\n}\r\n"
    );
    // First entry on the `{` line, last entry sharing the `}` line.
    assert_eq!(
        set_value("t = { a = 1,\n  b = 2 }\n", "t.c", "3").unwrap(),
        "t = { a = 1,\n  b = 2,\n  c = 3,\n}\n"
    );
}

#[test]
fn del_in_multiline_arrays_and_inline_tables_keeps_sibling_and_standalone_comments() {
    // Last element sharing its line with the closing delimiter.
    let last_arr = "arr = [\n  1, # keep comment on 1\n  # keep standalone comment\n  2]\n";
    assert_eq!(
        delete_path(last_arr, "arr[1]").unwrap(),
        "arr = [\n  1, # keep comment on 1\n  # keep standalone comment\n]\n"
    );
    let last_tbl = "t = {\n  a = 1, # keep a\n  # keep standalone\n  b = 2}\n";
    assert_eq!(
        delete_path(last_tbl, "t.b").unwrap(),
        "t = {\n  a = 1, # keep a\n  # keep standalone\n}\n"
    );

    // First element sharing its line with the opening delimiter.
    assert_eq!(
        delete_path("arr = [1,\n  # comment on 2\n  2,\n]\n", "arr[0]").unwrap(),
        "arr = [\n  # comment on 2\n  2,\n]\n"
    );
    assert_eq!(
        delete_path("t = {a = 1,\n  # about b\n  b = 2,\n}\n", "t.a").unwrap(),
        "t = {\n  # about b\n  b = 2,\n}\n"
    );

    // Comments between a value and its comma survive, for a sole element and for a first element.
    assert_eq!(
        delete_path("arr = [\n  1\n  # keep\n  ,\n]\n", "arr[0]").unwrap(),
        "arr = [\n  # keep\n]\n"
    );
    assert_eq!(
        delete_path("arr = [\n  1\n  # keep\n  , 2,\n]\n", "arr[0]").unwrap(),
        "arr = [\n  # keep\n  2,\n]\n"
    );

    // Last element on the previous comma's line takes that comma and its own comment with it.
    assert_eq!(
        delete_path("arr = [\n  1, 2 # two\n]\n", "arr[1]").unwrap(),
        "arr = [\n  1\n]\n"
    );
}

#[test]
fn format_with_sort_keys_keeps_every_header_comment_paragraph_above_the_sorted_entries() {
    let root = "# one\n\n# two\n\n# three\n\n# about b\nb = 2\na = 1\n\n# trailer\n";
    let f1 = format_with(root, 2, true).unwrap();
    assert_eq!(
        f1,
        "# one\n\n# two\n\n# three\n\na = 1\n# about b\nb = 2\n\n# trailer\n"
    );
    assert_eq!(format_with(&f1, 2, true).unwrap(), f1);

    let tbl = "[t]\n# one\n\n# two\n\nz = 1\ny = 2\n";
    let f2 = format_with(tbl, 2, true).unwrap();
    assert_eq!(f2, "[t]\n# one\n\n# two\n\ny = 2\nz = 1\n");
    assert_eq!(format_with(&f2, 2, true).unwrap(), f2);
}

#[test]
fn set_reports_trailing_content_errors_at_raw_byte_offsets_in_crlf_values() {
    let (crlf_line, crlf_col, crlf_off) =
        refused_at(set_value("a = 1\r\n", "a", "\"\"\"x\r\ny\"\"\"\r\nb = 2"));
    // Offset 10 is the `\r` right after the closing `"""` in the caller's raw bytes.
    assert_eq!(crlf_line, 2);
    assert_eq!(crlf_col, 5);
    assert_eq!(crlf_off, 10);

    let (lf_line, lf_col, lf_off) =
        refused_at(set_value("a = 1\n", "a", "\"\"\"x\ny\"\"\"\nb = 2"));
    assert_eq!(lf_line, 2);
    assert_eq!(lf_col, 5);
    assert_eq!(lf_off, 9);
}

#[test]
fn set_reports_value_errors_at_offsets_into_the_untrimmed_input_past_leading_spaces_utf_8_and_crlf()
{
    // Grammar error caught by the full-document probe: `@` is byte 8 of the input as written.
    let (g_line, g_col, g_off) = refused_at(set_value("a = 1\r\n", "a", "[\"é\",\r\n@]"));
    assert_eq!(g_line, 2);
    assert_eq!(g_col, 1);
    assert_eq!(g_off, 8);

    // Trailing content after a value with two leading spaces: the `\r` after `]` is byte 12.
    let (t_line, t_col, t_off) = refused_at(set_value("a = 1\r\n", "a", "  [\"é\",\r\n1]\r\nb=2"));
    assert_eq!(t_line, 2);
    assert_eq!(t_col, 3);
    assert_eq!(t_off, 12);
}

#[test]
fn cst_keys_arrays_and_inline_tables_keep_every_item_past_their_first_reservation() {
    let src = "a.b.c = 1\n\n[x.y.z]\ne = []\none = [1]\ntwo = [1, 2]\nfive = [1, 2, 3, 4, 5]\nt0 = {}\nt1 = { k = 1 }\nt3 = { k = 1, l.m = 2, n = 3 }\n";
    assert_eq!(format(src).unwrap(), src);
    let doc = cst::parse(src, Spec::V1_1);
    let entry = |section: usize, i: usize| match &doc.sections[section].lines[i] {
        Line::Entry(e) => e,
        other => panic!("{other:?}"),
    };
    let root = entry(0, 0);
    assert_eq!((root.keys.len(), &*root.keys[2].name), (3, "c"));
    assert_eq!(doc.sections[1].keys.len(), 3);
    assert_eq!(array(entry(1, 0)).items.len(), 0);
    assert_eq!(array(entry(1, 3)).items.len(), 5);
    assert_eq!(table(entry(1, 4)).items.len(), 0);
    let t3 = table(entry(1, 6));
    assert_eq!(t3.items.len(), 3);
    let keys = &t3.items[1].keys;
    assert_eq!((keys.len(), &*keys[1].name), (2, "m"));
}

#[test]
fn format_preserves_space_separated_datetimes_crlf_multiline_scalars_and_inline_empty_containers() {
    let dt = "a = 2020-01-01 12:00:00   # keep\nb = [2020-01-01 12:00:00 , 42]\nc = { t = 2020-01-01 12:00:00 }\nd = 2020-01-01 12:00:00";
    assert_eq!(
        format(dt).unwrap(),
        "a = 2020-01-01 12:00:00 # keep\nb = [2020-01-01 12:00:00, 42]\nc = { t = 2020-01-01 12:00:00 }\nd = 2020-01-01 12:00:00\n"
    );
    let crlf_ml = "s = \"\"\"\r\nline1\r\nline2\"\"\"\r\ndt = 2020-01-01 12:00:00\r\n";
    assert_eq!(
        format(crlf_ml).unwrap(),
        "s = \"\"\"\nline1\nline2\"\"\"\ndt = 2020-01-01 12:00:00\n"
    );
    let lf_ml = "s = \"\"\"\nline1\nline2\"\"\"\n";
    assert_eq!(format(lf_ml).unwrap(), lf_ml);
    // Empty newline-only nested containers still collapse inline without forcing outer multiline.
    assert_eq!(
        format("a = [[\n]]\nb = [{\n}]\nc = [{ x = [\n] }]\n").unwrap(),
        "a = [[]]\nb = [{}]\nc = [{ x = [] }]\n"
    );
    // Sort-keys boundary section counts (0, 1, 2 named tables) and 1-entry inline table.
    let s1 = "t = { z = 1 }\n\n[only]\nb = 2\na = 1\n";
    assert_eq!(
        format_with(s1, 2, true).unwrap(),
        "t = { z = 1 }\n\n[only]\na = 1\nb = 2\n"
    );
}

#[test]
fn format_toml_string_escapes_across_simd_block_boundaries_in_long_strings() {
    let pad = "a".repeat(40);
    // Pure ASCII and multibyte UTF-8 (bytes >= 128 are never escaped).
    let ascii = "abcdefghij".repeat(12);
    assert_eq!(quoted(&ascii), format!("\"{ascii}\""));
    let utf8 = "Ãé😀x".repeat(20);
    assert_eq!(quoted(&utf8), format!("\"{utf8}\""));
    // Quote and backslash at offsets around the 32-byte block edges.
    let offs = [0, 31, 32, 33, 63, 64];
    let mut k = 0;
    while k < 6 {
        let off = offs[k];
        let head = "b".repeat(off);
        let tail = "c".repeat(120 - off);
        assert_eq!(
            quoted(&format!("{head}\"{tail}")),
            format!("\"{head}\\\"{tail}\"")
        );
        assert_eq!(
            quoted(&format!("{head}\\{tail}")),
            format!("\"{head}\\\\{tail}\"")
        );
        assert_eq!(
            quoted(&format!("{head}é\t{tail}")),
            format!("\"{head}é\\t{tail}\"")
        );
        k += 1;
    }
    // Control bytes (0x00, 0x08, 0x1f, 0x7f).
    let b_nul = format!("{pad}\0{pad}{pad}");
    let b_bs = format!("{pad}\u{8}{pad}{pad}");
    let b_us = format!("{pad}\u{1f}{pad}{pad}");
    let b_del = format!("{pad}\u{7f}{pad}{pad}");
    assert_eq!(quoted(&b_nul), format!("\"{pad}\\u0000{pad}{pad}\""));
    assert_eq!(quoted(&b_bs), format!("\"{pad}\\b{pad}{pad}\""));
    assert_eq!(quoted(&b_us), format!("\"{pad}\\u001F{pad}{pad}\""));
    assert_eq!(quoted(&b_del), format!("\"{pad}\\u007F{pad}{pad}\""));
}

#[test]
fn set_indents_empty_nested_multiline_inline_tables_and_keeps_tight_shared_closing_braces_intact() {
    // Empty nested multiline inline table inherits outer line indent + 2 spaces (LF and CRLF).
    let empty_nested = "outer = {\n  inner = {\n    # keep\n  },\n}\n";
    let r1 = set_value(empty_nested, "outer.inner.a", "1").unwrap();
    assert_eq!(
        r1,
        "outer = {\n  inner = {\n    # keep\n    a = 1,\n  },\n}\n"
    );
    assert_eq!(
        query(&parse(&r1).unwrap(), "outer.inner.a"),
        Some(Value::Int(1))
    );

    let empty_crlf = "outer = {\r\n  inner = {\r\n    # keep\r\n  },\r\n}\r\n";
    assert_eq!(
        set_value(empty_crlf, "outer.inner.a", "1").unwrap(),
        "outer = {\r\n  inner = {\r\n    # keep\r\n    a = 1,\r\n  },\r\n}\r\n"
    );

    // Tight adjacent closing braces `}}` and trailing comment after shared-line `}`.
    let tight = "outer = {\n  inner = {\n    a = 1 }}\n";
    let r2 = set_value(tight, "outer.inner.b", "2").unwrap();
    assert_eq!(r2, "outer = {\n  inner = {\n    a = 1,\n    b = 2,\n  }}\n");
    let p2 = parse(&r2).unwrap();
    assert_eq!(query(&p2, "outer.inner.b"), Some(Value::Int(2)));
    assert_eq!(query(&p2, "outer.b"), None);

    let commented = "outer = {\n  inner = {\n    a = 1 } # keep\n}\n";
    assert_eq!(
        set_value(commented, "outer.inner.b", "2").unwrap(),
        "outer = {\n  inner = {\n    a = 1,\n    b = 2,\n  } # keep\n}\n"
    );

    // Single-line nested and trailing-comment inline tables.
    assert_eq!(
        set_value("t = { a = { b = 1 } }\n", "t.a.c", "2").unwrap(),
        "t = { a = { b = 1, c = 2 } }\n"
    );
    assert_eq!(
        set_value("t = { a = 1 } # keep\n", "t.b", "2").unwrap(),
        "t = { a = 1, b = 2 } # keep\n"
    );
    assert_eq!(
        set_value("t = {}\n", "t.a", "1").unwrap(),
        "t = { a = 1 }\n"
    );
}

#[test]
fn del_drops_leading_comma_last_element_lines_cleanly_and_keeps_trailing_container_comments() {
    let lead_arr = "arr = [\n  1\n  # keep\n  , 2 # drop\n]\n";
    assert_eq!(
        delete_path(lead_arr, "arr[1]").unwrap(),
        "arr = [\n  1\n  # keep\n]\n"
    );

    let lead_crlf = "arr = [\r\n  1\r\n  # keep\r\n  , 2,\r\n]\r\n";
    assert_eq!(
        delete_path(lead_crlf, "arr[1]").unwrap(),
        "arr = [\r\n  1\r\n  # keep\r\n]\r\n"
    );

    let lead_close = "t = {\n  a = 1\n  # keep\n  , b = 2 } # outer\n";
    assert_eq!(
        delete_path(lead_close, "t.b").unwrap(),
        "t = {\n  a = 1\n  # keep\n} # outer\n"
    );

    let lead_nested = "outer = {\n  inner = {\n    a = 1\n    # keep\n    , b = 2 },\n}\n";
    assert_eq!(
        delete_path(lead_nested, "outer.inner.b").unwrap(),
        "outer = {\n  inner = {\n    a = 1\n    # keep\n  },\n}\n"
    );

    assert_eq!(
        delete_path("t = { a = 1, b = 2 } # keep\n", "t.b").unwrap(),
        "t = { a = 1 } # keep\n"
    );
    assert_eq!(
        delete_path("t = { a = 1, b = 2 } # keep\n", "t.a").unwrap(),
        "t = { b = 2 } # keep\n"
    );
    assert_eq!(
        delete_path("t = { a = 1 } # keep\n", "t.a").unwrap(),
        "t = {} # keep\n"
    );
}

#[test]
fn raw_offset_handles_empty_past_end_lone_cr_utf_8_and_escaped_quote_crlf_values() {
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
    for blank in ["", "   \t"] {
        let off = refused_at(set_value("a = 1\n", "a", blank)).2;
        assert_eq!(off, 0);
    }
    let esc_off = refused_at(set_value("a = 1\r\n", "a", "  \"x\\\"y\"\r\nb = 2")).2;
    // `  ` (2) + `"x\"y"` (6) = 8, pointing at `\r`.
    assert_eq!(esc_off, 8);
}

#[test]
fn format_preserves_crlf_multi_paragraph_head_comments_and_cst_edits_spill_aot_hash_slots() {
    let crlf_heads = "# first\r\n# first-b\r\n\r\n# second\r\n\r\nb = 2\r\na = 1\r\n";
    let fh = format_with(crlf_heads, 2, true).unwrap();
    assert_eq!(fh, "# first\n# first-b\n\n# second\n\na = 1\nb = 2\n");
    assert_eq!(format_with(&fh, 2, true).unwrap(), fh);

    let only_comments = "# p1\r\n\r\n# p2\r\n\r\n# p3\r\n";
    let fc = format_with(only_comments, 2, true).unwrap();
    assert_eq!(fc, "# p1\n\n# p2\n\n# p3\n");
    assert_eq!(format_with(&fc, 2, true).unwrap(), fc);

    // 34 distinct `[[aN]]` groups exceed SMALL_TABLE_LIMIT (16) and the 64-slot rehash threshold (32).
    let mut out = String::new();
    for i in 0..34 {
        out.push_str(&format!("[[a{i}]]\nv = {i}\n[[a{i}]]\nv = {}\n", i + 100));
    }
    let src = out;
    let updated = set_value(&src, "a33[-1].v", "999").unwrap();
    let parsed = parse(&updated).unwrap();
    assert_eq!(query(&parsed, "a0[0].v"), Some(Value::Int(0)));
    assert_eq!(query(&parsed, "a33[0].v"), Some(Value::Int(33)));
    assert_eq!(query(&parsed, "a33[1].v"), Some(Value::Int(999)));
    let removed = delete_path(&updated, "a16[0]").unwrap();
    assert_eq!(
        query(&parse(&removed).unwrap(), "a16[0].v"),
        Some(Value::Int(116))
    );
}

#[test]
fn is_valid_bare_key_handles_simd_block_boundaries_and_reject_bytes() {
    let mut all64 = String::new();
    for _ in 0..64 {
        all64.push('a')
    }
    for n in [0, 1, 15, 16, 17, 31, 32, 33, 64] {
        assert_eq!(is_bare_key(&all64[..n]), n > 0);
    }
    let long_ok = "abcdefghijklmnopq-_09AZaz";
    assert!(is_bare_key(long_ok));
    let bads = ["a b", "a.b", "a/b", "ä"];
    for bad in bads {
        assert!(!is_bare_key(bad));
    }
    assert_eq!(edit::dotted([long_ok]), long_ok);
    assert_eq!(edit::dotted(["a b"]), "\"a b\"");
}

#[test]
fn bracket_index_parsing_enforces_u64_and_i64_bounds_without_slicing_the_path() {
    let max_seg = segs("a[9223372036854775807]");
    assert_eq!(max_seg[1], Seg::Index(9223372036854775807));
    let min_neg = segs("a[-9223372036854775807]");
    assert_eq!(min_neg[1], Seg::Index(-9223372036854775807));
    for bad in [
        "a[9223372036854775808]",
        "a[-9223372036854775808]",
        "a[18446744073709551616]",
        "a[-18446744073709551616]",
        "a[999999999999999999999999999999999999]",
    ] {
        assert!(parse_segments(bad).is_err());
    }
    let parts = segs("a[0].b[12]");
    assert_eq!(parts, [key("a"), Seg::Index(0), key("b"), Seg::Index(12)]);
}

#[test]
fn del_removes_wide_dotted_subtrees_from_inline_tables_in_one_splice_preserving_comments_and_siblings()
 {
    // 2000 dotted siblings interleaved with unrelated entries and standalone comments.
    let mut src_buf = String::new();
    src_buf.push_str("t = {\n  # keep top\n  first = 1, # keep first\n");
    for i in 0..1000 {
        src_buf.push_str(&format!("  drop.k{i} = {i}, # drop {i}\n"));
    }
    src_buf.push_str("  # keep mid\n  mid = \"ok\", # keep mid entry\n");
    for i in 1000..2000 {
        src_buf.push_str(&format!("  drop.k{i} = {i}, # drop {i}\n"));
    }
    src_buf.push_str("  # keep bottom\n  last = true,\n  # keep trailer\n}\n");
    let wide_out = delete_path(&src_buf, "t.drop").unwrap();
    assert_eq!(
        wide_out,
        "t = {\n  # keep top\n  first = 1, # keep first\n  # keep mid\n  mid = \"ok\", # keep mid entry\n  # keep bottom\n  last = true,\n  # keep trailer\n}\n"
    );
    let parsed = parse(&wide_out).unwrap();
    assert_eq!(query(&parsed, "t.drop"), None);
    assert_eq!(query(&parsed, "t.first"), Some(Value::Int(1)));
    assert_eq!(query(&parsed, "t.mid"), Some(Value::Str("ok".into())));
    assert_eq!(query(&parsed, "t.last"), Some(Value::Bool(true)));

    // 2000 consecutive dotted siblings sharing one line inside a multiline inline table.
    let mut one_line = String::new();
    one_line.push_str("t = {\n  # keep\n  ");
    for i in 0..2000 {
        one_line.push_str(&format!("drop.k{i} = {i}, "));
    }
    one_line.push_str("keep = 7,\n}\n");
    assert_eq!(
        delete_path(&one_line, "t.drop").unwrap(),
        "t = {\n  # keep\n  keep = 7,\n}\n"
    );

    // 1000 dotted siblings interleaved with kept siblings on a single line (many runs on one line).
    let mut inter_src = String::new();
    let mut inter_want = String::new();
    inter_src.push_str("t = {\n  ");
    inter_want.push_str("t = {\n  ");
    for i in 0..1000 {
        inter_src.push_str(&format!("drop.k{i} = {i}, k{i} = {i}, "));
        inter_want.push_str(&format!("k{i} = {i}, "));
    }
    inter_src.push_str("tail = 0\n}\n");
    inter_want.push_str("tail = 0\n}\n");
    assert_eq!(delete_path(&inter_src, "t.drop").unwrap(), inter_want);

    // Trailing deleted siblings, shared delimiters, leading commas, pre-comma comments, and CRLF.
    assert_eq!(
        delete_path("t = {\n  b = 1, a.x = 2, a.y = 3 }\n", "t.a").unwrap(),
        "t = {\n  b = 1 }\n"
    );
    assert_eq!(
        delete_path("t = {\n  b = 1, a.x = 2, a.y = 3\n}\n", "t.a").unwrap(),
        "t = {\n  b = 1\n}\n"
    );
    assert_eq!(
        delete_path("t = {\n  b = 1, a.x = 2,\n  a.y = 3,\n}\n", "t.a").unwrap(),
        "t = {\n  b = 1\n}\n"
    );
    assert_eq!(
        delete_path("t = {\n  a.x = 1, b = 2, a.y = 3, a.z = 4\n}\n", "t.a").unwrap(),
        "t = {\n  b = 2\n}\n"
    );
    assert_eq!(
        delete_path("t = {\n  b = 1\n  # keep\n  , a.x = 2, a.y = 3 }\n", "t.a").unwrap(),
        "t = {\n  b = 1\n  # keep\n}\n"
    );
    assert_eq!(
        delete_path(
            "t = {\n  a.x = 1 # d1\n  # keep between\n  , a.y = 2, # d2\n  b = 3,\n}\n",
            "t.a"
        )
        .unwrap(),
        "t = {\n  # keep between\n  b = 3,\n}\n"
    );
    assert_eq!(
        delete_path(
            "t = {\n  a.x = 1 # d1\n  # keep between\n  , a.y = 2, # d2\n}\n",
            "t.a"
        )
        .unwrap(),
        "t = {\n  # keep between\n}\n"
    );
    assert_eq!(
        delete_path("t = { a.x = 1, a.y = 2,\n  b = 3,\n}\n", "t.a").unwrap(),
        "t = {\n  b = 3,\n}\n"
    );
    assert_eq!(
        delete_path(
            "outer = {\n  inner = {\n    # keep\n    a.x = 1, a.y = 2 },\n}\n",
            "outer.inner.a"
        )
        .unwrap(),
        "outer = {\n  inner = {\n    # keep\n  },\n}\n"
    );
    assert_eq!(
        delete_path("t = {\n  a.x = 1,\n  a.y = 2,\n}\n", "t.a").unwrap(),
        "t = {}\n"
    );
    assert_eq!(
        delete_path("t = {\n  # stay\n  a.x = 1,\n  a.y = 2,\n}\n", "t.a").unwrap(),
        "t = {\n  # stay\n}\n"
    );
    assert_eq!(
        delete_path(
            "t = {\r\n  # keep\r\n  a.x = 1,\r\n  b = 2,\r\n  a.y = 3,\r\n}\r\n",
            "t.a"
        )
        .unwrap(),
        "t = {\r\n  # keep\r\n  b = 2,\r\n}\r\n"
    );

    // Pre-comma comment split-run guard runs before consuming the kept sibling's comma.
    assert_eq!(
        delete_path("t = {\n  b = 1, a.x = 2\n  # keep\n  ,\n}\n", "t.a").unwrap(),
        "t = {\n  b = 1,\n  # keep\n}\n"
    );
    assert_eq!(
        delete_path("t = {\n  b = 1, a = 2\n  # keep\n  ,\n}\n", "t.a").unwrap(),
        "t = {\n  b = 1,\n  # keep\n}\n"
    );
    assert_eq!(
        delete_path(
            "t = {\n  b = 1, a.x = 2\n  # keep\n  ,\n  a.y = 3,\n}\n",
            "t.a"
        )
        .unwrap(),
        "t = {\n  b = 1,\n  # keep\n}\n"
    );

    // Non-line-owning comma keeps surrounding horizontal whitespace; line-owning comma drops its line.
    assert_eq!(
        delete_path("t = {\n  b = 1, a.x = 2  \n}\n", "t.a").unwrap(),
        "t = {\n  b = 1  \n}\n"
    );
    assert_eq!(
        delete_path("t = {\n  b = 1, a = 2  \n}\n", "t.a").unwrap(),
        "t = {\n  b = 1  \n}\n"
    );
    assert_eq!(
        delete_path("t = {\n  b = 1, a.x = 2, a.y = 3  \n}\n", "t.a").unwrap(),
        "t = {\n  b = 1  \n}\n"
    );
    assert_eq!(
        delete_path("t = {\n  b = 1 , a.x = 2  \n}\n", "t.a").unwrap(),
        "t = {\n  b = 1   \n}\n"
    );
    assert_eq!(
        delete_path("t = {\n  b = 1, a.x = 2,  \n}\n", "t.a").unwrap(),
        "t = {\n  b = 1  \n}\n"
    );
    assert_eq!(
        delete_path("t = {\n  b = 1\n  , a.x = 2  \n}\n", "t.a").unwrap(),
        "t = {\n  b = 1\n}\n"
    );

    // Single-line TOML 1.0 and 1.1 multi-sibling dotted deletion.
    assert_eq!(
        edit::edit(
            b"t = { a.b = 1, x = 2, a.c = 3, a.d = 4 }\n",
            &[del_op("t.a")],
            Spec::V1_0
        )
        .unwrap(),
        "t = { x = 2 }\n"
    );
    assert_eq!(
        edit::edit(
            b"t = { a.b = 1, a.c = 2, x = 3 }\n",
            &[del_op("t.a")],
            Spec::V1_0
        )
        .unwrap(),
        "t = { x = 3 }\n"
    );
    assert_eq!(
        delete_path("t = { x = 3, a.b = 1, a.c = 2, }\n", "t.a").unwrap(),
        "t = { x = 3 }\n"
    );
    assert_eq!(
        delete_path("t = { a.b = 1, a.c = 2, }\n", "t.a").unwrap(),
        "t = {}\n"
    );
}

#[test]
fn streaming_fmt_preserves_interior_blank_lines_in_multiline_arrays_and_matches_cst() {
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
    for src in cases {
        for spec in [Spec::V1_0, Spec::V1_1] {
            for indent in [2, 4] {
                let fast = fmt::format(
                    src.as_bytes(),
                    Style {
                        indent,
                        sort: false,
                    },
                    spec,
                )
                .unwrap();
                let cst = fmt::format(src.as_bytes(), Style { indent, sort: true }, spec).unwrap();
                assert_eq!(fast, cst);
            }
        }
    }
    assert_eq!(
        format_with("a = [\n  1,\n\n  2,\n]\n", 2, false).unwrap(),
        "a = [\n  1,\n\n  2,\n]\n"
    );
    assert_eq!(
        format_with("a = [1,\n\n2]\n", 2, false).unwrap(),
        "a = [\n  1,\n\n  2,\n]\n"
    );
}

#[test]
fn batched_edits_match_sequential_execution_on_blank_lines_eof_empty_roots_and_crlf_transitions() {
    // Adjacent deletes collapsing surrounding blank lines.
    let blanks = "a = 1\n\nb = 2\nc = 3\n\nd = 4\n";
    let del_adj = [del_op("b"), del_op("c")];
    assert_batch_parity(blanks, &del_adj, Spec::V1_1);
    assert_batch_parity("a = 1\n\nb = 2\n\nc = 3\n\nd = 4\n", &del_adj, Spec::V1_1);
    assert_batch_parity("a = 1\n\nb = 2\n\n\nc = 3\n\nd = 4\n", &del_adj, Spec::V1_1);

    // No trailing newline: replace + insert, multi-insert, and empty comment-only file.
    let no_eol_ops = [set_op("a", "10"), set_op("b", "20"), set_op("c", "30")];
    assert_batch_parity("a = 1", &no_eol_ops, Spec::V1_1);
    assert_batch_parity(
        "[s]\n  x = 1",
        &[set_op("s.y", "2"), set_op("s.z", "3")],
        Spec::V1_1,
    );
    assert_batch_parity("[s]", &[set_op("s.x", "1"), set_op("s.y", "2")], Spec::V1_1);
    assert_batch_parity(
        "# only comment",
        &[set_op("x", "1"), set_op("y", "2")],
        Spec::V1_1,
    );
    assert_batch_parity(
        "",
        &[set_op("x", "1"), set_op("y", "2"), set_op("z", "3")],
        Spec::V1_1,
    );

    // Empty root before [table] inserts double-EOL only once.
    assert_batch_parity(
        "# top\n[s]\nx = 1\n",
        &[
            set_op("r1", "1"),
            set_op("r2", "2"),
            set_op("r3", "3"),
            set_op("s.x", "9"),
        ],
        Spec::V1_1,
    );

    // Pure CRLF batch preserves CRLF across replaces and chained inserts.
    let crlf_doc = "a = 1\r\nb = 2\r\n[s]\r\n  x = 3\r\n";
    assert_batch_parity(
        crlf_doc,
        &[
            set_op("a", "10"),
            set_op("s.x", "30"),
            set_op("s.y", "40"),
            set_op("s.z", "50"),
            set_op("c", "60"),
        ],
        Spec::V1_1,
    );

    // CRLF -> LF flip when line 1 value introduces an earlier LF newline.
    assert_batch_parity(
        crlf_doc,
        &[set_op("a", "\"\"\"m\nn\"\"\""), set_op("s.y", "40")],
        Spec::V1_1,
    );

    // LF -> CRLF flip when line 1 value introduces an earlier CRLF newline.
    assert_batch_parity(
        "a = 1\n[s]\nx = 2\n",
        &[set_op("a", "\"\"\"m\r\nn\"\"\""), set_op("s.y", "40")],
        Spec::V1_1,
    );

    // Mixed LF/CRLF where deleting line 1 flips the first EOL from LF to CRLF.
    assert_batch_parity(
        "a = 1\nb = 2\r\n[s]\r\nx = 3\r\n",
        &[del_op("a"), set_op("s.y", "40")],
        Spec::V1_1,
    );

    // All missing if_exists deletes and 0/1-op edge cases.
    assert_batch_parity("a = 1\n", &[], Spec::V1_1);
    assert_batch_parity("a = 1\n", &[del_if_op("nope")], Spec::V1_1);
    assert_batch_parity(
        "a = 1\n",
        &[del_if_op("nope1"), del_if_op("nope2")],
        Spec::V1_1,
    );
    assert_batch_parity("a = [", &[set_op("a", "1"), set_op("b", "2")], Spec::V1_1);

    // Nesting-depth overflow (> 64 containers) keeps exact sequential error even when a later op shifts offsets.
    let mut deep = String::new();
    for _ in 0..64 {
        deep.push('[')
    }
    for _ in 0..64 {
        deep.push(']')
    }
    assert_batch_parity(
        "a = 1\nb = [0]\n",
        &[set_op("b[0]", &deep), set_op("a", "99999999")],
        Spec::V1_1,
    );
    assert_batch_parity(
        "a = 1\nb = [0]\n",
        &[set_op("b[0]", &deep), del_op("missing")],
        Spec::V1_1,
    );

    // Dotted key insert/delete and section delete interleaved with batched edits.
    let dotted_doc = "x = 1\n[s]\nd.a = 1\nd.b = 2\nkeep = 3\n\n[drop]\na = 1\nb = 2\n";
    assert_batch_parity(
        dotted_doc,
        &[
            set_op("x", "2"),
            set_op("s.d.c", "3"),
            set_op("drop.c", "3"),
            del_op("drop"),
            del_op("s.d"),
            set_op("s.d.z", "9"),
        ],
        Spec::V1_1,
    );
}

#[test]
fn format_bytes_with_rejects_indent_above_64_and_bounds_indent_cols() {
    let src = "a = [\n1,\n]\n";
    let ok64 = format_with(src, 64, false).unwrap();
    let pad64 = " ".repeat(64);
    assert_eq!(ok64, format!("a = [\n{pad64}1,\n]\n"));

    // The options are where a larger indent is refused, so the printer has nothing to bound.
    for bad in ["65", "1000000000", "18446744073709551615"] {
        let _world = world::enter(world::Stdout::Capture);
        world::feed(src);
        assert_eq!(exec(&["fmt", "--indent", bad]), 2);
        assert!(stderr().contains("--indent"));
        assert_eq!(stdout(), "");
    }
}

#[test]
fn delete_inline_entries_ignores_invalid_spans_and_out_of_range_indices() {
    let remove = |src: &str, span: Range<usize>, table: &Container, chosen: &[usize]| {
        edit::apply(src, remove_entries(src, span, table, chosen))
    };
    let zero_src = "t = {}";
    let zero_tbl = Container {
        multiline: false,
        items: vec![],
        trailing: vec![],
    };
    assert_eq!(remove(zero_src, 0..0, &zero_tbl, &[0]), zero_src);

    for src in ["t = { a = 1, b = 2 }\n", "t = {\n  a = 1,\n  b = 2,\n}\n"] {
        let doc = cst::parse(src, Spec::V1_1);
        let Line::Entry(entry) = &doc.sections[0].lines[0] else {
            panic!()
        };
        let span = &entry.value.span;
        assert_eq!(remove(src, span.clone(), table(entry), &[99]), src);
        assert_eq!(remove(src, span.clone(), table(entry), &[0, 99]), src);
    }
}
