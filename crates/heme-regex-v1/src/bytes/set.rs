//! Precomputed 256-bit byte membership set with automatic SIMD fast-path dispatch (`const`-compatible
//! builders and zero-allocation scanning over `[u8]`).
//!
//! Every builder constructs a canonical 256-bit `bitmap: [u64; 4]` and derives `lo_lut`, `hi_lut`,
//! `mode`, `b0`, and `b1` deterministically via `ByteSet.from_bitmap`. All fields are
//! private so callers cannot construct an inconsistent set, and `std.Eq` compares the 4 canonical
//! bitmap words directly.
use crate::*;

/// Fast-path scan strategy derived automatically from a `ByteSet`'s 256-bit bitmap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ByteSetMode {
    Empty,
    Single,
    Dual,
    NibbleLut,
    Bitmap,
}

/// A precomputed 256-bit byte set with 16-byte nibble lookup tables (`lo_lut`, `hi_lut`) for
/// `std.simd` `swizzle` (`vpshufb` / `tbl1` / `i8x16.swizzle`) character-class scanning.
///
/// Any ASCII subset (at most 8 high-nibble rows) and any full-byte set whose non-zero high-nibble
/// rows or low-nibble columns partition into at most 8 equivalence classes automatically takes
/// `ByteSetMode.NibbleLut`; arbitrary >8-class byte sets fall back cleanly to
/// `ByteSetMode.Bitmap`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByteSet {
    pub(crate) bitmap: [usize; 4],
    pub(crate) lo_lut: [u8; 16],
    pub(crate) hi_lut: [u8; 16],
    pub(crate) mode: ByteSetMode,
    pub(crate) has_exact_lo: bool,
    pub(crate) b0: u8,
    pub(crate) b1: u8,
}

impl ByteSet {
    /// The public classification mode selected for `set`. Sets with `<= 16` members and distinct
    /// low nibbles (including some `ByteSetMode.Bitmap` sets) internally reuse `lo_lut`
    /// for a single-swizzle exact-match fast path without changing `mode()` or struct size (72 B).
    #[inline]
    pub fn mode(self) -> ByteSetMode {
        self.mode
    }
}

impl ByteSet {
    /// The canonical 256-bit membership bitmap of `set` (`4 x u64` little-endian bit words).
    #[inline]
    pub fn bitmap(self) -> [usize; 4] {
        self.bitmap
    }
}

impl ByteSet {
    /// The 16-byte low- and high-nibble lookup tables `(lo_lut, hi_lut)` for
    /// `set.mode()` != `ByteSetMode.Bitmap`.
    #[inline]
    pub fn nibble_luts(self) -> ([u8; 16], [u8; 16]) {
        if self.has_exact_lo {
            if self.mode == ByteSetMode::NibbleLut {
                // Distinct low nibbles force all non-zero rows to be pairwise disjoint, so row packing
                // succeeds whenever column packing does (both require <= 8 active high nibbles).
                let (_, r_lo, r_hi) = try_pack_rows(&self.bitmap);
                return (r_lo, r_hi);
            }
            return ([0; 16], [0; 16]);
        }
        (self.lo_lut, self.hi_lut)
    }
}

/// Sets bit `b` in `bitmap`.
#[inline]
pub(crate) fn bitmap_set(bitmap: &mut [usize; 4], b: u8) {
    let word = (b >> 6) as usize;
    let bit = (b & 63) as usize;
    bitmap[word] |= 1 << bit;
}

/// Returns whether bit `b` is set in `bitmap`.
#[inline]
pub(crate) fn bitmap_has(bitmap: &[usize; 4], b: u8) -> bool {
    let word = (b >> 6) as usize;
    let bit = (b & 63) as usize;
    ((bitmap[word] >> bit) & 1) != 0
}

/// Scalar fallback scan over `data[from..]` for the first byte with `bitmap_has(bitmap, b) != invert`.
#[inline(always)]
pub(crate) fn find_bitmap_scalar(
    bitmap: &[usize; 4],
    data: &[u8],
    from: usize,
    invert: bool,
) -> Option<usize> {
    assert!(from <= data.len());
    let mut at = from;
    while at < data.len() {
        if bitmap_has(bitmap, data[at]) != invert {
            return Some(at);
        }
        at = at.wrapping_add(1);
    }
    None
}

