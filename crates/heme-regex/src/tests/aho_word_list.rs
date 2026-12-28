//! `pkg/regex/aho_word_list_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_aho::*;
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

pub(crate) fn build_word_list(prefix: &str, count: u64) -> Str {
let mut out = Str::new();
for i in 0..count {
if i > 0 {
out.push_str("|");
}
out.push_str(&rt::text(&[&prefix, &i]));
}
out
}

pub(crate) fn build_padded_list(head: &[Str], total: u64) -> Str {
let mut out = Str::new();
for i in 0..head.len() as u64 {
if i > 0 {
out.push_str("|");
}
out.push_str(&head[i as usize]);
}
let mut idx: u64 = 0;
while head.len() as u64 + idx < total {
out.push_str(&rt::text(&[&"|padword", &idx]));
idx += 1;
}
out
}

pub(crate) fn compile_runtime(pattern: &str) -> Result<Matcher, Refused> {
Matcher::compile(pattern, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })
}

pub(crate) fn assert_span(got: Option<Span>, lo: u64, hi: u64) {
let Some(sp) = got else {
assert!(false);
return;
};
assert_eq!(sp.lo, lo);
assert_eq!(sp.hi, hi);
}

pub(crate) fn check_wide_pike(m: &Matcher, h: &str, sc: &mut Scratch) {
let ref_: Vec<Span> = pike_find_all_bytes(m, h.as_bytes());
let first: Option<Span> = if !ref_.is_empty() {
Some(ref_[0])
} else {
None
};
assert!(span_eq(find_bytes(m, h.as_bytes()), first));
assert!(span_eq(m.find_bytes_at_scratch(h.as_bytes(), 0, sc), first));
assert!(is_match_bytes(m, h.as_bytes()) == (!ref_.is_empty()));
assert!(m.is_match_bytes_at_scratch(h.as_bytes(), 0, sc) == (!ref_.is_empty()));
assert!(spans_eq(&find_all_bytes(m, h.as_bytes()), &ref_));
let mut out: Vec<Span> = Vec::new();
m.find_all_bytes_into_scratch(h.as_bytes(), sc, &mut out);
assert!(spans_eq(&out, &ref_));
let mut out2: Vec<Span> = Vec::new();
m.find_all_bytes_into(h.as_bytes(), &mut out2);
assert!(spans_eq(&out2, &ref_));
}

pub(crate) fn warm_capture(m: &Matcher, hay: &str, at: u64, w: &mut PikeWork) -> Option<Captures> {
let _budget = AllocBudget::new(0);
prelocate_capture_one(m, hay, at, false, w)
}

#[test]
fn wide_extraction_accepts_outer_word_boundaries_and_uniform_ascii_case_folding() {
rt::testing::check(|| {
let list70 = build_word_list("word", 70);
let list64 = build_word_list("word", 64);
let m_both = compile_runtime(&rt::text(&[&"\\b(?:", &list70, &")\\b"]))?;
assert!(matches!(m_both.wide, Some(_)));
let m_cap = compile_runtime(&rt::text(&[&"\\b(", &list70, &")\\b"]))?;
assert!(matches!(m_cap.wide, Some(_)));
let m_left = compile_runtime(&rt::text(&[&"\\b(?:", &list70, &")"]))?;
assert!(matches!(m_left.wide, Some(_)));
let m_right = compile_runtime(&rt::text(&[&"(?:", &list70, &")\\b"]))?;
assert!(matches!(m_right.wide, Some(_)));
let m_icase = compile_runtime(&rt::text(&[&"(?i)", &list70]))?;
assert!(matches!(m_icase.wide, Some(_)));
let m_icase_ascii = compile_runtime(&rt::text(&[&"(?i-u)", &list70]))?;
assert!(matches!(m_icase_ascii.wide, Some(_)));
let m_icase_wb = compile_runtime(&rt::text(&[&"(?i)\\b(?:", &list70, &")\\b"]))?;
assert!(matches!(m_icase_wb.wide, Some(_)));
// 64 arms stay on Teddy/DFA.
let m_64_wb = compile_runtime(&rt::text(&[&"\\b(?:", &list64, &")\\b"]))?;
assert!(matches!(m_64_wb.wide, None));
let m_64_i = compile_runtime(&rt::text(&[&"(?i)", &list64]))?;
assert!(matches!(m_64_i.wide, None));
// Mixed case sensitivity, non-ASCII Unicode fold, mixed \b, and \B stay off the wide path.
let m_mixed_case = compile_runtime(&rt::text(&[&"(?i:alpha)|", &list70]))?;
assert!(matches!(m_mixed_case.wide, None));
let m_uni_fold = compile_runtime(&rt::text(&[&"(?i)caf\\u{e9}|", &list70]))?;
assert!(matches!(m_uni_fold.wide, None));
let m_mixed_wb = compile_runtime(&rt::text(&[&"\\b(?:", &list70, &")(?-u:\\b)"]))?;
assert!(matches!(m_mixed_wb.wide, None));
let m_not_wb = compile_runtime(&rt::text(&[&"\\B(?:", &list70, &")\\B"]))?;
assert!(matches!(m_not_wb.wide, None));
Ok(())
});
}

