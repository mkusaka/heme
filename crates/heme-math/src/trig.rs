//! `std/math/trig.blood`: sine, cosine and tangent, with their range reduction.
use crate::exp::*;
use crate::*;

pub(crate) const HALF_PI_1: f64 = 1.570_796_325_802_803;

pub(crate) const HALF_PI_2: f64 = 9.920_935_739_593_517e-10;

pub(crate) const HALF_PI_3: f64 = 5.721_188_709_663_575e-18;

pub(crate) const HALF_PI_4: f64 = 1.644_625_693_632_425_8e-26;

pub(crate) const HALF_PI_4_HI: f64 = f64::from_bits(0x3a94_5c06_e000_0000);

pub(crate) const HALF_PI_4_LO: f64 = f64::from_bits(0x38cc_d129_024e_088a);

pub(crate) const PIO2_HI: f64 = 1.570_796_326_794_896_6;

pub(crate) const PIO2_LO: f64 = 6.123_233_995_736_766e-17;

pub(crate) const PIO4_HI: f64 = 0.785_398_163_397_448_3;

pub(crate) const PIO4_LO: f64 = 3.061_616_997_868_383e-17;

pub(crate) const TWO_OVER_PI64: [u32; 38] = [
    0xa2f9_836e,
    0x4e44_1529,
    0xfc27_57d1,
    0xf534_ddc0,
    0xdb62_9599,
    0x3c43_9041,
    0xfe51_63ab,
    0xdebb_c561,
    0xb724_6e3a,
    0x424d_d2e0,
    0x0649_2eea,
    0x09d1_921c,
    0xfe1d_eb1c,
    0xb129_a73e,
    0xe882_35f5,
    0x2ebb_4484,
    0xe99c_7026,
    0xb45f_7e41,
    0x3991_d639,
    0x8353_39f4,
    0x9c84_5f8b,
    0xbdf9_283b,
    0x1ff8_97ff,
    0xde05_980f,
    0xef2f_118b,
    0x5a0a_6d1f,
    0x6d36_7ecf,
    0x27cb_09b7,
    0x4f46_3f66,
    0x9e5f_ea2d,
    0x7527_bac7,
    0xebe5_f17b,
    0x3d07_39f7,
    0x8a52_92ea,
    0x6bfb_5fb1,
    0x1f8d_5d08,
    0x5603_3046,
    0xfc7b_6bab,
];

pub(crate) fn bits_at64(prod: [u32; 10], at: u64) -> u64 {
    let wi: u64 = at >> 5;
    let s: u64 = at & 31;
    let lo: u64 = prod[(9 - wi) as usize] as u64;
    let mid: u64 = prod[(8 - wi) as usize] as u64;
    if s == 0 {
        lo | (mid << 32)
    } else {
        let hi: u64 = if wi < 8 {
            prod[(7 - wi) as usize] as u64
        } else {
            0
        };
        (lo >> s) | (mid << (32 - s)) | (hi << (64 - s))
    }
}

pub(crate) fn frac_to_rad_hilo64(f_hi: u64, f_lo: u64) -> (f64, f64) {
    if f_hi == 0 && f_lo == 0 {
        return (0.0, 0.0);
    }
    let (lz, nhi, nlo): (u64, u64, u64) = if f_hi != 0 {
        let z: u64 = f_hi.leading_zeros() as u64;
        if z == 0 {
            (0, f_hi, f_lo)
        } else {
            (z, (f_hi << z) | (f_lo >> (64 - z)), f_lo << z)
        }
    } else {
        let z2: u64 = f_lo.leading_zeros() as u64;
        (64 + z2, f_lo << z2, 0)
    };
    let a: f64 = ((nhi >> 38) as f64) * pow2_64_fast(-26);
    let b: f64 = (((nhi >> 12) & 0x3ff_ffff) as f64) * pow2_64_fast(-52);
    let c: f64 = ((((nhi & 0xfff) << 14) | (nlo >> 50)) as f64) * pow2_64_fast(-78);
    let hi: f64 = a * HALF_PI_1;
    let (m_hi, m_lo): (f64, f64) = two_sum64(a * HALF_PI_2, b * HALF_PI_1);
    let tail: f64 = m_lo + ((a * HALF_PI_3 + b * HALF_PI_2) + c * HALF_PI_1);
    let (s_hi, s_lo): (f64, f64) = two_sum64(hi, m_hi);
    let (r_hi, r_lo): (f64, f64) = two_sum64(s_hi, s_lo + tail);
    let scale: f64 = pow2_64_fast(-(lz as i64));
    (r_hi * scale, r_lo * scale)
}

