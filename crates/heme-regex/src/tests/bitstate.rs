//! `pkg/regex/bitstate_tests.blood`.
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
#[allow(unused_imports)]
use crate::tests_word_boundary::*;

pub(crate) fn capture_no_alloc(m: &Matcher, hay: &str) -> Option<Captures> {
let _budget = AllocBudget::new(0);
m.captures(hay)
}

pub(crate) fn bitstate_ok(prog: &PikeProg, alpha: &Alphabet, d: &[u8], span: Span, bound: BitBound) -> bool {
let mut slots: [u64; 16] = [PIKE_UNSET; 16];
pike_bitstate_slots(prog, alpha, d, span, bound, (prog.captures + 1) * 2, &mut slots)
}

pub(crate) fn assert_captures_parity(m: &Matcher, hay: &str) {
let got: Vec<Captures> = m.captures_all(hay);
let want: Vec<Captures> = pike_captures_all_bytes(m, hay.as_bytes());
assert_eq!(got.len() as u64, want.len() as u64);
for i in 0..got.len() as u64 {
assert_eq!(got[i as usize].len(), want[i as usize].len());
for g in 0..got[i as usize].len() {
assert!(got[i as usize].group(g) == want[i as usize].group(g));
}
}
}

#[test]
fn captures_all_matches_pikevm_across_greedy_lazy_alternation_boundary_and_utf_8_cases() {
rt::testing::check(|| {
let log_line: Str = Str::lit("2026-12-26 12:34:56 INFO user12345@mail.example.com /var/log/app/service_12345/worker.tar.gz host12345.prod.example.com\n");
for &pat in ["(/[a-zA-Z0-9_/-]+)/([a-zA-Z0-9_.-]+)", "([a-zA-Z0-9._%+-]+)@([a-zA-Z0-9.-]+\\.[a-zA-Z]{2,})", "([a-zA-Z0-9._-]+)\\.(tar\\.gz|zip|blood)", "([a-z0-9.-]+)\\.(com|org|net)", "([0-9]{4}-[0-9]{2}-[0-9]{2}) ([0-9]{2}:[0-9]{2}:[0-9]{2}) ([A-Z]+)", "(user|user12345)@([a-z.]+)"].iter() {
let m = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!m.use_pike);
assert_captures_parity(&m, &log_line);
}
// DFA-backed rows (`!m.use_pike`) routed through `prelocate_capture_one`.
let cases = [(Str::lit("(a|ab)"), Str::lit("ab aba abab")), (Str::lit("(a|ab|b)"), Str::lit("ab")), (Str::lit("([a-z.]+)\\.(com|company)"), Str::lit("foo.company bar.com.company")), (Str::lit("([a-z.]+)\\.(tar|tar\\.gz)"), Str::lit("x.tar.gz y.tar")), (Str::lit("([a-z.]+)\\.(tar\\.gz|tar)"), Str::lit("x.tar.gz y.tar")), (Str::lit("ab([a-z/]+)/([a-z]+)"), Str::lit("aab/c/d")), (Str::lit("(|a)*"), Str::lit("aa")), (Str::lit("(|a)*b"), Str::lit("ab")), (Str::lit("(a*)+"), Str::lit("aa")), (Str::lit("((a*)a)*"), Str::lit("aaa")), (Str::lit("((a?)(b?))*"), Str::lit("aba")), (Str::lit("(a(b)?)*"), Str::lit("aba")), (Str::lit("((a)|(b))*"), Str::lit("abab")), (Str::lit("(((((((a*)))))))a"), Str::lit("aaa")), (Str::lit("(/([a-z]+/)*)([a-z0-9_.-]+)"), Str::lit("/var/log/service_1/worker.tar.gz")), (Str::lit("\\b([a-z0-9.-]+)\\.(com|org)\\b"), Str::lit("x a.b.com c.org! d.comx")), (Str::lit("\\B([a-z]+)\\B"), Str::lit("abcd a ab")), (Str::lit("^([a/]+)/([a]+)$"), Str::lit("/a/a/a")), (Str::lit("\\A([a/]+)/([a]+)\\z"), Str::lit("/a/a/a")), (Str::lit("(a+)(?!b)"), Str::lit("aab")), (Str::lit("(a+)(?!b)"), Str::lit("aaab aaac")), (Str::lit("(/[\\p{L}0-9_/-]+)/([\\p{L}0-9_.-]+)"), Str::lit("café /données/résumé_1/f.tar.gz 日本")), (Str::lit("([aé]+)é"), Str::lit("aéé éé")), (Str::lit("(a*)"), Str::lit("aébc ")), (Str::lit("(?-u:\\B)(a*)"), Str::lit("aéa")), (Str::lit("(a)(b)(c)(d)(e)(f)(g)(h)(i)"), Str::lit("abcdefghi")), (Str::lit("([a-z]+)([a0])"), Str::lit("abc0 abca"))];
for (pat, hay) in cases.iter() {
let m = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!m.use_pike);
assert_captures_parity(&m, hay);
}
// Lazy and multiline rows stay on `m.use_pike` (bypassing `pike_bitstate_slots` in `captures_all`).
let pike_cases = [(Str::lit("(/[a-z/]+?)/([a-z.]+)"), Str::lit("/var/log/app/x.gz")), (Str::lit("(a??)(a)"), Str::lit("aaa")), (Str::lit("(a*?)a"), Str::lit("aaa")), (Str::lit("(?m)^([a-z/]+)/([a-z]+)$"), Str::lit("/a/b/c\n/d/e\n")), (Str::lit("(?mR)^([a-z]+)$"), Str::lit("ab\r\ncd\r\n"))];
for (pat, hay) in pike_cases.iter() {
let m = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m.use_pike);
assert_captures_parity(&m, hay);
}
assert_captures_parity(&Matcher::compile("([a-z.]+)\\.(com|org)", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "a.b.com xa.com.org y.comz");
let ml = Matcher::compile("a|ab", CompileOptions { longest: true, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, dialect: Dialect::Default })?;
assert_captures_parity(&ml, "ab");
assert!(matches!(ml.captures_all("ab")[0].group(0), Some((0, 2))));
assert_captures_parity(&Matcher::compile("([a-z/]+)/([a-z]+)", CompileOptions { unicode: false, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?, "/a/b/c");
assert_captures_parity(&Matcher::compile("([a/]+)/([a]+)", CompileOptions { dialect: Dialect::PosixEre, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false })?, "/a/a/a");
let mn = Matcher::compile("(?P<dir>/[a-z/]+)/(?P<base>[a-z.]+)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let Some(cn) = mn.captures_at("xx /a/b/c.d", 2) else {
assert!(false);
return Ok(());
};
assert!(matches!(cn.named("dir"), Some((3, 7))));
assert!(matches!(cn.named("base"), Some((8, 11))));
Ok(())
});
}