#[test]
fn wide_word_boundary_alternation_enforces_both_edges_tie_breaks_and_non_word_arms() {
rt::testing::check(|| {
let list = build_padded_list(&[Str::lit("a"), Str::lit("ab"), Str::lit("a b"), Str::lit("c\\+\\+"), Str::lit("\\+foo")], 70);
let m = compile_runtime(&rt::text(&[&"\\b(?:", &list, &")\\b"]))?;
assert!(matches!(m.wide, Some(_)));
// Basic word vs embedded matches, and `from` keeping preceding word context.
assert_span(find(&m, "xpadword5 padword5y padword5_ padword5!"), 30, 38);
assert_span(find_at(&m, "xpadword0 padword1", 1), 10, 18);
// Rejected shorter arm at index 0 must not hide longer arm at the same start.
assert_span(find(&m, "ab "), 0, 2);
// Rejected longer arm must not hide shorter arm at the same start.
let list_rev = build_padded_list(&[Str::lit("a b"), Str::lit("a")], 70);
let m_rev = compile_runtime(&rt::text(&[&"\\b(?:", &list_rev, &")\\b"]))?;
assert_span(find(&m_rev, "a bc"), 0, 1);
assert_span(find(&m_rev, "a b "), 0, 3);
// Leftmost-longest mode prefers the longer boundary-valid arm.
let m_long = Matcher::compile(&rt::text(&[&"\\b(?:", &list, &")\\b"]), CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(m_long.wide, Some(_)));
assert_span(find(&m_long, "a b "), 0, 3);
// Arms starting or ending with non-word characters require an adjacent word character.
assert!(matches!(find(&m, "c++ "), None));
assert_span(find(&m, "c++x"), 0, 3);
assert!(matches!(find(&m, " +foo "), None));
assert_span(find(&m, "x+foo "), 1, 5);
// One-sided boundaries.
let words = build_word_list("item", 70);
let m_left = compile_runtime(&rt::text(&[&"\\b(?:", &words, &")"]))?;
assert_span(find(&m_left, "xitem3 item3y"), 7, 12);
let m_right = compile_runtime(&rt::text(&[&"(?:", &words, &")\\b"]))?;
assert_span(find(&m_right, "item3y xitem3"), 8, 13);
// Captures and whole-string matches still resolve accurately.
let m_cap = compile_runtime(&rt::text(&[&"\\b(", &words, &")\\b"]))?;
let Some(cap) = m_cap.captures("xx item12 yy") else {
assert!(false);
return Ok(());
};
assert_span(cap.get(0), 3, 9);
assert_span(cap.get(1), 3, 9);
assert!(m_cap.matches("item12"));
assert!(!m_cap.matches("item12x"));
Ok(())
});
}

