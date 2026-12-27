//! Regression tests for the DFA budget, PCRE end anchors, smart case, huge quantifier bounds,
//! surrogate coalescing, PCRE category-code folding, flat bracket scanning, and template keys.
use super::*;
use crate::*;

/// Whether the regular dialect refuses `p`.
pub(crate) fn fix_refused(p: &str) -> bool {
    match (|| {
        let _m = Matcher::compile(p, CompileOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    }
}

/// Whether the PCRE dialect refuses `p`.
pub(crate) fn fix_pcre_refused(p: &str) -> bool {
    match (|| {
        let _m = compile_pcre(p)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    }
}

/// Whether `pattern_unicode` refuses `p`.
pub(crate) fn fix_pattern_refused(p: &str) -> bool {
    match (|| {
        let _c = pattern_unicode(p)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    }
}

/// Whether the runtime matcher refuses `p` while parsing or compiling.
pub(crate) fn fix_runtime_refused(p: &str) -> bool {
    match (|| {
        let _m = Matcher::from_parsed(
            &parse_runtime(p)?,
            CompileOptions {
                budget: BudgetMode::Runtime,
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
fn pcre_plain_dollar_and_z_match_before_one_final_newline_crlf_pairs_included() {
    let m = compile_pcre("foo$").unwrap();
    assert!(m.is_match("foo".as_bytes()));
    assert!(m.is_match("foo\n".as_bytes()));
    assert!(!m.is_match("foo\n\n".as_bytes()));
    assert!(matches!(
        m.find("xfoo\n".as_bytes()),
        Some(Span { lo: 1, hi: 4 })
    ));
    let z = compile_pcre("foo\\Z").unwrap();
    assert!(z.is_match("foo\n".as_bytes()));
    assert!(!z.is_match("foo\r\n".as_bytes()));
    let z_crlf = compile_pcre_with(
        "foo\\Z",
        PcreOptions {
            crlf: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(z_crlf.is_match("foo\r\n".as_bytes()));
    let d_crlf = compile_pcre_with(
        "foo$",
        PcreOptions {
            crlf: true,
            ..PcreOptions::default()
        },
    )
    .unwrap();
    assert!(d_crlf.is_match("foo\r\n".as_bytes()));
    // A PCRE `$` states PCRE2 semantics, so `-P` must use the PCRE engine; the fast path is unchanged.
    assert!(pcre_only_semantics("foo$"));
    assert!(!needs_pcre("foo$"));
}

#[test]
fn pcre_only_semantics_sends_r_recursion_to_the_pcre_compiler() {
    assert!(pcre_only_semantics("^(?:a(?R)b|c)$"));
    assert!(pcre_only_semantics("(?-R)"));
    assert!(!needs_pcre("(?R)"));
    assert!(fix_pcre_refused("(?R)"));
    assert!(fix_pcre_refused("(?-R)"));
}

#[test]
fn dfa_budget_reads_one_state_s_forks_once_for_a_five_branch_pattern() {
    let parsed = parse_unicode("^(alpha.*|.*beta.*|.*-gamma(.*)|.*delta.*|epsilon-.*)").unwrap();
    let m = Matcher::from_parsed(&parsed, CompileOptions::default()).unwrap();
    assert!(m.matches("alpha"));
    assert!(m.matches("alpha xyz"));
    assert!(m.matches("xxbeta yy"));
    assert!(m.matches("-gamma(z)"));
    assert!(m.matches("QQdelta!"));
    assert!(m.matches("epsilon-7"));
    assert!(!m.matches("zeta"));
}

#[test]
fn huge_quantifier_bounds_are_refused_instead_of_silently_clamped() {
    assert!(fix_refused("a{10000000000,1000000000}"));
    assert!(fix_refused("a{1000000000}"));
    assert!(fix_pcre_refused("(?:){10000000009,1000000005}"));
    assert!(fix_pcre_refused("a{10000000000,1000000000}"));
    // Runtime budgets skip PAT_UNROLL, so the decimal bound itself must refuse.
    assert!(fix_runtime_refused("a{10000000000,1000000000}"));
    assert!(fix_runtime_refused("a{4294967296}"));
    let mut p = pat_parser("4294967295", false);
    assert_eq!(pat_decimal(&mut p).unwrap(), 4294967295);
}

#[test]
fn pattern_unicode_folds_the_surrogate_block_onto_u_e000() {
    let any = pattern_unicode("\\p{Any}").unwrap();
    assert_eq!(pieces(&any, "ab"), "a|b");
    let assigned = pattern_unicode("\\P{Cn}|\\p{Cn}").unwrap();
    assert_eq!(pieces(&assigned, "a"), "a");
    let dot_all = pattern_unicode("(?s).").unwrap();
    assert_eq!(pieces(&dot_all, "a\n"), "a|\n");
    assert!(fix_pattern_refused("\\p{Cs}"));
    assert!(fix_pattern_refused("\\P{Cs}"));
    assert!(fix_pattern_refused("\\p{^Cs}"));
}

#[test]
fn pattern_partition_coalesces_surrogates_before_the_class_cap() {
    let p63 =
        "\\p{Any}0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz[01]".to_string();
    let m63 = Matcher::compile(&p63, CompileOptions::default()).unwrap();
    assert!(m63.matches("x0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0"));
    let p64 = "\\p{Any}0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz!".to_string();
    assert!(fix_refused(&p64));
    let m64 = Matcher::from_parsed(
        &parse_runtime(&p64).unwrap(),
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m64.matches("x0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz!"));
}

#[test]
fn pcre_category_codes_fold_case_while_the_regular_dialect_refuses_cs() {
    let upper = compile_pcre("\\p{lu}+").unwrap();
    assert!(upper.is_match("ABC".as_bytes()));
    assert!(!upper.is_match("abc".as_bytes()));
    let cased = compile_pcre("\\p{lc}+").unwrap();
    assert!(cased.is_match("AbC".as_bytes()));
    let amp = compile_pcre("\\p{l&}+").unwrap();
    assert!(amp.is_match("aA".as_bytes()));
    let cs = compile_pcre("\\p{cs}").unwrap();
    assert!(!cs.is_match("a".as_bytes()));
    let not_cs = compile_pcre("\\P{Cs}").unwrap();
    assert!(not_cs.is_match("a".as_bytes()));
    let underscored = compile_pcre("\\p{l_u}").unwrap();
    assert!(underscored.is_match("A".as_bytes()));
    assert!(!underscored.is_match("a".as_bytes()));
    let dashed = compile_pcre("\\p{l-u}").unwrap();
    assert!(dashed.is_match("A".as_bytes()));
    assert!(!dashed.is_match("a".as_bytes()));
    // PCRE2 takes no long name, no `gc=` prefix and no `Is` prefix for a category.
    assert!(fix_pcre_refused("\\p{Uppercase_Letter}"));
    assert!(fix_pcre_refused("\\p{gc=Lu}"));
    assert!(fix_pcre_refused("\\p{Is_Lu}"));
    assert!(fix_pcre_refused("\\p{IsGreek}"));
    // Rust `regex-syntax` refuses the surrogate category in either polarity.
    assert!(fix_refused("\\p{Cs}"));
    assert!(fix_refused("\\P{Cs}"));
    assert!(fix_refused("\\p{^Cs}"));
}

#[test]
fn class_dependent_ahead_gates_converge_onto_one_take_node() {
    let both = Matcher::compile("(?:\\b|\\B)x", CompileOptions::default()).unwrap();
    assert!(both.matches("x"));
    assert!(is_match(&both, " x"));
    assert!(is_match(&both, "ax"));
    assert!(matches!(find(&both, "a x"), Some(Span { lo: 2, hi: 3 })));
    assert!(!is_match(&both, "a y"));
}

#[test]
fn needs_pcre_reads_a_bracket_inside_a_class_as_flat_pcre2_does() {
    assert!(needs_pcre("([a[])\\1"));
    assert!(!needs_pcre("[[a](?=b)]"));
    assert!(!needs_pcre("[[a]{]"));
    assert!(!needs_pcre("[[a-z]]"));
    assert!(!needs_pcre("[a[]"));
}

#[test]
fn validate_template_reads_braced_keys_exactly_as_expansion_does() {
    let names: &[String] = &["y".to_string(), "a-b".to_string()];
    validate_template("${y} $1", names, 1).unwrap();
    assert!(match (|| {
        validate_template("${a-b}", names, 1)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    });
    let why = match (|| {
        validate_template("${${1}", names, 1)?;
        Ok(String::new())
    })() {
        Ok(v) => v,
        Err(Refused { why, .. }) => why,
    };
    assert!(why.contains("unclosed"));
}

#[test]
fn pcre_literal_range_scan_sees_a_range_that_ends_at_a_dash() {
    assert_eq!(pcre_literal_nl_at("[\\x09--]"), Some(5));
    assert_eq!(pcre_literal_cr_at("[\\x09--]"), Some(5));
    assert!(pcre_literal_nl_at("[[a-z]--[x]]").is_none());
}

#[test]
fn smart_case_reads_the_resolved_general_category_not_its_spelling() {
    assert!(
        analyze_runtime("\\p{Uppercase_Letter}")
            .unwrap()
            .has_upper_literal
    );
    assert!(analyze_runtime("\\p{lu}").unwrap().has_upper_literal);
    assert!(analyze_runtime("\\p{LU}").unwrap().has_upper_literal);
    assert!(analyze_runtime("\\p{gc=Lu}").unwrap().has_upper_literal);
    assert!(
        analyze_runtime("\\p{General_Category=Uppercase_Letter}")
            .unwrap()
            .has_upper_literal
    );
    assert!(analyze_runtime("\\p{Is_Lu}").unwrap().has_upper_literal);
    assert!(
        analyze_runtime("\\p{Titlecase_Letter}")
            .unwrap()
            .has_upper_literal
    );
    assert!(
        !analyze_runtime("(?i)\\p{Uppercase_Letter}")
            .unwrap()
            .has_upper_literal
    );
    assert!(
        !analyze_runtime("\\p{Lowercase_Letter}")
            .unwrap()
            .has_upper_literal
    );
}

#[test]
fn class_ranges_spanning_lf_leave_literal_newline_at_unset_to_match_rg_16_0_0() {
    assert!(
        analyze("[\\x00-\\x7f]")
            .unwrap()
            .literal_newline_at
            .is_none()
    );
    assert!(
        analyze("[\\x00-\\x1fa]")
            .unwrap()
            .literal_newline_at
            .is_none()
    );
    let lf_only = analyze("[\\x09-\\x0b]").unwrap();
    assert!(lf_only.literal_newline_at.is_none() && lf_only.literal_cr_at.is_none());
    let both = analyze("[\\x09-\\x0e]").unwrap();
    assert!(both.literal_newline_at.is_none() && matches!(both.literal_cr_at, Some(5)));
    let edge = analyze("[\\x0a-\\x0e]").unwrap();
    assert!(matches!(edge.literal_newline_at, Some(1)) && matches!(edge.literal_cr_at, Some(5)));
    assert!(
        analyze("[^\\x09-\\x0b]")
            .unwrap()
            .literal_newline_at
            .is_none()
    );
    assert!(
        analyze("[\\x09-\\x0e--[\\r]]")
            .unwrap()
            .literal_cr_at
            .is_none()
    );
}

#[test]
fn pinned_unicode_tables_resolve_folded_long_gc_and_cased_letter_general_categories() {
    assert!(whole_wide("\\p{lu}", "A") && !whole_wide("\\p{lu}", "a"));
    assert!(whole_wide("\\p{gc=Lu}", "A") && !whole_wide("\\p{gc=Lu}", "a"));
    assert!(
        whole_wide("\\p{General_Category=Uppercase_Letter}", "A")
            && !whole_wide("\\p{General_Category=Uppercase_Letter}", "a")
    );
    assert!(whole_wide("\\p{Uppercase_Letter}", "A") && !whole_wide("\\p{Uppercase_Letter}", "a"));
    assert!(whole_wide("\\p{Is_Lu}", "A") && !whole_wide("\\p{Is_Lu}", "a"));
    assert!(
        whole_wide("\\p{LC}", "A")
            && whole_wide("\\p{LC}", "é")
            && !whole_wide("\\p{LC}", "東")
            && !whole_wide("\\p{LC}", "1")
    );
    assert!(
        whole_wide("\\p{L&}", "A") && whole_wide("\\p{L&}", "a") && !whole_wide("\\p{L&}", "東")
    );
    assert!(
        Matcher::compile_with_unicode("\\p{lu}", &ascii(), CompileOptions::default())
            .unwrap()
            .matches("Z")
    );
    assert!(
        !Matcher::compile_with_unicode("\\p{lu}", &ascii(), CompileOptions::default())
            .unwrap()
            .matches("z")
    );
    let missing = match (|| {
        let _ =
            Matcher::compile_with_unicode("\\p{NotACategory}", &wide(), CompileOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    };
    assert!(missing);
    let mut p_fold = pat_parser("\\p{lu}", false);
    p_fold.pcre_mode = true;
    assert!(
        pat_general(&mut p_fold, "lu", &wide())
            .unwrap()
            .ranges
            .len()
            > 0
    );
    assert!(
        pat_general(&mut p_fold, "l&", &wide())
            .unwrap()
            .ranges
            .len()
            > 0
    );
    assert_eq!(
        pat_general(&mut p_fold, "Uppercase_Letter", &wide())
            .unwrap()
            .ranges
            .len(),
        0
    );
}
