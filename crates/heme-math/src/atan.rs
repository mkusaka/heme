//! `std/math/atan.blood`: inverse trigonometric functions and `hypot`.
use crate::exp::*;
use crate::trig::*;
use crate::*;

pub fn atan(x: f64) -> f64 {
    let u: u64 = x.to_bits();
    let ax_u: u64 = u & 0x7fff_ffff_ffff_ffff;
    if ax_u.wrapping_sub(0x3e30_0000_0000_0000) >= 0x05e0_0000_0000_0000 {
        return if ax_u < 0x3e30_0000_0000_0000 || ax_u > INF {
            x
        } else {
            f64::from_bits((PIO2_HI + PIO2_LO).to_bits() | (u & SIGN))
        };
    }
    let ax: f64 = f64::from_bits(ax_u);
    let (z, hi, lo): (f64, f64, f64) = if ax < 0.4375 {
        (ax, 0.0, 0.0)
    } else if ax < 1.1875 {
        if ax < 0.6875 {
            (
                (2.0 * ax - 1.0) / (2.0 + ax),
                4.636_476_090_008_061e-1,
                2.269_877_745_296_168_7e-17,
            )
        } else {
            ((ax - 1.0) / (ax + 1.0), PIO4_HI, PIO4_LO)
        }
    } else if ax < 2.4375 {
        (
            (ax - 1.5) / (1.0 + 1.5 * ax),
            9.827_937_232_473_29e-1,
            1.390_331_103_123_099_8e-17,
        )
    } else {
        (-1.0 / ax, PIO2_HI, PIO2_LO)
    };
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
    let v: f64 = hi - ((z * (s1 + s2) - lo) - z);
    f64::copysign(v, x)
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

pub fn atan2(y: f64, x: f64) -> f64 {
    let ux: u64 = x.to_bits();
    let uy: u64 = y.to_bits();
    let ax: u64 = ux & 0x7fff_ffff_ffff_ffff;
    let ay: u64 = uy & 0x7fff_ffff_ffff_ffff;
    if ax.wrapping_sub(1) < INF - 1 && ay < INF {
        let a: f64 = atan(y / x);
        return if (ux >> 63) == 0 {
            a
        } else {
            a + f64::from_bits(std::f64::consts::PI.to_bits() | (uy & SIGN))
        };
    }
    atan2_64_slow(y, x)
}
