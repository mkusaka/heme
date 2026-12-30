//! `pkg/regex/regex_prefilter_tests.blood`.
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

pub(crate) fn pf_oracle_inner(inner: InnerSkip, d: &[u8], from: u64) -> u64 {
assert!(from <= d.len() as u64);
match inner {
InnerSkip::None => from,
InnerSkip::Byte { b, fold, min_before, max_before: _, min_after, prev, next, line_bound: _, .. } => {
let avail: u64 = d.len() as u64 - from;
if min_before >= avail || avail - min_before <= min_after {
return d.len() as u64;
}
let end_p: u64 = d.len() as u64 - min_after;
let m: u8 = if fold {
32
} else {
0
};
let mut p: u64 = from + min_before;
while p < end_p {
if (d[p as usize] | m) == b && (min_before == 0 || prev.allows(d[(p - 1) as usize])) && (min_after == 0 || next.allows(d[(p + 1) as usize])) {
return p;
}
p += 1;
}
d.len() as u64
},
InnerSkip::Pair { b1, fold1, b2, fold2, gap, pick2: _, min_before, max_before: _, min_after2, prev, next, prev2, next2, line_bound: _, .. } => {
let avail: u64 = d.len() as u64 - from;
if gap == 0 || min_before >= avail || avail - min_before <= gap || avail - min_before - gap <= min_after2 {
return d.len() as u64;
}
let end_p: u64 = d.len() as u64 - gap - min_after2;
let m1: u8 = if fold1 {
32
} else {
0
};
let m2: u8 = if fold2 {
32
} else {
0
};
let mut p: u64 = from + min_before;
while p < end_p {
if (d[p as usize] | m1) == b1 && (d[(p + gap) as usize] | m2) == b2 && (min_before == 0 || prev.allows(d[(p - 1) as usize])) && next.allows(d[(p + 1) as usize]) && prev2.allows(d[(p + gap - 1) as usize]) && (min_after2 == 0 || next2.allows(d[(p + gap + 1) as usize])) {
return p;
}
p += 1;
}
d.len() as u64
},
InnerSkip::Lit { bytes, len, fmask, min_before, min_after, .. } => {
let llen: u64 = len as u64;
let avail: u64 = d.len() as u64 - from;
if llen == 0 || min_before >= avail || avail - min_before < llen || avail - min_before - llen < min_after {
return d.len() as u64;
}
let end_p: u64 = d.len() as u64 - min_after - llen + 1;
let lit = &bytes[..llen as usize];
let mut p: u64 = from + min_before;
while p < end_p {
if eq_fold_lit(d, p, lit, fmask as u64) {
return p;
}
p += 1;
}
d.len() as u64
},
}
}

pub(crate) fn pf_opt_span_eq(a: Option<Span>, b: Option<Span>) -> bool {
match (a, b) {
(None, None) => true,
(Some(sa), Some(sb)) => sa.lo == sb.lo && sa.hi == sb.hi,
_ => false,
}
}

pub(crate) fn pf_spans_eq(a: &Vec<Span>, b: &Vec<Span>) -> bool {
if a.len() != b.len() {
return false;
}
for i in 0u64..a.len() as u64 {
if a[i as usize].lo != b[i as usize].lo || a[i as usize].hi != b[i as usize].hi {
return false;
}
}
true
}

pub(crate) fn pf_check_matcher_all(m: &Matcher, d: &[u8], want_count: Option<u64>) {
let mut slow: Vec<Span> = Vec::new();
let mut at: u64 = 0;
while at <= d.len() as u64 {
match bytes_search_slow(m, d, at) {
None => break,
Some(sp) => {
slow.push(sp);
at = if sp.hi > sp.lo {
sp.hi
} else {
sp.lo + 1
};
},
}
}
let fast: Vec<Span> = find_all_bytes(m, d);
assert!(pf_spans_eq(&fast, &slow));
if let Some(n) = want_count {
assert_eq!(fast.len() as u64, n);
}
assert!(is_match_bytes(m, d) == (!slow.is_empty()));
let first_slow: Option<Span> = if !slow.is_empty() {
Some(slow[0])
} else {
None
};
assert!(pf_opt_span_eq(find_bytes(m, d), first_slow));
}

pub(crate) fn pf_test_padded(total: u64, fill: u8, at: u64, mid: &[u8]) -> Vec<u8> {
let mut out: Vec<u8> = vec![fill; total as usize];
for i in 0..mid.len() as u64 {
out[(at + i) as usize] = mid[i as usize];
}
out
}

pub(crate) fn pf_test_stamp_pair(dst: &mut Vec<u8>, p: u64, head: [u8; 3], tail: [u8; 3]) {
for i in 0..3u64 {
dst[(p - 1 + i) as usize] = head[i as usize];
dst[(p + 4 + i) as usize] = tail[i as usize];
}
}

pub(crate) fn pf_test_no_inner(pat: &str, opts: CompileOptions) -> Result<Matcher, Refused> {
let mut m: Matcher = Matcher::compile(pat, opts)?;
m.inner = InnerSkip::None;
m.prog.inner = InnerSkip::None;
m.prog.rev_inner = None;
Ok(m)
}

#[test]
fn inner_lit_simd_unicode_i_sherlock_matches_long_s_kelvin_offsets_and_near_misses() {
rt::testing::check(|| {
let m: Matcher = Matcher::compile("(?i)sherlock", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m.inner, InnerSkip::Lit { .. }));
// Empty and short haystacks.
let shorts: [Str; 8] = [Str::new(), Str::lit("s"), Str::lit("sh"), Str::lit("sherloc"), Str::lit("ſherloc"), Str::lit("herlock"), Str::lit("ſherlo"), Str::lit("K")];
for s in shorts.iter() {
pf_check_matcher_all(&m, s.as_bytes(), Some(0));
assert_eq!(inner_find_hit(m.inner, s.as_bytes(), 0), pf_oracle_inner(m.inner, s.as_bytes(), 0));
}
// Exact match variants: ASCII, long s (U+017F = 0xC5 0xBF), Kelvin (U+212A = 0xE2 0x84 0xAA).
for &s in ["sherlock", "SHERLOCK", "ſherlock", "sherlocK", "ſherlocK", "ſHERLOCK"].iter() {
assert!(pf_opt_span_eq(find(&m, s), Some(Span { lo: 0, hi: s.len() as u64 })), "{}", s);
}
// Long haystack spanning 128B, 64B, 32B, and tail with dense false-positive h..c pairs
// failing each neighbor mask (prev, next, prev2, next2) and middle bytes, plus ill-formed UTF-8.
let mut b: Vec<u8> = Vec::with_capacity(1024);
rt::push_bytes(&mut b, "the chamber watched xherlock shxrlock sherxxck sherlocx shaxxxck ".as_bytes());
rt::push_bytes(&mut b, "herloc HxxxxC hxxxxc ſherxock sherlxck which church clock ".as_bytes());
b.extend_from_slice(b"\xc5herlock \xbfherlock sherloc\xe2\x84 \xffherlock sherloc\x80 ");
rt::push_bytes(&mut b, "ſherlock ".as_bytes());
for _ in 0u64..140 {
rt::push_byte(&mut b, b'.');
}
rt::push_bytes(&mut b, "xherlock ".as_bytes());
rt::push_bytes(&mut b, "sherlocK ".as_bytes());
for _ in 0u64..70 {
rt::push_byte(&mut b, b'h');
}
rt::push_bytes(&mut b, "ShErLoCk".as_bytes());
for _ in 0u64..35 {
rt::push_byte(&mut b, b'c');
}
rt::push_bytes(&mut b, "ſHERLOCK".as_bytes());
let d = &b[..];
pf_check_matcher_all(&m, d, Some(4));
// Non-zero `from` sweep across the whole haystack (including trailing `from == d.len`).
for from in 0u64..d.len() as u64 + 1 {
assert_eq!(inner_find_hit(m.inner, d, from), pf_oracle_inner(m.inner, d, from));
let slow: Option<Span> = bytes_search_slow(&m, d, from);
assert!(pf_opt_span_eq(m.find_bytes_at(d, from), slow));
assert!(m.is_match_bytes_at(d, from) == matches!(slow, Some(_)));
}
Ok(())
});
}

