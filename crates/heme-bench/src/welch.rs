//! `apps/bbench/welch.blood`.
use crate::*;

/// `0.5 * ln(2π)`, the Lanczos constant term.
pub(crate) const LN_SQRT_2PI: f64 = 0.918_938_533_204_672_74;

/// Lanczos g = 7, n = 9 coefficients for `ln Γ(z)` (normalized so `lgamma(1) = 0`).
pub(crate) const LANCZOS: [f64; 9] = [0.999_999_999_999_809_93, 676.520_368_121_885_1, -1_259.139_216_722_402_8, 771.323_428_777_653_1, -176.615_029_162_140_6, 12.507_343_278_686_905, -0.138_571_095_265_720_12, 9.984_369_578_019_572e-6, 1.505_632_735_149_311_6e-7];

/// Continued-fraction iteration cap and convergence floor for [[betacf]].
pub(crate) const BETA_MAX_ITER: u64 = 300;

pub(crate) const BETA_EPS: f64 = 3.0e-14;

/// Smallest divisor the Lentz recurrence may use, so a zero never becomes an infinity.
pub(crate) const BETA_TINY: f64 = 1.0e-300;

/// Two-sided significance level the comparison verdict names.
pub const ALPHA: f64 = 0.05;

/// SplitMix64 seed for the unpaired median-ratio bootstrap, fixed so a baseline comparison
/// answers the same interval on every run.
pub(crate) const COMPARE_BOOTSTRAP_SEED: u64 = 0xb100_d000_c0de_7777;

/// Resamples per bootstrap interval, matching `std.perf.stats`'s 2,000.
pub(crate) const COMPARE_RESAMPLES: u64 = 2000;

/// Arithmetic mean shifted by the first sample so constant series stay exact; `0.0` when empty.
pub(crate) fn mean_of(xs: &[f64]) -> f64 {
let n: u64 = xs.len() as u64;
if n == 0 {
return 0.0;
}
let base: f64 = xs[0];
let mut sum: f64 = 0.0;
for i in 1u64..n {
sum += xs[i as usize] - base;
}
base + sum / n as f64
}

/// Bessel-corrected sample variance around `mean`; `0.0` below two samples.
pub(crate) fn sample_variance_of(xs: &[f64], mean: f64) -> f64 {
let n: u64 = xs.len() as u64;
if n < 2 {
return 0.0;
}
let mut sq: f64 = 0.0;
for &x in xs.iter() {
let d: f64 = x - mean;
sq += d * d;
}
sq / (n - 1) as f64
}

/// `ln Γ(z)` for `z >= 0.5` by the Lanczos approximation (about 15 significant digits; every
/// caller here feeds `df / 2` or `0.5`, so no reflection is reachable).
pub(crate) fn lgamma(z: f64) -> f64 {
let zz: f64 = z - 1.0;
let mut x: f64 = LANCZOS[0];
for i in 1u64..9 {
x += LANCZOS[i as usize] / (zz + i as f64);
}
let t: f64 = zz + 7.5;
let out: f64 = LN_SQRT_2PI + (zz + 0.5) * rt::math::ln(t) - t + rt::math::ln(x);
out
}

/// The continued fraction of the incomplete beta function (modified Lentz, Numerical Recipes
/// `betacf`), evaluated at `x`.
pub(crate) fn betacf(a: f64, b: f64, x: f64) -> f64 {
let qab: f64 = a + b;
let qap: f64 = a + 1.0;
let qam: f64 = a - 1.0;
let mut c: f64 = 1.0;
let mut d: f64 = 1.0 - qab * x / qap;
if d.abs() < BETA_TINY {
d = BETA_TINY;
}
d = 1.0 / d;
let mut h: f64 = d;
for m in 1u64..(BETA_MAX_ITER + 1) {
let mf: f64 = m as f64;
let m2: f64 = 2.0 * mf;
let aw: f64 = mf * (b - mf) * x / ((qam + m2) * (a + m2));
d = 1.0 + aw * d;
if d.abs() < BETA_TINY {
d = BETA_TINY;
}
c = 1.0 + aw / c;
if c.abs() < BETA_TINY {
c = BETA_TINY;
}
d = 1.0 / d;
h *= d * c;
let bw: f64 = -(a + mf) * (qab + mf) * x / ((a + m2) * (qap + m2));
d = 1.0 + bw * d;
if d.abs() < BETA_TINY {
d = BETA_TINY;
}
c = 1.0 + bw / c;
if c.abs() < BETA_TINY {
c = BETA_TINY;
}
d = 1.0 / d;
let del: f64 = d * c;
h *= del;
if (del - 1.0).abs() < BETA_EPS {
break;
}
}
h
}

