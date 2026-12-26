use super::*;
use crate::query::{classify, next_word};

type Pin<'t> = (Kind, bool, &'t str);

/// All terms, without the groups.
fn terms(query: &str, exact: bool) -> Vec<(Kind, bool, String)> {
    let query = Query::parse(query, exact, Case::Smart);
    let text = |t: &Term| String::from_utf8(t.needle.text().to_vec()).unwrap();
    let all = query.groups.iter().flatten();
    all.map(|t| (t.kind, t.negate, text(t))).collect()
}
#[track_caller]
fn check(query: &str, exact: bool, want: &[Pin]) {
    let got = terms(query, exact);
    let got: Vec<Pin> = got.iter().map(|(k, n, t)| (*k, *n, &t[..])).collect();
    assert_eq!(got, want);
}

/// Where the next word from `at` on starts and ends, and whether it holds an escaped space.
fn next_token(query: &str, at: usize) -> Option<(usize, usize, bool)> {
    let (word, rest) = next_word(query.get(at..)?)?;
    let end = query.len() - rest.len();
    Some((end - word.len(), end, word.contains("\\ ")))
}

#[test]
fn query_tokenizer_and_parser_round_trip_and_obey_utf_8_boundaries_on_seeded_inputs() {
    let raw = [
        "a", "b", "!", "^", "'", "$", "\\", " ", "\t", "\n", "é", "€", "🦀",
    ];
    let safe = ["a", "b", "0", "_", " ", "\\", "é", "€", "🦀"];
    let kinds = [
        Kind::Fuzzy,
        Kind::Exact,
        Kind::Word,
        Kind::Prefix,
        Kind::Suffix,
        Kind::Whole,
    ];
    let space = |b: &u8| b" \t\n\x0c\r".contains(b);
    seeded(|mut t| {
        for _ in 0..120 {
            let query: String = (0..t.pick(20)).map(|_| t.of(&raw)).collect();
            let bytes = query.as_bytes();
            for exact in [false, true] {
                let mut at = 0;
                let mut streamed = Vec::new();
                while let Some((start, end, escaped)) = next_token(&query, at) {
                    assert!(start >= at && start < end);
                    assert!(bytes[at..start].iter().all(space));
                    assert!(end == bytes.len() || space(&bytes[end]));
                    let word = &query[start..end];
                    assert_eq!(escaped, bytes[start..end].windows(2).any(|w| w == b"\\ "));
                    let text = word.replace("\\ ", " ");
                    let term = classify(&text, exact);
                    streamed.extend(term.map(|(k, n, t)| (k, n, t.to_string())));
                    at = end;
                }
                assert!(bytes[at..].iter().all(space));
                assert_eq!(terms(&query, exact), streamed);
            }

            // Terms that are written down and read again.
            let exact = t.bool();
            let mut want = Vec::new();
            let mut line = String::new();
            for i in 0..1 + t.pick(4) {
                if i > 0 {
                    line.push(if t.bool() { '\t' } else { ' ' });
                }
                let mut text: String = (0..1 + t.pick(6)).map(|_| t.of(&safe)).collect();
                // The space behind the term must not look escaped.
                if text.ends_with('\\') {
                    text.push('x');
                }
                let word = text.replace(' ', "\\ ");
                let (kind, negate) = (t.of(&kinds), t.bool());
                let flip = negate || exact;
                let (before, after) = match kind {
                    Kind::Word => ("'", "'"),
                    Kind::Whole => ("^", "$"),
                    Kind::Prefix => ("^", ""),
                    Kind::Suffix => ("", "$"),
                    Kind::Fuzzy => (if flip { "'" } else { "" }, ""),
                    Kind::Exact => (if flip { "" } else { "'" }, ""),
                };
                let mark = if negate { "!" } else { "" };
                line += &format!("{mark}{before}{word}{after}");
                want.push((kind, negate, text));
            }
            assert_eq!(terms(&line, exact), want, "{line:?}");
        }
    });
}

