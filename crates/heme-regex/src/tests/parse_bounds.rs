//! `pkg/regex/parse_bounds_tests.blood`.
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

pub(crate) fn pb_distinct_scalars(n: u64) -> Str {
let mut out: Str = Str::new();
// U+0100..U+D7FF gives 55,040 valid non-ASCII, non-metacharacter, non-surrogate scalars.
for i in 0..n {
rt::text::push_scalar(&mut out, (0x0100 + i) as u32);
}
out
}

pub(crate) fn pb_repeat_class(unit: &str, n: u64) -> Str {
rt::text(&[&"[", &rt::text::repeat(unit, n), &"]"])
}

pub(crate) fn pb_comment_pat(total_len: u64) -> Str {
// `(?#` (3 bytes) + body + `)a` (2 bytes) = total_len bytes.
rt::text(&[&"(?#", &rt::text::repeat("a", total_len - 5), &")a"])
}

pub(crate) fn pb_parse_eq(a: &str, b: &str) -> Result<bool, Refused> {
let pa: Parsed = parse_runtime(a)?;
let pb: Parsed = parse_runtime(b)?;
if pa.sets.len() != 1 || pb.sets.len() != 1 {
return Ok(false);
}
Ok(pat_set_eq(&pa.sets[0], &pb.sets[0]))
}

pub(crate) fn pb_check_match_parity(m1: &Matcher, m2: &Matcher) {
let samples: &[Str] = &[Str::lit("a"), Str::lit("Z"), Str::lit("0"), Str::lit("_"), Str::lit("-"), Str::lit(" "), Str::lit("\n"), Str::lit("\r"), Str::lit("!"), Str::lit("."), Str::lit("&"), Str::lit("~"), Str::lit("é"), Str::lit("É"), Str::lit("ſ"), Str::lit("K"), Str::lit("丁"), Str::lit("٠"), Str::lit("—"), Str::lit("😀"), Str::lit("\u{0301}")];
for s in samples.iter() {
assert!(m1.matches(s) == m2.matches(s));
assert!(is_match(m1, s) == is_match(m2, s));
}
assert!(is_match_bytes(m1, b"\xff") == is_match_bytes(m2, b"\xff"));
assert!(is_match_bytes(m1, b"a\xff") == is_match_bytes(m2, b"a\xff"));
}

pub(crate) fn pb_check_pcre_parity(m1: &PcreMatcher, m2: &PcreMatcher) {
let samples: &[Str] = &[Str::lit("a"), Str::lit("Z"), Str::lit("0"), Str::lit("_"), Str::lit("-"), Str::lit(" "), Str::lit("\n"), Str::lit("!"), Str::lit("é"), Str::lit("丁"), Str::lit("٠"), Str::lit("—"), Str::lit("😀"), Str::lit("\u{0301}")];
for s in samples.iter() {
assert!(m1.is_match(s.as_bytes()) == m2.is_match(s.as_bytes()));
}
assert!(m1.is_match(b"\xff") == m2.is_match(b"\xff"));
}

