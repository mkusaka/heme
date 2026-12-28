//! `apps/bjq/builtins/special.blood`.
use crate::*;

// ---------------------------------------------------------------- double-double primitives
/// `(ah + al) + (bh + bl)` as a normalized double-double.  The low word of the sum is the
/// residual from the second two-sum, never the old low word added a second time.
#[inline]
pub(crate) fn sp_add(ah: f64, al: f64, bh: f64, bl: f64) -> (f64, f64) {
    let (s, e) = elem_two_sum(ah, bh);
    elem_two_sum(s, e + al + bl)
}

/// `(ah + al) * (bh + bl)` as a normalized double-double.
#[inline]
pub(crate) fn sp_mul(ah: f64, al: f64, bh: f64, bl: f64) -> (f64, f64) {
    let (p, e) = elem_two_prod(ah, bh);
    elem_two_sum(p, e + ah * bl + al * bh)
}

/// `(ah + al) / (bh + bl)` as a normalized double-double (`bh != 0`).
pub(crate) fn sp_div(ah: f64, al: f64, bh: f64, bl: f64) -> (f64, f64) {
    let q1: f64 = ah / bh;
    let (p, e) = elem_two_prod(q1, bh);
    let r: f64 = (ah - p) + (al - e - q1 * bl);
    elem_two_sum(q1, r / bh)
}

/// `|x|` without the intrinsic, so this file stays plain Blood arithmetic.
#[inline]
pub(crate) fn sp_abs(x: f64) -> f64 {
    if x < 0.0 { 0.0 - x } else { x }
}

