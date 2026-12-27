//! What a register can do. A lane of a comparison is all ones or all zeros.

/// A vector register, or several of them that work as one.
///
/// [`U8`](crate::U8) and the others are made for use, and this is what they are made of. Name it
/// only to be generic over the width. The names say how a register is split: `eq8` compares
/// bytes, and `add16` adds 16-bit lanes.
pub trait Raw: Copy {
    /// The number of bytes.
    const N: usize;
    /// `[u8; N]`.
    type Bytes: Copy + AsRef<[u8]> + AsMut<[u8]>;
    const ZERO: Self::Bytes;

    /// # Safety
    /// `N` bytes at `p` must be readable. They need no alignment.
    unsafe fn load(p: *const u8) -> Self;
    /// # Safety
    /// `N` bytes at `p` must be writable. They need no alignment.
    unsafe fn store(self, p: *mut u8);

    fn splat8(b: u8) -> Self;
    fn splat16(v: i16) -> Self;
    #[inline(always)]
    fn splat_u16(v: u16) -> Self {
        Self::splat16(v.cast_signed())
    }
    fn splat32(v: u32) -> Self;
    #[inline(always)]
    fn splat_i32(v: i32) -> Self {
        Self::splat32(v.cast_unsigned())
    }

    fn and(self, o: Self) -> Self;
    fn or(self, o: Self) -> Self;
    fn xor(self, o: Self) -> Self;
    /// `self & !o`.
    fn and_not(self, o: Self) -> Self;
    fn not(self) -> Self;
    /// The lanes of `yes` where this mask is set, and those of `no` elsewhere.
    fn select(self, yes: Self, no: Self) -> Self;

    fn add8(self, o: Self) -> Self;
    fn sub8(self, o: Self) -> Self;
    fn sat_add8(self, o: Self) -> Self;
    fn sat_sub8(self, o: Self) -> Self;
    fn min8(self, o: Self) -> Self;
    fn max8(self, o: Self) -> Self;
    fn eq8(self, o: Self) -> Self;
    /// Unsigned `self >= o`.
    fn ge8(self, o: Self) -> Self;
    /// Unsigned `self > o`.
    #[inline(always)]
    fn gt8(self, o: Self) -> Self {
        o.ge8(self).not()
    }
    /// Signed `self > o`.
    fn gt_i8(self, o: Self) -> Self;
    /// Shifts every byte right by `K`, which is below 8.
    fn shr8<const K: i32>(self) -> Self;
    /// Shifts every byte right by the amount in `by`, which is the same below 8 in every lane.
    fn shr8_by(self, by: Self) -> Self;
    fn popcount8(self) -> Self;

    fn add16(self, o: Self) -> Self;
    fn sub16(self, o: Self) -> Self;
    /// The lower 16 bits of every product.
    fn mul16(self, o: Self) -> Self;
    /// Shifts every 16-bit lane right by the amount in `by`, which is the same below 16 in every lane.
    fn shr16_by(self, by: Self) -> Self;
    /// The same to the left.
    fn shl16_by(self, by: Self) -> Self;
    /// Products of signed 16-bit lanes, added in pairs to 32-bit lanes.
    fn madd16(self, o: Self) -> Self;
    /// Signed.
    fn min16(self, o: Self) -> Self;
    /// Signed.
    fn max16(self, o: Self) -> Self;
    fn eq16(self, o: Self) -> Self;
    /// Signed.
    fn gt16(self, o: Self) -> Self;

    fn eq32(self, o: Self) -> Self;
    fn add32(self, o: Self) -> Self;
    fn sub32(self, o: Self) -> Self;
    /// The lower 32 bits of every product.
    fn mul32(self, o: Self) -> Self;

    /// Shifts every 32-bit lane left by the amount in `by`, which is the same below 32 in every lane.
    fn shl32_by(self, by: Self) -> Self;
    /// Shifts every 32-bit lane right by the amount in `by`, which is the same below 32 in every lane.
    fn shr32_by(self, by: Self) -> Self;

    /// Looks every byte of `index` up in the 16 bytes of `self` in the same block of 16. An index
    /// above 15 gives 0.
    fn swizzle(self, index: Self) -> Self;
    /// The same for indices that are all below 16, which x86-64 needs no extra step for.
    #[inline(always)]
    fn swizzle_low(self, index: Self) -> Self {
        self.swizzle(index)
    }
    /// The `N` bytes from `K` on of `prev` with `cur` behind it. `K` is at most `N`.
    fn alignr<const K: i32>(prev: Self, cur: Self) -> Self;

    /// The highest bit of every byte.
    fn bits(self) -> u64;
    /// One bit for every 32-bit lane of a mask.
    fn bits32(self) -> u32;
    /// Those of two registers, of at most 32 bytes each.
    #[inline(always)]
    fn bits2(a: Self, b: Self) -> u64 {
        a.bits() | b.bits() << Self::N
    }
    /// Those of four registers, of at most 16 bytes each.
    #[inline(always)]
    fn bits4(v: [Self; 4]) -> u64 {
        Self::bits2(v[0], v[1]) | Self::bits2(v[2], v[3]) << (2 * Self::N)
    }
    /// The first byte of a mask that is set, or `N` or more.
    #[inline(always)]
    fn first(self) -> usize {
        self.bits().trailing_zeros() as usize
    }
    /// Whether a mask is set anywhere.
    fn any(self) -> bool;
    /// Whether the highest bit of any byte is set.
    #[inline(always)]
    fn any_high(self) -> bool {
        self.bits() != 0
    }
    /// Whether a mask is set everywhere.
    fn all(self) -> bool;
    /// The sum of all bytes.
    fn sum8(self) -> u64;
    /// The sum of all 32-bit lanes. It wraps.
    fn sum32(self) -> u32;
    /// The number of bytes of a mask that are set.
    fn count(self) -> usize;
    /// Those of two registers.
    #[inline(always)]
    fn count2(a: Self, b: Self) -> usize {
        a.count() + b.count()
    }
    /// Those of four registers, of at most 16 bytes each.
    #[inline(always)]
    fn count4(v: [Self; 4]) -> usize {
        Self::count2(v[0], v[1]) + Self::count2(v[2], v[3])
    }
}

