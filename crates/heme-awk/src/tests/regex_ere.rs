//! `apps/bawk2/regex_ere_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_array::*;
#[allow(unused_imports)]
use crate::tests_compound_assign::*;
#[allow(unused_imports)]
use crate::tests_eval_parity::*;
#[allow(unused_imports)]
use crate::tests_fmt::*;
#[allow(unused_imports)]
use crate::tests_inline_budget::*;
#[allow(unused_imports)]
use crate::tests_num::*;
#[allow(unused_imports)]
use crate::tests_opt::*;
#[allow(unused_imports)]
use crate::tests_parser::*;
#[allow(unused_imports)]
use crate::tests_pinv::*;
#[allow(unused_imports)]
use crate::tests_prefilter_arr_len::*;
#[allow(unused_imports)]
use crate::tests_record::*;
#[allow(unused_imports)]
use crate::tests_spine::*;
#[allow(unused_imports)]
use crate::tests_streams::*;
#[allow(unused_imports)]
use crate::tests_value_parity::*;
#[allow(unused_imports)]
use crate::tests_vm::*;

pub(crate) fn bytes_str(b: &Bytes) -> Str {
rt::text::from_utf8_lossy(b)
}

pub(crate) fn find_one(pat: &[u8], hay: &[u8], enc: Encoding, posix_mode: bool, wrap: bool) -> Result<Option<MatchSpan>, RegexError> {
let mut cache: RegexCache = RegexCache::new();
let h: RegexHandle = cache.get_or_compile(pat, enc, posix_mode, wrap)?;
Ok(cache.find_from(h, hay, 0, 0))
}

pub(crate) fn is_regex_err(pat: &[u8], enc: Encoding, posix_mode: bool, wrap: bool) -> bool {
matches!(compile_ere(pat, enc, posix_mode, wrap), Err(_))
}

pub(crate) fn is_too_deep(pat: &[u8], enc: Encoding, wrap: bool) -> bool {
matches!(translate_ere(pat, enc, false, wrap), Err(RegexError::TooDeep))
}

pub(crate) fn assert_prefilter_lit(pat: &[u8], want: &[u8], want_exact: bool) {
let pf = extract_regex_prefilter(pat, Encoding::Utf8, false);
let Prefilter::ReqLit { needle, exact } = &pf else {
assert!(false);
return;
};
assert!(*exact == want_exact);
assert!(needle == want);
}

pub(crate) fn subst_one(pat: &[u8], repl: &[u8], src: &[u8], mode: SubMode, enc: Encoding, posix_mode: bool) -> Result<(u64, Str), rt::OneOf2<RegexError, RuntimeError>> {
let mut cache: RegexCache = RegexCache::new();
let h: RegexHandle = cache.get_or_compile(pat, enc, posix_mode, false).map_err(rt::OneOf2::A)?;
let mut out: Bytes = Bytes::new();
let n = ere_subst_into(&mut cache, h, mode, repl, src, &mut out, MAX_STR_BYTES).map_err(rt::OneOf2::B)?;
Ok((n, bytes_str(&out)))
}

#[test]
fn leftmost_longest_ere_matching_across_teddy_and_dfa_pike_backends() {
rt::testing::check(|| {
for &enc in [Encoding::Single, Encoding::Utf8].iter() {
assert!(matches!(find_one(b"a|ab", b"ab", enc, false, false)?, Some(MatchSpan { lo: 0, hi: 2 })));
assert!(matches!(find_one(b"a|ab|abc", b"zabc", enc, false, false)?, Some(MatchSpan { lo: 1, hi: 4 })));
assert!(matches!(find_one(b"dog|doghouse|zzz", b"xxdoghouseyy", enc, false, false)?, Some(MatchSpan { lo: 2, hi: 10 })));
assert!(matches!(find_one(b"dog|zzz", b"xxzzzyy", enc, false, false)?, Some(MatchSpan { lo: 2, hi: 5 })));
assert!(matches!(find_one(b"(a|ab)(c|bc)", b"abc", enc, false, false)?, Some(MatchSpan { lo: 0, hi: 3 })));
assert!(matches!(find_one(b"(a|ab)(c|bc)", b"zabc", enc, false, false)?, Some(MatchSpan { lo: 1, hi: 4 })));
assert!(matches!(find_one(b"(ab|a)(b|bc)", b"abc", enc, false, false)?, Some(MatchSpan { lo: 0, hi: 3 })));
assert!(matches!(find_one(b"(ab|a)(b|bc)", b"abb", enc, false, false)?, Some(MatchSpan { lo: 0, hi: 3 })));
assert!(matches!(find_one(b"^a|^ab", b"ab", enc, false, false)?, Some(MatchSpan { lo: 0, hi: 2 })));
assert!(matches!(find_one(b"b*|a", b"ab", enc, false, false)?, Some(MatchSpan { lo: 0, hi: 1 })));
assert!(matches!(find_one(b"(|a)*", b"aa", enc, false, false)?, Some(MatchSpan { lo: 0, hi: 2 })));
assert!(matches!(find_one(b"abc+?", b"abccc", enc, false, false)?, Some(MatchSpan { lo: 0, hi: 5 })));
assert!(matches!(find_one(b"abc+?", b"ab", enc, false, false)?, Some(MatchSpan { lo: 0, hi: 2 })));
assert!(matches!(find_one(b"a.b", b"a\nb", enc, false, false)?, Some(MatchSpan { lo: 0, hi: 3 })));
assert!(matches!(find_one(b"^b", b"a\nb", enc, false, false)?, None));
assert!(matches!(find_one(b"a$", b"a\nb", enc, false, false)?, None));
assert!(matches!(find_one(b"\\b", b"a\x08b", enc, false, false)?, Some(MatchSpan { lo: 1, hi: 2 })));
assert!(matches!(find_one(b"\\d", b"5d", enc, false, false)?, Some(MatchSpan { lo: 1, hi: 2 })));
}
Ok(())
});
}

#[test]
fn redundant_paren_collapsing_handles_10k_deep_nesting_and_rejects_40_deep_alternation() {
rt::testing::check(|| {
assert_eq!(&*bytes_str(&translate_ere(b"(((a)))", Encoding::Utf8, false, false)?), "(?s)a");
assert_eq!(&*bytes_str(&translate_ere(b"((a|b))", Encoding::Utf8, false, false)?), "(?s)(?:a|b)");
assert_eq!(&*bytes_str(&translate_ere(b"()", Encoding::Utf8, false, false)?), "(?s)(?:)");
assert_eq!(&*bytes_str(&translate_ere(b"((()))", Encoding::Utf8, false, false)?), "(?s)(?:)");
assert_eq!(&*bytes_str(&translate_ere(b"(((ab)))+", Encoding::Utf8, false, false)?), "(?s)(?:ab)+");
assert_eq!(&*bytes_str(&translate_ere(b"((a+))+", Encoding::Utf8, false, false)?), "(?s)(?:a+)+");
assert_eq!(&*bytes_str(&translate_ere(b"((a|b))+", Encoding::Utf8, false, false)?), "(?s)(?:a|b)+");
assert_eq!(&*bytes_str(&translate_ere(b"((a))+", Encoding::Utf8, false, false)?), "(?s)a+");
assert_eq!(&*bytes_str(&translate_ere(b"(((a)))", Encoding::Single, false, false)?), "(?s-u)a");
// 10,000-deep redundant parens around literal and non-literal class
let mut deep_a: Bytes = Bytes::with_capacity(20001);
for _i in 0u64..10000 {
rt::push_byte(&mut deep_a, b'(');
}
rt::push_byte(&mut deep_a, b'a');
for _i in 0u64..10000 {
rt::push_byte(&mut deep_a, b')');
}
assert_eq!(&*bytes_str(&translate_ere(&deep_a, Encoding::Utf8, false, false)?), "(?s)a");
assert!(matches!(find_one(&deep_a, b"zzazz", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 2, hi: 3 })));
let mut deep_cls: Bytes = Bytes::with_capacity(20006);
for _i in 0u64..10000 {
rt::push_byte(&mut deep_cls, b'(');
}
rt::push_bytes(&mut deep_cls, "[0-9]+".as_bytes());
for _i in 0u64..10000 {
rt::push_byte(&mut deep_cls, b')');
}
assert!(matches!(find_one(&deep_cls, b"x42y", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 1, hi: 3 })));
// 40-deep non-redundant nested alternation -> RegexError.TooDeep
let mut deep_alt: Bytes = Bytes::with_capacity(161);
for _i in 0u64..40 {
rt::push_bytes(&mut deep_alt, "(a|".as_bytes());
}
rt::push_byte(&mut deep_alt, b'b');
for _i in 0u64..40 {
rt::push_byte(&mut deep_alt, b')');
}
assert!(is_too_deep(&deep_alt, Encoding::Utf8, false));
assert!(is_regex_err(&deep_alt, Encoding::Utf8, false, false));
// 31-deep nested alternation passes without paragraph_wrap, 32-deep fails
let mut alt31: Bytes = Bytes::with_capacity(125);
for _i in 0u64..31 {
rt::push_bytes(&mut alt31, "(a|".as_bytes());
}
rt::push_byte(&mut alt31, b'b');
for _i in 0u64..31 {
rt::push_byte(&mut alt31, b')');
}
assert!(matches!(find_one(&alt31, b"b", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 0, hi: 1 })));
assert!(is_too_deep(&alt31, Encoding::Utf8, true));
let mut alt32: Bytes = Bytes::with_capacity(129);
for _i in 0u64..32 {
rt::push_bytes(&mut alt32, "(a|".as_bytes());
}
rt::push_byte(&mut alt32, b'b');
for _i in 0u64..32 {
rt::push_byte(&mut alt32, b')');
}
assert!(is_too_deep(&alt32, Encoding::Utf8, false));
Ok(())
});
}