#[test]
fn repeated_w_class_stays_bounded_in_allocations_and_matches_w() {
rt::testing::check(|| {
let one_pat: Str = Str::lit("[\\w]");
let many_pat: Str = pb_repeat_class("\\w", 2048);
// Warm any process-wide UCD state outside the measured window.
let warm: Parsed = parse_runtime(&one_pat)?;
let word_ranges: u64 = warm.sets[0].ranges.len() as u64;
assert!(word_ranges > 0 && word_ranges < 2048);
let a0: u64 = heap_allocs();
let b0: u64 = rt::perf::heap_bytes();
let p1: Parsed = parse_runtime(&one_pat)?;
let a_one: u64 = heap_allocs() - a0;
let b_one: u64 = rt::perf::heap_bytes() - b0;
let a1: u64 = heap_allocs();
let b1: u64 = rt::perf::heap_bytes();
let pn: Parsed = parse_runtime(&many_pat)?;
let a_many: u64 = heap_allocs() - a1;
let b_many: u64 = rt::perf::heap_bytes() - b1;
assert!(p1.sets.len() == 1 && pn.sets.len() == 1);
assert!(pat_set_eq(&p1.sets[0], &pn.sets[0]));
assert_eq!(pn.sets[0].ranges.len() as u64, word_ranges);
// Repeated `\w` must not amplify allocations or heap bytes with repetition count
// (before the fix, N=2048 allocated >100 MiB of transient `Chars` buffers and >2000 allocs).
assert!(b_many <= b_one + 65_536);
assert!(a_many <= a_one + 16);
// Same parity and bounded allocation on the PCRE compile path.
let _pw: PcreMatcher = compile_pcre(&one_pat)?;
let pa0: u64 = heap_allocs();
let pb0: u64 = rt::perf::heap_bytes();
let pm1: PcreMatcher = compile_pcre(&one_pat)?;
let pa_one: u64 = heap_allocs() - pa0;
let pb_one: u64 = rt::perf::heap_bytes() - pb0;
let pa1: u64 = heap_allocs();
let pb1: u64 = rt::perf::heap_bytes();
let pmn: PcreMatcher = compile_pcre(&many_pat)?;
let pa_many: u64 = heap_allocs() - pa1;
let pb_many: u64 = rt::perf::heap_bytes() - pb1;
assert!(pa_many <= pa_one + 16);
assert!(pb_many <= pb_one + 65_536);
pb_check_pcre_parity(&pm1, &pmn);
let m1: Matcher = Matcher::compile(&one_pat, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let mn: Matcher = Matcher::compile(&many_pat, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
pb_check_match_parity(&m1, &mn);
Ok(())
});
}

#[test]
fn repeated_large_non_shorthand_classes_nested_classes_negation_and_set_ops_stay_exact() {
rt::testing::check(|| {
assert!(pb_parse_eq(&pb_repeat_class("\\W", 128), "[\\W]")?);
assert!(pb_parse_eq(&pb_repeat_class("\\d", 128), "[\\d]")?);
assert!(pb_parse_eq(&pb_repeat_class("\\s", 128), "[\\s]")?);
assert!(pb_parse_eq(&pb_repeat_class("\\w\\W", 64), "[\\w\\W]")?);
assert!(pb_parse_eq(&pb_repeat_class("\\p{L}", 64), "[\\p{L}]")?);
assert!(pb_parse_eq(&pb_repeat_class("[\\w]", 64), "[\\w]")?);
assert!(pb_parse_eq(&rt::text(&[&"[^", &rt::text::repeat("\\w", 128), &"]"]), "[^\\w]")?);
assert!(pb_parse_eq(&rt::text(&[&"(?-u)", &pb_repeat_class("\\w", 128)]), "(?-u)[\\w]")?);
assert!(pb_parse_eq(&pb_repeat_class("-", 1024), "[-]")?);
assert!(pb_parse_eq(&rt::text(&[&"[", &rt::text::repeat("\\w", 64), &"&&[a-z", &rt::text::repeat("\\d", 64), &"]]"]), "[\\w&&[a-z\\d]]")?);
assert!(pb_parse_eq(&rt::text(&[&"[", &rt::text::repeat("\\w", 64), &"--[", &rt::text::repeat("\\d", 64), &"]]"]), "[\\w--\\d]")?);
assert!(pb_parse_eq(&rt::text(&[&"[", &rt::text::repeat("\\w", 64), &"~~[", &rt::text::repeat("\\d", 64), &"a!]]"]), "[\\w~~[\\da!]]")?);
// Non-shorthand repetition `[\\w]` nested 256 times must still coalesce without duplicating cur.
let nested_one: Str = Str::lit("[\\w]");
let nested_many: Str = pb_repeat_class("[\\w]", 256);
let _nw: Parsed = parse_runtime(&nested_one)?;
let nb0: u64 = rt::perf::heap_bytes();
let np: Parsed = parse_runtime(&nested_many)?;
let nb_many: u64 = rt::perf::heap_bytes() - nb0;
assert_eq!(np.sets.len() as u64, 1);
// Before the fix, 256 copies of 796 ranges also expanded `cur` + sort `Vec` (~38 MiB total).
// With incremental merging, only the per-item cached `pat_word` clones (~3.1 MiB) happen.
assert!(nb_many < 6_000_000);
// `\w\W` collapses to a single full-scalar range.
let all_w: Parsed = parse_runtime(&pb_repeat_class("\\w\\W", 64))?;
assert_eq!(all_w.sets[0].ranges.len() as u64, 1);
// Invalid range after repeated shorthand stays refused in default dialect (including under
// `(?x)` with an intervening comment), `--` set diff still triggers, and PCRE2 reads `-` literally.
let bad_range: bool = match 'try_4: {
let _ = match parse_runtime("[\\w\\w-a]") { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, };
assert!(bad_range);
let bad_range_x: bool = match 'try_5: {
let _ = match parse_runtime("(?x)[\\w\\w # gap\n -a]") { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, };
assert!(bad_range_x);
assert!(pb_parse_eq("[\\w\\w--a]", "[\\w--a]")?);
let pcre_dash: PcreMatcher = compile_pcre("[\\w\\w-a]")?;
assert!(pcre_dash.is_match(b"-") && pcre_dash.is_match(b"a") && pcre_dash.is_match("é".as_bytes()) && !pcre_dash.is_match(b"!"));
// Disjoint-scalar class exceeding `PAT_ACC_COMPACT_MIN` compacts cleanly and stays exact.
let mut odd_a: Str = Str::lit("[");
let mut odd_b: Str = Str::lit("[");
for i in 0u64..400 {
let cp: u32 = (0x0100 + i * 2) as u32;
rt::text::push_scalar(&mut odd_a, cp);
rt::text::push_scalar(&mut odd_a, cp);
rt::text::push_scalar(&mut odd_b, cp);
}
odd_a.push_str("]");
odd_b.push_str("]");
assert!(pb_parse_eq(&odd_a, &odd_b)?);
let p_odd: Parsed = parse_runtime(&odd_a)?;
assert_eq!(p_odd.sets[0].ranges.len() as u64, 400);
// Also exercise `ClassAcc` with interleaved non-adjacent scalars forcing a merge after `merged`
// is already populated, plus `pat_ranges_subset` boundary cases.
let mut mix_a: Str = Str::lit("[");
for i in 0u64..400 {
rt::text::push_scalar(&mut mix_a, (0x0100 + i * 2) as u32);
}
for i in 0u64..400 {
rt::text::push_scalar(&mut mix_a, (0x0100 + (399 - i) * 2) as u32);
}
mix_a.push_str("]");
assert!(pb_parse_eq(&mix_a, &odd_b)?);
assert!(pat_ranges_subset(&p_odd.sets[0].ranges, &p_odd.sets[0].ranges));
assert!(!pat_ranges_subset(&p_odd.sets[0].ranges, &pat_one(0x0101).ranges));
// Parity across negation, nesting, and set operations.
let pairs: &[(Str, Str)] = &[(rt::text(&[&"[^", &rt::text::repeat("\\w", 64), &"]"]), Str::lit("[^\\w]")), (rt::text(&[&"[[", &rt::text::repeat("\\w", 32), &"][", &rt::text::repeat("\\d", 32), &"]]"]), Str::lit("[\\w\\d]")), (rt::text(&[&"[", &rt::text::repeat("\\w", 32), &"--[", &rt::text::repeat("\\d", 32), &"]]"]), Str::lit("[\\w--\\d]")), (rt::text(&[&"[", &rt::text::repeat("\\w", 32), &"&&[a-z0-9_]]"]), Str::lit("[\\w&&[a-z0-9_]]")), (rt::text(&[&"[", &rt::text::repeat("\\w", 32), &"~~[a-z!]]"]), Str::lit("[\\w~~[a-z!]]"))];
let opts: CompileOptions = CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default };
for pair in pairs.iter() {
let (a, b) = pair;
pb_check_match_parity(&Matcher::compile(a, opts)?, &Matcher::compile(b, opts)?);
}
// POSIX ERE UCP bracket class reuses `pat_push_set` and stays exact.
let posix_opts: CompileOptions = CompileOptions { budget: BudgetMode::Runtime, ucp: true, dialect: Dialect::PosixEre, unicode: true, word: false, longest: false };
let pm1: Matcher = Matcher::compile("[[:alpha:]]", posix_opts)?;
let pm2: Matcher = Matcher::compile(&pb_repeat_class("[:alpha:]", 64), posix_opts)?;
pb_check_match_parity(&pm1, &pm2);
Ok(())
});
}

#[test]
fn distinct_atom_cap_is_enforced_eagerly_during_parsing_without_breaking_the_exact_cap() {
rt::testing::check(|| {
// ConstBounded: 512 distinct atoms plus a repeated atom succeeds; 513th fails eagerly.
let mut c512: Str = pb_distinct_scalars(PAT_ATOMS);
rt::text::push_scalar(&mut c512, 0x0100);
let pc: Parsed = parse_unicode(&c512)?;
assert_eq!(pc.sets.len() as u64, PAT_ATOMS);
let c513_tail: Str = pb_distinct_scalars(PAT_ATOMS + 100);
let mut cp: Parser = pat_parser(&c513_tail, true);
let mut cast = pcre_ast_new();
let c_refused: bool = match 'try_10: {
let _ = match pat_tree(&mut cp, &empty_unicode(), &mut cast) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { from, to, why }) => from == 0 && to == c513_tail.len() as u64 && why == "a pattern may name at most 512 distinct atoms", };
assert!(c_refused && cp.sets.len() as u64 == PAT_ATOMS && cp.at < c513_tail.len() as u64);
// Runtime: 16,384 distinct atoms plus a repeated atom succeeds.
let r_cap: u64 = PAT_RUNTIME_ATOMS;
assert_eq!(r_cap, 16_384);
let mut r_ok: Str = pb_distinct_scalars(r_cap);
rt::text::push_scalar(&mut r_ok, 0x0100);
let pr: Parsed = parse_runtime(&r_ok)?;
assert_eq!(pr.sets.len() as u64, r_cap);
// Runtime: 16,385+ distinct atoms fails inside `pat_tree` right at atom 16,385,
// before reading trailing atoms or a trailing unclosed `(`.
let mut r_over: Str = pb_distinct_scalars(r_cap + 4096);
r_over.push_str("(");
let mut rp: Parser = pat_parser(&r_over, true);
rp.budget = BudgetMode::Runtime;
let mut rast = pcre_ast_new();
let r_refused: bool = match 'try_11: {
let _ = match pat_tree(&mut rp, &empty_unicode(), &mut rast) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { from, to, why }) => from == 0 && to == r_over.len() as u64 && why == "a pattern may name at most 16384 distinct atoms", };
assert!(r_refused && rp.sets.len() as u64 == r_cap && rp.at < r_over.len() as u64);
// `parse_runtime` surfaces the same eager refusal instead of reaching the trailing `(`.
let pr_refused: bool = match 'try_12: {
let _ = match parse_runtime(&r_over) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { from, to, why }) => from == 0 && to == r_over.len() as u64 && why == "a pattern may name at most 16384 distinct atoms", };
assert!(pr_refused);
Ok(())
});
}

