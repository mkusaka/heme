//! `apps/bbench/report.blood`.
use crate::*;

#[derive(Debug)]
pub(crate) struct Palette {
pub(crate) bold: Str,
pub(crate) dim: Str,
pub(crate) green: Str,
pub(crate) red: Str,
pub(crate) yellow: Str,
pub(crate) cyan: Str,
pub(crate) reset: Str,
}

pub(crate) fn palette_for(use_color: bool) -> Palette {
if use_color {
Palette { bold: Str::lit("\x1b[1m"), dim: Str::lit("\x1b[2m"), green: Str::lit("\x1b[32m"), red: Str::lit("\x1b[31m"), yellow: Str::lit("\x1b[33m"), cyan: Str::lit("\x1b[36m"), reset: Str::lit("\x1b[0m") }
} else {
Palette { bold: Str::new(), dim: Str::new(), green: Str::new(), red: Str::new(), yellow: Str::new(), cyan: Str::new(), reset: Str::new() }
}
}

pub(crate) fn fmt_f64(x: f64, dec: u8) -> Str {
let d: u8 = if dec > 18 {
18
} else {
dec
};
let mut s: Str = Str::new();
rt::text::push_f64(&mut s, x, d);
s
}

#[derive(Debug)]
pub(crate) struct TimeScale {
pub(crate) div: f64,
pub(crate) unit: Str,
pub(crate) dec: u8,
}

pub(crate) fn scale_for_ns(ns: f64) -> TimeScale {
let a: f64 = ns.abs();
if a >= 1_000_000_000.0 {
TimeScale { div: 1_000_000_000.0, unit: Str::lit("s"), dec: 3 }
} else if a >= 10_000_000.0 {
TimeScale { div: 1_000_000.0, unit: Str::lit("ms"), dec: 2 }
} else if a >= 1_000_000.0 {
TimeScale { div: 1_000_000.0, unit: Str::lit("ms"), dec: 3 }
} else if a >= 1_000.0 {
TimeScale { div: 1_000.0, unit: Str::lit("µs"), dec: 1 }
} else {
TimeScale { div: 1.0, unit: Str::lit("ns"), dec: 1 }
}
}

pub(crate) fn fmt_ns_one(ns: f64) -> Str {
let sc: TimeScale = scale_for_ns(ns);
rt::text(&[&fmt_f64(ns / sc.div, sc.dec), &" ", &sc.unit])
}

pub(crate) fn fmt_pm_ns(center_ns: f64, spread_ns: f64) -> Str {
let sc: TimeScale = scale_for_ns(center_ns);
rt::text(&[&fmt_f64(center_ns / sc.div, sc.dec), &" ± ", &fmt_f64(spread_ns / sc.div, sc.dec), &" ", &sc.unit])
}

pub(crate) fn fmt_range_ns(lo_ns: f64, hi_ns: f64, sep: &str) -> Str {
let sc: TimeScale = scale_for_ns(hi_ns);
rt::text(&[&fmt_f64(lo_ns / sc.div, sc.dec), &sep, &fmt_f64(hi_ns / sc.div, sc.dec), &" ", &sc.unit])
}

/// Seconds as the `fmt_*_ns` helpers' nanosecond input, so report code carries one unit.
pub(crate) fn ns_of_s(s: f64) -> f64 {
s * 1_000_000_000.0
}

pub(crate) fn fmt_sec_one(s: f64) -> Str {
fmt_ns_one(ns_of_s(s))
}

pub(crate) fn fmt_pm_sec(center_s: f64, spread_s: f64) -> Str {
fmt_pm_ns(ns_of_s(center_s), ns_of_s(spread_s))
}

pub(crate) fn fmt_range_sec(lo_s: f64, hi_s: f64, sep: &str) -> Str {
fmt_range_ns(ns_of_s(lo_s), ns_of_s(hi_s), sep)
}

pub(crate) fn fmt_cv_cell(stats: TimeStats) -> Str {
if stats.runs < 2 {
return Str::lit("n/a");
}
rt::text(&[&fmt_f64(stats.cv_pct, 1), &"%"])
}

/// The Welch p-value against the baseline, or a dash where no test exists.
pub(crate) fn fmt_welch_cell(row: &CommandReport) -> Str {
if row.disqualified {
return Str::lit("n/a");
}
match row.welch {
Some(w) => fmt_p_value(w.p_value),
None => Str::lit("—"),
}
}

/// `+3.4%` / `-12.1%` for a comparison delta, so faster is visibly negative.
pub(crate) fn fmt_signed_pct(x: f64) -> Str {
let mut s: Str = Str::new();
if x > 0.0 {
s.push_str("+");
}
rt::text::push_f64(&mut s, x, 1);
rt::text(&[&s, &"%"])
}

pub(crate) fn fmt_bytes_iec(bytes: u64) -> Str {
if bytes == 0 {
Str::lit("0 B")
} else if bytes >= 1_073_741_824 {
rt::text(&[&fmt_f64(bytes as f64 / 1_073_741_824.0, 2), &" GiB"])
} else if bytes >= 1_048_576 {
rt::text(&[&fmt_f64(bytes as f64 / 1_048_576.0, 2), &" MiB"])
} else if bytes >= 1024 {
rt::text(&[&fmt_f64(bytes as f64 / 1024.0, 1), &" KiB"])
} else {
rt::text(&[&bytes, &" B"])
}
}

pub(crate) fn fmt_rss_cell(bytes: u64, floor: Option<u64>) -> Str {
if bytes > 0 {
fmt_bytes_iec(bytes)
} else if let Some(f) = floor && f > 0 {
rt::text(&[&"<= ", &fmt_bytes_iec(f)])
} else {
Str::lit("n/a")
}
}

pub(crate) fn fmt_cpu_cell(r: &ResourceStats) -> Str {
rt::text(&[&fmt_f64(r.user_median_ms, 2), &" / ", &fmt_f64(r.sys_median_ms, 2), &" ms"])
}

