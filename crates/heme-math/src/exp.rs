//! `std/math/exp.blood`: exponentials, logarithms, powers and hyperbolic functions.
use crate::trig::div_dd64;
use crate::*;

pub(crate) const ROUND_MAGIC64: f64 = 6_755_399_441_055_744.0;

pub(crate) fn pow2_64_fast(k: i64) -> f64 {
    f64::from_bits(((k + 1023) as u64) << 52)
}

pub(crate) fn scale_exp64(p: f64, z: f64) -> f64 {
    let k: i64 = z.to_bits().wrapping_sub(0x4338_0000_0000_0000) as i64;
    if ((k + 1022) as u64) <= 2045 {
        p * pow2_64_fast(k)
    } else {
        let k1: i64 = if k < -1022 { -1022 } else { 1023 };
        pow2_64_fast(k1) * (p * pow2_64_fast(k - k1))
    }
}

pub(crate) const LN2_HI: f64 = 0.693_147_175_014_019;

pub(crate) const LN2_MID: f64 = 5.545_926_273_775_592e-9;

pub(crate) const LN2_LO: f64 = 2.319_046_813_846_299_6e-17;

pub(crate) const LN2_REST: f64 = LN2_MID + LN2_LO;

/// `e^x`, within 1 ulp. `w` in the kernel is exact, and `2^k` comes in two steps so that the
/// second reaches the subnormals.
pub fn exp(x: f64) -> f64 {
    let ax: u64 = x.to_bits() & 0x7fff_ffff_ffff_ffff;
    if ax >= 0x4086_2e00_0000_0000 {
        if ax > INF {
            return x;
        }
        if x > 709.782_712_893_384 {
            return f64::from_bits(INF);
        }
        if x < -745.133_219_101_941_2 {
            return 0.0;
        }
    }
    let z: f64 = x * 1.442_695_040_888_963_4 + ROUND_MAGIC64;
    let kf: f64 = z - ROUND_MAGIC64;
    scale_exp64(exp_kernel64(x - kf * LN2_HI, kf * LN2_REST), z)
}

pub fn exp2(x: f64) -> f64 {
    let ax: u64 = x.to_bits() & 0x7fff_ffff_ffff_ffff;
    if ax >= 0x4090_0000_0000_0000 {
        if ax > INF {
            return x;
        }
        if x >= 1024.0 {
            return f64::from_bits(INF);
        }
        if x <= -1075.0 {
            return 0.0;
        }
    }
    let z: f64 = x + ROUND_MAGIC64;
    let kf: f64 = z - ROUND_MAGIC64;
    scale_exp64(exp_kernel64((x - kf) * 0.693_147_180_559_945_3, 0.0), z)
}

pub(crate) fn exp_series64(r: f64) -> f64 {
    let z: f64 = r * r;
    let z2: f64 = z * z;
    let a: f64 = 0.5 + r * 0.166_666_666_666_666_69;
    let b: f64 = 0.041_666_666_666_666_664 + r * 0.008_333_333_333_330_063;
    let c: f64 = 0.001_388_888_888_888_655_4 + r * 0.000_198_412_698_630_480_88;
    let d: f64 = 0.000_024_801_587_317_140_55 + r * 0.000_002_755_726_846_858_861;
    let e: f64 = 0.000_000_275_572_829_756_853_6 + r * 0.000_000_025_100_381_408_718_377;
    let z3: f64 = z2 * z;
    let lo: f64 = z * (a + z * b);
    let hi: f64 = z2 * (z * (c + z * d) + z3 * (e + z * 0.000_000_002_091_123_371_180_266));
    lo + hi
}

pub(crate) fn expm1_kernel64(r: f64) -> f64 {
    r + exp_series64(r)
}

pub(crate) fn exp_kernel64(w: f64, t: f64) -> f64 {
    let s: f64 = 1.0 + w;
    s + (((1.0 - s) + w) + (exp_series64(w - t) - t))
}

pub(crate) const EXPM1_LN2_HI_BITS: u64 = 0x3fe6_2e42_fee0_0000;

pub(crate) const EXPM1_LN2_LO_BITS: u64 = 0x3dea_39ef_3579_3c76;

pub(crate) const EXPM1_Q1_BITS: u64 = 0xbfa1_1111_1111_10f4;

pub(crate) const EXPM1_Q2_BITS: u64 = 0x3f5a_01a0_19fe_5585;

pub(crate) const EXPM1_Q3_BITS: u64 = 0xbf14_ce19_9eaa_dbb7;

pub(crate) const EXPM1_Q4_BITS: u64 = 0x3ed0_cfca_86e6_5239;

pub(crate) const EXPM1_Q5_BITS: u64 = 0xbe8a_fdb7_6e09_c32d;

pub(crate) const EXPM1_TINY_BITS: u64 = 0x3c90_0000_0000_0000;

pub(crate) const EXPM1_HALF_LN2_BITS: u64 = 0x3fd6_2e42_fefa_39ef;

pub(crate) const EXPM1_THREE_HALF_LN2_BITS: u64 = 0x3ff0_a2b2_3f3b_ab73;

pub(crate) const EXPM1_NEG_SAT_BITS: u64 = 0x4043_687a_9f1a_f2b1;

pub(crate) const EXPM1_OVF_BITS: u64 = 0x4086_2e42_fefa_39f0;

pub(crate) const TANH_TINY_BITS: u64 = 0x3e30_0000_0000_0000;

pub(crate) const TANH_SAT_BITS: u64 = 0x4034_0000_0000_0000;

