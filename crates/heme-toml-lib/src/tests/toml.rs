//! `pkg/toml/toml_tests.blood`.
#[allow(unused_imports)]
use crate::tests_cst_path::*;
#[allow(unused_imports)]
use crate::tests_edit_fmt::*;
#[allow(unused_imports)]
use crate::tests_rules::*;
use crate::*;

pub(crate) fn rejects(text: &str) -> bool {
    match 'try_1: {
        let _ = match parse(text) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(Error { .. }) => true,
    }
}

pub(crate) fn error_of(text: &str) -> Option<Error> {
    match 'try_2: {
        let _ = match parse(text) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    }
}

pub(crate) fn rejects_bytes(bytes: &Vec<u8>) -> bool {
    match 'try_3: {
        let _ = match parse_bytes(bytes) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(Error { .. }) => true,
    }
}

pub(crate) fn rejects_with(src: &str, spec: Spec) -> bool {
    match 'try_4: {
        let _ = match parse_with(src, spec) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(Error { .. }) => true,
    }
}

pub(crate) fn all_rejected(cases: &Vec<Str>) -> bool {
    for c in cases.iter() {
        if !rejects(c) {
            return false;
        }
    }
    true
}

pub(crate) fn all_rejected_v10(cases: &Vec<Str>) -> bool {
    for c in cases.iter() {
        if !rejects_with(c, Spec::V1_0) {
            return false;
        }
    }
    true
}

pub(crate) fn all_accepted(cases: &Vec<Str>) -> bool {
    for c in cases.iter() {
        if rejects(c) {
            return false;
        }
    }
    true
}

pub(crate) fn str_is(v: &Value, key: &str, want: &str) -> bool {
    match v.get_str(key) {
        Some(got) => got == *want,
        None => false,
    }
}

pub(crate) fn int_is(v: &Value, key: &str, want: i64) -> bool {
    match v.get_int(key) {
        Some(got) => got == want,
        None => false,
    }
}

pub(crate) fn bool_is(v: &Value, key: &str, want: bool) -> bool {
    match v.get_bool(key) {
        Some(got) => got == want,
        None => false,
    }
}

pub(crate) fn date_is(v: &Value, key: &str, want: &str, want_kind: DateKind) -> bool {
    match v.get(key) {
        Some(mut got) => match &mut got {
            Value::DateTime { raw, kind } => {
                let raw = rt::deep::take(raw);
                let kind = *kind;
                raw == *want && same_kind(kind, want_kind)
            }
            _ => false,
        },
        None => false,
    }
}

pub(crate) fn same_kind(a: DateKind, b: DateKind) -> bool {
    match a {
        DateKind::OffsetDateTime => matches!(b, DateKind::OffsetDateTime),
        DateKind::LocalDateTime => matches!(b, DateKind::LocalDateTime),
        DateKind::LocalDate => matches!(b, DateKind::LocalDate),
        DateKind::LocalTime => matches!(b, DateKind::LocalTime),
    }
}

pub(crate) fn float_of(v: &Value, key: &str) -> f64 {
    match v.get(key) {
        Some(got) => match got {
            Value::Float(x) => x,
            _ => 0.0,
        },
        None => 0.0,
    }
}

pub(crate) fn len_is(v: &Value, key: &str, want: u64) -> bool {
    match v.get(key) {
        Some(mut got) => match &mut got {
            Value::Array(items) => {
                let items = rt::deep::take(items);
                items.len() as u64 == want
            }
            Value::Table(entries) => {
                let entries = rt::deep::take(entries);
                entries.len() as u64 == want
            }
            _ => false,
        },
        None => false,
    }
}

pub(crate) fn is_valid_json(text: &str) -> bool {
    match 'try_8: {
        let _ = match rt::json::decode::<rt::json::Value>(text) {
            Ok(v) => v,
            Err(e) => break 'try_8 Err(e),
        };
        Ok(true)
    } {
        Ok(v) => v,
        Err(Bad { .. }) => false,
    }
}

#[test]
fn error_spans_report_exact_line_col_and_raw_byte_offset_across_crlf_inputs() {
    rt::testing::check(|| {
        match error_of("a = 1\r\nb = [") {
            Some(e) => {
                assert_eq!(e.line, 2);
                assert_eq!(e.col, 6);
                assert_eq!(e.offset, 12);
            }
            None => {
                assert!(false);
            }
        }
        match error_of("a = 1\r\n[bad") {
            Some(e) => {
                assert_eq!(e.line, 2);
                assert_eq!(e.col, 5);
                assert_eq!(e.offset, 11);
            }
            None => {
                assert!(false);
            }
        }
        match error_of("a = True") {
            Some(e) => {
                assert_eq!(e.line, 1);
                assert_eq!(e.col, 5);
                assert_eq!(e.offset, 4);
                assert_eq!(&*e.msg, "expected a value");
                Ok(())
            }
            None => {
                {
                    assert!(false);
                };
                Ok(())
            }
        }
    });
}

#[test]
fn every_scalar_and_typed_value_accessor_behaves_strictly() {
    rt::testing::check(|| {
        let v: Value = parse(
            "s = \"hi\"\ni = 42\nf = 3.5\nb = true\nd = 2024-02-29\narr = [1, 2]\n'c.d' = 9\n[tbl]\nk = \"v\"\n",
        )?;
        assert!(str_is(&v, "s", "hi"));
        assert!(int_is(&v, "i", 42));
        assert!(bool_is(&v, "b", true));
        assert!(float_of(&v, "f") == 3.5);
        assert!(date_is(&v, "d", "2024-02-29", DateKind::LocalDate));
        assert!(int_is(&v, "c.d", 9));
        assert!(len_is(&v, "d", 0) == false);
        match v.get_table("tbl") {
            Some(t) => {
                assert!(str_is(&t, "k", "v"));
            }
            None => {
                assert!(false);
            }
        }
        match v.get_array("arr") {
            Some(items) => {
                assert_eq!(items.len() as u64, 2);
            }
            None => {
                assert!(false);
            }
        }
        // Mismatched types and missing keys return None without deep-copying unrelated subtrees.
        assert!(matches!(v.get("missing"), None));
        assert!(matches!(v.get_str("tbl"), None));
        assert!(matches!(v.get_int("s"), None));
        assert!(matches!(v.get_bool("i"), None));
        assert!(matches!(v.get_table("arr"), None));
        assert!(matches!(v.get_array("tbl"), None));
        // Accessors on a non-table scalar return None.
        let scalar: Value = Value::Int(7);
        assert!(matches!(scalar.get("a"), None));
        assert!(matches!(scalar.get_str("a"), None));
        assert!(matches!(scalar.get_int("a"), None));
        assert!(matches!(scalar.get_bool("a"), None));
        assert!(matches!(scalar.get_table("a"), None));
        assert!(matches!(scalar.get_array("a"), None));
        Ok(())
    });
}

#[test]
fn booleans_are_lowercase_and_exact() {
    rt::testing::check(|| {
        let v: Value = parse("t = true\nf = false\n")?;
        assert!(bool_is(&v, "t", true));
        assert!(bool_is(&v, "f", false));
        assert!(all_rejected(&vec![
            Str::lit("a = True"),
            Str::lit("a = False"),
            Str::lit("a = TRUE"),
            Str::lit("a = FALSE"),
            Str::lit("a = trUe"),
            Str::lit("a = falsE"),
            Str::lit("a = tru"),
            Str::lit("a = fals"),
            Str::lit("a = truer"),
            Str::lit("a = falsey"),
            Str::lit("a = t"),
            Str::lit("a = f")
        ]));
        Ok(())
    });
}

#[test]
fn basic_and_literal_strings_handle_all_toml_1_0_escapes_and_unicode_scalar_bounds() {
    rt::testing::check(|| {
        let v: Value = parse(
            "plain = \"hello world café 😀\"\nesc = \"\\b\\t\\n\\f\\r\\\"\\\\\"\nuni = \"\\u0000\\u007f\\u00e9\\uD7FF\\uE000\\uFFFF\\U0001F600\\U0010FFFF\"\nlit = 'no \\escapes \\u0041 \there'\n",
        )?;
        assert!(str_is(&v, "plain", "hello world café 😀"));
        assert!(str_is(&v, "esc", "\u{8}\t\n\u{c}\r\"\\"));
        assert!(str_is(
            &v,
            "uni",
            "\u{0}\u{7f}é\u{d7ff}\u{e000}\u{ffff}😀\u{10ffff}"
        ));
        assert!(str_is(&v, "lit", "no \\escapes \\u0041 \there"));
        assert!(all_rejected(&vec![
            Str::lit("a = \"\\uD800\""),
            Str::lit("a = \"\\uDBFF\""),
            Str::lit("a = \"\\uDC00\""),
            Str::lit("a = \"\\uDFFF\""),
            Str::lit("a = \"\\uD83D\\uDE00\""),
            Str::lit("a = \"\\U0000D800\""),
            Str::lit("a = \"\\U0000DFFF\""),
            Str::lit("a = \"\\U00110000\""),
            Str::lit("a = \"\\UFFFFFFFF\""),
            Str::lit("a = \"\\u123\""),
            Str::lit("a = \"\\u123g\""),
            Str::lit("a = \"\\U1234567\""),
            Str::lit("a = \"\\u+041\""),
            Str::lit("a = \"\\q\""),
            Str::lit("a = \"\\/\""),
            Str::lit("a = \"\\'\""),
            Str::lit("a = \"\\0\""),
            Str::lit("a = \"\\a\""),
            Str::lit("a = \"\\v\""),
            Str::lit("a = \"\\ \""),
            Str::lit("a = \"\\\n\""),
            Str::lit("a = \"a\nb\""),
            Str::lit("a = \"a\r\nb\""),
            Str::lit("a = 'a\nb'"),
            Str::lit("a = 'a\r\nb'"),
            Str::lit("a = \"unterminated"),
            Str::lit("a = \"\\"),
            Str::lit("a = 'unterminated")
        ]));
        Ok(())
    });
}

#[test]
fn multi_line_strings_trim_first_newline_handle_line_ending_backslash_and_allow_up_to_2_trailing_quotes()
 {
    rt::testing::check(|| {
        assert!(str_is(
            &parse("a = \"\"\"\nhello\nworld\"\"\"")?,
            "a",
            "hello\nworld"
        ));
        assert!(str_is(
            &parse("a = \"\"\"\r\nhello\r\nworld\"\"\"")?,
            "a",
            "hello\nworld"
        ));
        assert!(str_is(
            &parse("a = \"\"\"\n\nonly-first\"\"\"")?,
            "a",
            "\nonly-first"
        ));
        assert!(str_is(
            &parse("a = \"\"\" \nkeep-space\"\"\"")?,
            "a",
            " \nkeep-space"
        ));
        assert!(str_is(
            &parse("a = \"\"\"one \\  \t\n  \t\n   two\"\"\"")?,
            "a",
            "one two"
        ));
        assert!(str_is(
            &parse("a = \"\"\"one \\  \r\n   two\"\"\"")?,
            "a",
            "one two"
        ));
        assert!(str_is(
            &parse("a = \"\"\"\\\\\n  keep\"\"\"")?,
            "a",
            "\\\n  keep"
        ));
        assert!(str_is(&parse("a = \"\"\"\\ \n\"\"\"")?, "a", ""));
        assert!(str_is(&parse("a = \"\"\"\"\"\"")?, "a", ""));
        assert!(str_is(&parse("a = \"\"\"\"\"\"\"")?, "a", "\""));
        assert!(str_is(&parse("a = \"\"\"\"\"\"\"\"")?, "a", "\"\""));
        assert!(str_is(&parse("a = \"\"\"x\"\"\"\"")?, "a", "x\""));
        assert!(str_is(&parse("a = \"\"\"x\"\"\"\"\"")?, "a", "x\"\""));
        assert!(str_is(
            &parse("a = \"\"\"say \"\"hi\"\"\"\"\"")?,
            "a",
            "say \"\"hi\"\""
        ));
        assert!(str_is(
            &parse("a = \"\"\" \"\"\\\" \"\"\"")?,
            "a",
            " \"\"\" "
        ));
        assert!(str_is(&parse("a = \"\"\"\\\"\"\"\"\"\"")?, "a", "\"\"\""));
        assert!(str_is(&parse("a = \"\"\"\\\\\"\"\"\"")?, "a", "\\\""));
        assert!(str_is(
            &parse("a = '''\nraw \\n text'''")?,
            "a",
            "raw \\n text"
        ));
        assert!(str_is(&parse("a = '''\r\nraw'''")?, "a", "raw"));
        assert!(str_is(&parse("a = '''\n\nkeep'''")?, "a", "\nkeep"));
        assert!(str_is(&parse("a = ''''''")?, "a", ""));
        assert!(str_is(&parse("a = '''''''")?, "a", "'"));
        assert!(str_is(&parse("a = ''''''''")?, "a", "''"));
        assert!(str_is(&parse("a = '''x''''")?, "a", "x'"));
        assert!(str_is(&parse("a = '''x'''''")?, "a", "x''"));
        assert!(all_rejected(&vec![
            Str::lit("a = \"\"\"\"\"\"\"\"\""),
            Str::lit("a = \"\"\"x\"\"\"\"\"\""),
            Str::lit("a = \"\"\"a\"\"\"b\"\"\""),
            Str::lit("a = \"\"\"a\"\"\"\"b\"\"\""),
            Str::lit("a = '''''''''"),
            Str::lit("a = '''x''''''"),
            Str::lit("a = '''a'''b'''"),
            Str::lit("a = \"\"\"hi \\ # comment\nthere\"\"\""),
            Str::lit("a = \"\"\"hi \\ x\nthere\"\"\""),
            Str::lit("a = \"\"\"hi \\ \r there\"\"\""),
            Str::lit("a = \"\"\"\rhi\"\"\""),
            Str::lit("a = \"\"\"a\rb\"\"\""),
            Str::lit("a = '''a\rb'''"),
            Str::lit("a = \"\"\"unterminated"),
            Str::lit("a = '''unterminated")
        ]));
        Ok(())
    });
}