#[test]
fn bitstate_captures_allocate_nothing_bail_on_soft_ceilings_and_limits_and_skip_blocked_onepass() {
rt::testing::check(|| {
let line: Str = Str::lit("user12345@mail.example.com /var/log/app/worker.tar.gz host.prod.example.com");
for &pat in ["(/[a-zA-Z0-9_/-]+)/([a-zA-Z0-9_.-]+)", "([a-zA-Z0-9._%+-]+)@([a-zA-Z0-9.-]+\\.[a-zA-Z]{2,})", "([a-zA-Z0-9._-]+)\\.(tar\\.gz|zip|blood)", "([a-z0-9.-]+)\\.(com|org|net)"].iter() {
let m = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(pike_onepass_blocked(&m.prog));
assert!(matches!(capture_no_alloc(&m, &line), Some(_)));
}
let m_log = Matcher::compile("([0-9]{4})-([0-9]{2})", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_part = Matcher::compile("([a-z]+)([a0])", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_email = Matcher::compile("([a-z]+)@([a-z.]+)\\.([a-z]+)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!pike_onepass_blocked(&m_log.prog));
assert!(!pike_onepass_blocked(&Matcher::compile("(foo|(/[a-z/]+)/([a-z]+))", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.prog));
assert!(!pike_onepass_blocked(&m_part.prog));
assert!(pike_onepass_blocked(&Matcher::compile("a|ab", CompileOptions { longest: true, unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, dialect: Dialect::Default })?.prog));
assert!(pike_onepass_blocked(&pike_from_parsed(&parse_runtime_bytes("(?-u)(\\w+)\\xff")?)?.prog));
// WindowProbe stays Unchecked on one-pass hits and transitions once on the first miss.
let mut w = pike_work_empty();
let mut win_log = window_probe_for(&m_log);
assert!(matches!(prelocate_capture_one(&m_log, "2026-12", 0, &mut win_log, &mut w), Some(_)));
assert!(matches!(win_log, WindowProbe::Unchecked));
let mut win_email = window_probe_for(&m_email);
assert!(matches!(prelocate_capture_one(&m_email, "a@b.c.d", 0, &mut win_email, &mut w), Some(_)));
assert!(matches!(win_email, WindowProbe::Bitstate(_)));
let mut win_part = window_probe_for(&m_part);
assert!(matches!(prelocate_capture_one(&m_part, "abca", 0, &mut win_part, &mut w), Some(_)));
assert!(matches!(win_part, WindowProbe::Onepass));
// `(a+)(?!b)` on `"aab"` misses one-pass (DFA clips `captures` to `0..1`); direct `0..3` and
// `(aa)(?!b)|aab` (DFA span `0..3`) fail `Ahead` at offset 2 and verify slot undo in bit-state.
let m_ah = Matcher::compile("(a+)(?!b)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!m_ah.use_pike);
assert!(matches!(pike_try_captures_onepass_at(&m_ah.prog, &m_ah.alphabet, b"aab", 0), None));
let Some(c_ah) = capture_no_alloc(&m_ah, "aab") else {
assert!(false);
return Ok(());
};
assert!(matches!(c_ah.group(0), Some((0, 1))));
assert!(matches!(c_ah.group(1), Some((0, 1))));
let mut s_ah: [u64; 16] = [PIKE_UNSET; 16];
assert!(pike_bitstate_slots(&m_ah.prog, &m_ah.alphabet, b"aab", Span { lo: 0, hi: 3 }, BitBound::Hard, 4, &mut s_ah));
assert!(s_ah[0] == 0 && s_ah[1] == 1);
assert!(s_ah[2] == 0 && s_ah[3] == 1);
let m_ah2 = Matcher::compile("(aa)(?!b)|aab", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!m_ah2.use_pike);
assert!(matches!(pike_try_captures_onepass_at(&m_ah2.prog, &m_ah2.alphabet, b"aab", 0), None));
let Some(c_ah2) = capture_no_alloc(&m_ah2, "aab") else {
assert!(false);
return Ok(());
};
assert!(matches!(c_ah2.group(0), Some((0, 3))));
assert!(matches!(c_ah2.group(1), None));
// Soft ceilings bail instead of truncating across Sym, greedy-to-Match, and greedy-to-Sym.
let soft_bails: [(Str, Str, u64); 6] = [(Str::lit("(ab|a)"), Str::lit("ab"), 1), (Str::lit("(aé|a)"), Str::lit("aé"), 2), (Str::lit("x([aé]+)"), Str::lit("xaé"), 2), (Str::lit("x([aé]+)"), Str::lit("xaé"), 3), (Str::lit("([aé]+)é"), Str::lit("aéé"), 4), (Str::lit("(/[a-z/]+)/([a-z]+)"), Str::lit("/a/bc"), 4)];
for (pat, hay, hi) in soft_bails.iter() {
let p = pike_unicode(pat)?;
assert!(matches!(p.prog.run, None));
assert!(!bitstate_ok(&p.prog, &p.alphabet, hay.as_bytes(), Span { lo: 0, hi: *hi }, BitBound::Soft));
}
let p_lf = pike_unicode("(a|ab)")?;
let mut s_lf: [u64; 16] = [PIKE_UNSET; 16];
assert!(pike_bitstate_slots(&p_lf.prog, &p_lf.alphabet, b"ab", Span { lo: 0, hi: 1 }, BitBound::Soft, 4, &mut s_lf));
assert!(s_lf[0] == 0 && s_lf[1] == 1);
// `.Hard` is an upper bound on the leftmost-first end, not an exact `end_at`.
let mut s_hd: [u64; 16] = [PIKE_UNSET; 16];
assert!(pike_bitstate_slots(&p_lf.prog, &p_lf.alphabet, b"ab", Span { lo: 0, hi: 2 }, BitBound::Hard, 4, &mut s_hd));
assert!(s_hd[0] == 0 && s_hd[1] == 1);
// False window floor (`win_lo < sp.lo`) resolves via `search_from_window` for both probes.
let m_ff = Matcher::compile("([a-z][0-9])", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(str_un_window(&m_ff, b"aa1", 0), FwdStep::Match(0)));
assert_captures_parity(&m_ff, "aa1");
assert!(matches!(m_ff.captures_all("aa1")[0].group(0), Some((1, 3))));
let m_ff2 = Matcher::compile("([a-z][0-9.]+)\\.([0-9]+)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(str_un_window(&m_ff2, b"aa1.2.3", 0), FwdStep::Match(0)));
assert_captures_parity(&m_ff2, "aa1.2.3");
assert!(matches!(m_ff2.captures_all("aa1.2.3")[0].group(1), Some((1, 5))));
// Stack-cap, bitset-cap, and soft-bail-to-hard-bound fallbacks keep PikeVM parity.
let mp = Matcher::compile("(/[a-z/]+)/([a-z]+)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let many_slash = rt::text(&[&rt::text::repeat("/a", 140), &"/z"]);
let long_tail = rt::text(&[&"/a/", &rt::text::repeat("b", 500)]);
assert!(mp.prog.ops.len() as u64 * (many_slash.len() as u64 + 1) <= BITSTATE_MAX_BITS);
assert!(mp.prog.ops.len() as u64 * (long_tail.len() as u64 + 1) > BITSTATE_MAX_BITS);
assert!(!bitstate_ok(&mp.prog, &mp.alphabet, many_slash.as_bytes(), Span { lo: 0, hi: many_slash.len() as u64 }, BitBound::Hard));
assert!(!bitstate_ok(&mp.prog, &mp.alphabet, long_tail.as_bytes(), Span { lo: 0, hi: long_tail.len() as u64 }, BitBound::Hard));
assert_captures_parity(&mp, &many_slash);
assert_captures_parity(&mp, &long_tail);
let m_chain = Matcher::compile(&rt::text(&[&rt::text::repeat("a*", 100), &"b|a"]), CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
assert!(m_chain.prog.ops.len() as u64 * 2 <= BITSTATE_MAX_BITS);
assert!(bitstate_ok(&m_chain.prog, &m_chain.alphabet, b"a", Span { lo: 0, hi: 1 }, BitBound::Hard));
assert_captures_parity(&m_chain, "a");
let mz = Matcher::compile("(a.*z|a)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let z_miss = rt::text(&[&"a", &rt::text::repeat("b", 600)]);
assert_captures_parity(&mz, &z_miss);
assert_captures_parity(&mz, &rt::text(&[&z_miss, &"z"]));
assert!(matches!(capture_no_alloc(&mz, &z_miss), Some(_)));
// Ill-formed UTF-8: guard bailout over a live fallback arm, and nullable entry-offset guard.
let p_la = pike_unicode("(a(?!b)|a)")?;
let bad: [u8; 2] = [b'a', 0xff];
assert!(!bitstate_ok(&p_la.prog, &p_la.alphabet, &bad, Span { lo: 0, hi: 1 }, BitBound::Hard));
let p_null = pike_unicode("(|a)")?;
assert!(matches!(p_null.prog.run, None));
assert!(!bitstate_ok(&p_null.prog, &p_null.alphabet, &bad, Span { lo: 1, hi: 2 }, BitBound::Hard));
assert!(!bitstate_ok(&p_null.prog, &p_null.alphabet, &bad, Span { lo: 1, hi: 1 }, BitBound::Hard));
let p_adv = pike_unicode("((a+)+)(b)")?;
let adv_hay = rt::text(&[&rt::text::repeat("a", 40), &"c"]);
assert!(!bitstate_ok(&p_adv.prog, &p_adv.alphabet, adv_hay.as_bytes(), Span { lo: 0, hi: adv_hay.len() as u64 }, BitBound::Hard));
Ok(())
});
}
