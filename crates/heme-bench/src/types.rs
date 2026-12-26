//! The `bbench.v1` report schema. Field order is the JSON key order.
use crate::judge::Verdict;
use crate::welch::Welch;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// Kept identical to upstream so reports of the two tools can be compared with each other.
pub const SCHEMA: &str = "bbench.v1";
pub const VERSION: &str = concat!("hbench ", env!("CARGO_PKG_VERSION"));
pub const POLICY_VERSION: &str = "2026-12-20";

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "lowercase")]
pub enum MuxStatus {
    #[default]
    Unavailable,
    Resident,
    Scaled,
}

impl MuxStatus {
    pub fn of(enabled: Option<u64>, running: Option<u64>) -> MuxStatus {
        match (enabled, running) {
            (Some(e), Some(r)) if e > 0 && r >= e => MuxStatus::Resident,
            (Some(_), Some(_)) => MuxStatus::Scaled,
            _ => MuxStatus::Unavailable,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            MuxStatus::Unavailable => "unavailable",
            MuxStatus::Resident => "resident",
            MuxStatus::Scaled => "scaled",
        }
    }
}

#[derive(Serialize, Clone, Copy, Default, Debug, PartialEq)]
#[cfg_attr(test, derive(Deserialize))]
#[cfg_attr(test, serde(default))]
pub struct HwSample {
    pub instructions: Option<u64>,
    pub cycles: Option<u64>,
    pub branch_misses: Option<u64>,
    pub cache_misses: Option<u64>,
    pub time_enabled: Option<u64>,
    pub time_running: Option<u64>,
}

#[derive(Serialize, Clone, Default, Debug, PartialEq)]
#[cfg_attr(test, derive(Deserialize))]
#[cfg_attr(test, serde(default))]
pub struct Sample {
    pub round: u64,
    pub seq: u64,
    pub wall_ns: u64,
    pub peak_rss_bytes: u64,
    pub user_ns: u64,
    pub sys_ns: u64,
    pub minor_faults: Option<u64>,
    pub major_faults: Option<u64>,
    pub voluntary_csw: Option<u64>,
    pub involuntary_csw: Option<u64>,
    pub exit_code: i32,
    /// Index of the command timed immediately before this one.
    pub predecessor: Option<u64>,
    pub hw: Option<HwSample>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hw_time_enabled: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hw_time_running: Option<u64>,
    pub hw_mux_status: MuxStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_faults: Option<u64>,
}

#[derive(Serialize, Clone, Default, Debug, PartialEq)]
#[cfg_attr(test, derive(Deserialize))]
#[cfg_attr(test, serde(default))]
pub struct HwStats {
    pub instructions_median: Option<u64>,
    pub cycles_median: Option<u64>,
    pub branch_misses_median: Option<u64>,
    pub ipc: Option<f64>,
    /// Baseline over candidate, like the speedup ratio.
    pub instructions_ratio: Option<f64>,
}

#[derive(Serialize, Clone, Default, Debug, PartialEq)]
#[cfg_attr(test, derive(Deserialize))]
#[cfg_attr(test, serde(default))]
pub struct Parity {
    pub checked: bool,
    pub status: String,
    pub matches_baseline: bool,
    pub exit_code: i32,
    pub stdout_bytes: u64,
    /// Empty when the digest uses another algorithm.
    pub stdout_blake3: String,
    pub sorted: bool,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parity_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
}

#[derive(Serialize, Clone, Default, Debug, PartialEq)]
#[cfg_attr(test, derive(Deserialize))]
#[cfg_attr(test, serde(default))]
pub struct BinaryMeta {
    pub path: String,
    pub format: String,
    pub arch: String,
    pub file_bytes: u64,
    pub stripped_bytes: u64,
    pub text_bytes: u64,
    pub debug_bytes: u64,
    pub is_stripped: bool,
    pub linkage: String,
    pub needed_libs: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isa_tool: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zmm_insns: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ymm_insns: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disasm_lines: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isa_note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dep_isa_scanned: Option<u64>,
    pub dep_isa_findings: Vec<String>,
}

#[derive(Serialize, Clone, Copy, Default, Debug, PartialEq)]
#[cfg_attr(test, derive(Deserialize))]
#[cfg_attr(test, serde(default))]
pub struct TimeStats {
    pub runs: u64,
    pub median_s: f64,
    pub mad_s: f64,
    pub ci95_low_s: f64,
    pub ci95_high_s: f64,
    pub mean_s: f64,
    pub stddev_s: f64,
    pub min_s: f64,
    pub max_s: f64,
    pub iqr_s: f64,
    pub p25_s: f64,
    pub p75_s: f64,
    pub p95_s: f64,
    pub cv_pct: f64,
    pub outliers_low: u64,
    pub outliers_high: u64,
}

