//! `pkg/regex/regex_pike_tests.blood`.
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

pub(crate) fn pk_refused(pat: &str) -> bool {
match 'try_1: {
let _ = match Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }
}

pub(crate) fn pk_spans_fmt(xs: &Vec<Span>) -> Str {
let mut out: Str = Str::new();
for i in 0..xs.len() as u64 {
if i > 0 {
out.push_str(",");
}
let sp: Span = xs[i as usize];
out.push_str(&rt::text(&[&sp.lo, &"-", &sp.hi]));
}
out
}

pub(crate) fn pk_push_str(b: &mut Vec<u8>, s: &str) {
let at: u64 = b.len() as u64;
for _i in 0..s.len() as u64 {
b.push(0);
}
rt::bytes::buf_copy(b, at, s.as_bytes(), 0, s.len() as u64);
}

pub(crate) fn pk_span_eq(a: Option<Span>, b: Option<Span>) -> bool {
match a {
None => matches!(b, None),
Some(sa) => match b {
Some(sb) => sa.lo == sb.lo && sa.hi == sb.hi,
None => false,
},
}
}

pub(crate) fn pk_spans_eq(a: &Vec<Span>, b: &Vec<Span>) -> bool {
if a.len() != b.len() {
return false;
}
for i in 0..a.len() as u64 {
let sa: Span = a[i as usize];
let sb: Span = b[i as usize];
if sa.lo != sb.lo || sa.hi != sb.hi {
return false;
}
}
true
}