/// Extracts the 16-bit low-nibble mask for high nibble `hi` (`0..16`).
#[inline]
pub(crate) fn bitmap_row(bitmap: &[usize; 4], hi: usize) -> usize {
    assert!(hi < 16);
    let word = hi >> 2;
    let shift = (hi & 3) * 16;
    (bitmap[word] >> shift) & 0xffff
}

/// Groups identical non-zero 16-bit `slices` into up to 8 bit classes, returning
/// `(ok, member_lut, index_lut)`.
pub(crate) fn try_pack_slices(slices: &[usize; 16]) -> (bool, [u8; 16], [u8; 16]) {
    let mut member_lut: [u8; 16] = [0; 16];
    let mut index_lut: [u8; 16] = [0; 16];
    let mut classes: [usize; 8] = [0; 8];
    let mut num_classes: usize = 0;
    for idx in 0..16 {
        let mask = slices[idx];
        if mask == 0 {
            continue;
        }
        let mut slot = num_classes;
        for k in 0..num_classes {
            if classes[k] == mask {
                slot = k;
                break;
            }
        }
        if slot == num_classes {
            if num_classes >= 8 {
                return (false, [0; 16], [0; 16]);
            }
            classes[num_classes] = mask;
            let mask_bit = (1 << num_classes) as u8;
            let mut bits = mask;
            while bits != 0 {
                let bit = bits.trailing_zeros() as usize;
                member_lut[bit] |= mask_bit;
                bits &= bits - 1;
            }
            num_classes += 1;
        }
        index_lut[idx] = (1 << slot) as u8;
    }
    (true, member_lut, index_lut)
}

/// Packs `bitmap` into 16-byte nibble LUTs by grouping identical non-zero high-nibble rows into
/// up to 8 bit classes. Always succeeds for every ASCII subset (`hi < 8`).
pub(crate) fn try_pack_rows(bitmap: &[usize; 4]) -> (bool, [u8; 16], [u8; 16]) {
    let mut rows: [usize; 16] = [0; 16];
    for hi in 0..16 {
        rows[hi] = bitmap_row(bitmap, hi);
    }
    try_pack_slices(&rows)
}

/// Packs `bitmap` into 16-byte nibble LUTs by grouping identical non-zero low-nibble columns into
/// up to 8 bit classes. Handles wide non-ASCII sets that exceed 8 distinct rows.
pub(crate) fn try_pack_cols(bitmap: &[usize; 4]) -> (bool, [u8; 16], [u8; 16]) {
    let mut cols: [usize; 16] = [0; 16];
    for lo in 0..16 {
        let mut col: usize = 0;
        for hi in 0..16 {
            if bitmap_has(bitmap, ((hi << 4) | lo) as u8) {
                col |= 1 << hi;
            }
        }
        cols[lo] = col;
    }
    let (ok, hi_lut, lo_lut) = try_pack_slices(&cols);
    (ok, lo_lut, hi_lut)
}

/// Finds the first two set byte values in ascending order when `count` is 1 or 2.
pub(crate) fn first_two_bytes(bitmap: &[usize; 4]) -> (u8, u8) {
    let mut found: usize = 0;
    let mut b0: u8 = 0;
    let mut b1: u8 = 0;
    for w in 0..4 {
        let mut bits = bitmap[w];
        while bits != 0 {
            let tz = bits.trailing_zeros() as usize;
            let val = (w * 64 + tz) as u8;
            if found == 0 {
                b0 = val;
            } else if found == 1 {
                b1 = val;
            }
            found += 1;
            bits = bits & (bits - 1);
        }
    }
    (b0, b1)
}

/// Packs `bitmap` into a single 16-byte exact-match table when every member has a distinct low
/// nibble (`b & 15`), so membership simplifies to `lut[b & 15] == b` (one swizzle, zero shifts).
/// Empty slot 0 holds sentinel `1u8` so `0x00` cannot match unless `0x00` is in `bitmap`; all
/// other empty slots hold `0u8` (no byte with low nibble `!= 0` equals `0u8`).
pub(crate) fn try_pack_exact_lo(bitmap: &[usize; 4]) -> (bool, [u8; 16]) {
    let mut lut: [u8; 16] = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let mut seen: u32 = 0;
    for w in 0..4 {
        let mut bits = bitmap[w];
        while bits != 0 {
            let tz = bits.trailing_zeros() as usize;
            let val = (w * 64 + tz) as u8;
            let lo = (tz & 15) as u32;
            let bit = 1 << lo;
            if (seen & bit) != 0 {
                return (false, [0; 16]);
            }
            seen |= bit;
            lut[lo as usize] = val;
            bits = bits & (bits - 1);
        }
    }
    (true, lut)
}

