//! Port of `regex_ere_tests.blood`: AWK's regular expressions, their cache, substitution
//! and what they require of a record.

use std::rc::Weak;

use super::*;
use crate::lru;
use crate::prefilter::Plan;
use crate::tests::*;
use crate::vm::ported::{chunk_gsub, is_plain, subst_into};

type Span = Option<(usize, usize)>;

fn find_from(re: &Regex, hay: impl AsRef<[u8]>, from: usize) -> Span {
    re.find_at(hay.as_ref(), from).map(|m| (m.start, m.end))
}

/// Finds a match with `^` standing for the position `zero`.
fn find_anchored(re: &Regex, hay: &str, from: usize, zero: usize) -> Span {
    let m = find_from(re, &hay[zero..], from - zero)?;
    Some((m.0 + zero, m.1 + zero))
}

fn find_one(
    pat: impl AsRef<[u8]>,
    hay: impl AsRef<[u8]>,
    utf8: bool,
    posix: bool,
    wrap: bool,
) -> Res<Span> {
    let re = Regex::new(pat.as_ref(), utf8, posix, wrap)?;
    Ok(find_from(&re, hay, 0))
}

fn is_regex_err(pat: impl AsRef<[u8]>, utf8: bool, posix: bool, wrap: bool) -> bool {
    Regex::new(pat.as_ref(), utf8, posix, wrap).is_err()
}

fn translate_ere(pat: impl AsRef<[u8]>, utf8: bool, posix: bool, wrap: bool) -> Res<String> {
    translate(pat.as_ref(), utf8, posix, wrap)
}

fn is_too_deep(pat: impl AsRef<[u8]>, utf8: bool, wrap: bool) -> bool {
    matches!(
        translate(pat.as_ref(), utf8, false, wrap),
        Err(Error::TooDeep)
    )
}

#[derive(Clone, Copy, PartialEq)]
enum SubMode {
    Sub,
    Gsub,
}

/// Leaves `out` alone if nothing matches.
fn ere_subst_into(
    re: &Regex,
    mode: SubMode,
    repl: impl AsRef<[u8]>,
    src: impl AsRef<[u8]>,
    out: &mut Vec<u8>,
    max: usize,
) -> Result<usize, String> {
    let global = mode == SubMode::Gsub;
    subst_into(re, global, false, repl.as_ref(), src.as_ref(), out, max)
}

fn subst_one(
    pat: impl AsRef<[u8]>,
    repl: impl AsRef<[u8]>,
    src: impl AsRef<[u8]>,
    mode: SubMode,
    utf8: bool,
    posix: bool,
) -> Res<(usize, String)> {
    let re = Regex::new(pat.as_ref(), utf8, posix, false)?;
    let mut out = vec![];
    let global = mode == SubMode::Gsub;
    let (repl, src) = (repl.as_ref(), src.as_ref());
    let n = subst_into(&re, global, posix, repl, src, &mut out, usize::MAX).expect("no limit");
    Ok((n, lossy(out)))
}

fn extract_regex_prefilter(pat: impl AsRef<[u8]>, utf8: bool) -> (Prefilter, bool) {
    prefilter(pat.as_ref(), utf8, false)
}

fn lit(s: &str) -> Prefilter {
    Prefilter::Lit(s.into())
}

fn extract_top_req_lits(pat: &str, utf8: bool) -> Vec<Vec<u8>> {
    required_runs(pat.as_bytes(), utf8).unwrap_or_default()
}

fn regex(pat: &str, utf8: bool) -> Regex {
    Regex::new(pat.as_bytes(), utf8, false, false).unwrap()
}

#[test]
fn leftmost_longest_ere_matching_across_teddy_and_dfa_pike_backends() {
    for enc in [SINGLE, UTF8] {
        assert!(find_one("a|ab", "ab", enc, false, false).unwrap() == Some((0, 2)));
        assert!(find_one("a|ab|abc", "zabc", enc, false, false).unwrap() == Some((1, 4)));
        assert!(
            find_one("dog|doghouse|zzz", "xxdoghouseyy", enc, false, false).unwrap()
                == Some((2, 10))
        );
        assert!(find_one("dog|zzz", "xxzzzyy", enc, false, false).unwrap() == Some((2, 5)));
        assert!(find_one("(a|ab)(c|bc)", "abc", enc, false, false).unwrap() == Some((0, 3)));
        assert!(find_one("(a|ab)(c|bc)", "zabc", enc, false, false).unwrap() == Some((1, 4)));
        assert!(find_one("(ab|a)(b|bc)", "abc", enc, false, false).unwrap() == Some((0, 3)));
        assert!(find_one("(ab|a)(b|bc)", "abb", enc, false, false).unwrap() == Some((0, 3)));
        assert!(find_one("^a|^ab", "ab", enc, false, false).unwrap() == Some((0, 2)));
        assert!(find_one("b*|a", "ab", enc, false, false).unwrap() == Some((0, 1)));
        assert!(find_one("(|a)*", "aa", enc, false, false).unwrap() == Some((0, 2)));
        assert!(find_one("abc+?", "abccc", enc, false, false).unwrap() == Some((0, 5)));
        assert!(find_one("abc+?", "ab", enc, false, false).unwrap() == Some((0, 2)));
        assert!(find_one("a.b", "a\nb", enc, false, false).unwrap() == Some((0, 3)));
        assert!(find_one("^b", "a\nb", enc, false, false).unwrap().is_none());
        assert!(find_one("a$", "a\nb", enc, false, false).unwrap().is_none());
        assert!(find_one("\\b", "a\x08b", enc, false, false).unwrap() == Some((1, 2)));
        assert!(find_one("\\d", "5d", enc, false, false).unwrap() == Some((1, 2)));
    }
}