pub(crate) fn pf_sweep_boundaries(m: &Matcher, variants: &[Str; 4], exact8: &str) {
let lens: [u64; 18] = [0, 7, 8, 9, 10, 11, 15, 31, 32, 33, 63, 64, 65, 95, 96, 127, 128, 129];
for tok in variants.iter() {
let tlen: u64 = tok.len() as u64;
for &n in lens.iter() {
// Empty-match haystack filled with common `h` to stress false-positive rejection.
let no_hit: Vec<u8> = vec![b'h'; n as usize];
let dn = &no_hit[..];
assert_eq!(inner_find_hit(m.inner, dn, 0), pf_oracle_inner(m.inner, dn, 0));
pf_check_matcher_all(m, dn, Some(0));
if n >= tlen {
// Match at start.
let bs: Vec<u8> = pf_test_padded(n, b'.', 0, tok.as_bytes());
pf_check_matcher_all(m, &bs, Some(1));
// Match at exact end.
let be: Vec<u8> = pf_test_padded(n, b'.', n - tlen, tok.as_bytes());
let de = &be[..];
pf_check_matcher_all(m, de, Some(1));
assert!(pf_opt_span_eq(find_bytes(m, de), Some(Span { lo: n - tlen, hi: n })));
}
}
// Sweep every `starts` placement crossing 31/32/63/64/95/96/127/128/129 inside a 260 B buffer.
let total_len: u64 = 260;
let positions: [u64; 23] = [0, 1, 29, 30, 31, 32, 33, 61, 62, 63, 64, 65, 94, 95, 125, 126, 127, 128, 129, 130, 191, 192, total_len - tlen];
for &pos in positions.iter() {
let b: Vec<u8> = pf_test_padded(total_len, b'.', pos, tok.as_bytes());
let d = &b[..];
assert!(pf_opt_span_eq(find_bytes(m, d), Some(Span { lo: pos, hi: pos + tlen })));
assert_eq!(inner_find_hit(m.inner, d, 0), pf_oracle_inner(m.inner, d, 0));
assert_eq!(inner_find_hit(m.inner, d, pos), pf_oracle_inner(m.inner, d, pos));
assert_eq!(inner_find_hit(m.inner, d, pos + 1), pf_oracle_inner(m.inner, d, pos + 1));
}
}
// Exact `starts` = 31, 32, 33, 63, 64, 65, 95, 96, 97, 127, 128, 129 (for min_before=1, gap=5, min_after2=1,
// overhead = 7 bytes so len = starts + 7).
let starts_vals: [u64; 12] = [31, 32, 33, 63, 64, 65, 95, 96, 97, 127, 128, 129];
for si in 0u64..12 {
let n: u64 = starts_vals[si as usize] + 7;
let b: Vec<u8> = pf_test_padded(n, b'.', n - 8, exact8.as_bytes());
let d = &b[..];
assert!(pf_opt_span_eq(find_bytes(m, d), Some(Span { lo: n - 8, hi: n })));
assert_eq!(inner_find_hit(m.inner, d, 0), n - 7);
}
}

#[test]
fn inner_pair_and_inner_lit_simd_boundary_sweep_across_31_32_63_64_127_128_129_b_and_end_of_input() {
rt::testing::check(|| {
let m_pair: Matcher = Matcher::compile("(?i)sh[0-9]{4}ck", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_pair.inner, InnerSkip::Pair { .. }));
pf_sweep_boundaries(&m_pair, &[Str::lit("Sh1234ck"), Str::lit("ſH1234ck"), Str::lit("sh1234cK"), Str::lit("ſH1234cK")], "SH1234CK");
let m_lit: Matcher = Matcher::compile("(?i)sherlock", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_lit.inner, InnerSkip::Lit { .. }));
pf_sweep_boundaries(&m_lit, &[Str::lit("Sherlock"), Str::lit("ſherlock"), Str::lit("sherlocK"), Str::lit("ſherlocK")], "SHERLOCK");
Ok(())
});
}