impl ByteSet {
    /// Builds a canonical `ByteSet` directly from a 256-bit membership bitmap.
    pub fn from_bitmap(bitmap: &[usize; 4]) -> ByteSet {
        let empty_lut: [u8; 16] = [0; 16];
        let count = bitmap[0].count_ones() as usize
            + bitmap[1].count_ones() as usize
            + bitmap[2].count_ones() as usize
            + bitmap[3].count_ones() as usize;
        if count == 0 {
            return ByteSet {
                bitmap: *bitmap,
                lo_lut: empty_lut,
                hi_lut: empty_lut,
                mode: ByteSetMode::Empty,
                has_exact_lo: false,
                b0: 0,
                b1: 0,
            };
        }
        if count == 1 {
            let (b0, _) = first_two_bytes(bitmap);
            let mut lo_lut: [u8; 16] = [0; 16];
            let mut hi_lut: [u8; 16] = [0; 16];
            lo_lut[(b0 & 15) as usize] = 1;
            hi_lut[(b0 >> 4) as usize] = 1;
            return ByteSet {
                bitmap: *bitmap,
                lo_lut,
                hi_lut,
                mode: ByteSetMode::Single,
                has_exact_lo: false,
                b0,
                b1: 0,
            };
        }
        if count == 2 {
            let (b0, b1) = first_two_bytes(bitmap);
            let mut lo_lut: [u8; 16] = [0; 16];
            let mut hi_lut: [u8; 16] = [0; 16];
            let lo0 = (b0 & 15) as usize;
            let hi0 = (b0 >> 4) as usize;
            let lo1 = (b1 & 15) as usize;
            let hi1 = (b1 >> 4) as usize;
            if lo0 == lo1 || hi0 == hi1 {
                lo_lut[lo0] = 1;
                lo_lut[lo1] = 1;
                hi_lut[hi0] = 1;
                hi_lut[hi1] = 1;
            } else {
                lo_lut[lo0] = 1;
                hi_lut[hi0] = 1;
                lo_lut[lo1] = 2;
                hi_lut[hi1] = 2;
            }
            return ByteSet {
                bitmap: *bitmap,
                lo_lut,
                hi_lut,
                mode: ByteSetMode::Dual,
                has_exact_lo: false,
                b0,
                b1,
            };
        }
        let (has_exact_lo, exact_lo) = if count <= 16 {
            try_pack_exact_lo(bitmap)
        } else {
            (false, empty_lut)
        };
        let (row_ok, r_lo, r_hi) = try_pack_rows(bitmap);
        let (lut_ok, p_lo, p_hi) = if row_ok || has_exact_lo {
            (row_ok, r_lo, r_hi)
        } else {
            try_pack_cols(bitmap)
        };
        ByteSet {
            bitmap: *bitmap,
            lo_lut: if has_exact_lo {
                exact_lo
            } else if lut_ok {
                p_lo
            } else {
                empty_lut
            },
            hi_lut: if !has_exact_lo && lut_ok {
                p_hi
            } else {
                empty_lut
            },
            mode: if lut_ok {
                ByteSetMode::NibbleLut
            } else {
                ByteSetMode::Bitmap
            },
            has_exact_lo,
            b0: 0,
            b1: 0,
        }
    }
}

impl ByteSet {
    /// An empty byte set matching no byte.
    pub fn new() -> ByteSet {
        ByteSet::from_bitmap(&[0; 4])
    }
}

impl ByteSet {
    /// A byte set containing every byte in `bytes` (`const`-compatible).
    pub fn of(bytes: &[u8]) -> ByteSet {
        let mut bm: [usize; 4] = [0; 4];
        for i in 0..bytes.len() {
            bitmap_set(&mut bm, bytes[i]);
        }
        ByteSet::from_bitmap(&bm)
    }
}

impl ByteSet {
    /// A byte set containing the inclusive byte range `lo..=hi` (empty when `lo > hi`, `const`-compatible).
    pub fn range(lo: u8, hi: u8) -> ByteSet {
        if lo > hi {
            return ByteSet::new();
        }
        let mut bm: [usize; 4] = [0; 4];
        for v in lo as usize..(hi as usize + 1) {
            bitmap_set(&mut bm, v as u8);
        }
        ByteSet::from_bitmap(&bm)
    }
}

