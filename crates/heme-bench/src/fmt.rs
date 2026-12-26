//! Number formatting shared by warnings and reports.

/// Fixed decimals, rounding the exact binary value half away from zero (Rust rounds half to even).
pub fn fixed(x: f64, dec: usize) -> String {
    let dec = dec.min(18);
    // Only a value that terminates right after `dec` places can be a tie; then dec+1 is exact.
    let scaled = x * (1u64 << (dec + 1)) as f64;
    if x.is_finite() && scaled.is_finite() && scaled.fract() == 0.0 {
        let s = format!("{x:.*}", dec + 1);
        if let Some(head) = s.strip_suffix('5') {
            let mut d: Vec<u8> = head.trim_end_matches('.').into();
            let mut i = d.len();
            loop {
                if i == 0 || d[i - 1] == b'-' {
                    d.insert(i, b'1');
                    break;
                }
                i -= 1;
                match d[i] {
                    b'.' => {}
                    b'9' => d[i] = b'0',
                    _ => {
                        d[i] += 1;
                        break;
                    }
                }
            }
            return String::from_utf8(d).unwrap();
        }
    }
    format!("{x:.dec$}")
}

pub fn ratio(x: f64) -> String {
    let s = fixed(x, 2);
    if s == "-0.00" { "0.00".into() } else { s }
}

/// A p-value with just enough digits to read the verdict.
pub fn p_value(p: f64) -> String {
    if p.is_nan() {
        "= NaN".into()
    } else if p < 0.001 {
        "< 0.001".into()
    } else if p < 0.01 {
        "< 0.01".into()
    } else {
        format!("= {}", ratio(p))
    }
}

fn scale(ns: f64) -> (f64, &'static str, usize) {
    match ns.abs() {
        a if a >= 1e9 => (1e9, "s", 3),
        a if a >= 1e7 => (1e6, "ms", 2),
        a if a >= 1e6 => (1e6, "ms", 3),
        a if a >= 1e3 => (1e3, "µs", 1),
        _ => (1.0, "ns", 1),
    }
}

pub fn secs(s: f64) -> String {
    let ns = s * 1e9;
    let (div, unit, dec) = scale(ns);
    format!("{} {unit}", fixed(ns / div, dec))
}

pub fn plus_minus(center_s: f64, spread_s: f64) -> String {
    let (c, s) = (center_s * 1e9, spread_s * 1e9);
    let (div, unit, dec) = scale(c);
    format!("{} ± {} {unit}", fixed(c / div, dec), fixed(s / div, dec))
}

pub fn range(lo_s: f64, hi_s: f64, sep: &str) -> String {
    let (lo, hi) = (lo_s * 1e9, hi_s * 1e9);
    let (div, unit, dec) = scale(hi);
    format!(
        "{}{sep}{} {unit}",
        fixed(lo / div, dec),
        fixed(hi / div, dec)
    )
}

pub fn bytes(b: u64) -> String {
    let f = b as f64;
    match b {
        0..1024 => format!("{b} B"),
        1024..1_048_576 => format!("{} KiB", fixed(f / 1024.0, 1)),
        1_048_576..1_073_741_824 => format!("{} MiB", fixed(f / 1_048_576.0, 2)),
        _ => format!("{} GiB", fixed(f / 1_073_741_824.0, 2)),
    }
}

pub fn count(v: u64) -> String {
    let f = v as f64;
    match v {
        0..1000 => v.to_string(),
        1000..1_000_000 => format!("{}K", fixed(f / 1e3, 1)),
        1_000_000..1_000_000_000 => format!("{}M", fixed(f / 1e6, 2)),
        _ => format!("{}B", fixed(f / 1e9, 2)),
    }
}

pub fn signed_pct(x: f64) -> String {
    format!("{}{}%", if x > 0.0 { "+" } else { "" }, fixed(x, 1))
}

/// Exit codes below zero stand for signals.
pub fn exit_code(code: i32) -> String {
    if code < 0 {
        format!("signal {}", -i64::from(code))
    } else {
        code.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ties_round_away_from_zero() {
        for (x, d, want) in [
            (0.125, 2, "0.13"),
            (0.25, 1, "0.3"),
            (-0.25, 1, "-0.3"),
            (2.5, 0, "3"),
            (9.5, 0, "10"),
            (-9.75, 1, "-9.8"),
            (99.95, 1, "100.0"),
            (0.35, 1, "0.3"),
            (1.0, 2, "1.00"),
            (12.25, 1, "12.3"),
            (999.5, 0, "1000"),
        ] {
            assert_eq!(fixed(x, d), want, "{x} {d}");
        }
    }

    #[test]
    fn units_follow_magnitude() {
        assert_eq!(secs(1.5), "1.500 s");
        assert_eq!(secs(0.012_345), "12.35 ms");
        assert_eq!(secs(0.001_5), "1.500 ms");
        assert_eq!(secs(1.5e-6), "1.5 µs");
        assert_eq!(bytes(1023), "1023 B");
        assert_eq!(bytes(1536), "1.5 KiB");
        assert_eq!(count(1_234_567), "1.23M");
        assert_eq!(exit_code(i32::MIN), "signal 2147483648");
    }
}