#[test]
fn compile_pcre_with_enforces_the_1_mib_runtime_pattern_length_cap() {
rt::testing::check(|| {
let limit: u64 = PAT_RUNTIME_BYTES;
assert_eq!(limit, 1_048_576);
// Exact 1 MiB comment pattern succeeds.
let at_cap: Str = pb_comment_pat(limit);
assert_eq!(at_cap.len() as u64, limit);
let ok_m: PcreMatcher = compile_pcre_with(&at_cap, PcreOptions { case_insensitive: false, multi_line: false, dot_all: false, crlf: false, need_captures: true })?;
assert!(ok_m.is_match(b"a") && !ok_m.is_match(b"b"));
// 1 byte over 1 MiB fails with the same runtime byte-limit refusal as `parse_runtime`.
let over_one: Str = pb_comment_pat(limit + 1);
let r1: bool = match 'try_13: {
let _ = match compile_pcre_with(&over_one, PcreOptions { case_insensitive: false, multi_line: false, dot_all: false, crlf: false, need_captures: true }) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { from, to, why }) => from == limit && to == over_one.len() as u64 && why == "a pattern may be at most 1048576 bytes", };
assert!(r1);
// 1.1 MiB comment pattern is refused.
let over_big: Str = rt::text(&[&"(?#", &rt::text::repeat("a", 1_100_000), &")a"]);
let r_big: bool = match 'try_14: {
let _ = match compile_pcre_with(&over_big, PcreOptions { case_insensitive: false, multi_line: false, dot_all: false, crlf: false, need_captures: true }) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { from, to, why }) => from == limit && to == over_big.len() as u64 && why == "a pattern may be at most 1048576 bytes", };
assert!(r_big);
// Plain 1 MiB + 1 literal hits the byte cap before the AST node cap.
let over_lit: Str = rt::text::repeat("a", limit + 1);
let r_lit: bool = match 'try_15: {
let _ = match compile_pcre_with(&over_lit, PcreOptions { case_insensitive: false, multi_line: false, dot_all: false, crlf: false, need_captures: true }) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { from, to, why }) => from == limit && to == over_lit.len() as u64 && why == "a pattern may be at most 1048576 bytes", };
assert!(r_lit);
// Refusal span widens cleanly to enclosing UTF-8 scalar boundary when a scalar straddles the cap.
let utf8_pat: Str = rt::text(&[&"(?#", &rt::text::repeat("a", limit - 4), &"é)a"]);
let r_utf8: bool = match 'try_16: {
let _ = match compile_pcre_with(&utf8_pat, PcreOptions { case_insensitive: false, multi_line: false, dot_all: false, crlf: false, need_captures: true }) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { from, to, why }) => from == limit - 1 && to == utf8_pat.len() as u64 && &utf8_pat[from as usize..to as usize] == "é)a" && why == "a pattern may be at most 1048576 bytes", };
assert!(r_utf8);
Ok(())
});
}

