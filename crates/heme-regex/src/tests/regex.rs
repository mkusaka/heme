//! `pkg/regex/regex_tests.blood`.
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

/// `text` compiled as a splitter over ASCII, or `None` when it is refused.
pub fn pat(text: &str) -> Option<Compiled> {
match 'try_1: {
Ok(Some(match pattern(text, &ascii()) { Ok(v) => v, Err(e) => break 'try_1 Err(e) }))
} { Ok(v) => v, Err(Refused { from: _, to: _, why: _ }) => None, }
}

/// `text` compiled as a whole-string matcher over ASCII, or `None` when it is refused.
pub fn mat(text: &str) -> Option<Matcher> {
match 'try_2: {
Ok(Some(match Matcher::compile_with_unicode(text, &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }))
} { Ok(v) => v, Err(Refused { from: _, to: _, why: _ }) => None, }
}

/// Whether `p` compiles as a matcher.
pub fn compiles(p: &str) -> bool {
match mat(p) {
Some(_) => true,
None => false,
}
}

/// Whether `p` matches all of `s`; `false` when `p` is refused.
pub fn whole(p: &str, s: &str) -> bool {
match mat(p) {
Some(m) => m.matches(s),
None => false,
}
}

/// Whether `p` matches anywhere in `s`.
pub fn matches_any(p: &str, s: &str) -> bool {
match mat(p) {
Some(m) => is_match(&m, s),
None => false,
}
}

/// The states of `p`'s DFA, or 0 when it is refused.
pub fn states(p: &str) -> u64 {
match mat(p) {
Some(m) => m.accepts.len() as u64,
None => 0,
}
}

/// The bytes of `s`, held so a `[u8]` view of them stays valid.
pub fn bytes_of(s: &str) -> Vec<u8> {
let mut b: Vec<u8> = Vec::with_capacity(s.len() + 1);
rt::push_bytes(&mut b, s.as_bytes());
b
}

/// The raw bytes `xs`, held so a `[u8]` view of them stays valid.
pub fn raw_bytes(xs: &Vec<u8>) -> Vec<u8> {
let mut b: Vec<u8> = Vec::with_capacity(xs.len() + 1);
for i in 0..xs.len() as u64 {
rt::push_byte(&mut b, xs[i as usize]);
}
b
}

/// The bytes of `s` as a `buf`, for a pinned UCD file.
pub fn text_buf(s: &str) -> Vec<u8> {
let mut b: Vec<u8> = vec![0; s.len()];
rt::bytes::buf_copy(&mut b, 0, s.as_bytes(), 0, s.len() as u64);
b
}

/// ASCII plus rows for `é` (`Ll`), `東` and `京` (`Lo`), and the simple fold `ſ` to `s`.
pub fn wide() -> Unicode {
Unicode { general: text_buf("0041..005A ; Lu\n0061..007A ; Ll\n00E9 ; Ll\n0030..0039 ; Nd\n4EAC ; Lo\n6771 ; Lo\n"), properties: text_buf("0009..000D ; White_Space\n0020 ; White_Space\n"), folding: text_buf("0053; C; 0073;\n017F; C; 0073;\n004B; C; 006B;\n212A; C; 006B;\n") }
}

/// Whether `p` matches all of `s` against the wide rows.
pub fn whole_wide(p: &str, s: &str) -> bool {
match mat_wide(p) {
Some(m) => m.matches(s),
None => false,
}
}

/// The pieces `c` splits `s` into, joined by `|`.
pub fn pieces(c: &Compiled, s: &str) -> Str {
let data: Vec<u8> = bytes_of(s);
let b = &data[..];
let sc: Scanner = scanner(c);
let mut out: Str = Str::new();
{
let mut at: u64 = 0;
loop {
if at >= b.len() as u64 {
break out;
}
let hi: u64 = end(&sc, b, at);
if at > 0 {
out.push_str("|");
}
out.push_str(&(match bytes_to_str(&b[at as usize..hi as usize]) { Ok(v) => v, Err(Malformed { at: _ }) => Str::lit("?"), }));
{
at = hi;
continue;
};
}
}
}

/// The pieces `p` splits `s` into, or `REFUSED`.
pub fn split(p: &str, s: &str) -> Str {
match pat(p) {
Some(c) => pieces(&c, s),
None => Str::lit("REFUSED"),
}
}

/// `find`'s span for `p` in `s` as `lo-hi`, `none` or `REFUSED`.
pub fn found(p: &str, s: &str) -> Str {
match mat(p) {
Some(m) => span_of(find(&m, s)),
None => Str::lit("REFUSED"),
}
}

/// A span as `lo-hi`.
pub fn span_of(sp: Option<Span>) -> Str {
match sp {
Some(x) => rt::text(&[&x.lo, &"-", &x.hi]),
None => Str::lit("none"),
}
}

/// `find_all`'s spans joined by `,`.
pub fn found_all(p: &str, s: &str) -> Str {
match mat(p) {
Some(m) => {
let spans: Vec<Span> = find_all(&m, s);
let mut out: Str = Str::new();
for i in 0..spans.len() as u64 {
let sp: Span = spans[i as usize];
if i > 0 {
out.push_str(",");
}
out.push_str(&rt::text(&[&sp.lo, &"-", &sp.hi]));
}
out
},
None => Str::lit("REFUSED"),
}
}

/// `end_open` on the first `n` bytes of `s`: `at:N`, `pending` or `REFUSED`.
pub fn open_prefix(p: &str, s: &str, n: u64) -> Str {
match pat(p) {
Some(c) => {
let data: Vec<u8> = bytes_of(s);
let all = &data[..];
let b = &all[..n as usize];
match end_open(&scanner(&c), b, 0) {
Cut::At(hi) => rt::text(&[&"at:", &hi]),
Cut::Pending => Str::lit("pending"),
}
},
None => Str::lit("REFUSED"),
}
}

/// The `end_open` verdict at 0 for the raw bytes `xs`, so a test can drive a UTF-8 prefix no
/// pattern's own text could hold (a stray continuation, an overlong lead, a surrogate's first
/// bytes) straight into the scanner.
pub fn open_bytes(p: &str, xs: &Vec<u8>) -> Str {
match pat(p) {
Some(c) => {
let data: Vec<u8> = raw_bytes(xs);
match end_open(&scanner(&c), &data, 0) {
Cut::At(hi) => rt::text(&[&"at:", &hi]),
Cut::Pending => Str::lit("pending"),
}
},
None => Str::lit("REFUSED"),
}
}

#[test]
fn literals_match_exactly_and_split_as_whole_pieces() {
rt::testing::check(|| {
assert!(whole("abc", "abc"));
assert!(!whole("abc", "ab"));
assert!(!whole("abc", "abcd"));
assert!(!whole("abc", "xabc"));
assert!(whole("", ""));
assert!(!whole("", "a"));
assert_eq!(&*split("abc|[\\s\\S]", "abcxabc"), "abc|x|abc");
assert_eq!(&*split("abc|[\\s\\S]", "ab"), "a|b");
Ok(())
});
}

#[test]
fn anchors_pin_the_start_with_and_the_end_with() {
rt::testing::check(|| {
assert!(whole("^abc", "abc"));
assert!(!whole("^abc", "xabc"));
assert!(whole("abc$", "abc"));
assert!(!whole("abc$", "abcx"));
assert!(whole("^abc$", "abc"));
assert!(!whole("^b", "ab"));
assert_eq!(&*found("^abc", "xabc"), "none");
assert_eq!(&*found("abc$", "xxabc"), "2-5");
assert!(matches_any("^abc", "xabc") == false);
assert!(matches_any("abc$", "xxabc"));
assert_eq!(&*found("b", "ab"), "1-2");
Ok(())
});
}

#[test]
fn classes_read_ranges_complements_and_the_digit_word_and_space_escapes() {
rt::testing::check(|| {
assert!(whole("[a-z]+", "abc"));
assert!(!whole("[a-z]+", "abC"));
assert!(whole("[^0-9]+", "abc!"));
assert!(!whole("[^0-9]+", "ab1"));
assert!(whole("\\d+", "0123"));
assert!(!whole("\\d+", "12a"));
assert!(whole("\\w+", "a_1"));
assert!(!whole("\\w+", "a-b"));
assert!(whole("\\s+", " \t\n"));
assert!(!whole("\\s+", " a"));
assert!(whole("[abc]+", "cab"));
assert!(!whole("[abc]+", "cad"));
Ok(())
});
}

#[test]
fn quantifiers_are_greedy_over_one_atom_or_a_group() {
rt::testing::check(|| {
assert!(whole("ab*c", "ac"));
assert!(whole("ab*c", "abbbc"));
assert!(!whole("ab*c", "abd"));
assert!(whole("ab+c", "abc"));
assert!(!whole("ab+c", "ac"));
assert!(whole("ab?c", "ac") && whole("ab?c", "abc"));
assert!(whole("a{2,3}", "aa") && whole("a{2,3}", "aaa"));
assert!(!whole("a{2,3}", "a"));
assert!(whole("a{2,}", "aaaa"));
assert!(whole("(ab)+", "abab"));
assert!(!whole("(ab)+", "aba"));
Ok(())
});
}

#[test]
fn alternation_prefers_the_first_branch_at_a_position() {
rt::testing::check(|| {
assert!(whole("cat|dog", "dog"));
assert!(whole("cat|dog", "cat"));
assert!(!whole("cat|dog", "cow"));
assert_eq!(&*split("cat|dog|[\\s\\S]", "catxdog"), "cat|x|dog");
assert!(whole("(a|b){3}", "aba"));
assert!(!whole("(a|b){3}", "ab"));
assert_eq!(&*found("a|ab", "ab"), "0-2");
Ok(())
});
}

#[test]
fn find_returns_the_leftmost_longest_span_and_find_all_walks_them_in_order() {
rt::testing::check(|| {
assert_eq!(&*found("b+", "abbbc"), "1-4");
assert_eq!(&*found("a+", "baaaab"), "1-5");
assert_eq!(&*found("z", "abc"), "none");
assert!(matches_any("b+", "abc") && !matches_any("z", "abc"));
assert_eq!(&*found_all("[0-9]+", "a12b345c"), "1-3,4-7");
assert_eq!(&*found_all("a", "aaa"), "0-1,1-2,2-3");
assert_eq!(&*found_all("a*", "ba"), "0-0,1-2");
assert_eq!(&*found_all("", "abc"), "0-0,1-1,2-2,3-3");
Ok(())
});
}

#[test]
fn end_of_input_and_a_lookahead_read_the_real_next_scalar() {
rt::testing::check(|| {
assert_eq!(&*found("abc$", "abcx"), "none");
assert_eq!(&*found("abc$", "abc"), "0-3");
assert_eq!(&*found("$", "abc"), "3-3");
assert_eq!(&*found("^$", "abc"), "none");
assert_eq!(&*found("^$", ""), "0-0");
assert_eq!(&*found("a(?!b)", "ab"), "none");
assert_eq!(&*found("a(?!b)", "ac"), "0-1");
assert_eq!(&*found("(?!a)", "ba"), "0-0");
assert_eq!(&*found("(?!a).", "ba"), "0-1");
assert_eq!(&*found_all("$", "abc"), "3-3");
assert_eq!(&*found_all("a$", "aa"), "1-2");
assert_eq!(&*found_all("a$", "aaa"), "2-3");
assert_eq!(&*found_all("(?!a).", "bab"), "0-1,2-3");
assert_eq!(&*found("(?!x)", "xxa"), "2-2");
assert_eq!(&*found_all("$|x", "xa"), "0-1,2-2");
assert_eq!(&*found_all("$", ""), "0-0");
assert!(matches_any("abc$", "abcx") == false);
assert!(matches_any("abc$", "xabc"));
Ok(())
});
}

#[test]
fn pins_every_alternative_to_the_first_byte_instead_of_vanishing() {
rt::testing::check(|| {
assert_eq!(&*found("^foo|^bar", "foo"), "0-3");
assert_eq!(&*found("^foo|^bar", "bar"), "0-3");
assert_eq!(&*found("^foo|^bar", "xxxfoo"), "none");
assert_eq!(&*found_all("^a", "aaa"), "0-1");
assert_eq!(&*found("(^foo)bar", "foobar"), "0-6");
assert_eq!(&*found("(^foo)bar", "xxxfoobar"), "none");
assert_eq!(&*found("^(a|b)c", "ac"), "0-2");
assert!(compiles("^foo|^bar") && compiles("(^foo)bar"));
assert!(compiles("^foo|bar"));
assert!(compiles("(^foo)|bar"));
assert!(compiles("(a|^b)"));
assert!(found("^foo|bar", "foo") == "0-3" && found("^foo|bar", "xfoo") == "none");
assert_eq!(&*found("^foo|bar", "xbar"), "1-4");
Ok(())
});
}

#[test]
fn a_case_insensitive_class_folds_before_it_complements() {
rt::testing::check(|| {
assert!(!whole("(?i:[^a])", "a"));
assert!(!whole("(?i:[^a])", "A"));
assert!(whole("(?i:[^a])", "b"));
assert!(whole("(?i:[^a])", "B"));
assert!(!whole("(?i:[^ab])", "B"));
assert!(whole("(?i:[^ab])", "c"));
assert_eq!(&*found("(?i:[^a])+", "aAab"), "3-4");
Ok(())
});
}

#[test]
fn i_turns_folding_off_inside_a_folded_group() {
rt::testing::check(|| {
assert!(!whole("(?-i:a)", "A"));
assert!(whole("(?-i:a)", "a"));
assert!(whole("(?i:a(?-i:b))", "Ab"));
assert!(!whole("(?i:a(?-i:b))", "AB"));
assert!(whole("(?i:a(?-i:b))", "ab"));
assert!(!whole("(?i:a(?-i:b))", "aB"));
assert!(whole("(?i:a)b", "Ab"));
assert!(!whole("(?i)(?-i)a", "A"));
assert!(whole("(?i)(?-i)a", "a"));
Ok(())
});
}

#[test]
fn a_nest_of_bounded_repeats_is_refused_instead_of_exhausting_the_build() {
rt::testing::check(|| {
let mut nest: Str = Str::lit("a");
for _i in 0u64..11 {
nest = rt::text(&[&"(", &nest, &"{64})"]);
}
assert!(!compiles(&nest));
assert_eq!(&*split(&rt::text(&[&nest, &"|[\\s\\S]"]), "a"), "REFUSED");
assert!(compiles("(a{64}){2}"));
assert!(!compiles("((a{64}){64}){64}"));
Ok(())
});
}

#[test]
fn find_all_stops_as_soon_as_no_live_start_can_beat_the_match() {
rt::testing::check(|| {
let mut many: Str = Str::new();
for _i in 0u64..50000 {
many.push_str("a");
}
let Some(m) = mat("a") else { panic!("pattern assertion failed") };
let spans: Vec<Span> = find_all(&m, &many);
assert_eq!(spans.len() as u64, 50000);
let last: Span = spans[spans.len() - 1];
assert!(last.lo == 49999 && last.hi == 50000);
Ok(())
});
}

#[test]
fn an_irrational_backtracking_pattern_is_small_in_the_dfa_and_linear_in_the_input() {
rt::testing::check(|| {
let a25: Str = Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaa");
assert!(whole("(a?){25}a{25}", &a25));
assert!(!whole("(a?){25}a{25}", "aaaaaaaaaaaaaaaaaaaaaaaa"));
// Captured variable single-set sequences (`required >= 8`, `max >= 16`) lower directly to
// `CountedRun` (0 DFA states); shorter ones remain small in the DFA.
assert_eq!(states("(a?){25}a{25}"), 0);
assert!(matches!(mat("(a?){25}a{25}"), Some(m) if matches!(m.prog.run, Some(CountedRun { min: 25, max: 50, single: 97, .. }))));
assert!(states("(a?){7}a{7}") > 0 && states("(a?){7}a{7}") < 64);
let mut long: Str = Str::new();
for _i in 0u64..2000 {
long.push_str("b");
}
for _i in 0u64..25 {
long.push_str("a");
}
assert!(matches_any("(a?){25}a{25}", &long));
let mut once: Str = Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaa");
once.push_str("b");
assert_eq!(&*split("(a?){25}a{25}|[\\s\\S]", &once), "aaaaaaaaaaaaaaaaaaaaaaaaa|b");
Ok(())
});
}

#[test]
fn wide_scalars_are_one_symbol_and_the_pinned_rows_answer_p_and_simple_folds() {
rt::testing::check(|| {
assert!(whole_wide("é", "é"));
assert!(whole_wide("東京", "東京"));
assert!(!whole_wide("東京", "東"));
assert!(whole_wide(".", "東"));
assert!(!whole_wide(".", "\n"));
assert!(whole_wide("\\p{L}+", "héllo"));
assert!(!whole_wide("\\p{L}+", "h3llo"));
assert!(whole_wide("\\p{Lo}+", "東京"));
assert!(whole_wide("(?i:s)", "ſ"));
assert!(!whole("(?i:s)", "ſ"));
Ok(())
});
}

#[test]
fn the_parser_names_what_it_refuses_instead_of_guessing() {
rt::testing::check(|| {
assert!(compiles("^abc$"));
assert!(!compiles("("));
assert!(!compiles(")"));
assert!(!compiles("[a"));
assert!(!compiles("*a"));
assert!(!compiles("a{3,2}"));
assert!(compiles("a{70}"));
// The unroll budget is 4,096 copies: a four-digit bound compiles, a wider span is refused.
assert!(compiles("a{1025}"));
assert!(compiles("a{1,4096}"));
assert!(!compiles("a{4097}"));
assert!(!compiles("a{1,4098}"));
assert!(compiles("a*?"));
assert!(!compiles("(?!ab)"));
assert!(!compiles("(?<=a)b"));
assert!(compiles("\\A"));
assert!(compiles("\\z"));
assert!(!compiles("[\\b]"));
assert_eq!(&*split("\\ba", "a"), "REFUSED");
assert!(!compiles("\\1"));
assert!(compiles("a^b") && !matches_any("a^b", "ab"));
assert!(!compiles("[z-a]"));
assert_eq!(&*split("(", "abc"), "REFUSED");
assert_eq!(&*split("ab", "abc"), "REFUSED");
assert_eq!(&*split("^a", "a"), "REFUSED");
Ok(())
});
}

#[test]
fn is_match_bytes_scans_raw_lines_like_find_scans_a_str() {
rt::testing::check(|| {
let Some(m) = mat("fn [a-z_]+\\(|[0-9]{4,}") else { panic!("pattern assertion failed") };
assert!(m.fast);
let hit: Vec<u8> = bytes_of("  fn main(x) {");
assert!(is_match_bytes(&m, &hit));
let miss: Vec<u8> = bytes_of("fn main");
assert!(!is_match_bytes(&m, &miss));
let date: Vec<u8> = bytes_of("in 1984 ok");
assert!(is_match_bytes(&m, &date));
let empty: Vec<u8> = bytes_of("");
assert!(!is_match_bytes(&m, &empty));
Ok(())
});
}

#[test]
fn is_match_bytes_anchors_to_the_bytes_it_is_given_and_refuses_broken_utf_8() {
rt::testing::check(|| {
let Some(m_start) = mat("^[a-z_]+:") else { panic!("pattern assertion failed") };
let start: Vec<u8> = bytes_of("hello:");
assert!(is_match_bytes(&m_start, &start));
let late: Vec<u8> = bytes_of(" hello:");
assert!(!is_match_bytes(&m_start, &late));
let Some(m_dot) = mat(".") else { panic!("pattern assertion failed") };
let wide: Vec<u8> = bytes_of("é");
assert!(is_match_bytes(&m_dot, &wide));
let broken: Vec<u8> = raw_bytes(&vec![240]);
assert!(!is_match_bytes(&m_dot, &broken));
let empty: Vec<u8> = bytes_of("");
assert!(!is_match_bytes(&m_dot, &empty));
let Some(m_end) = mat("$") else { panic!("pattern assertion failed") };
assert!(is_match_bytes(&m_end, &empty));
let text: Vec<u8> = bytes_of("abc");
assert!(is_match_bytes(&m_end, &text));
Ok(())
});
}

/// The skip a pattern's unanchored table stores, as `byte:N`, `range:lo-span`, `none` or `REFUSED`.
pub fn skip_of(p: &str) -> Str {
match mat(p) {
Some(m) => match m.skip {
SkipKind::Byte(b) => rt::text(&[&"byte:", &b]),
SkipKind::Byte2 { a, b } => rt::text(&[&"byte2:", &a, &",", &b]),
SkipKind::Byte3 { a, b, c } => rt::text(&[&"byte3:", &a, &",", &b, &",", &c]),
SkipKind::Fold2 { a, b } => rt::text(&[&"fold2:", &a, &",", &b]),
SkipKind::Fold3 { a, b, c } => rt::text(&[&"fold3:", &a, &",", &b, &",", &c]),
SkipKind::Range { lo, span } => rt::text(&[&"range:", &lo, &"-", &span]),
SkipKind::None => Str::lit("none"),
},
None => Str::lit("REFUSED"),
}
}

/// Whether `p` matches the raw bytes `xs`.
pub fn hits_bytes(p: &str, xs: &Vec<u8>) -> bool {
match mat(p) {
Some(m) => {
let data: Vec<u8> = raw_bytes(xs);
is_match_bytes(&m, &data)
},
None => false,
}
}

/// A byte pattern may begin with one byte or a small range of them; every other byte steps back
/// to the start state, so a search may jump over it without stepping the DFA.
#[test]
fn a_search_notes_the_bytes_that_can_begin_a_match_and_skips_the_rest() {
rt::testing::check(|| {
assert_eq!(&*skip_of("[0-9]{4,}"), "range:48-9");
assert_eq!(&*skip_of("[A-Z]{4,}"), "range:65-25");
assert_eq!(&*skip_of("\\d{4}-\\d{2}-\\d{2}"), "range:48-9");
assert_eq!(&*skip_of("fn [a-z_]+\\("), "byte:102");
assert_eq!(&*skip_of("struct|enum"), "byte2:101,115");
assert_eq!(&*skip_of("error|warn|fatal"), "byte3:101,102,119");
assert_eq!(&*skip_of("(?i)foo|bar|baz"), "fold2:98,102");
assert_eq!(&*skip_of("(?i)error|warn|fatal"), "fold3:101,102,119");
assert_eq!(&*skip_of("[a-zA-Z0-9_]"), "none");
assert_eq!(&*skip_of("fn [a-z_]+\\(|[0-9]{4,}"), "none");
assert_eq!(&*skip_of("é"), "none");
assert_eq!(&*skip_of("a*"), "none");
assert_eq!(&*skip_of("."), "none");
Ok(())
});
}

#[test]
fn a_skip_finds_the_same_answer_the_str_search_does() {
rt::testing::check(|| {
let mut pats: Vec<Str> = Vec::new();
pats.push(Str::lit("[0-9]{4,}"));
pats.push(Str::lit("[A-Z]{4,}"));
pats.push(Str::lit("[a-z]{3,}"));
pats.push(Str::lit("struct|enum"));
pats.push(Str::lit("fn [a-z_]+\\("));
pats.push(Str::lit("\\d{4}-\\d{2}-\\d{2}"));
pats.push(Str::lit("[a-zA-Z0-9_]+"));
pats.push(Str::lit("."));
let mut lines: Vec<Str> = Vec::new();
lines.push(Str::lit("fn main(x) {"));
lines.push(Str::lit("in 1984 ok"));
lines.push(Str::lit("2026-12-06"));
lines.push(Str::lit("ABCDE and abcde"));
lines.push(Str::lit("ééé 12"));
lines.push(Str::lit("_x9"));
lines.push(Str::lit("emum strum AbCD 198"));
for i in 0..pats.len() as u64 {
let Some(m) = mat(&pats[i as usize]) else { panic!("pattern assertion failed") };
for j in 0..lines.len() as u64 {
let data: Vec<u8> = bytes_of(&lines[j as usize]);
assert!(is_match_bytes(&m, &data) == is_match(&m, &lines[j as usize]));
}
}
let mut short: Vec<u8> = vec![48; 3];
short.push(240);
assert!(!hits_bytes("[0-9]{4,}", &short));
assert!(!hits_bytes("[0-9]{4,}", &vec![128]));
let mut odd: Vec<u8> = vec![65; 3];
odd.push(192);
odd.push(175);
assert!(!hits_bytes("[A-Z]{4,}", &odd));
let mut middle: Vec<u8> = Vec::new();
middle.push(97);
middle.push(98);
middle.push(240);
middle.push(49);
middle.push(50);
middle.push(51);
middle.push(52);
assert!(hits_bytes("[0-9]{4,}", &middle));
assert!(hits_bytes("[0-9]{4,}", &text_buf("é1984")));
assert!(hits_bytes("[A-Z]{4,}", &text_buf("éABCD")));
assert!(hits_bytes("[0-9]{4,}", &text_buf("abcdefghijklmnop 1984")));
assert!(!hits_bytes("[0-9]{4,}", &text_buf("abcdefghijklmnop qrstuvwxyz")));
assert!(hits_bytes("fn [a-z_]+\\(", &text_buf("aaaaaaaaaaaafn main(")));
assert!(!hits_bytes("fn [a-z_]+\\(", &text_buf("aaaaaaaaaaaaaaaaaaaaa")));
let mut lead: Vec<u8> = Vec::new();
lead.push(240);
lead.push(102);
lead.push(110);
lead.push(32);
assert!(!hits_bytes("fn [a-z_]+\\(", &lead));
Ok(())
});
}

#[test]
fn end_stops_at_ill_formed_utf_8_instead_of_trapping_or_reading_an_overlong_form() {
rt::testing::check(|| {
match pat("a/|[\\s\\S]") {
Some(c) => {
let sc: Scanner = scanner(&c);
let lead: Vec<u8> = vec![240];
let mut half: Vec<u8> = Vec::new();
half.push(240);
half.push(159);
let stray: Vec<u8> = vec![128];
let mut overlong: Vec<u8> = Vec::new();
overlong.push(97);
overlong.push(192);
overlong.push(175);
let lead_b: Vec<u8> = raw_bytes(&lead);
let half_b: Vec<u8> = raw_bytes(&half);
let stray_b: Vec<u8> = raw_bytes(&stray);
let overlong_b: Vec<u8> = raw_bytes(&overlong);
assert_eq!(end(&sc, &lead_b, 0), 1);
assert_eq!(end(&sc, &half_b, 0), 2);
assert_eq!(end(&sc, &stray_b, 0), 1);
assert_eq!(end(&sc, &overlong_b, 0), 1);
assert_eq!(end(&sc, &overlong_b, 1), 3);
Ok(())
},
None => { { assert!(false); }; Ok(()) },
}
});
}

#[test]
fn end_open_waits_for_the_bytes_that_decide_a_piece() {
rt::testing::check(|| {
assert_eq!(&*open_prefix("ab|[\\s\\S]", "ab", 1), "pending");
assert_eq!(&*open_prefix("ab|[\\s\\S]", "abx", 3), "at:2");
assert_eq!(&*open_prefix("a+|[\\s\\S]", "aab", 3), "at:2");
assert_eq!(&*open_prefix("\\s+|\\p{L}+|[\\s\\S]", "Hi there!", 3), "at:2");
assert_eq!(&*open_prefix("é|[\\s\\S]", "é", 1), "pending");
assert_eq!(&*open_prefix("é|[\\s\\S]", "éx", 3), "at:2");
Ok(())
});
}

/// An incomplete scalar that is already ill-formed can never gain a byte that repairs it, so
/// `end_open` answers `At` now instead of holding the piece open forever. The genuine partial
/// prefixes — a bare lead, a lead plus one good continuation — still wait.
#[test]
fn end_open_ends_a_doomed_utf_8_prefix_instead_of_waiting_for_an_impossible_byte() {
rt::testing::check(|| {
let p: Str = Str::lit("a|[\\s\\S]");
// Stray continuation, overlong lead, lead past U+10FFFF: no later byte rescues any of them.
assert_eq!(&*open_bytes(&p, &vec![128]), "at:1");
assert_eq!(&*open_bytes(&p, &vec![192]), "at:1");
assert_eq!(&*open_bytes(&p, &vec![193]), "at:1");
assert_eq!(&*open_bytes(&p, &vec![245]), "at:1");
// `E0 80`/`E0 9F` and `F0 80` are overlong, `ED A0` is a surrogate, `F4 90` is past U+10FFFF,
// `E2 a` breaks the continuation chain, and `F0 9F a` breaks byte three.
let mut e0: Vec<u8> = Vec::new();
e0.push(224);
e0.push(128);
assert_eq!(&*open_bytes(&p, &e0), "at:2");
let mut e0_9f: Vec<u8> = Vec::new();
e0_9f.push(224);
e0_9f.push(159);
assert_eq!(&*open_bytes(&p, &e0_9f), "at:2");
let mut ed: Vec<u8> = Vec::new();
ed.push(237);
ed.push(160);
assert_eq!(&*open_bytes(&p, &ed), "at:2");
let mut f0_80: Vec<u8> = Vec::new();
f0_80.push(240);
f0_80.push(128);
assert_eq!(&*open_bytes(&p, &f0_80), "at:2");
let mut f4_90: Vec<u8> = Vec::new();
f4_90.push(244);
f4_90.push(144);
assert_eq!(&*open_bytes(&p, &f4_90), "at:2");
let mut e2a: Vec<u8> = Vec::new();
e2a.push(226);
e2a.push(97);
assert_eq!(&*open_bytes(&p, &e2a), "at:2");
let mut f0a: Vec<u8> = Vec::new();
f0a.push(240);
f0a.push(159);
f0a.push(97);
assert_eq!(&*open_bytes(&p, &f0a), "at:3");
// Viable partial prefixes — including the valid boundary of every special row — still wait.
assert_eq!(&*open_bytes(&p, &vec![195]), "pending");
assert_eq!(&*open_bytes(&p, &vec![244]), "pending");
let mut e0_a0: Vec<u8> = Vec::new();
e0_a0.push(224);
e0_a0.push(160);
assert_eq!(&*open_bytes(&p, &e0_a0), "pending");
let mut ed_9f: Vec<u8> = Vec::new();
ed_9f.push(237);
ed_9f.push(159);
assert_eq!(&*open_bytes(&p, &ed_9f), "pending");
let mut f0_90: Vec<u8> = Vec::new();
f0_90.push(240);
f0_90.push(144);
assert_eq!(&*open_bytes(&p, &f0_90), "pending");
let mut f4_8f: Vec<u8> = Vec::new();
f4_8f.push(244);
f4_8f.push(143);
assert_eq!(&*open_bytes(&p, &f4_8f), "pending");
let mut f0: Vec<u8> = Vec::new();
f0.push(240);
f0.push(159);
f0.push(152);
assert_eq!(&*open_bytes(&p, &f0), "pending");
Ok(())
});
}

/// A decoded table whose first entry stops immediately reports a piece ending at 0 on both
/// multi-byte and single-byte inputs, even before trailing partial or invalid UTF-8 bytes.
#[test]
fn end_open_reports_an_end_at_0_from_a_table_whose_first_row_stops_there() {
rt::testing::check(|| {
let runs = vec![Run { lo: 0, hi: 0 }; 2];
let edges = vec![Edge { raw: 0 }; 512];
let Some(sc) = Scanner::from_tables([0u16; 128], 128, edges, Vec::new(), vec![0], runs) else {
assert!(false);
return Ok(());
};
for sample in [bytes_of("aa"), bytes_of("a")].iter() {
assert!(matches!(end_open(&sc, sample, 0), Cut::At(0)));
}
let mut tail_partial: Vec<u8> = Vec::new();
tail_partial.push(97);
tail_partial.push(195);
assert!(matches!(end_open(&sc, &tail_partial[..2], 0), Cut::At(0)));
let mut tail_bad: Vec<u8> = Vec::new();
tail_bad.push(97);
tail_bad.push(128);
assert_eq!(end(&sc, &tail_bad[..2], 0), 0);
assert!(matches!(end_open(&sc, &tail_bad[..2], 0), Cut::At(0)));
Ok(())
});
}

/// A start past the buffer names no position in it: no read past the end, no trap, and the
/// piece it reports ends exactly at `d.len`.
#[test]
fn end_and_end_open_stop_at_the_buffer_for_a_start_past_it() {
rt::testing::check(|| {
let Some(c) = pat("\\s+|[\\s\\S]") else { panic!("pattern assertion failed") };
let sc: Scanner = scanner(&c);
let data: Vec<u8> = bytes_of("abc");
let b = &data[..];
assert_eq!(end(&sc, b, 3), 3);
assert_eq!(end(&sc, b, 4), 3);
assert_eq!(end(&sc, b, 100), 3);
assert!(matches!(end_open(&sc, b, 7), Cut::At(3)));
Ok(())
});
}

/// `reader` reads `columns[columns.len() - 1]` and every class before indexing, so its check has to
/// refuse a hostile table first rather than trap on one.
#[test]
fn reader_tables_valid_refuses_a_table_or_class_map_that_disagrees() {
rt::testing::check(|| {
let mut cols: Vec<u8> = Vec::new();
cols.push(0);
cols.push(1);
let edges: Vec<u16> = vec![0; 4];
let t = Table { states: 2, stride: 2, columns: rt::clone_vec(&cols), edges: rt::clone_vec(&edges) };
let alphabet = Alphabet { ascii: [0u8; 128], pages: Vec::new(), cells: vec![1], raw_ill: false };
assert!(reader_tables_valid(&t, &alphabet));
assert!(matches!(reader(&t, &alphabet), Some(_)));
// Minimizing can merge every class into one column, so a one-column table is still a table.
let one_col: Vec<u8> = vec![0];
let one_table = Table { states: 2, stride: 1, columns: one_col, edges: vec![1; 2] };
let one_alphabet = Alphabet { ascii: [0u8; 128], pages: Vec::new(), cells: vec![0], raw_ill: false };
assert!(reader_tables_valid(&one_table, &one_alphabet));
assert!(matches!(reader(&one_table, &one_alphabet), Some(_)));
// A class map that names a column the table does not have.
let wide_cell = Alphabet { ascii: [0u8; 128], pages: Vec::new(), cells: vec![2], raw_ill: false };
assert!(!reader_tables_valid(&t, &wide_cell));
assert!(matches!(reader(&t, &wide_cell), None));
// An ASCII class out of range.
let mut bad_ascii = Alphabet { ascii: [0u8; 128], pages: Vec::new(), cells: vec![0], raw_ill: false };
bad_ascii.ascii[65] = 7;
assert!(!reader_tables_valid(&t, &bad_ascii));
assert!(matches!(reader(&t, &bad_ascii), None));
// The EOF column has to fit inside one 256-entry edge row.
let mut bad_cols: Vec<u8> = Vec::new();
bad_cols.push(0);
bad_cols.push(130);
let t_eof = Table { states: 2, stride: 2, columns: bad_cols, edges: rt::clone_vec(&edges) };
assert!(!reader_tables_valid(&t_eof, &alphabet));
assert!(matches!(reader(&t_eof, &alphabet), None));
// One short edge row.
let short: Vec<u16> = vec![0; 3];
let t_short = Table { states: 2, stride: 2, columns: cols, edges: short };
assert!(!reader_tables_valid(&t_short, &alphabet));
assert!(matches!(reader(&t_short, &alphabet), None));
// Minimizing may leave more column names than one edge row is wide: three names, one column.
let mut merged_cols: Vec<u8> = Vec::new();
merged_cols.push(0);
merged_cols.push(0);
merged_cols.push(0);
let merged = Table { states: 2, stride: 1, columns: merged_cols, edges: vec![1; 2] };
let merged_alphabet = Alphabet { ascii: [0u8; 128], pages: Vec::new(), cells: vec![0], raw_ill: false };
assert!(reader_tables_valid(&merged, &merged_alphabet));
assert!(matches!(reader(&merged, &merged_alphabet), Some(_)));
// `states * stride` overflows `u64` for a hostile stride: refuse it without trapping.
let huge = Table { states: 2, stride: u64::MAX, columns: vec![0], edges: vec![1; 2] };
assert!(!reader_tables_valid(&huge, &merged_alphabet));
assert!(matches!(reader(&huge, &merged_alphabet), None));
// Remaining state, stride, column, edge-target, and page-map bounds return `.None`.
let zero_states = Table { states: 0, stride: 1, columns: vec![0], edges: Vec::new() };
assert!(!reader_tables_valid(&zero_states, &one_alphabet));
assert!(matches!(reader(&zero_states, &one_alphabet), None));
let one_state = Table { states: 1, stride: 1, columns: vec![0], edges: vec![0] };
assert!(!reader_tables_valid(&one_state, &one_alphabet));
assert!(matches!(reader(&one_state, &one_alphabet), None));
let too_many_states = Table { states: 257, stride: 1, columns: vec![0], edges: vec![0; 257] };
assert!(!reader_tables_valid(&too_many_states, &one_alphabet));
assert!(matches!(reader(&too_many_states, &one_alphabet), None));
let zero_stride = Table { states: 2, stride: 0, columns: vec![0], edges: Vec::new() };
assert!(!reader_tables_valid(&zero_stride, &one_alphabet));
assert!(matches!(reader(&zero_stride, &one_alphabet), None));
let empty_cols = Table { states: 2, stride: 1, columns: Vec::new(), edges: vec![0; 2] };
assert!(!reader_tables_valid(&empty_cols, &one_alphabet));
assert!(matches!(reader(&empty_cols, &one_alphabet), None));
let extra_edge = Table { states: 2, stride: 2, columns: vec![0; 2], edges: vec![0; 5] };
assert!(!reader_tables_valid(&extra_edge, &alphabet));
assert!(matches!(reader(&extra_edge, &alphabet), None));
let bad_target = Table { states: 2, stride: 1, columns: vec![0], edges: vec![4; 2] };
assert!(!reader_tables_valid(&bad_target, &one_alphabet));
assert!(matches!(reader(&bad_target, &one_alphabet), None));
// Column 128 fits stride 129, so only ASCII may fold it; EOF and wide cells stay < 128.
let mut eof_128_cols: Vec<u8> = Vec::new();
eof_128_cols.push(0);
eof_128_cols.push(128);
let eof_128 = Table { states: 2, stride: 129, columns: eof_128_cols, edges: vec![0; 258] };
assert!(!reader_tables_valid(&eof_128, &one_alphabet));
assert!(matches!(reader(&eof_128, &one_alphabet), None));
let mut ascii_128_cols: Vec<u8> = Vec::new();
ascii_128_cols.push(128);
ascii_128_cols.push(0);
let ascii_128 = Table { states: 2, stride: 129, columns: ascii_128_cols, edges: vec![0; 258] };
assert!(!reader_tables_valid(&ascii_128, &one_alphabet));
assert!(matches!(reader(&ascii_128, &one_alphabet), None));
assert!(reader_tables_valid(&ascii_128, &alphabet));
assert!(matches!(reader(&ascii_128, &alphabet), Some(_)));
let empty_cells = Alphabet { ascii: [0u8; 128], pages: Vec::new(), cells: Vec::new(), raw_ill: false };
assert!(!reader_tables_valid(&t, &empty_cells));
assert!(matches!(reader(&t, &empty_cells), None));
let one_page = Alphabet { ascii: [0u8; 128], pages: vec![0], cells: vec![0; 256], raw_ill: false };
assert!(!reader_tables_valid(&t, &one_page));
assert!(matches!(reader(&t, &one_page), None));
let short_page_cells = Alphabet { ascii: [0u8; 128], pages: vec![0; 4352], cells: vec![0; 255], raw_ill: false };
assert!(!reader_tables_valid(&t, &short_page_cells));
assert!(matches!(reader(&t, &short_page_cells), None));
Ok(())
});
}

/// One dead branch has a sibling: the witness must contain only symbols from its own path.
#[test]
fn independent_path_witnesses_and_bounded_versus_stalled_replay() {
rt::testing::check(|| {
let mut cols: Vec<u8> = Vec::new();
cols.push(0);
cols.push(1);
cols.push(2);
let mut edges: Vec<u16> = vec![1; 12];
edges[3] = 4;
edges[4] = 6;
edges[9] = 0;
let t = Table { states: 4, stride: 3, columns: rt::clone_vec(&cols), edges };
let mut alpha: Vec<u32> = vec![97];
alpha.push(98);
assert_eq!(&*uncovered(&t, &alpha), "uncovered class path: 1 0; input: ba");
let mut ok: Vec<u16> = vec![1; 6];
ok[3] = 2;
ok[4] = 2;
let looped = Table { states: 2, stride: 3, columns: rt::clone_vec(&cols), edges: ok };
assert_eq!(&*work_check(&looped, &alpha), "");
let mut bad: Vec<u16> = vec![0; 6];
bad[3] = 2;
bad[4] = 2;
let stalled = Table { states: 2, stride: 3, columns: rt::clone_vec(&cols), edges: bad };
assert!(!work_check(&stalled, &alpha).is_empty());
Ok(())
});
}

/// Preserve branch and child order, including the trailing empty alternative.
#[test]
fn closing_a_frame_preserves_series_and_choice_order_and_empty_branches() {
rt::testing::check(|| {
let mut p = pat_parser("", false);
let mut f = pat_frame(0, Flags { icase: false, unicode: true, dotall: false, multiline: false, crlf: false, extended: false, swap_greed: false }, FrameKind::Plain);
let mut first = f.alts.pop().expect("pop of an empty buffer");
first.push(17);
first.push(29);
f.alts.push(first);
f.alts.push(vec![31]);
f.alts.push(Vec::new());
let root = pat_frame_part(&mut p, &mut f)?;
assert!(root == 2 && p.parts.len() == 3);
let seq = match &p.parts[0] {
Part::Series(kids) => kids.len() == 2 && kids[0] == 17 && kids[1] == 29,
_ => false,
};
let choice = match &p.parts[root as usize] {
Part::Choice(kids) => kids.len() == 3 && kids[0] == 0 && kids[1] == 31 && kids[2] == 1,
_ => false,
};
assert!(seq && choice && matches!(p.parts[1], Part::Nothing));
Ok(())
});
}

/// A splitter for `text` over `u`, using the compact ASCII class map (`fast`) or the full
/// two-stage page map. Only a test needs both spellings of one pattern at once.
pub fn alpha_scanner(text: &str, u: &Unicode, fast: bool) -> Option<Scanner> {
let got: Option<Parsed> = match 'try_13: {
Ok(Some(match parse(text, u) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }))
} { Ok(v) => v, Err(Refused { from: _, to: _, why: _ }) => None, };
let parsed: Parsed = match got {
Some(x) => x,
None => return None,
};
let words: u64 = pat_sig_words(parsed.sets.len() as u64);
let mut sig: Vec<u64> = vec![0; words as usize];
let split: Vec<Piece> = pat_partition(&parsed.sets, &mut sig, words);
let pieces: Vec<Piece> = pat_compact(&split, &mut sig, words);
let count: u64 = sig.len() as u64 / words;
let masks: Vec<u64> = pat_masks(&sig, words, parsed.sets.len() as u64);
let all: u64 = if count + 1 >= 64 {
u64::MAX
} else {
(1u64 << (count + 1)) - 1
};
let mut n: Nfa = nfa();
let done: u64 = accept(&mut n);
let start: u64 = pat_lower(&mut n, &parsed.parts, parsed.root, &masks, 1u64 << count, all, pat_strict_not(&parsed), done);
let compact: Alphabet = pat_alphabet(&pieces);
let alphabet: Alphabet = if fast {
compact
} else {
pat_alphabet_pages(&pieces, compact.ascii)
};
let reps: Str = pat_representatives(&pieces, count);
match compile(&n, start, &reps) {
Build::Ready(table) => reader(&table, &alphabet),
Build::Refused(_) => None,
}
}

