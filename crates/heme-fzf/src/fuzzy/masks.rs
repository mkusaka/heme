//! Where a byte occurs in a short text, as bits. Bit `i` stands for byte `i`.
use crate::simd::{V32, load};

/// A byte to look for. `alpha` accepts both cases of a letter, which is given in lower case.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Key {
    pub byte: u8,
    pub alpha: bool,
}

impl Key {
    pub fn new(byte: u8, folded: bool) -> Key {
        let alpha = folded && byte.is_ascii_alphabetic();
        Key {
            byte: if alpha { byte | 0x20 } else { byte },
            alpha,
        }
    }
    pub fn exact(byte: u8) -> Key {
        Key { byte, alpha: false }
    }
    #[inline(always)]
    pub fn hits(self, b: u8) -> bool {
        (if self.alpha { b | 0x20 } else { b }) == self.byte
    }
    /// Whether a non-ASCII character folds to this one, too: `ſ` to `s` and `K` to `k`.
    #[inline(always)]
    pub fn folds_wide(self) -> bool {
        self.alpha && matches!(self.byte, b's' | b'k')
    }
}

/// A set of positions.
pub trait Bits: Copy + PartialEq {
    const NONE: Self;
    const ALL: Self;
    fn both(self, o: Self) -> Self;
    /// The lowest and the highest position; there is one.
    fn lowest(self) -> usize;
    fn highest(self) -> usize;
    fn without_lowest(self) -> Self;
    /// The positions from `at` on, or before `at`.
    fn since(at: usize) -> Self;
    fn before(at: usize) -> Self;
}

macro_rules! bits {
    ($t:ty) => {
        impl Bits for $t {
            const NONE: Self = 0;
            const ALL: Self = <$t>::MAX;
            #[inline(always)]
            fn both(self, o: Self) -> Self {
                self & o
            }
            #[inline(always)]
            fn lowest(self) -> usize {
                self.trailing_zeros() as usize
            }
            #[inline(always)]
            fn highest(self) -> usize {
                (<$t>::BITS - 1 - self.leading_zeros()) as usize
            }
            #[inline(always)]
            fn without_lowest(self) -> Self {
                self & self.wrapping_sub(1)
            }
            #[inline(always)]
            fn since(at: usize) -> Self {
                if at >= <$t>::BITS as usize {
                    0
                } else {
                    <$t>::MAX << at
                }
            }
            #[inline(always)]
            fn before(at: usize) -> Self {
                !<Self as Bits>::since(at)
            }
        }
    };
}
bits!(u64);
bits!(u128);

/// A loaded text of at most as many bytes as `Bits` has positions.
pub trait Masks: Copy {
    type Bits: Bits;
    fn of(&self, k: Key) -> Self::Bits;
    fn non_ascii(&self) -> bool;
}

/// Vectors with their bytes in lower case, more or less: the bit that tells the case is set.
#[derive(Clone, Copy)]
struct Lanes {
    raw: V32,
    low: V32,
}

impl Lanes {
    #[inline(always)]
    fn new(raw: V32) -> Lanes {
        Lanes {
            raw,
            low: raw.or(V32::splat(0x20)),
        }
    }
    #[inline(always)]
    fn of(&self, k: Key) -> u32 {
        let v = if k.alpha { self.low } else { self.raw };
        v.eq(V32::splat(k.byte)).mask()
    }
}

#[inline(always)]
fn high(v: V32) -> V32 {
    v.range(0x80, 0xff)
}

/// 32 to 64 bytes, as two vectors that may overlap.
#[derive(Clone, Copy)]
pub struct Wide {
    a: Lanes,
    b: Lanes,
    shift: u32,
}

impl Wide {
    #[inline(always)]
    pub fn new(d: &[u8]) -> Wide {
        let shift = d.len() - 32;
        Wide {
            a: Lanes::new(load(d, 0)),
            b: Lanes::new(load(d, shift)),
            shift: shift as u32,
        }
    }
    /// The 64 bytes from `at` on.
    #[inline(always)]
    pub fn at(d: &[u8], at: usize) -> Wide {
        Wide::new(&d[at..at + 64])
    }
    #[inline(always)]
    pub fn range(&self, lo: u8, hi: u8) -> u64 {
        let m = |v: V32| u64::from(v.range(lo, hi).mask());
        m(self.a.raw) | m(self.b.raw) << self.shift
    }
    /// Whether any byte at one of these positions is not ASCII.
    #[inline(always)]
    pub fn non_ascii_in(&self, valid: u64) -> bool {
        self.non_ascii() && self.range(0x80, 0xff) & valid != 0
    }
    /// Only the positions in `valid` count.
    #[inline(always)]
    pub fn within(self, valid: u64) -> Part {
        Part { all: self, valid }
    }
}

impl Masks for Wide {
    type Bits = u64;
    #[inline(always)]
    fn of(&self, k: Key) -> u64 {
        u64::from(self.a.of(k)) | u64::from(self.b.of(k)) << self.shift
    }
    #[inline(always)]
    fn non_ascii(&self) -> bool {
        high(self.a.raw.or(self.b.raw)).any()
    }
}