pub(crate) fn fmt_count(v: u64) -> Str {
if v >= 1_000_000_000 {
rt::text(&[&fmt_f64(v as f64 / 1_000_000_000.0, 2), &"B"])
} else if v >= 1_000_000 {
rt::text(&[&fmt_f64(v as f64 / 1_000_000.0, 2), &"M"])
} else if v >= 1_000 {
rt::text(&[&fmt_f64(v as f64 / 1_000.0, 1), &"K"])
} else {
rt::text(&[&v])
}
}

pub(crate) fn fmt_opt_count(v: Option<u64>) -> Str {
match v {
Some(n) => fmt_count(n),
None => Str::lit("n/a"),
}
}

pub(crate) fn fmt_hw_inst_cell(hw: &HwStats) -> Str {
match hw.instructions_median {
None => Str::lit("n/a"),
Some(ins) => match hw.instructions_ratio {
Some(rat) => rt::text(&[&fmt_count(ins), &" (", &fmt_f64(rat, 2), &"x)"]),
None => fmt_count(ins),
},
}
}

pub(crate) fn fmt_hw_ipc_cell(hw: &HwStats) -> Str {
match hw.ipc {
Some(v) => fmt_f64(v, 2),
None => Str::lit("n/a"),
}
}

pub(crate) fn has_any_hw(results: &[CommandReport]) -> bool {
for row in results.iter() {
if matches!(row.hw, Some(_)) {
return true;
}
}
false
}

/// Appends a titled, column-aligned terminal table with a ruled header to `out`.
pub(crate) fn push_aligned_table(out: &mut Str, title: &str, headers: &[Str], right: &[bool], rows: &Vec<Vec<Str>>, p: &Palette) {
let ncols: u64 = headers.len() as u64;
let mut widths: Vec<u64> = Vec::with_capacity(ncols as usize);
for h in headers.iter() {
widths.push(rt::text::str_width(h));
}
for cells in rows.iter() {
for k in 0..ncols {
let cw: u64 = rt::text::str_width(&cells[k as usize]);
if cw > widths[k as usize] {
widths[k as usize] = cw;
}
}
}
out.push_str(&rt::text(&[&"\n", &p.bold, &title, &p.reset, &"\n"]));
for k in 0..ncols {
out.push_str("  ");
out.push_str(&rt::text(&[&p.bold, &pad_cell(&headers[k as usize], widths[k as usize], right[k as usize]), &p.reset]));
}
out.push_str("\n");
for k in 0..ncols {
out.push_str("  ");
out.push_str(&rt::text(&[&p.dim, &rt::text::repeat("─", widths[k as usize]), &p.reset]));
}
out.push_str("\n");
for cells in rows.iter() {
for k in 0..ncols {
out.push_str("  ");
out.push_str(&pad_cell(&cells[k as usize], widths[k as usize], right[k as usize]));
}
out.push_str("\n");
}
}

pub(crate) fn push_hw_terminal(out: &mut Str, results: &[CommandReport], p: &Palette) {
let headers: Vec<Str> = vec![Str::lit("Command"), Str::lit("Instructions"), Str::lit("Cycles"), Str::lit("IPC"), Str::lit("Branch misses")];
let right: Vec<bool> = vec![false, true, true, true, true];
let mut rows: Vec<Vec<Str>> = Vec::with_capacity(results.len());
for row in results.iter() {
let cells: Vec<Str> = match &row.hw {
Some(hs) => vec![row.name.clone(), fmt_hw_inst_cell(hs), fmt_opt_count(hs.cycles_median), fmt_hw_ipc_cell(hs), fmt_opt_count(hs.branch_misses_median)],
None => vec![row.name.clone(), Str::lit("n/a"), Str::lit("n/a"), Str::lit("n/a"), Str::lit("n/a")],
};
rows.push(cells);
}
push_aligned_table(out, "Hardware counters (user-space median)", &headers, &right, &rows, p);
}

pub(crate) fn has_any_throughput_or_size(results: &[CommandReport]) -> bool {
for row in results.iter() {
if row.mib_per_sec.is_some() || row.coded_bytes.is_some() {
return true;
}
}
false
}

pub(crate) fn fmt_opt_f64(v: Option<f64>, dec: u8) -> Str {
let d: u8 = if dec > 18 {
18
} else {
dec
};
match v {
Some(x) => fmt_f64(x, d),
None => Str::lit("n/a"),
}
}

pub(crate) fn fmt_opt_bytes(v: Option<u64>) -> Str {
match v {
Some(n) => rt::text(&[&n, &" B (", &fmt_bytes_iec(n), &")"]),
None => Str::lit("n/a"),
}
}

pub(crate) fn fmt_opt_signed_pct(v: Option<f64>) -> Str {
match v {
Some(x) => fmt_signed_pct(x),
None => Str::lit("—"),
}
}

pub(crate) fn push_throughput_terminal(out: &mut Str, results: &[CommandReport], p: &Palette) {
let headers: Vec<Str> = vec![Str::lit("Command"), Str::lit("MiB/s"), Str::lit("MB/s"), Str::lit("Coded"), Str::lit("Ratio"), Str::lit("Size delta")];
let right: Vec<bool> = vec![false, true, true, true, true, true];
let mut rows: Vec<Vec<Str>> = Vec::with_capacity(results.len());
for row in results.iter() {
rows.push(vec![row.name.clone(), fmt_opt_f64(row.mib_per_sec, 1), fmt_opt_f64(row.mb_per_sec, 1), fmt_opt_bytes(row.coded_bytes), fmt_opt_f64(row.ratio, 4), fmt_opt_signed_pct(row.size_delta_pct)]);
}
push_aligned_table(out, "Throughput & size", &headers, &right, &rows, p);
}

pub(crate) fn parity_algo_for_report(r: &SuiteReport) -> Str {
if let Some(h) = &r.config.parity_hash && !h.is_empty() {
return rt::owned(&h);
}
if !r.results.is_empty() {
if let Some(h) = &r.results[0].parity.parity_hash && !h.is_empty() {
return rt::owned(&h);
}
}
Str::lit("blake3")
}

pub(crate) fn parity_algo_upper(algo: &str) -> Str {
if algo == "sha256" {
Str::lit("SHA-256")
} else {
Str::lit("BLAKE3")
}
}

