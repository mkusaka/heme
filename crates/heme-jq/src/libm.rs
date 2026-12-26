//! Double-precision math, bit-identical to the pinned Blood release on every platform.
//!
//! Ported from Blood's `std/math` and `apps/bjq` (MIT License, Copyright (c) 2026 Anomaly), whose
//! argument reductions and coefficients derive in part from FDLIBM:
//!
//!   Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
//!   Developed at SunPro, a Sun Microsystems, Inc. business.
//!   Permission to use, copy, modify, and distribute this software is freely granted, provided
//!   that this notice is preserved.
//!
//! The operation order is significant. Do not simplify expressions here.
#![allow(
    clippy::excessive_precision,
    clippy::approx_constant,
    clippy::many_single_char_names,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::eq_op,
    clippy::if_same_then_else,
    clippy::needless_return,
    clippy::manual_range_contains,
    clippy::collapsible_else_if
)]

const INF: u64 = 0x7ff0_0000_0000_0000;
const SIGN: u64 = 1 << 63;

fn two_sum64(a: f64, b: f64) -> (f64, f64) {
    let s: f64 = a + b;
    let v: f64 = s - a;
    (s, (a - (s - v)) + (b - v))
}

fn hi_word64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0xffff_ffff_0000_0000)
}

fn veltkamp_hi64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0xffff_ffff_f800_0000)
}

const ROUND_MAGIC64: f64 = 6_755_399_441_055_744.0;

fn pow2_64_fast(k: i64) -> f64 {
    f64::from_bits(((k + 1023) as u64) << 52)
}

fn scale_exp64(p: f64, z: f64) -> f64 {
    let k: i64 = z.to_bits().wrapping_sub(0x4338_0000_0000_0000) as i64;
    if ((k + 1022) as u64) <= 2045 {
        p * pow2_64_fast(k)
    } else {
        let k1: i64 = if k < -1022 { -1022 } else { 1023 };
        pow2_64_fast(k1) * (p * pow2_64_fast(k - k1))
    }
}

const LN2_HI: f64 = 0.693_147_175_014_019;

const LN2_MID: f64 = 5.545_926_273_775_592e-9;

const LN2_LO: f64 = 2.319_046_813_846_299_6e-17;

const LN2_REST: f64 = LN2_MID + LN2_LO;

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

