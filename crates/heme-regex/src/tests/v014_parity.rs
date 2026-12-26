//! v0.1.4 regex parity pins:
//! - Perl/Rust leftmost-first zero-width repetition semantics (`(|a)*`, `(|ab)*`,
//!   `(a|)*`, `(|a)+`, `(|a){2,3}`, `(?:x|)*`) in BOTH the default PikeVM engine and the
//!   backtracking `-P` PCRE engine.
//! - The `-P` backref prefilter/anchor: mandatory-literal start windows and the sound `X+` run-end
//!   skip, so huge single-line word runs are skipped instead of rescanned from every byte.
use super::*;
use crate::*;

pub(crate) fn v14_span(s: Option<Span>, lo: usize, hi: usize) -> bool {
    match s {
        Some(sp) => sp.lo == lo && sp.hi == hi,
        None => false,
    }
}

pub(crate) fn v14_all(p: &Pike, hay: &str) -> Vec<Span> {
    let mut w = p.work();
    pike_find_all_first(&p.prog, &p.alphabet, &mut w, hay.as_bytes(), false)
}

pub(crate) fn v14_find_from(p: &Pike, hay: &str, from: usize) -> Option<Span> {
    let mut w = p.work();
    find_first_bytes(p, &mut w, hay.as_bytes(), from)
}

pub(crate) fn v14_spans_eq(got: &[Span], want_lo: &[usize], want_hi: &[usize]) -> bool {
    if got.len() != want_lo.len() {
        return false;
    }
    for i in 0..got.len() {
        let sp = got[i];
        if sp.lo != want_lo[i] || sp.hi != want_hi[i] {
            return false;
        }
    }
    true
}

#[test]
fn v014_pike_leftmost_first_empty_first_branch_wins_in_a_star() {
    let p = pike_unicode("(|a)*").unwrap();
    let two = v14_all(&p, "a");
    assert!(v14_spans_eq(&two, &[0, 1], &[0, 1]));
    let three = v14_all(&p, "ab");
    assert!(v14_spans_eq(&three, &[0, 1, 2], &[0, 1, 2]));
    assert!(v14_span(v14_find_from(&p, "ab", 0), 0, 0));
}

#[test]
fn v014_pike_leftmost_first_ab_is_empty_at_0_1_2() {
    let p = pike_unicode("(|ab)*").unwrap();
    let xs = v14_all(&p, "ab");
    assert!(v14_spans_eq(&xs, &[0, 1, 2], &[0, 1, 2]));
}

#[test]
fn v014_pike_leftmost_first_a_first_branch_consumes_then_empty_at_eof() {
    let p = pike_unicode("(a|)*").unwrap();
    let xs = v14_all(&p, "a");
    assert!(v14_spans_eq(&xs, &[0], &[1]));
    assert!(v14_span(v14_find_from(&p, "a", 1), 1, 1));
}

#[test]
fn v014_pike_leftmost_first_plus_and_bounded_nullable_repeats() {
    let plus = pike_unicode("(|a)+").unwrap();
    let xs = v14_all(&plus, "a");
    assert!(v14_spans_eq(&xs, &[0, 1], &[0, 1]));
    let bounded = pike_unicode("(|a){2,3}").unwrap();
    let ys = v14_all(&bounded, "a");
    assert!(v14_spans_eq(&ys, &[0, 1], &[0, 1]));
}

#[test]
fn v014_pike_leftmost_first_x_first_star_consumes_the_whole_run() {
    let p = pike_unicode("(?:x|)*").unwrap();
    let xs = v14_all(&p, "xx");
    assert!(v14_spans_eq(&xs, &[0], &[2]));
}

#[test]
fn v014_pcre_leftmost_first_empty_first_branch_wins_in_a_star() {
    let m = compile_pcre("(|a)*").unwrap();
    assert!(v14_span(m.find("ab".as_bytes()), 0, 0));
    let m2 = compile_pcre("(|ab)*").unwrap();
    assert!(v14_span(m2.find("ab".as_bytes()), 0, 0));
    assert_eq!(m2.count_all("ab".as_bytes(), false), 3);
}

#[test]
fn v014_pcre_leftmost_first_a_first_branch_consumes_then_empty() {
    let m = compile_pcre("(a|)*").unwrap();
    assert!(v14_span(m.find("ab".as_bytes()), 0, 1));
    assert_eq!(m.count_all("a".as_bytes(), false), 1);
}