#[test]
fn redundant_paren_collapsing_handles_10k_deep_nesting_and_rejects_40_deep_alternation() {
    assert!((translate_ere("(((a)))", UTF8, false, false).unwrap()) == "(?s)a");
    assert!((translate_ere("((a|b))", UTF8, false, false).unwrap()) == "(?s)(?:a|b)");
    assert!((translate_ere("()", UTF8, false, false).unwrap()) == "(?s)(?:)");
    assert!((translate_ere("((()))", UTF8, false, false).unwrap()) == "(?s)(?:)");
    assert!((translate_ere("(((ab)))+", UTF8, false, false).unwrap()) == "(?s)(?:ab)+");
    assert!((translate_ere("((a+))+", UTF8, false, false).unwrap()) == "(?s)(?:a+)+");
    assert!((translate_ere("((a|b))+", UTF8, false, false).unwrap()) == "(?s)(?:a|b)+");
    assert!((translate_ere("((a))+", UTF8, false, false).unwrap()) == "(?s)a+");
    assert!((translate_ere("(((a)))", SINGLE, false, false).unwrap()) == "(?s-u)a");

    // 10,000-deep redundant parens around literal and non-literal class
    let mut deep_a = Vec::<u8>::with_capacity(20001);
    for _i in 0..10000 {
        deep_a.push(b'(')
    }
    deep_a.push(b'a');
    for _i in 0..10000 {
        deep_a.push(b')')
    }
    assert!((translate_ere(&deep_a[..], UTF8, false, false).unwrap()) == "(?s)a");
    assert!(find_one(&deep_a[..], "zzazz", UTF8, false, false).unwrap() == Some((2, 3)));

    let mut deep_cls = Vec::<u8>::with_capacity(20006);
    for _i in 0..10000 {
        deep_cls.push(b'(')
    }
    deep_cls.push_str("[0-9]+");
    for _i in 0..10000 {
        deep_cls.push(b')')
    }
    assert!(find_one(&deep_cls[..], "x42y", UTF8, false, false).unwrap() == Some((1, 3)));

    // 40-deep non-redundant nested alternation -> RegexError.TooDeep
    let mut deep_alt = Vec::<u8>::with_capacity(161);
    for _i in 0..40 {
        deep_alt.push_str("(a|")
    }
    deep_alt.push(b'b');
    for _i in 0..40 {
        deep_alt.push(b')')
    }
    assert!(is_too_deep(&deep_alt[..], UTF8, false));
    assert!(is_regex_err(&deep_alt[..], UTF8, false, false));

    // 31-deep nested alternation passes without paragraph_wrap, 32-deep fails
    let mut alt31 = Vec::<u8>::with_capacity(125);
    for _i in 0..31 {
        alt31.push_str("(a|")
    }
    alt31.push(b'b');
    for _i in 0..31 {
        alt31.push(b')')
    }
    assert!(find_one(&alt31[..], "b", UTF8, false, false).unwrap() == Some((0, 1)));
    assert!(is_too_deep(&alt31[..], UTF8, true));

    let mut alt32 = Vec::<u8>::with_capacity(129);
    for _i in 0..32 {
        alt32.push_str("(a|")
    }
    alt32.push(b'b');
    for _i in 0..32 {
        alt32.push(b')')
    }
    assert!(is_too_deep(&alt32[..], UTF8, false));
}

#[test]
fn strict_ere_errors_and_valid_bracket_collating_and_interval_syntax() {
    assert!(is_regex_err("a{5,2}", UTF8, false, false));
    assert!(is_regex_err("a{5,2}", SINGLE, true, false));
    assert!(is_regex_err("{5,2}", UTF8, false, false));
    assert!(is_regex_err("a{256}", UTF8, false, false));
    assert!(is_regex_err("a{257}", UTF8, false, false));
    assert!(is_regex_err("a{0,257}", UTF8, false, false));
    assert!(is_regex_err("a{99999999999999}", UTF8, false, false));
    assert!(is_regex_err("{257}", UTF8, false, false));
    assert!(is_regex_err("{2}", UTF8, true, false));
    assert!(is_regex_err("[z-a]", UTF8, false, false));
    assert!(is_regex_err("[z-a]", SINGLE, true, false));
    assert!(is_regex_err("a\\", UTF8, false, false));
    assert!(is_regex_err("\\", SINGLE, true, false));
    assert!(is_regex_err("[a\\", UTF8, false, false));
    assert!(is_regex_err("[abc", UTF8, false, false));
    assert!(is_regex_err("(", UTF8, false, false));
    assert!(is_regex_err("(a", UTF8, false, false));
    assert!(is_regex_err(")(", UTF8, false, false));
    assert!(is_regex_err("*a", UTF8, false, false));
    assert!(is_regex_err("+a", UTF8, false, false));
    assert!(is_regex_err("?a", UTF8, false, false));
    assert!(is_regex_err("$^", UTF8, false, false));
    assert!(is_regex_err("[[:bogus:]]", UTF8, false, false));
    assert!(is_regex_err("[[:word:]]", UTF8, false, false));
    assert!(is_regex_err("[[:^alpha:]]", UTF8, false, false));
    assert!(is_regex_err("[[.ch.]]", UTF8, false, false));
    assert!(is_regex_err("[[..]]", UTF8, false, false));
    assert!(is_regex_err("[[=ch=]]", UTF8, false, false));

    // Valid constructs
    assert!(find_one("[/]", "a/b", UTF8, false, false).unwrap() == Some((1, 2)));
    assert!(find_one("[/]", "a/b", SINGLE, true, false).unwrap() == Some((1, 2)));
    assert!(find_one("[[.a.]]", "bac", UTF8, false, false).unwrap() == Some((1, 2)));
    assert!(find_one("[[.a.]-[.c.]]", "zby", UTF8, false, false).unwrap() == Some((1, 2)));
    assert!(find_one("[[=a=]]", "bac", UTF8, false, false).unwrap() == Some((1, 2)));
    assert!(find_one("[[:alpha:]]+", "12éWater34", UTF8, false, false).unwrap() == Some((2, 9)));
    assert!(find_one("[[:alpha:]]+", "12éab34", SINGLE, false, false).unwrap() == Some((4, 6)));
    assert!(find_one("[]a]", "x]y", UTF8, false, false).unwrap() == Some((1, 2)));
    assert!(find_one("[-a]", "x-y", UTF8, false, false).unwrap() == Some((1, 2)));
    assert!(find_one("{abc}", "x{abc}y", UTF8, false, false).unwrap() == Some((1, 6)));
    assert!(find_one("a{0}", "b", UTF8, false, false).unwrap() == Some((0, 0)));
    assert!(find_one("a{1,3}", "baaaac", UTF8, false, false).unwrap() == Some((1, 4)));
    let mut a255 = Vec::<u8>::with_capacity(255);
    for _i in 0..255 {
        a255.push(b'a')
    }
    assert!(find_one("a{255}", &a255[..], UTF8, false, false).unwrap() == Some((0, 255)));
    // Surrogate-escaped invalid UTF-8 matches isolated byte, not lead byte of 'é'
    assert!(
        find_one(b"\\xc3", [0xc3, 0xa9], UTF8, false, false)
            .unwrap()
            .is_none()
    );
    assert!(find_one(b"\\xc3", [0x41, 0xc3, 0x42], UTF8, false, false).unwrap() == Some((1, 2)));
}