/// A line inside 64 loaded bytes.
#[derive(Clone, Copy)]
pub struct Part {
    all: Wide,
    valid: u64,
}

impl Masks for Part {
    type Bits = u64;
    #[inline(always)]
    fn of(&self, k: Key) -> u64 {
        self.all.of(k) & self.valid
    }
    #[inline(always)]
    fn non_ascii(&self) -> bool {
        self.all.non_ascii_in(self.valid)
    }
}

/// Up to 32 bytes, as two halves of one vector that may overlap.
#[derive(Clone, Copy)]
pub struct Narrow {
    v: Lanes,
    shift: u32,
    valid: u64,
}

impl Narrow {
    #[inline(always)]
    pub fn new(d: &[u8]) -> Narrow {
        let half = |d: &[u8]| -> [u8; 16] { d.try_into().expect("a slice of 16") };
        let n = d.len();
        if n < 16 {
            let mut b = [0; 16];
            b[..n].copy_from_slice(d);
            return Narrow {
                v: Lanes::new(V32::halves(&b, &b)),
                shift: 0,
                valid: (1 << n) - 1,
            };
        }
        Narrow {
            v: Lanes::new(V32::halves(&half(&d[..16]), &half(&d[n - 16..]))),
            shift: n as u32 - 16,
            valid: u64::MAX,
        }
    }
}

impl Masks for Narrow {
    type Bits = u64;
    #[inline(always)]
    fn of(&self, k: Key) -> u64 {
        let m = u64::from(self.v.of(k));
        (m & 0xffff | m >> 16 << self.shift) & self.valid
    }
    #[inline(always)]
    fn non_ascii(&self) -> bool {
        high(self.v.raw).any()
    }
}

/// 64 to 128 bytes.
#[derive(Clone, Copy)]
pub struct Double {
    a: Wide,
    b: Wide,
    shift: u32,
}

impl Double {
    #[inline(always)]
    pub fn new(d: &[u8]) -> Double {
        let shift = d.len() - 64;
        Double {
            a: Wide::at(d, 0),
            b: Wide::at(d, shift),
            shift: shift as u32,
        }
    }
}

impl Masks for Double {
    type Bits = u128;
    #[inline(always)]
    fn of(&self, k: Key) -> u128 {
        u128::from(self.a.of(k)) | u128::from(self.b.of(k)) << self.shift
    }
    #[inline(always)]
    fn non_ascii(&self) -> bool {
        self.a.non_ascii() || self.b.non_ascii()
    }
}

/// The first byte in `from..to` that `k` accepts.
#[inline(always)]
pub fn find(d: &[u8], from: usize, to: usize, k: Key) -> Option<usize> {
    let d = &d[..to];
    let mut at = from;
    if to.saturating_sub(from) < 256 {
        while to - at.min(to) >= 32 {
            let m = Lanes::new(load(d, at)).of(k);
            if m != 0 {
                return Some(at + m.trailing_zeros() as usize);
            }
            at += 32;
        }
        return (at..to).find(|i| k.hits(d[*i]));
    }
    let n = if k.alpha {
        memchr::memchr2(k.byte, k.byte ^ 0x20, &d[from..])
    } else {
        memchr::memchr(k.byte, &d[from..])
    };
    n.map(|n| from + n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check<M: Masks>(d: &[u8], m: M, get: impl Fn(M::Bits, usize) -> bool) {
        for k in [
            Key::new(b'a', true),
            Key::new(b'A', false),
            Key::exact(b'/'),
        ] {
            let bits = m.of(k);
            for (i, b) in d.iter().enumerate() {
                assert_eq!(get(bits, i), k.hits(*b), "{k:?} {i}");
            }
        }
        assert_eq!(m.non_ascii(), !d.is_ascii());
    }

    #[test]
    fn masks_show_every_byte() {
        for n in 0..=128usize {
            for wide in [false, true] {
                let mut d: Vec<u8> = (0..n).map(|i| b"aAbz/@`\0"[(i * 5 + i / 7) % 8]).collect();
                if wide && n > 0 {
                    d[n / 2] = 0xc3;
                }
                let bit = |m: u64, i| m >> i & 1 == 1;
                if n <= 32 {
                    check(&d, Narrow::new(&d), bit);
                    assert_eq!(Narrow::new(&d).of(Key::exact(0)) >> n.min(63), 0);
                }
                if (32..=64).contains(&n) {
                    check(&d, Wide::new(&d), bit);
                }
                if n >= 64 {
                    check(&d, Double::new(&d), |m, i| m >> i & 1 == 1);
                    let part = Wide::at(&d, 0).within((1 << 20) - 1);
                    check(&d[..20], part, bit);
                }
                for k in [Key::new(b'z', true), Key::exact(b'@')] {
                    let want = (3.min(n)..n).find(|i| k.hits(d[*i]));
                    assert_eq!(find(&d, 3.min(n), n, k), want);
                }
            }
        }
    }
}
