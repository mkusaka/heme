//! `pkg/csv/escape.blood`.
use crate::*;

pub(crate) const SCRATCH_INIT: u64 = 4160;

pub(crate) const fn make_compress8(offset: u64) -> [[u8; 16]; 256] {
let mut tbl: [[u8; 16]; 256] = [[0x80; 16]; 256];
let mut m: u64 = 0;
while m < 256 {
let mut out_lane: u64 = 0;
let mut bit: u64 = 0;
while bit < 8 {
if ((m >> bit) & 1) != 0 {
tbl[m as usize][out_lane as usize] = (bit + offset) as u8;
out_lane += 1;
}
bit += 1;
}
m += 1;
}
tbl
}

pub(crate) const fn make_shift_right() -> [[u8; 16]; 16] {
let mut tbl: [[u8; 16]; 16] = [[0x80; 16]; 16];
let mut k: u64 = 0;
while k < 16 {
let mut lane = k;
while lane < 16 {
tbl[k as usize][lane as usize] = (lane - k) as u8;
lane += 1;
}
k += 1;
}
tbl
}

pub(crate) const COMPRESS8: [[u8; 16]; 256] = make_compress8(0);

pub(crate) const COMPRESS8_HI: [[u8; 16]; 256] = make_compress8(8);

pub(crate) const SHIFT_RIGHT: [[u8; 16]; 16] = make_shift_right();

pub(crate) fn prefix_xor16(x: u64) -> u64 {
let mut p = x ^ (x << 1);
p ^= p << 2;
p ^= p << 4;
(p ^ (p << 8)) & 0xffff
}

pub(crate) fn prefix_xor32(x: u64) -> u64 {
let mut p = x ^ (x << 1);
p ^= p << 2;
p ^= p << 4;
p ^= p << 8;
(p ^ (p << 16)) & 0xffff_ffff
}

#[inline]
pub(crate) fn compress16_vec(v: U8x16, keep: u64) -> (U8x16, u64) {
let k_lo = keep & 0xff;
let k_hi = (keep >> 8) & 0xff;
let n_lo = k_lo.count_ones() as u64;
let n_tot = (keep & 0xffff).count_ones() as u64;
let idx_lo = U8x16::from_array(COMPRESS8[k_lo as usize]);
let idx_hi = U8x16::from_array(COMPRESS8_HI[k_hi as usize]);
let out_lo = v.swizzle(idx_lo);
let out_hi = v.swizzle(idx_hi);
let sh = U8x16::from_array(SHIFT_RIGHT[(n_lo & 15) as usize]);
(out_lo | out_hi.swizzle(sh), n_tot)
}

#[inline(always)]
pub(crate) fn compress16_keep(v: U8x16, keep: u64, out: &mut [u8], dst: u64) -> u64 {
let (merged, n_tot) = compress16_vec(v, keep);
merged.store(out, dst as usize);
n_tot
}