impl ByteSet {
    /// The set union of `a` and `b` (`const`-compatible).
    pub fn union(self, b: ByteSet) -> ByteSet {
        ByteSet::from_bitmap(&[
            self.bitmap[0] | b.bitmap[0],
            self.bitmap[1] | b.bitmap[1],
            self.bitmap[2] | b.bitmap[2],
            self.bitmap[3] | b.bitmap[3],
        ])
    }
}

impl ByteSet {
    /// A byte set containing all ASCII control bytes `0x00..=0x1F` plus every byte in `extra`
    /// (`const`-compatible: ideal for Windows invalid path characters `<>:"/\|?*`, JSON escapes `"\`,
    /// and HTTP/URI control+delimiter sets).
    pub fn ascii_ctrl_or(extra: &[u8]) -> ByteSet {
        let mut bm: [usize; 4] = [0x0000_0000_ffff_ffff, 0, 0, 0];
        for i in 0..extra.len() {
            bitmap_set(&mut bm, extra[i]);
        }
        ByteSet::from_bitmap(&bm)
    }
}

/// Duplicates a 16-byte nibble table across both 128-bit lanes of a `simd<u8, 32>` vector for
/// in-lane `u8x32.swizzle` (`vpshufb` / 2x `tbl1` / 2x `i8x16.swizzle`).
#[inline]
pub(crate) fn dup_lut32(lut: &[u8; 16]) -> U8x32 {
    U8x32::from_array([
        lut[0], lut[1], lut[2], lut[3], lut[4], lut[5], lut[6], lut[7], lut[8], lut[9], lut[10],
        lut[11], lut[12], lut[13], lut[14], lut[15], lut[0], lut[1], lut[2], lut[3], lut[4],
        lut[5], lut[6], lut[7], lut[8], lut[9], lut[10], lut[11], lut[12], lut[13], lut[14],
        lut[15],
    ])
}

impl ByteSet {
    /// Whether `b` is a member of `set`.
    #[inline]
    pub fn contains(self, b: u8) -> bool {
        bitmap_has(&self.bitmap, b)
    }
}

/// Shared single-swizzle, zero-shift 4x-unrolled SIMD scan for sets whose members all have
/// distinct low nibbles (`exact_lo[b & 15] == b`), matching bytes (or non-matching when `invert`).
#[inline(always)]
pub(crate) fn find_exact_lo(
    exact_lo: &[u8; 16],
    bitmap: &[usize; 4],
    data: &[u8],
    from: usize,
    invert: bool,
) -> Option<usize> {
    assert!(from <= data.len());
    let len = data.len();
    let mut at = from;
    if len.wrapping_sub(at) >= 32 {
        let lut32 = dup_lut32(exact_lo);
        let mask32 = U8x32::splat(15);
        while len.wrapping_sub(at) >= 128 {
            let v0 = U8x32::load(data, at);
            let v1 = U8x32::load(data, at.wrapping_add(32));
            let v2 = U8x32::load(data, at.wrapping_add(64));
            let v3 = U8x32::load(data, at.wrapping_add(96));
            let m0 = if invert {
                !lut32.swizzle(v0 & mask32).eq(v0)
            } else {
                lut32.swizzle(v0 & mask32).eq(v0)
            };
            let m1 = if invert {
                !lut32.swizzle(v1 & mask32).eq(v1)
            } else {
                lut32.swizzle(v1 & mask32).eq(v1)
            };
            let m2 = if invert {
                !lut32.swizzle(v2 & mask32).eq(v2)
            } else {
                lut32.swizzle(v2 & mask32).eq(v2)
            };
            let m3 = if invert {
                !lut32.swizzle(v3 & mask32).eq(v3)
            } else {
                lut32.swizzle(v3 & mask32).eq(v3)
            };
            if ((m0 | m1) | (m2 | m3)).any() {
                let lo = m0.bitmask() as usize | ((m1.bitmask() as usize) << 32);
                if lo != 0 {
                    return Some(at.wrapping_add(lo.trailing_zeros() as usize));
                }
                let hi = m2.bitmask() as usize | ((m3.bitmask() as usize) << 32);
                return Some(
                    at.wrapping_add(64)
                        .wrapping_add(hi.trailing_zeros() as usize),
                );
            }
            at = at.wrapping_add(128);
        }
        if len.wrapping_sub(at) >= 64 {
            let v0 = U8x32::load(data, at);
            let v1 = U8x32::load(data, at.wrapping_add(32));
            let m0 = if invert {
                !lut32.swizzle(v0 & mask32).eq(v0)
            } else {
                lut32.swizzle(v0 & mask32).eq(v0)
            };
            let m1 = if invert {
                !lut32.swizzle(v1 & mask32).eq(v1)
            } else {
                lut32.swizzle(v1 & mask32).eq(v1)
            };
            if (m0 | m1).any() {
                let lo = m0.bitmask() as usize | ((m1.bitmask() as usize) << 32);
                return Some(at.wrapping_add(lo.trailing_zeros() as usize));
            }
            at = at.wrapping_add(64);
        }
        if len.wrapping_sub(at) >= 32 {
            let v = U8x32::load(data, at);
            let bm = (if invert {
                !lut32.swizzle(v & mask32).eq(v)
            } else {
                lut32.swizzle(v & mask32).eq(v)
            })
            .bitmask();
            if bm != 0 {
                return Some(at.wrapping_add(bm.trailing_zeros() as usize));
            }
            at = at.wrapping_add(32);
        }
    }
    if len.wrapping_sub(at) >= 16 {
        let lut16 = U8x16::from_array(*exact_lo);
        let mask16 = U8x16::splat(15);
        let v = U8x16::load(data, at);
        let bm = (if invert {
            !lut16.swizzle(v & mask16).eq(v)
        } else {
            lut16.swizzle(v & mask16).eq(v)
        })
        .bitmask();
        if bm != 0 {
            return Some(at.wrapping_add(bm.trailing_zeros() as usize));
        }
        at = at.wrapping_add(16);
    }
    find_bitmap_scalar(bitmap, data, at, invert)
}