#[test]
fn query_tokenizer_and_parser_pin_fzf_0_75_0_syntax_tables_and_escaping() {
    for (query, at, want) in [
        ("", 0, None),
        ("   \t\n  ", 0, None),
        ("abc", 9, None),
        ("é", 1, None),
        ("é", 2, None),
        ("é", 99, None),
        ("é", usize::MAX, None),
        ("é foo", 1, None),
        ("€", 1, None),
        ("€", 2, None),
        ("🦀", 3, None),
        ("foo\\tbar", 0, Some((0, 8, false))),
        ("foo\\", 0, Some((0, 4, false))),
        ("foo\\ bar", 0, Some((0, 8, true))),
        ("foo\\\\ bar", 0, Some((0, 9, true))),
        ("  \\   ", 0, Some((2, 4, true))),
    ] {
        assert_eq!(next_token(query, at), want, "{query:?} {at}");
    }
    assert_eq!(classify("^", false), None);
    assert_eq!(classify("", false), None);
    assert_eq!(next_token("é\\ é", 0), Some((0, 6, true)));
    assert_eq!(next_token("^é\\ é$", 0), Some((0, 8, true)));
    assert_eq!(next_token("\\", 0), Some((0, 1, false)));
    assert_eq!(classify("\\", false), Some((Kind::Fuzzy, false, "\\")));
    check("é\\ é", false, &[(Kind::Fuzzy, false, "é é")]);
    check("^é\\ é$", false, &[(Kind::Whole, false, "é é")]);

    assert!(terms("   \t\n  ! ^ ' ^$ !' !^ !^$ '$ !'$  ", false).is_empty());
    check(
        "'foo$ '^foo$ !!bar !^baz$ café$ $ !$",
        false,
        &[
            (Kind::Exact, false, "foo"),
            (Kind::Exact, false, "^foo"),
            (Kind::Exact, true, "!bar"),
            (Kind::Whole, true, "baz"),
            (Kind::Suffix, false, "café"),
            (Kind::Fuzzy, false, "$"),
            (Kind::Exact, true, "$"),
        ],
    );
    check(
        "!foo !'foo",
        false,
        &[(Kind::Exact, true, "foo"), (Kind::Fuzzy, true, "foo")],
    );
    check(
        "foo 'foo ^foo foo$",
        true,
        &[
            (Kind::Exact, false, "foo"),
            (Kind::Fuzzy, false, "foo"),
            (Kind::Prefix, false, "foo"),
            (Kind::Suffix, false, "foo"),
        ],
    );
    check(
        "'foo' 'foo'$ !'foo' !'foo'$ '' !'' ''$ !''$ ''' !''' '''$ 'a' 'a'$ 'é' '$' '!' 'foo$' '^foo$' ''foo'' 'foo'' ^'foo'$",
        false,
        &[
            (Kind::Word, false, "foo"),
            (Kind::Word, false, "foo"),
            (Kind::Word, true, "foo"),
            (Kind::Word, true, "foo"),
            (Kind::Exact, false, "'"),
            (Kind::Fuzzy, true, "'"),
            (Kind::Exact, false, "'"),
            (Kind::Fuzzy, true, "'"),
            (Kind::Word, false, "'"),
            (Kind::Word, true, "'"),
            (Kind::Word, false, "'"),
            (Kind::Word, false, "a"),
            (Kind::Word, false, "a"),
            (Kind::Word, false, "é"),
            (Kind::Word, false, "$"),
            (Kind::Word, false, "!"),
            (Kind::Word, false, "foo$"),
            (Kind::Word, false, "^foo$"),
            (Kind::Word, false, "'foo'"),
            (Kind::Word, false, "foo'"),
            (Kind::Whole, false, "'foo'"),
        ],
    );
    check(
        "'foo' 'foo'$ !'foo' !'foo'$ '' !'' ''$ ''' 'a'",
        true,
        &[
            (Kind::Word, false, "foo"),
            (Kind::Word, false, "foo"),
            (Kind::Word, true, "foo"),
            (Kind::Word, true, "foo"),
            (Kind::Fuzzy, false, "'"),
            (Kind::Fuzzy, true, "'"),
            (Kind::Fuzzy, false, "'"),
            (Kind::Word, false, "'"),
            (Kind::Word, false, "a"),
        ],
    );
    check(
        "foo\\ bar 'foo\\ bar 'foo\\ bar' !foo\\ bar !'foo\\ bar ^foo\\ bar$ foo\\\\ bar foo\\\\\\ bar foo\\tbar",
        false,
        &[
            (Kind::Fuzzy, false, "foo bar"),
            (Kind::Exact, false, "foo bar"),
            (Kind::Word, false, "foo bar"),
            (Kind::Exact, true, "foo bar"),
            (Kind::Fuzzy, true, "foo bar"),
            (Kind::Whole, false, "foo bar"),
            (Kind::Fuzzy, false, "foo\\ bar"),
            (Kind::Fuzzy, false, "foo\\\\ bar"),
            (Kind::Fuzzy, false, "foo\\tbar"),
        ],
    );
    check("foo\\", false, &[(Kind::Fuzzy, false, "foo\\")]);
    check(
        "a \\| b",
        false,
        &[
            (Kind::Fuzzy, false, "a"),
            (Kind::Fuzzy, false, "\\|"),
            (Kind::Fuzzy, false, "b"),
        ],
    );
    check(
        "a |\\ b",
        false,
        &[(Kind::Fuzzy, false, "a"), (Kind::Fuzzy, false, "| b")],
    );
    check(
        "foo\\  bar foo\\ \\ bar \\ foo foo\\  \\  '\\  '\\ ' ^\\ $ !\\  café\\ bar",
        false,
        &[
            (Kind::Fuzzy, false, "foo "),
            (Kind::Fuzzy, false, "bar"),
            (Kind::Fuzzy, false, "foo  bar"),
            (Kind::Fuzzy, false, " foo"),
            (Kind::Fuzzy, false, "foo "),
            (Kind::Fuzzy, false, " "),
            (Kind::Exact, false, " "),
            (Kind::Word, false, " "),
            (Kind::Whole, false, " "),
            (Kind::Exact, true, " "),
            (Kind::Fuzzy, false, "café bar"),
        ],
    );
    check(
        "foo\\ bar 'foo\\ bar 'foo\\ bar'",
        true,
        &[
            (Kind::Exact, false, "foo bar"),
            (Kind::Fuzzy, false, "foo bar"),
            (Kind::Word, false, "foo bar"),
        ],
    );
    check(
        "a\tb a\\\tb",
        false,
        &[
            (Kind::Fuzzy, false, "a"),
            (Kind::Fuzzy, false, "b"),
            (Kind::Fuzzy, false, "a\\"),
            (Kind::Fuzzy, false, "b"),
        ],
    );
    let dollar_lines = ["foo", "foo$"];
    assert!(order("'foo$", &dollar_lines) == [0, 1]);
    assert!(order("'$", &dollar_lines) == [0, 1]);
    assert!(order("!'$", &dollar_lines) == [0, 1]);
    assert!(order("$", &dollar_lines) == [1]);
    assert!(order("!$", &dollar_lines) == [0]);
    let inv_lines = ["f_o_o", "foo", "bar"];
    assert!(order("!foo", &inv_lines) == [2, 0]);
    assert!(order("!'foo", &inv_lines) == [2]);
    let ex_lines = ["foo", "f_o_o", "bar"];
    assert!(order_mode("foo", &ex_lines, true) == [0]);
    assert!(order_mode("'foo", &ex_lines, true) == [0, 1]);
    let base = ["foo", "xfoo", "foo_bar", "(foo)"];
    for qm in [false, true] {
        assert!(order_mode("'foo'", &base, qm) == [0, 2, 3]);
        assert!(order_mode("'foo'$", &base, qm) == [0, 2, 3]);
        assert!(order_mode("!'foo'", &base, qm) == [1]);
        assert!(order_mode("!'foo'$", &base, qm) == [1]);
    }
    let mix = ["foo", "xfoo", "f_o_o"];
    assert!(order_mode("'foo'", &mix, true) == [0]);
    assert!(order_mode("!'foo'", &mix, true) == [1, 2]);
    let quotes = ["a", "'", "''", "a'b", "_'_"];
    assert!(order("''", &quotes).len() == 4);
    assert!(order_mode("''", &quotes, true).len() == 4);
    assert!(order("!''", &quotes) == [0]);
    assert!(order("'''", &quotes) == [1, 2, 4]);
    assert!(order_mode("'''", &quotes, true) == [1, 2, 4]);
    assert!(order("'a'", &["a", "ab", "ba", "_a_", "(a)", "2a", "a2", "'a'"]) == [0, 3, 4, 7]);
    assert!(order("'foo'", &["foo", "FOO", "Foo", "xFoo", "_FOO_"]) == [0, 2, 1, 4]);
    assert!(order("'Foo'", &["foo", "FOO", "Foo", "xFoo", "_FOO_"]) == [2]);
    let elines = [
        "foo bar",
        "bar foo",
        "foobar",
        "fxoxo bxaxr",
        "foo\\ bar",
        "foo\\tbar",
        "foo\\",
        "x foo bar y",
        "xfoo bar",
        "foo barx",
    ];
    assert!(order_mode("foo\\ bar", &elines, true) == [0, 9, 7, 8]);
    assert!(order("'foo\\ bar", &elines) == [0, 9, 7, 8]);
    assert!(order("'foo\\ bar'", &elines) == [0, 7]);
    assert!(order("^foo\\ bar$", &elines) == [0]);
    assert!(order_mode("foo\\\\ bar", &elines, true) == [4]);
    assert!(order_mode("foo\\tbar", &elines, true) == [5]);
    assert!(order_mode("foo\\", &elines, true) == [6, 4, 5]);
    assert!(order("!foo\\ bar", &["foo bar", "bar foo", "fxoxo bxaxr"]) == [1, 2]);
    assert!(order("!'foo\\ bar", &["foo bar", "bar foo", "fxoxo bxaxr"]) == [1]);
    assert!(
        order(
            "foo\\ bar",
            &["foo bar", "bar foo", "foobar", "fxoxo bxaxr"]
        ) == [0, 3]
    );
}

