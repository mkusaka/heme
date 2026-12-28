//! `pkg/regex/regex_prefilter_tests.blood`.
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
assert!(pf_opt_span_eq(find(&m, "sherlock"), Some(Span { lo: 0, hi: 8 })));
assert!(pf_opt_span_eq(find(&m, "SHERLOCK"), Some(Span { lo: 0, hi: 8 })));
assert!(pf_opt_span_eq(find(&m, "ſherlock"), Some(Span { lo: 0, hi: 9 })));
assert!(pf_opt_span_eq(find(&m, "sherlocK"), Some(Span { lo: 0, hi: 10 })));
assert!(pf_opt_span_eq(find(&m, "ſherlocK"), Some(Span { lo: 0, hi: 11 })));
assert!(pf_opt_span_eq(find(&m, "ſHERLOCK"), Some(Span { lo: 0, hi: 11 })));
// Long haystack spanning 128B, 64B, 32B, and tail with dense false-positive h..c pairs
// failing each neighbor mask (prev, next, prev2, next2) and middle bytes, plus ill-formed UTF-8.
let mut b: Bytes = Bytes::with_capacity(1024);
rt::push_bytes(&mut b, "the chamber watched xherlock shxrlock sherxxck sherlocx shaxxxck ".as_bytes());
rt::push_bytes(&mut b, "herloc HxxxxC hxxxxc ſherxock sherlxck which church clock ".as_bytes());
rt::push_bytes(&mut b, b"\xc5herlock \xbfherlock sherloc\xe2\x84 \xffherlock sherloc\x80 ");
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
let mut from: u64 = 0;
while from <= d.len() as u64 {
assert_eq!(inner_find_hit(m.inner, d, from), pf_oracle_inner(m.inner, d, from));
let slow: Option<Span> = bytes_search_slow(&m, d, from);
assert!(pf_opt_span_eq(m.find_bytes_at(d, from), slow));
assert!(m.is_match_bytes_at(d, from) == matches!(slow, Some(_)));
from += 1;
}
Ok(())
});
}

