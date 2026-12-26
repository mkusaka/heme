//! `pkg/toml/toml_tests.blood`: strings, escapes, keys, nesting, error places, and the inside of
//! the fast paths and pools.
use super::*;
use crate::edit::target::{self, Target};
use crate::parse::testing::{Child, Doc, Focus, Key, Node, ROOT, Seek, kept_scalar, raw_doc};
use std::borrow::Borrow;

fn rejects(text: impl AsRef<[u8]>) -> bool {
    parse(text).is_err()
}

fn error_of(text: impl AsRef<[u8]>) -> Option<Error> {
    parse(text).err()
}

fn all_rejected(cases: &[&str]) -> bool {
    cases.iter().all(rejects)
}

fn all_rejected_v10(cases: &[&str]) -> bool {
    cases.iter().all(|c| parse_with(c, Spec::V1_0).is_err())
}

fn all_accepted(cases: &[&str]) -> bool {
    !cases.iter().any(rejects)
}

fn str_is(v: impl Borrow<Value>, key: &str, want: &str) -> bool {
    v.borrow().get_str(key) == Some(want)
}

fn int_is(v: impl Borrow<Value>, key: &str, want: i64) -> bool {
    v.borrow().get_int(key) == Some(want)
}

fn bool_is(v: impl Borrow<Value>, key: &str, want: bool) -> bool {
    v.borrow().get_bool(key) == Some(want)
}

fn date_is(v: &Value, key: &str, want: &str, kind: Kind) -> bool {
    v.get_time(key) == Some((want, kind))
}

fn float_of(v: &Value, key: &str) -> f64 {
    v.get_float(key).unwrap_or(0.0)
}

fn len_is(v: &Value, key: &str, want: usize) -> bool {
    match v.get(key) {
        Some(Value::Array(items)) => items.len() == want,
        Some(Value::Table(entries)) => entries.len() == want,
        _ => false,
    }
}

/// Whether `text` is one JSON value, for the little that the test needs.
fn is_json(text: &str) -> bool {
    fn value(s: &[u8], at: &mut usize) -> bool {
        match s.get(*at) {
            Some(b'{') => {
                loop {
                    *at += 1;
                    if !string(s, at) || s.get(*at) != Some(&b':') {
                        return false;
                    }
                    *at += 1;
                    if !value(s, at) {
                        return false;
                    }
                    match s.get(*at) {
                        Some(b',') => {}
                        Some(b'}') => break,
                        _ => return false,
                    }
                }
                *at += 1;
                true
            }
            Some(b'"') => string(s, at),
            _ => {
                let from = *at;
                while s.get(*at).is_some_and(u8::is_ascii_digit) {
                    *at += 1;
                }
                *at > from
            }
        }
    }
    fn string(s: &[u8], at: &mut usize) -> bool {
        if s.get(*at) != Some(&b'"') {
            return false;
        }
        let rest = &s[*at + 1..];
        let Some(end) = rest.iter().position(|b| *b == b'"') else {
            return false;
        };
        *at += end + 2;
        rest[..end].iter().all(|b| *b >= 0x20 && *b != b'\\')
    }
    let mut at = 0;
    value(text.as_bytes(), &mut at) && at == text.len()
}

fn json_into(text: &str, spec: Spec, out: &mut Vec<u8>) -> Result<(), Error> {
    parse::to_json(text.as_bytes(), spec, false, out)
}

fn select_json_into(
    text: &str,
    segs: &[Seg],
    spec: Spec,
    out: &mut Vec<u8>,
) -> Result<bool, Error> {
    parse::select_json(text.as_bytes(), segs, spec, false, out)
}

fn wrap_inline_depth(inner: &str, depth: usize, tail: &str) -> String {
    let close = format!(",{tail}}}").repeat(depth);
    format!("a = {}{inner}{close}\n", "{b=".repeat(depth))
}

fn build_branch_inline(depth: usize, fanout: usize) -> String {
    let mut cur = "1".to_string();
    for _ in 0..depth {
        let members = ["a", "b", "d", "e"].map(|k| format!("{k}={cur},"));
        cur = format!("{{{}'c'=1}}", members[..fanout].concat());
    }
    format!("a = {cur}\n")
}

#[track_caller]
fn assert_valid_inline_parity(src: &str, spec: Spec) {
    check_with(src, spec).unwrap();
    let parsed = parse_with(src, spec).unwrap();
    let expected = encode_json(&parsed, false);
    assert_eq!(to_json(src, spec, false).unwrap(), expected);
    assert_eq!(select_json(src, &[], spec).unwrap(), Some(expected));
    let a = [key("a")];
    let av = testing::select_value(src.as_bytes(), &a, spec).unwrap();
    let a_json = select_json(src, &a, spec).unwrap();
    assert_eq!(a_json, Some(encode_json(&av.unwrap(), false)));
}

#[track_caller]
fn assert_err_inline_parity(src: &str, spec: Spec, want_msg: &str) {
    let ep = parse_with(src, spec).unwrap_err();
    assert_eq!(ep.msg, want_msg);
    assert_eq!(check_with(src, spec).unwrap_err(), ep);
    let mut jout = b"PRE:".to_vec();
    assert_eq!(json_into(src, spec, &mut jout).unwrap_err(), ep);
    assert_eq!(jout, b"PRE:");
    let mut sout = b"SEL:".to_vec();
    let es = select_json_into(src, &[key("a")], spec, &mut sout).unwrap_err();
    assert_eq!(es, ep);
    assert_eq!(sout, b"SEL:");
}

/// The step of a path that takes any key.
fn seek(name: &str) -> Seek {
    Seek::Key {
        name: name.into(),
        index: None,
    }
}

fn doc_body_capacity(d: &Doc) -> usize {
    let own = d.nodes.iter().map(|n| n.body.capacity());
    d.body_pool.capacity() + own.sum::<usize>()
}

#[track_caller]
fn assert_reject_parity(doc: &str, paths: &[&str], parts: &[&str]) {
    let want = error_of(doc).unwrap();
    assert_eq!(check(doc).unwrap_err(), want);
    let mut buf = b"PRE".to_vec();
    let e_json = json_into(doc, Spec::V1_1, &mut buf).unwrap_err();
    assert_eq!(e_json, want);
    assert_eq!(buf, b"PRE");
    let parts: Vec<Seg> = parts.iter().map(|p| key(p)).collect();
    let select = |segs: &[Seg]| testing::select_value(doc.as_bytes(), segs, Spec::V1_1);
    assert_eq!(select(&parts).unwrap_err(), want);
    for path in paths {
        let segs = segs(path);
        assert_eq!(select(&segs).unwrap_err(), want);
        let e_sel = select_json_into(doc, &segs, Spec::V1_1, &mut buf).unwrap_err();
        assert_eq!(e_sel, want);
        assert_eq!(buf, b"PRE");
    }
}

#[test]
fn error_spans_report_exact_line_col_and_raw_byte_offset_across_crlf_inputs() {
    match error_of("a = 1\r\nb = [") {
        Some(e) => {
            assert_eq!(e.line, 2);
            assert_eq!(e.col, 6);
            assert_eq!(e.offset, 12);
        }
        None => panic!(),
    }
    match error_of("a = 1\r\n[bad") {
        Some(e) => {
            assert_eq!(e.line, 2);
            assert_eq!(e.col, 5);
            assert_eq!(e.offset, 11);
        }
        None => panic!(),
    }
    match error_of("a = True") {
        Some(e) => {
            assert_eq!(e.line, 1);
            assert_eq!(e.col, 5);
            assert_eq!(e.offset, 4);
            assert_eq!(e.msg, "expected a value");
        }
        None => panic!(),
    }
}

#[test]
fn every_scalar_and_typed_value_accessor_behaves_strictly() {
    let v = parse(
        "s = \"hi\"\ni = 42\nf = 3.5\nb = true\nd = 2024-02-29\narr = [1, 2]\n'c.d' = 9\n[tbl]\nk = \"v\"\n",
    ).unwrap();
    assert!(str_is(&v, "s", "hi"));
    assert!(int_is(&v, "i", 42));
    assert!(bool_is(&v, "b", true));
    assert_eq!(float_of(&v, "f"), 3.5);
    assert!(date_is(&v, "d", "2024-02-29", Kind::LocalDate));
    assert!(int_is(&v, "c.d", 9));
    assert!(!len_is(&v, "d", 0));

    match v.get_table("tbl") {
        Some(t) => assert!(str_is(t, "k", "v")),
        None => panic!(),
    }
    match v.get_array("arr") {
        Some(items) => assert!(items.len() == 2),
        None => panic!(),
    }

    // Mismatched types and missing keys return None without deep-copying unrelated subtrees.
    assert_eq!(v.get("missing"), None);
    assert_eq!(v.get_str("tbl"), None);
    assert_eq!(v.get_int("s"), None);
    assert_eq!(v.get_bool("i"), None);
    assert_eq!(v.get_table("arr"), None);
    assert_eq!(v.get_array("tbl"), None);

    // Accessors on a non-table scalar return None.
    let scalar = Value::Int(7);
    assert_eq!(scalar.get("a"), None);
    assert_eq!(scalar.get_str("a"), None);
    assert_eq!(scalar.get_int("a"), None);
    assert_eq!(scalar.get_bool("a"), None);
    assert_eq!(scalar.get_table("a"), None);
    assert_eq!(scalar.get_array("a"), None);
}

#[test]
fn booleans_are_lowercase_and_exact() {
    let v = parse("t = true\nf = false\n").unwrap();
    assert!(bool_is(&v, "t", true));
    assert!(bool_is(&v, "f", false));
    assert!(all_rejected(&[
        "a = True",
        "a = False",
        "a = TRUE",
        "a = FALSE",
        "a = trUe",
        "a = falsE",
        "a = tru",
        "a = fals",
        "a = truer",
        "a = falsey",
        "a = t",
        "a = f",
    ]));
}