#[test]
fn strict_ere_errors_and_valid_bracket_collating_and_interval_syntax() {
rt::testing::check(|| {
assert!(is_regex_err(b"a{5,2}", Encoding::Utf8, false, false));
assert!(is_regex_err(b"a{5,2}", Encoding::Single, true, false));
assert!(is_regex_err(b"{5,2}", Encoding::Utf8, false, false));
assert!(is_regex_err(b"a{256}", Encoding::Utf8, false, false));
assert!(is_regex_err(b"a{257}", Encoding::Utf8, false, false));
assert!(is_regex_err(b"a{0,257}", Encoding::Utf8, false, false));
assert!(is_regex_err(b"a{99999999999999}", Encoding::Utf8, false, false));
assert!(is_regex_err(b"{257}", Encoding::Utf8, false, false));
assert!(is_regex_err(b"{2}", Encoding::Utf8, true, false));
assert!(is_regex_err(b"[z-a]", Encoding::Utf8, false, false));
assert!(is_regex_err(b"[z-a]", Encoding::Single, true, false));
assert!(is_regex_err(b"a\\", Encoding::Utf8, false, false));
assert!(is_regex_err(b"\\", Encoding::Single, true, false));
assert!(is_regex_err(b"[a\\", Encoding::Utf8, false, false));
assert!(is_regex_err(b"[abc", Encoding::Utf8, false, false));
assert!(is_regex_err(b"(", Encoding::Utf8, false, false));
assert!(is_regex_err(b"(a", Encoding::Utf8, false, false));
assert!(is_regex_err(b")(", Encoding::Utf8, false, false));
assert!(is_regex_err(b"*a", Encoding::Utf8, false, false));
assert!(is_regex_err(b"+a", Encoding::Utf8, false, false));
assert!(is_regex_err(b"?a", Encoding::Utf8, false, false));
assert!(is_regex_err(b"$^", Encoding::Utf8, false, false));
assert!(is_regex_err(b"[[:bogus:]]", Encoding::Utf8, false, false));
assert!(is_regex_err(b"[[:word:]]", Encoding::Utf8, false, false));
assert!(is_regex_err(b"[[:^alpha:]]", Encoding::Utf8, false, false));
assert!(is_regex_err(b"[[.ch.]]", Encoding::Utf8, false, false));
assert!(is_regex_err(b"[[..]]", Encoding::Utf8, false, false));
assert!(is_regex_err(b"[[=ch=]]", Encoding::Utf8, false, false));
// Valid constructs
assert!(matches!(find_one(b"[/]", b"a/b", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 1, hi: 2 })));
assert!(matches!(find_one(b"[/]", b"a/b", Encoding::Single, true, false)?, Some(MatchSpan { lo: 1, hi: 2 })));
assert!(matches!(find_one(b"[[.a.]]", b"bac", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 1, hi: 2 })));
assert!(matches!(find_one(b"[[.a.]-[.c.]]", b"zby", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 1, hi: 2 })));
assert!(matches!(find_one(b"[[=a=]]", b"bac", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 1, hi: 2 })));
assert!(matches!(find_one(b"[[:alpha:]]+", "12éWater34".as_bytes(), Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 2, hi: 9 })));
assert!(matches!(find_one(b"[[:alpha:]]+", "12éab34".as_bytes(), Encoding::Single, false, false)?, Some(MatchSpan { lo: 4, hi: 6 })));
assert!(matches!(find_one(b"[]a]", b"x]y", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 1, hi: 2 })));
assert!(matches!(find_one(b"[-a]", b"x-y", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 1, hi: 2 })));
assert!(matches!(find_one(b"{abc}", b"x{abc}y", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 1, hi: 6 })));
assert!(matches!(find_one(b"a{0}", b"b", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 0, hi: 0 })));
assert!(matches!(find_one(b"a{1,3}", b"baaaac", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 1, hi: 4 })));
let mut a255: Bytes = Bytes::with_capacity(255);
for _i in 0u64..255 {
rt::push_byte(&mut a255, b'a');
}
assert!(matches!(find_one(b"a{255}", &a255, Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 0, hi: 255 })));
// Surrogate-escaped invalid UTF-8 matches isolated byte, not lead byte of 'é'
assert!(matches!(find_one(b"\\xc3", &[0xc3, 0xa9], Encoding::Utf8, false, false)?, None));
assert!(matches!(find_one(b"\\xc3", &[0x41, 0xc3, 0x42], Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 1, hi: 2 })));
Ok(())
});
}

#[test]
fn unclosed_posix_inner_bracket_constructs_are_rejected_while_valid_ones_match() {
rt::testing::check(|| {
let invalid: &[Str] = &[Str::lit("[[:]"), Str::lit("[[.]"), Str::lit("[[=]"), Str::lit("[^[:]"), Str::lit("[^[.]"), Str::lit("[^[=]"), Str::lit("[[:alpha]"), Str::lit("[[.a]"), Str::lit("[[=a]"), Str::lit("[[:a]b:]]"), Str::lit("[[:]:]]"), Str::lit("[[:]]"), Str::lit("[[.]]"), Str::lit("[[=]]"), Str::lit("[[:"), Str::lit("[[."), Str::lit("[[="), Str::lit("[[::]]"), Str::lit("[[..]]"), Str::lit("[[==]]"), Str::lit("[[:alpha:]"), Str::lit("[[.a.]"), Str::lit("[[=a=]"), Str::lit("[A-[:]"), Str::lit("[A-[.]"), Str::lit("[A-[=]"), Str::lit("[a-[:]"), Str::lit("[a-[.]"), Str::lit("[a-[=]"), Str::lit("([[:])"), Str::lit("^ab[[:]"), Str::lit("[[:]+"), Str::lit("a[[:]*"), Str::lit("[[.\\].]]"), Str::lit("[[:\\]:]]"), Str::lit("[[.a\\.]]")];
let one: MatchSpan = MatchSpan { lo: 1, hi: 2 };
for &enc in [Encoding::Utf8, Encoding::Single].iter() {
for &posix in [false, true].iter() {
for pat in invalid.iter() {
assert!(matches!(compile_ere(pat.as_bytes(), enc, posix, false), Err(RegexError::Invalid(_))));
}
assert!(matches!(compile_ere(b"[[:]", enc, posix, true), Err(RegexError::Invalid(_))));
assert!(matches!(extract_regex_prefilter(b"foo[[:]bar", enc, posix), Prefilter::Any));
assert!(matches!(extract_regex_prefilter(b"foo[[.]bar", enc, posix), Prefilter::Any));
assert!(matches!(extract_regex_prefilter(b"foo[[=]bar", enc, posix), Prefilter::Any));
assert!(matches!(extract_regex_prefilter(b"foo[A-[:]bar", enc, posix), Prefilter::Any));
assert!(matches!(extract_regex_prefilter(b"(foo[[:]bar)", enc, posix), Prefilter::Any));
assert!(matches!(extract_regex_prefilter(b"foo.bar[[:alpha:]", enc, posix), Prefilter::Any));
assert!(matches!(extract_regex_prefilter(b"foo.bar[a\\", enc, posix), Prefilter::Any));
assert!(find_one(b"[[.].]]", b"a]b", enc, posix, false)? == Some(one));
assert!(find_one(b"[[=]=]]", b"a]b", enc, posix, false)? == Some(one));
assert!(find_one(b"[[...]]", b"a.b", enc, posix, false)? == Some(one));
assert!(find_one(b"[[===]]", b"a=b", enc, posix, false)? == Some(one));
assert!(find_one(b"[[./.]]", b"a/b", enc, posix, false)? == Some(one));
assert!(find_one(b"[[:alpha:]]", b"1a2", enc, posix, false)? == Some(one));
assert!(find_one(b"[A-[.Z.]]", b"1M2", enc, posix, false)? == Some(one));
assert!(find_one(b"[[.].]-z]", b"1a2", enc, posix, false)? == Some(one));
assert!(find_one(b"[\\[:]", b"a[b", enc, posix, false)? == Some(one));
assert!(find_one(b"[\\[:]", b"a:b", enc, posix, false)? == Some(one));
assert!(find_one(b"[\\[.]", b"a[b", enc, posix, false)? == Some(one));
assert!(find_one(b"[\\[.]", b"a.b", enc, posix, false)? == Some(one));
assert!(find_one(b"[[.\\.]]", b"a\\b", enc, posix, false)? == Some(one));
assert!(find_one(b"[[]", b"a[b", enc, posix, false)? == Some(one));
assert!(find_one(b"[[a]", b"1a2", enc, posix, false)? == Some(one));
assert!(find_one(b"[:]", b"a:b", enc, posix, false)? == Some(one));
assert!(find_one(b"[.]", b"a.b", enc, posix, false)? == Some(one));
assert!(find_one(b"[=]", b"a=b", enc, posix, false)? == Some(one));
}
assert!(matches!(parse_one_bracket_at(b"[[:]", 0, enc), None));
assert!(matches!(parse_one_bracket_at(b"[[.]", 0, enc), None));
assert!(matches!(parse_one_bracket_at(b"[[=]", 0, enc), None));
assert!(matches!(parse_one_bracket_at(b"[A-[:]", 0, enc), None));
}
assert!(strip_outer_parens(b"([[:])") == b"([[:])");
assert!(strip_outer_parens(b"([[.])") == b"([[.])");
assert!(strip_outer_parens(b"([[=])") == b"([[=])");
assert!(strip_outer_parens(b"([[:alpha:]])") == b"[[:alpha:]]");
Ok(())
});
}

