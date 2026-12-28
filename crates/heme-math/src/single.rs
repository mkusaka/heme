//! `f32` functions of `std/math`. Most are the `f64` one rounded once.
//!
//! `exp`, `sin` and `cos` read a subnormal argument as zero, as in Blood.
use crate::exp::{LN2_HI, LN2_LO, LN2_MID, ROUND_MAGIC64, expm1_kernel64, pow2_64_fast};
use crate::trig::{HALF_PI_1, HALF_PI_2, HALF_PI_3, HALF_PI_OVER_2P64, INV_HALF_PI};

const INF: u32 = 0x7f80_0000;

fn exp_kernel32(r: f32) -> f32 {
    let r2: f32 = r * r;
    let a: f32 = 1.0 + r;
    let b: f32 = r * 0.166_666_67 + 0.5;
    let c: f32 = r * 0.008_333_333_3 + 0.041_666_668;
    let d: f32 = r * 0.000_198_412_7 + 0.001_388_888_9;
    r2 * (r2 * (r2 * d + c) + b) + a
}

/// `e^x`, within 1 ulp for every finite `x` (measured): underflows gradually through `f32`
/// subnormals down to `2^-149` (`0xc2cf_f1b4`), returns `0.0` at or below `0xc2cf_f1b5`
/// (`-103.972084`, below `ln(2^-150)`), and returns infinity at or above `0x42b1_7218`
/// (`88.72284`). NaN stays NaN, and a zero or subnormal argument (`|x| < 2^-126`) returns `1.0`.
///
/// At `let y: f32 = x * 1.442_695_02;`: x = k ln2 + r with |r| <= ln2 / 2; the split of ln2 keeps
/// `k * ln2` exact to 33 bits. [[exp_kernel32]] evaluates `e^r` via degree-7 Estrin Taylor
/// (truncation `5e-9`). Inputs at or below `-87.336_545` (`0xc2ae_ac50`) delegate to
/// [[exp32_subnormal]] ([[std.f64.exp]] rounded once to `f32`, 0 ulp across all subnormal
/// outputs); the normal path keeps `k >= -126` and scales by `2^k` through the exponent bits.
pub fn exp(x: f32) -> f32 {
    let ax: u32 = x.to_bits() & 0x7fff_ffff;
    if ax.wrapping_sub(0x0080_0000) >= 0x422c_0000 {
        if ax < 0x0080_0000 {
            return 1.0;
        }
        if ax > INF {
            return x;
        }
        if x <= -87.336_545 {
            // 0xc2cf_f1b5 (-103.972084) is the first f32 below ln(2^-150), rounding to +0.0.
            // 0xc2cf_f1b5 (-103.972084) is the first f32 below ln(2^-150), rounding to +0.0.
            if ax >= 0x42cf_f1b5 {
                return 0.0;
            }
            return exp32_subnormal(x);
        }
        if x > 88.72284 {
            return f32::from_bits(INF);
        }
    }
    let y: f32 = x * 1.442_695_02;
    let k: i32 = (if y < 0.0 { y - 0.5 } else { y + 0.5 }) as i32;
    let kf: f32 = k as f32;
    let r: f32 = (x - kf * 0.693_145_751_953_125) - kf * 0.000_001_428_606_765_330_187;
    let p: f32 = exp_kernel32(r);
    if k > 127 {
        (p * f32::from_bits(0x7f00_0000)) * 2.0
    } else {
        p * f32::from_bits((k.wrapping_add(127) as u32) << 23u32)
    }
}

pub fn exp2(x: f32) -> f32 {
    let ax: u32 = x.to_bits() & 0x7fff_ffff;
    if ax.wrapping_sub(0x0080_0000) >= 0x4280_0000 {
        if ax < 0x0080_0000 {
            return 1.0;
        }
        if ax > INF {
            return x;
        }
        if x >= 128.0 {
            return f32::INFINITY;
        }
        if x <= -150.0 {
            return 0.0;
        }
    }
    let z: f32 = x + 12_582_912.0;
    let kf: f32 = z - 12_582_912.0;
    let t: f32 = (x - kf) * 0.693_147_18;
    let p: f32 = exp_kernel32(t);
    let k: i32 = z.to_bits().wrapping_sub(0x4b40_0000) as i32;
    if ((k + 126) as u32) <= 253 {
        p * f32::from_bits(((k + 127) as u32) << 23)
    } else if k > 127 {
        (p * f32::from_bits(0x7f00_0000)) * 2.0
    } else {
        (p * f32::from_bits(0x1f80_0000)) * f32::from_bits(((k + 191) as u32) << 23)
    }
}

