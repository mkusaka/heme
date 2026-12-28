//! `apps/bgrep/alt/plan.blood`.
use crate::*;

pub(crate) fn build_regex_teddy(needles: &Vec<Vec<u8>>, fold: bool, non_empty: u64) -> Option<heme_regex::Teddy> {
if non_empty < 2 || non_empty > 64 {
return None;
}
if non_empty == needles.len() as u64 {
return heme_regex::Teddy::from_vecs(needles, fold);
}
let mut filtered: Vec<Vec<u8>> = Vec::with_capacity(non_empty as usize);
for i in 0..needles.len() as u64 {
if !needles[i as usize].is_empty() {
filtered.push(rt::clone_vec(&needles[i as usize]));
}
}
heme_regex::Teddy::from_vecs(&filtered, fold)
}

/// Builds the wide Aho–Corasick automaton from `needles` in alternation order, or `None`
/// when a needle is not valid UTF-8 (never for a pattern-derived needle).
pub(crate) fn build_wide(needles: &Vec<Vec<u8>>, fold: bool) -> Option<heme_regex::AhoCorasick> {
let mut strs: Vec<Str> = Vec::with_capacity(needles.len());
for i in 0..needles.len() as u64 {
let n = &needles[i as usize];
match bytes_to_str(n) {
Ok(sv) => strs.push(sv.clone()),
Err(_) => return None,
}
}
heme_regex::aho_build_fold(&strs, fold)
}

pub(crate) fn build_first_byte_csr(needles: &Vec<Vec<u8>>, fold: bool) -> (Vec<u32>, Vec<u32>) {
let mut counts: Vec<u32> = vec![0; 256];
let mut total: u64 = 0;
for i in 0..needles.len() as u64 {
let h = &needles[i as usize];
if h.is_empty() {
continue;
}
let b0: u8 = if fold {
h[0].to_ascii_lowercase()
} else {
h[0]
};
counts[b0 as u64 as usize] = counts[b0 as u64 as usize] + 1;
total += 1;
if fold {
let b1: u8 = unfold_byte(b0);
if b1 != b0 {
counts[b1 as u64 as usize] = counts[b1 as u64 as usize] + 1;
total += 1;
}
}
}
let mut offs: Vec<u32> = Vec::with_capacity(257);
let mut sum: u32 = 0;
for b in 0u64..256 {
offs.push(sum);
sum += counts[b as usize];
}
offs.push(sum);
let mut cur: Vec<u32> = rt::clone_vec(&offs);
let mut idxs: Vec<u32> = vec![0; total as usize];
for i in 0..needles.len() as u64 {
let h = &needles[i as usize];
if h.is_empty() {
continue;
}
let b0: u8 = if fold {
h[0].to_ascii_lowercase()
} else {
h[0]
};
let p0: u64 = cur[b0 as u64 as usize] as u64;
idxs[p0 as usize] = i as u32;
cur[b0 as u64 as usize] = cur[b0 as u64 as usize] + 1;
if fold {
let b1: u8 = unfold_byte(b0);
if b1 != b0 {
let p1: u64 = cur[b1 as u64 as usize] as u64;
idxs[p1 as usize] = i as u32;
cur[b1 as u64 as usize] = cur[b1 as u64 as usize] + 1;
}
}
}
// Keep ascending pattern index order inside each first-byte bucket for leftmost-first tie-breaking.
(offs, idxs)
}

pub(crate) fn add_small(vals: &mut [u8; 5], n: &mut u64, v: u8) -> bool {
for k in 0..*n {
if vals[k as usize] == v {
return true;
}
}
if *n >= 5 {
return false;
}
vals[*n as usize] = v;
*n = *n + 1;
true
}

pub(crate) fn small_col_set(needles: &Vec<Vec<u8>>, col: u64, fold: bool) -> Option<[u8; 5]> {
let mut vals: [u8; 5] = [0u8; 5];
let mut n: u64 = 0;
for i in 0..needles.len() as u64 {
let h = &needles[i as usize];
if h.is_empty() {
continue;
}
if col >= h.len() as u64 {
return None;
}
let v1: u8 = if fold {
h[col as usize].to_ascii_lowercase()
} else {
h[col as usize]
};
if !add_small(&mut vals, &mut n, v1) {
return None;
}
if fold {
let v2: u8 = unfold_byte(v1);
if v2 != v1 && !add_small(&mut vals, &mut n, v2) {
return None;
}
}
}
if n == 0 {
return None;
}
for k in n..5 {
vals[k as usize] = vals[0];
}
Some(vals)
}