#[test]
fn raw_control_characters_0x00_0x08_0x0b_0x1f_and_0x7f_are_rejected_in_all_strings_and_comments() {
    rt::testing::check(|| {
        let mut bad_bytes: Vec<u8> = Vec::new();
        for b in 0u8..32 {
            if b != b'\t' && b != b'\n' {
                bad_bytes.push(b);
            }
        }
        bad_bytes.push(127);
        for &b in bad_bytes.iter() {
            let mut s1: Str = Str::lit("a = \"");
            if b < 128 {
                rt::text::push_byte(&mut s1, b);
            } else {
                s1.push_str(&rt::text::from_scalar(b as u32));
            }
            s1.push_str("\"");
            assert!(rejects(&s1));
            let mut s2: Str = Str::lit("a = \"\"\"");
            if b < 128 {
                rt::text::push_byte(&mut s2, b);
            } else {
                s2.push_str(&rt::text::from_scalar(b as u32));
            }
            s2.push_str("\"\"\"");
            assert!(rejects(&s2));
            let mut s3: Str = Str::lit("a = '");
            if b < 128 {
                rt::text::push_byte(&mut s3, b);
            } else {
                s3.push_str(&rt::text::from_scalar(b as u32));
            }
            s3.push_str("'");
            assert!(rejects(&s3));
            let mut s4: Str = Str::lit("a = '''");
            if b < 128 {
                rt::text::push_byte(&mut s4, b);
            } else {
                s4.push_str(&rt::text::from_scalar(b as u32));
            }
            s4.push_str("'''");
            assert!(rejects(&s4));
            let mut c: Str = Str::lit("# comment ");
            if b < 128 {
                rt::text::push_byte(&mut c, b);
            } else {
                c.push_str(&rt::text::from_scalar(b as u32));
            }
            assert!(rejects(&c));
        }
        // Horizontal tab (0x09) is legal in all four string forms and in comments.
        assert!(all_accepted(&vec![
            Str::lit("a = \"\t\""),
            Str::lit("a = \"\"\"\t\"\"\""),
            Str::lit("a = '\t'"),
            Str::lit("a = '''\t'''"),
            Str::lit("# tab\tcomment\na = 1")
        ]));
        Ok(())
    });
}

#[test]
fn bare_empty_quoted_unicode_quoted_and_dotted_keys_follow_toml_1_0() {
    rt::testing::check(|| {
        let v: Value = parse(
            "\"\" = 0\n\"a b\" = 1\n'c.d' = 2\nx . y . z = 3\n2024-01-01 = 4\n001 = 5\n- = 6\n_ = 7\n1.2 = 8\n\"café\" = 9\n'日本語' = 10\n\"ʎǝʞ\" = 11\n",
        )?;
        assert!(int_is(&v, "", 0));
        assert!(int_is(&v, "a b", 1));
        assert!(int_is(&v, "c.d", 2));
        assert!(int_is(&v, "2024-01-01", 4));
        assert!(int_is(&v, "001", 5));
        assert!(int_is(&v, "-", 6));
        assert!(int_is(&v, "_", 7));
        assert!(int_is(&v, "café", 9));
        assert!(int_is(&v, "日本語", 10));
        assert!(int_is(&v, "ʎǝʞ", 11));
        match v.get("x") {
            Some(x) => match x.get("y") {
                Some(y) => {
                    assert!(int_is(&y, "z", 3));
                }
                None => {
                    assert!(false);
                }
            },
            None => {
                assert!(false);
            }
        }
        match v.get("1") {
            Some(one) => {
                assert!(int_is(&one, "2", 8));
            }
            None => {
                assert!(false);
            }
        }
        assert_eq!(&*encode_json(&parse("'' = 1")?, false), "{\"\":1}");
        assert_eq!(
            &*encode_json(&parse("\"\".\"\" = 1")?, false),
            "{\"\":{\"\":1}}"
        );
        assert_eq!(
            &*encode_json(&parse("[\"\"]\n\"\" = 1")?, false),
            "{\"\":{\"\":1}}"
        );
        assert_eq!(
            &*encode_json(&parse("[[\"\"]]\n\"\" = 1")?, false),
            "{\"\":[{\"\":1}]}"
        );
        assert!(all_rejected(&vec![
            Str::lit(" = 1"),
            Str::lit("= 1"),
            Str::lit("\"\" = 1\n'' = 2"),
            Str::lit("\"\\u0061\" = 1\na = 2"),
            Str::lit("café = 1"),
            Str::lit("a b = 1"),
            Str::lit("\"\"\"a\"\"\" = 1"),
            Str::lit("'''a''' = 1"),
            Str::lit("[\"\"\"a\"\"\"]"),
            Str::lit("['''a''']"),
            Str::lit(".a = 1"),
            Str::lit("a. = 1"),
            Str::lit("a..b = 1"),
            Str::lit("[]"),
            Str::lit("[[]]"),
            Str::lit("[.]"),
            Str::lit("[..]"),
            Str::lit("[.a]"),
            Str::lit("[a.]"),
            Str::lit("[a..b]"),
            Str::lit("[!]"),
            Str::lit("[key#group]"),
            Str::lit("[name=bad]"),
            Str::lit("[invalid key]"),
            Str::lit("[ [a]]"),
            Str::lit("[[a] ]"),
            Str::lit("[[a]"),
            Str::lit("[a]]"),
            Str::lit("[a] extra"),
            Str::lit("[a\n]"),
            Str::lit("[a\n.b]")
        ]));
        Ok(())
    });
}

#[test]
fn nested_dotted_keys_in_inline_tables_and_headers_cannot_bypass_the_64_level_cap() {
    rt::testing::check(|| {
        let mut pair: Str = Str::lit("a = {");
        pair.push_str(&rt::text::repeat("k.", 31));
        pair.push_str("x = {");
        pair.push_str(&rt::text::repeat("m.", 32));
        pair.push_str("y = 1}}");
        assert!(rejects(&pair));
        let mut pair_ok: Str = Str::lit("a = {");
        pair_ok.push_str(&rt::text::repeat("k.", 31));
        pair_ok.push_str("x = {");
        pair_ok.push_str(&rt::text::repeat("m.", 31));
        pair_ok.push_str("y = 1}}");
        assert!(!rejects(&pair_ok));
        let mut stairs: Str = Str::lit("a = ");
        for _ in 0..20u64 {
            stairs.push_str("{");
            stairs.push_str(&rt::text::repeat("k.", 20));
            stairs.push_str("x = ");
        }
        stairs.push_str("1");
        stairs.push_str(&rt::text::repeat("}", 20));
        assert!(rejects(&stairs));
        let mut hdr_ok: Str = Str::lit("[");
        hdr_ok.push_str(&rt::text::repeat("h.", 39));
        hdr_ok.push_str("h]\n");
        hdr_ok.push_str(&rt::text::repeat("k.", 23));
        hdr_ok.push_str("z = 1");
        assert!(!rejects(&hdr_ok));
        let mut hdr_over: Str = Str::lit("[");
        hdr_over.push_str(&rt::text::repeat("h.", 39));
        hdr_over.push_str("h]\n");
        hdr_over.push_str(&rt::text::repeat("k.", 25));
        hdr_over.push_str("z = 1");
        assert!(rejects(&hdr_over));
        let mut hdr_arr: Str = Str::lit("[");
        hdr_arr.push_str(&rt::text::repeat("h.", 39));
        hdr_arr.push_str("h]\n");
        hdr_arr.push_str(&rt::text::repeat("k.", 24));
        hdr_arr.push_str("z = [1]");
        assert!(rejects(&hdr_arr));
        Ok(())
    });
}

#[test]
fn a_key_holding_a_nul_escape_is_distinct_from_a_nested_key() {
    rt::testing::check(|| {
        let v: Value = parse("[a.b]\nx = 1\n[\"a\\u0000b\"]\ny = 2\n")?;
        match &v {
            Value::Table(entries) => {
                assert_eq!(entries.len() as u64, 2);
            }
            _ => {
                assert!(false);
            }
        }
        match v.get("a") {
            Some(a) => match a.get("b") {
                Some(b) => {
                    assert!(int_is(&b, "x", 1));
                }
                None => {
                    assert!(false);
                }
            },
            None => {
                assert!(false);
            }
        }
        match v.get("a\u{0}b") {
            Some(n) => {
                {
                    assert!(int_is(&n, "y", 2));
                };
                Ok(())
            }
            None => {
                {
                    assert!(false);
                };
                Ok(())
            }
        }
    });
}

#[test]
fn parse_bytes_rejects_malformed_utf_8_overlongs_surrogates_10ffff_truncated_with_byte_offset() {
    rt::testing::check(|| {
        // 0xFF, lone continuation, overlong 2-byte NUL, overlong 3-byte NUL, UTF-8 surrogate D800,
        // UTF-8 surrogate DFFF, > U+10FFFF (F4 90 80 80), truncated 2/3/4-byte sequences.
        assert!(rejects_bytes(&vec![0xff]));
        assert!(rejects_bytes(&vec![0x80]));
        assert!(rejects_bytes(&vec![0xc0, 0x80]));
        assert!(rejects_bytes(&vec![0xe0, 0x80, 0x80]));
        assert!(rejects_bytes(&vec![0xed, 0xa0, 0x80]));
        assert!(rejects_bytes(&vec![0xed, 0xbf, 0xbf]));
        assert!(rejects_bytes(&vec![0xf4, 0x90, 0x80, 0x80]));
        assert!(rejects_bytes(&vec![0xc2]));
        assert!(rejects_bytes(&vec![0xe2, 0x82]));
        assert!(rejects_bytes(&vec![0xf0, 0x9f, 0x98]));
        // Invalid byte inside a comment reports exact byte offset 2.
        let bad_cmt: Vec<u8> = vec![35, 32, 0xff, 10];
        let got_off: u64 = match 'try_12: {
            let _ = match parse_bytes(&bad_cmt) {
                Ok(v) => v,
                Err(e) => break 'try_12 Err(e),
            };
            Ok(99)
        } {
            Ok(v) => v,
            Err(Error { offset, .. }) => offset,
        };
        assert_eq!(got_off, 2);
        // Valid multi-byte UTF-8 (2-, 3-, and 4-byte sequences).
        let good: Vec<u8> = "a = \"é日😀\"\n".as_bytes().to_vec();
        let parsed: Value = parse_bytes(&good)?;
        assert!(str_is(&parsed, "a", "é日😀"));
        Ok(())
    });
}

#[test]
fn encode_json_into_appends_to_an_existing_bytes_buffer_and_preserves_document_order_and_del_0x7f()
{
    rt::testing::check(|| {
        let v: Value = parse("z = 1\na = \"\\u007f\"\nm = 3\n")?;
        let mut buf: Bytes = Bytes::new();
        rt::push_bytes(&mut buf, "prefix:".as_bytes());
        encode_json_into(&v, false, &mut buf);
        let out: Str = bytes_to_str(&buf).unwrap_or_default();
        assert_eq!(&*out, "prefix:{\"z\":1,\"a\":\"\u{7f}\",\"m\":3}");
        assert!(is_valid_json(&out[7..out.len()]));
        Ok(())
    });
}

/// A string or comment of `n` bytes with a control byte at `at`: a tab is the only control a
/// single-line string allows, a newline also ends a comment, and every other control byte (DEL
/// included) is refused wherever it sits, on either side of the 16- and 64-byte boundaries the
/// scanner steps over.
#[test]
fn control_bytes_in_strings_and_comments_are_refused_at_every_offset_and_boundary() {
    rt::testing::check(|| {
        for n in 0..130u64 {
            for k in 0..33u64 {
                let b: u8 = if k < 32 { k as u8 } else { 127 };
                for at in 0..n {
                    let mut body: Bytes = Bytes::with_capacity((n + 16) as usize);
                    for i in 0..n {
                        rt::push_byte(&mut body, if i == at { b } else { 97 });
                    }
                    let inner: Str = bytes_to_str(&body)?;
                    let is_tab: bool = b == b'\t';
                    assert!((!rejects(&rt::text(&[&"k = \"", &inner, &"\""]))) == is_tab);
                    assert!((!rejects(&rt::text(&[&"k = '", &inner, &"'"]))) == is_tab);
                    let last: bool = at + 1 == n;
                    let ends_line: bool = (b == b'\n' || b == b'\r') && last;
                    assert!(
                        (!rejects(&rt::text(&[&"#", &inner, &"\nk = 1"]))) == (is_tab || ends_line)
                    );
                }
            }
        }
        assert!(!rejects("# a comment with a tab\tin it\nk = 1"));
        assert!(!rejects("# a comment with \u{00e9} utf-8\nk = 1"));
        assert!(rejects("# a comment with a \u{000b} vertical tab\nk = 1"));
        Ok(())
    });
}

