//! `pkg/regex/regex_pcre_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_aho::*;
#[allow(unused_imports)]
use crate::tests_aho_word_list::*;
#[allow(unused_imports)]
use crate::tests_bitstate::*;
#[allow(unused_imports)]
use crate::tests_compile_options::*;
#[allow(unused_imports)]
use crate::tests_fast_lit::*;
#[allow(unused_imports)]
use crate::tests_l2_regex_fast::*;
#[allow(unused_imports)]
use crate::tests_parse_bounds::*;
#[allow(unused_imports)]
use crate::tests_pcre_parse::*;
#[allow(unused_imports)]
use crate::tests_pcre_prefilter::*;
#[allow(unused_imports)]
use crate::tests_pike_perf::*;
#[allow(unused_imports)]
use crate::tests_posix_dialect::*;
#[allow(unused_imports)]
use crate::tests_re2_vectors::*;
#[allow(unused_imports)]
use crate::tests_regex_literal::*;
#[allow(unused_imports)]
use crate::tests_regex_offset_sink::*;
#[allow(unused_imports)]
use crate::tests_regex_pike::*;
#[allow(unused_imports)]
use crate::tests_regex_prefilter::*;
#[allow(unused_imports)]
use crate::tests_regex_run::*;
#[allow(unused_imports)]
use crate::tests_regex_teddy::*;
#[allow(unused_imports)]
use crate::tests_regex::*;
#[allow(unused_imports)]
use crate::tests_ucd_scripts::*;
#[allow(unused_imports)]
use crate::tests_unicode16_props::*;
#[allow(unused_imports)]
use crate::tests_v014_parity::*;
#[allow(unused_imports)]
use crate::tests_v015_regex_parity::*;
#[allow(unused_imports)]
use crate::tests_v016_bytes::*;
#[allow(unused_imports)]
use crate::tests_v016_pcre_regex::*;
#[allow(unused_imports)]
use crate::tests_v017_issue250::*;
#[allow(unused_imports)]
use crate::tests_v018_regex_fix::*;
#[allow(unused_imports)]
use crate::tests_word_boundary::*;

pub(crate) fn pcre_refused(pat: &str) -> bool {
matches!(compile_pcre(pat), Err(Refused { .. }))
}

pub(crate) fn pcre_span_eq(got: Option<Span>, lo: u64, hi: u64) -> bool {
match got {
Some(sp) => sp.lo == lo && sp.hi == hi,
None => false,
}
}

pub(crate) fn pcre_repeat_str(ch: &str, count: u64) -> Str {
let mut s: Str = Str::new();
for _i in 0..count {
s.push_str(ch);
}
s
}

#[test]
fn pcre_needs_pcre_detects_lookarounds_and_backrefs_without_false_positives() {
rt::testing::check(|| {
assert!(needs_pcre("(?=foo)bar"));
assert!(needs_pcre("(?!foo)bar"));
assert!(needs_pcre("(?<=foo)bar"));
assert!(needs_pcre("(?<!foo)bar"));
assert!(needs_pcre("(\\w+)\\s+\\1"));
assert!(needs_pcre("(a)(b)\\2\\1"));
assert!(needs_pcre("(a)(b)(c)(d)(e)(f)(g)(h)(i)\\9"));
assert!(needs_pcre("(?<w>\\w+)\\k<w>"));
assert!(needs_pcre("[a\\\\]\\1"));
// Standard patterns, escapes, classes, comments, and named captures must stay on the fast path.
assert!(!needs_pcre("foo|bar+"));
assert!(!needs_pcre("(?:foo)bar"));
assert!(!needs_pcre("(?i)foo"));
assert!(!needs_pcre("(?<name>foo)"));
assert!(!needs_pcre("(?P<name>foo)"));
assert!(!needs_pcre("\\(?=foo\\)"));
assert!(!needs_pcre("\\\\1"));
assert!(!needs_pcre("foo\\0bar"));
assert!(!needs_pcre("[\\1(?=a)(?!b)(?<=c)(?<!d)]"));
assert!(!needs_pcre("[]\\1(?=a)]"));
assert!(!needs_pcre("[^]\\1(?=a)]"));
assert!(!needs_pcre("[[:alpha:]\\1]"));
assert!(!needs_pcre("(?#(?=comment\\)\\1)abc"));
assert!(needs_pcre("(?#comment)\\1"));
Ok(())
});
}

#[test]
fn pcre_positive_lookahead_basic_and_chained_assertions() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("foo(?=bar)")?;
assert!(pcre_span_eq(m.find(b"foobar"), 0, 3));
assert!(pcre_span_eq(m.find(b"xxfoobaz foobar"), 9, 12));
assert!(!m.is_match(b"foobaz"));
// Password-style chained lookaheads.
let pw: PcreMatcher = compile_pcre("^(?=.*[a-z])(?=.*[A-Z])(?=.*\\d).{8,}$")?;
assert!(pw.is_match(b"Abcdef12"));
assert!(!pw.is_match(b"abcdef12"));
assert!(!pw.is_match(b"ABCDEF12"));
assert!(!pw.is_match(b"Abcdefgh"));
assert!(!pw.is_match(b"Ab1"));
Ok(())
});
}

#[test]
fn pcre_negative_lookahead_excludes_multi_character_suffixes_without_leaking_captures() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("foo(?!bar)")?;
assert!(pcre_span_eq(m.find(b"foobaz"), 0, 3));
assert!(pcre_span_eq(m.find(b"foobar foobaz"), 7, 10));
assert!(pcre_span_eq(m.find(b"foo"), 0, 3));
assert!(!m.is_match(b"foobar"));
// Capture inside a failing negative lookahead must remain unset.
let c: PcreMatcher = compile_pcre("(?!(ab)c)(a.)")?;
let Some(groups) = c.captures_at(b"abd", 0) else { panic!("pattern assertion failed") };
assert_eq!(groups.len() as u64, 3);
assert!(pcre_span_eq(groups[0], 0, 2));
assert!(matches!(groups[1], None));
assert!(pcre_span_eq(groups[2], 0, 2));
Ok(())
});
}

#[test]
fn pcre_positive_lookbehind_fixed_width_including_find_at_context() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("(?<=foo)bar")?;
assert!(pcre_span_eq(m.find(b"foobar"), 3, 6));
assert!(pcre_span_eq(m.find(b"bar foobar"), 7, 10));
assert!(!m.is_match(b"bar"));
assert!(!m.is_match(b"fobar"));
// find_at starts at byte 3 while lookbehind still inspects bytes 0..3.
assert!(pcre_span_eq(m.find_at(b"foobar", 3), 3, 6));
assert!(matches!(m.find_at(b"foobar", 4), None));
let digits: PcreMatcher = compile_pcre("(?<=\\d\\d)[a-z]+")?;
assert!(pcre_span_eq(digits.find(b"x9a 42hello"), 6, 11));
Ok(())
});
}

#[test]
fn pcre_negative_lookbehind_fixed_width_including_start_of_text() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("(?<!foo)bar")?;
assert!(pcre_span_eq(m.find(b"bar"), 0, 3));
assert!(pcre_span_eq(m.find(b"foobar bazbar"), 10, 13));
assert!(!m.is_match(b"foobar"));
let not_esc: PcreMatcher = compile_pcre("(?<!\\\\)\"")?;
assert!(pcre_span_eq(not_esc.find(b"\\\"hello\""), 7, 8));
assert!(pcre_span_eq(not_esc.find(b"\"hi\""), 0, 1));
Ok(())
});
}

#[test]
fn pcre_positive_lookbehind_bounded_variable_width() {
rt::testing::check(|| {
let alt_lb: PcreMatcher = compile_pcre("(?<=foo|barbaz)X")?;
assert!(pcre_span_eq(alt_lb.find(b"fooX"), 3, 4));
assert!(pcre_span_eq(alt_lb.find(b"barbazX"), 6, 7));
assert!(!alt_lb.is_match(b"barX"));
assert!(!alt_lb.is_match(b"X"));
let opt_lb: PcreMatcher = compile_pcre("(?<=ab?c)Z")?;
assert!(pcre_span_eq(opt_lb.find(b"acZ"), 2, 3));
assert!(pcre_span_eq(opt_lb.find(b"abcZ"), 3, 4));
assert!(!opt_lb.is_match(b"abbcZ"));
let opt_empty_lb: PcreMatcher = compile_pcre("(?<=foo|)bar")?;
assert!(pcre_span_eq(opt_empty_lb.find(b"bar"), 0, 3));
assert!(pcre_span_eq(opt_empty_lb.find(b"foobar"), 3, 6));
let rep_lb: PcreMatcher = compile_pcre("(?<=a{1,4})b")?;
assert!(pcre_span_eq(rep_lb.find(b"ab"), 1, 2));
assert!(pcre_span_eq(rep_lb.find(b"aaaab"), 4, 5));
assert!(!rep_lb.is_match(b"b"));
// Capture inside bounded variable-width lookbehind takes longest available prefix.
let cap_lb: PcreMatcher = compile_pcre("(?<=(\\d{1,3}))x")?;
let Some(groups) = cap_lb.captures_at(b"123x", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(groups[0], 3, 4));
assert!(pcre_span_eq(groups[1], 0, 3));
Ok(())
});
}

#[test]
fn pcre_negative_lookbehind_bounded_variable_width() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("(?<!foo|barbaz)qux")?;
assert!(!m.is_match(b"fooqux"));
assert!(!m.is_match(b"barbazqux"));
assert!(pcre_span_eq(m.find(b"barqux"), 3, 6));
assert!(pcre_span_eq(m.find(b"qux"), 0, 3));
let m2: PcreMatcher = compile_pcre("(?<!a{1,3})b")?;
assert!(pcre_span_eq(m2.find(b"b"), 0, 1));
assert!(pcre_span_eq(m2.find(b"xb"), 1, 2));
assert!(!m2.is_match(b"ab"));
assert!(!m2.is_match(b"aaab"));
Ok(())
});
}

#[test]
fn pcre_unbounded_lookbehind_is_refused_cleanly() {
rt::testing::check(|| {
assert!(pcre_refused("(?<=a+)b"));
assert!(pcre_refused("(?<!a*)b"));
assert!(pcre_refused("(?<=a{1,})b"));
assert!(pcre_refused("(?<=a{0,300})b"));
assert!(pcre_refused("(\\w+)(?<=\\1)"));
Ok(())
});
}

#[test]
fn pcre_backreference_1_matches_repeated_words_and_delimited_strings() {
rt::testing::check(|| {
let dup: PcreMatcher = compile_pcre("\\b(\\w+)\\s+\\1\\b")?;
assert!(pcre_span_eq(dup.find(b"the quick brown brown fox"), 10, 21));
assert!(!dup.is_match(b"the quick brown fox"));
let tag: PcreMatcher = compile_pcre("<(\\w+)>.*?</\\1>")?;
assert!(pcre_span_eq(tag.find(b"<b>one</b><i>two</i>"), 0, 10));
assert!(!tag.is_match(b"<b>mismatch</i>"));
let quoted: PcreMatcher = compile_pcre("(['\"]).*?\\1")?;
assert!(pcre_span_eq(quoted.find(b"say 'it\"s ok' now"), 4, 13));
assert!(pcre_span_eq(quoted.find(b"say \"it's ok\" now"), 4, 13));
Ok(())
});
}

#[test]
fn pcre_multiple_backreferences_1_and_2_with_palindrome_and_reorder() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("(\\w+)-(\\d+)-\\2-\\1")?;
assert!(pcre_span_eq(m.find(b"foo-42-42-foo"), 0, 13));
assert!(!m.is_match(b"foo-42-43-foo"));
assert!(!m.is_match(b"foo-42-42-bar"));
let pal: PcreMatcher = compile_pcre("(.)(.)\\2\\1")?;
assert!(pcre_span_eq(pal.find(b"xyzabba123"), 3, 7));
assert!(!pal.is_match(b"abcd"));
Ok(())
});
}

#[test]
fn pcre_named_captures_and_k_name_backreferences() {
rt::testing::check(|| {
let m1: PcreMatcher = compile_pcre("(?<tag>[a-z]+)=\\k<tag>")?;
assert!(pcre_span_eq(m1.find(b"x foo=foo y"), 2, 9));
assert!(!m1.is_match(b"foo=bar"));
let m2: PcreMatcher = compile_pcre("(?P<a>\\d+):(?P<b>[a-z]+):\\k<b>:\\k<a>")?;
assert!(pcre_span_eq(m2.find(b"12:ab:ab:12"), 0, 11));
assert!(!m2.is_match(b"12:ab:cd:12"));
Ok(())
});
}

#[test]
fn pcre_case_insensitive_backreferences_via_pcreoptions_and_inline_flags() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre_with("\\b(\\w+)\\s+\\1\\b", PcreOptions { case_insensitive: true, multi_line: false, dot_all: false, crlf: false, need_captures: true, script_extensions: true })?;
assert!(pcre_span_eq(m.find(b"Hello hElLo"), 0, 11));
assert!(!m.is_match(b"Hello world"));
let inline_on: PcreMatcher = compile_pcre("(?i)(\\w+)-\\1")?;
assert!(inline_on.is_match(b"AbC-aBc"));
// Backref flag follows the flag state where `\1` appears, not where `(...)` was defined.
let scoped_off: PcreMatcher = compile_pcre("(?i)(foo)-(?-i:\\1)")?;
assert!(scoped_off.is_match(b"FOO-FOO"));
assert!(!scoped_off.is_match(b"FOO-foo"));
let ascii_only: PcreMatcher = compile_pcre("(?i-u)(abc)-\\1")?;
assert!(ascii_only.is_match(b"AbC-aBc"));
Ok(())
});
}

#[test]
fn pcre_unicode_case_insensitive_backreferences_including_cross_width_folds() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre_with("(\\w+)=\\1", PcreOptions { case_insensitive: true, multi_line: false, dot_all: false, crlf: false, need_captures: true, script_extensions: true })?;
// Latin accented é (U+00E9) vs É (U+00C9).
assert!(m.is_match("café=CAFÉ".as_bytes()));
assert!(!m.is_match("café=cafe".as_bytes()));
// Kelvin sign U+212A (3 UTF-8 bytes) folds to ASCII 'k' (1 UTF-8 byte).
assert!(m.is_match("k=\u{212A}".as_bytes()));
assert!(m.is_match("\u{212A}=K".as_bytes()));
// Long s U+017F (2 UTF-8 bytes) folds to ASCII 's'/'S'.
assert!(m.is_match("S=\u{017F}".as_bytes()));
assert!(m.is_match("\u{017F}=s".as_bytes()));
Ok(())
});
}

#[test]
fn pcre_unmatched_optional_capture_backreference_vs_empty_capture() {
rt::testing::check(|| {
let opt_group: PcreMatcher = compile_pcre("^(a)?\\1$")?;
assert!(opt_group.is_match(b"aa"));
assert!(!opt_group.is_match(b""));
assert!(!opt_group.is_match(b"a"));
let empty_cap: PcreMatcher = compile_pcre("^(a?)\\1$")?;
assert!(empty_cap.is_match(b""));
assert!(empty_cap.is_match(b"aa"));
assert!(!empty_cap.is_match(b"a"));
Ok(())
});
}

#[test]
fn pcre_invalid_backreferences_are_refused_cleanly() {
rt::testing::check(|| {
assert!(pcre_refused("\\1"));
assert!(pcre_refused("(a)\\2"));
assert!(pcre_refused("(?<a>x)\\k<b>"));
assert!(pcre_refused("\\k<>"));
Ok(())
});
}

#[test]
fn pcre_backreferences_combined_with_lookahead_and_bounded_lookbehind() {
rt::testing::check(|| {
// Capture inside positive lookahead used later via `\1`.
let la: PcreMatcher = compile_pcre("(?=(\\w+))\\w+\\s+\\1")?;
assert!(pcre_span_eq(la.find(b"cat cat"), 0, 7));
assert!(!la.is_match(b"cat dog"));
// Bounded-width group referenced inside lookbehind.
let lb: PcreMatcher = compile_pcre("([a-z]{2})(?<=\\1)!")?;
assert!(pcre_span_eq(lb.find(b"ab!"), 0, 3));
Ok(())
});
}

#[test]
fn pcre_greedy_vs_lazy_vs_possessive_quantifiers() {
rt::testing::check(|| {
let greedy: PcreMatcher = compile_pcre("a.*b")?;
assert!(pcre_span_eq(greedy.find(b"axbxb"), 0, 5));
let lazy: PcreMatcher = compile_pcre("a.*?b")?;
assert!(pcre_span_eq(lazy.find(b"axbxb"), 0, 3));
let lazy_plus: PcreMatcher = compile_pcre("a+?b")?;
assert!(pcre_span_eq(lazy_plus.find(b"aaab"), 0, 4));
let lazy_opt: PcreMatcher = compile_pcre("ab??")?;
assert!(pcre_span_eq(lazy_opt.find(b"ab"), 0, 1));
let lazy_rng: PcreMatcher = compile_pcre("a{1,4}?")?;
assert!(pcre_span_eq(lazy_rng.find(b"aaaa"), 0, 1));
let greedy_rng: PcreMatcher = compile_pcre("a{1,4}")?;
assert!(pcre_span_eq(greedy_rng.find(b"aaaa"), 0, 4));
let swap: PcreMatcher = compile_pcre("(?U)a.*b")?;
assert!(pcre_span_eq(swap.find(b"axbxb"), 0, 3));
// Possessive quantifiers commit and refuse to give back characters.
let poss: PcreMatcher = compile_pcre("a++a")?;
assert!(!poss.is_match(b"aaa"));
let poss_group: PcreMatcher = compile_pcre("(?:ab)++ab")?;
assert!(!poss_group.is_match(b"abab"));
let poss_ok: PcreMatcher = compile_pcre("a++b")?;
assert!(pcre_span_eq(poss_ok.find(b"aaab"), 0, 4));
Ok(())
});
}

#[test]
fn pcre_multiline_and_versus_a_z_z_anchors() {
rt::testing::check(|| {
let ml: PcreMatcher = compile_pcre_with("^bar$", PcreOptions { multi_line: true, case_insensitive: false, dot_all: false, crlf: false, need_captures: true, script_extensions: true })?;
assert!(pcre_span_eq(ml.find(b"foo\nbar\nbaz"), 4, 7));
assert!(!ml.is_match(b"foo\nxbar\nbaz"));
let single: PcreMatcher = compile_pcre("^bar$")?;
assert!(!single.is_match(b"foo\nbar\nbaz"));
assert!(single.is_match(b"bar"));
let inline_ml: PcreMatcher = compile_pcre("(?m)^\\w+(?=$)")?;
assert!(pcre_span_eq(inline_ml.find(b"\nhello\nworld"), 1, 6));
// `\A` and `\z` stay pinned to whole-buffer bounds even in multiline mode.
let az: PcreMatcher = compile_pcre_with("\\Abar\\z", PcreOptions { multi_line: true, case_insensitive: false, dot_all: false, crlf: false, need_captures: true, script_extensions: true })?;
assert!(!az.is_match(b"foo\nbar\nbaz"));
assert!(az.is_match(b"bar"));
let opt_nl: PcreMatcher = compile_pcre("bar\\Z")?;
assert!(opt_nl.is_match(b"bar"));
assert!(opt_nl.is_match(b"bar\n"));
assert!(!opt_nl.is_match(b"bar\n\n"));
Ok(())
});
}

#[test]
fn pcre_dot_all_flag_via_pcreoptions_and_inline_s() {
rt::testing::check(|| {
let no_s: PcreMatcher = compile_pcre("a.b")?;
assert!(!no_s.is_match(b"a\nb"));
let opt_s: PcreMatcher = compile_pcre_with("a.b", PcreOptions { dot_all: true, case_insensitive: false, multi_line: false, crlf: false, need_captures: true, script_extensions: true })?;
assert!(pcre_span_eq(opt_s.find(b"a\nb"), 0, 3));
let inline_s: PcreMatcher = compile_pcre("(?s)a.*?b")?;
assert!(pcre_span_eq(inline_s.find(b"a\n\nb\nb"), 0, 4));
Ok(())
});
}

#[test]
fn pcre_word_boundaries_b_and_b_including_inside_lookarounds() {
rt::testing::check(|| {
let wb: PcreMatcher = compile_pcre("\\bcat\\b")?;
assert!(pcre_span_eq(wb.find(b"concatenate cat!"), 12, 15));
assert!(!wb.is_match(b"concatenate"));
let nwb: PcreMatcher = compile_pcre("\\Bcat\\B")?;
assert!(pcre_span_eq(nwb.find(b"cat scatter"), 5, 8));
assert!(!nwb.is_match(b"cat"));
let lb_wb: PcreMatcher = compile_pcre("(?<=\\bfoo)bar")?;
assert!(pcre_span_eq(lb_wb.find(b"xfoobar foobar"), 11, 14));
Ok(())
});
}

#[test]
fn pcre_character_classes_posix_unicode_properties_and_literal_pcre2_operators() {
rt::testing::check(|| {
// PCRE2 treats && and ~~ inside [...] as literal characters, not Rust set operators.
let amp: PcreMatcher = compile_pcre("[a&&b]+(?=!)")?;
assert!(pcre_span_eq(amp.find(b"xyz a&b!"), 4, 7));
assert!(pcre_refused("[a--b]"));
let posix: PcreMatcher = compile_pcre("(?<=[[:alpha:]])[[:digit:]]+")?;
assert!(pcre_span_eq(posix.find(b"123 a456"), 5, 8));
let ucd: PcreMatcher = compile_pcre("(?<=\\p{Lu})\\p{Ll}+")?;
assert!(pcre_span_eq(ucd.find(b"abc Hello"), 5, 9));
Ok(())
});
}