#[test]
fn pike_numbered_and_named_captures_on_flat_dfa_matcher() {
rt::testing::check(|| {
let m: Matcher = Matcher::compile("(?P<y>\\d{4})-(?<m>\\d{2})-(?<d>\\d{2})", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
// Simple capture patterns stay on the flat byte DFA for is_match/find!
assert!(m.has_flat_dfa());
let names = m.capture_names();
assert!(names.len() == 3 && names[0] == "y" && names[1] == "m" && names[2] == "d");
assert!(matches!(m.capture_index("y"), Some(1)));
assert!(matches!(m.capture_index("m"), Some(2)));
assert!(matches!(m.capture_index("d"), Some(3)));
assert!(matches!(m.capture_index("missing"), None));
assert!(matches!(m.capture_index(""), None));
let hay: Str = Str::lit("dates: 2026-12-07 and 1999-01-31!");
match m.captures(&hay) {
Some(c) => {
assert_eq!(c.len(), 4);
assert!(matches!(c.get(0), Some(Span { lo: 7, hi: 17 })));
assert!(matches!(c.group(0), Some((7, 17))));
assert!(matches!(c.name("y"), Some(Span { lo: 7, hi: 11 })));
assert!(matches!(c.named("m"), Some((12, 14))));
assert!(matches!(c.name("d"), Some(Span { lo: 15, hi: 17 })));
assert!(matches!(c.name("nope"), None));
assert!(matches!(c.get(4), None));
assert!(matches!(c.text(&hay, 0), Some(text_5) if text_5 == "2026-12-07"));
assert!(matches!(c.text(&hay, 1), Some(text_6) if text_6 == "2026"));
assert!(matches!(c.text(&hay, 2), Some(text_7) if text_7 == "12"));
assert!(matches!(c.text(&hay, 3), Some(text_8) if text_8 == "07"));
assert!(matches!(c.text(&hay, 4), None));
},
None => { assert!(false); },
}
// captures_at skips first match.
match m.captures_at(&hay, 17) {
Some(c2) => {
assert!(matches!(c2.text(&hay, 0), Some(text_9) if text_9 == "1999-01-31"));
assert!(matches!(c2.text(&hay, 1), Some(text_10) if text_10 == "1999"));
},
None => { assert!(false); },
}
assert!(matches!(m.captures_at(&hay, hay.len() as u64 + 1), None));
// captures_all collects every non-overlapping match in order.
let all: Vec<Captures> = m.captures_all(&hay);
assert_eq!(all.len() as u64, 2);
assert!(matches!(all[0].text(&hay, 0), Some(text_11) if text_11 == "2026-12-07"));
assert!(matches!(all[1].text(&hay, 0), Some(text_12) if text_12 == "1999-01-31"));
assert!(matches!(all[1].text(&hay, 3), Some(text_13) if text_13 == "31"));
Ok(())
});
}

#[test]
fn pike_optional_unmatched_nested_failed_branch_repeated_last_win_and_leftmost_first_captures() {
rt::testing::check(|| {
// Optional unmatched group yields None.
let m_opt: Matcher = Matcher::compile("(a)?(b)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
match m_opt.captures("b") {
Some(c) => {
assert_eq!(c.len(), 3);
assert!(matches!(c.get(0), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(c.get(1), None));
assert!(matches!(c.text("b", 1), None));
assert!(matches!(c.text("b", 2), Some(text_14) if text_14 == "b"));
},
None => { assert!(false); },
}
// Nested captures preserve open-paren order, including unnamed slots.
let m_nest: Matcher = Matcher::compile("(?<outer>(a)(?<inner>b))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let nn = m_nest.capture_names();
assert!(nn.len() == 3 && nn[0] == "outer" && nn[1] == "" && nn[2] == "inner");
match m_nest.captures("zzabqq") {
Some(c) => {
assert!(matches!(c.text("zzabqq", 1), Some(text_15) if text_15 == "ab"));
assert!(matches!(c.text("zzabqq", 2), Some(text_16) if text_16 == "a"));
assert!(matches!(c.text("zzabqq", 3), Some(text_17) if text_17 == "b"));
assert!(matches!(c.name("outer"), Some(Span { lo: 2, hi: 4 })));
assert!(matches!(c.name("inner"), Some(Span { lo: 3, hi: 4 })));
},
None => { assert!(false); },
}
// A partially matched optional branch must not leak inner capture slots when it fails.
let m_fail: Matcher = Matcher::compile("((a)c)?ab", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
match m_fail.captures("ab") {
Some(c) => {
assert!(matches!(c.get(0), Some(Span { lo: 0, hi: 2 })));
assert!(matches!(c.get(1), None));
assert!(matches!(c.get(2), None));
},
None => { assert!(false); },
}
// Repeated capture keeps the last iteration's span.
let m_rep: Matcher = Matcher::compile("(a|b)+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
match m_rep.captures("aabba") {
Some(c) => {
assert!(matches!(c.get(0), Some(Span { lo: 0, hi: 5 })));
assert!(matches!(c.get(1), Some(Span { lo: 4, hi: 5 })));
},
None => { assert!(false); },
}
// Capture inside alternation inside repeat retains most recent match (Perl/Rust regex).
let m_keep: Matcher = Matcher::compile("(?:(a)|b)+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
match m_keep.captures("ab") {
Some(c) => {
assert!(matches!(c.get(0), Some(Span { lo: 0, hi: 2 })));
assert!(matches!(c.get(1), Some(Span { lo: 0, hi: 1 })));
},
None => { assert!(false); },
}
// Classic leftmost-first priority: (a|ab)(c|bc) on "abc" -> ("a", "bc").
let m_pri: Matcher = Matcher::compile("(a|ab)(c|bc)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
match m_pri.captures("abc") {
Some(c) => {
assert!(matches!(c.text("abc", 1), Some(text_18) if text_18 == "a"));
assert!(matches!(c.text("abc", 2), Some(text_19) if text_19 == "bc"));
},
None => { assert!(false); },
}
// Standalone Pike leftmost-first alternation: a|ab -> 0..1, ab|a -> 0..2.
let p1: Pike = pike_unicode("a|ab")?;
let mut w1: PikeWork = p1.work();
assert!(matches!(find_first_bytes(&p1, &mut w1, b"ab", 0), Some(Span { lo: 0, hi: 1 })));
let p2: Pike = pike_unicode("ab|a")?;
let mut w2: PikeWork = p2.work();
assert!(matches!(find_first_bytes(&p2, &mut w2, b"ab", 0), Some(Span { lo: 0, hi: 2 })));
// Empty capture group on empty input.
match Matcher::compile("()", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.captures("") {
Some(c) => {
assert!(matches!(c.get(0), Some(Span { lo: 0, hi: 0 })));
assert!(matches!(c.get(1), Some(Span { lo: 0, hi: 0 })));
Ok(())
},
None => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn pike_lazy_quantifiers_u_swap_greed_whole_string_matches_and_utf_8_empty_advance() {
rt::testing::check(|| {
let m_star: Matcher = Matcher::compile("a*?", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!m_star.has_flat_dfa());
assert!(is_match(&m_star, "aaa"));
assert!(matches!(find(&m_star, "aaa"), Some(Span { lo: 0, hi: 0 })));
// Whole-string matches() must still accept "aaa" even though find() is lazy!
assert!(m_star.matches("") && m_star.matches("aaa") && !m_star.matches("aab"));
let m_q: Matcher = Matcher::compile("\".*?\"", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let qhay: Str = Str::lit("\"a\" \"b\" \"\"");
assert_eq!(&*pk_spans_fmt(&find_all(&m_q, &qhay)), "0-3,4-7,8-10");
assert!(matches!(find_at(&m_q, &qhay, 3), Some(Span { lo: 4, hi: 7 })));
// (?U) flips default greediness; ? flips it back to greedy!
let m_u: Matcher = Matcher::compile("(?U)a+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_ug: Matcher = Matcher::compile("(?U)a+?", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!m_u.has_flat_dfa() && m_ug.has_flat_dfa());
assert!(matches!(find(&m_u, "aaaa"), Some(Span { lo: 0, hi: 1 })));
assert_eq!(&*pk_spans_fmt(&find_all(&m_u, "aaa")), "0-1,1-2,2-3");
assert!(matches!(find(&m_ug, "aaaa"), Some(Span { lo: 0, hi: 4 })));
// Bounded lazy repeat {2,5}?.
let m_rng: Matcher = Matcher::compile("a{2,5}?", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_rng, "aaaaa"), Some(Span { lo: 0, hi: 2 })));
assert_eq!(&*pk_spans_fmt(&find_all(&m_rng, "aaaaa")), "0-2,2-4");
assert!(m_rng.matches("aa") && m_rng.matches("aaaaa") && !m_rng.matches("a") && !m_rng.matches("aaaaaa"));
let m_rng_b: Matcher = Matcher::compile("a{2,5}?b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_rng_b, "aaaab"), Some(Span { lo: 0, hi: 5 })));
assert!(matches!(find(&m_rng_b, "aaaaaab"), Some(Span { lo: 1, hi: 7 })));
// Lazy optional ??.
let m_opt: Matcher = Matcher::compile("a??b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_opt, "ab"), Some(Span { lo: 0, hi: 2 })));
assert!(matches!(find(&Matcher::compile("a??", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "a"), Some(Span { lo: 0, hi: 0 })));
// Lazy capture extraction.
let m_tag: Matcher = Matcher::compile("<(?<tag>[^>]+?)>(?<body>.*?)</[^>]+?>", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let html: Str = Str::lit("<b>hi</b><i>ok</i>");
let hits: Vec<Captures> = m_tag.captures_all(&html);
assert_eq!(hits.len() as u64, 2);
assert!(matches!(hits[0].name("tag"), Some(Span { lo: 1, hi: 2 })));
assert!(matches!(hits[0].text(&html, 2), Some(text_20) if text_20 == "hi"));
assert!(matches!(hits[1].text(&html, 1), Some(text_21) if text_21 == "i"));
assert!(matches!(hits[1].text(&html, 2), Some(text_22) if text_22 == "ok"));
// Empty-match advance steps full multi-byte UTF-8 scalars (never mid-scalar).
// "é" (2B) + "漢" (3B) + "😀" (4B) = 9 bytes -> boundaries 0, 2, 5, 9.
assert_eq!(&*pk_spans_fmt(&find_all(&m_star, "é漢😀")), "0-0,2-2,5-5,9-9");
let empty_caps: Vec<Captures> = m_star.captures_all("é漢😀");
assert_eq!(empty_caps.len() as u64, 4);
assert!(matches!(empty_caps[1].get(0), Some(Span { lo: 2, hi: 2 })));
assert!(matches!(empty_caps[2].get(0), Some(Span { lo: 5, hi: 5 })));
assert!(matches!(empty_caps[3].get(0), Some(Span { lo: 9, hi: 9 })));
Ok(())
});
}

#[test]
fn pike_m_multiline_anchors_mixed_foo_bar_and_a_z_inside_m() {
rt::testing::check(|| {
let ml: Matcher = Matcher::compile("(?m)^foo$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!ml.has_flat_dfa());
let txt: Str = Str::lit("foo\nbar\nfoobar\nfoo\nfoo");
assert!(is_match(&ml, &txt));
assert_eq!(&*pk_spans_fmt(&find_all(&ml, &txt)), "0-3,15-18,19-22");
assert!(matches!(find_at(&ml, &txt, 1), Some(Span { lo: 15, hi: 18 })));
assert!(ml.matches("foo") && !ml.matches("foo\nfoo"));
// Empty lines under (?m)^$.
let ml_empty: Matcher = Matcher::compile("(?m)^$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(&*pk_spans_fmt(&find_all(&ml_empty, "a\n\nb")), "2-2");
assert_eq!(&*pk_spans_fmt(&find_all(&ml_empty, "")), "0-0");
// \A and \z remain whole-text anchors even inside (?m).
let m_a: Matcher = Matcher::compile("(?m)\\Afoo$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(&*pk_spans_fmt(&find_all(&m_a, "foo\nfoo")), "0-3");
assert!(matches!(find(&m_a, "x\nfoo"), None));
let m_z: Matcher = Matcher::compile("(?m)^foo\\z", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(&*pk_spans_fmt(&find_all(&m_z, "foo\nfoo")), "4-7");
assert!(matches!(find(&m_z, "foo\nx"), None));
// Mid-pattern multiline anchor.
let m_mid: Matcher = Matcher::compile("(?m)a\\n^b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_mid, "xa\nby"), Some(Span { lo: 1, hi: 4 })));
// Mixed anchor: ^foo|bar, foo|^bar, (^foo|bar)baz.
let mx1: Matcher = Matcher::compile("^foo|bar", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!mx1.has_flat_dfa());
assert_eq!(&*pk_spans_fmt(&find_all(&mx1, "foo bar foo bar")), "0-3,4-7,12-15");
assert!(matches!(find(&mx1, "xfoo"), None));
assert!(!is_match(&mx1, "xfoo") && is_match(&mx1, "xbar"));
assert!(matches!(find_at(&mx1, "foobar", 1), Some(Span { lo: 3, hi: 6 })));
assert!(mx1.matches("foo") && mx1.matches("bar") && !mx1.matches("xbar"));
let mx2: Matcher = Matcher::compile("foo|^bar", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(&*pk_spans_fmt(&find_all(&mx2, "bar foo bar")), "0-3,4-7");
let mx3: Matcher = Matcher::compile("(^foo|bar)baz", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mx3, "foobaz"), Some(Span { lo: 0, hi: 6 })));
assert!(matches!(find(&mx3, "xfoobaz"), None));
assert!(matches!(find(&mx3, "xbarbaz"), Some(Span { lo: 1, hi: 7 })));
// Whole-word Matcher.compile(..., word: true) routes cleanly through PikeVM for lazy & multiline patterns.
let mw: Matcher = Matcher::compile("a+?", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mw, "baaa a"), Some(Span { lo: 5, hi: 6 })));
assert!(matches!(find(&mw, "aa"), Some(Span { lo: 0, hi: 2 })));
// Anchored lazy pattern respects byte-0 pin on find_at/captures_at.
let mal: Matcher = Matcher::compile("^a+?", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mal, "aaa"), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_at(&mal, "aaa", 1), None));
assert!(matches!(mal.captures_at("aaa", 1), None));
Ok(())
});
}

#[test]
fn pike_unicode_16_0_0_p_and_p_scripts_binary_props_inner_negation_and_smart_case() {
rt::testing::check(|| {
assert!(whole_uni("\\p{Greek}+", "ΑλφαΩμέγα") && !whole_uni("\\p{Greek}", "A"));
assert!(whole_uni("\\p{Han}+", "日本語漢字") && !whole_uni("\\p{Han}", "あ"));
assert!(whole_uni("\\p{Hiragana}+", "ひらがな") && !whole_uni("\\p{Hiragana}", "カタカナ"));
assert!(whole_uni("\\p{Katakana}+", "カタカナ") && !whole_uni("\\p{Katakana}", "ひらがな"));
assert!(whole_uni("\\p{Cyrillic}+", "Привет") && !whole_uni("\\p{Cyrillic}", "Hello"));
assert!(whole_uni("\\p{Arabic}+", "مرحبا") && !whole_uni("\\p{Arabic}", "a"));
assert!(whole_uni("\\p{Hebrew}+", "שלום") && !whole_uni("\\p{Hebrew}", "a"));
assert!(whole_uni("\\p{Devanagari}+", "नमस्ते") && !whole_uni("\\p{Devanagari}", "a"));
assert!(whole_uni("\\p{Thai}+", "สวัสดี") && !whole_uni("\\p{Thai}", "a"));
assert!(whole_uni("\\p{Latin}+", "CaféRésumé") && !whole_uni("\\p{Latin}", "α"));
assert!(whole_uni("\\p{sc=Greek}+", "βγ") && whole_uni("\\p{Script=Latin}+", "abc"));
assert!(whole_uni("\\p{sc=Hiragana}+", "あいう") && whole_uni("\\p{Script=Cyrillic}+", "мир"));
// Binary & UTS #18 properties, standalone and inside [...].
assert!(whole_uni("\\p{ASCII}+", "abc123!~") && !whole_uni("\\p{ASCII}", "é"));
assert!(whole_uni("\\P{ASCII}+", "éα漢😀") && !whole_uni("\\P{ASCII}", "z"));
assert!(whole_uni("\\p{Uppercase}+", "ABCÉΩЖ") && !whole_uni("\\p{Uppercase}", "a"));
assert!(whole_uni("\\p{Lowercase}+", "abcéωж") && !whole_uni("\\p{Lowercase}", "A"));
assert!(whole_uni("\\p{Alphabetic}+", "abcÉα漢あ") && !whole_uni("\\p{Alphabetic}", "5"));
assert!(whole_uni("\\p{White_Space}+", " \t\n\u{00a0}\u{3000}"));
assert!(whole_uni("\\p{Hex_Digit}+", "09afAF\u{ff10}\u{ff26}") && !whole_uni("\\p{Hex_Digit}", "g"));
assert!(whole_uni("\\p{Assigned}", "漢") && !whole_uni("\\p{Assigned}", "\u{0378}"));
assert!(whole_uni("[\\p{Greek}\\p{Han}]+", "α漢β字") && !whole_uni("[\\p{Greek}\\p{Han}]", "a"));
assert!(whole_uni("[\\P{ASCII}_]+", "é_漢") && !whole_uni("[\\P{ASCII}_]", "a"));
// Inner negation: \p{^...}, \P{^...}, \p{sc!=...}.
assert!(whole_uni("\\p{^ASCII}", "é") && !whole_uni("\\p{^ASCII}", "a"));
assert!(whole_uni("\\P{^ASCII}", "a") && !whole_uni("\\P{^ASCII}", "é"));
assert!(whole_uni("\\p{sc!=Greek}", "a") && !whole_uni("\\p{sc!=Greek}", "α"));
// Smart-case has_upper_literal for Uppercase / Upper (LM3 normalized), cleared under (?i).
assert!(analyze("\\p{Uppercase}")?.has_upper_literal);
assert!(analyze("\\p{Upper}")?.has_upper_literal);
assert!(analyze("\\p{UPPER_CASE}")?.has_upper_literal);
assert!(analyze("[\\p{Uppercase}]")?.has_upper_literal);
assert!(!analyze("(?i)\\p{Uppercase}")?.has_upper_literal);
assert!(!analyze("(?i)\\p{Upper}")?.has_upper_literal);
assert!(!analyze("\\p{Lowercase}")?.has_upper_literal);
assert!(!analyze("\\p{Greek}")?.has_upper_literal);
assert!(Matcher::compile("\\p{Emoji}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("😀"));
assert!(!Matcher::compile("\\p{Emoji}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("a"));
assert!(Matcher::compile("\\p{Extended_Pictographic}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("🚀"));
assert!(Matcher::compile("\\p{Letter}+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("café"));
// Unknown or invalid properties stay cleanly refused.
assert!(pk_refused("\\p{NotAProperty}"));
assert!(pk_refused("\\p{sc=ASCII}"));
assert!(pk_refused("\\p{^}"));
assert!(pk_refused("\\p{sc!=}"));
assert!(pk_refused("\\p{!=Greek}"));
assert!(pk_refused("(?-u)\\p{Greek}"));
Ok(())
});
}

#[test]
fn pike_replacement_template_expand_template_and_validate_template() {
rt::testing::check(|| {
let p: Pike = pike_unicode("(?<y>\\d{4})-(\\d{2})(?:-(?<d>\\d{2}))?")?;
let mut w: PikeWork = p.work();
let hay: Str = Str::lit("2026-12-07");
let cap: Captures = match captures(&p, &mut w, &hay) {
Some(value) => value,
None => {
assert!(false);
return Ok(());
},
};
assert_eq!(&*bytes_to_str(&expand_template("$$|$0|${0}|$y|${y}|$2|${2}x|$d|$2foo|$99", hay.as_bytes(), &cap))?, "$|2026-12-07|2026-12-07|2026|2026|12|12x|07||");
// Unclosed ${ stays literal in expand_template (rg -r).
assert_eq!(&*bytes_to_str(&expand_template("a${unclosed $y", hay.as_bytes(), &cap))?, "a${unclosed 2026");
assert_eq!(&*bytes_to_str(&expand_template("end$", hay.as_bytes(), &cap))?, "end$");
assert_eq!(&*bytes_to_str(&expand_template("$ $y", hay.as_bytes(), &cap))?, "$ 2026");
// Unmatched optional group expands to "".
let cap2: Captures = match captures(&p, &mut w, "2026-12") {
Some(value) => value,
None => {
assert!(false);
return Ok(());
},
};
let mut acc: Bytes = Bytes::new();
rt::push_bytes(&mut acc, "v=".as_bytes());
expand_template_into("$y/$2/[$d]", b"2026-12", &cap2, &mut acc);
assert_eq!(&*bytes_to_str(&acc)?, "v=2026/12/[]");
// validate_template checks bounds, names, unclosed ${, empty ${}.
let m: Matcher = Matcher::compile("(?<y>\\d{4})-(\\d{2})", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let names = m.capture_names();
validate_template("$$ $0 ${0} $1 $2 ${y} ${2}foo $!", names, 2)?;
assert!((match 'try_23: {
match validate_template("${unclosed", names, 2) { Ok(v) => v, Err(e) => break 'try_23 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }));
assert!((match 'try_24: {
match validate_template("${}", names, 2) { Ok(v) => v, Err(e) => break 'try_24 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }));
assert!((match 'try_25: {
match validate_template("$3", names, 2) { Ok(v) => v, Err(e) => break 'try_25 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }));
assert!((match 'try_26: {
match validate_template("${unknown}", names, 2) { Ok(v) => v, Err(e) => break 'try_26 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }));
assert!((match 'try_27: {
match validate_template("$1foo", names, 2) { Ok(v) => v, Err(e) => break 'try_27 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }));
assert!((match 'try_28: {
match validate_template("${9999999999999999999999999}", names, 2) { Ok(v) => v, Err(e) => break 'try_28 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }));
Ok(())
});
}

#[test]
fn pike_invalid_utf_8_bytes_warm_pikework_reuse_and_mixed_unicode_ascii_b() {
rt::testing::check(|| {
let p: Pike = pike_unicode("\\bfoo\\b")?;
let mut w: PikeWork = p.work();
let mut bad: Vec<u8> = vec![0xff];
pk_push_str(&mut bad, "foo");
bad.push(0xfe);
pk_push_str(&mut bad, "afoo");
bad.push(0x80);
pk_push_str(&mut bad, "foo");
// Trailing `afoo\x80` inherits `o` under `decode_last`, so `\b` does not fire at 10 (matches rg).
assert_eq!(&*pk_spans_fmt(&find_all_first_bytes(&p, &mut w, &bad)), "1-4");
// Same PikeWork reused directly on a different match.
assert!(matches!(find_first_bytes(&p, &mut w, b"bar foo baz", 0), Some(Span { lo: 4, hi: 7 })));
// Lazy pattern on raw invalid UTF-8 bytes skips bad byte without matching it.
let ml: Matcher = Matcher::compile(".+?", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut b2: Vec<u8> = vec![0xff];
pk_push_str(&mut b2, "é");
b2.push(0xc3); // truncated 2-byte UTF-8 sequence
pk_push_str(&mut b2, "z");
assert_eq!(&*pk_spans_fmt(&find_all_bytes(&ml, &b2)), "1-3,4-5");
// Standalone Pike supports mixed Unicode and ASCII word boundaries in one pattern!
let pmix: Pike = pike_unicode("\\bcaf(?-u:\\b)")?;
let mut wm: PikeWork = pmix.work();
assert!(matches!(find_first_bytes(&pmix, &mut wm, "café".as_bytes(), 0), Some(Span { lo: 0, hi: 3 })));
assert!(matches!(find_first_bytes(&pmix, &mut wm, "écafé".as_bytes(), 0), None));
// Standalone ASCII pike().
let pa: Pike = pike("([a-z]+)=([0-9]+)", &ascii())?;
let mut wa: PikeWork = pa.work();
let all_a: Vec<Captures> = captures_all_bytes(&pa, &mut wa, b"x=1 y=22");
assert_eq!(all_a.len() as u64, 2);
assert!(matches!(all_a[0].group(1), Some((0, 1))));
assert!(matches!(all_a[1].group(2), Some((6, 8))));
Ok(())
});
}

#[test]
fn pike_differential_parity_against_flat_dfa_across_55_patterns_and_diverse_haystacks() {
rt::testing::check(|| {
let pats: [Str; 55] = [Str::lit("foo"), Str::lit("abc"), Str::new(), Str::lit("a"), Str::lit("z"), Str::lit("a*"), Str::lit("a+"), Str::lit("a?"), Str::lit("a{3}"), Str::lit("a{2,4}"), Str::lit("a{0}"), Str::lit("a{0,3}"), Str::lit("a{2,}"), Str::lit("^foo"), Str::lit("foo$"), Str::lit("^foo$"), Str::lit("^$"), Str::lit("\\Afoo\\z"), Str::lit("foo|bar"), Str::lit("cat|dog|bird"), Str::lit("fn [a-z_]+\\("), Str::lit("[0-9]{4}-[0-9]{2}-[0-9]{2}"), Str::lit("\\w+@\\w+\\.\\w+"), Str::lit("\\d+"), Str::lit("\\D+"), Str::lit("\\s+"), Str::lit("\\S+"), Str::lit("\\w+"), Str::lit("\\W+"), Str::lit("(?-u)\\w+"), Str::lit("(?-u)\\d+"), Str::lit("(?-u)\\s+"), Str::lit("(?i)hello"), Str::lit("(?i)café"), Str::lit("(?i)σ+"), Str::lit("(?i)status"), Str::lit("(?s)a.b"), Str::lit("a.b"), Str::lit("[^a-z]+"), Str::lit("[[:digit:]]+"), Str::lit("[[:upper:]]+"), Str::lit("[[:^space:]]+"), Str::lit("[]a]+"), Str::lit("[^]a]+"), Str::lit("\\bfoo\\b"), Str::lit("\\Bbar"), Str::lit("foo\\b"), Str::lit("(?-u)\\bcaf\\b"), Str::lit("\\b\\w+\\b"), Str::lit("a++b"), Str::lit("\\d{1,3}+"), Str::lit("a(?!b)"), Str::lit("\\s+(?!\\S)"), Str::lit("\\p{Greek}+"), Str::lit("\\p{Han}+")];
let hays: [Str; 10] = [Str::new(), Str::lit("foo"), Str::lit("xfooy bar baz foobar foo"), Str::lit("aaa aaaaa ab aab aaab"), Str::lit("fn main(x) { 2026-12-07 a@b.c }"), Str::lit("a\nb  \t\nhello HELLO café CAFÉ"), Str::lit("Σσς ſtatUS ٠١٢٣ 日本語漢字 ΑβΓδ"), Str::lit("catdog dog cat bird ]a]b]c"), Str::lit("123456 99 foo_bar _foo_ bar"), Str::lit("   trailing  \u{00a0}  end")];
for pi in 0u64..55 {
let pat = &pats[pi as usize];
let m: Matcher = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p: Pike = pike_unicode(pat)?;
let mut w: PikeWork = p.work();
for hi in 0u64..10 {
let s = &hays[hi as usize];
let dfa_one: Option<Span> = find(&m, s);
let pk_one: Option<Span> = find_first_bytes(&p, &mut w, s.as_bytes(), 0);
assert!(pk_span_eq(dfa_one, pk_one));
let dfa_all: Vec<Span> = find_all_bytes(&m, s.as_bytes());
let pk_all: Vec<Span> = find_all_first_bytes(&p, &mut w, s.as_bytes());
assert!(pk_spans_eq(&dfa_all, &pk_all));
assert!(m.matches(s) == pike_matches_bytes(&p.prog, &p.alphabet, &mut w, s.as_bytes()));
}
}
Ok(())
});
}

#[test]
fn pike_redos_linear_time_proof_on_pathological_patterns() {
rt::testing::check(|| {
// Classic Cox pathological regex: a?^28 a^28 on a^28 (2^28 backtracking steps if naive!).
let mut pat: Str = Str::new();
let mut hay: Str = Str::new();
for _i in 0u64..28 {
pat.push_str("a?");
}
for _i in 0u64..28 {
pat.push_str("a");
hay.push_str("a");
}
let p: Pike = pike_unicode(&pat)?;
let mut w: PikeWork = p.work();
assert!(matches!(find_first_bytes(&p, &mut w, hay.as_bytes(), 0), Some(Span { lo: 0, hi: 28 })));
// Also verify lazy variant through Matcher (routes directly to PikeVM).
let mut lpat: Str = Str::new();
for _i in 0u64..28 {
lpat.push_str("a??");
}
for _i in 0u64..28 {
lpat.push_str("a");
}
let ml: Matcher = Matcher::compile(&lpat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!ml.has_flat_dfa());
assert!(matches!(find(&ml, &hay), Some(Span { lo: 0, hi: 28 })));
// Non-matching suffix a^27 + b must also finish in O(m * n).
let mut miss: Str = Str::new();
for _i in 0u64..27 {
miss.push_str("a");
}
miss.push_str("b");
assert!(matches!(find_first_bytes(&p, &mut w, miss.as_bytes(), 0), None));
assert!(matches!(find(&ml, &miss), None));
// Nested nullable loops (a*)*b and (()|a)*b on a^64 (zero infinite loop, zero blowup).
let mut a64: Str = Str::new();
for _i in 0u64..64 {
a64.push_str("a");
}
let pn1: Pike = pike_unicode("(a*)*b")?;
let mut wn1: PikeWork = pn1.work();
assert!(matches!(find_first_bytes(&pn1, &mut wn1, a64.as_bytes(), 0), None));
let pn2: Pike = pike_unicode("(()|a)*b")?;
let mut wn2: PikeWork = pn2.work();
assert!(matches!(find_first_bytes(&pn2, &mut wn2, a64.as_bytes(), 0), None));
// Exponential-DFA pattern (a|b)*a(a|b){20} compiles & runs linearly in standalone Pike!
let pe: Pike = pike_unicode("(a|b)*a(a|b){20}")?;
let mut we: PikeWork = pe.work();
let mut ab: Str = Str::lit("bbbbabbbbbbbbbbbbbbbbbbbbb");
assert!(matches!(find_first_bytes(&pe, &mut we, ab.as_bytes(), 0), Some(Span { lo: 0, hi: 25 })));
ab.push_str("b");
assert!(matches!(find_first_bytes(&pe, &mut we, ab.as_bytes(), 0), Some(Span { lo: 0, hi: 25 })));
Ok(())
});
}

#[test]
fn pike_inline_spill_captures_dfa_prefiltered_leftmost_first_zero_alloc_warm_reuse_and_template_edges() {
rt::testing::check(|| {
// 1. Leftmost-first vs leftmost-longest preserved under DFA-prefiltered Matcher.captures / captures_all.
let ma: Matcher = Matcher::compile("(a|ab)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(ma.captures("xxab"), Some(ca) if matches!(ca.get(0), Some(Span { lo: 2, hi: 3 }))));
let it: Vec<Captures> = ma.captures_all("ab ab");
assert!(it.len() == 2 && matches!(it[0].get(0), Some(Span { lo: 0, hi: 1 })) && matches!(it[1].get(0), Some(Span { lo: 3, hi: 4 })));
// 2. Boundary and spill past CAP_INLINE_SLOTS (7 groups = 16 inline; 9 groups = 20 spilled).
let m7: Matcher = Matcher::compile("(a)(b)(c)(d)(e)(f)(g)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m7.captures("zzabcdefg"), Some(c7) if c7.len() == 8 && matches!(c7.get(0), Some(Span { lo: 2, hi: 9 })) && matches!(c7.get(7), Some(Span { lo: 8, hi: 9 }))));
let m9: Matcher = Matcher::compile("(a)(b)(c)(d)(e)(f)(g)(h)(i)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m9.captures("zabcdefghi"), Some(c9) if c9.len() == 10 && matches!(c9.get(0), Some(Span { lo: 1, hi: 10 })) && matches!(c9.get(9), Some(Span { lo: 9, hi: 10 }))));
// 3. Warm PikeWork + inline unnamed Captures performs zero heap allocations per match.
let p: Pike = pike_unicode("([0-9]{4})-([0-9]{2})-([0-9]{2})")?;
let mut w: PikeWork = p.work();
let hay: Str = Str::lit("prefix padding text 2026-12-08 suffix text 2027-01-02 tail");
let _ = captures_bytes(&p, &mut w, hay.as_bytes(), 0);
let before: u64 = heap_allocs();
for _r in 0u64..20 {
let hit: Option<Captures> = captures_bytes(&p, &mut w, hay.as_bytes(), 0);
assert!(matches!(&hit, Some(c) if matches!(c.get(2), Some(Span { lo: 25, hi: 27 }))));
}
assert_eq!(heap_allocs(), before);
// 4. expand_template_into: single-digit, multi-digit $10, $1_ident, long >=64B literal, trailing $.
let m10: Matcher = Matcher::compile("(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
if let Some(c10) = m10.captures("abcdefghij") {
let mut long_tpl: Str = Str::new();
for _k in 0u64..8 {
long_tpl.push_str("0123456789");
}
long_tpl.push_str(":$1/$10/$1_x/$$/$");
let mut out: Bytes = Bytes::new();
expand_template_into(&long_tpl, b"abcdefghij", &c10, &mut out);
let mut want: Str = Str::new();
for _k in 0u64..8 {
want.push_str("0123456789");
}
want.push_str(":a/j//$/$");
assert_eq!(&*bytes_to_str(&out)?, &*want);
Ok(())
} else {
assert!(false);
Ok(())
}
});
}

#[test]
fn pike_regression_captures_get_overflow_guard_and_ill_formed_utf_8_ahead_parity() {
rt::testing::check(|| {
// Huge capture indices (> u64.MAX / 2) return None instead of trapping on idx * 2 overflow.
let ma: Matcher = Matcher::compile("(a)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
if let Some(cap) = ma.captures("a") {
assert!(matches!(cap.get(1u64 << 63), None));
assert!(matches!(cap.get(u64::MAX), None));
assert!(matches!(cap.get(u64::MAX / 2), None));
assert_eq!(&*bytes_to_str(&expand_template("$9223372036854775808", b"a", &cap))?, "");
assert_eq!(&*bytes_to_str(&expand_template("${18446744073709551615}", b"a", &cap))?, "");
assert_eq!(&*bytes_to_str(&expand_template("x$9223372036854775808-y$1", b"a", &cap))?, "x-ya");
} else {
assert!(false);
}
let empty_names = ma.capture_names();
assert!((match 'try_40: {
match validate_template("$9223372036854775808", empty_names, 1) { Ok(v) => v, Err(e) => break 'try_40 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }));
// Exact DFA vs PikeVM parity before ill-formed UTF-8 across possessive, (?!X), and \b/\B.
let mut z_bad: Vec<u8> = vec![122];
z_bad.push(0xff);
let mut a_bad: Vec<u8> = vec![97];
a_bad.push(0xff);
let mut k_bad: Vec<u8> = vec![107];
k_bad.push(0xfe);
let bad_only: Vec<u8> = vec![0xff];
let mut bad_b: Vec<u8> = vec![0xff];
bad_b.push(33);
// Possessive repeats accept before ill-formed UTF-8 (matching z+ / K*).
let m_zpp: Matcher = Matcher::compile("z++", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p_zpp: Pike = pike_unicode("z++")?;
let mut w_zpp: PikeWork = p_zpp.work();
assert!(matches!(find_bytes(&m_zpp, &z_bad), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_first_bytes(&p_zpp, &mut w_zpp, &z_bad, 0), Some(Span { lo: 0, hi: 1 })));
let m_zwb: Matcher = Matcher::compile("z++q*+\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p_zwb: Pike = pike_unicode("z++q*+\\b")?;
let mut w_zwb: PikeWork = p_zwb.work();
assert!(matches!(find_bytes(&m_zwb, &z_bad), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_first_bytes(&p_zwb, &mut w_zwb, &z_bad, 0), Some(Span { lo: 0, hi: 1 })));
let m_kw: Matcher = Matcher::compile("K*+", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut w_kw: PikeWork = pike_work_for(&m_kw.prog);
assert!(matches!(find_bytes(&m_kw, &bad_only), None));
assert!(matches!(pike_find_first_bytes(&m_kw.prog, &m_kw.alphabet, &mut w_kw, &bad_only, 0), None));
// Non-empty (?!X) stays false before ill-formed UTF-8 even with \b or covering union a(?!b)|a(?!c).
let m_union: Matcher = Matcher::compile("a(?!b)|a(?!c)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p_union: Pike = pike_unicode("a(?!b)|a(?!c)")?;
let mut w_union: PikeWork = p_union.work();
assert!(!is_match_bytes(&m_union, &a_bad));
assert!(matches!(find_bytes(&m_union, &a_bad), None));
assert!(matches!(find_first_bytes(&p_union, &mut w_union, &a_bad, 0), None));
let m_la_wb: Matcher = Matcher::compile("(?!\\w)\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p_la_wb: Pike = pike_unicode("(?!\\w)\\b")?;
let mut w_la_wb: PikeWork = p_la_wb.work();
assert!(!is_match_bytes(&m_la_wb, &k_bad));
assert!(matches!(find_bytes(&m_la_wb, &k_bad), None));
assert!(matches!(find_first_bytes(&p_la_wb, &mut w_la_wb, &k_bad, 0), None));
let m_cw_la: Matcher = Matcher::compile("(?!a)", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut w_cw_la: PikeWork = pike_work_for(&m_cw_la.prog);
assert!(matches!(find_bytes(&m_cw_la, &bad_b), Some(Span { lo: 2, hi: 2 })));
assert!(matches!(pike_find_first_bytes(&m_cw_la.prog, &m_cw_la.alphabet, &mut w_cw_la, &bad_b, 0), Some(Span { lo: 2, hi: 2 })));
// Empty (?!X) (impossible class) accepts before ill-formed UTF-8 in both engines.
let m_emp_la: Matcher = Matcher::compile("a(?![^\\x00-\\U0010FFFF])", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p_emp_la: Pike = pike_unicode("a(?![^\\x00-\\U0010FFFF])")?;
let mut w_emp_la: PikeWork = p_emp_la.work();
assert!(matches!(find_bytes(&m_emp_la, &a_bad), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_first_bytes(&p_emp_la, &mut w_emp_la, &a_bad, 0), Some(Span { lo: 0, hi: 1 })));
Ok(())
});
}

#[test]
fn pike_adjacent_empty_matches_suppressed_across_find_all_captures_all_bytes_and_matcher_captures_all() {
rt::testing::check(|| {
let pa: Pike = pike_unicode("a*")?;
let mut wa: PikeWork = pa.work();
assert_eq!(&*pk_spans_fmt(&find_all_first_bytes(&pa, &mut wa, b"aba")), "0-1,2-3");
assert_eq!(&*pk_spans_fmt(&find_all_first_bytes(&pa, &mut wa, b"abba")), "0-1,2-2,3-4");
assert_eq!(&*pk_spans_fmt(&find_all_first_bytes(&pa, &mut wa, b"ba")), "0-0,1-2");
assert_eq!(&*pk_spans_fmt(&find_all_first_bytes(&pa, &mut wa, b"b")), "0-0,1-1");
assert_eq!(&*pk_spans_fmt(&find_all_first_bytes(&pa, &mut wa, b"")), "0-0");
let ca: Vec<Captures> = captures_all_bytes(&pa, &mut wa, b"aba");
assert!(ca.len() == 2 && matches!(ca[0].get(0), Some(Span { lo: 0, hi: 1 })) && matches!(ca[1].get(0), Some(Span { lo: 2, hi: 3 })));
// Leftmost-first a*|b on "aba": [1,1] from a* is adjacent to [0,1], suppressed -> 0-1,2-3.
let pab: Pike = pike_unicode("a*|b")?;
let mut wab: PikeWork = pab.work();
assert_eq!(&*pk_spans_fmt(&find_all_first_bytes(&pab, &mut wab, b"aba")), "0-1,2-3");
let pba: Pike = pike_unicode("b|a*")?;
let mut wba: PikeWork = pba.work();
assert_eq!(&*pk_spans_fmt(&find_all_first_bytes(&pba, &mut wba, b"aba")), "0-1,1-2,2-3");
// DFA-prefiltered Matcher.captures_all suppresses empty match even when DFA saw longest `b`.
let mab: Matcher = Matcher::compile("(a*|b)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let it_ab: Vec<Captures> = mab.captures_all("aba");
assert!(it_ab.len() == 2 && matches!(it_ab[0].get(0), Some(Span { lo: 0, hi: 1 })) && matches!(it_ab[1].get(0), Some(Span { lo: 2, hi: 3 })));
// Pike-routed Matcher.captures_all (lazy quantifier) keeps distinct empty matches.
let mlz: Matcher = Matcher::compile("(a*?)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let it_lz: Vec<Captures> = mlz.captures_all("ab");
assert_eq!(it_lz.len() as u64, 3);
// Leftmost-first captures on non-empty lazy/multiline pattern with adjacent empty tail.
let mml: Matcher = Matcher::compile("(?m)(a*)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let it_ml: Vec<Captures> = mml.captures_all("aba");
assert!(it_ml.len() == 2 && matches!(it_ml[0].get(0), Some(Span { lo: 0, hi: 1 })) && matches!(it_ml[1].get(0), Some(Span { lo: 2, hi: 3 })));
Ok(())
});
}

#[test]
fn mid_utf_8_search_offset_aligns_to_next_scalar_boundary_across_dfa_and_pikevm() {
rt::testing::check(|| {
let m_wb: Matcher = Matcher::compile("\\b\\w+\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p_wb: Pike = pike_unicode("\\b\\w+\\b")?;
let mut w_wb: PikeWork = p_wb.work();
assert!(matches!(find_at(&m_wb, "ſervice", 1), None));
assert!(matches!(find_first_bytes(&p_wb, &mut w_wb, "ſervice".as_bytes(), 1), None));
assert!(matches!(m_wb.captures_at("ſervice", 1), None));
assert!(matches!(captures_bytes(&p_wb, &mut w_wb, "ſervice".as_bytes(), 1), None));
assert!(matches!(find_at(&m_wb, "ſaaaaa foo", 1), Some(Span { lo: 8, hi: 11 })));
assert!(matches!(find_first_bytes(&p_wb, &mut w_wb, "ſaaaaa foo".as_bytes(), 1), Some(Span { lo: 8, hi: 11 })));
let m_lazy: Matcher = Matcher::compile("\\b\\w+?\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_at(&m_lazy, "ſervice", 1), None));
let m_nwb: Matcher = Matcher::compile("\\B\\w+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p_nwb: Pike = pike_unicode("\\B\\w+")?;
let mut w_nwb: PikeWork = p_nwb.work();
assert!(matches!(find_at(&m_nwb, "ſervice", 1), Some(Span { lo: 2, hi: 8 })));
assert!(matches!(find_first_bytes(&p_nwb, &mut w_nwb, "ſervice".as_bytes(), 1), Some(Span { lo: 2, hi: 8 })));
let m_b: Matcher = Matcher::compile("\\B", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p_b: Pike = pike_unicode("\\B")?;
let mut w_b: PikeWork = p_b.work();
assert!(matches!(find_at(&m_b, "ſervice", 1), Some(Span { lo: 2, hi: 2 })));
assert!(matches!(find_first_bytes(&p_b, &mut w_b, "ſervice".as_bytes(), 1), Some(Span { lo: 2, hi: 2 })));
let m_4: Matcher = Matcher::compile("\\b\\w+\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_at(&m_4, "😀abc", 3), Some(Span { lo: 4, hi: 7 })));
assert!(matches!(find_first_bytes(&p_wb, &mut w_wb, "😀abc".as_bytes(), 3), Some(Span { lo: 4, hi: 7 })));
// Stray ill-formed continuation bytes remain untouched.
let mut stray: Vec<u8> = Vec::new();
rt::push_byte(&mut stray, 0x80);
rt::push_bytes(&mut stray, "foo".as_bytes());
{
assert!(matches!(find_first_bytes(&p_wb, &mut w_wb, &stray, 0), Some(Span { lo: 1, hi: 4 })));
Ok(())
}
});
}

#[test]
fn runtime_matcher_falls_back_to_linear_time_pike_past_the_dfa_budget_while_preserving_const_bounds() {
rt::testing::check(|| {
// Const-bounded `Matcher.compile` still refuses a pattern whose DFA explodes (2^12 trailing
// bit windows for this one); the compile work budget stops it instead of the state cap.
let pat_blow: Str = Str::lit("[01]*1[01]{11}");
assert!(Matcher::compile(&pat_blow, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }).is_err());
// Runtime entry points fall back to `Pike` (`uses_pike() == true`) without refusal.
let parsed_blow: Parsed = parse_runtime(&pat_blow)?;
let m_blow: Matcher = Matcher::from_parsed(&parsed_blow, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_blow.uses_pike());
assert!(is_match_bytes(&m_blow, b"000100000000000"));
assert!(!is_match_bytes(&m_blow, b"000000000000000"));
assert!(matches!(find_at(&m_blow, "xx 101010101010 yy", 0), Some(Span { lo: 3, hi: 15 })));
let mw_blow: Matcher = Matcher::compile(&pat_blow, CompileOptions { word: true, budget: BudgetMode::Runtime, unicode: true, ucp: false, longest: false, dialect: Dialect::Default })?;
assert!(mw_blow.uses_pike());
assert!(is_match_bytes(&mw_blow, b"xx 100000000000 yy"));
assert!(!is_match_bytes(&mw_blow, b"xx_100000000000_yy"));
// `parse_runtime` lifts 4096-byte and 64-capture ceilings while still refusing non-default syntax.
let mut big_pat: Str = Str::with_capacity(5200);
for i in 0u64..70 {
if i > 0 {
big_pat.push_str("|");
}
big_pat.push_str("(tok_0123456789abcdef_0123456789abcdef_0123456789abcdef_0123456789)");
}
assert!(big_pat.len() > 4096);
assert!(parse_unicode(&big_pat).is_err());
let parsed_big: Parsed = parse_runtime(&big_pat)?;
let m_big: Matcher = Matcher::from_parsed(&parsed_big, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(is_match_bytes(&m_big, b"prefix tok_0123456789abcdef_0123456789abcdef_0123456789abcdef_0123456789 suffix"));
let mut bad_look: Str = big_pat.clone();
bad_look.push_str("(?=x)");
assert!(parse_runtime(&bad_look).is_err());
assert!(analyze_runtime("(a)\\1").is_err());
Ok(())
});
}

#[test]
fn w1b_unescaped_and_as_literals_invalid_refused_and_word_boundary_escapes() {
rt::testing::check(|| {
let m_brace: Matcher = Matcher::compile("}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_brace, "fn f() { ok }"), Some(Span { lo: 12, hi: 13 })));
let m_brack: Matcher = Matcher::compile("]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_brack, "a[0] = 1"), Some(Span { lo: 3, hi: 4 })));
assert!(Matcher::compile("}+]+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("}}]]"));
assert!(pk_refused("{a}"));
assert!(pk_refused("{}"));
assert!(pk_refused("x{y}z"));
assert!(pk_refused("a{,2}"));
let m_ws: Matcher = Matcher::compile("\\<foo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_ws, "xfoo foo_bar"), Some(Span { lo: 5, hi: 8 })));
let m_we: Matcher = Matcher::compile("foo\\>", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_we, "foo_bar xfoo!"), Some(Span { lo: 9, hi: 12 })));
let m_wb: Matcher = Matcher::compile("\\<café\\>", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_wb, "xcafé café!"), Some(Span { lo: 7, hi: 12 })));
let p_wb: Pike = pike_unicode("\\<(\\w+)\\>")?;
let mut pw: PikeWork = p_wb.work();
assert!(matches!(captures(&p_wb, &mut pw, "  hello_1  "), Some(_)));
assert!(pk_refused("[\\<]"));
assert!(pk_refused("[\\>]"));
Ok(())
});
}

#[test]
fn matcher_from_parsed_longest_enforces_posix_leftmost_longest_across_backends() {
rt::testing::check(|| {
let mut sc: Scratch = Scratch::new();
// Mixed-anchor PikeVM: default stays leftmost-first, longest returns leftmost-longest.
let first_m: Matcher = Matcher::from_parsed(&parse_runtime("^a|^ab|zz")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(first_m.uses_pike());
assert!(matches!(first_m.find_bytes_at_scratch(b"ab", 0, &mut sc), Some(Span { lo: 0, hi: 1 })));
let long_m: Matcher = Matcher::from_parsed(&parse_runtime("^a|^ab|zz")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(long_m.uses_pike());
assert!(matches!(long_m.find_bytes_at_scratch(b"ab", 0, &mut sc), Some(Span { lo: 0, hi: 2 })));
// Concatenated alternation, nullable repetition, and empty-first alternation on PikeVM.
let cat_m: Matcher = Matcher::from_parsed(&parse_runtime("^(?:a|ab)(?:c|bc)|zz")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(cat_m.find_bytes_at_scratch(b"abc", 0, &mut sc), Some(Span { lo: 0, hi: 3 })));
let loop_m: Matcher = Matcher::from_parsed(&parse_runtime("^(?:|a)*|zz")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(loop_m.find_bytes_at_scratch(b"aa", 0, &mut sc), Some(Span { lo: 0, hi: 2 })));
let empty_m: Matcher = Matcher::from_parsed(&parse_runtime("^b*|^a")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(empty_m.find_bytes_at_scratch(b"ab", 0, &mut sc), Some(Span { lo: 0, hi: 1 })));
// Byte-mode raw PikeVM (`raw_bytes = true`).
let raw_m: Matcher = Matcher::from_parsed(&parse_runtime_bytes("(?s)a|ab|\\xff")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(raw_m.find_bytes_at_scratch(b"zab", 0, &mut sc), Some(Span { lo: 1, hi: 3 })));
// Wide Aho-Corasick alternation (65+ arms): default leftmost-first vs longest.
let mut wide_pat: Str = Str::lit("a|ab|abc");
for i in 0u64..68 {
wide_pat.push_str("|arm");
rt::text::push_byte(&mut wide_pat, (97 + (i % 26)) as u8);
rt::text::push_byte(&mut wide_pat, (97 + (i / 26)) as u8);
}
let wide_first: Matcher = Matcher::from_parsed(&parse_runtime(&wide_pat)?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(wide_first.find_bytes_at_scratch(b"zabc", 0, &mut sc), Some(Span { lo: 1, hi: 2 })));
let wide_long: Matcher = Matcher::from_parsed(&parse_runtime(&wide_pat)?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(wide_long.find_bytes_at_scratch(b"zabc", 0, &mut sc), Some(Span { lo: 1, hi: 4 })));
// Lazy CountedRun patterns: default stays shortest, longest ignores laziness.
let a20: Str = Str::lit("aaaaaaaaaaaaaaaaaaaa");
let lc_first: Matcher = Matcher::from_parsed(&parse_runtime("a{2,20}?")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(lc_first.find_bytes_at_scratch(a20.as_bytes(), 0, &mut sc), Some(Span { lo: 0, hi: 2 })));
let lc_long: Matcher = Matcher::from_parsed(&parse_runtime("a{2,20}?")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(lc_long.find_bytes_at_scratch(a20.as_bytes(), 0, &mut sc), Some(Span { lo: 0, hi: 20 })));
let lu_first: Matcher = Matcher::from_parsed(&parse_runtime("a{16,}?")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(lu_first.find_bytes_at_scratch(a20.as_bytes(), 0, &mut sc), Some(Span { lo: 0, hi: 16 })));
let lu_long: Matcher = Matcher::from_parsed(&parse_runtime("a{16,}?")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(lu_long.find_bytes_at_scratch(a20.as_bytes(), 0, &mut sc), Some(Span { lo: 0, hi: 20 })));
let mut ab40: Str = Str::new();
let mut ea40: Str = Str::new();
for _i in 0u64..20 {
ab40.push_str("ab");
ea40.push_str("é");
}
let ll_first: Matcher = Matcher::from_parsed(&parse_runtime("(?:ab){16,20}?")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(ll_first.find_bytes_at_scratch(ab40.as_bytes(), 0, &mut sc), Some(Span { lo: 0, hi: 32 })));
let ll_long: Matcher = Matcher::from_parsed(&parse_runtime("(?:ab){16,20}?")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(ll_long.find_bytes_at_scratch(ab40.as_bytes(), 0, &mut sc), Some(Span { lo: 0, hi: 40 })));
let ls_first: Matcher = Matcher::from_parsed(&parse_runtime("[^x]{16,20}?")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(ls_first.find_bytes_at_scratch(ea40.as_bytes(), 0, &mut sc), Some(Span { lo: 0, hi: 32 })));
let ls_long: Matcher = Matcher::from_parsed(&parse_runtime("[^x]{16,20}?")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(ls_long.find_bytes_at_scratch(ea40.as_bytes(), 0, &mut sc), Some(Span { lo: 0, hi: 40 })));
// Boolean scratch probe stops on first match without scanning for longest end.
assert!(long_m.is_match_bytes_at_scratch(b"ab", 0, &mut sc));
assert!(!long_m.is_match_bytes_at_scratch(b"cd", 0, &mut sc));
assert!(lc_long.is_match_bytes_at_scratch(a20.as_bytes(), 0, &mut sc));
assert!(!lc_long.is_match_bytes_at_scratch(b"a", 0, &mut sc));
Ok(())
});
}

#[test]
fn parse_runtime_lossy_matches_ill_formed_utf_8_bytes_without_splitting_valid_scalars() {
rt::testing::check(|| {
let mut sc: Scratch = Scratch::new();
// Default Unicode parser still rejects surrogate escapes and refuses `.` on ill-formed bytes.
let rejected: bool = match 'try_44: {
let _ = match parse_runtime("\\u{dcff}") { Ok(v) => v, Err(e) => break 'try_44 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, };
assert!(rejected);
let strict_dot: Matcher = Matcher::from_parsed(&parse_runtime("(?s).")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(strict_dot.find_bytes_at_scratch(&[0xff], 0, &mut sc), None));
let dot: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?s).")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(dot.find_bytes_at_scratch(&[0xff], 0, &mut sc), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(dot.find_bytes_at_scratch(&[0xc3, 0xa9], 0, &mut sc), Some(Span { lo: 0, hi: 2 })));
let raw_ff: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\u{dcff}")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(raw_ff.find_bytes_at_scratch(&[0x61, 0xff, 0x62], 0, &mut sc), Some(Span { lo: 1, hi: 2 })));
assert!(matches!(raw_ff.find_bytes_at_scratch(&[0xfe], 0, &mut sc), None));
// Surrogate-escaped bytes never alias bytes inside a valid multi-byte UTF-8 scalar.
let raw_c3: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\u{dcc3}")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
let raw_a9: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\u{dca9}")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(raw_c3.find_bytes_at_scratch(&[0xc3, 0xa9], 0, &mut sc), None));
assert!(matches!(raw_a9.find_bytes_at_scratch(&[0xc3, 0xa9], 0, &mut sc), None));
// CountedRun over scalars skips a valid non-matching scalar cleanly when `raw_ill` is set.
let not_ea: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?s)[^\\u{e9}]+")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(not_ea.find_bytes_at_scratch(&[0xc3, 0xa9, 0xff, 0x78], 0, &mut sc), Some(Span { lo: 2, hi: 4 })));
// Min byte bounds and pair prefilter gap treat 0xDC80..=0xDCFF as width 1, not 3.
let non_ascii: Matcher = Matcher::from_parsed(&parse_runtime_lossy("[^\\x00-\\x7f]")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(non_ascii.find_bytes_at_scratch(&[0xff], 0, &mut sc), Some(Span { lo: 0, hi: 1 })));
let pair: Matcher = Matcher::from_parsed(&parse_runtime_lossy("a\\u{dcff}b")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(pair.find_bytes_at_scratch(&[0x61, 0xff, 0x62], 0, &mut sc), Some(Span { lo: 0, hi: 3 })));
// Large alphabet (`count + 1 > PAT_CLASSES`, byte_matcher fallback) preserves `raw_ill`.
let a63: Str = Str::lit("0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_");
let mut h_ff: Vec<u8> = Vec::new();
rt::push_bytes(&mut h_ff, a63.as_bytes());
rt::push_byte(&mut h_ff, 0xff);
let mut h_ea: Vec<u8> = Vec::new();
rt::push_bytes(&mut h_ea, a63.as_bytes());
rt::push_byte(&mut h_ea, 0xc3);
rt::push_byte(&mut h_ea, 0xa9);
let mut h_sur: Vec<u8> = Vec::new();
rt::push_bytes(&mut h_sur, a63.as_bytes());
rt::push_byte(&mut h_sur, 0xed);
rt::push_byte(&mut h_sur, 0xa0);
rt::push_byte(&mut h_sur, 0x80);
let mut h_c3sp: Vec<u8> = Vec::new();
rt::push_bytes(&mut h_c3sp, a63.as_bytes());
rt::push_byte(&mut h_c3sp, 0xc3);
rt::push_byte(&mut h_c3sp, 0x20);
let mut h_a9: Vec<u8> = Vec::new();
rt::push_bytes(&mut h_a9, a63.as_bytes());
rt::push_byte(&mut h_a9, 0xa9);
let big_strict: Matcher = Matcher::from_parsed(&parse_runtime(&rt::text(&[&"(?s)", &a63, &"."]))?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(big_strict.find_bytes_at_scratch(&h_ff, 0, &mut sc), None));
let big_dot: Matcher = Matcher::from_parsed(&parse_runtime_lossy(&rt::text(&[&"(?s)", &a63, &"."]))?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(big_dot.find_bytes_at_scratch(&h_ff, 0, &mut sc), Some(Span { lo: 0, hi: 64 })));
assert!(matches!(big_dot.find_bytes_at_scratch(&h_ea, 0, &mut sc), Some(Span { lo: 0, hi: 65 })));
assert!(matches!(big_dot.find_bytes_at_scratch(&h_sur, 0, &mut sc), Some(Span { lo: 0, hi: 64 })));
let big_neg: Matcher = Matcher::from_parsed(&parse_runtime_lossy(&rt::text(&[&"(?s)", &a63, &"[^a]"]))?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(big_neg.find_bytes_at_scratch(&h_ff, 0, &mut sc), Some(Span { lo: 0, hi: 64 })));
let big_c3: Matcher = Matcher::from_parsed(&parse_runtime_lossy(&rt::text(&[&"(?s)", &a63, &"\\u{dcc3}"]))?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(big_c3.find_bytes_at_scratch(&h_c3sp, 0, &mut sc), Some(Span { lo: 0, hi: 64 })));
assert!(matches!(big_c3.find_bytes_at_scratch(&h_ea, 0, &mut sc), None));
let big_a9: Matcher = Matcher::from_parsed(&parse_runtime_lossy(&rt::text(&[&"(?s)", &a63, &"\\u{dca9}"]))?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(big_a9.find_bytes_at_scratch(&h_a9, 0, &mut sc), Some(Span { lo: 0, hi: 64 })));
assert!(matches!(big_a9.find_bytes_at_scratch(&h_ea, 0, &mut sc), None));
let mut ill64: Str = Str::new();
for i in 0u64..64 {
if i > 0 {
ill64.push_str("|");
}
let b: u64 = 0x80 + i;
let hi_n: u64 = (b >> 4u64) & 0xf;
let lo_n: u64 = b & 0xf;
ill64.push_str("\\u{dc");
rt::text::push_byte(&mut ill64, (if hi_n < 10 {
48 + hi_n
} else {
87 + hi_n
}) as u8);
rt::text::push_byte(&mut ill64, (if lo_n < 10 {
48 + lo_n
} else {
87 + lo_n
}) as u8);
ill64.push_str("}");
}
let ill64_m: Matcher = Matcher::from_parsed(&parse_runtime_lossy(&ill64)?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(ill64_m.find_bytes_at_scratch(&[0x61, 0x80], 0, &mut sc), Some(Span { lo: 1, hi: 2 })));
assert!(matches!(ill64_m.find_bytes_at_scratch(&[0xa9], 0, &mut sc), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(ill64_m.find_bytes_at_scratch(&[0xbf], 0, &mut sc), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(ill64_m.find_bytes_at_scratch(&[0xc3, 0xa9], 0, &mut sc), None));
assert!(matches!(ill64_m.find_bytes_at_scratch(&[0xc0], 0, &mut sc), None));
Ok(())
});
}

#[test]
fn pike_is_match_bytes_handles_countedrun_with_empty_work_and_stops_on_first_match() {
rt::testing::check(|| {
// Finding 1: CountedRun with nslots == 0 must not index into empty best_slots.
let cr: Matcher = Matcher::from_parsed(&parse_runtime("a{16,32}")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(cr.prog.run, Some(_)));
let mut w_empty: PikeWork = pike_work_empty();
let a20: Str = Str::lit("aaaaaaaaaaaaaaaaaaaa");
assert!(pike_is_match_bytes(&cr.prog, &cr.alphabet, &mut w_empty, a20.as_bytes(), 0));
assert!(!pike_is_match_bytes(&cr.prog, &cr.alphabet, &mut w_empty, b"aaaaaaaaaaaaaaa", 0));
// Finding 2: boolean match returns true on first Match even while a higher-priority arm stays alive.
let mut hay_a: Str = Str::lit("a");
let mut hay_z: Str = Str::lit("z");
for _i in 0u64..4096 {
hay_a.push_str("c");
hay_z.push_str("c");
}
let mut sc: Scratch = Scratch::new();
let m_alt: Matcher = Matcher::from_parsed(&parse_runtime("^a.*b|^a")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(pike_is_match_bytes(&m_alt.prog, &m_alt.alphabet, &mut w_empty, hay_a.as_bytes(), 0));
assert!(!pike_is_match_bytes(&m_alt.prog, &m_alt.alphabet, &mut w_empty, hay_z.as_bytes(), 0));
assert!(m_alt.is_match_bytes_at_scratch(hay_a.as_bytes(), 0, &mut sc));
assert!(!m_alt.is_match_bytes_at_scratch(hay_z.as_bytes(), 0, &mut sc));
let m_lazy: Matcher = Matcher::from_parsed(&parse_runtime("^a.*?b|^a")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(m_lazy.is_match_bytes_at_scratch(hay_a.as_bytes(), 0, &mut sc));
assert!(!m_lazy.is_match_bytes_at_scratch(hay_z.as_bytes(), 0, &mut sc));
let m_raw: Matcher = Matcher::from_parsed(&parse_runtime_bytes("^a.*b|^a")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(m_raw.prog.raw_bytes);
assert!(m_raw.is_match_bytes_at_scratch(hay_a.as_bytes(), 0, &mut sc));
assert!(!m_raw.is_match_bytes_at_scratch(hay_z.as_bytes(), 0, &mut sc));
let m_seed: Matcher = Matcher::from_parsed(&parse_runtime("^a.*b|^")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(pike_is_match_bytes(&m_seed.prog, &m_seed.alphabet, &mut w_empty, hay_z.as_bytes(), 0));
Ok(())
});
}

#[test]
fn pike_from_parsed_and_set_byte_bounds_mode_preserve_raw_ill_semantics() {
rt::testing::check(|| {
// Finding 3: pike_from_parsed preserves raw_ill when count + 1 <= PAT_CLASSES.
let p_ill: Pike = pike_from_parsed(&parse_runtime_lossy("\\u{dc80}")?)?;
assert!(!p_ill.prog.raw_bytes && p_ill.alphabet.raw_ill);
let mut w_ill: PikeWork = p_ill.work();
assert!(matches!(find_first_bytes(&p_ill, &mut w_ill, &[0x61, 0x80, 0x62], 0), Some(Span { lo: 1, hi: 2 })));
assert!(matches!(find_first_bytes(&p_ill, &mut w_ill, &[0xc2, 0x80], 0), None));
assert!(matches!(find_first_bytes(&p_ill, &mut w_ill, &[0xc4, 0x80], 0), None));
assert!(matches!(find_first_bytes(&p_ill, &mut w_ill, &[0x81], 0), None));
// Finding 4: non-raw surrogate-only set under raw_ill is dead rather than inverted min > max.
let dead_p: Parsed = parse_runtime_lossy("[^\\x00-\\u{d7ff}\\u{dc80}-\\u{dcff}\\u{e000}-\\u{10ffff}]")?;
assert!(dead_p.sets.len() == 1 && !dead_p.sets[0].ranges.is_empty());
let sb: ByteBounds = set_byte_bounds_mode(&dead_p.sets[0], true);
assert!(sb.dead && sb.min == 0 && sb.max == 0);
let pb: ByteBounds = pf_bounds_mode(&dead_p.parts, &dead_p.sets, dead_p.root, 0, true);
assert!(pb.dead && pb.min == 0 && pb.max == 0);
let dead_m: Matcher = Matcher::from_parsed(&dead_p, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
let mut sc: Scratch = Scratch::new();
assert!(matches!(dead_m.find_bytes_at_scratch(b"a", 0, &mut sc), None));
assert!(matches!(dead_m.find_bytes_at_scratch(&[0xc3, 0xa9], 0, &mut sc), None));
assert!(matches!(dead_m.find_bytes_at_scratch(&[0x80], 0, &mut sc), None));
assert!(matches!(dead_m.find_bytes_at_scratch(&[0xed, 0xa0, 0x80], 0, &mut sc), None));
// Minor 5: raw searches under raw_ill do not start on or alias valid UTF-8 continuation bytes.
let opt_a9: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\u{dca9}?")?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert_eq!(&*pk_spans_fmt(&find_all_bytes_raw(&opt_a9, &[0xc3, 0xa9])), "0-0,2-2");
assert_eq!(&*pk_spans_fmt(&pike_find_all_bytes_raw(&opt_a9, &[0xc3, 0xa9])), "0-0,2-2");
Ok(())
});
}

#[test]
fn pike_captures_all_bytes_validates_backed_up_utf_8_capture_start_in_lossy_countedrun() {
rt::testing::check(|| {
let m: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(.)+")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m.prog.run, Some(_)));
let ill: Vec<Captures> = pike_captures_all_bytes(&m, &[0x61, 0x80]);
assert_eq!(ill.len() as u64, 1);
assert!(matches!(ill[0].group(0), Some((0, 2))));
assert!(matches!(ill[0].group(1), Some((1, 2))));
let valid: Vec<Captures> = pike_captures_all_bytes(&m, &[0xc3, 0xa9]);
assert_eq!(valid.len() as u64, 1);
assert!(matches!(valid[0].group(0), Some((0, 2))));
assert!(matches!(valid[0].group(1), Some((0, 2))));
let tail: Vec<Captures> = pike_captures_all_bytes(&m, &[0xc3, 0xa9, 0x80]);
assert_eq!(tail.len() as u64, 1);
assert!(matches!(tail[0].group(0), Some((0, 3))));
assert!(matches!(tail[0].group(1), Some((2, 3))));
let overlong: Vec<Captures> = pike_captures_all_bytes(&m, &[0xe0, 0x80, 0x80]);
assert_eq!(overlong.len() as u64, 1);
assert!(matches!(overlong[0].group(0), Some((0, 3))));
assert!(matches!(overlong[0].group(1), Some((2, 3))));
let four: Vec<Captures> = pike_captures_all_bytes(&m, &[0xf0, 0x9f, 0x98, 0x80]);
assert_eq!(four.len() as u64, 1);
assert!(matches!(four[0].group(0), Some((0, 4))));
assert!(matches!(four[0].group(1), Some((0, 4))));
Ok(())
});
}

#[test]
fn parse_runtime_lossy_matches_invalid_utf_8_sequences_and_ends_counted_captures_on_the_last_unit() {
rt::testing::check(|| {
// POSIX/AWK surrogate-escape lossy mode (not RE2): invalid bytes step one byte at a time.
let m: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(.)+")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m.prog.run, Some(_)));
assert!(matches_bytes(&m, b"\xff"));
assert!(matches_bytes(&m, b"\xc0\xaf"));
assert!(matches_bytes(&m, b"\xed\xa0\x80"));
assert!(matches_bytes(&m, b"\xf4\x90\x80\x80"));
let mut rng: Rng = rt::rand::seeded(0x5333_3543_4150_5455);
let mut choices_seen: u64 = 0;
for _case in 0u64..160 {
let target: u64 = rng.below(72) + 1;
let mut b: Vec<u8> = Vec::with_capacity((target + 8) as usize);
while (b.len() as u64) < target {
let choice: u64 = rng.below(12);
choices_seen = choices_seen | (1u64 << choice);
if choice == 0 {
rt::push_byte(&mut b, b'a');
} else if choice == 1 {
rt::push_byte(&mut b, b'b');
} else if choice == 2 {
rt::push_bytes(&mut b, "é".as_bytes());
} else if choice == 3 {
rt::push_bytes(&mut b, "😀".as_bytes());
} else if choice == 4 {
rt::push_byte(&mut b, 0x80);
} else if choice == 5 {
rt::push_byte(&mut b, 0xff);
} else if choice == 6 {
b.extend_from_slice(b"\xc0\xaf");
} else if choice == 7 {
b.extend_from_slice(b"\xe0\x80\x80");
} else if choice == 8 {
b.extend_from_slice(b"\xed\xa0\x80");
} else if choice == 9 {
b.extend_from_slice(b"\xf4\x90\x80\x80");
} else if choice == 10 {
rt::push_byte(&mut b, 0xc3);
} else {
b.extend_from_slice(b"\xe2\x82\xac");
}
}
let d = &b[..];
let mut at: u64 = 0;
let mut last: u64 = 0;
while at < d.len() as u64 {
last = at;
let width: u64 = match rt::bytes::utf8_step(d, at) { Ok(v) => v, Err(Malformed { .. }) => 0, };
at += if width == 0 {
1
} else {
width
};
}
let caps: Vec<Captures> = pike_captures_all_bytes(&m, d);
assert_eq!(caps.len() as u64, 1);
assert!(caps[0].group(0) == Some((0, d.len() as u64)));
assert!(caps[0].group(1) == Some((last, d.len() as u64)));
}
assert_eq!(choices_seen, 0x0fff);
Ok(())
});
}

#[test]
fn pike_greedy_non_dotall_accel_truncates_lf_literal_and_caches_line_end() {
rt::testing::check(|| {
let m_nl: Matcher = Matcher::compile("(?m)^.*\\n", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(m_nl.prog.accel_kind, 0);
assert!(matches!(find(&m_nl, "a\n"), Some(Span { lo: 0, hi: 2 })));
assert!(matches!(find(&m_nl, "a\n\n"), Some(Span { lo: 0, hi: 2 })));
assert_eq!(&*pk_spans_fmt(&find_all(&m_nl, "a\n\n")), "0-2,2-3");
let m_cap: Matcher = Matcher::compile("(?m)^(.*)\\n", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(m_cap.prog.accel_kind, 0);
assert!(matches!(m_cap.captures("a\n"), Some(cap) if matches!(cap.get(0), Some(Span { lo: 0, hi: 2 })) && matches!(cap.get(1), Some(Span { lo: 0, hi: 1 }))));
let m_crlf: Matcher = Matcher::compile("(?m)^.*\\r\\n", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_crlf.prog.accel_kind == 4 && m_crlf.prog.accel_len == 1 && m_crlf.prog.accel_lit[0] == 13);
assert!(matches!(find(&m_crlf, "a\r\n"), Some(Span { lo: 0, hi: 3 })));
assert!(matches!(find(&m_crlf, "ab\n"), None));
let m_xnl: Matcher = Matcher::compile("(?m)^.*x\\n", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_xnl.prog.accel_kind == 4 && m_xnl.prog.accel_len == 1 && m_xnl.prog.accel_lit[0] == 120);
assert!(matches!(find(&m_xnl, "ax\n"), Some(Span { lo: 0, hi: 3 })));
assert!(matches!(find(&m_xnl, "ax"), None));
let m_anl: Matcher = Matcher::compile("(?m)^a.*\\n", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(m_anl.prog.accel_kind, 0);
assert!(matches!(find(&m_anl, "a\n"), Some(Span { lo: 0, hi: 2 })));
let m_nlf: Matcher = Matcher::compile("(?m)^.*\\nfoo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(m_nlf.prog.accel_kind, 0);
assert!(matches!(find(&m_nlf, "a\nfoo"), Some(Span { lo: 0, hi: 5 })));
let m_xnlf: Matcher = Matcher::compile("(?m)^.*x\\nfoo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_xnlf.prog.accel_kind == 4 && m_xnlf.prog.accel_len == 1 && m_xnlf.prog.accel_lit[0] == 120);
assert!(matches!(find(&m_xnlf, "ax\nfoo"), Some(Span { lo: 0, hi: 6 })));
let p_nl: Pike = pike_from_parsed(&parse_unicode("^.*\\n")?)?;
let mut w_nl: PikeWork = p_nl.work();
assert_eq!(p_nl.prog.accel_kind, 0);
assert!(matches!(find_first_bytes(&p_nl, &mut w_nl, b"a\n", 0), Some(Span { lo: 0, hi: 2 })));
let p_xnl: Pike = pike_from_parsed(&parse_unicode("^.*x\\n")?)?;
let mut w_xnl: PikeWork = p_xnl.work();
assert!(p_xnl.prog.accel_kind == 4 && p_xnl.prog.accel_len == 1 && p_xnl.prog.accel_lit[0] == 120);
assert!(matches!(find_first_bytes(&p_xnl, &mut w_xnl, b"ax\n", 0), Some(Span { lo: 0, hi: 3 })));
// Multi-line cache refresh across line boundaries.
let m_mlx: Matcher = Matcher::compile("(?m)^.*x$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(m_mlx.prog.accel_kind, 4);
assert!(matches!(find(&m_mlx, "xa\nxa\nx"), Some(Span { lo: 6, hi: 7 })));
// Linear-time scanning on repeated failed literal hits within one line.
let p_lin: Pike = pike_unicode("^.*x$")?;
assert!(p_lin.prog.accel_kind == 4 && p_lin.prog.accel_len == 1 && p_lin.prog.accel_lit[0] == 120);
let mut w_lin: PikeWork = p_lin.work();
let mut xa: Str = Str::with_capacity(100001);
for _i in 0u64..50000 {
xa.push_str("xa");
}
assert!(matches!(find_first_bytes(&p_lin, &mut w_lin, xa.as_bytes(), 0), None));
xa.push_str("x");
assert!(matches!(find_first_bytes(&p_lin, &mut w_lin, xa.as_bytes(), 0), Some(Span { lo: 0, hi: 100001 })));
Ok(())
});
}

#[test]
fn pike_raw_byte_fallback_rejects_strict_unicode_non_empty_x_before_ill_formed_utf_8() {
rt::testing::check(|| {
let a64: Str = Str::lit("0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_!");
let m: Matcher = Matcher::from_parsed(&parse_runtime(&rt::text(&[&a64, &"(?!b)"]))?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m.prog.raw_bytes && !m.prog.raw_ill && !m.prog.byte_mode);
let mut h_ff: Vec<u8> = Vec::new();
rt::push_bytes(&mut h_ff, a64.as_bytes());
rt::push_byte(&mut h_ff, 0xff);
let mut h_trunc: Vec<u8> = Vec::new();
rt::push_bytes(&mut h_trunc, a64.as_bytes());
rt::push_byte(&mut h_trunc, 0xc3);
let mut h_b: Vec<u8> = Vec::new();
rt::push_bytes(&mut h_b, a64.as_bytes());
rt::push_byte(&mut h_b, 98);
let mut h_c: Vec<u8> = Vec::new();
rt::push_bytes(&mut h_c, a64.as_bytes());
rt::push_byte(&mut h_c, 99);
let mut h_utf8: Vec<u8> = Vec::new();
rt::push_bytes(&mut h_utf8, a64.as_bytes());
rt::push_bytes(&mut h_utf8, "é".as_bytes());
assert!(!is_match_bytes(&m, &h_ff));
assert!(matches!(find_bytes(&m, &h_ff), None));
assert!(matches!(find_bytes(&m, &h_trunc), None));
assert!(matches!(find_bytes(&m, &h_b), None));
assert!(matches!(find_bytes(&m, a64.as_bytes()), Some(Span { lo: 0, hi: 64 })));
assert!(matches!(find_bytes(&m, &h_c), Some(Span { lo: 0, hi: 64 })));
assert!(matches!(find_bytes(&m, &h_utf8), Some(Span { lo: 0, hi: 64 })));
let p: Pike = pike_from_parsed(&parse_runtime(&rt::text(&[&a64, &"(?!b)"]))?)?;
let mut w: PikeWork = p.work();
assert!(matches!(find_first_bytes(&p, &mut w, &h_ff, 0), None));
assert!(matches!(find_first_bytes(&p, &mut w, &h_c, 0), Some(Span { lo: 0, hi: 64 })));
// Empty negative lookahead and possessive repeat still accept before ill-formed UTF-8.
let m_emp: Matcher = Matcher::from_parsed(&parse_runtime(&rt::text(&[&a64, &"(?![^\\x00-\\U0010FFFF])"]))?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_emp.prog.raw_bytes);
assert!(matches!(find_bytes(&m_emp, &h_ff), Some(Span { lo: 0, hi: 64 })));
let p_pos: Pike = pike_from_parsed(&parse_unicode(&rt::text(&[&a64, &"z++"]))?)?;
let mut w_pos: PikeWork = p_pos.work();
let mut h_zff: Vec<u8> = Vec::new();
rt::push_bytes(&mut h_zff, a64.as_bytes());
rt::push_byte(&mut h_zff, 122);
rt::push_byte(&mut h_zff, 0xff);
assert!(matches!(find_first_bytes(&p_pos, &mut w_pos, &h_zff, 0), Some(Span { lo: 0, hi: 65 })));
// Byte mode accepts raw 0xFF after (?!b).
let m_byte: Matcher = Matcher::from_parsed(&parse_runtime_bytes(&rt::text(&[&a64, &"(?!b)"]))?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_bytes(&m_byte, &h_ff), Some(Span { lo: 0, hi: 64 })));
Ok(())
});
}

#[test]
fn byte_mode_x_accepts_raw_invalid_utf_8_across_dfa_compiled_pike_raw_pike_and_pcre() {
rt::testing::check(|| {
let a_ff: &[u8] = b"a\xff";
let a_fe: &[u8] = b"a\xfe";
let a_trunc: &[u8] = b"a\xc3";
let a_cont: &[u8] = b"a\x80";
let a_utf8: &[u8] = b"a\xc3\xa9";
let a_y_dia: &[u8] = b"a\xc3\xbf";
let ff: &[u8] = b"\xff";
// Small-pattern DFA (`Matcher`, compiled `pat_lower`) in byte mode (`unicode: false` and `(?-u)`).
let dfa_rt: Matcher = Matcher::compile("a(?!b)", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let dfa_cb: Matcher = Matcher::compile("a(?!b)", CompileOptions { unicode: false, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let dfa_inline: Matcher = Matcher::compile("(?-u)a(?!b)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!dfa_rt.use_pike && !dfa_rt.prog.raw_bytes && dfa_rt.prog.byte_mode);
assert!(!dfa_cb.use_pike && !dfa_cb.prog.raw_bytes && dfa_cb.prog.byte_mode);
assert!(!dfa_inline.use_pike && !dfa_inline.prog.raw_bytes && dfa_inline.prog.byte_mode);
for m in [dfa_rt, dfa_cb, dfa_inline].iter() {
assert!(is_match_bytes(m, a_ff) && matches!(find_bytes(m, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(is_match_bytes(m, a_fe) && matches!(find_bytes(m, a_fe), Some(Span { lo: 0, hi: 1 })));
assert!(is_match_bytes(m, a_trunc) && is_match_bytes(m, a_cont) && is_match_bytes(m, a_utf8));
assert!(!is_match_bytes(m, b"ab") && matches!(find_bytes(m, b"ab"), None));
assert!(is_match_bytes(m, b"a") && matches!(find_bytes(m, b"a"), Some(Span { lo: 0, hi: 1 })));
assert!(is_match_bytes(m, b"ac") && matches!(find_bytes(m, b"ac"), Some(Span { lo: 0, hi: 1 })));
}
// Anchored, multi-byte-lead, range-skip, standalone empty, EOF-chained, and word-boundary (`pat_lower_wb`) DFAs.
assert!(is_match_bytes(&Matcher::compile("^a(?!b)", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?, a_ff));
assert!(is_match_bytes(&Matcher::compile("aa(?!b)", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?, b"aa\xff"));
assert!(is_match_bytes(&Matcher::compile("[ax](?!b)", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?, b"zza\xff"));
let m_bare: Matcher = Matcher::compile("(?!b)", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(is_match_bytes(&m_bare, ff) && matches!(find_bytes(&m_bare, ff), Some(Span { lo: 0, hi: 0 })));
assert!(!is_match_bytes(&Matcher::compile("a(?!b)$", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?, a_ff));
let m_wrap: Matcher = Matcher::compile("a(?!b)", CompileOptions { unicode: false, word: true, budget: BudgetMode::Runtime, ucp: false, longest: false, dialect: Dialect::Default })?;
assert!(!m_wrap.use_pike);
assert!(matches!(find_bytes(&m_wrap, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_bytes(&m_wrap, b"\xffa\xff"), Some(Span { lo: 1, hi: 2 })));
assert!(matches!(find_bytes(&m_wrap, b"ab"), None));
assert!(matches!(find_bytes(&Matcher::compile("\\ba(?!b)\\b", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_bytes(&Matcher::compile("a(?!b)\\B", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?, a_ff), None));
assert!(matches!(find_bytes(&Matcher::compile("!(?!b)\\B", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?, b"!\xff"), Some(Span { lo: 0, hi: 1 })));
// Small compiled Pike (`PikeOp.Ahead`, non-raw-byte): standalone and forced-Pike `Matcher`.
let p_rt: Pike = pike_from_parsed(&parse_runtime_bytes("a(?!b)")?)?;
let p_inline: Pike = pike_unicode("(?-u)a(?!b)")?;
assert!(!p_rt.prog.raw_bytes && !p_inline.prog.raw_bytes);
let mut w_rt: PikeWork = p_rt.work();
let mut w_inline: PikeWork = p_inline.work();
assert!(matches!(find_first_bytes(&p_rt, &mut w_rt, a_ff, 0), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_first_bytes(&p_rt, &mut w_rt, b"ab", 0), None));
assert!(matches!(find_first_bytes(&p_rt, &mut w_rt, b"a", 0), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_first_bytes(&p_inline, &mut w_inline, a_ff, 0), Some(Span { lo: 0, hi: 1 })));
let m_pike: Matcher = Matcher::compile("a+?(?!b)", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_pike.use_pike && !m_pike.prog.raw_bytes);
assert!(is_match_bytes(&m_pike, a_ff) && matches!(find_bytes(&m_pike, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&m_pike, b"ab"));
assert!(matches!(find_bytes(&m_pike, b"a"), Some(Span { lo: 0, hi: 1 })));
// Large pattern raw Pike (`PikeOp.RawNot`, `prog.raw_bytes == true`) for both `Matcher` and `Pike`.
let a64: Str = Str::lit("0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_!");
let mut h_ff: Vec<u8> = Vec::new();
rt::push_bytes(&mut h_ff, a64.as_bytes());
rt::push_byte(&mut h_ff, 0xff);
let mut h_b: Vec<u8> = Vec::new();
rt::push_bytes(&mut h_b, a64.as_bytes());
rt::push_byte(&mut h_b, 98);
let p_big: Pike = pike_from_parsed(&parse_runtime_bytes(&rt::text(&[&a64, &"(?!b)"]))?)?;
let m_big: Matcher = Matcher::compile(&rt::text(&[&a64, &"(?!b)"]), CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(p_big.prog.raw_bytes && m_big.prog.raw_bytes && m_big.use_pike);
let mut w_big: PikeWork = p_big.work();
assert!(matches!(find_first_bytes(&p_big, &mut w_big, &h_ff, 0), Some(Span { lo: 0, hi: 64 })));
assert!(is_match_bytes(&m_big, &h_ff) && matches!(find_bytes(&m_big, &h_ff), Some(Span { lo: 0, hi: 64 })));
assert!(!is_match_bytes(&m_big, &h_b));
assert!(matches!(find_bytes(&m_big, &h_b), None));
assert!(matches!(find_first_bytes(&p_big, &mut w_big, &h_b, 0), None));
// Character-class and raw-byte negative lookaheads in byte mode.
let m_cls: Matcher = Matcher::compile("a(?![a-z])", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let p_cls: Pike = pike_from_parsed(&parse_runtime_bytes("a(?![a-z])")?)?;
let mut w_cls: PikeWork = p_cls.work();
assert!(!m_cls.prog.raw_bytes && !p_cls.prog.raw_bytes);
assert!(is_match_bytes(&m_cls, a_ff) && matches!(find_first_bytes(&p_cls, &mut w_cls, a_ff, 0), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&m_cls, b"az") && matches!(find_first_bytes(&p_cls, &mut w_cls, b"az", 0), None));
assert!(is_match_bytes(&m_cls, b"a") && matches!(find_first_bytes(&p_cls, &mut w_cls, b"a", 0), Some(Span { lo: 0, hi: 1 })));
let m_ff: Matcher = Matcher::compile("a(?!\\xff)", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let p_ff: Pike = pike_from_parsed(&parse_runtime_bytes("a(?!\\xff)")?)?;
let mut w_ff: PikeWork = p_ff.work();
assert!(m_ff.prog.raw_bytes && p_ff.prog.raw_bytes);
assert!(!is_match_bytes(&m_ff, a_ff) && matches!(find_first_bytes(&p_ff, &mut w_ff, a_ff, 0), None));
assert!(matches!(find_bytes(&m_ff, a_fe), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_first_bytes(&p_ff, &mut w_ff, a_fe, 0), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_bytes(&m_ff, b"a"), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_bytes(&m_ff, a_y_dia), Some(Span { lo: 0, hi: 1 })));
let m_nb: Matcher = Matcher::compile("a(?![^b])", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(!is_match_bytes(&m_nb, a_ff));
assert!(matches!(find_bytes(&m_nb, b"ab"), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_bytes(&m_nb, b"a"), Some(Span { lo: 0, hi: 1 })));
// PCRE byte mode matches the same contract for positive/negative lookahead and lookbehind.
let pc_neg: PcreMatcher = compile_pcre("(?-u)a(?!b)")?;
assert!(matches!(pc_neg.find(a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(pc_neg.find(b"ab"), None));
assert!(matches!(pc_neg.find(b"a"), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(compile_pcre("(?-u)a(?![a-z])")?.find(a_ff), Some(Span { lo: 0, hi: 1 })));
let pc_ff: PcreMatcher = compile_pcre("(?-u)a(?!\\xff)")?;
assert!(matches!(pc_ff.find(a_ff), None));
assert!(matches!(pc_ff.find(a_fe), Some(Span { lo: 0, hi: 1 })));
let pc_pos: PcreMatcher = compile_pcre("(?-u)a(?=b)")?;
assert!(matches!(pc_pos.find(a_ff), None) && matches!(pc_pos.find(b"a"), None));
assert!(matches!(pc_pos.find(b"ab"), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(compile_pcre("(?-u)a(?=\\xff)")?.find(a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(compile_pcre("(?-u)(?<!b)a")?.find(b"\xffa"), Some(Span { lo: 1, hi: 2 })));
assert!(matches!(compile_pcre("(?-u)(?<!\\xff)a")?.find(b"\xffa"), None));
assert!(matches!(compile_pcre("(?-u)(?<!\\xff)a")?.find(b"\xfea"), Some(Span { lo: 1, hi: 2 })));
// Unicode mode (including restoring `(?u)` after `(?-u)`) stays unchanged: rejects raw 0xFF.
let u_dfa: Matcher = Matcher::compile("a(?!b)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let u_cls: Matcher = Matcher::compile("a(?![a-z])", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let u_wb: Matcher = Matcher::compile("a(?!b)", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let u_pike_m: Matcher = Matcher::compile("a+?(?!b)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let u_restore: Matcher = Matcher::compile("(?-u)a(?u)(?!b)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!is_match_bytes(&u_dfa, a_ff) && matches!(find_bytes(&u_dfa, a_ff), None));
assert!(matches!(find_bytes(&u_dfa, b"a"), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&u_cls, a_ff));
assert!(!is_match_bytes(&u_wb, a_ff));
assert!(!is_match_bytes(&u_pike_m, a_ff));
assert!(!is_match_bytes(&u_restore, a_ff));
let p_uni: Pike = pike_unicode("a(?!b)")?;
let mut w_uni: PikeWork = p_uni.work();
assert!(matches!(find_first_bytes(&p_uni, &mut w_uni, a_ff, 0), None));
assert!(matches!(find_first_bytes(&p_uni, &mut w_uni, b"a", 0), Some(Span { lo: 0, hi: 1 })));
Ok(())
});
}

#[test]
fn scoped_and_re_toggled_u_flags_apply_per_x_node_across_dfa_and_pike() {
rt::testing::check(|| {
let a_ff: &[u8] = b"a\xff";
let c_ff: &[u8] = b"c\xff";
// DFA paths: each Part.Not carries its own unicode flag, not whole-pattern byte_mode.
let d_scoped: Matcher = Matcher::compile("(?-u:a(?!b))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!d_scoped.prog.byte_mode && !d_scoped.prog.raw_bytes && !d_scoped.use_pike);
assert!(is_match_bytes(&d_scoped, a_ff) && matches!(find_bytes(&d_scoped, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&d_scoped, b"ab") && matches!(find_bytes(&d_scoped, b"ab"), None));
assert!(is_match_bytes(&d_scoped, b"a") && matches!(find_bytes(&d_scoped, b"a"), Some(Span { lo: 0, hi: 1 })));
let d_retoggled: Matcher = Matcher::compile("(?-u)a(?!b)(?u)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(d_retoggled.prog.byte_mode);
assert!(!d_retoggled.prog.raw_bytes);
assert!(!d_retoggled.use_pike);
assert!(is_match_bytes(&d_retoggled, a_ff) && matches!(find_bytes(&d_retoggled, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&d_retoggled, b"ab") && matches!(find_bytes(&d_retoggled, b"ab"), None));
let d_scoped_u: Matcher = Matcher::compile("(?u:a(?!b))", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(d_scoped_u.prog.byte_mode && !d_scoped_u.prog.raw_bytes && !d_scoped_u.use_pike);
assert!(!is_match_bytes(&d_scoped_u, a_ff) && matches!(find_bytes(&d_scoped_u, a_ff), None));
assert!(!is_match_bytes(&d_scoped_u, b"ab") && matches!(find_bytes(&d_scoped_u, b"ab"), None));
assert!(is_match_bytes(&d_scoped_u, b"a") && matches!(find_bytes(&d_scoped_u, b"a"), Some(Span { lo: 0, hi: 1 })));
let d_wrap_u: Matcher = Matcher::compile("(?-u)(?u:a(?!b))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(d_wrap_u.prog.byte_mode && !d_wrap_u.prog.raw_bytes && !d_wrap_u.use_pike);
assert!(!is_match_bytes(&d_wrap_u, a_ff) && matches!(find_bytes(&d_wrap_u, a_ff), None));
assert!(is_match_bytes(&d_wrap_u, b"a") && matches!(find_bytes(&d_wrap_u, b"a"), Some(Span { lo: 0, hi: 1 })));
let d_trail_u: Matcher = Matcher::compile("a(?!b)(?-u)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!d_trail_u.prog.byte_mode);
assert!(!d_trail_u.prog.raw_bytes);
assert!(!d_trail_u.use_pike);
assert!(!is_match_bytes(&d_trail_u, a_ff) && matches!(find_bytes(&d_trail_u, a_ff), None));
assert!(is_match_bytes(&d_trail_u, b"a") && matches!(find_bytes(&d_trail_u, b"a"), Some(Span { lo: 0, hi: 1 })));
let d_inner_u: Matcher = Matcher::compile("a(?!(?-u)b)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!d_inner_u.prog.byte_mode && !d_inner_u.prog.raw_bytes && !d_inner_u.use_pike);
assert!(is_match_bytes(&d_inner_u, a_ff) && matches!(find_bytes(&d_inner_u, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&d_inner_u, b"ab") && matches!(find_bytes(&d_inner_u, b"ab"), None));
let d_mixed: Matcher = Matcher::compile("(?:a(?!b))|(?:(?-u:c(?!d)))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!d_mixed.prog.byte_mode && !d_mixed.prog.raw_bytes && !d_mixed.use_pike);
assert!(!is_match_bytes(&d_mixed, a_ff) && matches!(find_bytes(&d_mixed, a_ff), None));
assert!(is_match_bytes(&d_mixed, c_ff) && matches!(find_bytes(&d_mixed, c_ff), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&d_mixed, b"cd") && matches!(find_bytes(&d_mixed, b"cd"), None));
assert!(is_match_bytes(&d_mixed, b"a") && matches!(find_bytes(&d_mixed, b"a"), Some(Span { lo: 0, hi: 1 })));
// Word-boundary DFA (pat_lower_wb) applies the same per-node flag in each lane.
let wb_scoped: Matcher = Matcher::compile("\\b(?-u:a(?!b))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!wb_scoped.use_pike && !wb_scoped.prog.byte_mode && !wb_scoped.prog.raw_bytes);
assert!(is_match_bytes(&wb_scoped, a_ff) && matches!(find_bytes(&wb_scoped, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&wb_scoped, b"ab") && matches!(find_bytes(&wb_scoped, b"ab"), None));
let wb_trail: Matcher = Matcher::compile("\\ba(?!b)(?-u)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!wb_trail.use_pike);
assert!(!wb_trail.prog.byte_mode);
assert!(!wb_trail.prog.raw_bytes);
assert!(!is_match_bytes(&wb_trail, a_ff) && matches!(find_bytes(&wb_trail, a_ff), None));
assert!(is_match_bytes(&wb_trail, b"a") && matches!(find_bytes(&wb_trail, b"a"), Some(Span { lo: 0, hi: 1 })));
let wb_scoped_u: Matcher = Matcher::compile("\\b(?u:a(?!b))", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(!wb_scoped_u.use_pike && wb_scoped_u.prog.byte_mode && !wb_scoped_u.prog.raw_bytes);
assert!(!is_match_bytes(&wb_scoped_u, a_ff) && matches!(find_bytes(&wb_scoped_u, a_ff), None));
assert!(is_match_bytes(&wb_scoped_u, b"a") && matches!(find_bytes(&wb_scoped_u, b"a"), Some(Span { lo: 0, hi: 1 })));
// Compiled Pike (pike_lower) and forced-Pike Matcher.
let p_scoped: Pike = pike_unicode("(?-u:a(?!b))")?;
assert!(!p_scoped.prog.byte_mode && !p_scoped.prog.raw_bytes);
let mut w_scoped: PikeWork = p_scoped.work();
assert!(matches!(find_first_bytes(&p_scoped, &mut w_scoped, a_ff, 0), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_first_bytes(&p_scoped, &mut w_scoped, b"ab", 0), None));
let p_retoggled: Pike = pike_unicode("(?-u)a(?!b)(?u)")?;
assert!(p_retoggled.prog.byte_mode);
assert!(!p_retoggled.prog.raw_bytes);
let mut w_retoggled: PikeWork = p_retoggled.work();
assert!(matches!(find_first_bytes(&p_retoggled, &mut w_retoggled, a_ff, 0), Some(Span { lo: 0, hi: 1 })));
let p_scoped_u: Pike = pike_from_parsed(&parse_runtime_bytes("(?u:a(?!b))")?)?;
assert!(p_scoped_u.prog.byte_mode && !p_scoped_u.prog.raw_bytes);
let mut w_scoped_u: PikeWork = p_scoped_u.work();
assert!(matches!(find_first_bytes(&p_scoped_u, &mut w_scoped_u, a_ff, 0), None));
assert!(matches!(find_first_bytes(&p_scoped_u, &mut w_scoped_u, b"a", 0), Some(Span { lo: 0, hi: 1 })));
let p_trail_u: Pike = pike_unicode("a(?!b)(?-u)")?;
assert!(!p_trail_u.prog.byte_mode);
assert!(!p_trail_u.prog.raw_bytes);
let mut w_trail_u: PikeWork = p_trail_u.work();
assert!(matches!(find_first_bytes(&p_trail_u, &mut w_trail_u, a_ff, 0), None));
assert!(matches!(find_first_bytes(&p_trail_u, &mut w_trail_u, b"a", 0), Some(Span { lo: 0, hi: 1 })));
let m_pike_scoped: Matcher = Matcher::compile("(?-u:a+?(?!b))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_pike_scoped.use_pike && !m_pike_scoped.prog.raw_bytes && !m_pike_scoped.prog.byte_mode);
assert!(is_match_bytes(&m_pike_scoped, a_ff) && matches!(find_bytes(&m_pike_scoped, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&m_pike_scoped, b"ab") && matches!(find_bytes(&m_pike_scoped, b"ab"), None));
assert!(is_match_bytes(&m_pike_scoped, b"a") && matches!(find_bytes(&m_pike_scoped, b"a"), Some(Span { lo: 0, hi: 1 })));
let m_pike_trail: Matcher = Matcher::compile("a+?(?!b)(?-u)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_pike_trail.use_pike);
assert!(!m_pike_trail.prog.raw_bytes);
assert!(!m_pike_trail.prog.byte_mode);
assert!(!is_match_bytes(&m_pike_trail, a_ff) && matches!(find_bytes(&m_pike_trail, a_ff), None));
assert!(!is_match_bytes(&m_pike_trail, b"ab") && matches!(find_bytes(&m_pike_trail, b"ab"), None));
assert!(is_match_bytes(&m_pike_trail, b"a") && matches!(find_bytes(&m_pike_trail, b"a"), Some(Span { lo: 0, hi: 1 })));
let m_pike_scoped_u: Matcher = Matcher::compile("(?u:a+?(?!b))", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_pike_scoped_u.use_pike && m_pike_scoped_u.prog.byte_mode && !m_pike_scoped_u.prog.raw_bytes);
assert!(!is_match_bytes(&m_pike_scoped_u, a_ff) && matches!(find_bytes(&m_pike_scoped_u, a_ff), None));
assert!(!is_match_bytes(&m_pike_scoped_u, b"ab") && matches!(find_bytes(&m_pike_scoped_u, b"ab"), None));
assert!(is_match_bytes(&m_pike_scoped_u, b"a") && matches!(find_bytes(&m_pike_scoped_u, b"a"), Some(Span { lo: 0, hi: 1 })));
// Large raw Pike (pike_lower_raw, PikeOp.RawNot) for scoped and re-toggled u flags.
let a64: Str = Str::lit("0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_!");
let mut h_ff: Vec<u8> = Vec::new();
rt::push_bytes(&mut h_ff, a64.as_bytes());
rt::push_byte(&mut h_ff, 0xff);
let mut h_b: Vec<u8> = Vec::new();
rt::push_bytes(&mut h_b, a64.as_bytes());
rt::push_byte(&mut h_b, 98);
let m_raw_scoped: Matcher = Matcher::compile(&rt::text(&[&a64, &"(?-u:(?!b))"]), CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_raw_scoped.prog.raw_bytes && m_raw_scoped.use_pike && !m_raw_scoped.prog.byte_mode);
assert!(is_match_bytes(&m_raw_scoped, &h_ff) && matches!(find_bytes(&m_raw_scoped, &h_ff), Some(Span { lo: 0, hi: 64 })));
assert!(!is_match_bytes(&m_raw_scoped, &h_b) && matches!(find_bytes(&m_raw_scoped, &h_b), None));
let m_raw_trail: Matcher = Matcher::compile(&rt::text(&[&a64, &"(?!b)(?-u)"]), CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_raw_trail.prog.raw_bytes);
assert!(m_raw_trail.use_pike);
assert!(!m_raw_trail.prog.byte_mode);
assert!(!is_match_bytes(&m_raw_trail, &h_ff) && matches!(find_bytes(&m_raw_trail, &h_ff), None));
assert!(matches!(find_bytes(&m_raw_trail, a64.as_bytes()), Some(Span { lo: 0, hi: 64 })));
let m_raw_u: Matcher = Matcher::compile(&rt::text(&[&a64, &"(?u:(?!b))"]), CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_raw_u.prog.raw_bytes && m_raw_u.use_pike && m_raw_u.prog.byte_mode);
assert!(!is_match_bytes(&m_raw_u, &h_ff) && matches!(find_bytes(&m_raw_u, &h_ff), None));
assert!(matches!(find_bytes(&m_raw_u, a64.as_bytes()), Some(Span { lo: 0, hi: 64 })));
// A Unicode-mode symbol inside a byte-mode pattern stays Unicode-mode.
let d_byte_inner_u: Matcher = Matcher::compile("a(?!(?u)b)", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(!d_byte_inner_u.use_pike && d_byte_inner_u.prog.byte_mode && !d_byte_inner_u.prog.raw_bytes);
assert!(!is_match_bytes(&d_byte_inner_u, a_ff) && matches!(find_bytes(&d_byte_inner_u, a_ff), None));
assert!(is_match_bytes(&d_byte_inner_u, b"a") && matches!(find_bytes(&d_byte_inner_u, b"a"), Some(Span { lo: 0, hi: 1 })));
// Standalone assertions: unanchored `(?!b)` matches EOF at offset 1 on `b"b"`, and `^` pins offset 0.
let s_not_u: Matcher = Matcher::compile("(?-u:(?!b))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!s_not_u.use_pike && !s_not_u.prog.raw_bytes && !s_not_u.prog.byte_mode);
assert!(is_match_bytes(&s_not_u, b"\xff") && matches!(find_bytes(&s_not_u, b"\xff"), Some(Span { lo: 0, hi: 0 })));
assert!(matches!(find_bytes(&s_not_u, b"b"), Some(Span { lo: 1, hi: 1 })));
let s_not_u_anc: Matcher = Matcher::compile("^(?-u:(?!b))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!s_not_u_anc.use_pike && !s_not_u_anc.prog.raw_bytes && !s_not_u_anc.prog.byte_mode);
assert!(is_match_bytes(&s_not_u_anc, b"\xff") && matches!(find_bytes(&s_not_u_anc, b"\xff"), Some(Span { lo: 0, hi: 0 })));
assert!(!is_match_bytes(&s_not_u_anc, b"b") && matches!(find_bytes(&s_not_u_anc, b"b"), None));
let s_not_u_true: Matcher = Matcher::compile("(?u:(?!b))", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(!s_not_u_true.use_pike && !s_not_u_true.prog.raw_bytes && s_not_u_true.prog.byte_mode);
assert!(!matches!(find_bytes(&s_not_u_true, b"\xff"), Some(Span { lo: 0, hi: 0 })));
assert!(is_match_bytes(&s_not_u_true, b"") && matches!(find_bytes(&s_not_u_true, b""), Some(Span { lo: 0, hi: 0 })));
let s_not_u_true_anc: Matcher = Matcher::compile("^(?u:(?!b))", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(!s_not_u_true_anc.use_pike && !s_not_u_true_anc.prog.raw_bytes && s_not_u_true_anc.prog.byte_mode);
assert!(!is_match_bytes(&s_not_u_true_anc, b"\xff") && matches!(find_bytes(&s_not_u_true_anc, b"\xff"), None));
assert!(is_match_bytes(&s_not_u_true_anc, b"") && matches!(find_bytes(&s_not_u_true_anc, b""), Some(Span { lo: 0, hi: 0 })));
assert!(!is_match_bytes(&s_not_u_true_anc, b"b") && matches!(find_bytes(&s_not_u_true_anc, b"b"), None));
Ok(())
});
}

#[test]
fn x_keeps_the_inner_symbol_unicode_flag_across_nested_groups_and_trailing_flags() {
rt::testing::check(|| {
let a_ff: &[u8] = b"a\xff";
// a(?!(?-u:b)) (default): byte-mode inner symbol accepts a raw 0xFF after 'a'.
let d_nested_b: Matcher = Matcher::compile("a(?!(?-u:b))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!d_nested_b.use_pike && !d_nested_b.prog.raw_bytes && !d_nested_b.prog.byte_mode);
assert!(is_match_bytes(&d_nested_b, a_ff) && matches!(find_bytes(&d_nested_b, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&d_nested_b, b"ab") && matches!(find_bytes(&d_nested_b, b"ab"), None));
assert!(is_match_bytes(&d_nested_b, b"a") && matches!(find_bytes(&d_nested_b, b"a"), Some(Span { lo: 0, hi: 1 })));
let p_nested_b: Pike = pike_unicode("a(?!(?-u:b))")?;
assert!(!p_nested_b.prog.raw_bytes && !p_nested_b.prog.byte_mode);
let mut w_nested_b: PikeWork = p_nested_b.work();
assert!(matches!(find_first_bytes(&p_nested_b, &mut w_nested_b, a_ff, 0), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_first_bytes(&p_nested_b, &mut w_nested_b, b"ab", 0), None));
assert!(matches!(find_first_bytes(&p_nested_b, &mut w_nested_b, b"a", 0), Some(Span { lo: 0, hi: 1 })));
// a(?!(?-u:\d)) (default): the byte-mode digit class still rejects ASCII '5'.
let d_nested_digit: Matcher = Matcher::compile("a(?!(?-u:\\d))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!d_nested_digit.use_pike && !d_nested_digit.prog.raw_bytes && !d_nested_digit.prog.byte_mode);
assert!(is_match_bytes(&d_nested_digit, a_ff) && matches!(find_bytes(&d_nested_digit, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&d_nested_digit, b"a5") && matches!(find_bytes(&d_nested_digit, b"a5"), None));
assert!(is_match_bytes(&d_nested_digit, b"a") && matches!(find_bytes(&d_nested_digit, b"a"), Some(Span { lo: 0, hi: 1 })));
let p_nested_digit: Pike = pike_unicode("a(?!(?-u:\\d))")?;
assert!(!p_nested_digit.prog.raw_bytes && !p_nested_digit.prog.byte_mode);
let mut w_nested_digit: PikeWork = p_nested_digit.work();
assert!(matches!(find_first_bytes(&p_nested_digit, &mut w_nested_digit, a_ff, 0), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_first_bytes(&p_nested_digit, &mut w_nested_digit, b"a5", 0), None));
assert!(matches!(find_first_bytes(&p_nested_digit, &mut w_nested_digit, b"a", 0), Some(Span { lo: 0, hi: 1 })));
// a(?!(?:(?-u:b))) (default, double-nested transparent group): inner byte flag survives.
let d_double: Matcher = Matcher::compile("a(?!(?:(?-u:b)))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!d_double.use_pike && !d_double.prog.raw_bytes && !d_double.prog.byte_mode);
assert!(is_match_bytes(&d_double, a_ff) && matches!(find_bytes(&d_double, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&d_double, b"ab") && matches!(find_bytes(&d_double, b"ab"), None));
let p_double: Pike = pike_unicode("a(?!(?:(?-u:b)))")?;
assert!(!p_double.prog.raw_bytes && !p_double.prog.byte_mode);
let mut w_double: PikeWork = p_double.work();
assert!(matches!(find_first_bytes(&p_double, &mut w_double, a_ff, 0), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_first_bytes(&p_double, &mut w_double, b"ab", 0), None));
// a(?!(?-u:(?u:b))) (default, flip then flip back): inner Unicode flag wins.
let d_flip_back: Matcher = Matcher::compile("a(?!(?-u:(?u:b)))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!d_flip_back.use_pike && !d_flip_back.prog.raw_bytes && !d_flip_back.prog.byte_mode);
assert!(!is_match_bytes(&d_flip_back, a_ff) && matches!(find_bytes(&d_flip_back, a_ff), None));
assert!(is_match_bytes(&d_flip_back, b"a") && matches!(find_bytes(&d_flip_back, b"a"), Some(Span { lo: 0, hi: 1 })));
let p_flip_back: Pike = pike_unicode("a(?!(?-u:(?u:b)))")?;
assert!(!p_flip_back.prog.raw_bytes && !p_flip_back.prog.byte_mode);
let mut w_flip_back: PikeWork = p_flip_back.work();
assert!(matches!(find_first_bytes(&p_flip_back, &mut w_flip_back, a_ff, 0), None));
assert!(matches!(find_first_bytes(&p_flip_back, &mut w_flip_back, b"a", 0), Some(Span { lo: 0, hi: 1 })));
// a(?!(?-u:b)(?u)) (default, nested scoped group plus trailing inline flag).
let d_scoped_trail: Matcher = Matcher::compile("a(?!(?-u:b)(?u))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!d_scoped_trail.use_pike && !d_scoped_trail.prog.raw_bytes && !d_scoped_trail.prog.byte_mode);
assert!(is_match_bytes(&d_scoped_trail, a_ff) && matches!(find_bytes(&d_scoped_trail, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&d_scoped_trail, b"ab") && matches!(find_bytes(&d_scoped_trail, b"ab"), None));
let p_scoped_trail: Pike = pike_unicode("a(?!(?-u:b)(?u))")?;
assert!(!p_scoped_trail.prog.raw_bytes && !p_scoped_trail.prog.byte_mode);
let mut w_scoped_trail: PikeWork = p_scoped_trail.work();
assert!(matches!(find_first_bytes(&p_scoped_trail, &mut w_scoped_trail, a_ff, 0), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_first_bytes(&p_scoped_trail, &mut w_scoped_trail, b"ab", 0), None));
// a(?!(?u:b)) (byte-starting pattern): scoped Unicode symbol still rejects raw 0xFF.
let d_byte_scoped_u: Matcher = Matcher::compile("a(?!(?u:b))", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(!d_byte_scoped_u.use_pike && !d_byte_scoped_u.prog.raw_bytes && d_byte_scoped_u.prog.byte_mode);
assert!(!is_match_bytes(&d_byte_scoped_u, a_ff) && matches!(find_bytes(&d_byte_scoped_u, a_ff), None));
assert!(is_match_bytes(&d_byte_scoped_u, b"a") && matches!(find_bytes(&d_byte_scoped_u, b"a"), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&d_byte_scoped_u, b"ab") && matches!(find_bytes(&d_byte_scoped_u, b"ab"), None));
let p_byte_scoped_u: Pike = pike_from_parsed(&parse_runtime_bytes("a(?!(?u:b))")?)?;
assert!(!p_byte_scoped_u.prog.raw_bytes && p_byte_scoped_u.prog.byte_mode);
let mut w_byte_scoped_u: PikeWork = p_byte_scoped_u.work();
assert!(matches!(find_first_bytes(&p_byte_scoped_u, &mut w_byte_scoped_u, a_ff, 0), None));
assert!(matches!(find_first_bytes(&p_byte_scoped_u, &mut w_byte_scoped_u, b"a", 0), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_first_bytes(&p_byte_scoped_u, &mut w_byte_scoped_u, b"ab", 0), None));
// a(?!b(?-u)) (default, trailing inline flag): assertion keeps the inner true Unicode flag.
let d_trail_flag: Matcher = Matcher::compile("a(?!b(?-u))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!d_trail_flag.use_pike && !d_trail_flag.prog.raw_bytes && !d_trail_flag.prog.byte_mode);
assert!(!is_match_bytes(&d_trail_flag, a_ff) && matches!(find_bytes(&d_trail_flag, a_ff), None));
assert!(is_match_bytes(&d_trail_flag, b"a") && matches!(find_bytes(&d_trail_flag, b"a"), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&d_trail_flag, b"ab") && matches!(find_bytes(&d_trail_flag, b"ab"), None));
let p_trail_flag: Pike = pike_unicode("a(?!b(?-u))")?;
assert!(!p_trail_flag.prog.raw_bytes && !p_trail_flag.prog.byte_mode);
let mut w_trail_flag: PikeWork = p_trail_flag.work();
assert!(matches!(find_first_bytes(&p_trail_flag, &mut w_trail_flag, a_ff, 0), None));
assert!(matches!(find_first_bytes(&p_trail_flag, &mut w_trail_flag, b"a", 0), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_first_bytes(&p_trail_flag, &mut w_trail_flag, b"ab", 0), None));
let m_wb_trail: Matcher = Matcher::compile("\\ba(?!b(?-u))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!m_wb_trail.use_pike && !m_wb_trail.prog.raw_bytes && !m_wb_trail.prog.byte_mode);
assert!(!is_match_bytes(&m_wb_trail, a_ff) && matches!(find_bytes(&m_wb_trail, a_ff), None));
assert!(is_match_bytes(&m_wb_trail, b"a") && matches!(find_bytes(&m_wb_trail, b"a"), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&m_wb_trail, b"ab") && matches!(find_bytes(&m_wb_trail, b"ab"), None));
let m_lazy_trail: Matcher = Matcher::compile("a+?(?!b(?-u))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_lazy_trail.use_pike && !m_lazy_trail.prog.raw_bytes && !m_lazy_trail.prog.byte_mode);
assert!(!is_match_bytes(&m_lazy_trail, a_ff) && matches!(find_bytes(&m_lazy_trail, a_ff), None));
assert!(is_match_bytes(&m_lazy_trail, b"a") && matches!(find_bytes(&m_lazy_trail, b"a"), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&m_lazy_trail, b"ab") && matches!(find_bytes(&m_lazy_trail, b"ab"), None));
// a(?!b(?u)) (byte-starting pattern, trailing inline flag): inner byte symbol stays byte-mode.
let d_byte_trail_u: Matcher = Matcher::compile("a(?!b(?u))", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(!d_byte_trail_u.use_pike && !d_byte_trail_u.prog.raw_bytes && d_byte_trail_u.prog.byte_mode);
assert!(is_match_bytes(&d_byte_trail_u, a_ff) && matches!(find_bytes(&d_byte_trail_u, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&d_byte_trail_u, b"ab") && matches!(find_bytes(&d_byte_trail_u, b"ab"), None));
let p_byte_trail_u: Pike = pike_from_parsed(&parse_runtime_bytes("a(?!b(?u))")?)?;
assert!(!p_byte_trail_u.prog.raw_bytes && p_byte_trail_u.prog.byte_mode);
let mut w_byte_trail_u: PikeWork = p_byte_trail_u.work();
assert!(matches!(find_first_bytes(&p_byte_trail_u, &mut w_byte_trail_u, a_ff, 0), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_first_bytes(&p_byte_trail_u, &mut w_byte_trail_u, b"ab", 0), None));
// a(?!(?-u)b(?u)) (default): inner b parsed byte-mode despite trailing (?u).
let d_inner_byte_retoggle: Matcher = Matcher::compile("a(?!(?-u)b(?u))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!d_inner_byte_retoggle.use_pike && !d_inner_byte_retoggle.prog.raw_bytes && !d_inner_byte_retoggle.prog.byte_mode);
assert!(is_match_bytes(&d_inner_byte_retoggle, a_ff) && matches!(find_bytes(&d_inner_byte_retoggle, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&d_inner_byte_retoggle, b"ab") && matches!(find_bytes(&d_inner_byte_retoggle, b"ab"), None));
let p_inner_byte_retoggle: Pike = pike_unicode("a(?!(?-u)b(?u))")?;
assert!(!p_inner_byte_retoggle.prog.raw_bytes && !p_inner_byte_retoggle.prog.byte_mode);
let mut w_inner_byte_retoggle: PikeWork = p_inner_byte_retoggle.work();
assert!(matches!(find_first_bytes(&p_inner_byte_retoggle, &mut w_inner_byte_retoggle, a_ff, 0), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_first_bytes(&p_inner_byte_retoggle, &mut w_inner_byte_retoggle, b"ab", 0), None));
// a(?!(?u:b(?-u))) (default, trailing inline flag inside nested group).
let d_nested_trail: Matcher = Matcher::compile("a(?!(?u:b(?-u)))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!d_nested_trail.use_pike && !d_nested_trail.prog.raw_bytes && !d_nested_trail.prog.byte_mode);
assert!(!is_match_bytes(&d_nested_trail, a_ff) && matches!(find_bytes(&d_nested_trail, a_ff), None));
assert!(is_match_bytes(&d_nested_trail, b"a") && matches!(find_bytes(&d_nested_trail, b"a"), Some(Span { lo: 0, hi: 1 })));
let p_nested_trail: Pike = pike_unicode("a(?!(?u:b(?-u)))")?;
assert!(!p_nested_trail.prog.raw_bytes && !p_nested_trail.prog.byte_mode);
let mut w_nested_trail: PikeWork = p_nested_trail.work();
assert!(matches!(find_first_bytes(&p_nested_trail, &mut w_nested_trail, a_ff, 0), None));
assert!(matches!(find_first_bytes(&p_nested_trail, &mut w_nested_trail, b"a", 0), Some(Span { lo: 0, hi: 1 })));
// \ba(?!(?-u:b)) (word-boundary DFA, default).
let d_wb_nested: Matcher = Matcher::compile("\\ba(?!(?-u:b))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!d_wb_nested.use_pike && !d_wb_nested.prog.raw_bytes && !d_wb_nested.prog.byte_mode);
assert!(is_match_bytes(&d_wb_nested, a_ff) && matches!(find_bytes(&d_wb_nested, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&d_wb_nested, b"ab") && matches!(find_bytes(&d_wb_nested, b"ab"), None));
// a+?(?!(?-u:b)) (forced-Pike Matcher, default).
let m_pike_nested: Matcher = Matcher::compile("a+?(?!(?-u:b))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_pike_nested.use_pike && !m_pike_nested.prog.raw_bytes && !m_pike_nested.prog.byte_mode);
assert!(is_match_bytes(&m_pike_nested, a_ff) && matches!(find_bytes(&m_pike_nested, a_ff), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&m_pike_nested, b"ab") && matches!(find_bytes(&m_pike_nested, b"ab"), None));
// a(?!(?-u:\xff)) (runtime budget): byte-mode \xff rejects only raw 0xFF.
let m_raw_ff: Matcher = Matcher::compile("a(?!(?-u:\\xff))", CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(is_match_bytes(&m_raw_ff, b"a\xfe") && matches!(find_bytes(&m_raw_ff, b"a\xfe"), Some(Span { lo: 0, hi: 1 })));
assert!(!is_match_bytes(&m_raw_ff, b"a\xff") && matches!(find_bytes(&m_raw_ff, b"a\xff"), None));
Ok(())
});
}

#[test]
fn pike_captures_bytes_span_pins_exact_spans_with_full_hay_context() {
rt::testing::check(|| {
let p_alt: Pike = pike_unicode("(fo)|(foo$)|(foo)")?;
let mut w_alt: PikeWork = p_alt.work();
assert!(matches!(captures_bytes_span(&p_alt, &mut w_alt, b"foobar", Span { lo: 0, hi: 3 }), Some(c) if matches!(c.get(3), Some(Span { lo: 0, hi: 3 })) && matches!(c.get(1), None) && matches!(c.get(2), None)));
assert!(matches!(captures_bytes_span(&p_alt, &mut w_alt, b"foo", Span { lo: 0, hi: 3 }), Some(c) if matches!(c.get(2), Some(Span { lo: 0, hi: 3 })) && matches!(c.get(3), None)));
let p_wb: Pike = pike_unicode("\\b(un|under)\\B")?;
let mut w_wb: PikeWork = p_wb.work();
assert!(matches!(captures_bytes_span(&p_wb, &mut w_wb, b"x understand", Span { lo: 2, hi: 7 }), Some(c) if matches!(c.get(1), Some(Span { lo: 2, hi: 7 }))));
assert!(matches!(captures_bytes_span(&p_wb, &mut w_wb, b"x understand", Span { lo: 2, hi: 4 }), Some(c) if matches!(c.get(1), Some(Span { lo: 2, hi: 4 }))));
assert!(matches!(captures_bytes_span(&p_wb, &mut w_wb, b"x understand", Span { lo: 2, hi: 5 }), None));
let p_cafe: Pike = pike_unicode("\\bcaf\\B")?;
let mut w_cafe: PikeWork = p_cafe.work();
assert!(matches!(captures_bytes_span(&p_cafe, &mut w_cafe, "café".as_bytes(), Span { lo: 0, hi: 3 }), Some(c) if matches!(c.get(0), Some(Span { lo: 0, hi: 3 }))));
assert!(matches!(captures_bytes_span(&p_cafe, &mut w_cafe, "café".as_bytes(), Span { lo: 3, hi: 4 }), None) && matches!(captures_bytes_span(&p_cafe, &mut w_cafe, "café".as_bytes(), Span { lo: 4, hi: 5 }), None));
let a63: Str = Str::lit("0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_");
let p_big: Pike = pike_unicode(&rt::text(&[&"(", &a63, &")(é)"]))?;
assert!(p_big.prog.raw_bytes && !p_big.prog.byte_mode);
let mut w_big: PikeWork = p_big.work();
let big_hay: Str = rt::text(&[&a63, &"é"]);
assert!(matches!(captures_bytes_span(&p_big, &mut w_big, big_hay.as_bytes(), Span { lo: 0, hi: 65 }), Some(c) if matches!(c.get(2), Some(Span { lo: 63, hi: 65 }))));
assert!(matches!(captures_bytes_span(&p_big, &mut w_big, big_hay.as_bytes(), Span { lo: 0, hi: 64 }), None) && matches!(captures_bytes_span(&p_big, &mut w_big, big_hay.as_bytes(), Span { lo: 64, hi: 65 }), None));
let p_raw: Pike = pike_from_parsed(&parse_runtime("(?-u).+")?)?;
let mut w_raw: PikeWork = p_raw.work();
let raw_hay: &[u8] = &[0xc3, 0xa9, 0xa9, 0x78];
assert!(matches!(captures_bytes_span(&p_raw, &mut w_raw, raw_hay, Span { lo: 1, hi: 3 }), Some(c) if matches!(c.get(0), Some(Span { lo: 1, hi: 3 }))));
let p_rep: Pike = pike_unicode("(a){2,5}")?;
let mut w_rep: PikeWork = p_rep.work();
assert!(matches!(captures_bytes_span(&p_rep, &mut w_rep, b"xaaaay", Span { lo: 1, hi: 5 }), Some(c) if matches!(c.get(1), Some(Span { lo: 4, hi: 5 }))));
assert!(matches!(captures_bytes_span(&p_rep, &mut w_rep, b"xaaaay", Span { lo: 1, hi: 2 }), None) && matches!(captures_bytes_span(&p_rep, &mut w_rep, b"xaaaay", Span { lo: 1, hi: 6 }), None));
let p_lazy: Pike = pike_unicode("(a){2,5}?")?;
let mut w_lazy: PikeWork = p_lazy.work();
assert!(matches!(captures_bytes_span(&p_lazy, &mut w_lazy, b"xaaaay", Span { lo: 1, hi: 5 }), Some(c) if matches!(c.get(1), Some(Span { lo: 4, hi: 5 }))));
for &pat in ["(a){2,16}", "(a){2,16}?"].iter() {
let p_r: Pike = pike_unicode(pat)?;
assert!(matches!(p_r.prog.run, Some(CountedRun { .. })));
let mut w_r: PikeWork = p_r.work();
assert!(matches!(captures_bytes_span(&p_r, &mut w_r, b"xaaaay", Span { lo: 1, hi: 5 }), Some(c) if matches!(c.get(1), Some(Span { lo: 4, hi: 5 }))));
}
let p_lossy: Pike = pike_from_parsed(&parse_runtime_lossy("(?s).+")?)?;
assert!(matches!(p_lossy.prog.run, Some(CountedRun { .. })));
let mut w_lossy: PikeWork = p_lossy.work();
let ea2: &[u8] = &[0xc3, 0xa9, 0xc3, 0xa9];
assert!(matches!(captures_bytes_span(&p_lossy, &mut w_lossy, ea2, Span { lo: 0, hi: 1 }), None) && matches!(captures_bytes_span(&p_lossy, &mut w_lossy, ea2, Span { lo: 0, hi: 3 }), None));
assert!(matches!(captures_bytes_span(&p_lossy, &mut w_lossy, ea2, Span { lo: 0, hi: 2 }), Some(c) if matches!(c.get(0), Some(Span { lo: 0, hi: 2 }))));
assert!(matches!(captures_bytes_span(&p_lossy, &mut w_lossy, ea2, Span { lo: 0, hi: 4 }), Some(c) if matches!(c.get(0), Some(Span { lo: 0, hi: 4 }))));
let p_lc3: Pike = pike_from_parsed(&parse_runtime_lossy("(?-u)\\u{dcc3}+")?)?;
assert!(matches!(p_lc3.prog.run, Some(CountedRun { .. })));
assert!(p_lc3.prog.byte_mode);
let mut w_lc3: PikeWork = p_lc3.work();
assert!(matches!(captures_bytes_span(&p_lc3, &mut w_lc3, b"\xc3\xa9", Span { lo: 0, hi: 1 }), None) && matches!(captures_bytes_span(&p_lc3, &mut w_lc3, b"\xc3\x20", Span { lo: 0, hi: 1 }), Some(c) if matches!(c.get(0), Some(Span { lo: 0, hi: 1 }))));
let p_la9: Pike = pike_from_parsed(&parse_runtime_lossy("(?-u)\\u{dca9}+")?)?;
assert!(matches!(p_la9.prog.run, Some(CountedRun { .. })));
assert!(p_la9.prog.byte_mode);
let mut w_la9: PikeWork = p_la9.work();
assert!(matches!(captures_bytes_span(&p_la9, &mut w_la9, b"\xc3\xa9", Span { lo: 1, hi: 2 }), None) && matches!(captures_bytes_span(&p_la9, &mut w_la9, b"\x20\xa9", Span { lo: 1, hi: 2 }), Some(c) if matches!(c.get(0), Some(Span { lo: 1, hi: 2 }))));
let p_ldot: Pike = pike_from_parsed(&parse_runtime_lossy("(?-u)(?s)(?u:.)+")?)?;
assert!(matches!(p_ldot.prog.run, Some(CountedRun { .. })));
assert!(p_ldot.prog.byte_mode);
let mut w_ldot: PikeWork = p_ldot.work();
assert!(matches!(captures_bytes_span(&p_ldot, &mut w_ldot, ea2, Span { lo: 0, hi: 1 }), None) && matches!(captures_bytes_span(&p_ldot, &mut w_ldot, ea2, Span { lo: 1, hi: 2 }), None) && matches!(captures_bytes_span(&p_ldot, &mut w_ldot, ea2, Span { lo: 0, hi: 3 }), None));
assert!(matches!(captures_bytes_span(&p_ldot, &mut w_ldot, ea2, Span { lo: 0, hi: 2 }), Some(c) if matches!(c.get(0), Some(Span { lo: 0, hi: 2 }))));
let p_lraw: Pike = pike_from_parsed(&parse_runtime_lossy("(?-u:\\xc3)+")?)?;
let mut w_lraw: PikeWork = p_lraw.work();
assert!(matches!(captures_bytes_span(&p_lraw, &mut w_lraw, b"\xc3\xa9", Span { lo: 0, hi: 1 }), Some(c) if matches!(c.get(0), Some(Span { lo: 0, hi: 1 }))));
let p_caret: Pike = pike_unicode("^")?;
let mut w_caret: PikeWork = p_caret.work();
let p_dollar: Pike = pike_unicode("$")?;
let mut w_dollar: PikeWork = p_dollar.work();
let p_bnd: Pike = pike_unicode("\\b")?;
let mut w_bnd: PikeWork = p_bnd.work();
assert!(matches!(captures_bytes_span(&p_caret, &mut w_caret, b"abc", Span { lo: 0, hi: 0 }), Some(c) if matches!(captures_bytes_span(&p_caret, &mut w_caret, b"abc", Span { lo: 1, hi: 1 }), None)));
assert!(matches!(captures_bytes_span(&p_dollar, &mut w_dollar, b"abc", Span { lo: 3, hi: 3 }), Some(c) if matches!(captures_bytes_span(&p_dollar, &mut w_dollar, b"abc", Span { lo: 1, hi: 1 }), None)));
assert!((if let Some(c) = captures_bytes_span(&p_bnd, &mut w_bnd, b"abc", Span { lo: 0, hi: 0 }) && let Some(c) = captures_bytes_span(&p_bnd, &mut w_bnd, b"abc", Span { lo: 3, hi: 3 }) && matches!(captures_bytes_span(&p_bnd, &mut w_bnd, b"abc", Span { lo: 1, hi: 1 }), None) { true } else { false }));
let p_ml_start: Pike = pike_unicode("(?m)^")?;
let mut w_ml_start: PikeWork = p_ml_start.work();
let p_ml_end: Pike = pike_unicode("(?m)$")?;
let mut w_ml_end: PikeWork = p_ml_end.work();
assert!((if let Some(c) = captures_bytes_span(&p_ml_start, &mut w_ml_start, b"a\nb", Span { lo: 0, hi: 0 }) && let Some(c) = captures_bytes_span(&p_ml_start, &mut w_ml_start, b"a\nb", Span { lo: 2, hi: 2 }) { true } else { false }));
assert!(matches!(captures_bytes_span(&p_ml_start, &mut w_ml_start, b"a\nb", Span { lo: 1, hi: 1 }), None) && matches!(captures_bytes_span(&p_ml_start, &mut w_ml_start, b"a\nb", Span { lo: 3, hi: 3 }), None));
assert!((if let Some(c) = captures_bytes_span(&p_ml_end, &mut w_ml_end, b"a\nb", Span { lo: 1, hi: 1 }) && let Some(c) = captures_bytes_span(&p_ml_end, &mut w_ml_end, b"a\nb", Span { lo: 3, hi: 3 }) { true } else { false }));
assert!(matches!(captures_bytes_span(&p_ml_end, &mut w_ml_end, b"a\nb", Span { lo: 2, hi: 2 }), None));
assert!(matches!(captures_bytes_span(&p_caret, &mut w_caret, b"abc", Span { lo: 2, hi: 1 }), None) && matches!(captures_bytes_span(&p_caret, &mut w_caret, b"abc", Span { lo: 0, hi: 4 }), None));
Ok(())
});
}

pub(crate) fn pk_caps_eq(a: &Captures, b: &Captures) -> bool {
if a.len() != b.len() {
return false;
}
for i in 0..a.len() {
if !pk_span_eq(a.get(i), b.get(i)) {
return false;
}
}
true
}

pub(crate) fn pk_opt_caps_eq(a: &Option<Captures>, b: &Option<Captures>) -> bool {
if let Some(ca) = a && let Some(cb) = b {
return pk_caps_eq(ca, cb);
}
matches!(a, None) && matches!(b, None)
}

pub(crate) fn pk_lazy_is_match_no_alloc(m: &Matcher, hay: &[u8], from: u64) -> bool {
let _budget = AllocBudget::new(0);
m.is_match_bytes_at(hay, from)
}

pub(crate) fn pk_assert_lazy_bytes(m: &Matcher, prog: &PikeProg, alpha: &Alphabet, d: &[u8]) {
let mut w: PikeWork = pike_work_for(prog);
let mut sc: Scratch = Scratch::new();
assert!(matches_bytes(m, d) == pike_matches_bytes(prog, alpha, &mut w, d));
assert!(is_match_bytes(m, d) == pike_is_match_bytes(prog, alpha, &mut w, d, 0));
assert!(pk_span_eq(find_bytes(m, d), pike_find_first_bytes(prog, alpha, &mut w, d, 0)));
let want_all: Vec<Span> = pike_find_all_first(prog, alpha, &mut w, d, false);
assert!(pk_spans_eq(&find_all_bytes(m, d), &want_all));
let mut sc_all: Vec<Span> = Vec::new();
m.find_all_bytes_into_scratch(d, &mut sc, &mut sc_all);
assert!(pk_spans_eq(&sc_all, &want_all));
assert!(pk_spans_eq(&find_all_bytes_raw(m, d), &pike_find_all_first(prog, alpha, &mut w, d, true)));
for at in 0..d.len() as u64 + 1 {
let want_im: bool = pike_is_match_bytes(prog, alpha, &mut w, d, at);
assert!(m.is_match_bytes_at(d, at) == want_im);
assert!(m.is_match_bytes_at_scratch(d, at, &mut sc) == want_im);
assert!(pk_span_eq(m.find_bytes_at_scratch(d, at, &mut sc), pike_find_first_bytes(prog, alpha, &mut w, d, at)));
assert!(matches_empty_at(m, d, at) == pike_matches_empty_at(prog, alpha, d, at));
}
}

pub(crate) fn pk_assert_lazy_str(m: &Matcher, p: &Pike, hay: &str) {
assert!(m.uses_pike() && !m.has_flat_dfa());
pk_assert_lazy_bytes(m, &p.prog, &p.alphabet, hay.as_bytes());
let mut w: PikeWork = p.work();
assert!(is_match(m, hay) == pike_is_match_bytes(&p.prog, &p.alphabet, &mut w, hay.as_bytes(), 0));
assert!(m.matches(hay) == pike_matches_bytes(&p.prog, &p.alphabet, &mut w, hay.as_bytes()));
assert!(pk_span_eq(find(m, hay), find_first_bytes(p, &mut w, hay.as_bytes(), 0)));
assert!(pk_spans_eq(&find_all(m, hay), &find_all_first_bytes(p, &mut w, hay.as_bytes())));
assert!(pk_opt_caps_eq(&m.captures(hay), &captures(p, &mut w, hay)));
let got_c: Vec<Captures> = m.captures_all(hay);
let want_c: Vec<Captures> = captures_all_bytes(p, &mut w, hay.as_bytes());
assert_eq!(got_c.len() as u64, want_c.len() as u64);
for i in 0..got_c.len() as u64 {
assert!(pk_caps_eq(&got_c[i as usize], &want_c[i as usize]));
}
}

#[test]
fn pike_lazy_matcher_keeps_flat_membership_dfa_with_exact_pikevm_parity() {
rt::testing::check(|| {
let note_pat: Str = Str::lit("^([^/]+?) - ([^/]+?) \\[([a-z0-9]+)\\]\\.md$");
let m_note: Matcher = Matcher::compile(&note_pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p_note: Pike = pike_unicode(&note_pat)?;
assert!(m_note.uses_pike() && !m_note.has_flat_dfa() && has_match_dfa(&m_note));
assert!(pk_lazy_is_match_no_alloc(&m_note, b"a - b [c1].md", 0));
assert!(!pk_lazy_is_match_no_alloc(&m_note, b"a/x - b [c1].md", 0));
pk_assert_lazy_str(&m_note, &p_note, "a - b - c [x9].md");
pk_assert_lazy_str(&m_note, &p_note, "a/x - b [c1].md");
let pats: [Str; 12] = [Str::lit("([a-z]+?)-([a-z]+?)-([a-z]+?)-([0-9]+?)-([0-9]+?)-([a-z]+?)"), Str::lit("\"(.*?)\" (\\d+)"), Str::lit("a*?"), Str::lit("a+?"), Str::lit("a??"), Str::lit("a{2,4}?"), Str::lit("a*?$"), Str::lit("(?U)a+b"), Str::lit("\\b\\w+?\\b"), Str::lit("a+?(?!b)"), Str::lit("(?-u)a+?(?!b)"), Str::lit("(foo|bar).*?z")];
let hays: [Str; 6] = [Str::new(), Str::lit("aa-bb-cc-11-22-dd"), Str::lit("\"x\" 1 \"y\" 22 \"z\""), Str::lit("baaaab"), Str::lit("foo 1 z bar 2 z"), Str::lit("hi é ok")];
for pi in 0..12u64 {
let pat = &pats[pi as usize];
let m: Matcher = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p: Pike = pike_unicode(pat)?;
assert!(has_match_dfa(&m));
for hi in 0..6u64 {
pk_assert_lazy_str(&m, &p, &hays[hi as usize]);
}
}
// Shortest lazy span is preserved (not greedy DFA end).
let m_q: Matcher = Matcher::compile("\"(.*?)\" (\\d+)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!pk_lazy_is_match_no_alloc(&m_q, b"no match here", 0));
assert!(pk_span_eq(find(&m_q, "\"a\" 1 \"b\" 2"), Some(Span { lo: 0, hi: 5 })));
// Whole-word option (`word: true`) parity against the compiled PikeVM program.
let m_word: Matcher = Matcher::compile("a+?", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_word.uses_pike() && !m_word.has_flat_dfa() && has_match_dfa(&m_word));
pk_assert_lazy_bytes(&m_word, &m_word.prog, &m_word.alphabet, b"xa aa a");
pk_assert_lazy_bytes(&m_word, &m_word.prog, &m_word.alphabet, b"a\xffb");
let m_wempty: Matcher = Matcher::compile("a*?", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
pk_assert_lazy_bytes(&m_wempty, &m_wempty.prog, &m_wempty.alphabet, b"\xffa\xff");
let m_anwb: Matcher = Matcher::compile("(?-u)\\Ba*?", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
pk_assert_lazy_bytes(&m_anwb, &m_anwb.prog, &m_anwb.alphabet, b"a\xc3\xa9b");
// Ill-formed UTF-8 (anchored, lookahead, and `(?-u)`).
let ill_pats: [Str; 4] = [Str::lit("^a+?(?!b)"), Str::lit("a*?(?!b)"), Str::lit("(?-u)^a+?(?!b)"), Str::lit("a*?$")];
for i in 0..4u64 {
let m: Matcher = Matcher::compile(&ill_pats[i as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p: Pike = pike_unicode(&ill_pats[i as usize])?;
pk_assert_lazy_bytes(&m, &p.prog, &p.alphabet, b"a\xffb");
pk_assert_lazy_bytes(&m, &p.prog, &p.alphabet, b"a\xff");
}
// Unicode `\B` and unwrapped `\b{start-half}` stay Pike-only (no `has_uni_nwb` or 2-lane conflation).
let m_nwb: Matcher = Matcher::compile("\\Ba+?", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p_nwb: Pike = pike_unicode("\\Ba+?")?;
assert!(!has_match_dfa(&m_nwb) && !m_nwb.has_uni_nwb);
pk_assert_lazy_str(&m_nwb, &p_nwb, "éaa ba");
pk_assert_lazy_bytes(&m_nwb, &p_nwb.prog, &p_nwb.alphabet, b"\xffaa");
let sh_pats: [Str; 4] = [Str::lit("\\b{start-half}x|\\ba+?"), Str::lit("\\b{start-half}x|\\ba*?"), Str::lit("\\b{start-half}x|\\b{start}a+?"), Str::lit("\\b{start-half}x|\\b{end}a*?")];
for i in 0..4u64 {
let m: Matcher = Matcher::compile(&sh_pats[i as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p: Pike = pike_unicode(&sh_pats[i as usize])?;
assert!(!has_match_dfa(&m) && !m.has_uni_nwb);
pk_assert_lazy_bytes(&m, &p.prog, &p.alphabet, b"\xffa");
pk_assert_lazy_bytes(&m, &p.prog, &p.alphabet, b"\xff");
pk_assert_lazy_bytes(&m, &p.prog, &p.alphabet, b" \x80a");
}
let m_shw: Matcher = Matcher::compile("\\b{start-half}x|\\ba+?", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(has_match_dfa(&m_shw) && !m_shw.has_uni_nwb);
pk_assert_lazy_bytes(&m_shw, &m_shw.prog, &m_shw.alphabet, b"\xffa");
let m_eh: Matcher = Matcher::compile("a+?\\b{end-half}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(has_match_dfa(&m_eh));
pk_assert_lazy_bytes(&m_eh, &m_eh.prog, &m_eh.alphabet, b"a\xff");
// Long anchored lazy pattern with SIMD literal acceleration keeps PikeVM parity.
let m_acc: Matcher = Matcher::compile("^(.*?)needle([0-9]+)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p_acc: Pike = pike_unicode("^(.*?)needle([0-9]+)")?;
assert!(has_match_dfa(&m_acc) && m_acc.prog.accel_kind != 0);
let mut long_s: Str = Str::new();
for _i in 0..60u64 {
long_s.push_str("abcdefghij");
}
assert!(!is_match(&m_acc, &long_s) && matches!(find(&m_acc, &long_s), None) && matches!(m_acc.captures(&long_s), None));
long_s.push_str("needle42");
let mut w_acc: PikeWork = p_acc.work();
let mut sc_acc: Scratch = Scratch::new();
assert!(is_match(&m_acc, &long_s) && m_acc.is_match_bytes_at_scratch(long_s.as_bytes(), 0, &mut sc_acc) && !m_acc.is_match_bytes_at_scratch(long_s.as_bytes(), 1, &mut sc_acc));
assert!(pk_span_eq(find(&m_acc, &long_s), Some(Span { lo: 0, hi: 608 })) && pk_opt_caps_eq(&m_acc.captures(&long_s), &captures(&p_acc, &mut w_acc, &long_s)));
// ConstBounded DFA-blowup lazy pattern falls back to Pike-only instead of Refused.
let big_pat: Str = Str::lit("[ab]{0,20}?a[ab]{20}");
let m_big: Matcher = Matcher::compile(&big_pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p_big: Pike = pike_unicode(&big_pat)?;
assert!(m_big.uses_pike() && !m_big.has_flat_dfa() && !has_match_dfa(&m_big));
pk_assert_lazy_str(&m_big, &p_big, "bbbbabbbbbbbbbbbbbbbbbbbb");
pk_assert_lazy_str(&m_big, &p_big, "bbbbbbbbbbbbbbbbbbbbbbbbb");
Ok(())
});
}

#[test]
fn pike_onepass_can_live_explores_fork_branches_iteratively_and_stays_sound_at_budget_limit() {
rt::testing::check(|| {
let mut ascii: [u8; 128] = [0u8; 128];
ascii[97] = 1; // 'a'
ascii[98] = 2; // 'b'
let alpha = Alphabet { ascii, pages: Vec::new(), cells: Vec::new(), raw_ill: false };
let eof: u64 = 3;
let d: &[u8] = b"aa";
// Dead first branch (initial mismatch) and dead peek branch ("ab" vs "aa") still pop to live .Match.
let ops_live: [PikeOp; 6] = [PikeOp::Fork { first: 1, second: 2 }, PikeOp::Sym { mask: 1u64 << 2u64, to: 5 }, PikeOp::Fork { first: 3, second: 5 }, PikeOp::Sym { mask: 1u64 << 1u64, to: 4 }, PikeOp::Sym { mask: 1u64 << 2u64, to: 5 }, PikeOp::Match];
assert!(pike_onepass_can_live(&ops_live, &alpha, eof, d, 0, 0, eof, eof, 1, 1));
assert!(pike_onepass_can_live(&ops_live, &alpha, eof, b"a", 0, 0, eof, eof, 1, 1));
// Left-leaning chain of 11 forks + 12 dead leaves = 23 ops (<= 24): proven dead.
let mut dead_ops: Vec<PikeOp> = Vec::new();
dead_ops.push(PikeOp::Sym { mask: 1u64 << 2u64, to: 0 });
for k in 0u32..11 {
dead_ops.push(PikeOp::Fork { first: k, second: 0 });
}
assert!(!pike_onepass_can_live(&dead_ops, &alpha, eof, d, 11, 0, eof, eof, 1, 1));
// 12 forks + 13 dead leaves = 25 ops (> 24), and 25 chained forks (fills the 24-slot stack): sound true.
dead_ops.push(PikeOp::Fork { first: 11, second: 0 });
assert!(pike_onepass_can_live(&dead_ops, &alpha, eof, d, 12, 0, eof, eof, 1, 1));
for k in 12u32..25 {
dead_ops.push(PikeOp::Fork { first: k, second: 0 });
}
assert!(pike_onepass_can_live(&dead_ops, &alpha, eof, d, 25, 0, eof, eof, 1, 1));
Ok(())
});
}
