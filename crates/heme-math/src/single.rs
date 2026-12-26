//! `f32` functions of `std/math`. Most are the `f64` one rounded once.
//!
//! `exp`, `sin` and `cos` read a subnormal argument as zero, as in Blood.
use crate::exp::{LN2_HI, LN2_LO, LN2_MID, ROUND_MAGIC64, expm1_kernel64, pow2_64_fast};

const INF: u32 = 0x7f80_0000;
const SIGN: u32 = 1 << 31;

fn flush32(x: f32) -> f32 {
    let b: u32 = x.to_bits() & (SIGN - 1);
    if b == 0 || b >= 0x0080_0000 {
        x
    } else {
        f32::from_bits(x.to_bits() & SIGN)
    }
}

fn exp_kernel32(r: f32) -> f32 {
    let r2: f32 = r * r;
    let a: f32 = 1.0 + r;
    let b: f32 = r * 0.166_666_67 + 0.5;
    let c: f32 = r * 0.008_333_333_3 + 0.041_666_668;
    let d: f32 = r * 0.000_198_412_7 + 0.001_388_888_9;
    r2 * (r2 * (r2 * d + c) + b) + a
}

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
            return 0.0;
        }
        if x > 88.72284 {
            return f32::INFINITY;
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
        p * f32::from_bits(((k + 127) as u32) << 23)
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

pub fn sin(x: f32) -> f32 {
    let ax: u32 = x.to_bits() & 0x7fff_ffff;
    if ax.wrapping_sub(0x3980_0000) < 0x0c9c_4000 {
        let q: i32 = quadrant32(x);
        sin_cos_quadrant32(q, reduced32(x, q)).0
    } else if ax < 0x3980_0000 {
        flush32(x)
    } else if ax < INF {
        let (q, r) = reduce_large32(x.abs());
        let v: f32 = sin_cos_quadrant32(q, r).0;
        if x < 0.0 { -v } else { v }
    } else {
        x - x
    }
}

pub fn cos(x: f32) -> f32 {
    let ax: u32 = x.to_bits() & 0x7fff_ffff;
    if ax.wrapping_sub(0x0080_0000) < 0x459c_4000 {
        let q: i32 = quadrant32(x);
        sin_cos_quadrant32(q, reduced32(x, q)).1
    } else if ax < 0x0080_0000 {
        1.0
    } else if ax < INF {
        let (q, r) = reduce_large32(x.abs());
        sin_cos_quadrant32(q, r).1
    } else {
        x - x
    }
}

/// `(sin x, cos x)` from one range reduction, with the bits of [`sin`] and [`cos`].
pub fn sin_cos(x: f32) -> (f32, f32) {
    let ax: u32 = x.to_bits() & 0x7fff_ffff;
    if ax.wrapping_sub(0x3980_0000) < 0x0c9c_4000 {
        let q: i32 = quadrant32(x);
        sin_cos_quadrant32(q, reduced32(x, q))
    } else if ax < 0x3980_0000 {
        (flush32(x), 1.0)
    } else if ax < INF {
        let (q, r) = reduce_large32(x.abs());
        let (s, c) = sin_cos_quadrant32(q, r);
        (if x < 0.0 { -s } else { s }, c)
    } else {
        let nan: f32 = x - x;
        (nan, nan)
    }
}

fn sin_cos_quadrant32(q: i32, r: f32) -> (f32, f32) {
    let k: u32 = (q & 3) as u32;
    let sb: u32 = sin_kernel32(r).to_bits();
    let cb: u32 = cos_kernel32(r).to_bits();
    let swap: u32 = 0u32.wrapping_sub(k & 1);
    let diff: u32 = (sb ^ cb) & swap;
    (
        f32::from_bits((sb ^ diff) ^ ((k & 2) << 30)),
        f32::from_bits((cb ^ diff) ^ (((k + 1) & 2) << 30)),
    )
}

fn reduce_large32(a: f32) -> (i32, f32) {
    let t: [u32; 7] = two_over_pi_times32(a);
    let e: u32 = a.to_bits() >> 23;
    let frac: u64 = bits_at32(t, 278 - e);
    let q: i32 = (bits_at32(t, 342 - e) & 3) as i32;
    if (frac >> 63) == 1 {
        (q + 1, -times_half_pi32(0u64.wrapping_sub(frac)))
    } else {
        (q, times_half_pi32(frac))
    }
}

fn quadrant32(x: f32) -> i32 {
    let y: f32 = x * 0.636_619_77;
    (if y < 0.0 { y - 0.5 } else { y + 0.5 }) as i32
}

fn reduced32(x: f32, q: i32) -> f32 {
    let qf: f32 = q as f32;
    ((x - qf * 1.570_312_5) - qf * 0.000_483_751_296_997_070_312_5)
        - qf * 0.000_000_075_497_899_548_918_82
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

fn times_half_pi32(g: u64) -> f32 {
    if g == 0 {
        return 0.0;
    }
    let lz: u32 = g.leading_zeros();
    let gn: u64 = g << lz;
    let a: f32 = ((gn >> 52) & 4095) as f32;
    let b: f32 = ((gn >> 40) & 4095) as f32;
    let c: f32 = ((gn >> 28) & 4095) as f32;
    let d: f32 = ((gn >> 16) & 4095) as f32;
    let hi: f32 = a * 3.834_962_844_848_633e-4;
    let mid: f32 = b * 9.362_702_257_931_232e-8 + a * -1.087_300_915_969_535_7e-9;
    let lo: f32 = (c * 2.285_815_980_940_242_3e-11 + a * -2.125_521_980_644_862_2e-13)
        + (b * -2.654_543_251_878_749_3e-13 + d * 5.580_605_422_217_388_4e-15);
    let tail: f32 = c * -6.480_818_486_032_103e-17
        + (b * -5.189_262_648_058_745_6e-17 + a * 1.519_238_294_195_313e-17);
    (hi + (mid + (lo + tail))) * f32::from_bits((127 - lz) << 23)
}

fn sin_kernel32(r: f32) -> f32 {
    let z: f32 = r * r;
    let hi: f32 = z * 0.008_333_333_3 - 0.166_666_67;
    let lo: f32 = z * 0.000_002_755_731_9 - 0.000_198_412_7;
    r + (r * z) * (z * z * lo + hi)
}

fn cos_kernel32(r: f32) -> f32 {
    let z: f32 = r * r;
    let hi: f32 = z * 0.041_666_668 - 0.5;
    let mid: f32 = 0.000_024_801_587 - z * 0.000_000_275_573_19;
    let lo: f32 = z * mid - 0.001_388_888_9;
    1.0 + z * (z * z * lo + hi)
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
