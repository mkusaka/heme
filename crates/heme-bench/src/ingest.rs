//! `--ingest-jsonl`: samples recorded elsewhere, one JSON object per line.
use crate::fmt::{exit_code, fixed};
use crate::hw::residency;
use crate::parity::normalize_hex;
use crate::types::{HwSample, IngestLine, MuxStatus, Sample, decode_object};

/// `2^62` ns; anything longer is a corrupt record.
const MAX_WALL_NS: u64 = 1 << 62;

#[derive(Clone)]
pub struct Group {
    pub name: String,
    pub samples: Vec<Sample>,
    pub exit: i32,
    pub stdout_bytes: Option<u64>,
    pub digest: Option<String>,
    /// Every sample carried a digest.
    pub all_digests: bool,
    /// Why the group's own samples disagree with each other, if they do.
    pub conflict: String,
    pub bytes: Option<u64>,
    pub coded_bytes: Option<u64>,
}

/// Checks one sample's counter residency and lowers `min_pct`. Strict mode refuses multiplexed or
/// incomplete readings.
pub fn check_mux(
    source: &str,
    has_hw: bool,
    enabled: Option<u64>,
    running: Option<u64>,
    strict: bool,
    min_pct: &mut Option<f64>,
) -> Result<(), String> {
    let refuse = |why: String| {
        if strict {
            Err(format!("--strict-hw-mux: {source} {why}"))
        } else {
            Ok(())
        }
    };
    let (e, r) = match (enabled, running) {
        (Some(e), Some(r)) => (e, r),
        (None, None) if !has_hw => return Ok(()),
        (None, None) => return refuse("is missing hw_time_enabled and hw_time_running".into()),
        _ => return refuse("must set both hw_time_enabled and hw_time_running".into()),
    };
    if r > e {
        return Err(format!(
            "{source}: hw_time_running ({r}) exceeds hw_time_enabled ({e})"
        ));
    }
    if e == 0 {
        *min_pct = Some(0.0);
        return refuse("has hw_time_enabled=0 (residency 0.0%)".into());
    }
    let pct = residency(e, r);
    if min_pct.is_none_or(|p| p.is_nan() || pct < p) {
        *min_pct = Some(pct);
    }
    if r < e {
        return refuse(format!(
            "was multiplexed ({r} / {e}, residency {}%)",
            fixed(pct, 1)
        ));
    }
    Ok(())
}

fn has_counters(row: &IngestLine) -> bool {
    row.instructions.is_some() || row.cycles.is_some() || row.branch_misses.is_some()
}

/// `check_mux` for line `no` of the ingested file.
pub fn record_mux(
    row: &IngestLine,
    path: &str,
    no: usize,
    strict: bool,
    min_pct: &mut Option<f64>,
) -> Result<(), String> {
    let source = format!("sample '{}' at '{path}':{no}", row.name);
    let (en, run) = (row.hw_time_enabled, row.hw_time_running);
    check_mux(&source, has_counters(row), en, run, strict, min_pct)
}

/// The first way `row` contradicts the group's first sample.
fn conflict(g: &Group, exit: i32, digest: &Option<String>, bytes: Option<u64>) -> String {
    if exit != g.exit {
        return format!(
            "inconsistent sample exit code {} != {}",
            exit_code(exit),
            exit_code(g.exit)
        );
    }
    match (&g.digest, digest) {
        (Some(a), Some(b)) if a != b => return format!("inconsistent sample digest {b} != {a}"),
        (Some(_), None) | (None, Some(_)) => return "inconsistent sample digest presence".into(),
        _ => {}
    }
    match (g.stdout_bytes, bytes) {
        (Some(a), Some(b)) if a != b => format!("inconsistent sample stdout_bytes {b} != {a}"),
        (Some(_), None) | (None, Some(_)) => "inconsistent sample stdout_bytes presence".into(),
        _ => String::new(),
    }
}