#[test]
fn ere_subst_into_matches_gawk_in_default_and_posix_modes_plus_zero_length_matches() {
    // 2 raw backslashes: default keeps 2, posix collapses to 1
    let (n1, s1) = subst_one("b", "\\\\", "abc", SubMode::Sub, UTF8, false).unwrap();
    assert!(n1 == 1 && s1 == "a\\\\c");
    let (n2, s2) = subst_one("b", "\\\\", "abc", SubMode::Sub, UTF8, true).unwrap();
    assert!(n2 == 1 && s2 == "a\\c");
    // 1 backslash + & -> literal &
    let (n3, s3) = subst_one("b", "\\&", "abc", SubMode::Sub, UTF8, false).unwrap();
    assert!(n3 == 1 && s3 == "a&c");
    let (n4, s4) = subst_one("b", "\\&", "abc", SubMode::Sub, UTF8, true).unwrap();
    assert!(n4 == 1 && s4 == "a&c");
    // 2 backslashes + & -> \b; 3 backslashes + & -> \&
    let (n5, s5) = subst_one("b", "\\\\&", "abc", SubMode::Sub, UTF8, false).unwrap();
    assert!(n5 == 1 && s5 == "a\\bc");
    let (n6, s6) = subst_one("b", "\\\\\\&", "abc", SubMode::Sub, UTF8, false).unwrap();
    assert!(n6 == 1 && s6 == "a\\&c");
    // 4 raw backslashes -> gawk collapses to 2 in both modes; 6 -> 4 default / 3 posix
    let (n7, s7) = subst_one("b", "\\\\\\\\", "abc", SubMode::Sub, UTF8, false).unwrap();
    assert!(n7 == 1 && s7 == "a\\\\c");
    let (n8, s8) = subst_one("b", "\\\\\\\\\\\\", "abc", SubMode::Sub, UTF8, false).unwrap();
    assert!(n8 == 1 && s8 == "a\\\\\\\\c");
    let (n9, s9) = subst_one("b", "\\\\\\\\\\\\", "abc", SubMode::Sub, UTF8, true).unwrap();
    assert!(n9 == 1 && s9 == "a\\\\\\c");

    // Zero-length matches never infinite-loop and match gawk exactly
    let (ge1, ges1) = subst_one("", "x", "ab", SubMode::Gsub, UTF8, false).unwrap();
    assert!(ge1 == 3 && ges1 == "xaxbx");
    let (ge2, ges2) = subst_one("", "x", "", SubMode::Gsub, UTF8, false).unwrap();
    assert!(ge2 == 1 && ges2 == "x");
    let (ga1, gas1) = subst_one("a*", "X", "", SubMode::Gsub, UTF8, false).unwrap();
    assert!(ga1 == 1 && gas1 == "X");
    let (ga2, gas2) = subst_one("a*", "X", "a", SubMode::Gsub, UTF8, false).unwrap();
    assert!(ga2 == 1 && gas2 == "X");
    let (ga3, gas3) = subst_one("a*", "X", "ab", SubMode::Gsub, UTF8, false).unwrap();
    assert!(ga3 == 2 && gas3 == "XbX");
    let (ga4, gas4) = subst_one("a*", "X", "ba", SubMode::Gsub, UTF8, false).unwrap();
    assert!(ga4 == 2 && gas4 == "XbX");
    let (ga5, gas5) = subst_one("a*", "X", "aba", SubMode::Gsub, UTF8, false).unwrap();
    assert!(ga5 == 2 && gas5 == "XbX");
    let (ga6, gas6) = subst_one("a*", "X", "bab", SubMode::Gsub, UTF8, false).unwrap();
    assert!(ga6 == 3 && gas6 == "XbXbX");
    // Multi-byte UTF-8 zero-length step preserves whole scalars
    let (gu, gus) = subst_one("", "|", "é", SubMode::Gsub, UTF8, false).unwrap();
    assert!(gu == 2 && gus == "|é|");
    // Miss leaves out untouched
    let (nm, sm) = subst_one("zzz", "x", "abc", SubMode::Gsub, UTF8, false).unwrap();
    assert!(nm == 0 && sm.is_empty());
}

/// Blood has one cache for all modes and names its entries by slot and generation. Here a
/// cache belongs to one mode, whoever holds a regex pins it, and a `Weak` tells whether it
/// is still there.
#[test]
fn regexcache_keying_generation_check_pinning_and_lru_eviction() {
    let is_live = |h: &Weak<Regex>| h.strong_count() > 0;
    let mut cache = Cache::new(UTF8, false, 0);
    let h_u = cache.get(b"foo", false).unwrap();
    let h_w = cache.get(b"foo", true).unwrap();
    let h_u2 = cache.get(b"foo", false).unwrap();
    assert!(Rc::ptr_eq(&h_u, &h_u2));
    assert!(!Rc::ptr_eq(&h_u, &h_w));
    let mut single = Cache::new(SINGLE, false, 0);
    let mut posix = Cache::new(UTF8, true, 0);
    assert!(!Rc::ptr_eq(&h_u, &single.get(b"foo", false).unwrap()));
    assert!(!Rc::ptr_eq(&h_u, &posix.get(b"foo", false).unwrap()));
    assert!(find_from(&h_w, "a\nfoo", 0) == Some((1, 2)));

    // Hold `h_u` and fill the cache: the others go, `h_u` stays.
    let evicted = Rc::downgrade(&h_w);
    drop((h_w, h_u2));
    for i in 0..300 {
        cache.get(format!("dyn_{i}").as_bytes(), false).unwrap();
    }
    assert!(Rc::ptr_eq(&h_u, &cache.get(b"foo", false).unwrap()));
    assert!(!is_live(&evicted) && evicted.upgrade().is_none());
    assert!(cache.kept.len() <= lru::MAX_ENTRIES);
    assert!(cache.kept.bytes() <= lru::MAX_BYTES);

    // Large patterns cannot exceed 8 MiB together.
    let mut bcache = Cache::new(SINGLE, false, 0);
    let big1 = vec![b'a'; 2_500_000];
    let big2 = vec![b'b'; 2_500_000];
    let hb1 = Rc::downgrade(&bcache.get(&big1, false).unwrap());
    let hb2 = bcache.get(&big2, false).unwrap();
    assert!(!is_live(&hb1));
    assert!(bcache.kept.bytes() <= lru::MAX_BYTES);

    // While the second is held, the first has no room and does not push it out.
    assert!(matches!(bcache.get(&big1, false), Err(Error::TooBig)));
    assert!(Rc::ptr_eq(&hb2, &bcache.get(&big2, false).unwrap()));
}

#[test]
fn extract_regex_prefilter_and_anchor_zero_semantics() {
    let of = |pat: &str| extract_regex_prefilter(pat, UTF8);
    assert!(of("hello") == (lit("hello"), true));
    assert!(of("(((hello)))") == (lit("hello"), true));
    let (p, exact) = of("foo|bar|baz");
    assert!(exact && matches!(p, Prefilter::AnyOf(v) if v.len() == 3));
    assert!(of("^hello") == (lit("hello"), false));
    assert!(of("").0 == Prefilter::Any);
    assert!(of("a|").0 == Prefilter::Any);
    // 17 distinct literal arms exceeds the 16-arm AnyOf cap -> Prefilter.Any
    let mut alt17 = Vec::<u8>::new();
    for i in 0..17 {
        if i > 0 {
            alt17.push(b'|')
        }
        alt17.push(b'k');
        alt17.push_u64(i);
    }
    assert!(extract_regex_prefilter(&alt17, UTF8).0 == Prefilter::Any);

    // anchor_zero anchors ^ at the provided offset
    let hp = regex("^foo", UTF8);
    assert!(find_anchored(&hp, "xxfoo", 2, 0).is_none());
    assert!(find_anchored(&hp, "xxfoo", 2, 2) == Some((2, 5)));
    let hc = regex("^[a-z]+", UTF8);
    assert!(find_anchored(&hc, "99abc", 2, 0).is_none());
    assert!(find_anchored(&hc, "99abc", 2, 2) == Some((2, 5)));
}

