//! `std/math/atan.blood`: inverse trigonometric functions and `hypot`.
use crate::exp::*;
use crate::trig::*;
use crate::*;

/// `atan x` in radians in `[-pi/2, pi/2]`, within 1 ulp across all `f64` (fdlibm 4-interval
/// rational reduction onto `|z| <= 7/16` with `(hi, lo)` anchor splits). Preserves `-0.0`;
/// `atan(±inf)` is `±pi/2`, and NaN stays NaN.
pub fn atan(x: f64) -> f64 {
    let u: u64 = x.to_bits();
    let ax_u: u64 = u & 0x7fff_ffff_ffff_ffff;
    if ax_u.wrapping_sub(0x3e30_0000_0000_0000) >= 0x05e0_0000_0000_0000 {
        return if ax_u < 0x3e30_0000_0000_0000 || ax_u > INF {
            x
        } else {
            f64::from_bits((PIO2_HI + PIO2_LO).to_bits() | (u & (1u64 << 63)))
        };
    }
    let ax: f64 = f64::from_bits(ax_u);
    let (z, hi, lo) = if ax < 0.4375 {
        (ax, 0.0, 0.0)
    } else if ax < 1.1875 {
        if ax < 0.6875 {
            ((2.0 * ax - 1.0) / (2.0 + ax), ATAN_HALF_HI, ATAN_HALF_LO)
        } else {
            ((ax - 1.0) / (ax + 1.0), PIO4_HI, PIO4_LO)
        }
    } else if ax < 2.4375 {
        ((ax - 1.5) / (1.0 + 1.5 * ax), ATAN_3HALF_HI, ATAN_3HALF_LO)
    } else {
        (-1.0 / ax, PIO2_HI, PIO2_LO)
    };
    atan_poly64(z, hi, lo).copysign(x)
}

pub(crate) fn asin_rational64(t: f64) -> f64 {
    let p: f64 = t
        * (1.666_666_666_666_666_6e-1
            + t * (-3.255_658_186_224_009e-1
                + t * (2.012_125_321_348_629_3e-1
                    + t * (-4.005_553_450_067_941e-2
                        + t * (7.915_349_942_898_145e-4 + t * 3.479_331_075_960_212e-5)))));
    let q: f64 = 1.0
        + t * (-2.403_394_911_734_414_2
            + t * (2.020_945_760_233_505_7
                + t * (-6.882_839_716_054_533e-1 + t * 7.703_815_055_590_194e-2)));
    p / q
}

pub fn asin(x: f64) -> f64 {
    let ax_u: u64 = x.to_bits() & 0x7fff_ffff_ffff_ffff;
    let exp: u64 = ax_u >> 52;
    if exp >= 0x3ff {
        return if ax_u > INF {
            x
        } else if ax_u == 0x3ff0_0000_0000_0000 {
            f64::copysign(PIO2_HI + PIO2_LO, x)
        } else {
            f64::NAN
        };
    }
    if exp < 0x3fe {
        if exp < 0x3e4 {
            return x;
        }
        return x + x * asin_rational64(x * x);
    }
    let t: f64 = 0.5 * (1.0 - x.abs());
    let s: f64 = t.sqrt();
    let df: f64 = hi_word64(s);
    let c: f64 = (t - df * df) / (s + df);
    let p: f64 = 2.0 * s * asin_rational64(t) - (PIO2_LO - 2.0 * c);
    let q: f64 = PIO4_HI - 2.0 * df;
    f64::copysign(PIO4_HI - (p - q), x)
}

pub fn acos(x: f64) -> f64 {
    let ax_u: u64 = x.to_bits() & 0x7fff_ffff_ffff_ffff;
    let exp: u64 = ax_u >> 52;
    if exp >= 0x3ff {
        return if ax_u > INF {
            x
        } else if ax_u == 0x3ff0_0000_0000_0000 {
            if x > 0.0 {
                0.0
            } else {
                std::f64::consts::PI + 2.0 * PIO2_LO
            }
        } else {
            f64::NAN
        };
    }
    if exp < 0x3fe {
        if exp < 0x3ca {
            return PIO2_HI + PIO2_LO;
        }
        return PIO2_HI - (x - (PIO2_LO - x * asin_rational64(x * x)));
    }
    let z: f64 = 0.5 * (1.0 - f64::from_bits(ax_u));
    let s: f64 = z.sqrt();
    let df: f64 = hi_word64(s);
    let c: f64 = (z - df * df) / (s + df);
    let w: f64 = asin_rational64(z) * s + c;
    if x < 0.0 {
        2.0 * (PIO2_HI - (df + (w - PIO2_LO)))
    } else {
        2.0 * (df + w)
    }
}

