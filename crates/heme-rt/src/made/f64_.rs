//! Translated from `std.f64`.
pub use crate::made::types::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/math/round.blood
/// The nearest whole number, a tie going to the even integer (`0.5` is `0.0`, `-0.5` is `-0.0`,
/// `1.5` is `2.0`, `2.5` is `2.0`), matching IEEE-754 `roundTiesToEven`. NaN, both infinities,
/// and every `|x| >= 2^52` pass through unchanged; `|x| <= 0.5` rounds to zero with `x`'s sign
/// kept, and `0.49999999999999994` is `0.0`, not `1.0`.
#[inline]
pub fn round_ties_even(x: f64) -> f64 {
    let u: u64 = x.to_bits();
    let sign: u64 = u & (1u64 << 63);
    let mag: u64 = u & 0x7fff_ffff_ffff_ffff;
    let e: u64 = mag >> 52;
    if e >= 1075 {
        x
    } else if mag <= 0x3fe0_0000_0000_0000 {
        f64::from_bits(sign)
    } else if e < 1023 {
        f64::from_bits(sign | 0x3ff0_0000_0000_0000)
    } else {
        let step: u64 = 1u64 << (1075 - e);
        let frac: u64 = mag & (step - 1);
        if frac == 0 {
            x
        } else {
            let whole: u64 = mag - frac;
            let half: u64 = step >> 1u64;
            // At e == 1023 (1 <= |x| < 2), step is bit 52, which is 1 because the bias 1023 is odd,
            // matching the implicit leading 1 bit of the whole part.
            // At e == 1023 (1 <= |x| < 2), step is bit 52, which is 1 because the bias 1023 is odd,
            // matching the implicit leading 1 bit of the whole part.
            if frac > half || (frac == half && (whole & step) != 0) {
                f64::from_bits(sign | (whole + step))
            } else {
                f64::from_bits(sign | whole)
            }
        }
    }
}

// std/num.blood
pub const INF: u64 = 0x7ff0_0000_0000_0000;

// std/math/trig.blood
/// `(sin x, cos x)` in radians for every finite `f64`, sharing a single range reduction and
/// bit-identical to `([[std.f64.sin]](x), [[std.f64.cos]](x))`. NaN and infinities give `(NaN, NaN)`.
#[cfg(test)]
pub fn sin_cos(x: f64) -> (f64, f64) {
    let a: f64 = x.abs();
    if a < rt::PRIMARY_LIMIT64 {
        return if a == 0.0 {
            (x, 1.0)
        } else {
            (rt::sin_kernel64(x, 0.0), rt::cos_kernel64(a, 0.0))
        };
    }
    if a < rt::CODY_WAITE_LIMIT64 {
        let (qf, r) = rt::try_reduce_small64(x);
        if let Some((rh, rl)) = r {
            rt::sin_cos_quadrant64(rt::qmod4(qf), rh, rl)
        } else {
            rt::sin_cos_cancel64(x, qf)
        }
    } else if a < f64::INFINITY {
        let (k, rh, rl) = rt::reduce_large_hilo64(a);
        let (s, c) = rt::sin_cos_quadrant64(k, rh, rl);
        (if x < 0.0 { -s } else { s }, c)
    } else {
        (f64::NAN, f64::NAN)
    }
}
