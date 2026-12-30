//! `pkg/regex/prefilter.blood`.
use crate::*;

/// How common each byte is in ordinary text, in one part in 10,000: measured over English prose,
/// source code, and JSON logs, clamped so rare bytes stay distinguishable. Shared with callers
/// such as `bgrep` so byte frequency lives in one place.
pub const BYTE_FREQ: [u16; 256] = [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 114, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1175, 3, 640, 6, 2, 2, 7, 6, 61, 61, 30, 5, 255, 101, 155, 78, 163, 128, 151, 84, 89, 74, 107, 62, 66, 62, 253, 15, 10, 36, 18, 10, 2, 13, 16, 15, 10, 16, 21, 5, 4, 22, 1, 4, 10, 8, 23, 28, 11, 1, 14, 22, 31, 7, 8, 5, 1, 1, 15, 15, 5, 15, 1, 69, 141, 399, 124, 228, 240, 660, 116, 101, 150, 278, 8, 45, 256, 144, 277, 320, 172, 16, 325, 481, 490, 177, 89, 68, 26, 75, 4, 50, 24, 50, 1, 1, 2, 1, 1, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 4, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1];

/// An ASCII byte-membership mask: bits `0..63` in `lo`, `64..127` in `hi`, and `wide` when any
/// UTF-8 byte `>= 128` is permitted.
#[derive(Clone, Copy, Debug)]
pub struct ByteMask {
pub(crate) lo: u64,
pub(crate) hi: u64,
pub(crate) wide: bool,
}

impl ByteMask {
/// Whether `b` is allowed by `m`.
#[inline]
pub fn allows(self, b: u8) -> bool {
if b < 64 {
((self.lo >> b as u64) & 1) != 0
} else if b < 128 {
((self.hi >> (b - 64) as u64) & 1) != 0
} else {
self.wide
}
}
}

/// One ASCII byte required inside every match. When `fold` is true, `b` is lowercase `'a'..'z'`
/// and `(x | 32u8) == b` matches exactly `{b, b - 32u8}` across all 256 byte values. `prev` and
/// `next` over-approximate the adjacent bytes when `min_before > 0` and `min_after > 0`.
#[derive(Clone, Copy, Debug)]
pub struct ReqByte {
pub b: u8,
pub fold: bool,
pub min_before: u64,
pub min_after: u64,
pub prev: ByteMask,
pub next: ByteMask,
}

/// A sound required-byte prefilter for an unanchored or anchored line search.
#[derive(Clone, Copy, Debug)]
pub enum Prefilter {
None,
/// One required byte, plus an optional second required byte guaranteed to sit at least
/// `after_gap` bytes later in the same match.
Byte { anchor: ReqByte, has_after: bool, after_b: u8, after_fold: bool, after_gap: u64 },
/// Two required bytes separated by an exact fixed distance `gap` (`1..=64`).
Pair { first: ReqByte, b2: u8, fold2: bool, gap: u64, min_after2: u64, prev2: ByteMask, next2: ByteMask },
}

pub(crate) const MASK_EMPTY: ByteMask = ByteMask { lo: 0, hi: 0, wide: false };

pub(crate) const MASK_ANY: ByteMask = ByteMask { lo: u64::MAX, hi: u64::MAX, wide: true };

pub(crate) const PREFILTER_MAX_REQS: u64 = 64;

pub(crate) const PREFILTER_MAX_GAP: u64 = 64;

pub(crate) const PREFILTER_MAX_UNROLL: u64 = 8;

/// Byte-length bounds of one AST node; `max == std.u64.MAX` means unbounded, `dead` marks an
/// impossible empty character set so extraction conservatively returns `Prefilter.None`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ByteBounds {
pub(crate) min: u64,
pub(crate) max: u64,
pub(crate) dead: bool,
}

/// Over-approximation of a node's leading or trailing byte; `ne` is true only when every match
/// of the node consumes at least one byte.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EdgeMask {
pub(crate) mask: ByteMask,
pub(crate) ne: bool,
}

/// One exact or ASCII-folded required byte recorded during the left-to-right AST walk.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ReqEntry {
pub(crate) b: u8,
pub(crate) fold: bool,
pub(crate) seg: u64,
pub(crate) seg_off: u64,
pub(crate) min_before: u64,
pub(crate) max_before: u64,
pub(crate) min_after: u64,
pub(crate) prev: ByteMask,
pub(crate) next: ByteMask,
pub(crate) before: ByteMask,
}

/// Running position state during [[pf_collect]].
#[derive(Clone, Debug)]
pub(crate) struct WalkState {
pub(crate) seg: u64,
pub(crate) seg_off: u64,
pub(crate) min_before: u64,
pub(crate) max_before: u64,
pub(crate) seen_mask: ByteMask,
pub(crate) reqs: Vec<ReqEntry>,
pub(crate) dead: bool,
pub(crate) raw_ill: bool,
}

/// Both scans borrow the literal stored once on `PikeProg`. Only the small skip descriptor
/// travels by value.
#[derive(Clone, Copy, Debug)]
pub(crate) enum LeadSkip {
None,
Exact { full: bool, o1: u64, c1: u8, o2: u64, c2: u8 },
Fold { full: bool, o1: u64, c1: u8, m1: u8, o2: u64, c2: u8, m2: u8, fmask: u64 },
Byte3 { a: u8, b: u8, c: u8 },
}

#[derive(Clone, Debug)]
pub(crate) struct LeadExtract {
pub(crate) lead: LeadSkip,
pub(crate) lit: Str,
}