#[test]
fn utf_8_alpha_keeps_alnum_alpha_digit_for_non_ascii_nd() {
rt::testing::check(|| {
// Non-ASCII Nd: Arabic-Indic U+0660, Devanagari U+0966, fullwidth U+FF10.
for &d in ["٠", "०", "０"].iter() {
let full = MatchSpan { lo: 0, hi: d.len() as u64 };
assert!(find_one(b"[[:alpha:]]", d.as_bytes(), Encoding::Utf8, false, false)? == Some(full));
assert!(find_one(b"[[:alpha:]_]", d.as_bytes(), Encoding::Utf8, false, false)? == Some(full));
assert!(matches!(find_one(b"[^[:alpha:]]", d.as_bytes(), Encoding::Utf8, false, false)?, None));
assert!(find_one(b"[[:alnum:]]", d.as_bytes(), Encoding::Utf8, false, false)? == Some(full));
assert!(matches!(find_one(b"[[:digit:]]", d.as_bytes(), Encoding::Utf8, false, false)?, None));
assert!(matches!(find_one(b"[^[:alpha:][:digit:]]", d.as_bytes(), Encoding::Utf8, false, false)?, None));
}
for &d in ["0", "5", "9"].iter() {
let one = MatchSpan { lo: 0, hi: 1 };
assert!(matches!(find_one(b"[[:alpha:]]", d.as_bytes(), Encoding::Utf8, false, false)?, None));
assert!(find_one(b"[[:alnum:]]", d.as_bytes(), Encoding::Utf8, false, false)? == Some(one));
assert!(find_one(b"[[:digit:]]", d.as_bytes(), Encoding::Utf8, false, false)? == Some(one));
}
for &ch in ["a", "Z", "é", "α"].iter() {
let full = MatchSpan { lo: 0, hi: ch.len() as u64 };
assert!(find_one(b"[[:alpha:]]", ch.as_bytes(), Encoding::Utf8, false, false)? == Some(full));
assert!(matches!(find_one(b"[^[:alpha:]]", ch.as_bytes(), Encoding::Utf8, false, false)?, None));
}
let span = find_one(b"[[:alpha:]_]+", "٠_éα0".as_bytes(), Encoding::Utf8, false, false)?;
assert!(span == (Some(MatchSpan { lo: 0, hi: 7 })));
// Single-byte (C/POSIX) mode stays ASCII-only.
assert!(matches!(find_one(b"[[:alpha:]]", "٠".as_bytes(), Encoding::Single, false, false)?, None));
assert!(matches!(find_one(b"[[:alpha:]]", "é".as_bytes(), Encoding::Single, false, false)?, None));
assert!(find_one(b"[[:alpha:]]", b"a", Encoding::Single, false, false)? == (Some(MatchSpan { lo: 0, hi: 1 })));
assert!(matches!(find_one(b"[[:alpha:]]", b"0", Encoding::Single, false, false)?, None));
Ok(())
});
}

#[test]
fn ere_subst_into_matches_gawk_in_default_and_posix_modes_plus_zero_length_matches() {
rt::testing::check(|| {
// 2 raw backslashes: default keeps 2, posix collapses to 1
let (n1, s1) = subst_one(b"b", b"\\\\", b"abc", SubMode::Sub, Encoding::Utf8, false)?;
assert!(n1 == 1 && s1 == "a\\\\c");
let (n2, s2) = subst_one(b"b", b"\\\\", b"abc", SubMode::Sub, Encoding::Utf8, true)?;
assert!(n2 == 1 && s2 == "a\\c");
// 1 backslash + & -> literal &
let (n3, s3) = subst_one(b"b", b"\\&", b"abc", SubMode::Sub, Encoding::Utf8, false)?;
assert!(n3 == 1 && s3 == "a&c");
let (n4, s4) = subst_one(b"b", b"\\&", b"abc", SubMode::Sub, Encoding::Utf8, true)?;
assert!(n4 == 1 && s4 == "a&c");
// 2 backslashes + & -> \b; 3 backslashes + & -> \&
let (n5, s5) = subst_one(b"b", b"\\\\&", b"abc", SubMode::Sub, Encoding::Utf8, false)?;
assert!(n5 == 1 && s5 == "a\\bc");
let (n6, s6) = subst_one(b"b", b"\\\\\\&", b"abc", SubMode::Sub, Encoding::Utf8, false)?;
assert!(n6 == 1 && s6 == "a\\&c");
// 4 raw backslashes -> gawk collapses to 2 in both modes; 6 -> 4 default / 3 posix
let (n7, s7) = subst_one(b"b", b"\\\\\\\\", b"abc", SubMode::Sub, Encoding::Utf8, false)?;
assert!(n7 == 1 && s7 == "a\\\\c");
let (n8, s8) = subst_one(b"b", b"\\\\\\\\\\\\", b"abc", SubMode::Sub, Encoding::Utf8, false)?;
assert!(n8 == 1 && s8 == "a\\\\\\\\c");
let (n9, s9) = subst_one(b"b", b"\\\\\\\\\\\\", b"abc", SubMode::Sub, Encoding::Utf8, true)?;
assert!(n9 == 1 && s9 == "a\\\\\\c");
// Zero-length matches never infinite-loop and match gawk exactly
let (ge1, ges1) = subst_one(b"", b"x", b"ab", SubMode::Gsub, Encoding::Utf8, false)?;
assert!(ge1 == 3 && ges1 == "xaxbx");
let (ge2, ges2) = subst_one(b"", b"x", b"", SubMode::Gsub, Encoding::Utf8, false)?;
assert!(ge2 == 1 && ges2 == "x");
let (ga1, gas1) = subst_one(b"a*", b"X", b"", SubMode::Gsub, Encoding::Utf8, false)?;
assert!(ga1 == 1 && gas1 == "X");
let (ga2, gas2) = subst_one(b"a*", b"X", b"a", SubMode::Gsub, Encoding::Utf8, false)?;
assert!(ga2 == 1 && gas2 == "X");
let (ga3, gas3) = subst_one(b"a*", b"X", b"ab", SubMode::Gsub, Encoding::Utf8, false)?;
assert!(ga3 == 2 && gas3 == "XbX");
let (ga4, gas4) = subst_one(b"a*", b"X", b"ba", SubMode::Gsub, Encoding::Utf8, false)?;
assert!(ga4 == 2 && gas4 == "XbX");
let (ga5, gas5) = subst_one(b"a*", b"X", b"aba", SubMode::Gsub, Encoding::Utf8, false)?;
assert!(ga5 == 2 && gas5 == "XbX");
let (ga6, gas6) = subst_one(b"a*", b"X", b"bab", SubMode::Gsub, Encoding::Utf8, false)?;
assert!(ga6 == 3 && gas6 == "XbXbX");
// Multi-byte UTF-8 zero-length step preserves whole scalars
let (gu, gus) = subst_one(b"", b"|", "é".as_bytes(), SubMode::Gsub, Encoding::Utf8, false)?;
assert!(gu == 2 && gus == "|é|");
// Miss leaves out untouched
let (nm, sm) = subst_one(b"zzz", b"x", b"abc", SubMode::Gsub, Encoding::Utf8, false)?;
assert!(nm == 0 && sm == "");
Ok(())
});
}

#[test]
fn regexcache_keying_generation_check_pinning_and_lru_eviction() {
rt::testing::check(|| {
let mut cache: RegexCache = RegexCache::new();
// Keyed by (enc, posix_mode, paragraph_wrap, raw_bytes)
let h_u: RegexHandle = cache.get_or_compile(b"foo", Encoding::Utf8, false, false)?;
let h_s: RegexHandle = cache.get_or_compile(b"foo", Encoding::Single, false, false)?;
let h_p: RegexHandle = cache.get_or_compile(b"foo", Encoding::Utf8, true, false)?;
let h_w: RegexHandle = cache.get_or_compile(b"foo", Encoding::Utf8, false, true)?;
let h_u2: RegexHandle = cache.get_or_compile(b"foo", Encoding::Utf8, false, false)?;
assert!(h_u == h_u2);
assert!(h_u != h_s && h_u != h_p && h_u != h_w);
assert!(matches!(cache.find_from(h_w, b"a\nfoo", 0, 0), Some(MatchSpan { lo: 1, hi: 2 })));
// Pin h_u; fill past 256 entries so LRU unpinned entries evict while h_u stays live
cache.pin(h_u);
let evicted_cand: RegexHandle = h_s;
for i in 0u64..300 {
let mut p: Bytes = Bytes::new();
rt::push_bytes(&mut p, "dyn_".as_bytes());
rt::bytes::bytes_::push_u64(&mut p, i);
let _ = cache.get_or_compile(&p, Encoding::Utf8, false, false)?;
}
assert!(cache.is_live(h_u));
assert!(!cache.is_live(evicted_cand));
assert!(matches!(cache.find_from(evicted_cand, b"foo", 0, 0), None));
assert!((cache.entries.len() as u64) <= REGEX_CACHE_MAX_ENTRIES);
assert!(cache.total_bytes <= REGEX_CACHE_MAX_BYTES);
// Generation incremented on slot reuse
assert!(cache.entries[evicted_cand.id as u64 as usize].gen_ != evicted_cand.gen_);
cache.unpin(h_u);
// Byte-budget eviction: large literal patterns cannot exceed 8 MiB
let mut bcache: RegexCache = RegexCache::new();
let mut big1: Bytes = Bytes::with_capacity(2_500_000);
for _i in 0u64..2_500_000 {
rt::push_byte(&mut big1, b'a');
}
let mut big2: Bytes = Bytes::with_capacity(2_500_000);
for _i in 0u64..2_500_000 {
rt::push_byte(&mut big2, b'b');
}
let hb1: RegexHandle = bcache.get_or_compile(&big1, Encoding::Single, false, false)?;
let hb2: RegexHandle = bcache.get_or_compile(&big2, Encoding::Single, false, false)?;
assert!(!bcache.is_live(hb1) && bcache.is_live(hb2));
assert!(bcache.total_bytes <= REGEX_CACHE_MAX_BYTES);
// Pinned big entry causes BudgetExceeded without evicting it
bcache.pin(hb2);
assert!(matches!(bcache.get_or_compile(&big1, Encoding::Single, false, false), Err(RegexError::BudgetExceeded)));
assert!(bcache.is_live(hb2));
bcache.unpin(hb2);
Ok(())
});
}