pub(crate) fn expm1_dd64(x: f64, mag: u64, sign: bool, need_lo: bool) -> (f64, f64) {
    let (k, r, c): (i64, f64, f64) = if mag > EXPM1_HALF_LN2_BITS {
        let ln2_hi: f64 = f64::from_bits(EXPM1_LN2_HI_BITS);
        let ln2_lo: f64 = f64::from_bits(EXPM1_LN2_LO_BITS);
        let (ki, hi, lo): (i64, f64, f64) = if mag < EXPM1_THREE_HALF_LN2_BITS {
            if !sign {
                (1, x - ln2_hi, ln2_lo)
            } else {
                (-1, x + ln2_hi, -ln2_lo)
            }
        } else {
            let z: f64 = f64::from_bits(IVLN2_FULL_BITS) * x + ROUND_MAGIC64;
            let kn: i64 = z.to_bits().wrapping_sub(0x4338_0000_0000_0000) as i64;
            let t: f64 = z - ROUND_MAGIC64;
            (kn, x - t * ln2_hi, t * ln2_lo)
        };
        let rr: f64 = hi - lo;
        (ki, rr, (hi - rr) - lo)
    } else {
        (0, x, 0.0)
    };
    let hfx: f64 = 0.5 * r;
    let hxs: f64 = r * hfx;
    let q1: f64 = f64::from_bits(EXPM1_Q1_BITS);
    let q2: f64 = f64::from_bits(EXPM1_Q2_BITS);
    let q3: f64 = f64::from_bits(EXPM1_Q3_BITS);
    let q4: f64 = f64::from_bits(EXPM1_Q4_BITS);
    let q5: f64 = f64::from_bits(EXPM1_Q5_BITS);
    let r1: f64 = 1.0 + hxs * (q1 + hxs * (q2 + hxs * (q3 + hxs * (q4 + hxs * q5))));
    let t: f64 = 3.0 - r1 * hfx;
    let e0: f64 = hxs * ((r1 - t) / (6.0 - r * t));
    if k == 0 {
        let d0: f64 = hxs - r * e0;
        return if need_lo {
            two_sum64(r, d0)
        } else {
            (r + d0, 0.0)
        };
    }
    let e: f64 = (r * (e0 - c) - c) - hxs;
    if ((k - 1) as u64) < 19 {
        let (s_hi, s_lo): (f64, f64) = two_sum64(1.0 - pow2_64_fast(-k), r);
        let scale: f64 = pow2_64_fast(k);
        if !need_lo {
            return ((s_hi + (s_lo - e)) * scale, 0.0);
        }
        let (p_hi, p_lo): (f64, f64) = two_sum64(s_hi, s_lo - e);
        return (p_hi * scale, p_lo * scale);
    }
    let (s_hi, s_lo): (f64, f64) = two_sum64(1.0, r);
    let (p_hi, p_lo): (f64, f64) = two_sum64(s_hi, s_lo - e);
    if k == 1024 {
        let half: f64 = pow2_64_fast(1023);
        return ((p_hi * 2.0) * half, (p_lo * 2.0) * half);
    }
    let scale: f64 = pow2_64_fast(k);
    let (out_hi, out_lo): (f64, f64) = two_sum64(p_hi * scale, -1.0);
    if need_lo {
        two_sum64(out_hi, out_lo + p_lo * scale)
    } else {
        (out_hi + (out_lo + p_lo * scale), 0.0)
    }
}

pub fn expm1(x: f64) -> f64 {
    let u: u64 = x.to_bits();
    let mag: u64 = u & 0x7fff_ffff_ffff_ffff;
    let sign: bool = (u >> 63) != 0;
    if mag.wrapping_sub(EXPM1_TINY_BITS) >= EXPM1_NEG_SAT_BITS - EXPM1_TINY_BITS {
        if mag > INF || mag < EXPM1_TINY_BITS {
            return x;
        }
        if sign {
            return -1.0;
        }
        if mag >= EXPM1_OVF_BITS {
            return f64::INFINITY;
        }
    }
    let (hi, lo): (f64, f64) = expm1_dd64(x, mag, sign, false);
    hi + lo
}

pub fn tanh(x: f64) -> f64 {
    let u: u64 = x.to_bits();
    let mag: u64 = u & 0x7fff_ffff_ffff_ffff;
    if mag.wrapping_sub(TANH_TINY_BITS) >= TANH_SAT_BITS - TANH_TINY_BITS {
        return if mag > INF || mag < TANH_TINY_BITS {
            x
        } else {
            f64::copysign(1.0, x)
        };
    }
    let mag2: u64 = mag + 0x0010_0000_0000_0000;
    let (e_hi, e_lo): (f64, f64) = expm1_dd64(f64::from_bits(mag2), mag2, false, true);
    let (d_hi, d_lo): (f64, f64) = two_sum64(2.0, e_hi);
    f64::copysign(div_dd64(e_hi, e_lo, d_hi, d_lo + e_lo), x)
}

pub(crate) const COSH_TINY_BITS: u64 = 0x3e40_0000_0000_0000;

pub(crate) const HYP_LARGE_BITS: u64 = 0x4036_0000_0000_0000;

pub(crate) const HYP_OVF64_BITS: u64 = 0x4086_33ce_8fb9_f87e;

pub(crate) fn half_exp64(ax: f64) -> f64 {
    let z: f64 = ax * f64::from_bits(IVLN2_FULL_BITS) + ROUND_MAGIC64;
    let kf: f64 = z - ROUND_MAGIC64;
    let p: f64 = exp_kernel64(ax - kf * LN2_HI, kf * LN2_REST);
    let k: i64 = (z.to_bits().wrapping_sub(0x4338_0000_0000_0000) as i64) - 1;
    if k <= 1023 {
        p * pow2_64_fast(k)
    } else {
        (p * 2.0) * pow2_64_fast(1023)
    }
}

pub fn sinh(x: f64) -> f64 {
    let mag: u64 = x.to_bits() & 0x7fff_ffff_ffff_ffff;
    if mag.wrapping_sub(TANH_TINY_BITS) >= HYP_OVF64_BITS - TANH_TINY_BITS {
        return if mag < TANH_TINY_BITS || mag > INF {
            x
        } else {
            f64::copysign(f64::INFINITY, x)
        };
    }
    let ax: f64 = f64::from_bits(mag);
    if mag >= HYP_LARGE_BITS {
        return f64::copysign(half_exp64(ax), x);
    }
    let (t_hi, t_lo): (f64, f64) = expm1_dd64(ax, mag, false, true);
    let (tp2_hi, tp2_e): (f64, f64) = two_sum64(2.0, t_hi);
    let tp2_lo: f64 = tp2_e + t_lo;
    let (p_hi, p_e): (f64, f64) = two_prod64(t_hi, tp2_hi);
    let n_lo: f64 = p_e + (t_hi * tp2_lo + t_lo * tp2_hi);
    let (d_hi, d_e): (f64, f64) = two_sum64(1.0, t_hi);
    f64::copysign(div_dd64(p_hi, n_lo, d_hi, d_e + t_lo) * 0.5, x)
}

