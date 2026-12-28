//! `pkg/regex/compile_options_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_aho::*;
#[allow(unused_imports)]
use crate::tests_aho_word_list::*;
#[allow(unused_imports)]
use crate::tests_fast_lit::*;
#[allow(unused_imports)]
use crate::tests_l2_regex_fast::*;
#[allow(unused_imports)]
use crate::tests_parse_bounds::*;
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
use crate::tests_regex_pcre::*;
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

pub(crate) fn co_is_refused_why(pat: &str, u: &Unicode, want: &str) -> bool {
match 'try_1: {
let _ = match parse_runtime_with_unicode(pat, u) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { why, .. }) => why == *want, }
}

pub(crate) fn co_parse_refused_why(pat: &str, u: &Unicode, want: &str) -> bool {
match 'try_2: {
let _ = match parse(pat, u) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { why, .. }) => why == *want, }
}

#[test]
fn compileoptions_defaults_unicode_mode_ascii_posix_classes_const_bounded_dfa_and_syntax_forms() {
rt::testing::check(|| {
let m_struct: Matcher = Matcher::compile("\\w+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_inferred: Matcher = Matcher::compile("\\w+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_struct.matches("café"));
assert!(m_inferred.matches("café"));
// Default ucp is false: [[:alpha:]] matches ASCII letters only.
let m_posix: Matcher = Matcher::compile("^[[:alpha:]]+$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_posix.matches("abc"));
assert!(!m_posix.matches("é"));
// Default budget is ConstBounded: exponential DFA blowup is refused.
let refused: bool = match 'try_3: {
let _ = match Matcher::compile("(a|b)*a(a|b){20}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, };
assert!(refused);
// CompileOptions is Copy and can be reused across calls without cloning.
let opts = CompileOptions { ucp: true, unicode: true, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default };
let m1: Matcher = Matcher::compile("^[[:alpha:]]+$", opts)?;
let m2: Matcher = Matcher::compile("[[:digit:]]+", opts)?;
assert!(m1.matches("é"));
assert!(m2.matches("123"));
Ok(())
});
}

#[test]
fn compileoptions_ucp_and_word_options_match_via_struct_and_trailing_labeled_args() {
rt::testing::check(|| {
let m_ucp: Matcher = Matcher::compile("^[[:alpha:]]+$", CompileOptions { ucp: true, unicode: true, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_ucp.matches("café"));
assert!(!m_ucp.matches("123"));
// Unicode whole-word boundaries treat é as a word scalar.
let m_word: Matcher = Matcher::compile("caf", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_word, "caf!"), Some(Span { lo: 0, hi: 3 })));
assert!(matches!(find(&m_word, "café"), None));
assert!(matches!(find(&m_word, "xcaf"), None));
// Inline (?-u) switches whole-word boundaries to ASCII.
let m_word_ascii: Matcher = Matcher::compile("(?-u)caf", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_word_ascii, "café"), Some(Span { lo: 0, hi: 3 })));
// Explicit struct matches trailing labeled args.
let m_word_struct: Matcher = Matcher::compile("caf", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_word_struct, "café"), None));
assert!(matches!(find(&m_word_struct, "caf "), Some(Span { lo: 0, hi: 3 })));
Ok(())
});
}

