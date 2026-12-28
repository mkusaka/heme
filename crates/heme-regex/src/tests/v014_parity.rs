//! `pkg/regex/v014_parity_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_aho::*;
#[allow(unused_imports)]
use crate::tests_aho_word_list::*;
#[allow(unused_imports)]
use crate::tests_compile_options::*;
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
