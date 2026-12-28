//! `pkg/deflate/deflate/encode/scratch.blood`.
use super::*;

// ------------------------------- the encoder -------------------------------
// Compact u32 token encoding shared by all encoder tiers and the branchless emitter:
// - single literal:  b (0..=255); low 9 bits = b, high 9 bits = 0.
// - literal pair:    b1 | (b2 << 23) | TOK_PAIR; low 9 bits = b1, high 9 bits = 256 + b2.
// - match:           (253 + len) | ((dist - 1) << 9) | ((dist_idx + 1) << 24);
//                    low 9 bits = 256..=511, bits 9..24 = dist - 1, high 9 bits = 2*(di+1)+{0,1}.
pub(crate) const TOK_PAIR: u32 = 0x8000_0000;

pub(crate) const MAX_MATCH: u64 = 258;

pub(crate) const MAX_STORED: u64 = 65_535;

pub(crate) const ENC_STRETCH: u64 = 1_024;

pub(crate) const ENC_TAIL: u64 = 17;

pub(crate) const ENC_HASH_MUL: u64 = 0x9e37_79b1_85eb_ca87;

pub(crate) const ONE_SPARSE: u64 = 121;

pub(crate) const ONE_SPARSE_15: u64 = 116;

pub(crate) const ONE_SPARSE_16: u64 = 126;

pub(crate) const ENC_TAIL_32: u64 = 33;

// Symbol histogram layout shared by TokStream, Marks, and Counts:
// 0..256 literals, 256 EOB, 257..286 lengths, 288..318 distances (padded to 320).
pub(crate) const SYM_DIST: u64 = 288;

pub(crate) const SYM_STRIDE: u64 = 320;

// Block-splitter header estimate in 256ths of a bit (base header + per distinct symbol).
pub(crate) const CUT_HEADER: u32 = 150 * 256;

pub(crate) const CUT_SYMBOL: u32 = 870;

// Compact u16 Links and 4 KiB backward-DP u64 table layout (packed (cost << 32) | step so
// each DP min/cmov stays in one register with zero stack spills).
pub(crate) const LINK_PART: u64 = 4_096;

pub(crate) const PLAN_HERE: u64 = WINDOW + 16;

pub(crate) const PLAN_WINDOW: u64 = LINK_PART + 65_536 + 24;

pub(crate) const PLAN_LENGTHS: u64 = 258;

pub(crate) const PLAN_DOWN: u64 = PLAN_LENGTHS + 520;

pub(crate) const PLAN_CLASSES: u64 = PLAN_DOWN + 264;

pub(crate) const PLAN_PRICES: u64 = PLAN_CLASSES + 256;

pub(crate) const PLAN_COSTS: u64 = PLAN_PRICES + 2;

pub(crate) const PLAN_STEPS: u64 = PLAN_COSTS + LINK_PART + 520;

pub(crate) const PLAN_TABLE: u64 = PLAN_STEPS + LINK_PART + 520;

pub(crate) const PLAN_HIGH: u64 = 0xffff_ffff_0000_0000;

pub(crate) const PLAN_NEVER: u64 = 1u64 << 60;

pub(crate) const fn build_len_sym() -> [u8; 260] {
    let mut t = [0u8; 260];
    let mut l_next__: u64 = 3;
    while l_next__ < 259u64 {
        let l = l_next__;
        l_next__ += 1;

        t[l as usize] = length_index(l) as u8;
    }
    t
}

pub(crate) const LEN_SYM: [u8; 260] = build_len_sym();

