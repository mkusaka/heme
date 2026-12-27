//! Tests for the linear-time `O(m * n)` PikeVM backend, capture API, template expansion,
//! `Matcher` routing (lazy / multiline / mixed-anchor), and Unicode 16.0.0 `\p{...}` script wiring.
use super::*;
use crate::*;

pub(crate) fn pk_refused(pat: &str) -> bool {
    match (|| {
        let _ = Matcher::compile(pat, CompileOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    }
}

pub(crate) fn pk_spans_fmt(xs: &[Span]) -> String {
    let mut out = String::new();
    for i in 0..xs.len() {
        if i > 0 {
            out.push_str(",");
        }
        let sp = xs[i];
        out.push_str(&format!("{}-{}", sp.lo, sp.hi));
    }
    out
}

pub(crate) fn pk_push_str(b: &mut Vec<u8>, s: &str) {
    let at = b.len();
    for _i in 0..s.len() {
        b.push(0);
    }
    b[at..at + s.len()].copy_from_slice(&s.as_bytes()[0..0 + s.len()]);
}

pub(crate) fn pk_span_eq(a: Option<Span>, b: Option<Span>) -> bool {
    match a {
        None => b.is_none(),
        Some(sa) => match b {
            Some(sb) => sa.lo == sb.lo && sa.hi == sb.hi,
            None => false,
        },
    }
}

pub(crate) fn pk_spans_eq(a: &[Span], b: &[Span]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() {
        let sa = a[i];
        let sb = b[i];
        if sa.lo != sb.lo || sa.hi != sb.hi {
            return false;
        }
    }
    true
}

#[test]
fn pike_numbered_and_named_captures_on_flat_dfa_matcher() {
    let m = Matcher::compile(
        "(?P<y>\\d{4})-(?<m>\\d{2})-(?<d>\\d{2})",
        CompileOptions::default(),
    )
    .unwrap();
    // Simple capture patterns stay on the flat byte DFA for is_match/find!
    assert!(m.has_flat_dfa());
    let names = m.capture_names();
    assert!(names.len() == 3 && names[0] == "y" && names[1] == "m" && names[2] == "d");
    assert!(matches!(m.capture_index("y"), Some(1)));
    assert!(matches!(m.capture_index("m"), Some(2)));
    assert!(matches!(m.capture_index("d"), Some(3)));
    assert!(m.capture_index("missing").is_none());
    assert!(m.capture_index("").is_none());
    let hay = "dates: 2026-12-07 and 1999-01-31!".to_string();
    match m.captures(&hay) {
        Some(c) => {
            assert_eq!(c.len(), 4);
            assert!(matches!(c.get(0), Some(Span { lo: 7, hi: 17 })));
            assert!(matches!(c.group(0), Some((7, 17))));
            assert!(matches!(c.name("y"), Some(Span { lo: 7, hi: 11 })));
            assert!(matches!(c.named("m"), Some((12, 14))));
            assert!(matches!(c.name("d"), Some(Span { lo: 15, hi: 17 })));
            assert!(c.name("nope").is_none());
            assert!(c.get(4).is_none());
            assert!(c.text(&hay, 0).as_deref() == Some("2026-12-07"));
            assert!(c.text(&hay, 1).as_deref() == Some("2026"));
            assert!(c.text(&hay, 2).as_deref() == Some("12"));
            assert!(c.text(&hay, 3).as_deref() == Some("07"));
            assert!(c.text(&hay, 4).is_none());
        }
        None => {
            unreachable!();
        }
    }
    // captures_at skips first match.
    match m.captures_at(&hay, 17) {
        Some(c2) => {
            assert!(c2.text(&hay, 0).as_deref() == Some("1999-01-31"));
            assert!(c2.text(&hay, 1).as_deref() == Some("1999"));
        }
        None => {
            unreachable!();
        }
    }
    assert!(m.captures_at(&hay, hay.len() + 1).is_none());
    // captures_all collects every non-overlapping match in order.
    let all = m.captures_all(&hay);
    assert_eq!(all.len(), 2);
    assert!(all[0].text(&hay, 0).as_deref() == Some("2026-12-07"));
    assert!(all[1].text(&hay, 0).as_deref() == Some("1999-01-31"));
    assert!(all[1].text(&hay, 3).as_deref() == Some("31"));
}

#[test]
fn pike_optional_unmatched_nested_failed_branch_repeated_last_win_and_leftmost_first_captures() {
    // Optional unmatched group yields None.
    let m_opt = Matcher::compile("(a)?(b)", CompileOptions::default()).unwrap();
    match m_opt.captures("b") {
        Some(c) => {
            assert_eq!(c.len(), 3);
            assert!(matches!(c.get(0), Some(Span { lo: 0, hi: 1 })));
            assert!(c.get(1).is_none());
            assert!(c.text("b", 1).is_none());
            assert!(c.text("b", 2).as_deref() == Some("b"));
        }
        None => {
            unreachable!();
        }
    }
    // Nested captures preserve open-paren order, including unnamed slots.
    let m_nest = Matcher::compile("(?<outer>(a)(?<inner>b))", CompileOptions::default()).unwrap();
    let nn = m_nest.capture_names();
    assert!(nn.len() == 3 && nn[0] == "outer" && nn[1] == "" && nn[2] == "inner");
    match m_nest.captures("zzabqq") {
        Some(c) => {
            assert!(c.text("zzabqq", 1).as_deref() == Some("ab"));
            assert!(c.text("zzabqq", 2).as_deref() == Some("a"));
            assert!(c.text("zzabqq", 3).as_deref() == Some("b"));
            assert!(matches!(c.name("outer"), Some(Span { lo: 2, hi: 4 })));
            assert!(matches!(c.name("inner"), Some(Span { lo: 3, hi: 4 })));
        }
        None => {
            unreachable!();
        }
    }
    // A partially matched optional branch must not leak inner capture slots when it fails.
    let m_fail = Matcher::compile("((a)c)?ab", CompileOptions::default()).unwrap();
    match m_fail.captures("ab") {
        Some(c) => {
            assert!(matches!(c.get(0), Some(Span { lo: 0, hi: 2 })));
            assert!(c.get(1).is_none());
            assert!(c.get(2).is_none());
        }
        None => {
            unreachable!();
        }
    }
    // Repeated capture keeps the last iteration's span.
    let m_rep = Matcher::compile("(a|b)+", CompileOptions::default()).unwrap();
    match m_rep.captures("aabba") {
        Some(c) => {
            assert!(matches!(c.get(0), Some(Span { lo: 0, hi: 5 })));
            assert!(matches!(c.get(1), Some(Span { lo: 4, hi: 5 })));
        }
        None => {
            unreachable!();
        }
    }
    // Capture inside alternation inside repeat retains most recent match (Perl/Rust regex).
    let m_keep = Matcher::compile("(?:(a)|b)+", CompileOptions::default()).unwrap();
    match m_keep.captures("ab") {
        Some(c) => {
            assert!(matches!(c.get(0), Some(Span { lo: 0, hi: 2 })));
            assert!(matches!(c.get(1), Some(Span { lo: 0, hi: 1 })));
        }
        None => {
            unreachable!();
        }
    }
    // Classic leftmost-first priority: (a|ab)(c|bc) on "abc" -> ("a", "bc").
    let m_pri = Matcher::compile("(a|ab)(c|bc)", CompileOptions::default()).unwrap();
    match m_pri.captures("abc") {
        Some(c) => {
            assert!(c.text("abc", 1).as_deref() == Some("a"));
            assert!(c.text("abc", 2).as_deref() == Some("bc"));
        }
        None => {
            unreachable!();
        }
    }
    // Standalone Pike leftmost-first alternation: a|ab -> 0..1, ab|a -> 0..2.
    let p1 = pike_unicode("a|ab").unwrap();
    let mut w1 = p1.work();
    assert!(matches!(
        find_first_bytes(&p1, &mut w1, "ab".as_bytes(), 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    let p2 = pike_unicode("ab|a").unwrap();
    let mut w2 = p2.work();
    assert!(matches!(
        find_first_bytes(&p2, &mut w2, "ab".as_bytes(), 0),
        Some(Span { lo: 0, hi: 2 })
    ));
    // Empty capture group on empty input.
    match Matcher::compile("()", CompileOptions::default())
        .unwrap()
        .captures("")
    {
        Some(c) => {
            assert!(matches!(c.get(0), Some(Span { lo: 0, hi: 0 })));
            assert!(matches!(c.get(1), Some(Span { lo: 0, hi: 0 })));
        }
        None => {
            unreachable!();
        }
    }
}

#[test]
fn pike_lazy_quantifiers_u_swap_greed_whole_string_matches_and_utf_8_empty_advance() {
    let m_star = Matcher::compile("a*?", CompileOptions::default()).unwrap();
    assert!(!m_star.has_flat_dfa());
    assert!(is_match(&m_star, "aaa"));
    assert!(matches!(find(&m_star, "aaa"), Some(Span { lo: 0, hi: 0 })));
    // Whole-string matches() must still accept "aaa" even though find() is lazy!
    assert!(m_star.matches("") && m_star.matches("aaa") && !m_star.matches("aab"));
    let m_q = Matcher::compile("\".*?\"", CompileOptions::default()).unwrap();
    let qhay = "\"a\" \"b\" \"\"".to_string();
    assert_eq!(pk_spans_fmt(&find_all(&m_q, &qhay)), "0-3,4-7,8-10");
    assert!(matches!(
        find_at(&m_q, &qhay, 3),
        Some(Span { lo: 4, hi: 7 })
    ));
    // (?U) flips default greediness; ? flips it back to greedy!
    let m_u = Matcher::compile("(?U)a+", CompileOptions::default()).unwrap();
    let m_ug = Matcher::compile("(?U)a+?", CompileOptions::default()).unwrap();
    assert!(!m_u.has_flat_dfa() && m_ug.has_flat_dfa());
    assert!(matches!(find(&m_u, "aaaa"), Some(Span { lo: 0, hi: 1 })));
    assert_eq!(pk_spans_fmt(&find_all(&m_u, "aaa")), "0-1,1-2,2-3");
    assert!(matches!(find(&m_ug, "aaaa"), Some(Span { lo: 0, hi: 4 })));
    // Bounded lazy repeat {2,5}?.
    let m_rng = Matcher::compile("a{2,5}?", CompileOptions::default()).unwrap();
    assert!(matches!(find(&m_rng, "aaaaa"), Some(Span { lo: 0, hi: 2 })));
    assert_eq!(pk_spans_fmt(&find_all(&m_rng, "aaaaa")), "0-2,2-4");
    assert!(
        m_rng.matches("aa")
            && m_rng.matches("aaaaa")
            && !m_rng.matches("a")
            && !m_rng.matches("aaaaaa")
    );
    let m_rng_b = Matcher::compile("a{2,5}?b", CompileOptions::default()).unwrap();
    assert!(matches!(
        find(&m_rng_b, "aaaab"),
        Some(Span { lo: 0, hi: 5 })
    ));
    assert!(matches!(
        find(&m_rng_b, "aaaaaab"),
        Some(Span { lo: 1, hi: 7 })
    ));
    // Lazy optional ??.
    let m_opt = Matcher::compile("a??b", CompileOptions::default()).unwrap();
    assert!(matches!(find(&m_opt, "ab"), Some(Span { lo: 0, hi: 2 })));
    assert!(matches!(
        find(
            &Matcher::compile("a??", CompileOptions::default()).unwrap(),
            "a"
        ),
        Some(Span { lo: 0, hi: 0 })
    ));
    // Lazy capture extraction.
    let m_tag = Matcher::compile(
        "<(?<tag>[^>]+?)>(?<body>.*?)</[^>]+?>",
        CompileOptions::default(),
    )
    .unwrap();
    let html = "<b>hi</b><i>ok</i>".to_string();
    let hits = m_tag.captures_all(&html);
    assert_eq!(hits.len(), 2);
    assert!(matches!(hits[0].name("tag"), Some(Span { lo: 1, hi: 2 })));
    assert!(hits[0].text(&html, 2).as_deref() == Some("hi"));
    assert!(hits[1].text(&html, 1).as_deref() == Some("i"));
    assert!(hits[1].text(&html, 2).as_deref() == Some("ok"));
    // Empty-match advance steps full multi-byte UTF-8 scalars (never mid-scalar).
    // "é" (2B) + "漢" (3B) + "😀" (4B) = 9 bytes -> boundaries 0, 2, 5, 9.
    assert_eq!(pk_spans_fmt(&find_all(&m_star, "é漢😀")), "0-0,2-2,5-5,9-9");
    let empty_caps = m_star.captures_all("é漢😀");
    assert_eq!(empty_caps.len(), 4);
    assert!(matches!(empty_caps[1].get(0), Some(Span { lo: 2, hi: 2 })));
    assert!(matches!(empty_caps[2].get(0), Some(Span { lo: 5, hi: 5 })));
    assert!(matches!(empty_caps[3].get(0), Some(Span { lo: 9, hi: 9 })));
}

#[test]
fn pike_m_multiline_anchors_mixed_foo_bar_and_a_z_inside_m() {
    let ml = Matcher::compile("(?m)^foo$", CompileOptions::default()).unwrap();
    assert!(!ml.has_flat_dfa());
    let txt = "foo\nbar\nfoobar\nfoo\nfoo".to_string();
    assert!(is_match(&ml, &txt));
    assert_eq!(pk_spans_fmt(&find_all(&ml, &txt)), "0-3,15-18,19-22");
    assert!(matches!(
        find_at(&ml, &txt, 1),
        Some(Span { lo: 15, hi: 18 })
    ));
    assert!(ml.matches("foo") && !ml.matches("foo\nfoo"));
    // Empty lines under (?m)^$.
    let ml_empty = Matcher::compile("(?m)^$", CompileOptions::default()).unwrap();
    assert_eq!(pk_spans_fmt(&find_all(&ml_empty, "a\n\nb")), "2-2");
    assert_eq!(pk_spans_fmt(&find_all(&ml_empty, "")), "0-0");
    // \A and \z remain whole-text anchors even inside (?m).
    let m_a = Matcher::compile("(?m)\\Afoo$", CompileOptions::default()).unwrap();
    assert_eq!(pk_spans_fmt(&find_all(&m_a, "foo\nfoo")), "0-3");
    assert!(find(&m_a, "x\nfoo").is_none());
    let m_z = Matcher::compile("(?m)^foo\\z", CompileOptions::default()).unwrap();
    assert_eq!(pk_spans_fmt(&find_all(&m_z, "foo\nfoo")), "4-7");
    assert!(find(&m_z, "foo\nx").is_none());
    // Mid-pattern multiline anchor.
    let m_mid = Matcher::compile("(?m)a\\n^b", CompileOptions::default()).unwrap();
    assert!(matches!(
        find(&m_mid, "xa\nby"),
        Some(Span { lo: 1, hi: 4 })
    ));
    // Mixed anchor: ^foo|bar, foo|^bar, (^foo|bar)baz.
    let mx1 = Matcher::compile("^foo|bar", CompileOptions::default()).unwrap();
    assert!(!mx1.has_flat_dfa());
    assert_eq!(
        pk_spans_fmt(&find_all(&mx1, "foo bar foo bar")),
        "0-3,4-7,12-15"
    );
    assert!(find(&mx1, "xfoo").is_none());
    assert!(!is_match(&mx1, "xfoo") && is_match(&mx1, "xbar"));
    assert!(matches!(
        find_at(&mx1, "foobar", 1),
        Some(Span { lo: 3, hi: 6 })
    ));
    assert!(mx1.matches("foo") && mx1.matches("bar") && !mx1.matches("xbar"));
    let mx2 = Matcher::compile("foo|^bar", CompileOptions::default()).unwrap();
    assert_eq!(pk_spans_fmt(&find_all(&mx2, "bar foo bar")), "0-3,4-7");
    let mx3 = Matcher::compile("(^foo|bar)baz", CompileOptions::default()).unwrap();
    assert!(matches!(find(&mx3, "foobaz"), Some(Span { lo: 0, hi: 6 })));
    assert!(find(&mx3, "xfoobaz").is_none());
    assert!(matches!(find(&mx3, "xbarbaz"), Some(Span { lo: 1, hi: 7 })));
    // Whole-word Matcher.compile(..., word: true) routes cleanly through PikeVM for lazy & multiline patterns.
    let mw = Matcher::compile(
        "a+?",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(find(&mw, "baaa a"), Some(Span { lo: 5, hi: 6 })));
    assert!(matches!(find(&mw, "aa"), Some(Span { lo: 0, hi: 2 })));
    // Anchored lazy pattern respects byte-0 pin on find_at/captures_at.
    let mal = Matcher::compile("^a+?", CompileOptions::default()).unwrap();
    assert!(matches!(find(&mal, "aaa"), Some(Span { lo: 0, hi: 1 })));
    assert!(find_at(&mal, "aaa", 1).is_none());
    assert!(mal.captures_at("aaa", 1).is_none());
}

#[test]
fn pike_unicode_16_0_0_p_and_p_scripts_binary_props_inner_negation_and_smart_case() {
    assert!(whole_uni("\\p{Greek}+", "ΑλφαΩμέγα") && !whole_uni("\\p{Greek}", "A"));
    assert!(whole_uni("\\p{Han}+", "日本語漢字") && !whole_uni("\\p{Han}", "あ"));
    assert!(whole_uni("\\p{Hiragana}+", "ひらがな") && !whole_uni("\\p{Hiragana}", "カタカナ"));
    assert!(whole_uni("\\p{Katakana}+", "カタカナ") && !whole_uni("\\p{Katakana}", "ひらがな"));
    assert!(whole_uni("\\p{Cyrillic}+", "Привет") && !whole_uni("\\p{Cyrillic}", "Hello"));
    assert!(whole_uni("\\p{Arabic}+", "مرحبا") && !whole_uni("\\p{Arabic}", "a"));
    assert!(whole_uni("\\p{Hebrew}+", "שלום") && !whole_uni("\\p{Hebrew}", "a"));
    assert!(whole_uni("\\p{Devanagari}+", "नमस्ते") && !whole_uni("\\p{Devanagari}", "a"));
    assert!(whole_uni("\\p{Thai}+", "สวัสดี") && !whole_uni("\\p{Thai}", "a"));
    assert!(whole_uni("\\p{Latin}+", "CaféRésumé") && !whole_uni("\\p{Latin}", "α"));
    assert!(whole_uni("\\p{sc=Greek}+", "βγ") && whole_uni("\\p{Script=Latin}+", "abc"));
    assert!(whole_uni("\\p{sc=Hiragana}+", "あいう") && whole_uni("\\p{Script=Cyrillic}+", "мир"));
    // Binary & UTS #18 properties, standalone and inside [...].
    assert!(whole_uni("\\p{ASCII}+", "abc123!~") && !whole_uni("\\p{ASCII}", "é"));
    assert!(whole_uni("\\P{ASCII}+", "éα漢😀") && !whole_uni("\\P{ASCII}", "z"));
    assert!(whole_uni("\\p{Uppercase}+", "ABCÉΩЖ") && !whole_uni("\\p{Uppercase}", "a"));
    assert!(whole_uni("\\p{Lowercase}+", "abcéωж") && !whole_uni("\\p{Lowercase}", "A"));
    assert!(whole_uni("\\p{Alphabetic}+", "abcÉα漢あ") && !whole_uni("\\p{Alphabetic}", "5"));
    assert!(whole_uni("\\p{White_Space}+", " \t\n 　"));
    assert!(whole_uni("\\p{Hex_Digit}+", "09afAF０Ｆ") && !whole_uni("\\p{Hex_Digit}", "g"));
    assert!(whole_uni("\\p{Assigned}", "漢") && !whole_uni("\\p{Assigned}", "͸"));
    assert!(
        whole_uni("[\\p{Greek}\\p{Han}]+", "α漢β字") && !whole_uni("[\\p{Greek}\\p{Han}]", "a")
    );
    assert!(whole_uni("[\\P{ASCII}_]+", "é_漢") && !whole_uni("[\\P{ASCII}_]", "a"));
    // Inner negation: \p{^...}, \P{^...}, \p{sc!=...}.
    assert!(whole_uni("\\p{^ASCII}", "é") && !whole_uni("\\p{^ASCII}", "a"));
    assert!(whole_uni("\\P{^ASCII}", "a") && !whole_uni("\\P{^ASCII}", "é"));
    assert!(whole_uni("\\p{sc!=Greek}", "a") && !whole_uni("\\p{sc!=Greek}", "α"));
    // Smart-case has_upper_literal for Uppercase / Upper (LM3 normalized), cleared under (?i).
    assert!(analyze("\\p{Uppercase}").unwrap().has_upper_literal);
    assert!(analyze("\\p{Upper}").unwrap().has_upper_literal);
    assert!(analyze("\\p{UPPER_CASE}").unwrap().has_upper_literal);
    assert!(analyze("[\\p{Uppercase}]").unwrap().has_upper_literal);
    assert!(!analyze("(?i)\\p{Uppercase}").unwrap().has_upper_literal);
    assert!(!analyze("(?i)\\p{Upper}").unwrap().has_upper_literal);
    assert!(!analyze("\\p{Lowercase}").unwrap().has_upper_literal);
    assert!(!analyze("\\p{Greek}").unwrap().has_upper_literal);
    assert!(
        Matcher::compile("\\p{Emoji}", CompileOptions::default())
            .unwrap()
            .matches("😀")
    );
    assert!(
        !Matcher::compile("\\p{Emoji}", CompileOptions::default())
            .unwrap()
            .matches("a")
    );
    assert!(
        Matcher::compile("\\p{Extended_Pictographic}", CompileOptions::default())
            .unwrap()
            .matches("🚀")
    );
    assert!(
        Matcher::compile("\\p{Letter}+", CompileOptions::default())
            .unwrap()
            .matches("café")
    );
    // Unknown or invalid properties stay cleanly refused.
    assert!(pk_refused("\\p{NotAProperty}"));
    assert!(pk_refused("\\p{sc=ASCII}"));
    assert!(pk_refused("\\p{^}"));
    assert!(pk_refused("\\p{sc!=}"));
    assert!(pk_refused("\\p{!=Greek}"));
    assert!(pk_refused("(?-u)\\p{Greek}"));
}

#[test]
fn pike_replacement_template_expand_template_and_validate_template() {
    let p = pike_unicode("(?<y>\\d{4})-(\\d{2})(?:-(?<d>\\d{2}))?").unwrap();
    let mut w = p.work();
    let hay = "2026-12-07".to_string();
    let cap = match captures(&p, &mut w, &hay) {
        Some(value) => value,
        None => {
            unreachable!();
            return;
        }
    };
    assert_eq!(
        to_str(&expand_template(
            "$$|$0|${0}|$y|${y}|$2|${2}x|$d|$2foo|$99",
            hay.as_bytes(),
            &cap
        ))
        .unwrap(),
        "$|2026-12-07|2026-12-07|2026|2026|12|12x|07||"
    );
    // Unclosed ${ stays literal in expand_template (rg -r).
    assert_eq!(
        to_str(&expand_template("a${unclosed $y", hay.as_bytes(), &cap)).unwrap(),
        "a${unclosed 2026"
    );
    assert_eq!(
        to_str(&expand_template("end$", hay.as_bytes(), &cap)).unwrap(),
        "end$"
    );
    assert_eq!(
        to_str(&expand_template("$ $y", hay.as_bytes(), &cap)).unwrap(),
        "$ 2026"
    );
    // Unmatched optional group expands to "".
    let cap2 = match captures(&p, &mut w, "2026-12") {
        Some(value) => value,
        None => {
            unreachable!();
            return;
        }
    };
    let mut acc = Vec::new();
    acc.extend_from_slice("v=".as_bytes());
    expand_template_into("$y/$2/[$d]", "2026-12".as_bytes(), &cap2, &mut acc);
    assert_eq!(to_str(&acc).unwrap(), "v=2026/12/[]");
    // validate_template checks bounds, names, unclosed ${, empty ${}.
    let m = Matcher::compile("(?<y>\\d{4})-(\\d{2})", CompileOptions::default()).unwrap();
    let names = m.capture_names();
    validate_template("$$ $0 ${0} $1 $2 ${y} ${2}foo $!", names, 2).unwrap();
    assert!(match (|| {
        validate_template("${unclosed", names, 2)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    assert!(match (|| {
        validate_template("${}", names, 2)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    assert!(match (|| {
        validate_template("$3", names, 2)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    assert!(match (|| {
        validate_template("${unknown}", names, 2)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    assert!(match (|| {
        validate_template("$1foo", names, 2)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    assert!(match (|| {
        validate_template("${9999999999999999999999999}", names, 2)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
}

#[test]
fn pike_invalid_utf_8_bytes_warm_pikework_reuse_and_mixed_unicode_ascii_b() {
    let p = pike_unicode("\\bfoo\\b").unwrap();
    let mut w = p.work();
    let mut bad = vec![0xff];
    pk_push_str(&mut bad, "foo");
    bad.push(0xfe);
    pk_push_str(&mut bad, "afoo");
    bad.push(0x80);
    pk_push_str(&mut bad, "foo");
    // Trailing `afoo\x80` inherits `o` under `decode_last`, so `\b` does not fire at 10 (matches rg).
    assert_eq!(
        pk_spans_fmt(&find_all_first_bytes(&p, &mut w, &bad[..])),
        "1-4"
    );
    // Same PikeWork reused directly on a different match.
    assert!(matches!(
        find_first_bytes(&p, &mut w, "bar foo baz".as_bytes(), 0),
        Some(Span { lo: 4, hi: 7 })
    ));
    // Lazy pattern on raw invalid UTF-8 bytes skips bad byte without matching it.
    let ml = Matcher::compile(".+?", CompileOptions::default()).unwrap();
    let mut b2 = vec![0xff];
    pk_push_str(&mut b2, "é");
    b2.push(0xc3);
    // truncated 2-byte UTF-8 sequence
    pk_push_str(&mut b2, "z");
    assert_eq!(pk_spans_fmt(&find_all_bytes(&ml, &b2[..])), "1-3,4-5");
    // Standalone Pike supports mixed Unicode and ASCII word boundaries in one pattern!
    let pmix = pike_unicode("\\bcaf(?-u:\\b)").unwrap();
    let mut wm = pmix.work();
    assert!(matches!(
        find_first_bytes(&pmix, &mut wm, "café".as_bytes(), 0),
        Some(Span { lo: 0, hi: 3 })
    ));
    assert!(find_first_bytes(&pmix, &mut wm, "écafé".as_bytes(), 0).is_none());
    // Standalone ASCII pike().
    let pa = pike("([a-z]+)=([0-9]+)", &ascii()).unwrap();
    let mut wa = pa.work();
    let all_a = captures_all_bytes(&pa, &mut wa, "x=1 y=22".as_bytes());
    assert_eq!(all_a.len(), 2);
    assert!(matches!(all_a[0].group(1), Some((0, 1))));
    assert!(matches!(all_a[1].group(2), Some((6, 8))));
}

#[test]
fn pike_differential_parity_against_flat_dfa_across_55_patterns_and_diverse_haystacks() {
    let pats: [String; 55] = [
        "foo".to_string(),
        "abc".to_string(),
        String::new(),
        "a".to_string(),
        "z".to_string(),
        "a*".to_string(),
        "a+".to_string(),
        "a?".to_string(),
        "a{3}".to_string(),
        "a{2,4}".to_string(),
        "a{0}".to_string(),
        "a{0,3}".to_string(),
        "a{2,}".to_string(),
        "^foo".to_string(),
        "foo$".to_string(),
        "^foo$".to_string(),
        "^$".to_string(),
        "\\Afoo\\z".to_string(),
        "foo|bar".to_string(),
        "cat|dog|bird".to_string(),
        "fn [a-z_]+\\(".to_string(),
        "[0-9]{4}-[0-9]{2}-[0-9]{2}".to_string(),
        "\\w+@\\w+\\.\\w+".to_string(),
        "\\d+".to_string(),
        "\\D+".to_string(),
        "\\s+".to_string(),
        "\\S+".to_string(),
        "\\w+".to_string(),
        "\\W+".to_string(),
        "(?-u)\\w+".to_string(),
        "(?-u)\\d+".to_string(),
        "(?-u)\\s+".to_string(),
        "(?i)hello".to_string(),
        "(?i)café".to_string(),
        "(?i)σ+".to_string(),
        "(?i)status".to_string(),
        "(?s)a.b".to_string(),
        "a.b".to_string(),
        "[^a-z]+".to_string(),
        "[[:digit:]]+".to_string(),
        "[[:upper:]]+".to_string(),
        "[[:^space:]]+".to_string(),
        "[]a]+".to_string(),
        "[^]a]+".to_string(),
        "\\bfoo\\b".to_string(),
        "\\Bbar".to_string(),
        "foo\\b".to_string(),
        "(?-u)\\bcaf\\b".to_string(),
        "\\b\\w+\\b".to_string(),
        "a++b".to_string(),
        "\\d{1,3}+".to_string(),
        "a(?!b)".to_string(),
        "\\s+(?!\\S)".to_string(),
        "\\p{Greek}+".to_string(),
        "\\p{Han}+".to_string(),
    ];
    let hays: [String; 10] = [
        String::new(),
        "foo".to_string(),
        "xfooy bar baz foobar foo".to_string(),
        "aaa aaaaa ab aab aaab".to_string(),
        "fn main(x) { 2026-12-07 a@b.c }".to_string(),
        "a\nb  \t\nhello HELLO café CAFÉ".to_string(),
        "Σσς ſtatUS ٠١٢٣ 日本語漢字 ΑβΓδ".to_string(),
        "catdog dog cat bird ]a]b]c".to_string(),
        "123456 99 foo_bar _foo_ bar".to_string(),
        "   trailing     end".to_string(),
    ];
    for pi in 0..55 {
        let pat = &pats[pi];
        let m = Matcher::compile(pat, CompileOptions::default()).unwrap();
        let p = pike_unicode(pat).unwrap();
        let mut w = p.work();
        for hi in 0..10 {
            let s = &hays[hi];
            let dfa_one: Option<Span> = find(&m, s);
            let pk_one: Option<Span> = find_first_bytes(&p, &mut w, s.as_bytes(), 0);
            assert!(pk_span_eq(dfa_one, pk_one));
            let dfa_all = find_all_bytes(&m, s.as_bytes());
            let pk_all = find_all_first_bytes(&p, &mut w, s.as_bytes());
            assert!(pk_spans_eq(&dfa_all, &pk_all));
            assert_eq!(
                m.matches(s),
                pike_matches_bytes(&p.prog, &p.alphabet, &mut w, s.as_bytes())
            );
        }
    }
}

#[test]
fn pike_redos_linear_time_proof_on_pathological_patterns() {
    // Classic Cox pathological regex: a?^28 a^28 on a^28 (2^28 backtracking steps if naive!).
    let mut pat = String::new();
    let mut hay = String::new();
    for _i in 0..28 {
        pat.push_str("a?");
    }
    for _i in 0..28 {
        pat.push_str("a");
        hay.push_str("a");
    }
    let p = pike_unicode(&pat).unwrap();
    let mut w = p.work();
    assert!(matches!(
        find_first_bytes(&p, &mut w, hay.as_bytes(), 0),
        Some(Span { lo: 0, hi: 28 })
    ));
    // Also verify lazy variant through Matcher (routes directly to PikeVM).
    let mut lpat = String::new();
    for _i in 0..28 {
        lpat.push_str("a??");
    }
    for _i in 0..28 {
        lpat.push_str("a");
    }
    let ml = Matcher::compile(&lpat, CompileOptions::default()).unwrap();
    assert!(!ml.has_flat_dfa());
    assert!(matches!(find(&ml, &hay), Some(Span { lo: 0, hi: 28 })));
    // Non-matching suffix a^27 + b must also finish in O(m * n).
    let mut miss = String::new();
    for _i in 0..27 {
        miss.push_str("a");
    }
    miss.push_str("b");
    assert!(find_first_bytes(&p, &mut w, miss.as_bytes(), 0).is_none());
    assert!(find(&ml, &miss).is_none());
    // Nested nullable loops (a*)*b and (()|a)*b on a^64 (zero infinite loop, zero blowup).
    let mut a64 = String::new();
    for _i in 0..64 {
        a64.push_str("a");
    }
    let pn1 = pike_unicode("(a*)*b").unwrap();
    let mut wn1 = pn1.work();
    assert!(find_first_bytes(&pn1, &mut wn1, a64.as_bytes(), 0).is_none());
    let pn2 = pike_unicode("(()|a)*b").unwrap();
    let mut wn2 = pn2.work();
    assert!(find_first_bytes(&pn2, &mut wn2, a64.as_bytes(), 0).is_none());
    // Exponential-DFA pattern (a|b)*a(a|b){20} compiles & runs linearly in standalone Pike!
    let pe = pike_unicode("(a|b)*a(a|b){20}").unwrap();
    let mut we = pe.work();
    let mut ab = "bbbbabbbbbbbbbbbbbbbbbbbbb".to_string();
    assert!(matches!(
        find_first_bytes(&pe, &mut we, ab.as_bytes(), 0),
        Some(Span { lo: 0, hi: 25 })
    ));
    ab.push_str("b");
    assert!(matches!(
        find_first_bytes(&pe, &mut we, ab.as_bytes(), 0),
        Some(Span { lo: 0, hi: 25 })
    ));
}

#[test]
fn pike_inline_spill_captures_dfa_prefiltered_leftmost_first_zero_alloc_warm_reuse_and_template_edges()
 {
    // 1. Leftmost-first vs leftmost-longest preserved under DFA-prefiltered Matcher.captures / captures_all.
    let ma = Matcher::compile("(a|ab)", CompileOptions::default()).unwrap();
    assert!(
        (if let Some(ca) = ma.captures("xxab")
            && matches!(ca.get(0), Some(Span { lo: 2, hi: 3 }))
        {
            true
        } else {
            false
        })
    );
    let it = ma.captures_all("ab ab");
    assert!(
        it.len() == 2
            && matches!(it[0].get(0), Some(Span { lo: 0, hi: 1 }))
            && matches!(it[1].get(0), Some(Span { lo: 3, hi: 4 }))
    );
    // 2. Boundary and spill past CAP_INLINE_SLOTS (7 groups = 16 inline; 9 groups = 20 spilled).
    let m7 = Matcher::compile("(a)(b)(c)(d)(e)(f)(g)", CompileOptions::default()).unwrap();
    assert!(
        (if let Some(c7) = m7.captures("zzabcdefg")
            && c7.len() == 8
            && matches!(c7.get(0), Some(Span { lo: 2, hi: 9 }))
            && matches!(c7.get(7), Some(Span { lo: 8, hi: 9 }))
        {
            true
        } else {
            false
        })
    );
    let m9 = Matcher::compile("(a)(b)(c)(d)(e)(f)(g)(h)(i)", CompileOptions::default()).unwrap();
    assert!(
        (if let Some(c9) = m9.captures("zabcdefghi")
            && c9.len() == 10
            && matches!(c9.get(0), Some(Span { lo: 1, hi: 10 }))
            && matches!(c9.get(9), Some(Span { lo: 9, hi: 10 }))
        {
            true
        } else {
            false
        })
    );
    // 3. Warm PikeWork + inline unnamed Captures performs zero heap allocations per match.
    let p = pike_unicode("([0-9]{4})-([0-9]{2})-([0-9]{2})").unwrap();
    let mut w = p.work();
    let hay = "prefix padding text 2026-12-08 suffix text 2027-01-02 tail".to_string();
    let _ = captures_bytes(&p, &mut w, hay.as_bytes(), 0);
    let before = heap_allocs();
    for _r in 0..20 {
        let hit: Option<Captures> = captures_bytes(&p, &mut w, hay.as_bytes(), 0);
        assert!(
            (if let Some(c) = &hit
                && matches!(c.get(2), Some(Span { lo: 25, hi: 27 }))
            {
                true
            } else {
                false
            })
        );
    }
    assert_eq!(heap_allocs(), before);
    // 4. expand_template_into: single-digit, multi-digit $10, $1_ident, long >=64B literal, trailing $.
    let m10 =
        Matcher::compile("(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)", CompileOptions::default()).unwrap();
    if let Some(c10) = m10.captures("abcdefghij") {
        let mut long_tpl = String::new();
        for _k in 0..8 {
            long_tpl.push_str("0123456789");
        }
        long_tpl.push_str(":$1/$10/$1_x/$$/$");
        let mut out = Vec::new();
        expand_template_into(&long_tpl, "abcdefghij".as_bytes(), &c10, &mut out);
        let mut want = String::new();
        for _k in 0..8 {
            want.push_str("0123456789");
        }
        want.push_str(":a/j//$/$");
        assert_eq!(to_str(&out).unwrap(), want);
    } else {
        unreachable!();
    }
}

#[test]
fn pike_regression_captures_get_overflow_guard_and_ill_formed_utf_8_ahead_parity() {
    // Huge capture indices (> u64.MAX / 2) return None instead of trapping on idx * 2 overflow.
    let ma = Matcher::compile("(a)", CompileOptions::default()).unwrap();
    if let Some(cap) = ma.captures("a") {
        assert!(cap.get(1 << 63).is_none());
        assert!(cap.get(usize::MAX).is_none());
        assert!(cap.get(usize::MAX / 2).is_none());
        assert_eq!(
            to_str(&expand_template(
                "$9223372036854775808",
                "a".as_bytes(),
                &cap
            ))
            .unwrap(),
            ""
        );
        assert_eq!(
            to_str(&expand_template(
                "${18446744073709551615}",
                "a".as_bytes(),
                &cap
            ))
            .unwrap(),
            ""
        );
        assert_eq!(
            to_str(&expand_template(
                "x$9223372036854775808-y$1",
                "a".as_bytes(),
                &cap
            ))
            .unwrap(),
            "x-ya"
        );
    } else {
        unreachable!();
    }
    let empty_names = ma.capture_names();
    assert!(match (|| {
        validate_template("$9223372036854775808", empty_names, 1)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    // Exact DFA vs PikeVM parity before ill-formed UTF-8 across possessive, (?!X), and \b/\B.
    let mut z_bad = vec![122];
    z_bad.push(0xff);
    let mut a_bad = vec![97];
    a_bad.push(0xff);
    let mut k_bad = vec![107];
    k_bad.push(0xfe);
    let bad_only = vec![0xff];
    let mut bad_b = vec![0xff];
    bad_b.push(33);
    // Possessive repeats accept before ill-formed UTF-8 (matching z+ / K*).
    let m_zpp = Matcher::compile("z++", CompileOptions::default()).unwrap();
    let p_zpp = pike_unicode("z++").unwrap();
    let mut w_zpp = p_zpp.work();
    assert!(matches!(
        find_bytes(&m_zpp, &z_bad[..]),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(matches!(
        find_first_bytes(&p_zpp, &mut w_zpp, &z_bad[..], 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    let m_zwb = Matcher::compile("z++q*+\\b", CompileOptions::default()).unwrap();
    let p_zwb = pike_unicode("z++q*+\\b").unwrap();
    let mut w_zwb = p_zwb.work();
    assert!(matches!(
        find_bytes(&m_zwb, &z_bad[..]),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(matches!(
        find_first_bytes(&p_zwb, &mut w_zwb, &z_bad[..], 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    let m_kw = Matcher::compile(
        "K*+",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let mut w_kw = pike_work_for(&m_kw.prog);
    assert!(find_bytes(&m_kw, &bad_only[..]).is_none());
    assert!(
        pike_find_first_bytes(&m_kw.prog, &m_kw.alphabet, &mut w_kw, &bad_only[..], 0).is_none()
    );
    // Non-empty (?!X) stays false before ill-formed UTF-8 even with \b or covering union a(?!b)|a(?!c).
    let m_union = Matcher::compile("a(?!b)|a(?!c)", CompileOptions::default()).unwrap();
    let p_union = pike_unicode("a(?!b)|a(?!c)").unwrap();
    let mut w_union = p_union.work();
    assert!(!is_match_bytes(&m_union, &a_bad[..]));
    assert!(find_bytes(&m_union, &a_bad[..]).is_none());
    assert!(find_first_bytes(&p_union, &mut w_union, &a_bad[..], 0).is_none());
    let m_la_wb = Matcher::compile("(?!\\w)\\b", CompileOptions::default()).unwrap();
    let p_la_wb = pike_unicode("(?!\\w)\\b").unwrap();
    let mut w_la_wb = p_la_wb.work();
    assert!(!is_match_bytes(&m_la_wb, &k_bad[..]));
    assert!(find_bytes(&m_la_wb, &k_bad[..]).is_none());
    assert!(find_first_bytes(&p_la_wb, &mut w_la_wb, &k_bad[..], 0).is_none());
    let m_cw_la = Matcher::compile(
        "(?!a)",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let mut w_cw_la = pike_work_for(&m_cw_la.prog);
    assert!(matches!(
        find_bytes(&m_cw_la, &bad_b[..]),
        Some(Span { lo: 2, hi: 2 })
    ));
    assert!(matches!(
        pike_find_first_bytes(
            &m_cw_la.prog,
            &m_cw_la.alphabet,
            &mut w_cw_la,
            &bad_b[..],
            0
        ),
        Some(Span { lo: 2, hi: 2 })
    ));
    // Empty (?!X) (impossible class) accepts before ill-formed UTF-8 in both engines.
    let m_emp_la =
        Matcher::compile("a(?![^\\x00-\\U0010FFFF])", CompileOptions::default()).unwrap();
    let p_emp_la = pike_unicode("a(?![^\\x00-\\U0010FFFF])").unwrap();
    let mut w_emp_la = p_emp_la.work();
    assert!(matches!(
        find_bytes(&m_emp_la, &a_bad[..]),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(matches!(
        find_first_bytes(&p_emp_la, &mut w_emp_la, &a_bad[..], 0),
        Some(Span { lo: 0, hi: 1 })
    ));
}

#[test]
fn pike_adjacent_empty_matches_suppressed_across_find_all_captures_all_bytes_and_matcher_captures_all()
 {
    let pa = pike_unicode("a*").unwrap();
    let mut wa = pa.work();
    assert_eq!(
        pk_spans_fmt(&find_all_first_bytes(&pa, &mut wa, "aba".as_bytes())),
        "0-1,2-3"
    );
    assert_eq!(
        pk_spans_fmt(&find_all_first_bytes(&pa, &mut wa, "abba".as_bytes())),
        "0-1,2-2,3-4"
    );
    assert_eq!(
        pk_spans_fmt(&find_all_first_bytes(&pa, &mut wa, "ba".as_bytes())),
        "0-0,1-2"
    );
    assert_eq!(
        pk_spans_fmt(&find_all_first_bytes(&pa, &mut wa, "b".as_bytes())),
        "0-0,1-1"
    );
    assert_eq!(
        pk_spans_fmt(&find_all_first_bytes(&pa, &mut wa, "".as_bytes())),
        "0-0"
    );
    let ca = captures_all_bytes(&pa, &mut wa, "aba".as_bytes());
    assert!(
        ca.len() == 2
            && matches!(ca[0].get(0), Some(Span { lo: 0, hi: 1 }))
            && matches!(ca[1].get(0), Some(Span { lo: 2, hi: 3 }))
    );
    // Leftmost-first a*|b on "aba": [1,1] from a* is adjacent to [0,1], suppressed -> 0-1,2-3.
    let pab = pike_unicode("a*|b").unwrap();
    let mut wab = pab.work();
    assert_eq!(
        pk_spans_fmt(&find_all_first_bytes(&pab, &mut wab, "aba".as_bytes())),
        "0-1,2-3"
    );
    let pba = pike_unicode("b|a*").unwrap();
    let mut wba = pba.work();
    assert_eq!(
        pk_spans_fmt(&find_all_first_bytes(&pba, &mut wba, "aba".as_bytes())),
        "0-1,1-2,2-3"
    );
    // DFA-prefiltered Matcher.captures_all suppresses empty match even when DFA saw longest `b`.
    let mab = Matcher::compile("(a*|b)", CompileOptions::default()).unwrap();
    let it_ab = mab.captures_all("aba");
    assert!(
        it_ab.len() == 2
            && matches!(it_ab[0].get(0), Some(Span { lo: 0, hi: 1 }))
            && matches!(it_ab[1].get(0), Some(Span { lo: 2, hi: 3 }))
    );
    // Pike-routed Matcher.captures_all (lazy quantifier) keeps distinct empty matches.
    let mlz = Matcher::compile("(a*?)", CompileOptions::default()).unwrap();
    let it_lz = mlz.captures_all("ab");
    assert_eq!(it_lz.len(), 3);
    // Leftmost-first captures on non-empty lazy/multiline pattern with adjacent empty tail.
    let mml = Matcher::compile("(?m)(a*)", CompileOptions::default()).unwrap();
    let it_ml = mml.captures_all("aba");
    assert!(
        it_ml.len() == 2
            && matches!(it_ml[0].get(0), Some(Span { lo: 0, hi: 1 }))
            && matches!(it_ml[1].get(0), Some(Span { lo: 2, hi: 3 }))
    );
}

#[test]
fn mid_utf_8_search_offset_aligns_to_next_scalar_boundary_across_dfa_and_pikevm() {
    let m_wb = Matcher::compile("\\b\\w+\\b", CompileOptions::default()).unwrap();
    let p_wb = pike_unicode("\\b\\w+\\b").unwrap();
    let mut w_wb = p_wb.work();
    assert!(find_at(&m_wb, "ſervice", 1).is_none());
    assert!(find_first_bytes(&p_wb, &mut w_wb, "ſervice".as_bytes(), 1).is_none());
    assert!(m_wb.captures_at("ſervice", 1).is_none());
    assert!(captures_bytes(&p_wb, &mut w_wb, "ſervice".as_bytes(), 1).is_none());
    assert!(matches!(
        find_at(&m_wb, "ſaaaaa foo", 1),
        Some(Span { lo: 8, hi: 11 })
    ));
    assert!(matches!(
        find_first_bytes(&p_wb, &mut w_wb, "ſaaaaa foo".as_bytes(), 1),
        Some(Span { lo: 8, hi: 11 })
    ));
    let m_lazy = Matcher::compile("\\b\\w+?\\b", CompileOptions::default()).unwrap();
    assert!(find_at(&m_lazy, "ſervice", 1).is_none());
    let m_nwb = Matcher::compile("\\B\\w+", CompileOptions::default()).unwrap();
    let p_nwb = pike_unicode("\\B\\w+").unwrap();
    let mut w_nwb = p_nwb.work();
    assert!(matches!(
        find_at(&m_nwb, "ſervice", 1),
        Some(Span { lo: 2, hi: 8 })
    ));
    assert!(matches!(
        find_first_bytes(&p_nwb, &mut w_nwb, "ſervice".as_bytes(), 1),
        Some(Span { lo: 2, hi: 8 })
    ));
    let m_b = Matcher::compile("\\B", CompileOptions::default()).unwrap();
    let p_b = pike_unicode("\\B").unwrap();
    let mut w_b = p_b.work();
    assert!(matches!(
        find_at(&m_b, "ſervice", 1),
        Some(Span { lo: 2, hi: 2 })
    ));
    assert!(matches!(
        find_first_bytes(&p_b, &mut w_b, "ſervice".as_bytes(), 1),
        Some(Span { lo: 2, hi: 2 })
    ));
    let m_4 = Matcher::compile("\\b\\w+\\b", CompileOptions::default()).unwrap();
    assert!(matches!(
        find_at(&m_4, "😀abc", 3),
        Some(Span { lo: 4, hi: 7 })
    ));
    assert!(matches!(
        find_first_bytes(&p_wb, &mut w_wb, "😀abc".as_bytes(), 3),
        Some(Span { lo: 4, hi: 7 })
    ));
    // Stray ill-formed continuation bytes remain untouched.
    let mut stray = Vec::new();
    stray.push(0x80);
    stray.extend_from_slice("foo".as_bytes());
    {
        assert!(matches!(
            find_first_bytes(&p_wb, &mut w_wb, &stray[..], 0),
            Some(Span { lo: 1, hi: 4 })
        ));
    }
}

#[test]
fn runtime_matcher_falls_back_to_linear_time_pike_past_the_dfa_budget_while_preserving_const_bounds()
 {
    // Const-bounded `Matcher.compile` still refuses a pattern whose DFA explodes (2^12 trailing
    // bit windows for this one); the compile work budget stops it instead of the state cap.
    let pat_blow = "[01]*1[01]{11}".to_string();
    assert!(Matcher::compile(&pat_blow, CompileOptions::default()).is_err());
    // Runtime entry points fall back to `Pike` (`uses_pike() == true`) without refusal.
    let parsed_blow = parse_runtime(&pat_blow).unwrap();
    let m_blow = Matcher::from_parsed(
        &parsed_blow,
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_blow.uses_pike());
    assert!(is_match_bytes(&m_blow, "000100000000000".as_bytes()));
    assert!(!is_match_bytes(&m_blow, "000000000000000".as_bytes()));
    assert!(matches!(
        find_at(&m_blow, "xx 101010101010 yy", 0),
        Some(Span { lo: 3, hi: 15 })
    ));
    let mw_blow = Matcher::compile(
        &pat_blow,
        CompileOptions {
            word: true,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(mw_blow.uses_pike());
    assert!(is_match_bytes(&mw_blow, "xx 100000000000 yy".as_bytes()));
    assert!(!is_match_bytes(&mw_blow, "xx_100000000000_yy".as_bytes()));
    // `parse_runtime` lifts 4096-byte and 64-capture ceilings while still refusing non-default syntax.
    let mut big_pat = String::with_capacity(5200);
    for i in 0..70 {
        if i > 0 {
            big_pat.push_str("|");
        }
        big_pat.push_str("(tok_0123456789abcdef_0123456789abcdef_0123456789abcdef_0123456789)");
    }
    assert!(big_pat.len() > 4096);
    assert!(parse_unicode(&big_pat).is_err());
    let parsed_big = parse_runtime(&big_pat).unwrap();
    let m_big = Matcher::from_parsed(
        &parsed_big,
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(is_match_bytes(
        &m_big,
        "prefix tok_0123456789abcdef_0123456789abcdef_0123456789abcdef_0123456789 suffix"
            .as_bytes()
    ));
    let mut bad_look = big_pat.clone();
    bad_look.push_str("(?=x)");
    assert!(parse_runtime(&bad_look).is_err());
    assert!(analyze_runtime("(a)\\1").is_err());
}

#[test]
fn w1b_unescaped_and_as_literals_invalid_refused_and_word_boundary_escapes() {
    let m_brace = Matcher::compile("}", CompileOptions::default()).unwrap();
    assert!(matches!(
        find(&m_brace, "fn f() { ok }"),
        Some(Span { lo: 12, hi: 13 })
    ));
    let m_brack = Matcher::compile("]", CompileOptions::default()).unwrap();
    assert!(matches!(
        find(&m_brack, "a[0] = 1"),
        Some(Span { lo: 3, hi: 4 })
    ));
    assert!(
        Matcher::compile("}+]+", CompileOptions::default())
            .unwrap()
            .matches("}}]]")
    );
    assert!(pk_refused("{a}"));
    assert!(pk_refused("{}"));
    assert!(pk_refused("x{y}z"));
    assert!(pk_refused("a{,2}"));
    let m_ws = Matcher::compile("\\<foo", CompileOptions::default()).unwrap();
    assert!(matches!(
        find(&m_ws, "xfoo foo_bar"),
        Some(Span { lo: 5, hi: 8 })
    ));
    let m_we = Matcher::compile("foo\\>", CompileOptions::default()).unwrap();
    assert!(matches!(
        find(&m_we, "foo_bar xfoo!"),
        Some(Span { lo: 9, hi: 12 })
    ));
    let m_wb = Matcher::compile("\\<café\\>", CompileOptions::default()).unwrap();
    assert!(matches!(
        find(&m_wb, "xcafé café!"),
        Some(Span { lo: 7, hi: 12 })
    ));
    let p_wb = pike_unicode("\\<(\\w+)\\>").unwrap();
    let mut pw = p_wb.work();
    assert!(captures(&p_wb, &mut pw, "  hello_1  ").is_some());
    assert!(pk_refused("[\\<]"));
    assert!(pk_refused("[\\>]"));
}

#[test]
fn matcher_from_parsed_longest_enforces_posix_leftmost_longest_across_backends() {
    let mut sc = Scratch::new();
    // Mixed-anchor PikeVM: default stays leftmost-first, longest returns leftmost-longest.
    let first_m = Matcher::from_parsed(
        &parse_runtime("^a|^ab|zz").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(first_m.uses_pike());
    assert!(matches!(
        first_m.find_bytes_at_scratch("ab".as_bytes(), 0, &mut sc),
        Some(Span { lo: 0, hi: 1 })
    ));
    let long_m = Matcher::from_parsed(
        &parse_runtime("^a|^ab|zz").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(long_m.uses_pike());
    assert!(matches!(
        long_m.find_bytes_at_scratch("ab".as_bytes(), 0, &mut sc),
        Some(Span { lo: 0, hi: 2 })
    ));
    // Concatenated alternation, nullable repetition, and empty-first alternation on PikeVM.
    let cat_m = Matcher::from_parsed(
        &parse_runtime("^(?:a|ab)(?:c|bc)|zz").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        cat_m.find_bytes_at_scratch("abc".as_bytes(), 0, &mut sc),
        Some(Span { lo: 0, hi: 3 })
    ));
    let loop_m = Matcher::from_parsed(
        &parse_runtime("^(?:|a)*|zz").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        loop_m.find_bytes_at_scratch("aa".as_bytes(), 0, &mut sc),
        Some(Span { lo: 0, hi: 2 })
    ));
    let empty_m = Matcher::from_parsed(
        &parse_runtime("^b*|^a").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        empty_m.find_bytes_at_scratch("ab".as_bytes(), 0, &mut sc),
        Some(Span { lo: 0, hi: 1 })
    ));
    // Byte-mode raw PikeVM (`raw_bytes = true`).
    let raw_m = Matcher::from_parsed(
        &parse_runtime_bytes("(?s)a|ab|\\xff").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        raw_m.find_bytes_at_scratch("zab".as_bytes(), 0, &mut sc),
        Some(Span { lo: 1, hi: 3 })
    ));
    // Wide Aho-Corasick alternation (65+ arms): default leftmost-first vs longest.
    let mut wide_pat = "a|ab|abc".to_string();
    for i in 0..68 {
        wide_pat.push_str("|arm");
        wide_pat.push((97 + (i % 26)) as u8 as char);
        wide_pat.push((97 + (i / 26)) as u8 as char);
    }
    let wide_first = Matcher::from_parsed(
        &parse_runtime(&wide_pat).unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        wide_first.find_bytes_at_scratch("zabc".as_bytes(), 0, &mut sc),
        Some(Span { lo: 1, hi: 2 })
    ));
    let wide_long = Matcher::from_parsed(
        &parse_runtime(&wide_pat).unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        wide_long.find_bytes_at_scratch("zabc".as_bytes(), 0, &mut sc),
        Some(Span { lo: 1, hi: 4 })
    ));
    // Lazy CountedRun patterns: default stays shortest, longest ignores laziness.
    let a20 = "aaaaaaaaaaaaaaaaaaaa".to_string();
    let lc_first = Matcher::from_parsed(
        &parse_runtime("a{2,20}?").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        lc_first.find_bytes_at_scratch(a20.as_bytes(), 0, &mut sc),
        Some(Span { lo: 0, hi: 2 })
    ));
    let lc_long = Matcher::from_parsed(
        &parse_runtime("a{2,20}?").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        lc_long.find_bytes_at_scratch(a20.as_bytes(), 0, &mut sc),
        Some(Span { lo: 0, hi: 20 })
    ));
    let lu_first = Matcher::from_parsed(
        &parse_runtime("a{16,}?").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        lu_first.find_bytes_at_scratch(a20.as_bytes(), 0, &mut sc),
        Some(Span { lo: 0, hi: 16 })
    ));
    let lu_long = Matcher::from_parsed(
        &parse_runtime("a{16,}?").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        lu_long.find_bytes_at_scratch(a20.as_bytes(), 0, &mut sc),
        Some(Span { lo: 0, hi: 20 })
    ));
    let mut ab40 = String::new();
    let mut ea40 = String::new();
    for _i in 0..20 {
        ab40.push_str("ab");
        ea40.push_str("é");
    }
    let ll_first = Matcher::from_parsed(
        &parse_runtime("(?:ab){16,20}?").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        ll_first.find_bytes_at_scratch(ab40.as_bytes(), 0, &mut sc),
        Some(Span { lo: 0, hi: 32 })
    ));
    let ll_long = Matcher::from_parsed(
        &parse_runtime("(?:ab){16,20}?").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        ll_long.find_bytes_at_scratch(ab40.as_bytes(), 0, &mut sc),
        Some(Span { lo: 0, hi: 40 })
    ));
    let ls_first = Matcher::from_parsed(
        &parse_runtime("[^x]{16,20}?").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        ls_first.find_bytes_at_scratch(ea40.as_bytes(), 0, &mut sc),
        Some(Span { lo: 0, hi: 32 })
    ));
    let ls_long = Matcher::from_parsed(
        &parse_runtime("[^x]{16,20}?").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        ls_long.find_bytes_at_scratch(ea40.as_bytes(), 0, &mut sc),
        Some(Span { lo: 0, hi: 40 })
    ));
    // Boolean scratch probe stops on first match without scanning for longest end.
    assert!(long_m.is_match_bytes_at_scratch("ab".as_bytes(), 0, &mut sc));
    assert!(!long_m.is_match_bytes_at_scratch("cd".as_bytes(), 0, &mut sc));
    assert!(lc_long.is_match_bytes_at_scratch(a20.as_bytes(), 0, &mut sc));
    assert!(!lc_long.is_match_bytes_at_scratch("a".as_bytes(), 0, &mut sc));
}

#[test]
fn parse_runtime_lossy_matches_ill_formed_utf_8_bytes_without_splitting_valid_scalars() {
    let mut sc = Scratch::new();
    // Default Unicode parser still rejects surrogate escapes and refuses `.` on ill-formed bytes.
    let rejected = match (|| {
        let _ = parse_runtime("\\u{dcff}")?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    };
    assert!(rejected);
    let strict_dot = Matcher::from_parsed(
        &parse_runtime("(?s).").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(
        strict_dot
            .find_bytes_at_scratch(&[0xff], 0, &mut sc)
            .is_none()
    );
    let dot = Matcher::from_parsed(
        &parse_runtime_lossy("(?s).").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        dot.find_bytes_at_scratch(&[0xff], 0, &mut sc),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(matches!(
        dot.find_bytes_at_scratch(&[0xc3, 0xa9], 0, &mut sc),
        Some(Span { lo: 0, hi: 2 })
    ));
    let raw_ff = Matcher::from_parsed(
        &parse_runtime_lossy("\\u{dcff}").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        raw_ff.find_bytes_at_scratch(&[0x61, 0xff, 0x62], 0, &mut sc),
        Some(Span { lo: 1, hi: 2 })
    ));
    assert!(raw_ff.find_bytes_at_scratch(&[0xfe], 0, &mut sc).is_none());
    // Surrogate-escaped bytes never alias bytes inside a valid multi-byte UTF-8 scalar.
    let raw_c3 = Matcher::from_parsed(
        &parse_runtime_lossy("\\u{dcc3}").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let raw_a9 = Matcher::from_parsed(
        &parse_runtime_lossy("\\u{dca9}").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(
        raw_c3
            .find_bytes_at_scratch(&[0xc3, 0xa9], 0, &mut sc)
            .is_none()
    );
    assert!(
        raw_a9
            .find_bytes_at_scratch(&[0xc3, 0xa9], 0, &mut sc)
            .is_none()
    );
    // CountedRun over scalars skips a valid non-matching scalar cleanly when `raw_ill` is set.
    let not_ea = Matcher::from_parsed(
        &parse_runtime_lossy("(?s)[^\\u{e9}]+").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        not_ea.find_bytes_at_scratch(&[0xc3, 0xa9, 0xff, 0x78], 0, &mut sc),
        Some(Span { lo: 2, hi: 4 })
    ));
    // Min byte bounds and pair prefilter gap treat 0xDC80..=0xDCFF as width 1, not 3.
    let non_ascii = Matcher::from_parsed(
        &parse_runtime_lossy("[^\\x00-\\x7f]").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        non_ascii.find_bytes_at_scratch(&[0xff], 0, &mut sc),
        Some(Span { lo: 0, hi: 1 })
    ));
    let pair = Matcher::from_parsed(
        &parse_runtime_lossy("a\\u{dcff}b").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        pair.find_bytes_at_scratch(&[0x61, 0xff, 0x62], 0, &mut sc),
        Some(Span { lo: 0, hi: 3 })
    ));
    // Large alphabet (`count + 1 > PAT_CLASSES`, byte_matcher fallback) preserves `raw_ill`.
    let a63 = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_".to_string();
    let mut h_ff = Vec::new();
    h_ff.extend_from_slice((&a63).as_bytes());
    h_ff.push(0xff);
    let mut h_ea = Vec::new();
    h_ea.extend_from_slice((&a63).as_bytes());
    h_ea.push(0xc3);
    h_ea.push(0xa9);
    let mut h_sur = Vec::new();
    h_sur.extend_from_slice((&a63).as_bytes());
    h_sur.push(0xed);
    h_sur.push(0xa0);
    h_sur.push(0x80);
    let mut h_c3sp = Vec::new();
    h_c3sp.extend_from_slice((&a63).as_bytes());
    h_c3sp.push(0xc3);
    h_c3sp.push(0x20);
    let mut h_a9 = Vec::new();
    h_a9.extend_from_slice((&a63).as_bytes());
    h_a9.push(0xa9);
    let big_strict = Matcher::from_parsed(
        &parse_runtime(&format!("(?s){a63}.")).unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(
        big_strict
            .find_bytes_at_scratch(&h_ff, 0, &mut sc)
            .is_none()
    );
    let big_dot = Matcher::from_parsed(
        &parse_runtime_lossy(&format!("(?s){a63}.")).unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        big_dot.find_bytes_at_scratch(&h_ff, 0, &mut sc),
        Some(Span { lo: 0, hi: 64 })
    ));
    assert!(matches!(
        big_dot.find_bytes_at_scratch(&h_ea, 0, &mut sc),
        Some(Span { lo: 0, hi: 65 })
    ));
    assert!(matches!(
        big_dot.find_bytes_at_scratch(&h_sur, 0, &mut sc),
        Some(Span { lo: 0, hi: 64 })
    ));
    let big_neg = Matcher::from_parsed(
        &parse_runtime_lossy(&format!("(?s){a63}[^a]")).unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        big_neg.find_bytes_at_scratch(&h_ff, 0, &mut sc),
        Some(Span { lo: 0, hi: 64 })
    ));
    let big_c3 = Matcher::from_parsed(
        &parse_runtime_lossy(&format!("(?s){a63}\\u{{dcc3}}")).unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        big_c3.find_bytes_at_scratch(&h_c3sp, 0, &mut sc),
        Some(Span { lo: 0, hi: 64 })
    ));
    assert!(big_c3.find_bytes_at_scratch(&h_ea, 0, &mut sc).is_none());
    let big_a9 = Matcher::from_parsed(
        &parse_runtime_lossy(&format!("(?s){a63}\\u{{dca9}}")).unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        big_a9.find_bytes_at_scratch(&h_a9, 0, &mut sc),
        Some(Span { lo: 0, hi: 64 })
    ));
    assert!(big_a9.find_bytes_at_scratch(&h_ea, 0, &mut sc).is_none());
    let mut ill64 = String::new();
    for i in 0..64 {
        if i > 0 {
            ill64.push_str("|");
        }
        let b = 0x80 + i;
        let hi_n = (b >> 4) & 0xf;
        let lo_n = b & 0xf;
        ill64.push_str("\\u{dc");
        ill64.push((if hi_n < 10 { 48 + hi_n } else { 87 + hi_n }) as u8 as char);
        ill64.push((if lo_n < 10 { 48 + lo_n } else { 87 + lo_n }) as u8 as char);
        ill64.push_str("}");
    }
    let ill64_m = Matcher::from_parsed(
        &parse_runtime_lossy(&ill64).unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        ill64_m.find_bytes_at_scratch(&[0x61, 0x80], 0, &mut sc),
        Some(Span { lo: 1, hi: 2 })
    ));
    assert!(matches!(
        ill64_m.find_bytes_at_scratch(&[0xa9], 0, &mut sc),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(matches!(
        ill64_m.find_bytes_at_scratch(&[0xbf], 0, &mut sc),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(
        ill64_m
            .find_bytes_at_scratch(&[0xc3, 0xa9], 0, &mut sc)
            .is_none()
    );
    assert!(ill64_m.find_bytes_at_scratch(&[0xc0], 0, &mut sc).is_none());
}

#[test]
fn pike_is_match_bytes_handles_countedrun_with_empty_work_and_stops_on_first_match() {
    // Finding 1: CountedRun with nslots == 0 must not index into empty best_slots.
    let cr = Matcher::from_parsed(
        &parse_runtime("a{16,32}").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(cr.prog.run.is_some());
    let mut w_empty = pike_work_empty();
    let a20 = "aaaaaaaaaaaaaaaaaaaa".to_string();
    assert!(pike_is_match_bytes(
        &cr.prog,
        &cr.alphabet,
        &mut w_empty,
        a20.as_bytes(),
        0
    ));
    assert!(!pike_is_match_bytes(
        &cr.prog,
        &cr.alphabet,
        &mut w_empty,
        "aaaaaaaaaaaaaaa".as_bytes(),
        0
    ));
    // Finding 2: boolean match returns true on first Match even while a higher-priority arm stays alive.
    let mut hay_a = "a".to_string();
    let mut hay_z = "z".to_string();
    for _i in 0..4096 {
        hay_a.push_str("c");
        hay_z.push_str("c");
    }
    let mut sc = Scratch::new();
    let m_alt = Matcher::from_parsed(
        &parse_runtime("^a.*b|^a").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(pike_is_match_bytes(
        &m_alt.prog,
        &m_alt.alphabet,
        &mut w_empty,
        hay_a.as_bytes(),
        0
    ));
    assert!(!pike_is_match_bytes(
        &m_alt.prog,
        &m_alt.alphabet,
        &mut w_empty,
        hay_z.as_bytes(),
        0
    ));
    assert!(m_alt.is_match_bytes_at_scratch(hay_a.as_bytes(), 0, &mut sc));
    assert!(!m_alt.is_match_bytes_at_scratch(hay_z.as_bytes(), 0, &mut sc));
    let m_lazy = Matcher::from_parsed(
        &parse_runtime("^a.*?b|^a").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_lazy.is_match_bytes_at_scratch(hay_a.as_bytes(), 0, &mut sc));
    assert!(!m_lazy.is_match_bytes_at_scratch(hay_z.as_bytes(), 0, &mut sc));
    let m_raw = Matcher::from_parsed(
        &parse_runtime_bytes("^a.*b|^a").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_raw.prog.raw_bytes);
    assert!(m_raw.is_match_bytes_at_scratch(hay_a.as_bytes(), 0, &mut sc));
    assert!(!m_raw.is_match_bytes_at_scratch(hay_z.as_bytes(), 0, &mut sc));
    let m_seed = Matcher::from_parsed(
        &parse_runtime("^a.*b|^").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(pike_is_match_bytes(
        &m_seed.prog,
        &m_seed.alphabet,
        &mut w_empty,
        hay_z.as_bytes(),
        0
    ));
}

#[test]
fn pike_from_parsed_and_set_byte_bounds_mode_preserve_raw_ill_semantics() {
    // Finding 3: pike_from_parsed preserves raw_ill when count + 1 <= PAT_CLASSES.
    let p_ill = pike_from_parsed(&parse_runtime_lossy("\\u{dc80}").unwrap()).unwrap();
    assert!(!p_ill.prog.raw_bytes && p_ill.alphabet.raw_ill);
    let mut w_ill = p_ill.work();
    assert!(matches!(
        find_first_bytes(&p_ill, &mut w_ill, &[0x61, 0x80, 0x62], 0),
        Some(Span { lo: 1, hi: 2 })
    ));
    assert!(find_first_bytes(&p_ill, &mut w_ill, &[0xc2, 0x80], 0).is_none());
    assert!(find_first_bytes(&p_ill, &mut w_ill, &[0xc4, 0x80], 0).is_none());
    assert!(find_first_bytes(&p_ill, &mut w_ill, &[0x81], 0).is_none());
    // Finding 4: non-raw surrogate-only set under raw_ill is dead rather than inverted min > max.
    let dead_p =
        parse_runtime_lossy("[^\\x00-\\u{d7ff}\\u{dc80}-\\u{dcff}\\u{e000}-\\u{10ffff}]").unwrap();
    assert!(dead_p.sets.len() == 1 && dead_p.sets[0].ranges.len() > 0);
    let sb = set_byte_bounds_mode(&dead_p.sets[0], true);
    assert!(sb.dead && sb.min == 0 && sb.max == 0);
    let pb = pf_bounds_mode(&dead_p.parts, &dead_p.sets, dead_p.root, 0, true);
    assert!(pb.dead && pb.min == 0 && pb.max == 0);
    let dead_m = Matcher::from_parsed(
        &dead_p,
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let mut sc = Scratch::new();
    assert!(
        dead_m
            .find_bytes_at_scratch("a".as_bytes(), 0, &mut sc)
            .is_none()
    );
    assert!(
        dead_m
            .find_bytes_at_scratch(&[0xc3, 0xa9], 0, &mut sc)
            .is_none()
    );
    assert!(dead_m.find_bytes_at_scratch(&[0x80], 0, &mut sc).is_none());
    assert!(
        dead_m
            .find_bytes_at_scratch(&[0xed, 0xa0, 0x80], 0, &mut sc)
            .is_none()
    );
    // Minor 5: raw searches under raw_ill do not start on or alias valid UTF-8 continuation bytes.
    let opt_a9 = Matcher::from_parsed(
        &parse_runtime_lossy("\\u{dca9}?").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert_eq!(
        pk_spans_fmt(&find_all_bytes_raw(&opt_a9, &[0xc3, 0xa9])),
        "0-0,2-2"
    );
    assert_eq!(
        pk_spans_fmt(&pike_find_all_bytes_raw(&opt_a9, &[0xc3, 0xa9])),
        "0-0,2-2"
    );
}

#[test]
fn pike_captures_all_bytes_validates_backed_up_utf_8_capture_start_in_lossy_countedrun() {
    let m = Matcher::from_parsed(
        &parse_runtime_lossy("(.)+").unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m.prog.run.is_some());
    let ill = pike_captures_all_bytes(&m, &[0x61, 0x80]);
    assert_eq!(ill.len(), 1);
    assert!(matches!(ill[0].group(0), Some((0, 2))));
    assert!(matches!(ill[0].group(1), Some((1, 2))));
    let valid = pike_captures_all_bytes(&m, &[0xc3, 0xa9]);
    assert_eq!(valid.len(), 1);
    assert!(matches!(valid[0].group(0), Some((0, 2))));
    assert!(matches!(valid[0].group(1), Some((0, 2))));
    let tail = pike_captures_all_bytes(&m, &[0xc3, 0xa9, 0x80]);
    assert_eq!(tail.len(), 1);
    assert!(matches!(tail[0].group(0), Some((0, 3))));
    assert!(matches!(tail[0].group(1), Some((2, 3))));
    let overlong = pike_captures_all_bytes(&m, &[0xe0, 0x80, 0x80]);
    assert_eq!(overlong.len(), 1);
    assert!(matches!(overlong[0].group(0), Some((0, 3))));
    assert!(matches!(overlong[0].group(1), Some((2, 3))));
    let four = pike_captures_all_bytes(&m, &[0xf0, 0x9f, 0x98, 0x80]);
    assert_eq!(four.len(), 1);
    assert!(matches!(four[0].group(0), Some((0, 4))));
    assert!(matches!(four[0].group(1), Some((0, 4))));
}

#[test]
fn pike_greedy_non_dotall_accel_truncates_lf_literal_and_caches_line_end() {
    let m_nl = Matcher::compile("(?m)^.*\\n", CompileOptions::default()).unwrap();
    assert_eq!(m_nl.prog.accel_kind, 0);
    assert!(matches!(find(&m_nl, "a\n"), Some(Span { lo: 0, hi: 2 })));
    assert!(matches!(find(&m_nl, "a\n\n"), Some(Span { lo: 0, hi: 2 })));
    assert_eq!(pk_spans_fmt(&find_all(&m_nl, "a\n\n")), "0-2,2-3");
    let m_cap = Matcher::compile("(?m)^(.*)\\n", CompileOptions::default()).unwrap();
    assert_eq!(m_cap.prog.accel_kind, 0);
    assert!(
        (if let Some(cap) = m_cap.captures("a\n")
            && matches!(cap.get(0), Some(Span { lo: 0, hi: 2 }))
            && matches!(cap.get(1), Some(Span { lo: 0, hi: 1 }))
        {
            true
        } else {
            false
        })
    );
    let m_crlf = Matcher::compile("(?m)^.*\\r\\n", CompileOptions::default()).unwrap();
    assert!(
        m_crlf.prog.accel_kind == 4 && m_crlf.prog.accel_len == 1 && m_crlf.prog.accel_lit[0] == 13
    );
    assert!(matches!(
        find(&m_crlf, "a\r\n"),
        Some(Span { lo: 0, hi: 3 })
    ));
    assert!(find(&m_crlf, "ab\n").is_none());
    let m_xnl = Matcher::compile("(?m)^.*x\\n", CompileOptions::default()).unwrap();
    assert!(
        m_xnl.prog.accel_kind == 4 && m_xnl.prog.accel_len == 1 && m_xnl.prog.accel_lit[0] == 120
    );
    assert!(matches!(find(&m_xnl, "ax\n"), Some(Span { lo: 0, hi: 3 })));
    assert!(find(&m_xnl, "ax").is_none());
    let m_anl = Matcher::compile("(?m)^a.*\\n", CompileOptions::default()).unwrap();
    assert_eq!(m_anl.prog.accel_kind, 0);
    assert!(matches!(find(&m_anl, "a\n"), Some(Span { lo: 0, hi: 2 })));
    let m_nlf = Matcher::compile("(?m)^.*\\nfoo", CompileOptions::default()).unwrap();
    assert_eq!(m_nlf.prog.accel_kind, 0);
    assert!(matches!(
        find(&m_nlf, "a\nfoo"),
        Some(Span { lo: 0, hi: 5 })
    ));
    let m_xnlf = Matcher::compile("(?m)^.*x\\nfoo", CompileOptions::default()).unwrap();
    assert!(
        m_xnlf.prog.accel_kind == 4
            && m_xnlf.prog.accel_len == 1
            && m_xnlf.prog.accel_lit[0] == 120
    );
    assert!(matches!(
        find(&m_xnlf, "ax\nfoo"),
        Some(Span { lo: 0, hi: 6 })
    ));
    let p_nl = pike_from_parsed(&parse_unicode("^.*\\n").unwrap()).unwrap();
    let mut w_nl = p_nl.work();
    assert_eq!(p_nl.prog.accel_kind, 0);
    assert!(matches!(
        find_first_bytes(&p_nl, &mut w_nl, "a\n".as_bytes(), 0),
        Some(Span { lo: 0, hi: 2 })
    ));
    let p_xnl = pike_from_parsed(&parse_unicode("^.*x\\n").unwrap()).unwrap();
    let mut w_xnl = p_xnl.work();
    assert!(
        p_xnl.prog.accel_kind == 4 && p_xnl.prog.accel_len == 1 && p_xnl.prog.accel_lit[0] == 120
    );
    assert!(matches!(
        find_first_bytes(&p_xnl, &mut w_xnl, "ax\n".as_bytes(), 0),
        Some(Span { lo: 0, hi: 3 })
    ));
    // Multi-line cache refresh across line boundaries.
    let m_mlx = Matcher::compile("(?m)^.*x$", CompileOptions::default()).unwrap();
    assert_eq!(m_mlx.prog.accel_kind, 4);
    assert!(matches!(
        find(&m_mlx, "xa\nxa\nx"),
        Some(Span { lo: 6, hi: 7 })
    ));
    // Linear-time scanning on repeated failed literal hits within one line.
    let p_lin = pike_unicode("^.*x$").unwrap();
    assert!(
        p_lin.prog.accel_kind == 4 && p_lin.prog.accel_len == 1 && p_lin.prog.accel_lit[0] == 120
    );
    let mut w_lin = p_lin.work();
    let mut xa = String::with_capacity(100001);
    for _i in 0..50000 {
        xa.push_str("xa");
    }
    assert!(find_first_bytes(&p_lin, &mut w_lin, xa.as_bytes(), 0).is_none());
    xa.push_str("x");
    assert!(matches!(
        find_first_bytes(&p_lin, &mut w_lin, xa.as_bytes(), 0),
        Some(Span { lo: 0, hi: 100001 })
    ));
}

#[test]
fn pike_raw_byte_fallback_rejects_strict_unicode_non_empty_x_before_ill_formed_utf_8() {
    let a64 = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_!".to_string();
    let m = Matcher::from_parsed(
        &parse_runtime(&format!("{a64}(?!b)")).unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m.prog.raw_bytes && !m.prog.raw_ill && !m.prog.byte_mode);
    let mut h_ff = Vec::new();
    h_ff.extend_from_slice((&a64).as_bytes());
    h_ff.push(0xff);
    let mut h_trunc = Vec::new();
    h_trunc.extend_from_slice((&a64).as_bytes());
    h_trunc.push(0xc3);
    let mut h_b = Vec::new();
    h_b.extend_from_slice((&a64).as_bytes());
    h_b.push(98);
    let mut h_c = Vec::new();
    h_c.extend_from_slice((&a64).as_bytes());
    h_c.push(99);
    let mut h_utf8 = Vec::new();
    h_utf8.extend_from_slice((&a64).as_bytes());
    h_utf8.extend_from_slice("é".as_bytes());
    assert!(!is_match_bytes(&m, &h_ff[..]));
    assert!(find_bytes(&m, &h_ff[..]).is_none());
    assert!(find_bytes(&m, &h_trunc[..]).is_none());
    assert!(find_bytes(&m, &h_b[..]).is_none());
    assert!(matches!(
        find_bytes(&m, a64.as_bytes()),
        Some(Span { lo: 0, hi: 64 })
    ));
    assert!(matches!(
        find_bytes(&m, &h_c[..]),
        Some(Span { lo: 0, hi: 64 })
    ));
    assert!(matches!(
        find_bytes(&m, &h_utf8[..]),
        Some(Span { lo: 0, hi: 64 })
    ));
    let p = pike_from_parsed(&parse_runtime(&format!("{a64}(?!b)")).unwrap()).unwrap();
    let mut w = p.work();
    assert!(find_first_bytes(&p, &mut w, &h_ff[..], 0).is_none());
    assert!(matches!(
        find_first_bytes(&p, &mut w, &h_c[..], 0),
        Some(Span { lo: 0, hi: 64 })
    ));
    // Empty negative lookahead and possessive repeat still accept before ill-formed UTF-8.
    let m_emp = Matcher::from_parsed(
        &parse_runtime(&format!("{a64}(?![^\\x00-\\U0010FFFF])")).unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_emp.prog.raw_bytes);
    assert!(matches!(
        find_bytes(&m_emp, &h_ff[..]),
        Some(Span { lo: 0, hi: 64 })
    ));
    let p_pos = pike_from_parsed(&parse_unicode(&format!("{a64}z++")).unwrap()).unwrap();
    let mut w_pos = p_pos.work();
    let mut h_zff = Vec::new();
    h_zff.extend_from_slice((&a64).as_bytes());
    h_zff.push(122);
    h_zff.push(0xff);
    assert!(matches!(
        find_first_bytes(&p_pos, &mut w_pos, &h_zff[..], 0),
        Some(Span { lo: 0, hi: 65 })
    ));
    // Byte mode accepts raw 0xFF after (?!b).
    let m_byte = Matcher::from_parsed(
        &parse_runtime_bytes(&format!("{a64}(?!b)")).unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find_bytes(&m_byte, &h_ff[..]),
        Some(Span { lo: 0, hi: 64 })
    ));
}

#[test]
fn byte_mode_x_accepts_raw_invalid_utf_8_across_dfa_compiled_pike_raw_pike_and_pcre() {
    let a_ff = b"a\xff";
    let a_fe = b"a\xfe";
    let a_trunc = b"a\xc3";
    let a_cont = b"a\x80";
    let a_utf8 = b"a\xc3\xa9";
    let a_y_dia = b"a\xc3\xbf";
    let ff = b"\xff";
    // Small-pattern DFA (`Matcher`, compiled `pat_lower`) in byte mode (`unicode: false` and `(?-u)`).
    let dfa_rt = Matcher::compile(
        "a(?!b)",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let dfa_cb = Matcher::compile(
        "a(?!b)",
        CompileOptions {
            unicode: false,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let dfa_inline = Matcher::compile("(?-u)a(?!b)", CompileOptions::default()).unwrap();
    assert!(!dfa_rt.use_pike && !dfa_rt.prog.raw_bytes && dfa_rt.prog.byte_mode);
    assert!(!dfa_cb.use_pike && !dfa_cb.prog.raw_bytes && dfa_cb.prog.byte_mode);
    assert!(!dfa_inline.use_pike && !dfa_inline.prog.raw_bytes && dfa_inline.prog.byte_mode);
    for m in &[dfa_rt, dfa_cb, dfa_inline] {
        assert!(
            is_match_bytes(m, a_ff) && matches!(find_bytes(m, a_ff), Some(Span { lo: 0, hi: 1 }))
        );
        assert!(
            is_match_bytes(m, a_fe) && matches!(find_bytes(m, a_fe), Some(Span { lo: 0, hi: 1 }))
        );
        assert!(
            is_match_bytes(m, a_trunc) && is_match_bytes(m, a_cont) && is_match_bytes(m, a_utf8)
        );
        assert!(!is_match_bytes(m, b"ab") && find_bytes(m, b"ab").is_none());
        assert!(
            is_match_bytes(m, b"a") && matches!(find_bytes(m, b"a"), Some(Span { lo: 0, hi: 1 }))
        );
        assert!(
            is_match_bytes(m, b"ac") && matches!(find_bytes(m, b"ac"), Some(Span { lo: 0, hi: 1 }))
        );
    }
    // Anchored, multi-byte-lead, range-skip, standalone empty, EOF-chained, and word-boundary (`pat_lower_wb`) DFAs.
    assert!(is_match_bytes(
        &Matcher::compile(
            "^a(?!b)",
            CompileOptions {
                unicode: false,
                budget: BudgetMode::Runtime,
                ..CompileOptions::default()
            }
        )
        .unwrap(),
        a_ff
    ));
    assert!(is_match_bytes(
        &Matcher::compile(
            "aa(?!b)",
            CompileOptions {
                unicode: false,
                budget: BudgetMode::Runtime,
                ..CompileOptions::default()
            }
        )
        .unwrap(),
        b"aa\xff"
    ));
    assert!(is_match_bytes(
        &Matcher::compile(
            "[ax](?!b)",
            CompileOptions {
                unicode: false,
                budget: BudgetMode::Runtime,
                ..CompileOptions::default()
            }
        )
        .unwrap(),
        b"zza\xff"
    ));
    let m_bare = Matcher::compile(
        "(?!b)",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(
        is_match_bytes(&m_bare, ff)
            && matches!(find_bytes(&m_bare, ff), Some(Span { lo: 0, hi: 0 }))
    );
    assert!(!is_match_bytes(
        &Matcher::compile(
            "a(?!b)$",
            CompileOptions {
                unicode: false,
                budget: BudgetMode::Runtime,
                ..CompileOptions::default()
            }
        )
        .unwrap(),
        a_ff
    ));
    let m_wrap = Matcher::compile(
        "a(?!b)",
        CompileOptions {
            unicode: false,
            word: true,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(!m_wrap.use_pike);
    assert!(matches!(
        find_bytes(&m_wrap, a_ff),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(matches!(
        find_bytes(&m_wrap, b"\xffa\xff"),
        Some(Span { lo: 1, hi: 2 })
    ));
    assert!(find_bytes(&m_wrap, b"ab").is_none());
    assert!(matches!(
        find_bytes(
            &Matcher::compile(
                "\\ba(?!b)\\b",
                CompileOptions {
                    unicode: false,
                    budget: BudgetMode::Runtime,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            a_ff
        ),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(
        find_bytes(
            &Matcher::compile(
                "a(?!b)\\B",
                CompileOptions {
                    unicode: false,
                    budget: BudgetMode::Runtime,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            a_ff
        )
        .is_none()
    );
    assert!(matches!(
        find_bytes(
            &Matcher::compile(
                "!(?!b)\\B",
                CompileOptions {
                    unicode: false,
                    budget: BudgetMode::Runtime,
                    ..CompileOptions::default()
                }
            )
            .unwrap(),
            b"!\xff"
        ),
        Some(Span { lo: 0, hi: 1 })
    ));
    // Small compiled Pike (`PikeOp.Ahead`, non-raw-byte): standalone and forced-Pike `Matcher`.
    let p_rt = pike_from_parsed(&parse_runtime_bytes("a(?!b)").unwrap()).unwrap();
    let p_inline = pike_unicode("(?-u)a(?!b)").unwrap();
    assert!(!p_rt.prog.raw_bytes && !p_inline.prog.raw_bytes);
    let mut w_rt = p_rt.work();
    let mut w_inline = p_inline.work();
    assert!(matches!(
        find_first_bytes(&p_rt, &mut w_rt, a_ff, 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(find_first_bytes(&p_rt, &mut w_rt, b"ab", 0).is_none());
    assert!(matches!(
        find_first_bytes(&p_rt, &mut w_rt, b"a", 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(matches!(
        find_first_bytes(&p_inline, &mut w_inline, a_ff, 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    let m_pike = Matcher::compile(
        "a+?(?!b)",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_pike.use_pike && !m_pike.prog.raw_bytes);
    assert!(
        is_match_bytes(&m_pike, a_ff)
            && matches!(find_bytes(&m_pike, a_ff), Some(Span { lo: 0, hi: 1 }))
    );
    assert!(!is_match_bytes(&m_pike, b"ab"));
    assert!(matches!(
        find_bytes(&m_pike, b"a"),
        Some(Span { lo: 0, hi: 1 })
    ));
    // Large pattern raw Pike (`PikeOp.RawNot`, `prog.raw_bytes == true`) for both `Matcher` and `Pike`.
    let a64 = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_!".to_string();
    let mut h_ff = Vec::new();
    h_ff.extend_from_slice((&a64).as_bytes());
    h_ff.push(0xff);
    let mut h_b = Vec::new();
    h_b.extend_from_slice((&a64).as_bytes());
    h_b.push(98);
    let p_big = pike_from_parsed(&parse_runtime_bytes(&format!("{a64}(?!b)")).unwrap()).unwrap();
    let m_big = Matcher::compile(
        &format!("{a64}(?!b)"),
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(p_big.prog.raw_bytes && m_big.prog.raw_bytes && m_big.use_pike);
    let mut w_big = p_big.work();
    assert!(matches!(
        find_first_bytes(&p_big, &mut w_big, &h_ff[..], 0),
        Some(Span { lo: 0, hi: 64 })
    ));
    assert!(
        is_match_bytes(&m_big, &h_ff[..])
            && matches!(find_bytes(&m_big, &h_ff[..]), Some(Span { lo: 0, hi: 64 }))
    );
    assert!(!is_match_bytes(&m_big, &h_b[..]));
    assert!(find_bytes(&m_big, &h_b[..]).is_none());
    assert!(find_first_bytes(&p_big, &mut w_big, &h_b[..], 0).is_none());
    // Character-class and raw-byte negative lookaheads in byte mode.
    let m_cls = Matcher::compile(
        "a(?![a-z])",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let p_cls = pike_from_parsed(&parse_runtime_bytes("a(?![a-z])").unwrap()).unwrap();
    let mut w_cls = p_cls.work();
    assert!(!m_cls.prog.raw_bytes && !p_cls.prog.raw_bytes);
    assert!(
        is_match_bytes(&m_cls, a_ff)
            && matches!(
                find_first_bytes(&p_cls, &mut w_cls, a_ff, 0),
                Some(Span { lo: 0, hi: 1 })
            )
    );
    assert!(
        !is_match_bytes(&m_cls, b"az") && find_first_bytes(&p_cls, &mut w_cls, b"az", 0).is_none()
    );
    assert!(
        is_match_bytes(&m_cls, b"a")
            && matches!(
                find_first_bytes(&p_cls, &mut w_cls, b"a", 0),
                Some(Span { lo: 0, hi: 1 })
            )
    );
    let m_ff = Matcher::compile(
        "a(?!\\xff)",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let p_ff = pike_from_parsed(&parse_runtime_bytes("a(?!\\xff)").unwrap()).unwrap();
    let mut w_ff = p_ff.work();
    assert!(m_ff.prog.raw_bytes && p_ff.prog.raw_bytes);
    assert!(!is_match_bytes(&m_ff, a_ff) && find_first_bytes(&p_ff, &mut w_ff, a_ff, 0).is_none());
    assert!(matches!(
        find_bytes(&m_ff, a_fe),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(matches!(
        find_first_bytes(&p_ff, &mut w_ff, a_fe, 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(matches!(
        find_bytes(&m_ff, b"a"),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(matches!(
        find_bytes(&m_ff, a_y_dia),
        Some(Span { lo: 0, hi: 1 })
    ));
    let m_nb = Matcher::compile(
        "a(?![^b])",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(!is_match_bytes(&m_nb, a_ff));
    assert!(matches!(
        find_bytes(&m_nb, b"ab"),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(matches!(
        find_bytes(&m_nb, b"a"),
        Some(Span { lo: 0, hi: 1 })
    ));
    // PCRE byte mode matches the same contract for positive/negative lookahead and lookbehind.
    let pc_neg = compile_pcre("(?-u)a(?!b)").unwrap();
    assert!(matches!(pc_neg.find(a_ff), Some(Span { lo: 0, hi: 1 })));
    assert!(pc_neg.find(b"ab").is_none());
    assert!(matches!(pc_neg.find(b"a"), Some(Span { lo: 0, hi: 1 })));
    assert!(matches!(
        compile_pcre("(?-u)a(?![a-z])").unwrap().find(a_ff),
        Some(Span { lo: 0, hi: 1 })
    ));
    let pc_ff = compile_pcre("(?-u)a(?!\\xff)").unwrap();
    assert!(pc_ff.find(a_ff).is_none());
    assert!(matches!(pc_ff.find(a_fe), Some(Span { lo: 0, hi: 1 })));
    let pc_pos = compile_pcre("(?-u)a(?=b)").unwrap();
    assert!(pc_pos.find(a_ff).is_none() && pc_pos.find(b"a").is_none());
    assert!(matches!(pc_pos.find(b"ab"), Some(Span { lo: 0, hi: 1 })));
    assert!(matches!(
        compile_pcre("(?-u)a(?=\\xff)").unwrap().find(a_ff),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(matches!(
        compile_pcre("(?-u)(?<!b)a").unwrap().find(b"\xffa"),
        Some(Span { lo: 1, hi: 2 })
    ));
    assert!(
        compile_pcre("(?-u)(?<!\\xff)a")
            .unwrap()
            .find(b"\xffa")
            .is_none()
    );
    assert!(matches!(
        compile_pcre("(?-u)(?<!\\xff)a").unwrap().find(b"\xfea"),
        Some(Span { lo: 1, hi: 2 })
    ));
    // Unicode mode (including restoring `(?u)` after `(?-u)`) stays unchanged: rejects raw 0xFF.
    let u_dfa = Matcher::compile("a(?!b)", CompileOptions::default()).unwrap();
    let u_cls = Matcher::compile("a(?![a-z])", CompileOptions::default()).unwrap();
    let u_wb = Matcher::compile(
        "a(?!b)",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let u_pike_m = Matcher::compile("a+?(?!b)", CompileOptions::default()).unwrap();
    let u_restore = Matcher::compile("(?-u)a(?u)(?!b)", CompileOptions::default()).unwrap();
    assert!(!is_match_bytes(&u_dfa, a_ff) && find_bytes(&u_dfa, a_ff).is_none());
    assert!(matches!(
        find_bytes(&u_dfa, b"a"),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(!is_match_bytes(&u_cls, a_ff));
    assert!(!is_match_bytes(&u_wb, a_ff));
    assert!(!is_match_bytes(&u_pike_m, a_ff));
    assert!(!is_match_bytes(&u_restore, a_ff));
    let p_uni = pike_unicode("a(?!b)").unwrap();
    let mut w_uni = p_uni.work();
    assert!(find_first_bytes(&p_uni, &mut w_uni, a_ff, 0).is_none());
    assert!(matches!(
        find_first_bytes(&p_uni, &mut w_uni, b"a", 0),
        Some(Span { lo: 0, hi: 1 })
    ));
}

#[test]
fn scoped_and_re_toggled_u_flags_apply_per_x_node_across_dfa_and_pike() {
    let a_ff = b"a\xff";
    let c_ff = b"c\xff";
    // DFA paths: each Part.Not carries its own unicode flag, not end-of-parse byte_mode.
    let d_scoped = Matcher::compile("(?-u:a(?!b))", CompileOptions::default()).unwrap();
    assert!(!d_scoped.prog.byte_mode && !d_scoped.prog.raw_bytes && !d_scoped.use_pike);
    assert!(
        is_match_bytes(&d_scoped, a_ff)
            && matches!(find_bytes(&d_scoped, a_ff), Some(Span { lo: 0, hi: 1 }))
    );
    assert!(!is_match_bytes(&d_scoped, b"ab") && find_bytes(&d_scoped, b"ab").is_none());
    assert!(
        is_match_bytes(&d_scoped, b"a")
            && matches!(find_bytes(&d_scoped, b"a"), Some(Span { lo: 0, hi: 1 }))
    );
    let d_retoggled = Matcher::compile("(?-u)a(?!b)(?u)", CompileOptions::default()).unwrap();
    assert!(!d_retoggled.prog.byte_mode && !d_retoggled.prog.raw_bytes && !d_retoggled.use_pike);
    assert!(
        is_match_bytes(&d_retoggled, a_ff)
            && matches!(find_bytes(&d_retoggled, a_ff), Some(Span { lo: 0, hi: 1 }))
    );
    assert!(!is_match_bytes(&d_retoggled, b"ab") && find_bytes(&d_retoggled, b"ab").is_none());
    let d_scoped_u = Matcher::compile(
        "(?u:a(?!b))",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(d_scoped_u.prog.byte_mode && !d_scoped_u.prog.raw_bytes && !d_scoped_u.use_pike);
    assert!(!is_match_bytes(&d_scoped_u, a_ff) && find_bytes(&d_scoped_u, a_ff).is_none());
    assert!(!is_match_bytes(&d_scoped_u, b"ab") && find_bytes(&d_scoped_u, b"ab").is_none());
    assert!(
        is_match_bytes(&d_scoped_u, b"a")
            && matches!(find_bytes(&d_scoped_u, b"a"), Some(Span { lo: 0, hi: 1 }))
    );
    let d_wrap_u = Matcher::compile("(?-u)(?u:a(?!b))", CompileOptions::default()).unwrap();
    assert!(d_wrap_u.prog.byte_mode && !d_wrap_u.prog.raw_bytes && !d_wrap_u.use_pike);
    assert!(!is_match_bytes(&d_wrap_u, a_ff) && find_bytes(&d_wrap_u, a_ff).is_none());
    assert!(
        is_match_bytes(&d_wrap_u, b"a")
            && matches!(find_bytes(&d_wrap_u, b"a"), Some(Span { lo: 0, hi: 1 }))
    );
    let d_trail_u = Matcher::compile("a(?!b)(?-u)", CompileOptions::default()).unwrap();
    assert!(d_trail_u.prog.byte_mode && !d_trail_u.prog.raw_bytes && !d_trail_u.use_pike);
    assert!(!is_match_bytes(&d_trail_u, a_ff) && find_bytes(&d_trail_u, a_ff).is_none());
    assert!(
        is_match_bytes(&d_trail_u, b"a")
            && matches!(find_bytes(&d_trail_u, b"a"), Some(Span { lo: 0, hi: 1 }))
    );
    let d_inner_u = Matcher::compile("a(?!(?-u)b)", CompileOptions::default()).unwrap();
    assert!(!d_inner_u.prog.byte_mode && !d_inner_u.prog.raw_bytes && !d_inner_u.use_pike);
    assert!(
        is_match_bytes(&d_inner_u, a_ff)
            && matches!(find_bytes(&d_inner_u, a_ff), Some(Span { lo: 0, hi: 1 }))
    );
    assert!(!is_match_bytes(&d_inner_u, b"ab") && find_bytes(&d_inner_u, b"ab").is_none());
    let d_mixed =
        Matcher::compile("(?:a(?!b))|(?:(?-u:c(?!d)))", CompileOptions::default()).unwrap();
    assert!(!d_mixed.prog.byte_mode && !d_mixed.prog.raw_bytes && !d_mixed.use_pike);
    assert!(!is_match_bytes(&d_mixed, a_ff) && find_bytes(&d_mixed, a_ff).is_none());
    assert!(
        is_match_bytes(&d_mixed, c_ff)
            && matches!(find_bytes(&d_mixed, c_ff), Some(Span { lo: 0, hi: 1 }))
    );
    assert!(!is_match_bytes(&d_mixed, b"cd") && find_bytes(&d_mixed, b"cd").is_none());
    assert!(
        is_match_bytes(&d_mixed, b"a")
            && matches!(find_bytes(&d_mixed, b"a"), Some(Span { lo: 0, hi: 1 }))
    );
    // Word-boundary DFA (pat_lower_wb) applies the same per-node flag in each lane.
    let wb_scoped = Matcher::compile("\\b(?-u:a(?!b))", CompileOptions::default()).unwrap();
    assert!(!wb_scoped.use_pike && !wb_scoped.prog.byte_mode && !wb_scoped.prog.raw_bytes);
    assert!(
        is_match_bytes(&wb_scoped, a_ff)
            && matches!(find_bytes(&wb_scoped, a_ff), Some(Span { lo: 0, hi: 1 }))
    );
    assert!(!is_match_bytes(&wb_scoped, b"ab") && find_bytes(&wb_scoped, b"ab").is_none());
    let wb_trail = Matcher::compile("\\ba(?!b)(?-u)", CompileOptions::default()).unwrap();
    assert!(!wb_trail.use_pike && wb_trail.prog.byte_mode && !wb_trail.prog.raw_bytes);
    assert!(!is_match_bytes(&wb_trail, a_ff) && find_bytes(&wb_trail, a_ff).is_none());
    assert!(
        is_match_bytes(&wb_trail, b"a")
            && matches!(find_bytes(&wb_trail, b"a"), Some(Span { lo: 0, hi: 1 }))
    );
    let wb_scoped_u = Matcher::compile(
        "\\b(?u:a(?!b))",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(!wb_scoped_u.use_pike && wb_scoped_u.prog.byte_mode && !wb_scoped_u.prog.raw_bytes);
    assert!(!is_match_bytes(&wb_scoped_u, a_ff) && find_bytes(&wb_scoped_u, a_ff).is_none());
    assert!(
        is_match_bytes(&wb_scoped_u, b"a")
            && matches!(find_bytes(&wb_scoped_u, b"a"), Some(Span { lo: 0, hi: 1 }))
    );
    // Compiled Pike (pike_lower) and forced-Pike Matcher.
    let p_scoped = pike_unicode("(?-u:a(?!b))").unwrap();
    assert!(!p_scoped.prog.byte_mode && !p_scoped.prog.raw_bytes);
    let mut w_scoped = p_scoped.work();
    assert!(matches!(
        find_first_bytes(&p_scoped, &mut w_scoped, a_ff, 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(find_first_bytes(&p_scoped, &mut w_scoped, b"ab", 0).is_none());
    let p_retoggled = pike_unicode("(?-u)a(?!b)(?u)").unwrap();
    assert!(!p_retoggled.prog.byte_mode && !p_retoggled.prog.raw_bytes);
    let mut w_retoggled = p_retoggled.work();
    assert!(matches!(
        find_first_bytes(&p_retoggled, &mut w_retoggled, a_ff, 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    let p_scoped_u = pike_from_parsed(&parse_runtime_bytes("(?u:a(?!b))").unwrap()).unwrap();
    assert!(p_scoped_u.prog.byte_mode && !p_scoped_u.prog.raw_bytes);
    let mut w_scoped_u = p_scoped_u.work();
    assert!(find_first_bytes(&p_scoped_u, &mut w_scoped_u, a_ff, 0).is_none());
    assert!(matches!(
        find_first_bytes(&p_scoped_u, &mut w_scoped_u, b"a", 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    let p_trail_u = pike_unicode("a(?!b)(?-u)").unwrap();
    assert!(p_trail_u.prog.byte_mode && !p_trail_u.prog.raw_bytes);
    let mut w_trail_u = p_trail_u.work();
    assert!(find_first_bytes(&p_trail_u, &mut w_trail_u, a_ff, 0).is_none());
    assert!(matches!(
        find_first_bytes(&p_trail_u, &mut w_trail_u, b"a", 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    let m_pike_scoped = Matcher::compile("(?-u:a+?(?!b))", CompileOptions::default()).unwrap();
    assert!(
        m_pike_scoped.use_pike && !m_pike_scoped.prog.raw_bytes && !m_pike_scoped.prog.byte_mode
    );
    assert!(
        is_match_bytes(&m_pike_scoped, a_ff)
            && matches!(
                find_bytes(&m_pike_scoped, a_ff),
                Some(Span { lo: 0, hi: 1 })
            )
    );
    assert!(!is_match_bytes(&m_pike_scoped, b"ab") && find_bytes(&m_pike_scoped, b"ab").is_none());
    assert!(
        is_match_bytes(&m_pike_scoped, b"a")
            && matches!(
                find_bytes(&m_pike_scoped, b"a"),
                Some(Span { lo: 0, hi: 1 })
            )
    );
    let m_pike_trail = Matcher::compile("a+?(?!b)(?-u)", CompileOptions::default()).unwrap();
    assert!(m_pike_trail.use_pike && !m_pike_trail.prog.raw_bytes && m_pike_trail.prog.byte_mode);
    assert!(!is_match_bytes(&m_pike_trail, a_ff) && find_bytes(&m_pike_trail, a_ff).is_none());
    assert!(!is_match_bytes(&m_pike_trail, b"ab") && find_bytes(&m_pike_trail, b"ab").is_none());
    assert!(
        is_match_bytes(&m_pike_trail, b"a")
            && matches!(find_bytes(&m_pike_trail, b"a"), Some(Span { lo: 0, hi: 1 }))
    );
    let m_pike_scoped_u = Matcher::compile(
        "(?u:a+?(?!b))",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(
        m_pike_scoped_u.use_pike
            && m_pike_scoped_u.prog.byte_mode
            && !m_pike_scoped_u.prog.raw_bytes
    );
    assert!(
        !is_match_bytes(&m_pike_scoped_u, a_ff) && find_bytes(&m_pike_scoped_u, a_ff).is_none()
    );
    assert!(
        !is_match_bytes(&m_pike_scoped_u, b"ab") && find_bytes(&m_pike_scoped_u, b"ab").is_none()
    );
    assert!(
        is_match_bytes(&m_pike_scoped_u, b"a")
            && matches!(
                find_bytes(&m_pike_scoped_u, b"a"),
                Some(Span { lo: 0, hi: 1 })
            )
    );
    // Large raw Pike (pike_lower_raw, PikeOp.RawNot) for scoped and re-toggled u flags.
    let a64 = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_!".to_string();
    let mut h_ff = Vec::new();
    h_ff.extend_from_slice((&a64).as_bytes());
    h_ff.push(0xff);
    let mut h_b = Vec::new();
    h_b.extend_from_slice((&a64).as_bytes());
    h_b.push(98);
    let m_raw_scoped = Matcher::compile(
        &format!("{a64}(?-u:(?!b))"),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_raw_scoped.prog.raw_bytes && m_raw_scoped.use_pike && !m_raw_scoped.prog.byte_mode);
    assert!(
        is_match_bytes(&m_raw_scoped, &h_ff[..])
            && matches!(
                find_bytes(&m_raw_scoped, &h_ff[..]),
                Some(Span { lo: 0, hi: 64 })
            )
    );
    assert!(
        !is_match_bytes(&m_raw_scoped, &h_b[..]) && find_bytes(&m_raw_scoped, &h_b[..]).is_none()
    );
    let m_raw_trail = Matcher::compile(
        &format!("{a64}(?!b)(?-u)"),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_raw_trail.prog.raw_bytes && m_raw_trail.use_pike && m_raw_trail.prog.byte_mode);
    assert!(
        !is_match_bytes(&m_raw_trail, &h_ff[..]) && find_bytes(&m_raw_trail, &h_ff[..]).is_none()
    );
    assert!(matches!(
        find_bytes(&m_raw_trail, a64.as_bytes()),
        Some(Span { lo: 0, hi: 64 })
    ));
    let m_raw_u = Matcher::compile(
        &format!("{a64}(?u:(?!b))"),
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_raw_u.prog.raw_bytes && m_raw_u.use_pike && m_raw_u.prog.byte_mode);
    assert!(!is_match_bytes(&m_raw_u, &h_ff[..]) && find_bytes(&m_raw_u, &h_ff[..]).is_none());
    assert!(matches!(
        find_bytes(&m_raw_u, a64.as_bytes()),
        Some(Span { lo: 0, hi: 64 })
    ));
    // A Unicode-mode symbol inside a byte-mode pattern stays Unicode-mode.
    let d_byte_inner_u = Matcher::compile(
        "a(?!(?u)b)",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(
        !d_byte_inner_u.use_pike && d_byte_inner_u.prog.byte_mode && !d_byte_inner_u.prog.raw_bytes
    );
    assert!(!is_match_bytes(&d_byte_inner_u, a_ff) && find_bytes(&d_byte_inner_u, a_ff).is_none());
    assert!(
        is_match_bytes(&d_byte_inner_u, b"a")
            && matches!(
                find_bytes(&d_byte_inner_u, b"a"),
                Some(Span { lo: 0, hi: 1 })
            )
    );
    // Standalone assertions: unanchored `(?!b)` matches EOF at offset 1 on `b"b"`, and `^` pins offset 0.
    let s_not_u = Matcher::compile("(?-u:(?!b))", CompileOptions::default()).unwrap();
    assert!(!s_not_u.use_pike && !s_not_u.prog.raw_bytes && !s_not_u.prog.byte_mode);
    assert!(
        is_match_bytes(&s_not_u, b"\xff")
            && matches!(find_bytes(&s_not_u, b"\xff"), Some(Span { lo: 0, hi: 0 }))
    );
    assert!(matches!(
        find_bytes(&s_not_u, b"b"),
        Some(Span { lo: 1, hi: 1 })
    ));
    let s_not_u_anc = Matcher::compile("^(?-u:(?!b))", CompileOptions::default()).unwrap();
    assert!(!s_not_u_anc.use_pike && !s_not_u_anc.prog.raw_bytes && !s_not_u_anc.prog.byte_mode);
    assert!(
        is_match_bytes(&s_not_u_anc, b"\xff")
            && matches!(
                find_bytes(&s_not_u_anc, b"\xff"),
                Some(Span { lo: 0, hi: 0 })
            )
    );
    assert!(!is_match_bytes(&s_not_u_anc, b"b") && find_bytes(&s_not_u_anc, b"b").is_none());
    let s_not_u_true = Matcher::compile(
        "(?u:(?!b))",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(!s_not_u_true.use_pike && !s_not_u_true.prog.raw_bytes && s_not_u_true.prog.byte_mode);
    assert!(!matches!(
        find_bytes(&s_not_u_true, b"\xff"),
        Some(Span { lo: 0, hi: 0 })
    ));
    assert!(
        is_match_bytes(&s_not_u_true, b"")
            && matches!(find_bytes(&s_not_u_true, b""), Some(Span { lo: 0, hi: 0 }))
    );
    let s_not_u_true_anc = Matcher::compile(
        "^(?u:(?!b))",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(
        !s_not_u_true_anc.use_pike
            && !s_not_u_true_anc.prog.raw_bytes
            && s_not_u_true_anc.prog.byte_mode
    );
    assert!(
        !is_match_bytes(&s_not_u_true_anc, b"\xff")
            && find_bytes(&s_not_u_true_anc, b"\xff").is_none()
    );
    assert!(
        is_match_bytes(&s_not_u_true_anc, b"")
            && matches!(
                find_bytes(&s_not_u_true_anc, b""),
                Some(Span { lo: 0, hi: 0 })
            )
    );
    assert!(
        !is_match_bytes(&s_not_u_true_anc, b"b") && find_bytes(&s_not_u_true_anc, b"b").is_none()
    );
}

#[test]
fn x_keeps_the_inner_symbol_unicode_flag_across_nested_groups_and_trailing_flags() {
    let a_ff = b"a\xff";
    // a(?!(?-u:b)) (default): byte-mode inner symbol accepts a raw 0xFF after 'a'.
    let d_nested_b = Matcher::compile("a(?!(?-u:b))", CompileOptions::default()).unwrap();
    assert!(!d_nested_b.use_pike && !d_nested_b.prog.raw_bytes && !d_nested_b.prog.byte_mode);
    assert!(
        is_match_bytes(&d_nested_b, a_ff)
            && matches!(find_bytes(&d_nested_b, a_ff), Some(Span { lo: 0, hi: 1 }))
    );
    assert!(!is_match_bytes(&d_nested_b, b"ab") && find_bytes(&d_nested_b, b"ab").is_none());
    assert!(
        is_match_bytes(&d_nested_b, b"a")
            && matches!(find_bytes(&d_nested_b, b"a"), Some(Span { lo: 0, hi: 1 }))
    );
    let p_nested_b = pike_unicode("a(?!(?-u:b))").unwrap();
    assert!(!p_nested_b.prog.raw_bytes && !p_nested_b.prog.byte_mode);
    let mut w_nested_b = p_nested_b.work();
    assert!(matches!(
        find_first_bytes(&p_nested_b, &mut w_nested_b, a_ff, 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(find_first_bytes(&p_nested_b, &mut w_nested_b, b"ab", 0).is_none());
    assert!(matches!(
        find_first_bytes(&p_nested_b, &mut w_nested_b, b"a", 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    // a(?!(?-u:\d)) (default): the byte-mode digit class still rejects ASCII '5'.
    let d_nested_digit = Matcher::compile("a(?!(?-u:\\d))", CompileOptions::default()).unwrap();
    assert!(
        !d_nested_digit.use_pike
            && !d_nested_digit.prog.raw_bytes
            && !d_nested_digit.prog.byte_mode
    );
    assert!(
        is_match_bytes(&d_nested_digit, a_ff)
            && matches!(
                find_bytes(&d_nested_digit, a_ff),
                Some(Span { lo: 0, hi: 1 })
            )
    );
    assert!(
        !is_match_bytes(&d_nested_digit, b"a5") && find_bytes(&d_nested_digit, b"a5").is_none()
    );
    assert!(
        is_match_bytes(&d_nested_digit, b"a")
            && matches!(
                find_bytes(&d_nested_digit, b"a"),
                Some(Span { lo: 0, hi: 1 })
            )
    );
    let p_nested_digit = pike_unicode("a(?!(?-u:\\d))").unwrap();
    assert!(!p_nested_digit.prog.raw_bytes && !p_nested_digit.prog.byte_mode);
    let mut w_nested_digit = p_nested_digit.work();
    assert!(matches!(
        find_first_bytes(&p_nested_digit, &mut w_nested_digit, a_ff, 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(find_first_bytes(&p_nested_digit, &mut w_nested_digit, b"a5", 0).is_none());
    assert!(matches!(
        find_first_bytes(&p_nested_digit, &mut w_nested_digit, b"a", 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    // a(?!(?:(?-u:b))) (default, double-nested transparent group): inner byte flag survives.
    let d_double = Matcher::compile("a(?!(?:(?-u:b)))", CompileOptions::default()).unwrap();
    assert!(!d_double.use_pike && !d_double.prog.raw_bytes && !d_double.prog.byte_mode);
    assert!(
        is_match_bytes(&d_double, a_ff)
            && matches!(find_bytes(&d_double, a_ff), Some(Span { lo: 0, hi: 1 }))
    );
    assert!(!is_match_bytes(&d_double, b"ab") && find_bytes(&d_double, b"ab").is_none());
    let p_double = pike_unicode("a(?!(?:(?-u:b)))").unwrap();
    assert!(!p_double.prog.raw_bytes && !p_double.prog.byte_mode);
    let mut w_double = p_double.work();
    assert!(matches!(
        find_first_bytes(&p_double, &mut w_double, a_ff, 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(find_first_bytes(&p_double, &mut w_double, b"ab", 0).is_none());
    // a(?!(?-u:(?u:b))) (default, flip then flip back): inner Unicode flag wins.
    let d_flip_back = Matcher::compile("a(?!(?-u:(?u:b)))", CompileOptions::default()).unwrap();
    assert!(!d_flip_back.use_pike && !d_flip_back.prog.raw_bytes && !d_flip_back.prog.byte_mode);
    assert!(!is_match_bytes(&d_flip_back, a_ff) && find_bytes(&d_flip_back, a_ff).is_none());
    assert!(
        is_match_bytes(&d_flip_back, b"a")
            && matches!(find_bytes(&d_flip_back, b"a"), Some(Span { lo: 0, hi: 1 }))
    );
    let p_flip_back = pike_unicode("a(?!(?-u:(?u:b)))").unwrap();
    assert!(!p_flip_back.prog.raw_bytes && !p_flip_back.prog.byte_mode);
    let mut w_flip_back = p_flip_back.work();
    assert!(find_first_bytes(&p_flip_back, &mut w_flip_back, a_ff, 0).is_none());
    assert!(matches!(
        find_first_bytes(&p_flip_back, &mut w_flip_back, b"a", 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    // a(?!(?-u:b)(?u)) (default, nested scoped group plus trailing inline flag).
    let d_scoped_trail = Matcher::compile("a(?!(?-u:b)(?u))", CompileOptions::default()).unwrap();
    assert!(
        !d_scoped_trail.use_pike
            && !d_scoped_trail.prog.raw_bytes
            && !d_scoped_trail.prog.byte_mode
    );
    assert!(
        is_match_bytes(&d_scoped_trail, a_ff)
            && matches!(
                find_bytes(&d_scoped_trail, a_ff),
                Some(Span { lo: 0, hi: 1 })
            )
    );
    assert!(
        !is_match_bytes(&d_scoped_trail, b"ab") && find_bytes(&d_scoped_trail, b"ab").is_none()
    );
    let p_scoped_trail = pike_unicode("a(?!(?-u:b)(?u))").unwrap();
    assert!(!p_scoped_trail.prog.raw_bytes && !p_scoped_trail.prog.byte_mode);
    let mut w_scoped_trail = p_scoped_trail.work();
    assert!(matches!(
        find_first_bytes(&p_scoped_trail, &mut w_scoped_trail, a_ff, 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(find_first_bytes(&p_scoped_trail, &mut w_scoped_trail, b"ab", 0).is_none());
    // a(?!(?u:b)) (byte-starting pattern): scoped Unicode symbol still rejects raw 0xFF.
    let d_byte_scoped_u = Matcher::compile(
        "a(?!(?u:b))",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(
        !d_byte_scoped_u.use_pike
            && !d_byte_scoped_u.prog.raw_bytes
            && d_byte_scoped_u.prog.byte_mode
    );
    assert!(
        !is_match_bytes(&d_byte_scoped_u, a_ff) && find_bytes(&d_byte_scoped_u, a_ff).is_none()
    );
    assert!(
        is_match_bytes(&d_byte_scoped_u, b"a")
            && matches!(
                find_bytes(&d_byte_scoped_u, b"a"),
                Some(Span { lo: 0, hi: 1 })
            )
    );
    assert!(
        !is_match_bytes(&d_byte_scoped_u, b"ab") && find_bytes(&d_byte_scoped_u, b"ab").is_none()
    );
    let p_byte_scoped_u = pike_from_parsed(&parse_runtime_bytes("a(?!(?u:b))").unwrap()).unwrap();
    assert!(!p_byte_scoped_u.prog.raw_bytes && p_byte_scoped_u.prog.byte_mode);
    let mut w_byte_scoped_u = p_byte_scoped_u.work();
    assert!(find_first_bytes(&p_byte_scoped_u, &mut w_byte_scoped_u, a_ff, 0).is_none());
    assert!(matches!(
        find_first_bytes(&p_byte_scoped_u, &mut w_byte_scoped_u, b"a", 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(find_first_bytes(&p_byte_scoped_u, &mut w_byte_scoped_u, b"ab", 0).is_none());
    // a(?!b(?-u)) (default, trailing inline flag): assertion keeps the inner true Unicode flag.
    let d_trail_flag = Matcher::compile("a(?!b(?-u))", CompileOptions::default()).unwrap();
    assert!(!d_trail_flag.use_pike && !d_trail_flag.prog.raw_bytes && !d_trail_flag.prog.byte_mode);
    assert!(!is_match_bytes(&d_trail_flag, a_ff) && find_bytes(&d_trail_flag, a_ff).is_none());
    assert!(
        is_match_bytes(&d_trail_flag, b"a")
            && matches!(find_bytes(&d_trail_flag, b"a"), Some(Span { lo: 0, hi: 1 }))
    );
    assert!(!is_match_bytes(&d_trail_flag, b"ab") && find_bytes(&d_trail_flag, b"ab").is_none());
    let p_trail_flag = pike_unicode("a(?!b(?-u))").unwrap();
    assert!(!p_trail_flag.prog.raw_bytes && !p_trail_flag.prog.byte_mode);
    let mut w_trail_flag = p_trail_flag.work();
    assert!(find_first_bytes(&p_trail_flag, &mut w_trail_flag, a_ff, 0).is_none());
    assert!(matches!(
        find_first_bytes(&p_trail_flag, &mut w_trail_flag, b"a", 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(find_first_bytes(&p_trail_flag, &mut w_trail_flag, b"ab", 0).is_none());
    let m_wb_trail = Matcher::compile("\\ba(?!b(?-u))", CompileOptions::default()).unwrap();
    assert!(!m_wb_trail.use_pike && !m_wb_trail.prog.raw_bytes && !m_wb_trail.prog.byte_mode);
    assert!(!is_match_bytes(&m_wb_trail, a_ff) && find_bytes(&m_wb_trail, a_ff).is_none());
    assert!(
        is_match_bytes(&m_wb_trail, b"a")
            && matches!(find_bytes(&m_wb_trail, b"a"), Some(Span { lo: 0, hi: 1 }))
    );
    assert!(!is_match_bytes(&m_wb_trail, b"ab") && find_bytes(&m_wb_trail, b"ab").is_none());
    let m_lazy_trail = Matcher::compile("a+?(?!b(?-u))", CompileOptions::default()).unwrap();
    assert!(m_lazy_trail.use_pike && !m_lazy_trail.prog.raw_bytes && !m_lazy_trail.prog.byte_mode);
    assert!(!is_match_bytes(&m_lazy_trail, a_ff) && find_bytes(&m_lazy_trail, a_ff).is_none());
    assert!(
        is_match_bytes(&m_lazy_trail, b"a")
            && matches!(find_bytes(&m_lazy_trail, b"a"), Some(Span { lo: 0, hi: 1 }))
    );
    assert!(!is_match_bytes(&m_lazy_trail, b"ab") && find_bytes(&m_lazy_trail, b"ab").is_none());
    // a(?!b(?u)) (byte-starting pattern, trailing inline flag): inner byte symbol stays byte-mode.
    let d_byte_trail_u = Matcher::compile(
        "a(?!b(?u))",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(
        !d_byte_trail_u.use_pike && !d_byte_trail_u.prog.raw_bytes && d_byte_trail_u.prog.byte_mode
    );
    assert!(
        is_match_bytes(&d_byte_trail_u, a_ff)
            && matches!(
                find_bytes(&d_byte_trail_u, a_ff),
                Some(Span { lo: 0, hi: 1 })
            )
    );
    assert!(
        !is_match_bytes(&d_byte_trail_u, b"ab") && find_bytes(&d_byte_trail_u, b"ab").is_none()
    );
    let p_byte_trail_u = pike_from_parsed(&parse_runtime_bytes("a(?!b(?u))").unwrap()).unwrap();
    assert!(!p_byte_trail_u.prog.raw_bytes && p_byte_trail_u.prog.byte_mode);
    let mut w_byte_trail_u = p_byte_trail_u.work();
    assert!(matches!(
        find_first_bytes(&p_byte_trail_u, &mut w_byte_trail_u, a_ff, 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(find_first_bytes(&p_byte_trail_u, &mut w_byte_trail_u, b"ab", 0).is_none());
    // a(?!(?-u)b(?u)) (default): inner b parsed byte-mode despite trailing (?u).
    let d_inner_byte_retoggle =
        Matcher::compile("a(?!(?-u)b(?u))", CompileOptions::default()).unwrap();
    assert!(
        !d_inner_byte_retoggle.use_pike
            && !d_inner_byte_retoggle.prog.raw_bytes
            && !d_inner_byte_retoggle.prog.byte_mode
    );
    assert!(
        is_match_bytes(&d_inner_byte_retoggle, a_ff)
            && matches!(
                find_bytes(&d_inner_byte_retoggle, a_ff),
                Some(Span { lo: 0, hi: 1 })
            )
    );
    assert!(
        !is_match_bytes(&d_inner_byte_retoggle, b"ab")
            && find_bytes(&d_inner_byte_retoggle, b"ab").is_none()
    );
    let p_inner_byte_retoggle = pike_unicode("a(?!(?-u)b(?u))").unwrap();
    assert!(!p_inner_byte_retoggle.prog.raw_bytes && !p_inner_byte_retoggle.prog.byte_mode);
    let mut w_inner_byte_retoggle = p_inner_byte_retoggle.work();
    assert!(matches!(
        find_first_bytes(&p_inner_byte_retoggle, &mut w_inner_byte_retoggle, a_ff, 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    assert!(
        find_first_bytes(&p_inner_byte_retoggle, &mut w_inner_byte_retoggle, b"ab", 0).is_none()
    );
    // a(?!(?u:b(?-u))) (default, trailing inline flag inside nested group).
    let d_nested_trail = Matcher::compile("a(?!(?u:b(?-u)))", CompileOptions::default()).unwrap();
    assert!(
        !d_nested_trail.use_pike
            && !d_nested_trail.prog.raw_bytes
            && !d_nested_trail.prog.byte_mode
    );
    assert!(!is_match_bytes(&d_nested_trail, a_ff) && find_bytes(&d_nested_trail, a_ff).is_none());
    assert!(
        is_match_bytes(&d_nested_trail, b"a")
            && matches!(
                find_bytes(&d_nested_trail, b"a"),
                Some(Span { lo: 0, hi: 1 })
            )
    );
    let p_nested_trail = pike_unicode("a(?!(?u:b(?-u)))").unwrap();
    assert!(!p_nested_trail.prog.raw_bytes && !p_nested_trail.prog.byte_mode);
    let mut w_nested_trail = p_nested_trail.work();
    assert!(find_first_bytes(&p_nested_trail, &mut w_nested_trail, a_ff, 0).is_none());
    assert!(matches!(
        find_first_bytes(&p_nested_trail, &mut w_nested_trail, b"a", 0),
        Some(Span { lo: 0, hi: 1 })
    ));
    // \ba(?!(?-u:b)) (word-boundary DFA, default).
    let d_wb_nested = Matcher::compile("\\ba(?!(?-u:b))", CompileOptions::default()).unwrap();
    assert!(!d_wb_nested.use_pike && !d_wb_nested.prog.raw_bytes && !d_wb_nested.prog.byte_mode);
    assert!(
        is_match_bytes(&d_wb_nested, a_ff)
            && matches!(find_bytes(&d_wb_nested, a_ff), Some(Span { lo: 0, hi: 1 }))
    );
    assert!(!is_match_bytes(&d_wb_nested, b"ab") && find_bytes(&d_wb_nested, b"ab").is_none());
    // a+?(?!(?-u:b)) (forced-Pike Matcher, default).
    let m_pike_nested = Matcher::compile("a+?(?!(?-u:b))", CompileOptions::default()).unwrap();
    assert!(
        m_pike_nested.use_pike && !m_pike_nested.prog.raw_bytes && !m_pike_nested.prog.byte_mode
    );
    assert!(
        is_match_bytes(&m_pike_nested, a_ff)
            && matches!(
                find_bytes(&m_pike_nested, a_ff),
                Some(Span { lo: 0, hi: 1 })
            )
    );
    assert!(!is_match_bytes(&m_pike_nested, b"ab") && find_bytes(&m_pike_nested, b"ab").is_none());
    // a(?!(?-u:\xff)) (runtime budget): byte-mode \xff rejects only raw 0xFF.
    let m_raw_ff = Matcher::compile(
        "a(?!(?-u:\\xff))",
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(
        is_match_bytes(&m_raw_ff, b"a\xfe")
            && matches!(find_bytes(&m_raw_ff, b"a\xfe"), Some(Span { lo: 0, hi: 1 }))
    );
    assert!(!is_match_bytes(&m_raw_ff, b"a\xff") && find_bytes(&m_raw_ff, b"a\xff").is_none());
}