const EXPM1_TINY32_BITS: u32 = 0x3380_0000;
const EXPM1_NEG_SAT32_BITS: u32 = 0x418a_a123;
const EXPM1_OVF32_BITS: u32 = 0x42b1_7218;
const TANH_TINY32_BITS: u32 = 0x3980_0000;
const TANH_SAT32_BITS: u32 = 0x4110_2cb4;
const COSH_TINY32_BITS: u32 = 0x3900_0000;
const HYP_OVF32_BITS: u32 = 0x42b2_d4fd;

fn expm1_f64_fast(x: f64) -> f64 {
    let z: f64 = x * 1.442_695_040_888_963_4 + ROUND_MAGIC64;
    let kf: f64 = z - ROUND_MAGIC64;
    let k: i64 = z.to_bits().wrapping_sub(0x4338_0000_0000_0000) as i64;
    let r: f64 = ((x - kf * LN2_HI) - kf * LN2_MID) - kf * LN2_LO;
    let s: f64 = pow2_64_fast(k);
    (s - 1.0) + s * expm1_kernel64(r)
}

pub fn expm1(x: f32) -> f32 {
    let u: u32 = x.to_bits();
    let ax: u32 = u & 0x7fff_ffff;
    if ax.wrapping_sub(EXPM1_TINY32_BITS) >= EXPM1_NEG_SAT32_BITS - EXPM1_TINY32_BITS {
        if ax > INF || ax < EXPM1_TINY32_BITS {
            return x;
        }
        if (u >> 31) != 0 {
            return -1.0;
        }
        if ax >= EXPM1_OVF32_BITS {
            return f32::INFINITY;
        }
    }
    expm1_f64_fast(f64::from(x)) as f32
}

pub fn tanh(x: f32) -> f32 {
    let ax: u32 = x.to_bits() & 0x7fff_ffff;
    if ax.wrapping_sub(TANH_TINY32_BITS) >= TANH_SAT32_BITS - TANH_TINY32_BITS {
        return if ax > INF || ax < TANH_TINY32_BITS {
            x
        } else {
            1.0f32.copysign(x)
        };
    }
    let e: f64 = expm1_f64_fast(2.0 * f64::from(f32::from_bits(ax)));
    ((e / (e + 2.0)) as f32).copysign(x)
}

pub fn sinh(x: f32) -> f32 {
    let ax: u32 = x.to_bits() & 0x7fff_ffff;
    if ax.wrapping_sub(TANH_TINY32_BITS) >= HYP_OVF32_BITS - TANH_TINY32_BITS {
        return if ax < TANH_TINY32_BITS || ax > INF {
            x
        } else {
            f32::INFINITY.copysign(x)
        };
    }
    let t: f64 = expm1_f64_fast(f64::from(f32::from_bits(ax)));
    ((0.5 * (t * (t + 2.0) / (t + 1.0))) as f32).copysign(x)
}

pub fn cosh(x: f32) -> f32 {
    let ax: u32 = x.to_bits() & 0x7fff_ffff;
    if ax.wrapping_sub(COSH_TINY32_BITS) >= HYP_OVF32_BITS - COSH_TINY32_BITS {
        if ax < COSH_TINY32_BITS {
            return 1.0;
        }
        return if ax > INF { x } else { f32::INFINITY };
    }
    let t: f64 = expm1_f64_fast(f64::from(f32::from_bits(ax)));
    (1.0 + (t * t) / (2.0 * (1.0 + t))) as f32
}

/// `sin x` in radians: within 1 ulp, and within 0.51 real ulp of the exact value across
/// sampled `f32` (MPFR 256-bit measured); NaN and infinities give NaN.
///
/// At `x`: Below 2^-12, x^3 / 6 is under half an ulp of x; returns `x` unchanged, preserving
/// subnormals and `-0.0`.
/// Above `10^4` it takes `sin_large32`'s Payne-Hanek reduction, so no finite angle is
/// a zero.
pub fn sin(x: f32) -> f32 {
    let ax: u32 = x.to_bits() & 0x7fff_ffff;
    if ax.wrapping_sub(0x3980_0000) < 0x0c9c_4000 {
        let (k, r) = reduce_small32(x as f64);
        sin_quadrant32(k, r)
    } else if ax < 0x3980_0000 {
        x
    } else if ax < INF {
        sin_large32(x)
    } else {
        x - x
    }
}

