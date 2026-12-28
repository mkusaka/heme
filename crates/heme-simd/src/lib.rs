//! Byte vectors with the widths and operations of Blood's `std.simd`.
//!
//! [`U8x32`] is what most code uses. The build decides how it is made, as in Blood: AArch64 uses
//! two registers of NEON. x86-64 uses one register of AVX2 if the build is for a processor that
//! has it, such as with `-C target-cpu=x86-64-v3`, and two of SSE2 otherwise. All other processors
//! take one lane after the other. The results are the same everywhere.
//!
//! ```
//! use heme_simd::U8x32;
//! let text = b"one line of text\nand another one.";
//! let ends = U8x32::load(text, 0).eq(b'\n').bitmask();
//! assert_eq!(ends.trailing_zeros(), 16);
//! ```
mod raw;

#[cfg(target_arch = "aarch64")]
#[path = "neon.rs"]
mod arch;
#[cfg(target_arch = "x86_64")]
#[path = "x86.rs"]
mod arch;
#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
use scalar as arch;
#[cfg(any(test, not(any(target_arch = "aarch64", target_arch = "x86_64"))))]
mod scalar;

use arch::{R16, R32};
pub use raw::Raw;
use raw::{Double, Two};
use std::ops::{
    Add, AddAssign, BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, Mul, Not, Shl, Shr, Sub,
    SubAssign,
};

/// Whether [`U8x32`] is one register. Where it is two, a search that mostly ends early is better off
/// with [`U8x16`] at first.
pub const ONE_REGISTER_OF_32: bool = cfg!(all(target_arch = "x86_64", target_feature = "avx2"));

/// Whether [`U8::swizzle`] is an instruction. Without it a few comparisons are cheaper than a table.
pub const HAS_SWIZZLE: bool = cfg!(any(target_arch = "aarch64", target_feature = "ssse3"));

macro_rules! doubles {
    ($($raw:ty: $n:literal;)*) => {$(
        impl Double for $raw {
            type Bytes = [u8; $n];
            const ZERO: [u8; $n] = [0; $n];
        }
    )*};
}
doubles! {
    R16: 32;
    R32: 64;
}

