//! Welch's t-test with an exact Student-t p-value, and a bootstrap for the ratio of two unpaired
//! medians. Used where samples have no pairing, such as `--compare` against an older report.
use crate::judge::{RESAMPLES, median, quantile, resample_median};
use crate::rng::Rng;
use heme_math::{exp, ln};
use serde::Serialize;

const ALPHA: f64 = 0.05;
const COMPARE_SEED: u64 = 0xb100_d000_c0de_7777;
/// `0.5 * ln(2 * pi)`.
const LN_SQRT_2PI: f64 = 0.918_938_533_204_672_8;
#[allow(clippy::excessive_precision)] // Published Lanczos coefficients (g = 7, n = 9).
const LANCZOS: [f64; 9] = [
    0.999_999_999_999_809_93,
    676.520_368_121_885_1,
    -1_259.139_216_722_402_8,
    771.323_428_777_653_1,
    -176.615_029_162_140_6,
    12.507_343_278_686_905,
    -0.138_571_095_265_720_12,
    9.984_369_578_019_572e-6,
    1.505_632_735_149_311_6e-7,
];

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[cfg_attr(test, derive(serde::Deserialize))]
pub struct Welch {
    pub t_stat: f64,
    pub df: f64,
    pub p_value: f64,
    pub significant: bool,
    pub n_a: u64,
    pub n_b: u64,
}

/// Mean shifted by the first sample, so a constant series stays exact.
fn mean(xs: &[f64]) -> f64 {
    let base = xs[0];
    base + xs[1..].iter().map(|x| x - base).sum::<f64>() / xs.len() as f64
}

fn variance(xs: &[f64], mean: f64) -> f64 {
    let mut sq = 0.0;
    for x in xs {
        sq += (x - mean) * (x - mean);
    }
    sq / (xs.len() - 1) as f64
}

/// `ln(gamma(z))` for `z >= 0.5`.
fn lgamma(z: f64) -> f64 {
    let z = z - 1.0;
    let mut x = LANCZOS[0];
    for (i, c) in LANCZOS.iter().enumerate().skip(1) {
        x += c / (z + i as f64);
    }
    let t = z + 7.5;
    LN_SQRT_2PI + (z + 0.5) * ln(t) - t + ln(x)
}

/// Continued fraction of the incomplete beta function (modified Lentz).
fn beta_cf(a: f64, b: f64, x: f64) -> f64 {
    let guard = |v: f64| if v.abs() < 1.0e-300 { 1.0e-300 } else { v };
    let (qab, qap, qam) = (a + b, a + 1.0, a - 1.0);
    let mut c = 1.0;
    let mut d = 1.0 / guard(1.0 - qab * x / qap);
    let mut h = d;
    for m in 1..=300 {
        let m = f64::from(m);
        let m2 = 2.0 * m;
        let even = m * (b - m) * x / ((qam + m2) * (a + m2));
        d = 1.0 / guard(1.0 + even * d);
        c = guard(1.0 + even / c);
        h *= d * c;
        let odd = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
        d = 1.0 / guard(1.0 + odd * d);
        c = guard(1.0 + odd / c);
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < 3.0e-14 {
            break;
        }
    }
    h
}

/// Regularized incomplete beta `I_x(a, b)`, using the complement where the fraction is slow.
fn inc_beta(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let ln_bt = lgamma(a + b) - lgamma(a) - lgamma(b) + a * ln(x) + b * ln(1.0 - x);
    let bt = exp(ln_bt);
    if x < (a + 1.0) / (a + b + 2.0) {
        bt * beta_cf(a, b, x) / a
    } else {
        1.0 - bt * beta_cf(b, a, 1.0 - x) / b
    }
}

/// `P(|T_df| >= |t|)`.
pub fn student_p(t: f64, df: f64) -> f64 {
    let denom = df + t * t;
    if df.is_nan() || df <= 0.0 || t.is_nan() || denom <= 0.0 {
        return 1.0;
    }
    inc_beta(df / denom, df / 2.0, 0.5)
}

pub fn welch(a: &[f64], b: &[f64]) -> Welch {
    let make = |t_stat, df, p_value| Welch {
        t_stat,
        df,
        p_value,
        significant: p_value < ALPHA,
        n_a: a.len() as u64,
        n_b: b.len() as u64,
    };
    if a.len() < 2 || b.len() < 2 {
        return make(0.0, 0.0, 1.0);
    }
    let (ma, mb) = (mean(a), mean(b));
    let (na, nb) = (a.len() as f64, b.len() as f64);
    let (ta, tb) = (variance(a, ma) / na, variance(b, mb) / nb);
    let se2 = ta + tb;
    if !ma.is_finite() || !mb.is_finite() || !se2.is_finite() {
        return make(0.0, 0.0, 1.0);
    }
    if se2 <= 0.0 {
        return make(0.0, 0.0, if ma == mb { 1.0 } else { 0.0 });
    }
    let t = (ma - mb) / se2.sqrt();
    let (ra, rb) = (ta / se2, tb / se2);
    let df = 1.0 / ((ra * ra) / (na - 1.0) + (rb * rb) / (nb - 1.0));
    if !t.is_finite() || !df.is_finite() {
        return make(0.0, 0.0, 1.0);
    }
    make(t, df, student_p(t, df))
}