pub(crate) fn small_set_weight(sa: [u8; 5]) -> u64 {
let mut sw: u64 = 0;
for k in 0u64..5 {
let dup: bool = 'find_10: { for j in 0..k {
if sa[j as usize] == sa[k as usize] {
break 'find_10 true;
}
}
false
 };
if !dup {
sw = sw + heme_regex::BYTE_FREQ[sa[k as usize] as u64 as usize] as u64;
}
}
sw
}

pub(crate) fn best_set_range(needles: &Vec<Vec<u8>>, min_len: u64, fold: bool, skip_sc: Option<u64>) -> Option<SetRange> {
if min_len < 2 {
return None;
}
let cap: u64 = if min_len < 8 {
min_len
} else {
8
};
let mut best: Option<SetRange> = None;
let mut best_score: Option<u64> = None;
let mut col_spans: [Option<AltSpan>; 8] = [None; 8];
for c in 0..cap {
col_spans[c as usize] = alt_span_col(needles, c, fold, 1);
}
for sc in 0..cap {
if let Some(sk) = skip_sc && sc == sk {
continue;
}
let sa: [u8; 5] = match small_col_set(needles, sc, fold) {
Some(v) => v,
None => continue,
};
let sw: u64 = small_set_weight(sa);
for rc in 0..cap {
if rc == sc {
continue;
}
let sp: AltSpan = match col_spans[rc as usize] {
Some(v) => v,
None => continue,
};
let score: u64 = sw * sp.weight;
if sp.fold_mask != 0 || !improves(score, best_score) {
continue;
}
best_score = Some(score);
let mut has2: bool = false;
let mut rc2: u64 = 0;
let mut lo2: u8 = 0;
let mut sp2: u8 = 0;
let mut w2: Option<u64> = None;
for r2 in 0..cap {
if r2 == sc || r2 == rc {
continue;
}
if let Some(s2) = col_spans[r2 as usize] && s2.fold_mask == 0 && improves(s2.weight, w2) {
has2 = true;
rc2 = r2;
lo2 = s2.lo;
sp2 = s2.span;
w2 = Some(s2.weight);
}
}
let mut mx: u64 = if sc > rc {
sc
} else {
rc
};
if has2 && rc2 > mx {
mx = rc2;
}
best = Some(SetRange { set_col: sc, rng_col: rc, has_rng2: has2, rng2_col: rc2, max_col: mx, sa, lo: sp.lo, span: sp.span, lo2, span2: sp2 });
}
}
if let Some(bs) = best_score && bs <= 1_500_000 {
best
} else {
None
}
}

pub(crate) fn alt_span_col(needles: &Vec<Vec<u8>>, col: u64, fold: bool, min_distinct: u64) -> Option<AltSpan> {
let mut all_alpha: bool = fold;
if fold {
for i in 0..needles.len() as u64 {
let h = &needles[i as usize];
if col >= h.len() as u64 || !h[col as usize].is_ascii_alphabetic() {
all_alpha = false;
break;
}
}
}
let fm: u8 = if all_alpha {
32
} else {
0
};
let mut vals: Vec<u8> = Vec::new();
for i in 0..needles.len() as u64 {
let h = &needles[i as usize];
if col >= h.len() as u64 {
return None;
}
let raw: u8 = h[col as usize];
if all_alpha {
push_unique(&mut vals, raw.to_ascii_lowercase());
} else if fold {
let v: u8 = raw.to_ascii_lowercase();
push_unique(&mut vals, v);
push_unique(&mut vals, unfold_byte(v));
} else {
push_unique(&mut vals, raw);
}
}
if (vals.len() as u64) < min_distinct {
return None;
}
let mut lo: u64 = 127;
let mut hi: u64 = 0;
for i in 0..vals.len() as u64 {
let b: u64 = vals[i as usize] as u64;
if b < lo {
lo = b;
}
if b > hi {
hi = b;
}
}
if hi >= 128 || hi - lo > 32 {
return None;
}
let mut extra: u64 = 0;
let mut total: u64 = 0;
for b in lo..hi + 1 {
let f: u64 = if all_alpha {
freq_fold(b as u8)
} else {
heme_regex::BYTE_FREQ[b as usize] as u64
};
total = total + f;
if !in_set(&vals, b as u8) {
extra = extra + f;
}
}
if extra > 2000 {
None
} else {
Some(AltSpan { lo: lo as u8, span: (hi - lo) as u8, fold_mask: fm, weight: total })
}
}