pub fn cosh(x: f64) -> f64 {
    let mag: u64 = x.to_bits() & 0x7fff_ffff_ffff_ffff;
    if mag.wrapping_sub(COSH_TINY_BITS) >= HYP_OVF64_BITS - COSH_TINY_BITS {
        if mag < COSH_TINY_BITS {
            return 1.0;
        }
        return if mag > INF { x } else { f64::INFINITY };
    }
    let ax: f64 = f64::from_bits(mag);
    if mag >= HYP_LARGE_BITS {
        return half_exp64(ax);
    }
    let (t_hi, t_lo): (f64, f64) = expm1_dd64(ax, mag, false, true);
    let (sq_hi, sq_e): (f64, f64) = two_prod64(t_hi, t_hi);
    let sq_lo: f64 = sq_e + 2.0 * t_hi * t_lo;
    let (tp1_hi, tp1_e): (f64, f64) = two_sum64(1.0, t_hi);
    let d_hi: f64 = 2.0 * tp1_hi;
    let d_lo: f64 = 2.0 * (tp1_e + t_lo);
    let (n_hi, n_e): (f64, f64) = two_sum64(d_hi, sq_hi);
    div_dd64(n_hi, n_e + d_lo + sq_lo, d_hi, d_lo)
}

pub(crate) const IVLN2_HI_BITS: u64 = 0x3ff7_1547_6520_0000;

pub(crate) const IVLN2_LO_BITS: u64 = 0x3de7_05fc_2eef_a200;

pub(crate) const IVLN10_HI_BITS: u64 = 0x3fdb_cb7b_1520_0000;

pub(crate) const IVLN10_LO_BITS: u64 = 0x3dbb_9438_ca9a_add5;

pub(crate) const LOG10_2_HI_BITS: u64 = 0x3fd3_4413_509f_6000;

pub(crate) const LOG10_2_LO_BITS: u64 = 0x3d59_fef3_11f1_2b36;

pub(crate) fn log_special64(x: f64) -> f64 {
    let u: u64 = x.to_bits();
    let mag: u64 = u & 0x7fff_ffff_ffff_ffff;
    if mag > INF {
        x
    } else if mag == 0 {
        -f64::from_bits(INF)
    } else if (u >> 63) != 0 {
        f64::from_bits(0x7ff8_0000_0000_0000)
    } else {
        x
    }
}

pub(crate) fn log_tail64(f: f64, denom: f64, hfsq: f64) -> f64 {
    let s: f64 = f / denom;
    let z: f64 = s * s;
    let z2: f64 = z * z;
    let z4: f64 = z2 * z2;
    let q0: f64 = 0.3333333333333333 + z * 0.2;
    let q1: f64 = 0.14285714285714285 + z * 0.1111111111111111;
    let q2: f64 = 0.09090909090909091 + z * 0.07692307692307693;
    let q3: f64 = 0.06666666666666667 + z * 0.058823529411764705;
    let q4: f64 = 0.05263157894736842 + z * 0.047619047619047616;
    let p: f64 = (q0 + z2 * q1) + z4 * ((q2 + z2 * q3) + z4 * q4);
    s * (hfsq + 2.0 * z * p)
}

pub(crate) fn log_decomp64(x: f64) -> (f64, f64, f64) {
    let u0: u64 = x.to_bits();
    let small: bool = u0 < 0x0010_0000_0000_0000;
    let u: u64 = if small {
        (x * 18_014_398_509_481_984.0).to_bits()
    } else {
        u0
    };
    let u_adj: u64 = u + 0x0009_5f61_9980_c432;
    let exp_bits: u64 = u_adj.wrapping_sub(0x3ff0_0000_0000_0000) & 0xfff0_0000_0000_0000;
    let m: f64 = f64::from_bits(u.wrapping_sub(exp_bits));
    let f: f64 = m - 1.0;
    let hfsq: f64 = 0.5 * f * f;
    let r: f64 = log_tail64(f, m + 1.0, hfsq);
    let hi: f64 = f64::from_bits((f - hfsq).to_bits() & 0xffff_ffff_0000_0000);
    let lo: f64 = (f - hi) - hfsq + r;
    let k: f64 = (((u_adj >> 52) as i64) - (if small { 1077 } else { 1023 })) as f64;
    (k, hi, lo)
}

pub fn ln(x: f64) -> f64 {
    let u: u64 = x.to_bits();
    if u.wrapping_sub(1) >= INF - 1 {
        log_special64(x)
    } else {
        let (k, hi, lo): (f64, f64, f64) = log_decomp64(x);
        (k * LN2_HI) + ((k * LN2_MID + k * LN2_LO) + (lo + hi))
    }
}

pub(crate) const LOG1P_POS_K0_BITS: u64 = 0x3fda_8279_99fc_ef32;

pub(crate) const LOG1P_NEG_K0_BITS: u64 = 0x3fd2_bec3_3301_8866;

pub fn log1p(x: f64) -> f64 {
    let u: u64 = x.to_bits();
    let mag: u64 = u & 0x7fff_ffff_ffff_ffff;
    let sign: bool = (u >> 63) != 0;
    if mag.wrapping_sub(EXPM1_TINY_BITS) >= INF - EXPM1_TINY_BITS {
        if mag < EXPM1_TINY_BITS || mag > INF {
            return x;
        }
        return if sign { f64::NAN } else { x };
    }
    if sign && mag >= 0x3ff0_0000_0000_0000 {
        return if mag == 0x3ff0_0000_0000_0000 {
            f64::NEG_INFINITY
        } else {
            f64::NAN
        };
    }
    if (!sign && mag <= LOG1P_POS_K0_BITS) || (sign && mag <= LOG1P_NEG_K0_BITS) {
        let hfsq: f64 = 0.5 * x * x;
        return x - (hfsq - log_tail64(x, 2.0 + x, hfsq));
    }
    let (sum, corr): (f64, f64) = two_sum64(1.0, x);
    let us: u64 = sum.to_bits();
    let u_adj: u64 = us + 0x0009_5f61_9980_c432;
    let exp_bits: u64 = u_adj.wrapping_sub(0x3ff0_0000_0000_0000) & 0xfff0_0000_0000_0000;
    let m: f64 = f64::from_bits(us.wrapping_sub(exp_bits));
    let f: f64 = m - 1.0;
    let hfsq: f64 = 0.5 * f * f;
    let r: f64 = log_tail64(f, m + 1.0, hfsq);
    let kf: f64 = (((u_adj >> 52) as i64) - 1023) as f64;
    let (hi, lo): (f64, f64) = two_sum64(f, -hfsq);
    let (s_hi, s_lo): (f64, f64) = two_sum64(kf * LN2_HI, hi);
    s_hi + (s_lo + ((kf * LN2_MID + kf * LN2_LO) + (lo + r + corr / sum)))
}