pub(crate) fn hypot_kernel64(a: f64, b: f64) -> f64 {
    let ah: f64 = veltkamp_hi64(a);
    let al: f64 = a - ah;
    let bh: f64 = veltkamp_hi64(b);
    let bl: f64 = b - bh;
    let p1: f64 = ah * ah;
    let p2: f64 = bh * bh;
    let sum_hi: f64 = p1 + p2;
    let sum_lo: f64 = (p2 - (sum_hi - p1)) + (al * (a + ah) + bl * (b + bh));
    let r0: f64 = (sum_hi + sum_lo).sqrt();
    let rh: f64 = veltkamp_hi64(r0);
    let rl: f64 = r0 - rh;
    let rem: f64 = ((sum_hi - rh * rh) + sum_lo) - rl * (r0 + rh);
    r0 + rem / (2.0 * r0)
}

pub fn hypot(x: f64, y: f64) -> f64 {
    let ux: u64 = x.to_bits() & 0x7fff_ffff_ffff_ffff;
    let uy: u64 = y.to_bits() & 0x7fff_ffff_ffff_ffff;
    let (hi_u, lo_u): (u64, u64) = if ux >= uy { (ux, uy) } else { (uy, ux) };
    if hi_u > 0x5f30_0000_0000_0000 || lo_u < 0x21a0_0000_0000_0000 {
        if ux == INF || uy == INF {
            return f64::INFINITY;
        }
        if hi_u > INF {
            return f64::NAN;
        }
        let hi0: f64 = f64::from_bits(hi_u);
        let lo0: f64 = f64::from_bits(lo_u);
        if lo_u == 0 {
            return hi0;
        }
        let (a, b, scale): (f64, f64, f64) = if hi_u > 0x5f30_0000_0000_0000 {
            let down: f64 = pow2_64_fast(-600);
            (hi0 * down, lo0 * down, pow2_64_fast(600))
        } else {
            if hi_u > 0x26f0_0000_0000_0000 {
                return hi0;
            }
            let up: f64 = pow2_64_fast(600);
            (hi0 * up, lo0 * up, pow2_64_fast(-600))
        };
        if a / b > 9_007_199_254_740_992.0 {
            return a * scale;
        }
        return hypot_kernel64(a, b) * scale;
    }
    let a: f64 = f64::from_bits(hi_u);
    let b: f64 = f64::from_bits(lo_u);
    if hi_u - lo_u > 0x0350_0000_0000_0000 {
        return a;
    }
    hypot_kernel64(a, b)
}

pub(crate) fn atan2_64_slow(y: f64, x: f64) -> f64 {
    let yn: bool = (y.to_bits() >> 63) == 1;
    if !(x == x) || !(y == y) {
        x + y
    } else if x > 0.0 {
        if x == f64::INFINITY && y.abs() == f64::INFINITY {
            if yn { -PIO4_HI } else { PIO4_HI }
        } else {
            atan(y / x)
        }
    } else if x < 0.0 {
        if x == f64::NEG_INFINITY && y.abs() == f64::INFINITY {
            if yn {
                -2.356_194_490_192_345
            } else {
                2.356_194_490_192_345
            }
        } else if yn {
            atan(y / x) - std::f64::consts::PI
        } else {
            atan(y / x) + std::f64::consts::PI
        }
    } else if y == 0.0 {
        if (x.to_bits() >> 63) == 1 {
            if yn {
                -std::f64::consts::PI
            } else {
                std::f64::consts::PI
            }
        } else if yn {
            -0.0
        } else {
            0.0
        }
    } else if yn {
        -PIO2_HI
    } else {
        PIO2_HI
    }
}

/// `atan2(y, x)`, the angle of `(x, y)` in `[-pi, pi]`, within 1 ulp (measured) for finite
/// inputs: every quadrant and both zeros answer as C's `atan2` does (`atan2(±0, -0.0)` is `±pi`),
/// and the infinities get their limits, not `inf / inf`.
pub fn atan2(y: f64, x: f64) -> f64 {
    let ux: u64 = x.to_bits();
    let uy: u64 = y.to_bits();
    let ax: u64 = ux & 0x7fff_ffff_ffff_ffff;
    let ay: u64 = uy & 0x7fff_ffff_ffff_ffff;
    if ax.wrapping_sub(1) < INF.wrapping_sub(1) && ay < INF {
        if (ux >> 63u64) == 0 {
            let mag: f64 = if (ax.wrapping_sub(ATAN2_MIN_SAFE) | ay.wrapping_sub(ATAN2_MIN_SAFE))
                < ATAN2_SAFE_SPAN
            {
                atan2_pos64_core(x, f64::from_bits(ay))
            } else {
                atan2_pos64_slow(ax, ay)
            };
            return f64::from_bits(mag.to_bits() | (uy & (1u64 << 63)));
        }
        let fx: f64 = f64::from_bits(ax);
        let fy: f64 = f64::from_bits(ay);
        // Split at |y| = |x|: pi - atan(|y/x|) = pi/2 + atan(|x/y|) avoids y / x overflow
        // and avoids double-adding PIO2_LO once atan(|y/x|) rounds to PIO2_HI.
        // Split at |y| = |x|: pi - atan(|y/x|) = pi/2 + atan(|x/y|) avoids y / x overflow
        // and avoids double-adding PIO2_LO once atan(|y/x|) rounds to PIO2_HI.
        let mag: f64 = if ay > ax {
            PIO2_HI + (atan(fx / fy) + PIO2_LO)
        } else {
            std::f64::consts::PI - (atan(fy / fx) - 2.0 * PIO2_LO)
        };
        return f64::from_bits(mag.to_bits() | (uy & (1u64 << 63)));
    }
    atan2_64_slow(y, x)
}

