//! `pkg/regex/pike_perf_tests.blood`.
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

pub(crate) fn pp_rep(unit: &str, n: u64) -> Str {
let mut out: Str = Str::new();
for _i in 0..n {
out.push_str(unit);
}
out
}

pub(crate) fn pp_opt_seq(n: u64) -> Str {
rt::text(&[&pp_rep("a?", n), &pp_rep("a", n)])
}

pub(crate) fn pp_noncap_seq(n: u64) -> Str {
rt::text(&[&"(?:a?){", &n, &"}a{", &n, &"}"])
}

pub(crate) fn pp_cap_seq(n: u64) -> Str {
rt::text(&[&"(a?){", &n, &"}a{", &n, &"}"])
}

pub(crate) fn pp_compile_rt(pat: &str) -> Result<Matcher, Refused> {
Matcher::compile(pat, CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })
}

pub(crate) fn pp_fmt_spans(xs: &Vec<Span>) -> Str {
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

pub(crate) fn pp_replace_byte(s: &str, idx: u64, ch: u8) -> Vec<u8> {
let mut b: Vec<u8> = Vec::new();
rt::push_bytes(&mut b, s.as_bytes());
let raw = &b[..];
let mut out: Vec<u8> = Vec::new();
out.extend_from_slice(&raw[..idx as usize]);
rt::push_byte(&mut out, ch);
if idx + 1 < raw.len() as u64 {
out.extend_from_slice(&raw[(idx + 1) as usize..raw.len()]);
}
out
}

#[test]
fn pike_perf_a_n_a_n_and_a_n_a_n_match_and_non_match_semantics() {
rt::testing::check(|| {
let ns: Vec<u64> = vec![1, 5, 8, 15, 16, 25, 30, 64, 70];
for &n in ns.iter() {
let exact: Str = pp_rep("a", n);
let short_b: Str = rt::text(&[&pp_rep("a", n - 1), &"b"]);
let dbl: Str = pp_rep("a", n * 2);
let over: Str = pp_rep("a", n * 2 + 1);
let embed: Str = rt::text(&[&"xx", &exact, &"yy", &dbl, &"zz"]);
let pats: Vec<Str> = vec![pp_opt_seq(n), pp_noncap_seq(n), pp_cap_seq(n)];
for pat in pats.iter() {
let m: Matcher = pp_compile_rt(pat)?;
assert!(m.matches(&exact));
assert!(m.matches(&dbl));
assert!(!m.matches(""));
assert!(!m.matches(&short_b));
assert!(!m.matches(&over));
assert!(is_match(&m, &exact));
assert!(!is_match(&m, &short_b));
assert!(matches!(find(&m, &exact), Some(Span { lo: 0, hi }) if hi == n));
assert!(matches!(find(&m, &dbl), Some(Span { lo: 0, hi }) if hi == n * 2));
assert!(matches!(find(&m, &over), Some(Span { lo: 0, hi }) if hi == n * 2));
assert!(matches!(find(&m, &short_b), None));
assert!(matches!(find_at(&m, &exact, 1), None));
assert!(matches!(find_at(&m, &over, 1), Some(Span { lo: 1, hi }) if hi == n * 2 + 1));
assert_eq!(&*pp_fmt_spans(&find_all(&m, &embed)), &*rt::text(&[&"2-", &(2 + n), &",", &(4 + n), &"-", &(4 + 3 * n)]));
let mut sc: Scratch = m.scratch();
let mut out: Vec<Span> = Vec::new();
m.find_all_bytes_into_scratch(embed.as_bytes(), &mut sc, &mut out);
assert_eq!(&*pp_fmt_spans(&out), &*rt::text(&[&"2-", &(2 + n), &",", &(4 + n), &"-", &(4 + 3 * n)]));
assert!(m.is_match_bytes_at_scratch(exact.as_bytes(), 0, &mut sc));
assert!(!m.is_match_bytes_at_scratch(short_b.as_bytes(), 0, &mut sc));
assert!(matches!(m.find_bytes_at_scratch(over.as_bytes(), 1, &mut sc), Some(Span { lo: 1, hi }) if hi == n * 2 + 1));
let vm: Pike = pike_from_parsed(&parse_runtime(pat)?)?;
let mut w: PikeWork = vm.work();
assert!(matches!(find_first_bytes(&vm, &mut w, exact.as_bytes(), 0), Some(Span { lo: 0, hi }) if hi == n));
assert!(matches!(find_first_bytes(&vm, &mut w, short_b.as_bytes(), 0), None));
assert_eq!(&*pp_fmt_spans(&find_all_first_bytes(&vm, &mut w, embed.as_bytes())), &*rt::text(&[&"2-", &(2 + n), &",", &(4 + n), &"-", &(4 + 3 * n)]));
}
}
Ok(())
});
}

#[test]
fn pike_perf_single_byte_countedrun_simd_boundaries_and_sparse_dual_probe_skip() {
rt::testing::check(|| {
let widths: Vec<u64> = vec![1, 2, 7, 8, 15, 16, 17, 25, 31, 32, 33, 48, 63, 64, 65, 100];
let pad_l: Str = pp_rep("x", 97);
let pad_r: Str = pp_rep("y", 41);
for &n in widths.iter() {
let pat: Str = if n >= 8 {
pp_opt_seq(n)
} else if n == 1 {
Str::lit("a+")
} else {
rt::text(&[&"a{", &n, &",16}"])
};
let m: Matcher = pp_compile_rt(&pat)?;
assert!(matches!(&m.prog.run, Some(CountedRun { min, single: 97, .. }) if *min == n));
if n == 1 {
assert!(matches!(&m.prog.run, Some(CountedRun { min, max, single: 97, .. }) if *min == 1 && *max == u64::MAX));
}
let run: Str = pp_rep("a", n);
assert!(matches!(find(&m, &run), Some(Span { lo: 0, hi }) if hi == n));
// Every single-byte corruption inside `0..n` breaks the match (including near-miss endpoints).
let mut probes: Vec<u64> = vec![0, n / 2, n - 1];
if n > 1 {
probes.push(1);
probes.push(n - 2);
}
if n > 16 {
probes.push(15);
probes.push(16);
probes.push(n - 16);
}
if n > 32 {
probes.push(31);
probes.push(32);
probes.push(n - 32);
}
for &idx in probes.iter() {
let bad: Vec<u8> = pp_replace_byte(&run, idx, b'b');
assert!(matches!(find_bytes(&m, &bad), None));
}
// Embedded after long sparse prefix + near-miss (`a` at both ends, `b` in middle).
if n >= 3 {
let near: Vec<u8> = pp_replace_byte(&run, n / 2, b'b');
let mut hay: Vec<u8> = Vec::new();
rt::push_bytes(&mut hay, pad_l.as_bytes());
hay.extend_from_slice(&near);
rt::push_bytes(&mut hay, pp_rep("z", 19).as_bytes());
rt::push_bytes(&mut hay, run.as_bytes());
rt::push_bytes(&mut hay, pad_r.as_bytes());
let want_lo: u64 = pad_l.len() as u64 + n + 19;
let want_hi: u64 = want_lo + n;
assert!(matches!(find_bytes(&m, &hay), Some(Span { lo, hi }) if lo == want_lo && hi == want_hi));
}
// Tail boundary just short of `need + 31` after a mismatch.
let tail_hay: Str = rt::text(&[&"z", &pp_rep("q", 35), &run, &"w"]);
assert!(matches!(find(&m, &tail_hay), Some(Span { lo: 36, hi }) if hi == 36 + n));
}
let mplus: Matcher = pp_compile_rt("a+")?;
assert!(matches!(&mplus.prog.run, Some(CountedRun { min: 1, max, single: 97, .. }) if *max == u64::MAX && matches!(find(&mplus, "aaaa"), Some(Span { lo: 0, hi: 4 }))));
// Verify capture-free `a?^25 a^25` lowers to `CountedRun` with single-byte tag `'a'`.
let m25: Matcher = pp_compile_rt(&pp_opt_seq(25))?;
assert!(matches!(m25.prog.run, Some(CountedRun { min: 25, max: 50, single: 97, .. })));
// Verify fixed literal `a*16` and raw byte `(?-u)\xff{16}` also match accurately.
let m16: Matcher = pp_compile_rt(&pp_rep("a", 16))?;
assert!(matches!(find(&m16, &rt::text(&[&pad_l, &pp_rep("a", 16), &pad_r])), Some(Span { lo: 97, hi: 113 })));
let mff: Matcher = Matcher::compile("\\xff{16}", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(mff.prog.run, Some(CountedRun { single: 255, .. })));
let mut raw: Vec<u8> = Vec::new();
for _i in 0u64..40 {
rt::push_byte(&mut raw, 0xfe);
}
for _i in 0u64..16 {
rt::push_byte(&mut raw, 0xff);
}
assert!(matches!(find_bytes(&mff, &raw), Some(Span { lo: 40, hi: 56 })));
// Capture-free non-single set uses `CountedRun` without single-byte tag (`single == 256`).
let mab: Matcher = pp_compile_rt(&rt::text(&[&pp_rep("[ab]?", 16), &pp_rep("[ab]", 16)]))?;
assert!(matches!(mab.prog.run, Some(CountedRun { min: 16, max: 32, single: 256, .. })));
assert!(matches!(find(&mab, &rt::text(&[&"zz", &pp_rep("ab", 10), &"zz"])), Some(Span { lo: 2, hi: 22 })));
Ok(())
});
}

#[test]
fn pike_perf_anchors_captures_empty_matches_and_epsilon_cycles() {
rt::testing::check(|| {
// Anchored single-set sequences must keep anchor semantics.
let ma: Matcher = pp_compile_rt(&rt::text(&[&"^", &pp_opt_seq(25)]))?;
assert!(!ma.matches("baaaaaaaaaaaaaaaaaaaaaaaaa"));
assert!(matches!(find(&ma, "baaaaaaaaaaaaaaaaaaaaaaaaa"), None));
assert!(matches!(find(&ma, &pp_rep("a", 25)), Some(Span { lo: 0, hi: 25 })));
let me: Matcher = pp_compile_rt(&rt::text(&[&pp_opt_seq(25), &"$"]))?;
assert!(matches!(find(&me, &rt::text(&[&pp_rep("a", 25), &"b"])), None));
assert!(matches!(find(&me, &rt::text(&[&"b", &pp_rep("a", 25)])), Some(Span { lo: 1, hi: 26 })));
// Overlapping leftmost-first captures.
let ov: Matcher = Matcher::compile("(a|ab)(c|bc)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let ovc: Vec<Captures> = ov.captures_all("abc");
assert_eq!(ovc.len() as u64, 1);
assert!(matches!(ovc[0].group(0), Some((0, 3))));
assert!(matches!(ovc[0].group(1), Some((0, 1))));
assert!(matches!(ovc[0].group(2), Some((1, 3))));
let c3: Matcher = Matcher::compile("(a?){3}(a{3})", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let c3_4: Vec<Captures> = c3.captures_all("aaaa");
assert!(matches!(c3_4[0].group(0), Some((0, 4))));
assert!(matches!(c3_4[0].group(1), Some((1, 1))));
assert!(matches!(c3_4[0].group(2), Some((1, 4))));
let c3_6: Vec<Captures> = c3.captures_all("aaaaaa");
assert!(matches!(c3_6[0].group(1), Some((2, 3))));
assert!(matches!(c3_6[0].group(2), Some((3, 6))));
let c64: Matcher = pp_compile_rt("((a?){64})(a{64})")?;
let c64_h: Str = rt::text(&[&"!aa", &pp_rep("a", 64)]);
let c64_m: Vec<Captures> = c64.captures_all(&c64_h);
assert!(matches!(c64_m[0].group(1), Some((1, 3))));
assert!(matches!(c64_m[0].group(2), Some((3, 3))));
assert!(matches!(c64_m[0].group(3), Some((3, 67))));
// Empty matches and adjacent-empty suppression.
let m_star: Matcher = Matcher::compile("a*", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(&*pp_fmt_spans(&find_all(&m_star, "aba")), "0-1,2-3");
assert_eq!(&*pp_fmt_spans(&find_all(&m_star, "")), "0-0");
// Alternation epsilon cycles and neighboring pathological patterns.
let cyc1: Matcher = Matcher::compile("(a*)*b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&cyc1, &rt::text(&[&pp_rep("a", 25), &"b"])), Some(Span { lo: 0, hi: 26 })));
assert!(matches!(find(&cyc1, &pp_rep("a", 25)), None));
let cyc2: Matcher = Matcher::compile("(a|)*", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&cyc2, "aa"), Some(Span { lo: 0, hi: 2 })));
let cyc3: Matcher = Matcher::compile("(|a)*", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&cyc3, "aa"), Some(Span { lo: 0, hi: 2 })));
let cyc3_vm: Pike = pike_unicode("(|a)*")?;
let mut cyc3_w: PikeWork = cyc3_vm.work();
assert!(matches!(find_first_bytes(&cyc3_vm, &mut cyc3_w, b"aa", 0), Some(Span { lo: 0, hi: 0 })));
let cyc4: Matcher = Matcher::compile("(a|aa)+b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&cyc4, &rt::text(&[&pp_rep("a", 25), &"b"])), Some(Span { lo: 0, hi: 26 })));
assert!(matches!(find(&cyc4, &pp_rep("a", 25)), None));
let nfa20: Matcher = pp_compile_rt("(a|b)*a(a|b){20}")?;
assert!(matches!(find(&nfa20, &pp_rep("a", 25)), Some(Span { lo: 0, hi: 25 })));
assert!(matches!(find(&nfa20, &rt::text(&[&pp_rep("b", 25)])), None));
Ok(())
});
}

#[test]
fn pike_perf_unicode_multiline_word_boundaries_scratch_reuse_and_budgets() {
rt::testing::check(|| {
let ml: Matcher = Matcher::compile("(?m)^a+$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert_eq!(&*pp_fmt_spans(&find_all(&ml, "aa\nbb\na\n")), "0-2,6-7");
let wb: Matcher = Matcher::compile(&rt::text(&[&"\\b", &pp_opt_seq(16), &"\\b"]), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(find(&wb, &rt::text(&[&" ", &pp_rep("a", 16), &" "])), Some(Span { lo: 1, hi: 17 })));
assert!(matches!(find(&wb, &rt::text(&[&"x", &pp_rep("a", 16), &"x"])), None));
// Unicode case-fold `k` includes U+212A (non-ASCII), so it must keep scalar matching.
let mk: Matcher = pp_compile_rt(&rt::text(&[&pp_rep("(?i)k", 16)]))?;
assert!(mk.matches(&rt::text(&[&pp_rep("kK", 7), &"KK"])));
// Mid-UTF-8-scalar `find_at` skips continuation bytes safely on ASCII single-byte runs.
let m16: Matcher = pp_compile_rt(&pp_opt_seq(16))?;
let u_hay: Str = rt::text(&[&"é", &pp_rep("a", 16)]);
assert!(matches!(find_at(&m16, &u_hay, 1), Some(Span { lo: 2, hi: 18 })));
// Reusable Scratch and PikeWork across alternating matchers (small and large).
let mut sc: Scratch = Scratch::new();
let mut out: Vec<Span> = Vec::new();
let m_pike: Matcher = pp_compile_rt("(a|b)*a(a|b){12}")?;
for _r in 0u64..8 {
out.clear();
m16.find_all_bytes_into_scratch(rt::text(&[&"x", &pp_rep("a", 16), &"y"]).as_bytes(), &mut sc, &mut out);
assert_eq!(&*pp_fmt_spans(&out), "1-17");
out.clear();
m_pike.find_all_bytes_into_scratch(pp_rep("a", 20).as_bytes(), &mut sc, &mut out);
assert_eq!(&*pp_fmt_spans(&out), "0-20");
out.clear();
ml.find_all_bytes_into_scratch(b"a\nb\naa", &mut sc, &mut out);
assert_eq!(&*pp_fmt_spans(&out), "0-1,4-6");
}
// ConstBounded budget still refuses giant patterns while Runtime accepts them.
let huge: Str = rt::text(&[&pp_rep("a?", 5000), &pp_rep("a", 5000)]);
let const_err: bool = match 'try_10: {
let _ = match Matcher::compile(&huge, CompileOptions { budget: BudgetMode::ConstBounded, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, };
assert!(const_err);
Ok(())
});
}

#[test]
fn pike_perf_run_skip_pair_boundaries_lanes_byte_extremes_captured_cutoff_and_single_lead() {
rt::testing::check(|| {
// Exact `starts` boundaries for `run_skip_pair` (`need = 4`, `d.len = starts + 3`).
let s31: Vec<u8> = vec![b'x'; 34];
assert_eq!(run_skip_pair(b'a', &s31[..s31.len()], 0, 4), 0);
let mut s32: Vec<u8> = vec![b'x'; 35];
assert_eq!(run_skip_pair(b'a', &s32[..s32.len()], 0, 4), 32);
s32[31] = b'a';
s32[34] = b'a';
assert_eq!(run_skip_pair(b'a', &s32[..s32.len()], 0, 4), 31);
let mut s127: Vec<u8> = vec![b'x'; 130];
assert_eq!(run_skip_pair(b'a', &s127[..s127.len()], 0, 4), 96);
s127[126] = b'a';
s127[129] = b'a';
assert_eq!(run_skip_pair(b'a', &s127[..s127.len()], 0, 4), 96);
let mut s127b: Vec<u8> = vec![b'x'; 130];
s127b[95] = b'a';
s127b[98] = b'a';
assert_eq!(run_skip_pair(b'a', &s127b[..s127b.len()], 0, 4), 95);
let mut s128: Vec<u8> = vec![b'x'; 131];
assert_eq!(run_skip_pair(b'a', &s128[..s128.len()], 0, 4), 128);
s128[127] = b'a';
s128[130] = b'a';
assert_eq!(run_skip_pair(b'a', &s128[..s128.len()], 0, 4), 127);
// Gate fires on `s1` decoys while `s2` misses across all four SIMD lanes.
let mut decoys: Vec<u8> = vec![b'x'; 260];
for &pos in [5u64, 40u64, 70u64, 110u64].iter() {
decoys[pos as usize] = b'a';
}
assert_eq!(run_skip_pair(b'a', &decoys[..decoys.len()], 0, 5), 256);
decoys[140] = b'a';
decoys[144] = b'a';
assert_eq!(run_skip_pair(b'a', &decoys[..decoys.len()], 0, 5), 140);
// Exercises `c0..c3` lanes with `s1`-only decoys ahead of the true pair.
let positions: Vec<u64> = vec![0, 17, 31, 32, 45, 63, 64, 81, 95, 96, 113, 127];
for &pos in positions.iter() {
let mut lanes: Vec<u8> = vec![b'x'; 163];
if pos >= 10 {
lanes[2] = b'a';
}
if pos >= 70 {
lanes[38] = b'a';
}
lanes[pos as usize] = b'a';
lanes[(pos + 3) as usize] = b'a';
assert_eq!(run_skip_pair(b'a', &lanes[..lanes.len()], 0, 4), pos);
}
let mut from7: Vec<u8> = vec![b'x'; 163];
from7[0] = b'a';
from7[3] = b'a';
from7[77] = b'a';
from7[80] = b'a';
assert_eq!(run_skip_pair(b'a', &from7[..from7.len()], 7, 4), 77);
// Byte extremes across `run_skip_pair`, `CountedRun` tagging, and `find_bytes`.
for (ch, fill, pat) in [(0u8, 1u8, Str::lit("\\x00{16}")), (127u8, 126u8, Str::lit("\\x7f{16}")), (128u8, 129u8, Str::lit("\\x80{16}")), (255u8, 254u8, Str::lit("\\xff{16}"))].iter() {
let mut skip: Vec<u8> = vec![*fill; 163];
skip[100] = *ch;
skip[103] = *ch;
assert_eq!(run_skip_pair(*ch, &skip[..skip.len()], 0, 4), 100);
let mx: Matcher = Matcher::compile(pat, CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(matches!(&mx.prog.run, Some(CountedRun { single, .. }) if *single == *ch as u16));
let mut raw: Vec<u8> = vec![*fill; 60];
for i in 40u64..56 {
raw[i as usize] = *ch;
}
assert!(matches!(find_bytes(&mx, &raw[..raw.len()]), Some(Span { lo: 40, hi: 56 })));
}
// Captured variable-length sequence lowers to `CountedRun` and keeps exact group spans.
let c25: Matcher = pp_compile_rt("(a?){25}(a{25})")?;
assert!(matches!(c25.prog.run, Some(CountedRun { min: 25, max: 50, single: 97, .. })));
let c25_25: Vec<Captures> = c25.captures_all(&rt::text(&[&"!", &pp_rep("a", 25), &"!"]));
assert_eq!(c25_25.len() as u64, 1);
assert!(matches!(c25_25[0].group(1), Some((1, 1))) && matches!(c25_25[0].group(2), Some((1, 26))));
let c25_49: Vec<Captures> = c25.captures_all(&rt::text(&[&"!", &pp_rep("a", 49), &"!"]));
assert_eq!(c25_49.len() as u64, 1);
assert!(matches!(c25_49[0].group(1), Some((25, 25))) && matches!(c25_49[0].group(2), Some((25, 50))));
let c25_50: Vec<Captures> = c25.captures_all(&rt::text(&[&"!", &pp_rep("a", 50), &"!"]));
assert_eq!(c25_50.len() as u64, 1);
assert!(matches!(c25_50[0].group(1), Some((25, 26))) && matches!(c25_50[0].group(2), Some((26, 51))));
// Unbounded `max == u64.MAX` with `required >= 8` lowers; `required < 8` stays on the DFA/PikeVM.
let mu8: Matcher = pp_compile_rt("a*a{8}")?;
assert!(matches!(&mu8.prog.run, Some(CountedRun { min: 8, max, single: 97, .. }) if *max == u64::MAX));
let mu7: Matcher = pp_compile_rt("a*a{7}")?;
assert!(matches!(mu7.prog.run, None));
// Cached `single_lead` avoids rescanning `fwd.direct` on every `find_all`.
let opts_u: CompileOptions = CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default };
let opts_a: CompileOptions = CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default };
let mut m_tag: Matcher = Matcher::compile("<[^>]{1,20}>", opts_u)?;
assert!(matches!(m_tag.single_lead, SingleLead::Exact(60)));
let m_fold: Matcher = Matcher::compile("[aA][^>]{1,20}>", opts_u)?;
assert!(matches!(m_fold.lead, LeadSkip::None) && matches!(m_fold.single_lead, SingleLead::Fold(97)));
let mut fold_out: Vec<Span> = Vec::new();
m_fold.find_all_bytes_into(b"x a1> A2> b3>", &mut fold_out);
assert_eq!(&*pp_fmt_spans(&fold_out), "2-5,6-9");
let m_fold_skip: Matcher = Matcher::compile("[aA][0-9]+", opts_a)?;
assert!(matches!(m_fold_skip.lead, LeadSkip::Fold { full: false, .. }) && matches!(m_fold_skip.single_lead, SingleLead::None));
let m_ab: Matcher = Matcher::compile("[ab][0-9]+", opts_a)?;
assert!(matches!(m_ab.single_lead, SingleLead::None));
let m_hash: Matcher = Matcher::compile("#[0-9a-fA-F]{6}", opts_u)?;
assert!(matches!(m_hash.single_lead, SingleLead::Exact(35)));
let m_anch: Matcher = Matcher::compile("^<[a-z]+>", opts_u)?;
assert!(matches!(m_anch.single_lead, SingleLead::None));
// Dead DFA yields `SingleLead.Empty`; `find_all_lead_byte_into` bails with `d.len + 1`.
let mut dead_fwd: Dfa = match_no_dfa();
dead_fwd.direct = vec![DDEAD_ENTRY; 512];
dead_fwd.accepts = vec![0; 2];
let dead_next: Vec<u16> = vec![0; m_tag.next.len()];
let empty_lead: SingleLead = match_single_lead(&m_tag.alphabet, &dead_fwd, &m_tag.accepts, &m_tag.inv, &dead_next, m_tag.stride, m_tag.word_start, m_tag.has_uni_nwb);
assert!(matches!(empty_lead, SingleLead::Empty));
m_tag.single_lead = SingleLead::Empty;
let abc: &[u8] = b"abc";
let mut empty_out: Vec<Span> = Vec::new();
assert_eq!(find_all_lead_byte_into(&m_tag, abc, &mut empty_out), 4);
assert_eq!(empty_out.len() as u64, 0);
Ok(())
});
}

pub(crate) fn pp_assert_onepass_parity(pat: &str, hay: &str) -> Result<(), Refused> {
let p: Pike = pike_unicode(pat)?;
let nslots: u64 = (p.prog.captures + 1) * 2;
let mut w: PikeWork = p.work();
let want: bool = pike_exec(&p.prog, &p.alphabet, &mut w, hay.as_bytes(), 0, nslots, None, true, false);
let mut slots: [u64; 16] = [PIKE_UNSET; 16];
if pike_try_onepass_slots(&p.prog, &p.alphabet, hay.as_bytes(), 0, nslots, &mut slots) {
assert!(want);
for s in 0u64..nslots {
assert_eq!(slots[s as usize], w.best_slots[s as usize]);
}
}
if p.prog.anchored {
let mut w2: PikeWork = pike_work_empty();
let got: Option<Captures> = captures(&p, &mut w2, hay);
if want {
let Some(c) = &got else {
assert!(false);
return Ok(());
};
for s in 0u64..nslots {
assert_eq!(cap_slot(c, s), w.best_slots[s as usize]);
}
assert!(matches!(find_first_bytes(&p, &mut w2, hay.as_bytes(), 0), Some(Span { lo, hi }) if lo == w.best_slots[0] && hi == w.best_slots[1]));
} else {
assert!(matches!(got, None));
assert!(matches!(find_first_bytes(&p, &mut w2, hay.as_bytes(), 0), None));
}
};
Ok(())
}

#[test]
fn pike_perf_savenode_compaction_raw_byte_captures_and_200_group_alternation() {
rt::testing::check(|| {
let pa: Pike = pike_unicode("(a)*")?;
assert!(matches!(pa.prog.run, None));
let mut wa: PikeWork = pa.work();
let a10k: Str = pp_rep("a", 10000);
assert!(pike_exec(&pa.prog, &pa.alphabet, &mut wa, a10k.as_bytes(), 0, 4, None, false, false));
assert!(wa.scratch.len() >= 4);
assert!(wa.best_slots[0] == 0 && wa.best_slots[1] == 10000);
assert!(wa.best_slots[2] == 9999 && wa.best_slots[3] == 10000);
// Warm reuse across compaction (and a subsequent smaller search) performs zero heap allocations.
let a5k_warm: Str = pp_rep("a", 5000);
let alloc0: u64 = heap_allocs();
let c_warm: Option<Captures> = captures(&pa, &mut wa, &a10k);
let c_small: Option<Captures> = captures(&pa, &mut wa, &a5k_warm);
assert_eq!(heap_allocs(), alloc0);
assert!(matches!(&c_warm, Some(cw) if matches!(cw.group(1), Some((9999, 10000)))));
assert!(matches!(&c_small, Some(cs0) if matches!(cs0.group(1), Some((4999, 5000)))));
// Shared prefix stays shared during compaction (never expands past `n` or below `save_limit`).
let sp_pat: Str = rt::text(&[&"^", &pp_rep("()", 200), &"a*(a)[ab]{300}"]);
let psp: Pike = pike_from_parsed(&parse_runtime(&sp_pat)?)?;
let mut wsp: PikeWork = psp.work();
let sp_hay: Str = rt::text(&[&a5k_warm, &pp_rep("b", 300)]);
assert!(pike_exec(&psp.prog, &psp.alphabet, &mut wsp, sp_hay.as_bytes(), 0, (psp.prog.captures + 1) * 2, None, false, false));
assert!(wsp.gc_mark.len() as u64 >= PIKE_SAVE_INIT_LIMIT);
assert!((wsp.saves.len() as u64) < PIKE_SAVE_INIT_LIMIT && wsp.save_limit == PIKE_SAVE_INIT_LIMIT);
let csp: Captures = pike_pack_captures(&psp.prog, &wsp, (psp.prog.captures + 1) * 2);
assert!(matches!(csp.group(0), Some((0, 5300))) && matches!(csp.group(1), Some((0, 0))));
assert!(matches!(csp.group(200), Some((0, 0))) && matches!(csp.group(201), Some((4999, 5000))));
// `save_limit` reserves two byte-step closures below `PIKE_CAP_NONE`, stays monotonic, and is `> kept`.
let cmax: u64 = PIKE_CAP_NONE as u64;
for &nops in [0u64, 65541u64, PIKE_RUNTIME_MAX_OPS].iter() {
let smax: u64 = cmax - 2 * (nops + 1);
assert_eq!(pike_step_save_reserve(nops), 2 * (nops + 1));
let pts: [u64; 9] = [0, 2048, 2049, smax / 4, smax / 4 + 1, smax - 1, smax, cmax - 1, cmax];
let mut prev_lim: u64 = 0;
for &k in pts.iter() {
let lim: u64 = pike_next_save_limit(k, nops);
assert!(lim > k && lim >= prev_lim);
if k < smax {
assert!(lim <= smax);
}
prev_lim = lim;
}
assert_eq!(pike_next_save_limit(0, nops), PIKE_SAVE_INIT_LIMIT);
assert!(pike_next_save_limit(1073741821, nops) <= smax);
assert_eq!(pike_next_save_limit(cmax, nops), cmax + 1);
}
// The `byte_empty_wb` interior probe runs a second closure before `pike_finish_step`:
// a nullable byte-empty-boundary pattern can emit more than `nops + 1` saves in one step.
let pbed: Pike = pike_from_parsed(&parse_runtime(&rt::text(&[&pp_rep("()", 20), &"(?:[^a]|(?-u:\\B))"]))?)?;
let mut wbed: PikeWork = pbed.work();
let bed_hay: [u8; 3] = [b'a', 0xc3, 0xa9];
assert!(pike_exec(&pbed.prog, &pbed.alphabet, &mut wbed, &bed_hay, 0, (pbed.prog.captures + 1) * 2, None, false, false));
let bed_nops: u64 = pbed.prog.ops.len() as u64;
assert!(wbed.saves.len() as u64 > bed_nops + 1 && (wbed.saves.len() as u64) <= 2 * (bed_nops + 1));
let pab: Pike = pike_unicode("((a)|(b))*")?;
let mut wab: PikeWork = pab.work();
let ab10k: Str = pp_rep("ab", 5000);
let Some(cab) = captures(&pab, &mut wab, &ab10k) else {
assert!(false);
return Ok(());
};
assert!(matches!(cab.group(0), Some((0, 10000))) && matches!(cab.group(1), Some((9999, 10000))));
assert!(matches!(cab.group(2), Some((9998, 9999))) && matches!(cab.group(3), Some((9999, 10000))));
// Shared prefix `(x)`: early `best_cap` survives >9,000 saves on a failing higher-priority branch,
// and is replaced when the higher-priority branch succeeds.
let psh: Pike = pike_unicode("^(x)(?:(a)+z|(a)b?)")?;
let mut wsh: PikeWork = psh.work();
let a5k: Str = pp_rep("a", 5000);
assert!(pike_exec(&psh.prog, &psh.alphabet, &mut wsh, rt::text(&[&"x", &a5k, &"y"]).as_bytes(), 0, 8, None, false, false));
assert!(wsh.scratch.len() >= 8);
for s in 0u64..8 {
assert_eq!(wsh.scratch[s as usize], PIKE_UNSET);
}
let cf: Captures = pike_pack_captures(&psh.prog, &wsh, 8);
assert!(matches!(cf.group(0), Some((0, 2))) && matches!(cf.group(1), Some((0, 1))));
assert!(matches!(cf.group(2), None) && matches!(cf.group(3), Some((1, 2))));
assert!(pike_exec(&psh.prog, &psh.alphabet, &mut wsh, rt::text(&[&"x", &a5k, &"z"]).as_bytes(), 0, 8, None, false, false));
let cs: Captures = pike_pack_captures(&psh.prog, &wsh, 8);
assert!(matches!(cs.group(0), Some((0, 5002))) && matches!(cs.group(1), Some((0, 1))));
assert!(matches!(cs.group(2), Some((5000, 5001))) && matches!(cs.group(3), None));
// Raw-byte mode and >64-class Unicode pattern with captures.
let praw: Pike = pike_from_parsed(&parse_runtime_bytes("(?-u)(\\w+)\\xff(.)")?)?;
assert!(praw.prog.raw_bytes);
let mut wraw: PikeWork = praw.work();
let Some(cr) = captures_bytes(&praw, &mut wraw, b"  hi\xff!z", 0) else {
assert!(false);
return Ok(());
};
assert!(matches!(cr.group(0), Some((2, 6))) && matches!(cr.group(1), Some((2, 4))) && matches!(cr.group(2), Some((5, 6))));
let seq: Str = Str::lit("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!@#%-_=:");
let pbig: Pike = pike_unicode(&rt::text(&[&"(", &seq, &")(é)"]))?;
assert!(pbig.prog.raw_bytes);
let mut wbig: PikeWork = pbig.work();
let Some(cb) = captures(&pbig, &mut wbig, &rt::text(&[&"x", &seq, &"éy"])) else {
assert!(false);
return Ok(());
};
assert!(matches!(cb.group(1), Some((1, 71))) && matches!(cb.group(2), Some((71, 73))));
// 200-group alternation (nslots = 402).
let mut alt: Str = Str::new();
for i in 0u64..200 {
if i > 0 {
alt.push_str("|");
}
alt.push_str(&rt::text(&[&"(k", &i, &"x)"]));
}
let p200: Pike = pike_from_parsed(&parse_runtime(&alt)?)?;
let mut w200: PikeWork = pike_work_empty();
let Some(c200) = captures(&p200, &mut w200, "zz k173x yy") else {
assert!(false);
return Ok(());
};
assert!(c200.len() == 201 && matches!(c200.group(0), Some((3, 8))));
assert!(matches!(c200.group(174), Some((3, 8))) && matches!(c200.group(1), None) && matches!(c200.group(200), None));
Ok(())
});
}

#[test]
fn pike_perf_speculative_onepass_parity_with_pike_exec() {
rt::testing::check(|| {
let log_pat: Str = Str::lit("^(\\S+) - - \\[(.*?)\\] \"(.*?)\" (\\d+) (\\d+)$");
let log_p: Pike = pike_unicode(&log_pat)?;
let mut log_slots: [u64; 16] = [PIKE_UNSET; 16];
let log_utf8: Str = Str::lit("10.0.0.1 - - [25/Dec/2026:01:02:03] \"GET /café/日本 HTTP/1.1\" 200 1234");
assert!(pike_try_onepass_slots(&log_p.prog, &log_p.alphabet, log_utf8.as_bytes(), 0, 12, &mut log_slots));
let log_hays: Vec<Str> = vec![Str::lit("127.0.0.1 - - [01/Jan/2026] \"GET /index.html\" 200 42"), log_utf8, Str::lit("127.0.0.1 - - [fake] [real] \"GET /a\" 200 9"), Str::lit("127.0.0.1 - - [01/Jan/2026] \"GET /a\" nope 9")];
for h in log_hays.iter() {
pp_assert_onepass_parity(&log_pat, h)?;
}
let md_pat: Str = Str::lit("^([^/]+?) - ([^/]+?) \\[([a-z0-9]+)\\]\\.md$");
pp_assert_onepass_parity(&md_pat, "Weekly summary - Alice Bob [ab12].md")?;
pp_assert_onepass_parity(&md_pat, "a - b - c [x9].md")?;
pp_assert_onepass_parity(&md_pat, "no/slash - b [x9].md")?;
let q_pat: Str = Str::lit("\"(.*?)\" (\\d+)");
for &h in ["\"hi\" 42", "\"a\" \"b\" 7", "\"x\" nope"].iter() {
pp_assert_onepass_parity(&q_pat, h)?;
}
for &pat in ["(a??)(a)", "(a?)(a)", "(a|ab)", "(ab|a)"].iter() {
for &h in ["", "a", "aa", "ab"].iter() {
pp_assert_onepass_parity(pat, h)?;
}
}
for &pat in ["(|a)*", "(a*)*", "(?:b*a?|(a*))+", "(a|)*b"].iter() {
for &h in ["", "a", "aa", "b", "ab"].iter() {
pp_assert_onepass_parity(pat, h)?;
}
}
for &h in ["hello world", "café!", " ! "].iter() {
pp_assert_onepass_parity("\\b(\\w+?)\\b", h)?;
}
for &h in ["aaab", "aaac", "ab"].iter() {
pp_assert_onepass_parity("a+?(?!b)", h)?;
}
let pg: Pike = pike_unicode("^.*needle")?;
let mut g_slots: [u64; 16] = [PIKE_UNSET; 16];
assert!(!pike_try_onepass_slots(&pg.prog, &pg.alphabet, b"xxneedle", 0, 2, &mut g_slots));
pp_assert_onepass_parity("^.*needle", "xxneedle")?;
Ok(())
});
}

/// Direct `pike_exec` span (nslots = 2) bypassing onepass, DFA pre-scan, and unanchored windows.
pub(crate) fn pp_exec_span(prog: &PikeProg, alpha: &Alphabet, d: &[u8]) -> Option<Span> {
let mut w: PikeWork = pike_work_for(prog);
if !pike_exec(prog, alpha, &mut w, d, 0, 2, None, false, false) {
return None;
}
Some(Span { lo: w.best_slots[0], hi: w.best_slots[1] })
}

#[test]
fn pike_perf_anchored_dotstar_accel_miss_break_and_skip_gates() {
rt::testing::check(|| {
// Anchored ak 2/3 misses stop on the first accel visit instead of stepping the whole haystack.
let p2: Pike = pike_unicode("^a.*?Z")?;
let p3: Pike = pike_unicode("^(?s)a.*?Z")?;
assert!(p2.prog.accel_kind == 2 && p3.prog.accel_kind == 3);
let big: Str = rt::text(&[&"a", &pp_rep("b", 2047)]);
let mut w2: PikeWork = p2.work();
assert!(matches!(find_first_bytes(&p2, &mut w2, big.as_bytes(), 0), None) && w2.gen_ < 16);
let mut w3: PikeWork = p3.work();
assert!(matches!(find_first_bytes(&p3, &mut w3, big.as_bytes(), 0), None) && w3.gen_ < 16);
let nlmiss: Str = rt::text(&[&"a", &pp_rep("b", 1024), &"\nZ"]);
let mut wn: PikeWork = p2.work();
assert!(matches!(find_first_bytes(&p2, &mut wn, nlmiss.as_bytes(), 0), None) && wn.gen_ < 16);
// nslots = 0 still breaks early on a miss and matches a valid scalar prefix.
let mut w0: PikeWork = p2.work();
assert!(!pike_exec(&p2.prog, &p2.alphabet, &mut w0, big.as_bytes(), 0, 0, None, false, false) && w0.gen_ < 16);
assert!(pike_exec(&p2.prog, &p2.alphabet, &mut w0, b"a\xc3\xa9Z", 0, 0, None, false, false));
// Drive short inputs straight through pike_exec_kind's ak 2/3 branch (no onepass, DFA, or window).
let m_nl: Matcher = Matcher::compile("^a.*?\\n", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_xny: Matcher = Matcher::compile("^a.*?x\\ny", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m2: Matcher = Matcher::compile("^a.*?Z", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m3: Matcher = Matcher::compile("^(?s)a.*?Z", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_alt: Matcher = Matcher::compile("a.*?Z|b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_nl.prog.accel_kind == 2 && m_xny.prog.accel_kind == 2 && m2.prog.accel_kind == 2);
assert!(m3.prog.accel_kind == 3 && m_alt.prog.accel_kind == 2 && !m_alt.anchored);
assert!(matches!(pp_exec_span(&m_nl.prog, &m_nl.alphabet, b"abc\n"), Some(Span { lo: 0, hi: 4 })));
assert!(matches!(pp_exec_span(&m_nl.prog, &m_nl.alphabet, b"abc"), None));
assert!(matches!(pp_exec_span(&m_xny.prog, &m_xny.alphabet, b"ax\ny"), Some(Span { lo: 0, hi: 4 })));
assert!(matches!(pp_exec_span(&m_xny.prog, &m_xny.alphabet, b"a\nx\ny"), None));
assert!(matches!(pp_exec_span(&m2.prog, &m2.alphabet, b"a\xc3\xa9Z"), Some(Span { lo: 0, hi: 4 })));
assert!(matches!(pp_exec_span(&m2.prog, &m2.alphabet, b"a\xffZ"), None));
assert!(matches!(pp_exec_span(&m3.prog, &m3.alphabet, b"a\n\xc3\xa9Z"), Some(Span { lo: 0, hi: 5 })));
assert!(matches!(pp_exec_span(&m_alt.prog, &m_alt.alphabet, b"axxxb"), Some(Span { lo: 4, hi: 5 })));
assert!(matches!(pp_exec_span(&m_alt.prog, &m_alt.alphabet, b"a\nZb"), Some(Span { lo: 3, hi: 4 })));
// Skip gate: ak 2/3 fire only with nslots <= 2 on long haystacks, while ak >= 4 works for any nslots.
assert!(!pike_accel_active(&m2.prog, 512, 0, MatchKind::LeftmostFirst));
assert!(pike_accel_active(&m2.prog, 513, 0, MatchKind::LeftmostFirst));
assert!(pike_accel_active(&m2.prog, 513, 2, MatchKind::LeftmostFirst));
assert!(!pike_accel_active(&m2.prog, 513, 4, MatchKind::LeftmostFirst));
assert!(!pike_accel_active(&m2.prog, 513, 0, MatchKind::LeftmostLongest));
assert!(!lazy_skip_anc_dfa(&m2, 512, 0, MatchKind::LeftmostFirst));
assert!(lazy_skip_anc_dfa(&m2, 513, 0, MatchKind::LeftmostFirst));
let m_long: Matcher = Matcher::compile("^a.*?Z", CompileOptions { longest: true, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, dialect: Dialect::Default })?;
assert!(m_long.longest && m_long.prog.longest && !lazy_skip_anc_dfa(&m_long, 513, 0, MatchKind::LeftmostFirst));
let lh: Str = rt::text(&[&"a", &pp_rep("b", 600), &"ZZ"]);
assert!(matches!(find_bytes(&m_long, lh.as_bytes()), Some(Span { lo: 0, hi: 603 })));
assert!(is_match_bytes(&m_long, lh.as_bytes()) && !is_match_bytes(&m_long, rt::text(&[&"a", &pp_rep("b", 600)]).as_bytes()));
let m_cap: Matcher = Matcher::compile("^(a).*?Z", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_cap.prog.accel_kind == 2 && m_cap.prog.captures == 1);
assert!(!lazy_skip_anc_dfa(&m_cap, 513, 4, MatchKind::LeftmostFirst));
let cc: Option<Captures> = m_cap.captures(&rt::text(&[&"a", &pp_rep("b", 600), &"Z"]));
assert!(matches!(&cc, Some(c) if matches!(c.group(0), Some((0, 602))) && matches!(c.group(1), Some((0, 1)))));
assert!(matches!(m_cap.captures(&rt::text(&[&"a", &pp_rep("b", 600)])), None));
let m_ak6: Matcher = Matcher::compile("^a.*?Z[0-9]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_ak6.prog.accel_kind == 6 && pike_accel_active(&m_ak6.prog, 513, 4, MatchKind::LeftmostFirst));
assert!(!pike_accel_active(&m_ak6.prog, 513, 4, MatchKind::LeftmostLongest));
// pike_prev_pair equals (pike_prev_cls, pike_prev_dl), and 'c' and stray 0x80 take distinct classes.
let alpha = &pike_unicode("c")?.alphabet;
let alpha_ill = &pike_from_parsed(&parse_runtime_lossy("c")?)?.alphabet;
assert!(!alpha.raw_ill && alpha_ill.raw_ill);
let ab: &[u8] = b"ab";
let c3a9: &[u8] = b"\xc3\xa9";
let abc80: &[u8] = b"abc\x80";
let (p0c, p0d) = pike_prev_pair(alpha, ab, 0);
assert!(p0c == PIKE_CLS_NONE && p0d == PIKE_CLS_NONE);
let (p1c, p1d) = pike_prev_pair(alpha, ab, 1);
assert!(p1c == pike_prev_cls(alpha, ab, 1) && p1d == pike_prev_dl(alpha, ab, 1) && p1c != PIKE_CLS_NONE);
for &pos in [1u64, 2u64].iter() {
let (ac, ad) = pike_prev_pair(alpha, c3a9, pos);
assert!(ac == pike_prev_cls(alpha, c3a9, pos) && ad == pike_prev_dl(alpha, c3a9, pos));
}
let (mc, md) = pike_prev_pair(alpha, c3a9, 1);
assert!(mc == PIKE_CLS_NONE && md == PIKE_CLS_NONE);
let (mc2, md2) = pike_prev_pair(alpha, c3a9, 2);
assert!(mc2 != PIKE_CLS_NONE && md2 == mc2);
let (imc, imd) = pike_prev_pair(alpha_ill, c3a9, 1);
assert!(imc == PIKE_CLS_NONE && imd == PIKE_CLS_NONE);
let (xc, xd) = pike_prev_pair(alpha, abc80, 4);
assert!(xc == PIKE_CLS_NONE && xd == pike_prev_dl(alpha, abc80, 4) && xd != PIKE_CLS_NONE);
let (ic, id) = pike_prev_pair(alpha_ill, abc80, 4);
assert!(ic == id && ic == pike_prev_cls(alpha_ill, abc80, 4) && ic != PIKE_CLS_NONE);
let cch: u8 = b'c';
assert!(ic != alpha_ill.ascii[cch as u64 as usize] as u64);
Ok(())
});
}
