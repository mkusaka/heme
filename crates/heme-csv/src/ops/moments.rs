//! Streaming moments of a column, and how numbers are printed.

/// Count, extrema, compensated sum, and Welford's second moment around the
/// first value. The operations and their order match upstream, so results are
/// identical to the last bit. The second moment is `m2 * 4^scale`; `scale`
/// leaves zero only when squares would overflow or underflow.
#[derive(Clone, Copy, Default, Debug)]
pub struct Moments {
    pub n: u64,
    anchor: f64,
    sum: f64,
    comp: f64,
    min: f64,
    max: f64,
    mean: f64,
    pub m2: f64,
    scale: i32,
}

const HALF_MAX: f64 = f64::MAX * 0.5;
/// Deltas in 2^-450..=2^450 can be squared and weighted without leaving the
/// normal range.
const DELTA: std::ops::RangeInclusive<f64> =
    f64::from_bits(0x23d0_0000_0000_0000)..=f64::from_bits(0x5c10_0000_0000_0000);
/// 2^-900: dividing by any count stays normal.
const M2_MIN: f64 = f64::from_bits(0x07b0_0000_0000_0000);

fn pow2(e: i32) -> f64 {
    f64::from_bits(((e + 1023) as u64) << 52)
}

/// `(m, e)` with `x == m * 2^e` and `1 <= |m| < 2`, for finite nonzero `x`.
fn split(x: f64) -> (f64, i32) {
    const KEEP: u64 = 0x800f_ffff_ffff_ffff;
    const ONE: u64 = 0x3ff0_0000_0000_0000;
    let exponent = |bits: u64| ((bits >> 52) & 0x7ff) as i32;
    let bits = x.to_bits();
    if exponent(bits) == 0 {
        let lifted = (x * pow2(54)).to_bits();
        return (f64::from_bits(lifted & KEEP | ONE), exponent(lifted) - 1077);
    }
    (f64::from_bits(bits & KEEP | ONE), exponent(bits) - 1023)
}

/// `x * 2^exp`, rounded once.
fn scaled(x: f64, exp: i32) -> f64 {
    if x == 0.0 || !x.is_finite() || exp == 0 {
        return x;
    }
    let (m, e) = split(x);
    let e = i64::from(e) + i64::from(exp);
    if e > 1023 {
        f64::INFINITY.copysign(m)
    } else if e < -1075 {
        0f64.copysign(m)
    } else if e >= -1022 {
        m * pow2(e as i32)
    } else {
        m * pow2((e + 54) as i32) * pow2(-54)
    }
}

/// Rewrites `v * 4^scale` with `1 <= v < 4` (or zero).
fn normal(v: f64, scale: i32) -> (f64, i32) {
    if v <= 0.0 {
        return (0.0, 0);
    }
    if !v.is_finite() {
        return (v, 0);
    }
    let (m, e) = split(v);
    let odd = e & 1;
    (if odd == 0 { m } else { m * 2.0 }, scale + (e - odd) / 2)
}

fn clamp_half(v: f64) -> f64 {
    v.clamp(-HALF_MAX, HALF_MAX)
}

fn clamp_finite(v: f64) -> f64 {
    if v.is_nan() {
        v
    } else {
        v.clamp(-f64::MAX, f64::MAX)
    }
}

impl Moments {
    fn add_m2(&mut self, m2: f64, scale: i32) {
        if m2 <= 0.0 {
            return;
        }
        let (b, bs) = normal(m2, scale);
        if self.m2 <= 0.0 {
            (self.m2, self.scale) = (b, bs);
            return;
        }
        let (a, a_scale) = normal(self.m2, self.scale);
        if !a.is_finite() || !b.is_finite() {
            (self.m2, self.scale) = (a + b, 0);
            return;
        }
        let (hi, hs, lo, ls) = if a_scale >= bs {
            (a, a_scale, b, bs)
        } else {
            (b, bs, a, a_scale)
        };
        let shift = (hs - ls) * 2;
        let sum = if shift >= 60 {
            hi
        } else {
            hi + lo * pow2(-shift)
        };
        (self.m2, self.scale) = normal(sum, hs);
    }