#[test]
fn basic_and_literal_strings_handle_all_toml_1_0_escapes_and_unicode_scalar_bounds() {
    let v = parse(
        "plain = \"hello world café 😀\"\nesc = \"\\b\\t\\n\\f\\r\\\"\\\\\"\nuni = \"\\u0000\\u007f\\u00e9\\uD7FF\\uE000\\uFFFF\\U0001F600\\U0010FFFF\"\nlit = 'no \\escapes \\u0041 \there'\n",
    ).unwrap();
    assert!(str_is(&v, "plain", "hello world café 😀"));
    assert!(str_is(&v, "esc", "\u{8}\t\n\u{c}\r\"\\"));
    assert!(str_is(
        &v,
        "uni",
        "\u{0}\u{7f}é\u{d7ff}\u{e000}\u{ffff}😀\u{10ffff}"
    ));
    assert!(str_is(&v, "lit", "no \\escapes \\u0041 \there"));

    assert!(all_rejected(&[
        "a = \"\\uD800\"",
        "a = \"\\uDBFF\"",
        "a = \"\\uDC00\"",
        "a = \"\\uDFFF\"",
        "a = \"\\uD83D\\uDE00\"",
        "a = \"\\U0000D800\"",
        "a = \"\\U0000DFFF\"",
        "a = \"\\U00110000\"",
        "a = \"\\UFFFFFFFF\"",
        "a = \"\\u123\"",
        "a = \"\\u123g\"",
        "a = \"\\U1234567\"",
        "a = \"\\u+041\"",
        "a = \"\\q\"",
        "a = \"\\/\"",
        "a = \"\\'\"",
        "a = \"\\0\"",
        "a = \"\\a\"",
        "a = \"\\v\"",
        "a = \"\\ \"",
        "a = \"\\\n\"",
        "a = \"a\nb\"",
        "a = \"a\r\nb\"",
        "a = 'a\nb'",
        "a = 'a\r\nb'",
        "a = \"unterminated",
        "a = \"\\",
        "a = 'unterminated",
    ]));
}

#[test]
fn multi_line_strings_trim_first_newline_handle_line_ending_backslash_and_allow_up_to_2_trailing_quotes()
 {
    assert!(str_is(
        parse("a = \"\"\"\nhello\nworld\"\"\"").unwrap(),
        "a",
        "hello\nworld"
    ));
    assert!(str_is(
        parse("a = \"\"\"\r\nhello\r\nworld\"\"\"").unwrap(),
        "a",
        "hello\nworld"
    ));
    assert!(str_is(
        parse("a = \"\"\"\n\nonly-first\"\"\"").unwrap(),
        "a",
        "\nonly-first"
    ));
    assert!(str_is(
        parse("a = \"\"\" \nkeep-space\"\"\"").unwrap(),
        "a",
        " \nkeep-space"
    ));
    assert!(str_is(
        parse("a = \"\"\"one \\  \t\n  \t\n   two\"\"\"").unwrap(),
        "a",
        "one two"
    ));
    assert!(str_is(
        parse("a = \"\"\"one \\  \r\n   two\"\"\"").unwrap(),
        "a",
        "one two"
    ));
    assert!(str_is(
        parse("a = \"\"\"\\\\\n  keep\"\"\"").unwrap(),
        "a",
        "\\\n  keep"
    ));
    assert!(str_is(parse("a = \"\"\"\\ \n\"\"\"").unwrap(), "a", ""));
    assert!(str_is(parse("a = \"\"\"\"\"\"").unwrap(), "a", ""));
    assert!(str_is(parse("a = \"\"\"\"\"\"\"").unwrap(), "a", "\""));
    assert!(str_is(parse("a = \"\"\"\"\"\"\"\"").unwrap(), "a", "\"\""));
    assert!(str_is(parse("a = \"\"\"x\"\"\"\"").unwrap(), "a", "x\""));
    assert!(str_is(
        parse("a = \"\"\"x\"\"\"\"\"").unwrap(),
        "a",
        "x\"\""
    ));
    assert!(str_is(
        parse("a = \"\"\"say \"\"hi\"\"\"\"\"").unwrap(),
        "a",
        "say \"\"hi\"\""
    ));
    assert!(str_is(
        parse("a = \"\"\" \"\"\\\" \"\"\"").unwrap(),
        "a",
        " \"\"\" "
    ));
    assert!(str_is(
        parse("a = \"\"\"\\\"\"\"\"\"\"").unwrap(),
        "a",
        "\"\"\""
    ));
    assert!(str_is(
        parse("a = \"\"\"\\\\\"\"\"\"").unwrap(),
        "a",
        "\\\""
    ));

    assert!(str_is(
        parse("a = '''\nraw \\n text'''").unwrap(),
        "a",
        "raw \\n text"
    ));
    assert!(str_is(parse("a = '''\r\nraw'''").unwrap(), "a", "raw"));
    assert!(str_is(parse("a = '''\n\nkeep'''").unwrap(), "a", "\nkeep"));
    assert!(str_is(parse("a = ''''''").unwrap(), "a", ""));
    assert!(str_is(parse("a = '''''''").unwrap(), "a", "'"));
    assert!(str_is(parse("a = ''''''''").unwrap(), "a", "''"));
    assert!(str_is(parse("a = '''x''''").unwrap(), "a", "x'"));
    assert!(str_is(parse("a = '''x'''''").unwrap(), "a", "x''"));

    assert!(all_rejected(&[
        "a = \"\"\"\"\"\"\"\"\"",
        "a = \"\"\"x\"\"\"\"\"\"",
        "a = \"\"\"a\"\"\"b\"\"\"",
        "a = \"\"\"a\"\"\"\"b\"\"\"",
        "a = '''''''''",
        "a = '''x''''''",
        "a = '''a'''b'''",
        "a = \"\"\"hi \\ # comment\nthere\"\"\"",
        "a = \"\"\"hi \\ x\nthere\"\"\"",
        "a = \"\"\"hi \\ \r there\"\"\"",
        "a = \"\"\"\rhi\"\"\"",
        "a = \"\"\"a\rb\"\"\"",
        "a = '''a\rb'''",
        "a = \"\"\"unterminated",
        "a = '''unterminated",
    ]));
}

#[test]
fn raw_control_characters_0x00_0x08_0x0b_0x1f_and_0x7f_are_rejected_in_all_strings_and_comments() {
    let mut bad_bytes = Vec::new();
    for b in 0..32 {
        if b != b'\t' && b != b'\n' {
            bad_bytes.push(b)
        }
    }
    bad_bytes.push(127);
    for b in bad_bytes {
        let mut s1 = String::from("a = \"");
        s1.push(char::from(b));
        s1.push('"');
        assert!(rejects(&s1));

        let mut s2 = String::from("a = \"\"\"");
        s2.push(char::from(b));
        s2.push_str("\"\"\"");
        assert!(rejects(&s2));

        let mut s3 = String::from("a = '");
        s3.push(char::from(b));
        s3.push('\'');
        assert!(rejects(&s3));

        let mut s4 = String::from("a = '''");
        s4.push(char::from(b));
        s4.push_str("'''");
        assert!(rejects(&s4));

        let mut c = String::from("# comment ");
        c.push(char::from(b));
        assert!(rejects(&c));
    }
    // Horizontal tab (0x09) is legal in all four string forms and in comments.
    assert!(all_accepted(&[
        "a = \"\t\"",
        "a = \"\"\"\t\"\"\"",
        "a = '\t'",
        "a = '''\t'''",
        "# tab\tcomment\na = 1",
    ]));
}

#[test]
fn bare_empty_quoted_unicode_quoted_and_dotted_keys_follow_toml_1_0() {
    let v = parse(
        "\"\" = 0\n\"a b\" = 1\n'c.d' = 2\nx . y . z = 3\n2024-01-01 = 4\n001 = 5\n- = 6\n_ = 7\n1.2 = 8\n\"café\" = 9\n'日本語' = 10\n\"ʎǝʞ\" = 11\n",
    ).unwrap();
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
            Some(y) => assert!(int_is(y, "z", 3)),
            None => panic!(),
        },
        None => panic!(),
    }
    match v.get("1") {
        Some(one) => assert!(int_is(one, "2", 8)),
        None => panic!(),
    }

    assert_eq!(encode_json(&parse("'' = 1").unwrap(), false), "{\"\":1}");
    assert_eq!(
        encode_json(&parse("\"\".\"\" = 1").unwrap(), false),
        "{\"\":{\"\":1}}"
    );
    assert_eq!(
        encode_json(&parse("[\"\"]\n\"\" = 1").unwrap(), false),
        "{\"\":{\"\":1}}"
    );
    assert_eq!(
        encode_json(&parse("[[\"\"]]\n\"\" = 1").unwrap(), false),
        "{\"\":[{\"\":1}]}"
    );

    assert!(all_rejected(&[
        " = 1",
        "= 1",
        "\"\" = 1\n'' = 2",
        "\"\\u0061\" = 1\na = 2",
        "café = 1",
        "a b = 1",
        "\"\"\"a\"\"\" = 1",
        "'''a''' = 1",
        "[\"\"\"a\"\"\"]",
        "['''a''']",
        ".a = 1",
        "a. = 1",
        "a..b = 1",
        "[]",
        "[[]]",
        "[.]",
        "[..]",
        "[.a]",
        "[a.]",
        "[a..b]",
        "[!]",
        "[key#group]",
        "[name=bad]",
        "[invalid key]",
        "[ [a]]",
        "[[a] ]",
        "[[a]",
        "[a]]",
        "[a] extra",
        "[a\n]",
        "[a\n.b]",
    ]));
}