macro_rules! types {
    ($($(#[$doc:meta])* $name:ident: $x16:ident $x32:ident $x64:ident $n16:literal $n32:literal $n64:literal;)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug)]
        pub struct $name<R>(R);
        #[doc = concat!($n16, " lanes.")]
        pub type $x16 = $name<R16>;
        #[doc = concat!($n32, " lanes.")]
        pub type $x32 = $name<R32>;
        #[doc = concat!($n64, " lanes.")]
        pub type $x64 = $name<Two<R32>>;

        impl<R: Raw> BitAnd for $name<R> {
            type Output = Self;
            #[inline(always)]
            fn bitand(self, o: Self) -> Self {
                $name(self.0.and(o.0))
            }
        }
        impl<R: Raw> BitOr for $name<R> {
            type Output = Self;
            #[inline(always)]
            fn bitor(self, o: Self) -> Self {
                $name(self.0.or(o.0))
            }
        }
        impl<R: Raw> BitXor for $name<R> {
            type Output = Self;
            #[inline(always)]
            fn bitxor(self, o: Self) -> Self {
                $name(self.0.xor(o.0))
            }
        }
        impl<R: Raw> Not for $name<R> {
            type Output = Self;
            #[inline(always)]
            fn not(self) -> Self {
                $name(self.0.not())
            }
        }
        impl<R: Raw> BitAndAssign for $name<R> {
            #[inline(always)]
            fn bitand_assign(&mut self, o: Self) {
                *self = *self & o;
            }
        }
        impl<R: Raw> BitOrAssign for $name<R> {
            #[inline(always)]
            fn bitor_assign(&mut self, o: Self) {
                *self = *self | o;
            }
        }
        impl<R: Raw> $name<R> {
            /// `self & !o`, in one instruction.
            #[inline(always)]
            pub fn and_not(self, o: Self) -> Self {
                $name(self.0.and_not(o.0))
            }
        }
    )*};
}
types! {
    /// Unsigned bytes. Additions and subtractions wrap.
    U8: U8x16 U8x32 U8x64 16 32 64;
    /// Signed bytes.
    I8: I8x16 I8x32 I8x64 16 32 64;
    /// Signed 16-bit lanes. Additions, subtractions and products wrap.
    I16: I16x8 I16x16 I16x32 8 16 32;
    /// Unsigned 16-bit lanes. Additions and products wrap.
    U16: U16x8 U16x16 U16x32 8 16 32;
    /// 32-bit lanes. Additions, subtractions and products wrap.
    U32: U32x4 U32x8 U32x16 4 8 16;
    /// Signed 32-bit lanes, the result of [`I16::madd`].
    I32: I32x4 I32x8 I32x16 4 8 16;
    /// The result of a comparison of bytes.
    M8: M8x16 M8x32 M8x64 16 32 64;
    /// The result of a comparison of 16-bit lanes.
    M16: M16x8 M16x16 M16x32 8 16 32;
    /// The result of a comparison of 32-bit lanes.
    M32: M32x4 M32x8 M32x16 4 8 16;
}

/// Panics unless `n` items start at `at` in a slice of `len`. `len - n` stays the same in a loop, so this is one comparison
/// for each round. A slice `d[at..at + n]` also has to check that the sum does not wrap.
#[inline(always)]
fn check(len: usize, at: usize, n: usize) {
    if len < n || at > len - n {
        outside(len, at, n);
    }
}

#[cold]
#[inline(never)]
fn outside(len: usize, at: usize, n: usize) -> ! {
    panic!("{n} lanes at {at} run past the end of a slice of length {len}")
}

/// Loads from `d[at..]`. Panics unless all bytes are there.
#[inline(always)]
fn load<R: Raw>(d: &[u8], at: usize) -> R {
    check(d.len(), at, R::N);
    // SAFETY: `N` bytes start at `at`.
    unsafe { R::load(d.as_ptr().add(at)) }
}

macro_rules! bytes {
    ($($name:ident $x16:ident $x32:ident $x64:ident $lane:ty;)*) => {$(
        impl<R: Raw> $name<R> {
            /// The number of lanes.
            pub const LANES: usize = R::N;

            #[inline(always)]
            pub fn splat(b: $lane) -> Self {
                $name(R::splat8(b as u8))
            }
            /// The bytes at `at`. Panics if they run past the end of `d`.
            #[inline(always)]
            pub fn load(d: &[u8], at: usize) -> Self {
                $name(load(d, at))
            }
            /// Overwrites the bytes at `at`. Panics if they run past the end of `d`.
            #[inline(always)]
            pub fn store(self, d: &mut [u8], at: usize) {
                check(d.len(), at, R::N);
                // SAFETY: `N` bytes start at `at`.
                unsafe { self.0.store(d.as_mut_ptr().add(at)) }
            }
        }
        bytes!(@array $name $x16 16 $lane);
        bytes!(@array $name $x32 32 $lane);
        bytes!(@array $name $x64 64 $lane);
        impl<R: Raw> From<$lane> for $name<R> {
            #[inline(always)]
            fn from(b: $lane) -> Self {
                $name::splat(b)
            }
        }
    )*};
    (@array $name:ident $x:ident $n:literal $lane:ty) => {
        impl $x {
            /// Lane `i`. Panics if there is none.
            #[inline(always)]
            pub fn lane(self, i: usize) -> $lane {
                self.to_array()[i]
            }
            #[inline(always)]
            pub fn from_array(b: [$lane; $n]) -> $x {
                // SAFETY: the array has as many bytes as the vector.
                $name(unsafe { Raw::load(b.as_ptr().cast()) })
            }
            #[inline(always)]
            pub fn to_array(self) -> [$lane; $n] {
                let mut b = [0; $n];
                // SAFETY: the array has as many bytes as the vector.
                unsafe { self.0.store(b.as_mut_ptr().cast()) };
                b
            }
        }
    };
}
bytes! {
    U8 U8x16 U8x32 U8x64 u8;
    I8 I8x16 I8x32 I8x64 i8;
}

impl<R: Raw> U8<R> {
    /// The bytes at `at`, of which at least as many as are left are there. The rest is `pad`.
    #[inline(always)]
    pub fn load_tail(d: &[u8], at: usize, pad: u8) -> Self {
        let rest = &d[at..];
        if rest.len() >= R::N {
            return U8::load(rest, 0);
        }
        let mut b = R::ZERO;
        b.as_mut().fill(pad);
        b.as_mut()[..rest.len()].copy_from_slice(rest);
        U8::load(b.as_ref(), 0)
    }
    /// Repeats a table of 16 bytes for [`U8::swizzle`].
    #[inline(always)]
    pub fn table(t: &[u8; 16]) -> Self {
        let mut b = R::ZERO;
        for part in b.as_mut().as_chunks_mut::<16>().0 {
            *part = *t;
        }
        U8::load(b.as_ref(), 0)
    }

    #[inline(always)]
    pub fn eq(self, o: impl Into<Self>) -> M8<R> {
        M8(self.0.eq8(o.into().0))
    }
    #[inline(always)]
    pub fn ge(self, o: impl Into<Self>) -> M8<R> {
        M8(self.0.ge8(o.into().0))
    }
    #[inline(always)]
    pub fn le(self, o: impl Into<Self>) -> M8<R> {
        M8(o.into().0.ge8(self.0))
    }
    #[inline(always)]
    pub fn gt(self, o: impl Into<Self>) -> M8<R> {
        M8(self.0.gt8(o.into().0))
    }
    #[inline(always)]
    pub fn lt(self, o: impl Into<Self>) -> M8<R> {
        M8(o.into().0.gt8(self.0))
    }
    /// Lanes `x` with `lo <= x <= hi`.
    #[inline(always)]
    pub fn in_range(self, lo: u8, hi: u8) -> M8<R> {
        assert!(lo <= hi);
        (self - U8::splat(lo)).le(hi - lo)
    }
    /// Lanes that have any of `bits`.
    #[inline(always)]
    pub fn has(self, bits: u8) -> M8<R> {
        !(self & U8::splat(bits)).eq(0)
    }
    /// Lanes from 128 on.
    #[inline(always)]
    pub fn high(self) -> M8<R> {
        M8(R::splat8(0).gt_i8(self.0))
    }

    #[inline(always)]
    pub fn min(self, o: Self) -> Self {
        U8(self.0.min8(o.0))
    }
    #[inline(always)]
    pub fn max(self, o: Self) -> Self {
        U8(self.0.max8(o.0))
    }
    #[inline(always)]
    pub fn sat_add(self, o: Self) -> Self {
        U8(self.0.sat_add8(o.0))
    }
    #[inline(always)]
    pub fn sat_sub(self, o: Self) -> Self {
        U8(self.0.sat_sub8(o.0))
    }
    /// Shifts every lane right by `K`, which is below 8.
    #[inline(always)]
    pub fn shr<const K: i32>(self) -> Self {
        U8(self.0.shr8::<K>())
    }
    /// The number of bits that are set in every lane.
    #[inline(always)]
    pub fn popcount(self) -> Self {
        U8(self.0.popcount8())
    }
    /// The sum of all lanes, wrapped.
    #[inline(always)]
    pub fn reduce_add(self) -> u8 {
        self.sum() as u8
    }
    /// The sum of all lanes.
    #[inline(always)]
    pub fn sum(self) -> u64 {
        self.0.sum8()
    }
    /// Whether any lane is from 128 on, which is cheaper than [`U8::high`].
    #[inline(always)]
    pub fn any_high(self) -> bool {
        self.0.any_high()
    }
    /// Whether any lane is not zero.
    #[inline(always)]
    pub fn any(self) -> bool {
        !self.eq(0).all()
    }

    /// Looks every lane of `index` up in this table. Each block of 16 lanes has the table that is
    /// at the same place. An index above 15 gives 0.
    #[inline(always)]
    pub fn swizzle(self, index: Self) -> Self {
        U8(self.0.swizzle(index.0))
    }
    /// Looks up the lower four bits of every lane.
    #[inline(always)]
    pub fn low_nibbles(self, table: Self) -> Self {
        U8(table.0.swizzle_low((self & U8::splat(15)).0))
    }
    /// Looks up the upper four bits of every lane.
    #[inline(always)]
    pub fn high_nibbles(self, table: Self) -> Self {
        U8(table.0.swizzle_low(self.shr::<4>().0))
    }
    /// The bytes from `K` on of `prev` with `cur` behind it.
    #[inline(always)]
    pub fn alignr<const K: i32>(prev: Self, cur: Self) -> Self {
        U8(R::alignr::<K>(prev.0, cur.0))
    }
    /// Lowers `A..=Z` and leaves all other bytes alone.
    #[inline(always)]
    pub fn to_ascii_lower(self) -> Self {
        self | self.in_range(b'A', b'Z').select_u8(0x20, 0)
    }
}

/// For every set of eight lanes, those lanes moved to the front.
static COMPRESS: [[u8; 8]; 256] = {
    let mut table = [[0x80; 8]; 256];
    let mut set = 0;
    while set < 256 {
        let (mut to, mut from) = (0, 0);
        while from < 8 {
            if set >> from & 1 != 0 {
                table[set][to] = from as u8;
                to += 1;
            }
            from += 1;
        }
        set += 1;
    }
    table
};

/// Takes the lanes from eight on to right behind the first `n`.
static CLOSE_GAP: [[u8; 16]; 9] = {
    let mut table = [[0x80; 16]; 9];
    let mut n = 0;
    while n <= 8 {
        let mut i = 0;
        while i < n + 8 {
            table[n][i] = if i < n { i } else { i - n + 8 } as u8;
            i += 1;
        }
        n += 1;
    }
    table
};

/// Moves the bytes that `keep` has to the front.
#[inline(always)]
pub fn compress8(b: [u8; 8], keep: u8) -> [u8; 8] {
    if !HAS_SWIZZLE {
        let (mut to, mut n) = ([0; 9], 0);
        for (i, b) in b.into_iter().enumerate() {
            to[n] = b;
            n += usize::from(keep >> i & 1);
        }
        return *to.first_chunk().expect("nine bytes");
    }
    let low = |b: &[u8; 8]| -> U8x16 { U8(arch::halves(b, &[0; 8])) };
    let kept = low(&b)
        .swizzle(low(&COMPRESS[usize::from(keep)]))
        .to_array();
    *kept.first_chunk().expect("sixteen bytes")
}

impl U8x32 {
    /// The bytes one earlier in the text, where `before` is the block in front of this one.
    #[inline(always)]
    pub fn after1(self, before: U8x32) -> U8x32 {
        U8x32::alignr::<31>(before, self)
    }
    /// The bytes two earlier in the text, where `before` is the block in front of this one.
    #[inline(always)]
    pub fn after2(self, before: U8x32) -> U8x32 {
        U8x32::alignr::<30>(before, self)
    }
    /// The first half.
    #[inline(always)]
    pub fn low(self) -> U8x16 {
        U8(arch::low(self.0))
    }
}
impl M8x32 {
    /// The first half.
    #[inline(always)]
    pub fn low(self) -> M8x16 {
        M8(arch::low(self.0))
    }
    /// Both, with `self` first.
    #[inline(always)]
    pub fn join(self, o: M8x32) -> M8x64 {
        M8(Two(self.0, o.0))
    }
}

impl U8x16 {
    /// Both, with `o` behind this one.
    #[inline(always)]
    pub fn join(self, o: U8x16) -> U8x32 {
        U8(arch::join(self.0, o.0))
    }
    /// Moves the lanes that `keep` has to the front. The rest is zero.
    #[inline(always)]
    pub fn compress(self, keep: u16) -> U8x16 {
        if !HAS_SWIZZLE {
            let (from, mut to) = (self.to_array(), [0; 32]);
            let mut n = 0;
            for (i, b) in from.into_iter().enumerate() {
                to[n] = b;
                n += usize::from(keep >> i & 1);
            }
            to[n] = 0;
            return U8x16::load(&to, 0);
        }
        let [low, high] = keep.to_le_bytes();
        // Every half by itself, then the upper one moves down behind the lower one.
        let places = arch::halves(&COMPRESS[usize::from(low)], &COMPRESS[usize::from(high)]);
        let upper = U8x16::from_array(0x0808_0808_0808_0808_u128.rotate_left(64).to_le_bytes());
        let halves = self.swizzle(U8(places) + upper);
        halves.swizzle(U8x16::from_array(CLOSE_GAP[low.count_ones() as usize]))
    }
}

impl<R: Raw> Add for U8<R> {
    type Output = Self;
    #[inline(always)]
    fn add(self, o: Self) -> Self {
        U8(self.0.add8(o.0))
    }
}
impl<R: Raw> Sub for U8<R> {
    type Output = Self;
    #[inline(always)]
    fn sub(self, o: Self) -> Self {
        U8(self.0.sub8(o.0))
    }
}
impl<R: Raw> Shr for U8<R> {
    type Output = Self;
    /// Every lane of `by` must hold the same amount below 8. [`U8::shr`] is for constants.
    #[inline(always)]
    fn shr(self, by: Self) -> Self {
        U8(self.0.shr8_by(by.0))
    }
}
impl<R: Raw> AddAssign for U8<R> {
    #[inline(always)]
    fn add_assign(&mut self, o: Self) {
        *self = *self + o;
    }
}
impl<R: Raw> SubAssign for U8<R> {
    #[inline(always)]
    fn sub_assign(&mut self, o: Self) {
        *self = *self - o;
    }
}

impl<R: Raw> I8<R> {
    /// The same bits as signed lanes.
    #[inline(always)]
    pub fn from_u8(v: U8<R>) -> Self {
        I8(v.0)
    }
    #[inline(always)]
    pub fn eq(self, o: impl Into<Self>) -> M8<R> {
        M8(self.0.eq8(o.into().0))
    }
    #[inline(always)]
    pub fn gt(self, o: impl Into<Self>) -> M8<R> {
        M8(self.0.gt_i8(o.into().0))
    }
    #[inline(always)]
    pub fn lt(self, o: impl Into<Self>) -> M8<R> {
        M8(o.into().0.gt_i8(self.0))
    }
}

macro_rules! masks {
    ($($name:ident $of:ident $lane:ty;)*) => {$(
        impl<R: Raw> $name<R> {
            #[inline(always)]
            pub fn any(self) -> bool {
                self.0.any()
            }
            #[inline(always)]
            pub fn all(self) -> bool {
                self.0.all()
            }
            /// The lanes of `yes` where this is set, and those of `no` elsewhere.
            #[inline(always)]
            pub fn select(self, yes: $of<R>, no: $of<R>) -> $of<R> {
                $of(self.0.select(yes.0, no.0))
            }
        }
    )*};
}
masks! {
    M8 U8 u8;
    M16 I16 i16;
    M32 U32 u32;
}

impl<R: Raw> M8<R> {
    /// `yes` where this is set, and `no` elsewhere.
    #[inline(always)]
    pub fn select_u8(self, yes: u8, no: u8) -> U8<R> {
        if no == 0 {
            return U8(self.0.and(R::splat8(yes)));
        }
        self.select(U8::splat(yes), U8::splat(no))
    }
    /// All ones where this is set, and zero elsewhere.
    #[inline(always)]
    pub fn to_u8(self) -> U8<R> {
        U8(self.0)
    }
    /// The number of lanes that are set.
    #[inline(always)]
    pub fn count(self) -> usize {
        self.0.count()
    }
    /// The first lane that is set.
    #[inline(always)]
    pub fn first(self) -> Option<usize> {
        Some(self.0.first()).filter(|i| *i < R::N)
    }
}

macro_rules! bitmasks {
    ($($t:ident $n:literal $bits:ty;)*) => {$(
        impl $t {
            /// Sets the lanes that are `true`.
            #[inline(always)]
            pub fn from_array(lanes: [bool; $n]) -> Self {
                M8(load(&lanes.map(|set| u8::from(set).wrapping_neg()), 0))
            }
            /// Bit `i` is set if lane `i` is.
            #[inline(always)]
            pub fn bitmask(self) -> $bits {
                self.0.bits() as $bits
            }
        }
    )*};
}
bitmasks! {
    M8x16 16 u32;
    M8x32 32 u32;
    M8x64 64 u64;
}

macro_rules! words {
    ($($name:ident $mask:ident $lane:ty, $splat:ident $eq:ident $size:literal: $($x:ident $n:literal)*;)*) => {$(
        impl<R: Raw> $name<R> {
            /// The number of lanes.
            pub const LANES: usize = R::N / $size;

            #[inline(always)]
            pub fn splat(v: $lane) -> Self {
                $name(R::$splat(v))
            }
            /// The lanes at `at`. Panics if they run past the end of `d`.
            #[inline(always)]
            pub fn load(d: &[$lane], at: usize) -> Self {
                check(d.len(), at, Self::LANES);
                // SAFETY: as many lanes as the vector has start at `at`.
                $name(unsafe { R::load(d.as_ptr().add(at).cast()) })
            }
            /// Overwrites the lanes at `at`. Panics if they run past the end of `d`.
            #[inline(always)]
            pub fn store(self, d: &mut [$lane], at: usize) {
                check(d.len(), at, Self::LANES);
                // SAFETY: as many lanes as the vector has start at `at`.
                unsafe { self.0.store(d.as_mut_ptr().add(at).cast()) }
            }
            #[inline(always)]
            pub fn eq(self, o: Self) -> $mask<R> {
                $mask(self.0.$eq(o.0))
            }
        }
        $(impl $x {
            /// Lane `i`. Panics if there is none.
            #[inline(always)]
            pub fn lane(self, i: usize) -> $lane {
                self.to_array()[i]
            }
            #[inline(always)]
            pub fn from_array(v: [$lane; $n]) -> $x {
                $name::load(&v, 0)
            }
            #[inline(always)]
            pub fn to_array(self) -> [$lane; $n] {
                let mut v = [0; $n];
                self.store(&mut v, 0);
                v
            }
        })*
    )*};
}
words! {
    I16 M16 i16, splat16 eq16 2: I16x8 8 I16x16 16 I16x32 32;
    U16 M16 u16, splat_u16 eq16 2: U16x8 8 U16x16 16 U16x32 32;
    U32 M32 u32, splat32 eq32 4: U32x4 4 U32x8 8 U32x16 16;
    I32 M32 i32, splat_i32 eq32 4: I32x4 4 I32x8 8 I32x16 16;
}

impl<R: Raw> M32<R> {
    /// Bit `i` is set if lane `i` is.
    #[inline(always)]
    pub fn bitmask(self) -> u32 {
        self.0.bits32()
    }
}
impl<R: Raw> U32<R> {
    /// The lanes from the bytes at `at`, in the byte order of the target. Panics if they run past
    /// the end of `d`.
    #[inline(always)]
    pub fn load_bytes(d: &[u8], at: usize) -> Self {
        U32(load(d, at))
    }
    /// Overwrites the bytes at `at`, in the byte order of the target. Panics if they run past the end
    /// of `d`.
    #[inline(always)]
    pub fn store_bytes(self, d: &mut [u8], at: usize) {
        U8(self.0).store(d, at);
    }
    /// The sum of all lanes. It wraps.
    #[inline(always)]
    pub fn reduce_add(self) -> u32 {
        self.0.sum32()
    }
}
impl<R: Raw> I32<R> {
    /// The sum of all lanes. It wraps.
    #[inline(always)]
    pub fn reduce_add(self) -> i32 {
        self.0.sum32().cast_signed()
    }
}
impl<R: Raw> Add for I32<R> {
    type Output = Self;
    #[inline(always)]
    fn add(self, o: Self) -> Self {
        I32(self.0.add32(o.0))
    }
}

impl<R: Raw> U16<R> {
    /// The lanes from the bytes at `at`, in the byte order of the target. Panics if they run past
    /// the end of `d`.
    #[inline(always)]
    pub fn load_bytes(d: &[u8], at: usize) -> Self {
        U16(load(d, at))
    }
    /// Overwrites the bytes at `at`, in the byte order of the target. Panics if they run past the end
    /// of `d`.
    #[inline(always)]
    pub fn store_bytes(self, d: &mut [u8], at: usize) {
        U8(self.0).store(d, at);
    }
    /// The same bits as bytes.
    #[inline(always)]
    pub fn to_u8(self) -> U8<R> {
        U8(self.0)
    }
    /// The same bits as lanes of 32 bits.
    #[inline(always)]
    pub fn to_u32(self) -> U32<R> {
        U32(self.0)
    }
}
impl<R: Raw> U8<R> {
    /// The same bits as lanes of 16 bits.
    #[inline(always)]
    pub fn to_u16(self) -> U16<R> {
        U16(self.0)
    }
}
impl<R: Raw> M16<R> {
    /// The lanes of `yes` where this is set, and those of `no` elsewhere.
    #[inline(always)]
    pub fn select_u16(self, yes: U16<R>, no: U16<R>) -> U16<R> {
        U16(self.0.select(yes.0, no.0))
    }
}
impl<R: Raw> Add for U16<R> {
    type Output = Self;
    #[inline(always)]
    fn add(self, o: Self) -> Self {
        U16(self.0.add16(o.0))
    }
}
impl<R: Raw> Mul for U16<R> {
    type Output = Self;
    #[inline(always)]
    fn mul(self, o: Self) -> Self {
        U16(self.0.mul16(o.0))
    }
}
/// Every lane by the amount in the first lane of the right side, below 16. The other lanes hold the
/// same amount.
impl<R: Raw> Shr for U16<R> {
    type Output = Self;
    #[inline(always)]
    fn shr(self, by: Self) -> Self {
        U16(self.0.shr16_by(by.0))
    }
}
/// As for `>>`.
impl<R: Raw> Shl for U16<R> {
    type Output = Self;
    #[inline(always)]
    fn shl(self, by: Self) -> Self {
        U16(self.0.shl16_by(by.0))
    }
}

macro_rules! add_assign {
    ($($name:ident)*) => {$(
        impl<R: Raw> AddAssign for $name<R> {
            #[inline(always)]
            fn add_assign(&mut self, o: Self) {
                *self = *self + o;
            }
        }
    )*};
}
add_assign! { I16 U16 I32 U32 }

impl<R: Raw> Add for U32<R> {
    type Output = Self;
    #[inline(always)]
    fn add(self, o: Self) -> Self {
        U32(self.0.add32(o.0))
    }
}
impl<R: Raw> Sub for U32<R> {
    type Output = Self;
    #[inline(always)]
    fn sub(self, o: Self) -> Self {
        U32(self.0.sub32(o.0))
    }
}
impl<R: Raw> U32<R> {
    /// Rotates every lane left by `n`, from 1 to 31.
    #[inline(always)]
    pub fn rotate_left(self, n: u32) -> Self {
        (self << U32::splat(n)) | (self >> U32::splat(32 - n))
    }
}
/// Every lane by the amount in the first lane of the right side, below 32. The other lanes hold the
/// same amount.
impl<R: Raw> Shl for U32<R> {
    type Output = Self;
    #[inline(always)]
    fn shl(self, by: Self) -> Self {
        U32(self.0.shl32_by(by.0))
    }
}
/// As for [`Shl`](#impl-Shl-for-U32<R>).
impl<R: Raw> Shr for U32<R> {
    type Output = Self;
    #[inline(always)]
    fn shr(self, by: Self) -> Self {
        U32(self.0.shr32_by(by.0))
    }
}
impl<R: Raw> Mul for U32<R> {
    type Output = Self;
    #[inline(always)]
    fn mul(self, o: Self) -> Self {
        U32(self.0.mul32(o.0))
    }
}

impl<R: Raw> I16<R> {
    #[inline(always)]
    pub fn gt(self, o: Self) -> M16<R> {
        M16(self.0.gt16(o.0))
    }
    #[inline(always)]
    pub fn min(self, o: Self) -> Self {
        I16(self.0.min16(o.0))
    }
    #[inline(always)]
    pub fn max(self, o: Self) -> Self {
        I16(self.0.max16(o.0))
    }
    /// The lanes from byte `K` on of `prev` with `cur` behind it. Two bytes are a lane.
    #[inline(always)]
    pub fn alignr<const K: i32>(prev: Self, cur: Self) -> Self {
        I16(R::alignr::<K>(prev.0, cur.0))
    }
}
impl<R: Raw> Add for I16<R> {
    type Output = Self;
    #[inline(always)]
    fn add(self, o: Self) -> Self {
        I16(self.0.add16(o.0))
    }
}
impl<R: Raw> I16<R> {
    /// Products of all lanes, added in pairs.
    #[inline(always)]
    pub fn madd(self, o: Self) -> I32<R> {
        I32(self.0.madd16(o.0))
    }
}
impl<R: Raw> Mul for I16<R> {
    type Output = Self;
    #[inline(always)]
    fn mul(self, o: Self) -> Self {
        I16(self.0.mul16(o.0))
    }
}
impl<R: Raw> Sub for I16<R> {
    type Output = Self;
    #[inline(always)]
    fn sub(self, o: Self) -> Self {
        I16(self.0.sub16(o.0))
    }
}

macro_rules! widen {
    ($($t:ident $n:literal;)*) => {$(
        impl $t {
            /// Bytes as lanes of 16 bits.
            #[inline(always)]
            pub fn widen_u8(b: &[u8; $n]) -> $t {
                $t::from_array(b.map(i16::from))
            }
        }
    )*};
}
widen! {
    I16x8 8;
    I16x16 16;
}

impl M8x16 {
    /// The same lanes as a comparison of 16-bit lanes.
    #[inline(always)]
    pub fn widen(self) -> M16x16 {
        M16(arch::widen_mask8(self.0))
    }
}
impl I16x16 {
    /// The bytes of `v` as lanes of 16 bits, `std.simd.i16x16.widen_u8` in Blood.
    /// [`widen_u8`](Self::widen_u8) reads them from an array.
    #[inline(always)]
    pub fn widen(v: U8x16) -> I16x16 {
        I16(arch::widen8(v.0))
    }
}

#[cfg(test)]
mod tests;
