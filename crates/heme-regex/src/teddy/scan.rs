//! `pkg/regex/teddy/scan.blood`.
use crate::*;

#[inline(always)]
pub(crate) fn teddy_eq_at(data: &[u8], at: u64, blob: &[u8], off: u64, nlen: u64, fold: bool) -> bool {
assert!(at <= data.len() as u64 && (data.len() as u64).wrapping_sub(at) >= nlen && off <= blob.len() as u64 && (blob.len() as u64).wrapping_sub(off) >= nlen);
if !fold {
if nlen >= 8 {
if load_u64_le(data, at) != load_u64_le(blob, off) {
return false;
}
if nlen <= 16 {
return load_u64_le(data, at.wrapping_add(nlen).wrapping_sub(8)) == load_u64_le(blob, off.wrapping_add(nlen).wrapping_sub(8));
}
return &data[at.wrapping_add(8) as usize..at.wrapping_add(nlen) as usize] == &blob[off.wrapping_add(8) as usize..off.wrapping_add(nlen) as usize];
}
if nlen >= 4 {
return load_u32_le(data, at) == load_u32_le(blob, off) && load_u32_le(data, at.wrapping_add(nlen).wrapping_sub(4)) == load_u32_le(blob, off.wrapping_add(nlen).wrapping_sub(4));
}
let mut k: u64 = 1;
while k < nlen {
if data[at.wrapping_add(k) as usize] != blob[off.wrapping_add(k) as usize] {
return false;
}
k = k.wrapping_add(1);
}
true
} else {
if nlen >= 8 {
let d0: u64 = load_u64_le(data, at);
let b0: u64 = load_u64_le(blob, off);
if ((d0 ^ b0) & 0xdfdf_dfdf_dfdf_dfdf) != 0 {
return false;
}
if nlen <= 16 {
let d1: u64 = load_u64_le(data, at.wrapping_add(nlen).wrapping_sub(8));
let b1: u64 = load_u64_le(blob, off.wrapping_add(nlen).wrapping_sub(8));
if ((d1 ^ b1) & 0xdfdf_dfdf_dfdf_dfdf) != 0 {
return false;
}
if d0 == b0 && d1 == b1 {
return true;
}
}
} else if nlen >= 4 {
let d0: u32 = load_u32_le(data, at);
let b0: u32 = load_u32_le(blob, off);
let d1: u32 = load_u32_le(data, at.wrapping_add(nlen).wrapping_sub(4));
let b1: u32 = load_u32_le(blob, off.wrapping_add(nlen).wrapping_sub(4));
if (((d0 ^ b0) | (d1 ^ b1)) & 0xdfdf_dfdf) != 0 {
return false;
}
if d0 == b0 && d1 == b1 {
return true;
}
}
let mut k: u64 = 1;
while k < nlen {
if data[at.wrapping_add(k) as usize].to_ascii_lowercase() != blob[off.wrapping_add(k) as usize] {
return false;
}
k = k.wrapping_add(1);
}
true
}
}

pub(crate) fn teddy_verify_at(t: &Teddy, data: &[u8], at: u64, longest: bool) -> Option<MultiMatch> {
assert!(at < data.len() as u64);
let b0: u64 = data[at as usize] as u64;
let lo_i: u64 = t.first_off[b0 as usize] as u64;
let hi_i: u64 = t.first_off[b0.wrapping_add(1) as usize] as u64;
if lo_i >= hi_i {
return None;
}
let blob = &t.blob[..t.blob.len()];
let offs = &t.off[..t.off.len()];
let lens = &t.len[..t.len.len()];
let idxs = &t.first_idx[..t.first_idx.len()];
let rem: u64 = (data.len() as u64).wrapping_sub(at);
if !longest {
let mut j: u64 = lo_i;
while j < hi_i {
let pat: u64 = idxs[j as usize] as u64;
let nlen: u64 = lens[pat as usize] as u64;
if nlen <= rem && teddy_eq_at(data, at, blob, offs[pat as usize] as u64, nlen, t.fold) {
return Some(MultiMatch { pattern: pat, lo: at, hi: at.wrapping_add(nlen) });
}
j = j.wrapping_add(1);
}
None
} else {
let mut found: bool = false;
let mut best_pat: u64 = 0;
let mut best_len: u64 = 0;
let mut j: u64 = lo_i;
while j < hi_i {
let pat: u64 = idxs[j as usize] as u64;
let nlen: u64 = lens[pat as usize] as u64;
if nlen <= rem && (!found || nlen > best_len) && teddy_eq_at(data, at, blob, offs[pat as usize] as u64, nlen, t.fold) {
found = true;
best_pat = pat;
best_len = nlen;
}
j = j.wrapping_add(1);
}
if found {
Some(MultiMatch { pattern: best_pat, lo: at, hi: at.wrapping_add(best_len) })
} else {
None
}
}
}