#[test]
fn nested_dotted_keys_in_inline_tables_and_headers_cannot_bypass_the_64_level_cap() {
    let mut pair = String::from("a = {");
    pair.push_str(&"k.".repeat(31));
    pair.push_str("x = {");
    pair.push_str(&"m.".repeat(32));
    pair.push_str("y = 1}}");
    assert!(rejects(&pair));

    let mut pair_ok = String::from("a = {");
    pair_ok.push_str(&"k.".repeat(31));
    pair_ok.push_str("x = {");
    pair_ok.push_str(&"m.".repeat(31));
    pair_ok.push_str("y = 1}}");
    assert!(!rejects(&pair_ok));

    let mut stairs = String::from("a = ");
    for _ in 0..20 {
        stairs.push('{');
        stairs.push_str(&"k.".repeat(20));
        stairs.push_str("x = ");
    }
    stairs.push('1');
    stairs.push_str(&"}".repeat(20));
    assert!(rejects(&stairs));

    let mut hdr_ok = String::from("[");
    hdr_ok.push_str(&"h.".repeat(39));
    hdr_ok.push_str("h]\n");
    hdr_ok.push_str(&"k.".repeat(23));
    hdr_ok.push_str("z = 1");
    assert!(!rejects(&hdr_ok));

    let mut hdr_over = String::from("[");
    hdr_over.push_str(&"h.".repeat(39));
    hdr_over.push_str("h]\n");
    hdr_over.push_str(&"k.".repeat(25));
    hdr_over.push_str("z = 1");
    assert!(rejects(&hdr_over));

    let mut hdr_arr = String::from("[");
    hdr_arr.push_str(&"h.".repeat(39));
    hdr_arr.push_str("h]\n");
    hdr_arr.push_str(&"k.".repeat(24));
    hdr_arr.push_str("z = [1]");
    assert!(rejects(&hdr_arr));
}

#[test]
fn a_key_holding_a_nul_escape_is_distinct_from_a_nested_key() {
    let v = parse("[a.b]\nx = 1\n[\"a\\u0000b\"]\ny = 2\n").unwrap();
    match &v {
        Value::Table(entries) => assert_eq!(entries.len(), 2),
        _ => panic!(),
    }
    match v.get("a") {
        Some(a) => match a.get("b") {
            Some(b) => assert!(int_is(b, "x", 1)),
            None => panic!(),
        },
        None => panic!(),
    }
    match v.get("a\u{0}b") {
        Some(n) => assert!(int_is(n, "y", 2)),
        None => panic!(),
    }
}

#[test]
fn parse_bytes_rejects_malformed_utf_8_overlongs_surrogates_10ffff_truncated_with_byte_offset() {
    // 0xFF, lone continuation, overlong 2-byte NUL, overlong 3-byte NUL, UTF-8 surrogate D800,
    // UTF-8 surrogate DFFF, > U+10FFFF (F4 90 80 80), truncated 2/3/4-byte sequences.
    assert!(rejects([0xff]));
    assert!(rejects([0x80]));
    assert!(rejects([0xc0, 0x80]));
    assert!(rejects([0xe0, 0x80, 0x80]));
    assert!(rejects([0xed, 0xa0, 0x80]));
    assert!(rejects([0xed, 0xbf, 0xbf]));
    assert!(rejects([0xf4, 0x90, 0x80, 0x80]));
    assert!(rejects([0xc2]));
    assert!(rejects([0xe2, 0x82]));
    assert!(rejects([0xf0, 0x9f, 0x98]));
    // Invalid byte inside a comment reports exact byte offset 2.
    let bad_cmt = [35, 32, 0xff, 10];
    let got_off = error_of(bad_cmt).unwrap().offset;
    assert_eq!(got_off, 2);
    // Valid multi-byte UTF-8 (2-, 3-, and 4-byte sequences).
    let good = "a = \"é日😀\"\n".as_bytes();
    let parsed = parse(good).unwrap();
    assert!(str_is(&parsed, "a", "é日😀"));
}

#[test]
fn encode_json_into_appends_to_an_existing_bytes_buffer_and_preserves_document_order_and_del_0x7f()
{
    let v = parse("z = 1\na = \"\\u007f\"\nm = 3\n").unwrap();
    let mut buf = b"prefix:".to_vec();
    json::write(&mut buf, &v, false);
    let out = String::from_utf8(buf).unwrap();
    assert_eq!(out, "prefix:{\"z\":1,\"a\":\"\u{7f}\",\"m\":3}");
    assert!(is_json(&out[7..]));
}

/// A string or comment of `n` bytes with a control byte at `at`: a tab is the only control a
/// single-line string allows, a newline also ends a comment, and every other control byte (DEL
/// included) is refused wherever it sits, on either side of the 16- and 64-byte boundaries the
/// scanner steps over.
#[test]
fn control_bytes_in_strings_and_comments_are_refused_at_every_offset_and_boundary() {
    for n in 0..130 {
        for k in 0..33 {
            let b = if k < 32 { k as u8 } else { 127 };
            for at in 0..n {
                let mut body = String::new();
                for i in 0..n {
                    body.push(if i == at { b.into() } else { 'a' })
                }
                let inner = body;
                let is_tab = b == b'\t';
                assert!((!rejects(format!("k = \"{inner}\""))) == is_tab);
                assert!((!rejects(format!("k = '{inner}'"))) == is_tab);
                let last = at + 1 == n;
                let ends_line = (b == b'\n' || b == b'\r') && last;
                assert!((!rejects(format!("#{inner}\nk = 1"))) == (is_tab || ends_line));
            }
        }
    }
    assert!(!rejects("# a comment with a tab\tin it\nk = 1"));
    assert!(!rejects("# a comment with \u{00e9} utf-8\nk = 1"));
    assert!(rejects("# a comment with a \u{000b} vertical tab\nk = 1"));
}

#[test]
fn utf_8_simd_scan_stop_streams_non_ascii_0x80_including_c1_controls_and_rejects_del_after_utf_8() {
    let mut u = String::new();
    for _ in 0..40 {
        u.push_str("日本語café🚀")
    }
    let ok = format!("s = \"{u}\u{80}\u{9f}\u{feff}\"\nl = '{u}'\n# {u}\u{80}\u{9f}\n");
    let v = parse(&ok).unwrap();
    assert!(str_is(&v, "l", &u));
    // DEL (0x7F) right after multibyte UTF-8 across 16/64-byte SIMD boundaries must still fail.
    for pad in [0, 13, 16, 60, 64, 127] {
        let mut s = String::new();
        for _ in 0..pad {
            s.push('é')
        }
        assert!(rejects(format!("k = \"{s}\u{7f}\"")));
        assert!(rejects(format!("k = '{s}\u{7f}'")));
        assert!(rejects(format!("# {s}\u{7f}\nk = 1\n")));
    }
    // UTF-8 BOM at document start is rejected by TOML 1.0.
    let bom = [0xef, 0xbb, 0xbf, b'a', b' ', b'=', b' ', b'1', b'\n'];
    assert!(rejects(bom));
    // write_json_str fast SIMD pass-through preserves UTF-8 and raw DEL, escapes < 0x20 / quote / backslash.
    let j = encode_json(
        &parse(format!(
            "plain = \"{u}\"\ndel = \"a\\u007fb\"\nesc = \"x\\\"\\n\\u0008\\u000c\\u0000\"\n"
        ))
        .unwrap(),
        false,
    );
    assert!(j.contains(&format!("\"{u}\"")));
    assert!(j.contains("\"a\u{7f}b\""));
    assert!(j.contains("\\\""));
    assert!(j.contains("\\b\\f\\u0000"));
}

#[test]
fn errors_identify_decoded_key_conflicts_and_field_starts_in_original_coordinates() {
    let doc = "a = 1\r\n   \"\\u0061\" = [\r\n  1, 2\r\n]";
    let Some(e) = error_of(doc) else { panic!() };
    assert_eq!(e.line, 2);
    assert_eq!(e.col, 4);
    assert_eq!(e.offset, 10);
    let Some(u) = error_of("\"é🦊\" = ?") else {
        panic!()
    };
    assert_eq!(u.line, 1);
    assert_eq!(u.col, 8);
    assert_eq!(u.offset, 11);
    let Some(h) = error_of("[app.http]\n[app.http]") else {
        panic!()
    };
    assert_eq!(h.line, 2);
    assert_eq!(h.col, 6);
    let Some(i) = error_of("x={a.b=1, a.'b'=[\n2]}") else {
        panic!()
    };
    assert_eq!(i.line, 1);
    assert_eq!(i.col, 13);
    let Some(d) = error_of("x=2023-02-29") else {
        panic!()
    };
    assert_eq!(d.col, 11);
    let Some(m) = error_of("x=20:60:10") else {
        panic!()
    };
    assert_eq!(m.col, 6);
}

#[test]
fn select_moves_an_ordered_subtree_and_distinguishes_literal_numeric_keys_from_array_indices() {
    let s = "[[pkg]]\n'lib.name'.01=[1,2]\n[[pkg]]\n'lib.name'.01=[3,4]\n";
    let parts = segs(" pkg . 1 . \"lib\\u002ename\" . 01 ");
    let Some(list) = testing::select(parse(s).unwrap(), &parts) else {
        panic!()
    };
    assert_eq!(encode_json(&list, false), "[3,4]");
    let item = query(&parse(s).unwrap(), "pkg.0.'lib.name'.01.1").unwrap();
    assert_eq!(encode_json(&item, false), "2");
    assert_eq!(query(&parse(s).unwrap(), "pkg.01"), None);
    assert_eq!(query(&parse(s).unwrap(), "pkg.18446744073709551616"), None);
    let doc = parse("rate = 1.25\nat = 01:02:03.0000001").unwrap();
    assert_eq!(doc.get_float("rate"), Some(1.25));
    assert_eq!(doc.get_float("at"), None);
    assert_eq!(
        doc.get_time("at"),
        Some(("01:02:03.0000001", Kind::LocalTime))
    );
}

