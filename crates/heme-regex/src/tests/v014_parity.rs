//! `pkg/regex/v014_parity_tests.blood`.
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

pub(crate) fn v14_span(s: Option<Span>, lo: u64, hi: u64) -> bool {
match s {
Some(sp) => sp.lo == lo && sp.hi == hi,
None => false,
}
}

pub(crate) fn v14_all(p: &Pike, hay: &str) -> Vec<Span> {
let mut w: PikeWork = p.work();
pike_find_all_first(&p.prog, &p.alphabet, &mut w, hay.as_bytes(), false)
}

pub(crate) fn v14_find_from(p: &Pike, hay: &str, from: u64) -> Option<Span> {
let mut w: PikeWork = p.work();
find_first_bytes(p, &mut w, hay.as_bytes(), from)
}

pub(crate) fn v14_spans_eq(got: &Vec<Span>, want_lo: &[u64], want_hi: &[u64]) -> bool {
if got.len() != want_lo.len() {
return false;
}
for i in 0..got.len() as u64 {
let sp: Span = got[i as usize];
if sp.lo != want_lo[i as usize] || sp.hi != want_hi[i as usize] {
return false;
}
}
true
}

#[test]
fn v014_pike_leftmost_first_empty_first_branch_wins_in_a_star() {
rt::testing::check(|| {
let p: Pike = pike_unicode("(|a)*")?;
let two: Vec<Span> = v14_all(&p, "a");
assert!(v14_spans_eq(&two, &[0, 1], &[0, 1]));
let three: Vec<Span> = v14_all(&p, "ab");
assert!(v14_spans_eq(&three, &[0, 1, 2], &[0, 1, 2]));
assert!(v14_span(v14_find_from(&p, "ab", 0), 0, 0));
Ok(())
});
}

#[test]
fn v014_pike_leftmost_first_ab_is_empty_at_0_1_2() {
rt::testing::check(|| {
let p: Pike = pike_unicode("(|ab)*")?;
let xs: Vec<Span> = v14_all(&p, "ab");
assert!(v14_spans_eq(&xs, &[0, 1, 2], &[0, 1, 2]));
Ok(())
});
}

#[test]
fn v014_pike_leftmost_first_a_first_branch_consumes_then_empty_at_eof() {
rt::testing::check(|| {
let p: Pike = pike_unicode("(a|)*")?;
let xs: Vec<Span> = v14_all(&p, "a");
assert!(v14_spans_eq(&xs, &[0], &[1]));
assert!(v14_span(v14_find_from(&p, "a", 1), 1, 1));
Ok(())
});
}

#[test]
fn v014_pike_leftmost_first_plus_and_bounded_nullable_repeats() {
rt::testing::check(|| {
let plus: Pike = pike_unicode("(|a)+")?;
let xs: Vec<Span> = v14_all(&plus, "a");
assert!(v14_spans_eq(&xs, &[0, 1], &[0, 1]));
let bounded: Pike = pike_unicode("(|a){2,3}")?;
let ys: Vec<Span> = v14_all(&bounded, "a");
assert!(v14_spans_eq(&ys, &[0, 1], &[0, 1]));
Ok(())
});
}

#[test]
fn v014_pike_leftmost_first_x_first_star_consumes_the_whole_run() {
rt::testing::check(|| {
let p: Pike = pike_unicode("(?:x|)*")?;
let xs: Vec<Span> = v14_all(&p, "xx");
assert!(v14_spans_eq(&xs, &[0], &[2]));
Ok(())
});
}

#[test]
fn v014_pcre_leftmost_first_empty_first_branch_wins_in_a_star() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("(|a)*")?;
assert!(v14_span(m.find(b"ab"), 0, 0));
let m2: PcreMatcher = compile_pcre("(|ab)*")?;
assert!(v14_span(m2.find(b"ab"), 0, 0));
assert_eq!(m2.count_all(b"ab", false), 3);
Ok(())
});
}

#[test]
fn v014_pcre_leftmost_first_a_first_branch_consumes_then_empty() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("(a|)*")?;
assert!(v14_span(m.find(b"ab"), 0, 1));
assert_eq!(m.count_all(b"a", false), 1);
Ok(())
});
}

