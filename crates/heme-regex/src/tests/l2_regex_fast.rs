//! `pkg/regex/l2_regex_fast_tests.blood`.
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

pub(crate) fn l2_rfind_nl_scalar(d: &[u8], floor: u64, hit: u64) -> u64 {
assert!(floor <= hit && hit <= d.len() as u64);
let mut p: u64 = hit;
while p > floor {
p = p - 1;
if d[p as usize] == 10 {
return p + 1;
}
}
floor
}

pub(crate) fn l2_span_eq(a: Option<Span>, b: Option<Span>) -> bool {
match a {
None => matches!(b, None),
Some(sa) => match b {
Some(sb) => sa.lo == sb.lo && sa.hi == sb.hi,
None => false,
},
}
}

#[test]
fn l2_fwd64_prefilter_jumps_match_the_slow_concurrent_oracle() {
rt::testing::check(|| {
let pats: &[Str] = &[Str::lit("[a-z_][a-z0-9_]{12,}foo"), Str::lit("[a-z_][a-z0-9_]{12,}"), Str::lit("\\b[a-z_][a-z0-9_]{12,}foo\\b"), Str::lit("\\b[a-z_]{12,}\\b"), Str::lit("(?:[0-9]{4}-){3}[0-9]{4}"), Str::lit("[0-9]{4}x?-[0-9]{2}"), Str::lit("a[ab]{10}\\b")];
let hays: &[Str] = &[Str::new(), Str::lit("zzzzzzzzzzzzzzzzzzzz"), Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"), Str::lit("aaaaaaaaaaaaaafoo"), Str::lit("x aaaaaaaaaaaaaafoo y"), Str::lit("aaaaaaaaaaaaaa\nfoo\n"), Str::lit("line one\naaaaaaaaaaaaaafoo tail"), Str::lit("2024-05-03 1999-01-31 2024x-05"), Str::lit("prefix abcdefghijklmno suffix"), Str::lit("aaaaaaaaaaaaaaaaaaaaaaaaéfoo"), Str::lit("é é é aaaaaaaaaaaaaafoo é"), Str::lit("a b c d e f g h i j k l m n o p foo")];
for pi in 0..pats.len() as u64 {
let m: Matcher = Matcher::compile(&pats[pi as usize], CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
for hi in 0..hays.len() as u64 {
let hay = &hays[hi as usize];
let data = hay.as_bytes();
for from in 0..data.len() as u64 + 1 {
let fast: Option<Span> = if !m.fwd.trans.is_empty() && m.un.trans.is_empty() && m.accepts.len() <= 64 {
bytes_search_fwd64(&m, data, from)
} else {
bytes_search_slow(&m, data, from)
};
let slow: Option<Span> = bytes_search_slow(&m, data, from);
assert!(l2_span_eq(fast, slow));
let direct: Option<Span> = find_at(&m, hay, from);
assert!(l2_span_eq(direct, slow));
}
}
}
Ok(())
});
}

#[test]
fn l2_fwd64_overflow_prefilter_preserves_word_boundaries_and_line_anchors() {
rt::testing::check(|| {
let m: Matcher = Matcher::compile("[a-z_][a-z0-9_]{12,}foo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!m.fwd.trans.is_empty() && m.un.trans.is_empty() && m.accepts.len() <= 64);
let hay: Str = Str::lit("short\n\nxxxxxxxxxxxxxxxxfoo\nword aaaaaaaaaaaaaafoo end\n");
let got: Option<Span> = find(&m, &hay);
assert!(matches!(got, Some(Span { lo: 7, hi: 26 })));
assert!(matches!(find_at(&m, &hay, 26), Some(Span { lo: 32, hi: 49 })));
let wb: Matcher = Matcher::compile("\\b[a-z_][a-z0-9_]{12,}foo\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let why: Str = Str::lit("z aaaaaaaaaaaaaafoo\nzaaaaaaaaaaaaaaafoo b\n");
assert!(matches!(find(&wb, &why), Some(Span { lo: 2, hi: 19 })));
let ml: Matcher = Matcher::compile("(?m)^[a-z_][a-z0-9_]{12,}foo$", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mh: Str = Str::lit("x\n  aaaaaaaaaaaaaafoo\naaaaaaaaaaaaaafoo\nzzz");
assert!(matches!(find(&ml, &mh), Some(Span { lo: 22, hi: 39 })));
assert_eq!(ml.captures_all(&mh).len() as u64, 1);
assert!(matches!(ml.captures_all(&mh)[0].group(0), Some((22, 39))));
Ok(())
});
}

#[test]
fn l2_rfind_nl_after_simd_matches_scalar_on_every_floor_and_hit() {
rt::testing::check(|| {
let mut data: Bytes = Bytes::new();
for i in 0u64..140 {
if i == 0 || i == 31 || i == 32 || i == 33 || i == 63 || i == 64 || i == 95 || i == 127 {
rt::push_byte(&mut data, 10);
} else {
rt::push_byte(&mut data, (65 + (i % 26) as u8));
}
}
let d = &data[..];
for hit in 0..d.len() as u64 + 1 {
for floor in 0..hit + 1 {
let want: u64 = l2_rfind_nl_scalar(d, floor, hit);
let got: u64 = rfind_nl_after(d, floor, hit);
assert_eq!(got, want);
}
}
// Newline-free buffer longer than a 32-byte block, with unaligned floor/hit.
let mut flat: Bytes = Bytes::new();
for i in 0u64..1031 {
rt::push_byte(&mut flat, (97 + (i % 26) as u8));
}
let fd = &flat[..];
for &floor in [0u64, 1, 31, 32, 100, 777, 999, 1030].iter() {
for &hit in [floor, floor + 1, 32, 33, 500, 1000, 1030, 1031].iter() {
if floor <= hit && hit <= fd.len() as u64 {
assert_eq!(rfind_nl_after(fd, floor, hit), floor);
}
}
}
// A newline deep in a long line must be found at exactly the last newline + 1.
let mut one: Bytes = Bytes::new();
for _i in 0u64..600 {
rt::push_byte(&mut one, b'x');
}
rt::push_byte(&mut one, 10);
for _i in 0u64..600 {
rt::push_byte(&mut one, b'y');
}
rt::push_byte(&mut one, 10);
for _i in 0u64..47 {
rt::push_byte(&mut one, b'z');
}
let od = &one[..];
assert_eq!(od.len() as u64, 1249);
assert_eq!(rfind_nl_after(od, 0, od.len() as u64), 1202);
assert_eq!(rfind_nl_after(od, 601, od.len() as u64), 1202);
assert_eq!(rfind_nl_after(od, 0, 1200), 601);
assert_eq!(rfind_nl_after(od, 610, 1240), 1202);
assert_eq!(rfind_nl_after(od, 1220, od.len() as u64), 1220);
Ok(())
});
}

#[test]
fn l2_pike_captures_keep_leftmost_first_slots_across_failing_branches() {
rt::testing::check(|| {
let m: Matcher = Matcher::compile("(a|ab)(c|bcd)(d*)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m.captures_all("abcd")[0].group(0), Some((0, 4))));
assert!(matches!(m.captures_all("abcd")[0].group(1), Some((0, 1))));
assert!(matches!(m.captures_all("abcd")[0].group(2), Some((1, 4))));
assert!(matches!(m.captures_all("abcd")[0].group(3), Some((4, 4))));
let lazy: Matcher = Matcher::compile("(a+?)(a+?)(a+)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let c = &lazy.captures_all("aaaaa")[0];
assert!(matches!(c.group(0), Some((0, 5))));
assert!(matches!(c.group(1), Some((0, 1))));
assert!(matches!(c.group(2), Some((1, 2))));
assert!(matches!(c.group(3), Some((2, 5))));
let alt: Matcher = Matcher::compile("(?:(x)(y|yz)|(xz))(z)?", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let ca = &alt.captures_all("xyz")[0];
assert!(matches!(ca.group(0), Some((0, 3))));
assert!(matches!(ca.group(1), Some((0, 1))));
assert!(matches!(ca.group(2), Some((1, 2))));
assert!(matches!(ca.group(3), None));
assert!(matches!(ca.group(4), Some((2, 3))));
let raw: Matcher = Matcher::compile("(\\xff|[a-z]+?)(b|bc)?", CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default })?;
let rb = &pike_captures_all_bytes(&raw, b"\xffbc")[0];
assert!(matches!(rb.group(0), Some((0, 2))));
assert!(matches!(rb.group(1), Some((0, 1))));
assert!(matches!(rb.group(2), Some((1, 2))));
// The same captures through the Unicode PikeVM path and with many repeated positions.
let mut big: Str = Str::new();
for _i in 0u64..200 {
big.push_str("ab");
}
let rep: Matcher = Matcher::compile("(?:ab|a)(b+?)d?", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let always = rt::text(&[&big, &"c"]);
let cr = rep.captures_all(&always);
assert_eq!(cr.len() as u64, 200);
for i in 0..cr.len() as u64 {
let g0 = cr[i as usize].get(0);
if let Some(s0) = g0 {
assert!(s0.lo == i * 2 && s0.hi == i * 2 + 2);
} else {
assert!(false);
}
let g1 = cr[i as usize].get(1);
if let Some(s1) = g1 {
assert!(s1.lo == i * 2 + 1 && s1.hi == i * 2 + 2);
} else {
assert!(false);
}
}
Ok(())
});
}

#[test]
fn l2_fwd64_inner_anchor_watermark_stays_linear_on_a_long_idle_line() {
rt::testing::check(|| {
let m: Matcher = Matcher::compile("[a-z_][a-z0-9_]{12,}foo", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(!m.fwd.trans.is_empty() && m.un.trans.is_empty() && m.accepts.len() <= 64);
let mut no: Bytes = Bytes::new();
for _i in 0u64..262_144 {
rt::push_byte(&mut no, b' ');
}
rt::push_bytes(&mut no, "foo".as_bytes());
let no_bytes = &no[..];
let no_text: Str = rt::text::from_utf8_lossy(no_bytes);
let mut yes: Bytes = Bytes::new();
for _i in 0u64..262_144 {
rt::push_byte(&mut yes, b' ');
}
rt::push_bytes(&mut yes, "abcdefghijklmfoo".as_bytes());
let yes_bytes = &yes[..];
let yes_text: Str = rt::text::from_utf8_lossy(yes_bytes);
let t0: u64 = now_ns();
assert!(matches!(bytes_search_fwd64(&m, no_bytes, 0), None));
assert!(matches!(find(&m, &no_text), None));
assert!(matches!(bytes_search_fwd64(&m, yes_bytes, 0), Some(Span { lo: 262_144, hi: 262_160 })));
assert!(matches!(find(&m, &yes_text), Some(Span { lo: 262_144, hi: 262_160 })));
let dt: u64 = now_ns() - t0;
assert!(dt < 2_000_000_000);
Ok(())
});
}

pub(crate) fn l2_spans_eq(a: &Vec<Span>, b: &Vec<Span>) -> bool {
if a.len() != b.len() {
return false;
}
for i in 0..a.len() as u64 {
let sa: Span = a[i as usize];
let sb: Span = b[i as usize];
if sa.lo != sb.lo || sa.hi != sb.hi {
return false;
}
}
true
}

pub(crate) fn l2_oracle_find_all(m: &Matcher, d: &[u8], out: &mut Vec<Span>) {
out.clear();
let mut at: u64 = 0;
let mut last_end: Option<u64> = None;
while at <= d.len() as u64 {
match search_at(m, d, at, false) {
Some(sp) => {
if sp.lo == sp.hi && last_end == Some(sp.hi) {
at = pike_step_empty_mode(d, sp.lo, m.prog.byte_mode);
} else {
out.push(sp);
last_end = Some(sp.hi);
at = pike_advance_mode(d, sp, m.prog.byte_mode);
}
},
None => break,
}
}
}

#[test]
fn l2_find_all_lead_exact_into_and_rarest_byte_exact_literal_match_search_at_across_boundaries_anchors_utf_8_and_fallbacks() {
rt::testing::check(|| {
let mut got: Vec<Span> = Vec::new();
let mut want: Vec<Span> = Vec::new();
// Exact literal prefix lengths across byte/u32/u64/std.bytes.eq cutoffs (2,3,4,7,8,11,16,17,24).
let pats: Vec<Str> = vec![Str::lit("ab"), Str::lit("abc"), Str::lit("abcd"), Str::lit("abcdefg"), Str::lit("abcdefgh"), Str::lit("2026-12-10T"), Str::lit("0123456789abcdef"), Str::lit("0123456789abcdefG"), Str::lit("0123456789abcdef01234567"), Str::lit("ab[0-9]+"), Str::lit("abcd[0-9]"), Str::lit("abcdefgh[a-z]+"), Str::lit("2026-12-10T[0-9]{2}:[0-9]{2}:[0-9]{2}Z"), Str::lit("0123456789abcdef[0-9]"), Str::lit("0123456789abcdefG[0-9]"), Str::lit("0123456789abcdef01234567[0-9]"), Str::lit("foo$"), Str::lit("foo(bar)?"), Str::lit("aaab"), Str::lit("aba"), Str::lit("foo\\b")];
let mut hay: Bytes = Bytes::new();
rt::push_bytes(&mut hay, "xxab12 xxabc xxabcd9 xxabcdefg xxabcdefghzz 2026-12-10T00:59:59Z ".as_bytes());
rt::push_bytes(&mut hay, "0123456789abcdef3 0123456789abcdefG7 0123456789abcdef012345679 ".as_bytes());
rt::push_bytes(&mut hay, "aaaab ababa foo foobar foo".as_bytes());
let hd = &hay[..];
for p in pats.iter() {
let m: Matcher = Matcher::compile_with_unicode(p, &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
got.clear();
m.find_all_bytes_into(hd, &mut got);
l2_oracle_find_all(&m, hd, &mut want);
assert!(l2_spans_eq(&got, &want));
}
// 1-byte mismatch at every offset of an 11-byte literal (never false-positive).
let m11: Matcher = Matcher::compile_with_unicode("2026-12-10T[0-9]", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let base11: &[u8] = b"2026-12-10T5";
for k in 0u64..11 {
let mut buf11: Bytes = Bytes::new();
rt::push_bytes(&mut buf11, base11);
buf11[k as usize] = base11[k as usize] ^ 1;
got.clear();
m11.find_all_bytes_into(&buf11, &mut got);
assert_eq!(got.len() as u64, 0);
}
// Boundary sweep across lengths 0..270 with match ending at the final legal byte.
let m_ts: Matcher = Matcher::compile_with_unicode("2026-12-10T[0-9]{2}", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let lit13: &[u8] = b"2026-12-10T42";
for len in 0u64..=270 {
let mut b: Bytes = Bytes::with_capacity(len as usize);
for _i in 0..len {
rt::push_byte(&mut b, b'.');
}
if len >= 13 {
let p0: u64 = len - 13;
for j in 0u64..13 {
b[(p0 + j) as usize] = lit13[j as usize];
}
}
got.clear();
m_ts.find_all_bytes_into(&b, &mut got);
l2_oracle_find_all(&m_ts, &b, &mut want);
assert!(l2_spans_eq(&got, &want));
}
// Adaptive false_hits >= 32 fallback + decay across dense rarest-byte 'T' runs.
let mut adv_t: Bytes = Bytes::new();
for _i in 0u64..120 {
rt::push_byte(&mut adv_t, b'T');
}
rt::push_bytes(&mut adv_t, "2026-12-10T11".as_bytes());
for _i in 0u64..120 {
rt::push_byte(&mut adv_t, b'T');
}
rt::push_bytes(&mut adv_t, "2026-12-10T22".as_bytes());
got.clear();
m_ts.find_all_bytes_into(&adv_t, &mut got);
l2_oracle_find_all(&m_ts, &adv_t, &mut want);
assert!(l2_spans_eq(&got, &want) && got.len() == 2);
// Speculative budget resume: prior match not duplicated; long match after 300-byte run found.
let m_long: Matcher = Matcher::compile_with_unicode("foo[a-z]*bar", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut lb: Bytes = Bytes::new();
rt::push_bytes(&mut lb, "fooxbar foo".as_bytes());
for _i in 0u64..300 {
rt::push_byte(&mut lb, b'z');
}
rt::push_bytes(&mut lb, " fooybar foo".as_bytes());
for _i in 0u64..300 {
rt::push_byte(&mut lb, b'q');
}
rt::push_bytes(&mut lb, "bar".as_bytes());
got.clear();
m_long.find_all_bytes_into(&lb, &mut got);
l2_oracle_find_all(&m_long, &lb, &mut want);
assert!(l2_spans_eq(&got, &want) && got.len() == 3);
// Post-accept speculative tail (`ab([ab]*Z)?`) and failed conditional accept (`ab[a-z]*$`).
let m_f1a: Matcher = Matcher::compile_with_unicode("ab([ab]*Z)?", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_f1b: Matcher = Matcher::compile_with_unicode("ab[a-z]*$", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut rep_ab: Bytes = Bytes::with_capacity(4000);
for _i in 0u64..1000 {
rt::push_bytes(&mut rep_ab, "ab".as_bytes());
}
rt::push_byte(&mut rep_ab, b'!');
let rd = &rep_ab[..];
got.clear();
m_f1a.find_all_bytes_into(rd, &mut got);
l2_oracle_find_all(&m_f1a, rd, &mut want);
assert!(l2_spans_eq(&got, &want) && got.len() == 1000);
got.clear();
m_f1b.find_all_bytes_into(rd, &mut got);
l2_oracle_find_all(&m_f1b, rd, &mut want);
assert!(l2_spans_eq(&got, &want) && got.is_empty());
// Haystack length >= lit_len (11) but < min_bytes (13).
got.clear();
m_ts.find_all_bytes_into(b"2026-12-10T1", &mut got);
assert_eq!(got.len() as u64, 0);
// Ill-formed UTF-8 (0xff) before prefix and valid multi-byte UTF-8 after prefix.
let m_uni: Matcher = Matcher::compile("foo.", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut ub: Bytes = Bytes::new();
rt::push_byte(&mut ub, 0xff);
rt::push_bytes(&mut ub, "fooé".as_bytes());
got.clear();
m_uni.find_all_bytes_into(&ub, &mut got);
l2_oracle_find_all(&m_uni, &ub, &mut want);
assert!(l2_spans_eq(&got, &want));
Ok(())
});
}

#[test]
fn l2_dead_tail_checkpoint_cache_and_128b_simd_exact_scanner_match_search_at_across_edges() {
rt::testing::check(|| {
let mut got: Vec<Span> = Vec::new();
let mut want: Vec<Span> = Vec::new();
// Dead-tail checkpointing: no Z, Z at end, Z in middle, and EOF anchor.
let m_ab: Matcher = Matcher::compile_with_unicode("ab([ab]*Z)?", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_eof: Matcher = Matcher::compile_with_unicode("ab([ab]*$)?", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut buf_no: Bytes = Bytes::with_capacity(4096);
for _i in 0u64..1600 {
rt::push_bytes(&mut buf_no, "ab".as_bytes());
}
rt::push_byte(&mut buf_no, b'!');
let dn = &buf_no[..];
got.clear();
m_ab.find_all_bytes_into(dn, &mut got);
l2_oracle_find_all(&m_ab, dn, &mut want);
assert!(l2_spans_eq(&got, &want) && got.len() == 1600);
got.clear();
m_eof.find_all_bytes_into(dn, &mut got);
l2_oracle_find_all(&m_eof, dn, &mut want);
assert!(l2_spans_eq(&got, &want) && got.len() == 1600);
let mut buf_mid: Bytes = Bytes::with_capacity(4096);
for _i in 0u64..800 {
rt::push_bytes(&mut buf_mid, "ab".as_bytes());
}
rt::push_byte(&mut buf_mid, b'Z');
for _i in 0u64..800 {
rt::push_bytes(&mut buf_mid, "ab".as_bytes());
}
rt::push_byte(&mut buf_mid, b'!');
let dm = &buf_mid[..];
got.clear();
m_ab.find_all_bytes_into(dm, &mut got);
l2_oracle_find_all(&m_ab, dm, &mut want);
assert!(l2_spans_eq(&got, &want) && got.len() == 801);
// Exact 128B SIMD scanner: overlapping hits, 64/128 boundaries, long (>128B) literal, and dense rare byte.
let m_aa: Matcher = Matcher::compile_with_unicode("aa", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_aba: Matcher = Matcher::compile_with_unicode("aba", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_the: Matcher = Matcher::compile_with_unicode("the", &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut long_s: Bytes = Bytes::with_capacity(140);
for i in 0u64..135 {
rt::push_byte(&mut long_s, (97 + (i % 23)) as u8);
}
let long_lit: Str = bytes_to_str(&long_s)?;
let m_long_lit: Matcher = Matcher::compile_with_unicode(&long_lit, &ascii(), CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
for len in 60u64..=270 {
let mut b: Bytes = Bytes::with_capacity(len as usize);
for i in 0u64..len {
rt::push_byte(&mut b, if (i % 5) == 0 {
b'a'
} else if (i % 7) == 0 {
b'h'
} else {
b'x'
});
}
if len >= 132 {
b[126] = b't';
b[127] = b'h';
b[128] = b'e';
b[62] = b'a';
b[63] = b'b';
b[64] = b'a';
b[65] = b'b';
b[66] = b'a';
b[60] = b'a';
b[61] = b'a';
}
let d = &b[..];
got.clear();
m_aa.find_all_bytes_into(d, &mut got);
l2_oracle_find_all(&m_aa, d, &mut want);
assert!(l2_spans_eq(&got, &want));
got.clear();
m_aba.find_all_bytes_into(d, &mut got);
l2_oracle_find_all(&m_aba, d, &mut want);
assert!(l2_spans_eq(&got, &want));
got.clear();
m_the.find_all_bytes_into(d, &mut got);
l2_oracle_find_all(&m_the, d, &mut want);
assert!(l2_spans_eq(&got, &want));
assert!(m_the.is_match_bytes_at(d, 0) == (!want.is_empty()));
assert!(m_the.is_match_bytes_at(d, 10) == matches!(search_at(&m_the, d, 10, false), Some(_)));
}
let mut ll_hay: Bytes = Bytes::with_capacity(600);
for _i in 0u64..40 {
rt::push_byte(&mut ll_hay, b'.');
}
rt::push_bytes(&mut ll_hay, &long_s);
for _i in 0u64..150 {
rt::push_byte(&mut ll_hay, b'.');
}
rt::push_bytes(&mut ll_hay, &long_s);
let lld = &ll_hay[..];
got.clear();
m_long_lit.find_all_bytes_into(lld, &mut got);
l2_oracle_find_all(&m_long_lit, lld, &mut want);
assert!(l2_spans_eq(&got, &want) && got.len() == 2);
assert!(m_long_lit.is_match_bytes_at(lld, 0) && m_long_lit.is_match_bytes_at(lld, 41));
assert!(!m_long_lit.is_match_bytes_at(lld, 326));
// Flat dense Aho-Corasick (plain, folded, <=3-first-byte skip, and word-wrapped).
let mut needles: Vec<Str> = Vec::with_capacity(70);
let mut skip_needles: Vec<Str> = Vec::with_capacity(70);
for i in 0u64..70 {
let p0: u8 = (97 + (i % 10)) as u8;
let p1: u8 = (97 + ((i / 10) % 10)) as u8;
let mut sb: Bytes = Bytes::new();
rt::push_byte(&mut sb, p0);
rt::push_byte(&mut sb, p1);
rt::push_bytes(&mut sb, "tok".as_bytes());
needles.push(bytes_to_str(&sb)?);
let mut kb: Bytes = Bytes::new();
rt::push_byte(&mut kb, if (i % 2) == 0 {
b'q'
} else {
b'z'
});
rt::push_byte(&mut kb, p0);
rt::push_byte(&mut kb, p1);
rt::push_bytes(&mut kb, "end".as_bytes());
skip_needles.push(bytes_to_str(&kb)?);
}
let ac_p: AhoCorasick = match aho_build_fold(&rt::clone_vec(&needles), false) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
let ac_f: AhoCorasick = match aho_build_fold(&rt::clone_vec(&needles), true) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
let ac_s: AhoCorasick = match aho_build_fold(&rt::clone_vec(&skip_needles), false) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
let ah: &[u8] = b"........................................................................AAtok..bctok..zbcend..qaaend";
assert!(matches!(ac_p.find_bytes_at(ah, 0), Some(Span { lo: 79, hi: 84 })));
assert!(matches!(ac_f.find_bytes_at(ah, 0), Some(Span { lo: 72, hi: 77 })));
assert!(matches!(ac_s.find_bytes_at(ah, 0), Some(Span { lo: 86, hi: 92 })));
assert!(matches!(ac_p.find_bytes_at(b"no matches anywhere inside this buffer at all", 0), None));
Ok(())
});
}

#[test]
fn l2_direct_256_entry_ascii_dfa_table_matches_fallback_across_ascii_utf_8_and_ill_formed_bytes() {
rt::testing::check(|| {
let u: Unicode = ascii();
let mut got: Vec<Span> = Vec::new();
let mut want: Vec<Span> = Vec::new();
// Compact (direct table built) vs over-cap (direct table skipped) and word_mask 0/1.
let m_whole: Matcher = Matcher::compile_with_unicode(r"[a-z0-9]+(_[a-z0-9]+)*", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_anch: Matcher = Matcher::compile_with_unicode(r"^[a-zA-Z_]+[0-9]{2,4}$", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_plain1: Matcher = Matcher::compile_with_unicode(r"[a-zA-Z_]{3}[0-9]{2,3}", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_plain2: Matcher = Matcher::compile_with_unicode(r"\b\w{4,6}\b", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_plain2_u: Matcher = Matcher::compile(r"\b\w{4,6}\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_range: Matcher = Matcher::compile_with_unicode(r"[a-z]{3}[0-9]{2}", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_email: Matcher = Matcher::compile_with_unicode(r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_empty: Matcher = Matcher::compile_with_unicode(r"a*", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_b63: Matcher = Matcher::compile_with_unicode(r"[ab]{62}", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_b65: Matcher = Matcher::compile_with_unicode(r"[ab]{65}", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_whole.fwd.direct.len() >= 512);
assert!(m_plain1.un.direct.len() >= 512);
assert!(m_plain2.un.direct.len() >= 512);
assert!(m_plain2_u.un.direct.len() >= 512);
assert!(m_range.un.direct.len() >= 512);
assert!(m_email.un.direct.len() >= 512);
assert!(m_empty.un.direct.len() >= 512);
assert_eq!(m_b65.fwd.direct.len() as u64, 0);
// Direct vs cloned-without-direct (forces trans fallback on identical pattern).
let inputs: &[&[u8]] = &[&b""[..], &b"a"[..], &b"abc12_def34"[..], &b"alpha_beta_99_end"[..], &b"alpha_beta_99_!"[..], &b"abc99 xyz1234 hello world! caf\xc3\xa912 na\xc3\xafve r\xc3\xa9sum\xc3\xa9"[..], &b"caf\xc3\xa9 ok \xffbad \x80\x81word12 a\xe2\x80\x94word \xf0\x9f\x98\x80test"[..], &b"line1\ncontact user+1@ex-ample.org and bad@x or a.b@c.co.uk\n\xff@foo.bar\n"[..], &b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"[..], &b"ababababababababababababababababababababababababababababababababab"[..]];
let ms: &[Matcher] = &[m_whole, m_anch, m_plain1, m_plain2, m_plain2_u, m_range, m_email, m_empty, m_b63.clone(), m_b65];
for m in ms.iter() {
let mut fb: Matcher = m.clone();
fb.fwd.direct = Vec::new();
fb.un.direct = Vec::new();
for &d in inputs.iter() {
assert!(matches_bytes(m, d) == matches_bytes(&fb, d));
assert!(m.is_match_bytes_at(d, 0) == fb.is_match_bytes_at(d, 0));
if d.len() > 3 {
assert!(m.is_match_bytes_at(d, 3) == fb.is_match_bytes_at(d, 3));
}
got.clear();
m.find_all_bytes_into(d, &mut got);
want.clear();
fb.find_all_bytes_into(d, &mut want);
assert!(l2_spans_eq(&got, &want));
}
}
// Verify `b63` direct-cap boundary matches 62-byte run and rejects 61-byte run.
let mut s61: Bytes = Bytes::with_capacity(61);
let mut s62: Bytes = Bytes::with_capacity(62);
for _ in 0u64..61 {
rt::push_byte(&mut s61, b'a');
}
for _ in 0u64..62 {
rt::push_byte(&mut s62, b'a');
}
assert!(!matches_bytes(&m_b63, &s61) && matches_bytes(&m_b63, &s62));
Ok(())
});
}

#[test]
fn l2_word_boundary_find_all_lead_exact_into_and_cached_probes_match_oracle() {
rt::testing::check(|| {
let u: Unicode = ascii();
let mut got: Vec<Span> = Vec::new();
let mut want: Vec<Span> = Vec::new();
let m_wb: Matcher = Matcher::compile_with_unicode(r"\bSherlock\b", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_wbu: Matcher = Matcher::compile(r"\bSherlock\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_cw: Matcher = Matcher::compile("Sherlock", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_nwb: Matcher = Matcher::compile_with_unicode(r"\Bfoo\B", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_end: Matcher = Matcher::compile_with_unicode(r"ab\b", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_tail: Matcher = Matcher::compile_with_unicode(r"\bfoo([ab]*Z)?", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_wb.lead, LeadSkip::Exact { full: false, .. }));
assert!(matches!(m_wbu.lead, LeadSkip::Exact { full: false, .. }));
assert!(matches!(m_nwb.lead, LeadSkip::Exact { full: false, .. }));
let hays: &[&[u8]] = &[&b"Sherlock"[..], &b"Sherlock Sherlock!"[..], &b"xSherlock Sherlockx _Sherlock Sherlock_ Sherlock"[..], &b"xfooxfoox foo foox xfoo xfooy"[..], &b"ab abab xab abx"[..], &b"\xc3\xa9Sherlock Sherlock\xc3\xa9 \xe2\x80\x94Sherlock\xe2\x80\x94 \xffSherlock abc\x80Sherlock Sherlock\x80"[..]];
for m in [m_wb.clone(), m_wbu, m_cw, m_nwb, m_end, m_tail.clone()].iter() {
for &d in hays.iter() {
got.clear();
m.find_all_bytes_into(d, &mut got);
l2_oracle_find_all(m, d, &mut want);
assert!(l2_spans_eq(&got, &want));
assert!(m.is_match_bytes_at(d, 0) == (!want.is_empty()));
}
}
// 64/128 B SIMD boundary sweep + speculative >256 B bailout.
for len in 60u64..=270 {
let mut b: Bytes = Bytes::with_capacity(len as usize);
for _ in 0..len {
rt::push_byte(&mut b, b'.');
}
if len >= 16 {
let p0: &[u8] = b"Sherlock";
for k in 0u64..8 {
b[k as usize] = p0[k as usize];
b[(len - 8 + k) as usize] = p0[k as usize];
}
}
if len >= 140 {
let p0: &[u8] = b"Sherlock";
for k in 0u64..8 {
b[(60 + k) as usize] = p0[k as usize];
b[(125 + k) as usize] = p0[k as usize];
}
b[59] = b'a';
b[133] = b'b';
}
let d = &b[..];
got.clear();
m_wb.find_all_bytes_into(d, &mut got);
l2_oracle_find_all(&m_wb, d, &mut want);
assert!(l2_spans_eq(&got, &want));
assert!(m_wb.is_match_bytes_at(d, 10) == matches!(search_at(&m_wb, d, 10, false), Some(_)));
}
let mut tb: Bytes = Bytes::with_capacity(700);
rt::push_bytes(&mut tb, "...foo".as_bytes());
for _ in 0u64..200 {
rt::push_bytes(&mut tb, "ab".as_bytes());
}
rt::push_bytes(&mut tb, " fooZ end".as_bytes());
let td = &tb[..];
got.clear();
m_tail.find_all_bytes_into(td, &mut got);
l2_oracle_find_all(&m_tail, td, &mut want);
assert!(l2_spans_eq(&got, &want) && got.len() == 2);
Ok(())
});
}

#[test]
fn l2_fused_teddy_prefilter_find_all_and_128b_folded_64b_merged_fat_scanners_match_oracle() {
rt::testing::check(|| {
let u: Unicode = ascii();
let mut got: Vec<Span> = Vec::new();
let mut want: Vec<Span> = Vec::new();
let m_slim: Matcher = Matcher::compile_with_unicode(r"\b(Sherlock|Holmes|Watson|Adler|Moriarty|Lestrade)\b", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_slim_u: Matcher = Matcher::compile(r"\b(Sherlock|Holmes|Watson|Adler|Moriarty|Lestrade)\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_fat10: Matcher = Matcher::compile_with_unicode(r"\b(Sherlock|Holmes|Watson|Adler|Moriarty|Lestrade|Twain|Hudson|Mycroft|Gregson)\b", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_fat10_full: Matcher = Matcher::compile_with_unicode("Sherlock|Holmes|Watson|Adler|Moriarty|Lestrade|Twain|Hudson|Mycroft|Gregson", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_fat16: Matcher = Matcher::compile_with_unicode(r"\b(Sherlock|Holmes|Watson|Adler|Moriarty|Lestrade|Twain|Hudson|Mycroft|Gregson|Baskerville|Stapleton|Milverton|Morstan|Sholto|Hopkins)\b", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_fold_pf: Matcher = Matcher::compile_with_unicode(r"(?i)\b(sherlock|holmes|watson|adler)\b", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_ov: Matcher = Matcher::compile_with_unicode(r"(foo|foobar)[0-9]?", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_bail: Matcher = Matcher::compile_with_unicode(r"(foo|bar)([ab]*Z)?", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_lit_fold: Matcher = Matcher::compile_with_unicode(r"(?i)sherlock", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_cw: Matcher = Matcher::compile("Sherlock|Watson", CompileOptions { word: true, unicode: true, ucp: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_slim.has_teddy() && !m_slim.teddy_is_full());
assert!(m_fat10.has_teddy() && !m_fat10.teddy_is_full());
assert!(m_fat16.has_teddy() && !m_fat16.teddy_is_full());
let mut b: Bytes = Bytes::with_capacity(2048);
rt::push_bytes(&mut b, "Sherlock Holmes! xWatson Mycroft123 ".as_bytes());
for _ in 0u64..80 {
rt::push_bytes(&mut b, "... ".as_bytes());
}
rt::push_bytes(&mut b, "Adler Moriarty Lestrade Twain Hudson Mycroft Gregson Baskerville Hopkins ".as_bytes());
rt::push_bytes(&mut b, "SHERLOCK holmes WaTsOn foobar7 foo foo3 foobar ".as_bytes());
rt::push_bytes(&mut b, b"\xc3\xa9Sherlock Watson\xc3\xa9 \xffWatson \xe2\x80\x94Holmes\xe2\x80\x94 ");
rt::push_bytes(&mut b, "foo".as_bytes());
for _ in 0u64..180 {
rt::push_bytes(&mut b, "ab".as_bytes());
}
rt::push_bytes(&mut b, " barabZ! Sherlock".as_bytes());
let d = &b[..];
for m in [m_slim, m_slim_u, m_fat10.clone(), m_fat10_full.clone(), m_fat16, m_fold_pf, m_ov, m_bail, m_lit_fold.clone(), m_cw].iter() {
got.clear();
m.find_all_bytes_into(d, &mut got);
l2_oracle_find_all(m, d, &mut want);
assert!(l2_spans_eq(&got, &want));
}
// Sweep 64/128 B boundaries for 128B lead_fold_next and 64B scan_fat3_merged_u32.
for len in 60u64..=270 {
let mut s: Bytes = Bytes::with_capacity(len as usize);
for _ in 0..len {
rt::push_byte(&mut s, b'.');
}
if len >= 200 {
let p1: &[u8] = b"ShErLoCk";
let p2: &[u8] = b"Gregson";
for k in 0u64..8 {
s[(62 + k) as usize] = p1[k as usize];
s[(126 + k) as usize] = p1[k as usize];
}
for k in 0u64..7 {
s[(len - 7 + k) as usize] = p2[k as usize];
}
}
let sd = &s[..];
got.clear();
m_lit_fold.find_all_bytes_into(sd, &mut got);
l2_oracle_find_all(&m_lit_fold, sd, &mut want);
assert!(l2_spans_eq(&got, &want));
got.clear();
m_fat10_full.find_all_bytes_into(sd, &mut got);
l2_oracle_find_all(&m_fat10_full, sd, &mut want);
assert!(l2_spans_eq(&got, &want));
got.clear();
m_fat10.find_all_bytes_into(sd, &mut got);
l2_oracle_find_all(&m_fat10, sd, &mut want);
assert!(l2_spans_eq(&got, &want));
}
// match_dfa lazy-gate / take_n==0 / take_n==1 / lookahead + EOF assertions.
let m_la: Matcher = Matcher::compile_with_unicode(r"foo(?!b)[a-z]*$", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches_bytes(&m_la, b"foocaz") && !matches_bytes(&m_la, b"foobar") && !matches_bytes(&m_la, b"foobaz"));
let m_nil: Matcher = Matcher::compile_with_unicode(r"^$", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches_bytes(&m_nil, b"") && !matches_bytes(&m_nil, b"a"));
let m_one: Matcher = Matcher::compile_with_unicode(r"abcd", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches_bytes(&m_one, b"abcd") && !matches_bytes(&m_one, b"abce"));
let m_blow_ok: bool = match 'try_57: {
let _ = match Matcher::compile_with_unicode(r"(a|b)*a(a|b){20}", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }) { Ok(v) => v, Err(e) => break 'try_57 Err(e) };
Ok(false)
} { Ok(v) => v, Err(Refused { .. }) => true, };
assert!(m_blow_ok);
Ok(())
});
}

#[test]
fn l2_lead_exact_fast_path_matches_longest_endpoint_oracle_across_alternatives_boundaries_word_edges_and_256b_bail() {
rt::testing::check(|| {
let u: Unicode = ascii();
let mut got: Vec<Span> = Vec::new();
let mut want: Vec<Span> = Vec::new();
// 1. Exact-lead fast path is leftmost-longest like every flat DFA (README): alternative order
// cannot change the DFA span. Ordered Pike keeps leftmost-first priority on the same patterns.
let m_ab1: Matcher = Matcher::compile_with_unicode("ab(.|.a)", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_ab2: Matcher = Matcher::compile_with_unicode("ab(.a|.)", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_ab1.lead, LeadSkip::Exact { full: false, .. }));
assert!(matches!(m_ab2.lead, LeadSkip::Exact { full: false, .. }));
assert!(!m_ab1.uses_pike() && !m_ab1.has_teddy());
assert!(!m_ab2.uses_pike() && !m_ab2.has_teddy());
let mut base: Bytes = Bytes::with_capacity(69);
for _ in 0u64..63 {
rt::push_byte(&mut base, b'.');
}
rt::push_bytes(&mut base, "ab1ab2".as_bytes());
let dbase = &base[..];
got.clear();
m_ab1.find_all_bytes_into(dbase, &mut got);
l2_oracle_find_all(&m_ab1, dbase, &mut want);
assert!(l2_spans_eq(&got, &want));
assert!(got.len() == 1 && got[0].lo == 63 && got[0].hi == 67);
assert!(m_ab1.is_match_bytes_at(dbase, 63));
assert!(!m_ab1.is_match_bytes_at(dbase, 67));
got.clear();
m_ab2.find_all_bytes_into(dbase, &mut got);
l2_oracle_find_all(&m_ab2, dbase, &mut want);
assert!(l2_spans_eq(&got, &want));
assert!(got.len() == 1 && got[0].lo == 63 && got[0].hi == 67);
let pspans1: Vec<Span> = pike_find_all_bytes(&m_ab1, dbase);
assert_eq!(pspans1.len() as u64, 2);
assert!(pspans1[0].lo == 63 && pspans1[0].hi == 66);
assert!(pspans1[1].lo == 66 && pspans1[1].hi == 69);
let pspans2: Vec<Span> = pike_find_all_bytes(&m_ab2, dbase);
assert!(pspans2.len() == 1 && pspans2[0].lo == 63 && pspans2[0].hi == 67);
// 2. `starts` = 63/64/65 boundary sweep for the 64-byte SIMD gate (`need = max(min_bytes, lit_len)`).
let ab1: &[u8] = b"ab1";
for starts in 63u64..=65 {
let hlen: u64 = starts + 2;
let mut b: Bytes = Bytes::with_capacity(hlen as usize);
for _ in 0..hlen {
rt::push_byte(&mut b, b'.');
}
let d_abs = &b[..];
got.clear();
m_ab1.find_all_bytes_into(d_abs, &mut got);
l2_oracle_find_all(&m_ab1, d_abs, &mut want);
assert!(l2_spans_eq(&got, &want) && got.is_empty());
assert!(!m_ab1.is_match_bytes_at(d_abs, 0));
l2_write_bytes(&mut b, hlen - 3, ab1);
let d_hit = &b[..];
got.clear();
m_ab1.find_all_bytes_into(d_hit, &mut got);
l2_oracle_find_all(&m_ab1, d_hit, &mut want);
assert!(l2_spans_eq(&got, &want));
assert!(got.len() == 1 && got[0].lo == hlen - 3 && got[0].hi == hlen);
assert!(m_ab1.is_match_bytes_at(d_hit, 0));
assert!(m_ab1.is_match_bytes_at(d_hit, hlen - 3));
}
// 3. Match straddling byte 64 in the SIMD slice.
let m_cross: Matcher = Matcher::compile_with_unicode("0123456789abcdef[0-9]", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_cross.lead, LeadSkip::Exact { full: false, .. }));
let cross_lit: &[u8] = b"0123456789abcdef7";
let mut cb: Bytes = Bytes::with_capacity(128);
for _ in 0u64..128 {
rt::push_byte(&mut cb, b'.');
}
l2_write_bytes(&mut cb, 60, cross_lit);
let dc = &cb[..];
got.clear();
m_cross.find_all_bytes_into(dc, &mut got);
l2_oracle_find_all(&m_cross, dc, &mut want);
assert!(l2_spans_eq(&got, &want) && got.len() == 1);
assert!(got[0].lo == 60 && got[0].hi == 77);
// 4. Word-boundary exact-lead (`has_w` word/non-word pre-stepped lanes), including a word
// predecessor byte that must reject the start.
let wb1: Matcher = Matcher::compile_with_unicode(r"\bab(.|.a)\b", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let wb2: Matcher = Matcher::compile_with_unicode(r"\bab(.a|.)\b", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(wb1.lead, LeadSkip::Exact { full: false, .. }));
assert!(matches!(wb2.lead, LeadSkip::Exact { full: false, .. }));
let mut wbb: Bytes = Bytes::with_capacity(70);
for _ in 0u64..63 {
rt::push_byte(&mut wbb, b'.');
}
rt::push_bytes(&mut wbb, "ab1 ab2".as_bytes());
let dwb = &wbb[..];
for mm in [wb1.clone(), wb2.clone()].iter() {
got.clear();
mm.find_all_bytes_into(dwb, &mut got);
l2_oracle_find_all(mm, dwb, &mut want);
assert!(l2_spans_eq(&got, &want));
assert_eq!(got.len() as u64, 2);
assert!(got[0].lo == 63 && got[0].hi == 66);
assert!(got[1].lo == 67 && got[1].hi == 70);
assert!(mm.is_match_bytes_at(dwb, 0));
}
wbb[62] = b'x';
let dwb2 = &wbb[..];
for mm in [wb1.clone(), wb2].iter() {
got.clear();
mm.find_all_bytes_into(dwb2, &mut got);
l2_oracle_find_all(mm, dwb2, &mut want);
assert!(l2_spans_eq(&got, &want));
assert!(got.len() == 1 && got[0].lo == 67 && got[0].hi == 70);
}
// 5. Speculative 256-byte bail from `lead_exact_step` resumes at the candidate without
// losing or duplicating matches (both no-accept and post-accept tails).
let m_bail: Matcher = Matcher::compile_with_unicode("ab[a-z]*bar", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_bail.lead, LeadSkip::Exact { full: false, .. }));
let mut bb: Bytes = Bytes::with_capacity(368);
for _ in 0u64..63 {
rt::push_byte(&mut bb, b'.');
}
rt::push_bytes(&mut bb, "ab".as_bytes());
for _ in 0u64..300 {
rt::push_byte(&mut bb, b'a');
}
rt::push_bytes(&mut bb, "bar".as_bytes());
let db = &bb[..];
got.clear();
m_bail.find_all_bytes_into(db, &mut got);
l2_oracle_find_all(&m_bail, db, &mut want);
assert!(l2_spans_eq(&got, &want));
assert!(got.len() == 1 && got[0].lo == 63 && got[0].hi == 368);
let fields: (u64, u8, u64, u8) = match m_bail.lead {
LeadSkip::Exact { o1, c1, o2, c2, .. } => (o1, c1, o2, c2),
_ => {
assert!(false);
(0, 0, 0, 0)
},
};
let (o1, c1, o2, c2) = fields;
let mut nb: Bytes = Bytes::with_capacity(366);
for _ in 0u64..63 {
rt::push_byte(&mut nb, b'.');
}
rt::push_bytes(&mut nb, "ab".as_bytes());
for _ in 0u64..300 {
rt::push_byte(&mut nb, b'a');
}
rt::push_byte(&mut nb, b'!');
let dnb = &nb[..];
let mut direct: Vec<Span> = Vec::new();
let resume: u64 = find_all_lead_exact_into(&m_bail, dnb, o1, c1, o2, c2, &mut direct);
assert!(resume == 63 && direct.is_empty());
got.clear();
m_bail.find_all_bytes_into(dnb, &mut got);
l2_oracle_find_all(&m_bail, dnb, &mut want);
assert!(l2_spans_eq(&got, &want) && got.is_empty());
let m_bail2: Matcher = Matcher::compile_with_unicode("ab([a-z]*Z)?", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_bail2.lead, LeadSkip::Exact { full: false, .. }));
let mut bb2: Bytes = Bytes::with_capacity(366);
for _ in 0u64..63 {
rt::push_byte(&mut bb2, b'.');
}
rt::push_bytes(&mut bb2, "ab".as_bytes());
for _ in 0u64..300 {
rt::push_byte(&mut bb2, b'a');
}
rt::push_byte(&mut bb2, b'!');
let db2 = &bb2[..];
got.clear();
m_bail2.find_all_bytes_into(db2, &mut got);
l2_oracle_find_all(&m_bail2, db2, &mut want);
assert!(l2_spans_eq(&got, &want));
assert!(got.len() == 1 && got[0].lo == 63 && got[0].hi == 65);
Ok(())
});
}

pub(crate) fn l2_teddy_shape(m: &Matcher) -> (bool, bool, u64, bool) {
match &m.teddy {
Some(td) => (td.fat, td.tbl.has_c2, td.count, td.fold),
None => (false, false, 0, false),
}
}

pub(crate) fn l2_teddy_inline_c2(m: &Matcher) -> bool {
match &m.teddy {
Some(td) => td.tbl.inline_c2,
None => false,
}
}

#[test]
fn l2_inline_c2_fatteddy_simd_full_scan_and_prefilter_match_oracle_across_chunk_boundaries() {
rt::testing::check(|| {
let u: Unicode = ascii();
let mut got: Vec<Span> = Vec::new();
let mut want: Vec<Span> = Vec::new();
let pat: Str = Str::lit("ERROR|WARN|NEEDLE_A|svc-07|svc-19|alpha|omega|theta|lambda|delta");
let m: Matcher = Matcher::compile_with_unicode(&pat, &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_wb: Matcher = Matcher::compile_with_unicode(r"\b(ERROR|WARN|NEEDLE_A|svc-07|svc-19|alpha|omega|theta|lambda|delta)\b", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m.has_teddy() && m.teddy_is_full());
assert!(m_wb.has_teddy() && !m_wb.teddy_is_full());
let (fat10, c2_10, n10, fold10) = l2_teddy_shape(&m);
assert!(fat10 && c2_10 && !fold10 && n10 == 10);
let (fat10w, c2_10w, n10w, fold10w) = l2_teddy_shape(&m_wb);
assert!(fat10w && c2_10w && !fold10w && n10w == 10);
let mut b: Bytes = Bytes::with_capacity(1500);
rt::push_bytes(&mut b, "xERROR WARNx NEEDLE_A svc-07 svc-19 alpha omega theta lambda delta ".as_bytes());
for _ in 0u64..30 {
rt::push_bytes(&mut b, "....".as_bytes());
}
rt::push_bytes(&mut b, "ERRORWARN NEEDLE_A! svc-19 alpha-beta omega_theta lambda delta".as_bytes());
for _ in 0u64..20 {
rt::push_bytes(&mut b, "z".as_bytes());
}
rt::push_bytes(&mut b, b"\xc3\xa9alpha\xc3\xa9 \xffomega \xe2\x80\x94theta\xe2\x80\x94 ");
rt::push_bytes(&mut b, "deltaWARN".as_bytes());
let d = &b[..];
for mm in [m.clone(), m_wb.clone()].iter() {
got.clear();
mm.find_all_bytes_into(d, &mut got);
l2_oracle_find_all(mm, d, &mut want);
assert!(l2_spans_eq(&got, &want));
}
let p24: Str = Str::lit("aa0|aa1|aa2|aa3|ab0|ab1|ab2|ab3|ac0|ac1|ac2|ac3|ad0|ad1|ad2|ad3|ae0|ae1|ae2|ae3|af0|af1|ag0|ag1");
let m24: Matcher = Matcher::compile_with_unicode(&p24, &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m24_wb: Matcher = Matcher::compile_with_unicode(r"\b(aa0|aa1|aa2|aa3|ab0|ab1|ab2|ab3|ac0|ac1|ac2|ac3|ad0|ad1|ad2|ad3|ae0|ae1|ae2|ae3|af0|af1|ag0|ag1)\b", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m24.has_teddy() && m24.teddy_is_full());
assert!(m24_wb.has_teddy() && !m24_wb.teddy_is_full());
let (fat24, c2_24, n24, fold24) = l2_teddy_shape(&m24);
assert!(fat24 && c2_24 && !fold24 && n24 == 24 && l2_teddy_inline_c2(&m24));
let (fat24w, c2_24w, n24w, fold24w) = l2_teddy_shape(&m24_wb);
assert!(fat24w && c2_24w && !fold24w && n24w == 24 && l2_teddy_inline_c2(&m24_wb));
let mut b24: Bytes = Bytes::with_capacity(400);
rt::push_bytes(&mut b24, "xx aa0 aa1 ab2 ac3 ad0 ae1 af1 ag1 aa9 xaa0 ab3 ac9 ".as_bytes());
for _ in 0u64..50 {
rt::push_bytes(&mut b24, "....".as_bytes());
}
rt::push_bytes(&mut b24, "ae3 af0 ag0 aa0".as_bytes());
let d24 = &b24[..];
for mm in [m24.clone(), m24_wb.clone()].iter() {
got.clear();
mm.find_all_bytes_into(d24, &mut got);
l2_oracle_find_all(mm, d24, &mut want);
assert!(l2_spans_eq(&got, &want));
}
let err: &[u8] = b"ERROR";
for mm in [m.clone(), m_wb.clone()].iter() {
for len in 0u64..=260 {
let mut s: Bytes = Bytes::with_capacity(len as usize);
for i in 0u64..len {
let ch: u8 = if (i % 11) == 0 {
b'E'
} else if (i % 17) == 0 {
b'a'
} else {
b'.'
};
rt::push_byte(&mut s, ch);
}
if len >= 5 {
for k in 0u64..5 {
s[(len - 5 + k) as usize] = err[k as usize];
}
}
let sd = &s[..];
got.clear();
mm.find_all_bytes_into(sd, &mut got);
l2_oracle_find_all(mm, sd, &mut want);
assert!(l2_spans_eq(&got, &want));
}
}
// Repeat the boundary sweep with the confirmed inline_c2 24-literal set and an in-set suffix.
let suf: &[u8] = b"ag1";
for mm in [m24.clone(), m24_wb.clone()].iter() {
for len in 0u64..=260 {
let mut s: Bytes = Bytes::with_capacity(len as usize);
for i in 0u64..len {
let ch: u8 = if (i % 13) == 0 {
b'a'
} else if (i % 19) == 0 {
b'c'
} else {
b'.'
};
rt::push_byte(&mut s, ch);
}
if len >= 3 {
for k in 0u64..3 {
s[(len - 3 + k) as usize] = suf[k as usize];
}
}
let sd = &s[..];
got.clear();
mm.find_all_bytes_into(sd, &mut got);
l2_oracle_find_all(mm, sd, &mut want);
assert!(l2_spans_eq(&got, &want));
}
}
Ok(())
});
}

#[test]
fn l2_fat_non_inline_teddy_prefilter_simd_scan_matches_oracle_across_32_64_128_boundaries() {
rt::testing::check(|| {
let u: Unicode = ascii();
let mut got: Vec<Span> = Vec::new();
let mut want: Vec<Span> = Vec::new();
let pat: Str = Str::from(r"\b(aa|ab|ac|ad|ae|af|ag|ah|ai|aj|ak|al|am|an|ao|ap)\b");
let m: Matcher = Matcher::compile_with_unicode(&pat, &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m.has_teddy() && !m.teddy_is_full());
let (fat, c2, n, fold) = l2_teddy_shape(&m);
assert!(fat && !c2 && !fold && n == 16 && !l2_teddy_inline_c2(&m));
for len in 0u64..=160 {
let mut s: Bytes = Bytes::with_capacity(len as usize);
for _ in 0..len {
rt::push_byte(&mut s, b'.');
}
if len >= 2 {
s[(len - 2) as usize] = b'a';
s[(len - 1) as usize] = b'k';
}
let sd = &s[..];
got.clear();
m.find_all_bytes_into(sd, &mut got);
l2_oracle_find_all(&m, sd, &mut want);
assert!(l2_spans_eq(&got, &want));
}
let units: &[Str] = &[Str::lit("ak"), Str::lit("ap"), Str::lit("xak"), Str::lit("akx"), Str::lit("akak"), Str::lit("aa"), Str::lit("ac")];
let mut b: Bytes = Bytes::with_capacity(360);
for _ in 0u64..120 {
rt::push_byte(&mut b, b'.');
}
for ui in 0..units.len() as u64 {
rt::push_bytes(&mut b, units[ui as usize].as_bytes());
rt::push_byte(&mut b, b'.');
}
for _ in 0u64..40 {
rt::push_byte(&mut b, b'.');
}
for _ in 0u64..30 {
rt::push_bytes(&mut b, "ab.".as_bytes());
}
let d = &b[..];
got.clear();
m.find_all_bytes_into(d, &mut got);
l2_oracle_find_all(&m, d, &mut want);
assert!(l2_spans_eq(&got, &want));
Ok(())
});
}

pub(crate) fn l2_zero_alloc_find_all(m: &Matcher, hay: &[u8], out: &mut Vec<Span>) -> u64 {
let _budget = AllocBudget::new(0);
out.clear();
m.find_all_bytes_into(hay, out);
out.len() as u64
}

pub(crate) fn l2_write_bytes(dst: &mut Bytes, off: u64, src: &[u8]) {
if off + src.len() as u64 > dst.len() as u64 {
return;
}
for k in 0u64..src.len() as u64 {
dst[(off + k) as usize] = src[k as usize];
}
}

#[test]
fn l2_exact_simd_tail_resume_guards_at_starts_across_32_64_128_256_boundaries() {
rt::testing::check(|| {
let u: Unicode = ascii();
let mut got: Vec<Span> = Vec::new();
let mut want: Vec<Span> = Vec::new();
// Direct at == starts (110 + 20 == 130) and at > starts (125 + 20 == 145 > 130) cases
// where find_all_exact_rare_into exits the 128 B loop past `starts`.
let lit20: Str = Str::lit("abcdefghijklmnopqrst");
let lit20_b: &[u8] = b"abcdefghijklmnopqrst";
let m20: Matcher = Matcher::compile_with_unicode(&lit20, &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m20_fold: Matcher = Matcher::compile_with_unicode("(?i)abcdefghijklmnopqrst", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m20_lead: Matcher = Matcher::compile_with_unicode("abcdefghijklmnopqrst[a-z]*", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
for &pos in [108u64, 110u64, 120u64, 125u64, 127u64, 128u64, 129u64].iter() {
let mut b: Bytes = Bytes::with_capacity(149);
for _ in 0u64..149 {
rt::push_byte(&mut b, b'.');
}
l2_write_bytes(&mut b, pos, lit20_b);
let d = &b[..];
got.clear();
m20.find_all_bytes_into(d, &mut got);
assert!(got.len() == 1 && got[0].lo == pos && got[0].hi == pos + 20);
assert!(m20.is_match_bytes_at(d, 0));
assert!(m20.is_match_bytes_at(d, pos));
assert!(!m20.is_match_bytes_at(d, pos + 1));
assert!(m20_fold.is_match_bytes_at(d, 0));
assert!(!m20_fold.is_match_bytes_at(d, pos + 1));
got.clear();
m20_lead.find_all_bytes_into(d, &mut got);
l2_oracle_find_all(&m20_lead, d, &mut want);
assert!(l2_spans_eq(&got, &want));
}
// Sweep literal lengths (including overlapping and long literals) across exact boundary `starts`.
let lits: [Str; 7] = [Str::lit("aa"), Str::lit("aba"), Str::lit("xyz1234"), Str::lit("0123456789abcdef"), Str::lit("abcdefghijklmnopqrst"), Str::lit("0123456789abcdefghijklmnopqrstuv"), Str::lit("0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKL")];
let start_grid: [u64; 16] = [31, 32, 33, 63, 64, 65, 127, 128, 129, 130, 191, 192, 193, 255, 256, 257];
for li in 0u64..7 {
let lit = &lits[li as usize];
let lb = lit.as_bytes();
let n: u64 = lb.len() as u64;
let m: Matcher = Matcher::compile_with_unicode(lit, &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut mut_fold_b: Bytes = Bytes::with_capacity((n + 4) as usize);
rt::push_bytes(&mut mut_fold_b, "(?i)".as_bytes());
rt::push_bytes(&mut mut_fold_b, lit.as_bytes());
let mf: Matcher = Matcher::compile_with_unicode(&bytes_to_str(&mut_fold_b)?, &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
for si in 0u64..16 {
let starts: u64 = start_grid[si as usize];
let hlen: u64 = starts + n - 1;
let mut b: Bytes = Bytes::with_capacity(hlen as usize);
for _ in 0..hlen {
rt::push_byte(&mut b, b'_');
}
// Absent hit: exercises exact `at == starts` exit without scalar tail.
let d0 = &b[..];
got.clear();
m.find_all_bytes_into(d0, &mut got);
assert_eq!(got.len() as u64, 0);
assert!(!m.is_match_bytes_at(d0, 0));
assert!(!mf.is_match_bytes_at(d0, 0));
// Place a hit at the very last valid start (`starts - 1`) and straddling the 128 B boundary.
if starts > 128 {
l2_write_bytes(&mut b, 127, lb);
let ds = &b[..];
got.clear();
m.find_all_bytes_into(ds, &mut got);
l2_oracle_find_all(&m, ds, &mut want);
assert!(l2_spans_eq(&got, &want));
assert!(m.is_match_bytes_at(ds, 0));
}
l2_write_bytes(&mut b, starts - 1, lb);
if starts >= 64 {
l2_write_bytes(&mut b, 63, lb);
}
let d1 = &b[..];
got.clear();
m.find_all_bytes_into(d1, &mut got);
l2_oracle_find_all(&m, d1, &mut want);
assert!(l2_spans_eq(&got, &want));
assert!(m.is_match_bytes_at(d1, 0));
assert!(mf.is_match_bytes_at(d1, 0));
}
}
// All-overlapping `'a'` run across exact 128..=132 start counts for `"aa"` and `"aba"`.
let m_aa: Matcher = Matcher::compile_with_unicode("aa", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_aba: Matcher = Matcher::compile_with_unicode("aba", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
for hlen in 128u64..=136 {
let mut ba: Bytes = Bytes::with_capacity(hlen as usize);
let mut bb: Bytes = Bytes::with_capacity(hlen as usize);
for i in 0u64..hlen {
rt::push_byte(&mut ba, b'a');
rt::push_byte(&mut bb, if (i & 1) == 0 {
b'a'
} else {
b'b'
});
}
let da = &ba[..];
got.clear();
m_aa.find_all_bytes_into(da, &mut got);
assert_eq!(got.len() as u64, hlen / 2);
let db = &bb[..];
got.clear();
m_aba.find_all_bytes_into(db, &mut got);
l2_oracle_find_all(&m_aba, db, &mut want);
assert!(l2_spans_eq(&got, &want));
}
Ok(())
});
}

#[test]
fn l2_match_dfa_intern_grows_before_each_insertion_on_single_row_fan_out_and_bounds_probing() {
rt::testing::check(|| {
let u: Unicode = ascii();
let arms: Str = Str::lit("a9|b9|c9|d9|e9|f9|g9|h9|i9|j9|k9|l9|m9|n9|o9|p9|q9|r9|s9|t9|u9|v9|w9|x9|y9|z9|A9|B9|C9|D9|E9|F9|G9|H9|I9|J9|K9|L9|M9|N9|O9|P9|Q9|R9|S9|T9|U9|V9|W9|X9");
// Prefix lengths 25..=35 hit `states.len() == 32` (`32 * 2 == 64`, still in the initial
// 64-slot index) immediately before inserting 50 distinct successor states in one row.
for pref in 25u64..=35 {
let mut pb: Bytes = Bytes::with_capacity(200);
for _ in 0..pref {
rt::push_byte(&mut pb, b'0');
}
rt::push_byte(&mut pb, b'(');
rt::push_bytes(&mut pb, arms.as_bytes());
rt::push_byte(&mut pb, b')');
let pat: Str = bytes_to_str(&pb)?;
let m: Matcher = Matcher::compile_with_unicode(&pat, &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m.accepts.len() > 64);
let mut ok1: Bytes = Bytes::with_capacity((pref + 2) as usize);
for _ in 0..pref {
rt::push_byte(&mut ok1, b'0');
}
rt::push_bytes(&mut ok1, "a9".as_bytes());
let mut ok2: Bytes = Bytes::with_capacity((pref + 2) as usize);
for _ in 0..pref {
rt::push_byte(&mut ok2, b'0');
}
rt::push_bytes(&mut ok2, "X9".as_bytes());
let mut bad: Bytes = Bytes::with_capacity((pref + 2) as usize);
for _ in 0..pref {
rt::push_byte(&mut bad, b'0');
}
rt::push_bytes(&mut bad, "Y9".as_bytes());
assert!(matches_bytes(&m, &ok1));
assert!(matches_bytes(&m, &ok2));
assert!(!matches_bytes(&m, &bad));
}
// Direct `intern_cloned` / `intern` growth from a 64-slot table across 120 distinct states,
// plus empty and saturated tables verifying bounded probing never spins.
let mut states: Vec<Vec<u64>> = Vec::new();
let mut index: Vec<u64> = vec![0; 64];
for i in 0u64..120 {
let item: Vec<u64> = vec![i];
let id: u64 = if (i & 1) == 0 {
intern_cloned(&mut states, &mut index, &item)
} else {
intern(&mut states, &mut index, item)
};
assert_eq!(id, i);
}
assert!(index.len() >= 256);
for i in 0u64..120 {
let item: Vec<u64> = vec![i];
assert_eq!(intern_cloned(&mut states, &mut index, &item), i);
}
let mut st_empty: Vec<Vec<u64>> = Vec::new();
let mut idx_empty: Vec<u64> = Vec::new();
assert_eq!(intern_cloned(&mut st_empty, &mut idx_empty, &vec![7]), 0);
let mut idx_full: Vec<u64> = vec![1; 8];
assert_eq!(intern_cloned(&mut st_empty, &mut idx_full, &vec![9]), 1);
assert_eq!(st_empty.len() as u64, 2);
Ok(())
});
}

#[test]
fn l2_find_all_bytes_into_dead_tail_cache_allocates_zero_and_keeps_adv_ab_exact_and_fast() {
rt::testing::check(|| {
let u: Unicode = ascii();
let m_a: Matcher = Matcher::compile_with_unicode("a(b*Z)?", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_ab: Matcher = Matcher::compile_with_unicode("ab([ab]*Z)?", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut out: Vec<Span> = Vec::new();
buf_reserve(&mut out, 20000);
let mut want: Vec<Span> = Vec::new();
// Exact trigger boundary: `a` + 512 `b`s (and with trailing `Z`, plus 2048 `b`s).
let mut ab512: Bytes = Bytes::with_capacity(513);
rt::push_byte(&mut ab512, b'a');
for _ in 0u64..512 {
rt::push_byte(&mut ab512, b'b');
}
let d512 = &ab512[..];
let a0: u64 = heap_allocs();
assert_eq!(l2_zero_alloc_find_all(&m_a, d512, &mut out), 1);
assert_eq!(heap_allocs(), a0);
assert!(out[0].lo == 0 && out[0].hi == 1);
let mut sc: Scratch = m_a.scratch();
let a1: u64 = heap_allocs();
out.clear();
m_a.find_all_bytes_into_scratch(d512, &mut sc, &mut out);
assert!(heap_allocs() == a1 && out.len() == 1);
let mut ab512z: Bytes = Bytes::with_capacity(514);
rt::push_bytes(&mut ab512z, d512);
rt::push_byte(&mut ab512z, b'Z');
let d512z = &ab512z[..];
assert_eq!(l2_zero_alloc_find_all(&m_a, d512z, &mut out), 1);
assert!(out[0].lo == 0 && out[0].hi == 514);
// `ab([ab]*Z)?` vs 8 KiB (`ab` x 4096) and 32 KiB (`ab` x 16384, adaptive stride > 16).
let mut h8k: Bytes = Bytes::with_capacity(8192);
for _ in 0u64..4096 {
rt::push_bytes(&mut h8k, "ab".as_bytes());
}
let d8k = &h8k[..];
let a2: u64 = heap_allocs();
assert_eq!(l2_zero_alloc_find_all(&m_ab, d8k, &mut out), 4096);
assert_eq!(heap_allocs(), a2);
assert!(out[0].lo == 0 && out[0].hi == 2);
assert!(out[4095].lo == 8190 && out[4095].hi == 8192);
l2_oracle_find_all(&m_ab, d8k, &mut want);
assert!(l2_spans_eq(&out, &want));
let mut h32k: Bytes = Bytes::with_capacity(32768);
for _ in 0u64..16384 {
rt::push_bytes(&mut h32k, "ab".as_bytes());
}
let d32k = &h32k[..];
let a3: u64 = heap_allocs();
assert_eq!(l2_zero_alloc_find_all(&m_ab, d32k, &mut out), 16384);
assert_eq!(heap_allocs(), a3);
assert!(out[0].lo == 0 && out[0].hi == 2);
assert!(out[16383].lo == 32766 && out[16383].hi == 32768);
Ok(())
});
}

pub(crate) fn l2_zero_alloc_un_window(m: &Matcher, d: &[u8], from: u64) -> FwdStep {
let _budget = AllocBudget::new(0);
str_un_window(m, d, from)
}

#[test]
fn l2_match_un_and_fwdstep_distinguish_nomatch_match_0_empty_zero_width_std_u64_max_and_overflow() {
rt::testing::check(|| {
let u: Unicode = ascii();
let empty: &[u8] = b"";
// 1. Empty haystack & zero-width matches across plain (direct + compact), range, skip, lead, inner, teddy.
let m_plain: Matcher = Matcher::compile_with_unicode("a*b?", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut m_plain_fb: Matcher = m_plain.clone();
m_plain_fb.un.direct = Vec::new();
let m_need: Matcher = Matcher::compile_with_unicode("ab[0-9]+", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_range: Matcher = Matcher::compile_with_unicode("[a-z]{3}[0-9]{2}", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut m_range_fb: Matcher = m_range.clone();
m_range_fb.un.direct = Vec::new();
let m_skip: Matcher = Matcher::compile_with_unicode("q[0-9]{2}", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_inner: Matcher = Matcher::compile_with_unicode("[a-z0-9._%+-]+@[a-z0-9.-]+\\.[a-z]{2,}", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_teddy: Matcher = Matcher::compile_with_unicode("(alpha|beta)[0-9]+", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_wb: Matcher = Matcher::compile_with_unicode("\\b\\w{3,5}\\b", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut m_wb_fb: Matcher = m_wb.clone();
m_wb_fb.un.direct = Vec::new();
// Zero-width match at start == 0 on empty haystack -> Match(0), never NoMatch.
assert!(str_un_window(&m_plain, empty, 0) == FwdStep::Match(0));
assert!(str_un_window(&m_plain_fb, empty, 0) == FwdStep::Match(0));
assert!(match_un_plain(&m_plain, empty, 0, true) == FwdStep::Match(0));
assert!(match_un_plain(&m_plain_fb, empty, 0, true) == FwdStep::Match(0));
assert!(str_fwd_longest(&m_plain, empty, 0, u64::MAX) == FwdStep::Match(0));
// Non-empty match on empty haystack and from > d.len (including std.u64.MAX) -> NoMatch.
assert!(str_un_window(&m_need, empty, 0) == FwdStep::NoMatch);
assert!(str_un_window(&m_range, empty, 0) == FwdStep::NoMatch);
assert!(str_un_window(&m_range_fb, empty, 0) == FwdStep::NoMatch);
assert!(str_un_window(&m_skip, empty, 0) == FwdStep::NoMatch);
assert!(str_un_window(&m_inner, empty, 0) == FwdStep::NoMatch);
assert!(str_un_window(&m_teddy, empty, 0) == FwdStep::NoMatch);
assert!(str_un_window(&m_wb, empty, 0) == FwdStep::NoMatch);
assert!(str_un_window(&m_wb_fb, empty, 0) == FwdStep::NoMatch);
assert!(str_un_window(&m_plain, b"xyz", u64::MAX) == FwdStep::NoMatch);
assert!(str_un_window(&m_need, b"ab12", u64::MAX) == FwdStep::NoMatch);
assert!(str_un_window(&m_need, b"ab12", 5) == FwdStep::NoMatch);
assert!(str_un_window(&m_plain, b"xyz", 3) == FwdStep::Match(3));
assert!(str_un_window(&m_plain, b"xyz", 0) == FwdStep::Match(0));
// Match starting strictly at 0 -> Match(0) (distinct from NoMatch and Overflow).
assert!(str_un_window(&m_need, b"ab99", 0) == FwdStep::Match(0));
assert!(str_un_window(&m_range, b"abc12", 0) == FwdStep::Match(0));
assert!(str_un_window(&m_range_fb, b"abc12", 0) == FwdStep::Match(0));
assert!(str_un_window(&m_skip, b"q42", 0) == FwdStep::Match(0));
assert!(str_un_window(&m_inner, b"a@b.co", 0) == FwdStep::Match(0));
assert!(str_un_window(&m_teddy, b"alpha1", 0) == FwdStep::Match(0));
assert!(str_un_window(&m_wb, b"cat!", 0) == FwdStep::Match(0));
assert!(str_un_window(&m_wb_fb, b"cat!", 0) == FwdStep::Match(0));
assert!(str_un_window(&m_wb, b"abcdef", 0) == FwdStep::NoMatch);
assert!(str_un_window(&m_wb_fb, b"abcdef", 0) == FwdStep::NoMatch);
// Misses across all prefilter kinds.
assert!(str_un_window(&m_need, b"zzzzzz", 0) == FwdStep::NoMatch);
assert!(str_un_window(&m_range, b"123456789012345678901234567890", 0) == FwdStep::NoMatch);
assert!(str_un_window(&m_range_fb, b"123456789012345678901234567890", 0) == FwdStep::NoMatch);
assert!(str_un_window(&m_skip, b"pppppp", 0) == FwdStep::NoMatch);
assert!(str_un_window(&m_inner, b"no-at-sign-here-at-all-0123456789abcdef", 0) == FwdStep::NoMatch);
assert!(str_un_window(&m_teddy, b"gamma1 delta2", 0) == FwdStep::NoMatch);
// 2. Invalid table guard: bool mode returns NoMatch, window mode returns Overflow.
let mut m_bad_compact: Matcher = m_skip.clone();
m_bad_compact.un.direct = Vec::new();
m_bad_compact.un.trans = Vec::new();
assert!(match_un_plain(&m_bad_compact, b"q42", 0, false) == FwdStep::Overflow);
assert!(match_un_plain(&m_bad_compact, b"q42", 0, true) == FwdStep::NoMatch);
assert!(match_un_skip(&m_bad_compact, b"q42", 0, false) == FwdStep::Overflow);
assert!(match_un_skip(&m_bad_compact, b"q42", 0, true) == FwdStep::NoMatch);
let mut m_bad_direct: Matcher = m_range.clone();
m_bad_direct.un.direct = vec![0; 513];
assert!(match_un_plain(&m_bad_direct, b"abc12", 0, false) == FwdStep::Overflow);
assert!(match_un_plain(&m_bad_direct, b"abc12", 0, true) == FwdStep::NoMatch);
assert!(match_un_range(&m_bad_direct, b"abc12", 0, b'a', 25, false) == FwdStep::Overflow);
assert!(match_un_range(&m_bad_direct, b"abc12", 0, b'a', 25, true) == FwdStep::NoMatch);
assert!(match_un_lead(&m_bad_compact, b"ab99", 0, false) == FwdStep::Overflow);
assert!(match_un_lead(&m_bad_compact, b"ab99", 0, true) == FwdStep::NoMatch);
assert!(match_un_inner_seeded(&m_bad_compact, b"a@b.co", 0, 1, false) == FwdStep::Overflow);
assert!(match_un_inner_seeded(&m_bad_compact, b"a@b.co", 0, 1, true) == FwdStep::NoMatch);
assert!(match_un_inner_seeded(&m_bad_direct, b"a@b.co", 0, 1, false) == FwdStep::Overflow);
assert!(match_un_inner_seeded(&m_bad_direct, b"a@b.co", 0, 1, true) == FwdStep::NoMatch);
if let Some(td) = &m_teddy.teddy {
assert!(match_un_teddy(&m_bad_compact, td, b"alpha1", 0, false) == FwdStep::Overflow);
assert!(match_un_teddy(&m_bad_compact, td, b"alpha1", 0, true) == FwdStep::NoMatch);
} else {
assert!(false);
}
// Trigger inner_ready (>= 32B) with both direct and compact inner-seeded scans.
let mut m_inner_fb: Matcher = m_inner.clone();
m_inner_fb.un.direct = Vec::new();
let inner_hit: &[u8] = b"a@b.co                                  ";
assert!(str_un_window(&m_inner, inner_hit, 0) == FwdStep::Match(0));
assert!(str_un_window(&m_inner_fb, inner_hit, 0) == FwdStep::Match(0));
let inner_mid: &[u8] = b"                                  a@b.co";
assert!(matches!(str_un_window(&m_inner, inner_mid, 0), FwdStep::Match(_)));
assert!(matches!(str_un_window(&m_inner_fb, inner_mid, 0), FwdStep::Match(_)));
let mut m_bad_win2: Matcher = m_wb.clone();
m_bad_win2.un.accepts = vec![0; 2];
assert!(match_un_plain_direct_win2(&m_bad_win2, b"cat", 0) == FwdStep::Overflow);
// 3. Forward step-budget and Teddy 256-byte speculative-budget Overflow vs NoMatch vs Match.
let m_long: Matcher = Matcher::compile_with_unicode("a+Z", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut as80: Bytes = Bytes::with_capacity(81);
for _ in 0u64..80 {
rt::push_byte(&mut as80, b'a');
}
let d80 = &as80[..];
assert!(str_fwd_longest(&m_long, d80, 0, 16) == FwdStep::Overflow);
assert!(str_fwd_longest(&m_long, d80, 0, u64::MAX) == FwdStep::NoMatch);
rt::push_byte(&mut as80, b'Z');
assert!(str_fwd_longest(&m_long, &as80, 0, u64::MAX) == FwdStep::Match(81));
let m_tlong: Matcher = Matcher::compile_with_unicode("(alpha|beta)[a-z]+Z", &u, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut t_buf: Bytes = Bytes::with_capacity(270);
rt::push_bytes(&mut t_buf, "alpha".as_bytes());
for _ in 0u64..10 {
rt::push_byte(&mut t_buf, b'a');
}
assert!(teddy_pf_verify_fwd(&m_tlong, &t_buf, 0) == FwdStep::NoMatch);
for _ in 0u64..255 {
rt::push_byte(&mut t_buf, b'a');
}
assert!(teddy_pf_verify_fwd(&m_tlong, &t_buf, 0) == FwdStep::Overflow);
assert!(teddy_pf_verify_fwd(&m_tlong, b"alphaaaaaaZ", 0) == FwdStep::Match(11));
let empty_ck: &[u64] = &[];
let mut saw_dead: bool = false;
let mut m_bad_fwd: Matcher = m_long.clone();
m_bad_fwd.fwd.trans = Vec::new();
assert!(str_fwd_longest_cached(&m_bad_fwd, b"aZ", 0, empty_ck, DEAD_CK_MIN_SHIFT, &mut saw_dead) == FwdStep::Overflow);
assert!(str_fwd_longest_cached(&m_long, b"aaa", 0, empty_ck, DEAD_CK_MIN_SHIFT, &mut saw_dead) == FwdStep::NoMatch);
assert!(str_fwd_longest_cached(&m_long, b"aaaZ", 0, empty_ck, DEAD_CK_MIN_SHIFT, &mut saw_dead) == FwdStep::Match(4));
// 4. Zero heap allocations across str_un_window returning FwdStep.
let a0: u64 = heap_allocs();
assert!(l2_zero_alloc_un_window(&m_range, b"11111abc12", 0) == FwdStep::Match(5));
assert!(l2_zero_alloc_un_window(&m_range, b"1111199999", 0) == FwdStep::NoMatch);
assert!(l2_zero_alloc_un_window(&m_bad_compact, b"q42", 0) == FwdStep::Overflow);
assert_eq!(heap_allocs(), a0);
Ok(())
});
}

pub(crate) fn l2_scalar_run_eq(d: &[u8], lo_a: [u8; 32], lo_b: [u8; 32], same_ab: bool, min_run: u64, got: &Vec<Span>) -> bool {
let mut want: Vec<Span> = Vec::new();
let mut open: u64 = u64::MAX;
for i in 0u64..d.len() as u64 {
let in_a: bool = ascii_nib_hit(lo_a, d[i as usize]);
let in_b: bool = if same_ab {
in_a
} else {
ascii_nib_hit(lo_b, d[i as usize])
};
if open != u64::MAX {
if !in_b {
if i - open >= min_run {
want.push(Span { lo: open, hi: i });
}
open = if in_a {
i
} else {
u64::MAX
};
}
} else if in_a {
open = i;
}
}
if open != u64::MAX && d.len() as u64 - open >= min_run {
want.push(Span { lo: open, hi: d.len() as u64 });
}
l2_spans_eq(got, &want)
}

#[test]
fn w1_ascii_nibble_run_pike_sole_line_lazy_accel_aho_nibble_skip_and_scanner_walk_parity() {
rt::testing::check(|| {
// 1. ASCII nibble run & skip_idle_nib_wide across 32..=128 boundaries, overlaps, and non-ASCII/ill-formed bytes.
let mut lo_d: [u8; 32] = [0u8; 32];
let mut lo_u: [u8; 32] = [0u8; 32];
let mut lo_l: [u8; 32] = [0u8; 32];
for b in 48u64..58 {
ascii_nib_add(&mut lo_d, b as u8);
}
for b in 65u64..91 {
ascii_nib_add(&mut lo_u, b as u8);
}
for b in 97u64..123 {
ascii_nib_add(&mut lo_l, b as u8);
}
let mut got: Vec<Span> = Vec::new();
let mut b: Bytes = Bytes::with_capacity(140);
for n in 32u64..=128 {
b.clear();
for i in 0u64..n {
let m: u64 = (i * 7 + n) % 19;
if m < 4 {
rt::push_byte(&mut b, (48 + (i % 10)) as u8);
} else if m < 6 {
rt::push_byte(&mut b, (65 + (i % 26)) as u8);
} else if m < 10 {
rt::push_byte(&mut b, (97 + (i % 26)) as u8);
} else if m == 10 {
rt::push_byte(&mut b, 0xc3);
} else if m == 11 {
rt::push_byte(&mut b, 0xa9);
} else if m == 12 {
rt::push_byte(&mut b, 0xff);
} else {
rt::push_byte(&mut b, 46);
}
}
let d = &b[..];
got.clear();
find_all_ascii_run_masks_into(d, lo_d, lo_d, true, 1, &mut got);
assert!(l2_scalar_run_eq(d, lo_d, lo_d, true, 1, &got));
got.clear();
find_all_ascii_run_masks_into(d, lo_d, lo_d, true, 3, &mut got);
assert!(l2_scalar_run_eq(d, lo_d, lo_d, true, 3, &got));
got.clear();
find_all_ascii_run_masks_into(d, lo_u, lo_l, false, 2, &mut got);
assert!(l2_scalar_run_eq(d, lo_u, lo_l, false, 2, &got));
let sk: u64 = skip_idle_nib_wide(d, 0, lo_d);
let mut exp: u64 = d.len() as u64;
for i in 0u64..d.len() as u64 {
if d[i as usize] >= 128 || ascii_nib_hit(lo_d, d[i as usize]) {
exp = i;
break;
}
}
assert_eq!(sk, exp);
}
// 2. PikeVM lazy/greedy accel_kind 6/7 & accel_sole_line: alternation, LF, UTF-8, ill-formed bytes, (?s).
let p_lazy: Pike = pike_unicode("a.*?bc[0-9]+")?;
let p_alt: Pike = pike_unicode("a.*?bc[0-9]+|a")?;
let p_dotall: Pike = pike_unicode("(?s)a.*?bc[0-9]+")?;
assert!(p_lazy.prog.accel_kind == 6 && p_lazy.prog.accel_sole_line);
assert!(p_alt.prog.accel_kind == 6 && !p_alt.prog.accel_sole_line);
assert!(p_dotall.prog.accel_kind == 7 && !p_dotall.prog.accel_sole_line);
let mut wl: PikeWork = p_lazy.work();
let mut wa: PikeWork = p_alt.work();
let mut wd: PikeWork = p_dotall.work();
let s1: Str = Str::lit("xx a 1234567890123456789012345678901234567890\nbc9 a bc7");
assert!(matches!(find_first_bytes(&p_lazy, &mut wl, s1.as_bytes(), 0), Some(Span { lo: 50, hi: 55 })));
assert!(matches!(find_first_bytes(&p_alt, &mut wa, s1.as_bytes(), 0), Some(Span { lo: 3, hi: 4 })));
assert!(matches!(find_first_bytes(&p_dotall, &mut wd, s1.as_bytes(), 0), Some(Span { lo: 3, hi: 49 })));
let mut bad: Bytes = Bytes::new();
rt::push_bytes(&mut bad, "a".as_bytes());
rt::push_byte(&mut bad, 0xff);
rt::push_bytes(&mut bad, "bc1 abc2".as_bytes());
assert!(matches!(find_first_bytes(&p_lazy, &mut wl, &bad, 0), Some(Span { lo: 6, hi: 10 })));
// 3. Aho-Corasick ASCII nibble skip (plain + folded) and non-ASCII disable.
let mut ns: Vec<Str> = Vec::new();
for k in 0u64..70 {
ns.push(rt::text(&[&"q", &k, &"x"]));
}
ns.push(Str::lit("m_hit"));
ns.push(Str::lit("n_hit"));
ns.push(Str::lit("p_hit"));
ns.push(Str::lit("r_hit"));
let ac_p: AhoCorasick = match aho_build(&ns) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
let ac_f: AhoCorasick = match aho_build_fold(&ns, true) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
assert!(ac_p.first_nib_ok && ac_f.first_nib_ok);
let pad: Str = Str::lit("........................................");
assert!(matches!(ac_p.find_bytes_at(rt::text(&[&pad, &"m_hit.."]).as_bytes(), 0), Some(Span { lo: 40, hi: 45 })));
assert!(matches!(ac_p.find_bytes_at(rt::text(&[&pad, &"M_HIT.."]).as_bytes(), 0), None));
assert!(matches!(ac_f.find_bytes_at(rt::text(&[&pad, &"M_HIT.."]).as_bytes(), 0), Some(Span { lo: 40, hi: 45 })));
let u_ns: Vec<Str> = vec![Str::lit("a1"), Str::lit("b1"), Str::lit("c1"), Str::lit("d1"), Str::lit("é1")];
let ac_u: AhoCorasick = match aho_build(&u_ns) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
assert!(!ac_u.first_nib_ok);
assert!(matches!(ac_u.find_bytes_at(rt::text(&[&pad, &"é1"]).as_bytes(), 0), Some(Span { lo: 40, hi: 43 })));
// 4. Scanner walk ASCII fast path vs UTF-8, truncated open piece, and ill-formed byte.
let sc: Compiled = pattern_unicode("\\p{L}+|[\\s\\S]")?;
assert_eq!(&*pieces(&sc, "abc_é東😀!"), "abc|_|é東|😀|!");
let mut tr: Bytes = Bytes::new();
rt::push_bytes(&mut tr, "hi".as_bytes());
rt::push_byte(&mut tr, 0xc3);
assert_eq!(end(&scanner(&sc), &tr, 0), 2);
assert!(matches!(end_open(&scanner(&sc), &tr, 2), Cut::Pending));
Ok(())
});
}

#[test]
fn w2_aho_flat_fold_mirror_nib_freq_gate_and_4x_unroll_boundaries() {
rt::testing::check(|| {
// 26-letter alphabet exceeds nib_freq (1200), disabling nibble skip and hitting the 4x unroll.
let alpha: [Str; 26] = [Str::lit("a_0"), Str::lit("b_1"), Str::lit("c_2"), Str::lit("d_3"), Str::lit("e_4"), Str::lit("f_5"), Str::lit("g_6"), Str::lit("h_7"), Str::lit("i_8"), Str::lit("j_9"), Str::lit("k_0"), Str::lit("l_1"), Str::lit("m_2"), Str::lit("n_3"), Str::lit("o_4"), Str::lit("p_5"), Str::lit("q_6"), Str::lit("r_7"), Str::lit("s_8"), Str::lit("t_9"), Str::lit("u_0"), Str::lit("v_1"), Str::lit("w_2"), Str::lit("x_3"), Str::lit("y_4"), Str::lit("z_5")];
let mut ns: Vec<Str> = Vec::with_capacity(26);
for i in 0u64..26 {
ns.push(alpha[i as usize].clone());
}
let ac_p: AhoCorasick = match aho_build_fold(&ns, false) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
let ac_f: AhoCorasick = match aho_build_fold(&ns, true) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
assert!(!ac_p.first_nib_ok && !ac_f.first_nib_ok);
// Match at every offset 0..=11 (all mod-4 phases) plus lengths 0..=2.
assert!(matches!(ac_f.find_bytes_at(b"", 0), None));
assert!(matches!(ac_f.find_bytes_at(b"A_", 0), None));
let mut b: Bytes = Bytes::new();
for off in 0u64..12 {
b.clear();
for _k in 0..off {
rt::push_byte(&mut b, 46);
}
rt::push_bytes(&mut b, "M_2..".as_bytes());
assert!(matches!(ac_p.find_bytes_at(&b, 0), None));
match ac_f.find_bytes_at(&b, 0) {
Some(sp) => { assert!(sp.lo == off && sp.hi == off + 3); },
None => { assert!(false); },
}
}
// Single-letter folded prefix (first_n == 0 when fold) routes through AhoCorasick.find_plain with A..Z mirrored.
let ps: Vec<Str> = vec![Str::lit("alpha"), Str::lit("anchor")];
let ac_pf: AhoCorasick = match aho_build_fold(&ps, true) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
assert!(ac_pf.fold && ac_pf.first_n == 0 && ac_pf.first_nib_ok);
assert!(matches!(ac_pf.find_bytes_at(b"........................................AnChOr!", 0), Some(Span { lo: 40, hi: 46 })));
// Leftmost-first tie-breaking preserved under 4x unroll and folding.
let mut ov: Vec<Str> = Vec::with_capacity(28);
for i in 0u64..26 {
ov.push(alpha[i as usize].clone());
}
ov.push(Str::lit("ab"));
ov.push(Str::lit("abc"));
let ac_ov: AhoCorasick = match aho_build_fold(&ov, true) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
assert!(matches!(ac_ov.find_bytes_at(b"....ABC", 0), Some(Span { lo: 4, hi: 6 })));
// Direct Pure coverage of find_all_ascii_run_range_into (hi_bail, max_run, from > 0) and ascii_run_chain_ok.
let mut lo_w: [u8; 32] = [0u8; 32];
for c in 97u64..123 {
ascii_nib_add(&mut lo_w, c as u8);
}
let mut out: Vec<Span> = Vec::new();
let mut rb: Bytes = Bytes::new();
for _i in 0u64..27 {
rt::push_byte(&mut rb, 32);
}
rt::push_bytes(&mut rb, "abcde".as_bytes());
rt::push_byte(&mut rb, 0xc3);
rt::push_byte(&mut rb, 0xa9);
assert!(find_all_ascii_run_range_into(&rb, 0, lo_w, lo_w, true, 5, 5, true, &mut out) == 27 && out.is_empty());
let r2: Str = Str::lit("................................ ab abcd abcdef");
out.clear();
assert_eq!(find_all_ascii_run_range_into(r2.as_bytes(), 4, lo_w, lo_w, true, 2, 4, true, &mut out), r2.len() as u64 + 1);
assert!(out.len() == 2 && out[0].lo == 33 && out[1].hi == 40);
let mut ft: [u16; 768] = [DDEAD_ENTRY; 768];
for c in 97u64..123 {
ft[(512 + c) as usize] = 0xc200;
}
assert!(ascii_run_chain_ok(&ft[..768], lo_w, 2, 3, 2, 0xc000, 0xc200));
ft[512 + 97] = 0x8200;
assert!(!ascii_run_chain_ok(&ft[..768], lo_w, 2, 3, 2, 0xc000, 0xc200));
Ok(())
});
}

#[test]
fn w2_ascii_unicode_run_simd_word_bounds_utf8_bail_and_guard_discrimination() {
rt::testing::check(|| {
let opts_u = CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default };
let opts_a = CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default };
let m_d = Matcher::compile("\\d+", opts_u)?;
let m_w5 = Matcher::compile("\\b\\w{5}\\b", opts_u)?;
let m_w24 = Matcher::compile("\\b\\w{2,4}\\b", opts_u)?;
let m_a5 = Matcher::compile("[a-z]{5,}", opts_u)?;
let m_l5 = Matcher::compile("\\p{L}{5,}", opts_u)?;
let m_ti = Matcher::compile("\\p{Lu}\\p{Ll}+", opts_u)?;
let m_eol = Matcher::compile("(?m)[a-z]{5,}$", opts_u)?;
let m_sub = Matcher::compile("\\b[a-z]{5}\\b", opts_a)?;
let mut out: Vec<Span> = Vec::new();
// 1. \b\w{5}\b: exact 5 at byte 27..32 immediately followed by multi-byte UTF-8 word char (6 chars -> miss).
let mut b: Bytes = Bytes::new();
for _i in 0u64..27 {
rt::push_byte(&mut b, 32);
}
rt::push_bytes(&mut b, "abcde".as_bytes());
rt::push_byte(&mut b, 0xc3);
rt::push_byte(&mut b, 0xa9); // "abcdeé"
rt::push_bytes(&mut b, " 12345 héllo 123456 xy".as_bytes());
let d1 = &b[..];
out.clear();
m_w5.find_all_bytes_into(d1, &mut out);
// Expect "12345" (35..40) and "héllo" (41..47); NOT "abcde", NOT "123456".
assert!(out.len() == 2 && (out[0].lo == 35 && out[0].hi == 40) && (out[1].lo == 41 && out[1].hi == 47));
// 2. \d+ across 32-byte boundary with ill-formed byte and Arabic-Indic digit (U+0661 = D9 A1).
let mut b2: Bytes = Bytes::new();
for _i in 0u64..30 {
rt::push_byte(&mut b2, 46);
}
rt::push_bytes(&mut b2, "12".as_bytes());
rt::push_byte(&mut b2, 0xff);
rt::push_bytes(&mut b2, "34 ".as_bytes());
rt::push_byte(&mut b2, 0xd9);
rt::push_byte(&mut b2, 0xa1);
for _i in 0u64..160 {
rt::push_byte(&mut b2, 46);
}
rt::push_bytes(&mut b2, "99".as_bytes());
out.clear();
m_d.find_all_bytes_into(&b2, &mut out);
assert!(out.len() == 4 && (out[0].lo == 30 && out[0].hi == 32) && (out[1].lo == 33 && out[1].hi == 35));
assert!((out[2].lo == 36 && out[2].hi == 38) && (out[3].lo == 198 && out[3].hi == 200));
// 3. \p{L}{5,} vs [a-z]{5,}: "abcdé" matches \p{L}{5,} (6 bytes) and not [a-z]{5,}.
let s3: Str = Str::lit("................................ abcd abcdé abcde abcdef");
out.clear();
m_a5.find_all_bytes_into(s3.as_bytes(), &mut out);
assert!(out.len() == 2 && (out[0].lo == 45 && out[0].hi == 50) && (out[1].lo == 51 && out[1].hi == 57));
out.clear();
m_l5.find_all_bytes_into(s3.as_bytes(), &mut out);
assert!(out.len() == 3 && (out[0].lo == 38 && out[0].hi == 44));
// 4. \p{Lu}\p{Ll}+ dense UTF-8 bailout to direct DFA and ASCII re-match.
let s4: Str = Str::lit("ééé Aé ééé Éa ééé Hello ................................ World");
out.clear();
m_ti.find_all_bytes_into(s4.as_bytes(), &mut out);
assert!(out.len() == 4 && (out[0].lo == 7 && out[0].hi == 10) && (out[3].lo == 68 && out[3].hi == 73));
// 5. \b\w{2,4}\b bounds.
let s5: Str = Str::lit("................................ a ab abc abcd abcde 99");
out.clear();
m_w24.find_all_bytes_into(s5.as_bytes(), &mut out);
assert!(out.len() == 4 && (out[0].lo == 35 && out[0].hi == 37) && (out[3].lo == 53 && out[3].hi == 55));
// 6. Negative guards: (?m)[a-z]{5,}$ must not match mid-line; \b[a-z]{5}\b must not match 1abcde.
let s6: Str = Str::lit("................................ hello world\n1abcde abcde");
out.clear();
m_eol.find_all_bytes_into(s6.as_bytes(), &mut out);
assert!(out.len() == 2 && (out[0].lo == 39 && out[0].hi == 44) && (out[1].lo == 52 && out[1].hi == 57));
out.clear();
m_sub.find_all_bytes_into(s6.as_bytes(), &mut out);
assert!(out.len() == 3 && (out[2].lo == 52 && out[2].hi == 57));
// 7. 128 B backoff re-entry + 2-bail handoff (start_at > 0) + left-adjacent "éabcde" for \b\w{5}\b and \p{Lu}\p{Ll}+.
let mut bw: Bytes = Bytes::new();
for _i in 0u64..10 {
rt::push_byte(&mut bw, 32);
}
rt::push_byte(&mut bw, 0xc3);
rt::push_byte(&mut bw, 0xa9);
rt::push_bytes(&mut bw, " hello ".as_bytes());
for _i in 0u64..120 {
rt::push_byte(&mut bw, 32);
}
rt::push_bytes(&mut bw, "world  delta ".as_bytes());
for _i in 0u64..25 {
rt::push_byte(&mut bw, 32);
}
rt::push_byte(&mut bw, 0xc3);
rt::push_byte(&mut bw, 0xa9);
rt::push_bytes(&mut bw, "abcde ".as_bytes());
rt::push_byte(&mut bw, 0xc3);
rt::push_byte(&mut bw, 0xa9);
rt::push_bytes(&mut bw, "1234 apple ".as_bytes());
for _i in 0u64..200 {
rt::push_byte(&mut bw, 32);
}
rt::push_bytes(&mut bw, "zebra".as_bytes());
out.clear();
m_w5.find_all_bytes_into(&bw, &mut out);
assert!(out.len() == 6 && out[0].lo == 13 && out[0].hi == 18 && out[1].lo == 139 && out[1].hi == 144);
assert!(out[2].lo == 146 && out[2].hi == 151 && out[3].lo == 185 && out[3].hi == 191);
assert!(out[4].lo == 192 && out[4].hi == 197 && out[5].lo == 398 && out[5].hi == 403);
let mut bt: Bytes = Bytes::new();
for _i in 0u64..10 {
rt::push_byte(&mut bt, 32);
}
rt::push_byte(&mut bt, 0xc3);
rt::push_byte(&mut bt, 0xa9);
rt::push_bytes(&mut bt, " First ".as_bytes());
for _i in 0u64..120 {
rt::push_byte(&mut bt, 32);
}
rt::push_bytes(&mut bt, "Second  Third ".as_bytes());
for _i in 0u64..25 {
rt::push_byte(&mut bt, 32);
}
rt::push_byte(&mut bt, 0xc3);
rt::push_byte(&mut bt, 0xa9);
rt::push_bytes(&mut bt, "Hello ".as_bytes());
rt::push_byte(&mut bt, 0xc3);
rt::push_byte(&mut bt, 0x89);
rt::push_bytes(&mut bt, "abcde ".as_bytes());
rt::push_byte(&mut bt, 0xc3);
rt::push_byte(&mut bt, 0xa9);
rt::push_bytes(&mut bt, "abcde ".as_bytes());
for _i in 0u64..200 {
rt::push_byte(&mut bt, 32);
}
rt::push_bytes(&mut bt, "World".as_bytes());
assert!(m_w5.un.direct.len() >= 512 && m_ti.un.direct.len() >= 512);
out.clear();
m_ti.find_all_bytes_into(&bt, &mut out);
assert!(out.len() == 6 && out[0].lo == 13 && out[0].hi == 18 && out[1].lo == 139 && out[1].hi == 145);
assert!(out[2].lo == 147 && out[2].hi == 152 && out[3].lo == 180 && out[3].hi == 185);
assert!(out[4].lo == 186 && out[4].hi == 193 && out[5].lo == 402 && out[5].hi == 407);
// 8. Left-adjacent "éabcde" directly at a 32-byte block boundary.
let mut bl: Bytes = Bytes::new();
for _i in 0u64..32 {
rt::push_byte(&mut bl, 32);
}
rt::push_byte(&mut bl, 0xc3);
rt::push_byte(&mut bl, 0xa9);
rt::push_bytes(&mut bl, "abcde abcde".as_bytes());
out.clear();
m_w5.find_all_bytes_into(&bl, &mut out);
assert!(out.len() == 1 && out[0].lo == 40 && out[0].hi == 45);
out.clear();
m_l5.find_all_bytes_into(&bl, &mut out);
assert!(out.len() == 2 && out[0].lo == 32 && out[0].hi == 39 && out[1].lo == 40 && out[1].hi == 45);
Ok(())
});
}

#[test]
fn w2_lead_byte_lead_fold_dead_tail_bailout_and_slow_2_thread_parity() {
rt::testing::check(|| {
let opts_u = CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default };
let opts_a = CompileOptions { unicode: false, budget: BudgetMode::Runtime, ucp: false, word: false, longest: false, dialect: Dialect::Default };
let mut out: Vec<Span> = Vec::new();
// 1. <[^>]{1,20}> builds fwd.direct even when unanchored flat DFA blew budget.
let m_tag = Matcher::compile("<[^>]{1,20}>", opts_u)?;
assert!(!m_tag.has_flat_dfa() && m_tag.fwd.direct.len() >= 512);
let st: Str = Str::lit("x <> <a1> <café> <<ok> <12345678901234567890> <123456789012345678901> <unclosed");
out.clear();
m_tag.find_all_bytes_into(st.as_bytes(), &mut out);
assert!(out.len() == 4 && (out[0].lo == 5 && out[0].hi == 9) && (out[1].lo == 10 && out[1].hi == 17));
assert!((out[2].lo == 18 && out[2].hi == 23) && (out[3].lo == 24 && out[3].hi == 46));
// 2. Single-letter folded lead vs non-folded 2-byte lead and #hex with inner prefilter.
let m_f1 = Matcher::compile("[aA][0-9]+", opts_a)?;
let m_2b = Matcher::compile("[ab][0-9]+", opts_a)?;
let m_hex = Matcher::compile("#[0-9a-fA-F]{6}", opts_u)?;
out.clear();
m_f1.find_all_bytes_into(b"x a1 A2 b3 B4", &mut out);
assert_eq!(out.len() as u64, 2);
out.clear();
m_2b.find_all_bytes_into(b"x a1 A2 b3 B4", &mut out);
assert!(out.len() == 2 && (out[1].lo == 8 && out[1].hi == 10));
out.clear();
m_hex.find_all_bytes_into(b"no #12345 #1a2B3c #g00000", &mut out);
assert!(out.len() == 1 && (out[0].lo == 10 && out[0].hi == 17));
// 3. DEAD_CK_TRIGGER bailout after an earlier match, at cand == 0, and with un-emitted pending best.
let m_bail = Matcher::compile("a(?:x|y)*c", opts_a)?;
assert!(matches!(m_bail.lead, LeadSkip::None) && m_bail.fwd.direct.len() >= 512 && m_bail.un.direct.len() >= 512);
let mut bb: Bytes = Bytes::new();
rt::push_bytes(&mut bb, "ac a".as_bytes());
for _j in 0u64..600 {
rt::push_byte(&mut bb, 120);
}
rt::push_bytes(&mut bb, "b axc".as_bytes());
out.clear();
m_bail.find_all_bytes_into(&bb, &mut out);
assert!(out.len() == 2 && (out[0].lo == 0 && out[0].hi == 2) && (out[1].lo == 606 && out[1].hi == 609));
let mut bb0: Bytes = Bytes::new();
rt::push_bytes(&mut bb0, "a".as_bytes());
for _j in 0u64..600 {
rt::push_byte(&mut bb0, 120);
}
rt::push_bytes(&mut bb0, "b axc".as_bytes());
out.clear();
m_bail.find_all_bytes_into(&bb0, &mut out);
assert!(out.len() == 1 && out[0].lo == 603 && out[0].hi == 606);
let m_best = Matcher::compile("a(?:x+c)?", opts_a)?;
assert!(matches!(m_best.lead, LeadSkip::None) && m_best.fwd.direct.len() >= 512);
let mut bp: Bytes = Bytes::new();
rt::push_bytes(&mut bp, "z a".as_bytes());
for _j in 0u64..600 {
rt::push_byte(&mut bp, 120);
}
rt::push_bytes(&mut bp, "b axc".as_bytes());
out.clear();
m_best.find_all_bytes_into(&bp, &mut out);
assert!(out.len() == 2 && out[0].lo == 2 && out[0].hi == 3 && out[1].lo == 605 && out[1].hi == 608);
// 4. LeadSkip.Fold { full: false }: [Tt]he\b, (?-u)(?i)foo[0-9]+, and folded DEAD_CK_TRIGGER bailout.
let m_the = Matcher::compile("[Tt]he\\b", opts_u)?;
out.clear();
m_the.find_all_bytes_into("The the THE them theé the".as_bytes(), &mut out);
assert!(out.len() == 3 && (out[0].lo == 0 && out[0].hi == 3) && (out[1].lo == 4 && out[1].hi == 7) && (out[2].lo == 23 && out[2].hi == 26));
let m_foo = Matcher::compile("(?-u)(?i)foo[0-9]+", opts_u)?;
assert!(matches!(m_foo.lead, LeadSkip::Fold { full: false, .. }) && m_foo.fwd.direct.len() >= 512);
out.clear();
m_foo.find_all_bytes_into(b".. foo1 FOO23 fOo bar Foo9", &mut out);
assert!(out.len() == 3 && out[0].lo == 3 && out[0].hi == 7 && out[1].lo == 8 && out[1].hi == 13 && out[2].lo == 22 && out[2].hi == 26);
let m_fb = Matcher::compile("(?-u)(?i)foo(?:x|y)*c", opts_u)?;
assert!(matches!(m_fb.lead, LeadSkip::Fold { full: false, .. }) && m_fb.fwd.direct.len() >= 512);
let mut bf: Bytes = Bytes::new();
rt::push_bytes(&mut bf, "fooc Foo".as_bytes());
for _j in 0u64..600 {
rt::push_byte(&mut bf, 120);
}
rt::push_bytes(&mut bf, "b fOoxc".as_bytes());
out.clear();
m_fb.find_all_bytes_into(&bf, &mut out);
assert!(out.len() == 2 && out[0].lo == 0 && out[0].hi == 4 && out[1].lo == 610 && out[1].hi == 615);
// 5. Slow 2-thread shifted ftrans path: 72-arm (?i) alternation with one class arm so it
// stays off the wide Aho-Corasick path (younger-only accept, 3-thread break, !use_ft).
let mut pat = Str::lit("(?i)abcd|bcd|cd|ab|zz[0-9]q");
for k in 0u64..67 {
pat.push_str(&rt::text(&[&"|zz", &k, &"q"]));
}
let m_slow = Matcher::compile(&pat, opts_a)?;
assert!(matches!(m_slow.wide, None));
let ss: Str = Str::lit("................................................................ xx AB abcd BCD cD xx");
out.clear();
m_slow.find_all_bytes_into(ss.as_bytes(), &mut out);
assert!(out.len() == 4 && (out[0].lo == 68 && out[0].hi == 70) && (out[1].lo == 71 && out[1].hi == 75));
assert!((out[2].lo == 76 && out[2].hi == 79) && (out[3].lo == 80 && out[3].hi == 82));
// Younger-only match (pqrx|qr on PQRz vs PQRX) and 3-thread break (abcdz|bcdy|cd on ABCD/ABCDZ/ABCDY).
let mut pat2 = Str::lit("(?i)pqrx|qr|abcdz|bcdy|cd|zz[0-9]q");
for k in 0u64..67 {
pat2.push_str(&rt::text(&[&"|zz", &k, &"q"]));
}
let m_ov = Matcher::compile(&pat2, opts_a)?;
assert!(matches!(m_ov.wide, None));
assert!(m_ov.accepts.len() > 64 && m_ov.un.trans.is_empty() && !m_ov.fwd.trans.is_empty() && matches!(m_ov.lead, LeadSkip::None) && matches!(m_ov.inner, InnerSkip::None) && matches!(m_ov.teddy, None));
let s_ov: Str = Str::lit("................................................................ PQRz PQRX ABCD ABCDZ ABCDY xxxx");
out.clear();
m_ov.find_all_bytes_into(s_ov.as_bytes(), &mut out);
assert!(out.len() == 5 && out[0].lo == 66 && out[0].hi == 68 && out[1].lo == 70 && out[1].hi == 74);
assert!(out[2].lo == 77 && out[2].hi == 79 && out[3].lo == 80 && out[3].hi == 85 && out[4].lo == 87 && out[4].hi == 91);
// Single-shot find / find_at and d.len() < 64 exercise the restored !use_ft 1-thread next_sl path.
assert!(l2_span_eq(find(&m_ov, &s_ov), Some(Span { lo: 66, hi: 68 })));
assert!(l2_span_eq(find_at(&m_ov, &s_ov, 68), Some(Span { lo: 70, hi: 74 })));
assert!(l2_span_eq(find_at(&m_ov, &s_ov, 74), Some(Span { lo: 77, hi: 79 })));
assert!(l2_span_eq(find_at(&m_ov, &s_ov, 92), None));
assert!(l2_span_eq(find(&m_ov, "....PQRz.."), Some(Span { lo: 5, hi: 7 })));
out.clear();
m_ov.find_all_bytes_into(b".. PQRz PQRX ABCD ABCDY ..", &mut out);
assert!(out.len() == 4 && out[0].lo == 4 && out[0].hi == 6 && out[1].lo == 8 && out[1].hi == 12);
assert!(out[2].lo == 15 && out[2].hi == 17 && out[3].lo == 19 && out[3].hi == 23);
Ok(())
});
}

#[test]
fn find_all_reuses_prog_lead_when_unanchored_dfa_overflows_and_matches_find_all_slow_into() {
rt::testing::check(|| {
let opts_rt = CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default };
let mut out_fast: Vec<Span> = Vec::new();
let mut out_slow: Vec<Span> = Vec::new();
// 1. Forward-only exact-lead DFA whose unanchored table overflowed while `fwd` stayed flat.
let m_bd: Matcher = Matcher::compile("Sherlock.{0,20}Holmes", opts_rt)?;
assert!(!m_bd.has_flat_dfa() && m_bd.un.trans.is_empty() && !m_bd.fwd.trans.is_empty());
assert!(matches!(m_bd.lead, LeadSkip::None) && matches!(m_bd.prog.lead, LeadSkip::Exact { full: false, .. }));
let mut hb: Bytes = Bytes::with_capacity(400);
for _ in 0u64..40 {
rt::push_byte(&mut hb, b'.');
}
rt::push_bytes(&mut hb, "S k SS kk S.".as_bytes());
for _ in 0u64..68 {
rt::push_byte(&mut hb, b'.');
}
rt::push_bytes(&mut hb, "Sherlock Holmes".as_bytes()); // 120..135, straddles the 128-byte chunk edge
for _ in 0u64..20 {
rt::push_byte(&mut hb, b'.');
}
rt::push_bytes(&mut hb, "Sherlock".as_bytes());
for _ in 0u64..25 {
rt::push_byte(&mut hb, b'x');
}
rt::push_bytes(&mut hb, "Holmes".as_bytes()); // too far (> 20), no match
for _ in 0u64..10 {
rt::push_byte(&mut hb, b'.');
}
rt::push_bytes(&mut hb, "Sherlock".as_bytes());
for _ in 0u64..15 {
rt::push_byte(&mut hb, b'a');
}
rt::push_bytes(&mut hb, "Sherlock Holmes".as_bytes()); // first misses, second matches
for _ in 0u64..22 {
rt::push_byte(&mut hb, b'.');
}
rt::push_bytes(&mut hb, "Sherlock ".as_bytes());
rt::push_byte(&mut hb, 0xc3);
rt::push_byte(&mut hb, 0xa9); // "é", one scalar inside .{0,20}
rt::push_bytes(&mut hb, " Holmes".as_bytes());
for _ in 0u64..16 {
rt::push_byte(&mut hb, b'.');
}
rt::push_bytes(&mut hb, "Sherlock ".as_bytes());
rt::push_byte(&mut hb, 0xff);
rt::push_bytes(&mut hb, " Holmes".as_bytes()); // invalid UTF-8, no match
for _ in 0u64..55 {
rt::push_byte(&mut hb, b'.');
}
rt::push_bytes(&mut hb, "Sherlock Holmes".as_bytes()); // trailing tail match
for _ in 0u64..5 {
rt::push_byte(&mut hb, b'.');
}
let hay = &hb[..];
assert_eq!(hay.len() as u64, 390);
m_bd.find_all_bytes_into(hay, &mut out_fast);
find_all_slow_into(&m_bd, hay, false, &mut out_slow);
assert!(out_fast.len() == 4 && out_slow.len() == 4);
for i in 0..out_fast.len() as u64 {
let sf: Span = out_fast[i as usize];
let ss: Span = out_slow[i as usize];
assert!(sf.lo == ss.lo && sf.hi == ss.hi);
}
assert!(out_fast[0].lo == 120 && out_fast[0].hi == 135);
assert!(out_fast[1].lo == 227 && out_fast[1].hi == 242);
assert!(out_fast[2].lo == 264 && out_fast[2].hi == 282);
assert!(out_fast[3].lo == 370 && out_fast[3].hi == 385);
let fields: (u64, u8, u64, u8) = match m_bd.prog.lead {
LeadSkip::Exact { o1, c1, o2, c2, .. } => (o1, c1, o2, c2),
_ => {
assert!(false);
(0, 0, 0, 0)
},
};
let (o1, c1, o2, c2) = fields;
let mut direct: Vec<Span> = Vec::new();
let resume: u64 = find_all_lead_exact_into(&m_bd, hay, o1, c1, o2, c2, &mut direct);
assert!(resume > hay.len() as u64);
assert_eq!(direct.len() as u64, out_fast.len() as u64);
for i in 0..direct.len() as u64 {
assert!(direct[i as usize].lo == out_fast[i as usize].lo && direct[i as usize].hi == out_fast[i as usize].hi);
}
// 2. Word-boundary forward-only exact lead (`word_start == 2` lanes).
let m_wb: Matcher = Matcher::compile("\\bSherlock.{0,20}Holmes\\b", opts_rt)?;
assert!(!m_wb.has_flat_dfa() && m_wb.un.trans.is_empty() && !m_wb.fwd.trans.is_empty() && m_wb.word_start == 2);
assert!(matches!(m_wb.lead, LeadSkip::None) && matches!(m_wb.prog.lead, LeadSkip::Exact { full: false, .. }));
let mut wb: Bytes = Bytes::with_capacity(240);
for _ in 0u64..40 {
rt::push_byte(&mut wb, b'.');
}
let r1: u64 = wb.len() as u64;
rt::push_bytes(&mut wb, "xSherlock Holmes .. ".as_bytes()); // rejects: preceded by word byte
let r2: u64 = wb.len() as u64;
rt::push_bytes(&mut wb, "Sherlock Holmesx .. ".as_bytes()); // rejects: followed by word byte
let pos_good: u64 = wb.len() as u64;
rt::push_bytes(&mut wb, "Sherlock Holmes .. ".as_bytes());
let pos_hyph: u64 = wb.len() as u64;
rt::push_bytes(&mut wb, "Sherlock-and-Holmes! .. ".as_bytes());
rt::push_byte(&mut wb, 0xff);
rt::push_bytes(&mut wb, "Sherlock Holmes".as_bytes());
rt::push_byte(&mut wb, 0xff);
for _ in 0u64..24 {
rt::push_byte(&mut wb, b'.');
}
let whay = &wb[..];
assert_eq!(whay.len() as u64, 164);
out_fast.clear();
out_slow.clear();
m_wb.find_all_bytes_into(whay, &mut out_fast);
find_all_slow_into(&m_wb, whay, false, &mut out_slow);
assert_eq!(out_fast.len() as u64, out_slow.len() as u64);
let mut hit_good: bool = false;
let mut hit_hyph: bool = false;
for i in 0..out_fast.len() as u64 {
let sf: Span = out_fast[i as usize];
let ss: Span = out_slow[i as usize];
assert!(sf.lo == ss.lo && sf.hi == ss.hi);
assert!(sf.lo != r1 + 1 && sf.lo != r2);
if sf.lo == pos_good && sf.hi == pos_good + 15 {
hit_good = true;
}
if sf.lo == pos_hyph && sf.hi == pos_hyph + 19 {
hit_hyph = true;
}
}
assert!(hit_good && hit_hyph);
// Plain `\b` has `ill_prev_word == false` — only `-w` / `\b{start-half}` sets it — so
// the stray `0xff` acts as a non-word byte and `0xff Sherlock Holmes 0xff` matches
// identically in both `find_all_bytes_into` and `find_all_slow_into`.
assert_eq!(out_fast.len() as u64, 3);
// 3. 256-byte speculative bail-out resumes both at cand == 0 and cand > 0.
let m_bail: Matcher = Matcher::compile("Sherlock.{0,20}Holmes[a-z]*!", opts_rt)?;
assert!(matches!(m_bail.lead, LeadSkip::None));
assert!(!m_bail.has_flat_dfa() && m_bail.un.trans.is_empty() && !m_bail.fwd.trans.is_empty());
assert!(matches!(m_bail.prog.lead, LeadSkip::Exact { full: false, .. }));
let bfields: (u64, u8, u64, u8) = match m_bail.prog.lead {
LeadSkip::Exact { o1, c1, o2, c2, .. } => (o1, c1, o2, c2),
_ => {
assert!(false);
(0, 0, 0, 0)
},
};
let (bo1, bc1, bo2, bc2) = bfields;
let mut b0: Bytes = Bytes::with_capacity(320);
rt::push_bytes(&mut b0, "Sherlock Holmes".as_bytes());
for _ in 0u64..280 {
rt::push_byte(&mut b0, b'a');
}
rt::push_byte(&mut b0, b'!');
let h0 = &b0[..];
out_fast.clear();
out_slow.clear();
m_bail.find_all_bytes_into(h0, &mut out_fast);
find_all_slow_into(&m_bail, h0, false, &mut out_slow);
assert!(out_fast.len() == 1 && out_slow.len() == 1);
assert!(out_fast[0].lo == out_slow[0].lo && out_fast[0].hi == out_slow[0].hi);
assert!(out_fast[0].lo == 0 && out_fast[0].hi == 296);
direct.clear();
assert_eq!(find_all_lead_exact_into(&m_bail, h0, bo1, bc1, bo2, bc2, &mut direct), 0);
let mut b140: Bytes = Bytes::with_capacity(460);
for _ in 0u64..140 {
rt::push_byte(&mut b140, b'.');
}
rt::push_bytes(&mut b140, "Sherlock Holmes".as_bytes());
for _ in 0u64..280 {
rt::push_byte(&mut b140, b'a');
}
rt::push_byte(&mut b140, b'!');
let h140 = &b140[..];
out_fast.clear();
out_slow.clear();
m_bail.find_all_bytes_into(h140, &mut out_fast);
find_all_slow_into(&m_bail, h140, false, &mut out_slow);
assert!(out_fast.len() == 1 && out_slow.len() == 1);
assert!(out_fast[0].lo == out_slow[0].lo && out_fast[0].hi == out_slow[0].hi);
assert!(out_fast[0].lo == 140 && out_fast[0].hi == 436);
direct.clear();
assert_eq!(find_all_lead_exact_into(&m_bail, h140, bo1, bc1, bo2, bc2, &mut direct), 140);
// 4. Folded forward-only lead parity on the same overflow shape (<= 64 forward states).
let m_fold: Matcher = Matcher::compile("(?i)ab.{0,20}f", opts_rt)?;
assert!(!m_fold.has_flat_dfa() && m_fold.un.trans.is_empty() && m_fold.fwd.direct.len() >= 512 && m_fold.accepts.len() <= 64 && matches!(m_fold.lead, LeadSkip::None) && matches!(m_fold.prog.lead, LeadSkip::Fold { full: false, .. }));
let mut fb: Bytes = Bytes::with_capacity(200);
for _ in 0u64..60 {
rt::push_byte(&mut fb, b'.');
}
rt::push_bytes(&mut fb, "AB f".as_bytes());
for _ in 0u64..60 {
rt::push_byte(&mut fb, b'.');
}
rt::push_bytes(&mut fb, "Ab ".as_bytes());
rt::push_byte(&mut fb, 0xc3);
rt::push_byte(&mut fb, 0xa9);
rt::push_bytes(&mut fb, " F".as_bytes());
for _ in 0u64..40 {
rt::push_byte(&mut fb, b'.');
}
rt::push_bytes(&mut fb, "ab 123456789012345678901 f".as_bytes());
let fhay = &fb[..];
assert_eq!(fhay.len() as u64, 197);
out_fast.clear();
out_slow.clear();
m_fold.find_all_bytes_into(fhay, &mut out_fast);
find_all_slow_into(&m_fold, fhay, false, &mut out_slow);
assert_eq!(out_fast.len() as u64, out_slow.len() as u64);
for i in 0..out_fast.len() as u64 {
let sf: Span = out_fast[i as usize];
let ss: Span = out_slow[i as usize];
assert!(sf.lo == ss.lo && sf.hi == ss.hi);
}
assert_eq!(out_fast.len() as u64, 2);
assert!(out_fast[0].lo == 60 && out_fast[0].hi == 64);
assert!(out_fast[1].lo == 124 && out_fast[1].hi == 131);
let ffields: (u64, u8, u8, u64, u8, u8, u64) = match m_fold.prog.lead {
LeadSkip::Fold { o1, c1, m1, o2, c2, m2, fmask, .. } => (o1, c1, m1, o2, c2, m2, fmask),
_ => {
assert!(false);
(0, 0, 0, 0, 0, 0, 0)
},
};
let (fo1, fc1, fm1, fo2, fc2, fm2, ffmask) = ffields;
direct.clear();
let fresume: u64 = find_all_lead_fold_into(&m_fold, fhay, fo1, fc1, fm1, fo2, fc2, fm2, ffmask, &mut direct);
assert!(fresume > fhay.len() as u64);
assert_eq!(direct.len() as u64, out_fast.len() as u64);
for i in 0..direct.len() as u64 {
assert!(direct[i as usize].lo == out_fast[i as usize].lo && direct[i as usize].hi == out_fast[i as usize].hi);
}
// 5. Folded <= 64-state forward-only DEAD_CK_TRIGGER bailout at cand == 0 and cand > 0.
let m_fbail: Matcher = Matcher::compile("(?i)ab.{0,16}f[0-9]*!", opts_rt)?;
assert!(!m_fbail.has_flat_dfa() && m_fbail.un.trans.is_empty() && m_fbail.fwd.direct.len() >= 512 && m_fbail.accepts.len() <= 64 && matches!(m_fbail.lead, LeadSkip::None) && matches!(m_fbail.prog.lead, LeadSkip::Fold { full: false, .. }));
let fbfields: (u64, u8, u8, u64, u8, u8, u64) = match m_fbail.prog.lead {
LeadSkip::Fold { o1, c1, m1, o2, c2, m2, fmask, .. } => (o1, c1, m1, o2, c2, m2, fmask),
_ => {
assert!(false);
(0, 0, 0, 0, 0, 0, 0)
},
};
let (fbo1, fbc1, fbm1, fbo2, fbc2, fbm2, fbfmask) = fbfields;
let mut fa: Bytes = Bytes::with_capacity(540);
rt::push_bytes(&mut fa, "AB f".as_bytes());
for _ in 0u64..520 {
rt::push_byte(&mut fa, b'7');
}
rt::push_byte(&mut fa, b'!');
let fha = &fa[..];
assert_eq!(fha.len() as u64, 525);
direct.clear();
assert_eq!(find_all_lead_fold_into(&m_fbail, fha, fbo1, fbc1, fbm1, fbo2, fbc2, fbm2, fbfmask, &mut direct), 0);
out_fast.clear();
out_slow.clear();
m_fbail.find_all_bytes_into(fha, &mut out_fast);
find_all_slow_into(&m_fbail, fha, false, &mut out_slow);
assert!(out_fast.len() == 1 && out_slow.len() == 1);
assert!(out_fast[0].lo == out_slow[0].lo && out_fast[0].hi == out_slow[0].hi);
assert!(out_fast[0].lo == 0 && out_fast[0].hi == 525);
let mut fc: Bytes = Bytes::with_capacity(560);
rt::push_bytes(&mut fc, ".ABf!\n".as_bytes());
rt::push_bytes(&mut fc, "Ab f".as_bytes());
for _ in 0u64..520 {
rt::push_byte(&mut fc, b'7');
}
rt::push_byte(&mut fc, b'!');
let fhc = &fc[..];
assert_eq!(fhc.len() as u64, 531);
direct.clear();
assert_eq!(find_all_lead_fold_into(&m_fbail, fhc, fbo1, fbc1, fbm1, fbo2, fbc2, fbm2, fbfmask, &mut direct), 6);
assert!(direct.len() == 1 && direct[0].lo == 1 && direct[0].hi == 5);
out_fast.clear();
out_slow.clear();
m_fbail.find_all_bytes_into(fhc, &mut out_fast);
find_all_slow_into(&m_fbail, fhc, false, &mut out_slow);
assert!(out_fast.len() == 2 && out_slow.len() == 2);
assert!(out_fast[0].lo == out_slow[0].lo && out_fast[0].hi == out_slow[0].hi);
assert!(out_fast[1].lo == out_slow[1].lo && out_fast[1].hi == out_slow[1].hi);
assert!(out_fast[0].lo == 1 && out_fast[0].hi == 5);
assert!(out_fast[1].lo == 6 && out_fast[1].hi == 531);
Ok(())
});
}

#[test]
fn match_un_plain_bool_exits_early_on_idle_tail_past_min_bytes_without_dropping_matches() {
rt::testing::check(|| {
let pats: &[Str] = &[Str::lit("\\w{3}\\s+\\w{3}"), Str::lit("\\b\\w{3}\\b"), Str::lit("\\B\\w{3}\\b"), Str::lit("\\w{3}$"), Str::lit("[a-z]?[0-9]{3}"), Str::lit("[a-z]*[0-9]{3}"), Str::lit("\\w{2}"), Str::lit("[é]{2}"), Str::lit("\\w*"), Str::lit("\\w")];
let hays: &[&[u8]] = &[&b""[..], &b"a"[..], &b"ab"[..], &b"abc"[..], &b"abcd"[..], &b"x abc"[..], &b"xabc"[..], &b"xxxx ab"[..], &b"abc def"[..], &b"  abc def"[..], &b"  abc de"[..], &b"abc  def"[..], &b"ab cdef"[..], &b"z123"[..], &b"zz12"[..], &b"123"[..], &b"  123"[..], &b"  12"[..], &b"\xc3\xa9"[..], &b"\xc3\xa9a"[..], &b"a\xc3\xa9"[..], &b" \xc3\xa9\xc3\xa9"[..], &b" \xc3\xa9"[..], &b"x\xffabc"[..], &b"x\xffab"[..], &b"abc\xffdef"[..], &b"abc def\xff"[..], &b"  \xffabc def"[..], &b"  \xffabc de"[..]];
for pat in pats.iter() {
let m: Matcher = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
if m.un.trans.is_empty() {
continue;
}
let mut m_compact: Matcher = m.clone();
m_compact.un.direct = Vec::new();
let has_direct: bool = m.un.direct.len() >= 512;
for &hay in hays.iter() {
if needs_unicode_pike(&m, hay) {
continue;
}
let froms: &[u64] = &[0, 1, 2, hay.len() as u64];
for &from in froms.iter() {
if from > hay.len() as u64 {
continue;
}
let aligned: u64 = align_utf8_ceil(hay, from);
if aligned != from {
continue;
}
let expect: bool = matches!(pike_search(&m, hay, from), Some(_));
let got_c: bool = matches!(match_un_plain(&m_compact, hay, from, true), FwdStep::Match(_));
assert!(got_c == expect);
if has_direct {
let got_d: bool = match_un_plain_direct_bool(&m, hay, from);
assert!(got_d == expect);
assert!(matches!(match_un_plain(&m, hay, from, true), FwdStep::Match(_)) == expect);
}
}
assert!(match_un_plain(&m_compact, hay, hay.len() as u64 + 1, true) == FwdStep::NoMatch);
assert!(match_un_plain(&m_compact, hay, u64::MAX, true) == FwdStep::NoMatch);
if has_direct {
assert!(!match_un_plain_direct_bool(&m, hay, hay.len() as u64 + 1));
assert!(!match_un_plain_direct_bool(&m, hay, u64::MAX));
}
}
}
// Confirm the direct and compact paths actually ran on a multi-byte min_bytes pattern.
let mw: Matcher = Matcher::compile("\\w{3}\\s+\\w{3}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(mw.prog.min_bytes == 7 && mw.un.direct.len() >= 512);
assert!(match_un_plain_direct_bool(&mw, b"foo bar", 0));
assert!(!match_un_plain_direct_bool(&mw, b"foo ba", 0));
assert!(!match_un_plain_direct_bool(&mw, b"xx foo ba", 0));
assert!(match_un_plain_direct_bool(&mw, b"xx foo bar", 0));
let mwb: Matcher = Matcher::compile("\\B\\w{3}\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(mwb.word_mask != 0 && mwb.prog.min_bytes == 3);
assert!(matches!(match_un_plain(&mwb, b"abcd", 0, true), FwdStep::Match(_)));
assert!(match_un_plain(&mwb, b"abc", 0, true) == FwdStep::NoMatch);
Ok(())
});
}

#[test]
fn match_un_plain_direct_bool_4x_unroll_handles_all_lane_alignments_and_special_transitions() {
rt::testing::check(|| {
let pats: &[Str] = &[Str::lit("\\w{4}\\s+\\w{4}"), Str::lit("\\b\\w{4}\\b"), Str::lit("\\w{3}$"), Str::lit("[a-z]{2}[0-9]{2}"), Str::lit("\\w{2}"), Str::lit("\\w"), Str::lit("\\w*")];
let cores: &[&[u8]] = &[&b"abcd efgh"[..], &b"abcd efg"[..], &b"ab12"[..], &b"ab1"[..], &b"xyz"[..], &b"\xc3\xa9bcd efgh"[..], &b"ab\xc3\xa9d efgh"[..], &b"abcd \xe2\x82\xac efgh"[..], &b"\xf0\x9f\x98\x80ab12"[..], &b"ab\xffcd efgh"[..], &b"ab\xff12"[..], &b"\xff\xff\xff\xff"[..], &b"x\xc3\xa9"[..]];
let prefixes: &[&[u8]] = &[&b""[..], &b"."[..], &b".."[..], &b"..."[..], &b"...."[..], &b"....."[..], &b"......"[..], &b"......."[..]];
let suffixes: &[&[u8]] = &[&b""[..], &b"."[..], &b".."[..], &b"..."[..], &b"...."[..]];
for pat in pats.iter() {
let m: Matcher = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
if m.un.direct.len() < 512 {
continue;
}
let mut m_compact: Matcher = m.clone();
m_compact.un.direct = Vec::new();
for &pre in prefixes.iter() {
for &core in cores.iter() {
for &suf in suffixes.iter() {
let mut buf: Bytes = Bytes::with_capacity(pre.len() + core.len() + suf.len());
rt::push_bytes(&mut buf, pre);
rt::push_bytes(&mut buf, core);
rt::push_bytes(&mut buf, suf);
let hay = &buf[..];
if needs_unicode_pike(&m, hay) {
continue;
}
let from_lim: u64 = if hay.len() < 4 {
hay.len() as u64
} else {
4
};
for from in 0u64..=from_lim {
if align_utf8_ceil(hay, from) != from {
continue;
}
let expect: bool = matches!(pike_search(&m, hay, from), Some(_));
assert!(match_un_plain_direct_bool(&m, hay, from) == expect);
assert!(matches!(match_un_plain(&m_compact, hay, from, true), FwdStep::Match(_)) == expect);
}
}
}
}
}
// Also exercise a 4-byte-aligned multi-byte UTF-8 scalar straddling `stop` and a long ASCII run.
let mw: Matcher = Matcher::compile("\\w{4}\\s+\\w{4}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(mw.un.direct.len() >= 512);
assert_eq!(mw.prog.min_bytes, 9);
assert!(match_un_plain_direct_bool(&mw, b"........\xc3\xa9bcd efgh", 0));
assert!(!match_un_plain_direct_bool(&mw, b"........\xc3\xa9bcd efg", 0));
assert!(match_un_plain_direct_bool(&mw, b"................................abcd efgh", 0));
assert!(!match_un_plain_direct_bool(&mw, b"................................abcd efg", 0));
Ok(())
});
}