// The output is one buffer here, so there are no thresholds to stop at.
#[test]
fn json_cursor_fill_handles_long_escaped_strings_and_keys_without_partial_commits() {
    let a600 = "aaaaaaaaaa".repeat(60);
    let b600 = "bbbbbbbbbb".repeat(60);
    let long_nl = format!("{a600}\n");
    let long_ctl = format!("{b600}\u{1}\t\"\\\r\u{8}\u{c}");
    let want_nl = format!("\"{a600}\\n\"");
    let want_ctl = format!("\"{b600}\\u0001\\t\\\"\\\\\\r\\b\\f\"");
    let string = |s: &str| Value::Str(s.to_owned().into());

    let top_v = string(&long_nl);
    assert_eq!(encode_json(&top_v, false), want_nl);
    let top_tagged = format!("{{\"type\":\"string\",\"value\":{want_nl}}}");
    assert_eq!(encode_json(&top_v, true), top_tagged);

    let tbl_v = Value::Table(vec![
        (long_nl.clone().into(), string(&long_nl)),
        (long_ctl.clone().into(), string(&long_ctl)),
        (format!("{a600}\n_arr").into(), Value::Array(vec![])),
        (format!("{a600}\n_tbl").into(), Value::Table(vec![])),
    ]);
    let want_tbl = format!(
        "{{{want_nl}:{want_nl},{want_ctl}:{want_ctl},\"{a600}\\n_arr\":[],\"{a600}\\n_tbl\":{{}}}}"
    );
    assert_eq!(encode_json(&tbl_v, false), want_tbl);

    let arr_v = Value::Array(vec![string(&long_nl), string(&long_ctl)]);
    assert_eq!(
        encode_json(&arr_v, false),
        format!("[{want_nl},{want_ctl}]")
    );
}

#[test]
fn toml_1_1_e_and_xhh_escapes_encode_utf_8_scalars_in_1_1_and_fail_in_1_0() {
    let doc = "esc = \"\\e\"\nnul = \"\\x00\"\nascii = \"\\x1b\\x41\\x7f\"\nlatin = \"\\x80\\xf8\\xFF\"\nml = \"\"\"\\e\\x68\\x69\\xe6\"\"\"\n\"\\x6b\" = 7\n";
    let v = parse_with(doc, Spec::V1_1).unwrap();
    assert!(str_is(&v, "esc", "\u{1b}"));
    assert!(str_is(&v, "nul", "\u{0}"));
    assert!(str_is(&v, "ascii", "\u{1b}A\u{7f}"));
    assert!(str_is(&v, "latin", "\u{80}\u{f8}\u{ff}"));
    assert!(str_is(&v, "ml", "\u{1b}hi\u{e6}"));
    assert_eq!(v.get_int("k"), Some(7));
    // Verify 2-byte UTF-8 encoding for U+0080 (C2 80) and U+00FF (C3 BF).
    let latin_s = v.get_str("latin").unwrap().as_bytes();
    assert_eq!(latin_s.len(), 6);
    assert_eq!(latin_s[..2], [0xc2, 0x80]);
    assert_eq!(latin_s[4..], [0xc3, 0xbf]);

    assert!(all_rejected_v10(&[
        "a = \"\\e\"",
        "a = \"\\x41\"",
        "a = \"\"\"\\e\"\"\"",
        "a = \"\"\"\\x00\"\"\"",
        "\"\\x6b\" = 1",
    ]));
    // Short or non-hex \x escapes fail in both 1.0 and 1.1.
    assert!(all_rejected(&[
        "a = \"\\x\"",
        "a = \"\\x4\"",
        "a = \"\\x4g\"",
        "a = \"\\x+1\"",
        "a = \"\"\"\\x1\"\"\"",
    ]));
}

#[test]
fn nested_spilling_inline_tables_stay_strictly_linear_with_exact_parity() {
    let lit64 = wrap_inline_depth("1", 64, "'c'=1");
    assert_valid_inline_parity(&lit64, Spec::V1_1);
    assert_valid_inline_parity(&lit64, Spec::V1_0);

    let dot63 = wrap_inline_depth("1", 63, "c.d=1");
    assert_valid_inline_parity(&dot63, Spec::V1_1);
    let dot64 = wrap_inline_depth("1", 64, "c.d=1");
    assert_err_inline_parity(&dot64, Spec::V1_1, "a key nests deeper than 64 levels");

    let tail16 = "k1=1,k2=2,k3=3,k4=4,k5=5,k6=6,k7=7,k8=8,k9=9,k10=10,k11=11,k12=12,k13=13,k14=14,k15=15,k16=16";
    let wide64 = wrap_inline_depth("1", 64, tail16);
    assert_valid_inline_parity(&wide64, Spec::V1_1);

    let br2_12 = build_branch_inline(12, 2);
    assert_valid_inline_parity(&br2_12, Spec::V1_1);
    let br4_6 = build_branch_inline(6, 4);
    assert_valid_inline_parity(&br4_6, Spec::V1_1);

    // Prefix-spill edge cases: count 0, empty quoted key, escaped key, interleaved dotted keys.
    assert_valid_inline_parity("a = {'b'=1}\n", Spec::V1_1);
    assert_valid_inline_parity("a = {\"\"=1,'b'=2}\n", Spec::V1_1);
    assert_valid_inline_parity("a = {b=1,\"\\u0063\"=2,d.e=3,x=4,d.f=5}\n", Spec::V1_1);

    // Array of 100 nested spilling inline tables followed by a spilling or invalid element.
    let item = "{b={b={b=1,'c'=1},'c'=1},'c'=1}";
    let mut arr_ok = String::new();
    arr_ok.push_str("a = [");
    for _ in 0..100 {
        arr_ok.push_str(item);
        arr_ok.push(',');
    }
    arr_ok.push_str("{'z'=1}]\n");
    assert_valid_inline_parity(&arr_ok, Spec::V1_1);

    let mut arr_bad = String::new();
    arr_bad.push_str("a = [");
    for _ in 0..100 {
        arr_bad.push_str(item);
        arr_bad.push(',');
    }
    arr_bad.push_str("[1 2]]\n");
    assert_err_inline_parity(&arr_bad, Spec::V1_1, "expected ',' or ']' in an array");

    // Exact error parity inside depth-64 spilling inline tables.
    let dup64 = wrap_inline_depth("{b=1,'b'=2}", 63, "'c'=1");
    assert_err_inline_parity(&dup64, Spec::V1_1, "duplicate key");
    let dup_wide64 = wrap_inline_depth(
        "{b=1,k1=1,k2=2,k3=3,k4=4,k5=5,k6=6,k7=7,k8=8,k9=9,k10=10,k11=11,k12=12,k13=13,k14=14,k15=15,b=2}",
        63,
        "'c'=1",
    );
    assert_err_inline_parity(&dup_wide64, Spec::V1_1, "duplicate key");
    let dot_scalar63 = wrap_inline_depth("{b=1,b.d=2}", 62, "'c'=1");
    assert_err_inline_parity(
        &dot_scalar63,
        Spec::V1_1,
        "cannot open a table under a plain value",
    );
    let dot_comp63 = wrap_inline_depth("{b=[1],b.d=2}", 62, "'c'=1");
    assert_err_inline_parity(
        &dot_comp63,
        Spec::V1_1,
        "cannot extend an inline table or array",
    );
    let syn64 = wrap_inline_depth("{b=1,'c'=}", 63, "'c'=1");
    assert_err_inline_parity(&syn64, Spec::V1_1, "expected a value");

    // TOML 1.0 vs 1.1: trailing comma and newlines inside nested spilling inline tables.
    let v11_comma = wrap_inline_depth("1", 64, "'c'=1,");
    assert_valid_inline_parity(&v11_comma, Spec::V1_1);
    assert_err_inline_parity(
        &v11_comma,
        Spec::V1_0,
        "an inline table cannot have a trailing comma",
    );

    let v11_nl = "a = {\n  b = {\n    b = 1,\n    'c' = 2,\n  },\n  d.e = 3,\n}\n";
    assert_valid_inline_parity(v11_nl, Spec::V1_1);
    assert_err_inline_parity(
        v11_nl,
        Spec::V1_0,
        "invalid character at the start of a key",
    );
}