pub fn log2(x: f64) -> f64 {
    let u: u64 = x.to_bits();
    if u.wrapping_sub(1) >= INF - 1 {
        log_special64(x)
    } else {
        let (k, hi, lo): (f64, f64, f64) = log_decomp64(x);
        let iv_hi: f64 = f64::from_bits(IVLN2_HI_BITS);
        let iv_lo: f64 = f64::from_bits(IVLN2_LO_BITS);
        let val_hi: f64 = hi * iv_hi;
        let val_lo: f64 = (lo + hi) * iv_lo + lo * iv_hi;
        let w: f64 = k + val_hi;
        (val_lo + ((k - w) + val_hi)) + w
    }
}

pub fn log10(x: f64) -> f64 {
    let u: u64 = x.to_bits();
    if u.wrapping_sub(1) >= INF - 1 {
        log_special64(x)
    } else {
        let (k, hi, lo): (f64, f64, f64) = log_decomp64(x);
        let iv_hi: f64 = f64::from_bits(IVLN10_HI_BITS);
        let iv_lo: f64 = f64::from_bits(IVLN10_LO_BITS);
        let val_hi: f64 = hi * iv_hi;
        let y: f64 = k * f64::from_bits(LOG10_2_HI_BITS);
        let val_lo: f64 = k * f64::from_bits(LOG10_2_LO_BITS) + (lo + hi) * iv_lo + lo * iv_hi;
        let w: f64 = y + val_hi;
        (val_lo + ((y - w) + val_hi)) + w
    }
}

pub(crate) fn is_odd_int64(y: f64) -> bool {
    let u: u64 = y.to_bits();
    let e: u64 = (u >> 52) & 0x7ff;
    if e < 1023 || e >= 1076 {
        false
    } else {
        let shift: u64 = 1075 - e;
        let m: u64 = (u & 0x000f_ffff_ffff_ffff) | 0x0010_0000_0000_0000;
        (m & ((1 << shift) - 1)) == 0 && ((m >> shift) & 1) == 1
    }
}

pub(crate) const IVLN2_26_BITS: u64 = 0x3ff7_1547_6800_0000;

pub(crate) const IVLN2_REM_BITS: u64 = 0xbe46_a3e8_0f44_4178;

pub(crate) const IVLN2_FULL_BITS: u64 = 0x3ff7_1547_652b_82fe;

pub(crate) const EXP2_SHIFT_BITS: u64 = 0x42d8_0000_0000_0000;

pub(crate) const POW_INV_C: [u64; 128] = [
    0x3ff0000000000000,
    0x3fefc07f00000000,
    0x3fef81f820000000,
    0x3fef4465a0000000,
    0x3fef07c1f0000000,
    0x3feecc07b0000000,
    0x3fee9131a8000000,
    0x3fee573ac8000000,
    0x3fee1e1e20000000,
    0x3fede5d6e0000000,
    0x3fedae6078000000,
    0x3fed77b658000000,
    0x3fed41d420000000,
    0x3fed0cb590000000,
    0x3fecd85688000000,
    0x3feca4b308000000,
    0x3fec71c720000000,
    0x3fec3f8f00000000,
    0x3fec0e0700000000,
    0x3febdd2b88000000,
    0x3febacf918000000,
    0x3feb7d6c40000000,
    0x3feb4e81b8000000,
    0x3feb203640000000,
    0x3feaf286c0000000,
    0x3feac57018000000,
    0x3fea98ef60000000,
    0x3fea6d01a8000000,
    0x3fea41a418000000,
    0x3fea16d3f8000000,
    0x3fe9ec8e98000000,
    0x3fe9c2d150000000,
    0x3fe9999998000000,
    0x3fe970e4f8000000,
    0x3fe948b100000000,
    0x3fe920fb48000000,
    0x3fe8f9c190000000,
    0x3fe8d30190000000,
    0x3fe8acb910000000,
    0x3fe886e5f0000000,
    0x3fe8618618000000,
    0x3fe83c9778000000,
    0x3fe8181818000000,
    0x3fe7f40600000000,
    0x3fe7d05f40000000,
    0x3fe7ad2208000000,
    0x3fe78a4c80000000,
    0x3fe767dce8000000,
    0x3fe745d178000000,
    0x3fe7242880000000,
    0x3fe702e060000000,
    0x3fe6e1f768000000,
    0x3fe6c16c18000000,
    0x3fe6a13cd0000000,
    0x3fe6816818000000,
    0x3fe661ec68000000,
    0x3fe642c858000000,
    0x3fe623fa78000000,
    0x3fe6058160000000,
    0x3fe5e75bb8000000,
    0x3fe5c98828000000,
    0x3fe5ac0568000000,
    0x3fe58ed230000000,
    0x3fe571ed40000000,
    0x3fe5555558000000,
    0x3fe5390948000000,
    0x3fe51d07e8000000,
    0x3fe5015018000000,
    0x3fe4e5e0a8000000,
    0x3fe4cab888000000,
    0x3fe4afd6a0000000,
    0x3fe49539e0000000,
    0x3fe47ae148000000,
    0x3fe460cbc8000000,
    0x3fe446f868000000,
    0x3fe42d6628000000,
    0x3fe4141418000000,
    0x3fe3fb0140000000,
    0x3fe3e22cc0000000,
    0x3fe3c995a8000000,
    0x3fe3b13b10000000,
    0x3fe3991c30000000,
    0x3fe3813810000000,
    0x3fe3698df0000000,
    0x3fe3521cf8000000,
    0x3fe33ae458000000,
    0x3fe323e348000000,
    0x3fe30d1900000000,
    0x3fe2f684c0000000,
    0x3fe2e025c0000000,
    0x3fe2c9fb50000000,
    0x3fe2b404b0000000,
    0x3fe29e4128000000,
    0x3fe288b010000000,
    0x3fe27350b8000000,
    0x3fe25e2270000000,
    0x3fe2492490000000,
    0x3fe2345678000000,
    0x3fe21fb780000000,
    0x3fe20b4710000000,
    0x3fe1f70480000000,
    0x3fe1e2ef38000000,
    0x3fe1cf06b0000000,
    0x3fe1bb4a40000000,
    0x3fe1a7b960000000,
    0x3fe1945380000000,
    0x3fe1811810000000,
    0x3fe16e0688000000,
    0x3fe15b1e60000000,
    0x3fe1485f10000000,
    0x3fe135c810000000,
    0x3fe12358e8000000,
    0x3fe1111110000000,
    0x3fe0fef010000000,
    0x3fe0ecf568000000,
    0x3fe0db20a8000000,
    0x3fe0c97150000000,
    0x3fe0b7e6f0000000,
    0x3fe0a68108000000,
    0x3fe0953f38000000,
    0x3fe0842108000000,
    0x3fe0732608000000,
    0x3fe0624dd0000000,
    0x3fe05197f8000000,
    0x3fe0410410000000,
    0x3fe03091b8000000,
    0x3fe0204080000000,
    0x3fe0101010000000,
];