#[derive(Serialize, Clone, Default, Debug, PartialEq)]
#[cfg_attr(test, derive(Deserialize))]
#[cfg_attr(test, serde(default))]
pub struct ResourceStats {
    pub peak_rss_median_bytes: u64,
    pub peak_rss_kib: f64,
    pub peak_rss_mib: f64,
    pub peak_rss_min_bytes: u64,
    pub peak_rss_max_bytes: u64,
    pub max_rss_kb: f64,
    pub user_median_ms: f64,
    pub sys_median_ms: f64,
    pub minor_faults_median: Option<u64>,
    pub major_faults_median: Option<u64>,
    pub voluntary_csw_median: Option<u64>,
    pub involuntary_csw_median: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_faults_median: Option<u64>,
    /// Upper bound reported when Linux folded our own RSS into the child's and probing failed.
    pub peak_rss_floor_bytes: Option<u64>,
    pub rss_probe_samples: u64,
    pub rss_method: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(Deserialize))]
pub struct CommandReport {
    pub index: u64,
    pub name: String,
    pub command: String,
    pub is_baseline: bool,
    pub disqualified: bool,
    pub parity: Parity,
    pub binary: Option<BinaryMeta>,
    pub stats: TimeStats,
    pub resources: ResourceStats,
    pub hw: Option<HwStats>,
    pub speedup: Option<Verdict>,
    pub welch: Option<Welch>,
    pub warnings: Vec<String>,
    pub samples: Vec<Sample>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mib_per_sec: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mb_per_sec: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coded_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ratio: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_delta_pct: Option<f64>,
    pub samples_s: Vec<f64>,
}

#[derive(Serialize, Clone, Default, Debug, PartialEq)]
#[cfg_attr(test, derive(Deserialize))]
#[cfg_attr(test, serde(default))]
pub struct HostInfo {
    pub os: String,
    pub kernel: String,
    pub arch: String,
    pub cpu: String,
    pub cores: u64,
    pub load_1m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loadavg_before_1m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loadavg_peak_1m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loadavg_after_1m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steal_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu_governor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub smt_active: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thp: Option<String>,
    pub runner_policy_version: Cow<'static, str>,
}

#[derive(Serialize, Clone, Default, Debug, PartialEq)]
#[cfg_attr(test, derive(Deserialize))]
#[cfg_attr(test, serde(default))]
pub struct ConfigSummary {
    pub warmup: u64,
    pub runs: u64,
    pub order: String,
    pub seed: Option<u64>,
    pub shell: String,
    pub verify: bool,
    pub verify_sort: bool,
    pub ignore_failure: bool,
    pub cwd: Option<String>,
    pub stdin_file: Option<String>,
    pub hw: bool,
    pub max_load: Option<f64>,
    pub locked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pinned_cpu: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parity_hash: Option<Cow<'static, str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isa_mode: Option<Cow<'static, str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isa_deps: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu_target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strict_hw_mux: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ingested_jsonl: Option<bool>,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "lowercase")]
pub enum ComparisonStatus {
    Compared,
    #[serde(rename = "missing baseline")]
    MissingBaseline,
    Disqualified,
    #[serde(rename = "no samples")]
    NoSamples,
    #[serde(rename = "no baseline samples")]
    NoBaselineSamples,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Slower,
    Faster,
    /// Mean and median moved in opposite directions.
    Mixed,
    None,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(Deserialize))]
pub struct ComparisonRow {
    pub index: u64,
    pub name: String,
    pub status: ComparisonStatus,
    pub baseline_median_s: f64,
    pub current_median_s: f64,
    pub ratio: f64,
    pub ci_lo: f64,
    pub ci_hi: f64,
    pub p_value: f64,
    pub significant: bool,
    pub delta_pct: f64,
    pub direction: Direction,
    pub regression: bool,
    pub verdict: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(Deserialize))]
pub struct Comparison {
    pub baseline: String,
    pub fail_on_regression_pct: Option<f64>,
    pub regressions: u64,
    pub failed: bool,
    pub rows: Vec<ComparisonRow>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(Deserialize))]
pub struct Report {
    pub schema: Cow<'static, str>,
    pub version: Cow<'static, str>,
    pub host: HostInfo,
    pub config: ConfigSummary,
    pub parity_checked: bool,
    pub parity_ok: bool,
    pub results: Vec<CommandReport>,
    pub comparison: Option<Comparison>,
    pub caveats: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hw_mux_min_pct: Option<f64>,
    pub hw_mux_status: MuxStatus,
    pub publication_tier: Cow<'static, str>,
    pub tier_reasons: Vec<String>,
    pub notes: Vec<String>,
}

