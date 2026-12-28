//! `std/math/special.blood`: the error functions.
use crate::exp::*;
use crate::trig::*;
use crate::*;

pub(crate) const ERFC_TINY_BITS: u64 = 0x3c70_0000_0000_0000;

pub(crate) const ERF_QUARTER_BITS: u64 = 0x3fd0_0000_0000_0000;

pub(crate) const ERF_SMALL_BITS: u64 = 0x3feb_0000_0000_0000;

pub(crate) const ERF_MID_BITS: u64 = 0x3ff4_0000_0000_0000;

pub(crate) const ERFC_SPLIT_BITS: u64 = 0x4006_db6d_0000_0000;

pub(crate) const ERF_SAT_BITS: u64 = 0x4018_0000_0000_0000;

pub(crate) const ERFC_ZERO_BITS: u64 = 0x403c_0000_0000_0000;

pub(crate) const ERF_EFX8: f64 = f64::from_bits(0x3ff0_6eba_8214_db69);

pub(crate) const ERF_ERX: f64 = f64::from_bits(0x3feb_0ac1_6000_0000);

pub(crate) const ERF_PP0: f64 = f64::from_bits(0x3fc0_6eba_8214_db68);

pub(crate) const ERF_PP1: f64 = f64::from_bits(0xbfd4_cd7d_691c_b913);

pub(crate) const ERF_PP2: f64 = f64::from_bits(0xbf9d_2a51_dbd7_194f);

pub(crate) const ERF_PP3: f64 = f64::from_bits(0xbf77_a291_2366_68e4);

pub(crate) const ERF_PP4: f64 = f64::from_bits(0xbef8_ead6_1200_16ac);

pub(crate) const ERF_QQ1: f64 = f64::from_bits(0x3fd9_7779_cdda_dc09);

pub(crate) const ERF_QQ2: f64 = f64::from_bits(0x3fb0_a54c_5536_ceba);

pub(crate) const ERF_QQ3: f64 = f64::from_bits(0x3f74_d022_c4d3_6b0f);

pub(crate) const ERF_QQ4: f64 = f64::from_bits(0x3f21_5dc9_221c_1a10);

pub(crate) const ERF_QQ5: f64 = f64::from_bits(0xbed0_9c43_42a2_6120);

pub(crate) const ERF_PA0: f64 = f64::from_bits(0xbf63_59b8_bef7_7538);

pub(crate) const ERF_PA1: f64 = f64::from_bits(0x3fda_8d00_ad92_b34d);

pub(crate) const ERF_PA2: f64 = f64::from_bits(0xbfd7_d240_fbb8_c3f1);

pub(crate) const ERF_PA3: f64 = f64::from_bits(0x3fd4_5fca_8051_20e4);

pub(crate) const ERF_PA4: f64 = f64::from_bits(0xbfbc_6398_3d3e_28ec);

pub(crate) const ERF_PA5: f64 = f64::from_bits(0x3fa2_2a36_5997_95eb);

pub(crate) const ERF_PA6: f64 = f64::from_bits(0xbf61_bf38_0a96_073f);

pub(crate) const ERF_QA1: f64 = f64::from_bits(0x3fbb_3e66_18ee_e323);

pub(crate) const ERF_QA2: f64 = f64::from_bits(0x3fe1_4af0_92eb_6f33);

pub(crate) const ERF_QA3: f64 = f64::from_bits(0x3fb2_635c_d99f_e9a7);

pub(crate) const ERF_QA4: f64 = f64::from_bits(0x3fc0_2660_e763_351f);

pub(crate) const ERF_QA5: f64 = f64::from_bits(0x3f8b_edc2_6b51_dd1c);

pub(crate) const ERF_QA6: f64 = f64::from_bits(0x3f88_8b54_5735_151d);

pub(crate) const ERF_RA0: f64 = f64::from_bits(0xbf84_3412_600d_6435);

pub(crate) const ERF_RA1: f64 = f64::from_bits(0xbfe6_3416_e4ba_7360);

pub(crate) const ERF_RA2: f64 = f64::from_bits(0xc025_1e04_41b0_e726);

pub(crate) const ERF_RA3: f64 = f64::from_bits(0xc04f_300a_e4cb_a38d);

pub(crate) const ERF_RA4: f64 = f64::from_bits(0xc064_4cb1_8428_2266);

pub(crate) const ERF_RA5: f64 = f64::from_bits(0xc067_135c_ebcc_abb2);

pub(crate) const ERF_RA6: f64 = f64::from_bits(0xc054_5265_57e4_d2f2);

pub(crate) const ERF_RA7: f64 = f64::from_bits(0xc023_a0ef_c69a_c25c);

pub(crate) const ERF_SA1: f64 = f64::from_bits(0x4033_a6b9_bd70_7687);

pub(crate) const ERF_SA2: f64 = f64::from_bits(0x4061_350c_526a_e721);

pub(crate) const ERF_SA3: f64 = f64::from_bits(0x407b_290d_d58a_1a71);

pub(crate) const ERF_SA4: f64 = f64::from_bits(0x4084_2b19_21ec_2868);

pub(crate) const ERF_SA5: f64 = f64::from_bits(0x407a_d021_5770_0314);

pub(crate) const ERF_SA6: f64 = f64::from_bits(0x405b_28a3_ee48_ae2c);

pub(crate) const ERF_SA7: f64 = f64::from_bits(0x401a_47ef_8e48_4a93);

pub(crate) const ERF_SA8: f64 = f64::from_bits(0xbfae_eff2_ee74_9a62);