pub(crate) fn check_rejects(s: &str) -> bool {
    match 'try_17: {
        match check(s) {
            Ok(v) => v,
            Err(e) => break 'try_17 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(Error { .. }) => true,
    }
}

#[test]
fn utf_8_simd_scan_stop_streams_non_ascii_0x80_including_c1_controls_and_rejects_del_after_utf_8() {
    rt::testing::check(|| {
        let mut u: Str = Str::new();
        for _ in 0..40u64 {
            u.push_str("日本語café🚀");
        }
        let ok: Str = rt::text(&[
            &"s = \"",
            &u,
            &"\u{80}\u{9f}\u{feff}\"\nl = '",
            &u,
            &"'\n# ",
            &u,
            &"\u{80}\u{9f}\n",
        ]);
        let v: Value = parse(&ok)?;
        assert!(str_is(&v, "l", &u));
        // DEL (0x7F) right after multibyte UTF-8 across 16/64-byte SIMD boundaries must still fail.
        for &pad in [0u64, 13u64, 16u64, 60u64, 64u64, 127u64].iter() {
            let mut s: Str = Str::new();
            for _ in 0..pad {
                s.push_str("é");
            }
            assert!(rejects(&rt::text(&[&"k = \"", &s, &"\u{7f}\""])));
            assert!(rejects(&rt::text(&[&"k = '", &s, &"\u{7f}'"])));
            assert!(rejects(&rt::text(&[&"# ", &s, &"\u{7f}\nk = 1\n"])));
        }
        // UTF-8 BOM at document start is rejected by TOML 1.0.
        let bom: Vec<u8> = vec![0xef, 0xbb, 0xbf, b'a', b' ', b'=', b' ', b'1', b'\n'];
        let bom_bad: bool = match 'try_21: {
            let _ = match parse_bytes(&bom) {
                Ok(v) => v,
                Err(e) => break 'try_21 Err(e),
            };
            Ok(false)
        } {
            Ok(v) => v,
            Err(Error { .. }) => true,
        };
        assert!(bom_bad);
        // write_json_str fast SIMD pass-through preserves UTF-8 and raw DEL, escapes < 0x20 / quote / backslash.
        let j: Str = encode_json(
            &parse(&rt::text(&[
                &"plain = \"",
                &u,
                &"\"\ndel = \"a\\u007fb\"\nesc = \"x\\\"\\n\\u0008\\u000c\\u0000\"\n",
            ]))?,
            false,
        );
        assert!(
            j.contains(&*rt::text(&[&"\"", &u, &"\""]))
                && j.contains("\"a\u{7f}b\"")
                && j.contains("\\\"")
                && j.contains("\\b\\f\\u0000")
        );
        Ok(())
    });
}

#[test]
fn errors_identify_decoded_key_conflicts_and_field_starts_in_original_coordinates() {
    rt::testing::check(|| {
        let doc = "a = 1\r\n   \"\\u0061\" = [\r\n  1, 2\r\n]";
        let Some(e) = error_of(doc) else {
            assert!(false);
            return Ok(());
        };
        assert!(e.line == 2 && e.col == 4 && e.offset == 10);
        let Some(u) = error_of("\"é🦊\" = ?") else {
            assert!(false);
            return Ok(());
        };
        assert!(u.line == 1 && u.col == 8 && u.offset == 11);
        let Some(h) = error_of("[app.http]\n[app.http]") else {
            assert!(false);
            return Ok(());
        };
        assert!(h.line == 2 && h.col == 6);
        let Some(i) = error_of("x={a.b=1, a.'b'=[\n2]}") else {
            assert!(false);
            return Ok(());
        };
        assert!(i.line == 1 && i.col == 13);
        let Some(d) = error_of("x=2023-02-29") else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(d.col, 11);
        let Some(m) = error_of("x=20:60:10") else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(m.col, 6);
        Ok(())
    });
}

#[test]
fn select_moves_an_ordered_subtree_and_distinguishes_literal_numeric_keys_from_array_indices() {
    rt::testing::check(|| {
        let s = "[[pkg]]\n'lib.name'.01=[1,2]\n[[pkg]]\n'lib.name'.01=[3,4]\n";
        let parts = parse_path(" pkg . 1 . \"lib\\u002ename\" . 01 ")?;
        let Some(list) = Value::select(parse(s)?, &parts) else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(&*encode_json(&list, false), "[3,4]");
        let Some(item) = Value::query(parse(s)?, "pkg.0.'lib.name'.01.1")? else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(&*encode_json(&item, false), "2");
        assert!(matches!(Value::query(parse(s)?, "pkg.01")?, None));
        assert!(matches!(
            Value::query(parse(s)?, "pkg.18446744073709551616")?,
            None
        ));
        let doc = parse("rate = 1.25\nat = 01:02:03.0000001")?;
        assert!(doc.get_float("rate") == Some(1.25));
        assert!(matches!(doc.get_float("at"), None));
        let Some(pair) = doc.get_datetime("at") else {
            assert!(false);
            return Ok(());
        };
        assert!(pair.0 == "01:02:03.0000001" && pair.1 == DateKind::LocalTime);
        Ok(())
    });
}

#[test]
fn jsoncursor_fill_handles_long_escaped_strings_and_keys_at_threshold_1_without_partial_commits() {
    rt::testing::check(|| {
        let mut a600: Str = Str::new();
        let mut b600: Str = Str::new();
        for _ in 0..60u64 {
            a600.push_str("aaaaaaaaaa");
            b600.push_str("bbbbbbbbbb");
        }
        let long_nl: Str = rt::text(&[&a600, &"\n"]);
        let long_ctl: Str = rt::text(&[&b600, &"\u{0001}\t\"\\\r\u{0008}\u{000c}"]);
        let want_nl: Str = rt::text(&[&"\"", &a600, &"\\n\""]);
        let want_ctl: Str = rt::text(&[&"\"", &b600, &"\\u0001\\t\\\"\\\\\\r\\b\\f\""]);
        let top_v: Value = Value::Str(long_nl.clone());
        assert_eq!(&*encode_json(&top_v, false), &*want_nl);
        let top_tagged: Str = rt::text(&[&"{\"type\":\"string\",\"value\":", &want_nl, &"}"]);
        assert_eq!(&*encode_json(&top_v, true), &*top_tagged);
        let tbl_v: Value = Value::Table(vec![
            Entry {
                key: long_nl.clone(),
                value: Value::Str(long_nl.clone()),
            },
            Entry {
                key: long_ctl.clone(),
                value: Value::Str(long_ctl.clone()),
            },
            Entry {
                key: rt::text(&[&a600, &"\n_arr"]),
                value: Value::Array(Vec::new()),
            },
            Entry {
                key: rt::text(&[&a600, &"\n_tbl"]),
                value: Value::Table(Vec::new()),
            },
        ]);
        let want_tbl: Str = rt::text(&[
            &"{",
            &want_nl,
            &":",
            &want_nl,
            &",",
            &want_ctl,
            &":",
            &want_ctl,
            &",\"",
            &a600,
            &"\\n_arr\":[],\"",
            &a600,
            &"\\n_tbl\":{}}",
        ]);
        assert_eq!(&*encode_json(&tbl_v, false), &*want_tbl);
        let arr_v: Value = Value::Array(vec![
            Value::Str(long_nl.clone()),
            Value::Str(long_ctl.clone()),
        ]);
        let want_arr: Str = rt::text(&[&"[", &want_nl, &",", &want_ctl, &"]"]);
        assert_eq!(&*encode_json(&arr_v, false), &*want_arr);
        let cases: Vec<Value> = vec![top_v, tbl_v, arr_v];
        for &limit in [1u64, 513u64, 604u64].iter() {
            for &tagged in [false, true].iter() {
                for ci in 0..cases.len() as u64 {
                    let expected: Str = encode_json(&cases[ci as usize], tagged);
                    let mut cursor = JsonCursor::new(tagged);
                    let mut buf = Bytes::new();
                    let mut actual: Str = Str::new();
                    loop {
                        let done: bool = cursor.fill(&cases[ci as usize], limit, &mut buf);
                        actual.push_str(&bytes_to_str(&buf)?);
                        if done {
                            break;
                        }
                        assert!(buf.len() as u64 >= limit);
                        buf.clear();
                    }
                    assert_eq!(&*actual, &*expected);
                }
            }
        }
        Ok(())
    });
}

#[test]
fn toml_1_1_e_and_xhh_escapes_encode_utf_8_scalars_in_1_1_and_fail_in_1_0() {
    rt::testing::check(|| {
        let doc: Str = Str::lit(
            "esc = \"\\e\"\nnul = \"\\x00\"\nascii = \"\\x1b\\x41\\x7f\"\nlatin = \"\\x80\\xf8\\xFF\"\nml = \"\"\"\\e\\x68\\x69\\xe6\"\"\"\n\"\\x6b\" = 7\n",
        );
        let v: Value = parse_with(&doc, Spec::V1_1)?;
        assert!(str_is(&v, "esc", "\u{1b}"));
        assert!(str_is(&v, "nul", "\u{0}"));
        assert!(str_is(&v, "ascii", "\u{1b}A\u{7f}"));
        assert!(str_is(&v, "latin", "\u{80}\u{f8}\u{ff}"));
        assert!(str_is(&v, "ml", "\u{1b}hi\u{e6}"));
        assert!(v.get_int("k") == Some(7));
        // Verify 2-byte UTF-8 encoding for U+0080 (C2 80) and U+00FF (C3 BF).
        let latin_s: Str = v.get_str("latin").unwrap_or_default();
        assert_eq!(latin_s.len() as u64, 6);
        assert!(latin_s.as_bytes()[0] == 0xC2 && latin_s.as_bytes()[1] == 0x80);
        assert!(latin_s.as_bytes()[4] == 0xC3 && latin_s.as_bytes()[5] == 0xBF);
        assert!(all_rejected_v10(&vec![
            Str::lit("a = \"\\e\""),
            Str::lit("a = \"\\x41\""),
            Str::lit("a = \"\"\"\\e\"\"\""),
            Str::lit("a = \"\"\"\\x00\"\"\""),
            Str::lit("\"\\x6b\" = 1")
        ]));
        // Short or non-hex \x escapes fail in both 1.0 and 1.1.
        assert!(all_rejected(&vec![
            Str::lit("a = \"\\x\""),
            Str::lit("a = \"\\x4\""),
            Str::lit("a = \"\\x4g\""),
            Str::lit("a = \"\\x+1\""),
            Str::lit("a = \"\"\"\\x1\"\"\"")
        ]));
        Ok(())
    });
}

pub(crate) fn wrap_inline_depth(inner: &str, depth: u64, tail: &str) -> Result<Str, Malformed> {
    let mut out = Bytes::new();
    rt::push_bytes(&mut out, "a = ".as_bytes());
    for _ in 0..depth {
        rt::push_bytes(&mut out, "{b=".as_bytes());
    }
    rt::push_bytes(&mut out, inner.as_bytes());
    for _ in 0..depth {
        rt::push_byte(&mut out, b',');
        rt::push_bytes(&mut out, tail.as_bytes());
        rt::push_byte(&mut out, b'}');
    }
    rt::push_byte(&mut out, b'\n');
    bytes_to_str(&out)
}

pub(crate) fn build_branch_inline(depth: u64, fanout: u64) -> Result<Str, Malformed> {
    let mut cur: Str = Str::lit("1");
    let keys: [Str; 4] = [Str::lit("a"), Str::lit("b"), Str::lit("d"), Str::lit("e")];
    for _ in 0..depth {
        let mut out = Bytes::new();
        rt::push_byte(&mut out, b'{');
        for j in 0..fanout {
            rt::push_bytes(&mut out, keys[j as usize].as_bytes());
            rt::push_byte(&mut out, b'=');
            rt::push_bytes(&mut out, cur.as_bytes());
            rt::push_byte(&mut out, b',');
        }
        rt::push_bytes(&mut out, "'c'=1}".as_bytes());
        cur = bytes_to_str(&out)?;
    }
    let mut full = Bytes::new();
    rt::push_bytes(&mut full, "a = ".as_bytes());
    rt::push_bytes(&mut full, cur.as_bytes());
    rt::push_byte(&mut full, b'\n');
    bytes_to_str(&full)
}