/// Payne-Hanek reduction of finite `a = |x| >= 2^26` to `(q mod 4, r_hi, r_lo)` with
/// `r_hi + r_lo` in `[-pi/4, pi/4]`. Uses 8 words of [[TWO_OVER_PI64]] (256 bits) yielding
/// 128 fraction bits (>= 67 exact bits even after worst-case 61-bit cancellation near `k * pi/2`).
#[cold]
pub(crate) fn reduce_large_hilo64(a: f64) -> (u64, f64, f64) {
    let u: u64 = a.to_bits();
    let p: i64 = (((u >> 52u64) & 0x7ff) as i64).wrapping_sub(1075);
    let m: u64 = (u & 0x000f_ffff_ffff_ffff) | 0x0010_0000_0000_0000;
    let m_lo: u64 = m & 0xffff_ffff;
    let m_hi: u64 = m >> 32u64;
    let w0: u64 = if p >= 34 {
        (p.wrapping_sub(2) / 32) as u64
    } else {
        0
    };
    let mut prod: [u32; 10] = [0u32; 10];
    let mut carry: u64 = 0;
    for r in 0u64..8 {
        let j: u64 = 7u64.wrapping_sub(r);
        let v: u64 = m_lo
            .wrapping_mul(TWO_OVER_PI64[w0.wrapping_add(j) as usize] as u64)
            .wrapping_add(carry);
        prod[j.wrapping_add(2) as usize] = (v & 0xffff_ffff) as u32;
        carry = v >> 32u64;
    }
    prod[1] = carry as u32;
    carry = 0;
    for r in 0u64..8 {
        let j: u64 = 7u64.wrapping_sub(r);
        let v: u64 = (prod[j.wrapping_add(1) as usize] as u64)
            .wrapping_add(m_hi.wrapping_mul(TWO_OVER_PI64[w0.wrapping_add(j) as usize] as u64))
            .wrapping_add(carry);
        prod[j.wrapping_add(1) as usize] = (v & 0xffff_ffff) as u32;
        carry = v >> 32u64;
    }
    prod[0] = carry as u32;
    let bp: u64 = 32i64
        .wrapping_mul((w0 as i64).wrapping_add(8))
        .wrapping_sub(p) as u64;
    let q0: u64 = bits_at64(prod, bp) & 3;
    let f_hi: u64 = bits_at64(prod, bp.wrapping_sub(64));
    let f_lo: u64 = bits_at64(prod, bp.wrapping_sub(128));
    if (f_hi >> 63u64) == 1 {
        let new_lo: u64 = 0u64.wrapping_sub(f_lo);
        let borrow: u64 = if f_lo == 0 { 0 } else { 1 };
        let new_hi: u64 = 0u64.wrapping_sub(f_hi).wrapping_sub(borrow);
        let (rh, rl) = frac_to_rad_hilo64(new_hi, new_lo);
        (q0.wrapping_add(1) & 3, -rh, -rl)
    } else {
        let (rh, rl) = frac_to_rad_hilo64(f_hi, f_lo);
        (q0, rh, rl)
    }
}

pub(crate) const CODY_WAITE_LIMIT64: f64 = 67_108_864.0;

pub(crate) const PRIMARY_LIMIT64: f64 = 0.785_398_163_397_448_2;

pub(crate) const CW_CANCEL_LIMIT64: f64 = 3.051_757_812_5e-5;