#[test]
fn wide_word_boundary_alternation_matches_unicode_ascii_and_ill_formed_utf_8_rules() {
rt::testing::check(|| {
let list = build_word_list("tok", 70);
let m_uni = compile_runtime(&rt::text(&[&"\\b(?:", &list, &")\\b"]))?;
let m_ascii = compile_runtime(&rt::text(&[&"(?-u)\\b(?:", &list, &")\\b"]))?;
assert!(matches!(m_uni.wide, Some(_)));
assert!(matches!(m_ascii.wide, Some(_)));
// U+00E9 (e-acute, 2 UTF-8 bytes) is a Unicode word scalar, not an ASCII word byte.
let e_acute = "\u{e9}tok0";
assert!(matches!(find(&m_uni, e_acute), None));
assert_span(find(&m_ascii, e_acute), 2, 6);
// Unlike `-w`, `\b` treats a stray 0xFF byte as non-word in both modes.
let framed: [u8; 6] = [0xff, b't', b'o', b'k', b'0', 0xff];
assert_span(find_bytes(&m_uni, &framed), 1, 5);
assert_span(find_bytes(&m_ascii, &framed), 1, 5);
// Unicode `\b` uses decode_last across a stray continuation byte after a word scalar.
let stray_cont: [u8; 6] = [b'a', 0x80, b't', b'o', b'k', b'0'];
assert!(matches!(find_bytes(&m_uni, &stray_cont), None));
assert_span(find_bytes(&m_ascii, &stray_cont), 2, 6);
// ASCII whole-word treats stray 0xFF as non-word on both edges; Unicode rejects it.
let m_wa = Matcher::compile(&rt::text(&[&"(?i)", &list]), CompileOptions { unicode: false, word: true, budget: BudgetMode::Runtime, ucp: false, longest: false, dialect: Dialect::Default })?;
let m_wu = Matcher::compile(&rt::text(&[&"(?i)", &list]), CompileOptions { unicode: true, word: true, budget: BudgetMode::Runtime, ucp: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_wa.wide, Some(_)));
assert!(matches!(m_wu.wide, Some(_)));
let trail: [u8; 5] = [b't', b'o', b'k', b'0', 0xff];
let lead: [u8; 5] = [0xff, b't', b'o', b'k', b'0'];
assert_span(find_bytes(&m_wa, &trail), 0, 4);
assert_eq!(m_wa.next_candidate(&trail, 0, 5), 0);
assert_span(find_bytes(&m_wa, &lead), 1, 5);
assert!(matches!(find_bytes(&m_wu, &trail), None));
assert!(matches!(find_bytes(&m_wu, &lead), None));
let tw = build_padded_list(&[Str::lit("a"), Str::lit("(?u:s)")], 70);
let m_twa = Matcher::compile(&rt::text(&[&"(?i)", &tw]), CompileOptions { unicode: false, word: true, budget: BudgetMode::Runtime, ucp: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_twa.wide, Some(_)));
let a_trail: [u8; 2] = [b'a', 0xff];
let a_twin: [u8; 4] = [b'a', 0xff, 0xc5, 0xbf];
assert_span(find_bytes(&m_twa, &a_trail), 0, 1);
assert_span(find_bytes(&m_twa, &a_twin), 0, 1);
Ok(())
});
}