#[test]
fn extract_regex_prefilter_and_anchor_zero_semantics() {
rt::testing::check(|| {
assert_prefilter_lit(b"hello", b"hello", true);
assert_prefilter_lit(b"(((hello)))", b"hello", true);
match extract_regex_prefilter(b"foo|bar|baz", Encoding::Utf8, false) {
Prefilter::AnyOf { needles, exact } => { assert!(exact && needles.len() == 3); },
_ => { assert!(false); },
}
assert_prefilter_lit(b"^hello", b"hello", false);
assert!(matches!(extract_regex_prefilter(b"", Encoding::Utf8, false), Prefilter::Any));
assert!(matches!(extract_regex_prefilter(b"a|", Encoding::Utf8, false), Prefilter::Any));
// 17 distinct literal arms exceeds the 16-arm AnyOf cap -> Prefilter.Any
let mut alt17: Bytes = Bytes::new();
for i in 0u64..17 {
if i > 0 {
rt::push_byte(&mut alt17, b'|');
}
rt::push_byte(&mut alt17, b'k');
rt::bytes::bytes_::push_u64(&mut alt17, i);
}
assert!(matches!(extract_regex_prefilter(&alt17, Encoding::Utf8, false), Prefilter::Any));
// anchor_zero anchors ^ at the provided offset
let mut cache: RegexCache = RegexCache::new();
let hp: RegexHandle = cache.get_or_compile(b"^foo", Encoding::Utf8, false, false)?;
assert!(matches!(cache.find_from(hp, b"xxfoo", 2, 0), None));
assert!(matches!(cache.find_from(hp, b"xxfoo", 2, 2), Some(MatchSpan { lo: 2, hi: 5 })));
let hc: RegexHandle = cache.get_or_compile(b"^[a-z]+", Encoding::Utf8, false, false)?;
assert!(matches!(cache.find_from(hc, b"99abc", 2, 0), None));
assert!(matches!(cache.find_from(hc, b"99abc", 2, 2), Some(MatchSpan { lo: 2, hi: 5 })));
Ok(())
});
}

#[test]
fn edge_cases_const_count_full_pin_refusal_paragraph_wrap_escapes_and_prefilter_bounds() {
rt::testing::check(|| {
// const_count entries stay live even with pins == 0 under eviction pressure
let mut c: RegexCache = RegexCache::new();
let hc0: RegexHandle = c.get_or_compile(b"const0", Encoding::Utf8, false, false)?;
let hc1: RegexHandle = c.get_or_compile(b"const1", Encoding::Utf8, false, false)?;
c.const_count = 2;
for i in 0u64..300 {
let mut p: Bytes = Bytes::new();
rt::push_bytes(&mut p, "ev_".as_bytes());
rt::bytes::bytes_::push_u64(&mut p, i);
let _ = c.get_or_compile(&p, Encoding::Utf8, false, false)?;
}
assert!(c.is_live(hc0) && c.is_live(hc1));
assert!((c.entries.len() as u64) <= 2 + REGEX_CACHE_MAX_ENTRIES);
// All 256 dynamic entries pinned -> 257th fails BudgetExceeded without evicting any
let mut pc: RegexCache = RegexCache::new();
let mut first_h: RegexHandle = RegexHandle { id: 0, gen_: 0 };
for i in 0..REGEX_CACHE_MAX_ENTRIES {
let mut p: Bytes = Bytes::new();
rt::push_bytes(&mut p, "pin_".as_bytes());
rt::bytes::bytes_::push_u64(&mut p, i);
let h: RegexHandle = pc.get_or_compile(&p, Encoding::Utf8, false, false)?;
pc.pin(h);
if i == 0 {
first_h = h;
pc.pin(h);
}
}
assert!(matches!(pc.get_or_compile(b"overflow", Encoding::Utf8, false, false), Err(RegexError::BudgetExceeded)));
assert!(pc.is_live(first_h));
// Double-pin requires two unpins before becoming evictable
pc.unpin(first_h);
assert!(matches!(pc.get_or_compile(b"overflow", Encoding::Utf8, false, false), Err(RegexError::BudgetExceeded)));
assert!(pc.is_live(first_h));
pc.unpin(first_h);
let h_ov: RegexHandle = pc.get_or_compile(b"overflow", Encoding::Utf8, false, false)?;
assert!(pc.is_live(h_ov) && !pc.is_live(first_h));
// paragraph_wrap: empty matches \n longest, literal matches \n or longest alternation
assert!(matches!(find_one(b"", b"\n", Encoding::Utf8, false, true)?, Some(MatchSpan { lo: 0, hi: 1 })));
assert!(matches!(find_one(b"\nfoo", b"a\nfoob", Encoding::Utf8, false, true)?, Some(MatchSpan { lo: 1, hi: 5 })));
assert!(matches!(find_one(b"[ \t]+", b"a\nb", Encoding::Utf8, false, true)?, Some(MatchSpan { lo: 1, hi: 2 })));
// Escaped $, NUL, surrogate byte isolation, quantified empty/anchor groups, (a$)^
assert!(matches!(find_one(b"foo\\$", b"foo\x24bar", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 0, hi: 4 })));
assert!(matches!(find_one(b"^foo\\$", b"foo\x24bar", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 0, hi: 4 })));
assert!(matches!(find_one(b"\\0", &[0x61, 0x00, 0x62], Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 1, hi: 2 })));
assert!(matches!(find_one(b"\\x80", &[0xc2, 0x80], Encoding::Utf8, false, false)?, None));
assert!(matches!(find_one(b"\\x80", &[0x80], Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 0, hi: 1 })));
assert!(matches!(find_one(b"\\x80", &[0xc2, 0x80], Encoding::Single, false, false)?, Some(MatchSpan { lo: 1, hi: 2 })));
// Encoding.Single must not truncate >0xff escapes (or surrogate NO_MATCH_CP) to a single byte
assert!(matches!(find_one("\\u141".as_bytes(), b"A", Encoding::Single, false, false)?, None));
assert!(matches!(find_one("\\ud800".as_bytes(), &[0xff], Encoding::Single, false, false)?, None));
assert!(matches!(find_one("\\u141|b".as_bytes(), b"Ab", Encoding::Single, false, false)?, Some(MatchSpan { lo: 1, hi: 2 })));
assert!(matches!(find_one("\\uff".as_bytes(), &[0xff], Encoding::Single, false, false)?, Some(MatchSpan { lo: 0, hi: 1 })));
assert!(matches!(find_one(b"()+", b"ab", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 0, hi: 0 })));
assert!(matches!(find_one(b"(^)+", b"ab", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 0, hi: 0 })));
assert!(matches!(find_one(b"((a+))?", b"aaa", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 0, hi: 3 })));
assert!(matches!(find_one(b"[[.a.]]", b"a", Encoding::Single, true, false)?, Some(MatchSpan { lo: 0, hi: 1 })));
assert!(is_regex_err(b"(a$)^", Encoding::Utf8, false, false));
assert!(is_regex_err(b"[[.z.]-[.a.]]", Encoding::Utf8, false, false));
assert!(is_regex_err(b"[a-[:digit:]]", Encoding::Utf8, false, false));
// 65-arm alternation falls back cleanly from Teddy (cap 64) to pkg/regex Aho-Corasick longest
let mut alt65: Bytes = Bytes::new();
for i in 0u64..64 {
if i > 0 {
rt::push_byte(&mut alt65, b'|');
}
rt::push_byte(&mut alt65, b'w');
rt::bytes::bytes_::push_u64(&mut alt65, i);
}
rt::push_bytes(&mut alt65, "|w0long".as_bytes());
assert!(matches!(find_one(&alt65, b"xxw0longyy", Encoding::Utf8, false, false)?, Some(MatchSpan { lo: 2, hi: 8 })));
// TeddyAlt gsub preserves leftmost-longest and & replacement; stale handle leaves out untouched
let (nt, st) = subst_one(b"dog|doghouse", b"[&]", b"doghouse and dog", SubMode::Gsub, Encoding::Utf8, false)?;
assert!(nt == 2 && st == "[doghouse] and [dog]");
let mut keep: Bytes = Bytes::new();
rt::push_bytes(&mut keep, "keep".as_bytes());
assert!(ere_subst_into(&mut pc, first_h, SubMode::Gsub, b"X", b"pin_0", &mut keep, MAX_STR_BYTES)? == 0 && bytes_str(&keep) == "keep");
// Prefilter boundaries: 16 arms -> AnyOf, duplicates deduped, invalid UTF-8 -> Any, [0-9]+ERROR -> ReqLit(exact: false)
let mut alt16: Bytes = Bytes::new();
for i in 0u64..16 {
if i > 0 {
rt::push_byte(&mut alt16, b'|');
}
rt::push_byte(&mut alt16, b'k');
rt::bytes::bytes_::push_u64(&mut alt16, i);
}
match extract_regex_prefilter(&alt16, Encoding::Utf8, false) {
Prefilter::AnyOf { needles, exact } => { assert!(exact && needles.len() == 16); },
_ => { assert!(false); },
}
assert_prefilter_lit(b"dup|dup", b"dup", true);
assert_prefilter_lit(b"foo\\.bar", b"foo.bar", true);
assert_prefilter_lit(b"[0-9]+ERROR[0-9]+", b"ERROR", false);
assert!(matches!(extract_regex_prefilter(b"\\xc3", Encoding::Utf8, false), Prefilter::Any));
assert!(matches!(extract_regex_prefilter(b"[z-a]", Encoding::Utf8, false), Prefilter::Any));
// Disjunctive required_literals must never collapse to a single unrequired arm
match extract_regex_prefilter(b"(ab|a)(b|bc)", Encoding::Utf8, false) {
Prefilter::ReqLit { needle, .. } => { assert!(matches!(find_bytes(b"abb", &needle), Some(_))); },
Prefilter::AnyOf { needles, exact } => {
assert!(!exact);
let mut hit: bool = false;
for i in 0..needles.len() as u64 {
if matches!(find_bytes(b"abb", &needles[i as usize]), Some(_)) {
hit = true;
break;
}
}
assert!(hit);
},
_ => {},
}
match extract_regex_prefilter(b"((foo|bar))+", Encoding::Utf8, false) {
Prefilter::ReqLit { exact, .. } => { { assert!(!exact); }; Ok(()) },
Prefilter::AnyOf { exact, .. } => { { assert!(!exact); }; Ok(()) },
_ => Ok(()),
}
});
}