pub(crate) const POW_LOG2_HI: [u64; 128] = [
    0x0000000000000000,
    0x3f86fe516f9a0000,
    0x3f96e7966eae0000,
    0x3fa11cd1acae0000,
    0x3fa6bad381198000,
    0x3fac4dfb012d0000,
    0x3fb0eb38cf3e8000,
    0x3fb3aa2fe96b4000,
    0x3fb663f6e3b3c000,
    0x3fb918a19f538000,
    0x3fbbc84230cf0000,
    0x3fbe72ebe861c000,
    0x3fc08c587b8a8000,
    0x3fc1dcd193b9e000,
    0x3fc32ae9e8f6a000,
    0x3fc476a9e8906000,
    0x3fc5c01a22e68000,
    0x3fc70742e079a000,
    0x3fc84c2be7444000,
    0x3fc98edd11f42000,
    0x3fcacf5e18110000,
    0x3fcc0db6bf6c0000,
    0x3fcd49ee37472000,
    0x3fce840bea312000,
    0x3fcfbc16a1ed2000,
    0x3fd0790ae53f0000,
    0x3fd11307dc446000,
    0x3fd1ac05ae6c2000,
    0x3fd24407b2fd5000,
    0x3fd2db1101887000,
    0x3fd37124c42f3000,
    0x3fd4064637236000,
    0x3fd49a7851927000,
    0x3fd52dbdfc7ac000,
    0x3fd5c01a2e713000,
    0x3fd6518feb13a000,
    0x3fd6e221cc2bc000,
    0x3fd771d2b0095000,
    0x3fd800a560ec2000,
    0x3fd88e9c75670000,
    0x3fd91bba8a907000,
    0x3fd9a8024365a000,
    0x3fda33760adbb000,
    0x3fdabe186df48000,
    0x3fdb47ebfcfdd000,
    0x3fdbd0f2ed54c000,
    0x3fdc592fb2eeb000,
    0x3fdce0a483429000,
    0x3fdd6753d1c5a000,
    0x3fdded3fd15f9000,
    0x3fde726a9208b000,
    0x3fdef6d680530000,
    0x3fdf7a8563be6000,
    0x3fdffd799fed0000,
    0x3fe03fda8886c800,
    0x3fe0809cf746d800,
    0x3fe0c10503003800,
    0x3fe10113af40e000,
    0x3fe140c9fb5a9000,
    0x3fe18028d1292800,
    0x3fe1bf312628c800,
    0x3fe1fde3d9756800,
    0x3fe23c41d53c2800,
    0x3fe27a4bfd967800,
    0x3fe2b803417a2800,
    0x3fe2f56877fe2800,
    0x3fe3327c71047000,
    0x3fe36f3ff4d88000,
    0x3fe3abb3f8d27800,
    0x3fe3e7d935bab000,
    0x3fe423b07f511800,
    0x3fe45f3aa0edb000,
    0x3fe49a784b147000,
    0x3fe4d56a5b1cb800,
    0x3fe5101181153000,
    0x3fe54a6e87afb000,
    0x3fe584821d945000,
    0x3fe5be4d0bfc6800,
    0x3fe5f7cfece76000,
    0x3fe6310b8720a000,
    0x3fe66a0096ef8000,
    0x3fe6a2af95279800,
    0x3fe6db1972c1c000,
    0x3fe7133ea447e800,
    0x3fe74b1fdde10000,
    0x3fe782bdc7e41000,
    0x3fe7ba18fe6fd800,
    0x3fe7f13224657800,
    0x3fe82809cff92000,
    0x3fe85ea0b16b2800,
    0x3fe894f744e54800,
    0x3fe8cb0e33e66800,
    0x3fe900e61ab05800,
    0x3fe9367f73f08000,
    0x3fe96bdad3efe000,
    0x3fe9a0f8d4f40800,
    0x3fe9d5da03156000,
    0x3fea0a7edbd47800,
    0x3fea3ee7f670c000,
    0x3fea7315c6fca800,
    0x3feaa708efbac000,
    0x3feadac1ef748000,
    0x3feb0e41209b2000,
    0x3feb41873561a800,
    0x3feb74949237d800,
    0x3feba769b50fa000,
    0x3febda0720be2800,
    0x3fec0c6d47d27000,
    0x3fec3e9ca1704800,
    0x3fec7095a9571000,
    0x3feca258dfe83000,
    0x3fecd3e69f13f800,
    0x3fed053f7008b000,
    0x3fed3663b533b000,
    0x3fed6753ead6b800,
    0x3fed981065c5d000,
    0x3fedc899aa874800,
    0x3fedf8f015e2e000,
    0x3fee291434ba2800,
    0x3fee59063f53b800,
    0x3fee88c6b41b1800,
    0x3feeb855ff317000,
    0x3feee7b479ff5000,
    0x3fef16e281680800,
    0x3fef45e08c87b000,
    0x3fef74aee8bb2000,
    0x3fefa34e145a6800,
    0x3fefd1be4cad5800,
];

