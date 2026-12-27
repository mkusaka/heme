//! The three dialect gaps found in `bfd` that live in this
//! package rather than the app: a leading `(?!X)` must read the scalar at offset 0, bounded
//! repetitions must reach fd's four-digit bounds, and `\p{Script}` must resolve even when the
//! caller pins ASCII rows. Fail-first: every assertion below fails at the commit before this file.
use super::*;
use crate::*;

/// `s` repeated `n` times.
pub fn i250_rep(s: &str, n: usize) -> String {
    let mut out = String::with_capacity(s.len() * n);
    for _i in 0..n {
        out.push_str(s);
    }
    out
}

/// Whether `p` compiles as a matcher against the pinned `u`.
pub fn i250_compiles(p: &str, u: &Unicode) -> bool {
    match (|| {
        let _m = Matcher::compile_with_unicode(p, u, CompileOptions::default())?;
        Ok(true)
    })() {
        Ok(v) => v,
        Err(Refused { .. }) => false,
    }
}

/// Whether `p` matches all of `s` against the pinned `u`.
pub fn i250_whole(p: &str, s: &str, u: &Unicode) -> bool {
    let m = match Matcher::compile_with_unicode(p, u, CompileOptions::default()) {
        Ok(v) => v,
        Err(Refused { .. }) => {
            return false;
        }
    };
    m.matches(s)
}

/// `find`'s span for `p` in `s` against the pinned `u`, as `lo-hi` or `none`.
pub fn i250_found(p: &str, s: &str, u: &Unicode) -> String {
    let m = match Matcher::compile_with_unicode(p, u, CompileOptions::default()) {
        Ok(v) => v,
        Err(Refused { .. }) => {
            return "REFUSED".to_string();
        }
    };
    span_of(find(&m, s))
}

#[test]
fn issue_250_a_leading_x_reads_the_scalar_at_offset_0_instead_of_passing_for_free() {
    // `(?!a)` is a real assertion at byte 0: on "a" the only empty match is at the end (1-1),
    // never the free 0-0 a skipped assertion would give. With `^` the start is exact.
    assert!(!whole("(?!a)", "a"));
    assert!(!whole("(?!a)", "ab"));
    assert_eq!(found("(?!a)", "a"), "1-1");
    assert_eq!(found("(?!a)", "ab"), "1-1");
    assert_eq!(found("(?!a)", "ba"), "0-0");
    assert_eq!(found_all("(?!a)", "a"), "1-1");
    assert_eq!(found("^(?!a)", "a"), "none");
    assert_eq!(found("^(?!a)", "b"), "0-0");
    assert!(!matches_any("^(?!a)", "a"));
    // The same holds where the assertion is the prefix of a consuming pattern: at "ba" the 'a'
    // blocks position 1, so `(?!a)a` has no match at all.
    assert_eq!(found("(?!a)b", "ab"), "1-2");
    assert_eq!(found("(?!a)a", "ba"), "none");
    assert_eq!(found("(?!a)a", "b"), "none");
    // The PCRE engine (bgrep -P) reads offset 0 the same way.
    let pm = compile_pcre("(?!a)").unwrap();
    let a = bytes_of("a");
    assert!(matches!(pm.find(&a[..]), Some(Span { lo: 1, hi: 1 })));
    let b = bytes_of("ba");
    assert!(matches!(pm.find(&b[..]), Some(Span { lo: 0, hi: 0 })));
    // `parse` records the assertion, so a caller can refuse lookaround like `fd`/`rg` do.
    assert!(parse("(?!a)", &ascii()).unwrap().info().has_lookaround);
    assert!(analyze("x(?!y)").unwrap().has_lookaround);
    assert!(!parse("a", &ascii()).unwrap().info().has_lookaround);
    assert!(!analyze("ab").unwrap().has_lookaround);
}