pub(crate) fn col_can_or32(needles: &Vec<Vec<u8>>, col: u64) -> bool {
for i in 0..needles.len() as u64 {
let h = &needles[i as usize];
if h.is_empty() {
continue;
}
if col >= h.len() as u64 || h[col as usize] >= 128 || ((h[col as usize] & 32) == 0 && !h[col as usize].is_ascii_alphabetic()) {
return false;
}
}
true
}

pub(crate) fn collect_pairs(needles: &Vec<Vec<u8>>, c0: u64, c1: u64, fm0: u8, fm1: u8, pa: &mut [u8; 8], pb: &mut [u8; 8], score: &mut u64) -> bool {
let mut n: u64 = 0;
*score = 0;
for i in 0..needles.len() as u64 {
let h = &needles[i as usize];
if h.is_empty() {
continue;
}
let va: u8 = h[c0 as usize] | fm0;
let vb: u8 = h[c1 as usize] | fm1;
let dup: bool = 'find_22: { for k in 0..n {
if pa[k as usize] == va && pb[k as usize] == vb {
break 'find_22 true;
}
}
false
 };
if !dup {
if n >= 8 {
return false;
}
pa[n as usize] = va;
pb[n as usize] = vb;
n = n + 1;
let fa: u64 = if fm0 != 0 {
freq_fold(va)
} else {
heme_regex::BYTE_FREQ[va as u64 as usize] as u64
};
let fb: u64 = if fm1 != 0 {
freq_fold(vb)
} else {
heme_regex::BYTE_FREQ[vb as u64 as usize] as u64
};
*score = *score + fa * fb;
}
}
if n == 0 {
return false;
}
for k in n..8 {
pa[k as usize] = pa[0];
pb[k as usize] = pb[0];
}
true
}

pub(crate) fn best_pair_set(needles: &Vec<Vec<u8>>, min_len: u64, fold: bool) -> Option<PairSet> {
if min_len < 2 {
return None;
}
let cap: u64 = if min_len < 8 {
min_len
} else {
8
};
let mut best: Option<PairSet> = None;
let mut best_score: Option<u64> = None;
if !fold {
let mut col_spans: [Option<AltSpan>; 8] = [None; 8];
for c in 0..cap {
col_spans[c as usize] = alt_span_col(needles, c, false, 1);
}
for sc in 0..cap {
let mut sa: [u8; 8] = [0u8; 8];
let mut ns: u64 = 0;
let mut sw: u64 = 0;
let ok: bool = 'find_27: { for i in 0..needles.len() as u64 {
let h = &needles[i as usize];
if h.is_empty() {
continue;
}
let v: u8 = h[sc as usize];
let dup: bool = 'find_29: { for k in 0..ns {
if sa[k as usize] == v {
break 'find_29 true;
}
}
false
 };
if !dup {
if ns >= 8 {
break 'find_27 false;
}
sa[ns as usize] = v;
ns = ns + 1;
sw = sw + heme_regex::BYTE_FREQ[v as u64 as usize] as u64;
}
}
true
 };