#[test]
fn v014_pcre_leftmost_first_plus_and_bounded_nullable_repeats() {
rt::testing::check(|| {
let plus: PcreMatcher = compile_pcre("(|a)+")?;
assert!(v14_span(plus.find(b"a"), 0, 0));
assert_eq!(plus.count_all(b"a", false), 2);
let bounded: PcreMatcher = compile_pcre("(|a){2,3}")?;
assert!(v14_span(bounded.find(b"a"), 0, 0));
assert_eq!(bounded.count_all(b"a", false), 2);
let x: PcreMatcher = compile_pcre("(?:x|)*")?;
assert!(v14_span(x.find(b"xx"), 0, 2));
assert_eq!(x.count_all(b"xx", false), 1);
Ok(())
});
}

#[test]
fn v014_pcre_empty_repeat_in_a_required_context_still_backtracks_into_a_non_empty_body() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("(|a)*b")?;
assert!(v14_span(m.find(b"ab"), 0, 2));
let g: PcreMatcher = compile_pcre("(a*)*b")?;
assert!(v14_span(g.find(b"aab"), 0, 3));
assert!(!g.is_match(b"aaaa"));
Ok(())
});
}

#[test]
fn v014_pcre_backref_parity_suffix_starts_ascii_and_utf_8_identifiers() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("(\\w+) == \\1")?;
// "ab == b" matches the leftmost valid start: the second `b`.
assert!(v14_span(m.find(b"ab == b"), 1, 7));
assert!(v14_span(m.find("caf\u{e9} == caf\u{e9}".as_bytes()), 0, 14));
assert!(v14_span(m.find("\u{3b1}\u{3b2} == \u{3b1}\u{3b2}".as_bytes()), 0, 12));
let ws: PcreMatcher = compile_pcre("(\\w+)\\s+\\1")?;
assert!(v14_span(ws.find(b"foo  foo bar"), 0, 8));
Ok(())
});
}

#[test]
fn v014_pcre_backref_parity_optional_whitespace_equals_and_lookarounds() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("(\\w+)\\s*==\\s*\\1")?;
assert!(v14_span(m.find(b"ab == b"), 1, 7));
assert!(v14_span(m.find(b"ab==b"), 1, 5));
let la: PcreMatcher = compile_pcre("(\\w+)(?=\\s==)")?;
assert!(v14_span(la.find(b"xx == xx"), 0, 2));
let lb: PcreMatcher = compile_pcre("(?<=ab)c")?;
assert!(v14_span(lb.find(b"abc"), 2, 3));
Ok(())
});
}

pub(crate) fn v014_hex_line(n: u64) -> Str {
let mut s: Str = Str::new();
for _i in 0..n {
s.push_str("0");
}
s.push_str(" x == x");
s
}

#[test]
fn v014_pcre_anchor_skips_a_huge_word_run_that_is_not_before_the_literal() {
rt::testing::check(|| {
let hay: Str = v014_hex_line(10000);
let m: PcreMatcher = compile_pcre("(\\w+) == \\1")?;
let m2: PcreMatcher = compile_pcre("(\\w+)\\s*==\\s*\\1")?;
let t0: u64 = now_ns();
let a: Option<Span> = m.find(hay.as_bytes());
let b: Option<Span> = m2.find(hay.as_bytes());
let spent: u64 = now_ns() - t0;
assert!(v14_span(a, 10001, 10007));
assert!(v14_span(b, 10001, 10007));
// Without the mandatory-literal start window this is quadratic (>1 s); 100 ms leaves slack
// for poisoned/uncached runs while still catching any regression.
assert!(spent < 100_000_000);
Ok(())
});
}