// Exact RFC 1951 distance symbol lookup for back = dist - 1 in 0..=32,767.
// Indices 0..256 map back directly; indices 256..512 map 256 + (back >> 7).
pub(crate) const DIST_SYM: [u8; 512] = [
    0, 1, 2, 3, 4, 4, 5, 5, 6, 6, 6, 6, 7, 7, 7, 7, 8, 8, 8, 8, 8, 8, 8, 8, 9, 9, 9, 9, 9, 9, 9, 9,
    10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 11, 11, 11, 11, 11, 11, 11, 11,
    11, 11, 11, 11, 11, 11, 11, 11, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12,
    12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 13, 13, 13, 13, 13, 13, 13, 13,
    13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13, 13,
    14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14,
    14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14,
    14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 14, 15, 15, 15, 15, 15, 15, 15, 15,
    15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15,
    15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15, 15,
    15, 15, 15, 15, 15, 15, 15, 15, 0, 0, 16, 17, 18, 18, 19, 19, 20, 20, 20, 20, 21, 21, 21, 21,
    22, 22, 22, 22, 22, 22, 22, 22, 23, 23, 23, 23, 23, 23, 23, 23, 24, 24, 24, 24, 24, 24, 24, 24,
    24, 24, 24, 24, 24, 24, 24, 24, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25, 25,
    26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26, 26,
    26, 26, 26, 26, 26, 26, 26, 26, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27,
    27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 27, 28, 28, 28, 28, 28, 28, 28, 28,
    28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
    28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
    28, 28, 28, 28, 28, 28, 28, 28, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29,
    29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29,
    29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29, 29,
];

#[inline]
pub(crate) fn pack_match(len: u64, di: u64, dist: u64) -> u32 {
    (253u64.wrapping_add(len) | (dist.wrapping_sub(1) << 9) | (di.wrapping_add(1) << 24)) as u32
}

#[inline]
pub(crate) fn pack_pair(b0: u64, b1: u64) -> u32 {
    (b0 | (b1 << 23)) as u32 | TOK_PAIR
}

/// LSB-first bit writer. acc holds fewer than eight pending bits after every write, so a code of
/// at most sixteen bits and a shift of at most seven never leave the 64-bit word.
#[derive(Clone, Copy, Debug)]
pub struct BitWriter {
    pub acc: u64,
    pub nb: u64,
}

impl BitWriter {
    pub fn new() -> BitWriter {
        BitWriter { acc: 0, nb: 0 }
    }
}

pub(crate) fn put_bits(w: &mut BitWriter, out: &mut Vec<u8>, value: u64, n: u64) {
    if n == 0 {
        return;
    }
    w.acc |= value << (w.nb & 63);
    w.nb = w.nb.wrapping_add(n);
    while w.nb >= 8 {
        out.push(w.acc as u8);
        w.acc >>= 8;
        w.nb = w.nb.wrapping_sub(8);
    }
}

pub(crate) fn flush_bits(w: &mut BitWriter, out: &mut Vec<u8>) {
    if w.nb > 0 {
        out.push(w.acc as u8);
        w.acc = 0;
        w.nb = 0;
    }
}

#[inline]
pub(crate) const fn length_index(length: u64) -> u64 {
    let n: u64 = length.wrapping_sub(3);
    if n < 8 {
        return n;
    }
    if n >= 255 {
        return 28;
    }
    let extra: u64 = 61u64.wrapping_sub(n.leading_zeros() as u64);
    (extra << 2).wrapping_add((n >> (extra & 63)))
}

#[inline(always)]
pub(crate) fn back_dist_index(back: u64) -> u64 {
    let b: u64 = back & 0x7fff;
    let idx: u64 = if b < 256 {
        b
    } else {
        256u64.wrapping_add((b >> 7u64))
    };
    DIST_SYM[(idx & 511) as usize] as u64
}

#[inline]
pub(crate) fn distance_index(distance: u64) -> u64 {
    back_dist_index(distance.wrapping_sub(1))
}

/// Multiplier whose product places a hash of the first `key` little-endian bytes (`1..=8`)
/// in the highest bits of a `u64`.
#[inline]
pub(crate) const fn hash_factor(key: u32) -> u64 {
    ENC_HASH_MUL << (64u32.wrapping_sub(key.wrapping_mul(8)) & 63)
}

/// Approximate `log2(x)` in 256ths of a bit for `0 <= x < 2^24` via IEEE-754 exponent/mantissa.
#[inline]
pub(crate) fn approx_log2_u32(x: u32) -> u32 {
    if x <= 1 {
        return 0;
    }
    let clamped: u32 = if x > 0x00ff_ffff { 0x00ff_ffff } else { x };
    let line: u32 = ((clamped as i32 as f32).to_bits() >> 15).wrapping_sub((127u32 << 8));
    let part: u32 = line & 255;
    line.wrapping_add(
        (part
            .wrapping_mul(256u32.wrapping_sub(part))
            .wrapping_mul(88)
            >> 16),
    )
}

