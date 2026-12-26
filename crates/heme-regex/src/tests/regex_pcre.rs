//! Unit tests for the pure-Blood bounded-backtracking `-P` regex engine (`regex_pcre.blood`).
use super::*;
use crate::*;

pub(crate) fn pcre_refused(pat: &str) -> bool {
    match (|| {
        let _ = compile_pcre(pat)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    }
}

pub(crate) fn pcre_span_eq(got: Option<Span>, lo: usize, hi: usize) -> bool {
    match got {
        Some(sp) => sp.lo == lo && sp.hi == hi,
        None => false,
    }
}

pub(crate) fn pcre_repeat_str(ch: &str, count: usize) -> String {
    let mut s = String::new();
    for _i in 0..count {
        s.push_str(ch);
    }
    s
}

#[test]
fn pcre_needs_pcre_detects_lookarounds_and_backrefs_without_false_positives() {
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
}

#[test]
fn pcre_positive_lookahead_basic_and_chained_assertions() {
    let m = compile_pcre("foo(?=bar)").unwrap();
    assert!(pcre_span_eq(m.find("foobar".as_bytes()), 0, 3));
    assert!(pcre_span_eq(m.find("xxfoobaz foobar".as_bytes()), 9, 12));
    assert!(!m.is_match("foobaz".as_bytes()));
    // Password-style chained lookaheads.
    let pw = compile_pcre("^(?=.*[a-z])(?=.*[A-Z])(?=.*\\d).{8,}$").unwrap();
    assert!(pw.is_match("Abcdef12".as_bytes()));
    assert!(!pw.is_match("abcdef12".as_bytes()));
    assert!(!pw.is_match("ABCDEF12".as_bytes()));
    assert!(!pw.is_match("Abcdefgh".as_bytes()));
    assert!(!pw.is_match("Ab1".as_bytes()));
}

#[test]
fn pcre_negative_lookahead_excludes_multi_character_suffixes_without_leaking_captures() {
    let m = compile_pcre("foo(?!bar)").unwrap();
    assert!(pcre_span_eq(m.find("foobaz".as_bytes()), 0, 3));
    assert!(pcre_span_eq(m.find("foobar foobaz".as_bytes()), 7, 10));
    assert!(pcre_span_eq(m.find("foo".as_bytes()), 0, 3));
    assert!(!m.is_match("foobar".as_bytes()));
    // Capture inside a failing negative lookahead must remain unset.
    let c = compile_pcre("(?!(ab)c)(a.)").unwrap();
    match c.captures_at("abd".as_bytes(), 0) {
        Some(groups) => {
            assert_eq!(groups.len(), 3);
            assert!(pcre_span_eq(groups[0], 0, 2));
            assert!(groups[1].is_none());
            assert!(pcre_span_eq(groups[2], 0, 2));
        }
        None => {
            unreachable!();
        }
    }
}

#[test]
fn pcre_positive_lookbehind_fixed_width_including_find_at_context() {
    let m = compile_pcre("(?<=foo)bar").unwrap();
    assert!(pcre_span_eq(m.find("foobar".as_bytes()), 3, 6));
    assert!(pcre_span_eq(m.find("bar foobar".as_bytes()), 7, 10));
    assert!(!m.is_match("bar".as_bytes()));
    assert!(!m.is_match("fobar".as_bytes()));
    // find_at starts at byte 3 while lookbehind still inspects bytes 0..3.
    assert!(pcre_span_eq(m.find_at("foobar".as_bytes(), 3), 3, 6));
    assert!(m.find_at("foobar".as_bytes(), 4).is_none());
    let digits = compile_pcre("(?<=\\d\\d)[a-z]+").unwrap();
    assert!(pcre_span_eq(digits.find("x9a 42hello".as_bytes()), 6, 11));
}

#[test]
fn pcre_negative_lookbehind_fixed_width_including_start_of_text() {
    let m = compile_pcre("(?<!foo)bar").unwrap();
    assert!(pcre_span_eq(m.find("bar".as_bytes()), 0, 3));
    assert!(pcre_span_eq(m.find("foobar bazbar".as_bytes()), 10, 13));
    assert!(!m.is_match("foobar".as_bytes()));
    let not_esc = compile_pcre("(?<!\\\\)\"").unwrap();
    assert!(pcre_span_eq(not_esc.find("\\\"hello\"".as_bytes()), 7, 8));
    assert!(pcre_span_eq(not_esc.find("\"hi\"".as_bytes()), 0, 1));
}

#[test]
fn pcre_positive_lookbehind_bounded_variable_width() {
    let alt_lb = compile_pcre("(?<=foo|barbaz)X").unwrap();
    assert!(pcre_span_eq(alt_lb.find("fooX".as_bytes()), 3, 4));
    assert!(pcre_span_eq(alt_lb.find("barbazX".as_bytes()), 6, 7));
    assert!(!alt_lb.is_match("barX".as_bytes()));
    assert!(!alt_lb.is_match("X".as_bytes()));
    let opt_lb = compile_pcre("(?<=ab?c)Z").unwrap();
    assert!(pcre_span_eq(opt_lb.find("acZ".as_bytes()), 2, 3));
    assert!(pcre_span_eq(opt_lb.find("abcZ".as_bytes()), 3, 4));
    assert!(!opt_lb.is_match("abbcZ".as_bytes()));
    let opt_empty_lb = compile_pcre("(?<=foo|)bar").unwrap();
    assert!(pcre_span_eq(opt_empty_lb.find("bar".as_bytes()), 0, 3));
    assert!(pcre_span_eq(opt_empty_lb.find("foobar".as_bytes()), 3, 6));
    let rep_lb = compile_pcre("(?<=a{1,4})b").unwrap();
    assert!(pcre_span_eq(rep_lb.find("ab".as_bytes()), 1, 2));
    assert!(pcre_span_eq(rep_lb.find("aaaab".as_bytes()), 4, 5));
    assert!(!rep_lb.is_match("b".as_bytes()));
    // Capture inside bounded variable-width lookbehind takes longest available prefix.
    let cap_lb = compile_pcre("(?<=(\\d{1,3}))x").unwrap();
    match cap_lb.captures_at("123x".as_bytes(), 0) {
        Some(groups) => {
            assert!(pcre_span_eq(groups[0], 3, 4));
            assert!(pcre_span_eq(groups[1], 0, 3));
        }
        None => {
            unreachable!();
        }
    }
}

#[test]
fn pcre_negative_lookbehind_bounded_variable_width() {
    let m = compile_pcre("(?<!foo|barbaz)qux").unwrap();
    assert!(!m.is_match("fooqux".as_bytes()));
    assert!(!m.is_match("barbazqux".as_bytes()));
    assert!(pcre_span_eq(m.find("barqux".as_bytes()), 3, 6));
    assert!(pcre_span_eq(m.find("qux".as_bytes()), 0, 3));
    let m2 = compile_pcre("(?<!a{1,3})b").unwrap();
    assert!(pcre_span_eq(m2.find("b".as_bytes()), 0, 1));
    assert!(pcre_span_eq(m2.find("xb".as_bytes()), 1, 2));
    assert!(!m2.is_match("ab".as_bytes()));
    assert!(!m2.is_match("aaab".as_bytes()));
}

#[test]
fn pcre_unbounded_lookbehind_is_refused_cleanly() {
    assert!(pcre_refused("(?<=a+)b"));
    assert!(pcre_refused("(?<!a*)b"));
    assert!(pcre_refused("(?<=a{1,})b"));
    assert!(pcre_refused("(?<=a{0,300})b"));
    assert!(pcre_refused("(\\w+)(?<=\\1)"));
}

#[test]
fn pcre_backreference_1_matches_repeated_words_and_delimited_strings() {
    let dup = compile_pcre("\\b(\\w+)\\s+\\1\\b").unwrap();
    assert!(pcre_span_eq(
        dup.find("the quick brown brown fox".as_bytes()),
        10,
        21
    ));
    assert!(!dup.is_match("the quick brown fox".as_bytes()));
    let tag = compile_pcre("<(\\w+)>.*?</\\1>").unwrap();
    assert!(pcre_span_eq(
        tag.find("<b>one</b><i>two</i>".as_bytes()),
        0,
        10
    ));
    assert!(!tag.is_match("<b>mismatch</i>".as_bytes()));
    let quoted = compile_pcre("(['\"]).*?\\1").unwrap();
    assert!(pcre_span_eq(
        quoted.find("say 'it\"s ok' now".as_bytes()),
        4,
        13
    ));
    assert!(pcre_span_eq(
        quoted.find("say \"it's ok\" now".as_bytes()),
        4,
        13
    ));
}

#[test]
fn pcre_multiple_backreferences_1_and_2_with_palindrome_and_reorder() {
    let m = compile_pcre("(\\w+)-(\\d+)-\\2-\\1").unwrap();
    assert!(pcre_span_eq(m.find("foo-42-42-foo".as_bytes()), 0, 13));
    assert!(!m.is_match("foo-42-43-foo".as_bytes()));
    assert!(!m.is_match("foo-42-42-bar".as_bytes()));
    let pal = compile_pcre("(.)(.)\\2\\1").unwrap();
    assert!(pcre_span_eq(pal.find("xyzabba123".as_bytes()), 3, 7));
    assert!(!pal.is_match("abcd".as_bytes()));
}

#[test]
fn pcre_named_captures_and_k_name_backreferences() {
    let m1 = compile_pcre("(?<tag>[a-z]+)=\\k<tag>").unwrap();
    assert!(pcre_span_eq(m1.find("x foo=foo y".as_bytes()), 2, 9));
    assert!(!m1.is_match("foo=bar".as_bytes()));
    let m2 = compile_pcre("(?P<a>\\d+):(?P<b>[a-z]+):\\k<b>:\\k<a>").unwrap();
    assert!(pcre_span_eq(m2.find("12:ab:ab:12".as_bytes()), 0, 11));
    assert!(!m2.is_match("12:ab:cd:12".as_bytes()));
}

#[test]
fn pcre_case_insensitive_backreferences_via_pcreoptions_and_inline_flags() {
    let m = compile_pcre_with(
        "\\b(\\w+)\\s+\\1\\b",
        PcreOptions {
            case_insensitive: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(m.find("Hello hElLo".as_bytes()), 0, 11));
    assert!(!m.is_match("Hello world".as_bytes()));
    let inline_on = compile_pcre("(?i)(\\w+)-\\1").unwrap();
    assert!(inline_on.is_match("AbC-aBc".as_bytes()));
    // Backref flag follows the flag state where `\1` appears, not where `(...)` was defined.
    let scoped_off = compile_pcre("(?i)(foo)-(?-i:\\1)").unwrap();
    assert!(scoped_off.is_match("FOO-FOO".as_bytes()));
    assert!(!scoped_off.is_match("FOO-foo".as_bytes()));
    let ascii_only = compile_pcre("(?i-u)(abc)-\\1").unwrap();
    assert!(ascii_only.is_match("AbC-aBc".as_bytes()));
}

#[test]
fn pcre_unicode_case_insensitive_backreferences_including_cross_width_folds() {
    let m = compile_pcre_with(
        "(\\w+)=\\1",
        PcreOptions {
            case_insensitive: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    // Latin accented é (U+00E9) vs É (U+00C9).
    assert!(m.is_match("café=CAFÉ".as_bytes()));
    assert!(!m.is_match("café=cafe".as_bytes()));
    // Kelvin sign U+212A (3 UTF-8 bytes) folds to ASCII 'k' (1 UTF-8 byte).
    assert!(m.is_match("k=K".as_bytes()));
    assert!(m.is_match("K=K".as_bytes()));
    // Long s U+017F (2 UTF-8 bytes) folds to ASCII 's'/'S'.
    assert!(m.is_match("S=ſ".as_bytes()));
    assert!(m.is_match("ſ=s".as_bytes()));
}

#[test]
fn pcre_unmatched_optional_capture_backreference_vs_empty_capture() {
    let opt_group = compile_pcre("^(a)?\\1$").unwrap();
    assert!(opt_group.is_match("aa".as_bytes()));
    assert!(!opt_group.is_match("".as_bytes()));
    assert!(!opt_group.is_match("a".as_bytes()));
    let empty_cap = compile_pcre("^(a?)\\1$").unwrap();
    assert!(empty_cap.is_match("".as_bytes()));
    assert!(empty_cap.is_match("aa".as_bytes()));
    assert!(!empty_cap.is_match("a".as_bytes()));
}

#[test]
fn pcre_invalid_backreferences_are_refused_cleanly() {
    assert!(pcre_refused("\\1"));
    assert!(pcre_refused("(a)\\2"));
    assert!(pcre_refused("(?<a>x)\\k<b>"));
    assert!(pcre_refused("\\k<>"));
}

#[test]
fn pcre_backreferences_combined_with_lookahead_and_bounded_lookbehind() {
    // Capture inside positive lookahead used later via `\1`.
    let la = compile_pcre("(?=(\\w+))\\w+\\s+\\1").unwrap();
    assert!(pcre_span_eq(la.find("cat cat".as_bytes()), 0, 7));
    assert!(!la.is_match("cat dog".as_bytes()));
    // Bounded-width group referenced inside lookbehind.
    let lb = compile_pcre("([a-z]{2})(?<=\\1)!").unwrap();
    assert!(pcre_span_eq(lb.find("ab!".as_bytes()), 0, 3));
}

#[test]
fn pcre_greedy_vs_lazy_vs_possessive_quantifiers() {
    let greedy = compile_pcre("a.*b").unwrap();
    assert!(pcre_span_eq(greedy.find("axbxb".as_bytes()), 0, 5));
    let lazy = compile_pcre("a.*?b").unwrap();
    assert!(pcre_span_eq(lazy.find("axbxb".as_bytes()), 0, 3));
    let lazy_plus = compile_pcre("a+?b").unwrap();
    assert!(pcre_span_eq(lazy_plus.find("aaab".as_bytes()), 0, 4));
    let lazy_opt = compile_pcre("ab??").unwrap();
    assert!(pcre_span_eq(lazy_opt.find("ab".as_bytes()), 0, 1));
    let lazy_rng = compile_pcre("a{1,4}?").unwrap();
    assert!(pcre_span_eq(lazy_rng.find("aaaa".as_bytes()), 0, 1));
    let greedy_rng = compile_pcre("a{1,4}").unwrap();
    assert!(pcre_span_eq(greedy_rng.find("aaaa".as_bytes()), 0, 4));
    let swap = compile_pcre("(?U)a.*b").unwrap();
    assert!(pcre_span_eq(swap.find("axbxb".as_bytes()), 0, 3));
    // Possessive quantifiers commit and refuse to give back characters.
    let poss = compile_pcre("a++a").unwrap();
    assert!(!poss.is_match("aaa".as_bytes()));
    let poss_group = compile_pcre("(?:ab)++ab").unwrap();
    assert!(!poss_group.is_match("abab".as_bytes()));
    let poss_ok = compile_pcre("a++b").unwrap();
    assert!(pcre_span_eq(poss_ok.find("aaab".as_bytes()), 0, 4));
}

#[test]
fn pcre_multiline_and_versus_a_z_z_anchors() {
    let ml = compile_pcre_with(
        "^bar$",
        PcreOptions {
            multi_line: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(ml.find("foo\nbar\nbaz".as_bytes()), 4, 7));
    assert!(!ml.is_match("foo\nxbar\nbaz".as_bytes()));
    let single = compile_pcre("^bar$").unwrap();
    assert!(!single.is_match("foo\nbar\nbaz".as_bytes()));
    assert!(single.is_match("bar".as_bytes()));
    let inline_ml = compile_pcre("(?m)^\\w+(?=$)").unwrap();
    assert!(pcre_span_eq(
        inline_ml.find("\nhello\nworld".as_bytes()),
        1,
        6
    ));
    // `\A` and `\z` stay pinned to whole-buffer bounds even in multiline mode.
    let az = compile_pcre_with(
        "\\Abar\\z",
        PcreOptions {
            multi_line: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(!az.is_match("foo\nbar\nbaz".as_bytes()));
    assert!(az.is_match("bar".as_bytes()));
    let opt_nl = compile_pcre("bar\\Z").unwrap();
    assert!(opt_nl.is_match("bar".as_bytes()));
    assert!(opt_nl.is_match("bar\n".as_bytes()));
    assert!(!opt_nl.is_match("bar\n\n".as_bytes()));
}

#[test]
fn pcre_dot_all_flag_via_pcreoptions_and_inline_s() {
    let no_s = compile_pcre("a.b").unwrap();
    assert!(!no_s.is_match("a\nb".as_bytes()));
    let opt_s = compile_pcre_with(
        "a.b",
        PcreOptions {
            dot_all: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(opt_s.find("a\nb".as_bytes()), 0, 3));
    let inline_s = compile_pcre("(?s)a.*?b").unwrap();
    assert!(pcre_span_eq(inline_s.find("a\n\nb\nb".as_bytes()), 0, 4));
}

#[test]
fn pcre_word_boundaries_b_and_b_including_inside_lookarounds() {
    let wb = compile_pcre("\\bcat\\b").unwrap();
    assert!(pcre_span_eq(wb.find("concatenate cat!".as_bytes()), 12, 15));
    assert!(!wb.is_match("concatenate".as_bytes()));
    let nwb = compile_pcre("\\Bcat\\B").unwrap();
    assert!(pcre_span_eq(nwb.find("cat scatter".as_bytes()), 5, 8));
    assert!(!nwb.is_match("cat".as_bytes()));
    let lb_wb = compile_pcre("(?<=\\bfoo)bar").unwrap();
    assert!(pcre_span_eq(
        lb_wb.find("xfoobar foobar".as_bytes()),
        11,
        14
    ));
}

#[test]
fn pcre_character_classes_posix_unicode_properties_and_literal_pcre2_operators() {
    // PCRE2 treats && and ~~ inside [...] as literal characters, not Rust set operators.
    let amp = compile_pcre("[a&&b]+(?=!)").unwrap();
    assert!(pcre_span_eq(amp.find("xyz a&b!".as_bytes()), 4, 7));
    assert!(pcre_refused("[a--b]"));
    let posix = compile_pcre("(?<=[[:alpha:]])[[:digit:]]+").unwrap();
    assert!(pcre_span_eq(posix.find("123 a456".as_bytes()), 5, 8));
    let ucd = compile_pcre("(?<=\\p{Lu})\\p{Ll}+").unwrap();
    assert!(pcre_span_eq(ucd.find("abc Hello".as_bytes()), 5, 9));
}

#[test]
fn pcre_utf_8_multi_byte_scalars_across_lookahead_lookbehind_backrefs_and_find_at() {
    // 2-byte é, 3-byte 中, 4-byte 😀.
    let m = compile_pcre("(?<=é)(.)(?=😀)").unwrap();
    let hay = "é中😀".to_string();
    // é = bytes 0..2, 中 = bytes 2..5, 😀 = bytes 5..9.
    assert!(pcre_span_eq(m.find(hay.as_bytes()), 2, 5));
    // Variable-width lookbehind over multi-byte scalars.
    let vlb = compile_pcre("(?<=é|é中)😀").unwrap();
    assert!(pcre_span_eq(vlb.find(hay.as_bytes()), 5, 9));
    // Multi-byte backreference.
    let br = compile_pcre("(😀|中)-\\1").unwrap();
    assert!(pcre_span_eq(br.find("😀-😀".as_bytes()), 0, 9));
    assert!(!br.is_match("😀-中".as_bytes()));
    // find_at starting in the middle of a multi-byte scalar aligns forward cleanly.
    let dot = compile_pcre(".").unwrap();
    assert!(pcre_span_eq(dot.find_at(hay.as_bytes(), 1), 2, 5));
}

#[test]
fn pcre_invalid_utf_8_bytes_in_raw_byte_haystack_are_skipped_safely() {
    let m = compile_pcre("(?<=ok)123").unwrap();
    let mut raw: Vec<u8> = Vec::new();
    raw.push(0xff);
    raw.push(0x80);
    raw.push(b'o');
    raw.push(b'k');
    raw.push(b'1');
    raw.push(b'2');
    raw.push(b'3');
    raw.push(0xc0);
    assert!(pcre_span_eq(m.find(&raw[..]), 4, 7));
    // Lookbehind across an ill-formed UTF-8 byte must not match.
    let m2 = compile_pcre("(?<=.)x").unwrap();
    let mut bad: Vec<u8> = Vec::new();
    bad.push(0xff);
    bad.push(b'x');
    assert!(!m2.is_match(&bad[..]));
}

#[test]
fn pcre_nested_lookarounds_across_all_four_directions() {
    // Lookbehind inside lookbehind.
    let lb_lb = compile_pcre("(?<=(?<=a)b)c").unwrap();
    assert!(pcre_span_eq(lb_lb.find("xbc abc".as_bytes()), 6, 7));
    assert!(!lb_lb.is_match("xbc".as_bytes()));
    // Lookahead inside lookbehind.
    let la_lb = compile_pcre("(?<=a(?=b))b").unwrap();
    assert!(pcre_span_eq(la_lb.find("ab".as_bytes()), 1, 2));
    assert!(!la_lb.is_match("ac".as_bytes()));
    // Lookbehind inside lookahead.
    let lb_la = compile_pcre("(?=(?<=f)oo)oo").unwrap();
    assert!(pcre_span_eq(lb_la.find("boo foo".as_bytes()), 5, 7));
    assert!(!lb_la.is_match("boo".as_bytes()));
    // Lookahead inside lookahead.
    let la_la = compile_pcre("(?=.{3}(?=d))abc").unwrap();
    assert!(pcre_span_eq(la_la.find("abcd".as_bytes()), 0, 3));
    assert!(!la_la.is_match("abce".as_bytes()));
}

#[test]
fn pcre_empty_matches_and_zero_width_repetition_loops_terminate_cleanly() {
    let empty = compile_pcre("").unwrap();
    assert!(pcre_span_eq(empty.find("".as_bytes()), 0, 0));
    assert!(pcre_span_eq(empty.find("abc".as_bytes()), 0, 0));
    // Zero-width lookahead and lookbehind matches, including at EOF.
    let zla = compile_pcre("(?=foo)").unwrap();
    assert!(pcre_span_eq(zla.find("xxfoo".as_bytes()), 2, 2));
    let zlb = compile_pcre("(?<=foo)").unwrap();
    assert!(pcre_span_eq(zlb.find("foo".as_bytes()), 3, 3));
    // Nullable repeat bodies must break empty-match loops without hanging.
    let r1 = compile_pcre("(a*)*b").unwrap();
    assert!(pcre_span_eq(r1.find("aab".as_bytes()), 0, 3));
    assert!(!r1.is_match("aaaa".as_bytes()));
    let r2 = compile_pcre("(a*)+").unwrap();
    assert!(pcre_span_eq(r2.find("b".as_bytes()), 0, 0));
    assert!(pcre_span_eq(r2.find("aa".as_bytes()), 0, 2));
    // The empty first alternative wins: one zero-width iteration then exit (PCRE2/Rust), so
    // the match is empty rather than backtracking into `a`.
    let r3 = compile_pcre("(|a)*").unwrap();
    assert!(pcre_span_eq(r3.find("ab".as_bytes()), 0, 0));
    let r4 = compile_pcre("(?=a)*b").unwrap();
    assert!(pcre_span_eq(r4.find("b".as_bytes()), 0, 1));
}

#[test]
fn pcre_captures_at_restores_failed_branches_and_supports_stepping() {
    let m = compile_pcre("((a)c)?(a)(b)").unwrap();
    match m.captures_at("zzab".as_bytes(), 0) {
        Some(groups) => {
            assert_eq!(groups.len(), 5);
            assert!(pcre_span_eq(groups[0], 2, 4));
            assert!(groups[1].is_none());
            assert!(groups[2].is_none());
            assert!(pcre_span_eq(groups[3], 2, 3));
            assert!(pcre_span_eq(groups[4], 3, 4));
        }
        None => {
            unreachable!();
        }
    }
    let m2 = compile_pcre("(\\w+)=(\\d+)").unwrap();
    let hay = "a=1 b=22".to_string();
    match m2.captures_at(hay.as_bytes(), 0) {
        Some(g1) => {
            assert!(pcre_span_eq(g1[0], 0, 3));
            assert!(pcre_span_eq(g1[1], 0, 1));
            assert!(pcre_span_eq(g1[2], 2, 3));
        }
        None => {
            unreachable!();
        }
    }
    match m2.captures_at(hay.as_bytes(), 3) {
        Some(g2) => {
            assert!(pcre_span_eq(g2[0], 4, 8));
            assert!(pcre_span_eq(g2[1], 4, 5));
            assert!(pcre_span_eq(g2[2], 6, 8));
        }
        None => {
            unreachable!();
        }
    }
    assert!(m2.captures_at(hay.as_bytes(), hay.len() + 1).is_none());
}

#[test]
fn pcre_inline_flags_scoping_free_spacing_and_comments() {
    let scoped = compile_pcre("(?i:foo)bar").unwrap();
    assert!(scoped.is_match("FOObar".as_bytes()));
    assert!(!scoped.is_match("FOOBAR".as_bytes()));
    let ext = compile_pcre("(?x) (?<= fn \\s ) # prefix\n \\w+ (?= \\( )").unwrap();
    assert!(pcre_span_eq(ext.find("fn hello(x)".as_bytes()), 3, 8));
    let comment = compile_pcre("foo(?#ignore this)bar").unwrap();
    assert!(pcre_span_eq(comment.find("foobar".as_bytes()), 0, 6));
}

#[test]
fn pcre_real_world_rg_p_patterns() {
    // Method call name between `.` and `(`.
    let method = compile_pcre("(?<=\\.)[a-z_]+(?=\\()").unwrap();
    assert!(pcre_span_eq(
        method.find("vec.push_back(x)".as_bytes()),
        4,
        13
    ));
    // Self-assignment detector `x = x`.
    let self_assign = compile_pcre("\\b([a-zA-Z_]\\w*)\\s*=\\s*\\1\\b").unwrap();
    assert!(pcre_span_eq(
        self_assign.find("let a = b; count = count;".as_bytes()),
        11,
        24
    ));
    assert!(!self_assign.is_match("let a = b;".as_bytes()));
    // Function name not prefixed with `test_`.
    let non_test = compile_pcre("(?<=fn )(?!test_)[a-z_]+").unwrap();
    assert!(pcre_span_eq(
        non_test.find("fn test_foo() fn real_bar()".as_bytes()),
        17,
        25
    ));
}

#[test]
fn pcre_maximum_ast_nesting_depth_of_250_is_enforced() {
    let mut deep250 = String::new();
    for _i in 0..250 {
        deep250.push_str("(");
    }
    deep250.push_str("a");
    for _i in 0..250 {
        deep250.push_str(")");
    }
    assert!(pcre_refused(&deep250));
    // 249 nested non-capturing groups stays under PCRE2's 250 limit and matches.
    let mut ok249 = String::new();
    for _i in 0..249 {
        ok249.push_str("(?:");
    }
    ok249.push_str("a");
    for _i in 0..249 {
        ok249.push_str(")");
    }
    let m = compile_pcre(&ok249).unwrap();
    assert!(pcre_span_eq(m.find("xa".as_bytes()), 1, 2));
}

#[test]
fn pcre_malformed_syntax_is_refused_cleanly() {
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
}

#[test]
fn pcre_redos_catastrophic_backtracking_hits_step_budget_cleanly_without_hanging() {
    let evil = pcre_repeat_str("a", 35);
    let mut evil_c = evil.clone();
    evil_c.push_str("!");
    let m1 = compile_pcre("(a+)+b").unwrap();
    assert!(!m1.is_match(evil_c.as_bytes()));
    let m2 = compile_pcre("(a|aa)+b").unwrap();
    assert!(!m2.is_match(evil_c.as_bytes()));
    let m3 = compile_pcre("(?=(a+)+b)a").unwrap();
    assert!(!m3.is_match(evil_c.as_bytes()));
    // Critical safety: budget exhaustion inside negative lookahead must NOT yield a false positive!
    let m4 = compile_pcre("(?!(a+)+b)a").unwrap();
    assert!(!m4.is_match(evil_c.as_bytes()));
}

#[test]
fn pcre_lead_byte_skip_preserves_semantics_with_lookarounds_and_backrefs() {
    let m1 = compile_pcre("foo(?=bar)").unwrap();
    assert!(pcre_span_eq(
        m1.find("zzzzzz foobaz zzz foobar".as_bytes()),
        18,
        21
    ));
    let m2 = compile_pcre("tag=(\\w+):\\1").unwrap();
    assert!(pcre_span_eq(
        m2.find("xx tag=a:b yy tag=ok:ok".as_bytes()),
        14,
        23
    ));
    // Anchored pattern with leading literal must never match after byte 0.
    let m3 = compile_pcre("^foo(?=bar)").unwrap();
    assert!(pcre_span_eq(m3.find("foobar".as_bytes()), 0, 3));
    assert!(!m3.is_match("xfoobar".as_bytes()));
}

#[test]
fn pcre_pass2_capture_names_capture_index_p_name_k_name_k_and_crlf_mode() {
    // Named capture map exposure (`capture_names` + `capture_index`).
    let mn = compile_pcre("<(?<tag>[a-z]+)>(.*)</\\k<tag>>").unwrap();
    let names = mn.capture_names();
    assert!(names.len() == 2 && names[0] == "tag" && names[1] == "");
    assert!(matches!(mn.capture_index("tag"), Some(1)));
    assert!(mn.capture_index("missing").is_none());
    assert!(mn.capture_index("").is_none());
    // `(?P=name)` Python backref (including trailing quantifier) and `\k'name'` / `\k{name}`.
    let py = compile_pcre("(?P<w>\\w+) (?P=w)+").unwrap();
    assert!(pcre_span_eq(py.find("foo foofoo".as_bytes()), 0, 10));
    assert!(!py.is_match("foo bar".as_bytes()));
    let sq = compile_pcre("(?<w>\\w+) \\k'w'").unwrap();
    assert!(pcre_span_eq(sq.find("bar bar".as_bytes()), 0, 7));
    assert!(!sq.is_match("bar baz".as_bytes()));
    let br = compile_pcre("(?<w>\\w+) \\k{w}").unwrap();
    assert!(pcre_span_eq(br.find("ok ok".as_bytes()), 0, 5));
    // Atomic groups `(?>...)` commit and never backtrack internally.
    let at_fail = compile_pcre("(?>a+)ab").unwrap();
    assert!(!at_fail.is_match("aaab".as_bytes()));
    let at_ok = compile_pcre("(?>a+)b").unwrap();
    assert!(pcre_span_eq(at_ok.find("aaab".as_bytes()), 0, 4));
    let at_alt = compile_pcre("(?>a|ab)c").unwrap();
    assert!(!at_alt.is_match("abc".as_bytes()));
    let at_outer = compile_pcre("(?>a|b)x|(?>a)y").unwrap();
    assert!(pcre_span_eq(at_outer.find("ay".as_bytes()), 0, 2));
    // `\K` resets match start while preserving backtracking undo on failed branches.
    let k1 = compile_pcre("abc\\Kdef").unwrap();
    assert!(pcre_span_eq(k1.find("abcdef".as_bytes()), 3, 6));
    let k_bt = compile_pcre("a\\Kb|ac").unwrap();
    assert!(pcre_span_eq(k_bt.find("ac".as_bytes()), 0, 2));
    let k_zero = compile_pcre("abc\\K").unwrap();
    assert!(pcre_span_eq(k_zero.find("abcdef".as_bytes()), 3, 3));
    // Multiline CRLF mode (`^`, `$`, and `.` excluding `\r` unless `dot_all`).
    let crlf_m = compile_pcre_with(
        "^foo$",
        PcreOptions {
            multi_line: true,
            crlf: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(crlf_m.find("foo\r\nbar\r\n".as_bytes()), 0, 3));
    let crlf_two = compile_pcre_with(
        "^foo$\\r?\\n^bar$",
        PcreOptions {
            multi_line: true,
            crlf: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(
        crlf_two.find("foo\r\nbar\r\n".as_bytes()),
        0,
        8
    ));
    let crlf_dot = compile_pcre_with(
        "foo.",
        PcreOptions {
            multi_line: true,
            crlf: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(!crlf_dot.is_match("foo\r\nbar\r\n".as_bytes()));
    let crlf_dotall = compile_pcre_with(
        "foo..bar",
        PcreOptions {
            multi_line: true,
            dot_all: true,
            crlf: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(
        crlf_dotall.find("foo\r\nbar\r\n".as_bytes()),
        0,
        8
    ));
}

#[test]
fn pcre_audit_12_atomic_capture_commit_on_loop_re_entry_empty_repeat_dos_allows_whole_buf_and_needs_pcre()
 {
    // A12-P0-1: re-entering an already-matched capture group in a loop must not trap or corrupt `\1`.
    let m_loop1 = compile_pcre("(?:(a\\1?)|b)+").unwrap();
    assert!(pcre_span_eq(m_loop1.find("aba".as_bytes()), 0, 3));
    assert!(pcre_span_eq(m_loop1.find("abaa".as_bytes()), 0, 4));
    let m_loop2 = compile_pcre("^(a(?:\\1|b))+$").unwrap();
    assert!(!m_loop2.is_match("aba".as_bytes()));
    assert!(m_loop2.is_match("abab".as_bytes()));
    assert!(m_loop2.is_match("abaab".as_bytes()));
    // A12-P1-1: nested empty bounded repeats must refuse immediately before lowering.
    assert!(pcre_refused("((((?:){1024}){1024}){1024}){1024}"));
    assert!(pcre_refused("((?:){500}){500}"));
    // A12-P1-3: `Parsed.allows_whole_buf` rejects `Part.Not`, anchors, and word boundaries.
    assert!(!parse_unicode("[0-9](?!\\s)").unwrap().allows_whole_buf());
    assert!(!parse_unicode("foo$").unwrap().allows_whole_buf());
    assert!(!parse_unicode("^foo").unwrap().allows_whole_buf());
    assert!(!parse_unicode("\\bfoo\\b").unwrap().allows_whole_buf());
    assert!(parse_unicode("[0-9]+").unwrap().allows_whole_buf());
    assert!(parse_unicode("[$][0-9]+").unwrap().allows_whole_buf());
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
}

#[test]
fn pcre_prefilter_soundness_01_i_unicode_long_s_and_kelvin_sign_in_lookbehind_and_literals() {
    // `ſ` (U+017F) folds with `s`/`S`; `K` (U+212A) folds with `k`/`K`.
    let m1 = compile_pcre_with(
        "(?<=struct )pcre[a-z]+",
        PcreOptions {
            case_insensitive: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(m1.find("ſtruct PcrePlan".as_bytes()), 8, 16));
    assert!(pcre_span_eq(m1.find("STRUCT pcreFoo".as_bytes()), 7, 14));
    assert!(!m1.is_match("truct pcreFoo".as_bytes()));
    // Pattern whose only literal bytes are `s` and `k` under `-i` must never drop `ſ`/`K`.
    let m2 = compile_pcre_with(
        "(?<=s)k",
        PcreOptions {
            case_insensitive: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(m2.find("ſK".as_bytes()), 2, 5));
    assert!(pcre_span_eq(m2.find("sK".as_bytes()), 1, 4));
    assert!(pcre_span_eq(m2.find("ſk".as_bytes()), 2, 3));
    assert!(pcre_span_eq(m2.find("SK".as_bytes()), 1, 2));
    let m3 = compile_pcre_with(
        "(?<=k)s",
        PcreOptions {
            case_insensitive: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(m3.find("Kſ".as_bytes()), 3, 5));
    assert!(pcre_span_eq(m3.find("KS".as_bytes()), 3, 4));
    // Inline `(?i)` with standalone `s` / `k` must still match `ſ` / `K`.
    let m4 = compile_pcre("(?i)sk").unwrap();
    assert!(pcre_span_eq(m4.find("xxſKyy".as_bytes()), 2, 7));
    assert!(pcre_span_eq(m4.find("xxSKyy".as_bytes()), 2, 4));
}

#[test]
fn pcre_prefilter_soundness_02_negative_lookarounds_never_poison_required_literals() {
    let m1 = compile_pcre("(?<!mut )\\bfn [a-z_]+_new\\b").unwrap();
    assert!(pcre_span_eq(m1.find("fn foo_new()".as_bytes()), 0, 10));
    assert!(!m1.is_match("mut fn foo_new()".as_bytes()));
    // Only literal is inside negative lookahead -> must still match haystacks lacking it!
    let m2 = compile_pcre("^(?!forb)[a-z]{4}").unwrap();
    assert!(pcre_span_eq(m2.find("test".as_bytes()), 0, 4));
    assert!(!m2.is_match("forb".as_bytes()));
    // Positive lookahead nested inside negative lookahead must NEVER be extracted.
    let m3 = compile_pcre("(?!x(?=NEEDLE))[a-z]+").unwrap();
    assert!(pcre_span_eq(m3.find("hello".as_bytes()), 0, 5));
    // Negative lookbehind with literal must NEVER require that literal.
    let m4 = compile_pcre("(?<!PREFIX_)[0-9]+").unwrap();
    assert!(pcre_span_eq(m4.find("42".as_bytes()), 0, 2));
}

#[test]
fn pcre_prefilter_soundness_03_k_match_start_reset_across_find_at_and_multiple_matches() {
    let m1 = compile_pcre("pub fn \\K[a-z_]+_at\\b").unwrap();
    let line = "pub fn find_at() pub fn match_at()".to_string();
    assert!(pcre_span_eq(m1.find_at(line.as_bytes(), 0), 7, 14));
    assert!(pcre_span_eq(m1.find_at(line.as_bytes(), 14), 24, 32));
    assert!(m1.find_at(line.as_bytes(), 32).is_none());
    // Lookbehind + `\K` combination.
    let m2 = compile_pcre("(?<=pub )fn \\K[a-z]+").unwrap();
    assert!(pcre_span_eq(m2.find("pub fn alpha".as_bytes()), 7, 12));
    assert!(!m2.is_match("fn alpha".as_bytes()));
    // Zero-width match after `\K` at end of line.
    let m3 = compile_pcre("foo\\K$").unwrap();
    assert!(pcre_span_eq(m3.find("foo".as_bytes()), 3, 3));
}

#[test]
fn pcre_prefilter_soundness_04_alternations_with_and_without_empty_branches() {
    // Alternation where every branch has a literal (`AltLits` path).
    let m1 = compile_pcre("(?:priv fn |pub fn )(?=[a-z_]+_init\\b)").unwrap();
    assert!(pcre_span_eq(
        m1.find("  priv fn table_init()".as_bytes()),
        2,
        10
    ));
    assert!(pcre_span_eq(
        m1.find("  pub fn cache_init()".as_bytes()),
        2,
        9
    ));
    assert!(!m1.is_match("  fn cache_init()".as_bytes()));
    // Alternation with an empty branch must NEVER skip lines without the other branch's literal.
    let m2 = compile_pcre("(?:REQUIRED_LIT|)(?=a)").unwrap();
    assert!(pcre_span_eq(m2.find("a".as_bytes()), 0, 0));
    assert!(pcre_span_eq(m2.find("REQUIRED_LITa".as_bytes()), 0, 12));
    // Alternation with one wildcard branch must NEVER require the other branch's literal.
    let m3 = compile_pcre("alpha(?=1)|[0-9]+(?=x)").unwrap();
    assert!(pcre_span_eq(m3.find("99x".as_bytes()), 0, 2));
    assert!(pcre_span_eq(m3.find("alpha1".as_bytes()), 0, 5));
}

#[test]
fn pcre_prefilter_soundness_05_optional_quantifiers_never_contribute_required_literals() {
    let m1 = compile_pcre("(?:prefix_)?(?=[0-9])[0-9]+").unwrap();
    assert!(pcre_span_eq(m1.find("123".as_bytes()), 0, 3));
    assert!(pcre_span_eq(m1.find("prefix_123".as_bytes()), 0, 10));
    let m2 = compile_pcre("(?:xyz)*[a-z]+(?=!)").unwrap();
    assert!(pcre_span_eq(m2.find("ok!".as_bytes()), 0, 2));
    let m3 = compile_pcre("(?:abc){0,3}(?<=^)[0-9]+").unwrap();
    assert!(pcre_span_eq(m3.find("7".as_bytes()), 0, 1));
    // `min >= 2` repeats ARE sound.
    let m4 = compile_pcre("a{3}(?=b)").unwrap();
    assert!(pcre_span_eq(m4.find("xxaaab".as_bytes()), 2, 5));
    assert!(!m4.is_match("xxaab".as_bytes()));
}

#[test]
fn pcre_prefilter_soundness_06_positive_lookbehind_find_at_with_lookbehind_bytes_before_at() {
    let m1 = compile_pcre("(?<=fn )[a-z_]+(?=\\()").unwrap();
    let line = "fn alpha() fn beta()".to_string();
    // `at = 3` sits right AFTER `"fn "` at `0..3` — must still find `alpha` at `3..8`!
    assert!(pcre_span_eq(m1.find_at(line.as_bytes(), 3), 3, 8));
    assert!(pcre_span_eq(m1.find_at(line.as_bytes(), 8), 14, 18));
    assert!(m1.find_at(line.as_bytes(), 18).is_none());
    // Lookbehind ending at EOF (`pos == hay.len`).
    let m2 = compile_pcre("(?<=fn )$").unwrap();
    assert!(pcre_span_eq(m2.find("fn ".as_bytes()), 3, 3));
    assert!(pcre_span_eq(m2.find_at("fn ".as_bytes(), 3), 3, 3));
    // Variable-width positive lookbehind with trailing literal (`(?<=a?fn )`).
    let m3 = compile_pcre("(?<=a?fn )[a-z]+").unwrap();
    assert!(pcre_span_eq(m3.find("fn x".as_bytes()), 3, 4));
    assert!(pcre_span_eq(m3.find("afn y".as_bytes()), 4, 5));
    assert!(pcre_span_eq(m3.find_at("fn x".as_bytes(), 3), 3, 4));
}

#[test]
fn pcre_prefilter_soundness_07_positive_lookahead_intersection_and_pos_masks() {
    let m1 = compile_pcre("(?=[A-Z][a-z]+[A-Z])[A-Za-z]{20,}").unwrap();
    assert!(!m1.is_match("ShortCamelCase".as_bytes()));
    assert!(!m1.is_match("ALLUPPERCASEIDENTIFIERS".as_bytes()));
    assert!(!m1.is_match("alllowercaseidentifiers".as_bytes()));
    assert!(pcre_span_eq(
        m1.find("x = VeryLongCamelCaseName;".as_bytes()),
        4,
        25
    ));
    // Multiple short CamelCase tokens before a real match on the same line.
    let line = "let Vec = Option(SuperLongCamelCaseIdent);".to_string();
    assert!(pcre_span_eq(m1.find(line.as_bytes()), 17, 40));
    // Zero-width positive lookahead.
    let m2 = compile_pcre("(?=NEEDLE)").unwrap();
    assert!(pcre_span_eq(m2.find("abcNEEDLEdef".as_bytes()), 3, 3));
    assert!(!m2.is_match("abcneed".as_bytes()));
}

#[test]
fn pcre_prefilter_soundness_08_backrefs_with_unicode_word_start_and_cross_width_i_fold() {
    // Word-start AVX2 scanner must handle pure ASCII AND Unicode non-ASCII words cleanly.
    let m1 = compile_pcre("\\b(\\w+)\\s+\\1\\b").unwrap();
    assert!(pcre_span_eq(m1.find("the the".as_bytes()), 0, 7));
    assert!(pcre_span_eq(m1.find("a b c foo   foo d".as_bytes()), 6, 15));
    assert!(pcre_span_eq(m1.find("αβ αβ".as_bytes()), 0, 9));
    assert!(pcre_span_eq(m1.find("café café".as_bytes()), 0, 11));
    assert!(!m1.is_match("foobar foo".as_bytes()));
    // Cross-width Unicode case-insensitive backreference: `'ſ'` (2B) matches `'s'` (1B) -> total 3B!
    // Ensures `min_bytes` never overestimates backref width under `icase && unicode`.
    let m2 = compile_pcre_with(
        "([ſ])\\1",
        PcreOptions {
            case_insensitive: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(m2.find("ſs".as_bytes()), 0, 3));
    assert!(pcre_span_eq(m2.find("sſ".as_bytes()), 0, 3));
    // Kelvin sign `'K'` (3B) <-> `'k'` (1B) -> total 2B for `"kk"`!
    let m3 = compile_pcre_with(
        "([K])\\1",
        PcreOptions {
            case_insensitive: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(m3.find("kk".as_bytes()), 0, 2));
    assert!(pcre_span_eq(m3.find("Kk".as_bytes()), 0, 4));
}

#[test]
fn pcre_prefilter_soundness_09_auto_possessification_never_breaks_backtracking() {
    // Non-disjoint follow MUST backtrack.
    let m1 = compile_pcre("a+a").unwrap();
    assert!(pcre_span_eq(m1.find("aaa".as_bytes()), 0, 3));
    // Lookbehind trailing `a{1,5}` MUST backtrack to `target_pos` (never overshoot into `hay[target_pos..]`).
    let m2 = compile_pcre("(?<=a{1,5})a").unwrap();
    assert!(pcre_span_eq(m2.find("aaaa".as_bytes()), 1, 2));
    // Negative lookahead after `a+` MUST backtrack (`a+` takes `a` then `a`, avoiding `ab` at 2).
    let m3 = compile_pcre("a+(?!ab)a").unwrap();
    assert!(pcre_span_eq(m3.find("aaab".as_bytes()), 0, 2));
    let m3b = compile_pcre("a+(?!ab)aab").unwrap();
    assert!(pcre_span_eq(m3b.find("aaab".as_bytes()), 0, 4));
    // Non-disjoint backref (`(\w+)\w+\1`) MUST backtrack group 1.
    let m4 = compile_pcre("(\\w+)\\w+\\1").unwrap();
    assert!(pcre_span_eq(m4.find("abXab".as_bytes()), 0, 5));
    assert!(pcre_span_eq(m4.find("aaaaa".as_bytes()), 0, 5));
    // Case-insensitive backref where group 1 is case-sensitive `(a)` and `\1` is `(?i:\1)`:
    // `(?i:\1)` can match `'A'`, so `A+` before `(?i:\1)` is NOT disjoint and MUST backtrack!
    let m5 = compile_pcre("(a)A+(?i:\\1)").unwrap();
    assert!(pcre_span_eq(m5.find("aAA".as_bytes()), 0, 3));
}

#[test]
fn pcre_prefilter_soundness_10_mixed_inline_flags_i_and_i() {
    let m1 = compile_pcre("foo(?i:bar)(?-i:Baz)(?=!)").unwrap();
    assert!(pcre_span_eq(m1.find("xxfooBARBaz!yy".as_bytes()), 2, 11));
    assert!(!m1.is_match("xxFOObarBaz!yy".as_bytes()));
    assert!(!m1.is_match("xxfoobarbaz!yy".as_bytes()));
    // ASCII-only `(?-u)(?i)s` does NOT match `ſ`, only `s`/`S`.
    let m2 = compile_pcre("(?-u)(?i)(?<=struct )s+").unwrap();
    assert!(pcre_span_eq(m2.find("STRUCT Sss".as_bytes()), 7, 10));
    assert!(!m2.is_match("ſtruct sss".as_bytes()));
}

#[test]
fn pcre_prefilter_soundness_11_exact_multi_byte_utf_8_literals_in_lookbehind_and_body() {
    let m1 = compile_pcre("(?<=→ )[a-z]+").unwrap();
    assert!(pcre_span_eq(m1.find("x → ok".as_bytes()), 6, 8));
    assert!(!m1.is_match("x -> ok".as_bytes()));
    let m2 = compile_pcre("αβγ(?=[0-9])").unwrap();
    assert!(pcre_span_eq(m2.find("zzαβγ7".as_bytes()), 2, 8));
    assert!(!m2.is_match("zzαβγx".as_bytes()));
}

#[test]
fn pcre_prefilter_soundness_12_anchored_patterns_and_startskip_line_start_filtering() {
    let m1 = compile_pcre("^fn (?=[a-z_]+\\()").unwrap();
    assert!(pcre_span_eq(m1.find("fn ok()".as_bytes()), 0, 3));
    assert!(!m1.is_match("  fn ok()".as_bytes()));
    assert!(m1.find_at("fn ok()".as_bytes(), 1).is_none());
    let m2 = compile_pcre("^[A-Z][a-z]+(?=\\()").unwrap();
    assert!(pcre_span_eq(m2.find("Foo()".as_bytes()), 0, 3));
    assert!(!m2.is_match("  Foo()".as_bytes()));
}

#[test]
fn pcre_prefilter_soundness_13_pcrescratch_reuse_across_match_no_match_and_budget_exceeded() {
    let m_cap = compile_pcre("\\b(\\w+)\\s+\\1\\b").unwrap();
    let mut sc = m_cap.scratch();
    assert!(
        m_cap
            .find_at_scratch("alpha beta gamma".as_bytes(), 0, &mut sc)
            .is_none()
    );
    assert!(pcre_span_eq(
        m_cap.find_at_scratch("x dup dup y".as_bytes(), 0, &mut sc),
        2,
        9
    ));
    assert!(
        m_cap
            .find_at_scratch("no repeat here".as_bytes(), 0, &mut sc)
            .is_none()
    );
    assert!(pcre_span_eq(
        m_cap.find_at_scratch("one two two".as_bytes(), 0, &mut sc),
        4,
        11
    ));
    // Budget-exceeded search must leave scratch clean for the next matching search!
    let evil = compile_pcre("(a+)+b").unwrap();
    let mut sc2 = evil.scratch();
    assert!(
        evil.find_at_scratch("aaaaaaaaaaaaaaaaaaaaaaaaaaaaX".as_bytes(), 0, &mut sc2)
            .is_none()
    );
    let literal = compile_pcre("b").unwrap();
    assert!(pcre_span_eq(
        literal
            .try_find_at_scratch("ab".as_bytes(), 0, &mut sc2)
            .unwrap(),
        1,
        2
    ));
    assert!(pcre_span_eq(
        evil.find_at_scratch("aaab".as_bytes(), 0, &mut sc2),
        0,
        4
    ));
}

#[test]
fn pcre_prefilter_soundness_14_whole_buffer_candidate_scanner_api_parity_across_modes() {
    let data = "first line\nfn alpha()\n  pub fn beta_new()\nstruct PcrePlan\n  ſtruct PcreWide\n"
        .to_string();
    let m_lb = compile_pcre("(?<=fn )[a-z_]+(?=\\()").unwrap();
    assert!(m_lb.has_buf_prefilter(false));
    let mut sc1 = m_lb.scratch();
    let p1 = m_lb.find_buf_candidate(data.as_bytes(), 0, false, &mut sc1);
    assert_eq!(p1, 11);
    let m_ic = compile_pcre_with(
        "(?<=struct )pcre[a-z]+",
        PcreOptions {
            case_insensitive: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(m_ic.has_buf_prefilter(false));
    let mut sc2 = m_ic.scratch();
    let p2 = m_ic.find_buf_candidate(data.as_bytes(), 0, false, &mut sc2);
    assert!(p2 < data.len());
    // Must also hit the `ſtruct PcreWide` line!
    let p3 = m_ic.find_buf_candidate(data.as_bytes(), 58, false, &mut sc2);
    assert!(p3 < data.len());
}

#[test]
fn pcre_prefilter_soundness_15_crlf_mode_with_lookbehind_literal_and_anchor() {
    let m1 = compile_pcre("(?<=fn )[a-z]+$").unwrap();
    assert!(m1.has_buf_prefilter(true));
    assert!(pcre_span_eq(m1.find("fn ok".as_bytes()), 3, 5));
    let m2 = compile_pcre_with(
        "(?<=fn )[a-z]+$",
        PcreOptions {
            multi_line: true,
            crlf: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(
        m2.find("fn alpha\r\nfn beta\r\n".as_bytes()),
        3,
        8
    ));
    assert!(pcre_span_eq(
        m2.find_at("fn alpha\r\nfn beta\r\n".as_bytes(), 8),
        13,
        17
    ));
}

#[test]
fn pcre_pass3_p3_p0_1_k_rejected_inside_all_lookarounds_and_nested_lookaround_groups() {
    assert!(match (|| {
        let _ = compile_pcre("ab(?=cd\\K)c")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    assert!(match (|| {
        let _ = compile_pcre("(?=a\\K)")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    assert!(match (|| {
        let _ = compile_pcre("(?!a\\K)b")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    assert!(match (|| {
        let _ = compile_pcre("(?<=a\\K)b")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    assert!(match (|| {
        let _ = compile_pcre("(?<!a\\K)b")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    assert!(match (|| {
        let _ = compile_pcre("ab(?=(?:cd|(ef\\K)))c")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    // Non-lookaround \K inside plain/capture/atomic groups and followed by lookarounds still works.
    let m_ok = compile_pcre("(ab\\K)c(?=d)").unwrap();
    assert!(m_ok.has_reset_start());
    assert!(pcre_span_eq(m_ok.find("abcd".as_bytes()), 2, 3));
}

#[test]
fn pcre_pass3_p3_p0_2_pcre_collect_reqs_flushes_clamped_exact_repeats_17_1024() {
    let m17 = compile_pcre("x_{17}y(?=z)").unwrap();
    assert!(pcre_span_eq(
        m17.find("x_________________yz".as_bytes()),
        0,
        19
    ));
    assert!(!m17.is_match("x________________yz".as_bytes()));
    let m20 = compile_pcre("x_{20}y(?=z)").unwrap();
    assert!(pcre_span_eq(
        m20.find("x____________________yz".as_bytes()),
        0,
        22
    ));
    assert!(!m20.is_match("x___________________yz".as_bytes()));
}

#[test]
fn pcre_pass3_p3_p0_3_auto_possessification_ignores_zero_width_posahead_inside_backref_group() {
    let m1 = compile_pcre("((?=[0-9]))0[a-z]+\\1[a-z]").unwrap();
    assert!(pcre_span_eq(m1.find("0abc".as_bytes()), 0, 4));
    let m2 = compile_pcre("((?=[0-9])[a-z]*)0[a-z]+\\1[a-z]").unwrap();
    assert!(pcre_span_eq(m2.find("0abc".as_bytes()), 0, 4));
    let m3 = compile_pcre("(((?=[0-9])))0[a-z]+\\1[a-z]").unwrap();
    assert!(pcre_span_eq(m3.find("0abc".as_bytes()), 0, 4));
}

#[test]
fn pcre_pass3_p3_p0_4_pcre_min_span_separates_consumed_vs_needed_bytes_for_wrapped_posahead_and_backref()
 {
    let m1 = compile_pcre("((?=foobar))foobar").unwrap();
    assert!(pcre_span_eq(m1.find("foobar".as_bytes()), 0, 6));
    assert!(pcre_span_eq(m1.find("xxxxxxxxxxfoobar".as_bytes()), 10, 16));
    let m2 = compile_pcre("(?>(?=foobar))foobar").unwrap();
    assert!(pcre_span_eq(m2.find("foobar".as_bytes()), 0, 6));
    let m3 = compile_pcre("(?:(?=foobar)^)foobar").unwrap();
    assert!(pcre_span_eq(m3.find("foobar".as_bytes()), 0, 6));
    let m4 = compile_pcre("(?:(?=foobar)|(?=barbaz))foobar").unwrap();
    assert!(pcre_span_eq(m4.find("foobar".as_bytes()), 0, 6));
    let m5 = compile_pcre("(?=foobar){3}foobar").unwrap();
    assert!(pcre_span_eq(m5.find("foobar".as_bytes()), 0, 6));
    let m6 = compile_pcre("((?=foobar))foobar\\1").unwrap();
    assert!(pcre_span_eq(m6.find("foobar".as_bytes()), 0, 6));
}

#[test]
fn pcre_pass3_p3_p0_5_pcre_extract_pos_masks_walk_stops_after_unconsumed_wrapped_posahead_masks() {
    let m1 = compile_pcre("((?=ab))ab_+").unwrap();
    assert!(pcre_span_eq(m1.find("ab________".as_bytes()), 0, 10));
    let m2 = compile_pcre("(?>(?=ab))ab_+").unwrap();
    assert!(pcre_span_eq(m2.find("ab________".as_bytes()), 0, 10));
    let m3 = compile_pcre("(?:(?=ab)^)ab_+").unwrap();
    assert!(pcre_span_eq(m3.find("ab________".as_bytes()), 0, 10));
    let m4 = compile_pcre("((?=ab)a)b_+").unwrap();
    assert!(pcre_span_eq(m4.find("ab________".as_bytes()), 0, 10));
    let m5 = compile_pcre("(?:(?=abc)ab)c_+").unwrap();
    assert!(pcre_span_eq(m5.find("abc_______".as_bytes()), 0, 10));
}

#[test]
fn pcre_finds_the_first_candidate_on_repeated_scans_and_new_buffers() {
    let m = compile_pcre("(?:alpha|beta)[0-9]+").unwrap();
    assert!(m.has_buf_prefilter(false));
    let mut sc = m.scratch();
    let buf1 = "                    beta1()\n".to_string();
    let h1 = m.find_buf_candidate(buf1.as_bytes(), 0, false, &mut sc);
    assert_eq!(h1, 20);
    let h1_eof = m.find_buf_candidate(buf1.as_bytes(), 24, false, &mut sc);
    assert_eq!(h1_eof, buf1.len());
    // A previous miss cannot rule out a hit on a new scan.
    let h1_again = m.find_buf_candidate(buf1.as_bytes(), 0, false, &mut sc);
    assert_eq!(h1_again, 20);
    // Reusing sc on a new buffer of identical length with alpha earlier must NOT return stale offset 20!
    let buf2 = "  alpha2()                 \n".to_string();
    let h2 = m.find_buf_candidate(buf2.as_bytes(), 0, false, &mut sc);
    assert_eq!(h2, 2);
    // Even starting at non-zero `from` on a third buffer must invalidate stale cached hits/misses!
    let buf3 = "zzzzzbeta3()               \n".to_string();
    let h3 = m.find_buf_candidate(buf3.as_bytes(), 4, false, &mut sc);
    assert_eq!(h3, 5);
}

#[test]
fn pcre_pass4_p4_p0_2_variable_width_lookbehind_evaluates_top_level_branches_left_to_right() {
    let m1 = compile_pcre("(?<=(bc)|(abc))d\\1").unwrap();
    assert!(pcre_span_eq(m1.find("abcdbc".as_bytes()), 3, 6));
    assert!(!m1.is_match("abcdabc".as_bytes()));
    let m2 = compile_pcre("(?<=(bc)|(abc))d").unwrap();
    match m2.captures_at("abcd".as_bytes(), 0) {
        Some(caps) => {
            assert_eq!(caps.len(), 3);
            assert!(pcre_span_eq(caps[0], 3, 4));
            assert!(pcre_span_eq(caps[1], 1, 3));
            assert!(caps[2].is_none());
        }
        None => {
            unreachable!();
        }
    }
    let m3 = compile_pcre("(?<=(?i)(bc)|(abc))D").unwrap();
    match m3.captures_at("ABCD".as_bytes(), 0) {
        Some(caps) => {
            assert!(pcre_span_eq(caps[0], 3, 4));
            assert!(pcre_span_eq(caps[1], 1, 3));
            assert!(caps[2].is_none());
        }
        None => {
            unreachable!();
        }
    }
    let m4 = compile_pcre("(?<=(b{1,2})|(ab))d").unwrap();
    match m4.captures_at("abd".as_bytes(), 0) {
        Some(caps) => {
            assert!(pcre_span_eq(caps[1], 1, 2));
            assert!(caps[2].is_none());
        }
        None => {
            unreachable!();
        }
    }
    match m4.captures_at("abbd".as_bytes(), 0) {
        Some(caps) => {
            assert!(pcre_span_eq(caps[1], 1, 3));
            assert!(caps[2].is_none());
        }
        None => {
            unreachable!();
        }
    }
    // Non-top-level alternation inside `(?:...)` evaluates longest-first per libpcre2.
    let m5 = compile_pcre("(?<=(?:(bc)|(abc)))d").unwrap();
    match m5.captures_at("abcd".as_bytes(), 0) {
        Some(caps) => {
            assert!(caps[1].is_none());
            assert!(pcre_span_eq(caps[2], 0, 3));
        }
        None => {
            unreachable!();
        }
    }
    // Multi-byte UTF-8 scalar stepping and negative variable-width lookbehind.
    let m6 = compile_pcre("(?<=(é)|(aé))d\\1").unwrap();
    assert!(pcre_span_eq(m6.find("aédé".as_bytes()), 3, 6));
    let m7 = compile_pcre("(?<!(bc)|(abc))d").unwrap();
    assert!(!m7.is_match("abcd".as_bytes()));
    assert!(pcre_span_eq(m7.find("axcd".as_bytes()), 3, 4));
}

#[test]
fn pcre_pass4_p4_p1_2_parsed_allows_line_mode_and_pcrematcher_allows_line_mode() {
    assert!(parse_unicode("(?m)hit").unwrap().allows_line_mode(false));
    assert!(parse_unicode("(?m)hit").unwrap().allows_line_mode(true));
    assert!(
        parse_unicode("(?mi)\\bfoo|bar\\b")
            .unwrap()
            .allows_line_mode(false)
    );
    assert!(!parse_unicode("(?m)^hit").unwrap().allows_line_mode(false));
    assert!(!parse_unicode("(?m)hit$").unwrap().allows_line_mode(false));
    assert!(!parse_unicode("\\Ahit").unwrap().allows_line_mode(false));
    assert!(!parse_unicode("hit\\z").unwrap().allows_line_mode(false));
    assert!(
        !parse_unicode("(?m)foo\\nbar")
            .unwrap()
            .allows_line_mode(false)
    );
    assert!(!parse_unicode("(?ms)a.b").unwrap().allows_line_mode(false));
    assert!(!parse_unicode("(?m)[^a]+").unwrap().allows_line_mode(false));
    assert!(
        parse_unicode("(?m)foo\\rbar")
            .unwrap()
            .allows_line_mode(false)
    );
    assert!(
        !parse_unicode("(?m)foo\\rbar")
            .unwrap()
            .allows_line_mode(true)
    );
    let pm_dot_crlf = compile_pcre_with(
        ".+",
        PcreOptions {
            multi_line: true,
            crlf: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pm_dot_crlf.allows_line_mode(true));
    let pm_dot_s = compile_pcre_with(
        ".+",
        PcreOptions {
            multi_line: true,
            dot_all: true,
            crlf: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(!pm_dot_s.allows_line_mode(true));
    let pm_cr = compile_pcre_with(
        "[^\\n]+",
        PcreOptions {
            multi_line: true,
            crlf: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(!pm_cr.allows_line_mode(true));
}

#[test]
fn pcre_prefilter_joins_contiguous_posahead_literal_and_scans_across_256b_simd_blocks() {
    let m = compile_pcre("RARE_ALPHA(?= RARE_BETA)").unwrap();
    let mut hay = Vec::with_capacity(1200);
    for _i in 0..15 {
        hay.extend_from_slice("padding_0123456789_RARE_ALPHA_NOT_BETA_0123456789\n".as_bytes());
    }
    let hit_lo = hay.len() + 6;
    hay.extend_from_slice("alert RARE_ALPHA RARE_BETA done\n".as_bytes());
    let view = &hay[..];
    let cpos = m.find_buf_candidate_fast(view, 0, false);
    assert!(cpos < view.len() && cpos <= hit_lo);
    assert!(pcre_span_eq(m.find(view), hit_lo, hit_lo + 10));
    // Miss block exercises 256B/128B/32B SIMD loops cleanly with zero false positives.
    let mut miss = Vec::with_capacity(900);
    for _j in 0..18 {
        miss.extend_from_slice("padding_0123456789_RARE_ALPHA_OTHER_0123456789abc\n".as_bytes());
    }
    let mv = &miss[..];
    assert_eq!(m.find_buf_candidate_fast(mv, 0, false), mv.len());
    assert!(!m.is_match(&miss[..]));
}

#[test]
fn pcre_w1b_ucp_posix_classes_q_e_h_v_r_x_g_emoji_vs_p_letter_and_a_fallback() {
    // 1. PCRE2 UCP POSIX classes match Unicode scalars under default (?u) and fall back to ASCII under (?-u).
    let u_alpha = compile_pcre("[[:alpha:]]+").unwrap();
    assert!(pcre_span_eq(u_alpha.find("123 café_7".as_bytes()), 4, 9));
    let u_upper = compile_pcre("[[:upper:]]+").unwrap();
    assert!(pcre_span_eq(u_upper.find("é ÉΩ a".as_bytes()), 3, 7));
    let u_digit = compile_pcre("[[:digit:]]+").unwrap();
    assert!(pcre_span_eq(u_digit.find("ab ٠١٢ cd".as_bytes()), 3, 9));
    let a_alpha = compile_pcre("(?-u)[[:alpha:]]+").unwrap();
    assert!(pcre_span_eq(a_alpha.find("é abc".as_bytes()), 3, 6));
    // 2. `\Q...\E` outside and inside `[...]`, with trailing quantifier binding only to final scalar.
    let q1 = compile_pcre("\\Qa+b*(c)?\\E").unwrap();
    assert!(q1.is_match("xx a+b*(c)? yy".as_bytes()));
    let q2 = compile_pcre("\\Qab\\E+").unwrap();
    assert!(pcre_span_eq(q2.find("abbb".as_bytes()), 0, 4));
    assert!(!q2.is_match("a".as_bytes()));
    let q3 = compile_pcre("[\\Qa-c]\\E]+").unwrap();
    assert!(pcre_span_eq(q3.find("x-]ca y".as_bytes()), 1, 5));
    assert!(!q3.is_match("b".as_bytes()));
    // 3. `\h`/`\H`, `\v`/`\V`, `\R`, `\X`, `\G`.
    let mh = compile_pcre("\\h+").unwrap();
    assert!(mh.is_match("\t  　".as_bytes()));
    assert!(!mh.is_match("\n".as_bytes()));
    let mv2 = compile_pcre("\\v+").unwrap();
    assert!(mv2.is_match("\n\x0b\x0c\r\u{85}\u{2028}".as_bytes()));
    assert!(!mv2.is_match(" \t".as_bytes()));
    let mr = compile_pcre("\\R").unwrap();
    assert!(pcre_span_eq(mr.find("\r\n".as_bytes()), 0, 2));
    assert!(pcre_span_eq(mr.find("\n".as_bytes()), 0, 1));
    let mx = compile_pcre("^\\X$").unwrap();
    assert!(mx.is_match("é".as_bytes()));
    assert!(mx.is_match("\r\n".as_bytes()));
    assert!(mx.is_match("👨‍👩‍👧".as_bytes()));
    assert!(!mx.is_match("ab".as_bytes()));
    let mg = compile_pcre("\\G\\w").unwrap();
    assert!(pcre_span_eq(mg.find_at("ab cd".as_bytes(), 0), 0, 1));
    assert!(pcre_span_eq(mg.find_at("ab cd".as_bytes(), 1), 1, 2));
    assert!(mg.find_at("ab cd".as_bytes(), 2).is_none());
    // 4. `(?|...)` branch-reset group shares capture numbering across alternatives.
    let mbr = compile_pcre("(?|(a)|(b)(c))-\\1").unwrap();
    assert!(mbr.is_match("a-a".as_bytes()));
    assert!(mbr.is_match("bc-b".as_bytes()));
    assert!(!mbr.is_match("bc-c".as_bytes()));
    // 5. `\p{Emoji}` works in PCRE2 while `\p{Letter}` is refused; `\<`/`\>` and invalid `{...}` are literals.
    assert!(
        compile_pcre("\\p{Emoji}")
            .unwrap()
            .is_match("😀".as_bytes())
    );
    let letter_refused = compile_pcre("\\p{Letter}").is_err();
    assert!(letter_refused);
    let m_ltgt = compile_pcre("\\<foo\\>").unwrap();
    assert!(m_ltgt.is_match("<foo>".as_bytes()));
    assert!(!m_ltgt.is_match(" foo ".as_bytes()));
    assert!(compile_pcre("{a}").unwrap().is_match("{a}".as_bytes()));
    assert!(compile_pcre("a{,2}").unwrap().is_match("aa".as_bytes()));
}

#[test]
fn pcre_linear_vm_need_captures_elision_repbytes_backtracking_inline_lookarounds_and_count_all() {
    // 1. `need_captures: false` compiles linear superinstructions while reporting group 0 and None for elided groups.
    let m_lin = compile_pcre_with(
        "(alpha)\\n  (detail)+: (?=beta)",
        PcreOptions {
            need_captures: false,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(!m_lin.allows_line_mode(false));
    let hay_ml =
        "alpha\n  detaildetail: beta\nalpha\n  detail: gamma\nalpha\n  detail: beta\n".as_bytes();
    assert!(m_lin.is_match(hay_ml));
    assert!(m_lin.has_multiline_match(hay_ml, true));
    assert!(pcre_span_eq(m_lin.find(hay_ml), 0, 22));
    assert_eq!(m_lin.count_all(hay_ml, true), 2);
    match m_lin.captures_at(hay_ml, 0) {
        Some(caps) => {
            assert_eq!(caps.len(), 3);
            assert!(pcre_span_eq(caps[0], 0, 22));
            assert!(caps[1].is_none());
            assert!(caps[2].is_none());
        }
        None => {
            unreachable!();
        }
    }
    // 2. `need_captures: false` retains groups referenced by backreferences (named + branch-reset) and validates names.
    let m_bref = compile_pcre_with(
        "(?<k>[a-z]+)=(unused|[0-9]+):\\k<k>",
        PcreOptions {
            need_captures: false,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(
        m_bref.find("xx foo=42:foo yy".as_bytes()),
        3,
        13
    ));
    assert!(!m_bref.is_match("xx foo=42:bar yy".as_bytes()));
    let m_br_nc = compile_pcre_with(
        "(?|(ab)|(cd)(ef))-\\1",
        PcreOptions {
            need_captures: false,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(m_br_nc.is_match("ab-ab".as_bytes()));
    assert!(m_br_nc.is_match("cdef-cd".as_bytes()));
    assert!(!m_br_nc.is_match("cdef-ef".as_bytes()));
    assert!(
        compile_pcre_with(
            "(?<dup>a)(?<dup>b)",
            PcreOptions {
                need_captures: false,
                ..PcreOptions::default()
            }
        )
        .is_err()
    );
    assert!(
        compile_pcre_with(
            "(a)\\2",
            PcreOptions {
                need_captures: false,
                ..PcreOptions::default()
            }
        )
        .is_err()
    );
    // 3. `RepBytes` handles both disjoint auto-possessified follow and overlapping backtracking (ASCII + UTF-8).
    let m_rb1 = compile_pcre("(?:ab)+ab").unwrap();
    assert!(pcre_span_eq(m_rb1.find("ababab!".as_bytes()), 0, 6));
    assert!(!m_rb1.is_match("ab!".as_bytes()));
    let m_rb2 = compile_pcre("(?:aba)+ba").unwrap();
    assert!(pcre_span_eq(m_rb2.find("abaababa".as_bytes()), 0, 8));
    let m_rb3 = compile_pcre("(?:é)+é").unwrap();
    assert!(pcre_span_eq(m_rb3.find("ééé".as_bytes()), 0, 6));
    assert!(!m_rb3.is_match("é".as_bytes()));
    let m_fixed_rep = compile_pcre("(?:xyz){3}").unwrap();
    assert!(pcre_span_eq(
        m_fixed_rep.find("--xyzxyzxyz--".as_bytes()),
        2,
        11
    ));
    // 4. Inline `LookAheadLit`, `LookBehindLit`, `LookAheadSet`, and empty lookarounds.
    let m_la = compile_pcre_with(
        "foo(?=bar)",
        PcreOptions {
            need_captures: false,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(m_la.find("foobaz foobar".as_bytes()), 7, 10));
    let m_nla = compile_pcre_with(
        "foo(?!bar)",
        PcreOptions {
            need_captures: false,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(m_nla.find("foobar foobaz".as_bytes()), 7, 10));
    let m_lb = compile_pcre_with(
        "(?<=pre_)hit",
        PcreOptions {
            need_captures: false,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(
        m_lb.find(" bad_hit pre_hit".as_bytes()),
        13,
        16
    ));
    let m_nlb = compile_pcre_with(
        "(?<!bad_)hit",
        PcreOptions {
            need_captures: false,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(
        m_nlb.find("bad_hit ok_hit".as_bytes()),
        11,
        14
    ));
    let m_las = compile_pcre_with(
        "fn (?=\\w+)",
        PcreOptions {
            need_captures: false,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(m_las.find("fn () fn main".as_bytes()), 6, 9));
    let m_nlas = compile_pcre_with(
        "id(?!\\d+)",
        PcreOptions {
            need_captures: false,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(pcre_span_eq(m_nlas.find("id42 id_ok".as_bytes()), 5, 7));
    assert!(compile_pcre("ok(?=)").unwrap().is_match("ok".as_bytes()));
    assert!(!compile_pcre("ok(?!)").unwrap().is_match("ok".as_bytes()));
    // 5. `count_all` handles zero-width assertions, trailing-NL EOF suppression, and `\K`.
    let m_bol = compile_pcre_with(
        "^",
        PcreOptions {
            multi_line: true,
            need_captures: false,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert_eq!(m_bol.count_all("a\nb\n".as_bytes(), true), 2);
    assert_eq!(m_bol.count_all("a\nb\n".as_bytes(), false), 3);
    assert_eq!(!m_bol.has_multiline_match("\n".as_bytes(), false), false);
    let m_k = compile_pcre_with(
        "ab\\Kcd",
        PcreOptions {
            need_captures: false,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert_eq!(m_k.count_all("abcd xx abcd".as_bytes(), true), 2);
}

#[test]
fn v0_1_1_fix_2_5_8_9_pcre2_ucp_word_and_bound_65535_bounds_branch_reset_named_aliases_and_p0_step_budget()
 {
    // Fix 2: PCRE2 UCP `\w` = `L | Mn | N | Pc` (excludes `Mc` spacing mark U+09CB in Bengali `কোন`).
    assert!(pcre_only_semantics("\\w+"));
    assert!(pcre_only_semantics("\\bfoo\\b"));
    assert!(pcre_only_semantics("a++a"));
    assert!(pcre_only_semantics("x{2}"));
    let mw = compile_pcre("\\w+").unwrap();
    let beng = "কোন".as_bytes();
    // `ক` = 0..3, `ো` (Mc, U+09CB) = 3..6, `ন` = 6..9.
    assert!(pcre_span_eq(mw.find_at(beng, 0), 0, 3));
    assert!(pcre_span_eq(mw.find_at(beng, 3), 6, 9));
    assert_eq!(mw.count_all(beng, false), 2);
    let m_posw = compile_pcre("[[:word:]]+").unwrap();
    assert_eq!(m_posw.count_all(beng, false), 2);
    let m_bw = compile_pcre("(?<!\\w)\\w+(?!\\w)").unwrap();
    assert!(pcre_span_eq(m_bw.find_at(beng, 0), 0, 3));
    assert!(pcre_span_eq(m_bw.find_at(beng, 3), 6, 9));
    // Fix 5: bounds > 1024 up to 65535, lazy RepSetLazy, `(x{1000}){1000}`, and chained `{m,n}` refusal.
    let m_10k = compile_pcre("x{10000}").unwrap();
    let xs10k = vec![b'x'; 10000];
    assert!(pcre_span_eq(m_10k.find(&xs10k[..]), 0, 10000));
    assert!(!m_10k.is_match(&(&xs10k[..])[..9999]));
    let m_10k_lazy = compile_pcre("x{1500,10000}?").unwrap();
    assert!(pcre_span_eq(m_10k_lazy.find(&xs10k[..]), 0, 1500));
    let m_10k_lazy_end = compile_pcre("^x{1500,10000}?$").unwrap();
    assert!(pcre_span_eq(m_10k_lazy_end.find(&xs10k[..]), 0, 10000));
    let _ = compile_pcre("x{65535}").unwrap();
    assert!(pcre_refused("x{65536}"));
    assert!(pcre_refused("x{2}{3}"));
    assert!(pcre_refused("x{1000}{1000}"));
    assert!(pcre_refused("x+{2}"));
    let m_grp_1m = compile_pcre_with(
        "(x{1000}){1000}",
        PcreOptions {
            need_captures: false,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(!m_grp_1m.is_match("x".as_bytes()));
    // Fix 8 (A16-P2-2): distinct capture names sharing a branch-reset slot `(?|(?<a>x)|(?<b>y))`.
    let mbr_names = compile_pcre("(?|(?<a>x)|(?<b>y))").unwrap();
    assert_eq!(mbr_names.capture_index("a"), Some(1));
    assert_eq!(mbr_names.capture_index("b"), Some(1));
    let mbr_k = compile_pcre("(?|(?<a>x)|(?<b>y))-\\k<b>-(?P=a)").unwrap();
    assert!(mbr_k.is_match("x-x-x".as_bytes()));
    assert!(mbr_k.is_match("y-y-y".as_bytes()));
    assert!(!mbr_k.is_match("x-y-x".as_bytes()));
    let _ = compile_pcre("(?|(?<a>x)|(?<a>y))").unwrap();
    assert!(pcre_refused("(?|(?<a>x)|(?<b>y))(?<b>z)"));
    assert!(pcre_refused("(?|(?<a>x)|(?<b>y))(?<a>z)"));
    // Fix 9 (CRITICAL P0): >2.2 MB linear & backtracking searches never silently miss, and ReDoS raises MatchLimitExceeded!
    let mut hay_abc = Vec::with_capacity(2_200_001);
    for _i in 0..1_100_000 {
        hay_abc.push(b'a');
        hay_abc.push(b'b');
    }
    hay_abc.push(b'c');
    let m_atom_lin = compile_pcre_with(
        "(?>ab)+c",
        PcreOptions {
            need_captures: false,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(m_atom_lin.try_is_match(&hay_abc[..]).unwrap());
    assert!(pcre_span_eq(
        m_atom_lin.try_find(&hay_abc[..]).unwrap(),
        0,
        2_200_001
    ));
    let m_atom_bt = compile_pcre("(?>ab|cd)+c").unwrap();
    assert!(m_atom_bt.try_is_match(&hay_abc[..]).unwrap());
    assert!(pcre_span_eq(
        m_atom_bt.try_find(&hay_abc[..]).unwrap(),
        0,
        2_200_001
    ));
    let mut hay_ax = vec![b'A'; 1_000_001];
    hay_ax[1_000_000] = b'x';
    let m_la_1m = compile_pcre("[AB](?=x)").unwrap();
    assert!(m_la_1m.try_is_match(&hay_ax[..]).unwrap());
    assert!(pcre_span_eq(
        m_la_1m.try_find(&hay_ax[..]).unwrap(),
        999_999,
        1_000_000
    ));
    // Non-linear backref scan over >1.2 MB resets `steps` per candidate start `pos`!
    let mut hay_bref = Vec::with_capacity(1_200_002);
    for _i in 0..300_000 {
        hay_bref.push(b'A');
        hay_bref.push(b'B');
        hay_bref.push(b'C');
        hay_bref.push(b'D');
    }
    hay_bref.push(b'A');
    hay_bref.push(b'A');
    let m_bref_1m = compile_pcre("([AB])\\1").unwrap();
    assert!(pcre_span_eq(
        m_bref_1m.try_find(&hay_bref[..]).unwrap(),
        1_200_000,
        1_200_002
    ));
    // Catastrophic backtracking at one candidate start `pos` raises `MatchLimitExceeded` explicitly.
    let mut redos = vec![b'a'; 42];
    redos[40] = b'!';
    redos[41] = b'b';
    let m_evil = compile_pcre("(a+)+b").unwrap();
    let mut hit_limit = false;
    match (|| {
        let _ = m_evil.try_is_match(&redos[..])?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            hit_limit = true;
        }
    }
    assert!(hit_limit);
}

#[test]
fn pcre_bare_p_greek_uses_script_extensions_while_p_script_greek_keeps_script() {
    let bare = compile_pcre("\\p{Greek}+").unwrap();
    let explicit = compile_pcre("\\p{Script=Greek}+").unwrap();
    let scx = compile_pcre("\\p{scx=Greek}+").unwrap();
    // U+0342 COMBINING GREEK PERISPOMENI is Inherited by Script, Greek by Script_Extensions.
    assert!(bare.is_match("͂".as_bytes()));
    assert!(scx.is_match("͂".as_bytes()));
    assert!(!explicit.is_match("͂".as_bytes()));
    // U+03B1 GREEK SMALL LETTER ALPHA is Greek by both properties.
    assert!(
        bare.is_match("α".as_bytes())
            && explicit.is_match("α".as_bytes())
            && scx.is_match("α".as_bytes())
    );
    // U+3001 IDEOGRAPHIC COMMA is Common by Script, Han by Script_Extensions.
    let han_bare = compile_pcre("\\p{Han}+").unwrap();
    let han_explicit = compile_pcre("\\p{Script=Han}+").unwrap();
    assert!(han_bare.is_match("、".as_bytes()) && !han_explicit.is_match("、".as_bytes()));
    // \p{Inherited} is `scx=Inherited`: U+0342 names Greek, so it is not Inherited here.
    let inherited = compile_pcre("\\p{Inherited}+").unwrap();
    assert!(!inherited.is_match("͂".as_bytes()));
    assert!(inherited.is_match("̏".as_bytes()));
    // Mixed CJK/emoji/Greek text: only the extension-aware set reaches the combining mark.
    let mixed = compile_pcre("\\p{Greek}+").unwrap();
    assert!(mixed.is_match("漢 😀 ͂ α".as_bytes()));
    assert!(!explicit.is_match("漢 😀 ͂".as_bytes()));
}

#[test]
fn shared_literal_probes_keep_scoped_folds_and_stop_at_a_variable_class() {
    let pat = "(?i:ab){2}Z[0-9]".to_string();
    let lead = extract_lead(&parse_unicode(&pat).unwrap(), false);
    assert_eq!(lead.lit, "ababZ");
    assert!(matches!(
        lead.lead,
        LeadSkip::Fold {
            full: false,
            fmask: 15,
            ..
        }
    ));
    let pc = compile_pcre(&pat).unwrap();
    match &pc.plan.start_scan {
        PcreStartScan::Lit { lit, behind_shift } => {
            assert_eq!(*behind_shift, 0);
            assert_eq!(lit.fmask, 15);
            assert_eq!(from_utf8_lossy(&lit.bytes[..]), lead.lit);
        }
        _ => {
            unreachable!();
        }
    }
    let regular = Matcher::compile(&pat, CompileOptions::default()).unwrap();
    let hay = "..AbAbz1..aBAbZ2".to_string();
    assert!(pcre_span_eq(find(&regular, &hay), 10, 16));
    assert!(pcre_span_eq(pc.find(hay.as_bytes()), 10, 16));
}

#[test]
fn shared_class_edges_preserve_a_fixed_gap_after_a_variable_prefix() {
    let pat = "[a-z]+[0-9]{2}-[0-9]{2}-[0-9]{2}".to_string();
    let regular = Matcher::compile(&pat, CompileOptions::default()).unwrap();
    assert!(matches!(regular.prefilter, Prefilter::Pair { gap: 3, .. }));
    let pc = compile_pcre(&pat).unwrap();
    let hay = "..log12-34-56".to_string();
    assert!(pc.has_buf_prefilter(false));
    assert!(pc.find_buf_candidate_fast(hay.as_bytes(), 0, false) < hay.len());
    assert!(pc.line_passes_prefilter(hay.as_bytes()));
    assert!(pcre_span_eq(find(&regular, &hay), 2, 13));
    assert!(pcre_span_eq(pc.find(hay.as_bytes()), 2, 13));
}

#[test]
fn teddy_and_pcre_admit_every_folded_alternative_and_no_optional_arm_becomes_mandatory() {
    let pat = "(?i)error|warning|fatal|panic|timeout".to_string();
    let regular = Matcher::compile(&pat, CompileOptions::default()).unwrap();
    let pc = compile_pcre(&pat).unwrap();
    assert!(regular.has_teddy() && regular.teddy_is_full());
    assert!(pc.buf_prefilter_needs_scratch());
    let mut sc = pc.scratch();
    let cases: &[String] = &[
        "..ERROR".to_string(),
        "..wArNiNg".to_string(),
        "..Fatal".to_string(),
        "..PANIC".to_string(),
        "..timeOut".to_string(),
    ];
    for i in 0..cases.len() {
        let hay = &cases[i];
        assert_eq!(pc.find_buf_candidate(hay.as_bytes(), 0, false, &mut sc), 2);
        assert!(pcre_span_eq(find(&regular, hay), 2, hay.len()));
        assert!(pcre_span_eq(pc.find(hay.as_bytes()), 2, hay.len()));
    }
    let shared = "(?:abc|ab)d".to_string();
    let both = compile_pcre(&shared).unwrap();
    assert!(pcre_span_eq(
        find(
            &Matcher::compile(&shared, CompileOptions::default()).unwrap(),
            "--abcd"
        ),
        2,
        6
    ));
    assert!(pcre_span_eq(both.find("--abcd".as_bytes()), 2, 6));
    assert!(pcre_span_eq(both.find("--abd".as_bytes()), 2, 5));
    let optional = "(?:alert|)end".to_string();
    assert!(pcre_span_eq(
        find(
            &Matcher::compile(&optional, CompileOptions::default()).unwrap(),
            "..end"
        ),
        2,
        5
    ));
    assert!(pcre_span_eq(
        compile_pcre(&optional).unwrap().find("..end".as_bytes()),
        2,
        5
    ));
}

#[test]
fn lookaround_probes_and_backreferences_never_concatenate_across_consumed_text() {
    let pc = compile_pcre("(?<=ID:)(?!bad)([a-z]+)-\\1(?=!)").unwrap();
    let hay = "xxID:echo-echo!".to_string();
    assert!(pc.has_buf_prefilter(false));
    assert!(pc.find_buf_candidate_fast(hay.as_bytes(), 0, false) < hay.len());
    assert!(pc.line_passes_prefilter(hay.as_bytes()));
    assert!(pcre_span_eq(pc.find(hay.as_bytes()), 5, 14));
    assert!(pc.find("xxID:bad-bad!".as_bytes()).is_none());
    assert!(pc.find("xxID:echo-other!".as_bytes()).is_none());
    // The lookahead reaches farther than the atomic group consumes.
    let ahead = compile_pcre("(?>(?=abc)a)b++c").unwrap();
    assert!(pcre_span_eq(ahead.find("--abc".as_bytes()), 2, 5));
    let folded = "(?i)sketch".to_string();
    assert!(pcre_span_eq(
        find(
            &Matcher::compile(&folded, CompileOptions::default()).unwrap(),
            "..ſKetch"
        ),
        2,
        11
    ));
    assert!(pcre_span_eq(
        compile_pcre(&folded).unwrap().find("..ſKetch".as_bytes()),
        2,
        11
    ));
}

#[test]
fn pcre_discounts_a_lookbehind_only_by_bytes_the_prefix_can_consume() {
    let one = compile_pcre("a(?<=a)").unwrap();
    assert_eq!(one.plan.min_behind_bytes, 0);
    assert!(pcre_span_eq(one.find("a".as_bytes()), 0, 1));
    let two = compile_pcre("b(?<=ab)").unwrap();
    assert_eq!(two.plan.min_behind_bytes, 1);
    assert!(pcre_span_eq(two.find("ab".as_bytes()), 1, 2));
    assert!(pcre_span_eq(
        compile_pcre("(?:a|bb)(?<=a)").unwrap().find("a".as_bytes()),
        0,
        1
    ));
    assert!(pcre_span_eq(
        compile_pcre("(?:a|bb)(?<=bb)")
            .unwrap()
            .find("bb".as_bytes()),
        0,
        2
    ));
    assert!(pcre_span_eq(
        compile_pcre("a?(?<=a)").unwrap().find("a".as_bytes()),
        0,
        1
    ));
    assert!(pcre_span_eq(
        compile_pcre("(?<=xx)y|a").unwrap().find("a".as_bytes()),
        0,
        1
    ));
}

#[test]
fn pcre_aligns_candidates_without_moving_the_search_start_for_g() {
    for pat in &[
        "\\Ga".to_string(),
        "(\\Ga)".to_string(),
        "b|\\Ga".to_string(),
        "(?<=é\\G)a".to_string(),
    ] {
        let m = compile_pcre(pat).unwrap();
        assert!(m.find_at("éa".as_bytes(), 1).is_none());
        assert!(pcre_span_eq(m.find_at("éa".as_bytes(), 2), 2, 3));
    }
    // A different arm can still match at the next scalar boundary.
    assert!(pcre_span_eq(
        compile_pcre("a|\\Gb").unwrap().find_at("éa".as_bytes(), 1),
        2,
        3
    ));
}

#[test]
fn pcre_find_at_and_count_all_step_empty_matches_by_byte_for_rg_p_parity() {
    // rg -P -o -b 'a|' prints 0, 1, 2, 3, 4 (5 matches); byte 2 is inside ß.
    for pat in &[String::new(), "()".to_string(), "a|".to_string()] {
        let m = compile_pcre(pat).unwrap();
        let mut sc = m.scratch();
        for at in 0..5 {
            assert!(pcre_span_eq(m.find_at("xßy".as_bytes(), at), at, at));
            assert!(pcre_span_eq(
                m.try_find_at_scratch("xßy".as_bytes(), at, &mut sc)
                    .unwrap(),
                at,
                at
            ));
        }
        assert_eq!(m.count_all("xßy".as_bytes(), false), 5);
        assert_eq!(m.try_count_all("é中😀".as_bytes(), false).unwrap(), 10);
    }
    assert_eq!(
        compile_pcre("(?=.)")
            .unwrap()
            .count_all("éa".as_bytes(), false),
        2
    );
    assert!(pcre_span_eq(
        compile_pcre("(.)").unwrap().find_at("éa".as_bytes(), 1),
        2,
        3
    ));
    let raw = compile_pcre("(?-u)").unwrap();
    assert!(pcre_span_eq(raw.find_at("é".as_bytes(), 1), 1, 1));
    assert_eq!(raw.count_all("é".as_bytes(), false), 3);
}

#[test]
fn pcre_whole_buffer_candidates_skip_to_cr_and_crlf_line_starts() {
    let literal = compile_pcre("^hit").unwrap();
    assert_eq!(
        literal.find_buf_candidate_fast("xhit\rhit".as_bytes(), 0, true),
        5
    );
    assert_eq!(
        literal.find_buf_candidate_fast("xhit\r\nhit".as_bytes(), 0, true),
        6
    );
    assert_eq!(
        literal.find_buf_candidate_fast("xhit\rhit".as_bytes(), 0, false),
        8
    );
    let pair = compile_pcre("^QZX[0-9]a").unwrap();
    assert!(matches!(
        pair.plan.buf_pf,
        PcreBufPf::Lit2 {
            at_line_start: true,
            ..
        }
    ));
    assert_eq!(
        pair.find_buf_candidate_fast("xQZX1a\rQZX2a".as_bytes(), 0, true),
        7
    );
    let skip = compile_pcre("^[A-Z]").unwrap();
    assert!(matches!(skip.plan.buf_pf, PcreBufPf::StartSkip { .. }));
    assert_eq!(skip.find_buf_candidate_fast("xA\rB".as_bytes(), 0, true), 3);
    let nl = compile_pcre("QZX[0-9]\\n").unwrap();
    match &nl.plan.buf_pf {
        PcreBufPf::Lit2 { req2, .. } => {
            assert!(req2.has_nl);
        }
        _ => {
            unreachable!();
        }
    }
    assert!(!nl.has_buf_prefilter(false));
    assert!(!nl.line_passes_prefilter("QZX1a".as_bytes()));
    let cr = compile_pcre("QZX[0-9]\\r").unwrap();
    assert!(cr.has_buf_prefilter(false));
    assert!(!cr.has_buf_prefilter(true));
}

#[test]
fn pcre_alternation_never_trusts_a_previous_buffer_or_matcher_to_exclude_earlier_hits() {
    let m = compile_pcre("alpha|beta").unwrap();
    let mut sc = m.scratch();
    // Same length and first, middle and last eight bytes. The old hit at 48 still matches.
    let a = "................................................alpha...........".to_string();
    let b = "..........alpha.................................alpha...........".to_string();
    assert!(m.buf_prefilter_needs_scratch());
    assert_eq!(m.find_buf_candidate(a.as_bytes(), 1, false, &mut sc), 48);
    assert_eq!(m.find_buf_candidate(b.as_bytes(), 2, false, &mut sc), 10);
    assert_eq!(
        m.find_buf_candidate("....gamma....".as_bytes(), 1, false, &mut sc),
        13
    );
    let wider = compile_pcre("alpha|beta|gamma").unwrap();
    assert_eq!(
        wider.find_buf_candidate("....gamma....".as_bytes(), 0, false, &mut sc),
        4
    );
    assert_eq!(
        m.find_buf_candidate("....beta....".as_bytes(), 0, false, &mut sc),
        4
    );
    let other = compile_pcre("delta|gamma").unwrap();
    assert_eq!(
        other.find_buf_candidate("....gamma....".as_bytes(), 2, false, &mut sc),
        4
    );
    let mut crossing = pcre_repeat_str(".", 4094);
    crossing.push_str("beta");
    assert_eq!(
        m.find_buf_candidate(crossing.as_bytes(), 0, false, &mut sc),
        4094
    );
}

#[test]
fn pcre_scratch_grows_from_a_linear_literal_to_captures_loops_and_atomic_alternatives() {
    let tiny = compile_pcre("a").unwrap();
    let mut sc = tiny.scratch();
    let big = compile_pcre("((?>a|b)+)(c)\\2").unwrap();
    assert!(big.loop_slots > 0 && big.atom_slots > 0);
    assert!(pcre_span_eq(
        big.find_at_scratch("..abcc".as_bytes(), 0, &mut sc),
        2,
        6
    ));
    assert!(pcre_span_eq(
        tiny.try_find_at_scratch("ba".as_bytes(), 0, &mut sc)
            .unwrap(),
        1,
        2
    ));
    assert!(pcre_span_eq(
        big.try_find_at_scratch("bcc".as_bytes(), 0, &mut sc)
            .unwrap(),
        0,
        3
    ));
}

#[test]
fn pcre_literal_break_detection_follows_octal_escapes_and_class_ranges() {
    assert_eq!(pcre_literal_nl_at("\\012"), Some(0));
    assert_eq!(pcre_literal_cr_at("\\015"), Some(0));
    assert_eq!(pcre_literal_cr_at("[\\012-\\015]"), Some(5));
    assert_eq!(pcre_literal_cr_at("[\\012-\\017]"), Some(5));
    assert!(pcre_literal_nl_at("[^\\012]").is_none());
    assert!(pcre_literal_nl_at("\\0012").is_none());
}

#[test]
fn pcre_u_is_raw_byte_mode_xnn_octal_dot_ranges_and_negated_classes_step_one_byte() {
    let ff = b"\xff";
    let y_diaeresis = b"\xc3\xbf";
    let e_acute = b"\xc3\xa9";
    // `\xff` names the raw byte 0xFF, never U+00FF's UTF-8 spelling `C3 BF`.
    let m_ff = compile_pcre("(?-u)\\xff").unwrap();
    assert!(pcre_span_eq(m_ff.find(ff), 0, 1));
    assert!(m_ff.find(y_diaeresis).is_none());
    // `.` steps one byte under `(?-u)`, so `é` is two matches.
    let m_dot = compile_pcre("(?-u).").unwrap();
    assert!(pcre_span_eq(m_dot.find(e_acute), 0, 1));
    assert!(pcre_span_eq(m_dot.find(ff), 0, 1));
    assert_eq!(m_dot.count_all(e_acute, false), 2);
    // A negated class is every byte but `a`, and a byte range needs no scalar decoding.
    let m_neg = compile_pcre("(?-u)[^a]").unwrap();
    assert!(pcre_span_eq(m_neg.find(e_acute), 0, 1));
    assert!(pcre_span_eq(m_neg.find(ff), 0, 1));
    let m_range = compile_pcre("(?-u)[\\x80-\\xff]+").unwrap();
    assert!(pcre_span_eq(m_range.find(e_acute), 0, 2));
    let m_mid = compile_pcre("(?-u)a.b").unwrap();
    let dot_mid = b"a\xffb";
    assert!(pcre_span_eq(m_mid.find(dot_mid), 0, 3));
    // A greedy byte class backtracks one byte, not one UTF-8 scalar: the run swallows the final
    // `\xff` too, so only a one-byte step back finds the match.
    let m_bt = compile_pcre("(?-u)[^a]*\\xff").unwrap();
    let bt_hay = b"\xff\xffb";
    assert!(pcre_span_eq(m_bt.find(bt_hay), 0, 2));
    // A byte-mode lookbehind reads the byte before the cursor.
    let m_behind = compile_pcre("(?-u)(?<=\\xff)a").unwrap();
    let behind_hay = b"\xffa";
    assert!(pcre_span_eq(m_behind.find(behind_hay), 1, 2));
    // A scoped group is byte-level while the atoms around it stay Unicode.
    let mixed = b"\xff\xc3\xa9";
    let m_scope = compile_pcre("(?-u:\\xff)é").unwrap();
    assert!(pcre_span_eq(m_scope.find(mixed), 0, 3));
    assert!(m_scope.find(y_diaeresis).is_none());
}

#[test]
fn pcre_octal_escapes_are_bytes_under_u_and_refuse_a_value_past_0xff() {
    // `\377` is 0o377 = 255, the raw byte 0xFF; `(?-u)` mode never spells U+00FF there.
    let m_377 = compile_pcre("(?-u)\\377").unwrap();
    let ff = b"\xff";
    let y = b"\xc3\xbf";
    assert!(pcre_span_eq(m_377.find(ff), 0, 1));
    assert!(m_377.find(y).is_none());
    // `\400` is 0o400 = 256: past one byte, refused exactly as `\1`..`\9` refuse it.
    let refused = match (|| {
        let _ = compile_pcre("(?-u)\\400")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { why, .. }) => why == "octal escape value is greater than 0xFF",
    };
    assert!(refused);
    // Without `(?-u)` the same escape still names U+0100.
    assert!(pcre_span_eq(
        compile_pcre("\\400").unwrap().find("Ā".as_bytes()),
        0,
        2
    ));
    // `\0` keeps PCRE2's two-digit tail, so `\0777` is `?` then `7`.
    assert!(pcre_span_eq(
        compile_pcre("(?-u)\\0777").unwrap().find("?7".as_bytes()),
        0,
        2
    ));
}

#[test]
fn pcre_scoped_u_groups_step_align_and_search_by_byte() {
    let e_acute = b"\xc3\xa9";
    // A scoped byte group searches candidate starts at every byte, even inside a UTF-8 scalar.
    assert_eq!(
        compile_pcre("(?-u:.)").unwrap().count_all(e_acute, false),
        2
    );
    assert!(pcre_span_eq(
        compile_pcre("(?-u:\\xa9)").unwrap().find_at(e_acute, 1),
        1,
        2
    ));
    assert!(pcre_span_eq(
        compile_pcre("(?-u:[^\\xc3])").unwrap().find(e_acute),
        1,
        2
    ));
    // A scoped byte class and its backreference count bytes, never decoded scalars.
    let euro = b"\xe2\x82\xac==\x82\xac";
    assert!(pcre_span_eq(
        compile_pcre("(?-u:([\\x80-\\xff]+)==\\1)")
            .unwrap()
            .find(euro),
        1,
        7
    ));
}

#[test]
fn pcre_auto_possessification_never_calls_raw_bytes_and_utf_8_scalars_disjoint() {
    let pairs = b"\xc3\xa9\xc3\xa9";
    // One unit is `\xc3\xa9` either way it is read, so the greedy run must give back one unit
    // for the trailing `.` (0..3) and for the trailing literal (0..4).
    assert!(pcre_span_eq(
        compile_pcre("(?-u)(?:\\xc3\\xa9)+.").unwrap().find(pairs),
        0,
        3
    ));
    assert!(pcre_span_eq(
        compile_pcre("(?-u)(?:\\xc3\\xa9)+\\xc3\\xa9")
            .unwrap()
            .find(pairs),
        0,
        4
    ));
    // A byte-mode `.` and a Unicode `é` overlap: `C3 A9` is both two bytes and one `é`.
    assert!(pcre_span_eq(
        compile_pcre("(?-u:.+)é").unwrap().find(pairs),
        0,
        4
    ));
    assert!(pcre_span_eq(
        compile_pcre(".+(?-u:\\xc3\\xa9)")
            .unwrap()
            .find("aé".as_bytes()),
        0,
        3
    ));
    // A run-anchor gap may not treat the `é` run and the raw byte class as disjoint, either.
    let mixed = b"\xc3\xa9\xff==";
    assert!(pcre_span_eq(
        compile_pcre("[é]+(?-u:[\\xc3\\xa9\\xff])*==")
            .unwrap()
            .find(mixed),
        0,
        5
    ));
}

#[test]
fn pcre_lookbehind_over_raw_bytes_steps_back_by_bytes_not_scalars() {
    // One byte of alternation, matched and refused as a raw byte.
    assert!(pcre_span_eq(
        compile_pcre("(?-u)(?<=\\xff|\\xfe)a")
            .unwrap()
            .find(b"\xffa"),
        1,
        2
    ));
    assert!(
        compile_pcre("(?-u)(?<!\\xff|\\xfe)a")
            .unwrap()
            .find(b"\xffa")
            .is_none()
    );
    // Two bytes of lookbehind are one `é`: a scalar step would walk off the front of the buffer.
    assert!(pcre_span_eq(
        compile_pcre("(?-u)(?<=..)a").unwrap().find("éa".as_bytes()),
        2,
        3
    ));
    // `a?\xa9` is one or two bytes wide, so both byte starts before `b` are candidates.
    assert!(pcre_span_eq(
        compile_pcre("(?-u)(?<=a?\\xa9)b")
            .unwrap()
            .find("éb".as_bytes()),
        2,
        3
    ));
}

#[test]
fn pcre_unicode_i_backreference_over_a_raw_byte_group_folds_to_another_width() {
    // `\1` under `(?i)` need not spell the captured bytes: 'k' (1B) folds to '\u212a' (3B) and
    // '\u212a' (3B) back to 'k' (1B), so a byte-unit lookbehind must accept either width.
    assert!(pcre_span_eq(
        compile_pcre("(k)(?-u:.*)(?i)(?<=\\1(?-u:\\xff))a")
            .unwrap()
            .find(b"k\xe2\x84\xaa\xffa"),
        0,
        6
    ));
    let hay = b"\xe2\x84\xaak\xffa";
    let wide = "(K)(?-u:.*)(?i)(?<=\\1(?-u:\\xff))a".to_string();
    assert!(pcre_span_eq(compile_pcre(&wide).unwrap().find(hay), 0, 6));
    let negated = "(K)(?-u:.*)(?i)(?<!\\1(?-u:\\xff))a".to_string();
    assert!(compile_pcre(&negated).unwrap().find(hay).is_none());
    // A raw two-byte capture '\u017f' folds to the one byte 's', so the byte-unit lookbehind must
    // admit a one-byte \1 where the capture took two.
    assert!(pcre_span_eq(
        compile_pcre("(?i)(?<=(?-u:(..))\\1)a")
            .unwrap()
            .find(b"\xc5\xbfsa"),
        3,
        4
    ));
    // The same fold floors the minimum span, so the prefilter cannot demand six bytes here.
    assert!(pcre_span_eq(
        compile_pcre("(?-u:(...))(?i:\\1)")
            .unwrap()
            .find(b"\xe2\x84\xaak"),
        0,
        4
    ));
}

#[test]
fn pcre_h_and_v_are_every_byte_but_their_class_under_u() {
    let ff = b"\xff";
    assert!(pcre_span_eq(
        compile_pcre("(?-u)\\H").unwrap().find(ff),
        0,
        1
    ));
    assert!(pcre_span_eq(
        compile_pcre("(?-u)\\V").unwrap().find(ff),
        0,
        1
    ));
    assert_eq!(
        compile_pcre("(?-u)\\H")
            .unwrap()
            .count_all("é".as_bytes(), false),
        2
    );
    assert!(pcre_span_eq(
        compile_pcre("(?-u)[\\H\\xff]+\\xff\\xff")
            .unwrap()
            .find(b"\xff\xff\xff"),
        0,
        3
    ));
}

#[test]
fn pcre_in_class_octal_and_braced_hex_are_raw_bytes_under_u() {
    let ff = b"\xff";
    let y_diaeresis = b"\xc3\xbf";
    assert!(pcre_span_eq(
        compile_pcre("(?-u)[\\377]").unwrap().find(ff),
        0,
        1
    ));
    assert!(
        compile_pcre("(?-u)[\\377]")
            .unwrap()
            .find(y_diaeresis)
            .is_none()
    );
    assert!(pcre_refused("(?-u)[\\400]"));
    assert!(pcre_span_eq(
        compile_pcre("(?-u)\\x{ff}").unwrap().find(ff),
        0,
        1
    ));
    assert!(
        compile_pcre("(?-u)\\x{ff}")
            .unwrap()
            .find(y_diaeresis)
            .is_none()
    );
    assert!(pcre_refused("(?-u)\\x{100}"));
}

#[test]
fn pcre_instruction_budget_bounds_a_run_that_takes_almost_no_backtracking_steps() {
    // 2000 zero-width `(?=a)` assertions before each byte cost 2000 instructions per input byte
    // while charging one choice step for the loop, so `PCRE_INSN_BUDGET` alone refuses it.
    let m = compile_pcre("^(?:(?=a){2000}a)+$").unwrap();
    let hay = pcre_repeat_str("a", 20_000);
    let mut sc = m.scratch();
    assert!(m.find_at_scratch(hay.as_bytes(), 0, &mut sc).is_none());
    assert!(sc.budget_exceeded());
    // The instruction budget stopped this attempt: the step budget is far from spent.
    assert!(sc.insns >= PCRE_INSN_BUDGET);
    assert!(sc.steps < PCRE_STEP_BUDGET);
}

#[test]
fn pcre_refuses_a_trail_of_repeated_zero_width_captures_on_the_trail_cap_not_on_memory() {
    // 500 empty groups trail about a thousand undo records per loop iteration, one per input
    // byte, so a few thousand iterations would grow the trail past its cap.
    let mut groups = String::new();
    for _i in 0..500 {
        groups.push_str("()");
    }
    let pattern = format!("^(?:{groups}a)*$");
    let m = compile_pcre(&pattern).unwrap();
    let hay = pcre_repeat_str("a", 4096);
    let mut sc = m.scratch();
    assert!(m.find_at_scratch(hay.as_bytes(), 0, &mut sc).is_none());
    assert!(sc.budget_exceeded());
    // Neither work budget is spent, so `PCRE_MAX_TRAIL` is what refused this attempt.
    assert!(sc.insns < PCRE_INSN_BUDGET);
    assert!(sc.steps < PCRE_STEP_BUDGET);
    let refused = match (|| {
        let _ = m.try_find(hay.as_bytes())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => true,
    };
    assert!(refused);
    // A short input still matches, and the same scratch starts a fresh budget.
    assert!(pcre_span_eq(
        m.find_at_scratch("aa".as_bytes(), 0, &mut sc),
        0,
        2
    ));
    assert!(!sc.budget_exceeded());
    // Every instruction the VM executes is charged, so a match costs more than zero work.
    assert!(sc.insns > 0 && sc.steps > 0);
}

#[test]
fn pcre_x_joins_a_unicode_16_indic_conjunct_uax_29_gb9c() {
    let m = compile_pcre("^\\X$").unwrap();
    // क + virama + ष is consonant, linker, consonant: one extended grapheme cluster.
    assert!(m.is_match("क्ष".as_bytes()));
    // Without the linker the second consonant starts a new cluster...
    assert!(!m.is_match("कष".as_bytes()));
    // ...and so does a consonant after the conjunct has closed.
    assert!(!m.is_match("क्षष".as_bytes()));
    // A linker before any consonant joins nothing.
    assert!(!m.is_match("्ष".as_bytes()));
    // Extenders may sit between the consonants as long as a linker follows.
    assert!(m.is_match("क्́́ष".as_bytes()));
    // The clusters `\X` already read are unchanged.
    assert!(m.is_match("é".as_bytes()));
    assert!(m.is_match("👨‍👩".as_bytes()));
    assert!(m.is_match("\r\n".as_bytes()));
}

#[test]
fn pcre_refuses_escaped_assertions_at_the_ast_node_limit() {
    let mut pat = pcre_repeat_str("\\A", PCRE_MAX_NODES);
    pat.push_str("\\b");
    let refused = match (|| {
        let _ = compile_pcre(&pat)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, why, .. }) => {
            from == PCRE_MAX_NODES * 2 && why == "pattern exceeds the 16384 AST node budget"
        }
    };
    assert!(refused);
}

#[test]
fn pcre_i_backref_byte_width_saturation_does_not_overflow_on_a_saturated_linear_chain() {
    // 20 linear repeat levels (10^21 > u64::MAX) saturate bw.min in O(20) calls without hanging.
    let mut pre = "((?-u:.{10}))".to_string();
    for g in 1..21 {
        pre.push_str(&format!("(\\{g}{{10}})"));
    }
    let mut p1 = pre.clone();
    p1.push_str("(?i:\\21)");
    let m1 = compile_pcre(&p1).unwrap();
    assert!(!m1.is_match("x".as_bytes()));
    // Lookbehind evaluates its body's byte width even under {0}, saturating cleanly and
    // refusing the unbounded body instead of trapping on u64 overflow.
    let mut p2 = pre;
    p2.push_str("(?<=(?-u:\\xff)(?i:\\21){0})a");
    let refused = match (|| {
        let _ = compile_pcre(&p2)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    };
    assert!(refused);
}

#[test]
fn pcre_x_keeps_uax_29_gb11_exact_across_zwj_repeats_and_post_zwj_extend() {
    let clusters = compile_pcre("\\X").unwrap();
    // GB11 is `ExtPict Extend* ZWJ` exactly, so a second ZWJ ends the chain and starts a cluster.
    assert_eq!(clusters.count_all("👨‍‍👩".as_bytes(), false), 2);
    // An Extend after the ZWJ breaks the chain as well.
    assert_eq!(clusters.count_all("👨‍̀‍👩".as_bytes(), false), 2);
    // A whole ZWJ family still reads as one cluster.
    assert_eq!(clusters.count_all("👨‍👩‍👧".as_bytes(), false), 1);
    // Two emoji with no ZWJ are two clusters, and CR LF stays one cluster.
    assert_eq!(clusters.count_all("👨👩".as_bytes(), false), 2);
    assert_eq!(clusters.count_all("\r\n".as_bytes(), false), 1);
    assert!(pcre_span_eq(clusters.find("👨‍👩".as_bytes()), 0, 11));
    assert!(pcre_span_eq(clusters.find("é".as_bytes()), 0, 2));
    // `(?-u)\X` is raw bytes: each byte, `0x80..=0xFF` included, is one cluster, but CR LF is one.
    let raw = compile_pcre("(?-u)\\X").unwrap();
    assert!(pcre_span_eq(raw.find(b"\x80"), 0, 1));
    assert!(pcre_span_eq(raw.find(b"\xc3\xa9"), 0, 1));
    assert!(pcre_span_eq(raw.find(b"\r\n"), 0, 2));
    assert_eq!(raw.count_all(b"\r\n\x80", false), 2);
}

#[test]
fn pcre_run_anchor_drops_a_gap_set_that_holds_the_literal_s_first_byte() {
    // `[^a]*` holds `=`, so the byte before a `=` hit does not end the `a+` run, and a literal
    // window would try all 2000 run starts for every one of 2000 `=`s.
    let mut hay = pcre_repeat_str("a", 2000);
    hay.push_str(&pcre_repeat_str("=", 2000));
    hay.push_str("!");
    let m = compile_pcre("(a+)[^a]*=\\1z").unwrap();
    assert!(!m.plan.anchor.use_lit);
    assert!(!m.try_is_match(hay.as_bytes()).unwrap());
}

#[test]
fn pcre_grapheme_loop_with_no_run_anchor_is_bounded_by_the_search_wide_ceiling() {
    // `\X+!` re-reads the whole suffix at every start, so the sum of thousands of starts is what
    // has to stop it: no single start offset spends more than its own budget.
    let hay = pcre_repeat_str("a", 20_000);
    let m = compile_pcre("\\X+!").unwrap();
    assert!(!m.is_linear && !m.plan.anchor.ok);
    let mut hit = false;
    match (|| {
        let _ = m.try_is_match(hay.as_bytes())?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            hit = true;
        }
    }
    assert!(hit);
}

#[test]
fn pcre_search_wide_budget_refuses_backtracking_that_repeats_at_every_start() {
    // Every `a` run fails inside its own step budget, so only the sum over thousands of starts
    // shows how super-linear `(?:a|aa)+$` is.
    let mut block = pcre_repeat_str("a", 22);
    block.push_str("!");
    let mut hay = String::new();
    for _i in 0..1000 {
        hay.push_str(&block);
    }
    let m = compile_pcre("(?:a|aa)+$").unwrap();
    let mut hit = false;
    match (|| {
        let _ = m.try_is_match(hay.as_bytes())?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            hit = true;
        }
    }
    assert!(hit);
}

#[test]
fn pcre_x_charges_the_work_budget_inside_one_huge_cluster() {
    // `a` plus 50k combining marks is a single cluster, so `(?=\X)` at every position rescans the
    // whole tail: about 1.25e9 UCD lookups, none of which any single start offset's budget sees.
    let mut hay = "a".to_string();
    hay.push_str(&pcre_repeat_str("̀", 50_000));
    let m = compile_pcre("^(?:.(?=\\X))+z").unwrap();
    let mut hit = false;
    match (|| {
        let _ = m.try_is_match(hay.as_bytes())?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            hit = true;
        }
    }
    assert!(hit);
}

#[test]
fn pcre_backreference_compares_charge_the_work_budget() {
    // `\1` grows to 4000 bytes and `(?=\1)a` compares it again from every start of the run: about
    // 2.7e9 byte compares that fit inside no single start offset's step budget.
    let hay = pcre_repeat_str("a", 4000);
    let m = compile_pcre("^(a+)(?:(?=\\1)a)+z").unwrap();
    let mut hit = false;
    match (|| {
        let _ = m.try_is_match(hay.as_bytes())?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            hit = true;
        }
    }
    assert!(hit);
}

#[test]
fn pcre_lazy_repetition_charges_the_work_budget_for_its_lower_bound() {
    // Inside a lookahead, `a{65535,}?` scans 65535 units before it gives one back, at every start.
    let hay = pcre_repeat_str("a", 80_000);
    let m = compile_pcre("^(?:(?=a{65535,}?)a)+z").unwrap();
    let mut hit = false;
    match (|| {
        let _ = m.try_is_match(hay.as_bytes())?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            hit = true;
        }
    }
    assert!(hit);
}

#[test]
fn pcre_linear_search_reads_only_a_literal_anchor_s_windows() {
    // `\w+!` and `[AEIOU]+!` anchor on `!`, so a haystack without one costs one literal scan
    // instead of a full run scan at every start: 2e10 units otherwise.
    let words = pcre_repeat_str("a", 200_000);
    let word_m = compile_pcre("\\w+!").unwrap();
    assert!(word_m.is_linear && word_m.plan.anchor.use_lit);
    assert!(!word_m.try_is_match(words.as_bytes()).unwrap());
    // Every `A` here starts a run the anchor's `[AEIOU]+` accepts, so the haystack really
    // reaches the literal scan for `!` and computes the anchor miss instead of the start mask
    // rejecting each byte.
    let vowels = pcre_repeat_str("AEIOU", 200_000);
    let vowel_m = compile_pcre("[AEIOU]+!").unwrap();
    assert!(vowel_m.is_linear && vowel_m.plan.anchor.use_lit);
    assert_eq!(vowels.len(), 1_000_000);
    assert!(!vowel_m.try_is_match(vowels.as_bytes()).unwrap());
}

#[test]
fn pcre_x_keeps_the_u_scope_it_was_parsed_in_not_the_flags_left_at_the_end() {
    // A Unicode `\X` joins the combining mark; the scoped `(?-u)` literal after it is one byte.
    let mixed = compile_pcre("\\X(?-u)a").unwrap();
    assert!(pcre_span_eq(mixed.find("éa".as_bytes()), 0, 4));
    // An ill-formed lead byte is no cluster at all, so no start of `\x80a` matches.
    assert!(mixed.find(b"\x80a").is_none());
    // A raw-mode `\X` steps one byte, and the following `(?u)` atom reads scalars again.
    let raw_then_atom = compile_pcre("(?-u)\\X(?u)a").unwrap();
    assert!(pcre_span_eq(raw_then_atom.find(b"\x80a"), 0, 2));
    let raw_then_cluster = compile_pcre("(?-u)\\X(?u)\\X").unwrap();
    assert!(pcre_span_eq(raw_then_cluster.find(b"\x80\xc3\xa9"), 0, 3));
    // `(?-u:\X)` names only raw bytes, so a candidate start exists at every byte: the interior
    // byte of `é` is a real match at offset 1 instead of being aligned past.
    let raw = compile_pcre("(?-u:\\X)").unwrap();
    assert!(!raw.unicode);
    assert!(pcre_span_eq(raw.find(b"\x80"), 0, 1));
    assert_eq!(raw.count_all(b"\xc3\xa9", false), 2);
    assert!(pcre_span_eq(raw.find_at(b"\xc3\xa9", 1), 1, 2));
}

#[test]
fn pcre_linear_anchor_windows_cover_direct_hits_gap_hits_and_a_requested_floor() {
    // Direct window: the literal `!` closes the `\w+` run.
    let direct = compile_pcre("\\w+!").unwrap();
    assert!(direct.is_linear && direct.plan.anchor.use_lit && !direct.plan.anchor.has_gap);
    assert!(pcre_span_eq(direct.find("abc!".as_bytes()), 0, 4));
    // A requested floor clamps the window start, so the run is entered at byte 2.
    assert!(pcre_span_eq(direct.find_at("abc!".as_bytes(), 2), 2, 4));
    // The second literal hit matches only after the first hit's window fails (`(?=z)` is zero-width).
    let second = compile_pcre("\\w+!(?=z)").unwrap();
    assert!(second.is_linear && second.plan.anchor.use_lit);
    assert!(pcre_span_eq(second.find("abc!x def!z".as_bytes()), 6, 10));
    // Gap window: possessive `[^a=]*+` sits between the `a++` run and the `=z` literal.
    let gap = compile_pcre("a++[^a=]*+=z").unwrap();
    assert!(gap.is_linear && gap.plan.anchor.use_lit && gap.plan.anchor.has_gap);
    assert!(pcre_span_eq(gap.find("aaabbb=z".as_bytes()), 0, 8));
}

#[test]
fn pcre_linear_run_skip_leaves_a_failed_x_run_and_matches_in_the_next_one() {
    // Every start inside an `a` run ends at the same `[bc]` check, so the run-end skip jumps the
    // whole run whenever its end holds no `b`/`c`.
    let m = compile_pcre("a+[bc]").unwrap();
    assert!(m.is_linear && m.plan.anchor.ok && m.plan.anchor.run_skip_ok && !m.plan.anchor.use_lit);
    assert!(pcre_span_eq(m.find("aaaaXaaaab".as_bytes()), 5, 10));
    // A run that reaches EOF cannot be followed by `[bc]` at all.
    assert!(m.find("aaaaXaaaa".as_bytes()).is_none());
}

#[test]
fn pcre_charges_repeat_scans_outside_backtracking_so_multi_start_repeats_cannot_rescan_free() {
    // `\w{65534,65535}?x` scans 65534 units at every start before any choice is pushed, and
    // never finds its `x`, so the scanned units themselves must pay into the search-wide
    // instruction ceiling instead of rescanning the haystack for free.
    let lazy_reps = compile_pcre("\\w{65534,65535}?x").unwrap();
    let hay = pcre_repeat_str("a", 200_000);
    let mut hit_lazy = false;
    match (|| {
        let _ = lazy_reps.try_is_match(hay.as_bytes())?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            hit_lazy = true;
        }
    }
    assert!(hit_lazy);
    // A possessive run gives nothing back, so every start rescans the whole run for no steps.
    let poss = compile_pcre("a++(?:b|c)").unwrap();
    let mut hit_poss = false;
    match (|| {
        let _ = poss.try_is_match(hay.as_bytes())?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            hit_poss = true;
        }
    }
    assert!(hit_poss);
}

#[test]
fn pcre_linear_work_budget_stops_quadratic_multi_start_run_scans() {
    // `\w+!$` is linear, so every start offset costs one whole run scan: only the register work
    // budget inside `pcre_run_linear` can stop the sum over 200k starts.
    let end_anchor = compile_pcre("\\w+!$").unwrap();
    assert!(end_anchor.is_linear);
    let mut hay_end = pcre_repeat_str("a", 200_000);
    hay_end.push_str("!x");
    let mut hit_end = false;
    match (|| {
        let _ = end_anchor.try_is_match(hay_end.as_bytes())?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            hit_end = true;
        }
    }
    assert!(hit_end);
    // `a++b++c` is linear too, and every `b` sits inside `follow_mask`, so no run-end skip helps.
    let three = compile_pcre("a++b++c").unwrap();
    assert!(three.is_linear);
    let mut hay_three = pcre_repeat_str("a", 100_000);
    hay_three.push_str(&pcre_repeat_str("b", 100_000));
    let mut hit_three = false;
    match (|| {
        let _ = three.try_is_match(hay_three.as_bytes())?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            hit_three = true;
        }
    }
    assert!(hit_three);
}

#[test]
fn pcre_wide_alternation_over_megabytes_never_false_refuses_on_the_search_ceiling() {
    // A literal-anchored 12-way alternation over 1.2 MB: the mandatory `z` is absent, so one
    // literal scan proves the miss.
    let anchored = compile_pcre("(?:aa|bb|cc|dd|ee|ff|gg|hh|ii|jj|kk|ll)z").unwrap();
    let hay = pcre_repeat_str("xy", 600_000);
    assert!(!anchored.try_is_match(hay.as_bytes()).unwrap());
    // With no mandatory literal the alternation is tested against a linear-time mask at every
    // offset, and the per-byte step and instruction grants must still cover every start.
    let wide = compile_pcre("(?:aa|bb|cc|dd|ee|ff|gg|hh|ii|jj|kk|ll)").unwrap();
    assert!(!wide.try_is_match(hay.as_bytes()).unwrap());
}

#[test]
fn pcre_lazy_repetition_with_a_zero_minimum_runs_inside_a_live_backtracking_attempt() {
    // A greedy `\w+` pushes a choice before `.*?` runs, and a lookahead runs its body at
    // `depth > 0`, so `.*?`, `a*?` and `a??` all execute in backtracking mode with `min == 0`.
    // Their scan cap is then legitimately zero, which must never be read as a spent step budget.
    let backref = compile_pcre("(\\w+).*?\\1").unwrap();
    assert!(pcre_span_eq(
        backref.try_find("abxxab".as_bytes()).unwrap(),
        0,
        6
    ));
    let look = compile_pcre("(?=.*?a)b").unwrap();
    assert!(pcre_span_eq(look.try_find("ba".as_bytes()).unwrap(), 0, 1));
    let alt = compile_pcre("(?:x|a*?b|y)").unwrap();
    assert!(pcre_span_eq(alt.try_find("ab".as_bytes()).unwrap(), 0, 2));
}

#[test]
fn pcre_run_end_skip_stays_linear_when_the_byte_after_a_run_admits_the_next_atom() {
    // `[cd]` accepts the `c` that ends a 200k-long `[aA]` run, so the run gives no skip. The
    // `skip_checked` watermark remembers that run end, so every later start inside the same run
    // answers without rescanning it: `O(hay.len)` instead of `O(hay.len²)`.
    let mut hay = pcre_repeat_str("a", 200_000);
    hay.push_str("c");
    let fixed = compile_pcre("[aA]{2}[cd][yz]").unwrap();
    assert!(fixed.plan.anchor.ok && fixed.plan.anchor.run_skip_ok);
    assert!(!fixed.try_is_match(hay.as_bytes()).unwrap());
    let bounded = compile_pcre("[aA]{2,10}[cd][yz]").unwrap();
    assert!(!bounded.try_is_match(hay.as_bytes()).unwrap());
    let alternated = compile_pcre("[aA]{2}[cd](?:y|z)").unwrap();
    assert!(!alternated.try_is_match(hay.as_bytes()).unwrap());
    // The run-end skip also proves that a run reaching EOF cannot be followed by `[bc]` at all.
    let run_only = pcre_repeat_str("a", 200_000);
    let plain = compile_pcre("a+[bc]").unwrap();
    assert!(!plain.try_is_match(run_only.as_bytes()).unwrap());
}

#[test]
fn pcre_unicode_case_folded_backref_to_a_raw_u_x_group_counts_its_bytes() {
    // Group 1 is three raw bytes (U+212A KELVIN SIGN) and `(?i:\1)` matches a plain `k`, so the
    // pattern needs 3 bytes plus the backref's own floor: a 4-byte haystack must not be refused.
    let kelvin = compile_pcre("(?-u:(\\X\\X\\X))(?i:\\1)").unwrap();
    assert!(pcre_span_eq(kelvin.find(b"\xe2\x84\xaak"), 0, 4));
    // `(?-u:\X\X)` captures the two bytes of U+017F (LATIN SMALL LETTER LONG S), then `(?i)\1`
    // matches the plain `s` that follows it.
    let long_s = compile_pcre("((?-u:\\X\\X))(?i)\\1").unwrap();
    assert!(pcre_span_eq(long_s.find("ſs".as_bytes()), 0, 3));
}

#[test]
fn pcre_64_arm_alternation_entering_the_vm_at_every_byte_never_false_refuses() {
    // Every arm starts with `a`, so every byte of a 1.2 MB haystack passes the start mask and
    // enters the backtracking VM (about 150M steps) while the mandatory `z` is absent. The
    // per-byte step and instruction grants scale with the program width, so this is a plain miss.
    let alphabet = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_=".to_string();
    let mut arms = "(?:".to_string();
    for i in 0..64 {
        if i > 0 {
            arms.push_str("|");
        }
        arms.push_str("a");
        arms.push_str(&alphabet[i..i + 1]);
    }
    arms.push_str(")z");
    let wide = compile_pcre(&arms).unwrap();
    assert!(!wide.is_linear);
    let hay = pcre_repeat_str("a", 1_200_000);
    assert!(!wide.try_is_match(hay.as_bytes()).unwrap());
}

#[test]
fn pcre_option_absence_sentinels_distinguish_some_0_from_none() {
    // Empty capture at byte 0 (`Some(0)`) must match `\1`, while an unparticipating group (`None`) misses.
    let cap_zero = compile_pcre("(?:()|(z))a\\1").unwrap();
    let Some(caps) = cap_zero.captures_at(b"a", 0) else {
        unreachable!();
        return;
    };
    assert!(pcre_span_eq(caps[0], 0, 1));
    assert!(pcre_span_eq(caps[1], 0, 0));
    assert!(caps[2].is_none());
    let cap_unset = compile_pcre("(z)?a\\1").unwrap();
    assert!(cap_unset.find(b"a").is_none());
    assert!(pcre_span_eq(cap_unset.find(b"zaz"), 0, 3));
    // Reuse one PcreScratch across a match setting group 1 at offset 0, a miss where a stale
    // `Some(0)` would let `\1` spuriously match `"za"`, and a match leaving group 1 unset.
    let cap_reuse = compile_pcre("^(?:()|(z))a(?:\\1|z)").unwrap();
    let mut sc = cap_reuse.scratch();
    assert!(pcre_span_eq(
        cap_reuse.find_at_scratch(b"a", 0, &mut sc),
        0,
        1
    ));
    assert!(pcre_span_eq(pcre_cap_span(&sc, 1), 0, 0));
    assert!(pcre_cap_span(&sc, 2).is_none());
    assert!(cap_reuse.find_at_scratch(b"za", 0, &mut sc).is_none());
    assert!(pcre_span_eq(
        cap_reuse.find_at_scratch(b"zaz", 0, &mut sc),
        0,
        3
    ));
    assert!(pcre_cap_span(&sc, 1).is_none());
    assert!(pcre_span_eq(pcre_cap_span(&sc, 2), 0, 1));
    // Zero-width match at byte 0 and `\K` leaving the start at byte 0 record `Some(0)`, never `None`.
    assert!(pcre_span_eq(
        compile_pcre("(?=a)").unwrap().find(b"a"),
        0,
        0
    ));
    assert!(pcre_span_eq(
        compile_pcre("\\K(?=a)").unwrap().find(b"a"),
        0,
        0
    ));
    // Loop-guard slots at byte 0 (`Some(0)`) break zero-width repetition without conflating with unset.
    assert!(pcre_span_eq(
        compile_pcre("(|a)*").unwrap().find(b"a"),
        0,
        0
    ));
    assert!(pcre_span_eq(
        compile_pcre("(?:a*)*b").unwrap().find(b"b"),
        0,
        1
    ));
    let Some(zw_caps) = compile_pcre("((?:))*").unwrap().captures_at(b"a", 0) else {
        unreachable!();
        return;
    };
    assert!(pcre_span_eq(zw_caps[0], 0, 0));
    assert!(pcre_span_eq(zw_caps[1], 0, 0));
    // Lookbehind target offset `Some(0)` must stop at byte 0 rather than scanning forward into `"a"`.
    assert!(pcre_span_eq(
        compile_pcre("(?<=)a").unwrap().find(b"a"),
        0,
        1
    ));
    assert!(pcre_span_eq(
        compile_pcre("(?<=^)a").unwrap().find(b"a"),
        0,
        1
    ));
    assert!(compile_pcre("(?<!^)a").unwrap().find(b"a").is_none());
    let Some(lb_caps) = compile_pcre("(?<=(a?))a").unwrap().captures_at(b"a", 0) else {
        unreachable!();
        return;
    };
    assert!(pcre_span_eq(lb_caps[0], 0, 1));
    assert!(pcre_span_eq(lb_caps[1], 0, 0));
    // Lazy `PcreChoice.back_min`: unbounded (`None`) and bounded spans pinned when exceeding `max`.
    assert!(pcre_span_eq(
        compile_pcre("a*?b").unwrap().find(b"aaab"),
        0,
        4
    ));
    assert!(pcre_span_eq(
        compile_pcre("a{1,1}?b").unwrap().find(b"ab"),
        0,
        2
    ));
    assert!(pcre_span_eq(
        compile_pcre("a{1,1}?b").unwrap().find(b"aab"),
        1,
        3
    ));
    assert!(pcre_span_eq(
        compile_pcre("a{0,0}?b").unwrap().find(b"b"),
        0,
        1
    ));
    assert!(pcre_span_eq(
        compile_pcre("a{0,0}?b").unwrap().find(b"ab"),
        1,
        2
    ));
    assert!(pcre_span_eq(
        compile_pcre("a{1,2}?b").unwrap().find(b"aab"),
        0,
        3
    ));
    assert!(pcre_span_eq(
        compile_pcre("a{1,2}?b").unwrap().find(b"aaab"),
        1,
        4
    ));
    assert!(compile_pcre("^a{1,2}?b").unwrap().find(b"aaab").is_none());
    // Branch reset records group body into `Option<u64>` cleanly for width checks and backrefs.
    assert!(pcre_span_eq(
        compile_pcre("(?<=(?|(a)|(bb)))x").unwrap().find(b"ax"),
        1,
        2
    ));
    assert!(pcre_span_eq(
        compile_pcre("(?<=(?|(a)|(bb)))x").unwrap().find(b"bbx"),
        2,
        3
    ));
    assert!(pcre_refused("(?<=(a\\1))x"));
}

#[test]
fn pcre_exact_literal_matcher_agrees_with_shared_lead_exact_eq_across_lengths() {
    assert!(pcre_exact_holds(b"", 0, b""));
    assert!(!pcre_exact_holds(b"", 1, b""));
    let hay = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let lens: [usize; 12] = [0, 1, 2, 3, 4, 7, 8, 15, 16, 17, 24, 32];
    for i in 0..12 {
        let n = lens[i];
        let needle = &hay[..n];
        assert!(pcre_exact_holds(hay, 0, needle));
        assert!(!pcre_exact_holds(hay, hay.len() + 1, needle));
        if n > 0 {
            assert!(!pcre_exact_holds(hay, 1, needle));
            assert!(pcre_exact_holds(hay, hay.len() - n, &hay[hay.len() - n..]));
            assert!(!pcre_exact_holds(hay, hay.len() - n + 1, needle));
            // Past-end bound with all `n - 1` prefix bytes matching.
            assert!(!pcre_exact_holds(&hay[..n - 1], 0, needle));
            // Mismatch only at final byte `n - 1` (and middle byte `n / 2` for `n >= 3`).
            let mut bad_last = Vec::with_capacity(n);
            for k in 0..n {
                bad_last.push(needle[k]);
            }
            bad_last[n - 1] = needle[n - 1] ^ 1;
            assert!(!pcre_exact_holds(hay, 0, &bad_last[..]));
            if n >= 3 {
                let mut bad_mid = Vec::with_capacity(n);
                for k in 0..n {
                    bad_mid.push(needle[k]);
                }
                let mid = n / 2;
                bad_mid[mid] = needle[mid] ^ 1;
                assert!(!pcre_exact_holds(hay, 0, &bad_mid[..]));
            }
        } else {
            assert!(pcre_exact_holds(hay, hay.len(), needle));
        }
    }
    // Prefilter masked literal append/equality and combined behind+prefix extraction.
    let m = compile_pcre("(?<=struct )(?i)alpha(?=\\s)").unwrap();
    assert!(pcre_span_eq(m.find(b"xx struct AlPhA "), 10, 15));
}

#[test]
fn pcre_count_accumulates_backtracking_budget_across_matches_without_resetting() {
    let m = compile_pcre("(?:a+)+b|x").unwrap();
    let one = b"aaaaaaaaaaax";
    let two = b"aaaaaaaaaaaxaaaaaaaaaaax";
    let mut sc1 = m.scratch();
    let mut sc2 = m.scratch();
    assert_eq!(pcre_count(&m, one, false, &mut sc1), 1);
    assert_eq!(pcre_count(&m, two, false, &mut sc2), 2);
    assert!(sc2.total_steps > sc1.total_steps);
    assert!(sc2.total_steps > sc1.total_steps + (sc1.total_steps / 2));
}

#[test]
fn pinned_unicode_pat_word_includes_mn_and_pc_when_pcre_mode_is_enabled() {
    let raw = "0301 ; Mn\n203F ; Pc\n0041 ; Lu\n".to_string();
    let mut gb: Vec<u8> = Vec::new();
    for i in 0..raw.len() {
        gb.push(raw.as_bytes()[i]);
    }
    let u = Unicode {
        general: gb,
        properties: Vec::new(),
        folding: Vec::new(),
    };
    let mut p_pcre = pat_parser("\\w", false);
    p_pcre.pcre_mode = true;
    let s_pcre = pat_word(&mut p_pcre, &u).unwrap();
    let mut has_a = false;
    let mut has_mn = false;
    let mut has_pc = false;
    for i in 0..s_pcre.ranges.len() {
        let r = s_pcre.ranges[i];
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
    let mut p_def = pat_parser("\\w", false);
    let s_def = pat_word(&mut p_def, &u).unwrap();
    let mut def_has_mn = false;
    let mut def_has_pc = false;
    for i in 0..s_def.ranges.len() {
        let r = s_def.ranges[i];
        if r.lo <= 0x0301 && 0x0301 < r.hi {
            def_has_mn = true;
        }
        if r.lo <= 0x203F && 0x203F < r.hi {
            def_has_pc = true;
        }
    }
    assert!(!def_has_mn && !def_has_pc);
}

pub(crate) fn pcre_parsed_nul_at(pattern: &str) -> Result<Option<usize>, Refused> {
    let mut p = pat_parser(pattern, true);
    p.budget = BudgetMode::Runtime;
    p.pcre_mode = true;
    let mut ast = pcre_ast_new();
    let _ = pat_tree(&mut p, &empty_unicode(), &mut ast)?;
    Ok(p.literal_nul_at)
}

#[test]
fn pcre_in_class_octal_nul_records_literal_nul_at() {
    assert_eq!(pcre_parsed_nul_at("[\\0]").unwrap(), Some(1));
    assert_eq!(pcre_parsed_nul_at("[\\000]").unwrap(), Some(1));
    assert_eq!(pcre_parsed_nul_at("a[\\0]").unwrap(), Some(2));
    assert!(pcre_parsed_nul_at("[a\\0]").unwrap().is_none());
    assert!(pcre_parsed_nul_at("[^\\0]").unwrap().is_none());
    assert!(pcre_parsed_nul_at("[\\0-\\1]").unwrap().is_none());
    assert!(pcre_parsed_nul_at("[\\012]").unwrap().is_none());
    assert!(pcre_parsed_nul_at("[\\0001]").unwrap().is_none());
}

#[test]
fn pcre_linear_anchor_charges_literal_scan_work_against_the_instruction_ceiling() {
    let long_lit = pcre_repeat_str("a", 4096);
    let mut pat = "b++".to_string();
    pat.push_str(&long_lit);
    let m = compile_pcre(&pat).unwrap();
    assert!(m.is_linear && m.plan.anchor.use_lit && m.plan.anchor.lit.bytes.len() == 4096);
    let mut ok_hay = pcre_repeat_str("x", 10_000);
    ok_hay.push_str("b");
    ok_hay.push_str(&long_lit);
    assert!(pcre_span_eq(
        m.try_find(ok_hay.as_bytes()).unwrap(),
        10_000,
        14_097
    ));
    let rep_hay = pcre_repeat_str("a", 50_000);
    let mut hit_limit = false;
    match (|| {
        let _ = m.try_is_match(rep_hay.as_bytes())?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            hit_limit = true;
        }
    }
    assert!(hit_limit);
    let mut work: usize = 0;
    assert!(matches!(
        pcre_lit_find_budgeted(&m.plan.anchor.lit, rep_hay.as_bytes(), 0, &mut work, 1000),
        ScanStep::OverBudget
    ));
}

pub(crate) fn pcre_scan_eq(got: ScanStep, want: usize) -> bool {
    match got {
        ScanStep::Hit { end } => end == want,
        ScanStep::Miss => false,
        ScanStep::OverBudget => false,
    }
}

pub(crate) fn pcre_hits_match_limit(m: &PcreMatcher, hay: &[u8]) -> bool {
    let mut hit_is = false;
    match (|| {
        let _ = m.try_is_match(hay)?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            hit_is = true;
        }
    }
    let mut hit_find = false;
    match (|| {
        let _ = m.try_find(hay)?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            hit_find = true;
        }
    }
    let mut hit_count = false;
    match (|| {
        let _ = m.try_count_all(hay, false)?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            hit_count = true;
        }
    }
    hit_is && hit_find && hit_count
}

#[test]
fn pcre_backtracking_anchor_charges_literal_scan_work_against_the_instruction_ceiling() {
    let long_lit = pcre_repeat_str("a", 4096);
    let rep_hay = pcre_repeat_str("a", 50_000);
    let mut alt_pat = "b++".to_string();
    alt_pat.push_str(&long_lit);
    alt_pat.push_str("(?:c|d)");
    let m_alt = compile_pcre(&alt_pat).unwrap();
    assert!(
        !m_alt.is_linear && m_alt.plan.anchor.use_lit && m_alt.plan.anchor.lit.bytes.len() == 4096
    );
    let mut alt_ok = pcre_repeat_str("x", 10_000);
    alt_ok.push_str("b");
    alt_ok.push_str(&long_lit);
    alt_ok.push_str("d");
    assert!(m_alt.try_is_match(alt_ok.as_bytes()).unwrap());
    assert!(pcre_span_eq(
        m_alt.try_find(alt_ok.as_bytes()).unwrap(),
        10_000,
        14_098
    ));
    assert_eq!(m_alt.try_count_all(alt_ok.as_bytes(), false).unwrap(), 1);
    assert!(pcre_hits_match_limit(&m_alt, rep_hay.as_bytes()));
    let mut bref_pat = "(b+)".to_string();
    bref_pat.push_str(&long_lit);
    bref_pat.push_str("\\1");
    let m_bref = compile_pcre(&bref_pat).unwrap();
    assert!(
        !m_bref.is_linear
            && m_bref.plan.anchor.use_lit
            && m_bref.plan.anchor.lit.bytes.len() == 4096
    );
    let mut bref_ok = pcre_repeat_str("x", 10_000);
    bref_ok.push_str("bb");
    bref_ok.push_str(&long_lit);
    bref_ok.push_str("bb");
    assert!(m_bref.try_is_match(bref_ok.as_bytes()).unwrap());
    assert!(pcre_span_eq(
        m_bref.try_find(bref_ok.as_bytes()).unwrap(),
        10_000,
        14_100
    ));
    assert_eq!(m_bref.try_count_all(bref_ok.as_bytes(), false).unwrap(), 1);
    assert!(pcre_hits_match_limit(&m_bref, rep_hay.as_bytes()));
    let mut sc = m_bref.scratch();
    assert!(pcre_span_eq(
        m_bref
            .try_find_at_scratch(bref_ok.as_bytes(), 0, &mut sc)
            .unwrap(),
        10_000,
        14_100
    ));
    sc.total_insns = sc.insn_ceiling;
    sc.budget_hit = false;
    assert!(!pcre_search_anchor(&m_bref, rep_hay.as_bytes(), 0, &mut sc));
    assert!(sc.budget_exceeded());
    assert_eq!(sc.trail.len(), 0);
    for i in 0..sc.caps.len() {
        assert!(sc.caps[i].is_none());
    }
    assert!(
        m_bref
            .captures_at_scratch(rep_hay.as_bytes(), 0, &mut sc)
            .is_none()
    );
    assert!(sc.budget_exceeded());
    assert_eq!(sc.trail.len(), 0);
    for i in 0..sc.caps.len() {
        assert!(sc.caps[i].is_none());
    }
    assert!(
        m_bref
            .captures_at_scratch("none".as_bytes(), 0, &mut sc)
            .is_none()
    );
    assert!(!sc.budget_exceeded());
}

#[test]
fn pcre_folded_pcre_lit_find_budgeted_and_literal_start_scan_charge_candidate_work() {
    let raw = vec![b'a'; 64];
    let lit = pcre_lit_finish(raw, usize::MAX);
    assert!(lit.any_fold && lit.bytes.len() == 64);
    // Mixed-case hit after a 20-byte prefix charges skipped bytes plus one literal comparison.
    let mut hit_hay = pcre_repeat_str("x", 20);
    hit_hay.push_str(&pcre_repeat_str("aA", 32));
    let mut w_hit: usize = 0;
    assert!(pcre_scan_eq(
        pcre_lit_find_budgeted(&lit, hit_hay.as_bytes(), 0, &mut w_hit, 1000),
        20
    ));
    assert_eq!(w_hit, 84);
    // Clean miss with no probe hits charges only `last - scan` (`200 - 64 + 1 = 137`).
    let miss_hay = pcre_repeat_str("x", 200);
    let mut w_miss: usize = 0;
    assert!(matches!(
        pcre_lit_find_budgeted(&lit, miss_hay.as_bytes(), 0, &mut w_miss, 1000),
        ScanStep::Miss
    ));
    assert_eq!(w_miss, 137);
    let mut w_miss_ob: usize = 0;
    assert!(matches!(
        pcre_lit_find_budgeted(&lit, miss_hay.as_bytes(), 0, &mut w_miss_ob, 100),
        ScanStep::OverBudget
    ));
    assert_eq!(w_miss_ob, 100);
    // Repeated near-matches (`len == 640`) charge per-candidate `m` and exceed `limit == 1000`.
    let mut chunk = pcre_repeat_str("aA", 31);
    chunk.push_str("ax");
    let near_hay = pcre_repeat_str(&chunk, 10);
    assert_eq!(near_hay.len(), 640);
    let mut w_near: usize = 0;
    assert!(matches!(
        pcre_lit_find_budgeted(&lit, near_hay.as_bytes(), 0, &mut w_near, 1000),
        ScanStep::OverBudget
    ));
    assert_eq!(w_near, 1000);
    let mut w_near_full: usize = 0;
    assert!(matches!(
        pcre_lit_find_budgeted(&lit, near_hay.as_bytes(), 0, &mut w_near_full, 100_000),
        ScanStep::Miss
    ));
    assert!(w_near_full > 640);
    // Single-byte and interior-probe folded literals return exact start offsets.
    let one_raw = vec![b'z'; 1];
    let one_lit = pcre_lit_finish(one_raw, 1);
    let mut w_one: usize = 0;
    assert!(pcre_scan_eq(
        pcre_lit_find_budgeted(&one_lit, "xxZyy".as_bytes(), 0, &mut w_one, 100),
        2
    ));
    assert_eq!(w_one, 3);
    let mut mid_raw: Vec<u8> = Vec::new();
    mid_raw.push(b'e');
    mid_raw.push(b'e');
    mid_raw.push(b'q');
    mid_raw.push(b'e');
    let mid_lit = pcre_lit_finish(mid_raw, 15);
    assert!(mid_lit.any_fold && mid_lit.o1 > 0);
    let mut w_mid: usize = 0;
    assert!(pcre_scan_eq(
        pcre_lit_find_budgeted(&mid_lit, "xxxEeQe".as_bytes(), 0, &mut w_mid, 100),
        3
    ));
    assert!(pcre_scan_eq(
        pcre_lit_find_budgeted(&mid_lit, "EeQexEeQe".as_bytes(), 1, &mut w_mid, 100),
        5
    ));
    assert!(matches!(
        pcre_lit_find_budgeted(&mid_lit, "xxxeeQ".as_bytes(), 0, &mut w_mid, 100),
        ScanStep::Miss
    ));
    assert!(matches!(
        pcre_lit_find_budgeted(&mid_lit, "xxxeeQx".as_bytes(), 0, &mut w_mid, 100),
        ScanStep::Miss
    ));
    // Start-scan `.Lit` probes charge scratch and stop on exhaustion.
    let m_start = compile_pcre("aaaa(?:c|d)").unwrap();
    assert!(!m_start.is_linear && !m_start.plan.anchor.ok);
    assert!(matches!(m_start.plan.start_scan, PcreStartScan::Lit { .. }));
    let scan_miss = pcre_repeat_str("x", 10_000);
    let mut sc = m_start.scratch();
    assert!(
        m_start
            .find_at_scratch(scan_miss.as_bytes(), 0, &mut sc)
            .is_none()
    );
    assert!(!sc.budget_exceeded() && sc.total_insns == 9_997);
    sc.insn_ceiling = 100;
    sc.total_insns = 0;
    sc.budget_hit = false;
    assert!(!pcre_search_with_budget(
        &m_start,
        scan_miss.as_bytes(),
        0,
        &mut sc
    ));
    assert!(sc.budget_exceeded());
    assert!(pcre_span_eq(
        m_start.find_at_scratch("xxaaaac".as_bytes(), 0, &mut sc),
        2,
        7
    ));
    assert!(!sc.budget_exceeded());
    let m_lin = compile_pcre_with(
        "aaaa",
        PcreOptions {
            case_insensitive: true,
            need_captures: false,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(m_lin.is_linear);
    assert!(matches!(m_lin.plan.start_scan, PcreStartScan::Lit { .. }));
    assert!(pcre_span_eq(
        m_lin.try_find("xxAaAay".as_bytes()).unwrap(),
        2,
        6
    ));
    assert!(m_lin.try_find("xxaaax".as_bytes()).unwrap().is_none());
}

#[test]
fn pcre_literal_break_scan_follows_octal_vs_backref_rule_for_nonzero_digits() {
    assert_eq!(pcre_literal_nl_at("\\12"), Some(0));
    assert_eq!(pcre_literal_cr_at("\\15"), Some(0));
    assert!(pcre_literal_nl_at("\\123").is_none());
    assert_eq!(pcre_literal_nl_at("\\128"), Some(0));
    assert!(pcre_literal_nl_at("\\1").is_none());
    assert!(pcre_literal_nl_at("\\80").is_none());
    let g11 = pcre_repeat_str("(a)", 11);
    let mut g11_nl = g11.clone();
    g11_nl.push_str("\\12");
    assert_eq!(pcre_literal_nl_at(&g11_nl), Some(33));
    let g12 = pcre_repeat_str("(a)", 12);
    let mut g12_nl = g12.clone();
    g12_nl.push_str("\\12");
    assert!(pcre_literal_nl_at(&g12_nl).is_none());
    let g14 = pcre_repeat_str("(a)", 14);
    let mut g14_cr = g14.clone();
    g14_cr.push_str("\\15");
    assert_eq!(pcre_literal_cr_at(&g14_cr), Some(42));
    let g15 = pcre_repeat_str("(a)", 15);
    let mut g15_cr = g15.clone();
    g15_cr.push_str("\\15");
    assert!(pcre_literal_cr_at(&g15_cr).is_none());
    assert!(pcre_literal_nl_at("((((((((((((\\12))))))))))))").is_none());
    let mut nc12 = pcre_repeat_str("(?:a)", 12);
    nc12.push_str("\\12");
    assert_eq!(pcre_literal_nl_at(&nc12), Some(60));
    let mut named12 = pcre_repeat_str("(a)", 10);
    named12.push_str("(?<x>a)(?P<y>b)\\12");
    assert!(pcre_literal_nl_at(&named12).is_none());
    let mut noncap_extra = pcre_repeat_str("(a)", 10);
    noncap_extra.push_str("(?P<y>b)(?P=y)(?<=a)(?<!b)(?=c)(?!d)(?>e)(?#f)\\12");
    assert!(pcre_literal_nl_at(&noncap_extra).is_some());
    // Branch reset reuses slots across arms, so only 6 groups are active here.
    assert_eq!(
        pcre_literal_nl_at("(?|(a)(b)(c)(d)(e)(f)|(g)(h)(i)(j)(k)(l))\\12"),
        Some(41)
    );
    let mut g12_cls = g12.clone();
    g12_cls.push_str("[\\12]");
    assert_eq!(pcre_literal_nl_at(&g12_cls), Some(37));
    // Empty \Q\E and stray \E inside [...] keep the first-item slot, so ] stays literal.
    assert_eq!(pcre_literal_nl_at("[\\Q\\E]((((((((((((]\\12"), Some(19));
    assert!(
        compile_pcre("[\\Q\\E]((((((((((((]\\12")
            .unwrap()
            .is_match("]\n".as_bytes())
    );
    assert_eq!(pcre_literal_nl_at("[\\E]((((((((((((]\\12"), Some(17));
    assert_eq!(pcre_literal_nl_at("[^\\Q\\E]((((((((((((]\\12"), Some(20));
    assert!(pcre_literal_nl_at("[^\\Q\\E]\\n]").is_none());
    assert!(pcre_literal_nl_at("[\\Q\\E-a]").is_none());
    assert_eq!(pcre_literal_nl_at("[\\Q\\E-a]\\n"), Some(8));
    assert!(pcre_literal_nl_at("[\\Q\\E]").is_none());
    assert!(pcre_literal_nl_at("[\\Q]\\E]((((((((((((]\\12").is_none());
}

#[test]
fn pcre_ucp_punct_excludes_latin_1_and_higher_s_symbols_to_match_pcre2() {
    let pm = compile_pcre("^[[:punct:]]$").unwrap();
    let npm = compile_pcre("^[[:^punct:]]$").unwrap();
    let latin1_s: [String; 16] = [
        "¢".to_string(),
        "£".to_string(),
        "¤".to_string(),
        "¥".to_string(),
        "¦".to_string(),
        "¨".to_string(),
        "©".to_string(),
        "¬".to_string(),
        "®".to_string(),
        "¯".to_string(),
        "°".to_string(),
        "±".to_string(),
        "´".to_string(),
        "¸".to_string(),
        "×".to_string(),
        "÷".to_string(),
    ];
    for ch in &latin1_s {
        assert!(!pm.is_match(ch.as_bytes()));
        assert!(npm.is_match(ch.as_bytes()));
    }
    let asc: [String; 12] = [
        "$".to_string(),
        "+".to_string(),
        "<".to_string(),
        "=".to_string(),
        ">".to_string(),
        "^".to_string(),
        "`".to_string(),
        "|".to_string(),
        "~".to_string(),
        "!".to_string(),
        ".".to_string(),
        "_".to_string(),
    ];
    for ch in &asc {
        assert!(pm.is_match(ch.as_bytes()));
    }
    let uni_p: [String; 6] = [
        "—".to_string(),
        "¡".to_string(),
        "§".to_string(),
        "«".to_string(),
        "»".to_string(),
        "¿".to_string(),
    ];
    for ch in &uni_p {
        assert!(pm.is_match(ch.as_bytes()));
    }
    let excluded: [String; 11] = [
        "€".to_string(),
        "∞".to_string(),
        "™".to_string(),
        "²".to_string(),
        "¼".to_string(),
        "ª".to_string(),
        "é".to_string(),
        "a".to_string(),
        "0".to_string(),
        " ".to_string(),
        "­".to_string(),
    ];
    for ch in &excluded {
        assert!(!pm.is_match(ch.as_bytes()));
        assert!(npm.is_match(ch.as_bytes()));
    }
    let raw_p = compile_pcre("^(?-u)[[:punct:]]$").unwrap();
    assert!(raw_p.is_match("$".as_bytes()) && raw_p.is_match("!".as_bytes()));
    assert!(!raw_p.is_match(b"\xa2") && !raw_p.is_match("¢".as_bytes()));
}

#[test]
fn pcrematcher_captures_at_scratch_and_try_variants_report_budget_exhaustion() {
    let bt = compile_pcre("^(a+)(?:(?=\\1)a)+z").unwrap();
    let bt_hay = pcre_repeat_str("a", 4000);
    assert!(bt.captures_at(bt_hay.as_bytes(), 0).is_none());
    let mut bt_hit = false;
    match (|| {
        let _ = bt.try_captures_at(bt_hay.as_bytes(), 0)?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            bt_hit = true;
        }
    }
    assert!(bt_hit);
    let mut sc = bt.scratch();
    assert!(
        bt.captures_at_scratch(bt_hay.as_bytes(), 0, &mut sc)
            .is_none()
            && sc.budget_exceeded()
    );
    let mut bt_sc_hit = false;
    match (|| {
        let _ = bt.try_captures_at_scratch(bt_hay.as_bytes(), 0, &mut sc)?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            bt_sc_hit = true;
        }
    }
    assert!(bt_sc_hit);
    assert!(bt.captures_at_scratch("a".as_bytes(), 9, &mut sc).is_none() && !sc.budget_exceeded());
    let lin_ob = compile_pcre("\\w+!$").unwrap();
    assert!(lin_ob.is_linear);
    let mut lin_hay = pcre_repeat_str("a", 200_000);
    lin_hay.push_str("!x");
    let mut lin_hit = false;
    match (|| {
        let _ = lin_ob.try_captures_at(lin_hay.as_bytes(), 0)?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            lin_hit = true;
        }
    }
    assert!(lin_hit);
    assert!(
        lin_ob
            .captures_at_scratch(lin_hay.as_bytes(), 0, &mut sc)
            .is_none()
            && sc.budget_exceeded()
    );
    let mut lin_sc_hit = false;
    match (|| {
        let _ = lin_ob.try_captures_at_scratch(lin_hay.as_bytes(), 0, &mut sc)?;
        Ok(())
    })() {
        Ok(v) => v,
        Err(MatchLimitExceeded {}) => {
            lin_sc_hit = true;
        }
    }
    assert!(lin_sc_hit);
    let lin_nc = compile_pcre_with(
        "(foo)",
        PcreOptions {
            need_captures: false,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(lin_nc.is_linear);
    let mut sc2 = lin_nc.scratch();
    let Some(c0) = lin_nc
        .try_captures_at_scratch("xxfooyy".as_bytes(), 0, &mut sc2)
        .unwrap()
    else {
        unreachable!();
        return;
    };
    assert!(c0.len() == 2 && pcre_span_eq(c0[0], 2, 5) && c0[1].is_none());
    let cap_m = compile_pcre("([a-z]+)=([0-9]+)").unwrap();
    let Some(c1) = cap_m
        .try_captures_at_scratch("k=12 m=34".as_bytes(), 0, &mut sc2)
        .unwrap()
    else {
        unreachable!();
        return;
    };
    assert!(
        c1.len() == 3
            && pcre_span_eq(c1[0], 0, 4)
            && pcre_span_eq(c1[1], 0, 1)
            && pcre_span_eq(c1[2], 2, 4)
    );
    let Some(c2) = cap_m.captures_at_scratch("k=12 m=34".as_bytes(), 4, &mut sc2) else {
        unreachable!();
        return;
    };
    assert!(
        c2.len() == 3
            && pcre_span_eq(c2[0], 5, 9)
            && pcre_span_eq(c2[1], 5, 6)
            && pcre_span_eq(c2[2], 7, 9)
            && !sc2.budget_exceeded()
    );
    assert!(
        cap_m
            .try_captures_at_scratch("none".as_bytes(), 0, &mut sc2)
            .unwrap()
            .is_none()
    );
}

#[test]
fn pcre_crlf_end_of_text_anchors_do_not_split_a_trailing_crlf_pair() {
    let d_crlf = compile_pcre_with(
        "\\r$",
        PcreOptions {
            crlf: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    let z_crlf = compile_pcre_with(
        "\\r\\Z",
        PcreOptions {
            crlf: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(!d_crlf.is_match("foo\r\n".as_bytes()) && !z_crlf.is_match("foo\r\n".as_bytes()));
    assert!(!d_crlf.is_match("\r\n".as_bytes()) && !z_crlf.is_match("\r\n".as_bytes()));
    assert!(pcre_span_eq(d_crlf.find("foo\r\r\n".as_bytes()), 3, 4));
    assert!(pcre_span_eq(z_crlf.find("foo\r\r\n".as_bytes()), 3, 4));
    assert!(pcre_span_eq(
        compile_pcre_with(
            "foo$",
            PcreOptions {
                crlf: true,
                ..PcreOptions::default()
            }
        )
        .unwrap()
        .find("foo\r\n".as_bytes()),
        0,
        3
    ));
    assert!(pcre_span_eq(
        compile_pcre_with(
            "foo$",
            PcreOptions {
                crlf: true,
                ..PcreOptions::default()
            }
        )
        .unwrap()
        .find("foo\r".as_bytes()),
        0,
        3
    ));
    assert!(pcre_span_eq(
        compile_pcre_with(
            "foo$",
            PcreOptions {
                crlf: true,
                ..PcreOptions::default()
            }
        )
        .unwrap()
        .find("foo\n".as_bytes()),
        0,
        3
    ));
    assert!(pcre_span_eq(
        compile_pcre_with(
            "^$",
            PcreOptions {
                crlf: true,
                ..PcreOptions::default()
            }
        )
        .unwrap()
        .find("\n".as_bytes()),
        0,
        0
    ));
    assert!(pcre_span_eq(
        compile_pcre_with(
            "\\r\\n$",
            PcreOptions {
                crlf: true,
                ..PcreOptions::default()
            }
        )
        .unwrap()
        .find("foo\r\n".as_bytes()),
        3,
        5
    ));
    assert!(pcre_span_eq(
        compile_pcre("\\r$").unwrap().find("foo\r\n".as_bytes()),
        3,
        4
    ));
    assert!(pcre_span_eq(
        compile_pcre("\\r\\Z").unwrap().find("foo\r\n".as_bytes()),
        3,
        4
    ));
}
