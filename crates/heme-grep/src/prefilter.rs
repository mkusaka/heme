//! `apps/bgrep/prefilter.blood`.
use crate::*;

/// The uppercase ASCII twin of lowercase `c`, or `c` itself.
#[inline]
pub fn unfold_byte(c: u8) -> u8 {
c.to_ascii_uppercase()
}

/// Bitmask `m` so `(x | m) == c` (already-folded `c`) matches `{c, c - 32}` for `'a'..'z'`.
#[inline]
pub(crate) fn fold_mask(c: u8) -> u8 {
if c >= b'a' && c <= b'z' {
32
} else {
0
}
}

/// Combined frequency of `c` and its case twin when folding ASCII.
pub(crate) fn freq_fold(c: u8) -> u64 {
let lo: u8 = c.to_ascii_lowercase();
let f: u64 = heme_regex::BYTE_FREQ[lo as u64 as usize] as u64;
if lo >= 97 && lo <= 122 {
f + heme_regex::BYTE_FREQ[(lo - 32) as u64 as usize] as u64
} else {
f
}
}

/// Two probe offsets in a needle, `first` before `second`, holding distinct folded bytes.
#[derive(Clone, Copy, Debug)]
pub struct LitPair {
pub first: u64,
pub second: u64,
}

/// Picks two offsets in `needle` whose ASCII-folded bytes differ, preferring rare bytes at least
/// 4 apart. `None` when every folded byte in `needle` is identical.
pub(crate) fn lit_probe_fold(needle: &[u8]) -> Option<LitPair> {
let mut probe: u64 = 0;
for i in 1..needle.len() as u64 {
if freq_fold(needle[i as usize]) < freq_fold(needle[probe as usize]) {
probe = i;
}
}
let pf: u8 = needle[probe as usize].to_ascii_lowercase();
let mut other: u64 = needle.len() as u64;
let mut best: u64 = 0;
for i in 0..needle.len() as u64 {
if needle[i as usize].to_ascii_lowercase() == pf {
continue;
}
let gap: u64 = if i > probe {
i - probe
} else {
probe - i
};
let score: u64 = freq_fold(needle[i as usize]) * 4 / (if gap < 4 {
gap
} else {
4
});
if other == needle.len() as u64 || score < best {
other = i;
best = score;
}
}
if other == needle.len() as u64 {
return None;
}
let (a, b) = if probe < other {
(probe, other)
} else {
(other, probe)
};
Some(LitPair { first: a, second: b })
}

