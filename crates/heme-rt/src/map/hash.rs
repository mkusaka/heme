//! Translated from `std/num.blood`, `std/slice.blood`, `std/tuple.blood` and `std/vec.blood`.
use super::*;

/// A hash of 64 bits that depends only on the value, and the equality that a table asks of its keys.
pub trait Hash {
    fn hash(&self) -> u64;
    /// `std.Eq.eq` of two keys.
    #[inline]
    fn same(&self, other: &Self) -> bool
    where
        Self: PartialEq,
    {
        self == other
    }
}

impl Hash for () {
    #[inline]
    fn hash(&self) -> u64 {
        0
    }
}

impl Hash for bool {
    fn hash(&self) -> u64 {
        if *self { 1 } else { 0 }
    }
}

impl Hash for u8 {
    fn hash(&self) -> u64 {
        *self as u64
    }
}

impl Hash for u16 {
    fn hash(&self) -> u64 {
        *self as u64
    }
}

impl Hash for u32 {
    fn hash(&self) -> u64 {
        *self as u64
    }
}

impl Hash for u64 {
    #[inline]
    fn hash(&self) -> u64 {
        *self
    }
}

impl Hash for i8 {
    fn hash(&self) -> u64 {
        *self as u64
    }
}

impl Hash for i16 {
    fn hash(&self) -> u64 {
        *self as u64
    }
}

impl Hash for i32 {
    fn hash(&self) -> u64 {
        *self as u64
    }
}

impl Hash for i64 {
    fn hash(&self) -> u64 {
        *self as u64
    }
}

/// Floats hash by their bits, canonicalized where `==` looks past them: `-0.0` hashes as `+0.0`
/// and every NaN payload as one quiet NaN, so equal floats hash equal and `@derive(std.Hash)` takes
/// a struct with float fields. A `Map` keyed by a float follows `Eq`; hash `x.to_bits()` for the
/// exact bits.
impl Hash for f32 {
    fn hash(&self) -> u64 {
        canonical_f32_bits((*self).to_bits()) as u64
    }
}

/// As for `f32`, folding the upper 32 bits into the lower 32 bits (`bits ^ (bits >> 32)`, a
/// bijection on `u64`) because multiplication in `@derive(Hash)` and `Map`/`Set` mixes bits
/// upward only; without folding, whole-number and low-precision `f64` keys varying only in
/// their upper bits lose entropy and cluster in the same buckets.
impl Hash for f64 {
    fn hash(&self) -> u64 {
        let bits = canonical_f64_bits((*self).to_bits());
        bits ^ (bits >> 32)
    }
}

pub const FNV_BASIS: u64 = 14695981039346656037;

pub const FNV_PRIME: u64 = 1099511628211;

#[inline]
pub(super) fn fnv_mix_word(h: u64, part: u64) -> u64 {
    (h ^ part).wrapping_mul(FNV_PRIME)
}

/// `std.Option` derives Hash by folding the variant ordinal, then its payload.
impl<T: Hash> Hash for Option<T> {
    #[inline]
    fn hash(&self) -> u64 {
        match self {
            None => fnv_mix_word(FNV_BASIS, 0),
            Some(value) => fnv_mix_word(fnv_mix_word(FNV_BASIS, 1), value.hash()),
        }
    }
}

/// The bits of `f32`'s one quiet NaN, and of `f64`'s: every NaN payload canonicalizes to it.
pub(super) const F32_QUIET_NAN: u32 = 0x7fc0_0000;

pub(super) const F64_QUIET_NAN: u64 = 0x7ff8_0000_0000_0000;

/// `b` as a hash sees it: `-0.0` as `0.0`, and any NaN payload as the one quiet NaN.
#[inline]
pub(super) fn canonical_f32_bits(b: u32) -> u32 {
    let mag: u32 = b & (rt::f32_::SIGN - 1);
    if mag > rt::f32_::INF {
        F32_QUIET_NAN
    } else if b == rt::f32_::SIGN {
        0
    } else {
        b
    }
}

/// As for `canonical_f32_bits`.
#[inline]
pub(super) fn canonical_f64_bits(b: u64) -> u64 {
    let mag: u64 = b & ((1u64 << 63) - 1);
    if mag > rt::f64_::INF {
        F64_QUIET_NAN
    } else if b == (1u64 << 63) {
        0
    } else {
        b
    }
}

/// The wyhash constant [[wy_fold]] mixes each input word against.
pub(super) const WY_P0: u64 = 0xa076_1d64_78bd_642f;