#[inline]
pub(crate) fn sel_u64(cond: bool, a: u64, b: u64) -> u64 {
    if cond { a } else { b }
}

/// Shared `u8x32` match extension body starting at byte 32; inlined into `two_stretch_slab` to
/// keep it a frameless leaf (`frame = 0`), and wrapped by `@cold extend_match_32` for L1 callers.
#[inline(always)]
pub(crate) fn extend_match_32_body(data: &[u8], place: u64, from: u64) -> u64 {
    let dlen: u64 = data.len() as u64;
    if dlen > (1u64 << 60) || place >= dlen || from >= dlen {
        return 32;
    }
    if dlen >= 258 && place <= dlen.wrapping_sub(258) && from <= dlen.wrapping_sub(258) {
        let mut l: u64 = 32;
        while l <= 224 {
            let eq: u32 = U8x32::load(data, place.wrapping_add(l) as usize)
                .eq(U8x32::load(data, from.wrapping_add(l) as usize))
                .bitmask();
            if eq != 0xffff_ffff {
                return l.wrapping_add((eq ^ 0xffff_ffff).trailing_zeros() as u32 as u64);
            }
            l = l.wrapping_add(32);
        }
        let eq: u32 = U8x32::load(data, place.wrapping_add(226) as usize)
            .eq(U8x32::load(data, from.wrapping_add(226) as usize))
            .bitmask();
        if eq != 0xffff_ffff {
            return 226u64.wrapping_add((eq ^ 0xffff_ffff).trailing_zeros() as u32 as u64);
        }
        return 258;
    }
    let rem_p: u64 = dlen.wrapping_sub(place);
    let rem_f: u64 = dlen.wrapping_sub(from);
    let rem: u64 = if rem_p < rem_f { rem_p } else { rem_f };
    let cap: u64 = if rem > MAX_MATCH { MAX_MATCH } else { rem };
    let mut l: u64 = 32;
    while l < cap
        && l < dlen.wrapping_sub(place)
        && l < dlen.wrapping_sub(from)
        && data[place.wrapping_add(l) as usize] == data[from.wrapping_add(l) as usize]
    {
        l = l.wrapping_add(1);
    }
    l
}

/// Out-of-line `u8x32` match extension starting at byte 32; kept `@cold` so the hot 15-bit L1
/// matcher stays compact without spilling `key` or `dlen` in the `4..=31` B common path.
#[cold]
pub(crate) fn extend_match_32(data: &[u8], place: u64, from: u64) -> u64 {
    extend_match_32_body(data, place, from)
}

#[inline(always)]
pub(crate) fn extend_match_16(data: &[u8], place: u64, from: u64) -> u64 {
    let dlen: u64 = data.len() as u64;
    if dlen > (1u64 << 60) || place >= dlen || from >= dlen {
        return 16;
    }
    if dlen >= 258 && place <= dlen.wrapping_sub(258) && from <= dlen.wrapping_sub(258) {
        let mut l: u64 = 16;
        while l <= 208 {
            let eq: u32 = U8x32::load(data, place.wrapping_add(l) as usize)
                .eq(U8x32::load(data, from.wrapping_add(l) as usize))
                .bitmask();
            if eq != 0xffff_ffff {
                return l.wrapping_add((eq ^ 0xffff_ffff).trailing_zeros() as u32 as u64);
            }
            l = l.wrapping_add(32);
        }
        let eq: u32 = U8x32::load(data, place.wrapping_add(226) as usize)
            .eq(U8x32::load(data, from.wrapping_add(226) as usize))
            .bitmask();
        if eq != 0xffff_ffff {
            return 226u64.wrapping_add((eq ^ 0xffff_ffff).trailing_zeros() as u32 as u64);
        }
        return 258;
    }
    let rem_p: u64 = dlen.wrapping_sub(place);
    let rem_f: u64 = dlen.wrapping_sub(from);
    let rem: u64 = if rem_p < rem_f { rem_p } else { rem_f };
    let cap: u64 = if rem > MAX_MATCH { MAX_MATCH } else { rem };
    let mut l: u64 = 16;
    while l < cap
        && l < dlen.wrapping_sub(place)
        && l < dlen.wrapping_sub(from)
        && data[place.wrapping_add(l) as usize] == data[from.wrapping_add(l) as usize]
    {
        l = l.wrapping_add(1);
    }
    l
}