/// Cold full-precision Cody-Waite fallback for `sin` when `|h1| < CW_CANCEL_LIMIT64`, kept in tail
/// position so callers can tail-call it and keep [[reduced_hilo64]] off the hot path.
#[cold]
pub(crate) fn sin_cancel64(x: f64, qf: f64) -> f64 {
    let (r, rl) = reduced_hilo64(x, qf);
    sin_quadrant64(qmod4(qf), r, rl)
}

/// Cold full-precision Cody-Waite fallback for `cos` when `|h1| < CW_CANCEL_LIMIT64`.
#[cold]
pub(crate) fn cos_cancel64(x: f64, qf: f64) -> f64 {
    let (r, rl) = reduced_hilo64(x, qf);
    cos_quadrant64(qmod4(qf), r, rl)
}

/// Single-Two-Sum Cody-Waite reduction for `PRIMARY_LIMIT64 <= |x| < 2^26`. Returns
/// `(qf, .Some((r, rl)))` when `|h1| >= CW_CANCEL_LIMIT64`, where FastTwoSum keeps the rounding
/// tail `rl` alongside `r`, or `(qf, .None)` so the caller can tail-call its `@cold`
/// [[reduced_hilo64]] fallback.
#[inline]
pub(crate) fn try_reduce_small64(x: f64) -> (f64, Option<(f64, f64)>) {
    let qf: f64 = quadrant64(x);
    let (h1, e1) = two_sum64(x - qf * HALF_PI_1, -qf * HALF_PI_2);
    if h1.abs() >= CW_CANCEL_LIMIT64 {
        let corr: f64 = (e1 - qf * HALF_PI_3) - qf * HALF_PI_4;
        let r: f64 = h1 + corr;
        let rl: f64 = corr - (r - h1);
        (qf, Some((r, rl)))
    } else {
        (qf, None)
    }
}

/// `sin x` in radians for every finite `f64`: compensated 4-part Cody-Waite below `2^26`, 1216-bit
/// integer Payne-Hanek beyond (within 1 ulp of exact up to `f64.MAX`; not correctly rounded to
/// 0.5 ulp). Preserves `-0.0`; NaN and infinities give NaN.
pub fn sin(x: f64) -> f64 {
    let a: f64 = x.abs();
    if a < PRIMARY_LIMIT64 {
        return if a == 0.0 { x } else { sin_kernel64(x, 0.0) };
    }
    if a < CODY_WAITE_LIMIT64 {
        let (qf, r) = try_reduce_small64(x);
        if let Some((rh, rl)) = r {
            sin_quadrant64(qmod4(qf), rh, rl)
        } else {
            sin_cancel64(x, qf)
        }
    } else if a < f64::INFINITY {
        let (k, rh, rl) = reduce_large_hilo64(a);
        let v: f64 = sin_quadrant64(k, rh, rl);
        if x < 0.0 { -v } else { v }
    } else {
        f64::NAN
    }
}

/// `cos x` in radians for every finite `f64`: [[std.f64.sin]]'s accuracy and domain, even in `x`.
pub fn cos(x: f64) -> f64 {
    let a: f64 = x.abs();
    if a < PRIMARY_LIMIT64 {
        return cos_kernel64(a, 0.0);
    }
    if a < CODY_WAITE_LIMIT64 {
        let (qf, r) = try_reduce_small64(x);
        if let Some((rh, rl)) = r {
            cos_quadrant64(qmod4(qf), rh, rl)
        } else {
            cos_cancel64(x, qf)
        }
    } else if a < f64::INFINITY {
        let (k, rh, rl) = reduce_large_hilo64(a);
        cos_quadrant64(k, rh, rl)
    } else {
        f64::NAN
    }
}