#[test]
fn pcre_utf_8_multi_byte_scalars_across_lookahead_lookbehind_backrefs_and_find_at() {
rt::testing::check(|| {
// 2-byte é, 3-byte 中, 4-byte 😀.
let m: PcreMatcher = compile_pcre("(?<=é)(.)(?=😀)")?;
let hay: Str = Str::lit("é中😀");
// é = bytes 0..2, 中 = bytes 2..5, 😀 = bytes 5..9.
assert!(pcre_span_eq(m.find(hay.as_bytes()), 2, 5));
// Variable-width lookbehind over multi-byte scalars.
let vlb: PcreMatcher = compile_pcre("(?<=é|é中)😀")?;
assert!(pcre_span_eq(vlb.find(hay.as_bytes()), 5, 9));
// Multi-byte backreference.
let br: PcreMatcher = compile_pcre("(😀|中)-\\1")?;
assert!(pcre_span_eq(br.find("😀-😀".as_bytes()), 0, 9));
assert!(!br.is_match("😀-中".as_bytes()));
// find_at starting in the middle of a multi-byte scalar aligns forward cleanly.
let dot: PcreMatcher = compile_pcre(".")?;
assert!(pcre_span_eq(dot.find_at(hay.as_bytes(), 1), 2, 5));
Ok(())
});
}

#[test]
fn pcre_invalid_utf_8_bytes_in_raw_byte_haystack_are_skipped_safely() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("(?<=ok)123")?;
let mut raw: Vec<u8> = Vec::new();
raw.push(0xff);
raw.push(0x80);
raw.push(b'o');
raw.push(b'k');
raw.push(b'1');
raw.push(b'2');
raw.push(b'3');
raw.push(0xc0);
assert!(pcre_span_eq(m.find(&raw[..raw.len()]), 4, 7));
// Lookbehind across an ill-formed UTF-8 byte must not match.
let m2: PcreMatcher = compile_pcre("(?<=.)x")?;
let mut bad: Vec<u8> = Vec::new();
bad.push(0xff);
bad.push(b'x');
assert!(!m2.is_match(&bad[..bad.len()]));
Ok(())
});
}

#[test]
fn pcre_nested_lookarounds_across_all_four_directions() {
rt::testing::check(|| {
// Lookbehind inside lookbehind.
let lb_lb: PcreMatcher = compile_pcre("(?<=(?<=a)b)c")?;
assert!(pcre_span_eq(lb_lb.find(b"xbc abc"), 6, 7));
assert!(!lb_lb.is_match(b"xbc"));
// Lookahead inside lookbehind.
let la_lb: PcreMatcher = compile_pcre("(?<=a(?=b))b")?;
assert!(pcre_span_eq(la_lb.find(b"ab"), 1, 2));
assert!(!la_lb.is_match(b"ac"));
// Lookbehind inside lookahead.
let lb_la: PcreMatcher = compile_pcre("(?=(?<=f)oo)oo")?;
assert!(pcre_span_eq(lb_la.find(b"boo foo"), 5, 7));
assert!(!lb_la.is_match(b"boo"));
// Lookahead inside lookahead.
let la_la: PcreMatcher = compile_pcre("(?=.{3}(?=d))abc")?;
assert!(pcre_span_eq(la_la.find(b"abcd"), 0, 3));
assert!(!la_la.is_match(b"abce"));
Ok(())
});
}

#[test]
fn pcre_empty_matches_and_zero_width_repetition_loops_terminate_cleanly() {
rt::testing::check(|| {
let empty: PcreMatcher = compile_pcre("")?;
assert!(pcre_span_eq(empty.find(b""), 0, 0));
assert!(pcre_span_eq(empty.find(b"abc"), 0, 0));
// Zero-width lookahead and lookbehind matches, including at EOF.
let zla: PcreMatcher = compile_pcre("(?=foo)")?;
assert!(pcre_span_eq(zla.find(b"xxfoo"), 2, 2));
let zlb: PcreMatcher = compile_pcre("(?<=foo)")?;
assert!(pcre_span_eq(zlb.find(b"foo"), 3, 3));
// Nullable repeat bodies must break empty-match loops without hanging.
let r1: PcreMatcher = compile_pcre("(a*)*b")?;
assert!(pcre_span_eq(r1.find(b"aab"), 0, 3));
assert!(!r1.is_match(b"aaaa"));
let r2: PcreMatcher = compile_pcre("(a*)+")?;
assert!(pcre_span_eq(r2.find(b"b"), 0, 0));
assert!(pcre_span_eq(r2.find(b"aa"), 0, 2));
// The empty first alternative wins: one zero-width iteration then exit (PCRE2/Rust), so
// the match is empty rather than backtracking into `a`.
let r3: PcreMatcher = compile_pcre("(|a)*")?;
assert!(pcre_span_eq(r3.find(b"ab"), 0, 0));
let r4: PcreMatcher = compile_pcre("(?=a)*b")?;
assert!(pcre_span_eq(r4.find(b"b"), 0, 1));
Ok(())
});
}

#[test]
fn pcre_unbounded_m_exits_on_a_zero_width_m_th_iteration() {
rt::testing::check(|| {
// Greedy, lazy, and possessive {2,} stop once the 2nd iteration matches zero width,
// without entering a 3rd iteration (matching PCRE2).
let greedy_two: PcreMatcher = compile_pcre("^(?:a|\\1b|()){2,}")?;
assert!(pcre_span_eq(greedy_two.find(b"ab"), 0, 1));
let greedy_two_backtrack: PcreMatcher = compile_pcre("^(?:a|\\1b|()){2,}$")?;
assert!(pcre_span_eq(greedy_two_backtrack.find(b"ab"), 0, 2));
let possessive_two: PcreMatcher = compile_pcre("^(?:a|\\1b|()){2,}+")?;
assert!(pcre_span_eq(possessive_two.find(b"ab"), 0, 1));
let possessive_two_end: PcreMatcher = compile_pcre("^(?:a|\\1b|()){2,}+$")?;
assert!(!possessive_two_end.is_match(b"ab"));
let possessive_two_tail: PcreMatcher = compile_pcre("^(?:a|\\1b|()){2,}+b$")?;
assert!(pcre_span_eq(possessive_two_tail.find(b"ab"), 0, 2));
// {3,} allows a zero-width 2nd iteration (below min) but exits on a zero-width 3rd iteration.
let greedy_three: PcreMatcher = compile_pcre("^(?:a|\\1b|()){3,}")?;
assert!(pcre_span_eq(greedy_three.find(b"ab"), 0, 2));
assert!(pcre_span_eq(greedy_three.find(b"aab"), 0, 2));
// Lookahead capture plus backreference: the 2nd iteration cannot feed a 3rd after zero width.
let look_greedy: PcreMatcher = compile_pcre("^(?:a|(?=(b))|\\1){2,}$")?;
assert!(!look_greedy.is_match(b"ab"));
let look_lazy: PcreMatcher = compile_pcre("^(?:a|(?=(b))|\\1){2,}?$")?;
assert!(!look_lazy.is_match(b"ab"));
let look_three: PcreMatcher = compile_pcre("^(?:a|(?=(b))|\\1){3,}$")?;
assert!(pcre_span_eq(look_three.find(b"ab"), 0, 2));
assert!(!look_three.is_match(b"aab"));
// Lazy {2,}? and {3,}? backtrack inside the m-th iteration instead of starting iteration m + 1.
let lazy_two: PcreMatcher = compile_pcre("^(?:a|()|b){2,}?$")?;
let Some(lazy_two_groups) = lazy_two.captures_at(b"ab", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(lazy_two_groups[0], 0, 2));
assert!(matches!(lazy_two_groups[1], None));
let lazy_three: PcreMatcher = compile_pcre("^(?:a|()|b){3,}?$")?;
let Some(lazy_three_aab) = lazy_three.captures_at(b"aab", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(lazy_three_aab[0], 0, 3));
assert!(matches!(lazy_three_aab[1], None));
let Some(lazy_three_ab) = lazy_three.captures_at(b"ab", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(lazy_three_ab[0], 0, 2));
assert!(pcre_span_eq(lazy_three_ab[1], 1, 1));
// Greedy {2,} backtracks past a zero-width 2nd iteration, leaving group 1 unset.
let look_choice: PcreMatcher = compile_pcre("^(?:a|(?=(b))|b){2,}$")?;
let Some(look_choice_groups) = look_choice.captures_at(b"ab", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(look_choice_groups[0], 0, 2));
assert!(matches!(look_choice_groups[1], None));
// Bounded {2,4} stays unrolled and continues past a zero-width 2nd iteration (matching PCRE2).
let bounded_look: PcreMatcher = compile_pcre("^(?:a|(?=(b))|\\1){2,4}$")?;
let Some(bounded_look_groups) = bounded_look.captures_at(b"ab", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(bounded_look_groups[0], 0, 2));
assert!(pcre_span_eq(bounded_look_groups[1], 1, 2));
let bounded_lazy: PcreMatcher = compile_pcre("^(?:a|()|b){2,4}?$")?;
let Some(bounded_lazy_groups) = bounded_lazy.captures_at(b"ab", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(bounded_lazy_groups[0], 0, 2));
assert!(pcre_span_eq(bounded_lazy_groups[1], 1, 1));
let bounded_possessive: PcreMatcher = compile_pcre("^(?:a|\\1b|()){2,4}+b$")?;
assert!(!bounded_possessive.is_match(b"ab"));
// Nullable and capture-group {2,} semantics on "", "a", and "aa".
let optional_cap: PcreMatcher = compile_pcre("^(a?){2,}")?;
let Some(optional_empty) = optional_cap.captures_at(b"", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(optional_empty[0], 0, 0));
assert!(pcre_span_eq(optional_empty[1], 0, 0));
let Some(optional_one) = optional_cap.captures_at(b"a", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(optional_one[0], 0, 1));
assert!(pcre_span_eq(optional_one[1], 1, 1));
let Some(optional_two) = optional_cap.captures_at(b"aa", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(optional_two[0], 0, 2));
assert!(pcre_span_eq(optional_two[1], 2, 2));
let noncap_first: PcreMatcher = compile_pcre("^(?:a|){2,}")?;
assert!(pcre_span_eq(noncap_first.find(b""), 0, 0));
assert!(pcre_span_eq(noncap_first.find(b"a"), 0, 1));
assert!(pcre_span_eq(noncap_first.find(b"aa"), 0, 2));
let noncap_empty_first: PcreMatcher = compile_pcre("^(?:|a){2,}")?;
assert!(pcre_span_eq(noncap_empty_first.find(b""), 0, 0));
assert!(pcre_span_eq(noncap_empty_first.find(b"a"), 0, 0));
assert!(pcre_span_eq(noncap_empty_first.find(b"aa"), 0, 0));
let cap_first: PcreMatcher = compile_pcre("^(a|){2,}")?;
let Some(cap_first_one) = cap_first.captures_at(b"a", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(cap_first_one[0], 0, 1));
assert!(pcre_span_eq(cap_first_one[1], 1, 1));
let Some(cap_first_two) = cap_first.captures_at(b"aa", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(cap_first_two[0], 0, 2));
assert!(pcre_span_eq(cap_first_two[1], 2, 2));
let cap_empty_greedy: PcreMatcher = compile_pcre("^(|a){2,}$")?;
let Some(empty_greedy_one) = cap_empty_greedy.captures_at(b"a", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(empty_greedy_one[0], 0, 1));
assert!(pcre_span_eq(empty_greedy_one[1], 1, 1));
let Some(empty_greedy_two) = cap_empty_greedy.captures_at(b"aa", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(empty_greedy_two[0], 0, 2));
assert!(pcre_span_eq(empty_greedy_two[1], 2, 2));
let cap_empty_lazy: PcreMatcher = compile_pcre("^(|a){2,}?$")?;
let Some(empty_lazy_one) = cap_empty_lazy.captures_at(b"a", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(empty_lazy_one[0], 0, 1));
assert!(pcre_span_eq(empty_lazy_one[1], 0, 1));
let Some(empty_lazy_two) = cap_empty_lazy.captures_at(b"aa", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(empty_lazy_two[0], 0, 2));
assert!(pcre_span_eq(empty_lazy_two[1], 1, 2));
let cap_empty_possessive: PcreMatcher = compile_pcre("^(|a){2,}+$")?;
assert!(pcre_span_eq(cap_empty_possessive.find(b""), 0, 0));
assert!(!cap_empty_possessive.is_match(b"a"));
assert!(!cap_empty_possessive.is_match(b"aa"));
Ok(())
});
}

#[test]
fn pcre_unbounded_m_does_not_duplicate_zero_width_exit() {
rt::testing::check(|| {
let mut abc_22: Vec<u8> = Vec::with_capacity(66);
for _i in 0u64..22 {
abc_22.push(b'a');
abc_22.push(b'b');
abc_22.push(b'c');
}
let greedy_two: PcreMatcher = compile_pcre("^(?:(?:(?|(?:(?!\\1)a|(?!\\1)()){2,}b|(c)))+d|a)")?;
assert!(pcre_span_eq(greedy_two.try_find(&abc_22)?, 0, 1));
let lazy_two: PcreMatcher = compile_pcre("^(?:(?:(?|(?:(?!\\1)a|(?!\\1)()){2,}?b|(c)))+d|a)")?;
assert!(pcre_span_eq(lazy_two.try_find(&abc_22)?, 0, 1));
let greedy_plus: PcreMatcher = compile_pcre("^(?:(?:(?|(?:(?!\\1)())+ab|(c)))+d|a)")?;
assert!(pcre_span_eq(greedy_plus.try_find(&abc_22)?, 0, 1));
let lazy_plus: PcreMatcher = compile_pcre("^(?:(?:(?|(?:(?!\\1)())+?ab|(c)))+d|a)")?;
assert!(pcre_span_eq(lazy_plus.try_find(&abc_22)?, 0, 1));
let chained_empty: PcreMatcher = compile_pcre("^(?:(?:){2,}a)+d|^a")?;
assert!(pcre_span_eq(chained_empty.try_find(b"aaaaaaaaaaaaaaaaaaaaaa")?, 0, 1));
Ok(())
});
}

#[test]
fn pcre_captures_at_restores_failed_branches_and_supports_stepping() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("((a)c)?(a)(b)")?;
let Some(groups) = m.captures_at(b"zzab", 0) else { panic!("pattern assertion failed") };
assert_eq!(groups.len() as u64, 5);
assert!(pcre_span_eq(groups[0], 2, 4));
assert!(matches!(groups[1], None));
assert!(matches!(groups[2], None));
assert!(pcre_span_eq(groups[3], 2, 3));
assert!(pcre_span_eq(groups[4], 3, 4));
let m2: PcreMatcher = compile_pcre("(\\w+)=(\\d+)")?;
let hay: Str = Str::lit("a=1 b=22");
let Some(g1) = m2.captures_at(hay.as_bytes(), 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(g1[0], 0, 3));
assert!(pcre_span_eq(g1[1], 0, 1));
assert!(pcre_span_eq(g1[2], 2, 3));
let Some(g2) = m2.captures_at(hay.as_bytes(), 3) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(g2[0], 4, 8));
assert!(pcre_span_eq(g2[1], 4, 5));
assert!(pcre_span_eq(g2[2], 6, 8));
assert!(matches!(m2.captures_at(hay.as_bytes(), hay.len() as u64 + 1), None));
Ok(())
});
}

#[test]
fn pcre_inline_flags_scoping_free_spacing_and_comments() {
rt::testing::check(|| {
let scoped: PcreMatcher = compile_pcre("(?i:foo)bar")?;
assert!(scoped.is_match(b"FOObar"));
assert!(!scoped.is_match(b"FOOBAR"));
let ext: PcreMatcher = compile_pcre("(?x) (?<= fn \\s ) # prefix\n \\w+ (?= \\( )")?;
assert!(pcre_span_eq(ext.find(b"fn hello(x)"), 3, 8));
let comment: PcreMatcher = compile_pcre("foo(?#ignore this)bar")?;
assert!(pcre_span_eq(comment.find(b"foobar"), 0, 6));
Ok(())
});
}

#[test]
fn pcre_real_world_rg_p_patterns() {
rt::testing::check(|| {
// Method call name between `.` and `(`.
let method: PcreMatcher = compile_pcre("(?<=\\.)[a-z_]+(?=\\()")?;
assert!(pcre_span_eq(method.find(b"vec.push_back(x)"), 4, 13));
// Self-assignment detector `x = x`.
let self_assign: PcreMatcher = compile_pcre("\\b([a-zA-Z_]\\w*)\\s*=\\s*\\1\\b")?;
assert!(pcre_span_eq(self_assign.find(b"let a = b; count = count;"), 11, 24));
assert!(!self_assign.is_match(b"let a = b;"));
// Function name not prefixed with `test_`.
let non_test: PcreMatcher = compile_pcre("(?<=fn )(?!test_)[a-z_]+")?;
assert!(pcre_span_eq(non_test.find(b"fn test_foo() fn real_bar()"), 17, 25));
Ok(())
});
}

#[test]
fn pcre_maximum_ast_nesting_depth_of_250_is_enforced() {
rt::testing::check(|| {
let mut deep250: Str = Str::new();
for _i in 0u64..250 {
deep250.push_str("(");
}
deep250.push_str("a");
for _i in 0u64..250 {
deep250.push_str(")");
}
assert!(pcre_refused(&deep250));
// 249 nested non-capturing groups stays under PCRE2's 250 limit and matches.
let mut ok249: Str = Str::new();
for _i in 0u64..249 {
ok249.push_str("(?:");
}
ok249.push_str("a");
for _i in 0u64..249 {
ok249.push_str(")");
}
let m: PcreMatcher = compile_pcre(&ok249)?;
assert!(pcre_span_eq(m.find(b"xa"), 1, 2));
Ok(())
});
}

#[test]
fn pcre_malformed_syntax_is_refused_cleanly() {
rt::testing::check(|| {
assert!(pcre_refused("(abc"));
assert!(pcre_refused("abc)"));
assert!(pcre_refused("[abc"));
assert!(pcre_refused("*abc"));
assert!(pcre_refused("+abc"));
assert!(pcre_refused("?abc"));
assert!(pcre_refused("a**"));
assert!(pcre_refused("a{3,1}"));
assert!(pcre_refused("(?q)abc"));
assert!(pcre_refused("(?#unclosed"));
Ok(())
});
}

#[test]
fn pcre_redos_catastrophic_backtracking_hits_step_budget_cleanly_without_hanging() {
rt::testing::check(|| {
let evil: Str = pcre_repeat_str("a", 35);
let mut evil_c: Str = evil.clone();
evil_c.push_str("!");
let m1: PcreMatcher = compile_pcre("(a+)+b")?;
assert!(!m1.is_match(evil_c.as_bytes()));
let m2: PcreMatcher = compile_pcre("(a|aa)+b")?;
assert!(!m2.is_match(evil_c.as_bytes()));
let m3: PcreMatcher = compile_pcre("(?=(a+)+b)a")?;
assert!(!m3.is_match(evil_c.as_bytes()));
// Critical safety: budget exhaustion inside negative lookahead must NOT yield a false positive!
let m4: PcreMatcher = compile_pcre("(?!(a+)+b)a")?;
assert!(!m4.is_match(evil_c.as_bytes()));
Ok(())
});
}

#[test]
fn pcre_lead_byte_skip_preserves_semantics_with_lookarounds_and_backrefs() {
rt::testing::check(|| {
let m1: PcreMatcher = compile_pcre("foo(?=bar)")?;
assert!(pcre_span_eq(m1.find(b"zzzzzz foobaz zzz foobar"), 18, 21));
let m2: PcreMatcher = compile_pcre("tag=(\\w+):\\1")?;
assert!(pcre_span_eq(m2.find(b"xx tag=a:b yy tag=ok:ok"), 14, 23));
// Anchored pattern with leading literal must never match after byte 0.
let m3: PcreMatcher = compile_pcre("^foo(?=bar)")?;
assert!(pcre_span_eq(m3.find(b"foobar"), 0, 3));
assert!(!m3.is_match(b"xfoobar"));
Ok(())
});
}

#[test]
fn pcre_pass2_capture_names_capture_index_p_name_k_name_k_and_crlf_mode() {
rt::testing::check(|| {
// Named capture map exposure (`capture_names` + `capture_index`).
let mn: PcreMatcher = compile_pcre("<(?<tag>[a-z]+)>(.*)</\\k<tag>>")?;
let names = mn.capture_names();
assert!(names.len() == 2 && names[0] == "tag" && names[1] == "");
assert!(matches!(mn.capture_index("tag"), Some(1)));
assert!(matches!(mn.capture_index("missing"), None));
assert!(matches!(mn.capture_index(""), None));
// `(?P=name)` Python backref (including trailing quantifier) and `\k'name'` / `\k{name}`.
let py: PcreMatcher = compile_pcre("(?P<w>\\w+) (?P=w)+")?;
assert!(pcre_span_eq(py.find(b"foo foofoo"), 0, 10));
assert!(!py.is_match(b"foo bar"));
let sq: PcreMatcher = compile_pcre("(?<w>\\w+) \\k'w'")?;
assert!(pcre_span_eq(sq.find(b"bar bar"), 0, 7));
assert!(!sq.is_match(b"bar baz"));
let br: PcreMatcher = compile_pcre("(?<w>\\w+) \\k{w}")?;
assert!(pcre_span_eq(br.find(b"ok ok"), 0, 5));
// Atomic groups `(?>...)` commit and never backtrack internally.
let at_fail: PcreMatcher = compile_pcre("(?>a+)ab")?;
assert!(!at_fail.is_match(b"aaab"));
let at_ok: PcreMatcher = compile_pcre("(?>a+)b")?;
assert!(pcre_span_eq(at_ok.find(b"aaab"), 0, 4));
let at_alt: PcreMatcher = compile_pcre("(?>a|ab)c")?;
assert!(!at_alt.is_match(b"abc"));
let at_outer: PcreMatcher = compile_pcre("(?>a|b)x|(?>a)y")?;
assert!(pcre_span_eq(at_outer.find(b"ay"), 0, 2));
// `\K` resets match start while preserving backtracking undo on failed branches.
let k1: PcreMatcher = compile_pcre("abc\\Kdef")?;
assert!(pcre_span_eq(k1.find(b"abcdef"), 3, 6));
let k_bt: PcreMatcher = compile_pcre("a\\Kb|ac")?;
assert!(pcre_span_eq(k_bt.find(b"ac"), 0, 2));
let k_zero: PcreMatcher = compile_pcre("abc\\K")?;
assert!(pcre_span_eq(k_zero.find(b"abcdef"), 3, 3));
// Multiline CRLF mode (`^`, `$`, and `.` excluding `\r` unless `dot_all`).
let crlf_m: PcreMatcher = compile_pcre_with("^foo$", PcreOptions { multi_line: true, crlf: true, case_insensitive: false, dot_all: false, need_captures: true, script_extensions: true })?;
assert!(pcre_span_eq(crlf_m.find(b"foo\r\nbar\r\n"), 0, 3));
let crlf_two: PcreMatcher = compile_pcre_with("^foo$\\r?\\n^bar$", PcreOptions { multi_line: true, crlf: true, case_insensitive: false, dot_all: false, need_captures: true, script_extensions: true })?;
assert!(pcre_span_eq(crlf_two.find(b"foo\r\nbar\r\n"), 0, 8));
let crlf_dot: PcreMatcher = compile_pcre_with("foo.", PcreOptions { multi_line: true, crlf: true, case_insensitive: false, dot_all: false, need_captures: true, script_extensions: true })?;
assert!(!crlf_dot.is_match(b"foo\r\nbar\r\n"));
let crlf_dotall: PcreMatcher = compile_pcre_with("foo..bar", PcreOptions { multi_line: true, dot_all: true, crlf: true, case_insensitive: false, need_captures: true, script_extensions: true })?;
assert!(pcre_span_eq(crlf_dotall.find(b"foo\r\nbar\r\n"), 0, 8));
Ok(())
});
}

