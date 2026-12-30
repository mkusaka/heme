//! `pkg/regex/find/exact.blood`.
use crate::*;

/// Fast exact equality of `d[cand..cand + lit.len]` against `lit` using overlapping `u64`/`u32`
/// loads for `lit.len <= 16` (avoiding a `memcmp` call on every candidate match).
#[inline(always)]
pub(crate) fn lead_exact_eq(d: &[u8], cand: u64, lit: &[u8]) -> bool {
assert!(cand <= d.len() as u64 && (d.len() as u64).wrapping_sub(cand) >= lit.len() as u64);
let n: u64 = lit.len() as u64;
if n >= 8 {
if load_u64_le(d, cand) != load_u64_le(lit, 0) {
return false;
}
if n <= 16 {
return load_u64_le(d, cand.wrapping_add(n).wrapping_sub(8)) == load_u64_le(lit, n.wrapping_sub(8));
}
return rt::bytes::eq(&d[cand.wrapping_add(8) as usize..cand.wrapping_add(n) as usize], &lit[8..n as usize]);
}
if n >= 4 {
return load_u32_le(d, cand) == load_u32_le(lit, 0) && load_u32_le(d, cand.wrapping_add(n).wrapping_sub(4)) == load_u32_le(lit, n.wrapping_sub(4));
}
let mut k: u64 = 0;
while k < n {
if d[cand.wrapping_add(k) as usize] != lit[k as usize] {
return false;
}
k = k.wrapping_add(1);
}
true
}