#[inline]
pub(crate) fn teddy_drain_mask(t: &Teddy, data: &[u8], base: u64, mask_in: u64, longest: bool) -> Option<MultiMatch> {
let mut mask: u64 = mask_in;
while mask != 0 {
let cand: u64 = base.wrapping_add(mask.trailing_zeros() as u64);
if cand < data.len() as u64 && t.first_mask[data[cand as usize] as u64 as usize] != 0 {
if let Some(mm) = teddy_verify_at(t, data, cand, longest) {
return Some(mm);
}
}
mask = rt::u64_::clear_lowest(mask);
}
None
}

pub(crate) fn teddy_scan_scalar(t: &Teddy, data: &[u8], from: u64, stop: u64, longest: bool) -> Option<MultiMatch> {
assert!(from <= stop && stop <= data.len() as u64);
let mut p: u64 = from;
while p < stop {
if t.first_mask[data[p as usize] as u64 as usize] != 0 {
if let Some(mm) = teddy_verify_at(t, data, p, longest) {
return Some(mm);
}
}
p = p.wrapping_add(1);
}
None
}

#[inline]
pub(crate) fn lo16(a: [u8; 32]) -> U8x16 {
U8x16::load(&a, 0)
}

pub(crate) fn slim_scan1(t: &Teddy, data: &[u8], from: u64, longest: bool) -> Option<MultiMatch> {
assert!(from <= data.len() as u64);
let lo0: U8x32 = U8x32::from_array(t.tbl.lo0a);
let hi0: U8x32 = U8x32::from_array(t.tbl.hi0a);
let m0f: U8x32 = U8x32::splat(15);
let sh4: U8x32 = U8x32::splat(4);
let zero: U8x32 = U8x32::splat(0);
let mut at: u64 = from;
while (data.len() as u64).wrapping_sub(at) >= 64 {
let va: U8x32 = U8x32::load(data, at as usize);
let vb: U8x32 = U8x32::load(data, at.wrapping_add(32) as usize);
let ma: U8x32 = lo0.swizzle(va & m0f) & hi0.swizzle(va >> sh4);
let mb: U8x32 = lo0.swizzle(vb & m0f) & hi0.swizzle(vb >> sh4);
if (!(ma | mb).eq(zero)).bitmask() != 0 {
let mask64: u64 = (!ma.eq(zero)).bitmask() as u64 | (((!mb.eq(zero)).bitmask() as u64) << 32);
if let Some(mm) = teddy_drain_mask(t, data, at, mask64, longest) {
return Some(mm);
}
}
at = at.wrapping_add(64);
}
if (data.len() as u64).wrapping_sub(at) >= 32 {
let v: U8x32 = U8x32::load(data, at as usize);
let m: U8x32 = lo0.swizzle(v & m0f) & hi0.swizzle(v >> sh4);
let pm: u64 = (!m.eq(zero)).bitmask() as u64;
if pm != 0 {
if let Some(mm) = teddy_drain_mask(t, data, at, pm, longest) {
return Some(mm);
}
}
at = at.wrapping_add(32);
}
if (data.len() as u64).wrapping_sub(at) >= 16 {
let lo16_0: U8x16 = lo16(t.tbl.lo0a);
let hi16_0: U8x16 = lo16(t.tbl.hi0a);
let m0f16: U8x16 = U8x16::splat(15);
let sh4_16: U8x16 = U8x16::splat(4);
let z16: U8x16 = U8x16::splat(0);
let v: U8x16 = U8x16::load(data, at as usize);
let m: U8x16 = lo16_0.swizzle(v & m0f16) & hi16_0.swizzle(v >> sh4_16);
let pm: u64 = (!m.eq(z16)).bitmask() as u64;
if pm != 0 {
if let Some(mm) = teddy_drain_mask(t, data, at, pm, longest) {
return Some(mm);
}
}
at = at.wrapping_add(16);
}
teddy_scan_scalar(t, data, at, data.len() as u64, longest)
}

