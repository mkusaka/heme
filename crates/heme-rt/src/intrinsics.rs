//! What Blood's compiler provides to `std` (`@intrinsic`), as far as byte and text functions use it.
use crate::*;

/// `str_from_utf8_unchecked`: the caller has checked the bytes, or wrote them. Checked again here,
/// since nothing in the types says so.
#[inline]
pub fn raw_str_view(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).expect("checked UTF-8")
}

/// `str_from_utf8_unchecked` without the check.
///
/// # Safety
///
/// `bytes` is UTF-8.
#[inline]
pub unsafe fn raw_str_view_unchecked(bytes: &[u8]) -> &str {
    debug_assert!(std::str::from_utf8(bytes).is_ok());
    // SAFETY: the caller promises it.
    unsafe { std::str::from_utf8_unchecked(bytes) }
}

/// `buf_grow_u8`: a buffer of `cap` bytes that keeps the first `used`. Blood leaves the rest as it is.
#[inline]
pub fn grow_u8(b: &mut Vec<u8>, used: u64, cap: u64) {
    let want = cap as usize;
    if want <= b.len() {
        return;
    }
    if want > b.capacity() {
        // Only the first `used` bytes move to a new block, which is at least twice the old one.
        b.truncate(used as usize);
        let cap = want.max(b.capacity() * 2);
        b.reserve_exact(cap - b.len());
    }
    b.resize(want, 0);
}

/// `str_concat`: both strings in one block.
#[inline]
pub fn str_concat(a: &str, b: &str) -> Str {
    let mut s = Str::with_capacity(a.len() + b.len());
    s.push_str(a);
    s.push_str(b);
    s
}

/// The sum of all lanes, which wraps.
#[inline]
pub fn sum_i16(v: I16x16) -> i16 {
    v.to_array().iter().fold(0, |n, x| n.wrapping_add(*x))
}

/// Packs eight numbers of four digits into ASCII, one number to a lane (`std/text/fmt.blood`). By
/// hand because the vectors of `heme-simd` have no shifts of words.
#[inline(always)]
pub fn swar_pack_4x8(v: U32x8) -> U32x8 {
    U32x8::from_array(v.to_array().map(|v| {
        let c = v.wrapping_mul(5243) >> 19;
        let p = (v << 16).wrapping_sub(c.wrapping_mul(6_553_599));
        let t = (p.wrapping_mul(103) >> 10) & 0x000f_000f;
        (p << 8)
            .wrapping_sub(t.wrapping_mul(2559))
            .wrapping_add(0x3030_3030)
    }))
}

/// The sum with a carry in, and the carry out.
#[inline(always)]
pub const fn carrying_add(a: u64, b: u64, carry: bool) -> (u64, bool) {
    let (n, first) = a.overflowing_add(b);
    let (n, second) = n.overflowing_add(carry as u64);
    (n, first | second)
}

/// Numbers and `bool`: `std.mem.Zeroable`.
///
/// # Safety
///
/// Zero bytes are a value of the type.
pub unsafe trait Zeroable: Copy {}
macro_rules! zeroable {
    ($($t:ty)*) => {$(
        // SAFETY: zero bytes are the number 0, or `false`.
        unsafe impl Zeroable for $t {}
    )*};
}
zeroable! { u8 u16 u32 u64 i8 i16 i32 i64 f32 f64 bool }

/// `n` times the same value: `std.slice.new`.
pub fn filled<T: Clone>(value: T, n: u64) -> Vec<T> {
    vec![value; n as usize]
}

/// What `clamp` takes. Only numbers: for others that hold a NaN, such as `Option<f64>`, the order of
/// Rust answers something else than Blood's.
pub trait ClampNumber: PartialOrd + Copy {}
macro_rules! numbers {
    ($($t:ty)*) => {$(impl ClampNumber for $t {})*};
}
numbers! { u8 u16 u32 u64 i8 i16 i32 i64 f32 f64 }

/// Whether the bounds of `clamp` are in order, and none is NaN.
#[inline]
pub fn clamp_bounds_ok<T: ClampNumber>(lo: T, hi: T) -> bool {
    lo <= hi
}

/// `std.num.clamp`: stops when the bounds are reversed or one is NaN. A NaN in `x` stays.
#[inline]
pub fn clamp<T: ClampNumber>(x: T, lo: T, hi: T) -> T {
    assert!(clamp_bounds_ok(lo, hi), "requires within");
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

/// `volatile_zero_bytes` and `volatile_zero_slice`: a write that stays, though nothing reads it.
#[inline]
pub fn volatile_zero<T: Zeroable>(values: &mut [T]) {
    let at = values.as_mut_ptr();
    // SAFETY: the slice is valid for the write, and zero bytes are a value of `T`. The empty block only makes
    // the compiler believe that the memory is read.
    unsafe {
        std::ptr::write_bytes(at, 0, values.len());
        std::arch::asm!("/* {0} */", in(reg) at, options(nostack, preserves_flags, readonly));
    }
}

/// `std.test.assert_eq_str`.
#[track_caller]
pub fn assert_text(
    label: &(impl AsRef<str> + ?Sized),
    got: &(impl AsRef<str> + ?Sized),
    want: &(impl AsRef<str> + ?Sized),
) {
    assert_eq!(got.as_ref(), want.as_ref(), "{}", label.as_ref());
}

/// `std.rt.crypto_volatile_zero_vec_u8`: clears the whole block, with what is behind the length.
pub fn crypto_volatile_zero_vec_u8(v: &mut Vec<u8>) {
    v.clear();
    let room = v.capacity();
    v.resize(room, 0);
    volatile_zero(v);
    v.clear();
}