/// `(sin x, cos x)` in radians for every finite `f64`, sharing a single range reduction and
/// bit-identical to `([[std.f64.sin]](x), [[std.f64.cos]](x))`. NaN and infinities give `(NaN, NaN)`.
pub fn sin_cos(x: f64) -> (f64, f64) {
    let a: f64 = x.abs();
    if a < PRIMARY_LIMIT64 {
        return if a == 0.0 {
            (x, 1.0)
        } else {
            (sin_kernel64(x, 0.0), cos_kernel64(a, 0.0))
        };
    }
    if a < CODY_WAITE_LIMIT64 {
        let (qf, r) = try_reduce_small64(x);
        if let Some((rh, rl)) = r {
            sin_cos_quadrant64(qmod4(qf), rh, rl)
        } else {
            sin_cos_cancel64(x, qf)
        }
    } else if a < f64::INFINITY {
        let (k, rh, rl) = reduce_large_hilo64(a);
        let (s, c) = sin_cos_quadrant64(k, rh, rl);
        (if x < 0.0 { -s } else { s }, c)
    } else {
        (f64::NAN, f64::NAN)
    }
}

/// Branchless `(sin, cos)` for finite reduced `r` and quarter-turn count `k` mod 4: `k` selects
/// the swap and IEEE-754 sign-bit flips (`-x` is an exact sign-bit XOR for finite `f64`).
#[inline]
pub(crate) fn sin_cos_quadrant64(k: u64, r: f64, rl: f64) -> (f64, f64) {
    let sb: u64 = sin_kernel64(r, rl).to_bits();
    let cb: u64 = cos_kernel64(r, rl).to_bits();
    let swap: u64 = 0u64.wrapping_sub(k & 1);
    let diff: u64 = (sb ^ cb) & swap;
    let s_sign: u64 = (k & 2) << 62u64;
    let c_sign: u64 = (k.wrapping_add(1) & 2) << 62u64;
    (
        f64::from_bits((sb ^ diff) ^ s_sign),
        f64::from_bits((cb ^ diff) ^ c_sign),
    )
}

/// The nearest whole number of quarter turns to `x` (halves away from zero), as an exact whole
/// `f64` far inside `2^52` for `|x| < 2^26`.
#[inline]
pub(crate) fn quadrant64(x: f64) -> f64 {
    let y: f64 = x * INV_HALF_PI;
    (if y < 0.0 { y - 0.5 } else { y + 0.5 }).trunc()
}

/// Error-free `(hi, lo)` form of `x - qf pi/2` for `|x| < 2^26`: keeps 106-bit precision across
/// both high-cancellation poles and `|r|` near `pi/4`.
pub(crate) fn reduced_hilo64(x: f64, qf: f64) -> (f64, f64) {
    let hi0: f64 = x - qf * HALF_PI_1;
    let (h1, e1) = two_sum64(hi0, -qf * HALF_PI_2);
    let (h2, e2) = two_sum64(h1, -qf * HALF_PI_3);
    let (h3, e3) = two_sum64(h2, -qf * HALF_PI_4_HI);
    let (h4, e4) = two_sum64(h3, -qf * HALF_PI_4_LO);
    two_sum64(h4, ((e1 + e2) + e3) + e4)
}

pub(crate) fn div_dd64(nh: f64, nl: f64, dh: f64, dl: f64) -> f64 {
    let q0: f64 = nh / dh;
    let qh: f64 = veltkamp_hi64(q0);
    let ql: f64 = q0 - qh;
    let dhh: f64 = veltkamp_hi64(dh);
    let dll: f64 = dh - dhh;
    let p_hi: f64 = q0 * dh;
    let p_lo: f64 = ((qh * dhh - p_hi) + qh * dll + ql * dhh) + ql * dll;
    let rem: f64 = ((nh - p_hi) - p_lo) + nl - q0 * dl;
    q0 + rem / dh
}