#[cold]
pub(crate) fn verify_slim_chunk64(t: &Teddy, data: &[u8], base: u64, ma_in: U8x32, mb_in: U8x32, longest: bool) -> Option<MultiMatch> {
let m0f: U8x32 = U8x32::splat(15);
let sh4: U8x32 = U8x32::splat(4);
let zero: U8x32 = U8x32::splat(0);
let mut ma: U8x32 = ma_in;
let mut mb: U8x32 = mb_in;
if t.tbl.has_c2 {
let lo2: U8x32 = U8x32::from_array(t.tbl.lo2a);
let hi2: U8x32 = U8x32::from_array(t.tbl.hi2a);
let v2a: U8x32 = U8x32::load(data, base.wrapping_add(t.tbl.c2) as usize);
let v2b: U8x32 = U8x32::load(data, base.wrapping_add(t.tbl.c2).wrapping_add(32) as usize);
ma = ma & lo2.swizzle(v2a & m0f) & hi2.swizzle(v2a >> sh4);
mb = mb & lo2.swizzle(v2b & m0f) & hi2.swizzle(v2b >> sh4);
}
let mask64: u64 = (!ma.eq(zero)).bitmask() as u64 | (((!mb.eq(zero)).bitmask() as u64) << 32);
if mask64 == 0 {
return None;
}
teddy_drain_mask(t, data, base, mask64, longest)
}