pub(crate) fn pf_sweep_boundaries(m: &Matcher, variants: &[Str; 4], exact8: &str) {
let lens: [u64; 18] = [0, 7, 8, 9, 10, 11, 15, 31, 32, 33, 63, 64, 65, 95, 96, 127, 128, 129];
for vi in 0u64..4 {
let tok = &variants[vi as usize];
let tlen: u64 = tok.len() as u64;
for li in 0u64..18 {
let n: u64 = lens[li as usize];
// Empty-match haystack filled with common `h` to stress false-positive rejection.
let mut no_hit: Bytes = Bytes::with_capacity(n as usize);
for _ in 0..n {
rt::push_byte(&mut no_hit, b'h');
}
let dn = &no_hit[..];
assert_eq!(inner_find_hit(m.inner, dn, 0), pf_oracle_inner(m.inner, dn, 0));
pf_check_matcher_all(m, dn, Some(0));
if n >= tlen {
// Match at start.
let mut bs: Bytes = Bytes::with_capacity(n as usize);
rt::push_bytes(&mut bs, tok.as_bytes());
for _ in tlen..n {
rt::push_byte(&mut bs, b'.');
}
pf_check_matcher_all(m, &bs, Some(1));
// Match at exact end.
let mut be: Bytes = Bytes::with_capacity(n as usize);
for _ in 0..(n - tlen) {
rt::push_byte(&mut be, b'.');
}
rt::push_bytes(&mut be, tok.as_bytes());
let de = &be[..];
pf_check_matcher_all(m, de, Some(1));
assert!(pf_opt_span_eq(find_bytes(m, de), Some(Span { lo: n - tlen, hi: n })));
}
}
// Sweep every `starts` placement crossing 31/32/63/64/95/96/127/128/129 inside a 260 B buffer.
let total_len: u64 = 260;
let positions: [u64; 17] = [0, 1, 29, 30, 31, 32, 33, 61, 62, 63, 64, 65, 94, 95, 125, 126, 127];
for pi in 0u64..17 {
let pos: u64 = positions[pi as usize];
let mut b: Bytes = Bytes::with_capacity(total_len as usize);
for _ in 0..pos {
rt::push_byte(&mut b, b'.');
}
rt::push_bytes(&mut b, tok.as_bytes());
for _ in (pos + tlen)..total_len {
rt::push_byte(&mut b, b'.');
}
let d = &b[..];
assert!(pf_opt_span_eq(find_bytes(m, d), Some(Span { lo: pos, hi: pos + tlen })));
assert_eq!(inner_find_hit(m.inner, d, 0), pf_oracle_inner(m.inner, d, 0));
assert_eq!(inner_find_hit(m.inner, d, pos), pf_oracle_inner(m.inner, d, pos));
assert_eq!(inner_find_hit(m.inner, d, pos + 1), pf_oracle_inner(m.inner, d, pos + 1));
}
// Also place match right at 128, 129, 130, 191, 192, and 260 - tlen.
let tail_pos: [u64; 6] = [128, 129, 130, 191, 192, total_len - tlen];
for pi in 0u64..6 {
let pos: u64 = tail_pos[pi as usize];
let mut b: Bytes = Bytes::with_capacity(total_len as usize);
for _ in 0..pos {
rt::push_byte(&mut b, b'.');
}
rt::push_bytes(&mut b, tok.as_bytes());
for _ in (pos + tlen)..total_len {
rt::push_byte(&mut b, b'.');
}
let d = &b[..];
assert!(pf_opt_span_eq(find_bytes(m, d), Some(Span { lo: pos, hi: pos + tlen })));
assert_eq!(inner_find_hit(m.inner, d, 0), pf_oracle_inner(m.inner, d, 0));
}
}
// Exact `starts` = 31, 32, 33, 63, 64, 65, 95, 96, 97, 127, 128, 129 (for min_before=1, gap=5, min_after2=1,
// overhead = 7 bytes so len = starts + 7).
let starts_vals: [u64; 12] = [31, 32, 33, 63, 64, 65, 95, 96, 97, 127, 128, 129];
for si in 0u64..12 {
let n: u64 = starts_vals[si as usize] + 7;
let mut b: Bytes = Bytes::with_capacity(n as usize);
for _ in 0..(n - 8) {
rt::push_byte(&mut b, b'.');
}
rt::push_bytes(&mut b, exact8.as_bytes());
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
let mut b: Bytes = Bytes::with_capacity(280);
for _ in 0u64..280 {
rt::push_byte(&mut b, b'.');
}
// False positives: x h . c . (bad next/prev2/next2) at offsets 3, 35, 67, 99, 131, 195, 227.
let bad_offs: [u64; 7] = [3, 35, 67, 99, 131, 195, 227];
for bi in 0u64..7 {
let p: u64 = bad_offs[bi as usize];
b[(p - 1) as usize] = b'x';
b[p as usize] = b'h';
b[(p + 1) as usize] = b'!';
b[(p + 4) as usize] = b'z';
b[(p + 5) as usize] = b'c';
b[(p + 6) as usize] = b'w';
}
// True hit at offset 235 (in tail) and also test with true hits placed in h0/h1/h2/h3/64B/32B.
let good_offs: [u64; 7] = [10, 42, 74, 106, 140, 200, 235];
for gi in 0u64..7 {
let gp: u64 = good_offs[gi as usize];
let mut cur: Bytes = Bytes::with_capacity(280);
rt::push_bytes(&mut cur, &b);
cur[(gp - 1) as usize] = b'x';
cur[gp as usize] = if gi % 2 == 0 {
b'h'
} else {
b'H'
};
cur[(gp + 1) as usize] = b'y';
cur[(gp + 4) as usize] = b'z';
cur[(gp + 5) as usize] = if gi % 3 == 0 {
b'c'
} else {
b'C'
};
cur[(gp + 6) as usize] = b'w';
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
let mut g1: Bytes = Bytes::with_capacity(200);
for _ in 0u64..198 {
rt::push_byte(&mut g1, b'a');
}
rt::push_bytes(&mut g1, "AB".as_bytes());
let dg1 = &g1[..];
let in_g1: InnerSkip = InnerSkip::Pair { b1: b'a', fold1: true, b2: b'b', fold2: true, gap: 1, pick2: true, min_before: 0, max_before: 0, min_after2: 0, prev: any_mask, next: any_mask, prev2: any_mask, next2: any_mask, line_bound: false, before: only_x, use_before: false };
assert_eq!(inner_find_hit(in_g1, dg1, 0), 198);
assert_eq!(inner_find_hit(in_g1, dg1, 198), 198);
assert_eq!(inner_find_hit(in_g1, dg1, 199), 200);
assert_eq!(inner_find_hit(in_g1, dg1, 200), 200);
// Overflow-safe bounds (u64.MAX min_before / gap / min_after2) and gap == 0 guard.
let huge_mb: InnerSkip = InnerSkip::Pair { b1: b'a', fold1: false, b2: b'b', fold2: false, gap: 1, pick2: false, min_before: u64::MAX, max_before: u64::MAX, min_after2: 0, prev: any_mask, next: any_mask, prev2: any_mask, next2: any_mask, line_bound: false, before: only_x, use_before: false };
let huge_ma: InnerSkip = InnerSkip::Pair { b1: b'a', fold1: false, b2: b'b', fold2: false, gap: 1, pick2: false, min_before: 0, max_before: 0, min_after2: u64::MAX, prev: any_mask, next: any_mask, prev2: any_mask, next2: any_mask, line_bound: false, before: only_x, use_before: false };
let huge_gap: InnerSkip = InnerSkip::Pair { b1: b'a', fold1: false, b2: b'b', fold2: false, gap: u64::MAX, pick2: false, min_before: 0, max_before: 0, min_after2: 0, prev: any_mask, next: any_mask, prev2: any_mask, next2: any_mask, line_bound: false, before: only_x, use_before: false };
let zero_gap: InnerSkip = InnerSkip::Pair { b1: b'a', fold1: false, b2: b'a', fold2: false, gap: 0, pick2: false, min_before: 0, max_before: 0, min_after2: 0, prev: any_mask, next: any_mask, prev2: any_mask, next2: any_mask, line_bound: false, before: only_x, use_before: false };
assert_eq!(inner_find_hit(huge_mb, dg1, 0), dg1.len() as u64);
assert_eq!(inner_find_hit(huge_ma, dg1, 0), dg1.len() as u64);
assert_eq!(inner_find_hit(huge_gap, dg1, 0), dg1.len() as u64);
assert_eq!(inner_find_hit(zero_gap, dg1, 0), dg1.len() as u64);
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
for li in 0u64..6 {
let n: u64 = lens[li as usize];
let mut b: Bytes = Bytes::with_capacity((n + 16) as usize);
for _ in 0..n {
rt::push_byte(&mut b, b'a');
}
rt::push_bytes(&mut b, "12XYZQ345".as_bytes());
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
let mut h: Bytes = Bytes::with_capacity(4400);
for _ in 0u64..200 {
rt::push_bytes(&mut h, "plain prose line here\n".as_bytes());
}
pf_check_matcher_all(&m_usc, &h, Some(0));
rt::push_bytes(&mut h, "decoy United States Code and caf\u{00e9} Section\n 5\u{00a0}of title 18,\nUnited States Code ".as_bytes());
rt::push_bytes(&mut h, b"Section\xff 7 of title 42, United States Code \xff");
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
let mut ha: Bytes = Bytes::with_capacity(200);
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
let m_sp_u: Matcher = Matcher::compile(&sp_pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_sp_a: Matcher = Matcher::compile(&sp_pat, CompileOptions { unicode: false, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_sp_u.prog.inner, InnerSkip::Byte { use_before: true, line_bound: false, .. }));
assert!(matches!(m_sp_a.prog.inner, InnerSkip::Byte { use_before: true, line_bound: false, .. }));
let hs: Str = Str::lit("zzzz=123456 99999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999 a=1234 ;\n  alpha = val1&beta=val2\n\u{00a0}gamma=val3 z=9999");
let mut m_sp_u0: Matcher = Matcher::compile(&sp_pat, CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
m_sp_u0.prog.inner = InnerSkip::None;
let mut m_sp_a0: Matcher = Matcher::compile(&sp_pat, CompileOptions { unicode: false, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
m_sp_a0.prog.inner = InnerSkip::None;
let cu = m_sp_u.captures_all(&hs);
let cu0 = m_sp_u0.captures_all(&hs);
assert!(cu.len() == 3 && cu0.len() == 3);
for i in 0..3u64 {
assert!(pf_opt_span_eq(cu[i as usize].get(0), cu0[i as usize].get(0)));
assert!(pf_opt_span_eq(cu[i as usize].get(1), cu0[i as usize].get(1)));
}
let ca = m_sp_a.captures_all(&hs);
let ca0 = m_sp_a0.captures_all(&hs);
assert!(ca.len() == 2 && ca0.len() == 2);
for i in 0..2u64 {
assert!(pf_opt_span_eq(ca[i as usize].get(0), ca0[i as usize].get(0)));
assert!(pf_opt_span_eq(ca[i as usize].get(1), ca0[i as usize].get(1)));
}
assert!(find_all(&m_sp_u, &hs).len() == 3 && find_all(&m_sp_a, &hs).len() == 2);
let hs_miss: Str = Str::lit("99999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999 a=1234 b=5678 z=9999");
assert!(!m_sp_u.is_match_bytes_at(hs_miss.as_bytes(), 0) && !m_sp_a.is_match_bytes_at(hs_miss.as_bytes(), 0));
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
let m_big_lit: Matcher = Matcher::compile("[0-9][ab]{200,}aaa[x\\n]", rt)?;
let m_big_dot: Matcher = Matcher::compile("[0-9].{200,}aaa[x\\n]", rt)?;
let m_big_pair: Matcher = Matcher::compile("[0-9][ab]{200,}a[ab]a[x\\n]", rt)?;
let m_big_byte: Matcher = Matcher::compile("[0-9][ab]{200,}a[x\\n]", rt)?;
let m_big_fold: Matcher = Matcher::compile("[0-9][AB]{200,}(?i:aaa)[x\\n]", rt)?;
assert!(matches!(m_big_lit.prog.inner, InnerSkip::None));
assert!(matches!(m_big_dot.prog.inner, InnerSkip::None));
assert!(matches!(m_big_pair.prog.inner, InnerSkip::None));
assert!(matches!(m_big_byte.prog.inner, InnerSkip::None));
assert!(matches!(m_big_fold.prog.inner, InnerSkip::None));
let m_bnd_lit: Matcher = Matcher::compile("[0-9][ab\\n]{1000,1001}aaa", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_bnd_pair: Matcher = Matcher::compile("[0-9][ab\\n]{1000,1001}a[ab]a", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_bnd_fold: Matcher = Matcher::compile("[0-9][A\\n]{1000,1001}(?i:aaa)", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m_bnd_lit.prog.inner, InnerSkip::Lit { use_before: false, line_bound: false, .. }));
assert!(matches!(m_bnd_pair.prog.inner, InnerSkip::Pair { use_before: false, line_bound: false, .. }));
assert!(matches!(m_bnd_fold.prog.inner, InnerSkip::Lit { use_before: false, line_bound: false, .. }));
let mut ha: Bytes = Bytes::with_capacity(2000);
for _ in 0u64..1500 {
rt::push_byte(&mut ha, b'a');
}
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
let mut hu: Bytes = Bytes::with_capacity(64);
rt::push_bytes(&mut hu, "\u{00e9} XYZW".as_bytes());
for _ in 0u64..40 {
rt::push_byte(&mut hu, b'.');
}
let du = &hu[..];
let (fl, ht) = inner_next_window(m_u.prog.inner, &m_u.prog, &m_u.alphabet, du, 1);
assert!(fl == du.len() as u64 && ht == du.len() as u64);
assert!(pf_opt_span_eq(m_u.find_bytes_at(du, 0), Some(Span { lo: 0, hi: 7 })));
assert!(pf_opt_span_eq(m_u.find_bytes_at(du, 1), bytes_search_slow(&m_u, du, 1)));
assert!(matches!(m_u.find_bytes_at(du, 1), None));
Ok(())
});
}
