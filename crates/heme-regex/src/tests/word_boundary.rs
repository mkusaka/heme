//! `pkg/regex/word_boundary_tests.blood`.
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

/// Formats all matches of `pattern` compiled with `options` across `data`.
pub(crate) fn word_bound_all_spans(pattern: &str, options: CompileOptions, data: &[u8]) -> Result<Str, Refused> {
let matcher = Matcher::compile(pattern, options)?;
Ok(pk_spans_fmt(&find_all_bytes(&matcher, data)))
}

/// Counts empty matches via repeated `find_bytes_at` with zero heap allocations.
pub(crate) fn word_bound_count_find_at(m: &Matcher, data: &[u8]) -> u64 {
let _budget = AllocBudget::new(0);
let mut at: u64 = 0;
let mut count: u64 = 0;
while at <= data.len() as u64 {
let Some(sp) = m.find_bytes_at(data, at) else {
break;
};
count += 1;
at = sp.hi + 1;
}
count
}

#[test]
fn byte_mode_b_and_half_word_boundaries_match_inside_multi_byte_utf_8_scalars() {
rt::testing::check(|| {
let utf4: [u8; 6] = [b'b', 0xf0, 0x9d, 0x92, 0xb3, b'b'];
let utf2: [u8; 4] = [b'b', 0xc3, 0xa9, b'b'];
let byte_opts = CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default };
let uni_opts = CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default };
let m_u4 = Matcher::compile("\\B", byte_opts)?;
assert!(is_match_bytes(&m_u4, &utf4));
assert_eq!(&*pk_spans_fmt(&find_all_bytes(&m_u4, &utf4)), "2-2,3-3,4-4");
let m_const = Matcher::compile("(?-u)\\B", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(&*pk_spans_fmt(&find_all_bytes(&m_const, &utf2)), "2-2");
assert_eq!(&*word_bound_all_spans("\\B", byte_opts, &utf2)?, "2-2");
assert_eq!(&*word_bound_all_spans("(?-u)\\B", uni_opts, &utf2)?, "2-2");
assert_eq!(&*word_bound_all_spans("(?s-u)\\B", uni_opts, &utf2)?, "2-2");
assert_eq!(&*word_bound_all_spans("\\b{start-half}", byte_opts, &utf2)?, "0-0,2-2,3-3");
assert_eq!(&*word_bound_all_spans("\\b{end-half}", byte_opts, &utf2)?, "1-1,2-2,4-4");
let pike_pat = pike_from_parsed(&parse_runtime_bytes("\\B")?)?;
let mut work = pike_pat.work();
assert!(matches!(find_first_bytes(&pike_pat, &mut work, &utf2, 0), Some(Span { lo: 2, hi: 2 })));
// Parsed.raw_bytes stays reserved for raw high-byte sets; nullable strict Unicode (?!X) holds.
assert!(!parse_runtime_bytes("\\B")?.raw_bytes);
let a_ff_ff_a: [u8; 4] = [b'a', 0xff, 0xff, b'a'];
let m_not = Matcher::compile("\\B(?u:(?!b))", byte_opts)?;
assert!(!is_match_bytes(&m_not, &a_ff_ff_a));
assert!(!is_match_bytes(&m_not, &utf2));
assert!(matches!(find_bytes(&m_not, b"aaa"), Some(Span { lo: 1, hi: 1 })));
// Scoped and re-toggled ASCII `\B` match interior continuation bytes even when Unicode ends on.
for (pat, options) in [(Str::lit("(?-u:\\B)"), uni_opts), (Str::lit("\\B|(?u)x"), byte_opts), (Str::lit("(?:(?-u)\\B)|(?:zzz)"), uni_opts)].iter() {
let m = Matcher::compile(pat, *options)?;
assert!(is_match_bytes(&m, &utf2));
assert!(matches!(find_bytes(&m, &utf2), Some(Span { lo: 2, hi: 2 })));
assert_eq!(&*pk_spans_fmt(&find_all_bytes(&m, &utf2)), "2-2");
assert_eq!(&*pk_spans_fmt(&find_all_bytes_raw(&m, &utf2)), "2-2");
assert!(matches_empty_at(&m, &utf2, 2));
}
assert_eq!(&*word_bound_all_spans("(?-u:\\B)", uni_opts, &utf4)?, "2-2,3-3,4-4");
assert_eq!(&*word_bound_all_spans("(?-u:\\b{end-half})", uni_opts, &utf2)?, "1-1,2-2,4-4");
let p_scoped = pike_from_parsed(&parse_runtime("((?-u:\\B))")?)?;
let mut w_scoped = p_scoped.work();
let cap = captures_bytes(&p_scoped, &mut w_scoped, &utf2, 0);
assert!(matches!(&cap, Some(c) if matches!(c.get(1), Some(Span { lo: 2, hi: 2 }))));
let m_sc = Matcher::compile("(?-u:\\B)", uni_opts)?;
let mut sc = m_sc.scratch();
assert!(m_sc.is_match_bytes_at_scratch(&utf2, 0, &mut sc));
// An earlier in-flight match across a multi-byte scalar beats an interior empty match on
// direct, compact, fwd64, and slow DFA paths; 3-byte scalars and trailing EOF keep `i + 1`.
for &longest in [false, true].iter() {
let opts = CompileOptions { budget: BudgetMode::Runtime, longest, unicode: true, ucp: false, word: false, dialect: Dialect::Default };
let m_win = Matcher::compile("(?-u:\\B)|b\\x{e9}b", opts)?;
assert!(matches!(find_bytes(&m_win, &utf2), Some(Span { lo: 0, hi: 4 })));
assert!(matches!(bytes_search_fwd64(&m_win, &utf2, 0), Some(Span { lo: 0, hi: 4 })));
assert!(matches!(bytes_search_slow(&m_win, &utf2, 0), Some(Span { lo: 0, hi: 4 })));
let m_lose = Matcher::compile("(?-u:\\B)|b\\x{e9}x", opts)?;
assert!(matches!(find_bytes(&m_lose, &utf2), Some(Span { lo: 2, hi: 2 })));
assert!(matches!(bytes_search_fwd64(&m_lose, &utf2, 0), Some(Span { lo: 2, hi: 2 })));
assert!(matches!(bytes_search_slow(&m_lose, &utf2, 0), Some(Span { lo: 2, hi: 2 })));
}
let m_compact = Matcher::compile("(?-u:\\B)|b\\x{e9}b|z{70}", uni_opts)?;
assert!(!m_compact.un.trans.is_empty());
assert_eq!(m_compact.un.direct.len() as u64, 0);
assert!(matches!(find_bytes(&m_compact, &utf2), Some(Span { lo: 0, hi: 4 })));
let utf3: [u8; 5] = [b'b', 0xe2, 0x82, 0xac, b'b'];
assert_eq!(&*pk_spans_fmt(&find_all_bytes(&m_compact, &utf3)), "2-2,3-3");
assert!(is_match_bytes(&m_compact, &utf3));
let be: [u8; 3] = [b'b', 0xc3, 0xa9];
assert_eq!(&*pk_spans_fmt(&find_all_bytes(&m_sc, &be)), "2-2,3-3");
assert_eq!(&*pk_spans_fmt(&find_all_bytes(&m_compact, &be)), "2-2,3-3");
let utf2_str = bytes_to_str(&utf2)?;
assert!(matches!(m_sc.captures(&utf2_str), Some(c) if matches!(c.get(0), Some(Span { lo: 2, hi: 2 }))));
// Resuming inside a valid non-word scalar preserves Unicode predecessor context.
let copy_sym: [u8; 2] = [0xc2, 0xa9];
let m_mix = Matcher::compile("(?-u:\\B)(?u:\\b{start-half})", byte_opts)?;
assert_eq!(&*pk_spans_fmt(&find_all_bytes_raw(&m_mix, &copy_sym)), "0-0,2-2");
assert!(matches!(m_mix.find_bytes_at(&copy_sym, 1), Some(Span { lo: 2, hi: 2 })));
let m_wrap = Matcher::compile("(?-u:\\B)", CompileOptions { budget: BudgetMode::Runtime, word: true, unicode: true, ucp: false, longest: false, dialect: Dialect::Default })?;
assert_eq!(&*pk_spans_fmt(&find_all_bytes(&m_wrap, &copy_sym)), "0-0,2-2");
// Impossible interior paths and `{0}` do not leak byte stepping into other arms.
let e_acute: [u8; 2] = [0xc3, 0xa9];
for &pat in ["(?-u:\\B)a|b?", "(?-u:\\B){0}", "(?-u:\\B)$|b?", "(?-u:\\B)(?u:\\b)|b?", "(?-u:\\B)(?u:(?!b))|b?"].iter() {
let m_leak = Matcher::compile(pat, uni_opts)?;
assert_eq!(&*pk_spans_fmt(&find_all_bytes(&m_leak, &e_acute)), "0-0,2-2");
assert!(matches!(m_leak.find_bytes_at(&e_acute, 1), Some(Span { lo: 2, hi: 2 })));
}
assert_eq!(&*word_bound_all_spans("(?-u:\\B)$?", uni_opts, &utf2)?, "2-2");
// Large-alphabet raw PikeVM still seeds scoped ASCII `\B` at continuation bytes.
let a64 = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_!";
let m_big = Matcher::compile(&rt::text(&[&a64, &"|(?-u:\\B)"]), uni_opts)?;
assert!(m_big.prog.raw_bytes);
assert!(matches!(find_bytes(&m_big, &utf2), Some(Span { lo: 2, hi: 2 })));
// Unicode sets are not expanded into raw-byte ops, and non-nullable patterns keep flat DFAs.
let m_w4 = Matcher::compile("(?-u)\\B(?u:\\w{4})", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_w4.has_flat_dfa());
let m_w4_null = Matcher::compile("(?-u)\\B|(?u:\\w{4})", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_w4_null.has_flat_dfa());
assert!(matches!(find_bytes(&m_w4_null, &utf2), Some(Span { lo: 2, hi: 2 })));
let m_w500 = Matcher::compile("(?-u)\\B(?u:\\w{500})", uni_opts)?;
assert!(!m_w500.prog.raw_bytes);
let m_w500_null = Matcher::compile("(?-u)\\B|(?u:\\w{500})", uni_opts)?;
assert!(matches!(find_bytes(&m_w500_null, &utf2), Some(Span { lo: 2, hi: 2 })));
let m_alt = Matcher::compile("(?-u)\\B(a|ab)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_alt.has_flat_dfa());
assert!(matches!(find(&m_alt, "xab"), Some(Span { lo: 1, hi: 3 })));
let m_alt_null = Matcher::compile("a|ab|(?-u:\\B)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let abe: [u8; 4] = [b'a', b'b', 0xc3, 0xa9];
assert!(matches!(find(&m_alt_null, "ab"), Some(Span { lo: 0, hi: 2 })));
assert!(matches!(find_bytes(&m_alt_null, &abe), Some(Span { lo: 0, hi: 2 })));
let mut sc_alt = m_alt_null.scratch();
assert!(matches!(m_alt_null.find_bytes_at_scratch(&abe, 0, &mut sc_alt), Some(Span { lo: 0, hi: 2 })));
assert_eq!(&*pk_spans_fmt(&find_all_bytes(&m_alt_null, &abe)), "0-2,3-3,4-4");
let abe_str = bytes_to_str(&abe)?;
assert!(matches!(m_alt_null.captures(&abe_str), Some(c) if matches!(c.get(0), Some(Span { lo: 0, hi: 1 }))));
// Flat-DFA `find_all_bytes_into` stays zero-alloc and reuses `dead_ck` on non-ASCII tails.
let mut bangs = Bytes::with_capacity(65538);
for _ in 0u64..65536 {
rt::push_byte(&mut bangs, b'!');
}
rt::push_byte(&mut bangs, 0xc3);
rt::push_byte(&mut bangs, 0xa9);
let mut dead_out = Vec::new();
buf_reserve(&mut dead_out, 65539);
for (pat, longest) in [(Str::lit("(?-u:\\B)|!+Z"), false), (Str::lit("(?-u:\\B)|!+Z"), true), (Str::lit("!+Z|(?-u:\\B)"), false)].iter() {
let m_dead = Matcher::compile(pat, CompileOptions { longest: *longest, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, dialect: Dialect::Default })?;
assert_eq!(os_warm_find_all_into(&m_dead, &bangs, &mut dead_out), 65539);
}
for (pat, unit) in [(Str::lit("b[!ab]*Z|(?-u:\\B)"), Str::lit("!ab")), (Str::lit("b.*Z|(?-u:\\B)"), Str::lit("ab "))].iter() {
let mut rep = Bytes::with_capacity(60002);
for _ in 0u64..20000 {
rt::push_bytes(&mut rep, unit.as_bytes());
}
rt::push_byte(&mut rep, 0xc3);
rt::push_byte(&mut rep, 0xa9);
let m_rep = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(os_warm_find_all_into(&m_rep, &rep, &mut dead_out), 20003);
}
let mut as_buf = Bytes::with_capacity(65538);
for _ in 0u64..65536 {
rt::push_byte(&mut as_buf, b'a');
}
assert_eq!(word_bound_count_find_at(&m_sc, &as_buf), 65535);
rt::push_byte(&mut as_buf, 0xc3);
rt::push_byte(&mut as_buf, 0xa9);
assert_eq!(word_bound_count_find_at(&m_sc, &as_buf), 65537);
// Unicode-mode `\B`, plain byte-mode `\b`, and pinned tables stay on scalar boundaries.
assert_eq!(&*word_bound_all_spans("\\B", uni_opts, &utf2)?, "1-1,3-3");
assert_eq!(&*word_bound_all_spans("(?u)\\B", byte_opts, &utf2)?, "1-1,3-3");
assert_eq!(&*word_bound_all_spans("(?u:\\B)", byte_opts, &utf2)?, "1-1,3-3");
assert_eq!(&*word_bound_all_spans("\\b", byte_opts, &utf2)?, "0-0,1-1,3-3,4-4");
let m_plain_b = Matcher::compile("\\b", byte_opts)?;
assert!(!m_plain_b.prog.raw_bytes);
let m_pinned = Matcher::from_parsed(&parse("\\B(?-u)", &ascii())?, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!m_pinned.prog.raw_bytes);
assert!(!is_match_bytes(&m_pinned, &utf2));
let m_scoped_u = Matcher::compile("(?u:\\B)", byte_opts)?;
assert!(!m_scoped_u.prog.raw_bytes);
Ok(())
});
}

#[test]
fn needs_pcre_keeps_named_word_boundaries_on_the_default_engine() {
rt::testing::check(|| {
for &pat in ["\\b{start}foo", "foo\\b{end}.", "\\b{start-half}foo", "foo\\b{end-half}", "(?-u)\\b{start}foo", "(?x)\\b{start} foo", "\\b{start}", "\\b{end}", "\\b{start-half}", "\\b{end-half}", "\\b{start}+", "\\b{2}foo"].iter() {
assert!(!needs_pcre(pat));
}
for &pat in ["\\b{foo}", "\\b{START}", "\\b{start", "\\b{start-halfx}", "\\\\b{start}", "(?x)\\b {start}foo", "\\b{start}(?=x)", "(a)\\b{end}\\1", "\\b{start-half}(?>a+)", "[\\b{start}]", "[a[]\\b{start}", "\\b{start}[a[]"].iter() {
assert!(needs_pcre(pat));
}
let (flat_hit, _) = needs_pcre_scan_mode("[a[]\\b{start}", false, true);
assert!(flat_hit);
// Explicit PCRE mode still preserves PCRE2 semantics for `\b` escapes.
for &pat in ["\\b{start}foo", "foo\\b{end}", "\\b{start-half}", "\\b{end-half}"].iter() {
assert!(pcre_only_semantics(pat));
}
Ok(())
});
}

#[test]
fn ascii_word_wrapper_byte_steps_nullable_patterns_inside_multi_byte_scalars() {
rt::testing::check(|| {
let utf2: [u8; 4] = [b'b', 0xc3, 0xa9, b'b'];
let be: [u8; 3] = [b'b', 0xc3, 0xa9];
let utf4: [u8; 6] = [b'b', 0xf0, 0x90, 0x90, 0x80, b'b'];
let ascii_word = CompileOptions { unicode: false, word: true, budget: BudgetMode::Runtime, ucp: false, longest: false, dialect: Dialect::Default };
for &pat in ["", "a*", "a*?", "a?", "(?u:\\B)|a*", "(?-u)a*"].iter() {
let m = Matcher::compile(pat, ascii_word)?;
assert!(m.prog.byte_empty_wb);
assert!(is_match_bytes(&m, &utf2));
assert!(matches!(find_bytes(&m, &utf2), Some(Span { lo: 2, hi: 2 })));
assert_eq!(&*pk_spans_fmt(&find_all_bytes(&m, &utf2)), "2-2");
assert_eq!(&*pk_spans_fmt(&find_all_bytes(&m, &be)), "2-2,3-3");
assert_eq!(&*pk_spans_fmt(&find_all_bytes(&m, &utf4)), "2-2,3-3,4-4");
assert_eq!(&*pk_spans_fmt(&pike_find_all_bytes(&m, &utf2)), "2-2");
assert_eq!(&*pk_spans_fmt(&pike_find_all_bytes(&m, &be)), "2-2,3-3");
assert_eq!(&*pk_spans_fmt(&pike_find_all_bytes(&m, &utf4)), "2-2,3-3,4-4");
for i in 0..utf2.len() as u64 + 1 {
if matches_empty_at(&m, &utf2, i) {
assert!(matches!(m.find_bytes_at(&utf2, i), Some(Span { lo, hi }) if lo == i && hi == i));
}
}
assert!(matches_empty_at(&m, &utf2, 2) && !matches_empty_at(&m, &utf2, 3));
}
let utf2_str = bytes_to_str(&utf2)?;
let m_star = Matcher::compile("a*", ascii_word)?;
assert!(matches!(m_star.captures(&utf2_str), Some(c) if matches!(c.get(0), Some(Span { lo: 2, hi: 2 }))));
// Blocked bodies, Unicode word wrap, and unwrapped nullable patterns keep `byte_empty_wb` false.
assert!(!Matcher::compile("(?u:\\B)", ascii_word)?.prog.byte_empty_wb);
assert!(!Matcher::compile("^a*", ascii_word)?.prog.byte_empty_wb);
assert!(!Matcher::compile("a+", ascii_word)?.prog.byte_empty_wb);
assert!(!Matcher::compile("a*", CompileOptions { unicode: true, word: true, budget: BudgetMode::Runtime, ucp: false, longest: false, dialect: Dialect::Default })?.prog.byte_empty_wb);
assert!(!Matcher::compile("a*", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?.prog.byte_empty_wb);
Ok(())
});
}
