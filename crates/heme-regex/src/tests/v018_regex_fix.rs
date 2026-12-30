//! `pkg/regex/v018_regex_fix_tests.blood`.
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
use crate::tests_word_boundary::*;

/// Whether the regular dialect refuses `p`.
pub(crate) fn fix_refused(p: &str) -> bool {
match 'try_1: {
let _m: Matcher = match Matcher::compile(p, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }
}

/// Whether the PCRE dialect refuses `p`.
pub(crate) fn fix_pcre_refused(p: &str) -> bool {
match 'try_2: {
let _m: PcreMatcher = match compile_pcre(p) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }
}

/// Whether `pattern_unicode` refuses `p`.
pub(crate) fn fix_pattern_refused(p: &str) -> bool {
match 'try_3: {
let _c: Compiled = match pattern_unicode(p) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }
}

/// Whether the runtime matcher refuses `p` while parsing or compiling.
pub(crate) fn fix_runtime_refused(p: &str) -> bool {
match 'try_4: {
let _m: Matcher = match Matcher::from_parsed(&(match parse_runtime(p) { Ok(v) => v, Err(e) => break 'try_4 Err(e) }), CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }
}

#[test]
fn pcre_plain_dollar_and_z_match_before_one_final_newline_crlf_pairs_included() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("foo$")?;
assert!(m.is_match(b"foo"));
assert!(m.is_match(b"foo\n"));
assert!(!m.is_match(b"foo\n\n"));
assert!(matches!(m.find(b"xfoo\n"), Some(Span { lo: 1, hi: 4 })));
let z: PcreMatcher = compile_pcre("foo\\Z")?;
assert!(z.is_match(b"foo\n"));
assert!(!z.is_match(b"foo\r\n"));
let z_crlf: PcreMatcher = compile_pcre_with("foo\\Z", PcreOptions { crlf: true, case_insensitive: false, multi_line: false, dot_all: false, need_captures: true, script_extensions: true })?;
assert!(z_crlf.is_match(b"foo\r\n"));
let d_crlf: PcreMatcher = compile_pcre_with("foo$", PcreOptions { crlf: true, case_insensitive: false, multi_line: false, dot_all: false, need_captures: true, script_extensions: true })?;
assert!(d_crlf.is_match(b"foo\r\n"));
// A PCRE `$` states PCRE2 semantics, so `-P` must use the PCRE engine; the fast path is unchanged.
assert!(pcre_only_semantics("foo$"));
assert!(!needs_pcre("foo$"));
Ok(())
});
}

#[test]
fn pcre_only_semantics_sends_r_recursion_to_the_pcre_compiler() {
rt::testing::check(|| {
assert!(pcre_only_semantics("^(?:a(?R)b|c)$"));
assert!(pcre_only_semantics("(?-R)"));
assert!(!needs_pcre("(?R)"));
assert!(fix_pcre_refused("(?R)"));
assert!(fix_pcre_refused("(?-R)"));
Ok(())
});
}

#[test]
fn dfa_budget_reads_one_state_s_forks_once_for_a_five_branch_pattern() {
rt::testing::check(|| {
let parsed: Parsed = parse_unicode("^(alpha.*|.*beta.*|.*-gamma(.*)|.*delta.*|epsilon-.*)")?;
let m: Matcher = Matcher::from_parsed(&parsed, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m.matches("alpha"));
assert!(m.matches("alpha xyz"));
assert!(m.matches("xxbeta yy"));
assert!(m.matches("-gamma(z)"));
assert!(m.matches("QQdelta!"));
assert!(m.matches("epsilon-7"));
assert!(!m.matches("zeta"));
Ok(())
});
}

#[test]
fn huge_quantifier_bounds_are_refused_instead_of_silently_clamped() {
rt::testing::check(|| {
assert!(fix_refused("a{10000000000,1000000000}"));
assert!(fix_refused("a{1000000000}"));
assert!(fix_pcre_refused("(?:){10000000009,1000000005}"));
assert!(fix_pcre_refused("a{10000000000,1000000000}"));
// Runtime budgets skip PAT_UNROLL, so the decimal bound itself must refuse.
assert!(fix_runtime_refused("a{10000000000,1000000000}"));
assert!(fix_runtime_refused("a{4294967296}"));
let mut p: Parser = pat_parser("4294967295", false);
assert_eq!(pat_decimal(&mut p)?, 4294967295);
Ok(())
});
}