pub(crate) fn assert_valid_inline_parity(src: &str, spec: Spec) -> Result<(), Error> {
    check_bytes_with(src.as_bytes(), spec)?;
    let parsed: Value = parse_bytes_with(src.as_bytes(), spec)?;
    let expected: Str = encode_json(&parsed, false);
    let mut jout = Bytes::new();
    json_into_with(src.as_bytes(), &mut jout, spec)?;
    assert!(&jout == expected.as_bytes());
    let mut sout = Bytes::new();
    let found: SelectResult = select_json_into_with(src.as_bytes(), &[], &mut sout, spec)?;
    assert!(matches!(found, SelectResult::Found));
    assert!(&sout == expected.as_bytes());
    let a_segs: Vec<PathSeg> = vec![PathSeg::Key(Str::lit("a"))];
    let mut aout = Bytes::new();
    let afound: SelectResult = select_json_into_with(src.as_bytes(), &a_segs, &mut aout, spec)?;
    assert!(matches!(afound, SelectResult::Found));
    let a_val: Option<Value> = select_bytes_with(src.as_bytes(), &[Str::lit("a")], spec)?;
    let Some(av) = &a_val else {
        assert!(false);
        return Ok(());
    };
    assert!(&aout == encode_json(av, false).as_bytes());
    Ok(())
}

pub(crate) fn assert_err_inline_parity(src: &str, spec: Spec, want_msg: &str) {
    let ep: Error = match 'try_31: {
        let _ = match parse_bytes_with(src.as_bytes(), spec) {
            Ok(v) => v,
            Err(e) => break 'try_31 Err(e),
        };
        Ok(Error {
            line: 0,
            col: 0,
            offset: 0,
            msg: Str::new(),
        })
    } {
        Ok(v) => v,
        Err(e) => e.clone(),
    };
    assert_eq!(&*ep.msg, AsRef::<str>::as_ref(&want_msg));
    let ec: Error = match 'try_32: {
        match check_bytes_with(src.as_bytes(), spec) {
            Ok(v) => v,
            Err(e) => break 'try_32 Err(e),
        };
        Ok(Error {
            line: 0,
            col: 0,
            offset: 0,
            msg: Str::new(),
        })
    } {
        Ok(v) => v,
        Err(e) => e.clone(),
    };
    assert!(ec == ep);
    let mut jout = Bytes::new();
    rt::push_bytes(&mut jout, "PRE:".as_bytes());
    let ej: Error = match 'try_33: {
        match json_into_with(src.as_bytes(), &mut jout, spec) {
            Ok(v) => v,
            Err(e) => break 'try_33 Err(e),
        };
        Ok(Error {
            line: 0,
            col: 0,
            offset: 0,
            msg: Str::new(),
        })
    } {
        Ok(v) => v,
        Err(e) => e.clone(),
    };
    assert!(ej == ep);
    assert!(&jout == b"PRE:");
    let a_segs: Vec<PathSeg> = vec![PathSeg::Key(Str::lit("a"))];
    let mut sout = Bytes::new();
    rt::push_bytes(&mut sout, "SEL:".as_bytes());
    let es: Error = match 'try_34: {
        let _ = match select_json_into_with(src.as_bytes(), &a_segs, &mut sout, spec) {
            Ok(v) => v,
            Err(e) => break 'try_34 Err(e),
        };
        Ok(Error {
            line: 0,
            col: 0,
            offset: 0,
            msg: Str::new(),
        })
    } {
        Ok(v) => v,
        Err(e) => e,
    };
    assert!(es == ep);
    assert!(&sout == b"SEL:");
}

#[test]
fn nested_spilling_inline_tables_stay_strictly_linear_with_exact_parity() {
    rt::testing::check(|| {
        let lit64: Str = wrap_inline_depth("1", 64, "'c'=1")?;
        assert_valid_inline_parity(&lit64, Spec::V1_1)?;
        assert_valid_inline_parity(&lit64, Spec::V1_0)?;
        let dot63: Str = wrap_inline_depth("1", 63, "c.d=1")?;
        assert_valid_inline_parity(&dot63, Spec::V1_1)?;
        let dot64: Str = wrap_inline_depth("1", 64, "c.d=1")?;
        assert_err_inline_parity(&dot64, Spec::V1_1, "a key nests deeper than 64 levels");
        let tail16: Str = Str::lit(
            "k1=1,k2=2,k3=3,k4=4,k5=5,k6=6,k7=7,k8=8,k9=9,k10=10,k11=11,k12=12,k13=13,k14=14,k15=15,k16=16",
        );
        let wide64: Str = wrap_inline_depth("1", 64, &tail16)?;
        assert_valid_inline_parity(&wide64, Spec::V1_1)?;
        let br2_12: Str = build_branch_inline(12, 2)?;
        assert_valid_inline_parity(&br2_12, Spec::V1_1)?;
        let br4_6: Str = build_branch_inline(6, 4)?;
        assert_valid_inline_parity(&br4_6, Spec::V1_1)?;
        // Prefix-spill edge cases: count 0, empty quoted key, escaped key, interleaved dotted keys.
        assert_valid_inline_parity("a = {'b'=1}\n", Spec::V1_1)?;
        assert_valid_inline_parity("a = {\"\"=1,'b'=2}\n", Spec::V1_1)?;
        assert_valid_inline_parity("a = {b=1,\"\\u0063\"=2,d.e=3,x=4,d.f=5}\n", Spec::V1_1)?;
        // Array of 100 nested spilling inline tables followed by a spilling or invalid element.
        let item: Str = Str::lit("{b={b={b=1,'c'=1},'c'=1},'c'=1}");
        let mut arr_ok = Bytes::new();
        rt::push_bytes(&mut arr_ok, "a = [".as_bytes());
        for _ in 0u64..100 {
            rt::push_bytes(&mut arr_ok, item.as_bytes());
            rt::push_byte(&mut arr_ok, b',');
        }
        rt::push_bytes(&mut arr_ok, "{'z'=1}]\n".as_bytes());
        assert_valid_inline_parity(&bytes_to_str(&arr_ok)?, Spec::V1_1)?;
        let mut arr_bad = Bytes::new();
        rt::push_bytes(&mut arr_bad, "a = [".as_bytes());
        for _ in 0u64..100 {
            rt::push_bytes(&mut arr_bad, item.as_bytes());
            rt::push_byte(&mut arr_bad, b',');
        }
        rt::push_bytes(&mut arr_bad, "[1 2]]\n".as_bytes());
        assert_err_inline_parity(
            &bytes_to_str(&arr_bad)?,
            Spec::V1_1,
            "expected ',' or ']' in an array",
        );
        // Exact error parity inside depth-64 spilling inline tables.
        let dup64: Str = wrap_inline_depth("{b=1,'b'=2}", 63, "'c'=1")?;
        assert_err_inline_parity(&dup64, Spec::V1_1, "duplicate key");
        let dup_wide64: Str = wrap_inline_depth(
            "{b=1,k1=1,k2=2,k3=3,k4=4,k5=5,k6=6,k7=7,k8=8,k9=9,k10=10,k11=11,k12=12,k13=13,k14=14,k15=15,b=2}",
            63,
            "'c'=1",
        )?;
        assert_err_inline_parity(&dup_wide64, Spec::V1_1, "duplicate key");
        let dot_scalar63: Str = wrap_inline_depth("{b=1,b.d=2}", 62, "'c'=1")?;
        assert_err_inline_parity(
            &dot_scalar63,
            Spec::V1_1,
            "cannot open a table under a plain value",
        );
        let dot_comp63: Str = wrap_inline_depth("{b=[1],b.d=2}", 62, "'c'=1")?;
        assert_err_inline_parity(
            &dot_comp63,
            Spec::V1_1,
            "cannot extend an inline table or array",
        );
        let syn64: Str = wrap_inline_depth("{b=1,'c'=}", 63, "'c'=1")?;
        assert_err_inline_parity(&syn64, Spec::V1_1, "expected a value");
        // TOML 1.0 vs 1.1: trailing comma and newlines inside nested spilling inline tables.
        let v11_comma: Str = wrap_inline_depth("1", 64, "'c'=1,")?;
        assert_valid_inline_parity(&v11_comma, Spec::V1_1)?;
        assert_err_inline_parity(
            &v11_comma,
            Spec::V1_0,
            "an inline table cannot have a trailing comma",
        );
        let v11_nl: Str =
            Str::lit("a = {\n  b = {\n    b = 1,\n    'c' = 2,\n  },\n  d.e = 3,\n}\n");
        assert_valid_inline_parity(&v11_nl, Spec::V1_1)?;
        assert_err_inline_parity(
            &v11_nl,
            Spec::V1_0,
            "invalid character at the start of a key",
        );
        Ok(())
    });
}

pub(crate) fn parse_raw_doc(
    src: &[u8],
    focus: Focus,
    hit_focus: Focus,
    segs: &[SeekSeg],
) -> Result<Doc, Error> {
    let mut p = Parser {
        spec: Spec::V1_1,
        at: 0,
        mode: Mode::Parse,
        eol: EolMode::Lf,
    };
    let mut out = Bytes::new();
    let mut stream_active: bool = false;
    parser_document(
        &mut p,
        src,
        "",
        focus,
        hit_focus,
        segs,
        false,
        &mut out,
        &mut stream_active,
    )
}

pub(crate) fn parse_raw_doc_tagged(
    src: &[u8],
    focus: Focus,
    hit_focus: Focus,
    segs: &[SeekSeg],
) -> Result<Doc, Error> {
    let mut p = Parser {
        spec: Spec::V1_1,
        at: 0,
        mode: Mode::Parse,
        eol: EolMode::Lf,
    };
    let mut out = Bytes::new();
    let mut stream_active: bool = false;
    parser_document(
        &mut p,
        src,
        "",
        focus,
        hit_focus,
        segs,
        true,
        &mut out,
        &mut stream_active,
    )
}

pub(crate) fn doc_body_capacity(d: &Doc) -> u64 {
    let mut total: u64 = d.body_pool.capacity() as u64;
    for i in 0..d.nodes.len() as u64 {
        total += d.nodes[i as usize].body.capacity() as u64;
    }
    total
}