#[test]
fn compileoptions_unicode_false_byte_mode_and_runtime_budget() {
rt::testing::check(|| {
// Runtime budget allows a pattern whose DFA outgrows the const-bounded table by falling back to PikeVM.
let m_rt: Matcher = Matcher::compile("(a|b)*a(a|b){20}", CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_rt.uses_pike());
let word21: Str = Str::lit("abbbbbbbbbbbbbbbbbbbb");
assert!(is_match(&m_rt, &word21));
// Runtime budget also works with whole-word wrapping.
let m_rt_word: Matcher = Matcher::compile("(a|b)*a(a|b){20}", CompileOptions { word: true, budget: BudgetMode::Runtime, unicode: true, ucp: false, longest: false, dialect: Dialect::Default })?;
assert!(is_match(&m_rt_word, &rt::text(&[&" ", &word21, &" "])));
assert!(!is_match(&m_rt_word, &rt::text(&[&"x", &word21])));
// Byte mode (unicode: false) with runtime budget matches raw non-UTF-8 bytes and ASCII boundaries.
let m_bytes: Matcher = Matcher::compile("\\xff", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(is_match_bytes(&m_bytes, b"\xff"));
let m_bytes_word: Matcher = Matcher::compile("caf", CompileOptions { unicode: false, word: true, budget: BudgetMode::Runtime, ucp: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_bytes(&m_bytes_word, b"caf\xc3\xa9"), Some(Span { lo: 0, hi: 3 })));
assert!(matches!(find_bytes(&m_bytes_word, b"\xffcaf\xff"), Some(Span { lo: 1, hi: 4 })));
assert!(matches!(find_bytes(&m_bytes_word, b"cafx"), None));
Ok(())
});
}

#[test]
fn compileoptions_longest_enforces_posix_leftmost_longest_on_pikevm_paths() {
rt::testing::check(|| {
let parsed: Parsed = parse_runtime("^a|^ab|zz")?;
let m_first: Matcher = Matcher::from_parsed(&parsed, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_first.uses_pike());
assert!(matches!(find(&m_first, "ab"), Some(Span { lo: 0, hi: 1 })));
let m_long: Matcher = Matcher::from_parsed(&parsed, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(m_long.uses_pike());
assert!(matches!(find(&m_long, "ab"), Some(Span { lo: 0, hi: 2 })));
let m_compile_long: Matcher = Matcher::compile("^a|^ab|zz", CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(m_compile_long.uses_pike());
assert!(matches!(find(&m_compile_long, "ab"), Some(Span { lo: 0, hi: 2 })));
Ok(())
});
}

#[test]
fn matcher_compile_with_unicode_borrows_pinned_tables_for_plain_and_whole_word_matching() {
rt::testing::check(|| {
let u_ascii: Unicode = ascii();
let m_a: Matcher = Matcher::compile_with_unicode("caf", &u_ascii, CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_a_plain: Matcher = Matcher::compile_with_unicode("\\w+", &u_ascii, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_a.fast);
assert!(matches!(find(&m_a, "café"), Some(Span { lo: 0, hi: 3 })));
assert!(!m_a_plain.matches("café"));
// Custom pinned tables declaring é as a letter make é part of the whole-word set.
let u_wide: Unicode = wide();
let m_w: Matcher = Matcher::compile_with_unicode("caf", &u_wide, CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_w, "café"), None));
assert!(matches!(find(&m_w, "caf!"), Some(Span { lo: 0, hi: 3 })));
Ok(())
});
}

#[test]
fn matcher_from_parsed_supports_default_runtime_word_on_builtin_or_ascii_trees_and_refuses_custom_word_trees() {
rt::testing::check(|| {
let p_plain: Parsed = parse_unicode("caf")?;
let m_def: Matcher = Matcher::from_parsed(&p_plain, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_def, "café"), Some(Span { lo: 0, hi: 3 })));
// word: true on builtin Parsed without an existing word set in parsed.sets.
let m_word: Matcher = Matcher::from_parsed(&p_plain, CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_word, "café"), None));
assert!(matches!(find(&m_word, "caf!"), Some(Span { lo: 0, hi: 3 })));
// word: true on builtin Parsed that already contains \w in parsed.sets (no-clone reuse path).
let p_has_w: Parsed = parse_unicode("\\w+")?;
let m_has_w: Matcher = Matcher::from_parsed(&p_has_w, CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_has_w, "café!"), Some(Span { lo: 0, hi: 5 })));
// word: true on non-builtin Parsed in ASCII mode works via pat_ascii_word.
let p_ascii_mode: Parsed = parse("(?-u)caf", &ascii())?;
let m_ascii_mode: Matcher = Matcher::from_parsed(&p_ascii_mode, CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_ascii_mode, "café"), Some(Span { lo: 0, hi: 3 })));
// word: true on non-builtin Parsed in Unicode mode refuses cleanly (caller must pass tables).
let p_custom: Parsed = parse("caf", &wide())?;
let custom_refused: bool = match 'try_4: {
let _ = match Matcher::from_parsed(&p_custom, CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { why, .. }) => why == "whole-word compilation of custom Unicode tables requires Matcher.compile_with_unicode", };
assert!(custom_refused);
Ok(())
});
}