#[test]
fn edge_cases_const_count_full_pin_refusal_paragraph_wrap_escapes_and_prefilter_bounds() {
    // The program's own patterns are kept elsewhere; only their size counts against the
    // limit.
    let mut c = Cache::new(UTF8, false, lru::MAX_BYTES - 100_000);
    for i in 0..300 {
        c.get(format!("ev_{i}").as_bytes(), false).unwrap();
    }
    assert!(c.kept.len() <= lru::MAX_ENTRIES && c.kept.bytes() <= 100_000);

    // With all 256 entries held, one more fails and evicts none.
    let mut pc = Cache::new(UTF8, false, 0);
    let mut held: Vec<_> = (0..lru::MAX_ENTRIES)
        .map(|i| pc.get(format!("pin_{i}").as_bytes(), false).unwrap())
        .collect();
    let first = held.remove(0);
    let again = first.clone();
    assert!(matches!(pc.get(b"overflow", false), Err(Error::TooBig)));
    assert!(Rc::ptr_eq(&first, &pc.get(b"pin_0", false).unwrap()));
    // An entry held twice must be let go twice.
    drop(again);
    assert!(matches!(pc.get(b"overflow", false), Err(Error::TooBig)));
    let gone = Rc::downgrade(&first);
    drop(first);
    let h_ov = pc.get(b"overflow", false).unwrap();
    assert!(gone.strong_count() == 0 && find_from(&h_ov, "an overflow", 0) == Some((3, 11)));

    // paragraph_wrap: empty matches \n longest, literal matches \n or longest alternation
    assert!(find_one("", "\n", UTF8, false, true).unwrap() == Some((0, 1)));
    assert!(find_one("\nfoo", "a\nfoob", UTF8, false, true).unwrap() == Some((1, 5)));
    assert!(find_one("[ \t]+", "a\nb", UTF8, false, true).unwrap() == Some((1, 2)));

    // Escaped $, NUL, surrogate byte isolation, quantified empty/anchor groups, (a$)^
    assert!(find_one("foo\\$", "foo\x24bar", UTF8, false, false).unwrap() == Some((0, 4)));
    assert!(find_one("^foo\\$", "foo\x24bar", UTF8, false, false).unwrap() == Some((0, 4)));
    assert!(find_one("\\0", [0x61, 0x00, 0x62], UTF8, false, false).unwrap() == Some((1, 2)));
    assert!(
        find_one(b"\\x80", [0xc2, 0x80], UTF8, false, false)
            .unwrap()
            .is_none()
    );
    assert!(find_one(b"\\x80", [0x80], UTF8, false, false).unwrap() == Some((0, 1)));
    assert!(find_one(b"\\x80", [0xc2, 0x80], SINGLE, false, false).unwrap() == Some((1, 2)));
    // Encoding.Single must not truncate >0xff escapes (or surrogate NO_MATCH_CP) to a single byte
    assert!(
        find_one("\\u141", "A", SINGLE, false, false)
            .unwrap()
            .is_none()
    );
    assert!(
        find_one("\\ud800", [0xff], SINGLE, false, false)
            .unwrap()
            .is_none()
    );
    assert!(find_one("\\u141|b", "Ab", SINGLE, false, false).unwrap() == Some((1, 2)));
    assert!(find_one("\\uff", [0xff], SINGLE, false, false).unwrap() == Some((0, 1)));
    assert!(find_one("()+", "ab", UTF8, false, false).unwrap() == Some((0, 0)));
    assert!(find_one("(^)+", "ab", UTF8, false, false).unwrap() == Some((0, 0)));
    assert!(find_one("((a+))?", "aaa", UTF8, false, false).unwrap() == Some((0, 3)));
    assert!(find_one("[[.a.]]", "a", SINGLE, true, false).unwrap() == Some((0, 1)));
    assert!(is_regex_err("(a$)^", UTF8, false, false));
    assert!(is_regex_err("[[.z.]-[.a.]]", UTF8, false, false));
    assert!(is_regex_err("[a-[:digit:]]", UTF8, false, false));

    // 65-arm alternation falls back cleanly from Teddy (cap 64) to pkg/regex Aho-Corasick longest
    let mut alt65 = Vec::<u8>::new();
    for i in 0..64 {
        if i > 0 {
            alt65.push(b'|')
        }
        alt65.push(b'w');
        alt65.push_u64(i);
    }
    alt65.push_str("|w0long");
    assert!(find_one(&alt65[..], "xxw0longyy", UTF8, false, false).unwrap() == Some((2, 8)));

    // TeddyAlt gsub preserves leftmost-longest and & replacement;
    let (nt, st) = subst_one(
        "dog|doghouse",
        "[&]",
        "doghouse and dog",
        SubMode::Gsub,
        UTF8,
        false,
    )
    .unwrap();
    assert!(nt == 2 && st == "[doghouse] and [dog]");
    // Prefilter boundaries: 16 arms -> AnyOf, duplicates deduped, invalid UTF-8 -> Any, [0-9]+ERROR -> ReqLit(exact: false)
    let mut alt16 = Vec::<u8>::new();
    for i in 0..16 {
        if i > 0 {
            alt16.push(b'|')
        }
        alt16.push(b'k');
        alt16.push_u64(i);
    }
    let (p, exact) = extract_regex_prefilter(&alt16, UTF8);
    assert!(exact && matches!(p, Prefilter::AnyOf(v) if v.len() == 16));
    let of = |pat: &str| extract_regex_prefilter(pat, UTF8);
    assert!(of("dup|dup") == (lit("dup"), true));
    assert!(of("foo\\.bar") == (lit("foo.bar"), true));
    assert!(of("[0-9]+ERROR[0-9]+") == (lit("ERROR"), false));
    assert!(of("\\xc3").0 == Prefilter::Any);
    assert!(of("[z-a]").0 == Prefilter::Any);
    // Disjunctive required_literals must never collapse to a single unrequired arm
    let has = |s: &Vec<u8>| memmem::find(b"abb", s).is_some();
    match of("(ab|a)(b|bc)") {
        (Prefilter::Lit(s), _) => assert!(has(&s)),
        (Prefilter::AnyOf(v), exact) => assert!(!exact && v.iter().any(has)),
        _ => {}
    }
    assert!(!of("((foo|bar))+").1);
}

#[test]
fn regex_ere_byteset_promotion_utf_8_paragraph_wrap_guards_and_literal_pair_subst() {
    /// Whether a pattern is one byte of a set, and whether that repeats.
    fn byteset(pat: &str, utf8: bool, wrap: bool) -> Option<bool> {
        let re = Regex::new(pat.as_bytes(), utf8, false, wrap).unwrap();
        re.as_set().map(|(_, plus)| plus)
    }
    assert!(byteset("[0-9]+", UTF8, false) == Some(true));
    assert!(byteset("[,;:]", UTF8, true) == Some(false));
    assert!(find_one("[,;:]", "ab\ncd", UTF8, false, true).unwrap() == Some((2, 3)));

    // A negated class matches whole characters in UTF-8.
    assert!(byteset("[^a-z]", UTF8, false).is_none());
    assert!(byteset("[^a-z]", SINGLE, false) == Some(false));

    // A newline on its own is a match too, so runs of it do not repeat.
    assert!(byteset("[ ,]+", UTF8, true).is_none());

    // Alternatives of one byte each.
    assert!(byteset("a|b|c", UTF8, false) == Some(false));

    // A miss leaves the output alone; a hit handles `sub`, `gsub` and `&`.
    let h_lit = regex("needle", UTF8);
    let mut out = b"keep".to_vec();
    let max = usize::MAX;
    assert!(ere_subst_into(&h_lit, SubMode::Gsub, "X&Y", "no match here", &mut out, max) == Ok(0));
    assert!(eq(&out, "keep"));
    assert!(
        ere_subst_into(
            &h_lit,
            SubMode::Sub,
            "Z",
            "a needle and needle",
            &mut out,
            max
        ) == Ok(1)
    );
    assert!(eq(&out, "a Z and needle"));
    assert!(ere_subst_into(&h_lit, SubMode::Gsub, "[&]", "needle+needle", &mut out, max) == Ok(2));
    assert!(eq(&out, "[needle]+[needle]"));
}