/// Moves the groups named by `--name` to the front and renumbers predecessors accordingly.
fn reorder(raw: Vec<Group>, names: &[String]) -> Result<Vec<Group>, String> {
    let mut order = vec![];
    for n in names {
        let i = raw.iter().position(|g| g.name == *n).ok_or_else(|| {
            format!("--ingest-jsonl: --name '{n}' does not match any command in the JSONL file")
        })?;
        if order.contains(&i) {
            return Err(format!("--ingest-jsonl: duplicate --name '{n}'"));
        }
        order.push(i);
    }
    let rest: Vec<usize> = (0..raw.len()).filter(|i| !order.contains(i)).collect();
    order.extend(rest);
    let mut out: Vec<Group> = order.iter().map(|i| raw[*i].clone()).collect();
    for s in out.iter_mut().flat_map(|g| &mut g.samples) {
        let new = |p: u64| order.iter().position(|i| *i as u64 == p);
        s.predecessor = s.predecessor.and_then(new).map(|p| p as u64);
    }
    Ok(out)
}

/// Paired analysis needs the same, duplicate-free rounds for every command.
pub fn check_rounds(groups: &[Group], path: &str) -> Result<(), String> {
    if groups.len() < 2 {
        return Ok(());
    }
    for g in groups {
        if let Some(w) = g.samples.windows(2).find(|w| w[1].round <= w[0].round) {
            let (a, b) = (w[0].round, w[1].round);
            return Err(if a == b {
                format!(
                    "--ingest-jsonl '{path}': duplicate round {b} for command '{}'",
                    g.name
                )
            } else {
                format!(
                    "--ingest-jsonl '{path}': unsorted round {b} after {a} for command '{}'",
                    g.name
                )
            });
        }
    }
    let base = &groups[0];
    for g in &groups[1..] {
        if g.samples.len() != base.samples.len() {
            return Err(format!(
                "--ingest-jsonl '{path}': command '{}' has {} sample(s), expected {} to match baseline '{}'",
                g.name,
                g.samples.len(),
                base.samples.len(),
                base.name
            ));
        }
        for (a, b) in g.samples.iter().zip(&base.samples) {
            if a.round != b.round {
                return Err(format!(
                    "--ingest-jsonl '{path}': round mismatch for command '{}' (got {}, baseline '{}' has {})",
                    g.name, a.round, base.name, b.round
                ));
            }
        }
    }
    Ok(())
}

