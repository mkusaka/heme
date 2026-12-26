//! Searches for a few bytes, 64 or 32 bytes at once.
use heme_simd::{HAS_SWIZZLE, M8, Raw, U8, U8x32, U8x64};

/// The number of bytes that the scan loops load at once.
pub const WIDTH: usize = 64;

/// Lanes with one of these bytes.
#[inline(always)]
pub fn any_of<R: Raw, const N: usize>(v: U8<R>, bytes: [U8<R>; N]) -> M8<R> {
    let hits = bytes.iter().map(|b| v.eq(*b));
    hits.reduce(|a, b| a | b).expect("there is a byte")
}

/// Where something else than white space and ends of lines is.
#[inline(always)]
pub fn text(v: U8x64) -> u64 {
    !(v.in_range(9, 13) | v.eq(b' ')).bitmask()
}

/// A few bytes to look for: a table that has each one at its low four bits, and one more for two
/// bytes that share them.
#[derive(Clone, Copy)]
pub struct Set {
    table: U8x64,
    extra: U8x64,
    /// The bytes themselves, for a processor without lookups.
    all: [U8x64; 4],
}

impl Set {
    /// `0` is always part of it.
    pub fn new(bytes: [u8; 4]) -> Set {
        // A byte that belongs elsewhere marks an empty place.
        let mut table: [u8; 16] = std::array::from_fn(|i| (i as u8 + 1) & 15);
        table[0] = 0;
        table[15] = 1;
        let mut extra = 0;
        for b in bytes {
            let at = usize::from(b & 15);
            if table[at] != b && usize::from(table[at] & 15) == at {
                debug_assert!(extra == 0 || extra == b, "one collision is possible");
                extra = b;
            } else {
                table[at] = b;
            }
        }
        Set {
            table: U8x64::table(&table),
            extra: U8x64::splat(extra),
            all: bytes.map(U8x64::splat),
        }
    }
    #[inline(always)]
    pub fn hits(&self, v: U8x64) -> u64 {
        let hits = if HAS_SWIZZLE {
            v.low_nibbles(self.table).eq(v) | v.eq(self.extra)
        } else {
            any_of(v, self.all) | v.eq(0)
        };
        hits.bitmask()
    }
}

/// The bits from `at` on.
#[inline(always)]
pub fn since(mask: u64, at: usize) -> u64 {
    if at < WIDTH { mask & u64::MAX << at } else { 0 }
}

/// The first of `needles` in `d` from `from` on, or the end: 32 bytes at once, then 8, then one.
#[inline(always)]
pub fn find<const N: usize>(d: &[u8], from: usize, needles: [u8; N]) -> usize {
    const ONES: u64 = u64::MAX / 255;
    let mut i = from;
    if i + 32 <= d.len() {
        let vectors = needles.map(U8x32::splat);
        while i + 32 <= d.len() {
            if let Some(n) = any_of(U8x32::load(d, i), vectors).first() {
                return i + n;
            }
            i += 32;
        }
    }
    while let Some(word) = d.get(i..i + 8) {
        let word = u64::from_le_bytes(word.try_into().expect("a slice of 8"));
        // A byte that is zero borrows from its high bit. Only the lowest one is reliable.
        let m = needles.iter().fold(0, |m, b| {
            let x = word ^ (ONES * u64::from(*b));
            m | x.wrapping_sub(ONES) & !x
        });
        let m = m & (ONES << 7);
        if m != 0 {
            return i + m.trailing_zeros() as usize / 8;
        }
        i += 8;
    }
    let rest = d[i..].iter().position(|b| needles.contains(b));
    rest.map_or(d.len(), |n| i + n)
}