pub(crate) fn slim_scan2(t: &Teddy, data: &[u8], from: u64, longest: bool) -> Option<MultiMatch> {
assert!(from <= data.len() as u64);
if (data.len() as u64) < t.min_len || from > (data.len() as u64).wrapping_sub(t.min_len) {
return None;
}
let starts: u64 = (data.len() as u64).wrapping_sub(from).wrapping_sub(t.min_len).wrapping_add(1);
let a = &data[from.wrapping_add(t.tbl.c0) as usize..from.wrapping_add(t.tbl.c0).wrapping_add(starts) as usize];
let b = &data[from.wrapping_add(t.tbl.c1) as usize..from.wrapping_add(t.tbl.c1).wrapping_add(starts) as usize];
let mut at: u64 = 0;
if a.len() as u64 == starts && b.len() as u64 == starts && starts >= 32 {
let lo0: U8x32 = U8x32::from_array(t.tbl.lo0a);
let hi0: U8x32 = U8x32::from_array(t.tbl.hi0a);
let lo1: U8x32 = U8x32::from_array(t.tbl.lo1a);
let hi1: U8x32 = U8x32::from_array(t.tbl.hi1a);
let m0f: U8x32 = U8x32::splat(15);
let sh4: U8x32 = U8x32::splat(4);
let zero: U8x32 = U8x32::splat(0);
if starts >= 64 {
let limit64: u64 = starts.wrapping_sub(64);
while at <= limit64 {
let v0a: U8x32 = U8x32::load(a, at as usize);
let v1a: U8x32 = U8x32::load(b, at as usize);
let ma: U8x32 = (lo0.swizzle(v0a & m0f) & hi0.swizzle(v0a >> sh4)) & (lo1.swizzle(v1a & m0f) & hi1.swizzle(v1a >> sh4));
let v0b: U8x32 = U8x32::load(a, at.wrapping_add(32) as usize);
let v1b: U8x32 = U8x32::load(b, at.wrapping_add(32) as usize);
let mb: U8x32 = (lo0.swizzle(v0b & m0f) & hi0.swizzle(v0b >> sh4)) & (lo1.swizzle(v1b & m0f) & hi1.swizzle(v1b >> sh4));
if (!(ma | mb).eq(zero)).bitmask() != 0 {
if t.tbl.has_c2 {
if let Some(mm) = verify_slim_chunk64(t, data, from.wrapping_add(at), ma, mb, longest) {
return Some(mm);
}
} else {
let pm: u64 = (!ma.eq(zero)).bitmask() as u64 | (((!mb.eq(zero)).bitmask() as u64) << 32u64);
if let Some(mm) = teddy_drain_mask_cold(t, data, from.wrapping_add(at), pm, longest) {
return Some(mm);
}
}
}
at = at.wrapping_add(64);
}
}
if starts.wrapping_sub(at) >= 32 {
let v0: U8x32 = U8x32::load(a, at as usize);
let v1: U8x32 = U8x32::load(b, at as usize);
let mut m: U8x32 = (lo0.swizzle(v0 & m0f) & hi0.swizzle(v0 >> sh4)) & (lo1.swizzle(v1 & m0f) & hi1.swizzle(v1 >> sh4));
if (!m.eq(zero)).bitmask() != 0 {
if t.tbl.has_c2 {
let lo2: U8x32 = U8x32::from_array(t.tbl.lo2a);
let hi2: U8x32 = U8x32::from_array(t.tbl.hi2a);
let v2: U8x32 = U8x32::load(data, from.wrapping_add(at).wrapping_add(t.tbl.c2) as usize);
m = m & lo2.swizzle(v2 & m0f) & hi2.swizzle(v2 >> sh4);
}
let pm: u64 = (!m.eq(zero)).bitmask() as u64;
if pm != 0 {
if let Some(mm) = teddy_drain_mask(t, data, from.wrapping_add(at), pm, longest) {
return Some(mm);
}
}
}
at = at.wrapping_add(32);
}
if at < starts {
// Overlap the final 32-byte window with already-scanned bytes and
// mask out [tail_at, at) so false positives are not re-verified.
let tail_at: u64 = starts.wrapping_sub(32);
let keep: u64 = 0xffff_ffffu64.wrapping_shl(at.wrapping_sub(tail_at) as u32);
let v0: U8x32 = U8x32::load(a, tail_at as usize);
let v1: U8x32 = U8x32::load(b, tail_at as usize);
let mut m: U8x32 = (lo0.swizzle(v0 & m0f) & hi0.swizzle(v0 >> sh4)) & (lo1.swizzle(v1 & m0f) & hi1.swizzle(v1 >> sh4));
let mut pm: u64 = (!m.eq(zero)).bitmask() as u64 & keep;
if pm != 0 {
if t.tbl.has_c2 {
let lo2: U8x32 = U8x32::from_array(t.tbl.lo2a);
let hi2: U8x32 = U8x32::from_array(t.tbl.hi2a);
let v2: U8x32 = U8x32::load(data, from.wrapping_add(tail_at).wrapping_add(t.tbl.c2) as usize);
m = m & lo2.swizzle(v2 & m0f) & hi2.swizzle(v2 >> sh4);
pm = (!m.eq(zero)).bitmask() as u64 & keep;
}
if pm != 0 {
if let Some(mm) = teddy_drain_mask(t, data, from.wrapping_add(tail_at), pm, longest) {
return Some(mm);
}
}
}
}
return None;
}
if a.len() as u64 == starts && b.len() as u64 == starts && starts.wrapping_sub(at) >= 16 {
let lo0: U8x16 = lo16(t.tbl.lo0a);
let hi0: U8x16 = lo16(t.tbl.hi0a);
let lo1: U8x16 = lo16(t.tbl.lo1a);
let hi1: U8x16 = lo16(t.tbl.hi1a);
let m0f: U8x16 = U8x16::splat(15);
let sh4: U8x16 = U8x16::splat(4);
let z16: U8x16 = U8x16::splat(0);
let v0: U8x16 = U8x16::load(a, at as usize);
let v1: U8x16 = U8x16::load(b, at as usize);
let mut m: U8x16 = (lo0.swizzle(v0 & m0f) & hi0.swizzle(v0 >> sh4)) & (lo1.swizzle(v1 & m0f) & hi1.swizzle(v1 >> sh4));
if (!m.eq(z16)).bitmask() != 0 {
if t.tbl.has_c2 {
let lo2: U8x16 = lo16(t.tbl.lo2a);
let hi2: U8x16 = lo16(t.tbl.hi2a);
let v2: U8x16 = U8x16::load(data, from.wrapping_add(at).wrapping_add(t.tbl.c2) as usize);
m = m & lo2.swizzle(v2 & m0f) & hi2.swizzle(v2 >> sh4);
}
let pm: u64 = (!m.eq(z16)).bitmask() as u64;
if pm != 0 {
if let Some(mm) = teddy_drain_mask(t, data, from.wrapping_add(at), pm, longest) {
return Some(mm);
}
}
}
at = at.wrapping_add(16);
}
teddy_scan_scalar(t, data, from.wrapping_add(at), from.wrapping_add(starts), longest)
}

