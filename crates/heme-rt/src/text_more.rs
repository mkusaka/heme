//! Functions of `std.text` and `std.num` that the compiler of Blood or its runtime provides.
use crate::Str;

/// `std.text.reserve` (`str_reserve`): room for `spare` more bytes in one block, without doubling.
#[inline]
pub fn text_reserve(s: &mut Str, spare: u64) {
    let spare = spare as usize;
    if spare > s.capacity() - s.len() {
        s.reserve_exact(spare);
    }
}

/// `std.text.zeroize`: overwrites the whole block with zeroes and keeps it, empty.
pub fn text_zeroize(s: &mut Str) {
    if str_cap(s) == 0 {
        *s = Str::new();
        return;
    }
    s.clear();
    s.push_with(str_cap(s), |block| {
        crate::intrinsics::volatile_zero(block);
        0
    });
}

/// `std.rt.str_cap`: the room of the block, and 0 for text without one.
pub fn str_cap(s: &Str) -> u64 {
    s.parts().2.max(0) as u64
}

/// The integers with `carrying_add` and `borrowing_sub`.
pub trait Limb: Copy {
    fn carrying(self, b: Self, carry: bool) -> (Self, bool);
    fn borrowing(self, b: Self, borrow: bool) -> (Self, bool);
}
macro_rules! limbs {
    ($($t:ty)*) => {$(
        impl Limb for $t {
            #[inline(always)]
            fn carrying(self, b: Self, carry: bool) -> (Self, bool) {
                let (x, c) = self.overflowing_add(b);
                let (x, d) = x.overflowing_add(carry.into());
                (x, c | d)
            }
            #[inline(always)]
            fn borrowing(self, b: Self, borrow: bool) -> (Self, bool) {
                let (x, c) = self.overflowing_sub(b);
                let (x, d) = x.overflowing_sub(borrow.into());
                (x, c | d)
            }
        }
    )*};
}
limbs!(u8 u16 u32 u64);

/// `a + b + carry` and the carry out.
#[inline(always)]
pub fn carrying_add_in<T: Limb>(a: T, b: T, carry: bool) -> (T, bool) {
    a.carrying(b, carry)
}
/// `a - b - borrow` and the borrow out.
#[inline(always)]
pub fn borrowing_sub_in<T: Limb>(a: T, b: T, borrow: bool) -> (T, bool) {
    a.borrowing(b, borrow)
}

/// `std.Ord.cmp` of `f64`: a NaN is above every number and equal to any other NaN, and both zeroes
/// are equal.
#[inline(always)]
pub fn f64_cmp(a: f64, b: f64) -> std::cmp::Ordering {
    a.partial_cmp(&b)
        .unwrap_or_else(|| a.is_nan().cmp(&b.is_nan()))
}
/// As for `f64`.
#[inline(always)]
pub fn f32_cmp(a: f32, b: f32) -> std::cmp::Ordering {
    f64_cmp(a.into(), b.into())
}

impl crate::Hash for std::cmp::Ordering {
    #[inline]
    fn hash(&self) -> u64 {
        let tag = match self {
            std::cmp::Ordering::Less => 0,
            std::cmp::Ordering::Equal => 1,
            std::cmp::Ordering::Greater => 2,
        };
        (crate::FNV_BASIS ^ tag).wrapping_mul(crate::FNV_PRIME)
    }
}

/// `view_span` of `std.bytes.Bytes` and of a list of bytes.
#[inline]
pub fn view_span(b: &[u8], s: crate::Span) -> &[u8] {
    &b[s.off as usize..][..s.len as usize]
}

/// `std.u64.clmul`: the low 64 bits of the product without carries.
pub fn clmul_u64(a: u64, b: u64) -> u64 {
    (0..64)
        .filter(|i| b >> i & 1 == 1)
        .fold(0, |x, i| x ^ a << i)
}

/// `std.Vec.write_zeroed_u8`: `f` gets `max_add` zeroes behind the list and says how many of them
/// stay. If it fails, none do.
pub fn write_zeroed_u8<E>(
    v: &mut Vec<u8>,
    max_add: u64,
    mut f: impl FnMut(&mut [u8]) -> Result<u64, E>,
) -> Result<u64, E> {
    let used = v.len();
    v.resize(used + max_add as usize, 0);
    let made = f(&mut v[used..]);
    let keep = *made.as_ref().unwrap_or(&0);
    assert!(keep <= max_add, "bounds_check");
    v.truncate(used + keep as usize);
    made
}

/// Where a text lies, its length, and the size of its block. Tests use it to see that a block is
/// kept.
#[cfg(test)]
pub fn str_parts(s: &Str) -> (u64, u64, u64) {
    let (at, len, word) = s.parts();
    (at, len, word as u64)
}

/// `std.buf.push_le`: the low `width` bytes of `x`, lowest first.
pub fn push_le(b: &mut Vec<u8>, x: u64, width: u64) {
    assert!(width <= 8, "std.buf.push_le");
    b.extend_from_slice(&x.to_le_bytes()[..width as usize]);
}

/// `std.Vec.append_move`: an empty list takes the other one as it is.
#[inline]
pub fn append_move<T>(v: &mut Vec<T>, mut more: Vec<T>) {
    if v.is_empty() {
        if !more.is_empty() {
            *v = more;
        }
    } else {
        v.append(&mut more);
    }
}

/// `std.Vec.into_empty`: gives a list with items back.
pub fn into_empty<T>(v: Vec<T>) -> Result<(), Vec<T>> {
    if v.is_empty() { Ok(()) } else { Err(v) }
}

/// `sl_type_id_lo` and `sl_type_id_hi`: two numbers that stand for a type. They are compared with those of numbers.
#[cfg(test)]
pub fn sl_type_id_lo<T: ?Sized>() -> u64 {
    std::any::type_name::<T>()
        .bytes()
        .fold(0, |h, b| h * 31 % 1_000_000_007 + u64::from(b))
}
#[cfg(test)]
pub fn sl_type_id_hi<T: ?Sized>() -> u64 {
    std::any::type_name::<T>().len() as u64
}