#[test]
fn pcre_audit_12_atomic_capture_commit_on_loop_re_entry_empty_repeat_dos_allows_whole_buf_and_needs_pcre() {
rt::testing::check(|| {
// A12-P0-1: re-entering an already-matched capture group in a loop must not trap or corrupt `\1`.
let m_loop1: PcreMatcher = compile_pcre("(?:(a\\1?)|b)+")?;
assert!(pcre_span_eq(m_loop1.find(b"aba"), 0, 3));
assert!(pcre_span_eq(m_loop1.find(b"abaa"), 0, 4));
let m_loop2: PcreMatcher = compile_pcre("^(a(?:\\1|b))+$")?;
assert!(!m_loop2.is_match(b"aba"));
assert!(m_loop2.is_match(b"abab"));
assert!(m_loop2.is_match(b"abaab"));
// A12-P1-1: nested empty bounded repeats must refuse immediately before lowering.
assert!(pcre_refused("((((?:){1024}){1024}){1024}){1024}"));
assert!(pcre_refused("((?:){500}){500}"));
// A12-P1-3: `Parsed.allows_whole_buf` rejects `Part.Not`, anchors, and word boundaries.
assert!(!parse_unicode("[0-9](?!\\s)")?.allows_whole_buf());
assert!(!parse_unicode("foo$")?.allows_whole_buf());
assert!(!parse_unicode("^foo")?.allows_whole_buf());
assert!(!parse_unicode("\\bfoo\\b")?.allows_whole_buf());
assert!(parse_unicode("[0-9]+")?.allows_whole_buf());
assert!(parse_unicode("[$][0-9]+")?.allows_whole_buf());
// A12-P2-3: nested `[...]`, `(?x)` `#` comments, `\Z`, `(?:ab)++`, `(?>...)`, `(?P=...)`, `\k'...'`, `\K`.
assert!(!needs_pcre("[[a-z]--[\\1]]"));
assert!(!needs_pcre("(?x) foo # \\1 (?=bar)\n bar"));
assert!(!needs_pcre("a++"));
assert!(needs_pcre("foo\\Z"));
assert!(needs_pcre("(?:ab)++"));
assert!(needs_pcre("(a){1,3}+"));
assert!(needs_pcre("(?>a+)b"));
assert!(needs_pcre("(?P<w>\\w+) (?P=w)"));
assert!(needs_pcre("(?<w>\\w+) \\k'w'"));
assert!(needs_pcre("abc\\Kdef"));
Ok(())
});
}

#[test]
fn pcre_prefilter_soundness_01_i_unicode_long_s_and_kelvin_sign_in_lookbehind_and_literals() {
rt::testing::check(|| {
// `ſ` (U+017F) folds with `s`/`S`; `K` (U+212A) folds with `k`/`K`.
let m1: PcreMatcher = compile_pcre_with("(?<=struct )pcre[a-z]+", PcreOptions { case_insensitive: true, multi_line: false, dot_all: false, crlf: false, need_captures: true, script_extensions: true })?;
assert!(pcre_span_eq(m1.find("ſtruct PcrePlan".as_bytes()), 8, 16));
assert!(pcre_span_eq(m1.find(b"STRUCT pcreFoo"), 7, 14));
assert!(!m1.is_match(b"truct pcreFoo"));
// Pattern whose only literal bytes are `s` and `k` under `-i` must never drop `ſ`/`K`.
let m2: PcreMatcher = compile_pcre_with("(?<=s)k", PcreOptions { case_insensitive: true, multi_line: false, dot_all: false, crlf: false, need_captures: true, script_extensions: true })?;
assert!(pcre_span_eq(m2.find("ſK".as_bytes()), 2, 5));
assert!(pcre_span_eq(m2.find("sK".as_bytes()), 1, 4));
assert!(pcre_span_eq(m2.find("ſk".as_bytes()), 2, 3));
assert!(pcre_span_eq(m2.find(b"SK"), 1, 2));
let m3: PcreMatcher = compile_pcre_with("(?<=k)s", PcreOptions { case_insensitive: true, multi_line: false, dot_all: false, crlf: false, need_captures: true, script_extensions: true })?;
assert!(pcre_span_eq(m3.find("Kſ".as_bytes()), 3, 5));
assert!(pcre_span_eq(m3.find("KS".as_bytes()), 3, 4));
// Inline `(?i)` with standalone `s` / `k` must still match `ſ` / `K`.
let m4: PcreMatcher = compile_pcre("(?i)sk")?;
assert!(pcre_span_eq(m4.find("xxſKyy".as_bytes()), 2, 7));
assert!(pcre_span_eq(m4.find(b"xxSKyy"), 2, 4));
Ok(())
});
}

#[test]
fn pcre_prefilter_soundness_02_negative_lookarounds_never_poison_required_literals() {
rt::testing::check(|| {
let m1: PcreMatcher = compile_pcre("(?<!mut )\\bfn [a-z_]+_new\\b")?;
assert!(pcre_span_eq(m1.find(b"fn foo_new()"), 0, 10));
assert!(!m1.is_match(b"mut fn foo_new()"));
// Only literal is inside negative lookahead -> must still match haystacks lacking it!
let m2: PcreMatcher = compile_pcre("^(?!forb)[a-z]{4}")?;
assert!(pcre_span_eq(m2.find(b"test"), 0, 4));
assert!(!m2.is_match(b"forb"));
// Positive lookahead nested inside negative lookahead must NEVER be extracted.
let m3: PcreMatcher = compile_pcre("(?!x(?=NEEDLE))[a-z]+")?;
assert!(pcre_span_eq(m3.find(b"hello"), 0, 5));
// Negative lookbehind with literal must NEVER require that literal.
let m4: PcreMatcher = compile_pcre("(?<!PREFIX_)[0-9]+")?;
assert!(pcre_span_eq(m4.find(b"42"), 0, 2));
Ok(())
});
}

#[test]
fn pcre_prefilter_soundness_03_k_match_start_reset_across_find_at_and_multiple_matches() {
rt::testing::check(|| {
let m1: PcreMatcher = compile_pcre("pub fn \\K[a-z_]+_at\\b")?;
let line: Str = Str::lit("pub fn find_at() pub fn match_at()");
assert!(pcre_span_eq(m1.find_at(line.as_bytes(), 0), 7, 14));
assert!(pcre_span_eq(m1.find_at(line.as_bytes(), 14), 24, 32));
assert!(matches!(m1.find_at(line.as_bytes(), 32), None));
// Lookbehind + `\K` combination.
let m2: PcreMatcher = compile_pcre("(?<=pub )fn \\K[a-z]+")?;
assert!(pcre_span_eq(m2.find(b"pub fn alpha"), 7, 12));
assert!(!m2.is_match(b"fn alpha"));
// Zero-width match after `\K` at end of line.
let m3: PcreMatcher = compile_pcre("foo\\K$")?;
assert!(pcre_span_eq(m3.find(b"foo"), 3, 3));
Ok(())
});
}

#[test]
fn pcre_prefilter_soundness_04_alternations_with_and_without_empty_branches() {
rt::testing::check(|| {
// Alternation where every branch has a literal (`AltLits` path).
let m1: PcreMatcher = compile_pcre("(?:priv fn |pub fn )(?=[a-z_]+_init\\b)")?;
assert!(pcre_span_eq(m1.find(b"  priv fn table_init()"), 2, 10));
assert!(pcre_span_eq(m1.find(b"  pub fn cache_init()"), 2, 9));
assert!(!m1.is_match(b"  fn cache_init()"));
// Alternation with an empty branch must NEVER skip lines without the other branch's literal.
let m2: PcreMatcher = compile_pcre("(?:REQUIRED_LIT|)(?=a)")?;
assert!(pcre_span_eq(m2.find(b"a"), 0, 0));
assert!(pcre_span_eq(m2.find(b"REQUIRED_LITa"), 0, 12));
// Alternation with one wildcard branch must NEVER require the other branch's literal.
let m3: PcreMatcher = compile_pcre("alpha(?=1)|[0-9]+(?=x)")?;
assert!(pcre_span_eq(m3.find(b"99x"), 0, 2));
assert!(pcre_span_eq(m3.find(b"alpha1"), 0, 5));
Ok(())
});
}

#[test]
fn pcre_prefilter_soundness_05_optional_quantifiers_never_contribute_required_literals() {
rt::testing::check(|| {
let m1: PcreMatcher = compile_pcre("(?:prefix_)?(?=[0-9])[0-9]+")?;
assert!(pcre_span_eq(m1.find(b"123"), 0, 3));
assert!(pcre_span_eq(m1.find(b"prefix_123"), 0, 10));
let m2: PcreMatcher = compile_pcre("(?:xyz)*[a-z]+(?=!)")?;
assert!(pcre_span_eq(m2.find(b"ok!"), 0, 2));
let m3: PcreMatcher = compile_pcre("(?:abc){0,3}(?<=^)[0-9]+")?;
assert!(pcre_span_eq(m3.find(b"7"), 0, 1));
// `min >= 2` repeats ARE sound.
let m4: PcreMatcher = compile_pcre("a{3}(?=b)")?;
assert!(pcre_span_eq(m4.find(b"xxaaab"), 2, 5));
assert!(!m4.is_match(b"xxaab"));
Ok(())
});
}

#[test]
fn pcre_prefilter_soundness_06_positive_lookbehind_find_at_with_lookbehind_bytes_before_at() {
rt::testing::check(|| {
let m1: PcreMatcher = compile_pcre("(?<=fn )[a-z_]+(?=\\()")?;
let line: Str = Str::lit("fn alpha() fn beta()");
// `at = 3` sits right AFTER `"fn "` at `0..3` — must still find `alpha` at `3..8`!
assert!(pcre_span_eq(m1.find_at(line.as_bytes(), 3), 3, 8));
assert!(pcre_span_eq(m1.find_at(line.as_bytes(), 8), 14, 18));
assert!(matches!(m1.find_at(line.as_bytes(), 18), None));
// Lookbehind ending at EOF (`pos == hay.len`).
let m2: PcreMatcher = compile_pcre("(?<=fn )$")?;
assert!(pcre_span_eq(m2.find(b"fn "), 3, 3));
assert!(pcre_span_eq(m2.find_at(b"fn ", 3), 3, 3));
// Variable-width positive lookbehind with trailing literal (`(?<=a?fn )`).
let m3: PcreMatcher = compile_pcre("(?<=a?fn )[a-z]+")?;
assert!(pcre_span_eq(m3.find(b"fn x"), 3, 4));
assert!(pcre_span_eq(m3.find(b"afn y"), 4, 5));
assert!(pcre_span_eq(m3.find_at(b"fn x", 3), 3, 4));
Ok(())
});
}

#[test]
fn pcre_prefilter_soundness_07_positive_lookahead_intersection_and_pos_masks() {
rt::testing::check(|| {
let m1: PcreMatcher = compile_pcre("(?=[A-Z][a-z]+[A-Z])[A-Za-z]{20,}")?;
assert!(!m1.is_match(b"ShortCamelCase"));
assert!(!m1.is_match(b"ALLUPPERCASEIDENTIFIERS"));
assert!(!m1.is_match(b"alllowercaseidentifiers"));
assert!(pcre_span_eq(m1.find(b"x = VeryLongCamelCaseName;"), 4, 25));
// Multiple short CamelCase tokens before a real match on the same line.
let line: Str = Str::lit("let Vec = Option(SuperLongCamelCaseIdent);");
assert!(pcre_span_eq(m1.find(line.as_bytes()), 17, 40));
// Zero-width positive lookahead.
let m2: PcreMatcher = compile_pcre("(?=NEEDLE)")?;
assert!(pcre_span_eq(m2.find(b"abcNEEDLEdef"), 3, 3));
assert!(!m2.is_match(b"abcneed"));
Ok(())
});
}

#[test]
fn pcre_prefilter_soundness_08_backrefs_with_unicode_word_start_and_cross_width_i_fold() {
rt::testing::check(|| {
// Word-start AVX2 scanner must handle pure ASCII AND Unicode non-ASCII words cleanly.
let m1: PcreMatcher = compile_pcre("\\b(\\w+)\\s+\\1\\b")?;
assert!(pcre_span_eq(m1.find(b"the the"), 0, 7));
assert!(pcre_span_eq(m1.find(b"a b c foo   foo d"), 6, 15));
assert!(pcre_span_eq(m1.find("αβ αβ".as_bytes()), 0, 9));
assert!(pcre_span_eq(m1.find("café café".as_bytes()), 0, 11));
assert!(!m1.is_match(b"foobar foo"));
// Cross-width Unicode case-insensitive backreference: `'ſ'` (2B) matches `'s'` (1B) -> total 3B!
// Ensures `min_bytes` never overestimates backref width under `icase && unicode`.
let m2: PcreMatcher = compile_pcre_with("([ſ])\\1", PcreOptions { case_insensitive: true, multi_line: false, dot_all: false, crlf: false, need_captures: true, script_extensions: true })?;
assert!(pcre_span_eq(m2.find("ſs".as_bytes()), 0, 3));
assert!(pcre_span_eq(m2.find("sſ".as_bytes()), 0, 3));
// Kelvin sign `'K'` (3B) <-> `'k'` (1B) -> total 2B for `"kk"`!
let m3: PcreMatcher = compile_pcre_with("([K])\\1", PcreOptions { case_insensitive: true, multi_line: false, dot_all: false, crlf: false, need_captures: true, script_extensions: true })?;
assert!(pcre_span_eq(m3.find(b"kk"), 0, 2));
assert!(pcre_span_eq(m3.find("Kk".as_bytes()), 0, 4));
Ok(())
});
}

#[test]
fn pcre_prefilter_soundness_09_auto_possessification_never_breaks_backtracking() {
rt::testing::check(|| {
// Non-disjoint follow MUST backtrack.
let m1: PcreMatcher = compile_pcre("a+a")?;
assert!(pcre_span_eq(m1.find(b"aaa"), 0, 3));
// Lookbehind trailing `a{1,5}` MUST backtrack to `target_pos` (never overshoot into `hay[target_pos..]`).
let m2: PcreMatcher = compile_pcre("(?<=a{1,5})a")?;
assert!(pcre_span_eq(m2.find(b"aaaa"), 1, 2));
// Negative lookahead after `a+` MUST backtrack (`a+` takes `a` then `a`, avoiding `ab` at 2).
let m3: PcreMatcher = compile_pcre("a+(?!ab)a")?;
assert!(pcre_span_eq(m3.find(b"aaab"), 0, 2));
let m3b: PcreMatcher = compile_pcre("a+(?!ab)aab")?;
assert!(pcre_span_eq(m3b.find(b"aaab"), 0, 4));
// Non-disjoint backref (`(\w+)\w+\1`) MUST backtrack group 1.
let m4: PcreMatcher = compile_pcre("(\\w+)\\w+\\1")?;
assert!(pcre_span_eq(m4.find(b"abXab"), 0, 5));
assert!(pcre_span_eq(m4.find(b"aaaaa"), 0, 5));
// Case-insensitive backref where group 1 is case-sensitive `(a)` and `\1` is `(?i:\1)`:
// `(?i:\1)` can match `'A'`, so `A+` before `(?i:\1)` is NOT disjoint and MUST backtrack!
let m5: PcreMatcher = compile_pcre("(a)A+(?i:\\1)")?;
assert!(pcre_span_eq(m5.find(b"aAA"), 0, 3));
Ok(())
});
}

#[test]
fn pcre_prefilter_soundness_10_mixed_inline_flags_i_and_i() {
rt::testing::check(|| {
let m1: PcreMatcher = compile_pcre("foo(?i:bar)(?-i:Baz)(?=!)")?;
assert!(pcre_span_eq(m1.find(b"xxfooBARBaz!yy"), 2, 11));
assert!(!m1.is_match(b"xxFOObarBaz!yy"));
assert!(!m1.is_match(b"xxfoobarbaz!yy"));
// ASCII-only `(?-u)(?i)s` does NOT match `ſ`, only `s`/`S`.
let m2: PcreMatcher = compile_pcre("(?-u)(?i)(?<=struct )s+")?;
assert!(pcre_span_eq(m2.find(b"STRUCT Sss"), 7, 10));
assert!(!m2.is_match("ſtruct sss".as_bytes()));
Ok(())
});
}

#[test]
fn pcre_prefilter_soundness_11_exact_multi_byte_utf_8_literals_in_lookbehind_and_body() {
rt::testing::check(|| {
let m1: PcreMatcher = compile_pcre("(?<=→ )[a-z]+")?;
assert!(pcre_span_eq(m1.find("x → ok".as_bytes()), 6, 8));
assert!(!m1.is_match(b"x -> ok"));
let m2: PcreMatcher = compile_pcre("αβγ(?=[0-9])")?;
assert!(pcre_span_eq(m2.find("zzαβγ7".as_bytes()), 2, 8));
assert!(!m2.is_match("zzαβγx".as_bytes()));
Ok(())
});
}

#[test]
fn pcre_prefilter_soundness_12_anchored_patterns_and_startskip_line_start_filtering() {
rt::testing::check(|| {
let m1: PcreMatcher = compile_pcre("^fn (?=[a-z_]+\\()")?;
assert!(pcre_span_eq(m1.find(b"fn ok()"), 0, 3));
assert!(!m1.is_match(b"  fn ok()"));
assert!(matches!(m1.find_at(b"fn ok()", 1), None));
let m2: PcreMatcher = compile_pcre("^[A-Z][a-z]+(?=\\()")?;
assert!(pcre_span_eq(m2.find(b"Foo()"), 0, 3));
assert!(!m2.is_match(b"  Foo()"));
Ok(())
});
}

