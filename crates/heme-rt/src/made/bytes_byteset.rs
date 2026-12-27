//! Translated from `std.bytes.ByteSet`.
use crate::bytes::*;
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/bytes/set.blood
impl ByteSet {
    /// The canonical 256-bit membership bitmap of `set` (`4 x u64` little-endian bit words).
    #[inline]
    pub fn bitmap(self) -> [u64; 4] {
        self.bitmap
    }
}

// std/bytes/set.blood
impl ByteSet {
    /// Whether `b` is a member of `set`.
    #[inline]
    pub fn contains(self, b: u8) -> bool {
        rt::bitmap_has(self.bitmap, b)
    }
}

// std/bytes/set.blood
impl ByteSet {
    /// The offset of the first byte in `data[from..]` belonging to `set`, or `None` when none match
    /// or `from >= data.len`.
    #[inline(always)]
    pub fn find_first(self, data: &[u8], from: u64) -> Option<u64> {
        if from >= data.len() as u64 {
            return None;
        }
        if data.len() as u64 - from < 16 {
            return rt::find_bitmap_scalar(self.bitmap, data, from, false);
        }
        match self.mode {
            ByteSetMode::Empty => None,
            ByteSetMode::Single => {
                let hit: u64 = rt::bytes::find_byte(data, from, data.len() as u64, self.b0);
                if hit < data.len() as u64 {
                    Some(hit)
                } else {
                    None
                }
            }
            ByteSetMode::Dual => {
                let hit: u64 =
                    rt::bytes::find_byte2(data, from, data.len() as u64, self.b0, self.b1);
                if hit < data.len() as u64 {
                    Some(hit)
                } else {
                    None
                }
            }
            ByteSetMode::NibbleLut => {
                if self.has_exact_lo {
                    rt::find_first_exact_lo(self.lo_lut, self.bitmap, data, from)
                } else {
                    rt::find_first_nibble_lut(self, data, from)
                }
            }
            ByteSetMode::Bitmap => {
                if self.has_exact_lo {
                    rt::find_first_exact_lo(self.lo_lut, self.bitmap, data, from)
                } else {
                    rt::find_first_bitmap(self.bitmap, data, from)
                }
            }
        }
    }
}

// std/bytes/set.blood
impl ByteSet {
    /// The offset of the first byte in `data[from..]` NOT belonging to `set`, or `None` when every
    /// byte in `data[from..]` belongs to `set` or `from >= data.len`.
    #[inline(always)]
    pub fn find_first_not(self, data: &[u8], from: u64) -> Option<u64> {
        if from >= data.len() as u64 {
            return None;
        }
        if data.len() as u64 - from < 16 {
            return rt::find_bitmap_scalar(self.bitmap, data, from, true);
        }
        match self.mode {
            ByteSetMode::Empty => Some(from),
            ByteSetMode::Single => rt::find_first_not_single(self.b0, data, from),
            ByteSetMode::Dual => rt::find_first_not_dual(self.b0, self.b1, data, from),
            ByteSetMode::NibbleLut => {
                if self.has_exact_lo {
                    rt::find_first_not_exact_lo(self.lo_lut, self.bitmap, data, from)
                } else {
                    rt::find_first_not_nibble_lut(self, data, from)
                }
            }
            ByteSetMode::Bitmap => {
                if self.has_exact_lo {
                    rt::find_first_not_exact_lo(self.lo_lut, self.bitmap, data, from)
                } else {
                    rt::find_first_not_bitmap(self.bitmap, data, from)
                }
            }
        }
    }
}