pub(crate) fn pb_assert_pcre_node_cap_refused(pat: &str) {
let refused: bool = match 'try_17: {
let _ = match compile_pcre_with(pat, PcreOptions { case_insensitive: false, multi_line: false, dot_all: false, crlf: false, need_captures: true }) { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { why, .. }) => why == "pattern exceeds the 16384 AST node budget", };
assert!(refused);
}

pub(crate) fn pb_assert_pcre_atom_cap_refused(pat: &str, cap: u64) {
let refused: bool = match 'try_18: {
let _ = match compile_pcre_with(pat, PcreOptions { case_insensitive: false, multi_line: false, dot_all: false, crlf: false, need_captures: true }) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { from, to, why }) => from == 0 && to == pat.len() as u64 && why == rt::text(&[&"a pattern may name at most ", &cap, &" distinct atoms"]), };
assert!(refused);
}

pub(crate) fn pb_assert_parse_atom_cap_refused(pat: &str, cap: u64) {
let refused: bool = match 'try_19: {
let _ = match parse_unicode(pat) { Ok(v) => v, Err(e) => break 'try_19 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { from, to, why }) => from == 0 && to == pat.len() as u64 && why == rt::text(&[&"a pattern may name at most ", &cap, &" distinct atoms"]), };
assert!(refused);
}

pub(crate) fn pb_assert_dialect_atom_cap_refused(pat: &str, dialect: Dialect, cap: u64) {
let refused: bool = match 'try_20: {
let _ = match parse_with_dialect(pat, &empty_unicode(), true, BudgetMode::ConstBounded, Flags { icase: false, unicode: true, dotall: false, multiline: false, crlf: false, extended: false, swap_greed: false }, false, false, dialect) { Ok(v) => v, Err(e) => break 'try_20 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { from, to, why }) => from == 0 && to == pat.len() as u64 && why == rt::text(&[&"a pattern may name at most ", &cap, &" distinct atoms"]), };
assert!(refused);
}

#[test]
fn compile_pcre_with_posix_dialects_and_non_symbol_escapes_enforce_distinct_atom_caps() {
rt::testing::check(|| {
let r_cap: u64 = PAT_RUNTIME_ATOMS;
// 16,383 distinct scalars plus the enclosing Series is exactly PCRE's 16,384-node budget.
let ok_p: Str = pb_distinct_scalars(PCRE_MAX_NODES - 1);
let ok_m: PcreMatcher = compile_pcre_with(&ok_p, PcreOptions { case_insensitive: false, multi_line: false, dot_all: false, crlf: false, need_captures: true })?;
assert!(ok_m.is_match(ok_p.as_bytes()));
// 16,384 distinct atoms fit the atom set, but the enclosing Series is node 16,385.
let base_p: Str = pb_distinct_scalars(r_cap);
pb_assert_pcre_node_cap_refused(&base_p);
// A repeated scalar is still a new AST node and is refused at the node cap.
let mut dup_p: Str = base_p.clone();
rt::text::push_scalar(&mut dup_p, 0x0100);
pb_assert_pcre_node_cap_refused(&dup_p);
// The 16,385th distinct atom fails inside pat_set before pat_checked_part.
let mut over_p: Str = base_p.clone();
rt::text::push_scalar(&mut over_p, (0x0100 + r_cap) as u32);
pb_assert_pcre_atom_cap_refused(&over_p, r_cap);
// PCRE sites that call pat_set directly (not via pat_symbol) hit the same cap.
let mut b_p: Str = base_p.clone();
b_p.push_str("\\b");
pb_assert_pcre_atom_cap_refused(&b_p, r_cap);
let mut nb_p: Str = base_p.clone();
nb_p.push_str("\\B");
pb_assert_pcre_atom_cap_refused(&nb_p, r_cap);
let mut oct_p: Str = base_p.clone();
oct_p.push_str("\\01");
pb_assert_pcre_atom_cap_refused(&oct_p, r_cap);
let mut r_p: Str = base_p.clone();
r_p.push_str("\\R");
pb_assert_pcre_atom_cap_refused(&r_p, r_cap);
let mut r_two: Str = pb_distinct_scalars(r_cap - 1);
r_two.push_str("\\R");
pb_assert_pcre_atom_cap_refused(&r_two, r_cap);
let mut r_three: Str = pb_distinct_scalars(r_cap - 2);
r_three.push_str("\\R");
pb_assert_pcre_atom_cap_refused(&r_three, r_cap);
let mut r_four: Str = pb_distinct_scalars(r_cap - 3);
r_four.push_str("\\R");
pb_assert_pcre_node_cap_refused(&r_four);
// Non-pat_symbol \b / \B in parse_tree.blood hit the 512-atom const-bounded cap.
let mut ub_p: Str = pb_distinct_scalars(PAT_ATOMS);
ub_p.push_str("\\b");
pb_assert_parse_atom_cap_refused(&ub_p, PAT_ATOMS);
let mut ub_upper_p: Str = pb_distinct_scalars(PAT_ATOMS);
ub_upper_p.push_str("\\B");
pb_assert_parse_atom_cap_refused(&ub_upper_p, PAT_ATOMS);
// POSIX BRE and ERE accept exactly 512 distinct literal atoms and refuse the 513th.
let bre_pat: Str = pb_distinct_scalars(PAT_ATOMS);
let bre_ok: Parsed = parse_with_dialect(&bre_pat, &empty_unicode(), true, BudgetMode::ConstBounded, Flags { icase: false, unicode: true, dotall: false, multiline: false, crlf: false, extended: false, swap_greed: false }, false, false, Dialect::PosixBre)?;
assert_eq!(bre_ok.sets.len() as u64, PAT_ATOMS);
let ere_ok: Parsed = parse_with_dialect(&bre_pat, &empty_unicode(), true, BudgetMode::ConstBounded, Flags { icase: false, unicode: true, dotall: false, multiline: false, crlf: false, extended: false, swap_greed: false }, false, false, Dialect::PosixEre)?;
assert_eq!(ere_ok.sets.len() as u64, PAT_ATOMS);
let over_atoms: Str = pb_distinct_scalars(PAT_ATOMS + 1);
pb_assert_dialect_atom_cap_refused(&over_atoms, Dialect::PosixBre, PAT_ATOMS);
pb_assert_dialect_atom_cap_refused(&over_atoms, Dialect::PosixEre, PAT_ATOMS);
Ok(())
});
}