// SRC priv const ANCHOR_PINS: [AnchorPin; 15] = [

// SRC     AnchorPin { needle: "foo", line: "foo", fold: false, anchor: .Exact, score: .Some(120) },

// SRC     AnchorPin { needle: "foo", line: "FOO", fold: true, anchor: .Exact, score: .Some(117) },

// SRC     AnchorPin { needle: "foo", line: "src/foo", fold: false, anchor: .Exact, score: .Some(114) },

// SRC     AnchorPin { needle: "foo", line: "foobar", fold: false, anchor: .Prefix, score: .Some(120) },

// SRC     AnchorPin { needle: "foo", line: "FOObar", fold: true, anchor: .Prefix, score: .Some(117) },

// SRC     AnchorPin { needle: "foo", line: "xfoo", fold: true, anchor: .Prefix, score: .None },

// SRC     AnchorPin { needle: "bar", line: "foobar", fold: false, anchor: .Suffix, score: .Some(104) },

// SRC     AnchorPin { needle: "bar", line: "foo/bar", fold: true, anchor: .Suffix, score: .Some(114) },

// SRC     AnchorPin { needle: "bar", line: "fooBAR", fold: true, anchor: .Suffix, score: .Some(110) },

// SRC     AnchorPin { needle: "bar", line: "barx", fold: false, anchor: .Suffix, score: .None },