#[test]
fn recycling_arrays_of_tables_and_repeated_decoded_headers_stay_bounded() {
    let tail_segs = [seek("p"), Seek::Last];

    let mut rep_dec = String::new();
    for _ in 0..500 {
        rep_dec.push_str("[[p]]\n\"\\u0078\" = [1, 2, 3]\n")
    }
    rep_dec.push_str("[[p]]\n");
    let rep_dec_s = rep_dec;
    let d_tail = raw_doc(&rep_dec_s, Focus::Seek(0), Focus::Keep, &tail_segs, false);
    assert!(d_tail.values.len() <= 2);
    assert!(d_tail.decoded.len() <= 2);
    assert!(d_tail.nodes.len() <= 3);
    assert_eq!(d_tail.arrays.len(), 1);
    assert_eq!(d_tail.field_pool.len(), 0);
    let d_skip = raw_doc(&rep_dec_s, Focus::Skip, Focus::Keep, &[], false);
    assert_eq!(d_skip.values.len(), 0);
    assert!(d_skip.decoded.len() <= 2);
    assert_eq!(d_skip.field_pool.len(), 0);
    let d_json = raw_doc(&rep_dec_s, Focus::Json, Focus::Json, &[], false);
    assert_eq!(d_json.values.len(), 0);
    assert!(d_json.decoded.len() <= 2);
    // ROOT's "p" is never pooled; every recycled item's field tail-reclaims and the last item is empty.
    assert_eq!(d_json.field_pool.len(), 0);
    let got_tail = select_segments(&rep_dec_s, &[key("p"), Seg::Index(-1)]);
    assert!(matches!(got_tail, Some(v) if encode_json(&v, false) == "{}"));

    let mut rep_hdr = String::new();
    for _ in 0..500 {
        rep_hdr.push_str("[[\"\\u0070\"]]\n")
    }
    let rep_hdr_s = rep_hdr;
    let d_hdr_skip = raw_doc(&rep_hdr_s, Focus::Skip, Focus::Keep, &[], false);
    assert!(d_hdr_skip.decoded.len() <= 2);
    assert!(d_hdr_skip.nodes.len() <= 3);
    assert_eq!(d_hdr_skip.arrays.len(), 1);
    assert_eq!(d_hdr_skip.field_pool.len(), 0);
    let d_hdr_keep = raw_doc(&rep_hdr_s, Focus::Keep, Focus::Keep, &[], false);
    assert!(d_hdr_keep.decoded.len() <= 2);
    assert_eq!(d_hdr_keep.field_pool.len(), 0);

    // Repeated decoded parent header and dotted key segments also reuse lookup slots.
    let mut rep_dot = String::new();
    for i in 0..200 {
        rep_dot.push_str(&format!("[[\"\\u0070\"]]\n[\"\\u0070\".\"\\u0073\"]\n\"\\u0061\".k{i} = {i}\n\"\\u0061\".m{i} = {i}\n"));
    }
    let rep_dot_s = rep_dot;
    let d_dot = raw_doc(&rep_dot_s, Focus::Seek(0), Focus::Keep, &tail_segs, false);
    assert!(d_dot.decoded.len() <= 5);
    assert!(d_dot.values.len() <= 2);
    assert_eq!(d_dot.field_pool.len(), 0);

    let mut rep_sub = String::new();
    for _ in 0..200 {
        rep_sub.push_str("[[p]]\n[p.sub]\nx = [1, 2, 3]\n")
    }
    let rep_sub_s = rep_sub;
    let d_sub = raw_doc(&rep_sub_s, Focus::Seek(0), Focus::Keep, &tail_segs, false);
    assert!(d_sub.values.len() <= 2);
    assert!(d_sub.nodes.len() <= 4);
    assert_eq!(d_sub.arrays.len(), 1);
    assert_eq!(d_sub.field_pool.len(), 0);

    // Skip/Keep never populate Doc.field_pool for recycled AoT subtables; JSON reuses it for live open fields.
    let mut rep_sub_s1 = String::new();
    for _ in 0..200 {
        rep_sub_s1.push_str("[[p]]\n[p.sub]\na=1\n")
    }
    let d_sub_skip = raw_doc(&rep_sub_s1, Focus::Skip, Focus::Keep, &[], false);
    assert!(d_sub_skip.nodes.len() <= 4);
    assert_eq!(d_sub_skip.field_pool.len(), 0);
    let d_sub_json = raw_doc(&rep_sub_s1, Focus::Json, Focus::Json, &[], false);
    // Live parent "sub" + child "a" fields for 200 blocks stay pooled (199 flushed + 200 open = 399).
    assert!(d_sub_json.field_pool.len() <= 400);

    let mut rep_ws = String::new();
    for _ in 0..200 {
        rep_ws.push_str("[[p]]\na=1\n[[ p ]]\na=2\n")
    }
    let d_ws_json = raw_doc(&rep_ws, Focus::Json, Focus::Json, &[], false);
    assert!(d_ws_json.nodes.len() <= 3);
    // Every packed transition tail-reclaims and the trailing a=2 is never flushed at EOF.
    assert_eq!(d_ws_json.field_pool.len(), 0);
    let d_ws_skip = raw_doc(&rep_ws, Focus::Skip, Focus::Keep, &[], false);
    assert_eq!(d_ws_skip.field_pool.len(), 0);

    // Tail selection into a nested table cleared by a later empty element returns None.
    let mut rep_sub_tail = String::new();
    rep_sub_tail.push_str(&rep_sub_s);
    rep_sub_tail.push_str("[[p]]\n");
    assert_eq!(
        select_segments(&rep_sub_tail, &[key("p"), Seg::Index(-1), key("sub")]),
        None
    );

    // Interleaved [other] tables with decoded keys and values survive [[p]] recycling intact.
    let mixed = "[[p]]\n\"\\u0078\" = [1, 2]\n[other]\n\"\\u0079\" = [9]\n[[p]]\n\"\\u0078\" = [3, 4]\n[other.sub]\n\"\\u007a\" = [8]\n[[p]]\n\"\\u0077\" = [5]\n";
    let got_other = select_segments(mixed, &[key("other")]);
    assert!(
        matches!(got_other, Some(v) if encode_json(&v, false) == "{\"y\":[9],\"sub\":{\"z\":[8]}}")
    );
    let got_last = select_segments(mixed, &[key("p"), Seg::Index(-1)]);
    assert!(matches!(got_last, Some(v) if encode_json(&v, false) == "{\"w\":[5]}"));
    assert_eq!(json_of(mixed), encode_json(&parse(mixed).unwrap(), false));

    // Packed JSON retains decoded keys already serialized into body across recycled items.
    let packed = "[[p]]\n\"\\u0078\" = 1\n[other]\n\"\\u0079\" = 2\n[[p]]\n\"\\u007a\" = 3\n";
    assert_eq!(json_of(packed), encode_json(&parse(packed).unwrap(), false));
}

#[test]
fn flat_leaf_duplicate_key_checks_match_at_cache_bounds_and_across_repeated_array_modes() {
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
        &paths,
        &parts,
    );
    assert_reject_parity(
        "[other]\nk = 1\n[[items]]\nname = \"a\"\n[[items]]\nname = \"b\"\nname = \"c\"\n",
        &paths,
        &parts,
    );
    let mut base = String::from("[[items]]\nname = \"first\"\n[[items]]\n");
    for idx in 0..14 {
        base.push_str(&format!("k{idx} = \"v\"\n"))
    }
    assert_reject_parity(&format!("{base}k0 = \"dup\"\n"), &paths, &parts);
    assert_reject_parity(&format!("{base}k13 = \"dup\"\n"), &paths, &parts);
    base.push_str("k14 = \"v\"\n");
    assert_reject_parity(&format!("{base}k0 = \"dup\"\n"), &paths, &parts);
    assert_reject_parity(&format!("{base}k14 = \"dup\"\n"), &paths, &parts);
    assert_reject_parity(&format!("{base}k14 = [\"dup\"]\n"), &paths, &parts);
}

#[test]
fn format_toml_string_21_byte_sso_fast_path_preserves_toml_escapes_and_moves_buffer_above_21_bytes()
{
    assert_eq!(quoted(""), "\"\"");
    let s21 = "abcdefghijklmnopqrstu";
    let s22 = "abcdefghijklmnopqrstuv";
    assert_eq!(quoted(s21), "\"abcdefghijklmnopqrstu\"");
    assert_eq!(quoted(s22), "\"abcdefghijklmnopqrstuv\"");
    // TOML-specific escapes (distinct from std.text.fmt_quoted's \0 / \xHH) must stay on write_toml_basic_str.
    assert_eq!(
        quoted("\x08\x0c\x01\x7f\0"),
        "\"\\b\\f\\u0001\\u007F\\u0000\""
    );
    assert_eq!(
        quoted("hi\"there\\end\n\r\t"),
        "\"hi\\\"there\\\\end\\n\\r\\t\""
    );
    assert_eq!(quoted("café"), "\"café\"");
    assert_eq!(
        quoted("café_0123456789_0123456789"),
        "\"café_0123456789_0123456789\""
    );
    // Verify owned copies survive an intervening escaped heap format (kept free of std.perf.heap_allocs so the test stays TestTier.Pure).
    let s64 = "0123456789012345678901234567890123456789012345678901234567890123";
    let r1 = quoted(s21);
    let r2 = quoted(s64);
    let _clobber = quoted("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz\n");
    assert_eq!(r1, "\"abcdefghijklmnopqrstu\"");
    assert_eq!(
        r2,
        "\"0123456789012345678901234567890123456789012345678901234567890123\""
    );
}