/// Two words and a length folded into one: XOR both inputs with [[WY_P0]] (mixing `n` into `b`),
/// then XOR the high and low 64-bit halves of their single 128-bit product.
#[inline]
pub(super) fn wy_fold(a: u64, b: u64, n: u64) -> u64 {
    let x: u64 = a ^ WY_P0;
    let y: u64 = (b ^ n) ^ WY_P0;
    mul_hi(x, y) ^ x.wrapping_mul(y)
}

/// The 8..=16-byte fold of [[hash_bytes]]: two word loads and the length through [[wy_fold]].
/// A `Map<str, V>` probe calls it with words it already loaded, so a hit reloads nothing.
#[inline]
pub(super) fn hash_short8(k0: u64, k1: u64, n: u64) -> u64 {
    wy_fold(k0, k1, n)
}

/// The 4..=7-byte fold of [[hash_bytes]]: the first and last `u32` and the length.
#[inline]
pub(super) fn hash_short4(k0: u32, k1: u32, n: u64) -> u64 {
    let b: u64 = k1 as u64;
    (b << 32) ^ (k0 as u64).wrapping_add(b).wrapping_add(n)
}

/// The 1..=3-byte fold of [[hash_bytes]]: packs the first, middle (`n >> 1`), and last bytes
/// with the length (`1 <= n <= 3`). Injective on `1..=3`-byte inputs; `Map<str, V>`'s inline
/// short-string probe calls the same helper so probe hashes cannot drift from [[hash_bytes]].
#[inline(always)]
pub(super) fn hash_short1_3(b0: u8, b_mid: u8, b_last: u8, n: u64) -> u64 {
    b0 as u64 | ((b_mid as u64) << 8) | ((b_last as u64) << 16) | (n << 24)
}

/// Tail fold of [[hash_bytes]] for strings longer than 16 bytes; kept out of line so
/// [[hash_bytes]] stays small enough to inline its 0..=16 byte paths into non-LTO callers
/// without spilling callee-saved registers. Callers pass `s.len > 16`; reading `s.len` with an
/// `n < 16` guard (returning `0`) keeps all four `load_u64_le` calls proved in-bounds without
/// trusting a caller-supplied length.
#[cold]
pub(super) fn hash_bytes_long(s: &str) -> u64 {
    let n: u64 = s.len() as u64;
    if n < 16 {
        return 0;
    }
    let mut h: u64 = wy_fold(
        bytes::load_u64_le(s.as_bytes(), 0),
        bytes::load_u64_le(s.as_bytes(), 8),
        n,
    );
    let mut at: u64 = 16;
    while at.wrapping_add(8) <= n {
        h = wy_fold(h ^ bytes::load_u64_le(s.as_bytes(), at), at, n);
        at = at.wrapping_add(8);
    }
    if at < n {
        h = wy_fold(
            h ^ bytes::load_u64_le(s.as_bytes(), n.wrapping_sub(8)),
            at,
            n,
        );
    }
    h
}

/// A `str`'s hash: 8-byte word loads folded by [[wy_fold]], so the 5- to 12-byte keys a map is
/// full of cost two loads and two multiplies instead of one multiply a byte; 1 to 3 bytes read
/// first, middle and last with no loop. Every byte of an 8-byte-or-longer key is in a load (the
/// last word overlaps where the words do not tile), so no byte of a key is invisible to its hash.
/// The three short cases are [[hash_short8]], [[hash_short4]], and [[hash_short1_3]], the same folds a `Map` probes with.
#[inline]
pub(super) fn hash_bytes(s: &str) -> u64 {
    let n: u64 = s.len() as u64;
    if n >= 8 {
        if n <= 16 {
            return hash_short8(
                bytes::load_u64_le(s.as_bytes(), 0),
                bytes::load_u64_le(s.as_bytes(), n.wrapping_sub(8)),
                n,
            );
        }
        hash_bytes_long(s)
    } else if n >= 4 {
        hash_short4(
            bytes::load_u32_le(s.as_bytes(), 0),
            bytes::load_u32_le(s.as_bytes(), n.wrapping_sub(4)),
            n,
        )
    } else if n == 0 {
        0
    } else {
        hash_short1_3(
            s.as_bytes()[0],
            s.as_bytes()[(n >> 1) as usize],
            s.as_bytes()[n.wrapping_sub(1) as usize],
            n,
        )
    }
}