/// The regularized incomplete beta `I_x(a, b)` in `[0, 1]`. The continued fraction converges fast
/// only for `x < (a + 1) / (a + b + 2)`; the complement identity `I_x(a, b) = 1 - I_{1-x}(b, a)`
/// answers the other side, so no case iterates to the cap.
pub(crate) fn regularized_incomplete_beta(x: f64, a: f64, b: f64) -> f64 {
if x <= 0.0 {
return 0.0;
}
if x >= 1.0 {
return 1.0;
}
let ln_bt: f64 = lgamma(a + b) - lgamma(a) - lgamma(b) + a * rt::math::ln(x) + b * rt::math::ln((1.0 - x));
let bt: f64 = rt::math::exp(ln_bt);
if x < (a + 1.0) / (a + b + 2.0) {
bt * betacf(a, b, x) / a
} else {
1.0 - bt * betacf(b, a, 1.0 - x) / b
}
}

/// The two-sided Student-t tail probability `P(|T_df| >= |t|)`. For a t statistic `t` with `df`
/// degrees of freedom this is `I_{df/(df+t^2)}(df/2, 1/2)` — the exact distribution, not a normal
/// approximation, so a dozen samples answer an honest p-value.
pub(crate) fn student_t_two_sided_p(t: f64, df: f64) -> f64 {
if df <= 0.0 || t.is_nan() || df.is_nan() {
return 1.0;
}
let t2: f64 = t * t;
let denom: f64 = df + t2;
if denom <= 0.0 {
return 1.0;
}
regularized_incomplete_beta(df / denom, df / 2.0, 0.5)
}

/// Two-sided Welch's t-test for independent samples `a` and `b`. A zero-variance pair answers
/// `p = 1` when the means agree and `p = 0` when they differ, with no division by zero; fewer
/// than two samples on either side is unjudgeable and answers `p = 1`.
pub(crate) fn welch_test(a: &[f64], b: &[f64]) -> WelchTest {
if a.len() < 2 || b.len() < 2 {
return WelchTest { t_stat: 0.0, df: 0.0, p_value: 1.0, significant: false, n_a: a.len() as u64, n_b: b.len() as u64 };
}
let mean_a: f64 = mean_of(a);
let mean_b: f64 = mean_of(b);
let var_a: f64 = sample_variance_of(a, mean_a);
let var_b: f64 = sample_variance_of(b, mean_b);
let na: f64 = a.len() as u64 as f64;
let nb: f64 = b.len() as u64 as f64;
let ta: f64 = var_a / na;
let tb: f64 = var_b / nb;
let se2: f64 = ta + tb;
if !mean_a.is_finite() || !mean_b.is_finite() || !var_a.is_finite() || !var_b.is_finite() || !se2.is_finite() {
return WelchTest { t_stat: 0.0, df: 0.0, p_value: 1.0, significant: false, n_a: a.len() as u64, n_b: b.len() as u64 };
}
if !(se2 > 0.0) {
let p: f64 = if mean_a == mean_b {
1.0
} else {
0.0
};
return WelchTest { t_stat: 0.0, df: 0.0, p_value: p, significant: p < ALPHA, n_a: a.len() as u64, n_b: b.len() as u64 };
}
let t: f64 = (mean_a - mean_b) / se2.sqrt();
let ra: f64 = ta / se2;
let rb: f64 = tb / se2;
let df: f64 = 1.0 / ((ra * ra) / (na - 1.0) + (rb * rb) / (nb - 1.0));
if !t.is_finite() || !df.is_finite() {
return WelchTest { t_stat: 0.0, df: 0.0, p_value: 1.0, significant: false, n_a: a.len() as u64, n_b: b.len() as u64 };
}
let p: f64 = student_t_two_sided_p(t, df);
WelchTest { t_stat: t, df, p_value: p, significant: p < ALPHA, n_a: a.len() as u64, n_b: b.len() as u64 }
}

/// `WelchTest` as `(t, df, p)`, so report code and tests read one tuple.
pub(crate) fn welch_summary(w: WelchTest) -> (f64, f64, f64) {
(w.t_stat, w.df, w.p_value)
}

/// Point estimate of `median(baseline) / median(candidate)`, so `> 1.0` means the candidate is
/// faster — the same convention as the paired judge.
pub(crate) fn median_ratio(cur_s: &[f64], base_s: &[f64]) -> f64 {
if cur_s.is_empty() || base_s.is_empty() {
return 1.0;
}
let mut cur: Vec<f64> = Vec::with_capacity(cur_s.len());
for &x in cur_s.iter() {
cur.push(x);
}
let mut base: Vec<f64> = Vec::with_capacity(base_s.len());
for &x in base_s.iter() {
base.push(x);
}
rt::perf::stats::sort_f64(&mut cur);
rt::perf::stats::sort_f64(&mut base);
let mc: f64 = rt::perf::stats::median_sorted(&cur);
let mb: f64 = rt::perf::stats::median_sorted(&base);
if !(mc > 0.0) || !(mb > 0.0) {
return 1.0;
}
mb / mc
}

