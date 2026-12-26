use super::*;
use crate::compile::{compile_cap_template, parse_pivot_template, parse_simple_template};
use crate::literal::has_ks_utf8;
use crate::regex::{DfaResync, ReplaceScratch, find_dfa_spans_into};
use heme_regex::{Matcher, validate_template};

#[test]
fn regex_replace_with_word_boundaries() {
    let text = "cat scatter bobcat cat!";
    assert_run(r"\bcat\b", "dog", text, 2, "dog scatter bobcat dog!");
    assert_run(r"\Bcat\B", "X", "cat scatter bobcat", 1, "cat sXter bobcat");
    let dates = "on 2026-12 and 2027-01!";
    assert_run("[0-9]{4}-[0-9]{2}", "DATE", dates, 2, "on DATE and DATE!");
}

#[test]
fn regex_replacement_supports_group_zero_dollars_and_rejects_missing_or_malformed_captures() {
    assert_run("[a-z]+", "[$0]", "hi 42 bye", 2, "[hi] 42 [bye]");
    assert_run("[a-z]+", "${0}x", "hi bye", 2, "hix byex");
    assert_run("usd", "$$100", "pay usd now", 1, "pay $100 now");
    assert_run("tag", "$ ", "tag!", 1, "$ !");
    assert_run("tag", "end$", "tag!", 1, "end$!");
    assert!(matches!(engine("[a-z]+", "[$0]"), Engine::Regex(_)));
    assert!(matches!(engine("foo", "[$0]"), Engine::Fixed(_)));
    for bad in ["$1", "${1}", "$01", "$name", "${name}", "$0x", "${0", "${}"] {
        assert!(rejects_template("foo", bad), "{bad}");
    }
    assert!(rejects_template("(foo)", "$2"));
    assert!(rejects_template("(?P<k>foo)", "${other}"));
}