fn exp_series64(r: f64) -> f64 {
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

fn expm1_kernel64(r: f64) -> f64 {
    r + exp_series64(r)
}

fn exp_kernel64(w: f64, t: f64) -> f64 {
    let s: f64 = 1.0 + w;
    s + (((1.0 - s) + w) + (exp_series64(w - t) - t))
}

const EXPM1_LN2_HI_BITS: u64 = 0x3fe6_2e42_fee0_0000;

const EXPM1_LN2_LO_BITS: u64 = 0x3dea_39ef_3579_3c76;

const EXPM1_Q1_BITS: u64 = 0xbfa1_1111_1111_10f4;

const EXPM1_Q2_BITS: u64 = 0x3f5a_01a0_19fe_5585;

const EXPM1_Q3_BITS: u64 = 0xbf14_ce19_9eaa_dbb7;

const EXPM1_Q4_BITS: u64 = 0x3ed0_cfca_86e6_5239;

const EXPM1_Q5_BITS: u64 = 0xbe8a_fdb7_6e09_c32d;

const EXPM1_TINY_BITS: u64 = 0x3c90_0000_0000_0000;

const EXPM1_HALF_LN2_BITS: u64 = 0x3fd6_2e42_fefa_39ef;

const EXPM1_THREE_HALF_LN2_BITS: u64 = 0x3ff0_a2b2_3f3b_ab73;

const EXPM1_NEG_SAT_BITS: u64 = 0x4043_687a_9f1a_f2b1;

const EXPM1_OVF_BITS: u64 = 0x4086_2e42_fefa_39f0;

const TANH_TINY_BITS: u64 = 0x3e30_0000_0000_0000;

const TANH_SAT_BITS: u64 = 0x4034_0000_0000_0000;

fn expm1_dd64(x: f64, mag: u64, sign: bool, need_lo: bool) -> (f64, f64) {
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

const COSH_TINY_BITS: u64 = 0x3e40_0000_0000_0000;

const HYP_LARGE_BITS: u64 = 0x4036_0000_0000_0000;

const HYP_OVF64_BITS: u64 = 0x4086_33ce_8fb9_f87e;

fn half_exp64(ax: f64) -> f64 {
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

const IVLN2_HI_BITS: u64 = 0x3ff7_1547_6520_0000;

const IVLN2_LO_BITS: u64 = 0x3de7_05fc_2eef_a200;

const IVLN10_HI_BITS: u64 = 0x3fdb_cb7b_1520_0000;

const IVLN10_LO_BITS: u64 = 0x3dbb_9438_ca9a_add5;

const LOG10_2_HI_BITS: u64 = 0x3fd3_4413_509f_6000;

const LOG10_2_LO_BITS: u64 = 0x3d59_fef3_11f1_2b36;

fn log_special64(x: f64) -> f64 {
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

fn log_tail64(f: f64, denom: f64, hfsq: f64) -> f64 {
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

fn log_decomp64(x: f64) -> (f64, f64, f64) {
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

const LOG1P_POS_K0_BITS: u64 = 0x3fda_8279_99fc_ef32;

const LOG1P_NEG_K0_BITS: u64 = 0x3fd2_bec3_3301_8866;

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

fn is_odd_int64(y: f64) -> bool {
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

const IVLN2_26_BITS: u64 = 0x3ff7_1547_6800_0000;

const IVLN2_REM_BITS: u64 = 0xbe46_a3e8_0f44_4178;

const IVLN2_FULL_BITS: u64 = 0x3ff7_1547_652b_82fe;

const EXP2_SHIFT_BITS: u64 = 0x42d8_0000_0000_0000;

const POW_INV_C: [u64; 128] = [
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

const POW_LOG2_HI: [u64; 128] = [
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

const POW_LOG2_LO: [u64; 128] = [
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

const POW_EXP2_HI: [u64; 64] = [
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

const POW_EXP2_LO: [u64; 64] = [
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

fn two_prod64(a: f64, b: f64) -> (f64, f64) {
    let p: f64 = a * b;
    let ah: f64 = veltkamp_hi64(a);
    let al: f64 = a - ah;
    let bh: f64 = veltkamp_hi64(b);
    let bl: f64 = b - bh;
    (p, (((ah * bh - p) + ah * bl) + al * bh) + al * bl)
}

fn pow_pos64_norm(ux: u64, top_x: u64, k_bias: i64, y: f64) -> f64 {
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

fn pow_scale_slow64(ku: u64, res: f64) -> f64 {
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

fn pow_pos64(x: f64, y: f64) -> f64 {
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

fn pow64_slow(x: f64, y: f64) -> f64 {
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

const HALF_PI_1: f64 = 1.570_796_325_802_803;

const HALF_PI_2: f64 = 9.920_935_739_593_517e-10;

const HALF_PI_3: f64 = 5.721_188_709_663_575e-18;

const HALF_PI_4: f64 = 1.644_625_693_632_425_8e-26;

const HALF_PI_4_HI: f64 = f64::from_bits(0x3a94_5c06_e000_0000);

const HALF_PI_4_LO: f64 = f64::from_bits(0x38cc_d129_024e_088a);

const PIO2_HI: f64 = 1.570_796_326_794_896_6;

const PIO2_LO: f64 = 6.123_233_995_736_766e-17;

const PIO4_HI: f64 = 0.785_398_163_397_448_3;

const PIO4_LO: f64 = 3.061_616_997_868_383e-17;

const TWO_OVER_PI64: [u32; 38] = [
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

fn bits_at64(prod: [u32; 10], at: u64) -> u64 {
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

fn frac_to_rad_hilo64(f_hi: u64, f_lo: u64) -> (f64, f64) {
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

fn reduce_large_hilo64(a: f64) -> (i64, f64, f64) {
    let u: u64 = a.to_bits();
    let p: i64 = (((u >> 52) & 0x7ff) as i64) - 1075;
    let m: u64 = (u & 0x000f_ffff_ffff_ffff) | 0x0010_0000_0000_0000;
    let m_lo: u64 = m & 0xffff_ffff;
    let m_hi: u64 = m >> 32;
    let w0: u64 = if p >= 34 { ((p - 2) / 32) as u64 } else { 0 };
    let mut prod: [u32; 10] = [0; 10];
    let mut carry: u64 = 0;
    for r in 0u64..8 {
        let j: u64 = 7 - r;
        let v: u64 = m_lo * (TWO_OVER_PI64[(w0 + j) as usize] as u64) + carry;
        prod[(j + 2) as usize] = (v & 0xffff_ffff) as u32;
        carry = v >> 32;
    }
    prod[1] = carry as u32;
    carry = 0;
    for r in 0u64..8 {
        let j: u64 = 7 - r;
        let v: u64 = (prod[(j + 1) as usize] as u64)
            + m_hi * (TWO_OVER_PI64[(w0 + j) as usize] as u64)
            + carry;
        prod[(j + 1) as usize] = (v & 0xffff_ffff) as u32;
        carry = v >> 32;
    }
    prod[0] = carry as u32;
    let bp: u64 = (32 * ((w0 as i64) + 8) - p) as u64;
    let q0: i64 = (bits_at64(prod, bp) & 3) as i64;
    let f_hi: u64 = bits_at64(prod, bp - 64);
    let f_lo: u64 = bits_at64(prod, bp - 128);
    if (f_hi >> 63) == 1 {
        let new_lo: u64 = u64::wrapping_sub(0, f_lo);
        let borrow: u64 = if f_lo == 0 { 0 } else { 1 };
        let new_hi: u64 = u64::wrapping_sub(u64::wrapping_sub(0, f_hi), borrow);
        let (rh, rl): (f64, f64) = frac_to_rad_hilo64(new_hi, new_lo);
        ((q0 + 1) & 3, -rh, -rl)
    } else {
        let (rh, rl): (f64, f64) = frac_to_rad_hilo64(f_hi, f_lo);
        (q0, rh, rl)
    }
}

const CODY_WAITE_LIMIT64: f64 = 67_108_864.0;

const PRIMARY_LIMIT64: f64 = 0.785_398_163_397_448_2;

const CW_CANCEL_LIMIT64: f64 = 3.051_757_812_5e-5;

fn sin_cancel64(x: f64, q: i64) -> f64 {
    let (r, _) = reduced_hilo64(x, q);
    sin_quadrant64(q, r)
}

fn cos_cancel64(x: f64, q: i64) -> f64 {
    let (r, _) = reduced_hilo64(x, q);
    cos_quadrant64(q, r)
}

fn try_reduce_small64(x: f64) -> (i64, Option<f64>) {
    let q = quadrant64(x);
    let qf = q as f64;
    let (h1, e1) = two_sum64(x - qf * HALF_PI_1, -qf * HALF_PI_2);
    if h1.abs() >= CW_CANCEL_LIMIT64 {
        (q, Some(h1 + ((e1 - qf * HALF_PI_3) - qf * HALF_PI_4)))
    } else {
        (q, None)
    }
}

pub fn sin(x: f64) -> f64 {
    let a: f64 = x.abs();
    if a < PRIMARY_LIMIT64 {
        return if a == 0.0 { x } else { sin_kernel64(x) };
    }
    if a < CODY_WAITE_LIMIT64 {
        let (q, r) = try_reduce_small64(x);
        if let Some(rv) = r {
            sin_quadrant64(q, rv)
        } else {
            sin_cancel64(x, q)
        }
    } else if a < f64::INFINITY {
        let (q, r, _): (i64, f64, f64) = reduce_large_hilo64(a);
        let v: f64 = sin_quadrant64(q, r);
        if x < 0.0 { -v } else { v }
    } else {
        f64::NAN
    }
}

pub fn cos(x: f64) -> f64 {
    let a: f64 = x.abs();
    if a < PRIMARY_LIMIT64 {
        return cos_kernel64(a);
    }
    if a < CODY_WAITE_LIMIT64 {
        let (q, r) = try_reduce_small64(x);
        if let Some(rv) = r {
            cos_quadrant64(q, rv)
        } else {
            cos_cancel64(x, q)
        }
    } else if a < f64::INFINITY {
        let (q, r, _): (i64, f64, f64) = reduce_large_hilo64(a);
        cos_quadrant64(q, r)
    } else {
        f64::NAN
    }
}

fn quadrant64(x: f64) -> i64 {
    let y: f64 = x * 0.636_619_772_367_581_4;
    (if y < 0.0 { y - 0.5 } else { y + 0.5 }) as i64
}

fn reduced_hilo64(x: f64, q: i64) -> (f64, f64) {
    let qf: f64 = q as f64;
    let hi0: f64 = x - qf * HALF_PI_1;
    let (h1, e1): (f64, f64) = two_sum64(hi0, -qf * HALF_PI_2);
    let (h2, e2): (f64, f64) = two_sum64(h1, -qf * HALF_PI_3);
    let (h3, e3): (f64, f64) = two_sum64(h2, -qf * HALF_PI_4_HI);
    let (h4, e4): (f64, f64) = two_sum64(h3, -qf * HALF_PI_4_LO);
    two_sum64(h4, ((e1 + e2) + e3) + e4)
}

fn div_dd64(nh: f64, nl: f64, dh: f64, dl: f64) -> f64 {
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

fn kernel_tan64(x: f64, y: f64, odd: bool) -> f64 {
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

pub fn tan(x: f64) -> f64 {
    let a: f64 = x.abs();
    if a < CODY_WAITE_LIMIT64 {
        if a < PRIMARY_LIMIT64 {
            if a < 7.450_580_596_923_828e-9 {
                return x;
            }
            return kernel_tan64(x, 0.0, false);
        }
        let q: i64 = quadrant64(x);
        let (hi, lo): (f64, f64) = reduced_hilo64(x, q);
        kernel_tan64(hi, lo, (q & 1) != 0)
    } else if a < f64::INFINITY {
        let (q, rh, rl): (i64, f64, f64) = reduce_large_hilo64(a);
        let v: f64 = kernel_tan64(rh, rl, (q & 1) != 0);
        if x < 0.0 { -v } else { v }
    } else {
        f64::NAN
    }
}

fn sin_quadrant64(q: i64, r: f64) -> f64 {
    let k: i64 = q & 3;
    let v: f64 = if k == 0 || k == 2 {
        sin_kernel64(r)
    } else {
        cos_kernel64(r)
    };
    if k < 2 { v } else { -v }
}

fn cos_quadrant64(q: i64, r: f64) -> f64 {
    let k: i64 = q & 3;
    let v: f64 = if (k & 1) == 0 {
        cos_kernel64(r)
    } else {
        sin_kernel64(r)
    };
    if ((k + 1) & 2) != 0 { -v } else { v }
}

fn sin_kernel64(r: f64) -> f64 {
    let z: f64 = r * r;
    let q = 0.16666666666666666
        - z * (0.008333333333333333
            - z * (0.0001984126984126984
                - z * (0.0000027557319223985893
                    - z * (0.00000002505210838544172
                        - z * (1.6059043836821613e-10 - z * 7.647163731819817e-13)))));
    r - (r * z) * q
}

fn cos_kernel64(r: f64) -> f64 {
    let z: f64 = r * r;
    1.0 - z
        * (0.5
            - z * (0.041666666666666664
                - z * (0.001388888888888889
                    - z * (0.0000248015873015873
                        - z * (0.0000002755731922398589
                            - z * (0.00000000208767569878681
                                - z * (1.1470745597729725e-11 - z * 4.779477332387385e-14)))))))
}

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

fn asin_rational64(t: f64) -> f64 {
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

fn hypot_kernel64(a: f64, b: f64) -> f64 {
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

fn atan2_64_slow(y: f64, x: f64) -> f64 {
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

const ERFC_TINY_BITS: u64 = 0x3c70_0000_0000_0000;

const ERF_QUARTER_BITS: u64 = 0x3fd0_0000_0000_0000;

const ERF_SMALL_BITS: u64 = 0x3feb_0000_0000_0000;

const ERF_MID_BITS: u64 = 0x3ff4_0000_0000_0000;

const ERFC_SPLIT_BITS: u64 = 0x4006_db6d_0000_0000;

const ERF_SAT_BITS: u64 = 0x4018_0000_0000_0000;

const ERFC_ZERO_BITS: u64 = 0x403c_0000_0000_0000;

const ERF_EFX8: f64 = f64::from_bits(0x3ff0_6eba_8214_db69);

const ERF_ERX: f64 = f64::from_bits(0x3feb_0ac1_6000_0000);

const ERF_PP0: f64 = f64::from_bits(0x3fc0_6eba_8214_db68);

const ERF_PP1: f64 = f64::from_bits(0xbfd4_cd7d_691c_b913);

const ERF_PP2: f64 = f64::from_bits(0xbf9d_2a51_dbd7_194f);

const ERF_PP3: f64 = f64::from_bits(0xbf77_a291_2366_68e4);

const ERF_PP4: f64 = f64::from_bits(0xbef8_ead6_1200_16ac);

const ERF_QQ1: f64 = f64::from_bits(0x3fd9_7779_cdda_dc09);

const ERF_QQ2: f64 = f64::from_bits(0x3fb0_a54c_5536_ceba);

const ERF_QQ3: f64 = f64::from_bits(0x3f74_d022_c4d3_6b0f);

const ERF_QQ4: f64 = f64::from_bits(0x3f21_5dc9_221c_1a10);

const ERF_QQ5: f64 = f64::from_bits(0xbed0_9c43_42a2_6120);

const ERF_PA0: f64 = f64::from_bits(0xbf63_59b8_bef7_7538);

const ERF_PA1: f64 = f64::from_bits(0x3fda_8d00_ad92_b34d);

const ERF_PA2: f64 = f64::from_bits(0xbfd7_d240_fbb8_c3f1);

const ERF_PA3: f64 = f64::from_bits(0x3fd4_5fca_8051_20e4);

const ERF_PA4: f64 = f64::from_bits(0xbfbc_6398_3d3e_28ec);

const ERF_PA5: f64 = f64::from_bits(0x3fa2_2a36_5997_95eb);

const ERF_PA6: f64 = f64::from_bits(0xbf61_bf38_0a96_073f);

const ERF_QA1: f64 = f64::from_bits(0x3fbb_3e66_18ee_e323);

const ERF_QA2: f64 = f64::from_bits(0x3fe1_4af0_92eb_6f33);

const ERF_QA3: f64 = f64::from_bits(0x3fb2_635c_d99f_e9a7);

const ERF_QA4: f64 = f64::from_bits(0x3fc0_2660_e763_351f);

const ERF_QA5: f64 = f64::from_bits(0x3f8b_edc2_6b51_dd1c);

const ERF_QA6: f64 = f64::from_bits(0x3f88_8b54_5735_151d);

const ERF_RA0: f64 = f64::from_bits(0xbf84_3412_600d_6435);

const ERF_RA1: f64 = f64::from_bits(0xbfe6_3416_e4ba_7360);

const ERF_RA2: f64 = f64::from_bits(0xc025_1e04_41b0_e726);

const ERF_RA3: f64 = f64::from_bits(0xc04f_300a_e4cb_a38d);

const ERF_RA4: f64 = f64::from_bits(0xc064_4cb1_8428_2266);

const ERF_RA5: f64 = f64::from_bits(0xc067_135c_ebcc_abb2);

const ERF_RA6: f64 = f64::from_bits(0xc054_5265_57e4_d2f2);

const ERF_RA7: f64 = f64::from_bits(0xc023_a0ef_c69a_c25c);

const ERF_SA1: f64 = f64::from_bits(0x4033_a6b9_bd70_7687);

const ERF_SA2: f64 = f64::from_bits(0x4061_350c_526a_e721);

const ERF_SA3: f64 = f64::from_bits(0x407b_290d_d58a_1a71);

const ERF_SA4: f64 = f64::from_bits(0x4084_2b19_21ec_2868);

const ERF_SA5: f64 = f64::from_bits(0x407a_d021_5770_0314);

const ERF_SA6: f64 = f64::from_bits(0x405b_28a3_ee48_ae2c);

const ERF_SA7: f64 = f64::from_bits(0x401a_47ef_8e48_4a93);

const ERF_SA8: f64 = f64::from_bits(0xbfae_eff2_ee74_9a62);

const ERF_RB0: f64 = f64::from_bits(0xbf84_3412_39e8_6f4a);

const ERF_RB1: f64 = f64::from_bits(0xbfe9_93ba_70c2_85de);

const ERF_RB2: f64 = f64::from_bits(0xc031_c209_555f_995a);

const ERF_RB3: f64 = f64::from_bits(0xc064_145d_43c5_ed98);

const ERF_RB4: f64 = f64::from_bits(0xc083_ec88_1375_f228);

const ERF_RB5: f64 = f64::from_bits(0xc090_0461_6a2e_5992);

const ERF_RB6: f64 = f64::from_bits(0xc07e_384e_9bdc_383f);

const ERF_SB1: f64 = f64::from_bits(0x403e_568b_261d_5190);

const ERF_SB2: f64 = f64::from_bits(0x4074_5cae_221b_9f0a);

const ERF_SB3: f64 = f64::from_bits(0x4098_02eb_189d_5118);

const ERF_SB4: f64 = f64::from_bits(0x40a8_ffb7_688c_246a);

const ERF_SB5: f64 = f64::from_bits(0x40a3_f219_cedf_3be6);

const ERF_SB6: f64 = f64::from_bits(0x407d_a874_e79f_e763);

const ERF_SB7: f64 = f64::from_bits(0xc036_70e2_4271_2d62);

fn erf_small_tails64(z: f64) -> (f64, f64) {
    let r2: f64 = ERF_PP2 + z * (ERF_PP3 + z * ERF_PP4);
    let s1: f64 = ERF_QQ1 + z * (ERF_QQ2 + z * (ERF_QQ3 + z * (ERF_QQ4 + z * ERF_QQ5)));
    (r2, s1)
}

fn erf_small_ratio64(x: f64) -> f64 {
    let z: f64 = x * x;
    let (r2, s1): (f64, f64) = erf_small_tails64(z);
    (ERF_PP0 + z * (ERF_PP1 + z * r2)) / (1.0 + z * s1)
}

fn erfc_small_dd64(x: f64) -> f64 {
    let (zh, zl): (f64, f64) = two_prod64(x, x);
    let (r2, s1): (f64, f64) = erf_small_tails64(zh);
    let (r1h, r1e): (f64, f64) = two_prod64(zh, r2);
    let (t1h, t1e): (f64, f64) = two_sum64(ERF_PP1, r1h);
    let t1l: f64 = t1e + r1e + zl * r2;
    let (r0h, r0e): (f64, f64) = two_prod64(zh, t1h);
    let (rh, re): (f64, f64) = two_sum64(ERF_PP0, r0h);
    let rl: f64 = re + r0e + zh * t1l + zl * t1h;
    let (s0h, s0e): (f64, f64) = two_prod64(zh, s1);
    let (sh, se): (f64, f64) = two_sum64(1.0, s0h);
    let sl: f64 = se + s0e + zl * s1;
    let (omx_h, omx_l): (f64, f64) = two_sum64(0.5, 0.5 - x);
    let (ah, ae): (f64, f64) = two_prod64(omx_h, sh);
    let (bh, be): (f64, f64) = two_prod64(x, rh);
    let (nh, ne): (f64, f64) = two_sum64(ah, -bh);
    let nl: f64 = ne + (ae + omx_h * sl + omx_l * sh) - (be + x * rl);
    div_dd64(nh, nl, sh, sl)
}

fn erf_mid_tails64(s: f64) -> (f64, f64) {
    let p2: f64 = ERF_PA2 + s * (ERF_PA3 + s * (ERF_PA4 + s * (ERF_PA5 + s * ERF_PA6)));
    let q1: f64 =
        ERF_QA1 + s * (ERF_QA2 + s * (ERF_QA3 + s * (ERF_QA4 + s * (ERF_QA5 + s * ERF_QA6))));
    (p2, q1)
}

fn erf_mid64(ax: f64) -> f64 {
    let s: f64 = ax - 1.0;
    let (p2, q1): (f64, f64) = erf_mid_tails64(s);
    ERF_ERX + (ERF_PA0 + s * (ERF_PA1 + s * p2)) / (1.0 + s * q1)
}

fn erfc_mid_dd64(ax: f64) -> f64 {
    let s: f64 = ax - 1.0;
    let (p2, q1): (f64, f64) = erf_mid_tails64(s);
    let (m1h, m1e): (f64, f64) = two_prod64(s, p2);
    let (p1h, p1e): (f64, f64) = two_sum64(ERF_PA1, m1h);
    let (p0h, p0e): (f64, f64) = two_prod64(s, p1h);
    let (ph, pe): (f64, f64) = two_sum64(ERF_PA0, p0h);
    let pl: f64 = pe + p0e + s * (p1e + m1e);
    let (q0h, q0e): (f64, f64) = two_prod64(s, q1);
    let (qh, qe): (f64, f64) = two_sum64(1.0, q0h);
    let ql: f64 = qe + q0e;
    let c: f64 = 1.0 - ERF_ERX;
    let (ah, ae): (f64, f64) = two_prod64(c, qh);
    let (nh, ne): (f64, f64) = two_sum64(ah, -ph);
    div_dd64(nh, ne + ae + c * ql - pl, qh, ql)
}

fn erfc_tail64(mag: u64, ax: f64) -> f64 {
    let s: f64 = 1.0 / (ax * ax);
    let (r, big_s): (f64, f64) = if mag < ERFC_SPLIT_BITS {
        let rn: f64 = ERF_RA0
            + s * (ERF_RA1
                + s * (ERF_RA2
                    + s * (ERF_RA3 + s * (ERF_RA4 + s * (ERF_RA5 + s * (ERF_RA6 + s * ERF_RA7))))));
        let sn: f64 = 1.0
            + s * (ERF_SA1
                + s * (ERF_SA2
                    + s * (ERF_SA3
                        + s * (ERF_SA4
                            + s * (ERF_SA5 + s * (ERF_SA6 + s * (ERF_SA7 + s * ERF_SA8)))))));
        (rn, sn)
    } else {
        let rn: f64 = ERF_RB0
            + s * (ERF_RB1
                + s * (ERF_RB2 + s * (ERF_RB3 + s * (ERF_RB4 + s * (ERF_RB5 + s * ERF_RB6)))));
        let sn: f64 = 1.0
            + s * (ERF_SB1
                + s * (ERF_SB2
                    + s * (ERF_SB3 + s * (ERF_SB4 + s * (ERF_SB5 + s * (ERF_SB6 + s * ERF_SB7))))));
        (rn, sn)
    };
    let z: f64 = hi_word64(ax);
    let (sh, sl): (f64, f64) = two_sum64(-z * z - 0.5625, (z - ax) * (z + ax) + r / big_s);
    let z_rnd: f64 = sh * f64::from_bits(IVLN2_FULL_BITS) + ROUND_MAGIC64;
    let kf: f64 = z_rnd - ROUND_MAGIC64;
    let red: f64 = (((sh - kf * LN2_HI) - kf * LN2_MID) - kf * LN2_LO) + sl;
    let (eh, el): (f64, f64) = two_sum64(1.0, expm1_kernel64(red));
    scale_exp64(div_dd64(eh, el, ax, 0.0), z_rnd)
}

pub fn erf(x: f64) -> f64 {
    let mag: u64 = x.to_bits() & 0x7fff_ffff_ffff_ffff;
    if mag >= INF {
        return if mag > INF { x } else { f64::copysign(1.0, x) };
    }
    if mag < ERF_SMALL_BITS {
        if mag < TANH_TINY_BITS {
            return 0.125 * (8.0 * x + ERF_EFX8 * x);
        }
        return x + x * erf_small_ratio64(x);
    }
    if mag >= ERF_SAT_BITS {
        return f64::copysign(1.0, x);
    }
    let ax: f64 = f64::from_bits(mag);
    let y: f64 = if mag < ERF_MID_BITS {
        erf_mid64(ax)
    } else {
        1.0 - erfc_tail64(mag, ax)
    };
    f64::copysign(y, x)
}

pub fn erfc(x: f64) -> f64 {
    let u: u64 = x.to_bits();
    let mag: u64 = u & 0x7fff_ffff_ffff_ffff;
    let sign: bool = (u >> 63) != 0;
    if mag >= INF {
        return if mag > INF {
            x
        } else if sign {
            2.0
        } else {
            0.0
        };
    }
    if mag < ERF_SMALL_BITS {
        if mag < ERFC_TINY_BITS {
            return 1.0;
        }
        if sign || mag < ERF_QUARTER_BITS {
            return 1.0 - (x + x * erf_small_ratio64(x));
        }
        return erfc_small_dd64(x);
    }
    if mag < ERFC_ZERO_BITS {
        if sign && mag >= ERF_SAT_BITS {
            return 2.0;
        }
        let ax: f64 = f64::from_bits(mag);
        let r: f64 = if mag < ERF_MID_BITS {
            erfc_mid_dd64(ax)
        } else {
            erfc_tail64(mag, ax)
        };
        return if sign { 2.0 - r } else { r };
    }
    if sign { 2.0 } else { 0.0 }
}

const ELEM_MANT: u64 = 4_503_599_627_370_495;

const ELEM_HIDDEN: u64 = 4_503_599_627_370_496;

const ELEM_SIGN: u64 = 9_223_372_036_854_775_808;

const ELEM_LN2: f64 = 0.6931471805599453094172321214581766;

fn elem_nan() -> f64 {
    f64::NAN
}

pub fn elem_frexp(x: f64) -> (f64, f64) {
    let u: u64 = x.to_bits();
    let e: u64 = (u >> 52) & 0x7ff;
    if e == 0x7ff {
        return (x, 0.0);
    }
    if (u << 1) == 0 {
        return (x, 0.0);
    }
    let sign: u64 = u & ELEM_SIGN;
    if e != 0 {
        let frac: u64 = sign | (0x3fe << 52) | (u & ELEM_MANT);
        return (f64::from_bits(frac), (((e as i64) - 1022) as f64));
    }
    let mant: u64 = u & ELEM_MANT;
    let c: u64 = mant.leading_zeros() as u64;
    let p: u64 = 63 - c;
    let frac: u64 = sign | (0x3fe << 52) | ((mant << (52 - p)) & ELEM_MANT);
    (f64::from_bits(frac), (((p as i64) - 1073) as f64))
}

pub fn elem_modf(x: f64) -> (f64, f64) {
    if x != x {
        return (x, x);
    }
    if f64::is_infinite(x) {
        return (f64::copysign(0.0, x), x);
    }
    if x == 0.0 {
        return (x, x);
    }
    let whole: f64 = f64::trunc(x);
    (f64::copysign(x - whole, x), whole)
}

pub fn elem_logb(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if f64::is_infinite(x) {
        return f64::abs(x);
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    let u: u64 = x.to_bits();
    let e: u64 = (u >> 52) & 0x7ff;
    if e != 0 {
        return ((e as i64) - 1023) as f64;
    }
    let mant: u64 = u & ELEM_MANT;
    let c: u64 = mant.leading_zeros() as u64;
    let p: u64 = 63 - c;
    (p as f64) - 1074.0
}

pub fn elem_significand(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if f64::is_infinite(x) {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    let (frac, _) = elem_frexp(x);
    frac * 2.0
}

pub fn elem_acosh(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x < 1.0 {
        return elem_nan();
    }
    if f64::is_infinite(x) {
        return x;
    }
    if x == 1.0 {
        return 0.0;
    }
    if x < 2.0 {
        let t: f64 = x - 1.0;
        return log1p(t + f64::sqrt(t * (t + 2.0)));
    }
    if x > 1.0e154 {
        return ln(x) + ELEM_LN2;
    }
    ln(x + f64::sqrt(x * x - 1.0))
}

pub fn elem_asinh(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if f64::is_infinite(x) {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    let a: f64 = f64::abs(x);
    let r: f64 = if a < 0.5 {
        log1p(a + (a * a) / (1.0 + f64::sqrt(1.0 + a * a)))
    } else if a > 1.0e154 {
        ln(a) + ELEM_LN2
    } else {
        ln(a + f64::sqrt(a * a + 1.0))
    };
    f64::copysign(r, x)
}

pub fn elem_atanh(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x == 1.0 {
        return f64::INFINITY;
    }
    if x == -1.0 {
        return f64::NEG_INFINITY;
    }
    if f64::abs(x) > 1.0 {
        return elem_nan();
    }
    if x == 0.0 {
        return x;
    }
    let a: f64 = f64::abs(x);
    let r: f64 = 0.5 * log1p((2.0 * a) / (1.0 - a));
    f64::copysign(r, x)
}

pub fn elem_exp10(x: f64) -> f64 {
    if x > 309.0 {
        return f64::INFINITY;
    }
    if x < -324.0 {
        return 0.0;
    }
    let (h, l) = sp_mul(x, 0.0, 2.302585092994046, -2.1707562233822494e-16);
    sp_exp(h, l)
}

pub fn elem_ldexp(x: f64, n: i64) -> f64 {
    if x != x {
        return x;
    }
    if f64::is_infinite(x) {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    if n > 2100 {
        return f64::copysign(f64::INFINITY, x);
    }
    if n < -2200 {
        return 0.0 * x;
    }
    let u: u64 = x.to_bits();
    let sign: u64 = u & ELEM_SIGN;
    let e: u64 = (u >> 52) & 0x7ff;
    if e == 0 {
        return elem_ldexp(x * 4_503_599_627_370_496.0, n - 52);
    }
    let target: i64 = (e as i64) + n;
    if target >= 0x7ff {
        if sign != 0 {
            return f64::NEG_INFINITY;
        }
        return f64::INFINITY;
    }
    if target >= 1 {
        let bits: u64 = sign | ((target as u64) << 52) | (u & ELEM_MANT);
        return f64::from_bits(bits);
    }
    let shift: i64 = 1 - target;
    if shift >= 54 {
        return 0.0 * x;
    }
    let full: u64 = (u & ELEM_MANT) | ELEM_HIDDEN;
    let sh: u64 = shift as u64;
    let kept: u64 = full >> sh;
    let rem: u64 = full & ((1 << sh) - 1);
    let half: u64 = 1 << (sh - 1);
    let rounded: u64 = if rem > half || (rem == half && (kept & 1) == 1) {
        kept + 1
    } else {
        kept
    };
    f64::from_bits(sign | rounded)
}

fn elem_int32(x: f64) -> i32 {
    if x != x {
        return -2_147_483_647 - 1;
    }
    if x >= 2_147_483_648.0 {
        return -2_147_483_647 - 1;
    }
    if x < -2_147_483_648.0 {
        return -2_147_483_647 - 1;
    }
    x as i32
}

pub fn elem_nextafter(x: f64, y: f64) -> f64 {
    if x != x || y != y {
        return elem_nan();
    }
    if x == y {
        return y;
    }
    let ux: u64 = x.to_bits();
    if x == 0.0 {
        return f64::from_bits((y.to_bits() & ELEM_SIGN) | 1);
    }
    let up: bool = (x < y) == ((ux & ELEM_SIGN) == 0);
    if up {
        f64::from_bits(ux + 1)
    } else {
        f64::from_bits(ux - 1)
    }
}

pub fn elem_scalb(x: f64, n: f64) -> f64 {
    if x != x || n != n {
        return elem_nan();
    }
    if n == 0.0 {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    if f64::is_infinite(x) {
        return x;
    }
    if n >= 2_147_483_648.0 {
        if x > 0.0 {
            return f64::INFINITY;
        }
        return f64::NEG_INFINITY;
    }
    if n < -2_147_483_648.0 {
        return 0.0 * x;
    }
    if f64::trunc(n) != n {
        return elem_nan();
    }
    elem_ldexp(x, elem_int32(n) as i64)
}

pub fn elem_fdim(x: f64, y: f64) -> f64 {
    if x != x || y != y {
        return elem_nan();
    }
    if x > y {
        return x - y;
    }
    0.0
}

fn elem_decompose(a: f64) -> (u64, i64) {
    let u: u64 = a.to_bits();
    let e: u64 = (u >> 52) & 0x7ff;
    let mant: u64 = u & ELEM_MANT;
    if e != 0 {
        return (mant | ELEM_HIDDEN, (e as i64) - 1075);
    }
    let c: u64 = mant.leading_zeros() as u64;
    let p: u64 = 63 - c;
    (mant << (52 - p), (p as i64) - 1126)
}

pub fn elem_remainder(x: f64, y: f64) -> f64 {
    if x != x || y != y {
        return elem_nan();
    }
    if f64::is_infinite(x) || y == 0.0 {
        return elem_nan();
    }
    if f64::is_infinite(y) {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    let ax: f64 = f64::abs(x);
    let ay: f64 = f64::abs(y);
    let (mx, ex) = elem_decompose(ax);
    let (my, ey) = elem_decompose(ay);
    if ex < ey {
        let d: i64 = ey - ex;
        if d >= 2 {
            return x;
        }
        if mx <= my {
            return x;
        }
        let diff: u64 = (my << 1) - mx;
        let v: f64 = elem_ldexp(diff as f64, ex);
        if (x.to_bits() & ELEM_SIGN) != 0 {
            return v;
        }
        return -v;
    }
    if ex == ey {
        if mx == my {
            return 0.0 * x;
        }
        if mx < my {
            if (mx << 1) <= my {
                return x;
            }
            let diff: u64 = my - mx;
            let v: f64 = elem_ldexp(diff as f64, ex);
            if (x.to_bits() & ELEM_SIGN) != 0 {
                return v;
            }
            return -v;
        }
    }
    let mut rem: u64 = mx;
    let mut parity: u64 = 0;
    if rem >= my {
        rem -= my;
        parity = 1;
    }
    let steps: u64 = (ex - ey) as u64;
    let mut i: u64 = 0;
    while i < steps {
        rem <<= 1;
        parity = 0;
        if rem >= my {
            rem -= my;
            parity = 1;
        }
        i += 1;
    }
    let twice: u64 = rem << 1;
    let round_up: bool = twice > my || (twice == my && parity == 1);
    let mag: u64 = if round_up { my - rem } else { rem };
    let r: f64 = elem_ldexp(mag as f64, ey);
    let negative: bool = ((x.to_bits() & ELEM_SIGN) != 0) != round_up;
    if negative {
        return -r;
    }
    r
}

fn elem_two_prod(a: f64, b: f64) -> (f64, f64) {
    let mut aa: f64 = a;
    let mut bb: f64 = b;
    let big: f64 = f64::from_bits(0x7c90_0000_0000_0000);
    if f64::abs(aa) > big {
        aa *= f64::from_bits(0x1e60_0000_0000_0000);
        bb *= f64::from_bits(0x6180_0000_0000_0000);
    } else if f64::abs(bb) > big {
        bb *= f64::from_bits(0x1e60_0000_0000_0000);
        aa *= f64::from_bits(0x6180_0000_0000_0000);
    }
    let p: f64 = aa * bb;
    let ca: f64 = aa * 134_217_729.0;
    let ahi: f64 = ca - (ca - aa);
    let alo: f64 = aa - ahi;
    let cb: f64 = bb * 134_217_729.0;
    let bhi: f64 = cb - (cb - bb);
    let blo: f64 = bb - bhi;
    let err: f64 = ((ahi * bhi - p) + ahi * blo + alo * bhi) + alo * blo;
    (p, err)
}

fn elem_two_sum(a: f64, b: f64) -> (f64, f64) {
    let s: f64 = a + b;
    let bb: f64 = s - a;
    let err: f64 = (a - (s - bb)) + (b - bb);
    (s, err)
}

fn sp_add(ah: f64, al: f64, bh: f64, bl: f64) -> (f64, f64) {
    let (s, e) = elem_two_sum(ah, bh);
    elem_two_sum(s, e + al + bl)
}

fn sp_mul(ah: f64, al: f64, bh: f64, bl: f64) -> (f64, f64) {
    let (p, e) = elem_two_prod(ah, bh);
    elem_two_sum(p, e + ah * bl + al * bh)
}

fn sp_div(ah: f64, al: f64, bh: f64, bl: f64) -> (f64, f64) {
    let q1: f64 = ah / bh;
    let (p, e) = elem_two_prod(q1, bh);
    let r: f64 = (ah - p) + (al - e - q1 * bl);
    elem_two_sum(q1, r / bh)
}

fn sp_abs(x: f64) -> f64 {
    if x < 0.0 { 0.0 - x } else { x }
}

fn sp_max(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn sp_exp_pair(h: f64, l: f64) -> (f64, f64) {
    if h != h {
        return (h, 0.0);
    }
    if h > 710.0 {
        return (f64::INFINITY, 0.0);
    }
    if h < -746.0 {
        return (0.0, 0.0);
    }
    let k = f64::round(h / ELEM_LN2);
    let (ph, pl) = sp_mul(k, 0.0, ELEM_LN2, 2.3190468138462996e-17);
    let (rh, rl) = sp_add(h, l, -ph, -pl);
    let mut th = 1.0;
    let mut tl = 0.0;
    let mut sh = 1.0;
    let mut sl = 0.0;
    for i in 1..25 {
        let (a, b) = sp_mul(th, tl, rh, rl);
        let (c, d) = sp_div(a, b, i as f64, 0.0);
        let (e, f) = sp_add(sh, sl, c, d);
        sh = e;
        sl = f;
        th = c;
        tl = d;
        if sp_abs(c) < 1e-33 {
            break;
        }
    }
    let n = k as i64;
    (elem_ldexp(sh, n), elem_ldexp(sl, n))
}

pub fn sp_exp(h: f64, l: f64) -> f64 {
    let (a, b) = sp_exp_pair(h, l);
    a + b
}

fn sp_j0_series(x: f64) -> (f64, f64) {
    let h: f64 = 0.5 * x;
    let (h2, h2e) = elem_two_prod(h, h);
    let mut t_h: f64 = 1.0;
    let mut t_l: f64 = 0.0;
    let mut s_h: f64 = 1.0;
    let mut s_l: f64 = 0.0;
    let mut k: u64 = 1;
    while k <= 300 {
        let (a, b) = sp_mul(t_h, t_l, h2, h2e);
        let (c, d) = sp_div(a, b, (k * k) as f64, 0.0);
        let (nh, nl) = sp_add(s_h, s_l, 0.0 - c, 0.0 - d);
        t_h = 0.0 - c;
        t_l = 0.0 - d;
        s_h = nh;
        s_l = nl;
        if sp_abs(c) < 1e-32 * sp_abs(s_h) {
            break;
        }
        k += 1;
    }
    (s_h, s_l)
}

fn sp_j1_series(x: f64) -> (f64, f64) {
    let h: f64 = 0.5 * x;
    let (h2, h2e) = elem_two_prod(h, h);
    let mut t_h: f64 = 1.0;
    let mut t_l: f64 = 0.0;
    let mut s_h: f64 = 1.0;
    let mut s_l: f64 = 0.0;
    let mut k: u64 = 1;
    while k <= 300 {
        let (a, b) = sp_mul(t_h, t_l, h2, h2e);
        let (c, d) = sp_div(a, b, (k * (k + 1)) as f64, 0.0);
        let (nh, nl) = sp_add(s_h, s_l, 0.0 - c, 0.0 - d);
        t_h = 0.0 - c;
        t_l = 0.0 - d;
        s_h = nh;
        s_l = nl;
        if sp_abs(c) < 1e-32 * sp_abs(s_h) {
            break;
        }
        k += 1;
    }
    sp_mul(s_h, s_l, h, 0.0)
}

fn sp_asym_pq(nu: f64, x: f64) -> (f64, f64) {
    let mu: f64 = 4.0 * nu * nu;
    let ix: f64 = 1.0 / x;
    let mut a: f64 = 1.0;
    let mut p: f64 = 1.0;
    let mut q: f64 = 0.0;
    let mut qk: f64 = 1.0;
    let mut prev: f64 = 1.0;
    let mut k: u64 = 1;
    while k <= 120 {
        let kf: f64 = k as f64;
        a *= (mu - (2.0 * kf - 1.0) * (2.0 * kf - 1.0)) / (8.0 * kf);
        qk *= ix;
        let term: f64 = a * qk;
        if sp_abs(term) > sp_abs(prev) && k > 2 {
            break;
        }
        prev = term;
        if k.is_multiple_of(2) {
            let signed: f64 = if (k / 2) % 2 == 1 { 0.0 - term } else { term };
            p += signed;
        } else {
            let signed: f64 = if ((k - 1) / 2) % 2 == 1 {
                0.0 - term
            } else {
                term
            };
            q += signed;
        }
        k += 1;
    }
    (p, q)
}

fn sp_asym(m: u64, x: f64, second: bool) -> f64 {
    let (p, q) = sp_asym_pq(m as f64, x);
    let s = sin(x);
    let c = cos(x);
    let mut a = c + s;
    let mut b = s - c;
    if x < 8.988465674311579e307 {
        let twice = -cos(x + x);
        if s * c < 0.0 {
            a = twice / b
        } else {
            b = twice / a
        }
    }
    let (u, v) = match m & 3 {
        0 => (a, b),
        1 => (b, -a),
        2 => (-a, -b),
        _ => (-b, a),
    };
    let phase = if second { p * v + q * u } else { p * u - q * v };
    (0.5641895835477563 * phase) / f64::sqrt(x)
}

fn sp_y0_series(x: f64) -> f64 {
    let h: f64 = 0.5 * x;
    let (h2, h2e) = elem_two_prod(h, h);
    let (j0h, j0l) = sp_j0_series(x);
    let mut t_h: f64 = 1.0;
    let mut t_l: f64 = 0.0;
    let mut s_h: f64 = 0.0;
    let mut s_l: f64 = 0.0;
    let mut hh: f64 = 0.0;
    let mut hl: f64 = 0.0;
    let mut k: u64 = 1;
    while k <= 300 {
        let (a, b) = sp_div(1.0, 0.0, k as f64, 0.0);
        let (nh, nl) = sp_add(hh, hl, a, b);
        hh = nh;
        hl = nl;
        let (c, d) = sp_mul(t_h, t_l, h2, h2e);
        let (e, f) = sp_div(c, d, (k * k) as f64, 0.0);
        let sign: f64 = if k % 2 == 1 { 1.0 } else { 0.0 - 1.0 };
        let (mh, ml) = sp_mul(e, f, hh, hl);
        let (sh, sl) = sp_add(s_h, s_l, mh * sign, ml * sign);
        t_h = e;
        t_l = f;
        s_h = sh;
        s_l = sl;
        if sp_abs(e) < 1e-32 * sp_max(1.0, sp_abs(s_h)) {
            break;
        }
        k += 1;
    }
    let l: f64 = ln(h) + 0.5772156649015329;
    let (lh, ll) = sp_mul(l, 0.0, j0h, j0l);
    let (rh, rl) = sp_add(lh, ll, s_h, s_l);
    (rh + rl) * 0.6366197723675814
}

fn sp_y1_series(x: f64) -> f64 {
    let h: f64 = 0.5 * x;
    let (h2, h2e) = elem_two_prod(h, h);
    let (j1h, j1l) = sp_j1_series(x);
    let mut t_h: f64 = h;
    let mut t_l: f64 = 0.0;
    let mut s_h: f64 = 0.0;
    let mut s_l: f64 = 0.0;
    let mut hh: f64 = 0.0;
    let mut hl: f64 = 0.0;
    let mut k: u64 = 0;
    while k <= 300 {
        let (a, b) = sp_div(1.0, 0.0, (k + 1) as f64, 0.0);
        let (nh, nl) = sp_add(hh, hl, a, b);
        let (ph, pl) = sp_add(hh, hl, nh, nl);
        let sign: f64 = if k.is_multiple_of(2) { 1.0 } else { 0.0 - 1.0 };
        let (mh, ml) = sp_mul(t_h, t_l, ph, pl);
        let (sh, sl) = sp_add(s_h, s_l, mh * sign, ml * sign);
        s_h = sh;
        s_l = sl;
        if k > 0 && sp_abs(t_h) < 1e-32 * sp_max(1.0, sp_abs(s_h)) {
            break;
        }
        hh = nh;
        hl = nl;
        k += 1;
        let (c, d) = sp_mul(t_h, t_l, h2, h2e);
        let (e, f) = sp_div(c, d, (k * (k + 1)) as f64, 0.0);
        t_h = e;
        t_l = f;
    }
    let l: f64 = ln(h) + 0.5772156649015329;
    let (lh, ll) = sp_mul(l, 0.0, j1h, j1l);
    let (ah, al) = sp_add(
        lh * 0.6366197723675814,
        ll * 0.6366197723675814,
        0.0 - s_h / 3.141592653589793,
        0.0 - s_l / 3.141592653589793,
    );
    let (rh, rl) = sp_add(ah, al, 0.0 - 2.0 / (3.141592653589793 * x), 0.0);
    rh + rl
}

pub fn sp_j0(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x == 0.0 {
        return 1.0;
    }
    if x.is_infinite() {
        return 0.0;
    }
    let ax: f64 = sp_abs(x);
    if ax <= 20.0 {
        let (h, _l) = sp_j0_series(ax);
        h
    } else {
        sp_asym(0, ax, false)
    }
}

pub fn sp_j1(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    if x == f64::INFINITY {
        return 0.0;
    }
    if x == f64::NEG_INFINITY {
        return f64::from_bits(0x8000_0000_0000_0000);
    }
    let ax: f64 = sp_abs(x);
    let r: f64 = if ax <= 20.0 {
        let (h, _l) = sp_j1_series(ax);
        h
    } else {
        sp_asym(1, ax, false)
    };
    if x > 0.0 { r } else { 0.0 - r }
}

pub fn sp_y0(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x < 0.0 {
        return f64::NAN;
    }
    if x == f64::INFINITY {
        return 0.0;
    }
    if x <= 20.0 {
        sp_y0_series(x)
    } else {
        sp_asym(0, x, true)
    }
}

pub fn sp_y1(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x < 0.0 {
        return f64::NAN;
    }
    if x == f64::INFINITY {
        return 0.0;
    }
    if x <= 20.0 {
        sp_y1_series(x)
    } else {
        sp_asym(1, x, true)
    }
}

fn sp_ln_dd(x: f64) -> (f64, f64) {
    let (mantissa, exponent) = elem_frexp(x);
    let m = 2.0 * mantissa;
    let k = exponent - 1.0;
    let (den, delta) = elem_two_sum(m, 1.0);
    let (u0, u1) = sp_div(m - 1.0, 0.0, den, delta);
    let (u2h, u2l) = sp_mul(u0, u1, u0, u1);
    let mut t_h: f64 = u0;
    let mut t_l: f64 = u1;
    let mut s_h: f64 = u0;
    let mut s_l: f64 = u1;
    let mut j: u64 = 1;
    while j < 100 {
        let (a, b) = sp_mul(t_h, t_l, u2h, u2l);
        j += 2;
        let (c, d) = sp_div(a, b, j as f64, 0.0);
        let (nh, nl) = sp_add(s_h, s_l, c, d);
        t_h = a;
        t_l = b;
        s_h = nh;
        s_l = nl;
        if sp_abs(c) < 1e-34 * sp_abs(s_h) {
            break;
        }
    }
    let (kh, kl) = sp_mul(k, 0.0, ELEM_LN2, 2.3190468138462996e-17);
    sp_add(2.0 * s_h, 2.0 * s_l, kh, kl)
}

const SP_STIRLING: [f64; 7] = [
    0.08333333333333333,
    -0.002777777777777778,
    0.0007936507936507937,
    -0.0005952380952380953,
    0.0008417508417508417,
    -0.0019175269175269176,
    0.00641025641025641,
];

fn sp_lgamma_stirling(x: f64) -> (f64, f64) {
    let (lh, ll) = sp_ln_dd(x);
    let (ah, al) = sp_mul(x - 0.5, 0.0, lh, ll);
    let (bh, bl) = sp_add(ah, al, 0.0 - x, 0.0);
    let (c0, c1) = sp_add(bh, bl, 0.9189385332046727, 2.4132947655615484e-17);
    let ix2: f64 = 1.0 / (x * x);
    let pw0: f64 = 1.0 / x;
    let mut ch: f64 = c0;
    let mut cl: f64 = c1;
    let mut pw: f64 = pw0;
    for i in 0..7 {
        let (nh, nl) = sp_add(ch, cl, SP_STIRLING[(i) as usize] * pw, 0.0);
        ch = nh;
        cl = nl;
        pw *= ix2;
    }
    (ch, cl)
}

const LOG_GAMMA: [(f64, f64); 32] = [
    (0.42278433509846713, 4.942915152430645e-18),
    (0.3224670334241132, 1.520336175199238e-17),
    (-0.0673523010531981, 6.87667631175899e-18),
    (0.020580808427784546, 1.4629392512775695e-18),
    (-0.007385551028673986, 4.1051370891788617e-19),
    (0.0028905103307415234, -7.357950161901912e-20),
    (-0.001192753911703261, 4.1747852352514e-20),
    (0.0005096695247430425, -2.780354175057013e-20),
    (-0.00022315475845357939, 6.032078299350848e-21),
    (0.00009945751278180853, 2.734261130690314e-21),
    (-0.00004492623673813314, 3.4577848248512954e-22),
    (0.00002050721277567069, 4.864174577619616e-22),
    (-0.000009439488275268397, 8.111985879973243e-22),
    (0.000004374866789907488, -3.7021851137962053e-22),
    (-0.000002039215753801366, -4.70891370095011e-23),
    (9.55141213040742e-7, 4.798512617588967e-23),
    (-4.492469198764566e-7, 1.4219340578032317e-23),
    (2.1207184805554665e-7, 1.2243193613787666e-23),
    (-1.0043224823968099e-7, -5.246728062732248e-24),
    (4.7698101693639804e-8, 1.6747349659198183e-24),
    (-2.2711094608943164e-8, -1.406065812811299e-24),
    (1.0838659214896955e-8, -5.018242148804151e-25),
    (-5.183475041970047e-9, -1.0891302535635231e-26),
    (2.4836745438024785e-9, -1.5805048837932932e-25),
    (-1.1921401405860912e-9, -5.269861418993634e-26),
    (5.731367241678862e-10, -2.3810866578223724e-26),
    (-2.7595228851242334e-10, 2.107257883073299e-26),
    (1.330476437424449e-10, 6.614614775208236e-27),
    (-6.4229645638381e-11, -4.232176684861536e-27),
    (3.1044247747322276e-11, -2.8715350933450543e-27),
    (-1.5021384080754142e-11, -5.063470614908766e-28),
    (7.275974480239079e-12, 4.879514445370743e-28),
];

fn sp_lgamma_pair(x: f64) -> (f64, f64) {
    if x >= 10.0 {
        return sp_lgamma_stirling(x);
    }
    let mut a = x;
    let mut h = 0.0;
    let mut l = 0.0;
    while a > 2.5 {
        a -= 1.0;
        let (ah, al) = sp_ln_dd(a);
        let (bh, bl) = sp_add(h, l, ah, al);
        h = bh;
        l = bl;
    }
    let z = if a < 0.5 {
        a
    } else if a < 1.5 {
        a - 1.0
    } else {
        a - 2.0
    };
    let mut ph = 0.0;
    let mut pl = 0.0;
    let mut i = LOG_GAMMA.len() as u64;
    while i > 0 {
        i -= 1;
        let (ch, cl) = LOG_GAMMA[(i) as usize];
        let (dh, dl) = sp_add(ph, pl, ch, cl);
        let (zh, zl) = sp_mul(dh, dl, z, 0.0);
        ph = zh;
        pl = zl;
    }
    if a >= 1.5 {
        return sp_add(h, l, ph, pl);
    }
    let (log_h, log_l) = sp_ln_dd(a);
    let (nh, nl) = sp_add(ph, pl, -log_h, -log_l);
    if a < 0.5 {
        return sp_add(nh, nl, -log1p(a), 0.0);
    }
    (nh, nl)
}

fn sp_sinpi(x: f64) -> f64 {
    if f64::abs(x) >= 4503599627370496.0 {
        return 0.0;
    }
    let n: f64 = f64::round(x);
    let r: f64 = x - n;
    let s: f64 = sin(3.141592653589793 * r);
    if (n as i64) % 2 != 0 { 0.0 - s } else { s }
}

fn sp_log_gamma_negative(x: f64) -> (f64, f64) {
    if x > -16.0 {
        let mut a = x;
        let mut p = 1.0;
        let mut e = 0.0;
        let target = if x < -1.0 { 1.5 } else { 0.0 };
        while a < target {
            let (ph, pl) = sp_mul(p, e, sp_abs(a), 0.0);
            p = ph;
            e = pl;
            a += 1.0;
        }
        let (h, l) = sp_lgamma_pair(a);
        let (ph, pl) = sp_ln_dd(p);
        return sp_add(h, l, -ph, -pl - e / p);
    }
    let (p, e) = elem_two_prod(-x, sp_abs(sp_sinpi(x)));
    let (ph, pl) = sp_ln_dd(p);
    let (h, l) = sp_lgamma_stirling(-x);
    let (ah, al) = sp_add(1.1447298858494002, 1.0265951162707826e-17, -ph, -pl - e / p);
    sp_add(ah, al, -h, -l)
}

fn sp_lgamma_positive(x: f64) -> f64 {
    if x > 1.0e300 {
        return x * (ln(x) - 1.0);
    }
    let (h, l) = sp_lgamma_pair(x);
    h + l
}

pub fn sp_lgamma(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x == 1.0 || x == 2.0 {
        return 0.0;
    }
    if x == f64::INFINITY {
        return f64::INFINITY;
    }
    if x <= 0.0 {
        if x == f64::floor(x) {
            return f64::INFINITY;
        }
        let (h, l) = sp_log_gamma_negative(x);
        return h + l;
    }
    sp_lgamma_positive(x)
}

pub fn sp_gamma_sign(x: f64) -> f64 {
    if x != x {
        return 1.0;
    }
    if x > 0.0 {
        return 1.0;
    }
    if x == 0.0 {
        return f64::copysign(1.0, x);
    }
    if x == f64::floor(x) {
        return 1.0;
    }
    if sp_sinpi(x) < 0.0 { -1.0 } else { 1.0 }
}

fn sp_tgamma_positive(x: f64) -> f64 {
    if x >= 172.0 {
        return f64::INFINITY;
    }
    if x <= 23.0 && x == f64::floor(x) {
        let mut factorial = 1.0;
        let mut k = 2.0;
        while k < x {
            factorial *= k;
            k += 1.0
        }
        return factorial;
    }
    let (h, l) = sp_lgamma_pair(x);
    sp_exp(h, l)
}

pub fn sp_tgamma(x: f64) -> f64 {
    if x != x {
        return x;
    }
    if x == 0.0 {
        if (x.to_bits() >> 63) == 1 {
            return f64::NEG_INFINITY;
        }
        return f64::INFINITY;
    }
    if x == 1.0 || x == 2.0 {
        return 1.0;
    }
    if x == f64::INFINITY {
        return f64::INFINITY;
    }
    if x < 0.0 {
        if x == f64::floor(x) {
            return f64::NAN;
        }
        let (h, l) = sp_log_gamma_negative(x);
        return f64::copysign(sp_exp(h, l), sp_sinpi(x));
    }
    sp_tgamma_positive(x)
}

fn sp_order(n: f64) -> Option<u64> {
    if n != n {
        return None;
    }
    if n > 2147483647.0 {
        return None;
    }
    if n < -2147483647.0 {
        return None;
    }
    Some(f64::abs(f64::trunc(n)) as u64)
}

fn sp_bessel_j_order(m: u64, x: f64) -> f64 {
    if x == 0.0 {
        if m == 0 {
            return 1.0;
        }
        return 0.0;
    }
    if x == f64::INFINITY {
        return 0.0;
    }
    if m == 0 {
        return sp_j0(x);
    }
    if m == 1 {
        return sp_j1(x);
    }
    let mf: f64 = m as f64;
    if m > 100_000 && mf * mf < x {
        return sp_asym(m, x, false);
    }
    if mf > x {
        let logest: f64 = mf * ln(x * 0.5) - sp_lgamma((m + 1) as f64);
        if logest < -745.0 {
            return 0.0;
        }
        if m > 100_000 {
            return f64::NAN;
        }
        return sp_jn_miller(m, x);
    }
    if m > 100_000 {
        return f64::NAN;
    }
    let mut p: f64 = sp_j0(x);
    let mut c: f64 = sp_j1(x);
    let mut k: u64 = 1;
    while k < m {
        let next: f64 = (2.0 * (k as f64) / x) * c - p;
        p = c;
        c = next;
        k += 1;
    }
    c
}

fn sp_jn_miller(m: u64, x: f64) -> f64 {
    let start: u64 = m + 40 + 3 * (f64::sqrt(m as f64) as u64);
    let mut jp: f64 = 0.0;
    let mut j: f64 = 1.0;
    let mut target: f64 = 0.0;
    let mut k: u64 = start;
    while k > 0 {
        if f64::abs(j) > 1.0e100 {
            j *= 1.0e-100;
            jp *= 1.0e-100;
            target *= 1.0e-100;
        }
        if k == m {
            target = j
        }
        let jm: f64 = (2.0 * (k as f64) / x) * j - jp;
        jp = j;
        j = jm;
        k -= 1;
    }
    if f64::abs(j) > f64::abs(jp) {
        target * sp_j0(x) / j
    } else {
        target * sp_j1(x) / jp
    }
}

pub fn sp_jn(x: f64, y: f64) -> f64 {
    if x != x || y != y {
        return f64::NAN;
    }
    let ord: Option<u64> = sp_order(x);
    let m: u64 = match ord {
        Some(v) => v,
        None => return f64::NAN,
    };
    let ay: f64 = sp_abs(y);
    let r: f64 = sp_bessel_j_order(m, ay);
    let mut out: f64 = r;
    if x < 0.0 && m % 2 == 1 {
        out = 0.0 - out
    }
    if y < 0.0 && m % 2 == 1 {
        out = 0.0 - out
    }
    out
}

fn sp_bessel_y_order(m: u64, x: f64) -> f64 {
    if x == f64::INFINITY {
        return 0.0;
    }
    if m == 0 {
        return sp_y0(x);
    }
    if m == 1 {
        return sp_y1(x);
    }
    let mf: f64 = m as f64;
    if mf > 100000.0 && mf > 2.0 * x {
        return f64::NEG_INFINITY;
    }
    if m > 100_000 && mf * mf < x {
        return sp_asym(m, x, true);
    }
    if m > 100_000 {
        return f64::NAN;
    }
    let mut p: f64 = sp_y0(x);
    let mut c: f64 = sp_y1(x);
    let mut k: u64 = 1;
    while k < m {
        let next: f64 = (2.0 * (k as f64) / x) * c - p;
        p = c;
        c = next;
        if c.is_infinite() {
            break;
        }
        k += 1;
    }
    c
}

pub fn sp_yn(x: f64, y: f64) -> f64 {
    if x != x || y != y {
        return f64::NAN;
    }
    if y == 0.0 {
        return f64::NEG_INFINITY;
    }
    if y < 0.0 {
        return f64::NAN;
    }
    if y == f64::INFINITY {
        return 0.0;
    }
    let ord: Option<u64> = sp_order(x);
    let m: u64 = match ord {
        Some(v) => v,
        None => return f64::NAN,
    };
    let r: f64 = sp_bessel_y_order(m, y);
    if x < 0.0 && m % 2 == 1 { 0.0 - r } else { r }
}

pub fn libm_cbrt(x: f64) -> f64 {
    if x != x || x.is_infinite() || x == 0.0 {
        return x + x;
    }
    let (xm, exp) = elem_frexp(f64::abs(x));
    let xe = exp as i64;
    let p0: f64 = 0.784932344976639262 - 0.145263899385486377 * xm;
    let p1: f64 = -1.83469277483613086 + p0 * xm;
    let p2: f64 = 2.44693122563534430 + p1 * xm;
    let p3: f64 = -2.11499494167371287 + p2 * xm;
    let p4: f64 = 1.50819193781584896 + p3 * xm;
    let u: f64 = 0.354895765043919860 + p4 * xm;
    let t2: f64 = u * u * u;
    let rem: i64 = xe - (xe / 3) * 3;
    let fi: u64 = (2 + rem) as u64;
    let f: f64 = if fi == 0 {
        1.0 / 1.5874010519681994748
    } else if fi == 1 {
        1.0 / 1.2599210498948731648
    } else if fi == 2 {
        1.0
    } else if fi == 3 {
        1.2599210498948731648
    } else {
        1.5874010519681994748
    };
    let ym: f64 = u * (t2 + 2.0 * xm) / (2.0 * t2 + xm) * f;
    elem_ldexp(if x > 0.0 { ym } else { 0.0 - ym }, xe / 3)
}