/// An ASCII lead can use memchr/memmem directly for its exact part. A folded
/// lead uses two probes and verifies the per-byte mask before reporting a hit.
pub(crate) fn extract_lead(parsed: &Parsed, wrap_word: bool) -> LeadExtract {
let a = literal_prefix(&parsed.parts, &parsed.sets, parsed.root, 0, LiteralUse::Lead);
let can_full = !a.extra && !wrap_word && !parsed.anchored && !parsed.mixed_anchor && !parsed.has_multiline;
let bytes = &a.bytes[..];
let mut exact: u64 = 0;
while exact < bytes.len() as u64 && ((a.fmask >> exact) & 1) == 0 {
exact += 1;
}
if exact >= 2 || (can_full && exact == 1 && bytes.len() == 1) {
let ex = &bytes[..exact as usize];
let probes = literal_probes(ex, 0, LiteralUse::Lead);
return LeadExtract { lead: LeadSkip::Exact { full: can_full && exact == bytes.len() as u64, o1: probes.o1, c1: probes.c1, o2: probes.o2, c2: probes.c2 }, lit: rt::text::from_utf8_lossy(ex) };
}
if a.fmask != 0 && !bytes.is_empty() {
let probes = literal_probes(bytes, a.fmask, LiteralUse::Lead);
return LeadExtract { lead: LeadSkip::Fold { full: can_full, o1: probes.o1, c1: probes.c1, m1: probes.m1, o2: probes.o2, c2: probes.c2, m2: probes.m2, fmask: a.fmask }, lit: rt::text::from_utf8_lossy(bytes) };
}
if let SkipKind::Byte3 { a: upper, b, c } = a.twin {
return LeadExtract { lead: LeadSkip::Byte3 { a: upper, b, c }, lit: Str::new() };
}
LeadExtract { lead: LeadSkip::None, lit: Str::new() }
}

/// Exact ASCII per-byte folded equality against `lit` (lowercase where `fmask` bit is 1).
#[inline]
pub(crate) fn eq_fold_lit(d: &[u8], at: u64, lit: &[u8], fmask: u64) -> bool {
assert!(at <= d.len() as u64 && (d.len() as u64).wrapping_sub(at) >= lit.len() as u64);
let mut k: u64 = 0;
while k < lit.len() as u64 {
let mk: u8 = if ((fmask >> (k & 63)) & 1) != 0 {
32
} else {
0
};
if (d[at.wrapping_add(k) as usize] | mk) != lit[k as usize] {
return false;
}
k = k.wrapping_add(1);
}
true
}

#[cold]
pub(crate) fn fold_first_in_mask(d: &[u8], lit: &[u8], fmask: u64, base: u64, mask_in: u64) -> u64 {
assert!(base <= d.len() as u64 && lit.len() >= 2);
let n: u64 = lit.len() as u64;
let mut mask: u64 = mask_in;
while mask != 0 {
let cand: u64 = base.wrapping_add(mask.trailing_zeros() as u64);
if cand <= (d.len() as u64).wrapping_sub(n) && eq_fold_lit(d, cand, lit, fmask) {
return cand;
}
mask = rt::u64_::clear_lowest(mask);
}
d.len() as u64
}