pub(crate) fn fat_scan1(t: &Teddy, data: &[u8], from: u64, longest: bool) -> Option<MultiMatch> {
assert!(from <= data.len() as u64);
let lo0a: U8x32 = U8x32::from_array(t.tbl.lo0a);
let hi0a: U8x32 = U8x32::from_array(t.tbl.hi0a);
let lo0b: U8x32 = U8x32::from_array(t.tbl.lo0b);
let hi0b: U8x32 = U8x32::from_array(t.tbl.hi0b);
let m0f: U8x32 = U8x32::splat(15);
let sh4: U8x32 = U8x32::splat(4);
let zero: U8x32 = U8x32::splat(0);
let mut at: u64 = from;
while (data.len() as u64).wrapping_sub(at) >= 32 {
let v0: U8x32 = U8x32::load(data, at as usize);
let l0: U8x32 = v0 & m0f;
let h0: U8x32 = v0 >> sh4;
let ma: U8x32 = lo0a.swizzle(l0) & hi0a.swizzle(h0);
let mb: U8x32 = lo0b.swizzle(l0) & hi0b.swizzle(h0);
let pm: u64 = (!(ma | mb).eq(zero)).bitmask() as u64;
if pm != 0 {
if let Some(mm) = teddy_drain_mask(t, data, at, pm, longest) {
return Some(mm);
}
}
at = at.wrapping_add(32);
}
if (data.len() as u64).wrapping_sub(at) >= 16 {
let lo0a16: U8x16 = lo16(t.tbl.lo0a);
let hi0a16: U8x16 = lo16(t.tbl.hi0a);
let lo0b16: U8x16 = lo16(t.tbl.lo0b);
let hi0b16: U8x16 = lo16(t.tbl.hi0b);
let m0f16: U8x16 = U8x16::splat(15);
let sh4_16: U8x16 = U8x16::splat(4);
let z16: U8x16 = U8x16::splat(0);
let v0: U8x16 = U8x16::load(data, at as usize);
let l0: U8x16 = v0 & m0f16;
let h0: U8x16 = v0 >> sh4_16;
let ma: U8x16 = lo0a16.swizzle(l0) & hi0a16.swizzle(h0);
let mb: U8x16 = lo0b16.swizzle(l0) & hi0b16.swizzle(h0);
let pm: u64 = (!(ma | mb).eq(z16)).bitmask() as u64;
if pm != 0 {
if let Some(mm) = teddy_drain_mask(t, data, at, pm, longest) {
return Some(mm);
}
}
at = at.wrapping_add(16);
}
teddy_scan_scalar(t, data, at, data.len() as u64, longest)
}

#[cold]
pub(crate) fn verify_fat_chunk32(t: &Teddy, data: &[u8], base: u64, ma_in: U8x32, mb_in: U8x32, longest: bool) -> Option<MultiMatch> {
let m0f: U8x32 = U8x32::splat(15);
let sh4: U8x32 = U8x32::splat(4);
let zero: U8x32 = U8x32::splat(0);
let mut ma: U8x32 = ma_in;
let mut mb: U8x32 = mb_in;
if t.tbl.has_c2 && !t.tbl.inline_c2 {
let v2: U8x32 = U8x32::load(data, base.wrapping_add(t.tbl.c2) as usize);
let l2: U8x32 = v2 & m0f;
let h2: U8x32 = v2 >> sh4;
ma = ma & U8x32::from_array(t.tbl.lo2a).swizzle(l2) & U8x32::from_array(t.tbl.hi2a).swizzle(h2);
mb = mb & U8x32::from_array(t.tbl.lo2b).swizzle(l2) & U8x32::from_array(t.tbl.hi2b).swizzle(h2);
if (!(ma | mb).eq(zero)).bitmask() == 0 {
return None;
}
}
if t.tbl.has_c3 {
let v3: U8x32 = U8x32::load(data, base.wrapping_add(t.tbl.c3) as usize);
let l3: U8x32 = v3 & m0f;
let h3: U8x32 = v3 >> sh4;
ma = ma & U8x32::from_array(t.tbl.lo3a).swizzle(l3) & U8x32::from_array(t.tbl.hi3a).swizzle(h3);
mb = mb & U8x32::from_array(t.tbl.lo3b).swizzle(l3) & U8x32::from_array(t.tbl.hi3b).swizzle(h3);
}
let pm: u64 = (!(ma | mb).eq(zero)).bitmask() as u64;
if pm == 0 {
return None;
}
teddy_drain_mask(t, data, base, pm, longest)
}