#[test]
fn wave2_scan_plain_array_tree_boundaries_order_and_error_offsets() {
    for sz in [0, 1, 31, 32, 33, 64, 65] {
        let mut a = String::from("xs = [");
        let mut want_s = String::from("{\"xs\":[");
        for i in 0..sz {
            if i > 0 {
                a.push_str(", ");
                want_s.push(',')
            }
            a.push_str(&format!("\"v{i}\""));
            want_s.push_str(&format!("\"v{i}\""));
        }
        a.push_str("]\n");
        want_s.push_str("]}");
        assert_eq!(encode_json(&parse(&a).unwrap(), false), want_s);
        if sz > 0 {
            let mut at = String::from("xs = [");
            let mut want_i = String::from("{\"xs\":[");
            for i in 0..sz {
                if i > 0 {
                    want_i.push(',')
                }
                at.push_str(&format!("{i},\n"));
                want_i.push_str(&format!("{i}"));
            }
            at.push_str("]\n");
            want_i.push_str("]}");
            assert_eq!(encode_json(&parse(&at).unwrap(), false), want_i);
        }
    }
    let mix = "m = [0.5, -0.0, 1_024, 0xff, true, false, 'lit']\nc = [1, # mid\n 2, [3, 4]]\n";
    let mv = parse(mix).unwrap();
    assert!(len_is(&mv, "m", 7));
    assert!(len_is(&mv, "c", 3));
    let Some(ma) = mv.get_array("m") else {
        panic!()
    };
    let Value::Float(m0) = &ma[0] else { panic!() };
    assert_eq!(*m0, 0.5);
    let Value::Float(m_nz) = &ma[1] else { panic!() };
    assert_eq!(m_nz.to_bits(), 0x8000_0000_0000_0000);
    let Value::Int(m2) = &ma[2] else { panic!() };
    let Value::Int(m3) = &ma[3] else { panic!() };
    let Value::Bool(m4) = &ma[4] else { panic!() };
    let Value::Bool(m5) = &ma[5] else { panic!() };
    let Value::Str(m6) = &ma[6] else { panic!() };
    assert_eq!((*m2, *m3), (1024, 255));
    assert!(*m4 && !*m5);
    assert_eq!(m6, "lit");
    let Some(cv) = mv.get("c") else { panic!() };
    assert_eq!(encode_json(cv, false), "[1,2,[3,4]]");

    let mut nest33 = String::from("n = [");
    let mut want_n = String::from("{\"n\":[");
    for i in 0..32 {
        nest33.push_str(&format!("{i}, "));
        want_n.push_str(&format!("{i},"))
    }
    nest33.push_str("[99]]\n");
    want_n.push_str("[99]]}");
    assert_eq!(encode_json(&parse(&nest33).unwrap(), false), want_n);

    let mut bad33 = String::from("n = [");
    for i in 0..32 {
        bad33.push_str(&format!("{i}, "))
    }
    let bad33_off = bad33.len();
    bad33.push_str("bad]\n");
    let Some(e33) = error_of(&bad33) else {
        panic!()
    };
    assert_eq!(e33.offset, bad33_off);
    let Some(e0) = error_of("n = [bad]\n") else {
        panic!()
    };
    assert_eq!(e0.offset, 5);
    let Some(e2) = error_of("n = [1, 2, bad]\n") else {
        panic!()
    };
    assert_eq!(e2.offset, 11);
    let Some(esep) = error_of("n = [1 2]\n") else {
        panic!()
    };
    assert_eq!(esep.offset, 7);
    let Some(eeof) = error_of("n = [1, 2\n") else {
        panic!()
    };
    assert_eq!(eeof.offset, 10);
}

#[test]
fn wave2_scan_keep_scalar_at_clinger_floats_radix_ints_and_rejects() {
    // Verify fast-path vs fallback split directly around Clinger's exp in [-22, 22] and <= 15 digits.
    // Note: flen = 1 folds into exp = -flen + ev, so 1.0e-21 -> exp=-22 (fast) and 1.0e23 -> exp=22 (fast).
    let scan = |s: &str| {
        let mut at = 0;
        let hit = kept_scalar(s.as_bytes(), &mut at, Key::safe(0, 0)).is_some();
        (hit, at)
    };
    for hit in [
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
    ] {
        assert_eq!(scan(hit), (true, hit.len()));
    }
    for miss in [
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
    ] {
        assert_eq!(scan(miss), (false, 0));
    }

    let sc = "z = 0.0\nnz = -0.0\nnze = -0.0e-21\nnzs = -0.0e-22\nh = 0.5\nnh = -0.25\ne1 = 1.5e2\ne2 = 1.5E-2\ne0 = 1.0e000\nen0 = 1.0e-0\nexp_m22_fast = 1.0e-21\nexp_m23_slow = 1.0e-22\nexp_p22_fast = 1.0e23\nexp_p23_slow = 1.0e24\nint_m22 = 1e-22\nint_p22 = 1e22\nd15_fast = 1.00000000000001\nd15_max = 9.99999999999999e+36\nd15_max_slow = 9.99999999999999e+37\nd16_slow = 1.000000000000001\nd17_slow = 0.0000000000000001\nfb4 = 1.0_0\nfb5 = 1.0e1_0\ninfv = 1.0e1000\nu1 = 1_024\nu2 = -1_024_567\nh0 = 0x0\nh1 = 0x1a_2B\nhm = 0x7fff_ffff_ffff_ffff\no1 = 0o755\nb1 = 0b1010_0101\n";
    let sv = parse(sc).unwrap();
    let Some(fz) = sv.get_float("z") else {
        panic!()
    };
    assert_eq!(fz.to_bits(), 0);
    for nk in ["nz", "nze", "nzs"] {
        let Some(fnz) = sv.get_float(nk) else {
            panic!()
        };
        assert_eq!(fnz.to_bits(), 0x8000_0000_0000_0000);
    }
    assert_eq!(sv.get_float("h"), Some(0.5));
    assert_eq!(sv.get_float("nh"), Some(-0.25));
    assert_eq!(sv.get_float("e1"), Some(150.0));
    assert_eq!(sv.get_float("e2"), Some(0.015));
    assert_eq!(sv.get_float("e0"), Some(1.0));
    assert_eq!(sv.get_float("en0"), Some(1.0));
    assert_eq!(sv.get_float("exp_m22_fast"), Some(1.0e-21));
    assert_eq!(sv.get_float("exp_m23_slow"), Some(1.0e-22));
    assert_eq!(sv.get_float("exp_p22_fast"), Some(1.0e23));
    assert_eq!(sv.get_float("exp_p23_slow"), Some(1.0e24));
    assert_eq!(sv.get_float("int_m22"), Some(1e-22));
    assert_eq!(sv.get_float("int_p22"), Some(1e22));
    assert_eq!(sv.get_float("d15_fast"), Some(1.00000000000001));
    assert_eq!(sv.get_float("d16_slow"), Some(1.000000000000001));
    assert_eq!(sv.get_float("d15_max"), Some(9.99999999999999e+36));
    assert_eq!(sv.get_float("d15_max_slow"), Some(9.99999999999999e+37));
    assert_eq!(sv.get_float("d17_slow"), Some(1e-16));
    assert_eq!(sv.get_float("fb4"), Some(1.0));
    assert_eq!(sv.get_float("fb5"), Some(1e10));
    let Some(infv) = sv.get_float("infv") else {
        panic!()
    };
    assert!(infv > 1e308);
    assert_eq!(sv.get_int("u1"), Some(1024));
    assert_eq!(sv.get_int("u2"), Some(-1024567));
    assert_eq!(sv.get_int("h0"), Some(0));
    assert_eq!(sv.get_int("h1"), Some(0x1a2b));
    assert_eq!(sv.get_int("hm"), Some(i64::MAX));
    assert_eq!(sv.get_int("o1"), Some(493));
    assert_eq!(sv.get_int("b1"), Some(165));
    for bad in [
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
    ] {
        assert!(rejects(format!("x = {bad}\n")));
        assert!(check(format!("x = {bad}\n")).is_err());
    }
    assert_eq!(
        set_value("x = 0\n", "x", "0x1a_2b").unwrap(),
        "x = 0x1a_2b\n"
    );
    assert_eq!(set_value("x = 0\n", "x", "-0.0").unwrap(), "x = -0.0\n");
}

#[test]
fn wave2_header_prefix_cache_placement_and_release_invalidation() {
    let hdoc = "d.x = 1\n[d.b]\ny = 2\n[d.c]\nz = 3\n[a.b]\nv = 1\n[a.c]\nv = 2\n[a.c.d]\nv = 3\n[a.c .e]\nv = 4\n[a.c. f]\nv = 5\n[ab]\nx = 1\n[abc.d]\ny = 2\n[ab.c]\nz = 3\n[top]\n[[top.a]]\n[top.a.b]\nv = 10\n[[top.a]]\n[top.a.b]\nv = 20\n[top.other]\nv = 30\n";
    let want = "{\"d\":{\"x\":1,\"b\":{\"y\":2},\"c\":{\"z\":3}},\"a\":{\"b\":{\"v\":1},\"c\":{\"v\":2,\"d\":{\"v\":3},\"e\":{\"v\":4},\"f\":{\"v\":5}}},\"ab\":{\"x\":1,\"c\":{\"z\":3}},\"abc\":{\"d\":{\"y\":2}},\"top\":{\"a\":[{\"b\":{\"v\":10}},{\"b\":{\"v\":20}}],\"other\":{\"v\":30}}}";
    assert_eq!(encode_json(&parse(hdoc).unwrap(), false), want);
    assert_eq!(json_of(hdoc), want);

    assert_eq!(
        json_of("[[a]]\n[a.b]\nx = 1\n[[a]]\n[a.b]\nx = 2\n"),
        "{\"a\":[{\"b\":{\"x\":1}},{\"b\":{\"x\":2}}]}"
    );

    // AoT ancestor is excluded from both header-cache slots.
    let d_aot = raw_doc(
        "[[top.a]]\n[top.a.b]\nv = 10\n",
        Focus::Keep,
        Focus::Keep,
        &[],
        false,
    );
    assert_eq!(d_aot.header.len, 0);
    assert_eq!(d_aot.header_parent.len, 0);

    // Select-release invalidation: [p.a] populates both hdr_len and hdr_plen; recycling [[arr]] clears both.
    let tail_segs = [seek("arr"), Seek::Last];
    let before_rel = "[p.a]\nx = 1\n[[arr]]\n[arr.s]\ny = 1\n";
    let d_before = raw_doc(before_rel, Focus::Seek(0), Focus::Keep, &tail_segs, false);
    assert_eq!(d_before.header.len, 3);
    assert_eq!(d_before.header_parent.len, 1);
    let after_rel = "[p.a]\nx = 1\n[[arr]]\n[arr.s]\ny = 1\n[[arr]]\n";
    let d_after = raw_doc(after_rel, Focus::Seek(0), Focus::Keep, &tail_segs, false);
    assert_eq!(d_after.header.len, 0);
    assert_eq!(d_after.header_parent.len, 0);
    let d_after_skip = raw_doc(after_rel, Focus::Skip, Focus::Keep, &[], false);
    assert_eq!(d_after_skip.header.len, 0);
    assert_eq!(d_after_skip.header_parent.len, 0);

    let hsegs = segs("top.a[1].b.v");
    let Some(Value::Int(hsel)) = select_segments(hdoc, &hsegs) else {
        panic!()
    };
    assert_eq!(hsel, 20);
}

