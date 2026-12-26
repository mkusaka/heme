//! Terminal and Markdown rendering of a report. JSON is the serialized `Report` itself.
use crate::fmt::{bytes, count, fixed, p_value, plus_minus, range, secs, signed_pct};
use crate::judge::{Reason, Verdict};
use crate::suite::{HIGH_LOAD, algorithm_label, speedup, unpaired};
use crate::types::*;
use std::fmt::Write as _;
use unicode_width::UnicodeWidthStr as _;

macro_rules! put {
    ($out:expr, $($arg:tt)*) => { write!($out, $($arg)*).expect("writing to a String") };
}

/// ANSI sequences, all empty without color.
#[derive(Default, Clone, Copy)]
struct Colors {
    bold: &'static str,
    dim: &'static str,
    green: &'static str,
    red: &'static str,
    yellow: &'static str,
    cyan: &'static str,
    off: &'static str,
}
const ANSI: Colors = Colors {
    bold: "\x1b[1m",
    dim: "\x1b[2m",
    green: "\x1b[32m",
    red: "\x1b[31m",
    yellow: "\x1b[33m",
    cyan: "\x1b[36m",
    off: "\x1b[0m",
};

const HEADERS: [&str; 14] = [
    "Command",
    "Median ± MAD",
    "95% CI",
    "Mean ± σ",
    "IQR (p25–p75)",
    "p95",
    "CV",
    "Min … Max",
    "Welch p",
    "Peak RSS",
    "CPU (usr/sys)",
    "Bin (strip)",
    "Parity",
    "Relative",
];
const PARITY_COL: usize = 12;

fn pad(s: &str, width: usize, right: bool) -> String {
    let fill = " ".repeat(width.saturating_sub(s.width()));
    if right {
        fill + s
    } else {
        s.to_string() + &fill
    }
}

fn opt<T>(v: Option<T>, f: impl Fn(T) -> String) -> String {
    v.map_or("n/a".into(), f)
}

pub fn reason(r: Reason) -> &'static str {
    match r {
        Reason::InsufficientSamples => "too few pairs",
        Reason::InvalidSamples => "invalid pairs",
        Reason::OverlappingCi => "CI overlaps 1.0",
        Reason::BelowThreshold => "below practical effect",
        Reason::Noisy => "noisy host",
        Reason::Bimodal => "bimodal pairs",
    }
}

/// Names the gate behind an uncrowned ratio.
fn caveat(v: Verdict) -> String {
    match v {
        Verdict::Inconclusive { reason: r, .. } => format!(" · inconclusive ({})", reason(r)),
        _ => String::new(),
    }
}

fn cv(s: &TimeStats) -> String {
    if s.runs < 2 {
        "n/a".into()
    } else {
        format!("{}%", fixed(s.cv_pct, 1))
    }
}

fn welch_cell(r: &CommandReport) -> String {
    match &r.welch {
        _ if r.disqualified => "n/a".into(),
        Some(w) => p_value(w.p_value),
        None => "—".into(),
    }
}

pub fn rss(r: &ResourceStats) -> String {
    match (r.peak_rss_median_bytes, r.peak_rss_floor_bytes) {
        (0, Some(f)) if f > 0 => format!("<= {}", bytes(f)),
        (0, _) => "n/a".into(),
        (b, _) => bytes(b),
    }
}

fn cpu(r: &ResourceStats) -> String {
    let f = |v| fixed(v, 2);
    format!("{} / {} ms", f(r.user_median_ms), f(r.sys_median_ms))
}

pub fn binary(b: &Option<BinaryMeta>) -> String {
    let Some(b) = b else { return "n/a".into() };
    let isa = match (b.zmm_insns, &b.isa_note) {
        (Some(z), _) => format!(" zmm={z}"),
        (None, Some(n)) => format!(" ({n})"),
        _ => String::new(),
    };
    let link = if b.linkage == "dynamic" {
        format!("dyn:{}", b.needed_libs.len())
    } else {
        b.linkage.clone()
    };
    format!("{} ({link}){isa}", bytes(b.stripped_bytes))
}