#[test]
fn v014_pcre_run_end_skip_optional_whitespace_before_a_non_literal_follow_atom() {
rt::testing::check(|| {
// The byte right after the `X+` run may be a `Y*` gap byte, so the run-end check must
// accept the gap class too, or the only valid start inside the run is skipped.
let m: PcreMatcher = compile_pcre("(\\w+)\\s*[:=]\\s*\\1")?;
assert!(v14_span(m.find(b"ab : b"), 1, 6));
let eq: PcreMatcher = compile_pcre("(\\w+)\\s*=+\\s*\\1")?;
assert!(v14_span(eq.find(b"ab == b"), 1, 7));
Ok(())
});
}

#[test]
fn v014_pcre_run_end_skip_case_insensitive_separator_literal() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("(?i)(\\d+)\\s*x\\s*\\1")?;
assert!(v14_span(m.find(b"12 x 2"), 1, 6));
Ok(())
});
}

#[test]
fn v014_pcre_first_mask_non_ascii_follow_byte_never_overflows_the_mask_shift() {
rt::testing::check(|| {
let m: PcreMatcher = compile_pcre("(\\w+)\\s*é\\s*\\1")?;
assert!(v14_span(m.find("ab é b".as_bytes()), 1, 7));
let set: PcreMatcher = compile_pcre("(\\w+)\\s*[=é]\\s*\\1")?;
assert!(v14_span(set.find("ab é b".as_bytes()), 1, 7));
Ok(())
});
}

pub(crate) fn assert_nullable_repeat_caps(pat: &str, hay: &str, g0: (u64, u64), g1: Option<(u64, u64)>, g2: Option<(u64, u64)>) -> Result<(), Refused> {
let m = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let Some(mc) = m.captures(hay) else { panic!("pattern assertion failed") };
assert!(mc.group(0) == Some(g0));
assert!(mc.group(1) == g1);
assert!(mc.group(2) == g2);
let pk = pike_unicode(pat)?;
let mut w = pk.work();
assert!(v14_span(find_first_bytes(&pk, &mut w, hay.as_bytes(), 0), g0.0, g0.1));
let Some(pc) = pike_captures_bytes(&pk.prog, &pk.alphabet, &mut w, hay.as_bytes(), 0) else { panic!("pattern assertion failed") };
assert!(pc.group(0) == Some(g0));
assert!(pc.group(1) == g1);
assert!(pc.group(2) == g2);
let sp = Span { lo: 0, hi: hay.len() as u64 };
if g0.0 == 0 {
let Some(bs) = pike_captures_bitstate_at(&pk.prog, &pk.alphabet, hay.as_bytes(), sp, BitBound::Hard) else { panic!("pattern assertion failed") };
assert!(bs.group(0) == Some(g0));
assert!(bs.group(1) == g1);
assert!(bs.group(2) == g2);
};
Ok(())
}