/// Whether `a` and `b` hold the same bytes, read as overlapping words the way [[hash_bytes]]
/// reads them: 8 to 16 bytes are two `u64` loads a side, 4 to 7 two `u32`s, 1 to 3 the first,
/// middle and last byte, and only a key longer than 16 calls `memcmp`. A `Map<str, V>` hit
/// compares one key a probe, so the call and its register saves cost more than the bytes.
#[inline]
pub(super) fn str_eq(a: &str, b: &str) -> bool {
    let n: u64 = a.len() as u64;
    if n != b.len() as u64 {
        false
    } else if n >= 8 {
        if n > 16 {
            a == b
        } else {
            ((bytes::load_u64_le(a.as_bytes(), 0) ^ bytes::load_u64_le(b.as_bytes(), 0))
                | (bytes::load_u64_le(a.as_bytes(), n.wrapping_sub(8))
                    ^ bytes::load_u64_le(b.as_bytes(), n.wrapping_sub(8))))
                == 0
        }
    } else if n >= 4 {
        ((bytes::load_u32_le(a.as_bytes(), 0) ^ bytes::load_u32_le(b.as_bytes(), 0))
            | (bytes::load_u32_le(a.as_bytes(), n.wrapping_sub(4))
                ^ bytes::load_u32_le(b.as_bytes(), n.wrapping_sub(4))))
            == 0
    } else if n == 0 {
        true
    } else {
        a.as_bytes()[0] == b.as_bytes()[0]
            && a.as_bytes()[(n >> 1) as usize] == b.as_bytes()[(n >> 1) as usize]
            && a.as_bytes()[n.wrapping_sub(1) as usize] == b.as_bytes()[n.wrapping_sub(1) as usize]
    }
}

impl Hash for str {
    #[inline]
    fn hash(&self) -> u64 {
        hash_bytes(self)
    }
    #[inline]
    fn same(&self, other: &Self) -> bool {
        str_eq(self, other)
    }
}

impl Hash for Str {
    #[inline]
    fn hash(&self) -> u64 {
        hash_bytes(self)
    }
    #[inline]
    fn same(&self, other: &Self) -> bool {
        str_eq(self, other)
    }
}

// Native blood2rs uses String for owned Blood text. Borrowed probes must hash
// identically to either owned text representation, including embedded NUL.
impl Hash for String {
    #[inline]
    fn hash(&self) -> u64 {
        Hash::hash(self.as_str())
    }
    #[inline]
    fn same(&self, other: &Self) -> bool {
        Hash::same(self.as_str(), other.as_str())
    }
}

#[inline]
pub(super) fn slice_hash_fnv<T: Hash>(xs: &[T]) -> u64 {
    {
        let (mut i, mut h): (u64, u64) = (0, FNV_BASIS);
        loop {
            if i < xs.len() as u64 {
                {
                    (i, h) = (i + 1, fnv_mix_word(h, Hash::hash(&xs[i as usize])));
                    continue;
                };
            } else {
                break h;
            }
        }
    }
}

#[inline]
pub(super) fn slice_pack_u32_le<T: Hash>(xs: &[T], at: u64, hi: &mut u64) -> u64 {
    let w = &xs[at as usize..at.wrapping_add(4) as usize];
    let b0: u64 = Hash::hash(&w[0]);
    let b1: u64 = Hash::hash(&w[1]);
    let b2: u64 = Hash::hash(&w[2]);
    let b3: u64 = Hash::hash(&w[3]);
    *hi |= (b0 | b1 | b2 | b3) >> 8;
    (b0 & 0xff) | ((b1 & 0xff) << 8) | ((b2 & 0xff) << 16) | ((b3 & 0xff) << 24)
}

#[inline]
pub(super) fn slice_pack_u64_le<T: Hash>(xs: &[T], at: u64, hi: &mut u64) -> u64 {
    let w = &xs[at as usize..at.wrapping_add(8) as usize];
    let b0: u64 = Hash::hash(&w[0]);
    let b1: u64 = Hash::hash(&w[1]);
    let b2: u64 = Hash::hash(&w[2]);
    let b3: u64 = Hash::hash(&w[3]);
    let b4: u64 = Hash::hash(&w[4]);
    let b5: u64 = Hash::hash(&w[5]);
    let b6: u64 = Hash::hash(&w[6]);
    let b7: u64 = Hash::hash(&w[7]);
    *hi |= (b0 | b1 | b2 | b3 | b4 | b5 | b6 | b7) >> 8;
    (b0 & 0xff)
        | ((b1 & 0xff) << 8)
        | ((b2 & 0xff) << 16)
        | ((b3 & 0xff) << 24)
        | ((b4 & 0xff) << 32)
        | ((b5 & 0xff) << 40)
        | ((b6 & 0xff) << 48)
        | ((b7 & 0xff) << 56)
}