/// Returns the grouped samples and the lowest counter residency seen.
pub fn parse(
    text: &str,
    path: &str,
    strict: bool,
    names: &[String],
) -> Result<(Vec<Group>, Option<f64>), String> {
    let mut groups: Vec<Group> = vec![];
    let mut min_pct = None;
    let mut suite_bytes: Option<u64> = None;
    let (mut explicit, mut omitted) = (false, false);
    let mut seq = 0;
    for (i, line) in text.split('\n').enumerate() {
        let no = i + 1;
        let line = line.trim_ascii();
        if line.is_empty() {
            continue;
        }
        let fail = |why: String| Err(format!("--ingest-jsonl '{path}':{no}: {why}"));
        let Some(row) = decode_object::<IngestLine>(line) else {
            return fail("malformed JSON".into());
        };
        if row.name.is_empty() {
            return fail("missing or empty 'name'".into());
        }
        let Some(wall_ns) = row.wall_ns else {
            return fail("missing 'wall_ns'".into());
        };
        if wall_ns >= MAX_WALL_NS {
            return fail(format!(
                "'wall_ns' ({wall_ns}) exceeds maximum supported duration"
            ));
        }
        if let Some(b) = row.bytes {
            if b == 0 {
                return fail("'bytes' must be greater than 0".into());
            }
            if let Some(sb) = suite_bytes.filter(|sb| *sb != b) {
                return fail(format!("conflicting 'bytes' ({b} != {sb})"));
            }
            suite_bytes = Some(b);
        }
        let digest = match &row.digest {
            None => None,
            Some(d) => match normalize_hex(d) {
                Some(h) => Some(h),
                None => {
                    return fail("'digest' must be a 64-character hexadecimal string".into());
                }
            },
        };
        let has_hw = has_counters(&row);
        let (en, run) = (row.hw_time_enabled, row.hw_time_running);
        record_mux(&row, path, no, strict, &mut min_pct)?;
        let exit = row.exit_code.unwrap_or(0);
        let at = groups
            .iter()
            .position(|g| g.name == row.name)
            .unwrap_or_else(|| {
                groups.push(Group {
                    name: row.name.clone(),
                    samples: vec![],
                    exit,
                    stdout_bytes: row.stdout_bytes,
                    digest: digest.clone(),
                    all_digests: true,
                    conflict: String::new(),
                    bytes: row.bytes,
                    coded_bytes: row.coded_bytes,
                });
                groups.len() - 1
            });
        let g = &mut groups[at];
        explicit |= row.round.is_some();
        omitted |= row.round.is_none();
        if let (Some(a), Some(b)) = (g.coded_bytes, row.coded_bytes)
            && a != b
        {
            return fail(format!(
                "conflicting 'coded_bytes' ({b} != {a}) for '{}'",
                row.name
            ));
        }
        if g.conflict.is_empty() {
            g.conflict = conflict(g, exit, &digest, row.stdout_bytes);
        }
        g.bytes = g.bytes.or(row.bytes);
        g.coded_bytes = g.coded_bytes.or(row.coded_bytes);
        g.all_digests &= digest.is_some();
        g.samples.push(Sample {
            round: row.round.unwrap_or(g.samples.len() as u64),
            seq: row.seq.unwrap_or(seq),
            wall_ns,
            peak_rss_bytes: row.peak_rss_bytes.unwrap_or(0),
            exit_code: exit,
            predecessor: row.predecessor,
            hw: has_hw.then_some(HwSample {
                instructions: row.instructions,
                cycles: row.cycles,
                branch_misses: row.branch_misses,
                cache_misses: None,
                time_enabled: en,
                time_running: run,
            }),
            hw_time_enabled: en,
            hw_time_running: run,
            hw_mux_status: MuxStatus::of(en, run),
            ..Default::default()
        });
        seq += 1;
    }
    if groups.is_empty() {
        return Err(format!("--ingest-jsonl '{path}': file contains no samples"));
    }
    for g in &mut groups {
        g.samples.sort_by_key(|s| (s.round, s.seq));
    }
    let groups = reorder(groups, names)?;
    if groups.len() >= 2 && explicit && omitted {
        return Err(format!(
            "--ingest-jsonl '{path}': cannot mix rows with and without 'round' when comparing multiple commands"
        ));
    }
    check_rounds(&groups, path)?;
    Ok((groups, min_pct))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(text: &str) -> String {
        parse(text, "f", false, &[]).err().unwrap()
    }

    #[test]
    fn groups_keep_file_order_unless_named() {
        let t =
            "{\"name\":\"a\",\"wall_ns\":1}\n\n{\"name\":\"b\",\"wall_ns\":2,\"predecessor\":0}\n";
        let (g, _) = parse(t, "f", false, &["b".into()]).unwrap();
        assert_eq!((g[0].name.as_str(), g[1].name.as_str()), ("b", "a"));
        assert_eq!(g[0].samples[0].predecessor, Some(1));
        assert_eq!((g[0].samples[0].seq, g[0].samples[0].round), (1, 0));
    }

    #[test]
    fn rounds_must_pair_up() {
        let row = |n: &str, r: u64| format!("{{\"name\":\"{n}\",\"wall_ns\":1,\"round\":{r}}}\n");
        assert!(err(&(row("a", 0) + &row("b", 1))).contains("round mismatch"));
        assert!(err(&(row("a", 0) + &row("a", 0) + &row("b", 0))).contains("duplicate round 0"));
        assert!(err(&(row("a", 0) + &row("a", 1) + &row("b", 0))).contains("expected 2"));
        assert!(parse(&(row("a", 0) + &row("a", 0)), "f", false, &[]).is_ok());
    }

    #[test]
    fn strict_mode_refuses_multiplexing() {
        let mut m = None;
        assert!(check_mux("s", true, Some(10), Some(5), false, &mut m).is_ok());
        assert_eq!(m, Some(50.0));
        for (e, r) in [
            (Some(10), Some(5)),
            (Some(1), None),
            (None, None),
            (Some(0), Some(0)),
        ] {
            assert!(check_mux("s", true, e, r, true, &mut m).is_err());
        }
        assert!(check_mux("s", false, None, None, true, &mut m).is_ok());
        assert!(check_mux("s", true, Some(1), Some(2), false, &mut m).is_err());
    }
}