/// Earliest occurrence of `lit` (`lit.len >= 2`) at or after `from` in `d`, probing the rarest byte
/// `b1 = lit[o1]` via `std.bytes.find_byte` and verifying `b2 = lit[o2]` before `lead_exact_eq`.
/// Falls back to `std.bytes.find` once `false_hits` reaches 32 so adversarial haystacks dense in
/// `b1` never degenerate.
#[inline]
pub(crate) fn lead_exact_find_rare(d: &[u8], from: u64, lit: &[u8], o1: u64, b1: u8, o2: u64, b2: u8, false_hits: &mut u64) -> u64 {
assert!(from <= d.len() as u64 && lit.len() >= 2 && o1 < lit.len() as u64 && o2 < lit.len() as u64);
let n: u64 = lit.len() as u64;
if (d.len() as u64).wrapping_sub(from) < n {
return d.len() as u64;
}
if *false_hits >= 32 {
let hit: u64 = rt::bytes::find(d, from, d.len() as u64, lit);
if hit < d.len() as u64 {
*false_hits = *false_hits >> 1u64;
}
return hit;
}
let lim: u64 = (d.len() as u64).wrapping_sub(n.wrapping_sub(o1)).wrapping_add(1);
let mut at: u64 = from;
while at.wrapping_add(o1) < lim {
let hit: u64 = rt::bytes::find_byte(d, at.wrapping_add(o1), lim, b1);
if hit >= lim {
return d.len() as u64;
}
let cand: u64 = hit.wrapping_sub(o1);
if d[cand.wrapping_add(o2) as usize] == b2 && lead_exact_eq(d, cand, lit) {
if *false_hits > 0 {
*false_hits = *false_hits >> 1u64;
}
return cand;
}
*false_hits = (*false_hits).wrapping_add(1);
at = cand.wrapping_add(1);
if *false_hits >= 32 {
let fb: u64 = rt::bytes::find(d, at, d.len() as u64, lit);
if fb < d.len() as u64 {
*false_hits = *false_hits >> 1u64;
}
return fb;
}
}
d.len() as u64
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LeadPrestep {
pub(crate) st: u32,
pub(crate) e: u32,
pub(crate) bail: bool,
}

pub(crate) fn lead_prestep_state(m: &Matcher, trans: &[u32], tmask: u64, shift: u32, lit: &[u8], init_st: u32) -> LeadPrestep {
let mut st: u32 = init_st.wrapping_shl(shift) & STATE_MASK;
let mut last_e: u32 = 0;
let mut k: u64 = 0;
while k < lit.len() as u64 {
let lb: u8 = lit[k as usize];
if lb >= 128 {
return LeadPrestep { st: 0, e: 0, bail: true };
}
let e: u32 = trans[((st as u64).wrapping_add(m.alphabet.ascii[lb as u64 as usize] as u64) & tmask) as usize];
if e == 0 {
return LeadPrestep { st: 0, e: 0, bail: false };
}
if k.wrapping_add(1) < lit.len() as u64 && e >= PURE_MATCH_BIT {
return LeadPrestep { st: 0, e: 0, bail: true };
}
last_e = e;
st = e & STATE_MASK;
k = k.wrapping_add(1);
}
LeadPrestep { st, e: last_e, bail: false }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LeadExactStep {
pub(crate) status: u8,
pub(crate) next: u64,
}

/// Verify one exact-lead candidate with the pre-stepped post-prefix DFA state and either emit its
/// leftmost-longest span (`status = 1`), report no match and advance by one byte (`status = 0`,
/// `next = cand + 1`), or bail out to resume at the candidate (`status = 2`, `next = cand`) when
/// speculative scanning exceeds the 256-byte budget. The flat DFA is leftmost-longest regardless
/// of alternative order; ordered leftmost-first lives in Pike.
#[inline(always)]
pub(crate) fn lead_exact_step(m: &Matcher, d: &[u8], cand: u64, lit_len: u64, has_w: bool, ps1: LeadPrestep, ps2: LeadPrestep, shift: u32, trans: &[u32], accepts: &[u64], tmask: u64, amask: u64, out: &mut Vec<Span>) -> LeadExactStep {
let use_w: bool = has_w && cand > 0 && match_prev_word_bytes(m, d, cand);
let mut st: u32 = if use_w {
ps2.st
} else {
ps1.st
};
if st == 0 {
return LeadExactStep { status: 0, next: cand.wrapping_add(1) };
}
let le: u32 = if use_w {
ps2.e
} else {
ps1.e
};
let mut p: u64 = cand.wrapping_add(lit_len);
let mut best: Option<u64> = if (le & PURE_MATCH_BIT) != 0 {
Some(p)
} else if le >= PURE_MATCH_BIT {
let lidx: u64 = st.wrapping_shr(shift) as u64 & amask;
if match_accept(m, accepts[lidx as usize], lidx, false, d, p) {
Some(p)
} else {
None
}
} else {
None
};
let mut spec_base: u64 = p;
while p < d.len() as u64 {
let b: u8 = d[p as usize];
if b < 128 {
let e: u32 = trans[((st as u64).wrapping_add(m.alphabet.ascii[b as u64 as usize] as u64) & tmask) as usize];
if e == 0 {
break;
}
p = p.wrapping_add(1);
if e < PURE_MATCH_BIT {
st = e;
if p.wrapping_sub(spec_base) >= 256 {
return LeadExactStep { status: 2, next: cand };
}
continue;
}
st = e & STATE_MASK;
if (e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(st.wrapping_shr(shift) as u64 & amask) as usize], st.wrapping_shr(shift) as u64, false, d, p) {
best = Some(p);
spec_base = p;
} else if p.wrapping_sub(spec_base) >= 256 {
return LeadExactStep { status: 2, next: cand };
}
} else {
let ws: WideStep = match_wide_step(m, d, p);
if ws.width == 0 {
break;
}
let e: u32 = trans[((st as u64).wrapping_add(ws.cls) & tmask) as usize];
if e == 0 {
break;
}
st = e & STATE_MASK;
p = p.wrapping_add(ws.width);
if e >= PURE_MATCH_BIT && ((e & PURE_MATCH_BIT) != 0 || match_accept(m, accepts[(st.wrapping_shr(shift) as u64 & amask) as usize], st.wrapping_shr(shift) as u64, false, d, p)) {
best = Some(p);
spec_base = p;
} else if p.wrapping_sub(spec_base) >= 256 {
return LeadExactStep { status: 2, next: cand };
}
}
}
if let Some(hi) = best {
out.push(Span { lo: cand, hi });
return LeadExactStep { status: 1, next: hi };
}
LeadExactStep { status: 0, next: cand.wrapping_add(1) }
}

#[inline(always)]
pub(crate) fn lead_exact_drain_hits(m: &Matcher, d: &[u8], lit: &[u8], lit_len: u64, has_w: bool, o2: u64, b2: u8, ps1: LeadPrestep, ps2: LeadPrestep, shift: u32, trans: &[u32], accepts: &[u64], tmask: u64, amask: u64, base: u64, hits_in: u64, min_start: &mut u64, out: &mut Vec<Span>) -> Option<u64> {
let mut hits: u64 = hits_in;
while hits != 0 {
let cand: u64 = base.wrapping_add(hits.trailing_zeros() as u64);
hits = rt::u64_::clear_lowest(hits);
if cand < *min_start {
continue;
}
if d[cand.wrapping_add(o2) as usize] == b2 && lead_exact_eq(d, cand, lit) {
let stp: LeadExactStep = lead_exact_step(m, d, cand, lit_len, has_w, ps1, ps2, shift, trans, accepts, tmask, amask, out);
if stp.status == 2 {
return Some(cand);
}
*min_start = stp.next;
}
}
None
}

/// Fused `find_all` for an unanchored flat-DFA `Matcher` with a mandatory exact ASCII prefix
/// `m.prog.lead_lit` (`len >= 2`), including word-boundary patterns (`word_start == 2`, keeping
/// separate pre-stepped post-prefix states for non-word- and word-preceded positions).
/// Hoists the rarest-byte SIMD slices and `u8x32` splats once across the whole haystack and
/// verifies each exact-lead hit inline.
/// Returns `d.len + 1` when complete, or a candidate offset to resume in `search_at` whenever
/// speculative scanning advances 256 bytes past the most recent accepting endpoint (or
/// post-prefix start) without committing a new acceptance.
pub(crate) fn find_all_lead_exact_into(m: &Matcher, d: &[u8], o1: u64, b1: u8, o2: u64, b2: u8, out: &mut Vec<Span>) -> u64 {
let lit = m.prog.lead_lit.as_bytes();
let lit_len: u64 = lit.len() as u64;
let need: u64 = if m.prog.min_bytes > lit_len {
m.prog.min_bytes
} else {
lit_len
};
if lit_len < 2 || (d.len() as u64) < need {
return (d.len() as u64).wrapping_add(1);
}
if o1 >= lit_len || o2 >= lit_len {
return 0;
}
let trans = &m.fwd.trans[..m.fwd.trans.len()];
let accepts = &m.fwd.accepts[..m.fwd.accepts.len()];
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
let amask: u64 = (accepts.len() as u64).wrapping_sub(1);
if trans.is_empty() || accepts.len() < 2 || (trans.len() as u64 & tmask) != 0 || (accepts.len() as u64 & amask) != 0 {
return 0;
}
let has_w: bool = m.word_start != 1;
if has_w && (m.word_start != 2 || accepts.len() < 3) {
return 0;
}
if accepts[(1 & amask) as usize] != 0 || (has_w && accepts[(2 & amask) as usize] != 0) {
return 0;
}
let shift: u32 = m.fwd.shift as u32 & 31;
let ps1: LeadPrestep = lead_prestep_state(m, trans, tmask, shift, lit, 1);
if ps1.bail {
return 0;
}
let ps2: LeadPrestep = if has_w {
lead_prestep_state(m, trans, tmask, shift, lit, 2)
} else {
ps1
};
if ps2.bail {
return 0;
}
if ps1.st == 0 && (!has_w || ps2.st == 0) {
return 0;
}
let mut at: u64 = 0;
let mut min_start: u64 = 0;
let stop: u64 = (d.len() as u64).wrapping_sub(need);
let starts: u64 = stop.wrapping_add(1);
let mut false_hits: u64 = 0;
if starts >= 64 {
let s1 = &d[o1 as usize..o1.wrapping_add(starts) as usize];
let s2 = &d[o2 as usize..o2.wrapping_add(starts) as usize];
if s1.len() as u64 == starts && s2.len() as u64 == starts {
let vb1: U8x32 = U8x32::splat(b1);
let vb2: U8x32 = U8x32::splat(b2);
if starts >= 128 {
let lim128: u64 = starts.wrapping_sub(128);
while at <= lim128 {
let w0_: &[_; 128] = rt::window(s1, at);
let c0 = U8x32::load(w0_, 0).eq(vb1);
let c1 = U8x32::load(w0_, 32).eq(vb1);
let c2 = U8x32::load(w0_, 64).eq(vb1);
let c3 = U8x32::load(w0_, 96).eq(vb1);
if ((c0 | c1) | (c2 | c3)).any() {
let w1_: &[_; 64] = rt::window(s2, at);
let ha: u64 = (c0 & U8x32::load(w1_, 0).eq(vb2)).bitmask() as u64 | (((c1 & U8x32::load(w1_, 32).eq(vb2)).bitmask() as u64) << 32u64);
if ha != 0 {
if let Some(bail) = lead_exact_drain_hits(m, d, lit, lit_len, has_w, o2, b2, ps1, ps2, shift, trans, accepts, tmask, amask, at, ha, &mut min_start, out) {
return bail;
}
}
if min_start < at.wrapping_add(128) {
let w2_: &[_; 64] = rt::window(s2, at.wrapping_add(64));
let hb: u64 = (c2 & U8x32::load(w2_, 0).eq(vb2)).bitmask() as u64 | (((c3 & U8x32::load(w2_, 32).eq(vb2)).bitmask() as u64) << 32u64);
if hb != 0 {
if let Some(bail) = lead_exact_drain_hits(m, d, lit, lit_len, has_w, o2, b2, ps1, ps2, shift, trans, accepts, tmask, amask, at.wrapping_add(64), hb, &mut min_start, out) {
return bail;
}
}
}
if min_start > at.wrapping_add(128) {
at = min_start.wrapping_sub(128);
}
}
at = at.wrapping_add(128);
}
}
if at.wrapping_add(64) <= starts {
let w3_: &[_; 64] = rt::window(s1, at);
let c0 = U8x32::load(w3_, 0).eq(vb1);
let c1 = U8x32::load(w3_, 32).eq(vb1);
if (c0 | c1).any() {
let h0: u64 = if c0.any() {
(c0 & U8x32::load(s2, at as usize).eq(vb2)).bitmask() as u64
} else {
0
};
let h1: u64 = if c1.any() {
(c1 & U8x32::load(s2, at.wrapping_add(32) as usize).eq(vb2)).bitmask() as u64
} else {
0
};
let h: u64 = h0 | (h1 << 32u64);
if h != 0 {
if let Some(bail) = lead_exact_drain_hits(m, d, lit, lit_len, has_w, o2, b2, ps1, ps2, shift, trans, accepts, tmask, amask, at, h, &mut min_start, out) {
return bail;
}
}
}
at = if min_start > at.wrapping_add(64) {
min_start
} else {
at.wrapping_add(64)
};
}
}
}
let mut tail: u64 = if min_start > at {
min_start
} else {
at
};
while tail <= stop {
let cand: u64 = lead_exact_find_rare(d, tail, lit, o1, b1, o2, b2, &mut false_hits);
if cand > stop {
return (d.len() as u64).wrapping_add(1);
}
let stp: LeadExactStep = lead_exact_step(m, d, cand, lit_len, has_w, ps1, ps2, shift, trans, accepts, tmask, amask, out);
if stp.status == 2 {
return cand;
}
tail = stp.next;
}
(d.len() as u64).wrapping_add(1)
}

#[cold]
pub(crate) fn exact_first_in_mask(d: &[u8], lit: &[u8], base: u64, hits_in: u64) -> u64 {
assert!(base <= d.len() as u64 && lit.len() >= 2);
let n: u64 = lit.len() as u64;
let mut h: u64 = hits_in;
while h != 0 {
let cand: u64 = base.wrapping_add(h.trailing_zeros() as u64);
if cand <= (d.len() as u64).wrapping_sub(n) && lead_exact_eq(d, cand, lit) {
return cand;
}
h = rt::u64_::clear_lowest(h);
}
d.len() as u64
}

#[inline(always)]
pub(crate) fn exact_drain_hits(d: &[u8], lit: &[u8], base: u64, hits_in: u64, min_start: &mut u64, out: &mut Vec<Span>) {
assert!(base <= d.len() as u64 && lit.len() >= 2);
let n: u64 = lit.len() as u64;
let mut hits: u64 = hits_in;
while hits != 0 {
let cand: u64 = base.wrapping_add(hits.trailing_zeros() as u64);
if cand >= *min_start && cand <= (d.len() as u64).wrapping_sub(n) && lead_exact_eq(d, cand, lit) {
out.push(Span { lo: cand, hi: cand.wrapping_add(n) });
*min_start = cand.wrapping_add(n);
}
hits = rt::u64_::clear_lowest(hits);
}
}

/// Earliest occurrence of exact literal `lit` (`lit.len >= 2`) at or after `from`, scanning the
/// rarest byte `b1` at 128 B/iter with hoisted `u8x32` vectors and ANDing with `b2` only on
/// non-zero chunks (eliminating per-hit `find_byte` calls and dense-`b1` false-positive stalls).
pub(crate) fn find_exact_rare_simd(d: &[u8], from: u64, lit: &[u8], o1: u64, b1: u8, o2: u64, b2: u8) -> u64 {
assert!(from <= d.len() as u64 && lit.len() >= 2 && o1 < lit.len() as u64 && o2 < lit.len() as u64);
let n: u64 = lit.len() as u64;
if (d.len() as u64).wrapping_sub(from) < n {
return d.len() as u64;
}
let starts: u64 = (d.len() as u64).wrapping_sub(from).wrapping_sub(n).wrapping_add(1);
let mut at: u64 = 0;
if starts >= 64 {
let s1 = &d[from.wrapping_add(o1) as usize..from.wrapping_add(o1).wrapping_add(starts) as usize];
let s2 = &d[from.wrapping_add(o2) as usize..from.wrapping_add(o2).wrapping_add(starts) as usize];
if s1.len() as u64 == starts && s2.len() as u64 == starts {
let vb1: U8x32 = U8x32::splat(b1);
let vb2: U8x32 = U8x32::splat(b2);
if starts >= 128 {
let lim128: u64 = starts.wrapping_sub(128);
while at <= lim128 {
let w4_: &[_; 128] = rt::window(s1, at);
let c0 = U8x32::load(w4_, 0).eq(vb1);
let c1 = U8x32::load(w4_, 32).eq(vb1);
let c2 = U8x32::load(w4_, 64).eq(vb1);
let c3 = U8x32::load(w4_, 96).eq(vb1);
if ((c0 | c1) | (c2 | c3)).any() {
let w5_: &[_; 64] = rt::window(s2, at);
let ha: u64 = (c0 & U8x32::load(w5_, 0).eq(vb2)).bitmask() as u64 | (((c1 & U8x32::load(w5_, 32).eq(vb2)).bitmask() as u64) << 32u64);
if ha != 0 {
let hit: u64 = exact_first_in_mask(d, lit, from.wrapping_add(at), ha);
if hit < d.len() as u64 {
return hit;
}
}
let w6_: &[_; 64] = rt::window(s2, at.wrapping_add(64));
let hb: u64 = (c2 & U8x32::load(w6_, 0).eq(vb2)).bitmask() as u64 | (((c3 & U8x32::load(w6_, 32).eq(vb2)).bitmask() as u64) << 32u64);
if hb != 0 {
let hit: u64 = exact_first_in_mask(d, lit, from.wrapping_add(at).wrapping_add(64), hb);
if hit < d.len() as u64 {
return hit;
}
}
}
at = at.wrapping_add(128);
}
}
if at >= starts {
return d.len() as u64;
}
if starts.wrapping_sub(at) >= 64 {
let w7_: &[_; 64] = rt::window(s1, at);
let c0 = U8x32::load(w7_, 0).eq(vb1);
let c1 = U8x32::load(w7_, 32).eq(vb1);
if (c0 | c1).any() {
let w8_: &[_; 64] = rt::window(s2, at);
let h: u64 = (c0 & U8x32::load(w8_, 0).eq(vb2)).bitmask() as u64 | (((c1 & U8x32::load(w8_, 32).eq(vb2)).bitmask() as u64) << 32u64);
if h != 0 {
let hit: u64 = exact_first_in_mask(d, lit, from.wrapping_add(at), h);
if hit < d.len() as u64 {
return hit;
}
}
}
at = at.wrapping_add(64);
if at >= starts {
return d.len() as u64;
}
}
if starts.wrapping_sub(at) > 0 {
let base32: u64 = starts.wrapping_sub(32);
if starts.wrapping_sub(at) > 32 {
let c0 = U8x32::load(s1, at as usize).eq(vb1);
if c0.any() {
let h: u64 = (c0 & U8x32::load(s2, at as usize).eq(vb2)).bitmask() as u64;
if h != 0 {
let hit: u64 = exact_first_in_mask(d, lit, from.wrapping_add(at), h);
if hit < d.len() as u64 {
return hit;
}
}
}
}
let ct = U8x32::load(s1, base32 as usize).eq(vb1);
if ct.any() {
let h: u64 = (ct & U8x32::load(s2, base32 as usize).eq(vb2)).bitmask() as u64;
if h != 0 {
let hit: u64 = exact_first_in_mask(d, lit, from.wrapping_add(base32), h);
if hit < d.len() as u64 {
return hit;
}
}
}
return d.len() as u64;
}
}
}
let mut fh: u64 = 0;
lead_exact_find_rare(d, from.wrapping_add(at), lit, o1, b1, o2, b2, &mut fh)
}

/// Fused 128 B/iter SIMD `find_all` for an exact literal `lit` (`lit.len >= 2`): scans the rarest
/// byte `b1` with hoisted `u8x32` vectors and ANDs with `b2` only on non-zero chunks.
pub(crate) fn find_all_exact_rare_into(d: &[u8], lit: &[u8], o1: u64, b1: u8, o2: u64, b2: u8, out: &mut Vec<Span>) {
assert!(lit.len() >= 2 && lit.len() <= d.len() && o1 < lit.len() as u64 && o2 < lit.len() as u64);
let n: u64 = lit.len() as u64;
let starts: u64 = (d.len() as u64).wrapping_sub(n).wrapping_add(1);
let stop: u64 = (d.len() as u64).wrapping_sub(n);
let mut at: u64 = 0;
let mut min_start: u64 = 0;
if starts >= 64 {
let s1 = &d[o1 as usize..o1.wrapping_add(starts) as usize];
let s2 = &d[o2 as usize..o2.wrapping_add(starts) as usize];
if s1.len() as u64 == starts && s2.len() as u64 == starts {
let vb1: U8x32 = U8x32::splat(b1);
let vb2: U8x32 = U8x32::splat(b2);
if starts >= 128 {
let lim128: u64 = starts.wrapping_sub(128);
while at <= lim128 {
let w9_: &[_; 128] = rt::window(s1, at);
let c0 = U8x32::load(w9_, 0).eq(vb1);
let c1 = U8x32::load(w9_, 32).eq(vb1);
let c2 = U8x32::load(w9_, 64).eq(vb1);
let c3 = U8x32::load(w9_, 96).eq(vb1);
if ((c0 | c1) | (c2 | c3)).any() {
let w10_: &[_; 64] = rt::window(s2, at);
let ha: u64 = (c0 & U8x32::load(w10_, 0).eq(vb2)).bitmask() as u64 | (((c1 & U8x32::load(w10_, 32).eq(vb2)).bitmask() as u64) << 32u64);
if ha != 0 {
exact_drain_hits(d, lit, at, ha, &mut min_start, out);
}
if min_start < at.wrapping_add(128) {
let w11_: &[_; 64] = rt::window(s2, at.wrapping_add(64));
let hb: u64 = (c2 & U8x32::load(w11_, 0).eq(vb2)).bitmask() as u64 | (((c3 & U8x32::load(w11_, 32).eq(vb2)).bitmask() as u64) << 32u64);
if hb != 0 {
exact_drain_hits(d, lit, at.wrapping_add(64), hb, &mut min_start, out);
}
}
if min_start > at.wrapping_add(128) {
at = min_start.wrapping_sub(128);
}
}
at = at.wrapping_add(128);
}
}
if at >= starts {
return;
}
if starts.wrapping_sub(at) >= 64 {
let w12_: &[_; 64] = rt::window(s1, at);
let c0 = U8x32::load(w12_, 0).eq(vb1);
let c1 = U8x32::load(w12_, 32).eq(vb1);
if (c0 | c1).any() {
let w13_: &[_; 64] = rt::window(s2, at);
let h: u64 = (c0 & U8x32::load(w13_, 0).eq(vb2)).bitmask() as u64 | (((c1 & U8x32::load(w13_, 32).eq(vb2)).bitmask() as u64) << 32u64);
if h != 0 {
exact_drain_hits(d, lit, at, h, &mut min_start, out);
}
}
at = at.wrapping_add(64);
if at >= starts {
return;
}
}
}
}
let mut tail: u64 = if min_start > at {
min_start
} else {
at
};
let mut false_hits: u64 = 0;
while tail <= stop {
let hit: u64 = lead_exact_find_rare(d, tail, lit, o1, b1, o2, b2, &mut false_hits);
if hit > stop {
break;
}
out.push(Span { lo: hit, hi: hit.wrapping_add(n) });
tail = hit.wrapping_add(n);
}
}

pub(crate) const ASCII_NIB_HI: [u8; 32] = [1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 4, 8, 16, 32, 64, 128, 0, 0, 0, 0, 0, 0, 0, 0];

#[inline]
pub(crate) fn ascii_nib_add(lo: &mut [u8; 32], b: u8) {
if b >= 128 {
return;
}
let idx: u64 = (b & 15) as u64;
let bit: u8 = 1u8.wrapping_shl((b >> 4u8) as u32);
lo[idx as usize] = lo[idx as usize] | bit;
lo[idx.wrapping_add(16) as usize] = lo[idx.wrapping_add(16) as usize] | bit;
}

#[inline]
pub(crate) fn ascii_nib_hit(lo: [u8; 32], b: u8) -> bool {
b < 128 && (lo[(b & 15) as u64 as usize] & 1u8.wrapping_shl((b >> 4u8) as u32)) != 0
}

/// First offset `>= from` matching exact ASCII nibble set `lo` or `>= 128`, or `d.len`.
pub(crate) fn skip_idle_nib_wide(d: &[u8], from: u64, lo: [u8; 32]) -> u64 {
assert!(from <= d.len() as u64);
let mut p: u64 = from;
if (d.len() as u64).wrapping_sub(p) >= 32 {
let lv: U8x32 = U8x32::from_array(lo);
let hv: U8x32 = U8x32::from_array(ASCII_NIB_HI);
let m0f: U8x32 = U8x32::splat(15);
let sh4: U8x32 = U8x32::splat(4);
let z: U8x32 = U8x32::splat(0);
let wb: U8x32 = U8x32::splat(128);
while (d.len() as u64).wrapping_sub(p) >= 32 {
let v: U8x32 = U8x32::load(d, p as usize);
let pm: u32 = (!((lv.swizzle(v & m0f) & hv.swizzle(v >> sh4)) | (v & wb)).eq(z)).bitmask();
if pm != 0 {
return p.wrapping_add((pm as u64).trailing_zeros() as u64);
}
p = p.wrapping_add(32);
}
}
while p < d.len() as u64 && d[p as usize] < 128 && !ascii_nib_hit(lo, d[p as usize]) {
p = p.wrapping_add(1);
}
p
}

/// Exact SIMD 32-byte bitmask scanner for unanchored ASCII `[A][B]*` runs of length in `min_run..=max_run`.
/// Returns `d.len + 1` on completion, or the open start (or offset) on a byte `>= 128` when `hi_bail`.
/// Inlined so pure-ASCII callers constant-fold `from == 0`, `max_run == MAX`, and `hi_bail == false`.
#[inline(always)]
pub(crate) fn find_all_ascii_run_range_into(d: &[u8], from: u64, lo_a: [u8; 32], lo_b: [u8; 32], same_ab: bool, min_run: u64, max_run: u64, hi_bail: bool, out: &mut Vec<Span>) -> u64 {
assert!(from <= d.len() as u64 && min_run >= 1);
let mut open: u64 = u64::MAX;
let mut at: u64 = from;
if (d.len() as u64).wrapping_sub(at) >= 32 {
let la: U8x32 = U8x32::from_array(lo_a);
let lb: U8x32 = U8x32::from_array(lo_b);
let hv: U8x32 = U8x32::from_array(ASCII_NIB_HI);
let wb: U8x32 = U8x32::splat(128);
let m0f: U8x32 = U8x32::splat(15);
let sh4: U8x32 = U8x32::splat(4);
let z: U8x32 = U8x32::splat(0);
let lim32: u64 = (d.len() as u64).wrapping_sub(32);
while at <= lim32 {
let v: U8x32 = U8x32::load(d, at as usize);
if hi_bail && (!(v & wb).eq(z)).any() {
return if open != u64::MAX {
open
} else {
at
};
}
let ln: U8x32 = v & m0f;
let hb: U8x32 = hv.swizzle(v >> sh4);
let mut ma: u64 = (!(la.swizzle(ln) & hb).eq(z)).bitmask() as u64;
let mb: u64 = if same_ab {
ma
} else {
(!(lb.swizzle(ln) & hb).eq(z)).bitmask() as u64
};
let not_b: u64 = (!mb) & 0xffff_ffff;
if open != u64::MAX {
if not_b == 0 {
at = at.wrapping_add(32);
continue;
}
let end: u64 = not_b.trailing_zeros() as u64;
let rlen: u64 = at.wrapping_add(end).wrapping_sub(open);
if rlen >= min_run && rlen <= max_run {
out.push(Span { lo: open, hi: at.wrapping_add(end) });
}
open = u64::MAX;
ma = ma & 0xffff_ffffu64.wrapping_shl(end as u32);
}
while ma != 0 {
let tz: u64 = ma.trailing_zeros() as u64;
let tail_nb: u64 = not_b & 0xffff_ffffu64.wrapping_shl(tz.wrapping_add(1) as u32);
if tail_nb == 0 {
open = at.wrapping_add(tz);
break;
}
let end: u64 = tail_nb.trailing_zeros() as u64;
let rlen: u64 = end.wrapping_sub(tz);
if rlen >= min_run && rlen <= max_run {
out.push(Span { lo: at.wrapping_add(tz), hi: at.wrapping_add(end) });
}
ma = ma & 0xffff_ffffu64.wrapping_shl(end as u32);
}
at = at.wrapping_add(32);
}
}
while at < d.len() as u64 {
let b: u8 = d[at as usize];
if hi_bail && b >= 128 {
return if open != u64::MAX {
open
} else {
at
};
}
let in_a: bool = ascii_nib_hit(lo_a, b);
let in_b: bool = if same_ab {
in_a
} else {
ascii_nib_hit(lo_b, b)
};
if open != u64::MAX {
if !in_b {
let rlen: u64 = at.wrapping_sub(open);
if rlen >= min_run && rlen <= max_run {
out.push(Span { lo: open, hi: at });
}
open = if in_a {
at
} else {
u64::MAX
};
}
} else if in_a {
open = at;
}
at = at.wrapping_add(1);
}
if open != u64::MAX && (d.len() as u64).wrapping_sub(open) >= min_run && (d.len() as u64).wrapping_sub(open) <= max_run {
out.push(Span { lo: open, hi: d.len() as u64 });
}
(d.len() as u64).wrapping_add(1)
}

/// Exact SIMD 32-byte bitmask scanner for unanchored pure-ASCII `[A][B]*` runs of length `>= min_run`.
pub(crate) fn find_all_ascii_run_masks_into(d: &[u8], lo_a: [u8; 32], lo_b: [u8; 32], same_ab: bool, min_run: u64, out: &mut Vec<Span>) {
assert!(d.len() >= 32 && min_run >= 1);
let _ = find_all_ascii_run_range_into(d, 0, lo_a, lo_b, same_ab, min_run, u64::MAX, false, out);
}

/// Drive `find_all_ascii_run_range_into` across ASCII chunks, using `search_at` across UTF-8; returns
/// `d.len + 1` or a resume offset after repeated short bails when `can_direct` (so direct DFA finishes).
pub(crate) fn run_ascii_simd_into(m: &Matcher, d: &[u8], lo_a: [u8; 32], lo_b: [u8; 32], same_ab: bool, min_run: u64, max_run: u64, hi_bail: bool, can_direct: bool, byte_step: bool, out: &mut Vec<Span>) -> u64 {
assert!(d.len() >= 32 && min_run >= 1);
if !hi_bail && max_run == u64::MAX {
find_all_ascii_run_masks_into(d, lo_a, lo_b, same_ab, min_run, out);
return (d.len() as u64).wrapping_add(1);
}
let mut at: u64 = 0;
let mut simd_after: u64 = 0;
let mut bails: u64 = 0;
while at < d.len() as u64 {
let nxt: u64 = find_all_ascii_run_range_into(d, at, lo_a, lo_b, same_ab, min_run, max_run, hi_bail, out);
if nxt > d.len() as u64 {
return nxt;
}
if nxt.wrapping_sub(at) < 64 {
bails = bails.wrapping_add(1);
if can_direct && bails >= 2 {
return nxt;
}
simd_after = nxt.wrapping_add(128);
} else {
bails = 0;
}
at = nxt;
while at < d.len() as u64 {
let Some(sp) = search_at(m, d, at, byte_step) else {
return (d.len() as u64).wrapping_add(1);
};
out.push(sp);
at = sp.hi;
if at >= simd_after && at < d.len() as u64 && d[at as usize] < 128 && !ascii_nib_hit(lo_a, d[at as usize]) && (same_ab || !ascii_nib_hit(lo_b, d[at as usize])) && (d.len() as u64).wrapping_sub(at) > 64 {
at = at.wrapping_add(1);
break;
}
}
}
(d.len() as u64).wrapping_add(1)
}

/// Verify `f_dtrans[st*256..]` matches `lo` -> `wt` (and `DDEAD_ENTRY` elsewhere) for `st` in `s0..s1`.
pub(crate) fn ascii_run_chain_ok(f_dtrans: &[u16], lo: [u8; 32], s0: u64, s1: u64, first_acc: u64, acc_tag: u16, e_last: u16) -> bool {
assert!(s1 <= 64 && f_dtrans.len() as u64 >= s1.wrapping_mul(256));
for st in s0..s1 {
let wt: u16 = if st.wrapping_add(1) < s1 {
(st.wrapping_add(1) << 8u64) as u16 | (if st.wrapping_add(1) >= first_acc {
acc_tag
} else {
0
})
} else {
e_last
};
for b in 0u64..128 {
if f_dtrans[st.wrapping_mul(256).wrapping_add(b) as usize] != (if ascii_nib_hit(lo, b as u8) {
wt
} else {
DDEAD_ENTRY
}) {
return false;
}
}
}
true
}

/// Exact SIMD 32-byte scanner for unanchored ASCII/Unicode runs (`[A][B]*`, `[A][B]+`, `[A]{min,}`,
/// `\b\w{min,max}\b`, `\b\w{min,}\b`). Returns `d.len + 1`, a resume offset, or `0` if ineligible.
pub(crate) fn try_find_all_ascii_run_into(m: &Matcher, d: &[u8], f_dtrans: &[u16], can_direct: bool, byte_step: bool, out: &mut Vec<Span>) -> u64 {
let ns: u64 = m.accepts.len() as u64;
if d.len() < 32 || ns < 3 || ns > DIRECT_MAX_STATES || m.ill_prev_word || m.wrap_word || m.has_uni_nwb || (f_dtrans.len() as u64) < ns.wrapping_mul(256) || (m.next.len() as u64) < ns.wrapping_mul(m.stride) || m.accepts[1] != 0 || inv_allows(&m.inv, 1) {
return 0;
}
let mut lo_a: [u8; 32] = [0u8; 32];
let mut lo_b: [u8; 32] = [0u8; 32];
if m.word_mask != 0 {
if m.word_start != 2 || ns < 4 || m.accepts[2] != 0 || inv_allows(&m.inv, 2) {
return 0;
}
let all: u64 = if m.stride.wrapping_add(1) >= 64 {
u64::MAX
} else {
1u64.wrapping_shl(m.stride.wrapping_add(1) as u32).wrapping_sub(1)
};
let want_acc: u64 = all ^ (m.word_mask & all);
let mut first_acc: u64 = 0;
for st in 3u64..ns {
let acc: u64 = m.accepts[st as usize];
if first_acc == 0 {
if acc == 0 {
continue;
}
first_acc = st;
}
if acc != want_acc {
return 0;
}
}
if first_acc == 0 {
return 0;
}
let mut any: bool = false;
let mut sample: u64 = 0;
let w3: u16 = 0x0300 | (if first_acc == 3 {
0x8000
} else {
0
});
for b in 0u64..128 {
let is_w: bool = (m.word_mask.wrapping_shr(m.alphabet.ascii[b as usize] as u64 as u32) & 1) != 0;
if f_dtrans[512u64.wrapping_add(b) as usize] != DDEAD_ENTRY || f_dtrans[256u64.wrapping_add(b) as usize] != (if is_w {
w3
} else {
DDEAD_ENTRY
}) {
return 0;
}
if is_w {
ascii_nib_add(&mut lo_a, b as u8);
any = true;
sample = b;
}
}
if !any {
return 0;
}
let e_last: u16 = f_dtrans[ns.wrapping_sub(1).wrapping_mul(256).wrapping_add(sample) as usize];
if (e_last != DDEAD_ENTRY && e_last != (0x8000 | (ns.wrapping_sub(1) << 8u64) as u16)) || !ascii_run_chain_ok(f_dtrans, lo_a, 3, ns, first_acc, 0x8000, e_last) {
return 0;
}
return run_ascii_simd_into(m, d, lo_a, lo_a, true, first_acc.wrapping_sub(2), if e_last == DDEAD_ENTRY {
ns.wrapping_sub(3)
} else {
u64::MAX
}, true, can_direct, byte_step, out);
}
if m.word_start != 1 {
return 0;
}
for st in 2u64..ns.wrapping_sub(1) {
if m.accepts[st as usize] != 0 || inv_allows(&m.inv, st) {
return 0;
}
}
let mut hi_bail: bool = !m.alphabet.pages.is_empty() || m.alphabet.cells.len() != 1;
if !hi_bail {
let wc: u64 = m.alphabet.cells[0] as u64;
if wc < m.stride {
for st in 1u64..ns {
if m.next[st.wrapping_mul(m.stride).wrapping_add(wc) as usize] != 0 {
hi_bail = true;
break;
}
}
}
}
let mut same_ab: bool = true;
let want_a: u16 = if ns == 3 {
0xc200
} else {
0x0200
};
if ns <= 4 {
let want_b: u16 = if ns == 3 {
0xc200
} else {
0xc300
};
for b in 0u64..128 {
let ea: u16 = f_dtrans[256u64.wrapping_add(b) as usize];
let eb: u16 = f_dtrans[512u64.wrapping_add(b) as usize];
if (ea != DDEAD_ENTRY && ea != want_a) || (eb != DDEAD_ENTRY && eb != want_b) || (ns == 4 && f_dtrans[768u64.wrapping_add(b) as usize] != eb) {
return 0;
}
if (ea == want_a) != (eb == want_b) {
same_ab = false;
}
if ea == want_a {
ascii_nib_add(&mut lo_a, b as u8);
}
if eb == want_b {
ascii_nib_add(&mut lo_b, b as u8);
}
}
} else {
for b in 0u64..128 {
let ea: u16 = f_dtrans[256u64.wrapping_add(b) as usize];
if ea != DDEAD_ENTRY && ea != want_a {
return 0;
}
if ea == want_a {
ascii_nib_add(&mut lo_a, b as u8);
}
}
if !ascii_run_chain_ok(f_dtrans, lo_a, 2, ns, ns.wrapping_sub(1), 0xc000, 0xc000 | (ns.wrapping_sub(1) << 8u64) as u16) {
return 0;
}
lo_b = lo_a;
}
run_ascii_simd_into(m, d, lo_a, lo_b, same_ab, ns.wrapping_sub(2), u64::MAX, hi_bail, can_direct, byte_step, out)
}

/// Forward longest-match step over `f_dtrans` from `cand`; emits into `out` and returns next `at`, or `MAX` on bail.
#[inline(always)]
pub(crate) fn fwd_direct_step_cand(m: &Matcher, d: &[u8], f_dtrans: &[u16], f_acc: &[u64], f_dmask: u64, f_amask: u64, has_w: bool, cand: u64, out: &mut Vec<Span>) -> u64 {
let mut dst: u64 = if has_w && cand > 0 && match_prev_word_bytes(m, d, cand) {
512
} else {
256
};
let mut dp: u64 = cand;
let mut best: u64 = u64::MAX;
let mut spec_base: u64 = cand;
while dp < d.len() as u64 {
let fe: u32 = f_dtrans[(dst.wrapping_add(d[dp as usize] as u64) & f_dmask) as usize] as u32;
if fe < DPURE_MATCH_BIT {
dst = fe as u64;
dp = dp.wrapping_add(1);
if dp.wrapping_sub(spec_base) >= DEAD_CK_TRIGGER {
return u64::MAX;
}
continue;
}
if fe >= DDEAD_U32 {
if fe == DDEAD_U32 {
break;
}
let wr: FwdWideRes = match_fwd_direct_wide(m, d, dp, dst >> 8u64);
if wr.e == 0 {
break;
}
dst = wr.st;
dp = wr.i;
if wr.e >= PURE_MATCH_BIT && ((wr.e & PURE_MATCH_BIT) != 0 || match_accept(m, f_acc[((dst >> 8u64) & f_amask) as usize], dst >> 8u64, false, d, dp)) {
best = dp;
spec_base = dp;
} else if dp.wrapping_sub(spec_base) >= DEAD_CK_TRIGGER {
return u64::MAX;
}
continue;
}
dst = (fe & DSTATE_MASK) as u64;
dp = dp.wrapping_add(1);
if (fe & DPURE_MATCH_BIT) != 0 || match_accept(m, f_acc[((dst >> 8u64) & f_amask) as usize], dst >> 8u64, false, d, dp) {
best = dp;
spec_base = dp;
} else if dp.wrapping_sub(spec_base) >= DEAD_CK_TRIGGER {
return u64::MAX;
}
}
if best != u64::MAX && best > cand {
out.push(Span { lo: cand, hi: best });
best
} else {
cand.wrapping_add(1)
}
}

/// Cached single-byte (or ASCII-folded single-letter) lead for `find_all_lead_byte_into`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum SingleLead {
None,
Empty,
Exact(u8),
Fold(u8),
}