#[test]
fn v014_pcre_leftmost_first_plus_and_bounded_nullable_repeats() {
    let plus = compile_pcre("(|a)+").unwrap();
    assert!(v14_span(plus.find("a".as_bytes()), 0, 0));
    assert_eq!(plus.count_all("a".as_bytes(), false), 2);
    let bounded = compile_pcre("(|a){2,3}").unwrap();
    assert!(v14_span(bounded.find("a".as_bytes()), 0, 0));
    assert_eq!(bounded.count_all("a".as_bytes(), false), 2);
    let x = compile_pcre("(?:x|)*").unwrap();
    assert!(v14_span(x.find("xx".as_bytes()), 0, 2));
    assert_eq!(x.count_all("xx".as_bytes(), false), 1);
}

#[test]
fn v014_pcre_empty_repeat_in_a_required_context_still_backtracks_into_a_non_empty_body() {
    let m = compile_pcre("(|a)*b").unwrap();
    assert!(v14_span(m.find("ab".as_bytes()), 0, 2));
    let g = compile_pcre("(a*)*b").unwrap();
    assert!(v14_span(g.find("aab".as_bytes()), 0, 3));
    assert!(!g.is_match("aaaa".as_bytes()));
}

#[test]
fn v014_pcre_backref_parity_suffix_starts_ascii_and_utf_8_identifiers() {
    let m = compile_pcre("(\\w+) == \\1").unwrap();
    // "ab == b" matches the leftmost valid start: the second `b`.
    assert!(v14_span(m.find("ab == b".as_bytes()), 1, 7));
    assert!(v14_span(m.find("café == café".as_bytes()), 0, 14));
    assert!(v14_span(m.find("αβ == αβ".as_bytes()), 0, 12));
    let ws = compile_pcre("(\\w+)\\s+\\1").unwrap();
    assert!(v14_span(ws.find("foo  foo bar".as_bytes()), 0, 8));
}

#[test]
fn v014_pcre_backref_parity_optional_whitespace_equals_and_lookarounds() {
    let m = compile_pcre("(\\w+)\\s*==\\s*\\1").unwrap();
    assert!(v14_span(m.find("ab == b".as_bytes()), 1, 7));
    assert!(v14_span(m.find("ab==b".as_bytes()), 1, 5));
    let la = compile_pcre("(\\w+)(?=\\s==)").unwrap();
    assert!(v14_span(la.find("xx == xx".as_bytes()), 0, 2));
    let lb = compile_pcre("(?<=ab)c").unwrap();
    assert!(v14_span(lb.find("abc".as_bytes()), 2, 3));
}

pub(crate) fn v014_hex_line(n: usize) -> String {
    let mut s = String::new();
    for _i in 0..n {
        s.push_str("0");
    }
    s.push_str(" x == x");
    s
}

#[test]
fn v014_pcre_anchor_skips_a_huge_word_run_that_is_not_before_the_literal() {
    let hay = v014_hex_line(10000);
    let m = compile_pcre("(\\w+) == \\1").unwrap();
    let m2 = compile_pcre("(\\w+)\\s*==\\s*\\1").unwrap();
    let t0 = now_ns();
    let a: Option<Span> = m.find(hay.as_bytes());
    let b: Option<Span> = m2.find(hay.as_bytes());
    let spent = now_ns() - t0;
    assert!(v14_span(a, 10001, 10007));
    assert!(v14_span(b, 10001, 10007));
    // Without the mandatory-literal start window this is quadratic (>1 s); 100 ms leaves slack
    // for poisoned/uncached runs while still catching any regression.
    assert!(spent < 100_000_000);
}

#[test]
fn v014_pcre_run_end_skip_optional_whitespace_before_a_non_literal_follow_atom() {
    // The byte right after the `X+` run may be a `Y*` gap byte, so the run-end check must
    // accept the gap class too, or the only valid start inside the run is skipped.
    let m = compile_pcre("(\\w+)\\s*[:=]\\s*\\1").unwrap();
    assert!(v14_span(m.find("ab : b".as_bytes()), 1, 6));
    let eq = compile_pcre("(\\w+)\\s*=+\\s*\\1").unwrap();
    assert!(v14_span(eq.find("ab == b".as_bytes()), 1, 7));
}

#[test]
fn v014_pcre_run_end_skip_case_insensitive_separator_literal() {
    let m = compile_pcre("(?i)(\\d+)\\s*x\\s*\\1").unwrap();
    assert!(v14_span(m.find("12 x 2".as_bytes()), 1, 6));
}

#[test]
fn v014_pcre_first_mask_non_ascii_follow_byte_never_overflows_the_mask_shift() {
    let m = compile_pcre("(\\w+)\\s*é\\s*\\1").unwrap();
    assert!(v14_span(m.find("ab é b".as_bytes()), 1, 7));
    let set = compile_pcre("(\\w+)\\s*[=é]\\s*\\1").unwrap();
    assert!(v14_span(set.find("ab é b".as_bytes()), 1, 7));
}