/// Hashes `xs` from its items' hashes: byte-valued slices (`[u8]`, `Vec<u8>`) fold 8-byte words
/// through [[wy_fold]] identically to `str`, while wider item slices fold 64-bit item hashes
/// with FNV-1a from `std.hash.FNV_BASIS`.
pub fn slice_hash<T: Hash>(xs: &[T]) -> u64 {
    if std::mem::size_of::<T>() as u64 != 1 {
        return slice_hash_fnv::<T>(xs);
    }
    let n: u64 = xs.len() as u64;
    if n == 0 {
        return 0;
    }
    let mut hi: u64 = 0;
    let out: u64 = if n >= 8 {
        if n <= 16 {
            let a: u64 = slice_pack_u64_le::<T>(xs, 0, &mut hi);
            let b: u64 = slice_pack_u64_le::<T>(xs, n.wrapping_sub(8), &mut hi);
            hash_short8(a, b, n)
        } else {
            let w0: u64 = slice_pack_u64_le::<T>(xs, 0, &mut hi);
            let w1: u64 = slice_pack_u64_le::<T>(xs, 8, &mut hi);
            let mut h: u64 = wy_fold(w0, w1, n);
            let mut at: u64 = 16;
            while at.wrapping_add(8) <= n {
                let wk: u64 = slice_pack_u64_le::<T>(xs, at, &mut hi);
                h = wy_fold(h ^ wk, at, n);
                at = at.wrapping_add(8);
            }
            if at < n {
                let wt: u64 = slice_pack_u64_le::<T>(xs, n.wrapping_sub(8), &mut hi);
                h = wy_fold(h ^ wt, at, n);
            }
            h
        }
    } else if n >= 4 {
        let lo: u64 = slice_pack_u32_le::<T>(xs, 0, &mut hi);
        let b: u64 = slice_pack_u32_le::<T>(xs, n.wrapping_sub(4), &mut hi);
        hash_short4(lo as u32, b as u32, n)
    } else {
        let b0: u64 = Hash::hash(&xs[0]);
        let bm: u64 = Hash::hash(&xs[(n >> 1) as usize]);
        let bl: u64 = Hash::hash(&xs[n.wrapping_sub(1) as usize]);
        hi = (b0 | bm | bl) >> 8;
        hash_short1_3(b0 as u8, bm as u8, bl as u8, n)
    };
    if hi == 0 {
        out
    } else {
        slice_hash_fnv::<T>(xs)
    }
}

impl<T: Hash> Hash for [T] {
    #[inline]
    fn hash(&self) -> u64 {
        slice_hash::<T>(self)
    }
}

// By hand: for the types of tests that derive their hash and have an array.
impl<T: Hash, const N: usize> Hash for [T; N] {
    #[inline]
    fn hash(&self) -> u64 {
        slice_hash::<T>(self)
    }
}

pub(super) const TUPLE_WY_1: u64 = 0x4775_63b5_d809_4cf4;

pub(super) const TUPLE_WY_2: u64 = 0x2eca_7794_e435_a2cc;

pub(super) const TUPLE_WY_3: u64 = 0xf8ef_78a8_0d8a_28ec;

impl<A: Hash, B: Hash> Hash for (A, B) {
    #[inline]
    fn hash(&self) -> u64 {
        wy_fold(Hash::hash(&self.0), Hash::hash(&self.1), TUPLE_WY_1)
    }
}

impl<A: Hash, B: Hash, C: Hash> Hash for (A, B, C) {
    #[inline]
    fn hash(&self) -> u64 {
        let h0 = wy_fold(Hash::hash(&self.0), Hash::hash(&self.1), TUPLE_WY_1);
        wy_fold(h0, Hash::hash(&self.2), TUPLE_WY_2)
    }
}

impl<A: Hash, B: Hash, C: Hash, D: Hash> Hash for (A, B, C, D) {
    #[inline]
    fn hash(&self) -> u64 {
        let h0 = wy_fold(Hash::hash(&self.0), Hash::hash(&self.1), TUPLE_WY_1);
        let h1 = wy_fold(h0, Hash::hash(&self.2), TUPLE_WY_2);
        wy_fold(h1, Hash::hash(&self.3), TUPLE_WY_3)
    }
}

impl<T: Hash> Hash for Vec<T> {
    #[inline]
    fn hash(&self) -> u64 {
        Hash::hash(self.as_slice())
    }
}