#[test]
fn ere_subst_into_enforces_max_bytes_without_overflow_across_literal_general_and_paths() {
    let mut out = Vec::<u8>::new();
    out.push_str("keep");

    // Miss leaves out untouched even when src exceeds max_bytes.
    let h_sp = regex(" ", UTF8);
    assert!(ere_subst_into(&h_sp, SubMode::Gsub, "12345", "abcdef", &mut out, 2).unwrap() == 0);
    assert!(eq(&out[..], "keep"));

    // Literal plain gsub exact boundary succeeds; one byte over fails RuntimeError.
    assert!(ere_subst_into(&h_sp, SubMode::Gsub, "12", "   ", &mut out, 6).unwrap() == 3);
    assert!(eq(&out[..], "121212"));
    let lit_over = ere_subst_into(&h_sp, SubMode::Gsub, "12", "   ", &mut out, 5).is_err();
    assert!(lit_over);

    // Literal plain sub enforces cap on replacement and tail.
    let sub_over = ere_subst_into(&h_sp, SubMode::Sub, "1234", "a b", &mut out, 5).is_err();
    assert!(sub_over);

    // General regex gsub enforces cap.
    let h_re = regex("[ab]", UTF8);
    assert!(ere_subst_into(&h_re, SubMode::Gsub, "xy", "ab", &mut out, 4).unwrap() == 2);
    let re_over = ere_subst_into(&h_re, SubMode::Gsub, "xy", "ab", &mut out, 3).is_err();
    assert!(re_over);

    // & expansion enforces cap (and exact boundary succeeds).
    let h_w = regex("word", UTF8);
    assert!(ere_subst_into(&h_w, SubMode::Sub, "&&", "word", &mut out, 8).unwrap() == 1);
    assert!(eq(&out[..], "wordword"));
    let amp_over = ere_subst_into(&h_w, SubMode::Sub, "&&&", "word", &mut out, 8).is_err();
    assert!(amp_over);

    // Zero-length match expansion enforces cap including stepped byte.
    let h_emp = regex("", UTF8);
    let emp_over = ere_subst_into(&h_emp, SubMode::Gsub, "xx", "ab", &mut out, 7).is_err();
    assert!(emp_over);
    assert!(ere_subst_into(&h_emp, SubMode::Gsub, "xx", "ab", &mut out, 8).unwrap() == 3);
}

#[test]
fn extract_top_req_lits_intervals_after_non_literals_and_stacked_quantifiers_stay_sound() {
    let cases = [
        ("^[0-9]{4}-[0-9]{2}-[0-9]{2}$", "2026-12-20", true),
        ("HTTP [0-9]{3}", "HTTP 200", true),
        ("foo.{2}bar", "fooxxbar", true),
        ("foo(ab){2}", "fooabab", true),
        ("[0-9]{1,3}\\.[0-9]{1,3}", "192.168.1.1", true),
        ("ab[0-9]{2}cd", "ab12cd", true),
        ("abc+?XY", "abXY", true),
        ("abc+*XY", "abXY", true),
        ("abc{1}?XY", "abXY", true),
        ("abc{2,3}*XY", "abXY", true),
        ("abc+{0}XY", "abXY", true),
        ("abc+?de", "abde", true),
        ("abc{0,0}XY", "abXY", true),
        ("abc{0}+XY", "abXY", true),
        ("abc{1}{0}XY", "abXY", true),
        ("ab[0-9]{2}{3}cd", "ab123456cd", true),
        ("foo(ab){2}?bar", "foobar", true),
        ("foo}bar", "foo}bar", true),
        ("foo{bar}baz", "foo{bar}baz", true),
    ];
    for enc in [SINGLE, UTF8] {
        for (pat, rec, check_field) in cases {
            let lits = extract_top_req_lits(pat, enc);
            for ls in &lits {
                assert!(!ls.contains(&b'{'));
                assert!(!ls.contains(&b'}'));
                assert!(memmem::find(rec.as_bytes(), ls).is_some());
            }
            // Without a plan every record is looked at.
            let passes = |p: &Prefilter, rec: &str| match Plan::new(p) {
                Some(plan) => {
                    let rec = rec.as_bytes();
                    plan.matches(rec) && plan.first_hit(rec).is_some() && plan.matches_rest(rec)
                }
                None => true,
            };
            assert!(passes(&extract_regex_prefilter(pat, enc).0, rec));
            assert!(find_one(pat, rec, enc, false, false).unwrap().is_some());

            // Whole-record `/pat/` and field `$2 ~ /pat/` optimizer prefilter extraction.
            if check_field {
                let of = |src: String| compile_src(src, enc, false).unwrap().prefilter;
                assert!(passes(&of(format!("/{pat}/ {{ print }}")), rec));
                let field = of(format!("$2 ~ /{pat}/ {{ print }}"));
                assert!(passes(&field, &format!("lead\t{rec}")));
            }
        }
        // Invalid, reversed, oversized, and non-interval braces conservatively return empty runs.
        assert!(extract_top_req_lits("ab[0-9]{2,1}cd", enc).is_empty());
        assert!(extract_top_req_lits("ab[0-9]{999}cd", enc).is_empty());
        assert!(extract_top_req_lits("abc{2,1}XY", enc).is_empty());
        assert!(extract_top_req_lits("abc{999}XY", enc).is_empty());
        assert!(extract_top_req_lits("foo{bar}baz", enc).is_empty());
        assert!(extract_top_req_lits("ab[0-9]{bar}cd", enc).is_empty());
        // Valid interval/stacked-quantifier runs keep only guaranteed literal runs.
        let r_date = extract_top_req_lits("^[0-9]{4}-[0-9]{2}-[0-9]{2}$", enc);
        assert!(r_date.is_empty());
        let r_ab = extract_top_req_lits("ab[0-9]{2}cd", enc);
        assert!(r_ab.len() == 2 && eq(&r_ab[0][..], "ab") && eq(&r_ab[1][..], "cd"));
        let r_stk = extract_top_req_lits("abc+{0}XY", enc);
        assert!(r_stk.len() == 2 && eq(&r_stk[0][..], "ab") && eq(&r_stk[1][..], "XY"));
    }
}