#[test]
fn wave2_scan_fast_targets_bitmask_direct_and_64_vs_65_fallback() {
    for n in [64, 65] {
        let mut bsrc = String::from("arr = [\n  \"[sec]\",\n  \"k0 = 999\"\n]\n# [sec]\n[sec]\n");
        let mut bops = vec![];
        let mut targets = vec![];
        for i in 0..n {
            bsrc.push_str(&format!("k{i} = {i}\n"));
            let path = format!("sec.k{i}");
            targets.push(Target::new(&segs(&path)).unwrap());
            bops.push(set_op(&path, &(i + 100).to_string()));
        }
        bsrc.push_str("# eof");
        let bs = &*bsrc;
        let hit = target::find(bs.as_bytes(), &mut targets, false);
        let fast_res = target::replace_all(bs, &bops, Spec::V1_1).unwrap();
        if n == 64 {
            assert!(hit);
            for i in [0, 1, 31, 32, 33, 62, 63] {
                assert!(bs[targets[i].found.clone()] == *&format!("{i}"));
            }
            let Some(fast_bytes) = fast_res else { panic!() };
            let bout = edit_text(&bsrc, &bops).unwrap();
            assert_eq!(fast_bytes, bout);
            let bp = parse(&bout).unwrap();
            let Some(st) = bp.get_table("sec") else {
                panic!()
            };
            for i in 0..64 {
                assert_eq!(st.get_int(&format!("k{i}")), Some(i + 100));
            }
        } else {
            assert!(!hit);
            assert_eq!(fast_res, None);
            let bout = edit_text(&bsrc, &bops).unwrap();
            let bp = parse(&bout).unwrap();
            let Some(st) = bp.get_table("sec") else {
                panic!()
            };
            for i in [0, 31, 32, 63, 64] {
                assert_eq!(st.get_int(&format!("k{i}")), Some(i + 100));
            }
        }
    }

    // Empty targets, duplicate target in batch (fallback) vs scan_fast_targets (both bits filled), AoT, dotted, and quoted skips.
    let mut empty_t = [];
    assert!(!target::find(b"[sec]\nk = 1\n", &mut empty_t, false));
    let dup_ops = [set_op("sec.k", "1"), set_op("sec.k", "2")];
    assert_eq!(
        target::replace_all("[sec]\nk = 0\n", &dup_ops, Spec::V1_1).unwrap(),
        None
    );
    assert_eq!(
        edit_text("[sec]\nk = 0\n", &dup_ops).unwrap(),
        "[sec]\nk = 2\n"
    );

    let csrc = "rk = 1 # root\nq = \"a \\\"[pkg]\\\" b\"\nml = \"\"\"\n[[pkg]]\nv = \"fake\"\n\"\"\"\nlit = '''\n[a.b]\nx = 0\n'''\n[a.b]\nx = 42\n[[pkg]]\nv = \"zero\"\n[[pkg]]\nv = \"one\"\n[pkg.sub]\nw = 9\n";
    let cs = csrc;
    let mut mt = vec![];
    for p in ["rk", "a.b.x", "pkg[1].v", "pkg[0].v", "rk"] {
        let path = segs(p);
        let t = Target::new(&path).unwrap();
        mt.push(t);
    }
    assert!(target::find(cs.as_bytes(), &mut mt, false));
    assert!(cs[mt[0].found.clone()] == *"1");
    assert!(cs[mt[1].found.clone()] == *"42");
    assert!(cs[mt[2].found.clone()] == *"\"one\"");
    assert!(cs[mt[3].found.clone()] == *"\"zero\"");
    assert_eq!(mt[4].found, mt[0].found);

    // AoT ancestor triggers dot_mask bailout for dotted section target pkg.sub.w.
    let dot_aot_t = Target::new(&segs("pkg.sub.w")).unwrap();
    let mut dot_aot = [dot_aot_t];
    assert!(!target::find(cs.as_bytes(), &mut dot_aot, false));

    // Missing key returns false; want_line returns full line span including newline.
    let miss_t = Target::new(&segs("pkg[2].v")).unwrap();
    let mut miss_v = [miss_t];
    assert!(!target::find(cs.as_bytes(), &mut miss_v, false));
    let line_t = Target::new(&segs("a.b.x")).unwrap();
    let mut line_v = [line_t];
    assert!(target::find(cs.as_bytes(), &mut line_v, true));
    assert!(cs[line_v[0].found.clone()] == *"x = 42\n");
}

#[test]
fn json_doc_fallback_keeps_packed_aot_promotion_and_interleaved_flat_arrays_linear() {
    let block = "[[p]]\n[[p.a]]\nx=1\n[[p.b]]\ny=1\n[[p.a]]\nx=2\n";
    let block_json = "{\"a\":[{\"x\":1},{\"x\":2}],\"b\":[{\"y\":1}]}";
    for ki in 0..2 {
        let k = if ki == 0 { 300 } else { 600 };
        let mut src_b = String::new();
        let mut want = String::from("{\"p\":[");
        for i in 0..k {
            src_b.push_str(block);
            if i > 0 {
                want.push(',')
            }
            want.push_str(block_json);
        }
        want.push_str("]}");
        let src = src_b;
        assert!(src.len() > 4096);
        assert_eq!(json_of(&src), want);
        assert_eq!(
            tagged_json_of(&src),
            encode_json(&parse(&src).unwrap(), true)
        );
        let d = raw_doc(&src, Focus::Json, Focus::Json, &[], false);
        assert!(doc_body_capacity(&d) <= 12 * src.len() + 65536);
        let dt = raw_doc(&src, Focus::Json, Focus::Json, &[], true);
        assert!(doc_body_capacity(&dt) <= 24 * src.len() + 65536);
    }
    for ki in 0..2 {
        let k = if ki == 0 { 300 } else { 600 };
        let mut src_b = String::new();
        let mut want = String::from("{\"p\":{\"k\":1}");
        src_b.push_str("[p]\nk=1\n");
        for i in 0..k {
            src_b.push_str(&format!("[[a{i}]]\nx=1\n"));
            want.push_str(&format!(",\"a{i}\":[{{\"x\":1}},{{\"x\":2}}]"));
        }
        for i in 0..k {
            src_b.push_str(&format!("[[a{i}]]\nx=2\n"));
        }
        want.push('}');
        let src = src_b;
        assert!(src.len() > 4096);
        assert_eq!(json_of(&src), want);
        assert_eq!(
            tagged_json_of(&src),
            encode_json(&parse(&src).unwrap(), true)
        );
        let d = raw_doc(&src, Focus::Json, Focus::Json, &[], false);
        assert!(doc_body_capacity(&d) <= 12 * src.len() + 65536);
        let dt = raw_doc(&src, Focus::Json, Focus::Json, &[], true);
        assert!(doc_body_capacity(&dt) <= 24 * src.len() + 65536);
    }
}

#[test]
fn json_doc_fallback_streams_clean_cargo_lock_with_leading_version_without_root_pre_reserve() {
    let mut src = String::from("version = 3\n\n");
    let mut want = String::from("{\"version\":3,\"package\":[");
    for i in 0..1500 {
        src.push_str(&format!(
            "[[package]]\nname = \"pkg-{i}\"\nversion = \"1.0.{i}\"\n"
        ));
        if i > 0 {
            want.push(',')
        }
        want.push_str(&format!("{{\"name\":\"pkg-{i}\",\"version\":\"1.0.{i}\"}}"));
    }
    want.push_str("]}");
    assert!(src.len() > 65536);
    assert_eq!(json_of(&src), want);
    assert_eq!(
        tagged_json_of(&src),
        encode_json(&parse(&src).unwrap(), true)
    );
    let d = raw_doc(&src, Focus::Json, Focus::Json, &[], false);
    assert!(d.body_pool.capacity() <= 1024);
    assert!(d.body_pool.len() <= 1024);
    assert_eq!(d.field_pool.len(), 0);
    assert!(!d.pool_reserved);
    let dt = raw_doc(&src, Focus::Json, Focus::Json, &[], true);
    assert!(dt.body_pool.capacity() <= 1024);
    assert_eq!(dt.field_pool.len(), 0);
    assert!(!dt.pool_reserved);
}

#[test]
fn json_doc_fallback_leaves_body_and_field_pools_unused_for_skip_and_last_item_seek() {
    let mut skip_b = String::new();
    for _ in 0..200 {
        skip_b.push_str("[[p]]\n[p.a]\nx=1\n[p.b]\ny=2\n");
    }
    skip_b.push_str("[[p]]\n");
    let skip_s = skip_b;
    let d_skip = raw_doc(&skip_s, Focus::Skip, Focus::Keep, &[], false);
    assert_eq!(d_skip.body_pool.capacity(), 0);
    assert_eq!(d_skip.field_pool.len(), 0);
    assert!(!d_skip.pool_reserved);

    let mut seek_b = String::new();
    for i in 0..200 {
        seek_b.push_str(&format!("[[p]]\n[p.a]\nx={i}\n[p.b]\ny={i}\n"));
    }
    let seek_s = seek_b;
    let path = segs("p[-1]");
    let sb = select_json(&seek_s, &path, Spec::V1_1).unwrap().unwrap();
    assert_eq!(sb, "{\"a\":{\"x\":199},\"b\":{\"y\":199}}");
    let seek_segs = [seek("p"), Seek::Last];
    let d_seek = raw_doc(&seek_s, Focus::Seek(0), Focus::Json, &seek_segs, false);
    assert_eq!(d_seek.body_pool.len(), 0);
    assert_eq!(d_seek.body_pool.capacity(), 0);
    assert_eq!(d_seek.field_pool.len(), 0);
    assert!(!d_seek.pool_reserved);
    assert!(d_seek.nodes.len() <= 5);
}