#[test]
fn wide_word_boundary_alternation_works_over_more_than_63_distinct_character_classes() {
rt::testing::check(|| {
let mut pat = Str::new();
// 70 distinct printable ASCII characters (0x21 through 0x66) exceed PAT_CLASSES (64).
for i in 0u64..70 {
let code: u64 = 0x21 + i;
if i > 0 {
pat.push_str("|");
}
let hi = (code >> 4) as u8;
let lo = (code & 15) as u8;
let hex: [u8; 16] = [b'0', b'1', b'2', b'3', b'4', b'5', b'6', b'7', b'8', b'9', b'a', b'b', b'c', b'd', b'e', b'f'];
pat.push_str("\\x");
pat.push_str(&rt::text::from_scalar(hex[hi as u64 as usize] as u32));
pat.push_str(&rt::text::from_scalar(hex[lo as u64 as usize] as u32));
}
let m = compile_runtime(&rt::text(&[&"\\b(?:", &pat, &")\\b"]))?;
assert!(matches!(m.wide, Some(_)));
assert_span(find(&m, "abc a"), 4, 5);
assert_span(find(&m, "a!b"), 0, 1);
assert!(matches!(find(&m, " ! "), None));
let framed: [u8; 3] = [0xff, b'a', 0xff];
assert_span(find_bytes(&m, &framed), 1, 2);
// Stray continuation byte after a word scalar still uses Unicode decode_last.
let stray: [u8; 3] = [b'a', 0x80, b'b'];
assert_span(find_bytes(&m, &stray), 0, 1);
assert!(matches!(m.find_bytes_at(&stray, 2), None));
assert!(m.matches("a"));
assert!(!m.matches("ab"));
// Non-builtin ASCII word tables lower to byte_matcher; custom non-ASCII tables stay refused.
let m_asc = Matcher::compile_with_unicode(&pat, &ascii(), CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_asc.wide, Some(_)));
assert_span(find(&m_asc, "a\u{e9}"), 0, 1);
assert!(matches!(find(&m_asc, "ab"), None));
assert!(matches!(Matcher::compile_with_unicode(&pat, &wide(), CompileOptions { unicode: false, word: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.wide, Some(_)));
let m_wb = Matcher::compile_with_unicode(&rt::text(&[&"(?-u)\\b(?:", &pat, &")\\b"]), &wide(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_wb.wide, Some(_)));
let p_no_u = parse_runtime_with_unicode(&rt::text(&[&"(?-u)", &pat]), &wide())?;
assert!(matches!(Matcher::from_parsed(&p_no_u, CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.wide, Some(_)));
for (p, w) in [(pat.clone(), true), (rt::text(&[&"\\b(?:", &pat, &")\\b"]), false)].iter() {
let refused = match 'try_6: {
let _ = match Matcher::compile_with_unicode(p, &wide(), CompileOptions { word: *w, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, };
assert!(refused);
}
Ok(())
});
}

#[test]
fn wide_folded_alternation_matches_ascii_case_and_unicode_long_s_and_kelvin_twins() {
rt::testing::check(|| {
let list = build_padded_list(&[Str::lit("as"), Str::lit("a"), Str::lit("ask"), Str::lit("key_1")], 70);
let m = compile_runtime(&rt::text(&[&"(?i)", &list]))?;
assert!(matches!(m.wide, Some(_)));
// Pure ASCII mixed case and unrelated UTF-8 sharing 0xC5 (U+0142) or 0xE2 (U+2014) leads.
assert_span(find(&m, "zz KEY_1"), 3, 8);
assert!(!is_match(&m, "\u{142} \u{2014} zzzz"));
assert_span(find(&m, "\u{142} \u{2014} PADWORD9"), 7, 15);
// U+017F (long s, 2 bytes) and U+212A (Kelvin sign, 3 bytes) match via PikeVM fallback.
let long_s_hay = "a\u{17f}";
assert!(is_match(&m, long_s_hay));
// "as" (arm 0) must beat "a" (arm 1) at byte 0 even when spelled with U+017F.
assert_span(find(&m, long_s_hay), 0, 3);
let kelvin_hay = "zz \u{212a}ey_1";
assert!(is_match(&m, kelvin_hay));
assert_span(find(&m, kelvin_hay), 3, 10);
// find_all and scratch entry points stay exact on twin-bearing inputs.
let both_hay = "a\u{17f} \u{212a}ey_1 KEY_1";
let all = find_all(&m, both_hay);
assert_eq!(all.len() as u64, 3);
assert_span(Some(all[0]), 0, 3);
assert_span(Some(all[1]), 4, 11);
assert_span(Some(all[2]), 12, 17);
let mut sc = m.scratch();
assert!(m.is_match_bytes_at_scratch(kelvin_hay.as_bytes(), 0, &mut sc));
assert!(!m.is_match_bytes_at_scratch("zz \u{17f} zz".as_bytes(), 0, &mut sc));
assert_span(m.find_bytes_at_scratch(long_s_hay.as_bytes(), 0, &mut sc), 0, 3);
let mut sc_out: Vec<Span> = Vec::new();
m.find_all_bytes_into_scratch(both_hay.as_bytes(), &mut sc, &mut sc_out);
assert_eq!(sc_out.len() as u64, 3);
assert_span(Some(sc_out[0]), 0, 3);
// next_candidate must report a candidate below `to` when a twin sits at or past `to`.
let twin_only = build_padded_list(&[Str::lit("bs"), Str::lit("bk")], 70);
let m_twin = compile_runtime(&rt::text(&[&"(?i)", &twin_only]))?;
assert!(matches!(m_twin.wide, Some(_)));
assert_eq!(m_twin.next_candidate("b\u{17f}".as_bytes(), 0, 1), 0);
assert_eq!(m_twin.next_candidate("xxb\u{212a}".as_bytes(), 0, 3), 2);
assert_eq!(m_twin.next_candidate("xxb\u{212a}".as_bytes(), 0, 6), 3);
assert_eq!(m_twin.next_candidate(b"zzzz", 0, 4), 4);
// ASCII-only `(?i-u)` does not match U+017F or U+212A.
let m_ascii = compile_runtime(&rt::text(&[&"(?i-u)", &twin_only]))?;
assert!(matches!(m_ascii.wide, Some(_)));
assert!(!is_match(&m_ascii, "b\u{17f} b\u{212a}"));
assert!(is_match(&m_ascii, "BS"));
// Combined `(?i)\b(?:...)\b` with twins and word boundaries, plus `word: true` on `(?i)`.
let m_both = compile_runtime(&rt::text(&[&"(?i)\\b(?:", &twin_only, &")\\b"]))?;
assert!(matches!(m_both.wide, Some(_)));
assert!(!is_match(&m_both, "xb\u{17f}"));
assert_span(find(&m_both, "xb\u{17f} b\u{17f}!"), 5, 8);
let m_wrap = Matcher::compile(&rt::text(&[&"(?i)", &twin_only]), CompileOptions { budget: BudgetMode::Runtime, word: true, unicode: true, ucp: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_wrap.wide, Some(_)));
assert!(!is_match(&m_wrap, "xBS"));
assert_span(find(&m_wrap, "xBS b\u{212a}!"), 4, 8);
Ok(())
});
}

#[test]
fn wide_folded_alternation_handles_mixed_mode_s_captures_longest_twins_and_chunk_boundaries() {
rt::testing::check(|| {
// Mixed ASCII-only and Unicode-folded `s` arms: U+017F must match only the second capture.
let mixed_s = build_padded_list(&[Str::lit("((?i-u:s))"), Str::lit("((?i:s))")], 70);
let m_mixed = compile_runtime(&rt::text(&[&"(?i)", &mixed_s]))?;
assert!(matches!(m_mixed.wide, Some(_)));
let Some(cap_s) = m_mixed.captures("ſ") else {
assert!(false);
return Ok(());
};
assert!(matches!(cap_s.get(1), None));
assert_span(cap_s.get(2), 0, 2);
// Leftmost-longest mode lets a twin-bearing longer arm beat an earlier shorter ASCII arm.
let long_list = build_padded_list(&[Str::lit("a"), Str::lit("as")], 70);
let m_long = Matcher::compile(&rt::text(&[&"(?i)", &long_list]), CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(m_long.wide, Some(_)));
assert_span(find(&m_long, "aſ"), 0, 3);
// Nonzero `from` landing inside a multi-byte UTF-8 scalar aligns to the next scalar.
let mut sc = m_long.scratch();
let mid_hay = "éaſ";
assert!(m_long.is_match_bytes_at_scratch(mid_hay.as_bytes(), 1, &mut sc));
assert_span(m_long.find_bytes_at_scratch(mid_hay.as_bytes(), 1, &mut sc), 2, 5);
assert!(matches!(m_long.find_bytes_at_scratch("aſ".as_bytes(), 2, &mut sc), None));
// Twin straddling the initial 256-byte chunk boundary (byte 255..257) is still found.
let mut straddle = Bytes::with_capacity(300);
for _ in 0u64..254 {
rt::push_byte(&mut straddle, b'z');
}
rt::push_byte(&mut straddle, b'b');
rt::push_bytes(&mut straddle, "ſ".as_bytes());
let bs_list = build_padded_list(&[Str::lit("bs"), Str::lit("bk"), Str::lit("k")], 70);
let m_bs = compile_runtime(&rt::text(&[&"(?i)", &bs_list]))?;
assert!(matches!(m_bs.wide, Some(_)));
assert_span(find_bytes(&m_bs, &straddle), 254, 257);
// ASCII hit strictly before a distant twin returns the ASCII hit without missing earlier wins.
let mut distant = Bytes::with_capacity(600);
for _ in 0u64..300 {
rt::push_byte(&mut distant, b'z');
}
rt::push_bytes(&mut distant, "BS".as_bytes());
for _ in 0u64..100 {
rt::push_byte(&mut distant, b'z');
}
rt::push_bytes(&mut distant, "bK".as_bytes());
assert_span(find_bytes(&m_bs, &distant), 300, 302);
assert_eq!(m_bs.next_candidate(&distant, 0, 305), 300);
// Repeated U+212A matches via find_bytes_at_scratch stay exact and avoid full-tail rescans.
let mut kelvins = Bytes::with_capacity(3000);
for _ in 0u64..1000 {
rt::push_bytes(&mut kelvins, "K".as_bytes());
}
let mut sc_k = m_bs.scratch();
let mut at: u64 = 0;
let mut count: u64 = 0;
while let Some(sp) = m_bs.find_bytes_at_scratch(&kelvins, at, &mut sc_k) {
assert_eq!(sp.lo, at);
assert_eq!(sp.hi, at + 3);
at = sp.hi;
count += 1;
}
assert_eq!(count, 1000);
Ok(())
});
}

#[test]
fn wide_folded_captures_reuse_pikework_cap_twin_arm_length_and_scan_trailing_twin_bytes() {
rt::testing::check(|| {
// Repeated twin-triggered captures reuse the caller's PikeWork with zero warm heap allocs.
let cap_list = build_padded_list(&[Str::lit("(s)")], 70);
let m_cap = compile_runtime(&rt::text(&[&"(?i)", &cap_list]))?;
assert!(matches!(m_cap.wide, Some(_)));
let mut w = pike_work_empty();
for _ in 0u64..2 {
let _ = prelocate_capture_one(&m_cap, "\u{17f}\u{17f}", 0, false, &mut w);
}
let Some(c2) = warm_capture(&m_cap, "\u{17f}\u{17f}", 2, &mut w) else {
assert!(false);
return Ok(());
};
assert_span(c2.get(1), 2, 4);
let mut cap_hay = Str::new();
for _ in 0u64..300 {
cap_hay.push_str("z");
}
for _ in 0u64..200 {
cap_hay.push_str("\u{17f}");
}
let caps = m_cap.captures_all(&cap_hay);
assert_eq!(caps.len() as u64, 200);
assert_span(caps[0].get(1), 300, 302);
assert_span(caps[199].get(1), 698, 700);
// Twin-bearing lists with an arm past AC_TWIN_CHUNK_MIN stay off AC; ASCII-only stays on.
let mut x256 = Str::new();
for _ in 0u64..256 {
x256.push_str("x");
}
let x257 = rt::text(&[&x256, &"x"]);
assert!(matches!(compile_runtime(&rt::text(&[&"(?i)", &build_padded_list(&[Str::lit("a"), Str::lit("s"), x256], 66)]))?.wide, Some(_)));
let over_list = build_padded_list(&[Str::lit("a"), Str::lit("s"), x257.clone()], 66);
let m_over = compile_runtime(&rt::text(&[&"(?i)", &over_list]))?;
assert!(matches!(m_over.wide, None));
assert_span(find(&m_over, "zz\u{17f}a"), 2, 4);
assert_span(find(&m_over, &rt::text(&[&"z", &x257])), 1, 258);
assert_eq!(find_all(&m_over, "aaaa").len() as u64, 4);
assert!(matches!(compile_runtime(&rt::text(&[&"(?i-u)", &over_list]))?.wide, Some(_)));
// Trailing-byte probe ignores false 0xBF (C3 BF) / 0xAA (E2 80 AA) and twins starting < from.
let m_sk = compile_runtime(&rt::text(&[&"(?i)", &build_padded_list(&[Str::lit("s"), Str::lit("k")], 70)]))?;
let Some(ac_sk) = &m_sk.wide else {
assert!(false);
return Ok(());
};
let probe: [u8; 10] = [0xc3, 0xbf, 0xe2, 0x80, 0xaa, 0xe2, 0x84, 0xaa, 0xc5, 0xbf];
assert_eq!(ac_first_fold_twin(ac_sk, &probe, 0, 10), 5);
assert_eq!(ac_first_fold_twin(ac_sk, &probe, 6, 10), 8);
assert_eq!(ac_first_fold_twin(ac_sk, &probe, 9, 10), 10);
let mut k_straddle = Bytes::with_capacity(260);
for _ in 0u64..254 {
rt::push_byte(&mut k_straddle, b'z');
}
rt::push_bytes(&mut k_straddle, "\u{212a}".as_bytes());
assert_span(find_bytes(&m_sk, &k_straddle), 254, 257);
// Lossy Unicode word edges stay off AC so stray bytes match PikeVM surrogate semantics.
let lossy_arms = rt::text(&[&"a|s|", &build_word_list("xpad", 250)]);
let p_lossy = parse_runtime_lossy(&rt::text(&[&"(?i)\\b(?:", &lossy_arms, &")\\b"]))?;
let m_lossy = Matcher::from_parsed(&p_lossy, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_lossy.wide, None));
assert!(m_lossy.use_pike);
let lossy_hay: [u8; 8] = [b'x', 0x80, b'a', b' ', b' ', 0xc5, 0xbf, b'x'];
assert_span(find_bytes(&m_lossy, &lossy_hay), 2, 3);
assert_eq!(find_all_bytes(&m_lossy, &lossy_hay).len() as u64, 1);
let p_lossy_w = parse_runtime_lossy(&rt::text(&[&"(?i)", &lossy_arms]))?;
assert!(matches!(Matcher::from_parsed(&p_lossy_w, CompileOptions { word: true, budget: BudgetMode::Runtime, unicode: true, ucp: false, longest: false, dialect: Dialect::Default })?.wide, None));
Ok(())
});
}

#[test]
fn twin_bearing_wide_matcher_bounds_pikevm_window_and_resumes_ac() {
rt::testing::check(|| {
let list = build_padded_list(&[Str::lit("a"), Str::lit("bs"), Str::lit("bk"), Str::lit("key_1")], 70);
let m = compile_runtime(&rt::text(&[&"(?i)", &list]))?;
assert!(matches!(m.wide, Some(_)));
// 256 KiB of non-matching candidate bytes after one non-matching twin at byte 0.
let mut big = Bytes::with_capacity(262_146);
rt::push_bytes(&mut big, "\u{17f}".as_bytes());
for _ in 0u64..131_072 {
rt::push_bytes(&mut big, "pp".as_bytes());
}
let big_s: Str = rt::bytes_into_str(big)?;
let mut sc = m.scratch();
assert!(matches!(m.find_bytes_at_scratch(big_s.as_bytes(), 0, &mut sc), None));
assert!(!m.is_match_bytes_at_scratch(big_s.as_bytes(), 0, &mut sc));
assert!(sc.pike.gen_ > 0 && sc.pike.gen_ < 4096);
let mut cw = pike_work_empty();
assert!(matches!(prelocate_capture_one(&m, &big_s, 0, false, &mut cw), None));
assert!(cw.gen_ > 0 && cw.gen_ < 4096);
// A twin at EOF after many ASCII matches must not send the prefix through PikeVM.
let mut tail = Bytes::with_capacity(8002);
for _ in 0u64..8_000 {
rt::push_byte(&mut tail, b'a');
}
rt::push_bytes(&mut tail, "\u{17f}".as_bytes());
let mut sc2 = m.scratch();
let mut out: Vec<Span> = Vec::new();
m.find_all_bytes_into_scratch(&tail, &mut sc2, &mut out);
assert_eq!(out.len() as u64, 8_000);
assert!(spans_eq(&out, &pike_find_all_bytes(&m, &tail)));
assert!(sc2.pike.gen_ > 0 && sc2.pike.gen_ < 4096);
Ok(())
});
}

#[test]
fn twin_bearing_wide_matcher_windows_match_full_pikevm_at_edges_and_bounds() {
rt::testing::check(|| {
let p8 = "aaaaaaaa";
let b9 = "bbbbbbbbb";
let z25 = "zzzzzzzzzzzzzzzzzzzzzzzzz";
let mut dense = Str::new();
for _ in 0u64..200 {
dense.push_str("\u{17f}\u{212a}");
}
dense.push_str(&rt::text(&[&"as ", &b9]));
let list = build_padded_list(&[rt::text(&[&p8, &"s"]), rt::text(&[&b9]), Str::lit("a"), Str::lit("as"), Str::lit("s"), Str::lit("bs"), Str::lit("bk"), Str::lit("key_1")], 70);
let m = compile_runtime(&rt::text(&[&"(?i)", &list]))?;
let m_long = Matcher::compile(&rt::text(&[&"(?i)", &list]), CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
let m_both = compile_runtime(&rt::text(&[&"(?i)\\b(?:", &list, &")\\b"]))?;
assert!(matches!(m.wide, Some(_)));
assert!(matches!(m_long.wide, Some(_)));
let Some(ac_both) = &m_both.wide else {
assert!(false);
return Ok(());
};
assert_eq!(ac_both.max_twin_len, 10);
// Every haystack exceeds tp + 24 (max_twin_len=10, overlap=14) so win_end < n.
let hays: Vec<Str> = vec![rt::text(&[&"x\u{17f} as ", &b9, &"\u{17f} a\u{212a} bs bk key_1"]), rt::text(&[&"\u{10400} ", &p8, &"\u{17f} ", &b9, &"\u{10400} \u{212a}ey_1 zzz"]), rt::text(&[&b9, &"\u{17f}", &p8, &"\u{212a}", &p8, &"\u{212a}", &b9]), Str::lit("x\u{17f}                     ax"), Str::lit("x\u{17f}                     as"), rt::text(&[&"x\u{17f}        ", &p8, &"\u{17f}\u{10400}z"]), rt::text(&[&"x\u{17f}        ", &p8, &"\u{17f}\u{1f600}z"]), dense];
let mut sc = m.scratch();
for h in hays.iter() {
check_wide_pike(&m, h, &mut sc);
check_wide_pike(&m_both, h, &mut sc);
assert!(spans_eq(&find_all_bytes(&m_long, h.as_bytes()), &pike_find_all_bytes(&m_long, h.as_bytes())));
}
// Non-matching twins near both window edges and before later ASCII matches.
let ns_list = build_padded_list(&[rt::text(&[&p8, &"s"]), rt::text(&[&b9]), Str::lit("a"), Str::lit("bs"), Str::lit("bk"), Str::lit("key_1")], 70);
let m_ns = compile_runtime(&rt::text(&[&"(?i)", &ns_list]))?;
assert!(matches!(m_ns.wide, Some(_)));
let ns_hays: Vec<Str> = vec![rt::text(&[&b9, &"\u{17f}", &z25]), rt::text(&[&"pp\u{17f}", &p8, &"\u{212a}", &z25, &"key_1"]), rt::text(&[&p8, &"\u{17f}", &p8, &"\u{212a}", &b9, &z25]), rt::text(&[&" ", &p8, &"\u{17f}\u{10400} ", &z25])];
let mut sc_ns = m_ns.scratch();
for h in ns_hays.iter() {
check_wide_pike(&m_ns, h, &mut sc_ns);
}
// Captures around truncated twin windows match full PikeVM slots.
let cap_list = build_padded_list(&[rt::text(&[&"(", &p8, &"s)"]), Str::lit("(s)"), Str::lit("(bk)")], 70);
let m_cap = compile_runtime(&rt::text(&[&"(?i)", &cap_list]))?;
let Some(ac_cap) = &m_cap.wide else {
assert!(false);
return Ok(());
};
assert!(matches!(ac_cap.fold_twins, AcFoldTwins::Both) && ac_cap.max_twin_len == 10);
for h in [rt::text(&[&"zz", &p8, &"\u{17f}", &z25]), rt::text(&[&"\u{212a}", &z25, &"ss b\u{212a}"])].iter() {
let ref_caps: Vec<Captures> = pike_captures_all_bytes(&m_cap, h.as_bytes());
let Some(got) = m_cap.captures(h) else {
assert!(false);
return Ok(());
};
assert!(!ref_caps.is_empty());
let rc = &ref_caps[0];
for i in 0u64..4 {
assert!(span_eq(got.get(i), rc.get(i)));
}
let all_caps: Vec<Captures> = m_cap.captures_all(h);
assert_eq!(all_caps.len() as u64, ref_caps.len() as u64);
for j in 0..ref_caps.len() as u64 {
for i in 0u64..4 {
assert!(span_eq(all_caps[j as usize].get(i), ref_caps[j as usize].get(i)));
}
}
}
Ok(())
});
}