#[test]
fn regex_ere_byteset_promotion_utf_8_paragraph_wrap_guards_and_literal_pair_subst() {
rt::testing::check(|| {
let mut rc: RegexCache = RegexCache::new();
let h_pos: RegexHandle = rc.get_or_compile(b"[0-9]+", Encoding::Utf8, false, false)?;
let Some(i_pos) = rc.resolve_live_idx(h_pos) else {
assert!(false);
return Ok(());
};
assert!(matches!(rc.byteset_at_idx(i_pos), Some((_, true))));
let h_alt: RegexHandle = rc.get_or_compile(b"[,;:]", Encoding::Utf8, false, true)?;
let Some(i_alt) = rc.resolve_live_idx(h_alt) else {
assert!(false);
return Ok(());
};
assert!(matches!(rc.byteset_at_idx(i_alt), Some((_, false))));
assert!(matches!(rc.find_from_idx(i_alt, b"ab\ncd", 0, 0), Some(MatchSpan { lo: 2, hi: 3 })));
// Negated class in UTF-8 must NOT use ByteSet; in Single it may.
let h_neg_u: RegexHandle = rc.get_or_compile(b"[^a-z]", Encoding::Utf8, false, false)?;
let Some(i_neg_u) = rc.resolve_live_idx(h_neg_u) else {
assert!(false);
return Ok(());
};
assert!(matches!(rc.byteset_at_idx(i_neg_u), None));
let h_neg_s: RegexHandle = rc.get_or_compile(b"[^a-z]", Encoding::Single, false, false)?;
let Some(i_neg_s) = rc.resolve_live_idx(h_neg_s) else {
assert!(false);
return Ok(());
};
assert!(matches!(rc.byteset_at_idx(i_neg_s), Some((_, false))));
// paragraph_wrap + plus must NOT use ByteSet.
let h_pwp: RegexHandle = rc.get_or_compile(b"[ ,]+", Encoding::Utf8, false, true)?;
let Some(i_pwp) = rc.resolve_live_idx(h_pwp) else {
assert!(false);
return Ok(());
};
assert!(matches!(rc.byteset_at_idx(i_pwp), None));
// Single-byte alternation promoted to ByteSet.
let h_sb: RegexHandle = rc.get_or_compile(b"a|b|c", Encoding::Utf8, false, false)?;
let Some(i_sb) = rc.resolve_live_idx(h_sb) else {
assert!(false);
return Ok(());
};
assert!(matches!(rc.byteset_at_idx(i_sb), Some((_, false))));
// Literal pair subst: miss leaves out untouched; hit handles Sub, Gsub, and '&'.
let h_lit: RegexHandle = rc.get_or_compile(b"needle", Encoding::Utf8, false, false)?;
let mut out: Bytes = Bytes::new();
rt::push_bytes(&mut out, "keep".as_bytes());
assert_eq!(ere_subst_into(&mut rc, h_lit, SubMode::Gsub, b"X&Y", b"no match here", &mut out, MAX_STR_BYTES)?, 0);
assert!(&out == b"keep");
assert_eq!(ere_subst_into(&mut rc, h_lit, SubMode::Sub, b"Z", b"a needle and needle", &mut out, MAX_STR_BYTES)?, 1);
assert!(&out == b"a Z and needle");
assert_eq!(ere_subst_into(&mut rc, h_lit, SubMode::Gsub, b"[&]", b"needle+needle", &mut out, MAX_STR_BYTES)?, 2);
assert!(&out == b"[needle]+[needle]");
Ok(())
});
}

#[test]
fn ere_subst_into_enforces_max_bytes_without_overflow_across_literal_general_and_paths() {
rt::testing::check(|| {
let mut rc: RegexCache = RegexCache::new();
let mut out: Bytes = Bytes::new();
rt::push_bytes(&mut out, "keep".as_bytes());
// Miss leaves out untouched even when src exceeds max_bytes.
let h_sp: RegexHandle = rc.get_or_compile(b" ", Encoding::Utf8, false, false)?;
assert_eq!(ere_subst_into(&mut rc, h_sp, SubMode::Gsub, b"12345", b"abcdef", &mut out, 2)?, 0);
assert!(&out == b"keep");
// Literal plain gsub exact boundary succeeds; one byte over fails RuntimeError.
assert_eq!(ere_subst_into(&mut rc, h_sp, SubMode::Gsub, b"12", b"   ", &mut out, 6)?, 3);
assert!(&out == b"121212");
assert!(matches!(ere_subst_into(&mut rc, h_sp, SubMode::Gsub, b"12", b"   ", &mut out, 5), Err(_)));
// Literal plain sub enforces cap on replacement and tail.
assert!(matches!(ere_subst_into(&mut rc, h_sp, SubMode::Sub, b"1234", b"a b", &mut out, 5), Err(_)));
// General regex gsub enforces cap.
let h_re: RegexHandle = rc.get_or_compile(b"[ab]", Encoding::Utf8, false, false)?;
assert_eq!(ere_subst_into(&mut rc, h_re, SubMode::Gsub, b"xy", b"ab", &mut out, 4)?, 2);
assert!(matches!(ere_subst_into(&mut rc, h_re, SubMode::Gsub, b"xy", b"ab", &mut out, 3), Err(_)));
// & expansion enforces cap (and exact boundary succeeds).
let h_w: RegexHandle = rc.get_or_compile(b"word", Encoding::Utf8, false, false)?;
assert_eq!(ere_subst_into(&mut rc, h_w, SubMode::Sub, b"&&", b"word", &mut out, 8)?, 1);
assert!(&out == b"wordword");
assert!(matches!(ere_subst_into(&mut rc, h_w, SubMode::Sub, b"&&&", b"word", &mut out, 8), Err(_)));
// Zero-length match expansion enforces cap including stepped byte.
let h_emp: RegexHandle = rc.get_or_compile(b"", Encoding::Utf8, false, false)?;
assert!(matches!(ere_subst_into(&mut rc, h_emp, SubMode::Gsub, b"xx", b"ab", &mut out, 7), Err(_)));
assert_eq!(ere_subst_into(&mut rc, h_emp, SubMode::Gsub, b"xx", b"ab", &mut out, 8)?, 3);
Ok(())
});
}

#[test]
fn extract_top_req_lits_intervals_after_non_literals_and_stacked_quantifiers_stay_sound() {
rt::testing::check(|| {
let cases: [(Str, Str, bool); 19] = [(Str::lit("^[0-9]{4}-[0-9]{2}-[0-9]{2}$"), Str::lit("2026-12-20"), true), (Str::lit("HTTP [0-9]{3}"), Str::lit("HTTP 200"), true), (Str::lit("foo.{2}bar"), Str::lit("fooxxbar"), true), (Str::lit("foo(ab){2}"), Str::lit("fooabab"), true), (Str::lit("[0-9]{1,3}\\.[0-9]{1,3}"), Str::lit("192.168.1.1"), true), (Str::lit("ab[0-9]{2}cd"), Str::lit("ab12cd"), true), (Str::lit("abc+?XY"), Str::lit("abXY"), true), (Str::lit("abc+*XY"), Str::lit("abXY"), true), (Str::lit("abc{1}?XY"), Str::lit("abXY"), true), (Str::lit("abc{2,3}*XY"), Str::lit("abXY"), true), (Str::lit("abc+{0}XY"), Str::lit("abXY"), true), (Str::lit("abc+?de"), Str::lit("abde"), true), (Str::lit("abc{0,0}XY"), Str::lit("abXY"), true), (Str::lit("abc{0}+XY"), Str::lit("abXY"), true), (Str::lit("abc{1}{0}XY"), Str::lit("abXY"), true), (Str::lit("ab[0-9]{2}{3}cd"), Str::lit("ab123456cd"), true), (Str::lit("foo(ab){2}?bar"), Str::lit("foobar"), true), (Str::lit("foo}bar"), Str::lit("foo}bar"), true), (Str::lit("foo{bar}baz"), Str::lit("foo{bar}baz"), true)];
for &enc in [Encoding::Single, Encoding::Utf8].iter() {
for i in 0..cases.len() as u64 {
let (pat, rec, check_field) = &cases[i as usize];
let lits: Vec<Bytes> = extract_top_req_lits(pat.as_bytes(), enc);
for j in 0..lits.len() as u64 {
let ls = &lits[j as usize];
assert!(matches!(find_bytes(ls, b"{"), None));
assert!(matches!(find_bytes(ls, b"}"), None));
assert!(matches!(find_bytes(rec.as_bytes(), ls), Some(_)));
}
let plan: PrefilterPlan = build_prefilter_plan(&extract_regex_prefilter(pat.as_bytes(), enc, false));
assert!(plan.matches_rec(rec.as_bytes()));
assert!(matches!(plan.first_hit(rec.as_bytes(), 0), Some(_)));
assert!(plan.matches_rec_rest(rec.as_bytes()));
assert!(matches!(find_one(pat.as_bytes(), rec.as_bytes(), enc, false, false)?, Some(_)));
// Whole-record `/pat/` and field `$2 ~ /pat/` optimizer prefilter extraction.
if *check_field {
let mut wsrc: Bytes = Bytes::new();
rt::push_byte(&mut wsrc, b'/');
rt::push_bytes(&mut wsrc, pat.as_bytes());
rt::push_bytes(&mut wsrc, "/ { print }".as_bytes());
let wast: ProgramAst = match parse_program_safe(wsrc, false, enc, false) { Ok(v) => v, Err(ParseError { .. }) => {
assert!(false);
return Ok(());
}, };
let mut wrc: RegexCache = RegexCache::new();
let wprog: CompiledProg = match compile_and_optimize(wast, &mut wrc, &CompileOpts { safe_mode: false, posix_mode: false, enc, cli_vars: Vec::new() }) { Ok(v) => v, Err(CompileError { .. }) => {
assert!(false);
return Ok(());
}, };
let wplan: PrefilterPlan = build_prefilter_plan(&wprog.may_skip);
assert!(wplan.matches_rec(rec.as_bytes()));
let mut fsrc: Bytes = Bytes::new();
rt::push_bytes(&mut fsrc, "$2 ~ /".as_bytes());
rt::push_bytes(&mut fsrc, pat.as_bytes());
rt::push_bytes(&mut fsrc, "/ { print }".as_bytes());
let fast: ProgramAst = match parse_program_safe(fsrc, false, enc, false) { Ok(v) => v, Err(ParseError { .. }) => {
assert!(false);
return Ok(());
}, };
let mut frc: RegexCache = RegexCache::new();
let fprog: CompiledProg = match compile_and_optimize(fast, &mut frc, &CompileOpts { safe_mode: false, posix_mode: false, enc, cli_vars: Vec::new() }) { Ok(v) => v, Err(CompileError { .. }) => {
assert!(false);
return Ok(());
}, };
let mut frec: Bytes = Bytes::new();
rt::push_bytes(&mut frec, "lead\t".as_bytes());
rt::push_bytes(&mut frec, rec.as_bytes());
let fplan: PrefilterPlan = build_prefilter_plan(&fprog.may_skip);
assert!(fplan.matches_rec(&frec));
}
}
// Invalid, reversed, oversized, and non-interval braces conservatively return empty runs.
assert_eq!(extract_top_req_lits(b"ab[0-9]{2,1}cd", enc).len() as u64, 0);
assert_eq!(extract_top_req_lits(b"ab[0-9]{999}cd", enc).len() as u64, 0);
assert_eq!(extract_top_req_lits(b"abc{2,1}XY", enc).len() as u64, 0);
assert_eq!(extract_top_req_lits(b"abc{999}XY", enc).len() as u64, 0);
assert_eq!(extract_top_req_lits(b"foo{bar}baz", enc).len() as u64, 0);
assert_eq!(extract_top_req_lits(b"ab[0-9]{bar}cd", enc).len() as u64, 0);
// Valid interval/stacked-quantifier runs keep only guaranteed literal runs.
let r_date: Vec<Bytes> = extract_top_req_lits(b"^[0-9]{4}-[0-9]{2}-[0-9]{2}$", enc);
assert_eq!(r_date.len() as u64, 0);
let r_ab: Vec<Bytes> = extract_top_req_lits(b"ab[0-9]{2}cd", enc);
assert!(r_ab.len() == 2 && &r_ab[0] == b"ab" && &r_ab[1] == b"cd");
let r_stk: Vec<Bytes> = extract_top_req_lits(b"abc+{0}XY", enc);
assert!(r_stk.len() == 2 && &r_stk[0] == b"ab" && &r_stk[1] == b"XY");
}
Ok(())
});
}