#[test]
fn inner_pair_simd_direct_oracle_across_fold_pick2_gap_multi_hit_chunks_and_overflow_guards() {
rt::testing::check(|| {
let any_mask: ByteMask = MASK_ANY;
let only_x: ByteMask = mask_from_byte(b'x');
let only_y: ByteMask = mask_from_byte(b'y');
let only_z: ByteMask = mask_from_byte(b'z');
let only_w: ByteMask = mask_from_byte(b'w');
// Multiple pair hits inside the same 32B lane where earlier ones fail neighbor masks and
// a later one passes, spanning all 4 lanes of a 128B block, 64B step, 32B step, and tail.
let mut b: Vec<u8> = vec![b'.'; 280];
// False positives: x h . c . (bad next/prev2/next2) at offsets 3, 35, 67, 99, 131, 195, 227.
for &p in [3u64, 35, 67, 99, 131, 195, 227].iter() {
{ let head = [b'x', b'h', b'!']; let tail = [b'z', b'c', b'w']; pf_test_stamp_pair(&mut b, p, head, tail) };
}
// True hit at offset 235 (in tail) and also test with true hits placed in h0/h1/h2/h3/64B/32B.
let good_offs: [u64; 7] = [10, 42, 74, 106, 140, 200, 235];
for gi in 0u64..7 {
let gp: u64 = good_offs[gi as usize];
let mut cur: Vec<u8> = pf_test_padded(280, b'.', 0, &b);
let h: u8 = if gi % 2 == 0 {
b'h'
} else {
b'H'
};
let c: u8 = if gi % 3 == 0 {
b'c'
} else {
b'C'
};
pf_test_stamp_pair(&mut cur, gp, [b'x', h, b'y'], [b'z', c, b'w']);
let d = &cur[..];
for f1i in 0u64..2 {
for f2i in 0u64..2 {
for p2i in 0u64..2 {
let inner: InnerSkip = InnerSkip::Pair { b1: b'h', fold1: f1i == 1, b2: b'c', fold2: f2i == 1, gap: 5, pick2: p2i == 1, min_before: 1, max_before: 2, min_after2: 1, prev: only_x, next: only_y, prev2: only_z, next2: only_w, line_bound: false, before: only_x, use_before: false };
assert_eq!(inner_find_hit(inner, d, 0), pf_oracle_inner(inner, d, 0));
assert_eq!(inner_find_hit(inner, d, gp - 1), pf_oracle_inner(inner, d, gp - 1));
assert_eq!(inner_find_hit(inner, d, gp), pf_oracle_inner(inner, d, gp));
}
}
}
}
// gap=1, min_before=0, min_after2=0 (boundary-free edges).
let g1: Vec<u8> = pf_test_padded(200, b'a', 198, b"AB");
let dg1 = &g1[..];
let in_g1: InnerSkip = InnerSkip::Pair { b1: b'a', fold1: true, b2: b'b', fold2: true, gap: 1, pick2: true, min_before: 0, max_before: 0, min_after2: 0, prev: any_mask, next: any_mask, prev2: any_mask, next2: any_mask, line_bound: false, before: only_x, use_before: false };
assert_eq!(inner_find_hit(in_g1, dg1, 0), 198);
assert_eq!(inner_find_hit(in_g1, dg1, 198), 198);
assert_eq!(inner_find_hit(in_g1, dg1, 199), 200);
assert_eq!(inner_find_hit(in_g1, dg1, 200), 200);
// Overflow-safe bounds (u64.MAX min_before / gap / min_after2) and gap == 0 guard.
let guards: [(Str, u8, u64, u64, u64); 4] = [(Str::lit("huge_mb"), b'b', 1, u64::MAX, 0), (Str::lit("huge_ma"), b'b', 1, 0, u64::MAX), (Str::lit("huge_gap"), b'b', u64::MAX, 0, 0), (Str::lit("zero_gap"), b'a', 0, 0, 0)];
for (label, b2, gap, mb, ma) in guards.iter() {
let inner: InnerSkip = InnerSkip::Pair { b1: b'a', fold1: false, b2: *b2, fold2: false, gap: *gap, pick2: false, min_before: *mb, max_before: *mb, min_after2: *ma, prev: any_mask, next: any_mask, prev2: any_mask, next2: any_mask, line_bound: false, before: only_x, use_before: false };
assert!(inner_find_hit(inner, dg1, 0) == dg1.len() as u64, "{}", label);
}
// Other real InnerSkip.Lit and InnerSkip.Pair patterns (exact & folded).
let m_svc: Matcher = Matcher::compile("(?i)service", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_kel: Matcher = Matcher::compile("(?i)kelvin", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_dt: Matcher = Matcher::compile("[0-9]{4}-[0-9]{2}-[0-9]{2}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_dt.inner, InnerSkip::Pair { .. }));
let mut pad: Str = Str::new();
for _ in 0u64..10 {
pad.push_str("zzzz 0123456789 _=- ");
}
let mut mixed: Str = pad.clone();
mixed.push_str("ſervice ");
mixed.push_str(&pad);
mixed.push_str("KELVIN 2026-12-20");
pf_check_matcher_all(&m_svc, mixed.as_bytes(), Some(1));
pf_check_matcher_all(&m_kel, mixed.as_bytes(), Some(1));
pf_check_matcher_all(&m_dt, mixed.as_bytes(), Some(1));
Ok(())
});
}

#[test]
fn inner_lit_and_rev_inner_boundaries_unbounded_multiline_decoys_utf8_and_soundness_guards() {
rt::testing::check(|| {
let m_ex: Matcher = Matcher::compile("[0-9]{2}XYZQ[0-9]{3}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_ex.prog.inner, InnerSkip::Lit { .. }));
let lens: [u64; 6] = [31, 32, 64, 127, 128, 129];
for &n in lens.iter() {
let b: Vec<u8> = pf_test_padded(n + 9, b'a', n, b"12XYZQ345");
let d = &b[..];
assert_eq!(inner_find_hit(m_ex.prog.inner, d, 0), pf_oracle_inner(m_ex.prog.inner, d, 0));
assert_eq!(inner_find_hit(m_ex.prog.inner, d, n + 1), d.len() as u64);
assert_eq!(inner_find_hit(m_ex.prog.inner, &d[..d.len() - 1], 0), d.len() as u64 - 1);
pf_check_matcher_all(&m_ex, d, Some(1));
}
// Unbounded prefix spanning newlines builds rev_inner; covers 0 hits, 4 KB EOF, decoys, UTF-8, ill-formed bytes.
let usc_pat: Str = Str::lit("(?-u:\\b)((?:(?:subsection|paragraph)\\s+\\([a-z0-9]+\\)\\s+of\\s+)*)(?:[Ss]ections?|SECS?\\.)\\s+([0-9][0-9A-Za-z\\-]*)\\s+of\\s+title\\s+([0-9]+),\\s+United States Code");
let m_usc: Matcher = Matcher::compile(&usc_pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_usc.prog.inner, InnerSkip::Lit { .. }) && matches!(m_usc.prog.rev_inner, Some(_)));
let mut h: Vec<u8> = Vec::with_capacity(4400);
for _ in 0u64..200 {
rt::push_bytes(&mut h, "plain prose line here\n".as_bytes());
}
pf_check_matcher_all(&m_usc, &h, Some(0));
rt::push_bytes(&mut h, "decoy United States Code and caf\u{00e9} Section\n 5\u{00a0}of title 18,\nUnited States Code ".as_bytes());
h.extend_from_slice(b"Section\xff 7 of title 42, United States Code \xff");
rt::push_bytes(&mut h, "subsection (a)\nof\nSEC. 12-B of title 42, United States Code".as_bytes());
pf_check_matcher_all(&m_usc, &h, Some(2));
assert_eq!(pike_captures_all_bytes(&m_usc, &h).len() as u64, 2);
// Valid prefix with failing suffix B must continue to a later match.
let m_suf: Matcher = Matcher::compile("[0-9]+\\s+United States Code[0-9]", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_suf.prog.rev_inner, Some(_)));
pf_check_matcher_all(&m_suf, b"................................ 12 United States Code? .... 34\nUnited States Code9", Some(1));
// Bordered and factor-containing prefixes must skip rev_inner and still match from offset 0.
let m_bord: Matcher = Matcher::compile("(?s)(a[x\\n]*b|c)abca", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_bord.prog.rev_inner, None));
let m_b2: Matcher = Matcher::compile("(?s)(a.*b|c)aba", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let hb: Str = Str::lit("a\n................................caba....baba");
pf_check_matcher_all(&m_b2, hb.as_bytes(), Some(1));
assert!(pf_opt_span_eq(find(&m_b2, &hb), Some(Span { lo: 0, hi: hb.len() as u64 })));
let m_fac: Matcher = Matcher::compile("(?s)(a.*b|c)XYZW", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_fac.prog.rev_inner, None));
let hf: Str = Str::lit("a\n................................cXYZW....bXYZW");
pf_check_matcher_all(&m_fac, hf.as_bytes(), Some(1));
assert!(pf_opt_span_eq(find(&m_fac, &hf), Some(Span { lo: 0, hi: hf.len() as u64 })));
// Folded literal with Unicode s/k twins, plus fixed-offset and URL patterns with decoys.
let m_fold: Matcher = Matcher::compile("(?i)[0-9]+\\s+sherlock", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_fold.prog.rev_inner, Some(_)));
pf_check_matcher_all(&m_fold, "................................ 42\n  ſHERLOCK ".as_bytes(), Some(1));
let m_at: Matcher = Matcher::compile("(?i:[a-z0-9]{12}\\.(?-i:indexv1)\\.[a-z0-9_-]{55,65})", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_at.prog.inner, InnerSkip::Lit { .. }) && m_at.accepts.len() > 64);
let mut ha: Vec<u8> = Vec::with_capacity(200);
rt::push_bytes(&mut ha, ".a .a bad.indexv1.short 0123456789ab.indexv1.".as_bytes());
for _ in 0u64..58 {
rt::push_byte(&mut ha, b'Z');
}
pf_check_matcher_all(&m_at, &ha, Some(1));
let m_url: Matcher = Matcher::compile("\\b[a-z][a-z0-9+.-]{1,12}://[^\\s/@:]{0,32}:([^\\s/@]{2,64})@", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_url.prog.inner, InnerSkip::Byte { b: b'@', .. }));
pf_check_matcher_all(&m_url, b"// a//b http://plain.example https://u:item123@host", Some(1));
let m_url_plain: Matcher = Matcher::compile("\\b[a-z][a-z0-9+.-]{1,12}://[^\\s/]{2,64}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_url_plain.prog.inner, InnerSkip::Lit { .. }));
pf_check_matcher_all(&m_url_plain, b"// a//b http://plain.example https://other.example", Some(2));
// Sparse-prefix unbounded InnerSkip.Byte across newlines (both Unicode and byte mode),
// including short-prefix decoy anchors (hit - floor < min_before) and Unicode whitespace.
let sp_pat: Str = Str::lit("(?m)(?:^|[?&;])\\s*(?:alpha|beta|gamma)\\s*=\\s*([^\\s&]{4,})");
let hs: Str = Str::lit("zzzz=123456 99999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999 a=1234 ;\n  alpha = val1&beta=val2\n\u{00a0}gamma=val3 z=9999 99999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999");
let hs_miss: Str = Str::lit("99999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999 a=1234 b=5678 z=9999");
for &(opts, want) in [(CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }, 3u64), (CompileOptions { unicode: false, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default }, 2u64)].iter() {
let label: Str = rt::text(&[&"want=", &want]);
let m_sp: Matcher = Matcher::compile(&sp_pat, opts)?;
let is_eq = matches!(m_sp.prog.inner, InnerSkip::Byte { b: b'=', use_before: true, line_bound: false, .. });
assert!(is_eq && inner_ready(m_sp.prog.inner, hs.as_bytes(), 175), "{}", label);
let m_sp0: Matcher = pf_test_no_inner(&sp_pat, opts)?;
let caps = m_sp.captures_all(&hs);
let caps0 = m_sp0.captures_all(&hs);
assert!(caps.len() as u64 == want && caps0.len() as u64 == want, "{}", label);
for i in 0..want {
assert!(pf_opt_span_eq(caps[i as usize].get(0), caps0[i as usize].get(0)), "{}", label);
assert!(pf_opt_span_eq(caps[i as usize].get(1), caps0[i as usize].get(1)), "{}", label);
}
assert!(find_all(&m_sp, &hs).len() as u64 == want, "{}", label);
assert!(!m_sp.is_match_bytes_at(hs_miss.as_bytes(), 0), "{}", label);
}
// Unbounded cross-newline Lit whose prefix allows its first byte keeps use_before = false
// (promoted only when rev_inner builds; dropped to .None otherwise so m.skip stays active).
let m_self: Matcher = Matcher::compile("[cd][a\\n]{10,}aaaz", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_self.prog.inner, InnerSkip::Lit { use_before: false, line_bound: false, .. }) && matches!(m_self.prog.rev_inner, Some(_)));
let m_self_no_rev: Matcher = Matcher::compile("[cd][a\\n]{10,}aaa", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_self_no_rev.prog.inner, InnerSkip::None));
// Also exercise find_all_slow_into miss and hit on a >64-state forward-only matcher.
assert_eq!(m_at.un.trans.len() as u64, 0);
assert_eq!(find_all(&m_at, &hs_miss).len() as u64, 0);
assert_eq!(find_all(&m_at, &bytes_to_str(&ha)?).len() as u64, 1);
Ok(())
});
}