if !ok || ns == 0 {
continue;
}
for k in ns..8 {
sa[k as usize] = sa[0];
}
for rc in 0..cap {
if rc == sc {
continue;
}
let sp: AltSpan = match col_spans[rc as usize] {
Some(v) => v,
None => continue,
};
let score: u64 = sw * sp.weight;
if sp.fold_mask != 0 || !improves(score, best_score) {
continue;
}
let mut pa: [u8; 8] = [0u8; 8];
let mut pb: [u8; 8] = [0u8; 8];
let mut ps_sc: u64 = 0;
let has_pair: bool = collect_pairs(needles, sc, rc, 0, 0, &mut pa, &mut pb, &mut ps_sc);
best_score = Some(score);
best = Some(PairSet { c0: sc, c1: rc, c2: 0, c3: 0, max_col: if sc > rc {
sc
} else {
rc
}, sa, n_set: ns as u8, lo: sp.lo, span: sp.span, has_fast: true, pa, pb, pc: [0u8; 8], pd: [0u8; 8], fm0: 0, fm1: 0, has_pair, has_trip: false });
}
}
if matches!(best, Some(_)) && let Some(bs) = best_score && bs <= 1_800_000 {
return best;
}
}
let mut can_or: [bool; 8] = [false; 8];
if fold {
for c in 0..cap {
can_or[c as usize] = col_can_or32(needles, c);
}
}
best = None;
best_score = None;
for c0 in 0..cap {
let fm0: u8 = if fold {
if can_or[c0 as usize] {
32
} else {
continue;
}
} else {
0
};
for c1 in c0 + 1..cap {
let fm1: u8 = if fold {
if can_or[c1 as usize] {
32
} else {
continue;
}
} else {
0
};
let mut pa: [u8; 8] = [0u8; 8];
let mut pb: [u8; 8] = [0u8; 8];
let mut sc: u64 = 0;
if collect_pairs(needles, c0, c1, fm0, fm1, &mut pa, &mut pb, &mut sc) && improves(sc, best_score) {
best_score = Some(sc);
best = Some(PairSet { c0, c1, c2: 0, c3: 0, max_col: c1, sa: [0u8; 8], n_set: 0, lo: 0, span: 0, has_fast: false, pa, pb, pc: [0u8; 8], pd: [0u8; 8], fm0, fm1, has_pair: true, has_trip: false });
}
}
}
if let Some(ps) = best && cap >= 3 && needles.len() <= 8 {
let mut ex: [u64; 2] = [0u64; 2];
let mut ne: u64 = 0;
for c in 0..cap {
if c != ps.c0 && c != ps.c1 && (!fold || can_or[c as usize]) && ne < 2 {
ex[ne as usize] = c;
ne = ne + 1;
}
}
if ne >= 1 {
let c2: u64 = ex[0];
let c3: u64 = if ne >= 2 {
ex[1]
} else {
c2
};
let fm: u8 = ps.fm0;
let mut n: u64 = 0;
let mut qa: [u8; 8] = [0u8; 8];
let mut qb: [u8; 8] = [0u8; 8];
let mut qc: [u8; 8] = [0u8; 8];
let mut qd: [u8; 8] = [0u8; 8];
for i in 0..needles.len() as u64 {
let h = &needles[i as usize];
if !h.is_empty() {
qa[n as usize] = h[ps.c0 as usize] | fm;
qb[n as usize] = h[ps.c1 as usize] | fm;
qc[n as usize] = h[c2 as usize] | fm;
qd[n as usize] = h[c3 as usize] | fm;
n = n + 1;
}
}
for k in n..8 {
qa[k as usize] = qa[0];
qb[k as usize] = qb[0];
qc[k as usize] = qc[0];
qd[k as usize] = qd[0];
}
let mx: u64 = if c3 > ps.max_col {
c3
} else {
ps.max_col
};
if n > 0 {
return Some(PairSet { c0: ps.c0, c1: ps.c1, c2, c3, max_col: mx, sa: ps.sa, n_set: 0, lo: 0, span: 0, has_fast: false, pa: qa, pb: qb, pc: qc, pd: qd, fm0: fm, fm1: fm, has_pair: true, has_trip: true });
}
}
}
best
}