#[test]
fn ere_gsub_chunk_into_checked_cap_bounded_sparse_prealloc_streaming_growth_and_byteset_parity() {
rt::testing::check(|| {
// Prealloc cap saturates at ERE_GSUB_PREALLOC_CAP without wrapping u64.
assert_eq!(ere_gsub_prealloc_cap(0), 65_536);
assert_eq!(ere_gsub_prealloc_cap(65_536), 327_680);
assert_eq!(ere_gsub_prealloc_cap(507_904), ERE_GSUB_PREALLOC_CAP);
assert_eq!(ere_gsub_prealloc_cap(1_048_576), ERE_GSUB_PREALLOC_CAP);
assert_eq!(ere_gsub_prealloc_cap(u64::MAX), ERE_GSUB_PREALLOC_CAP);
// Exact (n - first) / m match count (no +1) and overflow / invalid guards.
assert!(matches!(ere_gsub_checked_max_out(10, 5, 2, 3, 12), Some(12)));
assert!(matches!(ere_gsub_checked_max_out(10, 5, 2, 3, 11), None));
assert!(matches!(ere_gsub_checked_max_out(65_536, 65_535, 1, 4_096, 69_631), Some(69_631)));
assert!(matches!(ere_gsub_checked_max_out(65_536, 65_535, 1, 4_096, 69_630), None));
assert!(matches!(ere_gsub_checked_max_out(1_048_576, 0, 1, 4_096, ERE_GSUB_PREALLOC_CAP), None));
assert!(matches!(ere_gsub_checked_max_out(100, 0, 1, u64::MAX, u64::MAX), None));
assert!(matches!(ere_gsub_checked_max_out(u64::MAX, 0, 1, u64::MAX, u64::MAX), None));
assert!(matches!(ere_gsub_checked_max_out(u64::MAX - 32, 0, 1, 2, u64::MAX), None));
let want_max: u64 = u64::MAX - 64;
let Some(got_max) = ere_gsub_checked_max_out(1, 0, 1, want_max, u64::MAX) else {
assert!(false);
return Ok(());
};
assert_eq!(got_max, want_max);
assert!(matches!(ere_gsub_checked_max_out(10, 0, 0, 4, 1_000), None));
assert!(matches!(ere_gsub_checked_max_out(10, 10, 1, 4, 1_000), None));
assert!(matches!(ere_gsub_checked_max_out(10, 0, 4, 4, 1_000), None));
assert!(matches!(ere_gsub_checked_max_out(10, 0, 4, 2, 1_000), None));
let mut rc: RegexCache = RegexCache::new();
let h_z: RegexHandle = rc.get_or_compile(b"Z", Encoding::Single, false, false)?;
let h_aa: RegexHandle = rc.get_or_compile(b"aa", Encoding::Single, false, false)?;
let h_ab: RegexHandle = rc.get_or_compile(b"ab", Encoding::Single, false, false)?;
let h_dot: RegexHandle = rc.get_or_compile(b"\\.", Encoding::Single, false, false)?;
let h_dig: RegexHandle = rc.get_or_compile(b"[0-9]", Encoding::Single, false, false)?;
let h_digp: RegexHandle = rc.get_or_compile(b"[0-9]+", Encoding::Single, false, false)?;
let h_vow: RegexHandle = rc.get_or_compile(b"[aeiou]", Encoding::Single, false, false)?;
let h_vowp: RegexHandle = rc.get_or_compile(b"[aeiou]+", Encoding::Single, false, false)?;
// Literal needle length uses unescaped compiled bytes, not raw pattern length.
assert!(matches!(ere_literal_len(&rc, h_z), Some(1)));
assert!(matches!(ere_literal_len(&rc, h_aa), Some(2)));
assert!(matches!(ere_literal_len(&rc, h_dot), Some(1)));
assert!(matches!(ere_literal_len(&rc, h_dig), None));
let mut repl: Bytes = Bytes::new();
repl.resize(4_096, b'X');
let repl_s = &repl[..];
// Sparse 64 KiB expanding literal: streams with bounded capacity, not ~256 MiB.
let mut src64: Bytes = Bytes::new();
src64.resize(65_536, b'a');
{
let sm = &mut src64[..65_536];
sm[100] = b'Z';
sm[65_535] = b'\n';
}
let src64_s = &src64[..];
let mut out64: Bytes = Bytes::new();
let Some(w64) = ere_gsub_chunk_into(&rc, h_z, repl_s, src64_s, &mut out64) else {
assert!(false);
return Ok(());
};
assert!((out64.capacity() as u64) <= 65_536 + 262_144);
assert_eq!(w64, 65_536 - 1 + 4_096);
let mut ref64: Bytes = Bytes::new();
assert_eq!(ere_subst_into(&mut rc, h_z, SubMode::Gsub, repl_s, src64_s, &mut ref64, MAX_STR_BYTES)?, 1);
assert!(&out64[..w64 as usize] == &ref64);
// Sparse 1 MiB expanding literal: streams with bounded capacity, not ~4 GiB.
let mut src1m: Bytes = Bytes::new();
src1m.resize(1_048_576, b'a');
{
let sm = &mut src1m[..1_048_576];
sm[100] = b'Z';
sm[1_048_575] = b'\n';
}
let src1m_s = &src1m[..];
let mut out1m: Bytes = Bytes::new();
let Some(w1m) = ere_gsub_chunk_into(&rc, h_z, repl_s, src1m_s, &mut out1m) else {
assert!(false);
return Ok(());
};
assert!((out1m.capacity() as u64) <= 1_048_576 + 262_144);
assert_eq!(w1m, 1_048_576 - 1 + 4_096);
let mut ref1m: Bytes = Bytes::new();
assert_eq!(ere_subst_into(&mut rc, h_z, SubMode::Gsub, repl_s, src1m_s, &mut ref1m, MAX_STR_BYTES)?, 1);
assert!(&out1m[..w1m as usize] == &ref1m);
// Multi-match streaming growth past initial n + 4 * grow reservation, with edge overlaps.
let mut src_mm: Bytes = Bytes::new();
src_mm.resize(65_536, b'b');
{
let sm = &mut src_mm[..65_536];
sm[0] = b'a';
sm[1] = b'a';
sm[10] = b'a';
sm[11] = b'a';
sm[12] = b'a';
sm[20] = b'a';
sm[21] = b'a';
sm[22] = b'a';
sm[23] = b'a';
for k in 0u64..20 {
let p: u64 = 1_000 + k * 2_000;
sm[p as usize] = b'a';
sm[(p + 1) as usize] = b'a';
}
sm[65_534] = b'a';
sm[65_535] = b'a';
}
let src_mm_s = &src_mm[..];
let mut out_mm: Bytes = Bytes::new();
let Some(w_mm) = ere_gsub_chunk_into(&rc, h_aa, repl_s, src_mm_s, &mut out_mm) else {
assert!(false);
return Ok(());
};
assert!((out_mm.capacity() as u64) <= w_mm * 2 + 65_536);
let mut ref_mm: Bytes = Bytes::new();
assert_eq!(ere_subst_into(&mut rc, h_aa, SubMode::Gsub, repl_s, src_mm_s, &mut ref_mm, MAX_STR_BYTES)?, 25);
assert!(&out_mm[..w_mm as usize] == &ref_mm);
// Buffer reuse across bounded, streaming, shrinking, and miss (untouched).
let mut out_r: Bytes = Bytes::new();
let Some(wr1) = ere_gsub_chunk_into(&rc, h_ab, b"XYZ", b"ab_ab", &mut out_r) else {
assert!(false);
return Ok(());
};
assert!(&out_r[..wr1 as usize] == b"XYZ_XYZ");
let Some(wr2) = ere_gsub_chunk_into(&rc, h_z, repl_s, src64_s, &mut out_r) else {
assert!(false);
return Ok(());
};
assert!(wr2 == w64 && &out_r[..wr2 as usize] == &ref64);
assert!(matches!(ere_gsub_chunk_into(&rc, h_aa, repl_s, b"bbbb", &mut out_r), None));
assert_eq!(out_r.len() as u64, wr2);
let Some(wr3) = ere_gsub_chunk_into(&rc, h_ab, b"XYZ", b"ab_ab", &mut out_r) else {
assert!(false);
return Ok(());
};
assert!(&out_r[..wr3 as usize] == b"XYZ_XYZ");
let Some(wr4) = ere_gsub_chunk_into(&rc, h_aa, b"x", b"aab", &mut out_r) else {
assert!(false);
return Ok(());
};
assert!(&out_r[..wr4 as usize] == b"xb");
// ByteSet streaming parity (contiguous range and non-contiguous bitmap, single and `+`).
let mut src_bs: Bytes = Bytes::new();
src_bs.resize(65_536, b'b');
{
let sm = &mut src_bs[..65_536];
sm[0] = b'1';
sm[1] = b'2';
sm[50] = b'a';
sm[51] = b'e';
sm[52] = b'i';
sm[1_000] = b'9';
sm[2_000] = b'u';
sm[65_534] = b'7';
sm[65_535] = b'o';
}
let src_bs_s = &src_bs[..];
let repl_bs = &repl_s[..16];
let bs_handles: [RegexHandle; 4] = [h_dig, h_digp, h_vow, h_vowp];
for i in 0u64..4 {
let bh: RegexHandle = bs_handles[i as usize];
let Some(ri) = rc.resolve_live_idx(bh) else {
assert!(false);
return Ok(());
};
assert!(matches!(rc.byteset_at_idx(ri), Some((_, _))));
let mut out_bs: Bytes = Bytes::new();
let Some(w_bs) = ere_gsub_chunk_into(&rc, bh, repl_bs, src_bs_s, &mut out_bs) else {
assert!(false);
return Ok(());
};
assert!((out_bs.capacity() as u64) <= w_bs * 2 + 65_536);
let mut ref_bs: Bytes = Bytes::new();
assert!(ere_subst_into(&mut rc, bh, SubMode::Gsub, repl_bs, src_bs_s, &mut ref_bs, MAX_STR_BYTES)? > 0);
assert!(&out_bs[..w_bs as usize] == &ref_bs);
let mut miss: Bytes = Bytes::new();
rt::push_bytes(&mut miss, "keep".as_bytes());
assert!(matches!(ere_gsub_chunk_into(&rc, bh, repl_bs, b"bbbb", &mut miss), None));
assert!(&miss == b"keep");
}
Ok(())
});
}

