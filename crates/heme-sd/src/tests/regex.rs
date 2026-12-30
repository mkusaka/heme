//! `apps/blood-sd/regex_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_class::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_literal::*;
#[allow(unused_imports)]
use crate::tests_pivot::*;
#[allow(unused_imports)]
use crate::tests_preview::*;
#[allow(unused_imports)]
use crate::tests_sd::*;
#[allow(unused_imports)]
use crate::tests_stream::*;

pub(crate) fn replace_bytes(engine: &Engine, input: &[u8], max_repl: u64, mode: WorkMode) -> ReplaceOut {
let mut sc: ReplaceScratch = ReplaceScratch::for_engine(engine);
replace_bytes_scratch(engine, input, max_repl, mode, &mut sc)
}

#[test]
fn regex_replace_with_word_boundaries_b_and_b() {
rt::testing::check(|| {
let (s1, c1) = run_str("\\bcat\\b", "dog", "cat scatter bobcat cat!", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 2 && s1 == "dog scatter bobcat dog!");
let (s2, c2) = run_str("\\Bcat\\B", "X", "cat scatter bobcat", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c2 == 1 && s2 == "cat sXter bobcat");
let (s3, c3) = run_str("[0-9]{4}-[0-9]{2}", "DATE", "on 2026-12 and 2027-01!", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c3 == 2 && s3 == "on DATE and DATE!");
Ok(())
});
}