pub(crate) fn best_small_pair(needles: &Vec<Vec<u8>>, min_len: u64, fold: bool, non_empty: u64, prefer_diff: bool) -> Option<SmallPair> {
if min_len < 2 || non_empty < 2 || non_empty > 3 {
return None;
}
let mut idx: [u64; 3] = [0u64; 3];
let mut k: u64 = 0;
for i in 0..needles.len() as u64 {
if !needles[i as usize].is_empty() && k < 3 {
idx[k as usize] = i;
k = k + 1;
}
}
let two: bool = k == 2;
let h0 = &needles[idx[0] as usize];
let h1 = &needles[idx[1] as usize];
let h2 = if two {
h0
} else {
&needles[idx[2] as usize]
};
let cap: u64 = if min_len < 16 {
min_len
} else {
16
};
let mut best: Option<SmallPair> = None;
let mut best_score: Option<u64> = None;
let mut can_or: [bool; 16] = [false; 16];
if fold {
for c in 0..cap {
can_or[c as usize] = col_can_or32(needles, c);
}
}
for c0 in 0..cap {
let fm0: u8 = if fold {
if can_or[c0 as usize] {
32
} else {
continue;
}
} else {
0
};
for c1 in c0 + 1..cap {
let fm1: u8 = if fold {
if can_or[c1 as usize] {
32
} else {
continue;
}
} else {
0
};
if prefer_diff && h0[c0 as usize] == h1[c0 as usize] && (two || h0[c0 as usize] == h2[c0 as usize]) && h0[c1 as usize] == h1[c1 as usize] && (two || h0[c1 as usize] == h2[c1 as usize]) {
continue;
}
let mut pa: [u8; 8] = [0u8; 8];
let mut pb: [u8; 8] = [0u8; 8];
let mut sc: u64 = 0;
if collect_pairs(needles, c0, c1, fm0, fm1, &mut pa, &mut pb, &mut sc) && improves(sc, best_score) {
best_score = Some(sc);
best = Some(SmallPair { c0, c1, c2: 0, a0: h0[c0 as usize] | fm0, b0: h0[c1 as usize] | fm1, d0: 0, a1: h1[c0 as usize] | fm0, b1: h1[c1 as usize] | fm1, d1: 0, a2: h2[c0 as usize] | fm0, b2: h2[c1 as usize] | fm1, d2: 0, fm0, fm1, two, has_c2: false });
}
}
}
if let Some(sp) = best && cap >= 3 {
let mut best_c2: Option<u64> = None;
let mut best_w2: Option<u64> = None;
for c in 0..cap {
if c == sp.c0 || c == sp.c1 {
continue;
}
if fold && !can_or[c as usize] {
continue;
}
let f0: u64 = if fold {
freq_fold(h0[c as usize])
} else {
heme_regex::BYTE_FREQ[h0[c as usize] as u64 as usize] as u64
};
let f1: u64 = if fold {
freq_fold(h1[c as usize])
} else {
heme_regex::BYTE_FREQ[h1[c as usize] as u64 as usize] as u64
};
let f2: u64 = if two {
0
} else if fold {
freq_fold(h2[c as usize])
} else {
heme_regex::BYTE_FREQ[h2[c as usize] as u64 as usize] as u64
};
let w: u64 = f0 + f1 + f2;
if improves(w, best_w2) {
best_w2 = Some(w);
best_c2 = Some(c);
}
}
if let Some(c2) = best_c2 {
let fm2: u8 = if fold {
32
} else {
0
};
return Some(SmallPair { c0: sp.c0, c1: sp.c1, c2, a0: sp.a0, b0: sp.b0, d0: h0[c2 as usize] | fm2, a1: sp.a1, b1: sp.b1, d1: h1[c2 as usize] | fm2, a2: sp.a2, b2: sp.b2, d2: h2[c2 as usize] | fm2, fm0: sp.fm0, fm1: sp.fm1, two, has_c2: true });
}
}
best
}

/// Computes the sum of `BYTE_FREQ` over the distinct bytes among `(b0, b1, b2, b3)`.
pub(crate) fn quad_col_freq(b0: u8, b1: u8, b2: u8, b3: u8) -> u64 {
let mut s: u64 = heme_regex::BYTE_FREQ[b0 as u64 as usize] as u64;
if b1 != b0 {
s += heme_regex::BYTE_FREQ[b1 as u64 as usize] as u64;
}
if b2 != b0 && b2 != b1 {
s += heme_regex::BYTE_FREQ[b2 as u64 as usize] as u64;
}
if b3 != b0 && b3 != b1 && b3 != b2 {
s += heme_regex::BYTE_FREQ[b3 as u64 as usize] as u64;
}
s
}

