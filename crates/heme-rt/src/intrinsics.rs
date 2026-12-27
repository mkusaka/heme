//! What Blood's compiler provides to `std` (`@intrinsic`), as far as byte and text functions use it.
use crate::*;

/// `str_from_utf8_unchecked`: the caller has checked the bytes, or wrote them. Checked again here,
/// since nothing in the types says so.
#[inline]
pub fn raw_str_view(bytes: &[u8]) -> &str {
    assert!(crate::bytes::validate_utf8(bytes).is_ok(), "checked UTF-8");
    // SAFETY: `validate_utf8` in the line above has accepted all of `bytes`. That it accepts what `std` accepts and nothing else is the work of
    // the tests `validate_utf8_is_std_*` in `tests/utf8.rs`.
    unsafe { raw_str_view_unchecked(bytes) }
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

/// Text of ASCII. A number that `scan_number_end` has found is one, and the check of so few bytes costs little.
#[inline]
pub fn ascii_text(s: &[u8]) -> &str {
    let n = s.len() as u64;
    // The bytes of a short text together, some of them twice.
    let bits = match n {
        17..=32 => {
            load_u64_le(s, 0) | load_u64_le(s, 8) | load_u64_le(s, n - 16) | load_u64_le(s, n - 8)
        }
        8..=16 => load_u64_le(s, 0) | load_u64_le(s, n - 8),
        4..=7 => u64::from(load_u32_le(s, 0) | load_u32_le(s, n - 4)),
        0..=3 => s.iter().fold(0, |bits, b| bits | u64::from(*b)),
        _ => u64::from(!s.is_ascii()) << 7,
    };
    assert!(bits & 0x8080_8080_8080_8080 == 0);
    // SAFETY: the lines above have checked that all of `s` is ASCII.
    unsafe { raw_str_view_unchecked(s) }
}

/// `s` as text, or `None` if it is not UTF-8. The first `ascii` bytes are ASCII.
#[inline]
pub fn text_after_ascii(s: &[u8], ascii: u64) -> Option<&str> {
    let (head, tail) = s.split_at(ascii as usize);
    assert!(head.is_ascii());
    if !json_is_valid_utf8(tail) {
        return None;
    }
    // SAFETY: `head` is ASCII and `json_is_valid_utf8` has accepted `tail`, both in this function. They are all of `s`.
    Some(unsafe { raw_str_view_unchecked(s) })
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

/// `crc32_ieee_update`: continues a finished CRC-32 with the instructions of the processor.
pub fn crc32_ieee_update(crc: u32, d: &[u8]) -> u32 {
    let mut h = crc32fast::Hasher::new_with_initial(crc);
    h.update(d);
    h.finalize()
}

/// The sum with a carry in, and the carry out.
#[inline(always)]
pub const fn carrying_add(a: u64, b: u64, carry: bool) -> (u64, bool) {
    let (n, first) = a.overflowing_add(b);
    let (n, second) = n.overflowing_add(carry as u64);
    (n, first | second)
}

/// The difference with a borrow in, and the borrow out.
#[inline(always)]
pub fn borrowing_sub(a: u64, b: u64, borrow: bool) -> (u64, bool) {
    let (n, first) = a.overflowing_sub(b);
    let (n, second) = n.overflowing_sub(u64::from(borrow));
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

/// Whether two strings are the same, for a `const fn`.
pub const fn const_str_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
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

/// `buf.try_push`: pushes only into room that is there already.
#[inline]
pub fn try_push<T>(v: &mut Vec<T>, x: T) -> Result<(), T> {
    if v.len() == v.capacity() {
        return Err(x);
    }
    v.push(x);
    Ok(())
}

/// `std.rt.crypto_volatile_zero_vec_u8`: clears the whole block, with what is behind the length.
pub fn crypto_volatile_zero_vec_u8(v: &mut Vec<u8>) {
    v.clear();
    let room = v.capacity();
    v.resize(room, 0);
    volatile_zero(v);
    v.clear();
}

/// `n` times `_zero`, whose bytes are all zero, as the system gives them: a page that is never written is never made.
///
/// # Safety
///
/// All bytes zero must be the value `_zero`.
#[inline]
pub unsafe fn zeroed<T: Copy>(_zero: T, n: usize) -> Vec<T> {
    let layout = std::alloc::Layout::array::<T>(n).expect("capacity overflow");
    if layout.size() == 0 {
        // SAFETY: nothing is read or freed for no bytes.
        return unsafe { Vec::from_raw_parts(std::ptr::dangling_mut(), n, n) };
    }
    // SAFETY: the size is not zero.
    let at = unsafe { std::alloc::alloc_zeroed(layout) }.cast::<T>();
    if at.is_null() {
        std::alloc::handle_alloc_error(layout);
    }
    // SAFETY: the block has room for `n` items and comes from the global allocator with the layout that `Vec` frees. The caller
    // says that zero bytes are values.
    unsafe { Vec::from_raw_parts(at, n, n) }
}

// ---- `std.sort`: the radix sort works on addresses in blocks that the calling function owns or borrows for changing.

/// `type_id_lo` and `type_id_hi` of both: whether two types are the same. `B` is a number, and no other type has its name.
#[inline(always)]
pub fn sort_is_type<A, B>() -> bool {
    let (a, b) = (std::any::type_name::<A>(), std::any::type_name::<B>());
    // A float comes in the wrapper that gives it an order.
    a == b
        || (b == "f64" && a == std::any::type_name::<crate::F64Ord>())
        || (b == "f32" && a == std::any::type_name::<crate::F32Ord>())
}
/// `rt_slice_ptr`. The sorts write through the address, so it comes from a borrow for changing.
#[inline(always)]
pub fn sort_slice_ptr<T>(s: &mut [T]) -> u64 {
    s.as_mut_ptr().expose_provenance() as u64
}
/// The same for a slice that is only read.
#[inline(always)]
pub(crate) fn sort_slice_read_ptr<T>(s: &[T]) -> u64 {
    s.as_ptr().expose_provenance() as u64
}
#[inline(always)]
fn sort_at<T>(base: u64, off: u64) -> *mut T {
    std::ptr::with_exposed_provenance_mut(base.wrapping_add(off) as usize)
}
/// `rt_load_u8`. `off` is inside of the block at `base`, as in all of these: `std.sort` computes it from the length.
#[inline(always)]
pub(crate) fn sort_load_u8(base: u64, off: u64) -> u8 {
    // SAFETY: inside of a block that `sort_slice_ptr` gave to the function of `std.sort` that calls this.
    unsafe { sort_at::<u8>(base, off).read() }
}
/// `rt_store_u8`
#[inline(always)]
pub(crate) fn sort_store_u8(base: u64, off: u64, val: u8) {
    // SAFETY: as `sort_load_u8`, and the block is borrowed for changing.
    unsafe { sort_at::<u8>(base, off).write(val) }
}
/// `rt_load_u64`
#[inline(always)]
pub(crate) fn sort_load_u64(base: u64, off: u64) -> u64 {
    // SAFETY: as `sort_load_u8`, for eight bytes.
    unsafe { sort_at::<u64>(base, off).read_unaligned() }
}
/// `rt_store_u64`
#[inline(always)]
pub(crate) fn sort_store_u64(base: u64, off: u64, val: u64) {
    // SAFETY: as `sort_store_u8`, for eight bytes.
    unsafe { sort_at::<u64>(base, off).write_unaligned(val) }
}
/// `rt_memcpy`
#[inline(always)]
pub(crate) fn sort_memcpy(dst: u64, doff: u64, src: u64, soff: u64, n: u64) {
    // SAFETY: two blocks of the calling function, which do not overlap, with room for `n` bytes.
    unsafe {
        std::ptr::copy_nonoverlapping(
            sort_at::<u8>(src, soff).cast_const(),
            sort_at::<u8>(dst, doff),
            n as usize,
        )
    }
}
/// `buf_grow_u8`
#[inline]
pub(crate) fn sort_grow_u8(b: &mut Vec<u8>, used: u64, cap: u64) {
    grow_u8(b, used, cap);
}
/// `slice_swap`
#[inline(always)]
pub fn slice_swap_raw<T>(xs: &mut [T], i: u64, j: u64) {
    xs.swap(i as usize, j as usize);
}

/// The same operations under the names of `std.slice`. A `str` answers `false` when it is compared with itself: Blood reads
/// the three words of its strings there, which are laid out in another way here, and the general way gives the same order.
#[inline(always)]
pub fn sl_is_type<A, B>() -> bool {
    sort_is_type::<A, B>() && std::any::type_name::<B>() != std::any::type_name::<Str>()
}
#[inline(always)]
pub fn sl_slice_ptr<T>(s: &mut [T]) -> u64 {
    sort_slice_ptr(s)
}
#[inline(always)]
pub(crate) fn sl_load_u8(base: u64, off: u64) -> u8 {
    sort_load_u8(base, off)
}
#[inline(always)]
pub(crate) fn sl_load_u64(base: u64, off: u64) -> u64 {
    sort_load_u64(base, off)
}
#[inline(always)]
pub(crate) fn sl_store_u64(base: u64, off: u64, val: u64) {
    sort_store_u64(base, off, val);
}
#[inline(always)]
pub(crate) fn sl_memcpy(dst: u64, doff: u64, src: u64, soff: u64, n: u64) {
    sort_memcpy(dst, doff, src, soff, n);
}
/// `rt_memcmp`
#[inline(always)]
pub(crate) fn sl_memcmp(lhs: u64, rhs: u64, n: u64) -> i32 {
    // SAFETY: `n` bytes of two blocks that the calling function borrows.
    let (a, b) = unsafe {
        (
            std::slice::from_raw_parts(sort_at::<u8>(lhs, 0), n as usize),
            std::slice::from_raw_parts(sort_at::<u8>(rhs, 0), n as usize),
        )
    };
    a.cmp(b) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeroed_items_are_zero_and_the_vec_owns_its_block() {
        #[derive(Clone, Copy, Debug, PartialEq)]
        struct Rec {
            key: u64,
            at: u32,
            on: bool,
        }
        let blank = Rec {
            key: 0,
            at: 0,
            on: false,
        };
        for n in [0, 1, 3, 5000] {
            // SAFETY: numbers and a `bool`.
            let mut v = unsafe { zeroed(blank, n) };
            assert_eq!(v, vec![blank; n]);
            v.push(Rec {
                key: 7,
                at: 1,
                on: true,
            });
            assert_eq!(v.len(), n + 1);
        }
        // SAFETY: there is nothing in it.
        assert_eq!(unsafe { zeroed((), 4) }, vec![(); 4]);
    }
}