/// Precompute the single-byte lead for a compiled `Matcher` so `find_all` skips rescanning 128 `fwd.direct` entries.
pub(crate) fn match_single_lead(alphabet: &Alphabet, fwd: &Dfa, accepts: &Vec<u64>, inv: &Vec<u64>, next: &Vec<u16>, stride: u64, word_start: u64, has_uni_nwb: bool) -> SingleLead {
if accepts.len() < 2 || accepts[1] != 0 || inv_allows(inv, 1) {
return SingleLead::None;
}
if !alphabet.pages.is_empty() || alphabet.cells.len() != 1 || has_uni_nwb {
return SingleLead::None;
}
let has_w: bool = word_start != 1;
if has_w && (word_start != 2 || accepts.len() < 3 || accepts[2] != 0 || inv_allows(inv, 2)) {
return SingleLead::None;
}
let f_dtrans = &fwd.direct[..fwd.direct.len()];
let f_acc = &fwd.accepts[..fwd.accepts.len()];
if (f_dtrans.len() as u64) < (if has_w {
768
} else {
512
}) || f_acc.len() < 2 {
return SingleLead::None;
}
let f_dmask: u64 = f_dtrans.len() as u64 - 1;
let f_amask: u64 = f_acc.len() as u64 - 1;
if !un_direct_ok(f_dtrans, f_acc, f_dmask, f_amask, if has_w {
3
} else {
2
}) {
return SingleLead::None;
}
let wc: u64 = alphabet.cells[0] as u64;
if wc < stride && (next[(stride + wc) as usize] != 0 || (has_w && next[(2 * stride + wc) as usize] != 0)) {
return SingleLead::None;
}
let mut cnt: u64 = 0;
let mut b0: u8 = 0;
let mut b1: u8 = 0;
for b in 0u64..128 {
if f_dtrans[(256 + b) as usize] != DDEAD_ENTRY || (has_w && f_dtrans[(512 + b) as usize] != DDEAD_ENTRY) {
if cnt == 0 {
b0 = b as u8;
} else if cnt == 1 {
b1 = b as u8;
} else {
return SingleLead::None;
}
cnt += 1;
}
}
if cnt == 0 {
return SingleLead::Empty;
}
if cnt == 1 {
return SingleLead::Exact(b0);
}
let fold: bool = (b0 ^ b1) == 32 && (b0 | 32) >= b'a' && (b0 | 32) <= b'z';
if fold {
SingleLead::Fold(b0 | 32)
} else {
SingleLead::None
}
}