#[test]
fn pcre_prefilter_soundness_13_pcrescratch_reuse_across_match_no_match_and_budget_exceeded() {
rt::testing::check(|| {
let m_cap: PcreMatcher = compile_pcre("\\b(\\w+)\\s+\\1\\b")?;
let mut sc: PcreScratch = m_cap.scratch();
assert!(matches!(m_cap.find_at_scratch(b"alpha beta gamma", 0, &mut sc), None));
assert!(pcre_span_eq(m_cap.find_at_scratch(b"x dup dup y", 0, &mut sc), 2, 9));
assert!(matches!(m_cap.find_at_scratch(b"no repeat here", 0, &mut sc), None));
assert!(pcre_span_eq(m_cap.find_at_scratch(b"one two two", 0, &mut sc), 4, 11));
// Budget-exceeded search must leave scratch clean for the next matching search!
let evil: PcreMatcher = compile_pcre("(a+)+b")?;
let mut sc2: PcreScratch = evil.scratch();
assert!(matches!(evil.find_at_scratch(b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaX", 0, &mut sc2), None));
let literal = compile_pcre("b")?;
assert!(pcre_span_eq(literal.try_find_at_scratch(b"ab", 0, &mut sc2)?, 1, 2));
assert!(pcre_span_eq(evil.find_at_scratch(b"aaab", 0, &mut sc2), 0, 4));
Ok(())
});
}

#[test]
fn pcre_prefilter_soundness_14_whole_buffer_candidate_scanner_api_parity_across_modes() {
rt::testing::check(|| {
let data: Str = Str::lit("first line\nfn alpha()\n  pub fn beta_new()\nstruct PcrePlan\n  ſtruct PcreWide\n");
let m_lb: PcreMatcher = compile_pcre("(?<=fn )[a-z_]+(?=\\()")?;
assert!(m_lb.has_buf_prefilter(false));
let mut sc1: PcreScratch = m_lb.scratch();
let p1: u64 = m_lb.find_buf_candidate(data.as_bytes(), 0, false, &mut sc1);
assert_eq!(p1, 11);
let m_ic: PcreMatcher = compile_pcre_with("(?<=struct )pcre[a-z]+", PcreOptions { case_insensitive: true, multi_line: false, dot_all: false, crlf: false, need_captures: true, script_extensions: true })?;
assert!(m_ic.has_buf_prefilter(false));
let mut sc2: PcreScratch = m_ic.scratch();
let p2: u64 = m_ic.find_buf_candidate(data.as_bytes(), 0, false, &mut sc2);
assert!(p2 < data.len() as u64);
// Must also hit the `ſtruct PcreWide` line!
let p3: u64 = m_ic.find_buf_candidate(data.as_bytes(), 58, false, &mut sc2);
assert!(p3 < data.len() as u64);
Ok(())
});
}

#[test]
fn pcre_prefilter_soundness_15_crlf_mode_with_lookbehind_literal_and_anchor() {
rt::testing::check(|| {
let m1: PcreMatcher = compile_pcre("(?<=fn )[a-z]+$")?;
assert!(m1.has_buf_prefilter(true));
assert!(pcre_span_eq(m1.find(b"fn ok"), 3, 5));
let m2: PcreMatcher = compile_pcre_with("(?<=fn )[a-z]+$", PcreOptions { multi_line: true, crlf: true, case_insensitive: false, dot_all: false, need_captures: true, script_extensions: true })?;
assert!(pcre_span_eq(m2.find(b"fn alpha\r\nfn beta\r\n"), 3, 8));
assert!(pcre_span_eq(m2.find_at(b"fn alpha\r\nfn beta\r\n", 8), 13, 17));
Ok(())
});
}

#[test]
fn pcre_pass3_p3_p0_1_k_rejected_inside_all_lookarounds_and_nested_lookaround_groups() {
rt::testing::check(|| {
assert!(pcre_refused("ab(?=cd\\K)c"));
assert!(pcre_refused("(?=a\\K)"));
assert!(pcre_refused("(?!a\\K)b"));
assert!(pcre_refused("(?<=a\\K)b"));
assert!(pcre_refused("(?<!a\\K)b"));
assert!(pcre_refused("ab(?=(?:cd|(ef\\K)))c"));
// Non-lookaround \K inside plain/capture/atomic groups and followed by lookarounds still works.
let m_ok: PcreMatcher = compile_pcre("(ab\\K)c(?=d)")?;
assert!(m_ok.has_reset_start());
assert!(pcre_span_eq(m_ok.find(b"abcd"), 2, 3));
Ok(())
});
}

#[test]
fn pcre_pass3_p3_p0_2_pcre_collect_reqs_flushes_clamped_exact_repeats_17_1024() {
rt::testing::check(|| {
let m17: PcreMatcher = compile_pcre("x_{17}y(?=z)")?;
assert!(pcre_span_eq(m17.find(b"x_________________yz"), 0, 19));
assert!(!m17.is_match(b"x________________yz"));
let m20: PcreMatcher = compile_pcre("x_{20}y(?=z)")?;
assert!(pcre_span_eq(m20.find(b"x____________________yz"), 0, 22));
assert!(!m20.is_match(b"x___________________yz"));
Ok(())
});
}

#[test]
fn pcre_pass3_p3_p0_3_auto_possessification_ignores_zero_width_posahead_inside_backref_group() {
rt::testing::check(|| {
let m1: PcreMatcher = compile_pcre("((?=[0-9]))0[a-z]+\\1[a-z]")?;
assert!(pcre_span_eq(m1.find(b"0abc"), 0, 4));
let m2: PcreMatcher = compile_pcre("((?=[0-9])[a-z]*)0[a-z]+\\1[a-z]")?;
assert!(pcre_span_eq(m2.find(b"0abc"), 0, 4));
let m3: PcreMatcher = compile_pcre("(((?=[0-9])))0[a-z]+\\1[a-z]")?;
assert!(pcre_span_eq(m3.find(b"0abc"), 0, 4));
Ok(())
});
}

#[test]
fn pcre_pass3_p3_p0_4_pcre_min_span_separates_consumed_vs_needed_bytes_for_wrapped_posahead_and_backref() {
rt::testing::check(|| {
let m1: PcreMatcher = compile_pcre("((?=foobar))foobar")?;
assert!(pcre_span_eq(m1.find(b"foobar"), 0, 6));
assert!(pcre_span_eq(m1.find(b"xxxxxxxxxxfoobar"), 10, 16));
let m2: PcreMatcher = compile_pcre("(?>(?=foobar))foobar")?;
assert!(pcre_span_eq(m2.find(b"foobar"), 0, 6));
let m3: PcreMatcher = compile_pcre("(?:(?=foobar)^)foobar")?;
assert!(pcre_span_eq(m3.find(b"foobar"), 0, 6));
let m4: PcreMatcher = compile_pcre("(?:(?=foobar)|(?=barbaz))foobar")?;
assert!(pcre_span_eq(m4.find(b"foobar"), 0, 6));
let m5: PcreMatcher = compile_pcre("(?=foobar){3}foobar")?;
assert!(pcre_span_eq(m5.find(b"foobar"), 0, 6));
let m6: PcreMatcher = compile_pcre("((?=foobar))foobar\\1")?;
assert!(pcre_span_eq(m6.find(b"foobar"), 0, 6));
Ok(())
});
}

#[test]
fn pcre_pass3_p3_p0_5_pcre_extract_pos_masks_walk_stops_after_unconsumed_wrapped_posahead_masks() {
rt::testing::check(|| {
let m1: PcreMatcher = compile_pcre("((?=ab))ab_+")?;
assert!(pcre_span_eq(m1.find(b"ab________"), 0, 10));
let m2: PcreMatcher = compile_pcre("(?>(?=ab))ab_+")?;
assert!(pcre_span_eq(m2.find(b"ab________"), 0, 10));
let m3: PcreMatcher = compile_pcre("(?:(?=ab)^)ab_+")?;
assert!(pcre_span_eq(m3.find(b"ab________"), 0, 10));
let m4: PcreMatcher = compile_pcre("((?=ab)a)b_+")?;
assert!(pcre_span_eq(m4.find(b"ab________"), 0, 10));
let m5: PcreMatcher = compile_pcre("(?:(?=abc)ab)c_+")?;
assert!(pcre_span_eq(m5.find(b"abc_______"), 0, 10));
Ok(())
});
}

#[test]
fn pcre_finds_the_first_candidate_on_repeated_scans_and_new_buffers() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("(?:alpha|beta)[0-9]+")?;
assert!(m.has_buf_prefilter(false));
let mut sc: PcreScratch = m.scratch();
let buf1: Str = Str::lit("                    beta1()\n");
let h1: u64 = m.find_buf_candidate(buf1.as_bytes(), 0, false, &mut sc);
assert_eq!(h1, 20);
let h1_eof: u64 = m.find_buf_candidate(buf1.as_bytes(), 24, false, &mut sc);
assert_eq!(h1_eof, buf1.len() as u64);
// A previous miss cannot rule out a hit on a new scan.
let h1_again: u64 = m.find_buf_candidate(buf1.as_bytes(), 0, false, &mut sc);
assert_eq!(h1_again, 20);
// Reusing sc on a new buffer of identical length with alpha earlier must NOT return stale offset 20!
let buf2: Str = Str::lit("  alpha2()                 \n");
let h2: u64 = m.find_buf_candidate(buf2.as_bytes(), 0, false, &mut sc);
assert_eq!(h2, 2);
// Even starting at non-zero `from` on a third buffer must invalidate stale cached hits/misses!
let buf3: Str = Str::lit("zzzzzbeta3()               \n");
let h3: u64 = m.find_buf_candidate(buf3.as_bytes(), 4, false, &mut sc);
assert_eq!(h3, 5);
Ok(())
});
}

#[test]
fn pcre_pass4_p4_p0_2_variable_width_lookbehind_evaluates_top_level_branches_left_to_right() {
rt::testing::check(|| {
let m1: PcreMatcher = compile_pcre("(?<=(bc)|(abc))d\\1")?;
assert!(pcre_span_eq(m1.find(b"abcdbc"), 3, 6));
assert!(!m1.is_match(b"abcdabc"));
let m2: PcreMatcher = compile_pcre("(?<=(bc)|(abc))d")?;
let Some(caps2) = m2.captures_at(b"abcd", 0) else { panic!("pattern assertion failed") };
assert_eq!(caps2.len() as u64, 3);
assert!(pcre_span_eq(caps2[0], 3, 4));
assert!(pcre_span_eq(caps2[1], 1, 3));
assert!(matches!(caps2[2], None));
let m3: PcreMatcher = compile_pcre("(?<=(?i)(bc)|(abc))D")?;
let Some(caps3) = m3.captures_at(b"ABCD", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(caps3[0], 3, 4));
assert!(pcre_span_eq(caps3[1], 1, 3));
assert!(matches!(caps3[2], None));
let m4: PcreMatcher = compile_pcre("(?<=(b{1,2})|(ab))d")?;
let Some(caps4a) = m4.captures_at(b"abd", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(caps4a[1], 1, 2));
assert!(matches!(caps4a[2], None));
let Some(caps4b) = m4.captures_at(b"abbd", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(caps4b[1], 1, 3));
assert!(matches!(caps4b[2], None));
// Non-top-level alternation inside `(?:...)` evaluates longest-first per libpcre2.
let m5: PcreMatcher = compile_pcre("(?<=(?:(bc)|(abc)))d")?;
let Some(caps5) = m5.captures_at(b"abcd", 0) else { panic!("pattern assertion failed") };
assert!(matches!(caps5[1], None));
assert!(pcre_span_eq(caps5[2], 0, 3));
// Multi-byte UTF-8 scalar stepping and negative variable-width lookbehind.
let m6: PcreMatcher = compile_pcre("(?<=(é)|(aé))d\\1")?;
assert!(pcre_span_eq(m6.find("aédé".as_bytes()), 3, 6));
let m7: PcreMatcher = compile_pcre("(?<!(bc)|(abc))d")?;
assert!(!m7.is_match(b"abcd"));
assert!(pcre_span_eq(m7.find(b"axcd"), 3, 4));
Ok(())
});
}

#[test]
fn pcre_pass4_p4_p1_2_parsed_allows_line_mode_and_pcrematcher_allows_line_mode() {
rt::testing::check(|| {
assert!(parse_unicode("(?m)hit")?.allows_line_mode(false));
assert!(parse_unicode("(?m)hit")?.allows_line_mode(true));
assert!(parse_unicode("(?mi)\\bfoo|bar\\b")?.allows_line_mode(false));
assert!(!parse_unicode("(?m)^hit")?.allows_line_mode(false));
assert!(!parse_unicode("(?m)hit$")?.allows_line_mode(false));
assert!(!parse_unicode("\\Ahit")?.allows_line_mode(false));
assert!(!parse_unicode("hit\\z")?.allows_line_mode(false));
assert!(!parse_unicode("(?m)foo\\nbar")?.allows_line_mode(false));
assert!(!parse_unicode("(?ms)a.b")?.allows_line_mode(false));
assert!(!parse_unicode("(?m)[^a]+")?.allows_line_mode(false));
assert!(parse_unicode("(?m)foo\\rbar")?.allows_line_mode(false));
assert!(!parse_unicode("(?m)foo\\rbar")?.allows_line_mode(true));
let pm_dot_crlf: PcreMatcher = compile_pcre_with(".+", PcreOptions { multi_line: true, crlf: true, case_insensitive: false, dot_all: false, need_captures: true, script_extensions: true })?;
assert!(pm_dot_crlf.allows_line_mode(true));
let pm_dot_s: PcreMatcher = compile_pcre_with(".+", PcreOptions { multi_line: true, dot_all: true, crlf: true, case_insensitive: false, need_captures: true, script_extensions: true })?;
assert!(!pm_dot_s.allows_line_mode(true));
let pm_cr: PcreMatcher = compile_pcre_with("[^\\n]+", PcreOptions { multi_line: true, crlf: true, case_insensitive: false, dot_all: false, need_captures: true, script_extensions: true })?;
assert!(!pm_cr.allows_line_mode(true));
Ok(())
});
}

#[test]
fn pcre_prefilter_joins_contiguous_posahead_literal_and_scans_across_256b_simd_blocks() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("RARE_ALPHA(?= RARE_BETA)")?;
let mut hay: Bytes = Bytes::with_capacity(1200);
for _i in 0u64..15 {
rt::push_bytes(&mut hay, "padding_0123456789_RARE_ALPHA_NOT_BETA_0123456789\n".as_bytes());
}
let hit_lo: u64 = hay.len() as u64 + 6;
rt::push_bytes(&mut hay, "alert RARE_ALPHA RARE_BETA done\n".as_bytes());
let view = &hay[..];
let cpos: u64 = m.find_buf_candidate_fast(view, 0, false);
assert!(cpos < view.len() as u64 && cpos <= hit_lo);
assert!(pcre_span_eq(m.find(view), hit_lo, hit_lo + 10));
// Miss block exercises 256B/128B/32B SIMD loops cleanly with zero false positives.
let mut miss: Bytes = Bytes::with_capacity(900);
for _j in 0u64..18 {
rt::push_bytes(&mut miss, "padding_0123456789_RARE_ALPHA_OTHER_0123456789abc\n".as_bytes());
}
let mv = &miss[..];
assert_eq!(m.find_buf_candidate_fast(mv, 0, false), mv.len() as u64);
assert!(!m.is_match(&miss));
Ok(())
});
}

#[test]
fn pcre_w1b_ucp_posix_classes_q_e_h_v_r_x_g_emoji_vs_p_letter_and_a_fallback() {
rt::testing::check(|| {
// 1. PCRE2 UCP POSIX classes match Unicode scalars under default (?u) and fall back to ASCII under (?-u).
let u_alpha: PcreMatcher = compile_pcre("[[:alpha:]]+")?;
assert!(pcre_span_eq(u_alpha.find("123 café_7".as_bytes()), 4, 9));
let u_upper: PcreMatcher = compile_pcre("[[:upper:]]+")?;
assert!(pcre_span_eq(u_upper.find("é ÉΩ a".as_bytes()), 3, 7));
let u_digit: PcreMatcher = compile_pcre("[[:digit:]]+")?;
assert!(pcre_span_eq(u_digit.find("ab ٠١٢ cd".as_bytes()), 3, 9));
let a_alpha: PcreMatcher = compile_pcre("(?-u)[[:alpha:]]+")?;
assert!(pcre_span_eq(a_alpha.find("é abc".as_bytes()), 3, 6));
// 2. `\Q...\E` outside and inside `[...]`, with trailing quantifier binding only to final scalar.
let q1: PcreMatcher = compile_pcre("\\Qa+b*(c)?\\E")?;
assert!(q1.is_match(b"xx a+b*(c)? yy"));
let q2: PcreMatcher = compile_pcre("\\Qab\\E+")?;
assert!(pcre_span_eq(q2.find(b"abbb"), 0, 4));
assert!(!q2.is_match(b"a"));
let q3: PcreMatcher = compile_pcre("[\\Qa-c]\\E]+")?;
assert!(pcre_span_eq(q3.find(b"x-]ca y"), 1, 5));
assert!(!q3.is_match(b"b"));
// 3. `\h`/`\H`, `\v`/`\V`, `\R`, `\X`, `\G`.
let mh: PcreMatcher = compile_pcre("\\h+")?;
assert!(mh.is_match("\t \u{00a0}\u{3000}".as_bytes()));
assert!(!mh.is_match(b"\n"));
let mv2: PcreMatcher = compile_pcre("\\v+")?;
assert!(mv2.is_match("\n\x0b\x0c\r\u{0085}\u{2028}".as_bytes()));
assert!(!mv2.is_match(b" \t"));
let mr: PcreMatcher = compile_pcre("\\R")?;
assert!(pcre_span_eq(mr.find(b"\r\n"), 0, 2));
assert!(pcre_span_eq(mr.find(b"\n"), 0, 1));
let mx: PcreMatcher = compile_pcre("^\\X$")?;
assert!(mx.is_match("e\u{0301}".as_bytes()));
assert!(mx.is_match(b"\r\n"));
assert!(mx.is_match("👨‍👩‍👧".as_bytes()));
assert!(!mx.is_match(b"ab"));
let mg: PcreMatcher = compile_pcre("\\G\\w")?;
assert!(pcre_span_eq(mg.find_at(b"ab cd", 0), 0, 1));
assert!(pcre_span_eq(mg.find_at(b"ab cd", 1), 1, 2));
assert!(matches!(mg.find_at(b"ab cd", 2), None));
// 4. `(?|...)` branch-reset group shares capture numbering across alternatives.
let mbr: PcreMatcher = compile_pcre("(?|(a)|(b)(c))-\\1")?;
assert!(mbr.is_match(b"a-a"));
assert!(mbr.is_match(b"bc-b"));
assert!(!mbr.is_match(b"bc-c"));
// 5. `\p{Emoji}` works in PCRE2 while `\p{Letter}` is refused; `\<`/`\>` and invalid `{...}` are literals.
assert!(compile_pcre("\\p{Emoji}")?.is_match("😀".as_bytes()));
let letter_refused: bool = compile_pcre("\\p{Letter}").is_err();
assert!(letter_refused);
let m_ltgt: PcreMatcher = compile_pcre("\\<foo\\>")?;
assert!(m_ltgt.is_match(b"<foo>"));
assert!(!m_ltgt.is_match(b" foo "));
assert!(compile_pcre("{a}")?.is_match(b"{a}"));
assert!(compile_pcre("a{,2}")?.is_match(b"aa"));
Ok(())
});
}

#[test]
fn pcre_unicode_space_classes_include_u_180e_while_ascii_and_default_stay_unchanged() {
rt::testing::check(|| {
let separator = "\u{180e}";
assert!(compile_pcre("^\\s$")?.is_match(separator.as_bytes()));
assert!(!compile_pcre("^\\S$")?.is_match(separator.as_bytes()));
assert!(compile_pcre("^[[:space:]]$")?.is_match(separator.as_bytes()));
assert!(!compile_pcre("^[[:^space:]]$")?.is_match(separator.as_bytes()));
assert!(compile_pcre("^[\\s]$")?.is_match(separator.as_bytes()));
assert!(!compile_pcre("^[^\\s]$")?.is_match(separator.as_bytes()));
assert!(compile_pcre("(?i)^\\s$")?.is_match(separator.as_bytes()));
assert!(compile_pcre("(?i)^[[:space:]]$")?.is_match(separator.as_bytes()));
assert!(!compile_pcre("^\\p{White_Space}$")?.is_match(separator.as_bytes()));
assert!(!compile_pcre("(?-u)\\s")?.is_match(separator.as_bytes()));
assert!(!compile_pcre("(?-u)[[:space:]]")?.is_match(separator.as_bytes()));
assert!(compile_pcre("(?-u)^\\S+$")?.is_match(separator.as_bytes()));
assert!(!Matcher::compile("^\\s$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches(separator));
assert!(!Matcher::compile("^[[:space:]]$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches(separator));
assert!(!Matcher::compile("^[[:space:]]$", CompileOptions { ucp: true, unicode: true, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches(separator));
assert!(pcre_only_semantics("\\s"));
assert!(pcre_only_semantics("\\S"));
assert!(pcre_only_semantics("[\\s]"));
assert!(pcre_only_semantics("[^\\s]"));
assert!(pcre_only_semantics("[\\S]"));
assert!(!pcre_only_semantics("\\\\s"));
assert!(!needs_pcre("\\s"));
assert!(!needs_pcre("\\S"));
assert!(!needs_pcre("[\\s]"));
assert!(!needs_pcre("[^\\s]"));
Ok(())
});
}

#[test]
fn pcre_linear_vm_need_captures_elision_repbytes_backtracking_inline_lookarounds_and_count_all() {
rt::testing::check(|| {
// 1. `need_captures: false` compiles linear superinstructions while reporting group 0 and None for elided groups.
let m_lin: PcreMatcher = compile_pcre_with("(alpha)\\n  (detail)+: (?=beta)", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true })?;
assert!(!m_lin.allows_line_mode(false));
let hay_ml: &[u8] = b"alpha\n  detaildetail: beta\nalpha\n  detail: gamma\nalpha\n  detail: beta\n";
assert!(m_lin.is_match(hay_ml));
assert!(m_lin.has_multiline_match(hay_ml, true));
assert!(pcre_span_eq(m_lin.find(hay_ml), 0, 22));
assert_eq!(m_lin.count_all(hay_ml, true), 2);
let Some(caps) = m_lin.captures_at(hay_ml, 0) else { panic!("pattern assertion failed") };
assert_eq!(caps.len() as u64, 3);
assert!(pcre_span_eq(caps[0], 0, 22));
assert!(matches!(caps[1], None));
assert!(matches!(caps[2], None));
// 2. `need_captures: false` retains groups referenced by backreferences (named + branch-reset) and validates names.
let m_bref: PcreMatcher = compile_pcre_with("(?<k>[a-z]+)=(unused|[0-9]+):\\k<k>", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true })?;
assert!(pcre_span_eq(m_bref.find(b"xx foo=42:foo yy"), 3, 13));
assert!(!m_bref.is_match(b"xx foo=42:bar yy"));
let m_br_nc: PcreMatcher = compile_pcre_with("(?|(ab)|(cd)(ef))-\\1", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true })?;
assert!(m_br_nc.is_match(b"ab-ab"));
assert!(m_br_nc.is_match(b"cdef-cd"));
assert!(!m_br_nc.is_match(b"cdef-ef"));
assert!(compile_pcre_with("(?<dup>a)(?<dup>b)", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true }).is_err());
assert!(compile_pcre_with("(a)\\2", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true }).is_err());
// 3. `RepBytes` handles both disjoint auto-possessified follow and overlapping backtracking (ASCII + UTF-8).
let m_rb1: PcreMatcher = compile_pcre("(?:ab)+ab")?;
assert!(pcre_span_eq(m_rb1.find(b"ababab!"), 0, 6));
assert!(!m_rb1.is_match(b"ab!"));
let m_rb2: PcreMatcher = compile_pcre("(?:aba)+ba")?;
assert!(pcre_span_eq(m_rb2.find(b"abaababa"), 0, 8));
let m_rb3: PcreMatcher = compile_pcre("(?:é)+é")?;
assert!(pcre_span_eq(m_rb3.find("ééé".as_bytes()), 0, 6));
assert!(!m_rb3.is_match("é".as_bytes()));
let m_fixed_rep: PcreMatcher = compile_pcre("(?:xyz){3}")?;
assert!(pcre_span_eq(m_fixed_rep.find(b"--xyzxyzxyz--"), 2, 11));
// 4. Inline `LookAheadLit`, `LookBehindLit`, `LookAheadSet`, and empty lookarounds.
let m_la: PcreMatcher = compile_pcre_with("foo(?=bar)", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true })?;
assert!(pcre_span_eq(m_la.find(b"foobaz foobar"), 7, 10));
let m_nla: PcreMatcher = compile_pcre_with("foo(?!bar)", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true })?;
assert!(pcre_span_eq(m_nla.find(b"foobar foobaz"), 7, 10));
let m_lb: PcreMatcher = compile_pcre_with("(?<=pre_)hit", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true })?;
assert!(pcre_span_eq(m_lb.find(b" bad_hit pre_hit"), 13, 16));
let m_nlb: PcreMatcher = compile_pcre_with("(?<!bad_)hit", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true })?;
assert!(pcre_span_eq(m_nlb.find(b"bad_hit ok_hit"), 11, 14));
let m_las: PcreMatcher = compile_pcre_with("fn (?=\\w+)", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true })?;
assert!(pcre_span_eq(m_las.find(b"fn () fn main"), 6, 9));
let m_nlas: PcreMatcher = compile_pcre_with("id(?!\\d+)", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true })?;
assert!(pcre_span_eq(m_nlas.find(b"id42 id_ok"), 5, 7));
assert!(compile_pcre("ok(?=)")?.is_match(b"ok"));
assert!(!compile_pcre("ok(?!)")?.is_match(b"ok"));
// 5. `count_all` handles zero-width assertions, trailing-NL EOF suppression, and `\K`.
let m_bol: PcreMatcher = compile_pcre_with("^", PcreOptions { multi_line: true, need_captures: false, case_insensitive: false, dot_all: false, crlf: false, script_extensions: true })?;
assert_eq!(m_bol.count_all(b"a\nb\n", true), 2);
assert_eq!(m_bol.count_all(b"a\nb\n", false), 3);
assert!(!m_bol.has_multiline_match(b"\n", false) == false);
let m_k: PcreMatcher = compile_pcre_with("ab\\Kcd", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true })?;
assert_eq!(m_k.count_all(b"abcd xx abcd", true), 2);
Ok(())
});
}