pub(crate) fn parity_digest_value(rec: &ParityRecord) -> Str {
if let Some(d) = &rec.digest {
rt::owned(&d)
} else {
rec.stdout_blake3.clone()
}
}

/// Safely truncates `raw` to at most 16 bytes without splitting a UTF-8 scalar.
pub(crate) fn prefix_utf8_16(raw: &str) -> Str {
if raw.len() <= 16 {
return rt::owned(&raw);
}
let end: u64 = if rt::text::is_char_boundary(raw, 16) {
16
} else {
rt::text::floor_char_boundary(raw, 16)
};
Str::from(&raw[..end as usize])
}

/// Whether at least one result row in `r` carries a non-empty parity digest.
pub(crate) fn report_has_any_digest(r: &SuiteReport) -> bool {
for row in r.results.iter() {
if !parity_digest_value(&row.parity).is_empty() {
return true;
}
}
false
}

pub(crate) fn fmt_bin_isa_suffix(b: &BinaryMeta) -> Str {
match b.zmm_insns {
Some(z) => rt::text(&[&" zmm=", &z]),
None => match &b.isa_note {
Some(note) => rt::text(&[&" (", &note, &")"]),
None => Str::new(),
},
}
}

pub(crate) fn fmt_bin_cell(b_opt: &Option<BinaryMeta>) -> Str {
match b_opt {
None => Str::lit("n/a"),
Some(b) => {
let sz: Str = fmt_bytes_iec(b.stripped_bytes);
let isa_tag: Str = fmt_bin_isa_suffix(b);
if b.linkage == "dynamic" {
rt::text(&[&sz, &" (dyn:", &(b.needed_libs.len() as u64), &")", &isa_tag])
} else {
rt::text(&[&sz, &" (", &b.linkage, &")", &isa_tag])
}
},
}
}

/// The judge's ratio and interval, whichever side of `1.0` it landed on.
pub(crate) fn speedup_ci(v: PerfVerdict) -> (f64, f64, f64) {
match v {
PerfVerdict::Faster { ratio, ci_lo, ci_hi } => (ratio, ci_lo, ci_hi),
PerfVerdict::Slower { ratio, ci_lo, ci_hi } => (ratio, ci_lo, ci_hi),
PerfVerdict::Inconclusive { ratio, ci_lo, ci_hi, .. } => (ratio, ci_lo, ci_hi),
}
}

/// Why the shared judge withheld a crown, in the report's terms.
pub(crate) fn inconclusive_label(reason: InconclusiveReason) -> Str {
match reason {
InconclusiveReason::InsufficientSamples => Str::lit("too few pairs"),
InconclusiveReason::InvalidSamples => Str::lit("invalid pairs"),
InconclusiveReason::OverlappingCi => Str::lit("CI overlaps 1.0"),
InconclusiveReason::BelowThreshold => Str::lit("below practical effect"),
InconclusiveReason::Noisy => Str::lit("noisy host"),
InconclusiveReason::Bimodal => Str::lit("bimodal pairs"),
}
}

/// The gate's name after a ratio, empty when the ratio earned its crown.
pub(crate) fn crown_caveat(v: PerfVerdict) -> Str {
match v {
PerfVerdict::Faster { .. } => Str::new(),
PerfVerdict::Slower { .. } => Str::new(),
PerfVerdict::Inconclusive { reason, .. } => rt::text(&[&" · inconclusive (", &inconclusive_label(reason), &")"]),
}
}

/// The comparison verb the summary line uses: a crowned verdict names the direction, and an
/// uncrowned one names the gate instead of claiming a winner.
pub(crate) fn comparison_phrase(v: PerfVerdict) -> Str {
match v {
PerfVerdict::Faster { .. } => Str::lit("faster than"),
PerfVerdict::Slower { .. } => Str::lit("slower than"),
PerfVerdict::Inconclusive { reason, .. } => rt::text(&[&"judged inconclusive (", &inconclusive_label(reason), &") against"]),
}
}

pub(crate) fn fmt_speedup_plain(row: &CommandReport) -> Str {
if row.disqualified {
return rt::text(&[&"DISQUALIFIED (", &row.parity.status, &")"]);
}
if row.is_baseline {
return Str::lit("1.00x (baseline)");
}
match row.speedup {
Some(v) => {
let (ratio, lo, hi) = speedup_ci(v);
rt::text(&[&fmt_f64(ratio, 2), &"x [", &fmt_f64(lo, 2), &"..", &fmt_f64(hi, 2), &"]", &crown_caveat(v)])
},
None => Str::lit("n/a"),
}
}

pub(crate) fn escape_md_cell(text: &str) -> Str {
let s1: Str = rt::text::replace(text, "|", "\\|");
let s2: Str = rt::text::replace(&s1, "`", "'");
rt::text::replace(&s2, "\n", " ")
}

pub(crate) fn pad_cell(text: &str, width: u64, right_align: bool) -> Str {
let w: u64 = rt::text::str_width(text);
if w >= width {
return rt::owned(&text);
}
let pad: Str = rt::text::repeat(" ", width - w);
if right_align {
rt::text(&[&pad, &text])
} else {
rt::text(&[&text, &pad])
}
}

pub(crate) fn fastest_qualified_index(results: &Vec<CommandReport>) -> Option<u64> {
let mut best: Option<u64> = None;
let mut best_ns: f64 = 0.0;
for i in 0..results.len() as u64 {
if !results[i as usize].disqualified {
let med: f64 = results[i as usize].stats.median_s;
match best {
None => {
best = Some(i);
best_ns = med;
},
Some(_) => if med < best_ns {
best = Some(i);
best_ns = med;
},
}
}
}
best
}

pub(crate) fn fmt_counter(v: Option<u64>) -> Str {
match v {
Some(x) => rt::text(&[&x]),
None => Str::lit("n/a"),
}
}