/// Fused single-byte (or ASCII-folded single-letter) lead `find_all` using `m.fwd.direct` directly (bail at `cand == 0` returns `0`: safe, nothing emitted yet).
pub(crate) fn find_all_lead_byte_into(m: &Matcher, d: &[u8], out: &mut Vec<Span>) -> u64 {
let (needle, fold): (u8, bool) = match m.single_lead {
SingleLead::None => return 0,
SingleLead::Empty => return (d.len() as u64).wrapping_add(1),
SingleLead::Exact(byte) => (byte, false),
SingleLead::Fold(lower) => (lower, true),
};
let has_w: bool = m.word_start != 1;
let f_dtrans = &m.fwd.direct[..m.fwd.direct.len()];
let f_acc = &m.fwd.accepts[..m.fwd.accepts.len()];
let f_dmask: u64 = (f_dtrans.len() as u64).wrapping_sub(1);
let f_amask: u64 = (f_acc.len() as u64).wrapping_sub(1);
if !un_direct_ok(f_dtrans, f_acc, f_dmask, f_amask, if has_w {
3
} else {
2
}) {
return 0;
}
let mut at: u64 = 0;
let need: u64 = m.prog.min_bytes;
while at < d.len() as u64 && (d.len() as u64).wrapping_sub(at) >= need {
let cand: u64 = pf_scan_byte(d, at, d.len() as u64, needle, fold);
if cand >= d.len() as u64 || (d.len() as u64).wrapping_sub(cand) < need {
break;
}
let nxt: u64 = fwd_direct_step_cand(m, d, f_dtrans, f_acc, f_dmask, f_amask, has_w, cand, out);
if nxt == u64::MAX {
return cand;
}
at = nxt;
}
(d.len() as u64).wrapping_add(1)
}