#[test]
fn lone_without_a_matching_is_treated_as_a_literal_character() {
rt::testing::check(|| {
for &enc in [Encoding::Utf8, Encoding::Single].iter() {
let pfx: Str = if matches!(enc, Encoding::Single) {
Str::lit("(?s-u)")
} else {
Str::lit("(?s)")
};
for &posix in [false, true].iter() {
assert_eq!(&*bytes_str(&translate_ere(b")", enc, posix, false)?), &*rt::text(&[&pfx, &"\\x29"]));
assert_eq!(&*bytes_str(&translate_ere(b"a)", enc, posix, false)?), &*rt::text(&[&pfx, &"a\\x29"]));
assert_eq!(&*bytes_str(&translate_ere(b"(a))", enc, posix, false)?), &*rt::text(&[&pfx, &"a\\x29"]));
assert_eq!(&*bytes_str(&translate_ere(b")(a)", enc, posix, false)?), &*rt::text(&[&pfx, &"\\x29a"]));
assert_eq!(&*bytes_str(&translate_ere(b")+", enc, posix, false)?), &*rt::text(&[&pfx, &"\\x29+"]));
assert_eq!(&*bytes_str(&translate_ere(b"){2,3}", enc, posix, false)?), &*rt::text(&[&pfx, &"\\x29{2,3}"]));
assert_eq!(&*bytes_str(&translate_ere(b"a)|b", enc, posix, false)?), &*rt::text(&[&pfx, &"a\\x29|b"]));
assert_eq!(&*bytes_str(&translate_ere(b")", enc, posix, true)?), &*rt::text(&[&pfx, &"(?:\\n|\\x29)"]));
assert!(matches!(find_one(b")", b"f(a) b", enc, posix, false)?, Some(MatchSpan { lo: 3, hi: 4 })));
assert!(matches!(find_one(b"a)", b"f(a) b", enc, posix, false)?, Some(MatchSpan { lo: 2, hi: 4 })));
assert!(matches!(find_one(b"(a))", b"xa)y", enc, posix, false)?, Some(MatchSpan { lo: 1, hi: 3 })));
assert!(matches!(find_one(b")(a)", b"x)ay", enc, posix, false)?, Some(MatchSpan { lo: 1, hi: 3 })));
assert!(matches!(find_one(b"())", b"x)y", enc, posix, false)?, Some(MatchSpan { lo: 1, hi: 2 })));
assert!(matches!(find_one(b")+", b"a)))b", enc, posix, false)?, Some(MatchSpan { lo: 1, hi: 4 })));
assert!(matches!(find_one(b"a)*b", b"ab", enc, posix, false)?, Some(MatchSpan { lo: 0, hi: 2 })));
assert!(matches!(find_one(b"a)?b", b"a)b", enc, posix, false)?, Some(MatchSpan { lo: 0, hi: 3 })));
assert!(matches!(find_one(b"(a|b))", b"xb)y", enc, posix, false)?, Some(MatchSpan { lo: 1, hi: 3 })));
assert!(matches!(find_one(b"){2}", b"a)b))c", enc, posix, false)?, Some(MatchSpan { lo: 3, hi: 5 })));
assert!(matches!(find_one(b"a)|b", b"xxa)yy", enc, posix, false)?, Some(MatchSpan { lo: 2, hi: 4 })));
assert!(matches!(find_one(b")", b"f(a b", enc, posix, false)?, None));
assert!(matches!(find_one(b")", b"a\nb", enc, posix, true)?, Some(MatchSpan { lo: 1, hi: 2 })));
assert!(matches!(find_one(b")", b"a)b", enc, posix, true)?, Some(MatchSpan { lo: 1, hi: 2 })));
let (n, out) = subst_one(b")", b"", b"f(a) b)", SubMode::Gsub, enc, posix)?;
assert!(n == 2 && out == "f(a b");
assert!(is_regex_err(b"(", enc, posix, false));
assert!(is_regex_err(b")(", enc, posix, false));
assert!(is_regex_err(b"(a)b(", enc, posix, false));
assert!(is_regex_err(b")$^", enc, posix, false));
}
}
Ok(())
});
}

