//! `pkg/regex/regex_prefilter_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_aho::*;
#[allow(unused_imports)]
use crate::tests_compile_options::*;
#[allow(unused_imports)]
use crate::tests_fast_lit::*;
#[allow(unused_imports)]
use crate::tests_l2_regex_fast::*;
#[allow(unused_imports)]
use crate::tests_parse_bounds::*;
#[allow(unused_imports)]
use crate::tests_pike_perf::*;
#[allow(unused_imports)]
use crate::tests_posix_dialect::*;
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
fn inner_pair_simd_unicode_i_sherlock_matches_long_s_kelvin_offsets_and_near_misses() {
rt::testing::check(|| {
let m: Matcher = Matcher::compile("(?i)sherlock", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m.inner, InnerSkip::Pair { .. }));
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

#[test]
fn inner_pair_simd_boundary_sweep_across_31_32_63_64_127_128_129_b_and_end_of_input() {
rt::testing::check(|| {
let m: Matcher = Matcher::compile("(?i)sherlock", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
assert!(matches!(m.inner, InnerSkip::Pair { .. }));
let variants: [Str; 4] = [Str::lit("Sherlock"), Str::lit("ſherlock"), Str::lit("sherlocK"), Str::lit("ſherlocK")];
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
pf_check_matcher_all(&m, dn, Some(0));
if n >= tlen {
// Match at start.
let mut bs: Bytes = Bytes::with_capacity(n as usize);
rt::push_bytes(&mut bs, tok.as_bytes());
for _ in tlen..n {
rt::push_byte(&mut bs, b'.');
}
pf_check_matcher_all(&m, &bs, Some(1));
// Match at exact end.
let mut be: Bytes = Bytes::with_capacity(n as usize);
for _ in 0..(n - tlen) {
rt::push_byte(&mut be, b'.');
}
rt::push_bytes(&mut be, tok.as_bytes());
let de = &be[..];
pf_check_matcher_all(&m, de, Some(1));
assert!(pf_opt_span_eq(find_bytes(&m, de), Some(Span { lo: n - tlen, hi: n })));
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
assert!(pf_opt_span_eq(find_bytes(&m, d), Some(Span { lo: pos, hi: pos + tlen })));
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
assert!(pf_opt_span_eq(find_bytes(&m, d), Some(Span { lo: pos, hi: pos + tlen })));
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
rt::push_bytes(&mut b, "SHERLOCK".as_bytes());
let d = &b[..];
assert!(pf_opt_span_eq(find_bytes(&m, d), Some(Span { lo: n - 8, hi: n })));
assert_eq!(inner_find_hit(m.inner, d, 0), n - 7);
}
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
// Other real InnerSkip.Pair patterns (exact & folded, pick2 true/false).
let m_svc: Matcher = Matcher::compile("(?i)service", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_kel: Matcher = Matcher::compile("(?i)kelvin", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let m_dt: Matcher = Matcher::compile("[0-9]{4}-[0-9]{2}-[0-9]{2}", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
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