/// Fused `LeadSkip.Fold { full: false }` `find_all` verifying each candidate via `m.fwd.direct`.
pub(crate) fn find_all_lead_fold_into(m: &Matcher, d: &[u8], o1: u64, c1: u8, m1: u8, o2: u64, c2: u8, m2: u8, fmask: u64, out: &mut Vec<Span>) -> u64 {
let has_w: bool = m.word_start != 1;
let f_dtrans = &m.fwd.direct[..m.fwd.direct.len()];
let f_acc = &m.fwd.accepts[..m.fwd.accepts.len()];
let f_dmask: u64 = (f_dtrans.len() as u64).wrapping_sub(1);
let f_amask: u64 = (f_acc.len() as u64).wrapping_sub(1);
if !un_direct_ok(f_dtrans, f_acc, f_dmask, f_amask, if has_w {
3
} else {
2
}) || f_acc[1] != 0 || (has_w && f_acc[2] != 0) {
return 0;
}
let lit = m.prog.lead_lit.as_bytes();
let need: u64 = m.prog.min_bytes;
let mut at: u64 = 0;
while at < d.len() as u64 && (d.len() as u64).wrapping_sub(at) >= need {
let cand: u64 = lead_fold_next(d, at, lit, o1, c1, m1, o2, c2, m2, fmask);
if cand >= d.len() as u64 || (d.len() as u64).wrapping_sub(cand) < need {
break;
}
let nxt: u64 = fwd_direct_step_cand(m, d, f_dtrans, f_acc, f_dmask, f_amask, has_w, cand, out);
if nxt == u64::MAX {
return cand;
}
at = nxt;
}
(d.len() as u64).wrapping_add(1)
}