#[test]
fn regex_replacement_supports_0_0_bare_and_rejects_missing_malformed_captures() {
rt::testing::check(|| {
let (s1, c1) = run_str("[a-z]+", "[$0]", "hi 42 bye", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 2 && s1 == "[hi] 42 [bye]");
let (s2, c2) = run_str("[a-z]+", "${0}x", "hi bye", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c2 == 2 && s2 == "hix byex");
let (s3, c3) = run_str("usd", "$$100", "pay usd now", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c3 == 1 && s3 == "pay $100 now");
let (s4, c4) = run_str("tag", "$ ", "tag!", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c4 == 1 && s4 == "$ !");
let (s5, c5) = run_str("tag", "end$", "tag!", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c5 == 1 && s5 == "end$!");
// Non-capture regex templates keep the fast flat-DFA Engine.Regex path.
assert!(matches!(compile_engine("[a-z]+", "[$0]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::Regex { .. }));
assert!(matches!(compile_engine("foo", "[$0]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::Fixed { .. }));
let bads: [Str; 8] = [Str::lit("$1"), Str::lit("${1}"), Str::lit("$01"), Str::lit("$name"), Str::lit("${name}"), Str::lit("$0x"), Str::lit("${0"), Str::lit("${}")];
for tok in bads.iter() {
assert!(rejects_template("foo", tok));
}
assert!(rejects_template("(foo)", "$2"));
assert!(rejects_template("(?P<k>foo)", "${other}"));
Ok(())
});
}

#[test]
fn regex_replacements_decode_escapes_once_before_expanding_captures() {
rt::testing::check(|| {
let (lines, count) = run_str(", ", r"\n", "a, b, c\n", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert_eq!(count, 2);
assert_eq!(&*lines, "a\nb\nc\n");
let (escaped, _) = run_str("x", r"π\r\t\\n\\", "x", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert_eq!(&*escaped, "π\r\t\\n\\");
let (slash_newline, _) = run_str("x", r"\\\n", "x", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert_eq!(&*slash_newline, "\\\n");
let (quoted, _) = run_str("x", r#"\'\""#, "x", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert_eq!(&*quoted, "'\"");
let (dollars, _) = run_str("(x)", r"\x241\x24\x24", "x", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert_eq!(&*dollars, r"x$");
let (captures, _) = run_str("(?P<word>.+)", r"$1\t${word}\n$$", r"\n", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert_eq!(&*captures, "\\n\t\\n\n$");
Ok(())
});
}

#[test]
fn an_invalid_escape_keeps_all_backslashes_but_still_expands_captures() {
rt::testing::check(|| {
let (unknown, _) = run_str("(x)", r"\n\q$1$$", "x", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert_eq!(&*unknown, r"\n\qx$");
let (dollar, _) = run_str("(x)", r"\$1", "x", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert_eq!(&*dollar, r"\x");
for &raw in [r"\t\", r"\n\0", r"\n\4", r"\n\08", r"\n\x4", r"\n\u03C", r"\n\xGG", r"\n\u00GG", r"\n\xaπ", r"\n\xπa", r"\n\u03π", r"\x+A", r"\u+041", r"\n\x+A", r"\n\u+041", r"\n\x-A", r"\n\u-041", r"\n\x+0", r"\n\u+000", r"\n\x A", r"\n\x_A", r"\n\u00_1", r"\n\xA+", r"\n\uD800", r"\n\uDFFF"].iter() {
let (out, _) = run_str("x", raw, "x", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert_eq!(&*out, AsRef::<str>::as_ref(&raw));
}
Ok(())
});
}

#[test]
fn fixed_strings_preserve_backslashes_and_dollars() {
rt::testing::check(|| {
{
let _layer_3 = rt::sys::SystemFs::provide();
let _layer_4 = rt::sys::SystemStdio::provide();

let (code, out, _) = run_cap(&vec![Str::lit("-F"), Str::lit("x"), Str::from(r"\n\\$1$$")], b"x");
assert_eq!(code, 0);
assert_eq!(&*out, r"\n\\$1$$");
Ok(())
}
});
}

#[test]
fn numeric_replacement_escapes_produce_unicode_scalars() {
rt::testing::check(|| {
let (text, _) = run_str("x", r"\xE9\u03C0\101\40\b\f", "x", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert_eq!(&*text, "éπA \u{8}\u{c}");
let (octal, _) = run_str("x", r"\00\128\12π\1019\401\12", "x", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert_eq!(&*octal, "\u{0}\n8\nπA9 1\n");
let (bounds, _) = run_str("x", r"\x00\x0a\xff\u0000\u03c0\uD7FF\uE000\uFFFF", "x", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert_eq!(&*bounds, "\u{0}\nÿ\u{0}π\u{d7ff}\u{e000}\u{ffff}");
Ok(())
});
}

#[test]
fn nul_bytes_are_preserved_verbatim_and_expanding_regex_replacement_computes_exact_size() {
rt::testing::check(|| {
let raw: Bytes = vec![97, 0, 102, 111, 111, 0, 98];
let ef: Engine = compile_engine("foo", "XYZ123", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let rf: ReplaceOut = replace_bytes(&ef, &raw, 0, WorkMode::Apply);
let want: Bytes = vec![97, 0, 88, 89, 90, 49, 50, 51, 0, 98];
assert!(rf.count == 1 && &rf.bytes == &want);
let (s, c) = run_str("[a-z]+", "[$0=$0=$0]", "ab cd", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c == 2 && s == "[ab=ab=ab] [cd=cd=cd]");
Ok(())
});
}

#[test]
fn default_multiline_m_matches_and_per_line_and_honors_f_m_f_e_f_s() {
rt::testing::check(|| {
let (s1, c1) = run_str("^TODO", "DONE", "TODO: one\nTODO: two\n", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 2 && s1 == "DONE: one\nDONE: two\n");
let (s2, c2) = run_str("(one|two)$", "[$1]", "TODO: one\nTODO: two\n", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c2 == 2 && s2 == "TODO: [one]\nTODO: [two]\n");
let fe: Flags = parse_flags(&vec![Str::lit("e")])?;
assert!(!fe.multiline);
let (s3, c3) = run_str("^TODO", "DONE", "TODO: one\nTODO: two\n", false, fe, 0)?;
assert!(c3 == 1 && s3 == "DONE: one\nTODO: two\n");
let fem: Flags = parse_flags(&vec![Str::lit("e"), Str::lit("m")])?;
assert!(fem.multiline);
let (s4, c4) = run_str("^TODO", "DONE", "TODO: one\nTODO: two\n", false, fem, 0)?;
assert!(c4 == 2 && s4 == "DONE: one\nDONE: two\n");
// Without -f s, `.` does not cross `\n`; with `-f s`, `.` matches `\n` while keeping `(?m)`.
let (s5, c5) = run_str("^A.*B$", "X", "A\nB\n", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c5 == 0 && s5 == "A\nB\n");
let fs: Flags = parse_flags(&vec![Str::lit("s")])?;
assert!(fs.multiline && fs.dot_all);
let (s6, c6) = run_str("^A.*B$", "X", "hdr\nA\nB\nftr\n", false, fs, 0)?;
assert!(c6 == 1 && s6 == "hdr\nX\nftr\n");
// Inline (?-m) still overrides default (?m).
let (s7, c7) = run_str("(?-m)^TODO", "DONE", "TODO: one\nTODO: two\n", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c7 == 1 && s7 == "DONE: one\nTODO: two\n");
{
let _layer_5 = rt::sys::SystemEnv::provide();
let _layer_6 = rt::sys::SystemFs::provide();
let _layer_7 = rt::sys::SystemStdio::provide();

let dir: Str = make_scratch("multiline")?;
let tf: Str = rt::text(&[&dir, &"/todo.txt"]);
write_raw(&tf, b"TODO: one\nTODO: two\n")?;
let (rc, out, err) = run_cap(&vec![Str::lit("^TODO"), Str::lit("DONE"), tf.clone()], b"");
assert!(rc == 0 && out == "" && err == "");
assert_eq!(&*bytes_str(&read_raw(&tf)?), "DONE: one\nDONE: two\n");
let (rc_s, out_s, err_s) = run_cap(&vec![Str::lit("-f"), Str::lit("s"), Str::lit("DONE.*two"), Str::lit("ALL"), Str::lit("--stdin")], b"DONE: one\nDONE: two\n");
assert!(rc_s == 0 && err_s == "" && out_s == "ALL\n");
cleanup(&tf);
cleanup(&dir);
Ok(())
}
});
}

#[test]
fn numbered_and_named_capture_replacements_support_n_p_preview_optional_groups_and_invalid_utf_8() {
rt::testing::check(|| {
let (s1, c1) = run_str("(\\w+)=(\\d+)", "$2:$1", "a=1 b=22", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 2 && s1 == "1:a 22:b");
let (s2, c2) = run_str("(?P<k>\\w+)=(\\d+)", "$2:${k}", "foo=42 bar=7", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c2 == 2 && s2 == "42:foo 7:bar");
let (s3, c3) = run_str("(?<first>[a-z]+)-(?<second>[0-9]+)", "${second}_$first($0)$$", "ab-9 cd-10", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c3 == 2 && s3 == "9_ab(ab-9)$ 10_cd(cd-10)$");
// Unmatched optional group expands to empty string.
let (s4, c4) = run_str("(a)|(b)", "[$1|$2]", "ab", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c4 == 2 && s4 == "[a|][|b]");
// -n caps via Matcher.captures_at without scanning extra matches.
let (s5, c5) = run_str("(?P<k>\\w+)=(\\d+)", "$2:${k}", "x=1 y=2 z=3", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 2)?;
assert!(c5 == 2 && s5 == "1:x 2:y z=3");
// -p preview expands captures in diff hunks.
let eng: Engine = compile_engine("(?P<k>\\w{1,})=(\\d+)", "$2:${k}", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(matches!(eng, Engine::RegexCap { .. }));
let ReplaceOut { spans, caps, count, .. } = replace_bytes(&eng, b"foo=42\n", 0, WorkMode::Preview);
assert_eq!(count, 1);
let mut diff_b: Bytes = Bytes::new();
append_preview(&mut diff_b, "cfg.txt", b"foo=42\n", &spans, &caps, &eng);
assert!(bytes_str(&diff_b).contains("-foo=42\n+42:foo\n"));
// Invalid UTF-8 bytes stay verbatim on capture fallback.
let raw: Bytes = vec![255, 97, 61, 49, 254];
let r: ReplaceOut = replace_bytes(&eng, &raw, 0, WorkMode::Apply);
let want: Bytes = vec![255, 49, 58, 97, 254];
assert!(r.count == 1 && &r.bytes == &want);
// HELP documents numbered and named capture syntax.
{
let _layer_8 = rt::sys::SystemFs::provide();
let _layer_9 = rt::sys::SystemStdio::provide();

let (ch, oh, _) = run_cap(&vec![Str::lit("--help")], b"");
assert!(ch == 0 && oh.contains("$1, ${1}") && oh.contains("$name, ${name}"));
Ok(())
}
});
}

#[test]
fn lazy_quantifier_replacement_matches_shortest_spans() {
rt::testing::check(|| {
let (s1, c1) = run_str("\".*?\"", "Q", "\"a\" and \"b\" and \"c\"", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 3 && s1 == "Q and Q and Q");
let (s2, c2) = run_str("\"(.*?)\"", "[$1]", "\"hello\" + \"world\"", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c2 == 2 && s2 == "[hello] + [world]");
let (s3, c3) = run_str("(?U)<(.*)>", "($1)", "<i>x</i>", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c3 == 2 && s3 == "(i)x(/i)");
Ok(())
});
}

#[test]
fn unicode_script_p_greek_replacement_works_with_literals_and_captures() {
rt::testing::check(|| {
let (s1, c1) = run_str("\\p{Greek}+", "[$0]", "hi αβγ and Σωκράτης!", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 2 && s1 == "hi [αβγ] and [Σωκράτης]!");
let (s2, c2) = run_str("(?P<g>\\p{Greek}+)=(\\d+)", "$2:${g}", "αβ=7 γ=99", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c2 == 2 && s2 == "7:αβ 99:γ");
Ok(())
});
}

#[test]
fn dfa_prefiltered_capture_replacement_preserves_leftmost_first_alternation_and_lead_fallback() {
rt::testing::check(|| {
let (s1, c1) = run_str("(a|aa)", "[$1]", "aaa", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 3 && s1 == "[a][a][a]");
let (s2, c2) = run_str("(foo|foobar)", "[$1]", "foobar foo foobar", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c2 == 3 && s2 == "[foo]bar [foo] [foo]bar");
let (s3, c3) = run_str("(a|aa)", "[$1]", "aaaa", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 2)?;
assert!(c3 == 2 && s3 == "[a][a]aa");
let (s4, c4) = run_str("tag_([a-z]+?)=([0-9]+?);", "$1:$2 ", "pad tag_x=1; tag_ab=42; end", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c4 == 2 && s4 == "pad x:1  ab:42  end");
Ok(())
});
}

#[test]
fn leftmost_first_alternation_parity_between_no_capture_and_capture_regexes_including_a_and_cross_span_resync() {
rt::testing::check(|| {
let (s1, c1) = run_str("foo|foobar", "[$0]", "foobarbaz", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
let (s2, c2) = run_str("(foo|foobar)", "[$1]", "foobarbaz", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 1 && c2 == 1 && s1 == "[foo]barbaz" && s2 == "[foo]barbaz");
let (s3, c3) = run_str("a|abc|bcd", "[$0]", "abcd", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
let (s4, c4) = run_str("(a|abc|bcd)", "[$1]", "abcd", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c3 == 2 && c4 == 2 && s3 == "[a][bcd]" && s4 == "[a][bcd]");
// Trailing empty match after shorter leftmost-first empty win must not be dropped.
let (s5, c5) = run_str("(|a)", "[$0]", "ba", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
let (s6, c6) = run_str("(|a)", "[$1]", "ba", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c5 == 3 && c6 == 3 && s5 == "[]b[]a[]" && s6 == "[]b[]a[]");
// Empty match suppression after non-empty match must agree across DFA and Pike paths.
let (s7, c7) = run_str("(a*)", "X$1", "bab", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
let (s8, c8) = run_str("(?m)(a*)", "X$1", "bab", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c7 == 3 && c8 == 3 && s7 == "XbXabX" && s8 == "XbXabX");
// Leading-zero group index parses without overflow and rejects absurd numbers.
assert!(rejects_template("(a)", "$9999999999999999999999999"));
let (s9, c9) = run_str("(a)", "${01}", "a", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c9 == 1 && s9 == "a");
Ok(())
});
}

#[test]
fn word_start_end_escapes_stay_context_sensitive_across_regex_and_capture_streaming_and_classrange_handles_64b_spans() {
rt::testing::check(|| {
let e1: Engine = compile_engine("\\<foo", "X", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let r1: ReplaceOut = replace_bytes(&e1, b"foofoo", 0, WorkMode::Apply);
assert!(r1.count == 1 && bytes_str(&r1.bytes) == "Xfoo");
let p1: ReplaceOut = replace_bytes(&e1, b"foofoo", 0, WorkMode::Preview);
assert_eq!(p1.count, 1);
let e2: Engine = compile_engine("(\\<foo)", "[$1]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let r2: ReplaceOut = replace_bytes(&e2, b"foofoo", 0, WorkMode::Apply);
assert!(r2.count == 1 && bytes_str(&r2.bytes) == "[foo]foo");
let e3: Engine = compile_engine("(foob)\\>|(foob)", "[$1:$2]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let r3: ReplaceOut = replace_bytes(&e3, b"foobar", 0, WorkMode::Apply);
assert!(r3.count == 1 && bytes_str(&r3.bytes) == "[:foob]ar");
let mut buf: Bytes = Bytes::new();
for _i in 0u64..60 {
rt::push_byte(&mut buf, b'a');
}
for _i in 0u64..10 {
rt::push_byte(&mut buf, b'5');
}
rt::push_bytes(&mut buf, "b99c".as_bytes());
let e4: Engine = compile_engine("[0-9]+", "N", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let r4: ReplaceOut = replace_bytes(&e4, &buf, 1, WorkMode::Apply);
assert!(r4.count == 1 && r4.bytes.len() == 65);
let r4_all: ReplaceOut = replace_bytes(&e4, &buf, 0, WorkMode::Apply);
assert!(r4_all.count == 2 && bytes_str(&r4_all.bytes).ends_with("NbNc"));
let p4: ReplaceOut = replace_bytes(&e4, &buf, 0, WorkMode::Preview);
assert_eq!(p4.count, 2);
let e5: Engine = compile_engine("x([0-9]*)y", "[$0:$1]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let r5: ReplaceOut = replace_bytes(&e5, b"xy x12y", 0, WorkMode::Apply);
assert!(r5.count == 2 && bytes_str(&r5.bytes) == "[xy:] [x12y:12]");
Ok(())
});
}

pub(crate) fn sd_warm_replace_regex(matcher: &heme_regex::Matcher, choice_pike: &Option<heme_regex::Pike>, span_local: bool, template: &Vec<ReplPart>, input: &[u8], sc: &mut ReplaceScratch, out: &mut Bytes) -> u64 {
let _budget = AllocBudget::new(0);
replace_regex_into(matcher, choice_pike, span_local, template, input, 0, sc, out)
}

#[test]
fn reused_replacescratch_handles_repeated_lines_empty_no_match_lines_zero_width_matches_and_captures() {
rt::testing::check(|| {
let mut out: Bytes = Bytes::with_capacity(256);
// Non-span_local word-boundary flat DFA (exercises find_all_bytes_into_scratch).
let e_wb: Engine = compile_engine("\\bfoo[0-9]", "BAR", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let mut sc: ReplaceScratch = ReplaceScratch::for_engine(&e_wb);
if let Engine::Regex { matcher, choice_pike, template, meta } = &e_wb {
assert!(!meta.span_local);
let c1: u64 = replace_regex_into(matcher, choice_pike, meta.span_local, template, b"foo1 xfoo2 foo3 foo4", 0, &mut sc, &mut out);
assert!(c1 == 3 && bytes_str(&out) == "BAR xfoo2 BAR BAR");
// Warm repeated call with no matches leaves `out` untouched and allocates zero heap blocks.
let c2: u64 = sd_warm_replace_regex(matcher, choice_pike, meta.span_local, template, b"no hits here", &mut sc, &mut out);
assert!(c2 == 0 && bytes_str(&out) == "BAR xfoo2 BAR BAR");
let c3: u64 = sd_warm_replace_regex(matcher, choice_pike, meta.span_local, template, b"", &mut sc, &mut out);
assert!(c3 == 0 && bytes_str(&out) == "BAR xfoo2 BAR BAR");
let c4: u64 = sd_warm_replace_regex(matcher, choice_pike, meta.span_local, template, b"foo9", &mut sc, &mut out);
assert!(c4 == 1 && bytes_str(&out) == "BAR");
} else {
assert!(false);
}
// span_local flat DFA (exercises find_bytes_at streaming loop without slice rebasing).
let e_sl: Engine = compile_engine("[a-z]+=[0-9]+", "KV", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
if let Engine::Regex { matcher, choice_pike, template, meta } = &e_sl {
assert!(meta.span_local);
let c1: u64 = replace_regex_into(matcher, choice_pike, meta.span_local, template, b"a=1 b=22", 0, &mut sc, &mut out);
assert!(c1 == 2 && bytes_str(&out) == "KV KV");
let c2: u64 = replace_regex_into(matcher, choice_pike, meta.span_local, template, b"", 0, &mut sc, &mut out);
assert_eq!(c2, 0);
let c3: u64 = replace_regex_into(matcher, choice_pike, meta.span_local, template, b"plain", 0, &mut sc, &mut out);
assert_eq!(c3, 0);
let c4: u64 = replace_regex_into(matcher, choice_pike, meta.span_local, template, b"k=9", 0, &mut sc, &mut out);
assert!(c4 == 1 && bytes_str(&out) == "KV");
} else {
assert!(false);
}
// Choice alternation (exercises collect_choice_spans_into + find_bytes_at resync).
let e_ch: Engine = compile_engine("a|ab", "X", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
if let Engine::Regex { matcher, choice_pike, template, meta } = &e_ch {
let c1: u64 = replace_regex_into(matcher, choice_pike, meta.span_local, template, b"abaab", 0, &mut sc, &mut out);
assert!(c1 == 3 && bytes_str(&out) == "XbXXb");
let c2: u64 = replace_regex_into(matcher, choice_pike, meta.span_local, template, b"ab", 0, &mut sc, &mut out);
assert!(c2 == 1 && bytes_str(&out) == "Xb");
} else {
assert!(false);
}
// Zero-width multiline anchor (`use_pike`, reuses regex.Scratch + Span buffer across calls).
let e_zw: Engine = compile_engine("^", ">", false, Flags { multiline: true, ignore_case: false, whole_word: false, dot_all: false })?;
if let Engine::Regex { matcher, choice_pike, template, meta } = &e_zw {
let c1: u64 = replace_regex_into(matcher, choice_pike, meta.span_local, template, b"a\nb", 0, &mut sc, &mut out);
assert!(c1 == 2 && bytes_str(&out) == ">a\n>b");
let c2: u64 = replace_regex_into(matcher, choice_pike, meta.span_local, template, b"", 0, &mut sc, &mut out);
assert!(c2 == 1 && bytes_str(&out) == ">");
let c3: u64 = replace_regex_into(matcher, choice_pike, meta.span_local, template, b"solo", 0, &mut sc, &mut out);
assert!(c3 == 1 && bytes_str(&out) == ">solo");
} else {
assert!(false);
}
// Captures: both non-span_local (`\b`) and span_local reusing ReplaceScratch + PikeWork.
let e_cap: Engine = compile_engine("\\b(foo)([0-9])", "$2-$1", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
if let Engine::RegexCap { matcher, pike, parts, tpl_len, lead, meta, cap1_wrap } = &e_cap {
let mut pw: heme_regex::PikeWork = pike.work();
let c1: u64 = replace_captures_into(matcher, pike, parts, *tpl_len, lead, meta.span_local, *cap1_wrap, b"foo1 xfoo2 foo3", 0, &mut pw, &mut sc, &mut out);
assert!(c1 == 2 && bytes_str(&out) == "1-foo xfoo2 3-foo");
let c2: u64 = replace_captures_into(matcher, pike, parts, *tpl_len, lead, meta.span_local, *cap1_wrap, b"xfoo9", 0, &mut pw, &mut sc, &mut out);
assert!(c2 == 0 && bytes_str(&out) == "1-foo xfoo2 3-foo");
let c3: u64 = replace_captures_into(matcher, pike, parts, *tpl_len, lead, meta.span_local, *cap1_wrap, b"", 0, &mut pw, &mut sc, &mut out);
assert_eq!(c3, 0);
let c4: u64 = replace_captures_into(matcher, pike, parts, *tpl_len, lead, meta.span_local, *cap1_wrap, b"foo7", 0, &mut pw, &mut sc, &mut out);
assert!(c4 == 1 && bytes_str(&out) == "7-foo");
} else {
assert!(false);
}
// Multi-file CLI run reusing ReplaceScratch across matching, empty, and no-match files.
{
let _layer_13 = rt::sys::SystemEnv::provide();
let _layer_14 = rt::sys::SystemFs::provide();
let _layer_15 = rt::sys::SystemStdio::provide();

let dir: Str = make_scratch("reuse_files")?;
let end_12__ = 'defer_12: {
let f1: Str = rt::text(&[&dir, &"/a.txt"]);
let f2: Str = rt::text(&[&dir, &"/b.txt"]);
let f3: Str = rt::text(&[&dir, &"/c.txt"]);
match write_raw(&f1, b"foo1 xfoo2 foo3\n") { Ok(v) => v, Err(e) => break 'defer_12 Err(e.into()) };
match write_raw(&f2, b"") { Ok(v) => v, Err(e) => break 'defer_12 Err(e.into()) };
match write_raw(&f3, b"xfoo9\nfoo4\n") { Ok(v) => v, Err(e) => break 'defer_12 Err(e.into()) };
let (code, stdout, stderr) = run_cap(&vec![Str::lit("--json"), Str::lit("\\bfoo[0-9]"), Str::lit("Z"), f1.clone(), f2.clone(), f3.clone()], b"");
assert!(code == 0 && stderr == "" && stdout.contains("\"files_changed\":2") && stdout.contains("\"replacements\":3"));
assert_eq!(&*bytes_str(&(match read_raw(&f1) { Ok(v) => v, Err(e) => break 'defer_12 Err(e.into()) })), "Z xfoo2 Z\n");
assert_eq!(&*bytes_str(&(match read_raw(&f2) { Ok(v) => v, Err(e) => break 'defer_12 Err(e.into()) })), "");
assert_eq!(&*bytes_str(&(match read_raw(&f3) { Ok(v) => v, Err(e) => break 'defer_12 Err(e.into()) })), "xfoo9\nZ\n");
Ok(())
};
let _ = rt::sys::fs::remove_tree(&dir);
end_12__
}
});
}

#[test]
fn push_cap1_wrap_spare_handles_empty_shrinking_exact_fit_capacity_growth_dirty_buffers_and_32b_bodies() {
rt::testing::check(|| {
let eng_shrink: Engine = compile_engine("tag:([a-z0-9]{1,});", "[$1]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let eng_exact: Engine = compile_engine("tag:([a-z0-9]+);", "<<$1>>>", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let eng_bare: Engine = compile_engine("tag:([a-z0-9]+);", "$1", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let eng_grow: Engine = compile_engine("tag:([a-z0-9]+);", "[[[$1]]]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let eng_empty_body: Engine = compile_engine("x([0-9]*)y", "[$1]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let eng_ref: Engine = compile_engine("(?:)tag:([a-z0-9]+);", "[$1]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(matches!(eng_ref, Engine::RegexCap { .. }));
if let Engine::RegexCap { matcher, pike, parts, tpl_len, lead, meta, cap1_wrap } = &eng_shrink {
assert!(meta.span_local && matches!(*cap1_wrap, Some(_)));
assert!(cap1_non_expanding(parts, 5));
let mut sc: ReplaceScratch = ReplaceScratch::for_engine(&compile_engine("tag:([a-z0-9]+);", "[$1]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?);
let mut pw: heme_regex::PikeWork = pike.work();
// Dirty output buffer untouched on empty and no-match inputs.
let mut out: Bytes = make_bytes("junk");
assert_eq!(replace_captures_into(matcher, pike, parts, *tpl_len, lead, meta.span_local, *cap1_wrap, b"", 0, &mut pw, &mut sc, &mut out), 0);
assert_eq!(&*bytes_str(&out), "junk");
assert_eq!(replace_captures_into(matcher, pike, parts, *tpl_len, lead, meta.span_local, *cap1_wrap, b"no tags here", 0, &mut pw, &mut sc, &mut out), 0);
assert_eq!(&*bytes_str(&out), "junk");
// Build >400B input with match at index 0, >32B body, invalid UTF-8 between matches, and match at EOF.
let mut inp: Bytes = make_bytes("tag:first; mid ");
rt::push_bytes(&mut inp, &[0xff, 0xfe]);
rt::push_bytes(&mut inp, " tag:0123456789abcdefghijklmnopqrstuvwxyz0123456789; ".as_bytes());
for _i in 0u64..80 {
rt::push_bytes(&mut inp, "pad ".as_bytes());
}
rt::push_bytes(&mut inp, "tag:last;".as_bytes());
// Start from zero-capacity buffer to verify write_spare growth.
let mut fresh: Bytes = Bytes::new();
let c1: u64 = replace_captures_into(matcher, pike, parts, *tpl_len, lead, meta.span_local, *cap1_wrap, &inp, 0, &mut pw, &mut sc, &mut fresh);
let rr: ReplaceOut = replace_bytes(&eng_ref, &inp, 0, WorkMode::Apply);
assert!(c1 == 3 && c1 == rr.count && &fresh == &rr.bytes);
// Start from tiny 4-byte dirty buffer -> grows to hold full output.
let c2: u64 = replace_captures_into(matcher, pike, parts, *tpl_len, lead, meta.span_local, *cap1_wrap, &inp, 0, &mut pw, &mut sc, &mut out);
assert!(c2 == 3 && &out == &rr.bytes);
} else {
assert!(false);
}
let r_ex: ReplaceOut = replace_bytes(&eng_exact, b"tag:a;tag:bb;", 0, WorkMode::Apply);
assert!(r_ex.count == 2 && bytes_str(&r_ex.bytes) == "<<a>>><<bb>>>");
let r_ba: ReplaceOut = replace_bytes(&eng_bare, b"tag:ok;", 0, WorkMode::Apply);
assert!(r_ba.count == 1 && bytes_str(&r_ba.bytes) == "ok");
let r_gr: ReplaceOut = replace_bytes(&eng_grow, b"tag:ok;", 0, WorkMode::Apply);
assert!(r_gr.count == 1 && bytes_str(&r_gr.bytes) == "[[[ok]]]");
let r_eb: ReplaceOut = replace_bytes(&eng_empty_body, b"xyx1yx22y", 0, WorkMode::Apply);
assert!(r_eb.count == 3 && bytes_str(&r_eb.bytes) == "[][1][22]");
Ok(())
});
}

#[test]
fn shared_template_parser_handles_escapes_numbered_named_groups_unknown_keys_and_bare_trailing_dollars() {
rt::testing::check(|| {
// parse_simple_template
let Some(empty_simple) = parse_simple_template("") else {
assert!(false);
return Ok(());
};
assert_eq!(empty_simple.len() as u64, 0);
assert!(matches!(parse_simple_template("$$"), Some(_)));
assert!(matches!(parse_simple_template("$$$$"), Some(_)));
assert!(matches!(parse_simple_template("$0"), Some(_)));
assert!(matches!(parse_simple_template("${0}"), Some(_)));
assert!(matches!(parse_simple_template("end$"), Some(_)));
assert!(matches!(parse_simple_template("$ !"), Some(_)));
assert!(matches!(parse_simple_template("$1"), None));
assert!(matches!(parse_simple_template("${1}"), None));
assert!(matches!(parse_simple_template("$x"), None));
assert!(matches!(parse_simple_template("${x}"), None));
assert!(matches!(parse_simple_template("${"), None));
assert!(matches!(parse_simple_template("${0"), None));
assert!(matches!(parse_simple_template("${}"), None));
assert!(matches!(parse_simple_template("$01"), None));
// parse_pivot_template_named disallows bare/trailing dollar (compile_engine uses RegexCap).
let Some(empty_pivot) = parse_pivot_template_named("", "", "") else {
assert!(false);
return Ok(());
};
assert_eq!(empty_pivot.len() as u64, 0);
assert!(matches!(parse_pivot_template_named("$0:$1:${2}:$$", "", ""), Some(_)));
assert!(matches!(parse_pivot_template_named("$1$", "", ""), None));
assert!(matches!(parse_pivot_template_named("$1$!", "", ""), None));
assert!(matches!(parse_pivot_template_named("$1$ ", "", ""), None));
assert!(matches!(parse_pivot_template_named("$x", "", ""), None));
assert!(matches!(parse_pivot_template_named("${1", "", ""), None));
assert!(matches!(parse_pivot_template_named("${}", "", ""), None));
assert!(matches!(parse_pivot_template_named("$3", "", ""), None));
assert!(matches!(compile_engine("([a-z]+)=([0-9]+)", "$1$", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::RegexCap { .. }));
let (ps1, pc1) = run_str("([a-z]+)=([0-9]+)", "$1$", "k=9", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(pc1 == 1 && ps1 == "k$");
let (ps2, pc2) = run_str("([a-z]+)=([0-9]+)", "$1$!$$1", "k=9", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(pc2 == 1 && ps2 == "k$!$1");
// End-to-end capture template cases: $$, $0, ${0}, $1, ${1}, ${01}, named, trailing $, bare $, unknown $x.
let (t1, c1) = run_str("(?P<k>[a-z]+)=([0-9]+)", "$$1:$0:${0}:$1:${2}:$k:${k}:$", "a=7", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 1 && t1 == "$1:a=7:a=7:a:7:a:a:$");
let (t2, c2) = run_str("([a-z]+)=([0-9]+)", "${01}$2", "a=7", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c2 == 1 && t2 == "a7");
let (t3, c3) = run_str("a(b)", "$1$", "ab", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c3 == 1 && t3 == "b$");
assert!(rejects_template("a(b)", "$x"));
assert!(rejects_template("a(b)", "${x}"));
assert!(rejects_template("a(b)", "${1"));
assert!(rejects_template("a(b)", "${"));
assert!(rejects_template("a(b)", "${}"));
Ok(())
});
}

pub(crate) fn render_preview_spans(engine: &Engine, input: &[u8], spans: &Vec<heme_regex::Span>, caps: &Vec<heme_regex::Captures>) -> Bytes {
let mut out: Bytes = Bytes::with_capacity(input.len());
let mut pos: u64 = 0;
let n: u64 = spans.len() as u64;
for i in 0u64..n {
let sp: heme_regex::Span = spans[i as usize];
rt::push_bytes(&mut out, &input[pos as usize..sp.lo as usize]);
push_engine_repl(&mut out, engine, input, sp, caps, i);
pos = sp.hi;
}
rt::push_bytes(&mut out, &input[pos as usize..input.len()]);
out
}

pub(crate) fn check_apply_preview_parity(find: &str, repl: &str, flags: Flags, input: &[u8], max_repl: u64) -> Result<(Str, u64), SdError> {
let eng: Engine = compile_engine(find, repl, false, flags)?;
let app: ReplaceOut = replace_bytes(&eng, input, max_repl, WorkMode::Apply);
let prev: ReplaceOut = replace_bytes(&eng, input, max_repl, WorkMode::Preview);
assert!(app.count == prev.count && prev.spans.len() as u64 == prev.count);
let rebuilt: Bytes = render_preview_spans(&eng, input, &prev.spans, &prev.caps);
if app.count == 0 {
assert!(&rebuilt == input);
return Ok((bytes_to_str(input).unwrap_or_else(|_| Str::lit("<invalid-utf8>")), 0));
}
assert!(&rebuilt == &app.bytes);
let mut diff_b: Bytes = Bytes::new();
append_preview(&mut diff_b, "t.txt", input, &prev.spans, &prev.caps, &eng);
assert!(!diff_b.is_empty());
Ok((bytes_str(&app.bytes), app.count))
}

#[test]
fn shared_dfa_resync_and_empty_match_suppression_match_across_apply_preview_utf_8_and_limits() {
rt::testing::check(|| {
let f_def: Flags = Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false };
let f_nom: Flags = Flags { multiline: false, ignore_case: false, whole_word: false, dot_all: false };
// Confirm flat-DFA choice and capture engines exercise span_local and non-span_local paths.
let e_ch: Engine = compile_engine("a|abc|d", "[$0]", false, f_def)?;
if let Engine::Regex { matcher, choice_pike, meta, .. } = &e_ch {
assert!(matcher.has_flat_dfa() && matches!(choice_pike, Some(_)) && meta.span_local);
} else {
assert!(false);
}
let e_cap_sl: Engine = compile_engine("(a|abc|d)", "[$1]", false, f_def)?;
if let Engine::RegexCap { matcher, meta, .. } = &e_cap_sl {
assert!(matcher.has_flat_dfa() && meta.span_local);
} else {
assert!(false);
}
let e_cap_nsl: Engine = compile_engine("\\b(a|abc|d)", "[$1]", false, f_def)?;
if let Engine::RegexCap { meta, .. } = &e_cap_nsl {
assert!(!meta.span_local);
} else {
assert!(false);
}
// Shorter leftmost-first win, resync, and rejoining aligned DFA spans.
let (r1, c1) = check_apply_preview_parity("a|abc|d", "[$0]", f_def, b"abc d abc d", 0)?;
let (r2, c2) = check_apply_preview_parity("(a|abc|d)", "[$1]", f_def, b"abc d abc d", 0)?;
assert!(c1 == 4 && c2 == 4 && r1 == "[a]bc [d] [a]bc [d]" && r2 == r1);
let (r3, c3) = check_apply_preview_parity("a|abc|bcd", "[$0]", f_def, b"abcd", 0)?;
let (r4, c4) = check_apply_preview_parity("(a|abc|bcd)", "[$1]", f_def, b"abcd", 0)?;
assert!(c3 == 2 && c4 == 2 && r3 == "[a][bcd]" && r4 == r3);
// Non-span_local anchored and word-boundary alternation (apply + preview).
let (r5, c5) = check_apply_preview_parity("\\b(a|abc|d)", "[$1]", f_def, b"abc d xabc a", 0)?;
assert!(c5 == 3 && r5 == "[a]bc [d] xabc [a]");
let (r6, c6) = check_apply_preview_parity("^(a|ab)", "[$1]", f_def, b"ab\nab\n", 0)?;
assert!(c6 == 2 && r6 == "[a]b\n[a]b\n");
let (r7, c7) = check_apply_preview_parity("^(a|ab)", "[$1]", f_nom, b"ab\nab\n", 0)?;
assert!(c7 == 1 && r7 == "[a]b\nab\n");
// Adjacent empty-match suppression and EOF advance (including multi-byte UTF-8).
for &sample in ["", "a", "ba", "bab", "a\nb\n", "é", "aé", "aéb"].iter() {
let (ea, eca) = check_apply_preview_parity("(|a)", "[$0]", f_def, sample.as_bytes(), 0)?;
let (eb, ecb) = check_apply_preview_parity("(|a)", "[$1]", f_def, sample.as_bytes(), 0)?;
assert!(eca == ecb && ea == eb);
let (sa, sca) = check_apply_preview_parity("a*", "X$0", f_def, sample.as_bytes(), 0)?;
let (sb, scb) = check_apply_preview_parity("(a*)", "X$1", f_def, sample.as_bytes(), 0)?;
assert!(sca == scb && sa == sb);
}
let (eu, ecu) = check_apply_preview_parity("(a*)", "X", f_def, "aé".as_bytes(), 0)?;
assert!(ecu == 2 && eu == "XéX");
// max_repl caps across apply and preview on resyncing and empty-matching patterns.
for &lim in [1u64, 2u64, 3u64].iter() {
let (la, lca) = check_apply_preview_parity("a|abc|d", "[$0]", f_def, b"abc d abc d", lim)?;
let (lb, lcb) = check_apply_preview_parity("(a|abc|d)", "[$1]", f_def, b"abc d abc d", lim)?;
assert!(lca == lim && lcb == lim && la == lb);
let (za, zca) = check_apply_preview_parity("(|a)", "[$0]", f_def, b"ba", lim)?;
let (zb, zcb) = check_apply_preview_parity("(|a)", "[$1]", f_def, b"ba", lim)?;
assert!(zca == lim && zcb == lim && za == zb);
}
// Direct span_local = false resync parity (exercises DfaStep.Direct on a flat-DFA capture engine).
if let Engine::RegexCap { matcher, pike, .. } = &e_cap_sl {
let sample: &[u8] = b"abc d abcd";
let mut sc: ReplaceScratch = ReplaceScratch::for_engine(&compile_engine("(a|abc|d)", "[$1]", false, f_def)?);
find_dfa_spans_into(matcher, sample, 0, &mut sc.regex, &mut sc.spans);
let sn: u64 = sc.spans.len() as u64;
let mut w: heme_regex::PikeWork = pike.work();
let mut st_sl: DfaResync = DfaResync { idx: 0, at: 0, last_end: NO_END, resync: false };
let mut st_nsl: DfaResync = DfaResync { idx: 0, at: 0, last_end: NO_END, resync: false };
let mut got_sl: Vec<u64> = Vec::new();
let mut got_nsl: Vec<u64> = Vec::new();
loop {
match dfa_resync_next_capture(&mut st_sl, matcher, &sc.spans, sn, true, pike, &mut w, sample) {
Some((sp, _)) => {
got_sl.push(sp.lo);
got_sl.push(sp.hi);
},
None => break,
}
}
loop {
match dfa_resync_next_capture(&mut st_nsl, matcher, &sc.spans, sn, false, pike, &mut w, sample) {
Some((sp, _)) => {
got_nsl.push(sp.lo);
got_nsl.push(sp.hi);
},
None => break,
}
}
assert!(got_sl.len() == 8 && got_sl.len() == got_nsl.len());
for i in 0u64..got_sl.len() as u64 {
assert_eq!(got_sl[i as usize], got_nsl[i as usize]);
}
} else {
assert!(false);
}
// Shared class slow-path (max_repl > 0) and preview span parity for ClassRange and ClassAscii.
let (cr1, crc1) = check_apply_preview_parity("[0-9]+", "N", f_def, b"a1 b22 c333 d4", 2)?;
assert!(crc1 == 2 && cr1 == "aN bN c333 d4");
let (ca1, cac1) = check_apply_preview_parity("[a-z0-9_-]+", "W", f_def, b"a1! b_2? c-3.", 2)?;
assert!(cac1 == 2 && ca1 == "W! W? c-3.");
Ok(())
});
}

#[test]
fn compile_cap_template_validates_once_propagates_failures_explicitly_and_matches_validate_template() {
rt::testing::check(|| {
let parsed: heme_regex::Parsed = heme_regex::parse_unicode("(?P<k>[a-z]+)=([0-9]+)")?;
let matcher: heme_regex::Matcher = heme_regex::Matcher::from_parsed(&parsed, heme_regex::CompileOptions { unicode: true, ucp: false, word: false, budget: heme_regex::BudgetMode::ConstBounded, longest: false, dialect: heme_regex::Dialect::Default })?;
let names = matcher.capture_names();
// Direct compile_cap_template calls must propagate SdError.BadTemplate instead of defaulting
// unknown names to group 0 or malformed templates to Vec.new(), matching regex.validate_template.
let bads: [Str; 12] = [Str::lit("$3"), Str::lit("${3}"), Str::lit("$missing"), Str::lit("${missing}"), Str::lit("${}"), Str::lit("${1"), Str::lit("${"), Str::lit("${a-b}"), Str::lit("$1foo"), Str::lit("ok ${bad} tail"), Str::lit("$9999999999999999999999999"), Str::lit("${2000000}")];
for tok in bads.iter() {
let want: Str = match 'try_24: {
match heme_regex::validate_template(tok, names, names.len() as u64) { Ok(v) => v, Err(e) => break 'try_24 Err(e) };
Ok(Str::lit("OK"))
} { Ok(v) => v, Err(heme_regex::Refused { from, to, why }) => rt::text(&[&why, &" (bytes ", &from, &"..", &to, &")"]), };
assert!(want != "OK");
let got: Str = match 'try_25: {
let _ = match compile_cap_template(tok, &matcher) { Ok(v) => v, Err(e) => break 'try_25 Err(e) };
Ok(Str::lit("OK"))
} { Ok(v) => v, Err(SdError::BadTemplate(detail)) => detail, Err(SdError::Help) => Str::lit("WRONG"), Err(SdError::Version) => Str::lit("WRONG"), Err(SdError::Usage(..)) => Str::lit("WRONG"), Err(SdError::BadFlag(..)) => Str::lit("WRONG"), Err(SdError::BadRegex { .. }) => Str::lit("WRONG"), Err(SdError::Completion(_)) => Str::lit("WRONG"), };
assert_eq!(&*got, &*want);
}
// Valid capture template compiles once into explicit parts and matches across regex, scalar, and literal paths.
let parts: Vec<CapPart> = compile_cap_template("$$[$0|${0}|$1|${01}|$k|${k}|$2|$!]$", &matcher)?;
assert_eq!(parts.len() as u64, 15);
let eng: Engine = compile_engine("(?P<k>[a-z]+)=([0-9]+)", "[$k:${01}:$2:$$:$]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(matches!(eng, Engine::RegexCap { .. }));
let (r_out, r_cnt) = run_str("(?P<k>[a-z]+)=([0-9]+)", "[$k:${01}:$2:$$:$]", "a=1 b=22", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(r_cnt == 2 && r_out == "[a:a:1:$:$] [b:b:22:$:$]");
let (s_out, s_cnt) = run_str("a=1", "[$0:$$:$]", "a=1", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(s_cnt == 1 && s_out == "[a=1:$:$]");
let (f_out, f_cnt) = run_str("a=1", "$missing", "a=1", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(f_cnt == 1 && f_out == "$missing");
Ok(())
});
}

#[test]
fn r2_litchain_rejects_lead_in_class_quadratic_patterns_and_keeps_fixed_ci_ks_fallback() {
rt::testing::check(|| {
let e1: Engine = compile_engine("a([a]+)b", "[$1]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(!matches!(e1, Engine::LitChain { .. }));
let e2: Engine = compile_engine("foo([a-z]+);", "[$1]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(!matches!(e2, Engine::LitChain { .. }));
let e3: Engine = compile_engine("a:([a-z]+):([a-z:]+);", "[$1:$2]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(!matches!(e3, Engine::LitChain { .. }));
let e_ok: Engine = compile_engine("user=([a-z]+);", "[$1]", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(matches!(e_ok, Engine::LitChain { .. }));
let (ok_out, ok_cnt) = run_str("user=([a-z]+);", "[$1]", "user=alice; user=bob;", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(ok_cnt == 2 && ok_out == "[alice] [bob]");
let mut big_a: Str = Str::with_capacity(65536);
for _ in 0..65536u64 {
rt::text::push_byte(&mut big_a, b'a');
}
let (_, c1) = run_str("a([a]+)b", "X", &big_a, false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert_eq!(c1, 0);
let (ks_out, ks_cnt) = run_str("kernel", "K", "xx \u{212a}ernel yy KERNEL", true, Flags { ignore_case: true, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(ks_cnt == 2 && ks_out == "xx K yy K");
Ok(())
});
}

#[test]
fn named_pivot_litchain_pivotascii_unicode_fallback_linelit_and_ci_regex_fast_paths() {
rt::testing::check(|| {
// Named PivotPair & LitChain (both (?P<n>...) and (?<n>...)) + duplicate-name rejection.
let ep: Engine = compile_engine("(?P<k>[a-z]+)=(?<v>[0-9]+)", "${v}:$k", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(matches!(ep, Engine::PivotPair { .. }));
let (po, pc) = run_str("(?P<k>[a-z]+)=(?<v>[0-9]+)", "${v}:$k", "a=1 bb=22", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(pc == 2 && po == "1:a 22:bb");
assert!((match 'try_27: {
let _ = match compile_engine("(?P<k>[a-z]+)=(?P<k>[0-9]+)", "$k", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }) { Ok(v) => v, Err(e) => break 'try_27 Err(e) };
Ok(false)
} { Ok(v) => v, Err(SdError::BadRegex { .. }) => true, Err(e) => return Err(e.clone().into()), }));
let elc: Engine = compile_engine("uid=(?P<id>[0-9]+):(?<tag>[a-z]+)", "${tag}-$id", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(matches!(elc, Engine::LitChain { .. }));
let (lo, lc) = run_str("uid=(?P<id>[0-9]+):(?<tag>[a-z]+)", "${tag}-$id", "uid=7:ok", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(lc == 1 && lo == "ok-7");
assert!((match 'try_28: {
let _ = match compile_engine("uid=(?P<a>[0-9]+):(?P<a>[a-z]+)", "$a", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }) { Ok(v) => v, Err(e) => break 'try_28 Err(e) };
Ok(false)
} { Ok(v) => v, Err(SdError::BadRegex { .. }) => true, Err(e) => return Err(e.into()), }));
// PivotAscii uses the ASCII pivot fast path (including -p preview) and falls back to RegexCap on non-ASCII / invalid UTF-8.
let epa: Engine = compile_engine("(?P<k>\\w+)=(\\d+)", "$2:${k}", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(matches!(epa, Engine::PivotAscii { .. }));
let (ao, ac) = run_str("(?P<k>\\w+)=(\\d+)", "$2:${k}", "foo=12 bar=34", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 1)?;
assert!(ac == 1 && ao == "12:foo bar=34");
let (uo, uc) = run_str("(?P<k>\\w+)=(\\d+)", "$2:${k}", "caf\u{e9}=42 x=\u{0667}", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(uc == 2 && uo == "42:caf\u{e9} \u{0667}:x");
let raw: Bytes = vec![255, b'a', b'=', b'9', 254];
let rr: ReplaceOut = replace_bytes(&epa, &raw, 0, WorkMode::Apply);
assert!(rr.count == 1 && &rr.bytes == &vec![255, b'9', b':', b'a', 254]);
let rpa1: ReplaceOut = replace_bytes(&epa, b"foo=12 bar=34\n", 1, WorkMode::Preview);
assert!(rpa1.count == 1 && rpa1.caps.is_empty());
let mut diff_a1: Bytes = Bytes::new();
append_preview(&mut diff_a1, "a1", b"foo=12 bar=34\n", &rpa1.spans, &rpa1.caps, &epa);
assert!(bytes_str(&diff_a1).contains("-foo=12 bar=34\n+12:foo bar=34\n"));
let rpa0: ReplaceOut = replace_bytes(&epa, b"foo=12 bar=34\n", 0, WorkMode::Preview);
assert!(rpa0.count == 2 && rpa0.caps.is_empty());
let mut diff_a0: Bytes = Bytes::new();
append_preview(&mut diff_a0, "a0", b"foo=12 bar=34\n", &rpa0.spans, &rpa0.caps, &epa);
assert!(bytes_str(&diff_a0).contains("-foo=12 bar=34\n+12:foo 34:bar\n"));
let rp: ReplaceOut = replace_bytes(&epa, "caf\u{e9}=42\n".as_bytes(), 0, WorkMode::Preview);
assert!(rp.count == 1 && rp.caps.len() == 1);
let mut diff: Bytes = Bytes::new();
append_preview(&mut diff, "u", "caf\u{e9}=42\n".as_bytes(), &rp.spans, &rp.caps, &epa);
assert!(bytes_str(&diff).contains("+42:caf\u{e9}\n"));
// Trailing `--]` is rejected from PivotAscii/PivotPair and matches pkg/regex.
assert!(matches!(compile_engine("([a-z--]+)=(\\d+)", "$2:$1", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::RegexCap { .. }));
assert!(matches!(compile_engine("([\\wa-z--]+)=(\\d+)", "$2:$1", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::RegexCap { .. }));
assert!(matches!(compile_engine("([a-z--]+)=([0-9]+)", "$2:$1", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::RegexCap { .. }));
let (td1, tc1) = run_str("([a-z--]+)=(\\d+)", "$2:$1", "a-=1 a=1", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(tc1 == 1 && td1 == "a-=1 1:a");
let (td2, tc2) = run_str("([\\wa-z--]+)=(\\d+)", "$2:$1", "a-=1 a=1 caf\u{e9}", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(tc2 == 1 && td2 == "a-=1 1:a caf\u{e9}");
// PivotAscii streaming across ASCII -> UTF-8 chunk transition (plus swap-byte in-place).
let mut st_hits: Vec<u64> = Vec::new();
let mut st_out: Bytes = Bytes::new();
let mut st_prev: bool = false;
let mut pa_pk: Option<heme_regex::PikeWork> = match &epa {
Engine::PivotAscii { pike, .. } => Some(pike.work()),
_ => None,
};
let mut pa_sc: ReplaceScratch = ReplaceScratch::for_engine(&epa);
let mut pa_in: Bytes = make_bytes("a=1\ncaf");
let pa_r1: StreamRes = step_stream_chunk(&epa, &mut pa_in, false, 0, 0, &mut st_prev, &mut st_hits, &mut pa_pk, &mut pa_sc, &mut st_out);
assert!(pa_r1.count == 1 && pa_r1.used_out && pa_r1.consumed == 4 && &(&st_out)[..pa_r1.out_len as usize] == b"1:a\n");
pa_in.drain(..4);
rt::push_bytes(&mut pa_in, "\u{e9}=42\nb=2".as_bytes());
let pa_r2: StreamRes = step_stream_chunk(&epa, &mut pa_in, true, 0, 0, &mut st_prev, &mut st_hits, &mut pa_pk, &mut pa_sc, &mut st_out);
assert!(pa_r2.count == 2 && pa_r2.used_out && pa_r2.consumed == pa_in.len() as u64 && &(&st_out)[..pa_r2.out_len as usize] == "42:caf\u{e9}\n2:b".as_bytes());
let epa_sw: Engine = compile_engine("(\\w+)=(\\d+)", "$1:$2", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
assert!(matches!(epa_sw, Engine::PivotAscii { .. }));
let mut ps_in: Bytes = make_bytes("a=1\nb=2");
let ps_r: StreamRes = step_stream_chunk(&epa_sw, &mut ps_in, false, 0, 0, &mut st_prev, &mut st_hits, &mut pa_pk, &mut pa_sc, &mut st_out);
assert!(ps_r.count == 1 && !ps_r.used_out && ps_r.consumed == 4 && &(&ps_in)[..4] == b"a:1\n");
// LineLit matches multiline ^LIT / LIT$ / ^LIT$ (not -f e or empty) with equal/shrink/grow and $0.
assert!(matches!(compile_engine("^ERR", "E", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::LineLit { .. }));
assert!(matches!(compile_engine("^ERR", "E", false, Flags { multiline: false, ignore_case: false, whole_word: false, dot_all: false })?, Engine::Regex { .. }));
assert!(!matches!(compile_engine("^", "E", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::LineLit { .. }));
assert!(!matches!(compile_engine("$", "E", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::LineLit { .. }));
assert!(!matches!(compile_engine("^$", "E", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?, Engine::LineLit { .. }));
let (m1, c1) = run_str("^ERR", "[$0]", "ERR a\nxERR\nERR", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 2 && m1 == "[ERR] a\nxERR\n[ERR]");
let (m2, c2) = run_str("END$", "FIN", "aEND\nbENDx\ncEND", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c2 == 2 && m2 == "aFIN\nbENDx\ncFIN");
let (m3, c3) = run_str("^ok$", "YES", "ok\nok!\n!ok\nok", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c3 == 2 && m3 == "YES\nok!\n!ok\nYES");
let (m4, c4) = run_str("^a$", "b", "a\r\na\n", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c4 == 1 && m4 == "a\r\nb\n");
let mut no_pk: Option<heme_regex::PikeWork> = None;
let ell_s: Engine = compile_engine("^ERR", "WRN", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let mut ll_sc: ReplaceScratch = ReplaceScratch::for_engine(&ell_s);
let mut ls_in: Bytes = make_bytes("ERR 1\nER");
let ls_r1: StreamRes = step_stream_chunk(&ell_s, &mut ls_in, false, 0, 0, &mut st_prev, &mut st_hits, &mut no_pk, &mut ll_sc, &mut st_out);
assert!(ls_r1.count == 1 && !ls_r1.used_out && ls_r1.consumed == 6 && &(&ls_in)[..6] == b"WRN 1\n");
ls_in.drain(..6);
rt::push_bytes(&mut ls_in, "R 2\nxERR".as_bytes());
let ls_r2: StreamRes = step_stream_chunk(&ell_s, &mut ls_in, true, 0, 0, &mut st_prev, &mut st_hits, &mut no_pk, &mut ll_sc, &mut st_out);
assert!(ls_r2.count == 1 && !ls_r2.used_out && ls_r2.consumed == 10 && &(&ls_in)[..10] == b"WRN 2\nxERR");
let ell_e: Engine = compile_engine("END$", "F", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
let mut le_in: Bytes = make_bytes("aEND\nbEN");
let le_r1: StreamRes = step_stream_chunk(&ell_e, &mut le_in, false, 0, 0, &mut st_prev, &mut st_hits, &mut no_pk, &mut ll_sc, &mut st_out);
assert!(le_r1.count == 1 && le_r1.used_out && le_r1.consumed == 5 && &(&st_out)[..le_r1.out_len as usize] == b"aF\n");
le_in.drain(..5);
rt::push_bytes(&mut le_in, "D".as_bytes());
let le_r2: StreamRes = step_stream_chunk(&ell_e, &mut le_in, true, 0, 0, &mut st_prev, &mut st_hits, &mut no_pk, &mut ll_sc, &mut st_out);
assert!(le_r2.count == 1 && le_r2.used_out && le_r2.consumed == 4 && &(&st_out)[..le_r2.out_len as usize] == b"bF");
// Plain-literal and \bLIT\b -f i regex route to FixedCi; $0 stays Regex.
let fi: Flags = Flags { ignore_case: true, whole_word: false, multiline: true, dot_all: false };
assert!(matches!(compile_engine("status", "ST", false, fi)?, Engine::FixedCi { .. }));
assert!(matches!(compile_engine("status", "$0", false, fi)?, Engine::Regex { .. }));
assert!(matches!(compile_engine("\\bfoo\\b", "X", false, fi)?, Engine::FixedCi { .. }));
let ews: Engine = compile_engine("\\bstatus\\b", "X", false, fi)?;
assert!(matches!(ews, Engine::FixedCi { .. }));
let ewc: Engine = compile_engine("\\bcat\\b", "X", false, fi)?;
assert!(matches!(ewc, Engine::FixedCi { .. }));
let rcat: ReplaceOut = replace_bytes(&ewc, b"\xffcat\xfe", 0, WorkMode::Apply);
assert!(rcat.count == 1 && &rcat.bytes == b"\xffX\xfe");
assert_eq!(replace_bytes(&ews, b"abc\x80status", 0, WorkMode::Apply).count, 0);
assert_eq!(replace_bytes(&ews, b"abc\x80status\xc5\xbf", 0, WorkMode::Apply).count, 0);
let rks: ReplaceOut = replace_bytes(&ews, b"abc\x80status \xc5\xbftatus", 0, WorkMode::Apply);
assert!(rks.count == 1 && &rks.bytes == b"abc\x80status X");
let (ci1, cc1) = run_str("status", "ST", "caf\u{e9} Status STATUS \u{017f}tatus", false, fi, 0)?;
assert!(cc1 == 3 && ci1 == "caf\u{e9} ST ST ST");
let (ci2, cc2) = run_str("a", "Z", "AbA\u{e9}a", false, fi, 0)?;
assert!(cc2 == 3 && ci2 == "ZbZ\u{e9}Z");
assert!(!has_ks_utf8("caf\u{e9} \u{2014} \u{6771}\u{4eac}".as_bytes()));
assert!(has_ks_utf8("x\u{017f}y".as_bytes()) && has_ks_utf8("x\u{212a}y".as_bytes()));
assert!(!has_ks_utf8(b"\xc5\x80") && !has_ks_utf8(b"\xe2\x84\x00"));
assert!(has_ks_utf8(b"\xe2\xc5\xbf") && has_ks_utf8(b"\xc5\xe2\x84\xaa"));
assert!(!has_ks_utf8(b"abc\xc5") && !has_ks_utf8(b"abc\xe2\x84"));
let (d1, dc1) = run_str(";", "", ";abcde;g01234567abcdefgh01;345670123456789abcdef0123456789abcdef012345", true, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(dc1 == 3 && d1 == "abcdeg01234567abcdefgh01345670123456789abcdef0123456789abcdef012345");
// 1-byte masked CI fast_byte_replace_inplace (mask != 0) on >= 64B with decoy bytes, and FixedCi whole_word stream with rem > 0.
let eci1: Engine = compile_engine("a", "Z", true, fi)?;
let mut ib1: Bytes = Bytes::new();
rt::push_bytes(&mut ib1, b"aA0123456789@[`{!aA0123456789bcdefaA0123456789bcdefaA0123456789bcdef\x81aA");
assert!(matches!(try_patch_in_place(&eci1, &mut ib1, 0), Some(10)));
assert!(&ib1 == b"ZZ0123456789@[`{!ZZ0123456789bcdefZZ0123456789bcdefZZ0123456789bcdef\x81ZZ");
let fiw: Flags = Flags { ignore_case: true, whole_word: true, multiline: true, dot_all: false };
let esw: Engine = compile_engine("status", "STATE_", true, fiw)?;
let mut sw_sc: ReplaceScratch = ReplaceScratch::for_engine(&esw);
let mut sw_in: Bytes = make_bytes("Statusx STATUS status\nstatus");
let sw_r: StreamRes = step_stream_chunk(&esw, &mut sw_in, false, 0, 1, &mut st_prev, &mut st_hits, &mut no_pk, &mut sw_sc, &mut st_out);
assert!(sw_r.count == 1 && !sw_r.used_out && sw_r.consumed == 22 && &(&sw_in)[..22] == b"Statusx STATE_ status\n");
let efw: Engine = compile_engine("foo", "BAR", true, fiw)?;
let mut fw_in: Bytes = make_bytes("foox FOO foo");
let fw_r: StreamRes = step_stream_chunk(&efw, &mut fw_in, true, 0, 1, &mut st_prev, &mut st_hits, &mut no_pk, &mut sw_sc, &mut st_out);
assert!(fw_r.count == 1 && !fw_r.used_out && fw_r.consumed == 12 && &(&fw_in)[..12] == b"foox BAR foo");
Ok(())
});
}

#[test]
fn choice_pike_preserves_leftmost_first_spans_for_forward_only_non_flat_dfa_matchers() {
rt::testing::check(|| {
// Unanchored flat DFA overflows while forward DFA stays active (!has_flat_dfa && !uses_pike).
let pat: Str = Str::lit("Sherlock|Sherlock.{0,20}Holmes");
let eng: Engine = compile_engine(&pat, "X", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
if let Engine::Regex { matcher, choice_pike, meta, .. } = &eng {
assert!(!matcher.has_flat_dfa() && !matcher.uses_pike());
assert!(matches!(choice_pike, Some(_)) && meta.span_local);
// Non-flat span_local matchers must resync directly via Pike, not matcher.find_bytes_at.
let mut rst: DfaResync = DfaResync { resync: true, idx: 0, at: 0, last_end: NO_END };
let empty_spans: Vec<heme_regex::Span> = Vec::new();
assert!(matches!(dfa_resync_next(&mut rst, matcher, &empty_spans, 0, true, b"Sherlock"), DfaStep::Direct(0)));
} else {
assert!(false);
return Ok(());
}
let (out1, c1) = run_str(&pat, "X", "Sherlock x Holmes", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c1 == 1 && out1 == "X x Holmes");
// Shorter first alternative forces resync inside the DFA's leftmost-longest candidate span.
let (out2, c2) = run_str(&pat, "X", "Sherlock Sherlock Holmes", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c2 == 2 && out2 == "X X Holmes");
// Non-span-local (word boundary) forward-only choice also stays leftmost-first.
let wb_pat: Str = Str::lit("\\b(?:Sherlock|Sherlock.{0,20}Holmes)\\b");
let wb_eng: Engine = compile_engine(&wb_pat, "X", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false })?;
if let Engine::Regex { matcher, choice_pike, meta, .. } = &wb_eng {
assert!(!matcher.has_flat_dfa() && !matcher.uses_pike());
assert!(matches!(choice_pike, Some(_)) && !meta.span_local);
} else {
assert!(false);
return Ok(());
}
let (out3, c3) = run_str(&wb_pat, "X", "Sherlock Sherlock Holmes", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c3 == 2 && out3 == "X X Holmes");
// Direct Pike scan handles repeated short wins and nullable forward-only choices without slow-DFA resync.
let many_a: Str = rt::text::repeat("a", 2000);
let (out4, c4) = run_str("a|a.{20}a.*", "X", &many_a, false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c4 == 2000 && out4 == rt::text::repeat("X", 2000));
let (out5, c5) = run_str("(?:|a.{20}b)", "X", "", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c5 == 1 && out5 == "X");
let (out6, c6) = run_str("(?:|a.{20}b)", "X", "a01234567890123456789b", false, Flags { ignore_case: false, whole_word: false, multiline: true, dot_all: false }, 0)?;
assert!(c6 == 23 && out6.len() == 45);
Ok(())
});
}