#[test]
fn v0_1_1_fix_2_5_8_9_pcre2_ucp_word_and_bound_65535_bounds_branch_reset_named_aliases_and_p0_step_budget() {
rt::testing::check(|| {
// Fix 2: PCRE2 UCP `\w` = `L | Mn | N | Pc` (excludes `Mc` spacing mark U+09CB in Bengali `কোন`).
assert!(pcre_only_semantics("\\w+"));
assert!(pcre_only_semantics("\\bfoo\\b"));
assert!(pcre_only_semantics("a++a"));
assert!(pcre_only_semantics("x{2}"));
let mw: PcreMatcher = compile_pcre("\\w+")?;
let beng = "কোন".as_bytes();
// `ক` = 0..3, `ো` (Mc, U+09CB) = 3..6, `ন` = 6..9.
assert!(pcre_span_eq(mw.find_at(beng, 0), 0, 3));
assert!(pcre_span_eq(mw.find_at(beng, 3), 6, 9));
assert_eq!(mw.count_all(beng, false), 2);
let m_posw: PcreMatcher = compile_pcre("[[:word:]]+")?;
assert_eq!(m_posw.count_all(beng, false), 2);
let m_bw: PcreMatcher = compile_pcre("(?<!\\w)\\w+(?!\\w)")?;
assert!(pcre_span_eq(m_bw.find_at(beng, 0), 0, 3));
assert!(pcre_span_eq(m_bw.find_at(beng, 3), 6, 9));
// Fix 5: bounds > 1024 up to 65535, lazy RepSetLazy, `(x{1000}){1000}`, and chained `{m,n}` refusal.
let m_10k: PcreMatcher = compile_pcre("x{10000}")?;
let xs10k: Vec<u8> = vec![b'x'; 10000];
assert!(pcre_span_eq(m_10k.find(&xs10k), 0, 10000));
assert!(!m_10k.is_match(&(&xs10k)[..9999]));
let m_10k_lazy: PcreMatcher = compile_pcre("x{1500,10000}?")?;
assert!(pcre_span_eq(m_10k_lazy.find(&xs10k), 0, 1500));
let m_10k_lazy_end: PcreMatcher = compile_pcre("^x{1500,10000}?$")?;
assert!(pcre_span_eq(m_10k_lazy_end.find(&xs10k), 0, 10000));
let _ = compile_pcre("x{65535}")?;
assert!(pcre_refused("x{65536}"));
assert!(pcre_refused("x{2}{3}"));
assert!(pcre_refused("x{1000}{1000}"));
assert!(pcre_refused("x+{2}"));
let m_grp_1m: PcreMatcher = compile_pcre_with("(x{1000}){1000}", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true })?;
assert!(!m_grp_1m.is_match(b"x"));
// Fix 8 (A16-P2-2): distinct capture names sharing a branch-reset slot `(?|(?<a>x)|(?<b>y))`.
let mbr_names: PcreMatcher = compile_pcre("(?|(?<a>x)|(?<b>y))")?;
assert!(mbr_names.capture_index("a") == Some(1));
assert!(mbr_names.capture_index("b") == Some(1));
let mbr_k: PcreMatcher = compile_pcre("(?|(?<a>x)|(?<b>y))-\\k<b>-(?P=a)")?;
assert!(mbr_k.is_match(b"x-x-x"));
assert!(mbr_k.is_match(b"y-y-y"));
assert!(!mbr_k.is_match(b"x-y-x"));
let _ = compile_pcre("(?|(?<a>x)|(?<a>y))")?;
assert!(pcre_refused("(?|(?<a>x)|(?<b>y))(?<b>z)"));
assert!(pcre_refused("(?|(?<a>x)|(?<b>y))(?<a>z)"));
// Fix 9 (CRITICAL P0): >2.2 MB linear & backtracking searches never silently miss, and ReDoS raises MatchLimitExceeded!
let mut hay_abc: Vec<u8> = Vec::with_capacity(2_200_001);
for _i in 0u64..1_100_000 {
hay_abc.push(b'a');
hay_abc.push(b'b');
}
hay_abc.push(b'c');
let m_atom_lin: PcreMatcher = compile_pcre_with("(?>ab)+c", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true })?;
assert!(m_atom_lin.try_is_match(&hay_abc)?);
assert!(pcre_span_eq(m_atom_lin.try_find(&hay_abc)?, 0, 2_200_001));
let m_atom_bt: PcreMatcher = compile_pcre("(?>ab|cd)+c")?;
assert!(m_atom_bt.try_is_match(&hay_abc)?);
assert!(pcre_span_eq(m_atom_bt.try_find(&hay_abc)?, 0, 2_200_001));
let mut hay_ax: Vec<u8> = vec![b'A'; 1_000_001];
hay_ax[1_000_000] = b'x';
let m_la_1m: PcreMatcher = compile_pcre("[AB](?=x)")?;
assert!(m_la_1m.try_is_match(&hay_ax)?);
assert!(pcre_span_eq(m_la_1m.try_find(&hay_ax)?, 999_999, 1_000_000));
// Non-linear backref scan over >1.2 MB resets `steps` per candidate start `pos`!
let mut hay_bref: Vec<u8> = Vec::with_capacity(1_200_002);
for _i in 0u64..300_000 {
hay_bref.push(b'A');
hay_bref.push(b'B');
hay_bref.push(b'C');
hay_bref.push(b'D');
}
hay_bref.push(b'A');
hay_bref.push(b'A');
let m_bref_1m: PcreMatcher = compile_pcre("([AB])\\1")?;
assert!(pcre_span_eq(m_bref_1m.try_find(&hay_bref)?, 1_200_000, 1_200_002));
// Catastrophic backtracking at one candidate start `pos` raises `MatchLimitExceeded` explicitly.
let mut redos: Vec<u8> = vec![b'a'; 42];
redos[40] = b'!';
redos[41] = b'b';
let m_evil: PcreMatcher = compile_pcre("(a+)+b")?;
assert!(matches!(m_evil.try_is_match(&redos), Err(MatchLimitExceeded {  })));
Ok(())
});
}

#[test]
fn pcre_bare_p_greek_uses_script_extensions_while_p_script_greek_keeps_script() {
rt::testing::check(|| {
let bare: PcreMatcher = compile_pcre("\\p{Greek}+")?;
let explicit: PcreMatcher = compile_pcre("\\p{Script=Greek}+")?;
let scx: PcreMatcher = compile_pcre("\\p{scx=Greek}+")?;
// U+0342 COMBINING GREEK PERISPOMENI is Inherited by Script, Greek by Script_Extensions.
assert!(bare.is_match("\u{0342}".as_bytes()));
assert!(scx.is_match("\u{0342}".as_bytes()));
assert!(!explicit.is_match("\u{0342}".as_bytes()));
// U+03B1 GREEK SMALL LETTER ALPHA is Greek by both properties.
assert!(bare.is_match("\u{03B1}".as_bytes()) && explicit.is_match("\u{03B1}".as_bytes()) && scx.is_match("\u{03B1}".as_bytes()));
// U+3001 IDEOGRAPHIC COMMA is Common by Script, Han by Script_Extensions.
let han_bare: PcreMatcher = compile_pcre("\\p{Han}+")?;
let han_explicit: PcreMatcher = compile_pcre("\\p{Script=Han}+")?;
assert!(han_bare.is_match("\u{3001}".as_bytes()) && !han_explicit.is_match("\u{3001}".as_bytes()));
// \p{Inherited} is `scx=Inherited`: U+0342 names Greek, so it is not Inherited here.
let inherited: PcreMatcher = compile_pcre("\\p{Inherited}+")?;
assert!(!inherited.is_match("\u{0342}".as_bytes()));
assert!(inherited.is_match("\u{030F}".as_bytes()));
// Mixed CJK/emoji/Greek text: only the extension-aware set reaches the combining mark.
let mixed: PcreMatcher = compile_pcre("\\p{Greek}+")?;
assert!(mixed.is_match("漢 \u{1F600} \u{0342} α".as_bytes()));
assert!(!explicit.is_match("漢 \u{1F600} \u{0342}".as_bytes()));
Ok(())
});
}

#[test]
fn shared_literal_probes_keep_scoped_folds_and_stop_at_a_variable_class() {
rt::testing::check(|| {
let pat = "(?i:ab){2}Z[0-9]";
let lead = extract_lead(&parse_unicode(pat)?, false);
assert_eq!(&*lead.lit, "ababZ");
assert!(matches!(lead.lead, LeadSkip::Fold { full: false, fmask: 15, .. }));
let pc = compile_pcre(pat)?;
let PcreStartScan::Lit { lit, behind_shift } = &pc.plan.start_scan else { panic!("pattern assertion failed") };
assert_eq!(*behind_shift, 0);
assert_eq!(lit.fmask, 15);
assert_eq!(&*rt::text::from_utf8_lossy(&lit.bytes), &*lead.lit);
let regular = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let hay = "..AbAbz1..aBAbZ2";
assert!(pcre_span_eq(find(&regular, hay), 10, 16));
assert!(pcre_span_eq(pc.find(hay.as_bytes()), 10, 16));
Ok(())
});
}

#[test]
fn shared_class_edges_preserve_a_fixed_gap_after_a_variable_prefix() {
rt::testing::check(|| {
let pat = "[a-z]+[0-9]{2}-[0-9]{2}-[0-9]{2}";
let regular = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(regular.prefilter, Prefilter::Pair { gap: 3, .. }));
let pc = compile_pcre(pat)?;
let hay = "..log12-34-56";
assert!(pc.has_buf_prefilter(false));
assert!(pc.find_buf_candidate_fast(hay.as_bytes(), 0, false) < hay.len() as u64);
assert!(pc.line_passes_prefilter(hay.as_bytes()));
assert!(pcre_span_eq(find(&regular, hay), 2, 13));
assert!(pcre_span_eq(pc.find(hay.as_bytes()), 2, 13));
Ok(())
});
}