// SRC     AnchorPin { needle: "foo", line: "FOO", fold: true, anchor: .Whole, score: .Some(117) },

// SRC     AnchorPin { needle: "foo", line: "FOO", fold: false, anchor: .Whole, score: .None },

// SRC     AnchorPin { needle: "foo", line: "foo ", fold: true, anchor: .Whole, score: .None },

// SRC     AnchorPin { needle: "", line: "foo", fold: true, anchor: .Exact, score: .None },

// SRC     AnchorPin { needle: "k", line: "10\u{212a}!", fold: true, anchor: .Exact, score: .Some(47) },

// SRC ]

// SRC priv const EXACT_AT_PINS: [ExactAtPin; 27] = [

// SRC     ExactAtPin { needle: "fuzz", line: "src/fuzzy/fuzzy.blood", mode: .Smart, want: .Some(4) },

// SRC     ExactAtPin { needle: "fuzz", line: "src/FUZZY", mode: .Smart, want: .Some(4) },

// SRC     ExactAtPin { needle: "FUZZ", line: "src/fuzzy", mode: .Smart, want: .None },

// SRC     ExactAtPin { needle: "FUZZ", line: "src/FUZZY", mode: .Smart, want: .Some(4) },

// SRC     ExactAtPin { needle: "FUZZ", line: "src/fuzzy", mode: .Insensitive, want: .Some(4) },

