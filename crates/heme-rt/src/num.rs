//! `std.num`: what has no body in Blood.
pub use crate::made::num::*;

/// The high 64 bits of a product.
#[inline(always)]
pub fn mul_hi(a: u64, b: u64) -> u64 {
    ((u128::from(a) * u128::from(b)) >> 64) as u64
}

/// `std.f64.min` and the like: a NaN loses to a number, and -0.0 is less than 0.0. Rust's own functions leave the second open.
macro_rules! least_and_most {
    ($($float:ident $min:ident $max:ident),*) => {$(
        #[inline]
        pub fn $min(a: $float, b: $float) -> $float {
            if a.is_nan() {
                return b;
            }
            if b.is_nan() {
                return a;
            }
            if a < b {
                a
            } else if b < a {
                b
            } else {
                $float::from_bits(a.to_bits() | b.to_bits())
            }
        }
        #[inline]
        pub fn $max(a: $float, b: $float) -> $float {
            if a.is_nan() {
                return b;
            }
            if b.is_nan() {
                return a;
            }
            if a > b {
                a
            } else if b > a {
                b
            } else {
                $float::from_bits(a.to_bits() & b.to_bits())
            }
        }
    )*};
}
least_and_most!(f64 f64_min f64_max, f32 f32_min f32_max);

/// `std.num.min` of floats: a NaN loses to a number, and the first of two equal values stays, also of 0.0 and -0.0.
pub fn float_min<T: PartialOrd>(a: T, b: T) -> T {
    let unordered = |x: &T| x.partial_cmp(x).is_none();
    if unordered(&a) || !unordered(&b) && b < a {
        b
    } else {
        a
    }
}
/// `std.num.max` of floats, in the same way.
pub fn float_max<T: PartialOrd>(a: T, b: T) -> T {
    let unordered = |x: &T| x.partial_cmp(x).is_none();
    if unordered(&a) || !unordered(&b) && b > a {
        b
    } else {
        a
    }
}
