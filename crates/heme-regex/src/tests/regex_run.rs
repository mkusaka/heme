//! `pkg/regex/regex_run_tests.blood`.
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

#[test]
fn a_counted_byte_run_crosses_simd_blocks_but_never_a_broken_byte() {
rt::testing::check(|| {
let m = Matcher::from_parsed(&parse_runtime("a{1000}")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let block = i250_rep("a", 1000);
let mut d = Bytes::new();
rt::push_bytes(&mut d, (&block[..999]).as_bytes());
rt::push_byte(&mut d, 0xff);
rt::push_bytes(&mut d, block.as_bytes());
rt::push_bytes(&mut d, block.as_bytes());
rt::push_byte(&mut d, 0x80);
assert!(m.matches(&block));
assert!(!m.matches(&block[..999]));
assert!(!m.matches(&rt::text(&[&block, &block])));
assert!(matches!(find_bytes(&m, &d), Some(Span { lo: 1000, hi: 2000 })));
let hits = find_all_bytes_raw(&m, &d);
assert_eq!(hits.len() as u64, 2);
assert_eq!(&*span_of(Some(hits[1])), "2000-3000");
assert_eq!(pike_find_all_bytes_raw(&m, &d).len() as u64, 2);
assert!(matches!(find_at(&m, &rt::text(&[&block, &block]), 1001), None));
Ok(())
});
}

#[test]
fn a_repeated_literal_can_overlap_a_failed_unit_and_captures_the_last_whole_unit() {
rt::testing::check(|| {
let p = parse_runtime("(?P<all>(?P<unit>aba){16,20})")?;
let m = Matcher::from_parsed(&p, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let hay = rt::text(&[&"ab", &i250_rep("aba", 18), &"ab"]);
assert_eq!(&*span_of(find(&m, &hay)), "2-56");
let caps = m.captures_all(&hay);
assert_eq!(caps.len() as u64, 1);
assert!(matches!(caps[0].named("all"), Some((2, 56))));
assert!(matches!(caps[0].named("unit"), Some((53, 56))));
let vm = pike_from_parsed(&p)?;
let mut w = vm.work();
let raw = captures_all_bytes(&vm, &mut w, hay.as_bytes());
assert!(matches!(raw[0].named("unit"), Some((53, 56))));
assert!(matches!(find_first_bytes(&vm, &mut w, hay.as_bytes(), 3), Some(Span { lo: 5, hi: 56 })));
let lazy = Matcher::compile("(ab){16,100}?", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let many = i250_rep("ab", 100);
assert!(lazy.matches(&many));
assert_eq!(&*span_of(find(&lazy, &many)), "0-32");
assert!(!lazy.matches(&rt::text(&[&many, &"!ab"])));
let partial = Matcher::compile("(éx){16,}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(&*span_of(find(&partial, &rt::text(&[&i250_rep("éx", 18), &"é"]))), "0-54");
Ok(())
});
}

#[test]
fn class_runs_count_scalars_and_retain_utf_8_byte_offsets_and_case_fold_twins() {
rt::testing::check(|| {
let letters = i250_rep("a", 200);
let m = Matcher::compile("[a-z]{200,203}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let h = rt::text(&[&&letters[..199], &"!", &letters, &"abcde"]);
assert_eq!(&*span_of(find(&m, &h)), "200-403");
assert!(!m.matches(&h));
let greek = Matcher::compile("(\\p{Greek}){16,18}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let g = i250_rep("α", 17);
assert!(greek.matches(&g));
assert!(!greek.matches(&i250_rep("α", 19)));
assert_eq!(&*span_of(find_at(&greek, &g, 1)), "2-34");
assert!(matches!(greek.captures_all(&rt::text(&[&"!", &g]))[0].group(1), Some((33, 35))));
let folded = Matcher::compile("(?i)(k){20}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mixed = rt::text(&[&i250_rep("Kk", 9), &"KK"]);
assert!(folded.matches(&mixed));
assert!(matches!(folded.captures_all(&mixed)[0].group(1), Some((21, 24))));
let word = Matcher::compile("(\\w){16,}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let value = rt::text(&[&i250_rep("a", 14), &"é𝟟"]);
assert!(word.matches(&value));
assert!(matches!(word.captures_all(&value)[0].group(1), Some((16, 20))));
assert!(!is_match_bytes(&word, b"aaaaaaaaaaaaaaa\xffaaaaa"));
Ok(())
});
}

#[test]
fn a_long_sequence_of_optionals_reserves_its_mandatory_suffix_without_backtracking() {
rt::testing::check(|| {
let all = i250_rep("a", 4096);
let p = rt::text(&[&i250_rep("a?", 4096), &all]);
let m = Matcher::from_parsed(&parse_runtime(&p)?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m.matches(&all));
assert!(!m.matches(&all[1..4096]));
assert_eq!(&*span_of(find(&m, &rt::text(&[&&all[1..4096], &"!", &all]))), "4096-8192");
let chain = Matcher::from_parsed(&parse_runtime("((a?){4096})a{4096}")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let few = chain.captures_all(&rt::text(&[&"!aa", &all]));
assert!(matches!(few[0].group(1), Some((1, 3))));
assert!(matches!(few[0].group(2), Some((3, 3))));
let full = chain.captures_all(&rt::text(&[&all, &all]));
assert!(matches!(full[0].group(2), Some((4095, 4096))));
// Variable-width units can leave gaps in the accepted lengths.
assert!(!Matcher::compile("(aa)?a{64}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches(&i250_rep("a", 65)));
Ok(())
});
}

#[test]
fn an_overflowing_unanchored_table_keeps_later_starts_and_respects_mandatory_byte_filters() {
rt::testing::check(|| {
let block = i250_rep("a", 1000);
let text = rt::text(&[&block, &"x", &block]);
for &pat in ["a{1000}b", "[a-z]{1000}b", "a{999}ab", "(aa){500}b"].iter() {
let m = Matcher::from_parsed(&parse_runtime(pat)?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(!is_match(&m, &text));
let hit = rt::text(&[&text, &"b"]);
assert_eq!(&*span_of(find(&m, &hit)), "1001-2002");
assert!(m.next_candidate(hit.as_bytes(), 1001, 2002) < 2002);
assert_eq!(&*span_of(Some(pike_find_all_bytes(&m, hit.as_bytes())[0])), "1001-2002");
}
let m = Matcher::from_parsed(&parse_runtime("[a-z]{200}(A|AB)")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let h = rt::text(&[&i250_rep("a", 201), &"AB"]);
assert_eq!(&*span_of(find(&m, &h)), "1-203");
assert_eq!(&*span_of(Some(pike_find_all_bytes(&m, h.as_bytes())[0])), "1-202");
assert!(matches!(m.captures_all(&h)[0].group(1), Some((201, 202))));
Ok(())
});
}

#[test]
fn a_nullable_plus_cannot_erase_the_last_consuming_capture_at_the_same_byte() {
rt::testing::check(|| {
for &pat in ["(a*)+", "(a*){1,}", "((a)*)+", "(a*)+b", "(?-u:([^b]*)+)b"].iter() {
let m = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m.captures_all("aab")[0].group(1), Some((0, 2))));
}
let raw = Matcher::compile("([^b]*)+b", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(pike_captures_all_bytes(&raw, b"a\xffb")[0].group(1), Some((0, 2))));
let twice = Matcher::compile("(a*){2,}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(twice.captures_all("aa")[0].group(1), Some((2, 2))));
let opt = Matcher::compile("(a?)+b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(opt.captures_all("ab")[0].group(1), Some((0, 1))));
assert!(matches!(opt.captures_all("b")[0].group(1), Some((0, 0))));
Ok(())
});
}

#[test]
fn a_large_alphabet_falls_back_without_changing_scalar_boundaries_or_capture_priority() {
rt::testing::check(|| {
let abc = "0123456789_ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
let p = parse_runtime(&rt::text(&[&"(", &abc, &")|(é)"]))?;
let m = Matcher::from_parsed(&p, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let hay = rt::text(&[&"é", &abc]);
assert!(m.matches(abc));
assert!(matches!(m.captures_all(&hay)[1].group(1), Some((2, 65))));
let vm = pike_from_parsed(&p)?;
let mut w = vm.work();
assert!(matches!(find_first_bytes(&vm, &mut w, hay.as_bytes(), 1), Some(Span { lo: 2, hi: 65 })));
let opt = Matcher::from_parsed(&parse_runtime(&rt::text(&[&"(", &abc, &")?"]))?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert_eq!(find_all(&opt, "é").len() as u64, 2);
assert_eq!(find_all_bytes_raw(&opt, "é".as_bytes()).len() as u64, 3);
assert_eq!(&*span_of(find_at(&opt, "é", 1)), "2-2");
Ok(())
});
}

#[test]
fn r_keeps_crlf_together_for_scoped_line_anchors_dot_and_raw_byte_searches() {
rt::testing::check(|| {
assert_eq!(&*found_all("(?mR)^a$", "a\r\na\rb\na"), "0-1,3-4,7-8");
assert!(!is_match(&Matcher::compile("(?mR)^\\n", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "\r\n"));
assert!(!is_match(&Matcher::compile("(?mR)\\r$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "\r\n"));
assert!(!Matcher::compile("(?R).", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("\r"));
assert!(Matcher::compile("(?Rs).", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("\r"));
assert!(Matcher::compile("(?R:.).", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("a\r"));
let raw = Matcher::compile("(?mR)^[^x\\r\\n]$", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert_eq!(&*span_of(find_bytes(&raw, b"x\r\n\xff\r\n")), "3-4");
Ok(())
});
}

#[test]
fn capture_names_use_unicode_syntax_and_braced_replacement_references() {
rt::testing::check(|| {
let m = Matcher::compile("(?P<値.年[2]>a+)(?<x①>b)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let cs = m.captures_all("aaab");
assert!(matches!(cs[0].named("値.年[2]"), Some((0, 3))));
let fmt = "${x①}:${値.年[2]}";
assert!(template_needs_captures(fmt));
validate_template(fmt, m.capture_names(), 2)?;
assert_eq!(&*bytes_to_str(&expand_template(fmt, b"aaab", &cs[0]))?, "b:aaa");
for &bad in ["(?P<.x>a)", "(?<1x>a)", "(?<x😀>a)", "(?<値>a)(?<値>b)"].iter() {
assert!(parse_runtime(bad).is_err());
}
Ok(())
});
}

#[test]
fn bound_whitespace_duplicate_flags_class_endpoints_and_stacked_quantifier_limits() {
rt::testing::check(|| {
assert!(Matcher::compile("a{ 2 , 3 }", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("aaa"));
assert!(Matcher::compile("a{\u{a0}2 }", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("aa"));
assert!(Matcher::compile("(?x)a{1 2}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches(&i250_rep("a", 12)));
assert!(Matcher::compile("(?x)a{2, }", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("aaa"));
assert!(Matcher::compile("[\\w-]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("-"));
assert!(Matcher::compile("[\\w--\\d]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.matches("a"));
for &bad in ["a{2, }", "(?ii)a", "(?i-i)a", "(?uu:a)", "[\\w-z]", "[\\pL-z]"].iter() {
assert!(parse_runtime(bad).is_err());
}
let deep = i250_rep("*", 126);
assert!(parse_runtime(&rt::text(&[&"(a", &deep, &")", &deep])).is_err());
assert!(parse_runtime(&rt::text(&[&"a", &i250_rep("*", 5000)])).is_err());
Ok(())
});
}

#[test]
fn a_raw_byte_class_counts_high_bytes_separately_even_inside_utf_8() {
rt::testing::check(|| {
let m = Matcher::compile("([\\x80-\\xff]){16,17}", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let eight = i250_rep("é", 8);
assert!(m.matches(&eight));
let two = rt::text(&[&eight, &eight]);
let hits = find_all_bytes(&m, two.as_bytes());
assert!(hits.len() == 1 && span_of(Some(hits[0])) == "0-17");
assert!(matches!(m.captures_all(&two)[0].group(1), Some((16, 17))));
let dot = Matcher::compile("(?s)(.){16}", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let raw = *b"\x80\x81\x82\x83\x84\x85\x86\x87\x88\x89\n\x8b\x8c\x8d\x8e\xff";
assert!(matches!(pike_captures_all_bytes(&dot, &raw)[0].group(1), Some((15, 16))));
let nested = Matcher::from_parsed(&parse_runtime("((a{64}){16}){4}")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let cs = nested.captures_all(&i250_rep("a", 4096));
assert!(matches!(cs[0].group(1), Some((3072, 4096))));
assert!(matches!(cs[0].group(2), Some((4032, 4096))));
Ok(())
});
}

#[test]
fn runtime_extended_mode_skips_unicode_space_and_comments_between_class_property_and_hex_tokens() {
rt::testing::check(|| {
assert!(Matcher::from_parsed(&parse_runtime("(?x)[ a - c && [^ b ] ]+")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?.matches("ac"));
assert!(!Matcher::from_parsed(&parse_runtime("(?x)[ a b ]+")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?.matches(" a "));
assert!(Matcher::from_parsed(&parse_runtime("(?x)[ a # b\n c ]+\\ \\#")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?.matches("ac #"));
assert!(Matcher::from_parsed(&parse_runtime("(?x)[ \\w - ]")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?.matches("-"));
assert!(Matcher::from_parsed(&parse_runtime("(?x)\\p {Gr# comment\neek}\\x 6 1\\U { 1 F600 }")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?.matches("Ωa😀"));
assert!(Matcher::from_parsed(&parse_runtime("(?x:a\u{a0}b) c")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?.matches("ab c"));
assert!(matches!(analyze_runtime("(?x)[a\nb]")?.literal_newline_at, None));
for &bad in ["(?x)[ \\d - a ]", "(?x)\\x { }", "(?x)[ ]", "\\U{D800}"].iter() {
assert!(parse_runtime(bad).is_err());
}
Ok(())
});
}

pub(crate) fn required_at(h: &[u8], at: u64, a: ReqByte) -> bool {
if at < a.min_before || h.len() as u64 - at <= a.min_after {
return false;
}
if a.min_before > 0 && !a.prev.allows(h[(at - 1) as usize]) {
return false;
}
if a.min_after > 0 && !a.next.allows(h[(at + 1) as usize]) {
return false;
}
(if a.fold {
h[at as usize] | 32
} else {
h[at as usize]
}) == a.b
}

/// Search by the public contract, independently of any SIMD candidate finder.
pub(crate) fn admits_match(pf: Prefilter, h: &[u8]) -> bool {
match pf {
Prefilter::None => return true,
Prefilter::Byte { anchor, has_after, after_b, after_fold, after_gap } => {
for at in 0..h.len() as u64 {
if !required_at(h, at, anchor) {
continue;
}
if !has_after {
return true;
}
for i in at + after_gap..h.len() as u64 {
if (if after_fold {
h[i as usize] | 32
} else {
h[i as usize]
}) == after_b {
return true;
}
}
}
},
Prefilter::Pair { first, b2, fold2, gap, min_after2, prev2, next2 } => {
let second = ReqByte { b: b2, fold: fold2, min_before: first.min_before + gap, min_after: min_after2, prev: prev2, next: next2 };
for at in 0..h.len() as u64 {
if at + gap < h.len() as u64 && required_at(h, at, first) && required_at(h, at + gap, second) {
return true;
}
}
},
}
false
}

#[test]
fn required_bytes_gaps_and_neighbor_masks_admit_every_known_complete_match() {
rt::testing::check(|| {
let run = i250_rep("a", 1000);
let pad = i250_rep("-", 255);
let cases: Vec<(Str, Str)> = vec![(Str::lit("a{1000}b"), rt::text(&[&run, &"b"])), (Str::lit("[a-z]{1000}X"), rt::text(&[&run, &"X"])), (Str::lit("(ab){100}Z"), rt::text(&[&i250_rep("ab", 100), &"Z"])), (Str::lit("(?i)(?:ab){100}z"), rt::text(&[&i250_rep("aB", 100), &"Z"])), (Str::lit("(aa){16,90}z"), rt::text(&[&&run[..64], &"z"])), (Str::lit("q(?:[ab]c){90}!"), rt::text(&[&"q", &i250_rep("bc", 90), &"!"])), (Str::lit("q(?:[ab]c){16,}!"), rt::text(&[&"q", &i250_rep("ac", 35), &"!"])), (Str::lit("(?s:.{65})Z"), rt::text(&[&i250_rep("\n", 65), &"Z"])), (Str::lit("[a-z]+e[a-z]+"), rt::text(&[&run, &"eb"])), (Str::lit("[a-z]+o[a-z]+"), rt::text(&[&run, &"ob"])), (Str::lit("\\w+@\\w+"), Str::lit("文@字")), (Str::lit("\\w{100}X"), rt::text(&[&i250_rep("é", 100), &"X"])), (Str::lit("[a-z]+Z"), Str::lit("xyzZ")), (Str::lit("q.*@"), Str::lit("qαα@")), (Str::lit("q.{1,7}Z"), Str::lit("qαZ")), (Str::lit("(?i)k[^0-9]+X"), Str::lit("Kaax")), (Str::lit("(?i:foo)\\d+!"), Str::lit("FoO99!")), (Str::lit("(one|two|three)[a-z]{1000}"), rt::text(&[&"two", &run])), (Str::lit("[a-z]{180}(A|AB)"), rt::text(&[&&run[..180], &"AB"])), (Str::lit("(?:ab|cd){64}X!"), rt::text(&[&i250_rep("cd", 64), &"X!"]))];
for (pat, word) in cases.iter() {
let m = Matcher::from_parsed(&parse_runtime(pat)?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m.matches(word));
assert!(admits_match(m.prefilter, word.as_bytes()));
let h = rt::text(&[&pad, &word, &pad]);
assert!(m.next_candidate(h.as_bytes(), pad.len() as u64, pad.len() as u64 + word.len() as u64) < pad.len() as u64 + word.len() as u64);
assert_eq!(&*span_of(find(&m, &h)), &*rt::text(&[&"255-", &(255 + word.len() as u64)]));
}
Ok(())
});
}

#[test]
fn a_live_loop_at_the_entry_outranks_new_starts_and_keeps_the_winning_group_zero() {
rt::testing::check(|| {
let vm = pike_from_parsed(&parse_runtime("[ab]*(a)([ab]{13})")?)?;
let mut work = vm.work();
let prefix = i250_rep("b", 8192);
let tail = i250_rep("a", 14);
let h = rt::text(&[&"!", &prefix, &tail, &"!", &tail]);
let cs = captures_all_bytes(&vm, &mut work, h.as_bytes());
assert_eq!(cs.len() as u64, 2);
assert!(matches!(cs[0].group(0), Some((1, 8207))));
assert!(matches!(cs[0].group(1), Some((8193, 8194))));
assert!(matches!(cs[1].group(0), Some((8208, 8222))));
assert!(matches!(cs[1].group(2), Some((8209, 8222))));
assert_eq!(&*span_of(find_first_bytes(&vm, &mut work, h.as_bytes(), 8000)), "8000-8207");
let raw = pike_from_parsed(&parse_runtime_bytes("[^!]*(a)(b+|$)")?)?;
let mut w = raw.work();
let hits = captures_all_bytes(&raw, &mut w, b"!b\xffaabbb!a");
assert_eq!(hits.len() as u64, 2);
assert!(matches!(hits[0].group(0), Some((1, 8))));
assert!(matches!(hits[0].group(1), Some((4, 5))));
assert!(matches!(hits[1].group(0), Some((9, 10))));
assert!(matches!(hits[1].group(2), Some((10, 10))));
Ok(())
});
}