/// The columns both renderers share, from the command name to the binary.
fn cells(r: &CommandReport) -> Vec<String> {
    let s = &r.stats;
    vec![
        r.name.clone(),
        plus_minus(s.median_s, s.mad_s),
        range(s.ci95_low_s, s.ci95_high_s, " .. "),
        plus_minus(s.mean_s, s.stddev_s),
        range(s.p25_s, s.p75_s, "–"),
        secs(s.p95_s),
        cv(s),
        range(s.min_s, s.max_s, " … "),
        welch_cell(r),
        rss(&r.resources),
        cpu(&r.resources),
        binary(&r.binary),
    ]
}

fn relative(r: &CommandReport) -> String {
    if r.disqualified {
        return format!("DISQUALIFIED ({})", r.parity.status);
    }
    if r.is_baseline {
        return "1.00x (baseline)".into();
    }
    opt(r.speedup, |v| {
        let (x, lo, hi) = v.parts();
        let f = |v| fixed(v, 2);
        format!("{}x [{}..{}]{}", f(x), f(lo), f(hi), caveat(v))
    })
}

fn hw_cells(r: &CommandReport) -> [String; 4] {
    let na = HwStats::default();
    let h = r.hw.as_ref().unwrap_or(&na);
    let ins = opt(h.instructions_median, |i| match h.instructions_ratio {
        Some(x) => format!("{} ({}x)", count(i), fixed(x, 2)),
        None => count(i),
    });
    [
        ins,
        opt(h.cycles_median, count),
        opt(h.ipc, |v| fixed(v, 2)),
        opt(h.branch_misses_median, count),
    ]
}

fn throughput_cells(r: &CommandReport) -> [String; 5] {
    [
        opt(r.mib_per_sec, |v| fixed(v, 1)),
        opt(r.mb_per_sec, |v| fixed(v, 1)),
        opt(r.coded_bytes, |n| format!("{n} B ({})", bytes(n))),
        opt(r.ratio, |v| fixed(v, 4)),
        r.size_delta_pct.map_or("—".into(), signed_pct),
    ]
}

const HW_HEADERS: [&str; 5] = ["Command", "Instructions", "Cycles", "IPC", "Branch misses"];
const TP_HEADERS: [&str; 6] = ["Command", "MiB/s", "MB/s", "Coded", "Ratio", "Size delta"];

