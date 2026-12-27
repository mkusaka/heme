use super::*;
use crate::*;

pub(crate) fn posix_refused(pattern: &str, dialect: Dialect) -> bool {
    match (|| {
        let _ = Matcher::compile(
            pattern,
            CompileOptions {
                dialect,
                ..CompileOptions::default()
            },
        )?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    }
}

#[test]
fn dialect_enum_derives_copy_eq_show_and_default_leaves_syntax_unchanged() {
    let d_def = Dialect::Default;
    let d_bre = Dialect::PosixBre;
    let d_ere = Dialect::PosixEre;
    let d_copy = d_bre;
    assert_eq!(d_bre, d_copy);
    assert!(d_def != d_bre && d_def != d_ere && d_bre != d_ere);
    assert!(
        format!("{d_def:?}").len() > 0
            && format!("{d_bre:?}").len() > 0
            && format!("{d_ere:?}").len() > 0
    );
    let options = CompileOptions::default();
    assert_eq!(options.dialect, Dialect::Default);
    let m_digit = Matcher::compile(
        "\\d+",
        CompileOptions {
            dialect: Dialect::Default,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_digit.matches("42") && !m_digit.matches("d"));
    let m_nc = Matcher::compile(
        "(?:ab)",
        CompileOptions {
            dialect: Dialect::Default,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_nc.matches("ab") && m_nc.capture_names().len() == 0);
    let m_lazy = Matcher::compile(
        "a+?",
        CompileOptions {
            dialect: Dialect::Default,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(find(&m_lazy, "aaa"), Some(Span { lo: 0, hi: 1 })));
}

#[test]
fn posixbre_treats_ere_punctuation_as_literal_and_escapes_groups_and_bounds() {
    let lit = Matcher::compile(
        "a+b?c|d(e){1,2}",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(lit.matches("a+b?c|d(e){1,2}"));
    assert!(!lit.matches("aaabc"));
    assert!(!lit.matches("a+b?c"));
    assert!(!lit.matches("de"));
    // Capturing groups \(...\) and nested \(\(...\)\).
    let grp = Matcher::compile(
        "\\(ab\\)\\(cd\\)",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let Some(caps) = grp.captures("xxabcdyy") else {
        unreachable!();
        return;
    };
    assert!(caps.text("xxabcdyy", 0).as_deref() == Some("abcd"));
    assert!(caps.text("xxabcdyy", 1).as_deref() == Some("ab"));
    assert!(caps.text("xxabcdyy", 2).as_deref() == Some("cd"));
    let nested = Matcher::compile(
        "\\(\\(a\\)\\)",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let Some(ncaps) = nested.captures("a") else {
        unreachable!();
        return;
    };
    assert!(matches!(ncaps.get(1), Some(Span { lo: 0, hi: 1 })));
    assert!(matches!(ncaps.get(2), Some(Span { lo: 0, hi: 1 })));
    // No inline group prefix: \(?:a\) matches literal "?:a" and captures it as group 1.
    let qcolon = Matcher::compile(
        "\\(?:a\\)",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(qcolon.matches("?:a"));
    assert!(!qcolon.matches("a"));
    let Some(qcaps) = qcolon.captures("?:a") else {
        unreachable!();
        return;
    };
    assert!(qcaps.text("?:a", 1).as_deref() == Some("?:a"));
    // Bounds \{m\}, \{m,\}, \{m,n\} and \{0\}.
    let b_exact = Matcher::compile(
        "a\\{2\\}",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(!b_exact.matches("a") && b_exact.matches("aa") && !b_exact.matches("aaa"));
    let b_min = Matcher::compile(
        "a\\{2,\\}",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(!b_min.matches("a") && b_min.matches("aa") && b_min.matches("aaaa"));
    let b_range = Matcher::compile(
        "a\\{1,3\\}",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(
        !b_range.matches("")
            && b_range.matches("a")
            && b_range.matches("aaa")
            && !b_range.matches("aaaa")
    );
    let b_zero = Matcher::compile(
        "a\\{0\\}b",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(b_zero.matches("b") && !b_zero.matches("ab"));
    let b_grp = Matcher::compile(
        "\\(ab\\)\\{2\\}",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(b_grp.matches("abab") && !b_grp.matches("ab"));
    // Escaped BRE specials match literally; no GNU \+ \? \| extensions.
    let esc = Matcher::compile(
        "\\.\\[\\\\\\*\\^\\$",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(esc.matches(".[\\*^$"));
    assert!(!esc.matches("x[\\*^$"));
    let no_gnu = Matcher::compile(
        "a\\+b\\?c\\|d",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(no_gnu.matches("a+b?c|d"));
    assert!(!no_gnu.matches("aab"));
}

#[test]
fn posixbre_context_sensitive_anchors_and_star_plus_syntax_errors() {
    let lead_star = Matcher::compile(
        "*a",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(lead_star.matches("*a") && !lead_star.matches("aa") && !lead_star.matches("a"));
    let caret_star = Matcher::compile(
        "^*a",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find(&caret_star, "*ab"),
        Some(Span { lo: 0, hi: 2 })
    ));
    assert!(find(&caret_star, "x*a").is_none());
    assert!(find(&caret_star, "a").is_none());
    let dbl_star = Matcher::compile(
        "**a",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(dbl_star.matches("a") && dbl_star.matches("*a") && dbl_star.matches("***a"));
    let caret_dbl_star = Matcher::compile(
        "^**a",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(caret_dbl_star.matches("a") && caret_dbl_star.matches("**a"));
    let grp_star = Matcher::compile(
        "\\(*a\\)",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(grp_star.matches("*a") && !grp_star.matches("aa"));
    let rep_a = Matcher::compile(
        "a*",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(rep_a.matches("") && rep_a.matches("aaa"));
    // ^ is anchor only at start or immediately after \(.
    let anc = Matcher::compile(
        "^a$",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(is_match(&anc, "a") && !is_match(&anc, "ba") && !is_match(&anc, "ab"));
    let mid_caret = Matcher::compile(
        "a^b",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(mid_caret.matches("a^b") && !mid_caret.matches("ab"));
    let dbl_caret = Matcher::compile(
        "^^a",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find(&dbl_caret, "^a"),
        Some(Span { lo: 0, hi: 2 })
    ));
    assert!(find(&dbl_caret, "x^a").is_none());
    // $ is anchor only at end or immediately before \).
    let pat_mid_dol = "a$b".to_string();
    assert_eq!(pat_mid_dol.len(), 3);
    let mid_dol = Matcher::compile(
        &pat_mid_dol,
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(mid_dol.matches("a$b") && !mid_dol.matches("ab"));
    let pat_dol_star = "$*".to_string();
    assert_eq!(pat_dol_star.len(), 2);
    let dol_star = Matcher::compile(
        &pat_dol_star,
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(dol_star.matches("") && dol_star.matches("$$$"));
    let grp_anc = Matcher::compile(
        "\\(^a$\\)",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(is_match(&grp_anc, "a") && !is_match(&grp_anc, "ba") && !is_match(&grp_anc, "ab"));
    // Backreferences, unmatched groups/braces, bad bounds, stacked quantifiers, and trailing \.
    assert!(posix_refused("\\(a\\)\\1", Dialect::PosixBre));
    assert!(posix_refused("\\9", Dialect::PosixBre));
    assert!(posix_refused("\\(a", Dialect::PosixBre));
    assert!(posix_refused("a\\)", Dialect::PosixBre));
    assert!(posix_refused("a\\}", Dialect::PosixBre));
    assert!(posix_refused("\\{1\\}", Dialect::PosixBre));
    assert!(posix_refused("^\\{1\\}", Dialect::PosixBre));
    assert!(posix_refused("a\\{3,1\\}", Dialect::PosixBre));
    assert!(posix_refused("a\\{abc\\}", Dialect::PosixBre));
    assert!(posix_refused("a\\{\\}", Dialect::PosixBre));
    assert!(posix_refused("a\\{,2\\}", Dialect::PosixBre));
    assert!(posix_refused("a\\{1", Dialect::PosixBre));
    assert!(posix_refused("a\\{1}", Dialect::PosixBre));
    assert!(posix_refused("a\\{1, 2\\}", Dialect::PosixBre));
    assert!(posix_refused("a**", Dialect::PosixBre));
    assert!(posix_refused("a*\\{2\\}", Dialect::PosixBre));
    assert!(posix_refused("a\\{2\\}*", Dialect::PosixBre));
    assert!(posix_refused("abc\\", Dialect::PosixBre));
}

#[test]
fn posixere_grammar_strict_anchors_escapes_longest_mode_and_errors() {
    let m_ops = Matcher::compile(
        "(ab|cd)+e?f{2}g{1,2}h{2,}",
        CompileOptions {
            dialect: Dialect::PosixEre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_ops.matches("abcdffgghh"));
    assert_eq!(m_ops.matches("abefgghhh"), false);
    assert!(m_ops.matches("abeffghhh"));
    // ^ and $ are always anchors anywhere outside [...].
    let mid_caret = Matcher::compile(
        "a^b",
        CompileOptions {
            dialect: Dialect::PosixEre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(!is_match(&mid_caret, "a^b") && !is_match(&mid_caret, "ab"));
    let pat_mid_dol = "a$b".to_string();
    let mid_dol = Matcher::compile(
        &pat_mid_dol,
        CompileOptions {
            dialect: Dialect::PosixEre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(!is_match(&mid_dol, "a$b") && !is_match(&mid_dol, "ab"));
    // Escaped ERE metacharacters match literally; \d is NOT a digit class.
    let esc = Matcher::compile(
        "\\+\\?\\|\\(\\)\\{",
        CompileOptions {
            dialect: Dialect::PosixEre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(esc.matches("+?|(){"));
    let m_d = Matcher::compile(
        "\\d",
        CompileOptions {
            dialect: Dialect::PosixEre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(!is_match(&m_d, "5") && m_d.matches("d"));
    let m_w = Matcher::compile(
        "\\w\\s",
        CompileOptions {
            dialect: Dialect::PosixEre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(!is_match(&m_w, "a ") && m_w.matches("ws"));
    // Unmatched ) and bare } outside a bound match literally per POSIX.1-2017 §9.4.3.
    let unmatched_r = Matcher::compile(
        "a)",
        CompileOptions {
            dialect: Dialect::PosixEre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(unmatched_r.matches("a)"));
    let bare_rb = Matcher::compile(
        "a}",
        CompileOptions {
            dialect: Dialect::PosixEre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(bare_rb.matches("a}"));
    // Leftmost-longest with longest: true (including runtime PikeVM path).
    let m_long = Matcher::compile(
        "a|ab",
        CompileOptions {
            dialect: Dialect::PosixEre,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(find(&m_long, "ab"), Some(Span { lo: 0, hi: 2 })));
    let m_pike_first = Matcher::compile(
        "^a|^ab|zz",
        CompileOptions {
            dialect: Dialect::PosixEre,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find(&m_pike_first, "ab"),
        Some(Span { lo: 0, hi: 1 })
    ));
    let m_pike_long = Matcher::compile(
        "^a|^ab|zz",
        CompileOptions {
            dialect: Dialect::PosixEre,
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find(&m_pike_long, "ab"),
        Some(Span { lo: 0, hi: 2 })
    ));
    // Matcher.compile_with_unicode, ucp, and word options compose with dialect.
    let m_u = Matcher::compile_with_unicode(
        "[[:alpha:]]+",
        &ascii(),
        CompileOptions {
            dialect: Dialect::PosixEre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_u.matches("abc") && !m_u.matches("é"));
    let m_ucp = Matcher::compile(
        "^[[:alpha:]]+$",
        CompileOptions {
            dialect: Dialect::PosixEre,
            ucp: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_ucp.matches("café"));
    let m_word = Matcher::compile(
        "cat|dog",
        CompileOptions {
            dialect: Dialect::PosixEre,
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(find(&m_word, "catalog").is_none());
    assert!(matches!(
        find(&m_word, "the cat!"),
        Some(Span { lo: 4, hi: 7 })
    ));
    // Refused Perl/PCRE extensions, backreferences, and invalid quantifiers/groups/bounds.
    assert!(posix_refused("(?:a)", Dialect::PosixEre));
    assert!(posix_refused("(?i)a", Dialect::PosixEre));
    assert!(posix_refused("(?=a)", Dialect::PosixEre));
    assert!(posix_refused("a*?", Dialect::PosixEre));
    assert!(posix_refused("a+?", Dialect::PosixEre));
    assert!(posix_refused("a??", Dialect::PosixEre));
    assert!(posix_refused("a{1,2}?", Dialect::PosixEre));
    assert!(posix_refused("a++", Dialect::PosixEre));
    assert!(posix_refused("a**", Dialect::PosixEre));
    assert!(posix_refused("a{1}{2}", Dialect::PosixEre));
    assert!(posix_refused("*", Dialect::PosixEre));
    assert!(posix_refused("+", Dialect::PosixEre));
    assert!(posix_refused("?", Dialect::PosixEre));
    assert!(posix_refused("{1}", Dialect::PosixEre));
    assert!(posix_refused("a|*", Dialect::PosixEre));
    assert!(posix_refused("^*", Dialect::PosixEre));
    assert!(posix_refused("(a", Dialect::PosixEre));
    assert!(posix_refused("a{3,1}", Dialect::PosixEre));
    assert!(posix_refused("a{}", Dialect::PosixEre));
    assert!(posix_refused("a{,2}", Dialect::PosixEre));
    assert!(posix_refused("a{1, 2}", Dialect::PosixEre));
    assert!(posix_refused("a{1", Dialect::PosixEre));
    assert!(posix_refused("(a)\\1", Dialect::PosixEre));
    assert!(posix_refused("abc\\", Dialect::PosixEre));
}

#[test]
fn posix_bracket_expressions_in_both_bre_and_ere() {
    let dialects: &[Dialect] = &[Dialect::PosixBre, Dialect::PosixEre];
    for i in 0..dialects.len() {
        let d = dialects[i];
        // Backslash is literal inside [...].
        let bs_d = Matcher::compile(
            "[\\d]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(bs_d.matches("\\") && bs_d.matches("d") && !bs_d.matches("5"));
        // [\]] is class {\} followed by literal ].
        let bs_rb = Matcher::compile(
            "[\\]]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(bs_rb.matches("\\]") && !bs_rb.matches("]"));
        // Leading ] after [ or [^ is literal ].
        let lead_rb = Matcher::compile(
            "[]a]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(lead_rb.matches("]") && lead_rb.matches("a") && !lead_rb.matches("b"));
        let neg_rb = Matcher::compile(
            "[^]a]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(!neg_rb.matches("]") && !neg_rb.matches("a") && neg_rb.matches("b"));
        // Leading or trailing - is literal.
        let dash_l = Matcher::compile(
            "[-a]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(dash_l.matches("-") && dash_l.matches("a") && !dash_l.matches("b"));
        let dash_r = Matcher::compile(
            "[a-]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(dash_r.matches("-") && dash_r.matches("a") && !dash_r.matches("b"));
        let dash_range = Matcher::compile(
            "[--0]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(dash_range.matches("-") && dash_range.matches(".") && dash_range.matches("0"));
        // No nested [...] or set operators (&&, ~~); [a--b] is inverted range a..-.
        let no_nest = Matcher::compile(
            "[[a]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(no_nest.matches("[") && no_nest.matches("a") && !no_nest.matches("]"));
        let no_and = Matcher::compile(
            "[a&&b]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(no_and.matches("a") && no_and.matches("&") && no_and.matches("b"));
        assert!(posix_refused("[a--b]", d));
        // Standard POSIX character classes.
        let dig = Matcher::compile(
            "[[:digit:]]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(dig.matches("7") && !dig.matches("a"));
        let alp = Matcher::compile(
            "[[:alpha:]]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(alp.matches("Z") && !alp.matches("7"));
        let xdig = Matcher::compile(
            "[[:xdigit:]]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(xdig.matches("f") && xdig.matches("A") && !xdig.matches("g"));
        let aln = Matcher::compile(
            "[[:alnum:]]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(aln.matches("a") && aln.matches("9") && !aln.matches("_"));
        let sp = Matcher::compile(
            "[[:space:]]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(sp.matches(" ") && sp.matches("\t") && sp.matches("\n"));
        let blk = Matcher::compile(
            "[[:blank:]]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(blk.matches(" ") && blk.matches("\t") && !blk.matches("\n"));
        let low = Matcher::compile(
            "[[:lower:]]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(low.matches("z") && !low.matches("Z"));
        let upp = Matcher::compile(
            "[[:upper:]]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(upp.matches("A") && !upp.matches("a"));
        let pun = Matcher::compile(
            "[[:punct:]]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(pun.matches("!") && !pun.matches("a"));
        let prt = Matcher::compile(
            "[[:print:]]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(prt.matches(" ") && !prt.matches("\t"));
        let grp = Matcher::compile(
            "[[:graph:]]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(grp.matches("!") && !grp.matches(" "));
        let ctl = Matcher::compile(
            "[[:cntrl:]]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(ctl.matches("\t") && !ctl.matches(" "));
        // Trailing - after POSIX class is literal; class as range endpoint is refused.
        let cls_dash = Matcher::compile(
            "[[:digit:]-]",
            CompileOptions {
                dialect: d,
                ..CompileOptions::default()
            },
        )
        .unwrap();
        assert!(cls_dash.matches("3") && cls_dash.matches("-") && !cls_dash.matches("a"));
        assert!(posix_refused("[[:digit:]-z]", d));
        assert!(posix_refused("[a-[:digit:]]", d));
        // Unclosed brackets, unknown/negated classes, collating symbols, and equivalence classes.
        assert!(posix_refused("[abc", d));
        assert!(posix_refused("[]", d));
        assert!(posix_refused("[^]", d));
        assert!(posix_refused("[[:alpha]", d));
        assert!(posix_refused("[[:bogus:]]", d));
        assert!(posix_refused("[[:^digit:]]", d));
        assert!(posix_refused("[[.ch.]]", d));
        assert!(posix_refused("[[=a=]]", d));
        assert!(posix_refused("[[.ch.]a]", d));
        assert!(posix_refused("[[=a=]b]", d));
        assert!(posix_refused("[z-a]", d));
    }
}

#[test]
fn posix_dialects_preserve_source_spans_byte_mode_and_extra_edge_cases() {
    // Source-byte spans in Refused point into the caller's pattern.
    let bad_ere = match (|| {
        let _ = Matcher::compile(
            "a*?",
            CompileOptions {
                dialect: Dialect::PosixEre,
                ..CompileOptions::default()
            },
        )?;
        Ok((99, 99))
    })() {
        Ok(v) => v,
        Err(Refused { from, to, .. }) => (from, to),
    };
    assert!(bad_ere.0 == 2 && bad_ere.1 == 3);
    let bad_br = match (|| {
        let _ = Matcher::compile(
            "\\(a\\)\\1",
            CompileOptions {
                dialect: Dialect::PosixBre,
                ..CompileOptions::default()
            },
        )?;
        Ok((99, 99))
    })() {
        Ok(v) => v,
        Err(Refused { from, to, .. }) => (from, to),
    };
    assert!(bad_br.0 == 5 && bad_br.1 == 7);
    let bad_col = match (|| {
        let _ = Matcher::compile(
            "[[.ch.]]",
            CompileOptions {
                dialect: Dialect::PosixEre,
                ..CompileOptions::default()
            },
        )?;
        Ok((99, 99))
    })() {
        Ok(v) => v,
        Err(Refused { from, to, .. }) => (from, to),
    };
    assert!(bad_col.0 == 1 && bad_col.1 == 7);
    // Empty pattern, ^$, a$$ (literal $ then end anchor), and non-ASCII escape in BRE.
    let emp = Matcher::compile(
        "",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(emp.matches(""));
    let emp_anc = Matcher::compile(
        "^$",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(emp_anc.matches("") && !emp_anc.matches("a"));
    let pat_dd = "a$$".to_string();
    assert_eq!(pat_dd.len(), 3);
    let m_dd = Matcher::compile(
        &pat_dd,
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_dd.matches("a$") && !m_dd.matches("a$x"));
    let m_nd = Matcher::compile(
        "\\d\\n",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_nd.matches("dn") && !m_nd.matches("5\n"));
    let m_utf = Matcher::compile(
        "\\é",
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_utf.matches("é"));
    // Empty alternation in ERE matches empty string, matching default pkg/regex semantics.
    let m_alt_emp = Matcher::compile(
        "a|",
        CompileOptions {
            dialect: Dialect::PosixEre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_alt_emp.matches("a") && m_alt_emp.matches(""));
    // Byte mode (unicode: false, budget: .Runtime) matches raw non-UTF-8 bytes in [^a].
    let m_neg_b = Matcher::compile(
        "[^a]",
        CompileOptions {
            dialect: Dialect::PosixEre,
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(is_match_bytes(&m_neg_b, b"\xff"));
    assert!(!is_match_bytes(&m_neg_b, b"a"));
    let m_asc_b = Matcher::compile(
        "[[:alpha:]]",
        CompileOptions {
            dialect: Dialect::PosixBre,
            unicode: false,
            ucp: true,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(is_match_bytes(&m_asc_b, b"a"));
    assert!(!is_match_bytes(&m_asc_b, b"\xc3\xa9"));
    // Matcher.from_parsed ignores dialect (parse-time option).
    let parsed_def = parse_unicode("\\d+").unwrap();
    let m_fp = Matcher::from_parsed(
        &parsed_def,
        CompileOptions {
            dialect: Dialect::PosixBre,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_fp.matches("123") && !m_fp.matches("d"));
    // Nesting past PAT_DEPTH (32) is refused in both dialects.
    let deep_ere = "((((((((((((((((((((((((((((((((a))))))))))))))))))))))))))))))))".to_string();
    assert!(posix_refused(&deep_ere, Dialect::PosixEre));
    let mut deep_bre = String::new();
    for _i in 0..32 {
        deep_bre.push_str("\\(");
    }
    deep_bre.push_str("a");
    for _i in 0..32 {
        deep_bre.push_str("\\)");
    }
    assert!(posix_refused(&deep_bre, Dialect::PosixBre));
    // Exceeding the const-bounded 64-capture cap in BRE spans both bytes of `\(`.
    let mut many_bre = String::new();
    for _i in 0..65 {
        many_bre.push_str("\\(a\\)");
    }
    let bad_cap = match (|| {
        let _ = Matcher::compile(
            &many_bre,
            CompileOptions {
                dialect: Dialect::PosixBre,
                ..CompileOptions::default()
            },
        )?;
        Ok((0, 0))
    })() {
        Ok(v) => v,
        Err(Refused { from, to, .. }) => (from, to),
    };
    assert!(bad_cap.0 == 320 && bad_cap.1 == 322);
}