/// Replaces escaped surrogates without a partner by U+FFFD; serde would refuse the document.
fn repair_surrogates(text: &str) -> Cow<'_, str> {
    let unit = |at: usize| {
        let hex = text.get(at..at + 6)?.strip_prefix("\\u")?;
        let plain = hex.bytes().all(|b| b.is_ascii_hexdigit());
        plain.then(|| u16::from_str_radix(hex, 16).ok()).flatten()
    };
    let mut out = String::new();
    let (mut copied, mut i) = (0, 0);
    while let Some(n) = text[i..].find('\\') {
        i += n;
        i += match (unit(i), unit(i + 6)) {
            (Some(0xD800..=0xDBFF), Some(0xDC00..=0xDFFF)) => 12,
            (Some(0xD800..=0xDFFF), _) => {
                out += &text[copied..i];
                out += "\\ufffd";
                copied = i + 6;
                6
            }
            (Some(_), _) => 6,
            // A two-byte escape; its second byte may start a longer character.
            (None, _) => 1 + text[i + 1..].chars().next().map_or(0, char::len_utf8),
        };
    }
    if copied == 0 {
        return text.into();
    }
    (out + &text[copied..]).into()
}

/// Decodes a JSON object. Without the check serde would also take an array of field values.
pub fn decode_object<T: serde::de::DeserializeOwned>(text: &str) -> Option<T> {
    let is_object = text.trim_start().starts_with('{');
    is_object
        .then(|| serde_json::from_str(&repair_surrogates(text)).ok())
        .flatten()
}

/// The parts of a saved report that `--compare` uses, plus known keys that are only type checked.
/// Other keys are skipped.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct BaselineDoc {
    pub schema: String,
    pub results: Vec<BaselineRow>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
#[allow(dead_code)]
pub struct BaselineRow {
    pub index: u64,
    pub is_baseline: bool,
    pub name: String,
    pub disqualified: bool,
    pub stats: BaselineStats,
    pub samples_s: Vec<f64>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
#[allow(dead_code)]
pub struct BaselineStats {
    pub median_s: f64,
    pub mean_s: f64,
    pub stddev_s: f64,
    pub iqr_s: f64,
    pub p95_s: f64,
    pub cv_pct: f64,
    pub runs: u64,
}

/// One `--ingest-jsonl` record.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct IngestLine {
    pub name: String,
    pub wall_ns: Option<u64>,
    pub round: Option<u64>,
    pub seq: Option<u64>,
    pub predecessor: Option<u64>,
    pub exit_code: Option<i32>,
    pub stdout_bytes: Option<u64>,
    pub digest: Option<String>,
    pub peak_rss_bytes: Option<u64>,
    pub instructions: Option<u64>,
    pub cycles: Option<u64>,
    pub branch_misses: Option<u64>,
    pub hw_time_enabled: Option<u64>,
    pub hw_time_running: Option<u64>,
    pub bytes: Option<u64>,
    pub coded_bytes: Option<u64>,
}

/// Why a run ended early.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// `--cwd` or `--stdin`, or a program that cannot be looked up.
    InvalidPath,
    InvalidBaseline,
    InvalidBinary,
    InvalidIngest,
    LoadTooHigh,
    LockFailed,
    /// Not available on this host.
    Unsupported,
    /// The instruction set of a binary could not be verified.
    IsaScanFailed,
    /// `--strict-hw-mux` refused a live counter reading.
    HwMuxFailed,
    /// `--forbid-avx512` found `%zmm` instructions.
    IsaForbidden,
    /// A hook or a command could not be started or waited for.
    Process,
    CommandFailed,
}

#[derive(Debug, PartialEq)]
pub struct Failure {
    pub kind: Kind,
    pub message: String,
}

impl Kind {
    pub fn because(self, message: impl Into<String>) -> Failure {
        Failure {
            kind: self,
            message: message.into(),
        }
    }
}

impl Failure {
    /// 2 for bad input or a refused preflight gate, 1 for a failing benchmark.
    pub fn exit_code(&self) -> u8 {
        match self.kind {
            Kind::IsaForbidden | Kind::Process | Kind::CommandFailed => 1,
            _ => 2,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lone_surrogates_become_replacement_characters() {
        let name = |text: &str| {
            let doc = format!(r#"{{"name":"{text}"}}"#);
            decode_object::<IngestLine>(&doc).map(|l| l.name)
        };
        for (text, want) in [
            (r"\ud83d\ude00", "\u{1f600}"),
            (r"a\ud800b", "a\u{fffd}b"),
            (r"\udc00\ud800\ud83d\ude00", "\u{fffd}\u{fffd}\u{1f600}"),
            (r"\\ud800\u0041", "\\ud800A"),
            (r"\ud800", "\u{fffd}"),
        ] {
            assert_eq!(name(text).as_deref(), Some(want), "{text}");
        }
        assert_eq!(name("\\"), None);
        assert!(decode_object::<IngestLine>("[]").is_none());
    }
}