#[test]
fn recycling_arrays_of_tables_and_repeated_decoded_headers_stay_bounded() {
    rt::testing::check(|| {
        let tail_segs: Vec<SeekSeg> = vec![
            SeekSeg::Key {
                name: Str::lit("p"),
                index: -1,
            },
            SeekSeg::Index(-1),
        ];
        let mut rep_dec = Bytes::new();
        for _ in 0u64..500 {
            rt::push_bytes(&mut rep_dec, "[[p]]\n\"\\u0078\" = [1, 2, 3]\n".as_bytes());
        }
        rt::push_bytes(&mut rep_dec, "[[p]]\n".as_bytes());
        let rep_dec_s: Str = bytes_to_str(&rep_dec)?;
        let d_tail: Doc = parse_raw_doc(
            rep_dec_s.as_bytes(),
            Focus::Seek(0),
            Focus::Keep,
            &tail_segs,
        )?;
        assert!(d_tail.values.len() <= 2);
        assert!(d_tail.decoded.len() <= 2);
        assert!(d_tail.nodes.len() <= 3);
        assert_eq!(d_tail.arrays.len() as u64, 1);
        assert_eq!(d_tail.field_pool.len() as u64, 0);
        let d_skip: Doc = parse_raw_doc(rep_dec_s.as_bytes(), Focus::Skip, Focus::Keep, &[])?;
        assert_eq!(d_skip.values.len() as u64, 0);
        assert!(d_skip.decoded.len() <= 2);
        assert_eq!(d_skip.field_pool.len() as u64, 0);
        let d_json: Doc = parse_raw_doc(rep_dec_s.as_bytes(), Focus::Json, Focus::Json, &[])?;
        assert_eq!(d_json.values.len() as u64, 0);
        assert!(d_json.decoded.len() <= 2);
        // ROOT's "p" is never pooled; every recycled item's field tail-reclaims and the last item is empty.
        assert_eq!(d_json.field_pool.len() as u64, 0);
        let got_tail = select_segments_bytes(
            rep_dec_s.as_bytes(),
            &[PathSeg::Key(Str::lit("p")), PathSeg::Index(-1)],
        )?;
        assert!(matches!(&got_tail, Some(v) if encode_json(v, false) == "{}"));
        let mut rep_hdr = Bytes::new();
        for _ in 0u64..500 {
            rt::push_bytes(&mut rep_hdr, "[[\"\\u0070\"]]\n".as_bytes());
        }
        let rep_hdr_s: Str = bytes_to_str(&rep_hdr)?;
        let d_hdr_skip: Doc = parse_raw_doc(rep_hdr_s.as_bytes(), Focus::Skip, Focus::Keep, &[])?;
        assert!(d_hdr_skip.decoded.len() <= 2);
        assert!(d_hdr_skip.nodes.len() <= 3);
        assert_eq!(d_hdr_skip.arrays.len() as u64, 1);
        assert_eq!(d_hdr_skip.field_pool.len() as u64, 0);
        let d_hdr_keep: Doc = parse_raw_doc(rep_hdr_s.as_bytes(), Focus::Keep, Focus::Keep, &[])?;
        assert!(d_hdr_keep.decoded.len() <= 2);
        assert_eq!(d_hdr_keep.field_pool.len() as u64, 0);
        // Repeated decoded parent header and dotted key segments also reuse lookup slots.
        let mut rep_dot = Bytes::new();
        for i in 0u64..200 {
            rt::push_bytes(
                &mut rep_dot,
                rt::text(&[
                    &"[[\"\\u0070\"]]\n[\"\\u0070\".\"\\u0073\"]\n\"\\u0061\".k",
                    &i,
                    &" = ",
                    &i,
                    &"\n\"\\u0061\".m",
                    &i,
                    &" = ",
                    &i,
                    &"\n",
                ])
                .as_bytes(),
            );
        }
        let rep_dot_s: Str = bytes_to_str(&rep_dot)?;
        let d_dot: Doc = parse_raw_doc(
            rep_dot_s.as_bytes(),
            Focus::Seek(0),
            Focus::Keep,
            &tail_segs,
        )?;
        assert!(d_dot.decoded.len() <= 5);
        assert!(d_dot.values.len() <= 2);
        assert_eq!(d_dot.field_pool.len() as u64, 0);
        let mut rep_sub = Bytes::new();
        for _ in 0u64..200 {
            rt::push_bytes(&mut rep_sub, "[[p]]\n[p.sub]\nx = [1, 2, 3]\n".as_bytes());
        }
        let rep_sub_s: Str = bytes_to_str(&rep_sub)?;
        let d_sub: Doc = parse_raw_doc(
            rep_sub_s.as_bytes(),
            Focus::Seek(0),
            Focus::Keep,
            &tail_segs,
        )?;
        assert!(d_sub.values.len() <= 2);
        assert!(d_sub.nodes.len() <= 4);
        assert_eq!(d_sub.arrays.len() as u64, 1);
        assert_eq!(d_sub.field_pool.len() as u64, 0);
        // Skip/Keep never populate Doc.field_pool for recycled AoT subtables; JSON reuses it for live open fields.
        let mut rep_sub_s1 = Bytes::new();
        for _ in 0u64..200 {
            rt::push_bytes(&mut rep_sub_s1, "[[p]]\n[p.sub]\na=1\n".as_bytes());
        }
        let d_sub_skip: Doc = parse_raw_doc(&rep_sub_s1, Focus::Skip, Focus::Keep, &[])?;
        assert!(d_sub_skip.nodes.len() <= 4);
        assert_eq!(d_sub_skip.field_pool.len() as u64, 0);
        let d_sub_json: Doc = parse_raw_doc(&rep_sub_s1, Focus::Json, Focus::Json, &[])?;
        // Live parent "sub" + child "a" fields for 200 blocks stay pooled (199 flushed + 200 open = 399).
        assert!(d_sub_json.field_pool.len() <= 400);
        let mut rep_ws = Bytes::new();
        for _ in 0u64..200 {
            rt::push_bytes(&mut rep_ws, "[[p]]\na=1\n[[ p ]]\na=2\n".as_bytes());
        }
        let d_ws_json: Doc = parse_raw_doc(&rep_ws, Focus::Json, Focus::Json, &[])?;
        assert!(d_ws_json.nodes.len() <= 3);
        // Every packed transition tail-reclaims and the trailing a=2 is never flushed at EOF.
        assert_eq!(d_ws_json.field_pool.len() as u64, 0);
        let d_ws_skip: Doc = parse_raw_doc(&rep_ws, Focus::Skip, Focus::Keep, &[])?;
        assert_eq!(d_ws_skip.field_pool.len() as u64, 0);
        // Tail selection into a nested table cleared by a later empty element returns None.
        let mut rep_sub_tail = Bytes::new();
        rt::push_bytes(&mut rep_sub_tail, rep_sub_s.as_bytes());
        rt::push_bytes(&mut rep_sub_tail, "[[p]]\n".as_bytes());
        assert!(matches!(
            select_segments_bytes(
                &rep_sub_tail,
                &[
                    PathSeg::Key(Str::lit("p")),
                    PathSeg::Index(-1),
                    PathSeg::Key(Str::lit("sub"))
                ]
            )?,
            None
        ));
        // Interleaved [other] tables with decoded keys and values survive [[p]] recycling intact.
        let mixed: Str = Str::lit(
            "[[p]]\n\"\\u0078\" = [1, 2]\n[other]\n\"\\u0079\" = [9]\n[[p]]\n\"\\u0078\" = [3, 4]\n[other.sub]\n\"\\u007a\" = [8]\n[[p]]\n\"\\u0077\" = [5]\n",
        );
        let got_other = select_bytes(mixed.as_bytes(), &[Str::lit("other")])?;
        assert!(
            matches!(&got_other, Some(v) if encode_json(v, false) == "{\"y\":[9],\"sub\":{\"z\":[8]}}")
        );
        let got_last = select_segments_bytes(
            mixed.as_bytes(),
            &[PathSeg::Key(Str::lit("p")), PathSeg::Index(-1)],
        )?;
        assert!(matches!(&got_last, Some(v) if encode_json(v, false) == "{\"w\":[5]}"));
        let mut mixed_j = Bytes::new();
        json_into(mixed.as_bytes(), &mut mixed_j)?;
        assert!(&mixed_j == encode_json(&parse_bytes(mixed.as_bytes())?, false).as_bytes());
        // Packed JSON retains decoded keys already serialized into body across recycled items.
        let packed: Str =
            Str::lit("[[p]]\n\"\\u0078\" = 1\n[other]\n\"\\u0079\" = 2\n[[p]]\n\"\\u007a\" = 3\n");
        let mut packed_j = Bytes::new();
        json_into(packed.as_bytes(), &mut packed_j)?;
        assert!(&packed_j == encode_json(&parse_bytes(packed.as_bytes())?, false).as_bytes());
        Ok(())
    });
}

pub(crate) fn assert_err_eq(got: &Option<Error>, want: &Error) {
    let Some(err) = got else {
        assert!(false);
        return;
    };
    assert!(err == want);
}

pub(crate) fn assert_reject_parity(
    doc: &str,
    paths: &[Str],
    parts: &[Str],
) -> Result<(), rt::OneOf2<Error, Malformed>> {
    let Some(e_parse) = error_of(doc) else {
        assert!(false);
        return Ok(());
    };
    let e_parse_bytes: Option<Error> = match 'try_44: {
        let _ = match parse_bytes(doc.as_bytes()) {
            Ok(v) => v,
            Err(e) => break 'try_44 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e.clone()),
    };
    assert_err_eq(&e_parse_bytes, &e_parse);
    let e_check: Option<Error> = match 'try_45: {
        match check(doc) {
            Ok(v) => v,
            Err(e) => break 'try_45 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e.clone()),
    };
    assert_err_eq(&e_check, &e_parse);
    let e_check_bytes: Option<Error> = match 'try_46: {
        match check_bytes(doc.as_bytes()) {
            Ok(v) => v,
            Err(e) => break 'try_46 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e.clone()),
    };
    assert_err_eq(&e_check_bytes, &e_parse);
    let mut buf = Bytes::new();
    rt::push_bytes(&mut buf, "PRE".as_bytes());
    let e_json: Option<Error> = match 'try_47: {
        match json_into(doc.as_bytes(), &mut buf) {
            Ok(v) => v,
            Err(e) => break 'try_47 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e.clone()),
    };
    assert_err_eq(&e_json, &e_parse);
    assert_eq!(&*bytes_to_str(&buf).map_err(rt::OneOf2::B)?, "PRE");
    let e_parts: Option<Error> = match 'try_48: {
        let _ = match select_bytes(doc.as_bytes(), parts) {
            Ok(v) => v,
            Err(e) => break 'try_48 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e.clone()),
    };
    assert_err_eq(&e_parts, &e_parse);
    for path in paths.iter() {
        let segs = parse_segments(path).map_err(rt::OneOf2::A)?;
        let e_sel: Option<Error> = match 'try_50: {
            let _ = match select_segments_bytes(doc.as_bytes(), &segs) {
                Ok(v) => v,
                Err(e) => break 'try_50 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(e) => Some(e.clone()),
        };
        assert_err_eq(&e_sel, &e_parse);
        buf.clear();
        rt::push_bytes(&mut buf, "PRE".as_bytes());
        let e_sel_json: Option<Error> = match 'try_51: {
            let _ = match select_json_into(doc.as_bytes(), &segs, &mut buf) {
                Ok(v) => v,
                Err(e) => break 'try_51 Err(e),
            };
            Ok(None)
        } {
            Ok(v) => v,
            Err(e) => Some(e),
        };
        assert_err_eq(&e_sel_json, &e_parse);
        assert_eq!(&*bytes_to_str(&buf).map_err(rt::OneOf2::B)?, "PRE");
    }
    Ok(())
}

#[test]
fn flat_leaf_duplicate_key_checks_match_at_cache_bounds_and_across_repeated_array_modes() {
    rt::testing::check(|| {
        let paths = [
            "items",
            "items[0].name",
            "items[1].k0",
            "items[-1]",
            "items[-1].k0",
            "items[-1].k14",
            "items[-1].name",
            "missing",
        ];
        let parts = ["items", "1", "k14"];
        assert_reject_parity(
            "[[items]]\naa = \"1\"\nab = \"2\"\nac = \"3\"\nab = \"4\"\n",
            &paths.map(Str::from),
            &parts.map(Str::from),
        )?;
        assert_reject_parity(
            "[other]\nk = 1\n[[items]]\nname = \"a\"\n[[items]]\nname = \"b\"\nname = \"c\"\n",
            &paths.map(Str::from),
            &parts.map(Str::from),
        )?;
        let mut base: Str = Str::lit("[[items]]\nname = \"first\"\n[[items]]\n");
        for idx in 0..14u64 {
            base.push_str(&rt::text(&[&"k", &idx, &" = \"v\"\n"]));
        }
        assert_reject_parity(
            &rt::text(&[&base, &"k0 = \"dup\"\n"]),
            &paths.map(Str::from),
            &parts.map(Str::from),
        )?;
        assert_reject_parity(
            &rt::text(&[&base, &"k13 = \"dup\"\n"]),
            &paths.map(Str::from),
            &parts.map(Str::from),
        )?;
        base.push_str("k14 = \"v\"\n");
        assert_reject_parity(
            &rt::text(&[&base, &"k0 = \"dup\"\n"]),
            &paths.map(Str::from),
            &parts.map(Str::from),
        )?;
        assert_reject_parity(
            &rt::text(&[&base, &"k14 = \"dup\"\n"]),
            &paths.map(Str::from),
            &parts.map(Str::from),
        )?;
        assert_reject_parity(
            &rt::text(&[&base, &"k14 = [\"dup\"]\n"]),
            &paths.map(Str::from),
            &parts.map(Str::from),
        )?;
        Ok(())
    });
}

#[test]
fn format_toml_string_21_byte_sso_fast_path_preserves_toml_escapes_and_moves_buffer_above_21_bytes()
{
    rt::testing::check(|| {
        assert_eq!(&*format_toml_string(""), "\"\"");
        let s21: Str = Str::lit("abcdefghijklmnopqrstu");
        let s22: Str = Str::lit("abcdefghijklmnopqrstuv");
        assert_eq!(&*format_toml_string(&s21), "\"abcdefghijklmnopqrstu\"");
        assert_eq!(&*format_toml_string(&s22), "\"abcdefghijklmnopqrstuv\"");
        // TOML-specific escapes (distinct from std.text.fmt_quoted's \0 / \xHH) must stay on write_toml_basic_str.
        assert_eq!(
            &*format_toml_string("\x08\x0c\x01\x7f\0"),
            "\"\\b\\f\\u0001\\u007F\\u0000\""
        );
        assert_eq!(
            &*format_toml_string("hi\"there\\end\n\r\t"),
            "\"hi\\\"there\\\\end\\n\\r\\t\""
        );
        assert_eq!(&*format_toml_string("café"), "\"café\"");
        assert_eq!(
            &*format_toml_string("café_0123456789_0123456789"),
            "\"café_0123456789_0123456789\""
        );
        // Verify owned copies survive an intervening escaped heap format (kept free of std.perf.heap_allocs so the test stays TestTier.Pure).
        let s64: Str = Str::lit("0123456789012345678901234567890123456789012345678901234567890123");
        let r1: Str = format_toml_string(&s21);
        let r2: Str = format_toml_string(&s64);
        let _clobber: Str = format_toml_string("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz\n");
        assert!(
            r1 == "\"abcdefghijklmnopqrstu\""
                && r2 == "\"0123456789012345678901234567890123456789012345678901234567890123\""
        );
        Ok(())
    });
}