/// Fused `find_all` when both `m.un.direct` and `m.fwd.direct` are built and `m.prog.min_bytes >= 1`.
/// Hoists both direct transition tables and accept masks once across `d` (plain, `SkipKind.Range`, or
/// `InnerSkip`), avoiding per-match dispatch through `search_fast_cached` / `str_fwd_longest_cached`.
/// Returns `d.len + 1` on completion, or a resume offset on speculative dead tail >= `DEAD_CK_TRIGGER`.
/// Callers skip this when `m.eof_anchor` is not `.Absent` (EOF-only `un.direct` omits `0x8000`; at most one match).
pub(crate) fn find_all_direct_into(m: &Matcher, d: &[u8], start_at: u64, out: &mut Vec<Span>) -> u64 {
let use_inner: bool = !matches!(m.inner, InnerSkip::None) && inner_ready(m.inner, d, start_at);
let mut r_lo: u8 = 0;
let mut r_span: u8 = 0;
let mut mode: u8 = 0;
if use_inner {
mode = 2;
} else if matches!(m.lead, LeadSkip::None) {
match m.skip {
SkipKind::None => {
mode = 0;
},
SkipKind::Range { lo, span } => {
mode = 1;
r_lo = lo;
r_span = span;
},
_ => return start_at,
}
} else {
return start_at;
}
let u_dtrans = &m.un.direct[..m.un.direct.len()];
let u_acc = &m.un.accepts[..m.un.accepts.len()];
let f_dtrans = &m.fwd.direct[..m.fwd.direct.len()];
let f_acc = &m.fwd.accepts[..m.fwd.accepts.len()];
let u_dmask: u64 = (u_dtrans.len() as u64).wrapping_sub(1);
let u_amask: u64 = (u_acc.len() as u64).wrapping_sub(1);
let f_dmask: u64 = (f_dtrans.len() as u64).wrapping_sub(1);
let f_amask: u64 = (f_acc.len() as u64).wrapping_sub(1);
let two_starts: bool = m.word_mask != 0 && u_acc.len() > 2;
let has_w: bool = m.word_start != 1;
if !un_direct_ok(u_dtrans, u_acc, u_dmask, u_amask, if two_starts {
3
} else {
2
}) {
return start_at;
}
if !un_direct_ok(f_dtrans, f_acc, f_dmask, f_amask, if has_w {
3
} else {
2
}) {
return start_at;
}
if has_w && m.word_start != 2 {
return start_at;
}
if u_acc[1] != 0 || (two_starts && u_acc[2] != 0) || f_acc[1] != 0 || (has_w && f_acc[2] != 0) {
return start_at;
}
let idle_lim: u64 = if two_starts {
512
} else {
256
};
let mut idle_lo: [u8; 32] = [0u8; 32];
if mode == 0 && !two_starts && d.len() >= 64 {
let mut esc: u64 = 0;
for b in 0u64..128 {
if u_dtrans[(256u64.wrapping_add(b) & u_dmask) as usize] != 256 {
ascii_nib_add(&mut idle_lo, b as u8);
esc = esc.wrapping_add(1);
}
}
if esc <= 40 {
mode = 3;
}
}
let min_b: u64 = if mode == 2 {
inner_min_before(m.inner)
} else {
0
};
let mut scan_lim: u64 = 0;
let mut at: u64 = start_at;
while at < d.len() as u64 {
let mut s: u64 = un_init_direct(m, d, at, two_starts) << 8u64;
let mut win_lo: u64 = at;
let mut i: u64 = at;
let mut found_win: u64 = u64::MAX;
while i < d.len() as u64 {
if s <= idle_lim {
if mode == 1 && d[i as usize].wrapping_sub(r_lo) > r_span {
let hit: u64 = un_range_hit(d, i, r_lo, r_span);
if hit >= d.len() as u64 {
return (d.len() as u64).wrapping_add(1);
}
if un_jump_direct(m, d, hit, two_starts, &mut s, &mut i, &mut win_lo) {
return hit;
}
} else if mode == 2 && i >= scan_lim {
let (floor, hit) = inner_next_window(&m.prog, &m.alphabet, d, i);
if hit >= d.len() as u64 {
return (d.len() as u64).wrapping_add(1);
}
scan_lim = inner_scan_lim(hit, min_b, d.len() as u64);
if floor > i && un_jump_direct(m, d, floor, two_starts, &mut s, &mut i, &mut win_lo) {
return floor;
}
} else if mode == 3 && d[i as usize] < 128 && !ascii_nib_hit(idle_lo, d[i as usize]) {
let p: u64 = skip_idle_nib_wide(d, i.wrapping_add(1), idle_lo);
if p >= d.len() as u64 {
return (d.len() as u64).wrapping_add(1);
}
i = p;
win_lo = p;
}
}
let e: u32 = u_dtrans[(s.wrapping_add(d[i as usize] as u64) & u_dmask) as usize] as u32;
if e < DPURE_MATCH_BIT {
s = e as u64;
i = i.wrapping_add(1);
if s <= idle_lim {
win_lo = i;
}
continue;
}
if e >= DDEAD_U32 {
if e == DDEAD_U32 {
return (d.len() as u64).wrapping_add(1);
}
match match_un_direct_wide(m, d, i, s >> 8u64, win_lo, two_starts, u_acc) {
UnWideStep::Matched(pos) => {
found_win = pos;
break;
},
UnWideStep::Dead => return (d.len() as u64).wrapping_add(1),
UnWideStep::Bail => return i.wrapping_add(1),
UnWideStep::Cont { s: ns, i: ni, win_lo: nw } => {
s = ns;
i = ni;
win_lo = nw;
continue;
},
}
}
s = (e & DSTATE_MASK) as u64;
i = i.wrapping_add(1);
if s <= idle_lim {
win_lo = i;
}
let idx: u64 = s >> 8u64;
if (e & DPURE_MATCH_BIT) != 0 || match_accept(m, u_acc[(idx & u_amask) as usize], idx, true, d, i) {
found_win = win_lo;
break;
}
}
if found_win == u64::MAX {
return (d.len() as u64).wrapping_add(1);
}
let mut dst: u64 = if has_w && found_win > 0 && match_prev_word_bytes(m, d, found_win) {
512
} else {
256
};
let mut dp: u64 = found_win;
let mut best: u64 = u64::MAX;
let mut spec_base: u64 = found_win;
while dp < d.len() as u64 {
let fe: u32 = f_dtrans[(dst.wrapping_add(d[dp as usize] as u64) & f_dmask) as usize] as u32;
if fe < DPURE_MATCH_BIT {
dst = fe as u64;
dp = dp.wrapping_add(1);
if dp.wrapping_sub(spec_base) >= DEAD_CK_TRIGGER {
return found_win;
}
continue;
}
if fe >= DDEAD_U32 {
if fe == DDEAD_U32 {
break;
}
let wr: FwdWideRes = match_fwd_direct_wide(m, d, dp, dst >> 8u64);
if wr.e == 0 {
break;
}
dst = wr.st;
dp = wr.i;
if wr.e >= PURE_MATCH_BIT && ((wr.e & PURE_MATCH_BIT) != 0 || match_accept(m, f_acc[((dst >> 8u64) & f_amask) as usize], dst >> 8u64, false, d, dp)) {
best = dp;
spec_base = dp;
} else if dp.wrapping_sub(spec_base) >= DEAD_CK_TRIGGER {
return found_win;
}
continue;
}
dst = (fe & DSTATE_MASK) as u64;
dp = dp.wrapping_add(1);
if (fe & DPURE_MATCH_BIT) != 0 || match_accept(m, f_acc[((dst >> 8u64) & f_amask) as usize], dst >> 8u64, false, d, dp) {
best = dp;
spec_base = dp;
} else if dp.wrapping_sub(spec_base) >= DEAD_CK_TRIGGER {
return found_win;
}
}
if best == u64::MAX || best <= found_win {
return found_win;
}
out.push(Span { lo: found_win, hi: best });
at = best;
}
(d.len() as u64).wrapping_add(1)
}