#[test]
fn parse_runtime_with_unicode_honors_caller_tables_runtime_budgets_inline_flags_and_word_refusal() {
rt::testing::check(|| {
// Caller tables stay non-builtin and drive `\w` from the caller's rows.
let p_ascii: Parsed = parse_runtime_with_unicode("\\w+", &ascii())?;
assert!(!p_ascii.builtin);
let m_ascii: Matcher = Matcher::from_parsed(&p_ascii, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_ascii.matches("abc"));
assert!(!m_ascii.matches("é"));
let p_wide: Parsed = parse_runtime_with_unicode("\\w+", &wide())?;
assert!(!p_wide.builtin);
let m_wide: Matcher = Matcher::from_parsed(&p_wide, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_wide.matches("abc"));
assert!(m_wide.matches("café"));
// Runtime budgets lift the const-bounded byte, capture, and atom ceilings.
let over_bytes: Str = rt::text::repeat("a", PAT_BYTES + 4);
assert!(over_bytes.len() as u64 > PAT_BYTES);
assert!(co_parse_refused_why(&over_bytes, &ascii(), &rt::text(&[&"a pattern may be at most ", &PAT_BYTES, &" bytes"])));
let p_over_bytes: Parsed = parse_runtime_with_unicode(&over_bytes, &ascii())?;
let m_over_bytes: Matcher = Matcher::from_parsed(&p_over_bytes, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_over_bytes.matches(&over_bytes));
let over_caps: Str = rt::text(&[&rt::text::repeat("()", PAT_CAPTURES + 4), &"ab"]);
assert!(co_parse_refused_why(&over_caps, &ascii(), &rt::text(&[&"a pattern may name at most ", &PAT_CAPTURES, &" capture groups"])));
let p_over_caps: Parsed = parse_runtime_with_unicode(&over_caps, &ascii())?;
assert_eq!(p_over_caps.captures, PAT_CAPTURES + 4);
let over_atoms: Str = pb_distinct_scalars(PAT_ATOMS + 16);
assert!(co_parse_refused_why(&over_atoms, &wide(), &rt::text(&[&"a pattern may name at most ", &PAT_ATOMS, &" distinct atoms"])));
let p_over_atoms: Parsed = parse_runtime_with_unicode(&over_atoms, &wide())?;
assert_eq!(p_over_atoms.sets.len() as u64, PAT_ATOMS + 16);
// Runtime caps refuse one past their limit, and backreferences stay refused.
assert!(co_is_refused_why(&rt::text::repeat("a", PAT_RUNTIME_BYTES + 1), &ascii(), &rt::text(&[&"a pattern may be at most ", &PAT_RUNTIME_BYTES, &" bytes"])));
assert!(co_is_refused_why(&rt::text::repeat("()", PAT_RUNTIME_CAPTURES + 1), &ascii(), &rt::text(&[&"a pattern may name at most ", &PAT_RUNTIME_CAPTURES, &" capture groups"])));
assert!(co_is_refused_why(&pb_distinct_scalars(PAT_RUNTIME_ATOMS + 1), &wide(), &rt::text(&[&"a pattern may name at most ", &PAT_RUNTIME_ATOMS, &" distinct atoms"])));
assert!(co_is_refused_why("([a-z])\\1", &ascii(), "an unknown escape"));
// Inline `(?x)` ignores whitespace and comments.
let p_x: Parsed = parse_runtime_with_unicode("(?x) a b # comment\n c", &ascii())?;
let m_x: Matcher = Matcher::from_parsed(&p_x, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_x.matches("abc"));
assert!(!m_x.matches("a b"));
// Inline `(?-u)` switches `\w` and word boundaries to ASCII; `(?u)` restores Unicode.
let p_nu: Parsed = parse_runtime_with_unicode("(?-u)\\w+", &wide())?;
let m_nu: Matcher = Matcher::from_parsed(&p_nu, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_nu.matches("abc"));
assert!(!m_nu.matches("é"));
let p_nu_caf: Parsed = parse_runtime_with_unicode("(?-u)caf", &wide())?;
let m_nu_caf: Matcher = Matcher::from_parsed(&p_nu_caf, CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_nu_caf, "café"), Some(Span { lo: 0, hi: 3 })));
let p_u: Parsed = parse_runtime_with_unicode("(?-u)(?u)\\w+", &wide())?;
let m_u: Matcher = Matcher::from_parsed(&p_u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_u.matches("é"));
// `word: true` still refuses a custom-Unicode runtime tree.
let p_custom_w: Parsed = parse_runtime_with_unicode("caf", &wide())?;
let custom_word_refused: bool = match 'try_5: {
let _ = match Matcher::from_parsed(&p_custom_w, CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { why, .. }) => why == "whole-word compilation of custom Unicode tables requires Matcher.compile_with_unicode", };
assert!(custom_word_refused);
Ok(())
});
}

#[test]
fn compileoptions_default_compile_work_refusal_names_budget_runtime() {
rt::testing::check(|| {
let pat: Str = Str::lit("a.{0,25}b.{0,25}c");
let mut want: Str = Str::lit("the pattern asks for more compile work than the ConstBounded budget allows");
want.push_str("; pass CompileOptions { budget: .Runtime } for PikeVM fallback");
let def_ok: bool = match 'try_6: {
let _ = match Matcher::compile(&pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { from, to, why }) => from == 0 && to == 17 && why == want, };
assert!(def_ok);
let const_ok: bool = match 'try_7: {
let _ = match Matcher::compile(&pat, CompileOptions { budget: BudgetMode::ConstBounded, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { from, to, why }) => from == 0 && to == 17 && why == want, };
assert!(const_ok);
let parsed: Parsed = parse_runtime(&pat)?;
let parsed_ok: bool = match 'try_8: {
let _ = match Matcher::from_parsed(&parsed, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { from, to, why }) => from == 0 && to == 17 && why == want, };
assert!(parsed_ok);
let m_rt: Matcher = Matcher::compile(&pat, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_rt.uses_pike());
assert!(m_rt.matches("axbyc"));
Ok(())
});
}