/// Single-swizzle, zero-shift 4x-unrolled SIMD scan for sets whose members all have distinct low
/// nibbles (`exact_lo[b & 15] == b`). Covers HTML escapes, CSV delimiters, and ASCII whitespace.
pub(crate) fn find_first_exact_lo(
    exact_lo: &[u8; 16],
    bitmap: &[usize; 4],
    data: &[u8],
    from: usize,
) -> Option<usize> {
    assert!(from <= data.len());
    find_exact_lo(exact_lo, bitmap, data, from, false)
}

/// Single-swizzle, zero-shift 4x-unrolled SIMD scan for the first byte NOT belonging to `set`.
pub(crate) fn find_first_not_exact_lo(
    exact_lo: &[u8; 16],
    bitmap: &[usize; 4],
    data: &[u8],
    from: usize,
) -> Option<usize> {
    assert!(from <= data.len());
    find_exact_lo(exact_lo, bitmap, data, from, true)
}

/// Nibble-LUT SIMD scan for the first byte in `data[from..]` matching (or, when `invert` is true,
/// not matching) `set`.
#[inline(always)]
pub(crate) fn find_nibble_lut(
    set: ByteSet,
    data: &[u8],
    from: usize,
    invert: bool,
) -> Option<usize> {
    assert!(from <= data.len());
    let len = data.len();
    let mut at = from;
    if len.wrapping_sub(at) >= 32 {
        let lo_v = dup_lut32(&set.lo_lut);
        let hi_v = dup_lut32(&set.hi_lut);
        let mask_0f = U8x32::splat(15);
        let sh4 = U8x32::splat(4);
        if len >= 64 {
            let lim64 = len.wrapping_sub(64);
            while at <= lim64 {
                let v0 = U8x32::load(data, at);
                let v1 = U8x32::load(data, at.wrapping_add(32));
                let r0 = lo_v.swizzle(v0 & mask_0f) & hi_v.swizzle(v0 >> sh4);
                let r1 = lo_v.swizzle(v1 & mask_0f) & hi_v.swizzle(v1 >> sh4);
                let hit: u32 = if invert {
                    (r0.eq(0) | r1.eq(0)).bitmask()
                } else {
                    (!(r0 | r1).eq(0)).bitmask()
                };
                if hit != 0 {
                    let b0: u32 = if invert {
                        r0.eq(0).bitmask()
                    } else {
                        (!r0.eq(0)).bitmask()
                    };
                    if b0 != 0 {
                        return Some(at.wrapping_add(b0.trailing_zeros() as usize));
                    }
                    let b1: u32 = if invert {
                        r1.eq(0).bitmask()
                    } else {
                        (!r1.eq(0)).bitmask()
                    };
                    return Some(
                        at.wrapping_add(32)
                            .wrapping_add(b1.trailing_zeros() as usize),
                    );
                }
                at = at.wrapping_add(64);
            }
        }
        if len.wrapping_sub(at) >= 32 {
            let v = U8x32::load(data, at);
            let r = lo_v.swizzle(v & mask_0f) & hi_v.swizzle(v >> sh4);
            let m: u32 = if invert {
                r.eq(0).bitmask()
            } else {
                (!r.eq(0)).bitmask()
            };
            if m != 0 {
                return Some(at.wrapping_add(m.trailing_zeros() as usize));
            }
            at = at.wrapping_add(32);
        }
    }
    if len.wrapping_sub(at) >= 16 {
        let lo16 = U8x16::from_array(set.lo_lut);
        let hi16 = U8x16::from_array(set.hi_lut);
        let mask_0f16 = U8x16::splat(15);
        let sh4_16 = U8x16::splat(4);
        let v = U8x16::load(data, at);
        let r = lo16.swizzle(v & mask_0f16) & hi16.swizzle(v >> sh4_16);
        let m: u32 = if invert {
            r.eq(0).bitmask()
        } else {
            (!r.eq(0)).bitmask()
        };
        if m != 0 {
            return Some(at.wrapping_add(m.trailing_zeros() as usize));
        }
        at = at.wrapping_add(16);
    }
    find_bitmap_scalar(&set.bitmap, data, at, invert)
}