// std/bytes/set.blood
impl ByteSet {
    /// Builds a canonical [[std.bytes.ByteSet]] directly from a 256-bit membership bitmap.
    pub const fn from_bitmap(bitmap: [u64; 4]) -> ByteSet {
        let empty_lut: [u8; 16] = [0u8; 16];
        let count: u64 = bitmap[0].count_ones() as u64
            + bitmap[1].count_ones() as u64
            + bitmap[2].count_ones() as u64
            + bitmap[3].count_ones() as u64;
        if count == 0 {
            return ByteSet {
                bitmap,
                lo_lut: empty_lut,
                hi_lut: empty_lut,
                mode: ByteSetMode::Empty,
                has_exact_lo: false,
                b0: 0,
                b1: 0,
            };
        }
        if count == 1 {
            let (b0, _): (u8, u8) = rt::first_two_bytes(bitmap);
            let mut lo_lut: [u8; 16] = [0u8; 16];
            let mut hi_lut: [u8; 16] = [0u8; 16];
            lo_lut[(b0 & 15) as u64 as usize] = 1;
            hi_lut[(b0 >> 4u8) as u64 as usize] = 1;
            return ByteSet {
                bitmap,
                lo_lut,
                hi_lut,
                mode: ByteSetMode::Single,
                has_exact_lo: false,
                b0,
                b1: 0,
            };
        }
        if count == 2 {
            let (b0, b1): (u8, u8) = rt::first_two_bytes(bitmap);
            let mut lo_lut: [u8; 16] = [0u8; 16];
            let mut hi_lut: [u8; 16] = [0u8; 16];
            let lo0: u64 = (b0 & 15) as u64;
            let hi0: u64 = (b0 >> 4u8) as u64;
            let lo1: u64 = (b1 & 15) as u64;
            let hi1: u64 = (b1 >> 4u8) as u64;
            if lo0 == lo1 || hi0 == hi1 {
                lo_lut[lo0 as usize] = 1;
                lo_lut[lo1 as usize] = 1;
                hi_lut[hi0 as usize] = 1;
                hi_lut[hi1 as usize] = 1;
            } else {
                lo_lut[lo0 as usize] = 1;
                hi_lut[hi0 as usize] = 1;
                lo_lut[lo1 as usize] = 2;
                hi_lut[hi1 as usize] = 2;
            }
            return ByteSet {
                bitmap,
                lo_lut,
                hi_lut,
                mode: ByteSetMode::Dual,
                has_exact_lo: false,
                b0,
                b1,
            };
        }
        let (has_exact_lo, exact_lo) = if count <= 16 {
            rt::try_pack_exact_lo(bitmap)
        } else {
            (false, empty_lut)
        };
        let (row_ok, r_lo, r_hi) = rt::try_pack_rows(bitmap);
        let (lut_ok, p_lo, p_hi) = if row_ok || has_exact_lo {
            (row_ok, r_lo, r_hi)
        } else {
            rt::try_pack_cols(bitmap)
        };
        ByteSet {
            bitmap,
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

// std/bytes/set.blood
impl ByteSet {
    /// The public classification mode selected for `set`. Sets with `<= 16` members and distinct
    /// low nibbles (including some [[std.bytes.ByteSetMode.Bitmap]] sets) internally reuse `lo_lut`
    /// for a single-swizzle exact-match fast path without changing `mode()` or struct size (72 B).
    #[inline]
    pub fn mode(self) -> ByteSetMode {
        self.mode
    }
}

// std/bytes/set.blood
#[cfg(test)]
impl ByteSet {
    /// A byte set containing every byte in `bytes` (`const`-compatible).
    pub const fn of(bytes: &[u8]) -> ByteSet {
        let mut bm: [u64; 4] = [0u64; 4];
        let mut i_next__: u64 = 0;
        while i_next__ < bytes.len() as u64 {
            let i = i_next__;
            i_next__ += 1;

            rt::bitmap_set(&mut bm, bytes[i as usize]);
        }
        rt::ByteSet::from_bitmap(bm)
    }
}

// std/bytes/set.blood
#[cfg(test)]
impl ByteSet {
    /// A byte set containing the inclusive byte range `lo..=hi` (empty when `lo > hi`, `const`-compatible).
    pub fn range(lo: u8, hi: u8) -> ByteSet {
        if lo > hi {
            return rt::ByteSet::new();
        }
        let mut bm: [u64; 4] = [0u64; 4];
        for v in lo as u64..(hi as u64 + 1) {
            rt::bitmap_set(&mut bm, v as u8);
        }
        rt::ByteSet::from_bitmap(bm)
    }
}

// std/bytes/set.blood
#[cfg(test)]
impl ByteSet {
    /// The set union of `a` and `b` (`const`-compatible).
    pub fn union(self, b: ByteSet) -> ByteSet {
        rt::ByteSet::from_bitmap([
            self.bitmap[0] | b.bitmap[0],
            self.bitmap[1] | b.bitmap[1],
            self.bitmap[2] | b.bitmap[2],
            self.bitmap[3] | b.bitmap[3],
        ])
    }
}

// std/bytes/set.blood
#[cfg(test)]
impl ByteSet {
    /// Whether `data` contains any byte in `set`.
    #[inline]
    pub fn contains_any(self, data: &[u8]) -> bool {
        matches!(self.find_first(data, 0), Some(_))
    }
}

// std/bytes/set.blood
#[cfg(test)]
impl ByteSet {
    /// An empty byte set matching no byte.
    pub fn new() -> ByteSet {
        rt::ByteSet::from_bitmap([0u64; 4])
    }
}

// std/bytes/set.blood
#[cfg(test)]
impl ByteSet {
    /// A byte set containing all ASCII control bytes `0x00..=0x1F` plus every byte in `extra`
    /// (`const`-compatible: ideal for Windows invalid path characters `<>:"/\|?*`, JSON escapes `"\`,
    /// and HTTP/URI control+delimiter sets).
    pub const fn ascii_ctrl_or(extra: &[u8]) -> ByteSet {
        let mut bm: [u64; 4] = [0x0000_0000_ffff_ffff, 0, 0, 0];
        let mut i_next__: u64 = 0;
        while i_next__ < extra.len() as u64 {
            let i = i_next__;
            i_next__ += 1;

            rt::bitmap_set(&mut bm, extra[i as usize]);
        }
        rt::ByteSet::from_bitmap(bm)
    }
}

// std/bytes/set.blood
#[cfg(test)]
impl ByteSet {
    /// The 16-byte low- and high-nibble lookup tables `(lo_lut, hi_lut)` for
    /// `set.mode()` != [[std.bytes.ByteSetMode.Bitmap]].
    #[inline]
    pub fn nibble_luts(self) -> ([u8; 16], [u8; 16]) {
        if self.has_exact_lo {
            if self.mode == ByteSetMode::NibbleLut {
                // Distinct low nibbles force all non-zero rows to be pairwise disjoint, so row packing
                // succeeds whenever column packing does (both require <= 8 active high nibbles).
                // Distinct low nibbles force all non-zero rows to be pairwise disjoint, so row packing
                // succeeds whenever column packing does (both require <= 8 active high nibbles).
                let (_, r_lo, r_hi) = rt::try_pack_rows(self.bitmap);
                return (r_lo, r_hi);
            }
            return ([0u8; 16], [0u8; 16]);
        }
        (self.lo_lut, self.hi_lut)
    }
}