#[inline(always)]
pub(crate) fn match8(data: &[u8], a: u64, b: u64) -> u64 {
    (load_u64_le(data, a) ^ load_u64_le(data, b)).trailing_zeros() as u64 >> 3
}

#[inline(always)]
pub(crate) fn extend_match(data: &[u8], a: u64, b: u64, start: u64, maxlen: u64) -> u64 {
    let dlen: u64 = data.len() as u64;
    if dlen > (1u64 << 60) || a > dlen || b > dlen {
        return start;
    }
    if maxlen > dlen.wrapping_sub(a) || maxlen > dlen.wrapping_sub(b) {
        return start;
    }
    let mut l: u64 = start;
    if maxlen >= 8 && a <= dlen.wrapping_sub(8) && b <= dlen.wrapping_sub(8) {
        let lim_a: u64 = dlen.wrapping_sub(8).wrapping_sub(a);
        let lim_b: u64 = dlen.wrapping_sub(8).wrapping_sub(b);
        let safe8: u64 = maxlen.wrapping_sub(8);
        let limit: u64 = if safe8 < lim_a { safe8 } else { lim_a };
        let limit2: u64 = if limit < lim_b { limit } else { lim_b };
        while l <= limit2 {
            let diff: u64 =
                load_u64_le(data, a.wrapping_add(l)) ^ load_u64_le(data, b.wrapping_add(l));
            if diff != 0 {
                return l.wrapping_add((diff.trailing_zeros() as u64 >> 3));
            }
            l = l.wrapping_add(8);
        }
    }
    while l < maxlen && data[a.wrapping_add(l) as usize] == data[b.wrapping_add(l) as usize] {
        l = l.wrapping_add(1);
    }
    l
}

#[inline(always)]
pub(crate) fn match_len_fast(data: &[u8], at: u64, dist: u64) -> u64 {
    let from: u64 = at.wrapping_sub(dist);
    let d0: u64 = load_u64_le(data, at) ^ load_u64_le(data, from);
    let d1: u64 = load_u64_le(data, at.wrapping_add(8)) ^ load_u64_le(data, from.wrapping_add(8));
    let tz0: u64 = d0.trailing_zeros() as u64;
    let tz1: u64 = d1.trailing_zeros() as u64;
    let len16: u64 = (tz0 >> 3).wrapping_add(((tz1 >> 3) & 0u64.wrapping_sub((tz0 >> 6))));
    if len16 < 16 {
        len16
    } else {
        extend_match_16(data, at, from)
    }
}

#[inline(never)]
pub(crate) fn is_all_byte_simd(data: &[u8], from: u64, len: u64, b0: u8) -> bool {
    if from > data.len() as u64 || len > (data.len() as u64).wrapping_sub(from) {
        return false;
    }
    let target = U8x32::splat(b0);
    let mut i: u64 = 0;
    while i.wrapping_add(32) <= len {
        if (!U8x32::load(data, from.wrapping_add(i) as usize).eq(target)).any() {
            return false;
        }
        i = i.wrapping_add(32);
    }
    while i < len {
        if data[from.wrapping_add(i) as usize] != b0 {
            return false;
        }
        i = i.wrapping_add(1);
    }
    true
}

#[inline(never)]
pub(crate) fn fill_u8_range(dst: &mut [u8], from: u64, to: u64, val: u8) {
    if from >= to || to > dst.len() as u64 {
        return;
    }
    let v = U8x32::splat(val);
    let mut i: u64 = from;
    while i.wrapping_add(32) <= to {
        v.store(dst, i as usize);
        i = i.wrapping_add(32);
    }
    while i < to {
        dst[i as usize] = val;
        i = i.wrapping_add(1);
    }
}

pub(crate) fn zero_u16_range(dst: &mut [u16], from: u64, to: u64) {
    if from >= to || to > dst.len() as u64 {
        return;
    }
    let mut i: u64 = from;
    while i < to {
        dst[i as usize] = 0;
        i = i.wrapping_add(1);
    }
}