/// Page-fault and context-switch medians, printing `n/a` for a counter the host did not measure,
/// rendering `(min/maj n/a)` beside a total only when both split counters are absent, and keeping
/// a partial minor/major split visible alongside the total when one side is present.
pub(crate) fn fmt_os_counters(r: &ResourceStats) -> Str {
let faults_own__;
let faults: &str = match (r.minor_faults_median, r.major_faults_median) {
(Some(minf), Some(majf)) => {
faults_own__ = rt::text(&[&"faults ", &minf, &" min / ", &majf, &" maj"]);
&*faults_own__
},
(None, None) => match r.page_faults_median {
Some(total) => {
faults_own__ = rt::text(&[&"faults ", &total, &" total (min/maj n/a)"]);
&*faults_own__
},
None => "faults n/a",
},
_ => match r.page_faults_median {
Some(total) => {
faults_own__ = rt::text(&[&"faults ", &total, &" total (", &fmt_counter(r.minor_faults_median), &" min / ", &fmt_counter(r.major_faults_median), &" maj)"]);
&*faults_own__
},
None => {
faults_own__ = rt::text(&[&"faults ", &fmt_counter(r.minor_faults_median), &" min / ", &fmt_counter(r.major_faults_median), &" maj"]);
&*faults_own__
},
},
};
let csw_own__;
let csw: &str = if matches!(r.voluntary_csw_median, None) && matches!(r.involuntary_csw_median, None) {
"csw n/a"
} else {
csw_own__ = rt::text(&[&"csw ", &fmt_counter(r.voluntary_csw_median), &" vol / ", &fmt_counter(r.involuntary_csw_median), &" invol"]);
&*csw_own__
};
rt::text(&[&faults, &" · ", &csw])
}