#[test]
fn equal_length_literal_substitution_patches_in_place_and_respects_plain_replacement_boundaries() {
rt::testing::check(|| {
let alpha_lo: Str = Str::lit("abcdefghijklmnopqrstuvwx");
let alpha_hi: Str = Str::lit("ABCDEFGHIJKLMNOPQRSTUVWX");
let widths: &[u64] = &[1, 2, 3, 4, 8, 9, 16, 17, 24];
for &m in widths.iter() {
let pat: Str = Str::from(&alpha_lo[..m as usize]);
let repl: Str = Str::from(&alpha_hi[..m as usize]);
let (n0s, o0s) = subst_one(pat.as_bytes(), repl.as_bytes(), pat.as_bytes(), SubMode::Sub, Encoding::Utf8, false)?;
assert_eq!(n0s, 1);
assert_eq!(&*o0s, &*repl);
let (n0g, o0g) = subst_one(pat.as_bytes(), repl.as_bytes(), pat.as_bytes(), SubMode::Gsub, Encoding::Utf8, false)?;
assert_eq!(n0g, 1);
assert_eq!(&*o0g, &*repl);
let mut s_start: Str = pat.clone();
s_start.push_str("!");
let mut w_start: Str = repl.clone();
w_start.push_str("!");
let (n1, o1) = subst_one(pat.as_bytes(), repl.as_bytes(), s_start.as_bytes(), SubMode::Sub, Encoding::Utf8, false)?;
assert_eq!(n1, 1);
assert_eq!(&*o1, &*w_start);
let (n1g, o1g) = subst_one(pat.as_bytes(), repl.as_bytes(), s_start.as_bytes(), SubMode::Gsub, Encoding::Utf8, false)?;
assert_eq!(n1g, 1);
assert_eq!(&*o1g, &*w_start);
let mut s_mid: Str = Str::lit("_");
s_mid.push_str(&pat);
s_mid.push_str("!");
let mut w_mid: Str = Str::lit("_");
w_mid.push_str(&repl);
w_mid.push_str("!");
let (n2, o2) = subst_one(pat.as_bytes(), repl.as_bytes(), s_mid.as_bytes(), SubMode::Sub, Encoding::Utf8, false)?;
assert_eq!(n2, 1);
assert_eq!(&*o2, &*w_mid);
let (n2g, o2g) = subst_one(pat.as_bytes(), repl.as_bytes(), s_mid.as_bytes(), SubMode::Gsub, Encoding::Utf8, false)?;
assert_eq!(n2g, 1);
assert_eq!(&*o2g, &*w_mid);
let mut s_end: Str = Str::lit("_");
s_end.push_str(&pat);
let mut w_end: Str = Str::lit("_");
w_end.push_str(&repl);
let (n3, o3) = subst_one(pat.as_bytes(), repl.as_bytes(), s_end.as_bytes(), SubMode::Sub, Encoding::Utf8, false)?;
assert_eq!(n3, 1);
assert_eq!(&*o3, &*w_end);
let (n3g, o3g) = subst_one(pat.as_bytes(), repl.as_bytes(), s_end.as_bytes(), SubMode::Gsub, Encoding::Utf8, false)?;
assert_eq!(n3g, 1);
assert_eq!(&*o3g, &*w_end);
let mut s_adj: Str = pat.clone();
s_adj.push_str(&pat);
s_adj.push_str(&pat);
let mut w_adj: Str = repl.clone();
w_adj.push_str(&repl);
w_adj.push_str(&repl);
let (n4, o4) = subst_one(pat.as_bytes(), repl.as_bytes(), s_adj.as_bytes(), SubMode::Gsub, Encoding::Utf8, false)?;
assert_eq!(n4, 3);
assert_eq!(&*o4, &*w_adj);
let mut w_sub: Str = repl.clone();
w_sub.push_str(&pat);
w_sub.push_str(&pat);
let (n4s, o4s) = subst_one(pat.as_bytes(), repl.as_bytes(), s_adj.as_bytes(), SubMode::Sub, Encoding::Utf8, false)?;
assert_eq!(n4s, 1);
assert_eq!(&*o4s, &*w_sub);
}
let (n_ov, o_ov) = subst_one(b"aa", b"bb", b"aaa", SubMode::Gsub, Encoding::Utf8, false)?;
assert_eq!(n_ov, 1);
assert_eq!(&*o_ov, "bba");
let (n_ovs, o_ovs) = subst_one(b"aa", b"bb", b"aaa", SubMode::Sub, Encoding::Utf8, false)?;
assert_eq!(n_ovs, 1);
assert_eq!(&*o_ovs, "bba");
let (n_ne1, o_ne1) = subst_one(b"ab", b"\\&", b"xaby", SubMode::Gsub, Encoding::Utf8, false)?;
assert_eq!(n_ne1, 1);
assert_eq!(&*o_ne1, "x&y");
let (n_ne2, o_ne2) = subst_one(b"ab", b"&!", b"xaby", SubMode::Gsub, Encoding::Utf8, false)?;
assert_eq!(n_ne2, 1);
assert_eq!(&*o_ne2, "xab!y");
let (n_ne3, o_ne3) = subst_one(b"abcdefgh", b"ppppppp&", b"xabcdefghy", SubMode::Gsub, Encoding::Utf8, false)?;
assert_eq!(n_ne3, 1);
assert_eq!(&*o_ne3, "xpppppppabcdefghy");
for &pl in ["", "p", "ppppppp", "pppppppp", "ppppppppp", "pppppppppppppppp"].iter() {
assert!(replacement_is_plain(pl.as_bytes()));
}
assert!(!replacement_is_plain(b"&"));
assert!(!replacement_is_plain(b"&ppppppp"));
assert!(!replacement_is_plain(b"ppppppp&"));
assert!(!replacement_is_plain(b"&pppppppp"));
assert!(!replacement_is_plain(b"pppppppp&"));
assert!(!replacement_is_plain(b"ppppppppppppppp&"));
assert!(!replacement_is_plain(b"\\&"));
assert!(!replacement_is_plain(b"\\"));
assert!(!replacement_is_plain(b"pppppp\\&"));
assert!(!replacement_is_plain(b"ppppppp\\&"));
assert!(!replacement_is_plain(b"ppppppp\\"));
assert!(!replacement_is_plain(b"pppppppp\\"));
assert!(!replacement_is_plain(b"pppppp\\\\"));
let plain_lens: &[u64] = &[0, 1, 7, 8, 9, 16];
for &n in plain_lens.iter() {
let mut plain_s: Str = Str::new();
for _ in 0..n {
plain_s.push_str("p");
}
let mut w_lit: Str = Str::lit("a");
w_lit.push_str(&plain_s);
w_lit.push_str("c");
let (nl, ol) = subst_one(b"b", plain_s.as_bytes(), b"abc", SubMode::Sub, Encoding::Utf8, false)?;
assert_eq!(nl, 1);
assert_eq!(&*ol, &*w_lit);
let mut w_re: Str = Str::lit("x");
w_re.push_str(&plain_s);
w_re.push_str("y");
let (nr, og) = subst_one(b"[0-9]+", plain_s.as_bytes(), b"x12y", SubMode::Sub, Encoding::Utf8, false)?;
assert_eq!(nr, 1);
assert_eq!(&*og, &*w_re);
}
let amp_pads: &[(u64, u64)] = &[(0, 0), (0, 7), (7, 0), (0, 8), (8, 0)];
for &(ap, asuf) in amp_pads.iter() {
let mut rep: Str = Str::new();
for _ in 0..ap {
rep.push_str("p");
}
rep.push_str("&");
for _ in 0..asuf {
rep.push_str("p");
}
let mut w_lit: Str = Str::lit("a");
for _ in 0..ap {
w_lit.push_str("p");
}
w_lit.push_str("b");
for _ in 0..asuf {
w_lit.push_str("p");
}
w_lit.push_str("c");
let (nl, ol) = subst_one(b"b", rep.as_bytes(), b"abc", SubMode::Sub, Encoding::Utf8, false)?;
assert_eq!(nl, 1);
assert_eq!(&*ol, &*w_lit);
let mut w_re: Str = Str::lit("x");
for _ in 0..ap {
w_re.push_str("p");
}
w_re.push_str("12");
for _ in 0..asuf {
w_re.push_str("p");
}
w_re.push_str("y");
let (nr, og) = subst_one(b"[0-9]+", rep.as_bytes(), b"x12y", SubMode::Sub, Encoding::Utf8, false)?;
assert_eq!(nr, 1);
assert_eq!(&*og, &*w_re);
}
let bs: Str = Str::lit("\\");
let mut two_bs: Str = bs.clone();
two_bs.push_str(&bs);
let esc_pads: &[u64] = &[0, 6, 7, 8];
for &pad in esc_pads.iter() {
let mut rep_a: Str = Str::new();
for _ in 0..pad {
rep_a.push_str("p");
}
rep_a.push_str(&bs);
rep_a.push_str("&");
let mut wl: Str = Str::lit("a");
for _ in 0..pad {
wl.push_str("p");
}
wl.push_str("&");
wl.push_str("c");
let (nl, ol) = subst_one(b"b", rep_a.as_bytes(), b"abc", SubMode::Sub, Encoding::Utf8, false)?;
assert_eq!(nl, 1);
assert_eq!(&*ol, &*wl);
let mut wr: Str = Str::lit("x");
for _ in 0..pad {
wr.push_str("p");
}
wr.push_str("&");
wr.push_str("y");
let (nr, og) = subst_one(b"[0-9]+", rep_a.as_bytes(), b"x12y", SubMode::Sub, Encoding::Utf8, false)?;
assert_eq!(nr, 1);
assert_eq!(&*og, &*wr);
let mut rep_b: Str = Str::new();
for _ in 0..pad {
rep_b.push_str("p");
}
rep_b.push_str(&bs);
rep_b.push_str(&bs);
let mut wl2: Str = Str::lit("a");
for _ in 0..pad {
wl2.push_str("p");
}
wl2.push_str(&two_bs);
wl2.push_str("c");
let (nl2, ol2) = subst_one(b"b", rep_b.as_bytes(), b"abc", SubMode::Sub, Encoding::Utf8, false)?;
assert_eq!(nl2, 1);
assert_eq!(&*ol2, &*wl2);
let mut wr2: Str = Str::lit("x");
for _ in 0..pad {
wr2.push_str("p");
}
wr2.push_str(&two_bs);
wr2.push_str("y");
let (nr2, og2) = subst_one(b"[0-9]+", rep_b.as_bytes(), b"x12y", SubMode::Sub, Encoding::Utf8, false)?;
assert_eq!(nr2, 1);
assert_eq!(&*og2, &*wr2);
let mut wl2p: Str = Str::lit("a");
for _ in 0..pad {
wl2p.push_str("p");
}
wl2p.push_str(&bs);
wl2p.push_str("c");
let (nl2p, ol2p) = subst_one(b"b", rep_b.as_bytes(), b"abc", SubMode::Sub, Encoding::Utf8, true)?;
assert_eq!(nl2p, 1);
assert_eq!(&*ol2p, &*wl2p);
let mut wr2p: Str = Str::lit("x");
for _ in 0..pad {
wr2p.push_str("p");
}
wr2p.push_str(&bs);
wr2p.push_str("y");
let (nr2p, og2p) = subst_one(b"[0-9]+", rep_b.as_bytes(), b"x12y", SubMode::Sub, Encoding::Utf8, true)?;
assert_eq!(nr2p, 1);
assert_eq!(&*og2p, &*wr2p);
}
let (ns, out_s) = subst_one(b"aaaa", b"bb", b"xaaaay", SubMode::Sub, Encoding::Utf8, false)?;
assert_eq!(ns, 1);
assert_eq!(&*out_s, "xbby");
let (ng, og) = subst_one(b"aa", b"b", b"aaaa", SubMode::Gsub, Encoding::Utf8, false)?;
assert_eq!(ng, 2);
assert_eq!(&*og, "bb");
let (ne, oe) = subst_one(b"a", b"", b"banana", SubMode::Gsub, Encoding::Utf8, false)?;
assert_eq!(ne, 3);
assert_eq!(&*oe, "bnn");
let mut cache: RegexCache = RegexCache::new();
let h_b: RegexHandle = cache.get_or_compile(b"b", Encoding::Utf8, false, false)?;
let h_a: RegexHandle = cache.get_or_compile(b"a", Encoding::Utf8, false, false)?;
let h_dig: RegexHandle = cache.get_or_compile(b"[0-9]+", Encoding::Utf8, false, false)?;
let mut out: Bytes = Bytes::new();
rt::push_bytes(&mut out, "STALE".as_bytes());
let n_hit: u64 = ere_subst_into(&mut cache, h_b, SubMode::Sub, b"B", b"abc", &mut out, MAX_STR_BYTES)?;
assert_eq!(n_hit, 1);
assert!(&out == b"aBc");
out.clear();
rt::push_bytes(&mut out, "STALE".as_bytes());
let n_miss: u64 = ere_subst_into(&mut cache, h_b, SubMode::Sub, b"B", b"zzz", &mut out, MAX_STR_BYTES)?;
assert_eq!(n_miss, 0);
assert!(&out == b"STALE");
out.clear();
rt::push_bytes(&mut out, "STALE".as_bytes());
let n_rhit: u64 = ere_subst_into(&mut cache, h_dig, SubMode::Sub, b"N", b"x12y", &mut out, MAX_STR_BYTES)?;
assert_eq!(n_rhit, 1);
assert!(&out == b"xNy");
out.clear();
rt::push_bytes(&mut out, "STALE".as_bytes());
let n_rmiss: u64 = ere_subst_into(&mut cache, h_dig, SubMode::Sub, b"N", b"abc", &mut out, MAX_STR_BYTES)?;
assert_eq!(n_rmiss, 0);
assert!(&out == b"STALE");
let src9: Str = Str::lit("a12345678");
out.clear();
let n_max: u64 = ere_subst_into(&mut cache, h_a, SubMode::Gsub, b"b", src9.as_bytes(), &mut out, 9)?;
assert_eq!(n_max, 1);
assert!(&out == b"b12345678");
out.clear();
assert!(matches!(ere_subst_into(&mut cache, h_a, SubMode::Gsub, b"b", src9.as_bytes(), &mut out, 8), Err(_)));
Ok(())
});
}