pub(crate) fn zero_u32_range(dst: &mut [u32], from: u64, to: u64) {
    if from >= to || to > dst.len() as u64 {
        return;
    }
    let mut i: u64 = from;
    while i < to {
        dst[i as usize] = 0;
        i = i.wrapping_add(1);
    }
}

pub(crate) fn copy_window_bytes(dst: &mut [u8], dst_off: u64, src: &[u8], src_off: u64, len: u64) {
    let mut i: u64 = 0;
    while i.wrapping_add(32) <= len {
        U8x32::load(src, src_off.wrapping_add(i) as usize)
            .store(dst, dst_off.wrapping_add(i) as usize);
        i = i.wrapping_add(32);
    }
    while i.wrapping_add(8) <= len {
        store_u64_le(
            dst,
            dst_off.wrapping_add(i),
            load_u64_le(src, src_off.wrapping_add(i)),
        );
        i = i.wrapping_add(8);
    }
    while i < len {
        dst[dst_off.wrapping_add(i) as usize] = src[src_off.wrapping_add(i) as usize];
        i = i.wrapping_add(1);
    }
}

// --------------------- reusable encoder scratch ---------------------
#[derive(Clone, Debug)]
pub(crate) struct EncScratch {
    pub(crate) uslab_u16: Vec<u16>,
    pub(crate) slab_u32: Vec<u32>,
    pub(crate) table_u64: Vec<u64>,
    pub(crate) table_init: bool,
    pub(crate) entries_u32: Vec<u32>,
    pub(crate) longs_u32: Vec<u32>,
    pub(crate) copy_u8: Vec<u8>,
    pub(crate) copy_init: bool,
    pub(crate) copy_dirty_lo: u64,
    pub(crate) copy_dirty_hi: u64,
}

pub(crate) fn enc_scratch_new() -> EncScratch {
    EncScratch {
        uslab_u16: Vec::new(),
        slab_u32: Vec::new(),
        table_u64: Vec::new(),
        table_init: false,
        entries_u32: Vec::new(),
        longs_u32: Vec::new(),
        copy_u8: Vec::new(),
        copy_init: false,
        copy_dirty_lo: PLAN_HERE,
        copy_dirty_hi: PLAN_HERE,
    }
}

/// Reusable compression tables and block workspace for [[deflate_with_scratch_into]],
/// [[deflate_level_with_scratch_into]], and [[deflate_zlib_level_with_scratch_into]].
/// Keeping one scratch across calls avoids reallocating the hash, link, token, and DP buffers;
/// each call clears only the active hash-head slice in place via `memset` and produces output
/// byte-identical to one-shot `deflate_level_into` across all levels and input sizes.
#[derive(Clone, Debug)]
pub struct CompressScratch {
    pub(crate) sc: EncScratch,
}

impl CompressScratch {
    /// Creates an empty compression scratch workspace whose internal buffers grow on demand.
    pub fn new() -> CompressScratch {
        CompressScratch {
            sc: enc_scratch_new(),
        }
    }
}

impl CompressScratch {
    /// Invalidates cached table sentinels while retaining all allocated backing storage.
    pub fn reset(&mut self) {
        self.sc.table_init = false;
        self.sc.copy_init = false;
    }
}

/// Allocates a fresh zero-filled buffer when `v.len() < need`; leaves an existing buffer untouched.
#[cold]
pub(crate) fn grow_u16_zeroed(v: &mut Vec<u16>, need: u64) {
    if (v.len() as u64) < need {
        *v = vec![0; need as usize];
    }
}

#[cold]
pub(crate) fn ensure_u32_raw(v: &mut Vec<u32>, need: u64) -> bool {
    if (v.len() as u64) < need {
        *v = vec![0; need as usize];
        true
    } else {
        false
    }
}

/// Allocates a fresh zero-filled buffer when `v.len() < need`; leaves an existing buffer untouched.
#[cold]
pub(crate) fn grow_u32_zeroed(v: &mut Vec<u32>, need: u64) {
    if (v.len() as u64) < need {
        *v = vec![0; need as usize];
    }
}