#[test]
fn inner_lit_selection_linear_backward_scan_guard_and_mid_scalar_rev_scan_floor() {
rt::testing::check(|| {
// Selectivity and post-rev_inner fallback: never displace a rare anchor or skipping literal
// with a common or non-skipping unbounded literal.
let m_at_that: Matcher = Matcher::compile("(?s)[0-9]{2}@.*that", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_at_tion: Matcher = Matcher::compile("(?s)[0-9]{2}@.*tion", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_at_kaye: Matcher = Matcher::compile("(?s)[0-9]{2}@.*kaye", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_at_the: Matcher = Matcher::compile("[0-9]{2}@[a-z]{0,50}the", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_at_tion_nl: Matcher = Matcher::compile("[0-9]{2}@[^n]+tion", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_at_that.prog.inner, InnerSkip::Byte { b: b'@', .. }) && matches!(m_at_that.prog.rev_inner, None));
assert!(matches!(m_at_tion.prog.inner, InnerSkip::Byte { b: b'@', .. }) && matches!(m_at_tion.prog.rev_inner, None));
assert!(matches!(m_at_kaye.prog.inner, InnerSkip::Byte { b: b'@', .. }) && matches!(m_at_kaye.prog.rev_inner, None));
assert!(matches!(m_at_the.prog.inner, InnerSkip::Byte { b: b'@', .. }));
assert!(matches!(m_at_tion_nl.prog.inner, InnerSkip::Byte { b: b'@', .. }) && matches!(m_at_tion_nl.prog.rev_inner, None));
pf_check_matcher_all(&m_at_that, b"................................ 12@\nhello that", Some(1));
pf_check_matcher_all(&m_at_that, b"................................ hello that", Some(0));
pf_check_matcher_all(&m_at_the, b"................................ 12@abcthe", Some(1));
let m_the_that: Matcher = Matcher::compile("(?s)[0-9]{2}the.*that", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_the_tion: Matcher = Matcher::compile("(?s)[0-9]{2}the.*tion", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_no_skip: Matcher = Matcher::compile("(?s)[0-9]{2}.*that", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_the_that.prog.inner, InnerSkip::Lit { len: 3, max_before: 2, .. }) && matches!(m_the_that.prog.rev_inner, None));
assert!(matches!(m_the_tion.prog.inner, InnerSkip::Lit { len: 3, max_before: 2, .. }) && matches!(m_the_tion.prog.rev_inner, None));
assert!(matches!(m_no_skip.prog.inner, InnerSkip::None) && matches!(m_no_skip.prog.rev_inner, None));
pf_check_matcher_all(&m_the_that, b"................................ 12the\nxyz that", Some(1));
// Upgrade to a rarer unbounded literal when rev_inner actually builds.
let m_up_at: Matcher = Matcher::compile("[0-9]{2}@[^e]+kaye", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_up_the: Matcher = Matcher::compile("[0-9]{2}the[0-9A-Za-z\\n]+United States Code", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_up_at.prog.inner, InnerSkip::Lit { len: 4, .. }) && matches!(m_up_at.prog.rev_inner, Some(_)));
assert!(matches!(m_up_the.prog.inner, InnerSkip::Lit { len: 18, .. }) && matches!(m_up_the.prog.rev_inner, Some(_)));
pf_check_matcher_all(&m_up_at, b"................................ 12@xx\nyykaye", Some(1));
pf_check_matcher_all(&m_up_the, b"................................ 12theAb\n99United States Code", Some(1));
// Linear backward-scan guard: disable use_before/line_bound when min_before > PREFILTER_MAX_GAP
// and the prefix allows the anchor byte (including its uppercase fold).
let rt: CompileOptions = CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default };
let big_pats: [Str; 5] = [Str::lit("[0-9][ab]{200,}aaa[x\\n]"), Str::lit("[0-9].{200,}aaa[x\\n]"), Str::lit("[0-9][ab]{200,}a[ab]a[x\\n]"), Str::lit("[0-9][ab]{200,}a[x\\n]"), Str::lit("[0-9][AB]{200,}(?i:aaa)[x\\n]")];
for pat in big_pats.iter() {
assert!(matches!(Matcher::compile(pat, rt)?.prog.inner, InnerSkip::None), "{}", pat);
}
let m_bnd_lit: Matcher = Matcher::compile("[0-9][ab\\n]{1000,1001}aaa", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_bnd_pair: Matcher = Matcher::compile("[0-9][ab\\n]{1000,1001}a[ab]a", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_bnd_fold: Matcher = Matcher::compile("[0-9][A\\n]{1000,1001}(?i:aaa)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_bnd_lit.prog.inner, InnerSkip::Lit { use_before: false, line_bound: false, .. }));
assert!(matches!(m_bnd_pair.prog.inner, InnerSkip::Pair { use_before: false, line_bound: false, .. }));
assert!(matches!(m_bnd_fold.prog.inner, InnerSkip::Lit { use_before: false, line_bound: false, .. }));
let mut ha: Vec<u8> = vec![b'a'; 1500];
assert!(!is_match_bytes(&m_bnd_lit, &ha));
ha[100] = b'7';
assert!(pf_opt_span_eq(find_bytes(&m_bnd_lit, &ha), Some(Span { lo: 100, hi: 1105 })));
// Anchor excluded from prefix (or anchor == '\n') stays O(n) with backward scan enabled.
let m_excl: Matcher = Matcher::compile("[0-9][ab]{200,}c[x\\n]", rt)?;
let m_nl: Matcher = Matcher::compile("[0-9].{200,}\\n", rt)?;
assert!(matches!(m_excl.prog.inner, InnerSkip::Byte { b: b'c', use_before: true, line_bound: true, .. }));
assert!(matches!(m_nl.prog.inner, InnerSkip::Byte { b: 10, use_before: false, line_bound: true, .. }));
// Mid-scalar `from` in rev_scan_floor (shared pike_prev_step stops when np < cur).
let m_u: Matcher = Matcher::compile("[0-9\\u{00e9}]+\\s+XYZW", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_u.prog.rev_inner, Some(_)));
let hu: Vec<u8> = pf_test_padded(47, b'.', 0, "\u{00e9} XYZW".as_bytes());
let du = &hu[..];
let (fl, ht) = inner_next_window(&m_u.prog, &m_u.alphabet, du, 1);
assert!(fl == du.len() as u64 && ht == du.len() as u64);
assert!(pf_opt_span_eq(m_u.find_bytes_at(du, 0), Some(Span { lo: 0, hi: 7 })));
assert!(pf_opt_span_eq(m_u.find_bytes_at(du, 1), bytes_search_slow(&m_u, du, 1)));
assert!(matches!(m_u.find_bytes_at(du, 1), None));
Ok(())
});
}

#[test]
fn inner_start_floor_keeps_line_bound_for_bounded_pair_and_lit_with_max_before_prefilter_max_gap() {
rt::testing::check(|| {
let rt: CompileOptions = CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default };
let m_p: Matcher = Matcher::compile("[0-9].{0,500}x[0-9]z", rt)?;
let m_l: Matcher = Matcher::compile("[0-9].{0,500}ERROR", rt)?;
assert!(matches!(m_p.prog.inner, InnerSkip::Pair { line_bound: true, use_before: false, max_before, .. } if max_before > PREFILTER_MAX_GAP && max_before <= INNER_MAX_BEFORE));
assert!(matches!(m_l.prog.inner, InnerSkip::Lit { line_bound: true, use_before: false, max_before, .. } if max_before > PREFILTER_MAX_GAP && max_before <= INNER_MAX_BEFORE));
let m_unb: Matcher = Matcher::compile("[0-9].*x[0-9]z", rt)?;
assert!(matches!(m_unb.prog.inner, InnerSkip::Pair { line_bound: true, max_before: u64::MAX, .. }) && !inner_ready(m_unb.prog.inner, b"0123456789", 0));
let m_fix: Matcher = Matcher::compile("(?-u)[0-9].{200}\\nERROR", rt)?;
assert!(matches!(m_fix.prog.inner, InnerSkip::Lit { bytes, line_bound: false, min_before: 201, max_before: 201, .. } if bytes[0] == 10 && inner_ready(m_fix.prog.inner, b"0123456789", 0)));
let bnl: Vec<u8> = pf_test_padded(3000, b'a', 1500, b"\n");
let bcap: Vec<u8> = pf_test_padded(3000, b'a', 500, b"\n");
let butf: Vec<u8> = pf_test_padded(3000, b'a', 998, b"\xc3\xa9");
for (label, inner) in [(Str::lit("pair"), m_p.prog.inner), (Str::lit("lit"), m_l.prog.inner)].iter() {
assert!(inner_start_floor(*inner, &bnl, 0, 3000) == 1501, "{}", label);
assert!(inner_start_floor(*inner, &bcap, 0, 3000) == 999, "{}", label);
assert!(inner_start_floor(*inner, &butf, 0, 3000) == 998, "{}", label);
assert!(inner_start_floor(*inner, &butf, 1500, 3000) == 1500, "{}", label);
}
assert!(inner_ready(m_p.prog.inner, b"0123456789", 0));
let mut hq: Vec<u8> = Vec::with_capacity(4200);
rt::push_byte(&mut hq, b'1');
for _ in 0u64..500 {
hq.extend_from_slice(b"\xf0\x9f\x98\x80");
}
rt::push_bytes(&mut hq, "x2z\n1".as_bytes());
for _ in 0u64..500 {
hq.extend_from_slice(b"\xf0\x9f\x98\x80");
}
rt::push_bytes(&mut hq, "ERROR\n9\nx8z\n3a552x7z\n7\nERROR\n4b111ERROR\n".as_bytes());
let m_p0: Matcher = pf_test_no_inner("[0-9].{0,500}x[0-9]z", rt)?;
let m_l0: Matcher = pf_test_no_inner("[0-9].{0,500}ERROR", rt)?;
let dq = &hq[..];
assert!(pf_spans_eq(&find_all_bytes(&m_p, dq), &find_all_bytes(&m_p0, dq)) && find_all_bytes(&m_p, dq).len() == 2);
assert!(pf_spans_eq(&find_all_bytes(&m_l, dq), &find_all_bytes(&m_l0, dq)) && find_all_bytes(&m_l, dq).len() == 2);
Ok(())
});
}

#[test]
fn align_utf8_floor_leaves_stray_continuation_bytes_after_valid_scalars_untouched() {
rt::testing::check(|| {
let rt: CompileOptions = CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default };
let mut b20: Vec<u8> = Vec::with_capacity(86);
b20.extend_from_slice(b"\xf0\x90\x90\x80\x80");
for _ in 0u64..20 {
b20.extend_from_slice(b"\xf0\x9f\x98\x80");
}
rt::push_byte(&mut b20, b'@');
let d20 = &b20[..];
let m_nwb: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\B\\u{dc80}.{0,20}@")?, rt)?;
assert!(matches!(m_nwb.prog.inner, InnerSkip::Byte { b: b'@', max_before: 81, line_bound: true, .. }));
assert!(matches!(find_bytes(&m_nwb, d20), None));
assert_eq!(inner_start_floor(m_nwb.prog.inner, d20, 0, 85), 4);
let p_wb: Pike = pike_from_parsed(&parse_runtime_lossy("\\b\\u{dc80}.{0,20}@")?)?;
let mut w: PikeWork = pike_work_for(&p_wb.prog);
assert!(pf_opt_span_eq(find_first_bytes(&p_wb, &mut w, d20, 0), Some(Span { lo: 4, hi: 86 })));
let mut b16: Vec<u8> = Vec::with_capacity(70);
b16.extend_from_slice(&d20[..69]);
rt::push_byte(&mut b16, b'@');
let m_wb16: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\b\\u{dc80}.{0,16}@")?, rt)?;
assert!(pf_opt_span_eq(find_bytes(&m_wb16, &b16), Some(Span { lo: 4, hi: 70 })));
let mut bu: Vec<u8> = Vec::with_capacity(106);
bu.extend_from_slice(b"\xf0\x90\x90\x80\x80");
for _ in 0u64..100 {
rt::push_byte(&mut bu, b'a');
}
rt::push_byte(&mut bu, b'@');
let du = &bu[..];
let p_ub: Pike = pike_from_parsed(&parse_runtime_lossy("\\b\\u{dc80}[a-z]{0,100}@")?)?;
let mut wu: PikeWork = pike_work_for(&p_ub.prog);
assert!(matches!(p_ub.prog.inner, InnerSkip::Byte { use_before: true, max_before: 101, .. }));
assert_eq!(inner_start_floor(p_ub.prog.inner, du, 0, 105), 4);
assert!(pf_opt_span_eq(find_first_bytes(&p_ub, &mut wu, du, 0), Some(Span { lo: 4, hi: 106 })));
assert!(align_utf8_floor(b"\xf0\x90\x90\x80\x80", 0, 4) == 4 && align_utf8_floor(b"\xf0\x90\x90\x80\x80", 0, 3) == 0 && align_utf8_floor(b"\xc3\xa9\x80", 0, 2) == 2 && align_utf8_floor(b"\xe2\x82a", 0, 1) == 1);
// Consecutive stray continuation bytes stay non-word across bounded and line-bounded jumps.
let m_b1: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\b\\u{dc80}@")?, rt)?;
let p_b1: Pike = pike_from_parsed(&parse_runtime_lossy("\\b\\u{dc80}@")?)?;
let mut w_b1: PikeWork = pike_work_for(&p_b1.prog);
assert!(matches!(m_b1.prog.inner, InnerSkip::Byte { b: b'@', max_before: 1, .. }));
assert!(matches!(find_bytes(&m_b1, b"x\x80\x80@"), None) && matches!(find_first_bytes(&p_b1, &mut w_b1, b"x\x80\x80@", 0), None));
assert!(matches!(find_bytes(&m_b1, b"\xc3\xa9\x80\x80@"), None) && matches!(find_first_bytes(&p_b1, &mut w_b1, b"\xc3\xa9\x80\x80@", 0), None));
let m_nb1: Matcher = Matcher::from_parsed(&parse_runtime_lossy("\\B\\u{dc80}@")?, rt)?;
let p_nb1: Pike = pike_from_parsed(&parse_runtime_lossy("\\B\\u{dc80}@")?)?;
let mut w_nb1: PikeWork = pike_work_for(&p_nb1.prog);
assert!(pf_opt_span_eq(find_bytes(&m_nb1, b"x\x80\x80@"), Some(Span { lo: 2, hi: 4 })));
assert!(pf_opt_span_eq(find_first_bytes(&p_nb1, &mut w_nb1, b"x\x80\x80@", 0), Some(Span { lo: 2, hi: 4 })));
assert!(pf_opt_span_eq(find_bytes(&m_nb1, b"\xc3\xa9\x80\x80@"), Some(Span { lo: 3, hi: 5 })));
assert!(pf_opt_span_eq(find_first_bytes(&p_nb1, &mut w_nb1, b"\xc3\xa9\x80\x80@", 0), Some(Span { lo: 3, hi: 5 })));
let p_sh: Pike = pike_from_parsed(&parse_runtime_lossy("\\b{start-half}\\u{dc80}@")?)?;
let mut w_sh: PikeWork = pike_work_for(&p_sh.prog);
assert!(pf_opt_span_eq(find_first_bytes(&p_sh, &mut w_sh, b"!\x80\x80@", 0), Some(Span { lo: 2, hi: 4 })));
let mut b84: Vec<u8> = Vec::with_capacity(84);
b84.extend_from_slice(b"x\x80\x80");
b84.extend_from_slice(&d20[5..86]);
assert!(b84.len() == 84 && pf_opt_span_eq(find_bytes(&m_nwb, &b84), Some(Span { lo: 2, hi: 84 })));
assert!(matches!(find_first_bytes(&p_wb, &mut w, &b84, 0), None));
Ok(())
});
}

#[test]
fn pair_inner_falls_back_to_bounded_byte_and_inner_next_floor_skips_short_line_newline_hits() {
rt::testing::check(|| {
let rt: CompileOptions = CompileOptions { budget: BudgetMode::Runtime, unicode: true, ucp: false, word: false, longest: false, dialect: Dialect::Default };
let pat_fb: Str = Str::lit("(?s)[0-9]{2}@.*kaaaay");
let plan_fb: PrefilterPlan = extract_prefilter_plan(&parse_runtime(&pat_fb)?);
assert!(matches!(plan_fb.pf, Prefilter::Pair { first, b2: b'y', gap: 5, .. } if first.b == b'k'));
assert!(matches!(plan_fb.inner, InnerSkip::Byte { b: b'@', min_before: 2, max_before: 2, .. }));
let m_fb: Matcher = Matcher::compile(&pat_fb, rt)?;
let m_fb0: Matcher = pf_test_no_inner(&pat_fb, rt)?;
assert!(matches!(m_fb.prog.inner, InnerSkip::Byte { b: b'@', min_before: 2, max_before: 2, .. }));
let hfb: &[u8] = b"@@ first 12@\nxx kaaaay tail 34@ nope";
assert!(pf_spans_eq(&find_all_bytes(&m_fb, hfb), &find_all_bytes(&m_fb0, hfb)));
assert!(pf_opt_span_eq(find_bytes(&m_fb, hfb), Some(Span { lo: 9, hi: 22 })));
assert!(matches!(extract_prefilter_plan(&parse_runtime("(?s)[0-9]{2}.*@.*kaaaay")?).inner, InnerSkip::None));
let m_nl: Matcher = Matcher::compile("(?-u)[0-9].{100,}\\n", rt)?;
assert!(matches!(m_nl.prog.inner, InnerSkip::Byte { b: 10, line_bound: true, use_before: false, min_before: 101, max_before, .. } if max_before > PREFILTER_MAX_GAP));
let mut bnl: Vec<u8> = Vec::with_capacity(2048);
for _ in 0u64..50 {
rt::push_bytes(&mut bnl, "1abc\n".as_bytes());
}
rt::push_bytes(&mut bnl, "1".as_bytes());
for _ in 0u64..99 {
rt::push_byte(&mut bnl, b'a');
}
rt::push_byte(&mut bnl, 10);
let valid_start: u64 = bnl.len() as u64;
rt::push_bytes(&mut bnl, "1".as_bytes());
for _ in 0u64..100 {
rt::push_byte(&mut bnl, b'a');
}
rt::push_byte(&mut bnl, 10);
let dnl = &bnl[..];
let (fl, ht) = inner_next_floor(m_nl.prog.inner, dnl, 0);
assert!(fl == valid_start && ht == valid_start + 101);
let m_nl0: Matcher = pf_test_no_inner("(?-u)[0-9].{100,}\\n", rt)?;
assert!(pf_spans_eq(&find_all_bytes(&m_nl, dnl), &find_all_bytes(&m_nl0, dnl)) && pf_opt_span_eq(find_bytes(&m_nl, dnl), Some(Span { lo: valid_start, hi: valid_start + 102 })));
Ok(())
});
}

#[test]
fn inner_floor_byte_pair_and_rev_inner_candidate_fallback() {
rt::testing::check(|| {
// Floor-eligible byte/pair anchors in an unbounded cross-newline tail.
let p_x: PrefilterPlan = extract_prefilter_plan(&parse_runtime("(?s)[0-9]{2}x.*qaaaz")?);
assert!(matches!(p_x.inner, InnerSkip::Byte { b: b'x', min_before: 2, max_before: 2, .. }));
assert!(matches!(p_x.pf, Prefilter::Pair { first, b2: b'a', gap: 3, .. } if first.b == b'q'));
let m_x: Matcher = Matcher::compile("(?s)[0-9]{2}x.*qaaaz", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_x0: Matcher = pf_test_no_inner("(?s)[0-9]{2}x.*qaaaz", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let hx: &[u8] = b"qq qaaaz 12x\nfoo qaaaz 99x nope qaa";
assert!(pf_spans_eq(&find_all_bytes(&m_x, hx), &find_all_bytes(&m_x0, hx)) && find_all_bytes(&m_x, hx).len() == 1);
assert!(matches!(extract_prefilter_plan(&parse_runtime("(?s)[0-9]{2}k.*kaaaay")?).inner, InnerSkip::Byte { b: b'k', min_before: 2, max_before: 2, .. }));
let p_xy: PrefilterPlan = extract_prefilter_plan(&parse_runtime("(?s)[0-9]{2}x[0-9]y.*x[0-9]{4}z")?);
assert!(matches!(p_xy.inner, InnerSkip::Pair { b1: b'x', b2: b'y', gap: 2, min_before: 2, max_before: 2, .. }));
let m_xy: Matcher = Matcher::compile("(?s)[0-9]{2}x[0-9]y.*x[0-9]{4}z", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_xy0: Matcher = pf_test_no_inner("(?s)[0-9]{2}x[0-9]y.*x[0-9]{4}z", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let hxy: &[u8] = b"a 12x3y\nfoo x5678z b 99x7y no tail 77x2y x123z";
assert!(pf_spans_eq(&find_all_bytes(&m_xy, hxy), &find_all_bytes(&m_xy0, hxy)) && find_all_bytes(&m_xy, hxy).len() == 1);
assert!(matches!(extract_prefilter_plan(&parse_runtime("(?s)[0-9]{2}  .*Q")?).inner, InnerSkip::None));
assert!(matches!(extract_prefilter_plan(&parse_runtime("(?s)[0-9]{2}e[a-z]t.*Q")?).inner, InnerSkip::Pair { b1: b'e', b2: b't', gap: 2, min_before: 2, max_before: 2, .. }));
assert!(matches!(extract_prefilter_plan(&parse_runtime("[0-9]{2}e.{0,100} [0-9] ")?).inner, InnerSkip::Byte { b: b' ', .. }));
// rev_inner: the rarer run after `.*` is rejected and the earlier run is promoted.
let m_fb: Matcher = Matcher::compile("(?s)[0-9]{2}[^Y]+abYc.*QQQQQQQZ", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_fb.prog.rev_inner, Some(_)) && matches!(m_fb.prog.inner, InnerSkip::Lit { bytes, len: 4, .. } if bytes[0] == b'a' && bytes[1] == b'b'));
let m_fb0: Matcher = pf_test_no_inner("(?s)[0-9]{2}[^Y]+abYc.*QQQQQQQZ", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let hf: &[u8] = b"xxxx abYc 12ab\ncd abYc*QQQQQQQZ y 99ab\nabYc nope";
assert!(inner_ready(m_fb.prog.inner, hf, 0));
assert!(pf_spans_eq(&find_all_bytes(&m_fb, hf), &find_all_bytes(&m_fb0, hf)) && find_all_bytes(&m_fb, hf).len() == 1);
let m_30: Matcher = Matcher::compile("(?s)[0-9]{2}[^Y]+abYc.*QQQQQQQQQQQQQQQQQQQQQQQQZZZZZZ", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_30.prog.rev_inner, Some(_)) && matches!(m_30.prog.inner, InnerSkip::Lit { bytes: b30, len: 4, .. } if b30[0] == b'a' && b30[2] == b'Y'));
// Bordered 5 B run shrinks to 4 B; all-bordered run yields no rev_inner.
let m_bd: Matcher = Matcher::compile("(?s)[0-9]{2}[^Q]+QXYZQ", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_bd.prog.rev_inner, Some(_)) && matches!(m_bd.prog.inner, InnerSkip::Lit { len: 4, .. }));
let m_bd0: Matcher = pf_test_no_inner("(?s)[0-9]{2}[^Q]+QXYZQ", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let hbd: &[u8] = b"padding padding padding padding 12foo\nbarQXYZ 34foo\nbarQXYZQ";
assert!(inner_ready(m_bd.prog.inner, hbd, 0) && pf_opt_span_eq(find_bytes(&m_bd, hbd), Some(Span { lo: 46, hi: 60 })));
assert!(pf_spans_eq(&find_all_bytes(&m_bd, hbd), &find_all_bytes(&m_bd0, hbd)) && find_all_bytes(&m_bd, hbd).len() == 1);
let m_s0: Matcher = Matcher::compile("(?s)[0-9]{2}[^Z]+eQZee", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_s0.prog.rev_inner, Some(_)) && matches!(m_s0.prog.inner, InnerSkip::Lit { bytes: bs, len: 4, .. } if bs[0] == b'Q' && bs[1] == b'Z' && bs[3] == b'e'));
let m_s00: Matcher = pf_test_no_inner("(?s)[0-9]{2}[^Z]+eQZee", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let hs0: &[u8] = b"padding padding padding padding 12foo\nbarQZee 34foo\nbareQZee";
assert!(inner_ready(m_s0.prog.inner, hs0, 0) && pf_opt_span_eq(find_bytes(&m_s0, hs0), Some(Span { lo: 46, hi: 60 })) && pf_opt_span_eq(find_bytes(&m_s0, hs0), find_bytes(&m_s00, hs0)));
let m_cm: Matcher = Matcher::compile("(?s)[0-9]{2}@[^a]+eeeeeeeeeeeeeeeettttttttttttttttssssssssssssssssaaaaaaaaaaaaaaaa", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_cm.prog.inner, InnerSkip::Byte { b: b'@', .. }) && matches!(m_cm.prog.rev_inner, None));
assert!(matches!(Matcher::compile("(?s)[0-9]{2}[^Q]+QQQQQ", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?.prog.rev_inner, None));
Ok(())
});
}

pub(crate) fn pf_cap_dfa(pat: &str, max_states: u64) -> Result<(Matcher, u64, bool, bool, bool), Refused> {
assert!(max_states <= MATCH_STATES);
let parsed: Parsed = parse_runtime(pat)?;
let words: u64 = pat_sig_words(parsed.sets.len() as u64);
let mut sig: Vec<u64> = vec![0; words as usize];
let split: Vec<Piece> = pat_partition_mode(&parsed.sets, &mut sig, words, parsed.raw_ill);
let _pieces: Vec<Piece> = pat_compact(&(if parsed.raw_ill {
split
} else {
pat_coalesce_surrogates(split)
}), &mut sig, words);
let count: u64 = sig.len() as u64 / words;
let masks: Vec<u64> = pat_masks(&sig, words, parsed.sets.len() as u64);
let mut n: Nfa = nfa();
let mut start: u64 = accept(&mut n);
let rid: u64 = pat_bare_root(&parsed.parts, parsed.root);
start = pat_lower_rev(&mut n, &parsed.parts, rid, &masks, start);
let classes: u64 = count + 1;
let (mut full, mut settled, mut blow) = (false, false, false);
let m: Matcher = match_dfa(&n, start, start, classes, max_states, &mut full, &mut settled, &mut blow);
Ok((m, classes, full, settled, blow))
}

#[test]
fn rev_inner_suppresses_twin_teddy_and_512_state_cap_stops_reverse_dfa_early() {
rt::testing::check(|| {
// Promoted rev_inner suppresses a twin-only folded Teddy on both Matcher and Pike.
let m_tw: Matcher = Matcher::compile("(?i)s[^Z]+XYZW", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_tw.prog.rev_inner, Some(_)) && matches!(m_tw.prog.inner, InnerSkip::Lit { len: 4, .. }));
assert!(matches!(m_tw.prog.teddy, None) && !m_tw.has_teddy());
let p_tw: Pike = pike_unicode("(?i)s[^Z]+XYZW")?;
assert!(matches!(p_tw.prog.rev_inner, Some(_)) && matches!(p_tw.prog.inner, InnerSkip::Lit { len: 4, .. }));
assert!(matches!(p_tw.prog.teddy, None) && !p_tw.prog.teddy_full);
let mut htw: Vec<u8> = Vec::with_capacity(128);
rt::push_bytes(&mut htw, "prefix XYZW decoy 000000000000000 ".as_bytes());
rt::push_bytes(&mut htw, "s12\n34XYZW tail ".as_bytes());
htw.extend_from_slice(b"\xc5\xbfABXYZW end ");
rt::push_bytes(&mut htw, "S99\nXYZW tail ".as_bytes());
rt::push_bytes(&mut htw, "sZskipXYZ ".as_bytes());
let dtw = &htw[..];
assert!(dtw.len() >= 64);
let mut m_tw0: Matcher = pf_test_no_inner("(?i)s[^Z]+XYZW", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
m_tw0.prog.teddy = None;
m_tw0.prog.teddy_full = false;
pf_check_matcher_all(&m_tw, dtw, Some(3));
assert!(pf_spans_eq(&find_all_bytes(&m_tw, dtw), &find_all_bytes(&m_tw0, dtw)));
let m_abc: Matcher = Matcher::compile("(?i)abcs@", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_abc.prog.lead, LeadSkip::Fold { .. }) && matches!(m_abc.prog.teddy, None));
let m_tf: Matcher = Matcher::compile("foo|bar", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_tf.prog.teddy, Some(_)) && m_tf.prog.teddy_full);
let m_srv: Matcher = Matcher::compile("(?i)service", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_srv.prog.inner, InnerSkip::Lit { len: 6, .. }) && matches!(m_srv.prog.teddy, None));
let p_srv: Pike = pike_unicode("(?i)service")?;
assert!(matches!(p_srv.prog.inner, InnerSkip::Lit { len: 6, .. }) && matches!(p_srv.prog.teddy, None));
// Folded rev_nfa_can_contain_lit uses Alphabet.ascii, including the uppercase fold twin.
let m_fz: Matcher = Matcher::compile("(?i)(?s)[0-9]{2}[^z]+xyzw", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_fz.prog.rev_inner, Some(_)) && matches!(m_fz.prog.inner, InnerSkip::Lit { len: 4, .. }));
let m_fz_no: Matcher = Matcher::compile("(?i)(?s)[0-9]{2}[a-z\\n]+xyzw", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_fz_no.prog.rev_inner, None) && matches!(m_fz_no.prog.inner, InnerSkip::None));
let m_fz_up: Matcher = Matcher::compile("(?s)[0-9]{2}[A-Z\\n]+(?i)xyzw", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_fz_up.prog.rev_inner, None));
let m_small: Matcher = Matcher::compile("(?s)[01]{4}1[01\\n]*XYZW", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_small.prog.rev_inner, Some(_)));
// match_dfa stops at max_states: 512 states caps reverse-prefix DFA construction early.
let (rm_cap, cls_cap, f1, s1, b1) = pf_cap_dfa("(?s)[01]{10}1[01\\n]*", REV_INNER_MAX_STATES)?;
assert!(f1 && s1 && !b1);
assert!(rm_cap.accepts.len() as u64 > REV_INNER_MAX_STATES);
assert!((rm_cap.accepts.len() as u64) <= REV_INNER_MAX_STATES + cls_cap);
let (rm_big, _cls_big, f2, s2, b2) = pf_cap_dfa("(?s)[01]{10}1[01\\n]*", MATCH_STATES)?;
assert!(f2 && s2 && rm_big.accepts.len() as u64 > REV_INNER_MAX_STATES);
assert!((rm_big.accepts.len() > 1000 || b2));
let m_cap: Matcher = Matcher::compile("(?s)[0-9]{10}1[0-9\\n]*XYZW", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_cap.prog.teddy, None));
assert!(matches!(m_cap.prog.rev_inner, None));
assert!(matches!(m_cap.prog.inner, InnerSkip::Lit { len: 4, line_bound: false, use_before: true, .. }));
assert!(matches!(m_cap.inner, InnerSkip::Lit { len: 4, line_bound: false, use_before: true, .. }));
let m_cap0: Matcher = pf_test_no_inner("(?s)[0-9]{10}1[0-9\\n]*XYZW", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let hcap: &[u8] = b"xx 00000000000XYZW 01010101011\n0101XYZW yy........ 0101XYZW.............";
assert!(inner_ready(m_cap.prog.inner, hcap, 0));
assert!(inner_ready(m_cap.prog.inner, hcap, 39));
assert_eq!(inner_find_hit(m_cap.prog.inner, hcap, 0), 14);
let got_cap = find_bytes(&m_cap, hcap);
assert!(pf_opt_span_eq(got_cap, Some(Span { lo: 19, hi: 39 })));
assert!(pf_opt_span_eq(got_cap, find_bytes(&m_cap0, hcap)));
let all_cap = find_all_bytes(&m_cap, hcap);
assert_eq!(all_cap.len() as u64, 1);
assert!(pf_opt_span_eq(Some(all_cap[0]), Some(Span { lo: 19, hi: 39 })));
assert!(pf_spans_eq(&all_cap, &find_all_bytes(&m_cap0, hcap)));
Ok(())
});
}