/// Nibble-LUT SIMD scan for the first byte in `data[from..]` belonging to `set`.
pub(crate) fn find_first_nibble_lut(set: ByteSet, data: &[u8], from: usize) -> Option<usize> {
    assert!(from <= data.len());
    find_nibble_lut(set, data, from, false)
}

/// Nibble-LUT SIMD scan for the first byte in `data[from..]` NOT belonging to `set`.
pub(crate) fn find_first_not_nibble_lut(set: ByteSet, data: &[u8], from: usize) -> Option<usize> {
    assert!(from <= data.len());
    find_nibble_lut(set, data, from, true)
}

/// Shared SIMD scan core for the first byte in `data[from..]` equal to neither `a` nor `b`.
/// Passing `a == b` specializes to a single-byte scan after inlining.
#[inline(always)]
pub(crate) fn find_not_dual(a: u8, b: u8, data: &[u8], from: usize) -> Option<usize> {
    assert!(from <= data.len());
    let len = data.len();
    let mut at = from;
    if len >= 64 {
        let lim64 = len.wrapping_sub(64);
        while at <= lim64 {
            let v = U8x64::load(data, at);
            let m = ((!v.eq(a)) & (!v.eq(b))).bitmask();
            if m != 0 {
                return Some(at.wrapping_add(m.trailing_zeros() as usize));
            }
            at = at.wrapping_add(64);
        }
    }
    if len.wrapping_sub(at) >= 32 {
        let v = U8x32::load(data, at);
        let m = ((!v.eq(a)) & (!v.eq(b))).bitmask();
        if m != 0 {
            return Some(at.wrapping_add(m.trailing_zeros() as usize));
        }
        at = at.wrapping_add(32);
    }
    if len.wrapping_sub(at) >= 16 {
        let v = U8x16::load(data, at);
        let m = ((!v.eq(a)) & (!v.eq(b))).bitmask();
        if m != 0 {
            return Some(at.wrapping_add(m.trailing_zeros() as usize));
        }
        at = at.wrapping_add(16);
    }
    while at < len {
        let x = data[at];
        if x != a && x != b {
            return Some(at);
        }
        at = at.wrapping_add(1);
    }
    None
}

/// SIMD scan for the first byte in `data[from..]` that is not equal to `c`.
pub(crate) fn find_first_not_single(c: u8, data: &[u8], from: usize) -> Option<usize> {
    assert!(from <= data.len());
    find_not_dual(c, c, data, from)
}

/// SIMD scan for the first byte in `data[from..]` equal to neither `a` nor `b`.
pub(crate) fn find_first_not_dual(a: u8, b: u8, data: &[u8], from: usize) -> Option<usize> {
    assert!(from <= data.len());
    find_not_dual(a, b, data, from)
}