#[cold]
pub(crate) fn ensure_table_u64(sc: &mut EncScratch) {
    if (sc.table_u64.len() as u64) < PLAN_TABLE {
        sc.table_u64 = vec![PLAN_NEVER; PLAN_TABLE as usize];
        sc.table_init = true;
    } else if !sc.table_init {
        let s = &mut sc.table_u64[..PLAN_TABLE as usize];
        for i in 0..PLAN_TABLE {
            s[i as usize] = PLAN_NEVER;
        }
        sc.table_init = true;
    }
}

#[cold]
pub(crate) fn ensure_copy_window(sc: &mut EncScratch) {
    if (sc.copy_u8.len() as u64) < PLAN_WINDOW {
        sc.copy_u8 = vec![0xf7; PLAN_WINDOW as usize];
        sc.copy_init = true;
        sc.copy_dirty_lo = PLAN_HERE;
        sc.copy_dirty_hi = PLAN_HERE;
    } else if !sc.copy_init {
        let s = &mut sc.copy_u8[..PLAN_WINDOW as usize];
        fill_u8_range(s, 0, PLAN_WINDOW, 0xf7);
        sc.copy_init = true;
        sc.copy_dirty_lo = PLAN_HERE;
        sc.copy_dirty_hi = PLAN_HERE;
    }
}

// --------------------- compact u16 Links ---------------------
/// Power-of-two `(head_bits, head_len, places)` for a compact `u16` link table.
/// At `n > 262_144`, `heads` (`131_072` `u16` = 256 KiB) plus `earlier`
/// (`65_536 + 4_096` `u16` = 136 KiB) occupy `392 KiB` total.
#[inline]
pub(crate) fn links_layout(n: u64) -> (u32, u64, u64) {
    if n <= 2_048 {
        (12, 4_096, 4_096)
    } else if n <= 4_096 {
        (14, 16_384, 16_384)
    } else if n <= 16_384 {
        (15, 32_768, 32_768)
    } else if n <= 262_144 {
        (16, 65_536, 65_536)
    } else {
        (17, 131_072, 65_536)
    }
}

/// Descriptor for one compact `u16` hash-chain table: `heads` holds hash heads (low 16 bits of
/// position) and `earlier` holds `places + LINK_PART` previous links so every `LINK_PART`-aligned
/// slice lies contiguously. `head_off` and `earlier_off` give the combined layout offsets.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LinksMeta {
    pub(crate) head_off: u64,
    pub(crate) head_len: u64,
    pub(crate) head_mask: u64,
    pub(crate) earlier_off: u64,
    pub(crate) earlier_len: u64,
    pub(crate) mask: u64,
    pub(crate) shift: u64,
    pub(crate) next: u64,
}

pub(crate) fn links_meta_new(n: u64, base: u64) -> (LinksMeta, u64) {
    let (bits, hlen, places) = links_layout(n);
    let eoff: u64 = base + hlen;
    let elen: u64 = places + LINK_PART;
    let total: u64 = hlen + elen;
    let m = LinksMeta {
        head_off: base,
        head_len: hlen,
        head_mask: hlen - 1,
        earlier_off: eoff,
        earlier_len: elen,
        mask: places - 1,
        shift: (64 - bits) as u64,
        next: 0,
    };
    (m, total)
}