#[test]
fn teddy_and_pcre_admit_every_folded_alternative_and_no_optional_arm_becomes_mandatory() {
rt::testing::check(|| {
let pat = "(?i)error|warning|fatal|panic|timeout";
let regular = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let pc = compile_pcre(pat)?;
assert!(regular.has_teddy() && regular.teddy_is_full());
assert!(pc.buf_prefilter_needs_scratch());
let mut sc = pc.scratch();
let cases: &[Str] = &[Str::lit("..ERROR"), Str::lit("..wArNiNg"), Str::lit("..Fatal"), Str::lit("..PANIC"), Str::lit("..timeOut")];
for i in 0..cases.len() as u64 {
let hay = &cases[i as usize];
assert_eq!(pc.find_buf_candidate(hay.as_bytes(), 0, false, &mut sc), 2);
assert!(pcre_span_eq(find(&regular, hay), 2, hay.len() as u64));
assert!(pcre_span_eq(pc.find(hay.as_bytes()), 2, hay.len() as u64));
}
let shared = "(?:abc|ab)d";
let both = compile_pcre(shared)?;
assert!(pcre_span_eq(find(&Matcher::compile(shared, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "--abcd"), 2, 6));
assert!(pcre_span_eq(both.find(b"--abcd"), 2, 6));
assert!(pcre_span_eq(both.find(b"--abd"), 2, 5));
let optional = "(?:alert|)end";
assert!(pcre_span_eq(find(&Matcher::compile(optional, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "..end"), 2, 5));
assert!(pcre_span_eq(compile_pcre(optional)?.find(b"..end"), 2, 5));
Ok(())
});
}

#[test]
fn lookaround_probes_and_backreferences_never_concatenate_across_consumed_text() {
rt::testing::check(|| {
let pc = compile_pcre("(?<=ID:)(?!bad)([a-z]+)-\\1(?=!)")?;
let hay = "xxID:echo-echo!";
assert!(pc.has_buf_prefilter(false));
assert!(pc.find_buf_candidate_fast(hay.as_bytes(), 0, false) < hay.len() as u64);
assert!(pc.line_passes_prefilter(hay.as_bytes()));
assert!(pcre_span_eq(pc.find(hay.as_bytes()), 5, 14));
assert!(matches!(pc.find(b"xxID:bad-bad!"), None));
assert!(matches!(pc.find(b"xxID:echo-other!"), None));
// The lookahead reaches farther than the atomic group consumes.
let ahead = compile_pcre("(?>(?=abc)a)b++c")?;
assert!(pcre_span_eq(ahead.find(b"--abc"), 2, 5));
let folded = "(?i)sketch";
assert!(pcre_span_eq(find(&Matcher::compile(folded, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "..ſKetch"), 2, 11));
assert!(pcre_span_eq(compile_pcre(folded)?.find("..ſKetch".as_bytes()), 2, 11));
Ok(())
});
}

#[test]
fn pcre_discounts_a_lookbehind_only_by_bytes_the_prefix_can_consume() {
rt::testing::check(|| {
let one = compile_pcre("a(?<=a)")?;
assert_eq!(one.plan.min_behind_bytes, 0);
assert!(pcre_span_eq(one.find(b"a"), 0, 1));
let two = compile_pcre("b(?<=ab)")?;
assert_eq!(two.plan.min_behind_bytes, 1);
assert!(pcre_span_eq(two.find(b"ab"), 1, 2));
assert!(pcre_span_eq(compile_pcre("(?:a|bb)(?<=a)")?.find(b"a"), 0, 1));
assert!(pcre_span_eq(compile_pcre("(?:a|bb)(?<=bb)")?.find(b"bb"), 0, 2));
assert!(pcre_span_eq(compile_pcre("a?(?<=a)")?.find(b"a"), 0, 1));
assert!(pcre_span_eq(compile_pcre("(?<=xx)y|a")?.find(b"a"), 0, 1));
Ok(())
});
}

#[test]
fn pcre_aligns_candidates_without_moving_the_search_start_for_g() {
rt::testing::check(|| {
for &pat in ["\\Ga", "(\\Ga)", "b|\\Ga", "(?<=é\\G)a"].iter() {
let m = compile_pcre(pat)?;
assert!(matches!(m.find_at("éa".as_bytes(), 1), None));
assert!(pcre_span_eq(m.find_at("éa".as_bytes(), 2), 2, 3));
}
// A different arm can still match at the next scalar boundary.
assert!(pcre_span_eq(compile_pcre("a|\\Gb")?.find_at("éa".as_bytes(), 1), 2, 3));
Ok(())
});
}

#[test]
fn pcre_find_at_and_count_all_step_empty_matches_by_byte_for_rg_p_parity() {
rt::testing::check(|| {
// rg -P -o -b 'a|' prints 0, 1, 2, 3, 4 (5 matches); byte 2 is inside ß.
for &pat in ["", "()", "a|"].iter() {
let m = compile_pcre(pat)?;
let mut sc = m.scratch();
for at in 0u64..5 {
assert!(pcre_span_eq(m.find_at("xßy".as_bytes(), at), at, at));
assert!(pcre_span_eq(m.try_find_at_scratch("xßy".as_bytes(), at, &mut sc)?, at, at));
}
assert_eq!(m.count_all("xßy".as_bytes(), false), 5);
assert_eq!(m.try_count_all("é中😀".as_bytes(), false)?, 10);
}
assert_eq!(compile_pcre("(?=.)")?.count_all("éa".as_bytes(), false), 2);
assert!(pcre_span_eq(compile_pcre("(.)")?.find_at("éa".as_bytes(), 1), 2, 3));
let raw = compile_pcre("(?-u)")?;
assert!(pcre_span_eq(raw.find_at("é".as_bytes(), 1), 1, 1));
assert_eq!(raw.count_all("é".as_bytes(), false), 3);
Ok(())
});
}

#[test]
fn pcre_whole_buffer_candidates_skip_to_cr_and_crlf_line_starts() {
rt::testing::check(|| {
let literal = compile_pcre("^hit")?;
assert_eq!(literal.find_buf_candidate_fast(b"xhit\rhit", 0, true), 5);
assert_eq!(literal.find_buf_candidate_fast(b"xhit\r\nhit", 0, true), 6);
assert_eq!(literal.find_buf_candidate_fast(b"xhit\rhit", 0, false), 8);
let pair = compile_pcre("^QZX[0-9]a")?;
assert!(matches!(pair.plan.buf_pf, PcreBufPf::Lit2 { at_line_start: true, .. }));
assert_eq!(pair.find_buf_candidate_fast(b"xQZX1a\rQZX2a", 0, true), 7);
let skip = compile_pcre("^[A-Z]")?;
assert!(matches!(skip.plan.buf_pf, PcreBufPf::StartSkip(..)));
assert_eq!(skip.find_buf_candidate_fast(b"xA\rB", 0, true), 3);
let nl = compile_pcre("QZX[0-9]\\n")?;
assert!(matches!(&nl.plan.buf_pf, PcreBufPf::Lit2 { req2, .. } if req2.has_nl));
assert!(!nl.has_buf_prefilter(false));
assert!(!nl.line_passes_prefilter(b"QZX1a"));
let cr = compile_pcre("QZX[0-9]\\r")?;
assert!(cr.has_buf_prefilter(false));
assert!(!cr.has_buf_prefilter(true));
Ok(())
});
}

#[test]
fn pcre_alternation_never_trusts_a_previous_buffer_or_matcher_to_exclude_earlier_hits() {
rt::testing::check(|| {
let m = compile_pcre("alpha|beta")?;
let mut sc = m.scratch();
// Same length and first, middle and last eight bytes. The old hit at 48 still matches.
let a = "................................................alpha...........";
let b = "..........alpha.................................alpha...........";
assert!(m.buf_prefilter_needs_scratch());
assert_eq!(m.find_buf_candidate(a.as_bytes(), 1, false, &mut sc), 48);
assert_eq!(m.find_buf_candidate(b.as_bytes(), 2, false, &mut sc), 10);
assert_eq!(m.find_buf_candidate(b"....gamma....", 1, false, &mut sc), 13);
let wider = compile_pcre("alpha|beta|gamma")?;
assert_eq!(wider.find_buf_candidate(b"....gamma....", 0, false, &mut sc), 4);
assert_eq!(m.find_buf_candidate(b"....beta....", 0, false, &mut sc), 4);
let other = compile_pcre("delta|gamma")?;
assert_eq!(other.find_buf_candidate(b"....gamma....", 2, false, &mut sc), 4);
let mut crossing = pcre_repeat_str(".", 4094);
crossing.push_str("beta");
assert_eq!(m.find_buf_candidate(crossing.as_bytes(), 0, false, &mut sc), 4094);
Ok(())
});
}

#[test]
fn pcre_scratch_grows_from_a_linear_literal_to_captures_loops_and_atomic_alternatives() {
rt::testing::check(|| {
let tiny = compile_pcre("a")?;
let mut sc = tiny.scratch();
let big = compile_pcre("((?>a|b)+)(c)\\2")?;
assert!(big.loop_slots > 0 && big.atom_slots > 0);
assert!(pcre_span_eq(big.find_at_scratch(b"..abcc", 0, &mut sc), 2, 6));
assert!(pcre_span_eq(tiny.try_find_at_scratch(b"ba", 0, &mut sc)?, 1, 2));
assert!(pcre_span_eq(big.try_find_at_scratch(b"bcc", 0, &mut sc)?, 0, 3));
Ok(())
});
}

#[test]
fn pcre_literal_break_detection_follows_octal_escapes_and_class_ranges() {
rt::testing::check(|| {
assert!(pcre_literal_nl_at("\\012") == Some(0));
assert!(pcre_literal_cr_at("\\015") == Some(0));
assert!(pcre_literal_cr_at("[\\012-\\015]") == Some(5));
assert!(pcre_literal_cr_at("[\\012-\\017]") == Some(5));
assert!(matches!(pcre_literal_nl_at("[^\\012]"), None));
assert!(matches!(pcre_literal_nl_at("\\0012"), None));
Ok(())
});
}

#[test]
fn pcre_u_is_raw_byte_mode_xnn_octal_dot_ranges_and_negated_classes_step_one_byte() {
rt::testing::check(|| {
let ff: &[u8] = b"\xff";
let y_diaeresis: &[u8] = b"\xc3\xbf";
let e_acute: &[u8] = b"\xc3\xa9";
// `\xff` names the raw byte 0xFF, never U+00FF's UTF-8 spelling `C3 BF`.
let m_ff: PcreMatcher = compile_pcre("(?-u)\\xff")?;
assert!(pcre_span_eq(m_ff.find(ff), 0, 1));
assert!(matches!(m_ff.find(y_diaeresis), None));
// `.` steps one byte under `(?-u)`, so `é` is two matches.
let m_dot: PcreMatcher = compile_pcre("(?-u).")?;
assert!(pcre_span_eq(m_dot.find(e_acute), 0, 1));
assert!(pcre_span_eq(m_dot.find(ff), 0, 1));
assert_eq!(m_dot.count_all(e_acute, false), 2);
// A negated class is every byte but `a`, and a byte range needs no scalar decoding.
let m_neg: PcreMatcher = compile_pcre("(?-u)[^a]")?;
assert!(pcre_span_eq(m_neg.find(e_acute), 0, 1));
assert!(pcre_span_eq(m_neg.find(ff), 0, 1));
let m_range: PcreMatcher = compile_pcre("(?-u)[\\x80-\\xff]+")?;
assert!(pcre_span_eq(m_range.find(e_acute), 0, 2));
let m_mid: PcreMatcher = compile_pcre("(?-u)a.b")?;
let dot_mid: &[u8] = b"a\xffb";
assert!(pcre_span_eq(m_mid.find(dot_mid), 0, 3));
// A greedy byte class backtracks one byte, not one UTF-8 scalar: the run swallows the final
// `\xff` too, so only a one-byte step back finds the match.
let m_bt: PcreMatcher = compile_pcre("(?-u)[^a]*\\xff")?;
let bt_hay: &[u8] = b"\xff\xffb";
assert!(pcre_span_eq(m_bt.find(bt_hay), 0, 2));
// A byte-mode lookbehind reads the byte before the cursor.
let m_behind: PcreMatcher = compile_pcre("(?-u)(?<=\\xff)a")?;
let behind_hay: &[u8] = b"\xffa";
assert!(pcre_span_eq(m_behind.find(behind_hay), 1, 2));
// A scoped group is byte-level while the atoms around it stay Unicode.
let mixed: &[u8] = b"\xff\xc3\xa9";
let m_scope: PcreMatcher = compile_pcre("(?-u:\\xff)\u{e9}")?;
assert!(pcre_span_eq(m_scope.find(mixed), 0, 3));
assert!(matches!(m_scope.find(y_diaeresis), None));
Ok(())
});
}

#[test]
fn pcre_octal_escapes_are_bytes_under_u_and_refuse_a_value_past_0xff() {
rt::testing::check(|| {
// `\377` is 0o377 = 255, the raw byte 0xFF; `(?-u)` mode never spells U+00FF there.
let m_377: PcreMatcher = compile_pcre("(?-u)\\377")?;
let ff: &[u8] = b"\xff";
let y: &[u8] = b"\xc3\xbf";
assert!(pcre_span_eq(m_377.find(ff), 0, 1));
assert!(matches!(m_377.find(y), None));
// `\400` is 0o400 = 256: past one byte, refused exactly as `\1`..`\9` refuse it.
let Err(Refused { why, .. }) = compile_pcre("(?-u)\\400") else { panic!("pattern assertion failed") };
assert_eq!(&*why, "octal escape value is greater than 0xFF");
// Without `(?-u)` the same escape still names U+0100.
assert!(pcre_span_eq(compile_pcre("\\400")?.find("\u{0100}".as_bytes()), 0, 2));
// `\0` keeps PCRE2's two-digit tail, so `\0777` is `?` then `7`.
assert!(pcre_span_eq(compile_pcre("(?-u)\\0777")?.find(b"?7"), 0, 2));
Ok(())
});
}

#[test]
fn pcre_scoped_u_groups_step_align_and_search_by_byte() {
rt::testing::check(|| {
let e_acute: &[u8] = b"\xc3\xa9";
// A scoped byte group searches candidate starts at every byte, even inside a UTF-8 scalar.
assert_eq!(compile_pcre("(?-u:.)")?.count_all(e_acute, false), 2);
assert!(pcre_span_eq(compile_pcre("(?-u:\\xa9)")?.find_at(e_acute, 1), 1, 2));
assert!(pcre_span_eq(compile_pcre("(?-u:[^\\xc3])")?.find(e_acute), 1, 2));
// A scoped byte class and its backreference count bytes, never decoded scalars.
let euro: &[u8] = b"\xe2\x82\xac==\x82\xac";
assert!(pcre_span_eq(compile_pcre("(?-u:([\\x80-\\xff]+)==\\1)")?.find(euro), 1, 7));
Ok(())
});
}

#[test]
fn pcre_auto_possessification_never_calls_raw_bytes_and_utf_8_scalars_disjoint() {
rt::testing::check(|| {
let pairs: &[u8] = b"\xc3\xa9\xc3\xa9";
// One unit is `\xc3\xa9` either way it is read, so the greedy run must give back one unit
// for the trailing `.` (0..3) and for the trailing literal (0..4).
assert!(pcre_span_eq(compile_pcre("(?-u)(?:\\xc3\\xa9)+.")?.find(pairs), 0, 3));
assert!(pcre_span_eq(compile_pcre("(?-u)(?:\\xc3\\xa9)+\\xc3\\xa9")?.find(pairs), 0, 4));
// A byte-mode `.` and a Unicode `é` overlap: `C3 A9` is both two bytes and one `é`.
assert!(pcre_span_eq(compile_pcre("(?-u:.+)é")?.find(pairs), 0, 4));
assert!(pcre_span_eq(compile_pcre(".+(?-u:\\xc3\\xa9)")?.find("aé".as_bytes()), 0, 3));
// A run-anchor gap may not treat the `é` run and the raw byte class as disjoint, either.
let mixed: &[u8] = b"\xc3\xa9\xff==";
assert!(pcre_span_eq(compile_pcre("[é]+(?-u:[\\xc3\\xa9\\xff])*==")?.find(mixed), 0, 5));
Ok(())
});
}

#[test]
fn pcre_lookbehind_over_raw_bytes_steps_back_by_bytes_not_scalars() {
rt::testing::check(|| {
// One byte of alternation, matched and refused as a raw byte.
assert!(pcre_span_eq(compile_pcre("(?-u)(?<=\\xff|\\xfe)a")?.find(b"\xffa"), 1, 2));
assert!(matches!(compile_pcre("(?-u)(?<!\\xff|\\xfe)a")?.find(b"\xffa"), None));
// Two bytes of lookbehind are one `é`: a scalar step would walk off the front of the buffer.
assert!(pcre_span_eq(compile_pcre("(?-u)(?<=..)a")?.find("éa".as_bytes()), 2, 3));
// `a?\xa9` is one or two bytes wide, so both byte starts before `b` are candidates.
assert!(pcre_span_eq(compile_pcre("(?-u)(?<=a?\\xa9)b")?.find("éb".as_bytes()), 2, 3));
Ok(())
});
}

#[test]
fn pcre_unicode_i_backreference_over_a_raw_byte_group_folds_to_another_width() {
rt::testing::check(|| {
// `\1` under `(?i)` need not spell the captured bytes: 'k' (1B) folds to '\u212a' (3B) and
// '\u212a' (3B) back to 'k' (1B), so a byte-unit lookbehind must accept either width.
assert!(pcre_span_eq(compile_pcre("(k)(?-u:.*)(?i)(?<=\\1(?-u:\\xff))a")?.find(b"k\xe2\x84\xaa\xffa"), 0, 6));
let hay: &[u8] = b"\xe2\x84\xaak\xffa";
let wide: Str = Str::lit("(\u{212A})(?-u:.*)(?i)(?<=\\1(?-u:\\xff))a");
assert!(pcre_span_eq(compile_pcre(&wide)?.find(hay), 0, 6));
let negated: Str = Str::lit("(\u{212A})(?-u:.*)(?i)(?<!\\1(?-u:\\xff))a");
assert!(matches!(compile_pcre(&negated)?.find(hay), None));
// A raw two-byte capture '\u017f' folds to the one byte 's', so the byte-unit lookbehind must
// admit a one-byte \1 where the capture took two.
assert!(pcre_span_eq(compile_pcre("(?i)(?<=(?-u:(..))\\1)a")?.find(b"\xc5\xbfsa"), 3, 4));
// The same fold floors the minimum span, so the prefilter cannot demand six bytes here.
assert!(pcre_span_eq(compile_pcre("(?-u:(...))(?i:\\1)")?.find(b"\xe2\x84\xaak"), 0, 4));
Ok(())
});
}

#[test]
fn pcre_h_and_v_are_every_byte_but_their_class_under_u() {
rt::testing::check(|| {
let ff: &[u8] = b"\xff";
assert!(pcre_span_eq(compile_pcre("(?-u)\\H")?.find(ff), 0, 1));
assert!(pcre_span_eq(compile_pcre("(?-u)\\V")?.find(ff), 0, 1));
assert_eq!(compile_pcre("(?-u)\\H")?.count_all("é".as_bytes(), false), 2);
assert!(pcre_span_eq(compile_pcre("(?-u)[\\H\\xff]+\\xff\\xff")?.find(b"\xff\xff\xff"), 0, 3));
Ok(())
});
}

#[test]
fn pcre_in_class_octal_and_braced_hex_are_raw_bytes_under_u() {
rt::testing::check(|| {
let ff: &[u8] = b"\xff";
let y_diaeresis: &[u8] = b"\xc3\xbf";
assert!(pcre_span_eq(compile_pcre("(?-u)[\\377]")?.find(ff), 0, 1));
assert!(matches!(compile_pcre("(?-u)[\\377]")?.find(y_diaeresis), None));
assert!(pcre_refused("(?-u)[\\400]"));
assert!(pcre_span_eq(compile_pcre("(?-u)\\x{ff}")?.find(ff), 0, 1));
assert!(matches!(compile_pcre("(?-u)\\x{ff}")?.find(y_diaeresis), None));
assert!(pcre_refused("(?-u)\\x{100}"));
Ok(())
});
}

#[test]
fn pcre_instruction_budget_bounds_a_run_that_takes_almost_no_backtracking_steps() {
rt::testing::check(|| {
// 2000 zero-width `(?=a)` assertions before each byte cost 2000 instructions per input byte
// while charging one choice step for the loop, so `PCRE_INSN_BUDGET` alone refuses it.
let m: PcreMatcher = compile_pcre("^(?:(?=a){2000}a)+$")?;
let hay: Str = pcre_repeat_str("a", 20_000);
let mut sc: PcreScratch = m.scratch();
assert!(matches!(m.find_at_scratch(hay.as_bytes(), 0, &mut sc), None));
assert!(sc.budget_exceeded());
// The instruction budget stopped this attempt: the step budget is far from spent.
assert!(sc.insns >= PCRE_INSN_BUDGET);
assert!(sc.steps < PCRE_STEP_BUDGET);
Ok(())
});
}

#[test]
fn pcre_refuses_a_trail_of_repeated_zero_width_captures_on_the_trail_cap_not_on_memory() {
rt::testing::check(|| {
// 500 empty groups trail about a thousand undo records per loop iteration, one per input
// byte, so a few thousand iterations would grow the trail past its cap.
let mut groups: Str = Str::new();
for _i in 0u64..500 {
groups.push_str("()");
}
let pattern: Str = rt::text(&[&"^(?:", &groups, &"a)*$"]);
let m: PcreMatcher = compile_pcre(&pattern)?;
let hay: Str = pcre_repeat_str("a", 4096);
let mut sc: PcreScratch = m.scratch();
assert!(matches!(m.find_at_scratch(hay.as_bytes(), 0, &mut sc), None));
assert!(sc.budget_exceeded());
// Neither work budget is spent, so `PCRE_MAX_TRAIL` is what refused this attempt.
assert!(sc.insns < PCRE_INSN_BUDGET);
assert!(sc.steps < PCRE_STEP_BUDGET);
assert!(matches!(m.try_find(hay.as_bytes()), Err(MatchLimitExceeded {  })));
// A short input still matches, and the same scratch starts a fresh budget.
assert!(pcre_span_eq(m.find_at_scratch(b"aa", 0, &mut sc), 0, 2));
assert!(!sc.budget_exceeded());
// Every instruction the VM executes is charged, so a match costs more than zero work.
assert!(sc.insns > 0 && sc.steps > 0);
Ok(())
});
}

#[test]
fn pcre_x_joins_a_unicode_16_indic_conjunct_uax_29_gb9c() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("^\\X$")?;
// क + virama + ष is consonant, linker, consonant: one extended grapheme cluster.
assert!(m.is_match("\u{0915}\u{094D}\u{0937}".as_bytes()));
// Without the linker the second consonant starts a new cluster...
assert!(!m.is_match("\u{0915}\u{0937}".as_bytes()));
// ...and so does a consonant after the conjunct has closed.
assert!(!m.is_match("\u{0915}\u{094D}\u{0937}\u{0937}".as_bytes()));
// A linker before any consonant joins nothing.
assert!(!m.is_match("\u{094D}\u{0937}".as_bytes()));
// Extenders may sit between the consonants as long as a linker follows.
assert!(m.is_match("\u{0915}\u{0301}\u{094D}\u{0301}\u{0937}".as_bytes()));
// The clusters `\X` already read are unchanged.
assert!(m.is_match("e\u{0301}".as_bytes()));
assert!(m.is_match("\u{1F468}\u{200D}\u{1F469}".as_bytes()));
assert!(m.is_match(b"\r\n"));
Ok(())
});
}

#[test]
fn pcre_refuses_escaped_assertions_at_the_ast_node_limit() {
rt::testing::check(|| {
let mut pat = pcre_repeat_str("\\A", PCRE_MAX_NODES);
pat.push_str("\\b");
let Err(Refused { from, why, .. }) = compile_pcre(&pat) else { panic!("pattern assertion failed") };
assert!(from == PCRE_MAX_NODES * 2 && why == "pattern exceeds the 16384 AST node budget");
Ok(())
});
}

#[test]
fn pcre_i_backref_byte_width_saturation_does_not_overflow_on_a_saturated_linear_chain() {
rt::testing::check(|| {
// 20 linear repeat levels (10^21 > u64::MAX) saturate bw.min in O(20) calls without hanging.
let mut pre = Str::lit("((?-u:.{10}))");
for g in 1u64..21 {
pre.push_str(&rt::text(&[&"(\\", &g, &"{10})"]));
}
let mut p1 = pre.clone();
p1.push_str("(?i:\\21)");
let m1: PcreMatcher = compile_pcre(&p1)?;
assert!(!m1.is_match(b"x"));
// Lookbehind evaluates its body's byte width even under {0}, saturating cleanly and
// refusing the unbounded body instead of trapping on u64 overflow.
let mut p2 = pre;
p2.push_str("(?<=(?-u:\\xff)(?i:\\21){0})a");
assert!(pcre_refused(&p2));
Ok(())
});
}

#[test]
fn pcre_x_keeps_uax_29_gb11_exact_across_zwj_repeats_and_post_zwj_extend() {
rt::testing::check(|| {
let clusters: PcreMatcher = compile_pcre("\\X")?;
// GB11 is `ExtPict Extend* ZWJ` exactly, so a second ZWJ ends the chain and starts a cluster.
assert_eq!(clusters.count_all("\u{1F468}\u{200D}\u{200D}\u{1F469}".as_bytes(), false), 2);
// An Extend after the ZWJ breaks the chain as well.
assert_eq!(clusters.count_all("\u{1F468}\u{200D}\u{0300}\u{200D}\u{1F469}".as_bytes(), false), 2);
// A whole ZWJ family still reads as one cluster.
assert_eq!(clusters.count_all("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}".as_bytes(), false), 1);
// Two emoji with no ZWJ are two clusters, and CR LF stays one cluster.
assert_eq!(clusters.count_all("\u{1F468}\u{1F469}".as_bytes(), false), 2);
assert_eq!(clusters.count_all(b"\r\n", false), 1);
assert!(pcre_span_eq(clusters.find("\u{1F468}\u{200D}\u{1F469}".as_bytes()), 0, 11));
assert!(pcre_span_eq(clusters.find("\u{e9}".as_bytes()), 0, 2));
// `(?-u)\X` is raw bytes: each byte, `0x80..=0xFF` included, is one cluster, but CR LF is one.
let raw: PcreMatcher = compile_pcre("(?-u)\\X")?;
assert!(pcre_span_eq(raw.find(b"\x80"), 0, 1));
assert!(pcre_span_eq(raw.find(b"\xc3\xa9"), 0, 1));
assert!(pcre_span_eq(raw.find(b"\r\n"), 0, 2));
assert_eq!(raw.count_all(b"\r\n\x80", false), 2);
Ok(())
});
}

#[test]
fn pcre_run_anchor_drops_a_gap_set_that_holds_the_literal_s_first_byte() {
rt::testing::check(|| {
// `[^a]*` holds `=`, so the byte before a `=` hit does not end the `a+` run, and a literal
// window would try all 2000 run starts for every one of 2000 `=`s.
let mut hay: Str = pcre_repeat_str("a", 2000);
hay.push_str(&pcre_repeat_str("=", 2000));
hay.push_str("!");
let m: PcreMatcher = compile_pcre("(a+)[^a]*=\\1z")?;
assert!(!m.plan.anchor.use_lit);
assert!(!m.try_is_match(hay.as_bytes())?);
Ok(())
});
}

#[test]
fn pcre_grapheme_loop_with_no_run_anchor_is_bounded_by_the_search_wide_ceiling() {
rt::testing::check(|| {
// `\X+!` re-reads the whole suffix at every start, so the sum of thousands of starts is what
// has to stop it: no single start offset spends more than its own budget.
let hay: Str = pcre_repeat_str("a", 20_000);
let m: PcreMatcher = compile_pcre("\\X+!")?;
assert!(!m.is_linear && !m.plan.anchor.ok);
assert!(matches!(m.try_is_match(hay.as_bytes()), Err(MatchLimitExceeded {  })));
Ok(())
});
}

#[test]
fn pcre_search_wide_budget_refuses_backtracking_that_repeats_at_every_start() {
rt::testing::check(|| {
// Every `a` run fails inside its own step budget, so only the sum over thousands of starts
// shows how super-linear `(?:a|aa)+$` is.
let mut block: Str = pcre_repeat_str("a", 22);
block.push_str("!");
let mut hay: Str = Str::new();
for _i in 0u64..1000 {
hay.push_str(&block);
}
let m: PcreMatcher = compile_pcre("(?:a|aa)+$")?;
assert!(matches!(m.try_is_match(hay.as_bytes()), Err(MatchLimitExceeded {  })));
Ok(())
});
}

#[test]
fn pcre_x_charges_the_work_budget_inside_one_huge_cluster() {
rt::testing::check(|| {
// `a` plus 50k combining marks is a single cluster, so `(?=\X)` at every position rescans the
// whole tail: about 1.25e9 UCD lookups, none of which any single start offset's budget sees.
let mut hay: Str = Str::lit("a");
hay.push_str(&pcre_repeat_str("\u{0300}", 50_000));
let m: PcreMatcher = compile_pcre("^(?:.(?=\\X))+z")?;
assert!(matches!(m.try_is_match(hay.as_bytes()), Err(MatchLimitExceeded {  })));
Ok(())
});
}

#[test]
fn pcre_backreference_compares_charge_the_work_budget() {
rt::testing::check(|| {
// `\1` grows to 4000 bytes and `(?=\1)a` compares it again from every start of the run: about
// 2.7e9 byte compares that fit inside no single start offset's step budget.
let hay: Str = pcre_repeat_str("a", 4000);
let m: PcreMatcher = compile_pcre("^(a+)(?:(?=\\1)a)+z")?;
assert!(matches!(m.try_is_match(hay.as_bytes()), Err(MatchLimitExceeded {  })));
Ok(())
});
}

#[test]
fn pcre_lazy_repetition_charges_the_work_budget_for_its_lower_bound() {
rt::testing::check(|| {
// Inside a lookahead, `a{65535,}?` scans 65535 units before it gives one back, at every start.
let hay: Str = pcre_repeat_str("a", 80_000);
let m: PcreMatcher = compile_pcre("^(?:(?=a{65535,}?)a)+z")?;
assert!(matches!(m.try_is_match(hay.as_bytes()), Err(MatchLimitExceeded {  })));
Ok(())
});
}

#[test]
fn pcre_linear_search_reads_only_a_literal_anchor_s_windows() {
rt::testing::check(|| {
// `\w+!` and `[AEIOU]+!` anchor on `!`, so a haystack without one costs one literal scan
// instead of a full run scan at every start: 2e10 units otherwise.
let words: Str = pcre_repeat_str("a", 200_000);
let word_m: PcreMatcher = compile_pcre("\\w+!")?;
assert!(word_m.is_linear && word_m.plan.anchor.use_lit);
assert!(!word_m.try_is_match(words.as_bytes())?);
// Every `A` here starts a run the anchor's `[AEIOU]+` accepts, so the haystack really
// reaches the literal scan for `!` and computes the anchor miss instead of the start mask
// rejecting each byte.
let vowels: Str = pcre_repeat_str("AEIOU", 200_000);
let vowel_m: PcreMatcher = compile_pcre("[AEIOU]+!")?;
assert!(vowel_m.is_linear && vowel_m.plan.anchor.use_lit);
assert_eq!(vowels.len() as u64, 1_000_000);
assert!(!vowel_m.try_is_match(vowels.as_bytes())?);
Ok(())
});
}

#[test]
fn pcre_x_keeps_the_u_scope_it_was_parsed_in_not_the_flags_left_at_the_end() {
rt::testing::check(|| {
// A Unicode `\X` joins the combining mark; the scoped `(?-u)` literal after it is one byte.
let mixed: PcreMatcher = compile_pcre("\\X(?-u)a")?;
assert!(pcre_span_eq(mixed.find("e\u{0301}a".as_bytes()), 0, 4));
// An ill-formed lead byte is no cluster at all, so no start of `\x80a` matches.
assert!(matches!(mixed.find(b"\x80a"), None));
// A raw-mode `\X` steps one byte, and the following `(?u)` atom reads scalars again.
let raw_then_atom: PcreMatcher = compile_pcre("(?-u)\\X(?u)a")?;
assert!(pcre_span_eq(raw_then_atom.find(b"\x80a"), 0, 2));
let raw_then_cluster: PcreMatcher = compile_pcre("(?-u)\\X(?u)\\X")?;
assert!(pcre_span_eq(raw_then_cluster.find(b"\x80\xc3\xa9"), 0, 3));
// `(?-u:\X)` names only raw bytes, so a candidate start exists at every byte: the interior
// byte of `é` is a real match at offset 1 instead of being aligned past.
let raw: PcreMatcher = compile_pcre("(?-u:\\X)")?;
assert!(!raw.unicode);
assert!(pcre_span_eq(raw.find(b"\x80"), 0, 1));
assert_eq!(raw.count_all(b"\xc3\xa9", false), 2);
assert!(pcre_span_eq(raw.find_at(b"\xc3\xa9", 1), 1, 2));
Ok(())
});
}