#[test]
fn wave2_scan_plain_array_tree_boundaries_order_and_error_offsets() {
    rt::testing::check(|| {
        for &sz in [0u64, 1u64, 31u64, 32u64, 33u64, 64u64, 65u64].iter() {
            let mut a: Str = Str::lit("xs = [");
            let mut want_s: Str = Str::lit("{\"xs\":[");
            for i in 0u64..sz {
                if i > 0 {
                    a.push_str(", ");
                    want_s.push_str(",");
                }
                a.push_str(&rt::text(&[&"\"v", &i, &"\""]));
                want_s.push_str(&rt::text(&[&"\"v", &i, &"\""]));
            }
            a.push_str("]\n");
            want_s.push_str("]}");
            assert_eq!(&*encode_json(&parse(&a)?, false), &*want_s);
            if sz > 0 {
                let mut at: Str = Str::lit("xs = [");
                let mut want_i: Str = Str::lit("{\"xs\":[");
                for i in 0u64..sz {
                    if i > 0 {
                        want_i.push_str(",");
                    }
                    at.push_str(&rt::text(&[&i, &",\n"]));
                    want_i.push_str(&rt::text(&[&i]));
                }
                at.push_str("]\n");
                want_i.push_str("]}");
                assert_eq!(&*encode_json(&parse(&at)?, false), &*want_i);
            }
        }
        let mix: Str = Str::lit(
            "m = [0.5, -0.0, 1_024, 0xff, true, false, 'lit']\nc = [1, # mid\n 2, [3, 4]]\n",
        );
        let mv: Value = parse(&mix)?;
        assert!(len_is(&mv, "m", 7) && len_is(&mv, "c", 3));
        let Some(ma) = mv.get_array("m") else {
            assert!(false);
            return Ok(());
        };
        let Value::Float(m0) = &ma[0] else {
            assert!(false);
            return Ok(());
        };
        assert!(*m0 == 0.5);
        let Value::Float(m_nz) = &ma[1] else {
            assert!(false);
            return Ok(());
        };
        assert_eq!((*m_nz).to_bits(), 0x8000_0000_0000_0000);
        let Value::Int(m2) = &ma[2] else {
            assert!(false);
            return Ok(());
        };
        let Value::Int(m3) = &ma[3] else {
            assert!(false);
            return Ok(());
        };
        let Value::Bool(m4) = &ma[4] else {
            assert!(false);
            return Ok(());
        };
        let Value::Bool(m5) = &ma[5] else {
            assert!(false);
            return Ok(());
        };
        let Value::Str(m6) = &ma[6] else {
            assert!(false);
            return Ok(());
        };
        assert!(*m2 == 1024 && *m3 == 255 && *m4 && !*m5 && m6 == "lit");
        let Some(cv) = mv.get("c") else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(&*encode_json(&cv, false), "[1,2,[3,4]]");
        let mut nest33: Str = Str::lit("n = [");
        let mut want_n: Str = Str::lit("{\"n\":[");
        for i in 0u64..32 {
            nest33.push_str(&rt::text(&[&i, &", "]));
            want_n.push_str(&rt::text(&[&i, &","]));
        }
        nest33.push_str("[99]]\n");
        want_n.push_str("[99]]}");
        assert_eq!(&*encode_json(&parse(&nest33)?, false), &*want_n);
        let mut bad33: Str = Str::lit("n = [");
        for i in 0u64..32 {
            bad33.push_str(&rt::text(&[&i, &", "]));
        }
        let bad33_off: u64 = bad33.len() as u64;
        bad33.push_str("bad]\n");
        let Some(e33) = error_of(&bad33) else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(e33.offset, bad33_off);
        let Some(e0) = error_of("n = [bad]\n") else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(e0.offset, 5);
        let Some(e2) = error_of("n = [1, 2, bad]\n") else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(e2.offset, 11);
        let Some(esep) = error_of("n = [1 2]\n") else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(esep.offset, 7);
        let Some(eeof) = error_of("n = [1, 2\n") else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(eeof.offset, 10);
        Ok(())
    });
}

#[test]
fn wave2_scan_keep_scalar_at_clinger_floats_radix_ints_and_rejects() {
    rt::testing::check(|| {
        // Verify fast-path vs fallback split directly around Clinger's exp in [-22, 22] and <= 15 digits.
        // Note: flen = 1 folds into exp = -flen + ev, so 1.0e-21 -> exp=-22 (fast) and 1.0e23 -> exp=22 (fast).
        for &hit in [
            "1.0e-21",
            "1.0e23",
            "-0.0",
            "-0.0e-21",
            "1.00000000000001",
            "9.99999999999999e+36",
            "1_024",
            "0x1a_2B",
            "0o755",
            "0b1010",
        ]
        .iter()
        {
            let (mut pos, mut pay): (u64, u64) = (0, 0);
            let hb = hit.as_bytes();
            assert!(
                scan_keep_scalar_at(hb, &mut pos, true, &mut pay) != 0 && pos == hb.len() as u64
            );
        }
        for &miss in [
            "1.0e-22",
            "1.0e24",
            "1e-22",
            "1e22",
            "1.000000000000001",
            "9.99999999999999e+37",
            "0.0000000000000001",
            "1.0_0",
            "1.0e1_0",
            "1.0e1000",
        ]
        .iter()
        {
            let (mut pos, mut pay): (u64, u64) = (0, 0);
            let mb = miss.as_bytes();
            assert!(scan_keep_scalar_at(mb, &mut pos, true, &mut pay) == 0 && pos == 0);
        }
        let sc: Str = Str::lit(
            "z = 0.0\nnz = -0.0\nnze = -0.0e-21\nnzs = -0.0e-22\nh = 0.5\nnh = -0.25\ne1 = 1.5e2\ne2 = 1.5E-2\ne0 = 1.0e000\nen0 = 1.0e-0\nexp_m22_fast = 1.0e-21\nexp_m23_slow = 1.0e-22\nexp_p22_fast = 1.0e23\nexp_p23_slow = 1.0e24\nint_m22 = 1e-22\nint_p22 = 1e22\nd15_fast = 1.00000000000001\nd15_max = 9.99999999999999e+36\nd15_max_slow = 9.99999999999999e+37\nd16_slow = 1.000000000000001\nd17_slow = 0.0000000000000001\nfb4 = 1.0_0\nfb5 = 1.0e1_0\ninfv = 1.0e1000\nu1 = 1_024\nu2 = -1_024_567\nh0 = 0x0\nh1 = 0x1a_2B\nhm = 0x7fff_ffff_ffff_ffff\no1 = 0o755\nb1 = 0b1010_0101\n",
        );
        let sv: Value = parse(&sc)?;
        let Some(fz) = sv.get_float("z") else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(fz.to_bits(), 0);
        for &nk in ["nz", "nze", "nzs"].iter() {
            let Some(fnz) = sv.get_float(nk) else {
                assert!(false);
                return Ok(());
            };
            assert_eq!(fnz.to_bits(), 0x8000_0000_0000_0000);
        }
        assert!(sv.get_float("h") == Some(0.5) && sv.get_float("nh") == Some(-0.25));
        assert!(sv.get_float("e1") == Some(150.0) && sv.get_float("e2") == Some(0.015));
        assert!(sv.get_float("e0") == Some(1.0) && sv.get_float("en0") == Some(1.0));
        assert!(
            sv.get_float("exp_m22_fast") == Some(1.0e-21)
                && sv.get_float("exp_m23_slow") == Some(1.0e-22)
        );
        assert!(
            sv.get_float("exp_p22_fast") == Some(1.0e23)
                && sv.get_float("exp_p23_slow") == Some(1.0e24)
        );
        assert!(sv.get_float("int_m22") == Some(1e-22) && sv.get_float("int_p22") == Some(1e22));
        assert!(
            sv.get_float("d15_fast") == Some(1.00000000000001)
                && sv.get_float("d16_slow") == Some(1.000000000000001)
        );
        assert!(
            sv.get_float("d15_max") == Some(9.99999999999999e+36)
                && sv.get_float("d15_max_slow") == Some(9.99999999999999e+37)
        );
        assert!(
            sv.get_float("d17_slow") == Some(1e-16)
                && sv.get_float("fb4") == Some(1.0)
                && sv.get_float("fb5") == Some(1e10)
        );
        let Some(infv) = sv.get_float("infv") else {
            assert!(false);
            return Ok(());
        };
        assert!(infv > 1e308);
        assert!(sv.get_int("u1") == Some(1024) && sv.get_int("u2") == Some(-1024567));
        assert!(
            sv.get_int("h0") == Some(0)
                && sv.get_int("h1") == Some(0x1a2b)
                && sv.get_int("hm") == Some(i64::MAX)
        );
        assert!(sv.get_int("o1") == Some(493) && sv.get_int("b1") == Some(165));
        for &bad in [
            "00.5",
            "1.",
            "1.e2",
            "1.0e",
            "1.0e+",
            "1_",
            "1__0",
            "0x",
            "0x_1",
            "0x1__2",
            "0x1_",
            "-0x1",
            "+0x1",
            "0x8000_0000_0000_0000",
            "0o8",
            "0b2",
        ]
        .iter()
        {
            assert!(
                rejects(&rt::text(&[&"x = ", &bad, &"\n"]))
                    && check_rejects(&rt::text(&[&"x = ", &bad, &"\n"]))
            );
        }
        assert_eq!(&*set_value("x = 0\n", "x", "0x1a_2b")?, "x = 0x1a_2b\n");
        assert_eq!(&*set_value("x = 0\n", "x", "-0.0")?, "x = -0.0\n");
        Ok(())
    });
}

#[test]
fn wave2_header_prefix_cache_placement_and_release_invalidation() {
    rt::testing::check(|| {
        let hdoc: Str = Str::lit(
            "d.x = 1\n[d.b]\ny = 2\n[d.c]\nz = 3\n[a.b]\nv = 1\n[a.c]\nv = 2\n[a.c.d]\nv = 3\n[a.c .e]\nv = 4\n[a.c. f]\nv = 5\n[ab]\nx = 1\n[abc.d]\ny = 2\n[ab.c]\nz = 3\n[top]\n[[top.a]]\n[top.a.b]\nv = 10\n[[top.a]]\n[top.a.b]\nv = 20\n[top.other]\nv = 30\n",
        );
        let want: Str = Str::lit(
            "{\"d\":{\"x\":1,\"b\":{\"y\":2},\"c\":{\"z\":3}},\"a\":{\"b\":{\"v\":1},\"c\":{\"v\":2,\"d\":{\"v\":3},\"e\":{\"v\":4},\"f\":{\"v\":5}}},\"ab\":{\"x\":1,\"c\":{\"z\":3}},\"abc\":{\"d\":{\"y\":2}},\"top\":{\"a\":[{\"b\":{\"v\":10}},{\"b\":{\"v\":20}}],\"other\":{\"v\":30}}}",
        );
        assert_eq!(&*encode_json(&parse(&hdoc)?, false), &*want);
        let mut hdoc_jb = Bytes::new();
        json_into(hdoc.as_bytes(), &mut hdoc_jb)?;
        assert!(&hdoc_jb == want.as_bytes());
        let mut hjb = Bytes::new();
        json_into(b"[[a]]\n[a.b]\nx = 1\n[[a]]\n[a.b]\nx = 2\n", &mut hjb)?;
        assert!(&hjb == b"{\"a\":[{\"b\":{\"x\":1}},{\"b\":{\"x\":2}}]}");
        // AoT ancestor is excluded from both header-cache slots.
        let d_aot: Doc = parse_raw_doc(
            b"[[top.a]]\n[top.a.b]\nv = 10\n",
            Focus::Keep,
            Focus::Keep,
            &[],
        )?;
        assert!(d_aot.hdr_len == 0 && d_aot.hdr_plen == 0);
        // Select-release invalidation: [p.a] populates both hdr_len and hdr_plen; recycling [[arr]] clears both.
        let tail_segs: Vec<SeekSeg> = vec![
            SeekSeg::Key {
                name: Str::lit("arr"),
                index: -1,
            },
            SeekSeg::Index(-1),
        ];
        let before_rel: Str = Str::lit("[p.a]\nx = 1\n[[arr]]\n[arr.s]\ny = 1\n");
        let d_before: Doc = parse_raw_doc(
            before_rel.as_bytes(),
            Focus::Seek(0),
            Focus::Keep,
            &tail_segs,
        )?;
        assert!(d_before.hdr_len == 3 && d_before.hdr_plen == 1);
        let after_rel: Str = Str::lit("[p.a]\nx = 1\n[[arr]]\n[arr.s]\ny = 1\n[[arr]]\n");
        let d_after: Doc = parse_raw_doc(
            after_rel.as_bytes(),
            Focus::Seek(0),
            Focus::Keep,
            &tail_segs,
        )?;
        assert!(d_after.hdr_len == 0 && d_after.hdr_plen == 0);
        let d_after_skip: Doc = parse_raw_doc(after_rel.as_bytes(), Focus::Skip, Focus::Keep, &[])?;
        assert!(d_after_skip.hdr_len == 0 && d_after_skip.hdr_plen == 0);
        let hsegs: Vec<PathSeg> = parse_segments("top.a[1].b.v")?;
        let Some(Value::Int(hsel)) = select_segments_bytes(hdoc.as_bytes(), &hsegs)? else {
            assert!(false);
            return Ok(());
        };
        assert_eq!(hsel, 20);
        Ok(())
    });
}

