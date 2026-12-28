//! `pkg/regex/aho_tests.blood`.
use crate::*;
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
#[allow(unused_imports)]
use crate::tests_word_boundary::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AhoCase {
Exact,
Fold,
}

pub(crate) fn opt_span_eq(a: Option<Span>, b: Option<Span>) -> bool {
match a {
None => matches!(b, None),
Some(sa) => match b {
Some(sb) => sa.lo == sb.lo && sa.hi == sb.hi,
None => false,
},
}
}

pub(crate) fn ref_aho_find(needles: &Vec<Str>, d: &[u8], from: u64, tie: AcTie, casing: AhoCase) -> Option<Span> {
if from > d.len() as u64 {
return None;
}
for lo in from..d.len() as u64 {
let mut found: bool = false;
let mut best_hi: u64 = 0;
for needle in needles.iter() {
let pat = needle.as_bytes();
if pat.len() as u64 > d.len() as u64 - lo {
continue;
}
let mut ok: bool = true;
for k in 0u64..pat.len() as u64 {
let hb: u8 = if casing == AhoCase::Fold {
d[(lo + k) as usize].to_ascii_lowercase()
} else {
d[(lo + k) as usize]
};
let pb: u8 = if casing == AhoCase::Fold {
pat[k as usize].to_ascii_lowercase()
} else {
pat[k as usize]
};
if hb != pb {
ok = false;
break;
}
}
if ok {
let hi: u64 = lo + pat.len() as u64;
if tie == AcTie::First {
return Some(Span { lo, hi });
}
if !found || hi > best_hi {
found = true;
best_hi = hi;
}
}
}
if found {
return Some(Span { lo, hi: best_hi });
}
}
None
}

pub(crate) fn push_num4(out: &mut Bytes, i: u64) {
rt::push_byte(out, b'0' + ((i / 1000) % 10) as u8);
rt::push_byte(out, b'0' + ((i / 100) % 10) as u8);
rt::push_byte(out, b'0' + ((i / 10) % 10) as u8);
rt::push_byte(out, b'0' + (i % 10) as u8);
}

pub(crate) fn push_fillers(out: &mut Vec<Str>, prefixes: &[u8], count: u64, suffix: &str) -> Result<(), Malformed> {
let mut s: Bytes = Bytes::new();
for i in 0u64..count {
s.clear();
rt::push_byte(&mut s, prefixes[(i % prefixes.len() as u64) as usize]);
rt::push_byte(&mut s, b'_');
push_num4(&mut s, i);
rt::push_bytes(&mut s, suffix.as_bytes());
out.push(bytes_to_str(&s)?);
}
Ok(())
}

pub(crate) fn walk_node(ac: &AhoCorasick, s: &[u8]) -> u32 {
let mut st: u32 = 0;
for &b in s.iter() {
st = ac_child(&ac.nodes, &ac.edges, st, b);
if st == AC_NONE {
return AC_NONE;
}
}
st
}

pub(crate) fn is_sparse(ac: &AhoCorasick, s: &[u8]) -> bool {
let node: u32 = walk_node(ac, s);
node != AC_NONE && ac.dense_row[node as u64 as usize] == AC_NONE
}

pub(crate) fn is_dense_nonroot(ac: &AhoCorasick, s: &[u8]) -> bool {
let node: u32 = walk_node(ac, s);
node != AC_NONE && node != 0 && ac.dense_row[node as u64 as usize] != AC_NONE
}

pub(crate) fn check_all(ac: &AhoCorasick, m: &Matcher, needles: &Vec<Str>, d: &[u8], from: u64, casing: AhoCase) {
let want_first: Option<Span> = ref_aho_find(needles, d, from, AcTie::First, casing);
let want_long: Option<Span> = ref_aho_find(needles, d, from, AcTie::Longest, casing);
assert!(opt_span_eq(ac.find_bytes_at(d, from), want_first));
assert!(opt_span_eq(ac.find_at(m, d, from), want_first));
assert!(opt_span_eq(ac.find_at_mode(m, d, from, true), want_long));
}