/// Every piece end over `b`, joined by `|`.
pub fn alpha_splits(sc: &Scanner, b: &[u8]) -> Str {
let mut out: Str = Str::new();
let mut at: u64 = 0;
loop {
if at >= b.len() as u64 {
break;
}
let hi: u64 = end(sc, b, at);
if at > 0 {
out.push_str("|");
}
regex_decimal(&mut out, hi);
if hi <= at {
out.push_str("!");
break;
}
at = hi;
}
out
}

/// Assert the compact and page maps split every text and broken scalar identically.
pub fn alpha_same(p: &str) -> bool {
let fast: Option<Scanner> = alpha_scanner(p, &ascii(), true);
let full: Option<Scanner> = alpha_scanner(p, &ascii(), false);
match fast {
Some(fs) => match full {
Some(gs) => {
let mut texts: Vec<Str> = Vec::new();
texts.push(Str::lit("a"));
texts.push(Str::lit("é"));
texts.push(Str::lit("東京"));
texts.push(Str::lit("fn main(x)"));
texts.push(Str::lit("1984-12-06"));
texts.push(Str::lit("hello:"));
texts.push(Str::lit("aAab"));
for j in 0..texts.len() as u64 {
let data: Vec<u8> = bytes_of(&texts[j as usize]);
if alpha_splits(&fs, &data) != alpha_splits(&gs, &data) {
return false;
}
}
let lead: Vec<u8> = raw_bytes(&vec![240]);
let stray: Vec<u8> = raw_bytes(&vec![128]);
let mut overlong: Vec<u8> = Vec::with_capacity(4);
rt::push_byte(&mut overlong, 192);
rt::push_byte(&mut overlong, 175);
let mut truncated: Vec<u8> = Vec::with_capacity(4);
rt::push_byte(&mut truncated, 233);
rt::push_byte(&mut truncated, 97);
if alpha_splits(&fs, &lead) != alpha_splits(&gs, &lead) {
return false;
}
if alpha_splits(&fs, &stray) != alpha_splits(&gs, &stray) {
return false;
}
if alpha_splits(&fs, &overlong) != alpha_splits(&gs, &overlong) {
return false;
}
if alpha_splits(&fs, &truncated) != alpha_splits(&gs, &truncated) {
return false;
}
true
},
None => false,
},
None => false,
}
}

#[test]
fn the_compact_ascii_alphabet_splits_utf_8_exactly_like_the_full_page_map() {
rt::testing::check(|| {
let mut pats: Vec<Str> = Vec::new();
pats.push(Str::lit(".|[\\s\\S]"));
pats.push(Str::lit("[^a]|[\\s\\S]"));
pats.push(Str::lit("(?i:[^a])|[\\s\\S]"));
pats.push(Str::lit("fn [a-z_]+\\(|[\\s\\S]"));
pats.push(Str::lit("struct|enum|[\\s\\S]"));
pats.push(Str::lit("[0-9]{4,}|[\\s\\S]"));
for i in 0..pats.len() as u64 {
assert!(alpha_same(&pats[i as usize]));
}
Ok(())
});
}

#[test]
fn an_exploding_ordered_subset_construction_refuses_instead_of_interning_it_all() {
rt::testing::check(|| {
assert!(compiles("(a|b)*a"));
assert!(!compiles("(a|b)*a(a|b){20}"));
assert_eq!(&*split("(a|b)*a(a|b){20}|[\\s\\S]", "a"), "REFUSED");
assert_eq!(&*found(".", "é"), "0-2");
assert_eq!(&*found("[^a]", "é"), "0-2");
assert_eq!(&*found("(?i:[^a])", "é"), "0-2");
assert_eq!(&*found_all(".", "é東"), "0-2,2-5");
assert_eq!(&*found("fn [a-z_]+\\(", "fn main(x)"), "0-8");
assert_eq!(&*found("^[a-z_]+:", "hello:"), "0-6");
Ok(())
});
}

#[test]
fn a_broken_lead_byte_is_never_decoded_as_a_wide_scalar() {
rt::testing::check(|| {
let comp: Compiled = pattern("é+|[\\s\\S]", &wide())?;
let sc: Scanner = scanner(&comp);
let mut stray: Vec<u8> = Vec::with_capacity(4);
rt::push_byte(&mut stray, 163);
rt::push_byte(&mut stray, 169);
rt::push_byte(&mut stray, 98);
let mut spur: Vec<u8> = Vec::with_capacity(6);
rt::push_byte(&mut spur, 248);
rt::push_byte(&mut spur, 144);
rt::push_byte(&mut spur, 128);
rt::push_byte(&mut spur, 128);
rt::push_byte(&mut spur, 98);
let mut good: Vec<u8> = Vec::with_capacity(3);
rt::push_byte(&mut good, 195);
rt::push_byte(&mut good, 169);
assert_eq!(wide_class(&sc, &stray, 0, 2), WIDE_NONE);
assert_eq!(wide_class(&sc, &spur, 0, 4), WIDE_NONE);
assert!(wide_class(&sc, &good, 0, 2) != WIDE_NONE);
assert_eq!(end(&sc, &stray, 0), 3);
Ok(())
});
}

#[test]
fn a_repeat_at_the_node_cap_refuses_instead_of_writing_past_the_nfa() {
rt::testing::check(|| {
assert!(!compiles("(((a{64}){64}){4})*"));
assert!(!compiles("((((a{64}){64}){4})*|[\\s\\S])"));
Ok(())
});
}

#[test]
fn an_oversized_or_surrogate_x_is_refused_not_trapped() {
rt::testing::check(|| {
assert!(!compiles("\\x{10000000000000000}"));
assert!(!compiles("\\x{110000}"));
assert!(!compiles("\\x{D800}"));
assert!(!compiles("\\x{DFFF}"));
assert!(compiles("\\x{E000}"));
assert!(compiles("\\x{1F600}"));
assert!(!compiles("a{}"));
assert!(!compiles("a{,}"));
assert!(compiles("a{0}"));
assert!(compiles("a{0,}"));
Ok(())
});
}

/// `p`'s matcher over the wide rows, or `None` when it is refused.
pub fn mat_wide(p: &str) -> Option<Matcher> {
match 'try_17: {
Ok(Some(match Matcher::compile_with_unicode(p, &wide(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_17 Err(e) }))
} { Ok(v) => v, Err(Refused { from: _, to: _, why: _ }) => None, }
}

/// Whether `p`, compiled over the wide rows, matches the raw bytes of `s`.
pub fn hits_wide(p: &str, s: &str) -> bool {
match mat_wide(p) {
Some(m) => {
let data: Vec<u8> = bytes_of(s);
is_match_bytes(&m, &data)
},
None => false,
}
}

/// Whether `p`, compiled over the wide rows, matches anywhere in `s`.
pub fn search_wide(p: &str, s: &str) -> bool {
match mat_wide(p) {
Some(m) => is_match(&m, s),
None => false,
}
}

/// Whether `p`'s flat byte scan answers exactly what the decoded line's search answers, on
/// every line: the one law a fast path may never break.
pub fn byte_parity(p: &str, lines: &Vec<Str>) -> bool {
match mat(p) {
Some(m) => {
for i in 0..lines.len() as u64 {
let data: Vec<u8> = bytes_of(&lines[i as usize]);
if is_match_bytes(&m, &data) != is_match(&m, &lines[i as usize]) {
return false;
}
}
true
},
None => false,
}
}

#[test]
fn a_pattern_holding_a_wide_scalar_never_takes_the_flat_byte_scan() {
rt::testing::check(|| {
let mut pats: Vec<Str> = Vec::new();
pats.push(Str::lit("é"));
pats.push(Str::lit("[^é]"));
pats.push(Str::lit("é|東"));
pats.push(Str::lit("é+"));
let mut lines: Vec<Str> = Vec::new();
lines.push(Str::lit("é"));
lines.push(Str::lit("xéy"));
lines.push(Str::lit("e"));
lines.push(Str::lit("ab"));
lines.push(Str::lit("東京"));
lines.push(Str::lit("東 and é"));
lines.push(Str::new());
for i in 0..pats.len() as u64 {
let Some(m) = mat(&pats[i as usize]) else { panic!("pattern assertion failed") };
assert!(!m.fast);
assert!(byte_parity(&pats[i as usize], &lines));
}
assert!(hits_bytes("é", &text_buf("xéy")));
assert!(!hits_bytes("é", &text_buf("e")));
assert!(hits_bytes("é", &text_buf("é")));
assert!(!hits_bytes("[^é]", &text_buf("é")));
assert!(hits_bytes("[^é]", &text_buf("ab")));
assert!(!hits_bytes("é|東", &text_buf("x")));
assert!(hits_bytes("é|東", &text_buf("東")));
Ok(())
});
}

#[test]
fn a_wide_class_map_answers_p_through_the_byte_scan_too() {
rt::testing::check(|| {
let mut pats: Vec<Str> = Vec::new();
pats.push(Str::lit("\\p{L}+"));
pats.push(Str::lit("\\p{Lo}+"));
let mut lines: Vec<Str> = Vec::new();
lines.push(Str::lit("héllo"));
lines.push(Str::lit("h3llo"));
lines.push(Str::lit("東京"));
lines.push(Str::lit("東1"));
for i in 0..pats.len() as u64 {
let Some(m) = mat_wide(&pats[i as usize]) else { panic!("pattern assertion failed") };
assert!(!m.fast);
for j in 0..lines.len() as u64 {
let data: Vec<u8> = bytes_of(&lines[j as usize]);
assert!(is_match_bytes(&m, &data) == is_match(&m, &lines[j as usize]));
}
}
assert!(hits_wide("\\p{L}+", "héllo"));
assert!(hits_wide("\\p{L}+", "h3llo"));
assert!(!hits_wide("\\p{L}+", "123"));
assert!(search_wide("\\p{L}+", "héllo"));
Ok(())
});
}

#[test]
fn the_wide_column_reaches_the_scanner_s_own_row_not_an_ascii_slot() {
rt::testing::check(|| {
assert_eq!(&*split(".|[\\s\\S]", "é"), "é");
assert_eq!(&*split("é|[\\s\\S]", "éxé"), "é|x|é");
assert_eq!(&*split("[\\s\\S]", "é東京"), "é|東|京");
assert_eq!(&*split("é+|[\\s\\S]", "ééx"), "éé|x");
assert_eq!(&*split("[^x]|[\\s\\S]", "é金"), "é|金");
assert_eq!(&*split_wide("\\p{L}+|[\\s\\S]", "hé!"), "hé|!");
Ok(())
});
}