// SRC     ExactAtPin { needle: "zzz", line: "src/fuzzy", mode: .Smart, want: .None },

// SRC     ExactAtPin { needle: "path", line: "a path", mode: .Smart, want: .Some(2) },

// SRC     ExactAtPin { needle: "", line: "abc", mode: .Smart, want: .None },

// SRC     ExactAtPin { needle: "é", line: "café", mode: .Smart, want: .Some(3) },

// SRC     ExactAtPin { needle: "aBcD", line: "xAbCd", mode: .Insensitive, want: .Some(1) },

// SRC     ExactAtPin { needle: "aBcD", line: "xAbCd", mode: .Smart, want: .None },

// SRC     ExactAtPin { needle: "cD", line: "aBcD", mode: .Insensitive, want: .Some(2) },

// SRC     ExactAtPin { needle: "{a", line: "[a", mode: .Smart, want: .None },

// SRC     ExactAtPin { needle: "[a", line: "{a", mode: .Smart, want: .None },

// SRC     ExactAtPin { needle: "{", line: "[", mode: .Smart, want: .None },

// SRC     ExactAtPin { needle: "{a", line: "[a{a", mode: .Smart, want: .Some(2) },

// SRC     ExactAtPin { needle: "{A", line: "[a", mode: .Insensitive, want: .None },

// SRC     ExactAtPin { needle: "{A", line: "{a", mode: .Insensitive, want: .Some(0) },

// SRC     ExactAtPin { needle: "@b", line: "`b", mode: .Smart, want: .None },

// SRC     ExactAtPin { needle: "`b", line: "@b", mode: .Smart, want: .None },

// SRC     ExactAtPin { needle: "@b", line: "`b@b", mode: .Smart, want: .Some(2) },

// SRC     ExactAtPin { needle: "\\x", line: "|x", mode: .Smart, want: .None },

// SRC     ExactAtPin { needle: "|x", line: "\\x", mode: .Smart, want: .None },

// SRC     ExactAtPin { needle: "\\x", line: "|x\\x", mode: .Smart, want: .Some(2) },

// SRC     ExactAtPin { needle: "éa", line: "\u{3042}a", mode: .Smart, want: .None },

// SRC     ExactAtPin { needle: "az", line: "AZ", mode: .Smart, want: .Some(0) },