/// Deterministic 95% percentile-bootstrap interval of the median ratio, resampling the candidate
/// and baseline series independently (they are separate runs, not ABBA pairs). The interval always
/// contains the observed ratio; a constant series answers that ratio in both bounds.
pub(crate) fn median_ratio_ci95(cur_s: &[f64], base_s: &[f64]) -> (f64, f64) {
let point: f64 = median_ratio(cur_s, base_s);
if cur_s.len() < 2 || base_s.len() < 2 {
return (point, point);
}
let mut cur: Vec<f64> = Vec::with_capacity(cur_s.len());
for &x in cur_s.iter() {
if x > 0.0 {
cur.push(x);
}
}
let mut base: Vec<f64> = Vec::with_capacity(base_s.len());
for &x in base_s.iter() {
if x > 0.0 {
base.push(x);
}
}
if cur.len() < 2 || base.len() < 2 {
return (point, point);
}
rt::perf::stats::sort_f64(&mut cur);
rt::perf::stats::sort_f64(&mut base);
let mut cur_counts: Vec<u64> = vec![0; cur.len()];
let mut base_counts: Vec<u64> = vec![0; base.len()];
let mut rng: Rng = rt::rand::seeded(COMPARE_BOOTSTRAP_SEED);
let mut ratios: Vec<f64> = Vec::with_capacity(COMPARE_RESAMPLES as usize);
for _ in 0..COMPARE_RESAMPLES {
let mc: f64 = rt::perf::stats::resample_median(&cur, &mut cur_counts, &mut rng);
let mb: f64 = rt::perf::stats::resample_median(&base, &mut base_counts, &mut rng);
if mc > 0.0 && mb > 0.0 {
ratios.push(mb / mc);
}
}
if ratios.len() < 2 {
return (point, point);
}
rt::perf::stats::sort_f64(&mut ratios);
let lo: f64 = rt::perf::stats::quantile_sorted(&ratios, 0.025);
let hi: f64 = rt::perf::stats::quantile_sorted(&ratios, 0.975);
(if lo < point {
lo
} else {
point
}, if hi > point {
hi
} else {
point
})
}

/// The way a comparison actually points. `t_stat` is `(mean_baseline - mean_current) / se`, so
/// a slowdown has `t_stat < 0` while `delta_pct` (the median change) is `> 0`; a speedup has
/// the opposite sign on both. When the mean and the median disagree, the only honest answer is
/// `mixed` — never a regression, because the two series do not agree on which way they moved.
pub(crate) fn compare_direction(w: WelchTest, delta_pct: f64) -> ComparisonDirection {
if !w.significant || delta_pct == 0.0 {
return ComparisonDirection::None;
}
// A significant `t_stat` of exactly `0.0` is [[welch_test]]'s zero-variance branch: every
// sample in each series is identical, so mean and median agree and the median delta names the
// sign on its own.
let t: f64 = if w.t_stat != 0.0 {
w.t_stat
} else if delta_pct > 0.0 {
-1.0
} else {
1.0
};
if t < 0.0 && delta_pct > 0.0 {
ComparisonDirection::Slower
} else if t > 0.0 && delta_pct < 0.0 {
ComparisonDirection::Faster
} else {
ComparisonDirection::Mixed
}
}

/// `1.84x faster` / `1.84x slower` / `mixed / inconclusive` / `no significant diff` for one
/// comparison, the phrase every renderer prints so terminal, Markdown, and JSON agree.
pub(crate) fn verdict_phrase(ratio: f64, delta_pct: f64, w: WelchTest) -> Str {
let p: Str = fmt_p_value(w.p_value);
match compare_direction(w, delta_pct) {
ComparisonDirection::Slower => rt::text(&[&fmt_ratio(1.0 / ratio), &"x slower (p ", &p, &")"]),
ComparisonDirection::Faster => rt::text(&[&fmt_ratio(ratio), &"x faster (p ", &p, &")"]),
ComparisonDirection::Mixed => rt::text(&[&"mixed / inconclusive (p ", &p, &")"]),
ComparisonDirection::None => rt::text(&[&"no significant diff (p ", &p, &")"]),
}
}

/// A p-value as `< 0.001`, `< 0.01`, or `= 0.42`: enough digits to read the verdict, never a
/// long mantissa.
pub(crate) fn fmt_p_value(p: f64) -> Str {
if p.is_nan() {
return Str::lit("= NaN");
}
if p < 0.001 {
return Str::lit("< 0.001");
}
if p < 0.01 {
return Str::lit("< 0.01");
}
rt::text(&[&"= ", &fmt_ratio(p)])
}

/// Two-decimal fixed formatting that never prints `-0.00`.
pub(crate) fn fmt_ratio(x: f64) -> Str {
let mut s: Str = Str::new();
rt::text::push_f64(&mut s, x, 2);
if s == "-0.00" {
return Str::lit("0.00");
}
s
}