/// Blood sizes the output ahead by its longest possible length, capped, with helpers that
/// guard their arithmetic. The buffer grows on demand here, so there is only its size to
/// check. A text without a match is copied instead of refused.
#[test]
fn ere_gsub_chunk_into_checked_cap_bounded_sparse_prealloc_streaming_growth_and_byteset_parity() {
    let h_z = regex("Z", SINGLE);
    let h_aa = regex("aa", SINGLE);
    let h_ab = regex("ab", SINGLE);
    let h_dot = regex("\\.", SINGLE);
    let h_dig = regex("[0-9]", SINGLE);
    let h_digp = regex("[0-9]+", SINGLE);
    let h_vow = regex("[aeiou]", SINGLE);
    let h_vowp = regex("[aeiou]+", SINGLE);

    // Literal needle length uses unescaped compiled bytes, not raw pattern length.
    assert!(h_z.as_literal().map(|f| f.needle().len()) == Some(1));
    assert!(h_aa.as_literal().map(|f| f.needle().len()) == Some(2));
    assert!(h_dot.as_literal().map(|f| f.needle().len()) == Some(1));
    assert!(h_dig.as_literal().map(|f| f.needle().len()).is_none());

    let mut repl = Vec::<u8>::new();
    repl.resize(4_096, b'X');
    let repl_s = &repl[..];

    // Sparse 64 KiB expanding literal: streams with bounded capacity, not ~256 MiB.
    let mut src64 = Vec::<u8>::new();
    src64.resize(65_536, b'a');
    {
        let sm = &mut src64[0..65_536];
        sm[100] = b'Z';
        sm[65_535] = b'\n';
    }
    let src64_s = &src64[..];
    let mut out64 = Vec::<u8>::new();
    let w64 = chunk_gsub(&h_z, repl_s, src64_s, &mut out64).unwrap();
    assert!(out64.capacity() <= 65_536 + 262_144);
    assert!(w64 == 65_536 - 1 + 4_096);
    let mut ref64 = Vec::<u8>::new();
    assert!(
        ere_subst_into(&h_z, SubMode::Gsub, repl_s, src64_s, &mut ref64, usize::MAX).unwrap() == 1
    );
    assert!(eq(&out64[0..w64], &ref64[..]));

    // Sparse 1 MiB expanding literal: streams with bounded capacity, not ~4 GiB.
    let mut src1m = Vec::<u8>::new();
    src1m.resize(1_048_576, b'a');
    {
        let sm = &mut src1m[0..1_048_576];
        sm[100] = b'Z';
        sm[1_048_575] = b'\n';
    }
    let src1m_s = &src1m[..];
    let mut out1m = Vec::<u8>::new();
    let w1m = chunk_gsub(&h_z, repl_s, src1m_s, &mut out1m).unwrap();
    assert!(out1m.capacity() <= 1_048_576 + 262_144);
    assert!(w1m == 1_048_576 - 1 + 4_096);
    let mut ref1m = Vec::<u8>::new();
    assert!(
        ere_subst_into(&h_z, SubMode::Gsub, repl_s, src1m_s, &mut ref1m, usize::MAX).unwrap() == 1
    );
    assert!(eq(&out1m[0..w1m], &ref1m[..]));

    // Multi-match streaming growth past initial n + 4 * grow reservation, with edge overlaps.
    let mut src_mm = Vec::<u8>::new();
    src_mm.resize(65_536, b'b');
    {
        let sm = &mut src_mm[0..65_536];
        sm[0] = b'a';
        sm[1] = b'a';
        sm[10] = b'a';
        sm[11] = b'a';
        sm[12] = b'a';
        sm[20] = b'a';
        sm[21] = b'a';
        sm[22] = b'a';
        sm[23] = b'a';
        for k in 0..20 {
            let p = 1_000 + k * 2_000;
            sm[p] = b'a';
            sm[p + 1] = b'a';
        }
        sm[65_534] = b'a';
        sm[65_535] = b'a';
    }
    let src_mm_s = &src_mm[..];
    let mut out_mm = Vec::<u8>::new();
    let w_mm = chunk_gsub(&h_aa, repl_s, src_mm_s, &mut out_mm).unwrap();
    assert!(out_mm.capacity() <= w_mm * 2 + 65_536);
    let mut ref_mm = Vec::<u8>::new();
    assert!(
        ere_subst_into(
            &h_aa,
            SubMode::Gsub,
            repl_s,
            src_mm_s,
            &mut ref_mm,
            usize::MAX
        )
        .unwrap()
            == 25
    );
    assert!(eq(&out_mm[0..w_mm], &ref_mm[..]));

    // Buffer reuse across bounded, streaming, shrinking, and miss (untouched).
    let mut out_r = Vec::<u8>::new();
    let wr1 = chunk_gsub(&h_ab, "XYZ", "ab_ab", &mut out_r).unwrap();
    assert!(eq(&out_r[0..wr1], "XYZ_XYZ"));
    let wr2 = chunk_gsub(&h_z, repl_s, src64_s, &mut out_r).unwrap();
    assert!(wr2 == w64 && eq(&out_r[0..wr2], &ref64[..]));
    assert!(chunk_gsub(&h_aa, repl_s, "bbbb", &mut out_r).is_none());
    assert!(out_r.len() == wr2);
    let wr3 = chunk_gsub(&h_ab, "XYZ", "ab_ab", &mut out_r).unwrap();
    assert!(eq(&out_r[0..wr3], "XYZ_XYZ"));
    let wr4 = chunk_gsub(&h_aa, "x", "aab", &mut out_r).unwrap();
    assert!(eq(&out_r[0..wr4], "xb"));

    // ByteSet streaming parity (contiguous range and non-contiguous bitmap, single and `+`).
    let mut src_bs = Vec::<u8>::new();
    src_bs.resize(65_536, b'b');
    {
        let sm = &mut src_bs[0..65_536];
        sm[0] = b'1';
        sm[1] = b'2';
        sm[50] = b'a';
        sm[51] = b'e';
        sm[52] = b'i';
        sm[1_000] = b'9';
        sm[2_000] = b'u';
        sm[65_534] = b'7';
        sm[65_535] = b'o';
    }
    let src_bs_s = &src_bs[..];
    let repl_bs = &repl_s[0..16];
    let bs_handles = [h_dig, h_digp, h_vow, h_vowp];
    for bh in &bs_handles {
        assert!(bh.as_set().is_some());
        let mut out_bs = Vec::<u8>::new();
        let w_bs = chunk_gsub(bh, repl_bs, src_bs_s, &mut out_bs).unwrap();
        assert!(out_bs.capacity() <= w_bs * 2 + 65_536);
        let mut ref_bs = Vec::<u8>::new();
        assert!(
            ere_subst_into(
                bh,
                SubMode::Gsub,
                repl_bs,
                src_bs_s,
                &mut ref_bs,
                usize::MAX
            )
            .unwrap()
                > 0
        );
        assert!(eq(&out_bs[0..w_bs], &ref_bs[..]));
        let mut miss = Vec::<u8>::new();
        miss.push_str("keep");
        assert!(chunk_gsub(bh, repl_bs, "bbbb", &mut miss).is_none());
        assert!(eq(&miss[..], "keep"));
    }
}