pub(crate) fn find_all_dfa_fast_into(m: &Matcher, d: &[u8], byte_step: bool, out: &mut Vec<Span>) -> u64 {
let done: u64 = d.len() as u64 + 1;
if (d.len() as u64) < m.prog.min_bytes {
return done;
}
if !m.anchored && !m.use_pike && d.len() >= 32 {
if let Some(CountedRun { atom, min, max, lazy: false, .. }) = &m.prog.run && *min >= 1 && *max == u64::MAX {
let mut ok_run: bool = false;
let mut hi_bail: bool = false;
let mut lo_a: [u8; 32] = [0u8; 32];
match atom {
RunAtom::Bytes(set) => {
ok_run = true;
for b in 128u64..256 {
if set.contains(b as u8) {
ok_run = false;
break;
}
}
if ok_run {
for b in 0u64..128 {
if set.contains(b as u8) {
ascii_nib_add(&mut lo_a, b as u8);
}
}
}
},
RunAtom::Scalars { ascii, .. } => {
ok_run = true;
hi_bail = true;
for b in 0u64..128 {
if ascii.contains(b as u8) {
ascii_nib_add(&mut lo_a, b as u8);
}
}
},
_ => {},
}
if ok_run {
let _ = run_ascii_simd_into(m, d, lo_a, lo_a, true, *min, u64::MAX, hi_bail, false, byte_step, out);
return done;
}
}
}
if m.prog.teddy_full {
if let Some(td) = &m.prog.teddy {
teddy_find_all_spans_into(td, d, true, out);
return done;
}
}
let mut resume_at: u64 = 0;
if !m.anchored && !m.prog.teddy_full && !m.has_uni_nwb && matches!(m.prog.run, None) && !m.fwd.trans.is_empty() && m.fwd.accepts.len() >= 2 {
if let Some(td) = &m.prog.teddy {
resume_at = teddy_find_all_pf_into(m, td, d, out);
if resume_at > d.len() as u64 {
return resume_at;
}
}
}
// A forward DFA can outlive its unanchored table (matching `search_forward_only` and
// `bytes_search_fwd64_bail`); reuse `m.prog.lead` when `un` overflowed and start states do not accept.
let eff_lead: LeadSkip = if !matches!(m.lead, LeadSkip::None) {
m.lead
} else if !m.anchored && !m.use_pike && m.un.trans.is_empty() && !m.fwd.trans.is_empty() && m.fwd.accepts.len() > 1 && m.fwd.accepts[1] == 0 && (m.word_start != 2 || (m.fwd.accepts.len() > 2 && m.fwd.accepts[2] == 0)) && (matches!(m.prog.lead, LeadSkip::Exact { full: false, .. }) || matches!(m.prog.lead, LeadSkip::Fold { full: false, .. })) {
m.prog.lead
} else {
LeadSkip::None
};
match eff_lead {
LeadSkip::Exact { full: true, o1, c1, o2, c2 } => {
let lit = m.prog.lead_lit.as_bytes();
let n: u64 = lit.len() as u64;
if n == 0 || n > d.len() as u64 {
return done;
}
let mut at: u64 = 0;
let stop: u64 = d.len() as u64 - n;
if n == 1 {
let b0: u8 = lit[0];
while at <= stop {
let hit: u64 = rt::bytes::find_byte(d, at, d.len() as u64, b0);
if hit > stop {
break;
}
out.push(Span { lo: hit, hi: hit + 1 });
at = hit + 1;
}
} else if o1 < n && o2 < n {
if d.len() as u64 - n + 1 >= 64 {
find_all_exact_rare_into(d, lit, o1, c1, o2, c2, out);
} else {
let mut false_hits: u64 = 0;
while at <= stop {
let hit: u64 = lead_exact_find_rare(d, at, lit, o1, c1, o2, c2, &mut false_hits);
if hit > stop {
break;
}
out.push(Span { lo: hit, hi: hit + n });
at = hit + n;
}
}
} else {
while at <= stop {
let hit: u64 = rt::bytes::find(d, at, d.len() as u64, lit);
if hit > stop {
break;
}
out.push(Span { lo: hit, hi: hit + n });
at = hit + n;
}
}
return done;
},
LeadSkip::Exact { full: false, o1, c1, o2, c2 } => {
if resume_at == 0 && !m.anchored && !m.has_uni_nwb && (m.word_start == 1 || (m.word_start == 2 && m.fwd.accepts.len() >= 3)) && matches!(m.prog.run, None) && matches!(m.prog.teddy, None) && !m.fwd.trans.is_empty() && m.fwd.accepts.len() >= 2 && m.prog.lead_lit.len() >= 2 && d.len() >= m.prog.lead_lit.len() {
resume_at = find_all_lead_exact_into(m, d, o1, c1, o2, c2, out);
if resume_at > d.len() as u64 {
return resume_at;
}
}
},
LeadSkip::Fold { full: false, o1, c1, m1, o2, c2, m2, fmask } => {
if resume_at == 0 && !m.anchored && !m.use_pike && !m.has_uni_nwb && !(lead_allows_inner(eff_lead) && !matches!(m.prog.inner, InnerSkip::Byte { max_before: 0, .. }) && inner_ready(m.prog.inner, d, 0)) && (m.word_start == 1 || (m.word_start == 2 && m.fwd.accepts.len() >= 3)) && matches!(m.prog.run, None) && matches!(m.prog.teddy, None) && matches!(m.wide, None) && m.prog.min_bytes >= 1 && m.fwd.direct.len() >= 512 {
resume_at = find_all_lead_fold_into(m, d, o1, c1, m1, o2, c2, m2, fmask, out);
if resume_at > d.len() as u64 {
return resume_at;
}
}
},
LeadSkip::Fold { full: true, o1, c1, m1, o2, c2, m2, fmask } => {
let lit = m.prog.lead_lit.as_bytes();
let n: u64 = lit.len() as u64;
let mut at: u64 = 0;
while at <= d.len() as u64 {
let hit: u64 = lead_fold_next(d, at, lit, o1, c1, m1, o2, c2, m2, fmask);
if hit >= d.len() as u64 {
break;
}
out.push(Span { lo: hit, hi: hit + n });
at = hit + n;
}
return done;
},
_ => {},
}
if resume_at == 0 && !m.anchored && !m.use_pike && !m.prog.teddy_full && matches!(m.prog.teddy, None) && matches!(m.prog.run, None) && matches!(m.wide, None) && m.prog.min_bytes >= 1 && m.fwd.direct.len() >= 512 {
let has_un: bool = m.un.direct.len() >= 512;
let mut lead_bailed: bool = false;
if matches!(eff_lead, LeadSkip::None) {
let can_dir: bool = has_un && (matches!(m.skip, SkipKind::None) || matches!(m.skip, SkipKind::Range { .. }));
if matches!(m.inner, InnerSkip::None) && d.len() >= 32 {
resume_at = try_find_all_ascii_run_into(m, d, &m.fwd.direct[..m.fwd.direct.len()], can_dir, byte_step, out);
if resume_at > d.len() as u64 {
return resume_at;
}
}
if resume_at == 0 && !matches!(m.single_lead, SingleLead::None) {
// Bailing at cand == 0 returns 0: safe (nothing emitted before 0), at most one redundant 512 B check in find_all_direct_into.
resume_at = find_all_lead_byte_into(m, d, out);
if resume_at > d.len() as u64 {
return resume_at;
}
lead_bailed = resume_at > 0;
}
}
if has_un && !lead_bailed && matches!(m.eof_anchor, EofAnchor::Absent) {
resume_at = find_all_direct_into(m, d, resume_at, out);
if resume_at > d.len() as u64 {
return resume_at;
}
}
}
if resume_at == 0 && !m.anchored && !m.use_pike && !m.prog.teddy_full && !m.has_uni_nwb && matches!(m.prog.teddy, None) && matches!(m.prog.run, None) && matches!(m.wide, None) && matches!(m.lead, LeadSkip::None) && matches!(m.inner, InnerSkip::None) && m.un.trans.is_empty() && m.accepts.len() > 64 {
find_all_slow_into(m, d, byte_step, out);
return done;
}
resume_at
}