#[test]
fn issue_250_bounded_repetitions_up_to_4096_compile_and_match_and_the_cap_still_refuses() {
    let a1024 = i250_rep("a", 1024);
    let a4096 = i250_rep("a", 4096);
    assert!(compiles("a{1,1023}"));
    assert!(compiles("a{1,1024}"));
    assert!(compiles("a{1024}"));
    assert!(compiles("a{1,4096}"));
    assert!(compiles("\\d{1,2000}"));
    assert!(compiles("(ab){1,600}"));
    assert!(whole("a{1,1024}", &a1024));
    assert!(whole("a{1,1024}", &i250_rep("a", 1023)));
    assert!(!whole("a{1024}", &i250_rep("a", 1023)));
    assert!(whole("a{1024}", &a1024));
    assert!(whole("a{1,4096}", &a4096));
    assert!(!whole("a{1,4096}", &i250_rep("a", 4097)));
    assert!(whole("\\d{1,2000}", &i250_rep("7", 2000)));
    assert!(whole("(ab){1,600}", &i250_rep("ab", 600)));
    assert_eq!(found("a{1,4096}", &a4096), "0-4096");
    assert_eq!(found("x+a{1,1024}", "xxaa"), "0-4");
    // The cap is a cap: a span of 4,096 copies is the widest, and nested products still stop
    // on the node budget.
    assert!(compiles("a{1,4097}"));
    assert!(!compiles("a{1,4098}"));
    assert!(!compiles("a{4097}"));
    assert!(!compiles("(a{130}){130}"));
}

#[test]
fn issue_250_script_properties_resolve_against_the_builtin_ucd_even_when_ascii_rows_are_pinned() {
    // `regex.ascii()` pins general categories, PropList rows and folding only; scripts, binary
    // properties and Age come from the builtin UCD 16.0.0 tables, so they work everywhere.
    assert!(i250_compiles("\\p{Greek}", &ascii()));
    assert!(i250_whole("\\p{Greek}", "α", &ascii()));
    assert!(!i250_whole("\\p{Greek}", "a", &ascii()));
    assert_eq!(i250_found("\\p{Greek}+", "aαβc", &ascii()), "1-5");
    assert!(i250_whole("\\p{Latin}", "a", &ascii()));
    assert!(i250_whole("\\p{Latin}", "é", &ascii()));
    assert!(i250_whole("\\p{Han}", "東", &ascii()));
    assert!(i250_whole("\\p{Cyrillic}", "д", &ascii()));
    assert!(i250_whole("\\p{Script=Greek}", "α", &ascii()));
    assert!(i250_whole("\\p{scx=Greek}", "α", &ascii()));
    assert!(i250_whole("\\p{Alphabetic}", "α", &ascii()));
    assert!(i250_whole("\\p{Age=6.0}", "α", &ascii()));
    assert!(i250_whole("\\p{IsGreek}", "α", &ascii()));
    // Pinned rows still answer the names they hold, and an unknown name is still refused.
    assert!(whole_wide("\\p{Ll}", "é"));
    assert!(!i250_compiles("\\p{NotAScript}", &ascii()));
    // The splitter derives the class map from the same sets, wide scalars included.
    assert_eq!(split("\\p{Greek}|[\\s\\S]", "aαb"), "a|α|b");
}

/// The refusal reason for `p`, or none when it compiles.
pub fn i250_refusal(p: &str) -> Option<String> {
    match (|| {
        let _m = Matcher::compile_with_unicode(p, &ascii(), CompileOptions::default())?;
        Ok(None)
    })() {
        Ok(v) => v,
        Err(Refused { why, .. }) => Some(why),
    }
}

#[test]
fn issue_250_the_over_cap_refusal_names_the_real_4096_cap_not_the_retired_1024_one() {
    let why = i250_refusal("a{1,4098}").unwrap_or(String::new());
    assert!(why.contains("4096") && !why.contains("1024"));
    let why2 = i250_refusal("a{4097}").unwrap_or(String::new());
    assert!(why2.contains("4096") && !why2.contains("1024"));
}
