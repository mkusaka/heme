//! `pkg/regex/v016_bytes_tests.blood`.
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
use crate::tests_v016_pcre_regex::*;
#[allow(unused_imports)]
use crate::tests_v017_issue250::*;
#[allow(unused_imports)]
use crate::tests_v018_regex_fix::*;
#[allow(unused_imports)]
use crate::tests_word_boundary::*;

/// `xs` as bytes that stay valid while a `[u8]` view of them is used.
pub fn v016_raw(xs: &[u8]) -> Vec<u8> {
let mut b: Vec<u8> = Vec::with_capacity(xs.len() + 1);
for i in 0..xs.len() as u64 {
rt::push_byte(&mut b, xs[i as usize]);
}
b
}

/// `text` compiled in byte mode, or `None` when it is refused.
pub fn v016_bytes_matcher(text: &str) -> Option<Matcher> {
match 'try_2: {
Ok(Some(match Matcher::compile(text, CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }))
} { Ok(v) => v, Err(Refused { from: _, to: _, why: _ }) => None, }
}

/// `text` compiled in the default Unicode mode, or `None` when it is refused.
pub fn v016_uni_matcher(text: &str) -> Option<Matcher> {
match 'try_3: {
Ok(Some(match Matcher::from_parsed(&(match parse_runtime(text) { Ok(v) => v, Err(e) => break 'try_3 Err(e) }), CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_3 Err(e) }))
} { Ok(v) => v, Err(Refused { from: _, to: _, why: _ }) => None, }
}

/// `spans` as `lo-hi,lo-hi`, so a test reads one string.
pub fn v016_spans(spans: &Vec<Span>) -> Str {
let mut out: Str = Str::new();
for i in 0..spans.len() as u64 {
let sp: Span = spans[i as usize];
if i > 0 {
out.push_str(",");
}
out.push_str(&rt::text(&[&sp.lo, &"-", &sp.hi]));
}
out
}

/// The byte-mode matcher's spans over `xs`, or `REFUSED`.
pub fn v016_byte_spans(text: &str, xs: &[u8]) -> Str {
match v016_bytes_matcher(text) {
Some(m) => {
let d: Vec<u8> = v016_raw(xs);
v016_spans(&find_all_bytes(&m, &d))
},
None => Str::lit("REFUSED"),
}
}

/// The Unicode matcher's spans over `xs`, or `REFUSED`.
pub fn v016_uni_spans(text: &str, xs: &[u8]) -> Str {
match v016_uni_matcher(text) {
Some(m) => {
let d: Vec<u8> = v016_raw(xs);
v016_spans(&find_all_bytes(&m, &d))
},
None => Str::lit("REFUSED"),
}
}

/// Whether byte-mode `text` matches all of `s`.
pub fn v016_bytes_whole(text: &str, s: &str) -> bool {
match v016_bytes_matcher(text) {
Some(m) => m.matches(s),
None => false,
}
}

#[test]
fn v0_1_6_bytes_a_whole_string_match_refuses_ill_formed_utf_8_in_unicode_mode_and_accepts_raw_bytes_in_byte_mode() {
rt::testing::check(|| {
let dot: Matcher = Matcher::compile(".", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let negated: Matcher = Matcher::compile("[^a]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let empty: Matcher = Matcher::compile("", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let byte_dot: Matcher = Matcher::compile(".", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
// Flat-DFA Unicode matchers reject stray continuation bytes (even after an accepting state)
// and ill-formed leads instead of skipping continuations or decoding U+FFFD.
assert!(!matches_bytes(&dot, b"a\x80"));
assert!(!matches_bytes(&dot, b"\xc0\xaf"));
assert!(!matches_bytes(&dot, b"\xff"));
assert!(!matches_bytes(&dot, b"\xf0"));
assert!(!matches_bytes(&negated, b"\xff"));
assert!(!matches_bytes(&empty, b"\x80"));
// Byte-mode matchers still match arbitrary raw bytes through matches_bytes.
assert!(matches_bytes(&byte_dot, b"\xff"));
// Valid UTF-8 still steps one scalar at a time.
assert!(dot.matches("é"));
assert!(negated.matches("é"));
assert!(empty.matches(""));
Ok(())
});
}

#[test]
fn next_candidate_keeps_matches_whose_required_byte_sits_at_or_past_to() {
rt::testing::check(|| {
// `ab` needs its `b` at byte 3, exactly `to`, while the match itself starts at 2.
let pair_byte: Matcher = Matcher::compile("ab", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(pair_byte.next_candidate(b"xxab", 0, 3), 2);
// `a\nb` places its required `\n`/`b` past `to = 1`, so `to - 1 = 0` lands inside the match.
let newline: Matcher = Matcher::compile("a\nb", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(newline.next_candidate(b"a\nb", 0, 1), 0);
// A date requires `-` four bytes into the match, so a window ending at 8 still holds it.
let date: Matcher = Matcher::compile("[0-9]{4}-[0-9]{2}-[0-9]{2}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(date.next_candidate(b"xx2024-05-03", 0, 8), 6);
// Leading date + 70 trailing bytes lands the hit inside the 64-byte Pair SIMD block (at = 4).
let mut simd_date: Vec<u8> = Vec::new();
rt::push_bytes(&mut simd_date, "2024-05-03".as_bytes());
for _i in 0u64..70 {
rt::push_byte(&mut simd_date, b'x');
}
assert_eq!(date.next_candidate(&simd_date, 0, 8), 4);
assert_eq!(date.next_candidate(&simd_date, 0, 3), 2);
// Trailing date after 70 bytes reaches the Pair scalar tail past the 64-byte block.
let mut tail_date: Vec<u8> = Vec::new();
for _i in 0u64..70 {
rt::push_byte(&mut tail_date, b'x');
}
rt::push_bytes(&mut tail_date, "2024-05-03".as_bytes());
assert_eq!(date.next_candidate(&tail_date, 0, 76), 74);
assert_eq!(date.next_candidate(&tail_date, 0, 72), 71);
// `@` is required one byte into an address; when it sits at or past `to`, `to - 1` lands
// inside the matching record (`a@b.co` at byte 4), never an earlier non-matching line.
let mail: Matcher = Matcher::compile("\\w+@\\w+\\.\\w+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(mail.next_candidate(b"a@b.co", 0, 1), 0);
assert_eq!(mail.next_candidate(b"x\ny\na@b.co", 0, 5), 4);
assert_eq!(mail.next_candidate(b"zzzz", 0, 2), 2);
// Folded Byte prefilter (`find_byte2`) with `to < data.len`.
let folded: Matcher = Matcher::compile("(?i)\\w+z\\w+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(folded.next_candidate(b"abZcd", 0, 2), 1);
assert_eq!(folded.next_candidate(b"abZcd", 0, 5), 2);
Ok(())
});
}

#[test]
fn v0_1_6_bytes_dot_and_negated_classes_step_single_bytes_under_no_unicode() {
rt::testing::check(|| {
let e_acute: &[u8] = b"\xc3\xa9";
// Unicode: one codepoint, so one span; byte mode: two bytes, so two spans.
assert_eq!(&*v016_uni_spans(".", e_acute), "0-2");
assert_eq!(&*v016_byte_spans(".", e_acute), "0-1,1-2");
assert_eq!(&*v016_uni_spans("[^a]", e_acute), "0-2");
assert_eq!(&*v016_byte_spans("[^a]", e_acute), "0-1,1-2");
// A lone raw 0xFF is a scalar only to byte mode (Unicode mode refuses ill-formed UTF-8).
let raw_ff: &[u8] = b"\xff";
let mb: Matcher = Matcher::compile(".", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let mu: Matcher = Matcher::from_parsed(&parse_runtime(".")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let ff_bytes: Vec<u8> = v016_raw(raw_ff);
assert!(is_match_bytes(&mb, &ff_bytes));
assert!(!is_match_bytes(&mu, &ff_bytes));
// A whole-string dot consumes one byte, so `é` needs two of them in byte mode.
assert!(mu.matches("é"));
assert!(!mb.matches("é"));
assert!(v016_bytes_whole("..", "é"));
Ok(())
});
}

#[test]
fn v0_1_6_bytes_an_escape_above_x7f_names_the_raw_byte_under_no_unicode() {
rt::testing::check(|| {
// `\xff` is U+00FF's UTF-8 (c3 bf) in Unicode mode and the single byte ff in byte mode.
assert_eq!(&*v016_uni_spans("\\xff", b"\xc3\xbf"), "0-2");
assert_eq!(&*v016_uni_spans("\\xff", b"\xff"), "");
assert_eq!(&*v016_byte_spans("\\xff", b"\xff"), "0-1");
assert_eq!(&*v016_byte_spans("\\xff", b"\xc3\xbf"), "");
Ok(())
});
}

#[test]
fn v0_1_6_bytes_w_is_ascii_until_u_scoped_or_group_wide() {
rt::testing::check(|| {
let cafe: &[u8] = b"caf\xc3\xa9";
assert_eq!(&*v016_byte_spans("\\w+", cafe), "0-3");
assert_eq!(&*v016_byte_spans("(?u)\\w+", cafe), "0-5");
assert_eq!(&*v016_byte_spans("(?u:\\w+)", cafe), "0-5");
assert_eq!(&*v016_uni_spans("\\w+", cafe), "0-5");
// A scoped `(?-u:...)` inside Unicode drops back to bytes for its own atoms only.
assert_eq!(&*v016_uni_spans("(?-u:.)", b"\xc3\xa9"), "0-1,1-2");
assert_eq!(&*v016_uni_spans("(?u:.)", b"\xc3\xa9"), "0-2");
Ok(())
});
}

#[test]
fn v0_1_6_bytes_unicode_properties_are_refused_in_byte_mode_nul_spans_are_tracked() {
rt::testing::check(|| {
assert!(matches!(v016_bytes_matcher("\\p{L}"), None));
assert!(matches!(v016_bytes_matcher("(?u)\\p{L}"), Some(..)));
// The literal-NUL span `bgrep --null-data` refuses: a literal, an escape and a one-scalar
// class all name NUL; a class with another member simply loses it.
assert!(matches!(analyze("a\\x00b")?.literal_nul_at, Some(1)));
assert!(matches!(analyze("\\x00")?.literal_nul_at, Some(0)));
assert!(matches!(analyze("[\\x00]")?.literal_nul_at, Some(1)));
assert!(matches!(analyze("[a\\x00]")?.literal_nul_at, None));
assert!(matches!(analyze("[\\x00-\\x01]")?.literal_nul_at, None));
assert!(matches!(analyze("[^\\x00]")?.literal_nul_at, None));
assert!(matches!(analyze("\\n")?.literal_nul_at, None));
Ok(())
});
}