#[test]
fn nullable_alternative_inside_repeat_keeps_re2_rust_spans_and_captures_across_pike_engines() {
rt::testing::check(|| {
assert_nullable_repeat_caps("(?:b||a)*", "ba", (0, 2), None, None)?;
assert_nullable_repeat_caps("(b||a)*", "ba", (0, 2), Some((1, 2)), None)?;
assert_nullable_repeat_caps("(?:b||a)+", "ba", (0, 2), None, None)?;
assert_nullable_repeat_caps("(?:b||a){2,}", "ba", (0, 1), None, None)?;
assert_nullable_repeat_caps("(?:b||a){2,}", "bba", (0, 3), None, None)?;
assert_nullable_repeat_caps("(?:b*|a)*", "ba", (0, 2), None, None)?;
assert_nullable_repeat_caps("(?:b?|a)*", "ba", (0, 2), None, None)?;
assert_nullable_repeat_caps("(?:a*|b*)*", "ab", (0, 2), None, None)?;
assert_nullable_repeat_caps("(?:b|a??)*", "ba", (0, 2), None, None)?;
assert_nullable_repeat_caps("(?:b|a*?)*", "baa", (0, 2), None, None)?;
assert_nullable_repeat_caps("(?:(a)|())*", "aa", (0, 2), Some((1, 2)), None)?;
assert_nullable_repeat_caps("(?:(a)|(b*))*", "ba", (0, 2), Some((1, 2)), Some((0, 1)))?;
assert_nullable_repeat_caps("(?:(b*)|(a))*", "ba", (0, 2), Some((0, 1)), Some((1, 2)))?;
assert_nullable_repeat_caps("(?:b|()|c)*", "bc", (0, 2), None, None)?;
assert_nullable_repeat_caps("(?:b|(|a))*", "ba", (0, 2), Some((1, 2)), None)?;
assert_nullable_repeat_caps("((|a)*)*", "a", (0, 0), Some((0, 0)), Some((0, 0)))?;
assert_nullable_repeat_caps("()*", "", (0, 0), Some((0, 0)), None)?;
assert_nullable_repeat_caps("()*?", "", (0, 0), None, None)?;
assert_nullable_repeat_caps("(?:)*", "", (0, 0), None, None)?;
assert_nullable_repeat_caps("(|a)*?b", "ab", (0, 2), Some((0, 1)), None)?;
assert_nullable_repeat_caps("(a|)*?b", "b", (0, 1), None, None)?;
// Raw-byte PikeVM (`pike_add_thread_raw`) shares the same repeat semantics.
let raw_span = Matcher::from_parsed(&parse_runtime_bytes(r"(?-u)(?:b||a)*|\xff")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(raw_span.prog.raw_bytes);
assert!(v14_spans_eq(&pike_find_all_bytes(&raw_span, b"ba"), &[0], &[2]));
let raw_cap = Matcher::from_parsed(&parse_runtime_bytes(r"(?-u)(?:(a)|(b*))*|\xff")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(raw_cap.prog.raw_bytes);
let mut rw = pike_work_empty();
let Some(rc) = pike_captures_bytes(&raw_cap.prog, &raw_cap.alphabet, &mut rw, b"ba", 0) else { panic!("pattern assertion failed") };
assert!(rc.group(0) == Some((0, 2)));
assert!(rc.group(1) == Some((1, 2)));
assert!(rc.group(2) == Some((0, 1)));
// PCRE keeps PCRE2 backtracking semantics on the same patterns.
let pm = compile_pcre("(?:(a)|(b*))*")?;
let Some(pc) = pm.captures_at(b"ba", 0) else { panic!("pattern assertion failed") };
assert!(v14_span(pc[0], 0, 2));
assert!(v14_span(pc[1], 1, 2));
assert!(v14_span(pc[2], 2, 2));
let pm_span = compile_pcre("x(?:b||a)*")?;
assert!(v14_span(pm_span.find(b"xba"), 0, 2));
Ok(())
});
}

#[test]
fn pcre_only_semantics_routes_nullable_unbounded_repeats_to_pcre_without_changing_needs_pcre() {
rt::testing::check(|| {
let routed = ["x(?:b||a)*", "(?:b||a)+", "(?:(a)|(b*))*", "(?:a?)*", "(|a)*", "()*", "a?*", "(?x)(?:b||a) *", "(?x)(?:b||a) # comment\n +", "(?:b||a){2,}"];
for &pat in routed.iter() {
assert!(pcre_only_semantics(pat));
assert!(!needs_pcre(pat));
}
let fast = ["a*", "[a-z]+", "(ab)+", "(?:a|b)*", "(?:b||a)?", "(?:)*", "a+b*", "x(?:b||a*"];
for &pat in fast.iter() {
assert!(!pcre_only_semantics(pat));
}
Ok(())
});
}

#[test]
fn ordered_splitter_matches_pike_and_matcher_captures_on_nullable_unbounded_repeats() {
rt::testing::check(|| {
let cases = [(Str::lit("x(?:|a)*"), Str::lit("xa"), 1u64), (Str::lit("x(?:|a){0,}"), Str::lit("xa"), 1u64), (Str::lit("x(?:|a)+"), Str::lit("xa"), 1u64), (Str::lit("x(?:|a){2,}"), Str::lit("xa"), 1u64), (Str::lit("x(?:|a)*?"), Str::lit("xa"), 1u64), (Str::lit("x(?:|a)+?"), Str::lit("xa"), 1u64), (Str::lit("x(?:b||a)*"), Str::lit("xa"), 1u64), (Str::lit("x(?:b||a)*"), Str::lit("xba"), 3u64), (Str::lit("x(?:b||a)+"), Str::lit("xa"), 1u64), (Str::lit("x(?:b||a)+"), Str::lit("xba"), 3u64), (Str::lit("x(?:b||a){2,}"), Str::lit("xba"), 2u64), (Str::lit("x(?:b||a){2,}"), Str::lit("xbba"), 4u64), (Str::lit("x(?:a*|b*)*"), Str::lit("xab"), 3u64), (Str::lit("x(?:a*|b*)*"), Str::lit("xb"), 1u64), (Str::lit("x(?:b*|a)*"), Str::lit("xa"), 1u64), (Str::lit("x(?:b*|a)*"), Str::lit("xba"), 3u64), (Str::lit("x(?:b?|a)*"), Str::lit("xa"), 1u64), (Str::lit("x(?:b?|a)*"), Str::lit("xba"), 3u64), (Str::lit("x(?:(?:|a)*)*"), Str::lit("xa"), 1u64), (Str::lit("x(?:|a)*?b"), Str::lit("xab"), 3u64), (Str::lit("x(?:a|)*?b"), Str::lit("xb"), 2u64), (Str::lit("x(?:a|)*"), Str::lit("xa"), 2u64), (Str::lit("x(?:a|)+?"), Str::lit("xaa"), 2u64), (Str::lit("xx(?:a|){0,}?"), Str::lit("xxa"), 2u64), (Str::lit("x(?:a|){2,}?"), Str::lit("xaaa"), 3u64), (Str::lit("x(?:a??)*"), Str::lit("xa"), 1u64), (Str::lit("x(?:a*?)*"), Str::lit("xaa"), 1u64), (Str::lit("x(?:b|a??)*"), Str::lit("xba"), 3u64), (Str::lit("x(?:b|a*?)*"), Str::lit("xbaa"), 3u64), (Str::lit("x(?:b|a*?)+"), Str::lit("xbaa"), 3u64), (Str::lit("x(?:b|a*?){2,}"), Str::lit("xbaa"), 2u64), (Str::lit("x(?:ba+?|a*?)*"), Str::lit("xbaa"), 4u64), (Str::lit("x(?:ba{2,}?|a*?)*"), Str::lit("xbaaa"), 5u64), (Str::lit("x(?:ba*?|a*?)*"), Str::lit("xba"), 3u64), (Str::lit("x(?:(?:ba*?|a*?)(?:|z))*"), Str::lit("xba"), 3u64), (Str::lit("x(?:(?:ba*?|a*?)(?!q))*"), Str::lit("xba"), 3u64), (Str::lit("x(?:(?:ba+?|a*?)(?:|z))*"), Str::lit("xbaa"), 4u64), (Str::lit("x(?:(?:ba+?|a*?)(?!q))*"), Str::lit("xbaa"), 4u64), (Str::lit("x(?:b(?:|a)*a*?|a*?)*"), Str::lit("xba"), 3u64), (Str::lit("x(?:a*?|a*?)"), Str::lit("xa"), 1u64), (Str::lit("x(?:)*"), Str::lit("xa"), 1u64), (Str::lit("x()*"), Str::lit("xa"), 1u64), (Str::lit("x(?:$|a)*"), Str::lit("xa"), 2u64), (Str::lit("x(?:(?!b)|a)*"), Str::lit("xa"), 1u64), (Str::lit("x(?:ab)+"), Str::lit("xabab"), 5u64)];
for (pat, hay, want_end) in cases.iter() {
let total = rt::text(&[&pat, &"|[\\s\\S]"]);
let sc = scanner(&pattern_unicode(&total)?);
assert_eq!(end(&sc, hay.as_bytes(), 0), *want_end);
let pk = pike_unicode(&total)?;
let mut w = pk.work();
assert!(v14_span(find_first_bytes(&pk, &mut w, hay.as_bytes(), 0), 0, *want_end));
let m = Matcher::compile(&total, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let Some(cap) = m.captures(hay) else { panic!("pattern assertion failed") };
assert!(cap.group(0) == Some((0, *want_end)));
}
// `pat_node_cost` bounds lowered NFA nodes, including nullable stars and `max == 0` repeats.
let budgeted = ["x(?:|a)*", "x(?:|a)*?", "x(?:|a)+", "x(?:|a){2,}", "x(?:)*", "x(?:(?:|a)*)*", "x{0}+", "x(?:x{0}+|a)*", "x(?:ba*?|a*?)*", "x(?:ba+?|a*?)*", "x(?:ba{2,}?|a*?)*", "xa+?", "xa{2,}?"];
for &pat in budgeted.iter() {
let parsed = parse_unicode(pat)?;
let masks: Vec<u64> = vec![1; parsed.sets.len()];
let mut n = nfa();
let done = accept(&mut n);
let _ = pat_lower(&mut n, &parsed.parts, parsed.root, &masks, 2, 3, true, done);
assert!(!n.over);
assert_eq!(n.open_heads.len() as u64, 0);
assert!(n.nodes.len() as u64 - 1 <= pat_node_cost(&parsed.parts, parsed.root));
}
Ok(())
});
}

#[test]
fn lazy_single_symbol_stars_still_share_on_acyclic_and_take_terminated_tails() {
rt::testing::check(|| {
let arms = "[a-h]*a[a-h]*?|[a-h]*b[a-h]*?|[a-h]*c[a-h]*?|[a-h]*d[a-h]*?";
let tail = "[a-h]*e[a-h]*?|[a-h]*f[a-h]*?|[a-h]*g[a-h]*?|[a-h]*h[a-h]*?";
let sc_z = scanner(&pattern_unicode(&rt::text(&[&"x(?:", &arms, &"|", &tail, &")z|[\\s\\S]"]))?);
assert_eq!(end(&sc_z, b"xabcz", 0), 5);
assert_eq!(end(&sc_z, b"xabc", 0), 1);
// Inside an outer repeat, `Take` and closed `Fork`/`Ahead` exits still share lazy tails.
let sc_rep = scanner(&pattern_unicode(&rt::text(&[&"x(?:(?:", &arms, &"|", &tail, &")z)*|[\\s\\S]"]))?);
assert_eq!(end(&sc_rep, b"xazbhz", 0), 6);
assert_eq!(end(&sc_rep, b"xazb", 0), 3);
let sc_alt = scanner(&pattern_unicode(&rt::text(&[&"x(?:(?:", &arms, &"|", &tail, &")(?:y|z))*|[\\s\\S]"]))?);
assert_eq!(end(&sc_alt, b"xaybhz", 0), 6);
assert_eq!(end(&sc_alt, b"xayb", 0), 3);
let sc_la = scanner(&pattern_unicode(&rt::text(&[&"x(?:(?:", &arms, &"|", &tail, &")(?!q)z)*|[\\s\\S]"]))?);
assert_eq!(end(&sc_la, b"xazbhz", 0), 6);
// `(?U)` `$`-terminated twin has `to = Ahead(eof, Match)` with no open repeat.
let u_arms = "[a-h]*a[a-h]*|[a-h]*b[a-h]*|[a-h]*c[a-h]*|[a-h]*d[a-h]*";
let u_tail = "[a-h]*e[a-h]*|[a-h]*f[a-h]*|[a-h]*g[a-h]*|[a-h]*h[a-h]*";
let sc_eof = scanner(&pattern_unicode(&rt::text(&[&"(?U)x(?:", &u_arms, &"|", &u_tail, &")$|[\\s\\S]"]))?);
assert_eq!(end(&sc_eof, b"xabch", 0), 5);
assert_eq!(end(&sc_eof, b"xabcz", 0), 1);
// `Matcher` keeps its flat-DFA prelocator instead of falling back to `pike_only_matcher`.
let m_pat = "(?U)^(?:.*a.*|.*b.*|.*c.*|.*d.*|.*e.*|.*f.*|.*g.*|.*h.*)";
let m = Matcher::compile(m_pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(has_match_dfa(&m));
assert!(is_match(&m, "zzhzz"));
assert!(!is_match(&m, "zzzzz"));
Ok(())
});
}

#[test]
fn eps_closed_bounds_star_shared_cache_first_probe_and_fifo_open_heads_balance() {
rt::testing::check(|| {
let mut n = nfa();
let done = accept(&mut n);
let r = open_repeat(&mut n, done);
// Unclosed lazy miss does not allocate star_slots and refuses to share through Fork/Ahead.
let via_fork = alt(&mut n, done, r.head);
let via_ahead = ahead(&mut n, 1, r.head);
assert!(!eps_closed(&mut n, via_fork));
assert!(!eps_closed(&mut n, via_ahead));
assert!(star_shared(&mut n, 1, via_fork, true) != star_shared(&mut n, 1, via_fork, true));
assert!(star_shared(&mut n, 1, via_ahead, true) != star_shared(&mut n, 1, via_ahead, true));
assert_eq!(n.star_slots.len() as u64, 0);
// Exactly 64 distinct closed epsilon nodes share, and a repeat hit skips eps_closed.
let mut c64 = done;
for _ in 0u64..64 {
c64 = alt(&mut n, c64, c64);
}
let v0 = n.eps_visits;
let s1 = star_shared(&mut n, 1, c64, true);
assert_eq!(n.eps_visits - v0, 64);
let s2 = star_shared(&mut n, 1, c64, true);
assert_eq!(s2, s1);
assert_eq!(n.eps_visits - v0, 64);
// 65 distinct epsilon nodes fail closed (both closed tail and open repeat head at node 65).
let c65 = alt(&mut n, c64, c64);
assert!(!eps_closed(&mut n, c65));
assert!(star_shared(&mut n, 1, c65, true) != star_shared(&mut n, 1, c65, true));
let mut o65 = r.head;
for _ in 0u64..64 {
o65 = ahead(&mut n, 1, o65);
}
assert!(!eps_closed(&mut n, o65));
// Cumulative visit budget fails closed on new epsilon walks while keeping hits and Match O(1).
n.eps_visits = COMPILE_WORK_BUDGET - 1;
assert!(!eps_closed(&mut n, c64));
assert_eq!(n.eps_visits, COMPILE_WORK_BUDGET);
assert!(star_shared(&mut n, 2, c64, true) != star_shared(&mut n, 2, c64, true));
assert_eq!(star_shared(&mut n, 1, c64, true), s1);
assert!(eps_closed(&mut n, done));
assert_eq!(n.eps_visits, COMPILE_WORK_BUDGET);
// FIFO close exercises swap-remove in drop_open_repeat and still drops heads when n.over is set.
let mut nf = nfa();
let df = accept(&mut nf);
let r0 = open_repeat(&mut nf, df);
let r1 = open_repeat(&mut nf, df);
let r2 = open_repeat(&mut nf, df);
let b0 = take(&mut nf, 1, df);
let _ = close_repeat(&mut nf, r0, b0);
assert!(eps_closed(&mut nf, r0.head));
assert!(!eps_closed(&mut nf, r1.head));
assert!(!eps_closed(&mut nf, r2.head));
let b1 = take(&mut nf, 1, df);
let _ = close_repeat_lazy(&mut nf, r1, b1);
assert!(!eps_closed(&mut nf, r2.head));
nf.over = true;
let _ = close_repeat(&mut nf, r2, df);
assert_eq!(nf.open_heads.len() as u64, 0);
// pat_lower_wb opens two lane repeats and closes them in FIFO order.
for &pat in ["\\b(?:a|b)*\\b", "\\b(?:a|b)*?\\b"].iter() {
let parsed = parse_unicode(pat)?;
let masks: Vec<u64> = vec![1; parsed.sets.len()];
let mut nw = nfa();
let dw = accept(&mut nw);
let _ = { let to = LanePair { nw: dw, w: dw }; pat_lower_wb(&mut nw, &parsed.parts, parsed.root, &masks, 1, false, 2, 3, true, to) };
assert!(!nw.over);
assert_eq!(nw.open_heads.len() as u64, 0);
}
Ok(())
});
}