pub(crate) fn pf_check_offsets(m: &Matcher, d: &[u8]) {
for off in 0u64..d.len() as u64 + 1 {
assert!(pf_opt_span_eq(m.find_bytes_at(d, off), bytes_search_slow(m, d, off)));
}
}

#[test]
fn bytes_search_slow_with_re_queries_inner_after_decoy_and_find_all_prefers_inner_over_weak_lead() {
rt::testing::check(|| {
// 1. Slow concurrent scan re-queries inner after a decoy hit and advances `inner_hit`.
let m_at: Matcher = Matcher::compile("(?i:[a-z0-9]{12}\\.(?-i:indexv1)\\.[a-z0-9_-]{55,65})", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_at.un.trans.is_empty() && m_at.accepts.len() > 64 && !matches!(m_at.prog.inner, InnerSkip::None));
let mut hb: Vec<u8> = Vec::with_capacity(320);
rt::push_bytes(&mut hb, "badbadbadbad.indexv1.short \u{00e9} ".as_bytes());
for _ in 0u64..100 {
rt::push_byte(&mut hb, b'.');
}
let real_start: u64 = hb.len() as u64;
rt::push_bytes(&mut hb, "abcdefghijkl.indexv1.qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq".as_bytes());
rt::push_bytes(&mut hb, " ... xyz.indexv1.short ".as_bytes());
for _ in 0u64..40 {
rt::push_byte(&mut hb, b'.');
}
let d = &hb[..];
let decoy_hit: u64 = inner_find_hit(m_at.prog.inner, d, 0);
let real_hit: u64 = inner_find_hit(m_at.prog.inner, d, decoy_hit + 1);
assert!(decoy_hit == 12 && real_hit == real_start + 12);
pf_check_matcher_all(&m_at, d, Some(1));
assert!(pf_opt_span_eq(find_bytes(&m_at, d), Some(Span { lo: real_start, hi: real_start + 81 })));
let mut live_at: Vec<LiveStart> = vec![LiveStart { state: 0, lo: 0 }; m_at.accepts.len()];
let mut seen_at: Vec<u64> = vec![0; m_at.accepts.len()];
let mut ih: Option<u64> = Some(decoy_hit);
let sp_ih: Option<Span> = bytes_search_slow_with(&m_at, d, 0, 1, &mut live_at, &mut seen_at, false, [0u8; 32], 0, &[], &mut ih);
assert!(ih == Some(real_hit));
assert!(pf_opt_span_eq(sp_ih, Some(Span { lo: real_start, hi: real_start + 81 })));
// 2. A word-preceded false candidate right at the jumped-to floor must refresh `prev_w`.
let m_wb: Matcher = Matcher::compile("\\b[a-z0-9]{12}\\.indexv1\\.[a-z0-9_-]{55,65}\\b", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_wb.word_start != 1 && m_wb.un.trans.is_empty() && m_wb.accepts.len() > 64);
assert!(!matches!(m_wb.prog.inner, InnerSkip::None));
let mut hw: Vec<u8> = Vec::with_capacity(256);
rt::push_bytes(&mut hw, "badbadbadbad.indexv1.short ....................x".as_bytes());
rt::push_bytes(&mut hw, "abcdefghijkl.indexv1.qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq".as_bytes());
rt::push_bytes(&mut hw, ". .  ".as_bytes());
let real_wb_start: u64 = hw.len() as u64;
rt::push_bytes(&mut hw, "abcdefghijkl.indexv1.qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq".as_bytes());
rt::push_bytes(&mut hw, " ... badbadbadbad.indexv1.short ".as_bytes());
let dw = &hw[..];
let fast_wb: Vec<Span> = find_all_bytes(&m_wb, dw);
assert!(fast_wb.len() == 1 && fast_wb[0].lo == real_wb_start && fast_wb[0].hi == real_wb_start + 81);
pf_check_matcher_all(&m_wb, dw, Some(1));
// 3. `search_forward_only` exhausts 32 decoys and hands the watermark to the slow scan.
let mut hs: Vec<u8> = Vec::with_capacity(1200);
for _ in 0u64..40 {
rt::push_bytes(&mut hs, "badbadbadbad.indexv1.short ".as_bytes());
}
for _ in 0u64..120 {
rt::push_byte(&mut hs, b'.');
}
let fwd_real: u64 = hs.len() as u64;
rt::push_bytes(&mut hs, "abcdefghijkl.indexv1.qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq".as_bytes());
rt::push_bytes(&mut hs, " tail".as_bytes());
let ds = &hs[..];
assert!(pf_opt_span_eq(find_bytes(&m_at, ds), Some(Span { lo: fwd_real, hi: fwd_real + 81 })));
assert!(pf_opt_span_eq(find_bytes(&m_at, ds), bytes_search_slow(&m_at, ds, 0)));
// 4. Short-line `floor > hit - min_b` terminates, including the post-jump `at < inner_lim` `use_nib` guard.
let m_sf: Matcher = Matcher::compile("[0-9]{8}.{0,64}ERROR", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let mut sf: Vec<u8> = Vec::with_capacity(300);
rt::push_bytes(&mut sf, "\nERROR\n..ERROR\n..ERROR\n".as_bytes());
for _ in 0u64..40 {
rt::push_byte(&mut sf, b'.');
}
rt::push_bytes(&mut sf, "\n12345678ERROR\n........ 12345678ERROR tail\nERROR end".as_bytes());
let dsf = &sf[..];
pf_check_matcher_all(&m_sf, dsf, Some(2));
let min_b: u64 = inner_min_before(m_sf.prog.inner);
let (fl_sf, hit_sf) = inner_next_window(&m_sf.prog, &m_sf.alphabet, dsf, 0);
assert!(fl_sf + min_b > hit_sf);
let (fl2, hit2) = inner_next_window(&m_sf.prog, &m_sf.alphabet, dsf, fl_sf);
assert!(fl2 > fl_sf && fl2 + min_b > hit2 && dsf.len() as u64 - fl2 >= 32 && dsf[fl2 as usize] == b'.');
let mut live_sf: Vec<LiveStart> = vec![LiveStart { state: 0, lo: 0 }; m_sf.accepts.len()];
let mut seen_sf: Vec<u64> = vec![0; m_sf.accepts.len()];
let mut nib_sf: [u8; 32] = [0u8; 32];
for b in 48u64..58 {
ascii_nib_add(&mut nib_sf, b as u8);
}
assert!(!ascii_nib_hit(nib_sf, dsf[fl2 as usize]));
let mut ih_sf: Option<u64> = Some(hit_sf);
let sp_sf: Option<Span> = bytes_search_slow_with(&m_sf, dsf, fl_sf, 1, &mut live_sf, &mut seen_sf, true, nib_sf, 0, &[], &mut ih_sf);
assert!(pf_opt_span_eq(sp_sf, bytes_search_slow(&m_sf, dsf, fl_sf)));
// 5. 1-byte folded leads with a non-offset-0 inner anchor prefer inner skip;
//    offset-0 `.Byte` and 2+-byte folded leads keep their lead.
let mut bf: Vec<u8> = Vec::with_capacity(512);
for _ in 0u64..10 {
rt::push_bytes(&mut bf, "eXeYeeZ".as_bytes());
}
rt::push_bytes(&mut bf, " E\u{212a}abcXYZW ek9XYZW EK12XYZW ekabcxyzw eXeZ ekZXYZW ...e12xyzw EabcZXYZW ".as_bytes());
for _ in 0u64..10 {
rt::push_bytes(&mut bf, "eSeRvIcE-".as_bytes());
}
rt::push_bytes(&mut bf, " e\u{017f}ervice ESERVICE eServic eServicXX ".as_bytes());
rt::push_bytes(&mut bf, "QZ@@@@@@@@@@@@@@@QZ@@@@@@@@@@@@@@@QZ@@@@@@@@@@@@@@@ qz".as_bytes());
for i in 0u64..32 {
rt::push_bytes(&mut bf, (if i % 2 == 0 {
"\u{00e9}"
} else {
"\u{00e8}"
}).as_bytes());
}
rt::push_byte(&mut bf, b'@');
let df = &bf[..];
let weak: [(Str, Option<u64>); 3] = [(Str::lit("(?i)ek[^Z]+XYZW"), Some(4)), (Str::lit("(?i)e[^Z]+XYZW"), None), (Str::lit("(?i)eservice"), None)];
for (pat, want) in weak.iter() {
let m: Matcher = Matcher::compile(pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let ok = m.fwd.direct.len() >= 512 && lead_allows_inner(m.prog.lead);
assert!(ok && !matches!(m.prog.inner, InnerSkip::None), "{}", pat);
pf_check_matcher_all(&m, df, *want);
if matches!(*want, None) {
assert!(find_all_bytes(&m, df).len() >= 2, "{}", pat);
}
pf_check_offsets(&m, df);
}
let m_qf: Matcher = Matcher::compile("(?i:qz)[\u{00e9}\u{00e8}]{32}@", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_qf.fwd.direct.len() >= 512 && matches!(m_qf.prog.lead, LeadSkip::Fold { full: false, .. }));
assert!(!lead_allows_inner(m_qf.prog.lead) && !matches!(m_qf.prog.inner, InnerSkip::None));
pf_check_matcher_all(&m_qf, df, Some(1));
pf_check_offsets(&m_qf, df);
let m_za: Matcher = Matcher::compile("(?i)z.{0,20}a", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_za.fwd.direct.len() >= 512 && m_za.un.trans.is_empty());
assert!(lead_allows_inner(m_za.prog.lead) && matches!(m_za.prog.inner, InnerSkip::Byte { max_before: 0, .. }));
let m_zs: Matcher = Matcher::compile("(?i)z[a-z]*", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(m_zs.fwd.direct.len() >= 512 && matches!(m_zs.prog.inner, InnerSkip::Byte { max_before: 0, .. }));
let dz: &[u8] = b"za\nZa\nz123a\nzzzz\n";
pf_check_matcher_all(&m_za, dz, Some(3));
pf_check_matcher_all(&m_zs, dz, Some(4));
Ok(())
});
}