#[test]
fn pcre_linear_anchor_windows_cover_direct_hits_gap_hits_and_a_requested_floor() {
rt::testing::check(|| {
// Direct window: the literal `!` closes the `\w+` run.
let direct: PcreMatcher = compile_pcre("\\w+!")?;
assert!(direct.is_linear && direct.plan.anchor.use_lit && !direct.plan.anchor.has_gap);
assert!(pcre_span_eq(direct.find(b"abc!"), 0, 4));
// A requested floor clamps the window start, so the run is entered at byte 2.
assert!(pcre_span_eq(direct.find_at(b"abc!", 2), 2, 4));
// The second literal hit matches only after the first hit's window fails (`(?=z)` is zero-width).
let second: PcreMatcher = compile_pcre("\\w+!(?=z)")?;
assert!(second.is_linear && second.plan.anchor.use_lit);
assert!(pcre_span_eq(second.find(b"abc!x def!z"), 6, 10));
// Gap window: possessive `[^a=]*+` sits between the `a++` run and the `=z` literal.
let gap: PcreMatcher = compile_pcre("a++[^a=]*+=z")?;
assert!(gap.is_linear && gap.plan.anchor.use_lit && gap.plan.anchor.has_gap);
assert!(pcre_span_eq(gap.find(b"aaabbb=z"), 0, 8));
Ok(())
});
}

#[test]
fn pcre_linear_run_skip_leaves_a_failed_x_run_and_matches_in_the_next_one() {
rt::testing::check(|| {
// Every start inside an `a` run ends at the same `[bc]` check, so the run-end skip jumps the
// whole run whenever its end holds no `b`/`c`.
let m: PcreMatcher = compile_pcre("a+[bc]")?;
assert!(m.is_linear && m.plan.anchor.ok && m.plan.anchor.run_skip_ok && !m.plan.anchor.use_lit);
assert!(pcre_span_eq(m.find(b"aaaaXaaaab"), 5, 10));
// A run that reaches EOF cannot be followed by `[bc]` at all.
assert!(matches!(m.find(b"aaaaXaaaa"), None));
Ok(())
});
}

#[test]
fn pcre_charges_repeat_scans_outside_backtracking_so_multi_start_repeats_cannot_rescan_free() {
rt::testing::check(|| {
// `\w{65534,65535}?x` scans 65534 units at every start before any choice is pushed, and
// never finds its `x`, so the scanned units themselves must pay into the search-wide
// instruction ceiling instead of rescanning the haystack for free.
let lazy_reps: PcreMatcher = compile_pcre("\\w{65534,65535}?x")?;
let hay: Str = pcre_repeat_str("a", 200_000);
assert!(matches!(lazy_reps.try_is_match(hay.as_bytes()), Err(MatchLimitExceeded {  })));
// A possessive run gives nothing back, so every start rescans the whole run for no steps.
let poss: PcreMatcher = compile_pcre("a++(?:b|c)")?;
assert!(matches!(poss.try_is_match(hay.as_bytes()), Err(MatchLimitExceeded {  })));
Ok(())
});
}

#[test]
fn pcre_linear_work_budget_stops_quadratic_multi_start_run_scans() {
rt::testing::check(|| {
// `\w+!$` is linear, so every start offset costs one whole run scan: only the register work
// budget inside `pcre_run_linear` can stop the sum over 200k starts.
let end_anchor: PcreMatcher = compile_pcre("\\w+!$")?;
assert!(end_anchor.is_linear);
let mut hay_end: Str = pcre_repeat_str("a", 200_000);
hay_end.push_str("!x");
assert!(matches!(end_anchor.try_is_match(hay_end.as_bytes()), Err(MatchLimitExceeded {  })));
// `a++b++c` is linear too, and every `b` sits inside `follow_mask`, so no run-end skip helps.
let three: PcreMatcher = compile_pcre("a++b++c")?;
assert!(three.is_linear);
let mut hay_three: Str = pcre_repeat_str("a", 100_000);
hay_three.push_str(&pcre_repeat_str("b", 100_000));
assert!(matches!(three.try_is_match(hay_three.as_bytes()), Err(MatchLimitExceeded {  })));
Ok(())
});
}

#[test]
fn pcre_wide_alternation_over_megabytes_never_false_refuses_on_the_search_ceiling() {
rt::testing::check(|| {
// A literal-anchored 12-way alternation over 1.2 MB: the mandatory `z` is absent, so one
// literal scan proves the miss.
let anchored: PcreMatcher = compile_pcre("(?:aa|bb|cc|dd|ee|ff|gg|hh|ii|jj|kk|ll)z")?;
let hay: Str = pcre_repeat_str("xy", 600_000);
assert!(!anchored.try_is_match(hay.as_bytes())?);
// With no mandatory literal the alternation is tested against a linear-time mask at every
// offset, and the per-byte step and instruction grants must still cover every start.
let wide: PcreMatcher = compile_pcre("(?:aa|bb|cc|dd|ee|ff|gg|hh|ii|jj|kk|ll)")?;
assert!(!wide.try_is_match(hay.as_bytes())?);
Ok(())
});
}

#[test]
fn pcre_lazy_repetition_with_a_zero_minimum_runs_inside_a_live_backtracking_attempt() {
rt::testing::check(|| {
// A greedy `\w+` pushes a choice before `.*?` runs, and a lookahead runs its body at
// `depth > 0`, so `.*?`, `a*?` and `a??` all execute in backtracking mode with `min == 0`.
// Their scan cap is then legitimately zero, which must never be read as a spent step budget.
let backref: PcreMatcher = compile_pcre("(\\w+).*?\\1")?;
assert!(pcre_span_eq(backref.try_find(b"abxxab")?, 0, 6));
let look: PcreMatcher = compile_pcre("(?=.*?a)b")?;
assert!(pcre_span_eq(look.try_find(b"ba")?, 0, 1));
let alt: PcreMatcher = compile_pcre("(?:x|a*?b|y)")?;
assert!(pcre_span_eq(alt.try_find(b"ab")?, 0, 2));
Ok(())
});
}

#[test]
fn pcre_run_end_skip_stays_linear_when_the_byte_after_a_run_admits_the_next_atom() {
rt::testing::check(|| {
// `[cd]` accepts the `c` that ends a 200k-long `[aA]` run, so the run gives no skip. The
// `skip_checked` watermark remembers that run end, so every later start inside the same run
// answers without rescanning it: `O(hay.len)` instead of `O(hay.len²)`.
let mut hay: Str = pcre_repeat_str("a", 200_000);
hay.push_str("c");
let fixed: PcreMatcher = compile_pcre("[aA]{2}[cd][yz]")?;
assert!(fixed.plan.anchor.ok && fixed.plan.anchor.run_skip_ok);
assert!(!fixed.try_is_match(hay.as_bytes())?);
let bounded: PcreMatcher = compile_pcre("[aA]{2,10}[cd][yz]")?;
assert!(!bounded.try_is_match(hay.as_bytes())?);
let alternated: PcreMatcher = compile_pcre("[aA]{2}[cd](?:y|z)")?;
assert!(!alternated.try_is_match(hay.as_bytes())?);
// The run-end skip also proves that a run reaching EOF cannot be followed by `[bc]` at all.
let run_only: Str = pcre_repeat_str("a", 200_000);
let plain: PcreMatcher = compile_pcre("a+[bc]")?;
assert!(!plain.try_is_match(run_only.as_bytes())?);
Ok(())
});
}

#[test]
fn pcre_unicode_case_folded_backref_to_a_raw_u_x_group_counts_its_bytes() {
rt::testing::check(|| {
// Group 1 is three raw bytes (U+212A KELVIN SIGN) and `(?i:\1)` matches a plain `k`, so the
// pattern needs 3 bytes plus the backref's own floor: a 4-byte haystack must not be refused.
let kelvin: PcreMatcher = compile_pcre("(?-u:(\\X\\X\\X))(?i:\\1)")?;
assert!(pcre_span_eq(kelvin.find(b"\xe2\x84\xaak"), 0, 4));
// `(?-u:\X\X)` captures the two bytes of U+017F (LATIN SMALL LETTER LONG S), then `(?i)\1`
// matches the plain `s` that follows it.
let long_s: PcreMatcher = compile_pcre("((?-u:\\X\\X))(?i)\\1")?;
assert!(pcre_span_eq(long_s.find("\u{017f}s".as_bytes()), 0, 3));
Ok(())
});
}

#[test]
fn pcre_64_arm_alternation_entering_the_vm_at_every_byte_never_false_refuses() {
rt::testing::check(|| {
// Every arm starts with `a`, so every byte of a 1.2 MB haystack passes the start mask and
// enters the backtracking VM (about 150M steps) while the mandatory `z` is absent. The
// per-byte step and instruction grants scale with the program width, so this is a plain miss.
let alphabet: Str = Str::lit("0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_=");
let mut arms: Str = Str::lit("(?:");
for i in 0u64..64 {
if i > 0 {
arms.push_str("|");
}
arms.push_str("a");
arms.push_str(&alphabet[i as usize..(i + 1) as usize]);
}
arms.push_str(")z");
let wide: PcreMatcher = compile_pcre(&arms)?;
assert!(!wide.is_linear);
let hay: Str = pcre_repeat_str("a", 1_200_000);
assert!(!wide.try_is_match(hay.as_bytes())?);
Ok(())
});
}

#[test]
fn pcre_option_absence_sentinels_distinguish_some_0_from_none() {
rt::testing::check(|| {
// Empty capture at byte 0 (`Some(0)`) must match `\1`, while an unparticipating group (`None`) misses.
let cap_zero: PcreMatcher = compile_pcre("(?:()|(z))a\\1")?;
let Some(caps) = cap_zero.captures_at(b"a", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(caps[0], 0, 1));
assert!(pcre_span_eq(caps[1], 0, 0));
assert!(matches!(caps[2], None));
let cap_unset: PcreMatcher = compile_pcre("(z)?a\\1")?;
assert!(matches!(cap_unset.find(b"a"), None));
assert!(pcre_span_eq(cap_unset.find(b"zaz"), 0, 3));
// Reuse one PcreScratch across a match setting group 1 at offset 0, a miss where a stale
// `Some(0)` would let `\1` spuriously match `"za"`, and a match leaving group 1 unset.
let cap_reuse: PcreMatcher = compile_pcre("^(?:()|(z))a(?:\\1|z)")?;
let mut sc: PcreScratch = cap_reuse.scratch();
assert!(pcre_span_eq(cap_reuse.find_at_scratch(b"a", 0, &mut sc), 0, 1));
assert!(pcre_span_eq(pcre_cap_span(&sc, 1), 0, 0));
assert!(matches!(pcre_cap_span(&sc, 2), None));
assert!(matches!(cap_reuse.find_at_scratch(b"za", 0, &mut sc), None));
assert!(pcre_span_eq(cap_reuse.find_at_scratch(b"zaz", 0, &mut sc), 0, 3));
assert!(matches!(pcre_cap_span(&sc, 1), None));
assert!(pcre_span_eq(pcre_cap_span(&sc, 2), 0, 1));
// Zero-width match at byte 0 and `\K` leaving the start at byte 0 record `Some(0)`, never `None`.
assert!(pcre_span_eq(compile_pcre("(?=a)")?.find(b"a"), 0, 0));
assert!(pcre_span_eq(compile_pcre("\\K(?=a)")?.find(b"a"), 0, 0));
// Loop-guard slots at byte 0 (`Some(0)`) break zero-width repetition without conflating with unset.
assert!(pcre_span_eq(compile_pcre("(|a)*")?.find(b"a"), 0, 0));
assert!(pcre_span_eq(compile_pcre("(?:a*)*b")?.find(b"b"), 0, 1));
let Some(zw_caps) = compile_pcre("((?:))*")?.captures_at(b"a", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(zw_caps[0], 0, 0));
assert!(pcre_span_eq(zw_caps[1], 0, 0));
// Lookbehind target offset `Some(0)` must stop at byte 0 rather than scanning forward into `"a"`.
assert!(pcre_span_eq(compile_pcre("(?<=)a")?.find(b"a"), 0, 1));
assert!(pcre_span_eq(compile_pcre("(?<=^)a")?.find(b"a"), 0, 1));
assert!(matches!(compile_pcre("(?<!^)a")?.find(b"a"), None));
let Some(lb_caps) = compile_pcre("(?<=(a?))a")?.captures_at(b"a", 0) else { panic!("pattern assertion failed") };
assert!(pcre_span_eq(lb_caps[0], 0, 1));
assert!(pcre_span_eq(lb_caps[1], 0, 0));
// Lazy `PcreChoice.back_min`: unbounded (`None`) and bounded spans pinned when exceeding `max`.
assert!(pcre_span_eq(compile_pcre("a*?b")?.find(b"aaab"), 0, 4));
assert!(pcre_span_eq(compile_pcre("a{1,1}?b")?.find(b"ab"), 0, 2));
assert!(pcre_span_eq(compile_pcre("a{1,1}?b")?.find(b"aab"), 1, 3));
assert!(pcre_span_eq(compile_pcre("a{0,0}?b")?.find(b"b"), 0, 1));
assert!(pcre_span_eq(compile_pcre("a{0,0}?b")?.find(b"ab"), 1, 2));
assert!(pcre_span_eq(compile_pcre("a{1,2}?b")?.find(b"aab"), 0, 3));
assert!(pcre_span_eq(compile_pcre("a{1,2}?b")?.find(b"aaab"), 1, 4));
assert!(matches!(compile_pcre("^a{1,2}?b")?.find(b"aaab"), None));
// Branch reset records group body into `Option<u64>` cleanly for width checks and backrefs.
assert!(pcre_span_eq(compile_pcre("(?<=(?|(a)|(bb)))x")?.find(b"ax"), 1, 2));
assert!(pcre_span_eq(compile_pcre("(?<=(?|(a)|(bb)))x")?.find(b"bbx"), 2, 3));
assert!(pcre_refused("(?<=(a\\1))x"));
Ok(())
});
}

#[test]
fn pcre_exact_literal_matcher_agrees_with_shared_lead_exact_eq_across_lengths() {
rt::testing::check(|| {
assert!(pcre_exact_holds(b"", 0, b""));
assert!(!pcre_exact_holds(b"", 1, b""));
let hay: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
let lens: [u64; 12] = [0, 1, 2, 3, 4, 7, 8, 15, 16, 17, 24, 32];
for i in 0u64..12 {
let n: u64 = lens[i as usize];
let needle = &hay[..n as usize];
assert!(pcre_exact_holds(hay, 0, needle));
assert!(!pcre_exact_holds(hay, hay.len() as u64 + 1, needle));
if n > 0 {
assert!(!pcre_exact_holds(hay, 1, needle));
assert!(pcre_exact_holds(hay, hay.len() as u64 - n, &hay[(hay.len() as u64 - n) as usize..hay.len()]));
assert!(!pcre_exact_holds(hay, hay.len() as u64 - n + 1, needle));
// Past-end bound with all `n - 1` prefix bytes matching.
assert!(!pcre_exact_holds(&hay[..(n - 1) as usize], 0, needle));
// Mismatch only at final byte `n - 1` (and middle byte `n / 2` for `n >= 3`).
let mut bad_last: Vec<u8> = Vec::with_capacity(n as usize);
for k in 0..n {
bad_last.push(needle[k as usize]);
}
bad_last[(n - 1) as usize] = needle[(n - 1) as usize] ^ 1;
assert!(!pcre_exact_holds(hay, 0, &bad_last));
if n >= 3 {
let mut bad_mid: Vec<u8> = Vec::with_capacity(n as usize);
for k in 0..n {
bad_mid.push(needle[k as usize]);
}
let mid: u64 = n / 2;
bad_mid[mid as usize] = needle[mid as usize] ^ 1;
assert!(!pcre_exact_holds(hay, 0, &bad_mid));
}
} else {
assert!(pcre_exact_holds(hay, hay.len() as u64, needle));
}
}
// Prefilter masked literal append/equality and combined behind+prefix extraction.
let m: PcreMatcher = compile_pcre("(?<=struct )(?i)alpha(?=\\s)")?;
assert!(pcre_span_eq(m.find(b"xx struct AlPhA "), 10, 15));
Ok(())
});
}

#[test]
fn pcre_count_accumulates_backtracking_budget_across_matches_without_resetting() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("(?:a+)+b|x")?;
let one: &[u8] = b"aaaaaaaaaaax";
let two: &[u8] = b"aaaaaaaaaaaxaaaaaaaaaaax";
let mut sc1 = m.scratch();
let mut sc2 = m.scratch();
assert_eq!(pcre_count(&m, one, false, &mut sc1), 1);
assert_eq!(pcre_count(&m, two, false, &mut sc2), 2);
assert!(sc2.total_steps > sc1.total_steps);
assert!(sc2.total_steps > sc1.total_steps + (sc1.total_steps / 2));
Ok(())
});
}

#[test]
fn pinned_unicode_pat_word_includes_mn_and_pc_when_pcre_mode_is_enabled() {
rt::testing::check(|| {
let raw: Str = Str::lit("0301 ; Mn\n203F ; Pc\n0041 ; Lu\n");
let mut gb: Vec<u8> = Vec::new();
for i in 0..raw.len() as u64 {
gb.push(raw.as_bytes()[i as usize]);
}
let u: Unicode = Unicode { general: gb, properties: Vec::new(), folding: Vec::new() };
let mut p_pcre: Parser = pat_parser("\\w", false);
p_pcre.pcre_mode = true;
let s_pcre: Set = pat_word(&mut p_pcre, &u)?;
let mut has_a: bool = false;
let mut has_mn: bool = false;
let mut has_pc: bool = false;
for i in 0..s_pcre.ranges.len() as u64 {
let r = s_pcre.ranges[i as usize];
if r.lo <= 0x0041 && 0x0041 < r.hi {
has_a = true;
}
if r.lo <= 0x0301 && 0x0301 < r.hi {
has_mn = true;
}
if r.lo <= 0x203F && 0x203F < r.hi {
has_pc = true;
}
}
assert!(has_a && has_mn && has_pc);
let mut p_def: Parser = pat_parser("\\w", false);
let s_def: Set = pat_word(&mut p_def, &u)?;
let mut def_has_mn: bool = false;
let mut def_has_pc: bool = false;
for i in 0..s_def.ranges.len() as u64 {
let r = s_def.ranges[i as usize];
if r.lo <= 0x0301 && 0x0301 < r.hi {
def_has_mn = true;
}
if r.lo <= 0x203F && 0x203F < r.hi {
def_has_pc = true;
}
}
assert!(!def_has_mn && !def_has_pc);
Ok(())
});
}

pub(crate) fn pcre_parsed_nul_at(pattern: &str) -> Result<Option<u64>, Refused> {
let mut p: Parser = pat_parser(pattern, true);
p.budget = BudgetMode::Runtime;
p.pcre_mode = true;
let mut ast = pcre_ast_new();
let _ = pat_tree(&mut p, &empty_unicode(), &mut ast)?;
Ok(p.literal_nul_at)
}

#[test]
fn pcre_in_class_octal_nul_records_literal_nul_at() {
rt::testing::check(|| {
assert!(pcre_parsed_nul_at("[\\0]")? == Some(1));
assert!(pcre_parsed_nul_at("[\\000]")? == Some(1));
assert!(pcre_parsed_nul_at("a[\\0]")? == Some(2));
assert!(matches!(pcre_parsed_nul_at("[a\\0]")?, None));
assert!(matches!(pcre_parsed_nul_at("[^\\0]")?, None));
assert!(matches!(pcre_parsed_nul_at("[\\0-\\1]")?, None));
assert!(matches!(pcre_parsed_nul_at("[\\012]")?, None));
assert!(matches!(pcre_parsed_nul_at("[\\0001]")?, None));
Ok(())
});
}

#[test]
fn pcre_linear_anchor_charges_literal_scan_work_against_the_instruction_ceiling() {
rt::testing::check(|| {
let long_lit: Str = pcre_repeat_str("a", 4096);
let mut pat: Str = Str::lit("b++");
pat.push_str(&long_lit);
let m: PcreMatcher = compile_pcre(&pat)?;
assert!(m.is_linear && m.plan.anchor.use_lit && m.plan.anchor.lit.bytes.len() == 4096);
let mut ok_hay: Str = pcre_repeat_str("x", 10_000);
ok_hay.push_str("b");
ok_hay.push_str(&long_lit);
assert!(pcre_span_eq(m.try_find(ok_hay.as_bytes())?, 10_000, 14_097));
let rep_hay: Str = pcre_repeat_str("a", 50_000);
assert!(matches!(m.try_is_match(rep_hay.as_bytes()), Err(MatchLimitExceeded {  })));
let mut work: u64 = 0;
assert!(matches!(pcre_lit_find_budgeted(&m.plan.anchor.lit, rep_hay.as_bytes(), 0, &mut work, 1000), ScanStep::OverBudget));
Ok(())
});
}

pub(crate) fn pcre_scan_eq(got: ScanStep, want: u64) -> bool {
match got {
ScanStep::Hit(end) => end == want,
ScanStep::Miss => false,
ScanStep::OverBudget => false,
}
}

pub(crate) fn pcre_hits_match_limit(m: &PcreMatcher, hay: &[u8]) -> bool {
matches!(m.try_is_match(hay), Err(MatchLimitExceeded {  })) && matches!(m.try_find(hay), Err(MatchLimitExceeded {  })) && matches!(m.try_count_all(hay, false), Err(MatchLimitExceeded {  }))
}