/// `p` split over `s` against the wide rows, joined by `|`.
pub fn split_wide(p: &str, s: &str) -> Str {
let got: Option<Compiled> = match 'try_22: {
Ok(Some(match pattern(p, &wide()) { Ok(v) => v, Err(e) => break 'try_22 Err(e) }))
} { Ok(v) => v, Err(Refused { from: _, to: _, why: _ }) => None, };
match got {
Some(c) => pieces(&c, s),
None => Str::lit("REFUSED"),
}
}

#[test]
fn a_flat_scan_matches_valid_prefixes_before_invalid_utf_8_without_consuming_broken_bytes() {
rt::testing::check(|| {
let mut early: Vec<u8> = Vec::new();
early.push(97);
early.push(128);
assert!(hits_bytes("a*", &early));
assert!(!hits_bytes("a+$", &early));
assert!(!hits_bytes("^a*$", &early));
assert!(matches!(find_bytes(&Matcher::compile_with_unicode("a*$", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, &early), Some(Span { lo: 2, hi: 2 })));
let mut pure: Vec<u8> = Vec::new();
pure.push(97);
pure.push(98);
pure.push(128);
assert!(hits_bytes("a.*", &pure));
assert!(hits_bytes("a[\\s\\S]*", &pure));
assert!(!hits_bytes("a.*$", &pure));
let m_dot: Matcher = Matcher::compile_with_unicode("a.*", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let sp: Option<Span> = find_bytes(&m_dot, &pure);
assert!(matches!(sp, Some(Span { lo: 0, hi: 2 })));
let mut tail: Vec<u8> = Vec::new();
tail.push(97);
tail.push(240);
tail.push(159);
assert!(hits_bytes("a*", &tail));
assert!(hits_bytes("a*", &text_buf("aaa")));
assert!(hits_bytes("a.*", &text_buf("abc")));
let mut good: Vec<u8> = Vec::new();
good.push(97);
good.push(195);
good.push(169);
assert!(hits_bytes("a*", &good));
Ok(())
});
}

#[test]
fn prefilter_extracts_fixed_gap_pairs_rare_single_bytes_with_masks_and_stays_none_when_optional() {
rt::testing::check(|| {
// ISO date -> fixed-gap pair `('-', '-', gap = 3)` with digit adjacent masks.
let dm: Matcher = Matcher::compile_with_unicode("[0-9]{4}-[0-9]{2}-[0-9]{2}", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let Prefilter::Pair { first, b2, fold2, gap, min_after2, prev2, next2 } = dm.prefilter else { panic!("pattern assertion failed") };
assert!(first.b == b'-' && !first.fold && b2 == 45 && !fold2);
assert!(gap == 3 && first.min_before == 4 && min_after2 == 2);
assert!(first.prev.allows(48) && first.prev.allows(57) && !first.prev.allows(45));
assert!(prev2.allows(53) && next2.allows(49) && !next2.allows(97));
// Repeated fixed-width group `([0-9]{2}-){2}` -> fixed-gap pair `('-', '-', gap = 3)`.
let rm: Matcher = Matcher::compile_with_unicode("([0-9]{2}-){2}", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(rm.prefilter, Prefilter::Pair { .. }));
// Variable prefix before fixed-gap pair still keeps relative fixed gap.
let vm: Matcher = Matcher::compile_with_unicode(".*[0-9]{4}-[0-9]{2}-[0-9]{2}", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let Prefilter::Pair { first: v_first, b2: v_b2, gap: v_gap, .. } = vm.prefilter else { panic!("pattern assertion failed") };
assert!(v_first.b == b'-' && v_b2 == 45 && v_gap == 3);
// Email pattern -> rarest byte `'@'` with trailing `'.'` at gap >= 2 and `\w` guards.
let em: Matcher = Matcher::compile_with_unicode("\\w+@\\w+\\.\\w+", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let Prefilter::Byte { anchor, has_after, after_b, after_fold, after_gap } = em.prefilter else { panic!("pattern assertion failed") };
assert!(anchor.b == b'@' && !anchor.fold && anchor.min_before == 1 && anchor.min_after == 3);
assert!(anchor.prev.allows(97) && !anchor.prev.allows(32));
assert!(has_after && after_b == 46 && !after_fold && after_gap == 2);
// Hex UUID prefix -> single byte `'-'` guarded by `[a-f0-9]` on both sides.
let um: Matcher = Matcher::compile_with_unicode("[a-f0-9]{8}-[a-f0-9]{4}", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let Prefilter::Byte { anchor: u_anchor, has_after: u_after, .. } = um.prefilter else { panic!("pattern assertion failed") };
assert!(u_anchor.b == b'-' && !u_after && u_anchor.min_before == 8 && u_anchor.min_after == 4);
assert!(u_anchor.prev.allows(102) && !u_anchor.prev.allows(62));
assert!(u_anchor.next.allows(48) && !u_anchor.next.allows(62));
// Inline `(?i)` marks folded letters cleanly and leaves punctuation unfolded.
let fm: Matcher = Matcher::compile_with_unicode("(?i)[0-9]+foo[0-9]+", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let Prefilter::Pair { first: f_first, b2: f_b2, fold2: f_fold2, .. } = fm.prefilter else { panic!("pattern assertion failed") };
assert!(f_first.fold && f_fold2 && (f_first.b == b'f' || f_b2 == 102));
// Optional byte before anchor widens `prev` mask to include both possibilities.
let om: Matcher = Matcher::compile_with_unicode("[0-9]{4}x?-[0-9]{2}", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let Prefilter::Byte { anchor: o_anchor, .. } = om.prefilter else { panic!("pattern assertion failed") };
assert_eq!(o_anchor.b, b'-');
assert!(o_anchor.prev.allows(57) && o_anchor.prev.allows(120) && !o_anchor.prev.allows(121));
// Pure class, nullable, and top-level alternations stay `Prefilter.None`.
assert!(matches!(Matcher::compile_with_unicode("[0-9]{4,}", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.prefilter, Prefilter::None));
assert!(matches!(Matcher::compile_with_unicode("a*", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.prefilter, Prefilter::None));
assert!(matches!(Matcher::compile_with_unicode("foo|bar", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.prefilter, Prefilter::None));
assert!(matches!(Matcher::compile_with_unicode("a{0}", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.prefilter, Prefilter::None));
Ok(())
});
}

#[test]
fn case_insensitive_single_scalar_escapes_fold_while_class_escapes_stay_unfolded() {
rt::testing::check(|| {
// \x6A == 'j', \x4A == 'J'
assert!(whole("\\x6A", "j") && !whole("\\x6A", "J"));
assert!(whole("(?i)\\x6A", "j") && whole("(?i)\\x6A", "J") && !whole("(?i)\\x6A", "k"));
assert!(whole("(?i)\\x4A", "j") && whole("(?i)\\x4A", "J"));
assert!(whole("(?i)\\x{006A}", "j") && whole("(?i)\\x{006A}", "J"));
assert!(whole("(?i)\\x6A(?-i)\\x6A", "Jj") && !whole("(?i)\\x6A(?-i)\\x6A", "JJ"));
// Ranges inside [...] still treat escaped endpoints as single scalars before folding.
assert!(whole("(?i)[\\x61-\\x63]", "A") && whole("(?i)[\\x61-\\x63]", "b") && !whole("(?i)[\\x61-\\x63]", "d"));
// Class escapes stay exact under (?i).
assert!(whole("(?i)\\d", "5") && !whole("(?i)\\d", "a"));
assert!(whole("(?i)\\s", " ") && !whole("(?i)\\s", "a"));
assert!(whole("(?i)\\w", "Z") && whole("(?i)\\w", "z") && !whole("(?i)\\w", "-"));
// Prefilter reflects folded \x6A cleanly.
let m: Matcher = Matcher::compile_with_unicode("(?i)[0-9]+\\x6A[0-9]+", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(is_match(&m, "1j2") && is_match(&m, "1J2") && !is_match(&m, "1k2"));
Ok(())
});
}

#[test]
fn transitive_simple_case_folding_closes_s_and_k() {
rt::testing::check(|| {
assert!(whole_wide("(?i)s", "S") && whole_wide("(?i)s", "ſ"));
assert!(whole_wide("(?i)S", "s") && whole_wide("(?i)S", "ſ"));
assert!(whole_wide("(?i)ſ", "s") && whole_wide("(?i)ſ", "S"));
assert!(whole_wide("(?i)[S]", "ſ") && whole_wide("(?i)[ſ]", "S"));
assert!(whole_wide("(?i)k", "K") && whole_wide("(?i)k", "K"));
assert!(whole_wide("(?i)K", "k") && whole_wide("(?i)K", "K"));
assert!(whole_wide("(?i)K", "k") && whole_wide("(?i)K", "K"));
Ok(())
});
}

#[test]
fn refused_spans_stay_within_pattern_text_bounds_on_truncated_inputs() {
rt::testing::check(|| {
let cases: [Str; 9] = [Str::lit("(?<"), Str::lit("(?P"), Str::lit("\\x"), Str::lit("\\x1"), Str::lit("\\x{"), Str::lit("\\x{110000"), Str::lit("\\"), Str::lit("a{"), Str::lit("a{1,")];
for i in 0u64..9 {
let pat = &cases[i as usize];
let Err(Refused { from, to, .. }) = parse(pat, &ascii()) else { panic!("pattern assertion failed") };
assert!(from <= to && to <= pat.len() as u64);
}
Ok(())
});
}

/// `text` compiled against builtin UCD 16.0.0, or `None` when refused.
pub fn mat_uni(text: &str) -> Option<Matcher> {
match 'try_24: {
Ok(Some(match Matcher::compile(text, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_24 Err(e) }))
} { Ok(v) => v, Err(Refused { from: _, to: _, why: _ }) => None, }
}

/// Whether `p` (under builtin Unicode) matches all of `s`.
pub fn whole_uni(p: &str, s: &str) -> bool {
match mat_uni(p) {
Some(m) => m.matches(s),
None => false,
}
}

#[test]
fn posix_bracket_classes_ascii_by_default_rg_unicode_properties_on_request_jq() {
rt::testing::check(|| {
// ripgrep's dialect keeps [[:alpha:]] ASCII-only, which is what the default parser gives.
assert!(!whole_uni("[[:alpha:]]+", "é"));
assert!(!whole_uni("[[:digit:]]+", "٣"));
// The Oniguruma reading jq's regex builtins use names the Unicode property instead.
let m: Matcher = Matcher::compile("[[:alpha:]]+", CompileOptions { ucp: true, unicode: true, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m.matches("é") && m.matches("Éñ日本") && m.matches("abc"));
assert!(!Matcher::compile("^[[:alpha:]]+$", CompileOptions { ucp: true, unicode: true, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("ab1"));
assert!(Matcher::compile("^[[:digit:]]+$", CompileOptions { ucp: true, unicode: true, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("٣"));
assert!(Matcher::compile("^[[:upper:]]$", CompileOptions { ucp: true, unicode: true, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("É"));
assert!(Matcher::compile("^[[:lower:]]$", CompileOptions { ucp: true, unicode: true, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("é"));
assert!(Matcher::compile("^[[:space:]]$", CompileOptions { ucp: true, unicode: true, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("\u{00a0}"));
// A negated class is the complement, and ASCII-only classes stay ASCII.
assert!(Matcher::compile("^[[:^alpha:]]+$", CompileOptions { ucp: true, unicode: true, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("12"));
assert!(!Matcher::compile("^[[:^alpha:]]+$", CompileOptions { ucp: true, unicode: true, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("é"));
assert!(!Matcher::compile("^[[:ascii:]]$", CompileOptions { ucp: true, unicode: true, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("é"));
// The searching path (not just whole-input) sees the class too.
let search: Matcher = Matcher::compile("[[:alpha:]]", CompileOptions { ucp: true, unicode: true, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(is_match(&search, "1é"));
// An escaped POSIX name still refuses, so a typo fails the same way in both readings.
let bad: bool = match 'try_25: {
let _ = match Matcher::compile("[[:nope:]]", CompileOptions { ucp: true, unicode: true, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_25 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, };
assert!(bad);
Ok(())
});
}

#[test]
fn builtin_ucd_16_0_0_supports_unicode_w_d_s_general_categories_and_case_folding() {
rt::testing::check(|| {
// \\w: Latin accents, Cyrillic, Greek, Japanese, Arabic digits, fullwidth _, combining mark, ZWJ
assert!(whole_uni("\\w+", "café"));
assert!(whole_uni("\\w+", "naïve"));
assert!(whole_uni("\\w+", "Привет"));
assert!(whole_uni("\\w+", "Σωκράτης"));
assert!(whole_uni("\\w+", "日本語"));
assert!(whole_uni("\\w+", "٠١٢٣"));
assert!(whole_uni("\\w", "＿"));
assert!(whole_uni("\\w+", "e\u{0301}"));
assert!(whole_uni("\\w", "\u{200d}"));
assert!(whole_uni("\\w", "Ⓐ"));
// Superscript 2 (No) and em-dash (Pd) are NOT Perl \\w (matches ripgrep).
assert!(!whole_uni("\\w", "²"));
assert!(!whole_uni("\\w", "—"));
assert!(whole_uni("\\w+@\\w+\\.\\w+", "café@résumé.fr"));
assert!(whole_uni("\\w+@\\w+\\.\\w+", "иван@пример.рф"));
assert!(whole_uni("\\w+@\\w+\\.\\w+", "太郎@日本.jp"));
// \\d (Nd) and \\s (White_Space)
assert!(whole_uni("\\d+", "0123٠١٢٣"));
assert!(!whole_uni("\\d", "²"));
assert!(!whole_uni("\\d", "Ⅱ"));
assert!(whole_uni("\\s", " ") && whole_uni("\\s", "\t") && whole_uni("\\s", "\u{000b}"));
assert!(whole_uni("\\s", "\u{0085}") && whole_uni("\\s", "\u{00a0}") && whole_uni("\\s", "\u{3000}"));
assert!(!whole_uni("\\s", "a"));
// Simple CaseFolding.txt C+S transitive closure
assert!(whole_uni("(?i)café", "CAFÉ"));
assert!(whole_uni("(?i)привет", "ПРИВЕТ"));
assert!(whole_uni("(?i)σ", "Σ") && whole_uni("(?i)σ", "ς") && whole_uni("(?i)Σ", "ς"));
assert!(whole_uni("(?i)s", "ſ") && whole_uni("(?i)ſ", "S"));
assert!(whole_uni("(?i)k", "K") && whole_uni("(?i)K", "K"));
assert!(!whole_uni("(?i)ss", "ß"));
// General categories work; unknown scripts are refused cleanly.
assert!(whole_uni("\\p{Lu}", "É") && !whole_uni("\\p{Lu}", "é"));
assert!(whole_uni("\\p{L}+", "日本語café"));
assert!(whole_uni("\\p{Nd}", "٠") && !whole_uni("\\p{Nd}", "Ⅱ"));
assert!(whole_uni("\\p{P}", "—") && !whole_uni("\\p{P}", "a"));
assert!(whole_uni("\\p{Sc}", "€") && !whole_uni("\\p{Sc}", "a"));
assert!(whole_uni("\\p{Greek}+", "ΑβΓδ") && !whole_uni("\\p{Greek}", "a"));
assert!(whole_uni("\\p{Emoji}", "😀") && !whole_uni("\\p{Emoji}", "a"));
assert!(whole_uni("\\p{Letter}", "é") && !whole_uni("\\p{Letter}", "7"));
assert!(matches!(mat_uni("\\p{NotAProperty}"), None));
// Checkpointed zero-alloc is_word_scalar agrees across BMP and supplementary planes.
assert!(is_word_scalar(95) && is_word_scalar(0x00E9) && is_word_scalar(0x0410));
assert!(is_word_scalar(0x4E2D) && is_word_scalar(0xFF3F) && is_word_scalar(0x1D400));
assert!(is_word_scalar(0xE0100) && !is_word_scalar(0x00B2) && !is_word_scalar(0x2014));
assert!(!is_word_scalar(0x1F600) && !is_word_scalar(0x0020));
Ok(())
});
}

#[test]
fn inline_u_and_u_flags_scope_ascii_vs_unicode_classes_and_folding() {
rt::testing::check(|| {
assert!(!whole_uni("(?-u)\\w", "é") && whole_uni("(?-u)\\w", "a"));
assert!(!whole_uni("(?-u)\\d", "٠") && whole_uni("(?-u)\\d", "7"));
assert!(!whole_uni("(?-u)\\s", "\u{00a0}") && whole_uni("(?-u)\\s", "\t") && whole_uni("(?-u)\\s", "\u{000b}"));
assert!(whole_uni("(?-u)\\W", "é") && whole_uni("(?-u)\\D", "٠") && whole_uni("(?-u)\\S", "\u{00a0}"));
// Re-enabling (?u) and scoped (?-u:...) groups restore outer flags cleanly.
assert!(whole_uni("(?-u)\\w(?u)\\w", "aé") && !whole_uni("(?-u)\\w(?u)\\w", "éa"));
assert!(whole_uni("(?-u:\\w)\\w", "aé") && !whole_uni("(?-u:\\w)\\w", "éa"));
assert!(whole_uni("(?-u:\\w(?u:\\w)\\w)", "aéb") && !whole_uni("(?-u:\\w(?u:\\w)\\w)", "aéé"));
// Combined flags & preserving untouched flags across adjacent groups.
assert!(whole_uni("(?i-u)s", "S") && !whole_uni("(?i-u)s", "ſ"));
assert!(whole_uni("(?i-u)k", "K") && !whole_uni("(?i-u)k", "K"));
assert!(!whole_uni("(?i-u)é", "É") && whole_uni("(?iu)é", "É"));
assert!(whole_uni("(?i)(?-u)s", "S") && !whole_uni("(?i)(?-u)s", "ſ"));
assert!(!whole_uni("(?i)(?-u:s)", "ſ") && whole_uni("(?i)(?-u:s)s", "Sſ"));
assert!(!whole_uni("(?u-i)É", "é") && !whole_uni("(?-iu)S", "s") && !whole_uni("(?-ui)S", "s"));
// Pure ASCII under (?-u) automatically keeps the flat byte DFA (`fast == true`).
let m_asc: Matcher = Matcher::compile("(?-u)\\w+@\\w+\\.\\w+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_asc.fast);
assert!(is_match(&m_asc, "a@b.c") && !is_match(&m_asc, "café@résumé.fr"));
// Malformed flag syntax and \\p{...} under (?-u) are refused cleanly.
assert!(matches!(mat_uni("(?-)a"), None));
assert!(matches!(mat_uni("(?-:a)"), None));
assert!(matches!(mat_uni("(?--u)a"), None));
assert!(matches!(mat_uni("(?-u)\\p{Lu}"), None));
assert!(matches!(mat_uni("(?-u:\\P{L})"), None));
assert!(whole_uni("(?m)a", "a"));
assert!(matches!(find(&Matcher::compile("(?m)^a", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "b\na"), Some(Span { lo: 2, hi: 3 })));
assert!(matches!(find(&Matcher::compile("(?m)a$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "a\nb"), Some(Span { lo: 0, hi: 1 })));
Ok(())
});
}

#[test]
fn pattern_unicode_compiles_o200k_and_cl100k_splitters_with_exact_tables() {
rt::testing::check(|| {
let o200k: Str = Str::lit("[^\\r\\n\\p{L}\\p{N}]?[\\p{Lu}\\p{Lt}\\p{Lm}\\p{Lo}\\p{M}]*[\\p{Ll}\\p{Lm}\\p{Lo}\\p{M}]+(?i:'s|'t|'re|'ve|'m|'ll|'d)?|[^\\r\\n\\p{L}\\p{N}]?[\\p{Lu}\\p{Lt}\\p{Lm}\\p{Lo}\\p{M}]+[\\p{Ll}\\p{Lm}\\p{Lo}\\p{M}]*(?i:'s|'t|'re|'ve|'m|'ll|'d)?|\\p{N}{1,3}| ?[^\\s\\p{L}\\p{N}]+[\\r\\n/]*|\\s*[\\r\\n]+|\\s+(?!\\S)|\\s+");
let cl100k: Str = Str::lit("'(?i:[sdmt]|ll|ve|re)|[^\\r\\n\\p{L}\\p{N}]?+\\p{L}++|\\p{N}{1,3}+| ?[^\\s\\p{L}\\p{N}]++[\\r\\n]*+|\\s++$|\\s*[\\r\\n]|\\s+(?!\\S)|\\s");
let oc: Compiled = pattern_unicode(&o200k)?;
let cc: Compiled = pattern_unicode(&cl100k)?;
assert_eq!(&*pieces(&oc, "It's it'ſ 1234 東京  \n"), "It's| it'ſ| |123|4| 東京|  \n");
assert_eq!(&*pieces(&cc, "It's it'ſ 1234 東京  \n"), "It|'s| it|'ſ| |123|4| 東京|  \n");
let os: Scanner = scanner(&oc);
let cs: Scanner = scanner(&cc);
assert!(os.runs.len() == 20 && os.edges.len() as u64 == 20 * 256 && os.eof == 128 + 19);
assert!(cs.runs.len() == 17 && cs.edges.len() as u64 == 17 * 256 && cs.eof == 128 + 11);
// Refuses `^` and empty-matching patterns identically to `pattern`.
let bad_anchor: bool = match 'try_26: {
let _ = match pattern_unicode("^a|.") { Ok(v) => v, Err(e) => break 'try_26 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { from: _, to: _, why: _ }) => true, };
let bad_empty: bool = match 'try_27: {
let _ = match pattern_unicode("a*") { Ok(v) => v, Err(e) => break 'try_27 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { from: _, to: _, why: _ }) => true, };
assert!(bad_anchor && bad_empty);
Ok(())
});
}

#[test]
fn cached_decode_gc_matches_general_ranges_for_categories_cn_and_unknown_names() {
rt::testing::check(|| {
let tbl: Vec<u64> = decode_gc();
let names: [Str; 15] = [Str::lit("L"), Str::lit("Lu"), Str::lit("Ll"), Str::lit("Lt"), Str::lit("Lm"), Str::lit("Lo"), Str::lit("M"), Str::lit("N"), Str::lit("Nd"), Str::lit("P"), Str::lit("S"), Str::lit("Z"), Str::lit("C"), Str::lit("Cn"), Str::lit("Latin")];
{
let ts = &tbl[..tbl.len()];
for k in 0u64..15 {
let name = &names[k as usize];
let mask: u64 = gc_mask(name);
let want: Vec<Chars> = general_ranges(name);
let got: Vec<Chars> = general_ranges_from(ts, mask);
assert_eq!(got.len() as u64, want.len() as u64);
for i in 0..want.len() as u64 {
assert!(got[i as usize].lo == want[i as usize].lo && got[i as usize].hi == want[i as usize].hi);
}
}
}
assert_eq!(gc_mask("Latin"), 0);
Ok(())
});
}

#[test]
fn unicode_flat_dfa_accelerates_caf_w_with_exact_skip_leftmost_longest_and_utf_8_checks() {
rt::testing::check(|| {
let mc: Matcher = Matcher::compile("caf\\w+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!mc.fast && !mc.fwd.trans.is_empty() && !mc.un.trans.is_empty());
assert!(matches!(mc.skip, SkipKind::Byte(99)));
let mi: Matcher = Matcher::compile("(?i)caf\\w+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(mi.skip, SkipKind::Byte2 { a: 67, b: 99 }));
// `(?i)saf` folds ASCII `s` with non-ASCII `ſ` (U+017F), so skip must stay `None`.
let ms: Matcher = Matcher::compile("(?i)saf\\w+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(ms.skip, SkipKind::None));
let sf_bytes: Vec<u8> = text_buf("xxxxxxxxxxxxxxxxſafé");
assert!(is_match_bytes(&ms, &sf_bytes));
let me: Matcher = Matcher::compile("é\\w+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!me.fast && !me.un.trans.is_empty() && matches!(me.skip, SkipKind::None));
let samples: [Str; 8] = [Str::lit("served café latte résumé naïve über München"), Str::lit("checked caf-bar non-word dash caf! end"), Str::lit("service latency client café 東京 caf42"), Str::lit("café"), Str::lit("caf"), Str::lit("prefix 東京 café tail"), Str::lit("CAFÉ and Café and café"), Str::new()];
for i in 0u64..8 {
let s = &samples[i as usize];
let b: Vec<u8> = text_buf(s);
let slow: Option<Span> = search_slow(&mc, s, 0);
let fast: Option<Span> = find(&mc, s);
match (slow, fast) {
(None, None) => { assert!(!is_match(&mc, s) && !is_match_bytes(&mc, &b)); },
(Some(a), Some(c)) => {
assert!(a.lo == c.lo && a.hi == c.hi && is_match(&mc, s) && is_match_bytes(&mc, &b));
},
_ => { assert!(false); },
}
}
let all: Vec<Span> = find_all(&mc, "service café and caf-no and caf99!");
assert!(all.len() == 2 && all[0].lo == 8 && all[0].hi == 13 && all[1].lo == 29 && all[1].hi == 34);
// Valid spans before/after broken UTF-8 match (past 16B/32B SWAR windows); broken mid-match fails.
let mut bad_pre: Vec<u8> = text_buf("xxxxxxxxxxxxxxxx");
bad_pre.push(0xff);
let caf_b: Vec<u8> = text_buf("café");
for k in 0..caf_b.len() as u64 {
bad_pre.push(caf_b[k as usize]);
}
assert!(is_match_bytes(&mc, &bad_pre));
assert!(matches!(find_bytes(&mc, &bad_pre), Some(Span { lo: 17, hi: 22 })));
let mut bad_mid: Vec<u8> = text_buf("caf");
bad_mid.push(0xc3);
bad_mid.push(0x28);
assert!(!is_match_bytes(&mc, &bad_mid));
assert!(matches!(find_bytes(&mc, &bad_mid), None));
let mut bad_post: Vec<u8> = text_buf("café latte résumé xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx");
bad_post.push(0xe0);
bad_post.push(0x80);
bad_post.push(0x80);
assert!(is_match_bytes(&mc, &bad_post));
assert!(matches!(find_bytes(&mc, &bad_post), Some(Span { lo: 0, hi: 5 })));
Ok(())
});
}

#[test]
fn flat_search_fast_matches_search_slow_on_overlapping_leftmost_longest_lookahead_and_budget_fallback() {
rt::testing::check(|| {
let pats: [Str; 6] = [Str::lit("abcd|bc"), Str::lit("a(?!b)"), Str::lit("b|$"), Str::lit("a*"), Str::lit("^$"), Str::lit("a+b|c")];
let mut long_ac: Str = Str::new();
for _i in 0u64..100 {
long_ac.push_str("a");
}
long_ac.push_str("c");
let inputs: [Str; 7] = [Str::lit("abcd"), Str::lit("abce"), Str::lit("aba"), Str::lit("x"), Str::lit("bbb"), Str::new(), long_ac];
for pi in 0u64..6 {
let m: Matcher = Matcher::compile(&pats[pi as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
for ii in 0u64..7 {
let s = &inputs[ii as usize];
let a: Option<Span> = search_slow(&m, s, 0);
let b: Option<Span> = find(&m, s);
match (a, b) {
(None, None) => { assert!(!is_match(&m, s)); },
(Some(x), Some(y)) => { assert!(x.lo == y.lo && x.hi == y.hi && is_match(&m, s)); },
_ => { assert!(false); },
}
}
}
Ok(())
});
}

pub(crate) fn span_eq(a: Option<Span>, b: Option<Span>) -> bool {
match (a, b) {
(None, None) => true,
(Some(x), Some(y)) => x.lo == y.lo && x.hi == y.hi,
_ => false,
}
}

pub(crate) fn push_str_bytes(dst: &mut Vec<u8>, s: &str) {
for i in 0..s.len() as u64 {
dst.push(s.as_bytes()[i as usize]);
}
}

#[test]
fn search_fast_preserves_exact_p_q_and_p_q_prefix_spans_against_search_slow_oracle() {
rt::testing::check(|| {
let ma: Matcher = Matcher::compile("a*b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&ma, "aaab"), Some(Span { lo: 0, hi: 4 })));
assert!(matches!(find(&ma, "xxxaaab"), Some(Span { lo: 3, hi: 7 })));
assert!(matches!(find(&ma, "b"), Some(Span { lo: 0, hi: 1 })));
// Unanchored DFA state 1 must NOT loop back to itself on prefix 'a'.
let row: u32 = 1u32 << ma.un.shift as u32;
let cls_a: u64 = ma.alphabet.ascii[97] as u64;
assert!((ma.un.trans[(row as u64 + cls_a) as usize] & STATE_MASK) != row);
let mq: Matcher = Matcher::compile("a?b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mq, "ab"), Some(Span { lo: 0, hi: 2 })));
assert!(matches!(find(&mq, "aab"), Some(Span { lo: 1, hi: 3 })));
assert!(matches!(find(&mq, "b"), Some(Span { lo: 0, hi: 1 })));
let mnum: Matcher = Matcher::compile("[0-9]*\\.[0-9]+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mnum, "123.45"), Some(Span { lo: 0, hi: 6 })));
assert!(matches!(find(&mnum, "x.5"), Some(Span { lo: 1, hi: 3 })));
let pats: [Str; 14] = [Str::lit("a*b"), Str::lit("a?b"), Str::lit("(ab)*c"), Str::lit("(ab)?c"), Str::lit("[0-9]*foo"), Str::lit("[0-9]*\\.[0-9]+"), Str::lit("\\s*fn"), Str::lit("(a|b)*c"), Str::lit("a*b|c"), Str::lit("a*$"), Str::lit("x*y?z*w"), Str::lit("caf\\w+"), Str::lit("(?i)caf\\w+"), Str::lit("é*\\w+")];
let mut long_a: Str = Str::new();
for _i in 0u64..80 {
long_a.push_str("a");
}
long_a.push_str("b");
let mut long_pad: Str = Str::lit("zzzzzzzzzzzzzzzzzzzz");
for _i in 0u64..25 {
long_pad.push_str("a");
}
long_pad.push_str("c");
let inputs: [Str; 12] = [Str::new(), Str::lit("b"), Str::lit("ab"), Str::lit("aab"), Str::lit("aaab"), Str::lit("xxxaaab"), Str::lit("xababc"), Str::lit("abababac"), Str::lit("123.45  007foo   fn café CAFÉ ééword"), Str::lit("xxxyzzzw"), long_a, long_pad];
for pi in 0u64..14 {
let m: Matcher = Matcher::compile(&pats[pi as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
for ii in 0u64..12 {
let s = &inputs[ii as usize];
let slow: Option<Span> = search_slow(&m, s, 0);
let fast: Option<Span> = find(&m, s);
assert!(span_eq(slow, fast));
let b: Vec<u8> = text_buf(s);
assert!(is_match(&m, s) == matches!(slow, Some(_)));
assert!(is_match_bytes(&m, &b) == matches!(slow, Some(_)));
assert!(span_eq(find_bytes(&m, &b), slow));
}
}
Ok(())
});
}

#[test]
fn bytes_search_matches_valid_utf_8_spans_across_invalid_bytes_without_matching_broken_bytes() {
rt::testing::check(|| {
let mfoo: Matcher = Matcher::compile("foo[0-9]+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut d1: Vec<u8> = Vec::new();
d1.push(0xff);
push_str_bytes(&mut d1, " foo123");
assert!(is_match_bytes(&mfoo, &d1));
assert!(matches!(find_bytes(&mfoo, &d1), Some(Span { lo: 2, hi: 8 })));
// Latin-1 author name (Müller) followed by valid match.
let mut latin: Vec<u8> = Vec::new();
push_str_bytes(&mut latin, "/* M");
latin.push(0xfc);
push_str_bytes(&mut latin, "ller */ foo42 ");
latin.push(0xfe);
push_str_bytes(&mut latin, " foo99");
let spans: Vec<Span> = find_all_bytes(&mfoo, &latin);
assert_eq!(spans.len() as u64, 2);
assert!(spans[0].lo == 13 && spans[0].hi == 18);
assert!(spans[1].lo == 21 && spans[1].hi == 26);
// Invalid UTF-8 sequences must NEVER match any class or bridge across a match.
let class_pats: [Str; 8] = [Str::lit("."), Str::lit("\\w"), Str::lit("\\W"), Str::lit("\\s"), Str::lit("\\S"), Str::lit("\\d"), Str::lit("\\D"), Str::lit("[^a]")];
let mut bad_sur: Vec<u8> = Vec::new();
bad_sur.push(0xed);
bad_sur.push(0xa0);
bad_sur.push(0x80);
let mut bad_ov2: Vec<u8> = Vec::new();
bad_ov2.push(0xc0);
bad_ov2.push(0xaf);
let mut bad_ov3: Vec<u8> = Vec::new();
bad_ov3.push(0xe0);
bad_ov3.push(0x80);
bad_ov3.push(0xaf);
let mut bad_hi: Vec<u8> = Vec::new();
bad_hi.push(0xf4);
bad_hi.push(0x90);
bad_hi.push(0x80);
bad_hi.push(0x80);
let mut bad_tr: Vec<u8> = Vec::new();
bad_tr.push(0xf0);
bad_tr.push(0x9f);
bad_tr.push(0x98);
let bad_ff: Vec<u8> = vec![0xff];
let bad_cont: Vec<u8> = vec![0x80];
for pi in 0u64..8 {
let m: Matcher = Matcher::compile(&class_pats[pi as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!is_match_bytes(&m, &bad_ff) && matches!(find_bytes(&m, &bad_ff), None));
assert!(!is_match_bytes(&m, &bad_cont) && matches!(find_bytes(&m, &bad_cont), None));
assert!(!is_match_bytes(&m, &bad_sur) && matches!(find_bytes(&m, &bad_sur), None));
assert!(!is_match_bytes(&m, &bad_ov2) && matches!(find_bytes(&m, &bad_ov2), None));
assert!(!is_match_bytes(&m, &bad_ov3) && matches!(find_bytes(&m, &bad_ov3), None));
assert!(!is_match_bytes(&m, &bad_hi) && matches!(find_bytes(&m, &bad_hi), None));
assert!(!is_match_bytes(&m, &bad_tr) && matches!(find_bytes(&m, &bad_tr), None));
}
let mut bridge: Vec<u8> = Vec::new();
bridge.push(97);
bridge.push(0xff);
bridge.push(98);
let bridge_pats: [Str; 4] = [Str::lit("a.b"), Str::lit("a[^x]b"), Str::lit("a\\Sb"), Str::lit("a\\Wb")];
for pi in 0u64..4 {
let mb: Matcher = Matcher::compile(&bridge_pats[pi as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!is_match_bytes(&mb, &bridge) && matches!(find_bytes(&mb, &bridge), None));
}
// Anchors stay pinned to byte 0 and d.len across invalid UTF-8 bytes.
let mut pre_bad: Vec<u8> = vec![0xff];
push_str_bytes(&mut pre_bad, "foo");
let mut post_bad: Vec<u8> = text_buf("foo");
post_bad.push(0xff);
let m_hat: Matcher = Matcher::compile("^foo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!is_match_bytes(&m_hat, &pre_bad) && matches!(find_bytes(&m_hat, &pre_bad), None));
assert!(is_match_bytes(&m_hat, &post_bad) && matches!(find_bytes(&m_hat, &post_bad), Some(Span { lo: 0, hi: 3 })));
let m_dol: Matcher = Matcher::compile("foo$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(is_match_bytes(&m_dol, &pre_bad) && matches!(find_bytes(&m_dol, &pre_bad), Some(Span { lo: 1, hi: 4 })));
assert!(!is_match_bytes(&m_dol, &post_bad) && matches!(find_bytes(&m_dol, &post_bad), None));
let m_eof: Matcher = Matcher::compile("$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(is_match_bytes(&m_eof, &bad_ff) && matches!(find_bytes(&m_eof, &bad_ff), Some(Span { lo: 1, hi: 1 })));
let m_emp: Matcher = Matcher::compile("^$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!is_match_bytes(&m_emp, &bad_ff) && matches!(find_bytes(&m_emp, &bad_ff), None));
let m_star: Matcher = Matcher::compile("a*", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(is_match_bytes(&m_star, &bad_ff) && matches!(find_bytes(&m_star, &bad_ff), Some(Span { lo: 0, hi: 0 })));
let m_neg: Matcher = Matcher::compile("(?!a)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut nb: Vec<u8> = vec![0xff];
nb.push(98);
assert!(is_match_bytes(&m_neg, &nb) && matches!(find_bytes(&m_neg, &nb), Some(Span { lo: 1, hi: 1 })));
Ok(())
});
}

#[test]
fn parser_deduplicates_sets_and_lifts_the_60_atom_cliff_with_multi_word_signatures() {
rt::testing::check(|| {
let mut rep: Str = Str::new();
for _i in 0u64..100 {
rep.push_str("a");
}
let pr: Parsed = parse_unicode(&rep)?;
assert_eq!(pr.sets.len() as u64, 1);
let mr: Matcher = Matcher::compile(&rep, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mr, &rep), Some(Span { lo: 0, hi: 100 })));
// 120+ char regex with repeated literals and classes compiles cleanly.
let long_pat: Str = Str::lit("service=[a-z0-9_-]+ status=[0-9]{3} latency=[0-9]+\\.[0-9]+ms trace=[0-9a-f]{8}-[0-9a-f]{4} host=[a-z0-9.-]+ region=[a-z]{2}-[a-z]+-[0-9]");
assert!(long_pat.len() > 120);
let ml: Matcher = Matcher::compile(&long_pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let line: Str = Str::lit("ok service=api-v2 status=500 latency=12.34ms trace=deadbeef-0123 host=edge.local region=us-east-1 end");
assert!(matches!(find(&ml, &line), Some(Span { lo: 3, hi: 97 })));
// 12 combined -e style alternations (> 100 total atoms before dedup).
let alt12: Str = Str::lit("alpha_one|beta_two|gamma_three|delta_four|epsilon_five|zeta_six|eta_seven|theta_eight|iota_nine|kappa_ten|lambda_eleven|mu_twelve");
let ma12: Matcher = Matcher::compile(&alt12, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&ma12, "hit lambda_eleven ok"), Some(Span { lo: 4, hi: 17 })));
assert!(matches!(find(&ma12, "hit alpha_one ok"), Some(Span { lo: 4, hi: 13 })));
assert!(matches!(find(&ma12, "hit mu_twelve ok"), Some(Span { lo: 4, hi: 13 })));
assert!(matches!(find(&ma12, "none here"), None));
// 75 DISTINCT non-empty subsets of [a-g] (only 8 equivalence classes, exercises words == 2!).
let letters: [Str; 7] = [Str::lit("a"), Str::lit("b"), Str::lit("c"), Str::lit("d"), Str::lit("e"), Str::lit("f"), Str::lit("g")];
let mut multi: Str = Str::new();
for mask in 1u64..76 {
if mask > 1 {
multi.push_str("|");
}
multi.push_str("[");
for bit in 0u64..7 {
if ((mask >> bit) & 1) != 0 {
multi.push_str(&letters[bit as usize]);
}
}
multi.push_str("]z");
}
let pm: Parsed = parse_unicode(&multi)?;
assert_eq!(pm.sets.len() as u64, 76);
let mm: Matcher = Matcher::compile(&multi, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mm, "xxgz"), Some(Span { lo: 2, hi: 4 })));
assert!(matches!(find(&mm, "xxaz"), Some(Span { lo: 2, hi: 4 })));
assert!(matches!(find(&mm, "xxhz"), None));
// More than 63 disjoint equivalence classes refuses cleanly via early compaction.
let mut too_many: Str = Str::new();
for c in 192u64..270 {
too_many.push_str(&rt::text::from_scalar(c as u32));
}
let refused_many: bool = match 'try_46: {
let _ = match Matcher::compile(&too_many, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_46 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, };
assert!(refused_many);
Ok(())
});
}

#[test]
fn word_boundaries_b_and_b_match_ascii_unicode_16_0_inline_u_and_invalid_utf_8() {
rt::testing::check(|| {
let mfoo: Matcher = Matcher::compile("\\bfoo\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(mfoo.matches("foo"));
assert!(!mfoo.matches("foobar"));
assert!(matches!(find(&mfoo, "foobar barfoo foo!"), Some(Span { lo: 14, hi: 17 })));
assert!(matches!(find(&mfoo, "foo_bar"), None));
// Unicode 16.0 word boundary vs inline (?-u) ASCII word boundary.
let mcaf_u: Matcher = Matcher::compile("\\bcaf\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mcaf_u, "café"), None));
assert!(matches!(find(&mcaf_u, "caf-bar"), Some(Span { lo: 0, hi: 3 })));
let mcafe: Matcher = Matcher::compile("\\bcafé\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mcafe, "xx café! yy"), Some(Span { lo: 3, hi: 8 })));
let mcaf_a: Matcher = Matcher::compile("(?-u)\\bcaf\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mcaf_a, "café"), Some(Span { lo: 0, hi: 3 })));
// Bare \b and \B find_all spans.
let mb: Matcher = Matcher::compile("\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mb, ""), None));
let b_spans: Vec<Span> = find_all(&mb, "foo bar");
assert_eq!(b_spans.len() as u64, 4);
assert!(b_spans[0].lo == 0 && b_spans[1].lo == 3 && b_spans[2].lo == 4 && b_spans[3].lo == 7);
let mB: Matcher = Matcher::compile("\\B", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mB, ""), Some(Span { lo: 0, hi: 0 })));
let B_spans: Vec<Span> = find_all(&mB, "foo");
assert!(B_spans.len() == 2 && B_spans[0].lo == 1 && B_spans[1].lo == 2);
// Contradiction \b\B never matches; mixed Unicode + ASCII \b refuses.
let mbad: Matcher = Matcher::compile("\\b\\B", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mbad, "foo bar"), None) && matches!(find(&mbad, ""), None));
let mix_ref: bool = match 'try_47: {
let _ = match Matcher::compile("\\b(?-u:\\b)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_47 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, };
assert!(mix_ref);
// Invalid UTF-8 bytes act as non-word (not EOF) for \b / \B.
let mut wrapped: Vec<u8> = vec![0xff];
push_str_bytes(&mut wrapped, "foo");
wrapped.push(0xff);
assert!(is_match_bytes(&mfoo, &wrapped));
assert!(matches!(find_bytes(&mfoo, &wrapped), Some(Span { lo: 1, hi: 4 })));
let mf_end: Matcher = Matcher::compile("foo\\b$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!is_match_bytes(&mf_end, &wrapped) && matches!(find_bytes(&mf_end, &wrapped), None));
let msp_b: Matcher = Matcher::compile(" \\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut sp_bad: Vec<u8> = text_buf(" ");
sp_bad.push(0xff);
assert!(!is_match_bytes(&msp_b, &sp_bad) && matches!(find_bytes(&msp_b, &sp_bad), None));
// Differential parity: search_fast vs search_slow across \b / \B patterns.
let wpats: [Str; 8] = [Str::lit("\\bfoo\\b"), Str::lit("\\Bbar"), Str::lit("foo\\b"), Str::lit("^\\bfoo"), Str::lit("^\\B "), Str::lit("\\b\\w+\\b"), Str::lit("\\b(cat|dog)\\b"), Str::lit("\\w++\\b")];
let winputs: [Str; 6] = [Str::new(), Str::lit("foo"), Str::lit("foobar"), Str::lit(" foo bar café "), Str::lit("catdog dog cat"), Str::lit("x_foo foo_x")];
for pi in 0u64..8 {
let m: Matcher = Matcher::compile(&wpats[pi as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
for ii in 0u64..6 {
let s = &winputs[ii as usize];
let slow: Option<Span> = search_slow(&m, s, 0);
let fast: Option<Span> = find(&m, s);
assert!(span_eq(slow, fast));
let b: Vec<u8> = text_buf(s);
assert!(is_match(&m, s) == matches!(slow, Some(_)));
assert!(is_match_bytes(&m, &b) == matches!(slow, Some(_)));
assert!(span_eq(find_bytes(&m, &b), slow));
}
}
Ok(())
});
}

pub(crate) fn spans_eq(a: &Vec<Span>, b: &Vec<Span>) -> bool {
if a.len() != b.len() {
return false;
}
for i in 0..a.len() as u64 {
if a[i as usize].lo != b[i as usize].lo || a[i as usize].hi != b[i as usize].hi {
return false;
}
}
true
}

pub(crate) fn find_all_slow_str(m: &Matcher, s: &str) -> Vec<Span> {
let mut out: Vec<Span> = Vec::new();
{
let (mut at, mut last_end): (u64, Option<u64>) = (0, None);
loop {
if at > s.len() as u64 {
break out;
}
match search_slow(m, s, at) {
Some(sp) => {
if sp.lo == sp.hi && last_end == Some(sp.hi) {
let step: u64 = if sp.lo < s.len() as u64 {
sp.lo + rt::text::scalar_len(s.as_bytes()[sp.lo as usize])
} else {
s.len() as u64 + 1
};
{
at = step;
continue;
};
} else {
out.push(sp);
let next: u64 = if sp.hi > sp.lo {
sp.hi
} else if sp.lo < s.len() as u64 {
sp.lo + rt::text::scalar_len(s.as_bytes()[sp.lo as usize])
} else {
s.len() as u64 + 1
};
{
(at, last_end) = (next, Some(sp.hi));
continue;
};
}
},
None => break out,
}
}
}
}

pub(crate) fn find_all_slow_bytes(m: &Matcher, d: &[u8]) -> Vec<Span> {
let mut out: Vec<Span> = Vec::new();
{
let (mut at, mut last_end): (u64, Option<u64>) = (0, None);
loop {
if at > d.len() as u64 {
break out;
}
match bytes_search_slow(m, d, at) {
Some(sp) => {
if sp.lo == sp.hi && last_end == Some(sp.hi) {
{
at = pike_step_empty_mode(d, sp.lo, m.prog.byte_mode);
continue;
};
} else {
out.push(sp);
{
(at, last_end) = (pike_advance_mode(d, sp, m.prog.byte_mode), Some(sp.hi));
continue;
};
}
},
None => break out,
}
}
}
}

pub(crate) fn str_oracle_ok(m: &Matcher, s: &str) -> bool {
let slow_one: Option<Span> = search_slow(m, s, 0);
let slow_all: Vec<Span> = find_all_slow_str(m, s);
let b: Vec<u8> = text_buf(s);
span_eq(find(m, s), slow_one) && span_eq(find_bytes(m, &b), slow_one) && spans_eq(&find_all(m, s), &slow_all) && spans_eq(&find_all_bytes(m, &b), &slow_all) && is_match(m, s) == matches!(slow_one, Some(_)) && is_match_bytes(m, &b) == matches!(slow_one, Some(_))
}

#[test]
fn lead_prefilter_extracts_exact_folded_pair_and_unicode_s_k_fold_twins_soundly() {
rt::testing::check(|| {
let m_code: Matcher = Matcher::compile("\"code\":50[0-9]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_code.lead, LeadSkip::Exact { full: false, .. }) && m_code.prog.lead_lit == "\"code\":50");
let m_caf: Matcher = Matcher::compile("caf\\w+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_caf.lead, LeadSkip::Exact { full: false, .. }) && m_caf.prog.lead_lit == "caf");
let m_rep: Matcher = Matcher::compile("a{3,}b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_rep.lead, LeadSkip::Exact { full: false, .. }) && m_rep.prog.lead_lit == "aaa");
let m_rep_eq: Matcher = Matcher::compile("a{3}b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_rep_eq.lead, LeadSkip::Exact { full: true, .. }) && m_rep_eq.prog.lead_lit == "aaab");
let m_mix_ex: Matcher = Matcher::compile("foo(?i)bar", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_mix_ex.lead, LeadSkip::Exact { full: false, .. }) && m_mix_ex.prog.lead_lit == "foo");
let m_fatal: Matcher = Matcher::compile("(?i)fatal_error", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_fatal.lead, LeadSkip::Fold { full: true, o1: 5, c1: 95, m1: 0, o2: 0, c2: 102, m2: 32, .. }) && m_fatal.prog.lead_lit == "fatal_error");
let m_wb_fatal: Matcher = Matcher::compile("(?i)\\b(?:fatal_error)\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_wb_fatal.lead, LeadSkip::Fold { full: false, .. }) && m_wb_fatal.prog.lead_lit == "fatal_error");
let m_one: Matcher = Matcher::compile("(?i)f", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_one.lead, LeadSkip::Fold { full: true, .. }) && m_one.prog.lead_lit == "f");
let m_st_u: Matcher = Matcher::compile("(?i)status", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_st_u.lead, LeadSkip::Byte3 { a: 83, b: 115, c: 0xc5 }));
let m_kv_u: Matcher = Matcher::compile("(?i)kelvin", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_kv_u.lead, LeadSkip::Byte3 { a: 75, b: 107, c: 0xe2 }));
let m_st_a: Matcher = Matcher::compile("(?-u)(?i)status", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_st_a.lead, LeadSkip::Fold { full: true, .. }) && m_st_a.prog.lead_lit == "status");
let m_kv_a: Matcher = Matcher::compile("(?-u)(?i)kelvin", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_kv_a.lead, LeadSkip::Fold { full: true, .. }) && m_kv_a.prog.lead_lit == "kelvin");
let m_err_st: Matcher = Matcher::compile("(?i)error_status", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_err_st.lead, LeadSkip::Fold { full: false, .. }) && m_err_st.prog.lead_lit == "error_");
assert!(matches!(Matcher::compile("a*foo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.lead, LeadSkip::None));
assert!(matches!(Matcher::compile("a?foo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.lead, LeadSkip::None));
assert!(matches!(Matcher::compile("foo|bar", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.lead, LeadSkip::None));
assert!(matches!(Matcher::compile("[0-9]{4}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.lead, LeadSkip::None));
assert!(matches!(Matcher::compile("", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.lead, LeadSkip::None));
assert!(matches!(Matcher::compile("^\"code\":50[0-9]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.lead, LeadSkip::None));
assert!(matches!(Matcher::compile("a{0}foo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.lead, LeadSkip::None));
Ok(())
});
}

#[test]
fn differential_lead_prefilter_matches_search_slow_across_exact_icase_twins_overlaps_and_b() {
rt::testing::check(|| {
let pats: [Str; 14] = [Str::lit("\"code\":50[0-9]"), Str::lit("(?i)fatal_error"), Str::lit("(?i)status"), Str::lit("(?i)kelvin"), Str::lit("(?-u)(?i)status"), Str::lit("(?i)error_status"), Str::lit("(?i)f"), Str::lit("(?i)f(?-i)BAR"), Str::lit("aaaaab"), Str::lit("(?i)aaaaab"), Str::lit("(?i)ababa"), Str::lit("\\bfoo\\b"), Str::lit("(?i)\\b(?:fatal_error)\\b"), Str::lit("\\Bfoo")];
let mut pad60: Str = Str::new();
for _i in 0u64..6 {
pad60.push_str("{\"k_1\":200}");
}
let mut pad130: Str = Str::new();
for _i in 0u64..10 {
pad130.push_str("latency_ms=12 ");
}
let mut run_a: Str = Str::new();
for _i in 0u64..40 {
run_a.push_str("aA");
}
run_a.push_str("baaaaab");
let inputs: [Str; 12] = [Str::new(), Str::lit("\"code\":50"), Str::lit("\"a\":\"b\",\"code\":50x,\"code\":50\"code\":503,\"code\":509"), rt::text(&[&pad60, &"\"code\":500", &pad130, &"\"code\":507\"code\":50"]), Str::lit("fatal_erro FATAL_ERROR Fatal_Error fAtAl_ErRoR xfatal_error fatal_error_y"), rt::text(&[&pad130, &"req_id=1 false foo FATAL_ERROR ", &pad60, &"Fatal_Error"]), Str::lit("Łódź ſtatus STATUS ſtatUſ status — Kelvin KELVIN kelvin KELVIN"), rt::text(&[&pad60, &"Łódź ERROR_ſtatuſ ", &pad130, &"—Kelvin error_status"]), rt::text(&[&"fbar Fbar fBAR FBAR ", &pad60, &"fBAR ", &pad60, &"FBAR"]), rt::text(&[&"aaaaaxaaaaab aAaAaAb xbABaBaBAba abABaBa ", &pad60, &"aAaAaAaAb"]), run_a, rt::text(&[&"foo foobar barfoo caféfoo fooé xfoo foo ", &pad60, &"foo xfoo"])];
for pi in 0u64..14 {
let m: Matcher = Matcher::compile(&pats[pi as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
for ii in 0u64..12 {
assert!(str_oracle_ok(&m, &inputs[ii as usize]));
}
}
// Exercise 64-byte SIMD Fold loop & tail boundary at every offset 50..78.
let mf: Matcher = Matcher::compile("(?i)fatal_error", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mc: Matcher = Matcher::compile("\"code\":50[0-9]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut prefix: Str = Str::new();
for off in 0u64..78 {
if off >= 50 {
assert!(str_oracle_ok(&mf, &rt::text(&[&prefix, &"FaTaL_eRrOr_tail"])));
assert!(str_oracle_ok(&mf, &rt::text(&[&prefix, &"FaTaL_eRrOr"])));
assert!(str_oracle_ok(&mc, &rt::text(&[&prefix, &"\"code\":504"])));
}
prefix.push_str(if off % 7 == 0 {
"_"
} else if off % 5 == 0 {
"f"
} else {
"\""
});
}
// Embedded NUL byte inside exact leading literal.
let mnul: Matcher = Matcher::compile("a\\x00b[0-9]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut nul_in: Vec<u8> = text_buf(&rt::text(&[&pad60, &"a"]));
nul_in.push(0);
push_str_bytes(&mut nul_in, "b7x");
assert!(span_eq(find_bytes(&mnul, &nul_in), bytes_search_slow(&mnul, &nul_in, 0)));
assert!(spans_eq(&find_all_bytes(&mnul, &nul_in), &find_all_slow_bytes(&mnul, &nul_in)));
assert!(matches!(find_bytes(&mnul, &nul_in), Some(Span { lo: 66, hi: 70 })));
Ok(())
});
}

#[test]
fn differential_lead_prefilter_skips_invalid_utf_8_segments_identically_to_bytes_search_slow() {
rt::testing::check(|| {
let pats: [Str; 8] = [Str::lit("\"code\":50[0-9]"), Str::lit("(?i)fatal_error"), Str::lit("(?i)status"), Str::lit("(?i)kelvin"), Str::lit("aaaaab"), Str::lit("(?i)\\b(?:fatal_error)\\b"), Str::lit("\\bfoo\\b"), Str::lit("\\Bfoo")];
let mut pad: Str = Str::new();
for _i in 0u64..8 {
pad.push_str("latency_ms ");
}
// Build raw buffers with 0xFF, stray 0x80, lone twin lead bytes 0xC5/0xE2, and truncated K/é.
let mut d1: Vec<u8> = vec![0xff];
push_str_bytes(&mut d1, "\"code\":");
d1.push(0xff);
push_str_bytes(&mut d1, "503 ");
push_str_bytes(&mut d1, &pad);
d1.push(0x80);
push_str_bytes(&mut d1, "\"code\":504");
d1.push(0xff);
push_str_bytes(&mut d1, " fatal_");
d1.push(0xc3);
push_str_bytes(&mut d1, "error ");
d1.push(0xff);
push_str_bytes(&mut d1, "FATAL_ERROR");
d1.push(0xff);
let mut d2: Vec<u8> = vec![0xc5];
push_str_bytes(&mut d2, "tatus ");
d2.push(0xc5);
d2.push(0xc5);
push_str_bytes(&mut d2, "ſtatus");
d2.push(0xff);
d2.push(0xe2);
push_str_bytes(&mut d2, "elvin ");
d2.push(0xe2);
d2.push(0x84);
push_str_bytes(&mut d2, "Kelvin");
d2.push(0x80);
push_str_bytes(&mut d2, &pad);
push_str_bytes(&mut d2, "STATUS ");
d2.push(0xc0);
d2.push(0xaf);
push_str_bytes(&mut d2, "kelvin");
let mut d3: Vec<u8> = text_buf("aaaa");
d3.push(0xff);
push_str_bytes(&mut d3, "aaaaab café");
d3.push(0xff);
push_str_bytes(&mut d3, "foo café");
d3.push(0x80);
push_str_bytes(&mut d3, "foo ");
d3.push(0xc3);
push_str_bytes(&mut d3, "foo xfoo");
d3.push(0xff);
push_str_bytes(&mut d3, "x");
d3.push(0xff);
push_str_bytes(&mut d3, "fatal_error");
for pi in 0u64..8 {
let m: Matcher = Matcher::compile(&pats[pi as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(span_eq(find_bytes(&m, &d1), bytes_search_slow(&m, &d1, 0)));
assert!(spans_eq(&find_all_bytes(&m, &d1), &find_all_slow_bytes(&m, &d1)));
assert!(span_eq(find_bytes(&m, &d2), bytes_search_slow(&m, &d2, 0)));
assert!(spans_eq(&find_all_bytes(&m, &d2), &find_all_slow_bytes(&m, &d2)));
assert!(span_eq(find_bytes(&m, &d3), bytes_search_slow(&m, &d3, 0)));
assert!(spans_eq(&find_all_bytes(&m, &d3), &find_all_slow_bytes(&m, &d3)));
}
Ok(())
});
}

pub(crate) fn lits_eq(got: &Vec<Str>, want: &Vec<Str>) -> bool {
if got.len() != want.len() {
return false;
}
for i in 0..want.len() as u64 {
if got[i as usize] != want[i as usize] {
return false;
}
}
true
}

/// Reference oracle matching `apps/bgrep`'s `regex_spans_line` + `regex_longest_word_end`:
/// non-overlapping leftmost-longest spans of `base` neither preceded nor followed by a word scalar.
pub(crate) fn ref_word_at(d: &[u8], pos: u64, uni: bool) -> bool {
if pos >= d.len() as u64 {
return false;
}
let b: u8 = d[pos as usize];
if b < 128 {
return (b >= b'0' && b <= b'9') || (b >= b'A' && b <= b'Z') || (b >= b'a' && b <= b'z') || b == b'_';
}
if !uni {
return false;
}
let w: u64 = match_utf8(d, pos);
if w == 0 {
return false;
}
let c1: u32 = (d[(pos + 1) as usize] & 63) as u32;
let sc: u32 = if w == 2 {
(((b & 31) as u32) << 6u32) | c1
} else if w == 3 {
(((b & 15) as u32) << 12u32) | (c1 << 6u32) | (d[(pos + 2) as usize] & 63) as u32
} else {
(((b & 7) as u32) << 18u32) | (c1 << 12u32) | (((d[(pos + 2) as usize] & 63) as u32) << 6u32) | (d[(pos + 3) as usize] & 63) as u32
};
is_word_scalar(sc)
}

pub(crate) fn ref_word_left_ok(d: &[u8], pos: u64, uni: bool) -> bool {
if pos == 0 {
return true;
}
let mut p: u64 = pos - 1;
let mut back: u64 = 0;
while p > 0 && back < 3 && (d[p as usize] & 192) == 128 {
p = p - 1;
back = back + 1;
}
let w: u64 = match_utf8(d, p);
!(w == pos - p && ref_word_at(d, p, uni))
}

pub(crate) fn ref_word_spans(base: &Matcher, d: &[u8], uni: bool) -> Vec<Span> {
let mut out: Vec<Span> = Vec::new();
let mut at: u64 = 0;
let mut last_end: Option<u64> = None;
while at <= d.len() as u64 {
if base.anchored && at > 0 {
break;
}
match find_bytes(base, &d[at as usize..d.len()]) {
None => break,
Some(sp) => {
let start: u64 = at + sp.lo;
let end: u64 = at + sp.hi;
let mut best: u64 = u64::MAX;
if ref_word_left_ok(d, start, uni) {
if !ref_word_at(d, end, uni) {
best = end;
} else {
let mut st: u64 = 1;
let mut pos: u64 = start;
while pos < end {
let w: u64 = match_utf8(d, pos);
if w == 0 {
break;
}
let cls: u64 = if d[pos as usize] < 128 {
base.alphabet.ascii[d[pos as usize] as u64 as usize] as u64
} else {
match_wide_step(base, d, pos).cls
};
if (base.accepts[st as usize] & (1u64 << cls)) != 0 && !ref_word_at(d, pos, uni) {
best = pos;
}
st = base.next[(st * base.stride + cls) as usize] as u64;
if st == 0 {
break;
}
pos = pos + w;
}
}
}
if best != u64::MAX {
if best == start && last_end == Some(best) {
if best < d.len() as u64 {
at = pike_step_empty(d, best);
} else {
break;
}
} else {
out.push(Span { lo: start, hi: best });
last_end = Some(best);
if best > start {
at = best;
} else if best < d.len() as u64 {
at = pike_step_empty(d, best);
} else {
break;
}
}
} else if start < d.len() as u64 {
let w: u64 = match_utf8(d, start);
at = start + (if w == 0 {
1
} else {
w
});
} else {
break;
}
},
}
}
out
}

#[test]
fn analyze_has_upper_literal_covers_literals_classes_hex_escapes_p_lu_p_lt_and_i_scopes() {
rt::testing::check(|| {
assert!(analyze("A")?.has_upper_literal);
assert!(analyze("fooBar")?.has_upper_literal);
assert!(analyze("É")?.has_upper_literal);
assert!(analyze("Ω")?.has_upper_literal);
assert!(analyze("K")?.has_upper_literal);
assert!(analyze("ǅ")?.has_upper_literal);
assert!(analyze("[a-zA-Z]")?.has_upper_literal);
assert!(analyze("[éÉ]")?.has_upper_literal);
assert!(analyze("[^A]")?.has_upper_literal);
assert!(analyze("\\x41")?.has_upper_literal);
assert!(analyze("\\x4a")?.has_upper_literal);
assert!(analyze("\\x4A")?.has_upper_literal);
assert!(analyze("\\x{00C9}")?.has_upper_literal);
assert!(analyze("\\p{Lu}")?.has_upper_literal);
assert!(analyze("[\\p{Lu}]")?.has_upper_literal);
assert!(analyze("\\p{Lt}")?.has_upper_literal);
assert!(analyze("[\\p{Lt}]")?.has_upper_literal);
assert!(analyze("\\P{Lu}")?.has_upper_literal);
assert!(analyze("(?i:foo)Bar")?.has_upper_literal);
assert!(analyze("(?i:a(?-i:B))")?.has_upper_literal);
assert!(analyze("\\\\p\\{Lu\\}")?.has_upper_literal);
assert!(!analyze("")?.has_upper_literal);
assert!(!analyze("abc")?.has_upper_literal);
assert!(!analyze("é")?.has_upper_literal);
assert!(!analyze("ſ")?.has_upper_literal);
assert!(!analyze("(?i)a")?.has_upper_literal);
assert!(!analyze("(?i)FOO")?.has_upper_literal);
assert!(!analyze("(?i:FOO)bar")?.has_upper_literal);
assert!(!analyze("(?i)[\\p{Lu}]")?.has_upper_literal);
assert!(!analyze("\\d")?.has_upper_literal);
assert!(!analyze("\\D")?.has_upper_literal);
assert!(!analyze("\\w")?.has_upper_literal);
assert!(!analyze("\\W")?.has_upper_literal);
assert!(!analyze("\\s")?.has_upper_literal);
assert!(!analyze("\\S")?.has_upper_literal);
assert!(!analyze("\\x66")?.has_upper_literal);
assert!(!analyze("\\x6A")?.has_upper_literal);
assert!(!analyze("\\x{00E9}")?.has_upper_literal);
assert!(!analyze("[^a]")?.has_upper_literal);
assert!(!analyze("[ -~]")?.has_upper_literal);
assert!(!analyze("\\p{L}")?.has_upper_literal);
assert!(!analyze("\\p{Nd}")?.has_upper_literal);
// Unsupported binary property still refuses; POSIX [:upper:] now parses and flags smart-case.
assert!(analyze("\\p{Uppercase}")?.has_upper_literal);
assert!(analyze("\\p{Upper}")?.has_upper_literal);
assert!(!analyze("(?i)\\p{Uppercase}")?.has_upper_literal);
assert!(analyze("[[:upper:]]")?.has_upper_literal);
Ok(())
});
}

#[test]
fn analyze_allows_ascii_fast_can_match_newline_dotall_s_and_anchored_start() {
rt::testing::check(|| {
assert!(analyze("foo[0-9]+")?.allows_ascii_fast);
assert!(analyze("\\w+@\\w+\\.\\w+")?.allows_ascii_fast);
assert!(analyze("\\d+\\s+\\bfoo\\b")?.allows_ascii_fast);
assert!(analyze("(?i)status")?.allows_ascii_fast);
assert!(analyze("\\x7f")?.allows_ascii_fast);
assert!(analyze("\\\\p\\{Lu\\}")?.allows_ascii_fast);
assert!(!analyze("café")?.allows_ascii_fast);
assert!(!analyze("(?i)ſ")?.allows_ascii_fast);
assert!(!analyze("(?i)K")?.allows_ascii_fast);
assert!(!analyze("\\x80")?.allows_ascii_fast);
assert!(!analyze("\\x{00ff}")?.allows_ascii_fast);
assert!(!analyze("\\p{Lu}")?.allows_ascii_fast);
assert!(!analyze("[\\p{Lu}]")?.allows_ascii_fast);
assert!(!analyze("\\P{Nd}")?.allows_ascii_fast);
assert!(!analyze("abc")?.can_match_newline);
assert!(!analyze(".")?.can_match_newline);
assert!(analyze("(?s).")?.can_match_newline);
assert!(analyze("(?s:.)")?.can_match_newline);
assert!(!analyze("(?s)(?-s).")?.can_match_newline);
assert!(!analyze("(?s:(?-s:.))")?.can_match_newline);
assert!(analyze("\\s")?.can_match_newline);
assert!(!analyze("\\S")?.can_match_newline);
assert!(analyze("[^a]")?.can_match_newline);
assert!(!analyze("[^\\n]+")?.can_match_newline);
assert!(analyze("\\n")?.can_match_newline);
assert!(analyze("a\nb")?.can_match_newline);
assert!(analyze("\\x0a")?.can_match_newline);
assert!(analyze("\\x{a}")?.can_match_newline);
assert!(analyze("[\\x09-\\x0b]")?.can_match_newline);
assert!(!analyze("a\\\\nb")?.can_match_newline);
assert!(!analyze("(?!\\n)a")?.can_match_newline);
assert!(!analyze("\\n{0}a")?.can_match_newline);
assert!(analyze("\\D")?.can_match_newline);
assert!(!analyze("\\d")?.can_match_newline);
assert!(analyze("\\p{Cc}")?.can_match_newline);
let mdot: Matcher = Matcher::compile("(?s)a.b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(mdot.matches("a\nb") && mdot.matches("axb"));
let mndot: Matcher = Matcher::compile("(?s)a(?-s:.)b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!mndot.matches("a\nb") && mndot.matches("axb"));
let p_anc: Parsed = parse_unicode("^fn ")?;
assert!(p_anc.info().anchored_start);
assert!(lits_eq(&p_anc.info().lead_literals, &vec![Str::lit("fn ")]));
let m_anc: Matcher = Matcher::from_parsed(&p_anc, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_anc, "fn main"), Some(Span { lo: 0, hi: 3 })));
assert!(matches!(find(&m_anc, "x fn main"), None));
assert!(!analyze("fn ")?.anchored_start);
assert!(analyze("^foo|^bar")?.anchored_start);
let p_mix: Parsed = parse_unicode("^foo|bar")?;
assert!(!p_mix.anchored && p_mix.mixed_anchor && p_mix.has_choice && !p_mix.info().anchored_start);
let m_mix: Matcher = Matcher::from_parsed(&p_mix, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!m_mix.has_flat_dfa());
assert!(matches!(find(&m_mix, "foo"), Some(Span { lo: 0, hi: 3 })));
assert!(matches!(find(&m_mix, "xfoo"), None));
assert!(matches!(find(&m_mix, "xbar"), Some(Span { lo: 1, hi: 4 })));
Ok(())
});
}

#[test]
fn analyze_lead_literals_extracts_exact_ast_prefixes_across_groups_repeats_and_64_branch_cap() {
rt::testing::check(|| {
assert!(lits_eq(&analyze("(foo|bar)[0-9]+")?.lead_literals, &vec![Str::lit("foo"), Str::lit("bar")]));
assert_eq!(analyze("(foo|bar)?")?.lead_literals.len() as u64, 0);
assert!(lits_eq(&analyze("(?:a|b|c)")?.lead_literals, &vec![Str::lit("a"), Str::lit("b"), Str::lit("c")]));
assert!(lits_eq(&analyze("((a|b)|c)x")?.lead_literals, &vec![Str::lit("ax"), Str::lit("bx"), Str::lit("cx")]));
assert!(lits_eq(&analyze("pre_(foo|bar)_suf")?.lead_literals, &vec![Str::lit("pre_foo_suf"), Str::lit("pre_bar_suf")]));
assert!(lits_eq(&analyze("https?://")?.lead_literals, &vec![Str::lit("http")]));
assert!(lits_eq(&analyze("a+b")?.lead_literals, &vec![Str::lit("a")]));
assert!(lits_eq(&analyze("a{3}b")?.lead_literals, &vec![Str::lit("aaab")]));
assert!(lits_eq(&analyze("a{3,}b")?.lead_literals, &vec![Str::lit("aaa")]));
assert!(lits_eq(&analyze("a{0}foo")?.lead_literals, &vec![Str::lit("foo")]));
assert!(lits_eq(&analyze("foo\\.bar")?.lead_literals, &vec![Str::lit("foo.bar")]));
assert!(lits_eq(&analyze("\\x66oo")?.lead_literals, &vec![Str::lit("foo")]));
assert!(lits_eq(&analyze("^foo|^bar")?.lead_literals, &vec![Str::lit("foo"), Str::lit("bar")]));
assert!(lits_eq(&analyze("\\bfoo\\b")?.lead_literals, &vec![Str::lit("foo")]));
assert!(lits_eq(&analyze("(foo|)bar")?.lead_literals, &vec![Str::lit("foobar"), Str::lit("bar")]));
assert!(lits_eq(&analyze("foo(?i)bar")?.lead_literals, &vec![Str::lit("foo")]));
assert!(lits_eq(&analyze("café")?.lead_literals, &vec![Str::lit("café")]));
assert!(lits_eq(&analyze("a[\\[]b|c")?.lead_literals, &vec![Str::lit("a[b"), Str::lit("c")]));
assert_eq!(analyze("(?i)foo")?.lead_literals.len() as u64, 0);
assert_eq!(analyze("(?i)(foo|bar)")?.lead_literals.len() as u64, 0);
assert_eq!(analyze("(?i:foo)|bar")?.lead_literals.len() as u64, 0);
assert_eq!(analyze("(?i)s")?.lead_literals.len() as u64, 0);
assert_eq!(analyze("(?i)k")?.lead_literals.len() as u64, 0);
assert_eq!(analyze("a*b")?.lead_literals.len() as u64, 0);
assert_eq!(analyze("foo|")?.lead_literals.len() as u64, 0);
assert_eq!(analyze("")?.lead_literals.len() as u64, 0);
assert_eq!(analyze("[0-9]+foo")?.lead_literals.len() as u64, 0);
assert_eq!(analyze("^")?.lead_literals.len() as u64, 0);
// 64 branches succeed; 65 branches bail cleanly to empty.
let mut b64: Str = Str::lit("x0");
for i in 1u64..64 {
b64.push_str(&rt::text(&[&"|x", &i]));
}
assert_eq!(analyze(&b64)?.lead_literals.len() as u64, 64);
b64.push_str("|x64");
assert_eq!(analyze(&b64)?.lead_literals.len() as u64, 0);
assert_eq!(analyze("(a|b){6}")?.lead_literals.len() as u64, 64);
assert_eq!(analyze("(a|b){7}")?.lead_literals.len() as u64, 64);
Ok(())
});
}

#[test]
fn analyze_required_literal_sets_extracts_exact_ascii_alt_runs_from_ast() {
rt::testing::check(|| {
let g1: Vec<Vec<Str>> = parse_runtime("svc-(0[0-9]|1[0-5]).*ms=[89][0-9]{2}")?.required_literal_sets();
assert!(g1.len() == 1 && lits_eq(&rt::clone_vec(&g1[0]), &vec![Str::lit("ms=8"), Str::lit("ms=9")]));
let g2: Vec<Vec<Str>> = parse_runtime("svc-(0[0-9]|1[0-5]).*ms=[8-9][0-9]{2}")?.required_literal_sets();
assert!(g2.len() == 1 && lits_eq(&rt::clone_vec(&g2[0]), &vec![Str::lit("ms=8"), Str::lit("ms=9")]));
let g3: Vec<Vec<Str>> = parse_runtime("svc-(0[0-9]|1[0-5]).*ms=(?:8|9)[0-9]{2}")?.required_literal_sets();
assert!(g3.len() == 1 && lits_eq(&rt::clone_vec(&g3[0]), &vec![Str::lit("ms=8"), Str::lit("ms=9")]));
let g4: Vec<Vec<Str>> = parse_runtime("svc-[01][0-9].*ms=[89][0-9]{2}")?.required_literal_sets();
assert_eq!(g4.len() as u64, 2);
assert!(lits_eq(&rt::clone_vec(&g4[0]), &vec![Str::lit("svc-0"), Str::lit("svc-1")]) && lits_eq(&rt::clone_vec(&g4[1]), &vec![Str::lit("ms=8"), Str::lit("ms=9")]));
let g5: Vec<Vec<Str>> = parse_runtime("ms=[89]+x")?.required_literal_sets();
assert!(g5.len() == 1 && lits_eq(&rt::clone_vec(&g5[0]), &vec![Str::lit("ms=8"), Str::lit("ms=9")]));
let g6: Vec<Vec<Str>> = parse_runtime("ms=[89]{2}x")?.required_literal_sets();
assert!(g6.len() == 1 && lits_eq(&rt::clone_vec(&g6[0]), &vec![Str::lit("ms=88x"), Str::lit("ms=89x"), Str::lit("ms=98x"), Str::lit("ms=99x")]));
let g7: Vec<Vec<Str>> = parse_runtime("a(bc|de)+")?.required_literal_sets();
assert!(g7.len() == 1 && lits_eq(&rt::clone_vec(&g7[0]), &vec![Str::lit("abc"), Str::lit("ade")]));
let g8: Vec<Vec<Str>> = parse_runtime("ab[--a]")?.required_literal_sets();
assert!(g8.len() == 1 && lits_eq(&rt::clone_vec(&g8[0]), &vec![Str::lit("ab-"), Str::lit("aba")]));
let g9: Vec<Vec<Str>> = parse_runtime("(?x) svc- (0[0-9]|1[0-5]) .* ms=[89][0-9]{2}")?.required_literal_sets();
assert!(g9.len() == 1 && lits_eq(&rt::clone_vec(&g9[0]), &vec![Str::lit("ms=8"), Str::lit("ms=9")]));
let g10: Vec<Vec<Str>> = parse_runtime("((?:foo|bar).*)+")?.required_literal_sets();
assert!(g10.len() == 1 && lits_eq(&rt::clone_vec(&g10[0]), &vec![Str::lit("foo"), Str::lit("bar")]));
assert_eq!(parse_runtime("((?:foo|bar).*)*")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("ms=[89]?")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("ms=[89]*")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("ms=[89]{0,2}")?.required_literal_sets().len() as u64, 0);
assert!(matches!(parse_runtime("ms=[89]{,2}"), Err(_)));
assert_eq!(parse_runtime("ms=[0-9]")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("svc-.*ms=[89]|other")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("(?:foo|)")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("foo(?![89])")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("ab(?![89])cd")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("ab(?![0-9])[89]")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("ms=[\\n8]")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("(?i:ms)=[89]")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("(?i:ok)=[89]")?.required_literal_sets().len() as u64, 0);
let g_fold: Vec<Vec<Str>> = parse_runtime("(?-u:(?i:ab))=[89]")?.required_literal_sets();
assert!(g_fold.len() == 1 && g_fold[0].len() == 8);
let g_x38: Vec<Vec<Str>> = parse_runtime_bytes("ms=[\\x38\\x39]")?.required_literal_sets();
assert!(g_x38.len() == 1 && lits_eq(&rt::clone_vec(&g_x38[0]), &vec![Str::lit("ms=8"), Str::lit("ms=9")]));
assert_eq!(parse_runtime_bytes("ms=[\\x80\\x81]")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("ab(?:foo|bar){2}{0}z")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("ab(?:foo|bar){ 0,1}z")?.required_literal_sets().len() as u64, 0);
let g_dig: Vec<Vec<Str>> = parse_runtime("ab[[:digit:]](?:foo|bar)")?.required_literal_sets();
assert!(g_dig.len() == 1 && lits_eq(&rt::clone_vec(&g_dig[0]), &vec![Str::lit("foo"), Str::lit("bar")]));
let g_msg: Vec<Vec<Str>> = parse_runtime("\"msg\":\"[^\"]*(?:failed|timeout|error)[^\"]*\"")?.required_literal_sets();
assert!(g_msg.len() == 1 && lits_eq(&rt::clone_vec(&g_msg[0]), &vec![Str::lit("failed"), Str::lit("timeout"), Str::lit("error")]));
// Standalone repeated choices carry their body's exact ASCII arm set through repeats.
let g_r1: Vec<Vec<Str>> = parse_runtime("(?:foo|bar)+")?.required_literal_sets();
assert!(g_r1.len() == 1 && lits_eq(&rt::clone_vec(&g_r1[0]), &vec![Str::lit("foo"), Str::lit("bar")]));
let g_r2: Vec<Vec<Str>> = parse_runtime("((?:foo|bar)){2,5}")?.required_literal_sets();
assert!(g_r2.len() == 1 && lits_eq(&rt::clone_vec(&g_r2[0]), &vec![Str::lit("foo"), Str::lit("bar")]));
let g_r3: Vec<Vec<Str>> = parse_runtime("(?:err|warn|fail){2}")?.required_literal_sets();
assert!(g_r3.len() == 1 && lits_eq(&rt::clone_vec(&g_r3[0]), &vec![Str::lit("err"), Str::lit("warn"), Str::lit("fail")]));
let g_r3b: Vec<Vec<Str>> = parse_runtime("(?:err|warn|fail){2,3}")?.required_literal_sets();
assert!(g_r3b.len() == 1 && lits_eq(&rt::clone_vec(&g_r3b[0]), &vec![Str::lit("err"), Str::lit("warn"), Str::lit("fail")]));
let g_r4: Vec<Vec<Str>> = parse_runtime("((?:err|warn|fail){2})+")?.required_literal_sets();
assert!(g_r4.len() == 1 && lits_eq(&rt::clone_vec(&g_r4[0]), &vec![Str::lit("err"), Str::lit("warn"), Str::lit("fail")]));
assert_eq!(parse_runtime("(?:foo|bar)*")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("(?:foo|bar){0,2}")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("(?:foo|bar){0}")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("(?:a|b)+")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("(?:a|b|c){2}")?.required_literal_sets().len() as u64, 0);
// Unwrapped Part.Repeat roots expand inner exact repeats matching anchored Part.Series roots.
let g_r5: Vec<Vec<Str>> = parse_runtime("((?:ab|cd){2})+")?.required_literal_sets();
let g_r5a: Vec<Vec<Str>> = parse_runtime("^((?:ab|cd){2})+")?.required_literal_sets();
assert!(g_r5.len() == 1 && lits_eq(&rt::clone_vec(&g_r5[0]), &vec![Str::lit("abab"), Str::lit("abcd"), Str::lit("cdab"), Str::lit("cdcd")]));
assert!(g_r5a.len() == 1 && lits_eq(&rt::clone_vec(&g_r5a[0]), &rt::clone_vec(&g_r5[0])));
let g_r6: Vec<Vec<Str>> = parse_runtime("([ab]{3})+")?.required_literal_sets();
let g_r6a: Vec<Vec<Str>> = parse_runtime("^([ab]{3})+")?.required_literal_sets();
assert!(g_r6.len() == 1 && lits_eq(&rt::clone_vec(&g_r6[0]), &vec![Str::lit("aaa"), Str::lit("aab"), Str::lit("aba"), Str::lit("abb"), Str::lit("baa"), Str::lit("bab"), Str::lit("bba"), Str::lit("bbb")]));
assert!(g_r6a.len() == 1 && lits_eq(&rt::clone_vec(&g_r6a[0]), &rt::clone_vec(&g_r6[0])));
let g_r7: Vec<Vec<Str>> = parse_runtime("((?:foo|bar){2}){2}")?.required_literal_sets();
let g_r7a: Vec<Vec<Str>> = parse_runtime("^((?:foo|bar){2}){2}")?.required_literal_sets();
assert!(g_r7.len() == 1 && lits_eq(&rt::clone_vec(&g_r7[0]), &vec![Str::lit("foofoo"), Str::lit("foobar"), Str::lit("barfoo"), Str::lit("barbar")]));
assert!(g_r7a.len() == 1 && lits_eq(&rt::clone_vec(&g_r7a[0]), &rt::clone_vec(&g_r7[0])));
let g_r8: Vec<Vec<Str>> = parse_runtime("((?:foo|bar){2})+")?.required_literal_sets();
assert!(g_r8.len() == 1 && lits_eq(&rt::clone_vec(&g_r8[0]), &vec![Str::lit("foofoo"), Str::lit("foobar"), Str::lit("barfoo"), Str::lit("barbar")]));
assert_eq!(parse_runtime("((?:a|b){2})+")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("((?:ab|cd){2})*")?.required_literal_sets().len() as u64, 0);
assert_eq!(parse_runtime("((?:foo){3})+")?.required_literal_sets().len() as u64, 0);
// Capped exact `{m}` repeats in `Part.Series` still name their body's arm set and match `{m,m+1}`.
let g_c1: Vec<Vec<Str>> = parse_runtime("svc-.*(?:err|warn|fail){2}")?.required_literal_sets();
assert!(g_c1.len() == 1 && lits_eq(&rt::clone_vec(&g_c1[0]), &vec![Str::lit("err"), Str::lit("warn"), Str::lit("fail")]));
let g_c1b: Vec<Vec<Str>> = parse_runtime("svc-.*(?:err|warn|fail){2,3}")?.required_literal_sets();
assert!(g_c1b.len() == 1 && lits_eq(&rt::clone_vec(&g_c1b[0]), &vec![Str::lit("err"), Str::lit("warn"), Str::lit("fail")]));
let g_c2: Vec<Vec<Str>> = parse_runtime("svc-.*(?:foo|bar){4}")?.required_literal_sets();
assert!(g_c2.len() == 1 && lits_eq(&rt::clone_vec(&g_c2[0]), &vec![Str::lit("foo"), Str::lit("bar")]));
let g_c2b: Vec<Vec<Str>> = parse_runtime("svc-.*(?:foo|bar){4,5}")?.required_literal_sets();
assert!(g_c2b.len() == 1 && lits_eq(&rt::clone_vec(&g_c2b[0]), &vec![Str::lit("foo"), Str::lit("bar")]));
let g_c3: Vec<Vec<Str>> = parse_runtime("svc-.*(?:foo|bar){9}")?.required_literal_sets();
assert!(g_c3.len() == 1 && lits_eq(&rt::clone_vec(&g_c3[0]), &vec![Str::lit("foo"), Str::lit("bar")]));
let g_c3b: Vec<Vec<Str>> = parse_runtime("svc-.*(?:foo|bar){9,10}")?.required_literal_sets();
assert!(g_c3b.len() == 1 && lits_eq(&rt::clone_vec(&g_c3b[0]), &vec![Str::lit("foo"), Str::lit("bar")]));
let g_c4: Vec<Vec<Str>> = parse_runtime("ab(?:err|warn|fail){2}")?.required_literal_sets();
assert!(g_c4.len() == 1 && lits_eq(&rt::clone_vec(&g_c4[0]), &vec![Str::lit("aberr"), Str::lit("abwarn"), Str::lit("abfail")]));
let g_c4b: Vec<Vec<Str>> = parse_runtime("ab(?:err|warn|fail){2,3}")?.required_literal_sets();
assert!(g_c4b.len() == 1 && lits_eq(&rt::clone_vec(&g_c4b[0]), &vec![Str::lit("aberr"), Str::lit("abwarn"), Str::lit("abfail")]));
let g_c5: Vec<Vec<Str>> = parse_runtime("ab(?:err|warn|fail){2}z")?.required_literal_sets();
assert!(g_c5.len() == 1 && lits_eq(&rt::clone_vec(&g_c5[0]), &vec![Str::lit("aberr"), Str::lit("abwarn"), Str::lit("abfail")]));
let g_c6: Vec<Vec<Str>> = parse_runtime("(?:foo|bar|baz)(?:err|warn|fail){2}")?.required_literal_sets();
assert_eq!(g_c6.len() as u64, 2);
assert!(lits_eq(&rt::clone_vec(&g_c6[0]), &vec![Str::lit("foo"), Str::lit("bar"), Str::lit("baz")]) && lits_eq(&rt::clone_vec(&g_c6[1]), &vec![Str::lit("err"), Str::lit("warn"), Str::lit("fail")]));
let long_a: Str = rt::text::repeat("a", 35);
let long_b: Str = rt::text::repeat("b", 35);
let g_lim: Vec<Vec<Str>> = parse_runtime(&rt::text(&[&"ab(?:", &long_a, &"|", &long_b, &"){2}"]))?.required_literal_sets();
assert!(g_lim.len() == 1 && lits_eq(&rt::clone_vec(&g_lim[0]), &vec![rt::text(&[&"ab", &long_a]), rt::text(&[&"ab", &long_b])]));
Ok(())
});
}

#[test]
fn word_option_unicode_ascii_u_case_folding_and_differential_parity_with_bgrep_w() {
rt::testing::check(|| {
// Unicode boundaries: café / éfoo / fooé
let mcaf: Matcher = Matcher::compile("caf", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mcaf, "café"), None));
assert!(matches!(find(&mcaf, "caf-bar"), Some(Span { lo: 0, hi: 3 })));
let mfoo: Matcher = Matcher::compile("foo", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mfoo, "éfoo"), None));
assert!(matches!(find(&mfoo, "fooé"), None));
assert!(matches!(find(&mfoo, "—foo—"), Some(Span { lo: 3, hi: 6 })));
let mcafe: Matcher = Matcher::compile("café", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mcafe, "xx café! yy"), Some(Span { lo: 3, hi: 8 })));
assert!(matches!(find(&mcafe, "caféx"), None));
// Case-folded Unicode word matching (long-s & accented).
let mst: Matcher = Matcher::compile("(?i)status", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mst, "STATUS!"), Some(Span { lo: 0, hi: 6 })));
assert!(matches!(find(&mst, "ſtatus!"), Some(Span { lo: 0, hi: 7 })));
assert!(matches!(find(&mst, "STATUSx"), None));
assert!(matches!(find(&Matcher::compile("(?i)caf", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "CAFÉ"), None));
assert!(matches!(find(&Matcher::compile("(?i)caf", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "CAF!"), Some(Span { lo: 0, hi: 3 })));
// ASCII boundaries via inline (?-u) and Matcher.compile_with_unicode(..., ascii(), word: true).
let mfoo_a: Matcher = Matcher::compile("(?-u)foo", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&mfoo_a, "éfoo"), Some(Span { lo: 2, hi: 5 })));
assert!(matches!(find(&mfoo_a, "fooé"), Some(Span { lo: 0, hi: 3 })));
let mcaf_a: Matcher = Matcher::compile_with_unicode("caf", &ascii(), CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(mcaf_a.fast);
assert!(matches!(find(&mcaf_a, "café"), Some(Span { lo: 0, hi: 3 })));
// Inner \b compatibility and mixed Unicode/ASCII refusal.
assert!(matches!(find(&Matcher::compile("\\bfoo\\b", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "foo!"), Some(Span { lo: 0, hi: 3 })));
assert!(matches!(find(&Matcher::compile("(?-u)\\bcaf\\b", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "café"), Some(Span { lo: 0, hi: 3 })));
assert!((match 'try_66: {
let _ = match Matcher::compile("(?-u:\\bcaf\\b)", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_66 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }));
// Differential parity against ref_word_spans (bgrep's regex_longest_word_end algorithm).
let pats: [Str; 13] = [Str::lit("foo"), Str::lit("foo|foo-"), Str::lit("foo-|foo"), Str::lit("foo|foo-?"), Str::lit("[a-z]+-?"), Str::lit("a+|a+-"), Str::lit("foo([^)]+bar)?"), Str::lit("a|a-|a-b|a-b-"), Str::lit("^foo-?"), Str::lit("-?"), Str::lit("a*"), Str::lit("."), Str::lit("b?")];
let inputs: [Str; 12] = [Str::new(), Str::lit("foo"), Str::lit("foo-bar"), Str::lit("foo-"), Str::lit("foo- bar"), Str::lit("xfoo-bar"), Str::lit("abc-def"), Str::lit("a-b-c"), Str::lit("-bar"), Str::lit("a "), Str::lit("-a-"), Str::lit("éx —x café éfoo fooé")];
for pi in 0u64..13 {
let base: Matcher = Matcher::compile(&pats[pi as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mw: Matcher = Matcher::compile(&pats[pi as usize], CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
for ii in 0u64..12 {
let b: Vec<u8> = text_buf(&inputs[ii as usize]);
let want: Vec<Span> = ref_word_spans(&base, &b, true);
let got: Vec<Span> = find_all_bytes(&mw, &b);
assert!(spans_eq(&got, &want));
assert!(is_match_bytes(&mw, &b) == (!want.is_empty()));
assert!(is_match(&mw, &inputs[ii as usize]) == (!want.is_empty()));
}
}
// Lead-skip past word-preceded hit, anchored alternation, and 20-scalar slow-fallback parity.
assert!(matches!(find(&mst, "aSTATUS! STATUS!"), Some(Span { lo: 9, hi: 15 })));
assert!(matches!(find(&Matcher::compile("^foo|^bar", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "bar!"), Some(Span { lo: 0, hi: 3 })));
assert!(matches!(find(&Matcher::compile("^foo|^bar", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "barx"), None));
assert!(matches!(find(&Matcher::compile("^foo|^bar", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, " bar"), None));
assert!(matches!(find(&Matcher::compile("a|ab", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "ab "), Some(Span { lo: 0, hi: 2 })));
assert!(matches!(find(&Matcher::compile("a|ab", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "abc"), None));
assert!(matches!(find(&Matcher::compile("", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, ""), Some(Span { lo: 0, hi: 0 })));
assert!(matches!(find(&Matcher::compile("", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "a"), None));
let dashes: Str = Str::lit("————————————————————x");
let md: Matcher = Matcher::compile(".", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let bd: Vec<u8> = text_buf(&dashes);
assert!(spans_eq(&find_all_bytes(&md, &bd), &ref_word_spans(&Matcher::compile(".", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, &bd, true)));
// ASCII Matcher.compile_with_unicode(..., word: true) differential parity on Unicode text.
let mwa: Matcher = Matcher::compile_with_unicode("foo|foo-?", &ascii(), CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let bu: Vec<u8> = text_buf("éfoo fooé foo-bar foo- é");
assert!(spans_eq(&find_all_bytes(&mwa, &bu), &ref_word_spans(&Matcher::compile_with_unicode("foo|foo-?", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, &bu, false)));
// Whole-word `-w` (`word: true`) requires valid UTF-8 non-word scalars or BOF/EOF on both sides
// (matching `rg 16.0.0 -w`), while explicit `\b` still treats invalid UTF-8 as non-word.
let mut bad: Vec<u8> = vec![0xff];
push_str_bytes(&mut bad, "foo");
bad.push(0xff);
assert!(matches!(find_bytes(&mfoo, &bad), None));
assert!(matches!(find_bytes(&Matcher::compile("\\bfoo\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, &bad), Some(Span { lo: 1, hi: 4 })));
assert!(matches!(find_bytes(&Matcher::compile("foo$", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, &bad), None));
let mut a_bad: Vec<u8> = text_buf("a");
a_bad.push(0xff);
push_str_bytes(&mut a_bad, "foo");
assert!(matches!(find_bytes(&mfoo, &a_bad), None));
let mut a_sp_bad: Vec<u8> = text_buf("a");
a_sp_bad.push(0xff);
push_str_bytes(&mut a_sp_bad, " foo");
assert!(matches!(find_bytes(&mfoo, &a_sp_bad), Some(Span { lo: 3, hi: 6 })));
Ok(())
});
}

pub(crate) fn parse_fails(text: &str) -> bool {
match 'try_69: {
let _ = match parse_unicode(text) { Ok(v) => v, Err(e) => break 'try_69 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }
}

#[test]
fn lane1_capture_groups_numbered_named_p_n_n_non_capturing_limits_and_duplicates() {
rt::testing::check(|| {
let p0: Parsed = parse_unicode("(?:foo)bar")?;
assert!(p0.captures == 0 && p0.capture_names.is_empty() && !p0.has_choice);
let p1: Parsed = parse_unicode("(?<a>(?<b>x)(c))(?P<tail>y)")?;
assert!(p1.captures == 4 && p1.capture_names.len() == 4);
assert!(p1.capture_names[0] == "a" && p1.capture_names[1] == "b");
assert!(p1.capture_names[2] == "" && p1.capture_names[3] == "tail");
// Verify Part.Capture nodes carry open-paren 1-based indices and names.
let mut seen: u64 = 0;
for i in 0..p1.parts.len() as u64 {
if let Part::Capture { idx, name, body: _ } = &p1.parts[i as usize] {
seen = seen + 1;
if *idx == 1 {
assert_eq!(AsRef::<str>::as_ref(&name), "a");
} else if *idx == 2 {
assert_eq!(AsRef::<str>::as_ref(&name), "b");
} else if *idx == 3 {
assert_eq!(AsRef::<str>::as_ref(&name), "");
} else if *idx == 4 {
assert_eq!(AsRef::<str>::as_ref(&name), "tail");
} else {
assert!(false);
}
}
}
assert_eq!(seen, 4);
// Transparent DFA lowering preserves matching, prefilters, lead literals, and smart-case.
let m: Matcher = Matcher::from_parsed(&p1, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m.matches("xcy") && !m.matches("xy"));
assert!(matches!(find(&m, "zzxcyqq"), Some(Span { lo: 2, hi: 5 })));
assert!(lits_eq(&analyze("(?P<FOO>bar|baz)_1")?.lead_literals, &vec![Str::lit("bar_1"), Str::lit("baz_1")]));
assert!(!analyze("(?P<FOO>bar)")?.has_upper_literal);
assert!(analyze("(?P<foo>Bar)")?.has_upper_literal);
assert!(whole_uni("(?<_id_1>ab)(?:cd)(?P<X9>ef)", "abcdef"));
assert!(parse_unicode("()")?.captures == 1 && whole_uni("()", ""));
// Duplicate & malformed names, lookbehind, and backreferences are refused cleanly.
assert!(parse_fails("(?<x>a)(?<x>b)"));
assert!(parse_fails("(?P<x>a)(?<x>b)"));
assert!(parse_fails("(?<a>(?<a>x))"));
assert!(parse_fails("(?<>a)"));
assert!(parse_fails("(?P<>a)"));
assert!(parse_fails("(?<1a>a)"));
assert!(parse_fails("(?<a-b>a)"));
assert!(parse_fails("(?<foo"));
assert!(parse_fails("(?P=foo)"));
assert!(parse_fails("(?<=a)b"));
assert!(parse_fails("(?<!a)b"));
assert!(parse_fails("(?=a)b"));
// Exact 64-capture cap (non-capturing groups do not consume capture slots).
let mut g64: Str = Str::new();
for _i in 0u64..64 {
g64.push_str("(a)");
}
let mut g64_nc: Str = g64.clone();
g64_nc.push_str("(?:b)");
assert_eq!(parse_unicode(&g64)?.captures, 64);
assert_eq!(parse_unicode(&g64_nc)?.captures, 64);
g64.push_str("(a)");
assert!(parse_fails(&g64));
Ok(())
});
}

#[test]
fn lane1_lazy_quantifiers_and_u_swap_greed_ast_flags_and_refusal_in_flat_dfa() {
rt::testing::check(|| {
let pats: [Str; 6] = [Str::lit("a*?"), Str::lit("a+?"), Str::lit("a??"), Str::lit("a{1,3}?"), Str::lit("a{2,}?"), Str::lit("a{3}?")];
for i in 0u64..6 {
let p: Parsed = parse_unicode(&pats[i as usize])?;
assert!(p.has_lazy);
assert!(matches!(p.parts[p.root as usize], Part::Repeat { lazy: true, .. }));
let ml: Matcher = Matcher::compile(&pats[i as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!ml.has_flat_dfa());
}
// (?U) flips default greediness; '?' flips it back; possessive stays non-lazy.
let pu: Parsed = parse_unicode("(?U)a*")?;
assert!(pu.has_lazy && matches!(pu.parts[pu.root as usize], Part::Repeat { lazy: true, .. }));
let pu_flip: Parsed = parse_unicode("(?U)a*?")?;
assert!(!pu_flip.has_lazy && matches!(pu_flip.parts[pu_flip.root as usize], Part::Repeat { lazy: false, .. }));
assert!(whole_uni("(?U)a*?", "aaa"));
let pu_pos: Parsed = parse_unicode("(?U)a++")?;
assert!(!pu_pos.has_lazy && matches!(pu_pos.parts[pu_pos.root as usize], Part::Repeat { possessive: true, lazy: false, .. }));
assert!(whole_uni("(?U)(?-U)a+", "aaa"));
let pu_scope: Parsed = parse_unicode("(?U:a*)b*")?;
assert!(pu_scope.has_lazy);
let Part::Series(kids) = &pu_scope.parts[pu_scope.root as usize] else { panic!("pattern assertion failed") };
assert_eq!(kids.len() as u64, 2);
assert!(matches!(pu_scope.parts[kids[0] as usize], Part::Repeat { lazy: true, .. }));
assert!(matches!(pu_scope.parts[kids[1] as usize], Part::Repeat { lazy: false, .. }));
assert!(!parse_unicode("(?U)abc")?.has_lazy);
assert!(parse_fails("a*??") && parse_fails("a*+?") && parse_fails("a*?+"));
// Ordered Mealy splitter honors lazy fork priority on total patterns.
let c_min: Compiled = pattern_unicode("a+?|[\\s\\S]")?;
assert_eq!(&*pieces(&c_min, "aaa"), "a|a|a");
let c_bnd: Compiled = pattern_unicode("a{1,3}?|[\\s\\S]")?;
assert_eq!(&*pieces(&c_bnd, "aaa"), "a|a|a");
let c_ug: Compiled = pattern_unicode("(?U)a+|[\\s\\S]")?;
assert_eq!(&*pieces(&c_ug, "aaa"), "a|a|a");
Ok(())
});
}

#[test]
fn lane1_inline_m_x_free_spacing_combined_flags_and_comments() {
rt::testing::check(|| {
let pm: Parsed = parse_unicode("(?m)^foo$")?;
assert!(pm.has_multiline && !pm.anchored && !pm.mixed_anchor);
let Part::Series(kids) = &pm.parts[pm.root as usize] else { panic!("pattern assertion failed") };
assert_eq!(kids.len() as u64, 5);
assert!(matches!(pm.parts[kids[0] as usize], Part::LineStart(_)));
assert!(matches!(pm.parts[kids[4] as usize], Part::LineEnd(_)));
let mm: Matcher = Matcher::compile("(?m)^foo$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!mm.has_flat_dfa());
assert!(matches!(find(&mm, "bar\nfoo\nbaz"), Some(Span { lo: 4, hi: 7 })));
assert_eq!(&*split("(?m)^a|.", "a"), "REFUSED");
// Mid-pattern (?m)^, non-multiline ^, and \A all compile cleanly (non-front routed to PikeVM).
assert!(parse_unicode("(?m)a\n^b")?.has_multiline);
assert!(!is_match(&Matcher::compile("a^b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "ab") && !is_match(&Matcher::compile("a\\Ab", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "ab"));
// \A and \z stay text anchors even inside (?m); (?-m:...) restores text anchors.
let p_az: Parsed = parse_unicode("(?m)\\Afoo\\z")?;
assert!(!p_az.has_multiline && p_az.anchored);
assert!(Matcher::from_parsed(&p_az, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("foo"));
let p_unm: Parsed = parse_unicode("(?m)(?-m:^foo$)")?;
assert!(!p_unm.has_multiline && p_unm.anchored);
assert!(Matcher::from_parsed(&p_unm, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("foo"));
// (?x) free-spacing skips ASCII whitespace & #...\n / #...EOF outside [...].
let mx: Matcher = Matcher::compile("(?x)\n  foo   # first word\n  \\    # literal space\n  \\#    # literal hash\n  bar { 2 , 3 } # EOF comment", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(mx.matches("foo #barrr") && !mx.matches("foo#barrr") && !mx.matches("foo #bar"));
assert!(whole_uni("(?x) a + b ?", "aaab"));
assert!(parse_unicode("(?x) a * ?")?.has_lazy);
// Whitespace and # stay literal inside [...].
let mxc: Matcher = Matcher::compile("(?x)[a b#c]+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(mxc.matches("a b#c") && !mxc.matches("d"));
// Scoped (?x:...) and (?-x) restore literal whitespace.
assert!(whole_uni("(?x: a b ) c", "ab c") && !whole_uni("(?x: a b ) c", "abc"));
assert!(whole_uni("(?x)foo(?-x) bar", "foo bar") && !whole_uni("(?x)foo(?-x) bar", "foobar"));
// Combined flag strings.
let p_all: Parsed = parse_unicode("(?imsxU) ^ a . * $ # all flags")?;
assert!(p_all.has_multiline && p_all.has_lazy && p_all.info().can_match_newline);
assert!(whole_uni("(?isx) a . b ", "A\nB"));
assert!(whole_uni("(?i)(?-i)a", "a") && !whole_uni("(?i)(?-i)a", "A"));
assert!(parse_fails("(?q)a") && parse_fails("(?i-q)a"));
Ok(())
});
}

pub(crate) fn posix_want(name: &str, b: u64) -> bool {
let is_d: bool = b >= 48 && b <= 57;
let is_u: bool = b >= 65 && b <= 90;
let is_l: bool = b >= 97 && b <= 122;
let is_a: bool = is_u || is_l;
let is_g: bool = b >= 33 && b <= 126;
if name == "alnum" {
is_a || is_d
} else if name == "alpha" {
is_a
} else if name == "ascii" {
b < 128
} else if name == "blank" {
b == 9 || b == 32
} else if name == "cntrl" {
b < 32 || b == 127
} else if name == "digit" {
is_d
} else if name == "graph" {
is_g
} else if name == "lower" {
is_l
} else if name == "print" {
b >= 32 && b <= 126
} else if name == "punct" {
is_g && !is_a && !is_d
} else if name == "space" {
(b >= 9 && b <= 13) || b == 32
} else if name == "upper" {
is_u
} else if name == "word" {
is_a || is_d || b == 95
} else if name == "xdigit" {
is_d || (b >= 65 && b <= 70) || (b >= 97 && b <= 102)
} else {
false
}
}

#[test]
fn lane1_all_14_ascii_posix_bracket_classes_negation_smart_case_and_leading() {
rt::testing::check(|| {
let names: [Str; 14] = [Str::lit("alnum"), Str::lit("alpha"), Str::lit("ascii"), Str::lit("blank"), Str::lit("cntrl"), Str::lit("digit"), Str::lit("graph"), Str::lit("lower"), Str::lit("print"), Str::lit("punct"), Str::lit("space"), Str::lit("upper"), Str::lit("word"), Str::lit("xdigit")];
for ni in 0u64..14 {
let nm = &names[ni as usize];
let pos: Matcher = Matcher::compile(&rt::text(&[&"[[:", &nm, &":]]"]), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let neg_u: Matcher = Matcher::compile(&rt::text(&[&"[[:^", &nm, &":]]"]), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
for b in 0u64..128 {
let s: Str = rt::text::from_scalar(b as u32);
let w: bool = posix_want(nm, b);
assert!(pos.matches(&s) == w);
assert!(neg_u.matches(&s) == !w);
}
assert!(!pos.matches("é") && neg_u.matches("é"));
if nm != "ascii" {
let neg_a: Matcher = Matcher::compile(&rt::text(&[&"(?-u)[[:^", &nm, &":]]"]), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!neg_a.matches("é"));
assert!(neg_a.matches("a") == !posix_want(nm, 97));
assert!(neg_a.matches("5") == !posix_want(nm, 53));
}
}
assert!(!whole_uni("(?-u)[[:^ascii:]]", "a") && !whole_uni("(?-u)[[:^ascii:]]", "é"));
assert!(whole_uni("(?-u)[[:^ascii:]a]", "a") && !whole_uni("(?-u)[[:^ascii:]a]", "é"));
assert!(whole_uni("(?i)[[:upper:]]", "a") && whole_uni("(?i)[[:lower:]]", "A"));
assert!(analyze("[[:upper:]]")?.has_upper_literal);
assert!(analyze("[[:^upper:]]")?.has_upper_literal);
assert!(!analyze("(?i)[[:upper:]]")?.has_upper_literal);
assert!(!analyze("[[:lower:]]")?.has_upper_literal);
assert!(!analyze("[[:alpha:]]")?.has_upper_literal);
assert!(analyze("[[:space:]]")?.can_match_newline);
assert!(matches!(analyze("[[:space:]]")?.literal_newline_at, None));
assert!(!analyze("[[:^space:]]")?.can_match_newline);
assert!(analyze("[[:digit:]]")?.allows_ascii_fast);
// Unknown POSIX names and unclosed nested classes refuse; escaped \[ and leading ] work like Rust regex.
assert!(parse_fails("[[:foo:]]") && parse_fails("[[::]]") && parse_fails("[[:^:]]"));
assert!(parse_fails("[a-[:digit:]]"));
assert!(parse_fails("[[:]") && parse_fails("[[:a]"));
assert!(whole_uni("[[:a]]", ":") && whole_uni("[[:a]]", "a") && !whole_uni("[[:a]]", "["));
assert!(whole_uni("[\\[:]", "[") && whole_uni("[\\[:]", ":"));
assert!(whole_uni("[]a]", "]") && whole_uni("[]a]", "a") && !whole_uni("[]a]", "b"));
assert!(!whole_uni("[^]a]", "]") && !whole_uni("[^]a]", "a") && whole_uni("[^]a]", "b"));
assert!(whole_uni("[]]", "]") && !whole_uni("[]]", "a"));
assert!(!whole_uni("[^]]", "]") && whole_uni("[^]]", "a"));
assert!(whole_uni("[]-a]", "]") && whole_uni("[]-a]", "^") && whole_uni("[]-a]", "a"));
assert!(whole_uni("[]-]", "]") && whole_uni("[]-]", "-") && !whole_uni("[]-]", "a"));
assert!(whole_uni("[[:digit:][:lower:]_]+", "a0_z9") && !whole_uni("[[:digit:][:lower:]_]+", "A"));
assert!(parse_fails("[]") && parse_fails("[^]"));
assert!(analyze("[]\\p{Lu}]")?.has_upper_literal);
assert!(analyze("[^]\\p{Lu}]")?.has_upper_literal);
Ok(())
});
}

#[test]
fn lane1_unicode_hex_escapes_a_a_z_and_surrogate_range_checks() {
rt::testing::check(|| {
assert!(whole_uni("\\a", &rt::text::from_scalar(7)));
assert!(whole_uni("\\u0041", "A") && whole_uni("\\u00e9", "é") && whole_uni("\\u6771", "東"));
assert!(whole_uni("\\u{41}", "A") && whole_uni("\\u{000041}", "A") && whole_uni("\\u{1F600}", "😀"));
assert!(whole_uni("\\U00000041", "A") && whole_uni("\\U0001F600", "😀"));
assert_eq!(parse_unicode("\\uD7FF\\uE000\\U0010FFFF")?.text_len, 22);
assert!(whole_uni("[\\u0041-\\u005A]", "M") && !whole_uni("[\\u0041-\\u005A]", "m"));
assert!(whole_uni("(?i)\\u0061", "A") && whole_uni("(?i)\\u{73}", "ſ"));
assert!(analyze("\\u0041")?.has_upper_literal && !analyze("\\u0061")?.has_upper_literal);
assert!(analyze("\\u007f")?.allows_ascii_fast && !analyze("\\u0080")?.allows_ascii_fast);
assert!(!analyze("\\U0001F600")?.allows_ascii_fast);
// Surrogates, > U+10FFFF, and truncated/non-hex forms are refused.
assert!(parse_fails("\\uD800") && parse_fails("\\uDFFF"));
assert!(parse_fails("\\u{D800}") && parse_fails("\\u{DFFF}"));
assert!(parse_fails("\\U0000D800") && parse_fails("\\U0000DFFF"));
assert!(parse_fails("\\u{110000}") && parse_fails("\\u{10000000000000000}"));
assert!(parse_fails("\\U00110000") && parse_fails("\\UFFFFFFFF"));
assert!(parse_fails("\\u12") && parse_fails("\\u123g") && parse_fails("\\u{}") && parse_fails("\\u{41"));
assert!(parse_fails("\\U1234567") && parse_fails("\\U1234567g"));
// \A / \z anchor whole input and are refused inside [...].
let maz: Matcher = Matcher::compile("\\Afoo\\z", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&maz, "foo"), Some(Span { lo: 0, hi: 3 })));
assert!(matches!(find(&maz, "xfoo"), None) && matches!(find(&maz, "foox"), None));
assert!(parse_fails("[\\A]") && parse_fails("[\\z]"));
Ok(())
});
}

#[test]
fn lane1_m_n_up_to_4096_with_pat_node_cost_16384_and_mixed_anchors() {
rt::testing::check(|| {
let mut s200: Str = Str::new();
for _i in 0u64..200 {
s200.push_str("a");
}
let m200: Matcher = Matcher::compile("a{200}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m200.matches(&s200) && !m200.matches("aaa"));
let m_hex: Matcher = Matcher::compile("[0-9a-f]{36,255}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_hex.matches("0123456789abcdef0123456789abcdef0123") && !m_hex.matches("0123"));
assert_eq!(parse_unicode("a{1024}")?.text_len, 7);
assert_eq!(parse_unicode("a{0,1024}")?.text_len, 9);
assert_eq!(parse_unicode("a{500,1524}")?.text_len, 11);
assert_eq!(parse_unicode("a{1024,}")?.text_len, 8);
assert_eq!(parse_unicode("a{4096}")?.text_len, 7);
assert_eq!(parse_unicode("a{1,4096}")?.text_len, 9);
assert!(parse_fails("a{4097}") && parse_fails("a{0,4097}") && parse_fails("a{4097,}"));
assert!(parse_fails("a{1,4098}"));
// Exponential nested repeats fail in O(AST) via pat_node_cost > 16384.
assert!(parse_fails("(a{130}){130}") && parse_fails("(a{200}){200}"));
assert!(parse_fails("((a{100}){100}){2}") && parse_fails("(((?:){100}){100}){100}"));
assert!(parse_fails("((a{64}){64}){64}"));
// Mixed anchors parse with exact metadata.
let pm1: Parsed = parse_unicode("^foo|bar")?;
let pm2: Parsed = parse_unicode("foo|^bar")?;
let pm3: Parsed = parse_unicode("(^foo|bar)baz")?;
assert!(pm1.mixed_anchor && !pm1.anchored && pm1.has_choice);
assert!(pm2.mixed_anchor && !pm2.anchored && pm2.has_choice);
assert!(pm3.mixed_anchor && !pm3.anchored && pm3.has_choice);
assert!(parse_unicode("\\Afoo|bar")?.mixed_anchor);
assert!(parse_unicode("\\Afoo|\\Abar")?.anchored);
assert!(!parse_unicode("\\Afoo|\\Abar")?.mixed_anchor);
Ok(())
});
}

#[test]
fn lane1_patterninfo_literal_newline_at_matches_raw_escaped_newlines_outside() {
rt::testing::check(|| {
assert!(matches!(analyze("a\nb")?.literal_newline_at, Some(1)));
assert!(matches!(analyze("a\\nb")?.literal_newline_at, Some(1)));
assert!(matches!(analyze("a\\x0ab")?.literal_newline_at, Some(1)));
assert!(matches!(analyze("a\\x{0a}b")?.literal_newline_at, Some(1)));
assert!(matches!(analyze("a\\u000ab")?.literal_newline_at, Some(1)));
assert!(matches!(analyze("a\\u{a}b")?.literal_newline_at, Some(1)));
assert!(matches!(analyze("a\\U0000000ab")?.literal_newline_at, Some(1)));
assert!(matches!(analyze("[\\n]")?.literal_newline_at, Some(1)));
assert!(matches!(analyze("[a\nb]")?.literal_newline_at, Some(2)));
assert!(matches!(analyze("[^\\n]+")?.literal_newline_at, None));
assert!(matches!(analyze("[^a\nb]")?.literal_newline_at, None));
assert!(matches!(analyze("[^]\\n]")?.literal_newline_at, None));
assert!(matches!(analyze("a\nb\nc")?.literal_newline_at, Some(1)));
assert!(matches!(analyze("[^\\n]\\n")?.literal_newline_at, Some(5)));
assert!(matches!(analyze("a\\\\nb")?.literal_newline_at, None));
assert!(matches!(analyze("\\s+")?.literal_newline_at, None));
assert!(matches!(analyze("(?s).")?.literal_newline_at, None));
assert!(matches!(analyze("(?x)a\nb # comment\nc")?.literal_newline_at, None));
assert!(matches!(analyze("(?x)a\\nb")?.literal_newline_at, Some(5)));
assert!(matches!(analyze("(?x)[a\nb]")?.literal_newline_at, Some(6)));
Ok(())
});
}

/// `analyze_options(.., true)` used to parse `"(?i)$pattern"`, so every offset it reported counted
/// four bytes the caller never wrote and a maximum-length pattern overflowed the byte budget by
/// those same four. The fold is the parser's starting flag now, so the offsets and a refusal's
/// span index `pattern` itself.
#[test]
fn analyze_options_folds_in_place_so_offsets_and_refusals_index_the_caller_s_pattern() {
rt::testing::check(|| {
assert!(matches!(analyze_options("a\n", true)?.literal_newline_at, Some(1)));
assert!(matches!(analyze_options("a\\n", true)?.literal_newline_at, Some(1)));
assert!(matches!(analyze_options("a\\r", true)?.literal_cr_at, Some(1)));
assert!(matches!(analyze_options("a\\x00", true)?.literal_nul_at, Some(1)));
// The fold still runs from the first atom, only when asked for, and inline (?-i) overrides it.
assert!(analyze("A")?.has_upper_literal);
assert!(analyze_options("A", false)?.has_upper_literal);
assert!(!analyze_options("A", true)?.has_upper_literal);
assert!(analyze_options("(?-i:A)b", true)?.has_upper_literal);
assert!(analyze_options("(?-i)A", true)?.has_upper_literal);
assert!(!analyze_options("(?-i:a)B", true)?.has_upper_literal);
let bracket: Str = Str::lit("[");
let bad: Refused = match 'try_76: {
let _ = match analyze_options(&bracket, true) { Ok(v) => v, Err(e) => break 'try_76 Err(e) };
Ok(Refused { from: 9, to: 9, why: Str::new() })
} { Ok(v) => v, Err(e) => e, };
assert!(bad.from == 0 && bad.to == 1);
assert!(&bracket[bad.from as usize..bad.to as usize] == "[");
Ok(())
});
}

#[test]
fn lanea_patterninfo_literal_cr_at_matches_raw_escaped_range_cr_outside_and_x() {
rt::testing::check(|| {
assert!(matches!(analyze("a\\rb")?.literal_cr_at, Some(1)));
assert!(matches!(analyze("a\\x0db")?.literal_cr_at, Some(1)));
assert!(matches!(analyze("a\\x{d}b")?.literal_cr_at, Some(1)));
assert!(matches!(analyze("a\\u000db")?.literal_cr_at, Some(1)));
assert!(matches!(analyze("a\\U0000000db")?.literal_cr_at, Some(1)));
assert!(matches!(analyze("[\\r]")?.literal_cr_at, Some(1)));
assert!(matches!(analyze("[\\x0b-\\x0f]")?.literal_cr_at, Some(5)));
assert!(matches!(analyze("[\\r\\n]")?.literal_cr_at, Some(1)));
assert!(matches!(analyze("\\n")?.literal_cr_at, None));
assert!(matches!(analyze("[^\\r]+")?.literal_cr_at, None));
assert!(matches!(analyze("[^a\\rb]")?.literal_cr_at, None));
assert!(matches!(analyze("\\s")?.literal_cr_at, None));
assert!(matches!(analyze("(?x)a\rb")?.literal_cr_at, None));
assert!(matches!(analyze("a\\\\rb")?.literal_cr_at, None));
assert!(matches!(analyze("[a-z]+Z\\r")?.literal_cr_at, Some(7)));
Ok(())
});
}

#[test]
fn lanea_patterninfo_literal_alts_is_a_choice_of_plain_literal_runs_only() {
rt::testing::check(|| {
assert!(lits_eq(&analyze("foo|bar")?.literal_alts, &vec![Str::lit("foo"), Str::lit("bar")]));
assert!(lits_eq(&analyze("abc")?.literal_alts, &vec![Str::lit("abc")]));
assert!(lits_eq(&analyze("(?:ab)")?.literal_alts, &vec![Str::lit("ab")]));
assert!(lits_eq(&analyze("(foo|bar)")?.literal_alts, &vec![Str::lit("foo"), Str::lit("bar")]));
assert!(lits_eq(&analyze("a|b|c")?.literal_alts, &vec![Str::lit("a"), Str::lit("b"), Str::lit("c")]));
assert!(lits_eq(&analyze("\\x66oo|bar")?.literal_alts, &vec![Str::lit("foo"), Str::lit("bar")]));
assert!(lits_eq(&analyze("café|naïve")?.literal_alts, &vec![Str::lit("café"), Str::lit("naïve")]));
assert!(lits_eq(&analyze("[a]bc|de")?.literal_alts, &vec![Str::lit("abc"), Str::lit("de")]));
assert_eq!(analyze("a|")?.literal_alts.len() as u64, 0);
assert_eq!(analyze("")?.literal_alts.len() as u64, 0);
assert_eq!(analyze("(?i)a|b")?.literal_alts.len() as u64, 0);
assert_eq!(analyze("a+b")?.literal_alts.len() as u64, 0);
assert_eq!(analyze("a.b")?.literal_alts.len() as u64, 0);
assert_eq!(analyze("\\p{Greek}|a")?.literal_alts.len() as u64, 0);
assert_eq!(analyze("^foo|bar")?.literal_alts.len() as u64, 0);
Ok(())
});
}

#[test]
fn lanea_patterninfo_required_non_ascii_atom_is_one_mandatory_atom_holding_no_ascii_scalar() {
rt::testing::check(|| {
assert!(analyze("\\p{Greek}")?.required_non_ascii_atom);
assert!(analyze("\\p{Greek}+")?.required_non_ascii_atom);
assert!(analyze("\\p{Han}{2,3}")?.required_non_ascii_atom);
assert!(!analyze("\\p{Greek}*")?.required_non_ascii_atom);
assert!(!analyze("\\p{Greek}?")?.required_non_ascii_atom);
assert!(!analyze("\\p{Latin}+")?.required_non_ascii_atom);
assert!(!analyze("\\p{^Greek}+")?.required_non_ascii_atom);
assert!(!analyze("a\\p{Greek}+")?.required_non_ascii_atom);
assert!(!analyze("[\\p{Greek}a]+")?.required_non_ascii_atom);
assert!(!analyze("\\s")?.required_non_ascii_atom);
assert!(!analyze("")?.required_non_ascii_atom);
// `\n` is ASCII: an atom holding it must never earn the ASCII skip, at any repeat count.
assert!(!analyze("\\n")?.required_non_ascii_atom);
assert!(!analyze("\\n{2}")?.required_non_ascii_atom);
assert!(!analyze("[\\n\\p{Greek}]+")?.required_non_ascii_atom);
// Folding rewrites the class at parse time, so the fact must not survive `(?i)`.
assert!(analyze("\\p{Han}{2}")?.required_non_ascii_atom);
assert!(!analyze_options("ſ{2}", true)?.required_non_ascii_atom);
assert!(!analyze_options("K{2}", true)?.required_non_ascii_atom);
assert!(analyze_options("\\p{Greek}{2}", false)?.required_non_ascii_atom);
assert!(analyze_options("\\p{Greek}{2}", true)?.required_non_ascii_atom);
Ok(())
});
}

#[test]
fn lanea_pcre_literal_breaks_read_quoting_comments_nested_classes_and_ranges() {
rt::testing::check(|| {
assert!(matches!(pcre_literal_nl_at("[[a-z]--[x]]"), None));
// PCRE2 has no nested classes: `[^a[b]` closes at the first `]`, so `\n` at byte 6 is literal.
assert!(matches!(pcre_literal_nl_at("[^a[b]\n]"), Some(6)));
assert!(matches!(pcre_literal_nl_at("[^a[b\n]"), None));
assert!(matches!(pcre_literal_nl_at("(?x) foo # comment\n bar"), None));
assert!(matches!(pcre_literal_nl_at("a\\nb"), Some(1)));
assert!(matches!(pcre_literal_nl_at("[\\x0a-\\x0e]"), Some(1)));
assert!(matches!(pcre_literal_nl_at("\\Q\\n\\E"), None));
assert!(matches!(pcre_literal_nl_at("(?#\\n)a"), None));
assert!(matches!(pcre_literal_nl_at("\\p{Cc}"), None));
assert!(matches!(pcre_literal_cr_at("a\\rb"), Some(1)));
assert!(matches!(pcre_literal_cr_at("[\\x0b-\\x0f]"), Some(5)));
assert!(matches!(pcre_literal_cr_at("[^\\r]+"), None));
assert!(matches!(pcre_literal_cr_at("(?x)a\rb"), None));
assert!(matches!(pcre_literal_cr_at("\\Q\\r\\E"), None));
assert!(matches!(pcre_literal_cr_at("(?#\\r)a"), None));
assert!(matches!(pcre_literal_cr_at("\\s\\W"), None));
// `\Q...\E` quotes metacharacters *inside* a class too, and a nested class inherits the
// negation of the class around it.
assert!(matches!(pcre_literal_cr_at("[\\Q[^\\E\\r]"), Some(7)));
assert!(matches!(pcre_literal_cr_at("[\\Q\\r\\E]"), None));
assert!(matches!(pcre_literal_cr_at("[^\\Q]\\E\\n]"), None));
assert!(matches!(pcre_literal_cr_at("[^a[b\\r]c]"), None));
assert!(matches!(pcre_literal_cr_at("[a[b\\r]c]"), Some(4)));
assert!(matches!(pcre_literal_nl_at("[\\Q[^\\E\\n]"), Some(7)));
Ok(())
});
}

#[test]
fn perf_parity_skipkind_byte2_byte3_fold2_fold3_innerskip_bounded_line_bound_fwd64_match_slow_oracle() {
rt::testing::check(|| {
let pats: [Str; 14] = [Str::lit("foo|bar|baz"), Str::lit("error|warn|fatal"), Str::lit("(?i)foo|bar|baz"), Str::lit("(?i)error|warn|fatal"), Str::lit("\\b(?:foo|bar|baz)\\b"), Str::lit("alpha|beta|gamma|delta|omega"), Str::lit("[0-9]{4}-[0-9]{2}-[0-9]{2}"), Str::lit("[A-Z]{4}[0-9]{3}"), Str::lit("[a-z0-9._]+@[a-z0-9.]+\\.[a-z]{2,4}"), Str::lit("(?s)[a-z]+@[a-z]+"), Str::lit("(?i)service"), Str::lit("(?i)kelvin"), Str::lit("(?i:foo)BAR"), Str::lit("[a-z_][a-z0-9_]{12,}")];
let mut pad: Str = Str::new();
for _i in 0u64..20 {
pad.push_str("zzzz 0123456789 _=- ");
}
let mut s_long: Str = pad.clone();
s_long.push_str("\nline two 2026-12-08 alice.smith@example.org ſervice Kelvin ");
s_long.push_str(&pad.clone());
s_long.push_str("FOOBAR foobar xfoo foo WARN error FATAL omega ABCD987 gateway_router_id_42\n");
let mut s_nonl: Str = pad.clone();
s_nonl.push_str("bob_42@sub.io");
let hays: [Str; 6] = [Str::new(), Str::lit("x"), Str::lit("fooBAR FOOBAR foobar foo bar baz ſervice Kelvin"), Str::lit("2026-12-08 billing-worker 12-34-5678"), s_long, s_nonl];
for pi in 0u64..14 {
let m: Matcher = Matcher::compile(&pats[pi as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
for hi in 0u64..6 {
let h = &hays[hi as usize];
let slow: Option<Span> = bytes_search_slow(&m, h.as_bytes(), 0);
let fast: Option<Span> = find_bytes(&m, h.as_bytes());
let same_opt: bool = match (slow, fast) {
(None, None) => true,
(Some(a), Some(b)) => a.lo == b.lo && a.hi == b.hi,
_ => false,
};
assert!(same_opt);
assert!(is_match(&m, h) == matches!(slow, Some(_)));
assert!(is_match_bytes(&m, h.as_bytes()) == matches!(slow, Some(_)));
assert!(m.matches(h) == (match slow {
Some(sp) => sp.lo == 0 && sp.hi == h.len() as u64,
None => false,
}));
}
}
// Verify invalid UTF-8 around inner/skip/fwd64 boundaries matches bytes_search_slow.
let mut raw: Vec<u8> = Vec::new();
for _i in 0u64..80 {
rt::push_byte(&mut raw, 120);
}
rt::push_byte(&mut raw, 0xff);
rt::push_bytes(&mut raw, "2026-12-08".as_bytes());
rt::push_byte(&mut raw, 0x80);
rt::push_bytes(&mut raw, "alpha_beta_gamma_123 foo ".as_bytes());
rt::push_byte(&mut raw, 0xc0);
rt::push_bytes(&mut raw, "a@b.co".as_bytes());
let d = &raw[..];
for pi in 0u64..14 {
let m: Matcher = Matcher::compile(&pats[pi as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let slow: Option<Span> = bytes_search_slow(&m, d, 0);
let fast: Option<Span> = find_bytes(&m, d);
let same_opt: bool = match (slow, fast) {
(None, None) => true,
(Some(a), Some(b)) => a.lo == b.lo && a.hi == b.hi,
_ => false,
};
assert!(same_opt);
assert!(is_match_bytes(&m, d) == matches!(slow, Some(_)));
}
Ok(())
});
}

#[test]
fn regression_inner_start_floor_aligns_utf_8_find_at_guards_from_len_and_refused_spans_keep_utf_8_boundaries() {
rt::testing::check(|| {
// 1. Bounded InnerSkip must not land on a UTF-8 continuation byte and corrupt \b/\B/word: true.
let m_wb: Matcher = Matcher::compile("\\ba?q", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_nwb: Matcher = Matcher::compile("\\Ba?q", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_cw: Matcher = Matcher::compile("a?q", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_pair_wb: Matcher = Matcher::compile("\\b[a-z]{0,3}q0z", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_pair_nwb: Matcher = Matcher::compile("\\B[a-z]{0,3}q0z", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let word_hays: [Str; 5] = [Str::lit("αq"), Str::lit("éq"), Str::lit("ſq"), Str::lit("Kq"), Str::lit("中q")];
for i in 0u64..5 {
let h = &word_hays[i as usize];
assert!(!is_match(&m_wb, h) && matches!(find(&m_wb, h), None));
assert!(is_match(&m_nwb, h) && matches!(find(&m_nwb, h), Some(_)));
assert!(!is_match(&m_cw, h) && matches!(find(&m_cw, h), None));
let mut w1: PikeWork = pike_work_for(&m_wb.prog);
let mut w2: PikeWork = pike_work_for(&m_nwb.prog);
let mut w3: PikeWork = pike_work_for(&m_cw.prog);
assert!(matches!(pike_find_first_bytes(&m_wb.prog, &m_wb.alphabet, &mut w1, h.as_bytes(), 0), None));
assert!(matches!(pike_find_first_bytes(&m_nwb.prog, &m_nwb.alphabet, &mut w2, h.as_bytes(), 0), Some(_)));
assert!(matches!(pike_find_first_bytes(&m_cw.prog, &m_cw.alphabet, &mut w3, h.as_bytes(), 0), None));
}
// 4-byte non-word emoji before 'q' is a real word boundary.
assert!(is_match(&m_wb, "😀q") && matches!(find(&m_wb, "😀q"), Some(Span { lo: 4, hi: 5 })));
assert!(!is_match(&m_nwb, "😀q") && matches!(find(&m_nwb, "😀q"), None));
assert!(!is_match(&m_pair_wb, "é中q0z") && is_match(&m_pair_nwb, "é中q0z"));
// 2. find_at / search_slow / bytes_search_slow / bytes_search_fwd64 return None when from > len.
let m_over: Matcher = Matcher::compile("[a-z_][a-z0-9_]{12,}|", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!m_over.has_flat_dfa());
assert!(matches!(find_at(&m_over, "abc", 4), None));
assert!(matches!(find_at(&m_over, "abc", 100), None));
assert!(matches!(search_slow(&m_over, "abc", 10), None));
assert!(matches!(bytes_search_slow(&m_over, b"abc", 10), None));
assert!(matches!(bytes_search_fwd64(&m_over, b"abc", 10), None));
let m_over_wb: Matcher = Matcher::compile("a[ab]{10}\\b|\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_at(&m_over_wb, "abc", 10), None));
assert!(matches!(bytes_search_slow(&m_over_wb, b"abc", 10), None));
// 3. Refused { from, to } always lies on valid UTF-8 scalar boundaries.
let bad_pats: [Str; 4] = [Str::lit("(?-ſ"), Str::lit("\\x{É"), Str::lit("\\é"), Str::lit("\\xaK")];
for i in 0u64..4 {
let p = &bad_pats[i as usize];
let Err(Refused { from, to, .. }) = parse_unicode(p) else { panic!("pattern assertion failed") };
assert!(from <= to && to <= p.len() as u64);
assert!((from == p.len() as u64 || (p.as_bytes()[from as usize] & 192) != 128));
assert!((to == p.len() as u64 || (p.as_bytes()[to as usize] & 192) != 128));
let _slice = &p[from as usize..to as usize];
}
let mut big: Str = Str::new();
for _i in 0u64..4095 {
big.push_str("a");
}
big.push_str("é");
let Err(Refused { from, to, .. }) = parse_unicode(&big) else { panic!("pattern assertion failed") };
assert!(from == 4095 && to == 4097);
assert!(&big[from as usize..to as usize] == "é");
Ok(())
});
}

#[test]
fn pattern_length_refusals_name_the_active_byte_limit() {
rt::testing::check(|| {
let text = rt::text::repeat("a", 1_048_577);
let Err(Refused { from, to, why }) = parse_unicode(&text) else { panic!("pattern assertion failed") };
assert!(from == 4096 && to == text.len() as u64 && why == "a pattern may be at most 4096 bytes");
let Err(Refused { from: rt_from, to: rt_to, why: rt_why }) = parse_runtime(&text) else { panic!("pattern assertion failed") };
assert!(rt_from == 1_048_576 && rt_to == text.len() as u64 && rt_why == "a pattern may be at most 1048576 bytes");
Ok(())
});
}

#[test]
fn find_all_suppresses_empty_matches_adjacent_to_previous_non_empty_match() {
rt::testing::check(|| {
assert_eq!(&*found_all("a*", "aba"), "0-1,2-3");
assert_eq!(&*found_all("a*", "ba"), "0-0,1-2");
assert_eq!(&*found_all("a*", "abba"), "0-1,2-2,3-4");
assert_eq!(&*found_all("a*", "aa"), "0-2");
assert_eq!(&*found_all("a*", "b"), "0-0,1-1");
assert_eq!(&*found_all("a*", "bb"), "0-0,1-1,2-2");
assert_eq!(&*found_all("a*", ""), "0-0");
assert_eq!(&*found_all("b*", "aba"), "0-0,1-2,3-3");
assert_eq!(&*found_all("a?b?", "aba"), "0-2,2-3");
assert_eq!(&*found_all("$|a", "xa"), "1-2");
assert_eq!(&*found_all("$|x", "xa"), "0-1,2-2");
assert_eq!(&*found_all("a|$", "a"), "0-1");
assert_eq!(&*found_all("a|\\b", "ab"), "0-1,2-2");
assert_eq!(&*found_all("a*?", "ab"), "0-0,1-1,2-2");
assert_eq!(&*found_all("", "abc"), "0-0,1-1,2-2,3-3");
// Multi-byte UTF-8 scalar stepping after suppressed empty match.
let ma: Matcher = Matcher::compile("a*", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let aea: Vec<Span> = find_all(&ma, "aéa");
assert!(aea.len() == 2 && aea[0].lo == 0 && aea[0].hi == 1 && aea[1].lo == 3 && aea[1].hi == 4);
// Ill-formed UTF-8 byte between two 'a's steps 1 byte after suppressing [1,1].
let mut bad: Vec<u8> = vec![97];
bad.push(0xff);
bad.push(97);
let bs: Vec<Span> = find_all_bytes(&ma, &bad);
assert!(bs.len() == 2 && bs[0].lo == 0 && bs[0].hi == 1 && bs[1].lo == 2 && bs[1].hi == 3);
Ok(())
});
}

#[test]
fn pike_captures_all_bytes_pike_find_all_bytes_captures_span_and_template_needs_captures() {
rt::testing::check(|| {
// 1. Leftmost-first vs flat-DFA leftmost-longest on (a*|b) and (a|ab).
let m_ab_star: Matcher = Matcher::compile("(a*|b)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let caps_aba: Vec<Captures> = pike_captures_all_bytes(&m_ab_star, b"aba");
let spans_aba: Vec<Span> = pike_find_all_bytes(&m_ab_star, b"aba");
assert!(caps_aba.len() == 2 && spans_aba.len() == 2);
assert!(spans_aba[0].lo == 0 && spans_aba[0].hi == 1 && spans_aba[1].lo == 2 && spans_aba[1].hi == 3);
assert!(matches!(caps_aba[0].get(1), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(caps_aba[1].get(1), Some(Span { lo: 2, hi: 3 })));
let m_alt: Matcher = Matcher::compile("(a|ab)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let caps_ab: Vec<Captures> = pike_captures_all_bytes(&m_alt, b"abab");
let spans_ab: Vec<Span> = pike_find_all_bytes(&m_alt, b"abab");
assert!(caps_ab.len() == 2 && spans_ab.len() == 2);
assert!(spans_ab[0].lo == 0 && spans_ab[0].hi == 1 && spans_ab[1].lo == 2 && spans_ab[1].hi == 3);
assert!(matches!(caps_ab[0].get(1), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(caps_ab[1].get(1), Some(Span { lo: 2, hi: 3 })));
// 2. Non-UTF-8 raw byte lines preserve numbered and named capture groups.
let mut bad: Vec<u8> = Vec::new();
rt::push_byte(&mut bad, b'a');
rt::push_byte(&mut bad, 0xff);
rt::push_byte(&mut bad, b'b');
let m_named: Matcher = Matcher::compile("(?P<ch>a|b)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let bad_caps: Vec<Captures> = pike_captures_all_bytes(&m_named, &bad);
assert_eq!(bad_caps.len() as u64, 2);
let mut exp0: Bytes = Bytes::new();
expand_template_into("[$1:${ch}]", &bad, &bad_caps[0], &mut exp0);
let mut exp1: Bytes = Bytes::new();
expand_template_into("[$1:${ch}]", &bad, &bad_caps[1], &mut exp1);
assert_eq!(&*bytes_to_str(&exp0)?, "[a:a]");
assert_eq!(&*bytes_to_str(&exp1)?, "[b:b]");
// 3. Captures.span expands $0, ${0}, $00, ${00}, leaves ${}, ${a-b}, ${$0} matching rg 15.2.0.
let sp0: Captures = Captures::span(3, 6);
let hay: &[u8] = b"xx foo yy";
assert_eq!(&*bytes_to_str(&expand_template("$0|${0}|$00|${00}|$0a|$1|${1}|$name|$$|${}|${a-b}|${$0}|${unclosed|$", hay, &sp0))?, "foo|foo|foo|foo|||||$|${}|${a-b}|${foo}|${unclosed|$");
// 4. template_needs_captures distinguishes group 0 / literal forms from >= 1 or named refs.
assert!(!template_needs_captures(""));
assert!(!template_needs_captures("plain"));
assert!(!template_needs_captures("$$ $0 ${0} $00 ${00} ${000} ${} ${a-b} ${unclosed $"));
assert!(template_needs_captures("$1"));
assert!(template_needs_captures("$10"));
assert!(template_needs_captures("${1}"));
assert!(template_needs_captures("${01}"));
assert!(template_needs_captures("$0a"));
assert!(template_needs_captures("$name"));
assert!(template_needs_captures("${name}"));
// 5. \A and \z compile; \Z, \y, and \Y are refused.
let m_az: Matcher = Matcher::compile("\\Afoo\\z", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_az.matches("foo") && !is_match(&m_az, "foo\nbar"));
assert!(parse_fails("foo\\Z"));
assert!(parse_fails("\\yfoo"));
assert!(parse_fails("\\Yfoo"));
Ok(())
});
}

#[test]
fn case_insensitive_negated_posix_and_unicode_property_classes_fold_before_negation() {
rt::testing::check(|| {
assert!(!whole_uni("(?i)[[:^lower:]]", "a") && !whole_uni("(?i)[[:^lower:]]", "A"));
assert!(!whole_uni("(?i)[[:^lower:]]", "ſ") && !whole_uni("(?i)[[:^lower:]]", "K"));
assert!(whole_uni("(?i)[[:^lower:]]", "1"));
assert!(!whole_uni("(?i-u)[[:^lower:]]", "a") && !whole_uni("(?i-u)[[:^lower:]]", "A"));
assert!(whole_uni("(?i-u)[[:^lower:]]", "1") && !whole_uni("(?i-u)[[:^lower:]]", "é"));
assert!(!whole_uni("(?i)[[:^upper:]]", "a") && !whole_uni("(?i)[[:^upper:]]", "A"));
assert!(whole_uni("(?i)[[:^upper:]]", "1"));
assert!(whole_uni("(?i)\\p{Lu}", "a") && whole_uni("(?i)[\\p{Lu}]", "a"));
assert!(!whole_uni("(?i)\\P{Lu}", "a") && !whole_uni("(?i)\\P{Lu}", "A") && whole_uni("(?i)\\P{Lu}", "1"));
assert!(!whole_uni("(?i)[\\P{Lu}]", "a") && !whole_uni("(?i)[\\P{Lu}]", "A") && whole_uni("(?i)[\\P{Lu}]", "1"));
assert!(!whole_uni("(?i)[\\p{^Uppercase}]", "a") && !whole_uni("(?i)[\\p{^Lowercase}]", "A"));
assert!(!whole_uni("(?i)\\p{sc!=Greek}", "μ") && !whole_uni("(?i)[\\p{sc!=Greek}]", "μ"));
assert!(!whole_uni("(?i)[\\p{sc!=Greek}]", "µ") && whole_uni("(?i)[\\p{sc!=Greek}]", "a"));
assert!(whole_uni("(?i)[[:^alpha:]a]", "a") && whole_uni("(?i)[[:^alpha:]a]", "A") && !whole_uni("(?i)[[:^alpha:]a]", "b"));
Ok(())
});
}

#[test]
fn hostile_empty_character_classes_compile_consistently_across_matcher_and_pike() {
rt::testing::check(|| {
let empty_pats: &[Str] = &[Str::lit("[^\\s\\S]"), Str::lit("[^\\d\\D]"), Str::lit("[^\\w\\W]"), Str::lit("\\P{Any}"), Str::lit("[\\P{Any}]")];
for i in 0u64..empty_pats.len() as u64 {
let m: Matcher = Matcher::compile(&empty_pats[i as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p: Pike = pike_unicode(&empty_pats[i as usize])?;
let mut w: PikeWork = p.work();
assert!(!m.matches("") && !m.matches("a") && !m.matches("é"));
assert!(!is_match(&m, "abc 123 café\n"));
assert!(matches!(find(&m, "abc"), None));
assert_eq!(find_all(&m, "abc").len() as u64, 0);
assert_eq!(pike_find_all_bytes(&m, b"abc").len() as u64, 0);
assert!(matches!(find_first_bytes(&p, &mut w, b"abc", 0), None));
}
// Empty class under (?-u)[[:^ascii:]] compiles cleanly like Rust regex (matches nothing; complement matches all).
let m_na: Matcher = Matcher::compile("(?-u)[[:^ascii:]]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!m_na.matches("a") && !m_na.matches("é") && !is_match(&m_na, "abc"));
let m_cna: Matcher = Matcher::compile("(?-u)[^[:^ascii:]]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_cna.matches("a") && m_cna.matches("é"));
// Empty class under * matches empty; negative lookahead of empty class always succeeds.
let m_star: Matcher = Matcher::compile("[^\\s\\S]*", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_star.matches("") && !m_star.matches("a"));
let m_neg: Matcher = Matcher::compile("(?![^\\s\\S])a", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_neg.matches("a") && !m_neg.matches("b"));
let m_alt: Matcher = Matcher::compile("[^\\s\\S]|foo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_alt.matches("foo") && !m_alt.matches("bar"));
// Unclosed [] / [^] and inverted ranges remain refused.
assert!(parse_fails("[]"));
assert!(parse_fails("[^]"));
assert!(parse_fails("[z-a]"));
assert!(parse_fails("[a-\\d]"));
Ok(())
});
}

#[test]
fn hostile_nesting_budget_caps_redos_patterns_and_epsilon_loops_stay_bounded() {
rt::testing::check(|| {
// Exact PAT_DEPTH = 32 boundary: 31 nested groups pass, 32 refuse with valid UTF-8 span.
let mut open31: Str = Str::new();
let mut close31: Str = Str::new();
for _i in 0u64..31 {
open31.push_str("(?:");
close31.push_str(")");
}
let ok31: Str = rt::text(&[&open31, &"a", &close31]);
let bad32: Str = rt::text(&[&"(?:", &ok31, &")"]);
let m31: Matcher = Matcher::compile(&ok31, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m31.matches("a") && !m31.matches("b"));
let Err(Refused { from, to, .. }) = parse_unicode(&bad32) else { panic!("pattern assertion failed") };
assert!(from <= to && to <= bad32.len() as u64);
// Exponentially nested repeats refused by pat_node_cost before NFA lowering.
let mut nested_rep: Str = Str::lit("a");
for _i in 0u64..16 {
nested_rep = rt::text(&[&"(?:", &nested_rep, &"){2}"]);
}
assert!(parse_fails(&nested_rep));
// 4096B pattern limit: 4096 accepted, 4097 refused with clamped UTF-8 boundary.
let mut p4096: Str = Str::with_capacity(4096);
for _i in 0u64..4096 {
p4096.push_str("a");
}
let _ = parse_unicode(&p4096)?;
let p4097: Str = rt::text(&[&p4096, &"é"]);
let Err(Refused { from: len_from, to: len_to, .. }) = parse_unicode(&p4097) else { panic!("pattern assertion failed") };
assert!(len_from == 4096 && len_to == p4097.len() as u64);
// Epsilon loops terminate linearly in both DFA and PikeVM.
for &ep in ["()*", "((?:)*)*", "(?m)(^|$)*", "a{0,0}"].iter() {
let m: Matcher = Matcher::compile(ep, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p: Pike = pike_unicode(ep)?;
let mut w: PikeWork = p.work();
assert!(matches!(find(&m, "ab"), Some(_)));
assert!(!pike_find_all_bytes(&m, b"ab").is_empty());
assert!(matches!(find_first_bytes(&p, &mut w, b"ab", 0), Some(_)));
}
// Classic ReDoS patterns run linearly on a 4000-byte non-matching haystack.
let mut evil_hay: Str = Str::with_capacity(4001);
for _i in 0u64..4000 {
evil_hay.push_str("a");
}
evil_hay.push_str("c");
for &pat in ["(a+)+b", "(a|aa)+b", "([a-zA-Z]+)*b", "(a*)*b", "(?:a|a?)+b"].iter() {
let m: Matcher = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p: Pike = pike_unicode(pat)?;
let mut w: PikeWork = p.work();
assert!(!is_match(&m, &evil_hay));
assert!(matches!(find(&m, &evil_hay), None));
assert!(matches!(find_first_bytes(&p, &mut w, evil_hay.as_bytes(), 0), None));
}
Ok(())
});
}

#[test]
fn hostile_fuzz_seeded_invalid_utf_8_byte_streams_match_identically_across_matcher_and_pike() {
rt::testing::check(|| {
let pats: &[Str] = &[Str::lit("\\w+"), Str::lit("\\S+"), Str::lit(".+"), Str::lit("[^a]+"), Str::lit("(?i)foo"), Str::lit("\\b\\w+\\b"), Str::lit("(?-u)[a-z]+"), Str::lit("café|[0-9]+")];
let mut ms: Vec<Matcher> = Vec::new();
let mut ps: Vec<Pike> = Vec::new();
for pi in 0u64..pats.len() as u64 {
ms.push(Matcher::compile(&pats[pi as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?);
ps.push(pike_unicode(&pats[pi as usize])?);
}
let mut rng: Rng = rt::rand::seeded(0x9e37_79b9_7f4a_7c15);
for _case in 0u64..40 {
let target: u64 = rng.below(64) + 1;
let mut b: Vec<u8> = Vec::with_capacity((target + 8) as usize);
while (b.len() as u64) < target {
let r: u64 = rng.below(16);
// overlong
// surrogate
// >10FFFF
// truncated 3-byte
if r == 0 {
rt::push_byte(&mut b, 0x00);
} else if r == 1 {
rt::push_byte(&mut b, 0x80);
} else if r == 2 {
rt::push_byte(&mut b, 0xff);
} else if r == 3 {
rt::push_byte(&mut b, 0xfe);
} else if r == 4 {
rt::push_byte(&mut b, 0xc0);
rt::push_byte(&mut b, 0xaf);
} else if r == 5 {
rt::push_byte(&mut b, 0xed);
rt::push_byte(&mut b, 0xa0);
rt::push_byte(&mut b, 0x80);
} else if r == 6 {
rt::push_byte(&mut b, 0xf4);
rt::push_byte(&mut b, 0x90);
rt::push_byte(&mut b, 0x80);
rt::push_byte(&mut b, 0x80);
} else if r == 7 {
rt::push_byte(&mut b, 0xe2);
rt::push_byte(&mut b, 0x82);
} else if r == 8 {
rt::push_bytes(&mut b, "café".as_bytes());
} else if r == 9 {
rt::push_bytes(&mut b, "FoO".as_bytes());
} else if r == 10 {
rt::push_bytes(&mut b, "😀".as_bytes());
} else if r == 11 {
rt::push_byte(&mut b, b'\n');
} else if r == 12 {
rt::push_byte(&mut b, b' ');
} else if r == 13 {
rt::push_byte(&mut b, b'a');
} else if r == 14 {
rt::push_byte(&mut b, b'z');
} else {
rt::push_byte(&mut b, b'7');
}
}
{
let d = &b[..];
for pi in 0u64..pats.len() as u64 {
let mut w: PikeWork = ps[pi as usize].work();
let ma: Vec<Span> = find_all_bytes(&ms[pi as usize], d);
let pa: Vec<Span> = pike_find_all_bytes(&ms[pi as usize], d);
assert_eq!(ma.len() as u64, pa.len() as u64);
let pf: Option<Span> = find_first_bytes(&ps[pi as usize], &mut w, d, 0);
if ma.is_empty() {
assert!(matches!(pf, None));
} else {
let s0: Span = ma[0];
assert!(matches!(pf, Some(Span { lo, hi }) if lo == s0.lo && hi == s0.hi));
}
for k in 0u64..ma.len() as u64 {
let sm: Span = ma[k as usize];
let sp: Span = pa[k as usize];
assert!(sm.lo == sp.lo && sm.hi == sp.hi);
assert!(rt::bytes::is_valid_utf8(&d[sm.lo as usize..sm.hi as usize]));
}
assert!(is_match_bytes(&ms[pi as usize], d) == (!ma.is_empty()));
}
}
}
Ok(())
});
}

#[test]
fn p1_7_n_quantifier_with_empty_lower_bound_is_refused_like_rust_regex() {
rt::testing::check(|| {
for &bad in ["a{,2}", "a{,0}", "a{,3}", "a{,}", "a{}", "(?x)a{ , 2 }", "a{,2", "a{,", "a{2,1}"].iter() {
assert!(parse_fails(bad));
let Err(Refused { from, to, .. }) = parse_unicode(bad) else { panic!("pattern assertion failed") };
assert!(from <= to && to <= bad.len() as u64);
}
assert!(whole_uni("a{0,2}", "") && whole_uni("a{0,2}", "aa") && !whole_uni("a{0,2}", "aaa"));
assert!(whole_uni("a{2,}", "aa") && whole_uni("a{2,}", "aaaa") && !whole_uni("a{2,}", "a"));
assert!(whole_uni("a{2}", "aa") && !whole_uni("a{2}", "a"));
Ok(())
});
}

#[test]
fn nested_character_class_set_operations_and_nested_match_rust_regex_syntax() {
rt::testing::check(|| {
// Intersection &&, difference --, symmetric difference ~~.
let m_cons: Matcher = Matcher::compile("[a-z&&[^aeiou]]+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_cons, "alpha"), Some(Span { lo: 1, hi: 4 })));
assert!(matches!(find(&m_cons, "aeiou"), None));
assert!(whole_uni("[a-z&&[^aeiou]]+", "lph"));
let m_diff: Matcher = Matcher::compile("[a-z--[aeiou]]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_diff.matches("b") && m_diff.matches("z") && !m_diff.matches("a") && !m_diff.matches("e"));
let m_sym: Matcher = Matcher::compile("[a-z~~[m-z]]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_sym.matches("a") && m_sym.matches("l") && !m_sym.matches("m") && !m_sym.matches("z"));
assert!(whole_uni("[a-d~~[c-f]]", "a") && whole_uni("[a-d~~[c-f]]", "f") && !whole_uni("[a-d~~[c-f]]", "c"));
// Equal precedence, left-associative chaining: (a-f -- c-e) && d-z == {f}.
let m_chain1: Matcher = Matcher::compile("[a-f--c-e&&d-z]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_chain1.matches("f") && !m_chain1.matches("a") && !m_chain1.matches("d") && !m_chain1.matches("e"));
// (a-d ~~ c-f) && b-e == {a,b,e,f} && {b,c,d,e} == {b,e}.
let m_chain2: Matcher = Matcher::compile("[a-d~~c-f&&b-e]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_chain2.matches("b") && m_chain2.matches("e") && !m_chain2.matches("a") && !m_chain2.matches("c"));
// Nested [...], outer negation [^...], case folding (?i), POSIX & escapes.
assert!(whole_uni("[[a-z]&&[^aeiou]]+", "rhythm") && !whole_uni("[[a-z]&&[^aeiou]]+", "area"));
assert!(whole_uni("[a-z&&[a-z&&[^aeiou]]]", "b") && !whole_uni("[a-z&&[a-z&&[^aeiou]]]", "a"));
assert!(whole_uni("[^a-z&&[^aeiou]]", "a") && whole_uni("[^a-z&&[^aeiou]]", "1") && !whole_uni("[^a-z&&[^aeiou]]", "b"));
assert!(whole_uni("(?i)[a-z&&[^aeiou]]", "B") && !whole_uni("(?i)[a-z&&[^aeiou]]", "A") && !whole_uni("(?i)[a-z&&[^aeiou]]", "E"));
assert!(whole_uni("(?i)[a-z--[aeiou]]", "F") && !whole_uni("(?i)[a-z--[aeiou]]", "A"));
assert!(whole_uni("(?i)[a-z&&[^s]]", "A") && !whole_uni("(?i)[a-z&&[^s]]", "S") && !whole_uni("(?i)[a-z&&[^s]]", "ſ"));
assert!(whole_uni("[[:alpha:]&&[^aeiou]]", "b") && !whole_uni("[[:alpha:]&&[^aeiou]]", "a") && !whole_uni("[[:alpha:]&&[^aeiou]]", "1"));
assert!(whole_uni("[\\w&&\\d]", "5") && !whole_uni("[\\w&&\\d]", "a"));
assert!(whole_uni("[\\w--\\d]", "a") && whole_uni("[\\w--\\d]", "_") && !whole_uni("[\\w--\\d]", "5"));
assert!(whole_uni("[\\w~~\\d]", "a") && !whole_uni("[\\w~~\\d]", "5"));
assert!(whole_uni("[--a]", "-") && whole_uni("[--a]", "a") && !whole_uni("[--a]", "0"));
assert!(whole_uni("[---]", "-") && whole_uni("[a---]", "a") && !whole_uni("[a---]", "-"));
assert!(whole_uni("[]--a]", "]") && !whole_uni("[]--a]", "a"));
// Empty set results compile cleanly and match nothing; negated empty matches all.
assert!(!is_match(&Matcher::compile("[a-z--[a-z]]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "abc"));
assert!(!is_match(&Matcher::compile("[a-z&&[^a-z]]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "abc"));
assert!(whole_uni("[^a-z--[a-z]]", "a") && whole_uni("[^a-z--[a-z]]", "é"));
// Subtracted newline does not trigger literal_newline_at or can_match_newline.
let info_ws: PatternInfo = analyze("[\\s--[\\n]]")?;
assert!(!info_ws.can_match_newline && matches!(info_ws.literal_newline_at, None));
assert!(whole_uni("[\\s--[\\n]]", " ") && !whole_uni("[\\s--[\\n]]", "\n"));
// Unclosed nested classes, invalid class-endpoint ranges, and excess nesting refuse cleanly.
assert!(parse_fails("[[]") && parse_fails("[[]]") && parse_fails("[[a]") && parse_fails("[a-[b]]"));
let mut deep_open: Str = Str::new();
let mut deep_close: Str = Str::new();
for _i in 0u64..33 {
deep_open.push_str("[");
deep_close.push_str("]");
}
assert!(parse_fails(&rt::text(&[&deep_open, &"a", &deep_close])));
Ok(())
});
}

#[test]
fn non_leading_repeated_and_quantified_anchors_compile_and_match_identically_across_matcher_and_pike() {
rt::testing::check(|| {
// Explicit behavioral checks matching ripgrep / Rust regex.
let m_hat2: Matcher = Matcher::compile("^^alpha", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_hat2.matches("alpha") && !m_hat2.matches("xalpha"));
assert!(matches!(find(&m_hat2, "alpha"), Some(Span { lo: 0, hi: 5 })));
assert!(matches!(find(&m_hat2, "xalpha"), None));
let m_ahat: Matcher = Matcher::compile("a^", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!m_ahat.matches("a") && !is_match(&m_ahat, "aaa"));
let m_qfoo: Matcher = Matcher::compile("^?foo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_qfoo, "foo"), Some(Span { lo: 0, hi: 3 })));
assert!(matches!(find(&m_qfoo, "xfoo"), Some(Span { lo: 1, hi: 4 })));
let m_pfoo: Matcher = Matcher::compile("^+foo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_pfoo, "foo"), Some(Span { lo: 0, hi: 3 })));
assert!(matches!(find(&m_pfoo, "xfoo"), None));
let m_aq: Matcher = Matcher::compile("a?^foo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_aq, "foo"), Some(Span { lo: 0, hi: 3 })));
assert!(matches!(find(&m_aq, "afoo"), None) && matches!(find(&m_aq, "xfoo"), None));
let pat_dd: Str = Str::lit("$$");
assert_eq!(pat_dd.len() as u64, 2);
let m_dd: Matcher = Matcher::compile(&pat_dd, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_dd.matches("") && !m_dd.matches("a"));
assert!(matches!(find(&m_dd, "abc"), Some(Span { lo: 3, hi: 3 })));
let m_dq: Matcher = Matcher::compile("$?", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_dq, "abc"), Some(Span { lo: 0, hi: 0 })));
assert_eq!(find_all(&m_dq, "ab").len() as u64, 3);
// Differential parity between Matcher (DFA/Pike routing) and standalone Pike across anchor forms.
let anchor_pats: &[Str] = &[Str::lit("^^alpha"), Str::lit("a^"), Str::lit("a^b"), Str::lit("a\\Ab"), Str::lit("^?foo"), Str::lit("^+foo"), Str::lit("^*foo"), Str::lit("^{0}foo"), Str::lit("^{1,3}foo"), Str::lit("^{0,3}foo"), Str::lit("a?^foo"), Str::lit("(^a)+"), Str::lit("(^a)*"), Str::lit("(^|a)foo"), Str::lit("^(?:^?foo)$"), Str::lit("^(?:^+foo)$"), Str::lit("$$"), Str::lit("$?"), Str::lit("$+"), Str::lit("$*"), Str::lit("foo$$"), Str::lit("foo$?"), Str::lit("foo$+"), Str::lit("foo$a"), Str::lit("(?m)^^alpha"), Str::lit("(?m)^?foo")];
let hays: &[Str] = &[Str::new(), Str::lit("a"), Str::lit("aa"), Str::lit("ab"), Str::lit("alpha"), Str::lit("xalpha"), Str::lit("foo"), Str::lit("xfoo"), Str::lit("afoo"), Str::lit("foobar"), Str::lit("fooa"), Str::lit("x\nalpha")];
for pi in 0u64..anchor_pats.len() as u64 {
let pat = &anchor_pats[pi as usize];
let m: Matcher = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p: Pike = pike_unicode(pat)?;
let mut w: PikeWork = p.work();
for hi in 0u64..hays.len() as u64 {
let h = &hays[hi as usize];
let mf: Option<Span> = find(&m, h);
let pf: Option<Span> = find_first_bytes(&p, &mut w, h.as_bytes(), 0);
assert!(is_match(&m, h) == matches!(pf, Some(_)));
match (mf, pf) {
(Some(a), Some(b)) => { assert!(a.lo == b.lo && a.hi == b.hi); },
(None, None) => {},
_ => { assert!(false); },
}
let ma: Vec<Span> = find_all(&m, h);
let pa: Vec<Span> = find_all_first_bytes(&p, &mut w, h.as_bytes());
assert_eq!(ma.len() as u64, pa.len() as u64);
for k in 0u64..ma.len() as u64 {
assert!(ma[k as usize].lo == pa[k as usize].lo && ma[k as usize].hi == pa[k as usize].hi);
}
}
}
// Whole-word Matcher.compile(..., word: true) parity on repeated/quantified anchors too.
assert!(matches!(find(&Matcher::compile("^^alpha", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "alpha!"), Some(Span { lo: 0, hi: 5 })));
assert!(matches!(find(&Matcher::compile("^^alpha", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "alphaX"), None));
assert!(matches!(find(&Matcher::compile("^?foo", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, " foo "), Some(Span { lo: 1, hi: 4 })));
assert!(matches!(find(&Matcher::compile("^+foo", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, " foo "), None));
assert!(matches!(find(&Matcher::compile("a^", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "a"), None));
Ok(())
});
}

#[test]
fn v0_1_1_fix_3_4_5_runtime_u_raw_bytes_w_invalid_utf_8_boundaries_1024_bounds_chained_quantifiers() {
rt::testing::check(|| {
// Fix 3: (?-u) raw byte escapes \x80..\xff and byte classes in runtime mode.
let m_ff: Matcher = Matcher::from_parsed(&parse_runtime("(?-u:\\xff)")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let mut h_ff: Vec<u8> = text_buf("a");
h_ff.push(0xff);
push_str_bytes(&mut h_ff, "b");
assert!(is_match_bytes(&m_ff, &h_ff));
assert!(matches!(find_bytes(&m_ff, &h_ff), Some(Span { lo: 1, hi: 2 })));
let m_rng: Matcher = Matcher::from_parsed(&parse_runtime("(?-u:[\\x7f-\\x80]+)")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let mut h_rng: Vec<u8> = vec![0x7f];
h_rng.push(0x80);
assert!(matches!(find_bytes(&m_rng, &h_rng), Some(Span { lo: 0, hi: 2 })));
let m_neg: Matcher = Matcher::from_parsed(&parse_runtime("(?-u)[^ab\\n]")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_bytes(&m_neg, &h_ff), Some(Span { lo: 1, hi: 2 })));
let m_dot: Matcher = Matcher::from_parsed(&parse_runtime("(?-u)a.b")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_bytes(&m_dot, &h_ff), Some(Span { lo: 0, hi: 3 })));
let m_nw: Matcher = Matcher::from_parsed(&parse_runtime("(?-u)\\W")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_bytes(&m_nw, &h_ff), Some(Span { lo: 1, hi: 2 })));
let m_na: Matcher = Matcher::from_parsed(&parse_runtime("(?-u)[[:^ascii:]]")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let h_e: Vec<u8> = text_buf("é");
assert_eq!(find_all_bytes(&m_na, &h_e).len() as u64, 2);
// Non-ASCII Unicode scalars in (?-u)[...] are refused, while pure-ASCII (?-u)\w+ keeps flat DFA!
let ref_e: bool = parse_runtime("(?-u)[é]").is_err();
let ref_xb: bool = parse_runtime("(?-u)[\\x{ff}]").is_err();
assert!(ref_e && ref_xb);
let m_fast_asc: Matcher = Matcher::from_parsed(&parse_runtime("(?-u)\\w+")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_fast_asc.fast && !m_fast_asc.uses_pike());
// Mixed Unicode + raw bytes in one pattern.
let m_mix: Matcher = Matcher::from_parsed(&parse_runtime("é(?-u:\\xff)ন")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let mut h_mix: Vec<u8> = text_buf("é");
h_mix.push(0xff);
push_str_bytes(&mut h_mix, "ন");
assert!(matches!(find_bytes(&m_mix, &h_mix), Some(Span { lo: 0, hi }) if hi == h_mix.len() as u64));
// Fix 4: stray continuation byte 0x80 after ASCII 'a' also blocks `-w` match on 'b'.
let mw_b: Matcher = Matcher::compile("b", CompileOptions { word: true, budget: BudgetMode::Runtime, unicode: true, ucp: false, longest: false, dialect: Dialect::Default })?;
let mw_b_lazy: Matcher = Matcher::compile("b+?", CompileOptions { word: true, budget: BudgetMode::Runtime, unicode: true, ucp: false, longest: false, dialect: Dialect::Default })?;
let mut h_cont: Vec<u8> = text_buf("a");
h_cont.push(0x80);
push_str_bytes(&mut h_cont, "b c");
assert!(matches!(find_bytes(&mw_b, &h_cont), None));
assert!(matches!(find_bytes(&mw_b_lazy, &h_cont), None));
let mut h_rbad: Vec<u8> = text_buf("a b");
h_rbad.push(0xff);
push_str_bytes(&mut h_rbad, "c");
assert!(matches!(find_bytes(&mw_b, &h_rbad), None));
assert!(matches!(find_bytes(&mw_b_lazy, &h_rbad), None));
// Fix 5: bounds > 1024 and chained quantifiers in runtime mode.
let m_1025: Matcher = Matcher::from_parsed(&parse_runtime("x{1025}")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let mut xs_1025: Str = Str::new();
for _i in 0u64..1025 {
xs_1025.push_str("x");
}
assert!(!is_match(&m_1025, &xs_1025[..1024]));
assert!(matches!(find(&m_1025, &xs_1025), Some(Span { lo: 0, hi: 1025 })));
let m_w1500: Matcher = Matcher::from_parsed(&parse_runtime("\\w{1500}")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let mut ws_1500: Str = Str::new();
for _i in 0u64..1500 {
ws_1500.push_str("a");
}
assert!(is_match(&m_w1500, &ws_1500) && !is_match(&m_w1500, &ws_1500[..1499]));
let m_c23: Matcher = Matcher::from_parsed(&parse_runtime("x{2}{3}")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_c23, "xxxxxx"), Some(Span { lo: 0, hi: 6 })));
assert!(!is_match(&m_c23, "xxxxx"));
let m_pp: Matcher = Matcher::from_parsed(&parse_runtime("a++a")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(is_match(&m_pp, "aa"));
let m_1m: Matcher = Matcher::from_parsed(&parse_runtime("x{1000}{1000}")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(!is_match(&m_1m, "x"));
Ok(())
});
}

#[test]
fn aho_find_at_folds_the_scanned_byte_under_aho_build_fold() {
rt::testing::check(|| {
let m: Matcher = Matcher::compile_with_unicode("alpha", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let folded: Vec<Str> = vec![Str::lit("alpha"), Str::lit("alphabet")];
let folded_ac: Option<AhoCorasick> = aho_build_fold(&folded, true);
assert!(matches!(folded_ac, Some(_)));
if let Some(ac) = &folded_ac {
// Uppercase input still reaches the folded trie, and the first arm wins at the same start
// (`alpha` over `alphabet`, 2..7 rather than 2..10).
let upper: Vec<u8> = "XXALPHABET".as_bytes().to_vec();
assert!(matches!(ac.find_at(&m, &upper, 0), Some(Span { lo: 2, hi: 7 })));
assert!(matches!(ac.find_at(&m, &upper, 2), Some(Span { lo: 2, hi: 7 })));
assert!(matches!(ac.find_at(&m, &upper, 3), None));
}
// Without fold the same needles see only lowercase bytes, so uppercase stays a miss.
let plain: Vec<Str> = vec![Str::lit("alpha"), Str::lit("alphabet")];
let direct: Option<AhoCorasick> = aho_build(&plain);
assert!(matches!(direct, Some(_)));
if let Some(ac) = &direct {
let upper: Vec<u8> = "XXALPHABET".as_bytes().to_vec();
let lower: Vec<u8> = "xxalphabet".as_bytes().to_vec();
assert!(matches!(ac.find_at(&m, &upper, 0), None));
assert!(matches!(ac.find_at(&m, &lower, 0), Some(Span { lo: 2, hi: 7 })));
};
Ok(())
});
}

#[test]
fn regex_refused_derives_std_eq_and_std_show_for_interpolation_and_std_text_show() {
rt::testing::check(|| {
let Err(err) = parse_unicode("[z-a]") else { panic!("pattern assertion failed") };
let shown: Str = rt::shown_text(&err);
let interp: Str = rt::text(&[&err]);
assert_eq!(&*shown, &*interp);
assert!(shown.contains("Refused") && shown.contains("in order"));
assert!(err == (Refused { from: err.from, to: err.to, why: err.why.clone() }));
Ok(())
});
}

#[test]
fn a_marked_scanner_run_cannot_skip_a_different_save_bit_or_transition() {
rt::testing::check(|| {
let mut runs = vec![Run { lo: 0, hi: 0 }; 2];
runs[1] = Run { lo: 0x6161616161616161, hi: 0x6363636363636363 };
let mut edges = vec![Edge { raw: 0 }; 512];
edges[(256 + b'a' as u64) as usize] = Edge { raw: 258 };
edges[(256 + b'b' as u64) as usize] = Edge { raw: 259 };
edges[(256 + b'c' as u64) as usize] = Edge { raw: 258 };
assert!(matches!(Scanner::from_tables([0u16; 128], 128, rt::clone_vec(&edges), Vec::new(), vec![0], rt::clone_vec(&runs)), None));
edges[(256 + b'b' as u64) as usize] = Edge { raw: 0 };
assert!(matches!(Scanner::from_tables([0u16; 128], 128, rt::clone_vec(&edges), Vec::new(), vec![0], rt::clone_vec(&runs)), None));
edges[(256 + b'b' as u64) as usize] = Edge { raw: 256 };
assert!(matches!(Scanner::from_tables([0u16; 128], 128, edges, Vec::new(), vec![0], runs), Some(_)));
Ok(())
});
}

#[test]
fn malformed_pinned_unicode_rows_refuse_compilation_instead_of_changing_the_pattern() {
rt::testing::check(|| {
let mut bad = wide();
bad.general = text_buf("oops");
assert!((match 'try_104: {
let _ = match Matcher::compile_with_unicode("\\p{Greek}", &bad, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_104 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }));
let mut props = wide();
props.properties = text_buf("0020 ? White_Space");
assert!((match 'try_105: {
let _ = match Matcher::compile_with_unicode("\\p{Greek}", &props, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_105 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }));
let mut folds = wide();
folds.folding = text_buf("0041 ? C; 0061;");
assert!((match 'try_106: {
let _ = match Matcher::compile_with_unicode("(?i)a", &folds, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_106 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, }));
Ok(())
});
}

/// Dense string reference used by the differential tests of the byte search paths.
pub(crate) fn search_slow(m: &Matcher, s: &str, from: u64) -> Option<Span> {
if from > s.len() as u64 {
return None;
}
let states: u64 = m.accepts.len() as u64;
let mut live: Vec<u64> = vec![u64::MAX; states as usize];
let mut next: Vec<u64> = vec![u64::MAX; states as usize];
let mut hit: Option<Span> = None;
let mut best: u64 = u64::MAX;
let mut prev_w: bool = m.word_start != 1 && match_prev_word_str(m, s, from);
let mut at: u64 = from;
while at < s.len() as u64 {
let b: u8 = s.as_bytes()[at as usize];
let width: u64 = rt::text::scalar_len(b);
if (b & 192) != 128 {
let class: u64 = match_class(m, s, at, b);
let init: u64 = if prev_w {
m.word_start
} else {
1
};
let fresh: bool = at == from || !m.anchored;
if fresh && (m.accepts[init as usize] & (1u64 << class)) != 0 {
hit = better(hit, Span { lo: at, hi: at });
if at < best {
best = at;
}
}
for i in 0..states {
next[i as usize] = u64::MAX;
}
for st in 1..states {
let lo: u64 = live[st as usize];
if lo != u64::MAX {
{ let to = m.next[(st * m.stride + class) as usize] as u64; seed(&mut next, to, lo) };
}
}
if fresh {
{ let to = m.next[(init * m.stride + class) as usize] as u64; seed(&mut next, to, at) };
}
let stop: u64 = at + width;
let ahead: u64 = next_bit(m, s, stop);
let mut low: u64 = u64::MAX;
for st in 1..states {
let lo: u64 = next[st as usize];
if lo != u64::MAX {
if lo < low {
low = lo;
}
if (m.accepts[st as usize] & ahead) != 0 {
hit = better(hit, Span { lo, hi: stop });
if lo < best {
best = lo;
}
}
}
}
for i in 0..states {
live[i as usize] = next[i as usize];
}
prev_w = m.word_start != 1 && ((m.word_mask >> class) & 1) != 0;
if low > best {
break;
}
}
at = at + width;
}
if !m.anchored || (from == 0 && s.is_empty()) {
let init_eof: u64 = if prev_w {
m.word_start
} else {
1
};
let bit: u64 = next_bit(m, s, s.len() as u64);
if (m.accepts[init_eof as usize] & bit) != 0 {
hit = better(hit, Span { lo: s.len() as u64, hi: s.len() as u64 });
}
}
hit
}

/// Whether the scalar immediately before byte `pos` in valid UTF-8 `s` is in `m.word_mask`.
pub(crate) fn match_prev_word_str(m: &Matcher, s: &str, pos: u64) -> bool {
if pos == 0 || m.word_mask == 0 {
return false;
}
let mut p: u64 = pos - 1;
while p > 0 && (s.as_bytes()[p as usize] & 192) == 128 {
p = p - 1;
}
((m.word_mask >> match_class(m, s, p, s.as_bytes()[p as usize])) & 1) != 0
}

/// The bit naming the symbol at byte `at`: its class, or end of input when nothing is left. This is
/// the difference `$` and `(?!X)` turn on, so a scan never confuses the two.
pub(crate) fn next_bit(m: &Matcher, s: &str, at: u64) -> u64 {
if at >= s.len() as u64 {
1u64 << m.stride
} else {
1u64 << match_class(m, s, at, s.as_bytes()[at as usize])
}
}

/// Record `lo` as a start that reaches state `to`, keeping the earliest start already there.
pub(crate) fn seed(next: &mut Vec<u64>, to: u64, lo: u64) {
if to != 0 && to < next.len() as u64 && (next[to as usize] == u64::MAX || lo < next[to as usize]) {
next[to as usize] = lo;
}
}

/// The class of the scalar at byte `at`, whose first byte is `b`.
#[inline]
pub(crate) fn match_class(m: &Matcher, s: &str, at: u64, b: u8) -> u64 {
if b < 128 {
m.alphabet.ascii[b as u64 as usize] as u64
} else {
let c: u64 = rt::text::scalar_at(s, at) as u64;
if m.alphabet.pages.is_empty() {
m.alphabet.cells[0] as u64
} else {
m.alphabet.cells[((m.alphabet.pages[(c >> 8) as usize] as u64) << 8 | (c & 255)) as usize] as u64
}
}
}

#[test]
fn scanner_from_tables_rejects_eof_below_128_and_above_255() {
rt::testing::check(|| {
let runs = vec![Run { lo: 0, hi: 0 }; 2];
let edges = vec![Edge { raw: 0 }; 512];
assert!(matches!(Scanner::from_tables([0u16; 128], 0, rt::clone_vec(&edges), Vec::new(), vec![0], rt::clone_vec(&runs)), None));
assert!(matches!(Scanner::from_tables([0u16; 128], 65, rt::clone_vec(&edges), Vec::new(), vec![0], rt::clone_vec(&runs)), None));
assert!(matches!(Scanner::from_tables([0u16; 128], 127, rt::clone_vec(&edges), Vec::new(), vec![0], rt::clone_vec(&runs)), None));
assert!(matches!(Scanner::from_tables([0u16; 128], 256, rt::clone_vec(&edges), Vec::new(), vec![0], rt::clone_vec(&runs)), None));
assert!(matches!(Scanner::from_tables([0u16; 128], u64::MAX, rt::clone_vec(&edges), Vec::new(), vec![0], rt::clone_vec(&runs)), None));
assert!(matches!(Scanner::from_tables([0u16; 128], 128, rt::clone_vec(&edges), Vec::new(), vec![0], rt::clone_vec(&runs)), Some(_)));
assert!(matches!(Scanner::from_tables([0u16; 128], 255, edges, Vec::new(), vec![0], runs), Some(_)));
Ok(())
});
}

pub(crate) fn folds_malformed(raw: &str) -> bool {
let data = raw.as_bytes();
match 'try_113: {
let _ = match folds(data) { Ok(v) => v, Err(e) => break 'try_113 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Malformed { .. }) => true, }
}

pub(crate) fn folds_malformed_at(raw: &str) -> Option<u64> {
let data = raw.as_bytes();
match 'try_114: {
let _ = match folds(data) { Ok(v) => v, Err(e) => break 'try_114 Err(e) };
Ok(None)
} { Ok(v) => v, Err(Malformed { at }) => Some(at), }
}

#[test]
fn regex_ucd_folds_rejects_malformed_c_s_rows_and_unknown_status_while_skipping_f_t() {
rt::testing::check(|| {
let valid: &[u8] = b"0041; C; 0061; # A\n00DF; F; 0073 0073;\n0049; T; 0131;\n017F; S; 0073\n0042; C; 0062 # comment\n0061; C; 0061;\n0043; C; 0063;  \n0044; C; 0064; # ok\r\n";
let rows = folds(valid)?;
assert_eq!(rows.len() as u64, 5);
assert!(rows[0].plain == 0x0041 && rows[0].folded == 0x0061);
assert!(rows[1].plain == 0x017F && rows[1].folded == 0x0073);
assert!(rows[2].plain == 0x0042 && rows[2].folded == 0x0062);
assert!(rows[3].plain == 0x0043 && rows[3].folded == 0x0063);
assert!(rows[4].plain == 0x0044 && rows[4].folded == 0x0064);
let only_ft: &[u8] = b"00DF; F; 0073 0073;\n0049; T;\n";
assert_eq!(folds(only_ft)?.len() as u64, 0);
assert!(folds_malformed("0041; C;\n"));
assert!(folds_malformed("0041; C;   \n"));
assert!(folds_malformed("0041; C; ;\n"));
assert!(folds_malformed("0041; C; # missing\n"));
assert!(folds_malformed_at("0041; C; 0061 junk\n") == Some(14));
assert!(folds_malformed_at("0041; C; 0061; junk\n") == Some(15));
assert!(folds_malformed_at("0041; C; 0061;;\n") == Some(14));
assert!(folds_malformed("0041; S; 0061 0062;\n"));
assert!(folds_malformed("0041; C; 00G1;\n"));
assert!(folds_malformed("0041; X; 0061;\n"));
assert!(folds_malformed("0041; c; 0061;\n"));
Ok(())
});
}

#[test]
fn scanner_empty_satisfies_scanner_tables_valid_and_stops_without_trapping() {
rt::testing::check(|| {
let sc: Scanner = Scanner::empty();
assert!(scanner_tables_valid(&sc));
assert!(sc.eof == 128 && sc.edges.len() == 512 && sc.runs.len() == 2);
assert!(sc.pages.is_empty() && sc.cells.len() == 1);
assert!(matches!(Scanner::from_tables(sc.first, sc.eof, rt::clone_vec(&sc.edges), rt::clone_vec(&sc.pages), rt::clone_vec(&sc.cells), rt::clone_vec(&sc.runs)), Some(_)));
let empty_b: &[u8] = b"";
let ascii_b: &[u8] = b"abc";
let wide_b = "éa".as_bytes();
let partial: [u8; 1] = [0xc3];
let bad: [u8; 2] = [0x80, 0x61];
assert_eq!(end(&sc, empty_b, 0), 0);
assert_eq!(end(&sc, ascii_b, 0), 0);
assert_eq!(end(&sc, ascii_b, 2), 2);
assert_eq!(end(&sc, ascii_b, 99), 3);
assert_eq!(end(&sc, wide_b, 0), 0);
assert_eq!(end(&sc, &bad, 0), 2);
assert!(matches!(end_open(&sc, empty_b, 0), Cut::Pending));
assert!(matches!(end_open(&sc, ascii_b, 0), Cut::At(0)));
assert!(matches!(end_open(&sc, ascii_b, 99), Cut::At(3)));
assert!(matches!(end_open(&sc, wide_b, 0), Cut::At(0)));
assert!(matches!(end_open(&sc, &partial, 0), Cut::Pending));
assert!(matches!(end_open(&sc, &bad, 0), Cut::At(2)));
Ok(())
});
}

#[test]
fn parsed_clear_lazy_allows_flat_dfa_routing_while_keeping_lazy_prog_spans() {
rt::testing::check(|| {
let orig: Parsed = parse_unicode("a+?")?;
let mut p: Parsed = orig.clone();
assert!(orig.has_lazy && p.has_lazy);
p.clear_lazy();
assert!(!p.has_lazy && orig.has_lazy);
let m_lazy: Matcher = Matcher::from_parsed(&orig, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_dfa: Matcher = Matcher::from_parsed(&p, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_lazy.uses_pike() && !m_dfa.uses_pike());
assert!(is_match(&m_dfa, "aaa") && !is_match(&m_dfa, "bbb"));
let hay: &[u8] = b"aaa";
let spans: Vec<Span> = pike_find_all_bytes_raw(&m_dfa, hay);
assert_eq!(spans.len() as u64, 3);
assert!(spans[0].lo == 0 && spans[0].hi == 1);
assert!(spans[1].lo == 1 && spans[1].hi == 2);
assert!(spans[2].lo == 2 && spans[2].hi == 3);
let mut greedy: Parsed = parse_unicode("a+")?;
assert!(!greedy.has_lazy);
greedy.clear_lazy();
assert!(!greedy.has_lazy);
Ok(())
});
}