/// 4x-unrolled 256-bit bitmap scan fallback for arbitrary >8-equivalence-class byte sets.
pub(crate) fn find_first_bitmap(bitmap: &[usize; 4], data: &[u8], from: usize) -> Option<usize> {
    assert!(from <= data.len());
    let len = data.len();
    let mut at = from;
    if len >= 4 {
        let lim = len.wrapping_sub(4);
        while at <= lim {
            let h0 = bitmap_has(bitmap, data[at]);
            let h1 = bitmap_has(bitmap, data[at.wrapping_add(1)]);
            let h2 = bitmap_has(bitmap, data[at.wrapping_add(2)]);
            let h3 = bitmap_has(bitmap, data[at.wrapping_add(3)]);
            if h0 || h1 || h2 || h3 {
                if h0 {
                    return Some(at);
                }
                if h1 {
                    return Some(at.wrapping_add(1));
                }
                if h2 {
                    return Some(at.wrapping_add(2));
                }
                return Some(at.wrapping_add(3));
            }
            at = at.wrapping_add(4);
        }
    }
    find_bitmap_scalar(bitmap, data, at, false)
}

/// 4x-unrolled negated 256-bit bitmap scan fallback via bitwise-inverted 256-bit mask.
#[inline(always)]
pub(crate) fn find_first_not_bitmap(
    bitmap: &[usize; 4],
    data: &[u8],
    from: usize,
) -> Option<usize> {
    assert!(from <= data.len());
    find_first_bitmap(
        &[!bitmap[0], !bitmap[1], !bitmap[2], !bitmap[3]],
        data,
        from,
    )
}

impl ByteSet {
    /// The offset of the first byte in `data[from..]` belonging to `set`, or `None` when none match
    /// or `from >= data.len`.
    #[inline(always)]
    pub fn find_first(self, data: &[u8], from: usize) -> Option<usize> {
        if from >= data.len() {
            return None;
        }
        if data.len() - from < 16 {
            return find_bitmap_scalar(&self.bitmap, data, from, false);
        }
        match self.mode {
            ByteSetMode::Empty => None,
            ByteSetMode::Single => {
                let hit = find_byte(data, from, data.len(), self.b0);
                if hit < data.len() { Some(hit) } else { None }
            }
            ByteSetMode::Dual => {
                let hit = find_byte2(data, from, data.len(), self.b0, self.b1);
                if hit < data.len() { Some(hit) } else { None }
            }
            ByteSetMode::NibbleLut => {
                if self.has_exact_lo {
                    find_first_exact_lo(&self.lo_lut, &self.bitmap, data, from)
                } else {
                    find_first_nibble_lut(self, data, from)
                }
            }
            ByteSetMode::Bitmap => {
                if self.has_exact_lo {
                    find_first_exact_lo(&self.lo_lut, &self.bitmap, data, from)
                } else {
                    find_first_bitmap(&self.bitmap, data, from)
                }
            }
        }
    }
}

impl ByteSet {
    /// The offset of the first byte in `data[from..]` NOT belonging to `set`, or `None` when every
    /// byte in `data[from..]` belongs to `set` or `from >= data.len`.
    #[inline(always)]
    pub fn find_first_not(self, data: &[u8], from: usize) -> Option<usize> {
        if from >= data.len() {
            return None;
        }
        if data.len() - from < 16 {
            return find_bitmap_scalar(&self.bitmap, data, from, true);
        }
        match self.mode {
            ByteSetMode::Empty => Some(from),
            ByteSetMode::Single => find_first_not_single(self.b0, data, from),
            ByteSetMode::Dual => find_first_not_dual(self.b0, self.b1, data, from),
            ByteSetMode::NibbleLut => {
                if self.has_exact_lo {
                    find_first_not_exact_lo(&self.lo_lut, &self.bitmap, data, from)
                } else {
                    find_first_not_nibble_lut(self, data, from)
                }
            }
            ByteSetMode::Bitmap => {
                if self.has_exact_lo {
                    find_first_not_exact_lo(&self.lo_lut, &self.bitmap, data, from)
                } else {
                    find_first_not_bitmap(&self.bitmap, data, from)
                }
            }
        }
    }
}

impl ByteSet {
    /// Whether `data` contains any byte in `set`.
    #[inline]
    pub fn contains_any(self, data: &[u8]) -> bool {
        self.find_first(data, 0).is_some()
    }
}