#[test]
fn pcre_backtracking_anchor_charges_literal_scan_work_against_the_instruction_ceiling() {
rt::testing::check(|| {
let long_lit: Str = pcre_repeat_str("a", 4096);
let rep_hay: Str = pcre_repeat_str("a", 50_000);
let mut alt_pat: Str = Str::lit("b++");
alt_pat.push_str(&long_lit);
alt_pat.push_str("(?:c|d)");
let m_alt: PcreMatcher = compile_pcre(&alt_pat)?;
assert!(!m_alt.is_linear && m_alt.plan.anchor.use_lit && m_alt.plan.anchor.lit.bytes.len() == 4096);
let mut alt_ok: Str = pcre_repeat_str("x", 10_000);
alt_ok.push_str("b");
alt_ok.push_str(&long_lit);
alt_ok.push_str("d");
assert!(m_alt.try_is_match(alt_ok.as_bytes())?);
assert!(pcre_span_eq(m_alt.try_find(alt_ok.as_bytes())?, 10_000, 14_098));
assert_eq!(m_alt.try_count_all(alt_ok.as_bytes(), false)?, 1);
assert!(pcre_hits_match_limit(&m_alt, rep_hay.as_bytes()));
let mut bref_pat: Str = Str::lit("(b+)");
bref_pat.push_str(&long_lit);
bref_pat.push_str("\\1");
let m_bref: PcreMatcher = compile_pcre(&bref_pat)?;
assert!(!m_bref.is_linear && m_bref.plan.anchor.use_lit && m_bref.plan.anchor.lit.bytes.len() == 4096);
let mut bref_ok: Str = pcre_repeat_str("x", 10_000);
bref_ok.push_str("bb");
bref_ok.push_str(&long_lit);
bref_ok.push_str("bb");
assert!(m_bref.try_is_match(bref_ok.as_bytes())?);
assert!(pcre_span_eq(m_bref.try_find(bref_ok.as_bytes())?, 10_000, 14_100));
assert_eq!(m_bref.try_count_all(bref_ok.as_bytes(), false)?, 1);
assert!(pcre_hits_match_limit(&m_bref, rep_hay.as_bytes()));
let mut sc: PcreScratch = m_bref.scratch();
assert!(pcre_span_eq(m_bref.try_find_at_scratch(bref_ok.as_bytes(), 0, &mut sc)?, 10_000, 14_100));
sc.total_insns = sc.insn_ceiling;
sc.budget_hit = false;
assert!(!pcre_search_anchor(&m_bref, rep_hay.as_bytes(), 0, &mut sc));
assert!(sc.budget_exceeded());
assert_eq!(sc.trail.len() as u64, 0);
for i in 0..sc.caps.len() as u64 {
assert!(matches!(sc.caps[i as usize], None));
}
assert!(matches!(m_bref.captures_at_scratch(rep_hay.as_bytes(), 0, &mut sc), None));
assert!(sc.budget_exceeded());
assert_eq!(sc.trail.len() as u64, 0);
for i in 0..sc.caps.len() as u64 {
assert!(matches!(sc.caps[i as usize], None));
}
assert!(matches!(m_bref.captures_at_scratch(b"none", 0, &mut sc), None));
assert!(!sc.budget_exceeded());
Ok(())
});
}

#[test]
fn pcre_folded_pcre_lit_find_budgeted_and_literal_start_scan_charge_candidate_work() {
rt::testing::check(|| {
let raw: Vec<u8> = vec![b'a'; 64];
let lit: PcreLitSpec = pcre_lit_finish(raw, u64::MAX);
assert!(lit.any_fold && lit.bytes.len() == 64);
// Mixed-case hit after a 20-byte prefix charges skipped bytes plus one literal comparison.
let mut hit_hay: Str = pcre_repeat_str("x", 20);
hit_hay.push_str(&pcre_repeat_str("aA", 32));
let mut w_hit: u64 = 0;
assert!(pcre_scan_eq(pcre_lit_find_budgeted(&lit, hit_hay.as_bytes(), 0, &mut w_hit, 1000), 20));
assert_eq!(w_hit, 84);
// Clean miss with no probe hits charges only `last - scan` (`200 - 64 + 1 = 137`).
let miss_hay: Str = pcre_repeat_str("x", 200);
let mut w_miss: u64 = 0;
assert!(matches!(pcre_lit_find_budgeted(&lit, miss_hay.as_bytes(), 0, &mut w_miss, 1000), ScanStep::Miss));
assert_eq!(w_miss, 137);
let mut w_miss_ob: u64 = 0;
assert!(matches!(pcre_lit_find_budgeted(&lit, miss_hay.as_bytes(), 0, &mut w_miss_ob, 100), ScanStep::OverBudget));
assert_eq!(w_miss_ob, 100);
// Repeated near-matches (`len == 640`) charge per-candidate `m` and exceed `limit == 1000`.
let mut chunk: Str = pcre_repeat_str("aA", 31);
chunk.push_str("ax");
let near_hay: Str = pcre_repeat_str(&chunk, 10);
assert_eq!(near_hay.len() as u64, 640);
let mut w_near: u64 = 0;
assert!(matches!(pcre_lit_find_budgeted(&lit, near_hay.as_bytes(), 0, &mut w_near, 1000), ScanStep::OverBudget));
assert_eq!(w_near, 1000);
let mut w_near_full: u64 = 0;
assert!(matches!(pcre_lit_find_budgeted(&lit, near_hay.as_bytes(), 0, &mut w_near_full, 100_000), ScanStep::Miss));
assert!(w_near_full > 640);
// Single-byte and interior-probe folded literals return exact start offsets.
let one_raw: Vec<u8> = vec![b'z'; 1];
let one_lit: PcreLitSpec = pcre_lit_finish(one_raw, 1);
let mut w_one: u64 = 0;
assert!(pcre_scan_eq(pcre_lit_find_budgeted(&one_lit, b"xxZyy", 0, &mut w_one, 100), 2));
assert_eq!(w_one, 3);
let mut mid_raw: Vec<u8> = Vec::new();
mid_raw.push(b'e');
mid_raw.push(b'e');
mid_raw.push(b'q');
mid_raw.push(b'e');
let mid_lit: PcreLitSpec = pcre_lit_finish(mid_raw, 15);
assert!(mid_lit.any_fold && mid_lit.o1 > 0);
let mut w_mid: u64 = 0;
assert!(pcre_scan_eq(pcre_lit_find_budgeted(&mid_lit, b"xxxEeQe", 0, &mut w_mid, 100), 3));
assert!(pcre_scan_eq(pcre_lit_find_budgeted(&mid_lit, b"EeQexEeQe", 1, &mut w_mid, 100), 5));
assert!(matches!(pcre_lit_find_budgeted(&mid_lit, b"xxxeeQ", 0, &mut w_mid, 100), ScanStep::Miss));
assert!(matches!(pcre_lit_find_budgeted(&mid_lit, b"xxxeeQx", 0, &mut w_mid, 100), ScanStep::Miss));
// Start-scan `.Lit` probes charge scratch and stop on exhaustion.
let m_start: PcreMatcher = compile_pcre("aaaa(?:c|d)")?;
assert!(!m_start.is_linear && !m_start.plan.anchor.ok);
assert!(matches!(m_start.plan.start_scan, PcreStartScan::Lit { .. }));
let scan_miss: Str = pcre_repeat_str("x", 10_000);
let mut sc: PcreScratch = m_start.scratch();
assert!(matches!(m_start.find_at_scratch(scan_miss.as_bytes(), 0, &mut sc), None));
assert!(!sc.budget_exceeded() && sc.total_insns == 9_997);
sc.insn_ceiling = 100;
sc.total_insns = 0;
sc.budget_hit = false;
assert!(!pcre_search_with_budget(&m_start, scan_miss.as_bytes(), 0, &mut sc));
assert!(sc.budget_exceeded());
assert!(pcre_span_eq(m_start.find_at_scratch(b"xxaaaac", 0, &mut sc), 2, 7));
assert!(!sc.budget_exceeded());
let m_lin: PcreMatcher = compile_pcre_with("aaaa", PcreOptions { case_insensitive: true, need_captures: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true })?;
assert!(m_lin.is_linear);
assert!(matches!(m_lin.plan.start_scan, PcreStartScan::Lit { .. }));
assert!(pcre_span_eq(m_lin.try_find(b"xxAaAay")?, 2, 6));
assert!(matches!(m_lin.try_find(b"xxaaax")?, None));
Ok(())
});
}

#[test]
fn pcre_literal_break_scan_follows_octal_vs_backref_rule_for_nonzero_digits() {
rt::testing::check(|| {
assert!(pcre_literal_nl_at("\\12") == Some(0));
assert!(pcre_literal_cr_at("\\15") == Some(0));
assert!(matches!(pcre_literal_nl_at("\\123"), None));
assert!(pcre_literal_nl_at("\\128") == Some(0));
assert!(matches!(pcre_literal_nl_at("\\1"), None));
assert!(matches!(pcre_literal_nl_at("\\80"), None));
let g11: Str = pcre_repeat_str("(a)", 11);
let mut g11_nl: Str = g11.clone();
g11_nl.push_str("\\12");
assert!(pcre_literal_nl_at(&g11_nl) == Some(33));
let g12: Str = pcre_repeat_str("(a)", 12);
let mut g12_nl: Str = g12.clone();
g12_nl.push_str("\\12");
assert!(matches!(pcre_literal_nl_at(&g12_nl), None));
let g14: Str = pcre_repeat_str("(a)", 14);
let mut g14_cr: Str = g14.clone();
g14_cr.push_str("\\15");
assert!(pcre_literal_cr_at(&g14_cr) == Some(42));
let g15: Str = pcre_repeat_str("(a)", 15);
let mut g15_cr: Str = g15.clone();
g15_cr.push_str("\\15");
assert!(matches!(pcre_literal_cr_at(&g15_cr), None));
assert!(matches!(pcre_literal_nl_at("((((((((((((\\12))))))))))))"), None));
let mut nc12: Str = pcre_repeat_str("(?:a)", 12);
nc12.push_str("\\12");
assert!(pcre_literal_nl_at(&nc12) == Some(60));
let mut named12: Str = pcre_repeat_str("(a)", 10);
named12.push_str("(?<x>a)(?P<y>b)\\12");
assert!(matches!(pcre_literal_nl_at(&named12), None));
let mut noncap_extra: Str = pcre_repeat_str("(a)", 10);
noncap_extra.push_str("(?P<y>b)(?P=y)(?<=a)(?<!b)(?=c)(?!d)(?>e)(?#f)\\12");
assert!(matches!(pcre_literal_nl_at(&noncap_extra), Some(_)));
// Branch reset reuses slots across arms, so only 6 groups are active here.
assert!(pcre_literal_nl_at("(?|(a)(b)(c)(d)(e)(f)|(g)(h)(i)(j)(k)(l))\\12") == Some(41));
let mut g12_cls: Str = g12.clone();
g12_cls.push_str("[\\12]");
assert!(pcre_literal_nl_at(&g12_cls) == Some(37));
// Empty \Q\E and stray \E inside [...] keep the first-item slot, so ] stays literal.
assert!(pcre_literal_nl_at("[\\Q\\E]((((((((((((]\\12") == Some(19));
assert!(compile_pcre("[\\Q\\E]((((((((((((]\\12")?.is_match(b"]\n"));
assert!(pcre_literal_nl_at("[\\E]((((((((((((]\\12") == Some(17));
assert!(pcre_literal_nl_at("[^\\Q\\E]((((((((((((]\\12") == Some(20));
assert!(matches!(pcre_literal_nl_at("[^\\Q\\E]\\n]"), None));
assert!(matches!(pcre_literal_nl_at("[\\Q\\E-a]"), None));
assert!(pcre_literal_nl_at("[\\Q\\E-a]\\n") == Some(8));
assert!(matches!(pcre_literal_nl_at("[\\Q\\E]"), None));
assert!(matches!(pcre_literal_nl_at("[\\Q]\\E]((((((((((((]\\12"), None));
Ok(())
});
}

#[test]
fn pcre_ucp_punct_excludes_latin_1_and_higher_s_symbols_to_match_pcre2() {
rt::testing::check(|| {
let pm: PcreMatcher = compile_pcre("^[[:punct:]]$")?;
let npm: PcreMatcher = compile_pcre("^[[:^punct:]]$")?;
let latin1_s: [Str; 16] = [Str::lit("¢"), Str::lit("£"), Str::lit("¤"), Str::lit("¥"), Str::lit("¦"), Str::lit("¨"), Str::lit("©"), Str::lit("¬"), Str::lit("®"), Str::lit("¯"), Str::lit("°"), Str::lit("±"), Str::lit("´"), Str::lit("¸"), Str::lit("×"), Str::lit("÷")];
for ch in latin1_s.iter() {
assert!(!pm.is_match(ch.as_bytes()));
assert!(npm.is_match(ch.as_bytes()));
}
let asc: [Str; 12] = [Str::lit("$"), Str::lit("+"), Str::lit("<"), Str::lit("="), Str::lit(">"), Str::lit("^"), Str::lit("`"), Str::lit("|"), Str::lit("~"), Str::lit("!"), Str::lit("."), Str::lit("_")];
for ch in asc.iter() {
assert!(pm.is_match(ch.as_bytes()));
}
let uni_p: [Str; 6] = [Str::lit("—"), Str::lit("¡"), Str::lit("§"), Str::lit("«"), Str::lit("»"), Str::lit("¿")];
for ch in uni_p.iter() {
assert!(pm.is_match(ch.as_bytes()));
}
let excluded: [Str; 11] = [Str::lit("€"), Str::lit("∞"), Str::lit("™"), Str::lit("²"), Str::lit("¼"), Str::lit("ª"), Str::lit("é"), Str::lit("a"), Str::lit("0"), Str::lit("\u{00a0}"), Str::lit("\u{00ad}")];
for ch in excluded.iter() {
assert!(!pm.is_match(ch.as_bytes()));
assert!(npm.is_match(ch.as_bytes()));
}
let raw_p: PcreMatcher = compile_pcre("^(?-u)[[:punct:]]$")?;
assert!(raw_p.is_match(b"$") && raw_p.is_match(b"!"));
assert!(!raw_p.is_match(b"\xa2") && !raw_p.is_match("¢".as_bytes()));
Ok(())
});
}

#[test]
fn pcrematcher_captures_at_scratch_and_try_variants_report_budget_exhaustion() {
rt::testing::check(|| {
let bt: PcreMatcher = compile_pcre("^(a+)(?:(?=\\1)a)+z")?;
let bt_hay: Str = pcre_repeat_str("a", 4000);
assert!(matches!(bt.captures_at(bt_hay.as_bytes(), 0), None));
assert!(matches!(bt.try_captures_at(bt_hay.as_bytes(), 0), Err(MatchLimitExceeded {  })));
let mut sc: PcreScratch = bt.scratch();
assert!(matches!(bt.captures_at_scratch(bt_hay.as_bytes(), 0, &mut sc), None) && sc.budget_exceeded());
assert!(matches!(bt.try_captures_at_scratch(bt_hay.as_bytes(), 0, &mut sc), Err(MatchLimitExceeded {  })));
assert!(matches!(bt.captures_at_scratch(b"a", 9, &mut sc), None) && !sc.budget_exceeded());
let lin_ob: PcreMatcher = compile_pcre("\\w+!$")?;
assert!(lin_ob.is_linear);
let mut lin_hay: Str = pcre_repeat_str("a", 200_000);
lin_hay.push_str("!x");
assert!(matches!(lin_ob.try_captures_at(lin_hay.as_bytes(), 0), Err(MatchLimitExceeded {  })));
assert!(matches!(lin_ob.captures_at_scratch(lin_hay.as_bytes(), 0, &mut sc), None) && sc.budget_exceeded());
assert!(matches!(lin_ob.try_captures_at_scratch(lin_hay.as_bytes(), 0, &mut sc), Err(MatchLimitExceeded {  })));
let lin_nc: PcreMatcher = compile_pcre_with("(foo)", PcreOptions { need_captures: false, case_insensitive: false, multi_line: false, dot_all: false, crlf: false, script_extensions: true })?;
assert!(lin_nc.is_linear);
let mut sc2: PcreScratch = lin_nc.scratch();
let Some(c0) = lin_nc.try_captures_at_scratch(b"xxfooyy", 0, &mut sc2)? else { panic!("pattern assertion failed") };
assert!(c0.len() == 2 && pcre_span_eq(c0[0], 2, 5) && matches!(c0[1], None));
let cap_m: PcreMatcher = compile_pcre("([a-z]+)=([0-9]+)")?;
let Some(c1) = cap_m.try_captures_at_scratch(b"k=12 m=34", 0, &mut sc2)? else { panic!("pattern assertion failed") };
assert!(c1.len() == 3 && pcre_span_eq(c1[0], 0, 4) && pcre_span_eq(c1[1], 0, 1) && pcre_span_eq(c1[2], 2, 4));
let Some(c2) = cap_m.captures_at_scratch(b"k=12 m=34", 4, &mut sc2) else { panic!("pattern assertion failed") };
assert!(c2.len() == 3 && pcre_span_eq(c2[0], 5, 9) && pcre_span_eq(c2[1], 5, 6) && pcre_span_eq(c2[2], 7, 9) && !sc2.budget_exceeded());
assert!(matches!(cap_m.try_captures_at_scratch(b"none", 0, &mut sc2)?, None));
Ok(())
});
}

#[test]
fn pcre_crlf_end_of_text_anchors_do_not_split_a_trailing_crlf_pair() {
rt::testing::check(|| {
let d_crlf: PcreMatcher = compile_pcre_with("\\r$", PcreOptions { crlf: true, case_insensitive: false, multi_line: false, dot_all: false, need_captures: true, script_extensions: true })?;
let z_crlf: PcreMatcher = compile_pcre_with("\\r\\Z", PcreOptions { crlf: true, case_insensitive: false, multi_line: false, dot_all: false, need_captures: true, script_extensions: true })?;
assert!(!d_crlf.is_match(b"foo\r\n") && !z_crlf.is_match(b"foo\r\n"));
assert!(!d_crlf.is_match(b"\r\n") && !z_crlf.is_match(b"\r\n"));
assert!(pcre_span_eq(d_crlf.find(b"foo\r\r\n"), 3, 4));
assert!(pcre_span_eq(z_crlf.find(b"foo\r\r\n"), 3, 4));
assert!(pcre_span_eq(compile_pcre_with("foo$", PcreOptions { crlf: true, case_insensitive: false, multi_line: false, dot_all: false, need_captures: true, script_extensions: true })?.find(b"foo\r\n"), 0, 3));
assert!(pcre_span_eq(compile_pcre_with("foo$", PcreOptions { crlf: true, case_insensitive: false, multi_line: false, dot_all: false, need_captures: true, script_extensions: true })?.find(b"foo\r"), 0, 3));
assert!(pcre_span_eq(compile_pcre_with("foo$", PcreOptions { crlf: true, case_insensitive: false, multi_line: false, dot_all: false, need_captures: true, script_extensions: true })?.find(b"foo\n"), 0, 3));
assert!(pcre_span_eq(compile_pcre_with("^$", PcreOptions { crlf: true, case_insensitive: false, multi_line: false, dot_all: false, need_captures: true, script_extensions: true })?.find(b"\n"), 0, 0));
assert!(pcre_span_eq(compile_pcre_with("\\r\\n$", PcreOptions { crlf: true, case_insensitive: false, multi_line: false, dot_all: false, need_captures: true, script_extensions: true })?.find(b"foo\r\n"), 3, 5));
assert!(pcre_span_eq(compile_pcre("\\r$")?.find(b"foo\r\n"), 3, 4));
assert!(pcre_span_eq(compile_pcre("\\r\\Z")?.find(b"foo\r\n"), 3, 4));
Ok(())
});
}

#[test]
fn pcrematcher_unicode_follows_leading_flags_rather_than_end_of_parse_flags() {
rt::testing::check(|| {
let cases: [(Str, bool); 24] = [(Str::lit("a(?-u)"), true), (Str::lit("(?-u)a(?u)"), false), (Str::lit("(?-u)(?u)a"), true), (Str::lit("(?u)(?-u)a"), false), (Str::lit("(?i)(?-u)a"), false), (Str::lit("(?-u:a)"), true), (Str::lit("(?-u:)"), true), (Str::lit("(?-u:)(?-u)a"), true), (Str::lit("(?#c)(?-u)a"), false), (Str::lit("(?#c\\)d)(?-u)a"), false), (Str::lit("\\Q\\E(?-u)a"), false), (Str::lit("\\E(?-u)a"), false), (Str::lit("\\Q\\Q\\E(?-u)a"), true), (Str::lit("(?x) # c\n (?-u)a"), false), (Str::lit("(?x) (?#c) \\Q\\E (?-u)a"), false), (Str::lit("(?x)\u{00a0}(?-u)a"), true), (Str::lit("(?x)(?-x) (?-u)a"), true), (Str::lit("(?-u)a|b"), false), (Str::lit("a|(?-u)b"), true), (Str::lit("|(?-u)"), true), (Str::lit("()"), true), (Str::lit("(?-u)"), false), (Str::lit("(?-u:\\xff)"), false), (Str::lit("(?-u:\\X)"), false)];
for (pat, want_u) in cases.iter() {
let m: PcreMatcher = compile_pcre(pat)?;
assert!(m.unicode == *want_u);
}
let opts = PcreOptions { case_insensitive: true, multi_line: true, dot_all: true, crlf: true, need_captures: true, script_extensions: true };
assert!(compile_pcre_with("a(?-u)", opts)?.unicode);
assert!(!compile_pcre_with("(?-u)a(?u)", opts)?.unicode);
assert!(!compile_pcre_with("(?x) # c\n (?-u)a", opts)?.unicode);
let lead_wb: PcreMatcher = compile_pcre("(?-u)\\B(?u)")?;
assert!(!lead_wb.unicode);
assert!(pcre_span_eq(lead_wb.find("x\u{00df}y".as_bytes()), 2, 2));
assert!(pcre_span_eq(compile_pcre("(?#c)\\Q\\E(?-u)\\B(?u)")?.find("x\u{00df}y".as_bytes()), 2, 2));
let trail_a: PcreMatcher = compile_pcre("a(?-u)")?;
assert!(trail_a.unicode);
assert!(pcre_span_eq(trail_a.find("\u{00e9}a".as_bytes()), 2, 3));
// Non-leading `a|(?-u)\B` stays consistent with scoped `(?-u:\B)`.
let alt_wb: PcreMatcher = compile_pcre("a|(?-u)\\B")?;
let scoped_wb: PcreMatcher = compile_pcre("(?-u:\\B)")?;
assert!(alt_wb.unicode);
assert!(scoped_wb.unicode);
assert!(matches!(alt_wb.find("x\u{00df}y".as_bytes()), None));
assert!(matches!(scoped_wb.find("x\u{00df}y".as_bytes()), None));
assert!(pcre_span_eq(alt_wb.find_at("x\u{00df}y".as_bytes(), 2), 2, 2));
assert!(pcre_span_eq(scoped_wb.find_at("x\u{00df}y".as_bytes(), 2), 2, 2));
Ok(())
});
}