#[inline(always)]
pub(crate) fn links_add_slab_k5_core(
    slab: &mut [u16],
    base: u64,
    hmask: u64,
    shift: u64,
    emask: u64,
    eoff: u64,
    min_slen: u64,
    data: &[u8],
    from_in: u64,
    to: u64,
    factor: u64,
) {
    if (slab.len() as u64) < min_slen {
        return;
    }
    let dlen: u64 = data.len() as u64;
    if to <= from_in || dlen < 8 || dlen > (1u64 << 60) || to > dlen.wrapping_sub(8) {
        return;
    }
    let lim_d: u64 = dlen.wrapping_sub(8);
    let max_ebase: u64 = min_slen.wrapping_sub(4_096);
    let mut from: u64 = from_in;
    while from < to {
        let row_rem: u64 = 4_096u64.wrapping_sub((from & 4_095));
        let rem: u64 = to.wrapping_sub(from);
        let count: u64 = if rem < row_rem { rem } else { row_rem };
        let ebase: u64 = eoff.wrapping_add((from & emask));
        if count == 0
            || count > 4_096
            || ebase > max_ebase
            || from > lim_d
            || count > lim_d.wrapping_sub(from)
        {
            break;
        }
        let d = &data[from as usize..from.wrapping_add(count).wrapping_add(8) as usize];
        if d.len() as u64 >= count.wrapping_add(8) {
            let fast_end: u64 = count & 0xffff_ffff_ffff_fffc;
            let mut i: u64 = 0;
            let mut pos: u64 = from;
            while i < fast_end {
                let ep: u64 = ebase.wrapping_add(i);
                let s0: u64 = base.wrapping_add(
                    (load_u64_le(d, i)
                        .wrapping_mul(factor)
                        .wrapping_shr(shift as u32)
                        & hmask),
                );
                let p0: u16 = pos as u16;
                slab[ep as usize] = slab[s0 as usize];
                slab[s0 as usize] = p0;
                let s1: u64 = base.wrapping_add(
                    (load_u64_le(d, i.wrapping_add(1))
                        .wrapping_mul(factor)
                        .wrapping_shr(shift as u32)
                        & hmask),
                );
                slab[ep.wrapping_add(1) as usize] = slab[s1 as usize];
                slab[s1 as usize] = p0.wrapping_add(1);
                let s2: u64 = base.wrapping_add(
                    (load_u64_le(d, i.wrapping_add(2))
                        .wrapping_mul(factor)
                        .wrapping_shr(shift as u32)
                        & hmask),
                );
                slab[ep.wrapping_add(2) as usize] = slab[s2 as usize];
                slab[s2 as usize] = p0.wrapping_add(2);
                let s3: u64 = base.wrapping_add(
                    (load_u64_le(d, i.wrapping_add(3))
                        .wrapping_mul(factor)
                        .wrapping_shr(shift as u32)
                        & hmask),
                );
                slab[ep.wrapping_add(3) as usize] = slab[s3 as usize];
                slab[s3 as usize] = p0.wrapping_add(3);
                pos = pos.wrapping_add(4);
                i = i.wrapping_add(4);
            }
            while i < count {
                let s0: u64 = base.wrapping_add(
                    (load_u64_le(d, i)
                        .wrapping_mul(factor)
                        .wrapping_shr(shift as u32)
                        & hmask),
                );
                slab[ebase.wrapping_add(i) as usize] = slab[s0 as usize];
                slab[s0 as usize] = from.wrapping_add(i) as u16;
                i = i.wrapping_add(1);
            }
        }
        from = from.wrapping_add(count);
    }
}

pub(crate) fn links_add_slab_17_k5(
    slab: &mut [u16],
    hoff: u64,
    data: &[u8],
    from_in: u64,
    to: u64,
    key: u64,
    factor: u64,
) {
    if hoff == 0 && key <= 6 {
        links_add_slab_k5_core(
            slab, 0, 131_071, 47, 65_535, 131_072, 200_704, data, from_in, to, factor,
        );
    } else if hoff == 200_704 && key <= 5 {
        links_add_slab_k5_core(
            slab, 200_704, 131_071, 47, 65_535, 331_776, 401_408, data, from_in, to, factor,
        );
    }
}

pub(crate) fn links_add_slab_16_k5(
    slab: &mut [u16],
    hoff: u64,
    data: &[u8],
    from_in: u64,
    to: u64,
    key: u64,
    factor: u64,
) {
    if hoff == 0 && key <= 7 {
        links_add_slab_k5_core(
            slab, 0, 65_535, 48, 65_535, 65_536, 135_168, data, from_in, to, factor,
        );
    } else if hoff == 135_168 && key <= 5 {
        links_add_slab_k5_core(
            slab, 135_168, 65_535, 48, 65_535, 200_704, 270_336, data, from_in, to, factor,
        );
    }
}

pub(crate) fn links_add_slab_14_k5(
    slab: &mut [u16],
    data: &[u8],
    from_in: u64,
    to: u64,
    factor: u64,
) {
    links_add_slab_k5_core(
        slab, 0, 16_383, 50, 16_383, 16_384, 36_864, data, from_in, to, factor,
    );
}