/// `cos x` in radians: within 1 ulp, and within 0.51 real ulp of the exact value across
/// sampled `f32` (MPFR 256-bit measured); below 2^-12 returns `1.0` (subnormals and `±0.0`
/// included); NaN and infinities give NaN.
pub fn cos(x: f32) -> f32 {
    let ax: u32 = x.to_bits() & 0x7fff_ffff;
    if ax.wrapping_sub(0x3980_0000) < 0x0c9c_4000 {
        let (k, r) = reduce_small32(x as f64);
        cos_quadrant32(k, r)
    } else if ax < 0x3980_0000 {
        1.0
    } else if ax < INF {
        cos_large32(x)
    } else {
        x - x
    }
}

/// `(sin x, cos x)` in radians: [[std.f32.sin]]'s accuracy and domain, sharing a single range
/// reduction and bit-identical to `([[std.f32.sin]](x), [[std.f32.cos]](x))`. NaN and infinities
/// give `(NaN, NaN)`.
#[inline]
pub fn sin_cos(x: f32) -> (f32, f32) {
    let ax: u32 = x.to_bits() & 0x7fff_ffff;
    if ax.wrapping_sub(0x3980_0000) < 0x0c9c_4000 {
        let (k, r) = reduce_small32(x as f64);
        sin_cos_quadrant32(k, r)
    } else {
        sin_cos_slow32(x, ax)
    }
}

/// Branchless `(sin r, cos r)` where `k = q & 3` is the quarter-turn count: `k` picks the swap
/// and IEEE-754 sign-bit flips.
#[inline]
fn sin_cos_quadrant32(k: u32, r: f64) -> (f32, f32) {
    let sb: u32 = sin_kernel32(r).to_bits();
    let cb: u32 = cos_kernel32(r).to_bits();
    let swap: u32 = 0u32.wrapping_sub(k & 1);
    let diff: u32 = (sb ^ cb) & swap;
    (
        f32::from_bits((sb ^ diff) ^ ((k & 2) << 30u32)),
        f32::from_bits((cb ^ diff) ^ ((k.wrapping_add(1) & 2) << 30u32)),
    )
}

/// Payne-Hanek reduction of finite `a = |x| >= 10^4` to `(q mod 4, r)` with `|r| <= pi/4`, via
/// `two_over_pi_times32`.
#[cold]
fn reduce_large32(a: f32) -> (u32, f64) {
    let t: [u32; 7] = two_over_pi_times32(a);
    let e: u32 = a.to_bits() >> 23;
    let frac: u64 = bits_at32(t, 278 - e);
    let q: u32 = (bits_at32(t, 342 - e) & 3) as u32;
    if (frac >> 63) == 1 {
        (
            (q + 1) & 3,
            -(0u64.wrapping_sub(frac) as f64) * HALF_PI_OVER_2P64,
        )
    } else {
        (q, frac as f64 * HALF_PI_OVER_2P64)
    }
}

fn two_over_pi_times32(x: f32) -> [u32; 7] {
    let m: u64 = u64::from(x.to_bits() & 0x007f_ffff | 0x0080_0000);
    let words: [u32; 6] = [
        0x3c43_9041,
        0xdb62_9599,
        0xf534_ddc0,
        0xfc27_57d1,
        0x4e44_1529,
        0xa2f9_836e,
    ];
    let mut t: [u32; 7] = [0; 7];
    let mut carry: u64 = 0;
    for (out, w) in t.iter_mut().zip(words) {
        let v: u64 = m * u64::from(w) + carry;
        *out = v as u32;
        carry = v >> 32;
    }
    t[6] = carry as u32;
    t
}

fn bits_at32(t: [u32; 7], at: u32) -> u64 {
    let w: usize = (at >> 5) as usize;
    let s: u32 = at & 31;
    let word = |i: usize| u64::from(t.get(i).copied().unwrap_or(0));
    let (lo, mid, high) = (word(w), word(w + 1), word(w + 2));
    if s == 0 {
        lo | (mid << 32)
    } else {
        (lo >> s) | (mid << (32 - s)) | (high << (64 - s))
    }
}

/// Clean-room degree-9 Chebyshev interpolation of `sin r` for `|r| <= pi/4` (110-digit
/// Decimal coefficients, max relative error 1.92e-11, ~2^-35.6); rounds once to `f32`.
#[inline]
fn sin_kernel32(r: f64) -> f32 {
    let z: f64 = r * r;
    let z2: f64 = z * z;
    let s: f64 = z2 * (-0.000_198_400_867_353_848_46 + z * 0.000_002_724_992_580_305_979)
        + (-0.166_666_666_638_552_9 + z * 0.008_333_331_874_710_208);
    (r + (r * z) * s) as f32
}

