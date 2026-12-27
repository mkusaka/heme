use super::*;
use crate::*;

pub(crate) fn co_is_refused_why(pat: &str, u: &Unicode, want: &str) -> bool {
    match (|| {
        let _ = parse_runtime_with_unicode(pat, u)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { why, .. }) => why == want,
    }
}

pub(crate) fn co_parse_refused_why(pat: &str, u: &Unicode, want: &str) -> bool {
    match (|| {
        let _ = parse(pat, u)?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { why, .. }) => why == want,
    }
}

#[test]
fn compileoptions_defaults_unicode_mode_ascii_posix_classes_const_bounded_dfa_and_syntax_forms() {
    let m_struct = Matcher::compile("\\w+", CompileOptions::default()).unwrap();
    let m_inferred = Matcher::compile("\\w+", CompileOptions::default()).unwrap();
    assert!(m_struct.matches("café"));
    assert!(m_inferred.matches("café"));
    // Default ucp is false: [[:alpha:]] matches ASCII letters only.
    let m_posix = Matcher::compile("^[[:alpha:]]+$", CompileOptions::default()).unwrap();
    assert!(m_posix.matches("abc"));
    assert!(!m_posix.matches("é"));
    // Default budget is ConstBounded: exponential DFA blowup is refused.
    let refused = match (|| {
        let _ = Matcher::compile("(a|b)*a(a|b){20}", CompileOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => true,
    };
    assert!(refused);
    // CompileOptions is Copy and can be reused across calls without cloning.
    let opts = CompileOptions {
        ucp: true,
        ..CompileOptions::default()
    };
    let m1 = Matcher::compile("^[[:alpha:]]+$", opts).unwrap();
    let m2 = Matcher::compile("[[:digit:]]+", opts).unwrap();
    assert!(m1.matches("é"));
    assert!(m2.matches("123"));
}

#[test]
fn compileoptions_ucp_and_word_options_match_via_struct_and_trailing_labeled_args() {
    let m_ucp = Matcher::compile(
        "^[[:alpha:]]+$",
        CompileOptions {
            ucp: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_ucp.matches("café"));
    assert!(!m_ucp.matches("123"));
    // Unicode whole-word boundaries treat é as a word scalar.
    let m_word = Matcher::compile(
        "caf",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(find(&m_word, "caf!"), Some(Span { lo: 0, hi: 3 })));
    assert!(find(&m_word, "café").is_none());
    assert!(find(&m_word, "xcaf").is_none());
    // Inline (?-u) switches whole-word boundaries to ASCII.
    let m_word_ascii = Matcher::compile(
        "(?-u)caf",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find(&m_word_ascii, "café"),
        Some(Span { lo: 0, hi: 3 })
    ));
    // Explicit struct matches trailing labeled args.
    let m_word_struct = Matcher::compile(
        "caf",
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(find(&m_word_struct, "café").is_none());
    assert!(matches!(
        find(&m_word_struct, "caf "),
        Some(Span { lo: 0, hi: 3 })
    ));
}

#[test]
fn compileoptions_unicode_false_byte_mode_and_runtime_budget() {
    // Runtime budget allows a pattern whose DFA outgrows the const-bounded table by falling back to PikeVM.
    let m_rt = Matcher::compile(
        "(a|b)*a(a|b){20}",
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_rt.uses_pike());
    let word21 = "abbbbbbbbbbbbbbbbbbbb".to_string();
    assert!(is_match(&m_rt, &word21));
    // Runtime budget also works with whole-word wrapping.
    let m_rt_word = Matcher::compile(
        "(a|b)*a(a|b){20}",
        CompileOptions {
            word: true,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(is_match(&m_rt_word, &format!(" {word21} ")));
    assert!(!is_match(&m_rt_word, &format!("x{word21}")));
    // Byte mode (unicode: false) with runtime budget matches raw non-UTF-8 bytes and ASCII boundaries.
    let m_bytes = Matcher::compile(
        "\\xff",
        CompileOptions {
            unicode: false,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(is_match_bytes(&m_bytes, b"\xff"));
    let m_bytes_word = Matcher::compile(
        "caf",
        CompileOptions {
            unicode: false,
            word: true,
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find_bytes(&m_bytes_word, b"caf\xc3\xa9"),
        Some(Span { lo: 0, hi: 3 })
    ));
    assert!(matches!(
        find_bytes(&m_bytes_word, b"\xffcaf\xff"),
        Some(Span { lo: 1, hi: 4 })
    ));
    assert!(find_bytes(&m_bytes_word, b"cafx").is_none());
}

#[test]
fn compileoptions_longest_enforces_posix_leftmost_longest_on_pikevm_paths() {
    let parsed = parse_runtime("^a|^ab|zz").unwrap();
    let m_first = Matcher::from_parsed(
        &parsed,
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_first.uses_pike());
    assert!(matches!(find(&m_first, "ab"), Some(Span { lo: 0, hi: 1 })));
    let m_long = Matcher::from_parsed(
        &parsed,
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_long.uses_pike());
    assert!(matches!(find(&m_long, "ab"), Some(Span { lo: 0, hi: 2 })));
    let m_compile_long = Matcher::compile(
        "^a|^ab|zz",
        CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_compile_long.uses_pike());
    assert!(matches!(
        find(&m_compile_long, "ab"),
        Some(Span { lo: 0, hi: 2 })
    ));
}

#[test]
fn matcher_compile_with_unicode_borrows_pinned_tables_for_plain_and_whole_word_matching() {
    let u_ascii = ascii();
    let m_a = Matcher::compile_with_unicode(
        "caf",
        &u_ascii,
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    let m_a_plain =
        Matcher::compile_with_unicode("\\w+", &u_ascii, CompileOptions::default()).unwrap();
    assert!(m_a.fast);
    assert!(matches!(find(&m_a, "café"), Some(Span { lo: 0, hi: 3 })));
    assert!(!m_a_plain.matches("café"));
    // Custom pinned tables declaring é as a letter make é part of the whole-word set.
    let u_wide = wide();
    let m_w = Matcher::compile_with_unicode(
        "caf",
        &u_wide,
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(find(&m_w, "café").is_none());
    assert!(matches!(find(&m_w, "caf!"), Some(Span { lo: 0, hi: 3 })));
}

#[test]
fn matcher_from_parsed_supports_default_runtime_word_on_builtin_or_ascii_trees_and_refuses_custom_word_trees()
 {
    let p_plain = parse_unicode("caf").unwrap();
    let m_def = Matcher::from_parsed(&p_plain, CompileOptions::default()).unwrap();
    assert!(matches!(find(&m_def, "café"), Some(Span { lo: 0, hi: 3 })));
    // word: true on builtin Parsed without an existing word set in parsed.sets.
    let m_word = Matcher::from_parsed(
        &p_plain,
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(find(&m_word, "café").is_none());
    assert!(matches!(find(&m_word, "caf!"), Some(Span { lo: 0, hi: 3 })));
    // word: true on builtin Parsed that already contains \w in parsed.sets (no-clone reuse path).
    let p_has_w = parse_unicode("\\w+").unwrap();
    let m_has_w = Matcher::from_parsed(
        &p_has_w,
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find(&m_has_w, "café!"),
        Some(Span { lo: 0, hi: 5 })
    ));
    // word: true on non-builtin Parsed in ASCII mode works via pat_ascii_word.
    let p_ascii_mode = parse("(?-u)caf", &ascii()).unwrap();
    let m_ascii_mode = Matcher::from_parsed(
        &p_ascii_mode,
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find(&m_ascii_mode, "café"),
        Some(Span { lo: 0, hi: 3 })
    ));
    // word: true on non-builtin Parsed in Unicode mode refuses cleanly (caller must pass tables).
    let p_custom = parse("caf", &wide()).unwrap();
    let custom_refused = match (|| {
        let _ = Matcher::from_parsed(
            &p_custom,
            CompileOptions {
                word: true,
                ..CompileOptions::default()
            },
        )?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { why, .. }) => {
            why == "whole-word compilation of custom Unicode tables requires Matcher.compile_with_unicode"
        }
    };
    assert!(custom_refused);
}

#[test]
fn parse_runtime_with_unicode_honors_caller_tables_runtime_budgets_inline_flags_and_word_refusal() {
    // Caller tables stay non-builtin and drive `\w` from the caller's rows.
    let p_ascii = parse_runtime_with_unicode("\\w+", &ascii()).unwrap();
    assert!(!p_ascii.builtin);
    let m_ascii = Matcher::from_parsed(&p_ascii, CompileOptions::default()).unwrap();
    assert!(m_ascii.matches("abc"));
    assert!(!m_ascii.matches("é"));
    let p_wide = parse_runtime_with_unicode("\\w+", &wide()).unwrap();
    assert!(!p_wide.builtin);
    let m_wide = Matcher::from_parsed(&p_wide, CompileOptions::default()).unwrap();
    assert!(m_wide.matches("abc"));
    assert!(m_wide.matches("café"));
    // Runtime budgets lift the const-bounded byte, capture, and atom ceilings.
    let over_bytes = repeat_str("a", PAT_BYTES + 4);
    assert!(over_bytes.len() > PAT_BYTES);
    assert!(co_parse_refused_why(
        &over_bytes,
        &ascii(),
        &format!("a pattern may be at most {PAT_BYTES} bytes")
    ));
    let p_over_bytes = parse_runtime_with_unicode(&over_bytes, &ascii()).unwrap();
    let m_over_bytes = Matcher::from_parsed(
        &p_over_bytes,
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_over_bytes.matches(&over_bytes));
    let over_caps = format!("{}ab", repeat_str("()", PAT_CAPTURES + 4));
    assert!(co_parse_refused_why(
        &over_caps,
        &ascii(),
        &format!("a pattern may name at most {PAT_CAPTURES} capture groups")
    ));
    let p_over_caps = parse_runtime_with_unicode(&over_caps, &ascii()).unwrap();
    assert_eq!(p_over_caps.captures, PAT_CAPTURES + 4);
    let over_atoms = pb_distinct_scalars(PAT_ATOMS + 16);
    assert!(co_parse_refused_why(
        &over_atoms,
        &wide(),
        &format!("a pattern may name at most {PAT_ATOMS} distinct atoms")
    ));
    let p_over_atoms = parse_runtime_with_unicode(&over_atoms, &wide()).unwrap();
    assert_eq!(p_over_atoms.sets.len(), PAT_ATOMS + 16);
    // Runtime caps refuse one past their limit, and backreferences stay refused.
    assert!(co_is_refused_why(
        &repeat_str("a", PAT_RUNTIME_BYTES + 1),
        &ascii(),
        &format!("a pattern may be at most {PAT_RUNTIME_BYTES} bytes")
    ));
    assert!(co_is_refused_why(
        &repeat_str("()", PAT_RUNTIME_CAPTURES + 1),
        &ascii(),
        &format!("a pattern may name at most {PAT_RUNTIME_CAPTURES} capture groups")
    ));
    assert!(co_is_refused_why(
        &pb_distinct_scalars(PAT_RUNTIME_ATOMS + 1),
        &wide(),
        &format!("a pattern may name at most {PAT_RUNTIME_ATOMS} distinct atoms")
    ));
    assert!(co_is_refused_why(
        "([a-z])\\1",
        &ascii(),
        "an unknown escape"
    ));
    // Inline `(?x)` ignores whitespace and comments.
    let p_x = parse_runtime_with_unicode("(?x) a b # comment\n c", &ascii()).unwrap();
    let m_x = Matcher::from_parsed(&p_x, CompileOptions::default()).unwrap();
    assert!(m_x.matches("abc"));
    assert!(!m_x.matches("a b"));
    // Inline `(?-u)` switches `\w` and word boundaries to ASCII; `(?u)` restores Unicode.
    let p_nu = parse_runtime_with_unicode("(?-u)\\w+", &wide()).unwrap();
    let m_nu = Matcher::from_parsed(&p_nu, CompileOptions::default()).unwrap();
    assert!(m_nu.matches("abc"));
    assert!(!m_nu.matches("é"));
    let p_nu_caf = parse_runtime_with_unicode("(?-u)caf", &wide()).unwrap();
    let m_nu_caf = Matcher::from_parsed(
        &p_nu_caf,
        CompileOptions {
            word: true,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(matches!(
        find(&m_nu_caf, "café"),
        Some(Span { lo: 0, hi: 3 })
    ));
    let p_u = parse_runtime_with_unicode("(?-u)(?u)\\w+", &wide()).unwrap();
    let m_u = Matcher::from_parsed(&p_u, CompileOptions::default()).unwrap();
    assert!(m_u.matches("é"));
    // `word: true` still refuses a custom-Unicode runtime tree.
    let p_custom_w = parse_runtime_with_unicode("caf", &wide()).unwrap();
    let custom_word_refused = match (|| {
        let _ = Matcher::from_parsed(
            &p_custom_w,
            CompileOptions {
                word: true,
                ..CompileOptions::default()
            },
        )?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { why, .. }) => {
            why == "whole-word compilation of custom Unicode tables requires Matcher.compile_with_unicode"
        }
    };
    assert!(custom_word_refused);
}

#[test]
fn compileoptions_default_compile_work_refusal_names_budget_runtime() {
    let pat = "a.{0,25}b.{0,25}c".to_string();
    let mut want =
        "the pattern asks for more compile work than the ConstBounded budget allows".to_string();
    want.push_str("; pass CompileOptions { budget: .Runtime } for PikeVM fallback");
    let def_ok = match (|| {
        let _ = Matcher::compile(&pat, CompileOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, why }) => from == 0 && to == 17 && why == want,
    };
    assert!(def_ok);
    let const_ok = match (|| {
        let _ = Matcher::compile(
            &pat,
            CompileOptions {
                budget: BudgetMode::ConstBounded,
                ..CompileOptions::default()
            },
        )?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, why }) => from == 0 && to == 17 && why == want,
    };
    assert!(const_ok);
    let parsed = parse_runtime(&pat).unwrap();
    let parsed_ok = match (|| {
        let _ = Matcher::from_parsed(&parsed, CompileOptions::default())?;
        Ok(false)
    })() {
        Ok(v) => v,
        Err(Refused { from, to, why }) => from == 0 && to == 17 && why == want,
    };
    assert!(parsed_ok);
    let m_rt = Matcher::compile(
        &pat,
        CompileOptions {
            budget: BudgetMode::Runtime,
            ..CompileOptions::default()
        },
    )
    .unwrap();
    assert!(m_rt.uses_pike());
    assert!(m_rt.matches("axbyc"));
}