pub(crate) const ERF_RB0: f64 = f64::from_bits(0xbf84_3412_39e8_6f4a);

pub(crate) const ERF_RB1: f64 = f64::from_bits(0xbfe9_93ba_70c2_85de);

pub(crate) const ERF_RB2: f64 = f64::from_bits(0xc031_c209_555f_995a);

pub(crate) const ERF_RB3: f64 = f64::from_bits(0xc064_145d_43c5_ed98);

pub(crate) const ERF_RB4: f64 = f64::from_bits(0xc083_ec88_1375_f228);

pub(crate) const ERF_RB5: f64 = f64::from_bits(0xc090_0461_6a2e_5992);

pub(crate) const ERF_RB6: f64 = f64::from_bits(0xc07e_384e_9bdc_383f);

pub(crate) const ERF_SB1: f64 = f64::from_bits(0x403e_568b_261d_5190);

pub(crate) const ERF_SB2: f64 = f64::from_bits(0x4074_5cae_221b_9f0a);

pub(crate) const ERF_SB3: f64 = f64::from_bits(0x4098_02eb_189d_5118);

pub(crate) const ERF_SB4: f64 = f64::from_bits(0x40a8_ffb7_688c_246a);

pub(crate) const ERF_SB5: f64 = f64::from_bits(0x40a3_f219_cedf_3be6);

pub(crate) const ERF_SB6: f64 = f64::from_bits(0x407d_a874_e79f_e763);

pub(crate) const ERF_SB7: f64 = f64::from_bits(0xc036_70e2_4271_2d62);

pub(crate) fn erf_small_tails64(z: f64) -> (f64, f64) {
    let r2: f64 = ERF_PP2 + z * (ERF_PP3 + z * ERF_PP4);
    let s1: f64 = ERF_QQ1 + z * (ERF_QQ2 + z * (ERF_QQ3 + z * (ERF_QQ4 + z * ERF_QQ5)));
    (r2, s1)
}

pub(crate) fn erf_small_ratio64(x: f64) -> f64 {
    let z: f64 = x * x;
    let (r2, s1): (f64, f64) = erf_small_tails64(z);
    (ERF_PP0 + z * (ERF_PP1 + z * r2)) / (1.0 + z * s1)
}

pub(crate) fn erfc_small_dd64(x: f64) -> f64 {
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

pub(crate) fn erf_mid_tails64(s: f64) -> (f64, f64) {
    let p2: f64 = ERF_PA2 + s * (ERF_PA3 + s * (ERF_PA4 + s * (ERF_PA5 + s * ERF_PA6)));
    let q1: f64 =
        ERF_QA1 + s * (ERF_QA2 + s * (ERF_QA3 + s * (ERF_QA4 + s * (ERF_QA5 + s * ERF_QA6))));
    (p2, q1)
}

pub(crate) fn erf_mid64(ax: f64) -> f64 {
    let s: f64 = ax - 1.0;
    let (p2, q1): (f64, f64) = erf_mid_tails64(s);
    ERF_ERX + (ERF_PA0 + s * (ERF_PA1 + s * p2)) / (1.0 + s * q1)
}

pub(crate) fn erfc_mid_dd64(ax: f64) -> f64 {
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

pub(crate) fn erfc_tail64(mag: u64, ax: f64) -> f64 {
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

/// Gauss error function `erf x = (2 / sqrt(pi)) * integral_0^x e^(-t^2) dt`, within 1 integer ulp
/// of the nearest `f64` for every finite `x` (in signed unrounded real error
/// `(got - exact) / ulp(exact)`, measured within 1 real ulp: `-0.8430` over 2,057,372 points,
/// `+0.8959` across 4,200,000 dense `2^-k` cliff/edge points in `[2^-28, 0.25)`, and `+0.9020`
/// across 1,100,000 points in `[0.25, 0.84375)`, a measured bound rather than a formal proof;
/// `+0.9369` at `0x3fea_c6b5_47b2_65dd`): strictly odd, preserves `±0.0` and subnormals
/// (`|x| < 2^-28` scales `x * 2 / sqrt(pi)` via `0.125 * (8x + EFX8 * x)` without underflow),
/// saturates to `±1.0` at `|x| >= 6.0` (and at `±infinity`), and leaves NaN as NaN.
pub fn erf(x: f64) -> f64 {
    let mag: u64 = x.to_bits() & 0x7fff_ffff_ffff_ffff;
    if mag >= INF {
        return if mag > INF { x } else { 1.0f64.copysign(x) };
    }
    if mag < ERF_SMALL_BITS {
        if mag < TANH_TINY_BITS {
            return 0.125 * (8.0 * x + ERF_EFX8 * x);
        }
        let p0_lo: f64 = if mag < ERF_QUARTER_BITS {
            ERF_PP0_LO
        } else {
            0.0
        };
        let z: f64 = x * x;
        let (r2, s1) = erf_small_tails64(z);
        return x + x * ((ERF_PP0 + (p0_lo + z * (ERF_PP1 + z * r2))) / (1.0 + z * s1));
    }
    if mag >= ERF_SAT_BITS {
        return 1.0f64.copysign(x);
    }
    let ax: f64 = f64::from_bits(mag);
    let y: f64 = if mag < ERF_MID_BITS {
        erf_mid64(ax)
    } else {
        1.0 - erfc_tail64(mag, ax)
    };
    y.copysign(x)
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

pub const ERF_PP0_LO: f64 = f64::from_bits(0x3c71_ae3a_914f_ed80);