#[test]
fn json_doc_fallback_promotes_the_interleaved_parent_node_once_with_linear_capacity() {
    let mut src = String::new();
    for i in 0..101 {
        src.push_str(&format!("[a.s{i}]\n"));
        src.push_str(&format!("v = {i}\n"));
    }
    let d = raw_doc(&src, Focus::Json, Focus::Json, &[], false);
    let Child::Table(a_raw) = testing::open_child(&d, ROOT, 0) else {
        panic!()
    };
    assert!(!d.nodes[a_raw].body.is_empty());
    assert_eq!(d.nodes[a_raw].body_len, 0);
    let own = |n: &&Node| !n.body.is_empty() && n.body_len == 0;
    let promoted = d.nodes.iter().filter(own).count();
    assert_eq!(promoted, 1);
    assert!(doc_body_capacity(&d) <= 3 * src.len() + 65536);
    assert_eq!(json_of(&src), encode_json(&parse(&src).unwrap(), false));
    assert_eq!(
        tagged_json_of(&src),
        encode_json(&parse(&src).unwrap(), true)
    );
}

#[test]
fn seek_to_json_flat_path_matches_parse_for_tables_and_aot_while_leaving_json_pools_unused() {
    let mut pad = String::new();
    for _ in 0..8 {
        pad.push_str("0123456789abcdef0123456789abcdef")
    }
    let mut table_src = String::from("other = 1\n[section]\n");
    for i in 0..20 {
        table_src.push_str(&format!("k{i} = \"{pad}{i}\"\n"));
    }
    table_src.push_str("[section.inner]\nz = true\n");
    assert!(table_src.len() > 4096);
    let table_want = encode_json(&parse(&table_src).unwrap(), false);
    assert_eq!(json_of(&table_src), table_want);
    assert_eq!(
        tagged_json_of(&table_src),
        encode_json(&parse(&table_src).unwrap(), true)
    );
    let table_segs = segs("section");
    let sb = select_json(&table_src, &table_segs, Spec::V1_1)
        .unwrap()
        .unwrap();
    let table_exp = testing::select(parse(&table_src).unwrap(), &table_segs);
    let Some(tev) = table_exp else { panic!() };
    assert_eq!(sb, encode_json(&tev, false));
    let seek_table = [seek("section")];
    let d_table = raw_doc(&table_src, Focus::Seek(0), Focus::Json, &seek_table, false);
    assert_eq!(d_table.body_pool.len(), 0);
    assert_eq!(d_table.body_pool.capacity(), 0);
    assert_eq!(d_table.field_pool.len(), 0);
    assert!(!d_table.pool_reserved);
    assert!(d_table.nodes.len() <= 8);

    let mut aot_src = String::new();
    for i in 0..12 {
        aot_src.push_str("[[items]]\n");
        for k in 0..6 {
            aot_src.push_str(&format!("f{k} = {i}\n"));
        }
        aot_src.push_str(&format!("name = \"item-{i}\"\n"));
    }
    let aot_want = encode_json(&parse(&aot_src).unwrap(), false);
    assert_eq!(json_of(&aot_src), aot_want);
    assert_eq!(
        tagged_json_of(&aot_src),
        encode_json(&parse(&aot_src).unwrap(), true)
    );
    let aot_segs = segs("items");
    let asb = select_json(&aot_src, &aot_segs, Spec::V1_1)
        .unwrap()
        .unwrap();
    let aot_exp = testing::select(parse(&aot_src).unwrap(), &aot_segs);
    let Some(aev) = aot_exp else { panic!() };
    assert_eq!(asb, encode_json(&aev, false));
    let seek_aot = [seek("items")];
    let d_aot = raw_doc(&aot_src, Focus::Seek(0), Focus::Json, &seek_aot, false);
    assert_eq!(d_aot.body_pool.len(), 0);
    assert_eq!(d_aot.body_pool.capacity(), 0);
    assert_eq!(d_aot.field_pool.len(), 0);
    assert!(!d_aot.pool_reserved);
    assert!(d_aot.nodes.len() <= 8);
}

#[test]
fn json_doc_fallback_keeps_private_sticky_across_packed_aot_reuse() {
    let mut src = String::from("[[p]]\n");
    let mut want = String::from("{\"p\":[{");
    for i in 0..33 {
        src.push_str(&format!("k{i} = {i}\n"));
        if i > 0 {
            want.push(',')
        }
        want.push_str(&format!("\"k{i}\":{i}"));
    }
    src.push_str("[[p]]\nsmall = 1\n[p.meta]\nk = 2\n");
    want.push_str("},{\"small\":1,\"meta\":{\"k\":2}}]}");
    assert_eq!(encode_json(&parse(&src).unwrap(), false), want);
    assert_eq!(json_of(&src), want);
    assert_eq!(
        tagged_json_of(&src),
        encode_json(&parse(&src).unwrap(), true)
    );
    let d = raw_doc(&src, Focus::Json, Focus::Json, &[], false);
    let Child::Array(aid) = testing::open_child(&d, ROOT, 0) else {
        panic!()
    };
    assert_eq!(d.arrays[aid].items.len(), 1);
    let item_raw = d.arrays[aid].items[0];
    assert!(d.nodes[item_raw].private);
    assert_eq!(d.nodes[item_raw].pool_len, 0);
    assert!(d.nodes[item_raw].fields.len() >= 2);
}

#[test]
fn json_doc_fallback_reopen_under_aot_tail_keeps_child_and_live_sibling_intact() {
    let mut src = String::new();
    for i in 0..3 {
        src.push_str(&format!(
            "[[p]]\n[p.a.c]\ny = {i}\n[p.a]\nx = {i}\n[p.b]\nz = {i}\n"
        ));
    }
    let want = "{\"p\":[{\"a\":{\"c\":{\"y\":0},\"x\":0},\"b\":{\"z\":0}},{\"a\":{\"c\":{\"y\":1},\"x\":1},\"b\":{\"z\":1}},{\"a\":{\"c\":{\"y\":2},\"x\":2},\"b\":{\"z\":2}}]}";
    assert_eq!(encode_json(&parse(&src).unwrap(), false), want);
    assert_eq!(json_of(&src), want);
    assert_eq!(
        tagged_json_of(&src),
        encode_json(&parse(&src).unwrap(), true)
    );
    let d = raw_doc(&src, Focus::Json, Focus::Json, &[], false);
    assert_eq!(d.nodes[ROOT].focus, Focus::Json);
    assert_eq!(d.nodes.len(), 13);
    assert!(!d.body_pool.is_empty());
    assert!(!d.field_pool.is_empty());
    let Child::Array(items) = testing::open_child(&d, ROOT, 0) else {
        panic!()
    };
    assert_eq!(d.arrays[items].items.len(), 3);
    let path = segs("p[-1]");
    let sb = select_json(&src, &path, Spec::V1_1).unwrap().unwrap();
    assert_eq!(sb, "{\"a\":{\"c\":{\"y\":2},\"x\":2},\"b\":{\"z\":2}}");
}

#[test]
fn json_doc_fallback_aborts_zero_byte_streams_without_truncating_sibling_pooled_bytes() {
    let header_abort =
        "version = 3\n[[package]]\n[package.meta]\nrank = 1\n[[package]]\nname = \"b\"\n";
    let header_want = encode_json(&parse(header_abort).unwrap(), false);
    assert_eq!(json_of(header_abort), header_want);
    assert_eq!(
        tagged_json_of(header_abort),
        encode_json(&parse(header_abort).unwrap(), true)
    );
    let hd = raw_doc(header_abort, Focus::Json, Focus::Json, &[], false);
    assert!(!hd.body_pool.is_empty());

    let value_abort = "[[package]]\n\"name\" = { a = 1 }\n[[package]]\nname = \"b\"\n";
    let value_want = encode_json(&parse(value_abort).unwrap(), false);
    assert_eq!(json_of(value_abort), value_want);
    assert_eq!(
        tagged_json_of(value_abort),
        encode_json(&parse(value_abort).unwrap(), true)
    );
    let vd = raw_doc(value_abort, Focus::Json, Focus::Json, &[], false);
    assert!(!vd.body_pool.is_empty());
}

#[test]
fn json_doc_fallback_pooled_slices_stay_within_pool_bounds_for_every_live_node() {
    let mut src = String::from(
        "version = 3\n[top]\na = 1\nb = \"x\"\n[top.sub]\nc = [1, 2, 3]\n[[items]]\nname = \"one\"\nk0 = 1\n[items.meta]\ntier = \"gold\"\nrank = 7\n[[items]]\nname = \"two\"\n[items.meta]\ntier = \"silver\"\nrank = 8\n[wide]\n",
    );
    for i in 0..20 {
        src.push_str(&format!("f{i} = {i}\n"));
    }
    let d = raw_doc(&src, Focus::Json, Focus::Json, &[], false);
    assert!(!d.field_pool.is_empty());
    assert!(!d.body_pool.is_empty());
    for i in 0..d.nodes.len() {
        assert!(d.nodes[i].pool_start + d.nodes[i].pool_len <= d.field_pool.len());
        assert!(d.nodes[i].body_start + d.nodes[i].body_len <= d.body_pool.len());
        if d.nodes[i].pool_len > 0 {
            assert_eq!(d.nodes[i].fields.len(), 0);
        }
        if d.nodes[i].body_len > 0 {
            assert_eq!(d.nodes[i].body.len(), 0);
        }
    }
    assert_eq!(json_of(&src), encode_json(&parse(&src).unwrap(), false));
}