#[test]
fn lone_without_a_matching_is_treated_as_a_literal_character() {
    for enc in [UTF8, SINGLE] {
        let pfx = if enc == SINGLE { "(?s-u)" } else { "(?s)" };
        for posix in [false, true] {
            assert!((translate_ere(")", enc, posix, false).unwrap()) == format!("{pfx}\\x29"));
            assert!((translate_ere("a)", enc, posix, false).unwrap()) == format!("{pfx}a\\x29"));
            assert!((translate_ere("(a))", enc, posix, false).unwrap()) == format!("{pfx}a\\x29"));
            assert!((translate_ere(")(a)", enc, posix, false).unwrap()) == format!("{pfx}\\x29a"));
            assert!((translate_ere(")+", enc, posix, false).unwrap()) == format!("{pfx}\\x29+"));
            assert!(
                (translate_ere("){2,3}", enc, posix, false).unwrap())
                    == format!("{pfx}\\x29{{2,3}}")
            );
            assert!(
                (translate_ere("a)|b", enc, posix, false).unwrap()) == format!("{pfx}a\\x29|b")
            );
            assert!(
                (translate_ere(")", enc, posix, true).unwrap()) == format!("{pfx}(?:\\n|\\x29)")
            );

            assert!(find_one(")", "f(a) b", enc, posix, false).unwrap() == Some((3, 4)));
            assert!(find_one("a)", "f(a) b", enc, posix, false).unwrap() == Some((2, 4)));
            assert!(find_one("(a))", "xa)y", enc, posix, false).unwrap() == Some((1, 3)));
            assert!(find_one(")(a)", "x)ay", enc, posix, false).unwrap() == Some((1, 3)));
            assert!(find_one("())", "x)y", enc, posix, false).unwrap() == Some((1, 2)));
            assert!(find_one(")+", "a)))b", enc, posix, false).unwrap() == Some((1, 4)));
            assert!(find_one("a)*b", "ab", enc, posix, false).unwrap() == Some((0, 2)));
            assert!(find_one("a)?b", "a)b", enc, posix, false).unwrap() == Some((0, 3)));
            assert!(find_one("(a|b))", "xb)y", enc, posix, false).unwrap() == Some((1, 3)));
            assert!(find_one("){2}", "a)b))c", enc, posix, false).unwrap() == Some((3, 5)));
            assert!(find_one("a)|b", "xxa)yy", enc, posix, false).unwrap() == Some((2, 4)));
            assert!(find_one(")", "f(a b", enc, posix, false).unwrap().is_none());
            assert!(find_one(")", "a\nb", enc, posix, true).unwrap() == Some((1, 2)));
            assert!(find_one(")", "a)b", enc, posix, true).unwrap() == Some((1, 2)));

            let (n, out) = subst_one(")", "", "f(a) b)", SubMode::Gsub, enc, posix).unwrap();
            assert!(n == 2 && out == "f(a b");

            assert!(is_regex_err("(", enc, posix, false));
            assert!(is_regex_err(")(", enc, posix, false));
            assert!(is_regex_err("(a)b(", enc, posix, false));
            assert!(is_regex_err(")$^", enc, posix, false));
        }
    }
}