    /// Adds `(d * 2^scale)^2 * weight`.
    #[cold]
    fn add_square(&mut self, d: f64, scale: i32, weight: f64) {
        if d == 0.0 || weight <= 0.0 {
            return;
        }
        if !d.is_finite() || !weight.is_finite() {
            (self.m2, self.scale) = (d * d * weight, 0);
            return;
        }
        let ((dm, de), (wm, we)) = (split(d), split(weight));
        let prod = dm * dm * wm;
        let odd = we & 1;
        self.add_m2(
            if odd == 0 { prod } else { prod * 2.0 },
            scale + de + (we - odd) / 2,
        );
    }

    #[inline]
    fn add_sum(&mut self, v: f64) {
        let t = self.sum + v;
        if !t.is_finite() {
            self.comp = if t.is_nan() { t } else { 0.0 };
        } else if self.sum.abs() >= v.abs() {
            self.comp += (self.sum - t) + v;
        } else {
            self.comp += (v - t) + self.sum;
        }
        self.sum = t;
    }

    #[inline]
    pub fn add(&mut self, x: f64) {
        let before = self.n as f64;
        self.n += 1;
        if self.n == 1 {
            *self = Moments {
                n: 1,
                anchor: x,
                sum: x,
                min: x,
                max: x,
                ..Moments::default()
            };
            return;
        }
        if x < self.min {
            self.min = x;
        }
        if x > self.max {
            self.max = x;
        }
        self.add_sum(x);
        let n = self.n as f64;
        let dx = x - self.anchor;
        let delta = dx - self.mean;
        if !dx.is_finite() || !delta.is_finite() {
            // Half-scaled update around zero.
            let half = clamp_half(self.anchor * 0.5 + self.mean * 0.5);
            let d = x * 0.5 - half;
            self.anchor = 0.0;
            self.mean = clamp_finite(clamp_half(half + d / n) * 2.0);
            return self.add_square(d, 1, before / n);
        }
        if delta == 0.0 {
            return;
        }
        self.mean += delta / n;
        if self.scale == 0 && DELTA.contains(&delta.abs()) {
            let next = self.m2 + delta * (dx - self.mean);
            if next.is_finite() {
                self.m2 = next;
                return;
            }
        }
        self.add_square(delta, 0, before / n);
    }

    /// Appends the values of a later part of the input.
    pub fn merge(&mut self, b: &Moments) {
        if b.n == 0 {
            return;
        }
        if self.n == 0 {
            *self = *b;
            return;
        }
        let (na, nb) = (self.n as f64, b.n as f64);
        self.n += b.n;
        let weight = nb / self.n as f64;
        let delta = (b.anchor - self.anchor) + (b.mean - self.mean);
        let mean = self.mean + delta * weight;
        if delta.is_finite() && mean.is_finite() {
            self.mean = mean;
            let small = delta == 0.0 || DELTA.contains(&delta.abs());
            let next = self.m2 + (b.m2 + delta * delta * na * weight);
            if self.scale == 0 && b.scale == 0 && small && next.is_finite() {
                self.m2 = next;
            } else {
                self.add_m2(b.m2, b.scale);
                self.add_square(delta, 0, na * weight);
            }
        } else {
            let half = |m: &Moments| clamp_half(m.anchor * 0.5 + m.mean * 0.5);
            let (ha, hb) = (half(self), half(b));
            let d = hb - ha;
            self.anchor = 0.0;
            self.mean = clamp_finite(clamp_half(ha + d * weight) * 2.0);
            self.add_m2(b.m2, b.scale);
            self.add_square(d, 1, na * weight);
        }
        self.add_sum(b.sum);
        self.add_sum(b.comp);
        self.min = if b.min < self.min { b.min } else { self.min };
        self.max = if b.max > self.max { b.max } else { self.max };
    }

    pub fn mean(&self) -> f64 {
        if self.n == 0 {
            return 0.0;
        }
        let n = self.n as f64;
        let mean = self.sum / n + self.comp / n;
        if mean.is_finite() {
            return mean;
        }
        let shifted = self.anchor + self.mean;
        if shifted.is_finite() {
            shifted
        } else {
            clamp_finite((self.anchor * 0.5 + self.mean * 0.5) * 2.0)
        }
    }

    pub fn total(&self) -> f64 {
        if self.n == 0 {
            return 0.0;
        }
        let sum = self.sum + self.comp;
        if sum.is_finite() {
            sum
        } else {
            self.mean() * self.n as f64
        }
    }