#[test]
fn regex_replacements_decode_escapes_once_before_expanding_captures() {
    assert_run(", ", r"\n", "a, b, c\n", 2, "a\nb\nc\n");
    assert_run("x", r"π\r\t\\n\\", "x", 1, "π\r\t\\n\\");
    assert_run("x", r"\\\n", "x", 1, "\\\n");
    assert_run("x", r#"\'\""#, "x", 1, "'\"");
    assert_run("(x)", r"\x241\x24\x24", "x", 1, "x$");
    assert_run("(?P<word>.+)", r"$1\t${word}\n$$", r"\n", 1, "\\n\t\\n\n$");
}

#[test]
fn an_invalid_escape_keeps_all_backslashes_but_still_expands_captures() {
    assert_run("(x)", r"\n\q$1$$", "x", 1, r"\n\qx$");
    assert_run("(x)", r"\$1", "x", 1, r"\x");
    for raw in [
        r"\t\",
        r"\n\0",
        r"\n\4",
        r"\n\08",
        r"\n\x4",
        r"\n\u03C",
        r"\n\xGG",
        r"\n\u00GG",
        r"\n\xaπ",
        r"\n\xπa",
        r"\n\u03π",
        r"\x+A",
        r"\u+041",
        r"\n\x+A",
        r"\n\u+041",
        r"\n\x-A",
        r"\n\u-041",
        r"\n\x+0",
        r"\n\u+000",
        r"\n\x A",
        r"\n\x_A",
        r"\n\u00_1",
        r"\n\xA+",
        r"\n\uD800",
        r"\n\uDFFF",
    ] {
        assert_run("x", raw, "x", 1, raw);
    }
}

#[test]
fn fixed_strings_preserve_backslashes_and_dollars() {
    let (code, out, _) = run_cap(&["-F", "x", r"\n\\$1$$"], "x");
    assert_eq!((code, &out[..]), (0, r"\n\\$1$$"));
}

#[test]
fn numeric_replacement_escapes_produce_unicode_scalars() {
    let one = |raw, want| assert_run("x", raw, "x", 1, want);
    one(r"\xE9\u03C0\101\40\b\f", "éπA \u{8}\u{c}");
    one(r"\00\128\12π\1019\401\12", "\0\n8\nπA9 1\n");
    one(
        r"\x00\x0a\xff\u0000\u03c0\uD7FF\uE000\uFFFF",
        "\0\nÿ\0π\u{d7ff}\u{e000}\u{ffff}",
    );
}

#[test]
fn nul_bytes_are_preserved_verbatim_and_expanding_regex_replacement_computes_exact_size() {
    let literal = engine_with("foo", "XYZ123", true, Flags::default());
    let want = (b"a\0XYZ123\0b".to_vec(), 1);
    assert_eq!(replace_bytes(&literal, b"a\0foo\0b", 0), want);
    assert_run("[a-z]+", "[$0=$0=$0]", "ab cd", 2, "[ab=ab=ab] [cd=cd=cd]");
}

#[test]
fn default_multiline_matches_anchors_per_line_and_honors_flags_m_e_and_s() {
    let todo = "TODO: one\nTODO: two\n";
    let both = "DONE: one\nDONE: two\n";
    let first = "DONE: one\nTODO: two\n";
    assert_run("^TODO", "DONE", todo, 2, both);
    let ends = "TODO: [one]\nTODO: [two]\n";
    assert_run("(one|two)$", "[$1]", todo, 2, ends);

    assert!(!flags("e").multiline);
    let single = run_fixed("^TODO", "DONE", todo, false, flags("e"), 0);
    assert_eq!(single, (first.into(), 1));
    assert!(flags("em").multiline);
    let again = run_fixed("^TODO", "DONE", todo, false, flags("em"), 0);
    assert_eq!(again, (both.into(), 2));

    // `.` crosses a newline with `s` only, which leaves the anchors alone.
    assert_run("^A.*B$", "X", "A\nB\n", 0, "A\nB\n");
    let s = flags("s");
    assert!(s.multiline && s.dot_all);
    let crossed = run_fixed("^A.*B$", "X", "hdr\nA\nB\nftr\n", false, s, 0);
    assert_eq!(crossed, ("hdr\nX\nftr\n".into(), 1));

    assert_run("(?-m)^TODO", "DONE", todo, 1, first);

    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("todo.txt");
    std::fs::write(&f, todo).unwrap();
    let got = run_cap(&["^TODO", "DONE", f.to_str().unwrap()], "");
    assert_eq!(got, (0, String::new(), String::new()));
    assert_eq!(read(&f), both);
    let got = run_cap(&["-f", "s", "DONE.*two", "ALL", "-s"], both);
    assert_eq!(got, (0, "ALL\n".into(), String::new()));
}

#[test]
fn numbered_and_named_capture_replacements_support_limits_preview_optional_groups_and_invalid_utf8()
{
    assert_run(r"(\w+)=(\d+)", "$2:$1", "a=1 b=22", 2, "1:a 22:b");
    let named = r"(?P<k>\w+)=(\d+)";
    assert_run(named, "$2:${k}", "foo=42 bar=7", 2, "42:foo 7:bar");
    assert_run(
        "(?<first>[a-z]+)-(?<second>[0-9]+)",
        "${second}_$first($0)$$",
        "ab-9 cd-10",
        2,
        "9_ab(ab-9)$ 10_cd(cd-10)$",
    );
    // A group that took no part is empty.
    assert_run("(a)|(b)", "[$1|$2]", "ab", 2, "[a|][|b]");
    let capped = run_str(named, "$2:${k}", "x=1 y=2 z=3", 2);
    assert_eq!(capped, ("1:x 2:y z=3".into(), 2));
    let e = engine(r"(?P<k>\w{1,})=(\d+)", "$2:${k}");
    assert!(matches!(e, Engine::RegexCap(_)));
    let (found, diff) = preview(&e, "foo=42\n", 0);
    assert_eq!(found.spans.len(), 1);
    assert!(diff.contains("-foo=42\n+42:foo\n"));
    let want = (b"\xff1:a\xfe".to_vec(), 1);
    assert_eq!(replace_bytes(&e, b"\xffa=1\xfe", 0), want);
    let (code, help, _) = run_cap(&["--help"], "");
    assert!(code == 0 && help.contains("$1, ${1}") && help.contains("$name, ${name}"));
}

#[test]
fn lazy_quantifier_replacement_matches_shortest_spans() {
    let quoted = r#""a" and "b" and "c""#;
    assert_run(r#"".*?""#, "Q", quoted, 3, "Q and Q and Q");
    let sum = r#""hello" + "world""#;
    assert_run(r#""(.*?)""#, "[$1]", sum, 2, "[hello] + [world]");
    assert_run("(?U)<(.*)>", "($1)", "<i>x</i>", 2, "(i)x(/i)");
}

#[test]
fn unicode_script_greek_replacement_works_with_literals_and_captures() {
    let text = "hi αβγ and Σωκράτης!";
    assert_run(r"\p{Greek}+", "[$0]", text, 2, "hi [αβγ] and [Σωκράτης]!");
    let named = r"(?P<g>\p{Greek}+)=(\d+)";
    assert_run(named, "$2:${g}", "αβ=7 γ=99", 2, "7:αβ 99:γ");
}

#[test]
fn dfa_prefiltered_capture_replacement_preserves_leftmost_first_alternation_and_lead_fallback() {
    assert_run("(a|aa)", "[$1]", "aaa", 3, "[a][a][a]");
    let words = "foobar foo foobar";
    assert_run("(foo|foobar)", "[$1]", words, 3, "[foo]bar [foo] [foo]bar");
    let capped = run_str("(a|aa)", "[$1]", "aaaa", 2);
    assert_eq!(capped, ("[a][a]aa".into(), 2));
    assert_run(
        "tag_([a-z]+?)=([0-9]+?);",
        "$1:$2 ",
        "pad tag_x=1; tag_ab=42; end",
        2,
        "pad x:1  ab:42  end",
    );
}

#[test]
fn leftmost_first_alternation_parity_between_no_capture_and_capture_regexes_including_empty_branch()
{
    assert_run("foo|foobar", "[$0]", "foobarbaz", 1, "[foo]barbaz");
    assert_run("(foo|foobar)", "[$1]", "foobarbaz", 1, "[foo]barbaz");
    assert_run("a|abc|bcd", "[$0]", "abcd", 2, "[a][bcd]");
    assert_run("(a|abc|bcd)", "[$1]", "abcd", 2, "[a][bcd]");

    // The empty match at the end counts, although an empty one won before.
    assert_run("(|a)", "[$0]", "ba", 3, "[]b[]a[]");
    assert_run("(|a)", "[$1]", "ba", 3, "[]b[]a[]");

    // An empty match right after another match does not.
    assert_run("(a*)", "X$1", "bab", 3, "XbXabX");
    assert_run("(?m)(a*)", "X$1", "bab", 3, "XbXabX");

    assert!(rejects_template("(a)", "$9999999999999999999999999"));
    assert_run("(a)", "${01}", "a", 1, "a");
}

#[test]
fn word_edges_stay_context_sensitive_across_regex_and_capture_streaming_and_class_range_handles_64b_spans()
 {
    let e = engine(r"\<foo", "X");
    assert_eq!(replace_bytes(&e, "foofoo", 0), (b"Xfoo".to_vec(), 1));
    assert_eq!(preview(&e, "foofoo", 0).0.spans.len(), 1);
    assert_run(r"(\<foo)", "[$1]", "foofoo", 1, "[foo]foo");
    assert_run(r"(foob)\>|(foob)", "[$1:$2]", "foobar", 1, "[:foob]ar");

    let text = format!("{}{}b99c", "a".repeat(60), "5".repeat(10));
    let e = engine("[0-9]+", "N");
    let (out, count) = replace_bytes(&e, &text, 1);
    assert_eq!((count, out.len()), (1, 65));
    let (out, count) = replace_bytes(&e, &text, 0);
    assert!(count == 2 && out.ends_with(b"NbNc"));
    assert_eq!(preview(&e, &text, 0).0.spans.len(), 2);

    assert_run("x([0-9]*)y", "[$0:$1]", "xy x12y", 2, "[xy:] [x12y:12]");
}

#[test]
fn reused_scratch_handles_repeated_lines_empty_and_no_match_lines_zero_width_matches_and_captures()
{
    // One buffer for all engines, as when a run goes from file to file. The first engine of each
    // row has to start with a match.
    let mut work = Scratch::default();
    type Line = (&'static str, u64, &'static str);
    let rows: [(&str, &str, &[Line]); 5] = [
        (
            r"\bfoo[0-9]",
            "BAR",
            &[
                ("foo1 xfoo2 foo3 foo4", 3, "BAR xfoo2 BAR BAR"),
                ("no hits here", 0, "BAR xfoo2 BAR BAR"),
                ("", 0, "BAR xfoo2 BAR BAR"),
                ("foo9", 1, "BAR"),
            ],
        ),
        (
            "[a-z]+=[0-9]+",
            "KV",
            &[
                ("a=1 b=22", 2, "KV KV"),
                ("", 0, "KV KV"),
                ("plain", 0, "KV KV"),
                ("k=9", 1, "KV"),
            ],
        ),
        ("a|ab", "X", &[("abaab", 3, "XbXXb"), ("ab", 1, "Xb")]),
        (
            "^",
            ">",
            &[("a\nb", 2, ">a\n>b"), ("", 1, ">"), ("solo", 1, ">solo")],
        ),
        (
            r"\b(foo)([0-9])",
            "$2-$1",
            &[
                ("foo1 xfoo2 foo3", 2, "1-foo xfoo2 3-foo"),
                ("xfoo9", 0, "1-foo xfoo2 3-foo"),
                ("", 0, "1-foo xfoo2 3-foo"),
                ("foo7", 1, "7-foo"),
            ],
        ),
    ];
    for (i, (find, repl, lines)) in rows.into_iter().enumerate() {
        let e = engine(find, repl);
        match &e {
            Engine::Regex(r) => assert!(i < 4 && r.meta.span_local == (i == 1 || i == 2)),
            Engine::RegexCap(r) => assert!(i == 4 && !r.meta.span_local),
            _ => panic!("{find}"),
        }
        for (input, count, want) in lines {
            assert_eq!(e.replace_bytes(input.as_bytes(), 0, &mut work), *count);
            assert_eq!(work.buf.text(), want.as_bytes(), "{find} {input}");
        }
        // Blood's budget: once warm, no call allocates.
        if i == 0 {
            for (input, ..) in lines {
                let n = allocations(|| {
                    e.replace_bytes(input.as_bytes(), 0, &mut work);
                });
                assert_eq!(n, 0, "{input}");
            }
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let path = |n: &str| dir.path().join(n);
    let files = [path("a.txt"), path("b.txt"), path("c.txt")];
    let names = files.each_ref().map(|f| f.to_str().unwrap());
    for (f, text) in files.iter().zip(["foo1 xfoo2 foo3\n", "", "xfoo9\nfoo4\n"]) {
        std::fs::write(f, text).unwrap();
    }
    let words = ["--json", r"\bfoo[0-9]", "Z", names[0], names[1], names[2]];
    let (code, out, err) = run_cap(&words, "");
    assert_eq!((code, &err[..]), (0, ""));
    assert!(out.contains("\"files_changed\":2") && out.contains("\"replacements\":3"));
    assert_eq!(files.map(|f| read(&f)), ["Z xfoo2 Z\n", "", "xfoo9\nZ\n"]);
}

#[test]
fn cap1_wrap_handles_empty_shrinking_exact_fit_capacity_growth_dirty_buffers_and_long_bodies() {
    let shrink = engine("tag:([a-z0-9]{1,});", "[$1]");
    let reference = engine("(?:)tag:([a-z0-9]+);", "[$1]");
    assert!(matches!(&reference, Engine::RegexCap(_)));
    let Engine::RegexCap(r) = &shrink else {
        panic!("another engine");
    };
    assert!(r.meta.span_local && r.cap1_wrap.is_some());

    // Without a match the output stays as it was.
    let sc = &mut ReplaceScratch::default();
    let mut out = buf("junk");
    for input in ["", "no tags here"] {
        assert_eq!(r.replace_into(input.as_bytes(), 0, sc, &mut out), 0);
        assert_eq!(out.text(), b"junk");
    }

    // Matches at both ends, a long body, and ill-formed bytes between them.
    let mut input = b"tag:first; mid \xff\xfe".to_vec();
    input.extend_from_slice(b" tag:0123456789abcdefghijklmnopqrstuvwxyz0123456789; ");
    input.extend_from_slice("pad ".repeat(80).as_bytes());
    input.extend_from_slice(b"tag:last;");
    let (want, count) = replace_bytes(&reference, &input, 0);
    assert_eq!(count, 3);
    let mut fresh = Buf::new();
    assert_eq!(r.replace_into(&input, 0, sc, &mut fresh), 3);
    assert_eq!(fresh.text(), want);
    assert_eq!(r.replace_into(&input, 0, sc, &mut out), 3);
    assert_eq!(out.text(), want);

    let tag = "tag:([a-z0-9]+);";
    assert_run(tag, "<<$1>>>", "tag:a;tag:bb;", 2, "<<a>>><<bb>>>");
    assert_run(tag, "$1", "tag:ok;", 1, "ok");
    assert_run(tag, "[[[$1]]]", "tag:ok;", 1, "[[[ok]]]");
    assert_run("x([0-9]*)y", "[$1]", "xyx1yx22y", 3, "[][1][22]");
}

#[test]
fn shared_template_parser_handles_escapes_groups_unknown_keys_and_bare_or_trailing_dollars() {
    assert_eq!(parse_simple_template(""), Some(vec![]));
    for ok in ["$$", "$$$$", "$0", "${0}", "end$", "$ !"] {
        assert!(parse_simple_template(ok).is_some(), "{ok}");
    }
    for bad in ["$1", "${1}", "$x", "${x}", "${", "${0", "${}", "$01"] {
        assert!(parse_simple_template(bad).is_none(), "{bad}");
    }

    // A pivot template takes no `$` on its own; the general engine does.
    let pivot = |raw| parse_pivot_template(raw, ["", ""]);
    assert_eq!(pivot(""), Some(vec![]));
    assert!(pivot("$0:$1:${2}:$$").is_some());
    for bad in ["$1$", "$1$!", "$1$ ", "$x", "${1", "${}", "$3"] {
        assert!(pivot(bad).is_none(), "{bad}");
    }
    let pair = "([a-z]+)=([0-9]+)";
    assert!(matches!(engine(pair, "$1$"), Engine::RegexCap(_)));
    assert_run(pair, "$1$", "k=9", 1, "k$");
    assert_run(pair, "$1$!$$1", "k=9", 1, "k$!$1");

    assert_run(
        "(?P<k>[a-z]+)=([0-9]+)",
        "$$1:$0:${0}:$1:${2}:$k:${k}:$",
        "a=7",
        1,
        "$1:a=7:a=7:a:7:a:a:$",
    );
    assert_run(pair, "${01}$2", "a=7", 1, "a7");
    assert_run("a(b)", "$1$", "ab", 1, "b$");
    for bad in ["$x", "${x}", "${1", "${", "${}"] {
        assert!(rejects_template("a(b)", bad), "{bad}");
    }
}

/// Puts the replacements of a preview into the text.
fn render_preview_spans(e: &Engine, input: &[u8], found: &Found) -> Vec<u8> {
    let (mut out, mut pos) = (vec![], 0);
    for (i, sp) in found.spans.iter().enumerate() {
        out.extend_from_slice(&input[pos..sp.lo]);
        e.push_repl(input, found, i, &mut out);
        pos = sp.hi;
    }
    out.extend_from_slice(&input[pos..]);
    out
}

#[track_caller]
fn check_apply_preview_parity(
    find: &str,
    repl: &str,
    f: Flags,
    input: &str,
    max: u64,
) -> (String, u64) {
    let e = engine_with(find, repl, false, f);
    let (out, count) = replace_bytes(&e, input, max);
    let (found, diff) = preview(&e, input, max);
    assert_eq!(found.spans.len() as u64, count);
    let rebuilt = render_preview_spans(&e, input.as_bytes(), &found);
    if count == 0 {
        assert_eq!(rebuilt, input.as_bytes());
        return (input.into(), 0);
    }
    assert_eq!(rebuilt, out);
    assert!(!diff.is_empty());
    (String::from_utf8(out).unwrap(), count)
}

#[test]
fn match_order_and_empty_match_suppression_match_across_apply_preview_utf8_and_limits() {
    let f = Flags::default();
    let Engine::Regex(plain) = engine("a|abc|d", "[$0]") else {
        panic!("another engine");
    };
    assert!(plain.matcher.has_flat_dfa() && plain.choice_pike.is_some() && plain.meta.span_local);
    let Engine::RegexCap(grouped) = engine("(a|abc|d)", "[$1]") else {
        panic!("another engine");
    };
    assert!(grouped.matcher.has_flat_dfa() && grouped.meta.span_local);
    let bounded = engine(r"\b(a|abc|d)", "[$1]");
    assert!(matches!(bounded, Engine::RegexCap(r) if !r.meta.span_local));

    // A shorter match can win by priority; the scan goes on right behind it.
    #[track_caller]
    fn check(find: &str, repl: &str, f: Flags, input: &str, count: u64, want: &str) {
        let got = check_apply_preview_parity(find, repl, f, input, 0);
        assert_eq!(got, (want.into(), count));
    }
    let joined = "[a]bc [d] [a]bc [d]";
    check("a|abc|d", "[$0]", f, "abc d abc d", 4, joined);
    check("(a|abc|d)", "[$1]", f, "abc d abc d", 4, joined);
    check("a|abc|bcd", "[$0]", f, "abcd", 2, "[a][bcd]");
    check("(a|abc|bcd)", "[$1]", f, "abcd", 2, "[a][bcd]");
    let words = "[a]bc [d] xabc [a]";
    check(r"\b(a|abc|d)", "[$1]", f, "abc d xabc a", 3, words);
    check("^(a|ab)", "[$1]", f, "ab\nab\n", 2, "[a]b\n[a]b\n");
    let single = flags("e");
    check("^(a|ab)", "[$1]", single, "ab\nab\n", 1, "[a]b\nab\n");

    let same = |(a, b): (&str, &str), (c, d): (&str, &str), input: &str, max| {
        let x = check_apply_preview_parity(a, b, f, input, max);
        assert_eq!(x, check_apply_preview_parity(c, d, f, input, max));
        x.1
    };
    for sample in ["", "a", "ba", "bab", "a\nb\n", "é", "aé", "aéb"] {
        same(("(|a)", "[$0]"), ("(|a)", "[$1]"), sample, 0);
        same(("a*", "X$0"), ("(a*)", "X$1"), sample, 0);
    }
    check("(a*)", "X", f, "aé", 2, "XéX");

    for max in [1, 2, 3] {
        let (plain, grouped) = (("a|abc|d", "[$0]"), ("(a|abc|d)", "[$1]"));
        assert_eq!(same(plain, grouped, "abc d abc d", max), max);
        let (plain, grouped) = (("(|a)", "[$0]"), ("(|a)", "[$1]"));
        assert_eq!(same(plain, grouped, "ba", max), max);
    }

    // The cursor finds the same matches with the DFA and with the Pike VM after a shorter one.
    let sample = b"abc d abcd";
    let mut spans = vec![];
    let sc = &mut heme_regex::Scratch::new();
    find_dfa_spans_into(&grouped.matcher, sample, 0, sc, &mut spans);
    let [local, global] = [true, false].map(|span_local| {
        let (mut st, mut work) = (DfaResync::default(), grouped.pike.work());
        std::iter::from_fn(|| {
            let (m, pike) = (&grouped.matcher, &grouped.pike);
            st.next_capture(m, &spans, span_local, pike, &mut work, sample)
        })
        .map(|(sp, _)| sp)
        .collect::<Vec<_>>()
    });
    assert_eq!(local.len(), 4);
    assert_eq!(local, global);

    let digits = check_apply_preview_parity("[0-9]+", "N", f, "a1 b22 c333 d4", 2);
    assert_eq!(digits, ("aN bN c333 d4".into(), 2));
    let names = check_apply_preview_parity("[a-z0-9_-]+", "W", f, "a1! b_2? c-3.", 2);
    assert_eq!(names, ("W! W? c-3.".into(), 2));
}

#[test]
fn compile_cap_template_validates_once_propagates_failures_explicitly_and_matches_blood() {
    let find = "(?P<k>[a-z]+)=([0-9]+)";
    let m = Matcher::compile(find, Default::default()).unwrap();
    let names = m.capture_names();
    let (range, name) = (
        "capture group index out of range",
        "unknown capture group name",
    );
    let (empty, open) = (
        "empty `${}` capture reference",
        "unclosed `${` capture reference",
    );
    for (raw, why, from, to) in [
        ("$3", range, 0, 2),
        ("${3}", range, 0, 4),
        ("$missing", name, 0, 8),
        ("${missing}", name, 0, 10),
        ("${}", empty, 0, 3),
        ("${1", open, 0, 3),
        ("${", open, 0, 2),
        ("${a-b}", open, 0, 6),
        ("$1foo", name, 0, 5),
        ("ok ${bad} tail", name, 3, 9),
        ("$9999999999999999999999999", name, 0, 26),
        ("${2000000}", range, 0, 10),
    ] {
        let e = compile_cap_template(raw, &m).unwrap_err();
        assert_eq!(validate_template(raw, names, names.len()), Err(e.clone()));
        let want = (format!("{why} in replacement template"), from, to);
        assert_eq!((e.why, e.from, e.to), want, "{raw}");
        assert!(rejects_template("(?P<k>[a-z]+)=([0-9]+)", raw));
    }

    let parts = compile_cap_template("$$[$0|${0}|$1|${01}|$k|${k}|$2|$!]$", &m);
    assert_eq!(parts.unwrap().len(), 15);
    let (find, repl) = ("(?P<k>[a-z]+)=([0-9]+)", "[$k:${01}:$2:$$:$]");
    assert!(matches!(engine(find, repl), Engine::RegexCap(_)));
    assert_run(find, repl, "a=1 b=22", 2, "[a:a:1:$:$] [b:b:22:$:$]");
    assert_run("a=1", "[$0:$$:$]", "a=1", 1, "[a=1:$:$]");
    let literal = run_fixed("a=1", "$missing", "a=1", true, Flags::default(), 0);
    assert_eq!(literal, ("$missing".into(), 1));
}

#[test]
fn litchain_rejects_lead_in_class_quadratic_patterns_and_keeps_fixed_ci_ks_fallback() {
    for (find, repl) in [
        ("a([a]+)b", "[$1]"),
        ("foo([a-z]+);", "[$1]"),
        ("a:([a-z]+):([a-z:]+);", "[$1:$2]"),
    ] {
        assert!(!matches!(engine(find, repl), Engine::LitChain(_)), "{find}");
    }
    let user = "user=([a-z]+);";
    assert!(matches!(engine(user, "[$1]"), Engine::LitChain(_)));
    let users = "user=alice; user=bob;";
    assert_run(user, "[$1]", users, 2, "[alice] [bob]");
    let many = "a".repeat(65536);
    assert_eq!(run_str("a([a]+)b", "X", &many, 0).1, 0);
    // The Kelvin sign folds to `k`.
    let text = "xx \u{212a}ernel yy KERNEL";
    let folded = run_fixed("kernel", "K", text, true, flags("i"), 0);
    assert_eq!(folded, ("xx K yy K".into(), 2));
}

/// One step of `e` over `input`: count, whether a new text was written, bytes used, and the text.
fn one_step(
    e: &Engine,
    input: &mut Buf,
    eof: bool,
    max: u64,
    work: &mut Scratch,
) -> (u64, bool, usize, String) {
    let (r, text) = step(e, input, eof, max, work);
    let text = String::from_utf8(text).unwrap();
    (r.count, r.used_out, r.consumed, text)
}

#[test]
fn named_pivot_and_litchain_pivot_ascii_unicode_fallback_line_lit_and_ci_regex_fast_paths() {
    // Named groups in both spellings; a name used twice is refused.
    let pair = "(?P<k>[a-z]+)=(?<v>[0-9]+)";
    assert!(matches!(engine(pair, "${v}:$k"), Engine::PivotPair(_)));
    assert_run(pair, "${v}:$k", "a=1 bb=22", 2, "1:a 22:bb");
    assert!(rejects_regex("(?P<k>[a-z]+)=(?P<k>[0-9]+)", "$k"));
    let chain = "uid=(?P<id>[0-9]+):(?<tag>[a-z]+)";
    assert!(matches!(engine(chain, "${tag}-$id"), Engine::LitChain(_)));
    assert_run(chain, "${tag}-$id", "uid=7:ok", 1, "ok-7");
    assert!(rejects_regex("uid=(?P<a>[0-9]+):(?P<a>[a-z]+)", "$a"));

    // `\w` and `\d` use the pivot for ASCII text and the regex for the rest.
    let (find, repl) = (r"(?P<k>\w+)=(\d+)", "$2:${k}");
    let e = engine(find, repl);
    assert!(matches!(e, Engine::PivotAscii(..)));
    let capped = run_str(find, repl, "foo=12 bar=34", 1);
    assert_eq!(capped, ("12:foo bar=34".into(), 1));
    let unicode = "café=42 x=\u{667}";
    assert_run(find, repl, unicode, 2, "42:café \u{667}:x");
    let want = (b"\xff9:a\xfe".to_vec(), 1);
    assert_eq!(replace_bytes(&e, b"\xffa=9\xfe", 0), want);
    for (max, line) in [(1, "12:foo bar=34"), (0, "12:foo 34:bar")] {
        let (found, diff) = preview(&e, "foo=12 bar=34\n", max);
        assert!(found.spans.len() == if max == 1 { 1 } else { 2 });
        assert!(found.caps.is_empty());
        assert!(diff.contains(&format!("-foo=12 bar=34\n+{line}\n")));
    }
    let (found, diff) = preview(&e, "café=42\n", 0);
    assert_eq!((found.spans.len(), found.caps.len()), (1, 1));
    assert!(diff.contains("+42:café\n"));

    // `--` before `]` means something else to the regex parser.
    for find in [
        r"([a-z--]+)=(\d+)",
        r"([\wa-z--]+)=(\d+)",
        "([a-z--]+)=([0-9]+)",
    ] {
        assert!(
            matches!(engine(find, "$2:$1"), Engine::RegexCap(_)),
            "{find}"
        );
    }
    let text = "a-=1 a=1";
    assert_run(r"([a-z--]+)=(\d+)", "$2:$1", text, 1, "a-=1 1:a");
    let text = "a-=1 a=1 café";
    assert_run(r"([\wa-z--]+)=(\d+)", "$2:$1", text, 1, "a-=1 1:a café");

    // The choice between pivot and regex is made for each chunk.
    let mut work = Scratch::default();
    let mut input = buf("a=1\ncaf");
    let got = one_step(&e, &mut input, false, 0, &mut work);
    assert_eq!(got, (1, true, 4, "1:a\n".into()));
    input.consume(4);
    input.push("é=42\nb=2".as_bytes());
    let len = input.len();
    let got = one_step(&e, &mut input, true, 0, &mut work);
    assert_eq!(got, (2, true, len, "42:café\n2:b".into()));
    let swap = engine(r"(\w+)=(\d+)", "$1:$2");
    assert!(matches!(swap, Engine::PivotAscii(..)));
    let got = one_step(&swap, &mut buf("a=1\nb=2"), false, 0, &mut work);
    assert_eq!(got, (1, false, 4, "a:1\n".into()));

    // Literals at line edges.
    assert!(matches!(engine("^ERR", "E"), Engine::LineLit(_)));
    let single = engine_with("^ERR", "E", false, flags("e"));
    assert!(matches!(single, Engine::Regex(_)));
    for find in ["^", "$", "^$"] {
        assert!(!matches!(engine(find, "E"), Engine::LineLit(_)), "{find}");
    }
    let text = "ERR a\nxERR\nERR";
    assert_run("^ERR", "[$0]", text, 2, "[ERR] a\nxERR\n[ERR]");
    let text = "aEND\nbENDx\ncEND";
    assert_run("END$", "FIN", text, 2, "aFIN\nbENDx\ncFIN");
    let text = "ok\nok!\n!ok\nok";
    assert_run("^ok$", "YES", text, 2, "YES\nok!\n!ok\nYES");
    assert_run("^a$", "b", "a\r\na\n", 1, "a\r\nb\n");
    let e = engine("^ERR", "WRN");
    let mut input = buf("ERR 1\nER");
    let got = one_step(&e, &mut input, false, 0, &mut work);
    assert_eq!(got, (1, false, 6, "WRN 1\n".into()));
    input.consume(6);
    input.push(b"R 2\nxERR");
    let got = one_step(&e, &mut input, true, 0, &mut work);
    assert_eq!(got, (1, false, 10, "WRN 2\nxERR".into()));
    let e = engine("END$", "F");
    let mut input = buf("aEND\nbEN");
    let got = one_step(&e, &mut input, false, 0, &mut work);
    assert_eq!(got, (1, true, 5, "aF\n".into()));
    input.consume(5);
    input.push(b"D");
    let got = one_step(&e, &mut input, true, 0, &mut work);
    assert_eq!(got, (1, true, 4, "bF".into()));

    // Literals without case, also between word boundaries.
    let folded = |find, repl| engine_with(find, repl, false, flags("i"));
    assert!(matches!(folded("status", "ST"), Engine::FixedCi { .. }));
    assert!(matches!(folded("status", "$0"), Engine::Regex(_)));
    let status = folded(r"\bstatus\b", "X");
    let cat = folded(r"\bcat\b", "X");
    for e in [&folded(r"\bfoo\b", "X"), &status, &cat] {
        assert!(matches!(e, Engine::FixedCi { .. }));
    }
    let want = (b"\xffX\xfe".to_vec(), 1);
    assert_eq!(replace_bytes(&cat, b"\xffcat\xfe", 0), want);
    assert_eq!(replace_bytes(&status, b"abc\x80status", 0).1, 0);
    assert_eq!(replace_bytes(&status, b"abc\x80status\xc5\xbf", 0).1, 0);
    let want = (b"abc\x80status X".to_vec(), 1);
    let text = b"abc\x80status \xc5\xbftatus";
    assert_eq!(replace_bytes(&status, text, 0), want);
    let i = flags("i");
    let text = "café Status STATUS \u{17f}tatus";
    let got = run_fixed("status", "ST", text, false, i, 0);
    assert_eq!(got, ("café ST ST ST".into(), 3));
    let got = run_fixed("a", "Z", "AbAéa", false, i, 0);
    assert_eq!(got, ("ZbZéZ".into(), 3));
    for (text, want) in [
        ("café — 東京".as_bytes(), false),
        ("x\u{17f}y".as_bytes(), true),
        ("x\u{212a}y".as_bytes(), true),
        (b"\xc5\x80", false),
        (b"\xe2\x84\x00", false),
        (b"\xe2\xc5\xbf", true),
        (b"\xc5\xe2\x84\xaa", true),
        (b"abc\xc5", false),
        (b"abc\xe2\x84", false),
    ] {
        assert_eq!(has_ks_utf8(text), want, "{text:?}");
    }
    let text = ";abcde;g01234567abcdefgh01;345670123456789abcdef0123456789abcdef012345";
    let got = run_fixed(";", "", text, true, Flags::default(), 0);
    assert_eq!(got, (text.replace(';', ""), 3));

    // One letter in place: bytes that differ from it in other bits stay.
    let e = engine_with("a", "Z", true, i);
    let mut text =
        b"aA0123456789@[`{!aA0123456789bcdefaA0123456789bcdefaA0123456789bcdef\x81aA".to_vec();
    assert_eq!(e.try_patch_in_place(&mut text, 0), Some(10));
    let want = b"ZZ0123456789@[`{!ZZ0123456789bcdefZZ0123456789bcdefZZ0123456789bcdef\x81ZZ";
    assert_eq!(text, want);

    // A limit on whole words without case.
    let e = engine_with("status", "STATE_", true, flags("iw"));
    let mut input = buf("Statusx STATUS status\nstatus");
    let got = one_step(&e, &mut input, false, 1, &mut work);
    assert_eq!(got, (1, false, 22, "Statusx STATE_ status\n".into()));
    let e = engine_with("foo", "BAR", true, flags("iw"));
    let got = one_step(&e, &mut buf("foox FOO foo"), true, 1, &mut work);
    assert_eq!(got, (1, false, 12, "foox BAR foo".into()));
}