#[test]
fn pattern_unicode_folds_the_surrogate_block_onto_u_e000() {
rt::testing::check(|| {
let any: Compiled = pattern_unicode("\\p{Any}")?;
assert_eq!(&*pieces(&any, "ab"), "a|b");
let assigned: Compiled = pattern_unicode("\\P{Cn}|\\p{Cn}")?;
assert_eq!(&*pieces(&assigned, "a"), "a");
let dot_all: Compiled = pattern_unicode("(?s).")?;
assert_eq!(&*pieces(&dot_all, "a\n"), "a|\n");
assert!(fix_pattern_refused("\\p{Cs}"));
assert!(fix_pattern_refused("\\P{Cs}"));
assert!(fix_pattern_refused("\\p{^Cs}"));
Ok(())
});
}

#[test]
fn pattern_partition_coalesces_surrogates_before_the_class_cap() {
rt::testing::check(|| {
let p63: Str = Str::lit("\\p{Any}0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz[01]");
let m63: Matcher = Matcher::compile(&p63, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m63.matches("x0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0"));
let p64: Str = Str::lit("\\p{Any}0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz!");
assert!(fix_refused(&p64));
let m64: Matcher = Matcher::from_parsed(&parse_runtime(&p64)?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m64.matches("x0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz!"));
Ok(())
});
}

#[test]
fn pcre_category_codes_fold_case_while_the_regular_dialect_refuses_cs() {
rt::testing::check(|| {
let upper: PcreMatcher = compile_pcre("\\p{lu}+")?;
assert!(upper.is_match(b"ABC"));
assert!(!upper.is_match(b"abc"));
let cased: PcreMatcher = compile_pcre("\\p{lc}+")?;
assert!(cased.is_match(b"AbC"));
let amp: PcreMatcher = compile_pcre("\\p{l&}+")?;
assert!(amp.is_match(b"aA"));
let cs: PcreMatcher = compile_pcre("\\p{cs}")?;
assert!(!cs.is_match(b"a"));
let not_cs: PcreMatcher = compile_pcre("\\P{Cs}")?;
assert!(not_cs.is_match(b"a"));
let underscored: PcreMatcher = compile_pcre("\\p{l_u}")?;
assert!(underscored.is_match(b"A"));
assert!(!underscored.is_match(b"a"));
let dashed: PcreMatcher = compile_pcre("\\p{l-u}")?;
assert!(dashed.is_match(b"A"));
assert!(!dashed.is_match(b"a"));
// PCRE2 takes no long name, no `gc=` prefix and no `Is` prefix for a category.
assert!(fix_pcre_refused("\\p{Uppercase_Letter}"));
assert!(fix_pcre_refused("\\p{gc=Lu}"));
assert!(fix_pcre_refused("\\p{Is_Lu}"));
assert!(fix_pcre_refused("\\p{IsGreek}"));
// Rust `regex-syntax` refuses the surrogate category in either polarity.
assert!(fix_refused("\\p{Cs}"));
assert!(fix_refused("\\P{Cs}"));
assert!(fix_refused("\\p{^Cs}"));
Ok(())
});
}