/// Earliest offset `>= from` in `d` matching folded ASCII `lit`, or `d.len`.
pub(crate) fn lead_fold_next(d: &[u8], from: u64, lit: &[u8], o1: u64, c1: u8, m1: u8, o2: u64, c2: u8, m2: u8, fmask: u64) -> u64 {
assert!(from <= d.len() as u64);
let n: u64 = lit.len() as u64;
if n == 0 {
return from;
}
if (d.len() as u64).wrapping_sub(from) < n {
return d.len() as u64;
}
if n == 1 {
return pf_scan_byte(d, from, d.len() as u64, c1, m1 != 0);
}
let starts: u64 = (d.len() as u64).wrapping_sub(from).wrapping_sub(n).wrapping_add(1);
let mut at: u64 = 0;
if starts >= 64 && o1 < n && o2 < n {
let a = &d[from.wrapping_add(o1) as usize..from.wrapping_add(o1).wrapping_add(starts) as usize];
let b = &d[from.wrapping_add(o2) as usize..from.wrapping_add(o2).wrapping_add(starts) as usize];
if a.len() as u64 == starts && b.len() as u64 == starts {
let vm1: U8x32 = U8x32::splat(m1);
let vc1: U8x32 = U8x32::splat(c1);
let vm2: U8x32 = U8x32::splat(m2);
let vc2: U8x32 = U8x32::splat(c2);
if starts >= 128 {
let lim128: u64 = starts.wrapping_sub(128);
while at <= lim128 {
let w0_: &[_; 128] = rt::window(a, at);
let w1_: &[_; 128] = rt::window(b, at);
let h0: M8x32 = (U8x32::load(w0_, 0) | vm1).eq(vc1) & (U8x32::load(w1_, 0) | vm2).eq(vc2);
let h1: M8x32 = (U8x32::load(w0_, 32) | vm1).eq(vc1) & (U8x32::load(w1_, 32) | vm2).eq(vc2);
let h2: M8x32 = (U8x32::load(w0_, 64) | vm1).eq(vc1) & (U8x32::load(w1_, 64) | vm2).eq(vc2);
let h3: M8x32 = (U8x32::load(w0_, 96) | vm1).eq(vc1) & (U8x32::load(w1_, 96) | vm2).eq(vc2);
if ((h0 | h1) | (h2 | h3)).any() {
let ma: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64);
if ma != 0 {
let hit: u64 = fold_first_in_mask(d, lit, fmask, from.wrapping_add(at), ma);
if hit < d.len() as u64 {
return hit;
}
}
let mb: u64 = h2.bitmask() as u64 | ((h3.bitmask() as u64) << 32u64);
if mb != 0 {
let hit: u64 = fold_first_in_mask(d, lit, fmask, from.wrapping_add(at).wrapping_add(64), mb);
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
let w2_: &[_; 64] = rt::window(a, at);
let w3_: &[_; 64] = rt::window(b, at);
let h0: M8x32 = (U8x32::load(w2_, 0) | vm1).eq(vc1) & (U8x32::load(w3_, 0) | vm2).eq(vc2);
let h1: M8x32 = (U8x32::load(w2_, 32) | vm1).eq(vc1) & (U8x32::load(w3_, 32) | vm2).eq(vc2);
if (h0 | h1).any() {
let mask: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64);
let hit: u64 = fold_first_in_mask(d, lit, fmask, from.wrapping_add(at), mask);
if hit < d.len() as u64 {
return hit;
}
}
at = at.wrapping_add(64);
if at >= starts {
return d.len() as u64;
}
}
}
}
let last: u64 = (d.len() as u64).wrapping_sub(n).wrapping_add(o1).wrapping_add(1);
let mut scan: u64 = from.wrapping_add(at).wrapping_add(o1);
let f1: bool = m1 != 0;
while scan < last {
let hit: u64 = pf_scan_byte(d, scan, last, c1, f1);
if hit >= last {
return d.len() as u64;
}
let cand: u64 = hit.wrapping_sub(o1);
if (d[cand.wrapping_add(o2) as usize] | m2) == c2 && eq_fold_lit(d, cand, lit, fmask) {
return cand;
}
scan = hit.wrapping_add(1);
}
d.len() as u64
}

/// Earliest byte offset `>= from` in `d` where a match of `lead` can begin, or `d.len`.
pub(crate) fn lead_next(lead: LeadSkip, lit: &[u8], d: &[u8], from: u64) -> u64 {
assert!(from <= d.len() as u64);
match lead {
LeadSkip::None => from,
LeadSkip::Exact { o1, c1, o2, c2, .. } => if lit.len() >= 2 && d.len() as u64 - from >= 128 && o1 < lit.len() as u64 && o2 < lit.len() as u64 {
find_exact_rare_simd(d, from, lit, o1, c1, o2, c2)
} else {
rt::bytes::find(d, from, d.len() as u64, lit)
},
LeadSkip::Fold { full: _, o1, c1, m1, o2, c2, m2, fmask } => lead_fold_next(d, from, lit, o1, c1, m1, o2, c2, m2, fmask),
LeadSkip::Byte3 { a, b, c } => rt::bytes::find_byte3(d, from, d.len() as u64, a, b, c),
}
}

/// Earliest offset `>= from` where `d[p]` lies in ASCII `lo..=lo+span` (`lo + span <= 127`), or `d.len`.
pub(crate) fn skip_range(d: &[u8], from: u64, lo: u8, span: u8) -> u64 {
assert!(from <= d.len() as u64);
let mut at: u64 = from;
if (d.len() as u64).wrapping_sub(at) >= 64 {
let lim64: u64 = (d.len() as u64).wrapping_sub(64);
while at <= lim64 {
let w4_: &[_; 64] = rt::window(d, at);
let h0: M8x32 = (U8x32::load(w4_, 0) - U8x32::splat(lo)).le(U8x32::splat(span));
let h1: M8x32 = (U8x32::load(w4_, 32) - U8x32::splat(lo)).le(U8x32::splat(span));
if (h0 | h1).any() {
let m: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32);
return at.wrapping_add(m.trailing_zeros() as u64);
}
at = at.wrapping_add(64);
}
}
while (d.len() as u64).wrapping_sub(at) >= 32 {
let pm: u32 = (U8x32::load(d, at as usize) - U8x32::splat(lo)).le(U8x32::splat(span)).bitmask();
if pm != 0 {
return at.wrapping_add((pm as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
while at < d.len() as u64 {
if d[at as usize].wrapping_sub(lo) <= span {
return at;
}
at = at.wrapping_add(1);
}
d.len() as u64
}

/// Earliest offset `>= from` where `(d[p] | 32u8)` is `a`, `b`, or `c` (`a,b,c` in `'a'..'z'`), or `d.len`.
pub(crate) fn skip_fold3(d: &[u8], from: u64, a: u8, b: u8, c: u8) -> u64 {
assert!(from <= d.len() as u64);
let mut at: u64 = from;
if (d.len() as u64).wrapping_sub(at) >= 64 {
let lim64: u64 = (d.len() as u64).wrapping_sub(64);
while at <= lim64 {
let w5_: &[_; 64] = rt::window(d, at);
let v0: U8x32 = U8x32::load(w5_, 0) | U8x32::splat(32u8);
let v1: U8x32 = U8x32::load(w5_, 32) | U8x32::splat(32u8);
let h0: M8x32 = v0.eq(U8x32::splat(a)) | v0.eq(U8x32::splat(b)) | v0.eq(U8x32::splat(c));
let h1: M8x32 = v1.eq(U8x32::splat(a)) | v1.eq(U8x32::splat(b)) | v1.eq(U8x32::splat(c));
if (h0 | h1).any() {
let m: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32);
return at.wrapping_add(m.trailing_zeros() as u64);
}
at = at.wrapping_add(64);
}
}
while (d.len() as u64).wrapping_sub(at) >= 32 {
let v: U8x32 = U8x32::load(d, at as usize) | U8x32::splat(32u8);
let pm: u32 = (v.eq(U8x32::splat(a)) | v.eq(U8x32::splat(b)) | v.eq(U8x32::splat(c))).bitmask();
if pm != 0 {
return at.wrapping_add((pm as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
while at < d.len() as u64 {
let v: u8 = d[at as usize] | 32;
if v == a || v == b || v == c {
return at;
}
at = at.wrapping_add(1);
}
d.len() as u64
}

pub(crate) const PF_SWAR_LO: u64 = 0x0101_0101_0101_0101;

pub(crate) const PF_SWAR_HI: u64 = 0x8080_8080_8080_8080;

pub(crate) const PF_SWAR_CASE: u64 = 0x2020_2020_2020_2020;

/// Long-span (`>= 128` B) AVX2 byte scan kept out-of-line so callers stay compact.
pub(crate) fn pf_scan_byte_far(d: &[u8], from: u64, to: u64, b: u8, fold: bool) -> u64 {
assert!(from <= to && to <= d.len() as u64);
if fold {
return rt::bytes::find_byte2(d, from, to, b, b.wrapping_sub(32));
}
let mut at: u64 = from;
if to.wrapping_sub(at) >= 32 {
let pm: u32 = U8x32::load(d, at as usize).eq(U8x32::splat(b)).bitmask();
if pm != 0 {
return at.wrapping_add((pm as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
if to.wrapping_sub(at) >= 96 {
let w6_: &[_; 96] = rt::window(d, at);
let h0: M8x32 = U8x32::load(w6_, 0).eq(U8x32::splat(b));
let h1: M8x32 = U8x32::load(w6_, 32).eq(U8x32::splat(b));
let h2: M8x32 = U8x32::load(w6_, 64).eq(U8x32::splat(b));
if ((h0 | h1) | h2).any() {
let m0: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64);
if m0 != 0 {
return at.wrapping_add(m0.trailing_zeros() as u64);
}
let m1: u64 = h2.bitmask() as u64;
return at.wrapping_add(64).wrapping_add(m1.trailing_zeros() as u64);
}
at = at.wrapping_add(96);
}
if to.wrapping_sub(at) >= 128 {
let w7_: &[_; 128] = rt::window(d, at);
let h0: M8x32 = U8x32::load(w7_, 0).eq(U8x32::splat(b));
let h1: M8x32 = U8x32::load(w7_, 32).eq(U8x32::splat(b));
let h2: M8x32 = U8x32::load(w7_, 64).eq(U8x32::splat(b));
let h3: M8x32 = U8x32::load(w7_, 96).eq(U8x32::splat(b));
if ((h0 | h1) | (h2 | h3)).any() {
let m0: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64);
if m0 != 0 {
return at.wrapping_add(m0.trailing_zeros() as u64);
}
let m1: u64 = h2.bitmask() as u64 | ((h3.bitmask() as u64) << 32u64);
return at.wrapping_add(64).wrapping_add(m1.trailing_zeros() as u64);
}
at = at.wrapping_add(128);
}
rt::bytes::find_byte(d, at, to, b)
}

/// Fast single/ASCII-folded byte scan in `d[from..to]`: inline 8B SWAR for `< 128` bytes
/// (1 mask even when `fold == true` via `| 0x20`), AVX2 `pf_scan_byte_far` for longer spans.
#[inline]
pub(crate) fn pf_scan_byte(d: &[u8], from: u64, to: u64, b: u8, fold: bool) -> u64 {
assert!(from <= to && to <= d.len() as u64);
let mask: u8 = if fold {
32
} else {
0
};
if from >= to {
return to;
}
if (d[from as usize] | mask) == b {
return from;
}
let mut at: u64 = from.wrapping_add(1);
if to.wrapping_sub(at) >= 128 {
return pf_scan_byte_far(d, at, to, b, fold);
}
let pat: u64 = (b as u64).wrapping_mul(PF_SWAR_LO);
let cm: u64 = if fold {
PF_SWAR_CASE
} else {
0
};
while to.wrapping_sub(at) >= 8 {
let x: u64 = (load_u64_le(d, at) | cm) ^ pat;
let h: u64 = x.wrapping_sub(PF_SWAR_LO) & !x & PF_SWAR_HI;
if h != 0 {
return at.wrapping_add((h.trailing_zeros() as u64 >> 3));
}
at = at.wrapping_add(8);
}
while at < to {
if (d[at as usize] | mask) == b {
return at;
}
at = at.wrapping_add(1);
}
to
}

#[inline]
pub(crate) fn inner_pair_ctx_ok(d: &[u8], p: u64, gap: u64, min_before: u64, min_after2: u64, prev: ByteMask, next: ByteMask, prev2: ByteMask, next2: ByteMask) -> bool {
assert!(gap >= 1 && p >= min_before && gap <= d.len() as u64 && p < (d.len() as u64).wrapping_sub(gap) && min_after2 < (d.len() as u64).wrapping_sub(p).wrapping_sub(gap));
(min_before == 0 || prev.allows(d[p.wrapping_sub(1) as usize])) && next.allows(d[p.wrapping_add(1) as usize]) && prev2.allows(d[p.wrapping_add(gap).wrapping_sub(1) as usize]) && (min_after2 == 0 || next2.allows(d[p.wrapping_add(gap).wrapping_add(1) as usize]))
}

#[cold]
pub(crate) fn inner_pair_first_in_mask(d: &[u8], base: u64, end_p: u64, gap: u64, min_before: u64, min_after2: u64, prev: ByteMask, next: ByteMask, prev2: ByteMask, next2: ByteMask, mask_in: u64) -> u64 {
assert!(gap >= 1 && gap <= d.len() as u64 && min_after2 <= (d.len() as u64).wrapping_sub(gap) && end_p == (d.len() as u64).wrapping_sub(gap).wrapping_sub(min_after2) && base >= min_before && base <= end_p);
let mut mask: u64 = mask_in;
while mask != 0 {
let tz: u64 = mask.trailing_zeros() as u64;
if tz >= end_p.wrapping_sub(base) {
return d.len() as u64;
}
let p: u64 = base.wrapping_add(tz);
if inner_pair_ctx_ok(d, p, gap, min_before, min_after2, prev, next, prev2, next2) {
return p;
}
mask = rt::u64_::clear_lowest(mask);
}
d.len() as u64
}

/// Earliest offset `p` in `from + min_before .. d.len - gap - min_after2` satisfying a fixed-gap
/// `InnerSkip.Pair` anchor and its adjacent byte masks, or `d.len`.
/// Mirrors `lead_fold_next` with a 4×-unrolled 128 B/iter dual-probe `u8x32` loop (plus 64 B /
/// 32 B steps and a `pf_scan_byte` tail) so common primary bytes (e.g. `'h'` in Unicode
/// `(?i)sherlock`) never drop out of SIMD on every single-byte hit. Keep the `u8x32.load`
/// expressions inline (like `lead_fold_next`) so `prove` eliminates every inner-loop bounds check.
pub(crate) fn inner_pair_find(d: &[u8], from: u64, b1: u8, fold1: bool, b2: u8, fold2: bool, gap: u64, pick2: bool, min_before: u64, min_after2: u64, prev: ByteMask, next: ByteMask, prev2: ByteMask, next2: ByteMask) -> u64 {
assert!(from <= d.len() as u64);
let avail: u64 = (d.len() as u64).wrapping_sub(from);
if gap == 0 || min_before >= avail || avail.wrapping_sub(min_before) <= gap || avail.wrapping_sub(min_before).wrapping_sub(gap) <= min_after2 {
return d.len() as u64;
}
let start_p: u64 = from.wrapping_add(min_before);
let end_p: u64 = (d.len() as u64).wrapping_sub(gap).wrapping_sub(min_after2);
let starts: u64 = end_p.wrapping_sub(start_p);
let mut at: u64 = 0;
if starts >= 32 {
let a = &d[start_p as usize..end_p as usize];
let b = &d[start_p.wrapping_add(gap) as usize..end_p.wrapping_add(gap) as usize];
if a.len() as u64 == starts && b.len() as u64 == starts {
let vm1: U8x32 = U8x32::splat(if fold1 {
32
} else {
0
});
let vc1: U8x32 = U8x32::splat(b1);
let vm2: U8x32 = U8x32::splat(if fold2 {
32
} else {
0
});
let vc2: U8x32 = U8x32::splat(b2);
if starts >= 128 {
let lim128: u64 = starts.wrapping_sub(128);
while at <= lim128 {
let w8_: &[_; 128] = rt::window(a, at);
let w9_: &[_; 128] = rt::window(b, at);
let h0: M8x32 = (U8x32::load(w8_, 0) | vm1).eq(vc1) & (U8x32::load(w9_, 0) | vm2).eq(vc2);
let h1: M8x32 = (U8x32::load(w8_, 32) | vm1).eq(vc1) & (U8x32::load(w9_, 32) | vm2).eq(vc2);
let h2: M8x32 = (U8x32::load(w8_, 64) | vm1).eq(vc1) & (U8x32::load(w9_, 64) | vm2).eq(vc2);
let h3: M8x32 = (U8x32::load(w8_, 96) | vm1).eq(vc1) & (U8x32::load(w9_, 96) | vm2).eq(vc2);
if ((h0 | h1) | (h2 | h3)).any() {
let ma: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64);
if ma != 0 {
let hit: u64 = inner_pair_first_in_mask(d, start_p.wrapping_add(at), end_p, gap, min_before, min_after2, prev, next, prev2, next2, ma);
if hit < d.len() as u64 {
return hit;
}
}
let mb: u64 = h2.bitmask() as u64 | ((h3.bitmask() as u64) << 32u64);
if mb != 0 {
let hit: u64 = inner_pair_first_in_mask(d, start_p.wrapping_add(at).wrapping_add(64), end_p, gap, min_before, min_after2, prev, next, prev2, next2, mb);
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
let w10_: &[_; 64] = rt::window(a, at);
let w11_: &[_; 64] = rt::window(b, at);
let h0: M8x32 = (U8x32::load(w10_, 0) | vm1).eq(vc1) & (U8x32::load(w11_, 0) | vm2).eq(vc2);
let h1: M8x32 = (U8x32::load(w10_, 32) | vm1).eq(vc1) & (U8x32::load(w11_, 32) | vm2).eq(vc2);
if (h0 | h1).any() {
let mask: u64 = h0.bitmask() as u64 | ((h1.bitmask() as u64) << 32u64);
let hit: u64 = inner_pair_first_in_mask(d, start_p.wrapping_add(at), end_p, gap, min_before, min_after2, prev, next, prev2, next2, mask);
if hit < d.len() as u64 {
return hit;
}
}
at = at.wrapping_add(64);
if at >= starts {
return d.len() as u64;
}
}
if starts.wrapping_sub(at) >= 32 {
let pm: u32 = ((U8x32::load(a, at as usize) | vm1).eq(vc1) & (U8x32::load(b, at as usize) | vm2).eq(vc2)).bitmask();
if pm != 0 {
let hit: u64 = inner_pair_first_in_mask(d, start_p.wrapping_add(at), end_p, gap, min_before, min_after2, prev, next, prev2, next2, pm as u64);
if hit < d.len() as u64 {
return hit;
}
}
at = at.wrapping_add(32);
if at >= starts {
return d.len() as u64;
}
}
}
}
let sb: u8 = if pick2 {
b2
} else {
b1
};
let sf: bool = if pick2 {
fold2
} else {
fold1
};
let ob: u8 = if pick2 {
b1
} else {
b2
};
let om: u8 = if pick2 {
if fold1 {
32
} else {
0
}
} else {
if fold2 {
32
} else {
0
}
};
let soff: u64 = if pick2 {
gap
} else {
0
};
let ooff: u64 = if pick2 {
0
} else {
gap
};
let end_s: u64 = end_p.wrapping_add(soff);
let mut scan: u64 = start_p.wrapping_add(at).wrapping_add(soff);
while scan < end_s {
let hs: u64 = pf_scan_byte(d, scan, end_s, sb, sf);
if hs >= end_s {
return d.len() as u64;
}
let p: u64 = hs.wrapping_sub(soff);
if (d[p.wrapping_add(ooff) as usize] | om) == ob && inner_pair_ctx_ok(d, p, gap, min_before, min_after2, prev, next, prev2, next2) {
return p;
}
scan = hs.wrapping_add(1);
}
d.len() as u64
}

/// Earliest offset `>= from` matching an inner anchor (`d.len` if none).
pub(crate) fn inner_find_hit(inner: InnerSkip, d: &[u8], from: u64) -> u64 {
assert!(from <= d.len() as u64);
match inner {
InnerSkip::None => from,
InnerSkip::Byte { b, fold, min_before, min_after, prev, next, .. } => {
let avail: u64 = (d.len() as u64).wrapping_sub(from);
if min_before >= avail || avail.wrapping_sub(min_before) <= min_after {
return d.len() as u64;
}
let end_p: u64 = (d.len() as u64).wrapping_sub(min_after);
let mut scan: u64 = from.wrapping_add(min_before);
while scan < end_p {
let hit: u64 = pf_scan_byte(d, scan, end_p, b, fold);
if hit >= end_p {
return d.len() as u64;
}
if (min_before == 0 || prev.allows(d[hit.wrapping_sub(1) as usize])) && (min_after == 0 || next.allows(d[hit.wrapping_add(1) as usize])) {
return hit;
}
scan = hit.wrapping_add(1);
}
d.len() as u64
},
InnerSkip::Pair { b1, fold1, b2, fold2, gap, pick2, min_before, min_after2, prev, next, prev2, next2, .. } => {
inner_pair_find(d, from, b1, fold1, b2, fold2, gap, pick2, min_before, min_after2, prev, next, prev2, next2)
},
InnerSkip::Lit { bytes, len, fmask, o1, c1, m1, o2, c2, m2, min_before, min_after, .. } => {
let llen: u64 = len as u64;
let avail: u64 = (d.len() as u64).wrapping_sub(from);
if llen == 0 || llen > INNER_LIT_MAX || min_before >= avail || avail.wrapping_sub(min_before) < llen || avail.wrapping_sub(min_before).wrapping_sub(llen) < min_after {
return d.len() as u64;
}
let search_end: u64 = (d.len() as u64).wrapping_sub(min_after);
let sub = &d[..search_end as usize];
let start: u64 = from.wrapping_add(min_before);
let lit = &bytes[..llen as usize];
let hit: u64 = if fmask == 0 {
lead_next(LeadSkip::Exact { full: false, o1: o1 as u64, c1, o2: o2 as u64, c2 }, lit, sub, start)
} else {
lead_fold_next(sub, start, lit, o1 as u64, c1, m1, o2 as u64, c2, m2, fmask as u64)
};
if hit >= search_end {
d.len() as u64
} else {
hit
}
},
}
}

/// Last newline (`0x0a`) in `d[floor..hit]`, returning `nl + 1`, or `floor` when none.
/// Scans backward in 32-byte `u8x32` blocks (`leading_zeros` picks the last newline) and never
/// loads below `floor`.
#[inline]
pub(crate) fn rfind_nl_after(d: &[u8], floor: u64, hit: u64) -> u64 {
assert!(floor <= hit && hit <= d.len() as u64);
let mut p: u64 = hit;
while p.wrapping_sub(floor) >= 32 {
let base: u64 = p.wrapping_sub(32);
let pm: u32 = U8x32::load(d, base as usize).eq(U8x32::splat(10u8)).bitmask();
if pm != 0 {
return base.wrapping_add(32).wrapping_sub(pm.leading_zeros() as u32 as u64);
}
p = base;
}
while p > floor {
p = p.wrapping_sub(1);
if d[p as usize] == 10 {
return p.wrapping_add(1);
}
}
floor
}

/// Minimum bytes before `inner`'s anchor byte.
#[inline(always)]
pub(crate) fn inner_min_before(inner: InnerSkip) -> u64 {
match inner {
InnerSkip::None => 0,
InnerSkip::Byte { min_before, .. } => min_before,
InnerSkip::Pair { min_before, .. } | InnerSkip::Lit { min_before, .. } => min_before,
}
}

/// Back `floor` up to the start (at or after `from`) of an enclosing valid UTF-8 scalar when
/// `floor` lands on its continuation byte. Leaves boundaries and stray ill-formed bytes untouched.
#[inline]
pub(crate) fn align_utf8_floor(d: &[u8], from: u64, floor: u64) -> u64 {
assert!(from <= floor && floor <= d.len() as u64);
let mut p: u64 = floor;
let mut steps: u64 = 0;
while p > from && p < d.len() as u64 && (d[p as usize] & 192) == 128 && steps < 3 {
p = p.wrapping_sub(1);
steps = steps.wrapping_add(1);
}
if p < floor && match_utf8(d, p) > floor.wrapping_sub(p) {
p
} else {
floor
}
}

/// Safe match-start floor derived from `inner` hit `hit` when searching from `from`.
#[inline]
pub(crate) fn inner_start_floor(inner: InnerSkip, d: &[u8], from: u64, hit: u64) -> u64 {
assert!(from <= hit && hit <= d.len() as u64);
match inner {
InnerSkip::None => from,
InnerSkip::Byte { max_before, line_bound, before, use_before, .. } | InnerSkip::Pair { max_before, line_bound, before, use_before, .. } | InnerSkip::Lit { max_before, line_bound, before, use_before, .. } => {
let cap: u64 = if hit > max_before && hit.wrapping_sub(max_before) > from {
hit.wrapping_sub(max_before)
} else {
from
};
if use_before {
let mut p: u64 = hit;
while p > cap && before.allows(d[p.wrapping_sub(1) as usize]) {
p = p.wrapping_sub(1);
}
return if p > from && p < d.len() as u64 && (d[p as usize] & 192) == 128 {
align_utf8_floor(d, from, p)
} else {
p
};
}
if !line_bound {
if cap > from {
align_utf8_floor(d, from, cap)
} else {
from
}
} else {
let p: u64 = rfind_nl_after(d, cap, hit);
if p == cap && cap > from {
align_utf8_floor(d, from, cap)
} else {
p
}
}
},
}
}

/// Walk `rd` backward from `hit` down to `cur`, returning `(earliest, true)` if any prefix in
/// `d[cur..hit]` is accepted, or `(hit, false)` when no valid prefix ends at `hit`.
pub(crate) fn rev_scan_floor(rd: &Dfa, alpha: &Alphabet, d: &[u8], cur: u64, hit: u64) -> (u64, bool) {
assert!(cur <= hit && hit <= d.len() as u64);
let trans = &rd.trans[..rd.trans.len()];
let accepts = &rd.accepts[..rd.accepts.len()];
if trans.is_empty() || accepts.len() < 2 {
return (cur, true);
}
let tmask: u64 = (trans.len() as u64).wrapping_sub(1);
let shift: u32 = rd.shift as u32 & 31;
let mut s: u64 = (1u32.wrapping_shl(shift) & STATE_MASK) as u64;
let mut found: bool = accepts[1] != 0;
let mut earliest: u64 = hit;
let mut p: u64 = hit;
while p > cur {
let (np, cls) = pike_prev_step(alpha, d, p);
if cls == PIKE_CLS_NONE || np < cur {
break;
}
let e: u32 = trans[(s.wrapping_add(cls) & tmask) as usize];
if e == 0 {
break;
}
s = (e & STATE_MASK) as u64;
p = np;
if e >= MATCH_BIT {
found = true;
earliest = p;
}
}
(earliest, found)
}

#[inline]
pub(crate) fn inner_scan_lim(hit: u64, min_b: u64, len: u64) -> u64 {
if hit < min_b {
0
} else if hit - min_b < len {
hit - min_b + 1
} else {
len
}
}

/// Next `(floor, hit)` candidate window for `prog.inner` at or after `from`, or
/// `(d.len(), d.len())`. With `prog.rev_inner`, rejected hits jump past `hit` so each
/// byte is scanned backward at most once.
pub(crate) fn inner_next_window(prog: &PikeProg, alpha: &Alphabet, d: &[u8], from: u64) -> (u64, u64) {
assert!(from <= d.len() as u64 && !matches!(prog.inner, InnerSkip::None));
let inner: InnerSkip = prog.inner;
if matches!(inner, InnerSkip::Lit { .. }) {
if let Some(rd) = &prog.rev_inner {
let mut cur: u64 = from;
while cur < d.len() as u64 {
let hit: u64 = inner_find_hit(inner, d, cur);
if hit >= d.len() as u64 {
return (d.len() as u64, d.len() as u64);
}
let (earliest, ok) = rev_scan_floor(rd, alpha, d, cur, hit);
if ok {
return (earliest, hit);
}
cur = hit + 1;
}
return (d.len() as u64, d.len() as u64);
}
}
inner_next_floor(inner, d, from)
}

#[inline]
pub(crate) fn inner_blocks_before(inner: InnerSkip, b: u8) -> bool {
match inner {
InnerSkip::None => false,
InnerSkip::Byte { line_bound, before, use_before, .. } | InnerSkip::Pair { line_bound, before, use_before, .. } | InnerSkip::Lit { line_bound, before, use_before, .. } => {
(use_before && !before.allows(b)) || (line_bound && b == 10)
},
}
}

/// Next `(floor, hit)` candidate window without a reverse-prefix DFA. When `before` excludes
/// `d[hit]` (or `line_bound` excludes newline and `d[hit]` is newline) and
/// `hit - floor < min_before`, no match can start in `cur..=hit`, so advancing to `hit + 1`
/// keeps total backward scanning linear.
pub(crate) fn inner_next_floor(inner: InnerSkip, d: &[u8], from: u64) -> (u64, u64) {
assert!(from <= d.len() as u64);
let min_b: u64 = inner_min_before(inner);
let mut cur: u64 = from;
while cur <= d.len() as u64 {
let hit: u64 = inner_find_hit(inner, d, cur);
if hit >= d.len() as u64 {
return (d.len() as u64, d.len() as u64);
}
let floor: u64 = inner_start_floor(inner, d, cur, hit);
if hit - floor < min_b && inner_blocks_before(inner, d[hit as usize]) {
cur = hit + 1;
continue;
}
return (floor, hit);
}
(d.len() as u64, d.len() as u64)
}

/// Unbounded (line-bounded or sparse-prefix) filters are useful only with enough input to skip.
/// For a common byte sample the first block: scan directly if it is already there, but retain
/// the SIMD rejection when the entire haystack lacks it.
#[inline]
pub(crate) fn inner_ready(inner: InnerSkip, d: &[u8], from: u64) -> bool {
assert!(from <= d.len() as u64);
match inner {
InnerSkip::None => false,
InnerSkip::Byte { min_before, max_before, b, fold, .. } => {
if max_before <= PREFILTER_MAX_GAP || min_before == max_before {
return true;
}
let freq: u64 = entry_freq(b, fold);
if freq <= 16 {
return d.len() as u64 - from >= 32;
}
if d.len() as u64 - from < 128 {
return false;
}
freq <= 250 || pf_scan_byte(d, from, from + 128, b, fold) == from + 128
},
InnerSkip::Pair { min_before, max_before, .. } => {
(max_before <= INNER_MAX_BEFORE || min_before == max_before) || d.len() as u64 - from >= 128
},
InnerSkip::Lit { max_before, .. } => max_before <= INNER_MAX_BEFORE || d.len() as u64 - from >= 32,
}
}

/// Whether `lead` is weak enough for a non-fixed `InnerSkip` to replace it.
#[inline]
pub(crate) fn lead_allows_inner(lead: LeadSkip) -> bool {
match lead {
LeadSkip::None | LeadSkip::Byte3 { .. } => true,
LeadSkip::Fold { full, o1, o2, .. } => !full && o1 == o2,
LeadSkip::Exact { .. } => false,
}
}

/// Whether `inner` should take precedence over `lead` (e.g. `(?i)service` Unicode `s`/`ſ` twin).
pub(crate) fn prefer_inner(lead: LeadSkip, inner: InnerSkip) -> bool {
// A distant fixed anchor points back to an exact start, even beyond the prefix cap.
match inner {
InnerSkip::Byte { min_before, max_before, .. } | InnerSkip::Pair { min_before, max_before, .. } | InnerSkip::Lit { min_before, max_before, .. } => {
if min_before >= PREFILTER_MAX_REQS && min_before == max_before {
return true;
}
},
InnerSkip::None => return false,
}
lead_allows_inner(lead)
}

/// Compress a 128-bit ASCII start-byte mask (`lo` = `0..63`, `hi` = `64..127`) into `SkipKind`.
pub(crate) fn skip_from_ascii_mask(lo_mask: u64, hi_mask: u64) -> SkipKind {
let mut cnt: u64 = 0;
let mut b0: u8 = 0;
let mut b1: u8 = 0;
let mut b2: u8 = 0;
let mut lo: u8 = 128;
let mut hi: u8 = 0;
for b in 0u64..128 {
let on: bool = if b < 64 {
((lo_mask >> b) & 1) != 0
} else {
((hi_mask >> (b - 64)) & 1) != 0
};
if on {
let bu: u8 = b as u8;
if cnt == 0 {
b0 = bu;
lo = bu;
} else if cnt == 1 {
b1 = bu;
} else if cnt == 2 {
b2 = bu;
}
hi = bu;
cnt = cnt + 1;
}
}
if cnt == 0 {
return SkipKind::None;
}
if cnt == 1 {
return SkipKind::Byte(b0);
}
if cnt == 2 {
return SkipKind::Byte2 { a: b0, b: b1 };
}
if cnt == 3 {
return SkipKind::Byte3 { a: b0, b: b1, c: b2 };
}
// Exact symmetric ASCII letter pairs `{c, c + 32}` (4 or 6 bytes -> Fold2 / Fold3).
if lo_mask == 0 && (cnt == 4 || cnt == 6) {
let up: u64 = (hi_mask >> 1) & 0x3ff_ffff;
let dn: u64 = (hi_mask >> 33) & 0x3ff_ffff;
let only_alpha: bool = (hi_mask & !((0x3ff_ffffu64 << 1) | (0x3ff_ffffu64 << 33))) == 0;
if only_alpha && up == dn {
let mut fc: u64 = 0;
let mut f0: u8 = 0;
let mut f1: u8 = 0;
let mut f2: u8 = 0;
for k in 0u64..26 {
if ((dn >> k) & 1) != 0 {
let ch: u8 = (97 + k) as u8;
if fc == 0 {
f0 = ch;
} else if fc == 1 {
f1 = ch;
} else {
f2 = ch;
}
fc = fc + 1;
}
}
if fc == 2 {
return SkipKind::Fold2 { a: f0, b: f1 };
}
if fc == 3 {
return SkipKind::Fold3 { a: f0, b: f1, c: f2 };
}
}
}
if hi.wrapping_sub(lo) <= 32 {
SkipKind::Range { lo, span: hi.wrapping_sub(lo) }
} else {
SkipKind::None
}
}

/// Compress a non-empty pure-ASCII `EdgeMask` into `SkipKind` (or `SkipKind.None` when empty/wide).
#[inline]
pub(crate) fn edge_to_ascii_skip(em: EdgeMask) -> SkipKind {
if !em.ne || em.mask.wide {
return SkipKind::None;
}
skip_from_ascii_mask(em.mask.lo, em.mask.hi)
}

/// Extract a sound ASCII leading `SkipKind` from a parsed AST (used by PikeVM).
pub(crate) fn extract_ast_skip(parsed: &Parsed) -> SkipKind {
edge_to_ascii_skip(pf_edge(&parsed.parts, &parsed.sets, parsed.root, EdgeSide::First, 0))
}

/// Fast 1-byte inline check whether `v` can leave an idle state under `skip`.
// Wrapping `v - lo` checks `lo <= v <= lo + span` in one unsigned compare.
#[inline]
pub(crate) fn skip_hits_byte(skip: SkipKind, v: u8) -> bool {
match skip {
SkipKind::None => true,
SkipKind::Byte(b) => v == b,
SkipKind::Byte2 { a, b } => v == a || v == b,
SkipKind::Byte3 { a, b, c } => v == a || v == b || v == c,
SkipKind::Fold2 { a, b } => {
let lv: u8 = v | 32;
lv == a || lv == b
},
SkipKind::Fold3 { a, b, c } => {
let lv: u8 = v | 32;
lv == a || lv == b || lv == c
},
SkipKind::Range { lo, span } => v.wrapping_sub(lo) <= span,
}
}

/// Earliest offset `>= from` in `d` matching `skip`, or `d.len`.
/// Shares one `find_byte3` call site across `Byte2`/`Byte3` so ELF stays compact.
#[inline]
pub(crate) fn skip_next(skip: SkipKind, d: &[u8], from: u64) -> u64 {
assert!(from <= d.len() as u64);
match skip {
SkipKind::None => from,
SkipKind::Byte(b) => rt::bytes::find_byte(d, from, d.len() as u64, b),
SkipKind::Byte2 { a, b } => rt::bytes::find_byte3(d, from, d.len() as u64, a, b, b),
SkipKind::Byte3 { a, b, c } => rt::bytes::find_byte3(d, from, d.len() as u64, a, b, c),
SkipKind::Fold2 { a, b } => skip_fold3(d, from, a, b, b),
SkipKind::Fold3 { a, b, c } => skip_fold3(d, from, a, b, c),
SkipKind::Range { lo, span } => skip_range(d, from, lo, span),
}
}