pub(crate) fn kernel_tan64(x: f64, y: f64, odd: bool) -> f64 {
    let ax: f64 = x.abs();
    if ax < 7.450_580_596_923_828e-9 {
        if !odd {
            return x;
        }
        let a: f64 = x + y;
        let z0: f64 = hi_word64(a);
        let vc: f64 = (x - z0) + y;
        let t: f64 = -1.0 / a;
        let tt: f64 = hi_word64(t);
        return tt + t * ((1.0 + tt * z0) + tt * vc);
    }
    let fold: bool = ax >= 0.674_34;
    let (hx, hy, sign): (f64, f64, f64) = if fold {
        let (px, py, sg): (f64, f64, f64) = if x < 0.0 { (-x, -y, -1.0) } else { (x, y, 1.0) };
        let (sh, sl): (f64, f64) = two_sum64(PIO4_HI, -px);
        let lo: f64 = sl + (PIO4_LO - py);
        let h: f64 = sh + lo;
        (h, lo - (h - sh), sg)
    } else {
        (x, y, 1.0)
    };
    let z: f64 = hx * hx;
    let w: f64 = z * z;
    let r: f64 = 1.333_333_333_332_012_4e-1
        + w * (2.186_948_829_485_954_2e-2
            + w * (3.592_079_107_591_312_4e-3
                + w * (5.880_412_408_202_641e-4
                    + w * (7.817_944_429_395_571e-5 + w * -1.855_863_748_552_754_6e-5))));
    let v: f64 = z
        * (5.396_825_397_622_605e-2
            + w * (8.863_239_823_599_3e-3
                + w * (1.456_209_454_325_290_3e-3
                    + w * (2.464_631_348_184_699e-4
                        + w * (7.140_724_913_826_082e-5 + w * 2.590_730_518_636_337e-5)))));
    let s: f64 = z * hx;
    let poly: f64 = hy + z * (s * (r + v) + hy) + s * 3.333_333_333_333_341e-1;
    if fold {
        let rt: f64 = hx + poly;
        let re: f64 = poly - (rt - hx);
        if !odd {
            let (nh, nl0): (f64, f64) = two_sum64(1.0, -rt);
            let (dh, dl0): (f64, f64) = two_sum64(1.0, rt);
            return sign * div_dd64(nh, nl0 - re, dh, dl0 + re);
        } else {
            let (nh, nl0): (f64, f64) = two_sum64(1.0, rt);
            let (dh, dl0): (f64, f64) = two_sum64(1.0, -rt);
            return -sign * div_dd64(nh, nl0 + re, dh, dl0 - re);
        }
    }
    let a: f64 = hx + poly;
    if !odd {
        a
    } else {
        let z0: f64 = hi_word64(a);
        let vc: f64 = (hx - z0) + poly;
        let t: f64 = -1.0 / a;
        let tt: f64 = hi_word64(t);
        tt + t * ((1.0 + tt * z0) + tt * vc)
    }
}

/// `tan x` in radians for every finite `f64`: within 1 ulp across `(-f64.MAX, f64.MAX)`, reusing
/// Cody-Waite below `2^26` and 1216-bit integer Payne-Hanek beyond. Preserves `-0.0`; NaN and
/// infinities give NaN.
pub fn tan(x: f64) -> f64 {
    let a: f64 = x.abs();
    if a < CODY_WAITE_LIMIT64 {
        if a < PRIMARY_LIMIT64 {
            if a < 7.450_580_596_923_828e-9 {
                return x;
            }
            return kernel_tan64(x, 0.0, false);
        }
        let qf: f64 = quadrant64(x);
        let (hi, lo) = reduced_hilo64(x, qf);
        kernel_tan64(hi, lo, (qmod4(qf) & 1) != 0)
    } else if a < f64::INFINITY {
        let (k, rh, rl) = reduce_large_hilo64(a);
        let v: f64 = kernel_tan64(rh, rl, (k & 1) != 0);
        if x < 0.0 { -v } else { v }
    } else {
        f64::NAN
    }
}

/// `sin r` where `k` is the quarter-turn count mod 4: picks the kernel and its sign.
#[inline]
pub(crate) fn sin_quadrant64(k: u64, r: f64, rl: f64) -> f64 {
    let v: f64 = if k == 0 || k == 2 {
        sin_kernel64(r, rl)
    } else {
        cos_kernel64(r, rl)
    };
    if k < 2 { v } else { -v }
}

/// `cos r` where `k` is the quarter-turn count mod 4: picks the kernel and its sign.
#[inline]
pub(crate) fn cos_quadrant64(k: u64, r: f64, rl: f64) -> f64 {
    let v: f64 = if (k & 1) == 0 {
        cos_kernel64(r, rl)
    } else {
        sin_kernel64(r, rl)
    };
    if (k.wrapping_add(1) & 2) != 0 { -v } else { v }
}