#[test]
fn wave2_scan_fast_targets_bitmask_direct_and_64_vs_65_fallback() {
    rt::testing::check(|| {
        for &n in [64u64, 65u64].iter() {
            let mut bsrc: Str =
                Str::lit("arr = [\n  \"[sec]\",\n  \"k0 = 999\"\n]\n# [sec]\n[sec]\n");
            let mut bops: Vec<EditOp> = Vec::new();
            let mut targets: Vec<FastTarget> = Vec::new();
            for i in 0u64..n {
                bsrc.push_str(&rt::text(&[&"k", &i, &" = ", &i, &"\n"]));
                let path: Str = rt::text(&[&"sec.k", &i]);
                let segs: Vec<PathSeg> = parse_segments(&path)?;
                let Some(t) = build_fast_target(&segs) else {
                    assert!(false);
                    return Ok(());
                };
                targets.push_grown(t);
                bops.push_grown(EditOp::Set {
                    path,
                    raw_value: rt::text(&[&(i + 100)]),
                    as_string: false,
                });
            }
            bsrc.push_str("# eof");
            let bs = bsrc.as_bytes();
            let hit: bool = scan_fast_targets(bs, &mut targets, false);
            let fast_res: Option<Bytes> = try_fast_replace_batch(bs, &bops, Spec::V1_1)?;
            if n == 64 {
                assert!(hit);
                for &i in [0u64, 1u64, 31u64, 32u64, 33u64, 62u64, 63u64].iter() {
                    assert!(
                        &bs[targets[i as usize].start as usize..targets[i as usize].end as usize]
                            == rt::text(&[&i]).as_bytes()
                    );
                }
                let Some(fast_bytes) = &fast_res else {
                    assert!(false);
                    return Ok(());
                };
                let bout: Str = edit(&bsrc, &bops)?;
                assert!(fast_bytes == bout.as_bytes());
                let bp: Value = parse(&bout)?;
                let Some(st) = bp.get_table("sec") else {
                    assert!(false);
                    return Ok(());
                };
                for i in 0u64..64 {
                    assert!(st.get_int(&rt::text(&[&"k", &i])) == Some((i + 100) as i64));
                }
            } else {
                assert!(!hit);
                assert!(matches!(fast_res, None));
                let bout: Str = edit(&bsrc, &bops)?;
                let bp: Value = parse(&bout)?;
                let Some(st) = bp.get_table("sec") else {
                    assert!(false);
                    return Ok(());
                };
                for &i in [0u64, 31u64, 32u64, 63u64, 64u64].iter() {
                    assert!(st.get_int(&rt::text(&[&"k", &i])) == Some((i + 100) as i64));
                }
            }
        }
        // Empty targets, duplicate target in batch (fallback) vs scan_fast_targets (both bits filled), AoT, dotted, and quoted skips.
        let mut empty_t: Vec<FastTarget> = Vec::new();
        assert!(!scan_fast_targets(b"[sec]\nk = 1\n", &mut empty_t, false));
        let dup_ops: Vec<EditOp> = vec![
            EditOp::Set {
                path: Str::lit("sec.k"),
                raw_value: Str::lit("1"),
                as_string: false,
            },
            EditOp::Set {
                path: Str::lit("sec.k"),
                raw_value: Str::lit("2"),
                as_string: false,
            },
        ];
        assert!(matches!(
            try_fast_replace_batch(b"[sec]\nk = 0\n", &dup_ops, Spec::V1_1)?,
            None
        ));
        assert_eq!(&*edit("[sec]\nk = 0\n", &dup_ops)?, "[sec]\nk = 2\n");
        let csrc: Str = Str::lit(
            "rk = 1 # root\nq = \"a \\\"[pkg]\\\" b\"\nml = \"\"\"\n[[pkg]]\nv = \"fake\"\n\"\"\"\nlit = '''\n[a.b]\nx = 0\n'''\n[a.b]\nx = 42\n[[pkg]]\nv = \"zero\"\n[[pkg]]\nv = \"one\"\n[pkg.sub]\nw = 9\n",
        );
        let cs = csrc.as_bytes();
        let mut mt: Vec<FastTarget> = Vec::new();
        for &p in ["rk", "a.b.x", "pkg[1].v", "pkg[0].v", "rk"].iter() {
            let segs: Vec<PathSeg> = parse_segments(p)?;
            let Some(t) = build_fast_target(&segs) else {
                assert!(false);
                return Ok(());
            };
            mt.push_grown(t);
        }
        assert!(scan_fast_targets(cs, &mut mt, false));
        assert!(&cs[mt[0].start as usize..mt[0].end as usize] == b"1");
        assert!(&cs[mt[1].start as usize..mt[1].end as usize] == b"42");
        assert!(&cs[mt[2].start as usize..mt[2].end as usize] == b"\"one\"");
        assert!(&cs[mt[3].start as usize..mt[3].end as usize] == b"\"zero\"");
        assert!(mt[4].start == mt[0].start && mt[4].end == mt[0].end);
        // AoT ancestor triggers dot_mask bailout for dotted section target pkg.sub.w.
        let Some(dot_aot_t) = build_fast_target(&parse_segments("pkg.sub.w")?) else {
            assert!(false);
            return Ok(());
        };
        let mut dot_aot: Vec<FastTarget> = vec![dot_aot_t];
        assert!(!scan_fast_targets(cs, &mut dot_aot, false));
        // Missing key returns false; want_line returns full line span including newline.
        let Some(miss_t) = build_fast_target(&parse_segments("pkg[2].v")?) else {
            assert!(false);
            return Ok(());
        };
        let mut miss_v: Vec<FastTarget> = vec![miss_t];
        assert!(!scan_fast_targets(cs, &mut miss_v, false));
        let Some(line_t) = build_fast_target(&parse_segments("a.b.x")?) else {
            assert!(false);
            return Ok(());
        };
        let mut line_v: Vec<FastTarget> = vec![line_t];
        assert!(scan_fast_targets(cs, &mut line_v, true));
        assert!(&cs[line_v[0].start as usize..line_v[0].end as usize] == b"x = 42\n");
        Ok(())
    });
}

#[test]
fn json_doc_fallback_keeps_packed_aot_promotion_and_interleaved_flat_arrays_linear() {
    rt::testing::check(|| {
        let block: Str = Str::lit("[[p]]\n[[p.a]]\nx=1\n[[p.b]]\ny=1\n[[p.a]]\nx=2\n");
        let block_json: Str = Str::lit("{\"a\":[{\"x\":1},{\"x\":2}],\"b\":[{\"y\":1}]}");
        for ki in 0u64..2 {
            let k: u64 = if ki == 0 { 300 } else { 600 };
            let mut src_b = Bytes::new();
            let mut want: Str = Str::lit("{\"p\":[");
            for i in 0u64..k {
                rt::push_bytes(&mut src_b, block.as_bytes());
                if i > 0 {
                    want.push_str(",");
                }
                want.push_str(&block_json);
            }
            want.push_str("]}");
            let src: Str = bytes_to_str(&src_b)?;
            assert!(src.len() > 4096);
            let mut jb = Bytes::new();
            json_into(src.as_bytes(), &mut jb)?;
            assert!(&jb == want.as_bytes());
            let mut tb = Bytes::new();
            tagged_json_into_with(src.as_bytes(), Spec::V1_1, &mut tb)?;
            assert!(&tb == encode_json(&parse(&src)?, true).as_bytes());
            let d: Doc = parse_raw_doc(src.as_bytes(), Focus::Json, Focus::Json, &[])?;
            assert!(doc_body_capacity(&d) <= 12 * src.len() as u64 + 65536);
            let dt: Doc = parse_raw_doc_tagged(src.as_bytes(), Focus::Json, Focus::Json, &[])?;
            assert!(doc_body_capacity(&dt) <= 24 * src.len() as u64 + 65536);
        }
        for ki in 0u64..2 {
            let k: u64 = if ki == 0 { 300 } else { 600 };
            let mut src_b = Bytes::new();
            let mut want: Str = Str::lit("{\"p\":{\"k\":1}");
            rt::push_bytes(&mut src_b, "[p]\nk=1\n".as_bytes());
            for i in 0u64..k {
                rt::push_bytes(&mut src_b, rt::text(&[&"[[a", &i, &"]]\nx=1\n"]).as_bytes());
                want.push_str(&rt::text(&[&",\"a", &i, &"\":[{\"x\":1},{\"x\":2}]"]));
            }
            for i in 0u64..k {
                rt::push_bytes(&mut src_b, rt::text(&[&"[[a", &i, &"]]\nx=2\n"]).as_bytes());
            }
            want.push_str("}");
            let src: Str = bytes_to_str(&src_b)?;
            assert!(src.len() > 4096);
            let mut jb = Bytes::new();
            json_into(src.as_bytes(), &mut jb)?;
            assert!(&jb == want.as_bytes());
            let mut tb = Bytes::new();
            tagged_json_into_with(src.as_bytes(), Spec::V1_1, &mut tb)?;
            assert!(&tb == encode_json(&parse(&src)?, true).as_bytes());
            let d: Doc = parse_raw_doc(src.as_bytes(), Focus::Json, Focus::Json, &[])?;
            assert!(doc_body_capacity(&d) <= 12 * src.len() as u64 + 65536);
            let dt: Doc = parse_raw_doc_tagged(src.as_bytes(), Focus::Json, Focus::Json, &[])?;
            assert!(doc_body_capacity(&dt) <= 24 * src.len() as u64 + 65536);
        }
        Ok(())
    });
}

#[test]
fn json_doc_fallback_streams_clean_cargo_lock_with_leading_version_without_root_pre_reserve() {
    rt::testing::check(|| {
        let mut src: Str = Str::lit("version = 3\n\n");
        let mut want: Str = Str::lit("{\"version\":3,\"package\":[");
        for i in 0u64..1500 {
            src.push_str(&rt::text(&[
                &"[[package]]\nname = \"pkg-",
                &i,
                &"\"\nversion = \"1.0.",
                &i,
                &"\"\n",
            ]));
            if i > 0 {
                want.push_str(",");
            }
            want.push_str(&rt::text(&[
                &"{\"name\":\"pkg-",
                &i,
                &"\",\"version\":\"1.0.",
                &i,
                &"\"}",
            ]));
        }
        want.push_str("]}");
        assert!(src.len() > 65536);
        let mut jb = Bytes::new();
        json_into(src.as_bytes(), &mut jb)?;
        assert!(&jb == want.as_bytes());
        let mut tb = Bytes::new();
        tagged_json_into_with(src.as_bytes(), Spec::V1_1, &mut tb)?;
        assert!(&tb == encode_json(&parse(&src)?, true).as_bytes());
        let d: Doc = parse_raw_doc(src.as_bytes(), Focus::Json, Focus::Json, &[])?;
        assert!(d.body_pool.capacity() <= 1024);
        assert!(d.body_pool.len() <= 1024);
        assert_eq!(d.field_pool.len() as u64, 0);
        assert!(!d.field_pool_reserved);
        let dt: Doc = parse_raw_doc_tagged(src.as_bytes(), Focus::Json, Focus::Json, &[])?;
        assert!(dt.body_pool.capacity() <= 1024);
        assert_eq!(dt.field_pool.len() as u64, 0);
        assert!(!dt.field_pool_reserved);
        Ok(())
    });
}

#[test]
fn json_doc_fallback_leaves_body_and_field_pools_unused_for_skip_and_last_item_seek() {
    rt::testing::check(|| {
        let mut skip_b = Bytes::new();
        for _ in 0u64..200 {
            rt::push_bytes(&mut skip_b, "[[p]]\n[p.a]\nx=1\n[p.b]\ny=2\n".as_bytes());
        }
        rt::push_bytes(&mut skip_b, "[[p]]\n".as_bytes());
        let skip_s: Str = bytes_to_str(&skip_b)?;
        let d_skip: Doc = parse_raw_doc(skip_s.as_bytes(), Focus::Skip, Focus::Keep, &[])?;
        assert_eq!(d_skip.body_pool.capacity() as u64, 0);
        assert_eq!(d_skip.field_pool.len() as u64, 0);
        assert!(!d_skip.field_pool_reserved);
        let mut seek_b = Bytes::new();
        for i in 0u64..200 {
            rt::push_bytes(
                &mut seek_b,
                rt::text(&[&"[[p]]\n[p.a]\nx=", &i, &"\n[p.b]\ny=", &i, &"\n"]).as_bytes(),
            );
        }
        let seek_s: Str = bytes_to_str(&seek_b)?;
        let segs: Vec<PathSeg> = parse_segments("p[-1]")?;
        let mut sb = Bytes::new();
        assert!(matches!(
            select_json_into(seek_s.as_bytes(), &segs, &mut sb)?,
            SelectResult::Found
        ));
        assert!(&sb == b"{\"a\":{\"x\":199},\"b\":{\"y\":199}}");
        let seek_segs: Vec<SeekSeg> = vec![
            SeekSeg::Key {
                name: Str::lit("p"),
                index: -1,
            },
            SeekSeg::Index(-1),
        ];
        let d_seek: Doc =
            parse_raw_doc(seek_s.as_bytes(), Focus::Seek(0), Focus::Json, &seek_segs)?;
        assert_eq!(d_seek.body_pool.len() as u64, 0);
        assert_eq!(d_seek.body_pool.capacity() as u64, 0);
        assert_eq!(d_seek.field_pool.len() as u64, 0);
        assert!(!d_seek.field_pool_reserved);
        assert!(d_seek.nodes.len() <= 5);
        Ok(())
    });
}