/// Self-contained zero-branch 16-byte compress-store into a `SCRATCH_INIT` (`4160 B`) slice at `dst <= 4095`.
#[inline]
pub(crate) fn compress16_sc(v: U8x16, keep: u64, sc: &mut [u8], dst: u64) -> u64 {
let (merged, n_tot) = compress16_vec(v, keep);
merged.store(sc, (dst & 4095) as usize);
n_tot
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Chunk16 {
Step { n: u64, used: u64 },
Scalar,
}

/// The one 16-byte SIMD unescape step: copy quote-free lanes, collapse paired quotes branchlessly
/// (keeping a possible odd quote in lane 15 for the next chunk), or report `.Scalar` for an
/// unaligned quote pattern.
#[inline]
pub(crate) fn unescape_chunk16(v: U8x16, m: u64, out: &mut [u8], dst: u64) -> Chunk16 {
if m == 0 {
v.store(out, dst as usize);
return Chunk16::Step { n: 16, used: 16 };
}
let parity = prefix_xor16(m);
if (parity & !m) != 0 {
return Chunk16::Scalar;
}
let odd15 = (parity >> 15) & 1;
let live = 0xffffu64.wrapping_shr(odd15 as u32);
let keep = (!(m & !parity)) & live;
let n = compress16_keep(v, keep, out, dst);
Chunk16::Step { n, used: 16u64.wrapping_sub(odd15) }
}

/// Consume full 16-byte chunks, try an overlapping partial tail, then finish any
/// unaligned quotes or short output with [[unescape_scalar]].
#[inline]
pub(crate) fn unescape_16_block(src: &[u8], qch: u8, out: &mut [u8], p_in: u64, dst_in: u64) -> u64 {
let lim = src.len() as u64;
let mut p = p_in;
let mut dst = dst_in;
if lim < 16 || out.len() < 16 {
return unescape_scalar(src, qch, out, p, dst);
}
let lim16 = lim.wrapping_sub(16);
let out16 = (out.len() as u64).wrapping_sub(16);
while p <= lim16 && dst <= out16 {
let v = U8x16::load(src, p as usize);
let m = v.eq(U8x16::splat(qch)).bitmask() as u64;
match unescape_chunk16(v, m, out, dst) {
Chunk16::Step { n, used } => {
dst = dst.wrapping_add(n);
p = p.wrapping_add(used);
},
Chunk16::Scalar => break,
}
}
if p < lim && dst <= out16 {
let rem = lim.wrapping_sub(p);
if rem < 16 {
let vt = U8x16::load(src, lim16 as usize);
let live = (0xffffu64 << (16u64.wrapping_sub(rem) & 15)) & 0xffff;
let mt = (vt.eq(U8x16::splat(qch)).bitmask() as u64) & live;
if mt == 0 {
return dst.wrapping_add(compress16_keep(vt, live, out, dst));
}
let pt = prefix_xor16(mt);
if (pt & !mt) == 0 && !rt::u64_::bit(pt, 15) {
let keep = (!(mt & !pt)) & live;
return dst.wrapping_add(compress16_keep(vt, keep, out, dst));
}
}
}
unescape_scalar(src, qch, out, p, dst)
}

pub(crate) fn unescape_scalar(src: &[u8], qch: u8, out: &mut [u8], p_in: u64, dst_in: u64) -> u64 {
let lim = src.len() as u64;
let o_lim = out.len() as u64;
let mut p = p_in;
let mut dst = dst_in;
if lim > 0 && o_lim >= lim {
while p.wrapping_add(1) < lim {
let b = src[p as usize];
out[dst as usize] = b;
dst = dst.wrapping_add(1);
let dbl: u64 = if b == qch && src[p.wrapping_add(1) as usize] == qch {
1
} else {
0
};
p = p.wrapping_add(1u64.wrapping_add(dbl));
}
if p < lim {
out[dst as usize] = src[p as usize];
dst = dst.wrapping_add(1);
}
return dst;
}
while p < lim && dst < o_lim {
let b = src[p as usize];
out[dst as usize] = b;
dst = dst.wrapping_add(1);
p = p.wrapping_add(if b == qch && p.wrapping_add(1) < lim && src[p.wrapping_add(1) as usize] == qch {
2
} else {
1
});
}
dst
}

pub(crate) fn unescape_dense_64(w: &[u8], m: u64, out: &mut [u8], dst_in: u64) -> (u64, u64) {
let parity = prefix_xor_carry(m, 0);
if (parity & !m) != 0 {
return (dst_in, 0);
}
let odd63 = parity >> 63;
let keep = (!(m & !parity)) & ALL.wrapping_shr(odd63 as u32);
let mut dst = dst_in;
let mut o0: u64 = 0;
while o0 < 64 {
let k16 = keep.wrapping_shr(o0 as u32) & 0xffff;
let v16 = U8x16::load(w, o0 as usize);
if k16 == 0xffff {
v16.store(out, dst as usize);
dst = dst.wrapping_add(16);
} else {
dst = dst.wrapping_add(compress16_keep(v16, k16, out, dst));
}
o0 = o0.wrapping_add(16);
}
(dst, 64u64.wrapping_sub(odd63))
}

/// 64-byte single-pass SIMD unescape for long (`>= 64 B`) fields (e.g. `> 4 KiB` sparse-escape
/// payloads): runs at memory bandwidth on clean 64-byte chunks with zero second pass, using
/// store-and-advance on single isolated `""` pairs and branchless 16-byte `swizzle` on dense runs.
pub(crate) fn unescape_long(src: &[u8], qch: u8, out: &mut [u8]) -> u64 {
let lim = src.len() as u64;
let o_len = out.len() as u64;
let mut p: u64 = 0;
let mut dst: u64 = 0;
if lim >= 64 && o_len >= 64 {
let lim64 = lim.wrapping_sub(64);
let out64 = o_len.wrapping_sub(64);
while p <= lim64 && dst <= out64 {
let w = &src[p as usize..p.wrapping_add(64) as usize];
let w0_: &[_; 64] = rt::window(w, 0);
let v0 = U8x32::load(w0_, 0);
let v1 = U8x32::load(w0_, 32);
let m = v0.eq(U8x32::splat(qch)).bitmask() as u64 | ((v1.eq(U8x32::splat(qch)).bitmask() as u64) << 32);
if m == 0 {
v0.store(out, dst as usize);
v1.store(out, dst.wrapping_add(32) as usize);
p = p.wrapping_add(64);
dst = dst.wrapping_add(64);
} else {
let k = m.trailing_zeros() as u64;
if k <= 62 && (m.wrapping_shr(k as u32) & 3) == 3 && (k >= 6 || (m.count_ones() as u64) <= 6) {
v0.store(out, dst as usize);
if k >= 32 {
v1.store(out, dst.wrapping_add(32) as usize);
}
dst = dst.wrapping_add(k.wrapping_add(1));
p = p.wrapping_add(k.wrapping_add(2));
} else {
let (nd, used) = unescape_dense_64(w, m, out, dst);
if used == 0 {
return unescape_scalar(src, qch, out, p, dst);
}
dst = nd;
p = p.wrapping_add(used);
}
}
}
}
unescape_16_block(src, qch, out, p, dst)
}

/// Unescape `src` directly into `out` (`out.len >= src.len`, ideally `>= src.len + 64`),
/// preserving lone unescaped quotes: tight scalar for `< 16 B`, branchless 16-byte SIMD `swizzle`
/// for `16..63 B`, and 64-byte single-pass SIMD [[unescape_long]] for `>= 64 B`.
pub fn unescape_to_slice(src: &[u8], qch: u8, out: &mut [u8]) -> u64 {
if src.len() >= 64 && out.len() >= 64 {
return unescape_long(src, qch, out);
}
unescape_16_block(src, qch, out, 0, 0)
}

#[cold]
pub(crate) fn grow_scratch(scratch: &mut Vec<u8>, need: u64) {
let cur = scratch.len() as u64;
let mut next = if cur < SCRATCH_INIT {
SCRATCH_INIT
} else {
cur * 2
};
if next < need {
next = need;
}
rt::vec_::resize_u8(scratch, next, 0);
}

#[inline]
pub(crate) fn emit_raw<S: FieldSink>(sink: &mut S, data: &[u8], o: Options, start: u64, end: u64, quoting: Quoting) {
let field = if start <= end && end <= data.len() as u64 {
&data[start as usize..end as usize]
} else {
&data[..0]
};
sink.on_field(field, o, FieldSpan { start, end, quoting });
}

/// Zero-trap branchless emitter for pointer-`mut sink` `scan_core` so LLVM LICM hoists `*sink` across field loops.
#[inline(always)]
pub(crate) fn emit_clamped<S: FieldSink>(sink: &mut S, data: &[u8], o: Options, start: u64, end: u64, quoting: Quoting) {
let e = if end <= data.len() as u64 {
end
} else {
data.len() as u64
};
let s = if start <= e {
start
} else {
e
};
sink.on_field(&data[s as usize..e as usize], o, FieldSpan { start, end, quoting });
}

/// Out-of-line slow path for cold/overflow escaped fields (`> 256 B` straddling or cold row).
#[cold]
pub(crate) fn unescape_to_overflow(raw: &[u8], qch: u8, overflow: &mut Vec<u8>) -> u64 {
let need = (raw.len() as u64).wrapping_add(64);
if (overflow.len() as u64) < need {
grow_scratch(overflow, need);
}
let dst = &mut overflow[..];
unescape_to_slice(raw, qch, dst)
}

pub(crate) fn emit_escaped_fast<S: FieldSink>(sink: &mut S, data: &[u8], o: Options, start: u64, end: u64, scratch: &mut [u8], overflow: &mut Vec<u8>) {
let raw = if start <= end && end <= data.len() as u64 {
&data[start as usize..end as usize]
} else {
&data[..0]
};
let sp = FieldSpan { start, end, quoting: Quoting::Escaped };
if (raw.len() as u64).wrapping_add(64) <= scratch.len() as u64 {
let n = unescape_to_slice(raw, o.quote, scratch);
sink.on_field(&scratch[..n as usize], o, sp);
} else {
let n = unescape_to_overflow(raw, o.quote, overflow);
let ov = &*overflow;
let field = if n <= ov.len() as u64 {
&ov[..n as usize]
} else {
&ov[..0]
};
sink.on_field(field, o, sp);
}
}

/// Compact a short field (`len <= 63`) by copying 64-byte windows from each drop position.
/// Preconditions: `start <= data.len && data.len - start >= 128`, `len <= 63`, and `sc.len >= 128`.
/// `drop` bits mark the second quote of each escaped pair inside `start..start + len` (distinct
/// increasing positions, so the `i`-th drop position `d >= i` always holds).
#[inline(always)]
pub(crate) fn unescape_short_drops(data: &[u8], start: u64, len: u64, drop: u64, sc: &mut [u8]) -> u64 {
let w = &data[start as usize..start.wrapping_add(128) as usize];
U8x64::load(w, 0).store(sc, 0);
let mut m = drop & (1u64 << (len & 63)).wrapping_sub(1);
let mut i: u64 = 0;
while m != 0 {
let d = m.trailing_zeros() as u64 & 63;
m = rt::u64_::clear_lowest(m);
let dst = d.wrapping_sub(i) & 63;
let src = d.wrapping_add(1) & 63;
U8x64::load(w, src as usize).store(sc, dst as usize);
i = i.wrapping_add(1);
}
len.wrapping_sub(i)
}

/// Paired-quote `u8x64` short-field path used by [[unescape_straddle]] and [[unescape_into]].
/// Guards `len in 1..=63`, `start <= data.len`, `data.len - start >= 128`, and `sc.len >= 128`,
/// returning `std.u64.MAX` if any guard fails. Otherwise returns the compacted length `1..=len`
/// when every `qch` belongs to an adjacent pair (or no `qch` appears), or `std.u64.MAX` when a
/// lone/odd `qch` triggers fallback to the general unescaper.
#[inline(always)]
pub(crate) fn try_unescape_short_paired(data: &[u8], qch: u8, start: u64, len: u64, sc: &mut [u8]) -> u64 {
if len == 0 || len > 63 || start > data.len() as u64 || (data.len() as u64).wrapping_sub(start) < 128 || sc.len() < 128 {
return u64::MAX;
}
let w = &data[start as usize..start.wrapping_add(64) as usize];
let live = (1u64 << (len & 63)).wrapping_sub(1);
let m = U8x64::load(w, 0).eq(U8x64::splat(qch)).bitmask() & live;
let parity = prefix_xor_carry(m, 0);
if (parity & !m) == 0 && ((parity >> (len.wrapping_sub(1) & 63)) & 1) == 0 {
return unescape_short_drops(data, start, len, m & !parity, sc);
}
u64::MAX
}

/// Non-generic in-block escaped unescaper (`len <= 63`, `drop64` already computed).
/// Non-generic signature keeps a single body in the release cross-shard `@inline` leaf pool.
#[inline]
pub(crate) fn unescape_drop64(data: &[u8], qch: u8, cstart: u64, close: u64, drop64: u64, sc: &mut [u8]) -> u64 {
let len = close.wrapping_sub(cstart);
let avail = if cstart <= data.len() as u64 {
(data.len() as u64).wrapping_sub(cstart)
} else {
0
};
if sc.len() >= 128 && avail >= 64 && len <= 63 {
let d1 = rt::u64_::clear_lowest(drop64);
if d1 == 0 {
let k = drop64.trailing_zeros() as u64 & 63;
if len <= 32 && k < 32 {
let w = &data[cstart as usize..cstart.wrapping_add(64) as usize];
U8x32::load(w, 0).store(sc, 0);
U8x32::load(w, k.wrapping_add(1) as usize).store(sc, k as usize);
return len.wrapping_sub(1);
}
if avail >= 128 {
let w = &data[cstart as usize..cstart.wrapping_add(128) as usize];
U8x32::load(w, 0).store(sc, 0);
U8x32::load(w, 32).store(sc, 32);
U8x32::load(w, k.wrapping_add(1) as usize).store(sc, k as usize);
U8x32::load(w, k.wrapping_add(33) as usize).store(sc, k.wrapping_add(32) as usize);
return len.wrapping_sub(1);
}
} else if rt::u64_::clear_lowest(d1) == 0 && len <= 32 {
let k0 = drop64.trailing_zeros() as u64 & 31;
let k1 = d1.trailing_zeros() as u64 & 31;
let w = &data[cstart as usize..cstart.wrapping_add(64) as usize];
U8x32::load(w, 0).store(sc, 0);
U8x32::load(w, k0.wrapping_add(1) as usize).store(sc, k0 as usize);
U8x32::load(w, k1.wrapping_add(1) as usize).store(sc, k1.wrapping_sub(1) as usize);
return len.wrapping_sub(2);
}
if avail >= 128 {
return unescape_short_drops(data, cstart, len, drop64, sc);
}
let w = &data[cstart as usize..cstart.wrapping_add(64) as usize];
let mut p: u64 = 0;
let mut dst: u64 = 0;
let mut dm = drop64;
while p < len {
let v = U8x16::load(w, p as usize);
let rem = len.wrapping_sub(p);
let d16 = dm & 0xffff;
if d16 == 0 {
v.store(sc, (dst & 63) as usize);
dst = dst.wrapping_add(if rem < 16 {
rem
} else {
16
});
} else {
let live = if rem < 16 {
(1u64 << (rem & 15)).wrapping_sub(1)
} else {
0xffff
};
dst = dst.wrapping_add(compress16_sc(v, (!d16) & live, sc, dst & 63));
}
p = p.wrapping_add(16);
dm = dm >> 16;
}
return dst;
}
let mut p: u64 = 0;
let mut dst: u64 = 0;
while p < len {
let b = data[cstart.wrapping_add(p) as usize];
sc[(dst & 4095) as usize] = b;
dst = dst.wrapping_add(1);
p = p.wrapping_add(if b == qch {
2
} else {
1
});
}
dst
}

/// Non-generic straddling escaped unescaper (`len <= 256`, `sc.len == 4160`).
/// Non-generic signature keeps a single body in the release cross-shard `@inline` leaf pool.
#[inline]
pub(crate) fn unescape_straddle(data: &[u8], qch: u8, start: u64, end: u64, sc: &mut [u8]) -> u64 {
let len = end.wrapping_sub(start);
if len <= 32 && start <= data.len() as u64 && (data.len() as u64).wrapping_sub(start) >= 64 && sc.len() >= 64 {
let w = &data[start as usize..start.wrapping_add(64) as usize];
let v32 = U8x32::load(w, 0);
let live32 = if len == 32 {
0xffff_ffffu64
} else {
(1u64 << (len & 31)).wrapping_sub(1)
};
let m32 = (v32.eq(U8x32::splat(qch)).bitmask() as u64) & live32;
let k = m32.trailing_zeros() as u64 & 31;
let r0 = m32 ^ 3u64.wrapping_shl(k as u32);
if r0 == 0 {
v32.store(sc, 0);
U8x32::load(w, k.wrapping_add(2) as usize).store(sc, k.wrapping_add(1) as usize);
return len.wrapping_sub(1);
}
let k1 = r0.trailing_zeros() as u64 & 31;
if k1 > k.wrapping_add(1) && r0 == 3u64.wrapping_shl(k1 as u32) && k1 <= 30 {
v32.store(sc, 0);
U8x32::load(w, k.wrapping_add(2) as usize).store(sc, k.wrapping_add(1) as usize);
U8x32::load(w, k1.wrapping_add(2) as usize).store(sc, k1 as usize);
return len.wrapping_sub(2);
}
let p32 = prefix_xor32(m32);
let keep32 = (!(m32 & !p32)) & live32;
let n0 = compress16_sc(U8x16::load(w, 0), keep32 & 0xffff, sc, 0);
let n1 = if len > 16 {
compress16_sc(U8x16::load(w, 16), (keep32 >> 16) & 0xffff, sc, n0 & 31)
} else {
0
};
return n0.wrapping_add(n1);
}
let short = try_unescape_short_paired(data, qch, start, len, sc);
if short != u64::MAX {
return short;
}
if start <= end && end <= data.len() as u64 && (data.len() as u64).wrapping_sub(end) >= 16 && sc.len() >= 4112 {
let w = &data[start as usize..end.wrapping_add(16) as usize];
let mut p: u64 = 0;
let mut dst: u64 = 0;
let mut prev: u64 = 0;
while p < len {
let v = U8x16::load(w, p as usize);
let rem = len.wrapping_sub(p);
let live = if rem < 16 {
(1u64 << (rem & 15)).wrapping_sub(1)
} else {
0xffff
};
let m = (v.eq(U8x16::splat(qch)).bitmask() as u64) & live;
if m == 0 {
v.store(sc, (dst & 4095) as usize);
dst = dst.wrapping_add(if rem < 16 {
rem
} else {
16
});
} else {
let pt = prefix_xor16(m) ^ prev;
let drop = m & !pt;
prev = 0u64.wrapping_sub((pt >> 15) & 1) & 0xffff;
dst = dst.wrapping_add(compress16_sc(v, (!drop) & live, sc, dst & 4095));
}
p = p.wrapping_add(16);
}
return dst;
}
let mut p: u64 = start;
let mut dst: u64 = 0;
while p < end {
let b = data[p as usize];
sc[(dst & 4095) as usize] = b;
dst = dst.wrapping_add(1);
p = p.wrapping_add(if b == qch {
2
} else {
1
});
}
dst
}

#[inline]
pub(crate) fn emit_escaped_drop64<S: FieldSink>(sink: &mut S, data: &[u8], o: Options, cstart: u64, close: u64, drop64: u64, sc: &mut [u8]) {
let n = unescape_drop64(data, o.quote, cstart, close, drop64, sc);
sink.on_field(&sc[..n as usize], o, FieldSpan { start: cstart, end: close, quoting: Quoting::Escaped });
}

#[inline]
pub(crate) fn emit_escaped_straddle<S: FieldSink>(sink: &mut S, data: &[u8], o: Options, start: u64, end: u64, sc: &mut [u8], overflow: &mut Vec<u8>) {
if end > start && end.wrapping_sub(start) > 256 {
emit_escaped_fast(sink, data, o, start, end, sc, overflow);
return;
}
let n = unescape_straddle(data, o.quote, start, end, sc);
sink.on_field(&sc[..n as usize], o, FieldSpan { start, end, quoting: Quoting::Escaped });
}

pub(crate) fn emit_quoted<S: FieldSink>(sink: &mut S, data: &[u8], o: Options, start: u64, end: u64, quoting: Quoting, unesc: Unescape, scratch: &mut [u8], overflow: &mut Vec<u8>) {
if matches!(quoting, Quoting::Escaped) && matches!(unesc, Unescape::Decode) {
emit_escaped_fast(sink, data, o, start, end, scratch, overflow);
} else {
emit_raw(sink, data, o, start, end, quoting);
}
}

/// Reusable unescape scratch + overflow pair owned by [[Cursor]], [[StreamReader]], or whole-buffer scan.
#[derive(Clone, Debug)]
pub(crate) struct UnescBuf {
pub(crate) scratch: Vec<u8>,
pub(crate) overflow: Vec<u8>,
}

pub(crate) fn unesc_buf_new() -> UnescBuf {
UnescBuf { scratch: Vec::new(), overflow: Vec::new() }
}

/// Copy `data[start..end]` into `out`, collapsing each adjacent `opts.quote` pair to one byte
/// (clearing `out` when `start >= end` or `end > data.len`). Letting `need = end - start`, spans
/// with `need <= 63` and `data.len - start >= 128` resize `out` to 128 bytes when shorter (even
/// when `need < 16`) and try [[try_unescape_short_paired]]'s paired-quote `u8x64` path before
/// falling back to [[unescape_to_slice]] on lone/odd quotes. All other spans resize `out` to
/// `need + pad` (`64` for `>= 64 B`, `16` for `>= 16 B`, else `0`) when shorter and delegate to
/// [[unescape_to_slice]] (64-byte SIMD copy/skip for `>= 64 B`, 16-byte SIMD chunks for
/// `16..64 B`, or scalar for `< 16 B`). Always truncates `out` to the unescaped length.
pub fn unescape_into(data: &[u8], opts: Options, start: u64, end: u64, out: &mut Bytes) {
if start >= end || end > data.len() as u64 {
out.clear();
return;
}
let need = end - start;
if need <= 63 && data.len() as u64 - start >= 128 {
if out.len() < 128 {
out.resize(128, 0);
}
let out_slice = &mut out[..128];
let short = try_unescape_short_paired(data, opts.quote, start, need, out_slice);
if short != u64::MAX {
out.truncate(short as usize);
return;
}
let dst = unescape_to_slice(&data[start as usize..end as usize], opts.quote, out_slice);
out.truncate(dst as usize);
return;
}
let pad = if need >= 64 {
64
} else if need >= 16 {
16
} else {
0
};
let cap_need = need + pad;
if (out.len() as u64) < cap_need {
out.resize(cap_need as usize, 0);
}
let out_slice = &mut out[..cap_need as usize];
let dst = unescape_to_slice(&data[start as usize..end as usize], opts.quote, out_slice);
out.truncate(dst as usize);
}