/// Builds a 4-branch exact `SmallQuad` choosing the pair `(c0, c1)` with lowest combined frequency
/// product (with `c0` the rarer single column), plus an optional 3rd filter column `c2`.
pub(crate) fn best_small_quad(needles: &Vec<Vec<u8>>, min_len: u64, non_empty: u64) -> Option<SmallQuad> {
if min_len < 2 || non_empty != 4 {
return None;
}
let mut idx: [u64; 4] = [0u64; 4];
let mut k: u64 = 0;
for i in 0u64..needles.len() as u64 {
if !needles[i as usize].is_empty() {
if k >= 4 {
return None;
}
idx[k as usize] = i;
k += 1;
}
}
if k != 4 {
return None;
}
let h0 = &needles[idx[0] as usize];
let h1 = &needles[idx[1] as usize];
let h2 = &needles[idx[2] as usize];
let h3 = &needles[idx[3] as usize];
if (h0.len() as u64) < min_len || (h1.len() as u64) < min_len || (h2.len() as u64) < min_len || (h3.len() as u64) < min_len {
return None;
}
let cap: u64 = if min_len < 16 {
min_len
} else {
16
};
let mut best_c0: u64 = 0;
let mut best_c1: u64 = 1;
let mut best_sc: u64 = u64::MAX;
let mut found: bool = false;
for c0 in 0u64..cap {
let a0: u8 = h0[c0 as usize];
let a1: u8 = h1[c0 as usize];
let a2: u8 = h2[c0 as usize];
let a3: u8 = h3[c0 as usize];
let fa0: u64 = heme_regex::BYTE_FREQ[a0 as u64 as usize] as u64;
let fa1: u64 = heme_regex::BYTE_FREQ[a1 as u64 as usize] as u64;
let fa2: u64 = heme_regex::BYTE_FREQ[a2 as u64 as usize] as u64;
let fa3: u64 = heme_regex::BYTE_FREQ[a3 as u64 as usize] as u64;
for c1 in c0 + 1..cap {
let b0: u8 = h0[c1 as usize];
let b1: u8 = h1[c1 as usize];
let b2: u8 = h2[c1 as usize];
let b3: u8 = h3[c1 as usize];
let mut sc: u64 = fa0 * heme_regex::BYTE_FREQ[b0 as u64 as usize] as u64;
if a1 != a0 || b1 != b0 {
sc += fa1 * heme_regex::BYTE_FREQ[b1 as u64 as usize] as u64;
}
if (a2 != a0 || b2 != b0) && (a2 != a1 || b2 != b1) {
sc += fa2 * heme_regex::BYTE_FREQ[b2 as u64 as usize] as u64;
}
if (a3 != a0 || b3 != b0) && (a3 != a1 || b3 != b1) && (a3 != a2 || b3 != b2) {
sc += fa3 * heme_regex::BYTE_FREQ[b3 as u64 as usize] as u64;
}
if !found || sc < best_sc {
found = true;
best_sc = sc;
best_c0 = c0;
best_c1 = c1;
}
}
}
if !found {
return None;
}
let w0: u64 = quad_col_freq(h0[best_c0 as usize], h1[best_c0 as usize], h2[best_c0 as usize], h3[best_c0 as usize]);
let w1: u64 = quad_col_freq(h0[best_c1 as usize], h1[best_c1 as usize], h2[best_c1 as usize], h3[best_c1 as usize]);
let (fc0, fc1, fw0) = if w1 < w0 {
(best_c1, best_c0, w1)
} else {
(best_c0, best_c1, w0)
};
let rare_c0: bool = fw0 <= 128;
let mut has_c2: bool = false;
let mut fc2: u64 = 0;
let mut best_w2: u64 = u64::MAX;
if cap >= 3 {
for c in 0u64..cap {
if c == fc0 || c == fc1 {
continue;
}
let wc: u64 = quad_col_freq(h0[c as usize], h1[c as usize], h2[c as usize], h3[c as usize]);
if !has_c2 || wc < best_w2 {
has_c2 = true;
fc2 = c;
best_w2 = wc;
}
}
}
Some(SmallQuad { c0: fc0, c1: fc1, c2: fc2, a0: h0[fc0 as usize], b0: h0[fc1 as usize], d0: if has_c2 {
h0[fc2 as usize]
} else {
0
}, a1: h1[fc0 as usize], b1: h1[fc1 as usize], d1: if has_c2 {
h1[fc2 as usize]
} else {
0
}, a2: h2[fc0 as usize], b2: h2[fc1 as usize], d2: if has_c2 {
h2[fc2 as usize]
} else {
0
}, a3: h3[fc0 as usize], b3: h3[fc1 as usize], d3: if has_c2 {
h3[fc2 as usize]
} else {
0
}, has_c2, rare_c0 })
}

#[inline]
pub(crate) fn trigram_freq(h: &[u8], c: u64) -> u64 {
heme_regex::BYTE_FREQ[h[c as usize] as u64 as usize] as u64 * heme_regex::BYTE_FREQ[h[(c + 1) as usize] as u64 as usize] as u64 * heme_regex::BYTE_FREQ[h[(c + 2) as usize] as u64 as usize] as u64
}

/// Picks the contiguous 3-byte window `col..col + 3` (within the first 16 bytes) minimizing the
/// sum of per-needle `BYTE_FREQ` trigram products across four exact needles (`min_len >= 3`).
pub(crate) fn best_quad_trigram_col(h0: &[u8], h1: &[u8], h2: &[u8], h3: &[u8], min_len: u64) -> u64 {
if min_len <= 3 {
return 0;
}
let max_c: u64 = (if min_len > 16 {
16
} else {
min_len
}) - 3;
let mut best_c: u64 = 0;
let mut best_sc: u64 = u64::MAX;
for c in 0u64..=max_c {
let sc: u64 = trigram_freq(h0, c) + trigram_freq(h1, c) + trigram_freq(h2, c) + trigram_freq(h3, c);
if sc < best_sc {
best_sc = sc;
best_c = c;
}
}
best_c
}