// SRC     ExactAtPin { needle: "ZA", line: "za", mode: .Insensitive, want: .Some(0) },

// SRC ]

// SRC priv const BOUNDARY_PINS: [BoundaryPin; 27] = [

// SRC     BoundaryPin { needle: "foo", line: "foo", fold: false, score: .Some(120), start: 0, end: 3 },

// SRC     BoundaryPin { needle: "foo", line: "foo_bar", fold: false, score: .Some(120), start: 0, end: 3 },

// SRC     BoundaryPin { needle: "foo", line: "_foo", fold: false, score: .Some(112), start: 1, end: 4 },

// SRC     BoundaryPin { needle: "foo", line: "(foo)", fold: false, score: .Some(104), start: 1, end: 4 },

// SRC     BoundaryPin { needle: "foo", line: "xfoo foo", fold: false, score: .Some(112), start: 5, end: 8 },

// SRC     BoundaryPin { needle: "foo", line: "xfoo_foo", fold: false, score: .Some(112), start: 5, end: 8 },

// SRC     BoundaryPin { needle: "foo", line: "xfoo_bar", fold: false, score: .None, start: 0, end: 0 },

// SRC     BoundaryPin { needle: "foo", line: "foo2", fold: false, score: .None, start: 0, end: 0 },

// SRC     BoundaryPin { needle: "foo", line: "2foo", fold: false, score: .None, start: 0, end: 0 },

// SRC     BoundaryPin { needle: "foo", line: "FOO", fold: true, score: .Some(117), start: 0, end: 3 },

// SRC     BoundaryPin { needle: "foo", line: "xFOO Foo", fold: true, score: .Some(111), start: 5, end: 8 },

// SRC     BoundaryPin { needle: "foo", line: "éfoo", fold: false, score: .None, start: 0, end: 0 },

// SRC     BoundaryPin { needle: "foo", line: "fooé", fold: false, score: .None, start: 0, end: 0 },

// SRC     BoundaryPin { needle: "foo", line: "éfoo", fold: true, score: .None, start: 0, end: 0 },

// SRC     BoundaryPin { needle: "foo", line: "fooé", fold: true, score: .None, start: 0, end: 0 },

// SRC     BoundaryPin { needle: "foo", line: "éfoo foo", fold: false, score: .Some(112), start: 6, end: 9 },

// SRC     BoundaryPin { needle: "foo", line: "foo\u{00b2}", fold: false, score: .None, start: 0, end: 0 },

// SRC     BoundaryPin { needle: "foo", line: "foo\u{2160}", fold: false, score: .None, start: 0, end: 0 },

// SRC     BoundaryPin { needle: "foo", line: "foo\u{0661}", fold: false, score: .None, start: 0, end: 0 },

// SRC     BoundaryPin { needle: "foo", line: "foo\u{4e2d}", fold: false, score: .None, start: 0, end: 0 },

// SRC     BoundaryPin { needle: "foo", line: "foo\u{0301}", fold: false, score: .Some(120), start: 0, end: 3 },

// SRC     BoundaryPin { needle: "foo", line: "foo\u{24d0}", fold: false, score: .Some(120), start: 0, end: 3 },

// SRC     BoundaryPin { needle: "foo", line: "foo\u{0345}", fold: false, score: .Some(120), start: 0, end: 3 },

// SRC     BoundaryPin { needle: "foo", line: "foo\u{1df40}", fold: false, score: .None, start: 0, end: 0 },

// SRC     BoundaryPin { needle: "a-a", line: "xa-a-a", fold: false, score: .Some(112), start: 3, end: 6 },

// SRC     BoundaryPin { needle: "-", line: "a-b _-_ c", fold: false, score: .Some(56), start: 5, end: 6 },

// SRC     BoundaryPin { needle: "a", line: "ba a", fold: true, score: .Some(56), start: 3, end: 4 },

// SRC ]