/// Renders the terminal summary output (respecting `--quiet` and ANSI color policy).
pub(crate) fn render_terminal(r: &SuiteReport, use_color: bool, quiet: bool) -> Str {
let p: Palette = palette_for(use_color);
let mut out: Str = Str::new();
let par_algo: Str = parity_algo_for_report(r);
let par_upper: Str = parity_algo_upper(&par_algo);
if !quiet {
let load_hdr_own__;
let load_hdr: &str = match (r.host.loadavg_before_1m, r.host.loadavg_peak_1m, r.host.loadavg_after_1m) {
(Some(b), Some(pk), Some(a)) => {
let triple: Str = rt::text(&[&fmt_f64(b, 2), &"/", &fmt_f64(pk, 2), &"/", &fmt_f64(a, 2)]);
&(if pk > HIGH_LOAD_WARN_THRESHOLD {
load_hdr_own__ = rt::text(&[&" · ", &p.yellow, &"load before/peak/after ", &triple, &" NOISY (> 1.0)", &p.reset]);
&*load_hdr_own__
} else {
load_hdr_own__ = rt::text(&[&" ", &p.dim, &"· load before/peak/after ", &triple, &p.reset]);
&*load_hdr_own__
})
},
_ => match r.host.load_1m {
Some(l) if l > HIGH_LOAD_WARN_THRESHOLD => {
load_hdr_own__ = rt::text(&[&" · ", &p.yellow, &"load ", &fmt_f64(l, 2), &" (> 1.0)", &p.reset]);
&*load_hdr_own__
},
Some(l) => {
load_hdr_own__ = rt::text(&[&" ", &p.dim, &"· load ", &fmt_f64(l, 2), &p.reset]);
&*load_hdr_own__
},
None => "",
},
};
out.push_str(&rt::text(&[&p.bold, &p.cyan, &"hbench", &p.reset, &" ", &p.dim, &"·", &p.reset, &" ", &r.host.cpu, &" ", &p.dim, &"(", &r.host.os, &" ", &r.host.kernel, &", ", &r.host.arch, &", ", &r.host.cores, &" cores)", &p.reset, &load_hdr, &"\n"]));
let has_dig: bool = report_has_any_digest(r);
let parity_hdr_own__;
let parity_hdr: &str = if !r.parity_checked {
&(if r.parity_ok {
parity_hdr_own__ = rt::text(&[&p.yellow, &"SKIPPED (--no-verify)", &p.reset]);
&*parity_hdr_own__
} else {
parity_hdr_own__ = rt::text(&[&p.red, &p.bold, &"UNVERIFIED (missing digest)", &p.reset]);
&*parity_hdr_own__
})
} else if r.parity_ok {
let mode_note_own__;
let mode_note: &str = if !has_dig {
"exit only"
} else if r.config.verify_sort {
mode_note_own__ = rt::text(&[&par_upper, &" sorted-stdout + exit"]);
&*mode_note_own__
} else {
mode_note_own__ = rt::text(&[&par_upper, &" stdout + exit"]);
&*mode_note_own__
};
parity_hdr_own__ = rt::text(&[&p.green, &"PASS (", &mode_note, &")", &p.reset]);
&*parity_hdr_own__
} else if !r.results.is_empty() && r.results[0].disqualified {
parity_hdr_own__ = rt::text(&[&p.red, &p.bold, &"FAIL (baseline disqualified)", &p.reset]);
&*parity_hdr_own__
} else {
parity_hdr_own__ = rt::text(&[&p.red, &p.bold, &"FAIL (DIFFER — mismatched candidates disqualified)", &p.reset]);
&*parity_hdr_own__
};
let pin_hdr_own__;
let pin_hdr: &str = match r.config.pinned_cpu {
Some(cpu) => {
pin_hdr_own__ = rt::text(&[&"  ", &p.dim, &"Pin:", &p.reset, &" CPU ", &cpu]);
&*pin_hdr_own__
},
None => "",
};
out.push_str(&rt::text(&[&p.dim, &"Schedule:", &p.reset, &" ", &r.config.order, &"  ", &p.dim, &"Runs:", &p.reset, &" ", &r.config.runs, &" (warmup ", &r.config.warmup, &")  ", &p.dim, &"Shell:", &p.reset, &" ", &r.config.shell, &pin_hdr, &"  ", &p.dim, &"Parity:", &p.reset, &" ", &parity_hdr, &"\n"]));
let mut meta_parts: Vec<Str> = Vec::new();
if let Some(t) = &r.config.tier {
meta_parts.push(rt::text(&[&p.dim, &"Tier:", &p.reset, &" ", &t]));
}
if let Some(ct) = &r.config.cpu_target {
meta_parts.push(rt::text(&[&p.dim, &"Target:", &p.reset, &" ", &ct]));
}
if let Some(nb) = r.config.bytes {
meta_parts.push(rt::text(&[&p.dim, &"Input:", &p.reset, &" ", &nb, &" B (", &fmt_bytes_iec(nb), &")"]));
}
if let Some(pct) = r.hw_mux_min_pct {
meta_parts.push(rt::text(&[&p.dim, &"HW residency:", &p.reset, &" ", &fmt_f64(pct, 1), &"% (", &r.hw_mux_status.as_str(), &")"]));
}
meta_parts.push(rt::text(&[&p.dim, &"Publication:", &p.reset, &" ", &r.publication_tier]));
if !meta_parts.is_empty() {
out.push_str(&rt::text(&[&rt::text::join(&meta_parts, "  "), &"\n"]));
}
if r.parity_checked {
for row in r.results.iter() {
let raw_dig: Str = parity_digest_value(&row.parity);
let shown_h: Str = if par_algo == "sha256" {
raw_dig.clone()
} else {
prefix_utf8_16(&raw_dig)
};
let dig_label_own__;
let dig_label: &str = if !shown_h.is_empty() {
dig_label_own__ = rt::text(&[&par_algo, &"=", &shown_h]);
&*dig_label_own__
} else {
"digest=none"
};
let badge: Str = if row.disqualified {
rt::text(&[&p.red, &p.bold, &row.parity.status, &p.reset])
} else {
rt::text(&[&p.green, &row.parity.status, &p.reset])
};
out.push_str(&rt::text(&[&"  [", &badge, &"] ", &p.bold, &row.name, &p.reset, &": exit=", &row.parity.exit_code, &", stdout=", &fmt_bytes_iec(row.parity.stdout_bytes), &", ", &dig_label]));
if !row.parity.reason.is_empty() {
out.push_str(&rt::text(&[&" ", &p.red, &"(", &row.parity.reason, &")", &p.reset]));
}
out.push_str("\n");
}
}
out.push_str("\n");
}
let headers: Vec<Str> = vec![Str::lit("Command"), Str::lit("Median ± MAD"), Str::lit("95% CI"), Str::lit("Mean ± σ"), Str::lit("IQR (p25–p75)"), Str::lit("p95"), Str::lit("CV"), Str::lit("Min … Max"), Str::lit("Welch p"), Str::lit("Peak RSS"), Str::lit("CPU (usr/sys)"), Str::lit("Bin (strip)"), Str::lit("Parity"), Str::lit("Relative")];
let right: Vec<bool> = vec![false, true, true, true, true, true, true, true, true, true, true, true, false, true];
let ncols: u64 = headers.len() as u64;
let mut rows: Vec<Vec<Str>> = Vec::with_capacity(r.results.len());
let mut widths: Vec<u64> = Vec::with_capacity(ncols as usize);
for h in headers.iter() {
widths.push(rt::text::str_width(h));
}
for row in r.results.iter() {
let cells: Vec<Str> = vec![row.name.clone(), fmt_pm_sec(row.stats.median_s, row.stats.mad_s), rt::text(&[&"[", &fmt_range_sec(row.stats.ci95_low_s, row.stats.ci95_high_s, " .. "), &"]"]), fmt_pm_sec(row.stats.mean_s, row.stats.stddev_s), fmt_range_sec(row.stats.p25_s, row.stats.p75_s, "–"), fmt_sec_one(row.stats.p95_s), fmt_cv_cell(row.stats), fmt_range_sec(row.stats.min_s, row.stats.max_s, " … "), fmt_welch_cell(row), fmt_rss_cell(row.resources.peak_rss_median_bytes, row.resources.peak_rss_floor_bytes), fmt_cpu_cell(&row.resources), fmt_bin_cell(&row.binary), row.parity.status.clone(), fmt_speedup_plain(row)];
for k in 0..ncols {
let cw: u64 = rt::text::str_width(&cells[k as usize]);
if cw > widths[k as usize] {
widths[k as usize] = cw;
}
}
rows.push(cells);
}
// Header row + separator rule
for k in 0..ncols {
if k > 0 {
out.push_str("  ");
}
out.push_str(&rt::text(&[&p.bold, &pad_cell(&headers[k as usize], widths[k as usize], right[k as usize]), &p.reset]));
}
out.push_str("\n");
for k in 0..ncols {
if k > 0 {
out.push_str("  ");
}
out.push_str(&rt::text(&[&p.dim, &rt::text::repeat("─", widths[k as usize]), &p.reset]));
}
out.push_str("\n");
let winner_opt: Option<u64> = fastest_qualified_index(&r.results);
for idx in 0..rows.len() as u64 {
let cells = &rows[idx as usize];
let row = &r.results[idx as usize];
let is_win: bool = winner_opt == Some(idx) && r.results.len() >= 2;
for k in 0..ncols {
if k > 0 {
out.push_str("  ");
}
let padded: Str = pad_cell(&cells[k as usize], widths[k as usize], right[k as usize]);
if k == 0 && is_win {
out.push_str(&rt::text(&[&p.green, &p.bold, &padded, &p.reset]));
} else if (k == 12 || k == 13) && row.disqualified {
out.push_str(&rt::text(&[&p.red, &p.bold, &padded, &p.reset]));
} else if k == 12 && row.parity.checked {
out.push_str(&rt::text(&[&p.green, &padded, &p.reset]));
} else if k == 13 && is_win {
out.push_str(&rt::text(&[&p.green, &p.bold, &padded, &p.reset]));
} else {
out.push_str(&padded);
}
}
out.push_str("\n");
}
if has_any_hw(&r.results) {
push_hw_terminal(&mut out, &r.results, &p);
}
if has_any_throughput_or_size(&r.results) {
push_throughput_terminal(&mut out, &r.results, &p);
}
if !quiet {
out.push_str("\n");
for row in r.results.iter() {
let rres = &row.resources;
out.push_str(&rt::text(&[&"  ", &p.dim, &row.name, &":", &p.reset, &" ", &fmt_os_counters(rres)]));
if let Some(bm) = &row.binary {
out.push_str(&rt::text(&[&" · bin ", &fmt_bytes_iec(bm.stripped_bytes), &" stripped (", &fmt_bytes_iec(bm.file_bytes), &" file, .text ", &fmt_bytes_iec(bm.text_bytes), &", ", &bm.linkage, &")"]));
if let Some(z) = bm.zmm_insns && let Some(y) = bm.ymm_insns && let Some(dl) = bm.disasm_lines {
out.push_str(&rt::text(&[&" · isa zmm=", &z, &" ymm=", &y, &" (", &dl, &" insns)"]));
if let Some(dc) = bm.dep_isa_scanned {
out.push_str(&rt::text(&[&" [deps=", &dc, &", findings=", &(bm.dep_isa_findings.len() as u64), &"]"]));
}
} else if let Some(note) = &bm.isa_note {
out.push_str(&rt::text(&[&" · isa ", &note]));
}
}
out.push_str("\n");
}
if r.results.len() >= 2 && let Some(win_i) = winner_opt {
let win = &r.results[win_i as usize];
out.push_str(&rt::text(&[&"\n", &p.bold, &"Summary", &p.reset, &"\n"]));
out.push_str(&rt::text(&[&"  ", &p.green, &p.bold, &win.name, &p.reset, &" ran (", &fmt_sec_one(win.stats.median_s), &" median)\n"]));
for j in 0..r.results.len() as u64 {
if j == win_i {
continue;
}
let other = &r.results[j as usize];
if other.disqualified {
out.push_str(&rt::text(&[&"    ", &p.red, &"✗ ", &other.name, &": DISQUALIFIED (", &other.parity.reason, &")", &p.reset, &"\n"]));
} else {
let v: PerfVerdict = compute_speedup(&other.samples, &win.samples);
let (ratio, lo, hi) = speedup_ci(v);
let (disp_ratio, disp_lo, disp_hi) = match v {
PerfVerdict::Slower { .. } => (1.0 / ratio, 1.0 / hi, 1.0 / lo),
_ => (ratio, lo, hi),
};
let win_ns: Vec<f64> = current_ns(&win.samples);
let other_ns: Vec<f64> = current_ns(&other.samples);
let w: WelchTest = welch_test(&win_ns, &other_ns);
out.push_str(&rt::text(&[&"    ", &p.bold, &fmt_f64(disp_ratio, 2), &"x", &p.reset, &" ", &comparison_phrase(v), &" ", &p.cyan, &other.name, &p.reset, &" (95% CI: ", &fmt_f64(disp_lo, 2), &"x .. ", &fmt_f64(disp_hi, 2), &"x, Welch p ", &fmt_p_value(w.p_value), &")\n"]));
}
}
}
let mut any_warn: bool = false;
for note in r.notes.iter() {
if !any_warn {
out.push_str(&rt::text(&[&"\n", &p.yellow, &p.bold, &"Notes", &p.reset, &"\n"]));
any_warn = true;
}
out.push_str(&rt::text(&[&"  ", &p.yellow, &"!", &p.reset, &" ", &note, &"\n"]));
}
for row in r.results.iter() {
for w in row.warnings.iter() {
if !any_warn {
out.push_str(&rt::text(&[&"\n", &p.yellow, &p.bold, &"Notes", &p.reset, &"\n"]));
any_warn = true;
}
out.push_str(&rt::text(&[&"  ", &p.yellow, &"!", &p.reset, &" ", &row.name, &": ", &w, &"\n"]));
}
}
}
if !r.caveats.is_empty() {
out.push_str(&rt::text(&[&"\n", &p.yellow, &p.bold, &"Caveats:", &p.reset, &"\n"]));
for cav in r.caveats.iter() {
out.push_str(&rt::text(&[&"  - ", &cav, &"\n"]));
}
}
match &r.comparison {
Some(cmp) => {
out.push_str(&rt::text(&[&"\n", &p.bold, &"Baseline comparison", &p.reset, &" ", &p.dim, &cmp.baseline, &p.reset, &"\n"]));
for row in cmp.rows.iter() {
let mark: Str = match row.direction {
ComparisonDirection::Slower => rt::text(&[&p.red, &"✗", &p.reset]),
ComparisonDirection::Faster => rt::text(&[&p.green, &"✓", &p.reset]),
ComparisonDirection::Mixed | ComparisonDirection::None => rt::text(&[&p.dim, &"·", &p.reset]),
};
out.push_str(&rt::text(&[&"  ", &mark, &" ", &p.bold, &row.name, &p.reset, &": ", &row.verdict, &" (", &fmt_signed_pct(row.delta_pct), &" vs baseline)\n"]));
}
match cmp.fail_on_regression_pct {
Some(pct) => {
if cmp.failed {
out.push_str(&rt::text(&[&"  ", &p.red, &p.bold, &"✗ regression gate FAILED", &p.reset, &": ", &cmp.regressions, &" significant regression(s), gate ", &fmt_f64(pct, 1), &"%\n"]));
} else {
out.push_str(&rt::text(&[&"  ", &p.green, &"✓ no significant regression beyond ", &fmt_f64(pct, 1), &"%", &p.reset, &"\n"]));
}
},
None => {
if cmp.regressions > 0 {
out.push_str(&rt::text(&[&"  ", &p.yellow, &cmp.regressions, &" significant regression(s) vs baseline", &p.reset, &"\n"]));
}
},
}
},
None => {},
}
out
}