pub(crate) fn wide_needles() -> Result<Vec<Str>, Malformed> {
let mut ns: Vec<Str> = Vec::with_capacity(720);
ns.push(Str::lit("ab"));
ns.push(Str::lit("abcdefghijklmnop"));
ns.push(Str::lit("cd_efghijklmnopq"));
ns.push(Str::lit("cd"));
ns.push(Str::lit("zzzzzzzzzzzzqqqq_end"));
ns.push(Str::lit("qqqq"));
ns.push(Str::lit("ppppppppppppuv_end"));
ns.push(Str::lit("uv_win"));
ns.push(Str::lit("mm_shallow"));
push_fillers(&mut ns, b"abcdefghijklmnopqrstuvwxyz0123456789", 700, "_padxyz")?;
Ok(ns)
}

#[test]
fn aho_partial_dense_plain_scan_matches_brute_force_oracle() {
rt::testing::check(|| {
let ns: Vec<Str> = wide_needles()?;
let ac: AhoCorasick = match aho_build(&ns) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
assert!(ac.dense_row.len() as u64 > AC_DENSE_ROWS_MAX);
assert_eq!(ac.row_node.len() as u64, AC_DENSE_ROWS_MAX);
assert_eq!(ac.dense.len() as u64, AC_DENSE_ROWS_MAX * 256);
assert_eq!(ac.first_n, 0);
assert!(!ac.first_nib_ok);
assert!(is_dense_nonroot(&ac, b"ab"));
assert!(is_dense_nonroot(&ac, b"uv_w"));
assert!(is_sparse(&ac, b"abcdefghijklmnop"));
assert!(is_sparse(&ac, b"cd_efghijklmnopq"));
assert!(is_sparse(&ac, b"zzzzzzzzzzzzqqqq"));
assert!(is_sparse(&ac, b"ppppppppppppuv_"));
let bounce_node: u32 = walk_node(&ac, b"ppppppppppppuv_");
assert_eq!(ac.nodes[bounce_node as u64 as usize].out, AC_NONE);
assert_eq!(ac.nodes[bounce_node as u64 as usize].out_link, AC_NONE);
let m: Matcher = Matcher::compile("a", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let cases: &[Str] = &[Str::new(), Str::lit("."), Str::lit("no hit anywhere in this buffer!"), Str::lit("..ab.."), Str::lit("..abcdefghijklmnop.."), Str::lit("..cd_efghijklmnopq.."), Str::lit("..cd_efghijklmnoX.."), Str::lit("..zzzzzzzzzzzzqqqq!"), Str::lit("..zzzzzzzzzzzzqqqq_end!"), Str::lit("..ppppppppppppuv_win...."), Str::lit("..pppppppppppp!....uv_win...."), Str::lit("..ppppppppppppuv_end.."), Str::lit("..pppppppppppp"), Str::lit("..a_0000_padxyz.."), Str::lit("..p_0699_padxyz.."), Str::lit("..p_0699_padxy"), Str::lit("....mm_shallow....")];
for c in cases.iter() {
check_all(&ac, &m, &ns, c.as_bytes(), 0, AhoCase::Exact);
}
let cores: &[Str] = &[Str::lit("abcdefghijklmnop"), Str::lit("cd_efghijklmnopq"), Str::lit("zzzzzzzzzzzzqqqq!"), Str::lit("ppppppppppppuv_win"), Str::lit("pppppppppppp!ab"), Str::lit("pppppppppppp"), Str::lit("cd_efghijklmno")];
let mut hb: Bytes = Bytes::new();
for core in cores.iter() {
for off in 0u64..8 {
for tail in 0u64..4 {
hb.clear();
for _p in 0u64..off {
rt::push_byte(&mut hb, b'.');
}
rt::push_bytes(&mut hb, core.as_bytes());
for _t in 0u64..tail {
rt::push_byte(&mut hb, b'.');
}
check_all(&ac, &m, &ns, &hb, 0, AhoCase::Exact);
}
}
}
let hay: &[u8] = b"..ab..cd_efghijklmnopq..zzzzzzzzzzzzqqqq!";
let froms: &[u64] = &[0, 1, 2, 3, 6, 7, 24, hay.len() as u64 - 1, hay.len() as u64, hay.len() as u64 + 1, hay.len() as u64 + 50];
for &from in froms.iter() {
check_all(&ac, &m, &ns, hay, from, AhoCase::Exact);
}
Ok(())
});
}

#[test]
fn aho_partial_dense_ascii_fold_matches_oracle_across_dense_and_sparse_states() {
rt::testing::check(|| {
let ns: Vec<Str> = wide_needles()?;
let ac: AhoCorasick = match aho_build_fold(&ns, true) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
assert!(ac.dense_row.len() as u64 > AC_DENSE_ROWS_MAX);
assert_eq!(ac.row_node.len() as u64, AC_DENSE_ROWS_MAX);
assert_eq!(ac.dense.len() as u64, AC_DENSE_ROWS_MAX * 256);
assert!(ac.fold);
assert_eq!(ac.first_n, 0);
assert!(!ac.first_nib_ok);
let m: Matcher = Matcher::compile("a", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let cases: &[Str] = &[Str::lit("..AbCdEfGhIjKlMnOp.."), Str::lit("...Cd_EfGhIjKlMnOpQ!"), Str::lit(".cD_eFgHiJkLmNoX."), Str::lit("....ZzZzZzZzZzZzQqQq!"), Str::lit("....ZzZzZzZzZzZzQqQq_EnD!"), Str::lit("..PpPpPpPpPpPpUv_WiN...."), Str::lit("..PPPPPPPPPPPP!....uV_wIn...."), Str::lit("..PPPPPPPPPPPP"), Str::lit("..A_0000_PaDxYz.."), Str::lit("..Z_0025_PADXYZ.."), Str::lit("....NO_MATCH_HERE....")];
for c in cases.iter() {
check_all(&ac, &m, &ns, c.as_bytes(), 0, AhoCase::Fold);
check_all(&ac, &m, &ns, c.as_bytes(), 3, AhoCase::Fold);
}
Ok(())
});
}

#[test]
fn aho_partial_dense_first_n_mask64_skip_handles_sparse_transitions() {
rt::testing::check(|| {
let mut ns: Vec<Str> = Vec::with_capacity(710);
ns.push(Str::lit("q_deep"));
ns.push(Str::lit("q_deep_sparse_hit_123"));
ns.push(Str::lit("z_deep_sparse_hit_456"));
ns.push(Str::lit("z_deep"));
push_fillers(&mut ns, b"qz", 700, "_padxyz")?;
let ac: AhoCorasick = match aho_build(&ns) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
assert!(ac.dense_row.len() as u64 > AC_DENSE_ROWS_MAX);
assert_eq!(ac.row_node.len() as u64, AC_DENSE_ROWS_MAX);
assert_eq!(ac.dense.len() as u64, AC_DENSE_ROWS_MAX * 256);
assert_eq!(ac.first_n, 2);
assert!(!ac.first_nib_ok);
assert!(is_sparse(&ac, b"q_deep_sparse_hit_123"));
assert!(is_sparse(&ac, b"z_deep_sparse_hit_456"));
let m: Matcher = Matcher::compile("a", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let pad80: Str = rt::text::repeat(".", 80);
let pad140: Str = rt::text::repeat(".", 140);
let h1: Str = rt::text(&[&pad80, &"q_deep_sparse_hit_123.."]);
let h2: Str = rt::text(&[&pad140, &"z_deep_sparse_hit_456.."]);
let h3: Str = rt::text(&[&pad80, &"q_0000_padxy!", &pad80, &"z_deep_sparse_hit_456"]);
let h4: Str = rt::text(&[&pad80, &"z_deep_sparse_hit_45"]);
let h5: Str = rt::text(&[&pad140, &"q_0000_padxy"]);
let hays: Vec<Str> = vec![h1, h2, h3, h4, h5];
for h in hays.iter() {
check_all(&ac, &m, &ns, h.as_bytes(), 0, AhoCase::Exact);
check_all(&ac, &m, &ns, h.as_bytes(), 10, AhoCase::Exact);
}
let mut ns1: Vec<Str> = Vec::with_capacity(705);
ns1.push(Str::lit("q_only_sparse_target_99"));
push_fillers(&mut ns1, b"q", 700, "_padxyz")?;
let ac1: AhoCorasick = match aho_build(&ns1) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
assert!(ac1.dense_row.len() as u64 > AC_DENSE_ROWS_MAX);
assert_eq!(ac1.first_n, 1);
let h6: Str = rt::text(&[&pad80, &"q_only_sparse_target_99.."]);
check_all(&ac1, &m, &ns1, h6.as_bytes(), 0, AhoCase::Exact);
Ok(())
});
}

#[test]
fn aho_partial_dense_nibble_simd_skip_handles_sparse_transitions() {
rt::testing::check(|| {
let mut ns: Vec<Str> = Vec::with_capacity(710);
ns.push(Str::lit("q_nib_sparse_target_01"));
ns.push(Str::lit("x_nib_sparse_target_02"));
ns.push(Str::lit("z_nib"));
ns.push(Str::lit("z_nib_sparse_target_03"));
push_fillers(&mut ns, b"qxzjk", 700, "_padxyz")?;
let ac: AhoCorasick = match aho_build(&ns) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
assert!(ac.dense_row.len() as u64 > AC_DENSE_ROWS_MAX);
assert_eq!(ac.row_node.len() as u64, AC_DENSE_ROWS_MAX);
assert_eq!(ac.dense.len() as u64, AC_DENSE_ROWS_MAX * 256);
assert_eq!(ac.first_n, 0);
assert!(ac.first_nib_ok);
assert!(is_sparse(&ac, b"q_nib_sparse_target_01"));
assert!(is_sparse(&ac, b"x_nib_sparse_target_02"));
assert!(is_sparse(&ac, b"z_nib_sparse_target_03"));
let m: Matcher = Matcher::compile("a", CompileOptions { unicode: true, ucp: false, word: false, budget: BudgetMode::ConstBounded, longest: false, dialect: Dialect::Default })?;
let pad48: Str = rt::text::repeat(".", 48);
let pad96: Str = rt::text::repeat(".", 96);
let h1: Str = rt::text(&[&pad48, &"q_nib_sparse_target_01.."]);
let h2: Str = rt::text(&[&pad96, &"z_nib_sparse_target_03.."]);
let h3: Str = rt::text(&[&pad48, &"q_nib_sparse_target_0!", &pad48, &"x_nib_sparse_target_02"]);
let h4: Str = rt::text(&[&pad48, &"q_nib_sparse_target_0"]);
let h5: Str = rt::text(&[&pad96]);
let hays: Vec<Str> = vec![h1, h2, h3, h4, h5];
for h in hays.iter() {
check_all(&ac, &m, &ns, h.as_bytes(), 0, AhoCase::Exact);
check_all(&ac, &m, &ns, h.as_bytes(), 5, AhoCase::Exact);
}
Ok(())
});
}

#[test]
fn aho_partial_dense_wrap_word_rejects_invalid_sparse_hits_without_hiding_valid_ones() {
rt::testing::check(|| {
let mut ns: Vec<Str> = Vec::with_capacity(710);
ns.push(Str::lit("alpha-long-sparse-word"));
ns.push(Str::lit("alpha"));
ns.push(Str::lit("beta"));
ns.push(Str::lit("beta_long_sparse_word"));
ns.push(Str::lit("gamma_long_sparse_word"));
ns.push(Str::lit("delta_long_sparse_word"));
push_fillers(&mut ns, b"abcdefghijklmnopqrstuvwxyz0123456789", 700, "_padxyz")?;
let mut pat: Str = Str::new();
for i in 0u64..ns.len() as u64 {
if i > 0 {
rt::text::push_byte(&mut pat, b'|');
}
pat.push_str(&ns[i as usize]);
}
let m: Matcher = Matcher::compile(&pat, CompileOptions { word: true, budget: BudgetMode::Runtime, unicode: true, ucp: false, longest: false, dialect: Dialect::Default })?;
match &m.wide {
Some(ac) => {
assert!(ac.dense_row.len() as u64 > AC_DENSE_ROWS_MAX);
assert_eq!(ac.row_node.len() as u64, AC_DENSE_ROWS_MAX);
assert!(is_sparse(ac, b"alpha-long-sparse-word"));
assert!(is_sparse(ac, b"beta_long_sparse_word"));
assert!(is_sparse(ac, b"gamma_long_sparse_word"));
},
None => {
assert!(false);
return Ok(());
},
}
assert!(matches!(find(&m, "alpha-long-sparse-word!"), Some(Span { lo: 0, hi: 22 })));
assert!(matches!(find(&m, "alpha-long-sparse-wordx"), Some(Span { lo: 0, hi: 5 })));
assert!(matches!(find(&m, "beta_long_sparse_word!"), Some(Span { lo: 0, hi: 21 })));
assert!(matches!(find(&m, "xgamma_long_sparse_word gamma_long_sparse_word!"), Some(Span { lo: 24, hi: 46 })));
assert!(matches!(find(&m, "gamma_long_sparse_word9 delta_long_sparse_word"), Some(Span { lo: 24, hi: 46 })));
assert!(matches!(find(&m, "xgamma_long_sparse_word9"), None));
Ok(())
});
}

#[test]
fn aho_switches_cleanly_at_exact_ac_dense_rows_max_boundary() {
rt::testing::check(|| {
let a1024: Str = rt::text::repeat("a", 1024);
let e1024: Str = rt::text::repeat("e", 1024);
let t1024: Str = rt::text::repeat("t", 1024);
let o1023: Str = rt::text::repeat("o", 1023);
let o1024: Str = rt::text::repeat("o", 1024);
let ns_eq: Vec<Str> = vec![a1024.clone(), e1024.clone(), t1024.clone(), o1023.clone()];
let ac_eq: AhoCorasick = match aho_build(&ns_eq) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
assert_eq!(ac_eq.nodes.len() as u64, AC_DENSE_ROWS_MAX);
assert_eq!(ac_eq.dense_row.len() as u64, 0);
assert_eq!(ac_eq.row_node.len() as u64, 0);
assert_eq!(ac_eq.dense.len() as u64, AC_DENSE_ROWS_MAX * 256);
assert_eq!(ac_eq.first_n, 0);
assert!(!ac_eq.first_nib_ok);
let ns_gt: Vec<Str> = vec![a1024.clone(), e1024.clone(), t1024.clone(), o1024.clone()];
let ac_gt: AhoCorasick = match aho_build(&ns_gt) {
Some(v) => v,
None => {
assert!(false);
return Ok(());
},
};
assert_eq!(ac_gt.nodes.len() as u64, AC_DENSE_ROWS_MAX + 1);
assert_eq!(ac_gt.dense_row.len() as u64, AC_DENSE_ROWS_MAX + 1);
assert_eq!(ac_gt.row_node.len() as u64, AC_DENSE_ROWS_MAX);
assert_eq!(ac_gt.dense.len() as u64, AC_DENSE_ROWS_MAX * 256);
assert_eq!(ac_gt.first_n, 0);
assert!(!ac_gt.first_nib_ok);
let ha: Str = rt::text(&[&"...", &a1024, &".."]);
let he: Str = rt::text(&[&"...", &e1024, &".."]);
let ht: Str = rt::text(&[&"...", &t1024, &".."]);
let ho_short: Str = rt::text(&[&"...", &o1023, &".."]);
let ho_long: Str = rt::text(&[&"...", &o1024, &".."]);
let ha_short: Str = rt::text::repeat("a", 1023);
assert!(matches!(ac_eq.find_bytes_at(ha.as_bytes(), 0), Some(Span { lo: 3, hi: 1027 })));
assert!(matches!(ac_gt.find_bytes_at(ha.as_bytes(), 0), Some(Span { lo: 3, hi: 1027 })));
assert!(matches!(ac_eq.find_bytes_at(he.as_bytes(), 0), Some(Span { lo: 3, hi: 1027 })));
assert!(matches!(ac_gt.find_bytes_at(he.as_bytes(), 0), Some(Span { lo: 3, hi: 1027 })));
assert!(matches!(ac_eq.find_bytes_at(ht.as_bytes(), 0), Some(Span { lo: 3, hi: 1027 })));
assert!(matches!(ac_gt.find_bytes_at(ht.as_bytes(), 0), Some(Span { lo: 3, hi: 1027 })));
assert!(matches!(ac_eq.find_bytes_at(ho_short.as_bytes(), 0), Some(Span { lo: 3, hi: 1026 })));
assert!(matches!(ac_gt.find_bytes_at(ho_short.as_bytes(), 0), None));
assert!(matches!(ac_gt.find_bytes_at(ho_long.as_bytes(), 0), Some(Span { lo: 3, hi: 1027 })));
assert!(matches!(ac_eq.find_bytes_at(ha_short.as_bytes(), 0), None));
assert!(matches!(ac_gt.find_bytes_at(ha_short.as_bytes(), 0), None));
Ok(())
});
}