pub fn median_ratio(cur: &[f64], base: &[f64]) -> f64 {
    if cur.is_empty() || base.is_empty() {
        return 1.0;
    }
    let sorted_median = |xs: &[f64]| {
        let mut v = xs.to_vec();
        v.sort_by(f64::total_cmp);
        median(&v)
    };
    let (mc, mb) = (sorted_median(cur), sorted_median(base));
    if mc > 0.0 && mb > 0.0 { mb / mc } else { 1.0 }
}

/// 95% interval of `median(base) / median(cur)`, resampling both sides independently.
pub fn median_ratio_ci(cur: &[f64], base: &[f64]) -> (f64, f64) {
    let point = median_ratio(cur, base);
    let positive = |xs: &[f64]| {
        let mut v: Vec<f64> = xs.iter().copied().filter(|x| *x > 0.0).collect();
        v.sort_by(f64::total_cmp);
        v
    };
    let (c, b) = (positive(cur), positive(base));
    if c.len() < 2 || b.len() < 2 {
        return (point, point);
    }
    let (mut cc, mut bc) = (vec![0; c.len()], vec![0; b.len()]);
    let mut rng = Rng::seeded(COMPARE_SEED);
    let mut ratios: Vec<f64> = (0..RESAMPLES)
        .map(|_| {
            let mc = resample_median(&c, &mut cc, &mut rng);
            resample_median(&b, &mut bc, &mut rng) / mc
        })
        .collect();
    ratios.sort_by(f64::total_cmp);
    (
        quantile(&ratios, 0.025).min(point),
        quantile(&ratios, 0.975).max(point),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, eps: f64) {
        assert!((a - b).abs() < eps, "{a} != {b}");
    }

    #[test]
    fn student_tail_matches_reference_values() {
        // Critical values from standard t tables.
        close(student_p(12.706_204_736, 1.0), 0.05, 1e-9);
        close(student_p(2.228_138_852, 10.0), 0.05, 1e-9);
        close(student_p(-2.228_138_852, 10.0), 0.05, 1e-9);
        close(student_p(2.750, 30.0), 0.01, 1e-5);
        close(student_p(0.0, 5.0), 1.0, 1e-12);
        assert_eq!(student_p(f64::NAN, 5.0), 1.0);
    }

    #[test]
    fn student_tail_has_closed_forms_at_one_and_two_degrees() {
        for t in [0.1, 0.5, 1.0, 2.0, 7.5, 40.0f64] {
            close(
                student_p(t, 1.0),
                1.0 - 2.0 / std::f64::consts::PI * t.atan(),
                1e-12,
            );
            close(student_p(t, 2.0), 1.0 - t / (2.0 + t * t).sqrt(), 1e-12);
        }
    }

    #[test]
    fn welch_matches_a_textbook_example() {
        let a = [27.5, 21.0, 19.0, 23.6, 17.0, 17.9, 16.9, 15.3, 13.1, 24.2];
        let b = [27.1, 22.0, 20.8, 23.4, 23.4, 23.5, 25.8, 22.0, 25.6, 25.3];
        let w = welch(&a, &b);
        close(w.t_stat, -2.803_184_520_392_178_6, 1e-10);
        close(w.df, 12.486_430_428_891_717, 1e-10);
        close(w.p_value, 0.015_434_438_771_259_04, 1e-12);
        assert!(w.significant && (w.n_a, w.n_b) == (10, 10));
    }

    #[test]
    fn degenerate_series_never_divide_by_zero() {
        assert_eq!(welch(&[5.0; 4], &[5.0; 4]).p_value, 1.0);
        let w = welch(&[5.0; 4], &[6.0; 4]);
        assert!(w.p_value == 0.0 && w.significant && w.t_stat == 0.0);
        assert_eq!(welch(&[1.0], &[2.0, 3.0]).p_value, 1.0);
        assert_eq!(welch(&[1.0, f64::INFINITY], &[2.0, 3.0]).p_value, 1.0);
    }

    #[test]
    fn welch_is_antisymmetric() {
        let (a, b) = ([1.0, 2.0, 4.0, 5.5], [2.0, 3.0, 9.0]);
        let (x, y) = (welch(&a, &b), welch(&b, &a));
        assert_eq!(x.t_stat, -y.t_stat);
        close(x.p_value, y.p_value, 1e-15);
        close(x.df, y.df, 1e-12);
    }

    #[test]
    fn unpaired_interval_brackets_the_point() {
        let (lo, hi) = median_ratio_ci(&[1.0, 1.1, 0.9, 1.0], &[2.0, 2.2, 1.9, 2.1]);
        assert!(lo <= 2.05 && 2.05 <= hi && lo > 1.5);
        assert_eq!(median_ratio_ci(&[1.0], &[2.0]), (2.0, 2.0));
        assert_eq!(median_ratio_ci(&[1.0; 3], &[2.0; 5]), (2.0, 2.0));
    }
}