/// Renders a copy-pasteable HN / GitHub Markdown benchmark report with host header & parity badge.
pub(crate) fn render_markdown(r: &SuiteReport) -> Str {
let mut out: Str = Str::new();
let par_algo: Str = parity_algo_for_report(r);
let par_upper: Str = parity_algo_upper(&par_algo);
let has_dig: bool = report_has_any_digest(r);
let parity_badge_own__;
let parity_badge: &str = if !r.parity_checked {
&(if r.parity_ok {
"`SKIPPED` (`--no-verify`)"
} else {
"**`UNVERIFIED` (missing digest)**"
})
} else if r.parity_ok {
&(if !has_dig {
"`PASS` (exit only verified)"
} else if r.config.verify_sort {
parity_badge_own__ = rt::text(&[&"`PASS` (", &par_upper, &" sorted-stdout + exit verified)"]);
&*parity_badge_own__
} else {
parity_badge_own__ = rt::text(&[&"`PASS` (", &par_upper, &" stdout + exit verified)"]);
&*parity_badge_own__
})
} else if !r.results.is_empty() && r.results[0].disqualified {
"**`FAIL` (baseline disqualified)**"
} else {
"**`FAIL` (`DIFFER` — mismatched candidates disqualified)**"
};
let load_md_own__;
let load_md: &str = match (r.host.loadavg_before_1m, r.host.loadavg_peak_1m, r.host.loadavg_after_1m) {
(Some(b), Some(pk), Some(a)) => {
let triple: Str = rt::text(&[&fmt_f64(b, 2), &"/", &fmt_f64(pk, 2), &"/", &fmt_f64(a, 2)]);
&(if pk > HIGH_LOAD_WARN_THRESHOLD {
load_md_own__ = rt::text(&[&" · **Load (before/peak/after):** **", &triple, &"** **NOISY** (> 1.0)"]);
&*load_md_own__
} else {
load_md_own__ = rt::text(&[&" · **Load (before/peak/after):** ", &triple]);
&*load_md_own__
})
},
_ => match r.host.load_1m {
Some(l) if l > HIGH_LOAD_WARN_THRESHOLD => {
load_md_own__ = rt::text(&[&" · **Load:** **", &fmt_f64(l, 2), &"** (> 1.0)"]);
&*load_md_own__
},
Some(l) => {
load_md_own__ = rt::text(&[&" · **Load:** ", &fmt_f64(l, 2)]);
&*load_md_own__
},
None => "",
},
};
let mut extra_md: Str = Str::new();
if let Some(cpu) = r.config.pinned_cpu {
extra_md.push_str(&rt::text(&[&" · **Pin:** CPU ", &cpu]));
}
if let Some(t) = &r.config.tier {
extra_md.push_str(&rt::text(&[&" · **Tier:** `", &escape_md_cell(t), &"`"]));
}
if let Some(ct) = &r.config.cpu_target {
extra_md.push_str(&rt::text(&[&" · **Target:** `", &escape_md_cell(ct), &"`"]));
}
if let Some(nb) = r.config.bytes {
extra_md.push_str(&rt::text(&[&" · **Input:** ", &nb, &" B"]));
}
if let Some(pct) = r.hw_mux_min_pct {
extra_md.push_str(&rt::text(&[&" · **HW residency:** ", &fmt_f64(pct, 1), &"% (", &r.hw_mux_status.as_str(), &")"]));
}
out.push_str(&rt::text(&[&"> **Host:** ", &escape_md_cell(&r.host.cpu), &" · ", &escape_md_cell(&r.host.os), &" ", &escape_md_cell(&r.host.kernel), &" (`", &escape_md_cell(&r.host.arch), &"`, ", &r.host.cores, &" cores)", &load_md, &extra_md, &" · **Order:** `", &r.config.order, &"` · **Runs:** ", &r.config.runs, &" (warmup ", &r.config.warmup, &") · **Parity:** ", &parity_badge, &"\n\n"]));
out.push_str("| Command | Median ± MAD | 95% Bootstrap CI | Mean ± σ | IQR (p25–p75) | p95 | CV | Min … Max | Welch p | Peak RSS | User / Sys CPU | Stripped Bin | Parity | Relative |\n");
out.push_str("| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :---: | ---: |\n");
for row in r.results.iter() {
let name_md: Str = rt::text(&[&"`", &escape_md_cell(&row.name), &"`"]);
let med_md: Str = fmt_pm_sec(row.stats.median_s, row.stats.mad_s);
let ci_md: Str = rt::text(&[&fmt_range_sec(row.stats.ci95_low_s, row.stats.ci95_high_s, " .. ")]);
let mean_md: Str = fmt_pm_sec(row.stats.mean_s, row.stats.stddev_s);
let iqr_md: Str = fmt_range_sec(row.stats.p25_s, row.stats.p75_s, "–");
let p95_md: Str = fmt_sec_one(row.stats.p95_s);
let cv_md: Str = fmt_cv_cell(row.stats);
let minmax_md: Str = fmt_range_sec(row.stats.min_s, row.stats.max_s, " … ");
let welch_md: Str = fmt_welch_cell(row);
let rss_md: Str = fmt_rss_cell(row.resources.peak_rss_median_bytes, row.resources.peak_rss_floor_bytes);
let cpu_md: Str = fmt_cpu_cell(&row.resources);
let bin_md: Str = escape_md_cell(&fmt_bin_cell(&row.binary));
let par_md: Str = if row.disqualified {
rt::text(&[&"**`", &row.parity.status, &"`**"])
} else {
rt::text(&[&"`", &row.parity.status, &"`"])
};
let rel_md_own__;
let rel_md: &str = if row.disqualified {
rel_md_own__ = rt::text(&[&"**DISQUALIFIED** (`", &row.parity.status, &"`)"]);
&*rel_md_own__
} else if row.is_baseline {
"1.00x (baseline)"
} else {
&(match row.speedup {
Some(v) => {
let (ratio, lo, hi) = speedup_ci(v);
rel_md_own__ = rt::text(&[&"**", &fmt_f64(ratio, 2), &"x** (", &fmt_f64(lo, 2), &"..", &fmt_f64(hi, 2), &"x)", &crown_caveat(v)]);
&*rel_md_own__
},
None => "n/a",
})
};
out.push_str(&rt::text(&[&"| ", &name_md, &" | ", &med_md, &" | ", &ci_md, &" | ", &mean_md, &" | ", &iqr_md, &" | ", &p95_md, &" | ", &cv_md, &" | ", &minmax_md, &" | ", &welch_md, &" | ", &rss_md, &" | ", &cpu_md, &" | ", &bin_md, &" | ", &par_md, &" | ", &rel_md, &" |\n"]));
}
if has_any_hw(&r.results) {
out.push_str("\n### Hardware counters (user-space median)\n\n");
out.push_str("| Command | Instructions | Cycles | IPC | Branch misses |\n");
out.push_str("| :--- | ---: | ---: | ---: | ---: |\n");
for row in r.results.iter() {
let nm: Str = rt::text(&[&"`", &escape_md_cell(&row.name), &"`"]);
match &row.hw {
Some(hs) => out.push_str(&rt::text(&[&"| ", &nm, &" | ", &fmt_hw_inst_cell(hs), &" | ", &fmt_opt_count(hs.cycles_median), &" | ", &fmt_hw_ipc_cell(hs), &" | ", &fmt_opt_count(hs.branch_misses_median), &" |\n"])),
None => out.push_str(&rt::text(&[&"| ", &nm, &" | n/a | n/a | n/a | n/a |\n"])),
}
}
}
if has_any_throughput_or_size(&r.results) {
out.push_str("\n### Throughput & size\n\n");
out.push_str("| Command | MiB/s | MB/s | Coded | Ratio | Size delta |\n");
out.push_str("| :--- | ---: | ---: | ---: | ---: | ---: |\n");
for row in r.results.iter() {
let nm: Str = rt::text(&[&"`", &escape_md_cell(&row.name), &"`"]);
out.push_str(&rt::text(&[&"| ", &nm, &" | ", &fmt_opt_f64(row.mib_per_sec, 1), &" | ", &fmt_opt_f64(row.mb_per_sec, 1), &" | ", &fmt_opt_bytes(row.coded_bytes), &" | ", &fmt_opt_f64(row.ratio, 4), &" | ", &fmt_opt_signed_pct(row.size_delta_pct), &" |\n"]));
}
}
let mut has_bullets: bool = r.parity_checked;
if r.parity_checked && !r.results.is_empty() {
let base_row = &r.results[0];
let raw_b: Str = parity_digest_value(&base_row.parity);
let dig_part_own__;
let dig_part: &str = if raw_b.is_empty() {
"no digest (exit only)"
} else if par_algo == "sha256" {
dig_part_own__ = rt::text(&[&"SHA-256 `", &escape_md_cell(&raw_b), &"`"]);
&*dig_part_own__
} else if raw_b.len() > 16 {
dig_part_own__ = rt::text(&[&"BLAKE3 `", &escape_md_cell(&prefix_utf8_16(&raw_b)), &"…`"]);
&*dig_part_own__
} else {
dig_part_own__ = rt::text(&[&"BLAKE3 `", &escape_md_cell(&raw_b), &"`"]);
&*dig_part_own__
};
out.push_str(&rt::text(&[&"\n- **Baseline output:** exit `", &base_row.parity.exit_code, &"`, `", &base_row.parity.stdout_bytes, &"` bytes (`", &fmt_bytes_iec(base_row.parity.stdout_bytes), &"`), ", &dig_part, &"\n"]));
}
for row in r.results.iter() {
if row.disqualified {
if !has_bullets {
out.push_str("\n");
has_bullets = true;
}
out.push_str(&rt::text(&[&"- **Disqualified (`", &escape_md_cell(&row.name), &"`):** ", &escape_md_cell(&row.parity.reason), &"\n"]));
}
let outliers: u64 = row.stats.outliers_low + row.stats.outliers_high;
if outliers > 0 {
if !has_bullets {
out.push_str("\n");
has_bullets = true;
}
out.push_str(&rt::text(&[&"- **Outliers (`", &escape_md_cell(&row.name), &"`):** ", &outliers, &" of ", &row.stats.runs, &" runs (", &row.stats.outliers_high, &" slow, ", &row.stats.outliers_low, &" fast)\n"]));
}
}
for note in r.notes.iter() {
if !has_bullets {
out.push_str("\n");
has_bullets = true;
}
out.push_str(&rt::text(&[&"- **Note:** ", &escape_md_cell(note), &"\n"]));
}
if !r.caveats.is_empty() {
out.push_str("\n**Caveats:**\n\n");
for cav in r.caveats.iter() {
out.push_str(&rt::text(&[&"- ", &escape_md_cell(cav), &"\n"]));
}
}
match &r.comparison {
Some(cmp) => {
out.push_str("\n### Baseline comparison\n\n");
out.push_str("| Command | Speedup | 95% CI | Welch p | Delta | Verdict |\n");
out.push_str("| :--- | ---: | ---: | ---: | ---: | :--- |\n");
for row in cmp.rows.iter() {
let flag: &str = if row.regression {
"**REGRESSION**: "
} else {
""
};
out.push_str(&rt::text(&[&"| `", &escape_md_cell(&row.name), &"` | ", &fmt_f64(row.ratio, 2), &"x"]));
out.push_str(&rt::text(&[&" | ", &fmt_f64(row.ci_lo, 2), &"..", &fmt_f64(row.ci_hi, 2), &"x | "]));
match row.p_value {
Some(pv) => out.push_str(&fmt_p_value(pv)),
None => out.push_str("n/a"),
}
out.push_str(&rt::text(&[&" | ", &fmt_signed_pct(row.delta_pct)]));
out.push_str(&rt::text(&[&" | ", &flag, &escape_md_cell(&row.verdict), &" |\n"]));
}
match cmp.fail_on_regression_pct {
Some(pct) => {
if cmp.failed {
out.push_str(&rt::text(&[&"\n- **Regression gate:** **`FAILED`** — ", &cmp.regressions, &" significant regression(s) beyond ", &fmt_f64(pct, 1), &"%\n"]));
} else {
out.push_str(&rt::text(&[&"\n- **Regression gate:** `PASS` — no significant regression beyond ", &fmt_f64(pct, 1), &"%\n"]));
}
},
None => {
if cmp.regressions > 0 {
out.push_str(&rt::text(&[&"\n- **Regressions:** ", &cmp.regressions, &" significant slowdown(s) vs baseline\n"]));
}
},
}
},
None => {},
}
out
}

pub(crate) fn render_json(r: &SuiteReport) -> Str {
rt::text(&[&rt::json::encode_pretty::<SuiteReport>(r), &"\n"])
}