#[inline]
pub(crate) fn sp_max(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

/// exp(h+l). The exponent in a Gaussian or a gamma value already carries
/// its rounding residual: dropping it before exp magnifies that error by
/// hundreds of ulps in the result. Subtract k*ln2 as a pair so |r| <= ln2/2.
pub(crate) fn sp_exp_pair(h: f64, l: f64) -> (f64, f64) {
    if h.is_nan() {
        return (h, 0.0);
    }
    if h > 710.0 {
        return (1.0 / 0.0, 0.0);
    }
    if h < -746.0 {
        return (0.0, 0.0);
    }
    let k = (h / ELEM_LN2).round();
    let (ph, pl) = sp_mul(k, 0.0, ELEM_LN2, 2.3190468138462996e-17);
    let (rh, rl) = sp_add(h, l, -ph, -pl);
    let mut th = 1.0;
    let mut tl = 0.0;
    let mut sh = 1.0;
    let mut sl = 0.0;
    for i in 1..25u64 {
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

pub(crate) fn sp_exp(h: f64, l: f64) -> f64 {
    let (a, b) = sp_exp_pair(h, l);
    a + b
}

// ---------------------------------------------------------------- Bessel power series
/// `J0(x) = sum (-1)^k (x/2)^(2k) / (k!)^2` as a double-double, for `0 <= x <= 20`.
pub(crate) fn sp_j0_series(x: f64) -> (f64, f64) {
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

/// `J1(x) = (x/2) sum (-1)^k (x/2)^(2k) / (k! (k+1)!)` as a double-double.
pub(crate) fn sp_j1_series(x: f64) -> (f64, f64) {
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

// ---------------------------------------------------------------- Bessel asymptotics
/// The Hankel expansion coefficients of order `nu`, split into
/// `P = sum (-1)^k a_{2k}/x^(2k)` and `Q = sum (-1)^k a_{2k+1}/x^(2k+1)`, with
/// `a_k = prod_{j=1..k} (4 nu^2 - (2j-1)^2) / (8j)`.  The loop stops at the smallest term:
/// the series diverges, and the truncation error is that smallest term (about e^(-2x)).
pub(crate) fn sp_asym_pq(nu: f64, x: f64) -> (f64, f64) {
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
        if k % 2 == 0 {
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

/// Use sin(x), cos(x) without first subtracting pi/4: on a large
/// argument the whole phase shift can be smaller than one ulp. Rotate
/// by the integer order modulo four, retaining the small component via
/// (cos(x) - sin(x)) * (cos(x) + sin(x)) = cos(2x).
pub(crate) fn sp_asym(m: u64, x: f64, second: bool) -> f64 {
    let (p, q) = sp_asym_pq(m as f64, x);
    let s = rt::math::sin(x);
    let c = rt::math::cos(x);
    let mut a = c + s;
    let mut b = s - c;
    if x < 8.988465674311579e307 {
        let twice = -rt::math::cos(x + x);
        if s * c < 0.0 {
            a = twice / b;
        } else {
            b = twice / a;
        }
    }
    let (u, v) = match m & 3 {
        0 => (a, b),
        1 => (b, -a),
        2 => (-a, -b),
        _ => (-b, a),
    };
    let phase = if second { p * v + q * u } else { p * u - q * v };
    (0.5641895835477563 * phase) / x.sqrt()
}

// ---------------------------------------------------------------- Y0 / Y1 series
/// DLMF 10.8.1 for n=0:
/// `Y0(x) = (2/pi)(ln(x/2)+gamma) J0(x) + (2/pi) sum_{k>=1} (-1)^(k+1) H_k (x/2)^(2k)/(k!)^2`.
/// The harmonic numbers are double-double; a plain-double H_k costs ~1e-3 absolute at x=49.
pub(crate) fn sp_y0_series(x: f64) -> f64 {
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
    let l: f64 = rt::math::ln(h) + 0.5772156649015329;
    let (lh, ll) = sp_mul(l, 0.0, j0h, j0l);
    let (rh, rl) = sp_add(lh, ll, s_h, s_l);
    (rh + rl) * 0.6366197723675814
}

/// DLMF 10.8.1 for n=1, the `-2/(pi x)` and `-1/pi` signs included:
/// `Y1(x) = (2/pi)(ln(x/2)+gamma) J1(x) - 2/(pi x)
///          - (1/pi) sum_{k>=0} (-1)^k (H_k+H_{k+1}) (x/2)^(2k+1)/(k!(k+1)!)`.
pub(crate) fn sp_y1_series(x: f64) -> f64 {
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
        let sign: f64 = if k % 2 == 0 { 1.0 } else { 0.0 - 1.0 };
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
    let l: f64 = rt::math::ln(h) + 0.5772156649015329;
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

// ---------------------------------------------------------------- J0 / J1 / Y0 / Y1
pub(crate) fn sp_j0(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x == 0.0 {
        return 1.0;
    }
    if x == 1.0 / 0.0 || x == -1.0 / 0.0 {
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

pub(crate) fn sp_j1(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    if x == 1.0 / 0.0 {
        return 0.0;
    }
    if x == -1.0 / 0.0 {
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

pub(crate) fn sp_y0(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x == 0.0 {
        return -1.0 / 0.0;
    }
    if x < 0.0 {
        return f64::NAN;
    }
    if x == 1.0 / 0.0 {
        return 0.0;
    }
    if x <= 20.0 {
        sp_y0_series(x)
    } else {
        sp_asym(0, x, true)
    }
}

pub(crate) fn sp_y1(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x == 0.0 {
        return -1.0 / 0.0;
    }
    if x < 0.0 {
        return f64::NAN;
    }
    if x == 1.0 / 0.0 {
        return 0.0;
    }
    if x <= 20.0 {
        sp_y1_series(x)
    } else {
        sp_asym(1, x, true)
    }
}

// ---------------------------------------------------------------- log, gamma, tgamma
/// `ln(x)` as a double-double: reduce to `m` in [1,2), `ln(m) = 2 atanh((m-1)/(m+1))` by the
/// odd series, and add `k ln 2` with ln 2's own low word.  Used where a one-ulp log would move
/// the last digits of `tgamma` at 170.
pub(crate) fn sp_ln_dd(x: f64) -> (f64, f64) {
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

/// The Stirling correction coefficients 1/12, -1/360, 1/1260, -1/1680, 1/1188, -691/360360,
/// 1/156; the series is used only for x >= 10, where the next term is below 3e-17.
pub(crate) const SP_STIRLING: [f64; 7] = [
    0.08333333333333333,
    -0.002777777777777778,
    0.0007936507936507937,
    -0.0005952380952380953,
    0.0008417508417508417,
    -0.0019175269175269176,
    0.00641025641025641,
];

/// Stirling: `lgamma(x) = (x-1/2) ln x - x + ln(2pi)/2 + 1/(12x) - 1/(360x^3) + ...`,
/// with every product and sum in double-double; accurate to about 1 ulp for x >= 10.
pub(crate) fn sp_lgamma_stirling(x: f64) -> (f64, f64) {
    let (lh, ll) = sp_ln_dd(x);
    let (ah, al) = sp_mul(x - 0.5, 0.0, lh, ll);
    let (bh, bl) = sp_add(ah, al, 0.0 - x, 0.0);
    let (c0, c1) = sp_add(bh, bl, 0.9189385332046727, 2.4132947655615484e-17);
    let ix2: f64 = 1.0 / (x * x);
    let pw0: f64 = 1.0 / x;
    {
        let (mut ch, mut cl, mut i, mut pw): (f64, f64, u64, f64) = (c0, c1, 0, pw0);
        loop {
            if i >= 7 {
                break (ch, cl);
            }
            let (nh, nl) = sp_add(ch, cl, SP_STIRLING[i as usize] * pw, 0.0);
            {
                (ch, cl, i, pw) = (nh, nl, i + 1, pw * ix2);
                continue;
            };
        }
    }
}

/// log Gamma(2+z) = (1-EulerGamma) z + sum c[n] z^n, with
/// c[n] = (-1)^n (zeta(n)-1)/n for n = 2..32 (DLMF 5.7.3).
/// On |z| <= 1/2 the tail is below 1e-21. Expanding around the zero,
/// rather than subtracting two large logs, retains the slope near 1 and 2.
/// Each coefficient is (nearest binary64, residual). Keeping only the
/// high words loses several digits where recurrence cancels this series.
pub(crate) const LOG_GAMMA: [(f64, f64); 32] = [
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

pub(crate) fn sp_lgamma_pair(x: f64) -> (f64, f64) {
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
        let (ch, cl) = LOG_GAMMA[i as usize];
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
        return sp_add(nh, nl, -rt::math::log1p(a), 0.0);
    }
    (nh, nl)
}

/// `sin(pi x)` with the nearest integer removed first, so it keeps relative accuracy at the
/// negative integers (where `lgamma`'s reflection divides by it).
pub(crate) fn sp_sinpi(x: f64) -> f64 {
    // At this magnitude a binary64 is integral; never convert an unbounded f64.
    if x.abs() >= 4503599627370496.0 {
        return 0.0;
    }
    let n: f64 = x.round();
    let r: f64 = x - n;
    let s: f64 = rt::math::sin(3.141592653589793 * r);
    if n as i64 % 2 != 0 { 0.0 - s } else { s }
}

/// log |Gamma(x)| for negative non-integers. Recurrence is especially
/// useful near 0, where sin(pi*x) may itself be subnormal, and near
/// the zeros of log |Gamma| between the poles. Carry the denominator's
/// rounding error through log(p + e) = log(p) + e/p + O((e/p)^2).
pub(crate) fn sp_log_gamma_negative(x: f64) -> (f64, f64) {
    if x > -16.0 {
        let mut a = x;
        let mut p = 1.0;
        let mut e = 0.0;
        // For x below -1 these shifts are exact through [1.5,2.5).
        // For a tiny x stop after one shift to preserve the denominator.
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
    // Reflection: pi / |x sin(pi*x) Gamma(-x)|. Form no large
    // factorial, and do not round 1-x near a power of two.
    let (p, e) = elem_two_prod(-x, sp_abs(sp_sinpi(x)));
    let (ph, pl) = sp_ln_dd(p);
    let (h, l) = sp_lgamma_stirling(-x);
    let (ah, al) = sp_add(1.1447298858494002, 1.0265951162707826e-17, -ph, -pl - e / p);
    sp_add(ah, al, -h, -l)
}

pub(crate) fn sp_lgamma_positive(x: f64) -> f64 {
    if x > 1.0e300 {
        return x * (rt::math::ln(x) - 1.0);
    }
    let (h, l) = sp_lgamma_pair(x);
    h + l
}

pub(crate) fn sp_lgamma(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x == 1.0 || x == 2.0 {
        return 0.0;
    }
    if x == 1.0 / 0.0 {
        return 1.0 / 0.0;
    }
    if x <= 0.0 {
        if x == x.floor() {
            return 1.0 / 0.0;
        }
        let (h, l) = sp_log_gamma_negative(x);
        return h + l;
    }
    sp_lgamma_positive(x)
}

/// `sign(gamma(x))` as jq's `lgamma_r` second element: +1 everywhere except the intervals
/// where the reflection makes gamma negative, which is exactly `sin(pi x) < 0`.
pub(crate) fn sp_gamma_sign(x: f64) -> f64 {
    if x.is_nan() {
        return 1.0;
    }
    if x > 0.0 {
        return 1.0;
    }
    if x == 0.0 {
        return 1.0f64.copysign(x);
    }
    if x == x.floor() {
        return 1.0;
    }
    if sp_sinpi(x) < 0.0 { -1.0 } else { 1.0 }
}

pub(crate) fn sp_tgamma_positive(x: f64) -> f64 {
    if x >= 172.0 {
        return 1.0 / 0.0;
    }
    if x <= 23.0 && x == x.floor() {
        let mut factorial = 1.0;
        let mut k = 2.0;
        while k < x {
            factorial *= k;
            k += 1.0;
        }
        return factorial;
    }
    let (h, l) = sp_lgamma_pair(x);
    sp_exp(h, l)
}

pub(crate) fn sp_tgamma(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x == 0.0 {
        if (x.to_bits() >> 63u64) == 1 {
            return -1.0 / 0.0;
        }
        return 1.0 / 0.0;
    }
    if x == 1.0 || x == 2.0 {
        return 1.0;
    }
    if x == 1.0 / 0.0 {
        return 1.0 / 0.0;
    }
    if x < 0.0 {
        if x == x.floor() {
            return f64::NAN;
        }
        let (h, l) = sp_log_gamma_negative(x);
        return sp_exp(h, l).copysign(sp_sinpi(x));
    }
    sp_tgamma_positive(x)
}

// ---------------------------------------------------------------- jn / yn
/// The order jq passes to `jn`/`yn` as an integer: truncate toward zero, and refuse NaN or a
/// magnitude an `i64`-based implementation cannot index.  jq casts a C `int`; for values outside
/// that range jq's own answer is undefined, so this returns None and the caller answers NaN.
pub(crate) fn sp_order(n: f64) -> Option<u64> {
    if n.is_nan() {
        return None;
    }
    if n > 2147483647.0 {
        return None;
    }
    if n < -2147483647.0 {
        return None;
    }
    Some(n.trunc().abs() as u64)
}

/// `J_m(x)` for `m >= 0`, `x >= 0`.
pub(crate) fn sp_bessel_j_order(m: u64, x: f64) -> f64 {
    if x == 0.0 {
        if m == 0 {
            return 1.0;
        }
        return 0.0;
    }
    if x == 1.0 / 0.0 {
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
        let logest: f64 = mf * rt::math::ln(x * 0.5) - sp_lgamma((m + 1) as f64);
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
        let next: f64 = (2.0 * k as f64 / x) * c - p;
        p = c;
        c = next;
        k += 1;
    }
    c
}

/// Miller's backward recurrence, stable where forward recurrence is not (`m > x`).  The result
/// is normalized with the independently computed `J0`.
pub(crate) fn sp_jn_miller(m: u64, x: f64) -> f64 {
    let start: u64 = m + 40 + 3 * (m as f64).sqrt() as u64;
    let mut jp: f64 = 0.0;
    let mut j: f64 = 1.0;
    let mut target: f64 = 0.0;
    let mut k: u64 = start;
    while k > 0 {
        if j.abs() > 1.0e100 {
            j *= 1.0e-100;
            jp *= 1.0e-100;
            target *= 1.0e-100;
        }
        if k == m {
            target = j;
        }
        let jm: f64 = (2.0 * k as f64 / x) * j - jp;
        jp = j;
        j = jm;
        k -= 1;
    }
    if j.abs() > jp.abs() {
        target * sp_j0(x) / j
    } else {
        target * sp_j1(x) / jp
    }
}

/// `J_n(x)` with jq's argument order: `x` is the order `n`, `y` the argument.
pub(crate) fn sp_jn(x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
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
        out = 0.0 - out;
    }
    if y < 0.0 && m % 2 == 1 {
        out = 0.0 - out;
    }
    out
}

/// `Y_m(x)` for `m >= 0`, `x > 0`.
pub(crate) fn sp_bessel_y_order(m: u64, x: f64) -> f64 {
    if x == 1.0 / 0.0 {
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
        return -1.0 / 0.0;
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
        let next: f64 = (2.0 * k as f64 / x) * c - p;
        p = c;
        c = next;
        if c == 1.0 / 0.0 || c == -1.0 / 0.0 {
            break;
        }
        k += 1;
    }
    c
}

/// `Y_n(x)` with jq's argument order: `x` is the order `n`, `y` the argument.
pub(crate) fn sp_yn(x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    if y == 0.0 {
        return -1.0 / 0.0;
    }
    if y < 0.0 {
        return f64::NAN;
    }
    if y == 1.0 / 0.0 {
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

pub(crate) fn special_unary(op: Builtin, x: f64) -> Value {
    if matches!(op, Builtin::LgammaR) {
        return elem_pair(sp_lgamma(x), sp_gamma_sign(x));
    }
    number_of(match op {
        Builtin::Erf => rt::math::erf(x),
        Builtin::Erfc => rt::math::erfc(x),
        Builtin::Gamma | Builtin::Lgamma => sp_lgamma(x),
        Builtin::Tgamma => sp_tgamma(x),
        Builtin::J0 => sp_j0(x),
        Builtin::J1 => sp_j1(x),
        Builtin::Y0 => sp_y0(x),
        Builtin::Y1 => sp_y1(x),
        _ => elem_nan(),
    })
}