pub(crate) fn find_all_dfa_tail_into(m: &Matcher, d: &[u8], byte_step: bool, resume_at: u64, w: &mut PikeWork, out: &mut Vec<Span>) {
let use_uni_nwb: bool = m.has_uni_nwb && !m.anchored && !m.prog.teddy_full;
let can_cache_dead: bool = !m.anchored && !m.use_pike && !m.prog.teddy_full && matches!(m.prog.run, None) && matches!(m.wide, None) && !m.fwd.trans.is_empty() && !m.un.trans.is_empty() && d.len() as u64 >= DEAD_CK_TRIGGER;
let empty_ck: &[u64] = &[];
let mut at: u64 = resume_at;
let mut last_end: Option<u64> = None;
while at <= d.len() as u64 {
let mut saw_dead: bool = false;
let found: Option<Span> = if use_uni_nwb || can_cache_dead {
let start: u64 = if (byte_step && !m.alphabet.raw_ill) || m.prog.byte_mode {
at
} else {
align_utf8_ceil(d, at)
};
if d.len() as u64 - start < m.prog.min_bytes {
None
} else if use_uni_nwb {
search_uni_nwb_with(m, d, start, empty_ck, DEAD_CK_MIN_SHIFT, &mut saw_dead, w)
} else {
search_fast_cached(m, d, start, empty_ck, DEAD_CK_MIN_SHIFT, &mut saw_dead)
}
} else {
search_at(m, d, at, byte_step)
};
match found {
Some(sp) => {
if sp.lo == sp.hi && last_end == Some(sp.hi) {
at = pike_step_empty_mode(d, sp.lo, byte_step || m.prog.byte_mode);
} else {
out.push(sp);
last_end = Some(sp.hi);
at = pike_advance_mode(d, sp, byte_step || m.prog.byte_mode);
}
if saw_dead && at <= d.len() as u64 && d.len() as u64 - at >= m.prog.min_bytes {
find_all_dfa_cached_tail(m, d, byte_step, at, last_end, sp.lo, sp.hi, w, out);
return;
}
},
None => break,
}
}
}

/// Cold continuation of `find_all_dfa_tail_into` entered only after a speculative dead tail reaches
/// `DEAD_CK_TRIGGER` bytes. Holds the 8 KiB packed checkpoint table strictly on this cold frame
/// so normal callers keep small frames and `find_all_bytes_into` performs zero heap allocations.
#[cold]
pub(crate) fn find_all_dfa_cached_tail(m: &Matcher, d: &[u8], byte_step: bool, start_at: u64, start_last_end: Option<u64>, first_lo: u64, first_best: u64, w: &mut PikeWork, out: &mut Vec<Span>) {
let mut ck_shift: u32 = DEAD_CK_MIN_SHIFT;
while !d.is_empty() && ((d.len() as u64 - 1) >> ck_shift as u64) >= DEAD_CK_SLOTS && ck_shift < DEAD_CK_MAX_SHIFT {
ck_shift = ck_shift + 1;
}
let mut dead_ck: [u64; 1024] = [0u64; 1024];
dead_tail_record(m, d, first_lo, first_best, ck_shift, &mut dead_ck);
let mut at: u64 = start_at;
let mut last_end: Option<u64> = start_last_end;
while at <= d.len() as u64 {
let start: u64 = if (byte_step && !m.alphabet.raw_ill) || m.prog.byte_mode {
at
} else {
align_utf8_ceil(d, at)
};
if d.len() as u64 - start < m.prog.min_bytes {
break;
}
let mut saw_dead: bool = false;
let found: Option<Span> = if m.has_uni_nwb {
search_uni_nwb_with(m, d, start, &dead_ck, ck_shift, &mut saw_dead, w)
} else {
search_fast_cached(m, d, start, &dead_ck, ck_shift, &mut saw_dead)
};
match found {
Some(sp) => {
if sp.lo == sp.hi && last_end == Some(sp.hi) {
at = pike_step_empty_mode(d, sp.lo, byte_step || m.prog.byte_mode);
} else {
out.push(sp);
last_end = Some(sp.hi);
at = pike_advance_mode(d, sp, byte_step || m.prog.byte_mode);
}
if saw_dead && at <= d.len() as u64 && d.len() as u64 - at >= m.prog.min_bytes {
dead_tail_record(m, d, sp.lo, sp.hi, ck_shift, &mut dead_ck);
}
},
None => break,
}
}
}
