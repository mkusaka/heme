//! `pkg/regex/word_boundary_tests.blood`.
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
let mut bangs: Vec<u8> = Vec::with_capacity(65538);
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
let mut rep: Vec<u8> = Vec::with_capacity(60002);
for _ in 0u64..20000 {
rt::push_bytes(&mut rep, unit.as_bytes());
}
rt::push_byte(&mut rep, 0xc3);
rt::push_byte(&mut rep, 0xa9);
let m_rep = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(os_warm_find_all_into(&m_rep, &rep, &mut dead_out), 20003);
}
let mut as_buf: Vec<u8> = Vec::with_capacity(65538);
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

#[test]
fn lossy_raw_ill_word_lookback_sees_stray_bytes_as_non_word_scalars() {
rt::testing::check(|| {
let m_b: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\ba")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_b.has_flat_dfa());
let p_b: Pike = pike_from_parsed(&parse_runtime_lossy("\\ba")?)?;
let mut w_b: PikeWork = p_b.work();
let hays: &[&[u8]] = &[&b"x\x80a"[..], &b"\xc3\xa9\x80a"[..], &b"\xf0\x90\x90\x80\x80a"[..], &b"\xe2\x82a"[..]];
let los: &[u64] = &[2, 3, 5, 2];
for i in 0..hays.len() as u64 {
let hay = hays[i as usize];
let at: u64 = los[i as usize];
assert!(matches!(find_bytes(&m_b, hay), Some(Span { lo, hi }) if lo == at && hi == at + 1));
assert!(matches!(m_b.find_bytes_at(hay, at), Some(Span { lo, hi }) if lo == at && hi == at + 1));
assert!(matches!(find_first_bytes(&p_b, &mut w_b, hay, 0), Some(Span { lo, hi }) if lo == at && hi == at + 1));
}
let x_ill: &[u8] = b"x\x80a";
let m_nb: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\Ba")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_bytes(&m_nb, x_ill), None));
let m_bs: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\B ")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_bytes(&m_bs, b"x\x80 "), Some(Span { lo: 2, hi: 3 })));
let m_w: Matcher = Matcher::from_parsed(&parse_runtime_lossy("a")?, CompileOptions { word: true, budget: BudgetMode::Runtime, unicode: true, ucp: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_bytes(&m_w, x_ill), Some(Span { lo: 2, hi: 3 })));
assert!(matches!(m_w.find_bytes_at(x_ill, 2), Some(Span { lo: 2, hi: 3 })));
assert!(matches!(find_bytes(&m_w, b"a\x80"), Some(Span { lo: 0, hi: 1 })));
let m_sh: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\b{start-half}a")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_bytes(&m_sh, x_ill), Some(Span { lo: 2, hi: 3 })));
assert!(matches!(m_sh.find_bytes_at(x_ill, 2), Some(Span { lo: 2, hi: 3 })));
let m_lazy: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\ba+?@")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_lazy.use_pike && has_match_dfa(&m_lazy));
assert!(matches!(find_bytes(&m_lazy, b"x\x80a@"), Some(Span { lo: 2, hi: 4 })));
assert!(matches!(find_bytes(&m_lazy, b"\xc3\xa9\x80a@"), Some(Span { lo: 3, hi: 5 })));
let mut hay_end: Vec<u8> = Vec::with_capacity(20);
rt::push_bytes(&mut hay_end, "x".as_bytes());
rt::push_byte(&mut hay_end, 0x80);
rt::push_bytes(&mut hay_end, "a".as_bytes());
for _ in 0u64..4 {
rt::push_bytes(&mut hay_end, "\u{1f600}".as_bytes());
}
rt::push_byte(&mut hay_end, b'@');
let m_bd: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\ba.{0,4}@")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_bytes(&m_bd, &hay_end), Some(Span { lo: 2, hi: 20 })));
let mut hay_long: Vec<u8> = Vec::with_capacity(84);
rt::push_bytes(&mut hay_long, "x".as_bytes());
rt::push_byte(&mut hay_long, 0x80);
rt::push_bytes(&mut hay_long, "a".as_bytes());
for _ in 0u64..20 {
rt::push_bytes(&mut hay_long, "\u{1f600}".as_bytes());
}
rt::push_byte(&mut hay_long, b'@');
let m_l20: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\ba.{0,20}@")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_bytes(&m_l20, &hay_long), Some(Span { lo: 2, hi: 84 })));
let m_n20: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\Ba.{0,20}@")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_bytes(&m_n20, &hay_long), None));
let alpha_ill = &pike_from_parsed(&parse_runtime_lossy("\\u{dc80}|x")?)?.alphabet;
let x80: &[u8] = b"x\x80";
let (st1, c1) = pike_prev_step(alpha_ill, x80, 2);
assert!(st1 == 1 && c1 == pike_step(alpha_ill, x80, 1).cls && pike_prev_dl(alpha_ill, x80, 2) == c1);
let mid: &[u8] = b"\xf0\x90\x90\x80";
let (st2, c2) = pike_prev_step(alpha_ill, mid, 2);
assert!(st2 == 2 && c2 == PIKE_CLS_NONE);
let (st4, c4) = pike_prev_step(alpha_ill, mid, 4);
assert!(st4 == 0 && c4 == pike_step(alpha_ill, mid, 0).cls);
let stray4: &[u8] = b"\xf0\x90\x90\x80\x80";
let (st3, c3) = pike_prev_step(alpha_ill, stray4, 5);
assert!(st3 == 4 && c3 == pike_step(alpha_ill, stray4, 4).cls);
let (st5, c5) = pike_prev_step(alpha_ill, b"\xe2\x82a", 2);
assert!(st5 == 1 && c5 == pike_step(alpha_ill, b"\xe2\x82a", 1).cls);
assert!(matches!(find_bytes(&Matcher::compile("\\ba", CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?, x_ill), None));
Ok(())
});
}

#[test]
fn raw_byte_pikevm_raw_ill_word_edges_treat_stray_bytes_as_non_word_scalars() {
rt::testing::check(|| {
let a63: Str = Str::lit("0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_");
let m_b: Matcher = Matcher::from_parsed(&parse_runtime_lossy(&rt::text(&[&a63, &"|\\ba"]))?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(m_b.prog.raw_bytes && m_b.prog.raw_ill);
assert!(matches!(find_bytes(&m_b, b"x\x80a"), Some(Span { lo: 2, hi: 3 })));
assert!(matches!(find_bytes(&m_b, b"\xc3\xa9\x80a"), Some(Span { lo: 3, hi: 4 })));
let m_nb: Matcher = Matcher::from_parsed(&parse_runtime_lossy(&rt::text(&[&a63, &"|\\Ba"]))?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(find_bytes(&m_nb, b"x\x80a"), None));
let m_bs: Matcher = Matcher::from_parsed(&parse_runtime_lossy(&rt::text(&[&a63, &"|\\B "]))?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(find_bytes(&m_bs, b"x\x80 "), Some(Span { lo: 2, hi: 3 })));
let m_bn: Matcher = Matcher::from_parsed(&parse_runtime_lossy(&rt::text(&[&a63, &"|\\B"]))?, CompileOptions { budget: BudgetMode::Runtime, longest: true, unicode: true, ucp: false, word: false, dialect: Dialect::Default })?;
assert!(matches!(m_bn.find_bytes_at(b" \x80", 1), Some(Span { lo: 1, hi: 1 })));
let m_w: Matcher = Matcher::from_parsed(&parse_runtime_lossy(&rt::text(&[&a63, &"|a"]))?, CompileOptions { word: true, budget: BudgetMode::Runtime, unicode: true, ucp: false, longest: false, dialect: Dialect::Default })?;
assert!(m_w.prog.raw_bytes && m_w.prog.raw_ill);
assert!(matches!(find_bytes(&m_w, b"x\x80a\x80"), Some(Span { lo: 2, hi: 3 })));
assert!(matches!(find_bytes(&m_w, b"a\x80"), Some(Span { lo: 0, hi: 1 })));
let utf4: &[u8] = b"\xf0\x90\x90\x80";
let (pv, pw) = pike_raw_prev_word(utf4, 2, RawWordMode::Lossy);
let (nv, nw) = pike_raw_next_word(utf4, 2, RawWordMode::Lossy);
assert!(!pv && !pw && !nv && !nw);
let bad: &[u8] = b"x\x80";
let (bv, bw) = pike_raw_prev_word(bad, 2, RawWordMode::Lossy);
let (dv, dw) = pike_raw_prev_word(bad, 2, RawWordMode::DecodeLast);
assert!(bv && !bw && dv && dw);
Ok(())
});
}

#[test]
fn unwrapped_unicode_b_start_half_mixed_with_b_keeps_flat_dfa_and_bails_on_broken_edges() {
rt::testing::check(|| {
let hays: &[&[u8]] = &[&b"\xffa"[..], &b"\xff "[..], &b"\xff"[..], &b" \x80a"[..], &b"x\x80a"[..]];
let pats: [Str; 5] = [Str::lit("\\b{start-half}x|\\ba+"), Str::lit("\\b{start-half}x|\\ba*"), Str::lit("\\b{start-half}x|\\Ba+"), Str::lit("\\b{start-half}x|\\b{start}a+"), Str::lit("\\b{start-half}x|\\b{end}a*")];
for pi in 0..pats.len() as u64 {
let m: Matcher = Matcher::compile(&pats[pi as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p: Pike = pike_unicode(&pats[pi as usize])?;
let mut w: PikeWork = p.work();
for hi in 0..hays.len() as u64 {
let hay = hays[hi as usize];
assert!(pk_span_eq(find_bytes(&m, hay), find_first_bytes(&p, &mut w, hay, 0)));
assert!(is_match_bytes(&m, hay) == pike_is_match_bytes(&p.prog, &p.alphabet, &mut w, hay, 0));
for at in 0..hay.len() as u64 + 1 {
assert!(matches_empty_at(&m, hay, at) == pike_matches_empty_at(&p.prog, &p.alphabet, hay, at));
}
}
assert!(m.has_uni_nwb && m.has_flat_dfa() && !m.uses_pike());
}
let m_b: Matcher = Matcher::compile("\\b{start-half}x|\\ba+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_a: Matcher = Matcher::compile("\\ba+", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_bytes(&m_b, b"\xffa"), Some(Span { lo: 1, hi: 2 })));
assert!(matches!(find_bytes(&m_a, b"\xffa"), Some(Span { lo: 1, hi: 2 })));
assert!(matches!(find_bytes(&m_a, b" \x80a"), Some(Span { lo: 2, hi: 3 })) && matches!(find_bytes(&m_a, b"x\x80a"), None));
assert!(matches!(find_bytes(&m_b, b" \x80a"), Some(Span { lo: 2, hi: 3 })));
assert!(matches!(find_bytes(&m_b, b"x\x80a"), Some(Span { lo: 0, hi: 1 })));
assert!(matches!(find_bytes(&Matcher::compile("\\b{start-half}x|\\b{end}a*", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, b"\xff "), None));
for &pat in ["\\b{start-half}\\w+", "\\b{start-half}\\w+\\b{end-half}"].iter() {
assert!(Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.has_flat_dfa());
}
let m_wrap: Matcher = Matcher::compile("\\b{start-half}x|\\ba+", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_wrap.has_flat_dfa() && matches!(find_bytes(&m_wrap, b"\xffa"), None));
let m_lazy: Matcher = Matcher::compile("\\b{start-half}a+?", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(has_match_dfa(&m_lazy));
let p_lazy: Pike = pike_unicode("\\b{start-half}a+?")?;
assert!(matches!(find_bytes(&m_lazy, b"\xffa"), None) && matches!(find_bytes(&m_lazy, b" a"), Some(Span { lo: 1, hi: 2 })));
let lhays: &[&[u8]] = &[&b"\xffa"[..], &b" \x80a"[..], &b"x\x80a"[..], &b"a\xff"[..], &b" a"[..]];
let m_ov: Matcher = Matcher::compile("\\b{start-half}[a ]*Z|\\ba|a[a ]*", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut rep: Str = Str::new();
for _i in 0u64..200 {
rep.push_str("a ");
}
let spans: Vec<Span> = find_all(&m_ov, &rep);
assert_eq!(spans.len() as u64, 1);
assert!(spans[0].lo == 0 && spans[0].hi == 400);
assert!(matches!(find_bytes(&m_ov, b"\xffa a "), Some(Span { lo: 1, hi: 5 })));
assert!(m_ov.longest && !m_ov.prog.longest && m_ov.has_flat_dfa() && !m_ov.uses_pike());
let nspans: Vec<Span> = find_all(&m_ov, &rt::text(&[&"\u{00e9} ", &rep]));
assert!(nspans.len() == 1 && nspans[0].lo == 3 && nspans[0].hi == 403);
let m_ov_s: Matcher = Matcher::compile("\\b{start-half}x|\\ba|ab", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find_bytes(&m_ov_s, b"\xffa"), Some(Span { lo: 1, hi: 2 })) && matches!(find_bytes(&m_ov_s, b"\xffab"), Some(Span { lo: 1, hi: 3 })));
let m_ov_cap: Matcher = Matcher::compile("\\b{start-half}x|(\\ba)|ab", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_ov_cap, "ab"), Some(Span { lo: 0, hi: 2 })) && matches!(m_ov_cap.captures("ab"), Some(c) if matches!(c.get(0), Some(Span { lo: 0, hi: 1 }))));
let m_ml: Matcher = Matcher::compile("(?m)^\\b{start-half}x|\\ba|ab", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!m_ml.longest && matches!(find(&m_ml, "ab"), Some(Span { lo: 0, hi: 1 })));
let m_lz: Matcher = Matcher::compile("\\b{start-half}x|\\ba+?", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!m_lz.longest && matches!(find(&m_lz, "aa"), Some(Span { lo: 0, hi: 1 })));
let m_lzs: Matcher = Matcher::compile("\\b{start-half}a*?", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let p_lzs: Pike = pike_unicode("\\b{start-half}a*?")?;
for hi in 0..lhays.len() as u64 {
pk_assert_lazy_bytes(&m_lazy, &p_lazy.prog, &p_lazy.alphabet, lhays[hi as usize]);
pk_assert_lazy_bytes(&m_lzs, &p_lzs.prog, &p_lzs.alphabet, lhays[hi as usize]);
}
Ok(())
});
}

#[test]
fn mixed_start_half_keeps_ordered_pike_apis_and_runtime_overflow_fallback() {
rt::testing::check(|| {
let m_ov_s: Matcher = Matcher::compile("\\b{start-half}x|\\ba|ab", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_ov_s.captures("ab"), Some(cs) if matches!(cs.get(0), Some(Span { lo: 0, hi: 1 }))));
assert_eq!(&*pk_spans_fmt(&pike_find_all_bytes_raw(&m_ov_s, b"ab")), "0-1");
let s_caps: Vec<Captures> = pike_captures_all_bytes_raw(&m_ov_s, b"ab");
assert!(s_caps.len() == 1 && matches!(s_caps[0].get(0), Some(Span { lo: 0, hi: 1 })));
let mut sc: Scratch = m_ov_s.scratch();
assert!(matches!(m_ov_s.find_bytes_at_scratch(b"ab", 0, &mut sc), Some(Span { lo: 0, hi: 2 })));
let mut sc_out: Vec<Span> = Vec::new();
m_ov_s.find_all_bytes_into_scratch(b"ab", &mut sc, &mut sc_out);
assert_eq!(&*pk_spans_fmt(&sc_out), "0-2");
assert_eq!(&*pk_spans_fmt(&find_all_bytes_raw(&m_ov_s, b"ab")), "0-2");
assert!(matches!(m_ov_s.captures("\u{00e9} ab"), Some(csn) if matches!(csn.get(0), Some(Span { lo: 3, hi: 4 }))));
assert!(matches!(m_ov_s.find_bytes_at_scratch(b"ab\xff", 0, &mut sc), Some(Span { lo: 0, hi: 2 })));
sc_out.clear();
m_ov_s.find_all_bytes_into_scratch(b"ab\xff", &mut sc, &mut sc_out);
assert!(pk_spans_fmt(&sc_out) == "0-2" && pk_spans_fmt(&find_all_bytes_raw(&m_ov_s, b"ab\xff")) == "0-2");
let m_ov_cap: Matcher = Matcher::compile("\\b{start-half}x|(\\ba)|ab", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(&*pk_spans_fmt(&pike_find_all_bytes(&m_ov_cap, b"ab")), "0-1");
assert_eq!(&*pk_spans_fmt(&pike_find_all_bytes_raw(&m_ov_cap, b"ab")), "0-1");
let c_caps: Vec<Captures> = pike_captures_all_bytes_raw(&m_ov_cap, b"ab");
assert!(c_caps.len() == 1 && matches!(c_caps[0].get(0), Some(Span { lo: 0, hi: 1 })));
let mut pcl: Parsed = parse_runtime("\\b{start-half}x|\\ba+?")?;
pcl.clear_lazy();
let m_cl: Matcher = Matcher::from_parsed(&pcl, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert_eq!(&*pk_spans_fmt(&pike_find_all_bytes_raw(&m_cl, b"aaa")), "0-1");
assert!(matches!(m_cl.captures("aaa"), Some(ccl) if matches!(ccl.get(0), Some(Span { lo: 0, hi: 1 }))));
assert!(matches!(find(&m_cl, "aaa"), Some(Span { lo: 0, hi: 3 })));
assert!(matches!(find_bytes(&m_cl, b"aaa\xff"), Some(Span { lo: 0, hi: 3 })));
assert!(m_cl.longest && !m_cl.prog.longest && m_cl.has_flat_dfa() && !m_cl.uses_pike());
let m_anc: Matcher = Matcher::compile("^(\\b{start-half}x|\\ba|ab)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_anc, "ab"), Some(Span { lo: 0, hi: 2 })));
assert!(matches!(find_bytes(&m_anc, b"ab\xff"), Some(Span { lo: 0, hi: 2 })));
assert!(matches!(m_anc.captures("ab"), Some(ca) if matches!(ca.get(0), Some(Span { lo: 0, hi: 1 }))));
let m_exp: Matcher = Matcher::compile("\\b{start-half}x|\\ba|ab", CompileOptions { longest: true, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, dialect: Dialect::Default })?;
assert_eq!(&*pk_spans_fmt(&pike_find_all_bytes_raw(&m_exp, b"ab")), "0-2");
assert!(m_exp.longest && m_exp.prog.longest);
let ov_pat: Str = Str::lit("\\ba|\\b{start-half}a[a ]*Z|[01]*1[01]{16}");
let m_big: Matcher = Matcher::compile(&ov_pat, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_big, "a a Z"), Some(Span { lo: 0, hi: 1 })));
let mut rep: Str = Str::new();
for _i in 0u64..200 {
rep.push_str("a ");
}
let big_all: Vec<Span> = find_all(&m_big, &rep);
assert!(big_all.len() == 200 && big_all[0].hi == 1);
assert!(!m_big.longest && !m_big.prog.longest && !has_match_dfa(&m_big));
let refused: bool = match 'try_25: {
let _ = match Matcher::compile(&ov_pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_25 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, };
assert!(refused);
let m_nwb_ov: Matcher = Matcher::compile("\\ba|\\b{start-half}a[a ]*Z|\\Bx", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&m_nwb_ov, "a a Z"), Some(Span { lo: 0, hi: 5 })));
assert!(matches!(find_bytes(&m_nwb_ov, b"\xc3\xa9 a a Z"), Some(Span { lo: 3, hi: 8 })));
assert!(m_nwb_ov.longest && !m_nwb_ov.prog.longest && m_nwb_ov.has_uni_nwb && m_nwb_ov.has_flat_dfa());
let m_sd: Matcher = Matcher::compile("(?m)\\b{start-half}x|\\ba|ab", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_sd.has_flat_dfa() && !m_sd.uses_pike() && m_sd.longest && !m_sd.prog.longest);
Ok(())
});
}

#[test]
fn matches_empty_at_mid_scalar_raw_ill_parity() {
rt::testing::check(|| {
let e_acute: &[u8] = b"\xc3\xa9";
let a_stray: &[u8] = b"a\x80";
let sp_stray: &[u8] = b" \x80";
let m_eh: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\b{end-half}")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_eh.has_flat_dfa());
let p_eh: Pike = pike_from_parsed(&parse_runtime_lossy("\\b{end-half}")?)?;
let a63: Str = Str::lit("0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_");
let m_raw: Matcher = Matcher::from_parsed(&parse_runtime_lossy(&rt::text(&[&a63, &"|\\b{end-half}"]))?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_raw.prog.raw_bytes && m_raw.prog.raw_ill);
assert!(!pike_matches_empty_at(&p_eh.prog, &p_eh.alphabet, e_acute, 1));
assert!(!matches_empty_at(&m_eh, e_acute, 1) && !matches_empty_at(&m_raw, e_acute, 1));
assert!(pike_matches_empty_at(&p_eh.prog, &p_eh.alphabet, a_stray, 1));
assert!(matches_empty_at(&m_eh, a_stray, 1) && matches_empty_at(&m_raw, a_stray, 1));
assert!(pike_matches_empty_at(&p_eh.prog, &p_eh.alphabet, e_acute, 2));
assert!(matches_empty_at(&m_eh, e_acute, 2) && matches_empty_at(&m_raw, e_acute, 2));
assert!(matches_empty_at(&Matcher::from_parsed(&parse_runtime_lossy("(?-u:\\b{end-half})")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?, e_acute, 1));
let m_nwb: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\B")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(!matches_empty_at(&m_nwb, e_acute, 1) && matches_empty_at(&m_nwb, sp_stray, 1));
assert!(matches_empty_at(&Matcher::from_parsed(&parse_runtime_lossy("")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?, e_acute, 1));
Ok(())
});
}

pub(crate) fn word_bound_assert_parity(m: &Matcher, hay: &[u8], w: &mut PikeWork, sc: &mut Scratch) {
let prog: PikeProg = td_plain_prog(m);
let kind: MatchKind = matcher_kind(m);
for from in 0u64..=(hay.len() as u64 + 1) {
let want: Option<Span> = pike_find_first(&prog, &m.alphabet, w, hay, from, false, kind);
let want_b: bool = pike_is_match_bytes(&prog, &m.alphabet, w, hay, from);
assert!(pk_span_eq(m.find_bytes_at(hay, from), want));
assert!(pk_span_eq(m.find_bytes_at_scratch(hay, from, sc), want));
assert!(m.is_match_bytes_at(hay, from) == want_b);
assert!(m.is_match_bytes_at_scratch(hay, from, sc) == want_b);
if from <= hay.len() as u64 {
assert!(matches_empty_at(m, hay, from) == pike_matches_empty_at(&prog, &m.alphabet, hay, from));
}
}
let mut want_all: Vec<Span> = Vec::new();
pike_find_all_first_into(&prog, &m.alphabet, w, hay, false, kind, &mut want_all);
let mut got_sc: Vec<Span> = Vec::new();
m.find_all_bytes_into_scratch(hay, sc, &mut got_sc);
assert_eq!(&*pk_spans_fmt(&find_all_bytes(m, hay)), &*pk_spans_fmt(&want_all));
assert_eq!(&*pk_spans_fmt(&got_sc), &*pk_spans_fmt(&want_all));
let mut want_raw: Vec<Span> = Vec::new();
pike_find_all_first_into(&prog, &m.alphabet, w, hay, true, kind, &mut want_raw);
assert_eq!(&*pk_spans_fmt(&find_all_bytes_raw(m, hay)), &*pk_spans_fmt(&want_raw));
}

pub(crate) fn word_bound_warm_scratch_probe(m: &Matcher, hay: &[u8], sc: &mut Scratch, out: &mut Vec<Span>) -> u64 {
let _budget = AllocBudget::new(0);
out.clear();
m.find_all_bytes_into_scratch(hay, sc, out);
let mut hits: u64 = out.len() as u64;
for from in 0u64..=hay.len() as u64 {
if m.is_match_bytes_at_scratch(hay, from, sc) {
hits += 1;
}
if matches!(m.find_bytes_at_scratch(hay, from, sc), Some(_)) {
hits += 1;
}
}
hits
}

pub(crate) fn word_bound_repeat(prefix: &[u8], unit: &[u8], n: u64, suffix: &[u8]) -> Vec<u8> {
let mut b: Vec<u8> = Vec::with_capacity((prefix.len() as u64 + unit.len() as u64 * n + suffix.len() as u64) as usize);
b.extend_from_slice(prefix);
for _ in 0u64..n {
b.extend_from_slice(unit);
}
b.extend_from_slice(suffix);
b
}

#[test]
fn unicode_b_and_mixed_start_half_bail_matches_pikevm_across_prefilters_and_modes() {
rt::testing::check(|| {
let pats: &[Str] = &[Str::lit("\\B"), Str::lit("\\B "), Str::lit(" \\B"), Str::lit("a\\B"), Str::lit("a(?!b)\\B"), Str::lit(" (?:\\b|\\B)"), Str::lit("\\B|a*"), Str::lit("\\b{start-half}x|\\b"), Str::lit("\\b{start-half}x|\\ba"), Str::lit("\\B[ -/]"), Str::lit("\\B  "), Str::lit("\\B ?@"), Str::lit("\\B ?@z{0,70}"), Str::lit("\\B(  |!!)"), Str::lit("\\B(foo|bar)"), Str::lit("^\\B"), Str::lit("^\\B "), Str::lit("^ \\B"), Str::lit("^a\\B"), Str::lit("(\\B){0}foo|bar"), Str::lit("(\\B){0}foo")];
let hays: &[&[u8]] = &[&b"\xff"[..], &b"\xff\xffa"[..], &b"\xff "[..], &b" \xff"[..], &b"a\xff"[..], &b"!\x80"[..], &b"x\x80a"[..], &b" \x80a"[..], &b" \x80x"[..], &b"\xff\xc3\xa9"[..], &b"\xc3\xa9"[..], &b"  \xff "[..], &b"   \xff @"[..], &b"a@ \xff @"[..], &b"  \xff  "[..], &b"  \xff!!"[..], &b"x\xfffoo"[..], &b"caf\xc3\xa9 "[..], &b"................................\xff @"[..], &b"a@..............................\xff @"[..]];
for pat in pats.iter() {
let m: Matcher = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut w: PikeWork = pike_work_for(&m.prog);
let mut sc: Scratch = m.scratch();
for &hay in hays.iter() {
word_bound_assert_parity(&m, hay, &mut w, &mut sc);
}
}
// Verify `b"!\x80"` hits EOF `2..2` and `InnerSkip` is active on the padded hay.
assert!(matches!(find_bytes(&Matcher::compile("\\B", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, b"!\x80"), Some(Span { lo: 0, hi: 0 })));
assert!(matches!(Matcher::compile("\\B", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.find_bytes_at(b"!\x80", 2), Some(Span { lo: 2, hi: 2 })));
let m_in: Matcher = Matcher::compile("\\B ?@", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!matches!(m_in.inner, InnerSkip::None));
let m_in_c: Matcher = Matcher::compile("\\B ?@z{0,70}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!matches!(m_in_c.inner, InnerSkip::None) && m_in_c.un.direct.is_empty());
// `word: true`, `unicode: false` (`byte_mode`), and `raw_ill` lossy modes.
let mode_hays: &[&[u8]] = &[&b"\xff"[..], &b"\xff "[..], &b" \xff"[..], &b"\xffa"[..], &b"!\x80"[..], &b"x\x80a"[..], &b"\xc3\xa9"[..], &b"\xff\xc3\xa9"[..], &b"\xf0\x90\x90\x80"[..]];
for &pat in ["\\B", "\\B "].iter() {
let m: Matcher = Matcher::compile(pat, CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut w: PikeWork = pike_work_for(&m.prog);
let mut sc: Scratch = m.scratch();
for &hay in mode_hays.iter() {
word_bound_assert_parity(&m, hay, &mut w, &mut sc);
}
}
for &pat in ["(?u:\\B)", "(?u:\\b{start-half}x|\\b)"].iter() {
let m: Matcher = Matcher::compile(pat, CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let mut w: PikeWork = pike_work_for(&m.prog);
let mut sc: Scratch = m.scratch();
for &hay in mode_hays.iter() {
word_bound_assert_parity(&m, hay, &mut w, &mut sc);
}
}
for &pat in ["\\B", "\\b{start-half}x|\\ba", "(?-u)(?u:\\B)"].iter() {
let m: Matcher = Matcher::from_parsed(&parse_runtime_lossy(pat)?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let mut w: PikeWork = pike_work_for(&m.prog);
let mut sc: Scratch = m.scratch();
for &hay in mode_hays.iter() {
word_bound_assert_parity(&m, hay, &mut w, &mut sc);
}
}
Ok(())
});
}

#[test]
fn unicode_b_bail_handles_m_un_overflow_tie_break_zero_alloc_scratch_and_linear_scans() {
rt::testing::check(|| {
let ov_hays: &[&[u8]] = &[&b"\xff aaaaaaaaaaaa"[..], &b"  \xff aaaaaaaaaaaa"[..], &b"\xffaaaaaaaaaaaaa"[..], &b"zz\xff  aaaaaaaaaaaa"[..], &b"zz\xff!!aaaaaaaaaaaa"[..], &b"\xff  "[..]];
let m_f64: Matcher = Matcher::compile("\\B[ -/][ -~]{12,}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_f64.un.trans.is_empty() && !m_f64.fwd.trans.is_empty() && m_f64.accepts.len() <= 64);
let m_sh64: Matcher = Matcher::compile("\\b{start-half}x|\\b[a-z_][a-z0-9_]{12,}|[a-z_][a-z0-9_]{12}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_sh64.un.trans.is_empty() && !m_sh64.fwd.trans.is_empty() && m_sh64.accepts.len() <= 64);
let m_fo: Matcher = Matcher::compile("\\B[ -/][ -~]{12,}|z{70}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_fo.un.trans.is_empty() && !m_fo.fwd.trans.is_empty() && m_fo.accepts.len() > 64);
let m_td: Matcher = Matcher::compile("\\B(  |!!|##|%%|&&|::|;;|==|<<|>>|--|\\+\\+)[ -~]{12,}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_td.prog.teddy, Some(_)) && m_td.un.trans.is_empty() && !m_td.fwd.trans.is_empty());
for m in [m_f64, m_sh64, m_fo, m_td].iter() {
let mut w: PikeWork = pike_work_for(&m.prog);
let mut sc: Scratch = m.scratch();
for &hay in ov_hays.iter() {
word_bound_assert_parity(m, hay, &mut w, &mut sc);
}
}
// Consistent leftmost-longest spans; ordered `captures*` and `pike_find_all_bytes_raw` stay leftmost-first.
let m_tb: Matcher = Matcher::compile("\\ba|a[a ]*Z|\\Bx", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_tb.longest && !m_tb.prog.longest);
assert!(matches!(find_bytes(&m_tb, b"a a Z \xc3\xa9"), Some(Span { lo: 0, hi: 5 })));
assert!(matches!(find_bytes(&m_tb, b"\xc3\xa9 a a Z"), Some(Span { lo: 3, hi: 8 })));
assert!(matches!(find_bytes(&m_tb, b"\xffa a Z"), Some(Span { lo: 1, hi: 6 })));
assert_eq!(&*pk_spans_fmt(&find_all_bytes(&m_tb, b"\xffa a Z")), "1-6");
let cap_opt: Option<Captures> = m_tb.captures_at("a a Z \u{e9}", 0);
assert!(matches!(cap_opt, Some(_)));
if let Some(cap) = &cap_opt {
assert!(cap_slot(cap, 0) == 0 && cap_slot(cap, 1) == 1);
}
assert_eq!(&*pk_spans_fmt(&pike_find_all_bytes_raw(&m_tb, b"a a Z")), "0-1,2-3");
let m_bm: Matcher = Matcher::compile("(?u:\\B)", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_bm.captures_at("\u{e9}", 1), None));
// Zero heap allocations on valid UTF-8 and on warm `Scratch` over ill-formed UTF-8.
let m_nwb: Matcher = Matcher::compile("\\B", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(word_bound_count_find_at(&m_nwb, b"caf\xc3\xa9 caf\xc3\xa9"), 6);
let mut sc_nwb: Scratch = m_nwb.scratch();
let mut warm: Vec<Span> = Vec::new();
let ill_hay: &[u8] = b"caf\xff\xc3\xa9 \xffa";
m_nwb.find_all_bytes_into_scratch(ill_hay, &mut sc_nwb, &mut warm);
assert!(word_bound_warm_scratch_probe(&m_nwb, ill_hay, &mut sc_nwb, &mut warm) > 0);
// Linearity smokes (no O(N^2) rescan, dead-tail bypass, or inner-anchor re-query).
let m_ba: Matcher = Matcher::compile("\\Ba", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let h_aa: Vec<u8> = word_bound_repeat(b"", b"aa ", 2000, b"\xff");
assert_eq!(word_bound_count_find_at(&m_ba, &h_aa), 2000);
let h_dt: Vec<u8> = word_bound_repeat(b"\xff", b"a ", 2000, b"");
assert_eq!(find_all_bytes(&m_tb, &h_dt).len() as u64, 2000);
let m_sh_dt: Matcher = Matcher::compile("\\b{start-half}x|\\ba|a[a ]*Z", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(find_all_bytes(&m_sh_dt, &h_dt).len() as u64, 2000);
let h_e: Vec<u8> = word_bound_repeat(b"", b"\xc3\xa9", 2000, b"");
let m_ez: Matcher = Matcher::compile("\\B|\\w*Z", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(find_all_bytes_raw(&m_ez, &h_e).len() as u64, 1999);
let h_in: Vec<u8> = word_bound_repeat(b"", b"\xffa", 2000, b"@");
assert!(matches!(find_bytes(&Matcher::compile("\\B.*@", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, &h_in), None));
Ok(())
});
}

/// Test-only PikeVM search adapter (shared by `l2_regex_fast_tests.blood`).
pub(crate) fn pike_search(m: &Matcher, d: &[u8], from: u64) -> Option<Span> {
if from > d.len() as u64 || (m.anchored && from > 0) || d.len() as u64 - from < m.prog.min_bytes {
return None;
}
let prog: PikeProg = td_plain_prog(m);
let mut w = pike_work_for(&prog);
pike_find_first(&prog, &m.alphabet, &mut w, d, from, false, matcher_kind(m))
}

/// Test-only `bytes_search_fwd64_bail` adapter (shared by `l2_regex_fast_tests` and `regex_tests`).
pub(crate) fn bytes_search_fwd64(m: &Matcher, d: &[u8], from: u64) -> Option<Span> {
let mut bail: Option<u64> = None;
let res: Option<Span> = bytes_search_fwd64_bail(m, d, from, &mut bail);
if let Some(pos) = bail {
pike_search_raw(m, d, pos)
} else {
res
}
}

#[test]
fn unicode_b_raw_ill_mid_scalar_captures_scratch_retry_fallback_and_dead_ck() {
rt::testing::check(|| {
// Mid-scalar `raw_ill` + `byte_mode` matches `pike_matches_empty_at` and captures*.
let m_rt: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?-u)(?u:\\B)(  |!!|::|~~)")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_rt.prog.teddy, Some(_)));
let c_rt: Option<Captures> = m_rt.captures_at("\u{e9}   ", 1);
assert!(matches!(c_rt, Some(_)));
if let Some(c) = &c_rt {
assert!(cap_slot(c, 0) == 3 && cap_slot(c, 1) == 5);
}
let m_r8: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?-u)(?u:\\B)()()()()()()()()")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let m_r7: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?-u)(?u:\\B)()()()()()()()")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let caps8: Vec<Captures> = m_r8.captures_all("\u{e9}\u{e9}  ");
let caps7: Vec<Captures> = m_r7.captures_all("\u{e9}\u{e9}  ");
assert!(caps8.len() == 3 && caps7.len() == 3);
let want_pos: [u64; 3] = [2, 5, 6];
for i in 0u64..3 {
assert!(cap_slot(&caps8[i as usize], 0) == want_pos[i as usize] && cap_slot(&caps8[i as usize], 1) == want_pos[i as usize]);
assert!(cap_slot(&caps7[i as usize], 0) == want_pos[i as usize] && cap_slot(&caps7[i as usize], 1) == want_pos[i as usize]);
}
let m_rz: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?-u)(?u:\\B|\\B\\w*Z)")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let h_e: Vec<u8> = word_bound_repeat(b"", b"\xc3\xa9", 2000, b"");
assert_eq!(find_all_bytes(&m_rz, &h_e).len() as u64, 1999);
let m_rov: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?-u)(?u:\\B)(  |!!|##|%%|&&|::|;;|==|<<|>>|--|\\+\\+|~~)[ -~]{12,}")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_rov.un.trans.is_empty() && matches!(m_rov.prog.teddy, Some(_)));
let p_rov: PikeProg = td_plain_prog(&m_rov);
let mut w_rov: PikeWork = pike_work_for(&p_rov);
let h_rov: &[u8] = b"\xc3\xa9  aaaaaaaaaaaa";
assert!(matches!(m_rov.find_bytes_at(h_rov, 1), None));
assert!(matches!(pike_find_first(&p_rov, &m_rov.alphabet, &mut w_rov, h_rov, 1, false, matcher_kind(&m_rov)), None));
let m_remp: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?-u)(?u:\\B|)")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let c_remp: Option<Captures> = m_remp.captures_at("\u{e9}", 1);
assert!(matches!(c_remp, Some(_)));
if let Some(c) = &c_remp {
assert!(cap_slot(c, 0) == 1 && cap_slot(c, 1) == 1);
}
// Warm `Scratch` stays 0-alloc when `search_fast_extend` hits `tries >= 16` or `.Overflow`.
let m_az: Matcher = Matcher::compile("a+Z|b\\B", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut sc_az: Scratch = m_az.scratch();
let mut warm: Vec<Span> = Vec::new();
let h_a18: Vec<u8> = word_bound_repeat(b"", b"a", 18, b"bc\xc3\xa9");
let h_a66: Vec<u8> = word_bound_repeat(b"", b"a", 66, b"bc\xc3\xa9");
m_az.find_all_bytes_into_scratch(&h_a18, &mut sc_az, &mut warm);
assert!(word_bound_warm_scratch_probe(&m_az, &h_a18, &mut sc_az, &mut warm) > 0);
assert!(word_bound_warm_scratch_probe(&m_az, &h_a66, &mut sc_az, &mut warm) > 0);
let m_xy: Matcher = Matcher::compile(".[XY]|\\Ba", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut sc_xy: Scratch = m_xy.scratch();
let h_b20: Vec<u8> = word_bound_repeat(b"", b"b", 20, b"a\xc3\xa9");
m_xy.find_all_bytes_into_scratch(&h_b20, &mut sc_xy, &mut warm);
assert!(word_bound_warm_scratch_probe(&m_xy, &h_b20, &mut sc_xy, &mut warm) > 0);
// Retry candidate (`tries == 2`) records and hits `dead_ck`.
let m_rt_ck: Matcher = Matcher::compile(".[XY]|\\Ba|\\Ba[ab]*Z", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let h_ba: Vec<u8> = word_bound_repeat(b"", b"ba", 400, b"\xc3\xa9");
let empty_ck: &[u64] = &[];
let mut saw1: bool = false;
assert!(matches!(search_fast_cached(&m_rt_ck, &h_ba, 0, empty_ck, DEAD_CK_MIN_SHIFT, &mut saw1), Some(Span { lo: 1, hi: 2 })));
assert!(saw1);
let mut ck1: [u64; 1024] = [0u64; 1024];
dead_tail_record(&m_rt_ck, &h_ba, 1, 2, DEAD_CK_MIN_SHIFT, &mut ck1);
let mut saw2: bool = false;
assert!(matches!(search_fast_cached(&m_rt_ck, &h_ba, 2, &ck1, DEAD_CK_MIN_SHIFT, &mut saw2), Some(Span { lo: 3, hi: 4 })));
assert!(!saw2);
let h_ba_big: Vec<u8> = word_bound_repeat(b"", b"ba", 2000, b"\xc3\xa9");
assert_eq!(find_all_bytes(&m_rt_ck, &h_ba_big).len() as u64, 2000);
// Odd-aligned multi-byte UTF-8 records and hits `dead_ck` via stride-crossing remainder.
let m_odd: Matcher = Matcher::compile("\\B|\\w*Z", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let h_odd: Vec<u8> = word_bound_repeat(b"a", b"\xc3\xa9", 400, b"");
let mut ck2: [u64; 1024] = [0u64; 1024];
dead_tail_record(&m_odd, &h_odd, 1, 1, DEAD_CK_MIN_SHIFT, &mut ck2);
let mut saw_odd: bool = false;
assert!(str_fwd_longest_cached(&m_odd, &h_odd, 3, u64::MAX, &ck2, DEAD_CK_MIN_SHIFT, &mut saw_odd) == FwdStep::Match(3));
assert!(!saw_odd);
let h_odd_big: Vec<u8> = word_bound_repeat(b"a", b"\xc3\xa9", 2000, b"");
assert_eq!(find_all_bytes(&m_odd, &h_odd_big).len() as u64, 2000);
Ok(())
});
}

pub(crate) fn word_bound_caps_eq(caps: &Vec<Captures>, want: &[u64]) -> bool {
if caps.len() != want.len() {
return false;
}
for i in 0u64..want.len() as u64 {
if cap_slot(&caps[i as usize], 0) != want[i as usize] || cap_slot(&caps[i as usize], 1) != want[i as usize] {
return false;
}
}
true
}

pub(crate) fn word_bound_check_sh_resets(mut m: Matcher, stray_pos: u64) {
assert!(m.un.direct.len() >= 512 && !m.has_uni_nwb);
let mut w: PikeWork = pike_work_for(&m.prog);
let hays: &[&[u8]] = &[&b"\xc2\xa0"[..], &b"\xc3\xa9"[..], &b"\xe2\x98\x83"[..], &b"\xe2\x98\x83"[..], &b"\xff "[..]];
let froms: [u64; 5] = [1, 1, 1, 2, 1];
let wants: [Option<Span>; 5] = [Some(Span { lo: 2, hi: 2 }), None, Some(Span { lo: 3, hi: 3 }), Some(Span { lo: 3, hi: 3 }), Some(Span { lo: stray_pos, hi: stray_pos })];
for i in 0u64..5 {
let want: Option<Span> = wants[i as usize];
assert!(pk_span_eq(pike_find_first(&m.prog, &m.alphabet, &mut w, hays[i as usize], froms[i as usize], false, matcher_kind(&m)), want));
assert!(pk_span_eq(m.find_bytes_at(hays[i as usize], froms[i as usize]), want));
assert!(pk_span_eq(bytes_search_fwd64(&m, hays[i as usize], froms[i as usize]), want));
assert!(pk_span_eq(bytes_search_slow(&m, hays[i as usize], froms[i as usize]), want));
}
assert!(matches!(m.captures_at("\u{a0}", 1), Some(c) if cap_slot(&c, 0) == 2 && cap_slot(&c, 1) == 2));
assert!(word_bound_caps_eq(&m.captures_all("\u{a0}"), &[0, 2]));
m.un.direct = Vec::new();
for i in 0u64..5 {
assert!(pk_span_eq(m.find_bytes_at(hays[i as usize], froms[i as usize]), wants[i as usize]));
}
}

#[test]
fn mid_scalar_raw_ill_byte_mode_decoders_width_0_resets_and_anchored_scratch_fallback() {
rt::testing::check(|| {
for &pat in ["(?-u)(?u:\\b{end-half})", "(?-u)(?u:\\b{end-half})()()()()()()()()"].iter() {
let m: Matcher = Matcher::from_parsed(&parse_runtime_lossy(pat)?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let mut w: PikeWork = pike_work_for(&m.prog);
assert!(!m.has_uni_nwb);
assert!(word_bound_caps_eq(&m.captures_all("\u{a0} "), &[0, 2, 3]));
assert!(word_bound_caps_eq(&m.captures_all("\u{2603}"), &[0, 3]));
for (s, pos) in [(Str::lit("\u{e9}"), 2u64), (Str::lit("\u{2603}"), 3u64)].iter() {
assert!(matches!(m.captures_at(s, 1), Some(cv) if cap_slot(&cv, 0) == *pos && cap_slot(&cv, 1) == *pos));
assert!(matches!(pike_captures_bytes(&m.prog, &m.alphabet, &mut w, s.as_bytes(), 1), Some(pv) if cap_slot(&pv, 0) == *pos && cap_slot(&pv, 1) == *pos));
let want: Option<Span> = Some(Span { lo: *pos, hi: *pos });
assert!(pk_span_eq(m.find_bytes_at(s.as_bytes(), 1), want));
assert!(pk_span_eq(pike_find_first(&m.prog, &m.alphabet, &mut w, s.as_bytes(), 1, false, matcher_kind(&m)), want));
}
}
let m_dot: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?-u)(?u:.)")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_dot.find_bytes_at(b"\xc3\xa9a", 1), Some(Span { lo: 2, hi: 3 })));
assert!(matches!(m_dot.find_bytes_at(b" \xa9a", 1), Some(Span { lo: 1, hi: 2 })));
assert!(matches!(m_dot.captures_at("\u{e9}a", 1), Some(c) if cap_slot(&c, 0) == 2 && cap_slot(&c, 1) == 3));
let m_sur: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?-u)\\u{dca9}")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_sur.find_bytes_at(b"\xc3\xa9", 1), None));
assert!(matches!(m_sur.find_bytes_at(b"\xc3\xa9\xa9", 1), Some(Span { lo: 2, hi: 3 })));
let m_lz: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?-u)(?u:.+?)")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_lz.captures_at("\u{e9}a", 1), Some(c) if cap_slot(&c, 0) == 2 && cap_slot(&c, 1) == 3));
let m_b: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?-u)(?u:\\b)")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_b.find_bytes_at(b"\xc3\xa9", 1), Some(Span { lo: 2, hi: 2 })));
assert!(word_bound_caps_eq(&m_b.captures_all("\u{e9}"), &[0, 2]));
let se_hays: &[&[u8]] = &[&b"\xc3\xa9"[..], &b"\xc2\xa0a"[..]];
for &pat in ["(?-u)(?u:\\b{start})", "(?-u)(?u:\\b{end})"].iter() {
let m: Matcher = Matcher::from_parsed(&parse_runtime_lossy(pat)?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let mut w: PikeWork = pike_work_for(&m.prog);
for &hay in se_hays.iter() {
let want: Option<Span> = pike_find_first(&m.prog, &m.alphabet, &mut w, hay, 1, false, matcher_kind(&m));
assert!(pk_span_eq(m.find_bytes_at(hay, 1), want));
}
}
for &pat in ["(?-u)\\b{end-half}", "(?-u)\\B"].iter() {
let m: Matcher = Matcher::from_parsed(&parse_runtime_lossy(pat)?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let mut w: PikeWork = pike_work_for(&m.prog);
assert!(matches!(m.find_bytes_at(b"\xc3\xa9", 1), Some(Span { lo: 1, hi: 1 })));
assert!(matches!(pike_find_first(&m.prog, &m.alphabet, &mut w, b"\xc3\xa9", 1, false, matcher_kind(&m)), Some(Span { lo: 1, hi: 1 })));
}
let m_sc_eh: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?-u:\\b{end-half})")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(pike_matches_empty_at(&m_sc_eh.prog, &m_sc_eh.alphabet, b"\xc3\xa9", 1));
let m_sc_b: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?-u:\\B)")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches_empty_at(&m_sc_b, b"\xc3\xa9", 1));
assert!(pike_matches_empty_at(&m_sc_b.prog, &m_sc_b.alphabet, b"\xc3\xa9", 1));
// All 4 `width == 0` prior-word reset paths (direct, compact, fwd64, slow) for lossy and non-lossy.
word_bound_check_sh_resets(Matcher::from_parsed(&parse_runtime_lossy("(?-u)(?u:\\b{start-half})")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?, 1);
word_bound_check_sh_resets(Matcher::compile("(?-u)(?u:\\b{start-half})", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, 2);
// Direct decoder sanity and `word: true` parity.
assert_eq!(pike_step(&m_dot.alphabet, b"\xc3\xa9", 1).width, 0);
assert_eq!(match_wide_step(&m_dot, b"\xc3\xa9", 1).width, 0);
let em_stray: &[u8] = b"\xf0\x9f\x98\x80\x80";
assert_eq!(pike_step(&m_dot.alphabet, em_stray, 4).width, 1);
assert_eq!(match_wide_step(&m_dot, em_stray, 4).width, 1);
let (ps, pc) = pike_prev_step(&m_dot.alphabet, em_stray, 5);
assert!(ps == 4 && pc != PIKE_CLS_NONE);
let m_wa: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?-u)(?u:a)")?, CompileOptions { word: true, budget: BudgetMode::Runtime, unicode: true, ucp: false, longest: false, dialect: Dialect::Default })?;
let mut w_wa: PikeWork = pike_work_for(&m_wa.prog);
assert!(matches!(m_wa.find_bytes_at(b"\xc2\xa0a", 1), Some(Span { lo: 2, hi: 3 })));
assert!(matches!(pike_find_first(&m_wa.prog, &m_wa.alphabet, &mut w_wa, b"\xc2\xa0a", 1, false, matcher_kind(&m_wa)), Some(Span { lo: 2, hi: 3 })));
// Anchored `has_uni_nwb` with empty `fwd.trans` reuses warm `Scratch` with zero heap allocs.
let mut m_anc: Matcher = Matcher::compile("^\\B", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
m_anc.fwd.trans = Vec::new();
assert!(m_anc.has_uni_nwb && m_anc.anchored && m_anc.fwd.trans.is_empty());
let mut sc_anc: Scratch = m_anc.scratch();
let mut warm: Vec<Span> = Vec::new();
m_anc.find_all_bytes_into_scratch(b"  ", &mut sc_anc, &mut warm);
assert_eq!(&*pk_spans_fmt(&warm), "0-0");
assert_eq!(word_bound_warm_scratch_probe(&m_anc, b"  ", &mut sc_anc, &mut warm), 3);
assert_eq!(word_bound_warm_scratch_probe(&m_anc, b"a", &mut sc_anc, &mut warm), 0);
Ok(())
});
}

pub(crate) fn word_bound_check_wide_step(m: &Matcher, d: &[u8], at: u64) {
let got: WideStep = match_wide_step(m, d, at);
let want: WideStep = pike_step(&m.alphabet, d, at);
assert!(got.width == want.width && (got.width == 0 || got.cls == want.cls));
}

pub(crate) fn word_bound_check_one(m: &Matcher, hay: &[u8]) {
let mut w: PikeWork = pike_work_for(&m.prog);
let mut sc: Scratch = m.scratch();
word_bound_assert_parity(m, hay, &mut w, &mut sc);
}

#[test]
fn match_wide_step_and_match_un_direct_wide_utf_8_boundary_and_run_parity() {
rt::testing::check(|| {
let m_pg: Matcher = Matcher::compile("\\w", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_sw: Matcher = Matcher::compile("[^ ]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_ill_pg: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?-u)(?u:\\w)")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let m_ill_sw: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?-u)(?u:[^ ])")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(!m_pg.alphabet.pages.is_empty() && !m_pg.alphabet.raw_ill);
assert!(m_sw.alphabet.pages.is_empty() && !m_sw.alphabet.raw_ill);
assert!(!m_ill_pg.alphabet.pages.is_empty() && m_ill_pg.alphabet.raw_ill);
assert!(m_ill_sw.alphabet.pages.is_empty() && m_ill_sw.alphabet.raw_ill);
let vecs: &[&[u8]] = &[&b"\xc2\x80"[..], &b"\xdf\xbf"[..], &b"\xc0\xaf"[..], &b"\xc1\xbf"[..], &b"\xc3"[..], &b"\xc3a"[..], &b"\xe0\xa0\x80"[..], &b"\xe0\x9f\xbf"[..], &b"\xed\x9f\xbf"[..], &b"\xed\xa0\x80"[..], &b"\xed\xbf\xbf"[..], &b"\xee\x80\x80"[..], &b"\xef\xbf\xbf"[..], &b"\xe2\x98"[..], &b"\xe2\x98a"[..], &b"\xe2a\x83"[..], &b"\xf0\x90\x80\x80"[..], &b"\xf4\x8f\xbf\xbf"[..], &b"\xf4\x90\x80\x80"[..], &b"\xf0\x8f\xbf\xbf"[..], &b"\xf5\x80\x80\x80"[..], &b"\x80"[..], &b"\xff"[..]];
for &v in vecs.iter() {
word_bound_check_wide_step(&m_pg, v, 0);
word_bound_check_wide_step(&m_sw, v, 0);
word_bound_check_wide_step(&m_ill_pg, v, 0);
word_bound_check_wide_step(&m_ill_sw, v, 0);
}
let snowman: &[u8] = b"\xe2\x98\x83\x80";
for &at in [1u64, 2u64, 3u64].iter() {
word_bound_check_wide_step(&m_ill_pg, snowman, at);
word_bound_check_wide_step(&m_ill_sw, snowman, at);
}
// Consecutive 2B/3B/4B runs, single-wide-class, inner prefilter, and SkipKind.Range.
let mut h3: Vec<u8> = word_bound_repeat(b"\xe4\xb8\xad\xe6\x96\x87\xe5\xad\x97", b"\xe3\x81\x82", 3, b"  ");
h3.extend_from_slice(b"\xe4\xb8\xad\xe6\x96\x87\xe5\xad\x97\xe6\xbc\xa2\xe8\xaa\x9e\xe6\x9c\xac");
let run_hays: &[&[u8]] = &[&b"\xd0\xb0\xd0\xb1\xd0\xb2\xd0\xb3\xd0\xb4\xd0\xb5 \xc3\xa9\xc3\xb1\xc3\xbc\xc3\xb6\xc3\xa0\xc3\xa7"[..], &h3[..], &b"\xf0\x90\x90\x80\xf0\x90\x90\x81\xf0\x90\x90\x82 \xc3\xa9\xe4\xb8\xad\xf0\x9f\x98\x80\xff\xc3\xa9\xc3\xa9"[..], &b"\xc2\xa7\xe2\x80\x94\xc3\xa9\xc3\xa9@ a\xc3\xa9\xe4\xb8\xad \xc2\xa7\xc2\xa7b\xd0\xb0\xd0\xb1"[..]];
for &pat in ["\\w{6}\\s+\\w{6}", "\\b\\w{3}\\b", "[^ ]{3}", "\\w{1,4}@", "[a-z]\\w{2}"].iter() {
let m: Matcher = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m.un.direct.len() >= 512);
let mut w: PikeWork = pike_work_for(&m.prog);
let mut sc: Scratch = m.scratch();
for &hay in run_hays.iter() {
word_bound_assert_parity(&m, hay, &mut w, &mut sc);
}
}
assert_eq!(Matcher::compile("[^ ]{3}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.alphabet.pages.len() as u64, 0);
let m_in: Matcher = Matcher::compile("\\w{1,4}@", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_rg: Matcher = Matcher::compile("[a-z]\\w{2}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_pl: Matcher = Matcher::compile("\\w{6}\\s+\\w{6}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!matches!(m_in.inner, InnerSkip::None) && matches!(m_rg.skip, SkipKind::Range { .. }));
// Yield after the first idle non-ASCII scalar when an inner or skip prefilter is active.
let idle_d: &[u8] = b"\xc2\xa7\xc2\xa7\xc2\xa7";
let in_acc = &m_in.un.accepts[..m_in.un.accepts.len()];
let rg_acc = &m_rg.un.accepts[..m_rg.un.accepts.len()];
let pl_acc = &m_pl.un.accepts[..m_pl.un.accepts.len()];
assert!(matches!(match_un_direct_wide(&m_in, idle_d, 0, 1, 0, false, in_acc), UnWideStep::Cont { i: 2, .. }));
assert!(matches!(match_un_direct_wide(&m_rg, idle_d, 0, 1, 0, false, rg_acc), UnWideStep::Cont { i: 2, .. }));
assert!(matches!(match_un_direct_wide(&m_pl, idle_d, 0, 1, 0, false, pl_acc), UnWideStep::Cont { i: 6, .. }));
// Deferred unit `.Bail` when `has_uni_nwb` hits an ill-formed byte after valid non-ASCII scalars.
let nwb_hays: &[&[u8]] = &[&b"\xc3\xa9\xc3\xa9\xff  "[..], &b"\xe2\x98\x83\xe2\x98\x83\x80 "[..], &b"\xc3\xa9\xffa"[..]];
for &pat in ["\\B ", "\\B", "\\Ba", "\\B\\w{2}"].iter() {
let m: Matcher = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut w: PikeWork = pike_work_for(&m.prog);
let mut sc: Scratch = m.scratch();
for &hay in nwb_hays.iter() {
word_bound_assert_parity(&m, hay, &mut w, &mut sc);
}
}
let m_nwb: Matcher = Matcher::compile("\\B\\w{2}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let nwb_acc = &m_nwb.un.accepts[..m_nwb.un.accepts.len()];
let nwb_d: &[u8] = b"\xc3\xa9\xc3\xa9\xff  ";
assert!(matches!(match_un_direct_wide(&m_nwb, nwb_d, 0, 1, 0, true, nwb_acc), UnWideStep::Cont { i: 4, .. }));
assert!(matches!(match_un_direct_wide(&m_nwb, nwb_d, 4, 1, 4, true, nwb_acc), UnWideStep::Bail));
// `byte_empty_wb` interior-byte match and `raw_ill` stray byte after valid 2B/3B scalars.
let m_bew: Matcher = Matcher::compile("(?-u:\\B)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_bwa: Matcher = Matcher::compile("a*", CompileOptions { unicode: false, word: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_bew.prog.byte_empty_wb && m_bwa.prog.byte_empty_wb);
let m_ri: Matcher = Matcher::from_parsed(&parse_runtime_lossy("(?-u)(?u:\\w{2})")?, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
word_bound_check_one(&m_bew, b"b\xc3\xa9\xe4\xb8\xadb");
word_bound_check_one(&m_bwa, b"b\xc3\xa9\xe4\xb8\xadb");
word_bound_check_one(&m_ri, b"\xc3\xa9\xe4\xb8\xad\x80\xc3\xa9\xc3\xb1");
Ok(())
});
}