pub(crate) const POW_LOG2_LO: [u64; 128] = [
    0x0000000000000000,
    0xbd378febe0ffc17a,
    0xbd3d4edcba91dae3,
    0xbd11ba07be9a2e23,
    0x3d309cef0666b0de,
    0x3d353f5150c3c6f2,
    0x3d06f378ce35cc9c,
    0xbcd3cd2fe32f765f,
    0x3d276413e7211928,
    0xbd34eb1336be543b,
    0x3d254a5a2259d59e,
    0xbcf77ced980b5733,
    0x3d21621514017f0a,
    0xbd2eb19c8f4e7f2e,
    0x3d345d618b712793,
    0xbd3240a71958a818,
    0x3d3e47cae3065d07,
    0x3d28c86f5ae67c69,
    0x3d36333553322fbd,
    0xbd358db2f1dd84f7,
    0xbd29669139ce13a2,
    0x3d04f95f58cfabb5,
    0xbd3e856e4cc59376,
    0xbd398d1a00b51d32,
    0x3cf4cd2f4a36a41b,
    0xbcf98b951a895820,
    0xbcd3df5bb6d76206,
    0xbd231e1b5ccef03b,
    0x3d3f12820cda7d09,
    0xbd291bf93323502f,
    0xbd39b199f162ab22,
    0xbd2fdebfab975703,
    0xbd24dc455c2db6fa,
    0x3d1424831f186015,
    0x3d26ae1446390236,
    0x3d22530b75de4c6b,
    0xbd3e5fe120d3a653,
    0x3d3b8a918982f6ce,
    0xbd22ea173cad9f21,
    0x3d37d2f93b7710f7,
    0xbd3203d6c9c8b1bf,
    0xbd28295b4db1975b,
    0x3d35b8c961dd7b00,
    0xbd31a3edcb4671aa,
    0x3d31e8747ef52c7c,
    0xbd3cd8ffff8238a0,
    0xbd268043ae63177d,
    0xbd2e6cd220bca908,
    0xbd2478e349231448,
    0xbd25025955157c07,
    0x3d2deedc4b38a818,
    0x3d336480bec103c4,
    0xbd09e6025c186fa5,
    0xbd2d4b3b6b2de721,
    0xbd2fc22242bc309c,
    0x3cc60ebde7565a64,
    0x3d257e192974e1ef,
    0xbd0fe3f7ca4100f2,
    0xbd1026e39dcdd78a,
    0x3d3db6c8b7162383,
    0x3d3bdda8557880ac,
    0xbcd87a159afbf162,
    0xbd1be6d502355eb8,
    0x3d3b6f68a19b0f58,
    0x3d1f00ad0bed2bf3,
    0x3d1206dfa1f8fc90,
    0xbd2d31f39c9d26c7,
    0x3ccb7bfe53b5d4f1,
    0xbcf688cb9cdad1ba,
    0x3d23b2841d2d4c4e,
    0xbd38db71598e3d18,
    0xbd38f205c854c29e,
    0x3d24fd65e687c927,
    0x3d27ce548324d5a4,
    0xbd3b76a8e7bcec9f,
    0x3d237398841f05ba,
    0xbd3577002e929fd4,
    0x3d2f983007b86b54,
    0x3d3afd5bb94c1281,
    0xbce7fb6161b370ef,
    0x3d3c9469fbe9a6eb,
    0xbd3b3ae62b4c3535,
    0xbd20d0c1319fa44d,
    0xbd210e10c1c82d12,
    0x3d360cc1d89d3050,
    0xbd3ead2c44eff38d,
    0xbd3775f3259af3ba,
    0x3cb46da3a508790b,
    0xbd26612af9dd21df,
    0xbd34f6255cb58448,
    0x3d1299237db4a763,
    0x3d36ff185a770cd4,
    0xbd3591bf89f67d63,
    0xbd3a5a56e7b1244d,
    0xbcf141a3bd2d8a1d,
    0x3d31bb5b0d7ed3bd,
    0x3d34686cd9b21592,
    0x3d375524c5180c1a,
    0x3d20b8cff3443b2d,
    0xbd2a9a778f4b9aa9,
    0x3d37d47294ae7c4c,
    0x3d391aa8e1f070a6,
    0x3d2756054382b7d1,
    0x3d363822312fb482,
    0x3d3e383e88c36237,
    0xbd312cc44ffb3851,
    0xbd24cbbca634e1db,
    0x3d22520ffcb133ed,
    0x3d3ef733b56a2ff3,
    0xbd094fd28abcc8c1,
    0x3d2208d543da9773,
    0xbd3a2dbea01efb91,
    0x3d2832f9e3e86d1a,
    0x3cf98c6da29a956c,
    0x3d1f1b45aee6e901,
    0xbcf6beea42675c2a,
    0x3d3989b3e3ba033b,
    0x3d0138f04faf0293,
    0xbcec2640ad4d6914,
    0xbd28c53f8594fdbc,
    0xbd3a9158877e87ed,
    0xbcfbb900672efaa3,
    0xbd20668234885fb4,
    0x3d3e5a0ec2449f1b,
    0x3d120f235909812a,
    0xbd164c8540ad6569,
    0x3d3900f8c1963f40,
    0xbd33bf96fe1772f6,
];

pub(crate) const POW_EXP2_HI: [u64; 64] = [
    0x3ff0000000000000,
    0x3ff02c9a3e778061,
    0x3ff059b0d3158574,
    0x3ff0874518759bc8,
    0x3ff0b5586cf9890f,
    0x3ff0e3ec32d3d1a2,
    0x3ff11301d0125b51,
    0x3ff1429aaea92de0,
    0x3ff172b83c7d517b,
    0x3ff1a35beb6fcb75,
    0x3ff1d4873168b9aa,
    0x3ff2063b88628cd6,
    0x3ff2387a6e756238,
    0x3ff26b4565e27cdd,
    0x3ff29e9df51fdee1,
    0x3ff2d285a6e4030b,
    0x3ff306fe0a31b715,
    0x3ff33c08b26416ff,
    0x3ff371a7373aa9cb,
    0x3ff3a7db34e59ff7,
    0x3ff3dea64c123422,
    0x3ff4160a21f72e2a,
    0x3ff44e086061892d,
    0x3ff486a2b5c13cd0,
    0x3ff4bfdad5362a27,
    0x3ff4f9b2769d2ca7,
    0x3ff5342b569d4f82,
    0x3ff56f4736b527da,
    0x3ff5ab07dd485429,
    0x3ff5e76f15ad2148,
    0x3ff6247eb03a5585,
    0x3ff6623882552225,
    0x3ff6a09e667f3bcd,
    0x3ff6dfb23c651a2f,
    0x3ff71f75e8ec5f74,
    0x3ff75feb564267c9,
    0x3ff7a11473eb0187,
    0x3ff7e2f336cf4e62,
    0x3ff82589994cce13,
    0x3ff868d99b4492ed,
    0x3ff8ace5422aa0db,
    0x3ff8f1ae99157736,
    0x3ff93737b0cdc5e5,
    0x3ff97d829fde4e50,
    0x3ff9c49182a3f090,
    0x3ffa0c667b5de565,
    0x3ffa5503b23e255d,
    0x3ffa9e6b5579fdbf,
    0x3ffae89f995ad3ad,
    0x3ffb33a2b84f15fb,
    0x3ffb7f76f2fb5e47,
    0x3ffbcc1e904bc1d2,
    0x3ffc199bdd85529c,
    0x3ffc67f12e57d14b,
    0x3ffcb720dcef9069,
    0x3ffd072d4a07897c,
    0x3ffd5818dcfba487,
    0x3ffda9e603db3285,
    0x3ffdfc97337b9b5f,
    0x3ffe502ee78b3ff6,
    0x3ffea4afa2a490da,
    0x3ffefa1bee615a27,
    0x3fff50765b6e4540,
    0x3fffa7c1819e90d8,
];