#[test]
fn equal_length_literal_substitution_patches_in_place_and_respects_plain_replacement_boundaries() {
    let alpha_lo = "abcdefghijklmnopqrstuvwx";
    let alpha_hi = "ABCDEFGHIJKLMNOPQRSTUVWX";
    let widths = [1, 2, 3, 4, 8, 9, 16, 17, 24];
    for m in widths {
        let pat = &alpha_lo[0..m];
        let repl = &alpha_hi[0..m];
        let (n0s, o0s) = subst_one(pat, repl, pat, SubMode::Sub, UTF8, false).unwrap();
        assert!(n0s == 1);
        assert!(o0s == repl);
        let (n0g, o0g) = subst_one(pat, repl, pat, SubMode::Gsub, UTF8, false).unwrap();
        assert!(n0g == 1);
        assert!(o0g == repl);

        let mut s_start = pat.to_string();
        s_start.push('!');
        let mut w_start = repl.to_string();
        w_start.push('!');
        let (n1, o1) = subst_one(pat, repl, &s_start, SubMode::Sub, UTF8, false).unwrap();
        assert!(n1 == 1);
        assert!(o1 == w_start);
        let (n1g, o1g) = subst_one(pat, repl, &s_start, SubMode::Gsub, UTF8, false).unwrap();
        assert!(n1g == 1);
        assert!(o1g == w_start);

        let mut s_mid = "_".to_string();
        s_mid.push_str(pat);
        s_mid.push('!');
        let mut w_mid = "_".to_string();
        w_mid.push_str(repl);
        w_mid.push('!');
        let (n2, o2) = subst_one(pat, repl, &s_mid, SubMode::Sub, UTF8, false).unwrap();
        assert!(n2 == 1);
        assert!(o2 == w_mid);
        let (n2g, o2g) = subst_one(pat, repl, &s_mid, SubMode::Gsub, UTF8, false).unwrap();
        assert!(n2g == 1);
        assert!(o2g == w_mid);

        let mut s_end = "_".to_string();
        s_end.push_str(pat);
        let mut w_end = "_".to_string();
        w_end.push_str(repl);
        let (n3, o3) = subst_one(pat, repl, &s_end, SubMode::Sub, UTF8, false).unwrap();
        assert!(n3 == 1);
        assert!(o3 == w_end);
        let (n3g, o3g) = subst_one(pat, repl, &s_end, SubMode::Gsub, UTF8, false).unwrap();
        assert!(n3g == 1);
        assert!(o3g == w_end);

        let mut s_adj = pat.to_string();
        s_adj.push_str(pat);
        s_adj.push_str(pat);
        let mut w_adj = repl.to_string();
        w_adj.push_str(repl);
        w_adj.push_str(repl);
        let (n4, o4) = subst_one(pat, repl, &s_adj, SubMode::Gsub, UTF8, false).unwrap();
        assert!(n4 == 3);
        assert!(o4 == w_adj);
        let mut w_sub = repl.to_string();
        w_sub.push_str(pat);
        w_sub.push_str(pat);
        let (n4s, o4s) = subst_one(pat, repl, &s_adj, SubMode::Sub, UTF8, false).unwrap();
        assert!(n4s == 1);
        assert!(o4s == w_sub);
    }
    let (n_ov, o_ov) = subst_one("aa", "bb", "aaa", SubMode::Gsub, UTF8, false).unwrap();
    assert!(n_ov == 1);
    assert!(o_ov == "bba");
    let (n_ovs, o_ovs) = subst_one("aa", "bb", "aaa", SubMode::Sub, UTF8, false).unwrap();
    assert!(n_ovs == 1);
    assert!(o_ovs == "bba");
    let (n_ne1, o_ne1) = subst_one("ab", "\\&", "xaby", SubMode::Gsub, UTF8, false).unwrap();
    assert!(n_ne1 == 1);
    assert!(o_ne1 == "x&y");
    let (n_ne2, o_ne2) = subst_one("ab", "&!", "xaby", SubMode::Gsub, UTF8, false).unwrap();
    assert!(n_ne2 == 1);
    assert!(o_ne2 == "xab!y");
    let (n_ne3, o_ne3) = subst_one(
        "abcdefgh",
        "ppppppp&",
        "xabcdefghy",
        SubMode::Gsub,
        UTF8,
        false,
    )
    .unwrap();
    assert!(n_ne3 == 1);
    assert!(o_ne3 == "xpppppppabcdefghy");

    for pl in [
        "",
        "p",
        "ppppppp",
        "pppppppp",
        "ppppppppp",
        "pppppppppppppppp",
    ] {
        assert!(is_plain(pl));
    }
    assert!(!is_plain("&"));
    assert!(!is_plain("&ppppppp"));
    assert!(!is_plain("ppppppp&"));
    assert!(!is_plain("&pppppppp"));
    assert!(!is_plain("pppppppp&"));
    assert!(!is_plain("ppppppppppppppp&"));
    assert!(!is_plain("\\&"));
    assert!(!is_plain("\\"));
    assert!(!is_plain("pppppp\\&"));
    assert!(!is_plain("ppppppp\\&"));
    assert!(!is_plain("ppppppp\\"));
    assert!(!is_plain("pppppppp\\"));
    assert!(!is_plain("pppppp\\\\"));

    let plain_lens = [0, 1, 7, 8, 9, 16];
    for n in plain_lens {
        let mut plain_s = "".to_string();
        for _ in 0..n {
            plain_s.push('p')
        }
        let mut w_lit = "a".to_string();
        w_lit.push_str(&plain_s);
        w_lit.push('c');
        let (nl, ol) = subst_one("b", &plain_s, "abc", SubMode::Sub, UTF8, false).unwrap();
        assert!(nl == 1);
        assert!(ol == w_lit);
        let mut w_re = "x".to_string();
        w_re.push_str(&plain_s);
        w_re.push('y');
        let (nr, og) = subst_one("[0-9]+", &plain_s, "x12y", SubMode::Sub, UTF8, false).unwrap();
        assert!(nr == 1);
        assert!(og == w_re);
    }

    let amp_pads = [(0, 0), (0, 7), (7, 0), (0, 8), (8, 0)];
    for (ap, asuf) in amp_pads {
        let mut rep = "".to_string();
        for _ in 0..ap {
            rep.push('p')
        }
        rep.push('&');
        for _ in 0..asuf {
            rep.push('p')
        }
        let mut w_lit = "a".to_string();
        for _ in 0..ap {
            w_lit.push('p')
        }
        w_lit.push('b');
        for _ in 0..asuf {
            w_lit.push('p')
        }
        w_lit.push('c');
        let (nl, ol) = subst_one("b", &rep, "abc", SubMode::Sub, UTF8, false).unwrap();
        assert!(nl == 1);
        assert!(ol == w_lit);
        let mut w_re = "x".to_string();
        for _ in 0..ap {
            w_re.push('p')
        }
        w_re.push_str("12");
        for _ in 0..asuf {
            w_re.push('p')
        }
        w_re.push('y');
        let (nr, og) = subst_one("[0-9]+", &rep, "x12y", SubMode::Sub, UTF8, false).unwrap();
        assert!(nr == 1);
        assert!(og == w_re);
    }

    let bs = "\\".to_string();
    let mut two_bs = bs.to_string();
    two_bs.push_str(&bs);

    let esc_pads = [0, 6, 7, 8];
    for pad in esc_pads {
        let mut rep_a = "".to_string();
        for _ in 0..pad {
            rep_a.push('p')
        }
        rep_a.push_str(&bs);
        rep_a.push('&');
        let mut wl = "a".to_string();
        for _ in 0..pad {
            wl.push('p')
        }
        wl.push('&');
        wl.push('c');
        let (nl, ol) = subst_one("b", &rep_a, "abc", SubMode::Sub, UTF8, false).unwrap();
        assert!(nl == 1);
        assert!(ol == wl);
        let mut wr = "x".to_string();
        for _ in 0..pad {
            wr.push('p')
        }
        wr.push('&');
        wr.push('y');
        let (nr, og) = subst_one("[0-9]+", &rep_a, "x12y", SubMode::Sub, UTF8, false).unwrap();
        assert!(nr == 1);
        assert!(og == wr);

        let mut rep_b = "".to_string();
        for _ in 0..pad {
            rep_b.push('p')
        }
        rep_b.push_str(&bs);
        rep_b.push_str(&bs);
        let mut wl2 = "a".to_string();
        for _ in 0..pad {
            wl2.push('p')
        }
        wl2.push_str(&two_bs);
        wl2.push('c');
        let (nl2, ol2) = subst_one("b", &rep_b, "abc", SubMode::Sub, UTF8, false).unwrap();
        assert!(nl2 == 1);
        assert!(ol2 == wl2);
        let mut wr2 = "x".to_string();
        for _ in 0..pad {
            wr2.push('p')
        }
        wr2.push_str(&two_bs);
        wr2.push('y');
        let (nr2, og2) = subst_one("[0-9]+", &rep_b, "x12y", SubMode::Sub, UTF8, false).unwrap();
        assert!(nr2 == 1);
        assert!(og2 == wr2);

        let mut wl2p = "a".to_string();
        for _ in 0..pad {
            wl2p.push('p')
        }
        wl2p.push_str(&bs);
        wl2p.push('c');
        let (nl2p, ol2p) = subst_one("b", &rep_b, "abc", SubMode::Sub, UTF8, true).unwrap();
        assert!(nl2p == 1);
        assert!(ol2p == wl2p);
        let mut wr2p = "x".to_string();
        for _ in 0..pad {
            wr2p.push('p')
        }
        wr2p.push_str(&bs);
        wr2p.push('y');
        let (nr2p, og2p) = subst_one("[0-9]+", &rep_b, "x12y", SubMode::Sub, UTF8, true).unwrap();
        assert!(nr2p == 1);
        assert!(og2p == wr2p);
    }

    let (ns, out_s) = subst_one("aaaa", "bb", "xaaaay", SubMode::Sub, UTF8, false).unwrap();
    assert!(ns == 1);
    assert!(out_s == "xbby");
    let (ng, og) = subst_one("aa", "b", "aaaa", SubMode::Gsub, UTF8, false).unwrap();
    assert!(ng == 2);
    assert!(og == "bb");
    let (ne, oe) = subst_one("a", "", "banana", SubMode::Gsub, UTF8, false).unwrap();
    assert!(ne == 3);
    assert!(oe == "bnn");

    let h_b = regex("b", UTF8);
    let h_a = regex("a", UTF8);
    let h_dig = regex("[0-9]+", UTF8);
    let mut out = Vec::<u8>::new();
    out.push_str("STALE");
    let n_hit = ere_subst_into(&h_b, SubMode::Sub, "B", "abc", &mut out, usize::MAX).unwrap();
    assert!(n_hit == 1);
    assert!(eq(&out[..], "aBc"));
    out.clear();
    out.push_str("STALE");
    let n_miss = ere_subst_into(&h_b, SubMode::Sub, "B", "zzz", &mut out, usize::MAX).unwrap();
    assert!(n_miss == 0);
    assert!(eq(&out[..], "STALE"));
    out.clear();
    out.push_str("STALE");
    let n_rhit = ere_subst_into(&h_dig, SubMode::Sub, "N", "x12y", &mut out, usize::MAX).unwrap();
    assert!(n_rhit == 1);
    assert!(eq(&out[..], "xNy"));
    out.clear();
    out.push_str("STALE");
    let n_rmiss = ere_subst_into(&h_dig, SubMode::Sub, "N", "abc", &mut out, usize::MAX).unwrap();
    assert!(n_rmiss == 0);
    assert!(eq(&out[..], "STALE"));

    let src9 = "a12345678";
    out.clear();
    let n_max = ere_subst_into(&h_a, SubMode::Gsub, "b", src9, &mut out, 9).unwrap();
    assert!(n_max == 1);
    assert!(eq(&out[..], "b12345678"));
    out.clear();
    let max_fail = ere_subst_into(&h_a, SubMode::Gsub, "b", src9, &mut out, 8);
    assert!(max_fail.is_err());
}
