//! `pkg/regex/posix_dialect_tests.blood`.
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

pub(crate) fn posix_refused(pattern: &str, dialect: Dialect) -> bool {
match 'try_1: {
let _ = match Matcher::compile(pattern, CompileOptions { dialect, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false }) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }
}

#[test]
fn dialect_enum_derives_copy_eq_show_and_default_leaves_syntax_unchanged() {
rt::testing::check(|| {
let d_def: Dialect = Dialect::Default;
let d_bre: Dialect = Dialect::PosixBre;
let d_ere: Dialect = Dialect::PosixEre;
let d_copy: Dialect = d_bre;
assert!(d_bre == d_copy);
assert!(d_def != d_bre && d_def != d_ere && d_bre != d_ere);
assert!(!rt::text(&[&d_def]).is_empty() && !rt::text(&[&d_bre]).is_empty() && !rt::text(&[&d_ere]).is_empty());
let options: CompileOptions = CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default };
assert!(options.dialect == Dialect::Default);
let m_digit: Matcher = Matcher::compile("\\d+", CompileOptions { dialect: Dialect::Default, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(m_digit.matches("42") && !m_digit.matches("d"));
let m_nc: Matcher = Matcher::compile("(?:ab)", CompileOptions { dialect: Dialect::Default, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(m_nc.matches("ab") && m_nc.capture_names().is_empty());
let m_lazy: Matcher = Matcher::compile("a+?", CompileOptions { dialect: Dialect::Default, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(matches!(find(&m_lazy, "aaa"), Some(Span { lo: 0, hi: 1 })));
Ok(())
});
}

#[test]
fn posixbre_treats_ere_punctuation_as_literal_and_escapes_groups_and_bounds() {
rt::testing::check(|| {
let lit: Matcher = Matcher::compile("a+b?c|d(e){1,2}", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(lit.matches("a+b?c|d(e){1,2}"));
assert!(!lit.matches("aaabc"));
assert!(!lit.matches("a+b?c"));
assert!(!lit.matches("de"));
// Capturing groups \(...\) and nested \(\(...\)\).
let grp: Matcher = Matcher::compile("\\(ab\\)\\(cd\\)", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
let Some(caps) = grp.captures("xxabcdyy") else {
assert!(false);
return Ok(());
};
assert!(matches!(caps.text("xxabcdyy", 0), Some(text_2) if text_2 == "abcd"));
assert!(matches!(caps.text("xxabcdyy", 1), Some(text_3) if text_3 == "ab"));
assert!(matches!(caps.text("xxabcdyy", 2), Some(text_4) if text_4 == "cd"));
let nested: Matcher = Matcher::compile("\\(\\(a\\)\\)", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
let Some(ncaps) = nested.captures("a") else {
assert!(false);
return Ok(());
};
assert!(matches!(ncaps.get(1), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(ncaps.get(2), Some(Span { lo: 0, hi: 1 })));
// No inline group prefix: \(?:a\) matches literal "?:a" and captures it as group 1.
let qcolon: Matcher = Matcher::compile("\\(?:a\\)", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(qcolon.matches("?:a"));
assert!(!qcolon.matches("a"));
let Some(qcaps) = qcolon.captures("?:a") else {
assert!(false);
return Ok(());
};
assert!(matches!(qcaps.text("?:a", 1), Some(text_5) if text_5 == "?:a"));
// Bounds \{m\}, \{m,\}, \{m,n\} and \{0\}.
let b_exact: Matcher = Matcher::compile("a\\{2\\}", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(!b_exact.matches("a") && b_exact.matches("aa") && !b_exact.matches("aaa"));
let b_min: Matcher = Matcher::compile("a\\{2,\\}", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(!b_min.matches("a") && b_min.matches("aa") && b_min.matches("aaaa"));
let b_range: Matcher = Matcher::compile("a\\{1,3\\}", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(!b_range.matches("") && b_range.matches("a") && b_range.matches("aaa") && !b_range.matches("aaaa"));
let b_zero: Matcher = Matcher::compile("a\\{0\\}b", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(b_zero.matches("b") && !b_zero.matches("ab"));
let b_grp: Matcher = Matcher::compile("\\(ab\\)\\{2\\}", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(b_grp.matches("abab") && !b_grp.matches("ab"));
// Escaped BRE specials match literally; no GNU \+ \? \| extensions.
let esc: Matcher = Matcher::compile("\\.\\[\\\\\\*\\^\\$", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(esc.matches(".[\\*^$"));
assert!(!esc.matches("x[\\*^$"));
let no_gnu: Matcher = Matcher::compile("a\\+b\\?c\\|d", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(no_gnu.matches("a+b?c|d"));
assert!(!no_gnu.matches("aab"));
Ok(())
});
}

#[test]
fn posixbre_context_sensitive_anchors_and_star_plus_syntax_errors() {
rt::testing::check(|| {
let lead_star: Matcher = Matcher::compile("*a", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(lead_star.matches("*a") && !lead_star.matches("aa") && !lead_star.matches("a"));
let caret_star: Matcher = Matcher::compile("^*a", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(matches!(find(&caret_star, "*ab"), Some(Span { lo: 0, hi: 2 })));
assert!(matches!(find(&caret_star, "x*a"), None));
assert!(matches!(find(&caret_star, "a"), None));
let dbl_star: Matcher = Matcher::compile("**a", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(dbl_star.matches("a") && dbl_star.matches("*a") && dbl_star.matches("***a"));
let caret_dbl_star: Matcher = Matcher::compile("^**a", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(caret_dbl_star.matches("a") && caret_dbl_star.matches("**a"));
let grp_star: Matcher = Matcher::compile("\\(*a\\)", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(grp_star.matches("*a") && !grp_star.matches("aa"));
let rep_a: Matcher = Matcher::compile("a*", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(rep_a.matches("") && rep_a.matches("aaa"));
// ^ is anchor only at start or immediately after \(.
let anc: Matcher = Matcher::compile("^a$", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(is_match(&anc, "a") && !is_match(&anc, "ba") && !is_match(&anc, "ab"));
let mid_caret: Matcher = Matcher::compile("a^b", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(mid_caret.matches("a^b") && !mid_caret.matches("ab"));
let dbl_caret: Matcher = Matcher::compile("^^a", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(matches!(find(&dbl_caret, "^a"), Some(Span { lo: 0, hi: 2 })));
assert!(matches!(find(&dbl_caret, "x^a"), None));
// $ is anchor only at end or immediately before \).
let pat_mid_dol: Str = Str::lit("a$b");
assert_eq!(pat_mid_dol.len() as u64, 3);
let mid_dol: Matcher = Matcher::compile(&pat_mid_dol, CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(mid_dol.matches("a$b") && !mid_dol.matches("ab"));
let pat_dol_star: Str = Str::lit("$*");
assert_eq!(pat_dol_star.len() as u64, 2);
let dol_star: Matcher = Matcher::compile(&pat_dol_star, CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(dol_star.matches("") && dol_star.matches("$$$"));
let grp_anc: Matcher = Matcher::compile("\\(^a$\\)", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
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
Ok(())
});
}

#[test]
fn posixere_grammar_strict_anchors_escapes_longest_mode_and_errors() {
rt::testing::check(|| {
let m_ops: Matcher = Matcher::compile("(ab|cd)+e?f{2}g{1,2}h{2,}", CompileOptions { dialect: Dialect::PosixEre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(m_ops.matches("abcdffgghh"));
assert!(m_ops.matches("abefgghhh") == false);
assert!(m_ops.matches("abeffghhh"));
// ^ and $ are always anchors anywhere outside [...].
let mid_caret: Matcher = Matcher::compile("a^b", CompileOptions { dialect: Dialect::PosixEre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(!is_match(&mid_caret, "a^b") && !is_match(&mid_caret, "ab"));
let pat_mid_dol: Str = Str::lit("a$b");
let mid_dol: Matcher = Matcher::compile(&pat_mid_dol, CompileOptions { dialect: Dialect::PosixEre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(!is_match(&mid_dol, "a$b") && !is_match(&mid_dol, "ab"));
// Escaped ERE metacharacters match literally; \d is NOT a digit class.
let esc: Matcher = Matcher::compile("\\+\\?\\|\\(\\)\\{", CompileOptions { dialect: Dialect::PosixEre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(esc.matches("+?|(){"));
let m_d: Matcher = Matcher::compile("\\d", CompileOptions { dialect: Dialect::PosixEre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(!is_match(&m_d, "5") && m_d.matches("d"));
let m_w: Matcher = Matcher::compile("\\w\\s", CompileOptions { dialect: Dialect::PosixEre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(!is_match(&m_w, "a ") && m_w.matches("ws"));
// Unmatched ) and bare } outside a bound match literally per POSIX.1-2017 §9.4.3.
let unmatched_r: Matcher = Matcher::compile("a)", CompileOptions { dialect: Dialect::PosixEre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(unmatched_r.matches("a)"));
let bare_rb: Matcher = Matcher::compile("a}", CompileOptions { dialect: Dialect::PosixEre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(bare_rb.matches("a}"));
// Leftmost-longest with longest: true (including runtime PikeVM path).
let m_long: Matcher = Matcher::compile("a|ab", CompileOptions { dialect: Dialect::PosixEre, longest: true, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded })?;
assert!(matches!(find(&m_long, "ab"), Some(Span { lo: 0, hi: 2 })));
let m_pike_first: Matcher = Matcher::compile("^a|^ab|zz", CompileOptions { dialect: Dialect::PosixEre, budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false })?;
assert!(matches!(find(&m_pike_first, "ab"), Some(Span { lo: 0, hi: 1 })));
let m_pike_long: Matcher = Matcher::compile("^a|^ab|zz", CompileOptions { dialect: Dialect::PosixEre, budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false })?;
assert!(matches!(find(&m_pike_long, "ab"), Some(Span { lo: 0, hi: 2 })));
// Matcher.compile_with_unicode, ucp, and word options compose with dialect.
let m_u: Matcher = Matcher::compile_with_unicode("[[:alpha:]]+", &ascii(), CompileOptions { dialect: Dialect::PosixEre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(m_u.matches("abc") && !m_u.matches("é"));
let m_ucp: Matcher = Matcher::compile("^[[:alpha:]]+$", CompileOptions { dialect: Dialect::PosixEre, ucp: true, unicode: true, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(m_ucp.matches("café"));
let m_word: Matcher = Matcher::compile("cat|dog", CompileOptions { dialect: Dialect::PosixEre, word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(matches!(find(&m_word, "catalog"), None));
assert!(matches!(find(&m_word, "the cat!"), Some(Span { lo: 4, hi: 7 })));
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
Ok(())
});
}

#[test]
fn posix_bracket_expressions_in_both_bre_and_ere() {
rt::testing::check(|| {
let dialects: &[Dialect] = &[Dialect::PosixBre, Dialect::PosixEre];
for i in 0..dialects.len() as u64 {
let d: Dialect = dialects[i as usize];
// Backslash is literal inside [...].
let bs_d: Matcher = Matcher::compile("[\\d]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(bs_d.matches("\\") && bs_d.matches("d") && !bs_d.matches("5"));
// [\]] is class {\} followed by literal ].
let bs_rb: Matcher = Matcher::compile("[\\]]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(bs_rb.matches("\\]") && !bs_rb.matches("]"));
// Leading ] after [ or [^ is literal ].
let lead_rb: Matcher = Matcher::compile("[]a]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(lead_rb.matches("]") && lead_rb.matches("a") && !lead_rb.matches("b"));
let neg_rb: Matcher = Matcher::compile("[^]a]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(!neg_rb.matches("]") && !neg_rb.matches("a") && neg_rb.matches("b"));
// Leading or trailing - is literal.
let dash_l: Matcher = Matcher::compile("[-a]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(dash_l.matches("-") && dash_l.matches("a") && !dash_l.matches("b"));
let dash_r: Matcher = Matcher::compile("[a-]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(dash_r.matches("-") && dash_r.matches("a") && !dash_r.matches("b"));
let dash_range: Matcher = Matcher::compile("[--0]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(dash_range.matches("-") && dash_range.matches(".") && dash_range.matches("0"));
// No nested [...] or set operators (&&, ~~); [a--b] is inverted range a..-.
let no_nest: Matcher = Matcher::compile("[[a]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(no_nest.matches("[") && no_nest.matches("a") && !no_nest.matches("]"));
let no_and: Matcher = Matcher::compile("[a&&b]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(no_and.matches("a") && no_and.matches("&") && no_and.matches("b"));
assert!(posix_refused("[a--b]", d));
// Standard POSIX character classes.
let dig: Matcher = Matcher::compile("[[:digit:]]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(dig.matches("7") && !dig.matches("a"));
let alp: Matcher = Matcher::compile("[[:alpha:]]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(alp.matches("Z") && !alp.matches("7"));
let xdig: Matcher = Matcher::compile("[[:xdigit:]]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(xdig.matches("f") && xdig.matches("A") && !xdig.matches("g"));
let aln: Matcher = Matcher::compile("[[:alnum:]]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(aln.matches("a") && aln.matches("9") && !aln.matches("_"));
let sp: Matcher = Matcher::compile("[[:space:]]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(sp.matches(" ") && sp.matches("\t") && sp.matches("\n"));
let blk: Matcher = Matcher::compile("[[:blank:]]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(blk.matches(" ") && blk.matches("\t") && !blk.matches("\n"));
let low: Matcher = Matcher::compile("[[:lower:]]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(low.matches("z") && !low.matches("Z"));
let upp: Matcher = Matcher::compile("[[:upper:]]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(upp.matches("A") && !upp.matches("a"));
let pun: Matcher = Matcher::compile("[[:punct:]]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(pun.matches("!") && !pun.matches("a"));
let prt: Matcher = Matcher::compile("[[:print:]]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(prt.matches(" ") && !prt.matches("\t"));
let grp: Matcher = Matcher::compile("[[:graph:]]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(grp.matches("!") && !grp.matches(" "));
let ctl: Matcher = Matcher::compile("[[:cntrl:]]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(ctl.matches("\t") && !ctl.matches(" "));
// Trailing - after POSIX class is literal; class as range endpoint is refused.
let cls_dash: Matcher = Matcher::compile("[[:digit:]-]", CompileOptions { dialect: d, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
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
Ok(())
});
}

#[test]
fn posix_dialects_preserve_source_spans_byte_mode_and_extra_edge_cases() {
rt::testing::check(|| {
// Source-byte spans in Refused point into the caller's pattern.
let bad_ere: (u64, u64) = match 'try_7: {
let _ = match Matcher::compile("a*?", CompileOptions { dialect: Dialect::PosixEre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false }) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok((99, 99))
} { Ok(v) => v, Err(Refused { from, to, .. }) => (from, to), };
assert!(bad_ere.0 == 2 && bad_ere.1 == 3);
let bad_br: (u64, u64) = match 'try_8: {
let _ = match Matcher::compile("\\(a\\)\\1", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false }) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
Ok((99, 99))
} { Ok(v) => v, Err(Refused { from, to, .. }) => (from, to), };
assert!(bad_br.0 == 5 && bad_br.1 == 7);
let bad_col: (u64, u64) = match 'try_9: {
let _ = match Matcher::compile("[[.ch.]]", CompileOptions { dialect: Dialect::PosixEre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false }) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Ok((99, 99))
} { Ok(v) => v, Err(Refused { from, to, .. }) => (from, to), };
assert!(bad_col.0 == 1 && bad_col.1 == 7);
// Empty pattern, ^$, a$$ (literal $ then end anchor), and non-ASCII escape in BRE.
let emp: Matcher = Matcher::compile("", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(emp.matches(""));
let emp_anc: Matcher = Matcher::compile("^$", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(emp_anc.matches("") && !emp_anc.matches("a"));
let pat_dd: Str = Str::lit("a$$");
assert_eq!(pat_dd.len() as u64, 3);
let m_dd: Matcher = Matcher::compile(&pat_dd, CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(m_dd.matches("a$") && !m_dd.matches("a$x"));
let m_nd: Matcher = Matcher::compile("\\d\\n", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(m_nd.matches("dn") && !m_nd.matches("5\n"));
let m_utf: Matcher = Matcher::compile("\\é", CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(m_utf.matches("é"));
// Empty alternation in ERE matches empty string, matching default pkg/regex semantics.
let m_alt_emp: Matcher = Matcher::compile("a|", CompileOptions { dialect: Dialect::PosixEre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(m_alt_emp.matches("a") && m_alt_emp.matches(""));
// Byte mode (unicode: false, budget: .Runtime) matches raw non-UTF-8 bytes in [^a].
let m_neg_b: Matcher = Matcher::compile("[^a]", CompileOptions { dialect: Dialect::PosixEre, unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false })?;
assert!(is_match_bytes(&m_neg_b, b"\xff"));
assert!(!is_match_bytes(&m_neg_b, b"a"));
let m_asc_b: Matcher = Matcher::compile("[[:alpha:]]", CompileOptions { dialect: Dialect::PosixBre, unicode: false, ucp: true, budget: BudgetMode::Runtime, word: false, longest: false })?;
assert!(is_match_bytes(&m_asc_b, b"a"));
assert!(!is_match_bytes(&m_asc_b, b"\xc3\xa9"));
// Matcher.from_parsed ignores dialect (parse-time option).
let parsed_def: Parsed = parse_unicode("\\d+")?;
let m_fp: Matcher = Matcher::from_parsed(&parsed_def, CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?;
assert!(m_fp.matches("123") && !m_fp.matches("d"));
// Nesting past PAT_DEPTH (32) is refused in both dialects.
let deep_ere: Str = Str::lit("((((((((((((((((((((((((((((((((a))))))))))))))))))))))))))))))))");
assert!(posix_refused(&deep_ere, Dialect::PosixEre));
let mut deep_bre: Str = Str::new();
for _i in 0u64..32 {
deep_bre.push_str("\\(");
}
deep_bre.push_str("a");
for _i in 0u64..32 {
deep_bre.push_str("\\)");
}
assert!(posix_refused(&deep_bre, Dialect::PosixBre));
// Exceeding the const-bounded 64-capture cap in BRE spans both bytes of `\(`.
let mut many_bre: Str = Str::new();
for _i in 0u64..65 {
many_bre.push_str("\\(a\\)");
}
let bad_cap: (u64, u64) = match 'try_13: {
let _ = match Matcher::compile(&many_bre, CompileOptions { dialect: Dialect::PosixBre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false }) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok((0, 0))
} { Ok(v) => v, Err(Refused { from, to, .. }) => (from, to), };
assert!(bad_cap.0 == 320 && bad_cap.1 == 322);
Ok(())
});
}