/// First NUL (`0u8`) offset in `data[from..to]`, or `to` when none is present.
pub fn find_nul_range(data: &[u8], from: u64, to: u64) -> u64 {
if from >= to || to > data.len() as u64 {
return if to <= data.len() as u64 {
to
} else {
data.len() as u64
};
}
let s = &data[from as usize..to as usize];
let n: u64 = s.len() as u64;
let mut at: u64 = 0;
if n >= 256 {
let limit256: u64 = n.wrapping_sub(256);
while at <= limit256 {
let w0_: &[_; 256] = rt::window(s, at);
let v0: U8x32 = U8x32::load(w0_, 0);
let v1: U8x32 = U8x32::load(w0_, 32);
let v2: U8x32 = U8x32::load(w0_, 64);
let v3: U8x32 = U8x32::load(w0_, 96);
let v4: U8x32 = U8x32::load(w0_, 128);
let v5: U8x32 = U8x32::load(w0_, 160);
let v6: U8x32 = U8x32::load(w0_, 192);
let v7: U8x32 = U8x32::load(w0_, 224);
let m01: U8x32 = v0.min(v1);
let m23: U8x32 = v2.min(v3);
let m45: U8x32 = v4.min(v5);
let m67: U8x32 = v6.min(v7);
if m01.min(m23).min(m45.min(m67)).eq(U8x32::splat(0u8)).any() {
let lo0: u64 = v0.eq(U8x32::splat(0u8)).bitmask() as u64 | ((v1.eq(U8x32::splat(0u8)).bitmask() as u64) << 32);
if lo0 != 0 {
return from.wrapping_add(at).wrapping_add(lo0.trailing_zeros() as u64);
}
let lo1: u64 = v2.eq(U8x32::splat(0u8)).bitmask() as u64 | ((v3.eq(U8x32::splat(0u8)).bitmask() as u64) << 32);
if lo1 != 0 {
return from.wrapping_add(at).wrapping_add(64).wrapping_add(lo1.trailing_zeros() as u64);
}
let hi0: u64 = v4.eq(U8x32::splat(0u8)).bitmask() as u64 | ((v5.eq(U8x32::splat(0u8)).bitmask() as u64) << 32);
if hi0 != 0 {
return from.wrapping_add(at).wrapping_add(128).wrapping_add(hi0.trailing_zeros() as u64);
}
let hi1: u64 = v6.eq(U8x32::splat(0u8)).bitmask() as u64 | ((v7.eq(U8x32::splat(0u8)).bitmask() as u64) << 32);
return from.wrapping_add(at).wrapping_add(192).wrapping_add(hi1.trailing_zeros() as u64);
}
at = at.wrapping_add(256);
}
}
while n.wrapping_sub(at) >= 32 {
let pm: u32 = U8x32::load(s, at as usize).eq(U8x32::splat(0u8)).bitmask();
if pm != 0 {
return from.wrapping_add(at).wrapping_add((pm as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
while at < n {
if s[at as usize] == 0 {
return from.wrapping_add(at);
}
at = at.wrapping_add(1);
}
to
}

pub(crate) fn lit_holds_long(hay: &[u8], at: u64, needle: &[u8]) -> bool {
let m: u64 = needle.len() as u64;
if load_u64_le(hay, at.wrapping_add(m).wrapping_sub(8)) != load_u64_le(needle, m.wrapping_sub(8)) {
return false;
}
let mut j: u64 = 0;
while j.wrapping_add(8) <= m {
if load_u64_le(hay, at.wrapping_add(j)) != load_u64_le(needle, j) {
return false;
}
j = j.wrapping_add(8);
}
true
}

#[inline(always)]
pub(crate) fn lit_holds(hay: &[u8], at: u64, needle: &[u8]) -> bool {
let m: u64 = needle.len() as u64;
if m == 0 {
return true;
}
if m == 1 {
return hay[at as usize] == needle[0];
}
if m == 2 {
return hay[at as usize] == needle[0] && hay[at.wrapping_add(1) as usize] == needle[1];
}
if m == 3 {
return hay[at as usize] == needle[0] && hay[at.wrapping_add(1) as usize] == needle[1] && hay[at.wrapping_add(2) as usize] == needle[2];
}
if m <= 8 {
load_u32_le(hay, at) == load_u32_le(needle, 0) && load_u32_le(hay, at.wrapping_add(m).wrapping_sub(4)) == load_u32_le(needle, m.wrapping_sub(4))
} else if m <= 16 {
load_u64_le(hay, at) == load_u64_le(needle, 0) && load_u64_le(hay, at.wrapping_add(m).wrapping_sub(8)) == load_u64_le(needle, m.wrapping_sub(8))
} else {
lit_holds_long(hay, at, needle)
}
}

#[inline]
pub(crate) fn fold_holds(hay: &[u8], at: u64, needle: &[u8]) -> bool {
for i in 0..needle.len() as u64 {
if hay[(at + i) as usize].to_ascii_lowercase() != needle[i as usize].to_ascii_lowercase() {
return false;
}
}
true
}

/// First occurrence of `needle` in `data[from..to]`, exact (`std.bytes.find`) or ASCII-folded.
#[inline]
pub(crate) fn find_lit(data: &[u8], from: u64, to: u64, needle: &[u8], fold: bool) -> u64 {
if from >= to {
to
} else if fold {
find_fold(data, from, to, needle)
} else {
rt::bytes::find(data, from, to, needle)
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BlockMatch {
pub(crate) c1: u8,
pub(crate) m1: u8,
pub(crate) c2: u8,
pub(crate) m2: u8,
pub(crate) pair: bool,
pub(crate) fold: bool,
}

#[inline(always)]
pub(crate) fn block_has_match(a: &[u8], b: &[u8], spec: BlockMatch) -> bool {
let n: u64 = if spec.pair && b.len() < a.len() {
b.len() as u64
} else {
a.len() as u64
};
let sa = if spec.pair {
&a[..n as usize]
} else {
a
};
let sb = if spec.pair {
&b[..n as usize]
} else {
a
};
if sa.len() as u64 == n && sb.len() as u64 == n {
let vc1: U8x32 = U8x32::splat(spec.c1);
let vm1: U8x32 = U8x32::splat(spec.m1);
let vc2: U8x32 = U8x32::splat(spec.c2);
let vm2: U8x32 = U8x32::splat(spec.m2);
let mut at: u64 = 0;
while n.wrapping_sub(at) >= 128 {
let h0: M8x32 = (if spec.fold {
(U8x32::load(sa, at as usize) | vm1).eq(vc1)
} else {
U8x32::load(sa, at as usize).eq(vc1)
});
let m0: M8x32 = if spec.pair {
h0 & (if spec.fold {
(U8x32::load(sb, at as usize) | vm2).eq(vc2)
} else {
U8x32::load(sb, at as usize).eq(vc2)
})
} else {
h0
};
let h1: M8x32 = (if spec.fold {
(U8x32::load(sa, at.wrapping_add(32) as usize) | vm1).eq(vc1)
} else {
U8x32::load(sa, at.wrapping_add(32) as usize).eq(vc1)
});
let m1: M8x32 = if spec.pair {
h1 & (if spec.fold {
(U8x32::load(sb, at.wrapping_add(32) as usize) | vm2).eq(vc2)
} else {
U8x32::load(sb, at.wrapping_add(32) as usize).eq(vc2)
})
} else {
h1
};
let h2: M8x32 = (if spec.fold {
(U8x32::load(sa, at.wrapping_add(64) as usize) | vm1).eq(vc1)
} else {
U8x32::load(sa, at.wrapping_add(64) as usize).eq(vc1)
});
let m2: M8x32 = if spec.pair {
h2 & (if spec.fold {
(U8x32::load(sb, at.wrapping_add(64) as usize) | vm2).eq(vc2)
} else {
U8x32::load(sb, at.wrapping_add(64) as usize).eq(vc2)
})
} else {
h2
};
let h3: M8x32 = (if spec.fold {
(U8x32::load(sa, at.wrapping_add(96) as usize) | vm1).eq(vc1)
} else {
U8x32::load(sa, at.wrapping_add(96) as usize).eq(vc1)
});
let m3: M8x32 = if spec.pair {
h3 & (if spec.fold {
(U8x32::load(sb, at.wrapping_add(96) as usize) | vm2).eq(vc2)
} else {
U8x32::load(sb, at.wrapping_add(96) as usize).eq(vc2)
})
} else {
h3
};
if ((m0 | m1) | (m2 | m3)).any() {
return true;
}
at = at.wrapping_add(128);
}
while n.wrapping_sub(at) >= 32 {
let h0: M8x32 = if spec.fold {
(U8x32::load(sa, at as usize) | vm1).eq(vc1)
} else {
U8x32::load(sa, at as usize).eq(vc1)
};
let m0: M8x32 = if spec.pair {
h0 & (if spec.fold {
(U8x32::load(sb, at as usize) | vm2).eq(vc2)
} else {
U8x32::load(sb, at as usize).eq(vc2)
})
} else {
h0
};
if m0.any() {
return true;
}
at = at.wrapping_add(32);
}
while at < n {
let ok1: bool = if spec.fold {
(sa[at as usize] | spec.m1) == spec.c1
} else {
sa[at as usize] == spec.c1
};
let ok: bool = if spec.pair {
ok1 && (if spec.fold {
(sb[at as usize] | spec.m2) == spec.c2
} else {
sb[at as usize] == spec.c2
})
} else {
ok1
};
if ok {
return true;
}
at = at.wrapping_add(1);
}
}
false
}

#[inline]
pub(crate) fn block_has_byte(a: &[u8], c: u8) -> bool {
block_has_match(a, a, BlockMatch { c1: c, m1: 0, c2: 0, m2: 0, pair: false, fold: false })
}

#[inline]
pub(crate) fn block_has_byte_fold(a: &[u8], c: u8, m: u8) -> bool {
block_has_match(a, a, BlockMatch { c1: c, m1: m, c2: 0, m2: 0, pair: false, fold: true })
}

#[inline]
pub(crate) fn lit_block_pair(a: &[u8], b: &[u8], c1: u8, c2: u8) -> bool {
block_has_match(a, b, BlockMatch { c1, m1: 0, c2, m2: 0, pair: true, fold: false })
}

#[inline]
pub(crate) fn lit_block_pair_fold(a: &[u8], b: &[u8], c1: u8, m1: u8, c2: u8, m2: u8) -> bool {
block_has_match(a, b, BlockMatch { c1, m1, c2, m2, pair: true, fold: true })
}

#[inline]
pub fn mask64_fold(d: &[u8], at: u64, c: u8, m: u8) -> u64 {
assert!(at <= d.len() as u64 && (d.len() as u64).wrapping_sub(at) >= 64);
let w1_: &[_; 64] = rt::window(d, at);
let m0: u32 = (U8x32::load(w1_, 0) | U8x32::splat(m)).eq(U8x32::splat(c)).bitmask();
let m1: u32 = (U8x32::load(w1_, 32) | U8x32::splat(m)).eq(U8x32::splat(c)).bitmask();
m0 as u64 | ((m1 as u64) << 32)
}

/// 64-byte match mask for any byte in `set`, batched three per load via `std.bytes.mask64_3`.
#[inline]
pub(crate) fn mask64_set(data: &[u8], at: u64, set: &[u8]) -> u64 {
assert!(at <= data.len() as u64 && data.len() as u64 - at >= 64);
let mut m: u64 = 0;
let mut k: u64 = 0;
while k + 3 <= set.len() as u64 {
m = m | rt::bytes::mask64_3(data, at, set[k as usize], set[(k + 1) as usize], set[(k + 2) as usize]);
k = k + 3;
}
if k + 2 <= set.len() as u64 {
m = m | rt::bytes::mask64_2(data, at, set[k as usize], set[(k + 1) as usize]);
} else if k < set.len() as u64 {
m = m | rt::bytes::mask64(data, at, set[k as usize]);
}
m
}

/// Broadcast SWAR constants for testing ASCII membership of `(lane | fm)` in `[lo, lo + span]`.
#[derive(Clone, Copy, Debug)]
pub struct SwarRange {
pub below: u64,
pub above: u64,
pub fm: u64,
}

#[inline]
pub(crate) fn swar_range(lo: u8, span: u8, fold_m: u8) -> SwarRange {
let ones: u64 = 0x0101_0101_0101_0101;
SwarRange { below: 128u64.wrapping_sub(lo as u64).wrapping_mul(ones), above: 127u64.wrapping_sub((lo as u64).wrapping_add(span as u64)).wrapping_mul(ones), fm: (fold_m as u64).wrapping_mul(ones) }
}

/// Per-lane high bit set where ASCII `(lane | r.fm)` lies in `[lo, lo + span]`; masks off `>= 128`.
#[inline]
pub(crate) fn swar_in_range(w: u64, r: SwarRange) -> u64 {
let low: u64 = (w | r.fm) & 0x7f7f_7f7f_7f7f_7f7f;
low.wrapping_add(r.below) & !low.wrapping_add(r.above) & !w & 0x8080_8080_8080_8080
}

pub(crate) fn block_range_one(a: &[u8], lo: u8, span: u8) -> bool {
let mut any: u8 = 0;
for i in 0..a.len() as u64 {
any = any | (if a[i as usize].wrapping_sub(lo) <= span {
1
} else {
0
});
}
any != 0
}

pub(crate) fn block_range_pair(a: &[u8], b: &[u8], lo0: u8, span0: u8, lo1: u8, span1: u8) -> bool {
let mut any: u8 = 0;
for i in 0..a.len() as u64 {
any = any | ((if a[i as usize].wrapping_sub(lo0) <= span0 {
1
} else {
0
}) & (if b[i as usize].wrapping_sub(lo1) <= span1 {
1
} else {
0
}));
}
any != 0
}

pub(crate) fn block_range_pair_fold(a: &[u8], b: &[u8], lo0: u8, span0: u8, fm0: u8, lo1: u8, span1: u8, fm1: u8) -> bool {
let mut any: u8 = 0;
for i in 0..a.len() as u64 {
any = any | ((if (a[i as usize] | fm0).wrapping_sub(lo0) <= span0 {
1
} else {
0
}) & (if (b[i as usize] | fm1).wrapping_sub(lo1) <= span1 {
1
} else {
0
}));
}
any != 0
}

#[inline]
pub(crate) fn lane_set5(v: u8, a0: u8, a1: u8, a2: u8, a3: u8, a4: u8) -> u8 {
(if v == a0 {
1
} else {
0
}) | (if v == a1 {
1
} else {
0
}) | (if v == a2 {
1
} else {
0
}) | (if v == a3 {
1
} else {
0
}) | (if v == a4 {
1
} else {
0
})
}

/// 2-column in-register AVX2 probe: `<= 5` exact bytes at `a[i]` and `[lo, lo + span]` at `b[i]`.
pub(crate) fn block_set5_range(a: &[u8], b: &[u8], sa: [u8; 5], lo: u8, span: u8) -> bool {
let a0: u8 = sa[0];
let a1: u8 = sa[1];
let a2: u8 = sa[2];
let a3: u8 = sa[3];
let a4: u8 = sa[4];
let mut any: u8 = 0;
for i in 0..a.len() as u64 {
any = any | (lane_set5(a[i as usize], a0, a1, a2, a3, a4) & (if b[i as usize].wrapping_sub(lo) <= span {
1
} else {
0
}));
}
any != 0
}

/// 3-column twin of [[block_set5_range]] (9 broadcast constants total, spill-free on AVX2).
pub(crate) fn block_set5_range2(a: &[u8], b: &[u8], c: &[u8], sa: [u8; 5], lo1: u8, sp1: u8, lo2: u8, sp2: u8) -> bool {
let a0: u8 = sa[0];
let a1: u8 = sa[1];
let a2: u8 = sa[2];
let a3: u8 = sa[3];
let a4: u8 = sa[4];
let mut any: u8 = 0;
for i in 0..a.len() as u64 {
any = any | (lane_set5(a[i as usize], a0, a1, a2, a3, a4) & (if b[i as usize].wrapping_sub(lo1) <= sp1 {
1
} else {
0
}) & (if c[i as usize].wrapping_sub(lo2) <= sp2 {
1
} else {
0
}));
}
any != 0
}

/// 2-column in-register AVX2 probe for 6 (`six`) or 7..8 exact bytes at `a[i]` and `[lo..=lo+span]` at `b[i]`.
#[inline]
pub(crate) fn block_set_range_ex(a: &[u8], b: &[u8], sa: [u8; 8], lo: u8, span: u8, six: bool) -> bool {
let a0: u8 = sa[0];
let a1: u8 = sa[1];
let a2: u8 = sa[2];
let a3: u8 = sa[3];
let a4: u8 = sa[4];
let a5: u8 = sa[5];
let a6: u8 = sa[6];
let a7: u8 = sa[7];
let mut any: u8 = 0;
for i in 0..a.len() as u64 {
let v: u8 = a[i as usize];
let m6: u8 = lane_set5(v, a0, a1, a2, a3, a4) | (if v == a5 {
1
} else {
0
});
let m: u8 = if six {
m6
} else {
m6 | (if v == a6 {
1
} else {
0
}) | (if v == a7 {
1
} else {
0
})
};
any = any | (m & (if b[i as usize].wrapping_sub(lo) <= span {
1
} else {
0
}));
}
any != 0
}

#[inline]
pub(crate) fn lane_pair4(x: u8, y: u8, a0: u8, b0: u8, a1: u8, b1: u8, a2: u8, b2: u8, a3: u8, b3: u8) -> u8 {
((if x == a0 {
1
} else {
0
}) & (if y == b0 {
1
} else {
0
})) | ((if x == a1 {
1
} else {
0
}) & (if y == b1 {
1
} else {
0
})) | ((if x == a2 {
1
} else {
0
}) & (if y == b2 {
1
} else {
0
})) | ((if x == a3 {
1
} else {
0
}) & (if y == b3 {
1
} else {
0
}))
}

/// 2-column paired AVX2 probe for `<= 8` `(a[i] | fm0, b[i] | fm1)` pairs, specialized on `folded`.
#[inline]
pub(crate) fn block_pair8(a: &[u8], b: &[u8], pa: [u8; 8], pb: [u8; 8], fm0: u8, fm1: u8, folded: bool) -> bool {
let a0: u8 = pa[0];
let a1: u8 = pa[1];
let a2: u8 = pa[2];
let a3: u8 = pa[3];
let a4: u8 = pa[4];
let a5: u8 = pa[5];
let a6: u8 = pa[6];
let a7: u8 = pa[7];
let b0: u8 = pb[0];
let b1: u8 = pb[1];
let b2: u8 = pb[2];
let b3: u8 = pb[3];
let b4: u8 = pb[4];
let b5: u8 = pb[5];
let b6: u8 = pb[6];
let b7: u8 = pb[7];
let mut any: u8 = 0;
for i in 0..a.len() as u64 {
let x: u8 = if folded {
a[i as usize] | fm0
} else {
a[i as usize]
};
let y: u8 = if folded {
b[i as usize] | fm1
} else {
b[i as usize]
};
any = any | lane_pair4(x, y, a0, b0, a1, b1, a2, b2, a3, b3) | lane_pair4(x, y, a4, b4, a5, b5, a6, b6, a7, b7);
}
any != 0
}

#[inline]
pub(crate) fn lane_trip4(x: u8, y: u8, z: u8, a0: u8, b0: u8, c0: u8, a1: u8, b1: u8, c1: u8, a2: u8, b2: u8, c2: u8, a3: u8, b3: u8, c3: u8) -> u8 {
((if x == a0 {
1
} else {
0
}) & (if y == b0 {
1
} else {
0
}) & (if z == c0 {
1
} else {
0
})) | ((if x == a1 {
1
} else {
0
}) & (if y == b1 {
1
} else {
0
}) & (if z == c1 {
1
} else {
0
})) | ((if x == a2 {
1
} else {
0
}) & (if y == b2 {
1
} else {
0
}) & (if z == c2 {
1
} else {
0
})) | ((if x == a3 {
1
} else {
0
}) & (if y == b3 {
1
} else {
0
}) & (if z == c3 {
1
} else {
0
}))
}

/// 3-column paired AVX2 probe for `<= 8` `(a[i] | fm, b[i] | fm, c[i] | fm)` triples.
pub(crate) fn block_trip8(a: &[u8], b: &[u8], c: &[u8], pa: [u8; 8], pb: [u8; 8], pc: [u8; 8], fm: u8) -> bool {
let mut any: u8 = 0;
for i in 0..a.len() as u64 {
let x: u8 = a[i as usize] | fm;
let y: u8 = b[i as usize] | fm;
let z: u8 = c[i as usize] | fm;
any = any | lane_trip4(x, y, z, pa[0], pb[0], pc[0], pa[1], pb[1], pc[1], pa[2], pb[2], pc[2], pa[3], pb[3], pc[3]) | lane_trip4(x, y, z, pa[4], pb[4], pc[4], pa[5], pb[5], pc[5], pa[6], pb[6], pc[6], pa[7], pb[7], pc[7]);
}
any != 0
}

/// Precomputed probe pair for exact or ASCII case-folded single-literal searches.
#[derive(Clone, Copy, Debug)]
pub struct LitScanProbe {
pub has_pair: bool,
pub k1: u64,
pub k2: u64,
pub c1: u8,
pub m1: u8,
pub c2: u8,
pub m2: u8,
}

pub(crate) fn make_lit_probe(needle: &[u8], fold: bool) -> LitScanProbe {
if needle.is_empty() {
return LitScanProbe { has_pair: false, k1: 0, k2: 0, c1: 0, m1: 0, c2: 0, m2: 0 };
}
if fold {
if needle.len() >= 2 {
if let Some(pr) = lit_probe_fold(needle) {
let c1: u8 = needle[pr.first as usize].to_ascii_lowercase();
let c2: u8 = needle[pr.second as usize].to_ascii_lowercase();
return LitScanProbe { has_pair: true, k1: pr.first, k2: pr.second, c1, m1: fold_mask(c1), c2, m2: fold_mask(c2) };
}
}
let first: u8 = needle[0].to_ascii_lowercase();
return LitScanProbe { has_pair: false, k1: 0, k2: 0, c1: first, m1: fold_mask(first), c2: unfold_byte(first), m2: 0 };
}
if needle.len() >= 2 {
let (k1, k2) = rt::bytes::find_pair_offsets(needle);
return LitScanProbe { has_pair: true, k1, k2, c1: needle[k1 as usize], m1: 0, c2: needle[k2 as usize], m2: 0 };
}
LitScanProbe { has_pair: false, k1: 0, k2: 0, c1: needle[0], m1: 0, c2: needle[0], m2: 0 }
}

pub(crate) fn verify_exact_pair128(data: &[u8], base: u64, needle: &[u8], m0: u32, m1: u32, m2: u32, m3: u32) -> u64 {
let mut lo: u64 = m0 as u64 | ((m1 as u64) << 32);
while lo != 0 {
let cand: u64 = base + lo.trailing_zeros() as u64;
if lit_holds(data, cand, needle) {
return cand;
}
lo = rt::u64_::clear_lowest(lo);
}
let mut hi: u64 = m2 as u64 | ((m3 as u64) << 32);
while hi != 0 {
let cand: u64 = base + 64 + hi.trailing_zeros() as u64;
if lit_holds(data, cand, needle) {
return cand;
}
hi = rt::u64_::clear_lowest(hi);
}
data.len() as u64
}

/// First exact `needle` (`needle.len >= 2`) in `data[from..to]` using precomputed `(k1, k2)` pair.
pub(crate) fn find_exact_pair(data: &[u8], from: u64, to: u64, needle: &[u8], pr: &mut LitScanProbe) -> u64 {
let m: u64 = needle.len() as u64;
if m < 2 || from >= to || to > data.len() as u64 || to.wrapping_sub(from) < m {
return to;
}
let starts: u64 = to.wrapping_sub(from).wrapping_sub(m).wrapping_add(1);
let mut a = &data[from.wrapping_add(pr.k1) as usize..from.wrapping_add(pr.k1).wrapping_add(starts) as usize];
let mut b = &data[from.wrapping_add(pr.k2) as usize..from.wrapping_add(pr.k2).wrapping_add(starts) as usize];
let mut at: u64 = 0;
if a.len() as u64 == starts && b.len() as u64 == starts {
let mut vc1: U8x32 = U8x32::splat(pr.c1);
let mut vc2: U8x32 = U8x32::splat(pr.c2);
if starts >= 128 {
let limit128: u64 = starts.wrapping_sub(128);
let mut fp: u64 = 0;
let mut reprobes: u8 = 0;
while at <= limit128 {
let w2_: &[_; 128] = rt::window(a, at);
let w3_: &[_; 128] = rt::window(b, at);
let h0: M8x32 = U8x32::load(w2_, 0).eq(vc1) & U8x32::load(w3_, 0).eq(vc2);
let h1: M8x32 = U8x32::load(w2_, 32).eq(vc1) & U8x32::load(w3_, 32).eq(vc2);
let h2: M8x32 = U8x32::load(w2_, 64).eq(vc1) & U8x32::load(w3_, 64).eq(vc2);
let h3: M8x32 = U8x32::load(w2_, 96).eq(vc1) & U8x32::load(w3_, 96).eq(vc2);
if ((h0 | h1) | (h2 | h3)).any() {
let m0: u32 = h0.bitmask();
let m1: u32 = h1.bitmask();
let m2: u32 = h2.bitmask();
let m3: u32 = h3.bitmask();
let hit: u64 = verify_exact_pair128(data, from.wrapping_add(at), needle, m0, m1, m2, m3);
if hit < data.len() as u64 {
return hit;
}
fp = fp.wrapping_add(1);
if m >= 3 && ((reprobes == 0 && fp >= 16) || (reprobes == 1 && fp >= 64)) {
let lo: u64 = m0 as u64 | ((m1 as u64) << 32u64);
let cand: u64 = from.wrapping_add(at).wrapping_add((if lo != 0 {
lo.trailing_zeros() as u64
} else {
64u64.wrapping_add((m2 as u64 | ((m3 as u64) << 32u64)).trailing_zeros() as u64)
}));
let mut mm: u64 = m;
while mm > 0 {
mm = mm.wrapping_sub(1);
if mm != pr.k1 && mm != pr.k2 && data[cand.wrapping_add(mm) as usize] != needle[mm as usize] {
if reprobes == 0 {
pr.k2 = mm;
pr.c2 = needle[mm as usize];
b = &data[from.wrapping_add(mm) as usize..from.wrapping_add(mm).wrapping_add(starts) as usize];
vc2 = U8x32::splat(pr.c2);
} else {
pr.k1 = mm;
pr.c1 = needle[mm as usize];
a = &data[from.wrapping_add(mm) as usize..from.wrapping_add(mm).wrapping_add(starts) as usize];
vc1 = U8x32::splat(pr.c1);
}
break;
}
}
reprobes = reprobes.wrapping_add(1);
}
}
at = at.wrapping_add(128);
}
}
while starts.wrapping_sub(at) >= 32 {
let mut pm: u64 = (U8x32::load(a, at as usize).eq(vc1) & U8x32::load(b, at as usize).eq(vc2)).bitmask() as u64;
while pm != 0 {
let cand: u64 = from.wrapping_add(at).wrapping_add(pm.trailing_zeros() as u64);
if lit_holds(data, cand, needle) {
return cand;
}
pm = pm & pm.wrapping_sub(1);
}
at = at.wrapping_add(32);
}
while at < starts {
if a[at as usize] == pr.c1 && b[at as usize] == pr.c2 && lit_holds(data, from.wrapping_add(at), needle) {
return from.wrapping_add(at);
}
at = at.wrapping_add(1);
}
}
to
}

/// Pure call-free 256-byte/iter AVX2 single-byte finder: keeps `vc` permanently in a `%ymm`
/// register with zero stack reloads and half the memory loads of 2-byte pair scanning.
pub(crate) fn next_byte_hit256(a: &[u8], from: u64, c: u8) -> u64 {
let n: u64 = a.len() as u64;
let mut at: u64 = from;
let vc: U8x32 = U8x32::splat(c);
if n >= 256 && at <= n.wrapping_sub(256) {
let limit256: u64 = n.wrapping_sub(256);
while at <= limit256 {
let w4_: &[_; 256] = rt::window(a, at);
let h0: M8x32 = U8x32::load(w4_, 0).eq(vc);
let h1: M8x32 = U8x32::load(w4_, 32).eq(vc);
let h2: M8x32 = U8x32::load(w4_, 64).eq(vc);
let h3: M8x32 = U8x32::load(w4_, 96).eq(vc);
let h4: M8x32 = U8x32::load(w4_, 128).eq(vc);
let h5: M8x32 = U8x32::load(w4_, 160).eq(vc);
let h6: M8x32 = U8x32::load(w4_, 192).eq(vc);
let h7: M8x32 = U8x32::load(w4_, 224).eq(vc);
let u0: M8x32 = (h0 | h1) | (h2 | h3);
let u1: M8x32 = (h4 | h5) | (h6 | h7);
if (u0 | u1).any() {
let lo0: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32);
if lo0 != 0 {
return at.wrapping_add(lo0.trailing_zeros() as u64);
}
let lo1: u64 = h2.bitmask() as u64 | ((h3.bitmask() as u64) << 32);
if lo1 != 0 {
return at.wrapping_add(64).wrapping_add(lo1.trailing_zeros() as u64);
}
let hi0: u64 = h4.bitmask() as u64 | ((h5.bitmask() as u64) << 32);
if hi0 != 0 {
return at.wrapping_add(128).wrapping_add(hi0.trailing_zeros() as u64);
}
let hi1: u64 = h6.bitmask() as u64 | ((h7.bitmask() as u64) << 32);
return at.wrapping_add(192).wrapping_add(hi1.trailing_zeros() as u64);
}
at = at.wrapping_add(256);
}
}
while n.wrapping_sub(at) >= 32 {
let pm: u32 = U8x32::load(a, at as usize).eq(vc).bitmask();
if pm != 0 {
return at.wrapping_add((pm as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
while at < n {
if a[at as usize] == c {
return at;
}
at = at.wrapping_add(1);
}
n
}

/// Pure call-free 64-byte/iter AVX2 pair finder: keeps both `%ymm` splats in registers with
/// zero stack reloads across the hot loop. The narrower block returns earlier on dense line
/// matches while still scanning long sparse runs two vectors at a time.
#[inline]
pub(crate) fn next_pair_hit128(a: &[u8], b: &[u8], from: u64, c1: u8, c2: u8) -> u64 {
let n: u64 = a.len() as u64;
if b.len() as u64 != n || from >= n {
return n;
}
let mut at: u64 = from;
let vc1: U8x32 = U8x32::splat(c1);
let vc2: U8x32 = U8x32::splat(c2);
if n >= 64 && at <= n.wrapping_sub(64) {
let limit64: u64 = n.wrapping_sub(64);
while at <= limit64 {
let w5_: &[_; 64] = rt::window(a, at);
let w6_: &[_; 64] = rt::window(b, at);
let h0: M8x32 = U8x32::load(w5_, 0).eq(vc1) & U8x32::load(w6_, 0).eq(vc2);
let h1: M8x32 = U8x32::load(w5_, 32).eq(vc1) & U8x32::load(w6_, 32).eq(vc2);
if (h0 | h1).any() {
let lo: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32);
return at.wrapping_add(lo.trailing_zeros() as u64);
}
at = at.wrapping_add(64);
}
}
while n.wrapping_sub(at) >= 32 {
let pm: u32 = (U8x32::load(a, at as usize).eq(vc1) & U8x32::load(b, at as usize).eq(vc2)).bitmask();
if pm != 0 {
return at.wrapping_add((pm as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
while at < n {
if a[at as usize] == c1 && b[at as usize] == c2 {
return at;
}
at = at.wrapping_add(1);
}
n
}

/// First exact `needle` in `data[from..to]`: on ranges with `starts >= 256` and a rare primary
/// probe byte (`BYTE_FREQ[c1] <= 64`), scans single-load 256B/iter AVX2 (`next_byte_hit256`) and
/// falls back to `find_exact_pair` once false positives exceed 1 per 2 KiB.
pub(crate) fn find_exact_adaptive(data: &[u8], from: u64, to: u64, needle: &[u8], pr: &mut LitScanProbe) -> u64 {
let m: u64 = needle.len() as u64;
if m < 2 || from >= to || to > data.len() as u64 || to.wrapping_sub(from) < m {
return to;
}
let starts: u64 = to.wrapping_sub(from).wrapping_sub(m).wrapping_add(1);
if starts >= 256 && (heme_regex::BYTE_FREQ[pr.c1 as u64 as usize] as u64) <= 64 {
let a = &data[from.wrapping_add(pr.k1) as usize..from.wrapping_add(pr.k1).wrapping_add(starts) as usize];
if a.len() as u64 == starts {
let mut at: u64 = 0;
let mut false_pos: u64 = 0;
while at < starts {
let hit: u64 = next_byte_hit256(a, at, pr.c1);
if hit >= starts {
return to;
}
if lit_holds(data, from.wrapping_add(hit), needle) {
return from.wrapping_add(hit);
}
false_pos = false_pos.wrapping_add(1);
at = hit.wrapping_add(1);
if at < false_pos.wrapping_mul(2048) {
return find_exact_pair(data, from.wrapping_add(at), to, needle, pr);
}
}
return to;
}
}
find_exact_pair(data, from, to, needle, pr)
}

/// Whole-chunk adaptive exact literal driver: on slices >= 256 bytes, starts with single-load
/// 256B/iter rarest-byte AVX2 (`next_byte_hit256`) and falls through to spill-free 2-byte pair
/// scanning (`next_pair_hit128`) once false positives exceed 1 per 2 KiB. Sparse runs keep the
/// pure no-hit vector loops; after a hit an active block bitmask cursor masks off lanes below the
/// current offset instead of reloading overlapping vectors per hit.
pub fn drive_exact_pair_plan<S: MatchSink>(data: &[u8], needle: &[u8], pr: LitScanProbe, flags: MatchFlags, limit: Option<u64>, sink: &mut S) {
let m: u64 = needle.len() as u64;
if (data.len() as u64) < m {
return;
}
let starts: u64 = (data.len() as u64).wrapping_sub(m).wrapping_add(1);
let a = &data[pr.k1 as usize..pr.k1.wrapping_add(starts) as usize];
let b = &data[pr.k2 as usize..pr.k2.wrapping_add(starts) as usize];
let mut lp: LitScanProbe = pr;
let mut at: u64 = 0;
if a.len() as u64 == starts && b.len() as u64 == starts {
if starts >= 256 {
let c1_rare: bool = (heme_regex::BYTE_FREQ[pr.c1 as usize] as u64) <= 64;
if c1_rare {
let mut false_pos: u64 = 0;
while at < starts {
let hit: u64 = next_byte_hit256(a, at, pr.c1);
if hit >= starts {
return;
}
if lit_holds(data, hit, needle) {
if flags.word && !word_ok(data, hit, hit.wrapping_add(m)) {
false_pos = false_pos.wrapping_add(1);
at = hit.wrapping_add(1);
if false_pos >= 1 && at < false_pos.wrapping_mul(2048) {
break;
}
} else {
at = sink.on_span(data, hit, hit.wrapping_add(m), flags.spans, limit);
}
} else {
false_pos = false_pos.wrapping_add(1);
at = hit.wrapping_add(1);
if false_pos >= 1 && at < false_pos.wrapping_mul(2048) {
break;
}
}
}
}
if at < starts && pr.c2 != pr.c1 && (heme_regex::BYTE_FREQ[pr.c2 as usize] as u64) <= 64 {
let mut fp2: u64 = 0;
let base2: u64 = at;
while at < starts {
let hit: u64 = next_byte_hit256(b, at, pr.c2);
if hit >= starts {
return;
}
if lit_holds(data, hit, needle) {
if flags.word && !word_ok(data, hit, hit.wrapping_add(m)) {
fp2 = fp2.wrapping_add(1);
at = hit.wrapping_add(1);
if fp2 >= 1 && at.wrapping_sub(base2) < fp2.wrapping_mul(2048) {
break;
}
} else {
at = sink.on_span(data, hit, hit.wrapping_add(m), flags.spans, limit);
}
} else {
fp2 = fp2.wrapping_add(1);
at = hit.wrapping_add(1);
if fp2 >= 1 && at.wrapping_sub(base2) < fp2.wrapping_mul(2048) {
break;
}
}
}
}
}
while at < starts {
let hit: u64 = next_pair_hit128(a, b, at, pr.c1, pr.c2);
if hit >= starts {
return;
}
if lit_holds(data, hit, needle) {
if flags.word && !word_ok(data, hit, hit.wrapping_add(m)) {
at = hit.wrapping_add(1);
} else {
at = sink.on_span(data, hit, hit.wrapping_add(m), flags.spans, limit);
}
} else {
at = hit.wrapping_add(1);
}
}
return;
}
while at < starts {
let hit: u64 = find_exact_pair(data, at, data.len() as u64, needle, &mut lp);
if hit >= data.len() as u64 {
break;
}
if flags.word && !word_ok(data, hit, hit.wrapping_add(m)) {
at = hit.wrapping_add(1);
continue;
}
at = sink.on_span(data, hit, hit.wrapping_add(m), flags.spans, limit);
}
}