type Extra = (&'static str, &'static [&'static str], Vec<Vec<String>>);

/// The optional tables, present when at least one row has something to show.
fn extra_tables(r: &Report) -> Vec<Extra> {
    let rows = |f: &dyn Fn(&CommandReport) -> Vec<String>| {
        r.results
            .iter()
            .map(|c| [vec![c.name.clone()], f(c)].concat())
            .collect()
    };
    let mut out: Vec<Extra> = vec![];
    if r.results.iter().any(|c| c.hw.is_some()) {
        let t = "Hardware counters (user-space median)";
        out.push((t, &HW_HEADERS, rows(&|c| hw_cells(c).into())));
    }
    if r.results
        .iter()
        .any(|c| c.mib_per_sec.is_some() || c.coded_bytes.is_some())
    {
        let t = "Throughput & size";
        out.push((t, &TP_HEADERS, rows(&|c| throughput_cells(c).into())));
    }
    out
}

fn widths(headers: &[&str], rows: &[Vec<String>]) -> Vec<usize> {
    (0..headers.len())
        .map(|k| {
            let w = rows.iter().map(|r| r[k].width()).max().unwrap_or(0);
            w.max(headers[k].width())
        })
        .collect()
}

fn small_table(out: &mut String, t: &Extra, p: Colors) {
    let (title, headers, rows) = t;
    let w = widths(headers, rows);
    put!(out, "\n{}{title}{}\n", p.bold, p.off);
    for (k, h) in headers.iter().enumerate() {
        put!(out, "  {}{}{}", p.bold, pad(h, w[k], k > 0), p.off);
    }
    out.push('\n');
    for n in &w {
        put!(out, "  {}{}{}", p.dim, "─".repeat(*n), p.off);
    }
    out.push('\n');
    for r in rows {
        for (k, c) in r.iter().enumerate() {
            put!(out, "  {}", pad(c, w[k], k > 0));
        }
        out.push('\n');
    }
}

/// Uses SHA-256 wording when the report's digests are SHA-256.
fn is_sha256(r: &Report) -> bool {
    let h = r
        .config
        .parity_hash
        .as_deref()
        .or(r.results[0].parity.parity_hash.as_deref());
    h == Some("sha256")
}

fn digest(p: &Parity) -> &str {
    p.digest.as_deref().unwrap_or(&p.stdout_blake3)
}

/// At most 16 bytes, cut at a character boundary.
pub fn short_digest(d: &str) -> &str {
    let end = (0..=d.len().min(16)).rev().find(|i| d.is_char_boundary(*i));
    &d[..end.unwrap_or(0)]
}

fn has_digest(r: &Report) -> bool {
    r.results.iter().any(|c| !digest(&c.parity).is_empty())
}

fn fastest(r: &Report) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (i, c) in r.results.iter().enumerate().filter(|c| !c.1.disqualified) {
        if best.is_none_or(|b| c.stats.median_s < r.results[b].stats.median_s) {
            best = Some(i);
        }
    }
    best
}

pub fn os_counters(r: &ResourceStats) -> String {
    let n = |v: Option<u64>| opt(v, |x| x.to_string());
    let (min, maj) = (r.minor_faults_median, r.major_faults_median);
    let faults = match (min, maj, r.page_faults_median) {
        (Some(a), Some(b), _) => format!("{a} min / {b} maj"),
        (None, None, None) => "n/a".into(),
        (None, None, Some(t)) => format!("{t} total (min/maj n/a)"),
        (_, _, Some(t)) => format!("{t} total ({} min / {} maj)", n(min), n(maj)),
        (_, _, None) => format!("{} min / {} maj", n(min), n(maj)),
    };
    let csw = match (r.voluntary_csw_median, r.involuntary_csw_median) {
        (None, None) => "n/a".into(),
        (v, i) => format!("{} vol / {} invol", n(v), n(i)),
    };
    format!("faults {faults} · csw {csw}")
}

/// The host load as a label, its values, and whether it was high. Reports that never sampled the
/// load during the run have one value.
struct LoadText {
    label: &'static str,
    values: String,
    noisy: bool,
}

fn load(h: &HostInfo) -> Option<LoadText> {
    let all = [h.loadavg_before_1m, h.loadavg_peak_1m, h.loadavg_after_1m];
    if let [Some(before), Some(peak), Some(after)] = all {
        return Some(LoadText {
            label: "load before/peak/after",
            values: [before, peak, after].map(|v| fixed(v, 2)).join("/"),
            noisy: peak > HIGH_LOAD,
        });
    }
    h.load_1m.map(|l| LoadText {
        label: "load",
        values: fixed(l, 2),
        noisy: l > HIGH_LOAD,
    })
}

fn banner(out: &mut String, r: &Report, p: Colors) {
    let Colors { bold, dim, off, .. } = p;
    let (h, c) = (&r.host, &r.config);
    put!(
        out,
        "{bold}{}hbench{off} {dim}·{off} {} {dim}({} {}, {}, {} cores){off}",
        p.cyan,
        h.cpu,
        h.os,
        h.kernel,
        h.arch,
        h.cores
    );
    if let Some(l) = load(h) {
        let (label, v) = (l.label, l.values);
        // The word marks a peak seen during the run.
        let mark = if label == "load" { "" } else { " NOISY" };
        if l.noisy {
            put!(out, " · {}{label} {v}{mark} (> 1.0){off}", p.yellow);
        } else {
            put!(out, " {dim}· {label} {v}{off}");
        }
    }
    out.push('\n');
    let sha = is_sha256(r);
    let parity = match (r.parity_checked, r.parity_ok) {
        (false, true) => format!("{}SKIPPED (--no-verify)", p.yellow),
        (false, false) => format!("{}{bold}UNVERIFIED (missing digest)", p.red),
        (true, true) => {
            let how = if !has_digest(r) {
                "exit only".into()
            } else if c.verify_sort {
                format!("{} sorted-stdout + exit", algorithm_label(sha))
            } else {
                format!("{} stdout + exit", algorithm_label(sha))
            };
            format!("{}PASS ({how})", p.green)
        }
        (true, false) if r.results[0].disqualified => {
            format!("{}{bold}FAIL (baseline disqualified)", p.red)
        }
        (true, false) => format!(
            "{}{bold}FAIL (DIFFER — mismatched candidates disqualified)",
            p.red
        ),
    };
    let pin = c
        .pinned_cpu
        .map_or(String::new(), |n| format!("  {dim}Pin:{off} CPU {n}"));
    put!(
        out,
        "{dim}Schedule:{off} {}  {dim}Runs:{off} {} (warmup {})  {dim}Shell:{off} {}{pin}  {dim}Parity:{off} {parity}{off}\n",
        c.order,
        c.runs,
        c.warmup,
        c.shell
    );
    let mut meta = vec![];
    if let Some(t) = &c.tier {
        meta.push(("Tier", t.clone()));
    }
    if let Some(t) = &c.cpu_target {
        meta.push(("Target", t.clone()));
    }
    if let Some(b) = c.bytes {
        meta.push(("Input", format!("{b} B ({})", bytes(b))));
    }
    if let Some(m) = r.hw_mux_min_pct {
        meta.push(("HW residency", mux(m, r)));
    }
    meta.push(("Publication", r.publication_tier.clone().into_owned()));
    let meta: Vec<String> = meta
        .iter()
        .map(|(k, v)| format!("{dim}{k}:{off} {v}"))
        .collect();
    put!(out, "{}\n", meta.join("  "));
    if r.parity_checked {
        for row in &r.results {
            let q = &row.parity;
            let color = if row.disqualified {
                format!("{}{bold}", p.red)
            } else {
                p.green.into()
            };
            let d = digest(q);
            let d = match d {
                "" => "digest=none".into(),
                _ if sha => format!("sha256={d}"),
                _ => format!("blake3={}", short_digest(d)),
            };
            put!(
                out,
                "  [{color}{}{off}] {bold}{}{off}: exit={}, stdout={}, {d}",
                q.status,
                row.name,
                q.exit_code,
                bytes(q.stdout_bytes)
            );
            if !q.reason.is_empty() {
                put!(out, " {}({}){off}", p.red, q.reason);
            }
            out.push('\n');
        }
    }
    out.push('\n');
}

fn mux(pct: f64, r: &Report) -> String {
    format!("{}% ({})", fixed(pct, 1), r.hw_mux_status.label())
}

fn main_table(out: &mut String, r: &Report, p: Colors) {
    let Colors { bold, dim, off, .. } = p;
    let rows: Vec<Vec<String>> = r
        .results
        .iter()
        .map(|c| {
            let mut v = cells(c);
            v[2] = format!("[{}]", v[2]);
            v.push(c.parity.status.clone());
            v.push(relative(c));
            v
        })
        .collect();
    let w = widths(&HEADERS, &rows);
    let right = |k: usize| k != 0 && k != PARITY_COL;
    let line = |v: Vec<String>| v.join("  ") + "\n";
    out.push_str(&line(
        (0..w.len())
            .map(|k| format!("{bold}{}{off}", pad(HEADERS[k], w[k], right(k))))
            .collect(),
    ));
    out.push_str(&line(
        w.iter()
            .map(|n| format!("{dim}{}{off}", "─".repeat(*n)))
            .collect(),
    ));
    let best = fastest(r).filter(|_| r.results.len() >= 2);
    for (i, row) in rows.iter().enumerate() {
        let c = &r.results[i];
        let win = best == Some(i);
        let cell = |k: usize| {
            let text = pad(&row[k], w[k], right(k));
            let color = match k {
                0 if win => format!("{}{bold}", p.green),
                12 | 13 if c.disqualified => format!("{}{bold}", p.red),
                12 if c.parity.checked => p.green.into(),
                13 if win => format!("{}{bold}", p.green),
                _ => return text,
            };
            format!("{color}{text}{off}")
        };
        out.push_str(&line((0..w.len()).map(cell).collect()));
    }
}

fn details(out: &mut String, r: &Report, p: Colors) {
    let Colors { bold, dim, off, .. } = p;
    out.push('\n');
    for c in &r.results {
        put!(out, "  {dim}{}:{off} {}", c.name, os_counters(&c.resources));
        if let Some(b) = &c.binary {
            put!(
                out,
                " · bin {} stripped ({} file, .text {}, {})",
                bytes(b.stripped_bytes),
                bytes(b.file_bytes),
                bytes(b.text_bytes),
                b.linkage
            );
            if let (Some(z), Some(y), Some(n)) = (b.zmm_insns, b.ymm_insns, b.disasm_lines) {
                put!(out, " · isa zmm={z} ymm={y} ({n} insns)");
                if let Some(d) = b.dep_isa_scanned {
                    put!(out, " [deps={d}, findings={}]", b.dep_isa_findings.len());
                }
            } else if let Some(n) = &b.isa_note {
                put!(out, " · isa {n}");
            }
        }
        out.push('\n');
    }
    if let Some(w) = fastest(r).filter(|_| r.results.len() >= 2) {
        let win = &r.results[w];
        put!(
            out,
            "\n{bold}Summary{off}\n  {}{bold}{}{off} ran ({} median)\n",
            p.green,
            win.name,
            secs(win.stats.median_s)
        );
        for (_, c) in r.results.iter().enumerate().filter(|x| x.0 != w) {
            if c.disqualified {
                put!(
                    out,
                    "    {}✗ {}: DISQUALIFIED ({}){off}\n",
                    p.red,
                    c.name,
                    c.parity.reason
                );
                continue;
            }
            let v = speedup(&c.samples, &win.samples);
            let (mut x, mut lo, mut hi) = v.parts();
            let phrase = match v {
                Verdict::Faster { .. } => "faster than".into(),
                Verdict::Slower { .. } => {
                    (x, lo, hi) = (1.0 / x, 1.0 / hi, 1.0 / lo);
                    "slower than".into()
                }
                Verdict::Inconclusive { reason: q, .. } => {
                    format!("judged inconclusive ({}) against", reason(q))
                }
            };
            let f = |v| fixed(v, 2);
            put!(
                out,
                "    {bold}{}x{off} {phrase} {}{}{off} (95% CI: {}x .. {}x, Welch p {})\n",
                f(x),
                p.cyan,
                c.name,
                f(lo),
                f(hi),
                p_value(unpaired(&win.samples, &c.samples).p_value)
            );
        }
    }
    let own = r
        .results
        .iter()
        .flat_map(|c| c.warnings.iter().map(move |w| format!("{}: {w}", c.name)));
    let notes: Vec<String> = r.notes.iter().cloned().chain(own).collect();
    if !notes.is_empty() {
        put!(out, "\n{}{bold}Notes{off}\n", p.yellow);
    }
    for n in notes {
        put!(out, "  {}!{off} {n}\n", p.yellow);
    }
}

pub fn terminal(r: &Report, color: bool, quiet: bool) -> String {
    let p = if color { ANSI } else { Colors::default() };
    let Colors { bold, dim, off, .. } = p;
    let mut out = String::new();
    if !quiet {
        banner(&mut out, r, p);
    }
    main_table(&mut out, r, p);
    for t in extra_tables(r) {
        small_table(&mut out, &t, p);
    }
    if !quiet {
        details(&mut out, r, p);
    }
    if !r.caveats.is_empty() {
        put!(out, "\n{}{bold}Caveats:{off}\n", p.yellow);
        for c in &r.caveats {
            put!(out, "  - {c}\n");
        }
    }
    let Some(c) = &r.comparison else { return out };
    put!(
        out,
        "\n{bold}Baseline comparison{off} {dim}{}{off}\n",
        c.baseline
    );
    for row in &c.rows {
        let mark = match row.direction {
            Direction::Slower => format!("{}✗", p.red),
            Direction::Faster => format!("{}✓", p.green),
            _ => format!("{dim}·"),
        };
        put!(
            out,
            "  {mark}{off} {bold}{}{off}: {} ({} vs baseline)\n",
            row.name,
            row.verdict,
            signed_pct(row.delta_pct)
        );
    }
    let n = c.regressions;
    match c.fail_on_regression_pct {
        Some(g) if c.failed => put!(
            out,
            "  {}{bold}✗ regression gate FAILED{off}: {n} significant regression(s), gate {}%\n",
            p.red,
            fixed(g, 1)
        ),
        Some(g) => put!(
            out,
            "  {}✓ no significant regression beyond {}%{off}\n",
            p.green,
            fixed(g, 1)
        ),
        None if n > 0 => put!(
            out,
            "  {}{n} significant regression(s) vs baseline{off}\n",
            p.yellow
        ),
        None => {}
    }
    out
}

fn md(s: &str) -> String {
    s.replace('|', "\\|").replace('`', "'").replace('\n', " ")
}

fn md_row(cells: &[String]) -> String {
    format!("| {} |\n", cells.join(" | "))
}

fn md_table(headers: &[&str], align: &[&str], rows: impl Iterator<Item = Vec<String>>) -> String {
    let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let mut out = md_row(&own(headers)) + &md_row(&own(align));
    rows.for_each(|r| out += &md_row(&r));
    out
}

pub fn markdown(r: &Report) -> String {
    let mut out = String::new();
    let (h, c) = (&r.host, &r.config);
    let sha = is_sha256(r);
    let algo = algorithm_label(sha);
    let badge = match (r.parity_checked, r.parity_ok) {
        (false, true) => "`SKIPPED` (`--no-verify`)".into(),
        (false, false) => "**`UNVERIFIED` (missing digest)**".into(),
        (true, true) if !has_digest(r) => "`PASS` (exit only verified)".into(),
        (true, true) if c.verify_sort => format!("`PASS` ({algo} sorted-stdout + exit verified)"),
        (true, true) => format!("`PASS` ({algo} stdout + exit verified)"),
        (true, false) if r.results[0].disqualified => "**`FAIL` (baseline disqualified)**".into(),
        (true, false) => "**`FAIL` (`DIFFER` — mismatched candidates disqualified)**".to_string(),
    };
    put!(
        out,
        "> **Host:** {} · {} {} (`{}`, {} cores)",
        md(&h.cpu),
        md(&h.os),
        md(&h.kernel),
        md(&h.arch),
        h.cores
    );
    if let Some(l) = load(h) {
        let v = l.values;
        let (label, mark) = match l.label {
            "load" => ("Load", ""),
            _ => ("Load (before/peak/after)", " **NOISY**"),
        };
        if l.noisy {
            put!(out, " · **{label}:** **{v}**{mark} (> 1.0)");
        } else {
            put!(out, " · **{label}:** {v}");
        }
    }
    if let Some(n) = c.pinned_cpu {
        put!(out, " · **Pin:** CPU {n}");
    }
    if let Some(t) = &c.tier {
        put!(out, " · **Tier:** `{}`", md(t));
    }
    if let Some(t) = &c.cpu_target {
        put!(out, " · **Target:** `{}`", md(t));
    }
    if let Some(b) = c.bytes {
        put!(out, " · **Input:** {b} B");
    }
    if let Some(m) = r.hw_mux_min_pct {
        put!(out, " · **HW residency:** {}", mux(m, r));
    }
    put!(
        out,
        " · **Order:** `{}` · **Runs:** {} (warmup {}) · **Parity:** {badge}\n\n",
        c.order,
        c.runs,
        c.warmup
    );
    let mut headers = HEADERS;
    headers[2] = "95% Bootstrap CI";
    headers[10] = "User / Sys CPU";
    headers[11] = "Stripped Bin";
    let mut align = ["---:"; 14];
    (align[0], align[PARITY_COL]) = (":---", ":---:");
    let rows = r.results.iter().map(|c| {
        let mut v = cells(c);
        let status = format!("`{}`", c.parity.status);
        v[0] = format!("`{}`", md(&c.name));
        v[11] = md(&v[11]);
        if c.disqualified {
            v.push(format!("**{status}**"));
            v.push(format!("**DISQUALIFIED** ({status})"));
            return v;
        }
        v.push(status);
        v.push(match c.speedup {
            Some(s) => {
                let (x, lo, hi) = s.parts();
                let f = |v| fixed(v, 2);
                format!("**{}x** ({}..{}x){}", f(x), f(lo), f(hi), caveat(s))
            }
            None => relative(c),
        });
        v
    });
    out += &md_table(&headers, &align, rows);
    for (title, headers, rows) in extra_tables(r) {
        put!(out, "\n### {title}\n\n");
        let align: Vec<&str> = (0..headers.len())
            .map(|k| if k == 0 { ":---" } else { "---:" })
            .collect();
        let rows = rows.into_iter().map(|mut v| {
            v[0] = format!("`{}`", md(&v[0]));
            v
        });
        out += &md_table(headers, &align, rows);
    }

    let mut bullets = vec![];
    if r.parity_checked {
        let q = &r.results[0].parity;
        let d = digest(q);
        let d = match d {
            "" => "no digest (exit only)".into(),
            _ if sha => format!("SHA-256 `{d}`"),
            _ if d.len() > 16 => format!("BLAKE3 `{}…`", md(short_digest(d))),
            _ => format!("BLAKE3 `{}`", md(d)),
        };
        bullets.push(format!(
            "**Baseline output:** exit `{}`, `{}` bytes (`{}`), {d}",
            q.exit_code,
            q.stdout_bytes,
            bytes(q.stdout_bytes)
        ));
    }
    for c in &r.results {
        let name = md(&c.name);
        if c.disqualified {
            bullets.push(format!(
                "**Disqualified (`{name}`):** {}",
                md(&c.parity.reason)
            ));
        }
        let (hi, lo) = (c.stats.outliers_high, c.stats.outliers_low);
        if hi + lo > 0 {
            bullets.push(format!(
                "**Outliers (`{name}`):** {} of {} runs ({hi} slow, {lo} fast)",
                hi + lo,
                c.stats.runs
            ));
        }
    }
    bullets.extend(r.notes.iter().map(|n| format!("**Note:** {}", md(n))));
    if !bullets.is_empty() {
        put!(out, "\n- {}\n", bullets.join("\n- "));
    }
    if !r.caveats.is_empty() {
        out.push_str("\n**Caveats:**\n\n");
        for c in &r.caveats {
            put!(out, "- {}\n", md(c));
        }
    }
    let Some(c) = &r.comparison else { return out };
    out.push_str("\n### Baseline comparison\n\n");
    let f = |v| fixed(v, 2);
    let rows = c.rows.iter().map(|w| {
        let flag = if w.regression { "**REGRESSION**: " } else { "" };
        vec![
            format!("`{}`", md(&w.name)),
            format!("{}x", f(w.ratio)),
            format!("{}..{}x", f(w.ci_lo), f(w.ci_hi)),
            p_value(w.p_value),
            signed_pct(w.delta_pct),
            format!("{flag}{}", md(&w.verdict)),
        ]
    });
    out += &md_table(
        &[
            "Command", "Speedup", "95% CI", "Welch p", "Delta", "Verdict",
        ],
        &[":---", "---:", "---:", "---:", "---:", ":---"],
        rows,
    );
    let n = c.regressions;
    match c.fail_on_regression_pct {
        Some(g) if c.failed => put!(
            out,
            "\n- **Regression gate:** **`FAILED`** — {n} significant regression(s) beyond {}%\n",
            fixed(g, 1)
        ),
        Some(g) => put!(
            out,
            "\n- **Regression gate:** `PASS` — no significant regression beyond {}%\n",
            fixed(g, 1)
        ),
        None if n > 0 => put!(
            out,
            "\n- **Regressions:** {n} significant slowdown(s) vs baseline\n"
        ),
        None => {}
    }
    out
}