    /// Population standard deviation.
    pub fn stddev(&self) -> f64 {
        if self.m2 <= 0.0 {
            return 0.0;
        }
        if !self.m2.is_finite() {
            return self.m2;
        }
        let n = self.n as f64;
        if self.scale == 0 && self.m2 >= M2_MIN {
            return (self.m2 / n).sqrt();
        }
        let (m, s) = normal(self.m2, self.scale);
        clamp_finite(scaled((m / n).sqrt(), s))
    }

    pub fn render(&self) -> String {
        let head = "count,sum,min,max,mean,stddev\n";
        if self.n == 0 {
            return format!("{head}0,0,,,,\n");
        }
        let values = [self.total(), self.min, self.max, self.mean(), self.stddev()];
        let values = values.map(shortest).join(",");
        format!("{head}{},{values}\n", self.n)
    }
}

/// Shortest digits that read back as `x`: plain with the point at most 16
/// digits right of the first digit or 3 zeros left of it, else `d.ddde-N`.
/// Integral values keep a `.0`. Between two equally short and equally close
/// candidates the even one wins, unlike in Rust's own formatting.
pub fn shortest(x: f64) -> String {
    if !x.is_finite() {
        return if x.is_nan() {
            "NaN".into()
        } else {
            x.to_string()
        };
    }
    if x == 0.0 {
        return format!("{x:?}");
    }
    let mut buffer = zmij::Buffer::new();
    let text = buffer.format_finite(x.abs());
    let (number, exp) = text.split_once('e').unwrap_or((text, "0"));
    let (int, frac) = number.split_once('.').unwrap_or((number, ""));
    let all = format!("{int}{frac}");
    let zeros = all.len() - all.trim_start_matches('0').len();
    let digits = all[zeros..].trim_end_matches('0');
    // Where the point goes, counted from the first digit.
    let point = int.len() as i32 - zeros as i32 + exp.parse::<i32>().expect("an exponent");
    let sign = if x < 0.0 { "-" } else { "" };
    let n = digits.len();
    match point {
        1..=16 if n <= point as usize => {
            let pad = "0".repeat(point as usize - n);
            format!("{sign}{digits}{pad}.0")
        }
        1..=16 => {
            let (int, frac) = digits.split_at(point as usize);
            format!("{sign}{int}.{frac}")
        }
        -3..=0 => format!(
            "{sign}0.{}{digits}",
            "0".repeat(point.unsigned_abs() as usize)
        ),
        _ => {
            let (first, rest) = digits.split_at(1);
            let dot = if rest.is_empty() { "" } else { "." };
            format!("{sign}{first}{dot}{rest}e{}", point - 1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moments_survive_extreme_values() {
        let stats = |v: &[f64]| {
            let mut m = Moments::default();
            v.iter().for_each(|x| m.add(*x));
            m
        };
        let m = stats(&[1e308, 1e308, -1e308]);
        assert!(m.stddev().is_finite() && m.mean().is_finite());
        let tiny = stats(&[1e-300, 3e-300]);
        assert!((tiny.stddev() / 1e-300 - 1.0).abs() < 1e-9);
        assert_eq!(stats(&[4e15, -4e15, 1.0]).total(), 1.0);
        let (mut a, b) = (stats(&[1.0, 2.0]), stats(&[3.0, 4.0]));
        a.merge(&b);
        assert_eq!(a.render(), stats(&[1.0, 2.0, 3.0, 4.0]).render());
    }

    #[test]
    fn shortest_switches_to_exponents_at_the_documented_widths() {
        for (x, text) in [
            (0.0, "0.0"),
            (42.0, "42.0"),
            (1e15, "1000000000000000.0"),
            (1e16, "1e16"),
            (0.0001, "0.0001"),
            (0.00001, "1e-5"),
            (1.5e-7, "1.5e-7"),
            (-0.1, "-0.1"),
            (1234567.891, "1234567.891"),
            (9999999999999998.0, "9999999999999998.0"),
            (-1.25e300, "-1.25e300"),
            (5e-324, "5e-324"),
            (1e15 + 0.25, "1000000000000000.2"),
        ] {
            assert_eq!(shortest(x), text);
        }
    }
}