pub const ATAN_HALF_HI: f64 = 4.636_476_090_008_061e-1;

pub const ATAN_HALF_LO: f64 = 2.269_877_745_296_168_7e-17;

pub const ATAN_3HALF_HI: f64 = 9.827_937_232_473_29e-1;

pub const ATAN_3HALF_LO: f64 = 1.390_331_103_123_099_8e-17;

pub const ATAN2_MIN_SAFE: u64 = 0x2000_0000_0000_0000;

pub const ATAN2_SAFE_SPAN: u64 = 0x4000_0000_0000_0000;

pub const ATAN2_SCALE_UP: f64 = f64::from_bits(0x6570_0000_0000_0000);

pub const ATAN2_SCALE_DOWN: f64 = f64::from_bits(0x1a70_0000_0000_0000);

pub const ATAN2_TWO_M28: f64 = f64::from_bits(0x3e30_0000_0000_0000);

pub const ATAN2_TWO_P66: f64 = f64::from_bits(0x4410_0000_0000_0000);

/// `hi + lo + atan(z)` on `|z| <= 0.4375` with the 4-interval `(hi, lo)` anchor already
/// folded in; shared by [[std.f64.atan]] and [[std.f64.atan2]].
#[inline]
pub(crate) fn atan_poly64(z: f64, hi: f64, lo: f64) -> f64 {
    let w: f64 = z * z;
    let w2: f64 = w * w;
    let s1: f64 = w
        * (3.333_333_333_333_293e-1
            + w2 * (1.428_571_427_250_346_6e-1
                + w2 * (9.090_887_133_436_507e-2
                    + w2 * (6.661_073_137_387_531e-2
                        + w2 * (4.976_877_994_615_932_4e-2 + w2 * 1.628_582_011_536_578_2e-2)))));
    let s2: f64 = w2
        * (-1.999_999_999_987_648_3e-1
            + w2 * (-1.111_111_040_546_235_6e-1
                + w2 * (-7.691_876_205_044_83e-2
                    + w2 * (-5.833_570_133_790_573_5e-2 + w2 * -3.653_157_274_421_691_6e-2))));
    hi - ((z * (s1 + s2) - lo) - z)
}

/// Cold positive-x `atan2` path: zeros, tiny/huge ratios, and inputs outside
/// `[2^-511, 2^513)` scaled by `2^±600`.
#[cold]
pub(crate) fn atan2_pos64_slow(ax: u64, ay: u64) -> f64 {
    if ay == 0 {
        return 0.0;
    }
    let fx0: f64 = f64::from_bits(ax);
    let fy0: f64 = f64::from_bits(ay);
    let ex: u64 = ax >> 52u64;
    let ey: u64 = ay >> 52u64;
    if ex >= ey.wrapping_add(29) {
        return fy0 / fx0;
    }
    if ey >= ex.wrapping_add(67) {
        return PIO2_HI + PIO2_LO;
    }
    let scale: f64 = if ax < ATAN2_MIN_SAFE || ay < ATAN2_MIN_SAFE {
        ATAN2_SCALE_UP
    } else {
        ATAN2_SCALE_DOWN
    };
    atan2_pos64_core(fx0 * scale, fy0 * scale)
}

/// Positive `atan2(|y|, x)` for finite `x > 0`: balanced interval tree with a single
/// [[atan_poly64]] call and one division on the tiny-ratio quotient path.
#[inline]
pub(crate) fn atan2_pos64_core(fx: f64, fy: f64) -> f64 {
    let (z, hi, lo) = if fy < fx * 0.4375 {
        if fy < fx * ATAN2_TWO_M28 {
            return fy / fx;
        }
        let inv: f64 = 1.0 / fx;
        let q: f64 = fy * inv;
        let (ph, pl) = two_prod64(q, fx);
        let corr: f64 = ((fy - ph) - pl) * inv * (1.0 - q * q);
        (q, 0.0, corr)
    } else if fy < fx * 1.1875 {
        if fy < fx * 0.6875 {
            (
                (2.0 * fy - fx) / (2.0 * fx + fy),
                ATAN_HALF_HI,
                ATAN_HALF_LO,
            )
        } else {
            ((fy - fx) / (fx + fy), PIO4_HI, PIO4_LO)
        }
    } else if fy < fx * 2.4375 {
        (
            ((fy - fx) - 0.5 * fx) / (fx + 1.5 * fy),
            ATAN_3HALF_HI,
            ATAN_3HALF_LO,
        )
    } else {
        if fy >= fx * ATAN2_TWO_P66 {
            return PIO2_HI + PIO2_LO;
        }
        (-fx / fy, PIO2_HI, PIO2_LO)
    };
    atan_poly64(z, hi, lo)
}
