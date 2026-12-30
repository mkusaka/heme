//! `pkg/regex/regex_offset_sink_tests.blood`.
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

pub(crate) fn os_span_eq(got: Option<Span>, lo: u64, hi: u64) -> bool {
matches!(got, Some(Span { lo: a, hi: b }) if a == lo && b == hi)
}

pub(crate) fn os_spans_eq(a: &Vec<Span>, b: &Vec<Span>) -> bool {
if a.len() != b.len() {
return false;
}
for i in 0..a.len() as u64 {
let x: Span = a[i as usize];
let y: Span = b[i as usize];
if x.lo != y.lo || x.hi != y.hi {
return false;
}
}
true
}

pub(crate) fn os_assert_is_match_parity(m: &Matcher, hay: &[u8]) {
let mut from: u64 = 0;
while from <= hay.len() as u64 + 2 {
let found: Option<Span> = m.find_bytes_at(hay, from);
assert!(m.is_match_bytes_at(hay, from) == matches!(found, Some(_)));
from = from + 1;
}
}

#[test]
fn find_bytes_at_and_is_match_bytes_at_preserve_start_end_anchors_across_offsets() {
rt::testing::check(|| {
let m_hat: Matcher = Matcher::compile("^foo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(os_span_eq(m_hat.find_bytes_at(b"foofoo", 0), 0, 3));
assert!(m_hat.is_match_bytes_at(b"foofoo", 0));
assert!(matches!(m_hat.find_bytes_at(b"foofoo", 1), None));
assert!(matches!(m_hat.find_bytes_at(b"foofoo", 3), None));
assert!(matches!(m_hat.find_bytes_at(b"foofoo", 6), None));
assert!(matches!(m_hat.find_bytes_at(b"foofoo", 7), None));
assert!(matches!(m_hat.find_bytes_at(b"xfoo", 1), None));
os_assert_is_match_parity(&m_hat, b"foofoo");
let m_bare_hat: Matcher = Matcher::compile("^", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(os_span_eq(m_bare_hat.find_bytes_at(b"", 0), 0, 0));
assert!(matches!(m_bare_hat.find_bytes_at(b"", 1), None));
assert!(os_span_eq(m_bare_hat.find_bytes_at(b"abc", 0), 0, 0));
assert!(matches!(m_bare_hat.find_bytes_at(b"abc", 1), None));
assert!(matches!(m_bare_hat.find_bytes_at(b"abc", 3), None));
assert!(matches!(m_bare_hat.find_bytes_at(b"abc", 4), None));
os_assert_is_match_parity(&m_bare_hat, b"abc");
let m_dollar: Matcher = Matcher::compile("foo$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(os_span_eq(m_dollar.find_bytes_at(b"foo foo", 0), 4, 7));
assert!(os_span_eq(m_dollar.find_bytes_at(b"foo foo", 1), 4, 7));
assert!(os_span_eq(m_dollar.find_bytes_at(b"foo foo", 4), 4, 7));
assert!(matches!(m_dollar.find_bytes_at(b"foo foo", 5), None));
assert!(matches!(m_dollar.find_bytes_at(b"foo foo", 7), None));
assert!(matches!(m_dollar.find_bytes_at(b"foo foo", 8), None));
os_assert_is_match_parity(&m_dollar, b"foo foo");
let m_bare_dollar: Matcher = Matcher::compile("$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(os_span_eq(m_bare_dollar.find_bytes_at(b"", 0), 0, 0));
assert!(matches!(m_bare_dollar.find_bytes_at(b"", 1), None));
assert!(os_span_eq(m_bare_dollar.find_bytes_at(b"abc", 0), 3, 3));
assert!(os_span_eq(m_bare_dollar.find_bytes_at(b"abc", 2), 3, 3));
assert!(os_span_eq(m_bare_dollar.find_bytes_at(b"abc", 3), 3, 3));
assert!(matches!(m_bare_dollar.find_bytes_at(b"abc", 4), None));
os_assert_is_match_parity(&m_bare_dollar, b"abc");
let m_mix: Matcher = Matcher::compile("^foo|bar", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(os_span_eq(m_mix.find_bytes_at(b"foo foo bar", 0), 0, 3));
assert!(os_span_eq(m_mix.find_bytes_at(b"foo foo bar", 1), 8, 11));
assert!(os_span_eq(m_mix.find_bytes_at(b"foo foo bar", 4), 8, 11));
assert!(matches!(m_mix.find_bytes_at(b"foo foo bar", 9), None));
os_assert_is_match_parity(&m_mix, b"foo foo bar");
let m_ml: Matcher = Matcher::compile("(?m)^foo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(os_span_eq(m_ml.find_bytes_at(b"foo\nfoo", 0), 0, 3));
assert!(os_span_eq(m_ml.find_bytes_at(b"foo\nfoo", 1), 4, 7));
assert!(os_span_eq(m_ml.find_bytes_at(b"foo\nfoo", 4), 4, 7));
assert!(matches!(m_ml.find_bytes_at(b"foo\nfoo", 5), None));
os_assert_is_match_parity(&m_ml, b"foo\nfoo");
Ok(())
});
}

#[test]
fn find_bytes_at_preserves_word_boundary_context_before_nonzero_offsets() {
rt::testing::check(|| {
let m_wb_foo: Matcher = Matcher::compile("\\bfoo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(os_span_eq(m_wb_foo.find_bytes_at(b"xfoo foo", 0), 5, 8));
assert!(os_span_eq(m_wb_foo.find_bytes_at(b"xfoo foo", 1), 5, 8));
assert!(os_span_eq(m_wb_foo.find_bytes_at(b"xfoo foo", 5), 5, 8));
assert!(matches!(m_wb_foo.find_bytes_at(b"xfoo foo", 6), None));
assert!(matches!(m_wb_foo.find_bytes_at(b"xfoo", 1), None));
assert!(os_span_eq(m_wb_foo.find_bytes_at(b"foobar foo", 0), 0, 3));
assert!(os_span_eq(m_wb_foo.find_bytes_at(b"foobar foo", 3), 7, 10));
assert!(os_span_eq(m_wb_foo.find_bytes_at(b"foobar foo", 7), 7, 10));
os_assert_is_match_parity(&m_wb_foo, b"xfoo foo");
let m_wb_end: Matcher = Matcher::compile("foo\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(os_span_eq(m_wb_end.find_bytes_at(b"foobar foo", 0), 7, 10));
assert!(os_span_eq(m_wb_end.find_bytes_at(b"foobar foo", 3), 7, 10));
os_assert_is_match_parity(&m_wb_end, b"foobar foo");
let m_wb: Matcher = Matcher::compile("\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(os_span_eq(m_wb.find_bytes_at(b"foo", 0), 0, 0));
assert!(os_span_eq(m_wb.find_bytes_at(b"foo", 1), 3, 3));
assert!(os_span_eq(m_wb.find_bytes_at(b"foo", 3), 3, 3));
assert!(matches!(m_wb.find_bytes_at(b"foo", 4), None));
assert!(matches!(m_wb.find_bytes_at(b"foo ", 4), None));
assert!(matches!(m_wb.find_bytes_at(b"", 0), None));
os_assert_is_match_parity(&m_wb, b"foo");
let m_nwb_foo: Matcher = Matcher::compile("\\Bfoo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(os_span_eq(m_nwb_foo.find_bytes_at(b"afoo foo bfoo", 0), 1, 4));
assert!(os_span_eq(m_nwb_foo.find_bytes_at(b"afoo foo bfoo", 1), 1, 4));
assert!(os_span_eq(m_nwb_foo.find_bytes_at(b"afoo foo bfoo", 2), 10, 13));
assert!(os_span_eq(m_nwb_foo.find_bytes_at(b"afoo foo bfoo", 5), 10, 13));
assert!(os_span_eq(m_nwb_foo.find_bytes_at(b"afoo foo bfoo", 10), 10, 13));
assert!(matches!(m_nwb_foo.find_bytes_at(b"afoo foo bfoo", 11), None));
os_assert_is_match_parity(&m_nwb_foo, b"afoo foo bfoo");
let m_nwb: Matcher = Matcher::compile("\\B", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(os_span_eq(m_nwb.find_bytes_at(b"foo", 0), 1, 1));
assert!(os_span_eq(m_nwb.find_bytes_at(b"foo", 1), 1, 1));
assert!(os_span_eq(m_nwb.find_bytes_at(b"foo", 2), 2, 2));
assert!(matches!(m_nwb.find_bytes_at(b"foo", 3), None));
assert!(os_span_eq(m_nwb.find_bytes_at("café".as_bytes(), 1), 1, 1));
assert!(os_span_eq(m_nwb.find_bytes_at("café".as_bytes(), 3), 3, 3));
assert!(matches!(m_nwb.find_bytes_at("café".as_bytes(), 5), None));
os_assert_is_match_parity(&m_nwb, "café".as_bytes());
// Byte-mode (`(?-u)`) treats invalid UTF-8 bytes as non-word boundaries.
let m_raw: Matcher = Matcher::from_parsed(&parse_runtime("(?s-u)\\bfoo")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(os_span_eq(m_raw.find_bytes_at(b"\xfffoo xfoo foo", 0), 1, 4));
assert!(os_span_eq(m_raw.find_bytes_at(b"\xfffoo xfoo foo", 1), 1, 4));
assert!(os_span_eq(m_raw.find_bytes_at(b"\xfffoo xfoo foo", 4), 10, 13));
assert!(os_span_eq(m_raw.find_bytes_at(b"\xfffoo xfoo foo", 6), 10, 13));
assert!(matches!(m_raw.find_bytes_at(b"\xfffoo xfoo foo", 14), None));
os_assert_is_match_parity(&m_raw, b"\xfffoo xfoo foo");
Ok(())
});
}

#[test]
fn find_bytes_at_handles_empty_matches_multi_byte_utf_8_and_all_fast_path_dispatchers() {
rt::testing::check(|| {
let m_empty: Matcher = Matcher::compile("", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(os_span_eq(m_empty.find_bytes_at(b"ab", 0), 0, 0));
assert!(os_span_eq(m_empty.find_bytes_at(b"ab", 1), 1, 1));
assert!(os_span_eq(m_empty.find_bytes_at(b"ab", 2), 2, 2));
assert!(matches!(m_empty.find_bytes_at(b"ab", 3), None));
assert!(os_span_eq(m_empty.find_bytes_at("é漢😀".as_bytes(), 1), 2, 2));
assert!(os_span_eq(m_empty.find_bytes_at("é漢😀".as_bytes(), 3), 5, 5));
assert!(os_span_eq(m_empty.find_bytes_at("é漢😀".as_bytes(), 6), 9, 9));
assert!(os_span_eq(m_empty.find_bytes_at("é漢😀".as_bytes(), 9), 9, 9));
assert!(matches!(m_empty.find_bytes_at("é漢😀".as_bytes(), 10), None));
let m_astar: Matcher = Matcher::compile("a*", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(os_span_eq(m_astar.find_bytes_at(b"baa", 1), 1, 3));
assert!(os_span_eq(m_astar.find_bytes_at(b"baa", 3), 3, 3));
assert!(matches!(m_astar.find_bytes_at(b"baa", 4), None));
// Mid-scalar `from` snaps up to next scalar boundary while keeping prior Unicode word context.
let m_word: Matcher = Matcher::compile("\\b\\w+\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_word.find_bytes_at("ſervice".as_bytes(), 1), None));
assert!(!m_word.is_match_bytes_at("ſervice".as_bytes(), 1));
assert!(os_span_eq(m_word.find_bytes_at("ſervice ok".as_bytes(), 1), 9, 11));
assert!(os_span_eq(m_word.find_bytes_at("😀abc".as_bytes(), 2), 4, 7));
// Exact-lead, fold-lead, skip, Teddy, counted run, lazy Pike.
os_assert_is_match_parity(&Matcher::compile("needle", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, b"xxneedleyy");
os_assert_is_match_parity(&Matcher::compile("(?i)needle", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, b"xxNeEdLeyy");
os_assert_is_match_parity(&Matcher::compile("a[0-9]+b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, b"zz a12b qq a3b");
os_assert_is_match_parity(&Matcher::compile("alpha|beta|gamma", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, b"xx beta yy gamma");
os_assert_is_match_parity(&Matcher::compile("a{20}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, b"xxaaaaaaaaaaaaaaaaaaaayy");
os_assert_is_match_parity(&Matcher::compile("a+?", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, b"bbaabb");
Ok(())
});
}

pub(crate) fn os_warm_find_all_into(m: &Matcher, hay: &[u8], out: &mut Vec<Span>) -> u64 {
let _budget = AllocBudget::new(0);
out.clear();
m.find_all_bytes_into(hay, out);
out.len() as u64
}

pub(crate) fn os_warm_find_all_into_scratch(m: &Matcher, hay: &[u8], sc: &mut Scratch, out: &mut Vec<Span>) -> u64 {
let _budget = AllocBudget::new(0);
out.clear();
m.find_all_bytes_into_scratch(hay, sc, out);
out.len() as u64
}

pub(crate) fn os_warm_find_at_scratch(m: &Matcher, hay: &[u8], from: u64, sc: &mut Scratch) -> bool {
let _budget = AllocBudget::new(0);
matches!(m.find_bytes_at_scratch(hay, from, sc), Some(_))
}

#[test]
fn find_all_bytes_into_matches_find_all_bytes_appends_and_allocates_zero_on_warm_reuse() {
rt::testing::check(|| {
let pats: [Str; 8] = [Str::lit("foo"), Str::lit("(?i)foo"), Str::lit("[a-z]+[0-9]+"), Str::lit("\\bfoo\\b"), Str::lit("alpha|beta|gamma"), Str::lit("(?m)^foo"), Str::lit("a*?"), Str::new()];
let hays: [Str; 4] = [Str::new(), Str::lit("foo xfoo foo bar1 baz22"), Str::lit("foo\nbar\nfoo"), Str::lit("alpha é beta")];
let mut sink: Vec<Span> = Vec::new();
let mut sc: Scratch = Scratch::new();
for pi in 0..8u64 {
let m: Matcher = Matcher::compile(&pats[pi as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
for hi in 0..4u64 {
let want: Vec<Span> = find_all_bytes(&m, hays[hi as usize].as_bytes());
sink.clear();
m.find_all_bytes_into(hays[hi as usize].as_bytes(), &mut sink);
assert!(os_spans_eq(&sink, &want));
sink.clear();
m.find_all_bytes_into_scratch(hays[hi as usize].as_bytes(), &mut sc, &mut sink);
assert!(os_spans_eq(&sink, &want));
}
}
// Appends without clearing until caller calls `clear()`.
let m_lit: Matcher = Matcher::compile("ab", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut acc: Vec<Span> = Vec::new();
m_lit.find_all_bytes_into(b"abab", &mut acc);
m_lit.find_all_bytes_into(b"xab", &mut acc);
assert!(acc.len() == 3 && acc[2].lo == 1 && acc[2].hi == 3);
// Warm flat-DFA and exact-lead calls run with zero heap allocations.
let m_dfa: Matcher = Matcher::compile("[a-z]+[0-9]+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_wb: Matcher = Matcher::compile("\\bfoo\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut warm: Vec<Span> = Vec::new();
let line: Str = Str::lit("a1 b22 c333 d4444 e55555");
m_dfa.find_all_bytes_into(line.as_bytes(), &mut warm);
assert_eq!(warm.len() as u64, 5);
assert_eq!(os_warm_find_all_into(&m_dfa, b"x9 y88 z777", &mut warm), 3);
assert_eq!(os_warm_find_all_into(&m_dfa, b"no matches here", &mut warm), 0);
assert_eq!(os_warm_find_all_into(&m_wb, b"foo xfoo foo", &mut warm), 2);
assert_eq!(os_warm_find_all_into(&m_lit, b"ab ab ab", &mut warm), 3);
// Warm Pike-routed calls (multiline, lazy, Unicode `\B` on non-ASCII) run with zero heap allocs via Scratch.
let m_ml: Matcher = Matcher::compile("(?m)^foo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut sc_ml: Scratch = m_ml.scratch();
m_ml.find_all_bytes_into_scratch(b"foo\nfoo\nfoo", &mut sc_ml, &mut warm);
assert_eq!(os_warm_find_all_into_scratch(&m_ml, b"foo\nbar\nfoo", &mut sc_ml, &mut warm), 2);
assert!(os_warm_find_at_scratch(&m_ml, b"foo\nbar\nfoo", 1, &mut sc_ml));
assert!(!os_warm_find_at_scratch(&m_ml, b"foo\nbar\nfoo", 9, &mut sc_ml));
let m_lazy: Matcher = Matcher::compile("a+?", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut sc_lazy: Scratch = m_lazy.scratch();
m_lazy.find_all_bytes_into_scratch(b"aaaa", &mut sc_lazy, &mut warm);
assert_eq!(os_warm_find_all_into_scratch(&m_lazy, b"baab", &mut sc_lazy, &mut warm), 2);
let m_nwb: Matcher = Matcher::compile("\\B", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut sc_nwb: Scratch = m_nwb.scratch();
m_nwb.find_all_bytes_into_scratch("café".as_bytes(), &mut sc_nwb, &mut warm);
assert_eq!(os_warm_find_all_into_scratch(&m_nwb, "café".as_bytes(), &mut sc_nwb, &mut warm), 3);
Ok(())
});
}

#[test]
fn matcher_captures_bytes_span_scratch_preserves_full_haystack_anchors_and_reuses_scratch() {
rt::testing::check(|| {
let mut sc: Scratch = Scratch::new();
// \A and \z are evaluated against the full haystack, not the span edges.
let m_anc: Matcher = Matcher::compile(r"\A(a)|(a)\n|(b)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let hay: Str = Str::lit("x\naa\nb\n");
assert!(matches!(m_anc.captures_bytes_span_scratch(hay.as_bytes(), Span { lo: 2, hi: 3 }, &mut sc), None));
let Some(c1) = m_anc.captures_bytes_span_scratch(hay.as_bytes(), Span { lo: 3, hi: 5 }, &mut sc) else {
assert!(false);
return Ok(());
};
assert!(matches!(c1.get(1), None) && os_span_eq(c1.get(2), 3, 4) && matches!(c1.get(3), None));
let Some(c2) = m_anc.captures_bytes_span_scratch(hay.as_bytes(), Span { lo: 5, hi: 6 }, &mut sc) else {
assert!(false);
return Ok(());
};
assert!(matches!(c2.get(1), None) && matches!(c2.get(2), None) && os_span_eq(c2.get(3), 5, 6));
let Some(c0) = m_anc.captures_bytes_span_scratch(b"a\n", Span { lo: 0, hi: 1 }, &mut sc) else {
assert!(false);
return Ok(());
};
assert!(os_span_eq(c0.get(1), 0, 1));
let m_end: Matcher = Matcher::compile(r"(x\ny\n)\z|(x)|(y)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_end.captures_bytes_span_scratch(b"x\ny\nqq\n", Span { lo: 0, hi: 4 }, &mut sc), None));
let Some(ce) = m_end.captures_bytes_span_scratch(b"x\ny\n", Span { lo: 0, hi: 4 }, &mut sc) else {
assert!(false);
return Ok(());
};
assert!(os_span_eq(ce.get(1), 0, 4));
// Whole-input anchored matcher rejects non-zero span.lo; multiline (?m)^ accepts after LF.
let m_top: Matcher = Matcher::compile("^(foo)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut sc_top: Scratch = m_top.scratch();
assert!(matches!(m_top.captures_bytes_span_scratch(b"foo", Span { lo: 0, hi: 3 }, &mut sc_top), Some(_)));
assert!(matches!(m_top.captures_bytes_span_scratch(b"x\nfoo", Span { lo: 2, hi: 5 }, &mut sc_top), None));
let m_ml: Matcher = Matcher::compile("(?m)^(foo)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let Some(cm) = m_ml.captures_bytes_span_scratch(b"x\nfoo", Span { lo: 2, hi: 5 }, &mut sc) else {
assert!(false);
return Ok(());
};
assert!(os_span_eq(cm.get(1), 2, 5));
// Word boundary, split UTF-8 scalar, byte mode, and invalid/out-of-bounds spans.
let m_wb: Matcher = Matcher::compile(r"\b(foo)\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_wb.captures_bytes_span_scratch(b"xfoo", Span { lo: 1, hi: 4 }, &mut sc), None));
assert!(matches!(m_wb.captures_bytes_span_scratch(b"x foo!", Span { lo: 2, hi: 5 }, &mut sc), Some(_)));
let m_dot: Matcher = Matcher::compile("(.)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_dot.captures_bytes_span_scratch("café".as_bytes(), Span { lo: 3, hi: 4 }, &mut sc), None));
assert!(matches!(m_dot.captures_bytes_span_scratch("café".as_bytes(), Span { lo: 3, hi: 5 }, &mut sc), Some(_)));
assert!(matches!(m_dot.captures_bytes_span_scratch(b"abc", Span { lo: 2, hi: 1 }, &mut sc), None));
assert!(matches!(m_dot.captures_bytes_span_scratch(b"abc", Span { lo: 0, hi: 4 }, &mut sc), None));
let m_raw: Matcher = Matcher::compile("(.)", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let Some(cr) = m_raw.captures_bytes_span_scratch(b"\xc3\xa9", Span { lo: 1, hi: 2 }, &mut sc) else {
assert!(false);
return Ok(());
};
assert!(os_span_eq(cr.get(1), 1, 2));
Ok(())
});
}