pub(crate) fn fat_scan2(t: &Teddy, data: &[u8], from: u64, longest: bool) -> Option<MultiMatch> {
assert!(from <= data.len() as u64);
if (data.len() as u64) < t.min_len || from > (data.len() as u64).wrapping_sub(t.min_len) {
return None;
}
let starts: u64 = (data.len() as u64).wrapping_sub(from).wrapping_sub(t.min_len).wrapping_add(1);
let a = &data[from.wrapping_add(t.tbl.c0) as usize..from.wrapping_add(t.tbl.c0).wrapping_add(starts) as usize];
let b = &data[from.wrapping_add(t.tbl.c1) as usize..from.wrapping_add(t.tbl.c1).wrapping_add(starts) as usize];
let mut at: u64 = 0;
if a.len() as u64 == starts && b.len() as u64 == starts && starts >= 32 {
let lim32: u64 = starts.wrapping_sub(32);
let lo0a: U8x32 = U8x32::from_array(t.tbl.lo0a);
let hi0a: U8x32 = U8x32::from_array(t.tbl.hi0a);
let lo0b: U8x32 = U8x32::from_array(t.tbl.lo0b);
let hi0b: U8x32 = U8x32::from_array(t.tbl.hi0b);
let lo1a: U8x32 = U8x32::from_array(t.tbl.lo1a);
let hi1a: U8x32 = U8x32::from_array(t.tbl.hi1a);
let lo1b: U8x32 = U8x32::from_array(t.tbl.lo1b);
let hi1b: U8x32 = U8x32::from_array(t.tbl.hi1b);
let m0f: U8x32 = U8x32::splat(15);
let sh4: U8x32 = U8x32::splat(4);
let zero: U8x32 = U8x32::splat(0);
if t.tbl.inline_c2 {
let c = &data[from.wrapping_add(t.tbl.c2) as usize..from.wrapping_add(t.tbl.c2).wrapping_add(starts) as usize];
let lo2a: U8x32 = U8x32::from_array(t.tbl.lo2a);
let hi2a: U8x32 = U8x32::from_array(t.tbl.hi2a);
let lo2b: U8x32 = U8x32::from_array(t.tbl.lo2b);
let hi2b: U8x32 = U8x32::from_array(t.tbl.hi2b);
if c.len() as u64 == starts {
while at <= lim32 {
let v0: U8x32 = U8x32::load(a, at as usize);
let v1: U8x32 = U8x32::load(b, at as usize);
let v2: U8x32 = U8x32::load(c, at as usize);
let l0: U8x32 = v0 & m0f;
let h0: U8x32 = v0 >> sh4;
let l1: U8x32 = v1 & m0f;
let h1: U8x32 = v1 >> sh4;
let l2: U8x32 = v2 & m0f;
let h2: U8x32 = v2 >> sh4;
let ma: U8x32 = (lo0a.swizzle(l0) & hi0a.swizzle(h0)) & (lo1a.swizzle(l1) & hi1a.swizzle(h1)) & (lo2a.swizzle(l2) & hi2a.swizzle(h2));
let mb: U8x32 = (lo0b.swizzle(l0) & hi0b.swizzle(h0)) & (lo1b.swizzle(l1) & hi1b.swizzle(h1)) & (lo2b.swizzle(l2) & hi2b.swizzle(h2));
if (!(ma | mb).eq(zero)).bitmask() != 0 {
if let Some(mm) = verify_fat_chunk32(t, data, from.wrapping_add(at), ma, mb, longest) {
return Some(mm);
}
}
at = at.wrapping_add(32);
}
}
} else {
while at <= lim32 {
let v0: U8x32 = U8x32::load(a, at as usize);
let v1: U8x32 = U8x32::load(b, at as usize);
let l0: U8x32 = v0 & m0f;
let h0: U8x32 = v0 >> sh4;
let l1: U8x32 = v1 & m0f;
let h1: U8x32 = v1 >> sh4;
let ma: U8x32 = (lo0a.swizzle(l0) & hi0a.swizzle(h0)) & (lo1a.swizzle(l1) & hi1a.swizzle(h1));
let mb: U8x32 = (lo0b.swizzle(l0) & hi0b.swizzle(h0)) & (lo1b.swizzle(l1) & hi1b.swizzle(h1));
if (!(ma | mb).eq(zero)).bitmask() != 0 {
if let Some(mm) = verify_fat_chunk32(t, data, from.wrapping_add(at), ma, mb, longest) {
return Some(mm);
}
}
at = at.wrapping_add(32);
}
}
}
if a.len() as u64 == starts && b.len() as u64 == starts && starts.wrapping_sub(at) >= 16 {
let m0f: U8x16 = U8x16::splat(15);
let sh4: U8x16 = U8x16::splat(4);
let z16: U8x16 = U8x16::splat(0);
let v0: U8x16 = U8x16::load(a, at as usize);
let v1: U8x16 = U8x16::load(b, at as usize);
let l0: U8x16 = v0 & m0f;
let h0: U8x16 = v0 >> sh4;
let l1: U8x16 = v1 & m0f;
let h1: U8x16 = v1 >> sh4;
let mut ma: U8x16 = (lo16(t.tbl.lo0a).swizzle(l0) & lo16(t.tbl.hi0a).swizzle(h0)) & (lo16(t.tbl.lo1a).swizzle(l1) & lo16(t.tbl.hi1a).swizzle(h1));
let mut mb: U8x16 = (lo16(t.tbl.lo0b).swizzle(l0) & lo16(t.tbl.hi0b).swizzle(h0)) & (lo16(t.tbl.lo1b).swizzle(l1) & lo16(t.tbl.hi1b).swizzle(h1));
if (!(ma | mb).eq(z16)).bitmask() != 0 {
if t.tbl.has_c2 {
let v2: U8x16 = U8x16::load(data, from.wrapping_add(at).wrapping_add(t.tbl.c2) as usize);
let l2: U8x16 = v2 & m0f;
let h2: U8x16 = v2 >> sh4;
ma = ma & lo16(t.tbl.lo2a).swizzle(l2) & lo16(t.tbl.hi2a).swizzle(h2);
mb = mb & lo16(t.tbl.lo2b).swizzle(l2) & lo16(t.tbl.hi2b).swizzle(h2);
}
if t.tbl.has_c3 && (!(ma | mb).eq(z16)).bitmask() != 0 {
let v3: U8x16 = U8x16::load(data, from.wrapping_add(at).wrapping_add(t.tbl.c3) as usize);
let l3: U8x16 = v3 & m0f;
let h3: U8x16 = v3 >> sh4;
ma = ma & lo16(t.tbl.lo3a).swizzle(l3) & lo16(t.tbl.hi3a).swizzle(h3);
mb = mb & lo16(t.tbl.lo3b).swizzle(l3) & lo16(t.tbl.hi3b).swizzle(h3);
}
let pm: u64 = (!(ma | mb).eq(z16)).bitmask() as u64;
if pm != 0 {
if let Some(mm) = teddy_drain_mask(t, data, from.wrapping_add(at), pm, longest) {
return Some(mm);
}
}
}
at = at.wrapping_add(16);
}
teddy_scan_scalar(t, data, from.wrapping_add(at), from.wrapping_add(starts), longest)
}

#[inline]
pub(crate) fn teddy_scan(t: &Teddy, data: &[u8], from: u64, longest: bool) -> Option<MultiMatch> {
if from >= data.len() as u64 || data.len() as u64 - from < t.min_len {
return None;
}
if !t.fat {
if t.tbl.two_byte {
slim_scan2(t, data, from, longest)
} else {
slim_scan1(t, data, from, longest)
}
} else {
if t.tbl.two_byte {
fat_scan2(t, data, from, longest)
} else {
fat_scan1(t, data, from, longest)
}
}
}