#[test]
fn class_dependent_ahead_gates_converge_onto_one_take_node() {
rt::testing::check(|| {
let both: Matcher = Matcher::compile("(?:\\b|\\B)x", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(both.matches("x"));
assert!(is_match(&both, " x"));
assert!(is_match(&both, "ax"));
assert!(matches!(find(&both, "a x"), Some(Span { lo: 2, hi: 3 })));
assert!(!is_match(&both, "a y"));
Ok(())
});
}

#[test]
fn needs_pcre_reads_a_bracket_inside_a_class_as_flat_pcre2_does() {
rt::testing::check(|| {
assert!(needs_pcre("([a[])\\1"));
assert!(!needs_pcre("[[a](?=b)]"));
assert!(!needs_pcre("[[a]{]"));
assert!(!needs_pcre("[[a-z]]"));
assert!(!needs_pcre("[a[]"));
Ok(())
});
}

#[test]
fn validate_template_reads_braced_keys_exactly_as_expansion_does() {
rt::testing::check(|| {
let names: &[Str] = &[Str::lit("y"), Str::lit("a-b")];
validate_template("${y} $1", names, 1)?;
assert!((match 'try_5: {
match validate_template("${a-b}", names, 1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }));
let why: Str = match 'try_6: {
match validate_template("${${1}", names, 1) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
Ok(Str::new())
} { Ok(v) => v, Err(Refused { why, .. }) => why.clone(), };
assert!(why.contains("unclosed"));
Ok(())
});
}

#[test]
fn pcre_literal_range_scan_sees_a_range_that_ends_at_a_dash() {
rt::testing::check(|| {
assert!(pcre_literal_nl_at("[\\x09--]") == Some(5));
assert!(pcre_literal_cr_at("[\\x09--]") == Some(5));
assert!(matches!(pcre_literal_nl_at("[[a-z]--[x]]"), None));
Ok(())
});
}

#[test]
fn smart_case_reads_the_resolved_general_category_not_its_spelling() {
rt::testing::check(|| {
assert!(analyze_runtime("\\p{Uppercase_Letter}")?.has_upper_literal);
assert!(analyze_runtime("\\p{lu}")?.has_upper_literal);
assert!(analyze_runtime("\\p{LU}")?.has_upper_literal);
assert!(analyze_runtime("\\p{gc=Lu}")?.has_upper_literal);
assert!(analyze_runtime("\\p{General_Category=Uppercase_Letter}")?.has_upper_literal);
assert!(analyze_runtime("\\p{Is_Lu}")?.has_upper_literal);
assert!(analyze_runtime("\\p{Titlecase_Letter}")?.has_upper_literal);
assert!(!analyze_runtime("(?i)\\p{Uppercase_Letter}")?.has_upper_literal);
assert!(!analyze_runtime("\\p{Lowercase_Letter}")?.has_upper_literal);
Ok(())
});
}

#[test]
fn class_ranges_spanning_lf_leave_literal_newline_at_unset_to_match_rg_16_0_0() {
rt::testing::check(|| {
assert!(matches!(analyze("[\\x00-\\x7f]")?.literal_newline_at, None));
assert!(matches!(analyze("[\\x00-\\x1fa]")?.literal_newline_at, None));
let lf_only = analyze("[\\x09-\\x0b]")?;
assert!(matches!(lf_only.literal_newline_at, None) && matches!(lf_only.literal_cr_at, None));
let both = analyze("[\\x09-\\x0e]")?;
assert!(matches!(both.literal_newline_at, None) && matches!(both.literal_cr_at, Some(5)));
let edge = analyze("[\\x0a-\\x0e]")?;
assert!(matches!(edge.literal_newline_at, Some(1)) && matches!(edge.literal_cr_at, Some(5)));
assert!(matches!(analyze("[^\\x09-\\x0b]")?.literal_newline_at, None));
assert!(matches!(analyze("[\\x09-\\x0e--[\\r]]")?.literal_cr_at, None));
Ok(())
});
}

