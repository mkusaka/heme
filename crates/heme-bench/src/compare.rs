//! `--compare`: judges this run against a saved report, whose samples have no pairing with ours.
use crate::fmt::{p_value, ratio as fmt_ratio};
use crate::types::{
    BaselineDoc, BaselineRow, Comparison, ComparisonRow, ComparisonStatus, Direction, SCHEMA,
    decode_object,
};
use crate::welch::{Welch, median_ratio_ci, welch};

/// Seconds outside this range would overflow reciprocals or percentages.
fn usable(s: f64) -> bool {
    (1.0e-12..=1.0e12).contains(&s)
}

pub fn load(path: &str) -> Result<BaselineDoc, String> {
    let fail = |why: String| format!("--compare '{path}': {why}");
    let bytes = std::fs::read(path).map_err(|_| fail("cannot read baseline report".into()))?;
    let text = String::from_utf8(bytes).map_err(|_| fail("baseline is not valid UTF-8".into()))?;
    let doc: BaselineDoc =
        decode_object(&text).ok_or_else(|| fail("baseline is not a bbench JSON report".into()))?;
    if doc.schema.is_empty() {
        return Err(fail(format!(
            "missing \"schema\": \"{SCHEMA}\" (not a bbench JSON report)"
        )));
    }
    if doc.schema != SCHEMA {
        return Err(fail(format!(
            "unsupported baseline schema '{}' (expected '{SCHEMA}')",
            doc.schema
        )));
    }
    if doc.results.is_empty() {
        return Err(fail("baseline report has no results".into()));
    }
    for (i, r) in doc.results.iter().enumerate() {
        if r.name.is_empty() {
            return Err(fail(format!(
                "baseline results[{i}] is missing a command name"
            )));
        }
        let row = |why: &str| {
            Err(fail(format!(
                "baseline results[{i}] ('{}') has {why}",
                r.name
            )))
        };
        let sane = |v: f64| (0.0..=1.0e12).contains(&v);
        if !sane(r.stats.median_s) || !sane(r.stats.mean_s) {
            return row("negative, non-finite, or out-of-range timing stats");
        }
        if !usable(r.stats.median_s) {
            return row("unusable median duration (expected in [1e-12, 1e12] s)");
        }
        if r.samples_s.is_empty() {
            return row("no timing samples");
        }
        if !r.samples_s.iter().all(|s| usable(*s)) {
            return row("unusable non-positive, non-finite, or out-of-range duration in samples_s");
        }
    }
    Ok(doc)
}

/// Which way both the mean (the t statistic) and the median moved.
fn direction(w: &Welch, delta_pct: f64) -> Direction {
    if !w.significant || delta_pct == 0.0 {
        return Direction::None;
    }
    // A significant zero is the zero-variance case, where the median alone has the answer.
    let slower_mean = if w.t_stat == 0.0 {
        delta_pct > 0.0
    } else {
        w.t_stat < 0.0
    };
    match (slower_mean, delta_pct > 0.0) {
        (true, true) => Direction::Slower,
        (false, false) => Direction::Faster,
        _ => Direction::Mixed,
    }
}

pub fn row(
    index: usize,
    name: &str,
    disqualified: bool,
    median_s: f64,
    samples_s: &[f64],
    base: &[BaselineRow],
) -> ComparisonRow {
    let mut out = ComparisonRow {
        index: index as u64,
        name: name.into(),
        status: ComparisonStatus::MissingBaseline,
        baseline_median_s: 0.0,
        current_median_s: median_s,
        ratio: 1.0,
        ci_lo: 1.0,
        ci_hi: 1.0,
        p_value: 1.0,
        significant: false,
        delta_pct: 0.0,
        direction: Direction::None,
        regression: false,
        verdict: "no baseline row with this name or position".into(),
    };
    // By label first: a rerun may list its commands in another order.
    let by_name = base.iter().find(|b| b.name == name);
    let Some(b) = by_name.or_else(|| base.get(index)) else {
        return out;
    };
    out.baseline_median_s = b.stats.median_s;
    if disqualified || b.disqualified {
        out.status = ComparisonStatus::Disqualified;
        out.verdict = match (disqualified, b.disqualified) {
            (true, true) => "baseline and current parity DIFFER: not scored",
            (false, true) => "baseline parity DIFFER: not scored",
            _ => "parity DIFFER: not scored",
        }
        .into();
        return out;
    }
    if !usable(median_s) || !usable(b.stats.median_s) {
        out.status = ComparisonStatus::NoSamples;
        out.verdict = "zero-duration run: no honest ratio".into();
        return out;
    }
    let ratio = b.stats.median_s / median_s;
    let judged =
        b.samples_s.len() >= 2 && samples_s.len() >= 2 && b.samples_s.iter().all(|s| usable(*s));
    let (lo, hi) = if judged {
        median_ratio_ci(samples_s, &b.samples_s)
    } else {
        (ratio, ratio)
    };
    // `welch` answers p = 1 for fewer than two samples.
    let w = welch(if judged { &b.samples_s } else { &[] }, samples_s);
    out.status = if judged {
        ComparisonStatus::Compared
    } else {
        ComparisonStatus::NoBaselineSamples
    };
    out.ratio = ratio;
    (out.ci_lo, out.ci_hi) = (lo.min(ratio), hi.max(ratio));
    (out.p_value, out.significant) = (w.p_value, w.significant);
    out.delta_pct = (median_s / b.stats.median_s - 1.0) * 100.0;
    out.direction = direction(&w, out.delta_pct);
    out.regression = out.direction == Direction::Slower;
    let p = p_value(w.p_value);
    out.verdict = match out.direction {
        Direction::Slower => format!("{}x slower (p {p})", fmt_ratio(1.0 / ratio)),
        Direction::Faster => format!("{}x faster (p {p})", fmt_ratio(ratio)),
        Direction::Mixed => format!("mixed / inconclusive (p {p})"),
        Direction::None => format!("no significant diff (p {p})"),
    };
    out
}