pub(crate) fn links_add(
    slab: &mut [u16],
    m: &mut LinksMeta,
    data: &[u8],
    from_in: u64,
    to: u64,
    key: u32,
) {
    let factor: u64 = hash_factor(key);
    let hoff: u64 = m.head_off;
    let hmask: u64 = m.head_mask;
    let eoff: u64 = m.earlier_off;
    let pmask: u64 = m.mask;
    let slen: u64 = slab.len() as u64;
    let dlen: u64 = data.len() as u64;
    if to <= from_in
        || dlen < 8
        || dlen > (1u64 << 60)
        || to > dlen.wrapping_sub(8)
        || slen > (1u64 << 60)
    {
        return;
    }
    if pmask == 65_535 {
        if m.shift == 47 {
            if hoff == 0 && eoff == 131_072 && key <= 6 && slen >= 200_704 {
                links_add_slab_17_k5(slab, 0, data, from_in, to, key as u64, factor);
                m.next = to;
                return;
            }
            if hoff == 200_704 && eoff == 331_776 && key <= 5 && slen >= 401_408 {
                links_add_slab_17_k5(slab, 200_704, data, from_in, to, key as u64, factor);
                m.next = to;
                return;
            }
        }
        if m.shift == 48 {
            if hoff == 0 && eoff == 65_536 && key <= 7 && slen >= 135_168 {
                links_add_slab_16_k5(slab, 0, data, from_in, to, key as u64, factor);
                m.next = to;
                return;
            }
            if hoff == 135_168 && eoff == 200_704 && key <= 5 && slen >= 270_336 {
                links_add_slab_16_k5(slab, 135_168, data, from_in, to, key as u64, factor);
                m.next = to;
                return;
            }
        }
    }
    if hoff == 0 && key <= 5 {
        if m.shift == 50 && eoff == 16_384 && pmask == 16_383 && slen >= 36_864 {
            links_add_slab_14_k5(slab, data, from_in, to, factor);
            m.next = to;
            return;
        }
    }
    let sh: u64 = m.shift & 63;
    if hoff >= slen
        || hmask >= slen.wrapping_sub(hoff)
        || eoff >= slen
        || pmask >= slen.wrapping_sub(eoff)
    {
        return;
    }
    let mut from: u64 = from_in;
    while from < to {
        let row_rem: u64 = LINK_PART.wrapping_sub((from & LINK_PART.wrapping_sub(1)));
        let count: u64 = if to.wrapping_sub(from) < row_rem {
            to.wrapping_sub(from)
        } else {
            row_rem
        };
        let ebase: u64 = eoff.wrapping_add((from & pmask));
        if ebase <= slen
            && count <= slen.wrapping_sub(ebase)
            && from <= dlen.wrapping_sub(8)
            && count <= dlen.wrapping_sub(8).wrapping_sub(from)
        {
            let d = &data[from as usize..from.wrapping_add(count).wrapping_add(8) as usize];
            let mut i: u64 = 0;
            while i < count {
                let slot: u64 = hoff.wrapping_add(
                    (load_u64_le(d, i)
                        .wrapping_mul(factor)
                        .wrapping_shr(sh as u32)
                        & hmask),
                );
                let old: u16 = slab[slot as usize];
                slab[ebase.wrapping_add(i) as usize] = old;
                slab[slot as usize] = (from.wrapping_add(i) & 0xffff) as u16;
                i = i.wrapping_add(1);
            }
        }
        from = from.wrapping_add(count);
    }
    m.next = to;
}

/// Samples every 61st position in `from..to`. When every sampled link is within 128 bytes,
/// input is highly repetitive and expanding the chain walk to 64 captures longer matches.
pub(crate) fn links_depth(earlier: &[u16], pmask: u64, from: u64, to: u64, usual: u64) -> u64 {
    if pmask >= earlier.len() as u64 || to <= from.wrapping_add(61) {
        return 64;
    }
    let mut at: u64 = to;
    while at > from.wrapping_add(61) {
        at = at.wrapping_sub(61);
        let prev: u64 = earlier[(at & pmask) as usize] as u64;
        if (at.wrapping_sub(prev) & 0xffff) > 128 {
            return usual;
        }
    }
    64
}