/// Clean-room degree-10 Chebyshev interpolation of `cos r` for `|r| <= pi/4` (110-digit
/// Decimal coefficients, max relative error 1.26e-12, ~2^-39.5); rounds once to `f32`.
#[inline]
fn cos_kernel32(r: f64) -> f32 {
    let z: f64 = r * r;
    let z2: f64 = z * z;
    let c: f64 = z2
        * (-0.001_388_888_767_201_679
            + z * (0.000_024_800_600_377_156_728 + z * -0.000_000_273_009_592_039_014_7))
        + (-0.5 + z * 0.041_666_666_664_321_2);
    (1.0 + z * c) as f32
}

pub fn hypot(x: f32, y: f32) -> f32 {
    if x.is_infinite() || y.is_infinite() {
        f32::INFINITY
    } else if x.is_nan() || y.is_nan() {
        f32::NAN
    } else {
        let dx: f64 = f64::from(x);
        let dy: f64 = f64::from(y);
        (dx * dx + dy * dy).sqrt() as f32
    }
}

pub fn pow(x: f32, y: f32) -> f32 {
    crate::pow(f64::from(x), f64::from(y)) as f32
}

pub fn atan2(y: f32, x: f32) -> f32 {
    crate::atan2(f64::from(y), f64::from(x)) as f32
}

macro_rules! rounded_once {
    ($($name:ident)*) => {
        $(pub fn $name(x: f32) -> f32 {
            crate::$name(f64::from(x)) as f32
        })*
    };
}
rounded_once!(ln log1p log2 log10 cbrt tan asin acos atan erf erfc);

/// Cold subnormal tail for [[std.f32.exp]] for `x` from `0xc2cf_f1b4` (`-103.972076`) through
/// `0xc2ae_ac50` (`-87.336548`), keeping the normal-range fast path compact and frameless.
#[cold]
fn exp32_subnormal(x: f32) -> f32 {
    crate::exp(x as f64) as f32
}

/// Out-of-fast-range `f32.sin_cos`: small angles (`|x| < 2^-12`, where `cos` rounds to `1.0`)
/// return `(x, 1.0)`, preserving subnormals and `-0.0`; Payne-Hanek for finite `|x| >= 10^4`,
/// and `(NaN, NaN)` matching `x - x` for infinities and NaN.
#[cold]
fn sin_cos_slow32(x: f32, ax: u32) -> (f32, f32) {
    if ax < 0x3980_0000 {
        (x, 1.0)
    } else if ax < INF {
        let (k, r) = reduce_large32(x.abs());
        let (s, c) = sin_cos_quadrant32(k, r);
        (if x < 0.0 { -s } else { s }, c)
    } else {
        let nan: f32 = x - x;
        (nan, nan)
    }
}

/// Branchless `sin r` where `k` is the quarter-turn count: `k` picks kernel and sign bit.
#[inline]
fn sin_quadrant32(k: u32, r: f64) -> f32 {
    sin_cos_quadrant32(k, r).0
}

/// Branchless `cos r` where `k` is the quarter-turn count: `k` picks kernel and sign bit.
#[inline]
fn cos_quadrant32(k: u32, r: f64) -> f32 {
    sin_cos_quadrant32(k, r).1
}

/// Branchless quarter-turn count and reduced angle for `|x| < 10^4`: `ROUND_MAGIC64`
/// gives round-to-nearest-even `q`, and the three-part split keeps the dropped tail below `2^-73`.
#[inline]
fn reduce_small32(xd: f64) -> (u32, f64) {
    let z: f64 = xd * INV_HALF_PI + ROUND_MAGIC64;
    let qf: f64 = z - ROUND_MAGIC64;
    let k: u32 = (z.to_bits() & 3) as u32;
    let r: f64 = ((xd - qf * HALF_PI_1) - qf * HALF_PI_2) - qf * HALF_PI_3;
    (k, r)
}

/// `sin x` for finite `|x| >= 10^4`: the integer Payne-Hanek reduction in
/// `reduce_large32`.
#[cold]
fn sin_large32(x: f32) -> f32 {
    let (k, r) = reduce_large32(x.abs());
    let v: f32 = sin_quadrant32(k, r);
    if x < 0.0 { -v } else { v }
}

/// `cos x` for finite `|x| >= 10^4`: the same reduction, and `cos` is even in `x`.
#[cold]
fn cos_large32(x: f32) -> f32 {
    let (k, r) = reduce_large32(x.abs());
    cos_quadrant32(k, r)
}