/// The gate trips only on a significant slowdown beyond `threshold` percent.
pub fn finish(rows: Vec<ComparisonRow>, path: &str, threshold: Option<f64>) -> Comparison {
    let bad = || rows.iter().filter(|r| r.regression);
    Comparison {
        baseline: path.into(),
        fail_on_regression_pct: threshold,
        regressions: bad().count() as u64,
        failed: threshold.is_some_and(|t| bad().any(|r| r.delta_pct > t)),
        rows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::BaselineStats;

    fn base(samples: &[f64], median_s: f64) -> Vec<BaselineRow> {
        vec![BaselineRow {
            name: "tool".into(),
            stats: BaselineStats {
                median_s,
                mean_s: median_s,
                ..Default::default()
            },
            samples_s: samples.into(),
            ..Default::default()
        }]
    }
    const BASE: [f64; 5] = [0.048, 0.049, 0.05, 0.051, 0.052];

    #[test]
    fn regressions_trip_the_gate_and_improvements_never_do() {
        let slow: Vec<f64> = BASE.iter().map(|x| x * 2.0).collect();
        let r = row(0, "tool", false, 0.1, &slow, &base(&BASE, 0.05));
        assert!(
            r.regression
                && r.status == ComparisonStatus::Compared
                && r.verdict.starts_with("2.00x slower")
        );
        assert!(finish(vec![r.clone()], "b", Some(50.0)).failed);
        assert!(!finish(vec![r.clone()], "b", Some(150.0)).failed);
        assert!(!finish(vec![r], "b", None).failed);
        let fast: Vec<f64> = BASE.iter().map(|x| x / 2.0).collect();
        let r = row(0, "tool", false, 0.025, &fast, &base(&BASE, 0.05));
        assert_eq!(r.direction, Direction::Faster);
        assert!(!finish(vec![r], "b", Some(0.0)).failed);
    }

    #[test]
    fn equal_series_show_no_difference() {
        let r = row(0, "tool", false, 0.05, &BASE, &base(&BASE, 0.05));
        assert_eq!((r.direction, r.p_value), (Direction::None, 1.0));
        assert_eq!(r.verdict, "no significant diff (p = 1.00)");
    }

    #[test]
    fn skewed_mean_against_median_is_mixed() {
        let b = [1.0; 10];
        let mut c = vec![0.9; 6];
        c.extend([9.0, 9.1, 9.2, 9.3]);
        let r = row(0, "tool", false, 0.9, &c, &base(&b, 1.0));
        assert!(r.significant && r.direction == Direction::Mixed && !r.regression);
    }

    #[test]
    fn unscored_rows_name_the_reason() {
        let b = base(&BASE, 0.05);
        assert_eq!(
            row(1, "x", false, 0.1, &BASE, &b).status,
            ComparisonStatus::MissingBaseline
        );
        assert_eq!(
            row(0, "x", false, 0.05, &BASE, &b).status,
            ComparisonStatus::Compared
        );
        assert_eq!(
            row(0, "x", true, 0.1, &BASE, &b).status,
            ComparisonStatus::Disqualified
        );
        assert_eq!(
            row(0, "x", false, 0.0, &BASE, &b).status,
            ComparisonStatus::NoSamples
        );
        let one = row(0, "x", false, 0.1, &[0.1], &b);
        assert_eq!(
            (one.status, one.p_value),
            (ComparisonStatus::NoBaselineSamples, 1.0)
        );
    }
}