/// `sin(x + y)` for `|x| <= pi/4` and low tail `|y| <= 0.5 ulp(x)`: clean-room degree-13
/// relative-minimax odd polynomial `x + (x * z) * P(z)` (max relative error `3.7e-18`, ~0.03
/// ulp) evaluated with Estrin's `w = z * z` split, plus the tail `y * cos(x) ~ y - 0.5 * z * y`
/// (omitted `y * z^2 / 24` is `< 0.01 ulp`). Callers handle `±0.0` before calling so `-0.0` keeps
/// its sign bit; `y = 0.0` folds out at primary call sites.
#[inline]
pub(crate) fn sin_kernel64(x: f64, y: f64) -> f64 {
    let z: f64 = x * x;
    let w: f64 = z * z;
    let q: f64 = (-0.166_666_666_666_666_3 + z * 0.008_333_333_333_322_118)
        + w * ((-0.000_198_412_698_295_895_4 + z * 2.755_731_362_138_567_6e-6)
            + w * (-2.505_074_776_285_035_5e-8 + z * 1.589_623_015_722_184_4e-10));
    let corr: f64 = (x * z) * q;
    if y == 0.0 {
        x + corr
    } else {
        x + (corr + (y - (0.5 * z) * y))
    }
}

/// `cos(x + y)` for `|x| <= pi/4` and low tail `|y| <= 0.5 ulp(x)`: clean-room degree-14
/// relative-minimax `1 - z / 2 + z^2 * S(z)` (max relative error `5.6e-20`), splitting `1 - z/2`
/// into an exact FastTwoSum pair `(a, lo)` and subtracting `y * sin(x) ~ y * x` (error `< 0.04
/// ulp`). `y = 0.0` folds out at primary call sites.
#[inline]
pub(crate) fn cos_kernel64(x: f64, y: f64) -> f64 {
    let z: f64 = x * x;
    let w: f64 = z * z;
    let s: f64 = (0.041_666_666_666_666_595 - z * 0.001_388_888_888_887_305_6)
        + w * ((2.480_158_728_885_170_4e-5 - z * 2.755_731_417_929_674e-7)
            + w * (2.087_570_084_197_473e-9 - z * 1.135_853_652_138_768_2e-11));
    let poly: f64 = w * s;
    let hz: f64 = 0.5 * z;
    let a: f64 = 1.0 - hz;
    let lo: f64 = (1.0 - a) - hz;
    if y == 0.0 {
        a + (lo + poly)
    } else {
        a + ((lo + poly) - y * x)
    }
}

/// `2 / pi` nearest `f64`, shared by `quadrant64` and `reduce_small32`.
pub const INV_HALF_PI: f64 = 0.636_619_772_367_581_4;

/// `pi/2 * 2^-64`: `PIO2_HI` with its exponent lowered by 64.
pub const HALF_PI_OVER_2P64: f64 = f64::from_bits(0x3bf9_21fb_5444_2d18);

/// `q mod 4` for an exact whole `qf` from [[quadrant64]] (`|qf| < 2^26`, well inside `2^51` where
/// `qf + 1.5 * 2^52` stays in `[2^52, 2^53)`): adding `1.5 * 2^52` encodes the integer in the low
/// mantissa bits, so masking the bits gives two's-complement mod 4 without a saturating
/// float-to-integer cast.
#[inline]
pub(crate) fn qmod4(qf: f64) -> u64 {
    (qf + 6_755_399_441_055_744.0).to_bits() & 3
}

/// Cold full-precision Cody-Waite fallback for `sin_cos` when `|h1| < CW_CANCEL_LIMIT64`.
#[cold]
pub(crate) fn sin_cos_cancel64(x: f64, qf: f64) -> (f64, f64) {
    let (r, rl) = reduced_hilo64(x, qf);
    sin_cos_quadrant64(qmod4(qf), r, rl)
}