#[test]
fn pinned_unicode_tables_resolve_folded_long_gc_and_cased_letter_general_categories() {
rt::testing::check(|| {
assert!(whole_wide("\\p{lu}", "A") && !whole_wide("\\p{lu}", "a"));
assert!(whole_wide("\\p{gc=Lu}", "A") && !whole_wide("\\p{gc=Lu}", "a"));
assert!(whole_wide("\\p{General_Category=Uppercase_Letter}", "A") && !whole_wide("\\p{General_Category=Uppercase_Letter}", "a"));
assert!(whole_wide("\\p{Uppercase_Letter}", "A") && !whole_wide("\\p{Uppercase_Letter}", "a"));
assert!(whole_wide("\\p{Is_Lu}", "A") && !whole_wide("\\p{Is_Lu}", "a"));
assert!(whole_wide("\\p{LC}", "A") && whole_wide("\\p{LC}", "é") && !whole_wide("\\p{LC}", "東") && !whole_wide("\\p{LC}", "1"));
assert!(whole_wide("\\p{L&}", "A") && whole_wide("\\p{L&}", "a") && !whole_wide("\\p{L&}", "東"));
assert!(Matcher::compile_with_unicode("\\p{lu}", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("Z"));
assert!(!Matcher::compile_with_unicode("\\p{lu}", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("z"));
let missing: bool = match 'try_7: {
let _ = match Matcher::compile_with_unicode("\\p{NotACategory}", &wide(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, };
assert!(missing);
let mut p_fold: Parser = pat_parser("\\p{lu}", false);
p_fold.pcre_mode = true;
assert!(!pat_general(&mut p_fold, "lu", &wide())?.ranges.is_empty());
assert!(!pat_general(&mut p_fold, "l&", &wide())?.ranges.is_empty());
assert_eq!(pat_general(&mut p_fold, "Uppercase_Letter", &wide())?.ranges.len() as u64, 0);
Ok(())
});
}

#[test]
fn pcre_case_insensitive_properties_widen_only_lu_ll_lt_to_lc() {
rt::testing::check(|| {
let iota = rt::text::from_scalar(0x03B9);
let micro = rt::text::from_scalar(0x00B5);
let ypog = rt::text::from_scalar(0x0345);
let acute = rt::text::from_scalar(0x0301);
let cased = [Str::lit("a"), Str::lit("A"), rt::text::from_scalar(0x0131), rt::text::from_scalar(0xFB00), iota.clone(), micro.clone(), rt::text::from_scalar(0x01C5)];
let uncased = [ypog.clone(), acute.clone(), rt::text::from_scalar(0x2160), rt::text::from_scalar(0x24B6), Str::lit("1")];
for &prop in ["Lu", "Ll", "Lt", "lu", "l_u", "L-t"].iter() {
let m_inline = compile_pcre(&rt::text(&[&"(?i)^\\p{", &prop, &"}$"]))?;
let m_cls = compile_pcre(&rt::text(&[&"(?i)^[\\p{", &prop, &"}]$"]))?;
let m_opt = compile_pcre_with(&rt::text(&[&"^\\p{", &prop, &"}$"]), PcreOptions { case_insensitive: true, multi_line: false, dot_all: false, crlf: false, need_captures: true, script_extensions: true })?;
let m_neg = compile_pcre(&rt::text(&[&"(?i)^\\P{", &prop, &"}$"]))?;
let m_inner_neg = compile_pcre(&rt::text(&[&"(?i)^\\p{^", &prop, &"}$"]))?;
for sample in cased.iter() {
assert!(m_inline.is_match(sample.as_bytes()));
assert!(m_cls.is_match(sample.as_bytes()));
assert!(m_opt.is_match(sample.as_bytes()));
assert!(!m_neg.is_match(sample.as_bytes()));
assert!(!m_inner_neg.is_match(sample.as_bytes()));
}
for sample in uncased.iter() {
assert!(!m_inline.is_match(sample.as_bytes()));
assert!(m_neg.is_match(sample.as_bytes()));
}
}
assert!(compile_pcre("(?i)^\\P{^Lu}$")?.is_match(b"a"));
assert!(!compile_pcre("(?i)^\\P{^Lu}$")?.is_match(ypog.as_bytes()));
assert!(pcre_only_semantics("(?i)\\p{Lu}"));
assert!(pcre_only_semantics("(?i)\\p{Mn}"));
let mn_ci = compile_pcre_with("^\\p{Mn}$", PcreOptions { case_insensitive: true, multi_line: false, dot_all: false, crlf: false, need_captures: true, script_extensions: true })?;
assert!(!mn_ci.is_match(iota.as_bytes()));
assert!(mn_ci.is_match(ypog.as_bytes()));
assert!(mn_ci.is_match(acute.as_bytes()));
assert!(compile_pcre("(?i)^\\P{Mn}$")?.is_match(iota.as_bytes()));
assert!(compile_pcre("(?i)^[^\\p{Mn}]$")?.is_match(iota.as_bytes()));
assert!(!compile_pcre("(?i)^[^\\p{Mn}]$")?.is_match(ypog.as_bytes()));
let greek_ci = compile_pcre("(?i)^\\p{Greek}$")?;
assert!(greek_ci.is_match(iota.as_bytes()));
assert!(!greek_ci.is_match(micro.as_bytes()));
assert!(!compile_pcre("(?i)^\\p{Uppercase}$")?.is_match(b"a"));
assert!(compile_pcre("(?i)^\\p{Uppercase}$")?.is_match(b"A"));
assert!(compile_pcre("(?i)^\\p{Lowercase}$")?.is_match(b"a"));
assert!(!compile_pcre("(?i)^\\p{Lowercase}$")?.is_match(b"A"));
assert!(!compile_pcre("(?i)^\\p{L}$")?.is_match(ypog.as_bytes()));
assert!(!compile_pcre("(?i)^\\p{LC}$")?.is_match(ypog.as_bytes()));
assert!(!compile_pcre("(?i)^\\p{L&}$")?.is_match(ypog.as_bytes()));
let restored = compile_pcre("(?i)(?-i)^\\p{Lu}$")?;
assert!(restored.is_match(b"A"));
assert!(!restored.is_match(b"a"));
assert!(!compile_pcre("^\\p{Lu}$")?.is_match(b"a"));
// Default dialect keeps Rust-style folding on Unicode properties.
let rust_mn = Matcher::compile("(?i)\\p{Mn}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(rust_mn.matches(&iota));
Ok(())
});
}

#[test]
fn pcre_accepts_escape_control_character_and_class_backspace_escapes() {
rt::testing::check(|| {
let esc_color = compile_pcre("\\e\\[31m")?;
assert!(esc_color.is_match(b"\x1b[31mred\x1b[0m"));
assert!(!esc_color.is_match(b"e[31m"));
assert!(compile_pcre("^[\\e]$")?.is_match(b"\x1b"));
assert!(!compile_pcre("(?i)^\\e$")?.is_match(b"E"));
assert!(compile_pcre("^[\\b]$")?.is_match(b"\x08"));
assert!(!compile_pcre("^[\\b]$")?.is_match(b"b"));
assert!(!compile_pcre("(?i)^[\\b]$")?.is_match(b"B"));
assert!(compile_pcre("^[\\a-\\b]$")?.is_match(b"\x08"));
assert!(compile_pcre("^[\\b-\\n]$")?.is_match(b"\x09"));
assert!(!compile_pcre("^\\b$")?.is_match(b"\x08"));
// Control-character decoding covers the full printable ASCII range (0x20..=0x7E).
for code in 0x20u64..0x7F {
let raw = code as u8;
let up = if raw >= b'a' && raw <= b'z' {
raw - 32
} else {
raw
};
let want: [u8; 1] = [up ^ 0x40];
let ch = rt::text::from_scalar(code as u32);
assert!(compile_pcre(&rt::text(&[&"^\\c", &ch, &"$"]))?.is_match(&want));
assert!(compile_pcre(&rt::text(&[&"^[\\c", &ch, &"]$"]))?.is_match(&want));
}
assert!(!compile_pcre("^[\\c]]$")?.is_match(b"]"));
assert!(compile_pcre("^\\c\\Q$")?.is_match(b"\x1cQ"));
assert!(compile_pcre("^\\c(a\\c)(b)\\1$")?.is_match(b"haibb"));
assert!(!compile_pcre("^\\c(a\\c)(b)\\1$")?.is_match(b"haibc"));
assert!(compile_pcre("^\\c[(a)]\\1$")?.is_match(b"\x1ba]a"));
assert!(compile_pcre("^[\\c\\](a)\\1$")?.is_match(b"\x1caa"));
assert!(compile_pcre("(?x)^\\c#(a)\\1$")?.is_match(b"caa"));
assert!(compile_pcre("^\\c\\Q(a)\\1$")?.is_match(b"\x1cQaa"));
assert!(compile_pcre("(?x)^\\c A$")?.is_match(b"`A"));
assert!(!compile_pcre("(?x)^\\c A$")?.is_match(b"\x01"));
assert!(compile_pcre("(?x)^\\c#$")?.is_match(b"c"));
assert!(compile_pcre("(?i)^\\c!$")?.is_match(b"A"));
assert!(compile_pcre("(?i)^[\\c!-\\c#]$")?.is_match(b"B"));
assert!(compile_pcre("(?i)^\\c3$")?.is_match(rt::text::from_scalar(0x017F).as_bytes()));
assert!(!compile_pcre("(?-u)(?i)^\\c3$")?.is_match(rt::text::from_scalar(0x017F).as_bytes()));
assert!(compile_pcre("(?-u)^[\\b\\e\\cA]$")?.is_match(b"\x08"));
assert!(compile_pcre("^\\cA+$")?.is_match(b"\x01\x01"));
assert!(compile_pcre("^\\Q\\e\\cA\\E$")?.is_match(b"\\e\\cA"));
assert!(!compile_pcre("^[\\Q\\b\\E]$")?.is_match(b"\x08"));
// Combined check: class backspace and literal folding stay intact without widening \p{Mn}.
let combined = compile_pcre("(?i)^[\\b\\p{Mn}x]$")?;
assert!(combined.is_match(b"\x08"));
assert!(combined.is_match(rt::text::from_scalar(0x0301).as_bytes()));
assert!(combined.is_match(b"X"));
assert!(!combined.is_match(b"b"));
assert!(!combined.is_match(rt::text::from_scalar(0x03B9).as_bytes()));
// Non-printable, non-ASCII, and missing \c operands are refused; default dialect refuses all 3.
assert!(fix_pcre_refused("\\c"));
for bad in 0u64..0x20 {
let ch = rt::text::from_scalar(bad as u32);
assert!(fix_pcre_refused(&rt::text(&[&"\\c", &ch])));
}
let del_ch = rt::text::from_scalar(0x7F);
assert!(fix_pcre_refused(&rt::text(&[&"\\c", &del_ch])));
assert!(fix_pcre_refused("\\cé"));
assert!(fix_refused("\\e"));
assert!(fix_refused("\\cA"));
assert!(fix_refused("[\\b]"));
// Routing and line-break scanners recognize \e, \cX (consuming the operand), and [\b].
assert!(needs_pcre("\\e"));
assert!(needs_pcre("\\cA"));
assert!(needs_pcre("[\\e]"));
assert!(needs_pcre("[\\cA]"));
assert!(needs_pcre("[\\b]"));
assert!(!needs_pcre("\\b"));
assert!(pcre_only_semantics("\\e"));
assert!(pcre_only_semantics("\\cA"));
assert!(pcre_only_semantics("[\\b]"));
assert!(pcre_literal_nl_at("\\cJ") == Some(0));
assert!(pcre_literal_nl_at("\\cj") == Some(0));
assert!(pcre_literal_cr_at("\\cM") == Some(0));
assert!(pcre_literal_cr_at("\\cm") == Some(0));
assert!(pcre_literal_nl_at("[\\b-\\cN]") == Some(3));
assert!(pcre_literal_cr_at("[\\b-\\cN]") == Some(3));
assert!(pcre_literal_nl_at("[\\c]]\\n") == Some(5));
assert!(pcre_literal_nl_at("[\\c\\]\\n") == Some(5));
assert!(pcre_literal_nl_at("\\c[\\n") == Some(3));
assert!(pcre_literal_nl_at("(?x)\\c#\\n") == Some(7));
assert!(pcre_literal_nl_at("(?x)\\c#\\cJ") == Some(7));
assert!(matches!(pcre_literal_nl_at("\\c\\n"), None));
assert!(pcre_literal_nl_at("\\c\\Q\\n\\E") == Some(4));
assert!(matches!(pcre_literal_nl_at("(?x)\\c \n"), None));
Ok(())
});
}