pub(crate) const POW_EXP2_LO: [u64; 64] = [
    0x0000000000000000,
    0xbc719083535b085d,
    0x3c8d73e2a475b465,
    0x3c6186be4bb284ff,
    0x3c98a62e4adc610b,
    0x3c403a1727c57b53,
    0xbc96c51039449b3a,
    0xbc932fbf9af1369e,
    0xbc819041b9d78a76,
    0x3c8e5b4c7b4968e4,
    0x3c9e016e00a2643c,
    0x3c8dc775814a8495,
    0x3c99b07eb6c70573,
    0x3c82bd339940e9d9,
    0x3c8612e8afad1255,
    0x3c90024754db41d5,
    0x3c86f46ad23182e4,
    0x3c932721843659a6,
    0xbc963aeabf42eae2,
    0xbc75e436d661f5e3,
    0x3c8ada0911f09ebc,
    0xbc5ef3691c309278,
    0x3c489b7a04ef80d0,
    0x3c73c1a3b69062f0,
    0x3c7d4397afec42e2,
    0xbc94b309d25957e3,
    0xbc807abe1db13cad,
    0x3c99bb2c011d93ad,
    0x3c96324c054647ad,
    0x3c9ba6f93080e65e,
    0xbc9383c17e40b497,
    0xbc9bb60987591c34,
    0xbc9bdd3413b26456,
    0xbc6bbe3a683c88ab,
    0xbc816e4786887a99,
    0xbc90245957316dd3,
    0xbc841577ee04992f,
    0x3c705d02ba15797e,
    0xbc9d4c1dd41532d8,
    0xbc9fc6f89bd4f6ba,
    0x3c96e9f156864b27,
    0x3c85cc13a2e3976c,
    0xbc675fc781b57ebc,
    0xbc9d185b7c1b85d1,
    0x3c7c7c46b071f2be,
    0xbc9359495d1cd533,
    0xbc9d2f6edb8d41e1,
    0x3c90fac90ef7fd31,
    0x3c97a1cd345dcc81,
    0xbc62805e3084d708,
    0xbc75584f7e54ac3b,
    0x3c823dd07a2d9e84,
    0x3c811065895048dd,
    0x3c92884dff483cad,
    0x3c7503cbd1e949db,
    0xbc9cbc3743797a9c,
    0x3c82ed02d75b3707,
    0x3c9c2300696db532,
    0xbc91a5cd4f184b5c,
    0x3c839e8980a9cc8f,
    0xbc9e9c23179c2893,
    0x3c9dc7f486a4b6b0,
    0x3c99d3e12dd8a18b,
    0x3c874853f3a5931e,
];

pub(crate) fn two_prod64(a: f64, b: f64) -> (f64, f64) {
    let p: f64 = a * b;
    let ah: f64 = veltkamp_hi64(a);
    let al: f64 = a - ah;
    let bh: f64 = veltkamp_hi64(b);
    let bl: f64 = b - bh;
    (p, (((ah * bh - p) + ah * bl) + al * bh) + al * bl)
}