#[test]
fn json_doc_fallback_promotes_the_interleaved_parent_node_once_with_linear_capacity() {
    rt::testing::check(|| {
        let mut src: Str = Str::new();
        for i in 0u64..101 {
            src.push_str(&rt::text(&[&"[a.s", &i, &"]\n"]));
            src.push_str(&rt::text(&[&"v = ", &i, &"\n"]));
        }
        let d: Doc = parse_raw_doc(src.as_bytes(), Focus::Json, Focus::Json, &[])?;
        let a_field: Field = d.nodes[ROOT.raw as usize].fields[0];
        assert_eq!((a_field.end_tag & 7), TAG_TABLE);
        let a_raw: u64 = a_field.payload;
        assert!(!d.nodes[a_raw as usize].body.is_empty() && d.nodes[a_raw as usize].body_len == 0);
        let mut promoted: u64 = 0;
        for i in 0..d.nodes.len() as u64 {
            if !d.nodes[i as usize].body.is_empty() && d.nodes[i as usize].body_len == 0 {
                promoted += 1;
            }
        }
        assert_eq!(promoted, 1);
        assert!(doc_body_capacity(&d) <= 3 * src.len() as u64 + 65536);
        let mut jb = Bytes::new();
        json_into(src.as_bytes(), &mut jb)?;
        assert!(&jb == encode_json(&parse(&src)?, false).as_bytes());
        let mut tb = Bytes::new();
        tagged_json_into_with(src.as_bytes(), Spec::V1_1, &mut tb)?;
        assert!(&tb == encode_json(&parse(&src)?, true).as_bytes());
        Ok(())
    });
}

#[test]
fn seek_to_json_flat_path_matches_parse_for_tables_and_aot_while_leaving_json_pools_unused() {
    rt::testing::check(|| {
        let mut pad: Str = Str::new();
        for _ in 0..8u64 {
            pad.push_str("0123456789abcdef0123456789abcdef");
        }
        let mut table_src: Str = Str::lit("other = 1\n[section]\n");
        for i in 0u64..20 {
            table_src.push_str(&rt::text(&[&"k", &i, &" = \"", &pad, &i, &"\"\n"]));
        }
        table_src.push_str("[section.inner]\nz = true\n");
        assert!(table_src.len() > 4096);
        let table_want: Str = encode_json(&parse(&table_src)?, false);
        let mut jb = Bytes::new();
        json_into(table_src.as_bytes(), &mut jb)?;
        assert!(&jb == table_want.as_bytes());
        let mut tb = Bytes::new();
        tagged_json_into_with(table_src.as_bytes(), Spec::V1_1, &mut tb)?;
        assert!(&tb == encode_json(&parse(&table_src)?, true).as_bytes());
        let table_segs: Vec<PathSeg> = parse_segments("section")?;
        let mut sb = Bytes::new();
        assert!(matches!(
            select_json_into(table_src.as_bytes(), &table_segs, &mut sb)?,
            SelectResult::Found
        ));
        let table_exp = Value::select_segments(parse(&table_src)?, &table_segs);
        let Some(tev) = &table_exp else {
            assert!(false);
            return Ok(());
        };
        assert!(&sb == encode_json(tev, false).as_bytes());
        let seek_table: Vec<SeekSeg> = vec![SeekSeg::Key {
            name: Str::lit("section"),
            index: -1,
        }];
        let d_table: Doc = parse_raw_doc(
            table_src.as_bytes(),
            Focus::Seek(0),
            Focus::Json,
            &seek_table,
        )?;
        assert_eq!(d_table.body_pool.len() as u64, 0);
        assert_eq!(d_table.body_pool.capacity() as u64, 0);
        assert_eq!(d_table.field_pool.len() as u64, 0);
        assert!(!d_table.field_pool_reserved);
        assert!(d_table.nodes.len() <= 8);
        let mut aot_src: Str = Str::new();
        for i in 0u64..12 {
            aot_src.push_str("[[items]]\n");
            for k in 0u64..6 {
                aot_src.push_str(&rt::text(&[&"f", &k, &" = ", &i, &"\n"]));
            }
            aot_src.push_str(&rt::text(&[&"name = \"item-", &i, &"\"\n"]));
        }
        let aot_want: Str = encode_json(&parse(&aot_src)?, false);
        let mut ajb = Bytes::new();
        json_into(aot_src.as_bytes(), &mut ajb)?;
        assert!(&ajb == aot_want.as_bytes());
        let mut atb = Bytes::new();
        tagged_json_into_with(aot_src.as_bytes(), Spec::V1_1, &mut atb)?;
        assert!(&atb == encode_json(&parse(&aot_src)?, true).as_bytes());
        let aot_segs: Vec<PathSeg> = parse_segments("items")?;
        let mut asb = Bytes::new();
        assert!(matches!(
            select_json_into(aot_src.as_bytes(), &aot_segs, &mut asb)?,
            SelectResult::Found
        ));
        let aot_exp = Value::select_segments(parse(&aot_src)?, &aot_segs);
        let Some(aev) = &aot_exp else {
            assert!(false);
            return Ok(());
        };
        assert!(&asb == encode_json(aev, false).as_bytes());
        let seek_aot: Vec<SeekSeg> = vec![SeekSeg::Key {
            name: Str::lit("items"),
            index: -1,
        }];
        let d_aot: Doc = parse_raw_doc(aot_src.as_bytes(), Focus::Seek(0), Focus::Json, &seek_aot)?;
        assert_eq!(d_aot.body_pool.len() as u64, 0);
        assert_eq!(d_aot.body_pool.capacity() as u64, 0);
        assert_eq!(d_aot.field_pool.len() as u64, 0);
        assert!(!d_aot.field_pool_reserved);
        assert!(d_aot.nodes.len() <= 8);
        Ok(())
    });
}

#[test]
fn json_doc_fallback_keeps_fields_private_sticky_across_packed_aot_reuse() {
    rt::testing::check(|| {
        let mut src: Str = Str::lit("[[p]]\n");
        let mut want: Str = Str::lit("{\"p\":[{");
        for i in 0u64..33 {
            src.push_str(&rt::text(&[&"k", &i, &" = ", &i, &"\n"]));
            if i > 0 {
                want.push_str(",");
            }
            want.push_str(&rt::text(&[&"\"k", &i, &"\":", &i]));
        }
        src.push_str("[[p]]\nsmall = 1\n[p.meta]\nk = 2\n");
        want.push_str("},{\"small\":1,\"meta\":{\"k\":2}}]}");
        assert_eq!(&*encode_json(&parse(&src)?, false), &*want);
        let mut jb = Bytes::new();
        json_into(src.as_bytes(), &mut jb)?;
        assert!(&jb == want.as_bytes());
        let mut tb = Bytes::new();
        tagged_json_into_with(src.as_bytes(), Spec::V1_1, &mut tb)?;
        assert!(&tb == encode_json(&parse(&src)?, true).as_bytes());
        let d: Doc = parse_raw_doc(src.as_bytes(), Focus::Json, Focus::Json, &[])?;
        let p_field: Field = d.nodes[ROOT.raw as usize].fields[0];
        assert_eq!((p_field.end_tag & 7), TAG_ARRAY);
        let aid: u64 = p_field.payload;
        assert_eq!(d.arrays[aid as usize].items.len() as u64, 1);
        let first_item: NodeId = d.arrays[aid as usize].items[0];
        let item_raw: u64 = first_item.raw;
        assert!(d.nodes[item_raw as usize].fields_private);
        assert_eq!(d.nodes[item_raw as usize].pool_len, 0);
        assert!(d.nodes[item_raw as usize].fields.len() >= 2);
        Ok(())
    });
}

#[test]
fn json_doc_fallback_reopen_under_aot_tail_keeps_child_and_live_sibling_intact() {
    rt::testing::check(|| {
        let mut src: Str = Str::new();
        for i in 0u64..3 {
            src.push_str(&rt::text(&[
                &"[[p]]\n[p.a.c]\ny = ",
                &i,
                &"\n[p.a]\nx = ",
                &i,
                &"\n[p.b]\nz = ",
                &i,
                &"\n",
            ]));
        }
        let want: Str = Str::lit(
            "{\"p\":[{\"a\":{\"c\":{\"y\":0},\"x\":0},\"b\":{\"z\":0}},{\"a\":{\"c\":{\"y\":1},\"x\":1},\"b\":{\"z\":1}},{\"a\":{\"c\":{\"y\":2},\"x\":2},\"b\":{\"z\":2}}]}",
        );
        assert_eq!(&*encode_json(&parse(&src)?, false), &*want);
        let mut jb = Bytes::new();
        json_into(src.as_bytes(), &mut jb)?;
        assert!(&jb == want.as_bytes());
        let mut tb = Bytes::new();
        tagged_json_into_with(src.as_bytes(), Spec::V1_1, &mut tb)?;
        assert!(&tb == encode_json(&parse(&src)?, true).as_bytes());
        let d: Doc = parse_raw_doc(src.as_bytes(), Focus::Json, Focus::Json, &[])?;
        let root_focus: Focus = d.nodes[ROOT.raw as usize].focus;
        assert!(matches!(root_focus, Focus::Json));
        assert_eq!(d.nodes.len() as u64, 13);
        assert!(!d.body_pool.is_empty());
        assert!(!d.field_pool.is_empty());
        let p_field: Field = d.nodes[ROOT.raw as usize].fields[0];
        assert_eq!(field_tag(p_field), TAG_ARRAY);
        assert_eq!(d.arrays[p_field.payload as usize].items.len() as u64, 3);
        let segs: Vec<PathSeg> = parse_segments("p[-1]")?;
        let mut sb = Bytes::new();
        assert!(matches!(
            select_json_into(src.as_bytes(), &segs, &mut sb)?,
            SelectResult::Found
        ));
        assert!(&sb == b"{\"a\":{\"c\":{\"y\":2},\"x\":2},\"b\":{\"z\":2}}");
        Ok(())
    });
}

#[test]
fn json_doc_fallback_aborts_zero_byte_streams_without_truncating_sibling_pooled_bytes() {
    rt::testing::check(|| {
        let header_abort: Str = Str::lit(
            "version = 3\n[[package]]\n[package.meta]\nrank = 1\n[[package]]\nname = \"b\"\n",
        );
        let header_want: Str = encode_json(&parse(&header_abort)?, false);
        let mut hb = Bytes::new();
        json_into(header_abort.as_bytes(), &mut hb)?;
        assert!(&hb == header_want.as_bytes());
        let mut htb = Bytes::new();
        tagged_json_into_with(header_abort.as_bytes(), Spec::V1_1, &mut htb)?;
        assert!(&htb == encode_json(&parse(&header_abort)?, true).as_bytes());
        let hd: Doc = parse_raw_doc(header_abort.as_bytes(), Focus::Json, Focus::Json, &[])?;
        assert!(!hd.body_pool.is_empty());
        let value_abort: Str =
            Str::lit("[[package]]\n\"name\" = { a = 1 }\n[[package]]\nname = \"b\"\n");
        let value_want: Str = encode_json(&parse(&value_abort)?, false);
        let mut vb = Bytes::new();
        json_into(value_abort.as_bytes(), &mut vb)?;
        assert!(&vb == value_want.as_bytes());
        let mut vtb = Bytes::new();
        tagged_json_into_with(value_abort.as_bytes(), Spec::V1_1, &mut vtb)?;
        assert!(&vtb == encode_json(&parse(&value_abort)?, true).as_bytes());
        let vd: Doc = parse_raw_doc(value_abort.as_bytes(), Focus::Json, Focus::Json, &[])?;
        assert!(!vd.body_pool.is_empty());
        Ok(())
    });
}

#[test]
fn json_doc_fallback_pooled_slices_stay_within_pool_bounds_for_every_live_node() {
    rt::testing::check(|| {
        let mut src: Str = Str::lit(
            "version = 3\n[top]\na = 1\nb = \"x\"\n[top.sub]\nc = [1, 2, 3]\n[[items]]\nname = \"one\"\nk0 = 1\n[items.meta]\ntier = \"gold\"\nrank = 7\n[[items]]\nname = \"two\"\n[items.meta]\ntier = \"silver\"\nrank = 8\n[wide]\n",
        );
        for i in 0u64..20 {
            src.push_str(&rt::text(&[&"f", &i, &" = ", &i, &"\n"]));
        }
        let d: Doc = parse_raw_doc(src.as_bytes(), Focus::Json, Focus::Json, &[])?;
        assert!(!d.field_pool.is_empty());
        assert!(!d.body_pool.is_empty());
        for i in 0..d.nodes.len() as u64 {
            assert!(
                d.nodes[i as usize].pool_start + d.nodes[i as usize].pool_len
                    <= d.field_pool.len() as u64
            );
            assert!(
                d.nodes[i as usize].body_start + d.nodes[i as usize].body_len
                    <= d.body_pool.len() as u64
            );
            if d.nodes[i as usize].pool_len > 0 {
                assert_eq!(d.nodes[i as usize].fields.len() as u64, 0);
            }
            if d.nodes[i as usize].body_len > 0 {
                assert_eq!(d.nodes[i as usize].body.len() as u64, 0);
            }
        }
        let mut jb = Bytes::new();
        json_into(src.as_bytes(), &mut jb)?;
        assert!(&jb == encode_json(&parse(&src)?, false).as_bytes());
        Ok(())
    });
}