/// Two registers side by side.
#[derive(Clone, Copy, Debug)]
pub struct Two<R>(pub R, pub R);

macro_rules! each {
    ($($name:ident($($arg:ident),*);)*) => {$(
        #[inline(always)]
        fn $name(self $(, $arg: Self)*) -> Self {
            Two(self.0.$name($($arg.0),*), self.1.$name($($arg.1),*))
        }
    )*};
}

/// A register of which two can work as one.
pub trait Double: Raw {
    /// `[u8; 2 * N]`.
    type Bytes: Copy + AsRef<[u8]> + AsMut<[u8]>;
    const ZERO: <Self as Double>::Bytes;
}

impl<R: Double> Raw for Two<R> {
    const N: usize = 2 * R::N;
    type Bytes = <R as Double>::Bytes;
    const ZERO: Self::Bytes = <R as Double>::ZERO;

    #[inline(always)]
    unsafe fn load(p: *const u8) -> Self {
        // SAFETY: both halves are within the bytes that the caller promises.
        unsafe { Two(R::load(p), R::load(p.add(R::N))) }
    }
    #[inline(always)]
    unsafe fn store(self, p: *mut u8) {
        // SAFETY: both halves are within the bytes that the caller promises.
        unsafe {
            self.0.store(p);
            self.1.store(p.add(R::N));
        }
    }
    #[inline(always)]
    fn splat8(b: u8) -> Self {
        Two(R::splat8(b), R::splat8(b))
    }
    #[inline(always)]
    fn splat16(v: i16) -> Self {
        Two(R::splat16(v), R::splat16(v))
    }
    #[inline(always)]
    fn splat32(v: u32) -> Self {
        Two(R::splat32(v), R::splat32(v))
    }
    each! {
        and(o);
        or(o);
        xor(o);
        and_not(o);
        not();
        select(yes, no);
        add8(o);
        sub8(o);
        sat_add8(o);
        sat_sub8(o);
        min8(o);
        max8(o);
        eq8(o);
        ge8(o);
        gt8(o);
        gt_i8(o);
        shr8_by(by);
        popcount8();
        add16(o);
        sub16(o);
        mul16(o);
        shr16_by(by);
        shl16_by(by);
        madd16(o);
        min16(o);
        max16(o);
        eq16(o);
        gt16(o);
        eq32(o);
        add32(o);
        sub32(o);
        mul32(o);
        shl32_by(by);
        shr32_by(by);
        swizzle(index);
        swizzle_low(index);
    }
    #[inline(always)]
    fn shr8<const K: i32>(self) -> Self {
        Two(self.0.shr8::<K>(), self.1.shr8::<K>())
    }
    #[inline(always)]
    fn alignr<const K: i32>(prev: Self, cur: Self) -> Self {
        // Every half of the result is in two registers that follow each other.
        let all = [prev.0, prev.1, cur.0, cur.1];
        let at = K as usize / (R::N);
        let pick = |i: usize| all[i.min(3)];
        let half = |i: usize| shift::<R>(pick(at + i), pick(at + i + 1), K % R::N as i32);
        Two(half(0), half(1))
    }
    #[inline(always)]
    fn bits(self) -> u64 {
        R::bits2(self.0, self.1)
    }
    #[inline(always)]
    fn bits32(self) -> u32 {
        self.0.bits32() | self.1.bits32() << (R::N / 4)
    }
    #[inline(always)]
    fn bits2(a: Self, b: Self) -> u64 {
        R::bits4([a.0, a.1, b.0, b.1])
    }
    #[inline(always)]
    fn any(self) -> bool {
        self.0.or(self.1).any()
    }
    #[inline(always)]
    fn any_high(self) -> bool {
        self.0.or(self.1).any_high()
    }
    #[inline(always)]
    fn all(self) -> bool {
        self.0.and(self.1).all()
    }
    #[inline(always)]
    fn sum8(self) -> u64 {
        self.0.sum8() + self.1.sum8()
    }
    #[inline(always)]
    fn sum32(self) -> u32 {
        self.0.add32(self.1).sum32()
    }
    #[inline(always)]
    fn count(self) -> usize {
        R::count2(self.0, self.1)
    }
    #[inline(always)]
    fn count2(a: Self, b: Self) -> usize {
        R::count4([a.0, a.1, b.0, b.1])
    }
}

/// [`Raw::alignr`] for an amount that is a constant only after inlining.
#[inline(always)]
pub(crate) fn shift<R: Raw>(prev: R, cur: R, k: i32) -> R {
    macro_rules! arms {
        ($($k:literal)*) => {
            match k {
                0 => prev,
                $($k if $k <= R::N as i32 => R::alignr::<$k>(prev, cur),)*
                _ => cur,
            }
        };
    }
    arms!(1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31)
}