pub(crate) fn pow_pos64_norm(ux: u64, top_x: u64, k_bias: i64, y: f64) -> f64 {
    let tmp: u64 = ux.wrapping_add(0x0000_1000_0000_0000);
    let top: u64 = tmp >> 52;
    let k: i64 = ((top as i64) - 1023) + k_bias;
    let i: u64 = (tmp >> 45) & 127;
    let carry: u64 = top.wrapping_sub(top_x) << 52;
    let m_bits: u64 = (ux & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000u64.wrapping_sub(carry);
    let m: f64 = f64::from_bits(m_bits);
    let inv_c: f64 = f64::from_bits(POW_INV_C[(i) as usize]);
    let log_hi: f64 = f64::from_bits(POW_LOG2_HI[(i) as usize]);
    let log_lo: f64 = f64::from_bits(POW_LOG2_LO[(i) as usize]);
    let p: f64 = m * inv_c;
    let r_hi: f64 = p - 1.0;
    let mh: f64 = f64::from_bits(m_bits & 0xffff_ffff_f800_0000);
    let ml: f64 = m - mh;
    let r_lo: f64 = (mh * inv_c - p) + ml * inv_c;
    let r2: f64 = r_hi * r_hi;
    let rh: f64 = veltkamp_hi64(r_hi);
    let rl: f64 = r_hi - rh;
    let r2_lo: f64 = ((rh * rh - r2) + 2.0 * rh * rl) + rl * rl;
    let a0: f64 = f64::from_bits(0x3fd5_5555_5555_5555) + r_hi * -0.25;
    let a1: f64 =
        f64::from_bits(0x3fc9_9999_9999_999a) + r_hi * f64::from_bits(0xbfc5_5555_5555_5555);
    let a2: f64 = f64::from_bits(0x3fc2_4924_9249_2492) + r_hi * -0.125;
    let a3: f64 =
        f64::from_bits(0x3fbc_71c7_1c71_c71c) + r_hi * f64::from_bits(0xbfb9_9999_9999_999a);
    let r4: f64 = r2 * r2;
    let poly: f64 = (r_hi * r2) * ((a0 + r2 * a1) + r4 * (a2 + r2 * a3));
    let r_corr: f64 = r_lo * ((1.0 - r_hi) + r2);
    let half_r2: f64 = -0.5 * r2;
    let ln_hi: f64 = r_hi + half_r2;
    let ln_lo: f64 = ((r_hi - ln_hi) + half_r2) + ((-0.5 * r2_lo + r_corr) + poly);
    let iv26: f64 = f64::from_bits(IVLN2_26_BITS);
    let lnh: f64 = veltkamp_hi64(ln_hi);
    let lnl: f64 = ln_hi - lnh;
    let m2h: f64 = ln_hi * iv26;
    let m2l: f64 = ((lnh * iv26 - m2h) + lnl * iv26)
        + (ln_hi * f64::from_bits(IVLN2_REM_BITS) + ln_lo * f64::from_bits(IVLN2_FULL_BITS));
    let k_log: f64 = (k as f64) + log_hi;
    let l2h0: f64 = k_log + m2h;
    let s_err: f64 = (k_log - l2h0) + m2h;
    let l2l0: f64 = (s_err + log_lo) + m2l;
    let l2h: f64 = l2h0 + l2l0;
    let l2l: f64 = (l2h0 - l2h) + l2l0;
    let ph: f64 = y * l2h;
    if ph.abs() > 1025.0 {
        if ph > 1025.0 {
            return f64::from_bits(INF);
        }
        if ph < -1077.0 {
            return 0.0;
        }
    }
    let (_, pe): (f64, f64) = two_prod64(y, l2h);
    let pl: f64 = pe + y * l2l;
    let shift: f64 = f64::from_bits(EXP2_SHIFT_BITS);
    let z: f64 = ph + shift;
    let kd: f64 = z - shift;
    let nu: u64 = z.to_bits().wrapping_sub(0x42d7_ffff_fffe_f000);
    let j: u64 = nu & 63;
    let ku: u64 = nu >> 6;
    let f: f64 = (ph - kd) + pl;
    let f2: f64 = f * f;
    let e0: f64 = f64::from_bits(0x3fe6_2e42_fefa_39ef) + f * f64::from_bits(0x3fce_bfbd_ff82_c58f);
    let e1: f64 = f64::from_bits(0x3fac_6b08_d704_a0c0) + f * f64::from_bits(0x3f83_b2ab_6fba_4e77);
    let e2: f64 = f64::from_bits(0x3f55_d87f_e78a_6731) + f * f64::from_bits(0x3f24_3091_2f86_c787);
    let epoly: f64 = f * ((e0 + f2 * e1) + (f2 * f2) * e2);
    let th: f64 = f64::from_bits(POW_EXP2_HI[(j) as usize]);
    let tl: f64 = f64::from_bits(POW_EXP2_LO[(j) as usize]);
    let res: f64 = th + (th * epoly + tl);
    if ku.wrapping_sub(66) <= 2045 {
        res * f64::from_bits((ku - 65) << 52)
    } else {
        pow_scale_slow64(ku, res)
    }
}

pub(crate) fn pow_scale_slow64(ku: u64, res: f64) -> f64 {
    if ku > 2112 {
        f64::from_bits(INF)
    } else if ku == 2112 {
        (res * 2.0) * f64::from_bits(0x7fe0_0000_0000_0000)
    } else if ku < 13 {
        0.0
    } else {
        pow2_64_fast((ku as i64) - 1024) * (res * f64::from_bits(0x3bf0_0000_0000_0000))
    }
}

pub(crate) fn pow_pos64(x: f64, y: f64) -> f64 {
    let inf: f64 = f64::from_bits(INF);
    let ux: u64 = x.to_bits();
    if ux == 0x3ff0_0000_0000_0000 {
        return 1.0;
    }
    let top_x: u64 = ux >> 52;
    let ay: u64 = y.to_bits() & 0x7fff_ffff_ffff_ffff;
    if top_x == 0x7ff {
        return if y > 0.0 { inf } else { 0.0 };
    }
    if ay >= 0x4400_0000_0000_0000 {
        return if (ux > 0x3ff0_0000_0000_0000) == (y > 0.0) {
            inf
        } else {
            0.0
        };
    }
    if top_x == 0 {
        let xs: u64 = (x * 18_014_398_509_481_984.0).to_bits();
        pow_pos64_norm(xs, xs >> 52, -54, y)
    } else {
        pow_pos64_norm(ux, top_x, 0, y)
    }
}

pub fn pow(x: f64, y: f64) -> f64 {
    let ux: u64 = x.to_bits();
    let uy: u64 = y.to_bits();
    let top_x: u64 = ux >> 52;
    let ay: u64 = uy & 0x7fff_ffff_ffff_ffff;
    if top_x.wrapping_sub(1) < 0x7fe && ay < 0x4400_0000_0000_0000 && uy != 0x3ff0_0000_0000_0000 {
        return pow_pos64_norm(ux, top_x, 0, y);
    }
    pow64_slow(x, y)
}

pub(crate) fn pow64_slow(x: f64, y: f64) -> f64 {
    if y == 0.0 || x == 1.0 {
        1.0
    } else if !(x == x) || !(y == y) {
        x + y
    } else if y == 1.0 {
        x
    } else if x == 0.0 {
        let neg_odd: bool = (x.to_bits() >> 63) == 1 && is_odd_int64(y);
        if y < 0.0 {
            let inf: f64 = f64::from_bits(INF);
            if neg_odd { -inf } else { inf }
        } else if neg_odd {
            -0.0
        } else {
            0.0
        }
    } else if x < 0.0 {
        let inf: f64 = f64::from_bits(INF);
        if y.is_infinite() {
            if x == -1.0 { 1.0 } else { pow_pos64(-x, y) }
        } else if x == -inf {
            let odd: bool = is_odd_int64(y);
            if y > 0.0 {
                if odd { -inf } else { inf }
            } else if odd {
                -0.0
            } else {
                0.0
            }
        } else if f64::trunc(y) != y {
            f64::from_bits(0x7ff8_0000_0000_0000)
        } else {
            let mag: f64 = pow_pos64(-x, y);
            if is_odd_int64(y) { -mag } else { mag }
        }
    } else {
        pow_pos64(x, y)
    }
}

/// The cube root, within 1 ulp and exact for exact cubes: a seed from a third of the exponent
/// bits, then four Newton steps.
pub fn cbrt(x: f64) -> f64 {
    if !(x == x) || x == 0.0 || x.abs() == f64::from_bits(INF) {
        x
    } else {
        let a: f64 = x.abs();
        let small: bool = a < 1.0e-290;
        let t: f64 = if small {
            a * 18_014_398_509_481_984.0
        } else {
            a
        };
        let inv3: f64 = 0.333_333_333_333_333_3;
        let y0: f64 = f64::from_bits((t.to_bits() / 3).wrapping_add(0x2aa0_0000_0000_0000));
        let y1: f64 = y0 + (t / (y0 * y0) - y0) * inv3;
        let y2: f64 = y1 + (t / (y1 * y1) - y1) * inv3;
        let y3: f64 = y2 + (t / (y2 * y2) - y2) * inv3;
        let y4: f64 = y3 + (t / (y3 * y3) - y3) * inv3;
        let r: f64 = if small { y4 * 3.814_697_265_625e-6 } else { y4 };
        r.copysign(x)
    }
}
